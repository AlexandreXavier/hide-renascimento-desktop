//! Ocultar and Extrair as a person sees them. This is the one place that knows whether a message is
//! open or addressed; the engine below it only carries bytes.

use std::sync::Arc;

use crate::dct::{self, Content};
use crate::image::{self, ImageDecoder, Size};
use crate::{CoverImage, HideError, png};

/// Whether anyone with the image extracts the message, or only its recipient.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// A mensagem aberta: anyone with the cover image extracts it.
    Open,
    /// A mensagem destinada: only the recipient extracts it.
    Addressed,
}

/// What Extrair gives back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExtractedMessage {
    pub text: String,
    pub kind: Kind,
}

impl ExtractedMessage {
    /// The length of the text in UTF-8, the unit the capacity is counted in.
    pub fn text_bytes(&self) -> usize {
        self.text.len()
    }
}

/// A cover image with a message hidden in it, checked before it was handed over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HiddenImage {
    /// The file to share: a PNG, the only form in which every pixel stays as written.
    pub png: Vec<u8>,
    pub size: Size,
    pub text_bytes: usize,
}

/// The engine, with the system's image decoder it opens images with. Cheap to clone, and safe to
/// use from any thread: the heavy work belongs off the main thread.
#[derive(Clone)]
pub struct Hide {
    decoder: Arc<dyn ImageDecoder>,
}

impl Hide {
    pub fn new(decoder: impl ImageDecoder + 'static) -> Self {
        Hide {
            decoder: Arc::new(decoder),
        }
    }

    /// Opens a cover image in any format the system reads (HEIC included), reduced so that its
    /// longest side is at most 1280 px. The file itself is never changed.
    pub fn cover(&self, file: &[u8]) -> Result<CoverImage, HideError> {
        CoverImage::open(file, self.decoder.as_ref())
    }

    /// Hides `text` in the cover image as an open message.
    ///
    /// The image returned was reopened and gave the same text back; one that does not is never
    /// returned, and the error is [`HideError::VerificationFailed`].
    pub fn hide(&self, text: &str, cover: &CoverImage) -> Result<HiddenImage, HideError> {
        let payload = text.as_bytes();
        if payload.is_empty() {
            return Err(HideError::EmptyMessage);
        }
        if payload.len() > cover.open_capacity() {
            return Err(HideError::CapacityExceeded);
        }
        let png = png::data(&dct::write(payload, Content::Text, &cover.pixels));
        let expected = ExtractedMessage {
            text: text.to_owned(),
            kind: Kind::Open,
        };
        if self.extract(&png) != Ok(expected) {
            return Err(HideError::VerificationFailed);
        }
        Ok(HiddenImage {
            png,
            size: cover.size(),
            text_bytes: payload.len(),
        })
    }

    /// Extracts the message hidden in a PNG or JPEG file, read as it is. An addressed message
    /// needs the identity it is addressed to, so without one it is [`HideError::NotForYou`].
    ///
    /// Every text returned passed its integrity check. Anything else is an error.
    pub fn extract(&self, file: &[u8]) -> Result<ExtractedMessage, HideError> {
        let image = image::pixels(file, self.decoder.as_ref())?;
        let carried = dct::read(&image)?.ok_or(HideError::NoPayload)?;
        match carried.content {
            Content::Text => {
                let text =
                    String::from_utf8(carried.payload).map_err(|_| HideError::BinaryPayload)?;
                Ok(ExtractedMessage {
                    text,
                    kind: Kind::Open,
                })
            }
            Content::PasswordProtected => Err(HideError::PasswordRequired),
            Content::Addressed => Err(HideError::NotForYou),
        }
    }
}
