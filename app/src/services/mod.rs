#![allow(unused_imports)]

pub mod ai;
pub mod audio;
pub mod bluetooth;
pub mod fx;
pub mod geo_tz;
pub mod ical;
pub mod lyrics;
pub mod market;
pub mod media;
pub mod notes;
pub mod ocr;
pub mod prayer;
pub mod security;
pub mod startup;
pub mod world_clock;

pub use ai::{
    ask_gemini_chat_bg, language_name, summarize_offline_extractive, summarize_text_bg,
    translate_text_bg, verify_api_key_bg, ChatTurn, TRANSLATE_LANGUAGES,
};
pub use audio::play_reminder_chime;
pub use fx::{evaluate_smart_input, refresh_currency_rates_bg, translate_online};
pub use geo_tz::{
    cached_weather, detect_auto_location_bg, refresh_weather_bg, WeatherSnapshot,
};
pub use world_clock::{world_clock_city_time, WORLD_CLOCK_CITIES};
pub use ical::{load_ics_events_bg, parse_ics_events};
pub use lyrics::{
    active_lyric_index, cached_lyrics, fetch_lyrics_lrclib_bg, parse_lrc, LyricsState,
};
pub use market::{
    cached_ihsg, fetch_ihsg_sync, format_ihsg_pct, format_ihsg_price, refresh_ihsg_bg,
    seed_ihsg_fallback_if_unloaded, IhsgSnapshot,
};
pub use notes::{
    delete_note_bg, detect_microsoft_notes_provider, make_local_note_id, merge_synced_notes,
    note_color_rgb, open_note_in_microsoft_app, provider_display_name, push_note_bg,
    sync_notes_bg, NOTE_COLORS,
};
pub use media::{
    cached_media_session, detect_active_media_session, media_seek, refresh_media_session_bg,
    send_media_next, send_media_pause, send_media_play_pause, send_media_prev,
    start_media_watcher, MediaSession,
};
pub use ocr::run_smart_ocr_async;
pub use prayer::{
    compute_prayer_times_shifted, moon_phase_with_countdown,
    next_prayer_with_tomorrow, PrayerCity, PrayerEntry, PRAYER_CITIES, PRAYER_METHODS,
};
pub use startup::{is_start_with_windows, set_start_with_windows};

use crate::json_mini::JsonValue;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use windows::core::{implement, PCWSTR};
use windows::Foundation::TypedEventHandler;
use windows::Networking::Connectivity::{
    NetworkConnectivityLevel, NetworkInformation, NetworkStatusChangedEventHandler,
};
use windows::UI::Notifications::Management::{
    UserNotificationListener, UserNotificationListenerAccessStatus,
};
use windows::UI::Notifications::{
    KnownNotificationBindings, NotificationKinds, UserNotificationChangedEventArgs,
};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, WPARAM};
use windows::Win32::Media::Audio::Endpoints::{
    IAudioEndpointVolume, IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Impl,
};
use windows::Win32::Media::Audio::{
    eMultimedia, eRender, IMMDeviceEnumerator, IMMNotificationClient, IMMNotificationClient_Impl,
    MMDeviceEnumerator, AUDIO_VOLUME_NOTIFICATION_DATA, DEVICE_STATE,
};
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetTimeouts,
    WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_FLAG_SECURE,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_GENERIC_READ, FILE_SHARE_READ, FILE_SHARE_WRITE,
    OPEN_EXISTING,
};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED};
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardLayout, GetKeyState, VK_CAPITAL};
use windows::Win32::UI::Shell::PropertiesSystem::PROPERTYKEY;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId, PostMessageW};

const CF_UNICODETEXT: u32 = 13;

pub fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[derive(Debug, Clone)]
pub struct OsNotificationItem {
    pub id: u32,
    pub app_name: String,
    pub title: String,
    pub body: String,
    pub time_label: String,
}

static AUDIO_CACHE: OnceLock<Mutex<(i32, bool, Option<String>)>> = OnceLock::new();

#[implement(IAudioEndpointVolumeCallback)]
struct VolumeCb {
    wake: Arc<(Mutex<bool>, Condvar)>,
}

