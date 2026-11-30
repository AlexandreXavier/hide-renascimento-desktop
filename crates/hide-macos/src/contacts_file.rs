//! The contacts in a file, under the names HIDE para iPhone e iPad uses (ADR-0002): `contactos.json`
//! in the container of the app group `group.uk.hideapp.hide`, or in the app's own container
//! (Application Support) when the group is not available. Each change writes the whole file
//! anew beside it and puts it in place of the old one, so a file is never left half written.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use hide_core::{ContactsStorage, StorageError};
use objc2_foundation::{NSFileManager, NSSearchPathDirectory, NSSearchPathDomainMask, NSString};

/// The app group whose container the app shares with the iPad version on Apple silicon
/// (Config/HIDE.entitlements).
pub const APP_GROUP: &str = "group.uk.hideapp.hide";
/// The file of the contacts, as on the iPhone.
pub const FILE_NAME: &str = "contactos.json";
/// The files of the UI tests begin so, and only they can be forgotten.
const TEST_FILE_PREFIX: &str = "ui-test-";

/// The contacts kept as one JSON file.
#[derive(Clone, Debug)]
pub struct FileContactsStorage {
    file: PathBuf,
}

impl FileContactsStorage {
    /// The contacts kept in `file`.
    pub fn new(file: PathBuf) -> Self {
        FileContactsStorage { file }
    }

    /// The contacts of this Mac: `contactos.json` in the app group's container, or in the app's
    /// own container when the group's cannot be written.
    pub fn shared() -> Self {
        Self::new(shared_folder().join(FILE_NAME))
    }

    /// A file of a UI test's own, `<name>.json` in the same folder as `contactos.json`, so that
    /// the tests never read or change the person's contacts. `None` unless `name` begins with
    /// `ui-test-` and is a plain file name.
    pub fn for_ui_test(name: &str) -> Option<Self> {
        let plain = !name.contains(['/', '\\', ':']) && !name.starts_with('.');
        (plain && name.starts_with(TEST_FILE_PREFIX) && name.len() > TEST_FILE_PREFIX.len())
            .then(|| Self::new(shared_folder().join(format!("{name}.json"))))
    }

    /// `name` in the first of `folders` that can be written, which is made if it is missing.
    /// `None` when none can.
    pub fn in_first_writable(folders: &[PathBuf], name: &str) -> Option<Self> {
        folders
            .iter()
            .find(|folder| writable(folder))
            .map(|folder| Self::new(folder.join(name)))
    }

    /// Where the contacts are kept.
    pub fn file(&self) -> &Path {
        &self.file
    }

    /// Removes a UI test's file, so the test leaves nothing behind. The person's `contactos.json`
    /// is never removed: for it this does nothing and says so.
    pub fn forget_ui_test_file(&self) -> Result<(), StorageError> {
        let name = self.file.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if !name.starts_with(TEST_FILE_PREFIX) {
            return Err("only a UI test's file is ever removed".into());
        }
        match fs::remove_file(&self.file) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.into()),
            _ => Ok(()),
        }
    }
}

impl ContactsStorage for FileContactsStorage {
    fn load(&self) -> Result<Option<Vec<u8>>, StorageError> {
        match fs::read(&self.file) {
            Ok(document) => Ok(Some(document)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    fn save(&self, contacts: &[u8]) -> Result<(), StorageError> {
        let folder = self.file.parent().ok_or("the file has no folder")?;
        fs::create_dir_all(folder)?;
        let (temporary, mut file) = new_temporary(folder)?;
        let written = file
            .write_all(contacts)
            .and_then(|()| file.sync_all())
            .and_then(|()| fs::rename(&temporary, &self.file));
        if written.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        Ok(written?)
    }
}

/// The folder of `contactos.json`: the app group's container when it can be written, as on a
/// Mac where the system accepts the group, or else the app's own Application Support.
fn shared_folder() -> PathBuf {
    let manager = NSFileManager::defaultManager();
    let group = manager
        .containerURLForSecurityApplicationGroupIdentifier(&NSString::from_str(APP_GROUP))
        .and_then(|url| url.path())
        .map(|path| PathBuf::from(path.to_string()));
    let own = manager
        .URLsForDirectory_inDomains(
            NSSearchPathDirectory::ApplicationSupportDirectory,
            NSSearchPathDomainMask::UserDomainMask,
        )
        .firstObject()
        .and_then(|url| url.path())
        .map(|path| PathBuf::from(path.to_string()));
    let folders: Vec<PathBuf> = group.into_iter().chain(own.clone()).collect();
    FileContactsStorage::in_first_writable(&folders, FILE_NAME)
        .and_then(|storage| storage.file.parent().map(Path::to_path_buf))
        .or(own)
        .unwrap_or_else(std::env::temp_dir)
}

/// Whether a file can be made in `folder`, made first if it is missing.
fn writable(folder: &Path) -> bool {
    if fs::create_dir_all(folder).is_err() {
        return false;
    }
    match new_temporary(folder) {
        Ok((path, _)) => fs::remove_file(path).is_ok(),
        Err(_) => false,
    }
}

/// A new file in `folder` no one else is writing, named so it is never taken for the contacts.
fn new_temporary(folder: &Path) -> std::io::Result<(PathBuf, File)> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    let path = folder.join(format!(".contactos-{}-{number}.tmp", std::process::id()));
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)?;
    Ok((path, file))
}
