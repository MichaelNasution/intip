#![windows_subsystem = "windows"]

mod anim;
mod demo_video;
mod json_mini;
mod model;
mod notch;
mod platform;
mod render;
mod services;
mod settings_ui;
mod time_util;
mod ui;

use model::{
    load_state, save_state, AppState, CalendarEventItem, ClipboardEntry, LyricLine, NoteItem,
    ShelfItem, TodoItem,
};
use notch::geometry::{
    compact_lyrics_geom, expanded_geom, CompactKind, ExpandedKind, NotchGeom,
};
use notch::state::{NotchStateMachine, HOVER_CLOSE_DELAY_MS, HOVER_OPEN_DELAY_MS};
use platform::compositor::{surface_origin_px, NotchCompositor, COMPACT_SURF_W, PAGE_SURF_W};
use platform::frame_clock::FrameClock;
use platform::gfx::{D2dCanvas, GfxDevice, WindowSwapSurface};
use platform::hooks::KeyboardHookHandle;
use platform::ole_dnd::{self, WM_SHELF_DRAG_ENTER, WM_SHELF_DROPPED};
use platform::power::{parse_power_setting_change, PowerNotifyHandles, PowerSettingEvent};
use platform::window::{
    acquire_single_instance, apply_notch_hit_region, create_borderless_settings_window,
    create_fixed_notch_window, ensure_topmost, enumerate_monitors, fixed_window_dip,
    init_dpi_awareness, install_foreground_hook, is_fullscreen_active, position_fixed_window,
    selected_monitor, set_empty_hit_region, set_notch_keyboard_focusable,
    system_animations_enabled, uninstall_foreground_hook, MonitorRect,
};
use render::{
    draw_compact_surface, draw_expanded_surface_at, draw_offscreen_state, HitRegion, HudKind,
    NotchAction, NotchRuntime,
};
use ui::pages::PopupCardState;
use settings_ui::{
    apply_settings_action, draw_settings_canvas, render_settings_window, SettingsAction,
    SettingsHit, SettingsUiState, SETTINGS_H, SETTINGS_W,
};
use std::cell::RefCell;
use std::collections::HashSet;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;
use time_util::LocalDateTime;
use ui::icons;
use ui::theme::ThemeTokens;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::System::DataExchange::{AddClipboardFormatListener, RemoveClipboardFormatListener};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Recovery::{
    RegisterApplicationRestart, RESTART_NO_CRASH, RESTART_NO_HANG,
};
use windows::Win32::UI::Accessibility::HWINEVENTHOOK;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, RegisterHotKey, ReleaseCapture, SetCapture, TrackMouseEvent, UnregisterHotKey,
    MOD_ALT, MOD_CONTROL, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows::Win32::UI::Shell::{
    ShellExecuteW, Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE,
    NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DefWindowProcW, DestroyMenu, DestroyWindow, DispatchMessageW,
    GetClientRect, GetCursorPos, KillTimer, LoadCursorW, LoadIconW, MsgWaitForMultipleObjectsEx,
    PeekMessageW, PostMessageW, PostQuitMessage, RegisterClassExW, RegisterWindowMessageW,
    SendMessageW, SetCursor, SetForegroundWindow, SetTimer, SetWindowPos, ShowWindow, TrackPopupMenu,
    TranslateMessage, IDC_ARROW, IDC_HAND, IDI_APPLICATION, MA_NOACTIVATE, MF_CHECKED, MF_POPUP,
    MF_SEPARATOR, MF_STRING, MF_UNCHECKED, MSG, MWMO_INPUTAVAILABLE, PM_REMOVE, QS_ALLINPUT,
    SWP_NOACTIVATE, SWP_NOZORDER, SW_SHOW, TPM_BOTTOMALIGN, TPM_LEFTALIGN, WM_APP, WM_CHAR,
    WM_CLIPBOARDUPDATE, WM_CLOSE, WM_COMMAND, WM_DESTROY, WM_DEVICECHANGE, WM_DPICHANGED,
    WM_HOTKEY, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE,
    WM_MOUSEWHEEL, WM_PAINT, WM_POWERBROADCAST, WM_QUIT, WM_RBUTTONUP, WM_SETCURSOR,
    WM_SETTINGCHANGE, WM_SIZE, WM_TIMER, WNDCLASSEXW,
};

const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_MOUSEHWHEEL: u32 = 0x020E;
const WM_DISPLAYCHANGE: u32 = 0x007E;
const WM_CAPTURECHANGED: u32 = 0x0215;
const WM_NCLBUTTONDOWN: u32 = 0x00A1;
const HTCAPTION: usize = 2;
const PBT_POWERSETTINGCHANGE_ID: usize = 0x8013;
const DBT_DEVNODES_CHANGED_ID: usize = 0x0007;

const TIMER_MINUTE: usize = 1;
const TIMER_POMO_SEC: usize = 2;
const TIMER_COLLAPSE: usize = 3;
const TIMER_HUD_HIDE: usize = 4;
const TIMER_MEDIA_POLL: usize = 5;
const TIMER_LYRICS_TICK: usize = 6;
const TIMER_TRANSLATE_DEBOUNCE: usize = 7;
const TIMER_SCRUB_SNAP: usize = 8;
const TIMER_IDLE_TRIM: usize = 10;
const TIMER_INPUT_LANG_CHECK: usize = 11;
const TIMER_HOVER_OPEN: usize = 12;

const WM_TRAY: u32 = WM_APP + 10;
const WM_OCR_DONE: u32 = WM_APP + 11;
const WM_FG_CHANGED: u32 = WM_APP + 12;
const WM_MEDIA_UPDATED: u32 = WM_APP + 13;
const WM_LYRICS_UPDATED: u32 = WM_APP + 14;
const WM_ICS_UPDATED: u32 = WM_APP + 15;
const WM_LOCATION_UPDATED: u32 = WM_APP + 16;
const WM_TRANSLATE_DONE: u32 = WM_APP + 17;
const WM_NOTIF_POLLED: u32 = WM_APP + 18;
const WM_GEMINI_DONE: u32 = WM_APP + 19;
const WM_HOOK_KEY: u32 = WM_APP + 30;
const WM_AUDIO_EVENT: u32 = WM_APP + 31;
const WM_NET_CHANGED: u32 = WM_APP + 32;
const WM_API_KEY_VERIFIED: u32 = WM_APP + 33;
const WM_NOTES_SYNCED: u32 = WM_APP + 34;
const WM_NOTE_PUSHED: u32 = WM_APP + 35;
const WM_IHSG_UPDATED: u32 = WM_APP + 36;

static WM_TASKBAR_CREATED: OnceLock<u32> = OnceLock::new();

static PENDING_OCR: OnceLock<Mutex<Option<String>>> = OnceLock::new();
static PENDING_LYRICS: OnceLock<Mutex<Option<(String, String, services::LyricsState, Vec<LyricLine>)>>> = OnceLock::new();
static PENDING_ICS: OnceLock<Mutex<Option<Vec<CalendarEventItem>>>> = OnceLock::new();
static PENDING_LOCATION: OnceLock<Mutex<Option<(f64, f64, String)>>> = OnceLock::new();
static PENDING_TRANSLATE: OnceLock<Mutex<Option<(String, String)>>> = OnceLock::new();
static PENDING_GEMINI: OnceLock<Mutex<Option<String>>> = OnceLock::new();
static PENDING_API_VERIFY: OnceLock<Mutex<Option<String>>> = OnceLock::new();
static PENDING_NOTES_SYNC: OnceLock<Mutex<Option<Result<(&'static str, Vec<NoteItem>), String>>>> = OnceLock::new();
static PENDING_NOTE_PUSH: OnceLock<Mutex<Option<(String, Result<(String, String), String>)>>> = OnceLock::new();

const HOTKEY_TOOLS: i32 = 9001;
const HOTKEY_OCR: i32 = 9002;

const MENU_TOGGLE: usize = 1001;
const MENU_TOOLS: usize = 1002;
const MENU_OCR: usize = 1003;
const MENU_SETTINGS: usize = 1004;
const MENU_QUIT: usize = 1005;
const MENU_START_WIN: usize = 1006;
const MENU_MASCOT: usize = 1007;
const MENU_MINIMAL: usize = 1008;
const MENU_ABOUT: usize = 1009;
const MENU_SIZE_BASE: usize = 1100;
const MENU_DISP_BASE: usize = 1200;

struct AppCtx {
    hwnd: HWND,
    settings_hwnd: HWND,
    monitor: MonitorRect,
    dpi_scale: f32,
    size_scale: f32,
    gfx: GfxDevice,
    comp: NotchCompositor,
    clock: FrameClock,
    settings_surf: Option<WindowSwapSurface>,
    settings_surf_size: (u32, u32, f32),
    settings_focus: Option<usize>,
    settings_hover_idx: Option<usize>,
    settings_scroll_y: f32,
    settings_max_scroll: f32,
    settings_ui: SettingsUiState,
    state: AppState,
    rt: NotchRuntime,
    sm: NotchStateMachine,
    hits: Vec<HitRegion>,
    compact_hits: Vec<HitRegion>,
    hovered_hit_idx: Option<usize>,
    settings_hits: Vec<SettingsHit>,
    settings_tab: usize,
    mouse_tracked: bool,
    settings_mouse_tracked: bool,
    dragging_volume: Option<(f32, f32)>,
    dragging_scrub: Option<(f32, f32)>,
    pending_shelf_drag: Option<(usize, f32, f32)>,
    scrub_neighbor_dir: i32,
    scrub_has_neighbor: bool,
    last_caps: bool,
    last_input_lang: String,
    last_ac_charging: bool,
    last_low_battery_warned: bool,
    last_critical_battery_warned: bool,
    last_charged_full_notified: bool,
    last_wifi_ok: bool,
    last_brightness_pct: Option<u8>,
    last_audio_device_id: Option<String>,
    last_bt_audio_names: Vec<String>,
    last_activity: Instant,
    idle_trimmed: bool,
    last_water_reminder: Instant,
    last_prayer_trigger_key: String,
    last_prayer_early_key: String,
    last_todo_alert_keys: HashSet<String>,
    compact_dirty: bool,
    page_dirty: bool,
    blur_dirty: bool,
    region_in_motion: bool,
    keyboard_focused: bool,
    reduced_motion: bool,
    hover_open_armed: bool,
    perf_log: Option<std::fs::File>,
}

thread_local! {
    static APP: RefCell<Option<AppCtx>> = const { RefCell::new(None) };
    static MAIN_HWND: RefCell<HWND> = const { RefCell::new(HWND(std::ptr::null_mut())) };
}

fn main() {
    let mut screenshot_path: Option<PathBuf> = None;
    let mut screenshot_state = String::from("lyrics");
    let mut screenshot_style: Option<String> = None;
    let mut perf_log_path: Option<PathBuf> = None;
    let mut open_settings_on_launch = false;
    let mut record_demo_path: Option<PathBuf> = None;
    let mut ffmpeg_path = String::from("ffmpeg");

    let args: Vec<String> = std::env::args().collect();
    let mut i = 1;
    while i < args.len() {
        let arg = args[i].as_str();
        if arg.eq_ignore_ascii_case("--screenshot") && i + 1 < args.len() {
            screenshot_path = Some(PathBuf::from(&args[i + 1]));
            i += 2;
            continue;
        } else if let Some(rest) = arg.strip_prefix("--screenshot=") {
            screenshot_path = Some(PathBuf::from(rest.trim_matches('"')));
        } else if arg.eq_ignore_ascii_case("--state") && i + 1 < args.len() {
            screenshot_state = args[i + 1].to_lowercase();
            i += 2;
            continue;
        } else if let Some(rest) = arg.strip_prefix("--state=") {
            screenshot_state = rest.to_lowercase();
        } else if arg.eq_ignore_ascii_case("--style") && i + 1 < args.len() {
            screenshot_style = Some(args[i + 1].to_lowercase());
            i += 2;
            continue;
        } else if arg.eq_ignore_ascii_case("--perf-log") && i + 1 < args.len() {
            perf_log_path = Some(PathBuf::from(&args[i + 1]));
            i += 2;
            continue;
        } else if arg.eq_ignore_ascii_case("--settings") {
            open_settings_on_launch = true;
        } else if arg.eq_ignore_ascii_case("--record-demo") && i + 1 < args.len() {
            record_demo_path = Some(PathBuf::from(&args[i + 1]));
            i += 2;
            continue;
        } else if let Some(rest) = arg.strip_prefix("--record-demo=") {
            record_demo_path = Some(PathBuf::from(rest.trim_matches('"')));
        } else if arg.eq_ignore_ascii_case("--ffmpeg") && i + 1 < args.len() {
            ffmpeg_path = args[i + 1].clone();
            i += 2;
            continue;
        } else if let Some(rest) = arg.strip_prefix("--ffmpeg=") {
            ffmpeg_path = rest.trim_matches('"').to_string();
        }
        i += 1;
    }

    init_dpi_awareness();
    let _ = ole_dnd::init_ole();

    if let Some(mp4_path) = record_demo_path {
        let code = match demo_video::record_demo_video(&mp4_path, &ffmpeg_path) {
            Ok(()) => 0,
            Err(err) => {
                let err_path = mp4_path.with_extension("err.txt");
                let _ = std::fs::write(&err_path, format!("{err}\n"));
                1
            }
        };
        ole_dnd::uninit_ole();
        std::process::exit(code);
    }

    if let Some(out_path) = screenshot_path {
        let mut state = load_state();
        if let Some(st) = screenshot_style {
            state.settings.notch_style = if st == "floating" { "Floating".into() } else { "Classic".into() };
        }
        let settings_tab_shot: Option<usize> = match screenshot_state.as_str() {
            "settings-general" => Some(0),
            "settings-display" => Some(1),
            "settings-pages" => Some(2),
            "settings-appearance" => Some(3),
            "settings-music" => Some(4),
            "settings-notifications" => Some(5),
            "settings-widgets" => Some(6),
            "settings-ask" => Some(7),
            "settings-todo" => Some(8),
            "settings-pomodoro" => Some(9),
            "settings-water" => Some(10),
            "settings-prayer" => Some(11),
            "settings-shelf" => Some(12),
            "settings-hud" => Some(13),
            "settings-about" => Some(14),
            _ => None,
        };
        if let Some(tab) = settings_tab_shot {
            if let Ok(gfx) = GfxDevice::new() {
                let ui = SettingsUiState::default();
                let _ = gfx.render_offscreen_png(&out_path, SETTINGS_W, SETTINGS_H, 1.5, |canvas: &D2dCanvas<'_>| {
                    canvas.fill_rounded_rect(0.0, 0.0, SETTINGS_W, SETTINGS_H, 12.0, ThemeTokens::settings_bg());
                    let _ = draw_settings_canvas(canvas, &state, tab, 0.0, &ui, None, None, SETTINGS_W, SETTINGS_H);
                });
            }
            ole_dnd::uninit_ole();
            std::process::exit(0);
        }

        let mut rt = NotchRuntime::new(&state, true);
        let classic = state.settings.notch_style != "Floating";
        let (is_expanded, compact_kind, geom) = match screenshot_state.as_str() {
            "minimal" => {
                rt.is_playing = false;
                (false, CompactKind::Minimal, notch::geometry::GEOM_MINIMAL)
            }
            "closed" => {
                rt.is_playing = false;
                (
                    false,
                    CompactKind::Idle,
                    notch::geometry::compact_idle_geom(&state.settings.idle_notch_view, state.settings.show_date_time),
                )
            }
            "closed-ihsg" | "closed-both" => {
                rt.is_playing = false;
                let view = if screenshot_state == "closed-both" {
                    state.settings.show_date_time = true;
                    "Both"
                } else {
                    "IHSG"
                };
                state.settings.idle_notch_view = view.into();
                if services::fetch_ihsg_sync().is_none() {
                    services::seed_ihsg_fallback_if_unloaded(services::IhsgSnapshot {
                        price: 7285.42,
                        prev_close: 7210.0,
                        change: 75.42,
                        change_pct: 1.046,
                        updated_hhmm: "10:15".into(),
                        loaded: true,
                        failed: false,
                    });
                }
                (
                    false,
                    CompactKind::Idle,
                    notch::geometry::compact_idle_geom(view, state.settings.show_date_time),
                )
            }
            "media" => {
                rt.is_playing = true;
                rt.show_lyrics_inline = false;
                (false, CompactKind::Media, notch::geometry::GEOM_COMPACT_MEDIA)
            }
            "lyrics-pill" => {
                rt.is_playing = true;
                rt.show_lyrics_inline = true;
                (false, CompactKind::Lyrics, notch::geometry::GEOM_COMPACT_LYRICS)
            }
            "shelf" => {
                rt.active_page = "Shelf".into();
                rt.show_lyrics_inline = false;
                (true, CompactKind::Media, notch::geometry::GEOM_EXPANDED_STANDARD)
            }
            "todo" => {
                rt.active_page = "Todo".into();
                rt.show_lyrics_inline = false;
                state.todos = vec![
                    TodoItem { title: "review pull requests".into(), is_done: true, time_label: "08:10-08:45".into(), is_daily: false },
                    TodoItem { title: "refine notch morphing".into(), is_done: true, time_label: "08:50-09:00".into(), is_daily: false },
                ];
                (true, CompactKind::Media, notch::geometry::GEOM_EXPANDED_STANDARD)
            }
            "pomodoro" => {
                rt.active_page = "Pomodoro".into();
                rt.show_lyrics_inline = false;
                rt.pomo_round = 2;
                rt.pomo_running = true;
                rt.pomo_remaining_sec = 18 * 60 + 25;
                state.completed_pomodoros_today = 3;
                (true, CompactKind::Media, notch::geometry::GEOM_EXPANDED_STANDARD)
            }
            "water" => {
                rt.active_page = "Water".into();
                rt.show_lyrics_inline = false;
                state.settings.water_goal_liters = 2.0;
                state.settings.water_bottle_ml = 600;
                state.settings.water_drink_ml = 200;
                state.settings.water_consumed_ml = 1200;
                state.settings.water_in_bottle_ml = 400;
                state.settings.water_refills_today = 2;
                (true, CompactKind::Media, notch::geometry::GEOM_EXPANDED_STANDARD)
            }
            "calendar" => {
                rt.active_page = "Calendar".into();
                rt.show_lyrics_inline = false;
                (true, CompactKind::Media, notch::geometry::GEOM_EXPANDED_STANDARD)
            }
            "todo-calendar" => {
                let now = LocalDateTime::now();
                let today_iso = format!("{:04}-{:02}-{:02}", now.year, now.month, now.day);
                rt.active_page = "Todo".into();
                rt.todo_show_calendar = true;
                rt.show_lyrics_inline = false;
                state.todos = vec![
                    TodoItem { title: "review pull requests".into(), is_done: true, time_label: "08:10-08:45".into(), is_daily: false },
                    TodoItem { title: "refine notch morphing".into(), is_done: false, time_label: "14:00-15:00".into(), is_daily: false },
                    TodoItem { title: "evening hydrate".into(), is_done: false, time_label: "20:00".into(), is_daily: true },
                ];
                state.events = vec![
                    CalendarEventItem { title: "Design Sync".into(), time_label: "10:00".into(), source: "cal".into(), date_iso: today_iso },
                ];
                (true, CompactKind::Media, notch::geometry::expanded_geom(ExpandedKind::TodoCalendar(5)))
            }
            "todo-notes" | "todo-notes-edit" => {
                let editing = screenshot_state == "todo-notes-edit";
                rt.active_page = "Todo".into();
                rt.todo_show_notes = true;
                rt.todo_show_calendar = false;
                rt.show_lyrics_inline = false;
                state.todos = vec![
                    TodoItem { title: "Review spring transitions".into(), is_done: true, time_label: "08:30-09:15".into(), is_daily: false },
                    TodoItem { title: "Sync Quick Notes XML".into(), is_done: true, time_label: "10:00-10:45".into(), is_daily: false },
                    TodoItem { title: "Finish release checklist".into(), is_done: false, time_label: "14:00-15:30".into(), is_daily: false },
                    TodoItem { title: "Evening hydration goal".into(), is_done: false, time_label: "20:00".into(), is_daily: true },
                ];
                state.notes = vec![
                    NoteItem {
                        id: "n-1".into(),
                        title: "Q4 Sprint Roadmap".into(),
                        body: "1. Split Todo + Microsoft Notes view\n2. Direct OneNote Quick Notes COM + Sticky Notes sqlite sync\n3. Promote key notes straight to To-do tasks".into(),
                        color: "Yellow".into(),
                        is_pinned: true,
                        source: "OneNote".into(),
                        external_id: "{ON-PAGE-01}".into(),
                        updated_label: "17:20".into(),
                        updated_ts: 400,
                    },
                    NoteItem {
                        id: "n-2".into(),
                        title: "Design Review Feedback".into(),
                        body: "Use concave top ears on Classic style and 1px color-tinted borders on active note cards.".into(),
                        color: "Blue".into(),
                        is_pinned: false,
                        source: "StickyNotes".into(),
                        external_id: "{SN-NOTE-02}".into(),
                        updated_label: "16:45".into(),
                        updated_ts: 350,
                    },
                    NoteItem {
                        id: "n-3".into(),
                        title: "API Key Checklist".into(),
                        body: "Windows DPAPI local key encryption enabled; offline summarizer ready.".into(),
                        color: "Green".into(),
                        is_pinned: false,
                        source: "OneNote".into(),
                        external_id: "{ON-PAGE-03}".into(),
                        updated_label: "14:10".into(),
                        updated_ts: 280,
                    },
                    NoteItem {
                        id: "n-4".into(),
                        title: "Reading Notes".into(),
                        body: "Critically damped springs settle smoothly across display refresh rates.".into(),
                        color: "Purple".into(),
                        is_pinned: false,
                        source: "Local".into(),
                        external_id: String::new(),
                        updated_label: "Yesterday".into(),
                        updated_ts: 190,
                    },
                ];
                rt.selected_note_idx = if editing { 1 } else { 0 };
                let sel = &state.notes[rt.selected_note_idx];
                rt.note_draft_title = sel.title.clone();
                rt.note_draft_body = sel.body.clone();
                rt.note_draft_color = sel.color.clone();
                rt.note_focus = if editing { 2 } else { 0 };
                rt.note_draft_dirty = editing;
                rt.notes_provider_active = "OneNote".into();
                rt.notes_sync_status = "OneNote".into();
                (true, CompactKind::Media, notch::geometry::expanded_geom(ExpandedKind::TodoNotes))
            }
            "widgets" => {
                rt.active_page = "Widgets".into();
                rt.show_lyrics_inline = false;
                state.focus_minutes_today = 85;
                state.completed_pomodoros_today = 3;
                state.focus_history = vec![
                    ("2026-11-28".into(), 45),
                    ("2026-11-29".into(), 70),
                    ("2026-11-30".into(), 30),
                    ("2026-12-01".into(), 95),
                    ("2026-12-02".into(), 60),
                    ("2026-12-03".into(), 110),
                    ("2026-12-04".into(), 85),
                ];
                (true, CompactKind::Media, notch::geometry::GEOM_EXPANDED_STANDARD)
            }
            "today" => {
                rt.active_page = "Today".into();
                rt.show_lyrics_inline = false;
                (true, CompactKind::Media, notch::geometry::GEOM_EXPANDED_STANDARD)
            }
            "prayer" => {
                rt.active_page = "Prayer".into();
                rt.show_lyrics_inline = false;
                (true, CompactKind::Media, notch::geometry::GEOM_EXPANDED_STANDARD)
            }
            "tools" | "ask" => {
                rt.active_page = "Tools".into();
                rt.ask_mode = 0;
                rt.ask_translate_mode = false;
                rt.tools_input = "15% of 240".into();
                rt.tools_result = "36".into();
                rt.show_lyrics_inline = false;
                (true, CompactKind::Media, notch::geometry::GEOM_EXPANDED_ASK)
            }
            "ask-summarize" => {
                rt.active_page = "Tools".into();
                rt.ask_mode = 1;
                rt.ask_translate_mode = false;
                rt.tools_input = "Intip is a lightweight Windows notch companion. Today we refined spring transitions and drop feedback. All productivity tools remain 100% free.".into();
                rt.tools_result = services::summarize_offline_extractive(&rt.tools_input);
                rt.translate_provider = "Instant offline summary".into();
                rt.show_lyrics_inline = false;
                (true, CompactKind::Media, notch::geometry::GEOM_EXPANDED_ASK)
            }
            "ask-translate" => {
                rt.active_page = "Tools".into();
                rt.ask_mode = 2;
                rt.ask_translate_mode = true;
                rt.tools_input = "Selamat pagi, apa kabar?".into();
                rt.tools_result = "Good morning, how are you?".into();
                rt.translate_provider = "Translated by Gemini".into();
                rt.show_lyrics_inline = false;
                (true, CompactKind::Media, notch::geometry::GEOM_EXPANDED_ASK)
            }
            "expanded" => {
                rt.active_page = "Music".into();
                rt.show_lyrics_inline = false;
                (true, CompactKind::Media, notch::geometry::GEOM_EXPANDED_STANDARD)
            }
            "popup-water" => {
                rt.active_page = "Water".into();
                rt.show_lyrics_inline = false;
                rt.popup_card = Some(PopupCardState::WaterDrink { next_ml: 250 });
                (false, CompactKind::PopupCard, notch::geometry::GEOM_POPUP_CARD)
            }
            "popup-ocr" => {
                rt.active_page = "Tools".into();
                rt.show_lyrics_inline = false;
                rt.popup_card = Some(PopupCardState::OcrResult {
                    lines: 4,
                    text: "Sample extracted OCR text".into(),
                });
                (false, CompactKind::PopupCard, notch::geometry::GEOM_POPUP_CARD)
            }
            "lyrics" | _ => {
                rt.active_page = "Music".into();
                rt.show_lyrics_inline = true;
                let mut bgra = Vec::with_capacity(64 * 64 * 4);
                for y in 0..64u32 {
                    for x in 0..64u32 {
                        let r = (178 + (x * 60 / 64)).min(255) as u8;
                        let g = (76 + (y * 55 / 64)).min(255) as u8;
                        let b = (118 + ((63 - x) * 90 / 64)).min(255) as u8;
                        bgra.extend_from_slice(&[b, g, r, 255]);
                    }
                }
                rt.album_art_bgra = Some((64, 64, std::sync::Arc::new(bgra)));
                rt.album_dominant_rgb = Some((208, 103, 162));
                (true, CompactKind::Lyrics, notch::geometry::GEOM_EXPANDED_LYRICS)
            }
        };

        let pad_x = 24.0;
        let pad_y = if classic { 20.0 } else { 28.0 };
        let canvas_w = (geom.w + pad_x * 2.0).max(260.0);
        let canvas_h = (geom.h + pad_y).max(70.0);

        if let Ok(gfx) = GfxDevice::new() {
            let dpi_shot = if is_expanded { 1.0 } else { 2.0 };
            let _ = gfx.render_offscreen_png(&out_path, canvas_w, canvas_h, dpi_shot, |canvas| {
                draw_offscreen_state(canvas, &state, &rt, geom, classic, is_expanded, compact_kind, canvas_w, canvas_h);
            });
        }
        ole_dnd::uninit_ole();
        std::process::exit(0);
    }

    let single_mutex = match acquire_single_instance() {
        Some(h) => h,
        None => {
            ole_dnd::uninit_ole();
            std::process::exit(0);
        }
    };

    let mut state = load_state();
    state.settings.start_with_windows = services::is_start_with_windows();
    let mut rt = NotchRuntime::new(&state, false);
    let (vol, muted) = services::get_master_volume();
    rt.volume_pct = vol;
    rt.muted = muted;
    services::refresh_weather_bg(state.settings.prayer_lat, state.settings.prayer_lon);
    services::refresh_currency_rates_bg();

    let hinstance = unsafe { GetModuleHandleW(None).unwrap_or_default() };
    let notch_cls = services::to_wide_null("IntipNotchWindow");
    let settings_cls = services::to_wide_null("IntipSettingsGpuWindow");

    unsafe {
        let wc_notch = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(notch_wnd_proc),
            hInstance: hinstance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: PCWSTR(notch_cls.as_ptr()),
            ..Default::default()
        };
        RegisterClassExW(&wc_notch);

        let wc_settings = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(settings_wnd_proc),
            hInstance: hinstance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hIcon: LoadIconW(None, IDI_APPLICATION).unwrap_or_default(),
            lpszClassName: PCWSTR(settings_cls.as_ptr()),
            ..Default::default()
        };
        RegisterClassExW(&wc_settings);
    }

    let monitor = selected_monitor(state.settings.selected_display_index);
    let approx_scale = state.settings.scale_multiplier_for_monitor(monitor.width(), 1.0);
    let (hwnd, dpi_scale, _px_w, _px_h) =
        create_fixed_notch_window(&notch_cls, hinstance, monitor, approx_scale, false)
            .expect("Failed to create fixed Intip notch window");
    let init_size_scale = state.settings.scale_multiplier_for_monitor(monitor.width(), dpi_scale);
    if (init_size_scale - approx_scale).abs() > 0.01 {
        let _ = position_fixed_window(hwnd, monitor, dpi_scale, init_size_scale);
    }

    MAIN_HWND.with(|h| *h.borrow_mut() = hwnd);

    let gfx = GfxDevice::new().expect("Failed to initialize Direct3D11/Direct2D");
    let mut comp = NotchCompositor::new(hwnd, &gfx, dpi_scale, init_size_scale)
        .expect("Failed to initialize Windows.UI.Composition");
    let mut clock = FrameClock::new().expect("Failed to create high-resolution waitable timer");
    clock.set_monitor_refresh_hz(monitor.refresh_hz);

    let initial_compact = compute_compact_kind(&state, &rt);
    let initial_expanded = compute_expanded_kind(&state, &rt);
    let mut sm = NotchStateMachine::new(false, initial_compact, initial_expanded, init_size_scale);
    if initial_compact == CompactKind::Idle {
        sm.set_compact_kind(
            CompactKind::Idle,
            Some(notch::geometry::compact_idle_geom(
                &state.settings.idle_notch_view,
                state.settings.show_date_time,
            )),
        );
        let _ = sm.snap_to_targets();
    }

    comp.apply_backdrop_style(state.settings.frosted_glass, state.settings.glass_tint, &state.settings.theme_style);
    comp.set_equalizer_playing(rt.is_playing, initial_compact == CompactKind::Media);

    let perf_log = perf_log_path.and_then(|p| {
        if let Some(parent) = p.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let mut f = OpenOptions::new().create(true).write(true).truncate(true).open(p).ok()?;
        let _ = writeln!(f, "t_ms,dt_ms,open,w,h,r");
        Some(f)
    });

    let ics_url_init = state.settings.calendar_ics_url.clone();
    let ihsg_init_enabled = state.settings.wants_live_ihsg();
    let notif_init_enabled = state.settings.show_notifications
        || state.settings.enabled_pages.iter().any(|p| p.eq_ignore_ascii_case("Today"));
    let (bat_pct_init, ac_init, _) = services::get_battery_status();
    let bt_init = services::bluetooth::list_connected_bt_audio_names();
    let mut ctx = AppCtx {
        hwnd,
        settings_hwnd: HWND::default(),
        monitor,
        dpi_scale,
        size_scale: init_size_scale,
        gfx,
        comp,
        clock,
        settings_surf: None,
        settings_surf_size: (0, 0, 1.0),
        settings_focus: None,
        settings_hover_idx: None,
        settings_scroll_y: 0.0,
        settings_max_scroll: 0.0,
        settings_ui: SettingsUiState::default(),
        state,
        rt,
        sm,
        hits: Vec::new(),
        compact_hits: Vec::new(),
        hovered_hit_idx: None,
        settings_hits: Vec::new(),
        settings_tab: 0,
        mouse_tracked: false,
        settings_mouse_tracked: false,
        dragging_volume: None,
        dragging_scrub: None,
        pending_shelf_drag: None,
        scrub_neighbor_dir: 0,
        scrub_has_neighbor: false,
        last_caps: services::is_caps_lock_on(),
        last_input_lang: services::get_foreground_input_lang(),
        last_ac_charging: ac_init,
        last_low_battery_warned: !ac_init && bat_pct_init <= 20,
        last_critical_battery_warned: !ac_init && bat_pct_init <= 10,
        last_charged_full_notified: ac_init && bat_pct_init >= 100,
        last_wifi_ok: services::is_internet_connected(),
        last_brightness_pct: services::get_display_brightness_pct(),
        last_audio_device_id: services::get_default_audio_output_id(),
        last_bt_audio_names: bt_init,
        last_activity: Instant::now(),
        idle_trimmed: false,
        last_water_reminder: Instant::now(),
        last_prayer_trigger_key: String::new(),
        last_prayer_early_key: String::new(),
        last_todo_alert_keys: HashSet::new(),
        compact_dirty: true,
        page_dirty: true,
        blur_dirty: true,
        region_in_motion: false,
        keyboard_focused: false,
        reduced_motion: !system_animations_enabled(),
        hover_open_armed: false,
        perf_log,
    };

    sync_dirty_surfaces(&mut ctx);
    apply_compositor_frame(&mut ctx);
    update_settled_hit_region(&ctx);

    APP.with(|cell| *cell.borrow_mut() = Some(ctx));

    let fg_hook = install_foreground_hook(fg_event_hook);
    let _kb_hook = KeyboardHookHandle::start(hwnd, WM_HOOK_KEY);
    let _power_notify = PowerNotifyHandles::register(hwnd);
    let _ = ole_dnd::register_notch_drop_target(hwnd);
    services::start_media_watcher(hwnd.0 as isize, WM_MEDIA_UPDATED);
    services::start_audio_watcher(hwnd.0 as isize, WM_AUDIO_EVENT);
    services::start_notification_watcher(hwnd.0 as isize, WM_NOTIF_POLLED, notif_init_enabled);
    services::start_network_watcher(hwnd.0 as isize, WM_NET_CHANGED);
    unsafe {
        let _ = RegisterApplicationRestart(PCWSTR::null(), RESTART_NO_CRASH | RESTART_NO_HANG);
        let tc_w = services::to_wide_null("TaskbarCreated");
        let _ = WM_TASKBAR_CREATED.set(RegisterWindowMessageW(PCWSTR(tc_w.as_ptr())));
        let _ = AddClipboardFormatListener(hwnd);
        let _ = RegisterHotKey(hwnd, HOTKEY_TOOLS, MOD_CONTROL | MOD_ALT, 0x20);
        let _ = RegisterHotKey(hwnd, HOTKEY_OCR, MOD_CONTROL | MOD_ALT, 0x54);
        add_tray_icon(hwnd);
        schedule_minute_timer(hwnd);
        SetTimer(hwnd, TIMER_MEDIA_POLL, 5000, None);
        SetTimer(hwnd, TIMER_IDLE_TRIM, 15000, None);
    }
    trigger_smtc_poll(hwnd);
    if ihsg_init_enabled {
        services::refresh_ihsg_bg(Some(hwnd.0 as isize), WM_IHSG_UPDATED);
    }
    if !ics_url_init.is_empty() {
        trigger_ics_sync(hwnd, ics_url_init);
    }

    if open_settings_on_launch {
        open_settings_window();
    }

    let mut msg = MSG::default();
    loop {
        let timer_handle: Option<HANDLE> = APP.with(|cell| {
            cell.borrow().as_ref().and_then(|c| if c.clock.running() { Some(c.clock.handle()) } else { None })
        });
        let handles_arr = timer_handle.map(|h| [h]);
        let slice: Option<&[HANDLE]> = handles_arr.as_ref().map(|a| &a[..]);

        let wait_res = unsafe {
            MsgWaitForMultipleObjectsEx(
                slice,
                windows::Win32::System::Threading::INFINITE,
                QS_ALLINPUT,
                MWMO_INPUTAVAILABLE,
            )
        };
        let timer_woke = slice.is_some() && wait_res == windows::Win32::Foundation::WAIT_OBJECT_0;
        unsafe {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    break;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        if msg.message == WM_QUIT {
            break;
        }

        APP.with(|cell| {
            if let Ok(mut guard) = cell.try_borrow_mut() {
                if let Some(ref mut ctx) = *guard {
                    if ctx.clock.running() && (timer_woke || ctx.clock.fired()) {
                        let dt = ctx.clock.dt();
                        let fast = ctx.state.settings.animation_speed == "Fast";
                        let (settled, slide_finished, morph_finished) = ctx.sm.step(dt, fast);

                        let prev_ht = ctx.rt.dots_hover_t;
                        let next_ht = ctx.sm.dots_hover_spring.pos;
                        if next_ht != prev_ht && ((next_ht - prev_ht).abs() > 0.01 || settled) {
                            ctx.rt.dots_hover_t = next_ht;
                            ctx.page_dirty = true;
                        }

                        let prev_ly = ctx.rt.lyric_scroll_offset;
                        let next_ly = ctx.sm.lyric_scroll_spring.pos;
                        if next_ly != prev_ly && ((next_ly - prev_ly).abs() > 0.005 || settled) {
                            ctx.rt.lyric_scroll_offset = next_ly;
                            ctx.page_dirty = true;
                        }

                        if slide_finished || morph_finished {
                            ctx.comp.swap_pages();
                            ctx.page_dirty = true;
                            ctx.blur_dirty = true;
                        }

                        sync_dirty_surfaces(ctx);
                        apply_compositor_frame(ctx);

                        if let Some(ref mut f) = ctx.perf_log {
                            let g = ctx.sm.current_geom(ctx.size_scale);
                            let _ = writeln!(
                                f,
                                "{:.3},{:.3},{:.5},{:.2},{:.2},{:.2}",
                                ctx.clock.elapsed_ms(),
                                dt * 1000.0,
                                ctx.sm.open_spring.pos,
                                g.w,
                                g.h,
                                g.radius
                            );
                        }

                        if settled {
                            ctx.clock.stop();
                            ctx.region_in_motion = false;
                            update_settled_hit_region(ctx);
                        } else {
                            ctx.clock.arm_next();
                        }
                    }
                }
            }
        });
    }

    uninstall_foreground_hook(fg_hook);
    ole_dnd::revoke_notch_drop_target(hwnd);
    unsafe {
        remove_tray_icon(hwnd);
        let _ = RemoveClipboardFormatListener(hwnd);
        let _ = UnregisterHotKey(hwnd, HOTKEY_TOOLS);
        let _ = UnregisterHotKey(hwnd, HOTKEY_OCR);
    }
    APP.with(|cell| *cell.borrow_mut() = None);
    unsafe {
        let _ = DestroyWindow(hwnd);
        let _ = CloseHandle(single_mutex);
    }
    ole_dnd::uninit_ole();
    std::process::exit(0);
}

