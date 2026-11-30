//! An image dragged or pasted into the window, as the pasteboard brings it: the file itself or its
//! PNG or JPEG data, and the converted image only when there is no other.
//!
//! Each test writes to a pasteboard of its own, as the app it came from would, never to the one
//! the person copies with.

use std::path::{Path, PathBuf};

use hide_app::{Dropped, FormField, FormPaste, Paste, ReceivedImage};
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_app_kit::{
    NSFilePromiseProvider, NSPasteboard, NSPasteboardItem, NSPasteboardTypeFileURL,
    NSPasteboardTypePNG, NSPasteboardTypeString, NSPasteboardTypeTIFF, NSPasteboardWriting,
};
use objc2_foundation::{NSArray, NSData, NSString, NSURL};

/// The link of a code (NIP-19's example).
const LINK: &str = "https://app.hideapp.uk/#contacto=npub10elfcs4fr0l0r8af98jlmgdh9c8tcxjvz9qkw038js35mp4dma8qzvjptg";

/// A pasteboard of its own, with one item holding `data` for each type.
fn pasteboard(data: &[(&NSString, &[u8])]) -> Retained<NSPasteboard> {
    let pasteboard = NSPasteboard::pasteboardWithUniqueName();
    pasteboard.clearContents();
    let item = NSPasteboardItem::new();
    for (kind, bytes) in data {
        item.setData_forType(&NSData::with_bytes(bytes), kind);
    }
    let items =
        NSArray::from_retained_slice(&[ProtocolObject::<dyn NSPasteboardWriting>::from_retained(
            item,
        )]);
    assert!(pasteboard.writeObjects(&items));
    pasteboard
}

/// A pasteboard of its own with what Fotografias or WhatsApp put when a photo is dragged: the
/// promise of its file, and beside it `data` for each type (the converted image, say).
fn promising(data: &[(&NSString, &[u8])]) -> Retained<NSPasteboard> {
    let pasteboard = NSPasteboard::pasteboardWithUniqueName();
    pasteboard.clearContents();
    let promise = NSFilePromiseProvider::new();
    promise.setFileType(&NSString::from_str("public.jpeg"));
    let item = NSPasteboardItem::new();
    for (kind, bytes) in data {
        item.setData_forType(&NSData::with_bytes(bytes), kind);
    }
    let items = NSArray::from_retained_slice(&[
        ProtocolObject::<dyn NSPasteboardWriting>::from_retained(promise),
        ProtocolObject::<dyn NSPasteboardWriting>::from_retained(item),
    ]);
    assert!(pasteboard.writeObjects(&items));
    pasteboard
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../hide-macos/tests/fixtures/web")
        .join(name)
        .canonicalize()
        .unwrap()
}

fn file_url(path: &Path) -> Vec<u8> {
    let url = NSURL::fileURLWithPath(&NSString::from_str(path.to_str().unwrap()));
    url.absoluteString().unwrap().to_string().into_bytes()
}

/// What Finder puts when a file is dragged or copied: the file and its icon.
#[test]
fn a_file_from_finder_is_read_as_the_file_not_its_icon() {
    let path = fixture("aberta.png");
    // SAFETY: constants of AppKit.
    let (url, tiff) = unsafe { (NSPasteboardTypeFileURL, NSPasteboardTypeTIFF) };
    let pasteboard = pasteboard(&[(url, &file_url(&path)), (tiff, b"II*\0icon")]);

    assert_eq!(
        ReceivedImage::from_pasteboard(&pasteboard),
        Some(ReceivedImage::File(path))
    );
}

/// What an app that copies an image puts: the converted TIFF first, its PNG after.
#[test]
fn the_png_data_is_read_rather_than_the_converted_image() {
    // SAFETY: constants of AppKit.
    let (tiff, png) = unsafe { (NSPasteboardTypeTIFF, NSPasteboardTypePNG) };
    let pasteboard = pasteboard(&[(tiff, b"II*\0converted"), (png, b"\x89PNG original")]);

    assert_eq!(
        ReceivedImage::from_pasteboard(&pasteboard),
        Some(ReceivedImage::Data(b"\x89PNG original".to_vec()))
    );
}

