use crate::model::AppState;
use crate::platform::gfx::{rgba, D2dCanvas, FontWeight, TextAlign};
use crate::ui::pages::{HitRegion, NotchAction, NotchRuntime};
use crate::ui::theme::ThemeTokens;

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
    canvas.fill_rounded_rect(x, y + 2.0, w - 62.0, 24.0, 8.0, rgba(255, 255, 255, 0.07));
    canvas.draw_rounded_rect(x, y + 2.0, w - 62.0, 24.0, 8.0, 1.0, rgba(255, 255, 255, 0.12));
    let draft = if rt.todo_draft.is_empty() { "Type a task and press Enter…" } else { rt.todo_draft.as_str() };
    canvas.draw_text(draft, x + 10.0, y + 2.0, w - 80.0, 24.0, 10.5, FontWeight::Normal, TextAlign::Left, false, if rt.todo_draft.is_empty() { ThemeTokens::text_muted() } else { ThemeTokens::text_primary() });

    canvas.fill_rounded_rect(x + w - 56.0, y + 2.0, 56.0, 24.0, 8.0, ThemeTokens::cta_bg());
    canvas.draw_text("Add", x + w - 56.0, y + 2.0, 56.0, 24.0, 10.5, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::cta_fg());
    hits.push(HitRegion { x: x + w - 56.0, y: y + 2.0, w: 56.0, h: 24.0, action: NotchAction::TodoAddQuick });

    let mut ry = y + 32.0;
    for (idx, item) in state.todos.iter().take(3).enumerate() {
        canvas.fill_rounded_rect(x, ry, w, 23.0, 7.0, rgba(255, 255, 255, 0.05));
        let cbx = x + 12.0;
        let cby = ry + 11.5;
        if item.is_done {
            canvas.fill_circle(cbx, cby, 6.0, ThemeTokens::accent_green());
        } else {
            canvas.draw_arc_ring(cbx, cby, 5.5, 1.2, 1.0, rgba(255, 255, 255, 0.30), rgba(0, 0, 0, 0.0));
        }
        canvas.draw_text(&item.title, x + 26.0, ry, w - 54.0, 23.0, 11.0, FontWeight::Normal, TextAlign::Left, false, if item.is_done { ThemeTokens::text_muted() } else { ThemeTokens::text_primary() });
        hits.push(HitRegion { x, y: ry, w: w - 26.0, h: 23.0, action: NotchAction::TodoToggle(idx) });
        canvas.draw_text_font("Segoe Fluent Icons", "\u{E711}", x + w - 22.0, ry, 18.0, 23.0, 8.5, FontWeight::Normal, TextAlign::Center, false, ThemeTokens::text_muted());
        hits.push(HitRegion { x: x + w - 24.0, y: ry, w: 22.0, h: 23.0, action: NotchAction::TodoDelete(idx) });
        ry += 26.0;
    }
}
