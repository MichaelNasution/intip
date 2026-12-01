use chrono::Local;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageMeta {
    pub id: &'static str,
    pub title: &'static str,
    pub glyph: &'static str, // Segoe Fluent Icons / MDL2 glyph (no color emoji!)
    pub description: &'static str,
}

pub const ALL_PAGES: &[PageMeta] = &[
    PageMeta { id: "Music", title: "Music", glyph: "\u{E8D6}", description: "Now playing controls, volume, and synced lyrics" },
    PageMeta { id: "Pomodoro", title: "Pomodoro", glyph: "\u{E916}", description: "Calm focus timer with Focus, Short, and Long breaks" },
    PageMeta { id: "Water", title: "Water", glyph: "\u{EB42}", description: "Daily hydration progress and gentle drink reminders" },
    PageMeta { id: "Todo", title: "To-Do", glyph: "\u{E73A}", description: "Clean daily task checklist" },
    PageMeta { id: "Shelf", title: "Shelf", glyph: "\u{E8B7}", description: "Drag-and-drop file shelf and 50-item clipboard history" },
    PageMeta { id: "Today", title: "Today", glyph: "\u{E706}", description: "At-a-glance daily greeting, next event, and progress" },
    PageMeta { id: "Widgets", title: "Widgets", glyph: "\u{F0E2}", description: "Two customizable widgets side-by-side" },
    PageMeta { id: "Calendar", title: "Calendar", glyph: "\u{E787}", description: "Date overview and upcoming schedule" },
    PageMeta { id: "Prayer", title: "Prayer", glyph: "\u{E708}", description: "Worldwide offline solar prayer times & countdown" },
    PageMeta { id: "Tools", title: "Tools", glyph: "\u{E945}", description: "Instant math, currency, units, translation & Smart OCR" },
];

pub const DEFAULT_ENABLED_PAGES: &[&str] = &["Music", "Pomodoro", "Water", "Todo", "Shelf"];

pub const WIDGET_CHOICES: &[&str] = &[
    "Weather",
    "Focus today",
    "Next prayer",
    "This week",
    "World clock",
    "Moon",
    "Countdown",
];

