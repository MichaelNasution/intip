#![allow(dead_code)]

use crate::platform::gfx::{rgba, D2dCanvas};
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;

pub const MUSIC: &str = "\u{E8D6}";
pub const SHELF: &str = "\u{E8B7}";
pub const TODO: &str = "\u{E73A}";
pub const POMODORO: &str = "\u{E916}";
pub const WATER: &str = "\u{EB42}";
pub const TODAY: &str = "\u{E706}";
pub const WIDGETS: &str = "\u{F0E2}";
pub const CALENDAR: &str = "\u{E787}";
pub const PRAYER: &str = "\u{E708}";
pub const TOOLS: &str = "\u{E90F}";
pub const SETTINGS: &str = "\u{E713}";
pub const LYRICS: &str = "\u{E8BD}";
pub const PREV: &str = "\u{E892}";
pub const NEXT: &str = "\u{E893}";
pub const PLAY: &str = "\u{E768}";
pub const PAUSE: &str = "\u{E769}";
pub const VOLUME: &str = "\u{E767}";
pub const MUTE: &str = "\u{E74F}";
pub const OCR: &str = "\u{E8B3}";
pub const PIN: &str = "\u{E718}";
pub const PINNED: &str = "\u{E840}";
pub const CLOSE: &str = "\u{E711}";
pub const NOTE: &str = "\u{E70B}";
pub const OPEN_EXTERNAL: &str = "\u{E8A7}";
pub const DELETE: &str = "\u{E74D}";
pub const REFRESH: &str = "\u{E72C}";
pub const CHECK: &str = "\u{E73E}";
pub const ADD: &str = "\u{E710}";
pub const COPY: &str = "\u{E8C8}";
pub const LOCATION: &str = "\u{E81D}";
pub const PLUS: &str = "\u{E710}";
pub const MINUS: &str = "\u{E738}";
pub const WEATHER_CLOUD: &str = "\u{E753}";
pub const GLOBE: &str = "\u{E909}";
pub const CHEVRON_LEFT: &str = "\u{E76B}";
pub const CHEVRON_RIGHT: &str = "\u{E76C}";
pub const EDIT: &str = "\u{E70F}";
pub const CLIPBOARD: &str = "\u{E77F}";
pub const LIGHTNING: &str = "\u{E945}";
pub const WIFI: &str = "\u{E701}";
pub const TRAY_DROP: &str = "\u{E896}";
pub const LYRICS_FILLED: &str = "\u{E8BD}";
pub const SPEAKER: &str = "\u{E7F5}";
pub const HEADSET: &str = "\u{E7F6}";

pub fn page_icon_glyph(id: &str) -> &'static str {
    match id {
        "Music" => MUSIC,
        "Shelf" => SHELF,
        "Todo" => TODO,
        "Pomodoro" => POMODORO,
        "Water" => WATER,
        "Today" => TODAY,
        "Widgets" => WIDGETS,
        "Calendar" => CALENDAR,
        "Prayer" => PRAYER,
        "Tools" => TOOLS,
        _ => SETTINGS,
    }
}

pub fn page_accent_color(id: &str) -> D2D1_COLOR_F {
    match id {
        "Music" => rgba(251, 113, 133, 1.0),
        "Shelf" => rgba(96, 165, 250, 1.0),
        "Todo" => rgba(52, 211, 153, 1.0),
        "Pomodoro" => rgba(248, 113, 113, 1.0),
        "Water" => rgba(56, 189, 248, 1.0),
        "Today" => rgba(251, 191, 36, 1.0),
        "Widgets" => rgba(167, 139, 250, 1.0),
        "Calendar" => rgba(96, 165, 250, 1.0),
        "Prayer" => rgba(52, 211, 153, 1.0),
        "Tools" => rgba(251, 191, 36, 1.0),
        _ => rgba(226, 232, 240, 1.0),
    }
}

/// Crisp vector lightning bolt centered at `(cx, cy)` (used inside tiny status ring & battery widgets).
pub fn draw_lightning_icon(canvas: &D2dCanvas<'_>, cx: f32, cy: f32, scale: f32, col: D2D1_COLOR_F) {
    let pts = [
        (cx + 0.4 * scale, cy - 3.6 * scale),
        (cx - 2.3 * scale, cy + 0.3 * scale),
        (cx - 0.1 * scale, cy + 0.3 * scale),
        (cx - 0.5 * scale, cy + 3.6 * scale),
        (cx + 2.3 * scale, cy - 0.4 * scale),
        (cx + 0.1 * scale, cy - 0.4 * scale),
    ];
    canvas.fill_polygon(&pts, col);
}

