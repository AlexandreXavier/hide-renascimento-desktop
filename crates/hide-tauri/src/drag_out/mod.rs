//! The result of Ocultar dragged out of the window, to the WhatsApp, a browser or a folder, while
//! the button is held: code of the app's own, for tauri-plugin-drag 2.1.1 does not build with
//! Tauri 2.13 on Linux (#29).
//!
//! - On Windows the result goes as a virtual file, from memory, with no copy on disk
//!   ([`windows`]).
//! - On Linux a file manager or a browser takes only a real file: the app writes the one copy in
//!   `$XDG_RUNTIME_DIR` ([`runtime_file`]), removed at «Nova mensagem», when the result is closed
//!   and when the app quits. Without `$XDG_RUNTIME_DIR`, or with one that is not in memory (tmpfs
//!   or ramfs), the result is not dragged out.
//!
//! Either way the drag must begin on the main thread, while the button is still down.

// Tested on any Unix, the Mac of development included.
#[cfg(any(target_os = "linux", all(test, unix)))]
mod runtime_file;

#[cfg(target_os = "linux")]
mod linux;
// The calls to COM: the drag's data and source, and DoDragDrop.
#[cfg(windows)]
#[allow(unsafe_code)]
mod windows;

#[cfg(target_os = "linux")]
use std::sync::{Mutex, PoisonError};

use tauri::AppHandle;

/// The copy of the result written to be dragged out, on Linux, while there is one.
#[derive(Default)]
pub(crate) struct Dragged {
    #[cfg(target_os = "linux")]
    file: Mutex<Option<runtime_file::DraggedFile>>,
}

impl Dragged {
    /// Removes the copy, if there is one.
    pub(crate) fn discard(&self) {
        #[cfg(target_os = "linux")]
        self.file
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
    }
}

/// The runtime folder of the session, on Linux, when it is in memory.
#[cfg(target_os = "linux")]
pub(crate) fn runtime() -> Option<std::path::PathBuf> {
    runtime_file::runtime_folder(std::env::var_os("XDG_RUNTIME_DIR"), runtime_file::in_memory)
}

/// Whether the result can be dragged out of the window on this PC.
pub(crate) fn available() -> bool {
    #[cfg(target_os = "linux")]
    return runtime().is_some();
    #[cfg(windows)]
    return true;
    #[cfg(not(any(target_os = "linux", windows)))]
    return false;
}

/// Removes what an earlier run left in the runtime folder, had it not quit as it should.
pub(crate) fn remove_leftovers() {
    #[cfg(target_os = "linux")]
    if let Some(runtime) = runtime() {
        runtime_file::remove_leftovers(&runtime);
    }
}

/// Drags `png` out of the window as a file named `name`. On the main thread, while the button is
/// down. `taken` hears whether something took it.
pub(crate) fn start(
    app: &AppHandle,
    dragged: &Dragged,
    png: Vec<u8>,
    name: &str,
    taken: impl FnOnce(bool) + 'static,
) {
    #[cfg(target_os = "linux")]
    {
        use tauri::Manager;
        let Some(runtime) = runtime() else {
            return taken(false);
        };
        let mut file = dragged.file.lock().unwrap_or_else(PoisonError::into_inner);
        if file.is_none() {
            *file = runtime_file::DraggedFile::write(&runtime, name, &png).ok();
        }
        let (Some(file), Some(window)) = (file.as_ref(), app.get_webview_window("main")) else {
            return taken(false);
        };
        linux::start(&window, file.path(), png, taken);
    }
    #[cfg(windows)]
    {
        use tauri::Manager;
        let _ = dragged;
        match app.get_webview_window("main") {
            Some(window) => windows::start(&window, png, name, taken),
            None => taken(false),
        }
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        let _ = (app, dragged, png, name);
        taken(false);
    }
}
