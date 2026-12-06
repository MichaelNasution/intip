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
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) {
    let cx = x + 52.0;
    let cy = y + h * 0.5;
    let progress = if rt.pomo_total_sec > 0 && rt.pomo_remaining_sec < rt.pomo_total_sec {
        (1.0 - (rt.pomo_remaining_sec as f32 / rt.pomo_total_sec as f32)).clamp(0.03, 1.0)
    } else if rt.pomo_running {
        0.03
    } else {
        1.0
    };
    let is_work = rt.pomo_mode == "Work";
    let ring_col = if is_work { ThemeTokens::accent_green() } else { ThemeTokens::accent_blue() };
    canvas.draw_arc_ring(cx, cy, 40.0, 4.5, progress, ring_col, rgba(255, 255, 255, 0.10));

    let time_str = format!("{:02}:{:02}", rt.pomo_remaining_sec / 60, rt.pomo_remaining_sec % 60);
    canvas.draw_text(&time_str, cx - 40.0, cy - 16.0, 80.0, 24.0, 19.0, FontWeight::Bold, TextAlign::Center, false, ThemeTokens::text_primary());
    let round_badge = if rt.pomo_mode == "Long" {
        "Long break".to_string()
    } else {
        format!("Round {} of 4", rt.pomo_round.clamp(1, 4))
    };
    canvas.draw_text(&round_badge, cx - 38.0, cy + 10.0, 76.0, 14.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Center, false, ThemeTokens::text_muted());

    let rx = x + 116.0;
    let rw = (w - 120.0).max(200.0);
    let ry = y + 8.0;

    // 4-round session cycle indicator ("This round: 1 2 3 4 L")
    canvas.draw_text("This round:", rx, ry + 1.0, 66.0, 18.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_secondary());
    for step in 1u8..=5 {
        let sx = rx + 68.0 + (step - 1) as f32 * 24.0;
        let completed = step < rt.pomo_round;
        let current = (step == rt.pomo_round && rt.pomo_mode != "Long") || (step == 5 && rt.pomo_mode == "Long");
        let bg = if completed {
            rgba(34, 197, 94, 0.28)
        } else if current {
            ring_col
        } else {
            rgba(255, 255, 255, 0.08)
        };
        canvas.fill_rounded_rect(sx, ry, 20.0, 18.0, 6.0, bg);
        let lbl = if step <= 4 { step.to_string() } else { "L".to_string() };
        let fg = if current { rgba(0, 0, 0, 1.0) } else if completed { ThemeTokens::accent_green() } else { ThemeTokens::text_muted() };
        canvas.draw_text(&lbl, sx, ry, 20.0, 18.0, ThemeTokens::FONT_XS, FontWeight::Bold, TextAlign::Center, false, fg);
    }

    // Mode switch chips aligned below / right of round strip
    let my = ry + 24.0;
    for (idx, (tag, label)) in [("Work", "Focus"), ("Short", "Short"), ("Long", "Long")].iter().enumerate() {
        let bx = rx + idx as f32 * 64.0;
        let active = rt.pomo_mode == *tag;
        let hov = hit_hover(rt, bx, my, 58.0, 21.0);
        let bg = if active { ThemeTokens::pill_bg_active() } else { rgba(255, 255, 255, if hov { 0.11 } else { 0.05 }) };
        canvas.fill_rounded_rect(bx, my, 58.0, 21.0, 7.5, bg);
        canvas.draw_text(label, bx, my, 58.0, 21.0, ThemeTokens::FONT_XS + 0.5, FontWeight::SemiBold, TextAlign::Center, false, if active { ThemeTokens::text_primary() } else { ThemeTokens::text_secondary() });
        hits.push(HitRegion { x: bx, y: my, w: 58.0, h: 21.0, action: NotchAction::PomoMode((*tag).into()) });
    }

    // Primary controls: Start/Pause + Skip + Reset
    let btn_y = my + 27.0;
    let start_label = if rt.pomo_running { "Pause" } else if is_work { "Start Focus" } else { "Start Break" };
    let start_hov = hit_hover(rt, rx, btn_y, 102.0, 26.0);
    canvas.fill_rounded_rect(rx, btn_y, 102.0, 26.0, 9.0, if start_hov { rgba(255, 255, 255, 1.0) } else { ThemeTokens::cta_bg() });
    canvas.draw_text(start_label, rx, btn_y, 102.0, 26.0, ThemeTokens::FONT_SM, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::cta_fg());
    hits.push(HitRegion { x: rx, y: btn_y, w: 102.0, h: 26.0, action: NotchAction::PomoToggle });

    let skip_x = rx + 108.0;
    let skip_hov = hit_hover(rt, skip_x, btn_y, 50.0, 26.0);
    canvas.fill_rounded_rect(skip_x, btn_y, 50.0, 26.0, 9.0, rgba(255, 255, 255, if skip_hov { 0.16 } else { 0.09 }));
    canvas.draw_text("Skip", skip_x, btn_y, 50.0, 26.0, ThemeTokens::FONT_XS + 0.5, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_primary());
    hits.push(HitRegion { x: skip_x, y: btn_y, w: 50.0, h: 26.0, action: NotchAction::PomoSkip });

    let rst_x = skip_x + 56.0;
    let rst_hov = hit_hover(rt, rst_x, btn_y, 26.0, 26.0);
    canvas.fill_circle(rst_x + 13.0, btn_y + 13.0, 13.0, rgba(255, 255, 255, if rst_hov { 0.18 } else { 0.10 }));
    canvas.draw_fluent_icon(icons::REFRESH, rst_x, btn_y, 26.0, 26.0, 11.0, ThemeTokens::text_primary());
    hits.push(HitRegion { x: rst_x, y: btn_y, w: 26.0, h: 26.0, action: NotchAction::PomoReset });

    let sub = format!("{} min focused today · {} sessions", state.focus_minutes_today, state.completed_pomodoros_today);
    canvas.draw_text(&sub, rx, btn_y + 30.0, rw, 15.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_muted());
}
