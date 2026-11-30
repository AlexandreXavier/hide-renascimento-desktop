//! Contactos: «O meu código», as MyCodeView.swift has it on the iPhone, and the contacts in the
//! other column ([`ContactList`]). Before there is an identity «O meu código» says what one is,
//! with the one button that creates it; afterwards it shows the code as a QR and as the link
//! `https://app.hideapp.uk/#contacto=<código>`, to copy or share.

use hide_core::{HideError, Identity, qr_png};
use objc2::rc::{Retained, Weak};
use objc2::runtime::AnyObject;
use objc2::{
    AllocAnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel,
};
use objc2_app_kit::{
    NSAccessibility, NSButton, NSColor, NSFont, NSImageScaling, NSImageView, NSLayoutAttribute,
    NSMenuItem, NSPasteboard, NSPasteboardTypeString, NSResponder, NSSharingServicePicker,
    NSStackView, NSTextField, NSUserInterfaceLayoutOrientation, NSView,
};
use objc2_foundation::{
    NSArray, NSObject, NSObjectProtocol, NSRect, NSRectEdge, NSSize, NSString, NSURL,
};

use super::contact_list::ContactList;
use super::controls::{button, columns, image, label, pin, stack};
use crate::changes::{self, Change};
use crate::explanation::explanation;
use crate::identity::identity;
use crate::text::tr;

/// The accessibility identifier of the link, as on the iPhone, for the UI tests.
const LINK_IDENTIFIER: &str = "ligacao-do-meu-codigo";
/// Pixels per module of the QR, shown at half that in points, so it stays sharp on any screen.
const QR_SCALE: usize = 10;

pub(crate) struct Ivars {
    /// What a person reads before there is an identity, and «Criar identidade».
    create: Retained<NSStackView>,
    /// Under «Criar identidade»: that open messages need no identity, or why it failed.
    create_note: Retained<NSTextField>,
    /// The code, once there is an identity.
    my_code: Retained<NSStackView>,
    qr: Retained<NSImageView>,
    link: Retained<NSTextField>,
    copy: Retained<NSButton>,
    contacts: Retained<ContactList>,
}

define_class!(
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HIDEContactsView"]
    #[ivars = Ivars]
    pub(crate) struct ContactsView;

    impl ContactsView {
        #[unsafe(method(createIdentity:))]
        fn create_identity(&self, _sender: Option<&AnyObject>) {
            match identity().create() {
                Ok(_) => changes::announce(Change::Identity),
                Err(error) => self.show(Err(error)),
            }
        }

        /// Ficheiro → Abrir… (⌘O), which the window passes on to the section shown: the image
        /// whose QR «Adicionar contacto» reads.
        #[unsafe(method(openDocument:))]
        fn open_document(&self, _sender: Option<&AnyObject>) {
            if let Some(form) = self.ivars().contacts.adding_form() {
                form.choose_qr_image();
            }
        }

        /// Editar → Colar (⌘V) while «Adicionar contacto» is open and nothing in it is the first
        /// responder: the image on the clipboard, whose QR it reads.
        #[unsafe(method(paste:))]
        fn paste(&self, _sender: Option<&AnyObject>) {
            if let Some(form) = self.ivars().contacts.adding_form() {
                form.paste_qr();
            }
        }

        #[unsafe(method(validateMenuItem:))]
        fn validate_menu_item(&self, item: &NSMenuItem) -> bool {
            let form = self.ivars().contacts.adding_form();
            match item.action() {
                Some(action) if action == sel!(openDocument:) => form.is_some(),
                Some(action) if action == sel!(paste:) => {
                    form.is_some_and(|form| form.can_paste_qr())
                }
                _ => true,
            }
        }

        #[unsafe(method(copyLink:))]
        fn copy_link(&self, _sender: Option<&AnyObject>) {
            let link = self.ivars().link.stringValue();
            let pasteboard = NSPasteboard::generalPasteboard();
            pasteboard.clearContents();
            // SAFETY: a constant of AppKit.
            pasteboard.setString_forType(&link, unsafe { NSPasteboardTypeString });
            self.ivars().copy.setTitle(&tr("Copiada"));
        }

        #[unsafe(method(shareLink:))]
        fn share_link(&self, sender: Option<&NSView>) {
            let Some(button) = sender else { return };
            let Some(url) = NSURL::URLWithString(&self.ivars().link.stringValue()) else {
                return;
            };
            let items = NSArray::from_retained_slice(&[Retained::into_super(Retained::into_super(url))]);
            // SAFETY: an NSURL is one of the items a picker shares.
            let picker = unsafe {
                NSSharingServicePicker::initWithItems(NSSharingServicePicker::alloc(), &items)
            };
            picker.showRelativeToRect_ofView_preferredEdge(button.bounds(), button, NSRectEdge::MinY);
        }
    }

    unsafe impl NSObjectProtocol for ContactsView {}
);

pub(super) fn view(mtm: MainThreadMarker) -> Retained<NSView> {
    Retained::into_super(ContactsView::new(mtm))
}

