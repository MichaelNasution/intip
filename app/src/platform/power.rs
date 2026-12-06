#![allow(dead_code)]

use windows::Win32::Foundation::{HANDLE, HWND};
use windows::Win32::System::Power::{
    RegisterPowerSettingNotification, UnregisterPowerSettingNotification, HPOWERNOTIFY,
    POWERBROADCAST_SETTING,
};
use windows::Win32::System::SystemServices::{
    GUID_ACDC_POWER_SOURCE, GUID_BATTERY_PERCENTAGE_REMAINING,
};
use windows::Win32::UI::WindowsAndMessaging::DEVICE_NOTIFY_WINDOW_HANDLE;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerSettingEvent {
    AcLineChanged(bool),
    BatteryPercent(u8),
}

/// Registers event-driven AC/DC and battery percentage change notifications on `hwnd`.
pub struct PowerNotifyHandles {
    ac_handle: Option<HPOWERNOTIFY>,
    pct_handle: Option<HPOWERNOTIFY>,
}

impl PowerNotifyHandles {
    pub fn register(hwnd: HWND) -> Self {
        unsafe {
            let ac_handle = RegisterPowerSettingNotification(
                HANDLE(hwnd.0),
                &GUID_ACDC_POWER_SOURCE,
                DEVICE_NOTIFY_WINDOW_HANDLE,
            )
            .ok();
            let pct_handle = RegisterPowerSettingNotification(
                HANDLE(hwnd.0),
                &GUID_BATTERY_PERCENTAGE_REMAINING,
                DEVICE_NOTIFY_WINDOW_HANDLE,
            )
            .ok();
            Self {
                ac_handle,
                pct_handle,
            }
        }
    }
}

impl Drop for PowerNotifyHandles {
    fn drop(&mut self) {
        unsafe {
            if let Some(h) = self.ac_handle.take() {
                let _ = UnregisterPowerSettingNotification(h);
            }
            if let Some(h) = self.pct_handle.take() {
                let _ = UnregisterPowerSettingNotification(h);
            }
        }
    }
}

/// Parses `WM_POWERBROADCAST` with `wparam == PBT_POWERSETTINGCHANGE` (`0x8013`).
pub unsafe fn parse_power_setting_change(lparam_ptr: isize) -> Option<PowerSettingEvent> {
    if lparam_ptr == 0 {
        return None;
    }
    let pbs = &*(lparam_ptr as *const POWERBROADCAST_SETTING);
    if pbs.DataLength < 4 {
        return None;
    }
    let raw_bytes = std::slice::from_raw_parts(pbs.Data.as_ptr(), 4);
    let val = u32::from_le_bytes([raw_bytes[0], raw_bytes[1], raw_bytes[2], raw_bytes[3]]);
    if pbs.PowerSetting == GUID_ACDC_POWER_SOURCE {
        // 0 = PoAc (plugged in), 1 = PoDc (battery), 2 = PoHot (UPS)
        Some(PowerSettingEvent::AcLineChanged(val == 0))
    } else if pbs.PowerSetting == GUID_BATTERY_PERCENTAGE_REMAINING {
        Some(PowerSettingEvent::BatteryPercent(val.min(100) as u8))
    } else {
        None
    }
}
