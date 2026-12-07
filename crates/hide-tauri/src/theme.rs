//! Light or dark, as the system is. The interface follows the webview's colour scheme
//! (`prefers-color-scheme`, ui/src/style.css), and the webview follows the window's theme.
//!
//! On Windows, WebView2 takes the theme of Windows's apps. On Linux, WebKitGTK takes GTK's, which a
//! GNOME of 42 or later no longer sets when the person chooses the dark style: that choice is the
//! desktop portal's `color-scheme`, which this reads, and follows while the app is open.
//!
//! A debug build takes the theme from `HIDE_UI_TEST_THEME` (`dark` or `light`), for the UI tests.
//! WebView2 InPrivate (src/webview_data.rs) ignores a theme the app gives it and follows only
//! Windows's, which the UI tests set there instead.

use tauri::{Runtime, Theme, WebviewWindow};

/// The theme a UI test asks for, if any.
pub(crate) fn for_ui_test() -> Option<Theme> {
    #[cfg(debug_assertions)]
    match std::env::var("HIDE_UI_TEST_THEME").as_deref() {
        Ok("dark") => return Some(Theme::Dark),
        Ok("light") => return Some(Theme::Light),
        _ => {}
    }
    None
}

/// Has `window` follow the desktop's light or dark style, where the system's own theme may not say
/// it: on Linux.
pub(crate) fn follow_system<R: Runtime>(window: &WebviewWindow<R>) {
    if for_ui_test().is_some() {
        return;
    }
    #[cfg(target_os = "linux")]
    portal::follow(window.clone());
    #[cfg(not(target_os = "linux"))]
    let _ = window;
}

#[cfg(target_os = "linux")]
mod portal {
    use tauri::{Runtime, Theme, WebviewWindow};
    use zbus::blocking::{Connection, Proxy};
    use zbus::zvariant::{OwnedValue, Value};

    const NAMESPACE: &str = "org.freedesktop.appearance";
    const KEY: &str = "color-scheme";

    /// The theme of the portal's `color-scheme`, which `Read` gives inside one more variant than
    /// `ReadOne`: 1 prefers dark, 2 prefers light, and 0, no preference, leaves GTK's.
    fn theme(value: &Value) -> Option<Theme> {
        match value {
            Value::Value(inner) => theme(inner),
            Value::U32(1) => Some(Theme::Dark),
            Value::U32(2) => Some(Theme::Light),
            _ => None,
        }
    }

    /// Reads the portal's choice and then each change of it, on a thread of its own, and gives
    /// `window` its theme. Without a portal, GTK's theme stays.
    pub(super) fn follow<R: Runtime>(window: WebviewWindow<R>) {
        let _ = std::thread::Builder::new()
            .name("hide-theme".into())
            .spawn(move || {
                let Ok(connection) = Connection::session() else {
                    return;
                };
                let Ok(settings) = Proxy::new(
                    &connection,
                    "org.freedesktop.portal.Desktop",
                    "/org/freedesktop/portal/desktop",
                    "org.freedesktop.portal.Settings",
                ) else {
                    return;
                };
                // ReadOne is the portal's since version 2; Ubuntu 22.04's has only Read.
                let now: zbus::Result<OwnedValue> = settings
                    .call("ReadOne", &(NAMESPACE, KEY))
                    .or_else(|_| settings.call("Read", &(NAMESPACE, KEY)));
                if let Ok(value) = now {
                    let _ = window.set_theme(theme(&value));
                }
                let Ok(changes) = settings.receive_signal("SettingChanged") else {
                    return;
                };
                for change in changes {
                    let body = change.body();
                    let Ok((namespace, key, value)) =
                        body.deserialize::<(String, String, OwnedValue)>()
                    else {
                        continue;
                    };
                    if namespace == NAMESPACE && key == KEY {
                        let _ = window.set_theme(theme(&value));
                    }
                }
            });
    }
}