impl ContactsView {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let create_button = button(&tr("Criar identidade"), sel!(createIdentity:), mtm);
        let create_note = label(&NSString::new(), true, mtm);
        let reason = label(
            &tr(
                "Para receber mensagens que só o seu dispositivo consegue extrair, crie uma identidade e partilhe o seu código.",
            ),
            false,
            mtm,
        );
        let warning = label(
            &tr(
                "A identidade pertence a este dispositivo: não passa para outro, nem para a HIDE web, e não tem cópia de segurança. Se trocar de dispositivo, cria uma identidade nova e partilha o novo código.",
            ),
            true,
            mtm,
        );
        let create = stack(
            &[&reason, &warning, &create_button, &create_note],
            NSUserInterfaceLayoutOrientation::Vertical,
            mtm,
        );
        create.setAlignment(NSLayoutAttribute::Leading);

        let qr = NSImageView::new(mtm);
        qr.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
        qr.setAccessibilityLabel(Some(&tr("O meu código em QR")));
        for constraint in [
            qr.widthAnchor().constraintEqualToConstant(245.0),
            qr.heightAnchor().constraintEqualToConstant(245.0),
        ] {
            constraint.setActive(true);
        }
        let link = label(&NSString::new(), false, mtm);
        link.setFont(NSFont::userFixedPitchFontOfSize(NSFont::smallSystemFontSize()).as_deref());
        link.setAccessibilityIdentifier(Some(&NSString::from_str(LINK_IDENTIFIER)));
        let copy = button(&tr("Copiar ligação"), sel!(copyLink:), mtm);
        let share = button(&tr("Partilhar ligação"), sel!(shareLink:), mtm);
        let actions = stack(
            &[&share, &copy],
            NSUserInterfaceLayoutOrientation::Horizontal,
            mtm,
        );
        let footer = label(
            &tr(
                "Quem abrir esta ligação pode guardar o seu código como contacto e destinar-lhe mensagens. O código não permite extrair mensagens.",
            ),
            true,
            mtm,
        );
        let my_code = stack(
            &[&qr, &link, &actions, &footer],
            NSUserInterfaceLayoutOrientation::Vertical,
            mtm,
        );
        my_code.setAlignment(NSLayoutAttribute::Leading);

        let this = Self::alloc(mtm).set_ivars(Ivars {
            create,
            create_note,
            my_code,
            qr,
            link,
            copy,
            contacts: ContactList::new(mtm),
        });
        // SAFETY: initWithFrame: is NSView's designated initialiser.
        let this: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: NSRect::ZERO] };
        let ivars = this.ivars();
        for control in [&create_button, &ivars.copy, &share] {
            // SAFETY: the view answers the buttons' actions, and keeps them alive.
            unsafe { control.setTarget(Some(&this)) };
        }

        let title = NSTextField::labelWithString(&tr("O meu código"), mtm);
        title.setFont(Some(&NSFont::boldSystemFontOfSize(
            NSFont::systemFontSize() + 2.0,
        )));
        let mine = stack(
            &[&title, &ivars.create, &ivars.my_code],
            NSUserInterfaceLayoutOrientation::Vertical,
            mtm,
        );
        mine.setAlignment(NSLayoutAttribute::Leading);
        let contacts = &ivars.contacts;
        contacts.send_create_identity_to(&this);
        let row = stack(&[], NSUserInterfaceLayoutOrientation::Horizontal, mtm);
        columns(&row, &[&mine, contacts]);
        this.addSubview(&row);
        pin(&row, &this);
        // The contacts take the height of the section, and the list in them what is left.
        let fill = contacts
            .bottomAnchor()
            .constraintEqualToAnchor_constant(&this.bottomAnchor(), -20.0);
        fill.setPriority(750.0);
        fill.setActive(true);

        // The identity may be created in Ocultar, by the first addressed message.
        let weak = Weak::from_retained(&this);
        changes::watch(move |change| {
            if let (Change::Identity, Some(view)) = (change, weak.load()) {
                view.show(identity().code());
            }
        });
        this.show(identity().code());
        this
    }

    /// Whether «Adicionar contacto» is open.
    pub(crate) fn is_adding_contact(&self) -> bool {
        self.ivars().contacts.adding_form().is_some()
    }

    /// «Adicionar contacto» filled in from `text`, a contact link the app was opened with, in
    /// place of one already open.
    pub(crate) fn add_contact(&self, text: &str) {
        self.ivars().contacts.start_adding(Some(text));
    }

    /// Shows the code of the identity, or what creating one means when there is none, with why
    /// the Keychain failed when it did (the iPhone's explanation).
    fn show(&self, code: Result<Option<String>, HideError>) {
        let ivars = self.ivars();
        let code = match code {
            Ok(code) => {
                ivars
                    .create_note
                    .setStringValue(&tr("As mensagens abertas não precisam de identidade."));
                ivars
                    .create_note
                    .setTextColor(Some(&NSColor::secondaryLabelColor()));
                code
            }
            Err(error) => {
                ivars.create_note.setStringValue(&explanation(error));
                ivars
                    .create_note
                    .setTextColor(Some(&NSColor::systemRedColor()));
                None
            }
        };
        ivars.create.setHidden(code.is_some());
        ivars.my_code.setHidden(code.is_none());
        ivars.contacts.identity_changed();
        let Some(code) = code else {
            return;
        };
        let link = Identity::link(&code);
        ivars.link.setStringValue(&NSString::from_str(&link));
        ivars.copy.setTitle(&tr("Copiar ligação"));
        let qr = qr_png(&link, QR_SCALE).and_then(|png| image(&png));
        if let Some(qr) = &qr {
            let pixels = qr.size();
            qr.setSize(NSSize::new(pixels.width / 2.0, pixels.height / 2.0));
        }
        ivars.qr.setImage(qr.as_deref());
    }
}
