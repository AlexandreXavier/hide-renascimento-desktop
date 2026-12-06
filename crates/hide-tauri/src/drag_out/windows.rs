//! The drag out of the window on Windows, through OLE: the result goes as a virtual file, a
//! `FileGroupDescriptorW` naming it and its `FileContents` from memory, which the Explorador de
//! Ficheiros, Chromium's browsers and the apps built on WebView2 (the WhatsApp among them) take as
//! a file. Nothing is written on disk by the app: whatever takes it writes it.
//!
//! DoDragDrop runs on the main thread, where WebView2 initialised OLE, and returns once the
//! button is let go.

use std::mem::ManuallyDrop;

use windows::Win32::Foundation::{
    DATA_S_SAMEFORMATETC, DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS,
    DV_E_FORMATETC, E_NOTIMPL, GlobalFree, HGLOBAL, OLE_E_ADVISENOTSUPPORTED, S_OK,
};
use windows::Win32::System::Com::{
    DATADIR_GET, DVASPECT_CONTENT, FORMATETC, IAdviseSink, IDataObject, IDataObject_Impl,
    IEnumFORMATETC, IEnumSTATDATA, STGMEDIUM, STGMEDIUM_0, TYMED_HGLOBAL,
};
use windows::Win32::System::DataExchange::RegisterClipboardFormatW;
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::System::Ole::{
    DROPEFFECT, DROPEFFECT_COPY, DoDragDrop, IDropSource, IDropSource_Impl,
};
use windows::Win32::System::SystemServices::{MK_LBUTTON, MODIFIERKEYS_FLAGS};
use windows::Win32::UI::Shell::{
    CFSTR_FILECONTENTS, CFSTR_FILEDESCRIPTORW, FD_FILESIZE, FD_PROGRESSUI, FILEDESCRIPTORW,
    FILEGROUPDESCRIPTORW, SHCreateStdEnumFmtEtc,
};
use windows::core::{BOOL, HRESULT, Ref};
use windows_core::implement;

/// Drags `png` out of `window` as a file named `name`. `taken` hears whether it was dropped
/// somewhere that took it.
pub(super) fn start(
    _window: &tauri::WebviewWindow,
    png: Vec<u8>,
    name: &str,
    taken: impl FnOnce(bool) + 'static,
) {
    let Some(data) = VirtualFile::new(png, name) else {
        return taken(false);
    };
    let data: IDataObject = data.into();
    let source: IDropSource = Source.into();
    let mut effect = DROPEFFECT::default();
    // SAFETY: both objects live until DoDragDrop returns; the effect is written to a local.
    let dropped = unsafe { DoDragDrop(&data, &source, DROPEFFECT_COPY, &mut effect) };
    taken(dropped == DRAGDROP_S_DROP && effect.0 != 0);
}

/// The result as a file that is only in memory.
#[implement(IDataObject)]
struct VirtualFile {
    png: Vec<u8>,
    descriptor: FILEGROUPDESCRIPTORW,
    /// The formats offered: the descriptor, then the contents.
    formats: [FORMATETC; 2],
}

fn format(name: windows::core::PCWSTR, lindex: i32) -> Option<FORMATETC> {
    // SAFETY: the name is a constant ending with a NUL.
    let id = unsafe { RegisterClipboardFormatW(name) };
    Some(FORMATETC {
        cfFormat: u16::try_from(id).ok().filter(|id| *id != 0)?,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex,
        tymed: TYMED_HGLOBAL.0 as u32,
    })
}

impl VirtualFile {
    fn new(png: Vec<u8>, name: &str) -> Option<Self> {
        // The struct is packed: its name is built apart, and moved in whole.
        let mut file_name = [0u16; 260];
        let wide: Vec<u16> = name.encode_utf16().collect();
        file_name.get_mut(..wide.len())?.copy_from_slice(&wide);
        let file = FILEDESCRIPTORW {
            dwFlags: (FD_FILESIZE.0 | FD_PROGRESSUI.0) as u32,
            nFileSizeLow: u32::try_from(png.len()).ok()?,
            cFileName: file_name,
            ..Default::default()
        };
        Some(VirtualFile {
            descriptor: FILEGROUPDESCRIPTORW {
                cItems: 1,
                fgd: [file],
            },
            formats: [
                format(CFSTR_FILEDESCRIPTORW, -1)?,
                format(CFSTR_FILECONTENTS, 0)?,
            ],
            png,
        })
    }

