use crate::gpu::{rgba, FontWeight, GpuSurface, TextAlign};
use crate::model::{page_meta, AppState, ALL_PAGES, WIDGET_CHOICES};
use crate::platform::window::{enumerate_monitors, selected_monitor};
use crate::services::{PRAYER_CITIES, PRAYER_METHODS, WORLD_CITIES};

#[derive(Debug, Clone)]
pub enum SettingsAction {
    SelectTab(usize),
    SetSize(String),
    ToggleMinimal,
    ToggleDateTime,
    ToggleAutoHideFs,
    ToggleReminderSounds,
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
    CyclePrayerCity,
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

// Segoe Fluent Icons (Windows 11) glyphs — zero emoji characters
const SIDEBAR_TABS: &[(&str, &str)] = &[
    ("\u{E713}", "General"),
    ("\u{E80A}", "Pages"),
    ("\u{E790}", "Appearance"),
    ("\u{E8D6}", "Music & Lyrics"),
    ("\u{F0E2}", "Widgets"),
    ("\u{E916}", "Focus & Water"),
    ("\u{E787}", "Calendar & Prayer"),
    ("\u{E945}", "Shelf, Tools & HUD"),
];

/// Renders the separate dedicated native GPU Settings window (Direct2D + DirectComposition + DirectWrite).
pub fn render_settings_window(
    gpu: &GpuSurface,
    state: &AppState,
    active_tab: usize,
    win_w: f32,
    win_h: f32,
) -> Vec<SettingsHit> {
    let mut hits = Vec::new();
    gpu.begin_draw(rgba(13, 15, 20, 1.0));

    // Left sidebar
    let side_w = 196.0;
    gpu.fill_rounded_rect(0.0, 0.0, side_w, win_h, 0.0, rgba(9, 11, 15, 1.0));
    gpu.draw_line(side_w, 0.0, side_w, win_h, 1.0, rgba(255, 255, 255, 0.08));

    gpu.draw_text("Intip", 18.0, 16.0, side_w - 28.0, 22.0, 16.0, FontWeight::Bold, TextAlign::Left, false, rgba(255, 255, 255, 1.0));
    gpu.draw_text("Native Rust GPU · Free", 18.0, 38.0, side_w - 28.0, 15.0, 10.5, FontWeight::Normal, TextAlign::Left, false, rgba(100, 116, 139, 1.0));

    let mut ny = 68.0;
    for (idx, (glyph, label)) in SIDEBAR_TABS.iter().enumerate() {
        let active = idx == active_tab;
        if active {
            gpu.fill_rounded_rect(12.0, ny, side_w - 24.0, 32.0, 8.0, rgba(255, 255, 255, 0.12));
        }
        let col = if active { rgba(255, 255, 255, 1.0) } else { rgba(156, 163, 175, 1.0) };
        gpu.draw_text_font(
            "Segoe Fluent Icons",
            glyph,
            20.0,
            ny,
            18.0,
            32.0,
            12.5,
            FontWeight::Normal,
            TextAlign::Center,
            false,
            col,
        );
        gpu.draw_text(
            label,
            44.0,
            ny,
            side_w - 58.0,
            32.0,
            12.0,
            if active { FontWeight::SemiBold } else { FontWeight::Normal },
            TextAlign::Left,
            false,
            col,
        );
        hits.push(SettingsHit { x: 12.0, y: ny, w: side_w - 24.0, h: 32.0, action: SettingsAction::SelectTab(idx) });
        ny += 36.0;
    }

    // Quit button at bottom of sidebar
    let qy = win_h - 46.0;
    gpu.fill_rounded_rect(14.0, qy, side_w - 28.0, 30.0, 9.0, rgba(255, 255, 255, 0.08));
    gpu.draw_text("Quit Intip", 14.0, qy, side_w - 28.0, 30.0, 11.5, FontWeight::SemiBold, TextAlign::Center, false, rgba(226, 232, 240, 1.0));
    hits.push(SettingsHit { x: 14.0, y: qy, w: side_w - 28.0, h: 30.0, action: SettingsAction::QuitApp });

    // Content area
    let cx = side_w + 24.0;
    let cw = (win_w - side_w - 48.0).max(320.0);
    let cy = 20.0;
    let s = &state.settings;

    match active_tab {
        0 => {
            draw_header(gpu, cx, cy, cw, "General", "Notch size, quiet resting behavior, status ring, and mascot.");
            let mut y = cy + 56.0;
            gpu.fill_rounded_rect(cx, y, cw, 68.0, 12.0, rgba(255, 255, 255, 0.05));
            gpu.draw_text("Notch size", cx + 14.0, y + 10.0, 200.0, 18.0, 12.5, FontWeight::SemiBold, TextAlign::Left, false, rgba(248, 250, 252, 1.0));
            let mut px = cx + 14.0;
            for sz in ["Auto", "100%", "115%", "130%", "150%"] {
                let act = s.size_scale == sz;
                draw_pill(gpu, px, y + 34.0, 56.0, 24.0, sz, act);
                hits.push(SettingsHit { x: px, y: y + 34.0, w: 56.0, h: 24.0, action: SettingsAction::SetSize(sz.into()) });
                px += 62.0;
            }
            y += 80.0;

            y = draw_toggle_row(gpu, cx, y, cw, "Minimal notch", "A smaller pill when nothing is playing", s.minimal_notch, SettingsAction::ToggleMinimal, &mut hits);
            y = draw_toggle_row(gpu, cx, y, cw, "Date & time", "Show the clock beside the status ring", s.show_date_time, SettingsAction::ToggleDateTime, &mut hits);
            y = draw_toggle_row(gpu, cx, y, cw, "Hide in full screen", "Games, videos, and slides that fill the screen", s.auto_hide_fullscreen, SettingsAction::ToggleAutoHideFs, &mut hits);
            y = draw_toggle_row(gpu, cx, y, cw, "Reminder sounds", "Gentle chimes for Pomodoro, Water, and Prayer", s.reminder_sounds, SettingsAction::ToggleReminderSounds, &mut hits);
            y = draw_cycle_row(gpu, cx, y, cw, "Ring next to the clock", "Click to cycle: Water / Tasks / Battery / None", &s.status_ring_mode, SettingsAction::CycleStatusRing, &mut hits);
            y = draw_cycle_row(gpu, cx, y, cw, "Notch mascot", "Optional little friend in the notch", &s.mascot_type, SettingsAction::CycleMascot, &mut hits);
            let mon = selected_monitor(s.selected_display_index);
            let mons = enumerate_monitors();
            let disp_idx = (s.selected_display_index % mons.len().max(1)) + 1;
            let disp_lbl = format!("Display {disp_idx} · {} Hz", mon.refresh_hz);
            let _ = draw_cycle_row(gpu, cx, y, cw, "Monitor & refresh rate", "Auto-adapts to 60 / 120 / 144 / 165 Hz displays", &disp_lbl, SettingsAction::CycleDisplay, &mut hits);
        }
        1 => {
            draw_header(gpu, cx, cy, cw, "Pages", "Choose which pages appear in your notch and their order. Everything is free.");
            let mut y = cy + 52.0;
            gpu.draw_text("IN YOUR NOTCH", cx + 2.0, y, cw, 16.0, 10.0, FontWeight::Bold, TextAlign::Left, false, rgba(96, 165, 250, 1.0));
            y += 20.0;

            let enabled = &s.enabled_pages;
            for (idx, id) in enabled.iter().enumerate() {
                let meta = page_meta(id);
                gpu.fill_rounded_rect(cx, y, cw, 32.0, 9.0, rgba(255, 255, 255, 0.07));
                gpu.draw_text_font("Segoe Fluent Icons", meta.glyph, cx + 10.0, y, 18.0, 32.0, 12.0, FontWeight::Normal, TextAlign::Center, false, rgba(148, 163, 184, 1.0));
                gpu.draw_text(meta.title, cx + 32.0, y, 160.0, 32.0, 12.0, FontWeight::SemiBold, TextAlign::Left, false, rgba(255, 255, 255, 1.0));
                if idx > 0 {
                    gpu.fill_rounded_rect(cx + cw - 118.0, y + 5.0, 24.0, 22.0, 8.0, rgba(255, 255, 255, 0.08));
                    gpu.draw_text_font("Segoe Fluent Icons", "\u{E74A}", cx + cw - 118.0, y + 5.0, 24.0, 22.0, 10.0, FontWeight::Normal, TextAlign::Center, false, rgba(226, 232, 240, 1.0));
                    hits.push(SettingsHit { x: cx + cw - 118.0, y: y + 5.0, w: 24.0, h: 22.0, action: SettingsAction::PageMoveUp(idx) });
                }
                if idx + 1 < enabled.len() {
                    gpu.fill_rounded_rect(cx + cw - 90.0, y + 5.0, 24.0, 22.0, 8.0, rgba(255, 255, 255, 0.08));
                    gpu.draw_text_font("Segoe Fluent Icons", "\u{E74B}", cx + cw - 90.0, y + 5.0, 24.0, 22.0, 10.0, FontWeight::Normal, TextAlign::Center, false, rgba(226, 232, 240, 1.0));
                    hits.push(SettingsHit { x: cx + cw - 90.0, y: y + 5.0, w: 24.0, h: 22.0, action: SettingsAction::PageMoveDown(idx) });
                }
                if enabled.len() > 1 {
                    draw_pill(gpu, cx + cw - 58.0, y + 5.0, 48.0, 22.0, "Hide", false);
                    hits.push(SettingsHit { x: cx + cw - 58.0, y: y + 5.0, w: 48.0, h: 22.0, action: SettingsAction::PageHide(id.clone()) });
                }
                y += 36.0;
            }

            y += 6.0;
            gpu.draw_text("HIDDEN (TURN ON ANYTIME)", cx + 2.0, y, cw, 16.0, 10.0, FontWeight::Bold, TextAlign::Left, false, rgba(110, 122, 140, 1.0));
            y += 20.0;
            for meta in ALL_PAGES {
                if enabled.iter().any(|e| e.eq_ignore_ascii_case(meta.id)) {
                    continue;
                }
                if y + 32.0 > win_h - 10.0 {
                    break;
                }
                gpu.fill_rounded_rect(cx, y, cw, 30.0, 9.0, rgba(255, 255, 255, 0.035));
                gpu.draw_text_font("Segoe Fluent Icons", meta.glyph, cx + 10.0, y, 18.0, 30.0, 11.5, FontWeight::Normal, TextAlign::Center, false, rgba(130, 145, 165, 1.0));
                gpu.draw_text(meta.title, cx + 32.0, y, 180.0, 30.0, 11.5, FontWeight::Normal, TextAlign::Left, false, rgba(165, 175, 190, 1.0));
                draw_pill(gpu, cx + cw - 66.0, y + 4.0, 56.0, 22.0, "+ Show", false);
                hits.push(SettingsHit { x: cx + cw - 66.0, y: y + 4.0, w: 56.0, h: 22.0, action: SettingsAction::PageShow(meta.id.into()) });
                y += 34.0;
            }
        }
        2 => {
            draw_header(gpu, cx, cy, cw, "Appearance", "Shape, frosted glass finish, theme tint, and motion speed.");
            let mut y = cy + 56.0;
            gpu.fill_rounded_rect(cx, y, cw, 64.0, 12.0, rgba(255, 255, 255, 0.05));
            gpu.draw_text("Notch style", cx + 14.0, y + 8.0, 200.0, 18.0, 12.5, FontWeight::SemiBold, TextAlign::Left, false, rgba(248, 250, 252, 1.0));
            draw_pill(gpu, cx + 14.0, y + 32.0, 170.0, 24.0, "Classic (top edge)", s.notch_style == "Classic");
            hits.push(SettingsHit { x: cx + 14.0, y: y + 32.0, w: 170.0, h: 24.0, action: SettingsAction::SetStyle("Classic".into()) });
            draw_pill(gpu, cx + 192.0, y + 32.0, 170.0, 24.0, "Floating (below edge)", s.notch_style == "Floating");
            hits.push(SettingsHit { x: cx + 192.0, y: y + 32.0, w: 170.0, h: 24.0, action: SettingsAction::SetStyle("Floating".into()) });
            y += 74.0;

            gpu.fill_rounded_rect(cx, y, cw, 64.0, 12.0, rgba(255, 255, 255, 0.05));
            gpu.draw_text("Theme / Glass tint", cx + 14.0, y + 8.0, 200.0, 18.0, 12.5, FontWeight::SemiBold, TextAlign::Left, false, rgba(248, 250, 252, 1.0));
            let mut px = cx + 14.0;
            for (tag, label) in [("Obsidian", "Obsidian"), ("FrostedGlass", "Frosted"), ("Midnight", "Midnight"), ("WarmSlate", "Warm Slate")] {
                draw_pill(gpu, px, y + 32.0, 96.0, 24.0, label, s.theme_style == tag);
                hits.push(SettingsHit { x: px, y: y + 32.0, w: 96.0, h: 24.0, action: SettingsAction::SetTheme(tag.into()) });
                px += 104.0;
            }
            y += 74.0;

            y = draw_toggle_row(gpu, cx, y, cw, "Frosted glass (HostBackdropBrush)", "Real Windows frosted glass behind the open notch", s.frosted_glass, SettingsAction::ToggleFrostedGlass, &mut hits);
            y = draw_cycle_row(gpu, cx, y, cw, "Glass tint", "Tint opacity when Glass is on (default 40%)", &format!("{}%", s.glass_tint), SettingsAction::CycleGlassTint, &mut hits);
            y = draw_toggle_row(gpu, cx, y, cw, "Motion blur", "Content sharpens as the notch opens (D2D GaussianBlur)", s.motion_blur, SettingsAction::ToggleMotionBlur, &mut hits);
            y = draw_toggle_row(gpu, cx, y, cw, "Page icons on dot hover", "Show page labels when hovering the bottom page dots", s.show_page_icons_on_hover, SettingsAction::TogglePageIcons, &mut hits);

            gpu.fill_rounded_rect(cx, y, cw, 46.0, 10.0, rgba(255, 255, 255, 0.05));
            gpu.draw_text("Open trigger", cx + 14.0, y, 200.0, 46.0, 12.5, FontWeight::SemiBold, TextAlign::Left, false, rgba(248, 250, 252, 1.0));
            draw_pill(gpu, cx + cw - 146.0, y + 11.0, 64.0, 24.0, "Hover", s.open_trigger == "Hover");
            hits.push(SettingsHit { x: cx + cw - 146.0, y: y + 11.0, w: 64.0, h: 24.0, action: SettingsAction::SetTrigger("Hover".into()) });
            draw_pill(gpu, cx + cw - 76.0, y + 11.0, 64.0, 24.0, "Click", s.open_trigger == "Click");
            hits.push(SettingsHit { x: cx + cw - 76.0, y: y + 11.0, w: 64.0, h: 24.0, action: SettingsAction::SetTrigger("Click".into()) });
            y += 54.0;

            gpu.fill_rounded_rect(cx, y, cw, 46.0, 10.0, rgba(255, 255, 255, 0.05));
            gpu.draw_text("Animation speed (1.35× Fast)", cx + 14.0, y, 240.0, 46.0, 12.5, FontWeight::SemiBold, TextAlign::Left, false, rgba(248, 250, 252, 1.0));
            draw_pill(gpu, cx + cw - 146.0, y + 11.0, 64.0, 24.0, "Normal", s.animation_speed == "Normal");
            hits.push(SettingsHit { x: cx + cw - 146.0, y: y + 11.0, w: 64.0, h: 24.0, action: SettingsAction::SetAnimSpeed("Normal".into()) });
            draw_pill(gpu, cx + cw - 76.0, y + 11.0, 64.0, 24.0, "Fast", s.animation_speed == "Fast");
            hits.push(SettingsHit { x: cx + cw - 76.0, y: y + 11.0, w: 64.0, h: 24.0, action: SettingsAction::SetAnimSpeed("Fast".into()) });
        }
        3 => {
            draw_header(gpu, cx, cy, cw, "Music & Lyrics", "Playback controls and synced lyrics from LRCLIB.");
            let mut y = cy + 56.0;
            y = draw_toggle_row(gpu, cx, y, cw, "Show synced lyrics", "Display live line-by-line lyrics beside track controls", s.show_lyrics, SettingsAction::ToggleShowLyrics, &mut hits);
            let off_label = if s.lyrics_lead_sec < 0.1 { "Off".into() } else { format!("{:.1} s", s.lyrics_lead_sec) };
            let _ = draw_cycle_row(gpu, cx, y, cw, "Show lyrics earlier", "Helps when synced lyrics feel a little late", &off_label, SettingsAction::CycleLyricsOffset, &mut hits);
        }
        4 => {
            draw_header(gpu, cx, cy, cw, "Widgets", "Two widgets of your choice. Turn on the Widgets page in Pages to show them.");
            let mut y = cy + 56.0;
            y = draw_cycle_row(gpu, cx, y, cw, "Left widget", "Click to cycle widget choice", &s.left_widget, SettingsAction::CycleLeftWidget, &mut hits);
            y = draw_cycle_row(gpu, cx, y, cw, "Right widget", "Click to cycle widget choice", &s.right_widget, SettingsAction::CycleRightWidget, &mut hits);
            y = draw_cycle_row(gpu, cx, y, cw, "World clock, first city", "Shown when World clock widget is active", &s.world_clock_city1, SettingsAction::CycleWorldCity1, &mut hits);
            let _ = draw_cycle_row(gpu, cx, y, cw, "World clock, second city", "Shown when World clock widget is active", &s.world_clock_city2, SettingsAction::CycleWorldCity2, &mut hits);
        }
        5 => {
            draw_header(gpu, cx, cy, cw, "Focus & Water", "Customize Pomodoro durations and daily hydration plan.");
            let mut y = cy + 56.0;
            y = draw_stepper_row(gpu, cx, y, cw, "Focus duration", &format!("{} min", s.pomodoro_work_min), SettingsAction::AdjPomoWork(-5), SettingsAction::AdjPomoWork(5), &mut hits);
            y = draw_stepper_row(gpu, cx, y, cw, "Short break", &format!("{} min", s.pomodoro_short_min), SettingsAction::AdjPomoShort(-1), SettingsAction::AdjPomoShort(1), &mut hits);
            y = draw_stepper_row(gpu, cx, y, cw, "Long break", &format!("{} min", s.pomodoro_long_min), SettingsAction::AdjPomoLong(-5), SettingsAction::AdjPomoLong(5), &mut hits);

            gpu.fill_rounded_rect(cx, y, cw, 56.0, 10.0, rgba(255, 255, 255, 0.05));
            gpu.draw_text("Water daily goal", cx + 14.0, y, 160.0, 56.0, 12.5, FontWeight::SemiBold, TextAlign::Left, false, rgba(248, 250, 252, 1.0));
            let mut px = cx + cw - 248.0;
            for g in [1.5_f32, 2.0, 2.5, 3.0] {
                draw_pill(gpu, px, y + 16.0, 54.0, 24.0, &format!("{:.1} L", g), (s.water_goal_liters - g).abs() < 0.05);
                hits.push(SettingsHit { x: px, y: y + 16.0, w: 54.0, h: 24.0, action: SettingsAction::SetWaterGoal(g) });
                px += 60.0;
            }
            y += 64.0;
            y = draw_cycle_row(gpu, cx, y, cw, "Drink / cup size", "Amount added per + Drink click", &format!("{} ml", s.water_bottle_ml), SettingsAction::CycleWaterCup, &mut hits);
            let _ = draw_toggle_row(gpu, cx, y, cw, "Water reminders", "Gentle reminder pill in the notch", s.water_reminder_enabled, SettingsAction::ToggleWaterReminder, &mut hits);
        }
        6 => {
            draw_header(gpu, cx, cy, cw, "Calendar & Prayer", "Configure week start and offline solar prayer location.");
            let mut y = cy + 56.0;
            y = draw_toggle_row(gpu, cx, y, cw, "Week starts on Monday", "Off = Sunday (default)", s.calendar_week_monday, SettingsAction::ToggleWeekMonday, &mut hits);
            y = draw_cycle_row(gpu, cx, y, cw, "Prayer city", "Offline solar calculation city", &s.prayer_city, SettingsAction::CyclePrayerCity, &mut hits);
            y = draw_cycle_row(gpu, cx, y, cw, "Calculation method", "Kemenag / JAKIM / MUIS / MWL / ISNA / UmmAlQura", &s.prayer_method, SettingsAction::CyclePrayerMethod, &mut hits);
            y = draw_toggle_row(gpu, cx, y, cw, "Notify at prayer time", "Show reminder pill when prayer time begins", s.prayer_alert_at_time, SettingsAction::TogglePrayerAlert, &mut hits);
            y = draw_toggle_row(gpu, cx, y, cw, "Notify 10 minutes before", "Early heads-up pill", s.prayer_alert_10m_before, SettingsAction::TogglePrayerEarly, &mut hits);
            let _ = draw_toggle_row(gpu, cx, y, cw, "Pause media at prayer time", "Automatically pause music at prayer time", s.prayer_pause_media, SettingsAction::TogglePrayerPauseMedia, &mut hits);
        }
        _ => {
            draw_header(gpu, cx, cy, cw, "Shelf, Tools & HUD", "Clipboard history (up to 50 free), Smart OCR, and HUD pills.");
            let mut y = cy + 56.0;
            y = draw_toggle_row(gpu, cx, y, cw, "Start with an empty Shelf", "Clear files from your previous session on startup", s.start_with_empty_shelf, SettingsAction::ToggleEmptyShelf, &mut hits);
            y = draw_cycle_row(gpu, cx, y, cw, "Clipboard history limit", "Up to 50 items saved locally (all free)", &format!("{} items", s.max_clipboard_items), SettingsAction::CycleClipLimit, &mut hits);
            y = draw_toggle_row(gpu, cx, y, cw, "Remember clipboard after restart", "Keep unpinned clipboard items between launches", s.remember_clipboard, SettingsAction::ToggleRememberClip, &mut hits);
            y = draw_toggle_row(gpu, cx, y, cw, "Show HUD & alert pills", "Brief status pills inside the notch", s.show_hud_pills, SettingsAction::ToggleHudPills, &mut hits);
            y = draw_toggle_row(gpu, cx, y, cw, "Caps Lock HUD indicator", "Show when Caps Lock toggles", s.hud_caps_lock, SettingsAction::ToggleCapsHud, &mut hits);
            y = draw_toggle_row(gpu, cx, y, cw, "Show message preview", "Off keeps notifications private by default", s.show_message_preview, SettingsAction::ToggleMsgPreview, &mut hits);

            draw_pill(gpu, cx, y + 6.0, 124.0, 28.0, "Test HUD Pill", false);
            hits.push(SettingsHit { x: cx, y: y + 6.0, w: 124.0, h: 28.0, action: SettingsAction::TestHud });
            draw_pill(gpu, cx + 132.0, y + 6.0, 146.0, 28.0, "Smart OCR (Ctrl+Alt+T)", false);
            hits.push(SettingsHit { x: cx + 132.0, y: y + 6.0, w: 146.0, h: 28.0, action: SettingsAction::LaunchOcr });
        }
    }

    let _ = gpu.end_draw_and_present();
    hits
}

pub fn apply_settings_action(state: &mut AppState, action: &SettingsAction) -> bool {
    let s = &mut state.settings;
    match action {
        SettingsAction::SetSize(v) => s.size_scale = v.clone(),
        SettingsAction::ToggleMinimal => s.minimal_notch = !s.minimal_notch,
        SettingsAction::ToggleDateTime => s.show_date_time = !s.show_date_time,
        SettingsAction::ToggleAutoHideFs => s.auto_hide_fullscreen = !s.auto_hide_fullscreen,
        SettingsAction::ToggleReminderSounds => s.reminder_sounds = !s.reminder_sounds,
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

fn draw_header(gpu: &GpuSurface, x: f32, y: f32, w: f32, title: &str, subtitle: &str) {
    gpu.draw_text(title, x, y, w, 26.0, 20.0, FontWeight::Bold, TextAlign::Left, false, rgba(255, 255, 255, 1.0));
    gpu.draw_text(subtitle, x, y + 28.0, w, 18.0, 11.5, FontWeight::Normal, TextAlign::Left, false, rgba(142, 152, 168, 1.0));
}

fn draw_pill(gpu: &GpuSurface, x: f32, y: f32, w: f32, h: f32, label: &str, active: bool) {
    gpu.fill_rounded_rect(x, y, w, h, 8.0, if active { rgba(241, 245, 249, 1.0) } else { rgba(255, 255, 255, 0.09) });
    gpu.draw_text(label, x, y, w, h, 10.5, FontWeight::SemiBold, TextAlign::Center, false, if active { rgba(9, 10, 14, 1.0) } else { rgba(226, 232, 240, 1.0) });
}

fn draw_toggle_row(
    gpu: &GpuSurface,
    x: f32,
    y: f32,
    w: f32,
    title: &str,
    sub: &str,
    on: bool,
    action: SettingsAction,
    hits: &mut Vec<SettingsHit>,
) -> f32 {
    gpu.fill_rounded_rect(x, y, w, 48.0, 10.0, rgba(255, 255, 255, 0.045));
    gpu.draw_text(title, x + 14.0, y + 7.0, w - 80.0, 18.0, 12.5, FontWeight::SemiBold, TextAlign::Left, false, rgba(248, 250, 252, 1.0));
    gpu.draw_text(sub, x + 14.0, y + 25.0, w - 80.0, 16.0, 10.5, FontWeight::Normal, TextAlign::Left, false, rgba(138, 148, 164, 1.0));

    let tx = x + w - 50.0;
    let ty = y + 14.0;
    gpu.fill_rounded_rect(tx, ty, 36.0, 20.0, 10.0, if on { rgba(52, 211, 153, 1.0) } else { rgba(255, 255, 255, 0.16) });
    gpu.fill_circle(if on { tx + 26.0 } else { tx + 10.0 }, ty + 10.0, 7.0, if on { rgba(9, 10, 14, 1.0) } else { rgba(203, 213, 225, 1.0) });
    hits.push(SettingsHit { x, y, w, h: 48.0, action });
    y + 54.0
}

fn draw_cycle_row(
    gpu: &GpuSurface,
    x: f32,
    y: f32,
    w: f32,
    title: &str,
    sub: &str,
    value: &str,
    action: SettingsAction,
    hits: &mut Vec<SettingsHit>,
) -> f32 {
    gpu.fill_rounded_rect(x, y, w, 48.0, 10.0, rgba(255, 255, 255, 0.045));
    gpu.draw_text(title, x + 14.0, y + 7.0, w - 160.0, 18.0, 12.5, FontWeight::SemiBold, TextAlign::Left, false, rgba(248, 250, 252, 1.0));
    gpu.draw_text(sub, x + 14.0, y + 25.0, w - 160.0, 16.0, 10.5, FontWeight::Normal, TextAlign::Left, false, rgba(138, 148, 164, 1.0));

    let bw = 124.0;
    let bx = x + w - bw - 12.0;
    draw_pill(gpu, bx, y + 12.0, bw, 24.0, value, false);
    hits.push(SettingsHit { x: bx, y: y + 12.0, w: bw, h: 24.0, action });
    y + 54.0
}

fn draw_stepper_row(
    gpu: &GpuSurface,
    x: f32,
    y: f32,
    w: f32,
    title: &str,
    value: &str,
    dec: SettingsAction,
    inc: SettingsAction,
    hits: &mut Vec<SettingsHit>,
) -> f32 {
    gpu.fill_rounded_rect(x, y, w, 46.0, 10.0, rgba(255, 255, 255, 0.045));
    gpu.draw_text(title, x + 14.0, y, w - 180.0, 46.0, 12.5, FontWeight::SemiBold, TextAlign::Left, false, rgba(248, 250, 252, 1.0));

    let bx = x + w - 134.0;
    draw_pill(gpu, bx, y + 11.0, 28.0, 24.0, "-", false);
    hits.push(SettingsHit { x: bx, y: y + 11.0, w: 28.0, h: 24.0, action: dec });

    gpu.draw_text(value, bx + 30.0, y, 60.0, 46.0, 12.0, FontWeight::SemiBold, TextAlign::Center, false, rgba(255, 255, 255, 1.0));

    draw_pill(gpu, bx + 92.0, y + 11.0, 28.0, 24.0, "+", false);
    hits.push(SettingsHit { x: bx + 92.0, y: y + 11.0, w: 28.0, h: 24.0, action: inc });
    y + 52.0
}
