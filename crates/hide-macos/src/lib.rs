//! The macOS side of the engine: the traits of `hide-core` implemented with ImageIO, the Keychain
//! and files (ADR-0001). The `unsafe` needed to call Apple's frameworks lives here and in `hide-app`.
//!
//! - [`ImageIODecoder`]: the engine's [`hide_core::ImageDecoder`], with ImageIO.

mod image_io;

pub use image_io::ImageIODecoder;
