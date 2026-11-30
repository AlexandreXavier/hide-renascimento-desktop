//! Extrair: the message a cover image carries. An image goes in, with ⌘O or «Escolher imagem…»,
//! dragged onto the section, pasted with ⌘V, dropped on the Dock icon or opened with «Abrir com»,
//! and the message, or the reason there is none, comes out. Nothing is asked in between.
//!
//! An addressed message opens with the identity of this Mac, and says who sent it: «De» and the
//! contact's name, with the seal when it was verified, or «Remetente desconhecido» with «Guardar
//! como contacto». The name follows the contacts as they change anywhere in the app. A message
//! addressed to someone else, or read on a Mac with no identity, says it is not for you and shows
//! nothing of it.
//!
//! The image is read and extracted on a thread of its own, so the window keeps responding; the
//! result comes back to the main thread, where only the newest image's is shown.
//!
//! A drop is read as in Ocultar ([`Dropped`]): the file itself, else the file an app promises (a
//! photo dragged from WhatsApp or Fotografias), else the image's data.

use std::cell::{Cell, RefCell};
use std::sync::Arc;

use hide_core::{ExtractedMessage, Hide, HideError};
use hide_macos::ImageIODecoder;
use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{
    AllocAnyThread, ClassType, DefinedClass, MainThreadMarker, MainThreadOnly, Message,
    define_class, msg_send, sel,
};
use objc2_app_kit::{
    NSAccessibility, NSButton, NSColor, NSDragOperation, NSDraggingDestination, NSDraggingInfo,
    NSFont, NSImage, NSImageScaling, NSImageView, NSLayoutAttribute, NSMenuItem, NSModalResponseOK,
    NSOpenPanel, NSPasteboard, NSPasteboardTypeString, NSProgressIndicator, NSResponder,
    NSScrollView, NSSharingServicePicker, NSStackView, NSText, NSTextField, NSTextView,
    NSUserInterfaceLayoutOrientation, NSView,
};
use objc2_foundation::{
    NSArray, NSObject, NSObjectProtocol, NSRect, NSRectEdge, NSString, ns_string,
};
use objc2_uniform_type_identifiers::{UTTypeJPEG, UTTypePNG};

use super::add_contact::ask_for_contact;
use super::background::{Answers, Bound};
use super::controls::{animate, button, columns, image, image_box, pin, spinner, stack};
use crate::changes;
use crate::contacts::contacts;
use crate::explanation::explanation;
use crate::identity::identity;
use crate::text::{format, tr};
use crate::{Arrival, Dropped, ReceivedImage};

/// The accessibility identifier of the message's text, as on the iPhone, for the UI tests.
const MESSAGE_IDENTIFIER: &str = "mensagem-extraida";
/// «De …» or «Remetente desconhecido», for the UI tests.
const SENDER_IDENTIFIER: &str = "remetente";

/// What the section shows beside the image.
enum Outcome {
    Waiting,
    Extracting,
    Message(ExtractedMessage),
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
    /// The code of who addressed the message shown; `None` for an open one.
    sender_code: RefCell<Option<String>>,
    sender: Retained<NSStackView>,
    sender_name: Retained<NSTextField>,
    sender_seal: Retained<NSImageView>,
    save_sender: Retained<NSButton>,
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

