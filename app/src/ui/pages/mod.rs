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
use crate::services::LyricsState;
use std::sync::Arc;
use std::time::Instant;

#[derive(Debug, Clone)]
pub enum HudKind {
    Text(String),
    Volume { pct: i32, muted: bool },
    Brightness { pct: u8 },
    Toggle { icon: &'static str, label: String, on: bool },
    Notification { app: String, title: String, body: String },
}

#[derive(Debug, Clone)]
pub enum NotchAction {
    ToggleExpand,
    OpenSettings,
    OpenQuickTools,
    LaunchOcr,
    SelectPage(String),
    PrevPage,
    NextPage,
    MediaPrev,
    MediaPlayPause,
    MediaNext,
    MediaScrub { bar_x: f32, bar_w: f32 },
    ToggleLyrics,
    NextLyricLine,
    ToggleVolumePopover,
    ToggleMute,
    VolumeSlider { bar_x: f32, bar_w: f32 },
    PomoMode(String),
    PomoToggle,
    PomoReset,
    WaterAdd,
    WaterSub,
    TodoToggle(usize),
    TodoDelete(usize),
    TodoStartAdd,
    TodoCancelAdd,
    TodoAddQuick,
    TodoToggleEdit,
    TodoToggleDaily,
    TodoCycleTime,
    TodoPagePrev,
    TodoPageNext,
    TodoToggleCalendar,
    TodoFocusInput,
    ShelfTabFiles,
    ShelfTabClipboard,
    ShelfClear,
    ShelfOpen(usize),
    ShelfDragOut(usize),
    ShelfRemove(usize),
    ClipCopy(usize),
    ClipPin(usize),
    ClipDelete(usize),
    ClipClear,
    ToolsPreset(String),
    ToolsTranslate,
    ToolsCopyResult,
    ToolsFocusInput,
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
    pub show_volume_popover: bool,
    pub shelf_tab_clipboard: bool,
    pub dots_hovered: bool,
    pub dots_hover_t: f32,
    pub hover_x: f32,
    pub hover_y: f32,
    pub is_playing: bool,
    pub has_media_session: bool,
    pub track_title: String,
    pub track_artist: String,
    pub track_source: String,
    pub track_pos_sec: f64,
    pub track_duration_sec: f64,
    pub track_pos_updated: Instant,
    pub scrub_preview_ratio: Option<f32>,
    pub album_art_bgra: Option<(u32, u32, Arc<Vec<u8>>)>,
    pub album_dominant_rgb: Option<(u8, u8, u8)>,
    pub volume_pct: i32,
    pub muted: bool,
    pub lyrics: Vec<LyricLine>,
    pub lyrics_state: LyricsState,
    pub lyric_index: usize,
    pub last_lyrics_key: String,
    pub pomo_mode: String,
    pub pomo_remaining_sec: u32,
    pub pomo_total_sec: u32,
    pub pomo_running: bool,
    pub hud_message: Option<HudKind>,
    pub tools_input: String,
    pub tools_result: String,
    pub ask_loading: bool,
    pub todo_draft: String,
    pub todo_draft_time: String,
    pub todo_draft_daily: bool,
    pub todo_adding: bool,
    pub todo_editing: bool,
    pub todo_show_calendar: bool,
    pub todo_page_offset: usize,
    pub tools_focused: bool,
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
        let preview_lyrics = if is_screenshot_mode {
            vec![
                LyricLine { time_sec: 18.0, text: "I've exposed your lies, baby".into() },
                LyricLine { time_sec: 63.0, text: "The underneath's no big surprise".into() },
                LyricLine { time_sec: 72.0, text: "My plug in baby crucifies my enemies".into() },
            ]
        } else {
            Vec::new()
        };
        Self {
            active_page: first_page,
            show_lyrics_inline: if is_screenshot_mode {
                true
            } else {
                state.settings.show_lyrics && state.settings.lyrics_inline_enabled
            },
            show_volume_popover: false,
            shelf_tab_clipboard: false,
            dots_hovered: false,
            dots_hover_t: 0.0,
            hover_x: -100.0,
            hover_y: -100.0,
            is_playing: is_screenshot_mode,
            has_media_session: is_screenshot_mode,
            track_title: if is_screenshot_mode {
                "Plug in Baby".into()
            } else {
                "Not Playing".into()
            },
            track_artist: if is_screenshot_mode {
                "Muse - Origin of Symmetry".into()
            } else {
                "Play audio in any app".into()
            },
            track_source: if is_screenshot_mode {
                "Spotify".into()
            } else {
                String::new()
            },
            track_pos_sec: if is_screenshot_mode { 3.0 } else { 0.0 },
            track_duration_sec: if is_screenshot_mode { 218.0 } else { 0.0 },
            track_pos_updated: Instant::now(),
            scrub_preview_ratio: None,
            album_art_bgra: None,
            album_dominant_rgb: if is_screenshot_mode {
                Some((178, 92, 34))
            } else {
                None
            },
            volume_pct: if is_screenshot_mode { 68 } else { 65 },
            muted: false,
            lyrics: preview_lyrics,
            lyrics_state: if is_screenshot_mode {
                LyricsState::Synced
            } else {
                LyricsState::Idle
            },
            lyric_index: if is_screenshot_mode { 1 } else { 0 },
            last_lyrics_key: String::new(),
            pomo_mode: "Work".into(),
            pomo_remaining_sec: work_sec,
            pomo_total_sec: work_sec,
            pomo_running: false,
            hud_message: None,
            tools_input: if is_screenshot_mode { "$100 to IDR".into() } else { String::new() },
            tools_result: if is_screenshot_mode {
                "100 USD = 1620500.00 IDR".into()
            } else {
                "Math, units, FX, translation, or Ask Gemini...".into()
            },
            ask_loading: false,
            todo_draft: String::new(),
            todo_draft_time: "09:00-10:00".into(),
            todo_draft_daily: false,
            todo_adding: false,
            todo_editing: false,
            todo_show_calendar: false,
            todo_page_offset: 0,
            tools_focused: false,
            is_pinned: is_screenshot_mode,
        }
    }

