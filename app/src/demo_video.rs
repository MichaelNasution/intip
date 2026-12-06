use crate::model::{
    AppState, CalendarEventItem, ClipboardEntry, LyricLine, ShelfItem, TodoItem, ALL_PAGES,
};
use crate::notch::geometry::{expanded_geom, CompactKind, ExpandedKind, NotchGeom};
use crate::notch::state::NotchStateMachine;
use crate::platform::compositor::{COMPACT_SURF_W, PAGE_SURF_W};
use crate::platform::gfx::{rgba, D2dCanvas, FontWeight, GfxDevice, TextAlign};
use crate::render::{draw_compact_surface, draw_expanded_surface_at, HitRegion, NotchAction, NotchRuntime};
use crate::services;
use crate::settings_ui::{
    self, SettingsAction, SettingsHit, SettingsUiState, SETTINGS_H, SETTINGS_W,
};
use crate::time_util::LocalDateTime;
use crate::ui::pages::todo::visible_calendar_weeks;
use crate::ui::pages::PopupCardState;
use crate::ui::theme::ThemeTokens;
use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};

const CANVAS_W: f32 = 1280.0;
const CANVAS_H: f32 = 800.0;
const FPS: u32 = 60;
const FRAME_DT: f32 = 1.0 / (FPS as f32);
const TOTAL_FRAMES: u32 = 43 * FPS;
const NOTCH_SCALE: f32 = 1.15;
const SETTINGS_X: f32 = (CANVAS_W - SETTINGS_W) * 0.5;
const SETTINGS_Y: f32 = 166.0;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone)]
enum DemoAction {
    AimAtNotch,
    ExpandNotch,
    ToggleLyrics,
    AdvanceLyric,
    NextPage,
    ShelfClipboard,
    ShelfFiles,
    TodoToggleFirstPending,
    TodoToggleCalendar,
    TodoSelectOtherDay,
    PomoToggle,
    WaterAdd,
    ToolsSummarizeTab,
    ToolsRunSummarize,
    ToolsTranslateTab,
    DotsHover(bool),
    ShowWaterPopup,
    PopupWaterDrank,
    OpenSettings,
    SettingsTab(usize),
    SettingsStyle(&'static str),
    CloseSettings,
}

#[derive(Clone)]
struct ScheduledStep {
    frame: u32,
    caption: Option<&'static str>,
    action: DemoAction,
}

fn f_ms(ms: u32) -> u32 {
    (ms * FPS) / 1000
}

fn build_demo_schedule() -> Vec<ScheduledStep> {
    vec![
        ScheduledStep { frame: 0, caption: Some("Intip 1.4.0 · Compact Media Pill (Classic Mode)"), action: DemoAction::AimAtNotch },
        ScheduledStep { frame: f_ms(1100), caption: Some("Scene 1 · Hover Dwell -> Critically Damped Spring Expand"), action: DemoAction::ExpandNotch },
        ScheduledStep { frame: f_ms(2650), caption: Some("Scene 2 · Inline Synced Lyrics Morph (396 -> 520 DIP)"), action: DemoAction::ToggleLyrics },
        ScheduledStep { frame: f_ms(4050), caption: None, action: DemoAction::AdvanceLyric },
        ScheduledStep { frame: f_ms(4950), caption: None, action: DemoAction::AdvanceLyric },
        ScheduledStep { frame: f_ms(5900), caption: Some("Scene 2 · Morph Back to Standard Music View"), action: DemoAction::ToggleLyrics },
        ScheduledStep { frame: f_ms(6850), caption: Some("Scene 3 · Drag-and-Drop Shelf (Files & Clipboard)"), action: DemoAction::NextPage },
        ScheduledStep { frame: f_ms(7800), caption: None, action: DemoAction::ShelfClipboard },
        ScheduledStep { frame: f_ms(8950), caption: None, action: DemoAction::ShelfFiles },
        ScheduledStep { frame: f_ms(10000), caption: Some("Scene 4 · To-do Checklist & Side-by-Side Calendar Morph"), action: DemoAction::NextPage },
        ScheduledStep { frame: f_ms(10950), caption: None, action: DemoAction::TodoToggleFirstPending },
        ScheduledStep { frame: f_ms(11950), caption: Some("Scene 4 · Side-by-Side Calendar Morph (396 -> 644 DIP)"), action: DemoAction::TodoToggleCalendar },
        ScheduledStep { frame: f_ms(13150), caption: None, action: DemoAction::TodoSelectOtherDay },
        ScheduledStep { frame: f_ms(14300), caption: Some("Scene 4 · Return from Calendar to Checklist"), action: DemoAction::TodoToggleCalendar },
        ScheduledStep { frame: f_ms(15250), caption: Some("Scene 5 · Pomodoro Focus Timer (Start / Tick / Pause)"), action: DemoAction::NextPage },
        ScheduledStep { frame: f_ms(16050), caption: None, action: DemoAction::PomoToggle },
        ScheduledStep { frame: f_ms(18100), caption: None, action: DemoAction::PomoToggle },
        ScheduledStep { frame: f_ms(18750), caption: Some("Scene 6 · Water Tracker (+200 ml Animated Fill)"), action: DemoAction::NextPage },
        ScheduledStep { frame: f_ms(19650), caption: None, action: DemoAction::WaterAdd },
        ScheduledStep { frame: f_ms(20950), caption: None, action: DemoAction::WaterAdd },
        ScheduledStep { frame: f_ms(22250), caption: Some("Scene 7 · Widgets (100% Free Side-by-Side Cards)"), action: DemoAction::NextPage },
        ScheduledStep { frame: f_ms(23550), caption: Some("Scene 7 · Today Overview"), action: DemoAction::NextPage },
        ScheduledStep { frame: f_ms(24850), caption: Some("Scene 7 · Calendar Agenda"), action: DemoAction::NextPage },
        ScheduledStep { frame: f_ms(26150), caption: Some("Scene 7 · Offline Worldwide Prayer Times"), action: DemoAction::NextPage },
        ScheduledStep { frame: f_ms(27450), caption: Some("Scene 8 · Ask Intip (Smart Calc · 560x276 Overlay)"), action: DemoAction::NextPage },
        ScheduledStep { frame: f_ms(28950), caption: Some("Scene 8 · Offline 3-Bullet Extractive Summarizer"), action: DemoAction::ToolsSummarizeTab },
        ScheduledStep { frame: f_ms(29750), caption: None, action: DemoAction::ToolsRunSummarize },
        ScheduledStep { frame: f_ms(31450), caption: Some("Scene 8 · Built-in 27-Language Translator"), action: DemoAction::ToolsTranslateTab },
        ScheduledStep { frame: f_ms(33150), caption: Some("Scene 9 · Hover Page Dots -> Live Navigation Dock"), action: DemoAction::DotsHover(true) },
        ScheduledStep { frame: f_ms(34200), caption: Some("Scene 9 · Interactive 310x60 Drink Reminder Popup"), action: DemoAction::ShowWaterPopup },
        ScheduledStep { frame: f_ms(35350), caption: None, action: DemoAction::PopupWaterDrank },
        ScheduledStep { frame: f_ms(36200), caption: Some("Scene 10 · Settings Window (General)"), action: DemoAction::OpenSettings },
        ScheduledStep { frame: f_ms(37000), caption: Some("Scene 10 · Appearance Settings"), action: DemoAction::SettingsTab(3) },
        ScheduledStep { frame: f_ms(37900), caption: Some("Scene 10 · Switch Style -> Floating (Detached 8 DIP Pill)"), action: DemoAction::SettingsStyle("Floating") },
        ScheduledStep { frame: f_ms(39400), caption: Some("Scene 10 · Switch Style -> Classic (Flush Concave Ears)"), action: DemoAction::SettingsStyle("Classic") },
        ScheduledStep { frame: f_ms(40200), caption: Some("Scene 10 · Settings -> Widgets"), action: DemoAction::SettingsTab(6) },
        ScheduledStep { frame: f_ms(40800), caption: Some("Scene 10 · Settings -> Ask Intip"), action: DemoAction::SettingsTab(7) },
        ScheduledStep { frame: f_ms(41400), caption: Some("Scene 10 · Settings -> Prayer"), action: DemoAction::SettingsTab(11) },
        ScheduledStep { frame: f_ms(42000), caption: Some("Scene 10 · About Intip (100% Free, Zero PRO Badges)"), action: DemoAction::SettingsTab(14) },
        ScheduledStep { frame: f_ms(42700), caption: Some("Complete · Intip 1.4.0 Ready"), action: DemoAction::CloseSettings },
    ]
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0).max(0.0001)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn build_album_art_gradient() -> (u32, u32, std::sync::Arc<Vec<u8>>) {
    let mut bgra = Vec::with_capacity(64 * 64 * 4);
    for y in 0..64u32 {
        for x in 0..64u32 {
            let r = (165 + (x * 75 / 64)).min(255) as u8;
            let g = (72 + (y * 65 / 64)).min(255) as u8;
            let b = (130 + ((63 - x) * 95 / 64)).min(255) as u8;
            bgra.extend_from_slice(&[b, g, r, 255]);
        }
    }
    (64, 64, std::sync::Arc::new(bgra))
}

fn make_demo_state_and_rt() -> (AppState, NotchRuntime) {
    let now = LocalDateTime::now();
    let today_iso = now.format_iso_date();

    let mut state = AppState::default();
    state.settings.notch_style = "Classic".into();
    state.settings.size_scale = "115%".into();
    state.settings.open_trigger = "Hover".into();
    state.settings.enabled_pages = ALL_PAGES.iter().map(|p| p.id.to_string()).collect();
    state.settings.show_lyrics = true;
    state.settings.water_goal_liters = 2.0;
    state.settings.water_bottle_ml = 600;
    state.settings.water_drink_ml = 200;
    state.settings.water_consumed_ml = 1200;
    state.settings.water_in_bottle_ml = 400;
    state.settings.water_refills_today = 2;
    state.focus_minutes_today = 85;
    state.completed_pomodoros_today = 3;
    state.focus_history = vec![
        ("2026-12-01".into(), 50),
        ("2026-12-02".into(), 75),
        ("2026-12-03".into(), 40),
        ("2026-12-04".into(), 95),
        ("2026-12-05".into(), 65),
        (today_iso.clone(), 85),
    ];
    state.shelf = vec![
        ShelfItem { full_path: "C:\\Docs\\design_spec.pdf".into(), file_name: "design_spec.pdf".into(), size_bytes: 1_840_200 },
        ShelfItem { full_path: "C:\\Docs\\release_notes.md".into(), file_name: "release_notes.md".into(), size_bytes: 14_520 },
    ];
    state.clipboard_history = vec![
        ClipboardEntry { text: "cargo build --release && cargo test".into(), time_label: "09:14".into(), is_pinned: true },
        ClipboardEntry { text: "https://intip.app/docs/release-notes".into(), time_label: "10:02".into(), is_pinned: false },
    ];
    state.todos = vec![
        TodoItem { title: "Review spring physics & ear curves".into(), is_done: true, time_label: "08:30-09:15".into(), is_daily: false },
        TodoItem { title: "Verify all 10 free notch pages".into(), is_done: false, time_label: "14:00-15:00".into(), is_daily: false },
        TodoItem { title: "Evening hydration check".into(), is_done: false, time_label: "20:00".into(), is_daily: true },
    ];
    state.events = vec![
        CalendarEventItem { title: "Design Sync".into(), time_label: "10:00".into(), source: "Local".into(), date_iso: today_iso.clone() },
        CalendarEventItem { title: "Release QA Check".into(), time_label: "15:30".into(), source: "Local".into(), date_iso: today_iso },
    ];

    let mut rt = NotchRuntime::new(&state, false);
    rt.active_page = "Music".into();
    rt.is_playing = true;
    rt.has_media_session = true;
    rt.track_title = "Midnight City".into();
    rt.track_artist = "M83 · Hurry Up, We're Dreaming".into();
    rt.track_pos_sec = 42.0;
    rt.track_duration_sec = 244.0;
    rt.volume_pct = 72;
    rt.album_art_bgra = Some(build_album_art_gradient());
    rt.album_dominant_rgb = Some((204, 102, 168));
    rt.lyrics = vec![
        LyricLine { time_sec: 12.0, text: "Waiting in a car".into() },
        LyricLine { time_sec: 35.0, text: "Waiting for a ride in the dark".into() },
        LyricLine { time_sec: 52.0, text: "The night city grows".into() },
        LyricLine { time_sec: 68.0, text: "Look at the horizon glow".into() },
        LyricLine { time_sec: 84.0, text: "Looking out with open eyes".into() },
    ];
    rt.lyric_index = 1;
    rt.lyrics_state = services::LyricsState::Synced;
    rt.tools_input = "15% of 240".into();
    rt.tools_result = services::evaluate_smart_input("15% of 240").unwrap_or_else(|| "36".into());

    (state, rt)
}

fn clone_rt_snapshot(src: &NotchRuntime, base_state: &AppState) -> NotchRuntime {
    let mut dst = NotchRuntime::new(base_state, false);
    dst.active_page = src.active_page.clone();
    dst.show_lyrics_inline = src.show_lyrics_inline;
    dst.shelf_tab_clipboard = src.shelf_tab_clipboard;
    dst.dots_hover_t = src.dots_hover_t;
    dst.is_playing = src.is_playing;
    dst.has_media_session = src.has_media_session;
    dst.track_title = src.track_title.clone();
    dst.track_artist = src.track_artist.clone();
    dst.track_pos_sec = src.track_pos_sec;
    dst.track_duration_sec = src.track_duration_sec;
    dst.album_art_bgra = src.album_art_bgra.clone();
    dst.album_dominant_rgb = src.album_dominant_rgb;
    dst.volume_pct = src.volume_pct;
    dst.lyrics = src.lyrics.clone();
    dst.lyrics_state = src.lyrics_state;
    dst.lyric_index = src.lyric_index;
    dst.lyric_scroll_offset = src.lyric_scroll_offset;
    dst.pomo_mode = src.pomo_mode.clone();
    dst.pomo_remaining_sec = src.pomo_remaining_sec;
    dst.pomo_total_sec = src.pomo_total_sec;
    dst.pomo_running = src.pomo_running;
    dst.pomo_round = src.pomo_round;
    dst.tools_input = src.tools_input.clone();
    dst.tools_result = src.tools_result.clone();
    dst.ask_mode = src.ask_mode;
    dst.ask_translate_mode = src.ask_translate_mode;
    dst.translate_provider = src.translate_provider.clone();
    dst.todo_show_calendar = src.todo_show_calendar;
    dst.todo_cal_year = src.todo_cal_year;
    dst.todo_cal_month = src.todo_cal_month;
    dst.todo_cal_selected_date = src.todo_cal_selected_date.clone();
    dst.todo_cal_week_view = src.todo_cal_week_view;
    dst.todo_page_offset = src.todo_page_offset;
    dst
}

fn compute_expanded(state: &AppState, rt: &NotchRuntime) -> ExpandedKind {
    if rt.active_page == "Music" && rt.show_lyrics_inline && state.settings.show_lyrics {
        ExpandedKind::Lyrics
    } else if rt.active_page == "Todo" && rt.todo_show_calendar {
        let weeks = visible_calendar_weeks(
            rt.todo_cal_year,
            rt.todo_cal_month,
            state.settings.calendar_week_monday,
            rt.todo_cal_week_view,
        );
        ExpandedKind::TodoCalendar(weeks)
    } else if rt.active_page == "Tools" {
        ExpandedKind::AskOverlay
    } else {
        ExpandedKind::Standard
    }
}

struct DemoRecorder {
    state: AppState,
    rt: NotchRuntime,
    sm: NotchStateMachine,
    outgoing_rt: Option<NotchRuntime>,
    outgoing_kind: ExpandedKind,
    last_hits: Vec<HitRegion>,
    last_compact_hits: Vec<HitRegion>,
    settings_open: bool,
    settings_tab: usize,
    settings_ui: SettingsUiState,
    last_settings_hits: Vec<SettingsHit>,
    cursor_x: f32,
    cursor_y: f32,
    cursor_from_x: f32,
    cursor_from_y: f32,
    cursor_to_x: f32,
    cursor_to_y: f32,
    glide_start: u32,
    glide_end: u32,
    click_frame: Option<u32>,
    caption: String,
    pomo_tick_accum: u32,
}

impl DemoRecorder {
    fn new() -> Self {
        let (state, rt) = make_demo_state_and_rt();
        let sm = NotchStateMachine::new(false, CompactKind::Media, ExpandedKind::Standard, NOTCH_SCALE);
        Self {
            state,
            rt,
            sm,
            outgoing_rt: None,
            outgoing_kind: ExpandedKind::Standard,
            last_hits: Vec::new(),
            last_compact_hits: Vec::new(),
            settings_open: false,
            settings_tab: 0,
            settings_ui: SettingsUiState::default(),
            last_settings_hits: Vec::new(),
            cursor_x: 820.0,
            cursor_y: 190.0,
            cursor_from_x: 820.0,
            cursor_from_y: 190.0,
            cursor_to_x: 640.0,
            cursor_to_y: 22.0,
            glide_start: 0,
            glide_end: 45,
            click_frame: None,
            caption: String::new(),
            pomo_tick_accum: 0,
        }
    }

