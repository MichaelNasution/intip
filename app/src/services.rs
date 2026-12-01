use crate::model::LyricLine;
use chrono::{Datelike, Local, Timelike, Utc};
use std::collections::HashMap;
use std::process::Command;
use std::sync::{Mutex, OnceLock};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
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
use windows::Win32::UI::Input::KeyboardAndMouse::{
    keybd_event, GetKeyState, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, VK_CAPITAL,
    VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowTextW, IsWindowVisible,
};

const CF_UNICODETEXT: u32 = 13;

// ==================== MEDIA KEYS & CORE AUDIO VOLUME ====================
pub fn send_media_play_pause() {
    send_vk(VK_MEDIA_PLAY_PAUSE.0 as u8);
}

pub fn send_media_next() {
    send_vk(VK_MEDIA_NEXT_TRACK.0 as u8);
}

pub fn send_media_prev() {
    send_vk(VK_MEDIA_PREV_TRACK.0 as u8);
}

fn send_vk(vk: u8) {
    unsafe {
        keybd_event(vk, 0, KEYEVENTF_EXTENDEDKEY, 0);
        keybd_event(vk, 0, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP, 0);
    }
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

// ==================== SYSTEM STATUS (BATTERY, CAPS, FULLSCREEN, CLIPBOARD) ====================
pub fn is_caps_lock_on() -> bool {
    unsafe { (GetKeyState(VK_CAPITAL.0 as i32) & 0x0001) != 0 }
}

pub fn get_battery_status() -> (u8, bool, bool) {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe {
        if GetSystemPowerStatus(&mut s).is_ok() {
            let has_battery = (s.BatteryFlag & 128) == 0 && s.BatteryLifePercent <= 100;
            let charging = s.ACLineStatus == 1;
            let pct = if s.BatteryLifePercent <= 100 { s.BatteryLifePercent } else { 100 };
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

// ==================== ACTIVE MEDIA SESSION DETECTION ====================
#[derive(Debug, Clone)]
pub struct MediaSession {
    pub title: String,
    pub artist: String,
    pub source: String,
    pub found: bool,
}

pub fn detect_active_media_session() -> MediaSession {
    let mut found: Option<MediaSession> = None;

    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        if !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }
        let mut buf = [0u16; 256];
        let len = GetWindowTextW(hwnd, &mut buf) as usize;
        if len == 0 {
            return BOOL(1);
        }
        let title = String::from_utf16_lossy(&buf[..len]);
        let slot = &mut *(lparam.0 as *mut Option<MediaSession>);

        if let Some(clean) = title.strip_suffix(" - YouTube Music") {
            *slot = Some(split_artist_track(clean, "YouTube Music"));
            return BOOL(0);
        }
        if let Some(clean) = title.strip_suffix(" - YouTube") {
            if !clean.eq_ignore_ascii_case("YouTube") {
                *slot = Some(split_artist_track(clean, "YouTube"));
                return BOOL(0);
            }
        }
        if let Some(clean) = title.strip_suffix(" - VLC media player") {
            *slot = Some(MediaSession {
                title: clean.trim().to_string(),
                artist: "VLC Media Player".into(),
                source: "VLC".into(),
                found: true,
            });
            return BOOL(0);
        }
        if title.contains(" • Spotify") || title.ends_with(" - Spotify") {
            let clean = title.split('•').next().unwrap_or(&title).trim();
            *slot = Some(split_artist_track(clean, "Spotify"));
            return BOOL(0);
        }
        BOOL(1)
    }

    unsafe {
        let _ = EnumWindows(Some(enum_cb), LPARAM(&mut found as *mut _ as isize));
    }

    found.unwrap_or(MediaSession {
        title: "Midnight Lo-Fi".into(),
        artist: "Ambient Studio".into(),
        source: "Ready".into(),
        found: false,
    })
}

fn split_artist_track(raw: &str, source: &str) -> MediaSession {
    if let Some((artist, track)) = raw.split_once(" - ") {
        MediaSession {
            title: track.trim().to_string(),
            artist: artist.trim().to_string(),
            source: source.to_string(),
            found: true,
        }
    } else {
        MediaSession {
            title: raw.trim().to_string(),
            artist: source.to_string(),
            source: source.to_string(),
            found: true,
        }
    }
}

// ==================== SYNCED LYRICS ====================
pub fn default_demo_lyrics() -> Vec<LyricLine> {
    vec![
        LyricLine { time_sec: 0.0, text: "Soft city lights glowing through the glass".into() },
        LyricLine { time_sec: 4.0, text: "Calm focus beats floating up above".into() },
        LyricLine { time_sec: 8.0, text: "Quiet by design, right at the top edge".into() },
        LyricLine { time_sec: 12.0, text: "Drag files, stay hydrated, keep your rhythm".into() },
        LyricLine { time_sec: 16.0, text: "Play any track to sync live lyrics here".into() },
    ]
}

// ==================== WINHTTP HELPER (ZERO EXTRA CRATES) ====================
pub fn https_get(host: &str, path: &str) -> Option<String> {
    let agent: Vec<u16> = "Intip/1.0 (Windows Native Rust)\0".encode_utf16().collect();
    let host_w: Vec<u16> = host.encode_utf16().chain(std::iter::once(0)).collect();
    let path_w: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    let verb_w: Vec<u16> = "GET\0".encode_utf16().collect();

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

pub fn translate_online(text: &str, from: &str, to: &str) -> String {
    let path = format!(
        "/get?q={}&langpair={}|{}",
        url_encode(text.trim()),
        url_encode(from),
        url_encode(to)
    );
    if let Some(json) = https_get("api.mymemory.translated.net", &path) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&json) {
            if let Some(t) = v["responseData"]["translatedText"].as_str() {
                if !t.is_empty() {
                    return t.to_string();
                }
            }
        }
    }
    "Offline — connect to internet to translate.".into()
}

// ==================== WEATHER & MOON & WORLD CLOCK ====================
#[derive(Debug, Clone)]
pub struct WeatherSnapshot {
    pub temp_c: i32,
    pub summary: String,
    pub icon: String,
}

static WEATHER_CACHE: OnceLock<Mutex<WeatherSnapshot>> = OnceLock::new();

pub fn cached_weather() -> WeatherSnapshot {
    WEATHER_CACHE
        .get_or_init(|| {
            Mutex::new(WeatherSnapshot {
                temp_c: 29,
                summary: "Partly cloudy".into(),
                icon: "⛅".into(),
            })
        })
        .lock()
        .unwrap()
        .clone()
}

pub fn refresh_weather_bg(lat: f64, lon: f64) {
    std::thread::spawn(move || {
        let path = format!(
            "/weatherapi/locationforecast/2.0/compact?lat={:.4}&lon={:.4}",
            lat, lon
        );
        if let Some(json) = https_get("api.met.no", &path) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&json) {
                if let Some(ts0) = v["properties"]["timeseries"].as_array().and_then(|a| a.first()) {
                    if let Some(temp) = ts0["data"]["instant"]["details"]["air_temperature"].as_f64() {
                        let code = ts0["data"]["next_1_hours"]["summary"]["symbol_code"]
                            .as_str()
                            .unwrap_or("partlycloudy");
                        let (summary, icon) = if code.contains("rain") {
                            ("Rain", "🌧")
                        } else if code.contains("thunder") {
                            ("Storm", "⛈")
                        } else if code.contains("cloudy") && !code.contains("partly") {
                            ("Cloudy", "☁")
                        } else if code.contains("clear") {
                            ("Clear sky", "☀")
                        } else {
                            ("Partly cloudy", "⛅")
                        };
                        if let Some(lock) = WEATHER_CACHE.get() {
                            if let Ok(mut w) = lock.lock() {
                                w.temp_c = temp.round() as i32;
                                w.summary = summary.into();
                                w.icon = icon.into();
                            }
                        }
                    }
                }
            }
        }
    });
}