/// What a photo copied from a conversation may put: the JPEG as it was sent, and a TIFF.
#[test]
fn the_jpeg_data_is_read_rather_than_the_converted_image() {
    // SAFETY: a constant of AppKit.
    let tiff = unsafe { NSPasteboardTypeTIFF };
    let jpeg = NSString::from_str("public.jpeg");
    let pasteboard = pasteboard(&[(tiff, b"II*\0converted"), (&jpeg, b"\xff\xd8 as sent")]);

    assert_eq!(
        ReceivedImage::from_pasteboard(&pasteboard),
        Some(ReceivedImage::Data(b"\xff\xd8 as sent".to_vec()))
    );
}

/// What an app that only gives a converted image puts. Extrair explains it is no PNG or JPEG;
/// Ocultar can still take it as a cover.
#[test]
fn the_converted_image_is_read_when_there_is_no_other() {
    // SAFETY: a constant of AppKit.
    let tiff = unsafe { NSPasteboardTypeTIFF };
    let text = NSString::from_str("public.utf8-plain-text");
    let pasteboard = pasteboard(&[(&text, b"a caption"), (tiff, b"II*\0converted")]);

    assert_eq!(
        ReceivedImage::from_pasteboard(&pasteboard),
        Some(ReceivedImage::Data(b"II*\0converted".to_vec()))
    );
}

#[test]
fn text_alone_brings_no_image() {
    let text = NSString::from_str("public.utf8-plain-text");
    let pasteboard = pasteboard(&[(&text, b"a link to a contact")]);

    assert_eq!(ReceivedImage::from_pasteboard(&pasteboard), None);
}

/// Editar → Colar is offered when the clipboard has an image, without reading its data.
#[test]
fn an_image_is_offered_by_a_file_or_any_image_data_but_not_by_text() {
    // SAFETY: constants of AppKit.
    let (url, tiff, png) = unsafe {
        (
            NSPasteboardTypeFileURL,
            NSPasteboardTypeTIFF,
            NSPasteboardTypePNG,
        )
    };
    let file = file_url(&fixture("aberta.png"));
    let text = NSString::from_str("public.utf8-plain-text");

    assert!(ReceivedImage::is_offered_by(&pasteboard(&[(url, &file)])));
    assert!(ReceivedImage::is_offered_by(&pasteboard(&[(
        png, b"\x89PNG"
    )])));
    assert!(ReceivedImage::is_offered_by(&pasteboard(&[(
        tiff, b"II*\0"
    )])));
    assert!(!ReceivedImage::is_offered_by(&pasteboard(&[(
        &text, b"ok"
    )])));
}

#[test]
fn a_received_file_is_read_as_it_is_on_disk() {
    let path = fixture("aberta-recomprimida.jpg");
    let on_disk = std::fs::read(&path).unwrap();

    assert_eq!(ReceivedImage::File(path).read().unwrap(), on_disk);
    assert_eq!(
        ReceivedImage::Data(b"\xff\xd8 as sent".to_vec())
            .read()
            .unwrap(),
        b"\xff\xd8 as sent"
    );
}

#[test]
fn a_file_that_is_gone_cannot_be_read() {
    let gone = fixture("aberta.png").with_file_name("apagada.png");
    assert!(ReceivedImage::File(gone).read().is_err());
}

// A drop, in Extrair and in Ocultar alike: the file itself, else the file an app promises, else
// the image's data.

/// Fotografias and WhatsApp promise the photo's file, with a converted image beside it.
#[test]
fn a_promised_file_is_received_rather_than_the_converted_image() {
    // SAFETY: a constant of AppKit.
    let tiff = unsafe { NSPasteboardTypeTIFF };
    let photos = promising(&[(tiff, b"II*\0converted")]);

    assert!(Dropped::is_offered_by(&photos));
    assert!(matches!(
        Dropped::from_pasteboard(&photos),
        Some(Dropped::Promise(_))
    ));
}

#[test]
fn the_file_itself_comes_before_a_promise() {
    // SAFETY: a constant of AppKit.
    let url = unsafe { NSPasteboardTypeFileURL };
    let path = fixture("aberta.png");
    let finder = promising(&[(url, &file_url(&path))]);

    assert!(matches!(
        Dropped::from_pasteboard(&finder),
        Some(Dropped::Image(ReceivedImage::File(file))) if file == path
    ));
}

