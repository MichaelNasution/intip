use crate::model::AppState;
use crate::platform::gfx::{rgba, D2dCanvas, FontWeight, TextAlign};
use crate::services;
use crate::time_util::{month_short, weekday_full, LocalDateTime};
use crate::ui::pages::{hit_hover, HitRegion, NotchAction, NotchRuntime};
use crate::ui::theme::ThemeTokens;

pub fn draw(
    canvas: &D2dCanvas<'_>,
    state: &AppState,
    rt: &NotchRuntime,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) {
    let now = LocalDateTime::now();
    let greet = if now.hour < 12 {
        "Good morning"
    } else if now.hour < 17 {
        "Good afternoon"
    } else {
        "Good evening"
    };

    // Left panel: Windows Notification Center with Clear button
    let lw = (w * 0.50).max(180.0);
    let box_h = (h - 10.0).max(80.0);
    canvas.fill_rounded_rect(x, y + 4.0, lw, box_h, ThemeTokens::RADIUS_MD, ThemeTokens::card_bg());
    canvas.draw_rounded_rect(x, y + 4.0, lw, box_h, ThemeTokens::RADIUS_MD, 1.0, ThemeTokens::card_border());
    canvas.draw_text("NOTIFICATIONS", x + 10.0, y + 10.0, lw - 66.0, 14.0, ThemeTokens::FONT_XS, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::text_muted());

    let notifs = services::recent_notifications();
    if !notifs.is_empty() {
        let cx = x + lw - 48.0;
        let cy = y + 8.0;
        let chov = hit_hover(rt, cx, cy, 40.0, 16.0);
        canvas.fill_rounded_rect(cx, cy, 40.0, 16.0, ThemeTokens::RADIUS_SM, if chov { ThemeTokens::pill_bg_active() } else { ThemeTokens::pill_bg() });
        canvas.draw_text("Clear", cx, cy, 40.0, 16.0, ThemeTokens::FONT_XS, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_secondary());
        hits.push(HitRegion { x: cx, y: cy, w: 40.0, h: 16.0, action: NotchAction::ClearNotifications });

        let mut ny = y + 28.0;
        for item in notifs.iter().take(2) {
            canvas.fill_rounded_rect(x + 8.0, ny, lw - 16.0, 30.0, 7.0, rgba(255, 255, 255, 0.05));
            let headline = if item.title.is_empty() { item.app_name.clone() } else { format!("{} · {}", item.app_name, item.title) };
            canvas.draw_text(&headline, x + 14.0, ny + 3.0, lw - 64.0, 13.0, ThemeTokens::FONT_XS, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
            canvas.draw_text(&item.time_label, x + lw - 49.0, ny + 3.0, 36.0, 13.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Right, false, ThemeTokens::text_muted());
            let sub = if state.settings.show_message_preview && !item.body.is_empty() {
                item.body.as_str()
            } else if state.settings.show_message_preview {
                ""
            } else {
                "Preview hidden"
            };
            canvas.draw_text(sub, x + 14.0, ny + 15.0, lw - 28.0, 13.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_secondary());
            ny += 33.0;
        }
    } else {
        canvas.draw_text("No recent notifications", x + 10.0, y + 40.0, lw - 20.0, 18.0, ThemeTokens::FONT_XS + 0.5, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_secondary());
        canvas.draw_text("New alerts will appear here", x + 10.0, y + 58.0, lw - 20.0, 14.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Center, false, ThemeTokens::text_muted());
    }

    // Right panel: Greeting, Tasks, Focus & Next event ("This week")
    let rx = x + lw + 10.0;
    let rw = (w - lw - 10.0).max(160.0);
    canvas.fill_rounded_rect(rx, y + 4.0, rw, box_h, ThemeTokens::RADIUS_MD, ThemeTokens::card_bg());
    canvas.draw_rounded_rect(rx, y + 4.0, rw, box_h, ThemeTokens::RADIUS_MD, 1.0, ThemeTokens::card_border());

    let date_sub = format!("{}, {} {}", weekday_full(now.weekday), month_short(now.month), now.day);
    canvas.draw_text(greet, rx + 12.0, y + 10.0, rw - 24.0, 18.0, ThemeTokens::FONT_BASE, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::text_primary());
    canvas.draw_text(&date_sub, rx + 12.0, y + 28.0, rw - 24.0, 14.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_secondary());

    let rem = state.todos.iter().filter(|t| !t.is_done).count();
    let next_lbl = if let Some(ev) = state.events.first() {
        format!("Next: {} ({})", ev.title, ev.time_label)
    } else if let Some(todo) = state.todos.iter().find(|t| !t.is_done) {
        format!("Next: {}", todo.title)
    } else {
        "Next: Clear schedule".into()
    };
    canvas.draw_text(&next_lbl, rx + 12.0, y + 48.0, rw - 20.0, 15.0, ThemeTokens::FONT_XS, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::accent_blue());
    canvas.draw_text(&format!("{rem} tasks left · {}m focus", state.focus_minutes_today), rx + 12.0, y + 65.0, rw - 24.0, 14.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_secondary());
    canvas.draw_text(&format!("This week: {} events", state.events.len()), rx + 12.0, y + 81.0, rw - 24.0, 14.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_muted());
}
