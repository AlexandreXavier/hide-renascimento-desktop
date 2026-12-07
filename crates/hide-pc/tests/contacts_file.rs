//! The contacts in `contactos.json` (ADR-0008), through the engine's `Contacts`, as the app keeps
//! them: in the person's data folder, written whole each time, in the format of the other HIDE.
//!
//! These tests keep their contacts in a folder of their own in the temporary folder, removed when
//! they end, under `ui-test-…` names or `contactos.json` there. They never read, write or remove
//! the person's `contactos.json` (`%APPDATA%\HIDE\` or `$XDG_DATA_HOME/hide/`): the folder of this
//! account is only named, never opened.
mod support;

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use hide_core::{Contacts, HideError, Identity, MemoryIdentityStorage};
use hide_pc::{FileContactsStorage, data_folder_in};
use serde_json::{Value, json};

/// A folder of the test's own in the temporary folder, removed when the test ends.
struct Folder(PathBuf);

impl Folder {
    fn new(test: &str) -> Self {
        let path = std::env::temp_dir().join(format!("hide-pc-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        Folder(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn web_identity(label: &str) -> Value {
    support::web_index()["testIdentities"][label].clone()
}

fn code(label: &str) -> String {
    web_identity(label)["code"].as_str().unwrap().to_owned()
}

/// The contacts kept in `file`, on a PC with no identity yet.
fn contacts_in(file: &Path) -> Contacts {
    Contacts::new(
        FileContactsStorage::new(file.to_path_buf()),
        Identity::new(MemoryIdentityStorage::new()),
    )
}

fn names_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn the_contacts_are_kept_between_two_openings_of_the_app_in_the_format_of_the_other_hide() {
    let folder = Folder::new("kept");
    // The folder is made when the first contact is saved.
    let file = folder.0.join("hide").join("contactos.json");
    let rui = contacts_in(&file)
        .add(&code("destinatario"), "Rui \"o\" Ângelo")
        .unwrap();
    let rui = contacts_in(&file).set_verified(&rui, true).unwrap();

    assert_eq!(contacts_in(&file).all(), Ok(vec![rui]));
    let written: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    assert_eq!(
        written,
        json!([{
            "publicKey": web_identity("destinatario")["publicKey"],
            "name": "Rui \"o\" Ângelo",
            "verified": true,
        }])
    );
    // Written whole in place of the file: nothing else is left in the folder.
    assert_eq!(names_in(&folder.0.join("hide")), ["contactos.json"]);
}

/// An environment with only `variables`.
fn environment(variables: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> + use<> {
    let variables: Vec<(String, OsString)> = variables
        .iter()
        .map(|(name, value)| (name.to_string(), OsString::from(value)))
        .collect();
    move |name| {
        variables
            .iter()
            .find(|(each, _)| each == name)
            .map(|(_, value)| value.clone())
    }
}

#[cfg(windows)]
#[test]
fn on_windows_the_contacts_are_in_the_roaming_app_data_folder() {
    let folder = data_folder_in(environment(&[
        ("APPDATA", r"C:\Users\ana\AppData\Roaming"),
        ("XDG_DATA_HOME", r"C:\xdg"),
    ]));
    assert_eq!(
        folder,
        Some(PathBuf::from(r"C:\Users\ana\AppData\Roaming\HIDE"))
    );
    assert_eq!(data_folder_in(environment(&[])), None);
}

#[cfg(not(windows))]
#[test]
fn on_linux_the_contacts_are_in_the_xdg_data_folder_by_default_in_local_share() {
    let xdg = environment(&[("XDG_DATA_HOME", "/dados/ana"), ("HOME", "/home/ana")]);
    assert_eq!(data_folder_in(xdg), Some(PathBuf::from("/dados/ana/hide")));
    let home = environment(&[("HOME", "/home/ana")]);
    assert_eq!(
        data_folder_in(home),
        Some(PathBuf::from("/home/ana/.local/share/hide"))
    );
    // A relative or empty XDG_DATA_HOME is not one, as the XDG specification says.
    for xdg in ["dados", ""] {
        let relative = environment(&[("XDG_DATA_HOME", xdg), ("HOME", "/home/ana")]);
        assert_eq!(
            data_folder_in(relative),
            Some(PathBuf::from("/home/ana/.local/share/hide"))
        );
    }
    assert_eq!(data_folder_in(environment(&[])), None);
}

#[test]
fn the_contacts_of_this_account_are_contactos_json_in_its_data_folder() {
    let variable = |name| std::env::var_os(name).map(PathBuf::from);
    let folder = if cfg!(windows) {
        variable("APPDATA").unwrap().join("HIDE")
    } else {
        match variable("XDG_DATA_HOME").filter(|folder| folder.is_absolute()) {
            Some(data) => data.join("hide"),
            None => variable("HOME").unwrap().join(".local/share/hide"),
        }
    };
    // Only named: the person's file is neither read nor written here.
    let storage = FileContactsStorage::of_this_account().expect("this account has a data folder");
    assert_eq!(storage.file(), folder.join("contactos.json"));
}

#[test]
fn a_ui_test_keeps_its_contacts_in_a_file_of_its_own_and_only_that_file_is_ever_forgotten() {
    let folder = Folder::new("ui-test");
    for name in [
        "contactos",
        "ui-test-",
        "ui-test-../contactos",
        r"ui-test-a\b",
        "ui-test-a:b",
        ".ui-test-a",
    ] {
        assert!(
            FileContactsStorage::for_ui_test(name, &folder.0).is_none(),
            "{name:?} is not a UI test's file"
        );
    }
    let storage = FileContactsStorage::for_ui_test("ui-test-contactos", &folder.0).unwrap();
    assert_eq!(storage.file(), folder.0.join("ui-test-contactos.json"));

    let person = folder.0.join("contactos.json");
    contacts_in(&person)
        .add(&code("destinatario"), "Rui")
        .unwrap();
    assert!(
        FileContactsStorage::new(person.clone())
            .forget_ui_test_file()
            .is_err()
    );
    assert!(person.exists(), "the person's contacts are never removed");

    fs::copy(&person, storage.file()).unwrap();
    assert_eq!(contacts_in(storage.file()).all().unwrap().len(), 1);
    storage.forget_ui_test_file().unwrap();
    assert!(!storage.file().exists());
    // A file already gone is no failure: the test starts with no contacts either way.
    storage.forget_ui_test_file().unwrap();
}

/// The identity of a PC whose key is the web's test identity `label`.
fn web_key(label: &str) -> Identity {
    let hex = web_identity(label)["secretKey"]
        .as_str()
        .unwrap()
        .to_owned();
    let key: Vec<u8> = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect();
    Identity::new(MemoryIdentityStorage::with_secret_key(&key))
}

#[test]
fn the_verification_number_is_the_one_the_other_hide_show_the_same_pair_from_either_side() {
    let folder = Folder::new("verification");
    let index = support::web_index();
    let pairs = index["verifications"].as_array().unwrap();
    assert_eq!(pairs.len(), 3);
    for (at, pair) in pairs.iter().enumerate() {
        let between: Vec<&str> = pair["between"]
            .as_array()
            .unwrap()
            .iter()
            .map(|label| label.as_str().unwrap())
            .collect();
        let number = pair["number"].as_str().unwrap();
        for (own, other) in [(between[0], between[1]), (between[1], between[0])] {
            let file = folder.0.join(format!("ui-test-{at}-{own}.json"));
            let mine = Contacts::new(FileContactsStorage::new(file.clone()), web_key(own));
            let contact = mine.add(&code(other), other).unwrap();
            // As the app reads it again after it was closed.
            let reopened = Contacts::new(FileContactsStorage::new(file), web_key(own));
            assert_eq!(
                reopened.verification_number(&contact),
                Ok(Some(number.to_owned())),
                "{own} → {other}"
            );
        }
    }
    // Without an identity on this PC there is no number: the app offers to create one.
    let mine = contacts_in(&folder.0.join("ui-test-sem-identidade.json"));
    let rui = mine.add(&code("destinatario"), "Rui").unwrap();
    assert_eq!(mine.verification_number(&rui), Ok(None));
}

#[test]
fn a_file_that_cannot_be_read_or_written_is_said_so() {
    let folder = Folder::new("unreadable");
    let file = folder.0.join("contactos.json");
    fs::create_dir_all(&file).unwrap();
    let mine = contacts_in(&file);
    assert_eq!(mine.all(), Err(HideError::StorageUnavailable));
    assert_eq!(
        mine.add(&code("destinatario"), "Rui"),
        Err(HideError::StorageUnavailable)
    );
    assert_eq!(
        names_in(&folder.0),
        ["contactos.json"],
        "no file left half written"
    );
}
