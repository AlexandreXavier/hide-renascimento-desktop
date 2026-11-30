//! The macOS side of the engine: the traits of `hide-core` implemented with ImageIO, the Keychain
//! and files (ADR-0001). The `unsafe` needed to call Apple's frameworks lives here and in `hide-app`.
//!
//! - [`ImageIODecoder`]: the engine's [`hide_core::ImageDecoder`], with ImageIO.
//! - [`KeychainIdentityStorage`]: the engine's [`hide_core::IdentityStorage`], in the Keychain.

mod image_io;
pub mod keychain;

pub use image_io::ImageIODecoder;
pub use keychain::KeychainIdentityStorage;
