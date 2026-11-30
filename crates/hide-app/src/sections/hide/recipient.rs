//! «Para»: «Qualquer pessoa», for an open message, or one of the contacts, for an addressed one.
//! «Adicionar contacto…» saves a contact without leaving Ocultar, and it becomes the recipient.
//!
//! «Para» follows the contacts as they change anywhere in the app ([`changes`]): a contact renamed
//! or given a new code is still the recipient, and one removed leaves «Qualquer pessoa».

use block2::RcBlock;
use hide_core::Contact;
use objc2::rc::Weak;
use objc2::{DefinedClass, MainThreadOnly, Message};
use objc2_app_kit::{NSAlert, NSAlertFirstButtonReturn, NSModalResponse};
use objc2_foundation::{NSString, ns_string};

use super::HideView;
use crate::changes::{self, Change};
use crate::contacts::contacts;
use crate::sections::add_contact::ask_for_contact;
use crate::text::{format, tr};

impl HideView {
    /// Follows the changes to the contacts made anywhere in the app.
    pub(super) fn follow_contacts(&self) {
        let weak = Weak::from_retained(&self.retain());
        changes::watch(move |change| {
            let Some(view) = weak.load() else { return };
            if let Change::CodeReplaced { from, to } = change {
                view.recipient_code_replaced(from, to);
            }
            view.show_recipients();
            view.update();
        });
    }

    /// The popup's item chosen: anyone, or the contact at that place in the list.
    pub(super) fn recipient_chosen(&self) {
        let ivars = self.ivars();
        let index = ivars.recipient.indexOfSelectedItem();
        let contact = usize::try_from(index - 1)
            .ok()
            .and_then(|at| ivars.recipients.borrow().get(at).cloned());
        ivars.flow.borrow_mut().set_recipient(contact);
        self.update();
    }

    /// «Adicionar contacto…»: the contact saved in the sheet is the recipient.
    pub(super) fn add_recipient(&self) {
        let weak = Weak::from_retained(&self.retain());
        ask_for_contact(self, None, move |contact| {
            if let Some(view) = weak.load() {
                view.ivars().flow.borrow_mut().set_recipient(Some(contact));
                view.show_recipients();
                view.update();
            }
        });
    }

    /// The popup with «Qualquer pessoa» and the contacts by name, the recipient chosen in it. The
    /// recipient is the contact as it is kept now, or anyone once it is no longer kept.
    pub(super) fn show_recipients(&self) {
        let ivars = self.ivars();
        let all = contacts().all().unwrap_or_default();
        let chosen = ivars.flow.borrow().recipient().map(|c| c.code().to_owned());
        let at = chosen.and_then(|code| all.iter().position(|c| c.code() == code));
        ivars
            .flow
            .borrow_mut()
            .set_recipient(at.map(|at| all[at].clone()));

        let popup = &ivars.recipient;
        popup.removeAllItems();
        popup.addItemWithTitle(&tr("Qualquer pessoa"));
        for contact in &all {
            popup.addItemWithTitle(ns_string!("—"));
            // The title set after the item is added: two contacts with one name are two items.
            if let Some(item) = popup.lastItem() {
                item.setTitle(&NSString::from_str(contact.name()));
            }
        }
        popup.selectItemAtIndex(at.map_or(0, |at| at as isize + 1));
        *ivars.recipients.borrow_mut() = all;
    }

    /// The recipient's code was replaced: the contact with the new code is the recipient.
    fn recipient_code_replaced(&self, from: &str, to: &str) {
        let ivars = self.ivars();
        let replaced = ivars
            .flow
            .borrow()
            .recipient()
            .is_some_and(|c| c.code() == from);
        if replaced && let Ok(Some(contact)) = contacts().contact_with_code(to) {
            ivars.flow.borrow_mut().set_recipient(Some(contact));
        }
    }

    /// What «Para» means: anyone extracts an open message; only the contact an addressed one,
    /// which not even the sender reads again.
    pub(super) fn recipient_note(
        &self,
        recipient: Option<&Contact>,
    ) -> objc2::rc::Retained<NSString> {
        match recipient {
            Some(contact) => format(
                &tr(
                    "Só %@ consegue extrair esta mensagem. Depois de ocultada, também não a vai conseguir reler.",
                ),
                &[NSString::from_str(contact.name())],
            ),
            None => tr("Qualquer pessoa com a imagem consegue extrair uma mensagem aberta."),
        }
    }

    /// The first addressed message creates the identity of this Mac, once the person has read
    /// what that means; `confirmed` hides it then.
    pub(super) fn confirm_identity(&self, confirmed: impl Fn(&HideView) + 'static) {
        let Some(window) = self.window() else { return };
        let alert = NSAlert::new(self.mtm());
        alert.setMessageText(&tr("Criar a sua identidade?"));
        alert.setInformativeText(&tr(
            "Uma mensagem destinada mostra ao destinatário quem a enviou, por isso é criada a identidade deste dispositivo. Ela pertence a este dispositivo: não passa para outro, nem para a HIDE web, e não tem cópia de segurança.",
        ));
        alert.addButtonWithTitle(&tr("Criar identidade e ocultar"));
        alert
            .addButtonWithTitle(&tr("Cancelar"))
            .setKeyEquivalent(ns_string!("\u{1b}"));
        let weak = Weak::from_retained(&self.retain());
        let handler = RcBlock::new(move |response: NSModalResponse| {
            if response == NSAlertFirstButtonReturn
                && let Some(view) = weak.load()
            {
                confirmed(&view);
            }
        });
        alert.beginSheetModalForWindow_completionHandler(&window, Some(&handler));
    }
}
