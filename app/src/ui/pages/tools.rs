use crate::platform::gfx::{rgba, D2dCanvas, FontWeight, TextAlign};
use crate::ui::pages::{hit_hover, HitRegion, NotchAction, NotchRuntime};
use crate::ui::theme::ThemeTokens;

pub fn draw(canvas: &D2dCanvas<'_>, rt: &NotchRuntime, x: f32, y: f32, w: f32, h: f32, hits: &mut Vec<HitRegion>) {
    canvas.fill_rounded_rect(x, y + 2.0, w - 122.0, 26.0, 8.0, rgba(255, 255, 255, 0.07));
    let inp_border = if rt.tools_focused {
        ThemeTokens::accent_blue()
    } else if hit_hover(rt, x, y + 2.0, w - 122.0, 26.0) {
        rgba(255, 255, 255, 0.28)
    } else {
        rgba(255, 255, 255, 0.14)
    };
    canvas.draw_rounded_rect(x, y + 2.0, w - 122.0, 26.0, 8.0, 1.0, inp_border);
    let inp = if rt.tools_input.is_empty() {
        "Math, $100 to IDR, 10 km to mi, or ask Gemini..."
    } else {
        rt.tools_input.as_str()
    };
    canvas.draw_text(
        inp,
        x + 10.0,
        y + 2.0,
        w - 140.0,
        26.0,
        ThemeTokens::FONT_SM,
        FontWeight::Normal,
        TextAlign::Left,
        false,
        if rt.tools_input.is_empty() { ThemeTokens::text_muted() } else { ThemeTokens::text_primary() },
    );
    hits.push(HitRegion { x, y: y + 2.0, w: w - 122.0, h: 26.0, action: NotchAction::ToolsFocusInput });

    let tr_hov = hit_hover(rt, x + w - 116.0, y + 2.0, 66.0, 26.0);
    canvas.fill_rounded_rect(x + w - 116.0, y + 2.0, 66.0, 26.0, 8.0, if tr_hov { ThemeTokens::pill_bg_active() } else { ThemeTokens::pill_bg() });
    canvas.draw_text("Translate", x + w - 116.0, y + 2.0, 66.0, 26.0, ThemeTokens::FONT_XS, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_primary());
    hits.push(HitRegion { x: x + w - 116.0, y: y + 2.0, w: 66.0, h: 26.0, action: NotchAction::ToolsTranslate });

    let ocr_hov = hit_hover(rt, x + w - 46.0, y + 2.0, 46.0, 26.0);
    canvas.fill_rounded_rect(x + w - 46.0, y + 2.0, 46.0, 26.0, 8.0, if ocr_hov { ThemeTokens::pill_bg_active() } else { ThemeTokens::pill_bg() });
    canvas.draw_text("OCR", x + w - 46.0, y + 2.0, 46.0, 26.0, ThemeTokens::FONT_XS, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_primary());
    hits.push(HitRegion { x: x + w - 46.0, y: y + 2.0, w: 46.0, h: 26.0, action: NotchAction::LaunchOcr });

    let cy = y + 34.0;
    let ch = (h - 40.0).max(58.0);
    canvas.fill_rounded_rect(x, cy, w, ch, ThemeTokens::RADIUS_MD, ThemeTokens::card_bg());
    canvas.draw_rounded_rect(
        x,
        cy,
        w,
        ch,
        ThemeTokens::RADIUS_MD,
        1.0,
        if rt.ask_loading { ThemeTokens::accent_blue() } else { ThemeTokens::card_border() },
    );
    canvas.draw_text(&rt.tools_result, x + 12.0, cy + 8.0, w - 24.0, 26.0, ThemeTokens::FONT_BASE + 1.0, FontWeight::SemiBold, TextAlign::Left, true, ThemeTokens::text_primary());

    let py = cy + ch - 24.0;
    let mut px = x + 10.0;
    for preset in ["10 km to mi", "(1250*0.15)+48", "$100 to IDR"] {
        let pw = preset.len() as f32 * 5.6 + 14.0;
        let hov = hit_hover(rt, px, py, pw, 19.0);
        canvas.fill_rounded_rect(px, py, pw, 19.0, ThemeTokens::RADIUS_SM, rgba(255, 255, 255, if hov { 0.14 } else { 0.07 }));
        canvas.draw_text(preset, px, py, pw, 19.0, 9.5, FontWeight::Normal, TextAlign::Center, false, ThemeTokens::text_secondary());
        hits.push(HitRegion { x: px, y: py, w: pw, h: 19.0, action: NotchAction::ToolsPreset(preset.into()) });
        px += pw + 6.0;
    }

    let copy_hov = hit_hover(rt, x + w - 56.0, py, 46.0, 19.0);
    canvas.fill_rounded_rect(x + w - 56.0, py, 46.0, 19.0, ThemeTokens::RADIUS_SM, if copy_hov { rgba(255, 255, 255, 1.0) } else { ThemeTokens::cta_bg() });
    canvas.draw_text("Copy", x + w - 56.0, py, 46.0, 19.0, 9.5, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::cta_fg());
    hits.push(HitRegion { x: x + w - 56.0, y: py, w: 46.0, h: 19.0, action: NotchAction::ToolsCopyResult });
}
