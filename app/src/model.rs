#![allow(dead_code)]

use crate::json_mini::JsonValue;
use crate::time_util::LocalDateTime;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageMeta {
    pub id: &'static str,
    pub title: &'static str,
    pub description: &'static str,
}

pub const ALL_PAGES: &[PageMeta] = &[
    PageMeta { id: "Music", title: "Music", description: "Now playing controls, scrubber, volume, and synced lyrics" },
    PageMeta { id: "Shelf", title: "Shelf", description: "Drag-and-drop file shelf and clipboard history" },
    PageMeta { id: "Todo", title: "TodoList", description: "Clean daily task checklist" },
    PageMeta { id: "Pomodoro", title: "Pomodoro", description: "Calm focus timer with Focus, Short, and Long breaks" },
    PageMeta { id: "Water", title: "Water", description: "Daily hydration progress and gentle drink reminders" },
    PageMeta { id: "Today", title: "Today", description: "At-a-glance daily greeting, next event, and progress" },
    PageMeta { id: "Widgets", title: "Widgets", description: "Two customizable widgets side-by-side" },
    PageMeta { id: "Calendar", title: "Calendar", description: "Date overview and upcoming schedule" },
    PageMeta { id: "Prayer", title: "Prayer", description: "Worldwide offline solar prayer times & countdown" },
    PageMeta { id: "Tools", title: "Tools", description: "Instant math, live currency, units, translation & Smart OCR" },
];

pub const DEFAULT_ENABLED_PAGES: &[&str] = &["Music", "Shelf", "Todo"];

pub const WIDGET_CHOICES: &[&str] = &[
    "This week", "Next prayer", "Water", "Focus today", "World clock",
    "Battery", "Moon", "Countdown", "Weather",
];

pub fn page_meta(id: &str) -> PageMeta {
    ALL_PAGES
        .iter()
        .copied()
        .find(|p| p.id.eq_ignore_ascii_case(id))
        .unwrap_or(ALL_PAGES[0])
}

/// Standardized notch geometry and critically damped spring constants.
pub mod mechanics {
    pub const PEEK_PILL_W: f32 = 56.0;
    pub const PEEK_PILL_H: f32 = 6.0;
    pub const MINIMAL_PILL_W: f32 = 150.0;
    pub const MINIMAL_PILL_H: f32 = 30.0;
    pub const CLOSED_PILL_W: f32 = 160.0;
    pub const COMPACT_MEDIA_W: f32 = 150.0;
    pub const COMPACT_HUD_W: f32 = 320.0;
    pub const COMPACT_HUD_H: f32 = 36.0;
    pub const COMPACT_LYRICS_W: f32 = 360.0;
    pub const COMPACT_LYRICS_MAX_W: f32 = 460.0;
    pub const POPUP_CARD_W: f32 = 310.0;
    pub const POPUP_CARD_H: f32 = 60.0;
    pub const POPUP_CARD_R: f32 = 22.0;
    pub const ACTIVE_PILL_W: f32 = 204.0;
    pub const CLOSED_PILL_H: f32 = 34.0;
    pub const EXPANDED_STD_W: f32 = 396.0;
    pub const EXPANDED_STD_H: f32 = 172.0;
    pub const EXPANDED_LYRICS_W: f32 = 520.0;
    pub const EXPANDED_LYRICS_H: f32 = 172.0;
    pub const EXPANDED_CALENDAR_W: f32 = 644.0;
    pub const EXPANDED_CALENDAR_H: f32 = 216.0;
    pub const EXPANDED_NOTES_W: f32 = 644.0;
    pub const EXPANDED_NOTES_H: f32 = 252.0;
    pub const EXPANDED_ASK_W: f32 = 560.0;
    pub const EXPANDED_ASK_H: f32 = 276.0;
    pub const COMPACT_RADIUS: f32 = 14.0;
    pub const EXPANDED_RADIUS: f32 = 30.0;

    pub const OPEN_SPRING_K: f32 = 260.0;
    pub const OPEN_SPRING_C: f32 = 32.2;
    pub const CLOSE_SPRING_K: f32 = 520.0;
    pub const CLOSE_SPRING_C: f32 = 45.6;
    pub const SNAP_SPRING_K: f32 = 700.0;
    pub const SNAP_SPRING_C: f32 = 52.9;
    pub const FAST_ANIM_MULT: f32 = 1.35;
    pub const SETTLE_POS_EPS: f32 = 0.002;
    pub const SETTLE_VEL_EPS: f32 = 0.05;
}

#[derive(Debug, Clone)]
pub struct AppSettings {
    pub start_with_windows: bool,
    pub notch_style: String,              // Classic (0), Floating (1)
    pub size_scale: String,               // Auto, 100%, 115%, 130%, 150%
    pub minimal_notch: bool,
    pub mascot_type: String,              // None, Orb, Cat, Ghost
    pub show_date_time: bool,
    pub idle_notch_view: String,          // Clock, IHSG, Both
    pub status_ring_mode: String,         // Water, Tasks, Battery, None
    pub reminder_sounds: bool,
    pub auto_hide_fullscreen: bool,
    pub selected_display_index: usize,
    pub enabled_pages: Vec<String>,

    // Appearance & Motion
    pub frosted_glass: bool,
    pub glass_tint: u8,
    pub theme_style: String,              // Obsidian, FrostedGlass, Midnight, WarmSlate
    pub open_trigger: String,             // Hover, Click
    pub show_page_icons_on_hover: bool,
    pub animation_speed: String,          // Normal, Fast
    pub motion_blur: bool,

