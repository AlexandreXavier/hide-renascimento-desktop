//! An image that reaches the window from outside: dragged in, pasted, dropped on the Dock icon or
//! opened with «Abrir com».

use std::io;
use std::path::PathBuf;
use std::ptr::NonNull;
use std::sync::{Mutex, mpsc};
use std::time::Duration;

use hide_core::Contacts;
use objc2::rc::Retained;
use objc2::runtime::AnyClass;
use objc2::{ClassType, Message};
use objc2_app_kit::{
    NSFilePromiseReceiver, NSImage, NSPasteboard, NSPasteboardType, NSPasteboardTypeFileURL,
    NSPasteboardTypeString, NSURLNSPasteboardSupport,
};
use objc2_foundation::{NSArray, NSDictionary, NSError, NSOperationQueue, NSString, NSURL};
use objc2_uniform_type_identifiers::{UTType, UTTypeImage, UTTypeJPEG, UTTypePNG, UTTypeText};

use crate::files;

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

/// What a drop brings, onto Extrair or Ocultar alike: the file itself, as Finder gives it; else
/// the file an app promises, as Fotografias and WhatsApp give a photo; else the image's data, the
/// converted image only when there is no other.
#[derive(Debug)]
pub enum Dropped {
    Image(ReceivedImage),
    /// The first file the drop promises.
    Promise(Retained<NSFilePromiseReceiver>),
}

impl Dropped {
    pub fn from_pasteboard(pasteboard: &NSPasteboard) -> Option<Dropped> {
        let image = ReceivedImage::from_pasteboard(pasteboard);
        if let Some(file @ ReceivedImage::File(_)) = image {
            return Some(Dropped::Image(file));
        }
        promised(pasteboard)
            .map(Dropped::Promise)
            .or(image.map(Dropped::Image))
    }

    /// Whether a drag brings an image, a file or a promise of one, looking only at the types it
    /// offers.
    pub fn is_offered_by(pasteboard: &NSPasteboard) -> bool {
        ReceivedImage::is_offered_by(pasteboard) || Self::promises_a_file(pasteboard)
    }

    /// Whether a drag promises a file, looking only at the types it offers.
    pub fn promises_a_file(pasteboard: &NSPasteboard) -> bool {
        let promises = NSFilePromiseReceiver::readableDraggedTypes().to_vec();
        types_of(pasteboard)
            .iter()
            .any(|kind| promises.contains(kind))
    }

    /// What a view that takes dropped images registers for: files, what NSImage reads, and
    /// promises of files.
    pub fn dragged_types() -> Retained<NSArray<NSPasteboardType>> {
        let mut types = ReceivedImage::dragged_types().to_vec();
        types.extend(NSFilePromiseReceiver::readableDraggedTypes().to_vec());
        NSArray::from_retained_slice(&types)
    }

    /// What the drop brings, to be read off the main thread. A promise is asked for its file now,
    /// while the drop is under way: the app it came from writes it into a folder of the app's
    /// temporary folder, removed once it is read.
    pub fn receive(self) -> Arrival {
        match self {
            Dropped::Image(image) => Arrival::Image(image),
            Dropped::Promise(promise) => match files::new_folder(&received_root()) {
                Ok(folder) => Arrival::Promised(PromisedFile::receive(&promise, folder)),
                Err(error) => Arrival::Failed(error.kind()),
            },
        }
    }

    /// Removes every file a promise left, for when the app opens and quits.
    pub fn discard_left_over() {
        let _ = std::fs::remove_dir_all(received_root());
    }
}

/// An image on its way in, which can be read on any thread.
#[derive(Debug)]
pub enum Arrival {
    Image(ReceivedImage),
    Promised(PromisedFile),
    /// There was nowhere to receive a promised file.
    Failed(io::ErrorKind),
}

impl From<ReceivedImage> for Arrival {
    fn from(image: ReceivedImage) -> Self {
        Arrival::Image(image)
    }
}

impl Arrival {
    /// The bytes of the image. A file can be large, and a promised one is still on its way: read
    /// it off the main thread.
    pub fn read(self) -> io::Result<Vec<u8>> {
        match self {
            Arrival::Image(image) => image.read(),
            Arrival::Promised(file) => file.read(),
            Arrival::Failed(kind) => Err(kind.into()),
        }
    }
}

