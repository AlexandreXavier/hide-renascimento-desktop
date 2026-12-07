//! The identity in the system's vault, never in a file (ADR-0008): the Credential Manager on
//! Windows, which protects it with the account's DPAPI, and the Secret Service on Linux (GNOME
//! Keyring, KWallet). Each account of the PC has its own.
//!
//! The item has the names the Mac's Keychain item has: on Windows the generic credential
//! `uk.hideapp.hide.identidade/v1`; on Linux the item whose attributes are
//! `service=uk.hideapp.hide.identidade` and `account=v1`. It holds the 32 bytes of the secret key.
//!
//! On a Linux with no Secret Service, the storage says that it does not exist
//! ([`VaultIdentityStorage::exists`]): it has no identity and keeps none, and the app goes on with
//! open messages. Elsewhere, as on the Mac where HIDE para Mac keeps its own, there is no vault.

use std::sync::{Mutex, PoisonError};

use hide_core::{IdentityStorage, StorageError};

#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod system;
#[cfg(windows)]
#[path = "windows.rs"]
#[allow(unsafe_code)]
mod system;
#[cfg(not(any(windows, target_os = "linux")))]
#[path = "none.rs"]
mod system;

/// The service of the identity's item, as on the Mac and the iPhone.
#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
const SERVICE: &str = "uk.hideapp.hide.identidade";
/// The name of the identity's item in that service.
const ACCOUNT: &str = "v1";
/// The UI tests' items begin so, and only they can be removed.
#[cfg(debug_assertions)]
const TEST_PREFIX: &str = "ui-test-";

/// What the system answers when it has no vault: the identity can be neither read nor kept.
#[derive(Debug)]
pub struct NoVault;

impl std::fmt::Display for NoVault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("this system has no vault to keep the identity in")
    }
}

impl std::error::Error for NoVault {}

/// The identity of this PC and this account, kept in the system's vault. The first key kept wins:
/// once there is one, it is the one read, and never replaced.
#[derive(Clone, Debug)]
pub struct VaultIdentityStorage {
    name: String,
}

impl Default for VaultIdentityStorage {
    fn default() -> Self {
        Self::new()
    }
}

impl VaultIdentityStorage {
    /// The identity's item, `v1`.
    pub fn new() -> Self {
        VaultIdentityStorage {
            name: ACCOUNT.to_owned(),
        }
    }

    /// An item of a UI test's own, beside the identity's, so that the tests never touch the
    /// person's identity. `None` unless `name` begins with `ui-test-`. Only in debug builds: a
    /// release has no UI tests.
    #[cfg(debug_assertions)]
    pub fn for_ui_test(name: &str) -> Option<Self> {
        (name.starts_with(TEST_PREFIX) && name.len() > TEST_PREFIX.len()).then(|| {
            VaultIdentityStorage {
                name: name.to_owned(),
            }
        })
    }

    /// The item's name: `v1`, or a UI test's.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Whether the system has a vault to keep the identity in. Only a Linux with no Secret Service
    /// has none, among the systems of HIDE para Windows and HIDE para Linux.
    pub fn exists(&self) -> bool {
        system::exists()
    }

    /// Removes a UI test's item, so that the test leaves nothing behind. The identity's own item is
    /// never removed: for it this asks nothing of the system, and says so. Only in debug builds.
    #[cfg(debug_assertions)]
    pub fn forget_ui_test_item(&self) -> Result<(), StorageError> {
        if !self.name.starts_with(TEST_PREFIX) {
            return Err("only a UI test's item is ever removed".into());
        }
        system::forget(&self.name)
    }
}

/// Only one key is kept at a time in this process; the app has one instance, so no other process
/// keeps the identity meanwhile.
static KEEPING: Mutex<()> = Mutex::new(());

impl IdentityStorage for VaultIdentityStorage {
    fn secret_key(&self) -> Result<Option<Vec<u8>>, StorageError> {
        system::read(&self.name)
    }

    fn keep(&self, secret_key: &[u8]) -> Result<Vec<u8>, StorageError> {
        let _keeping = KEEPING.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(kept) = system::read(&self.name)? {
            return Ok(kept);
        }
        system::write(&self.name, secret_key)?;
        // Read back: what the vault holds is the identity.
        system::read(&self.name)?.ok_or_else(|| "the key kept is not in the vault".into())
    }
}
