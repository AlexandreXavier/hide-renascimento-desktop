//! Contactos through the engine's public API, with the identity and the contacts in memory (issue
//! #1, seam A): ContactsTests.swift of the iPhone, case by case, with the HIDE web's test
//! identities and verification numbers (tests/fixtures/web/index.json).

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use hide_core::{Contacts, HideError, Identity, MemoryContactsStorage, MemoryIdentityStorage};
use hide_macos::FileContactsStorage;
use serde_json::Value;

/// A test identity the HIDE web generated.
struct WebIdentity {
    secret_key: Vec<u8>,
    code: String,
}

fn hex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
        .collect()
}

fn index() -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/web/index.json");
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

/// The web's test identities by label: remetente, destinatario and terceira.
fn web() -> BTreeMap<String, WebIdentity> {
    index()["testIdentities"]
        .as_object()
        .unwrap()
        .iter()
        .filter(|(_, value)| value.is_object())
        .map(|(label, value)| {
            let identity = WebIdentity {
                secret_key: hex(value["secretKey"].as_str().unwrap()),
                code: value["code"].as_str().unwrap().to_owned(),
            };
            (label.clone(), identity)
        })
        .collect()
}

fn code(label: &str) -> String {
    web()[label].code.clone()
}

/// The contacts of a Mac whose identity is the web's test identity `label`, or none.
fn contacts_of(label: Option<&str>) -> Contacts {
    contacts_with(label, MemoryContactsStorage::new())
}

fn contacts_with(
    label: Option<&str>,
    storage: impl hide_core::ContactsStorage + 'static,
) -> Contacts {
    let identity = match label {
        Some(label) => MemoryIdentityStorage::with_secret_key(&web()[label].secret_key),
        None => MemoryIdentityStorage::new(),
    };
    Contacts::new(storage, Identity::new(identity))
}

fn names(contacts: &Contacts) -> Vec<String> {
    contacts
        .all()
        .unwrap()
        .iter()
        .map(|c| c.name().to_owned())
        .collect()
}

#[test]
fn a_web_code_is_saved_from_the_whole_link_or_from_the_code_alone() {
    let mine = contacts_of(Some("remetente"));
    let from_link = mine
        .add(&Identity::link(&code("destinatario")), "Rui")
        .unwrap();
    let from_code = mine.add(&code("terceira"), "Eva").unwrap();
    assert_eq!(from_link.code(), code("destinatario"));
    assert_eq!(from_code.code(), code("terceira"));
    assert_eq!(names(&mine), ["Eva", "Rui"]);
    assert!(mine.all().unwrap().iter().all(|c| !c.is_verified()));
}

#[test]
fn an_invalid_code_one_already_saved_and_ones_own_are_refused_each_in_its_way() {
    let mine = contacts_of(Some("remetente"));
    mine.add(&code("destinatario"), "Rui").unwrap();
    assert_eq!(
        mine.add("npub1nada", "Ninguém"),
        Err(HideError::InvalidCode)
    );
    assert_eq!(
        mine.add(&code("destinatario").to_uppercase(), "Outro Rui"),
        Err(HideError::DuplicateContact)
    );
    assert_eq!(mine.add(&code("remetente"), "Eu"), Err(HideError::OwnCode));
    let saved = mine.contact_with_code(&code("destinatario")).unwrap();
    assert_eq!(saved.map(|c| c.name().to_owned()), Some("Rui".to_owned()));
    assert_eq!(mine.all().unwrap().len(), 1);
}

#[test]
fn a_new_code_is_checked_before_the_name_is_asked_for_with_the_same_refusals_as_saving() {
    let mine = contacts_of(Some("remetente"));
    mine.add(&code("destinatario"), "Rui").unwrap();
    assert_eq!(
        mine.check_new_code(&Identity::link(&code("terceira"))),
        Ok(())
    );
    assert_eq!(
        mine.check_new_code("https://app.hideapp.uk/#contacto=npub1nada"),
        Err(HideError::InvalidCode)
    );
    assert_eq!(
        mine.check_new_code(&code("destinatario")),
        Err(HideError::DuplicateContact)
    );
    assert_eq!(
        mine.check_new_code(&code("remetente")),
        Err(HideError::OwnCode)
    );
    assert_eq!(mine.all().unwrap().len(), 1, "checking saves nothing");
}