    fn notch_to_canvas(&self, lx: f32, ly: f32) -> (f32, f32) {
        let top_y = if self.state.settings.notch_style == "Floating" { 8.0 } else { 0.0 };
        (CANVAS_W * 0.5 + (lx - PAGE_SURF_W * 0.5) * NOTCH_SCALE, top_y + ly * NOTCH_SCALE)
    }

    fn compact_to_canvas(&self, cx: f32, cy: f32) -> (f32, f32) {
        let top_y = if self.state.settings.notch_style == "Floating" { 8.0 } else { 0.0 };
        (CANVAS_W * 0.5 + (cx - COMPACT_SURF_W * 0.5) * NOTCH_SCALE, top_y + cy * NOTCH_SCALE)
    }

    fn target_for_action(&self, action: &DemoAction) -> Option<(f32, f32)> {
        let exp_center = |pred: &dyn Fn(&NotchAction) -> bool| -> Option<(f32, f32)> {
            self.last_hits
                .iter()
                .find(|h| pred(&h.action))
                .map(|h| self.notch_to_canvas(h.x + h.w * 0.5, h.y + h.h * 0.5))
        };
        let settings_center = |pred: &dyn Fn(&SettingsAction) -> bool| -> Option<(f32, f32)> {
            self.last_settings_hits
                .iter()
                .find(|h| pred(&h.action))
                .map(|h| (SETTINGS_X + h.x + h.w * 0.5, SETTINGS_Y + h.y + h.h * 0.5))
        };
        match action {
            DemoAction::AimAtNotch | DemoAction::ExpandNotch => Some((CANVAS_W * 0.5, 22.0)),
            DemoAction::ToggleLyrics => exp_center(&|a| matches!(a, NotchAction::ToggleLyrics)),
            DemoAction::AdvanceLyric => exp_center(&|a| matches!(a, NotchAction::NextLyricLine)),
            DemoAction::NextPage => exp_center(&|a| matches!(a, NotchAction::NextPage)),
            DemoAction::ShelfClipboard => exp_center(&|a| matches!(a, NotchAction::ShelfTabClipboard)),
            DemoAction::ShelfFiles => exp_center(&|a| matches!(a, NotchAction::ShelfTabFiles)),
            DemoAction::TodoToggleFirstPending => exp_center(&|a| matches!(a, NotchAction::TodoToggle(1))),
            DemoAction::TodoToggleCalendar => exp_center(&|a| matches!(a, NotchAction::TodoToggleCalendar)),
            DemoAction::TodoSelectOtherDay => exp_center(&|a| {
                matches!(a, NotchAction::TodoCalSelectDate(d) if *d != self.rt.todo_cal_selected_date)
            }),
            DemoAction::PomoToggle => exp_center(&|a| matches!(a, NotchAction::PomoToggle)),
            DemoAction::WaterAdd => exp_center(&|a| matches!(a, NotchAction::WaterAdd)),
            DemoAction::ToolsSummarizeTab => exp_center(&|a| matches!(a, NotchAction::AskSetMode(1))),
            DemoAction::ToolsRunSummarize => exp_center(&|a| matches!(a, NotchAction::AskSummarize)),
            DemoAction::ToolsTranslateTab => exp_center(&|a| matches!(a, NotchAction::AskSetMode(2))),
            DemoAction::DotsHover(true) => {
                let g = expanded_geom(self.sm.expanded_kind);
                Some(self.notch_to_canvas(PAGE_SURF_W * 0.5, g.h - 10.0))
            }
            DemoAction::PopupWaterDrank => self
                .last_compact_hits
                .iter()
                .find(|h| matches!(h.action, NotchAction::PopupWaterDrank))
                .map(|h| self.compact_to_canvas(h.x + h.w * 0.5, h.y + h.h * 0.5)),
            DemoAction::SettingsTab(tab) => settings_center(&|a| matches!(a, SettingsAction::SelectTab(t) if t == tab)),
            DemoAction::SettingsStyle(st) => settings_center(&|a| matches!(a, SettingsAction::SetStyle(s) if s == st)),
            DemoAction::CloseSettings => settings_center(&|a| matches!(a, SettingsAction::CloseSettings)),
            _ => None,
        }
    }

