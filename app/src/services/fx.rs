use crate::json_mini::JsonValue;
use crate::services::{https_get, url_encode};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

static FX_RATES: OnceLock<Mutex<HashMap<String, f64>>> = OnceLock::new();

fn fx_cache_path() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));
    base.join("Intip").join("fx_cache.json")
}

fn default_fx_rates() -> HashMap<String, f64> {
    let mut map = HashMap::from([
        ("USD".into(), 1.0),
        ("IDR".into(), 16205.0),
        ("EUR".into(), 0.92),
        ("GBP".into(), 0.79),
        ("JPY".into(), 154.0),
        ("SGD".into(), 1.34),
        ("MYR".into(), 4.45),
        ("AUD".into(), 1.54),
        ("CAD".into(), 1.40),
        ("CNY".into(), 7.25),
        ("KRW".into(), 1395.0),
        ("INR".into(), 84.5),
        ("THB".into(), 34.5),
        ("SAR".into(), 3.75),
        ("AED".into(), 3.67),
    ]);
    if let Ok(txt) = std::fs::read_to_string(fx_cache_path()) {
        if let Some(j) = JsonValue::parse(&txt) {
            if let Some(obj) = j.as_object() {
                for (code, rate_val) in obj {
                    if let Some(r) = rate_val.as_f64() {
                        if r.is_finite() && r > 0.0 {
                            map.insert(code.to_uppercase(), r);
                        }
                    }
                }
            }
        }
    }
    map
}

fn save_fx_cache(map: &HashMap<String, f64>) {
    let p = fx_cache_path();
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let pairs: Vec<(String, JsonValue)> = map
        .iter()
        .map(|(k, v)| (k.clone(), JsonValue::Number(*v)))
        .collect();
    let _ = std::fs::write(p, JsonValue::Object(pairs).to_pretty_string());
}

/// Fetches live USD-based exchange rates (`open.er-api.com` for 150+ currencies, `api.frankfurter.app` fallback).
pub fn refresh_currency_rates_bg() {
    let _ = FX_RATES.get_or_init(|| Mutex::new(default_fx_rates()));
    std::thread::spawn(|| {
        let mut updated = false;
        for (host, path) in [
            ("open.er-api.com", "/v6/latest/USD"),
            ("api.frankfurter.app", "/latest?from=USD"),
        ] {
            if let Some(json) = https_get(host, path) {
                if let Some(v) = JsonValue::parse(&json) {
                    if let Some(obj) = v.get("rates").and_then(|r| r.as_object()) {
                        let mut snapshot = None;
                        if let Ok(mut guard) = FX_RATES.get_or_init(|| Mutex::new(default_fx_rates())).lock() {
                            for (code, rate_val) in obj {
                                if let Some(r) = rate_val.as_f64() {
                                    if r.is_finite() && r > 0.0 {
                                        guard.insert(code.to_uppercase(), r);
                                        updated = true;
                                    }
                                }
                            }
                            if updated {
                                snapshot = Some(guard.clone());
                            }
                        }
                        if let Some(snap) = snapshot {
                            save_fx_cache(&snap);
                        }
                        if updated {
                            break;
                        }
                    }
                }
            }
        }
    });
}

fn rates_per_usd() -> HashMap<String, f64> {
    FX_RATES
        .get_or_init(|| Mutex::new(default_fx_rates()))
        .lock()
        .map(|g| g.clone())
        .unwrap_or_else(|_| default_fx_rates())
}

pub fn translate_online(text: &str, from: &str, to: &str) -> String {
    let clean = text.trim();
    if clean.is_empty() {
        return "Type text above to translate.".into();
    }
    let path = format!(
        "/get?q={}&langpair={}|{}",
        url_encode(clean),
        url_encode(from),
        url_encode(to)
    );
    if let Some(json) = https_get("api.mymemory.translated.net", &path) {
        if let Some(v) = JsonValue::parse(&json) {
            if let Some(translated) = v
                .get("responseData")
                .and_then(|d| d.get("translatedText"))
                .and_then(|s| s.as_str())
            {
                let t = translated.trim();
                if !t.is_empty() {
                    return t.to_string();
                }
            }
        }
    }
    "Offline: connect to internet to translate.".into()
}

fn format_num(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 {
        format!("{:.0}", v.round())
    } else {
        format!("{:.6}", v)
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_string()
    }
}

