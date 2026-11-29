//! The engine's image decoder, with ImageIO: what HIDE para iPhone e iPad does in
//! ImageFile.systemDecoded. JPEG and the PNG the engine's own reader does not cover are drawn in
//! sRGB, as a browser draws them, and turned upright by their EXIF orientation.

use hide_core::{ImageDecoder, PixelImage, Size};
use objc2_core_foundation::{
    CFBoolean, CFData, CFDictionary, CFNumber, CFRetained, CFString, CFType, CGPoint, CGRect,
    CGSize,
};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGBlendMode, CGColorSpace, CGContext, CGImage, CGImageAlphaInfo,
    CGImageByteOrderInfo, CGInterpolationQuality, kCGColorSpaceSRGB,
};
use objc2_image_io::{
    CGImageSource, kCGImagePropertyOrientation, kCGImagePropertyPixelHeight,
    kCGImagePropertyPixelWidth, kCGImageSourceCreateThumbnailFromImageAlways,
    kCGImageSourceCreateThumbnailWithTransform, kCGImageSourceThumbnailMaxPixelSize,
};

/// The system's image decoder, ImageIO.
#[derive(Clone, Copy, Debug, Default)]
pub struct ImageIODecoder;

impl ImageDecoder for ImageIODecoder {
    fn size(&self, file: &[u8]) -> Option<Size> {
        let opened = Opened::new(file)?;
        Some(opened.seen_size())
    }

    fn decode(&self, file: &[u8], longest_side: Option<usize>) -> Option<PixelImage> {
        let opened = Opened::new(file)?;
        let image = match longest_side {
            Some(side) if opened.stored.width.max(opened.stored.height) > side => {
                opened.thumbnail(side)?
            }
            _ => opened.image()?,
        };
        Some(upright(drawn_in_srgb(&image)?, opened.orientation))
    }
}

/// A file ImageIO opened, with what its header says.
struct Opened {
    source: CFRetained<CGImageSource>,
    /// As stored, before the orientation.
    stored: Size,
    orientation: Orientation,
}

/// An EXIF orientation, 1 to 8: how the pixels as stored turn into the image as it is seen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Orientation(i64);

impl Orientation {
    /// Stored as it is seen, as is a file that says nothing or something outside 1 to 8.
    const UPRIGHT: Orientation = Orientation(1);

    fn from_exif(value: Option<i64>) -> Self {
        match value {
            Some(value) if (1..=8).contains(&value) => Orientation(value),
            _ => Self::UPRIGHT,
        }
    }

    /// Whether the image is seen on its side: its width and height swap.
    fn turned(self) -> bool {
        self.0 >= 5
    }

    /// The size the image is seen at, stored at `stored`.
    fn seen(self, stored: Size) -> Size {
        if self.turned() {
            Size {
                width: stored.height,
                height: stored.width,
            }
        } else {
            stored
        }
    }

    /// Where the pixel seen at (x, y) is stored, in an image stored at `stored`.
    fn stored_at(self, x: usize, y: usize, stored: Size) -> (usize, usize) {
        let (w, h) = (stored.width, stored.height);
        match self.0 {
            2 => (w - 1 - x, y),
            3 => (w - 1 - x, h - 1 - y),
            4 => (x, h - 1 - y),
            5 => (y, x),
            6 => (y, h - 1 - x),
            7 => (w - 1 - y, h - 1 - x),
            8 => (w - 1 - y, x),
            _ => (x, y),
        }
    }
}

impl Opened {
    fn new(file: &[u8]) -> Option<Self> {
        let data = CFData::from_bytes(file);
        // SAFETY: no options dictionary.
        let source = unsafe { CGImageSource::with_data(&data, None) }?;
        // SAFETY: no options dictionary.
        let properties = unsafe { source.properties_at_index(0, None) }?;
        // SAFETY: the properties of an image are a dictionary keyed by CFString.
        let properties: CFRetained<CFDictionary<CFString, CFType>> =
            unsafe { CFRetained::cast_unchecked(properties) };
        let number = |key: &CFString| {
            properties
                .get(key)
                .and_then(|value| value.downcast::<CFNumber>().ok())
                .and_then(|n| n.as_i64())
        };
        // SAFETY: ImageIO's constant keys.
        let (width_key, height_key, orientation_key) = unsafe {
            (
                kCGImagePropertyPixelWidth,
                kCGImagePropertyPixelHeight,
                kCGImagePropertyOrientation,
            )
        };
        Some(Opened {
            stored: Size {
                width: usize::try_from(number(width_key)?).ok()?,
                height: usize::try_from(number(height_key)?).ok()?,
            },
            orientation: Orientation::from_exif(number(orientation_key)),
            source,
        })
    }

