use crate::model::AppState;
use crate::platform::gfx::{rgba, D2dCanvas, FontWeight, TextAlign};
use crate::ui::icons;
use crate::ui::pages::{HitRegion, NotchAction, NotchRuntime};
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
    let done = state.todos.iter().filter(|t| t.is_done).count();
    let total = state.todos.len();

    canvas.fill_rounded_rect(x, y + 2.0, w - 114.0, 24.0, 8.0, rgba(255, 255, 255, 0.07));
    canvas.draw_rounded_rect(x, y + 2.0, w - 114.0, 24.0, 8.0, 1.0, rgba(255, 255, 255, 0.12));
    let draft = if rt.todo_draft.is_empty() { "Type a task and press Enter..." } else { rt.todo_draft.as_str() };
    canvas.draw_text(
        draft,
        x + 10.0,
        y + 2.0,
        w - 130.0,
        24.0,
        ThemeTokens::FONT_XS + 0.5,
        FontWeight::Normal,
        TextAlign::Left,
        false,
        if rt.todo_draft.is_empty() { ThemeTokens::text_muted() } else { ThemeTokens::text_primary() },
    );

    canvas.draw_text(
        &format!("{done}/{total}"),
        x + w - 108.0,
        y + 2.0,
        46.0,
        24.0,
        ThemeTokens::FONT_XS,
        FontWeight::SemiBold,
        TextAlign::Center,
        false,
        ThemeTokens::text_muted(),
    );

    canvas.fill_rounded_rect(x + w - 56.0, y + 2.0, 56.0, 24.0, 8.0, ThemeTokens::cta_bg());
    canvas.draw_text("Add", x + w - 56.0, y + 2.0, 56.0, 24.0, ThemeTokens::FONT_XS + 0.5, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::cta_fg());
    hits.push(HitRegion { x: x + w - 56.0, y: y + 2.0, w: 56.0, h: 24.0, action: NotchAction::TodoAddQuick });

    let mut ry = y + 32.0;
    if state.todos.is_empty() {
        let body_h = (h - 36.0).max(58.0);
        canvas.fill_rounded_rect(x, ry, w, body_h, ThemeTokens::RADIUS_MD, ThemeTokens::card_bg());
        canvas.draw_rounded_rect(x, ry, w, body_h, ThemeTokens::RADIUS_MD, 1.0, ThemeTokens::card_border());
        canvas.draw_text("No tasks yet", x, ry + 16.0, w, 18.0, ThemeTokens::FONT_SM, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_primary());
        canvas.draw_text("Type above and press Enter to add", x, ry + 36.0, w, 16.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Center, false, ThemeTokens::text_muted());
        return;
    }

    for (idx, item) in state.todos.iter().take(3).enumerate() {
        canvas.fill_rounded_rect(x, ry, w, 24.0, ThemeTokens::RADIUS_SM, rgba(255, 255, 255, 0.05));
        let cbx = x + 12.0;
        let cby = ry + 12.0;
        if item.is_done {
            canvas.fill_circle(cbx, cby, 6.0, ThemeTokens::accent_green());
            canvas.draw_fluent_icon(icons::CHECK, cbx - 6.0, ry, 12.0, 24.0, 8.0, rgba(0, 0, 0, 1.0));
        } else {
            canvas.draw_arc_ring(cbx, cby, 5.5, 1.2, 1.0, rgba(255, 255, 255, 0.35), rgba(0, 0, 0, 0.0));
        }
        canvas.draw_text(
            &item.title,
            x + 26.0,
            ry,
            w - 54.0,
            24.0,
            ThemeTokens::FONT_SM,
            FontWeight::Normal,
            TextAlign::Left,
            false,
            if item.is_done { ThemeTokens::text_muted() } else { ThemeTokens::text_primary() },
        );
        hits.push(HitRegion { x, y: ry, w: w - 26.0, h: 24.0, action: NotchAction::TodoToggle(idx) });
        canvas.draw_fluent_icon(icons::CLOSE, x + w - 22.0, ry, 18.0, 24.0, 8.5, ThemeTokens::text_muted());
        hits.push(HitRegion { x: x + w - 24.0, y: ry, w: 22.0, h: 24.0, action: NotchAction::TodoDelete(idx) });
        ry += 27.0;
    }
}