pub fn moon_phase() -> (&'static str, &'static str, i32) {
    const SYNODIC: f64 = 29.53058867;
    let known = chrono::NaiveDate::from_ymd_opt(2000, 1, 6)
        .unwrap()
        .and_hms_opt(18, 14, 0)
        .unwrap()
        .and_utc();
    let days = (Utc::now() - known).num_seconds() as f64 / 86400.0;
    let age = ((days % SYNODIC) + SYNODIC) % SYNODIC;
    let phase = age / SYNODIC;
    let illum = ((1.0 - (2.0 * std::f64::consts::PI * phase).cos()) * 50.0).round() as i32;
    let (name, icon) = if !(0.03..=0.97).contains(&phase) {
        ("New Moon", "🌑")
    } else if phase < 0.22 {
        ("Waxing Crescent", "🌒")
    } else if phase < 0.28 {
        ("First Quarter", "🌓")
    } else if phase < 0.47 {
        ("Waxing Gibbous", "🌔")
    } else if phase < 0.53 {
        ("Full Moon", "🌕")
    } else if phase < 0.72 {
        ("Waning Gibbous", "🌖")
    } else if phase < 0.78 {
        ("Last Quarter", "🌗")
    } else {
        ("Waning Crescent", "🌘")
    };
    (name, icon, illum)
}

