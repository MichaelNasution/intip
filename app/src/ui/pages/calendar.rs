use crate::model::AppState;
use crate::platform::gfx::{rgba, D2dCanvas, FontWeight, TextAlign};
use crate::time_util::{month_full, weekday_full, LocalDateTime};
use crate::ui::pages::{hit_hover, HitRegion, NotchAction, NotchRuntime};
use crate::ui::theme::ThemeTokens;

pub fn draw(canvas: &D2dCanvas<'_>, state: &AppState, rt: &NotchRuntime, x: f32, y: f32, w: f32, h: f32, hits: &mut Vec<HitRegion>) {
    let now = LocalDateTime::now();
    let s = &state.settings;

    if s.calendar_default_week {
        // 7-day horizontal strip honoring calendar_week_monday
        let start_wd = if s.calendar_week_monday { 1 } else { 0 };
        let offset_from_start = ((now.weekday as i32) - start_wd).rem_euclid(7) as i64;
        let labels_sun = ["S", "M", "T", "W", "T", "F", "S"];
        let cell_w = (w - 18.0) / 7.0;
        let strip_h = 34.0;
        canvas.fill_rounded_rect(x, y + 2.0, w, strip_h, 9.0, ThemeTokens::card_bg());
        canvas.draw_rounded_rect(x, y + 2.0, w, strip_h, 9.0, 1.0, ThemeTokens::card_border());
        for i in 0..7 {
            let wd = ((start_wd + i) % 7) as usize;
            let delta = (i as i64) - offset_from_start;
            let (_, _, day_num) = now.add_days(delta);
            let is_today = delta == 0;
            let cx = x + 9.0 + (i as f32) * cell_w;
            if is_today {
                canvas.fill_rounded_rect(cx + 4.0, y + 4.0, cell_w - 8.0, strip_h - 4.0, 7.0, ThemeTokens::accent_blue_fill());
                canvas.draw_rounded_rect(cx + 4.0, y + 4.0, cell_w - 8.0, strip_h - 4.0, 7.0, 1.0, ThemeTokens::accent_blue_border());
            }
            canvas.draw_text(labels_sun[wd], cx, y + 3.0, cell_w, 13.0, ThemeTokens::FONT_XS, FontWeight::Bold, TextAlign::Center, false, if is_today { ThemeTokens::text_primary() } else { ThemeTokens::text_muted() });
            canvas.draw_text(&day_num.to_string(), cx, y + 16.0, cell_w, 16.0, ThemeTokens::FONT_SM, FontWeight::Bold, TextAlign::Center, false, ThemeTokens::text_primary());
        }

        let ey = y + strip_h + 8.0;
        canvas.draw_text("UPCOMING", x, ey, (w - 130.0).max(40.0), 20.0, ThemeTokens::FONT_XS, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::text_muted());

        let sync_hov = hit_hover(rt, x + w - 126.0, ey, 62.0, 20.0);
        canvas.fill_rounded_rect(x + w - 126.0, ey, 62.0, 20.0, ThemeTokens::RADIUS_SM, if sync_hov { ThemeTokens::pill_bg_active() } else { ThemeTokens::pill_bg() });
        canvas.draw_text("Sync .ics", x + w - 126.0, ey, 62.0, 20.0, ThemeTokens::FONT_XS, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_secondary());
        hits.push(HitRegion { x: x + w - 126.0, y: ey, w: 62.0, h: 20.0, action: NotchAction::CalendarSyncIcs });

        let add_hov = hit_hover(rt, x + w - 58.0, ey, 58.0, 20.0);
        canvas.fill_rounded_rect(x + w - 58.0, ey, 58.0, 20.0, ThemeTokens::RADIUS_SM, if add_hov { ThemeTokens::pill_bg_active() } else { ThemeTokens::pill_bg() });
        canvas.draw_text("+ Event", x + w - 58.0, ey, 58.0, 20.0, ThemeTokens::FONT_XS, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_primary());
        hits.push(HitRegion { x: x + w - 58.0, y: ey, w: 58.0, h: 20.0, action: NotchAction::CalendarAddQuick });

        let ry = ey + 24.0;
        if let Some(ev) = state.events.first() {
            canvas.fill_rounded_rect(x, ry, w, 24.0, 7.0, rgba(255, 255, 255, 0.05));
            canvas.draw_text(&format!("{} · {} ({})", ev.title, ev.time_label, ev.source), x + 10.0, ry, w - 20.0, 24.0, ThemeTokens::FONT_XS + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
        } else {
            canvas.draw_text("No upcoming events", x, ry, w, 22.0, ThemeTokens::FONT_XS + 0.5, FontWeight::Normal, TextAlign::Center, false, ThemeTokens::text_muted());
        }
        return;
    }

    let lw = 96.0;
    let card_h = (h - 10.0).max(82.0);
    canvas.fill_rounded_rect(x, y + 4.0, lw, card_h, ThemeTokens::RADIUS_MD, ThemeTokens::card_bg());
    canvas.draw_rounded_rect(x, y + 4.0, lw, card_h, ThemeTokens::RADIUS_MD, 1.0, ThemeTokens::card_border());
    canvas.draw_text(&month_full(now.month).to_uppercase(), x, y + 10.0, lw, 14.0, ThemeTokens::FONT_XS, FontWeight::Bold, TextAlign::Center, false, ThemeTokens::accent_blue());
    canvas.draw_text(&now.day.to_string(), x, y + 24.0, lw, 36.0, ThemeTokens::FONT_XL + 3.0, FontWeight::Bold, TextAlign::Center, false, ThemeTokens::text_primary());
    canvas.draw_text(weekday_full(now.weekday), x, y + 60.0, lw, 14.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Center, false, ThemeTokens::text_secondary());

    // Mini weekday strip at bottom of card reflecting Sunday/Monday preference
    let start_wd = if s.calendar_week_monday { 1 } else { 0 };
    let labels_sun = ["S", "M", "T", "W", "T", "F", "S"];
    let mw = (lw - 12.0) / 7.0;
    for i in 0..7 {
        let wd = ((start_wd + i) % 7) as u32;
        let is_today = wd == now.weekday;
        canvas.draw_text(
            labels_sun[wd as usize],
            x + 6.0 + (i as f32) * mw,
            y + 75.0,
            mw,
            13.0,
            ThemeTokens::FONT_XS,
            FontWeight::Bold,
            TextAlign::Center,
            false,
            if is_today { ThemeTokens::accent_blue() } else { ThemeTokens::text_muted() },
        );
    }

    let rx = x + lw + 12.0;
    let rw = w - lw - 12.0;
    canvas.draw_text("UPCOMING", rx, y + 4.0, (rw - 130.0).max(40.0), 20.0, ThemeTokens::FONT_XS, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::text_muted());

    let sync_hov = hit_hover(rt, rx + rw - 126.0, y + 2.0, 62.0, 20.0);
    canvas.fill_rounded_rect(rx + rw - 126.0, y + 2.0, 62.0, 20.0, ThemeTokens::RADIUS_SM, if sync_hov { ThemeTokens::pill_bg_active() } else { ThemeTokens::pill_bg() });
    canvas.draw_text("Sync .ics", rx + rw - 126.0, y + 2.0, 62.0, 20.0, ThemeTokens::FONT_XS, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_secondary());
    hits.push(HitRegion { x: rx + rw - 126.0, y: y + 2.0, w: 62.0, h: 20.0, action: NotchAction::CalendarSyncIcs });

    let add_hov = hit_hover(rt, rx + rw - 58.0, y + 2.0, 58.0, 20.0);
    canvas.fill_rounded_rect(rx + rw - 58.0, y + 2.0, 58.0, 20.0, ThemeTokens::RADIUS_SM, if add_hov { ThemeTokens::pill_bg_active() } else { ThemeTokens::pill_bg() });
    canvas.draw_text("+ Event", rx + rw - 58.0, y + 2.0, 58.0, 20.0, ThemeTokens::FONT_XS, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_primary());
    hits.push(HitRegion { x: rx + rw - 58.0, y: y + 2.0, w: 58.0, h: 20.0, action: NotchAction::CalendarAddQuick });

    let mut ry = y + 28.0;
    if state.events.is_empty() {
        canvas.fill_rounded_rect(rx, ry, rw, (h - 36.0).max(56.0), ThemeTokens::RADIUS_MD, ThemeTokens::card_bg());
        canvas.draw_text("No upcoming events", rx + 10.0, ry + 14.0, rw - 20.0, 18.0, ThemeTokens::FONT_SM, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_primary());
        canvas.draw_text("Set an .ics URL in Settings or click + Event", rx + 10.0, ry + 34.0, rw - 20.0, 16.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Center, false, ThemeTokens::text_muted());
        return;
    }

    for ev in state.events.iter().take(2) {
        canvas.fill_rounded_rect(rx, ry, rw, 28.0, 8.0, ThemeTokens::card_bg());
        canvas.draw_text(&ev.title, rx + 9.0, ry + 2.0, rw - 18.0, 14.0, ThemeTokens::FONT_XS + 1.0, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
        canvas.draw_text(&format!("{} - {}", ev.time_label, ev.source), rx + 9.0, ry + 14.0, rw - 18.0, 13.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_secondary());
        ry += 32.0;
    }
}
