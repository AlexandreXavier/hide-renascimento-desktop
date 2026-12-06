//! The decoder of HIDE para Windows and HIDE para Linux gives the pixels ImageIO gives on the Mac
//! (#27, ADR-0007): the same PNG exactly, the same JPEG within a small difference per channel.
//!
//! ImageIO's pixels were written once, on a Mac, by hide-macos's tests/imageio_pixels.rs, next to
//! the test images they came from.

use std::fs;
use std::path::PathBuf;

use hide_core::{ImageDecoder, PixelImage, Size};
use hide_pc::PcDecoder;
use serde_json::Value;
use sha2::{Digest, Sha256};

/// The largest difference allowed in any channel of a JPEG, away from its sharp colour edges: the
/// decoders round the inverse DCT differently, and ColorSync and moxcms round colour differently.
const JPEG_TOLERANCE: u8 = 5;

/// Out of sRGB's gamut, the largest difference allowed away from the edges. A saturated colour of
/// Display P3 or Adobe RGB that sRGB cannot show comes out with a channel at or near 0 or 255, and
/// near 0 the sRGB curve is steep: a difference of one level in the decoded colour, before its
/// profile is converted, becomes up to a dozen. Only the test images with a profile have such
/// colours.
const OUT_OF_GAMUT_TOLERANCE: u8 = 16;

/// How close to 0 or 255 a channel is when the colour is out of sRGB's gamut.
const NEAR_THE_LIMIT: u8 = 12;

/// The largest difference allowed on average, over every channel of every pixel.
const MEAN_TOLERANCE: f64 = 1.0;

/// How far around a pixel its colour edge is looked for: the colour of a 4:2:0 JPEG is stored at
/// half the size, so one of its samples covers 2 × 2 pixels, and enlarging it blends in the next
/// sample too, which reaches 3 pixels away.
const EDGE_REACH: usize = 3;

/// A pixel is on a sharp colour edge when a channel of ImageIO's image changes by at least this
/// much within [`EDGE_REACH`] of it.
const SHARP_EDGE: u8 = 16;

/// How much the colour changes around a pixel in `rgba`: the largest range of any of its channels
/// within [`EDGE_REACH`] of it.
///
/// At a sharp colour edge the two decoders give colours far apart, by up to that whole change,
/// and the test accepts it there: in a JPEG whose colour is stored at half the size (4:2:0),
/// ImageIO enlarges it within each block of 16 × 16 pixels on its own, and zune-jpeg across the
/// blocks, so the colour of a pixel next to an edge comes from different sides of it. A colour
/// profile then carries the difference into every channel. Neither is wrong: the JPEG does not
/// say which. Everywhere else the difference stays within [`JPEG_TOLERANCE`].
fn edge(rgba: &[u8], size: Size, x: usize, y: usize) -> u8 {
    let rows = y.saturating_sub(EDGE_REACH)..(y + EDGE_REACH + 1).min(size.height);
    let columns = x.saturating_sub(EDGE_REACH)..(x + EDGE_REACH + 1).min(size.width);
    (0..3)
        .map(|c| {
            let (mut low, mut high) = (u8::MAX, u8::MIN);
            for ny in rows.clone() {
                for nx in columns.clone() {
                    let value = rgba[(ny * size.width + nx) * 4 + c];
                    low = low.min(value);
                    high = high.max(value);
                }
            }
            high - low
        })
        .max()
        .unwrap()
}

/// Whether a colour has a channel at or near 0 or 255: outside sRGB's gamut, clipped.
fn out_of_gamut(pixel: &[u8]) -> bool {
    pixel[..3]
        .iter()
        .any(|&v| v <= NEAR_THE_LIMIT || v >= u8::MAX - NEAR_THE_LIMIT)
}

/// The largest difference the test accepts at a pixel, from ImageIO's image and ours.
fn allowed(mac: &[u8], ours: &[u8], size: Size, x: usize, y: usize) -> u8 {
    let at = (y * size.width + x) * 4;
    let change = edge(mac, size, x, y);
    if change >= SHARP_EDGE {
        // Never further than the colours around the pixel reach.
        change.saturating_add(JPEG_TOLERANCE)
    } else if out_of_gamut(&mac[at..at + 4]) || out_of_gamut(&ours[at..at + 4]) {
        OUT_OF_GAMUT_TOLERANCE
    } else {
        JPEG_TOLERANCE
    }
}

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../hide-macos/tests/fixtures")
}

fn index() -> Value {
    let path = fixtures().join("imageio/index.json");
    serde_json::from_slice(&fs::read(&path).unwrap()).unwrap()
}