pub const WORLD_CITIES: &[(&str, i32)] = &[
    ("Jakarta", 7),
    ("Singapore", 8),
    ("Tokyo", 9),
    ("Seoul", 9),
    ("Sydney", 11),
    ("Dubai", 4),
    ("Riyadh", 3),
    ("London", 0),
    ("Paris", 1),
    ("New York", -5),
    ("Los Angeles", -8),
];

pub fn world_clock_time(city: &str) -> String {
    let offset = WORLD_CITIES
        .iter()
        .find(|(c, _)| c.eq_ignore_ascii_case(city))
        .map(|(_, o)| *o)
        .unwrap_or(0);
    let dt = Utc::now() + chrono::Duration::hours(offset as i64);
    dt.format("%H:%M").to_string()
}

// ==================== PRAYER TIMES (OFFLINE SOLAR MATH) ====================
#[derive(Debug, Clone, Copy)]
pub struct PrayerCity {
    pub name: &'static str,
    pub lat: f64,
    pub lon: f64,
    pub method: &'static str,
}

pub const PRAYER_CITIES: &[PrayerCity] = &[
    PrayerCity { name: "Jakarta", lat: -6.2088, lon: 106.8456, method: "Kemenag" },
    PrayerCity { name: "Surabaya", lat: -7.2575, lon: 112.7521, method: "Kemenag" },
    PrayerCity { name: "Bandung", lat: -6.9175, lon: 107.6191, method: "Kemenag" },
    PrayerCity { name: "Yogyakarta", lat: -7.7956, lon: 110.3695, method: "Kemenag" },
    PrayerCity { name: "Medan", lat: 3.5952, lon: 98.6722, method: "Kemenag" },
    PrayerCity { name: "Kuala Lumpur", lat: 3.1390, lon: 101.6869, method: "JAKIM" },
    PrayerCity { name: "Singapore", lat: 1.3521, lon: 103.8198, method: "MUIS" },
    PrayerCity { name: "Mecca", lat: 21.4225, lon: 39.8262, method: "UmmAlQura" },
    PrayerCity { name: "London", lat: 51.5074, lon: -0.1278, method: "MWL" },
    PrayerCity { name: "New York", lat: 40.7128, lon: -74.0060, method: "ISNA" },
    PrayerCity { name: "Tokyo", lat: 35.6762, lon: 139.6503, method: "MWL" },
];

