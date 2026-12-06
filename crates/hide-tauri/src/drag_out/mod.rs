//! The result of Ocultar dragged out of the window, to the WhatsApp, a browser or a folder: code
//! of the app's own (tauri-plugin-drag 2.1.1 does not build with Tauri 2.13 on Linux).

#[cfg(any(target_os = "linux", test))]
mod runtime_file;
