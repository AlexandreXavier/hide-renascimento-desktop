//! An image passed on the command line, as «Abrir com» passes it on Windows ("%1") and on Linux
//! (%F in the .desktop file), opens in Extrair. A second launch hands its command line to the window
//! already open, with the folder it was launched from.
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use hide_tauri::image_on_command_line;

fn image(arguments: &[&str], folder: &str) -> Option<PathBuf> {
    let arguments: Vec<OsString> = arguments.iter().map(OsString::from).collect();
    image_on_command_line(arguments, Path::new(folder))
}

#[test]
fn the_image_after_the_programs_name_is_opened() {
    let absolute = std::env::temp_dir().join("aberta.png");
    let absolute = absolute.to_str().unwrap();
    assert_eq!(
        image(&["hide-tauri", absolute], "/elsewhere"),
        Some(PathBuf::from(absolute))
    );
}

#[test]
fn a_relative_path_is_in_the_folder_the_app_was_launched_from() {
    let folder = std::env::temp_dir();
    let folder = folder.to_str().unwrap();
    assert_eq!(
        image(&["hide-tauri", "imagens/aberta.png"], folder),
        Some(Path::new(folder).join("imagens/aberta.png"))
    );
}

#[test]
fn no_image_when_there_is_only_the_programs_name() {
    assert_eq!(image(&["hide-tauri"], "/"), None);
    assert_eq!(image(&[], "/"), None);
}

/// The webview's own options, as a WebDriver may pass them, are not images.
#[test]
fn options_are_not_images() {
    assert_eq!(image(&["hide-tauri", "--automation"], "/"), None);
    let absolute = std::env::temp_dir().join("aberta.png");
    assert_eq!(
        image(
            &["hide-tauri", "--automation", absolute.to_str().unwrap()],
            "/"
        ),
        Some(absolute)
    );
}

#[test]
fn of_several_images_the_first_is_opened() {
    let first = std::env::temp_dir().join("um.png");
    let second = std::env::temp_dir().join("dois.png");
    assert_eq!(
        image(
            &[
                "hide-tauri",
                first.to_str().unwrap(),
                second.to_str().unwrap()
            ],
            "/"
        ),
        Some(first)
    );
}