pub const PRAYER_METHODS: &[&str] = &["Kemenag", "JAKIM", "MUIS", "MWL", "ISNA", "Egyptian", "UmmAlQura"];

#[derive(Debug, Clone)]
pub struct PrayerEntry {
    pub name: &'static str,
    pub minutes: i32,
}

impl PrayerEntry {
    pub fn hhmm(&self) -> String {
        format!("{:02}:{:02}", (self.minutes / 60) % 24, self.minutes % 60)
    }
}

pub fn compute_prayer_times(lat: f64, lon: f64, method: &str) -> Vec<PrayerEntry> {
    let now = Local::now();
    let tz = now.offset().local_minus_utc() as f64 / 3600.0;
    let jd = to_julian_day(now.year(), now.month() as i32, now.day() as i32) - lon / 360.0;
    let (decl, eq_time) = sun_position(jd + 0.5);
    let dhuhr = fix_hour(12.0 + tz - lon / 15.0 - eq_time);

    let (fajr_ang, isha_ang, isha_after_maghrib) = match method {
        "Kemenag" | "JAKIM" | "MUIS" => (20.0, 18.0, 0.0),
        "ISNA" => (15.0, 15.0, 0.0),
        "Egyptian" => (19.5, 17.5, 0.0),
        "UmmAlQura" => (18.5, 0.0, 90.0),
        _ => (18.0, 17.0, 0.0),
    };

    let maghrib = dhuhr + sun_angle_time(0.833, lat, decl);
    let fajr = dhuhr - sun_angle_time(fajr_ang, lat, decl);
    let isha = if isha_after_maghrib > 0.0 {
        maghrib + isha_after_maghrib / 60.0
    } else {
        dhuhr + sun_angle_time(isha_ang, lat, decl)
    };
    let asr_angle = -(1.0 / (1.0 + (lat - decl).abs().to_radians().tan())).atan().to_degrees();
    let asr = dhuhr + sun_angle_time(-asr_angle, lat, decl);

    vec![
        PrayerEntry { name: "Fajr", minutes: hours_to_min(fajr) },
        PrayerEntry { name: "Dhuhr", minutes: hours_to_min(dhuhr) },
        PrayerEntry { name: "Asr", minutes: hours_to_min(asr) },
        PrayerEntry { name: "Maghrib", minutes: hours_to_min(maghrib) },
        PrayerEntry { name: "Isha", minutes: hours_to_min(isha) },
    ]
}

pub fn next_prayer(schedule: &[PrayerEntry]) -> (PrayerEntry, i32) {
    let now = Local::now();
    let now_min = (now.hour() * 60 + now.minute()) as i32;
    for p in schedule {
        if p.minutes > now_min {
            return (p.clone(), p.minutes - now_min);
        }
    }
    let first = schedule[0].clone();
    (first.clone(), 1440 - now_min + first.minutes)
}

fn to_julian_day(mut y: i32, mut m: i32, d: i32) -> f64 {
    if m <= 2 {
        y -= 1;
        m += 12;
    }
    let a = (y as f64 / 100.0).floor();
    let b = 2.0 - a + (a / 4.0).floor();
    (365.25 * (y + 4716) as f64).floor() + (30.6001 * (m + 1) as f64).floor() + d as f64 + b - 1524.5
}

fn sun_position(jd: f64) -> (f64, f64) {
    let d = jd - 2451545.0;
    let g = fix_angle(357.529 + 0.98560028 * d);
    let q = fix_angle(280.459 + 0.98564736 * d);
    let l = fix_angle(q + 1.915 * g.to_radians().sin() + 0.020 * (2.0 * g).to_radians().sin());
    let e = 23.439 - 0.00000036 * d;
    let ra = (e.to_radians().cos() * l.to_radians().sin())
        .atan2(l.to_radians().cos())
        .to_degrees()
        / 15.0;
    let decl = (e.to_radians().sin() * l.to_radians().sin()).asin().to_degrees();
    let eq_time = q / 15.0 - fix_hour(ra);
    (decl, eq_time)
}

