use crate::json_mini::JsonValue;
use crate::services::{https_get, https_post_json, is_internet_connected, translate_online, url_encode};

#[derive(Debug, Clone)]
pub struct ChatTurn {
    pub role: String, // "user" or "model"
    pub text: String,
}

/// Supported translator languages (ISO 639-1 / BCP-47 tags paired with English labels).
pub const TRANSLATE_LANGUAGES: &[(&str, &str)] = &[
    ("en", "English"),
    ("id", "Indonesian"),
    ("ms", "Malay"),
    ("jv", "Javanese"),
    ("su", "Sundanese"),
    ("ar", "Arabic"),
    ("zh", "Chinese (Simplified)"),
    ("ja", "Japanese"),
    ("ko", "Korean"),
    ("th", "Thai"),
    ("vi", "Vietnamese"),
    ("fil", "Filipino"),
    ("hi", "Hindi"),
    ("bn", "Bengali"),
    ("ur", "Urdu"),
    ("fa", "Persian"),
    ("tr", "Turkish"),
    ("ru", "Russian"),
    ("uk", "Ukrainian"),
    ("fr", "French"),
    ("de", "German"),
    ("es", "Spanish"),
    ("pt", "Portuguese"),
    ("it", "Italian"),
    ("nl", "Dutch"),
    ("pl", "Polish"),
    ("sv", "Swedish"),
];

pub fn language_name(code: &str) -> &'static str {
    if code.eq_ignore_ascii_case("auto") {
        return "Detect language";
    }
    TRANSLATE_LANGUAGES
        .iter()
        .find(|(c, _)| c.eq_ignore_ascii_case(code))
        .map(|(_, n)| *n)
        .unwrap_or("English")
}

const SYSTEM_PROMPT: &str = "You are Intip, a friendly assistant living in the notch at the top of a Windows screen. Answer clearly and briefly (under 120 words unless the user asks for more), in the same language the user writes in.";
const SUMMARIZE_PROMPT: &str = "Summarize the following text into 2 to 4 short, clear bullet points starting with '- '. Keep the original language and include no extra preamble.";
const MODEL_CASCADE: &[&str] = &["gemini-2.5-flash", "gemini-2.0-flash", "gemini-1.5-flash"];

pub(crate) fn parse_gemini_response(raw: &str) -> std::result::Result<String, (i64, String)> {
    let Some(j) = JsonValue::parse(raw) else {
        return Err((0, "Unexpected response from Gemini.".into()));
    };
    if let Some(err) = j.get("error") {
        let code = err.get("code").and_then(|c| c.as_i64()).unwrap_or(400);
        let msg = err
            .get("message")
            .and_then(|m| m.as_str())
            .unwrap_or("Gemini request rejected.")
            .to_string();
        return Err((code, msg));
    }
    let text = j
        .get("candidates")
        .and_then(|c| c.as_array())
        .and_then(|a| a.first())
        .and_then(|f| f.get("content"))
        .and_then(|c| c.get("parts"))
        .and_then(|p| p.as_array())
        .and_then(|a| a.first())
        .and_then(|f| f.get("text"))
        .and_then(|t| t.as_str())
        .map(|s| s.trim().to_string());
    match text {
        Some(t) if !t.is_empty() => Ok(t),
        _ => Err((0, "Empty response from Gemini.".into())),
    }
}

fn build_chat_body(system_prompt: Option<&str>, history: &[ChatTurn], prompt: &str) -> String {
    let mut contents = Vec::with_capacity(history.len() + 1);
    for turn in history.iter().rev().take(8).rev() {
        let role = if turn.role.eq_ignore_ascii_case("model") { "model" } else { "user" };
        contents.push(JsonValue::Object(vec![
            ("role".into(), JsonValue::Str(role.into())),
            (
                "parts".into(),
                JsonValue::Array(vec![JsonValue::Object(vec![(
                    "text".into(),
                    JsonValue::Str(turn.text.clone()),
                )])]),
            ),
        ]));
    }
    contents.push(JsonValue::Object(vec![
        ("role".into(), JsonValue::Str("user".into())),
        (
            "parts".into(),
            JsonValue::Array(vec![JsonValue::Object(vec![(
                "text".into(),
                JsonValue::Str(prompt.to_string()),
            )])]),
        ),
    ]));

    let mut root = Vec::new();
    if let Some(sys) = system_prompt {
        root.push((
            "systemInstruction".into(),
            JsonValue::Object(vec![(
                "parts".into(),
                JsonValue::Array(vec![JsonValue::Object(vec![(
                    "text".into(),
                    JsonValue::Str(sys.to_string()),
                )])]),
            )]),
        ));
    }
    root.push(("contents".into(), JsonValue::Array(contents)));
    JsonValue::Object(root).to_pretty_string()
}

