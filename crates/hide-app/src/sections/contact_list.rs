//! The contacts column of Contactos, as ContactsView.swift, AddContactView.swift and
//! ContactDetailView.swift have it on the iPhone: the list by name, «Adicionar contacto», and the
//! contact chosen in the list.
//!
//! «Adicionar contacto» takes a link, a code alone or any text that holds one, pasted or typed. The
//! code is checked as soon as it is whole, and the name is asked for only once the code can be
//! saved: an invalid code, one already saved (with its name) or this Mac's own is explained first.
//! While a code is being typed, «not valid» waits until the field is left.
//!
//! A contact shows its name and its code, «Mudar o nome» and «Substituir código» (each in a
//! sheet), the verification number with «Verificado», and «Apagar contacto», after a confirmation.
//! Without an identity there is no number: the column offers to create one, and the window's
//! «Criar identidade» does it.

use std::cell::{Cell, RefCell};

use block2::RcBlock;
use hide_core::{Contact, HideError};
use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAccessibility, NSAlert, NSAlertFirstButtonReturn, NSButton, NSColor, NSControlStateValueOff,
    NSControlStateValueOn, NSControlTextEditingDelegate, NSFont, NSImage, NSImageView,
    NSLayoutAttribute, NSLayoutConstraintOrientation, NSModalResponse, NSResponder, NSScrollView,
    NSStackView, NSStackViewDistribution, NSTableColumn, NSTableView, NSTableViewDataSource,
    NSTableViewDelegate, NSTableViewStyle, NSTextField, NSTextFieldDelegate,
    NSUserInterfaceLayoutOrientation, NSView,
};
use objc2_foundation::{
    NSIndexSet, NSInteger, NSNotification, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize,
    NSString, ns_string,
};

use super::controls::{button, label, stack};
use crate::contacts::contacts;
use crate::explanation::explanation;
use crate::text::{format, tr};

/// The accessibility identifiers of the iPhone, for the UI tests.
const CODE_IDENTIFIER: &str = "codigo-do-contacto";
const NAME_IDENTIFIER: &str = "nome-do-contacto";
const PROBLEM_IDENTIFIER: &str = "problema-do-codigo";
const NUMBER_IDENTIFIER: &str = "numero-da-verificacao";
/// «Criar identidade» in the verification, apart from the one of «O meu código».
const CREATE_IDENTIFIER: &str = "criar-identidade-para-verificar";

pub(crate) struct Ivars {
    /// The contacts as the list shows them, read again after every change.
    list: RefCell<Vec<Contact>>,
    /// The code of the contact chosen, whose details are shown.
    chosen: RefCell<Option<String>>,
    /// While the list is filled again, the selection it sets is not the person's.
    reloading: Cell<bool>,
    table: Retained<NSTableView>,
    /// Under the list: what to do with no contacts, or why they cannot be read.
    list_note: Retained<NSTextField>,

    adding: Retained<NSStackView>,
    code: Retained<NSTextField>,
    /// The length of the code before its last change: a jump of more than one is a paste.
    code_length: Cell<usize>,
    code_hint: Retained<NSTextField>,
    code_problem: Retained<NSTextField>,
    name: Retained<NSTextField>,
    add_failure: Retained<NSTextField>,
    save: Retained<NSButton>,

    detail: Retained<NSStackView>,
    detail_name: Retained<NSTextField>,
    detail_code: Retained<NSTextField>,
    detail_failure: Retained<NSTextField>,
    verification: Retained<NSStackView>,
    number: Retained<NSTextField>,
    verified: Retained<NSButton>,
    compare: Retained<NSTextField>,
    needs_identity: Retained<NSStackView>,
    create_identity: Retained<NSButton>,
}

