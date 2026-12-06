use crate::model::AppState;
use crate::platform::gfx::{rgba, D2dCanvas, FontWeight, TextAlign};
use crate::time_util::LocalDateTime;
use crate::ui::pages::{hit_hover, HitRegion, NotchAction, NotchRuntime};
use crate::ui::theme::ThemeTokens;
use std::time::Instant;

fn draw_water_bottle(
    canvas: &D2dCanvas<'_>,
    bx: f32,
    by: f32,
    in_bottle_ml: u32,
    capacity_ml: u32,
    phase_ms: u64,
) {
    let bw = 42.0;
    let bh = 74.0;
    // Cap & neck
    canvas.fill_rounded_rect(bx + 12.0, by, 18.0, 7.0, 3.0, rgba(96, 165, 250, 0.72));
    canvas.fill_rounded_rect(bx + 10.0, by + 6.0, 22.0, 6.0, 2.5, rgba(255, 255, 255, 0.14));

    let body_y = by + 11.0;
    canvas.fill_rounded_rect(bx, body_y, bw, bh, 11.0, rgba(255, 255, 255, 0.05));
    let ratio = (in_bottle_ml as f32 / capacity_ml.max(1) as f32).clamp(0.0, 1.0);
    if ratio > 0.02 {
        let pad = 3.0;
        let inner_h = bh - pad * 2.0;
        let wave = (((phase_ms % 2200) as f32 / 2200.0) * std::f32::consts::TAU).sin() * 1.1;
        let fill_h = (inner_h * ratio + wave).clamp(6.0, inner_h);
        let fill_y = body_y + bh - pad - fill_h;
        canvas.fill_rounded_rect(
            bx + pad,
            fill_y,
            bw - pad * 2.0,
            fill_h,
            8.0,
            rgba(56, 189, 248, 0.78),
        );
        // Liquid surface highlight
        canvas.fill_rounded_rect(bx + pad + 2.0, fill_y + 1.0, bw - pad * 2.0 - 4.0, 2.5, 1.2, rgba(224, 242, 254, 0.65));
    }
    canvas.draw_rounded_rect(bx, body_y, bw, bh, 11.0, 1.4, rgba(148, 163, 184, 0.45));
    canvas.draw_text(
        &format!("{in_bottle_ml}"),
        bx,
        body_y + bh * 0.45,
        bw,
        16.0,
        ThemeTokens::FONT_XS,
        FontWeight::Bold,
        TextAlign::Center,
        false,
        ThemeTokens::text_primary(),
    );
    canvas.draw_text(
        &format!("/{capacity_ml}ml"),
        bx - 8.0,
        body_y + bh + 3.0,
        bw + 16.0,
        14.0,
        ThemeTokens::FONT_XS,
        FontWeight::Normal,
        TextAlign::Center,
        false,
        ThemeTokens::text_muted(),
    );
}

