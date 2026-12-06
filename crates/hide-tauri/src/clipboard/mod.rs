//! The image on the clipboard, for Ctrl+V. What is read is the original: the file copied in the
//! Explorador de Ficheiros or in the file manager, else the PNG or JPEG an app put there, and the
//! image converted by that app (a bitmap, say) only when there is no other, as on the Mac. The
//! engine explains a converted image it cannot read.
//!
//! The webview's own paste gives an image converted by the webview, never the original: the
//! clipboard is read here, through GTK on Linux and the Windows API on Windows.

use std::path::PathBuf;

#[cfg(target_os = "linux")]
mod linux;
// The calls to the Windows API, the crate's only unsafe code.
#[cfg(windows)]
#[allow(unsafe_code)]
mod windows;

#[cfg(target_os = "linux")]
pub(crate) use linux::{SystemClipboard, put_png};
#[cfg(windows)]
pub(crate) use windows::{SystemClipboard, put_png};

/// Nothing is put where the app has no way to the system's clipboard.
#[cfg(not(any(windows, target_os = "linux")))]
pub(crate) fn put_png(_png: Vec<u8>) -> bool {
    false
}

/// The original forms of an image, in the order they are preferred.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Original {
    Png,
    Jpeg,
}

/// What a clipboard offers, asked in the order the app prefers.
pub(crate) trait Offer {
    /// The files copied, as a file manager copies them.
    fn files(&mut self) -> Vec<PathBuf>;
    /// The data in `form`, when it is offered.
    fn original(&mut self, form: Original) -> Option<Vec<u8>>;
    /// The data of an image offered in any other form.
    fn converted(&mut self) -> Option<Vec<u8>>;
}

/// An image as the clipboard gives it.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Pasted {
    /// The file itself, to be read as it is.
    File(PathBuf),
    /// The image's data, as the app it came from put it there.
    Data(Vec<u8>),
}

/// The image `offer` gives, or none: the first file copied, else the PNG, else the JPEG, else the
/// image converted.
pub(crate) fn pasted(offer: &mut impl Offer) -> Option<Pasted> {
    if let Some(file) = offer.files().into_iter().next() {
        return Some(Pasted::File(file));
    }
    [Original::Png, Original::Jpeg]
        .into_iter()
        .find_map(|form| offer.original(form))
        .or_else(|| offer.converted())
        .map(Pasted::Data)
}

/// A clipboard with no image, where the app has no way to read the system's.
#[cfg(not(any(windows, target_os = "linux")))]
pub(crate) struct SystemClipboard;

#[cfg(not(any(windows, target_os = "linux")))]
impl SystemClipboard {
    pub(crate) fn open() -> Option<Self> {
        Some(SystemClipboard)
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
impl Offer for SystemClipboard {
    fn files(&mut self) -> Vec<PathBuf> {
        Vec::new()
    }

    fn original(&mut self, _: Original) -> Option<Vec<u8>> {
        None
    }

    fn converted(&mut self) -> Option<Vec<u8>> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A clipboard holding what a test puts in it.
    #[derive(Default)]
    struct Holding {
        files: Vec<PathBuf>,
        png: Option<Vec<u8>>,
        jpeg: Option<Vec<u8>>,
        bitmap: Option<Vec<u8>>,
    }

    impl Offer for Holding {
        fn files(&mut self) -> Vec<PathBuf> {
            self.files.clone()
        }

        fn original(&mut self, form: Original) -> Option<Vec<u8>> {
            match form {
                Original::Png => self.png.clone(),
                Original::Jpeg => self.jpeg.clone(),
            }
        }

        fn converted(&mut self) -> Option<Vec<u8>> {
            self.bitmap.clone()
        }
    }

    #[test]
    fn a_file_copied_is_read_itself() {
        let mut copied = Holding {
            files: vec![PathBuf::from("aberta.png"), PathBuf::from("outra.png")],
            png: Some(b"PNG".to_vec()),
            ..Holding::default()
        };
        assert_eq!(
            pasted(&mut copied),
            Some(Pasted::File(PathBuf::from("aberta.png")))
        );
    }

    /// A browser or WhatsApp puts the PNG and a bitmap converted from it.
    #[test]
    fn the_original_png_comes_before_the_image_converted() {
        let mut copied = Holding {
            png: Some(b"PNG".to_vec()),
            jpeg: Some(b"JPEG".to_vec()),
            bitmap: Some(b"BMP".to_vec()),
            ..Holding::default()
        };
        assert_eq!(pasted(&mut copied), Some(Pasted::Data(b"PNG".to_vec())));
    }

    #[test]
    fn the_original_jpeg_comes_before_the_image_converted() {
        let mut copied = Holding {
            jpeg: Some(b"JPEG".to_vec()),
            bitmap: Some(b"BMP".to_vec()),
            ..Holding::default()
        };
        assert_eq!(pasted(&mut copied), Some(Pasted::Data(b"JPEG".to_vec())));
    }

    #[test]
    fn the_image_converted_only_when_there_is_no_other() {
        let mut copied = Holding {
            bitmap: Some(b"BMP".to_vec()),
            ..Holding::default()
        };
        assert_eq!(pasted(&mut copied), Some(Pasted::Data(b"BMP".to_vec())));
        assert_eq!(pasted(&mut Holding::default()), None);
    }
}
