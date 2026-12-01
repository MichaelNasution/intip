/// Exact notch geometry table ported from nusa.exe function 0x14008c070 and 0x1400944de.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NotchGeom {
    pub w: f32,
    pub h: f32,
    pub radius: f32,
}

impl NotchGeom {
    pub fn lerp(self, other: Self, t: f32) -> Self {
        Self {
            w: self.w + (other.w - self.w) * t,
            h: self.h + (other.h - self.h) * t,
            radius: self.radius + (other.radius - self.radius) * t,
        }
    }

    pub fn scaled(self, scale: f32) -> Self {
        Self {
            w: (self.w * scale).round(),
            h: (self.h * scale).round(),
            radius: self.radius * scale,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompactKind {
    Minimal,
    Idle,
    Media,
    Hud,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExpandedKind {
    Standard,
    Lyrics,
}

// Exact constants verified in nusa.exe 0x14008c070 & 0x14009a07a..0x14009a084
pub const GEOM_MINIMAL: NotchGeom = NotchGeom { w: 150.0, h: 30.0, radius: 14.0 };
pub const GEOM_CLOSED: NotchGeom = NotchGeom { w: 160.0, h: 34.0, radius: 14.0 };
pub const GEOM_COMPACT_MEDIA: NotchGeom = NotchGeom { w: 316.0, h: 36.0, radius: 16.0 };
pub const GEOM_COMPACT_HUD: NotchGeom = NotchGeom { w: 310.0, h: 36.0, radius: 16.0 };
pub const GEOM_EXPANDED_STANDARD: NotchGeom = NotchGeom { w: 520.0, h: 172.0, radius: 30.0 };
pub const GEOM_EXPANDED_LYRICS: NotchGeom = NotchGeom { w: 520.0, h: 202.0, radius: 30.0 };

pub fn compact_geom(kind: CompactKind) -> NotchGeom {
    match kind {
        CompactKind::Minimal => GEOM_MINIMAL,
        CompactKind::Idle => GEOM_CLOSED,
        CompactKind::Media => GEOM_COMPACT_MEDIA,
        CompactKind::Hud => GEOM_COMPACT_HUD,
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
    fn geometry_matches_mechanics_json() {
        assert_eq!(compact_geom(CompactKind::Minimal), NotchGeom { w: 150.0, h: 30.0, radius: 14.0 });
        assert_eq!(compact_geom(CompactKind::Idle), NotchGeom { w: 160.0, h: 34.0, radius: 14.0 });
        assert_eq!(expanded_geom(ExpandedKind::Standard), NotchGeom { w: 520.0, h: 172.0, radius: 30.0 });
        assert_eq!(expanded_geom(ExpandedKind::Lyrics), NotchGeom { w: 520.0, h: 202.0, radius: 30.0 });
    }

    #[test]
    fn lerp_endpoints_exact() {
        let a = GEOM_CLOSED;
        let b = GEOM_EXPANDED_LYRICS;
        assert_eq!(a.lerp(b, 0.0), a);
        assert_eq!(a.lerp(b, 1.0), b);
    }
}
