#![windows_subsystem = "windows"]

mod anim;
mod gpu;
mod model;
mod notch;
mod platform;
mod render;
mod services;
mod settings_ui;
mod ui;

use chrono::{Local, Timelike};
use gpu::GpuSurface;
use model::{load_state, save_state, AppState, CalendarEventItem, ClipboardEntry, LyricLine, ShelfItem, TodoItem};
use notch::geometry::{CompactKind, ExpandedKind, NotchGeom};
use notch::state::{NotchStateMachine, HOVER_CLOSE_DELAY_MS};
use platform::compositor::NotchCompositor;
use platform::frame_clock::FrameClock;
use platform::gfx::GfxDevice;
use platform::window::{
    acquire_single_instance, apply_notch_hit_region, apply_win11_window_chrome,
    create_fixed_notch_window, ensure_topmost, fixed_win_size_dip, init_dpi_awareness,
    install_foreground_hook, is_fullscreen_active, position_fixed_window, selected_monitor,
    set_empty_hit_region, uninstall_foreground_hook, MonitorRect,
};
use render::{
    draw_compact_surface, draw_expanded_surface, draw_offscreen_state, HitRegion, NotchAction,
    NotchRuntime,
};
use settings_ui::{apply_settings_action, render_settings_window, SettingsAction, SettingsHit};
use std::cell::RefCell;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::System::DataExchange::{AddClipboardFormatListener, RemoveClipboardFormatListener};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Accessibility::HWINEVENTHOOK;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, ReleaseCapture, SetCapture, TrackMouseEvent, UnregisterHotKey, MOD_ALT,
    MOD_CONTROL, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows::Win32::UI::Shell::{
    DragAcceptFiles, DragFinish, DragQueryFileW, ShellExecuteW, Shell_NotifyIconW, HDROP,
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    DispatchMessageW, GetClientRect, GetCursorPos, KillTimer, LoadCursorW, LoadIconW,
    MsgWaitForMultipleObjectsEx, PeekMessageW, PostMessageW, PostQuitMessage, RegisterClassExW,
    SetForegroundWindow, SetTimer, ShowWindow, TrackPopupMenu, TranslateMessage, CW_USEDEFAULT,
    IDC_ARROW, IDI_APPLICATION, MA_NOACTIVATE, MF_SEPARATOR, MF_STRING, MSG, MWMO_INPUTAVAILABLE,
    PM_REMOVE, QS_ALLINPUT, SW_SHOW, TPM_BOTTOMALIGN, TPM_LEFTALIGN, WM_APP, WM_CHAR,
    WM_CLIPBOARDUPDATE, WM_CLOSE, WM_COMMAND, WM_DESTROY, WM_DPICHANGED, WM_DROPFILES, WM_HOTKEY,
    WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_MOUSEWHEEL,
    WM_PAINT, WM_QUIT, WM_RBUTTONUP, WM_SIZE, WM_TIMER, WNDCLASSEXW, WS_CAPTION,
    WS_EX_NOREDIRECTIONBITMAP, WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU,
};

const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_DISPLAYCHANGE: u32 = 0x007E;
const WM_CAPTURECHANGED: u32 = 0x0215;
const TIMER_MINUTE: usize = 1;
const TIMER_POMO_SEC: usize = 2;
const TIMER_COLLAPSE: usize = 3;
const TIMER_HUD_HIDE: usize = 4;
const TIMER_MEDIA_POLL: usize = 5;
const TIMER_LYRICS_TICK: usize = 6;

const WM_TRAY: u32 = WM_APP + 10;
const WM_OCR_DONE: u32 = WM_APP + 11;
const WM_FG_CHANGED: u32 = WM_APP + 12;
const WM_MEDIA_UPDATED: u32 = WM_APP + 13;
const WM_LYRICS_UPDATED: u32 = WM_APP + 14;
const WM_ICS_UPDATED: u32 = WM_APP + 15;

