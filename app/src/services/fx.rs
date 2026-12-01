use crate::json_mini::JsonValue;
use crate::services::{https_get, url_encode};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

static FX_RATES: OnceLock<Mutex<HashMap<String, f64>>> = OnceLock::new();

fn default_fx_rates() -> HashMap<String, f64> {
    HashMap::from([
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
    ])
}

/// Fetches live USD-based exchange rates (api.frankfurter.app primary, open.er-api.com fallback).
pub fn refresh_currency_rates_bg() {
    let _ = FX_RATES.get_or_init(|| Mutex::new(default_fx_rates()));
    std::thread::spawn(|| {
        let mut updated = false;
        if let Some(json) = https_get("api.frankfurter.app", "/latest?from=USD") {
            if let Some(v) = JsonValue::parse(&json) {
                if let Some(obj) = v.get("rates").and_then(|r| r.as_object()) {
                    if let Ok(mut guard) = FX_RATES.get_or_init(|| Mutex::new(default_fx_rates())).lock() {
                        for (code, rate_val) in obj {
                            if let Some(r) = rate_val.as_f64() {
                                if r.is_finite() && r > 0.0 {
                                    guard.insert(code.to_uppercase(), r);
                                    updated = true;
                                }
                            }
                        }
                    }
                }
            }
        }
        if !updated {
            if let Some(json) = https_get("open.er-api.com", "/v6/latest/USD") {
                if let Some(v) = JsonValue::parse(&json) {
                    if let Some(obj) = v.get("rates").and_then(|r| r.as_object()) {
                        if let Ok(mut guard) = FX_RATES.get_or_init(|| Mutex::new(default_fx_rates())).lock() {
                            for (code, rate_val) in obj {
                                if let Some(r) = rate_val.as_f64() {
                                    if r.is_finite() && r > 0.0 {
                                        guard.insert(code.to_uppercase(), r);
                                    }
                                }
                            }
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

pub fn evaluate_smart_input(input: &str) -> Option<String> {
    let expr = input.trim().trim_start_matches('=').trim();
    if expr.is_empty() {
        return None;
    }

    let lower = expr.to_lowercase();
    if let Some((lhs, rhs)) = lower.split_once(" to ").or_else(|| lower.split_once(" in ")) {
        let lhs = lhs.trim();
        let to = rhs.trim();
        let (amt_str, from) = if let Some(rest) = lhs.strip_prefix('$') {
            (rest.trim(), "usd")
        } else {
            let mut parts = lhs.split_whitespace();
            let a = parts.next().unwrap_or("");
            let f = parts.next().unwrap_or("");
            (a, f)
        };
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
            if let Some(conv) = convert_unit(val, from, to) {
                return Some(format!("{} {} = {:.4} {}", val, fu, conv, tu));
            }
        }
    }

    eval_math(expr).map(|v| {
        if (v - v.round()).abs() < 1e-9 {
            format!("{:.0}", v.round())
        } else {
            format!("{:.6}", v)
                .trim_end_matches('0')
                .trim_end_matches('.')
                .to_string()
        }
    })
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
        let km = evaluate_smart_input("10 km to mi").unwrap();
        assert!(km.starts_with("10 KM = 6.213"));
        let fx = evaluate_smart_input("$100 to IDR").unwrap();
        assert!(fx.contains("USD") && fx.contains("IDR"));
    }
}
