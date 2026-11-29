//! Ocultar and Extrair as a person sees them. This is the one place that knows whether a message is
//! open or destined; the engine below it only carries bytes.

use std::sync::Arc;

use crate::HideError;
use crate::dct::{self, Content};
use crate::image::{self, ImageDecoder};

/// Whether anyone with the image extracts the message, or only its recipient.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// A mensagem aberta: anyone with the cover image extracts it.
    Open,
    /// A mensagem destinada: only the recipient extracts it.
    Destined,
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

    /// Extracts the message hidden in a PNG or JPEG file, read as it is. A destined message needs
    /// the identity it was destined to, so without one it is [`HideError::NotForYou`].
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
            Content::Destined => Err(HideError::NotForYou),
        }
    }
}