/// The file a promise brings, written by the app it came from into `folder`.
#[derive(Debug)]
pub struct PromisedFile {
    folder: PathBuf,
    received: mpsc::Receiver<Option<PathBuf>>,
}

impl PromisedFile {
    /// How long the app the file comes from has to write it.
    const WAIT: Duration = Duration::from_secs(120);

    fn receive(promise: &NSFilePromiseReceiver, folder: PathBuf) -> PromisedFile {
        let (sender, received) = mpsc::channel::<Option<PathBuf>>();
        let sender = Mutex::new(Some(sender));
        // The reader runs on the queue given, once the file is there (or could not be).
        let reader = block2::RcBlock::new(move |url: NonNull<NSURL>, error: *mut NSError| {
            // SAFETY: AppKit gives the URL of the file received.
            let url = unsafe { url.as_ref() };
            let path = error
                .is_null()
                .then(|| url.path())
                .flatten()
                .map(|path| PathBuf::from(path.to_string()));
            if let Some(sender) = sender.lock().ok().and_then(|mut s| s.take()) {
                let _ = sender.send(path);
            }
        });
        let destination = NSURL::fileURLWithPath(&NSString::from_str(&folder.to_string_lossy()));
        // SAFETY: no options; the reader takes the URL and the error, on a queue of its own.
        unsafe {
            promise.receivePromisedFilesAtDestination_options_operationQueue_reader(
                &destination,
                &NSDictionary::new(),
                &NSOperationQueue::new(),
                &reader,
            );
        }
        PromisedFile { folder, received }
    }

    /// Waits for the file, reads it, and removes it.
    fn read(self) -> io::Result<Vec<u8>> {
        let file = self.received.recv_timeout(Self::WAIT).ok().flatten();
        let bytes = file
            .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
            .and_then(std::fs::read);
        let _ = std::fs::remove_dir_all(&self.folder);
        bytes
    }
}

/// Where promised files are received, one folder for each.
fn received_root() -> PathBuf {
    std::env::temp_dir().join("Recebidas")
}

/// The first file a drop promises.
fn promised(pasteboard: &NSPasteboard) -> Option<Retained<NSFilePromiseReceiver>> {
    let classes: [&AnyClass; 1] = [NSFilePromiseReceiver::class()];
    // SAFETY: the pasteboard makes objects of the classes given, with no options.
    let objects =
        unsafe { pasteboard.readObjectsForClasses_options(&NSArray::from_slice(&classes), None) }?;
    objects
        .to_vec()
        .into_iter()
        .find_map(|object| object.downcast::<NSFilePromiseReceiver>().ok())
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

/// A field of «Adicionar contacto».
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormField {
    Code,
    Name,
}

/// What ⌘V, or a drop, does in «Adicionar contacto», where a code and a name are typed and an
/// image is read for the QR of a code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormPaste {
    /// The image's QR is read.
    Qr,
    /// The field pastes as any text field does.
    Text,
    /// Nothing to paste.
    Nothing,
}

impl FormPaste {
    /// A file or an image is read for its QR, except for words that belong in `field`, the one
    /// being typed in: in the code, words that hold a code (a link copied with a picture of it);
    /// in the name, any words. A file copied in Finder brings its name as text too, and is read
    /// all the same. Outside the fields only an image does anything.
    pub fn of(pasteboard: &NSPasteboard, field: Option<FormField>) -> FormPaste {
        if !ReceivedImage::is_offered_by(pasteboard) {
            return match field {
                Some(_) => FormPaste::Text,
                None => FormPaste::Nothing,
            };
        }
        // SAFETY: constants of AppKit.
        let (file, text) = unsafe { (NSPasteboardTypeFileURL, NSPasteboardTypeString) };
        let has_file = types_of(pasteboard).iter().any(|kind| &**kind == file);
        let words = pasteboard
            .stringForType(text)
            .filter(|_| !has_file)
            .map(|words| words.to_string());
        let belong = match (field, words) {
            (Some(FormField::Code), Some(words)) => Contacts::contains_code(&words),
            (Some(FormField::Name), Some(words)) => !words.trim().is_empty(),
            _ => false,
        };
        if belong {
            FormPaste::Text
        } else {
            FormPaste::Qr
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