fn compute_compact_kind(state: &AppState, rt: &NotchRuntime) -> CompactKind {
    if rt.popup_card.is_some() {
        CompactKind::PopupCard
    } else if rt.hud_message.is_some() {
        CompactKind::Hud
    } else if rt.is_playing && rt.show_lyrics_inline && state.settings.show_lyrics {
        CompactKind::Lyrics
    } else if rt.is_playing {
        CompactKind::Media
    } else if state.settings.minimal_notch {
        CompactKind::Minimal
    } else {
        CompactKind::Idle
    }
}

fn compute_expanded_kind_for(state: &AppState, rt: &NotchRuntime, page_id: &str) -> ExpandedKind {
    if page_id == "Music" && rt.show_lyrics_inline && state.settings.show_lyrics {
        ExpandedKind::Lyrics
    } else if page_id == "Todo" && rt.todo_show_notes {
        ExpandedKind::TodoNotes
    } else if page_id == "Todo" && rt.todo_show_calendar {
        let weeks = ui::pages::todo::visible_calendar_weeks(
            rt.todo_cal_year,
            rt.todo_cal_month,
            state.settings.calendar_week_monday,
            rt.todo_cal_week_view,
        );
        ExpandedKind::TodoCalendar(weeks)
    } else if page_id == "Tools" {
        ExpandedKind::AskOverlay
    } else {
        ExpandedKind::Standard
    }
}

fn push_tools_undo(rt: &mut NotchRuntime) {
    if rt.translate_undo.last().is_some_and(|s| s == &rt.tools_input) {
        return;
    }
    rt.translate_undo.push(rt.tools_input.clone());
    if rt.translate_undo.len() > 40 {
        rt.translate_undo.remove(0);
    }
    rt.translate_redo.clear();
}

fn trigger_translate_bg(ctx: &mut AppCtx) {
    let txt = ctx.rt.tools_input.trim().to_string();
    if txt.is_empty() {
        return;
    }
    ctx.rt.ask_loading = true;
    ctx.rt.tools_result = "Translating...".into();
    ctx.page_dirty = true;
    sync_dirty_surfaces(ctx);
    let key = ctx.state.settings.gemini_api_key.clone();
    let src = ctx.rt.translate_src.clone();
    let dst = ctx.rt.translate_dst.clone();
    let hwnd_val = ctx.hwnd.0 as isize;
    services::translate_text_bg(key, txt, src, dst, move |res, provider| {
        if let Ok(mut g) = PENDING_TRANSLATE.get_or_init(|| Mutex::new(None)).lock() {
            *g = Some((res, provider));
        }
        unsafe {
            let _ = PostMessageW(HWND(hwnd_val as *mut _), WM_TRANSLATE_DONE, WPARAM(0), LPARAM(0));
        }
    });
}

fn trigger_summarize_bg(ctx: &mut AppCtx) {
    let txt = ctx.rt.tools_input.trim().to_string();
    if txt.is_empty() {
        return;
    }
    ctx.rt.ask_loading = true;
    ctx.rt.tools_result = "Summarizing...".into();
    ctx.page_dirty = true;
    sync_dirty_surfaces(ctx);
    let key = ctx.state.settings.gemini_api_key.clone();
    let hwnd_val = ctx.hwnd.0 as isize;
    services::summarize_text_bg(key, txt, move |res, provider| {
        if let Ok(mut g) = PENDING_TRANSLATE.get_or_init(|| Mutex::new(None)).lock() {
            *g = Some((res, provider));
        }
        unsafe {
            let _ = PostMessageW(HWND(hwnd_val as *mut _), WM_TRANSLATE_DONE, WPARAM(0), LPARAM(0));
        }
    });
}

fn submit_tools_query(ctx: &mut AppCtx) {
    let txt = ctx.rt.tools_input.trim().to_string();
    if txt.is_empty() {
        return;
    }
    if ctx.rt.ask_mode == 1 {
        trigger_summarize_bg(ctx);
        return;
    }
    if ctx.rt.ask_mode == 2 || ctx.rt.ask_translate_mode {
        trigger_translate_bg(ctx);
        return;
    }
    if let Some(res) = services::evaluate_smart_input(&txt) {
        ctx.rt.ask_loading = false;
        ctx.rt.tools_result = res;
        ctx.page_dirty = true;
        sync_dirty_surfaces(ctx);
        return;
    }
    if ctx.state.settings.gemini_api_key.trim().is_empty() {
        ctx.rt.ask_loading = false;
        ctx.rt.tools_result = "Set a Gemini API key in Settings -> Ask Intip for AI answers.".into();
        ctx.page_dirty = true;
        sync_dirty_surfaces(ctx);
        return;
    }
    let history: Vec<services::ChatTurn> = ctx
        .rt
        .ask_chat_history
        .iter()
        .map(|(r, t)| services::ChatTurn { role: r.clone(), text: t.clone() })
        .collect();
    ctx.rt.ask_chat_history.push(("user".into(), txt.clone()));
    ctx.rt.ask_loading = true;
    ctx.rt.tools_result = "Intip is thinking...".into();
    ctx.page_dirty = true;
    sync_dirty_surfaces(ctx);
    let key = ctx.state.settings.gemini_api_key.clone();
    let hwnd_val = ctx.hwnd.0 as isize;
    services::ask_gemini_chat_bg(key, history, txt, move |res| {
        if let Ok(mut g) = PENDING_GEMINI.get_or_init(|| Mutex::new(None)).lock() {
            *g = Some(res);
        }
        unsafe {
            let _ = PostMessageW(HWND(hwnd_val as *mut _), WM_GEMINI_DONE, WPARAM(0), LPARAM(0));
        }
    });
}

fn morph_active_expanded_if_needed(ctx: &mut AppCtx) {
    let new_exp = compute_expanded_kind(&ctx.state, &ctx.rt);
    if ctx.sm.is_expanded() && ctx.sm.expanded_kind != new_exp {
        if ctx.sm.sliding_pages || ctx.sm.morph_crossfading {
            ctx.comp.swap_pages();
        }
        let exp_g = expanded_geom(new_exp);
        let ox = (PAGE_SURF_W - exp_g.w) * 0.5;
        let eff = ctx.comp.effective_scale();
        let page_id = ctx.rt.active_page.clone();
        if let Ok(hits) = ctx.gfx.draw_to_surface(&ctx.comp.page_b_surface, eff, |canvas| {
            draw_expanded_surface_at(canvas, &ctx.state, &ctx.rt, &page_id, ox, exp_g.w, exp_g.h, false)
        }) {
            ctx.hits = hits;
        }
        ctx.sm.morph_expanded(new_exp, true);
    } else {
        ctx.page_dirty = true;
    }
    ctx.compact_dirty = true;
    ctx.blur_dirty = true;
    sync_compact_kind_animated(ctx);
    sync_dirty_surfaces(ctx);
    start_animation(ctx);
}

fn apply_water_drink(ctx: &mut AppCtx, show_pill: bool) {
    let cap = ctx.state.settings.water_bottle_ml.max(100);
    let sip = ctx.state.settings.water_drink_ml.clamp(50, 500);
    let in_bottle = ctx.state.settings.water_in_bottle_ml.min(cap);
    if in_bottle == 0 {
        ctx.compact_dirty = true;
        ctx.page_dirty = true;
        show_popup_card(ctx, PopupCardState::WaterRefill, 8000);
        return;
    }
    let drank = in_bottle.min(sip);
    ctx.state.settings.water_in_bottle_ml = in_bottle - drank;
    ctx.state.settings.water_consumed_ml += drank;
    ctx.last_water_reminder = Instant::now();
    save_state(&ctx.state);
    ctx.compact_dirty = true;
    ctx.page_dirty = true;
    if ctx.state.settings.water_in_bottle_ml < sip {
        show_popup_card(ctx, PopupCardState::WaterRefill, 8000);
    } else if show_pill {
        let txt = format!(
            "Water: {:.2} / {:.1} L",
            ctx.state.settings.water_consumed_ml as f32 / 1000.0,
            ctx.state.settings.water_goal_liters
        );
        show_hud_pill(ctx, txt);
    } else {
        sync_compact_kind_animated(ctx);
        sync_dirty_surfaces(ctx);
        apply_compositor_frame(ctx);
    }
}

fn apply_water_refill(ctx: &mut AppCtx, show_pill: bool) {
    ctx.state.settings.water_in_bottle_ml = ctx.state.settings.water_bottle_ml.max(100);
    ctx.state.settings.water_refills_today += 1;
    ctx.last_water_reminder = Instant::now();
    save_state(&ctx.state);
    ctx.compact_dirty = true;
    ctx.page_dirty = true;
    if show_pill {
        show_hud_pill(ctx, "Bottle refilled");
    } else {
        sync_compact_kind_animated(ctx);
        sync_dirty_surfaces(ctx);
        apply_compositor_frame(ctx);
    }
}

fn compute_expanded_kind(state: &AppState, rt: &NotchRuntime) -> ExpandedKind {
    compute_expanded_kind_for(state, rt, &rt.active_page)
}

fn compact_lyrics_geom_for_rt(rt: &NotchRuntime) -> Option<NotchGeom> {
    let txt = rt.active_lyric_text().unwrap_or(rt.track_title.as_str());
    let approx_w = (txt.chars().count() as f32) * 6.4;
    Some(compact_lyrics_geom(approx_w))
}

fn sync_compact_kind_animated(ctx: &mut AppCtx) {
    let ck = compute_compact_kind(&ctx.state, &ctx.rt);
    let override_geom = match ck {
        CompactKind::Lyrics => compact_lyrics_geom_for_rt(&ctx.rt),
        CompactKind::Idle => Some(notch::geometry::compact_idle_geom(
            &ctx.state.settings.idle_notch_view,
            ctx.state.settings.show_date_time,
        )),
        _ => None,
    };
    let prev = ctx.sm.compact_kind;
    let prev_geom = ctx.sm.current_compact_geom();
    ctx.sm.set_compact_kind(ck, override_geom);
    let next_geom = ctx.sm.current_compact_geom();
    if !ctx.sm.is_expanded() && (prev != ck || ck == CompactKind::Lyrics || (prev_geom.w - next_geom.w).abs() > 0.5) {
        start_animation(ctx);
    }
}

fn resolve_reduced_motion(ctx: &mut AppCtx) {
    let (settled, slide_finished, morph_finished) = ctx.sm.snap_to_targets();
    let next_ht = ctx.sm.dots_hover_spring.pos;
    if (next_ht - ctx.rt.dots_hover_t).abs() > 0.001 {
        ctx.rt.dots_hover_t = next_ht;
        ctx.page_dirty = true;
    }
    if (ctx.sm.lyric_scroll_spring.pos - ctx.rt.lyric_scroll_offset).abs() > 0.001 {
        ctx.rt.lyric_scroll_offset = ctx.sm.lyric_scroll_spring.pos;
        ctx.page_dirty = true;
    }
    if slide_finished || morph_finished {
        ctx.comp.swap_pages();
        ctx.page_dirty = true;
    }
    sync_dirty_surfaces(ctx);
    apply_compositor_frame(ctx);
    if settled {
        ctx.clock.stop();
        ctx.region_in_motion = false;
        update_settled_hit_region(ctx);
    }
}

fn start_animation(ctx: &mut AppCtx) {
    ctx.last_activity = Instant::now();
    ctx.idle_trimmed = false;
    if ctx.reduced_motion && !ctx.sm.scrub_active {
        resolve_reduced_motion(ctx);
        return;
    }
    if !ctx.region_in_motion {
        ctx.region_in_motion = true;
        update_union_hit_region(ctx);
    }
    ctx.clock.start();
}

fn sync_dirty_surfaces(ctx: &mut AppCtx) {
    let eff = ctx.comp.effective_scale();
    if ctx.compact_dirty {
        ctx.compact_dirty = false;
        let g = ctx.sm.current_compact_geom();
        if let Ok(chits) = ctx.gfx.draw_to_surface(&ctx.comp.compact_surface, eff, |canvas| {
            draw_compact_surface(canvas, &ctx.state, &ctx.rt, ctx.sm.compact_kind, g.w, g.h)
        }) {
            ctx.compact_hits = chits;
        }
    }
    if ctx.page_dirty {
        ctx.page_dirty = false;
        let exp_g = expanded_geom(ctx.sm.expanded_kind);
        let ox = (PAGE_SURF_W - exp_g.w) * 0.5;
        let page_id = ctx.rt.active_page.clone();
        let target_surf = if ctx.sm.sliding_pages || ctx.sm.morph_crossfading {
            &ctx.comp.page_b_surface
        } else {
            &ctx.comp.page_a_surface
        };
        if let Ok(hits) = ctx.gfx.draw_to_surface(target_surf, eff, |canvas| {
            draw_expanded_surface_at(canvas, &ctx.state, &ctx.rt, &page_id, ox, exp_g.w, exp_g.h, false)
        }) {
            ctx.hits = hits;
        }
    }
    if ctx.blur_dirty && ctx.state.settings.motion_blur && !ctx.reduced_motion {
        ctx.blur_dirty = false;
        let exp_g = expanded_geom(ctx.sm.expanded_kind);
        let ox = (PAGE_SURF_W - exp_g.w) * 0.5;
        let page_id = ctx.rt.active_page.clone();
        let _ = ctx.gfx.draw_blurred_to_surface(
            &ctx.comp.blur_surface,
            PAGE_SURF_W,
            exp_g.h,
            eff,
            6.0,
            |canvas| {
                let _ = draw_expanded_surface_at(canvas, &ctx.state, &ctx.rt, &page_id, ox, exp_g.w, exp_g.h, false);
            },
        );
    }
}

pub(crate) fn top_dip(classic: bool) -> f32 {
    if classic { 0.0 } else { 8.0 }
}

#[derive(Debug, Clone, Copy)]
struct CollapseOwnership {
    is_expanded: bool,
    is_pinned: bool,
    dragging_volume: bool,
    dragging_scrub: bool,
    pending_shelf_drag: bool,
    scrub_active: bool,
    todo_adding: bool,
    notes_editing: bool,
    tools_focused: bool,
    shelf_drag_over: bool,
}

fn can_auto_collapse(o: CollapseOwnership) -> bool {
    o.is_expanded
        && !o.is_pinned
        && !o.dragging_volume
        && !o.dragging_scrub
        && !o.pending_shelf_drag
        && !o.scrub_active
        && !o.todo_adding
        && !o.notes_editing
        && !o.tools_focused
        && !o.shelf_drag_over
}

fn collapse_ownership(ctx: &AppCtx) -> CollapseOwnership {
    CollapseOwnership {
        is_expanded: ctx.sm.is_expanded(),
        is_pinned: ctx.rt.is_pinned,
        dragging_volume: ctx.dragging_volume.is_some(),
        dragging_scrub: ctx.dragging_scrub.is_some(),
        pending_shelf_drag: ctx.pending_shelf_drag.is_some(),
        scrub_active: ctx.sm.scrub_active,
        todo_adding: ctx.rt.todo_adding,
        notes_editing: ctx.rt.note_focus != 0,
        tools_focused: ctx.rt.tools_focused,
        shelf_drag_over: ctx.rt.shelf_drag_over,
    }
}

fn maybe_arm_collapse_timer(ctx: &AppCtx) {
    if !ctx.mouse_tracked && can_auto_collapse(collapse_ownership(ctx)) {
        unsafe {
            SetTimer(ctx.hwnd, TIMER_COLLAPSE, HOVER_CLOSE_DELAY_MS, None);
        }
    }
}

fn resolve_scrub_end(commit: bool, preview_ratio: &mut Option<f32>, track_duration_sec: f64) -> Option<f64> {
    let ratio = preview_ratio.take()?;
    if commit && track_duration_sec > 0.5 {
        Some((ratio as f64) * track_duration_sec)
    } else {
        None
    }
}

fn expanded_hits_interactive(sm: &NotchStateMachine) -> bool {
    sm.is_expanded()
        && sm.open_spring.pos >= 0.85
        && !sm.sliding_pages
        && !sm.morph_crossfading
        && !sm.scrub_active
}

fn hit_has_hover_visual(hits: &[HitRegion], idx: Option<usize>) -> bool {
    idx.and_then(|i| hits.get(i))
        .is_some_and(|h| !matches!(h.action, NotchAction::ToggleExpand))
}

fn should_trigger_hover_open(
    mouse_tracked: bool,
    is_expanded: bool,
    has_popup: bool,
    trigger_is_hover: bool,
) -> bool {
    mouse_tracked && !is_expanded && !has_popup && trigger_is_hover
}

fn apply_compositor_frame(ctx: &mut AppCtx) {
    let scale = ctx.sm.scale_spring.pos;
    let live_scale_ratio = (scale / ctx.size_scale.max(0.5)).clamp(0.5, 1.5);
    let (win_w_dip, _) = fixed_window_dip(ctx.size_scale);
    let g = ctx.sm.current_geom(scale);
    let exp_g = expanded_geom(ctx.sm.expanded_kind).scaled(scale);
    let classic = ctx.state.settings.notch_style != "Floating";
    ctx.comp.set_notch_geometry(&ctx.gfx, win_w_dip, g.w, g.h, g.radius, g.ear, classic);

    let scrub_off = if ctx.sm.scrub_active {
        Some(ctx.sm.scrub_offset)
    } else {
        None
    };
    let page_b_slide = if ctx.sm.scrub_active {
        ctx.scrub_has_neighbor
    } else {
        ctx.sm.sliding_pages || (ctx.sm.scrub_canceling && ctx.scrub_has_neighbor)
    };
    let morph_fade_t = if ctx.sm.morph_crossfading {
        Some(ctx.sm.morph_fade_spring.pos.clamp(0.0, 1.0))
    } else {
        None
    };

    ctx.comp.set_transition_props(
        win_w_dip,
        classic,
        exp_g.w,
        live_scale_ratio,
        ctx.sm.open_spring.pos.clamp(0.0, 1.0),
        ctx.sm.slide_spring.pos.clamp(0.0, 1.0),
        ctx.sm.slide_dir,
        ctx.state.settings.motion_blur && !ctx.reduced_motion,
        page_b_slide,
        scrub_off,
        ctx.sm.scrub_canceling,
        morph_fade_t,
    );

    let is_exp = ctx.sm.is_expanded() || ctx.sm.open_spring.pos > 0.45;
    let show_eq = if !ctx.rt.has_media_session && !ctx.rt.is_playing {
        false
    } else if is_exp {
        ctx.rt.active_page != "Shelf" && ctx.sm.expanded_kind != ExpandedKind::Lyrics && ctx.rt.is_playing
    } else {
        ctx.sm.compact_kind == CompactKind::Media
    };
    ctx.comp.set_equalizer_playing(ctx.rt.is_playing, show_eq);
    if show_eq {
        let raised = matches!(ctx.rt.active_page.as_str(), "Music" | "Todo") && !ctx.rt.todo_show_calendar;
        ctx.comp.position_equalizer(win_w_dip, g.w, g.h, classic, is_exp, raised);
    }
}

fn geom_window_rect_px(g: NotchGeom, classic: bool, dpi: f32, size_scale: f32) -> (i32, i32, i32, i32, i32, i32) {
    let (win_w_dip, _) = fixed_window_dip(size_scale);
    let x_dip = (win_w_dip - g.w) * 0.5;
    let y_dip = top_dip(classic);
    (
        (x_dip * dpi).round() as i32,
        (y_dip * dpi).round() as i32,
        (g.w * dpi).round() as i32,
        (g.h * dpi).round() as i32,
        (g.radius * dpi).round() as i32,
        (g.ear * dpi).round() as i32,
    )
}

fn update_settled_hit_region(ctx: &AppCtx) {
    if ctx.sm.fullscreen_hidden {
        set_empty_hit_region(ctx.hwnd);
        return;
    }
    let classic = ctx.state.settings.notch_style != "Floating";
    let g = ctx.sm.current_geom(ctx.size_scale);
    let (x, y, w, h, r, ear) = geom_window_rect_px(g, classic, ctx.dpi_scale, ctx.size_scale);
    let strip = classic;
    apply_notch_hit_region(ctx.hwnd, x, y, w, h, r, ear, classic, strip, ctx.dpi_scale);
}

