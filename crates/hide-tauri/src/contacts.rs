//! The contacts of this PC and this account, one list for the whole app: `contactos.json` in the
//! account's data folder (ADR-0008), with the identity of [`crate::identity`] to refuse its own code
//! and to give each contact's verification number.
//!
//! The commands are thin: every rule (the code accepted, the name cleaned, the order of the list,
//! the verification number) is the engine's. A contact is named by its code. A refusal is the
//! engine's code, with the name a code is already saved under.
//!
//! In a debug build, the UI tests give the app a file of their own, so they never read, change or
//! remove the person's contacts: `HIDE_UI_TEST_CONTACTS=ui-test-…` names `ui-test-….json` in the
//! system's temporary folder (`hide-ui-tests`), and with `HIDE_UI_TEST_FORGET_CONTACTS=1` the app
//! removes that file as it starts, as on the Mac.

use hide_core::{Contact, Contacts, ContactsStorage, HideError, Identity, QrReader, StorageError};
use hide_pc::{FileContactsStorage, PcDecoder};
use serde::Serialize;
use tauri::State;
use tauri::ipc::Request;

/// The contacts, and the reader of the QR of a code.
pub(crate) struct MyContacts {
    contacts: Contacts,
    qr: QrReader,
}

impl MyContacts {
    pub(crate) fn new(identity: Identity) -> Self {
        let contacts = match storage() {
            Some(file) => Contacts::new(file, identity),
            None => Contacts::new(Nowhere, identity),
        };
        MyContacts {
            contacts,
            qr: QrReader::new(PcDecoder),
        }
    }

    /// The contacts, which «Para» and the sender of an addressed message are looked up in.
    pub(crate) fn contacts(&self) -> &Contacts {
        &self.contacts
    }
}

#[cfg(debug_assertions)]
fn storage() -> Option<FileContactsStorage> {
    let Ok(name) = std::env::var("HIDE_UI_TEST_CONTACTS") else {
        return FileContactsStorage::of_this_account();
    };
    // A UI test that named any other file would use the person's contacts: it is not run.
    let folder = std::env::temp_dir().join("hide-ui-tests");
    let storage = FileContactsStorage::for_ui_test(&name, &folder)
        .unwrap_or_else(|| panic!("HIDE_UI_TEST_CONTACTS must name a ui-test- file, not {name:?}"));
    if std::env::var_os("HIDE_UI_TEST_FORGET_CONTACTS").is_some_and(|v| v == "1")
        && let Err(error) = storage.forget_ui_test_file()
    {
        eprintln!("the UI test's contacts were not removed: {error}");
    }
    Some(storage)
}

#[cfg(not(debug_assertions))]
fn storage() -> Option<FileContactsStorage> {
    FileContactsStorage::of_this_account()
}

/// Where the contacts go when the system names no data folder for this account: nowhere, and the
/// list says that it cannot be read.
struct Nowhere;

impl ContactsStorage for Nowhere {
    fn load(&self) -> Result<Option<Vec<u8>>, StorageError> {
        Err("this account has no data folder".into())
    }

    fn save(&self, _contacts: &[u8]) -> Result<(), StorageError> {
        Err("this account has no data folder".into())
    }
}

/// A contact, as the list and the contact chosen show it.
#[derive(Serialize)]
pub(crate) struct Shown {
    code: String,
    name: String,
    verified: bool,
}

impl From<Contact> for Shown {
    fn from(contact: Contact) -> Self {
        Shown {
            code: contact.code().to_owned(),
            name: contact.name().to_owned(),
            verified: contact.is_verified(),
        }
    }
}

/// Why a change was refused: the engine's code and, for a code already saved, the name it is saved
/// under.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Refusal {
    code: &'static str,
    saved_as: Option<String>,
}

impl From<HideError> for Refusal {
    fn from(error: HideError) -> Self {
        Refusal {
            code: error.code(),
            saved_as: None,
        }
    }
}

/// The refusal of the code in `text`, with the name it is saved under when it is.
fn refusal(contacts: &Contacts, error: HideError, text: &str) -> Refusal {
    let saved_as = (error == HideError::DuplicateContact)
        .then(|| contacts.contact_with_code(text).ok().flatten())
        .flatten()
        .map(|contact| contact.name().to_owned());
    Refusal {
        code: error.code(),
        saved_as,
    }
}

/// The contact saved with `code`.
fn saved(contacts: &Contacts, code: &str) -> Result<Contact, Refusal> {
    contacts
        .contact_with_code(code)?
        .ok_or(HideError::UnknownContact.into())
}