static PENDING_OCR: OnceLock<Mutex<Option<String>>> = OnceLock::new();
static PENDING_LYRICS: OnceLock<Mutex<Option<(String, String, Vec<LyricLine>)>>> = OnceLock::new();
static PENDING_ICS: OnceLock<Mutex<Option<Vec<CalendarEventItem>>>> = OnceLock::new();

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
    settings_gpu: Option<GpuSurface>,
    state: AppState,
    rt: NotchRuntime,
    sm: NotchStateMachine,
    hits: Vec<HitRegion>,
    settings_hits: Vec<SettingsHit>,
    settings_tab: usize,
    mouse_tracked: bool,
    dragging_volume: Option<(f32, f32)>,
    last_caps: bool,
    last_water_reminder: Instant,
    last_prayer_trigger_key: String,
    last_prayer_early_key: String,
    compact_dirty: bool,
    page_dirty: bool,
    blur_dirty: bool,
    region_in_motion: bool,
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
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }

    // ==================== DETERMINISTIC OFFSCREEN SCREENSHOT MODE ====================
    // Renders the requested notch state cleanly via D2D + DirectWrite without stealing focus!
    if let Some(out_path) = screenshot_path {
        let mut state = load_state();
        if let Some(st) = screenshot_style {
            state.settings.notch_style = if st == "floating" { "Floating".into() } else { "Classic".into() };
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
                (false, CompactKind::Media, notch::geometry::GEOM_COMPACT_MEDIA)
            }
            "expanded" => {
                rt.show_lyrics_inline = false;
                (true, CompactKind::Media, notch::geometry::GEOM_EXPANDED_STANDARD)
            }
            _ => {
                // Default "lyrics": expanded Music + synced lyrics showcase (520 x 202)
                rt.show_lyrics_inline = true;
                rt.active_page = "Music".into();
                (true, CompactKind::Media, notch::geometry::GEOM_EXPANDED_LYRICS)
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
        unsafe { CoUninitialize(); }
        std::process::exit(0);
    }

    // ==================== LIVE SINGLE-INSTANCE NOTCH MODE ====================
    let single_mutex = match acquire_single_instance() {
        Some(h) => h,
        None => {
            unsafe { CoUninitialize(); }
            std::process::exit(0);
        }
    };

    let state = load_state();
    let mut rt = NotchRuntime::new(&state, false);
    let (vol, muted) = services::get_master_volume();
    rt.volume_pct = vol;
    rt.muted = muted;
    services::refresh_weather_bg(state.settings.prayer_lat, state.settings.prayer_lon);
    services::refresh_currency_rates_bg();

    let initial_compact = compute_compact_kind(&state, &rt);
    let initial_expanded = compute_expanded_kind(&state, &rt);
    let sm = NotchStateMachine::new(false, initial_compact, initial_expanded);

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

    let init_size_scale = state.settings.scale_multiplier();
    let monitor = selected_monitor(state.settings.selected_display_index);
    let (hwnd, dpi_scale, _px_w, _px_h) =
        create_fixed_notch_window(&notch_cls, hinstance, monitor, init_size_scale, false)
            .expect("Failed to create fixed Intip notch window");

    MAIN_HWND.with(|h| *h.borrow_mut() = hwnd);

    let gfx = GfxDevice::new().expect("Failed to initialize Direct3D11/Direct2D");
    let mut comp = NotchCompositor::new(hwnd, &gfx, dpi_scale, init_size_scale)
        .expect("Failed to initialize Windows.UI.Composition");
    let mut clock = FrameClock::new().expect("Failed to create high-resolution waitable timer");
    clock.set_monitor_refresh_hz(monitor.refresh_hz);

    comp.apply_backdrop_style(state.settings.frosted_glass, state.settings.glass_tint, &state.settings.theme_style);
    comp.set_equalizer_playing(rt.is_playing, initial_compact != CompactKind::Minimal);

    let perf_log = perf_log_path.and_then(|p| {
        if let Some(parent) = p.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let mut f = OpenOptions::new().create(true).write(true).truncate(true).open(p).ok()?;
        let _ = writeln!(f, "t_ms,dt_ms,open,w,h,r");
        Some(f)
    });

    let ics_url_init = state.settings.calendar_ics_url.clone();
    let mut ctx = AppCtx {
        hwnd,
        settings_hwnd: HWND::default(),
        monitor,
        dpi_scale,
        size_scale: init_size_scale,
        gfx,
        comp,
        clock,
        settings_gpu: None,
        state,
        rt,
        sm,
        hits: Vec::new(),
        settings_hits: Vec::new(),
        settings_tab: 0,
        mouse_tracked: false,
        dragging_volume: None,
        last_caps: services::is_caps_lock_on(),
        last_water_reminder: Instant::now(),
        last_prayer_trigger_key: String::new(),
        last_prayer_early_key: String::new(),
        compact_dirty: true,
        page_dirty: true,
        blur_dirty: true,
        region_in_motion: false,
        perf_log,
    };

    // Draw initial cached surfaces once and set exact click-through region
    sync_dirty_surfaces(&mut ctx);
    apply_compositor_frame(&mut ctx);
    update_settled_hit_region(&ctx);

    APP.with(|cell| *cell.borrow_mut() = Some(ctx));

    let fg_hook = install_foreground_hook(fg_event_hook);
    unsafe {
        DragAcceptFiles(hwnd, true);
        let _ = AddClipboardFormatListener(hwnd);
        let _ = RegisterHotKey(hwnd, HOTKEY_TOOLS, MOD_CONTROL | MOD_ALT, 0x20);
        let _ = RegisterHotKey(hwnd, HOTKEY_OCR, MOD_CONTROL | MOD_ALT, 0x54);
        add_tray_icon(hwnd);
        schedule_minute_timer(hwnd);
        SetTimer(hwnd, TIMER_MEDIA_POLL, 2500, None);
    }
    trigger_smtc_poll(hwnd);
    if !ics_url_init.is_empty() {
        trigger_ics_sync(hwnd, ics_url_init);
    }

    if open_settings_on_launch {
        open_settings_window();
    }

    // ==================== EVENT-DRIVEN + VBLANK-ALIGNED MAIN LOOP (~0% IDLE CPU) ====================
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

        // Tick spring ONLY when FrameClock fired (0 ticks while idle!)
        APP.with(|cell| {
            if let Some(ref mut ctx) = *cell.borrow_mut() {
                if ctx.clock.running() && (timer_woke || ctx.clock.fired()) {
                    let dt = ctx.clock.dt();
                    let fast = ctx.state.settings.animation_speed == "Fast";
                    let (settled, slide_finished) = ctx.sm.step(dt, fast);

                    if slide_finished {
                        ctx.comp.swap_pages();
                        ctx.page_dirty = true;
                        ctx.blur_dirty = true;
                    }

                    sync_dirty_surfaces(ctx);
                    apply_compositor_frame(ctx);

                    if let Some(ref mut f) = ctx.perf_log {
                        let g = ctx.sm.current_geom(ctx.state.settings.scale_multiplier());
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
        });
    }

    uninstall_foreground_hook(fg_hook);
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
        CoUninitialize();
    }
    std::process::exit(0);
}

fn compute_compact_kind(state: &AppState, rt: &NotchRuntime) -> CompactKind {
    if rt.hud_message.is_some() {
        CompactKind::Hud
    } else if rt.is_playing {
        CompactKind::Media
    } else if state.settings.minimal_notch {
        CompactKind::Minimal
    } else {
        CompactKind::Idle
    }
}

fn compute_expanded_kind(state: &AppState, rt: &NotchRuntime) -> ExpandedKind {
    if rt.active_page == "Music" && rt.show_lyrics_inline && state.settings.show_lyrics {
        ExpandedKind::Lyrics
    } else {
        ExpandedKind::Standard
    }
}

fn start_animation(ctx: &mut AppCtx) {
    if !ctx.region_in_motion {
        ctx.region_in_motion = true;
        update_union_hit_region(ctx);
    }
    ctx.clock.start();
}

/// Redraws ONLY surfaces marked dirty — NEVER runs during idle spring ticks!
fn sync_dirty_surfaces(ctx: &mut AppCtx) {
    let eff = ctx.comp.effective_scale();
    if ctx.compact_dirty {
        ctx.compact_dirty = false;
        let g = notch::geometry::compact_geom(ctx.sm.compact_kind);
        let _ = ctx.gfx.draw_to_surface(&ctx.comp.compact_surface, eff, |canvas| {
            draw_compact_surface(canvas, &ctx.state, &ctx.rt, ctx.sm.compact_kind, g.w, g.h);
        });
    }
    if ctx.page_dirty {
        ctx.page_dirty = false;
        let exp_g = notch::geometry::expanded_geom(ctx.sm.expanded_kind);
        let page_id = ctx.rt.active_page.clone();
        if let Ok(hits) = ctx.gfx.draw_to_surface(&ctx.comp.page_a_surface, eff, |canvas| {
            draw_expanded_surface(canvas, &ctx.state, &ctx.rt, &page_id, exp_g.w, exp_g.h, false)
        }) {
            ctx.hits = hits;
        }
    }
    if ctx.blur_dirty && ctx.state.settings.motion_blur {
        ctx.blur_dirty = false;
        let exp_g = notch::geometry::expanded_geom(ctx.sm.expanded_kind);
        let page_id = ctx.rt.active_page.clone();
        let _ = ctx.gfx.draw_blurred_to_surface(
            &ctx.comp.blur_surface,
            exp_g.w,
            exp_g.h,
            eff,
            6.0,
            |canvas| {
                let _ = draw_expanded_surface(canvas, &ctx.state, &ctx.rt, &page_id, exp_g.w, exp_g.h, false);
            },
        );
    }
}

/// Mutates ONLY GPU compositor properties (Size, Offset, CornerRadius, Opacity, Scale) — zero D2D redraw!
fn apply_compositor_frame(ctx: &mut AppCtx) {
    let scale = ctx.state.settings.scale_multiplier();
    let (win_w_dip, _) = fixed_win_size_dip(scale);
    let g = ctx.sm.current_geom(scale);
    let classic = ctx.state.settings.notch_style != "Floating";
    ctx.comp.set_notch_geometry(win_w_dip, g.w, g.h, g.radius, classic);
    ctx.comp.set_transition_props(
        win_w_dip,
        classic,
        ctx.sm.open_spring.pos.clamp(0.0, 1.0),
        ctx.sm.slide_spring.pos.clamp(0.0, 1.0),
        ctx.sm.slide_dir,
        ctx.state.settings.motion_blur,
        ctx.sm.sliding_pages,
    );
}

fn geom_window_rect_px(g: NotchGeom, classic: bool, dpi: f32, size_scale: f32) -> (i32, i32, i32, i32, i32) {
    let (win_w_dip, _) = fixed_win_size_dip(size_scale);
    let x_dip = (win_w_dip - g.w) * 0.5;
    let y_dip = if classic { 0.0 } else { 8.0 * size_scale };
    (
        (x_dip * dpi).round() as i32,
        (y_dip * dpi).round() as i32,
        (g.w * dpi).round() as i32,
        (g.h * dpi).round() as i32,
        (g.radius * dpi).round() as i32,
    )
}

fn update_settled_hit_region(ctx: &AppCtx) {
    if ctx.sm.fullscreen_hidden {
        set_empty_hit_region(ctx.hwnd);
        return;
    }
    let classic = ctx.state.settings.notch_style != "Floating";
    let scale = ctx.state.settings.scale_multiplier();
    let g = ctx.sm.current_geom(scale);
    let (x, y, w, h, r) = geom_window_rect_px(g, classic, ctx.dpi_scale, scale);
    let strip = classic && !ctx.sm.is_expanded();
    apply_notch_hit_region(ctx.hwnd, x, y, w, h, r, classic, strip, ctx.dpi_scale);
}

/// Union bounding box of current + target geometry during animation (only 2 SetWindowRgn calls per animation!).
fn update_union_hit_region(ctx: &AppCtx) {
    if ctx.sm.fullscreen_hidden {
        set_empty_hit_region(ctx.hwnd);
        return;
    }
    let classic = ctx.state.settings.notch_style != "Floating";
    let scale = ctx.state.settings.scale_multiplier();
    let a = ctx.sm.current_geom(scale);
    let b = ctx.sm.target_geom(scale);
    let u = NotchGeom { w: a.w.max(b.w), h: a.h.max(b.h), radius: a.radius.max(b.radius) };
    let (x, y, w, h, r) = geom_window_rect_px(u, classic, ctx.dpi_scale, scale);
    apply_notch_hit_region(ctx.hwnd, x, y, w, h, r, classic, classic, ctx.dpi_scale);
}

fn window_px_to_page_dip(ctx: &AppCtx, px: f32, py: f32) -> (f32, f32) {
    let scale = ctx.state.settings.scale_multiplier();
    let (win_w_dip, _) = fixed_win_size_dip(scale);
    let page_x = (win_w_dip - 520.0 * scale) * 0.5;
    let top_y = if ctx.state.settings.notch_style == "Floating" { 8.0 * scale } else { 0.0 };
    let dx = px / ctx.dpi_scale;
    let dy = py / ctx.dpi_scale;
    ((dx - page_x) / scale, (dy - top_y) / scale)
}

fn sync_lyrics_timer(ctx: &AppCtx) {
    let need = ctx.sm.is_expanded()
        && ctx.rt.active_page == "Music"
        && ctx.rt.show_lyrics_inline
        && ctx.state.settings.show_lyrics
        && ctx.rt.is_playing
        && ctx.rt.lyrics.len() > 1;
    unsafe {
        if need {
            SetTimer(ctx.hwnd, TIMER_LYRICS_TICK, 500, None);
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
    services::fetch_lyrics_lrclib_bg(artist, title, move |a, t, lines| {
        if let Ok(mut guard) = PENDING_LYRICS.get_or_init(|| Mutex::new(None)).lock() {
            *guard = Some((a, t, lines));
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
    let pages = &ctx.state.settings.enabled_pages;
    let old_idx = pages.iter().position(|p| p.eq_ignore_ascii_case(&ctx.rt.active_page)).unwrap_or(0);
    let new_idx = pages.iter().position(|p| p.eq_ignore_ascii_case(&new_page)).unwrap_or(0);
    let dir = if new_idx >= old_idx { 1.0 } else { -1.0 };

    ctx.rt.active_page = new_page.clone();
    let new_exp = compute_expanded_kind(&ctx.state, &ctx.rt);
    ctx.sm.morph_expanded(new_exp);

    // Draw incoming page ONCE into page_b_surface, then slide via SNAP spring (0 redraws per frame!)
    let exp_g = notch::geometry::expanded_geom(new_exp);
    let eff = ctx.comp.effective_scale();
    if let Ok(hits) = ctx.gfx.draw_to_surface(&ctx.comp.page_b_surface, eff, |canvas| {
        draw_expanded_surface(canvas, &ctx.state, &ctx.rt, &new_page, exp_g.w, exp_g.h, false)
    }) {
        ctx.hits = hits;
    }
    ctx.sm.trigger_page_slide(dir);
    sync_lyrics_timer(ctx);
    start_animation(ctx);
}

fn show_hud_pill(ctx: &mut AppCtx, msg: impl Into<String>) {
    if !ctx.state.settings.show_hud_pills {
        return;
    }
    ctx.rt.hud_message = Some(if ctx.state.settings.show_message_preview {
        msg.into()
    } else {
        "Notification".into()
    });
    ctx.sm.set_compact_kind(compute_compact_kind(&ctx.state, &ctx.rt));
    ctx.compact_dirty = true;
    sync_dirty_surfaces(ctx);
    start_animation(ctx);
    unsafe {
        SetTimer(ctx.hwnd, TIMER_HUD_HIDE, 3000, None);
    }
}

fn schedule_minute_timer(hwnd: HWND) {
    let sec = chrono::Timelike::second(&Local::now());
    let ms = ((60 - sec).max(1) * 1000) as u32;
    unsafe {
        SetTimer(hwnd, TIMER_MINUTE, ms, None);
    }
}

fn handle_notch_action(ctx: &mut AppCtx, action: NotchAction) {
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
                start_animation(ctx);
            } else {
                ctx.rt.is_pinned = false;
                ctx.sm.collapse();
                start_animation(ctx);
            }
        }
        NotchAction::TogglePin => {
            ctx.rt.is_pinned = !ctx.rt.is_pinned;
            ctx.sm.is_pinned = ctx.rt.is_pinned;
            ctx.page_dirty = true;
            if ctx.rt.is_pinned && !ctx.sm.is_expanded() {
                let exp = compute_expanded_kind(&ctx.state, &ctx.rt);
                ctx.sm.expand(exp);
                start_animation(ctx);
            } else {
                sync_dirty_surfaces(ctx);
            }
        }
        NotchAction::OpenSettings => unsafe {
            let _ = PostMessageW(ctx.hwnd, WM_COMMAND, WPARAM(MENU_SETTINGS), LPARAM(0));
        },
        NotchAction::OpenQuickTools => {
            ctx.rt.is_pinned = true;
            ctx.sm.is_pinned = true;
            if ctx.sm.is_expanded() {
                switch_page_animated(ctx, "Tools".into());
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
            ctx.rt.tools_result = "Drag an area on screen to extract text (Esc cancels)…".into();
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
            let ck = compute_compact_kind(&ctx.state, &ctx.rt);
            ctx.sm.set_compact_kind(ck);
            ctx.comp.set_equalizer_playing(ctx.rt.is_playing, ck != CompactKind::Minimal);
            sync_lyrics_timer(ctx);
            ctx.compact_dirty = true;
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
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
            ctx.rt.show_lyrics_inline = !ctx.rt.show_lyrics_inline;
            let new_exp = compute_expanded_kind(&ctx.state, &ctx.rt);
            ctx.sm.morph_expanded(new_exp);
            ctx.page_dirty = true;
            ctx.blur_dirty = true;
            sync_dirty_surfaces(ctx);
            sync_lyrics_timer(ctx);
            start_animation(ctx);
        }
        NotchAction::NextLyricLine => {
            if !ctx.rt.lyrics.is_empty() {
                ctx.rt.lyric_index = (ctx.rt.lyric_index + 1) % ctx.rt.lyrics.len();
                ctx.page_dirty = true;
                sync_dirty_surfaces(ctx);
            }
        }
        NotchAction::ToggleMute => {
            services::toggle_mute();
            let (v, m) = services::get_master_volume();
            ctx.rt.volume_pct = v;
            ctx.rt.muted = m;
            ctx.page_dirty = true;
            show_hud_pill(ctx, if m { "Muted".into() } else { format!("Volume {v}%") });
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
                save_state(&ctx.state);
                ctx.compact_dirty = true;
                ctx.page_dirty = true;
                sync_dirty_surfaces(ctx);
            }
        }
        NotchAction::TodoAddQuick => {
            let text = ctx.rt.todo_draft.trim().to_string();
            let title = if text.is_empty() { format!("Quick task #{}", ctx.state.todos.len() + 1) } else { text };
            ctx.state.todos.insert(0, TodoItem { title, is_done: false });
            ctx.rt.todo_draft.clear();
            save_state(&ctx.state);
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
        NotchAction::ShelfOpen(i) => {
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
        NotchAction::ToolsPreset(expr) => {
            ctx.rt.tools_input = expr.clone();
            ctx.rt.tools_result = services::evaluate_smart_input(&expr).unwrap_or_default();
            ctx.page_dirty = true;
            sync_dirty_surfaces(ctx);
        }
        NotchAction::ToolsTranslate => {
            let txt = ctx.rt.tools_input.clone();
            if !txt.is_empty() {
                let (from, to) = if txt.to_lowercase().contains("apa") || txt.to_lowercase().contains("tidak") {
                    ("id", "en")
                } else {
                    ("en", "id")
                };
                ctx.rt.tools_result = services::translate_online(&txt, from, to);
                ctx.page_dirty = true;
                sync_dirty_surfaces(ctx);
            }
        }
        NotchAction::ToolsCopyResult => {
            services::write_clipboard_text(&ctx.rt.tools_result);
            show_hud_pill(ctx, "Copied result");
        }
        NotchAction::CalendarAddQuick => {
            let next_h = (Local::now().hour() + 1) % 24;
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
                        show_hud_pill(ctx, "Syncing .ics calendar…");
                        return;
                    }
                }
                show_hud_pill(ctx, "Copy an .ics URL or path, then click Sync .ics");
            } else {
                trigger_ics_sync(ctx.hwnd, src);
                show_hud_pill(ctx, "Syncing .ics calendar…");
            }
        }
    }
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
    let new_size_scale = ctx.state.settings.scale_multiplier();
    ctx.monitor = mon;
    ctx.clock.set_monitor_refresh_hz(mon.refresh_hz);
    let _ = position_fixed_window(ctx.hwnd, mon, ctx.dpi_scale, new_size_scale);
    let new_dpi = unsafe { (GetDpiForWindow(ctx.hwnd).max(96) as f32) / 96.0 };
    if (new_dpi - ctx.dpi_scale).abs() > 0.01 || (new_size_scale - ctx.size_scale).abs() > 0.005 {
        ctx.dpi_scale = new_dpi;
        ctx.size_scale = new_size_scale;
        let _ = position_fixed_window(ctx.hwnd, mon, new_dpi, new_size_scale);
        let _ = ctx.comp.update_scale(&ctx.gfx, new_dpi, new_size_scale);
        ctx.compact_dirty = true;
        ctx.page_dirty = true;
        ctx.blur_dirty = true;
    }
}

fn check_water_and_prayer_reminders(ctx: &mut AppCtx) {
    let now = Local::now();
    let date_key = now.format("%Y-%m-%d").to_string();
    let now_min = (now.hour() * 60 + now.minute()) as i32;

    // 1) Water hydration reminder
    if ctx.state.settings.water_reminder_enabled && ctx.state.settings.water_reminder_min > 0 {
        let interval_sec = ctx.state.settings.water_reminder_min as u64 * 60;
        if ctx.state.settings.water_consumed_ml < ctx.state.settings.water_goal_ml()
            && ctx.last_water_reminder.elapsed().as_secs() >= interval_sec
        {
            ctx.last_water_reminder = Instant::now();
            services::play_reminder_chime(ctx.state.settings.reminder_sounds);
            show_hud_pill(ctx, "Hydration reminder · Drink water");
        }
    }

    // 2) Solar prayer reminders (at time + optional 10 min early + optional prayer_pause_media)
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
                let ck = compute_compact_kind(&ctx.state, &ctx.rt);
                ctx.sm.set_compact_kind(ck);
                ctx.comp.set_equalizer_playing(false, ck != CompactKind::Minimal);
                sync_lyrics_timer(ctx);
            }
            show_hud_pill(ctx, format!("{} time · {}", p.name, p.hhmm()));
        }
    }
}

