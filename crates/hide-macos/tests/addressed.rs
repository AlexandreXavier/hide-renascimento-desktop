//! Addressed messages through the engine's public API, with the ImageIO decoder and the identities
//! and contacts kept in memory (issue #1, seam A): DestinedTests.swift of HIDE para iPhone e iPad.

mod support;

use std::fs;
use std::path::PathBuf;

use hide_core::{
    Contact, Contacts, CoverImage, HiddenImage, Hide, HideError, Identity, Kind,
    MemoryContactsStorage, MemoryIdentityStorage, Size,
};
use hide_macos::ImageIODecoder;
use serde_json::Value;
use support::{Format, photo, read_png, through_jpeg};

const MESSAGE: &str = "Só para ti — ação, coração 🌿\nsegunda linha";

fn hide() -> Hide {
    Hide::new(ImageIODecoder)
}

fn fixture(name: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/web")
        .join(name);
    fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn index() -> Value {
    serde_json::from_slice(&fixture("index.json")).expect("index.json is JSON")
}

fn cover(width: usize, height: usize) -> CoverImage {
    hide()
        .cover(&photo(width, height, Format::Png).unwrap())
        .unwrap()
}

/// A person on their own Mac: an identity (a new one, or none yet) and their contacts.
struct Person {
    identity: Identity,
    contacts: Contacts,
}

impl Person {
    fn new() -> Self {
        let person = Self::without_identity();
        person.identity.create().unwrap();
        person
    }

    fn without_identity() -> Self {
        Self::with(MemoryIdentityStorage::new())
    }

    fn with(storage: MemoryIdentityStorage) -> Self {
        let identity = Identity::new(storage);
        let contacts = Contacts::new(MemoryContactsStorage::new(), identity.clone());
        Person { identity, contacts }
    }

    fn code(&self) -> String {
        self.identity.code().unwrap().unwrap()
    }

    fn saves(&self, other: &Person) -> Contact {
        match self.contacts.contact_with_code(&other.code()).unwrap() {
            Some(contact) => contact,
            None => self.contacts.add(&other.code(), "Contacto").unwrap(),
        }
    }

    fn hides_in(&self, text: &str, recipient: &Person, cover: &CoverImage) -> HiddenImage {
        hide()
            .hide_for(text, cover, &self.saves(recipient), &self.identity)
            .unwrap()
    }

    fn hides_for(&self, recipient: &Person) -> HiddenImage {
        self.hides_in(MESSAGE, recipient, &cover(640, 480))
    }

    fn extracts(&self, file: &[u8]) -> Result<(String, Kind, Option<String>), HideError> {
        hide()
            .extract_as(file, &self.identity)
            .map(|m| (m.text, m.kind, m.sender_code))
    }
}

#[test]
fn the_recipient_extracts_exactly_what_the_sender_hid_and_sees_who_sent_it() {
    let (ana, rui) = (Person::new(), Person::new());
    let hidden = ana.hides_for(&rui);
    assert_eq!(
        rui.extracts(&hidden.png),
        Ok((MESSAGE.into(), Kind::Addressed, Some(ana.code())))
    );
    assert_eq!(hidden.text_bytes, MESSAGE.len());
    assert_eq!(
        hidden.size,
        Size {
            width: 640,
            height: 480
        }
    );
}

#[test]
fn anyone_else_reads_that_the_message_is_not_for_them_with_no_content() {
    let (ana, rui, eva) = (Person::new(), Person::new(), Person::new());
    let stranger = Person::without_identity();
    let hidden = ana.hides_for(&rui);
    assert_eq!(eva.extracts(&hidden.png), Err(HideError::NotForYou));
    assert_eq!(stranger.extracts(&hidden.png), Err(HideError::NotForYou));
    assert_eq!(hide().extract(&hidden.png), Err(HideError::NotForYou));
    // Not even the sender reads it back.
    assert_eq!(ana.extracts(&hidden.png), Err(HideError::NotForYou));
    assert_eq!(HideError::NotForYou.code(), "NOT_FOR_YOU");
}

#[test]
fn a_person_can_address_a_message_to_themselves() {
    let ana = Person::new();
    // Her own code cannot be saved as a contact, so the contact comes from another Mac's list.
    let herself = Person::new().saves(&ana);
    let hidden = hide()
        .hide_for(MESSAGE, &cover(640, 480), &herself, &ana.identity)
        .unwrap();
    assert_eq!(
        ana.extracts(&hidden.png),
        Ok((MESSAGE.into(), Kind::Addressed, Some(ana.code())))
    );
}

#[test]
fn the_first_addressed_message_creates_the_senders_identity_and_an_open_one_does_not() {
    let (ana, rui) = (Person::without_identity(), Person::new());
    hide().hide(MESSAGE, &cover(640, 480)).unwrap();
    assert_eq!(ana.identity.code(), Ok(None));
    let contact = ana.contacts.add(&rui.code(), "Rui").unwrap();
    let hidden = hide()
        .hide_for(MESSAGE, &cover(640, 480), &contact, &ana.identity)
        .unwrap();
    let created = ana.identity.code().unwrap();
    assert!(created.is_some());
    assert_eq!(rui.extracts(&hidden.png).unwrap().2, created);
}

/// The index of the HIDE web's images gives the space of a cover of each one's size.
#[test]
fn the_space_of_an_addressed_message_is_what_the_web_counts_for_the_same_size() {
    let index = index();
    let images = index["images"].as_object().unwrap();
    assert_eq!(images.len(), 11);
    for (name, expected) in images {
        let width = expected["width"].as_u64().unwrap() as usize;
        let height = expected["height"].as_u64().unwrap() as usize;
        let cover = cover(width, height);
        assert_eq!(
            cover.open_capacity() as u64,
            expected["openCapacity"].as_u64().unwrap(),
            "{name}"
        );
        assert_eq!(
            cover.addressed_capacity() as u64,
            expected["destinedCapacity"].as_u64().unwrap(),
            "{name}"
        );
    }
}

#[test]
fn the_space_shown_is_exactly_what_fits() {
    let (ana, rui) = (Person::new(), Person::new());
    let cover = cover(640, 480);
    assert_eq!(cover.addressed_capacity(), 320);
    let fits = "a".repeat(cover.addressed_capacity());
    let hidden = ana.hides_in(&fits, &rui, &cover);
    assert_eq!(rui.extracts(&hidden.png).unwrap().0, fits);
    let contact = ana.saves(&rui);
    let over = format!("{fits}a");
    assert_eq!(
        hide().hide_for(&over, &cover, &contact, &ana.identity),
        Err(HideError::CapacityExceeded)
    );
    assert_eq!(
        hide().hide_for("", &cover, &contact, &ana.identity),
        Err(HideError::EmptyMessage)
    );
}

#[test]
fn a_cover_too_small_for_an_addressed_message_has_no_space_for_one() {
    let (ana, rui) = (Person::new(), Person::new());
    let small = cover(320, 240);
    assert_eq!(small.open_capacity(), 128);
    assert_eq!(small.addressed_capacity(), 0);
    assert_eq!(
        hide().hide_for("a", &small, &ana.saves(&rui), &ana.identity),
        Err(HideError::CapacityExceeded)
    );
}

#[test]
fn hiding_the_same_message_twice_for_the_same_person_gives_different_files() {
    let (ana, rui) = (Person::new(), Person::new());
    let cover = cover(640, 480);
    assert_ne!(
        ana.hides_in(MESSAGE, &rui, &cover).png,
        ana.hides_in(MESSAGE, &rui, &cover).png
    );
}

#[test]
fn an_altered_image_gives_an_integrity_error_never_text() {
    let (ana, rui) = (Person::new(), Person::new());
    let hidden = ana.hides_for(&rui);
    let mut image = read_png(&hidden.png);
    // A band that carries message bits, past the header blocks, is repainted.
    for y in 16..40 {
        for x in 0..image.width {
            let at = (y * image.width + x) * 4;
            let value = ((x * 37 + y * 91) % 256) as u8;
            image.rgba[at..at + 3].fill(value);
        }
    }
    let altered = support::png(image.width, image.height, &image.rgba);
    assert_eq!(rui.extracts(&altered), Err(HideError::CorruptPayload));
}

#[test]
fn an_addressed_message_survives_jpeg_and_a_reduced_cover() {
    let (ana, rui) = (Person::new(), Person::new());
    let hidden = ana.hides_in(MESSAGE, &rui, &cover(2000, 1500));
    assert_eq!(
        hidden.size,
        Size {
            width: 1280,
            height: 960
        }
    );
    for quality in [0.5, 0.75, 0.9] {
        let jpeg = through_jpeg(&hidden.png, quality, 1.0);
        assert_eq!(
            rui.extracts(&jpeg).map(|m| m.0),
            Ok(MESSAGE.into()),
            "quality {quality}"
        );
    }
}

/// The text of the addressed message HIDE para Mac wrote in tests/fixtures/mac/destinada.png.
const MESSAGE_FROM_THE_MAC: &str = "Escrita pela HIDE para Mac — ação, coração 🌿\nsegunda linha";

/// The secret key of one of the HIDE web's test identities.
fn web_secret_key(label: &str) -> Vec<u8> {
    let hex = index()["testIdentities"][label]["secretKey"]
        .as_str()
        .unwrap()
        .to_owned();
    (0..hex.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&hex[at..at + 2], 16).unwrap())
        .collect()
}

