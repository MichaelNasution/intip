use crate::model::AppState;
use crate::platform::gfx::{D2dCanvas, FontWeight, TextAlign};
use crate::services;
use crate::time_util::{days_until_iso, LocalDateTime};
use crate::ui::icons;
use crate::ui::theme::ThemeTokens;

pub fn draw(canvas: &D2dCanvas<'_>, state: &AppState, x: f32, y: f32, w: f32, h: f32) {
    let cw = (w - 10.0) * 0.5;
    let ch = (h - 10.0).max(82.0);
    draw_widget_card(canvas, state, &state.settings.left_widget, x, y + 4.0, cw, ch);
    draw_widget_card(canvas, state, &state.settings.right_widget, x + cw + 10.0, y + 4.0, cw, ch);
}

fn draw_widget_card(canvas: &D2dCanvas<'_>, state: &AppState, kind: &str, x: f32, y: f32, w: f32, h: f32) {
    canvas.fill_rounded_rect(x, y, w, h, ThemeTokens::RADIUS_MD, ThemeTokens::card_bg());
    canvas.draw_rounded_rect(x, y, w, h, ThemeTokens::RADIUS_MD, 1.0, ThemeTokens::card_border());
    canvas.draw_text(&kind.to_uppercase(), x + 12.0, y + 10.0, w - 40.0, 14.0, 9.5, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::text_muted());

    let (glyph, big, sub, accent) = match kind {
        "Weather" => {
            let wt = services::cached_weather();
            let big = if wt.loaded { format!("{}°C", wt.temp_c) } else { wt.summary.clone() };
            let sub = if wt.loaded {
                format!("{} - {}", wt.summary, state.settings.prayer_city)
            } else {
                state.settings.prayer_city.clone()
            };
            (wt.glyph, big, sub, ThemeTokens::text_secondary())
        }
        "Focus today" => (
            icons::POMODORO.into(),
            format!("{} min", state.focus_minutes_today),
            format!("{} sessions done", state.completed_pomodoros_today),
            ThemeTokens::text_secondary(),
        ),
        "Next prayer" => {
            let sc = services::compute_prayer_times(state.settings.prayer_lat, state.settings.prayer_lon, &state.settings.prayer_method);
            let (np, rem) = services::next_prayer(&sc);
            (
                icons::PRAYER.into(),
                format!("{} {}", np.name, np.hhmm()),
                format!("in {}h {:02}m", rem / 60, rem % 60),
                ThemeTokens::accent_amber(),
            )
        }
        "World clock" => {
            let c1 = &state.settings.world_clock_city1;
            let c2 = &state.settings.world_clock_city2;
            (
                icons::GLOBE.into(),
                format!("{c1} {}", services::world_clock_time(c1)),
                format!("{c2} {}", services::world_clock_time(c2)),
                ThemeTokens::text_secondary(),
            )
        }
        "Moon" => {
            let (name, glyph, illum) = services::moon_phase();
            (glyph.into(), format!("{illum}% lit"), name.to_string(), ThemeTokens::text_secondary())
        }
        "Countdown" => {
            let today = LocalDateTime::now();
            let days = days_until_iso(&state.settings.countdown_date, today)
                .map(|d| d.max(0))
                .unwrap_or(0);
            (icons::CALENDAR.into(), format!("{days} days"), state.settings.countdown_title.clone(), ThemeTokens::text_secondary())
        }
        "Battery" => {
            let (pct, charging, has_bat) = services::get_battery_status();
            let big = if has_bat { format!("{pct}%") } else { "AC".into() };
            let sub = if !has_bat {
                "Plugged in".into()
            } else if charging {
                "Charging".into()
            } else {
                "On battery".into()
            };
            let accent = if pct <= 20 && !charging && has_bat {
                ThemeTokens::accent_rose()
            } else if charging {
                ThemeTokens::accent_green()
            } else {
                ThemeTokens::text_secondary()
            };
            (icons::LIGHTNING.into(), big, sub, accent)
        }
        _ => {
            let done = state.todos.iter().filter(|t| t.is_done).count();
            (icons::TODO.into(), format!("{done}/{} tasks", state.todos.len()), format!("{} events", state.events.len()), ThemeTokens::text_secondary())
        }
    };

    canvas.draw_fluent_icon(&glyph, x + w - 28.0, y + 7.0, 18.0, 18.0, 12.0, ThemeTokens::text_secondary());
    canvas.draw_text(&big, x + 12.0, y + 32.0, w - 24.0, 26.0, ThemeTokens::FONT_LG + 2.0, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::text_primary());
    canvas.draw_text(&sub, x + 12.0, y + 62.0, w - 24.0, 16.0, ThemeTokens::FONT_XS + 0.5, FontWeight::Normal, TextAlign::Left, false, accent);
}
