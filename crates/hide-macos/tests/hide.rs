//! Ocultar an open message through the engine's public API, with the ImageIO decoder (issue #1,
//! seam A): what is hidden is what is extracted. The covers are made here, in memory; the cases
//! are HideTests.swift's, from HIDE para iPhone e iPad.

mod support;

use std::fs;
use std::path::PathBuf;

use hide_core::{ExtractedMessage, Hide, HideError, Kind, Size};
use hide_macos::ImageIODecoder;
use serde_json::Value;
use support::{Format, photo, read_png, text_of_bytes, through_jpeg};

const MESSAGE: &str = "Só para ver — ação, coração 🌿\nsegunda linha";

fn hide() -> Hide {
    Hide::new(ImageIODecoder)
}

fn fixture(name: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/web")
        .join(name);
    fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn fixture_index() -> Value {
    serde_json::from_slice(&fixture("index.json")).expect("index.json is JSON")
}

fn png_photo(width: usize, height: usize) -> Vec<u8> {
    photo(width, height, Format::Png).expect("ImageIO writes PNG")
}

#[test]
fn what_is_hidden_is_what_is_extracted() {
    for (width, height) in [(640, 480), (333, 251), (800, 600), (256, 200)] {
        let cover = hide().cover(&png_photo(width, height)).unwrap();
        let hidden = hide().hide(MESSAGE, &cover).unwrap();
        assert_eq!(
            hide().extract(&hidden.png),
            Ok(ExtractedMessage {
                text: MESSAGE.into(),
                kind: Kind::Open,
                sender_code: None,
            }),
            "{width} × {height}"
        );
        assert_eq!(hidden.size, Size { width, height });
        assert_eq!(hidden.text_bytes, MESSAGE.len());
        assert!(!cover.is_reduced());
    }
}

#[test]
fn a_cover_whose_longest_side_is_above_1280_px_is_reduced_keeping_its_proportions() {
    for (width, height, final_width, final_height) in [
        (2000, 1500, 1280, 960),
        (600, 1600, 480, 1280),
        (1281, 100, 1280, 100),
        (1280, 1280, 1280, 1280),
    ] {
        let cover = hide().cover(&png_photo(width, height)).unwrap();
        let name = format!("{width} × {height}");
        assert_eq!(cover.original_size(), Size { width, height }, "{name}");
        assert_eq!(
            cover.size(),
            Size {
                width: final_width,
                height: final_height
            },
            "{name}"
        );
        assert_eq!(cover.is_reduced(), width != final_width, "{name}");
        let hidden = hide().hide(MESSAGE, &cover).unwrap();
        assert_eq!(hidden.size, cover.size(), "{name}");
        assert_eq!(hide().extract(&hidden.png).unwrap().text, MESSAGE, "{name}");
    }
}

#[test]
fn the_space_is_one_bit_per_8_by_8_block_of_the_final_image_less_the_headers() {
    // 1280 × 960 is 160 × 120 blocks: 2400 bytes, less 22.
    for (width, height, capacity) in [
        (2000, 1500, 2378),
        (640, 480, 578),
        (333, 251, 136),
        (40, 40, 0),
    ] {
        let cover = hide().cover(&png_photo(width, height)).unwrap();
        assert_eq!(cover.open_capacity(), capacity, "{width} × {height}");
    }
}

/// The index of the HIDE web's images gives the space of a cover of each one's size; the images
/// themselves, opened as covers, must have it.
#[test]
fn the_space_is_what_the_web_counts_for_the_same_size() {
    let index = fixture_index();
    let images = index["images"].as_object().unwrap();
    assert_eq!(images.len(), 11);
    for (name, expected) in images {
        let cover = hide().cover(&fixture(name)).unwrap();
        let size = Size {
            width: expected["width"].as_u64().unwrap() as usize,
            height: expected["height"].as_u64().unwrap() as usize,
        };
        assert_eq!(cover.size(), size, "{name}");
        assert_eq!(
            cover.open_capacity() as u64,
            expected["openCapacity"].as_u64().unwrap(),
            "{name}"
        );
    }
}

#[test]
fn a_message_that_fills_the_space_fits_and_one_byte_more_does_not() {
    let cover = hide().cover(&png_photo(333, 251)).unwrap();
    let full = text_of_bytes(cover.open_capacity());
    let hidden = hide().hide(&full, &cover).unwrap();
    assert_eq!(hide().extract(&hidden.png).unwrap().text, full);
    let over = full + "a";
    assert_eq!(
        hide().hide(&over, &cover).unwrap_err(),
        HideError::CapacityExceeded
    );
    assert_eq!(HideError::CapacityExceeded.code(), "CAPACITY_EXCEEDED");
}

#[test]
fn an_empty_message_is_not_hidden() {
    let cover = hide().cover(&png_photo(640, 480)).unwrap();
    let error = hide().hide("", &cover).unwrap_err();
    assert_eq!(error.code(), "EMPTY_MESSAGE");
}

#[test]
fn a_cover_may_be_in_any_format_the_system_opens() {
    for format in [Format::Jpeg, Format::Tiff, Format::Heic] {
        let Some(file) = photo(800, 600, format) else {
            // Not every Mac has a HEIC encoder; every one has the decoder.
            eprintln!("this Mac does not write {format:?}");
            continue;
        };
        let cover = hide().cover(&file).unwrap();
        assert_eq!(
            cover.size(),
            Size {
                width: 800,
                height: 600
            },
            "{format:?}"
        );
        let hidden = hide().hide(MESSAGE, &cover).unwrap();
        assert_eq!(
            hide().extract(&hidden.png).unwrap().text,
            MESSAGE,
            "{format:?}"
        );
    }
}

#[test]
fn a_photo_of_24_megapixels_is_a_cover() {
    let file = photo(6000, 4000, Format::Jpeg).unwrap();
    let cover = hide().cover(&file).unwrap();
    assert_eq!(
        cover.original_size(),
        Size {
            width: 6000,
            height: 4000
        }
    );
    assert_eq!(
        cover.size(),
        Size {
            width: 1280,
            height: 853
        }
    );
    let hidden = hide().hide(MESSAGE, &cover).unwrap();
    assert_eq!(hide().extract(&hidden.png).unwrap().text, MESSAGE);
}

#[test]
fn a_file_that_is_not_an_image_is_not_a_cover() {
    for file in ["isto não é uma imagem".as_bytes(), b""] {
        let error = hide().cover(file).unwrap_err();
        assert_eq!(error.code(), "INVALID_IMAGE");
    }
}

#[test]
fn a_cover_above_64_mb_is_too_large() {
    let mut file = png_photo(640, 480);
    file.resize(64 * 1024 * 1024 + 1, 0);
    let error = hide().cover(&file).unwrap_err();
    assert_eq!(error.code(), "IMAGE_TOO_LARGE");
}

/// The PNG written keeps every alpha, adds nothing about colour, and leaves the blocks that carry
/// no bit exactly as they were.
#[test]
fn the_png_written_keeps_the_alpha_and_the_blocks_that_carry_nothing() {
    let (width, height) = (256, 160);
    let mut rgba = vec![0u8; width * height * 4];
    for y in 0..height {
        for x in 0..width {
            let at = (y * width + x) * 4;
            rgba[at] = ((x * 5 + y) % 256) as u8;
            rgba[at + 1] = ((x + y * 3) % 256) as u8;
            rgba[at + 2] = ((x * y) % 256) as u8;
            rgba[at + 3] = ((x * 7 + y * 11) % 256) as u8;
        }
    }
    let short = "ação";
    let cover = hide().cover(&support::png(width, height, &rgba)).unwrap();
    let hidden = hide().hide(short, &cover).unwrap();

    let written = read_png(&hidden.png);
    assert_eq!((written.width, written.height), (width, height));
    assert_eq!(
        written.header,
        [8, 6, 0, 0, 0],
        "8-bit RGBA, not interlaced"
    );
    assert!(
        written
            .chunks
            .iter()
            .all(|c| c == "IHDR" || c == "IDAT" || c == "IEND"),
        "nothing about colour: {:?}",
        written.chunks
    );
    // 9 + 13 bytes of headers and the text, one bit per block, in reading order.
    let carrying = (22 + short.len()) * 8;
    let per_row = width / 8;
    for y in 0..height {
        for x in 0..width {
            let at = (y * width + x) * 4;
            assert_eq!(written.rgba[at + 3], rgba[at + 3], "alpha at {x}, {y}");
            if (y / 8) * per_row + x / 8 >= carrying {
                assert_eq!(
                    written.rgba[at..at + 3],
                    rgba[at..at + 3],
                    "pixel at {x}, {y}"
                );
            }
        }
    }
    assert_eq!(hide().extract(&hidden.png).unwrap().text, short);
}

fn hidden_in_a_photo() -> Vec<u8> {
    let cover = hide().cover(&png_photo(1600, 1200)).unwrap();
    hide().hide(MESSAGE, &cover).unwrap().png
}

#[test]
fn the_message_survives_jpeg_at_the_same_size() {
    let png = hidden_in_a_photo();
    for quality in [0.5, 0.75, 0.9] {
        let jpeg = through_jpeg(&png, quality, 1.0);
        assert_eq!(
            hide().extract(&jpeg).map(|m| m.text),
            Ok(MESSAGE.into()),
            "quality {quality}"
        );
    }
}

#[test]
fn the_message_survives_being_forwarded_recompressed_twice() {
    let png = hidden_in_a_photo();
    let forwarded = through_jpeg(&through_jpeg(&png, 0.75, 1.0), 0.6, 1.0);
    assert_eq!(hide().extract(&forwarded).unwrap().text, MESSAGE);
}

#[test]
fn a_resized_image_gives_no_text() {
    let png = hidden_in_a_photo();
    let resized = through_jpeg(&png, 0.75, 0.5);
    assert!(hide().extract(&resized).is_err());
}
