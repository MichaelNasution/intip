use crate::anim::spring::{Spring, CLOSE, OPEN, SNAP};
use crate::notch::geometry::{compact_geom, expanded_geom, CompactKind, ExpandedKind, NotchGeom};

pub const HOVER_OPEN_DELAY_MS: u32 = 90;
pub const HOVER_CLOSE_DELAY_MS: u32 = 250;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellState {
    #[allow(dead_code)]
    Hidden,
    Collapsed(CompactKind),
    Expanded(ExpandedKind),
}

/// Pure animation and state machine driving live 4D notch springs, morphing, and trackpad scrub.
pub struct NotchStateMachine {
    pub shell: ShellState,
    pub compact_kind: CompactKind,
    pub expanded_kind: ExpandedKind,
    pub compact_override_geom: Option<NotchGeom>,
    pub open_spring: Spring,
    pub w_spring: Spring,
    pub h_spring: Spring,
    pub r_spring: Spring,
    pub ear_spring: Spring,
    pub scale_spring: Spring,
    pub morph_fade_spring: Spring,
    pub morph_crossfading: bool,
    pub slide_spring: Spring,
    pub slide_dir: f32,
    pub sliding_pages: bool,
    pub scrub_canceling: bool,
    pub dots_hover_spring: Spring,
    pub lyric_scroll_spring: Spring,
    pub scrub_active: bool,
    pub scrub_offset: f32,
    pub scrub_from_geom: NotchGeom,
    pub scrub_to_geom: NotchGeom,
    pub is_pinned: bool,
    pub fullscreen_hidden: bool,
}

impl NotchStateMachine {
    pub fn new(
        initial_expanded: bool,
        compact: CompactKind,
        expanded: ExpandedKind,
        initial_scale: f32,
    ) -> Self {
        let init_open = if initial_expanded { 1.0 } else { 0.0 };
        let g = if initial_expanded {
            expanded_geom(expanded)
        } else {
            compact_geom(compact)
        };
        Self {
            shell: if initial_expanded {
                ShellState::Expanded(expanded)
            } else {
                ShellState::Collapsed(compact)
            },
            compact_kind: compact,
            expanded_kind: expanded,
            compact_override_geom: None,
            open_spring: Spring::new(init_open),
            w_spring: Spring::new(g.w),
            h_spring: Spring::new(g.h),
            r_spring: Spring::new(g.radius),
            ear_spring: Spring::new(g.ear),
            scale_spring: Spring::new(initial_scale),
            morph_fade_spring: Spring::new(1.0),
            morph_crossfading: false,
            slide_spring: Spring::new(1.0),
            slide_dir: 1.0,
            sliding_pages: false,
            scrub_canceling: false,
            dots_hover_spring: Spring::new(0.0),
            lyric_scroll_spring: Spring::new(0.0),
            scrub_active: false,
            scrub_offset: 0.0,
            scrub_from_geom: g,
            scrub_to_geom: g,
            is_pinned: initial_expanded,
            fullscreen_hidden: false,
        }
    }

    pub fn is_expanded(&self) -> bool {
        matches!(self.shell, ShellState::Expanded(_))
    }

    pub fn current_compact_geom(&self) -> NotchGeom {
        if let Some(ov) = self.compact_override_geom {
            if matches!(self.compact_kind, CompactKind::Lyrics | CompactKind::Idle) {
                return ov;
            }
        }
        compact_geom(self.compact_kind)
    }

    fn set_geom_targets(&mut self, g: NotchGeom) {
        self.w_spring.set_target(g.w);
        self.h_spring.set_target(g.h);
        self.r_spring.set_target(g.radius);
        self.ear_spring.set_target(g.ear);
    }

    fn snap_geom_immediate(&mut self, g: NotchGeom) {
        self.w_spring.pos = g.w;
        self.w_spring.target = g.w;
        self.w_spring.vel = 0.0;
        self.h_spring.pos = g.h;
        self.h_spring.target = g.h;
        self.h_spring.vel = 0.0;
        self.r_spring.pos = g.radius;
        self.r_spring.target = g.radius;
        self.r_spring.vel = 0.0;
        self.ear_spring.pos = g.ear;
        self.ear_spring.target = g.ear;
        self.ear_spring.vel = 0.0;
    }

