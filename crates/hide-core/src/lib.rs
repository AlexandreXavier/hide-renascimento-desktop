//! The engine of HIDE, translated from the HideCore of HIDE para iPhone e iPad (ADR-0001).
//!
//! It is portable: nothing from Apple, and no `unsafe`. Opening images and keeping the identity and
//! the contacts sit behind traits that `hide-macos` implements.
//!
//! - [`Hide`]: Ocultar and Extrair, with the [`ImageDecoder`] it opens images with.
//! - [`CoverImage`]: an image opened to carry a message, with what fits in it.
//! - [`HiddenImage`]: the PNG Ocultar hands over, checked first.
//! - [`Identity`]: the identity of this device and its code, kept by an [`IdentityStorage`].
//! - [`Contacts`]: the other people's codes saved under a name, kept by a [`ContactsStorage`], and
//!   the verification number of each.
//! - [`qr_png`]: the QR of a code's link, for «O meu código».
//! - [`HideError`]: why there is no result, with the HIDE web's codes.
#![forbid(unsafe_code)]

mod code;
mod contacts;
mod cover;
mod dct;
mod error;
mod hide;
mod identity;
mod image;
mod keys;
mod png;
mod qr;

pub use contacts::{Contact, Contacts, ContactsStorage, MemoryContactsStorage};
pub use cover::CoverImage;
pub use error::HideError;
pub use hide::{ExtractedMessage, HiddenImage, Hide, Kind};
pub use identity::{Identity, IdentityStorage, MemoryIdentityStorage, StorageError};
pub use image::{ImageDecoder, PixelImage, Size};
pub use qr::qr_png;
