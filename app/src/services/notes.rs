#![allow(dead_code)]

use crate::json_mini::JsonValue;
use crate::model::NoteItem;
use crate::services::to_wide_null;
use crate::time_util::LocalDateTime;
use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int, c_void};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use windows::core::{PCSTR, PCWSTR};
use windows::Win32::Foundation::{FreeLibrary, HMODULE};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::System::Registry::{RegCloseKey, RegOpenKeyExW, HKEY_CLASSES_ROOT, KEY_QUERY_VALUE};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOW;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const SQLITE_OK: c_int = 0;
const SQLITE_ROW: c_int = 100;
const SQLITE_DONE: c_int = 101;
const SQLITE_OPEN_READONLY: c_int = 0x0000_0001;
const SQLITE_OPEN_READWRITE: c_int = 0x0000_0002;
const SQLITE_TRANSIENT: isize = -1;

pub const NOTE_COLORS: &[(&str, (u8, u8, u8))] = &[
    ("Yellow", (250, 204, 21)),
    ("Green", (74, 222, 128)),
    ("Blue", (96, 165, 250)),
    ("Pink", (244, 114, 182)),
    ("Purple", (192, 132, 252)),
    ("Charcoal", (148, 163, 184)),
];

static NEXT_ID_SEQ: AtomicU64 = AtomicU64::new(1);

pub fn note_color_rgb(name: &str) -> (u8, u8, u8) {
    let norm = normalize_note_color(name);
    NOTE_COLORS
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(norm))
        .map(|(_, rgb)| *rgb)
        .unwrap_or((250, 204, 21))
}

pub fn normalize_note_color(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "green" => "Green",
        "blue" => "Blue",
        "pink" | "rose" => "Pink",
        "purple" | "violet" => "Purple",
        "charcoal" | "gray" | "grey" | "white" => "Charcoal",
        _ => "Yellow",
    }
}

pub fn make_local_note_id() -> String {
    let seq = NEXT_ID_SEQ.fetch_add(1, Ordering::Relaxed);
    let ts = current_unix_secs().max(0) as u64;
    format!("note-{ts:x}-{seq:04x}")
}

pub fn current_unix_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn sticky_notes_db_path() -> Option<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA")?;
    let p = PathBuf::from(local)
        .join("Packages")
        .join("Microsoft.MicrosoftStickyNotes_8wekyb3d8bbwe")
        .join("LocalState")
        .join("plum.sqlite");
    p.exists().then_some(p)
}

fn has_onenote_com() -> bool {
    for sub in ["OneNote.Application", "OneNote.Application.15"] {
        let w = to_wide_null(sub);
        unsafe {
            let mut hkey = windows::Win32::System::Registry::HKEY::default();
            if RegOpenKeyExW(HKEY_CLASSES_ROOT, PCWSTR(w.as_ptr()), 0, KEY_QUERY_VALUE, &mut hkey).is_ok() {
                let _ = RegCloseKey(hkey);
                return true;
            }
        }
    }
    false
}

/// Resolves the active notes provider from user preference and installed Microsoft apps.
pub fn detect_microsoft_notes_provider(pref: &str) -> &'static str {
    match pref.trim().to_ascii_lowercase().as_str() {
        "local" => "Local",
        "stickynotes" | "sticky" => {
            if sticky_notes_db_path().is_some() { "StickyNotes" } else { "Local" }
        }
        "onenote" => {
            if has_onenote_com() { "OneNote" } else { "Local" }
        }
        _ => {
            if sticky_notes_db_path().is_some() {
                "StickyNotes"
            } else if has_onenote_com() {
                "OneNote"
            } else {
                "Local"
            }
        }
    }
}

pub fn provider_display_name(provider: &str) -> &'static str {
    match provider {
        "OneNote" => "OneNote",
        "StickyNotes" => "Sticky Notes",
        _ => "Local Notes",
    }
}

/// Strips Microsoft Sticky Notes `\id=<uuid> ` line prefixes into `(title, body)`.
pub fn strip_sticky_notes_markup(raw: &str) -> (String, String) {
    let mut lines: Vec<String> = Vec::new();
    for line in raw.replace("\r\n", "\n").lines() {
        let clean = if let Some(rest) = line.strip_prefix("\\id=") {
            match rest.find(' ') {
                Some(idx) => rest[idx + 1..].to_string(),
                None => String::new(),
            }
        } else {
            line.to_string()
        };
        lines.push(clean);
    }
    while lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    let first_non_empty = lines.iter().position(|l| !l.trim().is_empty());
    match first_non_empty {
        Some(idx) => {
            let title = lines[idx].trim().to_string();
            let body = lines[idx + 1..].join("\n").trim().to_string();
            (title, body)
        }
        None => (String::new(), String::new()),
    }
}

