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
#![forbid(unsafe_code)]

mod colour;
mod cover;
mod decoder;
mod orientation;

pub use cover::{CoverError, cover};
pub use decoder::PcDecoder;
