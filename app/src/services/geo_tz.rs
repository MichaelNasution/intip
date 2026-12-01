use crate::json_mini::JsonValue;
use crate::services::https_get;
use crate::services::prayer::PRAYER_CITIES;
use std::sync::{Mutex, OnceLock};
use windows::Devices::Geolocation::Geolocator;
use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::System::SystemInformation::GetSystemTime;
use windows::Win32::System::Time::{
    EnumDynamicTimeZoneInformation, SystemTimeToTzSpecificLocalTimeEx,
    DYNAMIC_TIME_ZONE_INFORMATION,
};
use windows::Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED};

#[derive(Debug, Clone)]
pub struct WeatherSnapshot {
    pub temp_c: i32,
    pub summary: String,
    pub glyph: String,
    pub loaded: bool,
}

static WEATHER_CACHE: OnceLock<Mutex<WeatherSnapshot>> = OnceLock::new();

pub fn cached_weather() -> WeatherSnapshot {
    WEATHER_CACHE
        .get_or_init(|| {
            Mutex::new(WeatherSnapshot {
                temp_c: 0,
                summary: "Loading".into(),
                glyph: "\u{E753}".into(),
                loaded: false,
            })
        })
        .lock()
        .map(|g| g.clone())
        .unwrap_or(WeatherSnapshot {
            temp_c: 0,
            summary: "Offline".into(),
            glyph: "\u{E753}".into(),
            loaded: false,
        })
}

pub fn refresh_weather_bg(lat: f64, lon: f64) {
    let _ = WEATHER_CACHE.get_or_init(|| {
        Mutex::new(WeatherSnapshot {
            temp_c: 0,
            summary: "Loading".into(),
            glyph: "\u{E753}".into(),
            loaded: false,
        })
    });
    std::thread::spawn(move || {
        let path = format!(
            "/weatherapi/locationforecast/2.0/compact?lat={:.4}&lon={:.4}",
            lat, lon
        );
        if let Some(json) = https_get("api.met.no", &path) {
            if let Some(v) = JsonValue::parse(&json) {
                if let Some(ts0) = v
                    .get("properties")
                    .and_then(|p| p.get("timeseries"))
                    .and_then(|a| a.as_array())
                    .and_then(|a| a.first())
                {
                    if let Some(temp) = ts0
                        .get("data")
                        .and_then(|d| d.get("instant"))
                        .and_then(|i| i.get("details"))
                        .and_then(|dt| dt.get("air_temperature"))
                        .and_then(|t| t.as_f64())
                    {
                        let code = ts0
                            .get("data")
                            .and_then(|d| d.get("next_1_hours"))
                            .and_then(|n| n.get("summary"))
                            .and_then(|s| s.get("symbol_code"))
                            .and_then(|c| c.as_str())
                            .unwrap_or("partlycloudy");
                        let (summary, glyph) = if code.contains("rain") {
                            ("Rain", "\u{E9C4}")
                        } else if code.contains("thunder") {
                            ("Storm", "\u{E945}")
                        } else if code.contains("cloudy") && !code.contains("partly") {
                            ("Cloudy", "\u{E753}")
                        } else if code.contains("clear") {
                            ("Clear sky", "\u{E706}")
                        } else {
                            ("Partly cloudy", "\u{E753}")
                        };
                        if let Some(lock) = WEATHER_CACHE.get() {
                            if let Ok(mut w) = lock.lock() {
                                w.temp_c = temp.round() as i32;
                                w.summary = summary.into();
                                w.glyph = glyph.into();
                                w.loaded = true;
                            }
                        }
                        return;
                    }
                }
            }
        }
        if let Some(lock) = WEATHER_CACHE.get() {
            if let Ok(mut w) = lock.lock() {
                if !w.loaded {
                    w.summary = "Offline".into();
                }
            }
        }
    });
}

