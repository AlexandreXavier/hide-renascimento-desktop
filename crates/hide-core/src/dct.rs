//! Writes and reads the bytes embedded in a cover image, one bit per 8 × 8 block, as the HIDE
//! web's format document describes (docs/studio-format.md, section DCT). It checks integrity and
//! nothing else: what the bytes mean is decided above.

use std::f64::consts::PI;

use crate::HideError;
use crate::image::PixelImage;

/// What the envelope says the bytes are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Content {
    Text,
    PasswordProtected,
    Addressed,
}

/// The bytes a cover image carries, with what the envelope says they are.
pub(crate) struct Carried {
    pub(crate) content: Content,
    pub(crate) payload: Vec<u8>,
}

const OUTER_HEADER_LENGTH: usize = 9;
const ENVELOPE_HEADER_LENGTH: usize = 13;
const MAX_PAYLOAD_BYTES: usize = 16 * 1024 * 1024;
/// Writing always uses 50; older images may use the weaker two.
const STRENGTHS: [f64; 3] = [10.0, 25.0, 50.0];
const WRITING_STRENGTH: f64 = 50.0;

fn uint32(bytes: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

/// How many bytes of payload an image of this size carries: one bit per block, less the two
/// headers.
pub(crate) fn capacity(width: usize, height: usize) -> usize {
    ((width / 8) * (height / 8) / 8).saturating_sub(OUTER_HEADER_LENGTH + ENVELOPE_HEADER_LENGTH)
}

/// `image` with `payload` embedded in it, as `content`. The caller has checked that it fits.
pub(crate) fn write(payload: &[u8], content: Content, image: &PixelImage) -> PixelImage {
    let flag = match content {
        Content::Text => 0,
        Content::PasswordProtected => 1,
        Content::Addressed => 2,
    };
    let mut envelope = b"STU1".to_vec();
    envelope.push(flag);
    envelope.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    envelope.extend_from_slice(&crc32fast::hash(payload).to_be_bytes());
    envelope.extend_from_slice(payload);
    let mut sequence = b"DCTS".to_vec();
    sequence.push(WRITING_STRENGTH as u8);
    sequence.extend_from_slice(&(envelope.len() as u32).to_be_bytes());
    sequence.extend_from_slice(&envelope);

    let mut written = image.clone();
    let blocks = Blocks::new(image);
    for (index, byte) in sequence.iter().enumerate() {
        for bit in 0..8 {
            blocks.set(
                &mut written.rgba,
                byte & (0x80 >> bit) != 0,
                index * 8 + bit,
                WRITING_STRENGTH,
            );
        }
    }
    written
}

/// `None` when the image carries no message in this format.
pub(crate) fn read(image: &PixelImage) -> Result<Option<Carried>, HideError> {
    let blocks = Blocks::new(image);
    if blocks.count < OUTER_HEADER_LENGTH * 8 {
        return Ok(None);
    }
    for strength in STRENGTHS {
        let header = blocks.bytes(OUTER_HEADER_LENGTH, 0, strength);
        if !header.starts_with(b"DCTS") || f64::from(header[4]) != strength {
            continue;
        }
        let length = uint32(&header, 5) as usize;
        if length > MAX_PAYLOAD_BYTES || length > blocks.count / 8 - OUTER_HEADER_LENGTH {
            return Err(HideError::CorruptPayload);
        }
        return envelope(blocks.bytes(length, OUTER_HEADER_LENGTH, strength)).map(Some);
    }
    Ok(None)
}

/// `STU1 | flags | length | CRC32 | payload`
fn envelope(data: Vec<u8>) -> Result<Carried, HideError> {
    if !data.starts_with(b"STU1") {
        return Err(HideError::UnverifiedPayload);
    }
    if data.len() < ENVELOPE_HEADER_LENGTH
        || uint32(&data, 5) as usize != data.len() - ENVELOPE_HEADER_LENGTH
    {
        return Err(HideError::CorruptPayload);
    }
    let content = match data[4] {
        0 => Content::Text,
        1 => Content::PasswordProtected,
        2 => Content::Addressed,
        _ => return Err(HideError::CorruptPayload),
    };
    let payload = data[ENVELOPE_HEADER_LENGTH..].to_vec();
    if crc32fast::hash(&payload) != uint32(&data, 9) {
        return Err(HideError::CorruptPayload);
    }
    Ok(Carried { content, payload })
}

/// The 8 × 8 blocks of an image in reading order, each giving one bit.
struct Blocks<'a> {
    image: &'a PixelImage,
    per_row: usize,
    count: usize,
    cosines: [f64; 8],
    /// The orthonormal DCT-II's factor for F(0, 1).
    scale: f64,
}

