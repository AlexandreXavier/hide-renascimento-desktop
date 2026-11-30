//! Ocultar and Extrair as a person sees them. This is the one place that knows whether a message is
//! open or addressed; the engine below it only carries bytes.

use std::sync::Arc;

use crate::dct::{self, Content};
use crate::image::{self, ImageDecoder, Size};
use crate::{Contact, CoverImage, HideError, Identity, code, png, sealed};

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
    /// The code of whoever addressed the message; `None` for an open one, which names nobody.
    pub sender_code: Option<String>,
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
            sender_code: None,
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

    /// Hides `text` in the cover image as a message addressed to `recipient`: only they extract
    /// it, and they see it came from `sender`. The first addressed message creates that identity.
    ///
    /// Not even the sender opens the result again, so the check before handing it over is that
    /// the image gives back, byte for byte, the envelope that was sealed.
    pub fn hide_for(
        &self,
        text: &str,
        cover: &CoverImage,
        recipient: &Contact,
        sender: &Identity,
    ) -> Result<HiddenImage, HideError> {
        let message = text.as_bytes();
        if message.is_empty() {
            return Err(HideError::EmptyMessage);
        }
        if message.len() > cover.addressed_capacity() {
            return Err(HideError::CapacityExceeded);
        }
        sender.create()?;
        let secret_key = sender.secret_key()?.ok_or(HideError::IdentityUnavailable)?;
        let envelope = sealed::seal(message, &secret_key, recipient.public_key())?;
        let png = png::data(&dct::write(&envelope, Content::Addressed, &cover.pixels));
        let carried = image::pixels(&png, self.decoder.as_ref())
            .and_then(|image| dct::read(&image))
            .ok()
            .flatten();
        if !carried.is_some_and(|c| c.content == Content::Addressed && c.payload == envelope) {
            return Err(HideError::VerificationFailed);
        }
        Ok(HiddenImage {
            png,
            size: cover.size(),
            text_bytes: message.len(),
        })
    }

    /// Extracts the message hidden in a PNG or JPEG file, read as it is, on a device with no
    /// identity: an addressed message is [`HideError::NotForYou`].
    ///
    /// Every text returned passed its integrity check. Anything else is an error.
    pub fn extract(&self, file: &[u8]) -> Result<ExtractedMessage, HideError> {
        self.extract_with(file, None)
    }

    /// Extracts the message hidden in a PNG or JPEG file as `identity`: an addressed message opens
    /// only as the identity it was addressed to, and with any other, or with none yet, it is
    /// [`HideError::NotForYou`].
    pub fn extract_as(
        &self,
        file: &[u8],
        identity: &Identity,
    ) -> Result<ExtractedMessage, HideError> {
        self.extract_with(file, Some(identity))
    }

    fn extract_with(
        &self,
        file: &[u8],
        identity: Option<&Identity>,
    ) -> Result<ExtractedMessage, HideError> {
        let image = image::pixels(file, self.decoder.as_ref())?;
        let carried = dct::read(&image)?.ok_or(HideError::NoPayload)?;
        match carried.content {
            Content::Text => {
                let text =
                    String::from_utf8(carried.payload).map_err(|_| HideError::BinaryPayload)?;
                Ok(ExtractedMessage {
                    text,
                    kind: Kind::Open,
                    sender_code: None,
                })
            }
            Content::PasswordProtected => Err(HideError::PasswordRequired),
            Content::Addressed => {
                let secret_key = match identity {
                    Some(identity) => identity.secret_key()?,
                    None => None,
                };
                let secret_key = secret_key.ok_or(HideError::NotForYou)?;
                let (message, sender) = sealed::open(&carried.payload, &secret_key)?;
                let text = String::from_utf8(message).map_err(|_| HideError::BinaryPayload)?;
                Ok(ExtractedMessage {
                    text,
                    kind: Kind::Addressed,
                    sender_code: Some(code::encode(&sender)),
                })
            }
        }
    }
}
