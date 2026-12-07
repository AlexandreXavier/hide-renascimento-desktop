//! The engine's image decoder on Windows and Linux: JPEG, PNG and WebP, decoded in Rust the same on
//! both systems (ADR-0007), and turned into what ImageIO gives on the Mac (`hide-macos`'s
//! `ImageIODecoder`): 8-bit RGBA in sRGB, alpha not premultiplied, upright by the EXIF orientation.

use std::io::Cursor;

use hide_core::{ImageDecoder, PixelImage, Size};

use crate::colour;
use crate::orientation::Orientation;

/// The decoder of HIDE para Windows and HIDE para Linux.
#[derive(Clone, Copy, Debug, Default)]
pub struct PcDecoder;

impl ImageDecoder for PcDecoder {
    fn size(&self, file: &[u8]) -> Option<Size> {
        let header = match Format::of(file)? {
            Format::Jpeg => jpeg_header(file)?,
            Format::Png => png_header(file)?,
            Format::Webp => webp_header(file)?,
        };
        Some(header.orientation.seen(header.stored))
    }

    fn decode(&self, file: &[u8], longest_side: Option<usize>) -> Option<PixelImage> {
        let decoded = match Format::of(file)? {
            Format::Jpeg => jpeg(file)?,
            Format::Png => png(file)?,
            Format::Webp => webp(file)?,
        };
        let image = decoded.orientation.upright(decoded.image);
        Some(match longest_side {
            Some(side) => reduced(image, side),
            None => image,
        })
    }
}

/// The formats a cover may come in on the PC. HEIC is not one of them (ADR-0007).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Format {
    Jpeg,
    Png,
    Webp,
}

impl Format {
    fn of(file: &[u8]) -> Option<Format> {
        if file.starts_with(&[0xFF, 0xD8, 0xFF]) {
            Some(Format::Jpeg)
        } else if file.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
            Some(Format::Png)
        } else if file.len() >= 12 && &file[0..4] == b"RIFF" && &file[8..12] == b"WEBP" {
            Some(Format::Webp)
        } else {
            None
        }
    }
}

/// What a file's header says.
struct Header {
    /// As stored, before the orientation.
    stored: Size,
    orientation: Orientation,
}

/// An image decoded, still as stored, in sRGB.
struct Decoded {
    image: PixelImage,
    orientation: Orientation,
}

// JPEG, with zune-jpeg.

fn jpeg_options() -> zune_core::options::DecoderOptions {
    // The engine's limits (128 million pixels for a cover) are checked before decoding; the
    // decoder's own default stops at 16384 px a side.
    zune_core::options::DecoderOptions::default()
        .set_max_width(1 << 17)
        .set_max_height(1 << 17)
        .set_strict_mode(false)
}

fn jpeg_header(file: &[u8]) -> Option<Header> {
    let mut decoder = zune_jpeg::JpegDecoder::new_with_options(
        zune_core::bytestream::ZCursor::new(file),
        jpeg_options(),
    );
    decoder.decode_headers().ok()?;
    let info = decoder.info()?;
    Some(Header {
        stored: Size {
            width: usize::from(info.width),
            height: usize::from(info.height),
        },
        orientation: Orientation::from_tiff(decoder.exif().map(Vec::as_slice)),
    })
}

fn jpeg(file: &[u8]) -> Option<Decoded> {
    use zune_core::colorspace::ColorSpace;

    let mut decoder = zune_jpeg::JpegDecoder::new_with_options(
        zune_core::bytestream::ZCursor::new(file),
        jpeg_options(),
    );
    decoder.decode_headers().ok()?;
    let grey = decoder.input_colorspace()? == ColorSpace::Luma;
    let out = if grey {
        ColorSpace::Luma
    } else {
        ColorSpace::RGB
    };
    decoder.set_options(jpeg_options().jpeg_set_out_colorspace(out));
    let header = jpeg_header(file)?;
    let samples = decoder.decode().ok()?;
    let icc = decoder.icc_profile();
    let Size { width, height } = header.stored;
    if samples.len() != width * height * if grey { 1 } else { 3 } {
        return None;
    }
    let rgba = if grey {
        colour::grey_to_srgb(&samples, icc.as_deref())
    } else {
        colour::rgb_to_srgb(&samples, icc.as_deref())
    };
    Some(Decoded {
        image: PixelImage {
            size: header.stored,
            rgba,
        },
        orientation: header.orientation,
    })
}

// PNG, with the png crate.

fn png_header(file: &[u8]) -> Option<Header> {
    let decoder = png::Decoder::new(Cursor::new(file));
    let reader = decoder.read_info().ok()?;
    let info = reader.info();
    Some(Header {
        stored: Size {
            width: info.width as usize,
            height: info.height as usize,
        },
        orientation: Orientation::from_tiff(info.exif_metadata.as_deref()),
    })
}

