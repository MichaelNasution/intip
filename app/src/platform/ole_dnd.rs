#![allow(dead_code)]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use windows::core::{implement, Result, PCWSTR};
use windows::Win32::Foundation::{BOOL, DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, HWND, LPARAM, POINTL, S_OK, WPARAM};
use windows::Win32::System::Com::{IDataObject, DVASPECT_CONTENT, FORMATETC, STGMEDIUM, TYMED_HGLOBAL};
use windows::Win32::System::DataExchange::RegisterClipboardFormatW;
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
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
pub const WM_SHELF_DRAG_LEAVE: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 22;
const CF_UNICODETEXT_U16: u16 = 13;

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
    accepted: AtomicBool,
}

fn negotiate_drag_effect(supported: bool, allowed_effects: DROPEFFECT) -> DROPEFFECT {
    if supported && (allowed_effects.0 & DROPEFFECT_COPY.0) != 0 {
        DROPEFFECT_COPY
    } else {
        DROPEFFECT_NONE
    }
}

fn resolve_drop_effect(accepted_enter: bool, allowed_effects: DROPEFFECT, extracted_count: usize) -> DROPEFFECT {
    if extracted_count > 0 && negotiate_drag_effect(accepted_enter, allowed_effects) == DROPEFFECT_COPY {
        DROPEFFECT_COPY
    } else {
        DROPEFFECT_NONE
    }
}