define_class!(
    #[unsafe(super(NSStackView, NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HIDEContactList"]
    #[ivars = Ivars]
    pub(crate) struct ContactList;

    impl ContactList {
        #[unsafe(method(addContact:))]
        fn add_contact(&self, _sender: Option<&AnyObject>) {
            self.start_adding();
        }

        #[unsafe(method(cancelAdding:))]
        fn cancel_adding(&self, _sender: Option<&AnyObject>) {
            self.stop_adding();
        }

        #[unsafe(method(saveContact:))]
        fn save_contact(&self, _sender: Option<&AnyObject>) {
            self.save_new();
        }

        #[unsafe(method(renameContact:))]
        fn rename_contact(&self, _sender: Option<&AnyObject>) {
            self.ask_rename();
        }

        #[unsafe(method(replaceCode:))]
        fn replace_code(&self, _sender: Option<&AnyObject>) {
            self.ask_replace();
        }

        #[unsafe(method(removeContact:))]
        fn remove_contact(&self, _sender: Option<&AnyObject>) {
            self.ask_remove();
        }

        #[unsafe(method(toggleVerified:))]
        fn toggle_verified(&self, _sender: Option<&AnyObject>) {
            let Some(contact) = self.chosen() else { return };
            let verified = self.ivars().verified.state() == NSControlStateValueOn;
            self.changed(contacts().set_verified(&contact, verified), "");
        }
    }

    unsafe impl NSObjectProtocol for ContactList {}

    unsafe impl NSControlTextEditingDelegate for ContactList {
        #[unsafe(method(controlTextDidChange:))]
        fn control_text_did_change(&self, notification: &NSNotification) {
            if self.is_code_field(notification) {
                let length = self.ivars().code.stringValue().length();
                let pasted = length > self.ivars().code_length.get() + 1;
                self.ivars().code_length.set(length);
                self.check_code(pasted);
            } else {
                self.update_save();
            }
        }

        #[unsafe(method(controlTextDidEndEditing:))]
        fn control_text_did_end_editing(&self, notification: &NSNotification) {
            if self.is_code_field(notification) {
                self.check_code(true);
            }
        }
    }

    unsafe impl NSTextFieldDelegate for ContactList {}

    unsafe impl NSTableViewDataSource for ContactList {
        #[unsafe(method(numberOfRowsInTableView:))]
        fn number_of_rows(&self, _table: &NSTableView) -> NSInteger {
            self.ivars().list.borrow().len() as NSInteger
        }
    }

    unsafe impl NSTableViewDelegate for ContactList {
        #[unsafe(method_id(tableView:viewForTableColumn:row:))]
        fn view_for_row(
            &self,
            _table: &NSTableView,
            _column: Option<&NSTableColumn>,
            row: NSInteger,
        ) -> Option<Retained<NSView>> {
            let list = self.ivars().list.borrow();
            let contact = usize::try_from(row).ok().and_then(|row| list.get(row));
            contact.map(|contact| row_view(contact, self.mtm()))
        }

        #[unsafe(method(tableViewSelectionDidChange:))]
        fn selection_did_change(&self, _notification: &NSNotification) {
            if self.ivars().reloading.get() {
                return;
            }
            let row = self.ivars().table.selectedRow();
            let code = usize::try_from(row)
                .ok()
                .and_then(|row| self.ivars().list.borrow().get(row).map(|c| c.code().to_owned()));
            if code.is_some() && !self.ivars().adding.isHidden() {
                self.close_adding();
            }
            *self.ivars().chosen.borrow_mut() = code;
            self.ivars().detail_failure.setHidden(true);
            self.show_chosen();
        }
    }
);

impl ContactList {
    pub(super) fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let title = NSTextField::labelWithString(&tr("Contactos"), mtm);
        title.setFont(Some(&NSFont::boldSystemFontOfSize(
            NSFont::systemFontSize() + 2.0,
        )));

