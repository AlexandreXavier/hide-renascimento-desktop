//! The EXIF orientation: how the pixels as stored turn into the image as it is seen. The same
//! table as `hide-macos`'s, read from the EXIF block of a JPEG, a PNG or a WebP.

use hide_core::{PixelImage, Size};

/// An EXIF orientation, 1 to 8.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Orientation(u16);

impl Orientation {
    /// Stored as it is seen, as is a file that says nothing or something outside 1 to 8.
    const UPRIGHT: Orientation = Orientation(1);

    /// The orientation in an EXIF block (a TIFF header and its first directory, with or without
    /// the `Exif\0\0` before it).
    pub(crate) fn from_tiff(exif: Option<&[u8]>) -> Self {
        match exif.and_then(orientation_tag) {
            Some(value) if (1..=8).contains(&value) => Orientation(value),
            _ => Self::UPRIGHT,
        }
    }

    /// Whether the image is seen on its side: its width and height swap.
    fn turned(self) -> bool {
        self.0 >= 5
    }

    /// The size the image is seen at, stored at `stored`.
    pub(crate) fn seen(self, stored: Size) -> Size {
        if self.turned() {
            Size {
                width: stored.height,
                height: stored.width,
            }
        } else {
            stored
        }
    }

    /// Where the pixel seen at (x, y) is stored, in an image stored at `stored`.
    fn stored_at(self, x: usize, y: usize, stored: Size) -> (usize, usize) {
        let (w, h) = (stored.width, stored.height);
        match self.0 {
            2 => (w - 1 - x, y),
            3 => (w - 1 - x, h - 1 - y),
            4 => (x, h - 1 - y),
            5 => (y, x),
            6 => (y, h - 1 - x),
            7 => (w - 1 - y, h - 1 - x),
            8 => (w - 1 - y, x),
            _ => (x, y),
        }
    }

    /// The image as it is seen, moving pixels without resampling them.
    pub(crate) fn upright(self, stored: PixelImage) -> PixelImage {
        if self == Self::UPRIGHT {
            return stored;
        }
        let size = self.seen(stored.size);
        let mut rgba = vec![0u8; stored.rgba.len()];
        for y in 0..size.height {
            for x in 0..size.width {
                let (sx, sy) = self.stored_at(x, y, stored.size);
                let from = (sy * stored.size.width + sx) * 4;
                let to = (y * size.width + x) * 4;
                rgba[to..to + 4].copy_from_slice(&stored.rgba[from..from + 4]);
            }
        }
        PixelImage { size, rgba }
    }
}

/// The value of tag 0x0112, Orientation, in the first directory of a TIFF block.
fn orientation_tag(exif: &[u8]) -> Option<u16> {
    let tiff = exif.strip_prefix(b"Exif\0\0").unwrap_or(exif);
    let big = match tiff.get(0..2)? {
        b"MM" => true,
        b"II" => false,
        _ => return None,
    };
    let u16_at = |at: usize| -> Option<u16> {
        let bytes: [u8; 2] = tiff.get(at..at + 2)?.try_into().ok()?;
        Some(if big {
            u16::from_be_bytes(bytes)
        } else {
            u16::from_le_bytes(bytes)
        })
    };
    let u32_at = |at: usize| -> Option<u32> {
        let bytes: [u8; 4] = tiff.get(at..at + 4)?.try_into().ok()?;
        Some(if big {
            u32::from_be_bytes(bytes)
        } else {
            u32::from_le_bytes(bytes)
        })
    };
    if u16_at(2)? != 42 {
        return None;
    }
    let directory = u32_at(4)? as usize;
    let entries = u16_at(directory)?;
    (0..usize::from(entries)).find_map(|index| {
        let entry = directory + 2 + index * 12;
        // A SHORT, whose value sits in the first two bytes of the entry's value.
        (u16_at(entry)? == 0x0112 && u16_at(entry + 2)? == 3).then(|| u16_at(entry + 8))?
    })
}
