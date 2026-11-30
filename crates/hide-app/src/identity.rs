//! The identity of this Mac, one for the whole app: kept in the Keychain under the iPhone's names
//! (ADR-0002), and only here (ADR-0004).
//!
//! In a Debug build, the UI tests give the app a Keychain item of their own, so they never create
//! or remove the person's identity: `HIDE_UI_TEST_IDENTITY=ui-test-…` names the item, and with
//! `HIDE_UI_TEST_FORGET_IDENTITY=1` the app removes that item as it starts.

use std::sync::OnceLock;

use hide_core::Identity;
use hide_macos::KeychainIdentityStorage;

/// The identity of this Mac.
pub(crate) fn identity() -> &'static Identity {
    static IDENTITY: OnceLock<Identity> = OnceLock::new();
    IDENTITY.get_or_init(|| Identity::new(storage()))
}

#[cfg(debug_assertions)]
fn storage() -> KeychainIdentityStorage {
    let Some(storage) = std::env::var("HIDE_UI_TEST_IDENTITY")
        .ok()
        .and_then(|account| KeychainIdentityStorage::for_ui_test(&account))
    else {
        return KeychainIdentityStorage::new();
    };
    if std::env::var_os("HIDE_UI_TEST_FORGET_IDENTITY").is_some_and(|v| v == "1")
        && let Err(error) = storage.forget_ui_test_item()
    {
        eprintln!("the UI test's identity was not removed: {error}");
    }
    storage
}

#[cfg(not(debug_assertions))]
fn storage() -> KeychainIdentityStorage {
    KeychainIdentityStorage::new()
}
