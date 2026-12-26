//! Live system status sampled for the capsule taskbar (CPU, memory, battery and clock).

use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::{GetLocalTime, GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;

const GIB: f64 = 1024.0 * 1024.0 * 1024.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BatteryStatus {
    pub percent: u8,
    pub plugged_in: bool,
    pub charging: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClockInfo {
    pub hour: u32,
    pub minute: u32,
    pub day: u32,
    pub weekday: u32,
    pub month: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SystemStats {
    pub cpu_percent: Option<f32>,
    pub mem_percent: Option<f32>,
    pub mem_used_gb: Option<f32>,
    pub mem_total_gb: Option<f32>,
    pub battery: Option<BatteryStatus>,
    pub clock: ClockInfo,
}

impl SystemStats {
    pub fn cpu_text(&self) -> Option<String> {
        self.cpu_percent.map(|v| format!("{:.0}%", v.clamp(0.0, 100.0)))
    }

    pub fn memory_text(&self) -> Option<String> {
        match (self.mem_percent, self.mem_used_gb) {
            (Some(p), Some(g)) => Some(format!("{:.0}% {:.1} GB", p.clamp(0.0, 100.0), g)),
            (Some(p), None) => Some(format!("{:.0}%", p.clamp(0.0, 100.0))),
            _ => None,
        }
    }

    pub fn battery_text(&self) -> Option<String> {
        self.battery.as_ref().map(|b| format!("{}%", b.percent))
    }

    pub fn date_text(&self) -> String {
        let wd = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"]
            .get(self.clock.weekday as usize)
            .copied()
            .unwrap_or("Mon");
        format!("{} {}", self.clock.day, wd)
    }

    pub fn time_text(&self) -> String {
        format!("{:02}:{:02}", self.clock.hour, self.clock.minute)
    }
}

pub struct Sampler {
    cpu_prev: Option<(u64, u64)>,
}

impl Default for Sampler {
    fn default() -> Self {
        Self::new()
    }
}

fn ft(t: FILETIME) -> u64 {
    ((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64
}

/// (percent, plugged in, charging); None without a battery.
fn power() -> Option<BatteryStatus> {
    let mut ps = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut ps).ok()? };
    if ps.BatteryFlag == 128 || ps.BatteryLifePercent > 100 {
        return None;
    }
    let ac = ps.ACLineStatus == 1;
    Some(BatteryStatus {
        percent: ps.BatteryLifePercent,
        plugged_in: ac,
        charging: ac && ps.BatteryFlag & 8 != 0,
    })
}

fn memory() -> (Option<f32>, Option<f32>, Option<f32>) {
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    if unsafe { GlobalMemoryStatusEx(&mut m) }.is_err() {
        return (None, None, None);
    }
    let total = m.ullTotalPhys;
    let used = total.saturating_sub(m.ullAvailPhys);
    let percent = if total > 0 { (used as f64 * 100.0 / total as f64) as f32 } else { m.dwMemoryLoad as f32 };
    (
        Some(percent.clamp(0.0, 100.0)),
        Some((used as f64 / GIB) as f32),
        Some((total as f64 / GIB) as f32),
    )
}

fn clock() -> ClockInfo {
    let t = unsafe { GetLocalTime() };
    ClockInfo {
        hour: t.wHour as u32,
        minute: t.wMinute as u32,
        day: t.wDay as u32,
        weekday: t.wDayOfWeek as u32,
        month: t.wMonth as u32,
    }
}

impl Sampler {
    pub fn new() -> Self {
        Self { cpu_prev: None }
    }

    pub fn sample(&mut self) -> SystemStats {
        let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
        let mut cpu_percent = None;
        if unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.is_ok() {
            let (i, t) = (ft(idle), ft(kernel) + ft(user)); // kernel time includes idle
            if let Some((pi, pt)) = self.cpu_prev {
                let dt = t.saturating_sub(pt);
                if dt > 0 {
                    cpu_percent = Some((1.0 - i.saturating_sub(pi) as f32 / dt as f32).clamp(0.0, 1.0) * 100.0);
                }
            }
            self.cpu_prev = Some((i, t));
        }
        let (mem_percent, mem_used_gb, mem_total_gb) = memory();
        SystemStats {
            cpu_percent,
            mem_percent,
            mem_used_gb,
            mem_total_gb,
            battery: power(),
            clock: clock(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stats() -> SystemStats {
        SystemStats {
            cpu_percent: Some(39.0),
            mem_percent: Some(85.0),
            mem_used_gb: Some(27.04),
            mem_total_gb: Some(31.8),
            battery: Some(BatteryStatus { percent: 84, plugged_in: false, charging: false }),
            clock: ClockInfo { hour: 12, minute: 12, day: 1, weekday: 2, month: 12 },
        }
    }

    #[test]
    fn formats_texts() {
        let s = stats();
        assert_eq!(s.cpu_text().as_deref(), Some("39%"));
        assert_eq!(s.memory_text().as_deref(), Some("85% 27.0 GB"));
        assert_eq!(s.battery_text().as_deref(), Some("84%"));
        assert_eq!(s.time_text(), "12:12");
    }

    #[test]
    fn formats_date_with_weekday() {
        assert_eq!(stats().date_text(), "1 Tue");
        let mut s = stats();
        s.clock.weekday = 0;
        assert_eq!(s.date_text(), "1 Sun");
        s.clock.weekday = 7;
        assert_eq!(s.date_text(), "1 Mon");
    }

    #[test]
    fn clamps_percentages() {
        let mut s = stats();
        s.cpu_percent = Some(140.0);
        s.mem_percent = Some(-5.0);
        assert_eq!(s.cpu_text().as_deref(), Some("100%"));
        assert_eq!(s.memory_text().as_deref(), Some("0% 27.0 GB"));
        s.cpu_percent = None;
        s.mem_percent = None;
        assert_eq!(s.cpu_text(), None);
        assert_eq!(s.memory_text(), None);
    }

    #[test]
    fn missing_battery_or_partial_memory() {
        let mut s = stats();
        s.battery = None;
        assert_eq!(s.battery_text(), None);
        s.mem_used_gb = None;
        assert_eq!(s.memory_text().as_deref(), Some("85%"));
    }

    #[test]
    fn default_sampler_has_no_cpu_baseline() {
        assert_eq!(Sampler::default().cpu_prev, None);
        assert_eq!(Sampler::new().cpu_prev, None);
    }
}
