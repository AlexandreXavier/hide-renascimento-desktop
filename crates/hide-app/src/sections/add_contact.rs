//! «Adicionar contacto», as AddContactView.swift has it on the iPhone: a code and a name, saved as
//! a contact. Contactos shows it in its column; Ocultar («Adicionar contacto…») and Extrair
//! («Guardar como contacto», with the sender's code already in it) show it in a sheet
//! ([`ask_for_contact`]).
//!
//! It takes a link, a code alone or any text that holds one, pasted or typed. The code is checked
//! as soon as it is whole, and the name is asked for only once the code can be saved: an invalid
//! code, one already saved (with its name) or this Mac's own is explained first. While a code is
//! being typed, «not valid» waits until the field is left.
//!
//! The code also comes from the QR the other person shows, read in an image ([`qr`]) where the
//! iPhone uses the camera (ADR-0005).

mod field;
mod qr;

use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;

use hide_core::{Contact, HideError};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAccessibility, NSBackingStoreType, NSButton, NSControlTextEditingDelegate, NSDragOperation,
    NSDraggingDestination, NSDraggingInfo, NSFont, NSLayoutAttribute, NSMenuItem, NSPanel,
    NSResponder, NSStackView, NSTextField, NSTextFieldDelegate, NSTextView,
    NSUserInterfaceLayoutOrientation, NSView, NSWindow, NSWindowStyleMask,
};
use objc2_foundation::{
    NSInteger, NSNotification, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString,
    ns_string,
};

use super::controls::{button, failure_label, header, label, stack};
use crate::changes::{self, Change};
use crate::contacts::contacts;
use crate::explanation::explanation;
use crate::text::{format, tr};
use crate::{Dropped, FormField};

/// The accessibility identifiers of the iPhone, for the UI tests.
const CODE_IDENTIFIER: &str = "codigo-do-contacto";
const NAME_IDENTIFIER: &str = "nome-do-contacto";
const PROBLEM_IDENTIFIER: &str = "problema-do-codigo";

/// What the form says when it closes: the contact saved, or nothing for «Cancelar».
type Done = Box<dyn Fn(Option<Contact>)>;

pub(crate) struct Ivars {
    code: Retained<NSTextField>,
    /// The length of the code before its last change: a jump of more than one is a paste.
    code_length: Cell<usize>,
    code_hint: Retained<NSTextField>,
    code_problem: Retained<NSTextField>,
    /// The QR image being read: a newer one, or anything typed, makes it no longer wanted.
    reading: Cell<u64>,
    /// The text views the code and the name are typed in.
    editors: OnceCell<[Retained<NSTextView>; 2]>,
    name: Retained<NSTextField>,
    failure: Retained<NSTextField>,
    save: Retained<NSButton>,
    done: RefCell<Option<Done>>,
}

