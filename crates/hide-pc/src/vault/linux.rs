//! The Secret Service, over the session's D-Bus (`secret-service`, on zbus, in Rust): GNOME Keyring,
//! or KWallet with its Secret Service on. The item is in the default collection, the login keyring
//! that the session unlocks, so nothing is asked of the person.
//!
//! A Secret Service that cannot be reached, because nobody on the bus offers one, nor can be
//! started, or because there is no session bus, is no vault at all.
//!
//! The service lets two items have the same attributes: the oldest is the identity, as the first
//! key kept wins.

use std::collections::HashMap;

use hide_core::StorageError;
use secret_service::EncryptionType;
use secret_service::blocking::{Item, SecretService};

use super::{NoVault, SERVICE};

/// What the person sees in Seahorse or KWalletManager.
const LABEL: &str = "HIDE — identidade";

fn attributes(name: &str) -> HashMap<&str, &str> {
    HashMap::from([("service", SERVICE), ("account", name)])
}

/// The Secret Service, or none.
fn connect() -> Option<SecretService<'static>> {
    SecretService::connect(EncryptionType::Dh).ok()
}

pub(super) fn exists() -> bool {
    connect().is_some()
}

/// The items named `name`, the oldest first.
fn items<'a>(service: &'a SecretService<'a>, name: &str) -> Result<Vec<Item<'a>>, StorageError> {
    let found = service.search_items(attributes(name))?;
    let mut items: Vec<Item<'a>> = found.unlocked.into_iter().chain(found.locked).collect();
    items.sort_by_key(|item| item.get_created().unwrap_or(u64::MAX));
    Ok(items)
}

pub(super) fn read(name: &str) -> Result<Option<Vec<u8>>, StorageError> {
    let Some(service) = connect() else {
        return Ok(None);
    };
    let items = items(&service, name)?;
    let Some(item) = items.first() else {
        return Ok(None);
    };
    if item.is_locked()? {
        item.unlock()?;
    }
    Ok(Some(item.get_secret()?))
}

pub(super) fn write(name: &str, secret_key: &[u8]) -> Result<(), StorageError> {
    let service = connect().ok_or(NoVault)?;
    // The login keyring; a new one, which the service asks a password for, when there is none.
    // Never the session's, which is lost at the end of the session.
    let collection = match service.get_default_collection() {
        Ok(collection) => collection,
        Err(_) => service.create_collection("Login", "default")?,
    };
    if collection.is_locked()? {
        collection.unlock()?;
    }
    collection.create_item(
        LABEL,
        attributes(name),
        secret_key,
        false,
        "application/octet-stream",
    )?;
    Ok(())
}

#[cfg(debug_assertions)]
pub(super) fn forget(name: &str) -> Result<(), StorageError> {
    let Some(service) = connect() else {
        return Ok(());
    };
    for item in items(&service, name)? {
        item.delete()?;
    }
    Ok(())
}