    // Music & Lyrics
    pub show_lyrics: bool,
    pub lyrics_inline_enabled: bool,
    pub lyrics_lead_sec: f32,

    // Ask Intip
    pub gemini_api_key: String,

    // Widgets
    pub left_widget: String,
    pub right_widget: String,
    pub world_clock_city1: String,
    pub world_clock_city2: String,
    pub countdown_title: String,
    pub countdown_date: String,
    pub widget_countdown_event: u8,

    // Pomodoro & Water
    pub pomodoro_work_min: u32,
    pub pomodoro_short_min: u32,
    pub pomodoro_long_min: u32,
    pub water_goal_liters: f32,
    pub water_bottle_ml: u32,
    pub water_in_bottle_ml: u32,
    pub water_drink_ml: u32,
    pub water_refills_today: u32,
    pub water_consumed_ml: u32,
    pub water_date: String,
    pub water_reminder_min: u32,
    pub water_reminder_enabled: bool,
    pub water_active_from_hour: u8,
    pub water_active_until_hour: u8,

    // To-Do, Calendar & Microsoft Notes
    pub todo_snooze_min: u32,
    pub todo_notify_start: bool,
    pub todo_notify_end: bool,
    pub calendar_week_monday: bool,
    pub calendar_default_week: bool,
    pub calendar_ics_url: String,
    pub notes_provider: String,           // Auto, OneNote, StickyNotes, Local
    pub notes_auto_sync: bool,

    // Prayer
    pub use_auto_location: bool,
    pub prayer_city: String,
    pub prayer_lat: f64,
    pub prayer_lon: f64,
    pub prayer_method: String,
    pub prayer_shifts: [i8; 5],
    pub prayer_alert_at_time: bool,
    pub prayer_alert_10m_before: bool,
    pub prayer_pause_media: bool,

    // Shelf & Clipboard
    pub start_with_empty_shelf: bool,
    pub max_clipboard_items: usize,
    pub remember_clipboard: bool,
    pub clipboard_enabled: bool,

    // HUD & Notifications
    pub show_notifications: bool,
    pub show_hud_pills: bool,
    pub show_message_preview: bool,
    pub hud_volume: bool,
    pub hud_brightness: bool,
    pub hud_caps_lock: bool,
    pub hud_input_lang: bool,
    pub popup_battery: bool,
    pub popup_wifi: bool,
    pub popup_bluetooth: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        let now = LocalDateTime::now();
        let today = now.format_iso_date();
        let (ty, tm, td) = now.add_days(14);
        let target_date = format!("{:04}-{:02}-{:02}", ty, tm, td);
        Self {
            start_with_windows: false,
            notch_style: "Classic".into(),
            size_scale: "Auto".into(),
            minimal_notch: false,
            mascot_type: "Classic".into(),
            show_date_time: true,
            idle_notch_view: "Clock".into(),
            status_ring_mode: "Battery".into(),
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
            lyrics_inline_enabled: false,
            lyrics_lead_sec: 0.3,
            gemini_api_key: String::new(),
            left_widget: "This week".into(),
            right_widget: "Next prayer".into(),
            world_clock_city1: "Tokyo".into(),
            world_clock_city2: "London".into(),
            countdown_title: "Ramadan".into(),
            countdown_date: target_date,
            widget_countdown_event: 1,
            pomodoro_work_min: 25,
            pomodoro_short_min: 5,
            pomodoro_long_min: 15,
            water_goal_liters: 2.0,
            water_bottle_ml: 600,
            water_in_bottle_ml: 600,
            water_drink_ml: 200,
            water_refills_today: 0,
            water_consumed_ml: 0,
            water_date: today,
            water_reminder_min: 45,
            water_reminder_enabled: true,
            water_active_from_hour: 8,
            water_active_until_hour: 21,
            todo_snooze_min: 10,
            todo_notify_start: true,
            todo_notify_end: true,
            calendar_week_monday: false,
            calendar_default_week: false,
            calendar_ics_url: String::new(),
            notes_provider: "Auto".into(),
            notes_auto_sync: true,
            use_auto_location: false,
            prayer_city: "Jakarta".into(),
            prayer_lat: -6.2088,
            prayer_lon: 106.8456,
            prayer_method: "Kemenag RI".into(),
            prayer_shifts: [0; 5],
            prayer_alert_at_time: true,
            prayer_alert_10m_before: false,
            prayer_pause_media: false,
            start_with_empty_shelf: false,
            max_clipboard_items: 50,
            remember_clipboard: false,
            clipboard_enabled: true,
            show_notifications: true,
            show_hud_pills: true,
            show_message_preview: false,
            hud_volume: true,
            hud_brightness: true,
            hud_caps_lock: true,
            hud_input_lang: true,
            popup_battery: true,
            popup_wifi: true,
            popup_bluetooth: true,
        }
    }
}

impl AppSettings {
    pub fn wants_live_ihsg(&self) -> bool {
        matches!(self.idle_notch_view.as_str(), "IHSG" | "Both")
    }

    pub fn scale_multiplier_for_monitor(&self, mon_w_px: i32, dpi_scale: f32) -> f32 {
        match self.size_scale.as_str() {
            "Auto" => {
                if mon_w_px >= 1920 && dpi_scale <= 1.05 {
                    1.15
                } else {
                    1.0
                }
            }
            "115%" => 1.15,
            "130%" => 1.30,
            "150%" => 1.50,
            _ => 1.0,
        }
    }

