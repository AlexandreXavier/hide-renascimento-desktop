//! Ocultar and Extrair through the engine's public API with the decoder of HIDE para Windows and
//! HIDE para Linux (#25, fronteira A): the round trips of hide-macos's tests/hide.rs and
//! tests/addressed.rs, with the JPEG of a messaging app written by a Rust encoder.

mod support;

use hide_core::{
    Contacts, CoverImage, ExtractedMessage, HideError, Identity, Kind, MemoryContactsStorage,
    MemoryIdentityStorage, Size,
};
use support::{hide, jpeg_photo, png_photo, read_png, text_of_bytes, through_jpeg};

const MESSAGE: &str = "Só para ver — ação, coração 🌿\nsegunda linha";

fn cover(width: usize, height: usize) -> CoverImage {
    hide().cover(&png_photo(width, height)).unwrap()
}

#[test]
fn what_is_hidden_is_what_is_extracted() {
    for (width, height) in [(640, 480), (333, 251), (256, 200)] {
        let cover = cover(width, height);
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
        let cover = cover(width, height);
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
fn a_message_that_fills_the_space_fits_and_one_byte_more_does_not() {
    let cover = cover(333, 251);
    let full = text_of_bytes(cover.open_capacity());
    let hidden = hide().hide(&full, &cover).unwrap();
    assert_eq!(hide().extract(&hidden.png).unwrap().text, full);
    assert_eq!(
        hide().hide(&(full + "a"), &cover).unwrap_err(),
        HideError::CapacityExceeded
    );
}

#[test]
fn a_jpeg_is_a_cover() {
    let cover = hide().cover(&jpeg_photo(800, 600)).unwrap();
    assert_eq!(
        cover.size(),
        Size {
            width: 800,
            height: 600
        }
    );
    let hidden = hide().hide(MESSAGE, &cover).unwrap();
    assert_eq!(hide().extract(&hidden.png).unwrap().text, MESSAGE);
}

#[test]
fn a_photo_of_24_megapixels_is_a_cover() {
    let cover = hide().cover(&jpeg_photo(6000, 4000)).unwrap();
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
    hide().hide(MESSAGE, &cover(1600, 1200)).unwrap().png
}

#[test]
fn the_message_survives_jpeg_at_the_same_size() {
    let png = hidden_in_a_photo();
    for quality in [50, 75, 90] {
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
    let forwarded = through_jpeg(&through_jpeg(&png, 75, 1.0), 60, 1.0);
    assert_eq!(hide().extract(&forwarded).unwrap().text, MESSAGE);
}

#[test]
fn a_resized_image_gives_no_text() {
    let png = hidden_in_a_photo();
    let resized = through_jpeg(&png, 75, 0.5);
    assert!(hide().extract(&resized).is_err());
}

/// A person with a new identity and their contacts, kept in memory.
struct Person {
    identity: Identity,
    contacts: Contacts,
}

impl Person {
    fn new() -> Self {
        let identity = Identity::new(MemoryIdentityStorage::new());
        identity.create().unwrap();
        let contacts = Contacts::new(MemoryContactsStorage::new(), identity.clone());
        Person { identity, contacts }
    }

    fn code(&self) -> String {
        self.identity.code().unwrap().unwrap()
    }

    fn hides_in(&self, text: &str, recipient: &Person, cover: &CoverImage) -> Vec<u8> {
        let contact = match self.contacts.contact_with_code(&recipient.code()).unwrap() {
            Some(contact) => contact,
            None => self.contacts.add(&recipient.code(), "Contacto").unwrap(),
        };
        hide()
            .hide_for(text, cover, &contact, &self.identity)
            .unwrap()
            .png
    }

    fn extracts(&self, file: &[u8]) -> Result<String, HideError> {
        hide().extract_as(file, &self.identity).map(|m| m.text)
    }
}

#[test]
fn hiding_the_same_addressed_message_twice_gives_different_files() {
    let (ana, rui) = (Person::new(), Person::new());
    let cover = cover(640, 480);
    let (first, second) = (
        ana.hides_in(MESSAGE, &rui, &cover),
        ana.hides_in(MESSAGE, &rui, &cover),
    );
    assert_ne!(first, second);
    assert_eq!(rui.extracts(&first).as_deref(), Ok(MESSAGE));
    assert_eq!(rui.extracts(&second).as_deref(), Ok(MESSAGE));
}

#[test]
fn an_addressed_message_survives_jpeg_and_a_reduced_cover() {
    let (ana, rui) = (Person::new(), Person::new());
    let png = ana.hides_in(MESSAGE, &rui, &cover(2000, 1500));
    for quality in [50, 75, 90] {
        let jpeg = through_jpeg(&png, quality, 1.0);
        assert_eq!(
            rui.extracts(&jpeg).as_deref(),
            Ok(MESSAGE),
            "quality {quality}"
        );
    }
}
