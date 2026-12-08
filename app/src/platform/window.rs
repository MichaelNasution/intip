use windows::core::{Result, PCWSTR};
use windows::Win32::Foundation::{BOOL, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWINDOWATTRIBUTE};
use windows::Win32::Graphics::Gdi::{
    CombineRgn, CreateRectRgn, CreateRoundRectRgn, DeleteObject, EnumDisplayMonitors,
    EnumDisplaySettingsW, GetMonitorInfoW, SetWindowRgn, DEVMODEW, ENUM_CURRENT_SETTINGS, HDC,
    HMONITOR, MONITORINFOEXW, RGN_OR,
};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::HiDpi::{
    GetDpiForMonitor, GetDpiForWindow, SetProcessDpiAwarenessContext,
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, MDT_EFFECTIVE_DPI,
};
use windows::Win32::UI::Shell::{
    SHQueryUserNotificationState, QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, GetClassNameW, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect,
    SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, ShowWindow, SystemParametersInfoW,
    EVENT_SYSTEM_FOREGROUND, GWL_EXSTYLE, HWND_BOTTOM, HWND_TOPMOST, SPI_GETCLIENTAREAANIMATION,
    SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SW_SHOWNOACTIVATE,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, WINEVENT_OUTOFCONTEXT, WS_EX_NOACTIVATE,
    WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_MINIMIZEBOX, WS_POPUP,
};

pub const SHADOW_PAD_DIP: f32 = 24.0;

/// Fixed window outer dimensions (DIP) for the selected `size_scale` (1.0 .. 1.6).
/// Window is NEVER resized during open/close animations, only when `size_scale` or DPI changes.
/// Must hold the widest mode (`644` DIP Todo+Calendar) and tallest mode (`276` DIP AskOverlay) plus ears/shadow/dots.
pub fn fixed_window_dip(scale: f32) -> (f32, f32) {
    let s = scale.clamp(1.0, 1.6);
    let raw_w = (644.0 * s + 2.0 * (20.0 * s + SHADOW_PAD_DIP)).round().max(740.0) as i32;
    let w = (raw_w + (raw_w & 1)) as f32;
    let h = (276.0 * s + SHADOW_PAD_DIP + 28.0).round().max(328.0);
    (w, h)
}

pub fn init_dpi_awareness() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

/// Ensures only one live instance of Intip runs at a time.
pub fn acquire_single_instance() -> Option<HANDLE> {
    let name: Vec<u16> = "Local\\IntipNotch.SingleInstance\0".encode_utf16().collect();
    unsafe {
        let h = CreateMutexW(None, false, PCWSTR(name.as_ptr())).ok()?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let _ = windows::Win32::Foundation::CloseHandle(h);
            return None;
        }
        Some(h)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct MonitorRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub is_primary: bool,
    pub refresh_hz: u32,
    pub dpi_scale: f32,
}

pub fn system_animations_enabled() -> bool {
    let mut enabled = BOOL(1);
    unsafe {
        if SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some(&mut enabled as *mut BOOL as *mut core::ffi::c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .is_ok()
        {
            return enabled.as_bool();
        }
    }
    true
}

impl MonitorRect {
    pub fn width(&self) -> i32 {
        self.right - self.left
    }
    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }
}

pub fn query_monitor_refresh_hz(device_name: &[u16; 32]) -> u32 {
    let mut dm = DEVMODEW {
        dmSize: std::mem::size_of::<DEVMODEW>() as u16,
        ..Default::default()
    };
    let dev_ptr = if device_name[0] != 0 {
        PCWSTR(device_name.as_ptr())
    } else {
        PCWSTR::null()
    };
    unsafe {
        if EnumDisplaySettingsW(dev_ptr, ENUM_CURRENT_SETTINGS, &mut dm).as_bool()
            && dm.dmDisplayFrequency >= 30
        {
            return dm.dmDisplayFrequency;
        }
    }
    60
}

/// Applies Windows 11 native dark titlebar and rounded corners to standard windows (Settings).
pub fn apply_win11_window_chrome(hwnd: HWND) {
    unsafe {
        let dark: i32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWINDOWATTRIBUTE(20), // DWMWA_USE_IMMERSIVE_DARK_MODE
            &dark as *const _ as *const _,
            std::mem::size_of::<i32>() as u32,
        );
        let corner: i32 = 2; // DWMWCP_ROUND
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWINDOWATTRIBUTE(33), // DWMWA_WINDOW_CORNER_PREFERENCE
            &corner as *const _ as *const _,
            std::mem::size_of::<i32>() as u32,
        );
    }
}

