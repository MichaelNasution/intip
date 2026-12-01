use crate::model::{page_meta, AppState, LyricLine};
use crate::notch::geometry::{CompactKind, NotchGeom};
use crate::platform::gfx::{rgba, D2dCanvas, FontWeight, TextAlign};
use crate::services;
use crate::ui::theme::ThemeTokens;
use chrono::{Datelike, Local};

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
    SetVolumeRatio(f32),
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
    pub volume_pct: i32,
    pub muted: bool,
    pub lyrics: Vec<LyricLine>,
    pub lyric_index: usize,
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
        let work_sec = state.settings.pomodoro_work_min.max(1) * 60;
        let first_page = state
            .settings
            .enabled_pages
            .first()
            .cloned()
            .unwrap_or_else(|| "Music".into());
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
            volume_pct: if is_screenshot_mode { 68 } else { 65 },
            muted: false,
            lyrics: services::default_demo_lyrics(),
            lyric_index: 1,
            pomo_mode: "Work".into(),
            pomo_remaining_sec: work_sec,
            pomo_total_sec: work_sec,
            pomo_running: false,
            hud_message: None,
            tools_input: "$100 to IDR".into(),
            tools_result: "100 USD = 1620500.00 IDR".into(),
            todo_draft: String::new(),
            is_pinned: is_screenshot_mode,
        }
    }
}

/// Draws the cached Compact Pill surface (340 x 44 DIP, centered inside the compact clip).
/// Redrawn ONLY when clock minute, compact kind, status ring, or HUD message changes — 0 redraws during animation!
pub fn draw_compact_surface(
    canvas: &D2dCanvas<'_>,
    state: &AppState,
    rt: &NotchRuntime,
    compact_kind: CompactKind,
    pill_w: f32,
    pill_h: f32,
) {
    let s = &state.settings;
    let surf_w = 340.0;
    let x0 = (surf_w - pill_w) * 0.5;
    let y0 = 0.0;

    // Subtle HUD message pill if active
    if let Some(ref msg) = rt.hud_message {
        let pw = (pill_w - 28.0).max(80.0);
        let px = x0 + 14.0;
        let py = y0 + (pill_h - 20.0) * 0.5;
        canvas.fill_circle(px + 6.0, py + 10.0, 3.0, ThemeTokens::accent_green());
        canvas.draw_text(
            msg,
            px + 14.0,
            py,
            pw - 18.0,
            20.0,
            10.5,
            FontWeight::SemiBold,
            TextAlign::Left,
            false,
            ThemeTokens::text_primary(),
        );
        return;
    }

    // Compact Media shows track title gently beside the compositor-driven equalizer
    if compact_kind == CompactKind::Media {
        canvas.draw_text(
            &rt.track_title,
            x0 + 36.0,
            y0,
            (pill_w - 110.0).max(40.0),
            pill_h,
            11.0,
            FontWeight::SemiBold,
            TextAlign::Left,
            false,
            rgba(226, 232, 240, 0.92),
        );
    }

    // Right side: Clock + Status Ring
    let mut rx = x0 + pill_w - 12.0;
    if s.show_date_time && compact_kind != CompactKind::Minimal {
        let clock = Local::now().format("%H:%M").to_string();
        rx -= 38.0;
        canvas.draw_text(
            &clock,
            rx,
            y0,
            38.0,
            pill_h,
            11.5,
            FontWeight::SemiBold,
            TextAlign::Right,
            false,
            rgba(226, 232, 240, 1.0),
        );
        rx -= 8.0;
    }

    if s.status_ring_mode != "None" {
        rx -= 14.0;
        draw_status_ring(canvas, state, rx + 7.0, y0 + pill_h * 0.5);
    }
}