pub fn draw(
    canvas: &D2dCanvas<'_>,
    state: &AppState,
    rt: &NotchRuntime,
    x: f32,
    y: f32,
    w: f32,
    _h: f32,
    hits: &mut Vec<HitRegion>,
) {
    let s = &state.settings;
    let goal = s.water_goal_ml();
    let ratio = (s.water_consumed_ml as f32 / goal as f32).clamp(0.0, 1.0);
    let pct = (ratio * 100.0).round() as u32;
    let bottle_cap = s.water_bottle_ml.max(100);
    let in_bottle = s.water_in_bottle_ml.min(bottle_cap);
    let sip_ml = s.water_drink_ml.clamp(50, 500);

    draw_water_bottle(canvas, x + 26.0, y + 6.0, in_bottle, bottle_cap, rt.mascot_phase_ms());

    let rx = x + 98.0;
    let rw = (w - 104.0).max(200.0);
    let ry = y + 8.0;

    canvas.draw_text(
        &format!("{:.2} / {:.1} L", s.water_consumed_ml as f32 / 1000.0, s.water_goal_liters),
        rx,
        ry,
        160.0,
        22.0,
        18.0,
        FontWeight::Bold,
        TextAlign::Left,
        false,
        ThemeTokens::text_primary(),
    );
    canvas.draw_text(
        &format!("{pct}%"),
        rx + rw - 52.0,
        ry + 2.0,
        52.0,
        20.0,
        13.0,
        FontWeight::Bold,
        TextAlign::Right,
        false,
        ThemeTokens::accent_blue(),
    );

    // Goal progress bar
    canvas.fill_rounded_rect(rx, ry + 25.0, rw, 5.0, 2.5, rgba(255, 255, 255, 0.10));
    if ratio > 0.01 {
        canvas.fill_rounded_rect(rx, ry + 25.0, (rw * ratio).max(5.0), 5.0, 2.5, ThemeTokens::accent_blue());
    }

    let now = LocalDateTime::now();
    let next_m = now.minutes_of_day() + s.water_reminder_min.max(1) as i32;
    let next_str = if s.water_reminder_enabled {
        format!("Next {:02}:{:02}", (next_m / 60) % 24, next_m % 60)
    } else {
        "Reminders off".into()
    };
    let sub = if in_bottle < sip_ml {
        format!("Bottle empty · {next_str}")
    } else {
        format!("{} refills today · {next_str}", s.water_refills_today)
    };
    canvas.draw_text(&sub, rx, ry + 34.0, rw, 15.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_secondary());

    let btn_y = ry + 54.0;
    let add_hov = hit_hover(rt, rx, btn_y, 78.0, 26.0);
    canvas.fill_rounded_rect(rx, btn_y, 78.0, 26.0, 8.5, if add_hov { rgba(255, 255, 255, 1.0) } else { ThemeTokens::cta_bg() });
    canvas.draw_text(&format!("+Drink"), rx, btn_y, 78.0, 26.0, ThemeTokens::FONT_XS + 0.5, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::cta_fg());
    hits.push(HitRegion { x: rx, y: btn_y, w: 78.0, h: 26.0, action: NotchAction::WaterAdd });

    let ref_x = rx + 84.0;
    let ref_hov = hit_hover(rt, ref_x, btn_y, 64.0, 26.0);
    canvas.fill_rounded_rect(ref_x, btn_y, 64.0, 26.0, 8.5, rgba(56, 189, 248, if ref_hov { 0.30 } else { 0.18 }));
    canvas.draw_text("+Refill", ref_x, btn_y, 64.0, 26.0, ThemeTokens::FONT_XS + 0.5, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_primary());
    hits.push(HitRegion { x: ref_x, y: btn_y, w: 64.0, h: 26.0, action: NotchAction::WaterRefill });

    let sub_x = ref_x + 70.0;
    let can_sub = s.water_consumed_ml > 0;
    let sub_hov = can_sub && hit_hover(rt, sub_x, btn_y, 26.0, 26.0);
    canvas.fill_circle(sub_x + 13.0, btn_y + 13.0, 13.0, rgba(255, 255, 255, if sub_hov { 0.18 } else if can_sub { 0.10 } else { 0.04 }));
    canvas.draw_text("-", sub_x, btn_y, 26.0, 26.0, 13.0, FontWeight::Bold, TextAlign::Center, false, if can_sub { ThemeTokens::text_primary() } else { ThemeTokens::text_muted() });
    if can_sub {
        hits.push(HitRegion { x: sub_x, y: btn_y, w: 26.0, h: 26.0, action: NotchAction::WaterSub });
    }

    let rst_x = sub_x + 32.0;
    let rst_w = (rx + rw - rst_x).max(46.0);
    let confirming = rt.water_reset_confirm_until.is_some_and(|t| t > Instant::now());
    let rst_hov = hit_hover(rt, rst_x, btn_y, rst_w, 26.0);
    let rst_bg = if confirming {
        rgba(244, 63, 94, 0.32)
    } else {
        rgba(255, 255, 255, if rst_hov { 0.14 } else { 0.07 })
    };
    canvas.fill_rounded_rect(rst_x, btn_y, rst_w, 26.0, 8.5, rst_bg);
    canvas.draw_text(
        if confirming { "Sure?" } else { "Reset" },
        rst_x,
        btn_y,
        rst_w,
        26.0,
        ThemeTokens::FONT_XS,
        FontWeight::SemiBold,
        TextAlign::Center,
        false,
        if confirming { ThemeTokens::accent_rose() } else { ThemeTokens::text_secondary() },
    );
    hits.push(HitRegion { x: rst_x, y: btn_y, w: rst_w, h: 26.0, action: NotchAction::WaterReset });
}
