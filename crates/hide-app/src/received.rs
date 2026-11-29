//! An image that reaches the window from outside: dragged in, pasted, dropped on the Dock icon or
//! opened with «Abrir com».

use std::io;
use std::path::PathBuf;

use objc2::Message;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSImage, NSPasteboard, NSPasteboardType, NSPasteboardTypeFileURL, NSURLNSPasteboardSupport,
};
use objc2_foundation::{NSArray, NSString, NSURL};
use objc2_uniform_type_identifiers::{UTType, UTTypeImage, UTTypeJPEG, UTTypePNG, UTTypeText};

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
        let converted = types_of(pasteboard)
            .into_iter()
            .filter(|kind| is_image(kind));
        exact_types()
            .into_iter()
            .chain(converted)
            .find_map(|kind| pasteboard.dataForType(&kind))
            .map(|data| ReceivedImage::Data(data.to_vec()))
    }

    /// Whether a drag or the clipboard brings an image, a file or image data, looking only at the
    /// types it offers. A file that is no image is offered too: Extrair explains it.
    pub fn is_offered_by(pasteboard: &NSPasteboard) -> bool {
        // SAFETY: a constant of AppKit.
        let file = unsafe { NSPasteboardTypeFileURL };
        types_of(pasteboard)
            .iter()
            .any(|kind| &**kind == file || is_image(kind))
    }

    /// What a view that takes dragged images registers for: files and what NSImage reads.
    pub fn dragged_types() -> Retained<NSArray<NSPasteboardType>> {
        // SAFETY: a constant of AppKit.
        let file = unsafe { NSPasteboardTypeFileURL };
        let mut types = vec![file.retain()];
        types.extend(NSImage::imageTypes().to_vec());
        NSArray::from_retained_slice(&types)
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

/// What ⌘V, or a drop, does in Ocultar, where the message is written as well as the cover chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paste {
    /// The image becomes the cover.
    Cover,
    /// The message's text view pastes as any text does.
    Message,
    /// Nothing to paste.
    Nothing,
}

impl Paste {
    /// While the message is being written (`editing_message`), words go into it, as in any text,
    /// and what brings an image without words is the cover. A file copied in Finder brings its
    /// name as text too; that name is not what the person meant to write, so a file is the cover.
    /// When the message is not being written, only an image does anything.
    pub fn in_ocultar(pasteboard: &NSPasteboard, editing_message: bool) -> Paste {
        let types = types_of(pasteboard);
        // SAFETY: a constant of AppKit.
        let file = unsafe { NSPasteboardTypeFileURL };
        let has_file = types.iter().any(|kind| &**kind == file);
        let has_words = !has_file && types.iter().any(|kind| is_text(kind));
        let has_image = ReceivedImage::is_offered_by(pasteboard);
        if editing_message && (has_words || !has_image) {
            Paste::Message
        } else if has_image {
            Paste::Cover
        } else {
            Paste::Nothing
        }
    }
}

fn types_of(pasteboard: &NSPasteboard) -> Vec<Retained<NSPasteboardType>> {
    pasteboard
        .types()
        .map(|types| types.to_vec())
        .unwrap_or_default()
}

/// The types whose data is the image as it was written, PNG before JPEG.
fn exact_types() -> [Retained<NSString>; 2] {
    // SAFETY: constants of UniformTypeIdentifiers.
    unsafe { [UTTypePNG.identifier(), UTTypeJPEG.identifier()] }
}

fn is_image(kind: &NSString) -> bool {
    // SAFETY: a constant of UniformTypeIdentifiers.
    conforms(kind, unsafe { UTTypeImage })
}

fn is_text(kind: &NSString) -> bool {
    // SAFETY: a constant of UniformTypeIdentifiers.
    conforms(kind, unsafe { UTTypeText })
}

fn conforms(kind: &NSString, to: &UTType) -> bool {
    UTType::typeWithIdentifier(kind).is_some_and(|kind| kind.conformsToType(to))
}