    fn start_glide_to(&mut self, frame: u32, end_frame: u32, action: &DemoAction) {
        if let Some((tx, ty)) = self.target_for_action(action) {
            self.cursor_from_x = self.cursor_x;
            self.cursor_from_y = self.cursor_y;
            self.cursor_to_x = tx;
            self.cursor_to_y = ty;
            self.glide_start = frame;
            self.glide_end = end_frame.max(frame + 1);
        }
    }

    fn execute(&mut self, frame: u32, action: DemoAction) {
        self.click_frame = Some(frame);
        match action {
            DemoAction::AimAtNotch => {
                self.click_frame = None;
            }
            DemoAction::ExpandNotch => {
                let exp = compute_expanded(&self.state, &self.rt);
                self.sm.expand(exp);
            }
            DemoAction::ToggleLyrics => {
                self.outgoing_rt = Some(clone_rt_snapshot(&self.rt, &self.state));
                self.outgoing_kind = self.sm.expanded_kind;
                self.rt.show_lyrics_inline = !self.rt.show_lyrics_inline;
                let exp = compute_expanded(&self.state, &self.rt);
                self.sm.morph_expanded(exp, true);
            }
            DemoAction::AdvanceLyric => {
                if !self.rt.lyrics.is_empty() {
                    self.rt.lyric_index = (self.rt.lyric_index + 1) % self.rt.lyrics.len();
                    self.sm.trigger_lyric_transition(1.0);
                }
            }
            DemoAction::NextPage => {
                let pages = &self.state.settings.enabled_pages;
                if let Some(i) = pages.iter().position(|p| p.eq_ignore_ascii_case(&self.rt.active_page)) {
                    if i + 1 < pages.len() {
                        self.outgoing_rt = Some(clone_rt_snapshot(&self.rt, &self.state));
                        self.outgoing_kind = self.sm.expanded_kind;
                        self.rt.active_page = pages[i + 1].clone();
                        self.rt.todo_show_calendar = false;
                        self.rt.show_lyrics_inline = false;
                        let exp = compute_expanded(&self.state, &self.rt);
                        self.sm.morph_expanded(exp, false);
                        self.sm.trigger_page_slide(1.0);
                    }
                }
            }
            DemoAction::ShelfClipboard => self.rt.shelf_tab_clipboard = true,
            DemoAction::ShelfFiles => self.rt.shelf_tab_clipboard = false,
            DemoAction::TodoToggleFirstPending => {
                if let Some(item) = self.state.todos.get_mut(1) {
                    item.is_done = !item.is_done;
                }
            }
            DemoAction::TodoToggleCalendar => {
                self.outgoing_rt = Some(clone_rt_snapshot(&self.rt, &self.state));
                self.outgoing_kind = self.sm.expanded_kind;
                self.rt.todo_show_calendar = !self.rt.todo_show_calendar;
                let exp = compute_expanded(&self.state, &self.rt);
                self.sm.morph_expanded(exp, true);
            }
            DemoAction::TodoSelectOtherDay => {
                if let Some(iso) = self.last_hits.iter().find_map(|h| match &h.action {
                    NotchAction::TodoCalSelectDate(d) if *d != self.rt.todo_cal_selected_date => Some(d.clone()),
                    _ => None,
                }) {
                    self.rt.todo_cal_selected_date = iso;
                }
            }
            DemoAction::PomoToggle => {
                self.rt.pomo_running = !self.rt.pomo_running;
                self.pomo_tick_accum = 0;
            }
            DemoAction::WaterAdd => {
                let sip = self.state.settings.water_drink_ml;
                let drunk = self.state.settings.water_in_bottle_ml.min(sip);
                self.state.settings.water_in_bottle_ml = self.state.settings.water_in_bottle_ml.saturating_sub(drunk);
                self.state.settings.water_consumed_ml += drunk;
            }
            DemoAction::ToolsSummarizeTab => {
                self.rt.ask_mode = 1;
                self.rt.ask_translate_mode = false;
                self.rt.tools_input = "Intip renders directly with Windows.UI.Composition and Direct2D at display refresh rate. Spring physics drive every expand, collapse, and page morph animation. All productivity modules remain free without paywalls.".into();
                self.rt.tools_result = "Ready to summarize".into();
                self.rt.translate_provider.clear();
            }
            DemoAction::ToolsRunSummarize => {
                self.rt.tools_result = services::summarize_offline_extractive(&self.rt.tools_input);
                self.rt.translate_provider = "Instant offline summary".into();
            }
            DemoAction::ToolsTranslateTab => {
                self.rt.ask_mode = 2;
                self.rt.ask_translate_mode = true;
                self.rt.tools_input = "Selamat pagi, apa kabar?".into();
                self.rt.tools_result = "Good morning, how are you?".into();
                self.rt.translate_provider = "Instant translation preview".into();
            }
            DemoAction::DotsHover(on) => {
                self.click_frame = None;
                self.rt.dots_hovered = on;
                self.sm.set_dots_hovered(on);
            }
            DemoAction::ShowWaterPopup => {
                self.click_frame = None;
                self.rt.dots_hovered = false;
                self.sm.set_dots_hovered(false);
                self.rt.popup_card = Some(PopupCardState::WaterDrink { next_ml: 200 });
                self.sm.set_compact_kind(CompactKind::PopupCard, None);
                self.sm.collapse();
            }
            DemoAction::PopupWaterDrank => {
                self.rt.popup_card = None;
                self.state.settings.water_consumed_ml += 200;
                self.state.settings.water_in_bottle_ml = self.state.settings.water_in_bottle_ml.saturating_sub(200);
                self.sm.set_compact_kind(CompactKind::Media, None);
            }
            DemoAction::OpenSettings => {
                self.settings_open = true;
                self.settings_tab = 0;
            }
            DemoAction::SettingsTab(tab) => {
                self.settings_tab = tab;
            }
            DemoAction::SettingsStyle(style) => {
                let _ = settings_ui::apply_settings_action(&mut self.state, &SettingsAction::SetStyle(style.into()));
            }
            DemoAction::CloseSettings => {
                self.settings_open = false;
            }
        }
    }

