use crate::model::mechanics;

/// Notch geometry with concave top-ear flare (`ear` DIP) for Classic mode.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NotchGeom {
    pub w: f32,
    pub h: f32,
    pub radius: f32,
    pub ear: f32,
}

impl NotchGeom {
    pub fn lerp(self, other: Self, t: f32) -> Self {
        Self {
            w: self.w + (other.w - self.w) * t,
            h: self.h + (other.h - self.h) * t,
            radius: self.radius + (other.radius - self.radius) * t,
            ear: self.ear + (other.ear - self.ear) * t,
        }
    }

    pub fn scaled(self, scale: f32) -> Self {
        Self {
            w: (self.w * scale).round(),
            h: (self.h * scale).round(),
            radius: self.radius * scale,
            ear: self.ear * scale,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompactKind {
    Minimal,
    Idle,
    Media,
    Lyrics,
    Hud,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExpandedKind {
    Standard,
    Lyrics,
}

pub const GEOM_MINIMAL: NotchGeom = NotchGeom {
    w: mechanics::MINIMAL_PILL_W,
    h: mechanics::MINIMAL_PILL_H,
    radius: mechanics::COMPACT_RADIUS,
    ear: 14.0,
};
pub const GEOM_CLOSED: NotchGeom = NotchGeom {
    w: mechanics::CLOSED_PILL_W,
    h: mechanics::CLOSED_PILL_H,
    radius: mechanics::COMPACT_RADIUS,
    ear: 16.0,
};
pub const GEOM_COMPACT_MEDIA: NotchGeom = NotchGeom {
    w: mechanics::COMPACT_MEDIA_W,
    h: mechanics::CLOSED_PILL_H,
    radius: mechanics::COMPACT_RADIUS,
    ear: 16.0,
};
pub const GEOM_COMPACT_LYRICS: NotchGeom = NotchGeom {
    w: mechanics::COMPACT_LYRICS_W,
    h: mechanics::CLOSED_PILL_H,
    radius: mechanics::COMPACT_RADIUS,
    ear: 16.0,
};
pub const GEOM_COMPACT_HUD: NotchGeom = NotchGeom {
    w: 290.0,
    h: 36.0,
    radius: 15.0,
    ear: 16.0,
};
pub const GEOM_EXPANDED_STANDARD: NotchGeom = NotchGeom {
    w: mechanics::EXPANDED_STD_W,
    h: mechanics::EXPANDED_STD_H,
    radius: 26.0,
    ear: 17.0,
};
pub const GEOM_EXPANDED_LYRICS: NotchGeom = NotchGeom {
    w: mechanics::EXPANDED_LYRICS_W,
    h: mechanics::EXPANDED_LYRICS_H,
    radius: mechanics::EXPANDED_RADIUS,
    ear: 17.0,
};

pub fn compact_geom(kind: CompactKind) -> NotchGeom {
    match kind {
        CompactKind::Minimal => GEOM_MINIMAL,
        CompactKind::Idle => GEOM_CLOSED,
        CompactKind::Media => GEOM_COMPACT_MEDIA,
        CompactKind::Lyrics => GEOM_COMPACT_LYRICS,
        CompactKind::Hud => GEOM_COMPACT_HUD,
    }
}

pub fn compact_lyrics_geom(text_width_dip: f32) -> NotchGeom {
    NotchGeom {
        w: (text_width_dip + 56.0).clamp(260.0, mechanics::COMPACT_LYRICS_MAX_W),
        h: mechanics::CLOSED_PILL_H,
        radius: mechanics::COMPACT_RADIUS,
        ear: 16.0,
    }
}

pub fn expanded_geom(kind: ExpandedKind) -> NotchGeom {
    match kind {
        ExpandedKind::Standard => GEOM_EXPANDED_STANDARD,
        ExpandedKind::Lyrics => GEOM_EXPANDED_LYRICS,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn geometry_matches_nusa_tokens() {
        assert_eq!(GEOM_MINIMAL.w, 150.0);
        assert_eq!(GEOM_MINIMAL.h, 30.0);
        assert_eq!(GEOM_CLOSED.w, 160.0);
        assert_eq!(GEOM_CLOSED.h, 34.0);
        assert_eq!(GEOM_CLOSED.radius, 14.0);
        assert_eq!(GEOM_COMPACT_MEDIA.w, 204.0);
        assert_eq!(GEOM_EXPANDED_STANDARD.w, 400.0);
        assert_eq!(GEOM_EXPANDED_STANDARD.h, 180.0);
        assert_eq!(GEOM_EXPANDED_LYRICS.w, 520.0);
        assert_eq!(GEOM_EXPANDED_LYRICS.h, 202.0);
        assert_eq!(GEOM_EXPANDED_LYRICS.radius, 30.0);
    }

    #[test]
    fn lerp_and_scale_exact() {
        assert_eq!(GEOM_CLOSED.lerp(GEOM_EXPANDED_LYRICS, 0.0), GEOM_CLOSED);
        assert_eq!(GEOM_CLOSED.lerp(GEOM_EXPANDED_LYRICS, 1.0), GEOM_EXPANDED_LYRICS);
        let s115 = GEOM_EXPANDED_LYRICS.scaled(1.15);
        assert_eq!(s115.w, 598.0);
        let s150 = GEOM_EXPANDED_LYRICS.scaled(1.50);
        assert_eq!(s150.w, 780.0);
        assert_eq!(s150.h, 303.0);
    }
}