fn parse_amount_and_currency(lhs: &str) -> (String, String) {
    let trimmed = lhs.trim();
    let lower = trimmed.to_lowercase();
    for (prefix, code) in [
        ("$", "usd"),
        ("€", "eur"),
        ("£", "gbp"),
        ("¥", "jpy"),
        ("rp", "idr"),
        ("rm", "myr"),
    ] {
        if let Some(rest) = lower.strip_prefix(prefix) {
            return (rest.trim().to_string(), code.to_string());
        }
    }
    let mut parts = trimmed.split_whitespace();
    let a = parts.next().unwrap_or("").to_string();
    let f = parts.next().unwrap_or("").to_string();
    (a, f)
}

pub fn evaluate_smart_input(input: &str) -> Option<String> {
    let expr = input
        .trim()
        .trim_start_matches('=')
        .trim_end_matches('=')
        .trim();
    if expr.is_empty() {
        return None;
    }

    let lower = expr.to_lowercase();
    if let Some((pct_raw, base_raw)) = lower.split_once("% of ") {
        if let (Some(p), Some(b)) = (eval_math(pct_raw.trim()), eval_math(base_raw.trim())) {
            return Some(format_num((p / 100.0) * b));
        }
    }

    let split_conv = lower
        .split_once(" into ")
        .or_else(|| lower.split_once(" to "))
        .or_else(|| lower.split_once(" in "))
        .or_else(|| lower.split_once(" ke "))
        .or_else(|| lower.split_once("->"));
    if let Some((lhs, rhs)) = split_conv {
        let to = rhs.trim();
        let (amt_str, from) = parse_amount_and_currency(lhs);
        if let Ok(val) = amt_str.replace(',', "").parse::<f64>() {
            let rates = rates_per_usd();
            let fu = from.to_uppercase();
            let tu = to.to_uppercase();
            if let (Some(&rf), Some(&rt)) = (rates.get(fu.as_str()), rates.get(tu.as_str())) {
                let res = (val / rf) * rt;
                return Some(if res >= 100.0 {
                    format!("{:.0} {} = {:.2} {}", val, fu, res, tu)
                } else {
                    format!("{:.2} {} = {:.4} {}", val, fu, res, tu)
                });
            }
            if let Some(conv) = convert_unit(val, &from, to) {
                return Some(format!("{} {} = {:.4} {}", val, fu, conv, tu));
            }
        }
    }

    eval_math(expr).map(format_num)
}

fn convert_unit(v: f64, f: &str, t: &str) -> Option<f64> {
    if f == t {
        return Some(v);
    }
    match (f, t) {
        ("c", "f") => return Some(v * 9.0 / 5.0 + 32.0),
        ("f", "c") => return Some((v - 32.0) * 5.0 / 9.0),
        ("c", "k") => return Some(v + 273.15),
        ("k", "c") => return Some(v - 273.15),
        _ => {}
    }
    let len = |u: &str| match u {
        "mm" => Some(0.001),
        "cm" => Some(0.01),
        "m" => Some(1.0),
        "km" => Some(1000.0),
        "in" => Some(0.0254),
        "ft" => Some(0.3048),
        "mi" => Some(1609.344),
        _ => None,
    };
    if let (Some(a), Some(b)) = (len(f), len(t)) {
        return Some(v * a / b);
    }
    let wt = |u: &str| match u {
        "g" => Some(1.0),
        "kg" => Some(1000.0),
        "oz" => Some(28.349523),
        "lb" | "lbs" => Some(453.59237),
        _ => None,
    };
    if let (Some(a), Some(b)) = (wt(f), wt(t)) {
        return Some(v * a / b);
    }
    let data = |u: &str| match u {
        "kb" => Some(1.0 / 1024.0),
        "mb" => Some(1.0),
        "gb" => Some(1024.0),
        "tb" => Some(1024.0 * 1024.0),
        _ => None,
    };
    if let (Some(a), Some(b)) = (data(f), data(t)) {
        return Some(v * a / b);
    }
    None
}

struct Parser<'a> {
    s: &'a [u8],
    i: usize,
}