/// World cities with fallback standard UTC offset and Windows Dynamic Time Zone key for DST accuracy.
pub const WORLD_CITIES: &[(&str, i32)] = &[
    ("Jakarta", 7),
    ("Singapore", 8),
    ("Tokyo", 9),
    ("Riyadh", 3),
    ("London", 0),
    ("Paris", 1),
    ("New York", -5),
    ("Los Angeles", -8),
];

fn tz_key_for_city(city: &str) -> (&'static str, i32) {
    for (name, off) in WORLD_CITIES {
        if name.eq_ignore_ascii_case(city) {
            let key = match *name {
                "Jakarta" => "SE Asia Standard Time",
                "Singapore" => "Singapore Standard Time",
                "Tokyo" => "Tokyo Standard Time",
                "Riyadh" => "Arab Standard Time",
                "London" => "GMT Standard Time",
                "Paris" => "Romance Standard Time",
                "New York" => "Eastern Standard Time",
                "Los Angeles" => "Pacific Standard Time",
                _ => "UTC",
            };
            return (key, *off);
        }
    }
    ("UTC", 0)
}

/// Computes DST-accurate local time for a supported world city via Win32 Dynamic Time Zone API.
pub fn world_clock_time(city: &str) -> String {
    let (tz_key, fallback_off) = tz_key_for_city(city);
    unsafe {
        let utc = GetSystemTime();

        let mut idx = 0u32;
        let mut dtzi = DYNAMIC_TIME_ZONE_INFORMATION::default();
        while EnumDynamicTimeZoneInformation(idx, &mut dtzi) == 0 {
            let len = dtzi
                .TimeZoneKeyName
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(dtzi.TimeZoneKeyName.len());
            let name = String::from_utf16_lossy(&dtzi.TimeZoneKeyName[..len]);
            if name.eq_ignore_ascii_case(tz_key) {
                let mut local = SYSTEMTIME::default();
                if SystemTimeToTzSpecificLocalTimeEx(Some(&dtzi), &utc, &mut local).is_ok() {
                    return format!("{:02}:{:02}", local.wHour, local.wMinute);
                }
                break;
            }
            idx += 1;
            if idx > 256 {
                break;
            }
        }

        // Fixed offset fallback if timezone key wasn't found
        let mut mins = (utc.wHour as i32) * 60 + (utc.wMinute as i32) + fallback_off * 60;
        mins = ((mins % 1440) + 1440) % 1440;
        format!("{:02}:{:02}", mins / 60, mins % 60)
    }
}

/// Queries Windows Runtime `Geolocator` on a background thread and returns `(lat, lon, label)`.
pub fn detect_auto_location_bg<F: FnOnce(Option<(f64, f64, String)>) + Send + 'static>(
    on_done: F,
) {
    std::thread::spawn(move || {
        unsafe {
            let _ = RoInitialize(RO_INIT_MULTITHREADED);
        }
        let coords = (|| -> windows::core::Result<(f64, f64)> {
            let locator = Geolocator::new()?;
            let pos = locator.GetGeopositionAsync()?.get()?;
            let pt = pos.Coordinate()?.Point()?.Position()?;
            Ok((pt.Latitude, pt.Longitude))
        })()
        .ok();
        unsafe {
            RoUninitialize();
        }
        let mapped = coords.map(|(lat, lon)| {
            let nearest = PRAYER_CITIES
                .iter()
                .min_by(|a, b| {
                    let da = (a.lat - lat).powi(2) + (a.lon - lon).powi(2);
                    let db = (b.lat - lat).powi(2) + (b.lon - lon).powi(2);
                    da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
                })
                .filter(|c| ((c.lat - lat).powi(2) + (c.lon - lon).powi(2)) < 4.0)
                .map(|c| c.name.to_string())
                .unwrap_or_else(|| format!("{:.2}, {:.2}", lat, lon));
            (lat, lon, nearest)
        });
        on_done(mapped);
    });
}