/// Runs `work` on the contacts off the interface's thread: the file is read and written there, and
/// the vault asked, which D-Bus may have to start or which may ask for the keyring's password.
async fn off_the_interface<T: Send + 'static>(
    mine: State<'_, MyContacts>,
    work: impl FnOnce(&Contacts) -> Result<T, Refusal> + Send + 'static,
) -> Result<T, Refusal> {
    let contacts = mine.contacts.clone();
    tauri::async_runtime::spawn_blocking(move || work(&contacts))
        .await
        .map_err(|_| Refusal::from(HideError::StorageUnavailable))?
}

/// Every contact, by name, with accents and capitals not counting.
#[tauri::command]
pub(crate) async fn contacts(mine: State<'_, MyContacts>) -> Result<Vec<Shown>, Refusal> {
    off_the_interface(mine, |contacts| {
        Ok(contacts.all()?.into_iter().map(Shown::from).collect())
    })
    .await
}

/// The contact saved with `code`, if one is: who sent an addressed message, as Extrair names them.
#[tauri::command]
pub(crate) async fn contact_with_code(
    mine: State<'_, MyContacts>,
    code: String,
) -> Result<Option<Shown>, Refusal> {
    off_the_interface(mine, move |contacts| {
        Ok(contacts.contact_with_code(&code)?.map(Shown::from))
    })
    .await
}

/// Refuses the code in `text` as saving it would, before a name is asked for.
#[tauri::command]
pub(crate) async fn check_new_code(
    mine: State<'_, MyContacts>,
    text: String,
) -> Result<(), Refusal> {
    off_the_interface(mine, move |contacts| {
        contacts
            .check_new_code(&text)
            .map_err(|error| refusal(contacts, error, &text))
    })
    .await
}

/// Saves the code in `text` under `name`.
#[tauri::command]
pub(crate) async fn add_contact(
    mine: State<'_, MyContacts>,
    text: String,
    name: String,
) -> Result<Shown, Refusal> {
    off_the_interface(mine, move |contacts| {
        contacts
            .add(&text, &name)
            .map(Shown::from)
            .map_err(|error| refusal(contacts, error, &text))
    })
    .await
}

#[tauri::command]
pub(crate) async fn rename_contact(
    mine: State<'_, MyContacts>,
    code: String,
    name: String,
) -> Result<Shown, Refusal> {
    off_the_interface(mine, move |contacts| {
        let contact = saved(contacts, &code)?;
        Ok(contacts.rename(&contact, &name)?.into())
    })
    .await
}

/// The contact with `code` given the code in `text`: the same name, and not verified any more.
#[tauri::command]
pub(crate) async fn replace_code(
    mine: State<'_, MyContacts>,
    code: String,
    text: String,
) -> Result<Shown, Refusal> {
    off_the_interface(mine, move |contacts| {
        let contact = saved(contacts, &code)?;
        contacts
            .replace_code(&contact, &text)
            .map(Shown::from)
            .map_err(|error| refusal(contacts, error, &text))
    })
    .await
}

#[tauri::command]
pub(crate) async fn set_verified(
    mine: State<'_, MyContacts>,
    code: String,
    verified: bool,
) -> Result<Shown, Refusal> {
    off_the_interface(mine, move |contacts| {
        let contact = saved(contacts, &code)?;
        Ok(contacts.set_verified(&contact, verified)?.into())
    })
    .await
}

#[tauri::command]
pub(crate) async fn remove_contact(
    mine: State<'_, MyContacts>,
    code: String,
) -> Result<(), Refusal> {
    off_the_interface(mine, move |contacts| {
        let contact = saved(contacts, &code)?;
        Ok(contacts.remove(&contact)?)
    })
    .await
}

/// The 30 digits of the verification with the contact with `code`; none before this PC has an
/// identity.
#[tauri::command]
pub(crate) async fn verification_number(
    mine: State<'_, MyContacts>,
    code: String,
) -> Result<Option<String>, Refusal> {
    off_the_interface(mine, move |contacts| {
        let contact = saved(contacts, &code)?;
        Ok(contacts.verification_number(&contact)?)
    })
    .await
}

/// The text of the QR with a code in the image in the request's body, the file's own bytes, read
/// off the interface's thread.
#[tauri::command]
pub(crate) async fn read_qr(
    request: Request<'_>,
    mine: State<'_, MyContacts>,
) -> Result<String, Refusal> {
    let file = crate::bytes(request.body()).ok_or(HideError::InvalidImage)?;
    let reader = mine.qr.clone();
    tauri::async_runtime::spawn_blocking(move || reader.code_in(&file))
        .await
        .map_err(|_| Refusal::from(HideError::InvalidImage))?
        .map_err(Refusal::from)
}
