use crate::model::AppState;
use crate::platform::gfx::{rgba, D2dCanvas, FontWeight, TextAlign};
use crate::services;
use crate::time_util::{days_from_civil, days_until_iso, LocalDateTime};
use crate::ui::icons;
use crate::ui::theme::ThemeTokens;

pub const COUNTDOWN_EVENTS: &[&str] = &[
    "New Year",
    "Ramadan",
    "Eid al-Fitr",
    "Eid al-Adha",
    "Independence Day",
    "Christmas",
];

fn hijri_to_civil_days(hy: i64, hm: i64, hd: i64) -> i64 {
    // Standard Kuwaiti tabular Islamic calendar (JDN 1948440 epoch -> 1970-01-01 = JDN 2440588)
    ((11 * hy + 3) / 30) + 354 * hy + 30 * hm - ((hm - 1) / 2) + hd + 1948440 - 385 - 2440588
}

fn approximate_hijri_year(civil_year: i32) -> i64 {
    (((civil_year as f64 - 622.0) * 33.0) / 32.0).round() as i64
}

pub fn countdown_preset_info(event_idx: u8, custom_title: &str, custom_date: &str, today: LocalDateTime) -> (String, i64, bool) {
    let today_days = days_from_civil(today.year, today.month, today.day);
    let idx = event_idx.min(5);
    let title = COUNTDOWN_EVENTS[idx as usize].to_string();
    match idx {
        0 => {
            // Next Jan 1
            let target_y = if today.month == 1 && today.day == 1 { today.year } else { today.year + 1 };
            (title, (days_from_civil(target_y, 1, 1) - today_days).max(0), false)
        }
        4 => {
            // Aug 17
            let mut ty = today.year;
            let mut d = days_from_civil(ty, 8, 17);
            if d < today_days {
                ty += 1;
                d = days_from_civil(ty, 8, 17);
            }
            (title, d - today_days, false)
        }
        5 => {
            // Dec 25
            let mut ty = today.year;
            let mut d = days_from_civil(ty, 12, 25);
            if d < today_days {
                ty += 1;
                d = days_from_civil(ty, 12, 25);
            }
            (title, d - today_days, false)
        }
        1..=3 => {
            let (hm, hd) = match idx {
                1 => (9, 1),   // 1 Ramadan
                2 => (10, 1),  // 1 Shawwal (Eid al-Fitr)
                _ => (12, 10), // 10 Dhu al-Hijjah (Eid al-Adha)
            };
            let base_hy = approximate_hijri_year(today.year) - 1;
            let mut best = 0i64;
            for offset in 0..=4 {
                let d = hijri_to_civil_days(base_hy + offset, hm, hd);
                if d >= today_days {
                    best = d - today_days;
                    break;
                }
            }
            (title, best, true)
        }
        _ => {
            let days = days_until_iso(custom_date, today).map(|d| d.max(0)).unwrap_or(0);
            (custom_title.to_string(), days, false)
        }
    }
}

pub fn draw(canvas: &D2dCanvas<'_>, state: &AppState, x: f32, y: f32, w: f32, h: f32) {
    let cw = (w - 10.0) * 0.5;
    let ch = (h - 10.0).max(82.0);
    draw_widget_card(canvas, state, &state.settings.left_widget, x, y + 4.0, cw, ch);
    draw_widget_card(canvas, state, &state.settings.right_widget, x + cw + 10.0, y + 4.0, cw, ch);
}

pub fn draw_widget_preview(canvas: &D2dCanvas<'_>, state: &AppState, kind: &str, x: f32, y: f32, w: f32) {
    canvas.with_scaled_origin(x, y, w / 160.0, || {
        canvas.fill_rounded_rect(0.0, 0.0, 160.0, 100.0, 10.0, rgba(8, 8, 10, 1.0));
        draw_widget_card(canvas, state, kind, 0.0, 0.0, 160.0, 100.0);
    });
}

