#![allow(dead_code)]

use std::sync::{Mutex, OnceLock};
use windows::core::{implement, Result, PCWSTR};
use windows::Win32::Foundation::{BOOL, DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, HWND, LPARAM, POINTL, S_OK, WPARAM};
use windows::Win32::System::Com::{IDataObject, DVASPECT_CONTENT, FORMATETC, STGMEDIUM, TYMED_HGLOBAL};
use windows::Win32::System::Ole::{
    DoDragDrop, IDropSource, IDropSource_Impl, IDropTarget, IDropTarget_Impl, OleInitialize,
    OleUninitialize, RegisterDragDrop, RevokeDragDrop, ReleaseStgMedium, CF_HDROP, DROPEFFECT,
    DROPEFFECT_COPY, DROPEFFECT_NONE,
};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::{
    BHID_DataObject, DragQueryFileW, IShellItem, SHCreateItemFromParsingName, HDROP,
};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

pub const WM_SHELF_DRAG_ENTER: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 20;
pub const WM_SHELF_DROPPED: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 21;

static DROPPED_PATHS: OnceLock<Mutex<Vec<String>>> = OnceLock::new();

pub fn take_dropped_paths() -> Vec<String> {
    let m = DROPPED_PATHS.get_or_init(|| Mutex::new(Vec::new()));
    let mut guard = m.lock().unwrap();
    std::mem::take(&mut *guard)
}

pub fn init_ole() {
    unsafe {
        let _ = OleInitialize(None);
    }
}

pub fn uninit_ole() {
    unsafe {
        OleUninitialize();
    }
}

#[implement(IDropTarget)]
struct NotchDropTarget {
    hwnd: HWND,
}

impl IDropTarget_Impl for NotchDropTarget_Impl {
    fn DragEnter(
        &self,
        pdataobj: Option<&IDataObject>,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        _pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> Result<()> {
        let has_files = pdataobj.map(has_hdrop).unwrap_or(false);
        unsafe {
            if !pdweffect.is_null() {
                *pdweffect = if has_files { DROPEFFECT_COPY } else { DROPEFFECT_NONE };
            }
            if has_files {
                let _ = PostMessageW(self.hwnd, WM_SHELF_DRAG_ENTER, WPARAM(0), LPARAM(0));
            }
        }
        Ok(())
    }

    fn DragOver(
        &self,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        _pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> Result<()> {
        unsafe {
            if !pdweffect.is_null() {
                *pdweffect = DROPEFFECT_COPY;
            }
        }
        Ok(())
    }

    fn DragLeave(&self) -> Result<()> {
        Ok(())
    }

    fn Drop(
        &self,
        pdataobj: Option<&IDataObject>,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        _pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> Result<()> {
        let mut paths = Vec::new();
        if let Some(obj) = pdataobj {
            let fmt = hdrop_format();
            if let Ok(mut stg) = unsafe { obj.GetData(&fmt) } {
                let hdrop = unsafe { HDROP(stg.u.hGlobal.0) };
                let count = unsafe { DragQueryFileW(hdrop, u32::MAX, None) };
                for idx in 0..count {
                    let mut buf = [0u16; 512];
                    let len = unsafe { DragQueryFileW(hdrop, idx, Some(&mut buf)) as usize };
                    if len > 0 {
                        paths.push(String::from_utf16_lossy(&buf[..len]));
                    }
                }
                unsafe {
                    ReleaseStgMedium(&mut stg as *mut STGMEDIUM);
                }
            }
        }
        if !paths.is_empty() {
            let m = DROPPED_PATHS.get_or_init(|| Mutex::new(Vec::new()));
            m.lock().unwrap().extend(paths);
            unsafe {
                let _ = PostMessageW(self.hwnd, WM_SHELF_DROPPED, WPARAM(0), LPARAM(0));
            }
        }
        unsafe {
            if !pdweffect.is_null() {
                *pdweffect = DROPEFFECT_COPY;
            }
        }
        Ok(())
    }
}

fn hdrop_format() -> FORMATETC {
    FORMATETC {
        cfFormat: CF_HDROP.0,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    }
}

fn has_hdrop(obj: &IDataObject) -> bool {
    let fmt = hdrop_format();
    unsafe { obj.QueryGetData(&fmt).is_ok() }
}

pub fn register_notch_drop_target(hwnd: HWND) -> Result<()> {
    let target: IDropTarget = NotchDropTarget { hwnd }.into();
    unsafe { RegisterDragDrop(hwnd, &target) }
}

pub fn revoke_notch_drop_target(hwnd: HWND) {
    unsafe {
        let _ = RevokeDragDrop(hwnd);
    }
}

#[implement(IDropSource)]
struct NotchDropSource;

impl IDropSource_Impl for NotchDropSource_Impl {
    fn QueryContinueDrag(&self, fescapepressed: BOOL, grfkeystate: MODIFIERKEYS_FLAGS) -> windows::core::HRESULT {
        if fescapepressed.as_bool() {
            return DRAGDROP_S_CANCEL;
        }
        // MK_LBUTTON = 0x0001
        if (grfkeystate.0 & 0x0001) == 0 {
            return DRAGDROP_S_DROP;
        }
        S_OK
    }

    fn GiveFeedback(&self, _dweffect: DROPEFFECT) -> windows::core::HRESULT {
        windows::Win32::Foundation::DRAGDROP_S_USEDEFAULTCURSORS
    }
}

/// Starts an OLE drag-out operation for a Shelf file so it can be dropped into Explorer, browsers, or chat apps.
pub fn start_file_drag_out(path: &str) -> bool {
    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    let item: Result<IShellItem> = unsafe { SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None) };
    let Ok(item) = item else {
        return false;
    };
    let data_obj: Result<IDataObject> = unsafe { item.BindToHandler(None, &BHID_DataObject) };
    let Ok(data_obj) = data_obj else {
        return false;
    };
    let drop_src: IDropSource = NotchDropSource.into();
    let mut effect = DROPEFFECT_NONE;
    let hr = unsafe { DoDragDrop(&data_obj, &drop_src, DROPEFFECT_COPY, &mut effect) };
    hr == DRAGDROP_S_DROP || hr == S_OK
}
