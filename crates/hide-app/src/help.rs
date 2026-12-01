//! Ajuda: HIDE para Mac's support page, which the system opens in the person's browser. The app
//! itself uses no network (ADR-0005).
//!
//! In a Debug build, a UI test never opens that browser: with `HIDE_UI_TEST_IDENTITY` set, as every
//! UI test launches the app, the page is not opened. With a UI test's identity (`ui-test-…`), its
//! address is the object of the distributed notification `uk.hideapp.hide.opened-link.<identity>`.

use objc2_app_kit::NSWorkspace;
use objc2_foundation::{NSString, NSURL};

const SUPPORT_PAGE: &str = "https://www.hideapp.uk/support/mac";

pub(crate) fn open_support_page() {
    if let Some(page) = NSURL::URLWithString(&NSString::from_str(SUPPORT_PAGE)) {
        open(&page);
    }
}

fn open(page: &NSURL) {
    #[cfg(debug_assertions)]
    if ui_test::keeps_from_the_browser(page) {
        return;
    }
    NSWorkspace::sharedWorkspace().openURL(page);
}

#[cfg(debug_assertions)]
mod ui_test {
    use objc2_foundation::{NSDistributedNotificationCenter, NSString, NSURL};

    /// Whether this is a UI test's app, whose pages are announced to the test instead of opened.
    pub(super) fn keeps_from_the_browser(page: &NSURL) -> bool {
        let Some(identity) = std::env::var_os("HIDE_UI_TEST_IDENTITY") else {
            return false;
        };
        let test = identity.to_str().filter(|it| it.starts_with("ui-test-"));
        if let (Some(identity), Some(address)) = (test, page.absoluteString()) {
            let name = NSString::from_str(&format!("uk.hideapp.hide.opened-link.{identity}"));
            // SAFETY: the object is a string, and there is no user info.
            unsafe {
                NSDistributedNotificationCenter::defaultCenter()
                    .postNotificationName_object_userInfo_deliverImmediately(
                        &name,
                        Some(&address),
                        None,
                        true,
                    );
            }
        }
        true
    }
}
