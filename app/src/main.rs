#![windows_subsystem = "windows"]

mod anim;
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
    load_state, save_state, AppState, CalendarEventItem, ClipboardEntry, LyricLine, ShelfItem,
    TodoItem,
};
use notch::geometry::{
    compact_lyrics_geom, expanded_geom, CompactKind, ExpandedKind, NotchGeom,
};
use notch::state::{NotchStateMachine, HOVER_CLOSE_DELAY_MS};
use platform::compositor::NotchCompositor;
use platform::frame_clock::FrameClock;
use platform::gfx::{D2dCanvas, GfxDevice, WindowSwapSurface};
use platform::ole_dnd::{self, WM_SHELF_DRAG_ENTER, WM_SHELF_DROPPED};
use platform::window::{
    acquire_single_instance, apply_notch_hit_region, create_borderless_settings_window,
    create_fixed_notch_window, ensure_topmost, fixed_window_dip, init_dpi_awareness,
    install_foreground_hook, is_fullscreen_active, position_fixed_window, selected_monitor,
    set_empty_hit_region, set_notch_keyboard_focusable, uninstall_foreground_hook, MonitorRect,
};
use render::{
    draw_compact_surface, draw_expanded_surface_at, draw_offscreen_state, HitRegion, HudKind,
    NotchAction, NotchRuntime,
};
use settings_ui::{
    apply_settings_action, draw_settings_canvas, render_settings_window, SettingsAction,
    SettingsHit,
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
    PeekMessageW, PostMessageW, PostQuitMessage, RegisterClassExW, SendMessageW, SetCursor,
    SetForegroundWindow, SetTimer, ShowWindow, TrackPopupMenu, TranslateMessage, IDC_ARROW,
    IDC_HAND, IDI_APPLICATION, MA_NOACTIVATE, MF_SEPARATOR, MF_STRING, MSG, MWMO_INPUTAVAILABLE,
    PM_REMOVE, QS_ALLINPUT, SW_SHOW, TPM_BOTTOMALIGN, TPM_LEFTALIGN, WM_APP, WM_CHAR,
    WM_CLIPBOARDUPDATE, WM_CLOSE, WM_COMMAND, WM_DESTROY, WM_DPICHANGED, WM_HOTKEY, WM_KEYDOWN,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_PAINT,
    WM_QUIT, WM_RBUTTONUP, WM_SETCURSOR, WM_SIZE, WM_TIMER, WNDCLASSEXW,
};

const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_MOUSEHWHEEL: u32 = 0x020E;
const WM_DISPLAYCHANGE: u32 = 0x007E;
const WM_CAPTURECHANGED: u32 = 0x0215;
const WM_NCLBUTTONDOWN: u32 = 0x00A1;
const HTCAPTION: usize = 2;

const TIMER_MINUTE: usize = 1;
const TIMER_POMO_SEC: usize = 2;
const TIMER_COLLAPSE: usize = 3;
const TIMER_HUD_HIDE: usize = 4;
const TIMER_MEDIA_POLL: usize = 5;
const TIMER_LYRICS_TICK: usize = 6;
const TIMER_TRANSLATE_DEBOUNCE: usize = 7;
const TIMER_SCRUB_SNAP: usize = 8;
const TIMER_NOTIF_POLL: usize = 9;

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

static PENDING_OCR: OnceLock<Mutex<Option<String>>> = OnceLock::new();
static PENDING_LYRICS: OnceLock<Mutex<Option<(String, String, services::LyricsState, Vec<LyricLine>)>>> = OnceLock::new();
static PENDING_ICS: OnceLock<Mutex<Option<Vec<CalendarEventItem>>>> = OnceLock::new();
static PENDING_LOCATION: OnceLock<Mutex<Option<(f64, f64, String)>>> = OnceLock::new();
static PENDING_TRANSLATE: OnceLock<Mutex<Option<String>>> = OnceLock::new();
static PENDING_NOTIF: OnceLock<Mutex<Option<(String, String, String)>>> = OnceLock::new();
static PENDING_GEMINI: OnceLock<Mutex<Option<String>>> = OnceLock::new();

const HOTKEY_TOOLS: i32 = 9001;
const HOTKEY_OCR: i32 = 9002;

