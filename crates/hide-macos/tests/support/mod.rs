//! Images made for the tests, and what a messaging app does to an image in transit: what
//! TestImages.swift does for HIDE para iPhone e iPad, with ImageIO (issue #1, «JPEG nos testes»).
//!
//! The PNG with straight alpha is written and read here by hand, so that nothing on the way
//! premultiplies it: the alpha test needs the stored values on both sides.
#![allow(dead_code)]

use objc2_core_foundation::{
    CFDictionary, CFMutableData, CFNumber, CFRetained, CFString, CFType, CGPoint, CGRect, CGSize,
};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGBitmapContextCreateImage, CGColorSpace, CGContext, CGImage,
    CGImageAlphaInfo, CGImageByteOrderInfo, CGInterpolationQuality, kCGColorSpaceSRGB,
};
use objc2_image_io::{
    CGImageDestination, CGImageSource, kCGImageDestinationLossyCompressionQuality,
};

/// A file format ImageIO writes, by its uniform type identifier.
#[derive(Clone, Copy, Debug)]
pub enum Format {
    Png,
    Jpeg,
    Tiff,
    Heic,
}

impl Format {
    fn identifier(self) -> &'static str {
        match self {
            Format::Png => "public.png",
            Format::Jpeg => "public.jpeg",
            Format::Tiff => "public.tiff",
            Format::Heic => "public.heic",
        }
    }
}

/// Something like a photo: smooth colour along the diagonal, with soft shapes over it. Opaque.
/// `None` only when this Mac has no encoder for `format` (HEIC on some Macs).
pub fn photo(width: usize, height: usize, format: Format) -> Option<Vec<u8>> {
    let mut rgba = vec![255u8; width * height * 4];
    let stops = [
        (0.0, [0.45, 0.62, 0.80]),
        (0.55, [0.85, 0.70, 0.45]),
        (1.0, [0.30, 0.45, 0.35]),
    ];
    for y in 0..height {
        for x in 0..width {
            let t = (x as f64 / width as f64 + y as f64 / height as f64) / 2.0;
            let (from, to) = if t < stops[1].0 {
                (stops[0], stops[1])
            } else {
                (stops[1], stops[2])
            };
            let f = (t - from.0) / (to.0 - from.0);
            let at = (y * width + x) * 4;
            for c in 0..3 {
                let v = from.1[c] + (to.1[c] - from.1[c]) * f;
                rgba[at + c] = (v * 255.0).round() as u8;
            }
        }
    }
    let shortest = width.min(height) as f64;
    for index in 0..9 {
        let radius = shortest * (0.18 + 0.05 * (index % 4) as f64) / 2.0;
        let cx = width as f64 * ((index * 37) % 100) as f64 / 100.0;
        let cy = height as f64 * ((index * 61) % 100) as f64 / 100.0;
        let colour = [0.2 + 0.08 * index as f64, 0.75 - 0.06 * index as f64, 0.5];
        let alpha = 0.35;
        let (x0, x1) = (
            (cx - radius).max(0.0) as usize,
            ((cx + radius).ceil() as usize).min(width),
        );
        let (y0, y1) = (
            (cy - radius).max(0.0) as usize,
            ((cy + radius).ceil() as usize).min(height),
        );
        for y in y0..y1 {
            for x in x0..x1 {
                let (dx, dy) = (x as f64 + 0.5 - cx, y as f64 + 0.5 - cy);
                if dx * dx + dy * dy > radius * radius {
                    continue;
                }
                let at = (y * width + x) * 4;
                for c in 0..3 {
                    let under = f64::from(rgba[at + c]);
                    rgba[at + c] =
                        (under * (1.0 - alpha) + colour[c] * 255.0 * alpha).round() as u8;
                }
            }
        }
    }
    let image = cg_image(&mut rgba, width, height);
    encoded(&image, format, 0.9)
}

/// The image as another file of `format`, at the same size. `None` when this Mac has no encoder
/// for it.
pub fn reencoded(file: &[u8], format: Format) -> Option<Vec<u8>> {
    let data = objc2_core_foundation::CFData::from_bytes(file);
    // SAFETY: no options dictionary.
    let source = unsafe { CGImageSource::with_data(&data, None) }.expect("ImageIO opens it");
    // SAFETY: no options dictionary.
    let image = unsafe { source.image_at_index(0, None) }.expect("ImageIO decodes it");
    encoded(&image, format, 0.9)
}

