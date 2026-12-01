#![allow(unused_imports)]

pub mod audio;
pub mod fx;
pub mod geo_tz;
pub mod ical;
pub mod lyrics;
pub mod media;
pub mod ocr;
pub mod prayer;
pub mod startup;

pub use audio::play_reminder_chime;
pub use fx::{evaluate_smart_input, refresh_currency_rates_bg, translate_online};
pub use geo_tz::{
    cached_weather, detect_auto_location_bg, refresh_weather_bg, world_clock_time,
    WeatherSnapshot, WORLD_CITIES,
};
pub use ical::{load_ics_events_bg, parse_ics_events};
pub use lyrics::{
    active_lyric_index, cached_lyrics, fetch_lyrics_lrclib_bg, parse_lrc, LyricsState,
};
pub use media::{
    cached_media_session, detect_active_media_session, media_seek, refresh_media_session_bg,
    send_media_next, send_media_pause, send_media_play_pause, send_media_prev,
    start_media_watcher, MediaSession,
};
pub use ocr::run_smart_ocr_async;
pub use prayer::{
    compute_prayer_times, moon_phase, next_prayer, PrayerCity, PrayerEntry, PRAYER_CITIES,
    PRAYER_METHODS,
};
pub use startup::{is_start_with_windows, set_start_with_windows};

use windows::core::PCWSTR;
use windows::Win32::Foundation::HWND;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{eMultimedia, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
    WINHTTP_FLAG_SECURE,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CAPITAL};

const CF_UNICODETEXT: u32 = 13;

pub fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn get_endpoint_volume() -> Option<IAudioEndpointVolume> {
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia).ok()?;
        device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None).ok()
    }
}

pub fn get_master_volume() -> (i32, bool) {
    if let Some(ep) = get_endpoint_volume() {
        unsafe {
            let level = ep.GetMasterVolumeLevelScalar().unwrap_or(0.65);
            let muted = ep.GetMute().map(|b| b.as_bool()).unwrap_or(false);
            return ((level * 100.0).round() as i32, muted);
        }
    }
    (65, false)
}

pub fn set_master_volume(percent: i32) {
    if let Some(ep) = get_endpoint_volume() {
        unsafe {
            let scalar = (percent.clamp(0, 100) as f32) / 100.0;
            let _ = ep.SetMasterVolumeLevelScalar(scalar, std::ptr::null());
            if percent > 0 {
                let _ = ep.SetMute(false, std::ptr::null());
            }
        }
    }
}

pub fn toggle_mute() {
    if let Some(ep) = get_endpoint_volume() {
        unsafe {
            let muted = ep.GetMute().map(|b| b.as_bool()).unwrap_or(false);
            let _ = ep.SetMute(!muted, std::ptr::null());
        }
    }
}

pub fn is_caps_lock_on() -> bool {
    unsafe { (GetKeyState(VK_CAPITAL.0 as i32) & 0x0001) != 0 }
}

pub fn get_battery_status() -> (u8, bool, bool) {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe {
        if GetSystemPowerStatus(&mut s).is_ok() {
            let has_battery = (s.BatteryFlag & 128) == 0 && s.BatteryLifePercent <= 100;
            let charging = s.ACLineStatus == 1;
            let pct = if s.BatteryLifePercent <= 100 {
                s.BatteryLifePercent
            } else {
                100
            };
            return (pct, charging, has_battery);
        }
    }
    (100, true, false)
}

pub fn read_clipboard_text() -> Option<String> {
    unsafe {
        if OpenClipboard(HWND::default()).is_err() {
            return None;
        }
        let result = (|| {
            let handle = GetClipboardData(CF_UNICODETEXT).ok()?;
            let hmem = windows::Win32::Foundation::HGLOBAL(handle.0);
            let ptr = GlobalLock(hmem) as *const u16;
            if ptr.is_null() {
                return None;
            }
            let mut len = 0usize;
            while *ptr.add(len) != 0 && len < 65536 {
                len += 1;
            }
            let slice = std::slice::from_raw_parts(ptr, len);
            let s = String::from_utf16_lossy(slice);
            let _ = GlobalUnlock(hmem);
            Some(s)
        })();
        let _ = CloseClipboard();
        result
    }
}

pub fn write_clipboard_text(text: &str) {
    unsafe {
        if OpenClipboard(HWND::default()).is_err() {
            return;
        }
        let _ = EmptyClipboard();
        let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        let bytes = wide.len() * 2;
        if let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE, bytes) {
            let dst = GlobalLock(hmem) as *mut u16;
            if !dst.is_null() {
                std::ptr::copy_nonoverlapping(wide.as_ptr(), dst, wide.len());
                let _ = GlobalUnlock(hmem);
                let _ = SetClipboardData(
                    CF_UNICODETEXT,
                    windows::Win32::Foundation::HANDLE(hmem.0),
                );
            }
        }
        let _ = CloseClipboard();
    }
}

pub fn https_get(host: &str, path: &str) -> Option<String> {
    let agent: Vec<u16> = "Intip/1.3 (Windows Native Rust; https://github.com/intip)\0"
        .encode_utf16()
        .collect();
    let host_w = to_wide_null(host);
    let path_w = to_wide_null(path);
    let verb_w = to_wide_null("GET");

    unsafe {
        let h_session = WinHttpOpen(
            PCWSTR(agent.as_ptr()),
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if h_session.is_null() {
            return None;
        }
        let h_connect = WinHttpConnect(h_session, PCWSTR(host_w.as_ptr()), 443, 0);
        if h_connect.is_null() {
            let _ = WinHttpCloseHandle(h_session);
            return None;
        }
        let h_request = WinHttpOpenRequest(
            h_connect,
            PCWSTR(verb_w.as_ptr()),
            PCWSTR(path_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        );
        if h_request.is_null() {
            let _ = WinHttpCloseHandle(h_connect);
            let _ = WinHttpCloseHandle(h_session);
            return None;
        }

        let mut body = Vec::new();
        let ok = WinHttpSendRequest(h_request, None, None, 0, 0, 0).is_ok()
            && WinHttpReceiveResponse(h_request, std::ptr::null_mut()).is_ok();
        if ok {
            loop {
                let mut avail = 0u32;
                if WinHttpQueryDataAvailable(h_request, &mut avail).is_err() || avail == 0 {
                    break;
                }
                let mut chunk = vec![0u8; avail.min(16384) as usize];
                let mut read = 0u32;
                if WinHttpReadData(
                    h_request,
                    chunk.as_mut_ptr() as *mut _,
                    chunk.len() as u32,
                    &mut read,
                )
                .is_err()
                    || read == 0
                {
                    break;
                }
                body.extend_from_slice(&chunk[..read as usize]);
                if body.len() > 512 * 1024 {
                    break;
                }
            }
        }

        let _ = WinHttpCloseHandle(h_request);
        let _ = WinHttpCloseHandle(h_connect);
        let _ = WinHttpCloseHandle(h_session);

        if body.is_empty() {
            None
        } else {
            String::from_utf8(body).ok()
        }
    }
}

pub fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}