pub fn enumerate_monitors() -> Vec<MonitorRect> {
    let mut list: Vec<MonitorRect> = Vec::new();
    unsafe extern "system" fn cb(hmon: HMONITOR, _hdc: HDC, _rc: *mut RECT, lparam: LPARAM) -> BOOL {
        let mut mi = MONITORINFOEXW::default();
        mi.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(hmon, &mut mi as *mut MONITORINFOEXW as *mut _).as_bool() {
            let vec = &mut *(lparam.0 as *mut Vec<MonitorRect>);
            let refresh_hz = query_monitor_refresh_hz(&mi.szDevice);
            let mut dpi_x = 96u32;
            let mut dpi_y = 96u32;
            let dpi_scale = if GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y).is_ok() && dpi_x >= 96 {
                (dpi_x as f32) / 96.0
            } else {
                1.0
            };
            vec.push(MonitorRect {
                left: mi.monitorInfo.rcMonitor.left,
                top: mi.monitorInfo.rcMonitor.top,
                right: mi.monitorInfo.rcMonitor.right,
                bottom: mi.monitorInfo.rcMonitor.bottom,
                is_primary: (mi.monitorInfo.dwFlags & 1) != 0,
                refresh_hz,
                dpi_scale,
            });
        }
        BOOL(1)
    }
    unsafe {
        let _ = EnumDisplayMonitors(HDC::default(), None, Some(cb), LPARAM(&mut list as *mut _ as isize));
    }
    if list.is_empty() {
        let dev = [0u16; 32];
        list.push(MonitorRect {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
            is_primary: true,
            refresh_hz: query_monitor_refresh_hz(&dev),
            dpi_scale: 1.0,
        });
    }
    list
}

pub fn select_monitor_from_list(mons: &[MonitorRect], index: usize) -> Option<MonitorRect> {
    mons.get(index)
        .copied()
        .or_else(|| mons.iter().copied().find(|m| m.is_primary))
        .or_else(|| mons.first().copied())
}

pub fn selected_monitor(index: usize) -> MonitorRect {
    let mons = enumerate_monitors();
    select_monitor_from_list(&mons, index).unwrap_or(mons[0])
}

pub fn create_fixed_notch_window(
    class_name: &[u16],
    hinstance: windows::Win32::Foundation::HMODULE,
    monitor: MonitorRect,
    size_scale: f32,
    is_screenshot: bool,
) -> Result<(HWND, f32, u32, u32)> {
    let title: Vec<u16> = "Intip\0".encode_utf16().collect();
    let ex_style = if is_screenshot {
        WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP
    } else {
        WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP
    };
    let (win_w_dip, win_h_dip) = fixed_window_dip(size_scale);

    let hwnd = unsafe {
        CreateWindowExW(
            ex_style,
            PCWSTR(class_name.as_ptr()),
            PCWSTR(title.as_ptr()),
            WS_POPUP,
            monitor.left,
            monitor.top,
            win_w_dip as i32,
            win_h_dip as i32,
            None,
            None,
            hinstance,
            None,
        )?
    };

    let dpi_scale = unsafe { (GetDpiForWindow(hwnd).max(96) as f32) / 96.0 };
    let px_w = (win_w_dip * dpi_scale).round() as u32;
    let px_h = (win_h_dip * dpi_scale).round() as u32;
    let x = monitor.left + (monitor.width() - px_w as i32) / 2;
    let y = if is_screenshot { monitor.top + 40 } else { monitor.top };

    unsafe {
        let z = if is_screenshot { HWND_BOTTOM } else { HWND_TOPMOST };
        let _ = SetWindowPos(hwnd, z, x, y, px_w as i32, px_h as i32, SWP_NOACTIVATE);
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }

    Ok((hwnd, dpi_scale, px_w, px_h))
}

pub fn position_fixed_window(hwnd: HWND, monitor: MonitorRect, dpi_scale: f32, size_scale: f32) -> (u32, u32) {
    let (win_w_dip, win_h_dip) = fixed_window_dip(size_scale);
    let px_w = (win_w_dip * dpi_scale).round() as u32;
    let px_h = (win_h_dip * dpi_scale).round() as u32;
    let x = monitor.left + (monitor.width() - px_w as i32) / 2;
    let y = monitor.top;
    unsafe {
        let _ = SetWindowPos(hwnd, HWND_TOPMOST, x, y, px_w as i32, px_h as i32, SWP_NOACTIVATE);
    }
    (px_w, px_h)
}

/// Applies click-through window region via SetWindowRgn so clicks outside the notch pass straight through.
/// Accounts for Classic concave top ears (`ear_px`) and optional top hover strip when closed.
pub fn apply_notch_hit_region(
    hwnd: HWND,
    x_px: i32,
    y_px: i32,
    w_px: i32,
    h_px: i32,
    radius_px: i32,
    ear_px: i32,
    classic: bool,
    classic_top_strip: bool,
    dpi_scale: f32,
) {
    unsafe {
        let r = (radius_px * 2).max(2);
        let top_y = if classic { -radius_px } else { y_px.max(0) };
        let rgn = CreateRoundRectRgn(
            (x_px - 1).max(0),
            top_y,
            x_px + w_px + 2,
            y_px + h_px + 2,
            r,
            r,
        );
        if classic {
            let ear_h = ear_px.max((8.0 * dpi_scale).round() as i32);
            let ear_strip = CreateRectRgn(
                (x_px - ear_px - 2).max(0),
                0,
                x_px + w_px + ear_px + 2,
                ear_h,
            );
            let _ = CombineRgn(rgn, rgn, ear_strip, RGN_OR);
            let _ = DeleteObject(ear_strip);
        }
        if classic_top_strip {
            let strip_h = (4.0 * dpi_scale).round() as i32;
            let extra = (18.0 * dpi_scale).round() as i32;
            let strip = CreateRectRgn((x_px - extra).max(0), 0, x_px + w_px + extra, strip_h.max(2));
            let _ = CombineRgn(rgn, rgn, strip, RGN_OR);
            let _ = DeleteObject(strip);
        }
        let _ = SetWindowRgn(hwnd, rgn, false);
    }
}

