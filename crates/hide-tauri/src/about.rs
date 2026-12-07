//! «Acerca da HIDE»: the version and the copyright of tauri.conf.json, and the notices of the
//! third-party code in the app, which scripts/notices-pc.sh writes (notices.txt): the crates, the
//! Rust standard library, the npm packages of the interface and, in the Linux packages, Tauri's
//! GStreamer plugin. The window shows them in a dialog of its own.

use serde::Serialize;
use tauri::AppHandle;

const NOTICES: &str = include_str!("../notices.txt");

/// What «Acerca da HIDE» shows.
#[derive(Serialize)]
pub(crate) struct About {
    version: String,
    copyright: Option<String>,
    notices: &'static str,
}

#[tauri::command]
pub(crate) fn about(app: AppHandle) -> About {
    About {
        version: app.package_info().version.to_string(),
        copyright: app.config().bundle.copyright.clone(),
        notices: NOTICES,
    }
}
