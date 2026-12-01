pub mod calendar;
pub mod music;
pub mod pomodoro;
pub mod prayer;
pub mod shelf;
pub mod today;
pub mod todo;
pub mod tools;
pub mod water;
pub mod widgets;

use crate::model::{AppState, LyricLine};
use crate::platform::gfx::{rgba, D2dCanvas};
use crate::services;
use crate::ui::theme::ThemeTokens;
use std::time::Instant;

#[derive(Debug, Clone)]
pub enum NotchAction {
    ToggleExpand,
    TogglePin,
    OpenSettings,
    OpenQuickTools,
    LaunchOcr,
    SelectPage(String),
    MediaPrev,
    MediaPlayPause,
    MediaNext,
    ToggleLyrics,
    NextLyricLine,
    ToggleMute,
    VolumeSlider { bar_x: f32, bar_w: f32 },
    PomoMode(String),
    PomoToggle,
    PomoReset,
    WaterAdd,
    WaterSub,
    TodoToggle(usize),
    TodoDelete(usize),
    TodoAddQuick,
    ShelfTabFiles,
    ShelfTabClipboard,
    ShelfClear,
    ShelfOpen(usize),
    ShelfRemove(usize),
    ClipCopy(usize),
    ClipPin(usize),
    ClipDelete(usize),
    ClipClear,
    ToolsPreset(String),
    ToolsTranslate,
    ToolsCopyResult,
    CalendarAddQuick,
    CalendarSyncIcs,
}

#[derive(Debug, Clone)]
pub struct HitRegion {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub action: NotchAction,
}

impl HitRegion {
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
}

pub struct NotchRuntime {
    pub active_page: String,
    pub show_lyrics_inline: bool,
    pub shelf_tab_clipboard: bool,
    pub dots_hovered: bool,
    pub hover_x: f32,
    pub hover_y: f32,
    pub is_playing: bool,
    pub track_title: String,
    pub track_artist: String,
    pub track_source: String,
    pub track_pos_sec: f64,
    pub track_pos_updated: Instant,
    pub volume_pct: i32,
    pub muted: bool,
    pub lyrics: Vec<LyricLine>,
    pub lyric_index: usize,
    pub last_lyrics_key: String,
    pub pomo_mode: String,
    pub pomo_remaining_sec: u32,
    pub pomo_total_sec: u32,
    pub pomo_running: bool,
    pub hud_message: Option<String>,
    pub tools_input: String,
    pub tools_result: String,
    pub todo_draft: String,
    pub is_pinned: bool,
}

impl NotchRuntime {
    pub fn new(state: &AppState, is_screenshot_mode: bool) -> Self {
        let first_page = state
            .settings
            .enabled_pages
            .first()
            .cloned()
            .unwrap_or_else(|| "Music".into());
        let work_sec = state.settings.pomodoro_work_min.max(1) * 60;
        Self {
            active_page: first_page,
            show_lyrics_inline: state.settings.show_lyrics,
            shelf_tab_clipboard: false,
            dots_hovered: false,
            hover_x: -100.0,
            hover_y: -100.0,
            is_playing: true,
            track_title: "Midnight Lo-Fi".into(),
            track_artist: "Ambient Studio".into(),
            track_source: "Ready".into(),
            track_pos_sec: 4.0,
            track_pos_updated: Instant::now(),
            volume_pct: if is_screenshot_mode { 68 } else { 65 },
            muted: false,
            lyrics: services::default_demo_lyrics(),
            lyric_index: 1,
            last_lyrics_key: String::new(),
            pomo_mode: "Work".into(),
            pomo_remaining_sec: work_sec,
            pomo_total_sec: work_sec,
            pomo_running: false,
            hud_message: None,
            tools_input: "$100 to IDR".into(),
            tools_result: services::evaluate_smart_input("$100 to IDR")
                .unwrap_or_else(|| "100 USD = 1620500.00 IDR".into()),
            todo_draft: String::new(),
            is_pinned: is_screenshot_mode,
        }
    }

    pub fn estimated_track_pos_sec(&self) -> f64 {
        if self.is_playing {
            self.track_pos_sec + self.track_pos_updated.elapsed().as_secs_f64()
        } else {
            self.track_pos_sec
        }
    }
}

pub fn hit_hover(rt: &NotchRuntime, x: f32, y: f32, w: f32, h: f32) -> bool {
    rt.hover_x >= x && rt.hover_x <= x + w && rt.hover_y >= y && rt.hover_y <= y + h
}

/// Draws an original pure-Direct2D vector mascot ("Cat", "Ghost", or "Orb") when enabled in Settings.
pub fn draw_mascot(canvas: &D2dCanvas<'_>, kind: &str, cx: f32, cy: f32) {
    match kind {
        "Cat" => {
            let fur = rgba(226, 232, 240, 0.92);
            let ear_in = rgba(244, 114, 182, 0.85);
            let eye = rgba(15, 23, 42, 1.0);
            // Pointed ears
            canvas.fill_triangle((cx - 6.5, cy - 1.5), (cx - 5.2, cy - 7.8), (cx - 1.4, cy - 4.0), fur);
            canvas.fill_triangle((cx + 6.5, cy - 1.5), (cx + 5.2, cy - 7.8), (cx + 1.4, cy - 4.0), fur);
            canvas.fill_triangle((cx - 5.3, cy - 2.6), (cx - 4.7, cy - 6.0), (cx - 2.5, cy - 4.0), ear_in);
            canvas.fill_triangle((cx + 5.3, cy - 2.6), (cx + 4.7, cy - 6.0), (cx + 2.5, cy - 4.0), ear_in);
            // Head
            canvas.fill_rounded_rect(cx - 7.0, cy - 4.5, 14.0, 11.0, 5.2, fur);
            // Eyes & nose
            canvas.fill_circle(cx - 2.6, cy + 0.5, 1.2, eye);
            canvas.fill_circle(cx + 2.6, cy + 0.5, 1.2, eye);
            canvas.fill_circle(cx, cy + 2.5, 0.9, ear_in);
        }
        "Ghost" => {
            let body = rgba(224, 242, 254, 0.94);
            let eye = rgba(15, 23, 42, 1.0);
            canvas.fill_circle(cx, cy - 1.0, 6.2, body);
            canvas.fill_rounded_rect(cx - 6.2, cy - 1.0, 12.4, 7.0, 2.0, body);
            // Scalloped bottom bumps
            canvas.fill_circle(cx - 4.0, cy + 5.6, 2.2, body);
            canvas.fill_circle(cx, cy + 5.6, 2.2, body);
            canvas.fill_circle(cx + 4.0, cy + 5.6, 2.2, body);
            // Friendly eyes
            canvas.fill_circle(cx - 2.2, cy - 0.5, 1.2, eye);
            canvas.fill_circle(cx + 2.2, cy - 0.5, 1.2, eye);
        }
        "Orb" => {
            canvas.fill_circle(cx, cy, 6.8, rgba(56, 189, 248, 0.22));
            canvas.fill_circle(cx, cy, 4.8, ThemeTokens::accent_blue());
            canvas.fill_circle(cx - 1.4, cy - 1.5, 1.6, rgba(255, 255, 255, 0.72));
        }
        _ => {}
    }
}