/// Formats title + body into Microsoft Sticky Notes `\id=<uuid> ` storage lines.
pub fn format_sticky_notes_markup(title: &str, body: &str) -> String {
    let mut all_lines = Vec::new();
    if !title.trim().is_empty() {
        all_lines.push(title.trim().to_string());
    }
    for l in body.replace("\r\n", "\n").lines() {
        all_lines.push(l.to_string());
    }
    if all_lines.is_empty() {
        all_lines.push(String::new());
    }
    let seed = current_unix_secs().max(1) as u64;
    all_lines
        .into_iter()
        .enumerate()
        .map(|(i, text)| {
            let seq = NEXT_ID_SEQ.fetch_add(1, Ordering::Relaxed);
            format!(
                "\\id={:08x}-{:04x}-4000-8000-{:012x} {}",
                (seed as u32).wrapping_add(i as u32),
                (seq & 0xFFFF) as u16,
                seq.wrapping_mul(0x9E37_79B9_7F4A_7C15) & 0xFFFF_FFFF_FFFF,
                text
            )
        })
        .collect::<Vec<_>>()
        .join("\r\n")
}

// --- Windows built-in winsqlite3.dll dynamic FFI ---

type FnOpenV2 = unsafe extern "C" fn(*const c_char, *mut *mut c_void, c_int, *const c_char) -> c_int;
type FnCloseV2 = unsafe extern "C" fn(*mut c_void) -> c_int;
type FnBusyTimeout = unsafe extern "C" fn(*mut c_void, c_int) -> c_int;
type FnPrepareV2 = unsafe extern "C" fn(*mut c_void, *const c_char, c_int, *mut *mut c_void, *mut *const c_char) -> c_int;
type FnStep = unsafe extern "C" fn(*mut c_void) -> c_int;
type FnColText = unsafe extern "C" fn(*mut c_void, c_int) -> *const u8;
type FnColBytes = unsafe extern "C" fn(*mut c_void, c_int) -> c_int;
type FnColInt64 = unsafe extern "C" fn(*mut c_void, c_int) -> i64;
type FnBindText = unsafe extern "C" fn(*mut c_void, c_int, *const c_char, c_int, isize) -> c_int;
type FnBindInt64 = unsafe extern "C" fn(*mut c_void, c_int, i64) -> c_int;
type FnFinalize = unsafe extern "C" fn(*mut c_void) -> c_int;
type FnErrmsg = unsafe extern "C" fn(*mut c_void) -> *const c_char;

struct WinSqliteApi {
    module: HMODULE,
    open_v2: FnOpenV2,
    close_v2: FnCloseV2,
    busy_timeout: FnBusyTimeout,
    prepare_v2: FnPrepareV2,
    step: FnStep,
    col_text: FnColText,
    col_bytes: FnColBytes,
    col_int64: FnColInt64,
    bind_text: FnBindText,
    bind_int64: FnBindInt64,
    finalize: FnFinalize,
    errmsg: FnErrmsg,
}

impl Drop for WinSqliteApi {
    fn drop(&mut self) {
        if !self.module.0.is_null() {
            unsafe { let _ = FreeLibrary(self.module); }
        }
    }
}

unsafe fn load_sym<T>(module: HMODULE, name: &[u8]) -> Result<T, String> {
    let proc = GetProcAddress(module, PCSTR(name.as_ptr()))
        .ok_or_else(|| format!("winsqlite3 missing symbol {}", String::from_utf8_lossy(name)))?;
    Ok(std::mem::transmute_copy::<_, T>(&proc))
}

impl WinSqliteApi {
    fn load() -> Result<Self, String> {
        let dll_w = to_wide_null("winsqlite3.dll");
        let module = unsafe { LoadLibraryW(PCWSTR(dll_w.as_ptr())) }
            .map_err(|e| format!("LoadLibraryW(winsqlite3.dll) failed: {e}"))?;
        unsafe {
            Ok(Self {
                module,
                open_v2: load_sym(module, b"sqlite3_open_v2\0")?,
                close_v2: load_sym(module, b"sqlite3_close_v2\0")?,
                busy_timeout: load_sym(module, b"sqlite3_busy_timeout\0")?,
                prepare_v2: load_sym(module, b"sqlite3_prepare_v2\0")?,
                step: load_sym(module, b"sqlite3_step\0")?,
                col_text: load_sym(module, b"sqlite3_column_text\0")?,
                col_bytes: load_sym(module, b"sqlite3_column_bytes\0")?,
                col_int64: load_sym(module, b"sqlite3_column_int64\0")?,
                bind_text: load_sym(module, b"sqlite3_bind_text\0")?,
                bind_int64: load_sym(module, b"sqlite3_bind_int64\0")?,
                finalize: load_sym(module, b"sqlite3_finalize\0")?,
                errmsg: load_sym(module, b"sqlite3_errmsg\0")?,
            })
        }
    }

