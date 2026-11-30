//! The cover, as it reaches Ocultar: chosen with ⌘O or «Escolher imagem…», pasted, or dropped from
//! Finder, Fotografias or another app, the same way as an image reaches Extrair ([`Dropped`]).

use std::path::PathBuf;

use hide_core::HideError;
use objc2::{DefinedClass, MainThreadOnly};
use objc2_app_kit::{NSDragOperation, NSModalResponseOK, NSOpenPanel, NSPasteboard};
use objc2_foundation::NSArray;
use objc2_uniform_type_identifiers::UTTypeImage;

use super::HideView;
use crate::sections::background::Bound;
use crate::sections::controls::image;
use crate::{Arrival, Dropped, ReceivedImage};

impl HideView {
    pub(super) fn choose_cover(&self) {
        if !self.takes_a_cover() {
            return;
        }
        let panel = NSOpenPanel::openPanel(self.mtm());
        // SAFETY: a constant of UniformTypeIdentifiers: any image the system opens, HEIC included.
        let types = unsafe { NSArray::from_slice(&[UTTypeImage]) };
        panel.setAllowedContentTypes(&types);
        if panel.runModal() != NSModalResponseOK {
            return;
        }
        if let Some(path) = panel.URL().and_then(|url| url.path()) {
            let image = ReceivedImage::File(PathBuf::from(path.to_string()));
            self.open_cover(image.into());
        }
    }

    /// Whether a cover can be chosen now: not while the result is shown.
    pub(super) fn takes_a_cover(&self) -> bool {
        self.ivars().flow.borrow().takes_a_cover()
    }

    /// The image on the clipboard as the cover.
    pub(super) fn paste_cover(&self) {
        if !self.takes_a_cover() {
            return;
        }
        if let Some(image) = ReceivedImage::from_pasteboard(&NSPasteboard::generalPasteboard()) {
            self.open_cover(image.into());
        }
    }

    pub(super) fn cover_drag_operation(&self, pasteboard: &NSPasteboard) -> NSDragOperation {
        if Dropped::is_offered_by(pasteboard) && self.takes_a_cover() {
            NSDragOperation::Copy
        } else {
            NSDragOperation::None
        }
    }

    /// The image dropped as the cover.
    pub(super) fn drop_cover(&self, pasteboard: &NSPasteboard) -> bool {
        if !self.takes_a_cover() {
            return false;
        }
        match Dropped::from_pasteboard(pasteboard) {
            Some(dropped) => {
                self.open_cover(dropped.receive());
                true
            }
            None => false,
        }
    }

    /// Opens what arrived as the cover, off the main thread. It replaces the cover before, and
    /// stops a hide under way.
    fn open_cover(&self, arrival: Arrival) {
        let ivars = self.ivars();
        let Some(ticket) = ivars.flow.borrow_mut().open_cover() else {
            return;
        };
        self.update();

        let this = Bound::new(self);
        let hide = ivars.hide.clone();
        std::thread::spawn(move || {
            let Ok(file) = arrival.read() else {
                // The file never reached the engine.
                this.on_main(ticket, move |view| {
                    let opened = Err(HideError::InvalidImage);
                    view.ivars().flow.borrow_mut().cover_opened(ticket, opened);
                    view.update();
                });
                return;
            };
            let opened = hide.cover(&file);
            this.on_main(ticket, move |view| {
                let shown = opened.is_ok();
                if view.ivars().flow.borrow_mut().cover_opened(ticket, opened) && shown {
                    view.ivars().cover_image.setImage(image(&file).as_deref());
                }
                view.update();
            });
        });
    }
}
