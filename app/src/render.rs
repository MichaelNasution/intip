use crate::model::AppState;
use crate::notch::geometry::{CompactKind, NotchGeom};
use crate::platform::compositor::COMPACT_SURF_W;
use crate::platform::gfx::{rgba, D2dCanvas, FontWeight, TextAlign};
use crate::services;
use crate::time_util::LocalDateTime;
use crate::ui::icons;
use crate::ui::mascot::draw_mascot;
use crate::ui::pages::{self, hit_hover, PopupCardState};
use crate::ui::theme::ThemeTokens;

pub use crate::ui::pages::{HitRegion, HudKind, NotchAction, NotchRuntime};

fn draw_popup_btn(
    canvas: &D2dCanvas<'_>,
    rt: &NotchRuntime,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    label: &str,
    primary: bool,
    accent: windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F,
    action: NotchAction,
    hits: &mut Vec<HitRegion>,
) {
    let hov = hit_hover(rt, x, y, w, h);
    let bg = if primary {
        accent
    } else if hov {
        ThemeTokens::pill_bg_active()
    } else {
        ThemeTokens::pill_bg()
    };
    let fg = if primary { rgba(12, 16, 24, 1.0) } else { ThemeTokens::text_primary() };
    canvas.fill_rounded_rect(x, y, w, h, h * 0.5, bg);
    canvas.draw_text(label, x, y, w, h, ThemeTokens::FONT_XS, FontWeight::SemiBold, TextAlign::Center, false, fg);
    hits.push(HitRegion { x, y, w, h, action });
}

