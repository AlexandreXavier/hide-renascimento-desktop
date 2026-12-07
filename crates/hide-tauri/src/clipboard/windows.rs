//! The clipboard of Windows. A file copied in the Explorador de Ficheiros is a CF_HDROP; browsers and
//! WhatsApp put the image's PNG under the format named "PNG" (or "image/png"), and some apps the
//! JPEG under "JFIF" (or "image/jpeg"), beside a bitmap (CF_DIBV5, CF_DIB) converted from it.

use std::ffi::OsString;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::PathBuf;
use std::time::Duration;

use windows_sys::Win32::Foundation::{GlobalFree, HANDLE};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, RegisterClipboardFormatW,
    SetClipboardData,
};
use windows_sys::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows_sys::Win32::System::Ole::{CF_DIB, CF_DIBV5, CF_HDROP};
use windows_sys::Win32::UI::Shell::DragQueryFileW;

use super::{Offer, Original};

/// The clipboard, open for reading until this is dropped.
pub(crate) struct SystemClipboard(());

impl SystemClipboard {
    /// Opens the clipboard, which another app may hold for a moment. None when it stays held.
    pub(crate) fn open() -> Option<Self> {
        for _ in 0..10 {
            // SAFETY: no window takes the clipboard; it is closed when the value drops.
            if unsafe { OpenClipboard(std::ptr::null_mut()) } != 0 {
                return Some(SystemClipboard(()));
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        None
    }

    fn handle(&self, format: u32) -> Option<HANDLE> {
        if format == 0 {
            return None;
        }
        // SAFETY: the clipboard is open while self lives.
        let handle = unsafe { GetClipboardData(format) };
        (!handle.is_null()).then_some(handle)
    }

    /// The bytes held under `format`. A memory block may be longer than what was put in it: a PNG
    /// or a JPEG is read to its end marker, and what follows is not looked at.
    fn data(&self, format: u32) -> Option<Vec<u8>> {
        let handle = self.handle(format)?;
        // SAFETY: the handle is the clipboard's memory block for a format of data, valid while the
        // clipboard is open; it is locked while it is copied.
        unsafe {
            let size = GlobalSize(handle);
            let data = GlobalLock(handle);
            if data.is_null() {
                return None;
            }
            let bytes = std::slice::from_raw_parts(data.cast::<u8>(), size).to_vec();
            GlobalUnlock(handle);
            Some(bytes)
        }
    }

    /// The first of the formats called `names` that the clipboard holds.
    fn data_named(&self, names: &[&str]) -> Option<Vec<u8>> {
        names.iter().find_map(|name| {
            let name: Vec<u16> = std::ffi::OsStr::new(name)
                .encode_wide()
                .chain(Some(0))
                .collect();
            // SAFETY: the name ends with a NUL.
            self.data(unsafe { RegisterClipboardFormatW(name.as_ptr()) })
        })
    }
}

/// Puts `png` on the clipboard under the format named "PNG", and nothing else: «Copiar» of
/// Ocultar. Browsers, the WhatsApp and the apps on WebView2 paste it as the image itself.
pub(crate) fn put_png(png: Vec<u8>) -> bool {
    let Some(_open) = SystemClipboard::open() else {
        return false;
    };
    let name: Vec<u16> = std::ffi::OsStr::new("PNG")
        .encode_wide()
        .chain(Some(0))
        .collect();
    // SAFETY: the clipboard is open while `_open` lives. The block is as long as the PNG copied
    // into it, locked while it is; once SetClipboardData takes it, the system owns it, and it is
    // freed here only when it did not.
    unsafe {
        let format = RegisterClipboardFormatW(name.as_ptr());
        if format == 0 || EmptyClipboard() == 0 {
            return false;
        }
        let block = GlobalAlloc(GMEM_MOVEABLE, png.len());
        if block.is_null() {
            return false;
        }
        let at = GlobalLock(block);
        if at.is_null() {
            GlobalFree(block);
            return false;
        }
        std::ptr::copy_nonoverlapping(png.as_ptr(), at.cast::<u8>(), png.len());
        GlobalUnlock(block);
        if SetClipboardData(format, block).is_null() {
            GlobalFree(block);
            return false;
        }
    }
    true
}

impl Drop for SystemClipboard {
    fn drop(&mut self) {
        // SAFETY: the clipboard was opened by this value.
        unsafe { CloseClipboard() };
    }
}

impl Offer for SystemClipboard {
    fn files(&mut self) -> Vec<PathBuf> {
        let Some(files) = self.handle(u32::from(CF_HDROP)) else {
            return Vec::new();
        };
        // SAFETY: a CF_HDROP handle is an HDROP; DragQueryFileW writes at most the length given.
        unsafe {
            let count = DragQueryFileW(files, u32::MAX, std::ptr::null_mut(), 0);
            (0..count)
                .map(|index| {
                    let length = DragQueryFileW(files, index, std::ptr::null_mut(), 0);
                    let mut name = vec![0u16; length as usize + 1];
                    let written = DragQueryFileW(files, index, name.as_mut_ptr(), length + 1);
                    PathBuf::from(OsString::from_wide(&name[..written as usize]))
                })
                .collect()
        }
    }

    fn original(&mut self, form: Original) -> Option<Vec<u8>> {
        match form {
            Original::Png => self.data_named(&["PNG", "image/png"]),
            Original::Jpeg => self.data_named(&["JFIF", "image/jpeg"]),
        }
    }

    fn converted(&mut self) -> Option<Vec<u8>> {
        self.data(u32::from(CF_DIBV5))
            .or_else(|| self.data(u32::from(CF_DIB)))
    }
}