pub fn set_empty_hit_region(hwnd: HWND) {
    unsafe {
        let empty = CreateRectRgn(0, 0, 0, 0);
        let _ = SetWindowRgn(hwnd, empty, false);
    }
}

pub fn ensure_topmost(hwnd: HWND) {
    unsafe {
        let _ = SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE);
    }
}

pub fn set_notch_keyboard_focusable(hwnd: HWND, focusable: bool) {
    unsafe {
        let cur = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let next = if focusable {
            cur & !(WS_EX_NOACTIVATE.0 as isize)
        } else {
            cur | (WS_EX_NOACTIVATE.0 as isize)
        };
        if next != cur {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, next);
            let _ = SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED | SWP_NOACTIVATE,
            );
        }
        if focusable {
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

pub fn create_borderless_settings_window(
    class_name: &[u16],
    hinstance: windows::Win32::Foundation::HMODULE,
    monitor: MonitorRect,
) -> Result<HWND> {
    let title: Vec<u16> = "Intip Settings\0".encode_utf16().collect();
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP,
            PCWSTR(class_name.as_ptr()),
            PCWSTR(title.as_ptr()),
            WS_POPUP | WS_MINIMIZEBOX,
            monitor.left + 120,
            monitor.top + 80,
            654,
            556,
            None,
            None,
            hinstance,
            None,
        )?
    };
    let dpi = unsafe { (GetDpiForWindow(hwnd).max(96) as f32) / 96.0 };
    let px_w = (654.0 * dpi).round() as i32;
    let px_h = (556.0 * dpi).round() as i32;
    let x = monitor.left + (monitor.width() - px_w) / 2;
    let y = monitor.top + (monitor.height() - px_h) / 2;
    unsafe {
        let _ = SetWindowPos(hwnd, HWND::default(), x, y, px_w, px_h, SWP_NOZORDER | SWP_NOACTIVATE);
    }
    apply_win11_window_chrome(hwnd);
    Ok(hwnd)
}

pub fn install_foreground_hook(
    proc: unsafe extern "system" fn(HWINEVENTHOOK, u32, HWND, i32, i32, u32, u32),
) -> HWINEVENTHOOK {
    unsafe {
        SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            None,
            Some(proc),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        )
    }
}

pub fn uninstall_foreground_hook(hook: HWINEVENTHOOK) {
    if !hook.0.is_null() {
        unsafe {
            let _ = UnhookWinEvent(hook);
        }
    }
}

pub fn is_fullscreen_active(self_hwnd: HWND, monitor: MonitorRect) -> bool {
    unsafe {
        if let Ok(state) = SHQueryUserNotificationState() {
            if state == QUNS_BUSY
                || state == QUNS_RUNNING_D3D_FULL_SCREEN
                || state == QUNS_PRESENTATION_MODE
            {
                return true;
            }
        }
        let fg = GetForegroundWindow();
        if fg.0.is_null() || fg == self_hwnd {
            return false;
        }
        let mut cls_buf = [0u16; 128];
        let len = GetClassNameW(fg, &mut cls_buf) as usize;
        let cls = String::from_utf16_lossy(&cls_buf[..len]);
        if matches!(cls.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd") {
            return false;
        }
        let mut wr = RECT::default();
        if GetWindowRect(fg, &mut wr).is_err() {
            return false;
        }
        (wr.right - wr.left) >= monitor.width()
            && (wr.bottom - wr.top) >= monitor.height()
            && wr.left <= monitor.left + 2
            && wr.top <= monitor.top + 2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monitor_selection_falls_back_to_primary_when_unplugged_and_preserves_dpi() {
        let mons = [
            MonitorRect { left: -1920, top: 0, right: 0, bottom: 1080, is_primary: false, refresh_hz: 60, dpi_scale: 1.0 },
            MonitorRect { left: 0, top: 0, right: 2560, bottom: 1440, is_primary: true, refresh_hz: 144, dpi_scale: 1.5 },
        ];
        let left_mon = select_monitor_from_list(&mons, 0).unwrap();
        assert_eq!(left_mon.left, -1920);
        assert_eq!(left_mon.dpi_scale, 1.0);

        let fallback = select_monitor_from_list(&mons, 5).unwrap();
        assert!(fallback.is_primary);
        assert_eq!(fallback.dpi_scale, 1.5);
        assert_eq!(fallback.refresh_hz, 144);
    }
}
