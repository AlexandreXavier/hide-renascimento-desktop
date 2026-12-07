// A window app on Windows, with no console behind it; the debug build keeps one, for its messages.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    hide_tauri::run();
}
