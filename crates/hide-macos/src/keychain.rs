//! The identity in the Keychain, under the names HIDE para iPhone e iPad uses (ADR-0002), and only
//! on this Mac (ADR-0004): a generic password in the data protection Keychain, readable while the
//! Mac is unlocked, never synchronised.
//!
//! The Keychain needs the app's signature and its Keychain group, so this is exercised by the UI
//! test «a identidade é criada uma vez e sobrevive a fechar a app», not by `cargo test`.

use std::fmt;
use std::ptr::{self, NonNull};

use hide_core::{IdentityStorage, StorageError};
use objc2_core_foundation::{CFBoolean, CFData, CFDictionary, CFRetained, CFString, CFType};
use objc2_security::{
    SecItemAdd, SecItemCopyMatching, SecItemDelete, errSecDuplicateItem, errSecItemNotFound,
    errSecSuccess, kSecAttrAccessGroup, kSecAttrAccessible,
    kSecAttrAccessibleWhenUnlockedThisDeviceOnly, kSecAttrAccount, kSecAttrService,
    kSecAttrSynchronizable, kSecClass, kSecClassGenericPassword, kSecMatchLimit, kSecMatchLimitOne,
    kSecReturnData, kSecUseDataProtectionKeychain, kSecValueData,
};

/// The Keychain item of the identity, as on the iPhone.
pub const SERVICE: &str = "uk.hideapp.hide.identidade";
pub const ACCOUNT: &str = "v1";
/// The Keychain group the app's entitlement names (Config/HIDE.entitlements).
pub const ACCESS_GROUP: &str = "635BWCCT3R.uk.hideapp.hide";
/// The accounts of the UI tests begin so, and only they can be forgotten.
const TEST_ACCOUNT_PREFIX: &str = "ui-test-";

/// The identity of this Mac, kept in the Keychain. The first key kept wins: when the item exists,
/// the key in it is the one read.
#[derive(Clone, Debug)]
pub struct KeychainIdentityStorage {
    account: String,
}

impl Default for KeychainIdentityStorage {
    fn default() -> Self {
        Self::new()
    }
}

impl KeychainIdentityStorage {
    /// The item of the identity: service `uk.hideapp.hide.identidade`, account `v1`.
    pub fn new() -> Self {
        KeychainIdentityStorage {
            account: ACCOUNT.to_owned(),
        }
    }

    /// An item of a UI test's own, in the same service and group, so that the tests never touch
    /// the person's identity. `None` unless `account` begins with `ui-test-`.
    pub fn for_ui_test(account: &str) -> Option<Self> {
        (account.starts_with(TEST_ACCOUNT_PREFIX) && account.len() > TEST_ACCOUNT_PREFIX.len())
            .then(|| KeychainIdentityStorage {
                account: account.to_owned(),
            })
    }

    /// Removes a UI test's item, so the test leaves nothing behind. The identity's own item is
    /// never removed: for it this does nothing and says so.
    pub fn forget_ui_test_item(&self) -> Result<(), StorageError> {
        if !self.account.starts_with(TEST_ACCOUNT_PREFIX) {
            return Err("only a UI test's item is ever removed".into());
        }
        let query = self.item(&[]);
        // SAFETY: the query is a dictionary of Keychain attributes, as SecItemDelete takes.
        match unsafe { SecItemDelete(query.as_opaque()) } {
            status if status == errSecSuccess || status == errSecItemNotFound => Ok(()),
            status => Err(KeychainError(status).into()),
        }
    }

    /// The attributes that name the item, with `more`.
    fn item(&self, more: &[(&CFString, &CFType)]) -> CFRetained<CFDictionary<CFString, CFType>> {
        let service = CFString::from_str(SERVICE);
        let account = CFString::from_str(&self.account);
        let group = CFString::from_static_str(ACCESS_GROUP);
        let no = CFBoolean::new(false);
        let yes = CFBoolean::new(true);
        // SAFETY: the Security framework's constants, read after it is loaded.
        let mut pairs: Vec<(&CFString, &CFType)> = unsafe {
            vec![
                (kSecClass, kSecClassGenericPassword.as_ref()),
                (kSecAttrService, service.as_ref()),
                (kSecAttrAccount, account.as_ref()),
                (kSecAttrAccessGroup, group.as_ref()),
                (kSecAttrSynchronizable, no.as_ref()),
                (kSecUseDataProtectionKeychain, yes.as_ref()),
            ]
        };
        pairs.extend_from_slice(more);
        let (keys, values): (Vec<&CFString>, Vec<&CFType>) = pairs.into_iter().unzip();
        CFDictionary::from_slices(&keys, &values)
    }
}

impl IdentityStorage for KeychainIdentityStorage {
    fn secret_key(&self) -> Result<Option<Vec<u8>>, StorageError> {
        let yes = CFBoolean::new(true);
        // SAFETY: the Security framework's constants.
        let more = unsafe {
            [
                (kSecReturnData, yes.as_ref()),
                (kSecMatchLimit, kSecMatchLimitOne.as_ref()),
            ]
        };
        let query = self.item(&more);
        let mut found: *const CFType = ptr::null();
        // SAFETY: the query asks for one item's data, which is returned retained in `found`.
        let status = unsafe { SecItemCopyMatching(query.as_opaque(), &mut found) };
        match status {
            status if status == errSecSuccess => {
                let found = NonNull::new(found.cast_mut()).ok_or(KeychainError(status))?;
                // SAFETY: SecItemCopyMatching gives the result retained, to be released by us.
                let found = unsafe { CFRetained::from_raw(found) };
                let data = found
                    .downcast::<CFData>()
                    .map_err(|_| "the Keychain item holds no data")?;
                Ok(Some(data.to_vec()))
            }
            status if status == errSecItemNotFound => Ok(None),
            status => Err(KeychainError(status).into()),
        }
    }

    fn keep(&self, secret_key: &[u8]) -> Result<Vec<u8>, StorageError> {
        let data = CFData::from_bytes(secret_key);
        // SAFETY: the Security framework's constants.
        let more = unsafe {
            [
                (kSecValueData, data.as_ref()),
                (
                    kSecAttrAccessible,
                    kSecAttrAccessibleWhenUnlockedThisDeviceOnly.as_ref(),
                ),
            ]
        };
        let attributes = self.item(&more);
        // SAFETY: the attributes of a generic password; no result is asked for.
        match unsafe { SecItemAdd(attributes.as_opaque(), ptr::null_mut()) } {
            status if status == errSecSuccess => Ok(secret_key.to_vec()),
            // Another key was kept first: that one is the identity.
            status if status == errSecDuplicateItem => self
                .secret_key()?
                .ok_or_else(|| KeychainError(status).into()),
            status => Err(KeychainError(status).into()),
        }
    }
}

/// A Keychain call that failed, with its status (`security error <status>` explains it).
#[derive(Debug)]
pub struct KeychainError(pub i32);

impl fmt::Display for KeychainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the Keychain answered {}", self.0)
    }
}

impl std::error::Error for KeychainError {}
