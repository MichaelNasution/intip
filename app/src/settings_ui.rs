use crate::model::{page_meta, AppState, ALL_PAGES, WIDGET_CHOICES};
use crate::platform::gfx::{rgba, D2dCanvas, FontWeight, GfxDevice, TextAlign, WindowSwapSurface};
use crate::platform::window::enumerate_monitors;
use crate::services::{self, PRAYER_CITIES, PRAYER_METHODS, WORLD_CLOCK_CITIES};
use crate::ui::icons;
use crate::ui::mascot::draw_mascot;
use crate::ui::pages::widgets::{draw_widget_preview, COUNTDOWN_EVENTS};
use crate::ui::theme::ThemeTokens;
use std::time::Instant;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;

pub const SETTINGS_W: f32 = 654.0;
pub const SETTINGS_H: f32 = 556.0;

#[derive(Debug, Clone, Default)]
pub struct SettingsUiState {
    pub widget_slot_right: bool,
    pub tab_changed_at: Option<Instant>,
    pub dragged_page: Option<usize>,
    pub api_key_status: String,
    pub water_reset_confirm_until: Option<Instant>,
    pub prayer_search: String,
    pub prayer_search_focused: bool,
}

#[derive(Debug, Clone)]
pub enum SettingsAction {
    CloseSettings,
    SelectTab(usize),
    SetSize(String),
    ToggleMinimal,
    ToggleDateTime,
    SetIdleNotchView(String),
    ToggleAutoHideFs,
    ToggleReminderSounds,
    ToggleStartWithWindows,
    SetStatusRing(String),
    ToggleMascot,
    SelectDisplay(usize),
    SetStyle(String),
    ToggleFrostedGlass,
    SetGlassTint(u8),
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
    CycleCountdownEvent,
    PasteGeminiKey,
    ClearGeminiKey,
    OpenApiKeyUrl,
    OpenAskInNotch,
    PageMoveUp(usize),
    PageMoveDown(usize),
    DragPage(usize),
    PageToggle(String),
    ToggleTodoNotifyStart,
    ToggleTodoNotifyEnd,
    SetTodoSnooze(u32),
    SetWeekMonday(bool),
    SetCalendarDefaultWeek(bool),
    PasteIcalUrl,
    SetNotesProvider(String),
    ToggleNotesAutoSync,
    AdjPomoWork(i32),
    AdjPomoShort(i32),
    AdjPomoLong(i32),
    ToggleWaterReminder,
    SetWaterGoal(f32),
    AdjWaterCup(i32),
    AdjWaterDrink(i32),
    AdjWaterInterval(i32),
    AdjWaterFromHour(i32),
    AdjWaterUntilHour(i32),
    ResetWaterToday,
    TogglePrayerPage,
    SetAutoLocation(bool),
    FocusPrayerSearch,
    SelectPrayerCity(usize),
    CyclePrayerMethod,
    AdjPrayerShift(usize, i8),
    TogglePrayerAlert,
    TogglePrayerEarly,
    TogglePrayerPauseMedia,
    ToggleEmptyShelf,
    AdjClipLimit(i32),
    ToggleRememberClip,
    ToggleClipboardHistory,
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

// 15 sidebar categories (100% free, zero PRO badges)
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
    ui: &SettingsUiState,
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
            ui,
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
    ui: &SettingsUiState,
    focused_hit_idx: Option<usize>,
    hovered_hit_idx: Option<usize>,
    win_w: f32,
    win_h: f32,
) -> (Vec<SettingsHit>, f32) {
    let mut hits = Vec::new();
    let side_w = 192.0;
    let nav_pill_w = 172.0;

    // Sidebar (#161618) with 192 DIP sidebar width & 12 DIP corner radius
    canvas.fill_rounded_rect(0.0, 0.0, side_w, win_h, 0.0, ThemeTokens::settings_sidebar_bg());
    canvas.draw_line(side_w, 0.0, side_w, win_h, 1.0, rgba(255, 255, 255, 0.07));
    canvas.draw_rounded_rect(0.5, 0.5, win_w - 1.0, win_h - 1.0, 12.0, 1.0, rgba(255, 255, 255, 0.09));

    // Top-left red close dot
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

    let mut ny = 44.0;
    let pill_x = (side_w - nav_pill_w) * 0.5;
    for (idx, tab) in SIDEBAR_TABS.iter().enumerate() {
        let is_about = idx == 14;
        let row_y = if is_about {
            canvas.draw_line(12.0, win_h - 52.0, side_w - 12.0, win_h - 52.0, 1.0, rgba(255, 255, 255, 0.07));
            win_h - 44.0
        } else {
            ny
        };
        let active = idx == active_tab;
        let hovered = hovered_hit_idx == Some(hits.len());
        if active || hovered {
            canvas.fill_rounded_rect(
                pill_x,
                row_y,
                nav_pill_w,
                30.0,
                7.0,
                rgba(255, 255, 255, if active { 0.11 } else { 0.055 }),
            );
        }
        let (r, g, b) = tab.badge_bg;
        canvas.fill_rounded_rect(pill_x + 7.0, row_y + 4.0, 22.0, 22.0, 5.0, rgba(r, g, b, 0.95));
        canvas.draw_fluent_icon(tab.glyph, pill_x + 7.0, row_y + 4.0, 22.0, 22.0, 12.0, rgba(255, 255, 255, 1.0));
        canvas.draw_text(
            tab.label,
            pill_x + 40.0,
            row_y,
            nav_pill_w - 40.0,
            30.0,
            ThemeTokens::FONT_SM + 0.5,
            FontWeight::Normal,
            TextAlign::Left,
            false,
            if active { ThemeTokens::text_primary() } else { ThemeTokens::text_secondary() },
        );
        hits.push(SettingsHit {
            x: pill_x,
            y: row_y,
            w: nav_pill_w,
            h: 30.0,
            action: SettingsAction::SelectTab(idx),
        });
        if !is_about {
            ny += 32.0;
        }
    }

    let fade = ui.tab_changed_at.map_or(1.0, |start| {
        let t = (start.elapsed().as_secs_f32() / 0.18).min(1.0);
        1.0 - (1.0 - t).powi(3)
    });
    let cx = side_w + 22.0 + 8.0 * (1.0 - fade);
    let cw = (win_w - side_w - 44.0).max(320.0);
    let title = SIDEBAR_TABS.get(active_tab).map(|t| t.label).unwrap_or("General");

    if active_tab != 14 {
        canvas.draw_text(
            title,
            cx,
            20.0,
            cw,
            26.0,
            19.0,
            FontWeight::Bold,
            TextAlign::Left,
            false,
            ThemeTokens::text_primary(),
        );
    }

    let clip_top = if active_tab == 14 { 16.0 } else { 64.0 };
    let clip_h = (win_h - clip_top - 4.0).max(180.0);
    let mut total_h = 0.0_f32;

    canvas.with_rect_clip(side_w + 1.0, clip_top, win_w - side_w - 2.0, clip_h, || {
        let mut content_hits = Vec::new();
        let start_y = clip_top - scroll_y;
        let end_y = draw_tab_content(
            canvas,
            state,
            active_tab,
            ui,
            cx,
            start_y,
            cw,
            &mut content_hits,
        );
        total_h = (end_y - start_y).max(0.0);
        for mut h in content_hits {
            let cy0 = h.y.max(clip_top);
            let cy1 = (h.y + h.h).min(clip_top + clip_h);
            if cy1 - cy0 >= 8.0 && h.x >= 0.0 && h.x + h.w <= win_w {
                h.y = cy0;
                h.h = cy1 - cy0;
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

    if fade < 1.0 {
        let mut veil = ThemeTokens::settings_bg();
        veil.a = 1.0 - fade;
        canvas.fill_rounded_rect(side_w + 1.0, 1.0, win_w - side_w - 2.0, win_h - 2.0, 0.0, veil);
    }
    let max_scroll = (total_h - clip_h).max(0.0);
    (hits, max_scroll)
}

fn draw_tab_content(
    canvas: &D2dCanvas<'_>,
    state: &AppState,
    tab: usize,
    ui: &SettingsUiState,
    x: f32,
    mut y: f32,
    w: f32,
    hits: &mut Vec<SettingsHit>,
) -> f32 {
    let s = &state.settings;
    match tab {
        0 => {
            y = draw_group_label(canvas, x, y, "Startup");
            y = draw_group_bg(canvas, x, y, w, &[38.0], |ry, _| {
                draw_toggle_inner(canvas, x, ry, w, 38.0, "Start with Windows", "", s.start_with_windows, SettingsAction::ToggleStartWithWindows, hits);
            });
            y += 8.0;

            y = draw_group_label(canvas, x, y, "Notch");
            y = draw_group_bg(canvas, x, y, w, &[78.0, 42.0, 42.0, 42.0, 48.0], |ry, idx| match idx {
                0 => {
                    canvas.draw_text("Size", x + 14.0, ry + 8.0, w - 28.0, 18.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    canvas.draw_text("Applies live without restarting", x + 14.0, ry + 25.0, w - 28.0, 15.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_muted());
                    draw_segmented_track(
                        canvas,
                        x + 14.0,
                        ry + 46.0,
                        w - 28.0,
                        22.0,
                        &[("Auto", "Auto"), ("100%", "100%"), ("115%", "115%"), ("130%", "130%"), ("150%", "150%")],
                        &s.size_scale,
                        |tag| SettingsAction::SetSize(tag.into()),
                        hits,
                    );
                }
                1 => draw_toggle_inner(canvas, x, ry, w, 42.0, "Minimal notch", "A smaller pill when nothing is playing", s.minimal_notch, SettingsAction::ToggleMinimal, hits),
                2 => draw_toggle_inner(canvas, x, ry, w, 42.0, "Intip mascot", "A little friend that lives in the notch", s.mascot_type != "None", SettingsAction::ToggleMascot, hits),
                3 => draw_toggle_inner(canvas, x, ry, w, 42.0, "Date & time", "The clock and date beside the status ring", s.show_date_time, SettingsAction::ToggleDateTime, hits),
                _ => {
                    canvas.draw_text("Default view", x + 14.0, ry + 7.0, w - 204.0, 18.0, ThemeTokens::FONT_BASE, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_primary());
                    canvas.draw_text("Closed notch: Clock or live IHSG", x + 14.0, ry + 25.0, w - 204.0, 15.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_muted());
                    draw_segmented_track(
                        canvas,
                        x + w - 184.0,
                        ry + 11.0,
                        170.0,
                        26.0,
                        &[("Clock", "Clock"), ("IHSG", "IHSG"), ("Both", "Both")],
                        &s.idle_notch_view,
                        |tag| SettingsAction::SetIdleNotchView(tag.into()),
                        hits,
                    );
                }
            });
            y += 8.0;

            y = draw_group_label(canvas, x, y, "Sounds");
            y = draw_group_bg(canvas, x, y, w, &[44.0], |ry, _| {
                draw_toggle_inner(canvas, x, ry, w, 44.0, "Reminder sounds", "Chimes for Pomodoro, To-do and Water", s.reminder_sounds, SettingsAction::ToggleReminderSounds, hits);
            });
            y += 8.0;

            y = draw_group_label(canvas, x, y, "Full screen");
            y = draw_group_bg(canvas, x, y, w, &[44.0], |ry, _| {
                draw_toggle_inner(canvas, x, ry, w, 44.0, "Hide in full screen", "Games, videos and slides that fill the screen", s.auto_hide_fullscreen, SettingsAction::ToggleAutoHideFs, hits);
            });
            y
        }
        1 => {
            y = draw_group_label(canvas, x, y, "Ring next to the clock");
            let cw = (w - 24.0) / 4.0;
            let card_h = 108.0;
            for (i, (tag, label, sub, col)) in [
                ("Battery", "Battery", "Battery on laptops", ThemeTokens::accent_green()),
                ("Water", "Water", "Today's water", ThemeTokens::accent_blue()),
                ("Tasks", "Tasks", "Tasks done today", ThemeTokens::accent_green()),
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
                    canvas.draw_arc_ring(cx + 21.0, y + 23.0, 5.2, 1.8, 0.65, *col, rgba(255, 255, 255, 0.16));
                }
                canvas.draw_text("10:08", cx + 28.0, y + 10.0, cw - 42.0, 26.0, ThemeTokens::FONT_XS, FontWeight::Bold, TextAlign::Right, false, ThemeTokens::text_primary());
                canvas.draw_text(label, cx + 10.0, y + 50.0, cw - 20.0, 18.0, ThemeTokens::FONT_SM, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                canvas.draw_text(sub, cx + 10.0, y + 69.0, cw - 20.0, 28.0, 9.0, FontWeight::Normal, TextAlign::Left, true, ThemeTokens::text_muted());
                hits.push(SettingsHit { x: cx, y, w: cw, h: card_h, action: SettingsAction::SetStatusRing((*tag).into()) });
            }
            y += card_h + 16.0;

            y = draw_group_label(canvas, x, y, "Notch screen");
            let mons = enumerate_monitors();
            let shown = mons.len().clamp(1, 4);
            let sel_idx = s.selected_display_index % mons.len().max(1);
            y = draw_group_bg(canvas, x, y, w, &[134.0], |ry, _| {
                canvas.draw_text("Display", x + 14.0, ry + 10.0, w - 28.0, 18.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                canvas.draw_text("Click a screen to move the notch there", x + 14.0, ry + 28.0, w - 28.0, 15.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_muted());
                let gap = 10.0;
                let mw = ((w - 28.0 - gap * (shown as f32 - 1.0)) / shown as f32).min(180.0);
                let total_mw = mw * shown as f32 + gap * (shown as f32 - 1.0);
                let mx0 = x + (w - total_mw) * 0.5;
                let my = ry + 50.0;
                for i in 0..shown {
                    let m = mons[i];
                    let mx = mx0 + i as f32 * (mw + gap);
                    let active = i == sel_idx;
                    canvas.fill_rounded_rect(mx, my, mw, 72.0, 8.0, if active { rgba(38, 86, 58, 0.42) } else { rgba(255, 255, 255, 0.04) });
                    canvas.draw_rounded_rect(mx, my, mw, 72.0, 8.0, if active { 1.6 } else { 1.0 }, if active { ThemeTokens::accent_green() } else { rgba(255, 255, 255, 0.12) });
                    if m.is_primary {
                        canvas.fill_rounded_rect(mx + mw - 42.0, my + 6.0, 34.0, 14.0, 5.0, rgba(34, 197, 94, 0.24));
                        canvas.draw_text("Main", mx + mw - 42.0, my + 6.0, 34.0, 14.0, 8.0, FontWeight::Bold, TextAlign::Center, false, ThemeTokens::accent_green());
                    }
                    canvas.draw_text(&format!("Display {}", i + 1), mx + 8.0, my + 20.0, mw - 16.0, 18.0, ThemeTokens::FONT_SM + 0.5, FontWeight::Bold, TextAlign::Center, false, ThemeTokens::text_primary());
                    canvas.draw_text(&format!("{}x{} · {} Hz", m.width(), m.height(), m.refresh_hz), mx + 6.0, my + 42.0, mw - 12.0, 15.0, 9.0, FontWeight::Normal, TextAlign::Center, false, ThemeTokens::text_secondary());
                    hits.push(SettingsHit { x: mx, y: my, w: mw, h: 72.0, action: SettingsAction::SelectDisplay(i) });
                }
            });
            y
        }
        2 => {
            canvas.draw_text("Your notch shows these pages in order. Drag to rearrange.", x + 6.0, y, w - 12.0, 18.0, 10.5, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_muted());
            y += 22.0;
            let enabled = &s.enabled_pages;
            let preview = crate::ui::pages::NotchRuntime::new(state, true);
            for visible in [true, false] {
                let rows: Vec<_> = if visible {
                    enabled.iter().map(|id| page_meta(id)).collect()
                } else {
                    ALL_PAGES.iter().copied().filter(|meta| !enabled.iter().any(|id| id == meta.id)).collect()
                };
                if rows.is_empty() { continue; }
                y = draw_group_label(canvas, x, y, if visible { "IN YOUR NOTCH" } else { "HIDDEN" });
                y = draw_group_bg(canvas, x, y, w, &vec![32.0; rows.len()], |ry, idx| {
                    let meta = rows[idx];
                    if visible {
                        if ui.dragged_page == Some(idx) {
                            canvas.fill_rounded_rect(x, ry, w, 32.0, 7.0, rgba(255, 255, 255, 0.1));
                        }
                        canvas.draw_text(&(idx + 1).to_string(), x + 6.0, ry, 18.0, 32.0, 12.0, FontWeight::Normal, TextAlign::Center, false, ThemeTokens::text_muted());
                        hits.push(SettingsHit { x, y: ry, w: w - 88.0, h: 32.0, action: SettingsAction::DragPage(idx) });
                        let arrow_x = x + w - 82.0;
                        for (up, allowed) in [(true, idx > 0), (false, idx + 1 < rows.len())] {
                            if allowed {
                                let ay = ry + if up { 0.0 } else { 16.0 };
                                canvas.draw_fluent_icon(if up { "\u{E70E}" } else { "\u{E70D}" }, arrow_x, ay, 28.0, 16.0, 8.0, ThemeTokens::text_secondary());
                                hits.push(SettingsHit { x: arrow_x, y: ay, w: 28.0, h: 16.0, action: if up { SettingsAction::PageMoveUp(idx) } else { SettingsAction::PageMoveDown(idx) } });
                            }
                        }
                    }
                    let px = x + 32.0;
                    canvas.fill_rounded_rect(px, ry + 4.0, 72.0, 24.0, 5.0, rgba(115, 109, 161, if visible { 0.85 } else { 0.45 }));
                    canvas.with_scaled_origin(px + 6.0, ry + 4.0, 0.15, || {
                        canvas.with_rect_clip(0.0, 0.0, 396.0, 146.0, || {
                            canvas.fill_rounded_rect(0.0, -10.0, 396.0, 156.0, 24.0, rgba(0, 0, 0, 1.0));
                            crate::render::draw_expanded_surface_at(canvas, state, &preview, meta.id, 0.0, 396.0, 172.0, true);
                        });
                    });
                    let title = if meta.id == "Todo" { "To-do" } else { meta.title };
                    canvas.draw_text(title, x + 116.0, ry, w - 208.0, 32.0, 12.5, FontWeight::Normal, TextAlign::Left, false, if visible { ThemeTokens::text_primary() } else { ThemeTokens::text_secondary() });
                    draw_toggle_pill(canvas, x + w - 50.0, ry + 5.0, visible);
                    if !visible || enabled.len() > 1 {
                        hits.push(SettingsHit { x: x + w - 52.0, y: ry, w: 48.0, h: 32.0, action: SettingsAction::PageToggle(meta.id.into()) });
                    }
                });
                y += 10.0;
            }
            y
        }
        3 => {
            y = draw_group_label(canvas, x, y, "Notch style");
            y = draw_group_bg(canvas, x, y, w, &[150.0, 48.0, 40.0], |ry, idx| match idx {
                0 => {
                    let cw = (w - 32.0) * 0.5;
                    draw_style_preview_card(canvas, x + 10.0, ry + 8.0, cw, 132.0, "Classic", "Joined to the top edge", s.notch_style == "Classic", true);
                    hits.push(SettingsHit { x: x + 10.0, y: ry + 10.0, w: cw, h: 132.0, action: SettingsAction::SetStyle("Classic".into()) });
                    draw_style_preview_card(canvas, x + 22.0 + cw, ry + 8.0, cw, 132.0, "Floating", "Floats just below the top edge", s.notch_style == "Floating", false);
                    hits.push(SettingsHit { x: x + 22.0 + cw, y: ry + 10.0, w: cw, h: 132.0, action: SettingsAction::SetStyle("Floating".into()) });
                }
                1 => draw_toggle_inner(canvas, x, ry, w, 48.0, "Glass", "Frosted glass behind the open notch", s.frosted_glass, SettingsAction::ToggleFrostedGlass, hits),
                _ => {
                    canvas.draw_text("Glass tint", x + 14.0, ry, w - 210.0, 48.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    draw_inline_stepper(canvas, x + w - 134.0, ry + 9.0,
                        &format!("{}%", s.glass_tint),
                        SettingsAction::SetGlassTint(s.glass_tint.saturating_sub(5)),
                        SettingsAction::SetGlassTint(s.glass_tint.saturating_add(5)), hits);
                }
            });
            y += 10.0;

            y = draw_group_label(canvas, x, y, "Notch");
            y = draw_group_bg(canvas, x, y, w, &[40.0, 48.0], |ry, idx| match idx {
                0 => {
                    canvas.draw_text("Open the notch", x + 14.0, ry, w - 170.0, 40.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    draw_segmented_track(canvas, x + w - 114.0, ry + 9.0, 100.0, 22.0, &[("Hover", "Hover"), ("Click", "Click")], &s.open_trigger, |t| SettingsAction::SetTrigger(t.into()), hits);
                }
                _ => draw_toggle_inner(canvas, x, ry, w, 48.0, "Page icons", "Show page icons when you hover the page dots", s.show_page_icons_on_hover, SettingsAction::TogglePageIcons, hits),
            });
            y += 10.0;

            y = draw_group_label(canvas, x, y, "Motion");
            y = draw_group_bg(canvas, x, y, w, &[40.0, 48.0], |ry, idx| match idx {
                0 => {
                    canvas.draw_text("Animation speed", x + 14.0, ry, w - 170.0, 40.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    draw_segmented_track(canvas, x + w - 114.0, ry + 9.0, 100.0, 22.0, &[("Normal", "Normal"), ("Fast", "Fast")], &s.animation_speed, |t| SettingsAction::SetAnimSpeed(t.into()), hits);
                }
                _ => draw_toggle_inner(canvas, x, ry, w, 48.0, "Motion blur", "Content sharpens as the notch opens", s.motion_blur, SettingsAction::ToggleMotionBlur, hits),
            });
            y
        }
        4 => {
            y = draw_group_label(canvas, x, y, "Lyrics");
            let off_tag = if s.lyrics_lead_sec < 0.1 { "0" } else if s.lyrics_lead_sec < 0.45 { "0.3" } else if s.lyrics_lead_sec < 0.8 { "0.6" } else { "1" };
            y = draw_group_bg(canvas, x, y, w, &[48.0, 84.0], |ry, idx| match idx {
                0 => draw_toggle_inner(canvas, x, ry, w, 48.0, "Show lyrics", "From LRCLIB, a community-contributed lyrics database", s.show_lyrics, SettingsAction::ToggleShowLyrics, hits),
                _ => {
                    canvas.draw_text("Show lyrics earlier", x + 14.0, ry + 10.0, w - 28.0, 18.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    canvas.draw_text("Useful if lyrics feel slightly behind the music", x + 14.0, ry + 28.0, w - 28.0, 15.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_muted());
                    draw_segmented_track(
                        canvas,
                        x + 14.0,
                        ry + 50.0,
                        w - 28.0,
                        22.0,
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
            y = draw_group_bg(canvas, x, y, w, &[48.0], |ry, _| {
                draw_toggle_inner(canvas, x, ry, w, 48.0, "Show Widgets page", "Two customizable widgets side-by-side", wid_on, SettingsAction::ToggleWidgetsPage, hits);
            });
            y += 12.0;

            y = draw_group_label(canvas, x, y, "Choose widgets");
            let slot_tag = if ui.widget_slot_right { "Right" } else { "Left" };
            canvas.fill_rounded_rect(x, y, w, 220.0, 10.0, ThemeTokens::card_bg());
            draw_segmented_track(canvas, x + 14.0, y + 6.0, 126.0, 22.0, &[("Left", "Left"), ("Right", "Right")], slot_tag, |t| SettingsAction::SetWidgetSlot(t == "Right"), hits);
            let active_choice = if ui.widget_slot_right { &s.right_widget } else { &s.left_widget };
            let cw = (w - 32.0) / 5.0;
            for (i, choice) in WIDGET_CHOICES.iter().enumerate() {
                let cx = x + 10.0 + (i % 5) as f32 * (cw + 3.0);
                let cy = y + 34.0 + (i / 5) as f32 * 86.0;
                canvas.fill_rounded_rect(cx, cy, cw, 80.0, 9.0, ThemeTokens::card_bg());
                draw_widget_preview(canvas, state, choice, cx + 4.0, cy + 5.0, cw - 8.0);
                if active_choice == *choice {
                    canvas.draw_rounded_rect(cx, cy, cw, 80.0, 9.0, 1.6, ThemeTokens::accent_blue());
                }
                for (slot, assigned, offset) in [("L", &s.left_widget, 4.0), ("R", &s.right_widget, if s.left_widget == s.right_widget { 21.0 } else { 4.0 })] {
                    if assigned == *choice {
                        let bx = cx + cw - 14.0 - offset;
                        canvas.fill_circle(bx + 7.0, cy + 10.0, 7.0, rgba(10, 110, 208, 1.0));
                        canvas.draw_text(slot, bx, cy + 3.0, 14.0, 14.0, 9.0, FontWeight::Bold, TextAlign::Center, false, ThemeTokens::text_primary());
                    }
                }
                canvas.draw_text(choice, cx + 3.0, cy + 49.0, cw - 6.0, 25.0, 10.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                hits.push(SettingsHit { x: cx, y: cy, w: cw, h: 80.0, action: SettingsAction::SelectWidget((*choice).into()) });
            }
            y += 230.0;

            let cd_name = COUNTDOWN_EVENTS
                .get(s.widget_countdown_event as usize)
                .copied()
                .unwrap_or("Ramadan");
            y = draw_group_label(canvas, x, y, "Options");
            y = draw_group_bg(canvas, x, y, w, &[44.0, 44.0, 44.0], |ry, idx| match idx {
                0 => draw_cycle_inner(canvas, x, ry, w, 44.0, "World clock, first city", "", &s.world_clock_city1, SettingsAction::CycleWorldCity1, hits),
                1 => draw_cycle_inner(canvas, x, ry, w, 44.0, "World clock, second city", "", &s.world_clock_city2, SettingsAction::CycleWorldCity2, hits),
                _ => draw_cycle_inner(canvas, x, ry, w, 44.0, "Countdown to", "", cd_name, SettingsAction::CycleCountdownEvent, hits),
            });
            y
        }
        7 => {
            y = draw_group_label(canvas, x, y, "Gemini");
            let has_key = !s.gemini_api_key.trim().is_empty();
            let key_sub = if !ui.api_key_status.is_empty() {
                ui.api_key_status.clone()
            } else if has_key {
                let tail: String = s.gemini_api_key.chars().rev().take(6).collect::<String>().chars().rev().collect();
                format!("Key saved (••••{tail})")
            } else {
                "Free key: aistudio.google.com".into()
            };
            let status_col = if ui.api_key_status == "Connected" {
                ThemeTokens::accent_green()
            } else if ui.api_key_status.starts_with("Checking") || ui.api_key_status.is_empty() {
                ThemeTokens::text_muted()
            } else {
                ThemeTokens::accent_amber()
            };
            y = draw_group_bg(canvas, x, y, w, &[56.0, 48.0, 48.0], |ry, idx| match idx {
                0 => {
                    canvas.draw_text("Gemini API key", x + 14.0, ry + 8.0, w - 180.0, 18.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    canvas.draw_text(&key_sub, x + 14.0, ry + 27.0, w - 180.0, 16.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, status_col);
                    draw_action_pill(canvas, x + w - 156.0, ry + 15.0, 74.0, 26.0, "Paste key", rgba(10, 132, 255, 0.9), ThemeTokens::text_primary());
                    hits.push(SettingsHit { x: x + w - 156.0, y: ry + 15.0, w: 74.0, h: 26.0, action: SettingsAction::PasteGeminiKey });
                    draw_action_pill(canvas, x + w - 76.0, ry + 15.0, 62.0, 26.0, "Remove", rgba(255, 255, 255, if has_key { 0.09 } else { 0.04 }), if has_key { ThemeTokens::accent_rose() } else { ThemeTokens::text_muted() });
                    if has_key {
                        hits.push(SettingsHit { x: x + w - 76.0, y: ry + 15.0, w: 62.0, h: 26.0, action: SettingsAction::ClearGeminiKey });
                    }
                }
                1 => {
                    canvas.draw_text("Need a free Gemini API key?", x + 14.0, ry, w - 140.0, 48.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    draw_action_pill(canvas, x + w - 110.0, ry + 11.0, 96.0, 26.0, "Get API key", rgba(255, 255, 255, 0.10), ThemeTokens::text_primary());
                    hits.push(SettingsHit { x: x + w - 110.0, y: ry + 11.0, w: 96.0, h: 26.0, action: SettingsAction::OpenApiKeyUrl });
                }
                _ => {
                    canvas.draw_text("Ask Intip & 27-Language Translator", x + 14.0, ry, w - 140.0, 48.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    draw_action_pill(canvas, x + w - 110.0, ry + 11.0, 96.0, 26.0, "Open Ask", rgba(255, 255, 255, 0.10), ThemeTokens::text_primary());
                    hits.push(SettingsHit { x: x + w - 110.0, y: ry + 11.0, w: 96.0, h: 26.0, action: SettingsAction::OpenAskInNotch });
                }
            });
            y += 14.0;
            y = draw_group_label(canvas, x, y, "Shortcuts & Privacy");
            y = draw_group_bg(canvas, x, y, w, &[46.0, 46.0], |ry, idx| match idx {
                0 => {
                    canvas.draw_text("Shortcut", x + 14.0, ry, w - 160.0, 46.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    canvas.draw_text("Ctrl + Alt + Space", x + w - 150.0, ry, 136.0, 46.0, ThemeTokens::FONT_SM, FontWeight::Normal, TextAlign::Right, false, ThemeTokens::text_muted());
                }
                _ => {
                    canvas.draw_text("Privacy", x + 14.0, ry + 7.0, w - 28.0, 16.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    canvas.draw_text("API key stored locally with Windows DPAPI encryption", x + 14.0, ry + 24.0, w - 28.0, 15.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_muted());
                }
            });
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
            y += 14.0;
            let active_prov = crate::services::detect_microsoft_notes_provider(&s.notes_provider);
            y = draw_group_label(canvas, x, y, "Microsoft Notes");
            y = draw_group_bg(canvas, x, y, w, &[48.0, 48.0], |ry, idx| match idx {
                0 => {
                    canvas.draw_text("Sync source", x + 14.0, ry + 8.0, w - 256.0, 18.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    canvas.draw_text(&format!("Active: {}", crate::services::provider_display_name(active_prov)), x + 14.0, ry + 26.0, w - 256.0, 15.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_muted());
                    draw_segmented_track(
                        canvas,
                        x + w - 242.0,
                        ry + 11.0,
                        228.0,
                        26.0,
                        &[("Auto", "Auto"), ("OneNote", "OneNote"), ("StickyNotes", "Sticky"), ("Local", "Local")],
                        &s.notes_provider,
                        |t| SettingsAction::SetNotesProvider(t.into()),
                        hits,
                    );
                }
                _ => draw_toggle_inner(canvas, x, ry, w, 48.0, "Auto-sync Microsoft Notes", "Keep split To-do notes synced with OneNote / Sticky Notes", s.notes_auto_sync, SettingsAction::ToggleNotesAutoSync, hits),
            });
            y
        }
        9 => {
            y = draw_group_label(canvas, x, y, "Durations");
            y = draw_group_bg(canvas, x, y, w, &[40.0, 40.0, 40.0], |ry, idx| match idx {
                0 => {
                    canvas.draw_text("Focus", x + 14.0, ry, w - 160.0, 40.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    draw_inline_stepper(canvas, x + w - 134.0, ry + 7.0, &format!("{} min", s.pomodoro_work_min), SettingsAction::AdjPomoWork(-5), SettingsAction::AdjPomoWork(5), hits);
                }
                1 => {
                    canvas.draw_text("Short break", x + 14.0, ry, w - 160.0, 40.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    draw_inline_stepper(canvas, x + w - 134.0, ry + 7.0, &format!("{} min", s.pomodoro_short_min), SettingsAction::AdjPomoShort(-1), SettingsAction::AdjPomoShort(1), hits);
                }
                _ => {
                    canvas.draw_text("Long break", x + 14.0, ry, w - 160.0, 40.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    draw_inline_stepper(canvas, x + w - 134.0, ry + 7.0, &format!("{} min", s.pomodoro_long_min), SettingsAction::AdjPomoLong(-5), SettingsAction::AdjPomoLong(5), hits);
                }
            });
            y
        }
        10 => {
            y = draw_group_label(canvas, x, y, "Reminders");
            y = draw_group_bg(canvas, x, y, w, &[50.0, 44.0], |ry, idx| match idx {
                0 => draw_toggle_inner(canvas, x, ry, w, 50.0, "Water reminders", "Spread across your active hours", s.water_reminder_enabled, SettingsAction::ToggleWaterReminder, hits),
                _ => {
                    canvas.draw_text("Remind every", x + 14.0, ry, w - 160.0, 44.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    draw_inline_stepper(canvas, x + w - 134.0, ry + 9.0, &format!("{} min", s.water_reminder_min), SettingsAction::AdjWaterInterval(-15), SettingsAction::AdjWaterInterval(15), hits);
                }
            });
            y += 12.0;
            y = draw_group_label(canvas, x, y, "Hydration plan");
            let goal_tag = format!("{:.1}", s.water_goal_liters);
            y = draw_group_bg(canvas, x, y, w, &[44.0, 44.0, 44.0, 44.0, 44.0], |ry, idx| match idx {
                0 => {
                    canvas.draw_text("Daily goal", x + 14.0, ry, w - 220.0, 44.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    draw_segmented_track(canvas, x + w - 208.0, ry + 9.0, 194.0, 26.0, &[("1.5", "1.5 L"), ("2.0", "2 L"), ("2.5", "2.5 L"), ("3.0", "3 L")], &goal_tag, |t| SettingsAction::SetWaterGoal(t.parse().unwrap_or(2.0)), hits);
                }
                1 => {
                    canvas.draw_text("Bottle size", x + 14.0, ry, w - 160.0, 44.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    draw_inline_stepper(canvas, x + w - 134.0, ry + 9.0, &format!("{} ml", s.water_bottle_ml), SettingsAction::AdjWaterCup(-50), SettingsAction::AdjWaterCup(50), hits);
                }
                2 => {
                    canvas.draw_text("Drink size", x + 14.0, ry, w - 160.0, 44.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    draw_inline_stepper(canvas, x + w - 134.0, ry + 9.0, &format!("{} ml", s.water_drink_ml), SettingsAction::AdjWaterDrink(-50), SettingsAction::AdjWaterDrink(50), hits);
                }
                3 => {
                    canvas.draw_text("Active from", x + 14.0, ry, w - 160.0, 44.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    draw_inline_stepper(canvas, x + w - 134.0, ry + 9.0, &format!("{:02}:00", s.water_active_from_hour), SettingsAction::AdjWaterFromHour(-1), SettingsAction::AdjWaterFromHour(1), hits);
                }
                _ => {
                    canvas.draw_text("Active until", x + 14.0, ry, w - 160.0, 44.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    draw_inline_stepper(canvas, x + w - 134.0, ry + 9.0, &format!("{:02}:00", s.water_active_until_hour), SettingsAction::AdjWaterUntilHour(-1), SettingsAction::AdjWaterUntilHour(1), hits);
                }
            });
            y += 12.0;
            y = draw_group_label(canvas, x, y, "Today");
            let confirming = ui.water_reset_confirm_until.is_some_and(|t| t > Instant::now());
            y = draw_group_bg(canvas, x, y, w, &[44.0], |ry, _| {
                canvas.draw_text("Today's progress", x + 14.0, ry, w - 170.0, 44.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                let lbl = if confirming { "Click again to reset" } else { "Reset" };
                let bw = if confirming { 138.0 } else { 64.0 };
                draw_action_pill(canvas, x + w - bw - 12.0, ry + 9.0, bw, 26.0, lbl, if confirming { rgba(244, 63, 94, 0.25) } else { rgba(255, 255, 255, 0.08) }, ThemeTokens::accent_rose());
                hits.push(SettingsHit { x: x + w - bw - 12.0, y: ry + 9.0, w: bw, h: 26.0, action: SettingsAction::ResetWaterToday });
            });
            y
        }
        11 => {
            let prayer_on = s.enabled_pages.iter().any(|p| p.eq_ignore_ascii_case("Prayer"));
            y = draw_group_bg(canvas, x, y, w, &[44.0, 44.0, 44.0], |ry, idx| match idx {
                0 => draw_toggle_inner(canvas, x, ry, w, 44.0, "Show Prayer page", "", prayer_on, SettingsAction::TogglePrayerPage, hits),
                1 => {
                    canvas.draw_text("Location", x + 14.0, ry, w - 190.0, 44.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    let loc_tag = if s.use_auto_location { "Auto" } else { "City" };
                    draw_segmented_track(canvas, x + w - 172.0, ry + 9.0, 158.0, 26.0, &[("Auto", "Automatic"), ("City", "Pick a city")], loc_tag, |t| SettingsAction::SetAutoLocation(t == "Auto"), hits);
                }
                _ => draw_cycle_inner(canvas, x, ry, w, 44.0, "Calculation method", "", &s.prayer_method, SettingsAction::CyclePrayerMethod, hits),
            });
            y += 10.0;

            // Searchable 84-city picker
            y = draw_group_label(canvas, x, y, &format!("City ({})", s.prayer_city));
            let q = ui.prayer_search.trim().to_lowercase();
            let matches: Vec<usize> = PRAYER_CITIES
                .iter()
                .enumerate()
                .filter(|(_, c)| {
                    q.is_empty()
                        || c.name.to_lowercase().contains(&q)
                        || c.province.to_lowercase().contains(&q)
                })
                .map(|(i, _)| i)
                .take(4)
                .collect();
            let list_rows = matches.len().max(1);
            let mut heights = vec![38.0];
            heights.extend(std::iter::repeat(30.0).take(list_rows));
            y = draw_group_bg(canvas, x, y, w, &heights, |ry, idx| {
                if idx == 0 {
                    let sborder = if ui.prayer_search_focused { ThemeTokens::accent_blue() } else { rgba(255, 255, 255, 0.14) };
                    canvas.fill_rounded_rect(x + 10.0, ry + 6.0, w - 20.0, 26.0, 7.0, rgba(255, 255, 255, 0.06));
                    canvas.draw_rounded_rect(x + 10.0, ry + 6.0, w - 20.0, 26.0, 7.0, 1.0, sborder);
                    let ph = if ui.prayer_search.is_empty() { "Search city or province" } else { ui.prayer_search.as_str() };
                    canvas.draw_text(ph, x + 18.0, ry + 6.0, w - 36.0, 26.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, if ui.prayer_search.is_empty() { ThemeTokens::text_muted() } else { ThemeTokens::text_primary() });
                    hits.push(SettingsHit { x: x + 10.0, y: ry + 6.0, w: w - 20.0, h: 26.0, action: SettingsAction::FocusPrayerSearch });
                } else if matches.is_empty() {
                    canvas.draw_text("No cities found", x + 14.0, ry, w - 28.0, 30.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Center, false, ThemeTokens::text_muted());
                } else {
                    let ci = matches[idx - 1];
                    let c = PRAYER_CITIES[ci];
                    let active = c.name.eq_ignore_ascii_case(&s.prayer_city);
                    let tz_tag = if c.tz_hours >= 9.0 { "WIT" } else if c.tz_hours >= 8.0 { "WITA" } else { "WIB" };
                    let lbl = format!("{} · {} ({tz_tag})", c.name, c.province);
                    canvas.draw_text(&lbl, x + 14.0, ry, w - 76.0, 30.0, ThemeTokens::FONT_XS + 0.5, if active { FontWeight::SemiBold } else { FontWeight::Normal }, TextAlign::Left, false, if active { ThemeTokens::accent_green() } else { ThemeTokens::text_primary() });
                    if active {
                        canvas.draw_fluent_icon(icons::CHECK, x + w - 30.0, ry + 5.0, 20.0, 20.0, 10.0, ThemeTokens::accent_green());
                    }
                    hits.push(SettingsHit { x, y: ry, w, h: 30.0, action: SettingsAction::SelectPrayerCity(ci) });
                }
            });
            y += 10.0;

            y = draw_group_label(canvas, x, y, "Adjust times (min)");
            let p_names = ["Subuh", "Dzuhur", "Ashar", "Maghrib", "Isya"];
            y = draw_group_bg(canvas, x, y, w, &[36.0, 36.0, 36.0, 36.0, 36.0], |ry, idx| {
                canvas.draw_text(p_names[idx], x + 14.0, ry, w - 160.0, 36.0, ThemeTokens::FONT_XS + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                let val_str = if s.prayer_shifts[idx] > 0 { format!("+{}m", s.prayer_shifts[idx]) } else { format!("{}m", s.prayer_shifts[idx]) };
                draw_inline_stepper(canvas, x + w - 134.0, ry + 5.0, &val_str, SettingsAction::AdjPrayerShift(idx, -1), SettingsAction::AdjPrayerShift(idx, 1), hits);
            });
            y += 10.0;
            y = draw_group_label(canvas, x, y, "Reminders & playback");
            y = draw_group_bg(canvas, x, y, w, &[44.0, 44.0, 44.0], |ry, idx| match idx {
                0 => draw_toggle_inner(canvas, x, ry, w, 44.0, "At prayer time", "", s.prayer_alert_at_time, SettingsAction::TogglePrayerAlert, hits),
                1 => draw_toggle_inner(canvas, x, ry, w, 44.0, "10 minutes before", "", s.prayer_alert_10m_before, SettingsAction::TogglePrayerEarly, hits),
                _ => draw_toggle_inner(canvas, x, ry, w, 44.0, "Pause media at prayer time", "", s.prayer_pause_media, SettingsAction::TogglePrayerPauseMedia, hits),
            });
            y
        }
        12 => {
            y = draw_group_label(canvas, x, y, "Shelf");
            y = draw_group_bg(canvas, x, y, w, &[48.0], |ry, _| {
                draw_toggle_inner(canvas, x, ry, w, 48.0, "Start with an empty Shelf", "Clear files from previous launches when Intip starts", s.start_with_empty_shelf, SettingsAction::ToggleEmptyShelf, hits);
            });
            y += 10.0;
            y = draw_group_label(canvas, x, y, "Clipboard history");
            y = draw_group_bg(canvas, x, y, w, &[48.0, 48.0, 48.0], |ry, idx| match idx {
                0 => draw_toggle_inner(canvas, x, ry, w, 48.0, "Clipboard history", "Keep copied text in the Shelf", s.clipboard_enabled, SettingsAction::ToggleClipboardHistory, hits),
                1 => {
                    canvas.draw_text("Keep up to", x + 14.0, ry + 10.0, w - 160.0, 18.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    canvas.draw_text("Older items are removed when the limit is reached", x + 14.0, ry + 28.0, w - 160.0, 15.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_muted());
                    draw_inline_stepper(canvas, x + w - 134.0, ry + 14.0, &format!("{} items", s.max_clipboard_items), SettingsAction::AdjClipLimit(-5), SettingsAction::AdjClipLimit(5), hits);
                }
                _ => draw_toggle_inner(canvas, x, ry, w, 48.0, "Remember after restart", "Keep unpinned items when you close Intip", s.remember_clipboard, SettingsAction::ToggleRememberClip, hits),
            });
            y += 10.0;
            y = draw_group_label(canvas, x, y, "Smart OCR");
            y = draw_group_bg(canvas, x, y, w, &[48.0], |ry, _| {
                canvas.draw_text("Copy text from screen", x + 14.0, ry + 10.0, w - 150.0, 18.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                canvas.draw_text("Select an area and copy its text", x + 14.0, ry + 28.0, w - 150.0, 15.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_muted());
                canvas.draw_text("Ctrl + Alt + T", x + w - 120.0, ry, 106.0, 48.0, ThemeTokens::FONT_SM, FontWeight::Normal, TextAlign::Right, false, ThemeTokens::text_muted());
                hits.push(SettingsHit { x, y: ry, w, h: 48.0, action: SettingsAction::LaunchOcr });
            });
            y
        }
        13 => {
            y = draw_group_label(canvas, x, y, "Indicators");
            y = draw_group_bg(canvas, x, y, w, &[40.0, 40.0, 40.0, 40.0], |ry, idx| match idx {
                0 => draw_toggle_inner(canvas, x, ry, w, 40.0, "Volume", "", s.hud_volume, SettingsAction::ToggleHudVolume, hits),
                1 => draw_toggle_inner(canvas, x, ry, w, 40.0, "Brightness", "", s.hud_brightness, SettingsAction::ToggleHudBrightness, hits),
                2 => draw_toggle_inner(canvas, x, ry, w, 40.0, "Caps Lock", "", s.hud_caps_lock, SettingsAction::ToggleCapsHud, hits),
                _ => draw_toggle_inner(canvas, x, ry, w, 40.0, "Input language", "", s.hud_input_lang, SettingsAction::ToggleHudInputLang, hits),
            });
            y += 10.0;
            y = draw_group_label(canvas, x, y, "Popups");
            y = draw_group_bg(canvas, x, y, w, &[40.0, 40.0, 40.0], |ry, idx| match idx {
                0 => draw_toggle_inner(canvas, x, ry, w, 40.0, "Battery", "", s.popup_battery, SettingsAction::TogglePopupBattery, hits),
                1 => draw_toggle_inner(canvas, x, ry, w, 40.0, "Wi-Fi", "", s.popup_wifi, SettingsAction::TogglePopupWifi, hits),
                _ => draw_toggle_inner(canvas, x, ry, w, 40.0, "Bluetooth headset", "", s.popup_bluetooth, SettingsAction::TogglePopupBluetooth, hits),
            });
            y
        }
        _ => {
            // About page overview
            let center_x = x + w * 0.5;
            canvas.fill_rounded_rect(center_x - 32.0, y + 12.0, 64.0, 64.0, 16.0, rgba(255, 255, 255, 0.90));
            canvas.fill_rounded_rect(center_x - 21.0, y + 25.0, 42.0, 38.0, 12.0, rgba(16, 18, 26, 1.0));
            draw_mascot(canvas, "Classic", center_x, y + 46.0, -100.0, -100.0, false, 1000);
            canvas.draw_text("Intip", x, y + 84.0, w, 24.0, 19.0, FontWeight::Bold, TextAlign::Center, false, ThemeTokens::text_primary());
            canvas.draw_text("Version 1.4.1", x, y + 109.0, w, 16.0, ThemeTokens::FONT_XS + 0.5, FontWeight::Normal, TextAlign::Center, false, ThemeTokens::text_muted());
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
        SettingsAction::SetIdleNotchView(v) => {
            s.idle_notch_view = match v.as_str() {
                "IHSG" | "Both" | "Clock" => v.clone(),
                _ => "Clock".into(),
            };
        }
        SettingsAction::ToggleAutoHideFs => s.auto_hide_fullscreen = !s.auto_hide_fullscreen,
        SettingsAction::ToggleReminderSounds => s.reminder_sounds = !s.reminder_sounds,
        SettingsAction::ToggleStartWithWindows => {
            let next = !s.start_with_windows;
            let _ = services::set_start_with_windows(next);
            s.start_with_windows = next;
        }
        SettingsAction::SetStatusRing(v) => s.status_ring_mode = v.clone(),
        SettingsAction::ToggleMascot => {
            s.mascot_type = if s.mascot_type == "None" { "Classic" } else { "None" }.into();
        }
        SettingsAction::SelectDisplay(i) => {
            let count = enumerate_monitors().len().max(1);
            s.selected_display_index = *i % count;
        }
        SettingsAction::SetStyle(v) => s.notch_style = v.clone(),
        SettingsAction::ToggleFrostedGlass => s.frosted_glass = !s.frosted_glass,
        SettingsAction::SetGlassTint(v) => s.glass_tint = (*v).clamp(10, 95),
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
            let idx = WORLD_CLOCK_CITIES.iter().position(|c| c.name == s.world_clock_city1).unwrap_or(0);
            s.world_clock_city1 = WORLD_CLOCK_CITIES[(idx + 1) % WORLD_CLOCK_CITIES.len()].name.into();
        }
        SettingsAction::CycleWorldCity2 => {
            let idx = WORLD_CLOCK_CITIES.iter().position(|c| c.name == s.world_clock_city2).unwrap_or(0);
            s.world_clock_city2 = WORLD_CLOCK_CITIES[(idx + 1) % WORLD_CLOCK_CITIES.len()].name.into();
        }
        SettingsAction::CycleCountdownEvent => {
            s.widget_countdown_event = (s.widget_countdown_event + 1) % 6;
            if let Some(title) = COUNTDOWN_EVENTS.get(s.widget_countdown_event as usize) {
                s.countdown_title = (*title).into();
            }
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
        SettingsAction::SetNotesProvider(p) => s.notes_provider = p.clone(),
        SettingsAction::ToggleNotesAutoSync => s.notes_auto_sync = !s.notes_auto_sync,
        SettingsAction::AdjPomoWork(d) => s.pomodoro_work_min = (s.pomodoro_work_min as i32 + d).clamp(5, 120) as u32,
        SettingsAction::AdjPomoShort(d) => s.pomodoro_short_min = (s.pomodoro_short_min as i32 + d).clamp(1, 30) as u32,
        SettingsAction::AdjPomoLong(d) => s.pomodoro_long_min = (s.pomodoro_long_min as i32 + d).clamp(5, 60) as u32,
        SettingsAction::ToggleWaterReminder => s.water_reminder_enabled = !s.water_reminder_enabled,
        SettingsAction::SetWaterGoal(g) => s.water_goal_liters = *g,
        SettingsAction::AdjWaterCup(d) => {
            s.water_bottle_ml = (s.water_bottle_ml as i32 + d).clamp(100, 1500) as u32;
            s.water_in_bottle_ml = s.water_in_bottle_ml.min(s.water_bottle_ml);
        }
        SettingsAction::AdjWaterDrink(d) => {
            s.water_drink_ml = (s.water_drink_ml as i32 + d).clamp(50, 500) as u32;
        }
        SettingsAction::AdjWaterInterval(d) => {
            s.water_reminder_min = (s.water_reminder_min as i32 + d).clamp(15, 180) as u32;
        }
        SettingsAction::AdjWaterFromHour(d) => {
            let max_h = (s.water_active_until_hour as i32 - 1).clamp(0, 22);
            s.water_active_from_hour = (s.water_active_from_hour as i32 + d).clamp(0, max_h) as u8;
        }
        SettingsAction::AdjWaterUntilHour(d) => {
            let min_h = (s.water_active_from_hour as i32 + 1).clamp(1, 23);
            s.water_active_until_hour = (s.water_active_until_hour as i32 + d).clamp(min_h, 23) as u8;
        }
        SettingsAction::ResetWaterToday => {
            s.water_consumed_ml = 0;
            s.water_in_bottle_ml = s.water_bottle_ml;
            s.water_refills_today = 0;
        }
        SettingsAction::TogglePrayerPage => toggle_page_membership(&mut s.enabled_pages, "Prayer"),
        SettingsAction::SetAutoLocation(auto) => s.use_auto_location = *auto,
        SettingsAction::SelectPrayerCity(idx) => {
            if let Some(c) = PRAYER_CITIES.get(*idx) {
                s.prayer_city = c.name.into();
                s.prayer_lat = c.lat;
                s.prayer_lon = c.lon;
                s.prayer_method = c.method.into();
                s.use_auto_location = false;
            }
        }
        SettingsAction::CyclePrayerMethod => {
            let idx = PRAYER_METHODS.iter().position(|m| *m == s.prayer_method).unwrap_or(0);
            s.prayer_method = PRAYER_METHODS[(idx + 1) % PRAYER_METHODS.len()].into();
        }
        SettingsAction::AdjPrayerShift(idx, d) => {
            if *idx < 5 {
                s.prayer_shifts[*idx] = (s.prayer_shifts[*idx] as i32 + *d as i32).clamp(-30, 30) as i8;
            }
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
        SettingsAction::ToggleClipboardHistory => s.clipboard_enabled = !s.clipboard_enabled,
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
    canvas.draw_text(label, x + 6.0, y, 280.0, 16.0, ThemeTokens::FONT_XS + 0.5, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_muted());
    y + 18.0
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
    canvas.fill_rounded_rect(tx, ty, 38.0, 22.0, 11.0, if on { ThemeTokens::accent_green() } else { ThemeTokens::pill_bg_active() });
    if !on {
        canvas.draw_rounded_rect(tx, ty, 38.0, 22.0, 11.0, 1.0, ThemeTokens::card_border());
    }
    canvas.fill_circle(if on { tx + 27.0 } else { tx + 11.0 }, ty + 11.0, 8.5, ThemeTokens::text_primary());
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
        canvas.draw_text(title, x + 14.0, y, w - 76.0, h, ThemeTokens::FONT_BASE, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_primary());
    } else {
        canvas.draw_text(title, x + 14.0, y + (h - 34.0) * 0.5, w - 76.0, 18.0, ThemeTokens::FONT_BASE, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_primary());
        canvas.draw_text(sub, x + 14.0, y + (h - 34.0) * 0.5 + 18.0, w - 76.0, 16.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_muted());
    }
    draw_toggle_pill(canvas, x + w - 52.0, y + (h - 22.0) * 0.5, on);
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
    canvas.fill_rounded_rect(x, y, w, h, ThemeTokens::RADIUS_SM + 1.0, ThemeTokens::card_bg());
    canvas.draw_rounded_rect(x, y, w, h, ThemeTokens::RADIUS_SM + 1.0, 1.0, ThemeTokens::card_border());
    let seg_w = w / (items.len().max(1) as f32);
    for (i, (tag, label)) in items.iter().enumerate() {
        let sx = x + i as f32 * seg_w;
        let act = *tag == active_tag;
        if act {
            canvas.fill_rounded_rect(sx + 2.0, y + 2.0, seg_w - 4.0, h - 4.0, ThemeTokens::RADIUS_SM, ThemeTokens::pill_bg_active());
            canvas.draw_rounded_rect(sx + 2.0, y + 2.0, seg_w - 4.0, h - 4.0, ThemeTokens::RADIUS_SM, 1.0, ThemeTokens::accent_blue_border());
        }
        canvas.draw_text(
            label,
            sx,
            y,
            seg_w,
            h,
            ThemeTokens::FONT_SM,
            FontWeight::SemiBold,
            TextAlign::Center,
            false,
            if act { ThemeTokens::text_primary() } else { ThemeTokens::text_secondary() },
        );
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
    canvas.fill_rounded_rect(x, y, 26.0, 26.0, ThemeTokens::RADIUS_SM, ThemeTokens::pill_bg());
    canvas.draw_rounded_rect(x, y, 26.0, 26.0, ThemeTokens::RADIUS_SM, 1.0, ThemeTokens::card_border());
    canvas.draw_text("−", x, y, 26.0, 26.0, ThemeTokens::FONT_BASE, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_primary());
    hits.push(SettingsHit { x, y, w: 26.0, h: 26.0, action: dec });

    canvas.draw_text(value, x + 28.0, y, 64.0, 26.0, ThemeTokens::FONT_SM, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_primary());

    canvas.fill_rounded_rect(x + 94.0, y, 26.0, 26.0, ThemeTokens::RADIUS_SM, ThemeTokens::pill_bg());
    canvas.draw_rounded_rect(x + 94.0, y, 26.0, 26.0, ThemeTokens::RADIUS_SM, 1.0, ThemeTokens::card_border());
    canvas.draw_text("+", x + 94.0, y, 26.0, 26.0, ThemeTokens::FONT_BASE, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_primary());
    hits.push(SettingsHit { x: x + 94.0, y, w: 26.0, h: 26.0, action: inc });
}

fn draw_action_pill(canvas: &D2dCanvas<'_>, x: f32, y: f32, w: f32, h: f32, label: &str, bg: D2D1_COLOR_F, fg: D2D1_COLOR_F) {
    canvas.fill_rounded_rect(x, y, w, h, ThemeTokens::RADIUS_SM + 2.0, bg);
    canvas.draw_text(label, x, y, w, h, ThemeTokens::FONT_SM, FontWeight::SemiBold, TextAlign::Center, false, fg);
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

    fn render_tab_hits(state: &AppState, tab: usize) -> Vec<SettingsHit> {
        unsafe {
            let _ = windows::Win32::System::WinRT::RoInitialize(
                windows::Win32::System::WinRT::RO_INIT_SINGLETHREADED,
            );
        }
        let ui = SettingsUiState::default();
        let gfx = GfxDevice::new().expect("GfxDevice");
        let (hits, _) = gfx
            .eval_canvas(SETTINGS_W, SETTINGS_H, |canvas| {
                draw_settings_canvas(canvas, state, tab, 0.0, &ui, None, None, SETTINGS_W, SETTINGS_H)
            })
            .expect("eval_canvas");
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
    fn widget_choices_has_9_symmetric_items_with_battery_and_water() {
        assert_eq!(WIDGET_CHOICES.len(), 9);
        assert!(WIDGET_CHOICES.contains(&"Battery"));
        assert!(WIDGET_CHOICES.contains(&"Water"));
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
                assert!(h.x >= 0.0 && h.y >= 0.0 && h.x + h.w <= SETTINGS_W && h.y + h.h <= SETTINGS_H, "tab {tab} hit out of bounds: {h:?}");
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

    #[test]
    fn prayer_search_filters_84_cities_and_empty_state() {
        assert_eq!(crate::services::prayer::PRAYER_CITIES.len(), 84);
        assert_eq!(crate::services::prayer::PRAYER_METHODS.len(), 15);
        unsafe {
            let _ = windows::Win32::System::WinRT::RoInitialize(
                windows::Win32::System::WinRT::RO_INIT_SINGLETHREADED,
            );
        }
        let gfx = GfxDevice::new().expect("GfxDevice");
        let st = AppState::default();

        let mut ui_match = SettingsUiState::default();
        ui_match.prayer_search = "Bandung".into();
        let (hits_match, _) = gfx
            .eval_canvas(SETTINGS_W, SETTINGS_H, |canvas| {
                draw_settings_canvas(canvas, &st, 11, 0.0, &ui_match, None, None, SETTINGS_W, SETTINGS_H)
            })
            .expect("eval_canvas prayer search");
        let city_hits: Vec<_> = hits_match
            .iter()
            .filter(|h| matches!(h.action, SettingsAction::SelectPrayerCity(_)))
            .collect();
        assert!(!city_hits.is_empty() && city_hits.len() <= 3);

        let mut ui_empty = SettingsUiState::default();
        ui_empty.prayer_search = "zzzz_no_city_match".into();
        let (hits_empty, _) = gfx
            .eval_canvas(SETTINGS_W, SETTINGS_H, |canvas| {
                draw_settings_canvas(canvas, &st, 11, 0.0, &ui_empty, None, None, SETTINGS_W, SETTINGS_H)
            })
            .expect("eval_canvas prayer empty");
        assert!(!hits_empty
            .iter()
            .any(|h| matches!(h.action, SettingsAction::SelectPrayerCity(_))));
        assert!(hits_empty.len() >= 16);
    }

    #[test]
    fn settings_654x556_controls_and_zero_pro_locks() {
        assert_eq!(SETTINGS_W, 654.0);
        assert_eq!(SETTINGS_H, 556.0);
        for tab in SIDEBAR_TABS {
            assert!(!tab.label.to_ascii_uppercase().contains("PRO"), "unexpected PRO badge on tab {}", tab.label);
        }
        for &w in WIDGET_CHOICES {
            assert!(!w.to_ascii_uppercase().contains("PRO"), "unexpected PRO badge on widget {w}");
        }
        let mut st = AppState::default();
        apply_settings_action(&mut st, &SettingsAction::SetGlassTint(72));
        assert_eq!(st.settings.glass_tint, 72);
        apply_settings_action(&mut st, &SettingsAction::SetGlassTint(250));
        assert_eq!(st.settings.glass_tint, 95);
        apply_settings_action(&mut st, &SettingsAction::SetGlassTint(1));
        assert_eq!(st.settings.glass_tint, 10);

        let hits = render_tab_hits(&st, 6);
        let widget_hits: Vec<_> = hits
            .iter()
            .filter(|h| matches!(h.action, SettingsAction::SelectWidget(_)))
            .collect();
        assert_eq!(widget_hits.len(), 9);
        let prev_cd = st.settings.widget_countdown_event;
        apply_settings_action(&mut st, &SettingsAction::CycleCountdownEvent);
        assert_eq!(st.settings.widget_countdown_event, (prev_cd + 1) % 6);
        apply_settings_action(&mut st, &SettingsAction::AdjPrayerShift(0, 2));
        assert_eq!(st.settings.prayer_shifts[0], 2);
        apply_settings_action(&mut st, &SettingsAction::AdjPrayerShift(0, -100));
        assert_eq!(st.settings.prayer_shifts[0], -30);
    }

    #[test]
    fn general_tab_idle_view_switches_clock_ihsg_both() {
        let mut st = AppState::default();
        assert_eq!(st.settings.idle_notch_view, "Clock");
        assert!(apply_settings_action(&mut st, &SettingsAction::SetIdleNotchView("IHSG".into())));
        assert_eq!(st.settings.idle_notch_view, "IHSG");
        assert!(st.settings.wants_live_ihsg());
        assert!(apply_settings_action(&mut st, &SettingsAction::SetIdleNotchView("Both".into())));
        assert_eq!(st.settings.idle_notch_view, "Both");
        assert!(st.settings.wants_live_ihsg());

        let hits = render_tab_hits(&st, 0);
        let view_hits: Vec<_> = hits
            .iter()
            .filter(|h| matches!(h.action, SettingsAction::SetIdleNotchView(_)))
            .collect();
        assert_eq!(view_hits.len(), 3, "Clock/IHSG/Both options must render in General tab");
    }
}