    pub fn scale_multiplier(&self) -> f32 {
        match self.size_scale.as_str() {
            "Auto" | "115%" => 1.15,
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

    fn to_json(&self) -> JsonValue {
        JsonValue::Object(vec![
            ("start_with_windows".into(), JsonValue::Bool(self.start_with_windows)),
            ("notch_style".into(), JsonValue::Str(self.notch_style.clone())),
            ("size_scale".into(), JsonValue::Str(self.size_scale.clone())),
            ("minimal_notch".into(), JsonValue::Bool(self.minimal_notch)),
            ("mascot_type".into(), JsonValue::Str(self.mascot_type.clone())),
            ("show_date_time".into(), JsonValue::Bool(self.show_date_time)),
            ("idle_notch_view".into(), JsonValue::Str(self.idle_notch_view.clone())),
            ("status_ring_mode".into(), JsonValue::Str(self.status_ring_mode.clone())),
            ("reminder_sounds".into(), JsonValue::Bool(self.reminder_sounds)),
            ("auto_hide_fullscreen".into(), JsonValue::Bool(self.auto_hide_fullscreen)),
            ("selected_display_index".into(), JsonValue::Number(self.selected_display_index as f64)),
            ("enabled_pages".into(), JsonValue::Array(self.enabled_pages.iter().cloned().map(JsonValue::Str).collect())),
            ("frosted_glass".into(), JsonValue::Bool(self.frosted_glass)),
            ("glass_tint".into(), JsonValue::Number(self.glass_tint as f64)),
            ("theme_style".into(), JsonValue::Str(self.theme_style.clone())),
            ("open_trigger".into(), JsonValue::Str(self.open_trigger.clone())),
            ("show_page_icons_on_hover".into(), JsonValue::Bool(self.show_page_icons_on_hover)),
            ("animation_speed".into(), JsonValue::Str(self.animation_speed.clone())),
            ("motion_blur".into(), JsonValue::Bool(self.motion_blur)),
            ("show_lyrics".into(), JsonValue::Bool(self.show_lyrics)),
            ("lyrics_inline_enabled".into(), JsonValue::Bool(self.lyrics_inline_enabled)),
            ("lyrics_lead_sec".into(), JsonValue::Number(self.lyrics_lead_sec as f64)),
            // API keys are protected on disk via Windows DPAPI in ai.key (never plaintext in state.json).
            ("gemini_api_key".into(), JsonValue::Str(String::new())),
            ("left_widget".into(), JsonValue::Str(self.left_widget.clone())),
            ("right_widget".into(), JsonValue::Str(self.right_widget.clone())),
            ("world_clock_city1".into(), JsonValue::Str(self.world_clock_city1.clone())),
            ("world_clock_city2".into(), JsonValue::Str(self.world_clock_city2.clone())),
            ("countdown_title".into(), JsonValue::Str(self.countdown_title.clone())),
            ("countdown_date".into(), JsonValue::Str(self.countdown_date.clone())),
            ("widget_countdown_event".into(), JsonValue::Number(self.widget_countdown_event as f64)),
            ("pomodoro_work_min".into(), JsonValue::Number(self.pomodoro_work_min as f64)),
            ("pomodoro_short_min".into(), JsonValue::Number(self.pomodoro_short_min as f64)),
            ("pomodoro_long_min".into(), JsonValue::Number(self.pomodoro_long_min as f64)),
            ("water_goal_liters".into(), JsonValue::Number(self.water_goal_liters as f64)),
            ("water_bottle_ml".into(), JsonValue::Number(self.water_bottle_ml as f64)),
            ("water_in_bottle_ml".into(), JsonValue::Number(self.water_in_bottle_ml as f64)),
            ("water_drink_ml".into(), JsonValue::Number(self.water_drink_ml as f64)),
            ("water_refills_today".into(), JsonValue::Number(self.water_refills_today as f64)),
            ("water_consumed_ml".into(), JsonValue::Number(self.water_consumed_ml as f64)),
            ("water_date".into(), JsonValue::Str(self.water_date.clone())),
            ("water_reminder_min".into(), JsonValue::Number(self.water_reminder_min as f64)),
            ("water_reminder_enabled".into(), JsonValue::Bool(self.water_reminder_enabled)),
            ("water_active_from_hour".into(), JsonValue::Number(self.water_active_from_hour as f64)),
            ("water_active_until_hour".into(), JsonValue::Number(self.water_active_until_hour as f64)),
            ("todo_snooze_min".into(), JsonValue::Number(self.todo_snooze_min as f64)),
            ("todo_notify_start".into(), JsonValue::Bool(self.todo_notify_start)),
            ("todo_notify_end".into(), JsonValue::Bool(self.todo_notify_end)),
            ("calendar_week_monday".into(), JsonValue::Bool(self.calendar_week_monday)),
            ("calendar_default_week".into(), JsonValue::Bool(self.calendar_default_week)),
            ("calendar_ics_url".into(), JsonValue::Str(self.calendar_ics_url.clone())),
            ("notes_provider".into(), JsonValue::Str(self.notes_provider.clone())),
            ("notes_auto_sync".into(), JsonValue::Bool(self.notes_auto_sync)),
            ("use_auto_location".into(), JsonValue::Bool(self.use_auto_location)),
            ("prayer_city".into(), JsonValue::Str(self.prayer_city.clone())),
            ("prayer_lat".into(), JsonValue::Number(self.prayer_lat)),
            ("prayer_lon".into(), JsonValue::Number(self.prayer_lon)),
            ("prayer_method".into(), JsonValue::Str(self.prayer_method.clone())),
            ("prayer_shifts".into(), JsonValue::Array(self.prayer_shifts.iter().map(|v| JsonValue::Number(*v as f64)).collect())),
            ("prayer_alert_at_time".into(), JsonValue::Bool(self.prayer_alert_at_time)),
            ("prayer_alert_10m_before".into(), JsonValue::Bool(self.prayer_alert_10m_before)),
            ("prayer_pause_media".into(), JsonValue::Bool(self.prayer_pause_media)),
            ("start_with_empty_shelf".into(), JsonValue::Bool(self.start_with_empty_shelf)),
            ("max_clipboard_items".into(), JsonValue::Number(self.max_clipboard_items as f64)),
            ("clipboard_enabled".into(), JsonValue::Bool(self.clipboard_enabled)),
            ("remember_clipboard".into(), JsonValue::Bool(self.remember_clipboard)),
            ("show_notifications".into(), JsonValue::Bool(self.show_notifications)),
            ("show_hud_pills".into(), JsonValue::Bool(self.show_hud_pills)),
            ("show_message_preview".into(), JsonValue::Bool(self.show_message_preview)),
            ("hud_volume".into(), JsonValue::Bool(self.hud_volume)),
            ("hud_brightness".into(), JsonValue::Bool(self.hud_brightness)),
            ("hud_caps_lock".into(), JsonValue::Bool(self.hud_caps_lock)),
            ("hud_input_lang".into(), JsonValue::Bool(self.hud_input_lang)),
            ("popup_battery".into(), JsonValue::Bool(self.popup_battery)),
            ("popup_wifi".into(), JsonValue::Bool(self.popup_wifi)),
            ("popup_bluetooth".into(), JsonValue::Bool(self.popup_bluetooth)),
        ])
    }

    fn from_json(j: &JsonValue) -> Self {
        let mut s = Self::default();
        if let Some(v) = j.get("start_with_windows").and_then(|x| x.as_bool()) { s.start_with_windows = v; }
        if let Some(v) = j.get("notch_style").and_then(|x| x.as_str()) { s.notch_style = v.into(); }
        if let Some(v) = j.get("size_scale").and_then(|x| x.as_str()) { s.size_scale = v.into(); }
        if let Some(v) = j.get("minimal_notch").and_then(|x| x.as_bool()) { s.minimal_notch = v; }
        if let Some(v) = j.get("mascot_type").and_then(|x| x.as_str()) { s.mascot_type = v.into(); }
        if let Some(v) = j.get("show_date_time").and_then(|x| x.as_bool()) { s.show_date_time = v; }
        if let Some(v) = j.get("idle_notch_view").and_then(|x| x.as_str()) {
            s.idle_notch_view = match v {
                "IHSG" | "Both" | "Clock" => v.into(),
                _ => "Clock".into(),
            };
        }
        if let Some(v) = j.get("status_ring_mode").and_then(|x| x.as_str()) { s.status_ring_mode = v.into(); }
        if let Some(v) = j.get("reminder_sounds").and_then(|x| x.as_bool()) { s.reminder_sounds = v; }
        if let Some(v) = j.get("auto_hide_fullscreen").and_then(|x| x.as_bool()) { s.auto_hide_fullscreen = v; }
        if let Some(v) = j.get("selected_display_index").and_then(|x| x.as_u64()) { s.selected_display_index = v as usize; }
        if let Some(arr) = j.get("enabled_pages").and_then(|x| x.as_array()) {
            let pages: Vec<String> = arr.iter().filter_map(|x| x.as_str().map(|t| t.to_string())).collect();
            if !pages.is_empty() { s.enabled_pages = pages; }
        }
        if let Some(v) = j.get("frosted_glass").and_then(|x| x.as_bool()) { s.frosted_glass = v; }
        if let Some(v) = j.get("glass_tint").and_then(|x| x.as_u64()) { s.glass_tint = v.clamp(10, 95) as u8; }
        if let Some(v) = j.get("theme_style").and_then(|x| x.as_str()) { s.theme_style = v.into(); }
        if let Some(v) = j.get("open_trigger").and_then(|x| x.as_str()) { s.open_trigger = v.into(); }
        if let Some(v) = j.get("show_page_icons_on_hover").and_then(|x| x.as_bool()) { s.show_page_icons_on_hover = v; }
        if let Some(v) = j.get("animation_speed").and_then(|x| x.as_str()) { s.animation_speed = v.into(); }
        if let Some(v) = j.get("motion_blur").and_then(|x| x.as_bool()) { s.motion_blur = v; }
        if let Some(v) = j.get("show_lyrics").and_then(|x| x.as_bool()) { s.show_lyrics = v; }
        if let Some(v) = j.get("lyrics_inline_enabled").and_then(|x| x.as_bool()) { s.lyrics_inline_enabled = v; }
        if let Some(v) = j.get("lyrics_lead_sec").and_then(|x| x.as_f64()) { s.lyrics_lead_sec = v as f32; }
        if let Some(v) = j.get("gemini_api_key").and_then(|x| x.as_str()) { s.gemini_api_key = v.into(); }
        if let Some(v) = j.get("left_widget").and_then(|x| x.as_str()) { s.left_widget = v.into(); }
        if let Some(v) = j.get("right_widget").and_then(|x| x.as_str()) { s.right_widget = v.into(); }
        if let Some(v) = j.get("world_clock_city1").and_then(|x| x.as_str()) { s.world_clock_city1 = v.into(); }
        if let Some(v) = j.get("world_clock_city2").and_then(|x| x.as_str()) { s.world_clock_city2 = v.into(); }
        if let Some(v) = j.get("countdown_title").and_then(|x| x.as_str()) { s.countdown_title = v.into(); }
        if let Some(v) = j.get("countdown_date").and_then(|x| x.as_str()) { s.countdown_date = v.into(); }
        if let Some(v) = j.get("widget_countdown_event").and_then(|x| x.as_u64()) { s.widget_countdown_event = (v.min(5)) as u8; }
        if let Some(v) = j.get("pomodoro_work_min").and_then(|x| x.as_u64()) { s.pomodoro_work_min = v as u32; }
        if let Some(v) = j.get("pomodoro_short_min").and_then(|x| x.as_u64()) { s.pomodoro_short_min = v as u32; }
        if let Some(v) = j.get("pomodoro_long_min").and_then(|x| x.as_u64()) { s.pomodoro_long_min = v as u32; }
        if let Some(v) = j.get("water_goal_liters").and_then(|x| x.as_f64()) { s.water_goal_liters = v as f32; }
        if let Some(v) = j.get("water_bottle_ml").and_then(|x| x.as_u64()) {
            s.water_bottle_ml = (v as u32).max(100);
            s.water_in_bottle_ml = s.water_bottle_ml;
        }
        if let Some(v) = j.get("water_in_bottle_ml").and_then(|x| x.as_u64()) {
            s.water_in_bottle_ml = (v as u32).min(s.water_bottle_ml);
        }
        if let Some(v) = j.get("water_drink_ml").and_then(|x| x.as_u64()) {
            s.water_drink_ml = (v as u32).clamp(50, 500);
        }
        if let Some(v) = j.get("water_refills_today").and_then(|x| x.as_u64()) {
            s.water_refills_today = v as u32;
        }
        if let Some(v) = j.get("water_consumed_ml").and_then(|x| x.as_u64()) { s.water_consumed_ml = v as u32; }
        if let Some(v) = j.get("water_date").and_then(|x| x.as_str()) { s.water_date = v.into(); }
        if let Some(v) = j.get("water_reminder_min").and_then(|x| x.as_u64()) { s.water_reminder_min = v as u32; }
        if let Some(v) = j.get("water_reminder_enabled").and_then(|x| x.as_bool()) { s.water_reminder_enabled = v; }
        if let Some(v) = j.get("water_active_from_hour").and_then(|x| x.as_u64()) { s.water_active_from_hour = v.min(23) as u8; }
        if let Some(v) = j.get("water_active_until_hour").and_then(|x| x.as_u64()) { s.water_active_until_hour = v.min(23) as u8; }
        if let Some(v) = j.get("todo_snooze_min").and_then(|x| x.as_u64()) { s.todo_snooze_min = v as u32; }
        if let Some(v) = j.get("todo_notify_start").and_then(|x| x.as_bool()) { s.todo_notify_start = v; }
        if let Some(v) = j.get("todo_notify_end").and_then(|x| x.as_bool()) { s.todo_notify_end = v; }
        if let Some(v) = j.get("calendar_week_monday").and_then(|x| x.as_bool()) { s.calendar_week_monday = v; }
        if let Some(v) = j.get("calendar_default_week").and_then(|x| x.as_bool()) { s.calendar_default_week = v; }
        if let Some(v) = j.get("calendar_ics_url").and_then(|x| x.as_str()) { s.calendar_ics_url = v.into(); }
        if let Some(v) = j.get("notes_provider").and_then(|x| x.as_str()) { s.notes_provider = v.into(); }
        if let Some(v) = j.get("notes_auto_sync").and_then(|x| x.as_bool()) { s.notes_auto_sync = v; }
        if let Some(v) = j.get("use_auto_location").and_then(|x| x.as_bool()) { s.use_auto_location = v; }
        if let Some(v) = j.get("prayer_city").and_then(|x| x.as_str()) { s.prayer_city = v.into(); }
        if let Some(v) = j.get("prayer_lat").and_then(|x| x.as_f64()) { s.prayer_lat = v; }
        if let Some(v) = j.get("prayer_lon").and_then(|x| x.as_f64()) { s.prayer_lon = v; }
        if let Some(v) = j.get("prayer_method").and_then(|x| x.as_str()) { s.prayer_method = v.into(); }
        if let Some(arr) = j.get("prayer_shifts").and_then(|x| x.as_array()) {
            for (idx, item) in arr.iter().take(5).enumerate() {
                if let Some(num) = item.as_i64() {
                    s.prayer_shifts[idx] = num.clamp(-30, 30) as i8;
                }
            }
        }
        if let Some(v) = j.get("prayer_alert_at_time").and_then(|x| x.as_bool()) { s.prayer_alert_at_time = v; }
        if let Some(v) = j.get("prayer_alert_10m_before").and_then(|x| x.as_bool()) { s.prayer_alert_10m_before = v; }
        if let Some(v) = j.get("prayer_pause_media").and_then(|x| x.as_bool()) { s.prayer_pause_media = v; }
        if let Some(v) = j.get("start_with_empty_shelf").and_then(|x| x.as_bool()) { s.start_with_empty_shelf = v; }
        if let Some(v) = j.get("max_clipboard_items").and_then(|x| x.as_u64()) { s.max_clipboard_items = v as usize; }
        if let Some(v) = j.get("clipboard_enabled").and_then(|x| x.as_bool()) { s.clipboard_enabled = v; }
        if let Some(v) = j.get("remember_clipboard").and_then(|x| x.as_bool()) { s.remember_clipboard = v; }
        if let Some(v) = j.get("show_notifications").and_then(|x| x.as_bool()) { s.show_notifications = v; }
        if let Some(v) = j.get("show_hud_pills").and_then(|x| x.as_bool()) { s.show_hud_pills = v; }
        if let Some(v) = j.get("show_message_preview").and_then(|x| x.as_bool()) { s.show_message_preview = v; }
        if let Some(v) = j.get("hud_volume").and_then(|x| x.as_bool()) { s.hud_volume = v; }
        if let Some(v) = j.get("hud_brightness").and_then(|x| x.as_bool()) { s.hud_brightness = v; }
        if let Some(v) = j.get("hud_caps_lock").and_then(|x| x.as_bool()) { s.hud_caps_lock = v; }
        if let Some(v) = j.get("hud_input_lang").and_then(|x| x.as_bool()) { s.hud_input_lang = v; }
        if let Some(v) = j.get("popup_battery").and_then(|x| x.as_bool()) { s.popup_battery = v; }
        if let Some(v) = j.get("popup_wifi").and_then(|x| x.as_bool()) { s.popup_wifi = v; }
        if let Some(v) = j.get("popup_bluetooth").and_then(|x| x.as_bool()) { s.popup_bluetooth = v; }
        s
    }
}

#[derive(Debug, Clone)]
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

#[derive(Debug, Clone)]
pub struct ClipboardEntry {
    pub text: String,
    pub time_label: String,
    pub is_pinned: bool,
}

impl ClipboardEntry {
    pub fn preview(&self) -> String {
        let clean: String = self.text.replace('\r', " ").replace('\n', " ").trim().to_string();
        if clean.chars().count() > 48 {
            let s: String = clean.chars().take(48).collect();
            format!("{s}...")
        } else {
            clean
        }
    }
}

#[derive(Debug, Clone)]
pub struct TodoItem {
    pub title: String,
    pub is_done: bool,
    pub time_label: String,
    pub is_daily: bool,
}

#[derive(Debug, Clone)]
pub struct CalendarEventItem {
    pub title: String,
    pub time_label: String,
    pub source: String,
    pub date_iso: String,
}

#[derive(Debug, Clone)]
pub struct NoteItem {
    pub id: String,
    pub title: String,
    pub body: String,
    pub color: String,
    pub is_pinned: bool,
    pub source: String,
    pub external_id: String,
    pub updated_label: String,
    pub updated_ts: i64,
}

#[derive(Debug, Clone)]
pub struct LyricLine {
    pub time_sec: f64,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct AppState {
    pub settings: AppSettings,
    pub shelf: Vec<ShelfItem>,
    pub clipboard_history: Vec<ClipboardEntry>,
    pub todos: Vec<TodoItem>,
    pub events: Vec<CalendarEventItem>,
    pub notes: Vec<NoteItem>,
    pub completed_pomodoros_today: u32,
    pub focus_minutes_today: u32,
    pub focus_history: Vec<(String, u32)>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            settings: AppSettings::default(),
            shelf: Vec::new(),
            clipboard_history: Vec::new(),
            todos: Vec::new(),
            events: Vec::new(),
            notes: Vec::new(),
            completed_pomodoros_today: 0,
            focus_minutes_today: 0,
            focus_history: Vec::new(),
        }
    }
}

impl AppState {
    pub fn record_focus_minutes(&mut self, mins: u32) {
        self.focus_minutes_today += mins;
        let today = LocalDateTime::now().format_iso_date();
        if let Some(entry) = self.focus_history.iter_mut().find(|(d, _)| *d == today) {
            entry.1 = self.focus_minutes_today;
        } else {
            self.focus_history.push((today, self.focus_minutes_today));
            self.focus_history.sort_by(|a, b| a.0.cmp(&b.0));
            while self.focus_history.len() > 7 {
                self.focus_history.remove(0);
            }
        }
    }

