//! Ocultar: a message hidden in a cover image, for «Qualquer pessoa».
//!
//! The cover comes with ⌘O or «Escolher imagem…», dragged onto the section (from Finder,
//! Fotografias or another app) or pasted with ⌘V, in any format the system opens. While the
//! message is written, ⌘V pastes words into it and an image as the cover ([`Paste`]). The footer
//! counts the message's bytes of UTF-8 against the space in the image, and «Ocultar mensagem» is
//! there only when Ocultar can go ahead. The image written is shown only once the engine reopened
//! it and got the message back.
//!
//! The result leaves the app as a PNG: «Guardar…» (⌘S), dragged out of the window, «Copiar» or
//! «Partilhar». Once it has left, «Nova mensagem» and «Fechar» start Ocultar again from nothing;
//! before that, «Fechar» goes back to the cover and the message, to be changed. The app writes the
//! image only where the person saves or drops it, and for Partilhar a copy in its temporary
//! folder, removed when the result goes ([`Sharing`]). A cover dragged from Fotografias arrives
//! as a file in the temporary folder, removed once it is read.
//!
//! Opening the cover and hiding run on a thread of their own; only the newest answer comes back.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use dispatch2::{DispatchQueue, MainThreadBound};
use hide_core::{CoverImage, HiddenImage, Hide, HideError};
use hide_macos::ImageIODecoder;
use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyClass, AnyObject, ProtocolObject};
use objc2::{
    AllocAnyThread, ClassType, DefinedClass, MainThreadMarker, MainThreadOnly, Message,
    define_class, msg_send, sel,
};
use objc2_app_kit::{
    NSAccessibility, NSButton, NSColor, NSDragOperation, NSDraggingDestination, NSDraggingInfo,
    NSFilePromiseReceiver, NSFont, NSImage, NSImageScaling, NSImageView, NSLayoutAttribute,
    NSLayoutConstraintOrientation, NSMenuItem, NSModalResponseOK, NSOpenPanel, NSPasteboard,
    NSPasteboardTypePNG, NSPopUpButton, NSProgressIndicator, NSProgressIndicatorStyle, NSResponder,
    NSSavePanel, NSScrollView, NSStackView, NSStackViewDistribution, NSText, NSTextDelegate,
    NSTextField, NSTextView, NSTextViewDelegate, NSUserInterfaceLayoutOrientation, NSView,
};
use objc2_foundation::{
    NSArray, NSData, NSDictionary, NSEdgeInsets, NSError, NSNotification, NSObject,
    NSObjectProtocol, NSOperationQueue, NSRect, NSString, NSURL,
};
use objc2_uniform_type_identifiers::{UTTypeImage, UTTypePNG};

use super::controls::{button, label, pin, stack};
use super::dragged_out::ResultImageView;
use crate::explanation::explanation;
use crate::text::{format, number, tr};
use crate::{Paste, ReceivedImage, Sharing};

/// The cover image, as far as it got.
enum Cover {
    None,
    Opening,
    Ready(CoverImage),
    Failed(HideError),
}

/// Why Ocultar cannot go ahead yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Blocker {
    NoCover,
    CoverTooSmall,
    EmptyMessage,
    TooLong { by: usize },
}

pub(crate) struct Ivars {
    hide: Hide,
    /// Counts the covers chosen and the new starts: an answer from a thread is used only if
    /// nothing newer happened since it was asked.
    generation: Cell<u64>,
    cover: RefCell<Cover>,
    hiding: Cell<bool>,
    failure: Cell<Option<HideError>>,
    /// The image written, once it gave the message back.
    result: RefCell<Option<HiddenImage>>,
    /// Whether the result has left the app. From then on the message is done with.
    delivered: Cell<bool>,
    /// Partilhar of the result shown, with its copy of the image.
    sharing: RefCell<Option<Retained<Sharing>>>,

    editor: Retained<NSStackView>,
    cover_image: Retained<NSImageView>,
    cover_spinner: Retained<NSProgressIndicator>,
    cover_status: Retained<NSTextField>,
    cover_size: Retained<NSTextField>,
    cover_reduced: Retained<NSTextField>,
    recipient: Retained<NSPopUpButton>,
    text: Retained<NSTextView>,
    space: Retained<NSTextField>,
    hide_button: Retained<NSButton>,
    hide_spinner: Retained<NSProgressIndicator>,
    hide_failure: Retained<NSTextField>,

    result_view: Retained<NSStackView>,
    result_image: Retained<ResultImageView>,
    result_size: Retained<NSTextField>,
    copy: Retained<NSButton>,
    new_message: Retained<NSButton>,
    save_failure: Retained<NSTextField>,
}

