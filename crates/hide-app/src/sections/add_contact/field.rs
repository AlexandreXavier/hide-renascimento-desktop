//! The fields of «Adicionar contacto»: text fields as AppKit makes them, each typed in a text view
//! of its own, which takes what is pasted or dropped on it. Words go into the field as into any
//! other, and an image goes to the form, which reads its QR ([`FormPaste`]), as in the message of
//! Ocultar.

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, ProtocolObject};
use objc2::{
    ClassType, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel,
};
use objc2_app_kit::{
    NSActionCell, NSCell, NSControl, NSDragOperation, NSDraggingInfo, NSMenuItem, NSPasteboard,
    NSResponder, NSText, NSTextField, NSTextFieldCell, NSTextView, NSView,
};
use objc2_foundation::{NSObject, NSRect, NSString};

use super::AddContactForm;
use crate::{Dropped, FormField, FormPaste};

pub(super) struct EditorIvars {
    field: FormField,
}

define_class!(
    #[unsafe(super(NSTextView, NSText, NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HIDEFormFieldEditor"]
    #[ivars = EditorIvars]
    struct FieldEditor;

    impl FieldEditor {
        #[unsafe(method(paste:))]
        fn paste(&self, sender: Option<&AnyObject>) {
            match self.form_for(&NSPasteboard::generalPasteboard()) {
                Some(form) => form.paste_qr(),
                // SAFETY: NSTextView answers paste:, which takes the sender.
                None => unsafe { msg_send![super(self), paste: sender] },
            }
        }

        #[unsafe(method(validateMenuItem:))]
        fn validate_menu_item(&self, item: &NSMenuItem) -> bool {
            let image = item.action() == Some(sel!(paste:))
                && self.form_for(&NSPasteboard::generalPasteboard()).is_some();
            // SAFETY: NSTextView validates its own items.
            image || unsafe { msg_send![super(self), validateMenuItem: item] }
        }

        #[unsafe(method(draggingEntered:))]
        fn dragging_entered(&self, sender: &ProtocolObject<dyn NSDraggingInfo>) -> NSDragOperation {
            let pasteboard = sender.draggingPasteboard();
            match self.form_for_drag(&pasteboard) {
                Some(form) => form.qr_drag_operation(&pasteboard),
                // SAFETY: NSTextView is a dragging destination.
                None => unsafe { msg_send![super(self), draggingEntered: sender] },
            }
        }

        #[unsafe(method(draggingUpdated:))]
        fn dragging_updated(&self, sender: &ProtocolObject<dyn NSDraggingInfo>) -> NSDragOperation {
            let pasteboard = sender.draggingPasteboard();
            match self.form_for_drag(&pasteboard) {
                Some(form) => form.qr_drag_operation(&pasteboard),
                // SAFETY: NSTextView is a dragging destination.
                None => unsafe { msg_send![super(self), draggingUpdated: sender] },
            }
        }

        #[unsafe(method(prepareForDragOperation:))]
        fn prepare_for_drag_operation(&self, sender: &ProtocolObject<dyn NSDraggingInfo>) -> bool {
            match self.form_for_drag(&sender.draggingPasteboard()) {
                Some(_) => true,
                // SAFETY: NSTextView is a dragging destination.
                None => unsafe { msg_send![super(self), prepareForDragOperation: sender] },
            }
        }

        #[unsafe(method(performDragOperation:))]
        fn perform_drag_operation(&self, sender: &ProtocolObject<dyn NSDraggingInfo>) -> bool {
            let pasteboard = sender.draggingPasteboard();
            match self.form_for_drag(&pasteboard) {
                Some(form) => form.drop_qr(&pasteboard),
                // SAFETY: NSTextView is a dragging destination.
                None => unsafe { msg_send![super(self), performDragOperation: sender] },
            }
        }

        #[unsafe(method(concludeDragOperation:))]
        fn conclude_drag_operation(&self, sender: Option<&ProtocolObject<dyn NSDraggingInfo>>) {
            if !self.is_image_drag(sender) {
                // SAFETY: NSTextView is a dragging destination.
                unsafe { msg_send![super(self), concludeDragOperation: sender] }
            }
        }

        #[unsafe(method(draggingExited:))]
        fn dragging_exited(&self, sender: Option<&ProtocolObject<dyn NSDraggingInfo>>) {
            if !self.is_image_drag(sender) {
                // SAFETY: NSTextView is a dragging destination.
                unsafe { msg_send![super(self), draggingExited: sender] }
            }
        }
    }
);

impl FieldEditor {
    fn new(field: FormField, mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(EditorIvars { field });
        // SAFETY: initWithFrame: is NSTextView's initialiser.
        let this: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: NSRect::ZERO] };
        this.setFieldEditor(true);
        this
    }

    /// The form, when what `pasteboard` brings is for its QR reader rather than words for the
    /// field.
    fn form_for(&self, pasteboard: &NSPasteboard) -> Option<Retained<AddContactForm>> {
        if FormPaste::of(pasteboard, Some(self.ivars().field)) != FormPaste::Qr {
            return None;
        }
        form_of(self)
    }

    /// The same for a drop, which can also be a file promised by Fotografias.
    fn form_for_drag(&self, pasteboard: &NSPasteboard) -> Option<Retained<AddContactForm>> {
        if Dropped::promises_a_file(pasteboard) {
            return form_of(self);
        }
        self.form_for(pasteboard)
    }

    fn is_image_drag(&self, sender: Option<&ProtocolObject<dyn NSDraggingInfo>>) -> bool {
        sender.is_some_and(|s| self.form_for_drag(&s.draggingPasteboard()).is_some())
    }
}

define_class!(
    /// The cell of a field, which asks the form for the text view the field is typed in. It keeps
    /// nothing of its own, as AppKit makes it.
    #[unsafe(super(NSTextFieldCell, NSActionCell, NSCell, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HIDEFormFieldCell"]
    struct FieldCell;

    impl FieldCell {
        #[unsafe(method_id(fieldEditorForView:))]
        fn field_editor(&self, view: &NSView) -> Option<Retained<NSTextView>> {
            form_of(view).and_then(|form| form.field_editor(view))
        }
    }
);

define_class!(
    /// A text field of the form, as AppKit sets one up, with the form's cell.
    #[unsafe(super(NSTextField, NSControl, NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HIDEFormField"]
    struct Field;

    impl Field {
        #[unsafe(method(cellClass))]
        fn cell_class() -> &'static AnyClass {
            FieldCell::class()
        }
    }
);

/// An empty field of the form.
pub(super) fn new(_mtm: MainThreadMarker) -> Retained<NSTextField> {
    // SAFETY: the factory, sent on the main thread, makes a text field of the class it is sent to.
    unsafe { msg_send![Field::class(), textFieldWithString: &*NSString::new()] }
}

/// The text view a field of the form is typed in, which takes images for `field`'s form.
pub(super) fn editor(field: FormField, mtm: MainThreadMarker) -> Retained<NSTextView> {
    Retained::into_super(FieldEditor::new(field, mtm))
}

/// The form `view` is in.
fn form_of(view: &NSView) -> Option<Retained<AddContactForm>> {
    // SAFETY: the views of the window are alive while it handles an event.
    let mut view = unsafe { view.superview() };
    while let Some(current) = view {
        match current.downcast::<AddContactForm>() {
            Ok(form) => return Some(form),
            // SAFETY: as above.
            Err(current) => view = unsafe { current.superview() },
        }
    }
    None
}
