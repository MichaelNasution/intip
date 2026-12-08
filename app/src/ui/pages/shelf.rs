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

    // Top-right 2-icon segmented toggle (Files | Clipboard) using ThemeTokens blue interaction role
    let tog_w = 56.0;
    let tog_h = 22.0;
    let tog_x = x + w - tog_w;
    let tog_y = y - 28.0;
    canvas.fill_rounded_rect(tog_x, tog_y, tog_w, tog_h, ThemeTokens::RADIUS_MD, ThemeTokens::pill_bg());
    canvas.draw_rounded_rect(tog_x, tog_y, tog_w, tog_h, ThemeTokens::RADIUS_MD, 1.0, ThemeTokens::card_border());
    let active_x = if files_active { tog_x + 2.0 } else { tog_x + 28.0 };
    canvas.fill_rounded_rect(active_x, tog_y + 2.0, 26.0, tog_h - 4.0, ThemeTokens::RADIUS_SM, ThemeTokens::accent_blue_fill());
    canvas.draw_rounded_rect(active_x, tog_y + 2.0, 26.0, tog_h - 4.0, ThemeTokens::RADIUS_SM, 1.0, ThemeTokens::accent_blue_border());
    canvas.draw_fluent_icon(
        icons::TRAY_DROP,
        tog_x + 2.0,
        tog_y,
        26.0,
        tog_h,
        11.0,
        if files_active { ThemeTokens::text_primary() } else { ThemeTokens::text_secondary() },
    );
    hits.push(HitRegion { x: tog_x, y: tog_y, w: 28.0, h: tog_h, action: NotchAction::ShelfTabFiles });

    canvas.draw_fluent_icon(
        icons::CLIPBOARD,
        tog_x + 28.0,
        tog_y,
        26.0,
        tog_h,
        11.0,
        if !files_active { ThemeTokens::text_primary() } else { ThemeTokens::text_secondary() },
    );
    hits.push(HitRegion { x: tog_x + 28.0, y: tog_y, w: 28.0, h: tog_h, action: NotchAction::ShelfTabClipboard });

    let can_clear = if files_active {
        !state.shelf.is_empty()
    } else {
        state.clipboard_history.iter().any(|c| !c.is_pinned)
    };
    if can_clear {
        let cx = x + 42.0;
        let cw = 36.0;
        let hov = hit_hover(rt, cx, tog_y, cw, tog_h);
        canvas.fill_rounded_rect(
            cx,
            tog_y,
            cw,
            tog_h,
            ThemeTokens::RADIUS_SM,
            if hov { ThemeTokens::pill_bg_active() } else { ThemeTokens::pill_bg() },
        );
        canvas.draw_rounded_rect(cx, tog_y, cw, tog_h, ThemeTokens::RADIUS_SM, 1.0, ThemeTokens::card_border());
        canvas.draw_text(
            "Clear",
            cx,
            tog_y,
            cw,
            tog_h,
            ThemeTokens::FONT_XS,
            FontWeight::SemiBold,
            TextAlign::Center,
            false,
            if hov { ThemeTokens::text_primary() } else { ThemeTokens::text_secondary() },
        );
        hits.push(HitRegion {
            x: cx,
            y: tog_y,
            w: cw,
            h: tog_h,
            action: if files_active { NotchAction::ShelfClear } else { NotchAction::ClipClear },
        });
    }

    let count = if files_active { state.shelf.len() } else { state.clipboard_history.len() };
    let last_page = count.saturating_sub(1) / 3;
    let page = rt.shelf_page.min(last_page);
    if last_page > 0 {
        let cx = x + if can_clear { 82.0 } else { 42.0 };
        for (slot, label, target) in [(0, icons::CHEVRON_LEFT, page.saturating_sub(1)), (1, icons::CHEVRON_RIGHT, (page + 1).min(last_page))] {
            let bx = cx + slot as f32 * 22.0;
            canvas.draw_fluent_icon(label, bx, tog_y, 20.0, tog_h, 10.0, if target == page { ThemeTokens::text_muted() } else { ThemeTokens::text_primary() });
            if target != page {
                hits.push(HitRegion { x: bx, y: tog_y, w: 20.0, h: tog_h, action: NotchAction::ShelfPage(target) });
            }
        }
    }
    let by = y + 6.0;
    let body_h = (h - 12.0).max(82.0);
    if files_active {
        if rt.shelf_drag_over {
            canvas.fill_rounded_rect(x, by, w, body_h, ThemeTokens::RADIUS_LG, ThemeTokens::accent_blue_soft());
            canvas.draw_dashed_rounded_rect(x, by, w, body_h, ThemeTokens::RADIUS_LG, 1.5, ThemeTokens::accent_blue());
            let mid_y = by + body_h * 0.5;
            canvas.draw_fluent_icon(icons::TRAY_DROP, x, mid_y - 24.0, w, 24.0, 20.0, ThemeTokens::accent_blue());
            canvas.draw_text(
                "Release to add",
                x,
                mid_y + 2.0,
                w,
                18.0,
                ThemeTokens::FONT_BASE,
                FontWeight::Bold,
                TextAlign::Center,
                false,
                ThemeTokens::text_primary(),
            );
            return;
        }
        if state.shelf.is_empty() {
            canvas.fill_rounded_rect(x, by, w, body_h, ThemeTokens::RADIUS_LG, ThemeTokens::card_bg());
            canvas.draw_dashed_rounded_rect(x, by, w, body_h, ThemeTokens::RADIUS_LG, 1.1, ThemeTokens::card_border());
            let mid_y = by + body_h * 0.5;
            canvas.draw_fluent_icon(icons::TRAY_DROP, x, mid_y - 26.0, w, 24.0, 19.0, ThemeTokens::text_primary());
            canvas.draw_text(
                "Drop files here",
                x,
                mid_y - 1.0,
                w,
                18.0,
                ThemeTokens::FONT_BASE,
                FontWeight::Bold,
                TextAlign::Center,
                false,
                ThemeTokens::text_primary(),
            );
            canvas.draw_text(
                "Drag out anytime · click a file to open",
                x,
                mid_y + 17.0,
                w,
                16.0,
                ThemeTokens::FONT_SM,
                FontWeight::Normal,
                TextAlign::Center,
                false,
                ThemeTokens::text_muted(),
            );
        } else {
            let mut ry = by;
            for (idx, item) in state.shelf.iter().enumerate().skip(page * 3).take(3) {
                let row_hov = hit_hover(rt, x, ry, w - 28.0, 28.0);
                let rm_hov = hit_hover(rt, x + w - 26.0, ry, 24.0, 28.0);
                canvas.fill_rounded_rect(
                    x,
                    ry,
                    w,
                    28.0,
                    ThemeTokens::RADIUS_MD,
                    if row_hov { ThemeTokens::pill_bg() } else { ThemeTokens::card_bg() },
                );
                canvas.fill_rounded_rect(x + 8.0, ry + 6.0, 38.0, 16.0, ThemeTokens::RADIUS_SM, ThemeTokens::accent_blue_soft());
                canvas.draw_text(
                    &item.ext_badge(),
                    x + 8.0,
                    ry + 6.0,
                    38.0,
                    16.0,
                    ThemeTokens::FONT_XS,
                    FontWeight::Bold,
                    TextAlign::Center,
                    false,
                    ThemeTokens::text_primary(),
                );
                canvas.draw_text(
                    &format!("{} ({})", item.file_name, item.size_label()),
                    x + 52.0,
                    ry,
                    w - 80.0,
                    28.0,
                    ThemeTokens::FONT_SM,
                    FontWeight::Normal,
                    TextAlign::Left,
                    false,
                    ThemeTokens::text_primary(),
                );
                hits.push(HitRegion { x, y: ry, w: w - 28.0, h: 28.0, action: NotchAction::ShelfDragOut(idx) });
                canvas.draw_fluent_icon(icons::CLOSE, x + w - 24.0, ry, 20.0, 28.0, 9.0, if rm_hov { ThemeTokens::accent_rose() } else { ThemeTokens::text_muted() });
                hits.push(HitRegion { x: x + w - 26.0, y: ry, w: 24.0, h: 28.0, action: NotchAction::ShelfRemove(idx) });
                ry += 32.0;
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
            ThemeTokens::FONT_SM,
            FontWeight::Normal,
            TextAlign::Center,
            false,
            ThemeTokens::text_muted(),
        );
    } else {
        let mut ry = by;
        for (idx, entry) in state.clipboard_history.iter().enumerate().skip(page * 3).take(3) {
            let row_hov = hit_hover(rt, x, ry, w - 52.0, 28.0);
            let pin_hov = hit_hover(rt, x + w - 50.0, ry, 24.0, 28.0);
            let del_hov = hit_hover(rt, x + w - 24.0, ry, 24.0, 28.0);
            let bg = if entry.is_pinned {
                if row_hov { rgba(96, 165, 250, 0.24) } else { ThemeTokens::accent_blue_soft() }
            } else if row_hov {
                ThemeTokens::pill_bg()
            } else {
                ThemeTokens::card_bg()
            };
            canvas.fill_rounded_rect(x, ry, w, 28.0, ThemeTokens::RADIUS_MD, bg);
            if entry.is_pinned {
                canvas.fill_rounded_rect(x + 2.0, ry + 5.0, 2.5, 18.0, 1.5, ThemeTokens::accent_blue());
            }
            canvas.draw_text(
                &entry.preview(),
                x + 10.0,
                ry,
                w - 64.0,
                28.0,
                ThemeTokens::FONT_SM,
                FontWeight::Normal,
                TextAlign::Left,
                false,
                ThemeTokens::text_primary(),
            );
            hits.push(HitRegion { x, y: ry, w: w - 52.0, h: 28.0, action: NotchAction::ClipCopy(idx) });
            canvas.draw_fluent_icon(
                if entry.is_pinned { icons::PINNED } else { icons::PIN },
                x + w - 48.0,
                ry,
                20.0,
                28.0,
                9.5,
                if entry.is_pinned || pin_hov { ThemeTokens::accent_blue() } else { ThemeTokens::text_secondary() },
            );
            hits.push(HitRegion { x: x + w - 50.0, y: ry, w: 24.0, h: 28.0, action: NotchAction::ClipPin(idx) });
            canvas.draw_fluent_icon(icons::CLOSE, x + w - 22.0, ry, 20.0, 28.0, 9.0, if del_hov { ThemeTokens::accent_rose() } else { ThemeTokens::text_muted() });
            hits.push(HitRegion { x: x + w - 24.0, y: ry, w: 24.0, h: 28.0, action: NotchAction::ClipDelete(idx) });
            ry += 32.0;
        }
    }
}
