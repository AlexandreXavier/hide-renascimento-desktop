//! The clipboard of Linux, through GTK, the same on X11 and on Wayland. A file copied in the file
//! manager is a `text/uri-list`; browsers put the image's `image/png`, and some apps the
//! `image/jpeg`, beside other forms converted from it (`image/bmp`, `image/tiff`…).
//!
//! GTK runs on the main thread, and only there: every call here is made on it.

use std::path::PathBuf;

use gtk::{gdk, glib};

use super::{Offer, Original};

/// The clipboard and the forms it offers.
pub(crate) struct SystemClipboard {
    clipboard: gtk::Clipboard,
    targets: Vec<String>,
}

impl SystemClipboard {
    /// The clipboard as it is now. On the main thread only.
    pub(crate) fn open() -> Option<Self> {
        let clipboard = gtk::Clipboard::get(&gdk::SELECTION_CLIPBOARD);
        let targets = clipboard
            .wait_for_targets()
            .unwrap_or_default()
            .into_iter()
            .map(|target| target.name().to_string())
            .collect();
        Some(SystemClipboard { clipboard, targets })
    }

    fn offers(&self, target: &str) -> bool {
        self.targets.iter().any(|offered| offered == target)
    }

    fn data(&self, target: &str) -> Option<Vec<u8>> {
        if !self.offers(target) {
            return None;
        }
        let data = self
            .clipboard
            .wait_for_contents(&gdk::Atom::intern(target))?
            .data();
        (!data.is_empty()).then_some(data)
    }
}

impl Offer for SystemClipboard {
    fn files(&mut self) -> Vec<PathBuf> {
        if !self.offers("text/uri-list") {
            return Vec::new();
        }
        // Only files of this PC: a browser may offer the address of the image on the web.
        self.clipboard
            .wait_for_uris()
            .iter()
            .filter_map(|uri| glib::filename_from_uri(uri).ok())
            .map(|(path, _host)| path)
            .collect()
    }

    fn original(&mut self, form: Original) -> Option<Vec<u8>> {
        match form {
            Original::Png => self.data("image/png"),
            Original::Jpeg => self.data("image/jpeg"),
        }
    }

    fn converted(&mut self) -> Option<Vec<u8>> {
        let other = self
            .targets
            .iter()
            .find(|target| target.starts_with("image/"))?
            .clone();
        self.data(&other)
    }
}