define_class!(
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HIDEHideView"]
    #[ivars = Ivars]
    pub(crate) struct HideView;

    impl HideView {
        /// Ficheiro → Abrir… (⌘O), which the window passes on to the section shown.
        #[unsafe(method(openDocument:))]
        fn open_document(&self, _sender: Option<&AnyObject>) {
            self.choose_cover();
        }

        /// Ficheiro → Guardar… (⌘S), which the window passes on to the section shown.
        #[unsafe(method(saveDocument:))]
        fn save_document(&self, _sender: Option<&AnyObject>) {
            self.save_result();
        }

        #[unsafe(method(chooseCover:))]
        fn choose_cover_clicked(&self, _sender: Option<&AnyObject>) {
            self.choose_cover();
        }

        #[unsafe(method(hideMessage:))]
        fn hide_message_clicked(&self, _sender: Option<&AnyObject>) {
            self.hide_message();
        }

        #[unsafe(method(saveResult:))]
        fn save_result_clicked(&self, _sender: Option<&AnyObject>) {
            self.save_result();
        }

        #[unsafe(method(closeResult:))]
        fn close_result_clicked(&self, _sender: Option<&AnyObject>) {
            self.close_result();
        }

        #[unsafe(method(newMessage:))]
        fn new_message_clicked(&self, _sender: Option<&AnyObject>) {
            self.start_over();
        }

        #[unsafe(method(copyResult:))]
        fn copy_result_clicked(&self, _sender: Option<&AnyObject>) {
            self.copy_result();
        }

        #[unsafe(method(shareResult:))]
        fn share_result_clicked(&self, sender: Option<&NSView>) {
            if let Some(button) = sender {
                self.share_result(button);
            }
        }

        /// Editar → Colar (⌘V) while the message is not being written, which the window passes
        /// on to the section shown: the image on the clipboard is the cover.
        #[unsafe(method(paste:))]
        fn paste(&self, _sender: Option<&AnyObject>) {
            self.paste_cover();
        }

        #[unsafe(method(validateMenuItem:))]
        fn validate_menu_item(&self, item: &NSMenuItem) -> bool {
            let showing_result = !self.ivars().result_view.isHidden();
            match item.action() {
                Some(action) if action == sel!(saveDocument:) => showing_result,
                Some(action) if action == sel!(openDocument:) => !showing_result,
                Some(action) if action == sel!(paste:) => {
                    Paste::in_ocultar(&NSPasteboard::generalPasteboard(), false) == Paste::Cover
                        && self.takes_a_cover()
                }
                _ => true,
            }
        }
    }

    unsafe impl NSObjectProtocol for HideView {}

    /// An image dragged onto the section, from Finder, Fotografias or any other app.
    unsafe impl NSDraggingDestination for HideView {
        #[unsafe(method(draggingEntered:))]
        fn dragging_entered(&self, sender: &ProtocolObject<dyn NSDraggingInfo>) -> NSDragOperation {
            self.cover_drag_operation(&sender.draggingPasteboard())
        }

        #[unsafe(method(performDragOperation:))]
        fn perform_drag_operation(&self, sender: &ProtocolObject<dyn NSDraggingInfo>) -> bool {
            self.drop_cover(&sender.draggingPasteboard())
        }
    }

    unsafe impl NSTextDelegate for HideView {
        #[unsafe(method(textDidChange:))]
        fn text_did_change(&self, _notification: &NSNotification) {
            self.update();
        }
    }

    unsafe impl NSTextViewDelegate for HideView {}
);

define_class!(
    /// The message being written. ⌘V pastes words into it, as any text does, and an image goes
    /// to the section as the cover ([`Paste::in_ocultar`]); so does an image dropped on it.
    #[unsafe(super(NSTextView, NSText, NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HIDEMessageEditor"]
    struct MessageEditor;

    impl MessageEditor {
        #[unsafe(method(paste:))]
        fn paste(&self, sender: Option<&AnyObject>) {
            match self.section_for(&NSPasteboard::generalPasteboard()) {
                Some(section) => section.paste_cover(),
                // SAFETY: NSTextView answers paste:, which takes the sender.
                None => unsafe { msg_send![super(self), paste: sender] },
            }
        }

        #[unsafe(method(validateMenuItem:))]
        fn validate_menu_item(&self, item: &NSMenuItem) -> bool {
            let cover = (item.action() == Some(sel!(paste:)))
                .then(|| self.section_for(&NSPasteboard::generalPasteboard()))
                .flatten();
            match cover {
                Some(section) => section.takes_a_cover(),
                // SAFETY: NSTextView validates its own items.
                None => unsafe { msg_send![super(self), validateMenuItem: item] },
            }
        }

        #[unsafe(method(draggingEntered:))]
        fn dragging_entered(&self, sender: &ProtocolObject<dyn NSDraggingInfo>) -> NSDragOperation {
            let pasteboard = sender.draggingPasteboard();
            match self.section_for_drag(&pasteboard) {
                Some(section) => section.cover_drag_operation(&pasteboard),
                // SAFETY: NSTextView is a dragging destination.
                None => unsafe { msg_send![super(self), draggingEntered: sender] },
            }
        }

        #[unsafe(method(draggingUpdated:))]
        fn dragging_updated(&self, sender: &ProtocolObject<dyn NSDraggingInfo>) -> NSDragOperation {
            let pasteboard = sender.draggingPasteboard();
            match self.section_for_drag(&pasteboard) {
                Some(section) => section.cover_drag_operation(&pasteboard),
                // SAFETY: NSTextView is a dragging destination.
                None => unsafe { msg_send![super(self), draggingUpdated: sender] },
            }
        }

        #[unsafe(method(prepareForDragOperation:))]
        fn prepare_for_drag_operation(&self, sender: &ProtocolObject<dyn NSDraggingInfo>) -> bool {
            match self.section_for_drag(&sender.draggingPasteboard()) {
                Some(section) => section.takes_a_cover(),
                // SAFETY: NSTextView is a dragging destination.
                None => unsafe { msg_send![super(self), prepareForDragOperation: sender] },
            }
        }

        #[unsafe(method(performDragOperation:))]
        fn perform_drag_operation(&self, sender: &ProtocolObject<dyn NSDraggingInfo>) -> bool {
            let pasteboard = sender.draggingPasteboard();
            match self.section_for_drag(&pasteboard) {
                Some(section) => section.drop_cover(&pasteboard),
                // SAFETY: NSTextView is a dragging destination.
                None => unsafe { msg_send![super(self), performDragOperation: sender] },
            }
        }

        #[unsafe(method(concludeDragOperation:))]
        fn conclude_drag_operation(&self, sender: Option<&ProtocolObject<dyn NSDraggingInfo>>) {
            if !self.is_cover_drag(sender) {
                // SAFETY: NSTextView is a dragging destination.
                unsafe { msg_send![super(self), concludeDragOperation: sender] }
            }
        }

        #[unsafe(method(draggingExited:))]
        fn dragging_exited(&self, sender: Option<&ProtocolObject<dyn NSDraggingInfo>>) {
            if !self.is_cover_drag(sender) {
                // SAFETY: NSTextView is a dragging destination.
                unsafe { msg_send![super(self), draggingExited: sender] }
            }
        }
    }
);