impl IDropTarget_Impl for NotchDropTarget_Impl {
    fn DragEnter(
        &self,
        pdataobj: Option<&IDataObject>,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        _pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> Result<()> {
        let supported = pdataobj.map(has_supported_drop).unwrap_or(false);
        unsafe {
            let allowed = if !pdweffect.is_null() { *pdweffect } else { DROPEFFECT_NONE };
            let effect = negotiate_drag_effect(supported, allowed);
            let can_accept = effect == DROPEFFECT_COPY;
            self.accepted.store(can_accept, Ordering::SeqCst);
            if !pdweffect.is_null() {
                *pdweffect = effect;
            }
            if can_accept {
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
                let allowed = *pdweffect;
                let cached_ok = self.accepted.load(Ordering::SeqCst);
                *pdweffect = negotiate_drag_effect(cached_ok, allowed);
            }
        }
        Ok(())
    }

    fn DragLeave(&self) -> Result<()> {
        self.accepted.store(false, Ordering::SeqCst);
        unsafe {
            let _ = PostMessageW(self.hwnd, WM_SHELF_DRAG_LEAVE, WPARAM(0), LPARAM(0));
        }
        Ok(())
    }

    fn Drop(
        &self,
        pdataobj: Option<&IDataObject>,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        _pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> Result<()> {
        let was_accepted = self.accepted.swap(false, Ordering::SeqCst);
        let allowed = unsafe { if !pdweffect.is_null() { *pdweffect } else { DROPEFFECT_NONE } };
        let mut paths = Vec::new();
        if negotiate_drag_effect(was_accepted, allowed) == DROPEFFECT_COPY {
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
                if paths.is_empty() {
                    if let Some(url) = read_unicode_hglobal(obj, url_format_id()) {
                        let trimmed = url.trim();
                        if !trimmed.is_empty() {
                            if let Some(saved) = persist_dropped_payload(trimmed, true) {
                                paths.push(saved);
                            }
                        }
                    } else if let Some(txt) = read_unicode_hglobal(obj, CF_UNICODETEXT_U16) {
                        let trimmed = txt.trim();
                        if !trimmed.is_empty() {
                            let is_url = trimmed.starts_with("http://") || trimmed.starts_with("https://");
                            if let Some(saved) = persist_dropped_payload(trimmed, is_url) {
                                paths.push(saved);
                            }
                        }
                    }
                }
            }
        }
        let effect = resolve_drop_effect(was_accepted, allowed, paths.len());
        if effect == DROPEFFECT_COPY {
            let m = DROPPED_PATHS.get_or_init(|| Mutex::new(Vec::new()));
            m.lock().unwrap().extend(paths);
            unsafe {
                let _ = PostMessageW(self.hwnd, WM_SHELF_DROPPED, WPARAM(0), LPARAM(0));
            }
        } else {
            unsafe {
                let _ = PostMessageW(self.hwnd, WM_SHELF_DRAG_LEAVE, WPARAM(0), LPARAM(0));
            }
        }
        unsafe {
            if !pdweffect.is_null() {
                *pdweffect = effect;
            }
        }
        Ok(())
    }
}

fn hglobal_format(cf: u16) -> FORMATETC {
    FORMATETC {
        cfFormat: cf,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    }
}

fn hdrop_format() -> FORMATETC {
    hglobal_format(CF_HDROP.0)
}

fn url_format_id() -> u16 {
    static FMT: OnceLock<u16> = OnceLock::new();
    *FMT.get_or_init(|| {
        let wide: Vec<u16> = "UniformResourceLocatorW".encode_utf16().chain(std::iter::once(0)).collect();
        unsafe { RegisterClipboardFormatW(PCWSTR(wide.as_ptr())) as u16 }
    })
}

fn has_supported_drop(obj: &IDataObject) -> bool {
    let f1 = hdrop_format();
    let f2 = hglobal_format(CF_UNICODETEXT_U16);
    let url_id = url_format_id();
    let f3 = hglobal_format(url_id);
    unsafe {
        obj.QueryGetData(&f1).is_ok()
            || obj.QueryGetData(&f2).is_ok()
            || (url_id != 0 && obj.QueryGetData(&f3).is_ok())
    }
}

fn read_unicode_hglobal(obj: &IDataObject, cf: u16) -> Option<String> {
    if cf == 0 {
        return None;
    }
    let fmt = hglobal_format(cf);
    let mut stg = unsafe { obj.GetData(&fmt) }.ok()?;
    let hglob = unsafe { stg.u.hGlobal };
    let mut out = None;
    if !hglob.0.is_null() {
        let sz = unsafe { GlobalSize(hglob) };
        let ptr = unsafe { GlobalLock(hglob) };
        if !ptr.is_null() && sz >= 2 {
            let max_u16 = (sz / 2).min(16384);
            let slice = unsafe { std::slice::from_raw_parts(ptr as *const u16, max_u16) };
            let end = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
            let s = String::from_utf16_lossy(&slice[..end]);
            if !s.is_empty() {
                out = Some(s);
            }
        }
        unsafe {
            let _ = GlobalUnlock(hglob);
        }
    }
    unsafe {
        ReleaseStgMedium(&mut stg as *mut STGMEDIUM);
    }
    out
}

fn persist_dropped_payload(content: &str, is_url: bool) -> Option<String> {
    let base = std::env::var("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::path::PathBuf::from("."));
    let dir = base.join("Intip").join("shelf");
    std::fs::create_dir_all(&dir).ok()?;
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let (fname, body) = if is_url {
        (format!("link_{ts}.url"), format!("[InternetShortcut]\r\nURL={content}\r\n"))
    } else {
        (format!("note_{ts}.txt"), content.to_string())
    };
    let path = dir.join(fname);
    std::fs::write(&path, body).ok()?;
    Some(path.to_string_lossy().to_string())
}

pub fn register_notch_drop_target(hwnd: HWND) -> Result<()> {
    let target: IDropTarget = NotchDropTarget {
        hwnd,
        accepted: AtomicBool::new(false),
    }
    .into();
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

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Ole::DROPEFFECT_MOVE;

    #[test]
    fn negotiate_effect_requires_supported_format_and_copy_allowed() {
        assert_eq!(negotiate_drag_effect(true, DROPEFFECT_COPY), DROPEFFECT_COPY);
        assert_eq!(
            negotiate_drag_effect(true, DROPEFFECT(DROPEFFECT_COPY.0 | DROPEFFECT_MOVE.0)),
            DROPEFFECT_COPY
        );
        assert_eq!(negotiate_drag_effect(false, DROPEFFECT_COPY), DROPEFFECT_NONE);
        assert_eq!(negotiate_drag_effect(true, DROPEFFECT_MOVE), DROPEFFECT_NONE);
        assert_eq!(negotiate_drag_effect(true, DROPEFFECT_NONE), DROPEFFECT_NONE);
    }

    #[test]
    fn resolve_drop_effect_rejects_empty_or_unaccepted_payloads() {
        assert_eq!(resolve_drop_effect(true, DROPEFFECT_COPY, 1), DROPEFFECT_COPY);
        assert_eq!(resolve_drop_effect(true, DROPEFFECT_COPY, 0), DROPEFFECT_NONE);
        assert_eq!(resolve_drop_effect(false, DROPEFFECT_COPY, 2), DROPEFFECT_NONE);
        assert_eq!(resolve_drop_effect(true, DROPEFFECT_MOVE, 1), DROPEFFECT_NONE);
    }
}