    pub fn to_json(&self) -> JsonValue {
        let shelf = self
            .shelf
            .iter()
            .map(|x| {
                JsonValue::Object(vec![
                    ("full_path".into(), JsonValue::Str(x.full_path.clone())),
                    ("file_name".into(), JsonValue::Str(x.file_name.clone())),
                    ("size_bytes".into(), JsonValue::Number(x.size_bytes as f64)),
                ])
            })
            .collect();
        let clip = self
            .clipboard_history
            .iter()
            .filter(|entry| self.settings.remember_clipboard || entry.is_pinned)
            .map(|c| {
                JsonValue::Object(vec![
                    ("text".into(), JsonValue::Str(c.text.clone())),
                    ("time_label".into(), JsonValue::Str(c.time_label.clone())),
                    ("is_pinned".into(), JsonValue::Bool(c.is_pinned)),
                ])
            })
            .collect();
        let todos = self
            .todos
            .iter()
            .map(|t| {
                JsonValue::Object(vec![
                    ("title".into(), JsonValue::Str(t.title.clone())),
                    ("is_done".into(), JsonValue::Bool(t.is_done)),
                    ("time_label".into(), JsonValue::Str(t.time_label.clone())),
                    ("is_daily".into(), JsonValue::Bool(t.is_daily)),
                ])
            })
            .collect();
        let events = self
            .events
            .iter()
            .map(|e| {
                JsonValue::Object(vec![
                    ("title".into(), JsonValue::Str(e.title.clone())),
                    ("time_label".into(), JsonValue::Str(e.time_label.clone())),
                    ("source".into(), JsonValue::Str(e.source.clone())),
                    ("date_iso".into(), JsonValue::Str(e.date_iso.clone())),
                ])
            })
            .collect();
        let focus_hist = self
            .focus_history
            .iter()
            .map(|(d, m)| {
                JsonValue::Object(vec![
                    ("date".into(), JsonValue::Str(d.clone())),
                    ("minutes".into(), JsonValue::Number(*m as f64)),
                ])
            })
            .collect();
        let notes = self
            .notes
            .iter()
            .map(|n| {
                JsonValue::Object(vec![
                    ("id".into(), JsonValue::Str(n.id.clone())),
                    ("title".into(), JsonValue::Str(n.title.clone())),
                    ("body".into(), JsonValue::Str(n.body.clone())),
                    ("color".into(), JsonValue::Str(n.color.clone())),
                    ("is_pinned".into(), JsonValue::Bool(n.is_pinned)),
                    ("source".into(), JsonValue::Str(n.source.clone())),
                    ("external_id".into(), JsonValue::Str(n.external_id.clone())),
                    ("updated_label".into(), JsonValue::Str(n.updated_label.clone())),
                    ("updated_ts".into(), JsonValue::Number(n.updated_ts as f64)),
                ])
            })
            .collect();
        JsonValue::Object(vec![
            ("settings".into(), self.settings.to_json()),
            ("shelf".into(), JsonValue::Array(shelf)),
            ("clipboard_history".into(), JsonValue::Array(clip)),
            ("todos".into(), JsonValue::Array(todos)),
            ("events".into(), JsonValue::Array(events)),
            ("notes".into(), JsonValue::Array(notes)),
            ("completed_pomodoros_today".into(), JsonValue::Number(self.completed_pomodoros_today as f64)),
            ("focus_minutes_today".into(), JsonValue::Number(self.focus_minutes_today as f64)),
            ("focus_history".into(), JsonValue::Array(focus_hist)),
        ])
    }