fn update_union_hit_region(ctx: &AppCtx) {
    if ctx.sm.fullscreen_hidden {
        set_empty_hit_region(ctx.hwnd);
        return;
    }
    let classic = ctx.state.settings.notch_style != "Floating";
    let a = ctx.sm.current_geom(ctx.size_scale);
    let b = ctx.sm.target_geom(ctx.size_scale);
    let u = NotchGeom {
        w: a.w.max(b.w),
        h: a.h.max(b.h),
        radius: a.radius.max(b.radius),
        ear: a.ear.max(b.ear),
    };
    let (x, y, w, h, r, ear) = geom_window_rect_px(u, classic, ctx.dpi_scale, ctx.size_scale);
    apply_notch_hit_region(ctx.hwnd, x, y, w, h, r, ear, classic, classic, ctx.dpi_scale);
}

fn window_px_to_page_dip(ctx: &AppCtx, px: f32, py: f32) -> (f32, f32) {
    let scale = ctx.size_scale;
    let eff = ctx.dpi_scale * scale;
    let (win_w_dip, _) = fixed_window_dip(scale);
    let page_x_px = surface_origin_px(win_w_dip, PAGE_SURF_W, ctx.dpi_scale, scale);
    let top_y_px = (top_dip(ctx.state.settings.notch_style != "Floating") * ctx.dpi_scale).round();
    ((px - page_x_px) / eff, (py - top_y_px) / eff)
}

fn window_px_to_compact_dip(ctx: &AppCtx, px: f32, py: f32) -> (f32, f32) {
    let scale = ctx.size_scale;
    let eff = ctx.dpi_scale * scale;
    let (win_w_dip, _) = fixed_window_dip(scale);
    let compact_x_px = surface_origin_px(win_w_dip, COMPACT_SURF_W, ctx.dpi_scale, scale);
    let top_y_px = (top_dip(ctx.state.settings.notch_style != "Floating") * ctx.dpi_scale).round();
    ((px - compact_x_px) / eff, (py - top_y_px) / eff)
}

fn sync_lyrics_timer(ctx: &AppCtx) {
    let need = ctx.rt.is_playing
        && ctx.rt.show_lyrics_inline
        && ctx.state.settings.show_lyrics
        && ctx.rt.lyrics.len() > 1
        && (ctx.rt.active_page == "Music" || !ctx.sm.is_expanded());
    unsafe {
        if need {
            SetTimer(ctx.hwnd, TIMER_LYRICS_TICK, 380, None);
        } else {
            let _ = KillTimer(ctx.hwnd, TIMER_LYRICS_TICK);
        }
    }
}

fn trigger_smtc_poll(hwnd: HWND) {
    let hwnd_val = hwnd.0 as isize;
    services::refresh_media_session_bg(move |_sess| unsafe {
        let _ = PostMessageW(HWND(hwnd_val as *mut _), WM_MEDIA_UPDATED, WPARAM(0), LPARAM(0));
    });
}

fn trigger_lyrics_fetch(hwnd: HWND, artist: String, title: String) {
    let hwnd_val = hwnd.0 as isize;
    services::fetch_lyrics_lrclib_bg(artist, title, move |a, t, state, lines| {
        if let Ok(mut guard) = PENDING_LYRICS.get_or_init(|| Mutex::new(None)).lock() {
            *guard = Some((a, t, state, lines));
        }
        unsafe {
            let _ = PostMessageW(HWND(hwnd_val as *mut _), WM_LYRICS_UPDATED, WPARAM(0), LPARAM(0));
        }
    });
}

fn trigger_ics_sync(hwnd: HWND, url_or_path: String) {
    let hwnd_val = hwnd.0 as isize;
    services::load_ics_events_bg(url_or_path, move |events| {
        if let Ok(mut guard) = PENDING_ICS.get_or_init(|| Mutex::new(None)).lock() {
            *guard = Some(events);
        }
        unsafe {
            let _ = PostMessageW(HWND(hwnd_val as *mut _), WM_ICS_UPDATED, WPARAM(0), LPARAM(0));
        }
    });
}

fn load_selected_note_draft(state: &AppState, rt: &mut NotchRuntime) {
    if state.notes.is_empty() {
        rt.selected_note_idx = 0;
        rt.note_draft_title.clear();
        rt.note_draft_body.clear();
        rt.note_draft_color = "Yellow".into();
        rt.note_draft_dirty = false;
        return;
    }
    if rt.selected_note_idx >= state.notes.len() {
        rt.selected_note_idx = state.notes.len() - 1;
    }
    let n = &state.notes[rt.selected_note_idx];
    rt.note_draft_title = n.title.clone();
    rt.note_draft_body = n.body.clone();
    rt.note_draft_color = n.color.clone();
    rt.note_draft_dirty = false;
}

fn trigger_notes_sync_bg(ctx: &mut AppCtx) {
    if ctx.rt.notes_syncing {
        return;
    }
    ctx.rt.notes_syncing = true;
    ctx.rt.notes_sync_status = "Syncing...".into();
    ctx.page_dirty = true;
    let pref = ctx.state.settings.notes_provider.clone();
    let hwnd_val = ctx.hwnd.0 as isize;
    services::sync_notes_bg(pref, move |res| {
        if let Ok(mut g) = PENDING_NOTES_SYNC.get_or_init(|| Mutex::new(None)).lock() {
            *g = Some(res);
        }
        unsafe {
            let _ = PostMessageW(HWND(hwnd_val as *mut _), WM_NOTES_SYNCED, WPARAM(0), LPARAM(0));
        }
    });
}

fn trigger_note_push_bg(ctx: &mut AppCtx, note: NoteItem) {
    let pref = ctx.state.settings.notes_provider.clone();
    let hwnd_val = ctx.hwnd.0 as isize;
    services::push_note_bg(pref, note, move |local_id, res| {
        if let Ok(mut g) = PENDING_NOTE_PUSH.get_or_init(|| Mutex::new(None)).lock() {
            *g = Some((local_id, res));
        }
        unsafe {
            let _ = PostMessageW(HWND(hwnd_val as *mut _), WM_NOTE_PUSHED, WPARAM(0), LPARAM(0));
        }
    });
}

fn save_active_note_draft(ctx: &mut AppCtx, push_remote: bool) {
    let title_raw = ctx.rt.note_draft_title.trim().to_string();
    let body_raw = ctx.rt.note_draft_body.trim_end().to_string();
    let color = if ctx.rt.note_draft_color.is_empty() {
        "Yellow".into()
    } else {
        ctx.rt.note_draft_color.clone()
    };
    let title = if title_raw.is_empty() {
        if body_raw.is_empty() {
            "Untitled Note".into()
        } else {
            body_raw.lines().next().unwrap_or("Untitled Note").chars().take(42).collect()
        }
    } else {
        title_raw
    };
    let now_lbl = LocalDateTime::now().format_hhmm();
    let now_ts = services::notes::current_unix_secs();

    let snapshot = if let Some(existing) = ctx.state.notes.get_mut(ctx.rt.selected_note_idx) {
        existing.title = title.clone();
        existing.body = body_raw.clone();
        existing.color = color;
        existing.updated_label = now_lbl;
        existing.updated_ts = now_ts;
        existing.clone()
    } else {
        let item = NoteItem {
            id: services::make_local_note_id(),
            title: title.clone(),
            body: body_raw.clone(),
            color,
            is_pinned: false,
            source: ctx.rt.notes_provider_active.clone(),
            external_id: String::new(),
            updated_label: now_lbl,
            updated_ts: now_ts,
        };
        ctx.state.notes.insert(0, item.clone());
        ctx.rt.selected_note_idx = 0;
        ctx.rt.notes_page_offset = 0;
        item
    };
    ctx.rt.note_draft_title = title;
    ctx.rt.note_draft_body = body_raw;
    ctx.rt.note_draft_dirty = false;
    save_state(&ctx.state);
    if push_remote {
        trigger_note_push_bg(ctx, snapshot);
    }
}

fn switch_page_animated(ctx: &mut AppCtx, new_page: String) {
    if new_page.eq_ignore_ascii_case(&ctx.rt.active_page) {
        return;
    }
    if ctx.sm.sliding_pages || ctx.sm.morph_crossfading {
        ctx.comp.swap_pages();
    }
    let pages = &ctx.state.settings.enabled_pages;
    let old_idx = pages.iter().position(|p| p.eq_ignore_ascii_case(&ctx.rt.active_page)).unwrap_or(0);
    let new_idx = pages.iter().position(|p| p.eq_ignore_ascii_case(&new_page)).unwrap_or(0);
    let dir = if new_idx >= old_idx { 1.0 } else { -1.0 };

    ctx.rt.active_page = new_page.clone();
    ctx.rt.todo_adding = false;
    ctx.rt.todo_editing = false;
    ctx.rt.todo_show_calendar = false;
    ctx.rt.todo_show_notes = false;
    ctx.rt.note_focus = 0;
    ctx.rt.tools_focused = false;
    ctx.hovered_hit_idx = None;
    ctx.scrub_neighbor_dir = 0;

    let new_exp = compute_expanded_kind(&ctx.state, &ctx.rt);
    ctx.sm.morph_expanded(new_exp, false);

    let exp_g = expanded_geom(new_exp);
    let ox = (PAGE_SURF_W - exp_g.w) * 0.5;
    let eff = ctx.comp.effective_scale();
    if let Ok(hits) = ctx.gfx.draw_to_surface(&ctx.comp.page_b_surface, eff, |canvas| {
        draw_expanded_surface_at(canvas, &ctx.state, &ctx.rt, &new_page, ox, exp_g.w, exp_g.h, false)
    }) {
        ctx.hits = hits;
    }
    ctx.sm.trigger_page_slide(dir);
    sync_lyrics_timer(ctx);
    start_animation(ctx);
}

fn show_hud_kind(ctx: &mut AppCtx, hud: HudKind) {
    if !ctx.state.settings.show_hud_pills {
        return;
    }
    ctx.rt.popup_card = None;
    ctx.rt.hud_message = Some(hud);
    sync_compact_kind_animated(ctx);
    ctx.compact_dirty = true;
    sync_dirty_surfaces(ctx);
    apply_compositor_frame(ctx);
    start_animation(ctx);
    unsafe {
        SetTimer(ctx.hwnd, TIMER_HUD_HIDE, 2600, None);
    }
}

fn show_popup_card(ctx: &mut AppCtx, card: PopupCardState, duration_ms: u32) {
    ctx.rt.hud_message = None;
    ctx.rt.popup_card = Some(card);
    sync_compact_kind_animated(ctx);
    ctx.compact_dirty = true;
    sync_dirty_surfaces(ctx);
    apply_compositor_frame(ctx);
    start_animation(ctx);
    unsafe {
        SetTimer(ctx.hwnd, TIMER_HUD_HIDE, duration_ms.max(1500), None);
    }
}

fn show_hud_pill(ctx: &mut AppCtx, msg: impl Into<String>) {
    let text = if ctx.state.settings.show_message_preview {
        msg.into()
    } else {
        "Notification".into()
    };
    show_hud_kind(ctx, HudKind::Text(text));
}

fn schedule_minute_timer(hwnd: HWND) {
    let sec = LocalDateTime::now().second;
    let ms = ((60 - sec).max(1) * 1000) as u32;
    unsafe {
        SetTimer(hwnd, TIMER_MINUTE, ms, None);
    }
}