    pub fn expand(&mut self, kind: ExpandedKind) {
        self.expanded_kind = kind;
        self.scrub_active = false;
        self.scrub_offset = 0.0;
        self.shell = ShellState::Expanded(kind);
        self.open_spring.set_target(1.0);
        self.set_geom_targets(expanded_geom(kind));
    }

    pub fn collapse(&mut self) {
        self.is_pinned = false;
        self.scrub_active = false;
        self.scrub_offset = 0.0;
        self.sliding_pages = false;
        self.scrub_canceling = false;
        self.morph_crossfading = false;
        self.dots_hover_spring.set_target(0.0);
        self.shell = ShellState::Collapsed(self.compact_kind);
        self.open_spring.set_target(0.0);
        self.set_geom_targets(self.current_compact_geom());
    }

    pub fn morph_expanded(&mut self, new_kind: ExpandedKind, crossfade: bool) {
        if self.expanded_kind == new_kind {
            return;
        }
        self.expanded_kind = new_kind;
        if self.is_expanded() {
            self.shell = ShellState::Expanded(new_kind);
            if !self.scrub_active {
                self.set_geom_targets(expanded_geom(new_kind));
            }
            if crossfade {
                self.sliding_pages = false;
                self.scrub_canceling = false;
                self.scrub_active = false;
                self.morph_fade_spring = Spring::new(0.0);
                self.morph_fade_spring.set_target(1.0);
                self.morph_crossfading = true;
            }
        }
    }

    pub fn set_compact_kind(&mut self, kind: CompactKind, override_geom: Option<NotchGeom>) {
        self.compact_kind = kind;
        self.compact_override_geom = if matches!(kind, CompactKind::Lyrics | CompactKind::Idle) {
            override_geom
        } else {
            None
        };
        if matches!(self.shell, ShellState::Collapsed(_)) {
            self.shell = ShellState::Collapsed(kind);
            self.set_geom_targets(self.current_compact_geom());
        }
    }

    pub fn set_size_scale_target(&mut self, scale: f32) {
        self.scale_spring.set_target(scale);
    }

    pub fn set_dots_hovered(&mut self, hovered: bool) {
        self.dots_hover_spring.set_target(if hovered { 1.0 } else { 0.0 });
    }

    /// Triggers a critically damped vertical line transition for live lyrics (`+1.0` forward, `-1.0` back).
    pub fn trigger_lyric_transition(&mut self, dir: f32) {
        self.lyric_scroll_spring.pos = dir.clamp(-1.0, 1.0);
        self.lyric_scroll_spring.target = 0.0;
        self.lyric_scroll_spring.vel = 0.0;
    }

    pub fn trigger_page_slide(&mut self, dir: f32) {
        self.morph_crossfading = false;
        self.scrub_active = false;
        self.scrub_canceling = false;
        self.scrub_offset = 0.0;
        self.slide_dir = if dir >= 0.0 { 1.0 } else { -1.0 };
        self.slide_spring = Spring::new(0.0);
        self.slide_spring.set_target(1.0);
        self.sliding_pages = true;
    }

    /// Accumulates horizontal trackpad delta (-1.0..1.0) with rubber-band clamping at edges.
    pub fn apply_trackpad_delta(
        &mut self,
        delta: f32,
        at_first: bool,
        at_last: bool,
        from_geom: NotchGeom,
        to_geom: NotchGeom,
    ) {
        if !self.is_expanded() {
            return;
        }
        self.morph_crossfading = false;
        self.sliding_pages = false;
        self.scrub_canceling = false;
        if !self.scrub_active {
            self.scrub_active = true;
            self.scrub_from_geom = from_geom;
        }
        self.scrub_to_geom = to_geom;

        let step = delta / 280.0;
        let pushing_left_edge = at_first && (self.scrub_offset + step) < 0.0;
        let pushing_right_edge = at_last && (self.scrub_offset + step) > 0.0;

        if pushing_left_edge || pushing_right_edge {
            self.scrub_offset = (self.scrub_offset + step * 0.18).clamp(-0.14, 0.14);
        } else {
            let max_neg = if at_first { -0.14 } else { -1.0 };
            let max_pos = if at_last { 0.14 } else { 1.0 };
            self.scrub_offset = (self.scrub_offset + step).clamp(max_neg, max_pos);
        }

        let frac = if pushing_left_edge || pushing_right_edge {
            0.0
        } else {
            self.scrub_offset.abs().clamp(0.0, 1.0)
        };
        let live = self.scrub_from_geom.lerp(self.scrub_to_geom, frac);
        self.snap_geom_immediate(live);
    }

