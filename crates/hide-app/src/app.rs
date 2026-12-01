//! The application: its delegate and the entry point the Xcode wrapper calls.

use std::cell::OnceCell;
use std::ptr::NonNull;

use block2::DynBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, available, define_class, msg_send};
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate};
use objc2_foundation::{
    NSArray, NSNotification, NSObject, NSObjectProtocol, NSURL, NSUserActivity,
};

use crate::window::MainWindowController;
use crate::{ContactLink, Dropped, ReceivedImage, Sharing};
use crate::{about, help, menu};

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

    /// The actions of the menu bar that belong to no window, which end the responder chain here.
    impl AppDelegate {
        /// HIDE → Acerca da HIDE.
        #[unsafe(method(showAbout:))]
        fn show_about(&self, _sender: Option<&AnyObject>) {
            about::show(self.mtm());
        }

        /// Ajuda → Ajuda da HIDE.
        #[unsafe(method(openSupportPage:))]
        fn open_support_page(&self, _sender: Option<&AnyObject>) {
            help::open_support_page();
        }
    }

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
            #[cfg(debug_assertions)]
            ui_test::take_universal_links();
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
        /// a viewer of PNG and JPEG (Config/Info.plist). The first image goes to Extrair. A
        /// contact link opened with the app by name goes to Contactos instead.
        #[unsafe(method(application:openURLs:))]
        fn open_urls(&self, _app: &NSApplication, urls: &NSArray<NSURL>) {
            let Some(window) = self.ivars().window.get() else {
                return;
            };
            if let Some(link) = ContactLink::in_urls(urls) {
                window.open_link(&link);
            } else if let Some(image) = urls
                .to_vec()
                .iter()
                .find_map(|url| ReceivedImage::from_url(url))
            {
                window.receive(image);
            }
        }

        /// A contact link clicked in Safari, Mail or WhatsApp (a universal link, ADR-0002), or
        /// handed off from another device: to Contactos. A link the app is closed for arrives
        /// after the window is made, as the images do.
        #[unsafe(method(application:continueUserActivity:restorationHandler:))]
        fn continue_activity(
            &self,
            _app: &NSApplication,
            activity: &NSUserActivity,
            _restoration: &DynBlock<dyn Fn(NonNull<NSArray>)>,
        ) -> bool {
            match (
                ContactLink::in_activity(activity),
                self.ivars().window.get(),
            ) {
                (Some(link), Some(window)) => {
                    window.open_link(&link);
                    true
                }
                _ => false,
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

/// A UI test cannot have the system send a universal link to the app: its runner is sandboxed,
/// and the system opens no https link with an app for it.
#[cfg(debug_assertions)]
mod ui_test {
    use std::ptr::NonNull;

    use block2::RcBlock;
    use objc2::{AnyThread, MainThreadMarker, msg_send};
    use objc2_app_kit::NSApplication;
    use objc2_foundation::{
        NSArray, NSDistributedNotificationCenter, NSNotification, NSOperationQueue, NSString,
        NSURL, NSUserActivity, NSUserActivityTypeBrowsingWeb,
    };

    /// With `HIDE_UI_TEST_UNIVERSAL_LINKS=1` and a UI test's identity
    /// (`HIDE_UI_TEST_IDENTITY=ui-test-…`), the app takes the object of the distributed
    /// notification `uk.hideapp.hide.universal-link.<identity>` as a link, and gives it to its
    /// delegate as a universal link arrives: a browsing activity, to
    /// `application:continueUserActivity:restorationHandler:`.
    pub(super) fn take_universal_links() {
        if std::env::var_os("HIDE_UI_TEST_UNIVERSAL_LINKS").is_none_or(|v| v != "1") {
            return;
        }
        let Ok(identity) = std::env::var("HIDE_UI_TEST_IDENTITY") else {
            return;
        };
        if !identity.starts_with("ui-test-") {
            return;
        }
        let name = NSString::from_str(&format!("uk.hideapp.hide.universal-link.{identity}"));
        let arrived = RcBlock::new(|notification: NonNull<NSNotification>| {
            // SAFETY: the centre gives the notification posted.
            let notification = unsafe { notification.as_ref() };
            let link = notification
                .object()
                .and_then(|object| object.downcast::<NSString>().ok());
            if let Some(url) = link.and_then(|link| NSURL::URLWithString(&link)) {
                continue_browsing(&url);
            }
        });
        // SAFETY: the block runs on the main queue, and takes the notification.
        let observer = unsafe {
            NSDistributedNotificationCenter::defaultCenter()
                .addObserverForName_object_queue_usingBlock(
                    Some(&name),
                    None,
                    Some(&NSOperationQueue::mainQueue()),
                    &arrived,
                )
        };
        // Observed for as long as the app runs.
        std::mem::forget(observer);
    }

    fn continue_browsing(url: &NSURL) {
        let mtm = MainThreadMarker::new().expect("the main queue runs on the main thread");
        let app = NSApplication::sharedApplication(mtm);
        let Some(delegate) = app.delegate() else {
            return;
        };
        // SAFETY: a constant of Foundation.
        let browsing = unsafe { NSUserActivityTypeBrowsingWeb };
        let activity = NSUserActivity::initWithActivityType(NSUserActivity::alloc(), browsing);
        activity.setWebpageURL(Some(url));
        let restoration = RcBlock::new(|_: NonNull<NSArray>| {});
        // SAFETY: the delegate is the AppDelegate, which answers this with a BOOL.
        let _: bool = unsafe {
            msg_send![
                &*delegate,
                application: &*app,
                continueUserActivity: &*activity,
                restorationHandler: &*restoration,
            ]
        };
    }
}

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