/// Draws the cached Compact Pill surface (including interactive `310x60` PopupCard) centered inside the compact clip.
pub fn draw_compact_surface(
    canvas: &D2dCanvas<'_>,
    state: &AppState,
    rt: &NotchRuntime,
    compact_kind: CompactKind,
    pill_w: f32,
    pill_h: f32,
) -> Vec<HitRegion> {
    let mut hits = Vec::new();
    let s = &state.settings;
    let x0 = (COMPACT_SURF_W - pill_w) * 0.5;
    let y0 = 0.0;

    if compact_kind == CompactKind::Peek {
        return hits;
    }

    if compact_kind == CompactKind::PopupCard {
        if let Some(ref card) = rt.popup_card {
            let cy = y0 + pill_h * 0.5;
            match card {
                PopupCardState::WaterDrink { next_ml } => {
                    canvas.fill_circle(x0 + 25.0, cy, 14.0, rgba(56, 189, 248, 0.16));
                    icons::draw_water_droplet_icon(canvas, x0 + 25.0, cy, 0.85, ThemeTokens::accent_blue());
                    canvas.draw_text("Time to Drink", x0 + 46.0, y0 + 11.0, 128.0, 18.0, ThemeTokens::FONT_SM, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::text_primary());
                    canvas.draw_text(&format!("Drink {next_ml} ml"), x0 + 46.0, y0 + 30.0, 128.0, 16.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_secondary());
                    draw_popup_btn(canvas, rt, x0 + pill_w - 118.0, cy - 13.0, 52.0, 26.0, "Snooze", false, ThemeTokens::accent_blue(), NotchAction::PopupWaterSnooze, &mut hits);
                    draw_popup_btn(canvas, rt, x0 + pill_w - 61.0, cy - 13.0, 50.0, 26.0, "Drank", true, ThemeTokens::accent_blue(), NotchAction::PopupWaterDrank, &mut hits);
                }
                PopupCardState::WaterRefill => {
                    canvas.fill_circle(x0 + 25.0, cy, 14.0, rgba(56, 189, 248, 0.16));
                    icons::draw_water_droplet_icon(canvas, x0 + 25.0, cy, 0.85, ThemeTokens::accent_amber());
                    canvas.draw_text("Time to Refill", x0 + 46.0, y0 + 11.0, 180.0, 18.0, ThemeTokens::FONT_SM, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::text_primary());
                    canvas.draw_text("Your bottle is probably empty", x0 + 46.0, y0 + 30.0, 182.0, 16.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_secondary());
                    draw_popup_btn(canvas, rt, x0 + pill_w - 72.0, cy - 13.0, 60.0, 26.0, "Refilled", true, ThemeTokens::accent_blue(), NotchAction::PopupWaterRefilled, &mut hits);
                }
                PopupCardState::TodoReminder { idx, title, subtitle } => {
                    canvas.fill_circle(x0 + 25.0, cy, 14.0, rgba(52, 211, 153, 0.16));
                    icons::draw_check_icon(canvas, x0 + 25.0, cy, 1.35, 2.0, ThemeTokens::accent_green());
                    canvas.draw_text(title, x0 + 46.0, y0 + 11.0, 144.0, 18.0, ThemeTokens::FONT_SM, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::text_primary());
                    canvas.draw_text(subtitle, x0 + 46.0, y0 + 30.0, 144.0, 16.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_secondary());
                    draw_popup_btn(canvas, rt, x0 + pill_w - 110.0, cy - 13.0, 46.0, 26.0, "Later", false, ThemeTokens::accent_green(), NotchAction::PopupTodoLater(*idx), &mut hits);
                    draw_popup_btn(canvas, rt, x0 + pill_w - 59.0, cy - 13.0, 48.0, 26.0, "Done", true, ThemeTokens::accent_green(), NotchAction::PopupTodoDone(*idx), &mut hits);
                }
                PopupCardState::OcrResult { lines, text } => {
                    canvas.fill_circle(x0 + 25.0, cy, 14.0, rgba(96, 165, 250, 0.16));
                    canvas.draw_fluent_icon(icons::OCR, x0 + 11.0, cy - 14.0, 28.0, 28.0, 13.0, ThemeTokens::accent_blue());
                    let title = if *lines <= 1 { "Copied 1 line".into() } else { format!("Copied {lines} lines") };
                    canvas.draw_text(&title, x0 + 46.0, y0 + 11.0, 138.0, 18.0, ThemeTokens::FONT_SM, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::text_primary());
                    canvas.draw_text("Smart OCR · Clipboard", x0 + 46.0, y0 + 30.0, 138.0, 16.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_secondary());
                    draw_popup_btn(canvas, rt, x0 + pill_w - 118.0, cy - 13.0, 106.0, 26.0, "Ask about this text", true, ThemeTokens::accent_blue(), NotchAction::PopupAskWithText(text.clone()), &mut hits);
                }
                PopupCardState::AppNotification { app, title, body, show_preview } => {
                    canvas.fill_circle(x0 + 25.0, cy, 14.0, rgba(52, 211, 153, 0.16));
                    canvas.draw_fluent_icon(icons::TODAY, x0 + 11.0, cy - 14.0, 28.0, 28.0, 13.0, ThemeTokens::accent_green());
                    let top_line = if *show_preview && !title.is_empty() {
                        format!("{app} · {title}")
                    } else {
                        app.clone()
                    };
                    let sub_line = if *show_preview && !body.is_empty() {
                        body.as_str()
                    } else {
                        "New notification"
                    };
                    canvas.draw_text(&top_line, x0 + 46.0, y0 + 11.0, pill_w - 86.0, 18.0, ThemeTokens::FONT_SM, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::text_primary());
                    canvas.draw_text(sub_line, x0 + 46.0, y0 + 30.0, pill_w - 86.0, 16.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_secondary());
                    canvas.draw_fluent_icon(icons::CLOSE, x0 + pill_w - 30.0, y0 + 16.0, 20.0, 28.0, 9.0, ThemeTokens::text_muted());
                    hits.push(HitRegion { x: x0 + pill_w - 32.0, y: y0, w: 32.0, h: pill_h, action: NotchAction::PopupDismiss });
                    hits.push(HitRegion { x: x0, y: y0, w: pill_w - 32.0, h: pill_h, action: NotchAction::PopupOpenToday });
                }
                PopupCardState::PomodoroTransition { title, subtitle } => {
                    canvas.fill_circle(x0 + 25.0, cy, 14.0, rgba(248, 113, 113, 0.16));
                    canvas.draw_fluent_icon(icons::POMODORO, x0 + 11.0, cy - 14.0, 28.0, 28.0, 13.0, ThemeTokens::accent_rose());
                    canvas.draw_text(title, x0 + 46.0, y0 + 11.0, pill_w - 86.0, 18.0, ThemeTokens::FONT_SM, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::text_primary());
                    canvas.draw_text(subtitle, x0 + 46.0, y0 + 30.0, pill_w - 86.0, 16.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_secondary());
                    hits.push(HitRegion { x: x0, y: y0, w: pill_w, h: pill_h, action: NotchAction::PopupDismiss });
                }
            }
            hits.push(HitRegion { x: x0, y: y0, w: pill_w, h: pill_h, action: NotchAction::PopupDismiss });
            return hits;
        }
    }

    if let Some(ref hud) = rt.hud_message {
        match hud {
            HudKind::Volume { pct, muted } => {
                canvas.draw_fluent_icon(
                    if *muted || *pct == 0 { icons::MUTE } else { icons::VOLUME },
                    x0 + 14.0,
                    y0,
                    20.0,
                    pill_h,
                    12.0,
                    ThemeTokens::text_primary(),
                );
                let bx = x0 + 40.0;
                let bw = (pill_w - 86.0).max(60.0);
                let cy = y0 + pill_h * 0.5;
                canvas.fill_rounded_rect(bx, cy - 2.0, bw, 4.0, 2.0, rgba(255, 255, 255, 0.22));
                let fill_w = bw * ((*pct as f32) / 100.0).clamp(0.0, 1.0);
                if fill_w > 1.0 {
                    canvas.fill_rounded_rect(bx, cy - 2.0, fill_w, 4.0, 2.0, rgba(255, 255, 255, 0.96));
                }
                canvas.draw_text(
                    &format!("{pct}%"),
                    x0 + pill_w - 42.0,
                    y0,
                    30.0,
                    pill_h,
                    ThemeTokens::FONT_XS,
                    FontWeight::SemiBold,
                    TextAlign::Right,
                    false,
                    ThemeTokens::text_secondary(),
                );
            }
            HudKind::Brightness { pct } => {
                canvas.draw_fluent_icon(
                    icons::TODAY,
                    x0 + 14.0,
                    y0,
                    20.0,
                    pill_h,
                    12.0,
                    ThemeTokens::accent_amber(),
                );
                let bx = x0 + 40.0;
                let bw = (pill_w - 86.0).max(60.0);
                let cy = y0 + pill_h * 0.5;
                canvas.fill_rounded_rect(bx, cy - 2.0, bw, 4.0, 2.0, rgba(255, 255, 255, 0.22));
                let fill_w = bw * ((*pct as f32) / 100.0).clamp(0.0, 1.0);
                if fill_w > 1.0 {
                    canvas.fill_rounded_rect(bx, cy - 2.0, fill_w, 4.0, 2.0, ThemeTokens::accent_amber());
                }
                canvas.draw_text(
                    &format!("{pct}%"),
                    x0 + pill_w - 42.0,
                    y0,
                    30.0,
                    pill_h,
                    ThemeTokens::FONT_XS,
                    FontWeight::SemiBold,
                    TextAlign::Right,
                    false,
                    ThemeTokens::text_secondary(),
                );
            }
            HudKind::Toggle { icon, label, on } => {
                canvas.draw_fluent_icon(
                    icon,
                    x0 + 16.0,
                    y0,
                    18.0,
                    pill_h,
                    12.0,
                    if *on { ThemeTokens::text_primary() } else { ThemeTokens::text_muted() },
                );
                canvas.draw_text(
                    label,
                    x0 + 38.0,
                    y0,
                    (pill_w - 92.0).max(80.0),
                    pill_h,
                    ThemeTokens::FONT_SM,
                    FontWeight::SemiBold,
                    TextAlign::Left,
                    false,
                    ThemeTokens::text_primary(),
                );
                canvas.draw_text(
                    if *on { "On" } else { "Off" },
                    x0 + pill_w - 48.0,
                    y0,
                    32.0,
                    pill_h,
                    ThemeTokens::FONT_XS + 0.5,
                    FontWeight::SemiBold,
                    TextAlign::Right,
                    false,
                    if *on { ThemeTokens::accent_green() } else { ThemeTokens::text_muted() },
                );
            }
            HudKind::Text(msg) => {
                canvas.fill_circle(x0 + 20.0, y0 + pill_h * 0.5, 3.0, ThemeTokens::accent_green());
                canvas.draw_text(
                    msg,
                    x0 + 30.0,
                    y0,
                    (pill_w - 46.0).max(80.0),
                    pill_h,
                    ThemeTokens::FONT_XS + 0.5,
                    FontWeight::SemiBold,
                    TextAlign::Left,
                    false,
                    ThemeTokens::text_primary(),
                );
            }
        }
        return hits;
    }

    if compact_kind == CompactKind::Lyrics {
        if rt.album_art_bgra.is_some() {
            if let Some((r, g, b)) = rt.album_dominant_rgb {
                canvas.draw_bottom_ambient_glow(x0, y0, pill_w, pill_h, r, g, b, 0.36);
            }
        }
        canvas.draw_fluent_icon(icons::MUSIC, x0 + 8.0, y0, 26.0, pill_h, 13.0, ThemeTokens::text_secondary());
        let line = rt.active_lyric_text().unwrap_or_else(|| {
            match rt.lyrics_state {
                services::LyricsState::Loading => "Loading lyrics...",
                services::LyricsState::NotFound => "Lyrics not available",
                _ => rt.track_title.as_str(),
            }
        });
        canvas.draw_text(
            line,
            x0 + 36.0,
            y0,
            (pill_w - 54.0).max(80.0),
            pill_h,
            ThemeTokens::FONT_SM,
            FontWeight::SemiBold,
            TextAlign::Center,
            false,
            rgba(248, 250, 252, 0.96),
        );
        return hits;
    }

    if compact_kind == CompactKind::Minimal {
        if s.status_ring_mode != "None" {
            draw_status_ring(canvas, state, x0 + pill_w - 22.0, y0 + pill_h * 0.5);
        }
        return hits;
    }

    // Idle & Media compact pills
    if s.status_ring_mode != "None" {
        draw_status_ring(canvas, state, x0 + 22.0, y0 + pill_h * 0.5);
    }
    if s.mascot_type != "None" {
        draw_mascot(
            canvas,
            &s.mascot_type,
            x0 + 40.0,
            y0 + pill_h * 0.5,
            rt.hover_x,
            rt.hover_y,
            rt.is_playing,
            rt.mascot_phase_ms(),
        );
    }

    if compact_kind == CompactKind::Idle && s.wants_live_ihsg() {
        let ihsg = services::cached_ihsg();
        let cy = y0 + pill_h * 0.5;
        let (price_txt, pct_txt, accent_col) = if ihsg.loaded {
            (
                services::format_ihsg_price(ihsg.price),
                services::format_ihsg_pct(ihsg.change_pct),
                if ihsg.change >= 0.0 {
                    ThemeTokens::accent_green()
                } else {
                    ThemeTokens::accent_rose()
                },
            )
        } else if ihsg.failed {
            ("--".into(), "Offline".into(), ThemeTokens::text_muted())
        } else {
            ("...".into(), String::new(), ThemeTokens::text_muted())
        };

        if s.idle_notch_view == "Both" && s.show_date_time {
            canvas.fill_circle(x0 + 56.0, cy, 2.6, accent_col);
            canvas.draw_text("IHSG", x0 + 63.0, y0, 28.0, pill_h, ThemeTokens::FONT_XS, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_muted());
            canvas.draw_text(&price_txt, x0 + 93.0, y0, 44.0, pill_h, ThemeTokens::FONT_SM, FontWeight::Bold, TextAlign::Left, false, rgba(248, 250, 252, 1.0));
            canvas.draw_text(&pct_txt, x0 + 138.0, y0, 52.0, pill_h, ThemeTokens::FONT_XS, FontWeight::SemiBold, TextAlign::Left, false, accent_col);
            canvas.fill_circle(x0 + 199.0, cy, 1.4, rgba(255, 255, 255, 0.25));
            let clock = LocalDateTime::now().format_hhmm();
            canvas.draw_text(&clock, x0 + pill_w - 56.0, y0, 44.0, pill_h, ThemeTokens::FONT_SM + 0.5, FontWeight::Bold, TextAlign::Right, false, rgba(248, 250, 252, 1.0));
        } else {
            canvas.fill_circle(x0 + 57.0, cy, 2.6, accent_col);
            canvas.draw_text("IHSG", x0 + 64.0, y0, 28.0, pill_h, ThemeTokens::FONT_XS, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_muted());
            canvas.draw_text(&price_txt, x0 + 94.0, y0, 44.0, pill_h, ThemeTokens::FONT_SM, FontWeight::Bold, TextAlign::Left, false, rgba(248, 250, 252, 1.0));
            canvas.draw_text(&pct_txt, x0 + 140.0, y0, 56.0, pill_h, ThemeTokens::FONT_XS, FontWeight::SemiBold, TextAlign::Right, false, accent_col);
        }
    } else if s.show_date_time {
        let clock = LocalDateTime::now().format_hhmm();
        if compact_kind == CompactKind::Media {
            canvas.draw_text(
                &clock,
                x0 + 38.0,
                y0,
                (pill_w - 86.0).max(52.0),
                pill_h,
                15.0,
                FontWeight::Bold,
                TextAlign::Center,
                false,
                rgba(248, 250, 252, 1.0),
            );
        } else {
            canvas.draw_text(
                &clock,
                x0 + pill_w - 60.0,
                y0,
                44.0,
                pill_h,
                ThemeTokens::FONT_SM + 0.5,
                FontWeight::Bold,
                TextAlign::Right,
                false,
                rgba(248, 250, 252, 1.0),
            );
        }
    }
    hits
}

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
    let raised_header =
        matches!(page_id, "Music" | "Shelf" | "Todo") && !rt.todo_show_calendar && !rt.todo_show_notes;
    let bar_h = if raised_header { 54.0 } else { 30.0 };
    let lyrics_split = page_id == "Music" && rt.show_lyrics_inline && s.show_lyrics;

    if page_id == "Music" && rt.album_art_bgra.is_some() {
        if let Some((r, g, b)) = rt.album_dominant_rgb {
            let glow_alpha = if lyrics_split { 0.75 } else { 0.42 };
            canvas.draw_bottom_ambient_glow(ox, 0.0, surf_w, surf_h, r, g, b, glow_alpha);
        }
    }

    if s.frosted_glass && s.notch_style == "Floating" {
        canvas.fill_gradient_rounded_rect(
            ox + 1.0,
            1.0,
            surf_w - 2.0,
            28.0,
            20.0,
            rgba(255, 255, 255, 0.06),
            rgba(255, 255, 255, 0.0),
            true,
        );
    }

    if !lyrics_split {
        let mut lx = ox + if raised_header { 32.0 } else { 18.0 };
        if page_id == "Todo" {
            let w_todo = canvas.measure_text_width("Todo", ThemeTokens::FONT_SM + 0.5, FontWeight::Bold);
            canvas.draw_text(
                "Todo",
                lx,
                0.0,
                w_todo + 2.0,
                bar_h,
                ThemeTokens::FONT_SM + 0.5,
                FontWeight::Bold,
                TextAlign::Left,
                false,
                ThemeTokens::text_primary(),
            );
            canvas.draw_text(
                "List",
                lx + w_todo + 1.0,
                0.0,
                40.0,
                bar_h,
                ThemeTokens::FONT_SM + 0.5,
                FontWeight::Bold,
                TextAlign::Left,
                false,
                ThemeTokens::accent_green(),
            );
            if rt.todo_show_notes {
                canvas.draw_text(
                    "· Notes",
                    lx + w_todo + 28.0,
                    0.0,
                    58.0,
                    bar_h,
                    ThemeTokens::FONT_SM + 0.5,
                    FontWeight::Bold,
                    TextAlign::Left,
                    false,
                    rgba(250, 204, 21, 1.0),
                );
                lx += w_todo + 78.0;
            } else {
                lx += w_todo + 36.0;
            }
        } else if page_id == "Shelf" {
            canvas.draw_text(
                "Shelf",
                lx,
                0.0,
                72.0,
                bar_h,
                ThemeTokens::FONT_SM + 0.5,
                FontWeight::Bold,
                TextAlign::Left,
                false,
                ThemeTokens::text_primary(),
            );
            lx += 52.0;
        } else if page_id != "Music" {
            let lbl = if page_id == "Tools" {
                "Ask Intip"
            } else {
                crate::model::page_meta(page_id).title
            };
            canvas.draw_text(
                lbl,
                lx,
                0.0,
                96.0,
                bar_h,
                ThemeTokens::FONT_SM + 0.5,
                FontWeight::SemiBold,
                TextAlign::Left,
                false,
                ThemeTokens::text_secondary(),
            );
            lx += 76.0;
        }

        if s.mascot_type != "None" {
            draw_mascot(
                canvas,
                &s.mascot_type,
                lx + 6.0,
                bar_h * 0.5,
                rt.hover_x - ox,
                rt.hover_y,
                rt.is_playing,
                rt.mascot_phase_ms(),
            );
        }

        // Centered header: status ring + regular date + bold time
        if s.show_date_time {
            let now = LocalDateTime::now();
            let date_str = now.format_notch_date();
            let time_str = now.format_hhmm();
            let date_w = canvas.measure_text_width(&date_str, 13.0, FontWeight::Normal);
            let time_w = canvas.measure_text_width(&time_str, 13.0, FontWeight::Bold);
            let ring_w = if s.status_ring_mode != "None" { 23.0 } else { 0.0 };
            let total_w = ring_w + date_w + 6.0 + time_w;
            let hx = ox + (surf_w - total_w) * 0.5;
            if ring_w > 0.0 {
                draw_status_ring(canvas, state, hx + 6.0, bar_h * 0.5);
            }
            canvas.draw_text(
                &date_str,
                hx + ring_w,
                0.0,
                date_w + 4.0,
                bar_h,
                13.0,
                FontWeight::Normal,
                TextAlign::Left,
                false,
                rgba(241, 245, 249, 0.88),
            );
            canvas.draw_text(
                &time_str,
                hx + ring_w + date_w + 6.0,
                0.0,
                time_w + 4.0,
                bar_h,
                13.0,
                FontWeight::Bold,
                TextAlign::Left,
                false,
                rgba(255, 255, 255, 1.0),
            );
        }

        if draw_static_eq && page_id != "Shelf" && rt.is_playing {
            draw_static_equalizer(canvas, ox + surf_w - 47.0, bar_h * 0.5, true);
        }

        if rt.pomo_running && page_id != "Pomodoro" {
            let px = ox + surf_w - 86.0;
            let txt = format!("{:02}:{:02}", rt.pomo_remaining_sec / 60, rt.pomo_remaining_sec % 60);
            canvas.fill_rounded_rect(px, 6.0, 44.0, 18.0, 9.0, rgba(52, 211, 153, 0.18));
            canvas.draw_text(
                &txt,
                px,
                6.0,
                44.0,
                18.0,
                ThemeTokens::FONT_XS,
                FontWeight::SemiBold,
                TextAlign::Center,
                false,
                rgba(110, 231, 183, 1.0),
            );
        }
    }

    // Active page stage
    let side_pad = if lyrics_split { 22.0 } else if raised_header { 32.0 } else { 18.0 };
    let stage_x = ox + side_pad;
    let stage_w = surf_w - 2.0 * side_pad;
    let (stage_y, dots_h, stage_h) = if page_id == "Music" {
        (24.0, 22.0, surf_h - 34.0)
    } else if raised_header {
        (50.0, 22.0, surf_h - 68.0)
    } else {
        (bar_h + 2.0, 24.0, (surf_h - bar_h - 28.0).max(80.0))
    };

    match page_id {
        "Music" => pages::music::draw(canvas, state, rt, stage_x, stage_y, stage_w, stage_h, &mut hits),
        "Pomodoro" => pages::pomodoro::draw(canvas, state, rt, stage_x, stage_y, stage_w, stage_h, &mut hits),
        "Water" => pages::water::draw(canvas, state, rt, stage_x, stage_y, stage_w, stage_h, &mut hits),
        "Todo" => pages::todo::draw(canvas, state, rt, stage_x, stage_y, stage_w, stage_h, &mut hits),
        "Shelf" => pages::shelf::draw(canvas, state, rt, stage_x, stage_y, stage_w, stage_h, &mut hits),
        "Today" => pages::today::draw(canvas, state, rt, stage_x, stage_y, stage_w, stage_h, &mut hits),
        "Widgets" => pages::widgets::draw(canvas, state, stage_x, stage_y, stage_w, stage_h),
        "Calendar" => pages::calendar::draw(canvas, state, rt, stage_x, stage_y, stage_w, stage_h, &mut hits),
        "Prayer" => pages::prayer::draw(canvas, state, stage_x, stage_y, stage_w, stage_h),
        "Tools" => pages::tools::draw(canvas, rt, stage_x, stage_y, stage_w, stage_h, &mut hits),
        _ => pages::music::draw(canvas, state, rt, stage_x, stage_y, stage_w, stage_h, &mut hits),
    }

    // Left / right edge navigation chevrons
    let pages = &s.enabled_pages;
    if pages.len() > 1 && !lyrics_split {
        let cur_idx = pages.iter().position(|p| p.eq_ignore_ascii_case(page_id)).unwrap_or(0);
        let cy = surf_h * 0.5 - 12.0;
        let l_col = if cur_idx > 0 {
            if hit_hover(rt, ox + 2.0, cy, 14.0, 24.0) {
                rgba(255, 255, 255, 0.85)
            } else {
                rgba(255, 255, 255, 0.34)
            }
        } else {
            rgba(255, 255, 255, 0.14)
        };
        canvas.draw_fluent_icon(icons::CHEVRON_LEFT, ox + 2.0, cy, 14.0, 24.0, 9.0, l_col);
        if cur_idx > 0 {
            hits.push(HitRegion { x: ox + 2.0, y: cy, w: 14.0, h: 24.0, action: NotchAction::PrevPage });
        }

        let r_col = if cur_idx + 1 < pages.len() {
            if hit_hover(rt, ox + surf_w - 16.0, cy, 14.0, 24.0) {
                rgba(255, 255, 255, 0.85)
            } else {
                rgba(255, 255, 255, 0.34)
            }
        } else {
            rgba(255, 255, 255, 0.14)
        };
        canvas.draw_fluent_icon(icons::CHEVRON_RIGHT, ox + surf_w - 16.0, cy, 14.0, 24.0, 9.0, r_col);
        if cur_idx + 1 < pages.len() {
            hits.push(HitRegion { x: ox + surf_w - 16.0, y: cy, w: 14.0, h: 24.0, action: NotchAction::NextPage });
        }
    }

    let nav_t = rt.dots_hover_t.clamp(0.0, 1.0);
    let dots_y = surf_h - dots_h * 0.5 - 7.0 + 16.0 * nav_t;
    if !lyrics_split || rt.dots_hover_t > 0.02 {
        let smooth_nav = nav_t > 0.005 && nav_t < 0.995;
        canvas.with_no_snap_text(smooth_nav, || {
            draw_page_dots(canvas, state, rt, page_id, ox, dots_y, surf_w, dots_h, &mut hits);
        });
    }

    // Header fallback hit region goes LAST so page top-right toggles (Shelf, Clear, < Tasks) always win hit-testing
    hits.push(HitRegion {
        x: ox + 12.0,
        y: 0.0,
        w: surf_w - 24.0,
        h: if lyrics_split { 14.0 } else { bar_h },
        action: NotchAction::ToggleExpand,
    });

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