    fn last_error(&self, db: *mut c_void) -> String {
        if db.is_null() {
            return "sqlite handle null".into();
        }
        unsafe {
            let p = (self.errmsg)(db);
            if p.is_null() {
                "sqlite error".into()
            } else {
                CStr::from_ptr(p).to_string_lossy().into_owned()
            }
        }
    }
}

struct SqliteDb<'a> {
    api: &'a WinSqliteApi,
    db: *mut c_void,
}

impl<'a> SqliteDb<'a> {
    fn open(api: &'a WinSqliteApi, path: &Path, flags: c_int, timeout_ms: c_int) -> Result<Self, String> {
        let path_c = CString::new(path.to_string_lossy().as_bytes())
            .map_err(|_| "Invalid SQLite path".to_string())?;
        let mut db = std::ptr::null_mut();
        let rc = unsafe { (api.open_v2)(path_c.as_ptr(), &mut db, flags, std::ptr::null()) };
        if rc != SQLITE_OK || db.is_null() {
            let err = api.last_error(db);
            if !db.is_null() {
                unsafe { (api.close_v2)(db); }
            }
            return Err(format!("sqlite3_open_v2({rc}): {err}"));
        }
        unsafe { (api.busy_timeout)(db, timeout_ms); }
        Ok(Self { api, db })
    }

    fn prepare(&self, sql: &str) -> Result<SqliteStmt<'a>, String> {
        let sql_c = CString::new(sql).map_err(|_| "Interior NUL in SQL".to_string())?;
        let mut stmt = std::ptr::null_mut();
        let rc = unsafe { (self.api.prepare_v2)(self.db, sql_c.as_ptr(), -1, &mut stmt, std::ptr::null_mut()) };
        if rc != SQLITE_OK || stmt.is_null() {
            return Err(format!("sqlite3_prepare_v2({rc}): {}", self.api.last_error(self.db)));
        }
        Ok(SqliteStmt { api: self.api, db: self.db, stmt })
    }
}

impl Drop for SqliteDb<'_> {
    fn drop(&mut self) {
        if !self.db.is_null() {
            unsafe { (self.api.close_v2)(self.db); }
        }
    }
}

struct SqliteStmt<'a> {
    api: &'a WinSqliteApi,
    db: *mut c_void,
    stmt: *mut c_void,
}

impl SqliteStmt<'_> {
    fn bind_text(&self, idx: c_int, val: &str) -> Result<(), String> {
        let bytes = val.as_bytes();
        let ptr = if bytes.is_empty() { b"".as_ptr() as *const c_char } else { bytes.as_ptr() as *const c_char };
        let rc = unsafe { (self.api.bind_text)(self.stmt, idx, ptr, bytes.len() as c_int, SQLITE_TRANSIENT) };
        if rc != SQLITE_OK {
            return Err(format!("sqlite3_bind_text({rc}): {}", self.api.last_error(self.db)));
        }
        Ok(())
    }

    fn bind_int64(&self, idx: c_int, val: i64) -> Result<(), String> {
        let rc = unsafe { (self.api.bind_int64)(self.stmt, idx, val) };
        if rc != SQLITE_OK {
            return Err(format!("sqlite3_bind_int64({rc}): {}", self.api.last_error(self.db)));
        }
        Ok(())
    }

    fn step(&self) -> Result<bool, String> {
        let rc = unsafe { (self.api.step)(self.stmt) };
        match rc {
            SQLITE_ROW => Ok(true),
            SQLITE_DONE => Ok(false),
            _ => Err(format!("sqlite3_step({rc}): {}", self.api.last_error(self.db))),
        }
    }

    fn col_str(&self, col: c_int) -> String {
        unsafe {
            let ptr = (self.api.col_text)(self.stmt, col);
            let len = (self.api.col_bytes)(self.stmt, col).max(0) as usize;
            if ptr.is_null() || len == 0 {
                return String::new();
            }
            let slice = std::slice::from_raw_parts(ptr, len);
            String::from_utf8_lossy(slice).into_owned()
        }
    }

    fn col_i64(&self, col: c_int) -> i64 {
        unsafe { (self.api.col_int64)(self.stmt, col) }
    }
}

impl Drop for SqliteStmt<'_> {
    fn drop(&mut self) {
        if !self.stmt.is_null() {
            unsafe { (self.api.finalize)(self.stmt); }
        }
    }
}

fn normalize_sticky_timestamp(raw: i64) -> i64 {
    if raw > 100_000_000_000_000_000 {
        // Windows 100ns FILETIME since 1601-01-01 -> Unix seconds
        (raw / 10_000_000) - 11_644_473_600
    } else if raw > 10_000_000_000 {
        raw / 1000
    } else {
        raw
    }
}

fn to_sticky_filetime_now() -> i64 {
    (current_unix_secs() + 11_644_473_600) * 10_000_000
}

