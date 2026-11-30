//! The contacts of this device, as Contacts.swift has them: other people's codes saved under a
//! name, kept as one JSON document by a [`ContactsStorage`] (a file in the app, memory in the
//! tests), in the format of the HIDE web and of HIDE para iPhone e iPad.

use std::cmp::Ordering;
use std::sync::{Arc, Mutex};

use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::keys::{self, KEY_BYTES};
use crate::{HideError, Identity, StorageError, code};

/// Another person's identity, saved under a name, to whom messages can be destined.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Contact {
    public_key: [u8; KEY_BYTES],
    code: String,
    name: String,
    is_verified: bool,
}

impl Contact {
    fn new(public_key: [u8; KEY_BYTES], name: String, is_verified: bool) -> Self {
        Contact {
            public_key,
            code: code::encode(&public_key),
            name,
            is_verified,
        }
    }

    pub(crate) fn public_key(&self) -> &[u8; KEY_BYTES] {
        &self.public_key
    }

    /// The code this person shared.
    pub fn code(&self) -> &str {
        &self.code
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// Whether the two people compared their verification number and it matched.
    pub fn is_verified(&self) -> bool {
        self.is_verified
    }
}

/// Where the contacts are kept, as one document.
pub trait ContactsStorage: Send + Sync {
    /// The document kept, or `None` when there is none yet.
    fn load(&self) -> Result<Option<Vec<u8>>, StorageError>;

    /// Keeps `contacts` in place of the document kept.
    fn save(&self, contacts: &[u8]) -> Result<(), StorageError>;
}

/// The contacts of this device: saved from a code, renamed, verified, removed. Every change is
/// kept at once.
#[derive(Clone)]
pub struct Contacts {
    storage: Arc<dyn ContactsStorage>,
    identity: Identity,
}

impl Contacts {
    /// The longest name a contact has, in characters.
    pub const MAX_NAME_LENGTH: usize = 60;

    /// The contacts `storage` keeps, for the identity of this device.
    pub fn new(storage: impl ContactsStorage + 'static, identity: Identity) -> Self {
        Contacts {
            storage: Arc::new(storage),
            identity,
        }
    }

    /// Every contact, by name, with accents and capitals not counting.
    pub fn all(&self) -> Result<Vec<Contact>, HideError> {
        let mut all = self.read()?;
        all.sort_by(by_name);
        Ok(all)
    }

    /// The contact saved for the code in `text`, if there is one. `text` is a code, a link or
    /// anything containing a code.
    pub fn contact_with_code(&self, text: &str) -> Result<Option<Contact>, HideError> {
        let key = code::public_key_in(text).ok_or(HideError::InvalidCode)?;
        Ok(self.read()?.into_iter().find(|c| c.public_key == key))
    }

    /// Whether `text` holds a code: a code alone, a contact link, or any text with one in it.
    pub fn contains_code(text: &str) -> bool {
        code::public_key_in(text).is_some()
    }

    /// Refuses the code in `text` as [`Contacts::add`] would, before a name is asked for: when
    /// it is not valid, is already saved or is this device's own.
    pub fn check_new_code(&self, text: &str) -> Result<(), HideError> {
        self.new_key(text).map(|_| ())
    }

    /// Saves the code in `text` under `name`. A code that is not valid, is already saved or is
    /// this device's own is refused.
    pub fn add(&self, text: &str, name: &str) -> Result<Contact, HideError> {
        let public_key = self.new_key(text)?;
        let contact = Contact::new(public_key, cleaned(name)?, false);
        let mut all = self.read()?;
        all.push(contact.clone());
        self.write(&all)?;
        Ok(contact)
    }

    pub fn rename(&self, contact: &Contact, name: &str) -> Result<Contact, HideError> {
        let name = cleaned(name)?;
        self.update(contact, |c| Contact::new(c.public_key, name, c.is_verified))
    }