    fn step_frame(&mut self, frame: u32, schedule: &[ScheduledStep]) {
        // Trigger scheduled actions whose frame matches
        for step in schedule {
            if step.frame == frame {
                if let Some(cap) = step.caption {
                    self.caption = cap.to_string();
                }
                self.execute(frame, step.action.clone());
                break;
            }
        }

        // Start smooth pointer glide 20 frames before upcoming interactive actions
        for step in schedule {
            if step.frame == frame + 20 {
                self.start_glide_to(frame, step.frame, &step.action);
                break;
            }
        }

        // Interpolate cursor smoothly
        if frame <= self.glide_end {
            let t = ((frame.saturating_sub(self.glide_start)) as f32)
                / ((self.glide_end.saturating_sub(self.glide_start)).max(1) as f32);
            let k = smoothstep(0.0, 1.0, t);
            self.cursor_x = lerp(self.cursor_from_x, self.cursor_to_x, k);
            self.cursor_y = lerp(self.cursor_from_y, self.cursor_to_y, k);
        }

        // Advance real springs at 60 Hz
        let fast = self.state.settings.animation_speed == "Fast";
        let (_settled, slide_finished, morph_finished) = self.sm.step(FRAME_DT, fast);
        self.rt.dots_hover_t = self.sm.dots_hover_spring.pos;
        self.rt.lyric_scroll_offset = self.sm.lyric_scroll_spring.pos;
        if slide_finished || morph_finished {
            self.outgoing_rt = None;
        }

        // Advance active playback progress and Pomodoro countdown deterministically
        if self.rt.is_playing {
            self.rt.track_pos_sec += f64::from(FRAME_DT);
        }
        if self.rt.pomo_running && self.rt.pomo_remaining_sec > 0 {
            self.pomo_tick_accum += 1;
            if self.pomo_tick_accum >= FPS {
                self.pomo_tick_accum = 0;
                self.rt.pomo_remaining_sec -= 1;
            }
        }

        let top_y = if self.state.settings.notch_style == "Floating" { 8.0 } else { 0.0 };
        self.rt.hover_x = PAGE_SURF_W * 0.5 + (self.cursor_x - CANVAS_W * 0.5) / NOTCH_SCALE;
        self.rt.hover_y = (self.cursor_y - top_y) / NOTCH_SCALE;
    }