fn sun_angle_time(angle_deg: f64, lat: f64, decl: f64) -> f64 {
    let num = -angle_deg.to_radians().sin() - lat.to_radians().sin() * decl.to_radians().sin();
    let den = lat.to_radians().cos() * decl.to_radians().cos();
    (num / den).clamp(-1.0, 1.0).acos().to_degrees() / 15.0
}

fn fix_angle(a: f64) -> f64 {
    let r = a % 360.0;
    if r < 0.0 { r + 360.0 } else { r }
}

fn fix_hour(h: f64) -> f64 {
    let r = h % 24.0;
    if r < 0.0 { r + 24.0 } else { r }
}

fn hours_to_min(h: f64) -> i32 {
    (fix_hour(h) * 60.0).round().clamp(0.0, 1439.0) as i32
}

// ==================== MATH, UNIT & CURRENCY EVALUATOR ====================
fn rates_per_usd() -> HashMap<&'static str, f64> {
    HashMap::from([
        ("USD", 1.0),
        ("IDR", 16205.0),
        ("EUR", 0.92),
        ("GBP", 0.79),
        ("JPY", 154.0),
        ("SGD", 1.34),
        ("MYR", 4.45),
        ("AUD", 1.54),
        ("CAD", 1.40),
        ("CNY", 7.25),
        ("KRW", 1395.0),
        ("INR", 84.5),
        ("THB", 34.5),
        ("SAR", 3.75),
        ("AED", 3.67),
    ])
}

pub fn evaluate_smart_input(input: &str) -> Option<String> {
    let expr = input.trim().trim_start_matches('=').trim();
    if expr.is_empty() {
        return None;
    }

    // Currency or unit: "<amt> <from> to <to>" or "$100 to IDR"
    let lower = expr.to_lowercase();
    if let Some((lhs, rhs)) = lower.split_once(" to ").or_else(|| lower.split_once(" in ")) {
        let lhs = lhs.trim();
        let to = rhs.trim();
        let (amt_str, from) = if let Some(rest) = lhs.strip_prefix('$') {
            (rest.trim(), "usd")
        } else {
            let mut parts = lhs.split_whitespace();
            let a = parts.next().unwrap_or("");
            let f = parts.next().unwrap_or("");
            (a, f)
        };
        if let Ok(val) = amt_str.replace(',', "").parse::<f64>() {
            let rates = rates_per_usd();
            let fu = from.to_uppercase();
            let tu = to.to_uppercase();
            if let (Some(&rf), Some(&rt)) = (rates.get(fu.as_str()), rates.get(tu.as_str())) {
                let res = (val / rf) * rt;
                return Some(if res >= 100.0 {
                    format!("{:.0} {} = {:.2} {}", val, fu, res, tu)
                } else {
                    format!("{:.2} {} = {:.4} {}", val, fu, res, tu)
                });
            }
            if let Some(conv) = convert_unit(val, from, to) {
                return Some(format!("{} {} = {:.4} {}", val, fu, conv, tu));
            }
        }
    }

    eval_math(expr).map(|v| {
        if (v - v.round()).abs() < 1e-9 {
            format!("{:.0}", v.round())
        } else {
            format!("{:.6}", v).trim_end_matches('0').trim_end_matches('.').to_string()
        }
    })
}

