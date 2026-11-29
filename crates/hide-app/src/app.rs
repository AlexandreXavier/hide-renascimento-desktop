//! The application: its delegate and the entry point the Xcode wrapper calls.

use std::cell::OnceCell;

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, available, define_class, msg_send};
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate};
use objc2_foundation::{NSArray, NSNotification, NSObject, NSObjectProtocol, NSURL};

use crate::menu;
use crate::window::MainWindowController;
use crate::{Dropped, ReceivedImage, Sharing};

#[derive(Default)]
pub(crate) struct Ivars {
    window: OnceCell<Retained<MainWindowController>>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HIDEAppDelegate"]
    #[ivars = Ivars]
    pub(crate) struct AppDelegate;

    unsafe impl NSObjectProtocol for AppDelegate {}

    unsafe impl NSApplicationDelegate for AppDelegate {
        /// The window is made before launching ends: an image opened with «Abrir com» or dropped
        /// on the Dock icon while the app was closed arrives before applicationDidFinishLaunching:.
        #[unsafe(method(applicationWillFinishLaunching:))]
        fn will_finish_launching(&self, _notification: &NSNotification) {
            let mtm = self.mtm();
            // A copy shared, or a file received, before a crash is not kept.
            Sharing::discard_left_over();
            Dropped::discard_left_over();
            menu::install(mtm);
            let _ = self.ivars().window.set(MainWindowController::new(mtm));
        }

        #[unsafe(method(applicationDidFinishLaunching:))]
        fn did_finish_launching(&self, _notification: &NSNotification) {
            let mtm = self.mtm();
            if let Some(window) = self.ivars().window.get() {
                // SAFETY: a nil sender is allowed.
                unsafe { window.showWindow(None) };
            }
            let app = NSApplication::sharedApplication(mtm);
            if available!(macos = 14.0) {
                app.activate();
            } else {
                #[allow(deprecated)]
                app.activateIgnoringOtherApps(true);
            }
        }

        /// «Abrir com → HIDE» in Finder, or images dropped on the Dock icon: the app declares itself
        /// a viewer of PNG and JPEG (Config/Info.plist). The first image goes to Extrair.
        #[unsafe(method(application:openURLs:))]
        fn open_urls(&self, _app: &NSApplication, urls: &NSArray<NSURL>) {
            let image = urls
                .to_vec()
                .iter()
                .find_map(|url| ReceivedImage::from_url(url));
            if let (Some(image), Some(window)) = (image, self.ivars().window.get()) {
                window.receive(image);
            }
        }

        /// No copy of an image shared or received stays behind.
        #[unsafe(method(applicationWillTerminate:))]
        fn will_terminate(&self, _notification: &NSNotification) {
            Sharing::discard_left_over();
            Dropped::discard_left_over();
        }

        #[unsafe(method(applicationShouldTerminateAfterLastWindowClosed:))]
        fn should_terminate_after_last_window_closed(&self, _app: &NSApplication) -> bool {
            true
        }
    }
);

impl AppDelegate {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Ivars::default());
        // SAFETY: init is NSObject's designated initialiser.
        unsafe { msg_send![super(this), init] }
    }
}

/// The app. HIDE/main.m calls it, and it returns only when the app quits.
#[unsafe(no_mangle)]
pub extern "C" fn hide_main() -> i32 {
    let mtm = MainThreadMarker::new().expect("hide_main runs on the main thread");
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    let delegate = AppDelegate::new(mtm);
    app.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    app.run();
    0
}
