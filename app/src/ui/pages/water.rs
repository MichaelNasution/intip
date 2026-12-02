use crate::model::AppState;
use crate::platform::gfx::{rgba, D2dCanvas, FontWeight, TextAlign};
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
    let s = &state.settings;
    let goal = s.water_goal_ml();
    let ratio = (s.water_consumed_ml as f32 / goal as f32).clamp(0.0, 1.0);
    let pct = (ratio * 100.0).round() as u32;

    let cx = x + 54.0;
    let cy = y + h * 0.5;
    canvas.draw_arc_ring(cx, cy, 40.0, 4.5, ratio, ThemeTokens::accent_blue(), rgba(255, 255, 255, 0.10));
    canvas.draw_text(&format!("{pct}%"), cx - 36.0, cy - 14.0, 72.0, 22.0, 18.0, FontWeight::Bold, TextAlign::Center, false, ThemeTokens::text_primary());
    canvas.draw_text("Today", cx - 36.0, cy + 10.0, 72.0, 14.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Center, false, ThemeTokens::text_muted());

    let rx = x + 122.0;
    let ry = y + 12.0;
    canvas.draw_text(&format!("{:.2} / {:.1} L", s.water_consumed_ml as f32 / 1000.0, s.water_goal_liters), rx, ry, 220.0, 24.0, 18.0, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::text_primary());
    let cup = s.water_bottle_ml.max(50);
    let left_drinks = ((goal.saturating_sub(s.water_consumed_ml)) as f32 / cup as f32).ceil() as u32;
    let sub = if left_drinks == 0 {
        "Daily hydration goal reached".into()
    } else {
        format!("{left_drinks} drinks remaining today")
    };
    canvas.draw_text(&sub, rx, ry + 26.0, 236.0, 16.0, ThemeTokens::FONT_XS + 0.5, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_secondary());

    let btn_y = ry + 48.0;
    let add_hov = hit_hover(rt, rx, btn_y, 102.0, 28.0);
    canvas.fill_rounded_rect(rx, btn_y, 102.0, 28.0, 9.0, if add_hov { rgba(255, 255, 255, 1.0) } else { ThemeTokens::cta_bg() });
    canvas.draw_text(&format!("+ {cup} ml"), rx, btn_y, 102.0, 28.0, ThemeTokens::FONT_SM, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::cta_fg());
    hits.push(HitRegion { x: rx, y: btn_y, w: 102.0, h: 28.0, action: NotchAction::WaterAdd });

    let can_sub = s.water_consumed_ml > 0;
    let sub_hov = can_sub && hit_hover(rt, rx + 110.0, btn_y, 28.0, 28.0);
    canvas.fill_circle(rx + 124.0, btn_y + 14.0, 14.0, rgba(255, 255, 255, if sub_hov { 0.18 } else if can_sub { 0.10 } else { 0.04 }));
    canvas.draw_text("-", rx + 110.0, btn_y, 28.0, 28.0, 14.0, FontWeight::Bold, TextAlign::Center, false, if can_sub { ThemeTokens::text_primary() } else { ThemeTokens::text_muted() });
    if can_sub {
        hits.push(HitRegion { x: rx + 110.0, y: btn_y, w: 28.0, h: 28.0, action: NotchAction::WaterSub });
    }
}
