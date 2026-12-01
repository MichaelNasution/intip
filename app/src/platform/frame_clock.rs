use windows::core::Result;
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Graphics::Dwm::{DwmGetCompositionTimingInfo, DWM_TIMING_INFO};
use windows::Win32::Graphics::Gdi::{EnumDisplaySettingsW, DEVMODEW, ENUM_CURRENT_SETTINGS};
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows::Win32::System::Threading::{
    CancelWaitableTimer, CreateWaitableTimerExW, SetWaitableTimer, WaitForSingleObject,
    CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CREATE_WAITABLE_TIMER_MANUAL_RESET, TIMER_ALL_ACCESS,
};

/// Vblank-aligned QPC high-resolution frame clock (mirrors Nusa's frame pacing).
/// Automatically adapts to 60 / 120 / 144 / 165 Hz monitors (including multi-monitor & WM_DISPLAYCHANGE).
/// When idle: timer is stopped -> 0 ticks, thread sleeps in MsgWaitForMultipleObjectsEx (~0% CPU).
pub struct FrameClock {
    timer: HANDLE,
    qpc_freq: i64,
    last_qpc: i64,
    start_qpc: i64,
    running: bool,
    pub monitor_refresh_hz: u32,
    pub refresh_period_sec: f64,
}

pub fn effective_refresh_period_sec(dwm_period_sec: Option<f64>, monitor_hz: u32) -> f64 {
    let mon_period = if monitor_hz >= 30 {
        Some(1.0 / monitor_hz as f64)
    } else {
        None
    };
    match (dwm_period_sec, mon_period) {
        (Some(dwm_p), Some(mon_p)) => {
            let dwm_hz = 1.0 / dwm_p;
            // Honor the notch monitor's live refresh rate (60/120/144/165 Hz) when it differs from primary DWM
            if (dwm_hz - monitor_hz as f64).abs() > 2.0 {
                mon_p
            } else {
                dwm_p
            }
        }
        (Some(dwm_p), None) => dwm_p,
        (None, Some(mon_p)) => mon_p,
        (None, None) => 1.0 / 60.0,
    }
}

impl FrameClock {
    pub fn new() -> Result<Self> {
        let timer = unsafe {
            CreateWaitableTimerExW(
                None,
                None,
                CREATE_WAITABLE_TIMER_MANUAL_RESET | CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                TIMER_ALL_ACCESS.0,
            )?
        };
        let mut freq = 0i64;
        let mut now = 0i64;
        unsafe {
            let _ = QueryPerformanceFrequency(&mut freq);
            let _ = QueryPerformanceCounter(&mut now);
        }
        let refresh_period_sec = query_refresh_period_sec(freq);
        Ok(Self {
            timer,
            qpc_freq: freq.max(1),
            last_qpc: now,
            start_qpc: now,
            running: false,
            monitor_refresh_hz: 0,
            refresh_period_sec,
        })
    }

    pub fn set_monitor_refresh_hz(&mut self, hz: u32) {
        self.monitor_refresh_hz = hz;
        let dwm_p = query_dwm_period_sec(self.qpc_freq);
        self.refresh_period_sec = effective_refresh_period_sec(dwm_p, hz);
    }

    pub fn handle(&self) -> HANDLE {
        self.timer
    }

    pub fn running(&self) -> bool {
        self.running
    }

    pub fn start(&mut self) {
        if !self.running {
            self.running = true;
            self.last_qpc = qpc_now();
            self.arm_next();
        }
    }

    pub fn stop(&mut self) {
        if self.running {
            self.running = false;
            unsafe {
                let _ = CancelWaitableTimer(self.timer);
            }
        }
    }

