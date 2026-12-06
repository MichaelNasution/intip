use crate::services::to_wide_null;
use windows::core::PCWSTR;
use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY_CURRENT_USER,
    KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ,
};

const RUN_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const VALUE_NAME: &str = "Intip";

fn current_exe_quoted() -> Option<String> {
    unsafe {
        let mut buf = [0u16; 1024];
        let n = GetModuleFileNameW(None, &mut buf);
        if n == 0 {
            return None;
        }
        let p = String::from_utf16_lossy(&buf[..n as usize]);
        Some(format!("\"{}\"", p))
    }
}

/// Checks HKCU\Software\Microsoft\Windows\CurrentVersion\Run for Intip startup registration.
pub fn is_start_with_windows() -> bool {
    let subkey_w = to_wide_null(RUN_SUBKEY);
    let val_w = to_wide_null(VALUE_NAME);
    unsafe {
        let mut hkey = windows::Win32::System::Registry::HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey_w.as_ptr()),
            0,
            KEY_QUERY_VALUE,
            &mut hkey,
        )
        .is_err()
        {
            return false;
        }
        let mut kind = REG_SZ;
        let mut len = 0u32;
        let ok = RegQueryValueExW(
            hkey,
            PCWSTR(val_w.as_ptr()),
            None,
            Some(&mut kind),
            None,
            Some(&mut len),
        )
        .is_ok()
            && len > 0;
        let _ = RegCloseKey(hkey);
        ok
    }
}

/// Registers or removes Intip from Windows user logon Run key (standalone .exe).
pub fn set_start_with_windows(enabled: bool) -> bool {
    let subkey_w = to_wide_null(RUN_SUBKEY);
    let val_w = to_wide_null(VALUE_NAME);
    unsafe {
        let mut hkey = windows::Win32::System::Registry::HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey_w.as_ptr()),
            0,
            KEY_SET_VALUE,
            &mut hkey,
        )
        .is_err()
        {
            return false;
        }
        let ok = if enabled {
            if let Some(cmd) = current_exe_quoted() {
                let data_w = to_wide_null(&cmd);
                let bytes = std::slice::from_raw_parts(
                    data_w.as_ptr() as *const u8,
                    data_w.len() * std::mem::size_of::<u16>(),
                );
                RegSetValueExW(hkey, PCWSTR(val_w.as_ptr()), 0, REG_SZ, Some(bytes)).is_ok()
            } else {
                false
            }
        } else {
            RegDeleteValueW(hkey, PCWSTR(val_w.as_ptr())).is_ok()
        };
        let _ = RegCloseKey(hkey);
        ok
    }
}