impl IAudioEndpointVolumeCallback_Impl for VolumeCb_Impl {
    fn OnNotify(&self, pnotify: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> windows::core::Result<()> {
        if !pnotify.is_null() {
            unsafe {
                let d = &*pnotify;
                let pct = (d.fMasterVolume * 100.0).round().clamp(0.0, 100.0) as i32;
                let muted = d.bMuted.as_bool();
                if let Ok(mut g) = AUDIO_CACHE.get_or_init(|| Mutex::new((65, false, None))).lock() {
                    g.0 = pct;
                    g.1 = muted;
                }
            }
        }
        if let Ok(mut dirty) = self.wake.0.lock() {
            *dirty = true;
            self.wake.1.notify_all();
        }
        Ok(())
    }
}

#[implement(IMMNotificationClient)]
struct DeviceNotifyCb {
    wake: Arc<(Mutex<bool>, Condvar)>,
}

impl IMMNotificationClient_Impl for DeviceNotifyCb_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> windows::core::Result<()> {
        if let Ok(mut d) = self.wake.0.lock() {
            *d = true;
            self.wake.1.notify_all();
        }
        Ok(())
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> windows::core::Result<()> {
        if let Ok(mut d) = self.wake.0.lock() {
            *d = true;
            self.wake.1.notify_all();
        }
        Ok(())
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> windows::core::Result<()> {
        if let Ok(mut d) = self.wake.0.lock() {
            *d = true;
            self.wake.1.notify_all();
        }
        Ok(())
    }
    fn OnDefaultDeviceChanged(
        &self,
        flow: windows::Win32::Media::Audio::EDataFlow,
        _: windows::Win32::Media::Audio::ERole,
        _: &PCWSTR,
    ) -> windows::core::Result<()> {
        if flow == eRender {
            if let Ok(mut d) = self.wake.0.lock() {
                *d = true;
                self.wake.1.notify_all();
            }
        }
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> windows::core::Result<()> {
        Ok(())
    }
}

pub fn cached_audio_volume() -> (i32, bool) {
    AUDIO_CACHE
        .get_or_init(|| Mutex::new((65, false, None)))
        .lock()
        .map(|g| (g.0, g.1))
        .unwrap_or((65, false))
}

pub fn cached_audio_output_id() -> Option<String> {
    AUDIO_CACHE
        .get_or_init(|| Mutex::new((65, false, None)))
        .lock()
        .ok()
        .and_then(|g| g.2.clone())
}

/// Starts a persistent MTA worker thread listening to Windows CoreAudio endpoint & volume events.
/// Posts `msg_id` (`wparam = 1` if default device changed) to `hwnd_raw` with zero idle polling.
pub fn start_audio_watcher(hwnd_raw: isize, msg_id: u32) {
    let init_vol = get_master_volume();
    let init_dev = get_default_audio_output_id();
    if let Ok(mut g) = AUDIO_CACHE.get_or_init(|| Mutex::new((65, false, None))).lock() {
        *g = (init_vol.0, init_vol.1, init_dev);
    }

    std::thread::Builder::new()
        .name("intip-audio-watch".into())
        .spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let wake = Arc::new((Mutex::new(false), Condvar::new()));
            let Ok(enumerator): Result<IMMDeviceEnumerator, _> =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
            else {
                CoUninitialize();
                return;
            };
            let dev_cb: IMMNotificationClient = DeviceNotifyCb { wake: wake.clone() }.into();
            let _ = enumerator.RegisterEndpointNotificationCallback(&dev_cb);

            let mut cur_ep: Option<IAudioEndpointVolume> = None;
            let vol_cb: IAudioEndpointVolumeCallback = VolumeCb { wake: wake.clone() }.into();
            let mut last_dev_id = get_default_audio_output_id();
            let mut last_vol;

            let bind_ep = |cur: &mut Option<IAudioEndpointVolume>,
                           ep_cb: &IAudioEndpointVolumeCallback|
             -> (Option<String>, (i32, bool)) {
                if let Some(old) = cur.take() {
                    let _ = old.UnregisterControlChangeNotify(ep_cb);
                }
                let mut dev_id = None;
                let mut vol = (65, false);
                if let Ok(dev) = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia) {
                    if let Ok(pw) = dev.GetId() {
                        dev_id = pw.to_string().ok();
                        windows::Win32::System::Com::CoTaskMemFree(Some(pw.0 as *const _));
                    }
                    if let Ok(ep) = dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                        let lvl = ep.GetMasterVolumeLevelScalar().unwrap_or(0.65);
                        let mutd = ep.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                        vol = ((lvl * 100.0).round() as i32, mutd);
                        let _ = ep.RegisterControlChangeNotify(ep_cb);
                        *cur = Some(ep);
                    }
                }
                (dev_id, vol)
            };

