//! What the webview keeps on disk: nothing of what the person hides or reveals («Nada de dados no
//! disco»). It runs incognito: on Linux, WebKitGTK's data is an ephemeral context's, in memory; on
//! Windows, WebView2 is InPrivate, and its covers, results and messages stay in memory too.
//!
//! WebView2 still needs a folder of its own for its browser's files (its Local State, crash
//! reports, GPU caches). It gets one in the temporary folder, removed when the app quits and, had
//! it not quit as it should, when it starts again; while the app runs, none of what the person
//! hides or reveals is in it. On Linux nothing is kept: Tauri makes an empty folder in the account's
//! data folder, and the webview writes nothing there.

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

/// The folder WebView2 keeps its browser's files in, while the app runs.
#[cfg(windows)]
pub(crate) fn folder() -> std::path::PathBuf {
    std::env::temp_dir()
        .join("uk.hideapp.hide")
        .join("WebView2")
}

/// Removes WebView2's folder: as the app starts, what a run that did not quit as it should left,
/// and as it quits, its own. WebView2's processes may take a moment to let go of their files as
/// the window closes: the removal is tried for a few seconds.
pub(crate) fn remove() {
    #[cfg(windows)]
    {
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
}