/// The image re-encoded as a JPEG by ImageIO, at the same size unless `scale` says otherwise.
pub fn through_jpeg(file: &[u8], quality: f64, scale: f64) -> Vec<u8> {
    let data = objc2_core_foundation::CFData::from_bytes(file);
    // SAFETY: no options dictionary.
    let source = unsafe { CGImageSource::with_data(&data, None) }.expect("ImageIO opens it");
    // SAFETY: no options dictionary.
    let mut image = unsafe { source.image_at_index(0, None) }.expect("ImageIO decodes it");
    if scale != 1.0 {
        let width = (CGImage::width(Some(&image)) as f64 * scale) as usize;
        let height = (CGImage::height(Some(&image)) as f64 * scale) as usize;
        let mut rgba = vec![0u8; width * height * 4];
        let context = context(&mut rgba, width, height);
        CGContext::set_interpolation_quality(Some(&context), CGInterpolationQuality::High);
        let rect = CGRect::new(
            CGPoint::new(0.0, 0.0),
            CGSize::new(width as f64, height as f64),
        );
        CGContext::draw_image(Some(&context), rect, Some(&image));
        image = CGBitmapContextCreateImage(Some(&context)).expect("the context gives an image");
    }
    encoded(&image, Format::Jpeg, quality).expect("ImageIO writes JPEG")
}

fn context(rgba: &mut [u8], width: usize, height: usize) -> CFRetained<CGContext> {
    // SAFETY: a constant name of a colour space.
    let srgb = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB })).unwrap();
    let info = CGImageAlphaInfo::NoneSkipLast.0 | CGImageByteOrderInfo::Order32Big.0;
    // SAFETY: `rgba` holds `height` rows of `width * 4` bytes and outlives every use of the
    // context, which the callers drop before it.
    unsafe {
        CGBitmapContextCreate(
            rgba.as_mut_ptr().cast(),
            width,
            height,
            8,
            width * 4,
            Some(&srgb),
            info,
        )
    }
    .expect("a bitmap context")
}

/// An opaque RGBA buffer as a CGImage, which copies the pixels.
fn cg_image(rgba: &mut [u8], width: usize, height: usize) -> CFRetained<CGImage> {
    let context = context(rgba, width, height);
    CGBitmapContextCreateImage(Some(&context)).expect("the context gives an image")
}

fn encoded(image: &CGImage, format: Format, quality: f64) -> Option<Vec<u8>> {
    let data = CFMutableData::new(None, 0).unwrap();
    let kind = CFString::from_str(format.identifier());
    // SAFETY: no options dictionary.
    let destination = unsafe { CGImageDestination::with_data(&data, &kind, 1, None) }?;
    let quality = CFNumber::new_f64(quality);
    // SAFETY: ImageIO's constant key.
    let keys: [&CFString; 1] = [unsafe { kCGImageDestinationLossyCompressionQuality }];
    let values: [&CFType; 1] = [quality.as_ref()];
    let options = CFDictionary::from_slices(&keys, &values);
    // SAFETY: the option is the CFString key and the CFNumber ImageIO documents for it.
    unsafe {
        destination.add_image(image, Some(options.as_opaque()));
        if !destination.finalize() {
            return None;
        }
    }
    Some(data.to_vec())
}

/// A PNG of exactly these pixels, 8-bit RGBA with straight alpha, by the PNG specification.
pub fn png(width: usize, height: usize, rgba: &[u8]) -> Vec<u8> {
    let mut rows = Vec::with_capacity((width * 4 + 1) * height);
    for row in rgba.chunks(width * 4) {
        rows.push(0);
        rows.extend_from_slice(row);
    }
    let chunk = |kind: &[u8], body: &[u8]| {
        let mut out = (body.len() as u32).to_be_bytes().to_vec();
        let start = out.len();
        out.extend_from_slice(kind);
        out.extend_from_slice(body);
        let crc = crc32fast::hash(&out[start..]);
        out.extend_from_slice(&crc.to_be_bytes());
        out
    };
    let mut header = (width as u32).to_be_bytes().to_vec();
    header.extend_from_slice(&(height as u32).to_be_bytes());
    header.extend_from_slice(&[8, 6, 0, 0, 0]);
    let mut file = vec![137, 80, 78, 71, 13, 10, 26, 10];
    file.extend(chunk(b"IHDR", &header));
    file.extend(chunk(
        b"IDAT",
        &miniz_oxide::deflate::compress_to_vec_zlib(&rows, 6),
    ));
    file.extend(chunk(b"IEND", &[]));
    file
}

