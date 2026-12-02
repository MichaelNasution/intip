use crate::model::AppState;
use crate::platform::gfx::{rgba, D2dCanvas, FontWeight, TextAlign};
use crate::ui::icons;
use crate::ui::pages::{hit_hover, HitRegion, NotchAction, NotchRuntime};
use crate::ui::theme::ThemeTokens;

pub fn draw(
    canvas: &D2dCanvas<'_>,
    state: &AppState,
    rt: &NotchRuntime,
    x: f32,
    y: f32,
    _w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) {
    let cx = x + 54.0;
    let cy = y + h * 0.5;
    let progress = if rt.pomo_total_sec > 0 && rt.pomo_remaining_sec < rt.pomo_total_sec {
        (1.0 - (rt.pomo_remaining_sec as f32 / rt.pomo_total_sec as f32)).clamp(0.03, 1.0)
    } else if rt.pomo_running {
        0.03
    } else {
        1.0
    };
    let ring_col = if rt.pomo_mode == "Work" { ThemeTokens::accent_green() } else { ThemeTokens::accent_blue() };
    canvas.draw_arc_ring(cx, cy, 40.0, 4.5, progress, ring_col, rgba(255, 255, 255, 0.10));

    let time_str = format!("{:02}:{:02}", rt.pomo_remaining_sec / 60, rt.pomo_remaining_sec % 60);
    canvas.draw_text(&time_str, cx - 40.0, cy - 15.0, 80.0, 24.0, 19.0, FontWeight::Bold, TextAlign::Center, false, ThemeTokens::text_primary());
    canvas.draw_text(&format!("{} done", state.completed_pomodoros_today), cx - 36.0, cy + 10.0, 72.0, 14.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Center, false, ThemeTokens::text_muted());

    let rx = x + 122.0;
    let ry = y + 12.0;
    for (idx, (tag, label)) in [("Work", "Focus"), ("Short", "Short"), ("Long", "Long")].iter().enumerate() {
        let bx = rx + idx as f32 * 64.0;
        let active = rt.pomo_mode == *tag;
        let hov = hit_hover(rt, bx, ry, 58.0, 22.0);
        let bg = if active { ThemeTokens::pill_bg_active() } else { rgba(255, 255, 255, if hov { 0.11 } else { 0.05 }) };
        canvas.fill_rounded_rect(bx, ry, 58.0, 22.0, 8.0, bg);
        canvas.draw_text(label, bx, ry, 58.0, 22.0, ThemeTokens::FONT_XS + 0.5, FontWeight::SemiBold, TextAlign::Center, false, if active { ThemeTokens::text_primary() } else { ThemeTokens::text_secondary() });
        hits.push(HitRegion { x: bx, y: ry, w: 58.0, h: 22.0, action: NotchAction::PomoMode((*tag).into()) });
    }

    let btn_y = ry + 32.0;
    let start_label = if rt.pomo_running { "Pause" } else if rt.pomo_mode == "Work" { "Start Focus" } else { "Start Break" };
    let start_hov = hit_hover(rt, rx, btn_y, 108.0, 28.0);
    canvas.fill_rounded_rect(rx, btn_y, 108.0, 28.0, 9.0, if start_hov { rgba(255, 255, 255, 1.0) } else { ThemeTokens::cta_bg() });
    canvas.draw_text(start_label, rx, btn_y, 108.0, 28.0, ThemeTokens::FONT_SM, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::cta_fg());
    hits.push(HitRegion { x: rx, y: btn_y, w: 108.0, h: 28.0, action: NotchAction::PomoToggle });

    let rst_hov = hit_hover(rt, rx + 116.0, btn_y, 28.0, 28.0);
    canvas.fill_circle(rx + 130.0, btn_y + 14.0, 14.0, rgba(255, 255, 255, if rst_hov { 0.18 } else { 0.10 }));
    canvas.draw_fluent_icon(icons::REFRESH, rx + 116.0, btn_y, 28.0, 28.0, 11.5, ThemeTokens::text_primary());
    hits.push(HitRegion { x: rx + 116.0, y: btn_y, w: 28.0, h: 28.0, action: NotchAction::PomoReset });

    let sub = format!("{}m / {}m / {}m - Configure in Settings", state.settings.pomodoro_work_min, state.settings.pomodoro_short_min, state.settings.pomodoro_long_min);
    canvas.draw_text(&sub, rx, btn_y + 34.0, 236.0, 16.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_muted());
}