#[test]
fn what_a_qr_code_carries_counts_as_a_code_when_it_has_one() {
    let code = code("terceira");
    assert!(Contacts::contains_code(&Identity::link(&code)));
    assert!(Contacts::contains_code(&format!(
        "https://hide-renascimento-web.vercel.app/#contacto={code}"
    )));
    assert!(Contacts::contains_code(&code));
    assert!(Contacts::contains_code(&format!(
        "O meu código na HIDE: {code}. Até já!"
    )));
    assert!(!Contacts::contains_code("https://www.hideapp.uk"));
    assert!(!Contacts::contains_code(&format!(
        "https://app.hideapp.uk/#contacto={}",
        &code[..code.len() - 1]
    )));
}

#[test]
fn the_name_is_required_loses_its_extra_spaces_and_has_60_characters_at_most() {
    let mine = contacts_of(None);
    assert_eq!(
        mine.add(&code("remetente"), "  \n "),
        Err(HideError::NameRequired)
    );
    let ana = mine
        .add(&code("remetente"), "  Ana   Maria \n Silva ")
        .unwrap();
    assert_eq!(ana.name(), "Ana Maria Silva");
    let long = mine.add(&code("terceira"), &"ç".repeat(80)).unwrap();
    assert_eq!(long.name(), "ç".repeat(60));
    // Cut where a space falls, it does not end in one.
    let cut = mine
        .add(&code("destinatario"), &format!("{} b", "a".repeat(59)))
        .unwrap();
    assert_eq!(cut.name(), "a".repeat(59));
}

#[test]
fn the_list_is_ordered_with_accents_and_capitals_not_counting() {
    let mine = contacts_of(None);
    mine.add(&code("remetente"), "zé").unwrap();
    mine.add(&code("destinatario"), "Ângela").unwrap();
    mine.add(&code("terceira"), "bruno").unwrap();
    assert_eq!(names(&mine), ["Ângela", "bruno", "zé"]);

    // The same with the accent written apart from its letter, and with Spanish names.
    let mine = contacts_of(None);
    mine.add(&code("remetente"), "Ñuño").unwrap();
    mine.add(&code("destinatario"), "A\u{301}lvaro").unwrap();
    mine.add(&code("terceira"), "nadia").unwrap();
    assert_eq!(names(&mine), ["A\u{301}lvaro", "nadia", "Ñuño"]);
}

#[test]
fn changing_the_name_and_marking_as_verified_are_kept() {
    let mine = contacts_of(Some("remetente"));
    let rui = mine.add(&code("destinatario"), "Rui").unwrap();
    let rui = mine.set_verified(&rui, true).unwrap();
    let rui = mine.rename(&rui, "Rui Costa").unwrap();
    assert_eq!(mine.all().unwrap(), std::slice::from_ref(&rui));
    assert_eq!(rui.name(), "Rui Costa");
    assert!(rui.is_verified());
    assert_eq!(mine.rename(&rui, " "), Err(HideError::NameRequired));
}

#[test]
fn replacing_the_code_keeps_the_name_and_takes_away_the_verified_mark() {
    let mine = contacts_of(Some("remetente"));
    let rui = mine.add(&code("destinatario"), "Rui").unwrap();
    let rui = mine.set_verified(&rui, true).unwrap();
    assert_eq!(
        mine.replace_code(&rui, &code("destinatario")),
        Err(HideError::SameCode)
    );
    assert_eq!(
        mine.replace_code(&rui, &code("remetente")),
        Err(HideError::OwnCode)
    );
    assert_eq!(mine.replace_code(&rui, "nada"), Err(HideError::InvalidCode));

    let replaced = mine.replace_code(&rui, &code("terceira")).unwrap();
    assert_eq!(replaced.name(), "Rui");
    assert_eq!(replaced.code(), code("terceira"));
    assert!(!replaced.is_verified());
    assert_eq!(mine.all().unwrap(), [replaced]);
}

#[test]
fn a_code_saved_under_another_name_does_not_replace_a_code() {
    let mine = contacts_of(Some("remetente"));
    let rui = mine.add(&code("destinatario"), "Rui").unwrap();
    mine.add(&code("terceira"), "Eva").unwrap();
    assert_eq!(
        mine.replace_code(&rui, &code("terceira")),
        Err(HideError::DuplicateContact)
    );
}

#[test]
fn a_removed_contact_no_longer_exists() {
    let mine = contacts_of(None);
    let rui = mine.add(&code("destinatario"), "Rui").unwrap();
    mine.remove(&rui).unwrap();
    assert_eq!(mine.all(), Ok(vec![]));
    assert_eq!(mine.remove(&rui), Err(HideError::UnknownContact));
    assert_eq!(mine.rename(&rui, "Rui"), Err(HideError::UnknownContact));
}

