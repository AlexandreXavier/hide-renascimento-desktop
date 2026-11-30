//! The QR of another person's code, read in an image: chosen with «Ler QR de uma imagem…» or ⌘O,
//! pasted with ⌘V (a screenshot, say) or dropped from Finder, Fotografias or another app, the same
//! way as an image reaches Extrair ([`Dropped`]).
//!
//! The image is read on a thread of its own; the code goes into the form on the main thread, unless
//! meanwhile a newer image came, something was typed in the code or the form was closed.

use std::path::PathBuf;

use hide_core::{HideError, QrReader};
use hide_macos::ImageIODecoder;
use objc2::{DefinedClass, MainThreadOnly};
use objc2_app_kit::{NSDragOperation, NSModalResponseOK, NSOpenPanel, NSPasteboard};
use objc2_foundation::{NSArray, NSString};
use objc2_uniform_type_identifiers::UTTypeImage;

use super::AddContactForm;
use crate::sections::background::{Answers, Bound};
use crate::text::tr;
use crate::{Arrival, Dropped, FormPaste, ReceivedImage};

impl Answers for AddContactForm {
    /// Which image is being read.
    type Ticket = u64;

    fn is_current(&self, ticket: &u64) -> bool {
        self.ivars().reading.get() == *ticket && !self.isHidden()
    }
}

impl AddContactForm {
    pub(in crate::sections) fn choose_qr_image(&self) {
        let panel = NSOpenPanel::openPanel(self.mtm());
        // SAFETY: a constant of UniformTypeIdentifiers: any image the system opens.
        let types = unsafe { NSArray::from_slice(&[UTTypeImage]) };
        panel.setAllowedContentTypes(&types);
        if panel.runModal() != NSModalResponseOK {
            return;
        }
        if let Some(path) = panel.URL().and_then(|url| url.path()) {
            let image = ReceivedImage::File(PathBuf::from(path.to_string()));
            self.read_qr(image.into());
        }
    }

    /// Whether ⌘V outside the fields has an image to read.
    pub(in crate::sections) fn can_paste_qr(&self) -> bool {
        FormPaste::of(&NSPasteboard::generalPasteboard(), None) == FormPaste::Qr
    }

    /// The image on the clipboard.
    pub(in crate::sections) fn paste_qr(&self) {
        if let Some(image) = ReceivedImage::from_pasteboard(&NSPasteboard::generalPasteboard()) {
            self.read_qr(image.into());
        }
    }

    pub(super) fn qr_drag_operation(&self, pasteboard: &NSPasteboard) -> NSDragOperation {
        if Dropped::is_offered_by(pasteboard) {
            NSDragOperation::Copy
        } else {
            NSDragOperation::None
        }
    }

    /// The image dropped.
    pub(super) fn drop_qr(&self, pasteboard: &NSPasteboard) -> bool {
        match Dropped::from_pasteboard(pasteboard) {
            Some(dropped) => {
                self.read_qr(dropped.receive());
                true
            }
            None => false,
        }
    }

    /// An image being read is no longer wanted. Returns the ticket of the next one.
    pub(super) fn stop_reading(&self) -> u64 {
        let ivars = self.ivars();
        let next = ivars.reading.get() + 1;
        ivars.reading.set(next);
        ivars.code_hint.setStringValue(&super::hint());
        next
    }

    /// Reads the QR of what arrived, off the main thread. The code in it goes into the form, as
    /// one pasted whole; an image without one is explained, and the form keeps what it had.
    fn read_qr(&self, arrival: Arrival) {
        let ivars = self.ivars();
        let ticket = self.stop_reading();
        ivars.code_problem.setHidden(true);
        ivars.code_hint.setStringValue(&tr("A ler o QR…"));
        ivars.code_hint.setHidden(false);

        let this = Bound::new(self);
        std::thread::spawn(move || {
            let read = match arrival.read() {
                Ok(file) => QrReader::new(ImageIODecoder).code_in(&file),
                // The file never reached the engine.
                Err(_) => Err(HideError::InvalidImage),
            };
            this.on_main(ticket, move |form| form.qr_read(read));
        });
    }

    fn qr_read(&self, read: Result<String, HideError>) {
        let ivars = self.ivars();
        match read {
            Ok(text) => {
                ivars.code.setStringValue(&NSString::from_str(&text));
                ivars.code_length.set(ivars.code.stringValue().length());
                self.check_code(true);
            }
            Err(problem) => self.show_problem(Some(problem), ""),
        }
    }
}
