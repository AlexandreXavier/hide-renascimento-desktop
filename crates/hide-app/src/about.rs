//! «Acerca da HIDE»: the panel of the system, which shows the version and the copyright of the
//! app's Info.plist, and below them the notices of the third-party code in the app.
//!
//! scripts/notices.sh writes the notices (notices.txt) from the dependencies the app ships.

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{AnyThread, MainThreadMarker};
use objc2_app_kit::{
    NSAboutPanelOptionCredits, NSApplication, NSColor, NSFont, NSFontAttributeName,
    NSForegroundColorAttributeName,
};
use objc2_foundation::{NSAttributedString, NSDictionary, NSString};

use crate::text::tr;

const NOTICES: &str = include_str!("../notices.txt");

pub(crate) fn show(mtm: MainThreadMarker) {
    let heading = tr("Esta app inclui código de terceiros, com estas licenças:");
    let credits = credits(&NSString::from_str(&format!("{heading}\n\n{NOTICES}")));
    // SAFETY: a constant of AppKit.
    let key = unsafe { NSAboutPanelOptionCredits };
    let options = NSDictionary::<NSString, AnyObject>::from_slices(&[key], &[&**credits]);
    // SAFETY: the value of the credits is an attributed string.
    unsafe {
        NSApplication::sharedApplication(mtm).orderFrontStandardAboutPanelWithOptions(&options)
    };
}

/// `text` in the small text of the system, in the colour of text, light or dark.
fn credits(text: &NSString) -> Retained<NSAttributedString> {
    let font = NSFont::systemFontOfSize(NSFont::smallSystemFontSize());
    let colour = NSColor::textColor();
    // SAFETY: constants of AppKit.
    let keys = unsafe { [NSFontAttributeName, NSForegroundColorAttributeName] };
    let values: [&AnyObject; 2] = [&font, &colour];
    let attributes = NSDictionary::from_slices(&keys, &values);
    // SAFETY: the font is an NSFont and the colour an NSColor.
    unsafe {
        NSAttributedString::initWithString_attributes(
            NSAttributedString::alloc(),
            text,
            Some(&attributes),
        )
    }
}
