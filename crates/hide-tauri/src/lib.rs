//! HIDE para Windows and HIDE para Linux: one window with Ocultar, Extrair and Contactos, in the
//! system's webview (ADR-0006). The interface is in `ui/`, plain TypeScript built by Vite into
//! `ui/dist`, which is embedded in the app: the webview loads nothing else (ADR-0009).
#![forbid(unsafe_code)]

use tauri::Url;

/// Whether `url` is one of the app's own files, the only pages the webview may show. Tauri serves
/// them at tauri://localhost on Linux and at http://tauri.localhost on Windows.
pub fn is_own_page(url: &Url) -> bool {
    let host = match url.scheme() {
        "tauri" => "localhost",
        "http" | "https" => "tauri.localhost",
        _ => return false,
    };
    url.host_str() == Some(host)
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
}

/// Opens the window and runs the app until it is closed.
pub fn run() {
    tauri::Builder::default()
        .plugin(own_pages())
        .run(tauri::generate_context!())
        .expect("HIDE could not start");
}

/// Keeps every webview on the app's own pages: a link or a redirection elsewhere is not followed.
fn own_pages<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri::plugin::Builder::new("own-pages")
        .on_navigation(|_, url| is_own_page(url))
        .build()
}
