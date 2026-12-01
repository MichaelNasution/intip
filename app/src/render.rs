use crate::model::AppState;
use crate::notch::geometry::{CompactKind, NotchGeom};
use crate::platform::gfx::{rgba, D2dCanvas, FontWeight, TextAlign};
use crate::services;
use crate::time_util::LocalDateTime;
use crate::ui::icons;
use crate::ui::pages::{self, draw_mascot, hit_hover};
use crate::ui::theme::ThemeTokens;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;

pub use crate::ui::pages::{HitRegion, NotchAction, NotchRuntime};

/// Draws the cached Compact Pill surface (340 x 44 DIP, centered inside the compact clip).
/// Redrawn ONLY when clock minute, compact kind, status ring, mascot, or HUD message changes.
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
            ThemeTokens::FONT_XS + 0.5,
            FontWeight::SemiBold,
            TextAlign::Left,
            false,
            ThemeTokens::text_primary(),
        );
        return;
    }

    // Left: status ring in Idle state (matching Nusa), or equalizer/mascot/track in Media state
    let mut left_offset = 14.0;
    if compact_kind == CompactKind::Idle && s.status_ring_mode != "None" {
        draw_status_ring(canvas, state, x0 + 16.0, y0 + pill_h * 0.5);
        left_offset = 28.0;
    } else if compact_kind == CompactKind::Media {
        left_offset = if s.mascot_type != "None" {
            draw_mascot(canvas, &s.mascot_type, x0 + 40.0, y0 + pill_h * 0.5);
            54.0
        } else {
            32.0
        };
        canvas.draw_text(
            &rt.track_title,
            x0 + left_offset,
            y0,
            (pill_w - left_offset - 62.0).max(40.0),
            pill_h,
            ThemeTokens::FONT_SM,
            FontWeight::SemiBold,
            TextAlign::Left,
            false,
            rgba(241, 245, 249, 0.94),
        );
    }
    let _ = left_offset;

    // Right side: Clock (Closed/Media), plus optional status ring in Media mode
    let mut rx = x0 + pill_w - 12.0;
    if s.show_date_time && compact_kind != CompactKind::Minimal {
        let clock = LocalDateTime::now().format_hhmm();
        rx -= 38.0;
        canvas.draw_text(
            &clock,
            rx,
            y0,
            38.0,
            pill_h,
            ThemeTokens::FONT_SM,
            FontWeight::SemiBold,
            TextAlign::Right,
            false,
            rgba(241, 245, 249, 1.0),
        );
        rx -= 8.0;
    }

    if compact_kind == CompactKind::Media && s.status_ring_mode != "None" {
        rx -= 14.0;
        draw_status_ring(canvas, state, rx + 7.0, y0 + pill_h * 0.5);
    }
}