impl<'a> Parser<'a> {
    fn skip(&mut self) {
        while self.i < self.s.len() && self.s[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
    }
    fn add_sub(&mut self) -> Option<f64> {
        let mut v = self.mul_div()?;
        loop {
            self.skip();
            if self.i < self.s.len() && self.s[self.i] == b'+' {
                self.i += 1;
                v += self.mul_div()?;
            } else if self.i < self.s.len() && self.s[self.i] == b'-' {
                self.i += 1;
                v -= self.mul_div()?;
            } else {
                break;
            }
        }
        Some(v)
    }
    fn mul_div(&mut self) -> Option<f64> {
        let mut v = self.power()?;
        loop {
            self.skip();
            if self.i < self.s.len() && self.s[self.i] == b'*' {
                self.i += 1;
                v *= self.power()?;
            } else if self.i < self.s.len() && self.s[self.i] == b'/' {
                self.i += 1;
                v /= self.power()?;
            } else if self.i < self.s.len() && self.s[self.i] == b'%' {
                self.i += 1;
                v %= self.power()?;
            } else {
                break;
            }
        }
        Some(v)
    }
    fn power(&mut self) -> Option<f64> {
        let mut v = self.unary()?;
        self.skip();
        if self.i < self.s.len() && self.s[self.i] == b'^' {
            self.i += 1;
            v = v.powf(self.power()?);
        }
        Some(v)
    }
    fn unary(&mut self) -> Option<f64> {
        self.skip();
        if self.i < self.s.len() && self.s[self.i] == b'+' {
            self.i += 1;
            return self.unary();
        }
        if self.i < self.s.len() && self.s[self.i] == b'-' {
            self.i += 1;
            return Some(-self.unary()?);
        }
        self.primary()
    }
    fn primary(&mut self) -> Option<f64> {
        self.skip();
        if self.i >= self.s.len() {
            return None;
        }
        if self.s[self.i] == b'(' {
            self.i += 1;
            let v = self.add_sub()?;
            self.skip();
            if self.i < self.s.len() && self.s[self.i] == b')' {
                self.i += 1;
            }
            return Some(v);
        }
        if self.s[self.i].is_ascii_alphabetic() {
            let start = self.i;
            while self.i < self.s.len() && self.s[self.i].is_ascii_alphabetic() {
                self.i += 1;
            }
            let ident = std::str::from_utf8(&self.s[start..self.i]).ok()?.to_lowercase();
            if ident == "pi" {
                return Some(std::f64::consts::PI);
            }
            if ident == "e" {
                return Some(std::f64::consts::E);
            }
            self.skip();
            if self.i < self.s.len() && self.s[self.i] == b'(' {
                self.i += 1;
                let arg = self.add_sub()?;
                self.skip();
                if self.i < self.s.len() && self.s[self.i] == b')' {
                    self.i += 1;
                }
                return match ident.as_str() {
                    "sqrt" => Some(arg.sqrt()),
                    "abs" => Some(arg.abs()),
                    "round" => Some(arg.round()),
                    "sin" => Some(arg.to_radians().sin()),
                    "cos" => Some(arg.to_radians().cos()),
                    _ => None,
                };
            }
            return None;
        }
        let start = self.i;
        while self.i < self.s.len() && (self.s[self.i].is_ascii_digit() || self.s[self.i] == b'.') {
            self.i += 1;
        }
        if start == self.i {
            return None;
        }
        std::str::from_utf8(&self.s[start..self.i])
            .ok()?
            .parse::<f64>()
            .ok()
    }
}

fn eval_math(expr: &str) -> Option<f64> {
    let cleaned = expr.replace('×', "*").replace('÷', "/").replace(',', "");
    let mut p = Parser {
        s: cleaned.as_bytes(),
        i: 0,
    };
    let v = p.add_sub()?;
    p.skip();
    if p.i == p.s.len() && v.is_finite() {
        Some(v)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::evaluate_smart_input;

    #[test]
    fn evaluates_math_and_units() {
        assert_eq!(evaluate_smart_input("(1250*0.15)+48").as_deref(), Some("235.5"));
        assert_eq!(evaluate_smart_input("2^8").as_deref(), Some("256"));
        assert_eq!(evaluate_smart_input("sqrt(144)").as_deref(), Some("12"));
        assert_eq!(evaluate_smart_input("15% of 240").as_deref(), Some("36"));
        assert_eq!(evaluate_smart_input("50*3=").as_deref(), Some("150"));
        let km = evaluate_smart_input("10 km to mi").unwrap();
        assert!(km.starts_with("10 KM = 6.213"));
        let fx = evaluate_smart_input("$100 ke idr").unwrap();
        assert!(fx.contains("USD") && fx.contains("IDR"));
        let idr = evaluate_smart_input("Rp 162050 to usd").unwrap();
        assert!(idr.contains("IDR") && idr.contains("USD"));
    }
}