    fn seen_size(&self) -> Size {
        self.orientation.seen(self.stored)
    }

    fn image(&self) -> Option<CFRetained<CGImage>> {
        // SAFETY: no options dictionary.
        unsafe { self.source.image_at_index(0, None) }
    }

    /// Decoded with `side` as the longest side, still as stored: `upright` turns it.
    fn thumbnail(&self, side: usize) -> Option<CFRetained<CGImage>> {
        let side = CFNumber::new_isize(isize::try_from(side).ok()?);
        // SAFETY: ImageIO's constant keys.
        let keys: [&CFString; 3] = unsafe {
            [
                kCGImageSourceCreateThumbnailFromImageAlways,
                kCGImageSourceThumbnailMaxPixelSize,
                kCGImageSourceCreateThumbnailWithTransform,
            ]
        };
        let values: [&CFType; 3] = [
            CFBoolean::new(true).as_ref(),
            side.as_ref(),
            CFBoolean::new(false).as_ref(),
        ];
        let options = CFDictionary::from_slices(&keys, &values);
        // SAFETY: the options are the CFString keys and the values ImageIO documents for them.
        unsafe { self.source.thumbnail_at_index(0, Some(options.as_opaque())) }
    }
}

/// The image drawn into 8-bit RGBA in sRGB, alpha not premultiplied.
fn drawn_in_srgb(image: &CGImage) -> Option<PixelImage> {
    let width = CGImage::width(Some(image));
    let height = CGImage::height(Some(image));
    if width == 0 || height == 0 {
        return None;
    }
    // SAFETY: a constant name of a colour space.
    let srgb = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }))?;
    let mut rgba = vec![0u8; width.checked_mul(height)?.checked_mul(4)?];
    let info = CGImageAlphaInfo::PremultipliedLast.0 | CGImageByteOrderInfo::Order32Big.0;
    // SAFETY: `rgba` holds `height` rows of `width * 4` bytes and outlives the context, which is
    // dropped at the end of this block.
    let drawn = unsafe {
        let context = CGBitmapContextCreate(
            rgba.as_mut_ptr().cast(),
            width,
            height,
            8,
            width * 4,
            Some(&srgb),
            info,
        );
        context.map(|context| {
            CGContext::set_interpolation_quality(Some(&context), CGInterpolationQuality::None);
            CGContext::set_blend_mode(Some(&context), CGBlendMode::Copy);
            let rect = CGRect::new(
                CGPoint::new(0.0, 0.0),
                CGSize::new(width as f64, height as f64),
            );
            CGContext::draw_image(Some(&context), rect, Some(image));
        })
    };
    drawn?;

    let alpha = CGImage::alpha_info(Some(image));
    let opaque = [
        CGImageAlphaInfo::None,
        CGImageAlphaInfo::NoneSkipFirst,
        CGImageAlphaInfo::NoneSkipLast,
    ];
    if !opaque.contains(&alpha) {
        unpremultiply(&mut rgba);
    }
    Some(PixelImage {
        size: Size { width, height },
        rgba,
    })
}

fn unpremultiply(rgba: &mut [u8]) {
    for pixel in rgba.as_chunks_mut::<4>().0 {
        let alpha = u32::from(pixel[3]);
        if alpha == 0 || alpha == 255 {
            continue;
        }
        for channel in &mut pixel[..3] {
            *channel = ((u32::from(*channel) * 255 + alpha / 2) / alpha).min(255) as u8;
        }
    }
}

/// Applies an EXIF orientation, moving pixels without resampling them.
fn upright(stored: PixelImage, orientation: Orientation) -> PixelImage {
    if orientation == Orientation::UPRIGHT {
        return stored;
    }
    let size = orientation.seen(stored.size);
    let mut rgba = vec![0u8; stored.rgba.len()];
    for y in 0..size.height {
        for x in 0..size.width {
            let (sx, sy) = orientation.stored_at(x, y, stored.size);
            let from = (sy * stored.size.width + sx) * 4;
            let to = (y * size.width + x) * 4;
            rgba[to..to + 4].copy_from_slice(&stored.rgba[from..from + 4]);
        }
    }
    PixelImage { size, rgba }
}