        let table = NSTableView::new(mtm);
        let names =
            NSTableColumn::initWithIdentifier(NSTableColumn::alloc(mtm), ns_string!("contacto"));
        table.addTableColumn(&names);
        table.setHeaderView(None);
        table.setStyle(NSTableViewStyle::Inset);
        table.setRowHeight(24.0);
        table.setAccessibilityLabel(Some(&tr("Contactos")));
        let scroll = NSScrollView::new(mtm);
        scroll.setDocumentView(Some(&table));
        scroll.setHasVerticalScroller(true);
        scroll.setAutohidesScrollers(true);
        // The list takes what the rest of the column leaves, and never less than two rows.
        scroll
            .setContentHuggingPriority_forOrientation(1.0, NSLayoutConstraintOrientation::Vertical);
        scroll.setContentCompressionResistancePriority_forOrientation(
            1.0,
            NSLayoutConstraintOrientation::Vertical,
        );
        scroll
            .heightAnchor()
            .constraintGreaterThanOrEqualToConstant(56.0)
            .setActive(true);
        let list_note = label(&NSString::new(), true, mtm);
        let add = button(&tr("Adicionar contacto"), sel!(addContact:), mtm);

        // «Adicionar contacto».
        let adding_title = NSTextField::labelWithString(&tr("Adicionar contacto"), mtm);
        adding_title.setFont(Some(
            &NSFont::boldSystemFontOfSize(NSFont::systemFontSize()),
        ));
        let code = text_field(&tr("Ligação ou código"), CODE_IDENTIFIER, mtm);
        code.setFont(NSFont::userFixedPitchFontOfSize(NSFont::smallSystemFontSize()).as_deref());
        for_codes(&code);
        let code_hint = label(
            &tr("Cole a ligação ou o código que a pessoa partilhou consigo."),
            true,
            mtm,
        );
        let code_problem = failure_label(mtm);
        code_problem.setAccessibilityIdentifier(Some(&NSString::from_str(PROBLEM_IDENTIFIER)));
        let name = text_field(&tr("Nome"), NAME_IDENTIFIER, mtm);
        let add_failure = failure_label(mtm);
        let cancel = button(&tr("Cancelar"), sel!(cancelAdding:), mtm);
        cancel.setKeyEquivalent(ns_string!("\u{1b}"));
        let save = button(&tr("Guardar"), sel!(saveContact:), mtm);
        let adding_buttons = stack(
            &[&cancel, &save],
            NSUserInterfaceLayoutOrientation::Horizontal,
            mtm,
        );
        let adding = column(
            &[
                &adding_title,
                &header(&tr("Código"), mtm),
                &code,
                &code_hint,
                &code_problem,
                &header(&tr("Nome"), mtm),
                &name,
                &add_failure,
                &adding_buttons,
            ],
            mtm,
        );

