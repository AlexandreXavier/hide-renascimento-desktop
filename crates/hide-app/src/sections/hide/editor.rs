//! The message being written. ⌘V pastes words into it, as any text does, and an image goes to the
//! section as the cover ([`Paste::in_ocultar`]); so does an image dropped on it.

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{ClassType, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAccessibility, NSDragOperation, NSDraggingInfo, NSFont, NSMenuItem, NSPasteboard,
    NSResponder, NSScrollView, NSText, NSTextView, NSView,
};
use objc2_foundation::NSObject;

use super::HideView;
use crate::text::tr;
use crate::{Dropped, Paste};

define_class!(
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

/// The message's editor, in the scroll view that holds it.
pub(super) fn message_editor() -> (Retained<NSScrollView>, Retained<NSTextView>) {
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
    (scroll, text)
}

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
        if Dropped::promises_a_file(pasteboard) {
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