pub fn page_meta(id: &str) -> PageMeta {
    ALL_PAGES
        .iter()
        .copied()
        .find(|p| p.id.eq_ignore_ascii_case(id))
        .unwrap_or(ALL_PAGES[0])
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    // General & Appearance (exact defaults from 0x14003ec3f / table 0x1401401c0)
    pub notch_style: String,              // Classic (0), Floating (1)
    pub size_scale: String,               // Auto, 100%, 115%, 130%, 150%
    pub minimal_notch: bool,
    pub mascot_type: String,              // None, Cat, Ghost, Orb
    pub show_date_time: bool,             // show_clock = 1
    pub status_ring_mode: String,         // None, Water, Tasks, Battery
    pub reminder_sounds: bool,            // sound = 1
    pub auto_hide_fullscreen: bool,       // hide_fullscreen = 1
    pub selected_display_index: usize,

    // Selective pages ("IN YOUR NOTCH" vs "HIDDEN")
    pub enabled_pages: Vec<String>,

    // Appearance & motion
    pub frosted_glass: bool,              // glass = 0 (user-toggleable, HostBackdropBrush)
    pub glass_tint: u8,                   // 40 (0x28)
    pub theme_style: String,              // Obsidian, FrostedGlass, Midnight, WarmSlate
    pub open_trigger: String,             // Hover (0), Click (1)
    pub show_page_icons_on_hover: bool,   // page_icons = 1
    pub animation_speed: String,          // Normal (0), Fast (1 -> dt * 1.35)
    pub motion_blur: bool,                // motion_blur = 0 (content sharpens as notch opens)

    // Music & Lyrics
    pub show_lyrics: bool,                // lyrics = 1
    pub lyrics_lead_sec: f32,             // 0.0, 0.3, 0.6, 1.0

    // Widgets (2 slots)
    pub left_widget: String,
    pub right_widget: String,
    pub world_clock_city1: String,
    pub world_clock_city2: String,
    pub countdown_title: String,
    pub countdown_date: String,

    // Pomodoro & Water
    pub pomodoro_work_min: u32,           // 25
    pub pomodoro_short_min: u32,          // 5
    pub pomodoro_long_min: u32,           // 15
    pub water_goal_liters: f32,           // 2.0
    pub water_bottle_ml: u32,             // 250
    pub water_consumed_ml: u32,           // 750
    pub water_date: String,
    pub water_reminder_min: u32,          // 45
    pub water_reminder_enabled: bool,

    // To-Do & Calendar
    pub todo_snooze_min: u32,             // 10
    pub calendar_week_monday: bool,       // false (Sunday)
    pub calendar_ics_url: String,

    // Prayer
    pub prayer_city: String,
    pub prayer_lat: f64,
    pub prayer_lon: f64,
    pub prayer_method: String,
    pub prayer_alert_at_time: bool,
    pub prayer_alert_10m_before: bool,
    pub prayer_pause_media: bool,

    // Shelf & Clipboard (50 free!)
    pub start_with_empty_shelf: bool,
    pub max_clipboard_items: usize,       // 50
    pub remember_clipboard: bool,

    // HUD & Notifications
    pub show_hud_pills: bool,             // notifications = 1
    pub show_message_preview: bool,       // notification_preview = 0
    pub hud_caps_lock: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        let today = Local::now().format("%Y-%m-%d").to_string();
        let target_date = (Local::now() + chrono::Duration::days(14))
            .format("%Y-%m-%d")
            .to_string();
        Self {
            notch_style: "Classic".into(),
            size_scale: "100%".into(),
            minimal_notch: false,
            mascot_type: "None".into(),
            show_date_time: true,
            status_ring_mode: "Water".into(),
            reminder_sounds: true,
            auto_hide_fullscreen: true,
            selected_display_index: 0,
            enabled_pages: DEFAULT_ENABLED_PAGES.iter().map(|s| (*s).to_string()).collect(),
            frosted_glass: false,
            glass_tint: 40,
            theme_style: "Obsidian".into(),
            open_trigger: "Hover".into(),
            show_page_icons_on_hover: true,
            animation_speed: "Normal".into(),
            motion_blur: false,
            show_lyrics: true,
            lyrics_lead_sec: 0.0,
            left_widget: "Weather".into(),
            right_widget: "Focus today".into(),
            world_clock_city1: "Tokyo".into(),
            world_clock_city2: "London".into(),
            countdown_title: "Launch".into(),
            countdown_date: target_date,
            pomodoro_work_min: 25,
            pomodoro_short_min: 5,
            pomodoro_long_min: 15,
            water_goal_liters: 2.0,
            water_bottle_ml: 250,
            water_consumed_ml: 750,
            water_date: today,
            water_reminder_min: 45,
            water_reminder_enabled: true,
            todo_snooze_min: 10,
            calendar_week_monday: false,
            calendar_ics_url: String::new(),
            prayer_city: "Jakarta".into(),
            prayer_lat: -6.2088,
            prayer_lon: 106.8456,
            prayer_method: "Kemenag".into(),
            prayer_alert_at_time: true,
            prayer_alert_10m_before: false,
            prayer_pause_media: false,
            start_with_empty_shelf: false,
            max_clipboard_items: 50,
            remember_clipboard: true,
            show_hud_pills: true,
            show_message_preview: false,
            hud_caps_lock: true,
        }
    }
}

impl AppSettings {
    pub fn scale_multiplier(&self) -> f32 {
        match self.size_scale.as_str() {
            "115%" => 1.15,
            "130%" => 1.30,
            "150%" => 1.50,
            _ => 1.0,
        }
    }

    pub fn water_goal_ml(&self) -> u32 {
        (self.water_goal_liters.max(0.5) * 1000.0).round() as u32
    }