    /// Resolves trackpad gesture release: returns `Some(+1 / -1)` when committing page change.
    pub fn finish_trackpad_scrub(&mut self, at_first: bool, at_last: bool) -> Option<i32> {
        if !self.scrub_active {
            return None;
        }
        let off = self.scrub_offset;
        self.scrub_active = false;
        self.scrub_offset = 0.0;

        let blocked = (off < 0.0 && at_first) || (off > 0.0 && at_last);
        if !blocked && off.abs() >= 0.22 {
            let dir = if off > 0.0 { 1.0 } else { -1.0 };
            self.slide_dir = dir;
            self.slide_spring = Spring::new(off.abs().clamp(0.0, 0.95));
            self.slide_spring.set_target(1.0);
            self.sliding_pages = true;
            self.scrub_canceling = false;
            Some(dir as i32)
        } else {
            self.slide_dir = if off >= 0.0 { 1.0 } else { -1.0 };
            self.slide_spring = Spring::new(off.abs().clamp(0.0, 0.95));
            self.slide_spring.set_target(0.0);
            self.sliding_pages = false;
            self.scrub_canceling = off.abs() > 0.005;
            self.set_geom_targets(expanded_geom(self.expanded_kind));
            None
        }
    }

    pub fn current_geom_unscaled(&self) -> NotchGeom {
        NotchGeom {
            w: self.w_spring.pos.max(1.0),
            h: self.h_spring.pos.max(1.0) + super::geometry::NAV_EXTRA_H * self.dots_hover_spring.pos,
            radius: self.r_spring.pos.max(4.0),
            ear: self.ear_spring.pos.max(0.0),
        }
    }

    pub fn current_geom(&self, _fallback_scale: f32) -> NotchGeom {
        self.current_geom_unscaled().scaled(self.scale_spring.pos)
    }

    pub fn target_geom(&self, _fallback_scale: f32) -> NotchGeom {
        let g = if self.is_expanded() {
            let mut g = expanded_geom(self.expanded_kind);
            g.h += super::geometry::NAV_EXTRA_H * self.dots_hover_spring.target;
            g
        } else {
            self.current_compact_geom()
        };
        g.scaled(self.scale_spring.target)
    }

