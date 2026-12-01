#![allow(dead_code)]

use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::System::SystemInformation::{GetLocalTime, GetSystemTime};

/// Zero-dependency local date & time helper backed by Win32 GetLocalTime + civil calendar math.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalDateTime {
    pub year: i32,
    pub month: u32,  // 1..=12
    pub day: u32,    // 1..=31
    pub weekday: u32, // 0=Sun..6=Sat
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

impl LocalDateTime {
    pub fn now() -> Self {
        let st = unsafe { GetLocalTime() };
        Self::from_systemtime(&st)
    }

    pub fn now_utc() -> Self {
        let st = unsafe { GetSystemTime() };
        Self::from_systemtime(&st)
    }

    pub fn from_systemtime(st: &SYSTEMTIME) -> Self {
        Self {
            year: st.wYear as i32,
            month: st.wMonth as u32,
            day: st.wDay as u32,
            weekday: st.wDayOfWeek as u32,
            hour: st.wHour as u32,
            minute: st.wMinute as u32,
            second: st.wSecond as u32,
        }
    }

    pub fn format_hhmm(&self) -> String {
        format!("{:02}:{:02}", self.hour, self.minute)
    }

    pub fn format_iso_date(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    /// Formats date like Nusa header: "Tue 1 Dec 2026"
    pub fn format_notch_date(&self) -> String {
        let wd = short_weekday(self.weekday);
        let mon = month_short(self.month);
        format!("{wd} {} {mon} {}", self.day, self.year)
    }

    pub fn weekday_name(&self) -> &'static str {
        weekday_full(self.weekday)
    }

    pub fn month_year_label(&self) -> String {
        format!("{} {}", month_full(self.month), self.year)
    }

    pub fn minutes_of_day(&self) -> i32 {
        (self.hour as i32) * 60 + (self.minute as i32)
    }

    pub fn day_of_year(&self) -> i32 {
        let d0 = days_from_civil(self.year, 1, 1);
        let d1 = days_from_civil(self.year, self.month, self.day);
        (d1 - d0 + 1) as i32
    }

    pub fn add_days(&self, delta: i64) -> (i32, u32, u32) {
        let days = days_from_civil(self.year, self.month, self.day) + delta;
        civil_from_days(days)
    }
}

pub fn short_weekday(w: u32) -> &'static str {
    match w {
        0 => "Sun",
        1 => "Mon",
        2 => "Tue",
        3 => "Wed",
        4 => "Thu",
        5 => "Fri",
        _ => "Sat",
    }
}

pub fn weekday_full(w: u32) -> &'static str {
    match w {
        0 => "Sunday",
        1 => "Monday",
        2 => "Tuesday",
        3 => "Wednesday",
        4 => "Thursday",
        5 => "Friday",
        _ => "Saturday",
    }
}

pub fn month_short(m: u32) -> &'static str {
    match m {
        1 => "Jan",
        2 => "Feb",
        3 => "Mar",
        4 => "Apr",
        5 => "May",
        6 => "Jun",
        7 => "Jul",
        8 => "Aug",
        9 => "Sep",
        10 => "Oct",
        11 => "Nov",
        _ => "Dec",
    }
}

pub fn month_full(m: u32) -> &'static str {
    match m {
        1 => "January",
        2 => "February",
        3 => "March",
        4 => "April",
        5 => "May",
        6 => "June",
        7 => "July",
        8 => "August",
        9 => "September",
        10 => "October",
        11 => "November",
        _ => "December",
    }
}

pub fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

/// Howard Hinnant's civil-from-days algorithm (days since 1970-01-01).
pub fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = y as i64 - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m_adj = if m > 2 { m as i64 - 3 } else { m as i64 + 9 };
    let doy = (153 * m_adj + 2) / 5 + (d as i64) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

pub fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year as i32, m as u32, d as u32)
}

/// 0 = Sun .. 6 = Sat
pub fn weekday_of(year: i32, month: u32, day: u32) -> u32 {
    let d = days_from_civil(year, month, day);
    ((d + 4).rem_euclid(7)) as u32
}

pub fn parse_iso_date(s: &str) -> Option<(i32, u32, u32)> {
    let mut parts = s.trim().split('-');
    let y = parts.next()?.parse::<i32>().ok()?;
    let m = parts.next()?.parse::<u32>().ok()?;
    let d = parts.next()?.parse::<u32>().ok()?;
    if (1..=12).contains(&m) && (1..=31).contains(&d) {
        Some((y, m, d))
    } else {
        None
    }
}

pub fn days_until_iso(target_iso: &str, today: LocalDateTime) -> Option<i64> {
    let (ty, tm, td) = parse_iso_date(target_iso)?;
    let t_days = days_from_civil(ty, tm, td);
    let n_days = days_from_civil(today.year, today.month, today.day);
    Some(t_days - n_days)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_round_trip_and_weekday() {
        // 2026-12-01 is Tuesday (2)
        assert_eq!(weekday_of(2026, 12, 1), 2);
        let d = days_from_civil(2026, 12, 1);
        assert_eq!(civil_from_days(d), (2026, 12, 1));
        assert_eq!(civil_from_days(d + 14), (2026, 12, 15));
    }
}