/// Returns `Some(focus_want)` if window keyboard focusability should change after borrow ends.
fn handle_notch_action(ctx: &mut AppCtx, action: NotchAction) -> Option<bool> {
    let mut focus_change: Option<bool> = None;
    match action {
        NotchAction::ToggleExpand => {
            ctx.rt.popup_card = None;
            ctx.rt.hud_message = None;
            unsafe { let _ = KillTimer(ctx.hwnd, TIMER_HUD_HIDE); }
            ctx.compact_dirty = true;
            if !ctx.sm.is_expanded() {
                ctx.rt.is_pinned = ctx.state.settings.open_trigger == "Click";
                ctx.sm.is_pinned = ctx.rt.is_pinned;
                let exp = compute_expanded_kind(&ctx.state, &ctx.rt);
                ctx.sm.expand(exp);
                ctx.page_dirty = true;
                ctx.blur_dirty = true;
                sync_dirty_surfaces(ctx);
                sync_lyrics_timer(ctx);
                start_animation(ctx);
            } else {
                if ctx.rt.note_draft_dirty {
                    save_active_note_draft(ctx, true);
                }
                ctx.rt.is_pinned = false;
                ctx.rt.todo_adding = false;
                ctx.rt.note_focus = 0;
                ctx.rt.tools_focused = false;
                ctx.hovered_hit_idx = None;
                ctx.sm.collapse();
                sync_compact_kind_animated(ctx);
                sync_lyrics_timer(ctx);
                start_animation(ctx);
                if ctx.keyboard_focused {
                    ctx.keyboard_focused = false;
                    focus_change = Some(false);
                }
            }
        }
        NotchAction::OpenSettings => unsafe {
            let _ = PostMessageW(ctx.hwnd, WM_COMMAND, WPARAM(MENU_SETTINGS), LPARAM(0));
        },
        NotchAction::OpenQuickTools => {
            ctx.rt.is_pinned = true;
            ctx.sm.is_pinned = true;
            ctx.rt.tools_focused = true;
            ctx.keyboard_focused = true;
            focus_change = Some(true);
            if ctx.sm.is_expanded() {
                if ctx.rt.active_page == "Tools" {
                    ctx.page_dirty = true;
                    sync_dirty_surfaces(ctx);
                } else {
                    switch_page_animated(ctx, "Tools".into());
                }
            } else {
                ctx.rt.active_page = "Tools".into();
                let exp = compute_expanded_kind(&ctx.state, &ctx.rt);
                ctx.sm.expand(exp);
                ctx.page_dirty = true;
                ctx.blur_dirty = true;
                sync_dirty_surfaces(ctx);
                start_animation(ctx);
            }
        }
        NotchAction::LaunchOcr => {
            let hwnd_val = ctx.hwnd.0 as isize;
            ctx.rt.is_pinned = true;
            ctx.sm.is_pinned = true;
            ctx.rt.active_page = "Tools".into();
            ctx.rt.tools_result = "Drag an area on screen to extract text (Esc cancels)...".into();
            let exp = compute_expanded_kind(&ctx.state, &ctx.rt);
            ctx.sm.expand(exp);
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
            start_animation(ctx);
            services::run_smart_ocr_async(move |txt| {
                if let Ok(mut guard) = PENDING_OCR.get_or_init(|| Mutex::new(None)).lock() {
                    *guard = Some(txt);
                }
                unsafe {
                    let _ = PostMessageW(HWND(hwnd_val as *mut _), WM_OCR_DONE, WPARAM(0), LPARAM(0));
                }
            });
        }
        NotchAction::SelectPage(id) => switch_page_animated(ctx, id),
        NotchAction::PrevPage => {
            let pages = &ctx.state.settings.enabled_pages;
            if let Some(idx) = pages.iter().position(|p| p.eq_ignore_ascii_case(&ctx.rt.active_page)) {
                if idx > 0 {
                    switch_page_animated(ctx, pages[idx - 1].clone());
                }
            }
        }
        NotchAction::NextPage => {
            let pages = &ctx.state.settings.enabled_pages;
            if let Some(idx) = pages.iter().position(|p| p.eq_ignore_ascii_case(&ctx.rt.active_page)) {
                if idx + 1 < pages.len() {
                    switch_page_animated(ctx, pages[idx + 1].clone());
                }
            }
        }
        NotchAction::MediaPrev => {
            services::send_media_prev();
            ctx.rt.lyric_index = 0;
            ctx.rt.track_pos_sec = 0.0;
            ctx.rt.track_pos_updated = Instant::now();
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
        }
        NotchAction::MediaPlayPause => {
            ctx.rt.is_playing = !ctx.rt.is_playing;
            if ctx.rt.is_playing {
                ctx.rt.track_pos_updated = Instant::now();
            } else {
                ctx.rt.track_pos_sec = ctx.rt.estimated_track_pos_sec();
            }
            services::send_media_play_pause();
            sync_compact_kind_animated(ctx);
            sync_lyrics_timer(ctx);
            ctx.compact_dirty = true;
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
            apply_compositor_frame(ctx);
        }
        NotchAction::MediaNext => {
            services::send_media_next();
            ctx.rt.lyric_index = 0;
            ctx.rt.track_pos_sec = 0.0;
            ctx.rt.track_pos_updated = Instant::now();
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
        }
        NotchAction::ToggleLyrics => {
            if !ctx.state.settings.show_lyrics {
                return focus_change;
            }
            if ctx.sm.sliding_pages || ctx.sm.morph_crossfading {
                ctx.comp.swap_pages();
            }
            ctx.rt.show_volume_popover = false;
            ctx.rt.show_lyrics_inline = !ctx.rt.show_lyrics_inline;
            ctx.state.settings.lyrics_inline_enabled = ctx.rt.show_lyrics_inline;
            save_state(&ctx.state);
            let new_exp = compute_expanded_kind(&ctx.state, &ctx.rt);
            if ctx.sm.is_expanded() && ctx.sm.expanded_kind != new_exp {
                let exp_g = expanded_geom(new_exp);
                let ox = (PAGE_SURF_W - exp_g.w) * 0.5;
                let eff = ctx.comp.effective_scale();
                let page_id = ctx.rt.active_page.clone();
                if let Ok(hits) = ctx.gfx.draw_to_surface(&ctx.comp.page_b_surface, eff, |canvas| {
                    draw_expanded_surface_at(canvas, &ctx.state, &ctx.rt, &page_id, ox, exp_g.w, exp_g.h, false)
                }) {
                    ctx.hits = hits;
                }
                ctx.sm.morph_expanded(new_exp, true);
            } else {
                ctx.page_dirty = true;
            }
            ctx.compact_dirty = true;
            ctx.blur_dirty = true;
            sync_compact_kind_animated(ctx);
            sync_dirty_surfaces(ctx);
            sync_lyrics_timer(ctx);
            start_animation(ctx);
        }
        NotchAction::NextLyricLine => {
            if !ctx.rt.lyrics.is_empty() {
                let prev = ctx.rt.lyric_index;
                let idx = (prev + 1) % ctx.rt.lyrics.len();
                ctx.rt.lyric_index = idx;
                ctx.sm.trigger_lyric_transition(if idx >= prev { 1.0 } else { -1.0 });
                ctx.page_dirty = true;
                ctx.compact_dirty = true;
                if ctx.sm.is_expanded() && ctx.rt.active_page == "Music" && ctx.rt.show_lyrics_inline {
                    start_animation(ctx);
                } else {
                    sync_dirty_surfaces(ctx);
                }
            }
        }
        NotchAction::MediaScrub { bar_x, bar_w } => {
            ctx.dragging_scrub = Some((bar_x, bar_w));
            let ratio = ((ctx.rt.hover_x - bar_x) / bar_w.max(1.0)).clamp(0.0, 1.0);
            ctx.rt.scrub_preview_ratio = Some(ratio);
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
        }
        NotchAction::ToggleVolumePopover => {
            ctx.rt.show_volume_popover = !ctx.rt.show_volume_popover;
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
        }
        NotchAction::ToggleMute => {
            services::toggle_mute();
            let (v, m) = services::get_master_volume();
            ctx.rt.volume_pct = v;
            ctx.rt.muted = m;
            ctx.page_dirty = true;
            if ctx.state.settings.hud_volume {
                show_hud_kind(ctx, HudKind::Volume { pct: v, muted: m });
            } else {
                sync_dirty_surfaces(ctx);
            }
        }
        NotchAction::VolumeSlider { bar_x, bar_w } => {
            ctx.dragging_volume = Some((bar_x, bar_w));
            let ratio = ((ctx.rt.hover_x - bar_x) / bar_w.max(1.0)).clamp(0.0, 1.0);
            let pct = (ratio * 100.0).round() as i32;
            ctx.rt.volume_pct = pct;
            ctx.rt.muted = pct == 0;
            services::set_master_volume(pct);
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
        }
        NotchAction::PomoMode(mode) => {
            ctx.rt.pomo_mode = mode.clone();
            ctx.rt.pomo_running = false;
            unsafe { let _ = KillTimer(ctx.hwnd, TIMER_POMO_SEC); }
            let mins = match mode.as_str() {
                "Short" => ctx.state.settings.pomodoro_short_min,
                "Long" => ctx.state.settings.pomodoro_long_min,
                _ => ctx.state.settings.pomodoro_work_min,
            };
            ctx.rt.pomo_total_sec = mins.max(1) * 60;
            ctx.rt.pomo_remaining_sec = ctx.rt.pomo_total_sec;
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
        }
        NotchAction::PomoToggle => {
            ctx.rt.pomo_running = !ctx.rt.pomo_running;
            unsafe {
                if ctx.rt.pomo_running {
                    SetTimer(ctx.hwnd, TIMER_POMO_SEC, 1000, None);
                } else {
                    let _ = KillTimer(ctx.hwnd, TIMER_POMO_SEC);
                }
            }
            ctx.page_dirty = true;
            show_hud_pill(ctx, if ctx.rt.pomo_running { "Focus started" } else { "Focus paused" });
        }
        NotchAction::PomoSkip => {
            ctx.rt.pomo_running = false;
            unsafe { let _ = KillTimer(ctx.hwnd, TIMER_POMO_SEC); }
            if ctx.rt.pomo_mode == "Work" {
                ctx.rt.pomo_mode = if ctx.rt.pomo_round >= 4 { "Long".into() } else { "Short".into() };
            } else {
                ctx.rt.pomo_round = if ctx.rt.pomo_mode == "Long" { 1 } else { (ctx.rt.pomo_round % 4) + 1 };
                ctx.rt.pomo_mode = "Work".into();
            }
            let mins = match ctx.rt.pomo_mode.as_str() {
                "Short" => ctx.state.settings.pomodoro_short_min,
                "Long" => ctx.state.settings.pomodoro_long_min,
                _ => ctx.state.settings.pomodoro_work_min,
            };
            ctx.rt.pomo_total_sec = mins.max(1) * 60;
            ctx.rt.pomo_remaining_sec = ctx.rt.pomo_total_sec;
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
        }
        NotchAction::PomoReset => {
            ctx.rt.pomo_running = false;
            unsafe { let _ = KillTimer(ctx.hwnd, TIMER_POMO_SEC); }
            ctx.rt.pomo_remaining_sec = ctx.rt.pomo_total_sec;
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
        }
        NotchAction::WaterAdd => {
            apply_water_drink(ctx, true);
        }
        NotchAction::WaterRefill => {
            apply_water_refill(ctx, true);
        }
        NotchAction::WaterSub => {
            let step = ctx.state.settings.water_drink_ml.clamp(50, 500);
            let before = ctx.state.settings.water_consumed_ml;
            ctx.state.settings.water_consumed_ml = before.saturating_sub(step);
            let restored = before - ctx.state.settings.water_consumed_ml;
            let cap = ctx.state.settings.water_bottle_ml.max(100);
            ctx.state.settings.water_in_bottle_ml = (ctx.state.settings.water_in_bottle_ml + restored).min(cap);
            save_state(&ctx.state);
            ctx.compact_dirty = true;
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
        }
        NotchAction::WaterReset => {
            let now = Instant::now();
            if ctx.rt.water_reset_confirm_until.is_some_and(|t| t > now) {
                ctx.rt.water_reset_confirm_until = None;
                ctx.state.settings.water_consumed_ml = 0;
                ctx.state.settings.water_in_bottle_ml = ctx.state.settings.water_bottle_ml.max(100);
                ctx.state.settings.water_refills_today = 0;
                save_state(&ctx.state);
                ctx.compact_dirty = true;
                ctx.page_dirty = true;
                sync_dirty_surfaces(ctx);
            } else {
                ctx.rt.water_reset_confirm_until = Some(now + std::time::Duration::from_secs(3));
                ctx.page_dirty = true;
                sync_dirty_surfaces(ctx);
            }
        }
        NotchAction::TodoToggle(i) => {
            if let Some(t) = ctx.state.todos.get_mut(i) {
                t.is_done = !t.is_done;
                save_state(&ctx.state);
                ctx.compact_dirty = true;
                ctx.page_dirty = true;
                sync_dirty_surfaces(ctx);
            }
        }
        NotchAction::TodoDelete(i) => {
            if i < ctx.state.todos.len() {
                ctx.state.todos.remove(i);
                if ctx.rt.todo_page_offset >= ctx.state.todos.len() && ctx.rt.todo_page_offset >= 2 {
                    ctx.rt.todo_page_offset = ctx.rt.todo_page_offset.saturating_sub(2);
                }
                save_state(&ctx.state);
                ctx.compact_dirty = true;
                ctx.page_dirty = true;
                sync_dirty_surfaces(ctx);
            }
        }
        NotchAction::TodoStartAdd | NotchAction::TodoFocusInput | NotchAction::TodoEdit(_) | NotchAction::TodoFocusTime => {
            match action {
                NotchAction::TodoEdit(i) => {
                    let item = ctx.state.todos.get(i)?;
                    ctx.rt.todo_edit_index = Some(i);
                    ctx.rt.todo_draft = item.title.clone();
                    ctx.rt.todo_draft_time = if item.time_label == "All day" { String::new() } else { item.time_label.clone() };
                    ctx.rt.todo_draft_daily = item.is_daily;
                }
                NotchAction::TodoStartAdd => {
                    ctx.rt.todo_edit_index = None;
                    ctx.rt.todo_draft.clear();
                    ctx.rt.todo_draft_time.clear();
                    ctx.rt.todo_draft_daily = false;
                }
                _ => {}
            }
            ctx.rt.todo_time_focused = matches!(action, NotchAction::TodoFocusTime);
            ctx.rt.todo_adding = true;
            ctx.rt.todo_editing = false;
            ctx.rt.is_pinned = true;
            ctx.sm.is_pinned = true;
            ctx.keyboard_focused = true;
            focus_change = Some(true);
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
        }
        NotchAction::TodoCancelAdd => {
            ctx.rt.todo_adding = false;
            ctx.rt.todo_draft.clear();
            if ctx.state.settings.open_trigger == "Hover" {
                ctx.rt.is_pinned = false;
                ctx.sm.is_pinned = false;
            }
            if ctx.keyboard_focused {
                ctx.keyboard_focused = false;
                focus_change = Some(false);
            }
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
        }
        NotchAction::TodoToggleEdit => {
            ctx.rt.todo_editing = !ctx.rt.todo_editing;
            ctx.rt.todo_adding = false;
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
        }
        NotchAction::TodoToggleDaily => {
            ctx.rt.todo_draft_daily = !ctx.rt.todo_draft_daily;
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
        }
        NotchAction::TodoPagePrev => {
            ctx.rt.todo_page_offset = ctx.rt.todo_page_offset.saturating_sub(2);
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
        }
        NotchAction::TodoPageNext => {
            if ctx.rt.todo_page_offset + 2 < ctx.state.todos.len() {
                ctx.rt.todo_page_offset += 2;
                ctx.page_dirty = true;
                sync_dirty_surfaces(ctx);
            }
        }
        NotchAction::TodoToggleCalendar => {
            if ctx.rt.note_draft_dirty {
                save_active_note_draft(ctx, true);
            }
            ctx.rt.todo_show_notes = false;
            ctx.rt.note_focus = 0;
            ctx.rt.todo_show_calendar = !ctx.rt.todo_show_calendar;
            ctx.rt.todo_adding = false;
            morph_active_expanded_if_needed(ctx);
        }
        NotchAction::TodoToggleNotes => {
            ctx.rt.todo_show_notes = !ctx.rt.todo_show_notes;
            ctx.rt.todo_show_calendar = false;
            ctx.rt.todo_adding = false;
            if ctx.rt.todo_show_notes {
                ctx.rt.note_focus = 0;
                load_selected_note_draft(&ctx.state, &mut ctx.rt);
                if ctx.state.settings.notes_auto_sync {
                    trigger_notes_sync_bg(ctx);
                }
            } else {
                if ctx.rt.note_draft_dirty {
                    save_active_note_draft(ctx, true);
                }
                ctx.rt.note_focus = 0;
                if ctx.state.settings.open_trigger == "Hover" {
                    ctx.rt.is_pinned = false;
                    ctx.sm.is_pinned = false;
                }
                if ctx.keyboard_focused {
                    ctx.keyboard_focused = false;
                    focus_change = Some(false);
                }
            }
            morph_active_expanded_if_needed(ctx);
        }
        NotchAction::NoteSelect(i) => {
            if i < ctx.state.notes.len() {
                if ctx.rt.note_draft_dirty {
                    save_active_note_draft(ctx, true);
                }
                ctx.rt.selected_note_idx = i;
                ctx.rt.note_focus = 0;
                load_selected_note_draft(&ctx.state, &mut ctx.rt);
                ctx.page_dirty = true;
                sync_dirty_surfaces(ctx);
            }
        }
        NotchAction::NoteNew => {
            if ctx.rt.note_draft_dirty {
                save_active_note_draft(ctx, false);
            }
            let item = NoteItem {
                id: services::make_local_note_id(),
                title: String::new(),
                body: String::new(),
                color: "Yellow".into(),
                is_pinned: false,
                source: ctx.rt.notes_provider_active.clone(),
                external_id: String::new(),
                updated_label: LocalDateTime::now().format_hhmm(),
                updated_ts: services::notes::current_unix_secs(),
            };
            ctx.state.notes.insert(0, item);
            ctx.rt.selected_note_idx = 0;
            ctx.rt.notes_page_offset = 0;
            load_selected_note_draft(&ctx.state, &mut ctx.rt);
            ctx.rt.note_draft_dirty = true;
            ctx.rt.note_focus = 1;
            ctx.rt.is_pinned = true;
            ctx.sm.is_pinned = true;
            ctx.keyboard_focused = true;
            focus_change = Some(true);
            save_state(&ctx.state);
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
        }
        NotchAction::NoteFocusTitle | NotchAction::NoteFocusBody => {
            if ctx.state.notes.is_empty() {
                let item = NoteItem {
                    id: services::make_local_note_id(),
                    title: String::new(),
                    body: String::new(),
                    color: ctx.rt.note_draft_color.clone(),
                    is_pinned: false,
                    source: ctx.rt.notes_provider_active.clone(),
                    external_id: String::new(),
                    updated_label: LocalDateTime::now().format_hhmm(),
                    updated_ts: services::notes::current_unix_secs(),
                };
                ctx.state.notes.insert(0, item);
                ctx.rt.selected_note_idx = 0;
            }
            ctx.rt.note_focus = if matches!(action, NotchAction::NoteFocusTitle) { 1 } else { 2 };
            ctx.rt.is_pinned = true;
            ctx.sm.is_pinned = true;
            ctx.keyboard_focused = true;
            focus_change = Some(true);
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
        }
        NotchAction::NoteSave => {
            save_active_note_draft(ctx, true);
            ctx.rt.note_focus = 0;
            if ctx.state.settings.open_trigger == "Hover" {
                ctx.rt.is_pinned = false;
                ctx.sm.is_pinned = false;
            }
            if ctx.keyboard_focused {
                ctx.keyboard_focused = false;
                focus_change = Some(false);
            }
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
        }
        NotchAction::NoteDelete(i) => {
            if i < ctx.state.notes.len() {
                let removed = ctx.state.notes.remove(i);
                services::delete_note_bg(removed.source, removed.external_id);
                if ctx.rt.notes_page_offset >= ctx.state.notes.len() && ctx.rt.notes_page_offset >= 3 {
                    ctx.rt.notes_page_offset = ctx.rt.notes_page_offset.saturating_sub(3);
                }
                if ctx.rt.selected_note_idx >= ctx.state.notes.len() {
                    ctx.rt.selected_note_idx = ctx.state.notes.len().saturating_sub(1);
                }
                ctx.rt.note_focus = 0;
                load_selected_note_draft(&ctx.state, &mut ctx.rt);
                save_state(&ctx.state);
                ctx.page_dirty = true;
                sync_dirty_surfaces(ctx);
            }
        }
        NotchAction::NoteTogglePin(i) => {
            if let Some(n) = ctx.state.notes.get_mut(i) {
                n.is_pinned = !n.is_pinned;
                let target_id = n.id.clone();
                ctx.state.notes.sort_by(|a, b| {
                    b.is_pinned
                        .cmp(&a.is_pinned)
                        .then_with(|| b.updated_ts.cmp(&a.updated_ts))
                });
                if let Some(pos) = ctx.state.notes.iter().position(|x| x.id == target_id) {
                    ctx.rt.selected_note_idx = pos;
                }
                save_state(&ctx.state);
                ctx.page_dirty = true;
                sync_dirty_surfaces(ctx);
            }
        }
        NotchAction::NoteSetColor(col) => {
            ctx.rt.note_draft_color = col.clone();
            if let Some(n) = ctx.state.notes.get_mut(ctx.rt.selected_note_idx) {
                n.color = col;
                let snap = n.clone();
                save_state(&ctx.state);
                trigger_note_push_bg(ctx, snap);
            }
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
        }
        NotchAction::NoteCopy => {
            let mut txt = ctx.rt.note_draft_title.trim().to_string();
            if !ctx.rt.note_draft_body.trim().is_empty() {
                if !txt.is_empty() {
                    txt.push('\n');
                }
                txt.push_str(ctx.rt.note_draft_body.trim());
            }
            if !txt.is_empty() {
                services::write_clipboard_text(&txt);
                show_hud_pill(ctx, "Note copied to clipboard");
            }
        }
        NotchAction::NoteToTodo => {
            let title = if !ctx.rt.note_draft_title.trim().is_empty() {
                ctx.rt.note_draft_title.trim().to_string()
            } else {
                ctx.rt
                    .note_draft_body
                    .lines()
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_string()
            };
            if !title.is_empty() {
                ctx.state.todos.insert(
                    0,
                    TodoItem {
                        title,
                        is_done: false,
                        time_label: "From Note".into(),
                        is_daily: false,
                    },
                );
                ctx.rt.todo_page_offset = 0;
                save_state(&ctx.state);
                ctx.compact_dirty = true;
                ctx.page_dirty = true;
                sync_dirty_surfaces(ctx);
            }
        }
        NotchAction::NoteSyncNow => {
            trigger_notes_sync_bg(ctx);
            sync_dirty_surfaces(ctx);
        }
        NotchAction::NoteOpenExternal => {
            let (src, ext_id) = ctx
                .state
                .notes
                .get(ctx.rt.selected_note_idx)
                .map(|n| (n.source.clone(), n.external_id.clone()))
                .unwrap_or_else(|| (ctx.rt.notes_provider_active.clone(), String::new()));
            services::open_note_in_microsoft_app(&src, &ext_id);
        }
        NotchAction::NotePagePrev => {
            ctx.rt.notes_page_offset = ctx.rt.notes_page_offset.saturating_sub(3);
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
        }
        NotchAction::NotePageNext => {
            if ctx.rt.notes_page_offset + 3 < ctx.state.notes.len() {
                ctx.rt.notes_page_offset += 3;
                ctx.page_dirty = true;
                sync_dirty_surfaces(ctx);
            }
        }
        NotchAction::TodoCalPrevMonth => {
            if ctx.rt.todo_cal_month <= 1 {
                ctx.rt.todo_cal_month = 12;
                ctx.rt.todo_cal_year -= 1;
            } else {
                ctx.rt.todo_cal_month -= 1;
            }
            morph_active_expanded_if_needed(ctx);
        }
        NotchAction::TodoCalNextMonth => {
            if ctx.rt.todo_cal_month >= 12 {
                ctx.rt.todo_cal_month = 1;
                ctx.rt.todo_cal_year += 1;
            } else {
                ctx.rt.todo_cal_month += 1;
            }
            morph_active_expanded_if_needed(ctx);
        }
        NotchAction::TodoCalToday => {
            let now = LocalDateTime::now();
            ctx.rt.todo_cal_year = now.year;
            ctx.rt.todo_cal_month = now.month;
            ctx.rt.todo_cal_selected_date = now.format_iso_date();
            morph_active_expanded_if_needed(ctx);
        }
        NotchAction::TodoCalSelectDate(iso) => {
            ctx.rt.todo_cal_selected_date = iso;
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
        }
        NotchAction::TodoCalToggleView => {
            ctx.rt.todo_cal_week_view = !ctx.rt.todo_cal_week_view;
            morph_active_expanded_if_needed(ctx);
        }
        NotchAction::TodoAddQuick => {
            let title = ctx.rt.todo_draft.trim().to_string();
            let time = ctx.rt.todo_draft_time.trim();
            if title.is_empty() || (!time.is_empty() && parse_todo_time_range(time).is_none()) {
                return None;
            }
            let time_label = if time.is_empty() { "All day".into() } else { time.to_owned() };
            if let Some(idx) = ctx.rt.todo_edit_index.take() {
                let item = ctx.state.todos.get_mut(idx)?;
                item.title = title;
                item.time_label = time_label;
                item.is_daily = ctx.rt.todo_draft_daily;
            } else {
                ctx.state.todos.insert(0, TodoItem { title, is_done: false, time_label, is_daily: ctx.rt.todo_draft_daily });
                ctx.rt.todo_page_offset = 0;
            }
            ctx.rt.todo_draft.clear();
            ctx.rt.todo_adding = false;
            if ctx.state.settings.open_trigger == "Hover" {
                ctx.rt.is_pinned = false;
                ctx.sm.is_pinned = false;
            }
            if ctx.keyboard_focused {
                ctx.keyboard_focused = false;
                focus_change = Some(false);
            }
            save_state(&ctx.state);
            ctx.compact_dirty = true;
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
        }
        NotchAction::ShelfTabFiles => {
            ctx.rt.shelf_page = 0;
            ctx.rt.shelf_tab_clipboard = false;
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
        }
        NotchAction::ShelfTabClipboard => {
            ctx.rt.shelf_page = 0;
            ctx.rt.shelf_tab_clipboard = true;
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
        }
        NotchAction::ShelfPage(page) => {
            ctx.rt.shelf_page = page;
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
        }
        NotchAction::ShelfClear => {
            ctx.state.shelf.clear();
            save_state(&ctx.state);
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
        }
        NotchAction::ShelfDragOut(i) | NotchAction::ShelfOpen(i) => {
            if let Some(item) = ctx.state.shelf.get(i) {
                let op = services::to_wide_null("open");
                let path_w = services::to_wide_null(&item.full_path);
                unsafe {
                    ShellExecuteW(None, PCWSTR(op.as_ptr()), PCWSTR(path_w.as_ptr()), None, None, SW_SHOW);
                }
            }
        }
        NotchAction::ShelfRemove(i) => {
            if i < ctx.state.shelf.len() {
                ctx.state.shelf.remove(i);
                save_state(&ctx.state);
                ctx.page_dirty = true;
                sync_dirty_surfaces(ctx);
            }
        }
        NotchAction::ClipCopy(i) => {
            if let Some(e) = ctx.state.clipboard_history.get(i) {
                services::write_clipboard_text(&e.text);
                show_hud_pill(ctx, "Copied from history");
            }
        }
        NotchAction::ClipPin(i) => {
            if let Some(e) = ctx.state.clipboard_history.get_mut(i) {
                e.is_pinned = !e.is_pinned;
                save_state(&ctx.state);
                ctx.page_dirty = true;
                sync_dirty_surfaces(ctx);
            }
        }
        NotchAction::ClipDelete(i) => {
            if i < ctx.state.clipboard_history.len() {
                ctx.state.clipboard_history.remove(i);
                save_state(&ctx.state);
                ctx.page_dirty = true;
                sync_dirty_surfaces(ctx);
            }
        }
        NotchAction::ClipClear => {
            ctx.state.clipboard_history.retain(|c| c.is_pinned);
            save_state(&ctx.state);
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
        }
        NotchAction::ToolsFocusInput => {
            ctx.rt.translate_picker = None;
            ctx.rt.is_pinned = true;
            ctx.sm.is_pinned = true;
            ctx.rt.tools_focused = true;
            ctx.keyboard_focused = true;
            focus_change = Some(true);
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
        }
        NotchAction::ToolsPreset(expr) => {
            push_tools_undo(&mut ctx.rt);
            ctx.rt.ask_mode = 0;
            ctx.rt.ask_translate_mode = false;
            ctx.rt.tools_input = expr.clone();
            ctx.rt.tools_result = services::evaluate_smart_input(&expr).unwrap_or_default();
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
        }
        NotchAction::ToolsTranslate => {
            if ctx.rt.tools_input.trim().is_empty() {
                show_hud_pill(ctx, "Type text to translate first");
            } else {
                ctx.rt.ask_mode = 2;
                ctx.rt.ask_translate_mode = true;
                trigger_translate_bg(ctx);
            }
        }
        NotchAction::ToolsCopyResult => {
            let res = ctx.rt.tools_result.trim();
            if res.is_empty()
                || res.starts_with("Math, units")
                || res == "Translation"
                || res == "Summary"
                || res == "Summarizing..."
            {
                show_hud_pill(ctx, "Nothing to copy");
            } else {
                services::write_clipboard_text(res);
                show_hud_pill(ctx, "Copied result");
            }
        }
        NotchAction::ToolsPasteClipboard => {
            if let Some(clip) = services::read_clipboard_text() {
                let clean = clip.trim().to_string();
                if !clean.is_empty() {
                    push_tools_undo(&mut ctx.rt);
                    ctx.rt.tools_input = clean;
                    if ctx.rt.ask_mode == 1 {
                        trigger_summarize_bg(ctx);
                    } else if ctx.rt.ask_mode == 2 || ctx.rt.ask_translate_mode {
                        trigger_translate_bg(ctx);
                    } else {
                        ctx.page_dirty = true;
                        sync_dirty_surfaces(ctx);
                    }
                } else {
                    show_hud_pill(ctx, "Clipboard text is empty");
                }
            } else {
                show_hud_pill(ctx, "No text on clipboard");
            }
        }
        NotchAction::AskSetMode(m) => {
            let mode = m.min(2);
            ctx.rt.ask_mode = mode;
            ctx.rt.ask_translate_mode = mode == 2;
            ctx.rt.translate_picker = None;
            ctx.rt.ask_loading = false;
            ctx.rt.tools_focused = true;
            ctx.keyboard_focused = true;
            focus_change = Some(true);
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
        }
        NotchAction::AskSummarize => {
            if ctx.rt.tools_input.trim().is_empty() {
                show_hud_pill(ctx, "Paste or type text to summarize");
            } else {
                ctx.rt.ask_mode = 1;
                ctx.rt.ask_translate_mode = false;
                trigger_summarize_bg(ctx);
            }
        }
        NotchAction::AskToggleMode => {
            let next = (ctx.rt.ask_mode + 1) % 3;
            ctx.rt.ask_mode = next;
            ctx.rt.ask_translate_mode = next == 2;
            ctx.rt.translate_picker = None;
            ctx.rt.ask_loading = false;
            ctx.rt.tools_focused = true;
            ctx.keyboard_focused = true;
            focus_change = Some(true);
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
        }
        NotchAction::AskNewChat => {
            ctx.rt.ask_chat_history.clear();
            ctx.rt.tools_input.clear();
            ctx.rt.translate_provider.clear();
            ctx.rt.ask_loading = false;
            ctx.rt.tools_result = "Math, units, FX, translation, or Ask Intip...".into();
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
        }
        NotchAction::AskSubmit => {
            submit_tools_query(ctx);
        }
        NotchAction::TranslateSwap => {
            if ctx.rt.translate_src == "auto" {
                ctx.rt.translate_src = if ctx.rt.translate_dst == "en" { "id".into() } else { "en".into() };
            } else {
                std::mem::swap(&mut ctx.rt.translate_src, &mut ctx.rt.translate_dst);
            }
            if !ctx.rt.tools_result.is_empty()
                && !ctx.rt.tools_result.starts_with("Math, units")
                && !ctx.rt.tools_result.starts_with("Translating")
            {
                push_tools_undo(&mut ctx.rt);
                std::mem::swap(&mut ctx.rt.tools_input, &mut ctx.rt.tools_result);
            }
            if !ctx.rt.tools_input.trim().is_empty() {
                trigger_translate_bg(ctx);
            } else {
                ctx.page_dirty = true;
                sync_dirty_surfaces(ctx);
            }
        }
        NotchAction::TranslateOpenPicker(is_dst) => {
            ctx.rt.translate_picker = if ctx.rt.translate_picker == Some(is_dst) {
                None
            } else {
                Some(is_dst)
            };
            ctx.rt.translate_search.clear();
            ctx.rt.tools_focused = true;
            ctx.keyboard_focused = true;
            focus_change = Some(true);
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
        }
        NotchAction::TranslatePickLang(code) => {
            if let Some(is_dst) = ctx.rt.translate_picker.take() {
                if is_dst {
                    ctx.rt.translate_dst = code;
                } else {
                    ctx.rt.translate_src = code;
                }
                ctx.rt.translate_search.clear();
            }
            if ctx.rt.ask_translate_mode && !ctx.rt.tools_input.trim().is_empty() {
                trigger_translate_bg(ctx);
            } else {
                ctx.page_dirty = true;
                sync_dirty_surfaces(ctx);
            }
        }
        NotchAction::ClearNotifications => {
            services::clear_recent_notifications();
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
        }
        NotchAction::CalendarAddQuick => {
            let next_h = (LocalDateTime::now().hour + 1) % 24;
            let date_iso = if ctx.rt.todo_show_calendar && !ctx.rt.todo_cal_selected_date.is_empty() {
                ctx.rt.todo_cal_selected_date.clone()
            } else {
                LocalDateTime::now().format_iso_date()
            };
            ctx.state.events.push(CalendarEventItem {
                title: format!("Focus Session {}", ctx.state.events.len() + 1),
                time_label: format!("{:02}:00 - {:02}:30", next_h, next_h),
                source: "Local".into(),
                date_iso,
            });
            save_state(&ctx.state);
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
        }
        NotchAction::CalendarSyncIcs => {
            let src = ctx.state.settings.calendar_ics_url.trim().to_string();
            if src.is_empty() {
                if let Some(clip) = services::read_clipboard_text() {
                    let c = clip.trim().to_string();
                    if c.starts_with("https://") || c.ends_with(".ics") {
                        ctx.state.settings.calendar_ics_url = c.clone();
                        save_state(&ctx.state);
                        trigger_ics_sync(ctx.hwnd, c);
                        show_hud_pill(ctx, "Syncing .ics calendar...");
                        return focus_change;
                    }
                }
                show_hud_pill(ctx, "Copy an .ics URL first");
            } else {
                trigger_ics_sync(ctx.hwnd, src);
                show_hud_pill(ctx, "Syncing .ics calendar...");
            }
        }
        NotchAction::PopupDismiss => {
            ctx.rt.popup_card = None;
            ctx.rt.hud_message = None;
            unsafe { let _ = KillTimer(ctx.hwnd, TIMER_HUD_HIDE); }
            sync_compact_kind_animated(ctx);
            ctx.compact_dirty = true;
            sync_dirty_surfaces(ctx);
            apply_compositor_frame(ctx);
        }
        NotchAction::PopupWaterDrank => {
            ctx.rt.popup_card = None;
            unsafe { let _ = KillTimer(ctx.hwnd, TIMER_HUD_HIDE); }
            apply_water_drink(ctx, false);
        }
        NotchAction::PopupWaterSnooze => {
            ctx.rt.popup_card = None;
            unsafe { let _ = KillTimer(ctx.hwnd, TIMER_HUD_HIDE); }
            ctx.last_water_reminder = Instant::now();
            sync_compact_kind_animated(ctx);
            ctx.compact_dirty = true;
            sync_dirty_surfaces(ctx);
            apply_compositor_frame(ctx);
        }
        NotchAction::PopupWaterRefilled => {
            ctx.rt.popup_card = None;
            unsafe { let _ = KillTimer(ctx.hwnd, TIMER_HUD_HIDE); }
            apply_water_refill(ctx, false);
        }
        NotchAction::PopupTodoLater(idx) => {
            if let Some(t) = ctx.state.todos.get(idx) {
                ctx.last_todo_alert_keys.retain(|k| !k.contains(&t.title));
            }
            ctx.rt.popup_card = None;
            unsafe { let _ = KillTimer(ctx.hwnd, TIMER_HUD_HIDE); }
            sync_compact_kind_animated(ctx);
            ctx.compact_dirty = true;
            sync_dirty_surfaces(ctx);
            apply_compositor_frame(ctx);
        }
        NotchAction::PopupTodoDone(idx) => {
            ctx.rt.popup_card = None;
            unsafe { let _ = KillTimer(ctx.hwnd, TIMER_HUD_HIDE); }
            if let Some(t) = ctx.state.todos.get_mut(idx) {
                t.is_done = true;
                save_state(&ctx.state);
            }
            sync_compact_kind_animated(ctx);
            ctx.compact_dirty = true;
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
            apply_compositor_frame(ctx);
        }
        NotchAction::PopupAskWithText(txt) => {
            ctx.rt.popup_card = None;
            ctx.rt.hud_message = None;
            unsafe { let _ = KillTimer(ctx.hwnd, TIMER_HUD_HIDE); }
            ctx.rt.ask_mode = 0;
            ctx.rt.ask_translate_mode = false;
            ctx.rt.tools_input = txt.trim().to_string();
            ctx.rt.tools_result = services::evaluate_smart_input(&ctx.rt.tools_input)
                .unwrap_or_else(|| "Ask Intip anything or translate...".into());
            ctx.rt.is_pinned = true;
            ctx.sm.is_pinned = true;
            ctx.rt.tools_focused = true;
            ctx.keyboard_focused = true;
            focus_change = Some(true);
            ctx.rt.active_page = "Tools".into();
            let exp = compute_expanded_kind(&ctx.state, &ctx.rt);
            ctx.sm.expand(exp);
            ctx.compact_dirty = true;
            ctx.page_dirty = true;
            ctx.blur_dirty = true;
            sync_compact_kind_animated(ctx);
            sync_dirty_surfaces(ctx);
            start_animation(ctx);
        }
        NotchAction::PopupOpenToday => {
            ctx.rt.popup_card = None;
            ctx.rt.hud_message = None;
            unsafe { let _ = KillTimer(ctx.hwnd, TIMER_HUD_HIDE); }
            ctx.rt.is_pinned = ctx.state.settings.open_trigger == "Click";
            ctx.sm.is_pinned = ctx.rt.is_pinned;
            ctx.rt.active_page = "Today".into();
            let exp = compute_expanded_kind(&ctx.state, &ctx.rt);
            ctx.sm.expand(exp);
            ctx.compact_dirty = true;
            ctx.page_dirty = true;
            ctx.blur_dirty = true;
            sync_compact_kind_animated(ctx);
            sync_dirty_surfaces(ctx);
            start_animation(ctx);
        }
    }
    focus_change
}

unsafe extern "system" fn fg_event_hook(
    _hook: HWINEVENTHOOK,
    _event: u32,
    _hwnd: HWND,
    _id_obj: i32,
    _id_child: i32,
    _thread: u32,
    _time: u32,
) {
    let main_hwnd = MAIN_HWND.with(|h| *h.borrow());
    if !main_hwnd.0.is_null() {
        let _ = PostMessageW(main_hwnd, WM_FG_CHANGED, WPARAM(0), LPARAM(0));
    }
}

fn sync_display_and_refresh(ctx: &mut AppCtx) {
    let mon = selected_monitor(ctx.state.settings.selected_display_index);
    let mon_dpi = if mon.dpi_scale >= 1.0 {
        mon.dpi_scale
    } else {
        unsafe { (GetDpiForWindow(ctx.hwnd).max(96) as f32) / 96.0 }
    };
    let new_size_scale = ctx.state.settings.scale_multiplier_for_monitor(mon.width(), mon_dpi);
    let mon_changed = mon.left != ctx.monitor.left
        || mon.top != ctx.monitor.top
        || mon.right != ctx.monitor.right
        || mon.bottom != ctx.monitor.bottom;
    ctx.monitor = mon;
    ctx.clock.set_monitor_refresh_hz(mon.refresh_hz);

    if (mon_dpi - ctx.dpi_scale).abs() > 0.01 || (new_size_scale - ctx.size_scale).abs() > 0.005 || mon_changed {
        let old_scale = ctx.size_scale;
        ctx.dpi_scale = mon_dpi;
        ctx.size_scale = new_size_scale;
        ctx.hovered_hit_idx = None;
        ctx.rt.hover_x = -100.0;
        ctx.rt.hover_y = -100.0;
        ctx.sm.set_size_scale_target(new_size_scale);
        let _ = position_fixed_window(ctx.hwnd, mon, mon_dpi, new_size_scale);
        let _ = ctx.comp.update_dpi_and_scale(&ctx.gfx, mon_dpi, new_size_scale);
        ctx.compact_dirty = true;
        ctx.page_dirty = true;
        ctx.blur_dirty = true;
        if (old_scale - new_size_scale).abs() > 0.005 {
            start_animation(ctx);
        }
    } else {
        let _ = position_fixed_window(ctx.hwnd, mon, ctx.dpi_scale, new_size_scale);
    }
}

pub(crate) fn sync_pomo_duration_from_settings(state: &AppState, rt: &mut NotchRuntime) {
    if rt.pomo_running {
        return;
    }
    let mins = match rt.pomo_mode.as_str() {
        "Short" => state.settings.pomodoro_short_min,
        "Long" => state.settings.pomodoro_long_min,
        _ => state.settings.pomodoro_work_min,
    };
    let next_sec = mins.max(1) * 60;
    if rt.pomo_total_sec != next_sec {
        rt.pomo_total_sec = next_sec;
        rt.pomo_remaining_sec = next_sec;
    }
}

pub(crate) fn parse_todo_time_range(label: &str) -> Option<(i32, Option<i32>)> {
    let parse_hhmm = |s: &str| -> Option<i32> {
        let mut parts = s.trim().split(':');
        let h: i32 = parts.next()?.parse().ok()?;
        let m: i32 = parts.next()?.parse().ok()?;
        if parts.next().is_none() && (0..=23).contains(&h) && (0..=59).contains(&m) {
            Some(h * 60 + m)
        } else {
            None
        }
    };
    if let Some((a, b)) = label.split_once('-') {
        let start = parse_hhmm(a)?;
        let end = parse_hhmm(b)?;
        Some((start, Some(end)))
    } else {
        let start = parse_hhmm(label)?;
        Some((start, None))
    }
}