/// Offscreen composite for `--screenshot <png> --state ... [--style classic|floating]`.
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
    let b_alpha = if state.settings.frosted_glass {
        0.16
    } else if classic {
        0.0
    } else {
        0.12
    };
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
                let offset_x = sx - (COMPACT_SURF_W - geom.w) * 0.5;
                let tx = windows::Foundation::Numerics::Matrix3x2::translation(offset_x, sy);
                canvas.ctx.SetTransform(&tx);
            }
            let _ = draw_compact_surface(canvas, state, rt, compact_kind, geom.w, geom.h);
            if compact_kind == CompactKind::Media {
                unsafe {
                    let tx = windows::Foundation::Numerics::Matrix3x2::translation(sx, sy);
                    canvas.ctx.SetTransform(&tx);
                }
                draw_static_equalizer(canvas, geom.w - 32.0, geom.h * 0.5, rt.is_playing);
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
    let ht = if state.settings.show_page_icons_on_hover {
        rt.dots_hover_t.clamp(0.0, 1.0)
    } else {
        0.0
    };

    if ht > 0.25 {
        let alpha = ((ht - 0.25) / 0.75).clamp(0.0, 1.0);
        let btn_w = 24.0;
        let gap = 3.0;
        let div_w = 8.0;
        let gear_w = 24.0;
        let total_w = (pages.len() as f32) * (btn_w + gap) + div_w + gear_w + 10.0;
        let cap_x = sx + (sw - total_w) * 0.5;
        let cap_y = y + 1.0;
        let cap_h = 22.0;

        canvas.fill_rounded_rect(cap_x, cap_y, total_w, cap_h, 11.0, rgba(255, 255, 255, 0.09 * alpha));
        canvas.draw_rounded_rect(cap_x, cap_y, total_w, cap_h, 11.0, 1.0, rgba(255, 255, 255, 0.12 * alpha));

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
                    rgba(255, 255, 255, (if active { 0.14 } else { 0.08 }) * alpha),
                );
            }
            let mut col = if active {
                icons::page_accent_color(id)
            } else {
                ThemeTokens::text_secondary()
            };
            col.a *= alpha;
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

        canvas.draw_line(
            cx + 2.0,
            cap_y + 5.0,
            cx + 2.0,
            cap_y + cap_h - 5.0,
            1.0,
            rgba(255, 255, 255, 0.14 * alpha),
        );
        cx += div_w;

        let ghov = hit_hover(rt, cx, y, gear_w, h);
        if ghov {
            canvas.fill_rounded_rect(cx, cap_y + 2.0, gear_w, cap_h - 4.0, 8.0, rgba(255, 255, 255, 0.10 * alpha));
        }
        let mut gcol = if ghov { ThemeTokens::text_primary() } else { ThemeTokens::text_secondary() };
        gcol.a *= alpha;
        canvas.draw_fluent_icon(icons::SETTINGS, cx, cap_y, gear_w, cap_h, 11.0, gcol);
        hits.push(HitRegion {
            x: cx,
            y,
            w: gear_w,
            h,
            action: NotchAction::OpenSettings,
        });
    } else {
        let alpha = (1.0 - ht * 4.0).clamp(0.0, 1.0);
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
            let mut col = if active { ThemeTokens::dot_active() } else { ThemeTokens::dot_inactive() };
            col.a *= alpha;
            canvas.fill_rounded_rect(cx, cy, dw, ThemeTokens::DOT_HEIGHT, ThemeTokens::DOT_HEIGHT * 0.5, col);
            hits.push(HitRegion {
                x: cx - 2.0,
                y,
                w: dw + 4.0,
                h,
                action: NotchAction::SelectPage(id.clone()),
            });
            cx += dw + gap;
        }
    }
}

