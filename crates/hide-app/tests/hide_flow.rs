//! Ocultar's steps: the cover, the message being written, the hide running on its thread, and the
//! result until it leaves the app. The section shows what the flow says; the threads' answers come
//! back with the ticket they were given, and only the newest counts.

use hide_app::{Blocker, CoverState, HideFlow, HideStage};
use hide_core::{CoverImage, HiddenImage, Hide, HideError};
use hide_macos::ImageIODecoder;

const MESSAGE: &str = "Olá do Mac";

fn hide() -> Hide {
    Hide::new(ImageIODecoder)
}

/// A cover written by the HIDE web, 640 × 480 px: any image the system opens is a cover.
fn cover() -> CoverImage {
    let file = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../hide-macos/tests/fixtures/web/sem-mensagem.png"),
    )
    .unwrap();
    hide().cover(&file).unwrap()
}

fn hidden(cover: &CoverImage) -> HiddenImage {
    hide().hide(MESSAGE, cover).unwrap()
}

/// A flow with its cover open and the message written.
fn ready() -> HideFlow {
    let mut flow = HideFlow::default();
    let ticket = flow.open_cover().expect("a cover can be chosen");
    assert!(flow.cover_opened(ticket, Ok(cover())));
    flow
}

/// A flow showing the result of hiding [`MESSAGE`].
fn showing_a_result() -> HideFlow {
    let mut flow = ready();
    let (ticket, cover) = flow.start_hiding(MESSAGE.len()).unwrap();
    assert!(flow.hidden(ticket, Ok(hidden(&cover))));
    flow
}

#[test]
fn ocultar_starts_with_no_cover_and_the_message_to_write() {
    let flow = HideFlow::default();
    assert!(matches!(flow.cover(), CoverState::None));
    assert!(matches!(flow.stage(), HideStage::Editing));
    assert!(flow.message_is_editable());
    assert_eq!(flow.blocker(5), Some(Blocker::NoCover));
}

#[test]
fn the_message_is_read_only_while_it_is_hidden() {
    let mut flow = ready();
    assert!(flow.can_hide(MESSAGE.len()));
    flow.start_hiding(MESSAGE.len()).unwrap();

    assert!(matches!(flow.stage(), HideStage::Hiding));
    assert!(
        !flow.message_is_editable(),
        "the result would carry other words"
    );
    assert!(!flow.can_hide(MESSAGE.len()), "one hide at a time");
    assert!(flow.start_hiding(MESSAGE.len()).is_none());
}

#[test]
fn a_new_cover_during_a_hide_cancels_it() {
    let mut flow = ready();
    let (hiding, cover) = flow.start_hiding(MESSAGE.len()).unwrap();

    let opening = flow
        .open_cover()
        .expect("a new cover is taken while hiding");
    assert!(
        matches!(flow.stage(), HideStage::Editing),
        "the hide stopped"
    );
    assert!(matches!(flow.cover(), CoverState::Opening));
    assert!(flow.message_is_editable());

    // The hide's answer, from the old cover, arrives after.
    assert!(!flow.hidden(hiding, Ok(hidden(&cover))));
    assert!(flow.result().is_none(), "no result from the cover replaced");
    assert!(matches!(flow.stage(), HideStage::Editing));

    assert!(flow.cover_opened(opening, Ok(self::cover())));
    assert!(
        flow.can_hide(MESSAGE.len()),
        "Ocultar mensagem is there again"
    );
}

#[test]
fn a_newer_cover_replaces_one_still_opening() {
    let mut flow = HideFlow::default();
    let first = flow.open_cover().unwrap();
    let second = flow.open_cover().unwrap();

    assert!(!flow.cover_opened(first, Err(HideError::InvalidImage)));
    assert!(matches!(flow.cover(), CoverState::Opening));
    assert!(flow.cover_opened(second, Ok(cover())));
    assert!(matches!(flow.cover(), CoverState::Ready(_)));
}

