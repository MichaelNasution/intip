#![allow(dead_code)]

use crate::json_mini::JsonValue;
use crate::services::https_get;
use crate::time_util::LocalDateTime;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

#[derive(Debug, Clone)]
pub struct IhsgSnapshot {
    pub price: f64,
    pub prev_close: f64,
    pub change: f64,
    pub change_pct: f64,
    pub updated_hhmm: String,
    pub loaded: bool,
    pub failed: bool,
}

impl Default for IhsgSnapshot {
    fn default() -> Self {
        Self {
            price: 0.0,
            prev_close: 0.0,
            change: 0.0,
            change_pct: 0.0,
            updated_hhmm: String::new(),
            loaded: false,
            failed: false,
        }
    }
}

static IHSG_CACHE: OnceLock<Mutex<IhsgSnapshot>> = OnceLock::new();
static IHSG_FETCHING: AtomicBool = AtomicBool::new(false);

fn cache_mutex() -> &'static Mutex<IhsgSnapshot> {
    IHSG_CACHE.get_or_init(|| Mutex::new(IhsgSnapshot::default()))
}

pub fn cached_ihsg() -> IhsgSnapshot {
    cache_mutex()
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default()
}

#[cfg(test)]
pub fn set_cached_ihsg_for_test(snap: IhsgSnapshot) {
    if let Ok(mut g) = cache_mutex().lock() {
        *g = snap;
    }
}

pub fn seed_ihsg_fallback_if_unloaded(snap: IhsgSnapshot) {
    if let Ok(mut g) = cache_mutex().lock() {
        if !g.loaded {
            *g = snap;
        }
    }
}

/// Formats an IHSG index value rounded to the nearest point with comma grouping.
pub fn format_ihsg_price(price: f64) -> String {
    if !price.is_finite() || price <= 0.0 {
        return "--".into();
    }
    let digits = (price.round() as u64).to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (idx, ch) in digits.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}

/// Formats a signed percentage change with two decimal places (e.g. `"+0.42%"`, `"-0.05%"`).
pub fn format_ihsg_pct(pct: f64) -> String {
    if !pct.is_finite() {
        return "0.00%".into();
    }
    let rounded = (pct * 100.0).round() / 100.0;
    if rounded >= 0.0 {
        format!("+{:.2}%", rounded.abs())
    } else {
        format!("-{:.2}%", rounded.abs())
    }
}

/// Parses Yahoo Finance v8 `/v8/finance/chart/^JKSE` JSON into an `IhsgSnapshot`.
pub fn parse_yahoo_ihsg_json(json: &str) -> Option<IhsgSnapshot> {
    let root = JsonValue::parse(json)?;
    let meta = root
        .get("chart")
        .and_then(|c| c.get("result"))
        .and_then(|r| r.as_array())
        .and_then(|arr| arr.first())
        .and_then(|item| item.get("meta"))?;
    let price = meta.get("regularMarketPrice").and_then(|v| v.as_f64())?;
    if !price.is_finite() || price <= 0.0 {
        return None;
    }
    let prev_close = meta
        .get("chartPreviousClose")
        .and_then(|v| v.as_f64())
        .or_else(|| meta.get("previousClose").and_then(|v| v.as_f64()))
        .filter(|v| v.is_finite() && *v > 0.0)
        .unwrap_or(0.0);
    let change = if prev_close > 0.0 { price - prev_close } else { 0.0 };
    let change_pct = if prev_close > 0.0 { (change / prev_close) * 100.0 } else { 0.0 };
    Some(IhsgSnapshot {
        price,
        prev_close,
        change,
        change_pct,
        updated_hhmm: LocalDateTime::now().format_hhmm(),
        loaded: true,
        failed: false,
    })
}

/// Synchronously fetches the latest IHSG (`^JKSE`) snapshot from Yahoo Finance and updates `IHSG_CACHE`.
pub fn fetch_ihsg_sync() -> Option<IhsgSnapshot> {
    let path = "/v8/finance/chart/%5EJKSE?interval=5m&range=1d";
    let snap = https_get("query2.finance.yahoo.com", path)
        .or_else(|| https_get("query1.finance.yahoo.com", path))
        .and_then(|body| parse_yahoo_ihsg_json(&body));

    if let Ok(mut g) = cache_mutex().lock() {
        if let Some(ref next) = snap {
            *g = next.clone();
        } else if !g.loaded {
            g.failed = true;
        }
    }
    snap
}

/// Refreshes the live IHSG (`^JKSE`) snapshot in the background and posts `msg_id` to `hwnd_raw`.
pub fn refresh_ihsg_bg(hwnd_raw: Option<isize>, msg_id: u32) {
    if IHSG_FETCHING
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return;
    }
    let _ = cache_mutex();
    if std::thread::Builder::new()
        .name("intip-ihsg-fetch".into())
        .spawn(move || {
            let _ = fetch_ihsg_sync();
            IHSG_FETCHING.store(false, Ordering::Release);
            if let Some(h) = hwnd_raw {
                if h != 0 {
                    unsafe {
                        let _ = PostMessageW(HWND(h as *mut _), msg_id, WPARAM(0), LPARAM(0));
                    }
                }
            }
        })
        .is_err()
    {
        IHSG_FETCHING.store(false, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_yahoo_ihsg_chart_json_and_formats_price_pct() {
        let up_json = r#"{
            "chart": {
                "result": [{
                    "meta": {
                        "symbol": "^JKSE",
                        "currency": "IDR",
                        "regularMarketPrice": 7285.42,
                        "chartPreviousClose": 7210.00
                    }
                }],
                "error": null
            }
        }"#;
        let snap = parse_yahoo_ihsg_json(up_json).expect("parse ^JKSE up");
        assert!(snap.loaded && !snap.failed);
        assert_eq!(format_ihsg_price(snap.price), "7,285");
        assert!(snap.change > 75.0);
        assert_eq!(format_ihsg_pct(snap.change_pct), "+1.05%");

        let down_json = r#"{
            "chart": {
                "result": [{
                    "meta": {
                        "regularMarketPrice": 5410.689,
                        "previousClose": 5413.14
                    }
                }]
            }
        }"#;
        let down = parse_yahoo_ihsg_json(down_json).expect("parse ^JKSE down");
        assert_eq!(format_ihsg_price(down.price), "5,411");
        assert_eq!(format_ihsg_pct(down.change_pct), "-0.05%");
        assert_eq!(format_ihsg_pct(0.0), "+0.00%");
    }
}
