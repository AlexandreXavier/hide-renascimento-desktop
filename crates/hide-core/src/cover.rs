//! The cover image: opened in any format the system reads, and reduced so that its longest side is
//! never above 1280 px. Messaging apps then re-encode the photo without resizing it, and the
//! message survives the first and not the second.

use crate::image::{self, ImageDecoder, PixelImage, Size};
use crate::{HideError, dct, sealed};

const MAX_SIDE: usize = 1280;
/// The longest side a cover is decoded at before the exact reduction: twice what it ends up with.
const DECODED_SIDE: usize = 2 * MAX_SIDE;

/// An image chosen to carry a message, opened and already at the size it will be written at.
/// Opening it is the slow part; what fits in it is then known at once, while the person writes.
#[derive(Clone, Debug)]
pub struct CoverImage {
    original_size: Size,
    size: Size,
    pub(crate) pixels: PixelImage,
}

impl CoverImage {
    pub(crate) fn open(file: &[u8], decoder: &dyn ImageDecoder) -> Result<Self, HideError> {
        let (decoded, original_size) = image::cover(file, decoder, DECODED_SIDE)?;
        let size = reduced_size(original_size);
        Ok(CoverImage {
            original_size,
            size,
            pixels: reduce(decoded, size),
        })
    }

    /// The size of the image as it was chosen, as it is seen.
    pub fn original_size(&self) -> Size {
        self.original_size
    }

    /// The size it is written at: the longest side is never above 1280 px.
    pub fn size(&self) -> Size {
        self.size
    }

    pub fn is_reduced(&self) -> bool {
        self.size != self.original_size
    }

    /// How many bytes of UTF-8 an open message can have in this image.
    pub fn open_capacity(&self) -> usize {
        dct::capacity(self.size.width, self.size.height)
    }

    /// How many bytes of UTF-8 an addressed message can have: fewer, because its envelope and the
    /// padding that hides its length take part of the space.
    pub fn addressed_capacity(&self) -> usize {
        sealed::longest_message(self.open_capacity())
    }
}

/// The size a cover of `size` is written at, keeping its proportions.
fn reduced_size(size: Size) -> Size {
    let longest = size.width.max(size.height);
    if longest <= MAX_SIDE {
        return size;
    }
    let scale = MAX_SIDE as f64 / longest as f64;
    let side = |length: usize| ((length as f64 * scale).round() as usize).max(1);
    Size {
        width: side(size.width),
        height: side(size.height),
    }
}

/// `image` averaged down to `size`. Each source pixel weighs the area it shares with the
/// destination pixel; colour is also weighted by alpha, so transparent pixels do not darken the
/// edges.
fn reduce(image: PixelImage, size: Size) -> PixelImage {
    if size == image.size {
        return image;
    }
    let (width, height) = (size.width, size.height);
    let source = image.size;
    let byte = |value: f64| (value + 0.5).floor().clamp(0.0, 255.0) as u8;
    let mut rgba = vec![0u8; width * height * 4];
    let scale_x = source.width as f64 / width as f64;
    let scale_y = source.height as f64 / height as f64;
    for y in 0..height {
        let (top, bottom) = (y as f64 * scale_y, (y + 1) as f64 * scale_y);
        for x in 0..width {
            let (left, right) = (x as f64 * scale_x, (x + 1) as f64 * scale_x);
            let (mut colour, mut opacity, mut area) = ([0.0f64; 3], 0.0, 0.0);
            let mut sy = top as usize;
            while (sy as f64) < bottom && sy < source.height {
                let rows = ((sy + 1) as f64).min(bottom) - (sy as f64).max(top);
                let mut sx = left as usize;
                while (sx as f64) < right && sx < source.width {
                    let weight = rows * (((sx + 1) as f64).min(right) - (sx as f64).max(left));
                    let at = (sy * source.width + sx) * 4;
                    let alpha = f64::from(image.rgba[at + 3]) * weight;
                    for (c, sum) in colour.iter_mut().enumerate() {
                        *sum += f64::from(image.rgba[at + c]) * alpha;
                    }
                    opacity += alpha;
                    area += weight;
                    sx += 1;
                }
                sy += 1;
            }
            let at = (y * width + x) * 4;
            if opacity > 0.0 {
                for c in 0..3 {
                    rgba[at + c] = byte(colour[c] / opacity);
                }
            }
            rgba[at + 3] = if area > 0.0 { byte(opacity / area) } else { 0 };
        }
    }
    PixelImage { size, rgba }
}