unsafe extern "system" fn notch_wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => {
            return LRESULT(MA_NOACTIVATE as isize);
        }
        WM_DISPLAYCHANGE => {
            APP.with(|cell| {
                if let Some(ref mut ctx) = *cell.borrow_mut() {
                    sync_display_and_refresh(ctx);
                    sync_dirty_surfaces(ctx);
                    apply_compositor_frame(ctx);
                    update_settled_hit_region(ctx);
                }
            });
            return LRESULT(0);
        }
        WM_DPICHANGED => {
            let new_dpi = (wparam.0 & 0xFFFF) as u32;
            let new_scale = (new_dpi.max(96) as f32) / 96.0;
            APP.with(|cell| {
                if let Some(ref mut ctx) = *cell.borrow_mut() {
                    let sz = ctx.state.settings.scale_multiplier();
                    ctx.dpi_scale = new_scale;
                    ctx.size_scale = sz;
                    let _ = position_fixed_window(hwnd, ctx.monitor, new_scale, sz);
                    let _ = ctx.comp.update_scale(&ctx.gfx, new_scale, sz);
                    ctx.compact_dirty = true;
                    ctx.page_dirty = true;
                    ctx.blur_dirty = true;
                    sync_dirty_surfaces(ctx);
                    apply_compositor_frame(ctx);
                    update_settled_hit_region(ctx);
                }
            });
            return LRESULT(0);
        }
        WM_FG_CHANGED => {
            APP.with(|cell| {
                if let Some(ref mut ctx) = *cell.borrow_mut() {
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
                }
            });
            return LRESULT(0);
        }
        WM_TIMER => {
            let id = wparam.0;
            if id == TIMER_MINUTE {
                schedule_minute_timer(hwnd);
                APP.with(|cell| {
                    if let Some(ref mut ctx) = *cell.borrow_mut() {
                        check_water_and_prayer_reminders(ctx);
                        ctx.compact_dirty = true;
                        ctx.page_dirty = true;
                        sync_dirty_surfaces(ctx);
                    }
                });
            } else if id == TIMER_POMO_SEC {
                APP.with(|cell| {
                    if let Some(ref mut ctx) = *cell.borrow_mut() {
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
                });
            } else if id == TIMER_COLLAPSE {
                let _ = KillTimer(hwnd, TIMER_COLLAPSE);
                APP.with(|cell| {
                    if let Some(ref mut ctx) = *cell.borrow_mut() {
                        if !ctx.rt.is_pinned && ctx.sm.is_expanded() && ctx.dragging_volume.is_none() {
                            ctx.sm.collapse();
                            sync_lyrics_timer(ctx);
                            start_animation(ctx);
                        }
                    }
                });
            } else if id == TIMER_HUD_HIDE {
                let _ = KillTimer(hwnd, TIMER_HUD_HIDE);
                APP.with(|cell| {
                    if let Some(ref mut ctx) = *cell.borrow_mut() {
                        ctx.rt.hud_message = None;
                        ctx.sm.set_compact_kind(compute_compact_kind(&ctx.state, &ctx.rt));
                        ctx.compact_dirty = true;
                        sync_dirty_surfaces(ctx);
                        start_animation(ctx);
                    }
                });
            } else if id == TIMER_MEDIA_POLL {
                APP.with(|cell| {
                    if let Some(ref mut ctx) = *cell.borrow_mut() {
                        let mut dirty = false;
                        if ctx.state.settings.hud_caps_lock {
                            let caps = services::is_caps_lock_on();
                            if caps != ctx.last_caps {
                                ctx.last_caps = caps;
                                show_hud_pill(ctx, if caps { "Caps Lock On" } else { "Caps Lock Off" });
                            }
                        }
                        if ctx.dragging_volume.is_none() {
                            let (vol, muted) = services::get_master_volume();
                            if vol != ctx.rt.volume_pct || muted != ctx.rt.muted {
                                ctx.rt.volume_pct = vol;
                                ctx.rt.muted = muted;
                                dirty = true;
                            }
                        }
                        if dirty {
                            ctx.compact_dirty = true;
                            ctx.page_dirty = true;
                            sync_dirty_surfaces(ctx);
                        }
                    }
                });
                trigger_smtc_poll(hwnd);
            } else if id == TIMER_LYRICS_TICK {
                APP.with(|cell| {
                    if let Some(ref mut ctx) = *cell.borrow_mut() {
                        if ctx.rt.is_playing && !ctx.rt.lyrics.is_empty() {
                            let pos = ctx.rt.estimated_track_pos_sec();
                            let idx = services::active_lyric_index(
                                &ctx.rt.lyrics,
                                pos,
                                ctx.state.settings.lyrics_lead_sec,
                            );
                            if idx != ctx.rt.lyric_index {
                                ctx.rt.lyric_index = idx;
                                ctx.page_dirty = true;
                                sync_dirty_surfaces(ctx);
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
            APP.with(|cell| {
                if let Some(ref mut ctx) = *cell.borrow_mut() {
                    let _ = KillTimer(hwnd, TIMER_COLLAPSE);
                    let (lx, ly) = window_px_to_page_dip(ctx, px, py);
                    ctx.rt.hover_x = lx;
                    ctx.rt.hover_y = ly;

                    // Live volume slider dragging (1% precision)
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

                    let exp_h = notch::geometry::expanded_geom(ctx.sm.expanded_kind).h;
                    let new_dots_hov = ctx.sm.is_expanded() && ly >= exp_h - 32.0 && ly <= exp_h + 4.0;
                    if new_dots_hov != ctx.rt.dots_hovered {
                        ctx.rt.dots_hovered = new_dots_hov;
                        ctx.page_dirty = true;
                        sync_dirty_surfaces(ctx);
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
            });
            return LRESULT(0);
        }
        WM_MOUSELEAVE => {
            APP.with(|cell| {
                if let Some(ref mut ctx) = *cell.borrow_mut() {
                    ctx.mouse_tracked = false;
                    if ctx.dragging_volume.is_some() {
                        return;
                    }
                    if ctx.rt.dots_hovered {
                        ctx.rt.dots_hovered = false;
                        ctx.page_dirty = true;
                        sync_dirty_surfaces(ctx);
                    }
                    ctx.rt.hover_x = -100.0;
                    ctx.rt.hover_y = -100.0;
                    if !ctx.rt.is_pinned && ctx.sm.is_expanded() {
                        SetTimer(hwnd, TIMER_COLLAPSE, HOVER_CLOSE_DELAY_MS, None);
                    }
                }
            });
            return LRESULT(0);
        }
        WM_LBUTTONDOWN => {
            let px = (lparam.0 & 0xFFFF) as i16 as f32;
            let py = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            APP.with(|cell| {
                if let Some(ref mut ctx) = *cell.borrow_mut() {
                    if !ctx.sm.is_expanded() {
                        handle_notch_action(ctx, NotchAction::ToggleExpand);
                        sync_lyrics_timer(ctx);
                        return;
                    }
                    let (lx, ly) = window_px_to_page_dip(ctx, px, py);
                    ctx.rt.hover_x = lx;
                    ctx.rt.hover_y = ly;
                    let act = ctx.hits.iter().find(|h| h.contains(lx, ly)).map(|h| h.action.clone());
                    if let Some(action) = act {
                        let is_vol = matches!(action, NotchAction::VolumeSlider { .. });
                        handle_notch_action(ctx, action);
                        if is_vol {
                            let _ = SetCapture(hwnd);
                        }
                    }
                }
            });
            return LRESULT(0);
        }
        WM_LBUTTONUP | WM_CAPTURECHANGED => {
            APP.with(|cell| {
                if let Some(ref mut ctx) = *cell.borrow_mut() {
                    if ctx.dragging_volume.take().is_some() {
                        let _ = ReleaseCapture();
                    }
                }
            });
            return LRESULT(0);
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) as u16) as i16;
            APP.with(|cell| {
                if let Some(ref mut ctx) = *cell.borrow_mut() {
                    if ctx.sm.is_expanded() && ctx.state.settings.enabled_pages.len() > 1 {
                        let pages = &ctx.state.settings.enabled_pages;
                        let idx = pages.iter().position(|p| p.eq_ignore_ascii_case(&ctx.rt.active_page)).unwrap_or(0);
                        let next = if delta < 0 { (idx + 1) % pages.len() } else { (idx + pages.len() - 1) % pages.len() };
                        let target_page = pages[next].clone();
                        switch_page_animated(ctx, target_page);
                    }
                }
            });
            return LRESULT(0);
        }
        WM_CHAR => {
            if let Some(ch) = char::from_u32(wparam.0 as u32) {
                APP.with(|cell| {
                    if let Some(ref mut ctx) = *cell.borrow_mut() {
                        if !ctx.sm.is_expanded() {
                            return;
                        }
                        if ctx.rt.active_page == "Todo" {
                            if ch == '\x08' {
                                ctx.rt.todo_draft.pop();
                            } else if ch == '\r' || ch == '\n' {
                                if !ctx.rt.todo_draft.trim().is_empty() {
                                    let title = ctx.rt.todo_draft.trim().to_string();
                                    ctx.state.todos.insert(0, TodoItem { title, is_done: false });
                                    ctx.rt.todo_draft.clear();
                                    save_state(&ctx.state);
                                }
                            } else if !ch.is_control() {
                                ctx.rt.todo_draft.push(ch);
                            }
                            ctx.page_dirty = true;
                            sync_dirty_surfaces(ctx);
                        } else if ctx.rt.active_page == "Tools" {
                            if ch == '\x08' {
                                ctx.rt.tools_input.pop();
                            } else if ch == '\r' || ch == '\n' {
                                if let Some(res) = services::evaluate_smart_input(&ctx.rt.tools_input) {
                                    ctx.rt.tools_result = res;
                                } else {
                                    ctx.rt.tools_result = services::translate_online(&ctx.rt.tools_input, "en", "id");
                                }
                            } else if !ch.is_control() {
                                ctx.rt.tools_input.push(ch);
                            }
                            if let Some(res) = services::evaluate_smart_input(&ctx.rt.tools_input) {
                                ctx.rt.tools_result = res;
                            }
                            ctx.page_dirty = true;
                            sync_dirty_surfaces(ctx);
                        }
                    }
                });
            }
            return LRESULT(0);
        }
        WM_DROPFILES => {
            let hdrop = HDROP(wparam.0 as *mut _);
            let count = DragQueryFileW(hdrop, u32::MAX, None);
            let mut added = Vec::new();
            for idx in 0..count {
                let mut buf = [0u16; 512];
                let len = DragQueryFileW(hdrop, idx, Some(&mut buf)) as usize;
                if len > 0 {
                    added.push(String::from_utf16_lossy(&buf[..len]));
                }
            }
            DragFinish(hdrop);
            if !added.is_empty() {
                APP.with(|cell| {
                    if let Some(ref mut ctx) = *cell.borrow_mut() {
                        for p in added {
                            if ctx.state.shelf.iter().any(|s| s.full_path.eq_ignore_ascii_case(&p)) {
                                continue;
                            }
                            let size = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
                            let name = std::path::Path::new(&p).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| p.clone());
                            ctx.state.shelf.insert(0, ShelfItem { full_path: p, file_name: name, size_bytes: size });
                        }
                        ctx.rt.shelf_tab_clipboard = false;
                        save_state(&ctx.state);
                        if ctx.sm.is_expanded() {
                            switch_page_animated(ctx, "Shelf".into());
                        } else {
                            ctx.rt.active_page = "Shelf".into();
                            ctx.sm.expand(ExpandedKind::Standard);
                            ctx.page_dirty = true;
                            sync_dirty_surfaces(ctx);
                            start_animation(ctx);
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
                        if let Some(ref mut ctx) = *cell.borrow_mut() {
                            let max_items = ctx.state.settings.max_clipboard_items.max(5);
                            let now_lbl = Local::now().format("%H:%M").to_string();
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
                    });
                }
            }
            return LRESULT(0);
        }
        WM_HOTKEY => {
            let id = wparam.0 as i32;
            APP.with(|cell| {
                if let Some(ref mut ctx) = *cell.borrow_mut() {
                    if id == HOTKEY_TOOLS {
                        handle_notch_action(ctx, NotchAction::OpenQuickTools);
                    } else if id == HOTKEY_OCR {
                        handle_notch_action(ctx, NotchAction::LaunchOcr);
                    }
                }
            });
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
                    if let Some(ref mut ctx) = *cell.borrow_mut() {
                        ctx.rt.tools_result = t.chars().take(180).collect();
                        ctx.page_dirty = true;
                        sync_dirty_surfaces(ctx);
                        if !t.starts_with("Smart OCR cancelled") && !t.starts_with("Area captured — no") {
                            show_hud_pill(ctx, "OCR copied to clipboard");
                        }
                    }
                });
            }
            return LRESULT(0);
        }
        WM_MEDIA_UPDATED => {
            let sess = services::cached_media_session();
            APP.with(|cell| {
                if let Some(ref mut ctx) = *cell.borrow_mut() {
                    if !sess.found {
                        return;
                    }
                    let track_changed = sess.title != ctx.rt.track_title || sess.artist != ctx.rt.track_artist;
                    let play_changed = sess.is_playing != ctx.rt.is_playing;
                    ctx.rt.track_title = sess.title.clone();
                    ctx.rt.track_artist = sess.artist.clone();
                    ctx.rt.track_source = sess.source.clone();
                    ctx.rt.is_playing = sess.is_playing;
                    ctx.rt.track_pos_sec = sess.position_sec;
                    ctx.rt.track_pos_updated = Instant::now();

                    if track_changed {
                        let key = format!("{}|{}", sess.artist.to_lowercase(), sess.title.to_lowercase());
                        if ctx.rt.last_lyrics_key != key {
                            ctx.rt.last_lyrics_key = key;
                            ctx.rt.lyric_index = 0;
                            trigger_lyrics_fetch(hwnd, sess.artist.clone(), sess.title.clone());
                        }
                    } else if !ctx.rt.lyrics.is_empty() {
                        ctx.rt.lyric_index = services::active_lyric_index(
                            &ctx.rt.lyrics,
                            sess.position_sec,
                            ctx.state.settings.lyrics_lead_sec,
                        );
                    }

                    if track_changed || play_changed {
                        let ck = compute_compact_kind(&ctx.state, &ctx.rt);
                        ctx.sm.set_compact_kind(ck);
                        ctx.comp.set_equalizer_playing(ctx.rt.is_playing, ck != CompactKind::Minimal);
                        sync_lyrics_timer(ctx);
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
            if let Some((artist, title, lines)) = payload {
                APP.with(|cell| {
                    if let Some(ref mut ctx) = *cell.borrow_mut() {
                        if ctx.rt.track_artist.eq_ignore_ascii_case(&artist)
                            && ctx.rt.track_title.eq_ignore_ascii_case(&title)
                        {
                            ctx.rt.lyrics = lines;
                            ctx.rt.lyric_index = services::active_lyric_index(
                                &ctx.rt.lyrics,
                                ctx.rt.estimated_track_pos_sec(),
                                ctx.state.settings.lyrics_lead_sec,
                            );
                            sync_lyrics_timer(ctx);
                            ctx.page_dirty = true;
                            sync_dirty_surfaces(ctx);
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
                    if let Some(ref mut ctx) = *cell.borrow_mut() {
                        let count = evs.len();
                        ctx.state.events = evs;
                        save_state(&ctx.state);
                        ctx.page_dirty = true;
                        sync_dirty_surfaces(ctx);
                        show_hud_pill(ctx, format!("Synced {count} iCal events"));
                    }
                });
            }
            return LRESULT(0);
        }
        WM_TRAY => {
            let ev = (lparam.0 & 0xFFFF) as u32;
            if ev == WM_LBUTTONUP {
                APP.with(|cell| {
                    if let Some(ref mut ctx) = *cell.borrow_mut() {
                        handle_notch_action(ctx, NotchAction::ToggleExpand);
                    }
                });
            } else if ev == WM_RBUTTONUP {
                show_tray_menu(hwnd);
            }
            return LRESULT(0);
        }
        WM_COMMAND => {
            match wparam.0 & 0xFFFF {
                MENU_TOGGLE => APP.with(|cell| { if let Some(ref mut c) = *cell.borrow_mut() { handle_notch_action(c, NotchAction::ToggleExpand); } }),
                MENU_TOOLS => APP.with(|cell| { if let Some(ref mut c) = *cell.borrow_mut() { handle_notch_action(c, NotchAction::OpenQuickTools); } }),
                MENU_OCR => APP.with(|cell| { if let Some(ref mut c) = *cell.borrow_mut() { handle_notch_action(c, NotchAction::LaunchOcr); } }),
                MENU_SETTINGS => open_settings_window(),
                MENU_QUIT => { let _ = DestroyWindow(hwnd); }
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

fn open_settings_window() {
    APP.with(|cell| {
        let mut borrow = cell.borrow_mut();
        let Some(ref mut ctx) = *borrow else { return };
        if !ctx.settings_hwnd.0.is_null() {
            unsafe {
                let _ = ShowWindow(ctx.settings_hwnd, SW_SHOW);
                let _ = SetForegroundWindow(ctx.settings_hwnd);
            }
            return;
        }
        let hinstance = unsafe { GetModuleHandleW(None).unwrap_or_default() };
        let cls = services::to_wide_null("IntipSettingsGpuWindow");
        let title = services::to_wide_null("Intip Settings");
        if let Ok(shwnd) = unsafe {
            CreateWindowExW(
                WS_EX_NOREDIRECTIONBITMAP,
                PCWSTR(cls.as_ptr()),
                PCWSTR(title.as_ptr()),
                WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                760,
                616,
                None,
                None,
                hinstance,
                None,
            )
        } {
            apply_win11_window_chrome(shwnd);
            let mut rc = RECT::default();
            unsafe {
                let _ = ShowWindow(shwnd, SW_SHOW);
                let _ = GetClientRect(shwnd, &mut rc);
            }
            let dpi = unsafe { (GetDpiForWindow(shwnd).max(96) as f32) / 96.0 };
            let cw = (rc.right - rc.left).max(100) as u32;
            let ch = (rc.bottom - rc.top).max(100) as u32;
            ctx.settings_hwnd = shwnd;
            ctx.settings_gpu = GpuSurface::new(shwnd, cw, ch, dpi).ok();
            if let Some(ref g) = ctx.settings_gpu {
                ctx.settings_hits = render_settings_window(g, &ctx.state, ctx.settings_tab, cw as f32 / dpi, ch as f32 / dpi);
            }
        }
    });
}

fn redraw_settings() {
    APP.with(|cell| {
        if let Some(ref mut ctx) = *cell.borrow_mut() {
            if let Some(ref g) = ctx.settings_gpu {
                ctx.settings_hits = render_settings_window(
                    g,
                    &ctx.state,
                    ctx.settings_tab,
                    g.width_px as f32 / g.dpi_scale,
                    g.height_px as f32 / g.dpi_scale,
                );
            }
        }
    });
}

unsafe extern "system" fn settings_wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_SIZE => {
            let cw = (lparam.0 & 0xFFFF) as u32;
            let ch = ((lparam.0 >> 16) & 0xFFFF) as u32;
            let dpi = (GetDpiForWindow(hwnd).max(96) as f32) / 96.0;
            APP.with(|cell| {
                if let Some(ref mut ctx) = *cell.borrow_mut() {
                    if let Some(ref mut g) = ctx.settings_gpu {
                        let _ = g.resize(cw.max(100), ch.max(100), dpi);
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

            let mut quit_app = false;
            APP.with(|cell| {
                if let Some(ref mut ctx) = *cell.borrow_mut() {
                    let act = ctx.settings_hits.iter().find(|h| h.contains(dx, dy)).map(|h| h.action.clone());
                    if let Some(action) = act {
                        match action {
                            SettingsAction::SelectTab(t) => ctx.settings_tab = t,
                            SettingsAction::TestHud => show_hud_pill(ctx, "Alert · Quiet by design"),
                            SettingsAction::LaunchOcr => handle_notch_action(ctx, NotchAction::LaunchOcr),
                            SettingsAction::QuitApp => quit_app = true,
                            other => {
                                if apply_settings_action(&mut ctx.state, &other) {
                                    ctx.state.settings.ensure_valid_pages();
                                    ctx.rt.show_lyrics_inline = ctx.state.settings.show_lyrics;
                                    if !ctx.state.settings.enabled_pages.iter().any(|p| p.eq_ignore_ascii_case(&ctx.rt.active_page)) {
                                        ctx.rt.active_page = ctx.state.settings.enabled_pages[0].clone();
                                    }
                                    sync_display_and_refresh(ctx);
                                    ctx.comp.apply_backdrop_style(ctx.state.settings.frosted_glass, ctx.state.settings.glass_tint, &ctx.state.settings.theme_style);
                                    let ck = compute_compact_kind(&ctx.state, &ctx.rt);
                                    ctx.sm.set_compact_kind(ck);
                                    ctx.comp.set_equalizer_playing(ctx.rt.is_playing, ck != CompactKind::Minimal);
                                    let ek = compute_expanded_kind(&ctx.state, &ctx.rt);
                                    ctx.sm.morph_expanded(ek);
                                    ctx.compact_dirty = true;
                                    ctx.page_dirty = true;
                                    ctx.blur_dirty = true;
                                    sync_dirty_surfaces(ctx);
                                    apply_compositor_frame(ctx);
                                    update_settled_hit_region(ctx);
                                    save_state(&ctx.state);
                                }
                            }
                        }
                    }
                }
            });
            redraw_settings();
            if quit_app {
                let main_hwnd = MAIN_HWND.with(|h| *h.borrow());
                let _ = DestroyWindow(hwnd);
                if !main_hwnd.0.is_null() {
                    let _ = DestroyWindow(main_hwnd);
                }
            }
            return LRESULT(0);
        }
        WM_KEYDOWN => {
            if wparam.0 == 0x1B {
                let _ = DestroyWindow(hwnd);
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
                if let Some(ref mut ctx) = *cell.borrow_mut() {
                    ctx.settings_gpu = None;
                    ctx.settings_hwnd = HWND::default();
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
    let tip = "Intip — Native GPU Living Notch";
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
        let m2 = services::to_wide_null("Quick Tools (Ctrl+Alt+Space)");
        let m3 = services::to_wide_null("Smart Screen OCR (Ctrl+Alt+T)");
        let m4 = services::to_wide_null("Settings…");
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
