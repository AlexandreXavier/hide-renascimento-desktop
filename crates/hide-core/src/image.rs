//! Opening an image file as pixels: the exact PNG reader for the PNG both HIDE write, and the
//! system's decoder, behind [`ImageDecoder`], for everything else.

use crate::HideError;
use crate::png;

/// The size of an image, in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Size {
    pub width: usize,
    pub height: usize,
}

/// An image as the engine works on it: 8-bit RGBA, rows from the top, alpha not premultiplied.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PixelImage {
    pub width: usize,
    pub height: usize,
    /// `width × height × 4` bytes.
    pub rgba: Vec<u8>,
}

/// The system's image decoder: ImageIO on the Mac (`hide-macos`).
///
/// The engine decides what to open and checks the limits; the decoder only reads the file.
pub trait ImageDecoder: Send + Sync {
    /// The size of the image as it is seen (its EXIF orientation applied), read from the file
    /// without decoding the pixels. `None` when the decoder cannot open the file.
    fn size(&self, file: &[u8]) -> Option<Size>;

    /// The image as it is seen: 8-bit RGBA in sRGB, alpha not premultiplied, the EXIF orientation
    /// applied. Without `longest_side` it is at the size of the file; with it, an image whose
    /// longest side is larger may come back smaller, but never below `longest_side`.
    /// `None` when the decoder cannot open the file.
    fn decode(&self, file: &[u8], longest_side: Option<usize>) -> Option<PixelImage>;
}

/// Extrair reads no file above 20 MB…
pub(crate) const MAX_FILE_BYTES: usize = 20 * 1024 * 1024;
/// …and no image above 16 million pixels.
pub(crate) const MAX_PIXELS: usize = 16 * 1024 * 1024;

/// A cover image is reduced before anything is hidden in it, so a photo far larger than what
/// Extrair accepts is still a good cover: up to 64 MB…
pub(crate) const MAX_COVER_FILE_BYTES: usize = 64 * 1024 * 1024;
/// …and 128 million pixels.
pub(crate) const MAX_COVER_PIXELS: usize = 128 * 1024 * 1024;

pub(crate) fn check_dimensions(width: usize, height: usize) -> Result<(), HideError> {
    if width < 1 || height < 1 {
        return Err(HideError::InvalidImage);
    }
    if width > MAX_PIXELS || height > MAX_PIXELS || width * height > MAX_PIXELS {
        return Err(HideError::ImageTooLarge);
    }
    Ok(())
}

/// The pixels of a PNG or JPEG that may carry a message, exactly as stored.
pub(crate) fn pixels(file: &[u8], decoder: &dyn ImageDecoder) -> Result<PixelImage, HideError> {
    if file.len() > MAX_FILE_BYTES {
        return Err(HideError::ImageTooLarge);
    }
    if file.starts_with(&png::SIGNATURE) {
        // The exact path for the PNG both HIDE write; anything rarer goes to the system decoder.
        if let Some(image) = png::pixels(file)? {
            return Ok(image);
        }
    } else if !file.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Err(HideError::UnsupportedImage);
    }
    let size = decoder.size(file).ok_or(HideError::InvalidImage)?;
    check_dimensions(size.width, size.height)?;
    let image = decoder.decode(file, None).ok_or(HideError::InvalidImage)?;
    if image.width != size.width
        || image.height != size.height
        || image.rgba.len() != image.width * image.height * 4
    {
        return Err(HideError::InvalidImage);
    }
    Ok(image)
}

/// The pixels of a cover image, in any format the system opens, and its size as seen. A large
/// photo comes back already smaller than it is stored, never below `longest_side`.
pub(crate) fn cover(
    file: &[u8],
    decoder: &dyn ImageDecoder,
    longest_side: usize,
) -> Result<(PixelImage, Size), HideError> {
    if file.len() > MAX_COVER_FILE_BYTES {
        return Err(HideError::ImageTooLarge);
    }
    if file.starts_with(&png::SIGNATURE) {
        match png::pixels(file) {
            Ok(Some(image)) => {
                let size = Size {
                    width: image.width,
                    height: image.height,
                };
                return Ok((image, size));
            }
            // Too many pixels to read exactly: the system decoder below opens it smaller.
            Err(HideError::ImageTooLarge) | Ok(None) => {}
            Err(error) => return Err(error),
        }
    }
    let size = decoder.size(file).ok_or(HideError::InvalidImage)?;
    if size.width < 1 || size.height < 1 {
        return Err(HideError::InvalidImage);
    }
    if size.width > MAX_COVER_PIXELS
        || size.height > MAX_COVER_PIXELS
        || size.width * size.height > MAX_COVER_PIXELS
    {
        return Err(HideError::ImageTooLarge);
    }
    let image = decoder
        .decode(file, Some(longest_side))
        .ok_or(HideError::InvalidImage)?;
    if image.width < 1 || image.height < 1 || image.rgba.len() != image.width * image.height * 4 {
        return Err(HideError::InvalidImage);
    }
    Ok((image, size))
}