fn check_water_and_prayer_reminders(ctx: &mut AppCtx) {
    let now = LocalDateTime::now();
    let date_key = now.format_iso_date();
    let now_min = now.minutes_of_day();

    if ctx.state.settings.todo_notify_start || ctx.state.settings.todo_notify_end {
        let snooze = ctx.state.settings.todo_snooze_min.max(1) as i32;
        for (idx, todo) in ctx.state.todos.clone().into_iter().enumerate() {
            if todo.is_done {
                continue;
            }
            if let Some((start_min, end_opt)) = parse_todo_time_range(&todo.time_label) {
                if ctx.state.settings.todo_notify_start && now_min == start_min {
                    let k = format!("{date_key}:s:{}:{}", todo.title, start_min);
                    if ctx.last_todo_alert_keys.insert(k) {
                        services::play_reminder_chime(ctx.state.settings.reminder_sounds);
                        show_popup_card(
                            ctx,
                            PopupCardState::TodoReminder {
                                idx,
                                title: todo.title.clone(),
                                subtitle: format!("Starts {}", todo.time_label),
                            },
                            8000,
                        );
                    }
                }
                if ctx.state.settings.todo_notify_end {
                    if let Some(end_min) = end_opt {
                        if now_min == end_min {
                            let k = format!("{date_key}:e:{}:{}", todo.title, end_min);
                            if ctx.last_todo_alert_keys.insert(k) {
                                services::play_reminder_chime(ctx.state.settings.reminder_sounds);
                                show_popup_card(
                                    ctx,
                                    PopupCardState::TodoReminder {
                                        idx,
                                        title: todo.title.clone(),
                                        subtitle: format!("Ends now · {}m snooze", snooze),
                                    },
                                    8000,
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    if ctx.state.settings.water_reminder_enabled && ctx.state.settings.water_reminder_min > 0 {
        let in_window = (now.hour as u8) >= ctx.state.settings.water_active_from_hour
            && (now.hour as u8) <= ctx.state.settings.water_active_until_hour;
        let interval_sec = ctx.state.settings.water_reminder_min as u64 * 60;
        if in_window
            && ctx.state.settings.water_consumed_ml < ctx.state.settings.water_goal_ml()
            && ctx.last_water_reminder.elapsed().as_secs() >= interval_sec
        {
            ctx.last_water_reminder = Instant::now();
            services::play_reminder_chime(ctx.state.settings.reminder_sounds);
            let sip = ctx.state.settings.water_drink_ml.clamp(50, 500);
            let card = if ctx.state.settings.water_in_bottle_ml < sip {
                PopupCardState::WaterRefill
            } else {
                PopupCardState::WaterDrink { next_ml: sip }
            };
            show_popup_card(ctx, card, 8000);
        }
    }

    let sched = services::compute_prayer_times_shifted(
        ctx.state.settings.prayer_lat,
        ctx.state.settings.prayer_lon,
        &ctx.state.settings.prayer_method,
        ctx.state.settings.prayer_shifts,
    );
    for p in &sched {
        let key = format!("{date_key}:{}", p.name);
        if ctx.state.settings.prayer_alert_10m_before
            && now_min + 10 == p.minutes
            && ctx.last_prayer_early_key != key
        {
            ctx.last_prayer_early_key = key.clone();
            services::play_reminder_chime(ctx.state.settings.reminder_sounds);
            show_hud_pill(ctx, format!("{} in 10 min ({})", p.name, p.hhmm()));
        }
        if ctx.state.settings.prayer_alert_at_time
            && now_min == p.minutes
            && ctx.last_prayer_trigger_key != key
        {
            ctx.last_prayer_trigger_key = key;
            services::play_reminder_chime(ctx.state.settings.reminder_sounds);
            if ctx.state.settings.prayer_pause_media && ctx.rt.is_playing {
                ctx.rt.is_playing = false;
                services::send_media_pause();
                sync_compact_kind_animated(ctx);
                sync_lyrics_timer(ctx);
            }
            show_hud_pill(ctx, format!("{} time ({})", p.name, p.hhmm()));
        }
    }
}

fn prepare_scrub_neighbor(ctx: &mut AppCtx, dir: i32) {
    if ctx.scrub_neighbor_dir == dir {
        return;
    }
    ctx.scrub_neighbor_dir = dir;
    let pages = &ctx.state.settings.enabled_pages;
    let cur_idx = pages.iter().position(|p| p.eq_ignore_ascii_case(&ctx.rt.active_page)).unwrap_or(0);
    let target_idx = if dir > 0 {
        if cur_idx + 1 < pages.len() { Some(cur_idx + 1) } else { None }
    } else if cur_idx > 0 {
        Some(cur_idx - 1)
    } else {
        None
    };

    if let Some(ni) = target_idx {
        ctx.scrub_has_neighbor = true;
        let next_page = pages[ni].clone();
        let next_exp = compute_expanded_kind_for(&ctx.state, &ctx.rt, &next_page);
        let exp_g = expanded_geom(next_exp);
        let ox = (PAGE_SURF_W - exp_g.w) * 0.5;
        let eff = ctx.comp.effective_scale();
        let _ = ctx.gfx.draw_to_surface(&ctx.comp.page_b_surface, eff, |canvas| {
            let _ = draw_expanded_surface_at(canvas, &ctx.state, &ctx.rt, &next_page, ox, exp_g.w, exp_g.h, false);
        });
    } else {
        ctx.scrub_has_neighbor = false;
    }
}

fn handle_horizontal_scrub_delta(ctx: &mut AppCtx, delta: f32) {
    if !ctx.sm.is_expanded() || ctx.state.settings.enabled_pages.len() <= 1 || delta.abs() < 0.5 {
        return;
    }
    let pages_len = ctx.state.settings.enabled_pages.len();
    let cur_idx = ctx
        .state
        .settings
        .enabled_pages
        .iter()
        .position(|p| p.eq_ignore_ascii_case(&ctx.rt.active_page))
        .unwrap_or(0);
    let at_first = cur_idx == 0;
    let at_last = cur_idx + 1 >= pages_len;

    let next_off_est = ctx.sm.scrub_offset + delta / 280.0;
    let dir = if next_off_est >= 0.0 { 1 } else { -1 };
    prepare_scrub_neighbor(ctx, dir);

    let from_geom = expanded_geom(ctx.sm.expanded_kind);
    let to_geom = if (dir < 0 && !at_first) || (dir > 0 && !at_last) {
        let ni = if dir > 0 { cur_idx + 1 } else { cur_idx - 1 };
        let next_page = &ctx.state.settings.enabled_pages[ni];
        expanded_geom(compute_expanded_kind_for(&ctx.state, &ctx.rt, next_page))
    } else {
        from_geom
    };

    if !ctx.region_in_motion {
        ctx.region_in_motion = true;
        update_union_hit_region(ctx);
    }
    ctx.sm.apply_trackpad_delta(delta, at_first, at_last, from_geom, to_geom);
    apply_compositor_frame(ctx);
    unsafe {
        SetTimer(ctx.hwnd, TIMER_SCRUB_SNAP, 110, None);
    }
}

unsafe extern "system" fn notch_wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => {
            let focusable = APP
                .with(|c| c.try_borrow().ok().and_then(|b| b.as_ref().map(|x| x.keyboard_focused)).unwrap_or(false));
            if !focusable {
                return LRESULT(MA_NOACTIVATE as isize);
            }
        }
        WM_SETCURSOR => {
            if (lparam.0 & 0xFFFF) as u32 == 1 {
                let want_hand = APP.with(|c| {
                    c.try_borrow()
                        .ok()
                        .and_then(|b| b.as_ref().map(|ctx| !ctx.sm.is_expanded() || ctx.hovered_hit_idx.is_some()))
                        .unwrap_or(false)
                });
                let cursor_id = if want_hand { IDC_HAND } else { IDC_ARROW };
                if let Ok(cur) = LoadCursorW(None, cursor_id) {
                    let _ = SetCursor(cur);
                    return LRESULT(1);
                }
            }
        }
        WM_DISPLAYCHANGE => {
            APP.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(ref mut ctx) = *b {
                        sync_display_and_refresh(ctx);
                        sync_dirty_surfaces(ctx);
                        apply_compositor_frame(ctx);
                        update_settled_hit_region(ctx);
                    }
                }
            });
            return LRESULT(0);
        }
        WM_SETTINGCHANGE => {
            APP.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(ref mut ctx) = *b {
                        let reduced = !system_animations_enabled();
                        if reduced != ctx.reduced_motion {
                            ctx.reduced_motion = reduced;
                            if reduced && !ctx.sm.is_settled() {
                                resolve_reduced_motion(ctx);
                            }
                        }
                    }
                }
            });
            return LRESULT(0);
        }
        WM_DPICHANGED => {
            let new_dpi = (wparam.0 & 0xFFFF) as u32;
            let new_scale = (new_dpi.max(96) as f32) / 96.0;
            APP.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(ref mut ctx) = *b {
                        let sz = ctx.state.settings.scale_multiplier_for_monitor(ctx.monitor.width(), new_scale);
                        ctx.monitor.dpi_scale = new_scale;
                        ctx.dpi_scale = new_scale;
                        ctx.size_scale = sz;
                        ctx.hovered_hit_idx = None;
                        ctx.rt.hover_x = -100.0;
                        ctx.rt.hover_y = -100.0;
                        ctx.sm.set_size_scale_target(sz);
                        if ctx.reduced_motion {
                            ctx.sm.scale_spring.pos = sz;
                            ctx.sm.scale_spring.vel = 0.0;
                        }
                        let _ = position_fixed_window(hwnd, ctx.monitor, new_scale, sz);
                        let _ = ctx.comp.update_dpi_and_scale(&ctx.gfx, new_scale, sz);
                        ctx.compact_dirty = true;
                        ctx.page_dirty = true;
                        ctx.blur_dirty = true;
                        sync_dirty_surfaces(ctx);
                        apply_compositor_frame(ctx);
                        update_settled_hit_region(ctx);
                    }
                }
            });
            return LRESULT(0);
        }
        WM_FG_CHANGED => {
            let mut focus_drop = false;
            APP.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(ref mut ctx) = *b {
                        if ctx.state.settings.auto_hide_fullscreen {
                            let fs = is_fullscreen_active(hwnd, ctx.monitor);
                            if fs && !ctx.sm.fullscreen_hidden {
                                ctx.sm.fullscreen_hidden = true;
                                if ctx.reduced_motion {
                                    ctx.comp.set_root_opacity_immediate(0.0);
                                } else {
                                    ctx.comp.animate_root_opacity(0.0);
                                }
                                set_empty_hit_region(hwnd);
                            } else if !fs && ctx.sm.fullscreen_hidden {
                                ctx.sm.fullscreen_hidden = false;
                                ensure_topmost(hwnd);
                                if ctx.reduced_motion {
                                    ctx.comp.set_root_opacity_immediate(1.0);
                                } else {
                                    ctx.comp.animate_root_opacity(1.0);
                                }
                                update_settled_hit_region(ctx);
                            } else if !fs {
                                ensure_topmost(hwnd);
                            }
                        } else {
                            ensure_topmost(hwnd);
                        }
                        if ctx.keyboard_focused {
                            let fg = windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow();
                            if fg != hwnd {
                                ctx.keyboard_focused = false;
                                if ctx.rt.tools_focused || ctx.rt.note_focus != 0 {
                                    ctx.rt.tools_focused = false;
                                    ctx.rt.note_focus = 0;
                                    ctx.page_dirty = true;
                                    sync_dirty_surfaces(ctx);
                                    maybe_arm_collapse_timer(ctx);
                                }
                                focus_drop = true;
                            }
                        }
                    }
                }
            });
            if focus_drop {
                set_notch_keyboard_focusable(hwnd, false);
            }
            return LRESULT(0);
        }
        WM_TIMER => {
            let id = wparam.0;
            if id == TIMER_MINUTE {
                schedule_minute_timer(hwnd);
                APP.with(|cell| {
                    if let Ok(mut b) = cell.try_borrow_mut() {
                        if let Some(ref mut ctx) = *b {
                            check_water_and_prayer_reminders(ctx);
                            if ctx.state.settings.wants_live_ihsg() {
                                services::refresh_ihsg_bg(Some(ctx.hwnd.0 as isize), WM_IHSG_UPDATED);
                            }
                            ctx.compact_dirty = true;
                            ctx.page_dirty = true;
                            sync_dirty_surfaces(ctx);
                        }
                    }
                });
            } else if id == TIMER_POMO_SEC {
                APP.with(|cell| {
                    if let Ok(mut b) = cell.try_borrow_mut() {
                        if let Some(ref mut ctx) = *b {
                            if ctx.rt.pomo_running {
                                if ctx.rt.pomo_remaining_sec > 0 {
                                    ctx.rt.pomo_remaining_sec -= 1;
                                }
                                if ctx.rt.pomo_remaining_sec == 0 {
                                    ctx.rt.pomo_running = false;
                                    let _ = KillTimer(hwnd, TIMER_POMO_SEC);
                                    services::play_reminder_chime(ctx.state.settings.reminder_sounds);
                                    if ctx.rt.pomo_mode == "Work" {
                                        ctx.state.completed_pomodoros_today += 1;
                                        ctx.state.record_focus_minutes(ctx.state.settings.pomodoro_work_min);
                                        save_state(&ctx.state);
                                        let next_mode = if ctx.rt.pomo_round >= 4 { "Long" } else { "Short" };
                                        let next_mins = if next_mode == "Long" {
                                            ctx.state.settings.pomodoro_long_min
                                        } else {
                                            ctx.state.settings.pomodoro_short_min
                                        };
                                        ctx.rt.pomo_mode = next_mode.into();
                                        ctx.rt.pomo_total_sec = next_mins.max(1) * 60;
                                        ctx.rt.pomo_remaining_sec = ctx.rt.pomo_total_sec;
                                        show_popup_card(
                                            ctx,
                                            PopupCardState::PomodoroTransition {
                                                title: format!("Round {} complete", ctx.rt.pomo_round),
                                                subtitle: if next_mode == "Long" {
                                                    format!("Time for a {}m long break", next_mins)
                                                } else {
                                                    format!("Take a {}m short break", next_mins)
                                                },
                                            },
                                            6500,
                                        );
                                    } else {
                                        ctx.rt.pomo_round = if ctx.rt.pomo_mode == "Long" { 1 } else { (ctx.rt.pomo_round % 4) + 1 };
                                        ctx.rt.pomo_mode = "Work".into();
                                        ctx.rt.pomo_total_sec = ctx.state.settings.pomodoro_work_min.max(1) * 60;
                                        ctx.rt.pomo_remaining_sec = ctx.rt.pomo_total_sec;
                                        show_popup_card(
                                            ctx,
                                            PopupCardState::PomodoroTransition {
                                                title: "Break finished".into(),
                                                subtitle: format!("Ready for round {} of 4", ctx.rt.pomo_round),
                                            },
                                            6500,
                                        );
                                    }
                                }
                                ctx.page_dirty = true;
                                sync_dirty_surfaces(ctx);
                            }
                        }
                    }
                });
            } else if id == TIMER_COLLAPSE {
                let _ = KillTimer(hwnd, TIMER_COLLAPSE);
                let mut drop_focus = false;
                APP.with(|cell| {
                    if let Ok(mut b) = cell.try_borrow_mut() {
                        if let Some(ref mut ctx) = *b {
                            if !ctx.mouse_tracked && can_auto_collapse(collapse_ownership(ctx)) {
                                ctx.hovered_hit_idx = None;
                                ctx.sm.collapse();
                                sync_compact_kind_animated(ctx);
                                sync_lyrics_timer(ctx);
                                ctx.compact_dirty = true;
                                sync_dirty_surfaces(ctx);
                                start_animation(ctx);
                                if ctx.keyboard_focused {
                                    ctx.keyboard_focused = false;
                                    drop_focus = true;
                                }
                            }
                        }
                    }
                });
                if drop_focus {
                    set_notch_keyboard_focusable(hwnd, false);
                }
            } else if id == TIMER_HUD_HIDE {
                let _ = KillTimer(hwnd, TIMER_HUD_HIDE);
                APP.with(|cell| {
                    if let Ok(mut b) = cell.try_borrow_mut() {
                        if let Some(ref mut ctx) = *b {
                            ctx.rt.hud_message = None;
                            ctx.rt.popup_card = None;
                            sync_compact_kind_animated(ctx);
                            ctx.compact_dirty = true;
                            sync_dirty_surfaces(ctx);
                            apply_compositor_frame(ctx);
                        }
                    }
                });
            } else if id == TIMER_SCRUB_SNAP {
                let _ = KillTimer(hwnd, TIMER_SCRUB_SNAP);
                APP.with(|cell| {
                    if let Ok(mut b) = cell.try_borrow_mut() {
                        if let Some(ref mut ctx) = *b {
                            let pages = &ctx.state.settings.enabled_pages;
                            let cur_idx = pages.iter().position(|p| p.eq_ignore_ascii_case(&ctx.rt.active_page)).unwrap_or(0);
                            let at_first = cur_idx == 0;
                            let at_last = cur_idx + 1 >= pages.len();
                            if let Some(dir) = ctx.sm.finish_trackpad_scrub(at_first, at_last) {
                                let ni = if dir > 0 { (cur_idx + 1).min(pages.len() - 1) } else { cur_idx.saturating_sub(1) };
                                let new_page = pages[ni].clone();
                                ctx.rt.active_page = new_page.clone();
                                ctx.rt.todo_adding = false;
                                ctx.rt.todo_editing = false;
                                ctx.rt.todo_show_calendar = false;
                                ctx.rt.todo_show_notes = false;
                                ctx.rt.note_focus = 0;
                                let new_exp = compute_expanded_kind(&ctx.state, &ctx.rt);
                                ctx.sm.morph_expanded(new_exp, false);
                                let exp_g = expanded_geom(new_exp);
                                let ox = (PAGE_SURF_W - exp_g.w) * 0.5;
                                let eff = ctx.comp.effective_scale();
                                if let Ok(hits) = ctx.gfx.draw_to_surface(&ctx.comp.page_b_surface, eff, |canvas| {
                                    draw_expanded_surface_at(canvas, &ctx.state, &ctx.rt, &new_page, ox, exp_g.w, exp_g.h, false)
                                }) {
                                    ctx.hits = hits;
                                }
                                sync_lyrics_timer(ctx);
                            }
                            ctx.scrub_neighbor_dir = 0;
                            start_animation(ctx);
                        }
                    }
                });
            } else if id == TIMER_MEDIA_POLL {
                APP.with(|cell| {
                    if let Ok(mut b) = cell.try_borrow_mut() {
                        if let Some(ref mut ctx) = *b {
                            let mut dirty = false;
                            if ctx.state.settings.hud_brightness && (ctx.sm.is_expanded() || ctx.last_activity.elapsed().as_secs() < 12) {
                                if let Some(br) = services::get_display_brightness_pct() {
                                    if ctx.last_brightness_pct.is_some_and(|prev| (prev as i32 - br as i32).abs() >= 2) {
                                        show_hud_kind(ctx, HudKind::Brightness { pct: br });
                                    }
                                    ctx.last_brightness_pct = Some(br);
                                }
                            }
                            if ctx.sm.is_expanded()
                                && ctx.rt.active_page == "Music"
                                && ctx.rt.is_playing
                                && ctx.dragging_scrub.is_none()
                            {
                                dirty = true;
                            }
                            if dirty {
                                if !ctx.sm.is_expanded() {
                                    ctx.compact_dirty = true;
                                }
                                ctx.page_dirty = true;
                                sync_dirty_surfaces(ctx);
                            }
                        }
                    }
                });
            } else if id == TIMER_IDLE_TRIM {
                APP.with(|cell| {
                    if let Ok(mut b) = cell.try_borrow_mut() {
                        if let Some(ref mut ctx) = *b {
                            if !ctx.idle_trimmed
                                && !ctx.sm.is_expanded()
                                && !ctx.clock.running()
                                && !ctx.rt.is_playing
                                && ctx.rt.hud_message.is_none()
                                && ctx.last_activity.elapsed().as_secs() >= 30
                            {
                                ctx.comp.trim_resources(&ctx.gfx);
                                ctx.idle_trimmed = true;
                            }
                        }
                    }
                });
            } else if id == TIMER_INPUT_LANG_CHECK {
                let _ = KillTimer(hwnd, TIMER_INPUT_LANG_CHECK);
                APP.with(|cell| {
                    if let Ok(mut b) = cell.try_borrow_mut() {
                        if let Some(ref mut ctx) = *b {
                            if ctx.state.settings.hud_input_lang {
                                let lang = services::get_foreground_input_lang();
                                if lang != ctx.last_input_lang {
                                    ctx.last_input_lang = lang.clone();
                                    show_hud_kind(
                                        ctx,
                                        HudKind::Toggle {
                                            icon: icons::GLOBE,
                                            label: format!("Input · {lang}"),
                                            on: true,
                                        },
                                    );
                                }
                            }
                        }
                    }
                });
            } else if id == TIMER_TRANSLATE_DEBOUNCE {
                let _ = KillTimer(hwnd, TIMER_TRANSLATE_DEBOUNCE);
                APP.with(|cell| {
                    if let Ok(mut b) = cell.try_borrow_mut() {
                        if let Some(ref mut ctx) = *b {
                            if ctx.rt.active_page == "Tools" && ctx.rt.ask_translate_mode {
                                trigger_translate_bg(ctx);
                            }
                        }
                    }
                });
            } else if id == TIMER_LYRICS_TICK {
                APP.with(|cell| {
                    if let Ok(mut b) = cell.try_borrow_mut() {
                        if let Some(ref mut ctx) = *b {
                            if ctx.rt.is_playing && !ctx.rt.lyrics.is_empty() {
                                let pos = ctx.rt.estimated_track_pos_sec();
                                let idx = services::active_lyric_index(
                                    &ctx.rt.lyrics,
                                    pos,
                                    ctx.state.settings.lyrics_lead_sec,
                                );
                                if idx != ctx.rt.lyric_index {
                                    let dir = if idx > ctx.rt.lyric_index { 1.0 } else { -1.0 };
                                    ctx.rt.lyric_index = idx;
                                    ctx.sm.trigger_lyric_transition(dir);
                                    ctx.compact_dirty = true;
                                    ctx.page_dirty = true;
                                    if !ctx.sm.is_expanded() && ctx.sm.compact_kind == CompactKind::Lyrics {
                                        sync_compact_kind_animated(ctx);
                                    }
                                    if ctx.sm.is_expanded() && ctx.rt.active_page == "Music" && ctx.rt.show_lyrics_inline {
                                        start_animation(ctx);
                                    } else {
                                        sync_dirty_surfaces(ctx);
                                    }
                                }
                            }
                        }
                    }
                });
            } else if id == TIMER_HOVER_OPEN {
                let _ = KillTimer(hwnd, TIMER_HOVER_OPEN);
                APP.with(|cell| {
                    if let Ok(mut b) = cell.try_borrow_mut() {
                        if let Some(ref mut ctx) = *b {
                            ctx.hover_open_armed = false;
                            if should_trigger_hover_open(
                                ctx.mouse_tracked,
                                ctx.sm.is_expanded(),
                                ctx.rt.popup_card.is_some(),
                                ctx.state.settings.open_trigger == "Hover",
                            ) {
                                let exp = compute_expanded_kind(&ctx.state, &ctx.rt);
                                ctx.sm.expand(exp);
                                ctx.page_dirty = true;
                                ctx.blur_dirty = true;
                                sync_dirty_surfaces(ctx);
                                sync_lyrics_timer(ctx);
                                start_animation(ctx);
                            }
                        }
                    }
                });
            }
            return LRESULT(0);
        }
        WM_MOUSEMOVE => {
            let px = (lparam.0 & 0xFFFF) as i16 as f32;
            let py = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            let mut drag_out_path: Option<String> = None;
            let mut need_release = false;
            APP.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(ref mut ctx) = *b {
                        let _ = KillTimer(hwnd, TIMER_COLLAPSE);
                        let (lx, ly) = window_px_to_page_dip(ctx, px, py);
                        ctx.rt.hover_x = lx;
                        ctx.rt.hover_y = ly;

                        if let Some((idx, sx, sy)) = ctx.pending_shelf_drag {
                            if (px - sx).hypot(py - sy) > 5.0 {
                                ctx.pending_shelf_drag = None;
                                need_release = true;
                                drag_out_path = ctx.state.shelf.get(idx).map(|s| s.full_path.clone());
                                return;
                            }
                        }

                        if let Some((bar_x, bar_w)) = ctx.dragging_volume {
                            let ratio = ((lx - bar_x) / bar_w.max(1.0)).clamp(0.0, 1.0);
                            let pct = (ratio * 100.0).round() as i32;
                            if pct != ctx.rt.volume_pct {
                                ctx.rt.volume_pct = pct;
                                ctx.rt.muted = pct == 0;
                                services::set_master_volume(pct);
                                ctx.page_dirty = true;
                                sync_dirty_surfaces(ctx);
                            }
                            return;
                        }

                        if let Some((bar_x, bar_w)) = ctx.dragging_scrub {
                            let ratio = ((lx - bar_x) / bar_w.max(1.0)).clamp(0.0, 1.0);
                            ctx.rt.scrub_preview_ratio = Some(ratio);
                            ctx.page_dirty = true;
                            sync_dirty_surfaces(ctx);
                            return;
                        }

                        let exp_h = expanded_geom(ctx.sm.expanded_kind).h;
                        let nav_w = (ctx.state.settings.enabled_pages.len() as f32 * 27.0 + 42.0) * 0.5;
                        let dx_center = (lx - PAGE_SURF_W * 0.5).abs();
                        let new_dots_hov = if !ctx.sm.is_expanded() || !ctx.state.settings.show_page_icons_on_hover {
                            false
                        } else if ctx.rt.dots_hovered {
                            dx_center <= nav_w + 10.0
                                && ly >= exp_h - 26.0
                                && ly <= exp_h + notch::geometry::NAV_EXTRA_H + 6.0
                        } else {
                            dx_center <= nav_w
                                && ly >= exp_h - 18.0
                                && ly <= exp_h + notch::geometry::NAV_EXTRA_H
                        };
                        if new_dots_hov != ctx.rt.dots_hovered {
                            ctx.rt.dots_hovered = new_dots_hov;
                            ctx.sm.set_dots_hovered(new_dots_hov);
                            update_union_hit_region(ctx);
                            start_animation(ctx);
                        }

                        if !ctx.sm.is_expanded() && ctx.rt.popup_card.is_some() {
                            let _ = KillTimer(hwnd, TIMER_HUD_HIDE);
                            let (clx, cly) = window_px_to_compact_dip(ctx, px, py);
                            let new_cov = ctx.compact_hits.iter().position(|h| h.contains(clx, cly));
                            if new_cov != ctx.hovered_hit_idx {
                                ctx.hovered_hit_idx = new_cov;
                            }
                        }

                        if ctx.sm.is_expanded() {
                            let new_hov = if ctx.sm.open_spring.pos >= 0.995 && expanded_hits_interactive(&ctx.sm) {
                                ctx.hits.iter().position(|h| h.contains(lx, ly))
                            } else {
                                None
                            };
                            if new_hov != ctx.hovered_hit_idx {
                                let need_redraw = hit_has_hover_visual(&ctx.hits, ctx.hovered_hit_idx)
                                    || hit_has_hover_visual(&ctx.hits, new_hov);
                                ctx.hovered_hit_idx = new_hov;
                                if need_redraw {
                                    ctx.page_dirty = true;
                                    sync_dirty_surfaces(ctx);
                                }
                            }
                        }

                        if !ctx.sm.is_expanded()
                            && ctx.state.settings.open_trigger == "Hover"
                            && ctx.rt.popup_card.is_none()
                            && !ctx.hover_open_armed
                        {
                            ctx.hover_open_armed = true;
                            SetTimer(hwnd, TIMER_HOVER_OPEN, HOVER_OPEN_DELAY_MS, None);
                        }
                        if !ctx.mouse_tracked {
                            ctx.mouse_tracked = true;
                            let mut tme = TRACKMOUSEEVENT {
                                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                                dwFlags: TME_LEAVE,
                                hwndTrack: hwnd,
                                dwHoverTime: 0,
                            };
                            let _ = TrackMouseEvent(&mut tme);
                        }
                    }
                }
            });
            if need_release {
                let _ = ReleaseCapture();
            }
            if let Some(path) = drag_out_path {
                let _ = ole_dnd::start_file_drag_out(&path);
            }
            return LRESULT(0);
        }
        WM_MOUSELEAVE => {
            let _ = KillTimer(hwnd, TIMER_HOVER_OPEN);
            APP.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(ref mut ctx) = *b {
                        ctx.mouse_tracked = false;
                        ctx.hover_open_armed = false;
                        if ctx.dragging_volume.is_some() || ctx.dragging_scrub.is_some() {
                            return;
                        }
                        if ctx.rt.dots_hovered {
                            ctx.rt.dots_hovered = false;
                            ctx.sm.set_dots_hovered(false);
                            start_animation(ctx);
                        }
                        ctx.rt.hover_x = -100.0;
                        ctx.rt.hover_y = -100.0;
                        let prev_hov = ctx.hovered_hit_idx.take();
                        if hit_has_hover_visual(&ctx.hits, prev_hov) && ctx.sm.is_expanded() {
                            ctx.page_dirty = true;
                            sync_dirty_surfaces(ctx);
                        }
                        if !ctx.sm.is_expanded() && ctx.rt.popup_card.is_some() {
                            SetTimer(hwnd, TIMER_HUD_HIDE, 2600, None);
                        }
                        maybe_arm_collapse_timer(ctx);
                    }
                }
            });
            return LRESULT(0);
        }
        WM_LBUTTONDOWN => {
            let _ = KillTimer(hwnd, TIMER_HOVER_OPEN);
            let px = (lparam.0 & 0xFFFF) as i16 as f32;
            let py = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            let mut need_capture = false;
            let mut focus_change: Option<bool> = None;
            APP.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(ref mut ctx) = *b {
                        ctx.hover_open_armed = false;
                        if !ctx.sm.is_expanded() {
                            if ctx.rt.popup_card.is_some() {
                                let (clx, cly) = window_px_to_compact_dip(ctx, px, py);
                                if let Some(action) = ctx
                                    .compact_hits
                                    .iter()
                                    .find(|h| h.contains(clx, cly))
                                    .map(|h| h.action.clone())
                                {
                                    focus_change = handle_notch_action(ctx, action);
                                    return;
                                }
                            }
                            focus_change = handle_notch_action(ctx, NotchAction::ToggleExpand);
                            return;
                        }
                        if !expanded_hits_interactive(&ctx.sm) {
                            return;
                        }
                        let (lx, ly) = window_px_to_page_dip(ctx, px, py);
                        ctx.rt.hover_x = lx;
                        ctx.rt.hover_y = ly;
                        let act = ctx.hits.iter().find(|h| h.contains(lx, ly)).map(|h| h.action.clone());
                        if let Some(action) = act {
                            let had_owner = ctx.rt.todo_adding || ctx.rt.tools_focused || ctx.rt.note_focus != 0;
                            match action {
                                NotchAction::ShelfDragOut(idx) => {
                                    ctx.pending_shelf_drag = Some((idx, px, py));
                                    need_capture = true;
                                }
                                NotchAction::VolumeSlider { .. } | NotchAction::MediaScrub { .. } => {
                                    focus_change = handle_notch_action(ctx, action);
                                    need_capture = true;
                                }
                                other => {
                                    focus_change = handle_notch_action(ctx, other);
                                }
                            }
                            if had_owner && !ctx.rt.todo_adding && !ctx.rt.tools_focused && ctx.rt.note_focus == 0 {
                                maybe_arm_collapse_timer(ctx);
                            }
                        }
                    }
                }
            });
            if let Some(f) = focus_change {
                set_notch_keyboard_focusable(hwnd, f);
            }
            if need_capture {
                let _ = SetCapture(hwnd);
            }
            return LRESULT(0);
        }
        WM_LBUTTONUP | WM_CAPTURECHANGED => {
            let commit = msg == WM_LBUTTONUP;
            let mut need_release = false;
            let mut shelf_open_idx: Option<usize> = None;
            APP.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(ref mut ctx) = *b {
                        let was_vol = ctx.dragging_volume.take().is_some();
                        let was_scrub = ctx.dragging_scrub.take().is_some();
                        let was_shelf = ctx.pending_shelf_drag.take();
                        if commit && (was_vol || was_scrub || was_shelf.is_some()) {
                            need_release = true;
                        }
                        if was_scrub {
                            let had_preview = ctx.rt.scrub_preview_ratio.is_some();
                            if let Some(target_sec) = resolve_scrub_end(
                                commit,
                                &mut ctx.rt.scrub_preview_ratio,
                                ctx.rt.track_duration_sec,
                            ) {
                                ctx.rt.track_pos_sec = target_sec;
                                ctx.rt.track_pos_updated = Instant::now();
                                services::media_seek(target_sec);
                            }
                            if had_preview {
                                ctx.page_dirty = true;
                                sync_dirty_surfaces(ctx);
                            }
                        }
                        if commit {
                            if let Some((idx, _, _)) = was_shelf {
                                shelf_open_idx = Some(idx);
                            }
                        }
                        if was_vol || was_scrub || was_shelf.is_some() {
                            maybe_arm_collapse_timer(ctx);
                        }
                    }
                }
            });
            if need_release {
                let _ = ReleaseCapture();
            }
            if let Some(idx) = shelf_open_idx {
                APP.with(|cell| {
                    if let Ok(mut b) = cell.try_borrow_mut() {
                        if let Some(ref mut ctx) = *b {
                            let _ = handle_notch_action(ctx, NotchAction::ShelfOpen(idx));
                        }
                    }
                });
            }
            return LRESULT(0);
        }
        WM_MOUSEHWHEEL => {
            let delta = ((wparam.0 >> 16) as u16) as i16 as f32;
            APP.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(ref mut ctx) = *b {
                        handle_horizontal_scrub_delta(ctx, delta);
                    }
                }
            });
            return LRESULT(0);
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) as u16) as i16;
            let shift = (GetKeyState(0x10) as u16 & 0x8000) != 0;
            APP.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(ref mut ctx) = *b {
                        if shift {
                            handle_horizontal_scrub_delta(ctx, -(delta as f32));
                        } else if ctx.sm.is_expanded() && ctx.state.settings.enabled_pages.len() > 1 {
                            let pages = &ctx.state.settings.enabled_pages;
                            let idx = pages.iter().position(|p| p.eq_ignore_ascii_case(&ctx.rt.active_page)).unwrap_or(0);
                            let next = if delta < 0 {
                                (idx + 1).min(pages.len() - 1)
                            } else {
                                idx.saturating_sub(1)
                            };
                            if next != idx {
                                let target_page = pages[next].clone();
                                switch_page_animated(ctx, target_page);
                            }
                        }
                    }
                }
            });
            return LRESULT(0);
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u32;
            let ctrl = (GetKeyState(0x11) as u16 & 0x8000) != 0;
            let shift = (GetKeyState(0x10) as u16 & 0x8000) != 0;
            if vk == 0x1B {
                let mut focus_change: Option<bool> = None;
                APP.with(|cell| {
                    if let Ok(mut b) = cell.try_borrow_mut() {
                        if let Some(ref mut ctx) = *b {
                            if ctx.rt.active_page == "Todo" && ctx.rt.todo_adding {
                                focus_change = handle_notch_action(ctx, NotchAction::TodoCancelAdd);
                                maybe_arm_collapse_timer(ctx);
                            } else if ctx.rt.active_page == "Todo" && ctx.rt.todo_show_notes && ctx.rt.note_focus != 0 {
                                focus_change = handle_notch_action(ctx, NotchAction::NoteSave);
                                maybe_arm_collapse_timer(ctx);
                            } else if ctx.rt.active_page == "Tools" && ctx.rt.translate_picker.is_some() {
                                ctx.rt.translate_picker = None;
                                ctx.page_dirty = true;
                                sync_dirty_surfaces(ctx);
                            } else if ctx.sm.is_expanded() {
                                focus_change = handle_notch_action(ctx, NotchAction::ToggleExpand);
                            }
                        }
                    }
                });
                if let Some(f) = focus_change {
                    set_notch_keyboard_focusable(hwnd, f);
                }
                return LRESULT(0);
            } else if vk == 0x09 {
                let handled = APP.with(|cell| {
                    if let Ok(mut b) = cell.try_borrow_mut() {
                        if let Some(ref mut ctx) = *b {
                            if ctx.sm.is_expanded() && ctx.rt.active_page == "Tools" {
                                let _ = handle_notch_action(ctx, NotchAction::AskToggleMode);
                                return true;
                            } else if ctx.sm.is_expanded() && ctx.rt.active_page == "Todo" && ctx.rt.todo_show_notes && ctx.rt.note_focus != 0 {
                                ctx.rt.note_focus = if ctx.rt.note_focus == 1 { 2 } else { 1 };
                                ctx.page_dirty = true;
                                sync_dirty_surfaces(ctx);
                                return true;
                            }
                        }
                    }
                    false
                });
                if handled {
                    return LRESULT(0);
                }
            } else if ctrl && vk == 0x53 {
                // Ctrl+S saves active note to local state and Microsoft Notes
                let mut focus_change: Option<bool> = None;
                let mut handled = false;
                APP.with(|cell| {
                    if let Ok(mut b) = cell.try_borrow_mut() {
                        if let Some(ref mut ctx) = *b {
                            if ctx.sm.is_expanded() && ctx.rt.active_page == "Todo" && ctx.rt.todo_show_notes {
                                focus_change = handle_notch_action(ctx, NotchAction::NoteSave);
                                maybe_arm_collapse_timer(ctx);
                                handled = true;
                            }
                        }
                    }
                });
                if let Some(f) = focus_change {
                    set_notch_keyboard_focusable(hwnd, f);
                }
                if handled {
                    return LRESULT(0);
                }
            } else if ctrl && vk == 0x56 {
                let handled = APP.with(|cell| {
                    if let Ok(mut b) = cell.try_borrow_mut() {
                        if let Some(ref mut ctx) = *b {
                            if ctx.sm.is_expanded() && ctx.rt.active_page == "Todo" && ctx.rt.todo_show_notes && ctx.rt.note_focus != 0 {
                                if let Some(clip) = services::read_clipboard_text() {
                                    let clean = clip.replace('\r', "");
                                    if ctx.rt.note_focus == 1 {
                                        ctx.rt.note_draft_title.push_str(&clean.replace('\n', " "));
                                    } else {
                                        ctx.rt.note_draft_body.push_str(&clean);
                                    }
                                    ctx.rt.note_draft_dirty = true;
                                    ctx.page_dirty = true;
                                    sync_dirty_surfaces(ctx);
                                }
                                return true;
                            }
                        }
                    }
                    false
                });
                if handled {
                    return LRESULT(0);
                }
            } else if ctrl && vk == 0x5A {
                // Ctrl+Z undo / Ctrl+Shift+Z redo inside Tools
                let handled = APP.with(|cell| {
                    if let Ok(mut b) = cell.try_borrow_mut() {
                        if let Some(ref mut ctx) = *b {
                            if ctx.sm.is_expanded() && ctx.rt.active_page == "Tools" && ctx.rt.translate_picker.is_none() {
                                if shift {
                                    if let Some(next_s) = ctx.rt.translate_redo.pop() {
                                        ctx.rt.translate_undo.push(ctx.rt.tools_input.clone());
                                        ctx.rt.tools_input = next_s;
                                    }
                                } else if let Some(prev_s) = ctx.rt.translate_undo.pop() {
                                    ctx.rt.translate_redo.push(ctx.rt.tools_input.clone());
                                    ctx.rt.tools_input = prev_s;
                                }
                                ctx.page_dirty = true;
                                sync_dirty_surfaces(ctx);
                                return true;
                            }
                        }
                    }
                    false
                });
                if handled {
                    return LRESULT(0);
                }
            }
        }
        WM_CHAR => {
            if let Some(ch) = char::from_u32(wparam.0 as u32) {
                let shift = (GetKeyState(0x10) as u16 & 0x8000) != 0;
                let ctrl = (GetKeyState(0x11) as u16 & 0x8000) != 0;
                if ctrl || ch == '\t' || ch == '\x1A' {
                    return LRESULT(0);
                }
                let mut focus_change: Option<bool> = None;
                let mut submit_after_borrow = false;
                APP.with(|cell| {
                    if let Ok(mut b) = cell.try_borrow_mut() {
                        if let Some(ref mut ctx) = *b {
                            if !ctx.sm.is_expanded() {
                                return;
                            }
                            if ctx.rt.active_page == "Todo" && ctx.rt.todo_adding {
                                if ch == '\x08' {
                                    if ctx.rt.todo_time_focused { ctx.rt.todo_draft_time.pop(); } else { ctx.rt.todo_draft.pop(); }
                                } else if ch == '\x1B' {
                                    focus_change = handle_notch_action(ctx, NotchAction::TodoCancelAdd);
                                    maybe_arm_collapse_timer(ctx);
                                    return;
                                } else if ch == '\r' || ch == '\n' {
                                    focus_change = handle_notch_action(ctx, NotchAction::TodoAddQuick);
                                    if !ctx.rt.todo_adding {
                                        maybe_arm_collapse_timer(ctx);
                                    }
                                    return;
                                } else if !ch.is_control() {
                                    if ctx.rt.todo_time_focused {
                                        if ctx.rt.todo_draft_time.len() < 11 && (ch.is_ascii_digit() || ch == ':' || ch == '-') {
                                            ctx.rt.todo_draft_time.push(ch);
                                        }
                                    } else {
                                        ctx.rt.todo_draft.push(ch);
                                    }
                                }
                                ctx.page_dirty = true;
                                sync_dirty_surfaces(ctx);
                            } else if ctx.rt.active_page == "Todo" && ctx.rt.todo_show_notes && ctx.rt.note_focus != 0 {
                                if ch == '\x08' {
                                    if ctx.rt.note_focus == 1 { ctx.rt.note_draft_title.pop(); } else { ctx.rt.note_draft_body.pop(); }
                                    ctx.rt.note_draft_dirty = true;
                                } else if ch == '\x1B' {
                                    focus_change = handle_notch_action(ctx, NotchAction::NoteSave);
                                    maybe_arm_collapse_timer(ctx);
                                    return;
                                } else if ch == '\r' || ch == '\n' {
                                    if ctx.rt.note_focus == 1 {
                                        ctx.rt.note_focus = 2;
                                    } else {
                                        ctx.rt.note_draft_body.push('\n');
                                        ctx.rt.note_draft_dirty = true;
                                    }
                                } else if !ch.is_control() {
                                    if ctx.rt.note_focus == 1 {
                                        ctx.rt.note_draft_title.push(ch);
                                    } else {
                                        ctx.rt.note_draft_body.push(ch);
                                    }
                                    ctx.rt.note_draft_dirty = true;
                                }
                                ctx.page_dirty = true;
                                sync_dirty_surfaces(ctx);
                            } else if ctx.rt.active_page == "Tools" {
                                if ctx.rt.translate_picker.is_some() {
                                    if ch == '\x08' {
                                        ctx.rt.translate_search.pop();
                                    } else if !ch.is_control() {
                                        ctx.rt.translate_search.push(ch);
                                    }
                                    ctx.page_dirty = true;
                                    sync_dirty_surfaces(ctx);
                                    return;
                                }
                                if ch == '\x08' {
                                    push_tools_undo(&mut ctx.rt);
                                    ctx.rt.tools_input.pop();
                                } else if ch == '\r' || ch == '\n' {
                                    let _ = KillTimer(hwnd, TIMER_TRANSLATE_DEBOUNCE);
                                    if shift && (ctx.rt.ask_mode == 1 || ctx.rt.ask_translate_mode) {
                                        push_tools_undo(&mut ctx.rt);
                                        ctx.rt.tools_input.push('\n');
                                    } else {
                                        submit_after_borrow = true;
                                        return;
                                    }
                                } else if !ch.is_control() {
                                    push_tools_undo(&mut ctx.rt);
                                    ctx.rt.tools_input.push(ch);
                                }
                                if ctx.rt.ask_mode == 0 && !ctx.rt.ask_translate_mode {
                                    if let Some(res) = services::evaluate_smart_input(&ctx.rt.tools_input) {
                                        let _ = KillTimer(hwnd, TIMER_TRANSLATE_DEBOUNCE);
                                        ctx.rt.tools_result = res;
                                    } else if ctx.rt.tools_input.trim().is_empty() {
                                        let _ = KillTimer(hwnd, TIMER_TRANSLATE_DEBOUNCE);
                                        ctx.rt.tools_result = "Math, units, FX, translation, or Ask Intip...".into();
                                    } else {
                                        ctx.rt.tools_result = "Press Enter to ask Intip...".into();
                                    }
                                } else if ctx.rt.ask_mode == 1 && !ctx.rt.ask_translate_mode {
                                    let _ = KillTimer(hwnd, TIMER_TRANSLATE_DEBOUNCE);
                                    if ctx.rt.tools_input.trim().is_empty() {
                                        ctx.rt.tools_result.clear();
                                        ctx.rt.translate_provider.clear();
                                    }
                                } else if ctx.rt.tools_input.trim().is_empty() {
                                    let _ = KillTimer(hwnd, TIMER_TRANSLATE_DEBOUNCE);
                                    ctx.rt.tools_result.clear();
                                    ctx.rt.translate_provider.clear();
                                } else {
                                    SetTimer(hwnd, TIMER_TRANSLATE_DEBOUNCE, 420, None);
                                }
                                ctx.page_dirty = true;
                                sync_dirty_surfaces(ctx);
                            }
                        }
                    }
                });
                if submit_after_borrow {
                    APP.with(|cell| {
                        if let Ok(mut b) = cell.try_borrow_mut() {
                            if let Some(ref mut ctx) = *b {
                                submit_tools_query(ctx);
                            }
                        }
                    });
                }
                if let Some(f) = focus_change {
                    set_notch_keyboard_focusable(hwnd, f);
                }
            }
            return LRESULT(0);
        }
        WM_SHELF_DRAG_ENTER => {
            let _ = KillTimer(hwnd, TIMER_COLLAPSE);
            APP.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(ref mut ctx) = *b {
                        ctx.rt.shelf_page = 0;
                        ctx.rt.shelf_tab_clipboard = false;
                        ctx.rt.shelf_drag_over = true;
                        if ctx.sm.is_expanded() {
                            if ctx.rt.active_page == "Shelf" {
                                ctx.page_dirty = true;
                                sync_dirty_surfaces(ctx);
                            } else {
                                switch_page_animated(ctx, "Shelf".into());
                            }
                        } else {
                            ctx.rt.active_page = "Shelf".into();
                            ctx.sm.expand(ExpandedKind::Standard);
                            ctx.page_dirty = true;
                            ctx.blur_dirty = true;
                            sync_dirty_surfaces(ctx);
                            start_animation(ctx);
                        }
                    }
                }
            });
            return LRESULT(0);
        }
        msg if msg == ole_dnd::WM_SHELF_DRAG_LEAVE => {
            APP.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(ref mut ctx) = *b {
                        if ctx.rt.shelf_drag_over {
                            ctx.rt.shelf_drag_over = false;
                            ctx.page_dirty = true;
                            sync_dirty_surfaces(ctx);
                            maybe_arm_collapse_timer(ctx);
                        }
                    }
                }
            });
            return LRESULT(0);
        }
        WM_SHELF_DROPPED => {
            let added = ole_dnd::take_dropped_paths();
            APP.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(ref mut ctx) = *b {
                        ctx.rt.shelf_drag_over = false;
                        if !added.is_empty() {
                            for p in added {
                                if ctx.state.shelf.iter().any(|s| s.full_path.eq_ignore_ascii_case(&p)) {
                                    continue;
                                }
                                let size = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
                                let name = std::path::Path::new(&p)
                                    .file_name()
                                    .map(|n| n.to_string_lossy().to_string())
                                    .unwrap_or_else(|| p.clone());
                                ctx.state.shelf.insert(0, ShelfItem { full_path: p, file_name: name, size_bytes: size });
                            }
                            ctx.rt.shelf_page = 0;
                            ctx.rt.shelf_tab_clipboard = false;
                            save_state(&ctx.state);
                            if ctx.sm.is_expanded() {
                                if ctx.rt.active_page == "Shelf" {
                                    ctx.page_dirty = true;
                                    ctx.blur_dirty = true;
                                    sync_dirty_surfaces(ctx);
                                } else {
                                    switch_page_animated(ctx, "Shelf".into());
                                }
                            } else {
                                ctx.rt.active_page = "Shelf".into();
                                ctx.sm.expand(ExpandedKind::Standard);
                                ctx.page_dirty = true;
                                ctx.blur_dirty = true;
                                sync_dirty_surfaces(ctx);
                                start_animation(ctx);
                            }
                        } else {
                            ctx.page_dirty = true;
                            sync_dirty_surfaces(ctx);
                        }
                        maybe_arm_collapse_timer(ctx);
                    }
                }
            });
            return LRESULT(0);
        }
        WM_CLIPBOARDUPDATE => {
            let enabled = APP.with(|cell| cell.try_borrow().ok().and_then(|ctx| ctx.as_ref().map(|c| c.state.settings.clipboard_enabled)).unwrap_or(false));
            if services::should_ignore_clipboard() || !enabled {
                return LRESULT(0);
            }
            if let Some(txt) = services::read_clipboard_text() {
                let trimmed = txt.trim().to_string();
                if !trimmed.is_empty() {
                    APP.with(|cell| {
                        if let Ok(mut b) = cell.try_borrow_mut() {
                            if let Some(ref mut ctx) = *b {
                                let max_items = ctx.state.settings.max_clipboard_items.max(5);
                                let now_lbl = LocalDateTime::now().format_hhmm();
                                let is_pinned = ctx.state.clipboard_history.iter().any(|c| c.text == trimmed && c.is_pinned);
                                ctx.state.clipboard_history.retain(|c| c.text != trimmed);
                                ctx.state.clipboard_history.insert(0, ClipboardEntry { text: trimmed, time_label: now_lbl, is_pinned });
                                let mut pinned: Vec<_> = ctx.state.clipboard_history.iter().filter(|c| c.is_pinned).cloned().collect();
                                let unpinned: Vec<_> = ctx.state.clipboard_history.iter().filter(|c| !c.is_pinned).take(max_items).cloned().collect();
                                pinned.extend(unpinned);
                                ctx.state.clipboard_history = pinned;
                                save_state(&ctx.state);
                                if ctx.rt.active_page == "Shelf" && ctx.rt.shelf_tab_clipboard {
                                    ctx.page_dirty = true;
                                    sync_dirty_surfaces(ctx);
                                }
                            }
                        }
                    });
                }
            }
            return LRESULT(0);
        }
        WM_HOTKEY => {
            let id = wparam.0 as i32;
            let mut focus_change = None;
            APP.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(ref mut ctx) = *b {
                        if id == HOTKEY_TOOLS {
                            focus_change = handle_notch_action(ctx, NotchAction::OpenQuickTools);
                        } else if id == HOTKEY_OCR {
                            focus_change = handle_notch_action(ctx, NotchAction::LaunchOcr);
                        }
                    }
                }
            });
            if let Some(f) = focus_change {
                set_notch_keyboard_focusable(hwnd, f);
            }
            return LRESULT(0);
        }
        WM_OCR_DONE => {
            let txt = PENDING_OCR
                .get_or_init(|| Mutex::new(None))
                .lock()
                .ok()
                .and_then(|mut g| g.take())
                .or_else(services::read_clipboard_text);
            if let Some(t) = txt {
                APP.with(|cell| {
                    if let Ok(mut b) = cell.try_borrow_mut() {
                        if let Some(ref mut ctx) = *b {
                            ctx.rt.tools_result = t.chars().take(180).collect();
                            ctx.page_dirty = true;
                            sync_dirty_surfaces(ctx);
                            if !t.starts_with("Smart OCR cancelled") && !t.starts_with("Area captured:") {
                                let lines = t.lines().filter(|l| !l.trim().is_empty()).count().max(1);
                                show_popup_card(
                                    ctx,
                                    PopupCardState::OcrResult { lines, text: t },
                                    6500,
                                );
                            }
                        }
                    }
                });
            }
            return LRESULT(0);
        }
        WM_TRANSLATE_DONE => {
            if let Some((res, prov)) = PENDING_TRANSLATE.get_or_init(|| Mutex::new(None)).lock().ok().and_then(|mut g| g.take()) {
                APP.with(|cell| {
                    if let Ok(mut b) = cell.try_borrow_mut() {
                        if let Some(ref mut ctx) = *b {
                            ctx.rt.ask_loading = false;
                            ctx.rt.tools_result = res;
                            ctx.rt.translate_provider = prov;
                            ctx.page_dirty = true;
                            sync_dirty_surfaces(ctx);
                        }
                    }
                });
            }
            return LRESULT(0);
        }
        WM_GEMINI_DONE => {
            if let Some(res) = PENDING_GEMINI.get_or_init(|| Mutex::new(None)).lock().ok().and_then(|mut g| g.take()) {
                APP.with(|cell| {
                    if let Ok(mut b) = cell.try_borrow_mut() {
                        if let Some(ref mut ctx) = *b {
                            ctx.rt.ask_loading = false;
                            ctx.rt.ask_chat_history.push(("model".into(), res.clone()));
                            ctx.rt.tools_result = res;
                            ctx.page_dirty = true;
                            sync_dirty_surfaces(ctx);
                        }
                    }
                });
            }
            return LRESULT(0);
        }
        WM_NOTIF_POLLED => {
            if let Some((app, title, body)) = services::take_latest_notif_popup() {
                APP.with(|cell| {
                    if let Ok(mut b) = cell.try_borrow_mut() {
                        if let Some(ref mut ctx) = *b {
                            if ctx.state.settings.show_notifications {
                                let show_prev = ctx.state.settings.show_message_preview;
                                show_popup_card(
                                    ctx,
                                    PopupCardState::AppNotification {
                                        app,
                                        title,
                                        body,
                                        show_preview: show_prev,
                                    },
                                    4500,
                                );
                            }
                            if ctx.sm.is_expanded() && ctx.rt.active_page == "Today" {
                                ctx.page_dirty = true;
                                sync_dirty_surfaces(ctx);
                            }
                        }
                    }
                });
            }
            return LRESULT(0);
        }
        WM_HOOK_KEY => {
            let vk = wparam.0 as u32;
            APP.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(ref mut ctx) = *b {
                        match vk {
                            0x14 => {
                                if ctx.state.settings.hud_caps_lock {
                                    let caps = services::is_caps_lock_on();
                                    if caps != ctx.last_caps {
                                        ctx.last_caps = caps;
                                        show_hud_kind(
                                            ctx,
                                            HudKind::Toggle {
                                                icon: "\u{E756}",
                                                label: "Caps Lock".into(),
                                                on: caps,
                                            },
                                        );
                                    }
                                }
                            }
                            0x25 | 0x27 => {
                                if ctx.sm.is_expanded()
                                    && !ctx.rt.todo_adding
                                    && !ctx.rt.tools_focused
                                    && !ctx.keyboard_focused
                                    && ctx.state.settings.enabled_pages.len() > 1
                                {
                                    let pages = &ctx.state.settings.enabled_pages;
                                    let idx = pages.iter().position(|p| p.eq_ignore_ascii_case(&ctx.rt.active_page)).unwrap_or(0);
                                    let next = if vk == 0x27 {
                                        (idx + 1).min(pages.len() - 1)
                                    } else {
                                        idx.saturating_sub(1)
                                    };
                                    if next != idx {
                                        let target = pages[next].clone();
                                        switch_page_animated(ctx, target);
                                    }
                                }
                            }
                            0x20 | 0xA0 | 0xA1 | 0xA4 | 0x5B | 0x5C => {
                                if ctx.state.settings.hud_input_lang {
                                    SetTimer(hwnd, TIMER_INPUT_LANG_CHECK, 90, None);
                                }
                            }
                            _ => {}
                        }
                    }
                }
            });
            return LRESULT(0);
        }
        WM_AUDIO_EVENT => {
            let dev_changed = wparam.0 != 0;
            APP.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(ref mut ctx) = *b {
                        if ctx.dragging_volume.is_none() {
                            let (vol, muted) = services::cached_audio_volume();
                            let vol_changed = vol != ctx.rt.volume_pct || muted != ctx.rt.muted;
                            if vol_changed {
                                ctx.rt.volume_pct = vol;
                                ctx.rt.muted = muted;
                                ctx.compact_dirty = true;
                                ctx.page_dirty = true;
                                sync_dirty_surfaces(ctx);
                                if ctx.state.settings.hud_volume && !ctx.sm.is_expanded() {
                                    show_hud_kind(ctx, HudKind::Volume { pct: vol, muted });
                                }
                            }
                        }
                        if dev_changed && ctx.state.settings.popup_bluetooth {
                            if !handle_bt_headset_diff(ctx) {
                                if let Some(dev_id) = services::cached_audio_output_id() {
                                    if ctx.last_audio_device_id.as_ref().is_some_and(|prev| prev != &dev_id) {
                                        show_hud_kind(
                                            ctx,
                                            HudKind::Toggle {
                                                icon: icons::VOLUME,
                                                label: "Audio output switched".into(),
                                                on: true,
                                            },
                                        );
                                    }
                                    ctx.last_audio_device_id = Some(dev_id);
                                }
                            }
                        }
                    }
                }
            });
            return LRESULT(0);
        }
        WM_DEVICECHANGE => {
            if wparam.0 == DBT_DEVNODES_CHANGED_ID {
                APP.with(|cell| {
                    if let Ok(mut b) = cell.try_borrow_mut() {
                        if let Some(ref mut ctx) = *b {
                            if ctx.state.settings.popup_bluetooth {
                                let _ = handle_bt_headset_diff(ctx);
                            }
                        }
                    }
                });
            }
            return LRESULT(0);
        }
        WM_POWERBROADCAST => {
            if wparam.0 == PBT_POWERSETTINGCHANGE_ID {
                if let Some(ev) = parse_power_setting_change(lparam.0) {
                    APP.with(|cell| {
                        if let Ok(mut b) = cell.try_borrow_mut() {
                            if let Some(ref mut ctx) = *b {
                                if ctx.state.settings.popup_battery {
                                    let (pct, charging, has_bat) = services::get_battery_status();
                                    if has_bat {
                                        match ev {
                                            PowerSettingEvent::AcLineChanged(ac_on) => {
                                                if ac_on != ctx.last_ac_charging {
                                                    ctx.last_ac_charging = ac_on;
                                                    if !ac_on {
                                                        ctx.last_charged_full_notified = false;
                                                    } else {
                                                        ctx.last_low_battery_warned = false;
                                                        ctx.last_critical_battery_warned = false;
                                                    }
                                                    show_hud_kind(
                                                        ctx,
                                                        HudKind::Toggle {
                                                            icon: icons::LIGHTNING,
                                                            label: if ac_on {
                                                                format!("Charger connected · {pct}%")
                                                            } else {
                                                                format!("Charger unplugged · {pct}%")
                                                            },
                                                            on: ac_on,
                                                        },
                                                    );
                                                }
                                            }
                                            PowerSettingEvent::BatteryPercent(p) => {
                                                if !charging && p <= 10 && !ctx.last_critical_battery_warned {
                                                    ctx.last_critical_battery_warned = true;
                                                    ctx.last_low_battery_warned = true;
                                                    show_hud_pill(ctx, format!("Battery critical ({p}%) · Plug in now"));
                                                } else if !charging && p <= 20 && !ctx.last_low_battery_warned {
                                                    ctx.last_low_battery_warned = true;
                                                    show_hud_pill(ctx, format!("Low battery ({p}%) · Plug in soon"));
                                                } else if charging && p >= 100 && !ctx.last_charged_full_notified {
                                                    ctx.last_charged_full_notified = true;
                                                    show_hud_pill(ctx, "100% · You can unplug");
                                                } else if p > 25 {
                                                    ctx.last_low_battery_warned = false;
                                                    ctx.last_critical_battery_warned = false;
                                                }
                                            }
                                        }
                                    }
                                    ctx.compact_dirty = true;
                                    sync_dirty_surfaces(ctx);
                                }
                            }
                        }
                    });
                }
            }
            return LRESULT(1);
        }
        WM_NET_CHANGED => {
            APP.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(ref mut ctx) = *b {
                        if ctx.state.settings.popup_wifi {
                            let wifi_ok = services::is_internet_connected();
                            if wifi_ok != ctx.last_wifi_ok {
                                ctx.last_wifi_ok = wifi_ok;
                                show_hud_kind(
                                    ctx,
                                    HudKind::Toggle {
                                        icon: icons::WIFI,
                                        label: "Wi-Fi".into(),
                                        on: wifi_ok,
                                    },
                                );
                            }
                        }
                    }
                }
            });
            return LRESULT(0);
        }
        WM_MEDIA_UPDATED => {
            let sess = services::cached_media_session();
            APP.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(ref mut ctx) = *b {
                        if !sess.found {
                            if ctx.rt.has_media_session {
                                ctx.rt.has_media_session = false;
                                ctx.rt.is_playing = false;
                                ctx.rt.track_title = "Not Playing".into();
                                ctx.rt.track_artist = "Play audio in any app".into();
                                ctx.rt.track_source.clear();
                                ctx.rt.track_pos_sec = 0.0;
                                ctx.rt.track_duration_sec = 0.0;
                                ctx.rt.album_art_bgra = None;
                                ctx.rt.album_dominant_rgb = None;
                                ctx.rt.lyrics.clear();
                                ctx.rt.last_lyrics_key.clear();
                                ctx.rt.lyrics_state = services::LyricsState::Idle;
                                sync_compact_kind_animated(ctx);
                                sync_lyrics_timer(ctx);
                                ctx.compact_dirty = true;
                                ctx.page_dirty = true;
                                sync_dirty_surfaces(ctx);
                                apply_compositor_frame(ctx);
                            }
                            return;
                        }
                        let track_changed = sess.title != ctx.rt.track_title || sess.artist != ctx.rt.track_artist;
                        let play_changed = sess.is_playing != ctx.rt.is_playing;
                        ctx.rt.has_media_session = true;
                        ctx.rt.track_title = sess.title.clone();
                        ctx.rt.track_artist = sess.artist.clone();
                        ctx.rt.track_source = sess.source.clone();
                        ctx.rt.is_playing = sess.is_playing;
                        if ctx.dragging_scrub.is_none() {
                            ctx.rt.track_pos_sec = sess.position_sec;
                            ctx.rt.track_pos_updated = Instant::now();
                        }
                        ctx.rt.track_duration_sec = sess.duration_sec;
                        if track_changed || ctx.rt.album_art_bgra.is_none() {
                            ctx.rt.album_art_bgra = sess.thumbnail_bgra.clone();
                            ctx.rt.album_dominant_rgb = sess.dominant_rgb;
                        }

                        if track_changed {
                            let key = format!("{}|{}", sess.artist.to_lowercase(), sess.title.to_lowercase());
                            if ctx.rt.last_lyrics_key != key {
                                ctx.rt.last_lyrics_key = key;
                                ctx.rt.lyric_index = 0;
                                ctx.rt.lyrics.clear();
                                ctx.rt.lyrics_state = services::LyricsState::Loading;
                                trigger_lyrics_fetch(hwnd, sess.artist.clone(), sess.title.clone());
                            }
                        } else if !ctx.rt.lyrics.is_empty() {
                            ctx.rt.lyric_index = services::active_lyric_index(
                                &ctx.rt.lyrics,
                                sess.position_sec,
                                ctx.state.settings.lyrics_lead_sec,
                            );
                        }

                        sync_compact_kind_animated(ctx);
                        if track_changed || play_changed {
                            sync_lyrics_timer(ctx);
                        }
                        ctx.compact_dirty = true;
                        ctx.page_dirty = true;
                        sync_dirty_surfaces(ctx);
                        apply_compositor_frame(ctx);
                    }
                }
            });
            return LRESULT(0);
        }
        WM_LYRICS_UPDATED => {
            let payload = PENDING_LYRICS
                .get_or_init(|| Mutex::new(None))
                .lock()
                .ok()
                .and_then(|mut g| g.take());
            if let Some((artist, title, st, lines)) = payload {
                APP.with(|cell| {
                    if let Ok(mut b) = cell.try_borrow_mut() {
                        if let Some(ref mut ctx) = *b {
                            if ctx.rt.track_artist.eq_ignore_ascii_case(&artist)
                                && ctx.rt.track_title.eq_ignore_ascii_case(&title)
                            {
                                ctx.rt.lyrics_state = st;
                                ctx.rt.lyrics = lines;
                                ctx.rt.lyric_index = services::active_lyric_index(
                                    &ctx.rt.lyrics,
                                    ctx.rt.estimated_track_pos_sec(),
                                    ctx.state.settings.lyrics_lead_sec,
                                );
                                sync_lyrics_timer(ctx);
                                sync_compact_kind_animated(ctx);
                                ctx.compact_dirty = true;
                                ctx.page_dirty = true;
                                sync_dirty_surfaces(ctx);
                            }
                        }
                    }
                });
            }
            return LRESULT(0);
        }
        WM_LOCATION_UPDATED => {
            let loc = PENDING_LOCATION
                .get_or_init(|| Mutex::new(None))
                .lock()
                .ok()
                .and_then(|mut g| g.take());
            if let Some((lat, lon, name)) = loc {
                APP.with(|cell| {
                    if let Ok(mut b) = cell.try_borrow_mut() {
                        if let Some(ref mut ctx) = *b {
                            ctx.state.settings.use_auto_location = true;
                            ctx.state.settings.prayer_lat = lat;
                            ctx.state.settings.prayer_lon = lon;
                            ctx.state.settings.prayer_city = name.clone();
                            save_state(&ctx.state);
                            services::refresh_weather_bg(lat, lon);
                            ctx.page_dirty = true;
                            sync_dirty_surfaces(ctx);
                            show_hud_pill(ctx, format!("Location updated: {name}"));
                        }
                    }
                });
                redraw_settings();
            } else {
                APP.with(|cell| {
                    if let Ok(mut b) = cell.try_borrow_mut() {
                        if let Some(ref mut ctx) = *b {
                            show_hud_pill(ctx, "Location access unavailable");
                        }
                    }
                });
            }
            return LRESULT(0);
        }
        WM_ICS_UPDATED => {
            let events = PENDING_ICS
                .get_or_init(|| Mutex::new(None))
                .lock()
                .ok()
                .and_then(|mut g| g.take());
            if let Some(evs) = events {
                APP.with(|cell| {
                    if let Ok(mut b) = cell.try_borrow_mut() {
                        if let Some(ref mut ctx) = *b {
                            let count = evs.len();
                            ctx.state.events = evs;
                            save_state(&ctx.state);
                            ctx.page_dirty = true;
                            sync_dirty_surfaces(ctx);
                            show_hud_pill(ctx, format!("Synced {count} iCal events"));
                        }
                    }
                });
            }
            return LRESULT(0);
        }
        WM_NOTES_SYNCED => {
            let payload = PENDING_NOTES_SYNC
                .get_or_init(|| Mutex::new(None))
                .lock()
                .ok()
                .and_then(|mut g| g.take());
            if let Some(res) = payload {
                APP.with(|cell| {
                    if let Ok(mut b) = cell.try_borrow_mut() {
                        if let Some(ref mut ctx) = *b {
                            ctx.rt.notes_syncing = false;
                            match res {
                                Ok((provider, remote)) => {
                                    ctx.rt.notes_provider_active = provider.into();
                                    ctx.rt.notes_sync_status = services::provider_display_name(provider).into();
                                    if provider != "Local" {
                                        services::merge_synced_notes(&mut ctx.state.notes, remote, provider);
                                        save_state(&ctx.state);
                                    }
                                    if !ctx.rt.note_draft_dirty && ctx.rt.note_focus == 0 {
                                        load_selected_note_draft(&ctx.state, &mut ctx.rt);
                                    }
                                }
                                Err(_) => {
                                    ctx.rt.notes_sync_status = "Local".into();
                                }
                            }
                            ctx.page_dirty = true;
                            sync_dirty_surfaces(ctx);
                        }
                    }
                });
            }
            return LRESULT(0);
        }
        WM_NOTE_PUSHED => {
            let payload = PENDING_NOTE_PUSH
                .get_or_init(|| Mutex::new(None))
                .lock()
                .ok()
                .and_then(|mut g| g.take());
            if let Some((local_id, res)) = payload {
                APP.with(|cell| {
                    if let Ok(mut b) = cell.try_borrow_mut() {
                        if let Some(ref mut ctx) = *b {
                            match res {
                                Ok((provider, ext_id)) => {
                                    ctx.rt.notes_provider_active = provider.clone();
                                    ctx.rt.notes_sync_status = services::provider_display_name(&provider).into();
                                    if let Some(n) = ctx.state.notes.iter_mut().find(|n| n.id == local_id) {
                                        n.source = provider;
                                        if !ext_id.is_empty() {
                                            n.external_id = ext_id;
                                        }
                                        save_state(&ctx.state);
                                    }
                                }
                                Err(_) => {
                                    ctx.rt.notes_sync_status = "Local".into();
                                }
                            }
                            ctx.page_dirty = true;
                            sync_dirty_surfaces(ctx);
                        }
                    }
                });
            }
            return LRESULT(0);
        }
        WM_IHSG_UPDATED => {
            APP.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(ref mut ctx) = *b {
                        ctx.compact_dirty = true;
                        sync_dirty_surfaces(ctx);
                    }
                }
            });
            return LRESULT(0);
        }
        WM_TRAY => {
            let ev = (lparam.0 & 0xFFFF) as u32;
            if ev == WM_LBUTTONUP {
                APP.with(|cell| {
                    if let Ok(mut b) = cell.try_borrow_mut() {
                        if let Some(ref mut ctx) = *b {
                            let _ = handle_notch_action(ctx, NotchAction::ToggleExpand);
                        }
                    }
                });
            } else if ev == WM_RBUTTONUP {
                show_tray_menu(hwnd);
            }
            return LRESULT(0);
        }
        WM_API_KEY_VERIFIED => {
            if let Some(status) = PENDING_API_VERIFY.get_or_init(|| Mutex::new(None)).lock().ok().and_then(|mut g| g.take()) {
                let mut open_settings_redraw = false;
                APP.with(|cell| {
                    if let Ok(mut b) = cell.try_borrow_mut() {
                        if let Some(ref mut ctx) = *b {
                            ctx.settings_ui.api_key_status = status;
                            open_settings_redraw = !ctx.settings_hwnd.0.is_null();
                        }
                    }
                });
                if open_settings_redraw {
                    redraw_settings();
                }
            }
            return LRESULT(0);
        }
        WM_COMMAND => {
            let cmd = wparam.0 & 0xFFFF;
            match cmd {
                MENU_TOGGLE => APP.with(|cell| {
                    if let Ok(mut b) = cell.try_borrow_mut() {
                        if let Some(ref mut c) = *b {
                            let _ = handle_notch_action(c, NotchAction::ToggleExpand);
                        }
                    }
                }),
                MENU_TOOLS => {
                    let mut focus_change = None;
                    APP.with(|cell| {
                        if let Ok(mut b) = cell.try_borrow_mut() {
                            if let Some(ref mut c) = *b {
                                focus_change = handle_notch_action(c, NotchAction::OpenQuickTools);
                            }
                        }
                    });
                    if let Some(f) = focus_change {
                        set_notch_keyboard_focusable(hwnd, f);
                    }
                }
                MENU_OCR => APP.with(|cell| {
                    if let Ok(mut b) = cell.try_borrow_mut() {
                        if let Some(ref mut c) = *b {
                            let _ = handle_notch_action(c, NotchAction::LaunchOcr);
                        }
                    }
                }),
                MENU_SETTINGS => open_settings_window(),
                MENU_ABOUT => {
                    APP.with(|cell| {
                        if let Ok(mut b) = cell.try_borrow_mut() {
                            if let Some(ref mut c) = *b {
                                c.settings_tab = 14;
                                c.settings_scroll_y = 0.0;
                            }
                        }
                    });
                    open_settings_window();
                }
                MENU_START_WIN => {
                    let mut need_redraw = false;
                    APP.with(|cell| {
                        if let Ok(mut b) = cell.try_borrow_mut() {
                            if let Some(ref mut c) = *b {
                                let _ = run_settings_action(c, SettingsAction::ToggleStartWithWindows);
                                need_redraw = !c.settings_hwnd.0.is_null();
                            }
                        }
                    });
                    if need_redraw {
                        redraw_settings();
                    }
                }
                MENU_MASCOT => {
                    let mut need_redraw = false;
                    APP.with(|cell| {
                        if let Ok(mut b) = cell.try_borrow_mut() {
                            if let Some(ref mut c) = *b {
                                c.state.settings.mascot_type = if c.state.settings.mascot_type == "None" {
                                    "Classic".into()
                                } else {
                                    "None".into()
                                };
                                c.compact_dirty = true;
                                sync_dirty_surfaces(c);
                                apply_compositor_frame(c);
                                save_state(&c.state);
                                need_redraw = !c.settings_hwnd.0.is_null();
                            }
                        }
                    });
                    if need_redraw {
                        redraw_settings();
                    }
                }
                MENU_MINIMAL => {
                    let mut need_redraw = false;
                    APP.with(|cell| {
                        if let Ok(mut b) = cell.try_borrow_mut() {
                            if let Some(ref mut c) = *b {
                                let _ = run_settings_action(c, SettingsAction::ToggleMinimal);
                                need_redraw = !c.settings_hwnd.0.is_null();
                            }
                        }
                    });
                    if need_redraw {
                        redraw_settings();
                    }
                }
                id if (MENU_SIZE_BASE..MENU_SIZE_BASE + 5).contains(&id) => {
                    let sizes = ["Auto", "100%", "115%", "130%", "150%"];
                    let sz = sizes[id - MENU_SIZE_BASE].to_string();
                    let mut need_redraw = false;
                    APP.with(|cell| {
                        if let Ok(mut b) = cell.try_borrow_mut() {
                            if let Some(ref mut c) = *b {
                                let _ = run_settings_action(c, SettingsAction::SetSize(sz));
                                need_redraw = !c.settings_hwnd.0.is_null();
                            }
                        }
                    });
                    if need_redraw {
                        redraw_settings();
                    }
                }
                id if (MENU_DISP_BASE..MENU_DISP_BASE + 16).contains(&id) => {
                    let di = id - MENU_DISP_BASE;
                    let mut need_redraw = false;
                    APP.with(|cell| {
                        if let Ok(mut b) = cell.try_borrow_mut() {
                            if let Some(ref mut c) = *b {
                                let _ = run_settings_action(c, SettingsAction::SelectDisplay(di));
                                need_redraw = !c.settings_hwnd.0.is_null();
                            }
                        }
                    });
                    if need_redraw {
                        redraw_settings();
                    }
                }
                MENU_QUIT => {
                    let _ = DestroyWindow(hwnd);
                }
                _ => {}
            }
            return LRESULT(0);
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            return LRESULT(0);
        }
        other => {
            if WM_TASKBAR_CREATED.get().copied() == Some(other) {
                add_tray_icon(hwnd);
                return LRESULT(0);
            }
        }
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