fn draw_widget_card(canvas: &D2dCanvas<'_>, state: &AppState, kind: &str, x: f32, y: f32, w: f32, h: f32) {
    let bg = if kind == "Weather" {
        let wt = services::cached_weather();
        let now_h = LocalDateTime::now().hour;
        if wt.is_night {
            rgba(30, 58, 138, 0.24)
        } else if wt.symbol_code.contains("rain") || wt.symbol_code.contains("cloudy") {
            rgba(71, 85, 105, 0.22)
        } else if now_h >= 16 {
            rgba(234, 88, 12, 0.18)
        } else {
            rgba(14, 165, 233, 0.20)
        }
    } else {
        ThemeTokens::card_bg()
    };

    canvas.fill_rounded_rect(x, y, w, h, ThemeTokens::RADIUS_MD, bg);
    canvas.draw_rounded_rect(x, y, w, h, ThemeTokens::RADIUS_MD, 1.0, ThemeTokens::card_border());
    canvas.draw_text(&kind.to_uppercase(), x + 12.0, y + 9.0, w - 34.0, 14.0, ThemeTokens::FONT_XS, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::text_muted());

    match kind {
        "Weather" => {
            let wt = services::cached_weather();
            let big = if wt.loaded { format!("{}°C", wt.temp_c) } else { wt.summary.clone() };
            let sub = if wt.loaded {
                format!("{} · {}", wt.summary, state.settings.prayer_city)
            } else {
                state.settings.prayer_city.clone()
            };
            canvas.draw_fluent_icon(&wt.glyph, x + w - 28.0, y + 7.0, 18.0, 18.0, 12.0, ThemeTokens::text_secondary());
            canvas.draw_text(&big, x + 12.0, y + 25.0, w - 24.0, 24.0, ThemeTokens::FONT_LG + 2.0, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::text_primary());
            canvas.draw_text(&sub, x + 12.0, y + 51.0, w - 24.0, 15.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_secondary());
            if wt.loaded {
                let hilow = if !wt.next6_summary.is_empty() {
                    format!("H:{}° L:{}° · Next: {}", wt.temp_high, wt.temp_low, wt.next6_summary)
                } else if wt.humidity_pct > 0 {
                    format!("H:{}° L:{}° · {}% RH", wt.temp_high, wt.temp_low, wt.humidity_pct)
                } else {
                    format!("H:{}° L:{}° · Rise {}", wt.temp_high, wt.temp_low, wt.sunrise_hhmm)
                };
                canvas.draw_text(&hilow, x + 12.0, y + 66.0, w - 24.0, 13.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_muted());
            }
        }
        "Focus today" => {
            canvas.draw_fluent_icon(icons::POMODORO, x + w - 28.0, y + 7.0, 18.0, 18.0, 11.5, ThemeTokens::accent_green());
            canvas.draw_text(&format!("{} min", state.focus_minutes_today), x + 12.0, y + 25.0, w - 78.0, 22.0, ThemeTokens::FONT_LG, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::text_primary());
            let best = state
                .focus_history
                .iter()
                .map(|(_, m)| *m)
                .fold(state.focus_minutes_today, u32::max);
            canvas.draw_text(&format!("{} sess · Best {}m", state.completed_pomodoros_today, best), x + 12.0, y + 50.0, w - 76.0, 14.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_secondary());
            canvas.draw_text("Last 7 days", x + 12.0, y + 66.0, w - 76.0, 14.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_muted());

            // 7-day mini sparkline bar chart on bottom-right
            let bx = x + w - 62.0;
            let by = y + 36.0;
            let bh = 38.0;
            let max_m = best.max(25) as f32;
            let hist_len = state.focus_history.len();
            for i in 0..7 {
                let mins = if i == 6 {
                    state.focus_minutes_today
                } else if hist_len + i >= 6 && (hist_len + i - 6) < hist_len {
                    state.focus_history[hist_len + i - 6].1
                } else {
                    0
                };
                let bar_h = ((mins as f32 / max_m) * (bh - 4.0)).clamp(3.0, bh - 4.0);
                let col = if i == 6 { ThemeTokens::accent_green() } else { rgba(255, 255, 255, 0.24) };
                canvas.fill_rounded_rect(bx + i as f32 * 7.2, by + bh - bar_h, 5.0, bar_h, 2.0, col);
            }
        }
        "Next prayer" => {
            let sc = services::compute_prayer_times_shifted(state.settings.prayer_lat, state.settings.prayer_lon, &state.settings.prayer_method, state.settings.prayer_shifts);
            let (np, rem, is_tom) = services::next_prayer_with_tomorrow(&sc);
            canvas.draw_fluent_icon(icons::PRAYER, x + w - 28.0, y + 7.0, 18.0, 18.0, 12.0, ThemeTokens::accent_amber());
            canvas.draw_text(&format!("{} {}", np.name, np.hhmm()), x + 12.0, y + 28.0, w - 24.0, 24.0, ThemeTokens::FONT_LG + 1.0, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::text_primary());
            let sub = if is_tom {
                format!("Tomorrow · in {}h {:02}m", rem / 60, rem % 60)
            } else {
                format!("in {}h {:02}m", rem / 60, rem % 60)
            };
            canvas.draw_text(&sub, x + 12.0, y + 58.0, w - 24.0, 16.0, ThemeTokens::FONT_XS + 0.5, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::accent_amber());
        }
        "World clock" => {
            let c1 = &state.settings.world_clock_city1;
            let c2 = &state.settings.world_clock_city2;
            let (t1, d1, _) = services::world_clock_city_time(c1);
            let (t2, d2, _) = services::world_clock_city_time(c2);
            canvas.draw_fluent_icon(icons::GLOBE, x + w - 28.0, y + 7.0, 18.0, 18.0, 12.0, ThemeTokens::text_secondary());
            canvas.draw_text(&format!("{c1} {t1}"), x + 12.0, y + 27.0, w - 24.0, 22.0, ThemeTokens::FONT_BASE + 1.0, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::text_primary());
            canvas.draw_text(&format!("{d1}  ·  {c2} {t2} ({d2})"), x + 12.0, y + 56.0, w - 24.0, 16.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_secondary());
        }
        "Moon" => {
            let (name, _glyph, illum, days_to_full, phase) = services::moon_phase_with_countdown();
            // Vector Moon disc on top-right / center-right
            let mcx = x + w - 24.0;
            let mcy = y + 28.0;
            canvas.fill_circle(mcx, mcy, 12.0, rgba(226, 232, 240, 0.88));
            let shadow_shift = (0.5 - phase) * 26.0;
            if illum < 92 {
                canvas.fill_circle(mcx + shadow_shift, mcy, 11.2, rgba(15, 23, 42, 0.88));
            }
            canvas.draw_text(&format!("{illum}% lit"), x + 12.0, y + 28.0, w - 48.0, 22.0, ThemeTokens::FONT_LG + 1.0, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::text_primary());
            let full_sub = if days_to_full <= 0 {
                format!("{name} · Full moon tonight")
            } else {
                format!("{name} · Full moon in {days_to_full}d")
            };
            canvas.draw_text(&full_sub, x + 12.0, y + 58.0, w - 24.0, 16.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_secondary());
        }
        "Countdown" => {
            let today = LocalDateTime::now();
            let (title, days, estimated) = countdown_preset_info(
                state.settings.widget_countdown_event,
                &state.settings.countdown_title,
                &state.settings.countdown_date,
                today,
            );
            canvas.draw_fluent_icon(icons::CALENDAR, x + w - 28.0, y + 7.0, 18.0, 18.0, 12.0, ThemeTokens::accent_blue());
            canvas.draw_text(&format!("{days} days"), x + 12.0, y + 26.0, w - 24.0, 24.0, ThemeTokens::FONT_LG + 1.0, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::text_primary());
            let sub = if estimated {
                format!("{title} · Estimated date")
            } else {
                title
            };
            canvas.draw_text(&sub, x + 12.0, y + 56.0, w - 24.0, 16.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_secondary());
        }
        "Battery" => {
            let (pct, charging, has_bat, life_sec) = services::get_battery_status_full();
            let big = if has_bat { format!("{pct}%") } else { "AC".into() };
            let sub = if !has_bat {
                "Plugged in".into()
            } else if charging && pct >= 100 {
                "Fully charged".into()
            } else if charging {
                "Charging".into()
            } else if life_sec > 60 {
                let mins = life_sec / 60;
                format!("{}h {}m left", mins / 60, mins % 60)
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
            canvas.draw_fluent_icon(icons::LIGHTNING, x + w - 28.0, y + 7.0, 18.0, 18.0, 12.0, accent);
            canvas.draw_text(&big, x + 12.0, y + 28.0, w - 24.0, 24.0, ThemeTokens::FONT_LG + 2.0, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::text_primary());
            canvas.draw_text(&sub, x + 12.0, y + 58.0, w - 24.0, 16.0, ThemeTokens::FONT_XS + 0.5, FontWeight::Normal, TextAlign::Left, false, accent);
        }
        "Water" => {
            let s = &state.settings;
            let goal = s.water_goal_ml();
            let ratio = (s.water_consumed_ml as f32 / goal.max(1) as f32).clamp(0.0, 1.0);
            let pct = (ratio * 100.0).round() as u32;
            icons::draw_water_droplet_icon(canvas, x + w - 24.0, y + 8.0, 14.0, ThemeTokens::accent_blue());
            canvas.draw_text(&format!("{} ml today", s.water_consumed_ml), x + 12.0, y + 26.0, w - 24.0, 22.0, ThemeTokens::FONT_LG, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::text_primary());
            canvas.fill_rounded_rect(x + 12.0, y + 54.0, w - 24.0, 5.0, 2.5, rgba(255, 255, 255, 0.10));
            if ratio > 0.01 {
                canvas.fill_rounded_rect(x + 12.0, y + 54.0, ((w - 24.0) * ratio).max(5.0), 5.0, 2.5, ThemeTokens::accent_blue());
            }
            canvas.draw_text(&format!("{pct}% of {:.1} L goal", s.water_goal_liters), x + 12.0, y + 64.0, w - 24.0, 14.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_secondary());
        }
        _ => {
            // "This week"
            let done = state.todos.iter().filter(|t| t.is_done).count();
            let big = if let Some(ev) = state.events.first() {
                format!("Next: {}", ev.title)
            } else {
                format!("{done}/{} tasks", state.todos.len())
            };
            canvas.draw_fluent_icon(icons::TODO, x + w - 28.0, y + 7.0, 18.0, 18.0, 12.0, ThemeTokens::text_secondary());
            canvas.draw_text(&big, x + 12.0, y + 28.0, w - 24.0, 22.0, ThemeTokens::FONT_BASE + 1.0, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::text_primary());
            canvas.draw_text(&format!("{} events scheduled", state.events.len()), x + 12.0, y + 58.0, w - 24.0, 16.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_secondary());
        }
    }
}
