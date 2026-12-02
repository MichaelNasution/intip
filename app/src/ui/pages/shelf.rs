use crate::model::AppState;
use crate::platform::gfx::{rgba, D2dCanvas, FontWeight, TextAlign};
use crate::ui::icons;
use crate::ui::pages::{hit_hover, HitRegion, NotchAction, NotchRuntime};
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

    // Top-right 2-icon purple segmented toggle (Files | Clipboard) matching Nusa
    let tog_w = 56.0;
    let tog_h = 22.0;
    let tog_x = x + w - tog_w;
    let tog_y = y - 27.0;
    canvas.fill_rounded_rect(tog_x, tog_y, tog_w, tog_h, 11.0, rgba(255, 255, 255, 0.08));
    let active_bg = rgba(99, 102, 241, 0.85);
    if files_active {
        canvas.fill_rounded_rect(tog_x + 2.0, tog_y + 2.0, 26.0, 18.0, 9.0, active_bg);
    } else {
        canvas.fill_rounded_rect(tog_x + 28.0, tog_y + 2.0, 26.0, 18.0, 9.0, active_bg);
    }
    canvas.draw_fluent_icon(
        icons::TRAY_DROP,
        tog_x + 2.0,
        tog_y + 2.0,
        26.0,
        18.0,
        10.5,
        if files_active { rgba(255, 255, 255, 1.0) } else { ThemeTokens::text_secondary() },
    );
    hits.push(HitRegion { x: tog_x, y: tog_y, w: 28.0, h: tog_h, action: NotchAction::ShelfTabFiles });

    canvas.draw_fluent_icon(
        icons::CLIPBOARD,
        tog_x + 28.0,
        tog_y + 2.0,
        26.0,
        18.0,
        10.5,
        if !files_active { rgba(255, 255, 255, 1.0) } else { ThemeTokens::text_secondary() },
    );
    hits.push(HitRegion { x: tog_x + 28.0, y: tog_y, w: 28.0, h: tog_h, action: NotchAction::ShelfTabClipboard });

    let can_clear = if files_active {
        !state.shelf.is_empty()
    } else {
        state.clipboard_history.iter().any(|c| !c.is_pinned)
    };
    if can_clear {
        let cx = tog_x - 46.0;
        let hov = hit_hover(rt, cx, tog_y, 40.0, tog_h);
        canvas.fill_rounded_rect(cx, tog_y + 1.0, 40.0, 20.0, 7.0, rgba(255, 255, 255, if hov { 0.14 } else { 0.07 }));
        canvas.draw_text("Clear", cx, tog_y + 1.0, 40.0, 20.0, 9.5, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_secondary());
        hits.push(HitRegion {
            x: cx,
            y: tog_y,
            w: 40.0,
            h: tog_h,
            action: if files_active { NotchAction::ShelfClear } else { NotchAction::ClipClear },
        });
    }

    let by = y + 6.0;
    let body_h = (h - 12.0).max(82.0);
    if files_active {
        if state.shelf.is_empty() {
            canvas.fill_rounded_rect(x, by, w, body_h, 14.0, rgba(255, 255, 255, 0.025));
            canvas.draw_dashed_rounded_rect(x, by, w, body_h, 14.0, 1.1, rgba(255, 255, 255, 0.14));
            let mid_y = by + body_h * 0.5;
            canvas.draw_fluent_icon(icons::TRAY_DROP, x, mid_y - 26.0, w, 24.0, 19.0, ThemeTokens::text_primary());
            canvas.draw_text(
                "Drop files here",
                x,
                mid_y - 1.0,
                w,
                18.0,
                ThemeTokens::FONT_BASE - 0.5,
                FontWeight::Bold,
                TextAlign::Center,
                false,
                ThemeTokens::text_primary(),
            );
            canvas.draw_text(
                "Drag anything here to keep it handy",
                x,
                mid_y + 16.0,
                w,
                16.0,
                ThemeTokens::FONT_XS,
                FontWeight::Normal,
                TextAlign::Center,
                false,
                ThemeTokens::text_muted(),
            );
        } else {
            let mut ry = by;
            for (idx, item) in state.shelf.iter().take(3).enumerate() {
                let row_hov = hit_hover(rt, x, ry, w - 28.0, 28.0);
                let rm_hov = hit_hover(rt, x + w - 26.0, ry, 24.0, 28.0);
                canvas.fill_rounded_rect(x, ry, w, 28.0, ThemeTokens::RADIUS_SM + 2.0, rgba(255, 255, 255, if row_hov { 0.10 } else { 0.06 }));
                canvas.fill_rounded_rect(x + 8.0, ry + 6.5, 36.0, 15.0, 5.0, rgba(99, 102, 241, 0.25));
                canvas.draw_text(&item.ext_badge(), x + 8.0, ry + 6.5, 36.0, 15.0, 8.5, FontWeight::Bold, TextAlign::Center, false, ThemeTokens::text_primary());
                canvas.draw_text(&format!("{} ({})", item.file_name, item.size_label()), x + 50.0, ry, w - 78.0, 28.0, ThemeTokens::FONT_XS + 0.5, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_primary());
                hits.push(HitRegion { x, y: ry, w: w - 28.0, h: 28.0, action: NotchAction::ShelfDragOut(idx) });
                canvas.draw_fluent_icon(icons::CLOSE, x + w - 24.0, ry, 20.0, 28.0, 8.5, if rm_hov { ThemeTokens::accent_rose() } else { ThemeTokens::text_muted() });
                hits.push(HitRegion { x: x + w - 26.0, y: ry, w: 24.0, h: 28.0, action: NotchAction::ShelfRemove(idx) });
                ry += 32.0;
            }
            if state.shelf.len() > 3 {
                canvas.draw_text(&format!("+{} more", state.shelf.len() - 3), x, ry - 2.0, w - 4.0, 12.0, 9.0, FontWeight::Normal, TextAlign::Right, false, ThemeTokens::text_muted());
            }
        }
    } else if state.clipboard_history.is_empty() {
        let mid_y = by + body_h * 0.5;
        canvas.draw_text(
            "Copy some text",
            x,
            mid_y - 16.0,
            w,
            20.0,
            ThemeTokens::FONT_BASE,
            FontWeight::Bold,
            TextAlign::Center,
            false,
            ThemeTokens::text_primary(),
        );
        canvas.draw_text(
            "It will wait here, ready to paste again",
            x,
            mid_y + 4.0,
            w,
            16.0,
            ThemeTokens::FONT_XS + 0.5,
            FontWeight::Normal,
            TextAlign::Center,
            false,
            ThemeTokens::text_muted(),
        );
    } else {
        let mut ry = by;
        for (idx, entry) in state.clipboard_history.iter().take(3).enumerate() {
            let row_hov = hit_hover(rt, x, ry, w - 50.0, 28.0);
            let pin_hov = hit_hover(rt, x + w - 48.0, ry, 22.0, 28.0);
            let del_hov = hit_hover(rt, x + w - 26.0, ry, 24.0, 28.0);
            let bg = if entry.is_pinned {
                rgba(99, 102, 241, if row_hov { 0.24 } else { 0.16 })
            } else {
                rgba(255, 255, 255, if row_hov { 0.10 } else { 0.055 })
            };
            canvas.fill_rounded_rect(x, ry, w, 28.0, ThemeTokens::RADIUS_SM + 2.0, bg);
            canvas.draw_text(&entry.preview(), x + 10.0, ry, w - 58.0, 28.0, ThemeTokens::FONT_XS + 0.5, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_primary());
            hits.push(HitRegion { x, y: ry, w: w - 50.0, h: 28.0, action: NotchAction::ClipCopy(idx) });
            canvas.draw_fluent_icon(
                if entry.is_pinned { icons::PINNED } else { icons::PIN },
                x + w - 46.0,
                ry,
                20.0,
                28.0,
                9.0,
                if entry.is_pinned || pin_hov { rgba(129, 140, 248, 1.0) } else { ThemeTokens::text_secondary() },
            );
            hits.push(HitRegion { x: x + w - 48.0, y: ry, w: 22.0, h: 28.0, action: NotchAction::ClipPin(idx) });
            canvas.draw_fluent_icon(icons::CLOSE, x + w - 24.0, ry, 20.0, 28.0, 8.5, if del_hov { ThemeTokens::accent_rose() } else { ThemeTokens::text_muted() });
            hits.push(HitRegion { x: x + w - 26.0, y: ry, w: 24.0, h: 28.0, action: NotchAction::ClipDelete(idx) });
            ry += 32.0;
        }
        if state.clipboard_history.len() > 3 {
            canvas.draw_text(&format!("+{} more", state.clipboard_history.len() - 3), x, ry - 2.0, w - 4.0, 12.0, 9.0, FontWeight::Normal, TextAlign::Right, false, ThemeTokens::text_muted());
        }
    }
}
