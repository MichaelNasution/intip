use crate::model::CalendarEventItem;
use crate::services::https_get;
use crate::time_util::{
    civil_from_days, days_from_civil, days_in_month, short_weekday, weekday_of, LocalDateTime,
};
use windows::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};

fn local_tz_offset_minutes() -> i64 {
    let mut tzi = TIME_ZONE_INFORMATION::default();
    let mode = unsafe { GetTimeZoneInformation(&mut tzi) };
    if mode == u32::MAX {
        return 0;
    }
    let extra = if mode == 2 { tzi.DaylightBias } else { tzi.StandardBias };
    -((tzi.Bias + extra) as i64)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RruleFreq {
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

#[derive(Debug, Clone)]
struct Rrule {
    freq: RruleFreq,
    interval: i64,
    count: Option<usize>,
    until_days: Option<i64>,
    byday: Vec<u32>, // 0=Sun..6=Sat
}

fn parse_rrule(raw: &str) -> Option<Rrule> {
    let mut freq = None;
    let mut interval = 1i64;
    let mut count = None;
    let mut until_days = None;
    let mut byday = Vec::new();
    for part in raw.split(';') {
        if let Some((k, v)) = part.split_once('=') {
            match k.trim().to_ascii_uppercase().as_str() {
                "FREQ" => {
                    freq = match v.trim().to_ascii_uppercase().as_str() {
                        "DAILY" => Some(RruleFreq::Daily),
                        "WEEKLY" => Some(RruleFreq::Weekly),
                        "MONTHLY" => Some(RruleFreq::Monthly),
                        "YEARLY" => Some(RruleFreq::Yearly),
                        _ => None,
                    };
                }
                "INTERVAL" => {
                    if let Ok(n) = v.trim().parse::<i64>() {
                        interval = n.max(1);
                    }
                }
                "COUNT" => {
                    if let Ok(n) = v.trim().parse::<usize>() {
                        count = Some(n.max(1));
                    }
                }
                "UNTIL" => {
                    if let Some((y, m, d, _)) = parse_ics_datetime(v.trim()) {
                        until_days = Some(days_from_civil(y, m, d));
                    }
                }
                "BYDAY" => {
                    for tok in v.split(',') {
                        let code: String = tok.trim().chars().filter(|c| c.is_ascii_alphabetic()).collect();
                        let wd = match code.to_ascii_uppercase().as_str() {
                            "SU" => Some(0),
                            "MO" => Some(1),
                            "TU" => Some(2),
                            "WE" => Some(3),
                            "TH" => Some(4),
                            "FR" => Some(5),
                            "SA" => Some(6),
                            _ => None,
                        };
                        if let Some(d) = wd {
                            if !byday.contains(&d) {
                                byday.push(d);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }
    Some(Rrule {
        freq: freq?,
        interval,
        count,
        until_days,
        byday,
    })
}

fn expand_event_dates(
    start_y: i32,
    start_m: u32,
    start_d: u32,
    rrule: Option<&Rrule>,
    exdates: &[i64],
    win_start: i64,
    win_end: i64,
) -> Vec<(i32, u32, u32)> {
    let start_days = days_from_civil(start_y, start_m, start_d);
    let Some(rule) = rrule else {
        if (win_start..=win_end).contains(&start_days) && !exdates.contains(&start_days) {
            return vec![(start_y, start_m, start_d)];
        }
        return Vec::new();
    };

    let limit_days = match rule.until_days {
        Some(u) => u.min(win_end),
        None => win_end,
    };
    let max_emit = rule.count.unwrap_or(512);
    let mut emitted = 0usize;
    let mut results = Vec::new();

    match rule.freq {
        RruleFreq::Daily => {
            let mut d = start_days;
            let mut guard = 0usize;
            while d <= limit_days && emitted < max_emit && guard < 4000 {
                guard += 1;
                if !exdates.contains(&d) {
                    emitted += 1;
                    if d >= win_start {
                        results.push(civil_from_days(d));
                    }
                } else {
                    emitted += 1;
                }
                d += rule.interval;
            }
        }
        RruleFreq::Weekly => {
            let mut days_mask = rule.byday.clone();
            if days_mask.is_empty() {
                days_mask.push(weekday_of(start_y, start_m, start_d));
            }
            let start_wd = weekday_of(start_y, start_m, start_d) as i64;
            let week_sun = start_days - start_wd;
            let mut w = 0i64;
            let mut guard = 0usize;
            'outer: while guard < 600 {
                guard += 1;
                let base = week_sun + w * rule.interval * 7;
                if base > limit_days {
                    break;
                }
                for offset in 0..7i64 {
                    let occ = base + offset;
                    if occ < start_days {
                        continue;
                    }
                    if occ > limit_days || emitted >= max_emit {
                        break 'outer;
                    }
                    let (oy, om, od) = civil_from_days(occ);
                    let owd = weekday_of(oy, om, od);
                    if days_mask.contains(&owd) {
                        emitted += 1;
                        if occ >= win_start && !exdates.contains(&occ) {
                            results.push((oy, om, od));
                        }
                    }
                }
                w += 1;
            }
        }
        RruleFreq::Monthly => {
            let mut step = 0i64;
            let mut guard = 0usize;
            while emitted < max_emit && guard < 600 {
                guard += 1;
                let total_m = (start_y as i64) * 12 + ((start_m as i64) - 1) + step * rule.interval;
                let oy = total_m.div_euclid(12) as i32;
                let om = (total_m.rem_euclid(12) + 1) as u32;
                let dim = days_in_month(oy, om);
                if start_d <= dim {
                    let occ = days_from_civil(oy, om, start_d);
                    if occ > limit_days {
                        break;
                    }
                    emitted += 1;
                    if occ >= win_start && !exdates.contains(&occ) {
                        results.push((oy, om, start_d));
                    }
                }
                step += 1;
            }
        }
        RruleFreq::Yearly => {
            let mut step = 0i64;
            let mut guard = 0usize;
            while emitted < max_emit && guard < 200 {
                guard += 1;
                let oy = start_y + (step * rule.interval) as i32;
                let dim = days_in_month(oy, start_m);
                if start_d <= dim {
                    let occ = days_from_civil(oy, start_m, start_d);
                    if occ > limit_days {
                        break;
                    }
                    emitted += 1;
                    if occ >= win_start && !exdates.contains(&occ) {
                        results.push((oy, start_m, start_d));
                    }
                }
                step += 1;
            }
        }
    }
    results
}

/// Parses RFC 5545 `.ics` calendar text (including RRULE, EXDATE, line unfolding, and UTC-to-local)
/// and returns events within `[today - 7 days .. today + 53 days]`.
pub fn parse_ics_events(ics_text: &str, today: LocalDateTime) -> Vec<CalendarEventItem> {
    let mut unfolded = String::with_capacity(ics_text.len());
    for line in ics_text.replace("\r\n", "\n").lines() {
        if let Some(rest) = line.strip_prefix(' ').or_else(|| line.strip_prefix('\t')) {
            unfolded.push_str(rest);
        } else {
            if !unfolded.is_empty() {
                unfolded.push('\n');
            }
            unfolded.push_str(line);
        }
    }

    let tz_bias = local_tz_offset_minutes();
    let today_days = days_from_civil(today.year, today.month, today.day);
    let win_start = today_days - 7;
    let win_end = today_days + 53;

    let mut out = Vec::new();
    let mut in_event = false;
    let mut summary = String::new();
    let mut dtstart = String::new();
    let mut dtend = String::new();
    let mut rrule_raw = String::new();
    let mut exdates: Vec<i64> = Vec::new();

    for line in unfolded.lines() {
        let trimmed = line.trim();
        if trimmed.eq_ignore_ascii_case("BEGIN:VEVENT") {
            in_event = true;
            summary.clear();
            dtstart.clear();
            dtend.clear();
            rrule_raw.clear();
            exdates.clear();
            continue;
        }
        if trimmed.eq_ignore_ascii_case("END:VEVENT") {
            if in_event && !summary.is_empty() && !dtstart.is_empty() {
                if let Some((y, m, d, start_hhmm)) = parse_ics_datetime_tz(&dtstart, tz_bias) {
                    let end_hhmm = parse_ics_datetime_tz(&dtend, tz_bias).and_then(|(_, _, _, t)| t);
                    let rule = if rrule_raw.is_empty() { None } else { parse_rrule(&rrule_raw) };
                    let title = summary.replace("\\,", ",").replace("\\n", " ");
                    for (ey, em, ed) in expand_event_dates(y, m, d, rule.as_ref(), &exdates, win_start, win_end) {
                        let delta = days_from_civil(ey, em, ed) - today_days;
                        let wd = short_weekday(weekday_of(ey, em, ed));
                        let time_label = match (start_hhmm.as_deref(), end_hhmm.as_deref()) {
                            (Some(s), Some(e)) if delta == 0 => format!("{s} - {e}"),
                            (Some(s), None) if delta == 0 => s.to_string(),
                            (Some(s), _) => format!("{wd} {ed:02} {s}"),
                            (None, _) if delta == 0 => "All day".into(),
                            (None, _) => format!("{wd} {ed:02} All day"),
                        };
                        out.push(CalendarEventItem {
                            title: title.clone(),
                            time_label,
                            source: "iCal".into(),
                            date_iso: format!("{ey:04}-{em:02}-{ed:02}"),
                        });
                    }
                }
            }
            in_event = false;
            continue;
        }
        if !in_event {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            let key = k.split(';').next().unwrap_or("").to_ascii_uppercase();
            match key.as_str() {
                "SUMMARY" => summary = v.trim().to_string(),
                "DTSTART" => dtstart = v.trim().to_string(),
                "DTEND" => dtend = v.trim().to_string(),
                "RRULE" => rrule_raw = v.trim().to_string(),
                "EXDATE" => {
                    for part in v.split(',') {
                        if let Some((ey, em, ed, _)) = parse_ics_datetime_tz(part.trim(), tz_bias) {
                            exdates.push(days_from_civil(ey, em, ed));
                        }
                    }
                }
                _ => {}
            }
        }
    }
    out
}

fn parse_ics_datetime(raw: &str) -> Option<(i32, u32, u32, Option<String>)> {
    parse_ics_datetime_tz(raw, 0)
}

fn parse_ics_datetime_tz(raw: &str, tz_bias_min: i64) -> Option<(i32, u32, u32, Option<String>)> {
    let trimmed = raw.trim();
    let is_utc = trimmed.ends_with('Z') || trimmed.ends_with('z');
    let s = trimmed.trim_end_matches(['Z', 'z']);
    if s.len() < 8 {
        return None;
    }
    let y: i32 = s.get(0..4)?.parse().ok()?;
    let m: u32 = s.get(4..6)?.parse().ok()?;
    let d: u32 = s.get(6..8)?.parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    if s.len() >= 13 && s.as_bytes()[8] == b'T' {
        let hh: i64 = s.get(9..11)?.parse().ok()?;
        let mm: i64 = s.get(11..13)?.parse().ok()?;
        if (0..24).contains(&hh) && (0..60).contains(&mm) {
            if is_utc && tz_bias_min != 0 {
                let total_min = days_from_civil(y, m, d) * 1440 + hh * 60 + mm + tz_bias_min;
                let ld = total_min.div_euclid(1440);
                let lmin = total_min.rem_euclid(1440);
                let (ly, lm, lday) = civil_from_days(ld);
                return Some((ly, lm, lday, Some(format!("{:02}:{:02}", lmin / 60, lmin % 60))));
            }
            return Some((y, m, d, Some(format!("{hh:02}:{mm:02}"))));
        }
    }
    Some((y, m, d, None))
}

pub fn load_ics_events_bg<F: FnOnce(Vec<CalendarEventItem>) + Send + 'static>(
    source: String,
    on_done: F,
) {
    let source = source.trim().to_string();
    if source.is_empty() {
        return;
    }
    std::thread::spawn(move || {
        let text = if source.starts_with("https://") || source.starts_with("webcal://") {
            let url = source.trim_start_matches("webcal://").trim_start_matches("https://");
            let (host, path) = match url.find('/') {
                Some(idx) => (&url[..idx], &url[idx..]),
                None => (url, "/"),
            };
            https_get(host, path)
        } else {
            std::fs::read_to_string(&source).ok()
        };
        if let Some(ics) = text {
            let events = parse_ics_events(&ics, LocalDateTime::now());
            on_done(events);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::parse_ics_events;
    use crate::time_util::LocalDateTime;

    #[test]
    fn parses_today_ics_event() {
        let ics = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nSUMMARY:Design Sync\r\nDTSTART:20261202T140000\r\nDTEND:20261202T150000\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let today = LocalDateTime {
            year: 2026,
            month: 12,
            day: 2,
            hour: 9,
            minute: 0,
            second: 0,
            weekday: 3,
        };
        let evs = parse_ics_events(ics, today);
        assert_eq!(evs.len(), 1);
        assert_eq!(evs[0].title, "Design Sync");
        assert_eq!(evs[0].time_label, "14:00 - 15:00");
        assert_eq!(evs[0].date_iso, "2026-12-02");
    }

    #[test]
    fn expands_weekly_and_daily_rrule_with_exdate() {
        let ics = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nSUMMARY:Standup\r\nDTSTART:20261201T090000\r\nDTEND:20261201T093000\r\nRRULE:FREQ=DAILY;COUNT=4\r\nEXDATE:20261203T090000\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nSUMMARY:Weekly Review\r\nDTSTART:20261204T150000\r\nRRULE:FREQ=WEEKLY;INTERVAL=1;BYDAY=FR;COUNT=3\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let today = LocalDateTime {
            year: 2026,
            month: 12,
            day: 2,
            hour: 8,
            minute: 0,
            second: 0,
            weekday: 3,
        };
        let evs = parse_ics_events(ics, today);
        let standups: Vec<&str> = evs.iter().filter(|e| e.title == "Standup").map(|e| e.date_iso.as_str()).collect();
        assert_eq!(standups, vec!["2026-12-01", "2026-12-02", "2026-12-04"]);
        let reviews: Vec<&str> = evs.iter().filter(|e| e.title == "Weekly Review").map(|e| e.date_iso.as_str()).collect();
        assert_eq!(reviews, vec!["2026-12-04", "2026-12-11", "2026-12-18"]);
    }
}
