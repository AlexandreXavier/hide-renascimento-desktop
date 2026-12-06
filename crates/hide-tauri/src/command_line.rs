//! An image passed on the command line, as «Abrir com» passes it: "%1" on Windows, %F in the
//! .desktop file on Linux. It opens in Extrair, on the first launch as on any launch after it, whose
//! command line the window already open receives.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The image on the command line `arguments`, the program's name first: the first argument that is
/// not an option, relative to `folder`, the one the program was launched from.
pub fn image_on_command_line(
    arguments: impl IntoIterator<Item = OsString>,
    folder: &Path,
) -> Option<PathBuf> {
    arguments
        .into_iter()
        .skip(1)
        .find(|argument| !argument.to_string_lossy().starts_with('-'))
        .map(|argument| folder.join(argument))
}