    /// Arms high-res waitable timer aligned to DWM next vblank + 1 ms (or target monitor cadence for 60/120/144/165 Hz).
    pub fn arm_next(&mut self) {
        let now = qpc_now();
        let mut ti = DWM_TIMING_INFO {
            cbSize: std::mem::size_of::<DWM_TIMING_INFO>() as u32,
            ..Default::default()
        };
        let dwm_ok = unsafe { DwmGetCompositionTimingInfo(None, &mut ti) }.is_ok() && ti.qpcRefreshPeriod > 0;
        let dwm_period_sec = if dwm_ok {
            Some(ti.qpcRefreshPeriod as f64 / self.qpc_freq as f64)
        } else {
            None
        };

        self.refresh_period_sec = effective_refresh_period_sec(dwm_period_sec, self.monitor_refresh_hz);

        let mut due_100ns: i64 = -((self.refresh_period_sec * 10_000_000.0).round() as i64).clamp(10_000, 333_333);

        if dwm_ok {
            let dwm_p = dwm_period_sec.unwrap();
            let same_rate = self.monitor_refresh_hz < 30
                || ((1.0 / dwm_p) - self.monitor_refresh_hz as f64).abs() <= 2.0;
            if same_rate {
                let period = ti.qpcRefreshPeriod as i64;
                let vblank = ti.qpcVBlank as i64;
                let mut next = vblank;
                if next <= now {
                    let steps = (now - next) / period + 1;
                    next += steps * period;
                }
                let wait_qpc = (next - now).max(1);
                let wait_100ns = (wait_qpc as f64 / self.qpc_freq as f64 * 10_000_000.0) as i64 + 10_000; // +1 ms
                due_100ns = -wait_100ns.clamp(10_000, 333_333);
            }
        }

        unsafe {
            let _ = SetWaitableTimer(self.timer, &due_100ns, 0, None, None, false);
        }
    }

    pub fn fired(&self) -> bool {
        if !self.running {
            return false;
        }
        unsafe { WaitForSingleObject(self.timer, 0) == WAIT_OBJECT_0 }
    }

    /// Returns clamped QPC delta time in seconds [0, 0.05] and updates last_qpc.
    pub fn dt(&mut self) -> f32 {
        let now = qpc_now();
        let dt = ((now - self.last_qpc).max(0) as f64 / self.qpc_freq as f64).clamp(0.0, 0.05) as f32;
        self.last_qpc = now;
        dt
    }

    pub fn elapsed_ms(&self) -> f64 {
        let now = qpc_now();
        (now - self.start_qpc).max(0) as f64 / self.qpc_freq as f64 * 1000.0
    }
}

impl Drop for FrameClock {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.timer);
        }
    }
}

fn qpc_now() -> i64 {
    let mut now = 0i64;
    unsafe {
        let _ = QueryPerformanceCounter(&mut now);
    }
    now
}

fn query_dwm_period_sec(qpc_freq: i64) -> Option<f64> {
    let mut ti = DWM_TIMING_INFO {
        cbSize: std::mem::size_of::<DWM_TIMING_INFO>() as u32,
        ..Default::default()
    };
    if unsafe { DwmGetCompositionTimingInfo(None, &mut ti) }.is_ok() && ti.qpcRefreshPeriod > 0 {
        return Some(ti.qpcRefreshPeriod as f64 / qpc_freq.max(1) as f64);
    }
    None
}

fn query_refresh_period_sec(qpc_freq: i64) -> f64 {
    if let Some(p) = query_dwm_period_sec(qpc_freq) {
        return p;
    }
    let mut dm = DEVMODEW {
        dmSize: std::mem::size_of::<DEVMODEW>() as u16,
        ..Default::default()
    };
    if unsafe { EnumDisplaySettingsW(None, ENUM_CURRENT_SETTINGS, &mut dm) }.as_bool()
        && dm.dmDisplayFrequency >= 30
    {
        return 1.0 / dm.dmDisplayFrequency as f64;
    }
    1.0 / 60.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_adapts_60_120_144_165_hz() {
        for hz in [60_u32, 120, 144, 165] {
            let p = effective_refresh_period_sec(Some(1.0 / hz as f64), hz);
            assert!(((1.0 / p) - hz as f64).abs() < 0.01, "expected {hz}Hz");
        }
        // Secondary 165 Hz monitor when DWM reports 60 Hz primary
        let p_sec = effective_refresh_period_sec(Some(1.0 / 60.0), 165);
        assert!(((1.0 / p_sec) - 165.0).abs() < 0.01, "must honor 165Hz secondary monitor");

        // Primary 144 Hz fallback when DWM unavailable
        let p_fb = effective_refresh_period_sec(None, 144);
        assert!(((1.0 / p_fb) - 144.0).abs() < 0.01, "must fallback to 144Hz monitor rate");
    }
}