    /// For a contact who created a new identity: the same name, the new code, and not verified
    /// any more.
    pub fn replace_code(&self, contact: &Contact, text: &str) -> Result<Contact, HideError> {
        let key = code::public_key_in(text).ok_or(HideError::InvalidCode)?;
        if key == contact.public_key {
            return Err(HideError::SameCode);
        }
        let new = self.new_key(text)?;
        self.update(contact, |c| Contact::new(new, c.name.clone(), false))
    }

    pub fn set_verified(&self, contact: &Contact, verified: bool) -> Result<Contact, HideError> {
        self.update(contact, |c| {
            Contact::new(c.public_key, c.name.clone(), verified)
        })
    }

    pub fn remove(&self, contact: &Contact) -> Result<(), HideError> {
        let mut all = self.read()?;
        let before = all.len();
        all.retain(|c| c.public_key != contact.public_key);
        if all.len() == before {
            return Err(HideError::UnknownContact);
        }
        self.write(&all)
    }

    /// The 30 digits two people compare, in person or on a call, to know that the codes they
    /// exchanged are the true ones. It is the same on both devices. `None` when this device has no
    /// identity.
    pub fn verification_number(&self, contact: &Contact) -> Result<Option<String>, HideError> {
        let Some(secret_key) = self.identity.secret_key()? else {
            return Ok(None);
        };
        let own = keys::public_key(&secret_key).ok_or(HideError::IdentityUnavailable)?;
        let (low, high) = if own <= contact.public_key {
            (own, contact.public_key)
        } else {
            (contact.public_key, own)
        };
        let mut hash = Sha256::new();
        hash.update(b"hide-verificacao-v1");
        hash.update([2]);
        hash.update(low);
        hash.update([2]);
        hash.update(high);
        let digest = hash.finalize();
        let groups: Vec<String> = digest[..24]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&four| format!("{:05}", u32::from_be_bytes(four) % 100_000))
            .collect();
        Ok(Some(groups.join(" ")))
    }

    /// The contact as `change` leaves it, kept in its place.
    fn update(
        &self,
        contact: &Contact,
        change: impl FnOnce(&Contact) -> Contact,
    ) -> Result<Contact, HideError> {
        let mut all = self.read()?;
        let saved = all
            .iter_mut()
            .find(|c| c.public_key == contact.public_key)
            .ok_or(HideError::UnknownContact)?;
        *saved = change(saved);
        let changed = saved.clone();
        self.write(&all)?;
        Ok(changed)
    }

    /// The key in `text`, when it can be saved as somebody new.
    fn new_key(&self, text: &str) -> Result<[u8; KEY_BYTES], HideError> {
        let key = code::public_key_in(text).ok_or(HideError::InvalidCode)?;
        if self.read()?.iter().any(|c| c.public_key == key) {
            return Err(HideError::DuplicateContact);
        }
        let own = self.identity.secret_key()?;
        if own.is_some_and(|secret| keys::public_key(&secret) == Some(key)) {
            return Err(HideError::OwnCode);
        }
        Ok(key)
    }

    fn read(&self) -> Result<Vec<Contact>, HideError> {
        let document = self
            .storage
            .load()
            .map_err(|_| HideError::StorageUnavailable)?;
        Ok(document.map(|d| parsed(&d)).unwrap_or_default())
    }

    fn write(&self, contacts: &[Contact]) -> Result<(), HideError> {
        self.storage
            .save(&document(contacts))
            .map_err(|_| HideError::StorageUnavailable)
    }
}

/// `name` with its runs of spaces made one and none at the ends, cut to the longest a name is.
fn cleaned(name: &str) -> Result<String, HideError> {
    let words: Vec<&str> = name.split_whitespace().collect();
    if words.is_empty() {
        return Err(HideError::NameRequired);
    }
    let joined = words.join(" ");
    let cut: String = joined.chars().take(Contacts::MAX_NAME_LENGTH).collect();
    Ok(cut.trim_end().to_owned())
}