/// What a PNG says, read by the PNG specification.
pub struct Png {
    pub width: usize,
    pub height: usize,
    /// IHDR's bit depth, colour type, compression, filter and interlace.
    pub header: [u8; 5],
    /// The type of every chunk, in order.
    pub chunks: Vec<String>,
    /// The pixels, for an 8-bit RGBA PNG.
    pub rgba: Vec<u8>,
}

/// Reads an 8-bit RGBA, non-interlaced PNG, with any of the five filters.
pub fn read_png(file: &[u8]) -> Png {
    assert_eq!(
        &file[..8],
        &[137, 80, 78, 71, 13, 10, 26, 10],
        "a PNG signature"
    );
    let mut at = 8;
    let (mut width, mut height, mut header) = (0, 0, [0u8; 5]);
    let mut chunks = Vec::new();
    let mut compressed = Vec::new();
    while at < file.len() {
        let length = u32::from_be_bytes(file[at..at + 4].try_into().unwrap()) as usize;
        let kind = String::from_utf8_lossy(&file[at + 4..at + 8]).into_owned();
        let body = &file[at + 8..at + 8 + length];
        let crc = u32::from_be_bytes(file[at + 8 + length..at + 12 + length].try_into().unwrap());
        assert_eq!(
            crc32fast::hash(&file[at + 4..at + 8 + length]),
            crc,
            "{kind} CRC"
        );
        match kind.as_str() {
            "IHDR" => {
                width = u32::from_be_bytes(body[0..4].try_into().unwrap()) as usize;
                height = u32::from_be_bytes(body[4..8].try_into().unwrap()) as usize;
                header.copy_from_slice(&body[8..13]);
            }
            "IDAT" => compressed.extend_from_slice(body),
            _ => {}
        }
        chunks.push(kind);
        at += length + 12;
    }
    let mut rgba = Vec::new();
    if header == [8, 6, 0, 0, 0] {
        let rows = miniz_oxide::inflate::decompress_to_vec_zlib(&compressed).expect("zlib");
        let stride = width * 4;
        assert_eq!(rows.len(), (stride + 1) * height);
        rgba = vec![0u8; stride * height];
        for y in 0..height {
            let filter = rows[y * (stride + 1)];
            for x in 0..stride {
                let raw = rows[y * (stride + 1) + 1 + x];
                let a = if x >= 4 { rgba[y * stride + x - 4] } else { 0 };
                let b = if y > 0 { rgba[(y - 1) * stride + x] } else { 0 };
                let c = if x >= 4 && y > 0 {
                    rgba[(y - 1) * stride + x - 4]
                } else {
                    0
                };
                let predicted = match filter {
                    0 => 0,
                    1 => a,
                    2 => b,
                    3 => ((u16::from(a) + u16::from(b)) / 2) as u8,
                    4 => {
                        let p = i16::from(a) + i16::from(b) - i16::from(c);
                        let (pa, pb, pc) = (
                            (p - i16::from(a)).abs(),
                            (p - i16::from(b)).abs(),
                            (p - i16::from(c)).abs(),
                        );
                        if pa <= pb && pa <= pc {
                            a
                        } else if pb <= pc {
                            b
                        } else {
                            c
                        }
                    }
                    other => panic!("filter {other}"),
                };
                rgba[y * stride + x] = raw.wrapping_add(predicted);
            }
        }
    }
    Png {
        width,
        height,
        header,
        chunks,
        rgba,
    }
}

/// `start`, padded with ASCII digits to exactly `length` bytes of UTF-8.
pub fn text_of_bytes(length: usize) -> String {
    let mut text = String::from("Capacidade cheia — ação 🌿 ");
    for digit in (0..10).cycle() {
        if text.len() >= length {
            break;
        }
        text.push(char::from(b'0' + digit));
    }
    assert_eq!(text.len(), length);
    text
}