    pub fn from_json(j: &JsonValue) -> Self {
        let mut st = Self::default();
        if let Some(s) = j.get("settings") {
            st.settings = AppSettings::from_json(s);
        }
        if let Some(arr) = j.get("shelf").and_then(|x| x.as_array()) {
            st.shelf = arr
                .iter()
                .filter_map(|o| {
                    Some(ShelfItem {
                        full_path: o.get("full_path")?.as_str()?.to_string(),
                        file_name: o.get("file_name")?.as_str()?.to_string(),
                        size_bytes: o.get("size_bytes").and_then(|v| v.as_u64()).unwrap_or(0),
                    })
                })
                .collect();
        }
        if let Some(arr) = j.get("clipboard_history").and_then(|x| x.as_array()) {
            st.clipboard_history = arr
                .iter()
                .filter_map(|o| {
                    Some(ClipboardEntry {
                        text: o.get("text")?.as_str()?.to_string(),
                        time_label: o.get("time_label").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                        is_pinned: o.get("is_pinned").and_then(|v| v.as_bool()).unwrap_or(false),
                    })
                })
                .collect();
        }
        if let Some(arr) = j.get("todos").and_then(|x| x.as_array()) {
            st.todos = arr
                .iter()
                .filter_map(|o| {
                    Some(TodoItem {
                        title: o.get("title")?.as_str()?.to_string(),
                        is_done: o.get("is_done").and_then(|v| v.as_bool()).unwrap_or(false),
                        time_label: o.get("time_label").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                        is_daily: o.get("is_daily").and_then(|v| v.as_bool()).unwrap_or(false),
                    })
                })
                .collect();
        }
        if let Some(arr) = j.get("events").and_then(|x| x.as_array()) {
            let today = LocalDateTime::now().format_iso_date();
            st.events = arr
                .iter()
                .filter_map(|o| {
                    Some(CalendarEventItem {
                        title: o.get("title")?.as_str()?.to_string(),
                        time_label: o.get("time_label").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                        source: o.get("source").and_then(|v| v.as_str()).unwrap_or("Local").to_string(),
                        date_iso: o
                            .get("date_iso")
                            .and_then(|v| v.as_str())
                            .filter(|s| !s.is_empty())
                            .unwrap_or(&today)
                            .to_string(),
                    })
                })
                .collect();
        }
        if let Some(arr) = j.get("notes").and_then(|x| x.as_array()) {
            st.notes = arr
                .iter()
                .filter_map(|o| {
                    Some(NoteItem {
                        id: o.get("id")?.as_str()?.to_string(),
                        title: o.get("title").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                        body: o.get("body").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                        color: o.get("color").and_then(|v| v.as_str()).unwrap_or("Yellow").to_string(),
                        is_pinned: o.get("is_pinned").and_then(|v| v.as_bool()).unwrap_or(false),
                        source: o.get("source").and_then(|v| v.as_str()).unwrap_or("Local").to_string(),
                        external_id: o.get("external_id").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                        updated_label: o.get("updated_label").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                        updated_ts: o.get("updated_ts").and_then(|v| v.as_i64()).unwrap_or(0),
                    })
                })
                .collect();
        }
        if let Some(v) = j.get("completed_pomodoros_today").and_then(|x| x.as_u64()) {
            st.completed_pomodoros_today = v as u32;
        }
        if let Some(v) = j.get("focus_minutes_today").and_then(|x| x.as_u64()) {
            st.focus_minutes_today = v as u32;
        }
        if let Some(arr) = j.get("focus_history").and_then(|x| x.as_array()) {
            st.focus_history = arr
                .iter()
                .filter_map(|o| {
                    let d = o.get("date")?.as_str()?.to_string();
                    let m = o.get("minutes")?.as_u64()? as u32;
                    Some((d, m))
                })
                .take(7)
                .collect();
        }
        st
    }
}

fn state_path() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));
    base.join("Intip").join("state.json")
}

