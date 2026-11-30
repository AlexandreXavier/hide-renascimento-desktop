//! Partilhar: the result of Ocultar goes to a sharing service as its PNG file and nothing else,
//! and it has left the app only when a service says it shared it.
//!
//! A real delivery needs a person at AirDrop, Mensagens or Mail, so these tests send the picker's
//! and the service's messages to `Sharing` themselves, as AppKit does. They run on the main
//! thread (harness = false), where AppKit calls them.

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

use hide_app::Sharing;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{AllocAnyThread, MainThreadMarker, msg_send};
use objc2_app_kit::{NSSharingService, NSSharingServiceNameSendViaAirDrop, NSSharingServicePicker};
use objc2_foundation::{NSError, NSString, NSURL};

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n the image with the message";

/// A `Sharing` of [`PNG`], and how many times it said the image left the app.
fn sharing(mtm: MainThreadMarker) -> (Retained<Sharing>, Rc<Cell<u32>>) {
    let shared = Rc::new(Cell::new(0));
    let counted = Rc::clone(&shared);
    let sharing = Sharing::new(PNG, move || counted.set(counted.get() + 1), mtm)
        .expect("the file to share is written");
    (sharing, shared)
}

fn picker(sharing: &Sharing) -> Retained<NSSharingServicePicker> {
    // SAFETY: the items are what the picker shares.
    unsafe {
        NSSharingServicePicker::initWithItems(NSSharingServicePicker::alloc(), &sharing.items())
    }
}

fn airdrop() -> Retained<NSSharingService> {
    // SAFETY: a constant of AppKit.
    NSSharingService::sharingServiceNamed(unsafe { NSSharingServiceNameSendViaAirDrop })
        .expect("AirDrop is a service of the system")
}

/// What the picker does once a service is chosen: it says so, then asks for the delegate that
/// hears what the service did.
fn choose(sharing: &Sharing, service: &NSSharingService) -> Retained<AnyObject> {
    let picker = picker(sharing);
    // SAFETY: the picker delegate's methods, with the arguments AppKit gives.
    unsafe {
        let () =
            msg_send![sharing, sharingServicePicker: &*picker, didChooseSharingService: service];
        let delegate: Option<Retained<AnyObject>> =
            msg_send![sharing, sharingServicePicker: &*picker, delegateForSharingService: service];
        delegate.expect("the service tells the sharing what happened")
    }
}

fn only_the_png_file_is_shared(mtm: MainThreadMarker) {
    let (sharing, _) = sharing(mtm);
    let items = sharing.items();
    assert_eq!(items.count(), 1, "the file and nothing else");
    let url = items
        .objectAtIndex(0)
        .downcast::<NSURL>()
        .expect("the item is the file's URL");
    let path = PathBuf::from(url.path().unwrap().to_string());
    assert_eq!(path, sharing.file());
    assert_eq!(path.file_name().unwrap(), "imagem.png");
    assert_eq!(std::fs::read(&path).unwrap(), PNG, "the PNG exactly");
}

fn dismissing_the_picker_does_not_count(mtm: MainThreadMarker) {
    let (sharing, shared) = sharing(mtm);
    let picker = picker(&sharing);
    let none: Option<&NSSharingService> = None;
    // SAFETY: what the picker sends when it is dismissed: a nil service.
    let () = unsafe {
        msg_send![&*sharing, sharingServicePicker: &*picker, didChooseSharingService: none]
    };
    assert_eq!(shared.get(), 0);
}

fn choosing_a_service_does_not_count_until_it_shared(mtm: MainThreadMarker) {
    let (sharing, shared) = sharing(mtm);
    let service = airdrop();
    let delegate = choose(&sharing, &service);
    assert_eq!(shared.get(), 0, "chosen, not yet received");

    // SAFETY: the service delegate's method, with the items shared.
    let () = unsafe {
        msg_send![&*delegate, sharingService: &*service, didShareItems: &*sharing.items()]
    };
    assert_eq!(shared.get(), 1, "a destination received it");
}

fn a_service_that_failed_does_not_count(mtm: MainThreadMarker) {
    let (sharing, shared) = sharing(mtm);
    let service = airdrop();
    let delegate = choose(&sharing, &service);
    // SAFETY: no user info.
    let error =
        unsafe { NSError::errorWithDomain_code_userInfo(&NSString::from_str("test"), 1, None) };
    // SAFETY: the service delegate's method, with the items and the error.
    let () = unsafe {
        msg_send![&*delegate, sharingService: &*service, didFailToShareItems: &*sharing.items(), error: &*error]
    };
    assert_eq!(shared.get(), 0);
}

fn discarding_leaves_no_copy_on_disk(mtm: MainThreadMarker) {
    let (sharing, _) = sharing(mtm);
    let file = sharing.file();
    let folder = file.parent().unwrap().to_path_buf();
    assert!(file.exists());
    sharing.discard();
    assert!(!file.exists(), "the copy shared is gone");
    assert!(!folder.exists(), "and its folder");
}

fn letting_go_leaves_no_copy_on_disk(mtm: MainThreadMarker) {
    let (sharing, _) = sharing(mtm);
    let folder = sharing.file().parent().unwrap().to_path_buf();
    drop(sharing);
    assert!(!folder.exists());
}

fn each_sharing_has_a_file_of_its_own(mtm: MainThreadMarker) {
    let (first, _) = sharing(mtm);
    let (second, _) = sharing(mtm);
    assert_ne!(first.file(), second.file());
    first.discard();
    assert!(second.file().exists(), "discarding one keeps the other");
}

type Test = (&'static str, fn(MainThreadMarker));

fn main() {
    let mtm = MainThreadMarker::new().expect("a test without harness runs on the main thread");
    let tests: [Test; 7] = [
        ("only_the_png_file_is_shared", only_the_png_file_is_shared),
        (
            "dismissing_the_picker_does_not_count",
            dismissing_the_picker_does_not_count,
        ),
        (
            "choosing_a_service_does_not_count_until_it_shared",
            choosing_a_service_does_not_count_until_it_shared,
        ),
        (
            "a_service_that_failed_does_not_count",
            a_service_that_failed_does_not_count,
        ),
        (
            "discarding_leaves_no_copy_on_disk",
            discarding_leaves_no_copy_on_disk,
        ),
        (
            "letting_go_leaves_no_copy_on_disk",
            letting_go_leaves_no_copy_on_disk,
        ),
        (
            "each_sharing_has_a_file_of_its_own",
            each_sharing_has_a_file_of_its_own,
        ),
    ];
    for (name, test) in tests {
        test(mtm);
        println!("test {name} ... ok");
    }
    println!("test result: ok. {} passed; 0 failed", tests.len());
}
