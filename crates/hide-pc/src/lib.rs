//! The parts of HIDE para Windows and HIDE para Linux that the engine leaves to each system, the
//! same crate on both: the image decoder in Rust (ADR-0007), the identity in the system's vault and
//! the contacts in the person's data folder (ADR-0008).
//!
//! It is portable between Windows and Linux. `cfg(windows)` and `cfg(target_os = "linux")` appear
//! only where the two systems differ, and `unsafe` only in calls to the system.
//!
//! - [`PcDecoder`]: the engine's [`hide_core::ImageDecoder`], for JPEG, PNG and WebP.
//! - [`cover`]: a cover image opened as the engine opens it, with a HEIC refused by
//!   [`CoverError::Heic`].
//! - [`VaultIdentityStorage`]: the engine's [`hide_core::IdentityStorage`], in the Credential
//!   Manager on Windows and the Secret Service on Linux; on a Linux without one, it says that it
//!   does not exist.
//! - [`FileContactsStorage`]: the engine's [`hide_core::ContactsStorage`], `contactos.json` in the
//!   account's data folder ([`data_folder_in`]), written whole each time.
// Only the calls to the Credential Manager are unsafe.
#![deny(unsafe_code)]

mod colour;
mod contacts_file;
mod cover;
mod decoder;
mod orientation;
mod vault;

pub use contacts_file::{FileContactsStorage, data_folder_in};
pub use cover::{CoverError, cover};
pub use decoder::PcDecoder;
pub use vault::{NoVault, VaultIdentityStorage};
