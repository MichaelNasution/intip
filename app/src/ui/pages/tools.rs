use crate::platform::gfx::{rgba, D2dCanvas, FontWeight, TextAlign};
use crate::services;
use crate::ui::pages::{hit_hover, HitRegion, NotchAction, NotchRuntime};
use crate::ui::theme::ThemeTokens;

pub fn draw(canvas: &D2dCanvas<'_>, rt: &NotchRuntime, x: f32, y: f32, w: f32, h: f32, hits: &mut Vec<HitRegion>) {
    // Top controls row (inside 560x276 Ask Intip overlay): Ask | Summarize | Translate
    let mode = if rt.ask_translate_mode { 2 } else { rt.ask_mode.min(2) };
    canvas.fill_rounded_rect(x, y + 2.0, 192.0, 22.0, ThemeTokens::RADIUS_SM + 2.0, ThemeTokens::card_bg());
    canvas.draw_rounded_rect(x, y + 2.0, 192.0, 22.0, ThemeTokens::RADIUS_SM + 2.0, 1.0, ThemeTokens::card_border());

    for (m_idx, label, bx, bw) in [
        (0u8, "Ask", x + 2.0, 44.0),
        (1u8, "Summarize", x + 48.0, 74.0),
        (2u8, "Translate", x + 124.0, 66.0),
    ] {
        let active = mode == m_idx;
        let hov = hit_hover(rt, bx, y + 4.0, bw, 18.0);
        if active {
            canvas.fill_rounded_rect(bx, y + 4.0, bw, 18.0, ThemeTokens::RADIUS_SM, ThemeTokens::accent_blue_fill());
            canvas.draw_rounded_rect(bx, y + 4.0, bw, 18.0, ThemeTokens::RADIUS_SM, 1.0, ThemeTokens::accent_blue_border());
        } else if hov {
            canvas.fill_rounded_rect(bx, y + 4.0, bw, 18.0, ThemeTokens::RADIUS_SM, ThemeTokens::pill_bg());
        }
        canvas.draw_text(
            label,
            bx,
            y + 4.0,
            bw,
            18.0,
            ThemeTokens::FONT_XS,
            FontWeight::SemiBold,
            TextAlign::Center,
            false,
            if active { ThemeTokens::text_primary() } else { ThemeTokens::text_secondary() },
        );
        hits.push(HitRegion {
            x: bx,
            y: y + 4.0,
            w: bw,
            h: 18.0,
            action: NotchAction::AskSetMode(m_idx),
        });
    }

    let ocr_x = x + w - 98.0;
    let close_x = x + w - 48.0;
    let ocr_hov = hit_hover(rt, ocr_x, y + 2.0, 44.0, 22.0);
    canvas.fill_rounded_rect(ocr_x, y + 2.0, 44.0, 22.0, 7.5, if ocr_hov { ThemeTokens::pill_bg_active() } else { ThemeTokens::pill_bg() });
    canvas.draw_text("OCR", ocr_x, y + 2.0, 44.0, 22.0, ThemeTokens::FONT_XS, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_primary());
    hits.push(HitRegion { x: ocr_x, y: y + 2.0, w: 44.0, h: 22.0, action: NotchAction::LaunchOcr });

    let cls_hov = hit_hover(rt, close_x, y + 2.0, 48.0, 22.0);
    canvas.fill_rounded_rect(close_x, y + 2.0, 48.0, 22.0, 7.5, if cls_hov { ThemeTokens::pill_bg_active() } else { ThemeTokens::pill_bg() });
    canvas.draw_text("Close", close_x, y + 2.0, 48.0, 22.0, ThemeTokens::FONT_XS, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_secondary());
    hits.push(HitRegion { x: close_x, y: y + 2.0, w: 48.0, h: 22.0, action: NotchAction::ToggleExpand });

    match mode {
        1 => draw_summarize_overlay(canvas, rt, x, y, w, h, hits),
        2 => draw_translate_overlay(canvas, rt, x, y, w, h, hits),
        _ => draw_ask_overlay(canvas, rt, x, y, w, h, hits),
    }
}

