use crate::json_mini::JsonValue;
use crate::services::https_get;
use crate::services::prayer::PRAYER_CITIES;
use crate::time_util::LocalDateTime;
use std::sync::{Mutex, OnceLock};
use windows::Devices::Geolocation::Geolocator;
use windows::Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED};

#[derive(Debug, Clone)]
pub struct WeatherSnapshot {
    pub temp_c: i32,
    pub temp_high: i32,
    pub temp_low: i32,
    pub sunrise_hhmm: String,
    pub symbol_code: String,
    pub next6_summary: String,
    pub humidity_pct: u8,
    pub is_night: bool,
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
                temp_high: 0,
                temp_low: 0,
                sunrise_hhmm: "05:45".into(),
                symbol_code: "partlycloudy".into(),
                next6_summary: String::new(),
                humidity_pct: 0,
                is_night: false,
                summary: "Loading".into(),
                glyph: "\u{E753}".into(),
                loaded: false,
            })
        })
        .lock()
        .map(|g| g.clone())
        .unwrap_or(WeatherSnapshot {
            temp_c: 0,
            temp_high: 0,
            temp_low: 0,
            sunrise_hhmm: "05:45".into(),
            symbol_code: "partlycloudy".into(),
            next6_summary: String::new(),
            humidity_pct: 0,
            is_night: false,
            summary: "Offline".into(),
            glyph: "\u{E753}".into(),
            loaded: false,
        })
}

fn describe_met_symbol(code: &str) -> (&'static str, &'static str) {
    let base = code.split('_').next().unwrap_or(code);
    if base.contains("thunder") {
        ("Thunderstorm", "\u{E945}")
    } else if base.contains("heavyrain") {
        ("Heavy rain", "\u{E9C4}")
    } else if base.contains("rain") || base.contains("sleet") {
        ("Rain", "\u{E9C4}")
    } else if base.contains("snow") {
        ("Snow", "\u{E9C8}")
    } else if base.contains("fog") {
        ("Fog", "\u{E753}")
    } else if base == "cloudy" {
        ("Cloudy", "\u{E753}")
    } else if base == "fair" {
        ("Mostly clear", "\u{E706}")
    } else if base == "clearsky" {
        if code.contains("_night") {
            ("Clear night", "\u{E708}")
        } else {
            ("Clear sky", "\u{E706}")
        }
    } else {
        ("Partly cloudy", "\u{E753}")
    }
}

pub fn refresh_weather_bg(lat: f64, lon: f64) {
    let _ = cached_weather();
    std::thread::spawn(move || {
        let path = format!(
            "/weatherapi/locationforecast/2.0/compact?lat={:.4}&lon={:.4}",
            lat, lon
        );
        if let Some(json) = https_get("api.met.no", &path) {
            if let Some(v) = JsonValue::parse(&json) {
                if let Some(series) = v
                    .get("properties")
                    .and_then(|p| p.get("timeseries"))
                    .and_then(|a| a.as_array())
                {
                    if let Some(ts0) = series.first() {
                        if let Some(temp) = ts0
                            .get("data")
                            .and_then(|d| d.get("instant"))
                            .and_then(|i| i.get("details"))
                            .and_then(|dt| dt.get("air_temperature"))
                            .and_then(|t| t.as_f64())
                        {
                            let mut hi = temp;
                            let mut lo = temp;
                            for entry in series.iter().take(12) {
                                if let Some(t) = entry
                                    .get("data")
                                    .and_then(|d| d.get("instant"))
                                    .and_then(|i| i.get("details"))
                                    .and_then(|dt| dt.get("air_temperature"))
                                    .and_then(|x| x.as_f64())
                                {
                                    hi = hi.max(t);
                                    lo = lo.min(t);
                                }
                            }
                            let code = ts0
                                .get("data")
                                .and_then(|d| d.get("next_1_hours"))
                                .and_then(|n| n.get("summary"))
                                .and_then(|s| s.get("symbol_code"))
                                .and_then(|c| c.as_str())
                                .unwrap_or("partlycloudy");
                            let (summary, glyph) = describe_met_symbol(code);
                            let next6_code = ts0
                                .get("data")
                                .and_then(|d| d.get("next_6_hours"))
                                .and_then(|n| n.get("summary"))
                                .and_then(|s| s.get("symbol_code"))
                                .and_then(|c| c.as_str())
                                .unwrap_or("");
                            let next6_summary = if next6_code.is_empty() {
                                String::new()
                            } else {
                                describe_met_symbol(next6_code).0.to_string()
                            };
                            let humidity_pct = ts0
                                .get("data")
                                .and_then(|d| d.get("instant"))
                                .and_then(|i| i.get("details"))
                                .and_then(|dt| dt.get("relative_humidity"))
                                .and_then(|h| h.as_f64())
                                .map(|h| h.clamp(0.0, 100.0).round() as u8)
                                .unwrap_or(0);
                            let now = LocalDateTime::now();
                            let doy = now.day_of_year() as f64;
                            let decl = -23.44_f64 * ((360.0 / 365.0) * (doy + 10.0)).to_radians().cos();
                            let cos_h = (-0.833_f64.to_radians().sin()
                                - lat.to_radians().sin() * decl.to_radians().sin())
                                / (lat.to_radians().cos() * decl.to_radians().cos());
                            let ha_h = cos_h.clamp(-1.0, 1.0).acos().to_degrees() / 15.0;
                            let sunrise_h = (12.0 - ha_h).clamp(4.0, 9.0);
                            let sr_m = (sunrise_h * 60.0).round() as i32;
                            let sunrise_hhmm = format!("{:02}:{:02}", sr_m / 60, sr_m % 60);
                            let is_night = code.contains("_night") || now.hour >= 19 || now.hour < 5;

                            if let Some(lock) = WEATHER_CACHE.get() {
                                if let Ok(mut w) = lock.lock() {
                                    w.temp_c = temp.round() as i32;
                                    w.temp_high = hi.round() as i32;
                                    w.temp_low = lo.round() as i32;
                                    w.sunrise_hhmm = sunrise_hhmm;
                                    w.symbol_code = code.to_string();
                                    w.next6_summary = next6_summary;
                                    w.humidity_pct = humidity_pct;
                                    w.is_night = is_night;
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
