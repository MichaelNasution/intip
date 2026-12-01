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
    let files_active = !rt.shelf_tab_clipboard;
    canvas.fill_rounded_rect(
        x,
        y + 2.0,
        56.0,
        22.0,
        8.0,
        if files_active { ThemeTokens::pill_bg_active() } else { rgba(255, 255, 255, 0.05) },
    );
    canvas.draw_text(
        "Files",
        x,
        y + 2.0,
        56.0,
        22.0,
        ThemeTokens::FONT_XS + 0.5,
        FontWeight::SemiBold,
        TextAlign::Center,
        false,
        if files_active { ThemeTokens::text_primary() } else { ThemeTokens::text_secondary() },
    );
    hits.push(HitRegion { x, y: y + 2.0, w: 56.0, h: 22.0, action: NotchAction::ShelfTabFiles });

    canvas.fill_rounded_rect(
        x + 62.0,
        y + 2.0,
        74.0,
        22.0,
        8.0,
        if !files_active { ThemeTokens::pill_bg_active() } else { rgba(255, 255, 255, 0.05) },
    );
    canvas.draw_text(
        "Clipboard",
        x + 62.0,
        y + 2.0,
        74.0,
        22.0,
        ThemeTokens::FONT_XS + 0.5,
        FontWeight::SemiBold,
        TextAlign::Center,
        false,
        if !files_active { ThemeTokens::text_primary() } else { ThemeTokens::text_secondary() },
    );
    hits.push(HitRegion { x: x + 62.0, y: y + 2.0, w: 74.0, h: 22.0, action: NotchAction::ShelfTabClipboard });

    canvas.fill_rounded_rect(x + w - 48.0, y + 2.0, 48.0, 22.0, 8.0, rgba(255, 255, 255, 0.06));
    canvas.draw_text("Clear", x + w - 48.0, y + 2.0, 48.0, 22.0, ThemeTokens::FONT_XS, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_secondary());
    hits.push(HitRegion {
        x: x + w - 48.0,
        y: y + 2.0,
        w: 48.0,
        h: 22.0,
        action: if files_active { NotchAction::ShelfClear } else { NotchAction::ClipClear },
    });

    let by = y + 30.0;
    let body_h = (h - 34.0).max(60.0);
    if files_active {
        if state.shelf.is_empty() {
            canvas.fill_rounded_rect(x, by, w, body_h, ThemeTokens::RADIUS_MD, ThemeTokens::card_bg());
            canvas.draw_rounded_rect(x, by, w, body_h, ThemeTokens::RADIUS_MD, 1.0, ThemeTokens::card_border());
            canvas.draw_fluent_icon(icons::SHELF, x, by + 10.0, w, 20.0, 16.0, ThemeTokens::text_secondary());
            canvas.draw_text("Drop files here", x, by + 32.0, w, 18.0, ThemeTokens::FONT_SM, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_primary());
            canvas.draw_text("Drag back out anytime", x, by + 50.0, w, 16.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Center, false, ThemeTokens::text_muted());
        } else {
            let mut ry = by;
            for (idx, item) in state.shelf.iter().take(3).enumerate() {
                canvas.fill_rounded_rect(x, ry, w, 24.0, ThemeTokens::RADIUS_SM, rgba(255, 255, 255, 0.06));
                canvas.fill_rounded_rect(x + 6.0, ry + 4.5, 34.0, 15.0, 5.0, rgba(255, 255, 255, 0.12));
                canvas.draw_text(&item.ext_badge(), x + 6.0, ry + 4.5, 34.0, 15.0, 8.5, FontWeight::Bold, TextAlign::Center, false, ThemeTokens::text_primary());
                canvas.draw_text(&format!("{} ({})", item.file_name, item.size_label()), x + 46.0, ry, w - 74.0, 24.0, ThemeTokens::FONT_XS + 0.5, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_primary());
                hits.push(HitRegion { x, y: ry, w: w - 26.0, h: 24.0, action: NotchAction::ShelfDragOut(idx) });
                canvas.draw_fluent_icon(icons::CLOSE, x + w - 22.0, ry, 18.0, 24.0, 8.5, ThemeTokens::text_muted());
                hits.push(HitRegion { x: x + w - 24.0, y: ry, w: 22.0, h: 24.0, action: NotchAction::ShelfRemove(idx) });
                ry += 27.0;
            }
        }
    } else if state.clipboard_history.is_empty() {
        canvas.fill_rounded_rect(x, by, w, body_h, ThemeTokens::RADIUS_MD, ThemeTokens::card_bg());
        canvas.draw_rounded_rect(x, by, w, body_h, ThemeTokens::RADIUS_MD, 1.0, ThemeTokens::card_border());
        canvas.draw_fluent_icon(icons::COPY, x, by + 10.0, w, 20.0, 16.0, ThemeTokens::text_secondary());
        canvas.draw_text("Clipboard history is empty", x, by + 32.0, w, 18.0, ThemeTokens::FONT_SM, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_primary());
        canvas.draw_text("Copied text appears here", x, by + 50.0, w, 16.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Center, false, ThemeTokens::text_muted());
    } else {
        let mut ry = by;
        for (idx, entry) in state.clipboard_history.iter().take(3).enumerate() {
            let bg = if entry.is_pinned { rgba(52, 211, 153, 0.12) } else { rgba(255, 255, 255, 0.05) };
            canvas.fill_rounded_rect(x, ry, w, 24.0, ThemeTokens::RADIUS_SM, bg);
            canvas.draw_text(&entry.preview(), x + 9.0, ry, w - 54.0, 24.0, ThemeTokens::FONT_XS + 0.5, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_primary());
            hits.push(HitRegion { x, y: ry, w: w - 48.0, h: 24.0, action: NotchAction::ClipCopy(idx) });
            canvas.draw_fluent_icon(
                if entry.is_pinned { icons::PINNED } else { icons::PIN },
                x + w - 44.0,
                ry,
                18.0,
                24.0,
                9.0,
                if entry.is_pinned { ThemeTokens::accent_green() } else { ThemeTokens::text_secondary() },
            );
            hits.push(HitRegion { x: x + w - 46.0, y: ry, w: 20.0, h: 24.0, action: NotchAction::ClipPin(idx) });
            canvas.draw_fluent_icon(icons::CLOSE, x + w - 22.0, ry, 18.0, 24.0, 8.5, ThemeTokens::text_muted());
            hits.push(HitRegion { x: x + w - 24.0, y: ry, w: 22.0, h: 24.0, action: NotchAction::ClipDelete(idx) });
            ry += 27.0;
        }
    }
}