fn handle_bt_headset_diff(ctx: &mut AppCtx) -> bool {
    let cur = services::bluetooth::list_connected_bt_audio_names();
    if cur == ctx.last_bt_audio_names {
        return false;
    }
    let connected = cur
        .iter()
        .find(|n| !ctx.last_bt_audio_names.iter().any(|p| p.eq_ignore_ascii_case(n)))
        .cloned();
    let disconnected = ctx
        .last_bt_audio_names
        .iter()
        .find(|p| !cur.iter().any(|n| n.eq_ignore_ascii_case(p)))
        .cloned();
    ctx.last_bt_audio_names = cur;
    if let Some(name) = connected {
        show_hud_kind(
            ctx,
            HudKind::Toggle {
                icon: icons::SPEAKER,
                label: format!("Connected · {name}"),
                on: true,
            },
        );
        return true;
    }
    if let Some(name) = disconnected {
        show_hud_kind(
            ctx,
            HudKind::Toggle {
                icon: icons::SPEAKER,
                label: format!("Disconnected · {name}"),
                on: false,
            },
        );
        return true;
    }
    false
}

/// Drops APP borrow before CreateWindowExW / ShowWindow to prevent re-entrant BorrowMutError in WM_SIZE/WM_PAINT.
fn open_settings_window() {
    let existing: Option<(HWND, MonitorRect)> = APP.with(|cell| {
        cell.try_borrow().ok().and_then(|b| {
            b.as_ref().map(|ctx| (ctx.settings_hwnd, ctx.monitor))
        })
    });
    let Some((cur_hwnd, monitor)) = existing else { return };

    if !cur_hwnd.0.is_null() {
        unsafe {
            let _ = ShowWindow(cur_hwnd, SW_SHOW);
            let _ = SetForegroundWindow(cur_hwnd);
        }
        return;
    }

    let hinstance = unsafe { GetModuleHandleW(None).unwrap_or_default() };
    let cls = services::to_wide_null("IntipSettingsGpuWindow");
    let Ok(shwnd) = create_borderless_settings_window(&cls, hinstance, monitor) else {
        return;
    };

    unsafe {
        let _ = ShowWindow(shwnd, SW_SHOW);
        let _ = SetForegroundWindow(shwnd);
    }

    let mut rc = RECT::default();
    unsafe {
        let _ = GetClientRect(shwnd, &mut rc);
    }
    let dpi = unsafe { (GetDpiForWindow(shwnd).max(96) as f32) / 96.0 };
    let cw = (rc.right - rc.left).max(100) as u32;
    let ch = (rc.bottom - rc.top).max(100) as u32;

    APP.with(|cell| {
        if let Ok(mut b) = cell.try_borrow_mut() {
            if let Some(ref mut ctx) = *b {
                ctx.settings_hwnd = shwnd;
                ctx.settings_focus = None;
                ctx.settings_hover_idx = None;
                ctx.settings_mouse_tracked = false;
                ctx.settings_scroll_y = 0.0;
                ctx.settings_surf_size = (cw, ch, dpi);
                ctx.settings_surf = WindowSwapSurface::new(&ctx.gfx, shwnd, cw, ch, dpi).ok();
                if let Some(ref s) = ctx.settings_surf {
                    let (hits, max_sc) = render_settings_window(
                        s,
                        &ctx.gfx,
                        &ctx.state,
                        ctx.settings_tab,
                        ctx.settings_scroll_y,
                        &ctx.settings_ui,
                        ctx.settings_focus,
                        ctx.settings_hover_idx,
                        cw as f32 / dpi,
                        ch as f32 / dpi,
                    );
                    ctx.settings_hits = hits;
                    ctx.settings_max_scroll = max_sc;
                }
            }
        }
    });
}

