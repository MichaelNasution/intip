#![allow(dead_code)]

use crate::platform::gfx::rgba;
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
