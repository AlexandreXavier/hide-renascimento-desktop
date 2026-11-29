//! The engine of HIDE, translated from the HideCore of HIDE para iPhone e iPad (ADR-0001).
//!
//! It is portable: nothing from Apple, and no `unsafe`. Opening images and keeping the identity and
//! the contacts sit behind traits that `hide-macos` implements.
//!
//! - [`Hide`]: Extrair, with the [`ImageDecoder`] it opens images with.
//! - [`HideError`]: why there is no result, with the HIDE web's codes.
#![forbid(unsafe_code)]

mod dct;
mod error;
mod hide;
mod image;
mod png;

pub use error::HideError;
pub use hide::{ExtractedMessage, Hide, Kind};
pub use image::{ImageDecoder, PixelImage, Size};