#[test]
fn without_a_promise_a_drop_is_the_image_the_pasteboard_brings() {
    // SAFETY: constants of AppKit.
    let (tiff, png) = unsafe { (NSPasteboardTypeTIFF, NSPasteboardTypePNG) };
    let image = pasteboard(&[(tiff, b"II*\0converted"), (png, b"\x89PNG original")]);
    let text = NSString::from_str("public.utf8-plain-text");

    assert!(matches!(
        Dropped::from_pasteboard(&image),
        Some(Dropped::Image(ReceivedImage::Data(data))) if data == b"\x89PNG original"
    ));
    assert!(Dropped::from_pasteboard(&pasteboard(&[(&text, b"ok")])).is_none());
    assert!(!Dropped::is_offered_by(&pasteboard(&[(&text, b"ok")])));
}

/// The views that take drops register for promises too.
#[test]
fn the_dragged_types_include_promises() {
    let types: Vec<String> = Dropped::dragged_types()
        .to_vec()
        .iter()
        .map(|kind| kind.to_string())
        .collect();
    let promises: Vec<String> = objc2_app_kit::NSFilePromiseReceiver::readableDraggedTypes()
        .to_vec()
        .iter()
        .map(|kind| kind.to_string())
        .collect();
    assert!(
        promises.iter().all(|kind| types.contains(kind)),
        "{types:?}"
    );
    assert!(types.contains(&"public.file-url".to_owned()));
}

// What ⌘V (or a drop) does in Ocultar, where the message is written as well as the cover chosen.
//
// The rule: while the message is being written, words on the clipboard go into the message, as in
// any text; everything else that brings an image is the cover. A file copied in Finder brings its
// name as text too, but that name is not what the person meant to write: a file is the cover.
// When the message is not being written, only an image does anything.

#[test]
fn an_image_alone_is_the_cover_while_the_message_is_written_or_not() {
    // SAFETY: a constant of AppKit.
    let png = unsafe { NSPasteboardTypePNG };
    let image = pasteboard(&[(png, b"\x89PNG")]);

    assert_eq!(Paste::in_ocultar(&image, true), Paste::Cover);
    assert_eq!(Paste::in_ocultar(&image, false), Paste::Cover);
}

#[test]
fn words_go_into_the_message_being_written_even_with_an_image() {
    // SAFETY: constants of AppKit.
    let (text, tiff) = unsafe { (NSPasteboardTypeString, NSPasteboardTypeTIFF) };
    let words = pasteboard(&[(text, b"Ola")]);
    let words_and_image = pasteboard(&[(text, b"a caption"), (tiff, b"II*\0")]);

    assert_eq!(Paste::in_ocultar(&words, true), Paste::Message);
    assert_eq!(Paste::in_ocultar(&words_and_image, true), Paste::Message);
}

#[test]
fn words_and_an_image_are_the_cover_when_the_message_is_not_being_written() {
    // SAFETY: constants of AppKit.
    let (text, tiff) = unsafe { (NSPasteboardTypeString, NSPasteboardTypeTIFF) };
    let words_and_image = pasteboard(&[(text, b"a caption"), (tiff, b"II*\0")]);

    assert_eq!(Paste::in_ocultar(&words_and_image, false), Paste::Cover);
}

/// Finder copies a file as the file, its icon and its name.
#[test]
fn a_file_copied_in_finder_is_the_cover_even_while_the_message_is_written() {
    // SAFETY: constants of AppKit.
    let (url, tiff, text) = unsafe {
        (
            NSPasteboardTypeFileURL,
            NSPasteboardTypeTIFF,
            NSPasteboardTypeString,
        )
    };
    let file = file_url(&fixture("aberta.png"));
    let finder = pasteboard(&[(url, &file), (tiff, b"II*\0icon"), (text, b"aberta.png")]);

    assert_eq!(Paste::in_ocultar(&finder, true), Paste::Cover);
}

#[test]
fn words_alone_do_nothing_when_the_message_is_not_being_written() {
    // SAFETY: a constant of AppKit.
    let text = unsafe { NSPasteboardTypeString };
    let words = pasteboard(&[(text, b"Ola")]);

    assert_eq!(Paste::in_ocultar(&words, false), Paste::Nothing);
}

/// With nothing to paste, the message's own text view says what it can do.
#[test]
fn an_empty_clipboard_is_left_to_the_message_being_written() {
    let empty = NSPasteboard::pasteboardWithUniqueName();
    empty.clearContents();

    assert_eq!(Paste::in_ocultar(&empty, true), Paste::Message);
    assert_eq!(Paste::in_ocultar(&empty, false), Paste::Nothing);
}

