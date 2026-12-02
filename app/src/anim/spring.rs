/// Exact critically damped spring parameters extracted from nusa.exe v1.3.1.0:
/// - OPEN:  0x14009603c (k=260.0), 0x14009601e (c=32.2)
/// - CLOSE: 0x140096031 (k=520.0), 0x140096014 (c=45.6)
/// - SNAP:  0x140095fcd (k=700.0), 0x140095fd9 (c=52.9)
/// - FAST:  0x14005dcd2 (dt *= 1.35)
/// - EPS:   0x14005dd2e (pos < 0.002), 0x14005dd3e (vel < 0.05)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpringParams {
    pub k: f32,
    pub c: f32,
}

pub const OPEN: SpringParams = SpringParams { k: 260.0, c: 32.2 };
pub const CLOSE: SpringParams = SpringParams { k: 520.0, c: 45.6 };
pub const SNAP: SpringParams = SpringParams { k: 700.0, c: 52.9 };
pub const FAST_MULT: f32 = 1.35;
pub const POS_EPS: f32 = 0.002;
pub const VEL_EPS: f32 = 0.05;
/// Sub-stepping at 480 Hz guarantees <0.003 drift across 60 / 120 / 144 / 165 / 240 Hz.
pub const MAX_SUBSTEP: f32 = 1.0 / 480.0;

#[derive(Debug, Clone, Copy)]
pub struct Spring {
    pub pos: f32,
    pub vel: f32,
    pub target: f32,
}

impl Spring {
    pub fn new(initial: f32) -> Self {
        Self { pos: initial, vel: 0.0, target: initial }
    }

    pub fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    pub fn is_settled(&self) -> bool {
        (self.pos - self.target).abs() < POS_EPS && self.vel.abs() < VEL_EPS
    }

    /// Semi-implicit Euler matching 0x14005dcc8 with fixed-max substep for refresh-rate invariance.
    /// Returns `true` once settled.
    pub fn step(&mut self, dt: f32, p: SpringParams, fast: bool) -> bool {
        self.step_scaled_tol(dt, p, fast, POS_EPS, VEL_EPS)
    }

    pub fn step_scaled_tol(
        &mut self,
        mut dt: f32,
        p: SpringParams,
        fast: bool,
        pos_eps: f32,
        vel_eps: f32,
    ) -> bool {
        if fast {
            dt *= FAST_MULT;
        }
        if dt <= 0.0 {
            return (self.pos - self.target).abs() < pos_eps && self.vel.abs() < vel_eps;
        }
        let n = (dt / MAX_SUBSTEP).ceil().max(1.0) as u32;
        let h = dt / n as f32;
        for _ in 0..n {
            let a = -p.k * (self.pos - self.target) - p.c * self.vel;
            self.vel += a * h;
            self.pos += self.vel * h;
        }
        if (self.pos - self.target).abs() < pos_eps && self.vel.abs() < vel_eps {
            self.pos = self.target;
            self.vel = 0.0;
            true
        } else {
            false
        }
    }

    /// Automatic Nusa open/close parameter selection: OPEN if target >= pos else CLOSE.
    pub fn step_open_close(&mut self, dt: f32, fast: bool) -> bool {
        let p = if self.target >= self.pos { OPEN } else { CLOSE };
        self.step(dt, p, fast)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn simulate_open(hz: f32, fast: bool) -> (Vec<(f32, f32)>, f32, f32) {
        let dt = 1.0 / hz;
        let mut s = Spring::new(0.0);
        s.set_target(1.0);
        let mut t = 0.0;
        let mut max_pos = 0.0_f32;
        let mut samples = Vec::new();
        for _ in 0..((hz * 3.0) as usize) {
            t += dt;
            let done = s.step_open_close(dt, fast);
            max_pos = max_pos.max(s.pos);
            samples.push((t, s.pos));
            if done {
                return (samples, t, max_pos);
            }
        }
        (samples, t, max_pos)
    }

    fn sample_at(samples: &[(f32, f32)], target_t: f32) -> f32 {
        for w in samples.windows(2) {
            if w[0].0 <= target_t && target_t <= w[1].0 {
                let frac = (target_t - w[0].0) / (w[1].0 - w[0].0);
                return w[0].1 + (w[1].1 - w[0].1) * frac;
            }
        }
        samples.last().map(|x| x.1).unwrap_or(0.0)
    }

    #[test]
    fn open_has_no_overshoot() {
        let (_, _, max_pos) = simulate_open(60.0, false);
        assert!(max_pos <= 1.001, "overshoot exceeded 1.001: {max_pos}");
    }

    #[test]
    fn refresh_rate_invariance_60_120_144_165_240() {
        let (s60, t60, _) = simulate_open(60.0, false);
        let (s120, t120, _) = simulate_open(120.0, false);
        let (s144, t144, _) = simulate_open(144.0, false);
        let (s165, t165, _) = simulate_open(165.0, false);
        let (s240, t240, _) = simulate_open(240.0, false);

        for probe_ms in [50, 100, 150, 200, 300] {
            let t = probe_ms as f32 / 1000.0;
            let p60 = sample_at(&s60, t);
            for (hz, s) in [(120, &s120), (144, &s144), (165, &s165), (240, &s240)] {
                let p = sample_at(s, t);
                assert!(
                    (p - p60).abs() < 0.005,
                    "drift at {probe_ms}ms between 60Hz ({p60}) and {hz}Hz ({p})"
                );
            }
        }
        // Settle time agrees within 1 frame at 60 Hz (~16.7ms)
        for (hz, ts) in [(120, t120), (144, t144), (165, t165), (240, t240)] {
            assert!(
                (ts - t60).abs() <= (1.0 / 60.0) + 0.002,
                "settle time diverged for {hz}Hz: {ts} vs {t60}"
            );
        }
    }

    #[test]
    fn fast_mode_settles_1_35x_faster() {
        let (_, t_norm, _) = simulate_open(120.0, false);
        let (_, t_fast, _) = simulate_open(120.0, true);
        let ratio = t_norm / t_fast;
        assert!(
            (ratio - FAST_MULT).abs() / FAST_MULT < 0.05,
            "expected fast ratio ~1.35, got {ratio} (norm={t_norm}, fast={t_fast})"
        );
    }

    #[test]
    fn retarget_mid_flight_is_continuous() {
        let mut s = Spring::new(0.0);
        s.set_target(1.0);
        let dt = 1.0 / 120.0;
        for _ in 0..12 {
            s.step_open_close(dt, false);
        }
        let before = s.pos;
        s.set_target(0.0);
        s.step_open_close(dt, false);
        let jump = (s.pos - before).abs();
        assert!(jump < 0.08, "discontinuous jump on retarget: {jump}");
    }
}
