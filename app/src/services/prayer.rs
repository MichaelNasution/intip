use crate::time_util::{days_from_civil, LocalDateTime};
use windows::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};

#[derive(Debug, Clone, Copy)]
pub struct PrayerCity {
    pub province: &'static str,
    pub name: &'static str,
    pub lat: f64,
    pub lon: f64,
    pub tz_hours: f32,
    pub method: &'static str,
}

/// 84 Indonesian province capitals and major cities (standard decimal coordinates).
pub const PRAYER_CITIES: &[PrayerCity] = &[
    PrayerCity { province: "Aceh", name: "Banda Aceh", lat: 5.55, lon: 95.32, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Aceh", name: "Lhokseumawe", lat: 5.18, lon: 97.15, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Sumatera Utara", name: "Medan", lat: 3.59, lon: 98.67, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Sumatera Utara", name: "Pematangsiantar", lat: 2.96, lon: 99.06, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Sumatera Barat", name: "Padang", lat: -0.95, lon: 100.35, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Sumatera Barat", name: "Bukittinggi", lat: -0.30, lon: 100.37, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Riau", name: "Pekanbaru", lat: 0.51, lon: 101.45, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Riau", name: "Dumai", lat: 1.67, lon: 101.45, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Kepulauan Riau", name: "Tanjung Pinang", lat: 0.92, lon: 104.45, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Kepulauan Riau", name: "Batam", lat: 1.13, lon: 104.05, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Jambi", name: "Jambi", lat: -1.61, lon: 103.61, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Sumatera Selatan", name: "Palembang", lat: -2.98, lon: 104.75, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Sumatera Selatan", name: "Lubuklinggau", lat: -3.30, lon: 102.86, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Bangka Belitung", name: "Pangkal Pinang", lat: -2.13, lon: 106.11, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Bengkulu", name: "Bengkulu", lat: -3.80, lon: 102.27, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Lampung", name: "Bandar Lampung", lat: -5.43, lon: 105.26, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Lampung", name: "Metro", lat: -5.11, lon: 105.31, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "DKI Jakarta", name: "Jakarta", lat: -6.20, lon: 106.85, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Banten", name: "Serang", lat: -6.12, lon: 106.15, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Banten", name: "Tangerang", lat: -6.18, lon: 106.63, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Banten", name: "Cilegon", lat: -6.00, lon: 106.05, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Jawa Barat", name: "Bandung", lat: -6.91, lon: 107.61, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Jawa Barat", name: "Bekasi", lat: -6.24, lon: 106.99, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Jawa Barat", name: "Bogor", lat: -6.60, lon: 106.80, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Jawa Barat", name: "Depok", lat: -6.40, lon: 106.82, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Jawa Barat", name: "Cirebon", lat: -6.71, lon: 108.56, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Jawa Barat", name: "Tasikmalaya", lat: -7.33, lon: 108.22, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Jawa Barat", name: "Sukabumi", lat: -6.92, lon: 106.93, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Jawa Barat", name: "Karawang", lat: -6.32, lon: 107.34, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Jawa Tengah", name: "Semarang", lat: -6.97, lon: 110.42, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Jawa Tengah", name: "Surakarta", lat: -7.57, lon: 110.82, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Jawa Tengah", name: "Magelang", lat: -7.48, lon: 110.22, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Jawa Tengah", name: "Pekalongan", lat: -6.89, lon: 109.68, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Jawa Tengah", name: "Tegal", lat: -6.87, lon: 109.14, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Jawa Tengah", name: "Purwokerto", lat: -7.42, lon: 109.24, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Jawa Tengah", name: "Salatiga", lat: -7.33, lon: 110.50, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Jawa Tengah", name: "Kudus", lat: -6.81, lon: 110.84, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "DI Yogyakarta", name: "Yogyakarta", lat: -7.80, lon: 110.36, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Jawa Timur", name: "Surabaya", lat: -7.25, lon: 112.75, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Jawa Timur", name: "Malang", lat: -7.98, lon: 112.63, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Jawa Timur", name: "Kediri", lat: -7.82, lon: 112.01, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Jawa Timur", name: "Madiun", lat: -7.63, lon: 111.52, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Jawa Timur", name: "Jember", lat: -8.17, lon: 113.70, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Jawa Timur", name: "Banyuwangi", lat: -8.22, lon: 114.37, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Jawa Timur", name: "Sidoarjo", lat: -7.45, lon: 112.72, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Jawa Timur", name: "Probolinggo", lat: -7.75, lon: 113.22, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Jawa Timur", name: "Blitar", lat: -8.10, lon: 112.16, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Bali", name: "Denpasar", lat: -8.65, lon: 115.22, tz_hours: 8.0, method: "Kemenag RI" },
    PrayerCity { province: "Nusa Tenggara Barat", name: "Mataram", lat: -8.58, lon: 116.12, tz_hours: 8.0, method: "Kemenag RI" },
    PrayerCity { province: "Nusa Tenggara Barat", name: "Bima", lat: -8.46, lon: 118.73, tz_hours: 8.0, method: "Kemenag RI" },
    PrayerCity { province: "Nusa Tenggara Timur", name: "Kupang", lat: -10.18, lon: 123.61, tz_hours: 8.0, method: "Kemenag RI" },
    PrayerCity { province: "Nusa Tenggara Timur", name: "Maumere", lat: -8.62, lon: 122.21, tz_hours: 8.0, method: "Kemenag RI" },
    PrayerCity { province: "Kalimantan Barat", name: "Pontianak", lat: -0.03, lon: 109.33, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Kalimantan Barat", name: "Singkawang", lat: 0.91, lon: 108.98, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Kalimantan Tengah", name: "Palangka Raya", lat: -2.21, lon: 113.92, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Kalimantan Tengah", name: "Sampit", lat: -2.53, lon: 112.95, tz_hours: 7.0, method: "Kemenag RI" },
    PrayerCity { province: "Kalimantan Selatan", name: "Banjarmasin", lat: -3.32, lon: 114.59, tz_hours: 8.0, method: "Kemenag RI" },
    PrayerCity { province: "Kalimantan Selatan", name: "Banjarbaru", lat: -3.44, lon: 114.83, tz_hours: 8.0, method: "Kemenag RI" },
    PrayerCity { province: "Kalimantan Timur", name: "Samarinda", lat: -0.50, lon: 117.15, tz_hours: 8.0, method: "Kemenag RI" },
    PrayerCity { province: "Kalimantan Timur", name: "Balikpapan", lat: -1.27, lon: 116.83, tz_hours: 8.0, method: "Kemenag RI" },
    PrayerCity { province: "Kalimantan Timur", name: "Bontang", lat: 0.13, lon: 117.50, tz_hours: 8.0, method: "Kemenag RI" },
    PrayerCity { province: "Kalimantan Utara", name: "Tanjung Selor", lat: 2.84, lon: 117.37, tz_hours: 8.0, method: "Kemenag RI" },
    PrayerCity { province: "Kalimantan Utara", name: "Tarakan", lat: 3.30, lon: 117.63, tz_hours: 8.0, method: "Kemenag RI" },
    PrayerCity { province: "Sulawesi Utara", name: "Manado", lat: 1.47, lon: 124.84, tz_hours: 8.0, method: "Kemenag RI" },
    PrayerCity { province: "Sulawesi Utara", name: "Bitung", lat: 1.44, lon: 125.19, tz_hours: 8.0, method: "Kemenag RI" },
    PrayerCity { province: "Gorontalo", name: "Gorontalo", lat: 0.54, lon: 123.06, tz_hours: 8.0, method: "Kemenag RI" },
    PrayerCity { province: "Sulawesi Tengah", name: "Palu", lat: -0.90, lon: 119.87, tz_hours: 8.0, method: "Kemenag RI" },
    PrayerCity { province: "Sulawesi Barat", name: "Mamuju", lat: -2.68, lon: 118.89, tz_hours: 8.0, method: "Kemenag RI" },
    PrayerCity { province: "Sulawesi Selatan", name: "Makassar", lat: -5.15, lon: 119.43, tz_hours: 8.0, method: "Kemenag RI" },
    PrayerCity { province: "Sulawesi Selatan", name: "Parepare", lat: -4.01, lon: 119.62, tz_hours: 8.0, method: "Kemenag RI" },
    PrayerCity { province: "Sulawesi Selatan", name: "Palopo", lat: -2.99, lon: 120.20, tz_hours: 8.0, method: "Kemenag RI" },
    PrayerCity { province: "Sulawesi Tenggara", name: "Kendari", lat: -3.97, lon: 122.51, tz_hours: 8.0, method: "Kemenag RI" },
    PrayerCity { province: "Sulawesi Tenggara", name: "Baubau", lat: -5.47, lon: 122.62, tz_hours: 8.0, method: "Kemenag RI" },
    PrayerCity { province: "Maluku", name: "Ambon", lat: -3.70, lon: 128.18, tz_hours: 9.0, method: "Kemenag RI" },
    PrayerCity { province: "Maluku", name: "Tual", lat: -5.64, lon: 132.75, tz_hours: 9.0, method: "Kemenag RI" },
    PrayerCity { province: "Maluku Utara", name: "Sofifi", lat: 0.73, lon: 127.57, tz_hours: 9.0, method: "Kemenag RI" },
    PrayerCity { province: "Maluku Utara", name: "Ternate", lat: 0.79, lon: 127.38, tz_hours: 9.0, method: "Kemenag RI" },
    PrayerCity { province: "Papua", name: "Jayapura", lat: -2.54, lon: 140.71, tz_hours: 9.0, method: "Kemenag RI" },
    PrayerCity { province: "Papua Barat", name: "Manokwari", lat: -0.86, lon: 134.06, tz_hours: 9.0, method: "Kemenag RI" },
    PrayerCity { province: "Papua Barat Daya", name: "Sorong", lat: -0.88, lon: 131.26, tz_hours: 9.0, method: "Kemenag RI" },
    PrayerCity { province: "Papua Tengah", name: "Nabire", lat: -3.37, lon: 135.50, tz_hours: 9.0, method: "Kemenag RI" },
    PrayerCity { province: "Papua Tengah", name: "Timika", lat: -4.55, lon: 136.89, tz_hours: 9.0, method: "Kemenag RI" },
    PrayerCity { province: "Papua Pegunungan", name: "Wamena", lat: -4.10, lon: 138.95, tz_hours: 9.0, method: "Kemenag RI" },
    PrayerCity { province: "Papua Selatan", name: "Merauke", lat: -8.49, lon: 140.40, tz_hours: 9.0, method: "Kemenag RI" },
];

/// 15 standard Islamic prayer time calculation methods (Kemenag RI, JAKIM, MUIS, MWL, etc.).
pub const PRAYER_METHODS: &[&str] = &[
    "Kemenag RI",
    "JAKIM",
    "MUIS",
    "Umm al-Qura",
    "Gulf",
    "Dubai",
    "Egyptian",
    "Diyanet",
    "Karachi · Hanafi",
    "Karachi · Shafi'i",
    "ISNA",
    "Muslim World League",
    "UOIF France",
    "Russia",
    "Tehran",
];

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

fn local_utc_offset_hours() -> f64 {
    let mut tzi = TIME_ZONE_INFORMATION::default();
    let res = unsafe { GetTimeZoneInformation(&mut tzi) };
    let mut bias_min = tzi.Bias + tzi.StandardBias;
    if res == 2 {
        bias_min = tzi.Bias + tzi.DaylightBias;
    }
    -(bias_min as f64) / 60.0
}

#[derive(Debug, Clone, Copy)]
struct MethodParams {
    fajr_ang: f64,
    isha_ang: f64,
    isha_after_maghrib_min: f64,
    asr_factor: f64,
    maghrib_ang: f64,
    ihtiyat_min: i32,
}

fn params_for_method(method: &str) -> MethodParams {
    match method.trim() {
        "Kemenag RI" | "Kemenag" | "JAKIM" | "MUIS" => MethodParams {
            fajr_ang: 20.0,
            isha_ang: 18.0,
            isha_after_maghrib_min: 0.0,
            asr_factor: 1.0,
            maghrib_ang: 0.833,
            ihtiyat_min: 2,
        },
        "Umm al-Qura" | "UmmAlQura" => MethodParams {
            fajr_ang: 18.5,
            isha_ang: 0.0,
            isha_after_maghrib_min: 90.0,
            asr_factor: 1.0,
            maghrib_ang: 0.833,
            ihtiyat_min: 0,
        },
        "Gulf" => MethodParams {
            fajr_ang: 19.5,
            isha_ang: 0.0,
            isha_after_maghrib_min: 90.0,
            asr_factor: 1.0,
            maghrib_ang: 0.833,
            ihtiyat_min: 0,
        },
        "Dubai" => MethodParams {
            fajr_ang: 18.2,
            isha_ang: 18.2,
            isha_after_maghrib_min: 0.0,
            asr_factor: 1.0,
            maghrib_ang: 0.833,
            ihtiyat_min: 0,
        },
        "Egyptian" => MethodParams {
            fajr_ang: 19.5,
            isha_ang: 17.5,
            isha_after_maghrib_min: 0.0,
            asr_factor: 1.0,
            maghrib_ang: 0.833,
            ihtiyat_min: 0,
        },
        "Diyanet" => MethodParams {
            fajr_ang: 18.0,
            isha_ang: 17.0,
            isha_after_maghrib_min: 0.0,
            asr_factor: 1.0,
            maghrib_ang: 0.833,
            ihtiyat_min: 0,
        },
        "Karachi · Hanafi" => MethodParams {
            fajr_ang: 18.0,
            isha_ang: 18.0,
            isha_after_maghrib_min: 0.0,
            asr_factor: 2.0,
            maghrib_ang: 0.833,
            ihtiyat_min: 0,
        },
        "Karachi · Shafi'i" => MethodParams {
            fajr_ang: 18.0,
            isha_ang: 18.0,
            isha_after_maghrib_min: 0.0,
            asr_factor: 1.0,
            maghrib_ang: 0.833,
            ihtiyat_min: 0,
        },
        "ISNA" => MethodParams {
            fajr_ang: 15.0,
            isha_ang: 15.0,
            isha_after_maghrib_min: 0.0,
            asr_factor: 1.0,
            maghrib_ang: 0.833,
            ihtiyat_min: 0,
        },
        "UOIF France" => MethodParams {
            fajr_ang: 12.0,
            isha_ang: 12.0,
            isha_after_maghrib_min: 0.0,
            asr_factor: 1.0,
            maghrib_ang: 0.833,
            ihtiyat_min: 0,
        },
        "Russia" => MethodParams {
            fajr_ang: 16.0,
            isha_ang: 15.0,
            isha_after_maghrib_min: 0.0,
            asr_factor: 1.0,
            maghrib_ang: 0.833,
            ihtiyat_min: 0,
        },
        "Tehran" => MethodParams {
            fajr_ang: 17.7,
            isha_ang: 14.0,
            isha_after_maghrib_min: 0.0,
            asr_factor: 1.0,
            maghrib_ang: 4.5,
            ihtiyat_min: 0,
        },
        // "Muslim World League" | "MWL" | fallback
        _ => MethodParams {
            fajr_ang: 18.0,
            isha_ang: 17.0,
            isha_after_maghrib_min: 0.0,
            asr_factor: 1.0,
            maghrib_ang: 0.833,
            ihtiyat_min: 0,
        },
    }
}

/// Resolves the canonical UTC offset for a city coordinate so calculations stay consistent
/// even when the user selects a city in another timezone or runs on a UTC host.
pub fn effective_tz_hours(lat: f64, lon: f64) -> f64 {
    if let Some(city) = PRAYER_CITIES
        .iter()
        .find(|c| (c.lat - lat).abs() <= 0.25 && (c.lon - lon).abs() <= 0.25)
    {
        return city.tz_hours as f64;
    }
    let solar_tz = (lon / 15.0).round();
    let local_tz = local_utc_offset_hours();
    if (local_tz - solar_tz).abs() <= 2.5 {
        local_tz
    } else {
        solar_tz
    }
}

#[cfg(test)]
pub fn compute_prayer_times(lat: f64, lon: f64, method: &str) -> Vec<PrayerEntry> {
    compute_prayer_times_shifted(lat, lon, method, [0; 5])
}

pub fn compute_prayer_times_shifted(
    lat: f64,
    lon: f64,
    method: &str,
    shifts: [i8; 5],
) -> Vec<PrayerEntry> {
    compute_prayer_times_with_tz(lat, lon, effective_tz_hours(lat, lon), method, shifts)
}

/// Computes the five daily prayer times for a coordinate using an explicit UTC offset in hours.
pub fn compute_prayer_times_with_tz(
    lat: f64,
    lon: f64,
    tz_hours: f64,
    method: &str,
    shifts: [i8; 5],
) -> Vec<PrayerEntry> {
    let now = LocalDateTime::now();
    let tz = tz_hours;
    let jd = to_julian_day(now.year, now.month as i32, now.day as i32) - lon / 360.0;
    let (decl, eq_time) = sun_position(jd + 0.5);
    let dhuhr = fix_hour(12.0 + tz - lon / 15.0 - eq_time);
    let p = params_for_method(method);

    let maghrib = dhuhr + sun_angle_time(p.maghrib_ang, lat, decl);
    let fajr = dhuhr - sun_angle_time(p.fajr_ang, lat, decl);
    let isha = if p.isha_after_maghrib_min > 0.0 {
        maghrib + p.isha_after_maghrib_min / 60.0
    } else {
        dhuhr + sun_angle_time(p.isha_ang, lat, decl)
    };
    let asr_alt_deg = (1.0 / (p.asr_factor + (lat - decl).abs().to_radians().tan()))
        .atan()
        .to_degrees();
    let asr = dhuhr + sun_angle_time(-asr_alt_deg, lat, decl);

    let raw = [fajr, dhuhr, asr, maghrib, isha];
    let names = ["Subuh", "Dzuhur", "Ashar", "Maghrib", "Isya"];
    (0..5)
        .map(|i| {
            let m = (hours_to_min(raw[i]) + p.ihtiyat_min + shifts[i] as i32).clamp(0, 1439);
            PrayerEntry { name: names[i], minutes: m }
        })
        .collect()
}

pub fn next_prayer_with_tomorrow(schedule: &[PrayerEntry]) -> (PrayerEntry, i32, bool) {
    let now_min = LocalDateTime::now().minutes_of_day();
    for p in schedule {
        if p.minutes > now_min {
            return (p.clone(), p.minutes - now_min, false);
        }
    }
    let first = schedule[0].clone();
    (first.clone(), 1440 - now_min + first.minutes, true)
}

/// Returns `(phase_name, segoe_fluent_glyph, illumination_pct, days_to_full_moon, phase_0_to_1)`.
pub fn moon_phase_with_countdown() -> (&'static str, &'static str, i32, i32, f32) {
    const SYNODIC: f64 = 29.53058867;
    let now = LocalDateTime::now_utc();
    let ref_days = days_from_civil(2000, 1, 6) as f64 + (18.0 + 14.0 / 60.0) / 24.0;
    let now_days = days_from_civil(now.year, now.month, now.day) as f64
        + (now.hour as f64 + now.minute as f64 / 60.0) / 24.0;
    let age = (((now_days - ref_days) % SYNODIC) + SYNODIC) % SYNODIC;
    let phase = age / SYNODIC;
    let illum = ((1.0 - (2.0 * std::f64::consts::PI * phase).cos()) * 50.0).round() as i32;
    let half_synodic = SYNODIC * 0.5;
    let days_to_full = if age <= half_synodic {
        (half_synodic - age).round() as i32
    } else {
        (SYNODIC + half_synodic - age).round() as i32
    };
    let (name, glyph) = if !(0.03..=0.97).contains(&phase) {
        ("New Moon", "\u{EA3A}")
    } else if phase < 0.22 {
        ("Waxing Crescent", "\u{E708}")
    } else if phase < 0.28 {
        ("First Quarter", "\u{F0CE}")
    } else if phase < 0.47 {
        ("Waxing Gibbous", "\u{F0CE}")
    } else if phase < 0.53 {
        ("Full Moon", "\u{EA3B}")
    } else if phase < 0.72 {
        ("Waning Gibbous", "\u{F0CE}")
    } else if phase < 0.78 {
        ("Last Quarter", "\u{F0CE}")
    } else {
        ("Waning Crescent", "\u{E708}")
    };
    (name, glyph, illum, days_to_full, phase as f32)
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

#[cfg(test)]
mod tests {
    use super::{
        compute_prayer_times, compute_prayer_times_shifted, compute_prayer_times_with_tz,
        effective_tz_hours, PRAYER_CITIES, PRAYER_METHODS,
    };

    #[test]
    fn effective_tz_and_explicit_tz_stay_ordered_across_hosts() {
        assert_eq!(effective_tz_hours(-6.2088, 106.8456), 7.0);
        let sched = compute_prayer_times_with_tz(-6.2088, 106.8456, 7.0, "Kemenag RI", [0; 5]);
        assert_eq!(sched.len(), 5);
        assert!(
            sched[0].minutes < sched[1].minutes
                && sched[1].minutes < sched[2].minutes
                && sched[2].minutes < sched[3].minutes
                && sched[3].minutes < sched[4].minutes,
            "explicit UTC+7 schedule must be strictly ordered: {sched:?}"
        );
    }

    #[test]
    fn computes_five_ordered_prayers() {
        let sched = compute_prayer_times(-6.2088, 106.8456, "Kemenag RI");
        assert_eq!(sched.len(), 5);
        assert_eq!(sched[0].name, "Subuh");
        assert_eq!(sched[4].name, "Isya");
        assert!(sched[0].minutes < sched[1].minutes);
        assert!(sched[1].minutes < sched[2].minutes);
        assert!(sched[2].minutes < sched[3].minutes);
        assert!(sched[3].minutes < sched[4].minutes);
    }

    #[test]
    fn prayer_has_15_methods_84_cities_and_shifts() {
        assert_eq!(PRAYER_METHODS.len(), 15);
        assert_eq!(PRAYER_CITIES.len(), 84);
        for m in PRAYER_METHODS {
            let s = compute_prayer_times(-6.20, 106.85, m);
            assert_eq!(s.len(), 5);
            assert!(s[0].minutes < s[1].minutes && s[1].minutes < s[2].minutes && s[2].minutes < s[3].minutes && s[3].minutes < s[4].minutes, "method {m}");
        }
        let shafi = compute_prayer_times(-6.20, 106.85, "Karachi · Shafi'i");
        let hanafi = compute_prayer_times(-6.20, 106.85, "Karachi · Hanafi");
        assert!(hanafi[2].minutes > shafi[2].minutes, "Hanafi Ashar must be later than Shafi'i");

        let base = compute_prayer_times(-6.20, 106.85, "Kemenag RI");
        let shifted = compute_prayer_times_shifted(-6.20, 106.85, "Kemenag RI", [3, -2, 0, 5, -4]);
        assert_eq!(shifted[0].minutes, base[0].minutes + 3);
        assert_eq!(shifted[1].minutes, base[1].minutes - 2);
        assert_eq!(shifted[3].minutes, base[3].minutes + 5);
        assert_eq!(shifted[4].minutes, base[4].minutes - 4);
    }
}