fn png(file: &[u8]) -> Option<Decoded> {
    let mut decoder = png::Decoder::new(Cursor::new(file));
    // A palette and tRNS become colours and alpha, and depths below 8 bits become 8; 16 bits stay
    // 16, to be rounded below as ImageIO rounds them.
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().ok()?;
    let mut buffer = vec![0; reader.output_buffer_size()?];
    let frame = reader.next_frame(&mut buffer).ok()?;
    buffer.truncate(frame.buffer_size());
    let (colour_type, depth) = reader.output_color_type();
    let info = reader.info();
    let stored = Size {
        width: info.width as usize,
        height: info.height as usize,
    };
    let orientation = Orientation::from_tiff(info.exif_metadata.as_deref());
    let samples: Vec<u8> = match depth {
        png::BitDepth::Sixteen => buffer
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| eight_bits(u16::from_be_bytes(*pair)))
            .collect(),
        png::BitDepth::Eight => buffer,
        _ => return None,
    };
    let channels = match colour_type {
        png::ColorType::Grayscale => 1,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        png::ColorType::Indexed => return None,
    };
    if samples.len() != stored.width * stored.height * channels {
        return None;
    }
    let mut rgba = Vec::with_capacity(stored.width * stored.height * 4);
    for pixel in samples.chunks_exact(channels) {
        rgba.extend_from_slice(&match channels {
            1 => [pixel[0], pixel[0], pixel[0], 255],
            2 => [pixel[0], pixel[0], pixel[0], pixel[1]],
            3 => [pixel[0], pixel[1], pixel[2], 255],
            _ => [pixel[0], pixel[1], pixel[2], pixel[3]],
        });
    }
    through_premultiplied(&mut rgba);
    Some(Decoded {
        image: PixelImage { size: stored, rgba },
        orientation,
    })
}

/// A 16-bit sample in 8 bits, rounded to the nearest.
fn eight_bits(sample: u16) -> u8 {
    ((u32::from(sample) * 255 + 32767) / 65535) as u8
}

// WebP, with image-webp. Only ever a cover: nothing is extracted from a WebP.

fn webp_header(file: &[u8]) -> Option<Header> {
    let mut decoder = image_webp::WebPDecoder::new(Cursor::new(file)).ok()?;
    let (width, height) = decoder.dimensions();
    let exif = decoder.exif_metadata().ok().flatten();
    Some(Header {
        stored: Size {
            width: width as usize,
            height: height as usize,
        },
        orientation: Orientation::from_tiff(exif.as_deref()),
    })
}

fn webp(file: &[u8]) -> Option<Decoded> {
    let header = webp_header(file)?;
    let mut decoder = image_webp::WebPDecoder::new(Cursor::new(file)).ok()?;
    let icc = decoder.icc_profile().ok().flatten();
    let mut samples = vec![0; decoder.output_buffer_size()?];
    decoder.read_image(&mut samples).ok()?;
    let mut rgba = if decoder.has_alpha() {
        colour::rgba_to_srgb(samples, icc.as_deref())
    } else {
        colour::rgb_to_srgb(&samples, icc.as_deref())
    };
    if rgba.len() != header.stored.width * header.stored.height * 4 {
        return None;
    }
    through_premultiplied(&mut rgba);
    Some(Decoded {
        image: PixelImage {
            size: header.stored,
            rgba,
        },
        orientation: header.orientation,
    })
}

/// What drawing into a premultiplied 8-bit context and back does to a translucent pixel, as on
/// the Mac: the colour is premultiplied by its alpha, rounded, and divided again.
fn through_premultiplied(rgba: &mut [u8]) {
    for pixel in rgba.as_chunks_mut::<4>().0 {
        let alpha = u32::from(pixel[3]);
        if alpha == 255 {
            continue;
        }
        for channel in &mut pixel[..3] {
            let premultiplied = (u32::from(*channel) * alpha + 127) / 255;
            // A transparent pixel has no colour left.
            *channel = (premultiplied * 255 + alpha / 2)
                .checked_div(alpha)
                .map_or(0, |value| value.min(255) as u8);
        }
    }
}

/// A cover whose longest side is at least twice `side`, averaged down by square blocks of pixels,
/// never below `side`: the engine then reduces it exactly. Smaller covers come back as they are.
/// The blocks on the right and bottom edges may be cut short; nothing is cropped.
fn reduced(image: PixelImage, side: usize) -> PixelImage {
    let source = image.size;
    let longest = source.width.max(source.height);
    let factor = longest.checked_div(side).unwrap_or(1);
    if factor < 2 {
        return image;
    }
    let size = Size {
        width: source.width.div_ceil(factor),
        height: source.height.div_ceil(factor),
    };
    let mut rgba = vec![0u8; size.width * size.height * 4];
    for y in 0..size.height {
        let rows = y * factor..((y + 1) * factor).min(source.height);
        for x in 0..size.width {
            let columns = x * factor..((x + 1) * factor).min(source.width);
            let block = (rows.len() * columns.len()) as u64;
            let mut sums = [0u64; 4];
            for sy in rows.clone() {
                for sx in columns.clone() {
                    let at = (sy * source.width + sx) * 4;
                    let alpha = u64::from(image.rgba[at + 3]);
                    for (sum, &value) in sums.iter_mut().zip(&image.rgba[at..at + 3]) {
                        *sum += u64::from(value) * alpha;
                    }
                    sums[3] += alpha;
                }
            }
            let at = (y * size.width + x) * 4;
            // A block with no alpha at all stays without colour.
            for c in 0..3 {
                rgba[at + c] = (sums[c] + sums[3] / 2)
                    .checked_div(sums[3])
                    .map_or(0, |value| value as u8);
            }
            rgba[at + 3] = ((sums[3] + block / 2) / block) as u8;
        }
    }
    PixelImage { size, rgba }
}
