//! Extrair: the message a cover image carries. An image goes in, with ⌘O or «Escolher imagem…»,
//! dragged onto the section, pasted with ⌘V, dropped on the Dock icon or opened with «Abrir com»,
//! and the message, or the reason there is none, comes out. Nothing is asked in between.
//!
//! The image is read and extracted on a thread of its own, so the window keeps responding; the
//! result comes back to the main thread, where only the newest image's is shown.

use std::cell::Cell;
use std::sync::Arc;

use dispatch2::{DispatchQueue, MainThreadBound};
use hide_core::{Hide, HideError};
use hide_macos::ImageIODecoder;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject, Sel};
use objc2::{
    AllocAnyThread, ClassType, DefinedClass, MainThreadMarker, MainThreadOnly, Message,
    define_class, msg_send, sel,
};
use objc2_app_kit::{
    NSAccessibility, NSButton, NSColor, NSDragOperation, NSDraggingDestination, NSDraggingInfo,
    NSFont, NSImage, NSImageScaling, NSImageView, NSLayoutAttribute, NSMenuItem, NSModalResponseOK,
    NSOpenPanel, NSPasteboard, NSPasteboardTypeString, NSProgressIndicator,
    NSProgressIndicatorStyle, NSResponder, NSScrollView, NSSharingServicePicker, NSStackView,
    NSStackViewDistribution, NSText, NSTextField, NSTextView, NSUserInterfaceLayoutOrientation,
    NSView,
};
use objc2_foundation::{
    NSArray, NSData, NSEdgeInsets, NSObject, NSObjectProtocol, NSRect, NSRectEdge, NSString,
};
use objc2_uniform_type_identifiers::{UTTypeJPEG, UTTypePNG};

use crate::ReceivedImage;
use crate::explanation::explanation;
use crate::text::tr;

/// The accessibility identifier of the message's text, as on the iPhone, for the UI tests.
const MESSAGE_IDENTIFIER: &str = "mensagem-extraida";

/// What the section shows beside the image.
enum Outcome {
    Waiting,
    Extracting,
    Message(String),
    Failed(HideError),
}

pub(crate) struct Ivars {
    hide: Hide,
    /// Counts the images chosen: a result is shown only if no newer image was chosen since.
    generation: Cell<u64>,
    image: Retained<NSImageView>,
    spinner: Retained<NSProgressIndicator>,
    status: Retained<NSTextField>,
    message: Retained<NSStackView>,
    text: Retained<NSTextView>,
    copy: Retained<NSButton>,
}