/// Draws the cached Expanded Notch page surface (520 x page_h DIP).
/// Redrawn ONLY when page data, hover target, or active page changes — 0 redraws during spring animation!
/// Returns hit regions in surface-local DIP coordinates (0..520, 0..page_h).
pub fn draw_expanded_surface(
    canvas: &D2dCanvas<'_>,
    state: &AppState,
    rt: &NotchRuntime,
    page_id: &str,
    surf_w: f32,
    surf_h: f32,
    draw_static_eq: bool,
) -> Vec<HitRegion> {
    let mut hits = Vec::new();
    let s = &state.settings;
    let bar_h = 34.0;

    // Subtle top specular sheen when glass is on (rounded cleanly so offscreen Floating never bleeds outside corners)
    if s.frosted_glass {
        canvas.fill_gradient_rounded_rect(
            1.0,
            1.0,
            surf_w - 2.0,
            34.0,
            24.0,
            rgba(255, 255, 255, 0.06),
            rgba(255, 255, 255, 0.0),
            true,
        );
    }

    // Header Left: optional static eq (only for offscreen screenshot) + quiet page title
    let mut lx = 16.0;
    if draw_static_eq {
        draw_static_equalizer(canvas, lx, bar_h * 0.5, rt.is_playing);
    }
    lx += 18.0;
    let title = page_meta(page_id).title;
    canvas.draw_text(
        title,
        lx,
        0.0,
        120.0,
        bar_h,
        11.0,
        FontWeight::SemiBold,
        TextAlign::Left,
        false,
        ThemeTokens::text_secondary(),
    );

    // Header Right: Pin, Settings, OCR, Quick Tools, Clock, Status Ring
    let mut rx = surf_w - 12.0;

    // Pin dot
    rx -= 22.0;
    let pin_cx = rx + 11.0;
    let pin_cy = bar_h * 0.5;
    if hit_hover(rt, rx, 5.0, 22.0, 24.0) {
        canvas.fill_circle(pin_cx, pin_cy, 11.0, rgba(255, 255, 255, 0.12));
    }
    if rt.is_pinned {
        canvas.fill_circle(pin_cx, pin_cy, 2.8, ThemeTokens::accent_green());
    } else {
        canvas.draw_arc_ring(pin_cx, pin_cy, 3.2, 1.3, 1.0, ThemeTokens::text_secondary(), rgba(0, 0, 0, 0.0));
    }
    hits.push(HitRegion { x: rx, y: 4.0, w: 22.0, h: 26.0, action: NotchAction::TogglePin });

    // Settings gear
    rx -= 24.0;
    let gcx = rx + 11.0;
    let gcy = bar_h * 0.5;
    let ghov = hit_hover(rt, rx, 5.0, 22.0, 24.0);
    if ghov {
        canvas.fill_circle(gcx, gcy, 11.0, rgba(255, 255, 255, 0.12));
    }
    draw_gear_icon(canvas, gcx, gcy, if ghov { ThemeTokens::text_primary() } else { ThemeTokens::text_secondary() });
    hits.push(HitRegion { x: rx, y: 4.0, w: 22.0, h: 26.0, action: NotchAction::OpenSettings });

    // OCR corner frame
    rx -= 24.0;
    let ocx = rx + 11.0;
    let ocy = bar_h * 0.5;
    let ohov = hit_hover(rt, rx, 5.0, 22.0, 24.0);
    if ohov {
        canvas.fill_circle(ocx, ocy, 11.0, rgba(255, 255, 255, 0.12));
    }
    draw_ocr_icon(canvas, ocx, ocy, if ohov { ThemeTokens::text_primary() } else { ThemeTokens::text_secondary() });
    hits.push(HitRegion { x: rx, y: 4.0, w: 22.0, h: 26.0, action: NotchAction::LaunchOcr });

    // Quick Tools sparkle
    rx -= 24.0;
    let tcx = rx + 11.0;
    let tcy = bar_h * 0.5;
    let thov = hit_hover(rt, rx, 5.0, 22.0, 24.0);
    if thov {
        canvas.fill_circle(tcx, tcy, 11.0, rgba(255, 255, 255, 0.12));
    }
    draw_sparkle_icon(canvas, tcx, tcy, if thov { ThemeTokens::text_primary() } else { ThemeTokens::text_secondary() });
    hits.push(HitRegion { x: rx, y: 4.0, w: 22.0, h: 26.0, action: NotchAction::OpenQuickTools });

    rx -= 8.0;

    if s.show_date_time {
        let clock = Local::now().format("%H:%M").to_string();
        rx -= 38.0;
        canvas.draw_text(&clock, rx, 0.0, 38.0, bar_h, 12.0, FontWeight::SemiBold, TextAlign::Right, false, rgba(226, 232, 240, 1.0));
        rx -= 8.0;
    }

    if s.status_ring_mode != "None" {
        rx -= 14.0;
        draw_status_ring(canvas, state, rx + 7.0, bar_h * 0.5);
        rx -= 6.0;
    }

    if rt.pomo_running {
        rx -= 48.0;
        let txt = format!("{:02}:{:02}", rt.pomo_remaining_sec / 60, rt.pomo_remaining_sec % 60);
        canvas.fill_rounded_rect(rx, 8.0, 44.0, 18.0, 9.0, rgba(52, 211, 153, 0.18));
        canvas.draw_text(&txt, rx, 8.0, 44.0, 18.0, 10.5, FontWeight::SemiBold, TextAlign::Center, false, rgba(110, 231, 183, 1.0));
    }

    // Header click collapses/toggles
    hits.push(HitRegion { x: 0.0, y: 0.0, w: (rx).max(80.0), h: bar_h, action: NotchAction::ToggleExpand });

    // Single-page stage
    let stage_x = 16.0;
    let stage_y = bar_h + 2.0;
    let stage_w = surf_w - 32.0;
    let dots_h = 24.0;
    let stage_h = (surf_h - bar_h - dots_h - 6.0).max(80.0);

    match page_id {
        "Music" => draw_page_music(canvas, state, rt, stage_x, stage_y, stage_w, stage_h, &mut hits),
        "Pomodoro" => draw_page_pomodoro(canvas, state, rt, stage_x, stage_y, stage_w, stage_h, &mut hits),
        "Water" => draw_page_water(canvas, state, rt, stage_x, stage_y, stage_w, stage_h, &mut hits),
        "Todo" => draw_page_todo(canvas, state, rt, stage_x, stage_y, stage_w, stage_h, &mut hits),
        "Shelf" => draw_page_shelf(canvas, state, rt, stage_x, stage_y, stage_w, stage_h, &mut hits),
        "Today" => draw_page_today(canvas, state, stage_x, stage_y, stage_w, stage_h),
        "Widgets" => draw_page_widgets(canvas, state, stage_x, stage_y, stage_w, stage_h),
        "Calendar" => draw_page_calendar(canvas, state, stage_x, stage_y, stage_w, stage_h, &mut hits),
        "Prayer" => draw_page_prayer(canvas, state, stage_x, stage_y, stage_w, stage_h),
        "Tools" => draw_page_tools(canvas, rt, stage_x, stage_y, stage_w, stage_h, &mut hits),
        _ => draw_page_music(canvas, state, rt, stage_x, stage_y, stage_w, stage_h, &mut hits),
    }

    // Bottom Page Dots bar
    let dots_y = surf_h - dots_h - 4.0;
    draw_page_dots(canvas, state, rt, page_id, 0.0, dots_y, surf_w, dots_h, &mut hits);

    hits
}

/// Offscreen composite for `--screenshot <png> --state <minimal|closed|media|expanded|lyrics> [--style classic|floating]`.
/// Uses the EXACT same Direct2D + DirectWrite drawing routines as live Windows.UI.Composition mode!
pub fn draw_offscreen_state(
    canvas: &D2dCanvas<'_>,
    state: &AppState,
    rt: &NotchRuntime,
    geom: NotchGeom,
    classic: bool,
    is_expanded: bool,
    compact_kind: CompactKind,
    canvas_w: f32,
    canvas_h: f32,
) {
    // Clean neutral dark backdrop for crisp verification
    canvas.fill_gradient_rounded_rect(
        0.0,
        0.0,
        canvas_w,
        canvas_h,
        0.0,
        rgba(20, 26, 38, 1.0),
        rgba(11, 15, 24, 1.0),
        true,
    );

    let sx = (canvas_w - geom.w) * 0.5;
    let sy = if classic { 0.0 } else { 10.0 };
    let r = geom.radius;

    // Soft GPU drop shadow
    canvas.fill_rounded_rect(sx - 2.0, sy + 5.0, geom.w + 4.0, geom.h + 3.0, r + 2.0, rgba(0, 0, 0, 0.30));
    canvas.fill_rounded_rect(sx - 1.0, sy + 2.0, geom.w + 2.0, geom.h + 1.0, r + 1.0, rgba(0, 0, 0, 0.38));

    // Shell fill
    let bg = ThemeTokens::notch_bg(&state.settings.theme_style);
    canvas.fill_rounded_rect(sx, sy, geom.w, geom.h, r, bg);
    if classic {
        canvas.fill_rounded_rect(sx, sy, geom.w, r.min(geom.h * 0.5), 0.0, bg);
    }

    // Hairline border
    let b_alpha = if state.settings.frosted_glass { 0.16 } else { 0.11 };
    if classic {
        canvas.draw_rounded_rect(sx + 0.5, sy - r, geom.w - 1.0, geom.h + r - 0.5, r, 1.0, rgba(255, 255, 255, b_alpha));
    } else {
        canvas.draw_rounded_rect(sx + 0.5, sy + 0.5, geom.w - 1.0, geom.h - 1.0, r, 1.0, rgba(255, 255, 255, b_alpha));
    }

    // Translate into notch-local coordinates and call the exact live surface drawers!
    unsafe {
        let tx = windows::Foundation::Numerics::Matrix3x2::translation(sx, sy);
        canvas.ctx.SetTransform(&tx);
    }
    if is_expanded {
        let _ = draw_expanded_surface(canvas, state, rt, &rt.active_page, geom.w, geom.h, true);
    } else {
        // Align compact 340-wide surface centered on geom.w
        unsafe {
            let offset_x = sx - (340.0 - geom.w) * 0.5;
            let tx = windows::Foundation::Numerics::Matrix3x2::translation(offset_x, sy);
            canvas.ctx.SetTransform(&tx);
        }
        draw_compact_surface(canvas, state, rt, compact_kind, geom.w, geom.h);
        if compact_kind != CompactKind::Minimal {
            unsafe {
                let tx = windows::Foundation::Numerics::Matrix3x2::translation(sx, sy);
                canvas.ctx.SetTransform(&tx);
            }
            draw_static_equalizer(canvas, 14.0, geom.h * 0.5, rt.is_playing);
        }
    }
    unsafe {
        canvas.ctx.SetTransform(&windows::Foundation::Numerics::Matrix3x2::identity());
    }
}

