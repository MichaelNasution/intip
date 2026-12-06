use crate::time_util::{days_from_civil, LocalDateTime};
use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::System::SystemInformation::GetSystemTime;
use windows::Win32::System::Time::{
    EnumDynamicTimeZoneInformation, SystemTimeToTzSpecificLocalTimeEx,
    DYNAMIC_TIME_ZONE_INFORMATION,
};

#[derive(Debug, Clone, Copy)]
pub struct WorldClockCity {
    pub name: &'static str,
    pub tz_key: &'static str,
    pub fallback_min: i32,
}

/// 19 major world clock cities mapped to standard Windows time zone keys.
pub const WORLD_CLOCK_CITIES: &[WorldClockCity] = &[
    WorldClockCity { name: "Jakarta", tz_key: "SE Asia Standard Time", fallback_min: 7 * 60 },
    WorldClockCity { name: "Makassar", tz_key: "Singapore Standard Time", fallback_min: 8 * 60 },
    WorldClockCity { name: "Jayapura", tz_key: "Tokyo Standard Time", fallback_min: 9 * 60 },
    WorldClockCity { name: "Singapore", tz_key: "Singapore Standard Time", fallback_min: 8 * 60 },
    WorldClockCity { name: "Kuala Lumpur", tz_key: "Singapore Standard Time", fallback_min: 8 * 60 },
    WorldClockCity { name: "Tokyo", tz_key: "Tokyo Standard Time", fallback_min: 9 * 60 },
    WorldClockCity { name: "Seoul", tz_key: "Korea Standard Time", fallback_min: 9 * 60 },
    WorldClockCity { name: "Beijing", tz_key: "China Standard Time", fallback_min: 8 * 60 },
    WorldClockCity { name: "Mumbai", tz_key: "India Standard Time", fallback_min: 5 * 60 + 30 },
    WorldClockCity { name: "Dubai", tz_key: "Arabian Standard Time", fallback_min: 4 * 60 },
    WorldClockCity { name: "Mecca", tz_key: "Arab Standard Time", fallback_min: 3 * 60 },
    WorldClockCity { name: "Istanbul", tz_key: "Turkey Standard Time", fallback_min: 3 * 60 },
    WorldClockCity { name: "Cairo", tz_key: "Egypt Standard Time", fallback_min: 2 * 60 },
    WorldClockCity { name: "London", tz_key: "GMT Standard Time", fallback_min: 0 },
    WorldClockCity { name: "Paris", tz_key: "Romance Standard Time", fallback_min: 60 },
    WorldClockCity { name: "Berlin", tz_key: "W. Europe Standard Time", fallback_min: 60 },
    WorldClockCity { name: "New York", tz_key: "Eastern Standard Time", fallback_min: -5 * 60 },
    WorldClockCity { name: "Los Angeles", tz_key: "Pacific Standard Time", fallback_min: -8 * 60 },
    WorldClockCity { name: "Sydney", tz_key: "AUS Eastern Standard Time", fallback_min: 10 * 60 },
];

fn find_city(city: &str) -> WorldClockCity {
    WORLD_CLOCK_CITIES
        .iter()
        .copied()
        .find(|c| c.name.eq_ignore_ascii_case(city))
        .unwrap_or(WORLD_CLOCK_CITIES[0])
}

/// Returns `(hhmm, day_relation, offset_hours_from_utc)` using Win32 Dynamic Time Zone DST data.
pub fn world_clock_city_time(city: &str) -> (String, String, i32) {
    let info = find_city(city);
    let here = LocalDateTime::now();
    let here_days = days_from_civil(here.year, here.month, here.day);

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
            if name.eq_ignore_ascii_case(info.tz_key) {
                let mut local = SYSTEMTIME::default();
                if SystemTimeToTzSpecificLocalTimeEx(Some(&dtzi), &utc, &mut local).is_ok() {
                    let target_days = days_from_civil(
                        local.wYear as i32,
                        local.wMonth as u32,
                        local.wDay as u32,
                    );
                    let day_rel = match target_days - here_days {
                        d if d > 0 => "Tomorrow".into(),
                        d if d < 0 => "Yesterday".into(),
                        _ => "Today".into(),
                    };
                    let utc_mins = days_from_civil(utc.wYear as i32, utc.wMonth as u32, utc.wDay as u32)
                        * 1440
                        + (utc.wHour as i64) * 60
                        + (utc.wMinute as i64);
                    let tgt_mins = target_days * 1440 + (local.wHour as i64) * 60 + (local.wMinute as i64);
                    let off_h = ((tgt_mins - utc_mins) as f32 / 60.0).round() as i32;
                    return (format!("{:02}:{:02}", local.wHour, local.wMinute), day_rel, off_h);
                }
                break;
            }
            idx += 1;
            if idx > 256 {
                break;
            }
        }

        let utc_days = days_from_civil(utc.wYear as i32, utc.wMonth as u32, utc.wDay as u32);
        let total = (utc.wHour as i32) * 60 + (utc.wMinute as i32) + info.fallback_min;
        let day_shift = total.div_euclid(1440) as i64;
        let mins = total.rem_euclid(1440);
        let day_rel = match (utc_days + day_shift) - here_days {
            d if d > 0 => "Tomorrow".into(),
            d if d < 0 => "Yesterday".into(),
            _ => "Today".into(),
        };
        (
            format!("{:02}:{:02}", mins / 60, mins % 60),
            day_rel,
            (info.fallback_min as f32 / 60.0).round() as i32,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{world_clock_city_time, WORLD_CLOCK_CITIES};

    #[test]
    fn all_19_world_clock_cities_resolve_valid_hhmm() {
        assert_eq!(WORLD_CLOCK_CITIES.len(), 19);
        for city in WORLD_CLOCK_CITIES {
            let (hhmm, day_rel, _off) = world_clock_city_time(city.name);
            assert_eq!(hhmm.len(), 5, "city {}: {hhmm}", city.name);
            assert_eq!(hhmm.as_bytes()[2], b':');
            let hh: u32 = hhmm[0..2].parse().unwrap();
            let mm: u32 = hhmm[3..5].parse().unwrap();
            assert!(hh < 24 && mm < 60);
            assert!(matches!(day_rel.as_str(), "Today" | "Tomorrow" | "Yesterday"));
        }
    }
}