/// Every test image, with what ImageIO gives for it.
fn images() -> Vec<(String, Value)> {
    let index = index();
    let images = index["images"].as_object().unwrap();
    images.iter().map(|(k, v)| (k.clone(), v.clone())).collect()
}

fn decoded(image: &str) -> PixelImage {
    let file = fs::read(fixtures().join(image)).unwrap();
    PcDecoder
        .decode(&file, None)
        .unwrap_or_else(|| panic!("{image} does not open"))
}

fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The pixels ImageIO gave, kept as an 8-bit RGBA PNG.
fn imageio(expected: &Value) -> Vec<u8> {
    let file = fixtures()
        .join("imageio")
        .join(expected["pixels"].as_str().unwrap());
    let decoder = png::Decoder::new(std::io::Cursor::new(fs::read(file).unwrap()));
    let mut reader = decoder.read_info().unwrap();
    let mut rgba = vec![0; reader.output_buffer_size().unwrap()];
    reader.next_frame(&mut rgba).unwrap();
    rgba
}

fn size(expected: &Value) -> Size {
    Size {
        width: expected["width"].as_u64().unwrap() as usize,
        height: expected["height"].as_u64().unwrap() as usize,
    }
}

/// Where two images first differ, to read in a failure.
fn first_difference(got: &[u8], expected: &[u8], width: usize) -> String {
    let at = got.iter().zip(expected).position(|(a, b)| a != b).unwrap();
    let pixel = at / 4;
    let range = pixel * 4..pixel * 4 + 4;
    format!(
        "at {}, {}: {:?}, ImageIO {:?}",
        pixel % width,
        pixel / width,
        &got[range.clone()],
        &expected[range]
    )
}

#[test]
fn there_are_test_images_of_every_kind() {
    let names: Vec<String> = images().into_iter().map(|(name, _)| name).collect();
    for kind in [
        "16-bits",
        "paleta",
        "entrelacada",
        "cinzento",
        "perfil-display-p3",
        "perfil-adobe-rgb",
        "orientacao",
        "progressiva",
    ] {
        assert!(
            names.iter().any(|name| name.contains(kind)),
            "no test image of {kind}"
        );
    }
}

#[test]
fn each_png_gives_exactly_the_pixels_of_the_mac() {
    let mut wrong = Vec::new();
    for (image, expected) in images().into_iter().filter(|(n, _)| n.ends_with(".png")) {
        let got = decoded(&image);
        if got.size != size(&expected) {
            wrong.push(format!("{image}: {:?}", got.size));
        } else if sha256(&got.rgba) != expected["sha256"] {
            let detail = match expected["pixels"].as_str() {
                Some(_) => first_difference(&got.rgba, &imageio(&expected), got.size.width),
                None => String::from("other pixels"),
            };
            wrong.push(format!("{image}: {detail}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn each_jpeg_gives_the_pixels_of_the_mac_within_a_small_difference() {
    let mut wrong = Vec::new();
    for (image, expected) in images().into_iter().filter(|(n, _)| n.ends_with(".jpg")) {
        let got = decoded(&image);
        if got.size != size(&expected) {
            wrong.push(format!("{image}: {:?}", got.size));
            continue;
        }
        let mac = imageio(&expected);
        let Size { width, height } = got.size;
        let mut total = 0u64;
        let mut worst: Option<(u8, usize, usize)> = None;
        for y in 0..height {
            for x in 0..width {
                let at = (y * width + x) * 4;
                let difference = (0..4)
                    .map(|c| got.rgba[at + c].abs_diff(mac[at + c]))
                    .max()
                    .unwrap();
                total += (0..4)
                    .map(|c| u64::from(got.rgba[at + c].abs_diff(mac[at + c])))
                    .sum::<u64>();
                let excess = difference.saturating_sub(allowed(&mac, &got.rgba, got.size, x, y));
                if excess > worst.map_or(0, |w| w.0) {
                    worst = Some((excess, x, y));
                }
            }
        }
        let mean = total as f64 / mac.len() as f64;
        if mean > MEAN_TOLERANCE {
            wrong.push(format!("{image}: {mean:.3} on average"));
        }
        if let Some((excess, x, y)) = worst {
            let at = (y * width + x) * 4;
            wrong.push(format!(
                "{image}: {excess} too far at {x}, {y}: {:?}, ImageIO {:?}",
                &got.rgba[at..at + 4],
                &mac[at..at + 4]
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The size comes from the header alone, as it is seen, and is the size of the pixels.
#[test]
fn the_size_is_the_size_seen() {
    for (image, expected) in images() {
        let file = fs::read(fixtures().join(&image)).unwrap();
        assert_eq!(PcDecoder.size(&file), Some(size(&expected)), "{image}");
    }
}