    fn draw_frame(&mut self, canvas: &D2dCanvas<'_>, frame: u32) {
        self.draw_desktop_backdrop(canvas, frame);
        self.draw_live_notch(canvas, frame);
        if self.settings_open {
            self.draw_live_settings(canvas);
        }
        self.draw_caption_and_cursor(canvas, frame);
    }

    fn draw_desktop_backdrop(&self, canvas: &D2dCanvas<'_>, frame: u32) {
        canvas.fill_gradient_rounded_rect(
            0.0, 0.0, CANVAS_W, CANVAS_H, 0.0,
            rgba(18, 26, 44, 1.0), rgba(10, 14, 24, 1.0), true,
        );
        canvas.fill_radial_glow_rect(
            320.0, 260.0, 520.0, 360.0,
            rgba(56, 114, 210, 0.24), rgba(56, 114, 210, 0.0),
            0.0, 0.0, CANVAS_W, CANVAS_H,
        );
        canvas.fill_radial_glow_rect(
            980.0, 520.0, 480.0, 340.0,
            rgba(124, 58, 237, 0.18), rgba(124, 58, 237, 0.0),
            0.0, 0.0, CANVAS_W, CANVAS_H,
        );

        // Minimal translucent Windows taskbar strip at bottom
        let tb_y = CANVAS_H - 42.0;
        canvas.fill_rounded_rect(0.0, tb_y, CANVAS_W, 42.0, 0.0, rgba(16, 20, 30, 0.84));
        canvas.draw_line(0.0, tb_y, CANVAS_W, tb_y, 1.0, rgba(255, 255, 255, 0.08));
        for i in 0..5 {
            let ix = CANVAS_W * 0.5 - 78.0 + (i as f32) * 34.0;
            let col = if i == 2 { rgba(59, 130, 246, 0.85) } else { rgba(255, 255, 255, 0.22) };
            canvas.fill_rounded_rect(ix, tb_y + 11.0, 20.0, 20.0, 5.0, col);
        }
        let secs = frame / FPS;
        let clk = format!("17:04:{:02}", (15 + secs) % 60);
        canvas.draw_text(
            &clk,
            CANVAS_W - 88.0, tb_y + 6.0, 72.0, 30.0,
            11.0, FontWeight::SemiBold, TextAlign::Right, false,
            rgba(226, 232, 240, 0.88),
        );
    }

