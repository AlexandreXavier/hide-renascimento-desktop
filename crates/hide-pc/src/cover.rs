//! Opening a cover image on Windows and Linux: what the engine does on the Mac, and a HEIC refused
//! with an error of its own, so that the interface explains it has to be converted first
//! (ADR-0007). The engine says nothing of HEIC: on the Mac, ImageIO opens it.

use std::fmt;

use hide_core::{CoverImage, Hide, HideError};

/// Why HIDE para Windows and HIDE para Linux open no cover.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CoverError {
    /// What the engine says, as on the Mac.
    Engine(HideError),
    /// A HEIC photo, as an iPhone takes them. The PC does not open HEIC: the person has to
    /// convert it to JPEG or PNG first.
    Heic,
}

impl CoverError {
    /// The code of the failure: the engine's, which is the HIDE web's, or `HEIC_UNSUPPORTED`.
    pub fn code(self) -> &'static str {
        match self {
            CoverError::Engine(error) => error.code(),
            CoverError::Heic => "HEIC_UNSUPPORTED",
        }
    }
}

impl fmt::Display for CoverError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl std::error::Error for CoverError {}

impl From<HideError> for CoverError {
    fn from(error: HideError) -> Self {
        CoverError::Engine(error)
    }
}

/// Opens `file` as a cover image with `hide`, as [`Hide::cover`] does, but a HEIC is
/// [`CoverError::Heic`] rather than an image that does not open.
pub fn cover(hide: &Hide, file: &[u8]) -> Result<CoverImage, CoverError> {
    if is_heic(file) {
        return Err(CoverError::Heic);
    }
    Ok(hide.cover(file)?)
}

/// The brands of HEIC and of HEIF holding HEVC, in the `ftyp` box an ISO media file opens with.
/// AVIF (brand `avif`) is a HEIF too, and is not one of them.
const HEIC_BRANDS: [&[u8; 4]; 8] = [
    b"heic", b"heix", b"heim", b"heis", b"hevc", b"hevx", b"hevm", b"hevs",
];

/// Whether `file` is a HEIC: its `ftyp` box names a HEIC brand, as its major brand or among the
/// compatible ones.
fn is_heic(file: &[u8]) -> bool {
    let Some(length) = file.first_chunk::<4>() else {
        return false;
    };
    if file.get(4..8) != Some(b"ftyp") {
        return false;
    }
    let length = u32::from_be_bytes(*length) as usize;
    let Some(ftyp) = file.get(8..length.clamp(8, file.len())) else {
        return false;
    };
    // The major brand, the minor version, then the compatible brands.
    let major = ftyp.first_chunk::<4>().into_iter();
    let compatible = ftyp.get(8..).unwrap_or_default().as_chunks::<4>().0.iter();
    major
        .chain(compatible)
        .any(|brand| HEIC_BRANDS.contains(&brand))
}

#[cfg(test)]
mod tests {
    use super::is_heic;

    fn ftyp(major: &[u8; 4], compatible: &[&[u8; 4]]) -> Vec<u8> {
        let length = 16 + 4 * compatible.len();
        let mut file = (length as u32).to_be_bytes().to_vec();
        file.extend_from_slice(b"ftyp");
        file.extend_from_slice(major);
        file.extend_from_slice(&[0; 4]);
        for brand in compatible {
            file.extend_from_slice(*brand);
        }
        file.extend_from_slice(b"\0\0\0\x08meta");
        file
    }

    #[test]
    fn a_heic_brand_major_or_compatible_is_heic() {
        assert!(is_heic(&ftyp(b"heic", &[b"mif1", b"heic"])));
        assert!(is_heic(&ftyp(b"mif1", &[b"heix"])));
        assert!(is_heic(&ftyp(b"msf1", &[b"hevc"])));
    }

    #[test]
    fn avif_and_other_files_are_not_heic() {
        assert!(!is_heic(&ftyp(b"avif", &[b"mif1", b"miaf"])));
        assert!(!is_heic(&ftyp(b"isom", &[b"mp41"])));
        assert!(!is_heic(b"\xFF\xD8\xFF\xE0"));
        assert!(!is_heic(b""));
        // An ftyp that says it is longer than the file.
        assert!(!is_heic(b"\xFF\xFF\xFF\xFFftypmif1"));
    }
}