impl MessageEditor {
    /// The section, when what `pasteboard` brings is its cover rather than words for the message.
    fn section_for(&self, pasteboard: &NSPasteboard) -> Option<Retained<HideView>> {
        if Paste::in_ocultar(pasteboard, true) != Paste::Cover {
            return None;
        }
        self.section()
    }

    /// The same for a drop, which can also be a file promised by Fotografias.
    fn section_for_drag(&self, pasteboard: &NSPasteboard) -> Option<Retained<HideView>> {
        if promised(pasteboard).is_some() {
            return self.section();
        }
        self.section_for(pasteboard)
    }

    fn is_cover_drag(&self, sender: Option<&ProtocolObject<dyn NSDraggingInfo>>) -> bool {
        sender.is_some_and(|s| self.section_for_drag(&s.draggingPasteboard()).is_some())
    }

    fn section(&self) -> Option<Retained<HideView>> {
        // SAFETY: the views of the window are alive while it handles an event.
        let mut view = unsafe { self.superview() };
        while let Some(current) = view {
            match current.downcast::<HideView>() {
                Ok(section) => return Some(section),
                // SAFETY: as above.
                Err(current) => view = unsafe { current.superview() },
            }
        }
        None
    }
}

pub(super) fn view(mtm: MainThreadMarker) -> Retained<NSView> {
    Retained::into_super(HideView::new(mtm))
}

impl HideView {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        // The cover, on one side.
        let cover_image = NSImageView::new(mtm);
        cover_image.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
        cover_image.setAccessibilityLabel(Some(&tr("Imagem de cobertura")));
        let cover_spinner = spinner(mtm);
        let cover_status = label(&NSString::new(), true, mtm);
        let cover_size = label(&NSString::new(), false, mtm);
        let cover_reduced = label(&NSString::new(), true, mtm);
        cover_reduced.setFont(Some(&NSFont::systemFontOfSize(
            NSFont::smallSystemFontSize(),
        )));

        // What is hidden and for whom, on the other.
        let recipient =
            NSPopUpButton::initWithFrame_pullsDown(NSPopUpButton::alloc(mtm), NSRect::ZERO, false);
        recipient.addItemWithTitle(&tr("Qualquer pessoa"));
        recipient.setAccessibilityLabel(Some(&tr("Para")));

        // SAFETY: the factory makes a text view of the class it is sent to, in a scroll view.
        let scroll: Retained<NSScrollView> =
            unsafe { msg_send![MessageEditor::class(), scrollableTextView] };
        let text: Retained<NSTextView> = scroll
            .documentView()
            .and_then(|view| view.downcast::<MessageEditor>().ok())
            .map(Retained::into_super)
            .expect("a scrollable text view holds the message editor");
        text.setRichText(false);
        text.setAllowsUndo(true);
        // What is written is what is hidden: nothing is corrected or replaced on the way.
        text.setAutomaticSpellingCorrectionEnabled(false);
        text.setAutomaticTextReplacementEnabled(false);
        text.setFont(Some(&NSFont::systemFontOfSize(NSFont::systemFontSize())));
        text.setAccessibilityLabel(Some(&tr("Mensagem")));
        let space = label(&NSString::new(), true, mtm);
        let hide_button = button(&tr("Ocultar mensagem"), sel!(hideMessage:), mtm);
        let hide_spinner = spinner(mtm);
        let hide_failure = label(&NSString::new(), false, mtm);
        hide_failure.setTextColor(Some(&NSColor::systemRedColor()));

