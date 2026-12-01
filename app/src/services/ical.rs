use crate::model::CalendarEventItem;
use crate::services::https_get;
use crate::time_util::{days_from_civil, short_weekday, weekday_of, LocalDateTime};

/// Parses RFC 5545 `.ics` calendar text and returns events within `[today .. today + 7 days]`.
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

    let today_days = days_from_civil(today.year, today.month, today.day);
    let mut out = Vec::new();
    let mut in_event = false;
    let mut summary = String::new();
    let mut dtstart = String::new();
    let mut dtend = String::new();

    for line in unfolded.lines() {
        let trimmed = line.trim();
        if trimmed.eq_ignore_ascii_case("BEGIN:VEVENT") {
            in_event = true;
            summary.clear();
            dtstart.clear();
            dtend.clear();
            continue;
        }
        if trimmed.eq_ignore_ascii_case("END:VEVENT") {
            if in_event && !summary.is_empty() && !dtstart.is_empty() {
                if let Some((y, m, d, start_hhmm)) = parse_ics_datetime(&dtstart) {
                    let delta = days_from_civil(y, m, d) - today_days;
                    if (0..=7).contains(&delta) {
                        let end_hhmm = parse_ics_datetime(&dtend).and_then(|(_, _, _, t)| t);
                        let wd = short_weekday(weekday_of(y, m, d));
                        let time_label = match (start_hhmm, end_hhmm) {
                            (Some(s), Some(e)) if delta == 0 => format!("{s} - {e}"),
                            (Some(s), None) if delta == 0 => s,
                            (Some(s), _) => format!("{wd} {d:02} {s}"),
                            (None, _) if delta == 0 => "All day".into(),
                            (None, _) => format!("{wd} {d:02} All day"),
                        };
                        out.push(CalendarEventItem {
                            title: summary.replace("\\,", ",").replace("\\n", " "),
                            time_label,
                            source: "iCal".into(),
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
            let key = k.split(';').next().unwrap_or("").to_uppercase();
            match key.as_str() {
                "SUMMARY" => summary = v.trim().to_string(),
                "DTSTART" => dtstart = v.trim().to_string(),
                "DTEND" => dtend = v.trim().to_string(),
                _ => {}
            }
        }
    }
    out
}

fn parse_ics_datetime(raw: &str) -> Option<(i32, u32, u32, Option<String>)> {
    let s = raw.trim().trim_end_matches('Z');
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
        let hh: u32 = s.get(9..11)?.parse().ok()?;
        let mm: u32 = s.get(11..13)?.parse().ok()?;
        if hh < 24 && mm < 60 {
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
    }
}