fn convert_unit(v: f64, f: &str, t: &str) -> Option<f64> {
    if f == t { return Some(v); }
    match (f, t) {
        ("c", "f") => return Some(v * 9.0 / 5.0 + 32.0),
        ("f", "c") => return Some((v - 32.0) * 5.0 / 9.0),
        ("c", "k") => return Some(v + 273.15),
        ("k", "c") => return Some(v - 273.15),
        _ => {}
    }
    let len = |u: &str| match u {
        "mm" => Some(0.001), "cm" => Some(0.01), "m" => Some(1.0), "km" => Some(1000.0),
        "in" => Some(0.0254), "ft" => Some(0.3048), "mi" => Some(1609.344), _ => None,
    };
    if let (Some(a), Some(b)) = (len(f), len(t)) { return Some(v * a / b); }
    let wt = |u: &str| match u {
        "g" => Some(1.0), "kg" => Some(1000.0), "oz" => Some(28.349523), "lb" | "lbs" => Some(453.59237), _ => None,
    };
    if let (Some(a), Some(b)) = (wt(f), wt(t)) { return Some(v * a / b); }
    let data = |u: &str| match u {
        "kb" => Some(1.0 / 1024.0), "mb" => Some(1.0), "gb" => Some(1024.0), "tb" => Some(1024.0 * 1024.0), _ => None,
    };
    if let (Some(a), Some(b)) = (data(f), data(t)) { return Some(v * a / b); }
    None
}

struct Parser<'a> {
    s: &'a [u8],
    i: usize,
}