define_class!(
    #[unsafe(super(NSStackView, NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HIDEAddContactForm"]
    #[ivars = Ivars]
    pub(crate) struct AddContactForm;

    impl AddContactForm {
        #[unsafe(method(cancelAdding:))]
        fn cancel_adding(&self, _sender: Option<&AnyObject>) {
            self.finish(None);
        }

        #[unsafe(method(saveContact:))]
        fn save_contact(&self, _sender: Option<&AnyObject>) {
            self.save();
        }

        #[unsafe(method(readQRImage:))]
        fn read_qr_image(&self, _sender: Option<&AnyObject>) {
            self.choose_qr_image();
        }

        /// Ficheiro → Abrir… (⌘O) in the sheet.
        #[unsafe(method(openDocument:))]
        fn open_document(&self, _sender: Option<&AnyObject>) {
            self.choose_qr_image();
        }

        /// Editar → Colar (⌘V) while neither field is being typed in.
        #[unsafe(method(paste:))]
        fn paste(&self, _sender: Option<&AnyObject>) {
            self.paste_qr();
        }

        #[unsafe(method(validateMenuItem:))]
        fn validate_menu_item(&self, item: &NSMenuItem) -> bool {
            item.action() != Some(sel!(paste:)) || self.can_paste_qr()
        }
    }

    /// An image dragged onto the form, from Finder, Fotografias, a screenshot's thumbnail or any
    /// other app.
    unsafe impl NSDraggingDestination for AddContactForm {
        #[unsafe(method(draggingEntered:))]
        fn dragging_entered(&self, sender: &ProtocolObject<dyn NSDraggingInfo>) -> NSDragOperation {
            self.qr_drag_operation(&sender.draggingPasteboard())
        }

        #[unsafe(method(performDragOperation:))]
        fn perform_drag_operation(&self, sender: &ProtocolObject<dyn NSDraggingInfo>) -> bool {
            self.drop_qr(&sender.draggingPasteboard())
        }
    }

    unsafe impl NSObjectProtocol for AddContactForm {}

    unsafe impl NSControlTextEditingDelegate for AddContactForm {
        #[unsafe(method(controlTextDidChange:))]
        fn control_text_did_change(&self, notification: &NSNotification) {
            if self.is_code_field(notification) {
                self.stop_reading();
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

    unsafe impl NSTextFieldDelegate for AddContactForm {}
);

impl AddContactForm {
    pub(super) fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let title = NSTextField::labelWithString(&tr("Adicionar contacto"), mtm);
        title.setFont(Some(
            &NSFont::boldSystemFontOfSize(NSFont::systemFontSize()),
        ));
        let code = text_field(&tr("Ligação ou código"), CODE_IDENTIFIER, mtm);
        code.setFont(NSFont::userFixedPitchFontOfSize(NSFont::smallSystemFontSize()).as_deref());
        for_codes(&code);
        let read_qr = button(&tr("Ler QR de uma imagem…"), sel!(readQRImage:), mtm);
        let code_hint = label(&hint(), true, mtm);
        let code_problem = failure_label(mtm);
        code_problem.setAccessibilityIdentifier(Some(&NSString::from_str(PROBLEM_IDENTIFIER)));
        let name = text_field(&tr("Nome"), NAME_IDENTIFIER, mtm);
        let failure = failure_label(mtm);
        let cancel = button(&tr("Cancelar"), sel!(cancelAdding:), mtm);
        cancel.setKeyEquivalent(ns_string!("\u{1b}"));
        let save = button(&tr("Guardar"), sel!(saveContact:), mtm);
        let buttons = stack(
            &[&cancel, &save],
            NSUserInterfaceLayoutOrientation::Horizontal,
            mtm,
        );

        let this = Self::alloc(mtm).set_ivars(Ivars {
            code,
            code_length: Cell::new(0),
            code_hint,
            code_problem,
            reading: Cell::new(0),
            editors: OnceCell::new(),
            name,
            failure,
            save,
            done: RefCell::new(None),
        });
        // SAFETY: initWithFrame: is NSView's designated initialiser.
        let this: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: NSRect::ZERO] };
        let ivars = this.ivars();
        for control in [&cancel, &ivars.save, &read_qr] {
            // SAFETY: the form answers the buttons' actions, and keeps them alive.
            unsafe { control.setTarget(Some(&this)) };
        }
        // SAFETY: the form is the delegate of its fields, and outlives them.
        unsafe {
            let delegate = ProtocolObject::from_ref(&*this);
            ivars.code.setDelegate(Some(delegate));
            ivars.name.setDelegate(Some(delegate));
        }

        this.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
        this.setAlignment(NSLayoutAttribute::Leading);
        let views: [&NSView; 10] = [
            &title,
            &header(&tr("Código"), mtm),
            &ivars.code,
            &read_qr,
            &ivars.code_hint,
            &ivars.code_problem,
            &header(&tr("Nome"), mtm),
            &ivars.name,
            &ivars.failure,
            &buttons,
        ];
        for view in views {
            this.addArrangedSubview(view);
            view.widthAnchor()
                .constraintLessThanOrEqualToAnchor(&this.widthAnchor())
                .setActive(true);
        }
        for field in [&ivars.code, &ivars.name] {
            field
                .widthAnchor()
                .constraintEqualToAnchor(&this.widthAnchor())
                .setActive(true);
        }
        this.registerForDraggedTypes(&Dropped::dragged_types());
        let _ = this.ivars().editors.set([
            field::editor(FormField::Code, mtm),
            field::editor(FormField::Name, mtm),
        ]);
        this
    }

    /// The text view `field` is typed in, when it is one of the form's fields.
    fn field_editor(&self, field: &NSView) -> Option<Retained<NSTextView>> {
        let ivars = self.ivars();
        let fields: [&NSView; 2] = [&ivars.code, &ivars.name];
        let at = fields.iter().position(|&own| std::ptr::eq(own, field))?;
        ivars.editors.get().map(|editors| editors[at].clone())
    }

    /// Empty again, or with `code` in it, checked at once as one that arrives whole; the code
    /// field takes the keyboard. `done` runs once, when the form is saved or cancelled.
    pub(super) fn start(&self, code: Option<&str>, done: impl Fn(Option<Contact>) + 'static) {
        let ivars = self.ivars();
        self.stop_reading();
        *ivars.done.borrow_mut() = Some(Box::new(done));
        ivars
            .code
            .setStringValue(&NSString::from_str(code.unwrap_or_default()));
        ivars.name.setStringValue(&NSString::new());
        ivars.code_length.set(ivars.code.stringValue().length());
        ivars.failure.setHidden(true);
        self.check_code(code.is_some());
        if let Some(window) = self.window() {
            let first: &NSView = if ivars.name.isEnabled() {
                &ivars.name
            } else {
                &ivars.code
            };
            window.makeFirstResponder(Some(first));
        }
    }

    fn finish(&self, saved: Option<Contact>) {
        self.stop_reading();
        if let Some(window) = self.window() {
            window.makeFirstResponder(None);
        }
        let done = self.ivars().done.borrow_mut().take();
        if let Some(done) = done {
            done(saved);
        }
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
        self.show_problem(problem, &text);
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

    fn show_problem(&self, problem: Option<HideError>, code: &str) {
        let ivars = self.ivars();
        if let Some(problem) = problem {
            ivars
                .code_problem
                .setStringValue(&code_explanation(problem, code));
        }
        ivars.code_problem.setHidden(problem.is_none());
        ivars.code_hint.setStringValue(&hint());
        ivars.code_hint.setHidden(problem.is_some());
    }

    /// «Guardar» once the code can be saved and there is a name.
    fn update_save(&self) {
        let ivars = self.ivars();
        let named = !ivars.name.stringValue().to_string().trim().is_empty();
        ivars.save.setEnabled(ivars.name.isEnabled() && named);
    }

    fn save(&self) {
        let ivars = self.ivars();
        let code = ivars.code.stringValue().to_string();
        match contacts().add(&code, &ivars.name.stringValue().to_string()) {
            Ok(contact) => {
                changes::announce(Change::Contacts);
                self.finish(Some(contact));
            }
            Err(
                problem @ (HideError::InvalidCode
                | HideError::DuplicateContact
                | HideError::OwnCode),
            ) => {
                self.show_problem(Some(problem), &code);
                ivars.failure.setHidden(true);
            }
            Err(failure) => {
                ivars.failure.setStringValue(&explanation(failure));
                ivars.failure.setHidden(false);
            }
        }
    }
}

/// «Adicionar contacto» in a sheet of the window `view` is in, with `code` in it when there is
/// one. `saved` runs with the contact once it is saved; «Cancelar» closes it with nothing saved.
pub(super) fn ask_for_contact(
    view: &NSView,
    code: Option<&str>,
    saved: impl Fn(Contact) + 'static,
) {
    let Some(parent) = view.window() else { return };
    let mtm = view.mtm();
    let form = AddContactForm::new(mtm);
    let panel = NSPanel::initWithContentRect_styleMask_backing_defer(
        NSPanel::alloc(mtm),
        NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(420.0, 300.0)),
        NSWindowStyleMask::Titled,
        NSBackingStoreType::Buffered,
        false,
    );
    // SAFETY: the panel is kept by the closure below, not released when it closes.
    unsafe { panel.setReleasedWhenClosed(false) };
    let content = NSView::new(mtm);
    content.addSubview(&form);
    form.setTranslatesAutoresizingMaskIntoConstraints(false);
    for constraint in [
        form.leadingAnchor()
            .constraintEqualToAnchor_constant(&content.leadingAnchor(), 20.0),
        form.trailingAnchor()
            .constraintEqualToAnchor_constant(&content.trailingAnchor(), -20.0),
        form.topAnchor()
            .constraintEqualToAnchor_constant(&content.topAnchor(), 20.0),
        form.bottomAnchor()
            .constraintEqualToAnchor_constant(&content.bottomAnchor(), -20.0),
        form.widthAnchor().constraintEqualToConstant(380.0),
    ] {
        constraint.setActive(true);
    }
    panel.setContentView(Some(&content));

    // The panel is kept until the form closes the sheet; then nothing holds it.
    let ended: Rc<RefCell<Option<Retained<NSPanel>>>> = Rc::new(RefCell::new(Some(panel.clone())));
    let window: Retained<NSWindow> = parent.clone();
    parent.beginSheet_completionHandler(&panel, None);
    form.start(code, move |contact| {
        if let Some(panel) = ended.borrow_mut().take() {
            window.endSheet(&panel);
        }
        if let Some(contact) = contact {
            saved(contact);
        }
    });
}

/// What is wrong with the code in `text`: the iPhone's explanation, with the name a code already
/// saved has.
pub(super) fn code_explanation(problem: HideError, text: &str) -> Retained<NSString> {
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
pub(super) fn for_codes(field: &NSTextField) {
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

/// What the code field takes, said under it.
fn hint() -> Retained<NSString> {
    tr(
        "Cole a ligação ou o código que a pessoa partilhou consigo, ou uma imagem com o QR dela, que também pode arrastar para aqui.",
    )
}

fn text_field(
    placeholder: &NSString,
    identifier: &str,
    mtm: MainThreadMarker,
) -> Retained<NSTextField> {
    let field = field::new(mtm);
    field.setPlaceholderString(Some(placeholder));
    field.setAccessibilityIdentifier(Some(&NSString::from_str(identifier)));
    field
}
