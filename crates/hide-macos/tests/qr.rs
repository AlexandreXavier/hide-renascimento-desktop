//! The QR of another person's code, read in an image through the engine's public API with the
//! ImageIO decoder (issue #1, seam A): the iPhone reads it with the camera, which the Mac's app
//! does not use (ADR-0005), so it comes from a file, a drag, a paste or a screenshot.

mod support;

use std::fs;
use std::path::PathBuf;

use hide_core::{HideError, Identity, MemoryIdentityStorage, QrReader, qr_png};
use hide_macos::ImageIODecoder;
use support::{Format, png, read_png, reencoded, through_jpeg};

fn reader() -> QrReader {
    QrReader::new(ImageIODecoder)
}

fn fixture(name: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/web")
        .join(name);
    fs::read(path).unwrap()
}

/// The link of «O meu código» of a new identity.
fn new_link() -> String {
    Identity::link(
        &Identity::new(MemoryIdentityStorage::new())
            .create()
            .unwrap(),
    )
}

#[test]
fn the_qr_of_my_code_gives_the_link() {
    let link = new_link();
    let qr = qr_png(&link, 10).unwrap();

    assert_eq!(reader().code_in(&qr), Ok(link));
}

#[test]
fn an_image_with_no_qr_is_said_to_have_none() {
    let photo = fixture("sem-mensagem.png");

    assert_eq!(reader().code_in(&photo), Err(HideError::NoQrCode));
    assert_eq!(HideError::NoQrCode.code(), "NO_QR_CODE");
}

#[test]
fn a_code_alone_in_a_qr_is_a_code() {
    // The code of a test identity the HIDE web generated, in capitals as some QR makers write it.
    let code = "NPUB10ELFCS4FR0L0R8AF98JLMGDH9C8TCXJVZ9QKW038JS35MP4DMA8QZVJPTG";
    let qr = qr_png(code, 8).unwrap();

    assert_eq!(reader().code_in(&qr), Ok(code.to_owned()));
}

#[test]
fn a_qr_without_a_code_is_said_to_have_none() {
    for text in [
        "https://www.hideapp.uk/",
        "https://app.hideapp.uk/#contacto=npub1nada",
        "npub1nada",
    ] {
        let qr = qr_png(text, 8).unwrap();

        assert_eq!(
            reader().code_in(&qr),
            Err(HideError::QrWithoutCode),
            "{text}"
        );
    }
    assert_eq!(HideError::QrWithoutCode.code(), "QR_WITHOUT_CODE");
}

/// A canvas the colour of a window, with text-like dark strips, and each QR drawn at its place,
/// turned by `degrees`: what a screenshot, or a photo of another screen, shows.
fn picture(width: usize, height: usize, codes: &[(&[u8], usize, usize)], degrees: f64) -> Vec<u8> {
    let mut rgba = vec![236u8; width * height * 4];
    for (at, byte) in rgba.iter_mut().enumerate() {
        let (x, y) = ((at / 4) % width, (at / 4) / width);
        if at % 4 == 3 {
            *byte = 255;
        } else if y % 40 < 8 && x % 90 < 60 && x < width / 5 {
            *byte = 60;
        }
    }
    let (sin, cos) = degrees.to_radians().sin_cos();
    for &(qr, left, top) in codes {
        let qr = read_png(qr);
        let half = qr.width as f64 / 2.0;
        let reach = (half * 1.5).ceil() as isize;
        let (cx, cy) = (left as f64 + half, top as f64 + half);
        for y in -reach..reach {
            for x in -reach..reach {
                let (dx, dy) = (x as f64 + 0.5, y as f64 + 0.5);
                let from = (dx * cos + dy * sin + half, dy * cos - dx * sin + half);
                let side = qr.width as f64;
                if from.0 < 0.0 || from.1 < 0.0 || from.0 >= side || from.1 >= side {
                    continue;
                }
                let (px, py) = ((cx + dx) as usize, (cy + dy) as usize);
                if px >= width || py >= height {
                    continue;
                }
                let source = (from.1 as usize * qr.width + from.0 as usize) * 4;
                let target = (py * width + px) * 4;
                rgba[target..target + 4].copy_from_slice(&qr.rgba[source..source + 4]);
            }
        }
    }
    png(width, height, &rgba)
}