pub fn load_state() -> AppState {
    let p = state_path();
    let mut st = if let Ok(txt) = fs::read_to_string(&p) {
        if let Some(j) = JsonValue::parse(&txt) {
            let mut st = AppState::from_json(&j);
            st.settings.ensure_valid_pages();
            let today = LocalDateTime::now().format_iso_date();
            if st.settings.water_date != today {
                let old_date = st.settings.water_date.clone();
                if !old_date.is_empty() && st.focus_minutes_today > 0 {
                    if let Some(entry) = st.focus_history.iter_mut().find(|(d, _)| *d == old_date) {
                        entry.1 = st.focus_minutes_today;
                    } else {
                        st.focus_history.push((old_date, st.focus_minutes_today));
                        st.focus_history.sort_by(|a, b| a.0.cmp(&b.0));
                        while st.focus_history.len() > 7 {
                            st.focus_history.remove(0);
                        }
                    }
                }
                st.settings.water_date = today;
                st.settings.water_consumed_ml = 0;
                st.settings.water_in_bottle_ml = st.settings.water_bottle_ml;
                st.settings.water_refills_today = 0;
                st.completed_pomodoros_today = 0;
                st.focus_minutes_today = 0;
            }
            if st.settings.start_with_empty_shelf {
                st.shelf.clear();
            }
            if !st.settings.remember_clipboard {
                st.clipboard_history.retain(|c| c.is_pinned);
            }
            st
        } else {
            AppState::default()
        }
    } else {
        AppState::default()
    };

    // Prefer DPAPI-protected ai.key; migrate any legacy plaintext key out of state.json.
    if let Some(dpapi_key) = crate::services::security::load_encrypted_api_key() {
        if !st.settings.gemini_api_key.is_empty() {
            // Scrub legacy plaintext field in state.json on next/immediate save.
            st.settings.gemini_api_key = dpapi_key;
            save_state(&st);
        } else {
            st.settings.gemini_api_key = dpapi_key;
        }
    } else if !st.settings.gemini_api_key.trim().is_empty() {
        let key = st.settings.gemini_api_key.trim().to_string();
        if crate::services::security::save_encrypted_api_key(&key) {
            st.settings.gemini_api_key = key;
            save_state(&st);
        }
    }
    st
}