    pub fn estimated_track_pos_sec(&self) -> f64 {
        if self.is_playing {
            let p = self.track_pos_sec + self.track_pos_updated.elapsed().as_secs_f64();
            if self.track_duration_sec > 0.0 {
                p.min(self.track_duration_sec)
            } else {
                p
            }
        } else {
            self.track_pos_sec
        }
    }

    pub fn active_lyric_text(&self) -> Option<&str> {
        if self.lyrics.is_empty() {
            return None;
        }
        let idx = self.lyric_index.min(self.lyrics.len().saturating_sub(1));
        Some(self.lyrics[idx].text.as_str())
    }
}

pub fn hit_hover(rt: &NotchRuntime, x: f32, y: f32, w: f32, h: f32) -> bool {
    rt.hover_x >= x && rt.hover_x <= x + w && rt.hover_y >= y && rt.hover_y <= y + h
}

/// Pure-Direct2D vector mascot ("Cat", "Ghost", or "Orb") when enabled in Settings.
pub fn draw_mascot(canvas: &D2dCanvas<'_>, kind: &str, cx: f32, cy: f32) {
    match kind {
        "Cat" => {
            let fur = rgba(226, 232, 240, 0.92);
            let ear_in = rgba(244, 114, 182, 0.85);
            let eye = rgba(15, 23, 42, 1.0);
            canvas.fill_triangle((cx - 6.5, cy - 1.5), (cx - 5.2, cy - 7.8), (cx - 1.4, cy - 4.0), fur);
            canvas.fill_triangle((cx + 6.5, cy - 1.5), (cx + 5.2, cy - 7.8), (cx + 1.4, cy - 4.0), fur);
            canvas.fill_triangle((cx - 5.3, cy - 2.6), (cx - 4.7, cy - 6.0), (cx - 2.5, cy - 4.0), ear_in);
            canvas.fill_triangle((cx + 5.3, cy - 2.6), (cx + 4.7, cy - 6.0), (cx + 2.5, cy - 4.0), ear_in);
            canvas.fill_rounded_rect(cx - 7.0, cy - 4.5, 14.0, 11.0, 5.2, fur);
            canvas.fill_circle(cx - 2.6, cy + 0.5, 1.2, eye);
            canvas.fill_circle(cx + 2.6, cy + 0.5, 1.2, eye);
            canvas.fill_circle(cx, cy + 2.5, 0.9, ear_in);
        }
        "Ghost" => {
            let body = rgba(224, 242, 254, 0.94);
            let eye = rgba(15, 23, 42, 1.0);
            canvas.fill_circle(cx, cy - 1.0, 6.2, body);
            canvas.fill_rounded_rect(cx - 6.2, cy - 1.0, 12.4, 7.0, 2.0, body);
            canvas.fill_circle(cx - 4.0, cy + 5.6, 2.2, body);
            canvas.fill_circle(cx, cy + 5.6, 2.2, body);
            canvas.fill_circle(cx + 4.0, cy + 5.6, 2.2, body);
            canvas.fill_circle(cx - 2.2, cy - 0.5, 1.2, eye);
            canvas.fill_circle(cx + 2.2, cy - 0.5, 1.2, eye);
        }
        "Orb" => {
            canvas.fill_circle(cx, cy, 6.8, rgba(56, 189, 248, 0.22));
            canvas.fill_circle(cx, cy, 4.8, rgba(96, 165, 250, 1.0));
            canvas.fill_circle(cx - 1.4, cy - 1.5, 1.6, rgba(255, 255, 255, 0.72));
        }
        _ => {}
    }
}