        // The contact chosen.
        let detail_name = NSTextField::labelWithString(&NSString::new(), mtm);
        detail_name.setFont(Some(
            &NSFont::boldSystemFontOfSize(NSFont::systemFontSize()),
        ));
        detail_name.setSelectable(true);
        let detail_code = label(&NSString::new(), false, mtm);
        detail_code
            .setFont(NSFont::userFixedPitchFontOfSize(NSFont::smallSystemFontSize()).as_deref());
        let rename = button(&tr("Mudar o nome"), sel!(renameContact:), mtm);
        let replace = button(&tr("Substituir código"), sel!(replaceCode:), mtm);
        let changes = stack(
            &[&rename, &replace],
            NSUserInterfaceLayoutOrientation::Horizontal,
            mtm,
        );
        let detail_failure = failure_label(mtm);
        let number = NSTextField::labelWithString(&NSString::new(), mtm);
        number.setFont(NSFont::userFixedPitchFontOfSize(NSFont::systemFontSize() + 3.0).as_deref());
        number.setSelectable(true);
        number.setAccessibilityIdentifier(Some(&NSString::from_str(NUMBER_IDENTIFIER)));
        // SAFETY: the target is set below, to the column, which answers toggleVerified:.
        let verified = unsafe {
            NSButton::checkboxWithTitle_target_action(
                &tr("Verificado"),
                None,
                Some(sel!(toggleVerified:)),
                mtm,
            )
        };
        let compare = label(&NSString::new(), true, mtm);
        let verification = column(&[&number, &verified, &compare], mtm);
        let reason = label(
            &tr(
                "A verificação compara a sua identidade com a deste contacto, por isso precisa de uma identidade neste dispositivo.",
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
        let create_identity = button(&tr("Criar identidade"), sel!(createIdentity:), mtm);
        create_identity.setAccessibilityIdentifier(Some(&NSString::from_str(CREATE_IDENTIFIER)));
        let needs_identity = column(&[&reason, &warning, &create_identity], mtm);
        let remove = button(&tr("Apagar contacto"), sel!(removeContact:), mtm);
        remove.setHasDestructiveAction(true);
        let detail = column(
            &[
                &detail_name,
                &detail_code,
                &changes,
                &detail_failure,
                &header(&tr("Verificação"), mtm),
                &verification,
                &needs_identity,
                &remove,
            ],
            mtm,
        );

        for field in [&code, &name] {
            field
                .widthAnchor()
                .constraintEqualToAnchor(&adding.widthAnchor())
                .setActive(true);
        }

        let this = Self::alloc(mtm).set_ivars(Ivars {
            list: RefCell::default(),
            chosen: RefCell::default(),
            reloading: Cell::new(false),
            table,
            list_note,
            adding,
            code,
            code_length: Cell::new(0),
            code_hint,
            code_problem,
            name,
            add_failure,
            save,
            detail,
            detail_name,
            detail_code,
            detail_failure,
            verification,
            number,
            verified,
            compare,
            needs_identity,
            create_identity,
        });
        // SAFETY: initWithFrame: is NSView's designated initialiser.
        let this: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: NSRect::ZERO] };
        let ivars = this.ivars();
        for control in [
            &add,
            &cancel,
            &ivars.save,
            &rename,
            &replace,
            &ivars.verified,
            &remove,
        ] {
            // SAFETY: the column answers the buttons' actions, and keeps them alive.
            unsafe { control.setTarget(Some(&this)) };
        }
        // SAFETY: the column is the delegate of its fields and the data source and delegate of its
        // table, and outlives them.
        unsafe {
            let delegate = ProtocolObject::from_ref(&*this);
            ivars.code.setDelegate(Some(delegate));
            ivars.name.setDelegate(Some(delegate));
            ivars
                .table
                .setDataSource(Some(ProtocolObject::from_ref(&*this)));
            ivars
                .table
                .setDelegate(Some(ProtocolObject::from_ref(&*this)));
        }