fn redraw_settings() {
    APP.with(|cell| {
        if let Ok(mut b) = cell.try_borrow_mut() {
            if let Some(ref mut ctx) = *b {
                if let Some(ref s) = ctx.settings_surf {
                    let (cw, ch, dpi) = ctx.settings_surf_size;
                    let (hits, max_sc) = render_settings_window(
                        s,
                        &ctx.gfx,
                        &ctx.state,
                        ctx.settings_tab,
                        ctx.settings_scroll_y,
                        &ctx.settings_ui,
                        ctx.settings_focus,
                        ctx.settings_hover_idx,
                        cw as f32 / dpi,
                        ch as f32 / dpi,
                    );
                    ctx.settings_hits = hits;
                    ctx.settings_max_scroll = max_sc;
                }
            }
        }
    });
}

enum PostSettingsOutcome {
    None,
    CloseSettings,
    QuitApp,
    FocusNotchTools,
}

fn run_settings_action(ctx: &mut AppCtx, action: SettingsAction) -> PostSettingsOutcome {
    match action {
        SettingsAction::CloseSettings => return PostSettingsOutcome::CloseSettings,
        SettingsAction::SelectTab(t) => {
            if ctx.settings_tab != t {
                ctx.settings_ui.tab_changed_at = Some(Instant::now());
                unsafe { SetTimer(ctx.settings_hwnd, 1, 16, None); }
            }
            ctx.settings_tab = t;
            ctx.settings_scroll_y = 0.0;
            ctx.settings_focus = None;
            ctx.settings_hover_idx = None;
            ctx.settings_ui.prayer_search_focused = false;
            ctx.settings_ui.water_reset_confirm_until = None;
        }
        SettingsAction::SetWidgetSlot(right) => {
            ctx.settings_ui.widget_slot_right = right;
        }
        SettingsAction::SelectWidget(choice) => {
            if ctx.settings_ui.widget_slot_right {
                ctx.state.settings.right_widget = choice;
            } else {
                ctx.state.settings.left_widget = choice;
            }
            save_state(&ctx.state);
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
        }
        SettingsAction::OpenAskInNotch => {
            let _ = handle_notch_action(ctx, NotchAction::OpenQuickTools);
            return PostSettingsOutcome::FocusNotchTools;
        }
        SettingsAction::LaunchOcr => {
            let _ = handle_notch_action(ctx, NotchAction::LaunchOcr);
        }
        SettingsAction::FocusPrayerSearch => {
            ctx.settings_ui.prayer_search_focused = true;
        }
        SettingsAction::OpenApiKeyUrl => {
            let op = services::to_wide_null("open");
            let url_w = services::to_wide_null("https://aistudio.google.com/apikey");
            unsafe {
                ShellExecuteW(None, PCWSTR(op.as_ptr()), PCWSTR(url_w.as_ptr()), None, None, SW_SHOW);
            }
        }
        SettingsAction::SetAutoLocation(auto) => {
            ctx.state.settings.use_auto_location = auto;
            save_state(&ctx.state);
            if auto {
                let main_val = ctx.hwnd.0 as isize;
                show_hud_pill(ctx, "Detecting Windows location...");
                services::detect_auto_location_bg(move |res| {
                    if let Ok(mut g) = PENDING_LOCATION.get_or_init(|| Mutex::new(None)).lock() {
                        *g = res;
                    }
                    unsafe {
                        let _ = PostMessageW(HWND(main_val as *mut _), WM_LOCATION_UPDATED, WPARAM(0), LPARAM(0));
                    }
                });
            }
        }
        SettingsAction::PasteGeminiKey => {
            if let Some(clip) = services::read_clipboard_text() {
                let key = clip.trim().to_string();
                if key.len() >= 16 {
                    ctx.state.settings.gemini_api_key = key.clone();
                    ctx.settings_ui.api_key_status = "Checking your key...".into();
                    save_state(&ctx.state);
                    let main_val = ctx.hwnd.0 as isize;
                    services::verify_api_key_bg(key, move |res| {
                        let status = match res {
                            Ok(s) => s,
                            Err(e) => e,
                        };
                        if let Ok(mut g) = PENDING_API_VERIFY.get_or_init(|| Mutex::new(None)).lock() {
                            *g = Some(status);
                        }
                        unsafe {
                            let _ = PostMessageW(HWND(main_val as *mut _), WM_API_KEY_VERIFIED, WPARAM(0), LPARAM(0));
                        }
                    });
                } else {
                    ctx.settings_ui.api_key_status = "Key looks too short".into();
                }
            } else {
                ctx.settings_ui.api_key_status = "Clipboard is empty".into();
            }
        }
        SettingsAction::ClearGeminiKey => {
            ctx.state.settings.gemini_api_key.clear();
            ctx.settings_ui.api_key_status.clear();
            save_state(&ctx.state);
        }
        SettingsAction::ResetWaterToday => {
            let now = Instant::now();
            if ctx.settings_ui.water_reset_confirm_until.is_some_and(|t| t > now) {
                ctx.settings_ui.water_reset_confirm_until = None;
                let _ = apply_settings_action(&mut ctx.state, &SettingsAction::ResetWaterToday);
                ctx.compact_dirty = true;
                ctx.page_dirty = true;
                sync_dirty_surfaces(ctx);
                apply_compositor_frame(ctx);
                save_state(&ctx.state);
            } else {
                ctx.settings_ui.water_reset_confirm_until = Some(now + std::time::Duration::from_secs(3));
            }
        }
        SettingsAction::PasteIcalUrl => {
            if let Some(clip) = services::read_clipboard_text() {
                let url = clip.trim().to_string();
                if url.starts_with("https://") || url.starts_with("webcal://") || url.ends_with(".ics") {
                    ctx.state.settings.calendar_ics_url = url.clone();
                    save_state(&ctx.state);
                    trigger_ics_sync(ctx.hwnd, url);
                    show_hud_pill(ctx, "Syncing .ics calendar...");
                } else {
                    show_hud_pill(ctx, "Clipboard is not an .ics URL");
                }
            } else {
                show_hud_pill(ctx, "Clipboard is empty");
            }
        }
        SettingsAction::QuitApp => return PostSettingsOutcome::QuitApp,
        other => {
            ctx.settings_ui.prayer_search_focused = false;
            if apply_settings_action(&mut ctx.state, &other) {
                ctx.state.settings.ensure_valid_pages();
                if !ctx.state.settings.enabled_pages.iter().any(|p| p.eq_ignore_ascii_case(&ctx.rt.active_page)) {
                    ctx.rt.active_page = ctx.state.settings.enabled_pages[0].clone();
                }
                if !ctx.state.settings.show_page_icons_on_hover {
                    ctx.rt.dots_hovered = false;
                    ctx.sm.set_dots_hovered(false);
                }
                if !ctx.state.settings.show_lyrics {
                    ctx.rt.show_lyrics_inline = false;
                }
                if matches!(other, SettingsAction::SetTrigger(ref t) if t == "Hover") {
                    ctx.rt.is_pinned = false;
                    ctx.sm.is_pinned = false;
                }
                if matches!(other, SettingsAction::SelectPrayerCity(_)) {
                    services::refresh_weather_bg(ctx.state.settings.prayer_lat, ctx.state.settings.prayer_lon);
                }
                if matches!(other, SettingsAction::SetIdleNotchView(_)) && ctx.state.settings.wants_live_ihsg() {
                    services::refresh_ihsg_bg(Some(ctx.hwnd.0 as isize), WM_IHSG_UPDATED);
                }
                if matches!(other, SettingsAction::SetNotesProvider(_)) {
                    let prov = services::detect_microsoft_notes_provider(&ctx.state.settings.notes_provider);
                    ctx.rt.notes_provider_active = prov.into();
                    ctx.rt.notes_sync_status = services::provider_display_name(prov).into();
                    ctx.page_dirty = true;
                }
                sync_pomo_duration_from_settings(&ctx.state, &mut ctx.rt);
                sync_display_and_refresh(ctx);
                let notif_on = ctx.state.settings.show_notifications
                    || ctx.state.settings.enabled_pages.iter().any(|p| p.eq_ignore_ascii_case("Today"));
                services::set_notification_watcher_enabled(notif_on);
                ctx.comp.apply_backdrop_style(ctx.state.settings.frosted_glass, ctx.state.settings.glass_tint, &ctx.state.settings.theme_style);
                sync_compact_kind_animated(ctx);
                sync_lyrics_timer(ctx);
                let ek = compute_expanded_kind(&ctx.state, &ctx.rt);
                ctx.sm.morph_expanded(ek, false);
                ctx.compact_dirty = true;
                ctx.page_dirty = true;
                ctx.blur_dirty = true;
                sync_dirty_surfaces(ctx);
                apply_compositor_frame(ctx);
                update_settled_hit_region(ctx);
                if !ctx.sm.is_settled() {
                    start_animation(ctx);
                }
                save_state(&ctx.state);
            }
        }
    }
    PostSettingsOutcome::None
}

