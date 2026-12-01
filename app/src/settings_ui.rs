use crate::model::{page_meta, AppState, ALL_PAGES, WIDGET_CHOICES};
use crate::platform::gfx::{rgba, D2dCanvas, FontWeight, GfxDevice, TextAlign, WindowSwapSurface};
use crate::platform::window::{enumerate_monitors, selected_monitor};
use crate::services::{self, PRAYER_CITIES, PRAYER_METHODS, WORLD_CITIES};
use crate::ui::icons;
use crate::ui::theme::ThemeTokens;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;

#[derive(Debug, Clone)]
pub enum SettingsAction {
    SelectTab(usize),
    SetSize(String),
    ToggleMinimal,
    ToggleDateTime,
    ToggleAutoHideFs,
    ToggleReminderSounds,
    ToggleStartWithWindows,
    CycleStatusRing,
    CycleMascot,
    CycleDisplay,
    SetStyle(String),
    ToggleFrostedGlass,
    CycleGlassTint,
    SetTheme(String),
    SetTrigger(String),
    TogglePageIcons,
    SetAnimSpeed(String),
    ToggleMotionBlur,
    ToggleShowLyrics,
    CycleLyricsOffset,
    PageMoveUp(usize),
    PageMoveDown(usize),
    PageHide(String),
    PageShow(String),
    CycleLeftWidget,
    CycleRightWidget,
    CycleWorldCity1,
    CycleWorldCity2,
    AdjPomoWork(i32),
    AdjPomoShort(i32),
    AdjPomoLong(i32),
    SetWaterGoal(f32),
    CycleWaterCup,
    ToggleWaterReminder,
    ToggleWeekMonday,
    PasteIcalUrl,
    CyclePrayerCity,
    DetectAutoLocation,
    CyclePrayerMethod,
    TogglePrayerAlert,
    TogglePrayerEarly,
    TogglePrayerPauseMedia,
    ToggleEmptyShelf,
    CycleClipLimit,
    ToggleRememberClip,
    ToggleHudPills,
    ToggleCapsHud,
    ToggleMsgPreview,
    TestHud,
    LaunchOcr,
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

// Segoe Fluent Icons + Nusa-matched colored icon badges (zero emojis)
const SIDEBAR_TABS: &[SidebarTab] = &[
    SidebarTab { glyph: icons::SETTINGS, label: "General", badge_bg: (100, 116, 139) },
    SidebarTab { glyph: "\u{E80A}", label: "Pages", badge_bg: (59, 130, 246) },
    SidebarTab { glyph: "\u{E790}", label: "Appearance", badge_bg: (168, 85, 247) },
    SidebarTab { glyph: icons::MUSIC, label: "Music & Lyrics", badge_bg: (244, 63, 94) },
    SidebarTab { glyph: icons::WIDGETS, label: "Widgets", badge_bg: (99, 102, 241) },
    SidebarTab { glyph: icons::POMODORO, label: "Focus & Water", badge_bg: (249, 115, 22) },
    SidebarTab { glyph: icons::CALENDAR, label: "Calendar & Prayer", badge_bg: (34, 197, 94) },
    SidebarTab { glyph: "\u{E945}", label: "Shelf, Tools & HUD", badge_bg: (14, 165, 233) },
];

/// Renders the separate Settings window via unified WindowSwapSurface (D3D11 + D2D + DComp).
pub fn render_settings_window(
    surf: &WindowSwapSurface,
    gfx: &GfxDevice,
    state: &AppState,
    active_tab: usize,
    focused_hit_idx: Option<usize>,
    win_w: f32,
    win_h: f32,
) -> Vec<SettingsHit> {
    let res = surf.draw_and_present(gfx, ThemeTokens::settings_bg(), |canvas| {
        let mut hits = Vec::new();
        let side_w = 204.0;

        // Sidebar (#161618)
        canvas.fill_rounded_rect(0.0, 0.0, side_w, win_h, 0.0, ThemeTokens::settings_sidebar_bg());
        canvas.draw_line(side_w, 0.0, side_w, win_h, 1.0, rgba(255, 255, 255, 0.07));

        canvas.draw_text(
            "Intip",
            18.0,
            16.0,
            side_w - 28.0,
            22.0,
            ThemeTokens::FONT_LG,
            FontWeight::Bold,
            TextAlign::Left,
            false,
            ThemeTokens::text_primary(),
        );
        canvas.draw_text(
            "Native Rust - Free Open Source",
            18.0,
            38.0,
            side_w - 28.0,
            15.0,
            ThemeTokens::FONT_XS,
            FontWeight::Normal,
            TextAlign::Left,
            false,
            ThemeTokens::text_muted(),
        );

        let mut ny = 66.0;
        for (idx, tab) in SIDEBAR_TABS.iter().enumerate() {
            let active = idx == active_tab;
            if active {
                canvas.fill_rounded_rect(10.0, ny, side_w - 20.0, 32.0, 8.0, rgba(255, 255, 255, 0.11));
            }
            let (r, g, b) = tab.badge_bg;
            canvas.fill_rounded_rect(18.0, ny + 5.0, 22.0, 22.0, 5.0, rgba(r, g, b, 0.92));
            canvas.draw_fluent_icon(tab.glyph, 18.0, ny + 5.0, 22.0, 22.0, 11.5, rgba(255, 255, 255, 1.0));
            canvas.draw_text(
                tab.label,
                48.0,
                ny,
                side_w - 60.0,
                32.0,
                ThemeTokens::FONT_SM + 0.5,
                if active { FontWeight::SemiBold } else { FontWeight::Normal },
                TextAlign::Left,
                false,
                if active { ThemeTokens::text_primary() } else { ThemeTokens::text_secondary() },
            );
            hits.push(SettingsHit {
                x: 10.0,
                y: ny,
                w: side_w - 20.0,
                h: 32.0,
                action: SettingsAction::SelectTab(idx),
            });
            ny += 36.0;
        }

        let qy = win_h - 46.0;
        canvas.fill_rounded_rect(14.0, qy, side_w - 28.0, 30.0, 9.0, rgba(255, 255, 255, 0.08));
        canvas.draw_text(
            "Quit Intip",
            14.0,
            qy,
            side_w - 28.0,
            30.0,
            ThemeTokens::FONT_SM,
            FontWeight::SemiBold,
            TextAlign::Center,
            false,
            ThemeTokens::text_primary(),
        );
        hits.push(SettingsHit {
            x: 14.0,
            y: qy,
            w: side_w - 28.0,
            h: 30.0,
            action: SettingsAction::QuitApp,
        });

        let cx = side_w + 24.0;
        let cw = (win_w - side_w - 48.0).max(320.0);
        let cy = 18.0;
        let s = &state.settings;

        match active_tab {
            0 => {
                draw_header(canvas, cx, cy, cw, "General", "Notch size, startup behavior, status ring, and display refresh.");
                let mut y = cy + 52.0;

                canvas.fill_rounded_rect(cx, y, cw, 64.0, ThemeTokens::RADIUS_MD, rgba(255, 255, 255, 0.045));
                canvas.draw_text("Notch size", cx + 14.0, y + 8.0, 200.0, 18.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                let mut px = cx + 14.0;
                for sz in ["Auto", "100%", "115%", "130%", "150%"] {
                    let act = s.size_scale == sz;
                    draw_segment_pill(canvas, px, y + 32.0, 56.0, 24.0, sz, act);
                    hits.push(SettingsHit { x: px, y: y + 32.0, w: 56.0, h: 24.0, action: SettingsAction::SetSize(sz.into()) });
                    px += 62.0;
                }
                y += 72.0;

                y = draw_toggle_row(canvas, cx, y, cw, "Start with Windows", "Launch automatically when signing in to Windows", s.start_with_windows, SettingsAction::ToggleStartWithWindows, &mut hits);
                y = draw_toggle_row(canvas, cx, y, cw, "Minimal notch", "Smaller resting pill when nothing is playing", s.minimal_notch, SettingsAction::ToggleMinimal, &mut hits);
                y = draw_toggle_row(canvas, cx, y, cw, "Date & time", "Show date and clock beside the status ring", s.show_date_time, SettingsAction::ToggleDateTime, &mut hits);
                y = draw_toggle_row(canvas, cx, y, cw, "Hide in full screen", "Hide automatically over full-screen apps and games", s.auto_hide_fullscreen, SettingsAction::ToggleAutoHideFs, &mut hits);
                y = draw_toggle_row(canvas, cx, y, cw, "Reminder sounds", "Gentle synthesized chimes for Pomodoro, Water, and Prayer", s.reminder_sounds, SettingsAction::ToggleReminderSounds, &mut hits);
                y = draw_cycle_row(canvas, cx, y, cw, "Ring next to clock", "Cycle status ring source: Water / Tasks / Battery / None", &s.status_ring_mode, SettingsAction::CycleStatusRing, &mut hits);
                y = draw_cycle_row(canvas, cx, y, cw, "Notch mascot", "Optional vector mascot beside the equalizer", &s.mascot_type, SettingsAction::CycleMascot, &mut hits);

                let mon = selected_monitor(s.selected_display_index);
                let mons = enumerate_monitors();
                let disp_idx = (s.selected_display_index % mons.len().max(1)) + 1;
                let disp_lbl = format!("Display {disp_idx} - {} Hz", mon.refresh_hz);
                let _ = draw_cycle_row(canvas, cx, y, cw, "Monitor & refresh rate", "Adapts automatically to 60 / 120 / 144 / 165 Hz", &disp_lbl, SettingsAction::CycleDisplay, &mut hits);
            }
            1 => {
                draw_header(canvas, cx, cy, cw, "Pages", "Choose which pages appear in your notch and reorder them.");
                let mut y = cy + 50.0;
                canvas.draw_text("IN YOUR NOTCH", cx + 2.0, y, cw, 16.0, ThemeTokens::FONT_XS, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::accent_blue());
                y += 18.0;

                let enabled = &s.enabled_pages;
                for (idx, id) in enabled.iter().enumerate() {
                    let meta = page_meta(id);
                    canvas.fill_rounded_rect(cx, y, cw, 31.0, 9.0, rgba(255, 255, 255, 0.065));
                    canvas.draw_fluent_icon(icons::page_icon_glyph(id), cx + 10.0, y, 18.0, 31.0, 11.5, icons::page_accent_color(id));
                    canvas.draw_text(meta.title, cx + 34.0, y, 160.0, 31.0, ThemeTokens::FONT_SM, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                    if idx > 0 {
                        canvas.fill_rounded_rect(cx + cw - 118.0, y + 4.5, 24.0, 22.0, 7.0, rgba(255, 255, 255, 0.08));
                        canvas.draw_fluent_icon("\u{E74A}", cx + cw - 118.0, y + 4.5, 24.0, 22.0, 10.0, ThemeTokens::text_primary());
                        hits.push(SettingsHit { x: cx + cw - 118.0, y: y + 4.5, w: 24.0, h: 22.0, action: SettingsAction::PageMoveUp(idx) });
                    }
                    if idx + 1 < enabled.len() {
                        canvas.fill_rounded_rect(cx + cw - 90.0, y + 4.5, 24.0, 22.0, 7.0, rgba(255, 255, 255, 0.08));
                        canvas.draw_fluent_icon("\u{E74B}", cx + cw - 90.0, y + 4.5, 24.0, 22.0, 10.0, ThemeTokens::text_primary());
                        hits.push(SettingsHit { x: cx + cw - 90.0, y: y + 4.5, w: 24.0, h: 22.0, action: SettingsAction::PageMoveDown(idx) });
                    }
                    if enabled.len() > 1 {
                        draw_pill(canvas, cx + cw - 58.0, y + 4.5, 48.0, 22.0, "Hide", false);
                        hits.push(SettingsHit { x: cx + cw - 58.0, y: y + 4.5, w: 48.0, h: 22.0, action: SettingsAction::PageHide(id.clone()) });
                    }
                    y += 35.0;
                }

                y += 6.0;
                canvas.draw_text("HIDDEN PAGES", cx + 2.0, y, cw, 16.0, ThemeTokens::FONT_XS, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::text_muted());
                y += 18.0;
                for meta in ALL_PAGES {
                    if enabled.iter().any(|e| e.eq_ignore_ascii_case(meta.id)) {
                        continue;
                    }
                    if y + 32.0 > win_h - 10.0 {
                        break;
                    }
                    canvas.fill_rounded_rect(cx, y, cw, 30.0, 9.0, rgba(255, 255, 255, 0.035));
                    canvas.draw_fluent_icon(icons::page_icon_glyph(meta.id), cx + 10.0, y, 18.0, 30.0, 11.5, ThemeTokens::text_muted());
                    canvas.draw_text(meta.title, cx + 34.0, y, 180.0, 30.0, ThemeTokens::FONT_SM, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_secondary());
                    draw_pill(canvas, cx + cw - 66.0, y + 4.0, 56.0, 22.0, "+ Show", false);
                    hits.push(SettingsHit { x: cx + cw - 66.0, y: y + 4.0, w: 56.0, h: 22.0, action: SettingsAction::PageShow(meta.id.into()) });
                    y += 34.0;
                }
            }
            2 => {
                draw_header(canvas, cx, cy, cw, "Appearance", "Notch silhouette, glass material, theme palette, and spring speed.");
                let mut y = cy + 52.0;

                // Visual Notch Style Preview Cards (Classic concave vs Floating pill)
                let card_w = (cw - 10.0) * 0.5;
                draw_style_preview_card(canvas, cx, y, card_w, 72.0, "Classic", "Flush concave ears at screen top", s.notch_style == "Classic", true);
                hits.push(SettingsHit { x: cx, y, w: card_w, h: 72.0, action: SettingsAction::SetStyle("Classic".into()) });
                draw_style_preview_card(canvas, cx + card_w + 10.0, y, card_w, 72.0, "Floating", "Detached rounded pill below top edge", s.notch_style == "Floating", false);
                hits.push(SettingsHit { x: cx + card_w + 10.0, y, w: card_w, h: 72.0, action: SettingsAction::SetStyle("Floating".into()) });
                y += 80.0;

                canvas.fill_rounded_rect(cx, y, cw, 64.0, ThemeTokens::RADIUS_MD, rgba(255, 255, 255, 0.045));
                canvas.draw_text("Theme", cx + 14.0, y + 8.0, 200.0, 18.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                let mut px = cx + 14.0;
                for (tag, label) in [("Obsidian", "Obsidian"), ("FrostedGlass", "Frosted"), ("Midnight", "Midnight"), ("WarmSlate", "Warm Slate")] {
                    draw_segment_pill(canvas, px, y + 32.0, 96.0, 24.0, label, s.theme_style == tag);
                    hits.push(SettingsHit { x: px, y: y + 32.0, w: 96.0, h: 24.0, action: SettingsAction::SetTheme(tag.into()) });
                    px += 104.0;
                }
                y += 72.0;

                y = draw_toggle_row(canvas, cx, y, cw, "Frosted glass backdrop", "Real Windows HostBackdropBrush behind open notch", s.frosted_glass, SettingsAction::ToggleFrostedGlass, &mut hits);
                y = draw_cycle_row(canvas, cx, y, cw, "Glass tint", "Tint opacity when Frosted glass is active", &format!("{}%", s.glass_tint), SettingsAction::CycleGlassTint, &mut hits);
                y = draw_toggle_row(canvas, cx, y, cw, "Motion blur", "Smoothly sharpens as notch expands", s.motion_blur, SettingsAction::ToggleMotionBlur, &mut hits);
                y = draw_toggle_row(canvas, cx, y, cw, "Page icons on dot hover", "Expand page dots into icon bar on hover", s.show_page_icons_on_hover, SettingsAction::TogglePageIcons, &mut hits);

                canvas.fill_rounded_rect(cx, y, cw, 46.0, ThemeTokens::RADIUS_MD, rgba(255, 255, 255, 0.045));
                canvas.draw_text("Open trigger", cx + 14.0, y, 200.0, 46.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                draw_segment_pill(canvas, cx + cw - 146.0, y + 11.0, 64.0, 24.0, "Hover", s.open_trigger == "Hover");
                hits.push(SettingsHit { x: cx + cw - 146.0, y: y + 11.0, w: 64.0, h: 24.0, action: SettingsAction::SetTrigger("Hover".into()) });
                draw_segment_pill(canvas, cx + cw - 76.0, y + 11.0, 64.0, 24.0, "Click", s.open_trigger == "Click");
                hits.push(SettingsHit { x: cx + cw - 76.0, y: y + 11.0, w: 64.0, h: 24.0, action: SettingsAction::SetTrigger("Click".into()) });
                y += 52.0;

                canvas.fill_rounded_rect(cx, y, cw, 46.0, ThemeTokens::RADIUS_MD, rgba(255, 255, 255, 0.045));
                canvas.draw_text("Animation speed (1.35x Fast)", cx + 14.0, y, 240.0, 46.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                draw_segment_pill(canvas, cx + cw - 146.0, y + 11.0, 64.0, 24.0, "Normal", s.animation_speed == "Normal");
                hits.push(SettingsHit { x: cx + cw - 146.0, y: y + 11.0, w: 64.0, h: 24.0, action: SettingsAction::SetAnimSpeed("Normal".into()) });
                draw_segment_pill(canvas, cx + cw - 76.0, y + 11.0, 64.0, 24.0, "Fast", s.animation_speed == "Fast");
                hits.push(SettingsHit { x: cx + cw - 76.0, y: y + 11.0, w: 64.0, h: 24.0, action: SettingsAction::SetAnimSpeed("Fast".into()) });
            }
            3 => {
                draw_header(canvas, cx, cy, cw, "Music & Lyrics", "Live Windows SMTC playback controls and synced LRCLIB lyrics.");
                let mut y = cy + 54.0;
                y = draw_toggle_row(canvas, cx, y, cw, "Show synced lyrics", "Expand notch horizontally for synced lyrics panel", s.show_lyrics, SettingsAction::ToggleShowLyrics, &mut hits);
                let off_label = if s.lyrics_lead_sec < 0.1 { "Off".into() } else { format!("{:.1} s", s.lyrics_lead_sec) };
                let _ = draw_cycle_row(canvas, cx, y, cw, "Show lyrics earlier", "Lead compensation if synced lines feel late", &off_label, SettingsAction::CycleLyricsOffset, &mut hits);
            }
            4 => {
                draw_header(canvas, cx, cy, cw, "Widgets", "Pick the left and right cards on the Widgets page.");
                let mut y = cy + 54.0;
                y = draw_cycle_row(canvas, cx, y, cw, "Left widget", "Click to cycle widget choice", &s.left_widget, SettingsAction::CycleLeftWidget, &mut hits);
                y = draw_cycle_row(canvas, cx, y, cw, "Right widget", "Click to cycle widget choice", &s.right_widget, SettingsAction::CycleRightWidget, &mut hits);
                y = draw_cycle_row(canvas, cx, y, cw, "World clock, first city", "DST-accurate Windows dynamic time zone", &s.world_clock_city1, SettingsAction::CycleWorldCity1, &mut hits);
                let _ = draw_cycle_row(canvas, cx, y, cw, "World clock, second city", "DST-accurate Windows dynamic time zone", &s.world_clock_city2, SettingsAction::CycleWorldCity2, &mut hits);
            }
            5 => {
                draw_header(canvas, cx, cy, cw, "Focus & Water", "Customize Pomodoro intervals and daily hydration tracking.");
                let mut y = cy + 54.0;
                y = draw_stepper_row(canvas, cx, y, cw, "Focus duration", &format!("{} min", s.pomodoro_work_min), SettingsAction::AdjPomoWork(-5), SettingsAction::AdjPomoWork(5), &mut hits);
                y = draw_stepper_row(canvas, cx, y, cw, "Short break", &format!("{} min", s.pomodoro_short_min), SettingsAction::AdjPomoShort(-1), SettingsAction::AdjPomoShort(1), &mut hits);
                y = draw_stepper_row(canvas, cx, y, cw, "Long break", &format!("{} min", s.pomodoro_long_min), SettingsAction::AdjPomoLong(-5), SettingsAction::AdjPomoLong(5), &mut hits);

                canvas.fill_rounded_rect(cx, y, cw, 54.0, ThemeTokens::RADIUS_MD, rgba(255, 255, 255, 0.045));
                canvas.draw_text("Water daily goal", cx + 14.0, y, 160.0, 54.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                let mut px = cx + cw - 248.0;
                for g in [1.5_f32, 2.0, 2.5, 3.0] {
                    draw_segment_pill(canvas, px, y + 15.0, 54.0, 24.0, &format!("{:.1} L", g), (s.water_goal_liters - g).abs() < 0.05);
                    hits.push(SettingsHit { x: px, y: y + 15.0, w: 54.0, h: 24.0, action: SettingsAction::SetWaterGoal(g) });
                    px += 60.0;
                }
                y += 60.0;
                y = draw_cycle_row(canvas, cx, y, cw, "Drink / cup size", "Amount added per + Drink click", &format!("{} ml", s.water_bottle_ml), SettingsAction::CycleWaterCup, &mut hits);
                let _ = draw_toggle_row(canvas, cx, y, cw, "Water reminders", "Periodic chime and reminder pill in the notch", s.water_reminder_enabled, SettingsAction::ToggleWaterReminder, &mut hits);
            }
            6 => {
                draw_header(canvas, cx, cy, cw, "Calendar & Prayer", "Calendar sync, location detection, and offline solar prayer schedule.");
                let mut y = cy + 52.0;
                y = draw_toggle_row(canvas, cx, y, cw, "Week starts on Monday", "Off = Sunday first", s.calendar_week_monday, SettingsAction::ToggleWeekMonday, &mut hits);

                let feed_lbl = if s.calendar_ics_url.is_empty() { "Paste .ics URL" } else { "Update from clipboard" };
                let feed_sub = if s.calendar_ics_url.is_empty() {
                    "Copy an https:// .ics feed link first, then click".into()
                } else {
                    format!("Feed: {}", s.calendar_ics_url.chars().take(42).collect::<String>())
                };
                y = draw_cycle_row(canvas, cx, y, cw, "Calendar .ics feed", &feed_sub, &feed_lbl, SettingsAction::PasteIcalUrl, &mut hits);

                // Prayer location row with City Cycle + My Location
                canvas.fill_rounded_rect(cx, y, cw, 48.0, ThemeTokens::RADIUS_MD, rgba(255, 255, 255, 0.045));
                canvas.draw_text("Prayer & Weather location", cx + 14.0, y + 7.0, cw - 230.0, 18.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
                canvas.draw_text(&format!("{:.2}, {:.2}", s.prayer_lat, s.prayer_lon), cx + 14.0, y + 25.0, cw - 230.0, 16.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_muted());
                draw_pill(canvas, cx + cw - 216.0, y + 12.0, 96.0, 24.0, "My location", s.use_auto_location);
                hits.push(SettingsHit { x: cx + cw - 216.0, y: y + 12.0, w: 96.0, h: 24.0, action: SettingsAction::DetectAutoLocation });
                draw_pill(canvas, cx + cw - 114.0, y + 12.0, 102.0, 24.0, &s.prayer_city, false);
                hits.push(SettingsHit { x: cx + cw - 114.0, y: y + 12.0, w: 102.0, h: 24.0, action: SettingsAction::CyclePrayerCity });
                y += 54.0;

                y = draw_cycle_row(canvas, cx, y, cw, "Calculation method", "Kemenag / JAKIM / MUIS / MWL / ISNA / UmmAlQura", &s.prayer_method, SettingsAction::CyclePrayerMethod, &mut hits);
                y = draw_toggle_row(canvas, cx, y, cw, "Notify at prayer time", "Gentle reminder chime and pill at prayer time", s.prayer_alert_at_time, SettingsAction::TogglePrayerAlert, &mut hits);
                y = draw_toggle_row(canvas, cx, y, cw, "Notify 10 minutes before", "Early heads-up before prayer time", s.prayer_alert_10m_before, SettingsAction::TogglePrayerEarly, &mut hits);
                let _ = draw_toggle_row(canvas, cx, y, cw, "Pause media at prayer time", "Automatically pause active media when prayer starts", s.prayer_pause_media, SettingsAction::TogglePrayerPauseMedia, &mut hits);
            }
            _ => {
                draw_header(canvas, cx, cy, cw, "Shelf, Tools & HUD", "OLE drag-drop shelf, clipboard history, Smart OCR, and HUD pills.");
                let mut y = cy + 54.0;
                y = draw_toggle_row(canvas, cx, y, cw, "Start with an empty Shelf", "Clear dropped file shortcuts on app launch", s.start_with_empty_shelf, SettingsAction::ToggleEmptyShelf, &mut hits);
                y = draw_cycle_row(canvas, cx, y, cw, "Clipboard history limit", "Local-only clipboard history up to 50 items", &format!("{} items", s.max_clipboard_items), SettingsAction::CycleClipLimit, &mut hits);
                y = draw_toggle_row(canvas, cx, y, cw, "Remember clipboard after restart", "Keep unpinned clipboard items between launches", s.remember_clipboard, SettingsAction::ToggleRememberClip, &mut hits);
                y = draw_toggle_row(canvas, cx, y, cw, "Show HUD & alert pills", "Brief status pills inside the notch", s.show_hud_pills, SettingsAction::ToggleHudPills, &mut hits);
                y = draw_toggle_row(canvas, cx, y, cw, "Caps Lock HUD indicator", "Notify briefly when Caps Lock changes", s.hud_caps_lock, SettingsAction::ToggleCapsHud, &mut hits);
                y = draw_toggle_row(canvas, cx, y, cw, "Show message preview", "Off hides sensitive message previews", s.show_message_preview, SettingsAction::ToggleMsgPreview, &mut hits);

                draw_pill(canvas, cx, y + 6.0, 124.0, 28.0, "Test HUD Pill", false);
                hits.push(SettingsHit { x: cx, y: y + 6.0, w: 124.0, h: 28.0, action: SettingsAction::TestHud });
                draw_pill(canvas, cx + 132.0, y + 6.0, 152.0, 28.0, "Smart OCR (Ctrl+Alt+T)", false);
                hits.push(SettingsHit { x: cx + 132.0, y: y + 6.0, w: 152.0, h: 28.0, action: SettingsAction::LaunchOcr });
            }
        }

        if let Some(fi) = focused_hit_idx {
            if let Some(h) = hits.get(fi) {
                canvas.draw_rounded_rect(h.x - 1.5, h.y - 1.5, h.w + 3.0, h.h + 3.0, 9.0, 2.0, ThemeTokens::accent_blue());
            }
        }

        hits
    });

    res.unwrap_or_default()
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
        SettingsAction::CycleStatusRing => {
            let opts = ["Water", "Tasks", "Battery", "None"];
            let idx = opts.iter().position(|x| *x == s.status_ring_mode).unwrap_or(0);
            s.status_ring_mode = opts[(idx + 1) % opts.len()].into();
        }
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
        SettingsAction::CycleGlassTint => {
            let opts = [25_u8, 40, 55, 70, 85];
            let idx = opts.iter().position(|x| *x == s.glass_tint).unwrap_or(1);
            s.glass_tint = opts[(idx + 1) % opts.len()];
        }
        SettingsAction::SetTheme(v) => {
            s.theme_style = v.clone();
            if v == "FrostedGlass" {
                s.frosted_glass = true;
            }
        }
        SettingsAction::SetTrigger(v) => s.open_trigger = v.clone(),
        SettingsAction::TogglePageIcons => s.show_page_icons_on_hover = !s.show_page_icons_on_hover,
        SettingsAction::SetAnimSpeed(v) => s.animation_speed = v.clone(),
        SettingsAction::ToggleMotionBlur => s.motion_blur = !s.motion_blur,
        SettingsAction::ToggleShowLyrics => s.show_lyrics = !s.show_lyrics,
        SettingsAction::CycleLyricsOffset => {
            let opts = [0.0_f32, 0.3, 0.6, 1.0];
            let idx = opts.iter().position(|x| (*x - s.lyrics_lead_sec).abs() < 0.05).unwrap_or(0);
            s.lyrics_lead_sec = opts[(idx + 1) % opts.len()];
        }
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
        SettingsAction::PageHide(id) => {
            if s.enabled_pages.len() > 1 {
                s.enabled_pages.retain(|p| !p.eq_ignore_ascii_case(id));
            }
        }
        SettingsAction::PageShow(id) => {
            if !s.enabled_pages.iter().any(|p| p.eq_ignore_ascii_case(id)) {
                s.enabled_pages.push(id.clone());
            }
        }
        SettingsAction::CycleLeftWidget => {
            let idx = WIDGET_CHOICES.iter().position(|x| *x == s.left_widget).unwrap_or(0);
            s.left_widget = WIDGET_CHOICES[(idx + 1) % WIDGET_CHOICES.len()].into();
        }
        SettingsAction::CycleRightWidget => {
            let idx = WIDGET_CHOICES.iter().position(|x| *x == s.right_widget).unwrap_or(1);
            s.right_widget = WIDGET_CHOICES[(idx + 1) % WIDGET_CHOICES.len()].into();
        }
        SettingsAction::CycleWorldCity1 => {
            let idx = WORLD_CITIES.iter().position(|(c, _)| *c == s.world_clock_city1).unwrap_or(0);
            s.world_clock_city1 = WORLD_CITIES[(idx + 1) % WORLD_CITIES.len()].0.into();
        }
        SettingsAction::CycleWorldCity2 => {
            let idx = WORLD_CITIES.iter().position(|(c, _)| *c == s.world_clock_city2).unwrap_or(0);
            s.world_clock_city2 = WORLD_CITIES[(idx + 1) % WORLD_CITIES.len()].0.into();
        }
        SettingsAction::AdjPomoWork(d) => s.pomodoro_work_min = (s.pomodoro_work_min as i32 + d).clamp(5, 120) as u32,
        SettingsAction::AdjPomoShort(d) => s.pomodoro_short_min = (s.pomodoro_short_min as i32 + d).clamp(1, 30) as u32,
        SettingsAction::AdjPomoLong(d) => s.pomodoro_long_min = (s.pomodoro_long_min as i32 + d).clamp(5, 60) as u32,
        SettingsAction::SetWaterGoal(g) => s.water_goal_liters = *g,
        SettingsAction::CycleWaterCup => {
            let opts = [200_u32, 250, 350, 500];
            let idx = opts.iter().position(|x| *x == s.water_bottle_ml).unwrap_or(1);
            s.water_bottle_ml = opts[(idx + 1) % opts.len()];
        }
        SettingsAction::ToggleWaterReminder => s.water_reminder_enabled = !s.water_reminder_enabled,
        SettingsAction::ToggleWeekMonday => s.calendar_week_monday = !s.calendar_week_monday,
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
        SettingsAction::CycleClipLimit => {
            let opts = [5_usize, 15, 30, 50];
            let idx = opts.iter().position(|x| *x == s.max_clipboard_items).unwrap_or(3);
            s.max_clipboard_items = opts[(idx + 1) % opts.len()];
        }
        SettingsAction::ToggleRememberClip => s.remember_clipboard = !s.remember_clipboard,
        SettingsAction::ToggleHudPills => s.show_hud_pills = !s.show_hud_pills,
        SettingsAction::ToggleCapsHud => s.hud_caps_lock = !s.hud_caps_lock,
        SettingsAction::ToggleMsgPreview => s.show_message_preview = !s.show_message_preview,
        _ => return false,
    }
    true
}

fn draw_header(canvas: &D2dCanvas<'_>, x: f32, y: f32, w: f32, title: &str, subtitle: &str) {
    canvas.draw_text(title, x, y, w, 26.0, ThemeTokens::FONT_XL - 4.0, FontWeight::Bold, TextAlign::Left, false, ThemeTokens::text_primary());
    canvas.draw_text(subtitle, x, y + 26.0, w, 18.0, ThemeTokens::FONT_SM, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_muted());
}

fn draw_pill(canvas: &D2dCanvas<'_>, x: f32, y: f32, w: f32, h: f32, label: &str, active: bool) {
    canvas.fill_rounded_rect(x, y, w, h, 8.0, if active { ThemeTokens::cta_bg() } else { rgba(255, 255, 255, 0.09) });
    canvas.draw_text(label, x, y, w, h, ThemeTokens::FONT_XS + 0.5, FontWeight::SemiBold, TextAlign::Center, false, if active { ThemeTokens::cta_fg() } else { ThemeTokens::text_primary() });
}

fn draw_segment_pill(canvas: &D2dCanvas<'_>, x: f32, y: f32, w: f32, h: f32, label: &str, active: bool) {
    canvas.fill_rounded_rect(x, y, w, h, 7.0, if active { rgba(90, 90, 96, 1.0) } else { rgba(255, 255, 255, 0.06) });
    canvas.draw_text(label, x, y, w, h, ThemeTokens::FONT_XS + 0.5, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_primary());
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
    canvas.fill_rounded_rect(x, y, w, h, ThemeTokens::RADIUS_MD, rgba(255, 255, 255, 0.045));
    canvas.draw_rounded_rect(
        x,
        y,
        w,
        h,
        ThemeTokens::RADIUS_MD,
        if active { 1.6 } else { 1.0 },
        if active { ThemeTokens::accent_blue() } else { rgba(255, 255, 255, 0.09) },
    );

    // Mini screen silhouette preview on top-right
    let px = x + w - 76.0;
    let py = y + 10.0;
    canvas.fill_rounded_rect(px, py, 64.0, 26.0, 5.0, rgba(45, 58, 82, 0.55));
    if classic {
        canvas.draw_concave_shell(px + 14.0, py, 36.0, 12.0, 5.0, 4.0, rgba(0, 0, 0, 1.0), rgba(255, 255, 255, 0.14));
    } else {
        canvas.fill_rounded_rect(px + 14.0, py + 4.0, 36.0, 11.0, 5.5, rgba(0, 0, 0, 1.0));
    }

    canvas.draw_text(title, x + 12.0, y + 10.0, w - 96.0, 18.0, ThemeTokens::FONT_BASE, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
    canvas.draw_text(sub, x + 12.0, y + 32.0, w - 96.0, 30.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, true, ThemeTokens::text_muted());
}

fn draw_toggle_row(
    canvas: &D2dCanvas<'_>,
    x: f32,
    y: f32,
    w: f32,
    title: &str,
    sub: &str,
    on: bool,
    action: SettingsAction,
    hits: &mut Vec<SettingsHit>,
) -> f32 {
    canvas.fill_rounded_rect(x, y, w, 46.0, ThemeTokens::RADIUS_MD, rgba(255, 255, 255, 0.045));
    canvas.draw_text(title, x + 14.0, y + 6.0, w - 80.0, 18.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
    canvas.draw_text(sub, x + 14.0, y + 24.0, w - 80.0, 16.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_muted());

    let tx = x + w - 50.0;
    let ty = y + 13.0;
    canvas.fill_rounded_rect(tx, ty, 36.0, 20.0, 10.0, if on { ThemeTokens::accent_green() } else { rgba(255, 255, 255, 0.16) });
    canvas.fill_circle(if on { tx + 26.0 } else { tx + 10.0 }, ty + 10.0, 7.0, rgba(255, 255, 255, 1.0));
    hits.push(SettingsHit { x, y, w, h: 46.0, action });
    y + 52.0
}

fn draw_cycle_row(
    canvas: &D2dCanvas<'_>,
    x: f32,
    y: f32,
    w: f32,
    title: &str,
    sub: &str,
    value: &str,
    action: SettingsAction,
    hits: &mut Vec<SettingsHit>,
) -> f32 {
    canvas.fill_rounded_rect(x, y, w, 46.0, ThemeTokens::RADIUS_MD, rgba(255, 255, 255, 0.045));
    canvas.draw_text(title, x + 14.0, y + 6.0, w - 160.0, 18.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
    canvas.draw_text(sub, x + 14.0, y + 24.0, w - 160.0, 16.0, ThemeTokens::FONT_XS, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_muted());

    let bw = 128.0;
    let bx = x + w - bw - 12.0;
    draw_pill(canvas, bx, y + 11.0, bw, 24.0, value, false);
    hits.push(SettingsHit { x: bx, y: y + 11.0, w: bw, h: 24.0, action });
    y + 52.0
}

fn draw_stepper_row(
    canvas: &D2dCanvas<'_>,
    x: f32,
    y: f32,
    w: f32,
    title: &str,
    value: &str,
    dec: SettingsAction,
    inc: SettingsAction,
    hits: &mut Vec<SettingsHit>,
) -> f32 {
    canvas.fill_rounded_rect(x, y, w, 46.0, ThemeTokens::RADIUS_MD, rgba(255, 255, 255, 0.045));
    canvas.draw_text(title, x + 14.0, y, w - 180.0, 46.0, ThemeTokens::FONT_SM + 0.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());

    let bx = x + w - 134.0;
    draw_pill(canvas, bx, y + 11.0, 28.0, 24.0, "-", false);
    hits.push(SettingsHit { x: bx, y: y + 11.0, w: 28.0, h: 24.0, action: dec });

    canvas.draw_text(value, bx + 30.0, y, 60.0, 46.0, ThemeTokens::FONT_SM, FontWeight::SemiBold, TextAlign::Center, false, ThemeTokens::text_primary());

    draw_pill(canvas, bx + 92.0, y + 11.0, 28.0, 24.0, "+", false);
    hits.push(SettingsHit { x: bx + 92.0, y: y + 11.0, w: 28.0, h: 24.0, action: inc });
    y + 52.0
}

#[allow(dead_code)]
fn _unused_color_helper() -> D2D1_COLOR_F {
    ThemeTokens::text_primary()
}
