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
/// When idle: timer is stopped -> 0 ticks, thread sleeps in MsgWaitForMultipleObjectsEx (~0% CPU).
pub struct FrameClock {
    timer: HANDLE,
    qpc_freq: i64,
    last_qpc: i64,
    start_qpc: i64,
    running: bool,
    pub refresh_period_sec: f64,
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
            refresh_period_sec,
        })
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

    /// Arms high-res waitable timer aligned to DWM next vblank + 1 ms.
    pub fn arm_next(&mut self) {
        let now = qpc_now();
        let mut due_100ns: i64 = -((self.refresh_period_sec * 10_000_000.0).round() as i64).max(40_000);

        let mut ti = DWM_TIMING_INFO {
            cbSize: std::mem::size_of::<DWM_TIMING_INFO>() as u32,
            ..Default::default()
        };
        if unsafe { DwmGetCompositionTimingInfo(None, &mut ti) }.is_ok() && ti.qpcRefreshPeriod > 0 {
            let period = ti.qpcRefreshPeriod as i64;
            self.refresh_period_sec = period as f64 / self.qpc_freq as f64;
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

fn query_refresh_period_sec(qpc_freq: i64) -> f64 {
    let mut ti = DWM_TIMING_INFO {
        cbSize: std::mem::size_of::<DWM_TIMING_INFO>() as u32,
        ..Default::default()
    };
    if unsafe { DwmGetCompositionTimingInfo(None, &mut ti) }.is_ok() && ti.qpcRefreshPeriod > 0 {
        return ti.qpcRefreshPeriod as f64 / qpc_freq.max(1) as f64;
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
