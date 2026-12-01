use crate::anim::spring::{Spring, SNAP};
use crate::notch::geometry::{compact_geom, expanded_geom, CompactKind, ExpandedKind, NotchGeom};

/// Estimate until Fase 0 TOKENS.md is measured from OBS recordings.
#[allow(dead_code)]
pub const HOVER_OPEN_DELAY_MS: u32 = 0;
pub const HOVER_CLOSE_DELAY_MS: u32 = 250;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellState {
    #[allow(dead_code)]
    Hidden,
    Collapsed(CompactKind),
    Expanded(ExpandedKind),
}

/// Pure animation & state machine driving all notch geometry and transitions.
pub struct NotchStateMachine {
    pub shell: ShellState,
    pub compact_kind: CompactKind,
    pub expanded_kind: ExpandedKind,
    pub open_spring: Spring,
    pub morph_spring: Spring,
    pub morph_from: NotchGeom,
    pub morph_to: NotchGeom,
    pub slide_spring: Spring,
    pub slide_dir: f32,
    pub sliding_pages: bool,
    pub is_pinned: bool,
    pub fullscreen_hidden: bool,
}

impl NotchStateMachine {
    pub fn new(initial_expanded: bool, compact: CompactKind, expanded: ExpandedKind) -> Self {
        let init_open = if initial_expanded { 1.0 } else { 0.0 };
        let exp_g = expanded_geom(expanded);
        Self {
            shell: if initial_expanded {
                ShellState::Expanded(expanded)
            } else {
                ShellState::Collapsed(compact)
            },
            compact_kind: compact,
            expanded_kind: expanded,
            open_spring: Spring::new(init_open),
            morph_spring: Spring::new(1.0),
            morph_from: exp_g,
            morph_to: exp_g,
            slide_spring: Spring::new(1.0),
            slide_dir: 1.0,
            sliding_pages: false,
            is_pinned: initial_expanded,
            fullscreen_hidden: false,
        }
    }

    pub fn is_expanded(&self) -> bool {
        matches!(self.shell, ShellState::Expanded(_))
    }

    pub fn expand(&mut self, kind: ExpandedKind) {
        self.expanded_kind = kind;
        let g = expanded_geom(kind);
        self.morph_from = g;
        self.morph_to = g;
        self.morph_spring = Spring::new(1.0);
        self.shell = ShellState::Expanded(kind);
        self.open_spring.set_target(1.0);
    }

    pub fn collapse(&mut self) {
        self.is_pinned = false;
        self.shell = ShellState::Collapsed(self.compact_kind);
        self.open_spring.set_target(0.0);
    }

    pub fn morph_expanded(&mut self, new_kind: ExpandedKind) {
        if self.expanded_kind == new_kind {
            return;
        }
        let cur = self.current_expanded_geom();
        self.expanded_kind = new_kind;
        self.morph_from = cur;
        self.morph_to = expanded_geom(new_kind);
        self.morph_spring = Spring::new(0.0);
        self.morph_spring.set_target(1.0);
        if self.is_expanded() {
            self.shell = ShellState::Expanded(new_kind);
        }
    }

    pub fn set_compact_kind(&mut self, kind: CompactKind) {
        self.compact_kind = kind;
        if matches!(self.shell, ShellState::Collapsed(_)) {
            self.shell = ShellState::Collapsed(kind);
        }
    }

    pub fn trigger_page_slide(&mut self, dir: f32) {
        self.slide_dir = if dir >= 0.0 { 1.0 } else { -1.0 };
        self.slide_spring = Spring::new(0.0);
        self.slide_spring.set_target(1.0);
        self.sliding_pages = true;
    }

    pub fn current_expanded_geom(&self) -> NotchGeom {
        self.morph_from.lerp(self.morph_to, self.morph_spring.pos.clamp(0.0, 1.0))
    }

    pub fn current_geom(&self, scale: f32) -> NotchGeom {
        let closed = compact_geom(self.compact_kind);
        let opened = self.current_expanded_geom();
        let t = self.open_spring.pos.clamp(0.0, 1.0);
        closed.lerp(opened, t).scaled(scale)
    }

    pub fn target_geom(&self, scale: f32) -> NotchGeom {
        if self.is_expanded() {
            expanded_geom(self.expanded_kind).scaled(scale)
        } else {
            compact_geom(self.compact_kind).scaled(scale)
        }
    }

    /// Advances all normalized springs by QPC `dt`. Returns `(settled, slide_just_finished)`.
    pub fn step(&mut self, dt: f32, fast: bool) -> (bool, bool) {
        let open_done = self.open_spring.step_open_close(dt, fast);
        let morph_done = self.morph_spring.step(dt, SNAP, fast);
        let mut slide_finished = false;
        let slide_done = if self.sliding_pages {
            let done = self.slide_spring.step(dt, SNAP, fast);
            if done {
                self.sliding_pages = false;
                slide_finished = true;
            }
            done
        } else {
            true
        };
        (open_done && morph_done && slide_done, slide_finished)
    }

    #[allow(dead_code)]
    pub fn is_settled(&self) -> bool {
        self.open_spring.is_settled()
            && self.morph_spring.is_settled()
            && (!self.sliding_pages || self.slide_spring.is_settled())
    }
}
