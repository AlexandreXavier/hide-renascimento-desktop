//! The texts of the window, from the string catalog compiled into the app bundle.

use objc2::rc::Retained;
use objc2_foundation::{NSBundle, NSString};

/// The text of `key` in the language of the app, like `NSLocalizedString(key, nil)`.
///
/// The keys are the Portuguese texts of HIDE/Localizable.xcstrings, the iPhone's catalog. Call it
/// with a literal, `tr("Ocultar")`: tests/catalog.rs finds each literal in the catalog.
pub(crate) fn tr(key: &str) -> Retained<NSString> {
    let key = NSString::from_str(key);
    NSBundle::mainBundle().localizedStringForKey_value_table(&key, None, None)
}
