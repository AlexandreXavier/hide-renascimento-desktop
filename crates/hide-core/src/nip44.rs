//! NIP-44 version 2, the encryption Nostr uses between two keys, as NIP44.swift has it: kept in
//! binary, without the base64 a Nostr event would wrap it in.
//!
//! `02 | nonce (32) | ChaCha20( length (u16 BE) | data | padding ) | HMAC-SHA256 (32)`

use chacha20::ChaCha20;
use chacha20::cipher::{KeyIvInit, StreamCipher};
use hkdf::Hkdf;
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

use crate::keys;

/// Why NIP-44 gave no result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Failure {
    /// The keys do not make a conversation key: one of them is not a key.
    InvalidKey,
    /// The data to encrypt is empty or longer than 65 535 bytes.
    InvalidLength,
    /// The content was made by a version this one does not know.
    UnsupportedVersion,
    /// The content is too short, too long or its padding is wrong.
    Corrupt,
    /// The authentication failed: not this conversation key, or the content was changed.
    BadMac,
}

/// The shortest and the longest data NIP-44 encrypts.
pub(crate) const MIN_PLAINTEXT: usize = 1;
pub(crate) const MAX_PLAINTEXT: usize = 65_535;
const VERSION: u8 = 2;
const NONCE_BYTES: usize = 32;
const MAC_BYTES: usize = 32;
/// Version, nonce, length and MAC around the padded data.
const OVERHEAD: usize = 1 + NONCE_BYTES + 2 + MAC_BYTES;

/// The key two people share: either one's secret key with the other's public key gives the same.
pub(crate) fn conversation_key(secret_key: &[u8], public_key: &[u8]) -> Result<[u8; 32], Failure> {
    let shared = keys::shared_point(secret_key, public_key).ok_or(Failure::InvalidKey)?;
    let (key, _) = Hkdf::<Sha256>::extract(Some(b"nip44-v2"), &shared);
    Ok(key.into())
}

/// The length `length` bytes are padded to, in steps that hide the exact size.
pub(crate) fn padded_length(length: usize) -> usize {
    if length <= 32 {
        return 32;
    }
    let next_power = 1usize << (usize::BITS - (length - 1).leading_zeros());
    let chunk = if next_power <= 256 {
        32
    } else {
        next_power / 8
    };
    chunk * ((length - 1) / chunk + 1)
}

/// How many bytes the encrypted content of `length` bytes takes.
pub(crate) fn encrypted_length(length: usize) -> usize {
    OVERHEAD + padded_length(length)
}

/// `plaintext` encrypted with the conversation key and `nonce`, which must never be used twice.
pub(crate) fn encrypt(
    plaintext: &[u8],
    conversation_key: &[u8; 32],
    nonce: &[u8; NONCE_BYTES],
) -> Result<Vec<u8>, Failure> {
    if !(MIN_PLAINTEXT..=MAX_PLAINTEXT).contains(&plaintext.len()) {
        return Err(Failure::InvalidLength);
    }
    let (chacha, chacha_nonce, hmac) = message_keys(conversation_key, nonce);
    let mut padded = Vec::with_capacity(2 + padded_length(plaintext.len()));
    padded.extend_from_slice(&(plaintext.len() as u16).to_be_bytes());
    padded.extend_from_slice(plaintext);
    padded.resize(2 + padded_length(plaintext.len()), 0);
    ChaCha20::new(&chacha.into(), &chacha_nonce.into()).apply_keystream(&mut padded);
    let mut payload = Vec::with_capacity(1 + NONCE_BYTES + padded.len() + MAC_BYTES);
    payload.push(VERSION);
    payload.extend_from_slice(nonce);
    payload.extend_from_slice(&padded);
    payload.extend_from_slice(&authenticator(&hmac, nonce, &padded).finalize().into_bytes());
    Ok(payload)
}

/// The data in `payload`, once its authentication and its padding are checked.
pub(crate) fn decrypt(payload: &[u8], conversation_key: &[u8; 32]) -> Result<Vec<u8>, Failure> {
    if payload.len() < OVERHEAD + 32 || payload.len() > OVERHEAD + MAX_PLAINTEXT + 1 {
        return Err(Failure::Corrupt);
    }
    if payload[0] != VERSION {
        return Err(Failure::UnsupportedVersion);
    }
    let nonce: &[u8; NONCE_BYTES] = payload[1..1 + NONCE_BYTES]
        .try_into()
        .map_err(|_| Failure::Corrupt)?;
    let (ciphertext, sent) =
        payload[1 + NONCE_BYTES..].split_at(payload.len() - 1 - NONCE_BYTES - MAC_BYTES);
    let (chacha, chacha_nonce, hmac) = message_keys(conversation_key, nonce);
    authenticator(&hmac, nonce, ciphertext)
        .verify_slice(sent)
        .map_err(|_| Failure::BadMac)?;
    let mut padded = ciphertext.to_vec();
    ChaCha20::new(&chacha.into(), &chacha_nonce.into()).apply_keystream(&mut padded);
    let length = usize::from(u16::from_be_bytes([padded[0], padded[1]]));
    if length < MIN_PLAINTEXT || padded.len() != 2 + padded_length(length) {
        return Err(Failure::Corrupt);
    }
    Ok(padded[2..2 + length].to_vec())
}

