//! A contact link as it reaches the app from outside: as the browsing activity a universal link
//! (or Handoff) arrives as, or as a URL the app is asked to open. Only a contact link counts; every
//! other address is the browser's.

use hide_app::ContactLink;
use objc2::AnyThread;
use objc2::rc::Retained;
use objc2_foundation::{NSArray, NSString, NSURL, NSUserActivity, NSUserActivityTypeBrowsingWeb};

/// The link of a code (NIP-19's example).
const LINK: &str = "https://app.hideapp.uk/#contacto=npub10elfcs4fr0l0r8af98jlmgdh9c8tcxjvz9qkw038js35mp4dma8qzvjptg";

fn url(address: &str) -> Retained<NSURL> {
    NSURL::URLWithString(&NSString::from_str(address)).unwrap()
}

/// An activity of `kind` browsing `address`.
fn activity(kind: &NSString, address: &str) -> Retained<NSUserActivity> {
    let activity = NSUserActivity::initWithActivityType(NSUserActivity::alloc(), kind);
    activity.setWebpageURL(Some(&url(address)));
    activity
}

fn browsing(address: &str) -> Retained<NSUserActivity> {
    // SAFETY: a constant of Foundation.
    activity(unsafe { NSUserActivityTypeBrowsingWeb }, address)
}

#[test]
fn a_universal_link_to_a_code_is_a_contact_link() {
    let link = ContactLink::in_activity(&browsing(LINK));

    assert_eq!(link.as_ref().map(ContactLink::text), Some(LINK));
}

#[test]
fn a_link_with_a_broken_code_is_still_a_contact_link() {
    let broken = "https://app.hideapp.uk/#contacto=npub1nada";

    let link = ContactLink::in_activity(&browsing(broken));

    assert_eq!(link.as_ref().map(ContactLink::text), Some(broken));
}

#[test]
fn other_addresses_and_other_activities_are_not_contact_links() {
    for address in [
        "https://app.hideapp.uk/",
        "https://app.hideapp.uk/#sobre",
        "https://www.hideapp.uk/#contacto=npub1nada",
        "https://app.hideapp.uk.example.com/#contacto=npub1nada",
        "http://app.hideapp.uk/#contacto=npub1nada",
    ] {
        assert_eq!(
            ContactLink::in_activity(&browsing(address)),
            None,
            "{address}"
        );
    }
    let other = NSString::from_str("uk.hideapp.hide.ensaio");
    assert_eq!(ContactLink::in_activity(&activity(&other, LINK)), None);
}

/// The URLs of «open these with the app», which a link opened with HIDE by name comes as.
fn urls(addresses: &[&str]) -> Retained<NSArray<NSURL>> {
    NSArray::from_retained_slice(&addresses.iter().map(|a| url(a)).collect::<Vec<_>>())
}

#[test]
fn a_link_the_app_is_asked_to_open_is_a_contact_link() {
    let link = ContactLink::in_urls(&urls(&[LINK]));

    assert_eq!(link.as_ref().map(ContactLink::text), Some(LINK));
}

#[test]
fn of_two_links_opened_at_once_the_second_replaces_the_first() {
    let second = "https://app.hideapp.uk/#contacto=npub1nada";

    let link = ContactLink::in_urls(&urls(&[LINK, second]));

    assert_eq!(link.as_ref().map(ContactLink::text), Some(second));
}

#[test]
fn files_and_other_addresses_the_app_is_asked_to_open_are_not_contact_links() {
    let opened = urls(&[
        "file:///tmp/imagem.png",
        "https://app.hideapp.uk/",
        "https://example.com/#contacto=npub1nada",
    ]);

    assert_eq!(ContactLink::in_urls(&opened), None);
}
