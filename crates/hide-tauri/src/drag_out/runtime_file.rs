//! The one copy of the result the app writes, on Linux, for it to be dragged out of the window: a
//! file manager or a browser only takes a dragged image as a real file. It goes in
//! `$XDG_RUNTIME_DIR`, a folder in memory that belongs to the person alone and is emptied when
//! the session ends, and is removed at «Nova mensagem», when the result is closed and when the app
//! quits. It is the only exception to «nada de dados no disco» (the owner's decision, #29).
//! Without `$XDG_RUNTIME_DIR` the result is not dragged out; «Guardar…» and «Copiar» remain.

use std::ffi::OsString;
use std::io;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// The app's folder inside the runtime folder.
const FOLDER: &str = "hide";

/// The runtime folder `$XDG_RUNTIME_DIR` names, `value`: only an absolute path counts, as the
/// XDG Base Directory specification says.
pub(crate) fn runtime_folder(value: Option<OsString>) -> Option<PathBuf> {
    let folder = PathBuf::from(value?);
    folder.is_absolute().then_some(folder)
}

/// The result written in a new folder of the app's, in `runtime`, until this is dropped.
pub(crate) struct DraggedFile {
    folder: PathBuf,
    path: PathBuf,
}

impl DraggedFile {
    /// Writes `png` as `name` in a new folder of `runtime` that only the person can open.
    pub(crate) fn write(runtime: &Path, name: &str, png: &[u8]) -> io::Result<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let app = runtime.join(FOLDER);
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&app)?;
        let folder = loop {
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let folder = app.join(format!("{}-{n}", std::process::id()));
            match std::fs::DirBuilder::new().mode(0o700).create(&folder) {
                Ok(()) => break folder,
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error),
            }
        };
        let file = DraggedFile {
            path: folder.join(name),
            folder,
        };
        std::fs::write(&file.path, png)?;
        Ok(file)
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for DraggedFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// Removes what an earlier run of the app left in `runtime`, had it not quit as it should. There
/// is one instance of the app, so nothing there is in use.
pub(crate) fn remove_leftovers(runtime: &Path) {
    let _ = std::fs::remove_dir_all(runtime.join(FOLDER));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn runtime() -> PathBuf {
        let folder = std::env::temp_dir().join(format!(
            "hide-runtime-test-{}-{}",
            std::process::id(),
            rand_suffix()
        ));
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn rand_suffix() -> u64 {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        NEXT.fetch_add(1, Ordering::Relaxed)
    }

    #[test]
    fn the_runtime_folder_is_an_absolute_path_or_none() {
        assert_eq!(runtime_folder(None), None);
        assert_eq!(runtime_folder(Some("".into())), None);
        assert_eq!(runtime_folder(Some("run/user/1000".into())), None);
        assert_eq!(
            runtime_folder(Some("/run/user/1000".into())),
            Some(PathBuf::from("/run/user/1000"))
        );
    }

    #[test]
    fn the_result_is_written_for_the_person_alone_under_its_name() {
        let runtime = runtime();
        let file = DraggedFile::write(&runtime, "imagem.png", b"PNG").unwrap();
        assert_eq!(file.path().file_name().unwrap(), "imagem.png");
        assert!(file.path().starts_with(runtime.join("hide")));
        assert_eq!(std::fs::read(file.path()).unwrap(), b"PNG");
        let folder = file.path().parent().unwrap();
        let mode = std::fs::metadata(folder).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700, "only the person reads the folder");
        std::fs::remove_dir_all(runtime).unwrap();
    }

    #[test]
    fn the_file_goes_when_it_is_dropped() {
        let runtime = runtime();
        let file = DraggedFile::write(&runtime, "image.png", b"PNG").unwrap();
        let path = file.path().to_owned();
        drop(file);
        assert!(!path.exists());
        assert!(!path.parent().unwrap().exists(), "nor its folder");
        std::fs::remove_dir_all(runtime).unwrap();
    }

    /// What an earlier run left, if it did not quit as it should.
    #[test]
    fn what_an_earlier_run_left_is_removed() {
        let runtime = runtime();
        let left = DraggedFile::write(&runtime, "imagen.png", b"PNG").unwrap();
        let path = left.path().to_owned();
        std::mem::forget(left);
        remove_leftovers(&runtime);
        assert!(!path.exists());
        std::fs::remove_dir_all(runtime).unwrap();
    }
}