pub fn save_state(state: &AppState) {
    let p = state_path();
    if let Some(dir) = p.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let _ = crate::services::security::save_encrypted_api_key(&state.settings.gemini_api_key);
    let json = state.to_json().to_pretty_string();
    let _ = fs::write(p, json);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_scale_and_settings_round_trip() {
        let mut st = AppState::default();
        assert_eq!(st.settings.size_scale, "Auto");
        assert_eq!(st.settings.idle_notch_view, "Clock");
        assert!(!st.settings.wants_live_ihsg());
        st.settings.idle_notch_view = "IHSG".into();
        assert!(st.settings.wants_live_ihsg());
        assert_eq!(st.settings.scale_multiplier_for_monitor(1920, 1.0), 1.15);
        assert_eq!(st.settings.scale_multiplier_for_monitor(1366, 1.0), 1.0);
        st.settings.lyrics_inline_enabled = true;
        st.settings.gemini_api_key = "test-key".into();
        st.settings.hud_input_lang = false;
        st.todos.push(TodoItem {
            title: "Task".into(),
            is_done: true,
            time_label: "08:00-09:00".into(),
            is_daily: true,
        });

        let parsed = AppState::from_json(&st.to_json());
        assert_eq!(parsed.settings.idle_notch_view, "IHSG");
        assert!(parsed.settings.lyrics_inline_enabled);
        // Secret key must never be serialized in plaintext inside JSON.
        assert_eq!(parsed.settings.gemini_api_key, "");
        assert!(!parsed.settings.hud_input_lang);
        assert_eq!(parsed.todos.len(), 1);
        assert!(parsed.todos[0].is_daily);
    }

    #[test]
    fn focus_history_caps_at_7_days_and_water_bottle_round_trips() {
        let mut st = AppState::default();
        for d in 1..=8 {
            st.focus_history.push((format!("2026-11-{d:02}"), 25));
        }
        st.record_focus_minutes(25);
        st.record_focus_minutes(15);
        assert_eq!(st.focus_history.len(), 7);
        assert_eq!(st.focus_history[6].1, 40);

        assert_eq!(st.settings.water_bottle_ml, 600);
        assert_eq!(st.settings.water_drink_ml, 200);
        st.settings.water_in_bottle_ml = 420;
        st.settings.water_refills_today = 3;
        st.settings.prayer_shifts = [-2, 0, 1, 2, -1];
        st.events.push(CalendarEventItem {
            title: "Review".into(),
            time_label: "14:00".into(),
            source: "ical".into(),
            date_iso: "2026-12-10".into(),
        });

        let parsed = AppState::from_json(&st.to_json());
        assert_eq!(parsed.focus_history.len(), 7);
        assert_eq!(parsed.focus_history[6].1, 40);
        assert_eq!(parsed.settings.water_in_bottle_ml, 420);
        assert_eq!(parsed.settings.water_refills_today, 3);
        assert_eq!(parsed.settings.prayer_shifts, [-2, 0, 1, 2, -1]);
        assert_eq!(parsed.events.len(), 1);
        assert_eq!(parsed.events[0].date_iso, "2026-12-10");
    }

    #[test]
    fn default_enabled_pages_and_free_tier_unrestricted() {
        assert_eq!(
            DEFAULT_ENABLED_PAGES,
            &["Music", "Shelf", "Todo"]
        );
        assert_eq!(WIDGET_CHOICES.len(), 9);
        let st = AppState::default();
        assert_eq!(st.settings.enabled_pages, DEFAULT_ENABLED_PAGES);
        let json_val = st.to_json();
        assert!(json_val.get("is_pro").is_none());
        assert!(json_val.get("license_key").is_none());
        let json_dbg = format!("{json_val:?}").to_ascii_lowercase();
        assert!(!json_dbg.contains("is_pro"));
        assert!(!json_dbg.contains("license_key"));
    }
}