    fn draw_animated_eq(
        &self,
        canvas: &D2dCanvas<'_>,
        x0: f32,
        cy: f32,
        scale: f32,
        alpha: f32,
        frame: u32,
    ) {
        if alpha <= 0.02 || !self.rt.is_playing {
            return;
        }
        let durations = [0.52_f32, 0.68, 0.82, 0.64, 0.56];
        let lows = [0.24_f32, 0.34, 0.40, 0.30, 0.24];
        let peaks = [0.52_f32, 0.88, 1.0, 0.84, 0.48];
        let t_sec = (frame as f32) * FRAME_DT;
        for i in 0..5 {
            let phase = (t_sec / durations[i]).fract();
            let tri = 1.0 - (phase * 2.0 - 1.0).abs();
            let frac = lerp(lows[i], peaks[i], tri);
            let h = 13.0 * scale * frac;
            let bx = x0 + (i as f32) * 3.6 * scale;
            canvas.fill_rounded_rect(
                bx,
                cy - h * 0.5,
                2.1 * scale,
                h,
                1.0 * scale,
                rgba(241, 245, 249, 0.94 * alpha),
            );
        }
    }

    fn draw_live_notch(&mut self, canvas: &D2dCanvas<'_>, frame: u32) {
        let classic = self.state.settings.notch_style != "Floating";
        let top_y = if classic { 0.0 } else { 8.0 };
        let g: NotchGeom = self.sm.current_geom(NOTCH_SCALE);
        let sx = (CANVAS_W - g.w) * 0.5;
        let sy = top_y;
        let bg = ThemeTokens::notch_bg(&self.state.settings.theme_style);
        let border = rgba(255, 255, 255, if classic { 0.0 } else { 0.13 });

        if classic {
            canvas.fill_rounded_rect(sx - 2.0, 2.0, g.w + 4.0, g.h + 4.0, g.radius + 2.0, rgba(0, 0, 0, 0.36));
            canvas.draw_concave_shell(sx, sy, g.w, g.h, g.radius, g.ear, bg, border);
        } else {
            canvas.fill_rounded_rect(sx - 3.0, sy + 5.0, g.w + 6.0, g.h + 4.0, g.radius + 2.0, rgba(0, 0, 0, 0.30));
            canvas.fill_rounded_rect(sx - 1.0, sy + 2.0, g.w + 2.0, g.h + 1.0, g.radius + 1.0, rgba(0, 0, 0, 0.42));
            canvas.fill_rounded_rect(sx, sy, g.w, g.h, g.radius, bg);
            canvas.draw_rounded_rect(sx + 0.5, sy + 0.5, g.w - 1.0, g.h - 1.0, g.radius, 1.0, border);
        }

        let open_t = self.sm.open_spring.pos.clamp(0.0, 1.0);
        let compact_op = 1.0 - smoothstep(0.0, 0.30, open_t);
        let page_op = smoothstep(0.28, 0.82, open_t);
        let exp_scale = lerp(0.94, 1.0, open_t) * NOTCH_SCALE;
        let exp_dy = lerp(-8.0 * NOTCH_SCALE, 0.0, open_t);

        let cg = self.sm.current_compact_geom();
        let c_scale = lerp(1.0, 0.94, open_t) * NOTCH_SCALE;
        let compact_dy = lerp(0.0, 4.0 * NOTCH_SCALE, open_t);

        let exp_g = expanded_geom(self.sm.expanded_kind);
        let ox = (PAGE_SURF_W - exp_g.w) * 0.5;

        canvas.with_notch_clip(sx, sy, g.w, g.h, g.radius, g.ear, classic, || {
            if compact_op > 0.01 {
                let cx = CANVAS_W * 0.5 - (COMPACT_SURF_W * 0.5) * c_scale;
                let cy = top_y + compact_dy;
                canvas.with_opacity_layer(sx - 20.0, top_y, g.w + 40.0, g.h + 20.0, compact_op, || {
                    canvas.with_scaled_origin(cx, cy, c_scale, || {
                        self.last_compact_hits = draw_compact_surface(
                            canvas,
                            &self.state,
                            &self.rt,
                            self.sm.compact_kind,
                            cg.w,
                            cg.h,
                        );
                    });
                    if self.sm.compact_kind == CompactKind::Media {
                        self.draw_animated_eq(
                            canvas,
                            sx + g.w - 32.0 * NOTCH_SCALE,
                            top_y + g.h * 0.5 + compact_dy,
                            c_scale,
                            compact_op,
                            frame,
                        );
                    }
                });
            }

            if page_op > 0.01 {
                let px_base = CANVAS_W * 0.5 - (PAGE_SURF_W * 0.5) * exp_scale;
                let py_base = top_y + exp_dy;
                let slide_span = exp_g.w * NOTCH_SCALE * 0.36;

                if self.sm.morph_crossfading {
                    let mt = self.sm.morph_fade_spring.pos.clamp(0.0, 1.0);
                    if let Some(ref prev) = self.outgoing_rt {
                        let pg = expanded_geom(self.outgoing_kind);
                        let pox = (PAGE_SURF_W - pg.w) * 0.5;
                        let sa = exp_scale * lerp(1.0, 0.96, mt);
                        let ax = CANVAS_W * 0.5 - (PAGE_SURF_W * 0.5) * sa;
                        canvas.with_opacity_layer(sx - 40.0, top_y, g.w + 80.0, g.h + 40.0, page_op * (1.0 - mt), || {
                            canvas.with_scaled_origin(ax, py_base, sa, || {
                                let _ = draw_expanded_surface_at(canvas, &self.state, prev, &prev.active_page, pox, pg.w, pg.h, false);
                            });
                        });
                    }
                    let sb = exp_scale * lerp(0.96, 1.0, mt);
                    let bx = CANVAS_W * 0.5 - (PAGE_SURF_W * 0.5) * sb;
                    canvas.with_opacity_layer(sx - 40.0, top_y, g.w + 80.0, g.h + 40.0, page_op * mt, || {
                        canvas.with_scaled_origin(bx, py_base, sb, || {
                            self.last_hits = draw_expanded_surface_at(canvas, &self.state, &self.rt, &self.rt.active_page, ox, exp_g.w, exp_g.h, false);
                        });
                    });
                } else if self.sm.sliding_pages {
                    let st = self.sm.slide_spring.pos.clamp(0.0, 1.0);
                    let dir = self.sm.slide_dir;
                    if let Some(ref prev) = self.outgoing_rt {
                        let pg = expanded_geom(self.outgoing_kind);
                        let pox = (PAGE_SURF_W - pg.w) * 0.5;
                        let ax = px_base - dir * st * slide_span;
                        canvas.with_opacity_layer(sx - 40.0, top_y, g.w + 80.0, g.h + 40.0, page_op * (1.0 - st), || {
                            canvas.with_scaled_origin(ax, py_base, exp_scale, || {
                                let _ = draw_expanded_surface_at(canvas, &self.state, prev, &prev.active_page, pox, pg.w, pg.h, false);
                            });
                        });
                    }
                    let bx = px_base + dir * (1.0 - st) * slide_span;
                    canvas.with_opacity_layer(sx - 40.0, top_y, g.w + 80.0, g.h + 40.0, page_op * st, || {
                        canvas.with_scaled_origin(bx, py_base, exp_scale, || {
                            self.last_hits = draw_expanded_surface_at(canvas, &self.state, &self.rt, &self.rt.active_page, ox, exp_g.w, exp_g.h, false);
                        });
                    });
                } else {
                    canvas.with_opacity_layer(sx - 20.0, top_y, g.w + 40.0, g.h + 40.0, page_op, || {
                        canvas.with_scaled_origin(px_base, py_base, exp_scale, || {
                            self.last_hits = draw_expanded_surface_at(canvas, &self.state, &self.rt, &self.rt.active_page, ox, exp_g.w, exp_g.h, false);
                        });
                    });
                }

                let show_exp_eq = self.rt.active_page != "Shelf" && self.sm.expanded_kind != ExpandedKind::Lyrics && self.rt.is_playing;
                if show_exp_eq {
                    let raised = matches!(self.rt.active_page.as_str(), "Music" | "Todo") && !self.rt.todo_show_calendar;
                    let eq_cy = top_y + exp_dy + (if raised { 27.0 } else { 15.0 }) * exp_scale;
                    self.draw_animated_eq(
                        canvas,
                        sx + g.w - 47.0 * NOTCH_SCALE,
                        eq_cy,
                        exp_scale,
                        page_op,
                        frame,
                    );
                }
            }
        });
    }