define_class!(
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HIDEExtractView"]
    #[ivars = Ivars]
    pub(crate) struct ExtractView;

    impl ExtractView {
        /// Ficheiro → Abrir… (⌘O), which the window passes on to the section shown.
        #[unsafe(method(openDocument:))]
        fn open_document(&self, _sender: Option<&AnyObject>) {
            self.choose_image();
        }

        #[unsafe(method(chooseImage:))]
        fn choose_image_clicked(&self, _sender: Option<&AnyObject>) {
            self.choose_image();
        }

        #[unsafe(method(copyMessage:))]
        fn copy_message(&self, _sender: Option<&AnyObject>) {
            let text = self.ivars().text.string();
            let pasteboard = NSPasteboard::generalPasteboard();
            pasteboard.clearContents();
            // SAFETY: a constant of AppKit.
            pasteboard.setString_forType(&text, unsafe { NSPasteboardTypeString });
            self.ivars().copy.setTitle(&tr("Copiado"));
        }

        #[unsafe(method(shareMessage:))]
        fn share_message(&self, sender: Option<&NSView>) {
            let Some(button) = sender else { return };
            let text = self.ivars().text.string();
            let items = NSArray::from_retained_slice(&[Retained::into_super(Retained::into_super(text))]);
            // SAFETY: an NSString is one of the items a picker shares.
            let picker = unsafe {
                NSSharingServicePicker::initWithItems(NSSharingServicePicker::alloc(), &items)
            };
            picker.showRelativeToRect_ofView_preferredEdge(button.bounds(), button, NSRectEdge::MinY);
        }

        /// Editar → Colar (⌘V): the image on the clipboard is extracted.
        #[unsafe(method(paste:))]
        fn paste(&self, _sender: Option<&AnyObject>) {
            if let Some(image) = ReceivedImage::from_pasteboard(&NSPasteboard::generalPasteboard()) {
                self.receive(image);
            }
        }

        #[unsafe(method(validateMenuItem:))]
        fn validate_menu_item(&self, item: &NSMenuItem) -> bool {
            match item.action() {
                Some(action) if action == sel!(paste:) => {
                    ReceivedImage::is_offered_by(&NSPasteboard::generalPasteboard())
                }
                _ => true,
            }
        }
    }

    unsafe impl NSObjectProtocol for ExtractView {}

    /// An image dragged onto the section, from Finder, WhatsApp or any other app.
    unsafe impl NSDraggingDestination for ExtractView {
        #[unsafe(method(draggingEntered:))]
        fn dragging_entered(&self, sender: &ProtocolObject<dyn NSDraggingInfo>) -> NSDragOperation {
            if ReceivedImage::is_offered_by(&sender.draggingPasteboard()) {
                NSDragOperation::Copy
            } else {
                NSDragOperation::None
            }
        }

        #[unsafe(method(performDragOperation:))]
        fn perform_drag_operation(&self, sender: &ProtocolObject<dyn NSDraggingInfo>) -> bool {
            let image = ReceivedImage::from_pasteboard(&sender.draggingPasteboard());
            let received = image.is_some();
            if let Some(image) = image {
                self.receive(image);
            }
            received
        }
    }
);

define_class!(
    /// The message's text: selectable, never edited. ⌘V goes on to Extrair, for a new image,
    /// even while the text is selected.
    #[unsafe(super(NSTextView, NSText, NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HIDEMessageTextView"]
    struct MessageTextView;

    impl MessageTextView {
        #[unsafe(method(paste:))]
        fn paste(&self, sender: Option<&AnyObject>) {
            // SAFETY: paste: takes the sender; a responder that does not answer it is skipped.
            unsafe {
                if let Some(next) = self.nextResponder() {
                    next.tryToPerform_with(sel!(paste:), sender);
                }
            }
        }

        #[unsafe(method(validateMenuItem:))]
        fn validate_menu_item(&self, item: &NSMenuItem) -> bool {
            if item.action() == Some(sel!(paste:)) {
                ReceivedImage::is_offered_by(&NSPasteboard::generalPasteboard())
            } else {
                // SAFETY: NSTextView validates its own items.
                unsafe { msg_send![super(self), validateMenuItem: item] }
            }
        }
    }
);

pub(super) fn view(mtm: MainThreadMarker) -> Retained<NSView> {
    Retained::into_super(ExtractView::new(mtm))
}

impl ExtractView {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let image = NSImageView::new(mtm);
        image.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
        image.setAccessibilityLabel(Some(&tr("Imagem escolhida")));
        image.setHidden(true);

        let spinner = NSProgressIndicator::new(mtm);
        spinner.setStyle(NSProgressIndicatorStyle::Spinning);
        spinner.setDisplayedWhenStopped(false);
        let status = NSTextField::wrappingLabelWithString(&NSString::new(), mtm);
        status.setSelectable(true);

        // SAFETY: the factory makes a text view of the class it is sent to, in a scroll view.
        let scroll: Retained<NSScrollView> =
            unsafe { msg_send![MessageTextView::class(), scrollableTextView] };
        let text: Retained<NSTextView> = scroll
            .documentView()
            .and_then(|view| view.downcast::<MessageTextView>().ok())
            .map(Retained::into_super)
            .expect("a scrollable text view holds a message text view");
        // A dragged image goes to the section, not into the text.
        text.unregisterDraggedTypes();
        text.setEditable(false);
        text.setSelectable(true);
        text.setFont(Some(&NSFont::systemFontOfSize(NSFont::systemFontSize())));
        text.setAccessibilityIdentifier(Some(&NSString::from_str(MESSAGE_IDENTIFIER)));

