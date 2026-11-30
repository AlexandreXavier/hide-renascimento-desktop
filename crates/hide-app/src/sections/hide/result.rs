//! The result of Ocultar, and the ways it leaves the app as a PNG: «Guardar…» (⌘S), dragged out
//! of the window, «Copiar» (⌘C) or «Partilhar». The app writes the image only where the person
//! saves or drops it, and for Partilhar a copy in its temporary folder, removed when the result
//! goes ([`Sharing`]).

use objc2::rc::Weak;
use objc2::{DefinedClass, MainThreadOnly, Message};
use objc2_app_kit::{NSModalResponseOK, NSPasteboard, NSPasteboardTypePNG, NSSavePanel, NSView};
use objc2_foundation::{NSArray, NSData, NSString};
use objc2_uniform_type_identifiers::UTTypePNG;

use super::HideView;
use crate::Sharing;
use crate::files;
use crate::sections::controls::image;
use crate::sections::dragged_out::DraggedPng;
use crate::text::{format, number, tr};

impl HideView {
    /// The result the flow now has, shown: the image, its size, and what to do with it.
    pub(super) fn show_result(&self) {
        let ivars = self.ivars();
        let Some(png) = self.result_png() else {
            return;
        };
        let size = ivars.flow.borrow().result().map(|hidden| hidden.size);
        if let Some(size) = size {
            ivars.result_size.setStringValue(&format(
                &tr(
                    "%@ × %@ px. Envie-a como fotografia: a mensagem resiste ao envio, mas perde-se se a imagem for recortada, editada ou redimensionada.",
                ),
                &[number(size.width), number(size.height)],
            ));
        }
        ivars.result_image.setImage(image(&png).as_deref());
        ivars.result_image.set_png(Some(DraggedPng {
            png,
            name: files::result_name(),
        }));
        self.discard_sharing();
        ivars.copy.setTitle(&tr("Copiar"));
        ivars.save_failure.setHidden(true);
        // Editar → Copiar (⌘C) reaches the section.
        if let Some(window) = self.window() {
            window.makeFirstResponder(Some(self));
        }
    }

    /// What the window shows of a result gone: no image to drag, no copy to share.
    pub(super) fn discard_result(&self) {
        let ivars = self.ivars();
        ivars.result_image.setImage(None);
        ivars.result_image.set_png(None);
        self.discard_sharing();
    }

    /// The PNG of the result shown, for whatever takes it out of the app, which then calls
    /// [`Self::delivered`].
    fn result_png(&self) -> Option<Vec<u8>> {
        self.ivars()
            .flow
            .borrow()
            .result()
            .map(|hidden| hidden.png.clone())
    }

    /// «Guardar…»: the PNG itself, named «imagem.png» in the language of the app.
    pub(super) fn save_result(&self) {
        let Some(png) = self.result_png() else {
            return;
        };
        let panel = NSSavePanel::savePanel(self.mtm());
        // SAFETY: a constant of UniformTypeIdentifiers.
        let types = unsafe { NSArray::from_slice(&[UTTypePNG]) };
        panel.setAllowedContentTypes(&types);
        panel.setNameFieldStringValue(&NSString::from_str(&files::result_name()));
        if panel.runModal() != NSModalResponseOK {
            return;
        }
        let Some(path) = panel.URL().and_then(|url| url.path()) else {
            return;
        };
        let saved = std::fs::write(path.to_string(), png).is_ok();
        self.ivars().save_failure.setHidden(saved);
        if saved {
            self.delivered();
        }
    }

    /// «Copiar» and Editar → Copiar (⌘C): the PNG on the clipboard, and nothing else.
    pub(super) fn copy_result(&self) {
        let Some(png) = self.result_png() else {
            return;
        };
        let pasteboard = NSPasteboard::generalPasteboard();
        pasteboard.clearContents();
        // SAFETY: a constant of AppKit.
        let copied = pasteboard.setData_forType(Some(&NSData::with_bytes(&png)), unsafe {
            NSPasteboardTypePNG
        });
        if copied {
            self.ivars().copy.setTitle(&tr("Copiado"));
            self.delivered();
        }
    }

    /// «Partilhar»: the services that take the PNG file, under the button. The image has left
    /// only once a service says it shared it, if it is still the result shown.
    pub(super) fn share_result(&self, button: &NSView) {
        let Some(png) = self.result_png() else {
            return;
        };
        self.discard_sharing();
        let weak = Weak::from_retained(&self.retain());
        let ticket = self.ivars().flow.borrow().ticket();
        let shared = move || {
            if let Some(view) = weak.load() {
                view.ivars().flow.borrow_mut().delivered_for(ticket);
                view.update();
            }
        };
        if let Ok(sharing) = Sharing::new(&png, shared, self.mtm()) {
            sharing.show(button);
            self.ivars().sharing.replace(Some(sharing));
        }
    }

    /// The copy Partilhar wrote, removed.
    fn discard_sharing(&self) {
        if let Some(sharing) = self.ivars().sharing.take() {
            sharing.discard();
        }
    }

    /// The result left the app (saved, dragged out or copied): from now on, closing it starts a
    /// new message, and «Nova mensagem» is there.
    pub(super) fn delivered(&self) {
        self.ivars().flow.borrow_mut().delivered();
        self.update();
    }

    /// «Fechar» on the result. Once the image has left the app, Ocultar starts again from
    /// nothing; before that, the cover and the message are kept to be changed.
    pub(super) fn close_result(&self) {
        let started_over = self.ivars().flow.borrow_mut().close_result();
        if started_over {
            self.start_over();
        } else {
            self.update();
        }
    }
}
