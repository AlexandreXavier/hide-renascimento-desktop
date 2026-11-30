//! Why an operation gave no result.

use std::fmt;

/// Why an operation gave no result. The engine never words a failure: the interface turns each
/// case into text in the person's language.
///
/// [`HideError::code`] is the HIDE web's code, so the three HIDE name the same failure the same way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HideError {
    /// The file is neither a PNG nor a JPEG.
    UnsupportedImage,
    /// The file says it is an image but cannot be opened.
    InvalidImage,
    /// The file is over 20 MB or the image over 16 million pixels; as a cover image, over 64 MB
    /// or 128 million pixels.
    ImageTooLarge,
    /// No message was found. This does not prove the image carries nothing.
    NoPayload,
    /// A message is there but its integrity check failed: the image was changed.
    CorruptPayload,
    /// A message in the old format with no integrity check, which only the HIDE web's historical
    /// interface reads.
    UnverifiedPayload,
    /// A message protected by a password, which only the HIDE web's historical interface opens.
    PasswordRequired,
    /// What was hidden is not text.
    BinaryPayload,
    /// There is no message to hide.
    EmptyMessage,
    /// The message has more bytes of UTF-8 than the cover image carries.
    CapacityExceeded,
    /// The image written did not give the message back when reopened, so it was not handed over.
    VerificationFailed,
    /// An addressed message that the identity on this device cannot open.
    NotForYou,
    /// An addressed message in an envelope of a newer version than this one knows.
    UnsupportedVersion,
    /// The identity of this device could not be read or kept: the Keychain is locked or failed.
    IdentityUnavailable,
    /// The text holds no valid code.
    InvalidCode,
    /// No QR code could be read in the image.
    NoQrCode,
    /// The QR code read in the image holds no valid code.
    QrWithoutCode,
    /// The code is already saved as a contact.
    DuplicateContact,
    /// The code is this device's own.
    OwnCode,
    /// A contact needs a name.
    NameRequired,
    /// The contact no longer exists.
    UnknownContact,
    /// The code offered as a replacement is the one the contact already has.
    SameCode,
    /// The contacts could not be read or saved.
    StorageUnavailable,
}

impl HideError {
    /// The HIDE web's code for this failure.
    pub fn code(self) -> &'static str {
        match self {
            HideError::UnsupportedImage => "UNSUPPORTED_IMAGE",
            HideError::InvalidImage => "INVALID_IMAGE",
            HideError::ImageTooLarge => "IMAGE_TOO_LARGE",
            HideError::NoPayload => "NO_PAYLOAD",
            HideError::CorruptPayload => "CORRUPT_PAYLOAD",
            HideError::UnverifiedPayload => "UNVERIFIED_PAYLOAD",
            HideError::PasswordRequired => "PASSWORD_REQUIRED",
            HideError::BinaryPayload => "BINARY_PAYLOAD",
            HideError::EmptyMessage => "EMPTY_MESSAGE",
            HideError::CapacityExceeded => "CAPACITY_EXCEEDED",
            HideError::VerificationFailed => "VERIFICATION_FAILED",
            HideError::NotForYou => "NOT_FOR_YOU",
            HideError::UnsupportedVersion => "UNSUPPORTED_VERSION",
            HideError::IdentityUnavailable => "IDENTITY_UNAVAILABLE",
            HideError::InvalidCode => "INVALID_CODE",
            HideError::NoQrCode => "NO_QR_CODE",
            HideError::QrWithoutCode => "QR_WITHOUT_CODE",
            HideError::DuplicateContact => "DUPLICATE_CONTACT",
            HideError::OwnCode => "OWN_CODE",
            HideError::NameRequired => "NAME_REQUIRED",
            HideError::UnknownContact => "UNKNOWN_CONTACT",
            HideError::SameCode => "SAME_CODE",
            HideError::StorageUnavailable => "STORAGE_UNAVAILABLE",
        }
    }
}

impl fmt::Display for HideError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl std::error::Error for HideError {}