/// The ChaCha20 key, the ChaCha20 nonce and the HMAC key of one message.
fn message_keys(
    conversation_key: &[u8; 32],
    nonce: &[u8; NONCE_BYTES],
) -> ([u8; 32], [u8; 12], [u8; 32]) {
    let mut keys = [0u8; 76];
    Hkdf::<Sha256>::from_prk(conversation_key)
        .expect("32 bytes is a SHA-256 key")
        .expand(nonce, &mut keys)
        .expect("76 bytes is within what HKDF expands to");
    let mut chacha = [0u8; 32];
    let mut chacha_nonce = [0u8; 12];
    let mut hmac = [0u8; 32];
    chacha.copy_from_slice(&keys[..32]);
    chacha_nonce.copy_from_slice(&keys[32..44]);
    hmac.copy_from_slice(&keys[44..]);
    (chacha, chacha_nonce, hmac)
}

/// The HMAC-SHA256 of the nonce and the ciphertext.
fn authenticator(key: &[u8; 32], nonce: &[u8], ciphertext: &[u8]) -> Hmac<Sha256> {
    let mut mac =
        <Hmac<Sha256> as KeyInit>::new_from_slice(key).expect("HMAC takes a key of any length");
    mac.update(nonce);
    mac.update(ciphertext);
    mac
}

