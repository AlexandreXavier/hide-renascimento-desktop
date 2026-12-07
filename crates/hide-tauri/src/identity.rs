//! The identity of this PC and this account, one for the whole app, kept in the system's vault
//! (ADR-0008), and «O meu código», which shows it.
//!
//! In a debug build, the UI tests give the app an item of their own, so they never create nor
//! remove the person's identity: `HIDE_UI_TEST_IDENTITY=ui-test-…` names the item, and with
//! `HIDE_UI_TEST_FORGET_IDENTITY=1` the app removes that item as it starts, as on the Mac. With
//! `HIDE_UI_TEST_IDENTITY_KEY=<hexadecimal>`, one of the HIDE web's test keys, that item is then
//! kept with that key, so the test reads a message addressed to it.

#[cfg(debug_assertions)]
use hide_core::IdentityStorage;
use hide_core::{HideError, Identity, qr_png};
use hide_pc::VaultIdentityStorage;
use serde::Serialize;
use tauri::State;
use tauri::ipc::Response;

/// Pixels per module of the QR of «O meu código», as on the Mac: sharp at half that on any screen.
const QR_SCALE: usize = 10;

/// The identity, and the vault it is kept in.
pub(crate) struct MyIdentity {
    vault: VaultIdentityStorage,
    identity: Identity,
}

impl MyIdentity {
    pub(crate) fn new() -> Self {
        let vault = storage();
        MyIdentity {
            identity: Identity::new(vault.clone()),
            vault,
        }
    }

    /// The identity, which the contacts share: their verification numbers are made with it.
    pub(crate) fn identity(&self) -> &Identity {
        &self.identity
    }

    /// The vault, which says whether the system has one.
    pub(crate) fn vault(&self) -> &VaultIdentityStorage {
        &self.vault
    }
}

/// The code of why an addressed message gave no result on this PC: on a Linux with no Secret
/// Service (`vault` false) there is no identity to keep nor to open it with, which «O meu código»
/// explains (`NO_SECRET_SERVICE`), rather than the engine's code, which would ask to unlock the
/// device or say that it is not for this person. Otherwise the engine's.
pub(crate) fn why(error: HideError, vault: bool) -> &'static str {
    match error {
        HideError::IdentityUnavailable | HideError::NotForYou if !vault => "NO_SECRET_SERVICE",
        _ => error.code(),
    }
}

/// [`why`], asking the vault only when it matters: D-Bus is asked off the interface's thread.
pub(crate) fn why_here(error: HideError, vault: &VaultIdentityStorage) -> &'static str {
    match error {
        HideError::IdentityUnavailable | HideError::NotForYou => why(error, vault.exists()),
        _ => error.code(),
    }
}

#[cfg(debug_assertions)]
fn storage() -> VaultIdentityStorage {
    let Ok(name) = std::env::var("HIDE_UI_TEST_IDENTITY") else {
        return VaultIdentityStorage::new();
    };
    // A UI test that named any other item would use the person's identity: it is not run.
    let storage = VaultIdentityStorage::for_ui_test(&name)
        .unwrap_or_else(|| panic!("HIDE_UI_TEST_IDENTITY must name a ui-test- item, not {name:?}"));
    if std::env::var_os("HIDE_UI_TEST_FORGET_IDENTITY").is_some_and(|v| v == "1")
        && let Err(error) = storage.forget_ui_test_item()
    {
        eprintln!("the UI test's identity was not removed: {error}");
    }
    if let Some(key) = std::env::var("HIDE_UI_TEST_IDENTITY_KEY")
        .ok()
        .and_then(|hex| key_bytes(&hex))
        && let Err(error) = storage.keep(&key)
    {
        eprintln!("the UI test's key was not kept: {error}");
    }
    storage
}

/// The bytes of a secret key written in hexadecimal, as the HIDE web's test identities are.
#[cfg(debug_assertions)]
fn key_bytes(hex: &str) -> Option<Vec<u8>> {
    if hex.len() != 64 {
        return None;
    }
    (0..hex.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(hex.get(at..at + 2)?, 16).ok())
        .collect()
}

#[cfg(not(debug_assertions))]
fn storage() -> VaultIdentityStorage {
    VaultIdentityStorage::new()
}

/// What «O meu código» shows.
#[derive(Serialize)]
pub(crate) struct MyCode {
    /// Whether the system has a vault: a Linux with no Secret Service has none, and no identity
    /// can be created there.
    vault: bool,
    /// The link of the code, `https://app.hideapp.uk/#contacto=<código>`, once there is an
    /// identity.
    link: Option<String>,
}

/// The code of this PC's identity, as its link; none before the identity is created. An error is
/// the engine's code, as when the vault cannot be read.
#[tauri::command]
pub(crate) async fn my_code(identity: State<'_, MyIdentity>) -> Result<MyCode, String> {
    let (vault, identity) = (identity.vault.clone(), identity.identity.clone());
    off_the_interface(move || {
        if !vault.exists() {
            return Ok(MyCode {
                vault: false,
                link: None,
            });
        }
        let code = identity.code().map_err(|error| error.code().to_string())?;
        Ok(MyCode {
            vault: true,
            link: code.as_deref().map(Identity::link),
        })
    })
    .await
}

/// Creates the identity, once: one that exists is kept as it is. Gives its link. On a Linux with no
/// Secret Service there is nowhere to keep one: `NO_SECRET_SERVICE`, not the engine's
/// `IDENTITY_UNAVAILABLE`, which would ask to unlock the device.
#[tauri::command]
pub(crate) async fn create_identity(identity: State<'_, MyIdentity>) -> Result<String, String> {
    let (vault, identity) = (identity.vault.clone(), identity.identity.clone());
    off_the_interface(move || {
        identity
            .create()
            .map(|code| Identity::link(&code))
            .map_err(|error| why_here(error, &vault).to_string())
    })
    .await
}

/// The QR of `text`, as a PNG: what «O meu código» shows of its link.
#[tauri::command]
pub(crate) fn qr(text: String) -> Result<Response, String> {
    qr_png(&text, QR_SCALE)
        .map(Response::new)
        .ok_or_else(|| "INVALID_CODE".to_string())
}

/// The vault is asked off the interface's thread: D-Bus may start the Secret Service, or it may
/// ask for the keyring's password.
async fn off_the_interface<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|_| "IDENTITY_UNAVAILABLE".to_string())?
}

#[cfg(test)]
mod tests {
    use super::why;
    use hide_core::HideError;

    #[test]
    fn an_addressed_message_on_a_pc_with_no_vault_says_there_is_none() {
        // Hidden: the identity cannot be kept. Extracted: there is none to open it with.
        assert_eq!(
            why(HideError::IdentityUnavailable, false),
            "NO_SECRET_SERVICE"
        );
        assert_eq!(why(HideError::NotForYou, false), "NO_SECRET_SERVICE");
    }

    #[test]
    fn with_a_vault_the_engine_says_why() {
        assert_eq!(
            why(HideError::IdentityUnavailable, true),
            "IDENTITY_UNAVAILABLE"
        );
        assert_eq!(why(HideError::NotForYou, true), "NOT_FOR_YOU");
    }

    #[test]
    fn anything_else_is_the_engines_code_with_or_without_a_vault() {
        for vault in [true, false] {
            assert_eq!(why(HideError::NoPayload, vault), "NO_PAYLOAD");
            assert_eq!(
                why(HideError::VerificationFailed, vault),
                "VERIFICATION_FAILED"
            );
        }
    }
}