    fn draw_live_settings(&mut self, canvas: &D2dCanvas<'_>) {
        canvas.fill_rounded_rect(SETTINGS_X - 8.0, SETTINGS_Y + 6.0, SETTINGS_W + 16.0, SETTINGS_H + 10.0, 18.0, rgba(0, 0, 0, 0.34));
        canvas.fill_rounded_rect(SETTINGS_X - 3.0, SETTINGS_Y + 2.0, SETTINGS_W + 6.0, SETTINGS_H + 4.0, 14.0, rgba(0, 0, 0, 0.45));

        let local_cx = self.cursor_x - SETTINGS_X;
        let local_cy = self.cursor_y - SETTINGS_Y;
        let hovered_idx = self.last_settings_hits.iter().position(|h| h.contains(local_cx, local_cy));

        canvas.with_rounded_clip(SETTINGS_X, SETTINGS_Y, SETTINGS_W, SETTINGS_H, 12.0, || {
            canvas.with_scaled_origin(SETTINGS_X, SETTINGS_Y, 1.0, || {
                canvas.fill_rounded_rect(0.0, 0.0, SETTINGS_W, SETTINGS_H, 12.0, ThemeTokens::settings_bg());
                let (hits, _) = settings_ui::draw_settings_canvas(
                    canvas,
                    &self.state,
                    self.settings_tab,
                    0.0,
                    &self.settings_ui,
                    None,
                    hovered_idx,
                    SETTINGS_W,
                    SETTINGS_H,
                );
                self.last_settings_hits = hits;
            });
        });
    }