/// Draws the cached Expanded Notch page surface centered at horizontal offset `ox`.
pub fn draw_expanded_surface_at(
    canvas: &D2dCanvas<'_>,
    state: &AppState,
    rt: &NotchRuntime,
    page_id: &str,
    ox: f32,
    surf_w: f32,
    surf_h: f32,
    draw_static_eq: bool,
) -> Vec<HitRegion> {
    let mut hits = Vec::new();
    let s = &state.settings;
    let bar_h = 30.0;

    // Ambient album color glow from bottom-left (matching Nusa Music view)
    if page_id == "Music" {
        if let Some((r, g, b)) = rt.album_dominant_rgb {
            canvas.fill_radial_glow_rect(
                ox + surf_w * 0.30,
                surf_h + 10.0,
                surf_w * 0.56,
                surf_h * 0.72,
                rgba(r, g, b, 0.34),
                rgba(r, g, b, 0.0),
                ox,
                0.0,
                surf_w,
                surf_h,
            );
        }
    }

    if s.frosted_glass {
        canvas.fill_gradient_rounded_rect(
            ox + 1.0,
            1.0,
            surf_w - 2.0,
            30.0,
            20.0,
            rgba(255, 255, 255, 0.06),
            rgba(255, 255, 255, 0.0),
            true,
        );
    }

    // Top-left: optional static eq (offscreen screenshot) + mascot
    let mut lx = ox + 18.0;
    if draw_static_eq {
        draw_static_equalizer(canvas, lx, bar_h * 0.5, rt.is_playing);
        lx += 18.0;
    }
    if s.mascot_type != "None" {
        draw_mascot(canvas, &s.mascot_type, lx + 8.0, bar_h * 0.5);
    }

    // Centered Nusa header: Status Ring + "Tue 1 Dec 2026" + "23:16"
    if s.show_date_time {
        let now = LocalDateTime::now();
        let hdr = format!("{}  {}", now.format_notch_date(), now.format_hhmm());
        let text_w = (hdr.len() as f32 * 6.2).max(110.0);
        let ring_w = if s.status_ring_mode != "None" { 18.0 } else { 0.0 };
        let total_w = ring_w + text_w;
        let hx = ox + (surf_w - total_w) * 0.5;
        if ring_w > 0.0 {
            draw_status_ring(canvas, state, hx + 6.0, bar_h * 0.5);
        }
        canvas.draw_text(
            &hdr,
            hx + ring_w,
            0.0,
            text_w,
            bar_h,
            ThemeTokens::FONT_SM,
            FontWeight::SemiBold,
            TextAlign::Left,
            false,
            rgba(241, 245, 249, 0.94),
        );
    } else if page_id != "Music" {
        canvas.draw_text(
            crate::model::page_meta(page_id).title,
            ox + 18.0,
            0.0,
            120.0,
            bar_h,
            ThemeTokens::FONT_SM,
            FontWeight::SemiBold,
            TextAlign::Left,
            false,
            ThemeTokens::text_secondary(),
        );
    }

    // Compact Top-right utilities: Pin & Smart OCR (Pomodoro badge if active)
    let mut rx = ox + surf_w - 14.0;
    rx -= 20.0;
    let phov = hit_hover(rt, rx, 4.0, 20.0, 22.0);
    if phov {
        canvas.fill_circle(rx + 10.0, bar_h * 0.5, 10.0, rgba(255, 255, 255, 0.12));
    }
    canvas.draw_fluent_icon(
        if rt.is_pinned { icons::PINNED } else { icons::PIN },
        rx,
        4.0,
        20.0,
        22.0,
        10.0,
        if rt.is_pinned { ThemeTokens::accent_green() } else { ThemeTokens::text_muted() },
    );
    hits.push(HitRegion { x: rx, y: 3.0, w: 20.0, h: 24.0, action: NotchAction::TogglePin });

    rx -= 22.0;
    let ohov = hit_hover(rt, rx, 4.0, 20.0, 22.0);
    if ohov {
        canvas.fill_circle(rx + 10.0, bar_h * 0.5, 10.0, rgba(255, 255, 255, 0.12));
    }
    canvas.draw_fluent_icon(
        icons::OCR,
        rx,
        4.0,
        20.0,
        22.0,
        10.5,
        if ohov { ThemeTokens::text_primary() } else { ThemeTokens::text_muted() },
    );
    hits.push(HitRegion { x: rx, y: 3.0, w: 20.0, h: 24.0, action: NotchAction::LaunchOcr });

    if rt.pomo_running {
        rx -= 48.0;
        let txt = format!("{:02}:{:02}", rt.pomo_remaining_sec / 60, rt.pomo_remaining_sec % 60);
        canvas.fill_rounded_rect(rx, 6.0, 44.0, 18.0, 9.0, rgba(52, 211, 153, 0.18));
        canvas.draw_text(&txt, rx, 6.0, 44.0, 18.0, ThemeTokens::FONT_XS, FontWeight::SemiBold, TextAlign::Center, false, rgba(110, 231, 183, 1.0));
    }

    hits.push(HitRegion { x: ox, y: 0.0, w: (rx - ox).max(80.0), h: bar_h, action: NotchAction::ToggleExpand });

    // Page stage
    let stage_x = ox + 18.0;
    let stage_y = bar_h + 2.0;
    let stage_w = surf_w - 36.0;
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

    let dots_y = surf_h - dots_h - 4.0;
    draw_page_dots(canvas, state, rt, page_id, ox, dots_y, surf_w, dots_h, &mut hits);

    hits
}

