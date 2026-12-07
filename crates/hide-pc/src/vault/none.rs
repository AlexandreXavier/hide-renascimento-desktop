//! A system with no vault for hide-pc, as the Mac, where HIDE para Mac keeps its identity in the
//! Keychain itself: hide-pc reads and keeps nothing there.

use hide_core::StorageError;

use super::NoVault;

pub(super) fn exists() -> bool {
    false
}

pub(super) fn read(_name: &str) -> Result<Option<Vec<u8>>, StorageError> {
    Ok(None)
}

pub(super) fn write(_name: &str, _secret_key: &[u8]) -> Result<(), StorageError> {
    Err(NoVault.into())
}

#[cfg(debug_assertions)]
pub(super) fn forget(_name: &str) -> Result<(), StorageError> {
    Ok(())
}
