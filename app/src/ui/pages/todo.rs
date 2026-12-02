use crate::model::AppState;
use crate::platform::gfx::{rgba, D2dCanvas, FontWeight, TextAlign};
use crate::ui::icons;
use crate::ui::pages::{calendar, hit_hover, HitRegion, NotchAction, NotchRuntime};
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
    if rt.todo_show_calendar {
        let bx = x + w - 66.0;
        let by = y - 26.0;
        let hov = hit_hover(rt, bx, by, 66.0, 21.0);
        canvas.fill_rounded_rect(bx, by, 66.0, 21.0, 10.5, rgba(255, 255, 255, if hov { 0.16 } else { 0.09 }));
        canvas.draw_text("< Tasks", bx, by, 66.0, 21.0, ThemeTokens::FONT_XS, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_primary());
        hits.push(HitRegion { x: bx, y: by, w: 66.0, h: 21.0, action: NotchAction::TodoToggleCalendar });
        calendar::draw(canvas, state, rt, x, y + 6.0, w, h - 8.0, hits);
        return;
    }

    let done = state.todos.iter().filter(|t| t.is_done).count();
    let total = state.todos.len();
    let left_w = (w * 0.43).max(152.0);
    let right_x = x + left_w + 10.0;
    let right_w = (w - left_w - 10.0).max(120.0);

    // Left column: large done/total, circular Calendar button, "Task Done Today", Add & Edit pills
    let count_lbl = format!("{done}/{total}");
    let count_w = canvas.measure_text_width(&count_lbl, 28.0, FontWeight::Bold);
    canvas.draw_text(
        &count_lbl,
        x + 2.0,
        y + 8.0,
        count_w + 8.0,
        34.0,
        28.0,
        FontWeight::Bold,
        TextAlign::Left,
        false,
        ThemeTokens::text_primary(),
    );

    let cal_cx = x + count_w + 26.0;
    let cal_cy = y + 26.0;
    let cal_hov = hit_hover(rt, cal_cx - 14.0, cal_cy - 14.0, 28.0, 28.0);
    canvas.fill_circle(cal_cx, cal_cy, 13.5, rgba(255, 255, 255, if cal_hov { 0.14 } else { 0.08 }));
    canvas.draw_fluent_icon(icons::CALENDAR, cal_cx - 13.5, cal_cy - 13.5, 27.0, 27.0, 12.0, ThemeTokens::text_primary());
    canvas.fill_circle(cal_cx + 9.0, cal_cy - 9.0, 3.0, rgba(59, 130, 246, 1.0));
    hits.push(HitRegion { x: cal_cx - 14.0, y: cal_cy - 14.0, w: 28.0, h: 28.0, action: NotchAction::TodoToggleCalendar });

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

    let btn_y = y + 72.0;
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
        let py = btn_y + 30.0;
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
        let pad = 8.0;
        let iw = right_w - pad * 2.0;
        canvas.fill_rounded_rect(right_x + pad, box_y + 8.0, iw, 24.0, 7.0, rgba(255, 255, 255, 0.08));
        canvas.draw_rounded_rect(right_x + pad, box_y + 8.0, iw, 24.0, 7.0, 1.0, ThemeTokens::accent_green());
        canvas.fill_circle(right_x + pad + 10.0, box_y + 20.0, 3.0, ThemeTokens::accent_green());
        let title_txt = if rt.todo_draft.is_empty() { "Task title" } else { rt.todo_draft.as_str() };
        canvas.draw_text(
            title_txt,
            right_x + pad + 18.0,
            box_y + 8.0,
            iw - 22.0,
            24.0,
            ThemeTokens::FONT_XS + 0.5,
            FontWeight::Normal,
            TextAlign::Left,
            false,
            if rt.todo_draft.is_empty() { ThemeTokens::text_muted() } else { ThemeTokens::text_primary() },
        );
        hits.push(HitRegion { x: right_x + pad, y: box_y + 8.0, w: iw, h: 24.0, action: NotchAction::TodoFocusInput });

        let row2_y = box_y + 38.0;
        let time_hov = hit_hover(rt, right_x + pad, row2_y, iw - 54.0, 20.0);
        canvas.fill_rounded_rect(right_x + pad, row2_y, iw - 54.0, 20.0, 6.0, rgba(255, 255, 255, if time_hov { 0.12 } else { 0.06 }));
        canvas.draw_text(&rt.todo_draft_time, right_x + pad + 8.0, row2_y, iw - 66.0, 20.0, 9.5, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_secondary());
        hits.push(HitRegion { x: right_x + pad, y: row2_y, w: iw - 54.0, h: 20.0, action: NotchAction::TodoCycleTime });

        let daily_x = right_x + pad + iw - 48.0;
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

        let row3_y = box_y + box_h - 28.0;
        let act_w = (iw - 8.0) * 0.5;
        let can_hov = hit_hover(rt, right_x + pad, row3_y, act_w, 22.0);
        canvas.fill_rounded_rect(right_x + pad, row3_y, act_w, 22.0, 7.0, rgba(255, 255, 255, if can_hov { 0.14 } else { 0.08 }));
        canvas.draw_text("Cancel", right_x + pad, row3_y, act_w, 22.0, ThemeTokens::FONT_XS, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_secondary());
        hits.push(HitRegion { x: right_x + pad, y: row3_y, w: act_w, h: 22.0, action: NotchAction::TodoCancelAdd });

        let save_x = right_x + pad + act_w + 8.0;
        canvas.fill_rounded_rect(save_x, row3_y, act_w, 22.0, 7.0, ThemeTokens::accent_green());
        canvas.draw_text("Save", save_x, row3_y, act_w, 22.0, ThemeTokens::FONT_XS, FontWeight::Bold, TextAlign::Center, false, rgba(0, 0, 0, 1.0));
        hits.push(HitRegion { x: save_x, y: row3_y, w: act_w, h: 22.0, action: NotchAction::TodoAddQuick });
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
        let card_h = 38.0;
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
            hits.push(HitRegion { x: right_x + 6.0, y: ry, w: right_w - 34.0, h: card_h, action: NotchAction::TodoToggle(idx) });
            canvas.draw_fluent_icon(icons::CLOSE, right_x + right_w - 28.0, ry, 20.0, card_h, 9.0, ThemeTokens::accent_rose());
            hits.push(HitRegion { x: right_x + right_w - 30.0, y: ry, w: 24.0, h: card_h, action: NotchAction::TodoDelete(idx) });
        } else {
            hits.push(HitRegion { x: right_x + 6.0, y: ry, w: right_w - 12.0, h: card_h, action: NotchAction::TodoToggle(idx) });
        }
        ry += card_h + 6.0;
    }
}
