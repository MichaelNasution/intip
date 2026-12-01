use crate::model::AppState;
use crate::platform::gfx::{rgba, D2dCanvas, FontWeight, TextAlign};
use crate::ui::pages::{HitRegion, NotchAction};
use crate::ui::theme::ThemeTokens;
use chrono::{Datelike, Local};

pub fn draw(canvas: &D2dCanvas<'_>, state: &AppState, x: f32, y: f32, w: f32, h: f32, hits: &mut Vec<HitRegion>) {
    let now = Local::now();
    let lw = 104.0;
    canvas.fill_rounded_rect(x, y + 4.0, lw, (h - 10.0).max(82.0), 12.0, ThemeTokens::card_bg());
    canvas.draw_text(&now.format("%B").to_string().to_uppercase(), x, y + 14.0, lw, 14.0, 9.5, FontWeight::Bold, TextAlign::Center, false, ThemeTokens::accent_blue());
    canvas.draw_text(&now.day().to_string(), x, y + 28.0, lw, 38.0, 30.0, FontWeight::Bold, TextAlign::Center, false, ThemeTokens::text_primary());
    canvas.draw_text(&now.format("%A").to_string(), x, y + 68.0, lw, 14.0, 10.5, FontWeight::Normal, TextAlign::Center, false, ThemeTokens::text_secondary());

    let rx = x + lw + 12.0;
    let rw = w - lw - 12.0;
    canvas.draw_text("UPCOMING", rx, y + 4.0, rw - 126.0, 20.0, 9.5, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::text_muted());

    canvas.fill_rounded_rect(rx + rw - 124.0, y + 2.0, 58.0, 20.0, 7.0, rgba(255, 255, 255, 0.06));
    canvas.draw_text("Sync .ics", rx + rw - 124.0, y + 2.0, 58.0, 20.0, 9.5, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_secondary());
    hits.push(HitRegion { x: rx + rw - 124.0, y: y + 2.0, w: 58.0, h: 20.0, action: NotchAction::CalendarSyncIcs });

    canvas.fill_rounded_rect(rx + rw - 60.0, y + 2.0, 60.0, 20.0, 7.0, ThemeTokens::pill_bg());
    canvas.draw_text("+ Event", rx + rw - 60.0, y + 2.0, 60.0, 20.0, 9.5, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_primary());
    hits.push(HitRegion { x: rx + rw - 60.0, y: y + 2.0, w: 60.0, h: 20.0, action: NotchAction::CalendarAddQuick });

    let mut ry = y + 28.0;
    for ev in state.events.iter().take(2) {
        canvas.fill_rounded_rect(rx, ry, rw, 28.0, 8.0, rgba(255, 255, 255, 0.05));
        canvas.draw_text(&ev.title, rx + 9.0, ry + 2.0, rw - 18.0, 14.0, 11.0, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
        canvas.draw_text(&format!("{} · {}", ev.time_label, ev.source), rx + 9.0, ry + 15.0, rw - 18.0, 12.0, 9.5, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_secondary());
        ry += 32.0;
    }
}