#[test]
fn the_verification_number_is_the_one_the_web_shows_the_same_pair_seen_from_either_side() {
    let index = index();
    let pairs = index["verifications"].as_array().unwrap();
    assert_eq!(pairs.len(), 3);
    for pair in pairs {
        let between: Vec<&str> = pair["between"]
            .as_array()
            .unwrap()
            .iter()
            .map(|label| label.as_str().unwrap())
            .collect();
        let number = pair["number"].as_str().unwrap();
        for (own, other) in [(between[0], between[1]), (between[1], between[0])] {
            let mine = contacts_of(Some(own));
            let contact = mine.add(&code(other), other).unwrap();
            assert_eq!(
                mine.verification_number(&contact),
                Ok(Some(number.to_owned())),
                "{own} → {other}"
            );
        }
    }
}

#[test]
fn without_an_identity_on_this_device_there_is_no_verification_number() {
    let mine = contacts_of(None);
    let contact = mine.add(&code("destinatario"), "Rui").unwrap();
    assert_eq!(mine.verification_number(&contact), Ok(None));
}

/// A folder of the test's own in the temporary folder, removed when the test ends.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let name = format!(
            "hide-contacts-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        );
        let path = std::env::temp_dir().join(name.replace(['(', ')'], ""));
        let _ = fs::remove_dir_all(&path);
        Folder(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn the_contacts_are_kept_in_a_file_between_two_openings_of_the_app() {
    let folder = Folder::new();
    let file = folder.0.join("contactos.json");
    let rui = contacts_with(None, FileContactsStorage::new(file.clone()))
        .add(&code("destinatario"), "Rui")
        .unwrap();
    let reopened = contacts_with(None, FileContactsStorage::new(file.clone()));
    assert_eq!(reopened.all(), Ok(vec![rui]));
    // Written whole in place of the file: nothing else is left in the folder.
    let left: Vec<_> = fs::read_dir(&folder.0)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(left, ["contactos.json"]);
}

#[test]
fn when_the_group_cannot_be_written_the_contacts_stay_in_the_apps_own_container() {
    use std::os::unix::fs::PermissionsExt;

    let folder = Folder::new();
    let locked = folder.0.join("group");
    let own = folder.0.join("own/Application Support");
    fs::create_dir_all(&locked).unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o555)).unwrap();
    let missing_in_locked = locked.join("missing");

    let storage = FileContactsStorage::in_first_writable(
        &[missing_in_locked, locked.clone(), own.clone()],
        "contactos.json",
    )
    .expect("the app's own container can be written");
    assert_eq!(storage.file(), own.join("contactos.json"));
    let rui = contacts_with(None, storage.clone())
        .add(&code("destinatario"), "Rui")
        .unwrap();
    assert_eq!(contacts_with(None, storage).all(), Ok(vec![rui]));
    assert_eq!(
        fs::read_dir(&locked).unwrap().count(),
        0,
        "nothing in the group"
    );

    // Where the group can be written, it is the group's.
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
    let storage =
        FileContactsStorage::in_first_writable(&[locked.clone(), own], "contactos.json").unwrap();
    assert_eq!(storage.file(), locked.join("contactos.json"));
}

#[test]
fn a_file_that_cannot_be_read_or_written_is_said_so() {
    let folder = Folder::new();
    fs::create_dir_all(folder.0.join("contactos.json")).unwrap();
    let mine = contacts_with(
        None,
        FileContactsStorage::new(folder.0.join("contactos.json")),
    );
    assert_eq!(mine.all(), Err(HideError::StorageUnavailable));
    assert_eq!(
        mine.add(&code("destinatario"), "Rui"),
        Err(HideError::StorageUnavailable)
    );
}

#[test]
fn only_a_ui_tests_file_is_ever_forgotten() {
    assert!(FileContactsStorage::for_ui_test("contactos").is_none());
    assert!(FileContactsStorage::for_ui_test("ui-test-").is_none());
    assert!(FileContactsStorage::for_ui_test("ui-test-../contactos").is_none());

    let folder = Folder::new();
    let file = folder.0.join("contactos.json");
    contacts_with(None, FileContactsStorage::new(file.clone()))
        .add(&code("destinatario"), "Rui")
        .unwrap();
    assert!(
        FileContactsStorage::new(file.clone())
            .forget_ui_test_file()
            .is_err()
    );
    assert!(file.exists(), "the person's contacts are never removed");

    let test_file = folder.0.join("ui-test-1.json");
    fs::copy(&file, &test_file).unwrap();
    FileContactsStorage::new(test_file.clone())
        .forget_ui_test_file()
        .unwrap();
    assert!(!test_file.exists());
}
