use crate::model::{AppState, NoteItem};
use crate::platform::gfx::{rgba, D2dCanvas, FontWeight, TextAlign};
use crate::services;
use crate::time_util::{
    civil_from_days, days_from_civil, days_in_month, month_full, month_short, parse_iso_date,
    short_weekday, weekday_of, LocalDateTime,
};
use crate::ui::icons;
use crate::ui::pages::{hit_hover, HitRegion, NotchAction, NotchRuntime};
use crate::ui::theme::ThemeTokens;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;

pub fn visible_calendar_weeks(year: i32, month: u32, monday_first: bool, week_view: bool) -> u8 {
    if week_view {
        return 4;
    }
    let start_wd = if monday_first { 1 } else { 0 };
    let first_wd = weekday_of(year, month, 1) as i32;
    let offset = (first_wd - start_wd).rem_euclid(7);
    let dim = days_in_month(year, month) as i32;
    (((offset + dim + 6) / 7).clamp(4, 6)) as u8
}

fn format_day_heading(iso: &str, today_iso: &str) -> String {
    if let Some((y, m, d)) = parse_iso_date(iso) {
        let wd = short_weekday(weekday_of(y, m, d));
        if iso == today_iso {
            format!("Today · {wd} {d} {}", month_short(m))
        } else {
            format!("{wd} {d} {} {y}", month_short(m))
        }
    } else {
        iso.to_string()
    }
}