pub fn draw_expanded_surface(
    canvas: &D2dCanvas<'_>,
    state: &AppState,
    rt: &NotchRuntime,
    page_id: &str,
    surf_w: f32,
    surf_h: f32,
    draw_static_eq: bool,
) -> Vec<HitRegion> {
    draw_expanded_surface_at(canvas, state, rt, page_id, 0.0, surf_w, surf_h, draw_static_eq)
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
        rgba(24, 30, 42, 1.0),
        rgba(14, 18, 28, 1.0),
        true,
    );

    let sx = (canvas_w - geom.w) * 0.5;
    let sy = if classic { 0.0 } else { 10.0 };
    let r = geom.radius;
    let bg = ThemeTokens::notch_bg(&state.settings.theme_style);
    let b_alpha = if state.settings.frosted_glass { 0.16 } else { 0.10 };
    let border = rgba(255, 255, 255, b_alpha);

    if classic {
        canvas.fill_rounded_rect(sx - 2.0, 2.0, geom.w + 4.0, geom.h + 4.0, r + 2.0, rgba(0, 0, 0, 0.34));
        canvas.draw_concave_shell(sx, sy, geom.w, geom.h, r, geom.ear, bg, border);
    } else {
        canvas.fill_rounded_rect(sx - 2.0, sy + 5.0, geom.w + 4.0, geom.h + 3.0, r + 2.0, rgba(0, 0, 0, 0.30));
        canvas.fill_rounded_rect(sx - 1.0, sy + 2.0, geom.w + 2.0, geom.h + 1.0, r + 1.0, rgba(0, 0, 0, 0.38));
        canvas.fill_rounded_rect(sx, sy, geom.w, geom.h, r, bg);
        canvas.draw_rounded_rect(sx + 0.5, sy + 0.5, geom.w - 1.0, geom.h - 1.0, r, 1.0, border);
    }

    canvas.with_notch_clip(sx, sy, geom.w, geom.h, r, geom.ear, classic, || {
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
            if compact_kind == CompactKind::Media {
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
    });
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
        let btn_w = 24.0;
        let gap = 3.0;
        let div_w = 8.0;
        let gear_w = 24.0;
        let total_w = (pages.len() as f32) * (btn_w + gap) + div_w + gear_w + 10.0;
        let cap_x = sx + (sw - total_w) * 0.5;
        let cap_y = y + 1.0;
        let cap_h = 22.0;

        canvas.fill_rounded_rect(cap_x, cap_y, total_w, cap_h, 11.0, rgba(255, 255, 255, 0.09));
        canvas.draw_rounded_rect(cap_x, cap_y, total_w, cap_h, 11.0, 1.0, rgba(255, 255, 255, 0.12));

        let mut cx = cap_x + 5.0;
        for id in pages {
            let active = id.eq_ignore_ascii_case(active_page);
            let hov = hit_hover(rt, cx, y, btn_w, h);
            if active || hov {
                canvas.fill_rounded_rect(
                    cx,
                    cap_y + 2.0,
                    btn_w,
                    cap_h - 4.0,
                    8.0,
                    rgba(255, 255, 255, if active { 0.14 } else { 0.08 }),
                );
            }
            let col = if active {
                icons::page_accent_color(id)
            } else {
                ThemeTokens::text_secondary()
            };
            canvas.draw_fluent_icon(icons::page_icon_glyph(id), cx, cap_y, btn_w, cap_h, 11.0, col);
            hits.push(HitRegion {
                x: cx,
                y,
                w: btn_w,
                h,
                action: NotchAction::SelectPage(id.clone()),
            });
            cx += btn_w + gap;
        }

        // Hairline divider before Settings gear
        canvas.draw_line(
            cx + 2.0,
            cap_y + 5.0,
            cx + 2.0,
            cap_y + cap_h - 5.0,
            1.0,
            rgba(255, 255, 255, 0.14),
        );
        cx += div_w;

        let ghov = hit_hover(rt, cx, y, gear_w, h);
        if ghov {
            canvas.fill_rounded_rect(cx, cap_y + 2.0, gear_w, cap_h - 4.0, 8.0, rgba(255, 255, 255, 0.10));
        }
        canvas.draw_fluent_icon(
            icons::SETTINGS,
            cx,
            cap_y,
            gear_w,
            cap_h,
            11.0,
            if ghov { ThemeTokens::text_primary() } else { ThemeTokens::text_secondary() },
        );
        hits.push(HitRegion {
            x: cx,
            y,
            w: gear_w,
            h,
            action: NotchAction::OpenSettings,
        });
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
            canvas.fill_rounded_rect(
                cx,
                cy,
                dw,
                ThemeTokens::DOT_HEIGHT,
                ThemeTokens::DOT_HEIGHT * 0.5,
                if active { ThemeTokens::dot_active() } else { ThemeTokens::dot_inactive() },
            );
            hits.push(HitRegion {
                x: cx - 3.0,
                y,
                w: dw + 6.0,
                h,
                action: NotchAction::SelectPage(id.clone()),
            });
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
            let col = if pct <= 20 {
                ThemeTokens::accent_rose()
            } else if charging {
                ThemeTokens::accent_green()
            } else {
                ThemeTokens::accent_blue()
            };
            (pct as f32 / 100.0, col)
        }
        _ => (
            (s.water_consumed_ml as f32 / s.water_goal_ml() as f32).clamp(0.0, 1.0),
            ThemeTokens::accent_green(),
        ),
    };
    canvas.draw_arc_ring(cx, cy, 5.4, 1.8, progress.max(0.08), color, rgba(255, 255, 255, 0.18));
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

#[allow(dead_code)]
fn _unused_color_ref() -> D2D1_COLOR_F {
    ThemeTokens::text_primary()
}