        // The result.
        let result_image = ResultImageView::new(mtm);
        result_image.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
        result_image.setAccessibilityLabel(Some(&tr("Imagem com a mensagem oculta")));
        let result_size = label(&NSString::new(), true, mtm);
        let copy = button(&tr("Copiar"), sel!(copyResult:), mtm);
        let new_message = button(&tr("Nova mensagem"), sel!(newMessage:), mtm);
        let save_failure = label(&tr("Não foi possível guardar a imagem."), false, mtm);
        save_failure.setTextColor(Some(&NSColor::systemRedColor()));

        let editor = stack(&[], NSUserInterfaceLayoutOrientation::Horizontal, mtm);
        let result_view = stack(&[], NSUserInterfaceLayoutOrientation::Horizontal, mtm);
        let this = Self::alloc(mtm).set_ivars(Ivars {
            hide: Hide::new(ImageIODecoder),
            generation: Cell::new(0),
            cover: RefCell::new(Cover::None),
            hiding: Cell::new(false),
            failure: Cell::new(None),
            result: RefCell::new(None),
            delivered: Cell::new(false),
            sharing: RefCell::new(None),
            editor,
            cover_image,
            cover_spinner,
            cover_status,
            cover_size,
            cover_reduced,
            recipient,
            text,
            space,
            hide_button,
            hide_spinner,
            hide_failure,
            result_view,
            result_image,
            result_size,
            copy,
            new_message,
            save_failure,
        });
        // SAFETY: initWithFrame: is NSView's designated initialiser.
        let this: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: NSRect::ZERO] };
        let ivars = this.ivars();
        ivars
            .text
            .setDelegate(Some(ProtocolObject::from_ref(&*this)));

        let choose = button(&tr("Escolher imagem…"), sel!(chooseCover:), mtm);
        let save = button(&tr("Guardar…"), sel!(saveResult:), mtm);
        let share = button(&tr("Partilhar"), sel!(shareResult:), mtm);
        let close = button(&tr("Fechar"), sel!(closeResult:), mtm);
        // Esc closes the result, as it leaves a sheet.
        close.setKeyEquivalent(&NSString::from_str("\u{1b}"));
        for control in [
            &choose,
            &ivars.hide_button,
            &save,
            &ivars.copy,
            &share,
            &close,
            &ivars.new_message,
        ] {
            // SAFETY: the view answers the buttons' actions, and keeps them alive.
            unsafe { control.setTarget(Some(&this)) };
        }

        let vertical = NSUserInterfaceLayoutOrientation::Vertical;
        let horizontal = NSUserInterfaceLayoutOrientation::Horizontal;

        // Ocultar: the cover on one side; whom it is for, the message and the button on the other.
        let status_row = stack(
            &[&ivars.cover_spinner, &ivars.cover_status],
            horizontal,
            mtm,
        );
        let cover_column = stack(
            &[
                &ivars.cover_image,
                &status_row,
                &ivars.cover_size,
                &ivars.cover_reduced,
                &choose,
            ],
            vertical,
            mtm,
        );
        cover_column.setAlignment(NSLayoutAttribute::Leading);
        image_box(&ivars.cover_image, &cover_column);

        let recipient_row = stack(
            &[&label(&tr("Para"), false, mtm), &ivars.recipient],
            horizontal,
            mtm,
        );
        let hide_row = stack(&[&ivars.hide_button, &ivars.hide_spinner], horizontal, mtm);
        let message_column = stack(
            &[
                &recipient_row,
                &label(
                    &tr("Qualquer pessoa com a imagem consegue extrair uma mensagem aberta."),
                    true,
                    mtm,
                ),
                &label(&tr("Mensagem"), false, mtm),
                &scroll,
                &ivars.space,
                &hide_row,
                &ivars.hide_failure,
            ],
            vertical,
            mtm,
        );
        message_column.setAlignment(NSLayoutAttribute::Leading);
        for constraint in [
            scroll
                .widthAnchor()
                .constraintEqualToAnchor(&message_column.widthAnchor()),
            scroll
                .heightAnchor()
                .constraintGreaterThanOrEqualToConstant(160.0),
        ] {
            constraint.setActive(true);
        }
        columns(&ivars.editor, &[&cover_column, &message_column]);

        // The result: the image on one side, what to do with it on the other.
        let image_column = stack(&[&ivars.result_image, &ivars.result_size], vertical, mtm);
        image_column.setAlignment(NSLayoutAttribute::Leading);
        image_box(&ivars.result_image, &image_column);
        let title = NSTextField::labelWithString(&tr("Mensagem oculta"), mtm);
        title.setFont(Some(&NSFont::boldSystemFontOfSize(
            NSFont::systemFontSize() + 4.0,
        )));
        let actions_column = stack(
            &[
                &title,
                &save,
                &ivars.copy,
                &share,
                &ivars.new_message,
                &close,
                &ivars.save_failure,
            ],
            vertical,
            mtm,
        );
        actions_column.setAlignment(NSLayoutAttribute::Leading);
        columns(&ivars.result_view, &[&image_column, &actions_column]);

        for page in [&ivars.editor, &ivars.result_view] {
            this.addSubview(page);
            pin(page, &this);
        }
        let types = ReceivedImage::dragged_types().to_vec();
        let promises = NSFilePromiseReceiver::readableDraggedTypes().to_vec();
        this.registerForDraggedTypes(&NSArray::from_retained_slice(&[types, promises].concat()));
        let weak = Weak::from_retained(&this);
        ivars.result_image.on_dragged_out(move || {
            if let Some(view) = weak.load() {
                view.delivered();
            }
        });
        this.start_over();
        this
    }

    fn choose_cover(&self) {
        if !self.ivars().result_view.isHidden() {
            return;
        }
        let panel = NSOpenPanel::openPanel(self.mtm());
        // SAFETY: a constant of UniformTypeIdentifiers: any image the system opens, HEIC included.
        let types = unsafe { objc2_foundation::NSArray::from_slice(&[UTTypeImage]) };
        panel.setAllowedContentTypes(&types);
        if panel.runModal() != NSModalResponseOK {
            return;
        }
        if let Some(path) = panel.URL().and_then(|url| url.path()) {
            let path = PathBuf::from(path.to_string());
            self.open_cover(move || std::fs::read(path).ok());
        }
    }

    /// Whether a cover can be chosen now: not while the result is shown.
    fn takes_a_cover(&self) -> bool {
        self.ivars().result_view.isHidden()
    }

    /// The image on the clipboard as the cover.
    fn paste_cover(&self) {
        if !self.takes_a_cover() {
            return;
        }
        if let Some(image) = ReceivedImage::from_pasteboard(&NSPasteboard::generalPasteboard()) {
            self.open_cover(move || image.read().ok());
        }
    }

    fn cover_drag_operation(&self, pasteboard: &NSPasteboard) -> NSDragOperation {
        let image = ReceivedImage::is_offered_by(pasteboard) || promised(pasteboard).is_some();
        if image && self.takes_a_cover() {
            NSDragOperation::Copy
        } else {
            NSDragOperation::None
        }
    }

    /// The image dropped as the cover: the file itself, as Finder gives it; else the file a
    /// promise brings, as Fotografias gives it; else the image's data.
    fn drop_cover(&self, pasteboard: &NSPasteboard) -> bool {
        if !self.takes_a_cover() {
            return false;
        }
        let image = ReceivedImage::from_pasteboard(pasteboard);
        if !matches!(image, Some(ReceivedImage::File(_)))
            && let Some(promise) = promised(pasteboard)
        {
            self.receive_promise(&promise);
            return true;
        }
        match image {
            Some(image) => {
                self.open_cover(move || image.read().ok());
                true
            }
            None => false,
        }
    }

    /// The file a promise brings, written by the app it came from into a folder of the app's
    /// temporary folder, and removed there once it is read.
    fn receive_promise(&self, promise: &NSFilePromiseReceiver) {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let folder = std::env::temp_dir().join("Capa").join(format!(
            "{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        if std::fs::create_dir_all(&folder).is_err() {
            self.open_cover(|| None);
            return;
        }
        let (sender, received) = mpsc::channel::<Option<PathBuf>>();
        let sender = Mutex::new(Some(sender));
        // The reader runs on the queue given, once the file is there (or could not be).
        let reader = block2::RcBlock::new(move |url: NonNull<NSURL>, error: *mut NSError| {
            // SAFETY: AppKit gives the URL of the file received.
            let url = unsafe { url.as_ref() };
            let path = error
                .is_null()
                .then(|| url.path())
                .flatten()
                .map(|path| PathBuf::from(path.to_string()));
            if let Some(sender) = sender.lock().ok().and_then(|mut s| s.take()) {
                let _ = sender.send(path);
            }
        });
        let destination = NSURL::fileURLWithPath(&NSString::from_str(&folder.to_string_lossy()));
        // SAFETY: no options; the reader takes the URL and the error, on a queue of its own.
        unsafe {
            promise.receivePromisedFilesAtDestination_options_operationQueue_reader(
                &destination,
                &NSDictionary::new(),
                &NSOperationQueue::new(),
                &reader,
            );
        }
        self.open_cover(move || {
            let file = received
                .recv_timeout(Duration::from_secs(120))
                .ok()
                .flatten();
            let bytes = file.and_then(|file| std::fs::read(file).ok());
            let _ = std::fs::remove_dir_all(&folder);
            bytes
        });
    }

    /// Opens what `load` gives as the cover: the file chosen, or (ticket #9) an image dragged or
    /// pasted. `load` and the opening run off the main thread; `None` from `load` means the
    /// image never reached the engine. A newer choice replaces this one.
    pub(super) fn open_cover(&self, load: impl FnOnce() -> Option<Vec<u8>> + Send + 'static) {
        let ivars = self.ivars();
        let generation = self.next_generation();
        ivars.cover.replace(Cover::Opening);
        ivars.failure.set(None);
        ivars.cover_image.setImage(None);
        self.update();

        let this = Arc::new(MainThreadBound::new(self.retain(), self.mtm()));
        let hide = ivars.hide.clone();
        std::thread::spawn(move || {
            let Some(file) = load() else {
                // The file never reached the engine.
                on_main(&this, generation, |view| {
                    view.ivars()
                        .cover
                        .replace(Cover::Failed(HideError::InvalidImage));
                    view.update();
                });
                return;
            };
            let opened = match hide.cover(&file) {
                Ok(cover) => Cover::Ready(cover),
                Err(error) => Cover::Failed(error),
            };
            on_main(&this, generation, move |view| {
                if matches!(opened, Cover::Ready(_)) {
                    view.ivars().cover_image.setImage(image(&file).as_deref());
                }
                view.ivars().cover.replace(opened);
                view.update();
            });
        });
    }

    fn hide_message(&self) {
        let ivars = self.ivars();
        if self.blocker().is_some() || ivars.hiding.get() {
            return;
        }
        let cover = match &*ivars.cover.borrow() {
            Cover::Ready(cover) => cover.clone(),
            _ => return,
        };
        let text = ivars.text.string().to_string();
        let generation = ivars.generation.get();
        ivars.hiding.set(true);
        ivars.failure.set(None);
        self.update();

        let this = Arc::new(MainThreadBound::new(self.retain(), self.mtm()));
        let hide = ivars.hide.clone();
        std::thread::spawn(move || {
            let hidden = hide.hide(&text, &cover);
            on_main(&this, generation, move |view| {
                let ivars = view.ivars();
                ivars.hiding.set(false);
                match hidden {
                    Ok(hidden) => view.show_result(hidden),
                    Err(error) => ivars.failure.set(Some(error)),
                }
                view.update();
            });
        });
    }

    fn show_result(&self, hidden: HiddenImage) {
        let ivars = self.ivars();
        ivars.result_image.setImage(image(&hidden.png).as_deref());
        ivars.result_size.setStringValue(&format(
            &tr(
                "%@ × %@ px. Envie-a como fotografia: a mensagem resiste ao envio, mas perde-se se a imagem for recortada, editada ou redimensionada.",
            ),
            &[number(hidden.size.width), number(hidden.size.height)],
        ));
        ivars
            .result_image
            .set_png(Some((hidden.png.clone(), file_name())));
        ivars.result.replace(Some(hidden));
        ivars.delivered.set(false);
        self.discard_sharing();
        ivars.copy.setTitle(&tr("Copiar"));
        ivars.new_message.setHidden(true);
        ivars.save_failure.setHidden(true);
        ivars.editor.setHidden(true);
        ivars.result_view.setHidden(false);
    }

    /// The PNG of the result shown, for whatever takes it out of the app: «Guardar…» here, and
    /// dragging, Partilhar and Copiar (ticket #9), which then call [`Self::delivered`].
    pub(super) fn result_png(&self) -> Option<Vec<u8>> {
        if self.ivars().result_view.isHidden() {
            return None;
        }
        self.ivars().result.borrow().as_ref().map(|r| r.png.clone())
    }

    /// «Guardar…»: the PNG itself, named «imagem.png» in the language of the app.
    fn save_result(&self) {
        let ivars = self.ivars();
        let Some(png) = self.result_png() else {
            return;
        };
        let panel = NSSavePanel::savePanel(self.mtm());
        // SAFETY: a constant of UniformTypeIdentifiers.
        let types = unsafe { objc2_foundation::NSArray::from_slice(&[UTTypePNG]) };
        panel.setAllowedContentTypes(&types);
        panel.setNameFieldStringValue(&NSString::from_str(&file_name()));
        if panel.runModal() != NSModalResponseOK {
            return;
        }
        let Some(path) = panel.URL().and_then(|url| url.path()) else {
            return;
        };
        let saved = std::fs::write(path.to_string(), png).is_ok();
        ivars.save_failure.setHidden(saved);
        if saved {
            self.delivered();
        }
    }

    /// «Copiar»: the PNG on the clipboard, and nothing else.
    fn copy_result(&self) {
        let Some(png) = self.result_png() else {
            return;
        };
        let pasteboard = NSPasteboard::generalPasteboard();
        pasteboard.clearContents();
        // SAFETY: a constant of AppKit.
        let copied = pasteboard.setData_forType(Some(&NSData::with_bytes(&png)), unsafe {
            NSPasteboardTypePNG
        });
        if copied {
            self.ivars().copy.setTitle(&tr("Copiado"));
            self.delivered();
        }
    }

    /// «Partilhar»: the services that take the PNG file, under the button. The image has left
    /// only once a service says it shared it.
    fn share_result(&self, button: &NSView) {
        let Some(png) = self.result_png() else {
            return;
        };
        self.discard_sharing();
        let weak = Weak::from_retained(&self.retain());
        let generation = self.ivars().generation.get();
        let shared = move || {
            if let Some(view) = weak.load()
                && view.ivars().generation.get() == generation
            {
                view.delivered();
            }
        };
        if let Ok(sharing) = Sharing::new(&png, shared, self.mtm()) {
            sharing.show(button);
            self.ivars().sharing.replace(Some(sharing));
        }
    }

    /// The copy Partilhar wrote, removed.
    fn discard_sharing(&self) {
        if let Some(sharing) = self.ivars().sharing.take() {
            sharing.discard();
        }
    }

    /// The result left the app (saved, dragged out, copied or shared): from now on, closing it
    /// starts a new message, and «Nova mensagem» is there.
    pub(super) fn delivered(&self) {
        let ivars = self.ivars();
        if ivars.result.borrow().is_none() {
            return;
        }
        ivars.delivered.set(true);
        ivars.new_message.setHidden(false);
    }

    /// «Fechar» on the result. Once the image has left the app, Ocultar starts again from
    /// nothing; before that, the cover and the message are kept to be changed.
    fn close_result(&self) {
        let ivars = self.ivars();
        if ivars.delivered.get() {
            self.start_over();
            return;
        }
        ivars.result.replace(None);
        ivars.result_image.setImage(None);
        ivars.result_image.set_png(None);
        self.discard_sharing();
        ivars.result_view.setHidden(true);
        ivars.editor.setHidden(false);
        self.update();
    }

    /// No cover, no message, anyone as the recipient, and no result.
    fn start_over(&self) {
        let ivars = self.ivars();
        self.next_generation();
        ivars.cover.replace(Cover::None);
        ivars.cover_image.setImage(None);
        ivars.text.setString(&NSString::new());
        ivars.recipient.selectItemAtIndex(0);
        ivars.hiding.set(false);
        ivars.failure.set(None);
        ivars.result.replace(None);
        ivars.result_image.setImage(None);
        ivars.result_image.set_png(None);
        self.discard_sharing();
        ivars.delivered.set(false);
        ivars.result_view.setHidden(true);
        ivars.editor.setHidden(false);
        self.update();
    }

    fn next_generation(&self) -> u64 {
        let generation = self.ivars().generation.get() + 1;
        self.ivars().generation.set(generation);
        generation
    }

    fn capacity(&self) -> Option<usize> {
        match &*self.ivars().cover.borrow() {
            Cover::Ready(cover) => Some(cover.open_capacity()),
            _ => None,
        }
    }

    fn text_bytes(&self) -> usize {
        self.ivars().text.string().to_string().len()
    }

    /// Why Ocultar cannot go ahead yet, or `None` when it can.
    fn blocker(&self) -> Option<Blocker> {
        let Some(capacity) = self.capacity() else {
            return Some(Blocker::NoCover);
        };
        let bytes = self.text_bytes();
        if capacity == 0 {
            Some(Blocker::CoverTooSmall)
        } else if bytes == 0 {
            Some(Blocker::EmptyMessage)
        } else if bytes > capacity {
            Some(Blocker::TooLong {
                by: bytes - capacity,
            })
        } else {
            None
        }
    }

    /// Shows the state of Ocultar: the cover, the space and whether it can go ahead.
    fn update(&self) {
        let ivars = self.ivars();
        let cover = ivars.cover.borrow();
        let opening = matches!(*cover, Cover::Opening);
        let status = match &*cover {
            Cover::None => Some(tr("Escolha a imagem que vai levar a mensagem.")),
            Cover::Opening => Some(tr("A abrir a imagem…")),
            Cover::Ready(_) => None,
            Cover::Failed(error) => Some(explanation(*error)),
        };
        ivars
            .cover_status
            .setTextColor(Some(&*if matches!(*cover, Cover::Failed(_)) {
                NSColor::labelColor()
            } else {
                NSColor::secondaryLabelColor()
            }));
        ivars
            .cover_status
            .setStringValue(status.as_deref().unwrap_or(&NSString::new()));
        ivars.cover_status.setHidden(status.is_none());
        animate(&ivars.cover_spinner, opening);
        ivars
            .cover_image
            .setHidden(!matches!(*cover, Cover::Ready(_)));
        match &*cover {
            Cover::Ready(image) => {
                let size = image.size();
                ivars.cover_size.setStringValue(&format(
                    &tr("%@ × %@ px"),
                    &[number(size.width), number(size.height)],
                ));
                let original = image.original_size();
                ivars.cover_reduced.setStringValue(&format(
                    &tr("Reduzida de %@ × %@ px"),
                    &[number(original.width), number(original.height)],
                ));
                ivars.cover_size.setHidden(false);
                ivars.cover_reduced.setHidden(!image.is_reduced());
            }
            _ => {
                ivars.cover_size.setHidden(true);
                ivars.cover_reduced.setHidden(true);
            }
        }
        drop(cover);

        let capacity = number(self.capacity().unwrap_or(0));
        let bytes = number(self.text_bytes());
        let blocker = self.blocker();
        let space = match blocker {
            Some(Blocker::NoCover) => {
                tr("Escolha uma imagem de cobertura para ver o espaço disponível.")
            }
            Some(Blocker::CoverTooSmall) => {
                tr("Esta imagem é demasiado pequena para levar uma mensagem.")
            }
            Some(Blocker::EmptyMessage) => format(
                &tr("Escreva a mensagem a ocultar. Cabem %@ bytes nesta imagem."),
                &[capacity],
            ),
            Some(Blocker::TooLong { by }) => format(
                &tr("%@ de %@ bytes: a mensagem tem %@ a mais para esta imagem."),
                &[bytes, capacity, number(by)],
            ),
            None => format(&tr("%@ de %@ bytes"), &[bytes, capacity]),
        };
        let wrong = matches!(
            blocker,
            Some(Blocker::CoverTooSmall | Blocker::TooLong { .. })
        );
        ivars.space.setStringValue(&space);
        ivars.space.setTextColor(Some(&*if wrong {
            NSColor::systemRedColor()
        } else {
            NSColor::secondaryLabelColor()
        }));

        let hiding = ivars.hiding.get();
        ivars.hide_button.setEnabled(blocker.is_none() && !hiding);
        animate(&ivars.hide_spinner, hiding);
        let failure = ivars.failure.get();
        if let Some(error) = failure {
            ivars.hide_failure.setStringValue(&explanation(error));
        }
        ivars.hide_failure.setHidden(failure.is_none());
    }
}