unsafe extern "system" fn settings_wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER if wparam.0 == 1 => {
            APP.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(ctx) = b.as_mut() {
                        if ctx.settings_ui.tab_changed_at.is_none_or(|t| t.elapsed().as_millis() >= 180) {
                            ctx.settings_ui.tab_changed_at = None;
                            let _ = KillTimer(hwnd, 1);
                        }
                    }
                }
            });
            redraw_settings();
            return LRESULT(0);
        }
        WM_DPICHANGED => {
            let new_dpi = (wparam.0 & 0xFFFF) as u32;
            let dpi = (new_dpi.max(96) as f32) / 96.0;
            let suggested = lparam.0 as *const RECT;
            let (cw, ch) = if !suggested.is_null() {
                let rc = *suggested;
                let w = (rc.right - rc.left).max(100);
                let h = (rc.bottom - rc.top).max(100);
                let _ = SetWindowPos(hwnd, HWND::default(), rc.left, rc.top, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
                (w as u32, h as u32)
            } else {
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                (((rc.right - rc.left).max(100)) as u32, ((rc.bottom - rc.top).max(100)) as u32)
            };
            APP.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(ref mut ctx) = *b {
                        ctx.settings_hover_idx = None;
                        ctx.settings_mouse_tracked = false;
                        ctx.settings_surf_size = (cw, ch, dpi);
                        if let Some(ref mut s) = ctx.settings_surf {
                            let _ = s.resize(cw, ch, dpi);
                        }
                    }
                }
            });
            redraw_settings();
            return LRESULT(0);
        }
        WM_SIZE => {
            let cw = ((lparam.0 & 0xFFFF) as u32).max(100);
            let ch = (((lparam.0 >> 16) & 0xFFFF) as u32).max(100);
            let dpi = (GetDpiForWindow(hwnd).max(96) as f32) / 96.0;
            APP.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(ref mut ctx) = *b {
                        ctx.settings_surf_size = (cw, ch, dpi);
                        if let Some(ref mut s) = ctx.settings_surf {
                            let _ = s.resize(cw, ch, dpi);
                        }
                    }
                }
            });
            redraw_settings();
            return LRESULT(0);
        }
        WM_SETCURSOR => {
            if (lparam.0 & 0xFFFF) as u32 == 1 {
                let want_hand = APP.with(|c| {
                    c.try_borrow()
                        .ok()
                        .and_then(|b| b.as_ref().map(|ctx| ctx.settings_hover_idx.is_some()))
                        .unwrap_or(false)
                });
                let cursor_id = if want_hand { IDC_HAND } else { IDC_ARROW };
                if let Ok(cur) = LoadCursorW(None, cursor_id) {
                    let _ = SetCursor(cur);
                    return LRESULT(1);
                }
            }
        }
        WM_MOUSEMOVE => {
            let px = (lparam.0 & 0xFFFF) as i16 as f32;
            let py = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            let dpi = (GetDpiForWindow(hwnd).max(96) as f32) / 96.0;
            let dx = px / dpi;
            let dy = py / dpi;
            let mut changed = false;
            APP.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(ref mut ctx) = *b {
                        let new_hov = ctx.settings_hits.iter().position(|h| h.contains(dx, dy));
                        if let (Some(from), Some(hit)) = (ctx.settings_ui.dragged_page, new_hov.and_then(|i| ctx.settings_hits.get(i))) {
                            if let SettingsAction::DragPage(to) = hit.action {
                                let pages = &mut ctx.state.settings.enabled_pages;
                                if from != to && from < pages.len() && to < pages.len() {
                                    let page = pages.remove(from);
                                    pages.insert(to, page);
                                    ctx.settings_ui.dragged_page = Some(to);
                                    ctx.page_dirty = true;
                                    sync_dirty_surfaces(ctx);
                                    changed = true;
                                }
                            }
                        }
                        if new_hov != ctx.settings_hover_idx {
                            ctx.settings_hover_idx = new_hov;
                            changed = true;
                        }
                        if !ctx.settings_mouse_tracked {
                            ctx.settings_mouse_tracked = true;
                            let mut tme = TRACKMOUSEEVENT {
                                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                                dwFlags: TME_LEAVE,
                                hwndTrack: hwnd,
                                dwHoverTime: 0,
                            };
                            let _ = TrackMouseEvent(&mut tme);
                        }
                    }
                }
            });
            if changed {
                redraw_settings();
            }
            return LRESULT(0);
        }
        WM_MOUSELEAVE => {
            let mut changed = false;
            APP.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(ref mut ctx) = *b {
                        ctx.settings_mouse_tracked = false;
                        if ctx.settings_hover_idx.take().is_some() {
                            changed = true;
                        }
                    }
                }
            });
            if changed {
                redraw_settings();
            }
            return LRESULT(0);
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) as u16) as i16 as f32;
            APP.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(ref mut ctx) = *b {
                        ctx.settings_scroll_y = (ctx.settings_scroll_y - delta * 0.35).clamp(0.0, ctx.settings_max_scroll);
                    }
                }
            });
            redraw_settings();
            return LRESULT(0);
        }
        WM_LBUTTONDOWN => {
            let px = (lparam.0 & 0xFFFF) as i16 as f32;
            let py = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            let dpi = (GetDpiForWindow(hwnd).max(96) as f32) / 96.0;
            let dx = px / dpi;
            let dy = py / dpi;

            let mut outcome = PostSettingsOutcome::None;
            let mut hit_found = false;
            APP.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(ref mut ctx) = *b {
                        if let Some((idx, h)) = ctx.settings_hits.iter().enumerate().find(|(_, h)| h.contains(dx, dy)) {
                            hit_found = true;
                            ctx.settings_focus = Some(idx);
                            let action = h.action.clone();
                            if let SettingsAction::DragPage(row) = action {
                                ctx.settings_ui.dragged_page = Some(row);
                                let _ = SetCapture(hwnd);
                            } else {
                                outcome = run_settings_action(ctx, action);
                            }
                        }
                    }
                }
            });

            if !hit_found && dy <= 52.0 {
                let _ = ReleaseCapture();
                let _ = SendMessageW(hwnd, WM_NCLBUTTONDOWN, WPARAM(HTCAPTION), LPARAM(0));
                return LRESULT(0);
            }

            match outcome {
                PostSettingsOutcome::CloseSettings => {
                    let _ = DestroyWindow(hwnd);
                    return LRESULT(0);
                }
                PostSettingsOutcome::QuitApp => {
                    let main_hwnd = MAIN_HWND.with(|h| *h.borrow());
                    let _ = DestroyWindow(hwnd);
                    if !main_hwnd.0.is_null() {
                        let _ = DestroyWindow(main_hwnd);
                    }
                    return LRESULT(0);
                }
                PostSettingsOutcome::FocusNotchTools => {
                    let main_hwnd = MAIN_HWND.with(|h| *h.borrow());
                    if !main_hwnd.0.is_null() {
                        set_notch_keyboard_focusable(main_hwnd, true);
                    }
                    redraw_settings();
                }
                PostSettingsOutcome::None => {
                    redraw_settings();
                }
            }
            return LRESULT(0);
        }
        WM_LBUTTONUP | WM_CAPTURECHANGED => {
            let dragging = APP.with(|cell| {
                let Ok(mut guard) = cell.try_borrow_mut() else { return false };
                let Some(ctx) = guard.as_mut() else { return false };
                if ctx.settings_ui.dragged_page.take().is_some() {
                    save_state(&ctx.state);
                    true
                } else {
                    false
                }
            });
            if dragging {
                if msg == WM_LBUTTONUP { let _ = ReleaseCapture(); }
                redraw_settings();
            }
            return LRESULT(0);
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u32;
            if vk == 0x1B {
                let _ = DestroyWindow(hwnd);
                return LRESULT(0);
            }
            if vk == 0x09 {
                let shift = (GetKeyState(0x10) as u16 & 0x8000) != 0;
                APP.with(|cell| {
                    if let Ok(mut b) = cell.try_borrow_mut() {
                        if let Some(ref mut ctx) = *b {
                            let len = ctx.settings_hits.len();
                            if len > 0 {
                                ctx.settings_focus = Some(match ctx.settings_focus {
                                    None => if shift { len - 1 } else { 0 },
                                    Some(cur) => if shift { (cur + len - 1) % len } else { (cur + 1) % len },
                                });
                            }
                        }
                    }
                });
                redraw_settings();
                return LRESULT(0);
            }
            if vk == 0x0D || vk == 0x20 {
                let mut outcome = PostSettingsOutcome::None;
                APP.with(|cell| {
                    if let Ok(mut b) = cell.try_borrow_mut() {
                        if let Some(ref mut ctx) = *b {
                            if let Some(fi) = ctx.settings_focus {
                                if let Some(h) = ctx.settings_hits.get(fi) {
                                    let act = h.action.clone();
                                    outcome = run_settings_action(ctx, act);
                                }
                            }
                        }
                    }
                });
                match outcome {
                    PostSettingsOutcome::CloseSettings => {
                        let _ = DestroyWindow(hwnd);
                    }
                    PostSettingsOutcome::QuitApp => {
                        let main_hwnd = MAIN_HWND.with(|h| *h.borrow());
                        let _ = DestroyWindow(hwnd);
                        if !main_hwnd.0.is_null() {
                            let _ = DestroyWindow(main_hwnd);
                        }
                    }
                    _ => redraw_settings(),
                }
                return LRESULT(0);
            }
        }
        WM_CHAR => {
            if let Some(ch) = char::from_u32(wparam.0 as u32) {
                let mut changed = false;
                APP.with(|cell| {
                    if let Ok(mut b) = cell.try_borrow_mut() {
                        if let Some(ref mut ctx) = *b {
                            if ctx.settings_tab == 11 && ctx.settings_ui.prayer_search_focused {
                                if ch == '\x08' {
                                    ctx.settings_ui.prayer_search.pop();
                                    changed = true;
                                } else if !ch.is_control() {
                                    ctx.settings_ui.prayer_search.push(ch);
                                    changed = true;
                                }
                            }
                        }
                    }
                });
                if changed {
                    redraw_settings();
                    return LRESULT(0);
                }
            }
        }
        WM_PAINT => {
            redraw_settings();
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            return LRESULT(0);
        }
        WM_DESTROY => {
            APP.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(ref mut ctx) = *b {
                        ctx.settings_surf = None;
                        ctx.settings_hwnd = HWND::default();
                        ctx.settings_focus = None;
                        ctx.settings_hover_idx = None;
                        ctx.settings_mouse_tracked = false;
                    }
                }
            });
            return LRESULT(0);
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

unsafe fn add_tray_icon(hwnd: HWND) {
    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: WM_TRAY,
        hIcon: LoadIconW(None, IDI_APPLICATION).unwrap_or_default(),
        ..Default::default()
    };
    let tip = "Intip - Native GPU Living Notch";
    for (i, u) in tip.encode_utf16().take(127).enumerate() {
        nid.szTip[i] = u;
    }
    let _ = Shell_NotifyIconW(NIM_ADD, &nid);
}

unsafe fn remove_tray_icon(hwnd: HWND) {
    let nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        ..Default::default()
    };
    let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
}

unsafe fn show_tray_menu(hwnd: HWND) {
    if let Ok(menu) = CreatePopupMenu() {
        let (start_win, mascot_on, minimal_on, size_scale, disp_idx) = APP
            .with(|c| {
                c.try_borrow()
                    .ok()
                    .and_then(|b| {
                        b.as_ref().map(|x| {
                            (
                                x.state.settings.start_with_windows,
                                x.state.settings.mascot_type != "None",
                                x.state.settings.minimal_notch,
                                x.state.settings.size_scale.clone(),
                                x.state.settings.selected_display_index,
                            )
                        })
                    })
            })
            .unwrap_or((false, true, false, "Auto".into(), 0));

        let m_set = services::to_wide_null("Settings...");
        let m_ask = services::to_wide_null("Ask Intip (Ctrl+Alt+Space)");
        let m_ocr = services::to_wide_null("Smart OCR (Ctrl+Alt+T)");
        let m_start = services::to_wide_null("Start with Windows");
        let m_mascot = services::to_wide_null("Intip Mascot");
        let m_min = services::to_wide_null("Minimal notch");
        let m_size = services::to_wide_null("Notch size");
        let m_disp = services::to_wide_null("Display");
        let m_about = services::to_wide_null("About Intip");
        let m_exit = services::to_wide_null("Exit");

        let _ = AppendMenuW(menu, MF_STRING, MENU_SETTINGS, PCWSTR(m_set.as_ptr()));
        let _ = AppendMenuW(menu, MF_STRING, MENU_TOOLS, PCWSTR(m_ask.as_ptr()));
        let _ = AppendMenuW(menu, MF_STRING, MENU_OCR, PCWSTR(m_ocr.as_ptr()));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING | if start_win { MF_CHECKED } else { MF_UNCHECKED }, MENU_START_WIN, PCWSTR(m_start.as_ptr()));
        let _ = AppendMenuW(menu, MF_STRING | if mascot_on { MF_CHECKED } else { MF_UNCHECKED }, MENU_MASCOT, PCWSTR(m_mascot.as_ptr()));
        let _ = AppendMenuW(menu, MF_STRING | if minimal_on { MF_CHECKED } else { MF_UNCHECKED }, MENU_MINIMAL, PCWSTR(m_min.as_ptr()));

        if let Ok(sub_size) = CreatePopupMenu() {
            for (i, sz) in ["Auto", "100%", "115%", "130%", "150%"].iter().enumerate() {
                let w = services::to_wide_null(sz);
                let chk = if size_scale.eq_ignore_ascii_case(sz) { MF_CHECKED } else { MF_UNCHECKED };
                let _ = AppendMenuW(sub_size, MF_STRING | chk, MENU_SIZE_BASE + i, PCWSTR(w.as_ptr()));
            }
            let _ = AppendMenuW(menu, MF_POPUP | MF_STRING, sub_size.0 as usize, PCWSTR(m_size.as_ptr()));
        }

        if let Ok(sub_disp) = CreatePopupMenu() {
            let mons = enumerate_monitors();
            let sel = disp_idx % mons.len().max(1);
            for (i, mon) in mons.iter().take(16).enumerate() {
                let lbl = if mon.is_primary {
                    format!("Display {} (Main) · {}x{}", i + 1, mon.width(), mon.height())
                } else {
                    format!("Display {} · {}x{}", i + 1, mon.width(), mon.height())
                };
                let w = services::to_wide_null(&lbl);
                let chk = if i == sel { MF_CHECKED } else { MF_UNCHECKED };
                let _ = AppendMenuW(sub_disp, MF_STRING | chk, MENU_DISP_BASE + i, PCWSTR(w.as_ptr()));
            }
            let _ = AppendMenuW(menu, MF_POPUP | MF_STRING, sub_disp.0 as usize, PCWSTR(m_disp.as_ptr()));
        }

        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, MENU_ABOUT, PCWSTR(m_about.as_ptr()));
        let _ = AppendMenuW(menu, MF_STRING, MENU_QUIT, PCWSTR(m_exit.as_ptr()));

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let _ = TrackPopupMenu(menu, TPM_LEFTALIGN | TPM_BOTTOMALIGN, pt.x, pt.y, 0, hwnd, None);
        let _ = DestroyMenu(menu);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floating_top_offset_matches_hit_region_and_pointer_mapping() {
        for scale in [1.0_f32, 1.15, 1.30, 1.50] {
            for dpi in [1.0_f32, 1.25] {
                let g = notch::geometry::GEOM_EXPANDED_STANDARD.scaled(scale);
                let (_wx, wy, _ww, _wh, _, _) = geom_window_rect_px(g, false, dpi, scale);
                let expected_top_dip = 8.0_f32;
                let expected_y_px = (expected_top_dip * dpi).round() as i32;
                assert_eq!(
                    wy, expected_y_px,
                    "Floating Y mismatch at scale={scale}, dpi={dpi}: got {wy}, expected {expected_y_px}"
                );
            }
        }
    }

    #[test]
    fn pomo_settings_sync_updates_idle_and_preserves_running() {
        let mut st = AppState::default();
        let mut rt = NotchRuntime::new(&st, false);
        assert_eq!(rt.pomo_total_sec, 25 * 60);

        st.settings.pomodoro_work_min = 45;
        sync_pomo_duration_from_settings(&st, &mut rt);
        assert_eq!(rt.pomo_total_sec, 45 * 60);
        assert_eq!(rt.pomo_remaining_sec, 45 * 60);

        rt.pomo_running = true;
        rt.pomo_remaining_sec = 100;
        st.settings.pomodoro_work_min = 30;
        sync_pomo_duration_from_settings(&st, &mut rt);
        assert_eq!(rt.pomo_remaining_sec, 100);
        assert_eq!(rt.pomo_total_sec, 45 * 60);
    }

    #[test]
    fn parse_todo_time_range_parses_start_and_end() {
        assert_eq!(parse_todo_time_range("08:10-08:45"), Some((490, Some(525))));
        assert_eq!(parse_todo_time_range("09:30"), Some((570, None)));
        assert_eq!(parse_todo_time_range("All day"), None);
    }

    #[test]
    fn countdown_presets_compute_valid_upcoming_days() {
        use crate::ui::pages::widgets::{countdown_preset_info, COUNTDOWN_EVENTS};
        assert_eq!(COUNTDOWN_EVENTS.len(), 6);
        let today = LocalDateTime {
            year: 2026,
            month: 12,
            day: 4,
            weekday: 5,
            hour: 10,
            minute: 0,
            second: 0,
        };
        for idx in 0..=5_u8 {
            let (title, days, _done) = countdown_preset_info(idx, "Launch", "2026-12-25", today);
            assert!(!title.is_empty(), "preset {idx} returned empty title");
            assert!(days >= 0, "preset {idx} returned negative days {days}");
            if idx == 5 {
                assert_eq!(title, "Christmas");
                assert_eq!(days, 21);
            }
        }
    }

    #[test]
    fn all_9_widgets_render_cleanly_on_left_and_right_slots() {
        unsafe {
            let _ = windows::Win32::System::WinRT::RoInitialize(
                windows::Win32::System::WinRT::RO_INIT_SINGLETHREADED,
            );
        }
        let gfx = platform::gfx::GfxDevice::new().expect("GfxDevice");
        let mut st = AppState::default();
        st.focus_minutes_today = 75;
        st.focus_history = vec![("2026-12-03".into(), 50), ("2026-12-04".into(), 75)];
        for pair in model::WIDGET_CHOICES.chunks(2) {
            st.settings.left_widget = pair[0].into();
            st.settings.right_widget = (*pair.get(1).unwrap_or(&model::WIDGET_CHOICES[0])).into();
            gfx.eval_canvas(468.0, 150.0, |canvas| {
                ui::pages::widgets::draw(canvas, &st, 12.0, 8.0, 444.0, 134.0);
            })
            .expect("widgets::draw");
        }
    }

    #[test]
    fn ask_overlay_560x276_and_translate_mode_hits() {
        assert_eq!(notch::geometry::GEOM_EXPANDED_ASK.w, 560.0);
        assert_eq!(notch::geometry::GEOM_EXPANDED_ASK.h, 276.0);
        unsafe {
            let _ = windows::Win32::System::WinRT::RoInitialize(
                windows::Win32::System::WinRT::RO_INIT_SINGLETHREADED,
            );
        }
        let gfx = platform::gfx::GfxDevice::new().expect("GfxDevice");
        let st = AppState::default();
        let mut rt = NotchRuntime::new(&st, false);

        for mode in [0u8, 1, 2] {
            rt.active_page = "Tools".into();
            rt.ask_mode = mode;
            rt.ask_translate_mode = mode == 2;
            rt.translate_picker = None;
            rt.tools_input = "Hello world. Today is productive.".into();
            rt.tools_result = "Halo dunia. Hari ini produktif.".into();
            rt.translate_provider = if mode == 1 {
                "Instant offline summary".into()
            } else if mode == 2 {
                "Translated by Gemini".into()
            } else {
                String::new()
            };
            let hits = gfx
                .eval_canvas(560.0, 276.0, |canvas| {
                    render::draw_expanded_surface_at(canvas, &st, &rt, "Tools", 0.0, 560.0, 276.0, true)
                })
                .expect("draw ask/summarize/translate");
            assert!(hits.len() >= 6, "expected >=6 hits on Tools mode={mode}");
            assert!(hits.iter().all(|h| h.w > 0.0 && h.h > 0.0));
            let controls: Vec<&HitRegion> = hits
                .iter()
                .filter(|h| !matches!(h.action, NotchAction::ToggleExpand) || h.y > 14.0)
                .collect();
            for i in 0..controls.len() {
                for j in (i + 1)..controls.len() {
                    let a = controls[i];
                    let b = controls[j];
                    let overlap_x = a.x < b.x + b.w - 0.5 && b.x < a.x + a.w - 0.5;
                    let overlap_y = a.y < b.y + b.h - 0.5 && b.y < a.y + a.h - 0.5;
                    assert!(
                        !(overlap_x && overlap_y),
                        "Tools mode={mode} overlapping hits: {:?} vs {:?}",
                        a.action,
                        b.action
                    );
                }
            }
        }

        rt.active_page = "Todo".into();
        rt.todo_show_calendar = true;
        let cal_g = notch::geometry::expanded_geom(ExpandedKind::TodoCalendar(5));
        assert_eq!(cal_g.w, 644.0);
        let cal_hits = gfx
            .eval_canvas(cal_g.w, cal_g.h, |canvas| {
                render::draw_expanded_surface_at(canvas, &st, &rt, "Todo", 0.0, cal_g.w, cal_g.h, true)
            })
            .expect("draw todo-calendar");
        assert!(cal_hits.len() >= 6);
        assert!(cal_hits.iter().all(|h| h.w > 0.0 && h.h > 0.0));
    }

    #[test]
    fn water_pomodoro_and_today_surfaces_render_with_zero_errors() {
        unsafe {
            let _ = windows::Win32::System::WinRT::RoInitialize(
                windows::Win32::System::WinRT::RO_INIT_SINGLETHREADED,
            );
        }
        let gfx = platform::gfx::GfxDevice::new().expect("GfxDevice");
        let mut st = AppState::default();
        st.settings.water_consumed_ml = 1000;
        st.settings.water_in_bottle_ml = 500;
        let mut rt = NotchRuntime::new(&st, false);
        let g = notch::geometry::GEOM_EXPANDED_STANDARD;
        for page in ["Water", "Pomodoro", "Today", "Prayer", "Shelf"] {
            rt.active_page = page.into();
            let hits = gfx
                .eval_canvas(g.w, g.h, |canvas| {
                    render::draw_expanded_surface_at(canvas, &st, &rt, page, 0.0, g.w, g.h, true)
                })
                .expect("draw page");
            assert!(!hits.is_empty(), "page {page} produced 0 hits");
            assert!(hits.iter().all(|h| h.w > 0.0 && h.h > 0.0));
        }
        gfx.eval_canvas(g.w + 48.0, g.h + 48.0, |canvas| {
            render::draw_offscreen_state(canvas, &st, &rt, g, true, true, CompactKind::Media, g.w + 48.0, g.h + 48.0);
        })
        .expect("draw_offscreen_state");
    }

    #[test]
    fn fx_parses_all_currency_symbols_and_math_connectors() {
        use crate::services::fx::evaluate_smart_input;
        assert_eq!(evaluate_smart_input("2^10").as_deref(), Some("1024"));
        assert_eq!(evaluate_smart_input("sqrt(256)").as_deref(), Some("16"));
        assert!(evaluate_smart_input("$10 to IDR").is_some());
        assert!(evaluate_smart_input("Rp 50000 to USD").is_some());
        assert!(evaluate_smart_input("RM 20 in IDR").is_some());
        assert!(evaluate_smart_input("€50 -> USD").is_some());
        assert!(evaluate_smart_input("£10 ke USD").is_some());
        assert!(evaluate_smart_input("¥1000 into USD").is_some());
    }

    #[test]
    fn ical_expands_monthly_yearly_rrule_and_utc_z() {
        let today = LocalDateTime {
            year: 2026,
            month: 12,
            day: 4,
            weekday: 5,
            hour: 0,
            minute: 0,
            second: 0,
        };
        let ics = "\
BEGIN:VCALENDAR\r\n\
BEGIN:VEVENT\r\n\
DTSTART:20261104T090000\r\n\
RRULE:FREQ=MONTHLY;COUNT=3\r\n\
SUMMARY:Monthly Sync\r\n\
END:VEVENT\r\n\
BEGIN:VEVENT\r\n\
DTSTART:20251204T100000\r\n\
RRULE:FREQ=YEARLY;COUNT=2\r\n\
SUMMARY:Yearly Review\r\n\
END:VEVENT\r\n\
BEGIN:VEVENT\r\n\
DTSTART:20261204T110000\r\n\
EXDATE:20261204T110000\r\n\
SUMMARY:Cancelled Event\r\n\
END:VEVENT\r\n\
BEGIN:VEVENT\r\n\
DTSTART:20261204T020000Z\r\n\
SUMMARY:UTC Standup\r\n\
END:VEVENT\r\n\
END:VCALENDAR\r\n";
        let events = services::ical::parse_ics_events(ics, today);
        assert!(events.iter().any(|e| e.title == "Monthly Sync" && e.date_iso == "2026-12-04"));
        assert!(events.iter().any(|e| e.title == "Yearly Review" && e.date_iso == "2026-12-04"));
        assert!(!events.iter().any(|e| e.title == "Cancelled Event" && e.date_iso == "2026-12-04"));
        assert!(events.iter().any(|e| e.title == "UTC Standup"));
    }

    #[test]
    fn gemini_parser_extracts_reply_and_error_codes() {
        assert_eq!(services::ai::TRANSLATE_LANGUAGES.len(), 27);
        assert_eq!(services::ai::language_name("id"), "Indonesian");
        let ok_json = r#"{"candidates":[{"content":{"parts":[{"text":"Halo dari Intip"}]}}]}"#;
        assert_eq!(
            services::ai::parse_gemini_response(ok_json).as_deref(),
            Ok("Halo dari Intip")
        );
        let err_json = r#"{"error":{"code":429,"message":"Quota exceeded"}}"#;
        assert_eq!(
            services::ai::parse_gemini_response(err_json),
            Err((429, "Quota exceeded".to_string()))
        );
        assert!(services::ai::parse_gemini_response("not-json").is_err());
    }

    #[test]
    fn prayer_tehran_maghrib_and_ihtiyat_offsets() {
        use crate::services::prayer::*;
        assert!(PRAYER_METHODS.contains(&"Tehran"));
        assert!(PRAYER_METHODS.contains(&"Kemenag RI"));
        let base = compute_prayer_times(-6.2088, 106.8456, "Kemenag RI");
        let shifted = compute_prayer_times_shifted(-6.2088, 106.8456, "Kemenag RI", [2, 0, -1, 0, 0]);
        assert_eq!(base.len(), 5);
        assert_eq!(shifted[0].minutes, base[0].minutes + 2);
        assert_eq!(shifted[2].minutes, base[2].minutes - 1);
        let tehran = compute_prayer_times(-6.2088, 106.8456, "Tehran");
        let mwl = compute_prayer_times(-6.2088, 106.8456, "MWL");
        assert_ne!(tehran[3].minutes, mwl[3].minutes, "Tehran uses 4.5 deg Maghrib");
        let (next, mins_left, _) = next_prayer_with_tomorrow(&base);
        assert!(!next.name.is_empty() && mins_left >= 0);
        let (phase_name, _emoji, _age, _days_full, illum) = moon_phase_with_countdown();
        assert!(!phase_name.is_empty() && (0.0..=1.0).contains(&illum));
    }

    #[test]
    fn world_clock_covers_half_hour_mumbai_and_all_regions() {
        use crate::services::world_clock::{world_clock_city_time, WORLD_CLOCK_CITIES};
        assert_eq!(WORLD_CLOCK_CITIES.len(), 19);
        for c in WORLD_CLOCK_CITIES {
            let (hhmm, tz, _rel) = world_clock_city_time(c.name);
            assert_eq!(hhmm.len(), 5, "bad hhmm for {}", c.name);
            assert!(!tz.is_empty(), "empty tz label for {}", c.name);
        }
        let (mumbai_hhmm, _, _) = world_clock_city_time("Mumbai");
        let (jakarta_hhmm, _, _) = world_clock_city_time("Jakarta");
        let parse_mins = |s: &str| -> i32 {
            let (h, m) = s.split_once(':').unwrap();
            h.parse::<i32>().unwrap() * 60 + m.parse::<i32>().unwrap()
        };
        let diff = (parse_mins(&jakarta_hhmm) - parse_mins(&mumbai_hhmm)).rem_euclid(1440);
        assert_eq!(diff, 90, "Jakarta (+7:00) minus Mumbai (+5:30) must be 90 mins");
    }

    #[test]
    fn fixed_window_holds_widest_calendar_and_tallest_ask_modes() {
        let cal_w = notch::geometry::expanded_geom(ExpandedKind::TodoCalendar(6)).w;
        let ask_h = notch::geometry::GEOM_EXPANDED_ASK.h;
        for scale in [1.0_f32, 1.15, 1.30, 1.50] {
            let (w, h) = platform::window::fixed_window_dip(scale);
            assert!(w >= cal_w * scale + 2.0 * platform::window::SHADOW_PAD_DIP);
            assert!(h >= ask_h * scale + 2.0 * platform::window::SHADOW_PAD_DIP);
        }
    }

    #[test]
    fn compute_expanded_kind_morphs_lyrics_calendar_and_ask() {
        let mut st = AppState::default();
        st.settings.show_lyrics = true;
        let mut rt = NotchRuntime::new(&st, false);

        rt.active_page = "Music".into();
        rt.show_lyrics_inline = true;
        assert_eq!(compute_expanded_kind(&st, &rt), ExpandedKind::Lyrics);

        rt.active_page = "Todo".into();
        rt.todo_show_calendar = true;
        assert!(matches!(
            compute_expanded_kind(&st, &rt),
            ExpandedKind::TodoCalendar(_)
        ));

        rt.todo_show_calendar = false;
        rt.todo_show_notes = true;
        assert_eq!(compute_expanded_kind(&st, &rt), ExpandedKind::TodoNotes);

        rt.active_page = "Tools".into();
        assert_eq!(compute_expanded_kind(&st, &rt), ExpandedKind::AskOverlay);

        rt.active_page = "Water".into();
        assert_eq!(compute_expanded_kind(&st, &rt), ExpandedKind::Standard);
    }

    #[test]
    fn u1_interrupted_seek_clears_preview_without_committing() {
        let mut preview = Some(0.65_f32);
        assert_eq!(resolve_scrub_end(false, &mut preview, 200.0), None);
        assert_eq!(preview, None, "capture loss must clear scrub preview");

        let mut preview2 = Some(0.5_f32);
        assert_eq!(resolve_scrub_end(true, &mut preview2, 200.0), Some(100.0));
        assert_eq!(preview2, None);

        let mut preview3 = Some(0.5_f32);
        assert_eq!(resolve_scrub_end(true, &mut preview3, 0.2), None);
        assert_eq!(preview3, None);
    }

    #[test]
    fn u3_collapse_ownership_blocks_active_editors_drags_and_pin() {
        let base = CollapseOwnership {
            is_expanded: true,
            is_pinned: false,
            dragging_volume: false,
            dragging_scrub: false,
            pending_shelf_drag: false,
            scrub_active: false,
            todo_adding: false,
            notes_editing: false,
            tools_focused: false,
            shelf_drag_over: false,
        };
        assert!(can_auto_collapse(base));
        assert!(!can_auto_collapse(CollapseOwnership { is_expanded: false, ..base }));
        assert!(!can_auto_collapse(CollapseOwnership { is_pinned: true, ..base }));
        assert!(!can_auto_collapse(CollapseOwnership { dragging_volume: true, ..base }));
        assert!(!can_auto_collapse(CollapseOwnership { dragging_scrub: true, ..base }));
        assert!(!can_auto_collapse(CollapseOwnership { pending_shelf_drag: true, ..base }));
        assert!(!can_auto_collapse(CollapseOwnership { scrub_active: true, ..base }));
        assert!(!can_auto_collapse(CollapseOwnership { todo_adding: true, ..base }));
        assert!(!can_auto_collapse(CollapseOwnership { notes_editing: true, ..base }));
        assert!(!can_auto_collapse(CollapseOwnership { tools_focused: true, ..base }));
        assert!(!can_auto_collapse(CollapseOwnership { shelf_drag_over: true, ..base }));
    }

    #[test]
    fn u4_expanded_hits_blocked_while_opening_sliding_or_morphing() {
        let mut sm = NotchStateMachine::new(false, CompactKind::Idle, ExpandedKind::Standard, 1.0);
        assert!(!expanded_hits_interactive(&sm));

        sm.expand(ExpandedKind::Standard);
        assert!(!expanded_hits_interactive(&sm), "fresh expand at open=0 must not dispatch child hits");

        sm.open_spring.pos = 0.90;
        assert!(expanded_hits_interactive(&sm));

        sm.trigger_page_slide(1.0);
        assert!(!expanded_hits_interactive(&sm), "sliding page must not dispatch child hits");

        sm.snap_to_targets();
        assert!(expanded_hits_interactive(&sm));

        sm.morph_expanded(ExpandedKind::Lyrics, true);
        assert!(!expanded_hits_interactive(&sm), "morph crossfade must not dispatch child hits");

        sm.snap_to_targets();
        assert!(expanded_hits_interactive(&sm));
    }

    #[test]
    fn hover_open_dwell_guard() {
        assert!(should_trigger_hover_open(true, false, false, true));
        assert!(!should_trigger_hover_open(false, false, false, true));
        assert!(!should_trigger_hover_open(true, true, false, true));
        assert!(!should_trigger_hover_open(true, false, true, true));
        assert!(!should_trigger_hover_open(true, false, false, false));
    }
}
