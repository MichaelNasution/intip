use crate::time_util::{days_from_civil, LocalDateTime};
use windows::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};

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

fn local_utc_offset_hours() -> f64 {
    let mut tzi = TIME_ZONE_INFORMATION::default();
    let res = unsafe { GetTimeZoneInformation(&mut tzi) };
    // Bias in minutes: UTC = local + Bias => local_minus_utc = -Bias
    let mut bias_min = tzi.Bias + tzi.StandardBias;
    if res == 2 {
        bias_min = tzi.Bias + tzi.DaylightBias;
    }
    -(bias_min as f64) / 60.0
}

pub fn compute_prayer_times(lat: f64, lon: f64, method: &str) -> Vec<PrayerEntry> {
    let now = LocalDateTime::now();
    let tz = local_utc_offset_hours();
    let jd = to_julian_day(now.year, now.month as i32, now.day as i32) - lon / 360.0;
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
    let asr_alt_deg = (1.0 / (1.0 + (lat - decl).abs().to_radians().tan()))
        .atan()
        .to_degrees();
    let asr = dhuhr + sun_angle_time(-asr_alt_deg, lat, decl);

    vec![
        PrayerEntry { name: "Fajr", minutes: hours_to_min(fajr) },
        PrayerEntry { name: "Dhuhr", minutes: hours_to_min(dhuhr) },
        PrayerEntry { name: "Asr", minutes: hours_to_min(asr) },
        PrayerEntry { name: "Maghrib", minutes: hours_to_min(maghrib) },
        PrayerEntry { name: "Isha", minutes: hours_to_min(isha) },
    ]
}

pub fn next_prayer(schedule: &[PrayerEntry]) -> (PrayerEntry, i32) {
    let now_min = LocalDateTime::now().minutes_of_day() as i32;
    for p in schedule {
        if p.minutes > now_min {
            return (p.clone(), p.minutes - now_min);
        }
    }
    let first = schedule[0].clone();
    (first.clone(), 1440 - now_min + first.minutes)
}

/// Returns `(phase_name, segoe_fluent_glyph, illumination_pct)` with zero emoji.
pub fn moon_phase() -> (&'static str, &'static str, i32) {
    const SYNODIC: f64 = 29.53058867;
    let now = LocalDateTime::now_utc();
    // Reference new moon: 2000-01-06 18:14 UTC
    let ref_days = days_from_civil(2000, 1, 6) as f64 + (18.0 + 14.0 / 60.0) / 24.0;
    let now_days = days_from_civil(now.year, now.month, now.day) as f64
        + (now.hour as f64 + now.minute as f64 / 60.0) / 24.0;
    let age = (((now_days - ref_days) % SYNODIC) + SYNODIC) % SYNODIC;
    let phase = age / SYNODIC;
    let illum = ((1.0 - (2.0 * std::f64::consts::PI * phase).cos()) * 50.0).round() as i32;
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
    (name, glyph, illum)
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
    use super::compute_prayer_times;

    #[test]
    fn computes_five_ordered_prayers() {
        let sched = compute_prayer_times(-6.2088, 106.8456, "Kemenag");
        assert_eq!(sched.len(), 5);
        assert!(sched[0].minutes < sched[1].minutes);
        assert!(sched[1].minutes < sched[2].minutes);
        assert!(sched[2].minutes < sched[3].minutes);
        assert!(sched[3].minutes < sched[4].minutes);
    }
}