/// An addressed message written by HIDE para Mac, kept in tests/fixtures/mac so that HIDE para
/// Windows and HIDE para Linux prove that they extract it (#32): from the web's test sender to its
/// test recipient, in the web's image with no message, opened by ImageIO. Written once, on a Mac,
/// and kept: the envelope is sealed with a new nonce each time.
///
/// ```sh
/// cargo test -p hide-macos --test addressed -- --ignored write_the_addressed_image_of_the_mac
/// ```
#[test]
#[ignore]
fn write_the_addressed_image_of_the_mac() {
    let sender = Person::with(MemoryIdentityStorage::with_secret_key(&web_secret_key(
        "remetente",
    )));
    let recipient = index()["testIdentities"]["destinatario"]["code"]
        .as_str()
        .unwrap()
        .to_owned();
    let contact = sender
        .contacts
        .add(&recipient, "Destinatário de ensaio")
        .unwrap();
    let cover = hide().cover(&fixture("sem-mensagem.png")).unwrap();
    let hidden = hide()
        .hide_for(MESSAGE_FROM_THE_MAC, &cover, &contact, &sender.identity)
        .unwrap();
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/mac");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("destinada.png"), &hidden.png).unwrap();
}

/// What was kept is still what the recipient extracts on a Mac.
#[test]
fn the_addressed_image_of_the_mac_is_extracted_by_its_recipient_only() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/mac/destinada.png");
    let file = fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let reader = |label: &str| {
        Person::with(MemoryIdentityStorage::with_secret_key(&web_secret_key(
            label,
        )))
    };
    let sender = index()["testIdentities"]["remetente"]["code"]
        .as_str()
        .map(str::to_owned);
    assert_eq!(
        reader("destinatario").extracts(&file),
        Ok((MESSAGE_FROM_THE_MAC.into(), Kind::Addressed, sender))
    );
    assert_eq!(
        reader("terceira").extracts(&file),
        Err(HideError::NotForYou)
    );
}