    /// Advances all normalized and 4D geometry springs by QPC `dt`.
    /// Returns `(settled, slide_just_finished, morph_fade_just_finished)`.
    pub fn step(&mut self, dt: f32, fast: bool) -> (bool, bool, bool) {
        let open_done = self.open_spring.step_open_close(dt, fast);

        let geom_params = if self.is_expanded() {
            if self.open_spring.pos < 0.998 {
                OPEN
            } else {
                SNAP
            }
        } else {
            CLOSE
        };

        let w_done = self.w_spring.step_scaled_tol(dt, geom_params, fast, 0.35, 2.0);
        let h_done = self.h_spring.step_scaled_tol(dt, geom_params, fast, 0.35, 2.0);
        let r_done = self.r_spring.step_scaled_tol(dt, geom_params, fast, 0.15, 1.0);
        let e_done = self.ear_spring.step_scaled_tol(dt, geom_params, fast, 0.15, 1.0);
        let sc_done = self.scale_spring.step(dt, SNAP, fast);
        let dots_done = self.dots_hover_spring.step(dt, SNAP, fast);
        let lyric_done = if (self.lyric_scroll_spring.pos - self.lyric_scroll_spring.target).abs() > 0.002
            || self.lyric_scroll_spring.vel.abs() > 0.05
        {
            self.lyric_scroll_spring.step(dt, SNAP, fast)
        } else {
            self.lyric_scroll_spring.pos = self.lyric_scroll_spring.target;
            self.lyric_scroll_spring.vel = 0.0;
            true
        };

        let mut morph_fade_finished = false;
        let morph_done = if self.morph_crossfading {
            let done = self.morph_fade_spring.step(dt, SNAP, fast);
            if done {
                self.morph_crossfading = false;
                morph_fade_finished = true;
            }
            done
        } else {
            true
        };

        let mut slide_finished = false;
        let slide_done = if self.sliding_pages {
            let done = self.slide_spring.step(dt, SNAP, fast);
            if done {
                self.sliding_pages = false;
                slide_finished = true;
            }
            done
        } else if self.scrub_canceling {
            let done = self.slide_spring.step(dt, SNAP, fast);
            if done {
                self.scrub_canceling = false;
            }
            done
        } else if (self.slide_spring.pos - self.slide_spring.target).abs() > 0.002 {
            self.slide_spring.step(dt, SNAP, fast)
        } else {
            true
        };

        let settled = open_done
            && w_done
            && h_done
            && r_done
            && e_done
            && sc_done
            && dots_done
            && lyric_done
            && morph_done
            && slide_done
            && !self.scrub_canceling
            && !self.scrub_active;

        (settled, slide_finished, morph_fade_finished)
    }

    /// Resolves all automatic spring transitions immediately to their terminal state (used for reduced motion).
    /// Preserves slide/morph handover flags and active trackpad scrub preview without animated tail.
    pub fn snap_to_targets(&mut self) -> (bool, bool, bool) {
        self.open_spring.pos = self.open_spring.target;
        self.open_spring.vel = 0.0;
        self.w_spring.pos = self.w_spring.target;
        self.w_spring.vel = 0.0;
        self.h_spring.pos = self.h_spring.target;
        self.h_spring.vel = 0.0;
        self.r_spring.pos = self.r_spring.target;
        self.r_spring.vel = 0.0;
        self.ear_spring.pos = self.ear_spring.target;
        self.ear_spring.vel = 0.0;
        self.scale_spring.pos = self.scale_spring.target;
        self.scale_spring.vel = 0.0;
        self.dots_hover_spring.pos = self.dots_hover_spring.target;
        self.dots_hover_spring.vel = 0.0;
        self.lyric_scroll_spring.pos = 0.0;
        self.lyric_scroll_spring.target = 0.0;
        self.lyric_scroll_spring.vel = 0.0;

        let mut morph_fade_finished = false;
        if self.morph_crossfading {
            self.morph_fade_spring.pos = self.morph_fade_spring.target;
            self.morph_fade_spring.vel = 0.0;
            self.morph_crossfading = false;
            morph_fade_finished = true;
        }

        let mut slide_finished = false;
        if self.sliding_pages {
            self.slide_spring.pos = self.slide_spring.target;
            self.slide_spring.vel = 0.0;
            self.sliding_pages = false;
            slide_finished = true;
        } else if self.scrub_canceling {
            self.slide_spring.pos = self.slide_spring.target;
            self.slide_spring.vel = 0.0;
            self.scrub_canceling = false;
        } else {
            self.slide_spring.pos = self.slide_spring.target;
            self.slide_spring.vel = 0.0;
        }

        (!self.scrub_active, slide_finished, morph_fade_finished)
    }

