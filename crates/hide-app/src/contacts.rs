//! The contacts of this Mac, one list for the whole app: `contactos.json` in the app group's
//! container, or in the app's own when the group is not available (ADR-0002).
//!
//! In a Debug build, the UI tests give the app a file of their own beside it, so they never read,
//! change or remove the person's contacts: `HIDE_UI_TEST_CONTACTS=ui-test-…` names the file, and
//! with `HIDE_UI_TEST_FORGET_CONTACTS=1` the app removes that file as it starts.

use std::sync::OnceLock;

use hide_core::Contacts;
use hide_macos::FileContactsStorage;

use crate::identity::identity;

/// The contacts of this Mac, for its identity.
pub(crate) fn contacts() -> &'static Contacts {
    static CONTACTS: OnceLock<Contacts> = OnceLock::new();
    CONTACTS.get_or_init(|| Contacts::new(storage(), identity().clone()))
}

#[cfg(debug_assertions)]
fn storage() -> FileContactsStorage {
    let Some(name) = std::env::var("HIDE_UI_TEST_CONTACTS").ok() else {
        return FileContactsStorage::shared();
    };
    let Some(storage) = FileContactsStorage::for_ui_test(&name) else {
        // A test that names its file wrongly still never reaches the person's.
        eprintln!("{name:?} is not a UI test's contacts file: the contacts are kept nowhere");
        return FileContactsStorage::new(std::env::temp_dir().join("ui-test-invalido.json"));
    };
    if std::env::var_os("HIDE_UI_TEST_FORGET_CONTACTS").is_some_and(|v| v == "1")
        && let Err(error) = storage.forget_ui_test_file()
    {
        eprintln!("the UI test's contacts were not removed: {error}");
    }
    storage
}

#[cfg(not(debug_assertions))]
fn storage() -> FileContactsStorage {
    FileContactsStorage::shared()
}