pub fn read_sticky_notes_from_db(db_path: &Path) -> Result<Vec<NoteItem>, String> {
    let api = WinSqliteApi::load()?;
    let db = SqliteDb::open(&api, db_path, SQLITE_OPEN_READONLY, 1500)?;
    let stmt = db.prepare(
        "SELECT Id, COALESCE(Text,''), COALESCE(Theme,'Yellow'), COALESCE(UpdatedAt,0) \
         FROM Note WHERE DeletedAt IS NULL ORDER BY UpdatedAt DESC LIMIT 50",
    )?;
    let mut notes = Vec::new();
    while stmt.step()? {
        let ext_id = stmt.col_str(0);
        let raw_text = stmt.col_str(1);
        let theme = normalize_note_color(&stmt.col_str(2)).to_string();
        let ts = normalize_sticky_timestamp(stmt.col_i64(3));
        let (title, body) = strip_sticky_notes_markup(&raw_text);
        let now = LocalDateTime::now();
        notes.push(NoteItem {
            id: if ext_id.is_empty() { make_local_note_id() } else { ext_id.clone() },
            title: if title.is_empty() { "Untitled Note".into() } else { title },
            body,
            color: theme,
            is_pinned: false,
            source: "StickyNotes".into(),
            external_id: ext_id,
            updated_label: now.format_hhmm(),
            updated_ts: ts,
        });
    }
    Ok(notes)
}

pub fn upsert_sticky_note_in_db(db_path: &Path, note: &NoteItem) -> Result<String, String> {
    let api = WinSqliteApi::load()?;
    let db = SqliteDb::open(&api, db_path, SQLITE_OPEN_READWRITE, 2000)?;
    let formatted = format_sticky_notes_markup(&note.title, &note.body);
    let theme = normalize_note_color(&note.color);
    let ft_now = to_sticky_filetime_now();

    if !note.external_id.trim().is_empty() {
        let upd = db.prepare(
            "UPDATE Note SET Text = ?, Theme = ?, UpdatedAt = ?, DeletedAt = NULL WHERE Id = ?",
        )?;
        upd.bind_text(1, &formatted)?;
        upd.bind_text(2, theme)?;
        upd.bind_int64(3, ft_now)?;
        upd.bind_text(4, &note.external_id)?;
        upd.step()?;
        return Ok(note.external_id.clone());
    }

    let seq = NEXT_ID_SEQ.fetch_add(1, Ordering::Relaxed);
    let new_id = format!(
        "intip-{:08x}-{:04x}-4000-8000-{:012x}",
        (current_unix_secs().max(1) as u32),
        (seq & 0xFFFF) as u16,
        seq.wrapping_mul(0x9E37_79B9_7F4A_7C15) & 0xFFFF_FFFF_FFFF
    );
    let ins = db.prepare(
        "INSERT INTO Note (Id, Text, Theme, IsOpen, CreatedAt, UpdatedAt) VALUES (?, ?, ?, 1, ?, ?)",
    )?;
    ins.bind_text(1, &new_id)?;
    ins.bind_text(2, &formatted)?;
    ins.bind_text(3, theme)?;
    ins.bind_int64(4, ft_now)?;
    ins.bind_int64(5, ft_now)?;
    ins.step()?;
    Ok(new_id)
}

pub fn delete_sticky_note_in_db(db_path: &Path, ext_id: &str) -> Result<(), String> {
    if ext_id.trim().is_empty() {
        return Ok(());
    }
    let api = WinSqliteApi::load()?;
    let db = SqliteDb::open(&api, db_path, SQLITE_OPEN_READWRITE, 2000)?;
    let stmt = db.prepare("UPDATE Note SET DeletedAt = ? WHERE Id = ?")?;
    stmt.bind_int64(1, to_sticky_filetime_now())?;
    stmt.bind_text(2, ext_id)?;
    stmt.step()?;
    Ok(())
}

// --- Microsoft OneNote COM (OneNote.Application) helpers ---

pub fn encode_b64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(((bytes.len() + 2) / 3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3F) as usize] as char);
        out.push(if chunk.len() > 1 { TABLE[((n >> 6) & 0x3F) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[(n & 0x3F) as usize] as char } else { '=' });
    }
    out
}

fn decode_xml_entities(s: &str) -> String {
    let mut no_tags = String::with_capacity(s.len());
    let mut in_tag = false;
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '<' {
            in_tag = true;
            continue;
        }
        if in_tag {
            if c == '>' {
                in_tag = false;
            }
            continue;
        }
        no_tags.push(c);
    }
    no_tags
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
}

