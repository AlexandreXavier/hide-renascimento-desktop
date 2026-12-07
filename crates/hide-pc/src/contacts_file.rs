//! The contacts in a file, `contactos.json`, in the person's data folder (ADR-0008), in the format of
//! the other HIDE. Each change writes the whole file anew beside it and puts it in place of the old
//! one, so a file is never left half written.

use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use hide_core::{ContactsStorage, StorageError};

/// The file of the contacts, as on the iPhone and the Mac.
pub const FILE_NAME: &str = "contactos.json";
/// The files of the UI tests begin so, and only they can be forgotten.
#[cfg(debug_assertions)]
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

    /// The contacts of this account: `contactos.json` in its data folder ([`data_folder_in`]).
    /// `None` when the system names no data folder for it.
    pub fn of_this_account() -> Option<Self> {
        let folder = data_folder_in(|name| std::env::var_os(name))?;
        Some(Self::new(folder.join(FILE_NAME)))
    }

    /// A file of a UI test's own, `<name>.json` in `folder`, so that the tests never read or change
    /// the person's contacts. `None` unless `name` begins with `ui-test-` and is a plain file name.
    /// Only in debug builds: a release has no UI tests.
    #[cfg(debug_assertions)]
    pub fn for_ui_test(name: &str, folder: &Path) -> Option<Self> {
        let plain = !name.contains(['/', '\\', ':']) && !name.contains("..");
        (plain && name.starts_with(TEST_FILE_PREFIX) && name.len() > TEST_FILE_PREFIX.len())
            .then(|| Self::new(folder.join(format!("{name}.json"))))
    }

    /// Where the contacts are kept.
    pub fn file(&self) -> &Path {
        &self.file
    }

    /// Removes a UI test's file, so the test leaves nothing behind. The person's `contactos.json`
    /// is never removed: for it this does nothing and says so. Only in debug builds.
    #[cfg(debug_assertions)]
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
            .and_then(|()| {
                // Closed first: Windows does not move a file that is open.
                drop(file);
                put_in_place(&temporary, &self.file)
            });
        if written.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        Ok(written?)
    }
}

/// Moves `temporary` in place of `file`, in one step. On Windows an antivirus, the indexer or a
/// backup may hold the old file open for a moment, which refuses the move: it is tried again, for
/// half a second at most.
fn put_in_place(temporary: &Path, file: &Path) -> std::io::Result<()> {
    let mut tries = 0;
    loop {
        match fs::rename(temporary, file) {
            Err(error)
                if cfg!(windows)
                    && error.kind() == std::io::ErrorKind::PermissionDenied
                    && tries < 10 =>
            {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            moved => return moved,
        }
    }
}

/// The folder of HIDE's data for this account, in the system's place for it, from the variables
/// `environment` gives: `%APPDATA%\HIDE` on Windows (the roaming application data), and
/// `$XDG_DATA_HOME/hide` on Linux, by default `~/.local/share/hide`. `None` when the environment
/// names none.
pub fn data_folder_in(environment: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let absolute = |name| {
        environment(name)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    if cfg!(windows) {
        return absolute("APPDATA").map(|folder| folder.join("HIDE"));
    }
    let data = absolute("XDG_DATA_HOME")
        .or_else(|| absolute("HOME").map(|home| home.join(".local").join("share")))?;
    Some(data.join("hide"))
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
