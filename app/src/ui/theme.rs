use crate::platform::gfx::rgba;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;

/// Visual design tokens for Intip (estimated until reference/nusa/TOKENS.md is measured in Fase 0).
/// All colors, spacing, radii, and typography live here so Fase 5 tuning is a single-file update.
pub struct ThemeTokens;

impl ThemeTokens {
    pub const FONT_UI: &'static str = "Segoe UI";

    // Surface & border tokens
    pub fn notch_bg(theme: &str) -> D2D1_COLOR_F {
        match theme {
            "FrostedGlass" => rgba(15, 20, 30, 0.88),
            "Midnight" => rgba(10, 15, 30, 0.95),
            "WarmSlate" => rgba(22, 22, 27, 0.95),
            _ => rgba(9, 11, 16, 0.96),
        }
    }

    pub fn card_bg() -> D2D1_COLOR_F { rgba(255, 255, 255, 0.048) }
    pub fn card_border() -> D2D1_COLOR_F { rgba(255, 255, 255, 0.085) }
    pub fn pill_bg() -> D2D1_COLOR_F { rgba(255, 255, 255, 0.09) }
    pub fn pill_bg_active() -> D2D1_COLOR_F { rgba(255, 255, 255, 0.16) }
    pub fn cta_bg() -> D2D1_COLOR_F { rgba(241, 245, 249, 1.0) }
    pub fn cta_fg() -> D2D1_COLOR_F { rgba(9, 10, 14, 1.0) }

    // Text tokens
    pub fn text_primary() -> D2D1_COLOR_F { rgba(248, 250, 252, 1.0) }
    pub fn text_secondary() -> D2D1_COLOR_F { rgba(142, 152, 168, 1.0) }
    pub fn text_muted() -> D2D1_COLOR_F { rgba(98, 109, 125, 1.0) }

    // Accent tokens
    pub fn accent_blue() -> D2D1_COLOR_F { rgba(96, 165, 250, 1.0) }
    pub fn accent_green() -> D2D1_COLOR_F { rgba(52, 211, 153, 1.0) }
    pub fn accent_amber() -> D2D1_COLOR_F { rgba(251, 191, 36, 1.0) }
    pub fn accent_rose() -> D2D1_COLOR_F { rgba(251, 113, 133, 1.0) }

    // Page dot geometry tokens (DIP)
    pub const DOT_HEIGHT: f32 = 5.0;
    pub const DOT_INACTIVE_W: f32 = 5.0;
    pub const DOT_ACTIVE_W: f32 = 16.0;
    pub const DOT_GAP: f32 = 7.0;
    pub fn dot_active() -> D2D1_COLOR_F { rgba(241, 245, 249, 1.0) }
    pub fn dot_inactive() -> D2D1_COLOR_F { rgba(255, 255, 255, 0.28) }
}
