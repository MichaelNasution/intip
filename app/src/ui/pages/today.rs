use crate::model::AppState;
use crate::platform::gfx::{D2dCanvas, FontWeight, TextAlign};
use crate::time_util::{month_short, weekday_full, LocalDateTime};
use crate::ui::theme::ThemeTokens;

pub fn draw(canvas: &D2dCanvas<'_>, state: &AppState, x: f32, y: f32, w: f32, h: f32) {
    let now = LocalDateTime::now();
    let greet = if now.hour < 12 {
        "Good morning"
    } else if now.hour < 17 {
        "Good afternoon"
    } else {
        "Good evening"
    };
    let lw = w * 0.50;
    canvas.draw_text(
        greet,
        x,
        y + 6.0,
        lw,
        24.0,
        ThemeTokens::FONT_LG + 1.0,
        FontWeight::Bold,
        TextAlign::Left,
        false,
        ThemeTokens::text_primary(),
    );
    let date_sub = format!("{}, {} {}", weekday_full(now.weekday), month_short(now.month), now.day);
    canvas.draw_text(
        &date_sub,
        x,
        y + 34.0,
        lw,
        16.0,
        ThemeTokens::FONT_SM,
        FontWeight::Normal,
        TextAlign::Left,
        false,
        ThemeTokens::text_secondary(),
    );

    let rx = x + lw + 6.0;
    let rw = w - lw - 6.0;
    canvas.fill_rounded_rect(rx, y + 4.0, rw, (h - 10.0).max(80.0), ThemeTokens::RADIUS_MD, ThemeTokens::card_bg());
    canvas.draw_rounded_rect(rx, y + 4.0, rw, (h - 10.0).max(80.0), ThemeTokens::RADIUS_MD, 1.0, ThemeTokens::card_border());
    canvas.draw_text("TODAY PROGRESS", rx + 12.0, y + 12.0, rw - 24.0, 14.0, 9.5, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::text_muted());
    let rem = state.todos.iter().filter(|t| !t.is_done).count();
    canvas.draw_text(&format!("{rem} tasks left"), rx + 12.0, y + 32.0, rw - 24.0, 18.0, ThemeTokens::FONT_BASE - 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
    canvas.draw_text(&format!("{} min focused", state.focus_minutes_today), rx + 12.0, y + 54.0, rw - 24.0, 16.0, ThemeTokens::FONT_XS + 0.5, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_secondary());
}
