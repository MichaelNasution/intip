use crate::json_mini::JsonValue;
use crate::model::LyricLine;
use crate::services::{https_get, url_encode};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LyricsState {
    Idle,
    Loading,
    Synced,
    Plain,
    NotFound,
    Offline,
}

static LYRICS_CACHE: OnceLock<Mutex<HashMap<String, (LyricsState, Vec<LyricLine>)>>> = OnceLock::new();

pub fn parse_lrc(lrc: &str) -> Vec<LyricLine> {
    let mut lines = Vec::new();
    for raw in lrc.lines() {
        let mut rest = raw.trim();
        let mut times = Vec::new();
        while rest.starts_with('[') {
            if let Some(end) = rest.find(']') {
                let tag = &rest[1..end];
                if let Some((mm, ss)) = tag.split_once(':') {
                    if let (Ok(m), Ok(s)) = (mm.trim().parse::<f64>(), ss.trim().parse::<f64>()) {
                        times.push(m * 60.0 + s);
                    }
                }
                rest = rest[end + 1..].trim_start();
            } else {
                break;
            }
        }
        let txt = rest.trim();
        if !txt.is_empty() && !times.is_empty() {
            for t in times {
                lines.push(LyricLine {
                    time_sec: t,
                    text: txt.to_string(),
                });
            }
        }
    }
    lines.sort_by(|a, b| a.time_sec.partial_cmp(&b.time_sec).unwrap_or(std::cmp::Ordering::Equal));
    lines
}

pub fn active_lyric_index(lines: &[LyricLine], pos_sec: f64, lead_sec: f32) -> usize {
    if lines.is_empty() {
        return 0;
    }
    let effective = (pos_sec + lead_sec as f64).max(0.0);
    let mut idx = 0;
    for (i, line) in lines.iter().enumerate() {
        if line.time_sec <= effective {
            idx = i;
        } else {
            break;
        }
    }
    idx
}

pub fn cached_lyrics(artist: &str, title: &str) -> Option<(LyricsState, Vec<LyricLine>)> {
    let key = format!("{}|{}", artist.to_lowercase(), title.to_lowercase());
    LYRICS_CACHE
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .ok()?
        .get(&key)
        .cloned()
}

fn extract_lyrics_from_obj(v: &JsonValue) -> Option<(LyricsState, Vec<LyricLine>)> {
    if let Some(synced) = v.get("syncedLyrics").and_then(|s| s.as_str()) {
        let parsed = parse_lrc(synced);
        if !parsed.is_empty() {
            return Some((LyricsState::Synced, parsed));
        }
    }
    if let Some(plain) = v.get("plainLyrics").and_then(|s| s.as_str()) {
        let parsed: Vec<LyricLine> = plain
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .enumerate()
            .map(|(i, l)| LyricLine {
                time_sec: i as f64 * 4.0,
                text: l.to_string(),
            })
            .collect();
        if !parsed.is_empty() {
            return Some((LyricsState::Plain, parsed));
        }
    }
    None
}

pub fn fetch_lyrics_lrclib_bg<F: FnOnce(String, String, LyricsState, Vec<LyricLine>) + Send + 'static>(
    artist: String,
    title: String,
    on_done: F,
) {
    let key = format!("{}|{}", artist.to_lowercase(), title.to_lowercase());
    if let Some((st, lines)) = cached_lyrics(&artist, &title) {
        on_done(artist, title, st, lines);
        return;
    }
    std::thread::spawn(move || {
        let clean_artist = artist.trim();
        let clean_title = title.trim();
        let get_path = format!(
            "/api/get?artist_name={}&track_name={}",
            url_encode(clean_artist),
            url_encode(clean_title)
        );
        let mut net_ok = false;
        let mut found: Option<(LyricsState, Vec<LyricLine>)> = None;

        if let Some(json) = https_get("lrclib.net", &get_path) {
            net_ok = true;
            if let Some(v) = JsonValue::parse(&json) {
                found = extract_lyrics_from_obj(&v);
            }
        }
        if found.is_none() {
            let search_path = format!(
                "/api/search?artist_name={}&track_name={}",
                url_encode(clean_artist),
                url_encode(clean_title)
            );
            if let Some(json) = https_get("lrclib.net", &search_path) {
                net_ok = true;
                if let Some(JsonValue::Array(arr)) = JsonValue::parse(&json) {
                    for item in arr {
                        if let Some(res) = extract_lyrics_from_obj(&item) {
                            found = Some(res);
                            break;
                        }
                    }
                }
            }
        }

        let (state, lines) = match found {
            Some((st, l)) => {
                if let Some(lock) = LYRICS_CACHE.get() {
                    if let Ok(mut map) = lock.lock() {
                        map.insert(key, (st, l.clone()));
                    }
                }
                (st, l)
            }
            None => {
                let st = if net_ok { LyricsState::NotFound } else { LyricsState::Offline };
                (st, Vec::new())
            }
        };
        on_done(artist, title, state, lines);
    });
}

#[cfg(test)]
mod tests {
    use super::{active_lyric_index, parse_lrc};

    #[test]
    fn parses_synced_lrc_and_tracks_index() {
        let lrc = "[00:05.00] First line\n[00:12.50] Second line\n[00:20.00] Third line";
        let lines = parse_lrc(lrc);
        assert_eq!(lines.len(), 3);
        assert_eq!(active_lyric_index(&lines, 4.0, 0.0), 0);
        assert_eq!(active_lyric_index(&lines, 13.0, 0.0), 1);
        assert_eq!(active_lyric_index(&lines, 19.8, 0.4), 2);
    }
}
