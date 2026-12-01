//! The texts of the window, from the string catalog compiled into the app bundle.

use objc2::rc::Retained;
use objc2_foundation::{
    NSBundle, NSLocale, NSNumber, NSNumberFormatter, NSNumberFormatterStyle, NSString,
};

/// The text of `key` in the language of the app, like `NSLocalizedString(key, nil)`.
///
/// The keys are the Portuguese texts of HIDE/Localizable.xcstrings, the iPhone's catalog. Call it
/// with a literal, `tr("Ocultar")`: tests/catalog.rs finds each literal in the catalog.
pub(crate) fn tr(key: &str) -> Retained<NSString> {
    let key = NSString::from_str(key);
    NSBundle::mainBundle().localizedStringForKey_value_table(&key, None, None)
}

/// `template`, a text from [`tr`], with its `%@` (in order) or `%1$@`, `%2$@`… (by position)
/// replaced by `values`, as `String(format:)` does with the catalog's texts.
pub(crate) fn format(template: &NSString, values: &[Retained<NSString>]) -> Retained<NSString> {
    let template = template.to_string();
    let mut out = String::new();
    let mut rest = template.as_str();
    let mut next = 0;
    while let Some(at) = rest.find('%') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let digits = after.chars().take_while(char::is_ascii_digit).count();
        let (value, after) = if let Some(after) = after.strip_prefix('@') {
            next += 1;
            (values.get(next - 1), after)
        } else if let Some(tail) = after[digits..].strip_prefix("$@")
            && digits > 0
        {
            let position: usize = after[..digits].parse().unwrap_or(0);
            (position.checked_sub(1).and_then(|i| values.get(i)), tail)
        } else if let Some(after) = after.strip_prefix('%') {
            out.push('%');
            rest = after;
            continue;
        } else {
            (None, after)
        };
        match value {
            Some(value) => out.push_str(&value.to_string()),
            None => out.push('%'),
        }
        rest = after;
    }
    out.push_str(rest);
    NSString::from_str(&out)
}

/// `number` written as the language of the app writes numbers, with its grouping.
pub(crate) fn number(number: usize) -> Retained<NSString> {
    let formatter = NSNumberFormatter::new();
    formatter.setNumberStyle(NSNumberFormatterStyle::DecimalStyle);
    formatter.setLocale(Some(&number_locale()));
    formatter
        .stringFromNumber(&NSNumber::new_usize(number))
        .unwrap_or_else(|| NSString::from_str(&number.to_string()))
}

/// The locale numbers are written in. On a Mac that speaks the language of the app it is the
/// Mac's own, with the person's region and settings: Mexico's Spanish groups four digits, Spain's
/// does not. On a Mac in another language, where the app is in English or in a language further
/// down the person's list, it is that of the app's language: the current locale keeps the Mac's
/// region, and would write English with French grouping.
fn number_locale() -> Retained<NSLocale> {
    let app = NSBundle::mainBundle()
        .preferredLocalizations()
        .firstObject();
    let mac = NSLocale::preferredLanguages().firstObject();
    match (app, mac) {
        (Some(app), Some(mac)) if language(&app) != language(&mac) => {
            NSLocale::localeWithLocaleIdentifier(&app)
        }
        _ => NSLocale::currentLocale(),
    }
}

/// The language of an identifier such as «pt-PT» or «es-419», without its region.
fn language(identifier: &NSString) -> String {
    let identifier = identifier.to_string();
    let language = identifier.split(['-', '_']).next();
    language.unwrap_or_default().to_owned()
}