        this.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
        this.setAlignment(NSLayoutAttribute::Leading);
        this.setDistribution(NSStackViewDistribution::Fill);
        let views: [&NSView; 6] = [
            &title,
            &scroll,
            &ivars.list_note,
            &add,
            &ivars.adding,
            &ivars.detail,
        ];
        for view in views {
            this.addArrangedSubview(view);
        }
        let wide: [&NSView; 3] = [&scroll, &ivars.adding, &ivars.detail];
        for view in wide {
            view.widthAnchor()
                .constraintEqualToAnchor(&this.widthAnchor())
                .setActive(true);
        }
        ivars.adding.setHidden(true);
        this.reload();
        this
    }

    /// Sends «Criar identidade» of the verification to `target`, which creates the identity and
    /// then calls [`ContactList::identity_changed`].
    pub(super) fn send_create_identity_to(&self, target: &AnyObject) {
        // SAFETY: `target` answers createIdentity: and owns this column, so it outlives the button.
        unsafe { self.ivars().create_identity.setTarget(Some(target)) };
    }

    /// The identity was created, or could not be read: the verification follows it.
    pub(super) fn identity_changed(&self) {
        self.show_chosen();
    }

    /// The contacts read again, with the one chosen still chosen when it is still there.
    fn reload(&self) {
        let ivars = self.ivars();
        match contacts().all() {
            Ok(all) => {
                ivars.list_note.setStringValue(&tr(
                    "Guarde o código de uma pessoa para lhe poder destinar mensagens.",
                ));
                ivars
                    .list_note
                    .setTextColor(Some(&NSColor::secondaryLabelColor()));
                ivars.list_note.setHidden(!all.is_empty());
                *ivars.list.borrow_mut() = all;
            }
            Err(error) => {
                ivars.list_note.setStringValue(&explanation(error));
                ivars
                    .list_note
                    .setTextColor(Some(&NSColor::systemRedColor()));
                ivars.list_note.setHidden(false);
                ivars.list.borrow_mut().clear();
            }
        }
        let chosen = ivars.chosen.borrow().clone();
        let row = chosen.and_then(|code| ivars.list.borrow().iter().position(|c| c.code() == code));
        if row.is_none() {
            *ivars.chosen.borrow_mut() = None;
        }
        ivars.reloading.set(true);
        ivars.table.reloadData();
        match row {
            Some(row) => {
                ivars.table.selectRowIndexes_byExtendingSelection(
                    &NSIndexSet::indexSetWithIndex(row),
                    false,
                );
                ivars.table.scrollRowToVisible(row as NSInteger);
            }
            // SAFETY: a nil sender is allowed.
            None => unsafe { ivars.table.deselectAll(None) },
        }
        ivars.reloading.set(false);
        self.show_chosen();
    }

    /// The contact chosen in the list, as it is kept now.
    fn chosen(&self) -> Option<Contact> {
        let chosen = self.ivars().chosen.borrow();
        let code = chosen.as_deref()?;
        self.ivars()
            .list
            .borrow()
            .iter()
            .find(|c| c.code() == code)
            .cloned()
    }

    /// The details of the contact chosen, or nothing while adding or when none is.
    fn show_chosen(&self) {
        let ivars = self.ivars();
        let contact = self.chosen().filter(|_| ivars.adding.isHidden());
        ivars.detail.setHidden(contact.is_none());
        let Some(contact) = contact else { return };
        let name = NSString::from_str(contact.name());
        ivars.detail_name.setStringValue(&name);
        ivars
            .detail_code
            .setStringValue(&NSString::from_str(contact.code()));
        let number = match contacts().verification_number(&contact) {
            Ok(number) => number,
            Err(error) => {
                self.say(&explanation(error));
                None
            }
        };
        ivars.verification.setHidden(number.is_none());
        ivars.needs_identity.setHidden(number.is_some());
        if let Some(number) = number {
            ivars.number.setStringValue(&NSString::from_str(&number));
            ivars.verified.setState(if contact.is_verified() {
                NSControlStateValueOn
            } else {
                NSControlStateValueOff
            });
            ivars.compare.setStringValue(&format(
                &tr(
                    "Compare este número com o que %@ vê, em pessoa ou por chamada. Só é igual nos dois dispositivos quando os códigos que trocaram são os verdadeiros. É opcional.",
                ),
                &[name],
            ));
        }
    }

    /// Why the last change to the contact chosen was refused.
    fn say(&self, failure: &NSString) {
        let failure_label = &self.ivars().detail_failure;
        failure_label.setStringValue(failure);
        failure_label.setHidden(false);
    }

    fn start_adding(&self) {
        let ivars = self.ivars();
        *ivars.chosen.borrow_mut() = None;
        ivars.reloading.set(true);
        // SAFETY: a nil sender is allowed.
        unsafe { ivars.table.deselectAll(None) };
        ivars.reloading.set(false);
        for field in [&ivars.code, &ivars.name] {
            field.setStringValue(&NSString::new());
        }
        ivars.code_length.set(0);
        ivars.add_failure.setHidden(true);
        ivars.adding.setHidden(false);
        self.check_code(false);
        self.show_chosen();
        if let Some(window) = self.window() {
            window.makeFirstResponder(Some(&ivars.code));
        }
    }

    /// «Adicionar contacto» closed, with nothing saved.
    fn stop_adding(&self) {
        self.close_adding();
        self.show_chosen();
    }

    fn close_adding(&self) {
        let ivars = self.ivars();
        if let Some(window) = self.window() {
            window.makeFirstResponder(None);
        }
        ivars.adding.setHidden(true);
    }

    fn is_code_field(&self, notification: &NSNotification) -> bool {
        let code: *const NSTextField = &*self.ivars().code;
        notification
            .object()
            .is_some_and(|field| std::ptr::eq(Retained::as_ptr(&field).cast(), code))
    }

    /// Checks the code as it is now. A code that cannot be saved is explained, and the name is
    /// asked for only once it can; «not valid» waits for a code that is `whole`: pasted, or a
    /// field that was left.
    fn check_code(&self, whole: bool) {
        let ivars = self.ivars();
        let text = ivars.code.stringValue().to_string();
        let checked = if text.trim().is_empty() {
            Err(None)
        } else {
            contacts().check_new_code(&text).map_err(Some)
        };
        let problem = match checked {
            Err(Some(HideError::InvalidCode)) if !whole => None,
            Err(problem) => problem,
            Ok(()) => None,
        };
        match problem {
            Some(problem) => {
                ivars
                    .code_problem
                    .setStringValue(&code_explanation(problem, &text));
                ivars.code_problem.setHidden(false);
                ivars.code_hint.setHidden(true);
            }
            None => {
                ivars.code_problem.setHidden(true);
                ivars.code_hint.setHidden(false);
            }
        }
        let accepted = checked.is_ok();
        let was_enabled = ivars.name.isEnabled();
        ivars.name.setEnabled(accepted);
        if accepted
            && !was_enabled
            && whole
            && let Some(window) = self.window()
        {
            window.makeFirstResponder(Some(&ivars.name));
        }
        self.update_save();
    }

    /// «Guardar» once the code can be saved and there is a name.
    fn update_save(&self) {
        let ivars = self.ivars();
        let named = !ivars.name.stringValue().to_string().trim().is_empty();
        ivars.save.setEnabled(ivars.name.isEnabled() && named);
    }

    fn save_new(&self) {
        let ivars = self.ivars();
        let code = ivars.code.stringValue().to_string();
        match contacts().add(&code, &ivars.name.stringValue().to_string()) {
            Ok(contact) => {
                self.close_adding();
                *ivars.chosen.borrow_mut() = Some(contact.code().to_owned());
                self.reload();
            }
            Err(
                problem @ (HideError::InvalidCode
                | HideError::DuplicateContact
                | HideError::OwnCode),
            ) => {
                ivars
                    .code_problem
                    .setStringValue(&code_explanation(problem, &code));
                ivars.code_problem.setHidden(false);
                ivars.code_hint.setHidden(true);
                ivars.add_failure.setHidden(true);
            }
            Err(failure) => {
                ivars.add_failure.setStringValue(&explanation(failure));
                ivars.add_failure.setHidden(false);
            }
        }
    }

    /// The contact as a change left it, or why it was refused. `draft` is the code offered,
    /// to say under which name it is already saved.
    fn changed(&self, change: Result<Contact, HideError>, draft: &str) {
        match change {
            Ok(contact) => {
                self.ivars().detail_failure.setHidden(true);
                *self.ivars().chosen.borrow_mut() = Some(contact.code().to_owned());
                self.reload();
            }
            Err(failure) => {
                self.reload();
                self.say(&code_explanation(failure, draft));
            }
        }
    }

    fn ask_rename(&self) {
        let Some(contact) = self.chosen() else { return };
        let field = sheet_field(&NSString::from_str(contact.name()), &tr("Nome"), self.mtm());
        let alert = self.alert(&tr("Mudar o nome"), None, &[tr("Guardar"), tr("Cancelar")]);
        alert.setAccessoryView(Some(&field));
        alert.window().setInitialFirstResponder(Some(&field));
        let answer = field.clone();
        self.present(&alert, move |this| {
            let name = answer.stringValue().to_string();
            this.changed(contacts().rename(&contact, &name), "");
        });
    }

    fn ask_replace(&self) {
        let Some(contact) = self.chosen() else { return };
        let field = sheet_field(&NSString::new(), &tr("Ligação ou código"), self.mtm());
        for_codes(&field);
        let message = NSString::from_str(&format!(
            "{}\n\n{}",
            tr("Cole a nova ligação ou o novo código desta pessoa."),
            tr(
                "Substitua o código quando esta pessoa criar uma identidade nova. O nome mantém-se e a verificação tem de ser repetida."
            ),
        ));
        let alert = self.alert(
            &tr("Substituir código"),
            Some(&message),
            &[tr("Substituir"), tr("Cancelar")],
        );
        alert.setAccessoryView(Some(&field));
        alert.window().setInitialFirstResponder(Some(&field));
        let answer = field.clone();
        self.present(&alert, move |this| {
            let code = answer.stringValue().to_string();
            this.changed(contacts().replace_code(&contact, &code), &code);
        });
    }

    fn ask_remove(&self) {
        let Some(contact) = self.chosen() else { return };
        let alert = self.alert(
            &tr("Apagar este contacto?"),
            Some(&tr(
                "Deixa de poder destinar-lhe mensagens até voltar a guardar o código.",
            )),
            &[tr("Apagar"), tr("Cancelar")],
        );
        alert
            .buttons()
            .objectAtIndex(0)
            .setHasDestructiveAction(true);
        self.present(&alert, move |this| match contacts().remove(&contact) {
            Ok(()) => {
                *this.ivars().chosen.borrow_mut() = None;
                this.reload();
            }
            Err(failure) => this.say(&explanation(failure)),
        });
    }

    fn alert(
        &self,
        message: &NSString,
        information: Option<&NSString>,
        buttons: &[Retained<NSString>],
    ) -> Retained<NSAlert> {
        let alert = NSAlert::new(self.mtm());
        alert.setMessageText(message);
        if let Some(information) = information {
            alert.setInformativeText(information);
        }
        for (at, title) in buttons.iter().enumerate() {
            let button = alert.addButtonWithTitle(title);
            // The last button is «Cancelar», which Escape chooses.
            if at + 1 == buttons.len() {
                button.setKeyEquivalent(ns_string!("\u{1b}"));
            }
        }
        alert
    }

    /// Shows `alert` as a sheet of the window; `confirmed` runs when its first button is chosen.
    fn present(&self, alert: &NSAlert, confirmed: impl Fn(&ContactList) + 'static) {
        let Some(window) = self.window() else { return };
        let weak = Weak::from_retained(&self.retain());
        let handler = RcBlock::new(move |response: NSModalResponse| {
            if response == NSAlertFirstButtonReturn
                && let Some(this) = weak.load()
            {
                confirmed(&this);
            }
        });
        alert.beginSheetModalForWindow_completionHandler(&window, Some(&handler));
    }
}