        let copy = button(&tr("Copiar"), sel!(copyMessage:), mtm);
        let share = button(&tr("Partilhar texto"), sel!(shareMessage:), mtm);
        let actions = stack(
            &[&copy, &share],
            NSUserInterfaceLayoutOrientation::Horizontal,
            mtm,
        );
        let message = stack(
            &[&scroll, &actions],
            NSUserInterfaceLayoutOrientation::Vertical,
            mtm,
        );
        message.setAlignment(NSLayoutAttribute::Leading);
        scroll
            .widthAnchor()
            .constraintEqualToAnchor(&message.widthAnchor())
            .setActive(true);
        scroll
            .heightAnchor()
            .constraintGreaterThanOrEqualToConstant(160.0)
            .setActive(true);

        let this = Self::alloc(mtm).set_ivars(Ivars {
            hide: Hide::new(ImageIODecoder),
            generation: Cell::new(0),
            image,
            spinner,
            status,
            message,
            text,
            copy,
        });
        // SAFETY: initWithFrame: is NSView's designated initialiser.
        let this: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: NSRect::ZERO] };
        let ivars = this.ivars();
        for control in [&ivars.copy, &share] {
            // SAFETY: the view answers the buttons' actions, and keeps them alive.
            unsafe { control.setTarget(Some(&this)) };
        }

        let choose = button(&tr("Escolher imagem…"), sel!(chooseImage:), mtm);
        // SAFETY: the view answers chooseImage:.
        unsafe { choose.setTarget(Some(&this)) };
        let chosen = stack(
            &[&ivars.image, &choose],
            NSUserInterfaceLayoutOrientation::Vertical,
            mtm,
        );
        for constraint in [
            ivars
                .image
                .widthAnchor()
                .constraintEqualToAnchor(&chosen.widthAnchor()),
            ivars.image.heightAnchor().constraintEqualToConstant(240.0),
        ] {
            constraint.setActive(true);
        }
        let status_row = stack(
            &[&ivars.spinner, &ivars.status],
            NSUserInterfaceLayoutOrientation::Horizontal,
            mtm,
        );
        let outcome = stack(
            &[&status_row, &ivars.message],
            NSUserInterfaceLayoutOrientation::Vertical,
            mtm,
        );
        outcome.setAlignment(NSLayoutAttribute::Leading);
        ivars
            .message
            .widthAnchor()
            .constraintEqualToAnchor(&outcome.widthAnchor())
            .setActive(true);

        // The image on one side and what it carries on the other, as on a wide iPad.
        let columns = stack(
            &[&chosen, &outcome],
            NSUserInterfaceLayoutOrientation::Horizontal,
            mtm,
        );
        columns.setDistribution(NSStackViewDistribution::FillEqually);
        columns.setAlignment(NSLayoutAttribute::Top);
        columns.setSpacing(24.0);
        columns.setEdgeInsets(NSEdgeInsets {
            top: 20.0,
            left: 20.0,
            bottom: 20.0,
            right: 20.0,
        });
        this.addSubview(&columns);
        pin(&columns, &this);
        this.registerForDraggedTypes(&ReceivedImage::dragged_types());

        this.show(Outcome::Waiting);
        this
    }

    fn choose_image(&self) {
        let panel = NSOpenPanel::openPanel(self.mtm());
        // SAFETY: constants of UniformTypeIdentifiers.
        let types = unsafe { NSArray::from_slice(&[UTTypePNG, UTTypeJPEG]) };
        panel.setAllowedContentTypes(&types);
        if panel.runModal() != NSModalResponseOK {
            return;
        }
        if let Some(image) = panel.URL().and_then(|url| ReceivedImage::from_url(&url)) {
            self.receive(image);
        }
    }

    /// Reads and extracts the image off the main thread. A newer image replaces this one.
    pub(crate) fn receive(&self, image: ReceivedImage) {
        let mtm = self.mtm();
        let generation = self.ivars().generation.get() + 1;
        self.ivars().generation.set(generation);
        self.ivars().image.setImage(None);
        self.ivars().image.setHidden(true);
        self.show(Outcome::Extracting);

        let this = Arc::new(MainThreadBound::new(self.retain(), mtm));
        let hide = self.ivars().hide.clone();
        std::thread::spawn(move || {
            let Ok(file) = image.read() else {
                on_main(&this, generation, |view| {
                    // The file never reached the engine.
                    view.show(Outcome::Failed(HideError::InvalidImage));
                });
                return;
            };
            let file = Arc::new(file);
            let shown = Arc::clone(&file);
            on_main(&this, generation, move |view| view.show_image(&shown));
            let outcome = match hide.extract(&file) {
                Ok(message) => Outcome::Message(message.text),
                Err(error) => Outcome::Failed(error),
            };
            on_main(&this, generation, move |view| view.show(outcome));
        });
    }

    fn show_image(&self, file: &[u8]) {
        let data = NSData::with_bytes(file);
        let image = NSImage::initWithData(NSImage::alloc(), &data);
        self.ivars().image.setImage(image.as_deref());
        self.ivars().image.setHidden(image.is_none());
    }

    fn show(&self, outcome: Outcome) {
        let ivars = self.ivars();
        let status: Option<Retained<NSString>> = match &outcome {
            Outcome::Waiting => Some(tr("Escolha uma imagem para ver a mensagem que ela traz.")),
            Outcome::Extracting => Some(tr("A extrair…")),
            Outcome::Message(_) => None,
            Outcome::Failed(error) => Some(explanation(*error)),
        };
        let secondary = matches!(outcome, Outcome::Waiting | Outcome::Extracting);
        ivars.status.setTextColor(Some(&*if secondary {
            NSColor::secondaryLabelColor()
        } else {
            NSColor::labelColor()
        }));
        ivars
            .status
            .setStringValue(status.as_deref().unwrap_or(&NSString::new()));
        ivars.status.setHidden(status.is_none());
        if matches!(outcome, Outcome::Extracting) {
            // SAFETY: a nil sender is allowed.
            unsafe { ivars.spinner.startAnimation(None) };
        } else {
            // SAFETY: a nil sender is allowed.
            unsafe { ivars.spinner.stopAnimation(None) };
        }
        ivars
            .spinner
            .setHidden(!matches!(outcome, Outcome::Extracting));
        if let Outcome::Message(text) = &outcome {
            // Verbatim: the text exactly as it was written.
            ivars.text.setString(&NSString::from_str(text));
            ivars.copy.setTitle(&tr("Copiar"));
        } else {
            ivars.text.setString(&NSString::new());
        }
        ivars
            .message
            .setHidden(!matches!(outcome, Outcome::Message(_)));
    }
}

