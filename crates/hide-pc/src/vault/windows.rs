//! The Credential Manager: a generic credential of this account, kept on this PC only
//! (`CRED_PERSIST_LOCAL_MACHINE`, which never roams with a roaming profile) and encrypted by
//! Windows with the account's DPAPI. The person sees it in Gestor de Credenciais → Credenciais do
//! Windows, as `uk.hideapp.hide.identidade/v1`.
//!
//! Every call to the system is unsafe; nothing else here is.

use std::ptr;

use hide_core::StorageError;
use windows_sys::Win32::Foundation::{ERROR_NOT_FOUND, GetLastError};
use windows_sys::Win32::Security::Credentials::{
    CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredFree, CredReadW, CredWriteW,
};

use super::SERVICE;

/// The credential's name, as a C string of UTF-16.
fn target(name: &str) -> Vec<u16> {
    format!("{SERVICE}/{name}")
        .encode_utf16()
        .chain(Some(0))
        .collect()
}

fn os_error(code: u32) -> StorageError {
    std::io::Error::from_raw_os_error(code as i32).into()
}

pub(super) fn exists() -> bool {
    true
}

pub(super) fn read(name: &str) -> Result<Option<Vec<u8>>, StorageError> {
    let target = target(name);
    let mut found: *mut CREDENTIALW = ptr::null_mut();
    // SAFETY: the target is a C string; on success `found` is the system's, freed below.
    if unsafe { CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut found) } == 0 {
        // SAFETY: no other call to the system since.
        return match unsafe { GetLastError() } {
            ERROR_NOT_FOUND => Ok(None),
            error => Err(os_error(error)),
        };
    }
    // SAFETY: CredReadW gave a credential whose blob has CredentialBlobSize bytes.
    let key = unsafe {
        let credential = &*found;
        if credential.CredentialBlob.is_null() {
            Vec::new()
        } else {
            std::slice::from_raw_parts(
                credential.CredentialBlob,
                credential.CredentialBlobSize as usize,
            )
            .to_vec()
        }
    };
    // SAFETY: the credential CredReadW gave, freed once.
    unsafe { CredFree(found.cast_const().cast()) };
    Ok(Some(key))
}

pub(super) fn write(name: &str, secret_key: &[u8]) -> Result<(), StorageError> {
    let mut target = target(name);
    let mut user: Vec<u16> = "HIDE".encode_utf16().chain(Some(0)).collect();
    let credential = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: target.as_mut_ptr(),
        CredentialBlobSize: u32::try_from(secret_key.len())?,
        CredentialBlob: secret_key.as_ptr().cast_mut(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        UserName: user.as_mut_ptr(),
        ..Default::default()
    };
    // SAFETY: every pointer lives until the call returns, and CredWriteW copies what they point
    // to; it never writes through the blob's.
    if unsafe { CredWriteW(&credential, 0) } == 0 {
        // SAFETY: no other call to the system since.
        return Err(os_error(unsafe { GetLastError() }));
    }
    Ok(())
}

#[cfg(debug_assertions)]
pub(super) fn forget(name: &str) -> Result<(), StorageError> {
    use windows_sys::Win32::Security::Credentials::CredDeleteW;
    let target = target(name);
    // SAFETY: the target is a C string.
    if unsafe { CredDeleteW(target.as_ptr(), CRED_TYPE_GENERIC, 0) } == 0 {
        // SAFETY: no other call to the system since.
        match unsafe { GetLastError() } {
            ERROR_NOT_FOUND => {}
            error => return Err(os_error(error)),
        }
    }
    Ok(())
}