/// A row of the list: the name, and the mark of a contact verified.
fn row_view(contact: &Contact, mtm: MainThreadMarker) -> Retained<NSView> {
    let name = NSTextField::labelWithString(&NSString::from_str(contact.name()), mtm);
    name.setContentCompressionResistancePriority_forOrientation(
        250.0,
        NSLayoutConstraintOrientation::Horizontal,
    );
    let mut views: Vec<Retained<NSView>> = vec![Retained::into_super(Retained::into_super(name))];
    if contact.is_verified()
        && let Some(seal) = NSImage::imageWithSystemSymbolName_accessibilityDescription(
            ns_string!("checkmark.seal.fill"),
            Some(&tr("Verificado")),
        )
    {
        let mark = NSImageView::imageViewWithImage(&seal, mtm);
        mark.setContentTintColor(Some(&NSColor::controlAccentColor()));
        views.push(Retained::into_super(Retained::into_super(mark)));
    }
    let views: Vec<&NSView> = views.iter().map(|v| &**v).collect();
    Retained::into_super(stack(
        &views,
        NSUserInterfaceLayoutOrientation::Horizontal,
        mtm,
    ))
}

/// What is wrong with the code in `text`: the iPhone's explanation, with the name a code already
/// saved has.
fn code_explanation(problem: HideError, text: &str) -> Retained<NSString> {
    if problem == HideError::DuplicateContact
        && let Ok(Some(existing)) = contacts().contact_with_code(text)
    {
        return format(
            &tr("Este código já está guardado como «%@»."),
            &[NSString::from_str(existing.name())],
        );
    }
    explanation(problem)
}

