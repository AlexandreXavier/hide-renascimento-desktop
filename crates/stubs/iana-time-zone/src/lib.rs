//! A stand-in for the crates.io `iana-time-zone`, with the one function chrono calls. The real one
//! asks CoreFoundation on a Mac; nothing in HIDE asks for the time zone, so there is none to give.
#![forbid(unsafe_code)]

use std::fmt;

/// There is no time zone to give.
#[derive(Debug)]
pub struct GetTimezoneError;

impl fmt::Display for GetTimezoneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the time zone is not read")
    }
}

impl std::error::Error for GetTimezoneError {}

/// Always [`GetTimezoneError`]: chrono then takes the time zone it falls back to.
pub fn get_timezone() -> Result<String, GetTimezoneError> {
    Err(GetTimezoneError)
}
