use crate::model::AppState;
use crate::platform::gfx::{rgba, D2dCanvas, FontWeight, TextAlign};
use crate::time_util::{month_full, weekday_full, LocalDateTime};
use crate::ui::pages::{HitRegion, NotchAction};
use crate::ui::theme::ThemeTokens;

pub fn draw(canvas: &D2dCanvas<'_>, state: &AppState, x: f32, y: f32, w: f32, h: f32, hits: &mut Vec<HitRegion>) {
    let now = LocalDateTime::now();
    let lw = 96.0;
    canvas.fill_rounded_rect(x, y + 4.0, lw, (h - 10.0).max(82.0), ThemeTokens::RADIUS_MD, ThemeTokens::card_bg());
    canvas.draw_rounded_rect(x, y + 4.0, lw, (h - 10.0).max(82.0), ThemeTokens::RADIUS_MD, 1.0, ThemeTokens::card_border());
    canvas.draw_text(&month_full(now.month).to_uppercase(), x, y + 14.0, lw, 14.0, 9.5, FontWeight::Bold, TextAlign::Center, false, ThemeTokens::accent_blue());
    canvas.draw_text(&now.day.to_string(), x, y + 28.0, lw, 38.0, ThemeTokens::FONT_XL + 4.0, FontWeight::Bold, TextAlign::Center, false, ThemeTokens::text_primary());
    canvas.draw_text(weekday_full(now.weekday), x, y + 68.0, lw, 14.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Center, false, ThemeTokens::text_secondary());

    let rx = x + lw + 12.0;
    let rw = w - lw - 12.0;
    canvas.draw_text("UPCOMING", rx, y + 4.0, (rw - 124.0).max(40.0), 20.0, 9.5, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::text_muted());

    canvas.fill_rounded_rect(rx + rw - 120.0, y + 2.0, 56.0, 20.0, 7.0, rgba(255, 255, 255, 0.06));
    canvas.draw_text("Sync .ics", rx + rw - 120.0, y + 2.0, 56.0, 20.0, 9.5, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_secondary());
    hits.push(HitRegion { x: rx + rw - 120.0, y: y + 2.0, w: 56.0, h: 20.0, action: NotchAction::CalendarSyncIcs });

    canvas.fill_rounded_rect(rx + rw - 58.0, y + 2.0, 58.0, 20.0, 7.0, ThemeTokens::pill_bg());
    canvas.draw_text("+ Event", rx + rw - 58.0, y + 2.0, 58.0, 20.0, 9.5, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_primary());
    hits.push(HitRegion { x: rx + rw - 58.0, y: y + 2.0, w: 58.0, h: 20.0, action: NotchAction::CalendarAddQuick });

    let mut ry = y + 28.0;
    if state.events.is_empty() {
        canvas.fill_rounded_rect(rx, ry, rw, (h - 36.0).max(56.0), ThemeTokens::RADIUS_MD, ThemeTokens::card_bg());
        canvas.draw_text("No upcoming events", rx + 10.0, ry + 14.0, rw - 20.0, 18.0, ThemeTokens::FONT_SM, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_primary());
        canvas.draw_text("Set an .ics URL in Settings or click + Event", rx + 10.0, ry + 34.0, rw - 20.0, 16.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Center, false, ThemeTokens::text_muted());
        return;
    }

    for ev in state.events.iter().take(2) {
        canvas.fill_rounded_rect(rx, ry, rw, 28.0, 8.0, rgba(255, 255, 255, 0.05));
        canvas.draw_text(&ev.title, rx + 9.0, ry + 2.0, rw - 18.0, 14.0, ThemeTokens::FONT_XS + 1.0, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
        canvas.draw_text(&format!("{} - {}", ev.time_label, ev.source), rx + 9.0, ry + 15.0, rw - 18.0, 12.0, 9.5, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_secondary());
        ry += 32.0;
    }
}