fn call_gemini_sync(api_key: &str, system_prompt: Option<&str>, history: &[ChatTurn], prompt: &str) -> std::result::Result<String, String> {
    let key = api_key.trim();
    if key.is_empty() {
        return Err("Set a Gemini API key in Settings -> Ask Intip for AI answers.".into());
    }
    if !is_internet_connected() {
        return Err("You're offline. Check your connection and try again.".into());
    }

    let body = build_chat_body(system_prompt, history, prompt);
    let mut last_err = String::from("Gemini can't be reached from this network. A VPN, firewall or antivirus may be blocking it.");

    for model in MODEL_CASCADE {
        let path = format!("/v1beta/models/{model}:generateContent?key={}", url_encode(key));
        if let Some(raw) = https_post_json("generativelanguage.googleapis.com", &path, &body) {
            match parse_gemini_response(&raw) {
                Ok(ans) => return Ok(ans),
                Err((code, msg)) => {
                    last_err = msg;
                    // Vertex AI express fallback for GCP API keys
                    if matches!(code, 400 | 401 | 403) {
                        let v_path = format!(
                            "/v1/publishers/google/models/{model}:generateContent?key={}",
                            url_encode(key)
                        );
                        if let Some(v_raw) = https_post_json("aiplatform.googleapis.com", &v_path, &body) {
                            if let Ok(ans) = parse_gemini_response(&v_raw) {
                                return Ok(ans);
                            }
                        }
                    }
                    if code == 404 || code == 429 || code >= 500 {
                        continue;
                    }
                    return Err(last_err);
                }
            }
        }
    }
    Err(last_err)
}

pub fn ask_gemini_chat_bg<F>(api_key: String, history: Vec<ChatTurn>, prompt: String, cb: F)
where
    F: FnOnce(String) + Send + 'static,
{
    std::thread::spawn(move || {
        let res = match call_gemini_sync(&api_key, Some(SYSTEM_PROMPT), &history, &prompt) {
            Ok(ans) => ans,
            Err(err) => err,
        };
        cb(res);
    });
}

pub fn verify_api_key_bg<F>(api_key: String, cb: F)
where
    F: FnOnce(std::result::Result<String, String>) + Send + 'static,
{
    std::thread::spawn(move || {
        let key = api_key.trim();
        if key.is_empty() {
            cb(Err("Paste a key first".into()));
            return;
        }
        if !is_internet_connected() {
            cb(Err("You're offline. Check your connection and try again.".into()));
            return;
        }
        let path = format!("/v1beta/models?key={}", url_encode(key));
        if let Some(raw) = https_get("generativelanguage.googleapis.com", &path) {
            if let Some(j) = JsonValue::parse(&raw) {
                if j.get("models").is_some() {
                    cb(Ok("Connected".into()));
                    return;
                }
                if let Some(err) = j.get("error") {
                    let msg = err
                        .get("message")
                        .and_then(|m| m.as_str())
                        .unwrap_or("Invalid API key")
                        .to_string();
                    // Try Vertex AI quick probe
                    let v_body = build_chat_body(None, &[], "hi");
                    let v_path = format!(
                        "/v1/publishers/google/models/gemini-2.5-flash:generateContent?key={}",
                        url_encode(key)
                    );
                    if let Some(v_raw) = https_post_json("aiplatform.googleapis.com", &v_path, &v_body) {
                        if parse_gemini_response(&v_raw).is_ok() {
                            cb(Ok("Connected".into()));
                            return;
                        }
                    }
                    cb(Err(msg));
                    return;
                }
            }
        }
        cb(Err("Gemini can't be reached from this network. A VPN, firewall or antivirus may be blocking it.".into()));
    });
}

