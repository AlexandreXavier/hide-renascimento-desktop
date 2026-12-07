//! «Acerca da HIDE»: the version and the copyright of tauri.conf.json, and the notices of the
//! third-party code in the app, which scripts/notices-pc.sh writes (notices.txt): the crates, the
//! Rust standard library, the npm packages of the interface and, in the Linux packages, Tauri's
//! GStreamer plugin. The window shows them in a dialog of its own.

use serde::Serialize;
use tauri::AppHandle;

const NOTICES: &str = include_str!("../notices.txt");

/// The app's configuration as written: the one Tauri builds in leaves out what only the bundler
/// reads, the copyright among it.
const CONFIG: &str = include_str!("../tauri.conf.json");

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
        copyright: copyright(),
        notices: NOTICES,
    }
}

/// The copyright that tauri.conf.json gives the installers.
fn copyright() -> Option<String> {
    let config: serde_json::Value = serde_json::from_str(CONFIG).ok()?;
    Some(config["bundle"]["copyright"].as_str()?.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_copyright_is_the_installers_one() {
        assert_eq!(
            copyright().as_deref(),
            Some("© 2026 José Alexandre Almeida Xavier")
        );
    }
}