        #[unsafe(method(saveSender:))]
        fn save_sender(&self, _sender: Option<&AnyObject>) {
            let Some(code) = self.ivars().sender_code.borrow().clone() else { return };
            let weak = Weak::from_retained(&self.retain());
            ask_for_contact(self, Some(&code), move |_| {
                if let Some(view) = weak.load() {
                    view.show_sender();
                }
            });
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
                self.receive(image.into());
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

    /// An image dragged onto the section, from Finder, WhatsApp, Fotografias or any other app.
    unsafe impl NSDraggingDestination for ExtractView {
        #[unsafe(method(draggingEntered:))]
        fn dragging_entered(&self, sender: &ProtocolObject<dyn NSDraggingInfo>) -> NSDragOperation {
            if Dropped::is_offered_by(&sender.draggingPasteboard()) {
                NSDragOperation::Copy
            } else {
                NSDragOperation::None
            }
        }

        #[unsafe(method(performDragOperation:))]
        fn perform_drag_operation(&self, sender: &ProtocolObject<dyn NSDraggingInfo>) -> bool {
            match Dropped::from_pasteboard(&sender.draggingPasteboard()) {
                Some(dropped) => {
                    self.receive(dropped.receive());
                    true
                }
                None => false,
            }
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

impl Answers for ExtractView {
    type Ticket = u64;

    fn is_current(&self, generation: &u64) -> bool {
        self.ivars().generation.get() == *generation
    }
}

pub(super) fn view(mtm: MainThreadMarker) -> Retained<NSView> {
    Retained::into_super(ExtractView::new(mtm))
}

impl ExtractView {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let image = NSImageView::new(mtm);
        image.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
        image.setAccessibilityLabel(Some(&tr("Imagem escolhida")));
        image.setHidden(true);

        let spinner = spinner(mtm);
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
        let sender_name = NSTextField::labelWithString(&NSString::new(), mtm);
        sender_name.setFont(Some(
            &NSFont::boldSystemFontOfSize(NSFont::systemFontSize()),
        ));
        sender_name.setAccessibilityIdentifier(Some(&NSString::from_str(SENDER_IDENTIFIER)));
        let sender_seal = NSImageView::new(mtm);
        if let Some(seal) = NSImage::imageWithSystemSymbolName_accessibilityDescription(
            ns_string!("checkmark.seal.fill"),
            Some(&tr("Verificado")),
        ) {
            sender_seal.setImage(Some(&seal));
        }
        sender_seal.setContentTintColor(Some(&NSColor::controlAccentColor()));
        let save_sender = button(&tr("Guardar como contacto"), sel!(saveSender:), mtm);
        let sender = stack(
            &[&sender_name, &sender_seal, &save_sender],
            NSUserInterfaceLayoutOrientation::Horizontal,
            mtm,
        );
        let message = stack(
            &[&sender, &scroll, &actions],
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
            sender_code: RefCell::new(None),
            sender,
            sender_name,
            sender_seal,
            save_sender,
        });
        // SAFETY: initWithFrame: is NSView's designated initialiser.
        let this: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: NSRect::ZERO] };
        let ivars = this.ivars();
        for control in [&ivars.copy, &share, &ivars.save_sender] {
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
        image_box(&ivars.image, &chosen);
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

        // The image on one side and what it carries on the other.
        let row = stack(&[], NSUserInterfaceLayoutOrientation::Horizontal, mtm);
        columns(&row, &[&chosen, &outcome]);
        this.addSubview(&row);
        pin(&row, &this);
        this.registerForDraggedTypes(&Dropped::dragged_types());

        // A sender saved, renamed or verified anywhere in the app is named here at once.
        let weak = Weak::from_retained(&this);
        changes::watch(move |_| {
            if let Some(view) = weak.load() {
                view.show_sender();
            }
        });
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
            self.receive(image.into());
        }
    }

    /// Reads and extracts the image off the main thread. A newer image replaces this one.
    pub(crate) fn receive(&self, arrival: Arrival) {
        let generation = self.ivars().generation.get() + 1;
        self.ivars().generation.set(generation);
        self.ivars().image.setImage(None);
        self.ivars().image.setHidden(true);
        self.show(Outcome::Extracting);

        let this = Bound::new(self);
        let hide = self.ivars().hide.clone();
        std::thread::spawn(move || {
            let Ok(file) = arrival.read() else {
                this.on_main(generation, |view| {
                    // The file never reached the engine.
                    view.show(Outcome::Failed(HideError::InvalidImage));
                });
                return;
            };
            let file = Arc::new(file);
            let shown = Arc::clone(&file);
            this.on_main(generation, move |view| view.show_image(&shown));
            // An addressed message opens with the identity of this Mac, when there is one.
            let outcome = match hide.extract_as(&file, identity()) {
                Ok(message) => Outcome::Message(message),
                Err(error) => Outcome::Failed(error),
            };
            this.on_main(generation, move |view| view.show(outcome));
        });
    }

    fn show_image(&self, file: &[u8]) {
        let image = image(file);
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
        animate(&ivars.spinner, matches!(outcome, Outcome::Extracting));
        if let Outcome::Message(message) = &outcome {
            // Verbatim: the text exactly as it was written.
            ivars.text.setString(&NSString::from_str(&message.text));
            ivars.copy.setTitle(&tr("Copiar"));
            *ivars.sender_code.borrow_mut() = message.sender_code.clone();
        } else {
            ivars.text.setString(&NSString::new());
            *ivars.sender_code.borrow_mut() = None;
        }
        self.show_sender();
        ivars
            .message
            .setHidden(!matches!(outcome, Outcome::Message(_)));
    }

    /// Who addressed the message shown, looked up each time, so that saving or renaming the
    /// sender names them at once: «De» and the name, with the seal of a contact verified, or
    /// «Remetente desconhecido» and «Guardar como contacto».
    fn show_sender(&self) {
        let ivars = self.ivars();
        let code = ivars.sender_code.borrow().clone();
        ivars.sender.setHidden(code.is_none());
        let Some(code) = code else { return };
        let contact = contacts().contact_with_code(&code).ok().flatten();
        let name = match &contact {
            Some(contact) => format(&tr("De %@"), &[NSString::from_str(contact.name())]),
            None => tr("Remetente desconhecido"),
        };
        ivars.sender_name.setStringValue(&name);
        ivars
            .sender_seal
            .setHidden(!contact.as_ref().is_some_and(|c| c.is_verified()));
        ivars.save_sender.setHidden(contact.is_some());
    }
}
