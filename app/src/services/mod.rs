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

use crate::json_mini::JsonValue;
use std::sync::atomic::{AtomicU32, Ordering};
use windows::core::PCWSTR;
use windows::Networking::Connectivity::{NetworkConnectivityLevel, NetworkInformation};
use windows::UI::Notifications::Management::{
    UserNotificationListener, UserNotificationListenerAccessStatus,
};
use windows::UI::Notifications::{KnownNotificationBindings, NotificationKinds};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{eMultimedia, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
    WINHTTP_FLAG_SECURE,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_GENERIC_READ, FILE_SHARE_READ, FILE_SHARE_WRITE,
    OPEN_EXISTING,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardLayout, GetKeyState, VK_CAPITAL};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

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

/// Returns active default audio render endpoint ID (changes when Bluetooth/USB headphones connect).
pub fn get_default_audio_output_id() -> Option<String> {
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia).ok()?;
        let pwstr = device.GetId().ok()?;
        let id = pwstr.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(pwstr.0 as *const _));
        id
    }
}

/// Queries built-in LCD backlight percentage via IOCTL_VIDEO_QUERY_DISPLAY_BRIGHTNESS (returns None on desktops).
pub fn get_display_brightness_pct() -> Option<u8> {
    #[repr(C)]
    #[derive(Default)]
    struct DisplayBrightness {
        display_policy: u8,
        ac_brightness: u8,
        dc_brightness: u8,
    }
    const IOCTL_VIDEO_QUERY_DISPLAY_BRIGHTNESS: u32 = 0x00230498;
    let path = to_wide_null(r"\\.\LCD");
    unsafe {
        let h: HANDLE = CreateFileW(
            PCWSTR(path.as_ptr()),
            FILE_GENERIC_READ.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            None,
        )
        .ok()?;
        let mut info = DisplayBrightness::default();
        let mut returned = 0u32;
        let ok = DeviceIoControl(
            h,
            IOCTL_VIDEO_QUERY_DISPLAY_BRIGHTNESS,
            None,
            0,
            Some(&mut info as *mut _ as *mut _),
            std::mem::size_of::<DisplayBrightness>() as u32,
            Some(&mut returned),
            None,
        )
        .is_ok();
        let _ = CloseHandle(h);
        if ok && returned >= 3 {
            let (_, ac, _) = get_battery_status();
            let val = if ac { info.ac_brightness } else { info.dc_brightness };
            Some(val.min(100))
        } else {
            None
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

pub fn get_foreground_input_lang() -> String {
    unsafe {
        let fg = GetForegroundWindow();
        let tid = if !fg.0.is_null() {
            GetWindowThreadProcessId(fg, None)
        } else {
            0
        };
        let hkl = GetKeyboardLayout(tid);
        let lang_id = (hkl.0 as usize) & 0x03FF;
        match lang_id {
            0x09 => "ENG",
            0x21 => "IND",
            0x11 => "JPN",
            0x12 => "KOR",
            0x04 => "ZHO",
            0x0C => "FRA",
            0x07 => "DEU",
            0x0A => "SPA",
            0x01 => "ARA",
            _ => "KBD",
        }
        .to_string()
    }
}

pub fn is_internet_connected() -> bool {
    if let Ok(profile) = NetworkInformation::GetInternetConnectionProfile() {
        if let Ok(lvl) = profile.GetNetworkConnectivityLevel() {
            return lvl == NetworkConnectivityLevel::InternetAccess;
        }
    }
    false
}

static LAST_NOTIF_ID: AtomicU32 = AtomicU32::new(0);

/// Polls Windows notification center on a background thread with safe fallback if OS access is denied.
pub fn poll_latest_windows_notification_bg<F>(cb: F)
where
    F: FnOnce(Option<(String, String, String)>) + Send + 'static,
{
    std::thread::spawn(move || {
        unsafe {
            let _ = RoInitialize(RO_INIT_MULTITHREADED);
        }
        let res = (|| -> Option<(String, String, String)> {
            let listener = UserNotificationListener::Current().ok()?;
            if listener.GetAccessStatus().ok()? != UserNotificationListenerAccessStatus::Allowed {
                return None;
            }
            let list = listener
                .GetNotificationsAsync(NotificationKinds::Toast)
                .ok()?
                .get()
                .ok()?;
            let count = list.Size().ok()?;
            if count == 0 {
                return None;
            }
            let notif = list.GetAt(count - 1).ok()?;
            let nid = notif.Id().ok()?;
            let prev = LAST_NOTIF_ID.swap(nid, Ordering::Relaxed);
            if prev == 0 || prev == nid {
                return None;
            }
            let app_name = notif
                .AppInfo()
                .and_then(|a| a.DisplayInfo())
                .and_then(|d| d.DisplayName())
                .map(|s| s.to_string())
                .unwrap_or_else(|_| "Notification".into());
            let mut title = String::new();
            let mut body = String::new();
            if let Ok(toast_binding) = KnownNotificationBindings::ToastGeneric() {
                if let Ok(binding) = notif.Notification().and_then(|n| n.Visual()).and_then(|v| v.GetBinding(&toast_binding)) {
                    if let Ok(elems) = binding.GetTextElements() {
                        let n = elems.Size().unwrap_or(0);
                        if n >= 1 {
                            if let Ok(t) = elems.GetAt(0).and_then(|e| e.Text()) {
                                title = t.to_string();
                            }
                        }
                        if n >= 2 {
                            if let Ok(b) = elems.GetAt(1).and_then(|e| e.Text()) {
                                body = b.to_string();
                            }
                        }
                    }
                }
            }
            Some((app_name, title, body))
        })();
        unsafe {
            RoUninitialize();
        }
        cb(res);
    });
}

pub fn https_post_json(host: &str, path: &str, body_json: &str) -> Option<String> {
    let agent = to_wide_null("Intip/1.3 (Windows Native Rust)");
    let host_w = to_wide_null(host);
    let path_w = to_wide_null(path);
    let verb_w = to_wide_null("POST");
    let hdrs = to_wide_null("Content-Type: application/json\r\n");
    let payload = body_json.as_bytes();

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

        let hdr_slice = &hdrs[..hdrs.len() - 1];
        let ok = WinHttpSendRequest(
            h_request,
            Some(hdr_slice),
            Some(payload.as_ptr() as *const _),
            payload.len() as u32,
            payload.len() as u32,
            0,
        )
        .is_ok()
            && WinHttpReceiveResponse(h_request, std::ptr::null_mut()).is_ok();

        let mut body = Vec::new();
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
                if body.len() > 256 * 1024 {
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

pub fn ask_gemini_bg<F>(api_key: String, prompt: String, cb: F)
where
    F: FnOnce(String) + Send + 'static,
{
    std::thread::spawn(move || {
        let key = api_key.trim();
        if key.is_empty() {
            cb("Set a Gemini API key in Settings -> Ask Intip for AI answers.".into());
            return;
        }
        let body = JsonValue::Object(vec![(
            "contents".into(),
            JsonValue::Array(vec![JsonValue::Object(vec![(
                "parts".into(),
                JsonValue::Array(vec![JsonValue::Object(vec![(
                    "text".into(),
                    JsonValue::Str(prompt),
                )])]),
            )])]),
        )])
        .to_pretty_string();
        let path = format!(
            "/v1beta/models/gemini-2.5-flash:generateContent?key={}",
            url_encode(key)
        );
        let reply = https_post_json("generativelanguage.googleapis.com", &path, &body)
            .and_then(|raw| {
                let j = JsonValue::parse(&raw)?;
                if let Some(err) = j.get("error").and_then(|e| e.get("message")).and_then(|m| m.as_str()) {
                    return Some(err.to_string());
                }
                let text = j
                    .get("candidates")?
                    .as_array()?
                    .first()?
                    .get("content")?
                    .get("parts")?
                    .as_array()?
                    .first()?
                    .get("text")?
                    .as_str()?;
                Some(text.trim().to_string())
            })
            .unwrap_or_else(|| "Gemini request failed or offline.".into());
        cb(reply);
    });
}