/// The order of the list: by name, with accents and capitals not counting, then by code so that
/// two equal names keep one order.
fn by_name(a: &Contact, b: &Contact) -> Ordering {
    folded(&a.name)
        .cmp(&folded(&b.name))
        .then_with(|| a.code.cmp(&b.code))
}

/// `name` in small letters and without accents, to be compared.
fn folded(name: &str) -> String {
    name.to_lowercase()
        .chars()
        .filter(|&c| !('\u{300}'..='\u{36f}').contains(&c))
        .map(unaccented)
        .collect()
}

/// The letter under the accent of a small Latin letter, as canonical decomposition gives it.
fn unaccented(letter: char) -> char {
    match letter {
        'à'..='å' | 'ā' | 'ă' | 'ą' => 'a',
        'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => 'c',
        'ď' => 'd',
        'è'..='ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => 'e',
        'ĝ' | 'ğ' | 'ġ' | 'ģ' => 'g',
        'ĥ' => 'h',
        'ì'..='ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' => 'i',
        'ĵ' => 'j',
        'ķ' => 'k',
        'ĺ' | 'ļ' | 'ľ' => 'l',
        'ñ' | 'ń' | 'ņ' | 'ň' => 'n',
        'ò'..='ö' | 'ō' | 'ŏ' | 'ő' => 'o',
        'ŕ' | 'ŗ' | 'ř' => 'r',
        'ś' | 'ŝ' | 'ş' | 'š' => 's',
        'ţ' | 'ť' => 't',
        'ù'..='ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => 'u',
        'ŵ' => 'w',
        'ý' | 'ÿ' | 'ŷ' => 'y',
        'ź' | 'ż' | 'ž' => 'z',
        other => other,
    }
}

/// The contacts in a document, as the HIDE web reads them: an entry whose public key is not 64
/// small hexadecimal digits of a point of the curve, or whose name is not text, is left out. A
/// document that is not a list of contacts has none.
fn parsed(document: &[u8]) -> Vec<Contact> {
    let Ok(Value::Array(entries)) = serde_json::from_slice::<Value>(document) else {
        return Vec::new();
    };
    entries
        .iter()
        .filter_map(|entry| {
            let key = public_key(entry["publicKey"].as_str()?)?;
            let name = entry["name"].as_str()?;
            Some(Contact::new(
                key,
                name.to_owned(),
                entry["verified"] == true,
            ))
        })
        .collect()
}

fn public_key(hex: &str) -> Option<[u8; KEY_BYTES]> {
    if hex.len() != 2 * KEY_BYTES || !hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        return None;
    }
    let mut key = [0u8; KEY_BYTES];
    for (at, byte) in key.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[2 * at..2 * at + 2], 16).ok()?;
    }
    keys::is_public_key(&key).then_some(key)
}

/// The document of `contacts`, written as the HIDE web writes it:
/// `[{"publicKey":"<hex>","name":"…","verified":false}, …]`.
fn document(contacts: &[Contact]) -> Vec<u8> {
    let entries: Vec<String> = contacts
        .iter()
        .map(|contact| {
            let hex: String = contact
                .public_key
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
            format!(
                r#"{{"publicKey":"{hex}","name":{},"verified":{}}}"#,
                Value::from(contact.name.as_str()),
                contact.is_verified
            )
        })
        .collect();
    format!("[{}]", entries.join(",")).into_bytes()
}

/// Contacts kept only as long as this value lives: for the tests.
#[derive(Default)]
pub struct MemoryContactsStorage {
    kept: Mutex<Option<Vec<u8>>>,
}

impl MemoryContactsStorage {
    /// A storage with no contacts yet.
    pub fn new() -> Self {
        Self::default()
    }
}

impl ContactsStorage for MemoryContactsStorage {
    fn load(&self) -> Result<Option<Vec<u8>>, StorageError> {
        Ok(self.kept.lock().map_err(|e| e.to_string())?.clone())
    }

    fn save(&self, contacts: &[u8]) -> Result<(), StorageError> {
        *self.kept.lock().map_err(|e| e.to_string())? = Some(contacts.to_vec());
        Ok(())
    }
}
