//! The system's panel of «Guardar…», for the result of Ocultar as a PNG: the common dialog on
//! Windows, GTK's file chooser on Linux (the portal's, where there is one). Code of the app's
//! own, like the clipboard: no plugin, and no permission given to the webview.

#[cfg(target_os = "linux")]
mod linux;
// The calls to COM, for the dialog.
#[cfg(windows)]
#[allow(unsafe_code)]
mod windows;

use std::path::PathBuf;

use tauri::{AppHandle, Manager};

use crate::on_main_thread;

/// Where the person saves the result, proposed as `name`; `None` when the panel is closed without
/// a place. A debug build saves where `HIDE_UI_TEST_SAVE_FOLDER` says instead, under `name`, for
/// the UI tests: WebDriver cannot drive the system's panel.
pub(crate) async fn choose(app: &AppHandle, name: &'static str) -> Option<PathBuf> {
    #[cfg(debug_assertions)]
    if let Some(folder) = std::env::var_os("HIDE_UI_TEST_SAVE_FOLDER") {
        let folder = PathBuf::from(folder);
        std::fs::create_dir_all(&folder).ok()?;
        return Some(folder.join(name));
    }
    let window = app.get_webview_window("main")?;
    on_main_thread(app, move || panel(&window, name))
        .await
        .flatten()
}

#[cfg(target_os = "linux")]
use linux::panel;
#[cfg(windows)]
use windows::panel;

/// No panel where the app has none.
#[cfg(not(any(windows, target_os = "linux")))]
fn panel(_window: &tauri::WebviewWindow, _name: &str) -> Option<PathBuf> {
    None
}
