//! Images made for the tests, and what a messaging app does to an image in transit: what
//! hide-macos's tests/support does with ImageIO, here in Rust. The JPEG are written by the `image`
//! crate, a dependency of the tests alone (#25, «A recompressão usa um codificador JPEG em Rust»).
#![allow(dead_code)]

use std::fs;
use std::path::PathBuf;

use hide_core::{Hide, ImageDecoder};
use hide_pc::PcDecoder;
use image::codecs::jpeg::JpegEncoder;
use image::imageops::{self, FilterType};
use image::{ExtendedColorType, RgbImage};
use serde_json::Value;

pub fn hide() -> Hide {
    Hide::new(PcDecoder)
}

/// The test images of HIDE para Mac, which HIDE para Windows and HIDE para Linux share.
pub fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../hide-macos/tests/fixtures")
}

/// A test image, as `folder/name`.
pub fn fixture(name: &str) -> Vec<u8> {
    let path = fixtures().join(name);
    fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The index of the HIDE web's images: what each gives each reader, and the space of a cover of
/// each one's size.
pub fn web_index() -> Value {
    serde_json::from_slice(&fixture("web/index.json")).expect("index.json is JSON")
}

/// Something like a photo, as hide-macos's tests make it: smooth colour along the diagonal, with
/// soft shapes over it. Opaque, 8-bit RGBA.
pub fn photo_pixels(width: usize, height: usize) -> Vec<u8> {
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
    rgba
}

/// The photo as a PNG.
pub fn png_photo(width: usize, height: usize) -> Vec<u8> {
    png(width, height, &photo_pixels(width, height))
}

/// The photo as a JPEG of quality 90.
pub fn jpeg_photo(width: usize, height: usize) -> Vec<u8> {
    jpeg(&rgb(&photo_pixels(width, height)), width, height, 90)
}

/// A PNG of exactly these pixels, 8-bit RGBA with straight alpha.
pub fn png(width: usize, height: usize, rgba: &[u8]) -> Vec<u8> {
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(rgba).unwrap();
    writer.finish().unwrap();
    file
}

fn rgb(rgba: &[u8]) -> Vec<u8> {
    rgba.as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| [p[0], p[1], p[2]])
        .collect()
}

fn jpeg(rgb: &[u8], width: usize, height: usize, quality: u8) -> Vec<u8> {
    let mut file = Vec::new();
    JpegEncoder::new_with_quality(&mut file, quality)
        .encode(rgb, width as u32, height as u32, ExtendedColorType::Rgb8)
        .unwrap();
    file
}

/// The image re-encoded as a JPEG of `quality` (1 to 100), as a messaging app does, at the same
/// size unless `scale` says otherwise.
pub fn through_jpeg(file: &[u8], quality: u8, scale: f64) -> Vec<u8> {
    let image = PcDecoder.decode(file, None).expect("it opens");
    let (width, height) = (image.size.width, image.size.height);
    let mut pixels = rgb(&image.rgba);
    let (mut w, mut h) = (width, height);
    if scale != 1.0 {
        let buffer = RgbImage::from_raw(width as u32, height as u32, pixels).unwrap();
        (w, h) = (
            (width as f64 * scale) as usize,
            (height as f64 * scale) as usize,
        );
        pixels = imageops::resize(&buffer, w as u32, h as u32, FilterType::CatmullRom).into_raw();
    }
    jpeg(&pixels, w, h, quality)
}

/// What a PNG says.
pub struct Png {
    pub width: usize,
    pub height: usize,
    /// IHDR's bit depth, colour type, compression, filter and interlace.
    pub header: [u8; 5],
    /// The type of every chunk, in order.
    pub chunks: Vec<String>,
    /// The pixels as stored, for an 8-bit RGBA PNG.
    pub rgba: Vec<u8>,
}

/// Reads a PNG's chunks by the PNG specification, and its pixels as stored, with no conversion.
pub fn read_png(file: &[u8]) -> Png {
    assert_eq!(&file[..8], b"\x89PNG\r\n\x1a\n", "a PNG signature");
    let (mut at, mut header, mut chunks) = (8, [0u8; 5], Vec::new());
    while at < file.len() {
        let length = u32::from_be_bytes(file[at..at + 4].try_into().unwrap()) as usize;
        let kind = String::from_utf8_lossy(&file[at + 4..at + 8]).into_owned();
        if kind == "IHDR" {
            header.copy_from_slice(&file[at + 16..at + 21]);
        }
        chunks.push(kind);
        at += length + 12;
    }
    let decoder = png::Decoder::new(std::io::Cursor::new(file));
    let mut reader = decoder.read_info().unwrap();
    let mut rgba = vec![0; reader.output_buffer_size().unwrap()];
    let frame = reader.next_frame(&mut rgba).unwrap();
    rgba.truncate(frame.buffer_size());
    Png {
        width: frame.width as usize,
        height: frame.height as usize,
        header,
        chunks,
        rgba,
    }
}

/// Text of exactly `length` bytes of UTF-8, padded with ASCII digits.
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
