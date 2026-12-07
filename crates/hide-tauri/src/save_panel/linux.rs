//! «Guardar…» on Linux: GTK's native file chooser, which is the desktop portal's where there is
//! one. On the main thread, modal to the window.

use std::path::PathBuf;

use gtk::prelude::*;

/// The place the person chose for the PNG, proposed as `name`, over `window`.
pub(super) fn panel(window: &tauri::WebviewWindow, name: &str) -> Option<PathBuf> {
    let parent = window.gtk_window().ok()?;
    let chooser = gtk::FileChooserNative::new(
        None,
        Some(&parent),
        gtk::FileChooserAction::Save,
        None,
        None,
    );
    chooser.set_do_overwrite_confirmation(true);
    chooser.set_current_name(name);
    let png = gtk::FileFilter::new();
    png.set_name(Some("PNG"));
    png.add_mime_type("image/png");
    png.add_pattern("*.png");
    chooser.add_filter(png);
    let chosen = (chooser.run() == gtk::ResponseType::Accept)
        .then(|| chooser.filename())
        .flatten();
    chooser.destroy();
    chosen
}
