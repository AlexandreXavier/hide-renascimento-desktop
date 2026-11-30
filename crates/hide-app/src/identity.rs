//! The identity of this Mac, one for the whole app: kept in the Keychain under the iPhone's names
//! (ADR-0002), and only here (ADR-0004).
//!
//! In a Debug build, the UI tests give the app a Keychain item of their own, so they never create
//! or remove the person's identity: `HIDE_UI_TEST_IDENTITY=ui-test-…` names the item, and with
//! `HIDE_UI_TEST_FORGET_IDENTITY=1` the app removes that item as it starts. With
//! `HIDE_UI_TEST_IDENTITY_KEY=<hexadecimal>`, one of the HIDE web's test keys, that item is then
//! kept with that key, so the test reads a message addressed to it.

use std::sync::OnceLock;

use hide_core::Identity;
#[cfg(debug_assertions)]
use hide_core::IdentityStorage;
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
    if let Some(key) = std::env::var("HIDE_UI_TEST_IDENTITY_KEY")
        .ok()
        .and_then(|hex| bytes(&hex))
        && let Err(error) = storage.keep(&key)
    {
        eprintln!("the UI test's key was not kept: {error}");
    }
    storage
}

#[cfg(not(debug_assertions))]
fn storage() -> KeychainIdentityStorage {
    KeychainIdentityStorage::new()
}

/// The bytes of a key written in hexadecimal.
#[cfg(debug_assertions)]
fn bytes(hex: &str) -> Option<Vec<u8>> {
    if hex.len() != 64 {
        return None;
    }
    (0..hex.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(hex.get(at..at + 2)?, 16).ok())
        .collect()
}