/// The name the result gets where it is saved or dropped: «imagem.png» in the language of the app.
fn file_name() -> String {
    format!("{}.png", tr("imagem"))
}

/// The first file a drop promises, as Fotografias gives its photos.
fn promised(pasteboard: &NSPasteboard) -> Option<Retained<NSFilePromiseReceiver>> {
    let classes: [&AnyClass; 1] = [NSFilePromiseReceiver::class()];
    // SAFETY: the pasteboard makes objects of the classes given, with no options.
    let objects =
        unsafe { pasteboard.readObjectsForClasses_options(&NSArray::from_slice(&classes), None) }?;
    objects
        .to_vec()
        .into_iter()
        .find_map(|object| object.downcast::<NSFilePromiseReceiver>().ok())
}

/// Runs `work` on the main thread with the view, unless something newer happened meanwhile.
fn on_main(
    view: &Arc<MainThreadBound<Retained<HideView>>>,
    generation: u64,
    work: impl FnOnce(&HideView) + Send + 'static,
) {
    let view = Arc::clone(view);
    DispatchQueue::main().exec_async(move || {
        let mtm = MainThreadMarker::new().expect("the main queue runs on the main thread");
        let view = view.get(mtm);
        if view.ivars().generation.get() == generation {
            work(view);
        }
    });
}