// What ⌘V (or a drop) does in «Adicionar contacto», whose fields take typed text and whose image is
// read for its QR.
//
// The rule: a file or an image is read for its QR, except for words that belong in the field: in
// the code, words that hold a code; in the name, any words.

/// A screenshot on the clipboard (⌃⇧⌘4): the PNG and the TIFF, no words.
#[test]
fn a_screenshot_is_read_for_its_qr_in_either_field_or_outside_them() {
    // SAFETY: constants of AppKit.
    let (png, tiff) = unsafe { (NSPasteboardTypePNG, NSPasteboardTypeTIFF) };
    let screenshot = pasteboard(&[(png, b"\x89PNG"), (tiff, b"II*\0")]);

    for field in [Some(FormField::Code), Some(FormField::Name), None] {
        assert_eq!(
            FormPaste::of(&screenshot, field),
            FormPaste::Qr,
            "{field:?}"
        );
    }
}

#[test]
fn a_link_or_a_code_goes_into_the_field() {
    // SAFETY: a constant of AppKit.
    let text = unsafe { NSPasteboardTypeString };
    let link = pasteboard(&[(text, LINK.as_bytes())]);

    assert_eq!(FormPaste::of(&link, Some(FormField::Code)), FormPaste::Text);
    assert_eq!(FormPaste::of(&link, Some(FormField::Name)), FormPaste::Text);
    assert_eq!(FormPaste::of(&link, None), FormPaste::Nothing);
}

/// Some apps put a picture of the words beside them.
#[test]
fn words_with_a_code_go_into_the_code_even_with_an_image() {
    // SAFETY: constants of AppKit.
    let (text, tiff) = unsafe { (NSPasteboardTypeString, NSPasteboardTypeTIFF) };
    let both = pasteboard(&[(text, LINK.as_bytes()), (tiff, b"II*\0")]);

    assert_eq!(FormPaste::of(&both, Some(FormField::Code)), FormPaste::Text);
    assert_eq!(FormPaste::of(&both, None), FormPaste::Qr);
}

/// A browser's «Copy image» puts the image with its address or its HTML, which hold no code.
#[test]
fn an_image_copied_with_its_address_is_read_for_its_qr() {
    // SAFETY: constants of AppKit.
    let (text, png) = unsafe { (NSPasteboardTypeString, NSPasteboardTypePNG) };
    let html = NSString::from_str("public.html");
    let with_address = pasteboard(&[(png, b"\x89PNG"), (text, b"https://example.com/qr.png")]);
    let with_html = pasteboard(&[(png, b"\x89PNG"), (&html, b"<img>")]);

    assert_eq!(
        FormPaste::of(&with_address, Some(FormField::Code)),
        FormPaste::Qr
    );
    for field in [FormField::Code, FormField::Name] {
        assert_eq!(FormPaste::of(&with_html, Some(field)), FormPaste::Qr);
    }
}

#[test]
fn words_go_into_the_name_even_with_an_image() {
    // SAFETY: constants of AppKit.
    let (text, tiff) = unsafe { (NSPasteboardTypeString, NSPasteboardTypeTIFF) };
    let both = pasteboard(&[(text, b"Rui"), (tiff, b"II*\0")]);

    assert_eq!(FormPaste::of(&both, Some(FormField::Name)), FormPaste::Text);
}

#[test]
fn a_file_copied_in_finder_is_read_for_its_qr_even_in_a_field() {
    // SAFETY: constants of AppKit.
    let (url, text) = unsafe { (NSPasteboardTypeFileURL, NSPasteboardTypeString) };
    // A file whose name holds a code.
    let file = file_url(&fixture("aberta.png"));
    let finder = pasteboard(&[(url, &file), (text, LINK.as_bytes())]);

    for field in [Some(FormField::Code), Some(FormField::Name), None] {
        assert_eq!(FormPaste::of(&finder, field), FormPaste::Qr, "{field:?}");
    }
}

#[test]
fn an_empty_clipboard_is_left_to_the_field() {
    let empty = NSPasteboard::pasteboardWithUniqueName();
    empty.clearContents();

    assert_eq!(
        FormPaste::of(&empty, Some(FormField::Code)),
        FormPaste::Text
    );
    assert_eq!(FormPaste::of(&empty, None), FormPaste::Nothing);
}
