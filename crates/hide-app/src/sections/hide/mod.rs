//! Ocultar: a message hidden in a cover image, for «Qualquer pessoa» or for a contact
//! ([`recipient`]). The first message for a contact creates the identity of this Mac, once the
//! person has read what that means; an open message never does.
//!
//! The cover comes with ⌘O or «Escolher imagem…», dragged onto the section (from Finder,
//! Fotografias or another app) or pasted with ⌘V, in any format the system opens ([`cover`]).
//! While the message is written, ⌘V pastes words into it and an image as the cover ([`editor`]).
//! The footer counts the message's bytes of UTF-8 against the space in the image (less for a
//! contact, whose envelope takes part of it), and «Ocultar mensagem» is there only when Ocultar
//! can go ahead. While it hides, the message is read-only; a
//! new cover stops it. The image written is shown only once the engine reopened it and got the
//! message back.
//!
//! The result leaves the app as a PNG ([`result`]): «Guardar…» (⌘S), dragged out of the window,
//! «Copiar» (⌘C) or «Partilhar». Once it has left, «Nova mensagem» and «Fechar» start Ocultar
//! again from nothing; before that, «Fechar» goes back to the cover and the message, to be
//! changed.
//!
//! Where Ocultar is lives in one [`HideFlow`]; this view shows it ([`HideView::update`]).

mod cover;
mod editor;
pub(crate) mod flow;
mod recipient;
mod result;

use std::cell::RefCell;

use hide_core::{Contact, Hide};
use hide_macos::ImageIODecoder;
use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAccessibility, NSButton, NSColor, NSDragOperation, NSDraggingDestination, NSDraggingInfo,
    NSFont, NSImageScaling, NSImageView, NSLayoutAttribute, NSMenuItem, NSPasteboard,
    NSPopUpButton, NSProgressIndicator, NSResponder, NSStackView, NSTextDelegate, NSTextField,
    NSTextView, NSTextViewDelegate, NSUserInterfaceLayoutOrientation, NSView,
};
use objc2_foundation::{NSNotification, NSObject, NSObjectProtocol, NSRect, NSString};

use self::flow::{Blocker, CoverState, HideFlow, HideStage, Ticket};
use super::background::{Answers, Bound};
use super::controls::{animate, button, columns, image_box, label, pin, spinner, stack};
use super::dragged_out::ResultImageView;
use crate::changes::{self, Change};
use crate::explanation::explanation;
use crate::identity::identity;
use crate::text::{format, number, tr};
use crate::{Dropped, Paste, Sharing};

pub(crate) struct Ivars {
    hide: Hide,
    flow: RefCell<HideFlow>,
    /// Partilhar of the result shown, with its copy of the image. It goes with the result.
    sharing: RefCell<Option<Retained<Sharing>>>,

    editor: Retained<NSStackView>,
    cover_image: Retained<NSImageView>,
    cover_spinner: Retained<NSProgressIndicator>,
    cover_status: Retained<NSTextField>,
    cover_size: Retained<NSTextField>,
    cover_reduced: Retained<NSTextField>,
    recipient: Retained<NSPopUpButton>,
    /// The contacts as «Para» lists them, after «Qualquer pessoa».
    recipients: RefCell<Vec<Contact>>,
    recipient_note: Retained<NSTextField>,
    add_contact: Retained<NSButton>,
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
        /// The section takes Editar → Copiar (⌘C) for the result while it is shown.
        #[unsafe(method(acceptsFirstResponder))]
        fn accepts_first_responder(&self) -> bool {
            true
        }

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

        /// Editar → Copiar (⌘C) on the result: the same as «Copiar».
        #[unsafe(method(copy:))]
        fn copy(&self, _sender: Option<&AnyObject>) {
            self.copy_result();
        }

        #[unsafe(method(chooseCover:))]
        fn choose_cover_clicked(&self, _sender: Option<&AnyObject>) {
            self.choose_cover();
        }

