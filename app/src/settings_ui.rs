use crate::model::{page_meta, AppState, ALL_PAGES, WIDGET_CHOICES};
use crate::platform::gfx::{rgba, D2dCanvas, FontWeight, GfxDevice, TextAlign, WindowSwapSurface};
use crate::platform::window::{enumerate_monitors, selected_monitor};
use crate::services::{self, PRAYER_CITIES, PRAYER_METHODS, WORLD_CITIES};
use crate::ui::icons;
use crate::ui::pages::draw_mascot;
use crate::ui::theme::ThemeTokens;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;

#[derive(Debug, Clone)]
pub enum SettingsAction {
    CloseSettings,
    SelectTab(usize),
    SetSize(String),
    ToggleMinimal,
    ToggleDateTime,
    ToggleAutoHideFs,
    ToggleReminderSounds,
    ToggleStartWithWindows,
    SetStatusRing(String),
    CycleMascot,
    CycleDisplay,
    SetStyle(String),
    ToggleFrostedGlass,
    AdjGlassTint(i32),
    SetTrigger(String),
    TogglePageIcons,
    SetAnimSpeed(String),
    ToggleMotionBlur,
    ToggleShowLyrics,
    SetLyricsOffset(f32),
    ToggleShowNotifications,
    ToggleMsgPreview,
    ToggleTodayPage,
    ToggleWidgetsPage,
    SetWidgetSlot(bool),
    SelectWidget(String),
    CycleWorldCity1,
    CycleWorldCity2,
    PasteGeminiKey,
    ClearGeminiKey,
    OpenAskInNotch,
    PageMoveUp(usize),
    PageMoveDown(usize),
    PageToggle(String),
    ToggleTodoNotifyStart,
    ToggleTodoNotifyEnd,
    SetTodoSnooze(u32),
    SetWeekMonday(bool),
    SetCalendarDefaultWeek(bool),
    PasteIcalUrl,
    AdjPomoWork(i32),
    AdjPomoShort(i32),
    AdjPomoLong(i32),
    ToggleWaterReminder,
    SetWaterGoal(f32),
    AdjWaterCup(i32),
    AdjWaterFromHour(i32),
    AdjWaterUntilHour(i32),
    ResetWaterToday,
    TogglePrayerPage,
    SetAutoLocation(bool),
    CyclePrayerCity,
    CyclePrayerMethod,
    TogglePrayerAlert,
    TogglePrayerEarly,
    TogglePrayerPauseMedia,
    ToggleEmptyShelf,
    AdjClipLimit(i32),
    ToggleRememberClip,
    LaunchOcr,
    ToggleHudVolume,
    ToggleHudBrightness,
    ToggleCapsHud,
    ToggleHudInputLang,
    TogglePopupBattery,
    TogglePopupWifi,
    TogglePopupBluetooth,
    QuitApp,
}

#[derive(Debug, Clone)]
pub struct SettingsHit {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub action: SettingsAction,
}

impl SettingsHit {
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
}

struct SidebarTab {
    glyph: &'static str,
    label: &'static str,
    badge_bg: (u8, u8, u8),
}

// 15 sidebar categories matching Nusa (100% free, no PRO badges)
const SIDEBAR_TABS: &[SidebarTab] = &[
    SidebarTab { glyph: icons::SETTINGS, label: "General", badge_bg: (142, 142, 147) },
    SidebarTab { glyph: "\u{E7F4}", label: "Display", badge_bg: (94, 92, 230) },
    SidebarTab { glyph: "\u{E80A}", label: "Pages", badge_bg: (10, 132, 255) },
    SidebarTab { glyph: "\u{E790}", label: "Appearance", badge_bg: (72, 72, 78) },
    SidebarTab { glyph: icons::MUSIC, label: "Music and lyrics", badge_bg: (255, 45, 85) },
    SidebarTab { glyph: "\u{EA8F}", label: "Notifications", badge_bg: (255, 59, 48) },
    SidebarTab { glyph: icons::WIDGETS, label: "Widgets", badge_bg: (0, 122, 255) },
    SidebarTab { glyph: "\u{E8F2}", label: "Ask Intip", badge_bg: (139, 92, 246) },
    SidebarTab { glyph: icons::CHECK, label: "To-do", badge_bg: (52, 199, 89) },
    SidebarTab { glyph: icons::POMODORO, label: "Pomodoro", badge_bg: (175, 82, 222) },
    SidebarTab { glyph: icons::WATER, label: "Water", badge_bg: (10, 132, 255) },
    SidebarTab { glyph: icons::PRAYER, label: "Prayer", badge_bg: (48, 209, 88) },
    SidebarTab { glyph: icons::SHELF, label: "Shelf", badge_bg: (255, 159, 10) },
    SidebarTab { glyph: "\u{E7F5}", label: "HUD & popups", badge_bg: (56, 189, 248) },
    SidebarTab { glyph: "\u{E946}", label: "About", badge_bg: (99, 99, 102) },
];

pub fn render_settings_window(
    surf: &WindowSwapSurface,
    gfx: &GfxDevice,
    state: &AppState,
    active_tab: usize,
    scroll_y: f32,
    widget_slot_right: bool,
    focused_hit_idx: Option<usize>,
    hovered_hit_idx: Option<usize>,
    win_w: f32,
    win_h: f32,
) -> (Vec<SettingsHit>, f32) {
    let res = surf.draw_and_present(gfx, ThemeTokens::settings_bg(), |canvas| {
        draw_settings_canvas(
            canvas,
            state,
            active_tab,
            scroll_y,
            widget_slot_right,
            focused_hit_idx,
            hovered_hit_idx,
            win_w,
            win_h,
        )
    });
    res.unwrap_or_else(|_| (Vec::new(), 0.0))
}

pub fn draw_settings_canvas(
    canvas: &D2dCanvas<'_>,
    state: &AppState,
    active_tab: usize,
    scroll_y: f32,
    widget_slot_right: bool,
    focused_hit_idx: Option<usize>,
    hovered_hit_idx: Option<usize>,
    win_w: f32,
    win_h: f32,
) -> (Vec<SettingsHit>, f32) {
    let mut hits = Vec::new();
    let side_w = 196.0;

    // Sidebar (#161618) + subtle hairline border
    canvas.fill_rounded_rect(0.0, 0.0, side_w, win_h, 0.0, ThemeTokens::settings_sidebar_bg());
    canvas.draw_line(side_w, 0.0, side_w, win_h, 1.0, rgba(255, 255, 255, 0.07));
    canvas.draw_rounded_rect(0.5, 0.5, win_w - 1.0, win_h - 1.0, 10.0, 1.0, rgba(255, 255, 255, 0.09));

    // Top-left macOS-style red close dot (#FF5F56) with crisp '×' hover affordance
    canvas.fill_circle(19.0, 18.0, 6.0, rgba(255, 95, 86, 1.0));
    if hovered_hit_idx == Some(0) {
        canvas.draw_fluent_icon(icons::CLOSE, 13.0, 12.0, 12.0, 12.0, 6.5, rgba(40, 0, 0, 0.92));
    }
    hits.push(SettingsHit {
        x: 9.0,
        y: 8.0,
        w: 20.0,
        h: 20.0,
        action: SettingsAction::CloseSettings,
    });

    let mut ny = 42.0;
    for (idx, tab) in SIDEBAR_TABS.iter().enumerate() {
        let is_about = idx == 14;
        let row_y = if is_about {
            canvas.draw_line(14.0, win_h - 52.0, side_w - 14.0, win_h - 52.0, 1.0, rgba(255, 255, 255, 0.07));
            win_h - 42.0
        } else {
            ny
        };
        let active = idx == active_tab;
        let hovered = hovered_hit_idx == Some(hits.len());
        if active || hovered {
            canvas.fill_rounded_rect(
                10.0,
                row_y,
                side_w - 20.0,
                30.0,
                7.0,
                rgba(255, 255, 255, if active { 0.11 } else { 0.055 }),
            );
        }
        let (r, g, b) = tab.badge_bg;
        canvas.fill_rounded_rect(18.0, row_y + 4.5, 21.0, 21.0, 5.0, rgba(r, g, b, 0.95));
        canvas.draw_fluent_icon(tab.glyph, 18.0, row_y + 4.5, 21.0, 21.0, 11.0, rgba(255, 255, 255, 1.0));
        canvas.draw_text(
            tab.label,
            47.0,
            row_y,
            side_w - 58.0,
            30.0,
            ThemeTokens::FONT_SM + 0.5,
            if active { FontWeight::SemiBold } else { FontWeight::Normal },
            TextAlign::Left,
            false,
            if active { ThemeTokens::text_primary() } else { ThemeTokens::text_secondary() },
        );
        hits.push(SettingsHit {
            x: 10.0,
            y: row_y,
            w: side_w - 20.0,
            h: 30.0,
            action: SettingsAction::SelectTab(idx),
        });
        if !is_about {
            ny += 33.0;
        }
    }

    let cx = side_w + 26.0;
    let cw = (win_w - side_w - 52.0).max(320.0);
    let title = SIDEBAR_TABS.get(active_tab).map(|t| t.label).unwrap_or("General");

    if active_tab != 14 {
        canvas.draw_text(
            title,
            cx,
            24.0,
            cw,
            28.0,
            20.0,
            FontWeight::Bold,
            TextAlign::Left,
            false,
            ThemeTokens::text_primary(),
        );
    }

    let clip_top = if active_tab == 14 { 20.0 } else { 62.0 };
    let clip_h = (win_h - clip_top - 14.0).max(200.0);
    let mut total_h = 0.0_f32;

    canvas.with_rect_clip(side_w + 1.0, clip_top, win_w - side_w - 2.0, clip_h, || {
        let mut content_hits = Vec::new();
        let start_y = clip_top - scroll_y;
        let end_y = draw_tab_content(
            canvas,
            state,
            active_tab,
            widget_slot_right,
            cx,
            start_y,
            cw,
            &mut content_hits,
        );
        total_h = (end_y - start_y).max(0.0);
        for h in content_hits {
            if h.y + h.h >= clip_top && h.y <= clip_top + clip_h {
                hits.push(h);
            }
        }
    });

    if let Some(hi) = hovered_hit_idx {
        if hi >= 16 {
            if let Some(h) = hits.get(hi) {
                canvas.fill_rounded_rect(h.x, h.y, h.w, h.h, 7.0, rgba(255, 255, 255, 0.05));
            }
        }
    }

    if let Some(fi) = focused_hit_idx {
        if let Some(h) = hits.get(fi) {
            canvas.draw_rounded_rect(h.x - 1.5, h.y - 1.5, h.w + 3.0, h.h + 3.0, 8.0, 2.0, ThemeTokens::accent_blue());
        }
    }

    let max_scroll = (total_h - clip_h).max(0.0);
    (hits, max_scroll)
}

