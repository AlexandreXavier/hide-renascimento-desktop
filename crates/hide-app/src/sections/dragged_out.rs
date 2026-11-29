//! The result of Ocultar dragged out of the window: Finder writes «imagem.png» where it is
//! dropped, and an app that takes images gets the PNG.
//!
//! What is dragged is a file promise, so the app writes no copy of its own: the PNG is written
//! once, by the app, where the person dropped it. Beside the promise goes the PNG's data, for the
//! apps that take an image rather than a file.

use std::cell::{OnceCell, RefCell};
use std::ptr;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{
    AllocAnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send,
};
use objc2_app_kit::{
    NSApplication, NSControl, NSDragOperation, NSDraggingContext, NSDraggingItem,
    NSDraggingSession, NSDraggingSource, NSEvent, NSFilePromiseProvider,
    NSFilePromiseProviderDelegate, NSImageView, NSPasteboard, NSPasteboardTypePNG,
    NSPasteboardWriting, NSResponder, NSView,
};
use objc2_foundation::{
    NSArray, NSData, NSError, NSObject, NSObjectProtocol, NSPoint, NSString, NSURL,
};

/// What is dragged out: the PNG of the result shown, and the name it gets where it is dropped.
#[derive(Clone, Debug)]
pub(super) struct DraggedPng {
    pub(super) png: Vec<u8>,
    pub(super) name: String,
}

#[derive(Default)]
pub(super) struct ViewIvars {
    /// What is dragged out; `None` while no result is shown.
    png: RefCell<Option<DraggedPng>>,
    /// What to do once a destination took the image.
    on_dragged_out: OnceCell<Box<dyn Fn()>>,
    /// The promise of the drag under way, kept until the destination has written it.
    promise: RefCell<Option<Retained<ResultPromise>>>,
}

define_class!(
    /// The image of the result, which can be dragged out of the window, also while the window is
    /// in the background: the window stays where it is, behind Finder.
    #[unsafe(super(NSImageView, NSControl, NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HIDEResultImageView"]
    #[ivars = ViewIvars]
    pub(super) struct ResultImageView;

    impl ResultImageView {
        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(shouldDelayWindowOrderingForEvent:))]
        fn should_delay_window_ordering(&self, _event: &NSEvent) -> bool {
            true
        }

        /// Nothing happens on a click: the image is only dragged.
        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, _event: &NSEvent) {}

        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, event: &NSEvent) {
            self.begin_drag(event);
        }
    }

    unsafe impl NSObjectProtocol for ResultImageView {}

    unsafe impl NSDraggingSource for ResultImageView {
        #[unsafe(method(draggingSession:sourceOperationMaskForDraggingContext:))]
        fn operation_mask(
            &self,
            _session: &NSDraggingSession,
            _context: NSDraggingContext,
        ) -> NSDragOperation {
            // A copy: the result stays here until it is closed.
            NSDragOperation::Copy
        }

        #[unsafe(method(draggingSession:endedAtPoint:operation:))]
        fn ended(&self, _session: &NSDraggingSession, _point: NSPoint, operation: NSDragOperation) {
            if operation != NSDragOperation::None
                && let Some(on_dragged_out) = self.ivars().on_dragged_out.get()
            {
                on_dragged_out();
            }
        }
    }
);

impl ResultImageView {
    pub(super) fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(ViewIvars::default());
        // SAFETY: init is NSImageView's initialiser.
        unsafe { msg_send![super(this), init] }
    }

    /// What is dragged out; `None` while no result is shown.
    pub(super) fn set_png(&self, png: Option<DraggedPng>) {
        self.ivars().png.replace(png);
        self.ivars().promise.replace(None);
    }

    /// `on_dragged_out` runs each time a destination takes the image.
    pub(super) fn on_dragged_out(&self, on_dragged_out: impl Fn() + 'static) {
        let _ = self.ivars().on_dragged_out.set(Box::new(on_dragged_out));
    }

    fn begin_drag(&self, event: &NSEvent) {
        let Some(dragged) = self.ivars().png.borrow().clone() else {
            return;
        };
        // The window does not come forward for a drag.
        NSApplication::sharedApplication(self.mtm()).preventWindowOrdering();
        let promise = ResultPromise::new(dragged);
        let item = NSDraggingItem::initWithPasteboardWriter(
            NSDraggingItem::alloc(),
            ProtocolObject::<dyn NSPasteboardWriting>::from_ref(&*promise),
        );
        let image = self.image();
        // SAFETY: the contents of a dragging item can be an NSImage.
        unsafe {
            item.setDraggingFrame_contents(
                self.bounds(),
                image.as_deref().map(|image| image.as_ref() as &AnyObject),
            )
        };
        self.ivars().promise.replace(Some(promise));
        self.beginDraggingSessionWithItems_event_source(
            &NSArray::from_retained_slice(&[item]),
            event,
            ProtocolObject::from_ref(self),
        );
    }
}