fn draw_ask_overlay(
    canvas: &D2dCanvas<'_>,
    rt: &NotchRuntime,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) {
    let nc_x = x + w - 172.0;
    let nc_hov = hit_hover(rt, nc_x, y + 2.0, 68.0, 22.0);
    canvas.fill_rounded_rect(nc_x, y + 2.0, 68.0, 22.0, 7.5, rgba(255, 255, 255, if nc_hov { 0.14 } else { 0.07 }));
    canvas.draw_text("New chat", nc_x, y + 2.0, 68.0, 22.0, ThemeTokens::FONT_XS, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_secondary());
    hits.push(HitRegion { x: nc_x, y: y + 2.0, w: 68.0, h: 22.0, action: NotchAction::AskNewChat });

    // Input bar
    let iy = y + 30.0;
    let iw = w - 66.0;
    canvas.fill_rounded_rect(x, iy, iw, 28.0, 9.0, rgba(255, 255, 255, 0.07));
    let inp_border = if rt.tools_focused {
        ThemeTokens::accent_blue()
    } else if hit_hover(rt, x, iy, iw, 28.0) {
        rgba(255, 255, 255, 0.28)
    } else {
        rgba(255, 255, 255, 0.14)
    };
    canvas.draw_rounded_rect(x, iy, iw, 28.0, 9.0, 1.0, inp_border);
    let inp = if rt.tools_input.is_empty() {
        "Ask Intip anything"
    } else {
        rt.tools_input.as_str()
    };
    canvas.draw_text(
        inp,
        x + 10.0,
        iy,
        iw - 20.0,
        28.0,
        ThemeTokens::FONT_SM,
        FontWeight::Normal,
        TextAlign::Left,
        false,
        if rt.tools_input.is_empty() { ThemeTokens::text_muted() } else { ThemeTokens::text_primary() },
    );
    hits.push(HitRegion { x, y: iy, w: iw, h: 28.0, action: NotchAction::ToolsFocusInput });

    let go_x = x + iw + 6.0;
    let go_hov = hit_hover(rt, go_x, iy, 60.0, 28.0);
    canvas.fill_rounded_rect(go_x, iy, 60.0, 28.0, 9.0, if go_hov { rgba(255, 255, 255, 1.0) } else { ThemeTokens::cta_bg() });
    canvas.draw_text("Ask", go_x, iy, 60.0, 28.0, ThemeTokens::FONT_SM, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::cta_fg());
    hits.push(HitRegion { x: go_x, y: iy, w: 60.0, h: 28.0, action: NotchAction::AskSubmit });

    // Multi-turn response / instant math card
    let cy = iy + 34.0;
    let ch = (h - 84.0).max(86.0);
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

    if rt.ask_chat_history.is_empty() || rt.ask_loading {
        let body_txt = if rt.ask_loading {
            "Intip is thinking..."
        } else {
            rt.tools_result.as_str()
        };
        canvas.draw_text(body_txt, x + 12.0, cy + 10.0, w - 24.0, (ch - 36.0).max(40.0), ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, true, ThemeTokens::text_primary());
    } else {
        let mut ty = cy + 8.0;
        let max_ty = cy + ch - 28.0;
        let skip_n = rt.ask_chat_history.len().saturating_sub(3);
        for (role, msg) in rt.ask_chat_history.iter().skip(skip_n) {
            if ty + 16.0 > max_ty {
                break;
            }
            let is_user = role == "user";
            let prefix = if is_user { "You: " } else { "Intip: " };
            let line = format!("{prefix}{msg}");
            let h_est = if is_user { 18.0 } else { (max_ty - ty).max(24.0) };
            canvas.draw_text(
                &line,
                x + 12.0,
                ty,
                w - 24.0,
                h_est,
                if is_user { ThemeTokens::FONT_XS + 0.5 } else { ThemeTokens::FONT_SM },
                if is_user { FontWeight::Normal } else { FontWeight::SemiBold },
                TextAlign::Left,
                true,
                if is_user { ThemeTokens::text_secondary() } else { ThemeTokens::text_primary() },
            );
            ty += if is_user { 20.0 } else { 42.0 };
        }
    }

    let py = cy + ch - 25.0;
    let mut px = x + 10.0;
    for preset in ["10 km to mi", "15% of 240", "$100 ke IDR", "2^8"] {
        let pw = preset.len() as f32 * 5.8 + 14.0;
        let hov = hit_hover(rt, px, py, pw, 19.0);
        canvas.fill_rounded_rect(px, py, pw, 19.0, ThemeTokens::RADIUS_SM, rgba(255, 255, 255, if hov { 0.14 } else { 0.07 }));
        canvas.draw_text(preset, px, py, pw, 19.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Center, false, ThemeTokens::text_secondary());
        hits.push(HitRegion { x: px, y: py, w: pw, h: 19.0, action: NotchAction::ToolsPreset(preset.into()) });
        px += pw + 6.0;
    }

    let copy_hov = hit_hover(rt, x + w - 56.0, py, 46.0, 19.0);
    canvas.fill_rounded_rect(x + w - 56.0, py, 46.0, 19.0, ThemeTokens::RADIUS_SM, if copy_hov { rgba(255, 255, 255, 1.0) } else { ThemeTokens::cta_bg() });
    canvas.draw_text("Copy", x + w - 56.0, py, 46.0, 19.0, ThemeTokens::FONT_XS, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::cta_fg());
    hits.push(HitRegion { x: x + w - 56.0, y: py, w: 46.0, h: 19.0, action: NotchAction::ToolsCopyResult });

    canvas.draw_text(
        "Tab switch mode · Enter ask follow-up · Ctrl+Z undo · Esc close",
        x,
        y + h - 16.0,
        w,
        14.0,
        ThemeTokens::FONT_XS,
        FontWeight::Normal,
        TextAlign::Left,
        false,
        ThemeTokens::text_muted(),
    );
}

