//! Reading the QR of another person's code in an image, in Rust rather than with the system so that
//! the engine stays portable (issue #1, «QR»). The iPhone reads it with the camera; HIDE para Mac
//! does not use one (ADR-0005), so the image comes from a file, a drag, a paste or a screenshot,
//! in any format the [`ImageDecoder`] opens.

use std::sync::Arc;

use rxing::common::HybridBinarizer;
use rxing::multi::MultipleBarcodeReader;
use rxing::multi::qrcode::QRCodeMultiReader;
use rxing::qrcode::QRCodeReader;
use rxing::{BinaryBitmap, DecodeHints, Luma8LuminanceSource, Reader};

use crate::image::{self, ImageDecoder, PixelImage};
use crate::{Contacts, HideError};

/// Reads QR codes in images opened with an [`ImageDecoder`].
#[derive(Clone)]
pub struct QrReader {
    decoder: Arc<dyn ImageDecoder>,
}

impl QrReader {
    pub fn new(decoder: impl ImageDecoder + 'static) -> Self {
        QrReader {
            decoder: Arc::new(decoder),
        }
    }

    /// The text of the QR code in the image `file`, when it holds a code: a contact link, from
    /// the HIDE web or from an app, or a code alone. It counts as [`Contacts::contains_code`]
    /// reads a pasted text. An image may show more than one QR: the one with a code is read.
    ///
    /// The image is as large as a cover image may be: up to 64 MB and 128 million pixels.
    pub fn code_in(&self, file: &[u8]) -> Result<String, HideError> {
        // Read at its own size: the QR may be a few pixels a module in a screenshot of a whole screen.
        let (image, _) = image::cover(file, &*self.decoder, usize::MAX)?;
        let mut grey = grey(&image).ok_or(HideError::InvalidImage)?;
        let first = grey.first_qr();
        if let Some(text) = first.as_ref().filter(|text| Contacts::contains_code(text)) {
            return Ok(text.clone());
        }
        grey.every_qr()
            .into_iter()
            .find(|text| Contacts::contains_code(text))
            .ok_or(match first {
                Some(_) => HideError::QrWithoutCode,
                None => HideError::NoQrCode,
            })
    }
}

/// An image as the QR readers take it: its grey, with the thresholds that make it black and white.
struct Grey(BinaryBitmap<HybridBinarizer<Luma8LuminanceSource>>);

impl Grey {
    /// The text of the QR code found first, when one can be read.
    fn first_qr(&mut self) -> Option<String> {
        let read = QRCodeReader::new().decode_with_hints(&mut self.0, &hints());
        Some(read.ok()?.getText().to_owned())
    }

    /// The text of every QR code that can be read.
    fn every_qr(&mut self) -> Vec<String> {
        QRCodeMultiReader::new()
            .decode_multiple_with_hints(&mut self.0, &hints())
            .unwrap_or_default()
            .iter()
            .map(|read| read.getText().to_owned())
            .collect()
    }
}

fn hints() -> DecodeHints {
    DecodeHints {
        TryHarder: Some(true),
        ..DecodeHints::default()
    }
}

/// The grey of `image`, over white where it is transparent.
fn grey(image: &PixelImage) -> Option<Grey> {
    let width = u32::try_from(image.size.width).ok()?;
    let height = u32::try_from(image.size.height).ok()?;
    let luma = image
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .map(|&[r, g, b, a]| {
            let grey = (u32::from(r) * 299 + u32::from(g) * 587 + u32::from(b) * 114) / 1000;
            let a = u32::from(a);
            ((grey * a + 255 * (255 - a)) / 255) as u8
        })
        .collect();
    let source = Luma8LuminanceSource::new(luma, width, height).ok()?;
    Some(Grey(BinaryBitmap::new(HybridBinarizer::new(source))))
}
