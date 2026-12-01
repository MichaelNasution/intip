use crate::model::{page_meta, AppState};
use crate::notch::geometry::{CompactKind, NotchGeom};
use crate::platform::gfx::{rgba, D2dCanvas, FontWeight, TextAlign};
use crate::services;
use crate::ui::pages::{self, draw_mascot, hit_hover};
use crate::ui::theme::ThemeTokens;
use chrono::Local;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;

pub use crate::ui::pages::{HitRegion, NotchAction, NotchRuntime};

/// Draws the cached Compact Pill surface (340 x 44 DIP, centered inside the compact clip).
/// Redrawn ONLY when clock minute, compact kind, status ring, mascot, or HUD message changes — 0 redraws during animation!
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

    // Optional vector mascot perched beside the left equalizer in compact mode
    let has_mascot = s.mascot_type != "None" && compact_kind != CompactKind::Minimal;
    let left_offset = if has_mascot {
        draw_mascot(canvas, &s.mascot_type, x0 + 42.0, y0 + pill_h * 0.5);
        56.0
    } else {
        36.0
    };

    // Compact Media shows track title gently beside the compositor-driven equalizer
    if compact_kind == CompactKind::Media {
        canvas.draw_text(
            &rt.track_title,
            x0 + left_offset,
            y0,
            (pill_w - left_offset - 74.0).max(40.0),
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

    // Header Left: optional static eq (only for offscreen screenshot) + quiet page title + optional mascot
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
        96.0,
        bar_h,
        11.0,
        FontWeight::SemiBold,
        TextAlign::Left,
        false,
        ThemeTokens::text_secondary(),
    );
    if s.mascot_type != "None" {
        let mx = lx + (title.len() as f32 * 6.5).max(34.0) + 14.0;
        draw_mascot(canvas, &s.mascot_type, mx, bar_h * 0.5);
    }

    // Header Right controls: Pin, Settings, OCR, Quick Tools, Clock, Status Ring, Pomo badge
    let mut rx = surf_w - 14.0;

    // Pin indicator
    rx -= 20.0;
    let pcx = rx + 10.0;
    let pcy = bar_h * 0.5;
    if rt.is_pinned {
        canvas.fill_circle(pcx, pcy, 3.4, ThemeTokens::accent_green());
    } else {
        canvas.draw_arc_ring(pcx, pcy, 3.2, 1.3, 1.0, ThemeTokens::text_muted(), rgba(0, 0, 0, 0.0));
    }
    hits.push(HitRegion { x: rx, y: 4.0, w: 20.0, h: 26.0, action: NotchAction::TogglePin });

    // Settings gear
    rx -= 24.0;
    let scx = rx + 11.0;
    let scy = bar_h * 0.5;
    let shov = hit_hover(rt, rx, 5.0, 22.0, 24.0);
    if shov {
        canvas.fill_circle(scx, scy, 11.0, rgba(255, 255, 255, 0.12));
    }
    draw_gear_icon(canvas, scx, scy, if shov { ThemeTokens::text_primary() } else { ThemeTokens::text_secondary() });
    hits.push(HitRegion { x: rx, y: 4.0, w: 22.0, h: 26.0, action: NotchAction::OpenSettings });

    // Smart OCR button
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
    hits.push(HitRegion { x: 0.0, y: 0.0, w: rx.max(80.0), h: bar_h, action: NotchAction::ToggleExpand });

    // Single-page stage dispatched to modular page renderers (src/ui/pages/)
    let stage_x = 16.0;
    let stage_y = bar_h + 2.0;
    let stage_w = surf_w - 32.0;
    let dots_h = 24.0;
    let stage_h = (surf_h - bar_h - dots_h - 6.0).max(80.0);

    match page_id {
        "Music" => pages::music::draw(canvas, state, rt, stage_x, stage_y, stage_w, stage_h, &mut hits),
        "Pomodoro" => pages::pomodoro::draw(canvas, state, rt, stage_x, stage_y, stage_w, stage_h, &mut hits),
        "Water" => pages::water::draw(canvas, state, rt, stage_x, stage_y, stage_w, stage_h, &mut hits),
        "Todo" => pages::todo::draw(canvas, state, rt, stage_x, stage_y, stage_w, stage_h, &mut hits),
        "Shelf" => pages::shelf::draw(canvas, state, rt, stage_x, stage_y, stage_w, stage_h, &mut hits),
        "Today" => pages::today::draw(canvas, state, stage_x, stage_y, stage_w, stage_h),
        "Widgets" => pages::widgets::draw(canvas, state, stage_x, stage_y, stage_w, stage_h),
        "Calendar" => pages::calendar::draw(canvas, state, stage_x, stage_y, stage_w, stage_h, &mut hits),
        "Prayer" => pages::prayer::draw(canvas, state, stage_x, stage_y, stage_w, stage_h),
        "Tools" => pages::tools::draw(canvas, rt, stage_x, stage_y, stage_w, stage_h, &mut hits),
        _ => pages::music::draw(canvas, state, rt, stage_x, stage_y, stage_w, stage_h, &mut hits),
    }

    // Bottom Page Dots bar
    let dots_y = surf_h - dots_h - 4.0;
    draw_page_dots(canvas, state, rt, page_id, 0.0, dots_y, surf_w, dots_h, &mut hits);

    hits
}

/// Offscreen composite for `--screenshot <png> --state <minimal|closed|media|expanded|lyrics> [--style classic|floating]`.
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

    unsafe {
        let tx = windows::Foundation::Numerics::Matrix3x2::translation(sx, sy);
        canvas.ctx.SetTransform(&tx);
    }
    if is_expanded {
        let _ = draw_expanded_surface(canvas, state, rt, &rt.active_page, geom.w, geom.h, true);
    } else {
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

fn draw_sparkle_icon(canvas: &D2dCanvas<'_>, cx: f32, cy: f32, col: D2D1_COLOR_F) {
    canvas.draw_line(cx, cy - 5.0, cx, cy + 5.0, 1.4, col);
    canvas.draw_line(cx - 5.0, cy, cx + 5.0, cy, 1.4, col);
    canvas.fill_circle(cx, cy, 2.0, col);
}

fn draw_ocr_icon(canvas: &D2dCanvas<'_>, cx: f32, cy: f32, col: D2D1_COLOR_F) {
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

fn draw_gear_icon(canvas: &D2dCanvas<'_>, cx: f32, cy: f32, col: D2D1_COLOR_F) {
    canvas.draw_arc_ring(cx, cy, 3.6, 1.4, 1.0, col, rgba(0, 0, 0, 0.0));
    for i in 0..8 {
        let ang = (i as f32) * std::f32::consts::FRAC_PI_4;
        let x1 = cx + ang.cos() * 4.2;
        let y1 = cy + ang.sin() * 4.2;
        let x2 = cx + ang.cos() * 6.0;
        let y2 = cy + ang.sin() * 6.0;
        canvas.draw_line(x1, y1, x2, y2, 1.3, col);
    }
}