/// Crisp 4-cubic-Bezier water droplet centered at `(cx, cy)`.
pub fn draw_water_droplet_icon(canvas: &D2dCanvas<'_>, cx: f32, cy: f32, scale: f32, col: D2D1_COLOR_F) {
    let s = scale;
    let start = (cx, cy - 8.0 * s);
    let segs = [
        ((cx + 2.0 * s, cy - 4.0 * s), (cx + 6.0 * s, cy + 1.0 * s), (cx + 6.0 * s, cy + 4.0 * s)),
        ((cx + 6.0 * s, cy + 6.8 * s), (cx + 3.3 * s, cy + 8.0 * s), (cx, cy + 8.0 * s)),
        ((cx - 3.3 * s, cy + 8.0 * s), (cx - 6.0 * s, cy + 6.8 * s), (cx - 6.0 * s, cy + 4.0 * s)),
        ((cx - 6.0 * s, cy + 1.0 * s), (cx - 2.0 * s, cy - 4.0 * s), (cx, cy - 8.0 * s)),
    ];
    canvas.fill_cubic_path(start, &segs, col);
}

pub fn draw_check_icon(canvas: &D2dCanvas<'_>, cx: f32, cy: f32, scale: f32, stroke: f32, col: D2D1_COLOR_F) {
    let pts = [
        (cx - 3.0 * scale, cy + 0.2 * scale),
        (cx - 0.8 * scale, cy + 2.5 * scale),
        (cx + 3.3 * scale, cy - 2.3 * scale),
    ];
    canvas.draw_polyline(&pts, stroke, false, col);
}

/// Vector speech bubble with crisp quote marks `""` for the Music Lyrics button.
pub fn draw_lyrics_quote_icon(canvas: &D2dCanvas<'_>, cx: f32, cy: f32, filled: bool, col: D2D1_COLOR_F) {
    if filled {
        canvas.fill_rounded_rect(cx - 7.5, cy - 5.8, 15.0, 10.6, 4.2, col);
        canvas.fill_triangle((cx - 4.5, cy + 4.2), (cx - 4.5, cy + 7.2), (cx - 1.2, cy + 4.2), col);
        let qcol = rgba(12, 14, 18, 1.0);
        canvas.fill_rounded_rect(cx - 3.6, cy - 2.5, 2.4, 3.8, 1.0, qcol);
        canvas.fill_rounded_rect(cx + 1.1, cy - 2.5, 2.4, 3.8, 1.0, qcol);
    } else {
        canvas.draw_rounded_rect(cx - 7.5, cy - 5.8, 15.0, 10.6, 4.2, 1.4, col);
        canvas.draw_polyline(&[(cx - 4.2, cy + 4.5), (cx - 4.2, cy + 7.0), (cx - 1.5, cy + 4.5)], 1.3, false, col);
        canvas.fill_rounded_rect(cx - 3.5, cy - 2.3, 2.2, 3.5, 0.9, col);
        canvas.fill_rounded_rect(cx + 1.2, cy - 2.3, 2.2, 3.5, 0.9, col);
    }
}

/// Crisp vector speaker with sound waves (or mute X) for the Music volume button.
pub fn draw_speaker_icon(canvas: &D2dCanvas<'_>, cx: f32, cy: f32, muted: bool, col: D2D1_COLOR_F) {
    canvas.fill_polygon(
        &[
            (cx - 6.2, cy - 2.4),
            (cx - 3.2, cy - 2.4),
            (cx + 0.5, cy - 5.4),
            (cx + 0.5, cy + 5.4),
            (cx - 3.2, cy + 2.4),
            (cx - 6.2, cy + 2.4),
        ],
        col,
    );
    if muted {
        canvas.draw_line(cx + 2.6, cy - 2.5, cx + 6.4, cy + 2.5, 1.4, col);
        canvas.draw_line(cx + 6.4, cy - 2.5, cx + 2.6, cy + 2.5, 1.4, col);
    } else {
        canvas.draw_cubic_path(
            (cx + 2.8, cy - 2.6),
            &[((cx + 4.3, cy - 1.2), (cx + 4.3, cy + 1.2), (cx + 2.8, cy + 2.6))],
            1.4,
            false,
            col,
        );
        canvas.draw_cubic_path(
            (cx + 4.7, cy - 4.6),
            &[((cx + 7.0, cy - 2.0), (cx + 7.0, cy + 2.0), (cx + 4.7, cy + 4.6))],
            1.4,
            false,
            col,
        );
    }
}