    pub fn ensure_valid_pages(&mut self) {
        self.enabled_pages.retain(|id| {
            ALL_PAGES.iter().any(|p| p.id.eq_ignore_ascii_case(id))
        });
        let mut dedup = Vec::new();
        for p in &self.enabled_pages {
            if !dedup.iter().any(|x: &String| x.eq_ignore_ascii_case(p)) {
                dedup.push(p.clone());
            }
        }
        if dedup.is_empty() {
            dedup = DEFAULT_ENABLED_PAGES.iter().map(|s| (*s).to_string()).collect();
        }
        self.enabled_pages = dedup;
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShelfItem {
    pub full_path: String,
    pub file_name: String,
    pub size_bytes: u64,
}

impl ShelfItem {
    pub fn size_label(&self) -> String {
        if self.size_bytes < 1024 {
            format!("{} B", self.size_bytes)
        } else if self.size_bytes < 1024 * 1024 {
            format!("{:.1} KB", self.size_bytes as f64 / 1024.0)
        } else if self.size_bytes < 1024 * 1024 * 1024 {
            format!("{:.1} MB", self.size_bytes as f64 / (1024.0 * 1024.0))
        } else {
            format!("{:.2} GB", self.size_bytes as f64 / (1024.0 * 1024.0 * 1024.0))
        }
    }

    pub fn ext_badge(&self) -> String {
        std::path::Path::new(&self.file_name)
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_uppercase().chars().take(4).collect())
            .filter(|s: &String| !s.is_empty())
            .unwrap_or_else(|| "FILE".to_string())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClipboardEntry {
    pub text: String,
    pub time_label: String,
    pub is_pinned: bool,
}

impl ClipboardEntry {
    pub fn preview(&self) -> String {
        let clean: String = self
            .text
            .replace('\r', " ")
            .replace('\n', " ")
            .trim()
            .to_string();
        if clean.chars().count() > 48 {
            let s: String = clean.chars().take(48).collect();
            format!("{s}…")
        } else {
            clean
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TodoItem {
    pub title: String,
    pub is_done: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalendarEventItem {
    pub title: String,
    pub time_label: String,
    pub source: String,
}

#[derive(Debug, Clone)]
pub struct LyricLine {
    #[allow(dead_code)]
    pub time_sec: f64,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppState {
    pub settings: AppSettings,
    pub shelf: Vec<ShelfItem>,
    pub clipboard_history: Vec<ClipboardEntry>,
    pub todos: Vec<TodoItem>,
    pub events: Vec<CalendarEventItem>,
    pub completed_pomodoros_today: u32,
    pub focus_minutes_today: u32,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            settings: AppSettings::default(),
            shelf: Vec::new(),
            clipboard_history: vec![ClipboardEntry {
                text: "Copied text waits here, ready to paste again.".into(),
                time_label: Local::now().format("%H:%M").to_string(),
                is_pinned: true,
            }],
            todos: vec![
                TodoItem { title: "Review design notes".into(), is_done: false },
                TodoItem { title: "Sort files into shelf".into(), is_done: false },
                TodoItem { title: "Take a 5-min stretch break".into(), is_done: true },
            ],
            events: vec![
                CalendarEventItem { title: "Deep Focus Block".into(), time_label: "14:00 - 15:00".into(), source: "Local".into() },
                CalendarEventItem { title: "Evening Wrap-up".into(), time_label: "20:00 - 20:30".into(), source: "Local".into() },
            ],
            completed_pomodoros_today: 2,
            focus_minutes_today: 50,
        }
    }
}

fn state_path() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));
    base.join("Intip").join("state.json")
}

pub fn load_state() -> AppState {
    let path = state_path();
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(mut st) = serde_json::from_str::<AppState>(&raw) {
            st.settings.ensure_valid_pages();
            let today = Local::now().format("%Y-%m-%d").to_string();
            if st.settings.water_date != today {
                st.settings.water_date = today;
                st.settings.water_consumed_ml = 0;
                st.completed_pomodoros_today = 0;
                st.focus_minutes_today = 0;
            }
            if st.settings.start_with_empty_shelf {
                st.shelf.clear();
            }
            if !st.settings.remember_clipboard {
                st.clipboard_history.retain(|c| c.is_pinned);
            }
            return st;
        }
    }
    AppState::default()
}

pub fn save_state(state: &AppState) {
    let path = state_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(state) {
        let _ = fs::write(path, json);
    }
}
