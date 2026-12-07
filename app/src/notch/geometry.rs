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
    Peek,
    Minimal,
    Idle,
    Media,
    Lyrics,
    Hud,
    PopupCard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExpandedKind {
    Standard,
    Lyrics,
    TodoCalendar(u8),
    TodoNotes,
    AskOverlay,
}

pub const GEOM_PEEK: NotchGeom = NotchGeom {
    w: mechanics::PEEK_PILL_W,
    h: mechanics::PEEK_PILL_H,
    radius: 3.0,
    ear: 0.0,
};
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
    h: mechanics::MINIMAL_PILL_H,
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
    w: mechanics::COMPACT_HUD_W,
    h: mechanics::COMPACT_HUD_H,
    radius: 15.0,
    ear: 16.0,
};
pub const GEOM_POPUP_CARD: NotchGeom = NotchGeom {
    w: mechanics::POPUP_CARD_W,
    h: mechanics::POPUP_CARD_H,
    radius: mechanics::POPUP_CARD_R,
    ear: 16.0,
};
pub const GEOM_EXPANDED_STANDARD: NotchGeom = NotchGeom {
    w: mechanics::EXPANDED_STD_W,
    h: mechanics::EXPANDED_STD_H,
    radius: 28.0,
    ear: 17.0,
};
pub const GEOM_EXPANDED_LYRICS: NotchGeom = NotchGeom {
    w: mechanics::EXPANDED_LYRICS_W,
    h: mechanics::EXPANDED_LYRICS_H,
    radius: mechanics::EXPANDED_RADIUS,
    ear: 17.0,
};
pub const GEOM_EXPANDED_ASK: NotchGeom = NotchGeom {
    w: mechanics::EXPANDED_ASK_W,
    h: mechanics::EXPANDED_ASK_H,
    radius: 26.0,
    ear: 17.0,
};
pub const GEOM_EXPANDED_NOTES: NotchGeom = NotchGeom {
    w: mechanics::EXPANDED_NOTES_W,
    h: mechanics::EXPANDED_NOTES_H,
    radius: 28.0,
    ear: 17.0,
};

/// Extra space below the page while the navigation capsule is open.
pub const NAV_EXTRA_H: f32 = 30.0;

pub fn compact_geom(kind: CompactKind) -> NotchGeom {
    match kind {
        CompactKind::Peek => GEOM_PEEK,
        CompactKind::Minimal => GEOM_MINIMAL,
        CompactKind::Idle => GEOM_CLOSED,
        CompactKind::Media => GEOM_COMPACT_MEDIA,
        CompactKind::Lyrics => GEOM_COMPACT_LYRICS,
        CompactKind::Hud => GEOM_COMPACT_HUD,
        CompactKind::PopupCard => GEOM_POPUP_CARD,
    }
}

pub fn compact_lyrics_geom(text_width_dip: f32) -> NotchGeom {
    NotchGeom {
        w: (text_width_dip + 56.0).clamp(240.0, mechanics::COMPACT_LYRICS_MAX_W),
        h: mechanics::CLOSED_PILL_H,
        radius: mechanics::COMPACT_RADIUS,
        ear: 16.0,
    }
}

pub fn compact_idle_geom(idle_view: &str, show_date_time: bool) -> NotchGeom {
    match idle_view {
        "IHSG" => NotchGeom {
            w: 210.0,
            h: mechanics::CLOSED_PILL_H,
            radius: mechanics::COMPACT_RADIUS,
            ear: 16.0,
        },
        "Both" if show_date_time => NotchGeom {
            w: 264.0,
            h: mechanics::CLOSED_PILL_H,
            radius: mechanics::COMPACT_RADIUS,
            ear: 16.0,
        },
        "Both" => NotchGeom {
            w: 210.0,
            h: mechanics::CLOSED_PILL_H,
            radius: mechanics::COMPACT_RADIUS,
            ear: 16.0,
        },
        _ => GEOM_CLOSED,
    }
}

pub fn expanded_calendar_geom(weeks: u8) -> NotchGeom {
    let wks = weeks.clamp(4, 6) as f32;
    let cal_h = ((wks - 1.0) * 17.0 + 99.0).max(140.0) + 32.0;
    NotchGeom {
        w: mechanics::EXPANDED_CALENDAR_W,
        h: cal_h.round().max(204.0),
        radius: 28.0,
        ear: 17.0,
    }
}

pub fn expanded_geom(kind: ExpandedKind) -> NotchGeom {
    match kind {
        ExpandedKind::Standard => GEOM_EXPANDED_STANDARD,
        ExpandedKind::Lyrics => GEOM_EXPANDED_LYRICS,
        ExpandedKind::TodoCalendar(weeks) => expanded_calendar_geom(weeks),
        ExpandedKind::TodoNotes => GEOM_EXPANDED_NOTES,
        ExpandedKind::AskOverlay => GEOM_EXPANDED_ASK,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn geometry_tokens_match_spec() {
        assert_eq!(GEOM_PEEK.w, 56.0);
        assert_eq!(GEOM_PEEK.h, 6.0);
        assert_eq!(GEOM_MINIMAL.w, 150.0);
        assert_eq!(GEOM_MINIMAL.h, 30.0);
        assert_eq!(GEOM_CLOSED.w, 160.0);
        assert_eq!(GEOM_CLOSED.h, 34.0);
        assert_eq!(GEOM_CLOSED.radius, 14.0);
        assert_eq!(GEOM_COMPACT_MEDIA.w, 150.0);
        assert_eq!(GEOM_COMPACT_HUD.w, 320.0);
        assert_eq!(GEOM_COMPACT_HUD.h, 36.0);
        assert_eq!(GEOM_POPUP_CARD.w, 310.0);
        assert_eq!(GEOM_POPUP_CARD.h, 60.0);
        assert_eq!(GEOM_EXPANDED_STANDARD.w, 396.0);
        assert_eq!(GEOM_EXPANDED_STANDARD.h, 172.0);
        assert_eq!(GEOM_EXPANDED_LYRICS.w, 520.0);
        assert_eq!(GEOM_EXPANDED_LYRICS.h, 172.0);
        assert_eq!(GEOM_EXPANDED_LYRICS.radius, 30.0);
        let cal5 = expanded_calendar_geom(5);
        assert_eq!(cal5.w, 644.0);
        assert!(cal5.h >= 199.0);
        assert_eq!(GEOM_EXPANDED_ASK.w, 560.0);
        assert_eq!(GEOM_EXPANDED_ASK.h, 276.0);
    }

    #[test]
    fn lerp_and_scale_exact() {
        assert_eq!(GEOM_CLOSED.lerp(GEOM_EXPANDED_LYRICS, 0.0), GEOM_CLOSED);
        assert_eq!(GEOM_CLOSED.lerp(GEOM_EXPANDED_LYRICS, 1.0), GEOM_EXPANDED_LYRICS);
        let s115 = GEOM_EXPANDED_LYRICS.scaled(1.15);
        assert_eq!(s115.w, 598.0);
        let s150 = GEOM_EXPANDED_LYRICS.scaled(1.50);
        assert_eq!(s150.w, 780.0);
        assert_eq!(s150.h, 258.0);
    }

    #[test]
    fn compact_idle_geom_sizes_for_clock_ihsg_and_both() {
        assert_eq!(compact_idle_geom("Clock", true), GEOM_CLOSED);
        assert_eq!(compact_idle_geom("IHSG", true).w, 210.0);
        assert_eq!(compact_idle_geom("Both", true).w, 264.0);
        assert_eq!(compact_idle_geom("Both", false).w, 210.0);
    }
}
