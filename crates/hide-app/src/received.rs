//! An image that reaches the window from outside: dragged in, pasted, dropped on the Dock icon or
//! opened with «Abrir com».

use std::io;
use std::path::PathBuf;

use objc2::rc::Retained;
use objc2_app_kit::{NSPasteboard, NSURLNSPasteboardSupport};
use objc2_foundation::{NSString, NSURL};
use objc2_uniform_type_identifiers::{UTType, UTTypeImage, UTTypeJPEG, UTTypePNG};

/// An image as it reached the app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReceivedImage {
    /// The file itself, read as it is.
    File(PathBuf),
    /// The data of the image, as the app it came from put it on the pasteboard.
    Data(Vec<u8>),
}

impl ReceivedImage {
    /// The image a drag or the clipboard brings: the file itself, else its PNG or JPEG data, and
    /// the image converted by the app it came from (a TIFF, say) only when there is no other.
    pub fn from_pasteboard(pasteboard: &NSPasteboard) -> Option<ReceivedImage> {
        if let Some(url) = NSURL::URLFromPasteboard(pasteboard).filter(|url| url.isFileURL()) {
            return Self::from_url(&url);
        }
        let types = pasteboard.types().map(|types| types.to_vec()).unwrap_or_default();
        let converted = types.into_iter().filter(|kind| is_image(kind));
        exact_types()
            .into_iter()
            .chain(converted)
            .find_map(|kind| pasteboard.dataForType(&kind))
            .map(|data| ReceivedImage::Data(data.to_vec()))
    }

    /// The file at a file URL, as «Abrir com» and the Dock give it.
    pub fn from_url(url: &NSURL) -> Option<ReceivedImage> {
        let path = url.filePathURL()?.path()?;
        Some(ReceivedImage::File(PathBuf::from(path.to_string())))
    }

    /// The bytes of the image, read from the file if it is one. A file can be large: read it off
    /// the main thread.
    pub fn read(self) -> io::Result<Vec<u8>> {
        match self {
            ReceivedImage::File(path) => std::fs::read(path),
            ReceivedImage::Data(data) => Ok(data),
        }
    }
}

/// The types whose data is the image as it was written, PNG before JPEG.
fn exact_types() -> [Retained<NSString>; 2] {
    // SAFETY: constants of UniformTypeIdentifiers.
    unsafe { [UTTypePNG.identifier(), UTTypeJPEG.identifier()] }
}

fn is_image(kind: &NSString) -> bool {
    // SAFETY: a constant of UniformTypeIdentifiers.
    let image = unsafe { UTTypeImage };
    UTType::typeWithIdentifier(kind).is_some_and(|kind| kind.conformsToType(image))
}