/// A field that takes a code: nothing the system suggests or corrects goes into it, as with
/// `autocorrectionDisabled()` on the iPhone. A code is pasted whole, and a word completed or
/// predicted into it (macOS 14 accepts a prediction with Tab) would make it another code.
fn for_codes(field: &NSTextField) {
    field.setAutomaticTextCompletionEnabled(false);
    // The input traits of macOS 14 and later (NSTextInputTraitTypeNo is 1); older systems
    // have none to turn off.
    const NO: NSInteger = 1;
    // SAFETY: each setter is sent only where the field answers it, and takes an
    // NSTextInputTraitType, an NSInteger.
    unsafe {
        if field.respondsToSelector(sel!(setInlinePredictionType:)) {
            let () = msg_send![field, setInlinePredictionType: NO];
        }
        if field.respondsToSelector(sel!(setAutocorrectionType:)) {
            let () = msg_send![field, setAutocorrectionType: NO];
        }
        if field.respondsToSelector(sel!(setSpellCheckingType:)) {
            let () = msg_send![field, setSpellCheckingType: NO];
        }
        if field.respondsToSelector(sel!(setTextCompletionType:)) {
            let () = msg_send![field, setTextCompletionType: NO];
        }
    }
}

fn text_field(
    placeholder: &NSString,
    identifier: &str,
    mtm: MainThreadMarker,
) -> Retained<NSTextField> {
    let field = NSTextField::textFieldWithString(&NSString::new(), mtm);
    field.setPlaceholderString(Some(placeholder));
    field.setAccessibilityIdentifier(Some(&NSString::from_str(identifier)));
    field
}