fn draw_tab_content(
    canvas: &D2dCanvas<'_>,
    state: &AppState,
    tab: usize,
    widget_slot_right: bool,
    x: f32,
    mut y: f32,
    w: f32,
    hits: &mut Vec<SettingsHit>,
) -> f32 {
    let s = &state.settings;
    match tab {
        0 => {
            y = draw_group_label(canvas, x, y, "Startup");
            y = draw_group_bg(canvas, x, y, w, &[48.0], |ry, _| {
                draw_toggle_inner(canvas, x, ry, w, 48.0, "Start with Windows", "", s.start_with_windows, SettingsAction::ToggleStartWithWindows, hits);
            });
            y += 14.0;

            y = draw_group_label(canvas, x, y, "Notch");
            y = draw_group_bg(canvas, x, y, w, &[94.0, 54.0, 54.0, 54.0], |ry, idx| match idx {
                0 => {
                    canvas.draw_text("Size", x + 14.0, ry + 10.0, w - 28.0, 18.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    canvas.draw_text("Applies live without restarting", x + 14.0, ry + 28.0, w - 28.0, 15.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_muted());
                    draw_segmented_track(
                        canvas,
                        x + 14.0,
                        ry + 52.0,
                        w - 28.0,
                        28.0,
                        &[("Auto", "Auto"), ("100%", "100%"), ("115%", "115%"), ("130%", "130%"), ("150%", "150%")],
                        &s.size_scale,
                        |tag| SettingsAction::SetSize(tag.into()),
                        hits,
                    );
                }
                1 => draw_toggle_inner(canvas, x, ry, w, 54.0, "Minimal notch", "A smaller pill when nothing is playing", s.minimal_notch, SettingsAction::ToggleMinimal, hits),
                2 => draw_cycle_inner(canvas, x, ry, w, 54.0, "Intip mascot", "A little friend that lives in the notch", &s.mascot_type, SettingsAction::CycleMascot, hits),
                _ => draw_toggle_inner(canvas, x, ry, w, 54.0, "Date & time", "The clock and date beside the status ring", s.show_date_time, SettingsAction::ToggleDateTime, hits),
            });
            y += 14.0;

            y = draw_group_label(canvas, x, y, "Sounds");
            y = draw_group_bg(canvas, x, y, w, &[54.0], |ry, _| {
                draw_toggle_inner(canvas, x, ry, w, 54.0, "Reminder sounds", "Chimes for Pomodoro, To-do and Water", s.reminder_sounds, SettingsAction::ToggleReminderSounds, hits);
            });
            y += 14.0;

            y = draw_group_label(canvas, x, y, "Full screen");
            y = draw_group_bg(canvas, x, y, w, &[54.0], |ry, _| {
                draw_toggle_inner(canvas, x, ry, w, 54.0, "Hide in full screen", "Games, videos and slides that fill the screen", s.auto_hide_fullscreen, SettingsAction::ToggleAutoHideFs, hits);
            });
            y
        }
        1 => {
            y = draw_group_label(canvas, x, y, "Ring next to the clock");
            let cw = (w - 24.0) / 4.0;
            let card_h = 112.0;
            for (i, (tag, label, sub, col)) in [
                ("Water", "Water", "Today's hydration", ThemeTokens::accent_blue()),
                ("Tasks", "Tasks", "Today's to-do", ThemeTokens::accent_green()),
                ("Battery", "Battery", "Battery level", ThemeTokens::accent_green()),
                ("None", "Off", "No ring", ThemeTokens::text_muted()),
            ]
            .iter()
            .enumerate()
            {
                let cx = x + i as f32 * (cw + 8.0);
                let act = s.status_ring_mode == *tag;
                canvas.fill_rounded_rect(cx, y, cw, card_h, 10.0, rgba(255, 255, 255, 0.045));
                canvas.draw_rounded_rect(
                    cx,
                    y,
                    cw,
                    card_h,
                    10.0,
                    if act { 1.6 } else { 1.0 },
                    if act { rgba(10, 132, 255, 1.0) } else { rgba(255, 255, 255, 0.08) },
                );
                canvas.fill_rounded_rect(cx + 8.0, y + 10.0, cw - 16.0, 26.0, 10.0, rgba(0, 0, 0, 0.85));
                if *tag != "None" {
                    canvas.draw_arc_ring(cx + 22.0, y + 23.0, 5.5, 1.8, 0.65, *col, rgba(255, 255, 255, 0.16));
                }
                canvas.draw_text("10:08", cx + 30.0, y + 10.0, cw - 46.0, 26.0, ThemeTokens::FONT_XS, FontWeight::Bold, TextAlign::Right, false, ThemeTokens::text_primary());
                canvas.draw_text(label, cx + 10.0, y + 54.0, cw - 20.0, 18.0, ThemeTokens::FONT_SM, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                canvas.draw_text(sub, cx + 10.0, y + 74.0, cw - 20.0, 24.0, 9.5, FontWeight::Normal, TextAlign::Left, true, ThemeTokens::text_muted());
                hits.push(SettingsHit { x: cx, y, w: cw, h: card_h, action: SettingsAction::SetStatusRing((*tag).into()) });
            }
            y += card_h + 18.0;

            y = draw_group_label(canvas, x, y, "Notch screen");
            let mon = selected_monitor(s.selected_display_index);
            let mons = enumerate_monitors();
            let disp_idx = (s.selected_display_index % mons.len().max(1)) + 1;
            let disp_lbl = format!("Display {disp_idx}");
            let disp_sub = format!("{}x{} · {} Hz", mon.width(), mon.height(), mon.refresh_hz);
            y = draw_group_bg(canvas, x, y, w, &[134.0], |ry, _| {
                canvas.draw_text("Display", x + 14.0, ry + 10.0, w - 28.0, 18.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                canvas.draw_text("Click to cycle which screen shows the notch", x + 14.0, ry + 28.0, w - 28.0, 15.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_muted());
                let mx = x + w * 0.5 - 82.0;
                let my = ry + 50.0;
                canvas.fill_rounded_rect(mx, my, 164.0, 72.0, 8.0, rgba(38, 86, 58, 0.36));
                canvas.draw_rounded_rect(mx, my, 164.0, 72.0, 8.0, 1.5, ThemeTokens::accent_green());
                canvas.draw_text(&disp_lbl, mx, my + 16.0, 164.0, 18.0, ThemeTokens::FONT_BASE, FontWeight::Bold, TextAlign::Center, false, ThemeTokens::text_primary());
                canvas.draw_text(&disp_sub, mx, my + 38.0, 164.0, 16.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Center, false, ThemeTokens::text_secondary());
                hits.push(SettingsHit { x: mx, y: my, w: 164.0, h: 72.0, action: SettingsAction::CycleDisplay });
            });
            y
        }
        2 => {
            canvas.draw_text("Choose which pages appear in your notch and reorder them.", x, y - 6.0, w, 18.0, ThemeTokens::FONT_XS + 0.5, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_muted());
            y += 18.0;
            y = draw_group_label(canvas, x, y, "In your notch");
            let enabled = &s.enabled_pages;
            let row_heights = vec![44.0; enabled.len()];
            y = draw_group_bg(canvas, x, y, w, &row_heights, |ry, idx| {
                let id = &enabled[idx];
                let meta = page_meta(id);
                if idx > 0 {
                    canvas.fill_rounded_rect(x + 12.0, ry + 11.0, 20.0, 22.0, 5.0, rgba(255, 255, 255, 0.06));
                    canvas.draw_fluent_icon("\u{E74A}", x + 12.0, ry + 11.0, 20.0, 22.0, 9.5, ThemeTokens::text_secondary());
                    hits.push(SettingsHit { x: x + 12.0, y: ry + 11.0, w: 20.0, h: 22.0, action: SettingsAction::PageMoveUp(idx) });
                }
                if idx + 1 < enabled.len() {
                    canvas.fill_rounded_rect(x + 36.0, ry + 11.0, 20.0, 22.0, 5.0, rgba(255, 255, 255, 0.06));
                    canvas.draw_fluent_icon("\u{E74B}", x + 36.0, ry + 11.0, 20.0, 22.0, 9.5, ThemeTokens::text_secondary());
                    hits.push(SettingsHit { x: x + 36.0, y: ry + 11.0, w: 20.0, h: 22.0, action: SettingsAction::PageMoveDown(idx) });
                }
                canvas.fill_rounded_rect(x + 64.0, ry + 11.0, 22.0, 22.0, 5.0, rgba(255, 255, 255, 0.08));
                canvas.draw_fluent_icon(icons::page_icon_glyph(id), x + 64.0, ry + 11.0, 22.0, 22.0, 11.0, icons::page_accent_color(id));
                canvas.draw_text(meta.title, x + 94.0, ry, w - 160.0, 44.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                draw_toggle_pill(canvas, x + w - 50.0, ry + 12.0, true);
                if enabled.len() > 1 {
                    hits.push(SettingsHit { x: x + w - 56.0, y: ry, w: 50.0, h: 44.0, action: SettingsAction::PageToggle(id.clone()) });
                }
            });
            y += 14.0;

            let hidden: Vec<_> = ALL_PAGES.iter().filter(|m| !enabled.iter().any(|e| e.eq_ignore_ascii_case(m.id))).collect();
            if !hidden.is_empty() {
                y = draw_group_label(canvas, x, y, "Hidden");
                let h_heights = vec![44.0; hidden.len()];
                y = draw_group_bg(canvas, x, y, w, &h_heights, |ry, idx| {
                    let meta = hidden[idx];
                    canvas.fill_rounded_rect(x + 14.0, ry + 11.0, 22.0, 22.0, 5.0, rgba(255, 255, 255, 0.06));
                    canvas.draw_fluent_icon(icons::page_icon_glyph(meta.id), x + 14.0, ry + 11.0, 22.0, 22.0, 11.0, icons::page_accent_color(meta.id));
                    canvas.draw_text(meta.title, x + 44.0, ry, w - 110.0, 44.0, ThemeTokens::FONT_SM + 0.5, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_secondary());
                    draw_toggle_pill(canvas, x + w - 50.0, ry + 12.0, false);
                    hits.push(SettingsHit { x: x + w - 56.0, y: ry, w: 50.0, h: 44.0, action: SettingsAction::PageToggle(meta.id.into()) });
                });
            }
            y
        }
        3 => {
            y = draw_group_label(canvas, x, y, "Notch style");
            y = draw_group_bg(canvas, x, y, w, &[142.0, 54.0, 48.0], |ry, idx| match idx {
                0 => {
                    let cw = (w - 32.0) * 0.5;
                    draw_style_preview_card(canvas, x + 10.0, ry + 10.0, cw, 122.0, "Classic", "Joined to the top edge", s.notch_style == "Classic", true);
                    hits.push(SettingsHit { x: x + 10.0, y: ry + 10.0, w: cw, h: 122.0, action: SettingsAction::SetStyle("Classic".into()) });
                    draw_style_preview_card(canvas, x + 22.0 + cw, ry + 10.0, cw, 122.0, "Floating", "Floats just below the top edge", s.notch_style == "Floating", false);
                    hits.push(SettingsHit { x: x + 22.0 + cw, y: ry + 10.0, w: cw, h: 122.0, action: SettingsAction::SetStyle("Floating".into()) });
                }
                1 => draw_toggle_inner(canvas, x, ry, w, 54.0, "Glass", "Frosted glass behind the open notch", s.frosted_glass, SettingsAction::ToggleFrostedGlass, hits),
                _ => {
                    canvas.draw_text("Glass tint", x + 14.0, ry, w - 160.0, 48.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    draw_inline_stepper(canvas, x + w - 134.0, ry + 11.0, &format!("{}%", s.glass_tint), SettingsAction::AdjGlassTint(-10), SettingsAction::AdjGlassTint(10), hits);
                }
            });
            y += 14.0;

            y = draw_group_label(canvas, x, y, "Notch");
            y = draw_group_bg(canvas, x, y, w, &[48.0, 54.0], |ry, idx| match idx {
                0 => {
                    canvas.draw_text("Open the notch", x + 14.0, ry, w - 170.0, 48.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    draw_segmented_track(canvas, x + w - 136.0, ry + 11.0, 122.0, 26.0, &[("Hover", "Hover"), ("Click", "Click")], &s.open_trigger, |t| SettingsAction::SetTrigger(t.into()), hits);
                }
                _ => draw_toggle_inner(canvas, x, ry, w, 54.0, "Page icons", "Show page icons when you hover the page dots", s.show_page_icons_on_hover, SettingsAction::TogglePageIcons, hits),
            });
            y += 14.0;

            y = draw_group_label(canvas, x, y, "Motion");
            y = draw_group_bg(canvas, x, y, w, &[48.0, 54.0], |ry, idx| match idx {
                0 => {
                    canvas.draw_text("Animation speed", x + 14.0, ry, w - 170.0, 48.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    draw_segmented_track(canvas, x + w - 136.0, ry + 11.0, 122.0, 26.0, &[("Normal", "Normal"), ("Fast", "Fast")], &s.animation_speed, |t| SettingsAction::SetAnimSpeed(t.into()), hits);
                }
                _ => draw_toggle_inner(canvas, x, ry, w, 54.0, "Motion blur", "Content sharpens as the notch opens", s.motion_blur, SettingsAction::ToggleMotionBlur, hits),
            });
            y
        }
        4 => {
            y = draw_group_label(canvas, x, y, "Lyrics");
            let off_tag = if s.lyrics_lead_sec < 0.1 { "0" } else if s.lyrics_lead_sec < 0.45 { "0.3" } else if s.lyrics_lead_sec < 0.8 { "0.6" } else { "1" };
            y = draw_group_bg(canvas, x, y, w, &[54.0, 92.0], |ry, idx| match idx {
                0 => draw_toggle_inner(canvas, x, ry, w, 54.0, "Show lyrics", "Shows lyrics in a community-contributed lyrics database", s.show_lyrics, SettingsAction::ToggleShowLyrics, hits),
                _ => {
                    canvas.draw_text("Show lyrics earlier", x + 14.0, ry + 10.0, w - 28.0, 18.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    canvas.draw_text("Useful if lyrics feel slightly behind the music", x + 14.0, ry + 28.0, w - 28.0, 15.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_muted());
                    draw_segmented_track(
                        canvas,
                        x + 14.0,
                        ry + 50.0,
                        w - 28.0,
                        28.0,
                        &[("0", "Off"), ("0.3", "0.3 s"), ("0.6", "0.6 s"), ("1", "1 s")],
                        off_tag,
                        |t| SettingsAction::SetLyricsOffset(t.parse().unwrap_or(0.0)),
                        hits,
                    );
                }
            });
            y
        }
        5 => {
            y = draw_group_label(canvas, x, y, "In the notch");
            y = draw_group_bg(canvas, x, y, w, &[54.0, 54.0], |ry, idx| match idx {
                0 => draw_toggle_inner(canvas, x, ry, w, 54.0, "Show notifications", "Try Windows notification listener when allowed", s.show_notifications, SettingsAction::ToggleShowNotifications, hits),
                _ => draw_toggle_inner(canvas, x, ry, w, 54.0, "Show message preview", "When off, notifications only show the app name", s.show_message_preview, SettingsAction::ToggleMsgPreview, hits),
            });
            y += 14.0;

            let today_on = s.enabled_pages.iter().any(|p| p.eq_ignore_ascii_case("Today"));
            y = draw_group_label(canvas, x, y, "Today page");
            y = draw_group_bg(canvas, x, y, w, &[104.0, 54.0], |ry, idx| match idx {
                0 => {
                    let px = x + w * 0.5 - 116.0;
                    canvas.fill_rounded_rect(px, ry + 11.0, 232.0, 82.0, 14.0, rgba(0, 0, 0, 0.88));
                    canvas.draw_rounded_rect(px, ry + 11.0, 232.0, 82.0, 14.0, 1.0, rgba(255, 255, 255, 0.10));
                    canvas.draw_text("Good morning", px + 14.0, ry + 24.0, 96.0, 18.0, ThemeTokens::FONT_SM + 0.5, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::text_primary());
                    canvas.draw_text("Today overview", px + 14.0, ry + 42.0, 96.0, 14.0, 9.5, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_muted());
                    let dot_x = px + 14.0;
                    canvas.fill_circle(dot_x + 3.0, ry + 66.0, 3.0, ThemeTokens::accent_green());
                    canvas.draw_text("Active", dot_x + 10.0, ry + 59.0, 72.0, 14.0, 9.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::accent_green());

                    let cx2 = px + 116.0;
                    canvas.fill_rounded_rect(cx2, ry + 22.0, 102.0, 58.0, 9.0, rgba(255, 255, 255, 0.06));
                    canvas.draw_rounded_rect(cx2, ry + 22.0, 102.0, 58.0, 9.0, 1.0, rgba(255, 255, 255, 0.08));
                    canvas.draw_text("PROGRESS", cx2 + 9.0, ry + 27.0, 84.0, 12.0, 8.0, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::text_muted());
                    let rem = state.todos.iter().filter(|t| !t.is_done).count();
                    canvas.draw_text(&format!("{rem} tasks left"), cx2 + 9.0, ry + 41.0, 84.0, 14.0, 10.0, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    canvas.draw_text(&format!("{}m focused", state.focus_minutes_today), cx2 + 9.0, ry + 57.0, 84.0, 14.0, 9.0, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::accent_blue());
                }
                _ => draw_toggle_inner(canvas, x, ry, w, 54.0, "Show Today page", "Shows notifications and events this week", today_on, SettingsAction::ToggleTodayPage, hits),
            });
            y
        }
        6 => {
            let wid_on = s.enabled_pages.iter().any(|p| p.eq_ignore_ascii_case("Widgets"));
            y = draw_group_label(canvas, x, y, "Widgets page");
            y = draw_group_bg(canvas, x, y, w, &[54.0], |ry, _| {
                draw_toggle_inner(canvas, x, ry, w, 54.0, "Show Widgets page", "A page for two customisable widgets", wid_on, SettingsAction::ToggleWidgetsPage, hits);
            });
            y += 14.0;

            y = draw_group_label(canvas, x, y, "Choose widgets");
            let slot_tag = if widget_slot_right { "Right" } else { "Left" };
            draw_segmented_track(canvas, x, y, 132.0, 28.0, &[("Left", "Left"), ("Right", "Right")], slot_tag, |t| SettingsAction::SetWidgetSlot(t == "Right"), hits);
            y += 38.0;

            let active_choice = if widget_slot_right { &s.right_widget } else { &s.left_widget };
            let cw = (w - 24.0) / 4.0;
            for (i, choice) in WIDGET_CHOICES.iter().enumerate() {
                let col = i % 4;
                let row = i / 4;
                let cx = x + col as f32 * (cw + 8.0);
                let cy = y + row as f32 * 78.0;
                let act = active_choice == *choice;
                canvas.fill_rounded_rect(cx, cy, cw, 70.0, 9.0, rgba(255, 255, 255, 0.045));
                canvas.draw_rounded_rect(cx, cy, cw, 70.0, 9.0, if act { 1.6 } else { 1.0 }, if act { rgba(10, 132, 255, 1.0) } else { rgba(255, 255, 255, 0.08) });
                let (wglyph, wcol) = match *choice {
                    "Weather" => (icons::WEATHER_CLOUD, ThemeTokens::accent_blue()),
                    "Focus today" => (icons::POMODORO, ThemeTokens::accent_rose()),
                    "Next prayer" => (icons::PRAYER, ThemeTokens::accent_green()),
                    "This week" => (icons::TODO, ThemeTokens::accent_green()),
                    "World clock" => (icons::GLOBE, ThemeTokens::accent_blue()),
                    "Moon" => (icons::PRAYER, ThemeTokens::accent_amber()),
                    "Countdown" => (icons::CALENDAR, ThemeTokens::accent_blue()),
                    _ => (icons::LIGHTNING, ThemeTokens::accent_green()),
                };
                canvas.draw_fluent_icon(wglyph, cx, cy + 12.0, cw, 24.0, 16.0, if act { rgba(255, 255, 255, 1.0) } else { wcol });
                canvas.draw_text(choice, cx + 8.0, cy + 40.0, cw - 16.0, 20.0, ThemeTokens::FONT_XS + 0.5, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_primary());
                hits.push(SettingsHit { x: cx, y: cy, w: cw, h: 70.0, action: SettingsAction::SelectWidget((*choice).into()) });
            }
            y += 164.0;

            y = draw_group_label(canvas, x, y, "Options");
            y = draw_group_bg(canvas, x, y, w, &[48.0, 48.0], |ry, idx| match idx {
                0 => draw_cycle_inner(canvas, x, ry, w, 48.0, "World clock, first city", "", &s.world_clock_city1, SettingsAction::CycleWorldCity1, hits),
                _ => draw_cycle_inner(canvas, x, ry, w, 48.0, "World clock, second city", "", &s.world_clock_city2, SettingsAction::CycleWorldCity2, hits),
            });
            y
        }
        7 => {
            y = draw_group_label(canvas, x, y, "Built-in & Gemini");
            let has_key = !s.gemini_api_key.trim().is_empty();
            let key_sub = if has_key {
                let tail: String = s.gemini_api_key.chars().rev().take(6).collect::<String>().chars().rev().collect();
                format!("Key configured (••••{tail}), ready for free-form Q&A")
            } else {
                "Optional: paste a Gemini API key from aistudio.google.com".into()
            };
            y = draw_group_bg(canvas, x, y, w, &[58.0, 48.0], |ry, idx| match idx {
                0 => {
                    canvas.draw_text("Gemini API key", x + 14.0, ry + 10.0, w - 160.0, 18.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    canvas.draw_text(&key_sub, x + 14.0, ry + 29.0, w - 160.0, 16.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_muted());
                    draw_action_pill(canvas, x + w - 102.0, ry + 15.0, 88.0, 26.0, "Paste key", rgba(10, 132, 255, 0.9), ThemeTokens::text_primary());
                    hits.push(SettingsHit { x: x + w - 102.0, y: ry + 15.0, w: 88.0, h: 26.0, action: SettingsAction::PasteGeminiKey });
                }
                _ => {
                    canvas.draw_text("Quick Tools (Math, FX, Units, Translate)", x + 14.0, ry, w - 140.0, 48.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    draw_action_pill(canvas, x + w - 110.0, ry + 11.0, 96.0, 26.0, "Open Ask", rgba(255, 255, 255, 0.10), ThemeTokens::text_primary());
                    hits.push(SettingsHit { x: x + w - 110.0, y: ry + 11.0, w: 96.0, h: 26.0, action: SettingsAction::OpenAskInNotch });
                }
            });
            y += 14.0;
            y = draw_group_label(canvas, x, y, "Shortcuts & Privacy");
            y = draw_group_bg(canvas, x, y, w, &[48.0, 48.0], |ry, idx| match idx {
                0 => {
                    canvas.draw_text("Shortcut", x + 14.0, ry, w - 160.0, 48.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    canvas.draw_text("Ctrl + Alt + Space", x + w - 150.0, ry, 136.0, 48.0, ThemeTokens::FONT_SM, FontWeight::Normal, TextAlign::Right, false, ThemeTokens::text_muted());
                }
                _ => {
                    canvas.draw_text("Privacy", x + 14.0, ry + 8.0, w - 28.0, 16.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    canvas.draw_text("Math and unit conversions run 100% locally on your PC", x + 14.0, ry + 26.0, w - 28.0, 15.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_muted());
                }
            });
            if has_key {
                y += 10.0;
                draw_action_pill(canvas, x, y, 128.0, 28.0, "Clear Gemini key", rgba(255, 255, 255, 0.08), ThemeTokens::accent_rose());
                hits.push(SettingsHit { x, y, w: 128.0, h: 28.0, action: SettingsAction::ClearGeminiKey });
                y += 32.0;
            }
            y
        }
        8 => {
            y = draw_group_label(canvas, x, y, "Reminders");
            let snz = match s.todo_snooze_min {
                5 => "5",
                15 => "15",
                _ => "10",
            };
            y = draw_group_bg(canvas, x, y, w, &[48.0, 48.0, 48.0], |ry, idx| match idx {
                0 => draw_toggle_inner(canvas, x, ry, w, 48.0, "When a task starts", "", s.todo_notify_start, SettingsAction::ToggleTodoNotifyStart, hits),
                1 => draw_toggle_inner(canvas, x, ry, w, 48.0, "When time is up", "", s.todo_notify_end, SettingsAction::ToggleTodoNotifyEnd, hits),
                _ => {
                    canvas.draw_text("Snooze for", x + 14.0, ry, w - 200.0, 48.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    draw_segmented_track(canvas, x + w - 186.0, ry + 11.0, 172.0, 26.0, &[("5", "5 min"), ("10", "10 min"), ("15", "15 min")], snz, |t| SettingsAction::SetTodoSnooze(t.parse().unwrap_or(10)), hits);
                }
            });
            y += 14.0;
            y = draw_group_label(canvas, x, y, "Calendar options");
            let wk_tag = if s.calendar_week_monday { "Mon" } else { "Sun" };
            let vw_tag = if s.calendar_default_week { "Week" } else { "Month" };
            y = draw_group_bg(canvas, x, y, w, &[48.0, 48.0, 56.0], |ry, idx| match idx {
                0 => {
                    canvas.draw_text("Week starts on", x + 14.0, ry, w - 180.0, 48.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    draw_segmented_track(canvas, x + w - 146.0, ry + 11.0, 132.0, 26.0, &[("Sun", "Sunday"), ("Mon", "Monday")], wk_tag, |t| SettingsAction::SetWeekMonday(t == "Mon"), hits);
                }
                1 => {
                    canvas.draw_text("Default view", x + 14.0, ry, w - 180.0, 48.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    draw_segmented_track(canvas, x + w - 146.0, ry + 11.0, 132.0, 26.0, &[("Month", "Month"), ("Week", "Week")], vw_tag, |t| SettingsAction::SetCalendarDefaultWeek(t == "Week"), hits);
                }
                _ => {
                    let sub = if s.calendar_ics_url.is_empty() { "Not connected: copy an .ics URL first" } else { "Connected" };
                    canvas.draw_text("Calendar link", x + 14.0, ry + 9.0, w - 130.0, 18.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    canvas.draw_text(sub, x + 14.0, ry + 28.0, w - 130.0, 16.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_muted());
                    draw_action_pill(canvas, x + w - 102.0, ry + 15.0, 88.0, 26.0, "Paste link", rgba(10, 132, 255, 0.9), ThemeTokens::text_primary());
                    hits.push(SettingsHit { x: x + w - 102.0, y: ry + 15.0, w: 88.0, h: 26.0, action: SettingsAction::PasteIcalUrl });
                }
            });
            y
        }
        9 => {
            y = draw_group_label(canvas, x, y, "Durations");
            y = draw_group_bg(canvas, x, y, w, &[48.0, 48.0, 48.0], |ry, idx| match idx {
                0 => {
                    canvas.draw_text("Focus", x + 14.0, ry, w - 160.0, 48.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    draw_inline_stepper(canvas, x + w - 134.0, ry + 11.0, &format!("{} min", s.pomodoro_work_min), SettingsAction::AdjPomoWork(-5), SettingsAction::AdjPomoWork(5), hits);
                }
                1 => {
                    canvas.draw_text("Short break", x + 14.0, ry, w - 160.0, 48.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    draw_inline_stepper(canvas, x + w - 134.0, ry + 11.0, &format!("{} min", s.pomodoro_short_min), SettingsAction::AdjPomoShort(-1), SettingsAction::AdjPomoShort(1), hits);
                }
                _ => {
                    canvas.draw_text("Long break", x + 14.0, ry, w - 160.0, 48.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    draw_inline_stepper(canvas, x + w - 134.0, ry + 11.0, &format!("{} min", s.pomodoro_long_min), SettingsAction::AdjPomoLong(-5), SettingsAction::AdjPomoLong(5), hits);
                }
            });
            y
        }
        10 => {
            y = draw_group_label(canvas, x, y, "Reminders");
            y = draw_group_bg(canvas, x, y, w, &[54.0], |ry, _| {
                draw_toggle_inner(canvas, x, ry, w, 54.0, "Water reminders", "Gentle reminders within active hours", s.water_reminder_enabled, SettingsAction::ToggleWaterReminder, hits);
            });
            y += 14.0;
            y = draw_group_label(canvas, x, y, "Hydration plan");
            let goal_tag = format!("{:.1}", s.water_goal_liters);
            y = draw_group_bg(canvas, x, y, w, &[48.0, 48.0, 48.0, 48.0], |ry, idx| match idx {
                0 => {
                    canvas.draw_text("Daily goal", x + 14.0, ry, w - 230.0, 48.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    draw_segmented_track(canvas, x + w - 216.0, ry + 11.0, 202.0, 26.0, &[("1.5", "1.5 L"), ("2.0", "2 L"), ("2.5", "2.5 L"), ("3.0", "3 L")], &goal_tag, |t| SettingsAction::SetWaterGoal(t.parse().unwrap_or(2.0)), hits);
                }
                1 => {
                    canvas.draw_text("Bottle size", x + 14.0, ry, w - 160.0, 48.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    draw_inline_stepper(canvas, x + w - 134.0, ry + 11.0, &format!("{} ml", s.water_bottle_ml), SettingsAction::AdjWaterCup(-50), SettingsAction::AdjWaterCup(50), hits);
                }
                2 => {
                    canvas.draw_text("Active from", x + 14.0, ry, w - 160.0, 48.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    draw_inline_stepper(canvas, x + w - 134.0, ry + 11.0, &format!("{:02}:00", s.water_active_from_hour), SettingsAction::AdjWaterFromHour(-1), SettingsAction::AdjWaterFromHour(1), hits);
                }
                _ => {
                    canvas.draw_text("Active until", x + 14.0, ry, w - 160.0, 48.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    draw_inline_stepper(canvas, x + w - 134.0, ry + 11.0, &format!("{:02}:00", s.water_active_until_hour), SettingsAction::AdjWaterUntilHour(-1), SettingsAction::AdjWaterUntilHour(1), hits);
                }
            });
            y += 14.0;
            y = draw_group_label(canvas, x, y, "Today");
            y = draw_group_bg(canvas, x, y, w, &[48.0], |ry, _| {
                canvas.draw_text("Today's progress", x + 14.0, ry, w - 120.0, 48.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                canvas.draw_text("Reset", x + w - 68.0, ry, 54.0, 48.0, ThemeTokens::FONT_SM, FontWeight::SemiBold, TextAlign::Right, false, ThemeTokens::accent_rose());
                hits.push(SettingsHit { x: x + w - 72.0, y: ry, w: 58.0, h: 48.0, action: SettingsAction::ResetWaterToday });
            });
            y
        }
        11 => {
            let prayer_on = s.enabled_pages.iter().any(|p| p.eq_ignore_ascii_case("Prayer"));
            y = draw_group_bg(canvas, x, y, w, &[48.0, 48.0, 48.0, 48.0], |ry, idx| match idx {
                0 => draw_toggle_inner(canvas, x, ry, w, 48.0, "Show Prayer page", "", prayer_on, SettingsAction::TogglePrayerPage, hits),
                1 => {
                    canvas.draw_text("Location", x + 14.0, ry, w - 190.0, 48.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    let loc_tag = if s.use_auto_location { "Auto" } else { "City" };
                    draw_segmented_track(canvas, x + w - 172.0, ry + 11.0, 158.0, 26.0, &[("Auto", "Automatic"), ("City", "Pick a city")], loc_tag, |t| SettingsAction::SetAutoLocation(t == "Auto"), hits);
                }
                2 => draw_cycle_inner(canvas, x, ry, w, 48.0, "City", "", &s.prayer_city, SettingsAction::CyclePrayerCity, hits),
                _ => draw_cycle_inner(canvas, x, ry, w, 48.0, "Method", "", &s.prayer_method, SettingsAction::CyclePrayerMethod, hits),
            });
            y += 14.0;
            y = draw_group_label(canvas, x, y, "Reminders");
            y = draw_group_bg(canvas, x, y, w, &[48.0, 48.0], |ry, idx| match idx {
                0 => draw_toggle_inner(canvas, x, ry, w, 48.0, "At prayer time", "", s.prayer_alert_at_time, SettingsAction::TogglePrayerAlert, hits),
                _ => draw_toggle_inner(canvas, x, ry, w, 48.0, "10 minutes before", "", s.prayer_alert_10m_before, SettingsAction::TogglePrayerEarly, hits),
            });
            y += 14.0;
            y = draw_group_label(canvas, x, y, "Playback");
            y = draw_group_bg(canvas, x, y, w, &[48.0], |ry, _| {
                draw_toggle_inner(canvas, x, ry, w, 48.0, "Pause media at prayer time", "", s.prayer_pause_media, SettingsAction::TogglePrayerPauseMedia, hits);
            });
            y
        }
        12 => {
            y = draw_group_bg(canvas, x, y, w, &[54.0], |ry, _| {
                draw_toggle_inner(canvas, x, ry, w, 54.0, "Start with an empty Shelf", "Clear files from previous launches when Intip starts", s.start_with_empty_shelf, SettingsAction::ToggleEmptyShelf, hits);
            });
            y += 14.0;
            y = draw_group_label(canvas, x, y, "Clipboard history");
            y = draw_group_bg(canvas, x, y, w, &[54.0, 54.0], |ry, idx| match idx {
                0 => {
                    canvas.draw_text("Keep up to", x + 14.0, ry + 10.0, w - 160.0, 18.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    canvas.draw_text("Older items are removed when the limit is reached", x + 14.0, ry + 28.0, w - 160.0, 15.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_muted());
                    draw_inline_stepper(canvas, x + w - 134.0, ry + 14.0, &format!("{} items", s.max_clipboard_items), SettingsAction::AdjClipLimit(-5), SettingsAction::AdjClipLimit(5), hits);
                }
                _ => draw_toggle_inner(canvas, x, ry, w, 54.0, "Remember after restart", "Keep unpinned items when you close Intip", s.remember_clipboard, SettingsAction::ToggleRememberClip, hits),
            });
            y += 14.0;
            y = draw_group_label(canvas, x, y, "Smart OCR");
            y = draw_group_bg(canvas, x, y, w, &[54.0], |ry, _| {
                canvas.draw_text("Copy text from screen", x + 14.0, ry + 10.0, w - 150.0, 18.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                canvas.draw_text("Select an area and copy its text", x + 14.0, ry + 28.0, w - 150.0, 15.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_muted());
                canvas.draw_text("Ctrl + Alt + T", x + w - 120.0, ry, 106.0, 54.0, ThemeTokens::FONT_SM, FontWeight::Normal, TextAlign::Right, false, ThemeTokens::text_muted());
                hits.push(SettingsHit { x, y: ry, w, h: 54.0, action: SettingsAction::LaunchOcr });
            });
            y
        }
        13 => {
            y = draw_group_label(canvas, x, y, "Indicators");
            y = draw_group_bg(canvas, x, y, w, &[48.0, 48.0, 48.0, 48.0], |ry, idx| match idx {
                0 => draw_toggle_inner(canvas, x, ry, w, 48.0, "Volume", "", s.hud_volume, SettingsAction::ToggleHudVolume, hits),
                1 => draw_toggle_inner(canvas, x, ry, w, 48.0, "Brightness", "", s.hud_brightness, SettingsAction::ToggleHudBrightness, hits),
                2 => draw_toggle_inner(canvas, x, ry, w, 48.0, "Caps Lock", "", s.hud_caps_lock, SettingsAction::ToggleCapsHud, hits),
                _ => draw_toggle_inner(canvas, x, ry, w, 48.0, "Input language", "", s.hud_input_lang, SettingsAction::ToggleHudInputLang, hits),
            });
            y += 14.0;
            y = draw_group_label(canvas, x, y, "Popups");
            y = draw_group_bg(canvas, x, y, w, &[48.0, 48.0, 48.0], |ry, idx| match idx {
                0 => draw_toggle_inner(canvas, x, ry, w, 48.0, "Battery", "", s.popup_battery, SettingsAction::TogglePopupBattery, hits),
                1 => draw_toggle_inner(canvas, x, ry, w, 48.0, "Wi-Fi", "", s.popup_wifi, SettingsAction::TogglePopupWifi, hits),
                _ => draw_toggle_inner(canvas, x, ry, w, 48.0, "Bluetooth headset", "", s.popup_bluetooth, SettingsAction::TogglePopupBluetooth, hits),
            });
            y
        }
        _ => {
            // About page matching t_049000.png
            let center_x = x + w * 0.5;
            canvas.fill_rounded_rect(center_x - 32.0, y + 12.0, 64.0, 64.0, 16.0, rgba(255, 255, 255, 0.90));
            canvas.fill_rounded_rect(center_x - 21.0, y + 25.0, 42.0, 38.0, 12.0, rgba(16, 18, 26, 1.0));
            draw_mascot(canvas, "Cat", center_x, y + 46.0);
            canvas.draw_text("Intip", x, y + 84.0, w, 24.0, 19.0, FontWeight::Bold, TextAlign::Center, false, ThemeTokens::text_primary());
            canvas.draw_text("Version 1.3.1", x, y + 109.0, w, 16.0, ThemeTokens::FONT_XS + 0.5, FontWeight::Normal, TextAlign::Center, false, ThemeTokens::text_muted());
            canvas.draw_text("A living notch for Windows (100% Free & Open Source)", x, y + 126.0, w, 16.0, ThemeTokens::FONT_XS + 0.5, FontWeight::Normal, TextAlign::Center, false, ThemeTokens::text_secondary());
            y += 156.0;

            y = draw_group_label(canvas, x, y, "Info");
            y = draw_group_bg(canvas, x, y, w, &[44.0, 44.0, 44.0, 44.0], |ry, idx| match idx {
                0 => draw_info_inner(canvas, x, ry, w, 44.0, "Engine", "Rust + Direct2D + Windows.UI.Composition"),
                1 => draw_info_inner(canvas, x, ry, w, 44.0, "Lyrics", "LRCLIB"),
                2 => draw_info_inner(canvas, x, ry, w, 44.0, "Weather", "MET Norway"),
                _ => draw_info_inner(canvas, x, ry, w, 44.0, "License", "MIT Open Source"),
            });
            y += 18.0;

            draw_action_pill(canvas, center_x - 76.0, y, 152.0, 32.0, "Quit Intip", rgba(255, 59, 48, 0.18), ThemeTokens::accent_rose());
            hits.push(SettingsHit { x: center_x - 76.0, y, w: 152.0, h: 32.0, action: SettingsAction::QuitApp });
            y + 44.0
        }
    }
}

pub fn apply_settings_action(state: &mut AppState, action: &SettingsAction) -> bool {
    let s = &mut state.settings;
    match action {
        SettingsAction::SetSize(v) => s.size_scale = v.clone(),
        SettingsAction::ToggleMinimal => s.minimal_notch = !s.minimal_notch,
        SettingsAction::ToggleDateTime => s.show_date_time = !s.show_date_time,
        SettingsAction::ToggleAutoHideFs => s.auto_hide_fullscreen = !s.auto_hide_fullscreen,
        SettingsAction::ToggleReminderSounds => s.reminder_sounds = !s.reminder_sounds,
        SettingsAction::ToggleStartWithWindows => {
            let next = !s.start_with_windows;
            let _ = services::set_start_with_windows(next);
            s.start_with_windows = next;
        }
        SettingsAction::SetStatusRing(v) => s.status_ring_mode = v.clone(),
        SettingsAction::CycleMascot => {
            let opts = ["None", "Cat", "Ghost", "Orb"];
            let idx = opts.iter().position(|x| *x == s.mascot_type).unwrap_or(0);
            s.mascot_type = opts[(idx + 1) % opts.len()].into();
        }
        SettingsAction::CycleDisplay => {
            let count = enumerate_monitors().len().max(1);
            s.selected_display_index = (s.selected_display_index + 1) % count;
        }
        SettingsAction::SetStyle(v) => s.notch_style = v.clone(),
        SettingsAction::ToggleFrostedGlass => s.frosted_glass = !s.frosted_glass,
        SettingsAction::AdjGlassTint(d) => {
            s.glass_tint = (s.glass_tint as i32 + d).clamp(15, 90) as u8;
        }
        SettingsAction::SetTrigger(v) => s.open_trigger = v.clone(),
        SettingsAction::TogglePageIcons => s.show_page_icons_on_hover = !s.show_page_icons_on_hover,
        SettingsAction::SetAnimSpeed(v) => s.animation_speed = v.clone(),
        SettingsAction::ToggleMotionBlur => s.motion_blur = !s.motion_blur,
        SettingsAction::ToggleShowLyrics => s.show_lyrics = !s.show_lyrics,
        SettingsAction::SetLyricsOffset(v) => s.lyrics_lead_sec = *v,
        SettingsAction::ToggleShowNotifications => s.show_notifications = !s.show_notifications,
        SettingsAction::ToggleMsgPreview => s.show_message_preview = !s.show_message_preview,
        SettingsAction::ToggleTodayPage => toggle_page_membership(&mut s.enabled_pages, "Today"),
        SettingsAction::ToggleWidgetsPage => toggle_page_membership(&mut s.enabled_pages, "Widgets"),
        SettingsAction::CycleWorldCity1 => {
            let idx = WORLD_CITIES.iter().position(|(c, _)| *c == s.world_clock_city1).unwrap_or(0);
            s.world_clock_city1 = WORLD_CITIES[(idx + 1) % WORLD_CITIES.len()].0.into();
        }
        SettingsAction::CycleWorldCity2 => {
            let idx = WORLD_CITIES.iter().position(|(c, _)| *c == s.world_clock_city2).unwrap_or(0);
            s.world_clock_city2 = WORLD_CITIES[(idx + 1) % WORLD_CITIES.len()].0.into();
        }
        SettingsAction::ClearGeminiKey => s.gemini_api_key.clear(),
        SettingsAction::PageMoveUp(i) => {
            if *i > 0 && *i < s.enabled_pages.len() {
                s.enabled_pages.swap(*i - 1, *i);
            }
        }
        SettingsAction::PageMoveDown(i) => {
            if *i + 1 < s.enabled_pages.len() {
                s.enabled_pages.swap(*i, *i + 1);
            }
        }
        SettingsAction::PageToggle(id) => toggle_page_membership(&mut s.enabled_pages, id),
        SettingsAction::ToggleTodoNotifyStart => s.todo_notify_start = !s.todo_notify_start,
        SettingsAction::ToggleTodoNotifyEnd => s.todo_notify_end = !s.todo_notify_end,
        SettingsAction::SetTodoSnooze(m) => s.todo_snooze_min = *m,
        SettingsAction::SetWeekMonday(v) => s.calendar_week_monday = *v,
        SettingsAction::SetCalendarDefaultWeek(v) => s.calendar_default_week = *v,
        SettingsAction::AdjPomoWork(d) => s.pomodoro_work_min = (s.pomodoro_work_min as i32 + d).clamp(5, 120) as u32,
        SettingsAction::AdjPomoShort(d) => s.pomodoro_short_min = (s.pomodoro_short_min as i32 + d).clamp(1, 30) as u32,
        SettingsAction::AdjPomoLong(d) => s.pomodoro_long_min = (s.pomodoro_long_min as i32 + d).clamp(5, 60) as u32,
        SettingsAction::ToggleWaterReminder => s.water_reminder_enabled = !s.water_reminder_enabled,
        SettingsAction::SetWaterGoal(g) => s.water_goal_liters = *g,
        SettingsAction::AdjWaterCup(d) => s.water_bottle_ml = (s.water_bottle_ml as i32 + d).clamp(100, 1000) as u32,
        SettingsAction::AdjWaterFromHour(d) => {
            let max_h = (s.water_active_until_hour as i32 - 1).clamp(0, 22);
            s.water_active_from_hour = (s.water_active_from_hour as i32 + d).clamp(0, max_h) as u8;
        }
        SettingsAction::AdjWaterUntilHour(d) => {
            let min_h = (s.water_active_from_hour as i32 + 1).clamp(1, 23);
            s.water_active_until_hour = (s.water_active_until_hour as i32 + d).clamp(min_h, 23) as u8;
        }
        SettingsAction::ResetWaterToday => s.water_consumed_ml = 0,
        SettingsAction::TogglePrayerPage => toggle_page_membership(&mut s.enabled_pages, "Prayer"),
        SettingsAction::SetAutoLocation(auto) => s.use_auto_location = *auto,
        SettingsAction::CyclePrayerCity => {
            let idx = PRAYER_CITIES.iter().position(|c| c.name == s.prayer_city).unwrap_or(0);
            let next = PRAYER_CITIES[(idx + 1) % PRAYER_CITIES.len()];
            s.prayer_city = next.name.into();
            s.prayer_lat = next.lat;
            s.prayer_lon = next.lon;
            s.prayer_method = next.method.into();
            s.use_auto_location = false;
        }
        SettingsAction::CyclePrayerMethod => {
            let idx = PRAYER_METHODS.iter().position(|m| *m == s.prayer_method).unwrap_or(0);
            s.prayer_method = PRAYER_METHODS[(idx + 1) % PRAYER_METHODS.len()].into();
        }
        SettingsAction::TogglePrayerAlert => s.prayer_alert_at_time = !s.prayer_alert_at_time,
        SettingsAction::TogglePrayerEarly => s.prayer_alert_10m_before = !s.prayer_alert_10m_before,
        SettingsAction::TogglePrayerPauseMedia => s.prayer_pause_media = !s.prayer_pause_media,
        SettingsAction::ToggleEmptyShelf => s.start_with_empty_shelf = !s.start_with_empty_shelf,
        SettingsAction::AdjClipLimit(d) => {
            s.max_clipboard_items = (s.max_clipboard_items as i32 + d).clamp(5, 50) as usize;
            let limit = s.max_clipboard_items;
            let mut kept_unpinned = 0usize;
            state.clipboard_history.retain(|c| {
                if c.is_pinned {
                    true
                } else if kept_unpinned < limit {
                    kept_unpinned += 1;
                    true
                } else {
                    false
                }
            });
        }
        SettingsAction::ToggleRememberClip => s.remember_clipboard = !s.remember_clipboard,
        SettingsAction::ToggleHudVolume => s.hud_volume = !s.hud_volume,
        SettingsAction::ToggleHudBrightness => s.hud_brightness = !s.hud_brightness,
        SettingsAction::ToggleCapsHud => s.hud_caps_lock = !s.hud_caps_lock,
        SettingsAction::ToggleHudInputLang => s.hud_input_lang = !s.hud_input_lang,
        SettingsAction::TogglePopupBattery => s.popup_battery = !s.popup_battery,
        SettingsAction::TogglePopupWifi => s.popup_wifi = !s.popup_wifi,
        SettingsAction::TogglePopupBluetooth => s.popup_bluetooth = !s.popup_bluetooth,
        _ => return false,
    }
    true
}

fn toggle_page_membership(pages: &mut Vec<String>, id: &str) {
    if pages.iter().any(|p| p.eq_ignore_ascii_case(id)) {
        if pages.len() > 1 {
            pages.retain(|p| !p.eq_ignore_ascii_case(id));
        }
    } else {
        pages.push(id.to_string());
    }
}

fn draw_group_label(canvas: &D2dCanvas<'_>, x: f32, y: f32, label: &str) -> f32 {
    canvas.draw_text(label, x + 2.0, y, 280.0, 16.0, ThemeTokens::FONT_XS + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_muted());
    y + 20.0
}

fn draw_group_bg<F: FnMut(f32, usize)>(
    canvas: &D2dCanvas<'_>,
    x: f32,
    y: f32,
    w: f32,
    heights: &[f32],
    mut draw_row: F,
) -> f32 {
    let total_h: f32 = heights.iter().sum();
    canvas.fill_rounded_rect(x, y, w, total_h, ThemeTokens::RADIUS_MD, rgba(255, 255, 255, 0.045));
    let mut ry = y;
    for (i, h) in heights.iter().enumerate() {
        draw_row(ry, i);
        if i + 1 < heights.len() {
            canvas.draw_line(x + 14.0, ry + h, x + w - 14.0, ry + h, 1.0, rgba(255, 255, 255, 0.06));
        }
        ry += h;
    }
    y + total_h
}

fn draw_toggle_pill(canvas: &D2dCanvas<'_>, tx: f32, ty: f32, on: bool) {
    canvas.fill_rounded_rect(tx, ty, 36.0, 20.0, 10.0, if on { ThemeTokens::accent_green() } else { rgba(255, 255, 255, 0.16) });
    canvas.fill_circle(if on { tx + 26.0 } else { tx + 10.0 }, ty + 10.0, 7.5, rgba(255, 255, 255, 1.0));
}

fn draw_toggle_inner(
    canvas: &D2dCanvas<'_>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    title: &str,
    sub: &str,
    on: bool,
    action: SettingsAction,
    hits: &mut Vec<SettingsHit>,
) {
    if sub.is_empty() {
        canvas.draw_text(title, x + 14.0, y, w - 76.0, h, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
    } else {
        canvas.draw_text(title, x + 14.0, y + 9.0, w - 76.0, 18.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
        canvas.draw_text(sub, x + 14.0, y + 28.0, w - 76.0, 16.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_muted());
    }
    draw_toggle_pill(canvas, x + w - 50.0, y + (h - 20.0) * 0.5, on);
    hits.push(SettingsHit { x, y, w, h, action });
}

fn draw_cycle_inner(
    canvas: &D2dCanvas<'_>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    title: &str,
    sub: &str,
    value: &str,
    action: SettingsAction,
    hits: &mut Vec<SettingsHit>,
) {
    if sub.is_empty() {
        canvas.draw_text(title, x + 14.0, y, w - 150.0, h, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
    } else {
        canvas.draw_text(title, x + 14.0, y + 9.0, w - 150.0, 18.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
        canvas.draw_text(sub, x + 14.0, y + 28.0, w - 150.0, 16.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_muted());
    }
    draw_action_pill(canvas, x + w - 128.0, y + (h - 24.0) * 0.5, 114.0, 24.0, value, rgba(255, 255, 255, 0.08), ThemeTokens::text_primary());
    hits.push(SettingsHit { x: x + w - 128.0, y: y + (h - 24.0) * 0.5, w: 114.0, h: 24.0, action });
}

fn draw_info_inner(canvas: &D2dCanvas<'_>, x: f32, y: f32, w: f32, h: f32, title: &str, value: &str) {
    canvas.draw_text(title, x + 14.0, y, 130.0, h, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
    canvas.draw_text(value, x + 140.0, y, w - 154.0, h, ThemeTokens::FONT_SM, FontWeight::Normal, TextAlign::Right, false, ThemeTokens::text_muted());
}

fn draw_segmented_track<F: Fn(&str) -> SettingsAction>(
    canvas: &D2dCanvas<'_>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    items: &[(&str, &str)],
    active_tag: &str,
    make_action: F,
    hits: &mut Vec<SettingsHit>,
) {
    canvas.fill_rounded_rect(x, y, w, h, 7.0, rgba(255, 255, 255, 0.06));
    let seg_w = w / (items.len().max(1) as f32);
    for (i, (tag, label)) in items.iter().enumerate() {
        let sx = x + i as f32 * seg_w;
        let act = *tag == active_tag;
        if act {
            canvas.fill_rounded_rect(sx + 2.0, y + 2.0, seg_w - 4.0, h - 4.0, 6.0, rgba(96, 96, 102, 1.0));
        }
        canvas.draw_text(label, sx, y, seg_w, h, ThemeTokens::FONT_XS + 0.5, FontWeight::SemiBold, TextAlign::Center, false, if act { rgba(255, 255, 255, 1.0) } else { ThemeTokens::text_secondary() });
        hits.push(SettingsHit { x: sx, y, w: seg_w, h, action: make_action(tag) });
    }
}

fn draw_inline_stepper(
    canvas: &D2dCanvas<'_>,
    x: f32,
    y: f32,
    value: &str,
    dec: SettingsAction,
    inc: SettingsAction,
    hits: &mut Vec<SettingsHit>,
) {
    canvas.fill_rounded_rect(x, y, 26.0, 26.0, 7.0, rgba(255, 255, 255, 0.08));
    canvas.draw_text("−", x, y, 26.0, 26.0, ThemeTokens::FONT_BASE, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_primary());
    hits.push(SettingsHit { x, y, w: 26.0, h: 26.0, action: dec });

    canvas.draw_text(value, x + 28.0, y, 64.0, 26.0, ThemeTokens::FONT_SM, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_primary());

    canvas.fill_rounded_rect(x + 94.0, y, 26.0, 26.0, 7.0, rgba(255, 255, 255, 0.08));
    canvas.draw_text("+", x + 94.0, y, 26.0, 26.0, ThemeTokens::FONT_BASE, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_primary());
    hits.push(SettingsHit { x: x + 94.0, y, w: 26.0, h: 26.0, action: inc });
}

fn draw_action_pill(canvas: &D2dCanvas<'_>, x: f32, y: f32, w: f32, h: f32, label: &str, bg: D2D1_COLOR_F, fg: D2D1_COLOR_F) {
    canvas.fill_rounded_rect(x, y, w, h, 8.0, bg);
    canvas.draw_text(label, x, y, w, h, ThemeTokens::FONT_XS + 0.5, FontWeight::SemiBold, TextAlign::Center, false, fg);
}

fn draw_style_preview_card(
    canvas: &D2dCanvas<'_>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    title: &str,
    sub: &str,
    active: bool,
    classic: bool,
) {
    canvas.fill_rounded_rect(x, y, w, h, 9.0, rgba(255, 255, 255, 0.03));
    canvas.draw_rounded_rect(
        x,
        y,
        w,
        h,
        9.0,
        if active { 1.6 } else { 1.0 },
        if active { rgba(10, 132, 255, 1.0) } else { rgba(255, 255, 255, 0.09) },
    );
    let px = x + 10.0;
    let py = y + 8.0;
    let pw = w - 20.0;
    canvas.fill_rounded_rect(px, py, pw, 54.0, 6.0, rgba(46, 54, 72, 0.45));
    if classic {
        canvas.draw_concave_shell(px + pw * 0.5 - 48.0, py, 96.0, 20.0, 8.0, 7.0, rgba(0, 0, 0, 1.0), rgba(255, 255, 255, 0.14));
        canvas.draw_arc_ring(px + pw * 0.5 - 24.0, py + 10.0, 4.0, 1.4, 0.7, ThemeTokens::accent_green(), rgba(255, 255, 255, 0.18));
        canvas.draw_text("10:08", px + pw * 0.5 - 4.0, py + 2.0, 36.0, 16.0, 9.0, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
    } else {
        canvas.fill_rounded_rect(px + pw * 0.5 - 48.0, py + 8.0, 96.0, 19.0, 9.5, rgba(0, 0, 0, 1.0));
        canvas.draw_arc_ring(px + pw * 0.5 - 24.0, py + 17.5, 4.0, 1.4, 0.7, ThemeTokens::accent_green(), rgba(255, 255, 255, 0.18));
        canvas.draw_text("10:08", px + pw * 0.5 - 4.0, py + 9.5, 36.0, 16.0, 9.0, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
    }
    canvas.draw_text(title, x + 12.0, y + 72.0, w - 42.0, 18.0, ThemeTokens::FONT_BASE, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
    canvas.draw_text(sub, x + 12.0, y + 92.0, w - 24.0, 16.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_muted());
    if active {
        canvas.fill_circle(x + w - 18.0, y + 81.0, 7.0, rgba(10, 132, 255, 1.0));
        canvas.draw_fluent_icon(icons::CHECK, x + w - 25.0, y + 74.0, 14.0, 14.0, 8.0, rgba(255, 255, 255, 1.0));
    }
}

#[allow(dead_code)]
fn _unused_color_helper() -> D2D1_COLOR_F {
    ThemeTokens::text_primary()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ClipboardEntry, WIDGET_CHOICES};
    use crate::platform::gfx::{pt, rect_f};
    use windows::Foundation::Numerics::Matrix3x2;
    use windows::Win32::Graphics::Direct2D::Common::{
        D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT, D2D_SIZE_U,
    };
    use windows::Win32::Graphics::Direct2D::{
        D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1,
    };
    use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

    fn render_tab_hits(state: &AppState, tab: usize) -> Vec<SettingsHit> {
        unsafe {
            let _ = windows::Win32::System::WinRT::RoInitialize(
                windows::Win32::System::WinRT::RO_INIT_SINGLETHREADED,
            );
        }
        let gfx = GfxDevice::new().expect("GfxDevice");
        let props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET,
            ..Default::default()
        };
        let bmp = unsafe {
            gfx.offscreen_ctx
                .CreateBitmap(D2D_SIZE_U { width: 720, height: 620 }, None, 0, &props)
                .unwrap()
        };
        unsafe {
            gfx.offscreen_ctx.SetTarget(&bmp);
            gfx.offscreen_ctx.SetDpi(96.0, 96.0);
            gfx.offscreen_ctx.BeginDraw();
            gfx.offscreen_ctx.SetTransform(&Matrix3x2::identity());
            gfx.offscreen_ctx.Clear(Some(&rgba(28, 28, 30, 1.0)));
        }
        let canvas = D2dCanvas {
            ctx: &gfx.offscreen_ctx,
            factory: &gfx.d2d_factory,
            dwrite: &gfx.dwrite,
            round_stroke: &gfx.round_stroke,
            dashed_stroke: &gfx.dashed_stroke,
        };
        let _ = (pt(0.0, 0.0), rect_f(0.0, 0.0, 1.0, 1.0));
        let (hits, _) = draw_settings_canvas(&canvas, state, tab, 0.0, false, None, None, 720.0, 620.0);
        unsafe {
            let _ = gfx.offscreen_ctx.EndDraw(None, None);
            gfx.offscreen_ctx.SetTarget(None);
        }
        hits
    }

    #[test]
    fn water_active_hours_clamp_preserves_valid_window() {
        let mut st = AppState::default();
        st.settings.water_active_from_hour = 10;
        st.settings.water_active_until_hour = 11;
        apply_settings_action(&mut st, &SettingsAction::AdjWaterFromHour(5));
        assert!(
            st.settings.water_active_from_hour < st.settings.water_active_until_hour,
            "from={} must stay < until={}",
            st.settings.water_active_from_hour,
            st.settings.water_active_until_hour
        );
        apply_settings_action(&mut st, &SettingsAction::AdjWaterUntilHour(-5));
        assert!(
            st.settings.water_active_until_hour > st.settings.water_active_from_hour,
            "until={} must stay > from={}",
            st.settings.water_active_until_hour,
            st.settings.water_active_from_hour
        );
    }

    #[test]
    fn clip_limit_stepper_trims_unpinned_immediately() {
        let mut st = AppState::default();
        st.settings.max_clipboard_items = 10;
        for i in 0..10 {
            st.clipboard_history.push(ClipboardEntry {
                text: format!("item-{i}"),
                time_label: "10:00".into(),
                is_pinned: i < 2,
            });
        }
        apply_settings_action(&mut st, &SettingsAction::AdjClipLimit(-5));
        assert_eq!(st.settings.max_clipboard_items, 5);
        let unpinned_count = st.clipboard_history.iter().filter(|c| !c.is_pinned).count();
        let pinned_count = st.clipboard_history.iter().filter(|c| c.is_pinned).count();
        assert_eq!(pinned_count, 2);
        assert!(unpinned_count <= 5, "expected unpinned trimmed to <=5, got {unpinned_count}");
    }

    #[test]
    fn widget_choices_has_8_symmetric_items_with_battery() {
        assert_eq!(WIDGET_CHOICES.len(), 8);
        assert!(WIDGET_CHOICES.contains(&"Battery"));
    }

    #[test]
    fn all_15_settings_tabs_render_with_valid_non_overlapping_hits() {
        assert_eq!(SIDEBAR_TABS.len(), 15);
        let st = AppState::default();
        for tab in 0..15 {
            let hits = render_tab_hits(&st, tab);
            assert!(hits.len() >= 16, "tab {tab} has too few hits: {}", hits.len());
            for h in &hits {
                assert!(h.w > 0.0 && h.h > 0.0);
                assert!(h.x >= 0.0 && h.y >= 0.0 && h.x + h.w <= 720.0 && h.y + h.h <= 620.0);
            }
            for i in 0..hits.len() {
                for j in (i + 1)..hits.len() {
                    let a = &hits[i];
                    let b = &hits[j];
                    let ix = (a.x + a.w).min(b.x + b.w) - a.x.max(b.x);
                    let iy = (a.y + a.h).min(b.y + b.h) - a.y.max(b.y);
                    if ix > 0.0 && iy > 0.0 {
                        let inter = ix * iy;
                        let min_area = (a.w * a.h).min(b.w * b.h);
                        assert!(
                            inter < 0.25 * min_area,
                            "tab {tab} overlapping hits {i} and {j}: {:?} vs {:?}",
                            a.action,
                            b.action
                        );
                    }
                }
            }
        }
    }
}