fn escape_xml_text(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn unwrap_cdata_blocks(s: &str) -> String {
    if !s.contains("<![CDATA[") {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(st) = rest.find("<![CDATA[") {
        out.push_str(&rest[..st]);
        let after = &rest[st + "<![CDATA[".len()..];
        if let Some(en) = after.find("]]>") {
            out.push_str(&after[..en]);
            rest = &after[en + "]]>".len()..];
        } else {
            out.push_str(after);
            rest = "";
            break;
        }
    }
    out.push_str(rest);
    out
}

fn extract_tag_texts(slice: &str, open_tag: &str, close_tag: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = slice;
    while let Some(start) = rest.find(open_tag) {
        let after = &rest[start + open_tag.len()..];
        let Some(gt) = after.find('>') else { break };
        let content_start = &after[gt + 1..];
        let Some(end) = content_start.find(close_tag) else { break };
        let unwrapped = unwrap_cdata_blocks(&content_start[..end]);
        let clean = decode_xml_entities(&unwrapped).trim().to_string();
        if !clean.is_empty() {
            out.push(clean);
        }
        rest = &content_start[end + close_tag.len()..];
    }
    out
}

/// Extracts `(title, body)` from a OneNote 2013 page XML document.
pub fn parse_onenote_page_xml(page_xml: &str) -> (String, String) {
    let title = if let (Some(ts), Some(te)) = (page_xml.find("<one:Title"), page_xml.find("</one:Title>")) {
        extract_tag_texts(&page_xml[ts..te], "<one:T", "</one:T>").join(" ")
    } else {
        String::new()
    };

    let body_src = if let Some(te) = page_xml.find("</one:Title>") {
        &page_xml[te + "</one:Title>".len()..]
    } else {
        page_xml
    };
    let lines = extract_tag_texts(body_src, "<one:T", "</one:T>");
    (title.trim().to_string(), lines.join("\n").trim().to_string())
}

/// Builds OneNote 2013 `UpdatePageContent` XML with safe HTML-escaped CDATA payloads.
pub fn build_onenote_page_xml(page_id: &str, title: &str, body: &str) -> String {
    let title_clean = if title.trim().is_empty() { "Intip Note" } else { title.trim() };
    let mut oes = String::new();
    let normalized = body.replace("\r\n", "\n");
    let lines: Vec<&str> = if normalized.trim().is_empty() {
        vec![""]
    } else {
        normalized.lines().collect()
    };
    for line in lines {
        oes.push_str(&format!(
            "<one:OE><one:T><![CDATA[{}]]></one:T></one:OE>",
            escape_xml_text(line)
        ));
    }
    format!(
        "<?xml version=\"1.0\"?>\
        <one:Page xmlns:one=\"http://schemas.microsoft.com/office/onenote/2013/onenote\" ID=\"{page_id}\">\
          <one:Title><one:OE><one:T><![CDATA[{title_cdata}]]></one:T></one:OE></one:Title>\
          <one:Outline><one:OEChildren>{oes}</one:OEChildren></one:Outline>\
        </one:Page>",
        page_id = page_id.replace('"', ""),
        title_cdata = escape_xml_text(title_clean),
        oes = oes,
    )
}

fn run_hidden_powershell(script: &str, envs: &[(&str, &str)]) -> Result<String, String> {
    let enc_cmd = encode_utf16le_base64(script);
    let mut cmd = Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-NonInteractive", "-EncodedCommand", &enc_cmd])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW);
    for (k, v) in envs {
        cmd.env(k, v);
    }
    let out = cmd.output().map_err(|e| format!("powershell spawn failed: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if err.is_empty() { format!("powershell exit {}", out.status) } else { err });
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn encode_utf16le_base64(s: &str) -> String {
    let mut bytes = Vec::with_capacity(s.len() * 2);
    for u in s.encode_utf16() {
        bytes.extend_from_slice(&u.to_le_bytes());
    }
    encode_b64(&bytes)
}

fn connect_onenote_ps_preamble() -> &'static str {
    r#"
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
try {
    $on = New-Object -ComObject OneNote.Application
} catch {
    $on = New-Object -ComObject OneNote.Application.15
}
"#
}

pub fn sync_onenote_notes() -> Result<Vec<NoteItem>, String> {
    let script = format!(
        r#"{}
$xml = ''
$on.GetHierarchy('', 4, [ref]$xml)
$doc = [xml]$xml
$ns = New-Object System.Xml.XmlNamespaceManager($doc.NameTable)
$ns.AddNamespace('one', 'http://schemas.microsoft.com/office/onenote/2013/onenote')
$pages = $doc.SelectNodes('//one:Page', $ns)
$items = New-Object System.Collections.ArrayList
$count = 0
foreach ($p in $pages) {{
    if ($count -ge 25) {{ break }}
    $count++
    $pid = [string]$p.ID
    $pxml = ''
    try {{ $on.GetPageContent($pid, [ref]$pxml, 0) }} catch {{ continue }}
    $pdoc = [xml]$pxml
    $pns = New-Object System.Xml.XmlNamespaceManager($pdoc.NameTable)
    $pns.AddNamespace('one', 'http://schemas.microsoft.com/office/onenote/2013/onenote')
    $titleNodes = $pdoc.SelectNodes('//one:Title//one:T', $pns)
    $title = ($titleNodes | ForEach-Object {{ $_.'#text' + $_.'#cdata-section' }}) -join ' '
    if ([string]::IsNullOrWhiteSpace($title)) {{ $title = [string]$p.name }}
    $bodyNodes = $pdoc.SelectNodes('//one:Outline//one:T', $pns)
    $bodyLines = foreach ($bn in $bodyNodes) {{
        $raw = $bn.'#text' + $bn.'#cdata-section'
        [System.Text.RegularExpressions.Regex]::Replace([string]$raw, '<[^>]+>', '')
    }}
    $body = ($bodyLines -join "`n").Trim()
    $ts = 0
    $lbl = ''
    try {{
        $dt = [DateTimeOffset]::Parse([string]$p.lastModifiedTime).ToLocalTime()
        $ts = [int64]$dt.ToUnixTimeSeconds()
        $lbl = $dt.ToString('HH:mm')
    }} catch {{}}
    [void]$items.Add(@{{
        id = $pid
        title = $title.Trim()
        body = $body
        updated_ts = $ts
        updated_label = $lbl
    }})
}}
ConvertTo-Json -InputObject $items -Compress
"#,
        connect_onenote_ps_preamble()
    );
    let stdout = run_hidden_powershell(&script, &[])?;
    if stdout.is_empty() || stdout == "null" {
        return Ok(Vec::new());
    }
    let val = JsonValue::parse(&stdout).ok_or_else(|| "Failed to parse OneNote JSON".to_string())?;
    let arr = val.as_array().ok_or_else(|| "Unexpected OneNote JSON shape".to_string())?;
    let mut out = Vec::new();
    for item in arr {
        let ext_id = item.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
        if ext_id.is_empty() {
            continue;
        }
        let title = item.get("title").and_then(|v| v.as_str()).unwrap_or("Untitled Page").trim().to_string();
        let body = item.get("body").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let updated_ts = item.get("updated_ts").and_then(|v| v.as_i64()).unwrap_or(0);
        let updated_label = item.get("updated_label").and_then(|v| v.as_str()).unwrap_or("").to_string();
        out.push(NoteItem {
            id: ext_id.clone(),
            title: if title.is_empty() { "Untitled Page".into() } else { title },
            body,
            color: "Purple".into(),
            is_pinned: false,
            source: "OneNote".into(),
            external_id: ext_id,
            updated_label,
            updated_ts,
        });
    }
    Ok(out)
}

pub fn upsert_onenote_note(note: &NoteItem) -> Result<String, String> {
    let xml_template = build_onenote_page_xml("__INTIP_PAGE_ID__", &note.title, &note.body);
    let xml_b64 = encode_b64(xml_template.as_bytes());
    let script = format!(
        r#"{}
$pageId = [string]$env:INTIP_NOTE_ID
if ([string]::IsNullOrWhiteSpace($pageId)) {{
    $hxml = ''
    $on.GetHierarchy('', 4, [ref]$hxml)
    $doc = [xml]$hxml
    $ns = New-Object System.Xml.XmlNamespaceManager($doc.NameTable)
    $ns.AddNamespace('one', 'http://schemas.microsoft.com/office/onenote/2013/onenote')
    $sec = $doc.SelectSingleNode("//one:Section[@name='Quick Notes']", $ns)
    if ($null -eq $sec) {{ $sec = $doc.SelectSingleNode('//one:Section', $ns) }}
    if ($null -eq $sec) {{ throw 'No OneNote section available' }}
    $newId = ''
    $on.CreateNewPage($sec.ID, [ref]$newId, 0)
    $pageId = $newId
}}
$tpl = [System.Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($env:INTIP_NOTE_XML_B64))
$finalXml = $tpl.Replace('__INTIP_PAGE_ID__', $pageId)
$on.UpdatePageContent($finalXml, [DateTime]::MinValue, 0)
Write-Output $pageId
"#,
        connect_onenote_ps_preamble()
    );
    let ext = run_hidden_powershell(
        &script,
        &[("INTIP_NOTE_ID", &note.external_id), ("INTIP_NOTE_XML_B64", &xml_b64)],
    )?;
    Ok(ext.lines().last().unwrap_or("").trim().to_string())
}

pub fn delete_onenote_note(ext_id: &str) -> Result<(), String> {
    if ext_id.trim().is_empty() {
        return Ok(());
    }
    let script = format!(
        r#"{}
$on.DeleteHierarchy($env:INTIP_NOTE_ID, [DateTime]::MinValue, $false)
"#,
        connect_onenote_ps_preamble()
    );
    let _ = run_hidden_powershell(&script, &[("INTIP_NOTE_ID", ext_id)])?;
    Ok(())
}

pub fn open_note_in_microsoft_app(provider: &str, external_id: &str) {
    let prov = provider.to_string();
    let ext = external_id.to_string();
    std::thread::spawn(move || {
        let target_uri = if prov == "OneNote" && !ext.trim().is_empty() {
            let script = format!(
                r#"{}
$uri = ''
$on.GetHyperlinkToObject($env:INTIP_NOTE_ID, '', [ref]$uri)
Write-Output $uri
"#,
                connect_onenote_ps_preamble()
            );
            run_hidden_powershell(&script, &[("INTIP_NOTE_ID", &ext)])
                .ok()
                .filter(|u| !u.trim().is_empty())
                .unwrap_or_else(|| "onenote:".into())
        } else if prov == "OneNote" {
            "onenote:".into()
        } else {
            "ms-stickynotes:".into()
        };
        let op = to_wide_null("open");
        let uri_w = to_wide_null(&target_uri);
        unsafe {
            ShellExecuteW(None, PCWSTR(op.as_ptr()), PCWSTR(uri_w.as_ptr()), None, None, SW_SHOW);
        }
    });
}

/// Losslessly merges remote Microsoft notes into local state while preserving pins, colors, and local notes.
pub fn merge_synced_notes(existing: &mut Vec<NoteItem>, remote: Vec<NoteItem>, provider: &str) {
    let mut local_only = Vec::new();
    let mut old_by_ext = std::collections::HashMap::<String, NoteItem>::new();
    for item in existing.drain(..) {
        if !item.external_id.is_empty() && item.source == provider {
            old_by_ext.insert(item.external_id.clone(), item);
        } else {
            local_only.push(item);
        }
    }
    let mut merged = Vec::new();
    for mut r in remote {
        if let Some(prev) = old_by_ext.get(&r.external_id) {
            r.id = prev.id.clone();
            r.is_pinned = prev.is_pinned;
            if provider == "OneNote" {
                r.color = prev.color.clone();
            }
        }
        merged.push(r);
    }
    merged.extend(local_only);
    merged.sort_by(|a, b| {
        b.is_pinned
            .cmp(&a.is_pinned)
            .then_with(|| b.updated_ts.cmp(&a.updated_ts))
    });
    *existing = merged;
}

pub fn sync_notes_bg<F>(pref: String, callback: F)
where
    F: FnOnce(Result<(&'static str, Vec<NoteItem>), String>) + Send + 'static,
{
    std::thread::spawn(move || {
        let active = detect_microsoft_notes_provider(&pref);
        let res = match active {
            "StickyNotes" => match sticky_notes_db_path() {
                Some(p) => read_sticky_notes_from_db(&p).map(|v| ("StickyNotes", v)),
                None => Ok(("Local", Vec::new())),
            },
            "OneNote" => sync_onenote_notes().map(|v| ("OneNote", v)),
            _ => Ok(("Local", Vec::new())),
        };
        callback(res);
    });
}

pub fn push_note_bg<F>(pref: String, note: NoteItem, callback: F)
where
    F: FnOnce(String, Result<(String, String), String>) + Send + 'static,
{
    std::thread::spawn(move || {
        let local_id = note.id.clone();
        let target = if !note.external_id.is_empty() && (note.source == "StickyNotes" || note.source == "OneNote") {
            if note.source == "StickyNotes" { "StickyNotes" } else { "OneNote" }
        } else {
            detect_microsoft_notes_provider(&pref)
        };
        let res = match target {
            "StickyNotes" => match sticky_notes_db_path() {
                Some(p) => upsert_sticky_note_in_db(&p, &note).map(|ext| ("StickyNotes".into(), ext)),
                None => Ok(("Local".into(), note.external_id)),
            },
            "OneNote" => upsert_onenote_note(&note).map(|ext| ("OneNote".into(), ext)),
            _ => Ok(("Local".into(), note.external_id)),
        };
        callback(local_id, res);
    });
}

pub fn delete_note_bg(source: String, external_id: String) {
    if external_id.trim().is_empty() {
        return;
    }
    std::thread::spawn(move || match source.as_str() {
        "StickyNotes" => {
            if let Some(p) = sticky_notes_db_path() {
                let _ = delete_sticky_note_in_db(&p, &external_id);
            }
        }
        "OneNote" => {
            let _ = delete_onenote_note(&external_id);
        }
        _ => {}
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sticky_notes_markup_strips_and_round_trips() {
        let raw = "\\id=0123-abcd Sprint Plan\r\n\\id=4567-ef89 Ship Notes UI\r\n\\id=9999-0001 Test winsqlite3";
        let (title, body) = strip_sticky_notes_markup(raw);
        assert_eq!(title, "Sprint Plan");
        assert_eq!(body, "Ship Notes UI\nTest winsqlite3");

        let formatted = format_sticky_notes_markup(&title, &body);
        assert!(formatted.contains("\\id="));
        let (rt_title, rt_body) = strip_sticky_notes_markup(&formatted);
        assert_eq!(rt_title, title);
        assert_eq!(rt_body, body);
    }

    #[test]
    fn onenote_xml_escapes_and_parses_round_trip() {
        let xml = build_onenote_page_xml(
            "{ABC-123}",
            "Q4 <Roadmap> & Goals",
            "First & second line\nClose ]]>",
        );
        assert!(xml.contains("ID=\"{ABC-123}\""));
        let (t, b) = parse_onenote_page_xml(&xml);
        assert_eq!(t, "Q4 <Roadmap> & Goals");
        assert_eq!(b, "First & second line\nClose ]]>");
    }

    #[test]
    fn winsqlite3_crud_round_trip_on_temp_sticky_db() {
        let tmp = std::env::temp_dir().join(format!(
            "intip_notes_test_{}_{}.sqlite",
            std::process::id(),
            current_unix_secs()
        ));
        let _ = std::fs::remove_file(&tmp);
        {
            let api = WinSqliteApi::load().expect("winsqlite3.dll loaded");
            let db = SqliteDb::open(&api, &tmp, SQLITE_OPEN_READWRITE | 0x0000_0004, 1500)
                .expect("create temp sqlite");
            let ddl = db
                .prepare(
                    "CREATE TABLE Note (Id TEXT PRIMARY KEY, Text TEXT, Theme TEXT, \
                     IsOpen INTEGER, CreatedAt INTEGER, UpdatedAt INTEGER, DeletedAt INTEGER)",
                )
                .expect("prepare ddl");
            ddl.step().expect("create table");
        }

        let item = NoteItem {
            id: "local-1".into(),
            title: "Meeting Prep".into(),
            body: "Bring notebook & slides".into(),
            color: "Green".into(),
            is_pinned: true,
            source: "StickyNotes".into(),
            external_id: String::new(),
            updated_label: "17:20".into(),
            updated_ts: 100,
        };
        let ext_id = upsert_sticky_note_in_db(&tmp, &item).expect("insert note");
        assert!(!ext_id.is_empty());

        let rows = read_sticky_notes_from_db(&tmp).expect("read inserted");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].title, "Meeting Prep");
        assert_eq!(rows[0].body, "Bring notebook & slides");
        assert_eq!(rows[0].color, "Green");
        assert_eq!(rows[0].external_id, ext_id);

        let updated = NoteItem {
            title: "Meeting Prep v2".into(),
            color: "Blue".into(),
            external_id: ext_id.clone(),
            ..item
        };
        upsert_sticky_note_in_db(&tmp, &updated).expect("update note");
        let rows2 = read_sticky_notes_from_db(&tmp).expect("read updated");
        assert_eq!(rows2[0].title, "Meeting Prep v2");
        assert_eq!(rows2[0].color, "Blue");

        delete_sticky_note_in_db(&tmp, &ext_id).expect("soft delete");
        let rows3 = read_sticky_notes_from_db(&tmp).expect("read after delete");
        assert!(rows3.is_empty());

        let _ = std::fs::remove_file(&tmp);
    }

    #[test]
    fn merge_synced_notes_preserves_pins_and_local_notes() {
        let mut state_notes = vec![
            NoteItem {
                id: "local-pinned".into(),
                title: "Remote Note".into(),
                body: "Old body".into(),
                color: "Blue".into(),
                is_pinned: true,
                source: "OneNote".into(),
                external_id: "pg-1".into(),
                updated_label: "10:00".into(),
                updated_ts: 50,
            },
            NoteItem {
                id: "local-unsynced".into(),
                title: "Scratchpad".into(),
                body: "Local draft".into(),
                color: "Yellow".into(),
                is_pinned: false,
                source: "Local".into(),
                external_id: String::new(),
                updated_label: "11:00".into(),
                updated_ts: 80,
            },
        ];
        let remote = vec![NoteItem {
            id: "pg-1".into(),
            title: "Remote Note Updated".into(),
            body: "New body".into(),
            color: "Purple".into(),
            is_pinned: false,
            source: "OneNote".into(),
            external_id: "pg-1".into(),
            updated_label: "12:00".into(),
            updated_ts: 90,
        }];
        merge_synced_notes(&mut state_notes, remote, "OneNote");
        assert_eq!(state_notes.len(), 2);
        assert_eq!(state_notes[0].title, "Remote Note Updated");
        assert!(state_notes[0].is_pinned, "Pinned state preserved on sync");
        assert_eq!(state_notes[0].color, "Blue", "Local OneNote accent preserved");
        assert_eq!(state_notes[1].title, "Scratchpad", "Local note retained");
    }
}