impl<'a> Parser<'a> {
    fn skip(&mut self) {
        while self.i < self.s.len() && self.s[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
    }
    fn add_sub(&mut self) -> Option<f64> {
        let mut v = self.mul_div()?;
        loop {
            self.skip();
            if self.i < self.s.len() && self.s[self.i] == b'+' {
                self.i += 1;
                v += self.mul_div()?;
            } else if self.i < self.s.len() && self.s[self.i] == b'-' {
                self.i += 1;
                v -= self.mul_div()?;
            } else {
                break;
            }
        }
        Some(v)
    }
    fn mul_div(&mut self) -> Option<f64> {
        let mut v = self.power()?;
        loop {
            self.skip();
            if self.i < self.s.len() && self.s[self.i] == b'*' {
                self.i += 1;
                v *= self.power()?;
            } else if self.i < self.s.len() && self.s[self.i] == b'/' {
                self.i += 1;
                v /= self.power()?;
            } else if self.i < self.s.len() && self.s[self.i] == b'%' {
                self.i += 1;
                v %= self.power()?;
            } else {
                break;
            }
        }
        Some(v)
    }
    fn power(&mut self) -> Option<f64> {
        let mut v = self.unary()?;
        self.skip();
        if self.i < self.s.len() && self.s[self.i] == b'^' {
            self.i += 1;
            v = v.powf(self.power()?);
        }
        Some(v)
    }
    fn unary(&mut self) -> Option<f64> {
        self.skip();
        if self.i < self.s.len() && self.s[self.i] == b'+' {
            self.i += 1;
            return self.unary();
        }
        if self.i < self.s.len() && self.s[self.i] == b'-' {
            self.i += 1;
            return Some(-self.unary()?);
        }
        self.primary()
    }
    fn primary(&mut self) -> Option<f64> {
        self.skip();
        if self.i >= self.s.len() {
            return None;
        }
        if self.s[self.i] == b'(' {
            self.i += 1;
            let v = self.add_sub()?;
            self.skip();
            if self.i < self.s.len() && self.s[self.i] == b')' {
                self.i += 1;
            }
            return Some(v);
        }
        if self.s[self.i].is_ascii_alphabetic() {
            let start = self.i;
            while self.i < self.s.len() && self.s[self.i].is_ascii_alphabetic() {
                self.i += 1;
            }
            let ident = std::str::from_utf8(&self.s[start..self.i]).ok()?.to_lowercase();
            if ident == "pi" { return Some(std::f64::consts::PI); }
            if ident == "e" { return Some(std::f64::consts::E); }
            self.skip();
            if self.i < self.s.len() && self.s[self.i] == b'(' {
                self.i += 1;
                let arg = self.add_sub()?;
                self.skip();
                if self.i < self.s.len() && self.s[self.i] == b')' {
                    self.i += 1;
                }
                return match ident.as_str() {
                    "sqrt" => Some(arg.sqrt()),
                    "abs" => Some(arg.abs()),
                    "round" => Some(arg.round()),
                    "sin" => Some(arg.to_radians().sin()),
                    "cos" => Some(arg.to_radians().cos()),
                    _ => None,
                };
            }
            return None;
        }
        let start = self.i;
        while self.i < self.s.len() && (self.s[self.i].is_ascii_digit() || self.s[self.i] == b'.') {
            self.i += 1;
        }
        if start == self.i {
            return None;
        }
        std::str::from_utf8(&self.s[start..self.i]).ok()?.parse::<f64>().ok()
    }
}

fn eval_math(expr: &str) -> Option<f64> {
    let cleaned = expr.replace('×', "*").replace('÷', "/").replace(',', "");
    let mut p = Parser { s: cleaned.as_bytes(), i: 0 };
    let v = p.add_sub()?;
    p.skip();
    if p.i == p.s.len() && v.is_finite() { Some(v) } else { None }
}

// ==================== SMART SCREEN OCR (WINDOWS BUILT-IN WINRT OCR) ====================
pub fn run_smart_ocr_async<F: FnOnce(String) + Send + 'static>(callback: F) {
    std::thread::spawn(move || {
        // Trigger Windows Snipping Tool capture into clipboard, or OCR current clipboard image
        let ps = r#"
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
$tmp = [System.IO.Path]::Combine([System.IO.Path]::GetTempPath(), "intip_ocr.png")
$bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$bmp = New-Object System.Drawing.Bitmap($bounds.Width, $bounds.Height)
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.CopyFromScreen($bounds.Location, [System.Drawing.Point]::Empty, $bounds.Size)
$g.Dispose()
$bmp.Save($tmp, [System.Drawing.Imaging.ImageFormat]::Png)
$bmp.Dispose()
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$null = [Windows.Storage.StorageFile,Windows.Storage,ContentType=WindowsRuntime]
$null = [Windows.Graphics.Imaging.BitmapDecoder,Windows.Graphics.Imaging,ContentType=WindowsRuntime]
$null = [Windows.Media.Ocr.OcrEngine,Windows.Media.Ocr,ContentType=WindowsRuntime]
$asTaskGeneric = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' })[0]
Function Await($WinRtTask, $ResultType) {
    $asTask = $asTaskGeneric.MakeGenericMethod($ResultType)
    $netTask = $asTask.Invoke($null, @($WinRtTask))
    $netTask.Wait(-1) | Out-Null
    $netTask.Result
}
$file = Await ([Windows.Storage.StorageFile]::GetFileFromPathAsync($tmp)) ([Windows.Storage.StorageFile])
$stream = Await ($file.OpenAsync([Windows.Storage.FileAccessMode]::Read)) ([Windows.Storage.Streams.IRandomAccessStream])
$decoder = Await ([Windows.Graphics.Imaging.BitmapDecoder]::CreateAsync($stream)) ([Windows.Graphics.Imaging.BitmapDecoder])
$sbm = Await ($decoder.GetSoftwareBitmapAsync()) ([Windows.Graphics.Imaging.SoftwareBitmap])
$engine = [Windows.Media.Ocr.OcrEngine]::TryCreateFromUserProfileLanguages()
if ($null -eq $engine) { Write-Output 'No Windows OCR language installed.'; exit 0 }
$res = Await ($engine.RecognizeAsync($sbm)) ([Windows.Media.Ocr.OcrResult])
Write-Output $res.Text
"#;
        let out = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", ps])
            .output();
        let text = match out {
            Ok(o) => {
                let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
                if s.is_empty() {
                    "Screen captured — no readable text detected.".into()
                } else {
                    let short: String = s.chars().take(180).collect();
                    write_clipboard_text(&s);
                    short
                }
            }
            Err(_) => "Windows OCR unavailable.".into(),
        };
        callback(text);
    });
}

pub fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}