            let (d0, v0) = bind_ep(&mut cur_ep, &vol_cb);
            last_dev_id = d0.clone().or(last_dev_id);
            last_vol = v0;
            if let Ok(mut g) = AUDIO_CACHE.get_or_init(|| Mutex::new((65, false, None))).lock() {
                *g = (last_vol.0, last_vol.1, last_dev_id.clone());
            }

            loop {
                if let Ok(mut dirty) = wake.0.lock() {
                    while !*dirty {
                        dirty = wake.1.wait(dirty).unwrap_or_else(|e| e.into_inner());
                    }
                    *dirty = false;
                }
                let cur_id = if let Ok(dev) = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia) {
                    dev.GetId().ok().and_then(|pw| {
                        let s = pw.to_string().ok();
                        windows::Win32::System::Com::CoTaskMemFree(Some(pw.0 as *const _));
                        s
                    })
                } else {
                    None
                };
                let dev_changed = cur_id != last_dev_id;
                let new_vol = if dev_changed {
                    let (d, v) = bind_ep(&mut cur_ep, &vol_cb);
                    last_dev_id = d;
                    v
                } else {
                    cached_audio_volume()
                };
                if let Ok(mut g) = AUDIO_CACHE.get_or_init(|| Mutex::new((65, false, None))).lock() {
                    *g = (new_vol.0, new_vol.1, last_dev_id.clone());
                }
                let vol_changed = new_vol != last_vol;
                last_vol = new_vol;
                if dev_changed || vol_changed {
                    let _ = PostMessageW(
                        HWND(hwnd_raw as *mut _),
                        msg_id,
                        WPARAM(if dev_changed { 1 } else { 0 }),
                        LPARAM(0),
                    );
                }
            }
        })
        .ok();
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

pub fn get_battery_status_full() -> (u8, bool, bool, u32) {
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
            let rem_sec = if s.BatteryLifeTime != u32::MAX {
                s.BatteryLifeTime
            } else {
                0
            };
            return (pct, charging, has_battery, rem_sec);
        }
    }
    (100, true, false, 0)
}

pub fn get_battery_status() -> (u8, bool, bool) {
    let (pct, charging, has_bat, _) = get_battery_status_full();
    (pct, charging, has_bat)
}

/// Checks standard Windows / password-manager clipboard exclusion formats so
/// secrets copied from Bitwarden, 1Password, KeePass, or Windows Hello are never stored.
pub fn should_ignore_clipboard() -> bool {
    static PRIVACY_FMTS: OnceLock<[u32; 3]> = OnceLock::new();
    let fmts = PRIVACY_FMTS.get_or_init(|| unsafe {
        [
            RegisterClipboardFormatW(PCWSTR(to_wide_null("ExcludeClipboardContentFromMonitorProcessing").as_ptr())),
            RegisterClipboardFormatW(PCWSTR(to_wide_null("Clipboard Viewer Ignore").as_ptr())),
            RegisterClipboardFormatW(PCWSTR(to_wide_null("CanIncludeInClipboardHistory").as_ptr())),
        ]
    });
    unsafe {
        // Note: ExcludeClipboardContentFromMonitorProcessing & Clipboard Viewer Ignore mean "skip" if present.
        // CanIncludeInClipboardHistory has DWORD 0 when excluded; if format absent, normal capture proceeds.
        for &fmt in &fmts[..2] {
            if fmt != 0 && IsClipboardFormatAvailable(fmt).is_ok() {
                return true;
            }
        }
        if fmts[2] != 0 && IsClipboardFormatAvailable(fmts[2]).is_ok() {
            if let Ok(handle) = GetClipboardData(fmts[2]) {
                let hmem = windows::Win32::Foundation::HGLOBAL(handle.0);
                let ptr = GlobalLock(hmem) as *const u32;
                if !ptr.is_null() {
                    let allow = *ptr;
                    let _ = GlobalUnlock(hmem);
                    if allow == 0 {
                        return true;
                    }
                }
            }
        }
    }
    false
}