impl<'a> Blocks<'a> {
    fn new(image: &'a PixelImage) -> Self {
        let per_row = image.size.width / 8;
        Blocks {
            image,
            per_row,
            count: per_row * (image.size.height / 8),
            cosines: std::array::from_fn(|x| (f64::from(2 * x as u32 + 1) * PI / 16.0).cos()),
            scale: 1.0 / (2.0 * 8f64.sqrt()),
        }
    }

    /// `count` bytes starting at byte `from` of the embedded sequence, most significant bit first.
    fn bytes(&self, count: usize, from: usize, strength: f64) -> Vec<u8> {
        let mut out = vec![0u8; count];
        for bit in 0..count * 8 {
            if self.bit(from * 8 + bit, strength) {
                out[bit / 8] |= 0x80 >> (bit % 8);
            }
        }
        out
    }

    fn bit(&self, index: usize, strength: f64) -> bool {
        let value = self.coefficient(index);
        value - (value / strength).floor() * strength >= strength / 2.0
    }

    /// F(0, 1) of the block's luminance: no vertical frequency, the first horizontal one.
    fn coefficient(&self, index: usize) -> f64 {
        self.coefficient_of(&self.image.rgba, index, |luminance| luminance)
    }

    /// F(0, 1) of the block in `pixels`, with `squeeze` applied to each luminance.
    fn coefficient_of(&self, pixels: &[u8], index: usize, squeeze: impl Fn(f64) -> f64) -> f64 {
        let (left, top) = self.origin(index);
        let mut sum = 0.0;
        for x in 0..8 {
            let mut column = 0.0;
            for y in 0..8 {
                let at = ((top + y) * self.image.size.width + left + x) * 4;
                column += squeeze(
                    0.299 * f64::from(pixels[at])
                        + 0.587 * f64::from(pixels[at + 1])
                        + 0.114 * f64::from(pixels[at + 2]),
                );
            }
            sum += self.cosines[x] * column;
        }
        sum * self.scale
    }

    /// Moves the block's coefficient to the middle of the half-step that means `bit`, on
    /// luminance squeezed into 16…239 so the change has room on both sides. Every pixel of the
    /// block is squeezed; alpha is kept.
    fn set(&self, pixels: &mut [u8], bit: bool, index: usize, strength: f64) {
        let squeeze = |value: f64| 16.0 + value * 223.0 / 255.0;
        let coefficient = self.coefficient_of(pixels, index, squeeze);
        let target = ((coefficient / strength).floor() + if bit { 0.75 } else { 0.25 }) * strength;
        let (left, top) = self.origin(index);
        for x in 0..8 {
            let change = (target - coefficient) * self.cosines[x] * self.scale;
            for y in 0..8 {
                let at = ((top + y) * self.image.size.width + left + x) * 4;
                for channel in &mut pixels[at..at + 3] {
                    let value = squeeze(f64::from(*channel)) + change;
                    *channel = (value.clamp(0.0, 255.0) + 0.5).floor() as u8;
                }
            }
        }
    }

    fn origin(&self, index: usize) -> (usize, usize) {
        ((index % self.per_row) * 8, (index / self.per_row) * 8)
    }
}
