//! «Guardar…» on Windows: the common file dialog, on the main thread, modal to the window. It
//! asks before replacing a file, and adds «.png» to a name typed without it.

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;

use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{FileSaveDialog, IFileSaveDialog, SIGDN_FILESYSPATH};
use windows::core::{HSTRING, w};

/// The place the person chose for the PNG, proposed as `name`, over `window`.
pub(super) fn panel(window: &tauri::WebviewWindow, name: &str) -> Option<PathBuf> {
    let owner = window.hwnd().ok()?;
    // SAFETY: COM is initialised on the main thread, where this runs; the strings outlive the
    // calls that read them, and the path the dialog gives is freed once copied.
    unsafe {
        let dialog: IFileSaveDialog =
            CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let types = [COMDLG_FILTERSPEC {
            pszName: w!("PNG"),
            pszSpec: w!("*.png"),
        }];
        dialog.SetFileTypes(&types).ok()?;
        dialog.SetDefaultExtension(w!("png")).ok()?;
        dialog.SetFileName(&HSTRING::from(name)).ok()?;
        // Closed without a place, it is an error.
        dialog.Show(Some(owner)).ok()?;
        let path = dialog
            .GetResult()
            .ok()?
            .GetDisplayName(SIGDN_FILESYSPATH)
            .ok()?;
        let chosen = PathBuf::from(OsString::from_wide(path.as_wide()));
        CoTaskMemFree(Some(path.as_ptr().cast()));
        Some(chosen)
    }
}
