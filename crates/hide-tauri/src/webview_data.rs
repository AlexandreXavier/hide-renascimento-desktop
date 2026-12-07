//! What the webview keeps on disk: nothing of what the person hides or reveals («Nada de dados no
//! disco»). It runs incognito: on Linux, WebKitGTK's data is an ephemeral context's, in memory; on
//! Windows, WebView2 is InPrivate, and its covers, results and messages stay in memory too.
//!
//! The webview still keeps files of its own: on Windows, WebView2's browser's (its Local State,
//! crash reports, GPU caches); on Linux, the salts and HSTS list of the WebKit context Tauri makes
//! beside the ephemeral one. They are kept in a folder of the app's own, never in the account's
//! data folder: on Linux in the session's runtime folder when it is in memory, else, and on
//! Windows, in the temporary folder. It is removed when the app quits and, had it not quit as it
//! should, when it starts again; while the app runs, none of what the person hides or reveals is
//! in it.

use std::path::PathBuf;

/// Whether the webview runs incognito: always, but for a debug build driven by WebKitGTK's
/// WebDriver for the UI tests on Linux. That driver drives only the context Tauri makes, which an
/// incognito webview leaves for an ephemeral one of its own (wry 0.58); the release packages are
/// checked without it (crates/hide-tauri/linux/check-packages.sh).
pub(crate) fn incognito() -> bool {
    #[cfg(all(target_os = "linux", debug_assertions))]
    if std::env::var("TAURI_WEBVIEW_AUTOMATION").as_deref() == Ok("true") {
        return false;
    }
    true
}

/// The folder the webview keeps its own files in, while the app runs.
pub(crate) fn folder() -> PathBuf {
    #[cfg(target_os = "linux")]
    if let Some(runtime) = crate::drag_out::runtime() {
        return runtime.join("uk.hideapp.hide").join("WebKit");
    }
    let name = if cfg!(windows) { "WebView2" } else { "WebKit" };
    std::env::temp_dir().join("uk.hideapp.hide").join(name)
}

/// Removes the webview's folder: as the app starts, what a run that did not quit as it should
/// left, and as it quits, its own. The webview's processes may take a moment to let go of their
/// files as the window closes: the removal is tried for a few seconds.
pub(crate) fn remove() {
    let folder = folder();
    for _ in 0..50 {
        match std::fs::remove_dir_all(&folder) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            _ => return,
        }
    }
}