#[test]
fn a_hide_that_failed_says_why_and_the_message_can_be_changed() {
    let mut flow = ready();
    let (ticket, _) = flow.start_hiding(MESSAGE.len()).unwrap();
    assert!(flow.hidden(ticket, Err(HideError::VerificationFailed)));

    assert!(matches!(
        flow.stage(),
        HideStage::Failed(HideError::VerificationFailed)
    ));
    assert!(flow.message_is_editable());
    assert!(flow.can_hide(MESSAGE.len()), "it can be tried again");
}

#[test]
fn the_result_takes_no_cover_and_closing_it_before_it_left_keeps_the_message() {
    let mut flow = showing_a_result();
    assert!(flow.result().is_some());
    assert!(!flow.takes_a_cover());
    assert!(flow.open_cover().is_none());

    assert!(!flow.close_result(), "the message is kept");
    assert!(matches!(flow.stage(), HideStage::Editing));
    assert!(matches!(flow.cover(), CoverState::Ready(_)));
}

#[test]
fn once_the_result_left_closing_it_starts_over() {
    let mut flow = showing_a_result();
    flow.delivered();
    assert!(matches!(
        flow.stage(),
        HideStage::Result {
            delivered: true,
            ..
        }
    ));

    assert!(flow.close_result(), "Ocultar starts again from nothing");
    assert!(matches!(flow.cover(), CoverState::None));
    assert!(matches!(flow.stage(), HideStage::Editing));
}

/// Partilhar answers late: a service that shares an earlier result does not count for this one.
#[test]
fn a_late_answer_for_an_earlier_result_does_not_count() {
    let mut flow = showing_a_result();
    let shared = flow.ticket();
    assert!(!flow.close_result());
    let (ticket, cover) = flow.start_hiding(MESSAGE.len()).unwrap();
    assert!(flow.hidden(ticket, Ok(hidden(&cover))));

    flow.delivered_for(shared);
    assert!(matches!(
        flow.stage(),
        HideStage::Result {
            delivered: false,
            ..
        }
    ));
    flow.delivered_for(flow.ticket());
    assert!(matches!(
        flow.stage(),
        HideStage::Result {
            delivered: true,
            ..
        }
    ));
}

#[test]
fn delivering_without_a_result_does_nothing() {
    let mut flow = ready();
    flow.delivered();
    assert!(matches!(flow.stage(), HideStage::Editing));
}

/// A contact saved from one of the HIDE web's test codes (`destinatario` in the fixtures' index).
fn contact() -> hide_core::Contact {
    let identity = hide_core::Identity::new(hide_core::MemoryIdentityStorage::new());
    let contacts = hide_core::Contacts::new(hide_core::MemoryContactsStorage::new(), identity);
    contacts
        .add(
            "npub1vqxnuq0z9yuhwuua75qdfrn8p9j8vcqx2eq0xa9zmlettlj0vkks7vvhym",
            "Destinatário",
        )
        .unwrap()
}

#[test]
fn a_message_for_a_contact_has_the_space_of_an_addressed_message() {
    let mut flow = ready();
    assert_eq!(flow.recipient(), None, "anyone, as Ocultar opens");
    assert_eq!(flow.capacity(), Some(578));
    flow.set_recipient(Some(contact()));
    assert_eq!(flow.recipient(), Some(&contact()));
    // The web counts 320 bytes for an addressed message in 640 × 480 px.
    assert_eq!(flow.capacity(), Some(320));
    assert_eq!(flow.blocker(320), None);
    assert_eq!(flow.blocker(400), Some(Blocker::TooLong { by: 80 }));
    flow.set_recipient(None);
    assert_eq!(flow.blocker(400), None);
}

#[test]
fn starting_over_makes_the_message_for_anyone_again() {
    let mut flow = ready();
    flow.set_recipient(Some(contact()));
    flow.start_over();
    assert_eq!(flow.recipient(), None);
}

#[test]
fn the_recipient_stays_while_the_result_is_closed_before_it_left() {
    let mut flow = ready();
    flow.set_recipient(Some(contact()));
    let (ticket, cover) = flow.start_hiding(MESSAGE.len()).unwrap();
    assert!(flow.hidden(ticket, Ok(hidden(&cover))));
    assert!(!flow.close_result());
    assert_eq!(flow.recipient(), Some(&contact()));
}