    /// Which of the formats `asked` is, if it is one offered.
    fn offered(&self, asked: *const FORMATETC) -> Option<usize> {
        // SAFETY: COM passes a valid FORMATETC, or null.
        let asked = unsafe { asked.as_ref() }?;
        self.formats.iter().position(|offered| {
            offered.cfFormat == asked.cfFormat
                && asked.tymed & TYMED_HGLOBAL.0 as u32 != 0
                && asked.dwAspect == DVASPECT_CONTENT.0
                && (offered.lindex == -1 || asked.lindex == offered.lindex || asked.lindex == -1)
        })
    }
}

/// `bytes` in a block of global memory, which the receiver frees.
fn global(bytes: &[u8]) -> windows::core::Result<HGLOBAL> {
    // SAFETY: the block is as long as the bytes copied into it, and is locked while they are.
    unsafe {
        let block = GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1))?;
        let at = GlobalLock(block);
        if at.is_null() {
            let _ = GlobalFree(Some(block));
            return Err(E_NOTIMPL.into());
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), at.cast::<u8>(), bytes.len());
        let _ = GlobalUnlock(block);
        Ok(block)
    }
}

impl IDataObject_Impl for VirtualFile_Impl {
    fn GetData(&self, asked: *const FORMATETC) -> windows::core::Result<STGMEDIUM> {
        let block = match self.offered(asked) {
            Some(0) => {
                // SAFETY: the descriptor is plain data, read as the bytes it is made of.
                let bytes = unsafe {
                    std::slice::from_raw_parts(
                        (&raw const self.descriptor).cast::<u8>(),
                        size_of::<FILEGROUPDESCRIPTORW>(),
                    )
                };
                global(bytes)?
            }
            Some(_) => global(&self.png)?,
            None => return Err(DV_E_FORMATETC.into()),
        };
        Ok(STGMEDIUM {
            tymed: TYMED_HGLOBAL.0 as u32,
            u: STGMEDIUM_0 { hGlobal: block },
            pUnkForRelease: ManuallyDrop::new(None),
        })
    }

    fn GetDataHere(&self, _: *const FORMATETC, _: *mut STGMEDIUM) -> windows::core::Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn QueryGetData(&self, asked: *const FORMATETC) -> HRESULT {
        if self.offered(asked).is_some() {
            S_OK
        } else {
            DV_E_FORMATETC
        }
    }

    fn GetCanonicalFormatEtc(&self, _: *const FORMATETC, out: *mut FORMATETC) -> HRESULT {
        // SAFETY: COM passes where to write the format, or null.
        if let Some(out) = unsafe { out.as_mut() } {
            out.ptd = std::ptr::null_mut();
        }
        DATA_S_SAMEFORMATETC
    }

    fn SetData(
        &self,
        _: *const FORMATETC,
        _: *const STGMEDIUM,
        _: BOOL,
    ) -> windows::core::Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn EnumFormatEtc(&self, direction: u32) -> windows::core::Result<IEnumFORMATETC> {
        if direction != DATADIR_GET.0 as u32 {
            return Err(E_NOTIMPL.into());
        }
        // SAFETY: the formats are copied into the enumerator.
        unsafe { SHCreateStdEnumFmtEtc(&self.formats) }
    }

    fn DAdvise(
        &self,
        _: *const FORMATETC,
        _: u32,
        _: Ref<IAdviseSink>,
    ) -> windows::core::Result<u32> {
        Err(OLE_E_ADVISENOTSUPPORTED.into())
    }

    fn DUnadvise(&self, _: u32) -> windows::core::Result<()> {
        Err(OLE_E_ADVISENOTSUPPORTED.into())
    }

    fn EnumDAdvise(&self) -> windows::core::Result<IEnumSTATDATA> {
        Err(OLE_E_ADVISENOTSUPPORTED.into())
    }
}

/// The drag: dropped when the button is let go, cancelled with Esc.
#[implement(IDropSource)]
struct Source;

impl IDropSource_Impl for Source_Impl {
    fn QueryContinueDrag(&self, escape: BOOL, keys: MODIFIERKEYS_FLAGS) -> HRESULT {
        if escape.as_bool() {
            DRAGDROP_S_CANCEL
        } else if keys.0 & MK_LBUTTON.0 == 0 {
            DRAGDROP_S_DROP
        } else {
            S_OK
        }
    }

    fn GiveFeedback(&self, _: DROPEFFECT) -> HRESULT {
        DRAGDROP_S_USEDEFAULTCURSORS
    }
}