    fn draw_caption_and_cursor(&self, canvas: &D2dCanvas<'_>, frame: u32) {
        if !self.caption.is_empty() {
            let cap_w = (canvas.measure_text_width(&self.caption, 11.5, FontWeight::SemiBold) + 28.0).clamp(180.0, 460.0);
            let cap_y = CANVAS_H - 80.0;
            canvas.fill_rounded_rect(18.0, cap_y, cap_w, 28.0, 14.0, rgba(12, 16, 26, 0.84));
            canvas.draw_rounded_rect(18.0, cap_y, cap_w, 28.0, 14.0, 1.0, rgba(255, 255, 255, 0.14));
            canvas.draw_text(
                &self.caption,
                18.0, cap_y, cap_w, 28.0,
                11.5, FontWeight::SemiBold, TextAlign::Center, false,
                rgba(241, 245, 249, 0.96),
            );
        }

        if let Some(cf) = self.click_frame {
            if frame >= cf && frame < cf + 16 {
                let p = (frame - cf) as f32 / 16.0;
                let r = lerp(5.0, 20.0, p);
                canvas.draw_circle(self.cursor_x, self.cursor_y, r, 2.0, rgba(96, 165, 250, (1.0 - p) * 0.85));
            }
        }

        let x = self.cursor_x;
        let y = self.cursor_y;
        let outline = [
            (x - 1.0, y - 1.0),
            (x - 1.0, y + 18.0),
            (x + 4.5, y + 13.5),
            (x + 9.0, y + 20.0),
            (x + 12.0, y + 18.5),
            (x + 7.5, y + 12.0),
            (x + 13.5, y + 12.0),
        ];
        canvas.fill_polygon(&outline, rgba(0, 0, 0, 0.72));
        let arrow = [
            (x, y),
            (x, y + 16.0),
            (x + 4.5, y + 12.0),
            (x + 8.5, y + 18.5),
            (x + 10.5, y + 17.5),
            (x + 6.5, y + 11.0),
            (x + 12.0, y + 11.0),
        ];
        canvas.fill_polygon(&arrow, rgba(255, 255, 255, 0.98));
    }
}

pub fn record_demo_video(mp4_path: &Path, ffmpeg_path: &str) -> Result<(), String> {
    if let Some(parent) = mp4_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let mp4_str = mp4_path.to_str().ok_or_else(|| "Invalid MP4 output path".to_string())?;

    let gfx = GfxDevice::new().map_err(|e| format!("GfxDevice::new failed: {e}"))?;
    let renderer = gfx
        .create_frame_renderer(CANVAS_W as u32, CANVAS_H as u32, 1.0)
        .map_err(|e| format!("create_frame_renderer failed: {e}"))?;

    let mut child = Command::new(ffmpeg_path)
        .args([
            "-y",
            "-loglevel",
            "warning",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "bgra",
            "-s",
            "1280x800",
            "-r",
            "60",
            "-i",
            "-",
            "-c:v",
            "libx264",
            "-preset",
            "fast",
            "-crf",
            "18",
            "-pix_fmt",
            "yuv420p",
            "-movflags",
            "+faststart",
            mp4_str,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("Failed to spawn ffmpeg ({ffmpeg_path}): {e}"))?;

    let stderr_handle = child.stderr.take().map(|mut pipe| {
        std::thread::spawn(move || {
            let mut buf = String::new();
            let _ = pipe.read_to_string(&mut buf);
            buf
        })
    });

    let mut recorder = DemoRecorder::new();
    let schedule = build_demo_schedule();
    let mut frame_buf = vec![0u8; (CANVAS_W as usize) * (CANVAS_H as usize) * 4];
    let mut write_err: Option<String> = None;

    if let Some(mut stdin) = child.stdin.take() {
        for frame in 0..TOTAL_FRAMES {
            recorder.step_frame(frame, &schedule);
            if let Err(e) = renderer.render_bgra(&gfx, &mut frame_buf, |canvas| {
                recorder.draw_frame(canvas, frame);
            }) {
                write_err = Some(format!("render_bgra failed at frame {frame}: {e}"));
                break;
            }
            if let Err(e) = stdin.write_all(&frame_buf) {
                write_err = Some(format!("ffmpeg stdin write failed at frame {frame}: {e}"));
                break;
            }
        }
        let _ = stdin.flush();
        drop(stdin);
    }

    let status = child.wait().map_err(|e| format!("ffmpeg wait failed: {e}"))?;
    let stderr_txt = stderr_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();

    if let Some(err) = write_err {
        return Err(format!("{err}\nffmpeg stderr: {stderr_txt}"));
    }
    if !status.success() {
        return Err(format!("ffmpeg exited with {status}\nstderr: {stderr_txt}"));
    }
    Ok(())
}
