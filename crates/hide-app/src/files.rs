//! The app's own files: the folders it writes in its temporary folder, and the name the result of
//! Ocultar gets wherever it goes.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::text::tr;

/// The name of the result where it is saved, dropped or shared: «imagem.png» in the language of
/// the app, saying nothing about what the image carries.
pub(crate) fn result_name() -> String {
    format!("{}.png", tr("imagem"))
}

/// A new, empty folder of `root`, a folder of the app's temporary folder made if need be.
pub(crate) fn new_folder(root: &Path) -> io::Result<PathBuf> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    std::fs::create_dir_all(root)?;
    loop {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let folder = root.join(format!("{}-{n}", std::process::id()));
        match std::fs::create_dir(&folder) {
            Ok(()) => return Ok(folder),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
}
