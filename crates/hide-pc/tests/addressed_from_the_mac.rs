//! An addressed message written by HIDE para Mac, from the HIDE web's test sender to its test
//! recipient (hide-macos's tests/addressed.rs keeps it in tests/fixtures/mac), extracted with the
//! decoder of HIDE para Windows and HIDE para Linux (#32): the recipient reads it and sees who sent
//! it, as received and recompressed by a messaging app; anyone else reads that it is not for them.
//! The HIDE web's own addressed image is one of the cases of web_index.rs.

mod support;

use hide_core::{HideError, Identity, Kind, MemoryIdentityStorage};
use support::{fixture, hide, through_jpeg, web_index};

const MESSAGE: &str = "Escrita pela HIDE para Mac — ação, coração 🌿\nsegunda linha";

/// One of the HIDE web's test identities: remetente, destinatario or terceira.
fn web_identity(label: &str) -> Identity {
    let hex = web_index()["testIdentities"][label]["secretKey"]
        .as_str()
        .unwrap()
        .to_owned();
    let key: Vec<u8> = (0..hex.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&hex[at..at + 2], 16).unwrap())
        .collect();
    Identity::new(MemoryIdentityStorage::with_secret_key(&key))
}

#[test]
fn the_recipient_extracts_what_the_mac_addressed_and_sees_who_sent_it() {
    let file = fixture("mac/destinada.png");
    let message = hide()
        .extract_as(&file, &web_identity("destinatario"))
        .unwrap();
    assert_eq!(message.text, MESSAGE);
    assert_eq!(message.kind, Kind::Addressed);
    assert_eq!(
        message.sender_code,
        web_identity("remetente").code().unwrap()
    );
}

#[test]
fn what_the_mac_addressed_survives_being_recompressed_as_jpeg() {
    let jpeg = through_jpeg(&fixture("mac/destinada.png"), 75, 1.0);
    let message = hide()
        .extract_as(&jpeg, &web_identity("destinatario"))
        .unwrap();
    assert_eq!(message.text, MESSAGE);
}

#[test]
fn anyone_else_reads_that_what_the_mac_addressed_is_not_for_them() {
    let file = fixture("mac/destinada.png");
    assert_eq!(
        hide().extract_as(&file, &web_identity("terceira")),
        Err(HideError::NotForYou)
    );
    assert_eq!(hide().extract(&file), Err(HideError::NotForYou));
    assert_eq!(
        hide().extract_as(&file, &web_identity("remetente")),
        Err(HideError::NotForYou),
        "not even the sender"
    );
}