fn draw_summarize_overlay(
    canvas: &D2dCanvas<'_>,
    rt: &NotchRuntime,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) {
    let py = y + 30.0;
    let ph = (h - 50.0).max(110.0);
    let pw = (w - 10.0) * 0.5;

    // Left pane: source text input
    canvas.fill_rounded_rect(x, py, pw, ph, ThemeTokens::RADIUS_MD, rgba(255, 255, 255, 0.055));
    canvas.draw_rounded_rect(
        x,
        py,
        pw,
        ph,
        ThemeTokens::RADIUS_MD,
        1.0,
        if rt.tools_focused { ThemeTokens::accent_blue() } else { ThemeTokens::card_border() },
    );
    let inp = if rt.tools_input.is_empty() {
        "Paste or type text to summarize"
    } else {
        rt.tools_input.as_str()
    };
    canvas.draw_text(
        inp,
        x + 10.0,
        py + 10.0,
        pw - 20.0,
        ph - 40.0,
        ThemeTokens::FONT_SM,
        FontWeight::Normal,
        TextAlign::Left,
        true,
        if rt.tools_input.is_empty() { ThemeTokens::text_muted() } else { ThemeTokens::text_primary() },
    );
    hits.push(HitRegion { x, y: py, w: pw, h: ph - 28.0, action: NotchAction::ToolsFocusInput });

    let tr_y = py + ph - 25.0;
    let pst_hov = hit_hover(rt, x + 8.0, tr_y, 52.0, 20.0);
    canvas.fill_rounded_rect(x + 8.0, tr_y, 52.0, 20.0, ThemeTokens::RADIUS_SM, if pst_hov { ThemeTokens::pill_bg_active() } else { ThemeTokens::pill_bg() });
    canvas.draw_text("Paste", x + 8.0, tr_y, 52.0, 20.0, ThemeTokens::FONT_XS, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_primary());
    hits.push(HitRegion { x: x + 8.0, y: tr_y, w: 52.0, h: 20.0, action: NotchAction::ToolsPasteClipboard });

    let sum_x = x + pw - 86.0;
    let sum_hov = hit_hover(rt, sum_x, tr_y, 78.0, 20.0);
    canvas.fill_rounded_rect(sum_x, tr_y, 78.0, 20.0, ThemeTokens::RADIUS_SM, if sum_hov { rgba(255, 255, 255, 1.0) } else { ThemeTokens::cta_bg() });
    canvas.draw_text("Summarize", sum_x, tr_y, 78.0, 20.0, ThemeTokens::FONT_XS, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::cta_fg());
    hits.push(HitRegion { x: sum_x, y: tr_y, w: 78.0, h: 20.0, action: NotchAction::AskSummarize });

    // Right pane: concise summary result (offline extractive + optional Gemini)
    let rx = x + pw + 10.0;
    canvas.fill_rounded_rect(rx, py, pw, ph, ThemeTokens::RADIUS_MD, ThemeTokens::card_bg());
    canvas.draw_rounded_rect(
        rx,
        py,
        pw,
        ph,
        ThemeTokens::RADIUS_MD,
        1.0,
        if rt.ask_loading { ThemeTokens::accent_blue() } else { ThemeTokens::card_border() },
    );
    let out_txt = if rt.ask_loading {
        "Summarizing..."
    } else if rt.tools_input.trim().is_empty()
        || rt.tools_result.starts_with("Math, units")
        || rt.tools_result == "Translation"
    {
        "Summary"
    } else {
        rt.tools_result.as_str()
    };
    let is_placeholder = out_txt == "Summary";
    canvas.draw_text(
        out_txt,
        rx + 10.0,
        py + 10.0,
        pw - 20.0,
        ph - 40.0,
        ThemeTokens::FONT_SM,
        FontWeight::SemiBold,
        TextAlign::Left,
        true,
        if is_placeholder { ThemeTokens::text_muted() } else { ThemeTokens::text_primary() },
    );
    if !rt.translate_provider.is_empty() && !is_placeholder {
        canvas.draw_text(&rt.translate_provider, rx + 10.0, tr_y, pw - 74.0, 20.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_muted());
    }
    let cp_x = rx + pw - 56.0;
    let cp_hov = hit_hover(rt, cp_x, tr_y, 48.0, 20.0);
    canvas.fill_rounded_rect(cp_x, tr_y, 48.0, 20.0, ThemeTokens::RADIUS_SM, if cp_hov { ThemeTokens::pill_bg_active() } else { ThemeTokens::pill_bg() });
    canvas.draw_text("Copy", cp_x, tr_y, 48.0, 20.0, ThemeTokens::FONT_XS, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_primary());
    hits.push(HitRegion { x: cp_x, y: tr_y, w: 48.0, h: 20.0, action: NotchAction::ToolsCopyResult });

    canvas.draw_text(
        "Tab switch mode · Enter summarize · Ctrl+Z undo · Esc close",
        x,
        y + h - 16.0,
        w,
        14.0,
        ThemeTokens::FONT_XS,
        FontWeight::Normal,
        TextAlign::Left,
        false,
        ThemeTokens::text_muted(),
    );
}