fn image(file: &[u8]) -> Option<Retained<NSImage>> {
    NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(file))
}

fn spinner(mtm: MainThreadMarker) -> Retained<NSProgressIndicator> {
    let spinner = NSProgressIndicator::new(mtm);
    spinner.setStyle(NSProgressIndicatorStyle::Spinning);
    spinner.setDisplayedWhenStopped(false);
    spinner
}

fn animate(spinner: &NSProgressIndicator, on: bool) {
    // SAFETY: a nil sender is allowed.
    unsafe {
        if on {
            spinner.startAnimation(None);
        } else {
            spinner.stopAnimation(None);
        }
    }
    spinner.setHidden(!on);
}

/// The image as wide as its column, at a fixed height.
fn image_box(image: &NSImageView, column: &NSStackView) {
    // An image view asks for the image's own size, and a photo's pixels would push the columns
    // past the window: it takes the box it is given and scales the image into it.
    for orientation in [
        NSLayoutConstraintOrientation::Horizontal,
        NSLayoutConstraintOrientation::Vertical,
    ] {
        image.setContentCompressionResistancePriority_forOrientation(250.0, orientation);
    }
    for constraint in [
        image
            .widthAnchor()
            .constraintEqualToAnchor(&column.widthAnchor()),
        image.heightAnchor().constraintEqualToConstant(240.0),
    ] {
        constraint.setActive(true);
    }
}

/// Two columns side by side, as on a wide iPad.
fn columns(row: &NSStackView, views: &[&NSStackView]) {
    for view in views {
        row.addArrangedSubview(view);
        // A wrapping label otherwise asks for its whole text on one line, and pushes the
        // columns past the window.
        let items = view.arrangedSubviews();
        for index in 0..items.count() {
            items
                .objectAtIndex(index)
                .widthAnchor()
                .constraintLessThanOrEqualToAnchor(&view.widthAnchor())
                .setActive(true);
        }
    }
    row.setDistribution(NSStackViewDistribution::FillEqually);
    row.setAlignment(NSLayoutAttribute::Top);
    row.setSpacing(24.0);
    row.setEdgeInsets(NSEdgeInsets {
        top: 20.0,
        left: 20.0,
        bottom: 20.0,
        right: 20.0,
    });
}
