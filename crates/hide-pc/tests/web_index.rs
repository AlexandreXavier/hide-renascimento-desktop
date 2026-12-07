//! The HIDE web's images with their index.json, as hide-macos's tests/extract.rs and tests/hide.rs
//! read them, with the decoder of HIDE para Windows and HIDE para Linux (#25, fronteira A): what
//! each image gives each reader, and the space of a cover of each one's size.

mod support;

use hide_core::{Identity, Kind, MemoryIdentityStorage, Size};
use serde_json::Value;
use support::{fixture, hide, web_index};

/// The identity a case reads as: one of the web's test identities, or none.
fn reader(index: &Value, case: &Value) -> Identity {
    let storage = match case["reader"].as_str() {
        Some(label) => {
            let hex = index["testIdentities"][label]["secretKey"]
                .as_str()
                .unwrap();
            let key: Vec<u8> = (0..hex.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
                .collect();
            MemoryIdentityStorage::with_secret_key(&key)
        }
        None => MemoryIdentityStorage::new(),
    };
    Identity::new(storage)
}

/// Every case the index gives, as the identity it names or with none: the text and bytes of each
/// message, with who addressed it, or the HIDE web's code of its error.
#[test]
fn each_image_from_the_web_gives_what_the_index_says() {
    let index = web_index();
    let cases = index["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 13);
    let mut wrong = Vec::new();
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let file = fixture(&format!("web/{}", case["image"].as_str().unwrap()));
        let got = hide().extract_as(&file, &reader(&index, case));
        let matches = match (&got, case["error"].as_str()) {
            (Err(error), Some(code)) => error.code() == code,
            (Ok(message), None) => {
                let (kind, sender) = match case["kind"].as_str().unwrap() {
                    "aberta" => (Kind::Open, None),
                    _ => {
                        let label = case["sender"].as_str().unwrap();
                        let code = index["testIdentities"][label]["code"].as_str();
                        (Kind::Addressed, code.map(str::to_owned))
                    }
                };
                message.kind == kind
                    && message.sender_code == sender
                    && message.text == case["text"].as_str().unwrap()
                    && message.text_bytes() as u64 == case["textBytes"].as_u64().unwrap()
            }
            _ => false,
        };
        if !matches {
            wrong.push(format!("{name}: {got:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The web's images, opened as covers, have the size and the space the index gives.
#[test]
fn the_space_is_what_the_web_counts_for_the_same_size() {
    let index = web_index();
    let images = index["images"].as_object().unwrap();
    assert_eq!(images.len(), 11);
    for (name, expected) in images {
        let cover = hide().cover(&fixture(&format!("web/{name}"))).unwrap();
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
        assert_eq!(
            cover.addressed_capacity() as u64,
            expected["destinedCapacity"].as_u64().unwrap(),
            "{name}"
        );
    }
}

#[test]
fn a_file_that_is_neither_png_nor_jpeg_is_refused_by_extrair() {
    for file in [b"GIF89a\x01\x00\x01\x00".as_slice(), b""] {
        let error = hide().extract(file).unwrap_err();
        assert_eq!(error.code(), "UNSUPPORTED_IMAGE");
    }
}

#[test]
fn a_png_or_jpeg_that_does_not_open_is_invalid() {
    for (name, keep) in [("aberta.png", 3), ("aberta-recomprimida.jpg", 300)] {
        let file = fixture(&format!("web/{name}"));
        let error = hide().extract(&file[..file.len() / keep]).unwrap_err();
        assert_eq!(error.code(), "INVALID_IMAGE", "{name}");
    }
}