pub fn read_clipboard_text() -> Option<String> {
    unsafe {
        if OpenClipboard(HWND::default()).is_err() {
            return None;
        }
        let result = (|| {
            if should_ignore_clipboard() {
                return None;
            }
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

fn open_winhttp_session() -> *mut core::ffi::c_void {
    let agent: Vec<u16> = "Intip/1.3 (Windows Native Rust; https://github.com/intip)\0"
        .encode_utf16()
        .collect();
    unsafe {
        let h_session = WinHttpOpen(
            PCWSTR(agent.as_ptr()),
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if !h_session.is_null() {
            let _ = WinHttpSetTimeouts(h_session, 6000, 6000, 8000, 12000);
        }
        h_session
    }
}

fn winhttp_request(
    host: &str,
    path: &str,
    verb: &str,
    headers: Option<&str>,
    payload: Option<&[u8]>,
    max_bytes: usize,
) -> Option<String> {
    let host_w = to_wide_null(host);
    let path_w = to_wide_null(path);
    let verb_w = to_wide_null(verb);
    let hdr_w = headers.map(to_wide_null);

    unsafe {
        let h_session = open_winhttp_session();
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

        let hdr_slice = hdr_w.as_ref().map(|v| &v[..v.len().saturating_sub(1)]);
        let (ptr, len) = match payload {
            Some(p) => (Some(p.as_ptr() as *const _), p.len() as u32),
            None => (None, 0),
        };
        let mut body = Vec::new();
        let ok = WinHttpSendRequest(h_request, hdr_slice, ptr, len, len, 0).is_ok()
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
                if body.len() > max_bytes {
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

pub fn https_get(host: &str, path: &str) -> Option<String> {
    winhttp_request(host, path, "GET", None, None, 512 * 1024)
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
static NOTIF_ENABLED: AtomicBool = AtomicBool::new(false);
static NOTIF_WAKE: OnceLock<Arc<(Mutex<bool>, Condvar)>> = OnceLock::new();
static RECENT_NOTIFS: OnceLock<Mutex<Vec<OsNotificationItem>>> = OnceLock::new();
static LATEST_NOTIF_POPUP: OnceLock<Mutex<Option<(String, String, String)>>> = OnceLock::new();

pub fn recent_notifications() -> Vec<OsNotificationItem> {
    RECENT_NOTIFS
        .get_or_init(|| Mutex::new(Vec::new()))
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default()
}

pub fn clear_recent_notifications() {
    if let Ok(mut g) = RECENT_NOTIFS.get_or_init(|| Mutex::new(Vec::new())).lock() {
        g.clear();
    }
}

pub fn take_latest_notif_popup() -> Option<(String, String, String)> {
    LATEST_NOTIF_POPUP
        .get_or_init(|| Mutex::new(None))
        .lock()
        .ok()
        .and_then(|mut g| g.take())
}

pub fn set_notification_watcher_enabled(enabled: bool) {
    let prev = NOTIF_ENABLED.swap(enabled, Ordering::Relaxed);
    if enabled && !prev {
        if let Some(w) = NOTIF_WAKE.get() {
            if let Ok(mut d) = w.0.lock() {
                *d = true;
                w.1.notify_all();
            }
        }
    }
}

fn read_listener_notifications(listener: &UserNotificationListener) -> Option<Vec<OsNotificationItem>> {
    if listener.GetAccessStatus().ok()? != UserNotificationListenerAccessStatus::Allowed {
        return None;
    }
    let list = listener.GetNotificationsAsync(NotificationKinds::Toast).ok()?.get().ok()?;
    let count = list.Size().ok()?;
    let mut items = Vec::with_capacity(count.min(20) as usize);
    let start = count.saturating_sub(20);
    for idx in (start..count).rev() {
        let Ok(notif) = list.GetAt(idx) else { continue };
        let Ok(nid) = notif.Id() else { continue };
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
        items.push(OsNotificationItem {
            id: nid,
            app_name,
            title,
            body,
            time_label: crate::time_util::LocalDateTime::now().format_hhmm(),
        });
    }
    Some(items)
}

/// Starts ONE persistent MTA WinRT thread listening to `UserNotificationListener::NotificationChanged`
/// (replaces 3.2s thread-spawning polling; uses 0% CPU when idle or disabled).
pub fn start_notification_watcher(hwnd_raw: isize, msg_id: u32, initial_enabled: bool) {
    NOTIF_ENABLED.store(initial_enabled, Ordering::Relaxed);
    let wake = NOTIF_WAKE
        .get_or_init(|| Arc::new((Mutex::new(initial_enabled), Condvar::new())))
        .clone();

    std::thread::Builder::new()
        .name("intip-notif-watch".into())
        .spawn(move || unsafe {
            let _ = RoInitialize(RO_INIT_MULTITHREADED);
            let listener = UserNotificationListener::Current().ok();
            if let Some(ref l) = listener {
                let w = wake.clone();
                let _ = l.NotificationChanged(&TypedEventHandler::<
                    UserNotificationListener,
                    UserNotificationChangedEventArgs,
                >::new(move |_, _| {
                    if NOTIF_ENABLED.load(Ordering::Relaxed) {
                        if let Ok(mut d) = w.0.lock() {
                            *d = true;
                            w.1.notify_all();
                        }
                    }
                    Ok(())
                }));
            }

            loop {
                if NOTIF_ENABLED.load(Ordering::Relaxed) {
                    if let Some(ref l) = listener {
                        if let Some(items) = read_listener_notifications(l) {
                            let newest = items.first().cloned();
                            if let Ok(mut recent) = RECENT_NOTIFS.get_or_init(|| Mutex::new(Vec::new())).lock() {
                                *recent = items;
                            }
                            if let Some(top) = newest {
                                let prev = LAST_NOTIF_ID.swap(top.id, Ordering::Relaxed);
                                if prev != 0 && prev != top.id {
                                    if let Ok(mut pop) = LATEST_NOTIF_POPUP.get_or_init(|| Mutex::new(None)).lock() {
                                        *pop = Some((top.app_name, top.title, top.body));
                                    }
                                    let _ = PostMessageW(HWND(hwnd_raw as *mut _), msg_id, WPARAM(1), LPARAM(0));
                                } else {
                                    let _ = PostMessageW(HWND(hwnd_raw as *mut _), msg_id, WPARAM(0), LPARAM(0));
                                }
                            }
                        }
                    }
                }

                if let Ok(mut dirty) = wake.0.lock() {
                    *dirty = false;
                    let timeout = if NOTIF_ENABLED.load(Ordering::Relaxed) {
                        std::time::Duration::from_secs(18)
                    } else {
                        std::time::Duration::from_secs(600)
                    };
                    let (g, _) = wake
                        .1
                        .wait_timeout_while(dirty, timeout, |d| !*d)
                        .unwrap_or_else(|e| e.into_inner());
                    drop(g);
                }
            }
        })
        .ok();
}

/// Registers WinRT `NetworkStatusChanged` once so Wi-Fi/Internet state changes notify the UI
/// without polling `GetInternetConnectionProfile` every 1.2s.
pub fn start_network_watcher(hwnd_raw: isize, msg_id: u32) {
    let _ = NetworkInformation::NetworkStatusChanged(&NetworkStatusChangedEventHandler::new(move |_| {
        unsafe {
            let _ = PostMessageW(HWND(hwnd_raw as *mut _), msg_id, WPARAM(0), LPARAM(0));
        }
        Ok(())
    }));
}

pub fn https_post_json(host: &str, path: &str, body_json: &str) -> Option<String> {
    winhttp_request(
        host,
        path,
        "POST",
        Some("Content-Type: application/json\r\n"),
        Some(body_json.as_bytes()),
        256 * 1024,
    )
}