fn draw_status_ring(canvas: &D2dCanvas<'_>, state: &AppState, cx: f32, cy: f32) {
    let s = &state.settings;
    let mut show_bolt = false;
    let mut show_drop = false;
    let mut show_check = false;
    let (progress, color) = match s.status_ring_mode.as_str() {
        "Tasks" => {
            let total = state.todos.len().max(1) as f32;
            let done = state.todos.iter().filter(|t| t.is_done).count() as f32;
            show_check = !state.todos.is_empty() && done >= total;
            (done / total, ThemeTokens::accent_green())
        }
        "Battery" => {
            let (pct, charging, _) = services::get_battery_status();
            show_bolt = charging;
            let col = if pct <= 20 {
                ThemeTokens::accent_rose()
            } else if charging {
                ThemeTokens::accent_green()
            } else {
                ThemeTokens::accent_blue()
            };
            (pct as f32 / 100.0, col)
        }
        _ => {
            show_drop = true;
            (
                (s.water_consumed_ml as f32 / s.water_goal_ml() as f32).clamp(0.0, 1.0),
                ThemeTokens::accent_blue(),
            )
        }
    };
    canvas.draw_arc_ring(cx, cy, 7.4, 2.2, progress.max(0.08), color, rgba(255, 255, 255, 0.18));
    if show_bolt {
        icons::draw_lightning_icon(canvas, cx, cy, 0.85, color);
    } else if show_drop {
        icons::draw_water_droplet_icon(canvas, cx, cy, 0.34, color);
    } else if show_check {
        icons::draw_check_icon(canvas, cx, cy, 0.72, 1.2, color);
    }
}

