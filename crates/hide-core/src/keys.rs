//! The keys an identity is made of: a secp256k1 secret key and its 32-byte public key (the x of the
//! point), as Nostr uses them. Everything that touches the curve is here, as in Keys.swift.

use secp256k1::{Keypair, PublicKey, SecretKey, XOnlyPublicKey};

/// The bytes of a secret key, and of a public key.
pub(crate) const KEY_BYTES: usize = 32;

/// A new secret key from the system's random source; `None` when the source gives nothing.
pub(crate) fn new_secret_key() -> Option<[u8; KEY_BYTES]> {
    loop {
        let mut candidate = [0u8; KEY_BYTES];
        getrandom::fill(&mut candidate).ok()?;
        // All but a negligible few 32-byte values are valid keys.
        if SecretKey::from_secret_bytes(candidate).is_ok() {
            return Some(candidate);
        }
    }
}

/// The 32-byte public key of a secret key, or `None` when the bytes are not a secret key.
pub(crate) fn public_key(secret_key: &[u8]) -> Option<[u8; KEY_BYTES]> {
    let bytes: [u8; KEY_BYTES] = secret_key.try_into().ok()?;
    let secret = SecretKey::from_secret_bytes(bytes).ok()?;
    let (point, _parity) = Keypair::from_secret_key(&secret).x_only_public_key();
    Some(point.to_byte_array())
}

/// Whether the 32 bytes are a public key: the x of a point of the curve.
pub(crate) fn is_public_key(bytes: &[u8; KEY_BYTES]) -> bool {
    XOnlyPublicKey::from_byte_array(*bytes).is_ok()
}

/// The x of the point two people share (ECDH), unhashed, as NIP-44 takes it. `None` when either
/// key is not a key.
pub(crate) fn shared_point(secret_key: &[u8], public_key: &[u8]) -> Option<[u8; KEY_BYTES]> {
    let secret = SecretKey::from_secret_bytes(secret_key.try_into().ok()?).ok()?;
    // A 32-byte public key stands for the point with that x and an even y.
    let mut compressed = [2u8; 1 + KEY_BYTES];
    compressed[1..].copy_from_slice(<&[u8; KEY_BYTES]>::try_from(public_key).ok()?);
    let point = PublicKey::from_byte_array_compressed(compressed).ok()?;
    let shared = secp256k1::ecdh::shared_secret_point(&point, &secret);
    shared[..KEY_BYTES].try_into().ok()
}