const MENU_TOGGLE: usize = 1001;
const MENU_TOOLS: usize = 1002;
const MENU_OCR: usize = 1003;
const MENU_SETTINGS: usize = 1004;
const MENU_QUIT: usize = 1005;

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
    settings_widget_right: bool,
    state: AppState,
    rt: NotchRuntime,
    sm: NotchStateMachine,
    hits: Vec<HitRegion>,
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
    last_wifi_ok: bool,
    last_brightness_pct: Option<u8>,
    last_audio_device_id: Option<String>,
    last_water_reminder: Instant,
    last_prayer_trigger_key: String,
    last_prayer_early_key: String,
    last_todo_alert_keys: HashSet<String>,
    compact_dirty: bool,
    page_dirty: bool,
    blur_dirty: bool,
    region_in_motion: bool,
    keyboard_focused: bool,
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
        }
        i += 1;
    }

    init_dpi_awareness();
    let _ = ole_dnd::init_ole();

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
            "settings-notifications" => Some(5),
            "settings-widgets" => Some(6),
            "settings-about" => Some(14),
            _ => None,
        };
        if let Some(tab) = settings_tab_shot {
            if let Ok(gfx) = GfxDevice::new() {
                let _ = gfx.render_offscreen_png(&out_path, 720.0, 620.0, 1.0, |canvas: &D2dCanvas<'_>| {
                    canvas.fill_rounded_rect(0.0, 0.0, 720.0, 620.0, 10.0, ThemeTokens::settings_bg());
                    let _ = draw_settings_canvas(canvas, &state, tab, 0.0, false, None, None, 720.0, 620.0);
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
                (false, CompactKind::Idle, notch::geometry::GEOM_CLOSED)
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
                (true, CompactKind::Media, notch::geometry::GEOM_EXPANDED_STANDARD)
            }
            "water" => {
                rt.active_page = "Water".into();
                rt.show_lyrics_inline = false;
                (true, CompactKind::Media, notch::geometry::GEOM_EXPANDED_STANDARD)
            }
            "calendar" => {
                rt.active_page = "Calendar".into();
                rt.show_lyrics_inline = false;
                (true, CompactKind::Media, notch::geometry::GEOM_EXPANDED_STANDARD)
            }
            "widgets" => {
                rt.active_page = "Widgets".into();
                rt.show_lyrics_inline = false;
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
            "tools" => {
                rt.active_page = "Tools".into();
                rt.show_lyrics_inline = false;
                (true, CompactKind::Media, notch::geometry::GEOM_EXPANDED_STANDARD)
            }
            "expanded" => {
                rt.active_page = "Music".into();
                rt.show_lyrics_inline = false;
                (true, CompactKind::Media, notch::geometry::GEOM_EXPANDED_STANDARD)
            }
            _ => {
                rt.active_page = "Music".into();
                rt.show_lyrics_inline = true;
                (true, CompactKind::Lyrics, notch::geometry::GEOM_EXPANDED_LYRICS)
            }
        };

        let pad_x = 24.0;
        let pad_y = if classic { 20.0 } else { 28.0 };
        let canvas_w = (geom.w + pad_x * 2.0).max(260.0);
        let canvas_h = (geom.h + pad_y).max(70.0);

        if let Ok(gfx) = GfxDevice::new() {
            let _ = gfx.render_offscreen_png(&out_path, canvas_w, canvas_h, 1.0, |canvas| {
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
    let sm = NotchStateMachine::new(false, initial_compact, initial_expanded, init_size_scale);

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
    let (_, ac_init, _) = services::get_battery_status();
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
        settings_widget_right: false,
        state,
        rt,
        sm,
        hits: Vec::new(),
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
        last_low_battery_warned: false,
        last_wifi_ok: services::is_internet_connected(),
        last_brightness_pct: services::get_display_brightness_pct(),
        last_audio_device_id: services::get_default_audio_output_id(),
        last_water_reminder: Instant::now(),
        last_prayer_trigger_key: String::new(),
        last_prayer_early_key: String::new(),
        last_todo_alert_keys: HashSet::new(),
        compact_dirty: true,
        page_dirty: true,
        blur_dirty: true,
        region_in_motion: false,
        keyboard_focused: false,
        perf_log,
    };

    sync_dirty_surfaces(&mut ctx);
    apply_compositor_frame(&mut ctx);
    update_settled_hit_region(&ctx);

    APP.with(|cell| *cell.borrow_mut() = Some(ctx));

    let fg_hook = install_foreground_hook(fg_event_hook);
    let _ = ole_dnd::register_notch_drop_target(hwnd);
    services::start_media_watcher(hwnd.0 as isize, WM_MEDIA_UPDATED);
    unsafe {
        let _ = AddClipboardFormatListener(hwnd);
        let _ = RegisterHotKey(hwnd, HOTKEY_TOOLS, MOD_CONTROL | MOD_ALT, 0x20);
        let _ = RegisterHotKey(hwnd, HOTKEY_OCR, MOD_CONTROL | MOD_ALT, 0x54);
        add_tray_icon(hwnd);
        schedule_minute_timer(hwnd);
        SetTimer(hwnd, TIMER_MEDIA_POLL, 1200, None);
        SetTimer(hwnd, TIMER_NOTIF_POLL, 3200, None);
    }
    trigger_smtc_poll(hwnd);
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
                        if (next_ht - prev_ht).abs() > 0.01 {
                            ctx.rt.dots_hover_t = next_ht;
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
    if rt.hud_message.is_some() {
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
    } else {
        ExpandedKind::Standard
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
    let lg = if ck == CompactKind::Lyrics {
        compact_lyrics_geom_for_rt(&ctx.rt)
    } else {
        None
    };
    let prev = ctx.sm.compact_kind;
    ctx.sm.set_compact_kind(ck, lg);
    if !ctx.sm.is_expanded() && (prev != ck || ck == CompactKind::Lyrics) {
        start_animation(ctx);
    }
}

fn start_animation(ctx: &mut AppCtx) {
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
        let _ = ctx.gfx.draw_to_surface(&ctx.comp.compact_surface, eff, |canvas| {
            draw_compact_surface(canvas, &ctx.state, &ctx.rt, ctx.sm.compact_kind, g.w, g.h);
        });
    }
    if ctx.page_dirty {
        ctx.page_dirty = false;
        let exp_g = expanded_geom(ctx.sm.expanded_kind);
        let ox = (520.0 - exp_g.w) * 0.5;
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
    if ctx.blur_dirty && ctx.state.settings.motion_blur {
        ctx.blur_dirty = false;
        let exp_g = expanded_geom(ctx.sm.expanded_kind);
        let ox = (520.0 - exp_g.w) * 0.5;
        let page_id = ctx.rt.active_page.clone();
        let _ = ctx.gfx.draw_blurred_to_surface(
            &ctx.comp.blur_surface,
            520.0,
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
        ctx.state.settings.motion_blur,
        page_b_slide,
        scrub_off,
        ctx.sm.scrub_canceling,
        morph_fade_t,
    );

    let is_exp = ctx.sm.is_expanded() || ctx.sm.open_spring.pos > 0.45;
    let show_eq = if !ctx.rt.has_media_session && !ctx.rt.is_playing {
        false
    } else if is_exp {
        ctx.rt.active_page != "Music" && ctx.rt.active_page != "Shelf" && ctx.rt.is_playing
    } else {
        ctx.sm.compact_kind == CompactKind::Media
    };
    ctx.comp.set_equalizer_playing(ctx.rt.is_playing, show_eq);
    if show_eq {
        ctx.comp.position_equalizer(win_w_dip, g.w, g.h, classic, is_exp);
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
    let strip = classic && !ctx.sm.is_expanded();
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
    let (win_w_dip, _) = fixed_window_dip(scale);
    let page_x = (win_w_dip - 520.0 * scale) * 0.5;
    let top_y = top_dip(ctx.state.settings.notch_style != "Floating");
    let dx = px / ctx.dpi_scale;
    let dy = py / ctx.dpi_scale;
    ((dx - page_x) / scale, (dy - top_y) / scale)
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
    ctx.rt.tools_focused = false;
    ctx.hovered_hit_idx = None;
    ctx.scrub_neighbor_dir = 0;

    let new_exp = compute_expanded_kind(&ctx.state, &ctx.rt);
    ctx.sm.morph_expanded(new_exp, false);

    let exp_g = expanded_geom(new_exp);
    let ox = (520.0 - exp_g.w) * 0.5;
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
                ctx.rt.is_pinned = false;
                ctx.rt.todo_adding = false;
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
                ctx.sm.expand(ExpandedKind::Standard);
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
            ctx.sm.expand(ExpandedKind::Standard);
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
                let ox = (520.0 - exp_g.w) * 0.5;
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
                ctx.rt.lyric_index = (ctx.rt.lyric_index + 1) % ctx.rt.lyrics.len();
                ctx.page_dirty = true;
                ctx.compact_dirty = true;
                sync_dirty_surfaces(ctx);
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
        NotchAction::PomoReset => {
            ctx.rt.pomo_running = false;
            unsafe { let _ = KillTimer(ctx.hwnd, TIMER_POMO_SEC); }
            ctx.rt.pomo_remaining_sec = ctx.rt.pomo_total_sec;
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
        }
        NotchAction::WaterAdd => {
            ctx.state.settings.water_consumed_ml += ctx.state.settings.water_bottle_ml.max(50);
            ctx.last_water_reminder = Instant::now();
            save_state(&ctx.state);
            ctx.compact_dirty = true;
            ctx.page_dirty = true;
            let txt = format!("Water: {:.2} / {:.1} L", ctx.state.settings.water_consumed_ml as f32 / 1000.0, ctx.state.settings.water_goal_liters);
            show_hud_pill(ctx, txt);
        }
        NotchAction::WaterSub => {
            let step = ctx.state.settings.water_bottle_ml.max(50);
            ctx.state.settings.water_consumed_ml = ctx.state.settings.water_consumed_ml.saturating_sub(step);
            save_state(&ctx.state);
            ctx.compact_dirty = true;
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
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
        NotchAction::TodoStartAdd | NotchAction::TodoFocusInput => {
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
        NotchAction::TodoCycleTime => {
            let slots = ["09:00-10:00", "13:00-14:00", "16:00-17:00", "20:00-21:00", "All day"];
            let idx = slots.iter().position(|s| *s == ctx.rt.todo_draft_time).unwrap_or(0);
            ctx.rt.todo_draft_time = slots[(idx + 1) % slots.len()].into();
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
            ctx.rt.todo_show_calendar = !ctx.rt.todo_show_calendar;
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
        }
        NotchAction::TodoAddQuick => {
            let text = ctx.rt.todo_draft.trim().to_string();
            let title = if text.is_empty() { format!("Task #{}", ctx.state.todos.len() + 1) } else { text };
            let now_lbl = LocalDateTime::now().format_hhmm();
            ctx.state.todos.insert(
                0,
                TodoItem {
                    title,
                    is_done: false,
                    time_label: if ctx.rt.todo_draft_time.is_empty() { now_lbl } else { ctx.rt.todo_draft_time.clone() },
                    is_daily: ctx.rt.todo_draft_daily,
                },
            );
            ctx.rt.todo_page_offset = 0;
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
            ctx.rt.shelf_tab_clipboard = false;
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
        }
        NotchAction::ShelfTabClipboard => {
            ctx.rt.shelf_tab_clipboard = true;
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
            ctx.rt.is_pinned = true;
            ctx.sm.is_pinned = true;
            ctx.rt.tools_focused = true;
            ctx.keyboard_focused = true;
            focus_change = Some(true);
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
        }
        NotchAction::ToolsPreset(expr) => {
            ctx.rt.tools_input = expr.clone();
            ctx.rt.tools_result = services::evaluate_smart_input(&expr).unwrap_or_default();
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
        }
        NotchAction::ToolsTranslate => {
            let txt = ctx.rt.tools_input.trim().to_string();
            if txt.is_empty() {
                show_hud_pill(ctx, "Type text to translate first");
            } else {
                let low = txt.to_lowercase();
                let (from, to) = if low.contains("apa") || low.contains("tidak") || low.contains("saya") {
                    ("id", "en")
                } else {
                    ("en", "id")
                };
                ctx.rt.ask_loading = true;
                ctx.rt.tools_result = "Translating...".into();
                ctx.page_dirty = true;
                sync_dirty_surfaces(ctx);
                let hwnd_val = ctx.hwnd.0 as isize;
                std::thread::spawn(move || {
                    let res = services::translate_online(&txt, from, to);
                    if let Ok(mut g) = PENDING_TRANSLATE.get_or_init(|| Mutex::new(None)).lock() {
                        *g = Some(res);
                    }
                    unsafe {
                        let _ = PostMessageW(HWND(hwnd_val as *mut _), WM_TRANSLATE_DONE, WPARAM(0), LPARAM(0));
                    }
                });
            }
        }
        NotchAction::ToolsCopyResult => {
            let res = ctx.rt.tools_result.trim();
            if res.is_empty() || res.starts_with("Math, units, FX") {
                show_hud_pill(ctx, "Nothing to copy");
            } else {
                services::write_clipboard_text(res);
                show_hud_pill(ctx, "Copied result");
            }
        }
        NotchAction::CalendarAddQuick => {
            let next_h = (LocalDateTime::now().hour + 1) % 24;
            ctx.state.events.push(CalendarEventItem {
                title: format!("Focus Session {}", ctx.state.events.len() + 1),
                time_label: format!("{:02}:00 - {:02}:30", next_h, next_h),
                source: "Local".into(),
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
    let new_dpi = unsafe { (GetDpiForWindow(ctx.hwnd).max(96) as f32) / 96.0 };
    let new_size_scale = ctx.state.settings.scale_multiplier_for_monitor(mon.width(), new_dpi);
    ctx.monitor = mon;
    ctx.clock.set_monitor_refresh_hz(mon.refresh_hz);

    if (new_dpi - ctx.dpi_scale).abs() > 0.01 || (new_size_scale - ctx.size_scale).abs() > 0.005 {
        let old_scale = ctx.size_scale;
        ctx.dpi_scale = new_dpi;
        ctx.size_scale = new_size_scale;
        ctx.sm.set_size_scale_target(new_size_scale);
        let _ = position_fixed_window(ctx.hwnd, mon, new_dpi, new_size_scale);
        let _ = ctx.comp.update_dpi_and_scale(&ctx.gfx, new_dpi, new_size_scale);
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
        if (0..=23).contains(&h) && (0..=59).contains(&m) {
            Some(h * 60 + m)
        } else {
            None
        }
    };
    if let Some((a, b)) = label.split_once('-') {
        let start = parse_hhmm(a)?;
        let end = parse_hhmm(b);
        Some((start, end))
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
        for todo in ctx.state.todos.clone() {
            if todo.is_done {
                continue;
            }
            if let Some((start_min, end_opt)) = parse_todo_time_range(&todo.time_label) {
                if ctx.state.settings.todo_notify_start && now_min == start_min {
                    let k = format!("{date_key}:s:{}:{}", todo.title, start_min);
                    if ctx.last_todo_alert_keys.insert(k) {
                        services::play_reminder_chime(ctx.state.settings.reminder_sounds);
                        show_hud_pill(ctx, format!("Task starting: {}", todo.title));
                    }
                }
                if ctx.state.settings.todo_notify_end {
                    if let Some(end_min) = end_opt {
                        if now_min == end_min {
                            let k = format!("{date_key}:e:{}:{}", todo.title, end_min);
                            if ctx.last_todo_alert_keys.insert(k) {
                                services::play_reminder_chime(ctx.state.settings.reminder_sounds);
                                show_hud_pill(ctx, format!("Time up ({}m snooze): {}", snooze, todo.title));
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
            show_hud_pill(ctx, "Hydration reminder: drink water");
        }
    }

    let sched = services::compute_prayer_times(
        ctx.state.settings.prayer_lat,
        ctx.state.settings.prayer_lon,
        &ctx.state.settings.prayer_method,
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
        let ox = (520.0 - exp_g.w) * 0.5;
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
        WM_DPICHANGED => {
            let new_dpi = (wparam.0 & 0xFFFF) as u32;
            let new_scale = (new_dpi.max(96) as f32) / 96.0;
            APP.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(ref mut ctx) = *b {
                        let sz = ctx.state.settings.scale_multiplier_for_monitor(ctx.monitor.width(), new_scale);
                        ctx.dpi_scale = new_scale;
                        ctx.size_scale = sz;
                        ctx.sm.set_size_scale_target(sz);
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
                                ctx.comp.animate_root_opacity(0.0);
                                set_empty_hit_region(hwnd);
                            } else if !fs && ctx.sm.fullscreen_hidden {
                                ctx.sm.fullscreen_hidden = false;
                                ensure_topmost(hwnd);
                                ctx.comp.animate_root_opacity(1.0);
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
                                if ctx.rt.tools_focused {
                                    ctx.rt.tools_focused = false;
                                    ctx.page_dirty = true;
                                    sync_dirty_surfaces(ctx);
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
                                        ctx.state.focus_minutes_today += ctx.state.settings.pomodoro_work_min;
                                        save_state(&ctx.state);
                                        show_hud_pill(ctx, "Focus complete · Take a break");
                                    } else {
                                        show_hud_pill(ctx, "Break finished");
                                    }
                                    ctx.rt.pomo_remaining_sec = ctx.rt.pomo_total_sec;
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
                            if !ctx.rt.is_pinned
                                && ctx.sm.is_expanded()
                                && ctx.dragging_volume.is_none()
                                && ctx.dragging_scrub.is_none()
                                && !ctx.sm.scrub_active
                            {
                                ctx.rt.todo_adding = false;
                                ctx.rt.tools_focused = false;
                                ctx.hovered_hit_idx = None;
                                ctx.sm.collapse();
                                sync_compact_kind_animated(ctx);
                                sync_lyrics_timer(ctx);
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
                                let new_exp = compute_expanded_kind(&ctx.state, &ctx.rt);
                                ctx.sm.morph_expanded(new_exp, false);
                                let exp_g = expanded_geom(new_exp);
                                let ox = (520.0 - exp_g.w) * 0.5;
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
                            if ctx.state.settings.popup_battery {
                                let (pct, charging, has_bat) = services::get_battery_status();
                                if has_bat {
                                    if charging != ctx.last_ac_charging {
                                        ctx.last_ac_charging = charging;
                                        show_hud_kind(
                                            ctx,
                                            HudKind::Toggle {
                                                icon: icons::LIGHTNING,
                                                label: if charging { "Charging".into() } else { format!("On battery · {pct}%") },
                                                on: charging,
                                            },
                                        );
                                    } else if !charging && pct <= 20 && !ctx.last_low_battery_warned {
                                        ctx.last_low_battery_warned = true;
                                        show_hud_pill(ctx, format!("Low battery ({pct}%)"));
                                    } else if charging || pct > 25 {
                                        ctx.last_low_battery_warned = false;
                                    }
                                }
                            }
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
                            if ctx.state.settings.hud_brightness {
                                if let Some(br) = services::get_display_brightness_pct() {
                                    if ctx.last_brightness_pct.is_some_and(|prev| (prev as i32 - br as i32).abs() >= 2) {
                                        show_hud_kind(ctx, HudKind::Brightness { pct: br });
                                    }
                                    ctx.last_brightness_pct = Some(br);
                                }
                            }
                            if ctx.state.settings.popup_bluetooth {
                                if let Some(dev_id) = services::get_default_audio_output_id() {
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
                            if ctx.sm.is_expanded()
                                && ctx.rt.active_page == "Music"
                                && ctx.rt.is_playing
                                && ctx.dragging_scrub.is_none()
                            {
                                dirty = true;
                            }
                            if ctx.dragging_volume.is_none() {
                                let (vol, muted) = services::get_master_volume();
                                if vol != ctx.rt.volume_pct || muted != ctx.rt.muted {
                                    let changed_big = (vol - ctx.rt.volume_pct).abs() >= 2 || muted != ctx.rt.muted;
                                    ctx.rt.volume_pct = vol;
                                    ctx.rt.muted = muted;
                                    dirty = true;
                                    if changed_big && ctx.state.settings.hud_volume && !ctx.sm.is_expanded() {
                                        show_hud_kind(ctx, HudKind::Volume { pct: vol, muted });
                                    }
                                }
                            }
                            if dirty {
                                ctx.compact_dirty = true;
                                ctx.page_dirty = true;
                                sync_dirty_surfaces(ctx);
                            }
                        }
                    }
                });
            } else if id == TIMER_NOTIF_POLL {
                let want = APP.with(|cell| {
                    cell.try_borrow()
                        .ok()
                        .and_then(|b| b.as_ref().map(|c| c.state.settings.show_notifications && c.state.settings.show_hud_pills))
                        .unwrap_or(false)
                });
                if want {
                    let hwnd_val = hwnd.0 as isize;
                    services::poll_latest_windows_notification_bg(move |res| {
                        if let Some(payload) = res {
                            if let Ok(mut g) = PENDING_NOTIF.get_or_init(|| Mutex::new(None)).lock() {
                                *g = Some(payload);
                            }
                            let _ = PostMessageW(HWND(hwnd_val as *mut _), WM_NOTIF_POLLED, WPARAM(0), LPARAM(0));
                        }
                    });
                }
            } else if id == TIMER_TRANSLATE_DEBOUNCE {
                let _ = KillTimer(hwnd, TIMER_TRANSLATE_DEBOUNCE);
                let hwnd_val = hwnd.0 as isize;
                let inp_opt = APP.with(|cell| {
                    cell.try_borrow().ok().and_then(|b| {
                        b.as_ref().and_then(|ctx| {
                            let t = ctx.rt.tools_input.trim();
                            if ctx.rt.active_page == "Tools" && !t.is_empty() && services::evaluate_smart_input(t).is_none() {
                                Some((t.to_string(), ctx.state.settings.gemini_api_key.clone()))
                            } else {
                                None
                            }
                        })
                    })
                });
                if let Some((txt, api_key)) = inp_opt {
                    if !api_key.trim().is_empty() && txt.contains(' ') {
                        APP.with(|c| {
                            if let Ok(mut b) = c.try_borrow_mut() {
                                if let Some(ref mut ctx) = *b {
                                    ctx.rt.ask_loading = true;
                                    ctx.page_dirty = true;
                                    sync_dirty_surfaces(ctx);
                                }
                            }
                        });
                        services::ask_gemini_bg(api_key, txt, move |res| {
                            if let Ok(mut g) = PENDING_GEMINI.get_or_init(|| Mutex::new(None)).lock() {
                                *g = Some(res);
                            }
                            let _ = PostMessageW(HWND(hwnd_val as *mut _), WM_GEMINI_DONE, WPARAM(0), LPARAM(0));
                        });
                    } else {
                        std::thread::spawn(move || {
                            let low = txt.to_lowercase();
                            let (from, to) = if low.contains("apa") || low.contains("tidak") || low.contains("saya") {
                                ("id", "en")
                            } else {
                                ("en", "id")
                            };
                            let res = services::translate_online(&txt, from, to);
                            if let Ok(mut g) = PENDING_TRANSLATE.get_or_init(|| Mutex::new(None)).lock() {
                                *g = Some(res);
                            }
                            let _ = PostMessageW(HWND(hwnd_val as *mut _), WM_TRANSLATE_DONE, WPARAM(0), LPARAM(0));
                        });
                    }
                }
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
                                    ctx.rt.lyric_index = idx;
                                    ctx.compact_dirty = true;
                                    ctx.page_dirty = true;
                                    if !ctx.sm.is_expanded() && ctx.sm.compact_kind == CompactKind::Lyrics {
                                        sync_compact_kind_animated(ctx);
                                    }
                                    sync_dirty_surfaces(ctx);
                                }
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
                        let new_dots_hov = ctx.sm.is_expanded() && ly >= exp_h - 28.0 && ly <= exp_h + 2.0;
                        if new_dots_hov != ctx.rt.dots_hovered {
                            ctx.rt.dots_hovered = new_dots_hov;
                            ctx.sm.set_dots_hovered(new_dots_hov);
                            start_animation(ctx);
                        }

                        if ctx.sm.is_expanded() {
                            let new_hov = ctx.hits.iter().position(|h| h.contains(lx, ly));
                            if new_hov != ctx.hovered_hit_idx {
                                ctx.hovered_hit_idx = new_hov;
                                ctx.page_dirty = true;
                                sync_dirty_surfaces(ctx);
                            }
                        }

                        if !ctx.sm.is_expanded() && ctx.state.settings.open_trigger == "Hover" {
                            let exp = compute_expanded_kind(&ctx.state, &ctx.rt);
                            ctx.sm.expand(exp);
                            ctx.page_dirty = true;
                            ctx.blur_dirty = true;
                            sync_dirty_surfaces(ctx);
                            sync_lyrics_timer(ctx);
                            start_animation(ctx);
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
            APP.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(ref mut ctx) = *b {
                        ctx.mouse_tracked = false;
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
                        if ctx.hovered_hit_idx.take().is_some() {
                            ctx.page_dirty = true;
                            sync_dirty_surfaces(ctx);
                        }
                        if !ctx.rt.is_pinned && ctx.sm.is_expanded() {
                            SetTimer(hwnd, TIMER_COLLAPSE, HOVER_CLOSE_DELAY_MS, None);
                        }
                    }
                }
            });
            return LRESULT(0);
        }
        WM_LBUTTONDOWN => {
            let px = (lparam.0 & 0xFFFF) as i16 as f32;
            let py = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            let mut need_capture = false;
            let mut focus_change: Option<bool> = None;
            APP.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(ref mut ctx) = *b {
                        if !ctx.sm.is_expanded() {
                            focus_change = handle_notch_action(ctx, NotchAction::ToggleExpand);
                            return;
                        }
                        let (lx, ly) = window_px_to_page_dip(ctx, px, py);
                        ctx.rt.hover_x = lx;
                        ctx.rt.hover_y = ly;
                        let act = ctx.hits.iter().find(|h| h.contains(lx, ly)).map(|h| h.action.clone());
                        if let Some(action) = act {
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
            let mut need_release = false;
            let mut shelf_open_idx: Option<usize> = None;
            APP.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(ref mut ctx) = *b {
                        let was_vol = ctx.dragging_volume.take().is_some();
                        let was_scrub = ctx.dragging_scrub.take().is_some();
                        let was_shelf = ctx.pending_shelf_drag.take();
                        if msg == WM_LBUTTONUP && (was_vol || was_scrub || was_shelf.is_some()) {
                            need_release = true;
                        }
                        if was_scrub {
                            if let Some(ratio) = ctx.rt.scrub_preview_ratio.take() {
                                if ctx.rt.track_duration_sec > 0.5 {
                                    let target_sec = (ratio as f64) * ctx.rt.track_duration_sec;
                                    ctx.rt.track_pos_sec = target_sec;
                                    ctx.rt.track_pos_updated = Instant::now();
                                    services::media_seek(target_sec);
                                }
                                ctx.page_dirty = true;
                                sync_dirty_surfaces(ctx);
                            }
                        }
                        if msg == WM_LBUTTONUP {
                            if let Some((idx, _, _)) = was_shelf {
                                shelf_open_idx = Some(idx);
                            }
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
            if vk == 0x1B {
                let mut focus_change: Option<bool> = None;
                APP.with(|cell| {
                    if let Ok(mut b) = cell.try_borrow_mut() {
                        if let Some(ref mut ctx) = *b {
                            if ctx.rt.active_page == "Todo" && ctx.rt.todo_adding {
                                focus_change = handle_notch_action(ctx, NotchAction::TodoCancelAdd);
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
            }
        }
        WM_CHAR => {
            if let Some(ch) = char::from_u32(wparam.0 as u32) {
                let mut focus_change: Option<bool> = None;
                let mut launch_gemini: Option<(String, String)> = None;
                APP.with(|cell| {
                    if let Ok(mut b) = cell.try_borrow_mut() {
                        if let Some(ref mut ctx) = *b {
                            if !ctx.sm.is_expanded() {
                                return;
                            }
                            if ctx.rt.active_page == "Todo" && ctx.rt.todo_adding {
                                if ch == '\x08' {
                                    ctx.rt.todo_draft.pop();
                                } else if ch == '\x1B' {
                                    focus_change = handle_notch_action(ctx, NotchAction::TodoCancelAdd);
                                    return;
                                } else if ch == '\r' || ch == '\n' {
                                    focus_change = handle_notch_action(ctx, NotchAction::TodoAddQuick);
                                    return;
                                } else if !ch.is_control() {
                                    ctx.rt.todo_draft.push(ch);
                                }
                                ctx.page_dirty = true;
                                sync_dirty_surfaces(ctx);
                            } else if ctx.rt.active_page == "Tools" {
                                if ch == '\x08' {
                                    ctx.rt.tools_input.pop();
                                } else if ch == '\r' || ch == '\n' {
                                    let _ = KillTimer(hwnd, TIMER_TRANSLATE_DEBOUNCE);
                                    let t = ctx.rt.tools_input.trim().to_string();
                                    if let Some(res) = services::evaluate_smart_input(&t) {
                                        ctx.rt.tools_result = res;
                                    } else if !ctx.state.settings.gemini_api_key.trim().is_empty() && !t.is_empty() {
                                        ctx.rt.ask_loading = true;
                                        ctx.rt.tools_result = "Asking Gemini...".into();
                                        launch_gemini = Some((ctx.state.settings.gemini_api_key.clone(), t));
                                    } else if !t.is_empty() {
                                        ctx.rt.tools_result = "Translating...".into();
                                        SetTimer(hwnd, TIMER_TRANSLATE_DEBOUNCE, 10, None);
                                    }
                                } else if !ch.is_control() {
                                    ctx.rt.tools_input.push(ch);
                                }
                                if launch_gemini.is_none() && ch != '\r' && ch != '\n' {
                                    if let Some(res) = services::evaluate_smart_input(&ctx.rt.tools_input) {
                                        let _ = KillTimer(hwnd, TIMER_TRANSLATE_DEBOUNCE);
                                        ctx.rt.tools_result = res;
                                    } else if !ctx.rt.tools_input.trim().is_empty() {
                                        ctx.rt.tools_result = if ctx.state.settings.gemini_api_key.trim().is_empty() {
                                            "Translating...".into()
                                        } else {
                                            "Press Enter to ask Gemini...".into()
                                        };
                                        SetTimer(hwnd, TIMER_TRANSLATE_DEBOUNCE, 420, None);
                                    } else {
                                        let _ = KillTimer(hwnd, TIMER_TRANSLATE_DEBOUNCE);
                                        ctx.rt.tools_result = "Math, units, FX, translation, or Ask Gemini...".into();
                                    }
                                }
                                ctx.page_dirty = true;
                                sync_dirty_surfaces(ctx);
                            }
                        }
                    }
                });
                if let Some((key, prompt)) = launch_gemini {
                    let hwnd_val = hwnd.0 as isize;
                    services::ask_gemini_bg(key, prompt, move |res| {
                        if let Ok(mut g) = PENDING_GEMINI.get_or_init(|| Mutex::new(None)).lock() {
                            *g = Some(res);
                        }
                        let _ = PostMessageW(HWND(hwnd_val as *mut _), WM_GEMINI_DONE, WPARAM(0), LPARAM(0));
                    });
                }
                if let Some(f) = focus_change {
                    set_notch_keyboard_focusable(hwnd, f);
                }
            }
            return LRESULT(0);
        }
        WM_SHELF_DRAG_ENTER => {
            APP.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(ref mut ctx) = *b {
                        ctx.rt.shelf_tab_clipboard = false;
                        if ctx.sm.is_expanded() {
                            switch_page_animated(ctx, "Shelf".into());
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
        WM_SHELF_DROPPED => {
            let added = ole_dnd::take_dropped_paths();
            if !added.is_empty() {
                APP.with(|cell| {
                    if let Ok(mut b) = cell.try_borrow_mut() {
                        if let Some(ref mut ctx) = *b {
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
                        }
                    }
                });
            }
            return LRESULT(0);
        }
        WM_CLIPBOARDUPDATE => {
            if let Some(txt) = services::read_clipboard_text() {
                let trimmed = txt.trim().to_string();
                if !trimmed.is_empty() {
                    APP.with(|cell| {
                        if let Ok(mut b) = cell.try_borrow_mut() {
                            if let Some(ref mut ctx) = *b {
                                let max_items = ctx.state.settings.max_clipboard_items.max(5);
                                let now_lbl = LocalDateTime::now().format_hhmm();
                                ctx.state.clipboard_history.retain(|c| c.text != trimmed);
                                ctx.state.clipboard_history.insert(0, ClipboardEntry { text: trimmed, time_label: now_lbl, is_pinned: false });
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
                                show_hud_pill(ctx, "OCR copied to clipboard");
                            }
                        }
                    }
                });
            }
            return LRESULT(0);
        }
        WM_TRANSLATE_DONE | WM_GEMINI_DONE => {
            let lock = if msg == WM_GEMINI_DONE { &PENDING_GEMINI } else { &PENDING_TRANSLATE };
            if let Some(res) = lock.get_or_init(|| Mutex::new(None)).lock().ok().and_then(|mut g| g.take()) {
                APP.with(|cell| {
                    if let Ok(mut b) = cell.try_borrow_mut() {
                        if let Some(ref mut ctx) = *b {
                            ctx.rt.ask_loading = false;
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
            if let Some((app, title, body)) = PENDING_NOTIF
                .get_or_init(|| Mutex::new(None))
                .lock()
                .ok()
                .and_then(|mut g| g.take())
            {
                APP.with(|cell| {
                    if let Ok(mut b) = cell.try_borrow_mut() {
                        if let Some(ref mut ctx) = *b {
                            if ctx.state.settings.show_notifications {
                                let show_prev = ctx.state.settings.show_message_preview;
                                show_hud_kind(
                                    ctx,
                                    HudKind::Notification {
                                        app,
                                        title: if show_prev { title } else { String::new() },
                                        body: if show_prev { body } else { "New notification".into() },
                                    },
                                );
                            }
                        }
                    }
                });
            }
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
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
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
                        ctx.settings_widget_right,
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
                        ctx.settings_widget_right,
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
            ctx.settings_tab = t;
            ctx.settings_scroll_y = 0.0;
            ctx.settings_focus = None;
            ctx.settings_hover_idx = None;
        }
        SettingsAction::SetWidgetSlot(right) => {
            ctx.settings_widget_right = right;
        }
        SettingsAction::SelectWidget(choice) => {
            if ctx.settings_widget_right {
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
                    ctx.state.settings.gemini_api_key = key;
                    save_state(&ctx.state);
                    show_hud_pill(ctx, "Gemini API key saved");
                } else {
                    show_hud_pill(ctx, "Clipboard key looks too short");
                }
            } else {
                show_hud_pill(ctx, "Clipboard is empty");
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
            if apply_settings_action(&mut ctx.state, &other) {
                ctx.state.settings.ensure_valid_pages();
                if !ctx.state.settings.enabled_pages.iter().any(|p| p.eq_ignore_ascii_case(&ctx.rt.active_page)) {
                    ctx.rt.active_page = ctx.state.settings.enabled_pages[0].clone();
                }
                if !ctx.state.settings.show_lyrics {
                    ctx.rt.show_lyrics_inline = false;
                }
                if matches!(other, SettingsAction::SetTrigger(ref t) if t == "Hover") {
                    ctx.rt.is_pinned = false;
                    ctx.sm.is_pinned = false;
                }
                if matches!(other, SettingsAction::CyclePrayerCity) {
                    services::refresh_weather_bg(ctx.state.settings.prayer_lat, ctx.state.settings.prayer_lon);
                }
                sync_pomo_duration_from_settings(&ctx.state, &mut ctx.rt);
                sync_display_and_refresh(ctx);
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
                            outcome = run_settings_action(ctx, action);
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
        let m1 = services::to_wide_null("Open / Close Notch");
        let m2 = services::to_wide_null("Ask Intip (Ctrl+Alt+Space)");
        let m3 = services::to_wide_null("Smart Screen OCR (Ctrl+Alt+T)");
        let m4 = services::to_wide_null("Settings...");
        let m5 = services::to_wide_null("Quit Intip");
        let _ = AppendMenuW(menu, MF_STRING, MENU_TOGGLE, PCWSTR(m1.as_ptr()));
        let _ = AppendMenuW(menu, MF_STRING, MENU_TOOLS, PCWSTR(m2.as_ptr()));
        let _ = AppendMenuW(menu, MF_STRING, MENU_OCR, PCWSTR(m3.as_ptr()));
        let _ = AppendMenuW(menu, MF_STRING, MENU_SETTINGS, PCWSTR(m4.as_ptr()));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, MENU_QUIT, PCWSTR(m5.as_ptr()));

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
}
