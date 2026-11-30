//! The identity and its code through the engine's public API, with the identity kept in memory
//! (issue #1, seam A), as IdentityTests.swift does on the iPhone. The Keychain itself is exercised
//! by the UI test «a identidade é criada uma vez e sobrevive a fechar a app».

use std::fs;
use std::path::PathBuf;

use hide_core::{HideError, Identity, IdentityStorage, MemoryIdentityStorage, StorageError};
use serde_json::Value;

/// A test identity the HIDE web generated (tests/fixtures/web/index.json).
struct WebIdentity {
    label: String,
    secret_key: Vec<u8>,
    code: String,
}

fn hex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
        .collect()
}

fn web_identities() -> Vec<WebIdentity> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/web/index.json");
    let index: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    let mut identities: Vec<WebIdentity> = index["testIdentities"]
        .as_object()
        .unwrap()
        .iter()
        .filter(|(_, value)| value.is_object())
        .map(|(label, value)| WebIdentity {
            label: label.clone(),
            secret_key: hex(value["secretKey"].as_str().unwrap()),
            code: value["code"].as_str().unwrap().to_owned(),
        })
        .collect();
    identities.sort_by(|a, b| a.label.cmp(&b.label));
    identities
}

#[test]
fn for_the_same_key_the_code_is_the_one_the_web_makes() {
    let identities = web_identities();
    assert_eq!(identities.len(), 3);
    for web in identities {
        let identity = Identity::new(MemoryIdentityStorage::with_secret_key(&web.secret_key));
        assert_eq!(identity.code(), Ok(Some(web.code.clone())), "{}", web.label);
    }
}

#[test]
fn a_mac_without_an_identity_has_no_code() {
    assert_eq!(Identity::new(MemoryIdentityStorage::new()).code(), Ok(None));
}

#[test]
fn creating_gives_a_code_and_creating_again_does_not_replace_the_identity() {
    let identity = Identity::new(MemoryIdentityStorage::new());
    let code = identity.create().unwrap();
    assert!(code.starts_with("npub1"), "{code}");
    assert_eq!(code.len(), 63);
    assert_eq!(identity.create(), Ok(code.clone()));
    assert_eq!(identity.code(), Ok(Some(code)));
}

#[test]
fn two_identities_created_are_different() {
    let one = Identity::new(MemoryIdentityStorage::new())
        .create()
        .unwrap();
    let other = Identity::new(MemoryIdentityStorage::new())
        .create()
        .unwrap();
    assert_ne!(one, other);
}

/// A storage where another key was kept between reading and keeping, as when the Keychain item
/// was made meanwhile: the key it already keeps wins.
struct KeptMeanwhile(Vec<u8>);

impl IdentityStorage for KeptMeanwhile {
    fn secret_key(&self) -> Result<Option<Vec<u8>>, StorageError> {
        Ok(None)
    }

    fn keep(&self, _secret_key: &[u8]) -> Result<Vec<u8>, StorageError> {
        Ok(self.0.clone())
    }
}

#[test]
fn when_an_identity_is_already_kept_it_is_the_one_read() {
    let web = &web_identities()[0];
    let identity = Identity::new(KeptMeanwhile(web.secret_key.clone()));
    assert_eq!(identity.create(), Ok(web.code.clone()));
}

/// A storage that cannot be read or written, as a locked or failing Keychain.
struct Broken;

impl IdentityStorage for Broken {
    fn secret_key(&self) -> Result<Option<Vec<u8>>, StorageError> {
        Err("locked".into())
    }

    fn keep(&self, _secret_key: &[u8]) -> Result<Vec<u8>, StorageError> {
        Err("locked".into())
    }
}

#[test]
fn when_the_identity_cannot_be_read_or_kept_that_is_what_is_said() {
    let identity = Identity::new(Broken);
    assert_eq!(identity.code(), Err(HideError::IdentityUnavailable));
    assert_eq!(identity.create(), Err(HideError::IdentityUnavailable));
    assert_eq!(
        HideError::IdentityUnavailable.code(),
        "IDENTITY_UNAVAILABLE"
    );
}

#[test]
fn the_link_carries_the_code_after_the_hash_at_the_web_address() {
    let code = &web_identities()[0].code;
    assert_eq!(
        Identity::link(code),
        format!("https://app.hideapp.uk/#contacto={code}")
    );
}

#[test]
fn a_contact_link_is_known_by_its_address_and_contacto_even_with_a_broken_code() {
    let code = &web_identities()[0].code;
    let links = [
        Identity::link(code),
        format!("https://APP.hideapp.uk/#contacto={code}"),
        format!("HTTPS://app.hideapp.uk/#contacto={code}"),
        format!("https://app.hideapp.uk/index.html#contacto={code}"),
        format!("https://app.hideapp.uk/#contacto%3D{code}"),
        "https://app.hideapp.uk/#contacto=npub1nada".to_owned(),
        "https://app.hideapp.uk/#contacto=".to_owned(),
    ];
    let others = [
        "https://app.hideapp.uk/".to_owned(),
        "https://app.hideapp.uk/#contactos".to_owned(),
        format!("https://app.hideapp.uk/?contacto={code}"),
        format!("http://app.hideapp.uk/#contacto={code}"),
        format!("https://www.hideapp.uk/#contacto={code}"),
        format!("https://app.hideapp.uk.example.com/#contacto={code}"),
        format!("https://hide-renascimento-web.vercel.app/#contacto={code}"),
        format!("app.hideapp.uk/#contacto={code}"),
        code.clone(),
    ];
    for link in links {
        assert!(Identity::is_contact_link(&link), "{link}");
    }
    for other in others {
        assert!(!Identity::is_contact_link(&other), "{other}");
    }
}

/// The QR of «O meu código», opened with ImageIO and read back: what the iPhone's camera reads is
/// the link, and nothing else (the camera itself is checked by hand).
#[test]
fn the_qr_of_the_link_reads_back_as_the_link() {
    use hide_core::ImageDecoder;
    use hide_macos::ImageIODecoder;

    let link = Identity::link(
        &Identity::new(MemoryIdentityStorage::new())
            .create()
            .unwrap(),
    );
    let png = hide_core::qr_png(&link, 10).expect("the link fits in a QR");
    let image = ImageIODecoder.decode(&png, None).expect("the QR is a PNG");
    let (width, height) = (image.size.width, image.size.height);
    assert_eq!(width, height);
    // Whole modules of 10 px, with a quiet zone of 4 modules all round.
    assert_eq!(width % 10, 0);
    for at in [0, 39 * width + 39, width * height - 1] {
        assert_eq!(
            image.rgba[at * 4..at * 4 + 4],
            [255; 4],
            "the quiet zone is white"
        );
    }
    let luma = |x: usize, y: usize| image.rgba[(y * width + x) * 4];
    let mut prepared = rqrr::PreparedImage::prepare_from_greyscale(width, height, luma);
    let grids = prepared.detect_grids();
    assert_eq!(grids.len(), 1);
    let (_, read) = grids[0].decode().expect("the QR decodes");
    assert_eq!(read, link);
}