    #[allow(dead_code)]
    pub fn is_settled(&self) -> bool {
        self.open_spring.is_settled()
            && (self.w_spring.pos - self.w_spring.target).abs() < 0.35
            && (self.h_spring.pos - self.h_spring.target).abs() < 0.35
            && self.scale_spring.is_settled()
            && self.dots_hover_spring.is_settled()
            && self.lyric_scroll_spring.is_settled()
            && (!self.morph_crossfading || self.morph_fade_spring.is_settled())
            && (!self.sliding_pages || self.slide_spring.is_settled())
            && (!self.scrub_canceling || self.slide_spring.is_settled())
            && !self.scrub_active
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_4d_spring_morphs_continuously_without_jumps() {
        let mut sm = NotchStateMachine::new(false, CompactKind::Idle, ExpandedKind::Standard, 1.0);
        sm.set_compact_kind(CompactKind::Lyrics, None);
        let prev_w = sm.current_geom(1.0).w;
        assert_eq!(prev_w, 160.0);
        sm.step(1.0 / 120.0, false);
        let next_w = sm.current_geom(1.0).w;
        assert!(next_w > prev_w && next_w < 360.0, "expected continuous morph, got {next_w}");

        sm.expand(ExpandedKind::Lyrics);
        let mid_w = sm.current_geom(1.0).w;
        assert!((mid_w - next_w).abs() < 1.0, "expand should preserve in-flight position");
    }

    #[test]
    fn trackpad_scrub_clamps_edges_and_commits() {
        let mut sm = NotchStateMachine::new(true, CompactKind::Media, ExpandedKind::Lyrics, 1.0);
        let g_lyr = expanded_geom(ExpandedKind::Lyrics);
        let g_std = expanded_geom(ExpandedKind::Standard);

        // Edge clamp when pushing left on first tab
        sm.apply_trackpad_delta(-200.0, true, false, g_lyr, g_lyr);
        assert!(sm.scrub_offset > -0.15 && sm.scrub_offset < 0.0);
        assert!(sm.finish_trackpad_scrub(true, false).is_none());

        // Forward scrub beyond threshold interpolates geometry and commits
        sm.apply_trackpad_delta(140.0, true, false, g_lyr, g_std);
        assert!(sm.scrub_offset >= 0.45);
        assert!(sm.current_geom_unscaled().w < 520.0 && sm.current_geom_unscaled().w > 400.0);
        assert_eq!(sm.finish_trackpad_scrub(true, false), Some(1));
    }

    #[test]
    fn morph_and_slide_are_mutually_exclusive() {
        let mut sm = NotchStateMachine::new(true, CompactKind::Media, ExpandedKind::Standard, 1.0);
        sm.trigger_page_slide(1.0);
        assert!(sm.sliding_pages);

        sm.morph_expanded(ExpandedKind::Lyrics, true);
        assert!(sm.morph_crossfading);
        assert!(!sm.sliding_pages, "morph_crossfading must cancel sliding_pages");

        sm.trigger_page_slide(-1.0);
        assert!(sm.sliding_pages);
        assert!(!sm.morph_crossfading, "trigger_page_slide must cancel morph_crossfading");
    }

    #[test]
    fn trackpad_scrub_cancel_springs_back_without_swapping() {
        let mut sm = NotchStateMachine::new(true, CompactKind::Media, ExpandedKind::Standard, 1.0);
        let g = expanded_geom(ExpandedKind::Standard);
        sm.apply_trackpad_delta(40.0, false, false, g, g); // off ~= 0.143 (< 0.22)
        assert!(sm.finish_trackpad_scrub(false, false).is_none());
        assert!(sm.scrub_canceling);

        // Immediately after cancel, spring must NOT be marked settled at tick 1
        let (settled, slide_fin, _) = sm.step(1.0 / 120.0, false);
        assert!(!slide_fin, "cancelled scrub must never emit slide_finished");
        assert!(!settled, "cancelled scrub must continue animating slide_spring back to 0");

        for _ in 0..180 {
            let (done, sf, _) = sm.step(1.0 / 120.0, false);
            assert!(!sf);
            if done { break; }
        }
        assert!(!sm.scrub_canceling);
        assert!(sm.slide_spring.pos.abs() < 0.01);
    }

    #[test]
    fn trackpad_scrub_music_lyrics_to_shelf_and_back_is_continuous() {
        let mut sm = NotchStateMachine::new(true, CompactKind::Media, ExpandedKind::Lyrics, 1.0);
        let g_lyr = expanded_geom(ExpandedKind::Lyrics);
        let g_std = expanded_geom(ExpandedKind::Standard);

        // Scrub right (Music+Lyrics -> Shelf)
        sm.apply_trackpad_delta(140.0, true, false, g_lyr, g_std);
        assert_eq!(sm.finish_trackpad_scrub(true, false), Some(1));
        sm.morph_expanded(ExpandedKind::Standard, false);
        for _ in 0..180 {
            let (settled, _, _) = sm.step(1.0 / 120.0, false);
            if settled { break; }
        }
        assert!((sm.current_geom_unscaled().w - g_std.w).abs() < 0.5);

        // Scrub left back to Music+Lyrics
        sm.apply_trackpad_delta(-140.0, false, false, g_std, g_lyr);
        let w_mid = sm.current_geom_unscaled().w;
        assert!(w_mid > g_std.w && w_mid < 520.0);
        assert_eq!(sm.finish_trackpad_scrub(false, false), Some(-1));
        sm.morph_expanded(ExpandedKind::Lyrics, false);
        for _ in 0..180 {
            let (settled, _, _) = sm.step(1.0 / 120.0, false);
            if settled { break; }
        }
        assert!((sm.current_geom_unscaled().w - 520.0).abs() < 0.5);
    }

    #[test]
    fn trackpad_scrub_reversing_direction_mid_gesture() {
        let mut sm = NotchStateMachine::new(true, CompactKind::Media, ExpandedKind::Standard, 1.0);
        let g_std = expanded_geom(ExpandedKind::Standard);
        let g_lyr = expanded_geom(ExpandedKind::Lyrics);

        sm.apply_trackpad_delta(90.0, false, false, g_std, g_std);
        assert!(sm.scrub_offset > 0.0);
        sm.apply_trackpad_delta(-180.0, false, false, g_std, g_lyr);
        assert!(sm.scrub_offset < 0.0);
        assert!(sm.current_geom_unscaled().w > g_std.w);
    }

    #[test]
    fn reduced_motion_snap_to_targets_resolves_transitions_in_one_update() {
        let mut sm = NotchStateMachine::new(false, CompactKind::Idle, ExpandedKind::Standard, 1.0);
        sm.expand(ExpandedKind::Lyrics);
        let (settled, slide_fin, morph_fin) = sm.snap_to_targets();
        assert!(settled && !slide_fin && !morph_fin);
        assert_eq!(sm.open_spring.pos, 1.0);
        assert_eq!(sm.w_spring.pos, expanded_geom(ExpandedKind::Lyrics).w);
        assert!(sm.is_settled());

        sm.trigger_page_slide(1.0);
        let (settled, slide_fin, morph_fin) = sm.snap_to_targets();
        assert!(settled && slide_fin && !morph_fin);
        assert!(!sm.sliding_pages);

        sm.morph_expanded(ExpandedKind::Standard, true);
        let (settled, slide_fin, morph_fin) = sm.snap_to_targets();
        assert!(settled && !slide_fin && morph_fin);
        assert!(!sm.morph_crossfading);
        assert_eq!(sm.w_spring.pos, expanded_geom(ExpandedKind::Standard).w);
    }

    #[test]
    fn lyric_scroll_spring_slides_and_snaps_under_reduced_motion() {
        let mut sm = NotchStateMachine::new(true, CompactKind::Lyrics, ExpandedKind::Lyrics, 1.0);
        sm.trigger_lyric_transition(1.0);
        assert!(!sm.is_settled());
        assert!((sm.lyric_scroll_spring.pos - 1.0).abs() < 0.001);

        sm.step(1.0 / 120.0, false);
        assert!(sm.lyric_scroll_spring.pos < 1.0 && sm.lyric_scroll_spring.pos >= 0.0);

        for _ in 0..180 {
            let (settled, _, _) = sm.step(1.0 / 120.0, false);
            if settled {
                break;
            }
        }
        assert!(sm.is_settled());
        assert!(sm.lyric_scroll_spring.pos.abs() < 0.01);

        sm.trigger_lyric_transition(-1.0);
        let (settled, _, _) = sm.snap_to_targets();
        assert!(settled);
        assert_eq!(sm.lyric_scroll_spring.pos, 0.0);
        assert_eq!(sm.lyric_scroll_spring.vel, 0.0);
    }
}
