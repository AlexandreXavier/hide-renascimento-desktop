//! The formats where HIDE para Windows and HIDE para Linux differ from the Mac (ADR-0007): a HEIC
//! is refused with an error of its own, which the interface explains, and a WebP opens as a cover.

mod support;

use hide_core::{ImageDecoder, Size};
use hide_pc::{CoverError, PcDecoder, cover};
use image_webp::{ColorType, WebPEncoder};
use support::{fixture, hide, photo_pixels};

const MESSAGE: &str = "Só para ver — ação, coração 🌿\nsegunda linha";

#[test]
fn a_heic_is_refused_with_its_own_error() {
    let heic = fixture("descodificador/foto.heic");
    let error = cover(&hide(), &heic).unwrap_err();
    assert_eq!(error, CoverError::Heic);
    assert_eq!(error.code(), "HEIC_UNSUPPORTED");
}

/// Extrair reads only PNG and JPEG, on the Mac as here: a HEIC is any other file.
#[test]
fn extrair_refuses_a_heic_as_it_does_on_the_mac() {
    let heic = fixture("descodificador/foto.heic");
    assert_eq!(
        hide().extract(&heic).unwrap_err().code(),
        "UNSUPPORTED_IMAGE"
    );
}

/// Anything else that does not open is the engine's error, as on the Mac.
#[test]
fn what_is_not_a_heic_gets_the_engines_error() {
    let error = cover(&hide(), b"isto n\xC3\xA3o \xC3\xA9 uma imagem").unwrap_err();
    assert_eq!(error.code(), "INVALID_IMAGE");
}

/// A lossless WebP of these pixels, written by image-webp, turned by EXIF `orientation` when given.
fn webp(width: usize, height: usize, rgba: &[u8], orientation: Option<u16>) -> Vec<u8> {
    let mut file = Vec::new();
    let mut encoder = WebPEncoder::new(&mut file);
    if let Some(value) = orientation {
        // A big-endian TIFF block with one entry: Orientation, a SHORT.
        let mut exif = b"MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01".to_vec();
        exif.extend_from_slice(&value.to_be_bytes());
        exif.extend_from_slice(&[0; 6]);
        encoder.set_exif_metadata(exif);
    }
    encoder
        .encode(rgba, width as u32, height as u32, ColorType::Rgba8)
        .unwrap();
    file
}

#[test]
fn a_webp_opens_as_a_cover_and_carries_a_message() {
    let (width, height) = (640, 480);
    let pixels = photo_pixels(width, height);
    let file = webp(width, height, &pixels, None);
    let decoded = PcDecoder.decode(&file, None).unwrap();
    assert_eq!(decoded.size, Size { width, height });
    assert!(decoded.rgba == pixels, "a lossless WebP gives its pixels");
    let opened = cover(&hide(), &file).unwrap();
    assert_eq!(opened.size(), Size { width, height });
    let hidden = hide().hide(MESSAGE, &opened).unwrap();
    assert_eq!(hide().extract(&hidden.png).unwrap().text, MESSAGE);
}

/// A WebP stored on its side with EXIF orientation 6 is seen upright, as a JPEG is.
#[test]
fn a_webp_is_turned_by_its_exif_orientation() {
    let (width, height) = (48, 32);
    let pixels = photo_pixels(width, height);
    let file = webp(width, height, &pixels, Some(6));
    let seen = Size {
        width: height,
        height: width,
    };
    assert_eq!(PcDecoder.size(&file), Some(seen));
    let decoded = PcDecoder.decode(&file, None).unwrap();
    assert_eq!(decoded.size, seen);
    // Orientation 6 turns the image a quarter clockwise: the stored bottom-left pixel is seen at
    // the top left, and the stored top-left one at the top right.
    let stored = |x: usize, y: usize| &pixels[(y * width + x) * 4..][..4];
    let at = |x: usize, y: usize| &decoded.rgba[(y * seen.width + x) * 4..][..4];
    assert_eq!(at(0, 0), stored(0, height - 1));
    assert_eq!(at(seen.width - 1, 0), stored(0, 0));
}

/// The test images' WebP, made on a Mac with cwebp: lossy, one of them with alpha.
#[test]
fn the_test_images_webp_open_as_covers() {
    for name in ["foto.webp", "transparente.webp"] {
        let file = fixture(&format!("descodificador/{name}"));
        let size = PcDecoder.size(&file).expect("its size is read");
        let opened = cover(&hide(), &file).unwrap();
        assert_eq!(opened.original_size(), size, "{name}");
        assert_eq!(opened.size(), size, "{name}");
    }
}

/// A WebP's alpha comes through as it is stored: transparente.webp has transparent and
/// translucent pixels, and the photo none.
#[test]
fn a_webp_keeps_its_alpha() {
    let alphas = |name: &str| -> Vec<u8> {
        let file = fixture(&format!("descodificador/{name}"));
        let image = PcDecoder.decode(&file, None).unwrap();
        assert_eq!(
            image.rgba.len(),
            image.size.width * image.size.height * 4,
            "{name}"
        );
        image
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .map(|pixel| pixel[3])
            .collect()
    };
    assert!(alphas("foto.webp").iter().all(|&a| a == 255));
    let transparent = alphas("transparente.webp");
    assert!(transparent.contains(&0));
    assert!(transparent.iter().any(|&a| a > 0 && a < 255));
}

#[test]
fn a_webp_cover_has_the_size_of_the_photo() {
    let file = fixture("descodificador/foto.webp");
    let jpeg = fixture("descodificador/foto.jpg");
    assert_eq!(PcDecoder.size(&file), PcDecoder.size(&jpeg));
    assert!(
        matches!(PcDecoder.size(&file), Some(Size { width, height }) if width > 0 && height > 0)
    );
}