fn draw_static_equalizer(canvas: &D2dCanvas<'_>, x: f32, cy: f32, playing: bool) {
    let heights = if playing {
        [5.5_f32, 10.5, 13.0, 9.5, 5.0]
    } else {
        [3.4_f32, 5.0, 6.5, 4.8, 3.4]
    };
    for (i, h) in heights.iter().enumerate() {
        let bx = x + (i as f32) * 3.6;
        canvas.fill_rounded_rect(
            bx,
            cy - h * 0.5,
            2.1,
            *h,
            1.0,
            rgba(241, 245, 249, if playing { 0.94 } else { 0.72 }),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ClipboardEntry, TodoItem};
    use crate::platform::compositor::{COMPACT_SURF_H, COMPACT_SURF_W};
    use crate::platform::gfx::GfxDevice;

    fn eval_page_hits(state: &AppState, rt: &NotchRuntime, page_id: &str, w: f32, h: f32) -> Vec<HitRegion> {
        unsafe {
            let _ = windows::Win32::System::WinRT::RoInitialize(
                windows::Win32::System::WinRT::RO_INIT_SINGLETHREADED,
            );
        }
        let gfx = GfxDevice::new().expect("GfxDevice");
        gfx.eval_canvas(
            crate::platform::compositor::PAGE_SURF_W,
            crate::platform::compositor::PAGE_SURF_H,
            |canvas| {
                let ox = (crate::platform::compositor::PAGE_SURF_W - w) * 0.5;
                draw_expanded_surface_at(canvas, state, rt, page_id, ox, w, h, false)
            },
        )
        .expect("eval_canvas")
    }

    #[test]
    fn expanded_pages_hit_regions_valid_and_cause_effect_honest() {
        let mut st = AppState::default();
        st.settings.enabled_pages = vec!["Music".into(), "Shelf".into(), "Todo".into()];
        let mut rt = NotchRuntime::new(&st, false);

        // 1. Idle Music: NO MediaScrub when has_media_session == false; header ToggleExpand MUST exist
        let idle_hits = eval_page_hits(&st, &rt, "Music", 396.0, 172.0);
        assert!(
            !idle_hits.iter().any(|h| matches!(h.action, NotchAction::MediaScrub { .. })),
            "MediaScrub must not be clickable when nothing is playing"
        );
        assert!(
            idle_hits.iter().any(|h| matches!(h.action, NotchAction::ToggleExpand) && h.y < 30.0),
            "Header ToggleExpand hit region must exist so Click mode can close notch"
        );
        for h in &idle_hits {
            if matches!(
                h.action,
                NotchAction::ToggleLyrics
                    | NotchAction::MediaPrev
                    | NotchAction::MediaPlayPause
                    | NotchAction::MediaNext
                    | NotchAction::ToggleVolumePopover
            ) {
                for dot in idle_hits.iter().filter(|hit| matches!(hit.action, NotchAction::SelectPage(_))) {
                    assert!(h.y + h.h <= dot.y, "Music control overlaps navigation: {h:?}, {dot:?}");
                }
            }
        }

        // 2. When show_lyrics is false in Settings, ToggleLyrics hit must NOT be emitted
        st.settings.show_lyrics = false;
        let no_lyr_hits = eval_page_hits(&st, &rt, "Music", 396.0, 172.0);
        assert!(!no_lyr_hits.iter().any(|h| matches!(h.action, NotchAction::ToggleLyrics)));

        // 3. Shelf: top-right Files/Clipboard toggles must precede ToggleExpand fallback,
        //    and ClipClear must not appear when all clipboard items are pinned
        st.settings.show_lyrics = true;
        rt.shelf_tab_clipboard = true;
        st.clipboard_history = vec![ClipboardEntry {
            text: "pinned".into(),
            time_label: "10:00".into(),
            is_pinned: true,
        }];
        let shelf_hits = eval_page_hits(&st, &rt, "Shelf", 396.0, 172.0);
        let tab_pos = shelf_hits.iter().position(|h| matches!(h.action, NotchAction::ShelfTabFiles)).unwrap();
        let hdr_pos = shelf_hits.iter().position(|h| matches!(h.action, NotchAction::ToggleExpand)).unwrap();
        assert!(tab_pos < hdr_pos, "ShelfTabFiles must come before ToggleExpand fallback");
        assert!(
            !shelf_hits.iter().any(|h| matches!(h.action, NotchAction::ClipClear)),
            "ClipClear must be hidden when only pinned items exist"
        );

        // 4. Todo Calendar mode: < Tasks button must not overlap Sync .ics or + Event or left card
        rt.todo_show_calendar = true;
        let cal_hits = eval_page_hits(&st, &rt, "Todo", 644.0, 216.0);
        let back = cal_hits.iter().find(|h| matches!(h.action, NotchAction::TodoToggleCalendar)).unwrap();
        for other in cal_hits.iter().filter(|h| matches!(h.action, NotchAction::CalendarSyncIcs | NotchAction::CalendarAddQuick)) {
            let ix = (back.x + back.w).min(other.x + other.w) - back.x.max(other.x);
            let iy = (back.y + back.h).min(other.y + other.h) - back.y.max(other.y);
            assert!(ix <= 0.0 || iy <= 0.0, "< Tasks overlaps calendar button: {back:?} vs {other:?}");
        }
        assert!(back.y < 32.0, "< Tasks should sit in top header row, not over bottom card: {back:?}");

        // 5. Todo add mode & pagination with 3+ todos
        rt.todo_show_calendar = false;
        rt.todo_adding = true;
        let add_hits = eval_page_hits(&st, &rt, "Todo", 396.0, 172.0);
        assert!(add_hits.iter().any(|h| matches!(h.action, NotchAction::TodoFocusTime)));

        rt.todo_adding = false;
        st.todos = vec![
            TodoItem { title: "a".into(), is_done: false, time_label: "09:00".into(), is_daily: false },
            TodoItem { title: "b".into(), is_done: false, time_label: "10:00".into(), is_daily: false },
            TodoItem { title: "c".into(), is_done: false, time_label: "11:00".into(), is_daily: false },
        ];
        rt.todo_page_offset = 0;
        let pag_hits = eval_page_hits(&st, &rt, "Todo", 396.0, 172.0);
        assert!(pag_hits.iter().any(|h| matches!(h.action, NotchAction::TodoPageNext)));
        assert!(pag_hits.iter().any(|h| matches!(h.action, NotchAction::TodoToggleNotes)));

        // 6. Todo Notes split view (644x252): < Tasks, Calendar, + New, MS App, Save, and NoteSelect hits non-overlapping
        rt.todo_show_notes = true;
        st.notes = vec![crate::model::NoteItem {
            id: "n1".into(),
            title: "Sprint Notes".into(),
            body: "Test body".into(),
            color: "Yellow".into(),
            is_pinned: true,
            source: "OneNote".into(),
            external_id: "pg-1".into(),
            updated_label: "17:20".into(),
            updated_ts: 100,
        }];
        let notes_hits = eval_page_hits(&st, &rt, "Todo", 644.0, 252.0);
        let back_notes = notes_hits.iter().find(|h| matches!(h.action, NotchAction::TodoToggleNotes)).unwrap();
        assert!(back_notes.y < 32.0, "< Tasks pill must sit cleanly in top header");
        assert!(notes_hits.iter().any(|h| matches!(h.action, NotchAction::TodoToggleCalendar)));
        assert!(notes_hits.iter().any(|h| matches!(h.action, NotchAction::NoteNew)));
        assert!(notes_hits.iter().any(|h| matches!(h.action, NotchAction::NoteOpenExternal)));
        assert!(notes_hits.iter().any(|h| matches!(h.action, NotchAction::NoteSave)));
        assert!(notes_hits.iter().any(|h| matches!(h.action, NotchAction::NoteSelect(0))));
    }

    #[test]
    fn popup_card_310x60_has_clickable_action_hits() {
        unsafe {
            let _ = windows::Win32::System::WinRT::RoInitialize(
                windows::Win32::System::WinRT::RO_INIT_SINGLETHREADED,
            );
        }
        let st = AppState::default();
        let gfx = GfxDevice::new().expect("GfxDevice");
        let mut rt = NotchRuntime::new(&st, false);

        rt.popup_card = Some(PopupCardState::WaterDrink { next_ml: 250 });
        let water_hits = gfx
            .eval_canvas(COMPACT_SURF_W, COMPACT_SURF_H, |c| {
                draw_compact_surface(c, &st, &rt, CompactKind::PopupCard, 310.0, 60.0)
            })
            .expect("water popup hits");
        assert!(water_hits.iter().any(|h| matches!(h.action, NotchAction::PopupWaterDrank)));
        assert!(water_hits.iter().any(|h| matches!(h.action, NotchAction::PopupWaterSnooze)));

        rt.popup_card = Some(PopupCardState::OcrResult { lines: 3, text: "Hello".into() });
        let ocr_hits = gfx
            .eval_canvas(COMPACT_SURF_W, COMPACT_SURF_H, |c| {
                draw_compact_surface(c, &st, &rt, CompactKind::PopupCard, 310.0, 60.0)
            })
            .expect("ocr popup hits");
        assert!(ocr_hits.iter().any(|h| matches!(h.action, NotchAction::PopupAskWithText(_))));
    }

    #[test]
    fn compact_idle_ihsg_and_both_modes_render_cleanly() {
        unsafe {
            let _ = windows::Win32::System::WinRT::RoInitialize(
                windows::Win32::System::WinRT::RO_INIT_SINGLETHREADED,
            );
        }
        services::market::set_cached_ihsg_for_test(services::IhsgSnapshot {
            price: 7285.42,
            prev_close: 7210.0,
            change: 75.42,
            change_pct: 1.046,
            updated_hhmm: "10:15".into(),
            loaded: true,
            failed: false,
        });
        let gfx = GfxDevice::new().expect("GfxDevice");
        let mut st = AppState::default();
        let rt = NotchRuntime::new(&st, false);

        for mode in ["IHSG", "Both"] {
            st.settings.idle_notch_view = mode.into();
            let g = crate::notch::geometry::compact_idle_geom(&st.settings.idle_notch_view, st.settings.show_date_time);
            gfx.eval_canvas(COMPACT_SURF_W, COMPACT_SURF_H, |c| {
                draw_compact_surface(c, &st, &rt, CompactKind::Idle, g.w, g.h)
            })
            .expect("draw compact IHSG idle pill");
        }
    }
}