/// The official NIP-44 test vectors (issue #1, seam C), copied unchanged from paulmillr/nip44
/// through HIDE para iPhone e iPad (tests/fixtures/nip44/README.md), as NIP44Tests.swift reads them.
#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use serde_json::Value;
    use sha2::{Digest, Sha256};

    use super::*;

    fn vectors() -> Value {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/nip44/nip44.vectors.json");
        let file = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        serde_json::from_slice::<Value>(&file).unwrap()["v2"].clone()
    }

    fn list(value: &Value) -> &Vec<Value> {
        value.as_array().unwrap()
    }

    fn text(value: &Value) -> &str {
        value.as_str().unwrap()
    }

    fn bytes(value: &Value) -> Vec<u8> {
        let hex = text(value);
        (0..hex.len())
            .step_by(2)
            .map(|at| u8::from_str_radix(&hex[at..at + 2], 16).unwrap())
            .collect()
    }

    fn key(value: &Value) -> [u8; 32] {
        bytes(value).try_into().unwrap()
    }

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    fn sha256(bytes: &[u8]) -> String {
        hex(&Sha256::digest(bytes))
    }

    /// Standard base64, with its padding; `None` for anything else.
    fn base64(text: &str) -> Option<Vec<u8>> {
        const ALPHABET: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        if !text.len().is_multiple_of(4) {
            return None;
        }
        let body = text.trim_end_matches('=');
        if text.len() - body.len() > 2 {
            return None;
        }
        let mut out = Vec::new();
        let (mut buffer, mut bits) = (0u32, 0);
        for c in body.bytes() {
            let value = ALPHABET.iter().position(|&a| a == c)? as u32;
            buffer = buffer << 6 | value;
            bits += 6;
            if bits >= 8 {
                bits -= 8;
                out.push((buffer >> bits & 0xff) as u8);
            }
        }
        Some(out)
    }

    fn base64_of(bytes: &[u8]) -> String {
        const ALPHABET: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for chunk in bytes.chunks(3) {
            let n = chunk
                .iter()
                .enumerate()
                .fold(0u32, |n, (i, &b)| n | u32::from(b) << (16 - 8 * i));
            for i in 0..=chunk.len() {
                out.push(char::from(ALPHABET[(n >> (18 - 6 * i) & 63) as usize]));
            }
            for _ in chunk.len()..3 {
                out.push('=');
            }
        }
        out
    }

    #[test]
    fn the_conversation_key() {
        let vectors = vectors();
        let valid = list(&vectors["valid"]["get_conversation_key"]);
        assert_eq!(valid.len(), 35);
        for vector in valid {
            let got = conversation_key(&bytes(&vector["sec1"]), &bytes(&vector["pub2"]));
            assert_eq!(
                got.map(|k| hex(&k)),
                Ok(text(&vector["conversation_key"]).to_owned()),
                "{vector}"
            );
        }
    }

    #[test]
    fn keys_that_are_not_keys_give_no_conversation_key() {
        let vectors = vectors();
        let invalid = list(&vectors["invalid"]["get_conversation_key"]);
        assert_eq!(invalid.len(), 8);
        for vector in invalid {
            let got = conversation_key(&bytes(&vector["sec1"]), &bytes(&vector["pub2"]));
            assert_eq!(got, Err(Failure::InvalidKey), "{}", vector["note"]);
        }
    }

    #[test]
    fn the_keys_of_each_message() {
        let vectors = vectors();
        let message_keys_vectors = &vectors["valid"]["get_message_keys"];
        let conversation = key(&message_keys_vectors["conversation_key"]);
        let expected = list(&message_keys_vectors["keys"]);
        assert_eq!(expected.len(), 32);
        for keys in expected {
            let (chacha, chacha_nonce, hmac) = message_keys(&conversation, &key(&keys["nonce"]));
            assert_eq!(hex(&chacha), text(&keys["chacha_key"]));
            assert_eq!(hex(&chacha_nonce), text(&keys["chacha_nonce"]));
            assert_eq!(hex(&hmac), text(&keys["hmac_key"]));
        }
    }

    #[test]
    fn the_padding_in_steps() {
        let vectors = vectors();
        let pairs = list(&vectors["valid"]["calc_padded_len"]);
        assert_eq!(pairs.len(), 24);
        for pair in pairs {
            let (length, padded) = (pair[0].as_u64().unwrap(), pair[1].as_u64().unwrap());
            assert_eq!(padded_length(length as usize) as u64, padded, "{length}");
        }
    }

    #[test]
    fn encrypting_gives_the_expected_content_byte_for_byte_and_decrypting_gives_the_text() {
        let vectors = vectors();
        let cases = list(&vectors["valid"]["encrypt_decrypt"]);
        assert_eq!(cases.len(), 10);
        for vector in cases {
            let public_key = keys::public_key(&bytes(&vector["sec2"])).unwrap();
            let conversation = conversation_key(&bytes(&vector["sec1"]), &public_key).unwrap();
            assert_eq!(hex(&conversation), text(&vector["conversation_key"]));
            let plaintext = text(&vector["plaintext"]).as_bytes();
            let payload = encrypt(plaintext, &conversation, &key(&vector["nonce"])).unwrap();
            assert_eq!(base64_of(&payload), text(&vector["payload"]));
            assert_eq!(decrypt(&payload, &conversation).unwrap(), plaintext);
        }
    }

    #[test]
    fn long_messages_up_to_the_limit_of_65_535_bytes() {
        let vectors = vectors();
        let cases = list(&vectors["valid"]["encrypt_decrypt_long_msg"]);
        assert_eq!(cases.len(), 3);
        for vector in cases {
            let repeat = vector["repeat"].as_u64().unwrap() as usize;
            let plaintext = text(&vector["pattern"]).repeat(repeat).into_bytes();
            assert_eq!(sha256(&plaintext), text(&vector["plaintext_sha256"]));
            let conversation = key(&vector["conversation_key"]);
            let payload = encrypt(&plaintext, &conversation, &key(&vector["nonce"])).unwrap();
            assert_eq!(
                sha256(base64_of(&payload).as_bytes()),
                text(&vector["payload_sha256"])
            );
            assert_eq!(decrypt(&payload, &conversation).unwrap(), plaintext);
        }
    }

    #[test]
    fn an_empty_text_or_one_above_the_limit_is_not_encrypted() {
        let vectors = vectors();
        let lengths = list(&vectors["invalid"]["encrypt_msg_lengths"]);
        assert_eq!(lengths.len(), 4);
        for length in lengths {
            let length = length.as_u64().unwrap() as usize;
            let plaintext = vec![b'a'; length];
            let got = encrypt(&plaintext, &[1; 32], &[2; 32]);
            assert_eq!(got, Err(Failure::InvalidLength), "{length}");
        }
    }

    #[test]
    fn contents_changed_cut_or_of_another_version_are_not_decrypted() {
        let vectors = vectors();
        let cases = list(&vectors["invalid"]["decrypt"]);
        assert_eq!(cases.len(), 12);
        let mut decoded = 0;
        for vector in cases {
            // The vectors are base64, as in a Nostr event; one that is not even base64 never
            // reaches the binary form HIDE carries, so it is refused before this point.
            let Some(payload) = base64(text(&vector["payload"])) else {
                continue;
            };
            decoded += 1;
            let got = decrypt(&payload, &key(&vector["conversation_key"]));
            assert!(got.is_err(), "{}", vector["note"]);
        }
        assert!(decoded >= 10, "only {decoded} of the payloads are base64");
    }
}
