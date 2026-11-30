//! The envelope of an addressed message, as Sealed.swift and the HIDE web have it: what the cover
//! image carries when only one person may extract the text.
//!
//! `01 | ephemeral public key (32) | outer`
//!
//! `outer` is NIP-44 between a key made for this one message and the recipient; inside it are the
//! sender's public key and `inner`, NIP-44 between the sender and the recipient, holding the text.
//! No identity is in the clear, and the sender is authenticated without a signature.

use crate::HideError;
use crate::keys::{self, KEY_BYTES};
use crate::nip44::{self, Failure};

const VERSION: u8 = 1;
/// The version, the ephemeral key and the shortest NIP-44 content.
const SHORTEST: usize = 1 + KEY_BYTES + 99;

/// How many bytes the envelope of a message of `length` bytes takes.
pub(crate) fn length(length: usize) -> usize {
    1 + KEY_BYTES + nip44::encrypted_length(KEY_BYTES + nip44::encrypted_length(length))
}

/// The longest message whose envelope fits in `available` bytes; 0 when none does.
pub(crate) fn longest_message(available: usize) -> usize {
    if length(nip44::MIN_PLAINTEXT) > available {
        return 0;
    }
    let (mut low, mut high) = (nip44::MIN_PLAINTEXT, available.min(nip44::MAX_PLAINTEXT));
    while low < high {
        let middle = (low + high).div_ceil(2);
        if length(middle) <= available {
            low = middle;
        } else {
            high = middle - 1;
        }
    }
    low
}

/// `message` sealed so that only the holder of `recipient`'s secret key opens it. The ephemeral
/// key is forgotten on return, so not even the sender opens it again.
pub(crate) fn seal(
    message: &[u8],
    sender_secret_key: &[u8],
    recipient: &[u8; KEY_BYTES],
) -> Result<Vec<u8>, HideError> {
    let sender = keys::public_key(sender_secret_key).ok_or(HideError::IdentityUnavailable)?;
    let ephemeral = keys::new_secret_key().ok_or(HideError::IdentityUnavailable)?;
    let ephemeral_public = keys::public_key(&ephemeral).ok_or(HideError::IdentityUnavailable)?;
    let failed = |failure| match failure {
        Failure::InvalidLength => HideError::CapacityExceeded,
        _ => HideError::InvalidCode,
    };
    let inner = nip44::encrypt(
        message,
        &nip44::conversation_key(sender_secret_key, recipient).map_err(failed)?,
        &nonce()?,
    )
    .map_err(failed)?;
    let mut opened = sender.to_vec();
    opened.extend_from_slice(&inner);
    let outer = nip44::encrypt(
        &opened,
        &nip44::conversation_key(&ephemeral, recipient).map_err(failed)?,
        &nonce()?,
    )
    .map_err(failed)?;
    let mut sealed = vec![VERSION];
    sealed.extend_from_slice(&ephemeral_public);
    sealed.extend_from_slice(&outer);
    Ok(sealed)
}

/// The message in an envelope, opened with the secret key of this device, with the public key of
/// whoever sealed it. Sealed for somebody else, it is [`HideError::NotForYou`].
pub(crate) fn open(
    sealed: &[u8],
    secret_key: &[u8],
) -> Result<(Vec<u8>, [u8; KEY_BYTES]), HideError> {
    if sealed.len() < SHORTEST {
        return Err(HideError::CorruptPayload);
    }
    if sealed[0] != VERSION {
        return Err(HideError::UnsupportedVersion);
    }
    let (ephemeral, outer) = sealed[1..].split_at(KEY_BYTES);
    let opened = nip44::conversation_key(secret_key, ephemeral)
        .and_then(|key| nip44::decrypt(outer, &key))
        .map_err(|failure| match failure {
            // Any other identity fails the outer authentication: nothing is wrong with the file.
            Failure::BadMac => HideError::NotForYou,
            _ => HideError::CorruptPayload,
        })?;
    if opened.len() <= KEY_BYTES {
        return Err(HideError::CorruptPayload);
    }
    let (sender, inner) = opened.split_at(KEY_BYTES);
    let sender: [u8; KEY_BYTES] = sender.try_into().map_err(|_| HideError::CorruptPayload)?;
    // The sender named did not make this message.
    let message = nip44::conversation_key(secret_key, &sender)
        .and_then(|key| nip44::decrypt(inner, &key))
        .map_err(|_| HideError::CorruptPayload)?;
    Ok((message, sender))
}

/// A nonce from the system's random source.
fn nonce() -> Result<[u8; 32], HideError> {
    let mut nonce = [0u8; 32];
    getrandom::fill(&mut nonce).map_err(|_| HideError::IdentityUnavailable)?;
    Ok(nonce)
}