/// Runs `work` on the main thread with the view, unless a newer image was chosen meanwhile.
fn on_main(
    view: &Arc<MainThreadBound<Retained<ExtractView>>>,
    generation: u64,
    work: impl FnOnce(&ExtractView) + Send + 'static,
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

fn button(title: &NSString, action: Sel, mtm: MainThreadMarker) -> Retained<NSButton> {
    // SAFETY: the target is set by the caller to an object that answers `action`.
    unsafe { NSButton::buttonWithTitle_target_action(title, None, Some(action), mtm) }
}

fn stack(
    views: &[&NSView],
    orientation: NSUserInterfaceLayoutOrientation,
    mtm: MainThreadMarker,
) -> Retained<NSStackView> {
    let stack = NSStackView::stackViewWithViews(&NSArray::from_slice(views), mtm);
    stack.setOrientation(orientation);
    stack
}

/// `view` fills `container`.
fn pin(view: &NSView, container: &NSView) {
    view.setTranslatesAutoresizingMaskIntoConstraints(false);
    for constraint in [
        view.leadingAnchor()
            .constraintEqualToAnchor(&container.leadingAnchor()),
        view.trailingAnchor()
            .constraintEqualToAnchor(&container.trailingAnchor()),
        view.topAnchor()
            .constraintEqualToAnchor(&container.topAnchor()),
        view.bottomAnchor()
            .constraintLessThanOrEqualToAnchor(&container.bottomAnchor()),
    ] {
        constraint.setActive(true);
    }
}
