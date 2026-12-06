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
use crate::services::LyricsState;
use std::sync::Arc;
use std::time::Instant;

#[derive(Debug, Clone)]
pub enum HudKind {
    Text(String),
    Volume { pct: i32, muted: bool },
    Brightness { pct: u8 },
    Toggle { icon: &'static str, label: String, on: bool },
}

#[derive(Debug, Clone)]
pub enum PopupCardState {
    WaterDrink { next_ml: u32 },
    WaterRefill,
    TodoReminder { idx: usize, title: String, subtitle: String },
    OcrResult { lines: usize, text: String },
    AppNotification { app: String, title: String, body: String, show_preview: bool },
    PomodoroTransition { title: String, subtitle: String },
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
    PomoSkip,
    PomoReset,
    WaterAdd,
    WaterRefill,
    WaterSub,
    WaterReset,
    TodoToggle(usize),
    TodoDelete(usize),
    TodoEdit(usize),
    TodoStartAdd,
    TodoCancelAdd,
    TodoAddQuick,
    TodoToggleEdit,
    TodoToggleDaily,
    TodoFocusTime,
    TodoPagePrev,
    TodoPageNext,
    TodoToggleCalendar,
    TodoCalPrevMonth,
    TodoCalNextMonth,
    TodoCalToday,
    TodoCalSelectDate(String),
    TodoCalToggleView,
    TodoFocusInput,
    TodoToggleNotes,
    NoteSelect(usize),
    NoteNew,
    NoteFocusTitle,
    NoteFocusBody,
    NoteSave,
    NoteDelete(usize),
    NoteTogglePin(usize),
    NoteSetColor(String),
    NoteCopy,
    NoteToTodo,
    NoteSyncNow,
    NoteOpenExternal,
    NotePagePrev,
    NotePageNext,
    ShelfTabFiles,
    ShelfTabClipboard,
    ShelfClear,
    ShelfPage(usize),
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
    ToolsPasteClipboard,
    AskToggleMode,
    AskSetMode(u8),
    AskSummarize,
    AskNewChat,
    AskSubmit,
    TranslateSwap,
    TranslateOpenPicker(bool),
    TranslatePickLang(String),
    CalendarAddQuick,
    CalendarSyncIcs,
    ClearNotifications,
    PopupDismiss,
    PopupWaterDrank,
    PopupWaterSnooze,
    PopupWaterRefilled,
    PopupTodoLater(usize),
    PopupTodoDone(usize),
    PopupAskWithText(String),
    PopupOpenToday,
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
    pub shelf_page: usize,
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
    pub lyric_scroll_offset: f32,
    pub last_lyrics_key: String,
    pub pomo_mode: String,
    pub pomo_remaining_sec: u32,
    pub pomo_total_sec: u32,
    pub pomo_running: bool,
    pub pomo_round: u8,
    pub hud_message: Option<HudKind>,
    pub popup_card: Option<PopupCardState>,
    pub started_at: Instant,
    pub shelf_drag_over: bool,
    pub water_reset_confirm_until: Option<Instant>,
    pub tools_input: String,
    pub tools_result: String,
    pub ask_loading: bool,
    pub ask_mode: u8, // 0 = Ask, 1 = Summarize, 2 = Translate
    pub ask_translate_mode: bool,
    pub ask_chat_history: Vec<(String, String)>,
    pub translate_src: String,
    pub translate_dst: String,
    pub translate_picker: Option<bool>,
    pub translate_search: String,
    pub translate_undo: Vec<String>,
    pub translate_redo: Vec<String>,
    pub translate_provider: String,
    pub todo_draft: String,
    pub todo_edit_index: Option<usize>,
    pub todo_time_focused: bool,
    pub todo_draft_time: String,
    pub todo_draft_daily: bool,
    pub todo_adding: bool,
    pub todo_editing: bool,
    pub todo_show_calendar: bool,
    pub todo_cal_year: i32,
    pub todo_cal_month: u32,
    pub todo_cal_selected_date: String,
    pub todo_cal_week_view: bool,
    pub todo_page_offset: usize,
    pub todo_show_notes: bool,
    pub selected_note_idx: usize,
    pub notes_page_offset: usize,
    pub note_draft_title: String,
    pub note_draft_body: String,
    pub note_draft_color: String,
    pub note_draft_dirty: bool,
    pub note_focus: u8,
    pub notes_sync_status: String,
    pub notes_syncing: bool,
    pub notes_provider_active: String,
    pub tools_focused: bool,
    pub is_pinned: bool,
}

impl NotchRuntime {
    pub fn new(state: &AppState, is_screenshot_mode: bool) -> Self {
        let now = crate::time_util::LocalDateTime::now();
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
        let active_provider = crate::services::detect_microsoft_notes_provider(&state.settings.notes_provider).to_string();
        let sync_lbl = crate::services::provider_display_name(&active_provider).to_string();
        let first_note = state.notes.first();
        Self {
            active_page: first_page,
            show_lyrics_inline: if is_screenshot_mode {
                true
            } else {
                state.settings.show_lyrics && state.settings.lyrics_inline_enabled
            },
            show_volume_popover: false,
            shelf_tab_clipboard: false,
            shelf_page: 0,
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
            track_source: String::new(),
            track_pos_sec: if is_screenshot_mode { 3.0 } else { 0.0 },
            track_duration_sec: if is_screenshot_mode { 218.0 } else { 0.0 },
            track_pos_updated: Instant::now(),
            scrub_preview_ratio: None,
            album_art_bgra: None,
            album_dominant_rgb: None,
            volume_pct: if is_screenshot_mode { 68 } else { 65 },
            muted: false,
            lyrics: preview_lyrics,
            lyrics_state: if is_screenshot_mode {
                LyricsState::Synced
            } else {
                LyricsState::Idle
            },
            lyric_index: if is_screenshot_mode { 1 } else { 0 },
            lyric_scroll_offset: 0.0,
            last_lyrics_key: String::new(),
            pomo_mode: "Work".into(),
            pomo_remaining_sec: work_sec,
            pomo_total_sec: work_sec,
            pomo_running: false,
            pomo_round: 1,
            hud_message: None,
            popup_card: None,
            started_at: Instant::now(),
            shelf_drag_over: false,
            water_reset_confirm_until: None,
            tools_input: if is_screenshot_mode { "$100 to IDR".into() } else { String::new() },
            tools_result: if is_screenshot_mode {
                "100 USD = 1620500.00 IDR".into()
            } else {
                "Math, units, FX, translation, or Ask Intip...".into()
            },
            ask_loading: false,
            ask_mode: 0,
            ask_translate_mode: false,
            ask_chat_history: Vec::new(),
            translate_src: "auto".into(),
            translate_dst: "en".into(),
            translate_picker: None,
            translate_search: String::new(),
            translate_undo: Vec::new(),
            translate_redo: Vec::new(),
            translate_provider: String::new(),
            todo_draft: String::new(),
            todo_edit_index: None,
            todo_time_focused: false,
            todo_draft_time: String::new(),
            todo_draft_daily: false,
            todo_adding: false,
            todo_editing: false,
            todo_show_calendar: false,
            todo_cal_year: now.year,
            todo_cal_month: now.month,
            todo_cal_selected_date: now.format_iso_date(),
            todo_cal_week_view: state.settings.calendar_default_week,
            todo_page_offset: 0,
            todo_show_notes: false,
            selected_note_idx: 0,
            notes_page_offset: 0,
            note_draft_title: first_note.map(|n| n.title.clone()).unwrap_or_default(),
            note_draft_body: first_note.map(|n| n.body.clone()).unwrap_or_default(),
            note_draft_color: first_note.map(|n| n.color.clone()).unwrap_or_else(|| "Yellow".into()),
            note_draft_dirty: false,
            note_focus: 0,
            notes_sync_status: sync_lbl,
            notes_syncing: false,
            notes_provider_active: active_provider,
            tools_focused: false,
            is_pinned: is_screenshot_mode,
        }
    }

    pub fn mascot_phase_ms(&self) -> u64 {
        self.started_at.elapsed().as_millis() as u64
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
