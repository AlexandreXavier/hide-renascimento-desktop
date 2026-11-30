//! The macOS side of the engine: the traits of `hide-core` implemented with ImageIO, the Keychain
//! and files (ADR-0001). The `unsafe` needed to call Apple's frameworks lives here and in `hide-app`.
//!
//! - [`ImageIODecoder`]: the engine's [`hide_core::ImageDecoder`], with ImageIO.
//! - [`KeychainIdentityStorage`]: the engine's [`hide_core::IdentityStorage`], in the Keychain.
//! - [`FileContactsStorage`]: the engine's [`hide_core::ContactsStorage`], in `contactos.json`.

pub mod contacts_file;
mod image_io;
pub mod keychain;

pub use contacts_file::FileContactsStorage;
pub use image_io::ImageIODecoder;
pub use keychain::KeychainIdentityStorage;