/// The field of a sheet, with `text` in it.
fn sheet_field(
    text: &NSString,
    placeholder: &NSString,
    mtm: MainThreadMarker,
) -> Retained<NSTextField> {
    let field = NSTextField::textFieldWithString(text, mtm);
    field.setPlaceholderString(Some(placeholder));
    field.setFrame(NSRect::new(
        NSPoint::new(0.0, 0.0),
        NSSize::new(300.0, 24.0),
    ));
    field
}

fn failure_label(mtm: MainThreadMarker) -> Retained<NSTextField> {
    let failure = label(&NSString::new(), false, mtm);
    failure.setTextColor(Some(&NSColor::systemRedColor()));
    failure.setHidden(true);
    failure
}

fn header(text: &NSString, mtm: MainThreadMarker) -> Retained<NSTextField> {
    let header = NSTextField::labelWithString(text, mtm);
    header.setFont(Some(&NSFont::boldSystemFontOfSize(
        NSFont::smallSystemFontSize(),
    )));
    header.setTextColor(Some(&NSColor::secondaryLabelColor()));
    header
}

/// A vertical stack whose views are as wide as it is.
fn column(views: &[&NSView], mtm: MainThreadMarker) -> Retained<NSStackView> {
    let column = stack(views, NSUserInterfaceLayoutOrientation::Vertical, mtm);
    column.setAlignment(NSLayoutAttribute::Leading);
    for view in views {
        view.widthAnchor()
            .constraintLessThanOrEqualToAnchor(&column.widthAnchor())
            .setActive(true);
    }
    column
}