pub fn translate_text_bg<F>(api_key: String, text: String, src_code: String, dst_code: String, cb: F)
where
    F: FnOnce(String, String) + Send + 'static,
{
    std::thread::spawn(move || {
        let clean = text.trim();
        if clean.is_empty() {
            cb(String::new(), String::new());
            return;
        }
        if !api_key.trim().is_empty() {
            let src_lbl = language_name(&src_code);
            let dst_lbl = language_name(&dst_code);
            let prompt = if src_code.eq_ignore_ascii_case("auto") {
                format!("Translate the following text into {dst_lbl}. Return only the translation, with no extra commentary:\n\n{clean}")
            } else {
                format!("Translate the following text from {src_lbl} into {dst_lbl}. Return only the translation, with no extra commentary:\n\n{clean}")
            };
            if let Ok(ans) = call_gemini_sync(&api_key, None, &[], &prompt) {
                cb(ans, "Translated by Gemini".into());
                return;
            }
        }
        let from = if src_code.eq_ignore_ascii_case("auto") {
            let low = clean.to_lowercase();
            if dst_code == "en" {
                "id"
            } else if low.contains("apa") || low.contains("tidak") || low.contains("saya") || low.contains("yang") {
                "id"
            } else {
                "en"
            }
        } else {
            src_code.as_str()
        };
        let to = if from == dst_code { if from == "en" { "id" } else { "en" } } else { dst_code.as_str() };
        let res = translate_online(clean, from, to);
        cb(res, "Translated".into());
    });
}

/// Instant 100%-free offline extractive summarizer producing concise bullet points without an API key.
pub fn summarize_offline_extractive(text: &str) -> String {
    let normalized: String = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(". ");
    if normalized.is_empty() {
        return String::new();
    }

    let mut sentences: Vec<String> = Vec::new();
    let mut cur = String::new();
    for ch in normalized.chars() {
        cur.push(ch);
        if matches!(ch, '.' | '!' | '?') {
            let trimmed = cur.trim().trim_end_matches('.').trim();
            if trimmed.len() >= 3 {
                sentences.push(trimmed.to_string());
            }
            cur.clear();
        }
    }
    let tail = cur.trim().trim_end_matches('.').trim();
    if tail.len() >= 3 {
        sentences.push(tail.to_string());
    }

    if sentences.len() <= 3 {
        if sentences.is_empty() {
            return format!("• {}", normalized.chars().take(160).collect::<String>());
        }
        return sentences
            .into_iter()
            .map(|s| format!("• {s}"))
            .collect::<Vec<_>>()
            .join("\n");
    }

    let mut chosen = vec![0usize];
    let mut scored: Vec<(usize, usize)> = sentences
        .iter()
        .enumerate()
        .skip(1)
        .map(|(i, s)| (i, s.split_whitespace().count() * 8 + s.len()))
        .collect();
    scored.sort_by(|a, b| b.1.cmp(&a.1));
    for (idx, _) in scored.into_iter().take(2) {
        chosen.push(idx);
    }
    chosen.sort_unstable();
    chosen
        .into_iter()
        .map(|i| format!("• {}", sentences[i]))
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn summarize_text_bg<F>(api_key: String, text: String, cb: F)
where
    F: FnOnce(String, String) + Send + 'static,
{
    std::thread::spawn(move || {
        let clean = text.trim();
        if clean.is_empty() {
            cb(String::new(), String::new());
            return;
        }
        if !api_key.trim().is_empty() {
            if let Ok(ans) = call_gemini_sync(&api_key, Some(SUMMARIZE_PROMPT), &[], clean) {
                cb(ans, "Summarized by Gemini".into());
                return;
            }
        }
        cb(summarize_offline_extractive(clean), "Instant offline summary".into());
    });
}

#[cfg(test)]
mod tests {
    use super::{language_name, summarize_offline_extractive, TRANSLATE_LANGUAGES};

    #[test]
    fn translate_languages_list_matches_supported_set() {
        assert_eq!(TRANSLATE_LANGUAGES.len(), 27);
        assert_eq!(language_name("auto"), "Detect language");
        assert_eq!(language_name("jv"), "Javanese");
        assert_eq!(language_name("su"), "Sundanese");
        assert_eq!(language_name("zh"), "Chinese (Simplified)");
    }

    #[test]
    fn offline_extractive_summarizer_formats_bullets() {
        let src = "Intip is a lightweight Windows notch companion. \
                   Today we fixed scroll responsiveness and drop feedback. \
                   All productivity tools remain free without paywalls. \
                   Multi-monitor DPI scaling aligns crisp pixels on launch.";
        let out = summarize_offline_extractive(src);
        let bullets: Vec<&str> = out.lines().collect();
        assert_eq!(bullets.len(), 3);
        assert!(bullets.iter().all(|b| b.starts_with("• ")));
        assert!(bullets[0].contains("Intip is a lightweight Windows notch companion"));
    }
}
