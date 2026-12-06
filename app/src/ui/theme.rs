#![allow(dead_code)]

use crate::platform::gfx::rgba;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;

pub struct ThemeTokens;

impl ThemeTokens {
    pub const FONT_UI: &'static str = "Segoe UI";
    pub const DOT_ACTIVE_W: f32 = 15.0;
    pub const DOT_INACTIVE_W: f32 = 3.5;
    pub const DOT_HEIGHT: f32 = 3.5;
    pub const DOT_GAP: f32 = 5.0;

    // 5 disciplined font scales
    pub const FONT_XS: f32 = 10.0;
    pub const FONT_SM: f32 = 11.5;
    pub const FONT_BASE: f32 = 13.0;
    pub const FONT_LG: f32 = 16.0;
    pub const FONT_XL: f32 = 24.0;

    // 4 disciplined radius scales
    pub const RADIUS_SM: f32 = 6.0;
    pub const RADIUS_MD: f32 = 10.0;
    pub const RADIUS_LG: f32 = 14.0;
    pub const RADIUS_NOTCH: f32 = 30.0;

    pub fn notch_bg(style: &str) -> D2D1_COLOR_F {
        match style {
            "Obsidian" => rgba(0, 0, 0, 1.0),
            "FrostedGlass" => rgba(18, 22, 30, 0.90),
            "Midnight" => rgba(8, 12, 22, 0.96),
            "WarmSlate" => rgba(26, 23, 21, 0.96),
            _ => rgba(0, 0, 0, 1.0),
        }
    }

    pub fn settings_bg() -> D2D1_COLOR_F {
        rgba(28, 28, 30, 1.0)
    }

    pub fn settings_sidebar_bg() -> D2D1_COLOR_F {
        rgba(22, 22, 24, 1.0)
    }

    pub fn text_primary() -> D2D1_COLOR_F {
        rgba(248, 248, 248, 1.0)
    }

    pub fn text_secondary() -> D2D1_COLOR_F {
        rgba(191, 191, 194, 1.0)
    }

    pub fn text_muted() -> D2D1_COLOR_F {
        rgba(158, 158, 163, 1.0)
    }

    pub fn card_bg() -> D2D1_COLOR_F {
        rgba(255, 255, 255, 0.05)
    }

    pub fn card_border() -> D2D1_COLOR_F {
        rgba(255, 255, 255, 0.09)
    }

    pub fn pill_bg() -> D2D1_COLOR_F {
        rgba(255, 255, 255, 0.08)
    }

    pub fn pill_bg_active() -> D2D1_COLOR_F {
        rgba(255, 255, 255, 0.17)
    }

    pub fn dot_active() -> D2D1_COLOR_F {
        rgba(255, 255, 255, 0.95)
    }

    pub fn dot_inactive() -> D2D1_COLOR_F {
        rgba(255, 255, 255, 0.28)
    }

    pub fn accent_green() -> D2D1_COLOR_F {
        rgba(52, 199, 89, 1.0)
    }

    pub fn accent_blue() -> D2D1_COLOR_F {
        rgba(96, 165, 250, 1.0)
    }

    pub fn accent_blue_fill() -> D2D1_COLOR_F {
        rgba(37, 99, 235, 0.92)
    }

    pub fn accent_blue_soft() -> D2D1_COLOR_F {
        rgba(96, 165, 250, 0.16)
    }

    pub fn accent_blue_border() -> D2D1_COLOR_F {
        rgba(147, 197, 253, 0.55)
    }

    pub fn focus_ring() -> D2D1_COLOR_F {
        rgba(96, 165, 250, 0.85)
    }

    pub fn accent_amber() -> D2D1_COLOR_F {
        rgba(251, 191, 36, 1.0)
    }

    pub fn accent_rose() -> D2D1_COLOR_F {
        rgba(251, 113, 133, 1.0)
    }

    pub fn cta_bg() -> D2D1_COLOR_F {
        rgba(248, 248, 248, 1.0)
    }

    pub fn cta_fg() -> D2D1_COLOR_F {
        rgba(15, 23, 42, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::ThemeTokens;
    use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;

    fn linear(c: f32) -> f64 {
        let v = c as f64;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    }

    fn rel_luminance(c: D2D1_COLOR_F) -> f64 {
        0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b)
    }

    fn composite_on_black(c: D2D1_COLOR_F) -> D2D1_COLOR_F {
        D2D1_COLOR_F {
            r: c.r * c.a,
            g: c.g * c.a,
            b: c.b * c.a,
            a: 1.0,
        }
    }

    fn contrast(fg: D2D1_COLOR_F, bg: D2D1_COLOR_F) -> f64 {
        let l1 = rel_luminance(fg);
        let l2 = rel_luminance(composite_on_black(bg));
        let (hi, lo) = if l1 > l2 { (l1, l2) } else { (l2, l1) };
        (hi + 0.05) / (lo + 0.05)
    }

    fn composite_over(fg: D2D1_COLOR_F, bg: D2D1_COLOR_F) -> D2D1_COLOR_F {
        let base = composite_on_black(bg);
        D2D1_COLOR_F {
            r: fg.r * fg.a + base.r * (1.0 - fg.a),
            g: fg.g * fg.a + base.g * (1.0 - fg.a),
            b: fg.b * fg.a + base.b * (1.0 - fg.a),
            a: 1.0,
        }
    }

    #[test]
    fn text_tokens_pass_wcag_aa_on_all_surfaces() {
        let bgs = [
            ThemeTokens::notch_bg("Obsidian"),
            ThemeTokens::notch_bg("FrostedGlass"),
            ThemeTokens::notch_bg("Midnight"),
            ThemeTokens::notch_bg("WarmSlate"),
            ThemeTokens::settings_bg(),
        ];
        for bg in bgs {
            assert!(contrast(ThemeTokens::text_primary(), bg) >= 4.5);
            assert!(contrast(ThemeTokens::text_secondary(), bg) >= 4.5);
            assert!(contrast(ThemeTokens::text_muted(), bg) >= 4.5);
            let active_surface = composite_over(ThemeTokens::accent_blue_fill(), bg);
            assert!(contrast(ThemeTokens::text_primary(), active_surface) >= 4.5);
            let soft_surface = composite_over(ThemeTokens::accent_blue_soft(), bg);
            assert!(contrast(ThemeTokens::text_primary(), soft_surface) >= 4.5);
        }
    }
}
