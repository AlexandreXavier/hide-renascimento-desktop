//! Extrair through the engine's public API, with the ImageIO decoder (issue #1, seam A).
//!
//! The images were written by the HIDE web and copied from HIDE para iPhone e iPad with their
//! index (tests/fixtures/web/README.md): each case says what the image must give.

use std::fs;
use std::path::PathBuf;

use hide_core::{Hide, Identity, Kind, MemoryIdentityStorage};
use hide_macos::ImageIODecoder;
use serde_json::Value;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/web")
}

fn fixture(name: &str) -> Vec<u8> {
    let path = fixtures().join(name);
    fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn index() -> Value {
    serde_json::from_slice(&fixture("index.json")).expect("index.json is JSON")
}

fn case(name: &str) -> Value {
    index()["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == name)
        .unwrap_or_else(|| panic!("no case {name:?} in index.json"))
        .clone()
}

fn hide() -> Hide {
    Hide::new(ImageIODecoder)
}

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
    let index = index();
    let cases = index["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 13);
    let mut wrong = Vec::new();
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let file = fixture(case["image"].as_str().unwrap());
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

#[test]
fn an_open_message_from_the_web_gives_its_text_exactly() {
    let expected = case("aberta");
    let message = hide().extract(&fixture("aberta.png")).unwrap();
    assert_eq!(message.text, expected["text"].as_str().unwrap());
    assert_eq!(message.kind, Kind::Open);
    assert_eq!(message.text_bytes(), 56);
}

#[test]
fn a_file_that_is_neither_png_nor_jpeg_is_refused() {
    for file in [b"GIF89a\x01\x00\x01\x00".as_slice(), b""] {
        let error = hide().extract(file).unwrap_err();
        assert_eq!(error.code(), "UNSUPPORTED_IMAGE");
    }
}

#[test]
fn a_png_or_jpeg_that_does_not_open_is_invalid() {
    // The JPEG is cut inside its header: ImageIO decodes a JPEG cut further on in part.
    for (name, keep) in [("aberta.png", 3), ("aberta-recomprimida.jpg", 300)] {
        let file = fixture(name);
        let error = hide().extract(&file[..file.len() / keep]).unwrap_err();
        assert_eq!(error.code(), "INVALID_IMAGE", "{name}");
    }
}

/// A grey PNG carrying `sequence` from its first block, written by the rules of the HIDE web's
/// format document (docs/studio-format.md, «DCT» and «Escrever»), so as to build what no fixture
/// has: an image in the old format.
fn png_carrying(sequence: &[u8]) -> Vec<u8> {
    let (width, height) = (256usize, 192usize);
    let mut rgba = [128u8, 128, 128, 255].repeat(width * height);
    let cosines: Vec<f64> = (0..8)
        .map(|x| ((2 * x + 1) as f64 * std::f64::consts::PI / 16.0).cos())
        .collect();
    let scale = 1.0 / (2.0 * 8f64.sqrt());
    let strength = 50.0;
    for k in 0..sequence.len() * 8 {
        let bit = sequence[k / 8] & (0x80 >> (k % 8)) != 0;
        let (left, top) = ((k % (width / 8)) * 8, (k / (width / 8)) * 8);
        let at = |x: usize, y: usize| ((top + y) * width + left + x) * 4;
        let mut c = 0.0;
        for (x, cosine) in cosines.iter().enumerate() {
            for y in 0..8 {
                let p = &rgba[at(x, y)..at(x, y) + 3];
                let luma = 0.299 * p[0] as f64 + 0.587 * p[1] as f64 + 0.114 * p[2] as f64;
                c += cosine * (16.0 + luma * 223.0 / 255.0);
            }
        }
        c *= scale;
        let target = ((c / strength).floor() + if bit { 0.75 } else { 0.25 }) * strength;
        for (x, cosine) in cosines.iter().enumerate() {
            let change = (target - c) * cosine * scale;
            for y in 0..8 {
                for channel in &mut rgba[at(x, y)..at(x, y) + 3] {
                    let v = 16.0 + *channel as f64 * 223.0 / 255.0 + change;
                    *channel = (v.clamp(0.0, 255.0) + 0.5).floor() as u8;
                }
            }
        }
    }

    let mut rows = Vec::new();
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

/// `DCTS | 50 | length | envelope`
fn dct_sequence(envelope: &[u8]) -> Vec<u8> {
    let mut sequence = b"DCTS".to_vec();
    sequence.push(50);
    sequence.extend_from_slice(&(envelope.len() as u32).to_be_bytes());
    sequence.extend_from_slice(envelope);
    sequence
}

#[test]
fn an_image_in_the_old_format_is_explained() {
    let text = "Mensagem antiga — ação".as_bytes();
    // The same writer with today's envelope gives the text back, so the old one is what differs.
    let mut envelope = b"STU1\x00".to_vec();
    envelope.extend_from_slice(&(text.len() as u32).to_be_bytes());
    envelope.extend_from_slice(&crc32fast::hash(text).to_be_bytes());
    envelope.extend_from_slice(text);
    let today = hide().extract(&png_carrying(&dct_sequence(&envelope)));
    assert_eq!(today.unwrap().text, "Mensagem antiga — ação");

    // Before the STU1 envelope, the bytes came straight after the outer header.
    let old = hide().extract(&png_carrying(&dct_sequence(text)));
    assert_eq!(old.unwrap_err().code(), "UNVERIFIED_PAYLOAD");
}

#[test]
fn a_file_above_20_mb_is_too_large() {
    let mut file = fixture("aberta.png");
    file.resize(file.len() + 20 * 1024 * 1024, 0);
    let error = hide().extract(&file).unwrap_err();
    assert_eq!(error.code(), "IMAGE_TOO_LARGE");
}