define_class!(
    /// The file promised to where the result is dropped, with the PNG's data beside it.
    #[unsafe(super(NSFilePromiseProvider, NSObject))]
    #[name = "HIDEResultPromise"]
    #[ivars = DraggedPng]
    pub(super) struct ResultPromise;

    unsafe impl NSObjectProtocol for ResultPromise {}

    unsafe impl NSPasteboardWriting for ResultPromise {
        /// The promise's own types, and the PNG's.
        #[unsafe(method_id(writableTypesForPasteboard:))]
        fn writable_types(&self, pasteboard: &NSPasteboard) -> Retained<NSArray<NSString>> {
            // SAFETY: NSFilePromiseProvider answers writableTypesForPasteboard:.
            let promised: Retained<NSArray<NSString>> =
                unsafe { msg_send![super(self), writableTypesForPasteboard: pasteboard] };
            let mut types = promised.to_vec();
            // SAFETY: a constant of AppKit.
            types.push(unsafe { NSPasteboardTypePNG }.retain());
            NSArray::from_retained_slice(&types)
        }

        #[unsafe(method_id(pasteboardPropertyListForType:))]
        fn property_list(&self, kind: &NSString) -> Option<Retained<AnyObject>> {
            // SAFETY: a constant of AppKit.
            if kind == unsafe { NSPasteboardTypePNG } {
                Some(NSData::with_bytes(&self.ivars().png).into())
            } else {
                // SAFETY: NSFilePromiseProvider answers pasteboardPropertyListForType:.
                unsafe { msg_send![super(self), pasteboardPropertyListForType: kind] }
            }
        }
    }

    unsafe impl NSFilePromiseProviderDelegate for ResultPromise {
        #[unsafe(method_id(filePromiseProvider:fileNameForType:))]
        fn file_name(
            &self,
            _provider: &NSFilePromiseProvider,
            _kind: &NSString,
        ) -> Retained<NSString> {
            NSString::from_str(&self.ivars().name)
        }

        /// Writes the PNG where it was dropped. The main queue calls it, as nothing says
        /// otherwise.
        #[unsafe(method(filePromiseProvider:writePromiseToURL:completionHandler:))]
        fn write(
            &self,
            _provider: &NSFilePromiseProvider,
            url: &NSURL,
            completion: &block2::DynBlock<dyn Fn(*mut NSError)>,
        ) {
            let written = url
                .path()
                .ok_or(None)
                .and_then(|path| std::fs::write(path.to_string(), &self.ivars().png).map_err(Some));
            match written {
                Ok(()) => completion.call((ptr::null_mut(),)),
                Err(error) => {
                    let code = error.and_then(|e| e.raw_os_error()).unwrap_or(0);
                    // SAFETY: no user info.
                    let error = unsafe {
                        NSError::errorWithDomain_code_userInfo(
                            &NSString::from_str("NSPOSIXErrorDomain"),
                            code as isize,
                            None,
                        )
                    };
                    completion.call((Retained::as_ptr(&error) as *mut NSError,));
                }
            }
        }
    }
);

impl ResultPromise {
    fn new(dragged: DraggedPng) -> Retained<Self> {
        let this = Self::alloc().set_ivars(dragged);
        // SAFETY: init is NSFilePromiseProvider's initialiser.
        let this: Retained<Self> = unsafe { msg_send![super(this), init] };
        // SAFETY: a constant of AppKit, a UTI.
        this.setFileType(unsafe { NSPasteboardTypePNG });
        this.setDelegate(Some(ProtocolObject::from_ref(&*this)));
        this
    }
}
