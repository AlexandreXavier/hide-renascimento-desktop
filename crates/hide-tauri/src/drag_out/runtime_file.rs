//! The one copy of the result the app writes, on Linux, for it to be dragged out of the window: a
//! file manager or a browser only takes a dragged image as a real file. It goes in
//! `$XDG_RUNTIME_DIR`, a folder in memory that belongs to the person alone and is emptied when
//! the session ends, and is removed at «Nova mensagem», when the result is closed and when the app
//! quits. It is the only exception to «nada de dados no disco» (the owner's decision, #29), and it
//! rests on that folder being in memory: it is used only on tmpfs or ramfs. Without
//! `$XDG_RUNTIME_DIR`, or with one on a disk, the result is not dragged out; «Guardar…» and
//! «Copiar» remain.

use std::ffi::OsString;
use std::io;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// The app's folder inside the runtime folder.
const FOLDER: &str = "hide";

/// The runtime folder `$XDG_RUNTIME_DIR` names, `value`, when the result may be written there: an
/// absolute path, as the XDG Base Directory specification says, that `in_memory` finds in memory.
pub(crate) fn runtime_folder(
    value: Option<OsString>,
    in_memory: impl FnOnce(&Path) -> bool,
) -> Option<PathBuf> {
    let folder = PathBuf::from(value?);
    (folder.is_absolute() && in_memory(&folder)).then_some(folder)
}

/// Whether `folder` is on a filesystem in memory, tmpfs or ramfs, as the system says of it
/// (statfs). A folder it cannot tell of is not.
#[cfg(target_os = "linux")]
#[allow(unsafe_code)]
pub(crate) fn in_memory(folder: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    /// RAMFS_MAGIC of linux/magic.h, which the libc crate does not name.
    const RAMFS_MAGIC: libc::c_long = 0x8584_58f6;
    let Ok(path) = std::ffi::CString::new(folder.as_os_str().as_bytes()) else {
        return false;
    };
    let mut status = std::mem::MaybeUninit::<libc::statfs>::uninit();
    // SAFETY: `path` is a C string, and `status` is written by statfs before it is read.
    if unsafe { libc::statfs(path.as_ptr(), status.as_mut_ptr()) } != 0 {
        return false;
    }
    // SAFETY: statfs succeeded, so it filled `status`.
    let kind = unsafe { status.assume_init() }.f_type;
    kind == libc::TMPFS_MAGIC || kind == RAMFS_MAGIC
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
        let in_memory = |_: &Path| true;
        assert_eq!(runtime_folder(None, in_memory), None);
        assert_eq!(runtime_folder(Some("".into()), in_memory), None);
        assert_eq!(
            runtime_folder(Some("run/user/1000".into()), in_memory),
            None
        );
        assert_eq!(
            runtime_folder(Some("/run/user/1000".into()), in_memory),
            Some(PathBuf::from("/run/user/1000"))
        );
    }

    /// The owner's exception rests on the copy being in memory: a runtime folder on a disk is not
    /// used, and the result is not dragged out.
    #[test]
    fn a_runtime_folder_that_is_not_in_memory_is_not_used() {
        let on_disk = |_: &Path| false;
        assert_eq!(runtime_folder(Some("/run/user/1000".into()), on_disk), None);
    }

    /// tmpfs, as /dev/shm and the runtime folder systemd makes are, is in memory; the disk this
    /// checkout is on is not, nor a folder that does not exist.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_folder_is_in_memory_only_on_tmpfs_or_ramfs() {
        assert!(in_memory(Path::new("/dev/shm")));
        assert!(!in_memory(Path::new(env!("CARGO_MANIFEST_DIR"))));
        assert!(!in_memory(Path::new("/nonexistent/hide-runtime")));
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