        #[unsafe(method(recipientChosen:))]
        fn recipient_chosen_clicked(&self, _sender: Option<&AnyObject>) {
            self.recipient_chosen();
        }

        #[unsafe(method(addContact:))]
        fn add_contact_clicked(&self, _sender: Option<&AnyObject>) {
            self.add_recipient();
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
            let flow = self.ivars().flow.borrow();
            match item.action() {
                Some(action) if action == sel!(saveDocument:) || action == sel!(copy:) => {
                    flow.result().is_some()
                }
                Some(action) if action == sel!(openDocument:) => flow.takes_a_cover(),
                Some(action) if action == sel!(paste:) => {
                    Paste::in_ocultar(&NSPasteboard::generalPasteboard(), false) == Paste::Cover
                        && flow.takes_a_cover()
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

impl Answers for HideView {
    type Ticket = Ticket;

    fn is_current(&self, ticket: &Ticket) -> bool {
        self.ivars().flow.borrow().is_current(*ticket)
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
        // SAFETY: the view sets itself as the target below.
        unsafe { recipient.setAction(Some(sel!(recipientChosen:))) };
        let recipient_note = label(&NSString::new(), true, mtm);
        let add_contact = button(&tr("Adicionar contacto…"), sel!(addContact:), mtm);
        let (scroll, text) = editor::message_editor();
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

        let horizontal = NSUserInterfaceLayoutOrientation::Horizontal;
        let vertical = NSUserInterfaceLayoutOrientation::Vertical;
        let this = Self::alloc(mtm).set_ivars(Ivars {
            hide: Hide::new(ImageIODecoder),
            flow: RefCell::new(HideFlow::default()),
            sharing: RefCell::new(None),
            editor: stack(&[], horizontal, mtm),
            cover_image,
            cover_spinner,
            cover_status,
            cover_size,
            cover_reduced,
            recipient,
            recipients: RefCell::new(Vec::new()),
            recipient_note,
            add_contact,
            text,
            space,
            hide_button,
            hide_spinner,
            hide_failure,
            result_view: stack(&[], horizontal, mtm),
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
        // SAFETY: the view answers the popup's action, and keeps it alive.
        unsafe { ivars.recipient.setTarget(Some(&this)) };
        for control in [
            &choose,
            &ivars.add_contact,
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
            &[
                &label(&tr("Para"), false, mtm),
                &ivars.recipient,
                &ivars.add_contact,
            ],
            horizontal,
            mtm,
        );
        let hide_row = stack(&[&ivars.hide_button, &ivars.hide_spinner], horizontal, mtm);
        let message_column = stack(
            &[
                &recipient_row,
                &ivars.recipient_note,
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
        this.registerForDraggedTypes(&Dropped::dragged_types());
        let weak = Weak::from_retained(&this);
        ivars.result_image.on_dragged_out(move || {
            if let Some(view) = weak.load() {
                view.delivered();
            }
        });
        this.follow_contacts();
        this.start_over();
        this
    }

    fn text_bytes(&self) -> usize {
        self.ivars().text.string().to_string().len()
    }

    /// «Ocultar mensagem». A message for a contact names its sender, so on a Mac with no identity
    /// yet the person is first told that one is created.
    fn hide_message(&self) {
        let ivars = self.ivars();
        let bytes = self.text_bytes();
        let flow = ivars.flow.borrow();
        if !flow.can_hide(bytes) {
            return;
        }
        let addressed = flow.recipient().is_some();
        drop(flow);
        if addressed && identity().code() == Ok(None) {
            self.confirm_identity(HideView::hide_now);
        } else {
            self.hide_now();
        }
    }

    /// The message hidden in the cover, for the recipient chosen, on a thread of its own.
    fn hide_now(&self) {
        let ivars = self.ivars();
        let text = ivars.text.string().to_string();
        let recipient = ivars.flow.borrow().recipient().cloned();
        let Some((ticket, cover)) = ivars.flow.borrow_mut().start_hiding(text.len()) else {
            return;
        };
        self.update();

        let this = Bound::new(self);
        let hide = ivars.hide.clone();
        std::thread::spawn(move || {
            let hidden = match &recipient {
                Some(contact) => hide.hide_for(&text, &cover, contact, identity()),
                None => hide.hide(&text, &cover),
            };
            this.on_main(ticket, move |view| {
                // The first addressed message created the identity; Contactos shows its code.
                if recipient.is_some() {
                    changes::announce(Change::Identity);
                }
                let shown = hidden.is_ok();
                if view.ivars().flow.borrow_mut().hidden(ticket, hidden) && shown {
                    view.show_result();
                }
                view.update();
            });
        });
    }

    /// No cover, no message, anyone as the recipient, and no result.
    fn start_over(&self) {
        let ivars = self.ivars();
        ivars.flow.borrow_mut().start_over();
        ivars.text.setString(&NSString::new());
        self.show_recipients();
        self.update();
    }

    /// Shows where Ocultar is: the cover, the space, whether it can go ahead, and the result.
    fn update(&self) {
        let ivars = self.ivars();
        let bytes = self.text_bytes();
        let flow = ivars.flow.borrow();
        self.show_cover(flow.cover());

        let capacity = number(flow.capacity().unwrap_or(0));
        let blocker = flow.blocker(bytes);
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
                &[number(bytes), capacity, number(by)],
            ),
            None => format(&tr("%@ de %@ bytes"), &[number(bytes), capacity]),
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

        ivars
            .recipient_note
            .setStringValue(&self.recipient_note(flow.recipient()));
        let editable = flow.message_is_editable();
        ivars.text.setEditable(editable);
        ivars.recipient.setEnabled(editable);
        ivars.add_contact.setEnabled(editable);
        ivars.hide_button.setEnabled(flow.can_hide(bytes));
        animate(
            &ivars.hide_spinner,
            matches!(flow.stage(), HideStage::Hiding),
        );
        let failure = match flow.stage() {
            HideStage::Failed(error) => Some(explanation(*error)),
            _ => None,
        };
        if let Some(failure) = &failure {
            ivars.hide_failure.setStringValue(failure);
        }
        ivars.hide_failure.setHidden(failure.is_none());

        let delivered = match flow.stage() {
            HideStage::Result { delivered, .. } => Some(*delivered),
            _ => None,
        };
        drop(flow);
        ivars.editor.setHidden(delivered.is_some());
        ivars.result_view.setHidden(delivered.is_none());
        ivars.new_message.setHidden(delivered != Some(true));
        if delivered.is_none() {
            self.discard_result();
        }
    }

    fn show_cover(&self, cover: &CoverState) {
        let ivars = self.ivars();
        let status = match cover {
            CoverState::None => Some(tr("Escolha a imagem que vai levar a mensagem.")),
            CoverState::Opening => Some(tr("A abrir a imagem…")),
            CoverState::Ready(_) => None,
            CoverState::Failed(error) => Some(explanation(*error)),
        };
        ivars
            .cover_status
            .setTextColor(Some(&*if matches!(cover, CoverState::Failed(_)) {
                NSColor::labelColor()
            } else {
                NSColor::secondaryLabelColor()
            }));
        ivars
            .cover_status
            .setStringValue(status.as_deref().unwrap_or(&NSString::new()));
        ivars.cover_status.setHidden(status.is_none());
        animate(&ivars.cover_spinner, matches!(cover, CoverState::Opening));
        if !matches!(cover, CoverState::Ready(_)) {
            ivars.cover_image.setImage(None);
        }
        ivars
            .cover_image
            .setHidden(!matches!(cover, CoverState::Ready(_)));
        match cover {
            CoverState::Ready(image) => {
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
    }
}
