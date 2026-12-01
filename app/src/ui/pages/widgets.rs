use crate::model::AppState;
use crate::platform::gfx::{D2dCanvas, FontWeight, TextAlign};
use crate::services;
use crate::ui::theme::ThemeTokens;
use chrono::Local;

pub fn draw(canvas: &D2dCanvas<'_>, state: &AppState, x: f32, y: f32, w: f32, h: f32) {
    let cw = (w - 10.0) * 0.5;
    let ch = (h - 10.0).max(82.0);
    draw_widget_card(canvas, state, &state.settings.left_widget, x, y + 4.0, cw, ch);
    draw_widget_card(canvas, state, &state.settings.right_widget, x + cw + 10.0, y + 4.0, cw, ch);
}

fn draw_widget_card(canvas: &D2dCanvas<'_>, state: &AppState, kind: &str, x: f32, y: f32, w: f32, h: f32) {
    canvas.fill_rounded_rect(x, y, w, h, 12.0, ThemeTokens::card_bg());
    canvas.draw_rounded_rect(x, y, w, h, 12.0, 1.0, ThemeTokens::card_border());
    canvas.draw_text(&kind.to_uppercase(), x + 12.0, y + 10.0, w - 40.0, 14.0, 9.5, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::text_muted());

    let (glyph, big, sub, accent) = match kind {
        "Weather" => {
            let wt = services::cached_weather();
            (wt.glyph, format!("{}°C", wt.temp_c), format!("{} · {}", wt.summary, state.settings.prayer_city), ThemeTokens::text_secondary())
        }
        "Focus today" => ("\u{E916}".into(), format!("{} min", state.focus_minutes_today), format!("{} sessions done", state.completed_pomodoros_today), ThemeTokens::text_secondary()),
        "Next prayer" => {
            let sc = services::compute_prayer_times(state.settings.prayer_lat, state.settings.prayer_lon, &state.settings.prayer_method);
            let (np, rem) = services::next_prayer(&sc);
            ("\u{E708}".into(), format!("{} · {}", np.name, np.hhmm()), format!("in {}h {:02}m", rem / 60, rem % 60), ThemeTokens::accent_amber())
        }
        "World clock" => {
            let c1 = &state.settings.world_clock_city1;
            let c2 = &state.settings.world_clock_city2;
            ("\u{E909}".into(), format!("{c1} {}", services::world_clock_time(c1)), format!("{c2} {}", services::world_clock_time(c2)), ThemeTokens::text_secondary())
        }
        "Moon" => {
            let (name, glyph, illum) = services::moon_phase();
            (glyph.into(), format!("{illum}% lit"), name.to_string(), ThemeTokens::text_secondary())
        }
        "Countdown" => {
            let today = Local::now().date_naive();
            let days = chrono::NaiveDate::parse_from_str(&state.settings.countdown_date, "%Y-%m-%d").map(|d| (d - today).num_days().max(0)).unwrap_or(14);
            ("\u{E787}".into(), format!("{days} days"), state.settings.countdown_title.clone(), ThemeTokens::text_secondary())
        }
        _ => {
            let done = state.todos.iter().filter(|t| t.is_done).count();
            ("\u{E73A}".into(), format!("{done} / {} tasks", state.todos.len()), format!("{} events", state.events.len()), ThemeTokens::text_secondary())
        }
    };

    canvas.draw_text_font("Segoe Fluent Icons", &glyph, x + w - 26.0, y + 8.0, 16.0, 16.0, 12.0, FontWeight::Normal, TextAlign::Center, false, ThemeTokens::text_secondary());
    canvas.draw_text(&big, x + 12.0, y + 32.0, w - 24.0, 26.0, 19.0, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::text_primary());
    canvas.draw_text(&sub, x + 12.0, y + 62.0, w - 24.0, 16.0, 10.5, FontWeight::Normal, TextAlign::Left, false, accent);
}