#[test]
fn a_qr_is_read_in_a_screenshot_of_a_whole_screen() {
    let link = new_link();
    // «O meu código» as another Mac shows it, in a screenshot of a Retina screen.
    let qr = qr_png(&link, 10).unwrap();
    let screenshot = picture(2880, 1800, &[(&qr, 1900, 400)], 0.0);

    assert_eq!(reader().code_in(&screenshot), Ok(link));
}

#[test]
fn a_small_qr_in_a_large_screenshot_is_read() {
    let link = new_link();
    // Two pixels a module on a 6K screen.
    let qr = qr_png(&link, 2).unwrap();
    let screenshot = picture(6016, 3384, &[(&qr, 4100, 2200)], 0.0);

    assert_eq!(reader().code_in(&screenshot), Ok(link));
}

#[test]
fn a_qr_is_read_in_a_large_photo_of_a_tilted_screen_sent_as_jpeg() {
    let link = new_link();
    let qr = qr_png(&link, 24).unwrap();
    let photo = picture(6000, 4000, &[(&qr, 2400, 1300)], 17.0);

    for quality in [0.9, 0.5] {
        let jpeg = through_jpeg(&photo, quality, 1.0);
        assert_eq!(reader().code_in(&jpeg), Ok(link.clone()), "{quality}");
    }
}

#[test]
fn a_qr_is_read_in_the_formats_the_system_opens() {
    let link = new_link();
    let qr = qr_png(&link, 8).unwrap();
    // The TIFF of a screenshot on the clipboard, and the HEIC of an iPhone's photo.
    for format in [Format::Tiff, Format::Heic] {
        let Some(file) = reencoded(&qr, format) else {
            eprintln!("this Mac writes no {format:?}: skipped");
            continue;
        };
        assert_eq!(reader().code_in(&file), Ok(link.clone()), "{format:?}");
    }
}

/// A QR saved with nothing behind its dark modules: seen over white, as a viewer shows it.
#[test]
fn a_qr_on_a_transparent_background_is_read() {
    let link = new_link();
    let mut qr = read_png(&qr_png(&link, 8).unwrap());
    for pixel in qr.rgba.chunks_mut(4) {
        if pixel[0] == 255 {
            pixel.copy_from_slice(&[0, 0, 0, 0]);
        }
    }
    let file = png(qr.width, qr.height, &qr.rgba);

    assert_eq!(reader().code_in(&file), Ok(link));
}

/// As the iPhone's camera hands over the first QR that carries a code, whatever else it sees.
#[test]
fn of_two_qrs_the_one_with_a_code_is_read() {
    let link = new_link();
    let mine = qr_png(&link, 8).unwrap();
    let other = qr_png("https://www.hideapp.uk/", 8).unwrap();
    for codes in [
        [(&other[..], 100, 150), (&mine[..], 700, 150)],
        [(&mine[..], 100, 150), (&other[..], 700, 150)],
    ] {
        let screenshot = picture(1300, 700, &codes, 0.0);

        assert_eq!(reader().code_in(&screenshot), Ok(link.clone()));
    }
}

#[test]
fn a_file_that_is_no_image_cannot_be_opened() {
    assert_eq!(
        reader().code_in(b"npub1 is not an image"),
        Err(HideError::InvalidImage)
    );
}

/// The limits of an image to hide a message in: 64 MB and 128 million pixels.
#[test]
fn a_file_too_large_is_not_opened() {
    let mut file = qr_png(&new_link(), 8).unwrap();
    file.resize(64 * 1024 * 1024 + 1, 0);

    assert_eq!(reader().code_in(&file), Err(HideError::ImageTooLarge));
}
