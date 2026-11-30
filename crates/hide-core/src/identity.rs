//! The identity of this device, as Identity.swift has it: created on request, never replaced, and
//! kept where an [`IdentityStorage`] keeps it (the Keychain in the app, memory in the tests).

use std::error::Error;
use std::sync::{Arc, Mutex};

use crate::{HideError, code, keys};

/// Why a storage could not read or keep the secret key. The engine only says that the identity
/// is unavailable; the cause is for whoever debugs it.
pub type StorageError = Box<dyn Error + Send + Sync>;

/// Where the secret key of the identity is kept. The first key kept wins: once there is one, it
/// is never replaced.
pub trait IdentityStorage: Send + Sync {
    /// The secret key kept here, or `None` when there is none.
    fn secret_key(&self) -> Result<Option<Vec<u8>>, StorageError>;

    /// Keeps `secret_key` unless one is already kept, and returns the one kept afterwards.
    fn keep(&self, secret_key: &[u8]) -> Result<Vec<u8>, StorageError>;
}

/// The identity of this device: what lets a person extract the messages addressed to them. It is
/// created on request, never replaced and never leaves the device (ADR-0004).
#[derive(Clone)]
pub struct Identity {
    storage: Arc<dyn IdentityStorage>,
}

impl Identity {
    pub fn new(storage: impl IdentityStorage + 'static) -> Self {
        Identity {
            storage: Arc::new(storage),
        }
    }

    /// The code of the identity on this device, or `None` when there is none yet.
    pub fn code(&self) -> Result<Option<String>, HideError> {
        let Some(secret_key) = self.secret_key()? else {
            return Ok(None);
        };
        let public_key = keys::public_key(&secret_key).ok_or(HideError::IdentityUnavailable)?;
        Ok(Some(code::encode(&public_key)))
    }

    /// Creates the identity when there is none; one that exists is kept as it is. Returns its code.
    pub fn create(&self) -> Result<String, HideError> {
        if let Some(existing) = self.code()? {
            return Ok(existing);
        }
        let new = keys::new_secret_key().ok_or(HideError::IdentityUnavailable)?;
        // The storage keeps the first key: if another was kept meanwhile, that one is the identity.
        let kept = self
            .storage
            .keep(&new)
            .map_err(|_| HideError::IdentityUnavailable)?;
        let public_key = keys::public_key(&kept).ok_or(HideError::IdentityUnavailable)?;
        Ok(code::encode(&public_key))
    }

    /// The link another person opens to save `code` as a contact. The code goes after the `#`, so
    /// it is never sent to whoever serves the page.
    pub fn link(code: &str) -> String {
        format!("https://{LINK_HOST}/#{LINK_FRAGMENT}{code}")
    }

    /// Whether `url` is a contact link, as the HIDE web and the other HIDE make it, whatever
    /// follows `contacto=`: a link with a broken code is still one, and is explained as such.
    pub fn is_contact_link(url: &str) -> bool {
        let Some((scheme, rest)) = url.split_once("://") else {
            return false;
        };
        let (before_fragment, fragment) = rest.split_once('#').unwrap_or((rest, ""));
        let authority = before_fragment.split(['/', '?']).next().unwrap_or_default();
        let host = authority.rsplit('@').next().unwrap_or_default();
        let host = host.split(':').next().unwrap_or_default();
        scheme.eq_ignore_ascii_case("https")
            && host.eq_ignore_ascii_case(LINK_HOST)
            && percent_decoded(fragment).starts_with(LINK_FRAGMENT.as_bytes())
    }

    pub(crate) fn secret_key(&self) -> Result<Option<Vec<u8>>, HideError> {
        self.storage
            .secret_key()
            .map_err(|_| HideError::IdentityUnavailable)
    }
}

/// The HIDE web, where a contact link points (ADR-0003 of HIDE para iPhone e iPad).
const LINK_HOST: &str = "app.hideapp.uk";
const LINK_FRAGMENT: &str = "contacto=";

/// `text` with each `%XX` turned back into its byte, as a URL's fragment is read.
fn percent_decoded(text: &str) -> Vec<u8> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let escaped = bytes
            .get(at + 1..at + 3)
            .filter(|_| bytes[at] == b'%')
            .and_then(|hex| std::str::from_utf8(hex).ok())
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match escaped {
            Some(byte) => {
                out.push(byte);
                at += 3;
            }
            None => {
                out.push(bytes[at]);
                at += 1;
            }
        }
    }
    out
}

/// An identity kept only as long as this value lives: for the tests.
#[derive(Default)]
pub struct MemoryIdentityStorage {
    kept: Mutex<Option<Vec<u8>>>,
}

impl MemoryIdentityStorage {
    /// A storage with no identity yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// A storage that already keeps `secret_key`.
    pub fn with_secret_key(secret_key: &[u8]) -> Self {
        MemoryIdentityStorage {
            kept: Mutex::new(Some(secret_key.to_vec())),
        }
    }
}

impl IdentityStorage for MemoryIdentityStorage {
    fn secret_key(&self) -> Result<Option<Vec<u8>>, StorageError> {
        Ok(self.kept.lock().map_err(|e| e.to_string())?.clone())
    }

    fn keep(&self, secret_key: &[u8]) -> Result<Vec<u8>, StorageError> {
        let mut kept = self.kept.lock().map_err(|e| e.to_string())?;
        Ok(kept.get_or_insert_with(|| secret_key.to_vec()).clone())
    }
}
