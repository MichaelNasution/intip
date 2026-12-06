use crate::model::AppState;
use crate::platform::gfx::{D2dCanvas, FontWeight, TextAlign};
use crate::services;
use crate::ui::theme::ThemeTokens;

pub fn draw(canvas: &D2dCanvas<'_>, state: &AppState, x: f32, y: f32, w: f32, _h: f32) {
    let s = &state.settings;
    let sched = services::compute_prayer_times_shifted(s.prayer_lat, s.prayer_lon, &s.prayer_method, s.prayer_shifts);
    let (next, rem, is_tomorrow) = services::next_prayer_with_tomorrow(&sched);

    canvas.draw_text(
        &format!("{} · {}", s.prayer_city.to_uppercase(), s.prayer_method.to_uppercase()),
        x,
        y + 2.0,
        w * 0.65,
        14.0,
        ThemeTokens::FONT_XS,
        FontWeight::Bold,
        TextAlign::Left,
        false,
        ThemeTokens::text_muted(),
    );
    let next_tag = if is_tomorrow { "Next, tomorrow" } else { "Next" };
    canvas.draw_text(
        &format!("{next_tag}: {} · {}", next.name, next.hhmm()),
        x,
        y + 18.0,
        w * 0.68,
        22.0,
        ThemeTokens::FONT_LG,
        FontWeight::Bold,
        TextAlign::Left,
        false,
        ThemeTokens::text_primary(),
    );
    canvas.draw_text(
        &format!("in {}h {:02}m", rem / 60, rem % 60),
        x + w * 0.68,
        y + 20.0,
        w * 0.32,
        20.0,
        ThemeTokens::FONT_SM,
        FontWeight::SemiBold,
        TextAlign::Right,
        false,
        ThemeTokens::accent_amber(),
    );

    let strip_y = y + 48.0;
    let gap = 6.0;
    let cw = (w - gap * 4.0) / 5.0;
    for (idx, p) in sched.iter().enumerate() {
        let px = x + idx as f32 * (cw + gap);
        let is_next = !is_tomorrow && p.name == next.name;
        canvas.fill_rounded_rect(
            px,
            strip_y,
            cw,
            46.0,
            ThemeTokens::RADIUS_MD,
            if is_next { ThemeTokens::accent_blue_soft() } else { ThemeTokens::card_bg() },
        );
        if is_next {
            canvas.draw_rounded_rect(px, strip_y, cw, 46.0, ThemeTokens::RADIUS_MD, 1.0, ThemeTokens::accent_blue_border());
        }
        canvas.draw_text(
            p.name,
            px,
            strip_y + 6.0,
            cw,
            14.0,
            ThemeTokens::FONT_XS,
            FontWeight::SemiBold,
            TextAlign::Center,
            false,
            if is_next { ThemeTokens::text_primary() } else { ThemeTokens::text_secondary() },
        );
        canvas.draw_text(
            &p.hhmm(),
            px,
            strip_y + 22.0,
            cw,
            16.0,
            ThemeTokens::FONT_BASE - 0.5,
            FontWeight::Bold,
            TextAlign::Center,
            false,
            ThemeTokens::text_primary(),
        );
    }
}