fn draw_side_by_side_calendar(
    canvas: &D2dCanvas<'_>,
    state: &AppState,
    rt: &NotchRuntime,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) {
    let nbx = x + w - 168.0;
    let nby = y - 26.0;
    let nhov = hit_hover(rt, nbx, nby, 54.0, 21.0);
    canvas.fill_rounded_rect(nbx, nby, 54.0, 21.0, 10.5, rgba(250, 204, 21, if nhov { 0.22 } else { 0.13 }));
    canvas.draw_text("Notes", nbx, nby, 54.0, 21.0, ThemeTokens::FONT_XS, FontWeight::SemiBold, TextAlign::Center, false, rgba(250, 204, 21, 1.0));
    hits.push(HitRegion { x: nbx, y: nby, w: 54.0, h: 21.0, action: NotchAction::TodoToggleNotes });

    let bx = x + w - 108.0;
    let by = y - 26.0;
    let hov = hit_hover(rt, bx, by, 68.0, 21.0);
    canvas.fill_rounded_rect(bx, by, 68.0, 21.0, 10.5, rgba(255, 255, 255, if hov { 0.16 } else { 0.09 }));
    canvas.draw_text("< Tasks", bx, by, 68.0, 21.0, ThemeTokens::FONT_XS, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_primary());
    hits.push(HitRegion { x: bx, y: by, w: 68.0, h: 21.0, action: NotchAction::TodoToggleCalendar });

    let now = LocalDateTime::now();
    let today_iso = now.format_iso_date();
    let s = &state.settings;

    // Left column (selected day agenda + tasks)
    let lw = (w * 0.44).clamp(220.0, 278.0);
    let top_y = y + 6.0;
    let sel_label = format_day_heading(&rt.todo_cal_selected_date, &today_iso);
    canvas.draw_text(&sel_label, x, top_y, lw - 122.0, 20.0, ThemeTokens::FONT_SM, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::text_primary());

    let sync_x = x + lw - 118.0;
    let sync_hov = hit_hover(rt, sync_x, top_y, 56.0, 20.0);
    canvas.fill_rounded_rect(sync_x, top_y, 56.0, 20.0, 7.0, rgba(255, 255, 255, if sync_hov { 0.14 } else { 0.07 }));
    canvas.draw_text("Sync .ics", sync_x, top_y, 56.0, 20.0, 9.5, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_secondary());
    hits.push(HitRegion { x: sync_x, y: top_y, w: 56.0, h: 20.0, action: NotchAction::CalendarSyncIcs });

    let add_x = x + lw - 58.0;
    let add_hov = hit_hover(rt, add_x, top_y, 58.0, 20.0);
    canvas.fill_rounded_rect(add_x, top_y, 58.0, 20.0, 7.0, if add_hov { ThemeTokens::pill_bg_active() } else { ThemeTokens::pill_bg() });
    canvas.draw_text("+ Event", add_x, top_y, 58.0, 20.0, 9.5, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_primary());
    hits.push(HitRegion { x: add_x, y: top_y, w: 58.0, h: 20.0, action: NotchAction::CalendarAddQuick });

    let mut cy = top_y + 26.0;
    let max_y = y + h - 4.0;
    let day_events: Vec<_> = state
        .events
        .iter()
        .filter(|e| e.date_iso == rt.todo_cal_selected_date || (rt.todo_cal_selected_date == today_iso && e.date_iso.is_empty()))
        .take(3)
        .collect();

    if day_events.is_empty() && state.todos.is_empty() {
        canvas.fill_rounded_rect(x, cy, lw, (h - 38.0).max(48.0), 10.0, rgba(255, 255, 255, 0.035));
        canvas.draw_text("No tasks or events", x, cy + 16.0, lw, 16.0, ThemeTokens::FONT_XS + 0.5, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_secondary());
        canvas.draw_text("Pick another date or + Event", x, cy + 34.0, lw, 14.0, 9.5, FontWeight::Normal, TextAlign::Center, false, ThemeTokens::text_muted());
    } else {
        for ev in day_events {
            if cy + 25.0 > max_y {
                break;
            }
            canvas.fill_rounded_rect(x, cy, lw, 24.0, 7.0, rgba(59, 130, 246, 0.14));
            canvas.fill_circle(x + 10.0, cy + 12.0, 3.0, ThemeTokens::accent_blue());
            canvas.draw_text(&ev.title, x + 18.0, cy + 2.0, lw - 86.0, 20.0, ThemeTokens::FONT_XS + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
            canvas.draw_text(&ev.time_label, x + lw - 66.0, cy + 2.0, 60.0, 20.0, 9.0, FontWeight::Normal, TextAlign::Right, false, ThemeTokens::text_secondary());
            cy += 27.0;
        }
        for (idx, todo) in state.todos.iter().enumerate() {
            if cy + 25.0 > max_y {
                break;
            }
            let row_hov = hit_hover(rt, x, cy, lw, 24.0);
            canvas.fill_rounded_rect(
                x,
                cy,
                lw,
                24.0,
                7.0,
                if todo.is_done {
                    rgba(34, 197, 94, 0.14)
                } else {
                    rgba(255, 255, 255, if row_hov { 0.10 } else { 0.05 })
                },
            );
            let cbx = x + 12.0;
            let cby = cy + 12.0;
            if todo.is_done {
                canvas.fill_circle(cbx, cby, 5.5, ThemeTokens::accent_green());
                canvas.draw_fluent_icon(icons::CHECK, cbx - 5.5, cby - 5.5, 11.0, 11.0, 7.5, rgba(0, 0, 0, 1.0));
                canvas.draw_strikethrough_text(&todo.title, x + 24.0, cy + 2.0, lw - 94.0, 20.0, ThemeTokens::FONT_XS, FontWeight::Normal, rgba(226, 232, 240, 0.72));
            } else {
                canvas.draw_arc_ring(cbx, cby, 5.0, 1.2, 1.0, rgba(255, 255, 255, 0.42), rgba(0, 0, 0, 0.0));
                canvas.draw_text(&todo.title, x + 24.0, cy + 2.0, lw - 94.0, 20.0, ThemeTokens::FONT_XS, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
            }
            canvas.draw_text(&todo.time_label, x + lw - 66.0, cy + 2.0, 60.0, 20.0, 9.0, FontWeight::Normal, TextAlign::Right, false, ThemeTokens::text_muted());
            hits.push(HitRegion { x, y: cy, w: lw, h: 24.0, action: NotchAction::TodoToggle(idx) });
            cy += 27.0;
        }
    }

    // Divider
    let div_x = x + lw + 10.0;
    canvas.fill_rounded_rect(div_x, top_y, 1.0, (h - 10.0).max(80.0), 0.5, rgba(255, 255, 255, 0.08));

    // Right column (interactive month/week calendar grid)
    let rx = div_x + 11.0;
    let rw = (w - lw - 21.0).max(200.0);
    let m_title = format!("{} {}", month_full(rt.todo_cal_month), rt.todo_cal_year);
    canvas.draw_text(&m_title, rx, top_y, (rw - 122.0).max(60.0), 20.0, ThemeTokens::FONT_SM, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::text_primary());

    let p_x = rx + rw - 118.0;
    let n_x = rx + rw - 95.0;
    let t_x = rx + rw - 72.0;
    let v_x = rx + rw - 32.0;
    for (bx0, bw, lbl, act) in [
        (p_x, 20.0, "<", NotchAction::TodoCalPrevMonth),
        (n_x, 20.0, ">", NotchAction::TodoCalNextMonth),
        (t_x, 38.0, "Today", NotchAction::TodoCalToday),
        (v_x, 32.0, if rt.todo_cal_week_view { "Wk" } else { "Mo" }, NotchAction::TodoCalToggleView),
    ] {
        let bhov = hit_hover(rt, bx0, top_y, bw, 20.0);
        canvas.fill_rounded_rect(bx0, top_y, bw, 20.0, 6.0, rgba(255, 255, 255, if bhov { 0.16 } else { 0.07 }));
        canvas.draw_text(lbl, bx0, top_y, bw, 20.0, 9.5, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_primary());
        hits.push(HitRegion { x: bx0, y: top_y, w: bw, h: 20.0, action: act });
    }

    let start_wd = if s.calendar_week_monday { 1 } else { 0 };
    let labels = ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"];
    let cell_w = rw / 7.0;
    let wd_y = top_y + 23.0;
    for col in 0..7 {
        let wd = ((start_wd + col) % 7) as usize;
        canvas.draw_text(labels[wd], rx + col as f32 * cell_w, wd_y, cell_w, 13.0, 8.5, FontWeight::Bold, TextAlign::Center, false, ThemeTokens::text_muted());
    }

    let grid_y = wd_y + 15.0;
    let grid_h = (y + h - 4.0 - grid_y).max(60.0);

    if rt.todo_cal_week_view {
        let (sy, sm, sd) = parse_iso_date(&rt.todo_cal_selected_date).unwrap_or((now.year, now.month, now.day));
        let sel_days = days_from_civil(sy, sm, sd);
        let sel_wd = weekday_of(sy, sm, sd) as i32;
        let offset = (sel_wd - start_wd).rem_euclid(7) as i64;
        let row_start = sel_days - offset;
        let cell_h = 38.0;
        for col in 0..7 {
            let (cy0, cm0, cd0) = civil_from_days(row_start + col as i64);
            let iso = format!("{cy0:04}-{cm0:02}-{cd0:02}");
            let is_sel = iso == rt.todo_cal_selected_date;
            let is_today = iso == today_iso;
            let cx0 = rx + col as f32 * cell_w;
            let hov = hit_hover(rt, cx0 + 2.0, grid_y, cell_w - 4.0, cell_h);
            let bg = if is_sel {
                ThemeTokens::accent_blue()
            } else if is_today {
                rgba(59, 130, 246, 0.22)
            } else {
                rgba(255, 255, 255, if hov { 0.12 } else { 0.05 })
            };
            canvas.fill_rounded_rect(cx0 + 2.0, grid_y + 2.0, cell_w - 4.0, cell_h - 4.0, 8.0, bg);
            canvas.draw_text(&cd0.to_string(), cx0 + 2.0, grid_y + 6.0, cell_w - 4.0, 20.0, ThemeTokens::FONT_SM, FontWeight::Bold, TextAlign::Center, false, if is_sel { rgba(255, 255, 255, 1.0) } else { ThemeTokens::text_primary() });
            if state.events.iter().any(|e| e.date_iso == iso) {
                canvas.fill_circle(cx0 + cell_w * 0.5, grid_y + cell_h - 9.0, 2.0, if is_sel { rgba(255, 255, 255, 0.95) } else { ThemeTokens::accent_blue() });
            }
            hits.push(HitRegion { x: cx0 + 2.0, y: grid_y + 2.0, w: cell_w - 4.0, h: cell_h - 4.0, action: NotchAction::TodoCalSelectDate(iso) });
        }
    } else {
        let weeks = visible_calendar_weeks(rt.todo_cal_year, rt.todo_cal_month, s.calendar_week_monday, false) as i32;
        let first_days = days_from_civil(rt.todo_cal_year, rt.todo_cal_month, 1);
        let first_wd = weekday_of(rt.todo_cal_year, rt.todo_cal_month, 1) as i32;
        let lead = (first_wd - start_wd).rem_euclid(7) as i64;
        let cell_h = (grid_h / weeks as f32).clamp(15.0, 22.0);
        for row in 0..weeks {
            for col in 0..7 {
                let d_num = first_days - lead + (row * 7 + col) as i64;
                let (cy0, cm0, cd0) = civil_from_days(d_num);
                let in_month = cy0 == rt.todo_cal_year && cm0 == rt.todo_cal_month;
                let iso = format!("{cy0:04}-{cm0:02}-{cd0:02}");
                let is_sel = iso == rt.todo_cal_selected_date;
                let is_today = iso == today_iso;
                let cx0 = rx + col as f32 * cell_w;
                let cy_pos = grid_y + row as f32 * cell_h;
                let hov = hit_hover(rt, cx0 + 1.5, cy_pos + 1.0, cell_w - 3.0, cell_h - 2.0);
                if is_sel {
                    canvas.fill_rounded_rect(cx0 + 3.0, cy_pos + 1.0, cell_w - 6.0, cell_h - 2.0, 6.0, ThemeTokens::accent_blue());
                } else if is_today {
                    canvas.fill_rounded_rect(cx0 + 3.0, cy_pos + 1.0, cell_w - 6.0, cell_h - 2.0, 6.0, rgba(59, 130, 246, 0.22));
                } else if hov {
                    canvas.fill_rounded_rect(cx0 + 3.0, cy_pos + 1.0, cell_w - 6.0, cell_h - 2.0, 6.0, rgba(255, 255, 255, 0.10));
                }
                let txt_col = if is_sel {
                    rgba(255, 255, 255, 1.0)
                } else if in_month {
                    ThemeTokens::text_primary()
                } else {
                    ThemeTokens::text_muted()
                };
                canvas.draw_text(&cd0.to_string(), cx0 + 2.0, cy_pos + 1.0, cell_w - 4.0, cell_h - 4.0, 9.5, if is_sel || is_today { FontWeight::Bold } else { FontWeight::Normal }, TextAlign::Center, false, txt_col);
                if state.events.iter().any(|e| e.date_iso == iso) {
                    canvas.fill_circle(cx0 + cell_w * 0.5, cy_pos + cell_h - 2.5, 1.5, if is_sel { rgba(255, 255, 255, 0.95) } else { ThemeTokens::accent_blue() });
                }
                hits.push(HitRegion {
                    x: cx0 + 1.5,
                    y: cy_pos + 1.0,
                    w: cell_w - 3.0,
                    h: cell_h - 2.0,
                    action: NotchAction::TodoCalSelectDate(iso),
                });
            }
        }
    }
}

fn note_accent_color(name: &str) -> D2D1_COLOR_F {
    let (r, g, b) = services::note_color_rgb(name);
    rgba(r, g, b, 1.0)
}

fn note_tint_color(name: &str, alpha: f32) -> D2D1_COLOR_F {
    let (r, g, b) = services::note_color_rgb(name);
    rgba(r, g, b, alpha)
}

fn draw_inline_todo_form(
    canvas: &D2dCanvas<'_>,
    rt: &NotchRuntime,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) {
    let pad = 8.0;
    let iw = w - pad * 2.0;
    canvas.fill_rounded_rect(x + pad, y + 8.0, iw, 24.0, 7.0, rgba(255, 255, 255, 0.08));
    canvas.draw_rounded_rect(
        x + pad,
        y + 8.0,
        iw,
        24.0,
        7.0,
        1.0,
        if rt.todo_time_focused { ThemeTokens::card_border() } else { ThemeTokens::text_primary() },
    );
    canvas.fill_circle(x + pad + 10.0, y + 20.0, 3.0, ThemeTokens::accent_green());
    let title_txt = if rt.todo_draft.is_empty() { "Task title" } else { rt.todo_draft.as_str() };
    canvas.draw_text(
        title_txt,
        x + pad + 18.0,
        y + 8.0,
        iw - 22.0,
        24.0,
        ThemeTokens::FONT_XS + 0.5,
        FontWeight::Normal,
        TextAlign::Left,
        false,
        if rt.todo_draft.is_empty() { ThemeTokens::text_muted() } else { ThemeTokens::text_primary() },
    );
    hits.push(HitRegion { x: x + pad, y: y + 8.0, w: iw, h: 24.0, action: NotchAction::TodoFocusInput });

    let row2_y = y + 38.0;
    let time_hov = hit_hover(rt, x + pad, row2_y, iw - 54.0, 20.0);
    canvas.fill_rounded_rect(x + pad, row2_y, iw - 54.0, 20.0, 6.0, rgba(255, 255, 255, if time_hov { 0.12 } else { 0.06 }));
    if rt.todo_time_focused {
        canvas.draw_rounded_rect(x + pad, row2_y, iw - 54.0, 20.0, 6.0, 1.0, ThemeTokens::text_primary());
    }
    canvas.draw_text(
        if rt.todo_draft_time.is_empty() { "HH:MM-HH:MM" } else { &rt.todo_draft_time },
        x + pad + 8.0,
        row2_y,
        iw - 66.0,
        20.0,
        9.5,
        FontWeight::Normal,
        TextAlign::Left,
        false,
        ThemeTokens::text_secondary(),
    );
    hits.push(HitRegion { x: x + pad, y: row2_y, w: iw - 54.0, h: 20.0, action: NotchAction::TodoFocusTime });

    let daily_x = x + pad + iw - 48.0;
    let daily_hov = hit_hover(rt, daily_x, row2_y, 48.0, 20.0);
    canvas.fill_rounded_rect(
        daily_x,
        row2_y,
        48.0,
        20.0,
        6.0,
        if rt.todo_draft_daily { rgba(52, 199, 89, 0.28) } else { rgba(255, 255, 255, if daily_hov { 0.13 } else { 0.07 }) },
    );
    canvas.draw_text("Daily", daily_x, row2_y, 48.0, 20.0, 9.5, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_primary());
    hits.push(HitRegion { x: daily_x, y: row2_y, w: 48.0, h: 20.0, action: NotchAction::TodoToggleDaily });

    let can_save = !rt.todo_draft.trim().is_empty()
        && (rt.todo_draft_time.is_empty() || crate::parse_todo_time_range(&rt.todo_draft_time).is_some());
    let row3_y = y + h - 27.0;
    let act_w = (iw - 8.0) * 0.5;
    let can_hov = hit_hover(rt, x + pad, row3_y, act_w, 22.0);
    canvas.fill_rounded_rect(x + pad, row3_y, act_w, 22.0, 7.0, rgba(255, 255, 255, if can_hov { 0.14 } else { 0.08 }));
    canvas.draw_text("Cancel", x + pad, row3_y, act_w, 22.0, ThemeTokens::FONT_XS, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_secondary());
    hits.push(HitRegion { x: x + pad, y: row3_y, w: act_w, h: 22.0, action: NotchAction::TodoCancelAdd });

    let save_x = x + pad + act_w + 8.0;
    canvas.fill_rounded_rect(save_x, row3_y, act_w, 22.0, 7.0, if can_save { ThemeTokens::accent_green() } else { ThemeTokens::text_muted() });
    canvas.draw_text("Save", save_x, row3_y, act_w, 22.0, ThemeTokens::FONT_XS, FontWeight::Bold, TextAlign::Center, false, rgba(0, 0, 0, 1.0));
    if can_save {
        hits.push(HitRegion { x: save_x, y: row3_y, w: act_w, h: 22.0, action: NotchAction::TodoAddQuick });
    }
}

fn draw_side_by_side_notes(
    canvas: &D2dCanvas<'_>,
    state: &AppState,
    rt: &NotchRuntime,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) {
    // Top-right switch controls (positioned cleanly left of equalizer)
    let hdr_y = y - 26.0;
    let cal_x = x + w - 104.0;
    let cal_hov = hit_hover(rt, cal_x, hdr_y, 62.0, 21.0);
    canvas.fill_rounded_rect(cal_x, hdr_y, 62.0, 21.0, 10.5, rgba(255, 255, 255, if cal_hov { 0.16 } else { 0.08 }));
    canvas.draw_text("Calendar", cal_x, hdr_y, 62.0, 21.0, ThemeTokens::FONT_XS, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_secondary());
    hits.push(HitRegion { x: cal_x, y: hdr_y, w: 62.0, h: 21.0, action: NotchAction::TodoToggleCalendar });

    let back_x = cal_x - 67.0;
    let back_hov = hit_hover(rt, back_x, hdr_y, 62.0, 21.0);
    canvas.fill_rounded_rect(back_x, hdr_y, 62.0, 21.0, 10.5, rgba(255, 255, 255, if back_hov { 0.16 } else { 0.10 }));
    canvas.draw_text("< Tasks", back_x, hdr_y, 62.0, 21.0, ThemeTokens::FONT_XS, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_primary());
    hits.push(HitRegion { x: back_x, y: hdr_y, w: 62.0, h: 21.0, action: NotchAction::TodoToggleNotes });

    // Left column: To-do tasks list
    let lw = 204.0;
    let col_y = y + 2.0;
    let done = state.todos.iter().filter(|t| t.is_done).count();
    let total = state.todos.len();
    canvas.draw_text("Tasks", x + 2.0, col_y, 50.0, 20.0, ThemeTokens::FONT_SM, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::text_primary());
    let badge_lbl = format!("{done}/{total}");
    canvas.fill_rounded_rect(x + 48.0, col_y + 2.0, 36.0, 16.0, 8.0, rgba(34, 197, 94, 0.18));
    canvas.draw_text(&badge_lbl, x + 48.0, col_y + 2.0, 36.0, 16.0, 9.5, FontWeight::Bold, TextAlign::Center, false, ThemeTokens::accent_green());

    let add_x = x + lw - 24.0;
    let add_hov = hit_hover(rt, add_x, col_y, 24.0, 20.0);
    canvas.fill_rounded_rect(add_x, col_y, 24.0, 20.0, 10.0, if rt.todo_adding { ThemeTokens::accent_green() } else { rgba(255, 255, 255, if add_hov { 0.16 } else { 0.08 }) });
    canvas.draw_fluent_icon(if rt.todo_adding { icons::CLOSE } else { icons::ADD }, add_x, col_y, 24.0, 20.0, 9.5, if rt.todo_adding { rgba(0, 0, 0, 1.0) } else { ThemeTokens::text_primary() });
    hits.push(HitRegion {
        x: add_x,
        y: col_y,
        w: 24.0,
        h: 20.0,
        action: if rt.todo_adding { NotchAction::TodoCancelAdd } else { NotchAction::TodoStartAdd },
    });

    let panel_y = y + 26.0;
    let panel_h = (h - 28.0).max(120.0);
    canvas.fill_rounded_rect(x, panel_y, lw, panel_h, 11.0, rgba(255, 255, 255, 0.035));

    if rt.todo_adding {
        draw_inline_todo_form(canvas, rt, x, panel_y, lw, panel_h, hits);
    } else if state.todos.is_empty() {
        canvas.draw_text("No tasks yet", x, panel_y + 42.0, lw, 16.0, ThemeTokens::FONT_XS + 0.5, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_secondary());
        canvas.draw_text("Tap + to add a task", x, panel_y + 60.0, lw, 14.0, 9.5, FontWeight::Normal, TextAlign::Center, false, ThemeTokens::text_muted());
    } else {
        let per_page = if total > 4 { 3 } else { 4 };
        let start = if total > 4 { (rt.todo_page_offset / 3) * 3 } else { 0 };
        let mut ry = panel_y + 6.0;
        for (idx, item) in state.todos.iter().enumerate().skip(start).take(per_page) {
            let ch = 33.0;
            let rhov = hit_hover(rt, x + 5.0, ry, lw - 10.0, ch);
            let bg = if item.is_done {
                rgba(34, 197, 94, if rhov { 0.22 } else { 0.15 })
            } else {
                rgba(255, 255, 255, if rhov { 0.11 } else { 0.055 })
            };
            canvas.fill_rounded_rect(x + 5.0, ry, lw - 10.0, ch, 8.0, bg);
            let cbx = x + 16.0;
            let cby = ry + ch * 0.5;
            if item.is_done {
                canvas.fill_circle(cbx, cby, 6.0, ThemeTokens::accent_green());
                canvas.draw_fluent_icon(icons::CHECK, cbx - 6.0, cby - 6.0, 12.0, 12.0, 7.5, rgba(0, 0, 0, 1.0));
            } else {
                canvas.draw_arc_ring(cbx, cby, 5.5, 1.3, 1.0, rgba(255, 255, 255, 0.42), rgba(0, 0, 0, 0.0));
            }
            let tx = x + 28.0;
            let tw = lw - 38.0;
            if item.is_done {
                canvas.draw_strikethrough_text(&item.title, tx, ry + 5.0, tw, 14.0, ThemeTokens::FONT_XS + 0.5, FontWeight::SemiBold, rgba(226, 232, 240, 0.78));
            } else {
                canvas.draw_text(&item.title, tx, ry + 5.0, tw, 14.0, ThemeTokens::FONT_XS + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
            }
            canvas.draw_text(&item.time_label, tx, ry + 19.0, tw, 12.0, 9.0, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_muted());
            hits.push(HitRegion { x: x + 5.0, y: ry, w: lw - 10.0, h: ch, action: NotchAction::TodoToggle(idx) });
            ry += ch + 5.0;
        }
        if total > 4 {
            let pages_n = (total + 2) / 3;
            let cur_p = (start / 3).min(pages_n.saturating_sub(1));
            let py = panel_y + panel_h - 21.0;
            let prev_ok = cur_p > 0;
            let next_ok = cur_p + 1 < pages_n;
            canvas.fill_rounded_rect(x + 8.0, py, 22.0, 16.0, 6.0, rgba(255, 255, 255, if prev_ok { 0.08 } else { 0.04 }));
            canvas.draw_text("<", x + 8.0, py, 22.0, 16.0, 9.5, FontWeight::SemiBold, TextAlign::Center, false, if prev_ok { ThemeTokens::text_primary() } else { ThemeTokens::text_muted() });
            if prev_ok {
                hits.push(HitRegion { x: x + 8.0, y: py, w: 22.0, h: 16.0, action: NotchAction::TodoPagePrev });
            }
            canvas.draw_text(&format!("{}/{}", cur_p + 1, pages_n), x + 32.0, py, 36.0, 16.0, 9.5, FontWeight::Normal, TextAlign::Center, false, ThemeTokens::text_muted());
            canvas.fill_rounded_rect(x + 70.0, py, 22.0, 16.0, 6.0, rgba(255, 255, 255, if next_ok { 0.08 } else { 0.04 }));
            canvas.draw_text(">", x + 70.0, py, 22.0, 16.0, 9.5, FontWeight::SemiBold, TextAlign::Center, false, if next_ok { ThemeTokens::text_primary() } else { ThemeTokens::text_muted() });
            if next_ok {
                hits.push(HitRegion { x: x + 70.0, y: py, w: 22.0, h: 16.0, action: NotchAction::TodoPageNext });
            }
        }
    }

    // Subtle vertical divider between To-do list and Microsoft Notes workspace
    let div_x = x + lw + 10.0;
    canvas.draw_line(div_x, y + 6.0, div_x, y + h - 4.0, 1.0, rgba(255, 255, 255, 0.08));

    // Right column: Microsoft Notes workspace (master-detail split)
    let rx = div_x + 10.0;
    let rw = (x + w - rx).max(260.0);

    // Notes toolbar
    canvas.draw_text("Notes", rx, col_y, 44.0, 20.0, ThemeTokens::FONT_SM, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::text_primary());
    let prov = &rt.notes_sync_status;
    let prov_w = (canvas.measure_text_width(prov, 9.5, FontWeight::SemiBold) + 22.0).clamp(58.0, 108.0);
    let prov_x = rx + 46.0;
    let prov_col = if rt.notes_provider_active == "OneNote" {
        rgba(192, 132, 252, 1.0)
    } else if rt.notes_provider_active == "StickyNotes" {
        rgba(250, 204, 21, 1.0)
    } else {
        ThemeTokens::accent_blue()
    };
    canvas.fill_rounded_rect(prov_x, col_y + 2.0, prov_w, 16.0, 8.0, rgba(255, 255, 255, 0.07));
    canvas.fill_circle(prov_x + 8.0, col_y + 10.0, 2.8, prov_col);
    canvas.draw_text(prov, prov_x + 13.0, col_y + 2.0, prov_w - 17.0, 16.0, 9.0, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_secondary());

    let ms_w = 62.0;
    let ms_x = rx + rw - ms_w;
    let ms_hov = hit_hover(rt, ms_x, col_y, ms_w, 20.0);
    canvas.fill_rounded_rect(ms_x, col_y, ms_w, 20.0, 10.0, rgba(168, 85, 247, if ms_hov { 0.30 } else { 0.18 }));
    canvas.draw_fluent_icon(icons::OPEN_EXTERNAL, ms_x + 5.0, col_y, 14.0, 20.0, 9.0, rgba(233, 213, 255, 1.0));
    canvas.draw_text("MS App", ms_x + 19.0, col_y, ms_w - 22.0, 20.0, 9.5, FontWeight::SemiBold, TextAlign::Left, false, rgba(233, 213, 255, 1.0));
    hits.push(HitRegion { x: ms_x, y: col_y, w: ms_w, h: 20.0, action: NotchAction::NoteOpenExternal });

    let sync_x = ms_x - 26.0;
    let sync_hov = hit_hover(rt, sync_x, col_y, 22.0, 20.0);
    canvas.fill_rounded_rect(sync_x, col_y, 22.0, 20.0, 10.0, rgba(255, 255, 255, if sync_hov { 0.16 } else { 0.08 }));
    canvas.draw_fluent_icon(icons::REFRESH, sync_x, col_y, 22.0, 20.0, 9.5, if rt.notes_syncing { prov_col } else { ThemeTokens::text_secondary() });
    hits.push(HitRegion { x: sync_x, y: col_y, w: 22.0, h: 20.0, action: NotchAction::NoteSyncNow });

    let new_x = sync_x - 52.0;
    let new_hov = hit_hover(rt, new_x, col_y, 48.0, 20.0);
    canvas.fill_rounded_rect(new_x, col_y, 48.0, 20.0, 10.0, rgba(250, 204, 21, if new_hov { 0.28 } else { 0.17 }));
    canvas.draw_text("+ New", new_x, col_y, 48.0, 20.0, 9.5, FontWeight::Bold, TextAlign::Center, false, rgba(254, 240, 138, 1.0));
    hits.push(HitRegion { x: new_x, y: col_y, w: 48.0, h: 20.0, action: NotchAction::NoteNew });

    // Notes list (left sub-column) & Note editor (right sub-column)
    let list_w = 132.0;
    let note_count = state.notes.len();
    canvas.fill_rounded_rect(rx, panel_y, list_w, panel_h, 11.0, rgba(255, 255, 255, 0.035));

    if state.notes.is_empty() {
        canvas.draw_text("No notes yet", rx, panel_y + 42.0, list_w, 16.0, ThemeTokens::FONT_XS, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_secondary());
        canvas.draw_text("Click + New", rx, panel_y + 60.0, list_w, 14.0, 9.0, FontWeight::Normal, TextAlign::Center, false, ThemeTokens::text_muted());
    } else {
        let per_page = if note_count > 4 { 3 } else { 4 };
        let start = if note_count > 4 { rt.notes_page_offset.min(note_count.saturating_sub(1)) } else { 0 };
        let mut ny = panel_y + 5.0;
        for (idx, note) in state.notes.iter().enumerate().skip(start).take(per_page) {
            let ch = 34.0;
            let sel = idx == rt.selected_note_idx;
            let nh = hit_hover(rt, rx + 4.0, ny, list_w - 8.0, ch);
            let bg = if sel {
                note_tint_color(&note.color, 0.20)
            } else {
                rgba(255, 255, 255, if nh { 0.10 } else { 0.05 })
            };
            canvas.fill_rounded_rect(rx + 4.0, ny, list_w - 8.0, ch, 8.0, bg);
            if sel {
                canvas.draw_rounded_rect(rx + 4.0, ny, list_w - 8.0, ch, 8.0, 1.0, note_tint_color(&note.color, 0.55));
            }
            canvas.fill_rounded_rect(rx + 8.0, ny + 6.0, 3.0, ch - 12.0, 1.5, note_accent_color(&note.color));
            let title_disp = if note.title.trim().is_empty() { "Untitled" } else { note.title.as_str() };
            let title_w = if note.is_pinned { list_w - 34.0 } else { list_w - 25.0 };
            canvas.draw_text(title_disp, rx + 15.0, ny + 4.0, title_w, 14.0, ThemeTokens::FONT_XS, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
            if note.is_pinned {
                canvas.fill_circle(rx + list_w - 11.0, ny + 11.0, 2.2, note_accent_color(&note.color));
            }
            let src_short = match note.source.as_str() {
                "OneNote" => "OneNote",
                "StickyNotes" => "Sticky",
                _ => "Local",
            };
            let sub = if note.updated_label.is_empty() {
                src_short.to_string()
            } else {
                format!("{src_short} · {}", note.updated_label)
            };
            canvas.draw_text(&sub, rx + 15.0, ny + 19.0, list_w - 24.0, 12.0, 9.0, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_muted());
            hits.push(HitRegion { x: rx + 4.0, y: ny, w: list_w - 8.0, h: ch, action: NotchAction::NoteSelect(idx) });
            ny += ch + 5.0;
        }
        if note_count > 4 {
            let pages_n = (note_count + 2) / 3;
            let cur_p = (start / 3).min(pages_n.saturating_sub(1));
            let py = panel_y + panel_h - 21.0;
            let prev_ok = cur_p > 0;
            let next_ok = cur_p + 1 < pages_n;
            canvas.fill_rounded_rect(rx + 6.0, py, 20.0, 16.0, 6.0, rgba(255, 255, 255, if prev_ok { 0.08 } else { 0.04 }));
            canvas.draw_text("<", rx + 6.0, py, 20.0, 16.0, 9.5, FontWeight::SemiBold, TextAlign::Center, false, if prev_ok { ThemeTokens::text_primary() } else { ThemeTokens::text_muted() });
            if prev_ok {
                hits.push(HitRegion { x: rx + 6.0, y: py, w: 20.0, h: 16.0, action: NotchAction::NotePagePrev });
            }
            canvas.draw_text(&format!("{}/{}", cur_p + 1, pages_n), rx + 28.0, py, 32.0, 16.0, 9.5, FontWeight::Normal, TextAlign::Center, false, ThemeTokens::text_muted());
            canvas.fill_rounded_rect(rx + 62.0, py, 20.0, 16.0, 6.0, rgba(255, 255, 255, if next_ok { 0.08 } else { 0.04 }));
            canvas.draw_text(">", rx + 62.0, py, 20.0, 16.0, 9.5, FontWeight::SemiBold, TextAlign::Center, false, if next_ok { ThemeTokens::text_primary() } else { ThemeTokens::text_muted() });
            if next_ok {
                hits.push(HitRegion { x: rx + 62.0, y: py, w: 20.0, h: 16.0, action: NotchAction::NotePageNext });
            }
        }
    }

    // Active Note Editor Card
    let ed_x = rx + list_w + 8.0;
    let ed_w = (rw - list_w - 8.0).max(160.0);
    let active_note: Option<&NoteItem> = state.notes.get(rt.selected_note_idx);
    let active_color = rt.note_draft_color.as_str();
    let accent = note_accent_color(active_color);

    canvas.fill_rounded_rect(ed_x, panel_y, ed_w, panel_h, 11.0, rgba(255, 255, 255, 0.045));
    canvas.fill_gradient_rounded_rect(
        ed_x,
        panel_y,
        ed_w,
        52.0,
        11.0,
        note_tint_color(active_color, 0.16),
        rgba(0, 0, 0, 0.0),
        true,
    );
    canvas.draw_rounded_rect(
        ed_x,
        panel_y,
        ed_w,
        panel_h,
        11.0,
        if rt.note_focus != 0 { 1.3 } else { 1.0 },
        note_tint_color(active_color, if rt.note_focus != 0 { 0.65 } else { 0.28 }),
    );

    // Editor Title Bar + Pin / Copy / +Task / Delete icon actions
    let title_y = panel_y + 5.0;
    let title_w = ed_w - 98.0;
    let title_disp = if rt.note_focus == 1 {
        format!("{}|", rt.note_draft_title)
    } else if rt.note_draft_title.is_empty() {
        "Note title...".into()
    } else {
        rt.note_draft_title.clone()
    };
    canvas.draw_text(
        &title_disp,
        ed_x + 10.0,
        title_y,
        title_w,
        22.0,
        ThemeTokens::FONT_SM,
        FontWeight::Bold,
        TextAlign::Left,
        false,
        if rt.note_draft_title.is_empty() && rt.note_focus != 1 { ThemeTokens::text_muted() } else { ThemeTokens::text_primary() },
    );
    hits.push(HitRegion { x: ed_x + 8.0, y: title_y, w: title_w, h: 22.0, action: NotchAction::NoteFocusTitle });

    let pinned = active_note.is_some_and(|n| n.is_pinned);
    let act_x0 = ed_x + ed_w - 84.0;
    let icon_btns: [(&str, D2D1_COLOR_F, NotchAction); 4] = [
        (
            if pinned { icons::PINNED } else { icons::PIN },
            if pinned { accent } else { ThemeTokens::text_secondary() },
            NotchAction::NoteTogglePin(rt.selected_note_idx),
        ),
        (icons::COPY, ThemeTokens::text_secondary(), NotchAction::NoteCopy),
        (icons::TODO, ThemeTokens::accent_green(), NotchAction::NoteToTodo),
        (icons::DELETE, rgba(248, 113, 113, 0.92), NotchAction::NoteDelete(rt.selected_note_idx)),
    ];
    for (bi, (glyph, col, act)) in icon_btns.into_iter().enumerate() {
        let bx = act_x0 + (bi as f32) * 19.5;
        let bh = hit_hover(rt, bx, title_y + 1.0, 18.0, 20.0);
        if bh {
            canvas.fill_rounded_rect(bx, title_y + 1.0, 18.0, 20.0, 6.0, rgba(255, 255, 255, 0.12));
        }
        canvas.draw_fluent_icon(glyph, bx, title_y + 1.0, 18.0, 20.0, 9.5, col);
        hits.push(HitRegion { x: bx, y: title_y + 1.0, w: 18.0, h: 20.0, action: act });
    }

    canvas.draw_line(ed_x + 10.0, panel_y + 30.0, ed_x + ed_w - 10.0, panel_y + 30.0, 1.0, rgba(255, 255, 255, 0.08));

    // Editor Body (wrapped multi-line text area)
    let body_y = panel_y + 35.0;
    let body_h = (panel_h - 65.0).max(52.0);
    if rt.note_focus == 2 {
        canvas.fill_rounded_rect(ed_x + 6.0, body_y, ed_w - 12.0, body_h, 7.0, rgba(255, 255, 255, 0.04));
    }
    let body_disp = if rt.note_focus == 2 {
        format!("{}|", rt.note_draft_body)
    } else if rt.note_draft_body.trim().is_empty() {
        "Write a note...\nTab switches field · Ctrl+S syncs to Microsoft Notes".into()
    } else {
        rt.note_draft_body.clone()
    };
    canvas.draw_text(
        &body_disp,
        ed_x + 10.0,
        body_y + 3.0,
        ed_w - 20.0,
        body_h - 6.0,
        ThemeTokens::FONT_XS + 0.5,
        FontWeight::Normal,
        TextAlign::Left,
        true,
        if rt.note_draft_body.trim().is_empty() && rt.note_focus != 2 { ThemeTokens::text_muted() } else { rgba(241, 245, 249, 0.94) },
    );
    hits.push(HitRegion { x: ed_x + 6.0, y: body_y, w: ed_w - 12.0, h: body_h, action: NotchAction::NoteFocusBody });

    // Footer: 5 Sticky Note color dots + Save / Synced status pill
    let fy = panel_y + panel_h - 25.0;
    for (ci, (cname, (r, g, b))) in services::NOTE_COLORS.iter().take(5).enumerate() {
        let cx = ed_x + 15.0 + (ci as f32) * 16.0;
        let cy = fy + 10.0;
        let is_cur = active_color.eq_ignore_ascii_case(cname);
        canvas.fill_circle(cx, cy, 4.8, rgba(*r, *g, *b, 0.96));
        if is_cur {
            canvas.draw_circle(cx, cy, 6.8, 1.3, rgba(255, 255, 255, 0.95));
        }
        hits.push(HitRegion { x: cx - 7.5, y: cy - 8.0, w: 15.0, h: 16.0, action: NotchAction::NoteSetColor((*cname).to_string()) });
    }

    let save_w = 72.0;
    let save_x = ed_x + ed_w - save_w - 8.0;
    let show_cta = rt.note_draft_dirty || rt.note_focus != 0;
    let save_hov = hit_hover(rt, save_x, fy, save_w, 20.0);
    let save_bg = if show_cta {
        accent
    } else {
        rgba(255, 255, 255, if save_hov { 0.14 } else { 0.08 })
    };
    let save_lbl = if show_cta {
        "Save"
    } else if active_note.is_some_and(|n| n.source == "OneNote") {
        "OneNote ✓"
    } else if active_note.is_some_and(|n| n.source == "StickyNotes") {
        "Sticky ✓"
    } else {
        "Saved ✓"
    };
    canvas.fill_rounded_rect(save_x, fy, save_w, 20.0, 10.0, save_bg);
    canvas.draw_text(
        save_lbl,
        save_x,
        fy,
        save_w,
        20.0,
        9.5,
        FontWeight::Bold,
        TextAlign::Center,
        false,
        if show_cta { rgba(12, 16, 24, 1.0) } else { ThemeTokens::text_secondary() },
    );
    hits.push(HitRegion { x: save_x, y: fy, w: save_w, h: 20.0, action: NotchAction::NoteSave });
}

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
    if rt.todo_show_notes {
        draw_side_by_side_notes(canvas, state, rt, x, y, w, h, hits);
        return;
    }
    if rt.todo_show_calendar {
        draw_side_by_side_calendar(canvas, state, rt, x, y, w, h, hits);
        return;
    }

    let done = state.todos.iter().filter(|t| t.is_done).count();
    let total = state.todos.len();
    let left_w = (w * 0.44).max(146.0);
    let right_x = x + left_w + 10.0;
    let right_w = (w - left_w - 10.0).max(120.0);

    // Left column: large done/total, circular Calendar button, "Task Done Today", Add & Edit pills
    let count_lbl = format!("{done}/{total}");
    let count_w = canvas.measure_text_width(&count_lbl, 34.0, FontWeight::Bold);
    canvas.draw_text(
        &count_lbl,
        x + 2.0,
        y + 8.0,
        count_w + 8.0,
        36.0,
        34.0,
        FontWeight::Bold,
        TextAlign::Left,
        false,
        ThemeTokens::text_primary(),
    );

    let cal_cx = (x + count_w + 22.0).min(x + left_w - 46.0);
    let cal_cy = y + 26.0;
    let cal_hov = hit_hover(rt, cal_cx - 14.0, cal_cy - 14.0, 28.0, 28.0);
    canvas.fill_circle(cal_cx, cal_cy, 13.0, rgba(255, 255, 255, if cal_hov { 0.14 } else { 0.08 }));
    canvas.draw_fluent_icon(icons::CALENDAR, cal_cx - 13.0, cal_cy - 13.0, 26.0, 26.0, 11.5, ThemeTokens::text_primary());
    canvas.fill_circle(cal_cx + 8.5, cal_cy - 8.5, 2.8, rgba(59, 130, 246, 1.0));
    hits.push(HitRegion { x: cal_cx - 14.0, y: cal_cy - 14.0, w: 28.0, h: 28.0, action: NotchAction::TodoToggleCalendar });

    let notes_cx = cal_cx + 30.0;
    let notes_hov = hit_hover(rt, notes_cx - 14.0, cal_cy - 14.0, 28.0, 28.0);
    canvas.fill_circle(notes_cx, cal_cy, 13.0, rgba(250, 204, 21, if notes_hov { 0.20 } else { 0.12 }));
    canvas.draw_fluent_icon(icons::NOTE, notes_cx - 13.0, cal_cy - 13.0, 26.0, 26.0, 11.5, rgba(254, 240, 138, 1.0));
    canvas.fill_circle(notes_cx + 8.5, cal_cy - 8.5, 2.8, rgba(250, 204, 21, 1.0));
    hits.push(HitRegion { x: notes_cx - 14.0, y: cal_cy - 14.0, w: 28.0, h: 28.0, action: NotchAction::TodoToggleNotes });

    canvas.draw_text(
        "Task Done Today",
        x + 2.0,
        y + 48.0,
        left_w - 4.0,
        16.0,
        ThemeTokens::FONT_SM,
        FontWeight::Normal,
        TextAlign::Left,
        false,
        ThemeTokens::text_secondary(),
    );

    let btn_y = y + 66.0;
    let btn_w = ((left_w - 8.0) * 0.5).max(68.0);
    let add_bg = if rt.todo_adding {
        ThemeTokens::accent_green()
    } else if hit_hover(rt, x, btn_y, btn_w, 26.0) {
        rgba(255, 255, 255, 0.14)
    } else {
        rgba(255, 255, 255, 0.08)
    };
    canvas.fill_rounded_rect(x, btn_y, btn_w, 26.0, 13.0, add_bg);
    canvas.draw_fluent_icon(
        icons::ADD,
        x + 7.0,
        btn_y,
        12.0,
        26.0,
        9.0,
        if rt.todo_adding { rgba(0, 0, 0, 1.0) } else { ThemeTokens::text_primary() },
    );
    canvas.draw_text(
        "Add Task",
        x + 19.0,
        btn_y,
        btn_w - 22.0,
        26.0,
        ThemeTokens::FONT_XS,
        FontWeight::SemiBold,
        TextAlign::Left,
        false,
        if rt.todo_adding { rgba(0, 0, 0, 1.0) } else { ThemeTokens::text_primary() },
    );
    hits.push(HitRegion {
        x,
        y: btn_y,
        w: btn_w,
        h: 26.0,
        action: if rt.todo_adding { NotchAction::TodoCancelAdd } else { NotchAction::TodoStartAdd },
    });

    let ed_x = x + btn_w + 6.0;
    let ed_bg = if rt.todo_editing {
        rgba(255, 255, 255, 0.18)
    } else if hit_hover(rt, ed_x, btn_y, btn_w, 26.0) {
        rgba(255, 255, 255, 0.14)
    } else {
        rgba(255, 255, 255, 0.08)
    };
    canvas.fill_rounded_rect(ed_x, btn_y, btn_w, 26.0, 13.0, ed_bg);
    canvas.draw_fluent_icon(icons::EDIT, ed_x + 7.0, btn_y, 12.0, 26.0, 9.0, ThemeTokens::text_primary());
    canvas.draw_text(
        if rt.todo_editing { "Done Edit" } else { "Edit Task" },
        ed_x + 20.0,
        btn_y,
        btn_w - 22.0,
        26.0,
        ThemeTokens::FONT_XS,
        FontWeight::SemiBold,
        TextAlign::Left,
        false,
        ThemeTokens::text_primary(),
    );
    hits.push(HitRegion { x: ed_x, y: btn_y, w: btn_w, h: 26.0, action: NotchAction::TodoToggleEdit });

    if total > 2 && !rt.todo_adding {
        let total_pages = (total + 1) / 2;
        let page = (rt.todo_page_offset / 2).min(total_pages.saturating_sub(1));
        let py = btn_y + 27.0;
        let prev_ok = page > 0;
        let next_ok = page + 1 < total_pages;
        canvas.fill_rounded_rect(x, py, 22.0, 16.0, 6.0, rgba(255, 255, 255, if prev_ok && hit_hover(rt, x, py, 22.0, 16.0) { 0.14 } else { 0.06 }));
        canvas.draw_text("<", x, py, 22.0, 16.0, 9.5, FontWeight::SemiBold, TextAlign::Center, false, if prev_ok { ThemeTokens::text_primary() } else { ThemeTokens::text_muted() });
        if prev_ok {
            hits.push(HitRegion { x, y: py, w: 22.0, h: 16.0, action: NotchAction::TodoPagePrev });
        }
        canvas.draw_text(&format!("{}/{}", page + 1, total_pages), x + 24.0, py, 34.0, 16.0, 9.5, FontWeight::Normal, TextAlign::Center, false, ThemeTokens::text_muted());
        canvas.fill_rounded_rect(x + 60.0, py, 22.0, 16.0, 6.0, rgba(255, 255, 255, if next_ok && hit_hover(rt, x + 60.0, py, 22.0, 16.0) { 0.14 } else { 0.06 }));
        canvas.draw_text(">", x + 60.0, py, 22.0, 16.0, 9.5, FontWeight::SemiBold, TextAlign::Center, false, if next_ok { ThemeTokens::text_primary() } else { ThemeTokens::text_muted() });
        if next_ok {
            hits.push(HitRegion { x: x + 60.0, y: py, w: 22.0, h: 16.0, action: NotchAction::TodoPageNext });
        }
    }

    // Right column: rounded container holding inline Add form or task cards
    let box_y = y + 6.0;
    let box_h = (h - 14.0).max(88.0);
    canvas.fill_rounded_rect(right_x, box_y, right_w, box_h, 12.0, rgba(255, 255, 255, 0.04));

    if rt.todo_adding {
        draw_inline_todo_form(canvas, rt, right_x, box_y, right_w, box_h, hits);
        return;
    }

    if state.todos.is_empty() {
        canvas.draw_text("No tasks yet", right_x, box_y + 24.0, right_w, 18.0, ThemeTokens::FONT_SM, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_primary());
        canvas.draw_text("Click Add Task to create one", right_x, box_y + 44.0, right_w, 16.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Center, false, ThemeTokens::text_muted());
        return;
    }

    let start = rt.todo_page_offset.min(total.saturating_sub(1));
    let mut ry = box_y + 6.0;
    for (idx, item) in state.todos.iter().enumerate().skip(start).take(2) {
        let card_h = 32.0;
        let card_hov = hit_hover(rt, right_x + 6.0, ry, right_w - 12.0, card_h);
        let card_bg = if item.is_done {
            rgba(34, 197, 94, if card_hov { 0.22 } else { 0.16 })
        } else {
            rgba(255, 255, 255, if card_hov { 0.10 } else { 0.055 })
        };
        canvas.fill_rounded_rect(right_x + 6.0, ry, right_w - 12.0, card_h, 9.0, card_bg);

        let cbx = right_x + 18.0;
        let cby = ry + card_h * 0.5;
        if item.is_done {
            canvas.fill_circle(cbx, cby, 6.5, ThemeTokens::accent_green());
            canvas.draw_fluent_icon(icons::CHECK, cbx - 6.5, cby - 6.5, 13.0, 13.0, 8.0, rgba(0, 0, 0, 1.0));
        } else {
            canvas.draw_arc_ring(cbx, cby, 6.0, 1.3, 1.0, rgba(255, 255, 255, 0.42), rgba(0, 0, 0, 0.0));
        }

        let tx = right_x + 32.0;
        let tw = right_w - if rt.todo_editing { 62.0 } else { 42.0 };
        if item.is_done {
            canvas.draw_strikethrough_text(&item.title, tx, ry + 5.0, tw, 15.0, ThemeTokens::FONT_XS + 0.5, FontWeight::SemiBold, rgba(226, 232, 240, 0.78));
        } else {
            canvas.draw_text(&item.title, tx, ry + 5.0, tw, 15.0, ThemeTokens::FONT_XS + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
        }
        let sub = if item.is_daily {
            format!("{} · Daily", item.time_label)
        } else {
            item.time_label.clone()
        };
        canvas.draw_text(&sub, tx, ry + 20.0, tw, 13.0, 9.5, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_muted());

        if rt.todo_editing {
            hits.push(HitRegion { x: right_x + 6.0, y: ry, w: right_w - 36.0, h: card_h, action: NotchAction::TodoEdit(idx) });
            canvas.draw_fluent_icon(icons::CLOSE, right_x + right_w - 28.0, ry, 20.0, card_h, 9.0, ThemeTokens::accent_rose());
            hits.push(HitRegion { x: right_x + right_w - 30.0, y: ry, w: 24.0, h: card_h, action: NotchAction::TodoDelete(idx) });
        } else {
            hits.push(HitRegion { x: right_x + 6.0, y: ry, w: right_w - 12.0, h: card_h, action: NotchAction::TodoToggle(idx) });
        }
        ry += card_h + 6.0;
    }
}