fn draw_translate_overlay(
    canvas: &D2dCanvas<'_>,
    rt: &NotchRuntime,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) {
    // Source / Swap / Target selector strip next to header
    let src_x = x + 198.0;
    let src_w = 96.0;
    let src_hov = hit_hover(rt, src_x, y + 2.0, src_w, 22.0);
    let src_active = rt.translate_picker == Some(false);
    canvas.fill_rounded_rect(src_x, y + 2.0, src_w, 22.0, 7.5, rgba(255, 255, 255, if src_active { 0.22 } else if src_hov { 0.14 } else { 0.08 }));
    canvas.draw_text(services::language_name(&rt.translate_src), src_x + 6.0, y + 2.0, src_w - 12.0, 22.0, ThemeTokens::FONT_XS, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_primary());
    hits.push(HitRegion { x: src_x, y: y + 2.0, w: src_w, h: 22.0, action: NotchAction::TranslateOpenPicker(false) });

    let swp_x = src_x + src_w + 4.0;
    let swp_hov = hit_hover(rt, swp_x, y + 2.0, 24.0, 22.0);
    canvas.fill_rounded_rect(swp_x, y + 2.0, 24.0, 22.0, 7.5, rgba(255, 255, 255, if swp_hov { 0.16 } else { 0.07 }));
    canvas.draw_text("<->", swp_x, y + 2.0, 24.0, 22.0, ThemeTokens::FONT_XS, FontWeight::Bold, TextAlign::Center, false, ThemeTokens::text_secondary());
    hits.push(HitRegion { x: swp_x, y: y + 2.0, w: 24.0, h: 22.0, action: NotchAction::TranslateSwap });

    let dst_x = swp_x + 28.0;
    let dst_w = (x + w - 104.0 - dst_x).max(86.0);
    let dst_hov = hit_hover(rt, dst_x, y + 2.0, dst_w, 22.0);
    let dst_active = rt.translate_picker == Some(true);
    canvas.fill_rounded_rect(dst_x, y + 2.0, dst_w, 22.0, 7.5, rgba(255, 255, 255, if dst_active { 0.22 } else if dst_hov { 0.14 } else { 0.08 }));
    canvas.draw_text(services::language_name(&rt.translate_dst), dst_x + 6.0, y + 2.0, dst_w - 12.0, 22.0, ThemeTokens::FONT_XS, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_primary());
    hits.push(HitRegion { x: dst_x, y: y + 2.0, w: dst_w, h: 22.0, action: NotchAction::TranslateOpenPicker(true) });

    let py = y + 30.0;
    let ph = (h - 50.0).max(110.0);

    if let Some(picking_dst) = rt.translate_picker {
        canvas.fill_rounded_rect(x, py, w, ph, ThemeTokens::RADIUS_MD, ThemeTokens::card_bg());
        canvas.draw_rounded_rect(x, py, w, ph, ThemeTokens::RADIUS_MD, 1.0, ThemeTokens::accent_blue());
        let search_txt = if rt.translate_search.is_empty() { "Search languages" } else { rt.translate_search.as_str() };
        canvas.fill_rounded_rect(x + 8.0, py + 8.0, w - 16.0, 24.0, 7.0, rgba(255, 255, 255, 0.08));
        canvas.draw_text(
            search_txt,
            x + 16.0,
            py + 8.0,
            w - 32.0,
            24.0,
            ThemeTokens::FONT_XS,
            FontWeight::Normal,
            TextAlign::Left,
            false,
            if rt.translate_search.is_empty() { ThemeTokens::text_muted() } else { ThemeTokens::text_primary() },
        );

        let q = rt.translate_search.trim().to_lowercase();
        let mut choices: Vec<(&'static str, &'static str)> = Vec::new();
        if !picking_dst && ("detect language".contains(&q) || q.is_empty()) {
            choices.push(("auto", "Detect language"));
        }
        for &(code, name) in services::TRANSLATE_LANGUAGES {
            if q.is_empty() || name.to_lowercase().contains(&q) || code.contains(&q) {
                choices.push((code, name));
            }
        }
        let cols = 4usize;
        let cw = (w - 28.0) / cols as f32;
        for (i, (code, name)) in choices.into_iter().take(24).enumerate() {
            let r = i / cols;
            let c = i % cols;
            let cx = x + 10.0 + c as f32 * (cw + 2.0);
            let cy = py + 38.0 + r as f32 * 21.0;
            if cy + 20.0 > py + ph {
                break;
            }
            let selected = if picking_dst { rt.translate_dst == code } else { rt.translate_src == code };
            let hov = hit_hover(rt, cx, cy, cw - 2.0, 19.0);
            let bg = if selected { ThemeTokens::pill_bg_active() } else { rgba(255, 255, 255, if hov { 0.14 } else { 0.05 }) };
            canvas.fill_rounded_rect(cx, cy, cw - 2.0, 19.0, 6.0, bg);
            canvas.draw_text(name, cx + 6.0, cy, cw - 14.0, 19.0, ThemeTokens::FONT_XS, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
            hits.push(HitRegion { x: cx, y: cy, w: cw - 2.0, h: 19.0, action: NotchAction::TranslatePickLang(code.into()) });
        }
    } else {
        // Side-by-side Translator panes
        let pw = (w - 10.0) * 0.5;
        canvas.fill_rounded_rect(x, py, pw, ph, ThemeTokens::RADIUS_MD, rgba(255, 255, 255, 0.055));
        canvas.draw_rounded_rect(
            x,
            py,
            pw,
            ph,
            ThemeTokens::RADIUS_MD,
            1.0,
            if rt.tools_focused { ThemeTokens::accent_blue() } else { ThemeTokens::card_border() },
        );
        let inp = if rt.tools_input.is_empty() {
            "Type or paste text"
        } else {
            rt.tools_input.as_str()
        };
        canvas.draw_text(
            inp,
            x + 10.0,
            py + 10.0,
            pw - 20.0,
            ph - 40.0,
            ThemeTokens::FONT_SM,
            FontWeight::Normal,
            TextAlign::Left,
            true,
            if rt.tools_input.is_empty() { ThemeTokens::text_muted() } else { ThemeTokens::text_primary() },
        );
        hits.push(HitRegion { x, y: py, w: pw, h: ph - 28.0, action: NotchAction::ToolsFocusInput });

        let tr_x = x + pw - 74.0;
        let tr_y = py + ph - 25.0;
        let tr_hov = hit_hover(rt, tr_x, tr_y, 66.0, 20.0);
        canvas.fill_rounded_rect(tr_x, tr_y, 66.0, 20.0, 6.5, if tr_hov { rgba(255, 255, 255, 1.0) } else { ThemeTokens::cta_bg() });
        canvas.draw_text("Translate", tr_x, tr_y, 66.0, 20.0, ThemeTokens::FONT_XS, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::cta_fg());
        hits.push(HitRegion { x: tr_x, y: tr_y, w: 66.0, h: 20.0, action: NotchAction::ToolsTranslate });

        let rx = x + pw + 10.0;
        canvas.fill_rounded_rect(rx, py, pw, ph, ThemeTokens::RADIUS_MD, ThemeTokens::card_bg());
        canvas.draw_rounded_rect(
            rx,
            py,
            pw,
            ph,
            ThemeTokens::RADIUS_MD,
            1.0,
            if rt.ask_loading { ThemeTokens::accent_blue() } else { ThemeTokens::card_border() },
        );
        let out_txt = if rt.ask_loading {
            "Translating..."
        } else if rt.tools_input.trim().is_empty() || rt.tools_result.starts_with("Math, units") || rt.tools_result == "Summary" {
            "Translation"
        } else {
            rt.tools_result.as_str()
        };
        let is_placeholder = out_txt == "Translation";
        canvas.draw_text(
            out_txt,
            rx + 10.0,
            py + 10.0,
            pw - 20.0,
            ph - 40.0,
            ThemeTokens::FONT_SM,
            FontWeight::SemiBold,
            TextAlign::Left,
            true,
            if is_placeholder { ThemeTokens::text_muted() } else { ThemeTokens::text_primary() },
        );
        if !rt.translate_provider.is_empty() && !is_placeholder {
            canvas.draw_text(&rt.translate_provider, rx + 10.0, tr_y, pw - 74.0, 20.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_muted());
        }
        let cp_x = rx + pw - 56.0;
        let cp_hov = hit_hover(rt, cp_x, tr_y, 48.0, 20.0);
        canvas.fill_rounded_rect(cp_x, tr_y, 48.0, 20.0, 6.5, if cp_hov { ThemeTokens::pill_bg_active() } else { ThemeTokens::pill_bg() });
        canvas.draw_text("Copy", cp_x, tr_y, 48.0, 20.0, ThemeTokens::FONT_XS, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_primary());
        hits.push(HitRegion { x: cp_x, y: tr_y, w: 48.0, h: 20.0, action: NotchAction::ToolsCopyResult });
    }

    canvas.draw_text(
        "Tab switch mode · Enter translate · Shift+Enter new line · Ctrl+Z undo",
        x,
        y + h - 16.0,
        w,
        14.0,
        ThemeTokens::FONT_XS,
        FontWeight::Normal,
        TextAlign::Left,
        false,
        ThemeTokens::text_muted(),
    );
}