// ==================== PAGE 1: MUSIC & SYNCED LYRICS ====================
fn draw_page_music(
    canvas: &D2dCanvas<'_>,
    state: &AppState,
    rt: &NotchRuntime,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) {
    let show_lyrics = rt.show_lyrics_inline && state.settings.show_lyrics;
    let left_w = if show_lyrics { w * 0.46 } else { w };
    let lx = x;

    let art_y = y + 4.0;
    canvas.fill_gradient_rounded_rect(lx, art_y, 48.0, 48.0, 11.0, rgba(56, 130, 246, 1.0), rgba(99, 102, 241, 1.0), false);
    draw_music_note_icon(canvas, lx + 24.0, art_y + 24.0, rgba(255, 255, 255, 0.96));

    let tx = lx + 58.0;
    let tw = (left_w - 64.0).max(60.0);
    canvas.draw_text(&rt.track_title, tx, art_y + 1.0, tw, 18.0, 13.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
    canvas.draw_text(&rt.track_artist, tx, art_y + 20.0, tw, 16.0, 11.5, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_secondary());
    canvas.draw_text(&rt.track_source, tx, art_y + 36.0, tw, 14.0, 10.0, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_muted());

    let ctrl_y = art_y + 58.0;
    let prev_hov = hit_hover(rt, lx, ctrl_y + 2.0, 28.0, 28.0);
    canvas.fill_circle(lx + 14.0, ctrl_y + 16.0, 14.0, if prev_hov { rgba(255, 255, 255, 0.18) } else { rgba(255, 255, 255, 0.10) });
    draw_prev_icon(canvas, lx + 14.0, ctrl_y + 16.0, rgba(226, 232, 240, 1.0));
    hits.push(HitRegion { x: lx, y: ctrl_y + 2.0, w: 28.0, h: 28.0, action: NotchAction::MediaPrev });

    let play_x = lx + 36.0;
    let play_hov = hit_hover(rt, play_x, ctrl_y, 32.0, 32.0);
    canvas.fill_circle(play_x + 16.0, ctrl_y + 16.0, 16.0, if play_hov { rgba(255, 255, 255, 1.0) } else { ThemeTokens::cta_bg() });
    draw_play_pause_icon(canvas, play_x + 16.0, ctrl_y + 16.0, rt.is_playing, ThemeTokens::cta_fg());
    hits.push(HitRegion { x: play_x, y: ctrl_y, w: 32.0, h: 32.0, action: NotchAction::MediaPlayPause });

    let next_x = lx + 76.0;
    let next_hov = hit_hover(rt, next_x, ctrl_y + 2.0, 28.0, 28.0);
    canvas.fill_circle(next_x + 14.0, ctrl_y + 16.0, 14.0, if next_hov { rgba(255, 255, 255, 0.18) } else { rgba(255, 255, 255, 0.10) });
    draw_next_icon(canvas, next_x + 14.0, ctrl_y + 16.0, rgba(226, 232, 240, 1.0));
    hits.push(HitRegion { x: next_x, y: ctrl_y + 2.0, w: 28.0, h: 28.0, action: NotchAction::MediaNext });

    let lyr_w = 50.0;
    let lyr_x = lx + left_w - lyr_w - 8.0;
    let lyr_y = ctrl_y + 4.0;
    canvas.fill_rounded_rect(lyr_x, lyr_y, lyr_w, 24.0, 9.0, if show_lyrics { ThemeTokens::pill_bg_active() } else { rgba(255, 255, 255, 0.06) });
    canvas.draw_text("Lyrics", lyr_x, lyr_y, lyr_w, 24.0, 10.5, FontWeight::SemiBold, TextAlign::Center, false, if show_lyrics { ThemeTokens::text_primary() } else { ThemeTokens::text_secondary() });
    hits.push(HitRegion { x: lyr_x, y: lyr_y, w: lyr_w, h: 24.0, action: NotchAction::ToggleLyrics });

    let vol_y = (ctrl_y + 40.0).min(y + h - 18.0);
    draw_speaker_icon(canvas, lx + 8.0, vol_y + 8.0, rt.muted || rt.volume_pct == 0, ThemeTokens::text_secondary());
    hits.push(HitRegion { x: lx, y: vol_y, w: 20.0, h: 18.0, action: NotchAction::ToggleMute });

    let sl_x = lx + 26.0;
    let sl_w = (left_w - 68.0).max(50.0);
    let sl_cy = vol_y + 8.0;
    let ratio = (rt.volume_pct as f32 / 100.0).clamp(0.0, 1.0);
    canvas.fill_rounded_rect(sl_x, sl_cy - 2.0, sl_w, 4.0, 2.0, rgba(255, 255, 255, 0.16));
    canvas.fill_rounded_rect(sl_x, sl_cy - 2.0, sl_w * ratio, 4.0, 2.0, rgba(226, 232, 240, 1.0));
    canvas.fill_circle(sl_x + sl_w * ratio, sl_cy, 5.0, rgba(255, 255, 255, 1.0));
    for step in 0..=10 {
        let seg_w = sl_w / 11.0;
        hits.push(HitRegion { x: sl_x + step as f32 * seg_w, y: vol_y - 2.0, w: seg_w, h: 20.0, action: NotchAction::SetVolumeRatio(step as f32 / 10.0) });
    }
    canvas.draw_text(&format!("{}%", rt.volume_pct), sl_x + sl_w + 4.0, vol_y, 32.0, 16.0, 10.0, FontWeight::Normal, TextAlign::Right, false, ThemeTokens::text_muted());

    if show_lyrics {
        let rx = lx + left_w + 6.0;
        let rw = w - left_w - 6.0;
        let rh = (h - 6.0).max(80.0);
        canvas.fill_rounded_rect(rx, y + 3.0, rw, rh, 13.0, ThemeTokens::card_bg());
        canvas.draw_rounded_rect(rx, y + 3.0, rw, rh, 13.0, 1.0, ThemeTokens::card_border());

        let cur = rt.lyric_index.min(rt.lyrics.len().saturating_sub(1));
        let prev_txt = if cur > 0 { rt.lyrics[cur - 1].text.as_str() } else { "" };
        let cur_txt = rt.lyrics.get(cur).map(|l| l.text.as_str()).unwrap_or("");
        let next_txt = rt.lyrics.get(cur + 1).map(|l| l.text.as_str()).unwrap_or("");

        let mid_y = y + 3.0 + rh * 0.5;
        canvas.draw_text(prev_txt, rx + 12.0, mid_y - 36.0, rw - 24.0, 18.0, 10.5, FontWeight::Normal, TextAlign::Left, false, rgba(203, 213, 225, 0.28));
        canvas.draw_text(cur_txt, rx + 12.0, mid_y - 13.0, rw - 24.0, 26.0, 13.0, FontWeight::SemiBold, TextAlign::Left, true, rgba(255, 255, 255, 1.0));
        canvas.draw_text(next_txt, rx + 12.0, mid_y + 15.0, rw - 24.0, 18.0, 11.0, FontWeight::Normal, TextAlign::Left, false, rgba(203, 213, 225, 0.44));
        hits.push(HitRegion { x: rx, y: y + 3.0, w: rw, h: rh, action: NotchAction::NextLyricLine });
    }
}

// ==================== PAGE 2: POMODORO ====================
fn draw_page_pomodoro(
    canvas: &D2dCanvas<'_>,
    state: &AppState,
    rt: &NotchRuntime,
    x: f32,
    y: f32,
    _w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) {
    let cx = x + 60.0;
    let cy = y + h * 0.5;
    let progress = if rt.pomo_running && rt.pomo_total_sec > 0 {
        (1.0 - (rt.pomo_remaining_sec as f32 / rt.pomo_total_sec as f32)).max(0.03)
    } else {
        1.0
    };
    let ring_col = if rt.pomo_mode == "Work" { ThemeTokens::accent_green() } else { ThemeTokens::accent_blue() };
    canvas.draw_arc_ring(cx, cy, 42.0, 4.5, progress, ring_col, rgba(255, 255, 255, 0.10));

    let time_str = format!("{:02}:{:02}", rt.pomo_remaining_sec / 60, rt.pomo_remaining_sec % 60);
    canvas.draw_text(&time_str, cx - 42.0, cy - 15.0, 84.0, 24.0, 20.0, FontWeight::Bold, TextAlign::Center, false, ThemeTokens::text_primary());
    canvas.draw_text(&format!("{} done", state.completed_pomodoros_today), cx - 36.0, cy + 10.0, 72.0, 14.0, 10.0, FontWeight::Normal, TextAlign::Center, false, ThemeTokens::text_muted());

    let rx = x + 136.0;
    let ry = y + 12.0;
    for (idx, (tag, label)) in [("Work", "Focus"), ("Short", "Short"), ("Long", "Long")].iter().enumerate() {
        let bx = rx + idx as f32 * 64.0;
        let active = rt.pomo_mode == *tag;
        canvas.fill_rounded_rect(bx, ry, 58.0, 22.0, 8.0, if active { ThemeTokens::pill_bg_active() } else { rgba(255, 255, 255, 0.05) });
        canvas.draw_text(label, bx, ry, 58.0, 22.0, 10.5, FontWeight::SemiBold, TextAlign::Center, false, if active { ThemeTokens::text_primary() } else { ThemeTokens::text_secondary() });
        hits.push(HitRegion { x: bx, y: ry, w: 58.0, h: 22.0, action: NotchAction::PomoMode((*tag).into()) });
    }

    let btn_y = ry + 34.0;
    let start_label = if rt.pomo_running { "Pause" } else if rt.pomo_mode == "Work" { "Start Focus" } else { "Start Break" };
    canvas.fill_rounded_rect(rx, btn_y, 108.0, 28.0, 9.0, ThemeTokens::cta_bg());
    canvas.draw_text(start_label, rx, btn_y, 108.0, 28.0, 11.0, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::cta_fg());
    hits.push(HitRegion { x: rx, y: btn_y, w: 108.0, h: 28.0, action: NotchAction::PomoToggle });

    canvas.fill_circle(rx + 130.0, btn_y + 14.0, 14.0, rgba(255, 255, 255, 0.10));
    canvas.draw_text("R", rx + 116.0, btn_y, 28.0, 28.0, 11.0, FontWeight::Bold, TextAlign::Center, false, ThemeTokens::text_primary());
    hits.push(HitRegion { x: rx + 116.0, y: btn_y, w: 28.0, h: 28.0, action: NotchAction::PomoReset });

    let sub = format!("{}m / {}m / {}m · Edit durations in Settings", state.settings.pomodoro_work_min, state.settings.pomodoro_short_min, state.settings.pomodoro_long_min);
    canvas.draw_text(&sub, rx, btn_y + 34.0, 280.0, 16.0, 10.0, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_muted());
}

// ==================== PAGE 3: WATER ====================
fn draw_page_water(
    canvas: &D2dCanvas<'_>,
    state: &AppState,
    _rt: &NotchRuntime,
    x: f32,
    y: f32,
    _w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) {
    let s = &state.settings;
    let goal = s.water_goal_ml();
    let ratio = (s.water_consumed_ml as f32 / goal as f32).clamp(0.0, 1.0);
    let pct = (ratio * 100.0).round() as u32;

    let cx = x + 60.0;
    let cy = y + h * 0.5;
    canvas.draw_arc_ring(cx, cy, 42.0, 4.5, ratio, ThemeTokens::accent_blue(), rgba(255, 255, 255, 0.10));
    canvas.draw_text(&format!("{pct}%"), cx - 36.0, cy - 14.0, 72.0, 22.0, 19.0, FontWeight::Bold, TextAlign::Center, false, ThemeTokens::text_primary());
    canvas.draw_text("Today", cx - 36.0, cy + 10.0, 72.0, 14.0, 10.0, FontWeight::Normal, TextAlign::Center, false, ThemeTokens::text_muted());

    let rx = x + 136.0;
    let ry = y + 12.0;
    canvas.draw_text(&format!("{:.2} / {:.1} L", s.water_consumed_ml as f32 / 1000.0, s.water_goal_liters), rx, ry, 220.0, 24.0, 19.0, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::text_primary());
    let cup = s.water_bottle_ml.max(50);
    let left_drinks = ((goal.saturating_sub(s.water_consumed_ml)) as f32 / cup as f32).ceil() as u32;
    let sub = if left_drinks == 0 { "Daily hydration goal reached!".into() } else { format!("{left_drinks} drinks left · Goal in Settings") };
    canvas.draw_text(&sub, rx, ry + 26.0, 280.0, 16.0, 10.5, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_secondary());

    let btn_y = ry + 48.0;
    canvas.fill_rounded_rect(rx, btn_y, 102.0, 28.0, 9.0, ThemeTokens::cta_bg());
    canvas.draw_text(&format!("+ {cup} ml"), rx, btn_y, 102.0, 28.0, 11.0, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::cta_fg());
    hits.push(HitRegion { x: rx, y: btn_y, w: 102.0, h: 28.0, action: NotchAction::WaterAdd });

    canvas.fill_circle(rx + 124.0, btn_y + 14.0, 14.0, rgba(255, 255, 255, 0.10));
    canvas.draw_text("-", rx + 110.0, btn_y, 28.0, 28.0, 14.0, FontWeight::Bold, TextAlign::Center, false, ThemeTokens::text_primary());
    hits.push(HitRegion { x: rx + 110.0, y: btn_y, w: 28.0, h: 28.0, action: NotchAction::WaterSub });
}

// ==================== PAGE 4: TO-DO ====================
fn draw_page_todo(
    canvas: &D2dCanvas<'_>,
    state: &AppState,
    rt: &NotchRuntime,
    x: f32,
    y: f32,
    w: f32,
    _h: f32,
    hits: &mut Vec<HitRegion>,
) {
    canvas.fill_rounded_rect(x, y + 2.0, w - 62.0, 24.0, 8.0, rgba(255, 255, 255, 0.07));
    canvas.draw_rounded_rect(x, y + 2.0, w - 62.0, 24.0, 8.0, 1.0, rgba(255, 255, 255, 0.12));
    let draft = if rt.todo_draft.is_empty() { "Type a task and press Enter…" } else { rt.todo_draft.as_str() };
    canvas.draw_text(draft, x + 10.0, y + 2.0, w - 80.0, 24.0, 10.5, FontWeight::Normal, TextAlign::Left, false, if rt.todo_draft.is_empty() { ThemeTokens::text_muted() } else { ThemeTokens::text_primary() });

    canvas.fill_rounded_rect(x + w - 56.0, y + 2.0, 56.0, 24.0, 8.0, ThemeTokens::cta_bg());
    canvas.draw_text("Add", x + w - 56.0, y + 2.0, 56.0, 24.0, 10.5, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::cta_fg());
    hits.push(HitRegion { x: x + w - 56.0, y: y + 2.0, w: 56.0, h: 24.0, action: NotchAction::TodoAddQuick });

    let mut ry = y + 32.0;
    for (idx, item) in state.todos.iter().take(3).enumerate() {
        canvas.fill_rounded_rect(x, ry, w, 23.0, 7.0, rgba(255, 255, 255, 0.05));
        let cbx = x + 12.0;
        let cby = ry + 11.5;
        if item.is_done {
            canvas.fill_circle(cbx, cby, 6.0, ThemeTokens::accent_green());
        } else {
            canvas.draw_arc_ring(cbx, cby, 5.5, 1.2, 1.0, rgba(255, 255, 255, 0.30), rgba(0, 0, 0, 0.0));
        }
        canvas.draw_text(&item.title, x + 26.0, ry, w - 54.0, 23.0, 11.0, FontWeight::Normal, TextAlign::Left, false, if item.is_done { ThemeTokens::text_muted() } else { ThemeTokens::text_primary() });
        hits.push(HitRegion { x, y: ry, w: w - 26.0, h: 23.0, action: NotchAction::TodoToggle(idx) });
        canvas.draw_text("x", x + w - 22.0, ry, 18.0, 23.0, 10.0, FontWeight::Normal, TextAlign::Center, false, ThemeTokens::text_muted());
        hits.push(HitRegion { x: x + w - 24.0, y: ry, w: 22.0, h: 23.0, action: NotchAction::TodoDelete(idx) });
        ry += 26.0;
    }
}

// ==================== PAGE 5: SHELF ====================
fn draw_page_shelf(
    canvas: &D2dCanvas<'_>,
    state: &AppState,
    rt: &NotchRuntime,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) {
    let files_active = !rt.shelf_tab_clipboard;
    canvas.fill_rounded_rect(x, y + 2.0, 56.0, 22.0, 8.0, if files_active { ThemeTokens::pill_bg_active() } else { rgba(255, 255, 255, 0.05) });
    canvas.draw_text("Files", x, y + 2.0, 56.0, 22.0, 10.5, FontWeight::SemiBold, TextAlign::Center, false, if files_active { ThemeTokens::text_primary() } else { ThemeTokens::text_secondary() });
    hits.push(HitRegion { x, y: y + 2.0, w: 56.0, h: 22.0, action: NotchAction::ShelfTabFiles });

    canvas.fill_rounded_rect(x + 62.0, y + 2.0, 74.0, 22.0, 8.0, if !files_active { ThemeTokens::pill_bg_active() } else { rgba(255, 255, 255, 0.05) });
    canvas.draw_text("Clipboard", x + 62.0, y + 2.0, 74.0, 22.0, 10.5, FontWeight::SemiBold, TextAlign::Center, false, if !files_active { ThemeTokens::text_primary() } else { ThemeTokens::text_secondary() });
    hits.push(HitRegion { x: x + 62.0, y: y + 2.0, w: 74.0, h: 22.0, action: NotchAction::ShelfTabClipboard });

    canvas.fill_rounded_rect(x + w - 48.0, y + 2.0, 48.0, 22.0, 8.0, rgba(255, 255, 255, 0.06));
    canvas.draw_text("Clear", x + w - 48.0, y + 2.0, 48.0, 22.0, 10.0, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_secondary());
    hits.push(HitRegion { x: x + w - 48.0, y: y + 2.0, w: 48.0, h: 22.0, action: if files_active { NotchAction::ShelfClear } else { NotchAction::ClipClear } });

    let by = y + 30.0;
    if files_active {
        if state.shelf.is_empty() {
            canvas.fill_rounded_rect(x, by, w, (h - 36.0).max(58.0), 11.0, ThemeTokens::card_bg());
            canvas.draw_rounded_rect(x, by, w, (h - 36.0).max(58.0), 11.0, 1.0, ThemeTokens::card_border());
            canvas.draw_text("Drop files onto the notch", x, by + 16.0, w, 18.0, 11.5, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_primary());
            canvas.draw_text("Click to open anytime", x, by + 36.0, w, 16.0, 10.0, FontWeight::Normal, TextAlign::Center, false, ThemeTokens::text_muted());
        } else {
            let mut ry = by;
            for (idx, item) in state.shelf.iter().take(3).enumerate() {
                canvas.fill_rounded_rect(x, ry, w, 23.0, 7.0, rgba(255, 255, 255, 0.06));
                canvas.fill_rounded_rect(x + 6.0, ry + 4.0, 34.0, 15.0, 5.0, rgba(255, 255, 255, 0.12));
                canvas.draw_text(&item.ext_badge(), x + 6.0, ry + 4.0, 34.0, 15.0, 8.5, FontWeight::Bold, TextAlign::Center, false, ThemeTokens::text_primary());
                canvas.draw_text(&format!("{} · {}", item.file_name, item.size_label()), x + 48.0, ry, w - 74.0, 23.0, 10.5, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_primary());
                hits.push(HitRegion { x, y: ry, w: w - 26.0, h: 23.0, action: NotchAction::ShelfOpen(idx) });
                canvas.draw_text("x", x + w - 22.0, ry, 18.0, 23.0, 10.0, FontWeight::Normal, TextAlign::Center, false, ThemeTokens::text_muted());
                hits.push(HitRegion { x: x + w - 24.0, y: ry, w: 22.0, h: 23.0, action: NotchAction::ShelfRemove(idx) });
                ry += 26.0;
            }
        }
    } else {
        let mut ry = by;
        for (idx, entry) in state.clipboard_history.iter().take(3).enumerate() {
            let bg = if entry.is_pinned { rgba(52, 211, 153, 0.12) } else { rgba(255, 255, 255, 0.05) };
            canvas.fill_rounded_rect(x, ry, w, 23.0, 7.0, bg);
            canvas.draw_text(&entry.preview(), x + 9.0, ry, w - 54.0, 23.0, 10.5, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_primary());
            hits.push(HitRegion { x, y: ry, w: w - 48.0, h: 23.0, action: NotchAction::ClipCopy(idx) });
            canvas.draw_text(if entry.is_pinned { "*" } else { "o" }, x + w - 44.0, ry, 18.0, 23.0, 10.5, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_secondary());
            hits.push(HitRegion { x: x + w - 46.0, y: ry, w: 20.0, h: 23.0, action: NotchAction::ClipPin(idx) });
            canvas.draw_text("x", x + w - 22.0, ry, 18.0, 23.0, 10.0, FontWeight::Normal, TextAlign::Center, false, ThemeTokens::text_muted());
            hits.push(HitRegion { x: x + w - 24.0, y: ry, w: 22.0, h: 23.0, action: NotchAction::ClipDelete(idx) });
            ry += 26.0;
        }
    }
}

// ==================== OPTIONAL PAGES ====================
fn draw_page_today(canvas: &D2dCanvas<'_>, state: &AppState, x: f32, y: f32, w: f32, h: f32) {
    let now = Local::now();
    let hour = chrono::Timelike::hour(&now);
    let greet = if hour < 12 { "Good morning" } else if hour < 17 { "Good afternoon" } else { "Good evening" };
    let lw = w * 0.52;
    canvas.draw_text(greet, x, y + 6.0, lw, 24.0, 17.5, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::text_primary());
    canvas.draw_text(&now.format("%A, %b %d").to_string(), x, y + 32.0, lw, 16.0, 11.0, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_secondary());

    let rx = x + lw + 6.0;
    let rw = w - lw - 6.0;
    canvas.fill_rounded_rect(rx, y + 4.0, rw, (h - 10.0).max(80.0), 12.0, ThemeTokens::card_bg());
    canvas.draw_text("TODAY'S PROGRESS", rx + 12.0, y + 12.0, rw - 24.0, 14.0, 9.5, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::text_muted());
    let rem = state.todos.iter().filter(|t| !t.is_done).count();
    canvas.draw_text(&format!("{rem} tasks left"), rx + 12.0, y + 32.0, rw - 24.0, 18.0, 12.0, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
    canvas.draw_text(&format!("{} min focused", state.focus_minutes_today), rx + 12.0, y + 54.0, rw - 24.0, 16.0, 10.5, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_secondary());
}

fn draw_page_widgets(canvas: &D2dCanvas<'_>, state: &AppState, x: f32, y: f32, w: f32, h: f32) {
    let cw = (w - 10.0) * 0.5;
    let ch = (h - 10.0).max(82.0);
    draw_widget_card(canvas, state, &state.settings.left_widget, x, y + 4.0, cw, ch);
    draw_widget_card(canvas, state, &state.settings.right_widget, x + cw + 10.0, y + 4.0, cw, ch);
}

fn draw_widget_card(canvas: &D2dCanvas<'_>, state: &AppState, kind: &str, x: f32, y: f32, w: f32, h: f32) {
    canvas.fill_rounded_rect(x, y, w, h, 12.0, ThemeTokens::card_bg());
    canvas.draw_rounded_rect(x, y, w, h, 12.0, 1.0, ThemeTokens::card_border());
    canvas.draw_text(&kind.to_uppercase(), x + 12.0, y + 10.0, w - 24.0, 14.0, 9.5, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::text_muted());
    let (big, sub, accent) = match kind {
        "Weather" => {
            let wt = services::cached_weather();
            (format!("{}°C", wt.temp_c), format!("{} · {}", wt.summary, state.settings.prayer_city), ThemeTokens::text_secondary())
        }
        "Focus today" => (format!("{} min", state.focus_minutes_today), format!("{} sessions done", state.completed_pomodoros_today), ThemeTokens::text_secondary()),
        "Next prayer" => {
            let sc = services::compute_prayer_times(state.settings.prayer_lat, state.settings.prayer_lon, &state.settings.prayer_method);
            let (np, rem) = services::next_prayer(&sc);
            (format!("{} · {}", np.name, np.hhmm()), format!("in {}h {:02}m", rem / 60, rem % 60), ThemeTokens::accent_amber())
        }
        "World clock" => {
            let c1 = &state.settings.world_clock_city1;
            let c2 = &state.settings.world_clock_city2;
            (format!("{c1} {}", services::world_clock_time(c1)), format!("{c2} {}", services::world_clock_time(c2)), ThemeTokens::text_secondary())
        }
        "Moon" => {
            let (name, _, illum) = services::moon_phase();
            (format!("{illum}% lit"), name.to_string(), ThemeTokens::text_secondary())
        }
        "Countdown" => {
            let today = Local::now().date_naive();
            let days = chrono::NaiveDate::parse_from_str(&state.settings.countdown_date, "%Y-%m-%d").map(|d| (d - today).num_days().max(0)).unwrap_or(14);
            (format!("{days} days"), state.settings.countdown_title.clone(), ThemeTokens::text_secondary())
        }
        _ => {
            let done = state.todos.iter().filter(|t| t.is_done).count();
            (format!("{done} / {} tasks", state.todos.len()), format!("{} events", state.events.len()), ThemeTokens::text_secondary())
        }
    };
    canvas.draw_text(&big, x + 12.0, y + 32.0, w - 24.0, 26.0, 19.0, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::text_primary());
    canvas.draw_text(&sub, x + 12.0, y + 62.0, w - 24.0, 16.0, 10.5, FontWeight::Normal, TextAlign::Left, false, accent);
}

fn draw_page_calendar(canvas: &D2dCanvas<'_>, state: &AppState, x: f32, y: f32, w: f32, h: f32, hits: &mut Vec<HitRegion>) {
    let now = Local::now();
    let lw = 104.0;
    canvas.fill_rounded_rect(x, y + 4.0, lw, (h - 10.0).max(82.0), 12.0, ThemeTokens::card_bg());
    canvas.draw_text(&now.format("%B").to_string().to_uppercase(), x, y + 14.0, lw, 14.0, 9.5, FontWeight::Bold, TextAlign::Center, false, ThemeTokens::accent_blue());
    canvas.draw_text(&now.day().to_string(), x, y + 28.0, lw, 38.0, 30.0, FontWeight::Bold, TextAlign::Center, false, ThemeTokens::text_primary());
    canvas.draw_text(&now.format("%A").to_string(), x, y + 68.0, lw, 14.0, 10.5, FontWeight::Normal, TextAlign::Center, false, ThemeTokens::text_secondary());

    let rx = x + lw + 12.0;
    let rw = w - lw - 12.0;
    canvas.draw_text("UPCOMING", rx, y + 4.0, rw - 64.0, 20.0, 9.5, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::text_muted());
    canvas.fill_rounded_rect(rx + rw - 60.0, y + 2.0, 60.0, 20.0, 7.0, ThemeTokens::pill_bg());
    canvas.draw_text("+ Event", rx + rw - 60.0, y + 2.0, 60.0, 20.0, 9.5, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_primary());
    hits.push(HitRegion { x: rx + rw - 60.0, y: y + 2.0, w: 60.0, h: 20.0, action: NotchAction::CalendarAddQuick });

    let mut ry = y + 28.0;
    for ev in state.events.iter().take(2) {
        canvas.fill_rounded_rect(rx, ry, rw, 28.0, 8.0, rgba(255, 255, 255, 0.05));
        canvas.draw_text(&ev.title, rx + 9.0, ry + 2.0, rw - 18.0, 14.0, 11.0, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
        canvas.draw_text(&ev.time_label, rx + 9.0, ry + 15.0, rw - 18.0, 12.0, 9.5, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_secondary());
        ry += 32.0;
    }
}

fn draw_page_prayer(canvas: &D2dCanvas<'_>, state: &AppState, x: f32, y: f32, w: f32, _h: f32) {
    let s = &state.settings;
    let sched = services::compute_prayer_times(s.prayer_lat, s.prayer_lon, &s.prayer_method);
    let (next, rem) = services::next_prayer(&sched);

    canvas.draw_text(&format!("{} · {}", s.prayer_city.to_uppercase(), s.prayer_method.to_uppercase()), x, y + 2.0, w * 0.65, 14.0, 9.5, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::text_muted());
    canvas.draw_text(&format!("{} · {}", next.name, next.hhmm()), x, y + 18.0, w * 0.65, 22.0, 17.0, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::text_primary());
    canvas.draw_text(&format!("in {}h {:02}m", rem / 60, rem % 60), x + w * 0.6, y + 20.0, w * 0.4, 20.0, 11.5, FontWeight::SemiBold, TextAlign::Right, false, ThemeTokens::accent_amber());

    let strip_y = y + 48.0;
    let gap = 6.0;
    let cw = (w - gap * 4.0) / 5.0;
    for (idx, p) in sched.iter().enumerate() {
        let px = x + idx as f32 * (cw + gap);
        let is_next = p.name == next.name;
        canvas.fill_rounded_rect(px, strip_y, cw, 46.0, 10.0, if is_next { rgba(96, 165, 250, 0.16) } else { rgba(255, 255, 255, 0.05) });
        canvas.draw_text(p.name, px, strip_y + 6.0, cw, 14.0, 9.5, FontWeight::SemiBold, TextAlign::Center, false, if is_next { rgba(147, 197, 253, 1.0) } else { ThemeTokens::text_secondary() });
        canvas.draw_text(&p.hhmm(), px, strip_y + 22.0, cw, 16.0, 12.5, FontWeight::Bold, TextAlign::Center, false, ThemeTokens::text_primary());
    }
}

fn draw_page_tools(canvas: &D2dCanvas<'_>, rt: &NotchRuntime, x: f32, y: f32, w: f32, h: f32, hits: &mut Vec<HitRegion>) {
    canvas.fill_rounded_rect(x, y + 2.0, w - 122.0, 26.0, 8.0, rgba(255, 255, 255, 0.07));
    canvas.draw_rounded_rect(x, y + 2.0, w - 122.0, 26.0, 8.0, 1.0, rgba(255, 255, 255, 0.14));
    let inp = if rt.tools_input.is_empty() { "Type math, $100 to IDR, 10 km to mi…" } else { rt.tools_input.as_str() };
    canvas.draw_text(inp, x + 10.0, y + 2.0, w - 140.0, 26.0, 11.0, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_primary());

    canvas.fill_rounded_rect(x + w - 116.0, y + 2.0, 66.0, 26.0, 8.0, ThemeTokens::pill_bg());
    canvas.draw_text("Translate", x + w - 116.0, y + 2.0, 66.0, 26.0, 10.0, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_primary());
    hits.push(HitRegion { x: x + w - 116.0, y: y + 2.0, w: 66.0, h: 26.0, action: NotchAction::ToolsTranslate });

    canvas.fill_rounded_rect(x + w - 46.0, y + 2.0, 46.0, 26.0, 8.0, ThemeTokens::pill_bg());
    canvas.draw_text("OCR", x + w - 46.0, y + 2.0, 46.0, 26.0, 10.0, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_primary());
    hits.push(HitRegion { x: x + w - 46.0, y: y + 2.0, w: 46.0, h: 26.0, action: NotchAction::LaunchOcr });

    let cy = y + 34.0;
    let ch = (h - 40.0).max(58.0);
    canvas.fill_rounded_rect(x, cy, w, ch, 11.0, ThemeTokens::card_bg());
    canvas.draw_text(&rt.tools_result, x + 12.0, cy + 8.0, w - 24.0, 26.0, 14.5, FontWeight::SemiBold, TextAlign::Left, true, ThemeTokens::text_primary());

    let py = cy + ch - 24.0;
    let mut px = x + 10.0;
    for preset in ["10 km to mi", "(1250*0.15)+48", "$100 to IDR"] {
        let pw = preset.len() as f32 * 5.6 + 14.0;
        canvas.fill_rounded_rect(px, py, pw, 19.0, 6.0, rgba(255, 255, 255, 0.07));
        canvas.draw_text(preset, px, py, pw, 19.0, 9.5, FontWeight::Normal, TextAlign::Center, false, ThemeTokens::text_secondary());
        hits.push(HitRegion { x: px, y: py, w: pw, h: 19.0, action: NotchAction::ToolsPreset(preset.into()) });
        px += pw + 6.0;
    }

    canvas.fill_rounded_rect(x + w - 56.0, py, 46.0, 19.0, 6.0, ThemeTokens::cta_bg());
    canvas.draw_text("Copy", x + w - 56.0, py, 46.0, 19.0, 9.5, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::cta_fg());
    hits.push(HitRegion { x: x + w - 56.0, y: py, w: 46.0, h: 19.0, action: NotchAction::ToolsCopyResult });
}

// ==================== PAGE DOTS BAR ====================
fn draw_page_dots(
    canvas: &D2dCanvas<'_>,
    state: &AppState,
    rt: &NotchRuntime,
    active_page: &str,
    sx: f32,
    y: f32,
    sw: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) {
    let pages = &state.settings.enabled_pages;
    if pages.is_empty() {
        return;
    }
    let show_icons = rt.dots_hovered && state.settings.show_page_icons_on_hover;

    if show_icons {
        let mut widths = Vec::with_capacity(pages.len());
        let mut total_w = 0.0;
        for id in pages {
            let meta = page_meta(id);
            let pw = meta.title.len() as f32 * 5.8 + 18.0;
            widths.push(pw);
            total_w += pw + 4.0;
        }
        let mut cx = sx + (sw - total_w) * 0.5;
        for (id, pw) in pages.iter().zip(widths.iter()) {
            let meta = page_meta(id);
            let active = id.eq_ignore_ascii_case(active_page);
            if active {
                canvas.fill_rounded_rect(cx, y + 3.0, *pw, 18.0, 7.0, rgba(255, 255, 255, 0.15));
            }
            canvas.draw_text(meta.title, cx, y + 3.0, *pw, 18.0, 10.0, if active { FontWeight::SemiBold } else { FontWeight::Normal }, TextAlign::Center, false, if active { ThemeTokens::text_primary() } else { ThemeTokens::text_secondary() });
            hits.push(HitRegion { x: cx, y, w: *pw, h, action: NotchAction::SelectPage(id.clone()) });
            cx += pw + 4.0;
        }
    } else {
        let gap = ThemeTokens::DOT_GAP;
        let mut total_w = 0.0;
        for id in pages {
            let active = id.eq_ignore_ascii_case(active_page);
            total_w += if active { ThemeTokens::DOT_ACTIVE_W } else { ThemeTokens::DOT_INACTIVE_W } + gap;
        }
        total_w -= gap;
        let mut cx = sx + (sw - total_w) * 0.5;
        let cy = y + h * 0.5 - ThemeTokens::DOT_HEIGHT * 0.5;
        for id in pages {
            let active = id.eq_ignore_ascii_case(active_page);
            let dw = if active { ThemeTokens::DOT_ACTIVE_W } else { ThemeTokens::DOT_INACTIVE_W };
            canvas.fill_rounded_rect(cx, cy, dw, ThemeTokens::DOT_HEIGHT, ThemeTokens::DOT_HEIGHT * 0.5, if active { ThemeTokens::dot_active() } else { ThemeTokens::dot_inactive() });
            hits.push(HitRegion { x: cx - 3.0, y, w: dw + 6.0, h, action: NotchAction::SelectPage(id.clone()) });
            cx += dw + gap;
        }
    }
}

// ==================== PURE DIRECT2D VECTOR ICONS (ZERO EMOJI) ====================
fn hit_hover(rt: &NotchRuntime, x: f32, y: f32, w: f32, h: f32) -> bool {
    rt.hover_x >= x && rt.hover_x <= x + w && rt.hover_y >= y && rt.hover_y <= y + h
}

fn draw_status_ring(canvas: &D2dCanvas<'_>, state: &AppState, cx: f32, cy: f32) {
    let s = &state.settings;
    let (progress, color) = match s.status_ring_mode.as_str() {
        "Tasks" => {
            let total = state.todos.len().max(1) as f32;
            let done = state.todos.iter().filter(|t| t.is_done).count() as f32;
            (done / total, ThemeTokens::accent_green())
        }
        "Battery" => {
            let (pct, charging, _) = services::get_battery_status();
            let col = if pct <= 20 { ThemeTokens::accent_rose() } else if charging { ThemeTokens::accent_green() } else { ThemeTokens::accent_blue() };
            (pct as f32 / 100.0, col)
        }
        _ => ((s.water_consumed_ml as f32 / s.water_goal_ml() as f32).clamp(0.0, 1.0), ThemeTokens::accent_blue()),
    };
    canvas.draw_arc_ring(cx, cy, 5.8, 1.9, progress, color, rgba(255, 255, 255, 0.18));
}

fn draw_static_equalizer(canvas: &D2dCanvas<'_>, x: f32, cy: f32, playing: bool) {
    if playing {
        let (h1, h2, h3) = (7.0, 12.0, 6.0);
        canvas.fill_rounded_rect(x, cy + 6.0 - h1, 2.5, h1, 1.2, rgba(226, 232, 240, 1.0));
        canvas.fill_rounded_rect(x + 4.5, cy + 6.0 - h2, 2.5, h2, 1.2, rgba(148, 163, 184, 1.0));
        canvas.fill_rounded_rect(x + 9.0, cy + 6.0 - h3, 2.5, h3, 1.2, rgba(226, 232, 240, 1.0));
    } else {
        let y = cy - 1.5;
        canvas.fill_rounded_rect(x, y, 2.5, 3.0, 1.2, rgba(226, 232, 240, 0.92));
        canvas.fill_rounded_rect(x + 4.5, y, 2.5, 3.0, 1.2, rgba(148, 163, 184, 0.85));
        canvas.fill_rounded_rect(x + 9.0, y, 2.5, 3.0, 1.2, rgba(226, 232, 240, 0.92));
    }
}

fn draw_music_note_icon(canvas: &D2dCanvas<'_>, cx: f32, cy: f32, col: windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F) {
    canvas.fill_circle(cx - 5.0, cy + 6.0, 3.2, col);
    canvas.fill_circle(cx + 4.5, cy + 4.5, 3.2, col);
    canvas.draw_line(cx - 2.2, cy + 5.5, cx - 2.2, cy - 6.5, 2.0, col);
    canvas.draw_line(cx + 7.2, cy + 4.0, cx + 7.2, cy - 8.0, 2.0, col);
    canvas.draw_line(cx - 2.2, cy - 6.5, cx + 7.2, cy - 8.0, 2.6, col);
}

fn draw_prev_icon(canvas: &D2dCanvas<'_>, cx: f32, cy: f32, col: windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F) {
    canvas.fill_rounded_rect(cx - 5.0, cy - 4.0, 1.6, 8.0, 0.7, col);
    canvas.fill_triangle((cx + 4.5, cy - 4.2), (cx - 2.6, cy), (cx + 4.5, cy + 4.2), col);
}

fn draw_next_icon(canvas: &D2dCanvas<'_>, cx: f32, cy: f32, col: windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F) {
    canvas.fill_triangle((cx - 4.5, cy - 4.2), (cx + 2.6, cy), (cx - 4.5, cy + 4.2), col);
    canvas.fill_rounded_rect(cx + 3.4, cy - 4.0, 1.6, 8.0, 0.7, col);
}

fn draw_play_pause_icon(canvas: &D2dCanvas<'_>, cx: f32, cy: f32, playing: bool, col: windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F) {
    if playing {
        canvas.fill_rounded_rect(cx - 4.2, cy - 5.0, 2.8, 10.0, 1.0, col);
        canvas.fill_rounded_rect(cx + 1.4, cy - 5.0, 2.8, 10.0, 1.0, col);
    } else {
        canvas.fill_triangle((cx - 3.5, cy - 5.2), (cx + 5.2, cy), (cx - 3.5, cy + 5.2), col);
    }
}

fn draw_speaker_icon(canvas: &D2dCanvas<'_>, cx: f32, cy: f32, muted: bool, col: windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F) {
    canvas.fill_rounded_rect(cx - 5.0, cy - 2.2, 3.0, 4.4, 0.8, col);
    canvas.fill_triangle((cx - 2.5, cy - 2.2), (cx + 1.5, cy - 4.8), (cx + 1.5, cy + 4.8), col);
    if muted {
        canvas.draw_line(cx + 3.5, cy - 2.5, cx + 7.0, cy + 2.5, 1.3, col);
        canvas.draw_line(cx + 7.0, cy - 2.5, cx + 3.5, cy + 2.5, 1.3, col);
    } else {
        canvas.draw_line(cx + 4.0, cy - 2.6, cx + 5.2, cy, 1.2, col);
        canvas.draw_line(cx + 5.2, cy, cx + 4.0, cy + 2.6, 1.2, col);
    }
}

fn draw_sparkle_icon(canvas: &D2dCanvas<'_>, cx: f32, cy: f32, col: windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F) {
    canvas.draw_line(cx, cy - 5.0, cx, cy + 5.0, 1.4, col);
    canvas.draw_line(cx - 5.0, cy, cx + 5.0, cy, 1.4, col);
    canvas.fill_circle(cx, cy, 2.0, col);
}

fn draw_ocr_icon(canvas: &D2dCanvas<'_>, cx: f32, cy: f32, col: windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F) {
    let r = 4.6;
    let l = 2.6;
    canvas.draw_line(cx - r, cy - r, cx - r + l, cy - r, 1.3, col);
    canvas.draw_line(cx - r, cy - r, cx - r, cy - r + l, 1.3, col);
    canvas.draw_line(cx + r, cy - r, cx + r - l, cy - r, 1.3, col);
    canvas.draw_line(cx + r, cy - r, cx + r, cy - r + l, 1.3, col);
    canvas.draw_line(cx - r, cy + r, cx - r + l, cy + r, 1.3, col);
    canvas.draw_line(cx - r, cy + r, cx - r, cy + r - l, 1.3, col);
    canvas.draw_line(cx + r, cy + r, cx + r - l, cy + r, 1.3, col);
    canvas.draw_line(cx + r, cy + r, cx + r, cy + r - l, 1.3, col);
}

fn draw_gear_icon(canvas: &D2dCanvas<'_>, cx: f32, cy: f32, col: windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F) {
    canvas.draw_arc_ring(cx, cy, 2.8, 1.3, 1.0, col, rgba(0, 0, 0, 0.0));
    for i in 0..8 {
        let a = (i as f32) * std::f32::consts::FRAC_PI_4;
        canvas.draw_line(cx + a.cos() * 3.8, cy + a.sin() * 3.8, cx + a.cos() * 5.2, cy + a.sin() * 5.2, 1.3, col);
    }
}
