//! Live system status sampled for the capsule taskbar (CPU, memory, battery, clock and input method).

use std::cell::RefCell;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{FILETIME, LPARAM, WPARAM};
use windows::Win32::Globalization::{GetLocaleInfoW, LOCALE_SISO639LANGNAME, LOCALE_SISO639LANGNAME2};
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows::Win32::System::Memory::IsBadStringPtrW;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::{GetLocalTime, GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;
use windows::Win32::UI::Input::Ime::{ImmGetDefaultIMEWnd, ImmIsIME, IMC_SETCONVERSIONMODE, IME_CMODE_NATIVE};
use windows::Win32::UI::Input::KeyboardAndMouse::GetKeyboardLayout;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId, SendMessageTimeoutW, SMTO_ABORTIFHUNG, WM_IME_CONTROL};

const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
/// IMC_GETCONVERSIONMODE / IMC_GETOPENSTATUS: not exposed by the windows crate, but the values are stable in imm.h.
const IMC_GETCONVERSIONMODE: u32 = 0x0001;
const IMC_GETOPENSTATUS: u32 = 0x0005;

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

/// Branding icon registered by a third-party text service (IconFile + IconIndex).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InputIcon {
    pub file: String,
    pub index: i32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InputMethod {
    /// Left button: 中/英 (or the IME's native glyph); None when the layout has no mode toggle.
    pub mode: Option<String>,
    /// Right button: the keyboard layout / IME badge (拼, ENG, …).
    pub layout: String,
    pub lang: u32,
    pub conversion: Option<u32>,
    /// Third-party IME branding icon; None for Windows built-in IMEs and plain keyboard layouts.
    pub icon: Option<InputIcon>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SystemStats {
    pub cpu_percent: Option<f32>,
    pub mem_percent: Option<f32>,
    pub mem_used_gb: Option<f32>,
    pub mem_total_gb: Option<f32>,
    pub battery: Option<BatteryStatus>,
    pub clock: ClockInfo,
    pub input_method: InputMethod,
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
    last_input: InputMethod,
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

fn locale_info(lang: u32, kind: u32) -> Option<String> {
    let mut buf = [0u16; 32];
    let n = unsafe { GetLocaleInfoW(lang, kind, Some(&mut buf)) };
    if n <= 1 {
        return None;
    }
    let n = (n as usize - 1).min(buf.len());
    let s = String::from_utf16_lossy(&buf[..n]);
    (!s.is_empty()).then_some(s)
}

fn language_code(lang: u32) -> String {
    locale_info(lang, LOCALE_SISO639LANGNAME2)
        .or_else(|| locale_info(lang, LOCALE_SISO639LANGNAME))
        .map(|s| s.to_uppercase())
        .unwrap_or_else(|| format!("{lang:04X}"))
}

/// Text for the left button of the status capsule input indicator: 中/英 for Chinese IMEs,
/// native glyphs for Japanese/Korean IMEs, and None for a plain keyboard layout.
pub fn input_mode_label(lang: u16, conversion: Option<u32>) -> Option<String> {
    let primary = lang & 0x03ff;
    let native = conversion.is_some_and(|m| m & IME_CMODE_NATIVE.0 != 0);
    match primary {
        0x04 => conversion.map(|_| if native { "中" } else { "英" }.into()),
        0x11 => conversion.map(|m| {
            if native {
                if m & 0x0002 != 0 { "カ" } else { "あ" }.into()
            } else {
                "A".into()
            }
        }),
        0x12 => conversion.map(|_| if native { "가" } else { "A" }.into()),
        _ => None,
    }
}

/// Text/icon for the right button: the keyboard layout / IME badge.
pub fn input_layout_label(lang: u16, conversion: Option<u32>) -> String {
    let primary = lang & 0x03ff;
    match primary {
        0x04 if conversion.is_some() => "拼".into(),
        _ => language_code(lang as u32),
    }
}

/// Windows' own input switcher (`InputSwitch.dll`) knows the active TSF profile for the foreground
/// window, including third-party IMEs that share the same HKL as Microsoft Pinyin. Its
/// `GetCurrentProfile` returns the profile's localized name and branding icon file.
mod input_switch {
    #![allow(non_snake_case)]
    use windows::core::{GUID, HRESULT};
    use windows::Win32::Foundation::{POINT, RECT};

    pub const CLSID_INPUT_SWITCH_CONTROL: GUID = GUID::from_u128(0xb9bc2a50_43c3_41aa_a086_5db14e184bae);

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct ProfileData {
        pub hkl: usize,
        pub short_name: *const u16,
        pub language_name: *const u16,
        pub layout_name: *const u16,
        pub description: *const u16,
        pub flags: u64,
        pub pad48: usize,
        pub field56: u64,
        pub language_tag: *const u16,
        pub font_name: *const u16,
        pub field80: u64,
        pub pad88: usize,
        pub icon_file: *const u16,
        pub icon_index: u32,
        pub pad108: u32,
        pub pad112: [usize; 8],
    }

    impl Default for ProfileData {
        fn default() -> Self {
            unsafe { std::mem::zeroed() }
        }
    }

    #[windows::core::interface("b9bc2a50-43c3-41aa-a082-5db14e184bae")]
    pub unsafe trait IInputSwitchControl: windows::core::IUnknown {
        fn Init(&self, client_type: i32) -> HRESULT;
        fn SetCallback(&self, cb: *mut core::ffi::c_void) -> HRESULT;
        fn ShowInputSwitch(&self, rect: *const RECT) -> HRESULT;
        fn GetProfileCount(&self, count: *mut u32, ime_present: *mut i32) -> HRESULT;
        fn GetCurrentProfile(&self, data: *mut ProfileData) -> HRESULT;
        fn RegisterHotkeys(&self) -> HRESULT;
        fn ClickImeModeItem(&self, kind: i32, point: POINT, rect: *const RECT) -> HRESULT;
        fn ForceHide(&self) -> HRESULT;
        fn ShowTouchKeyboardInputSwitch(&self, rect: *const RECT, align: i32, a3: i32, a4: u32, a5: i32) -> HRESULT;
        fn GetContextFlags(&self, flags: *mut u32) -> HRESULT;
        fn SetContextOverrideMode(&self, mode: i32) -> HRESULT;
        fn GetCurrentImeModeItem(&self, data: *mut core::ffi::c_void) -> HRESULT;
        fn ActivateInputProfile(&self, profile: *const u16) -> HRESULT;
        fn SetUserSid(&self, sid: *const u16) -> HRESULT;
    }

    pub fn create() -> Option<IInputSwitchControl> {
        let control: IInputSwitchControl =
            unsafe { windows::Win32::System::Com::CoCreateInstance(&CLSID_INPUT_SWITCH_CONTROL, None, windows::Win32::System::Com::CLSCTX_INPROC_SERVER) }.ok()?;
        if unsafe { control.Init(0) }.is_err() {
            return None;
        }
        Some(control)
    }

    pub fn current_profile(control: &IInputSwitchControl) -> Option<ProfileData> {
        let mut data = ProfileData::default();
        if unsafe { control.GetCurrentProfile(&mut data) }.is_err() {
            return None;
        }
        Some(data)
    }
}

use input_switch::IInputSwitchControl;

thread_local! {
    #[allow(clippy::missing_const_for_thread_local)]
    static INPUT_SWITCH: RefCell<Option<IInputSwitchControl>> = const { RefCell::new(None) };
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn expand_env(s: &str) -> String {
    if !s.contains('%') {
        return s.to_string();
    }
    let w = wide(s);
    let mut buf = [0u16; 512];
    let n = unsafe { ExpandEnvironmentStringsW(PCWSTR(w.as_ptr()), Some(&mut buf)) };
    if n == 0 || n as usize > buf.len() {
        return s.to_string();
    }
    String::from_utf16_lossy(&buf[..(n as usize - 1).min(buf.len())])
}

unsafe fn read_wide(ptr: *const u16) -> Option<String> {
    if ptr.is_null() || IsBadStringPtrW(PCWSTR(ptr), 512).as_bool() {
        return None;
    }
    let mut n = 0usize;
    while n < 512 && *ptr.add(n) != 0 {
        n += 1;
    }
    Some(String::from_utf16_lossy(std::slice::from_raw_parts(ptr, n)))
}

fn is_builtin_icon_path(path: &str) -> bool {
    let p = path.replace('/', "\\").to_ascii_lowercase();
    p.contains("\\inputmethod\\shared\\resourcedll.dll") || p.contains("\\system32\\ime\\") || p.contains("\\windows\\ime\\")
}

struct ActiveProfile {
    description: String,
    icon: Option<InputIcon>,
    builtin: bool,
    is_ime: bool,
}

/// Active input profile's `(hkl, description)` from Windows' InputSwitch control. For a TSF IME `hkl == 0`
/// and `description` is what distinguishes profiles sharing langid 0x0804 (e.g. 微信输入法 vs 微软拼音).
pub fn active_profile_signature() -> Option<(usize, String)> {
    INPUT_SWITCH.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.is_none() {
            *slot = input_switch::create();
        }
        let control = slot.as_ref()?;
        let data = input_switch::current_profile(control)?;
        let desc = unsafe { read_wide(data.description) }.unwrap_or_default();
        Some((data.hkl, desc))
    })
}

fn active_input_profile() -> Option<ActiveProfile> {
    INPUT_SWITCH.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.is_none() {
            *slot = input_switch::create();
        }
        let control = slot.as_ref()?;
        let data = input_switch::current_profile(control)?;
        let description = unsafe { read_wide(data.description) }.unwrap_or_default();
        let icon_file = expand_env(&unsafe { read_wide(data.icon_file) }.unwrap_or_default());
        let is_ime = data.hkl == 0;
        let builtin = is_builtin_icon_path(&icon_file);
        let _ = data.field56;
        let icon = if is_ime && !builtin && !icon_file.is_empty() {
            Some(InputIcon { file: icon_file, index: data.icon_index as i32 })
        } else {
            None
        };
        Some(ActiveProfile { description, icon, builtin, is_ime })
    })
}

pub fn input_method_from(lang: u16, conversion: Option<u32>) -> InputMethod {
    InputMethod {
        mode: input_mode_label(lang, conversion),
        layout: input_layout_label(lang, conversion),
        lang: lang as u32,
        conversion,
        icon: None,
    }
}

/// Third-party IMEs (e.g. WeType) switch 中/英 through the IME open status while leaving
/// IMC_GETCONVERSIONMODE unchanged. An off status means alphanumeric/English mode.
fn effective_conversion(conversion: Option<u32>, open: Option<u32>) -> Option<u32> {
    match (conversion, open) {
        (Some(m), Some(0)) => Some(m & !IME_CMODE_NATIVE.0),
        (c, _) => c,
    }
}

/// The foreground thread's active input locale and (for an IME) its conversion mode.
pub fn current_input_method() -> InputMethod {
    let Some((lang, conversion, open)) = foreground_input() else { return InputMethod::default() };
    let mut method = input_method_from(lang, effective_conversion(conversion, open));
    if let Some(profile) = active_input_profile() {
        if profile.is_ime && !profile.builtin {
            if let Some(c) = profile.description.chars().next() {
                method.layout = c.to_string();
            }
            method.icon = profile.icon;
        }
    }
    method
}

fn foreground_input() -> Option<(u16, Option<u32>, Option<u32>)> {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() {
            return None;
        }
        let tid = GetWindowThreadProcessId(fg, None);
        let hkl = GetKeyboardLayout(tid);
        if hkl.is_invalid() {
            return None;
        }
        let lang = (hkl.0 as usize & 0xFFFF) as u16;
        let mut conversion = None;
        let mut open = None;
        if ImmIsIME(hkl).as_bool() {
            let ime = ImmGetDefaultIMEWnd(fg);
            if !ime.0.is_null() {
                let mut result = 0usize;
                let ok = SendMessageTimeoutW(
                    ime,
                    WM_IME_CONTROL,
                    WPARAM(IMC_GETCONVERSIONMODE as usize),
                    LPARAM(0),
                    SMTO_ABORTIFHUNG,
                    80,
                    Some(&mut result),
                );
                if ok.0 != 0 {
                    conversion = Some(result as u32);
                    let ok = SendMessageTimeoutW(
                        ime,
                        WM_IME_CONTROL,
                        WPARAM(IMC_GETOPENSTATUS as usize),
                        LPARAM(0),
                        SMTO_ABORTIFHUNG,
                        80,
                        Some(&mut result),
                    );
                    if ok.0 != 0 {
                        open = Some(result as u32);
                    }
                }
            }
        }
        Some((lang, conversion, open))
    }
}

pub fn toggle_conversion_mode(mode: u32) -> u32 {
    mode ^ IME_CMODE_NATIVE.0
}

/// Toggle the foreground IME's Chinese/English conversion mode, as clicking the left part of
/// the native Windows taskbar input indicator does.
pub fn toggle_ime_mode() -> bool {
    unsafe {
        let Some((_, Some(mode), _)) = foreground_input() else { return false };
        let fg = GetForegroundWindow();
        let ime = ImmGetDefaultIMEWnd(fg);
        if ime.0.is_null() {
            return false;
        }
        let next = toggle_conversion_mode(mode);
        let mut result = 0usize;
        let ok = SendMessageTimeoutW(
            ime,
            WM_IME_CONTROL,
            WPARAM(IMC_SETCONVERSIONMODE as usize),
            LPARAM(next as isize),
            SMTO_ABORTIFHUNG,
            80,
            Some(&mut result),
        );
        ok.0 != 0
    }
}

impl Sampler {
    pub fn new() -> Self {
        Self { cpu_prev: None, last_input: InputMethod::default() }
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
        let input_method = current_input_method();
        let input_method = if input_method.layout.is_empty() && input_method.mode.is_none() && input_method.icon.is_none() {
            self.last_input.clone()
        } else {
            self.last_input = input_method.clone();
            input_method
        };
        SystemStats {
            cpu_percent,
            mem_percent,
            mem_used_gb,
            mem_total_gb,
            battery: power(),
            clock: clock(),
            input_method,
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
            input_method: InputMethod { mode: Some("中".into()), layout: "拼".into(), lang: 0x0804, conversion: Some(1), icon: None },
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

    #[test]
    fn input_method_has_mode_and_layout_parts() {
        let cn = input_method_from(0x0804, Some(IME_CMODE_NATIVE.0));
        assert_eq!(cn.mode.as_deref(), Some("中"));
        assert_eq!(cn.layout, "拼");
        let cn_en = input_method_from(0x0804, Some(0));
        assert_eq!(cn_en.mode.as_deref(), Some("英"));
        assert_eq!(cn_en.layout, "拼");
        let en = input_method_from(0x0409, None);
        assert_eq!(en.mode, None);
        assert_eq!(en.layout, "ENG");
    }

    #[test]
    fn clicking_mode_toggles_chinese_english() {
        let chinese = IME_CMODE_NATIVE.0 | 0x400;
        let english = toggle_conversion_mode(chinese);
        assert_eq!(english & IME_CMODE_NATIVE.0, 0);
        assert_eq!(english & 0x400, 0x400);
        assert_eq!(input_mode_label(0x0804, Some(chinese)).as_deref(), Some("中"));
        assert_eq!(input_mode_label(0x0804, Some(english)).as_deref(), Some("英"));
        assert_eq!(toggle_conversion_mode(english), chinese);
        assert_eq!(input_mode_label(0x0804, Some(toggle_conversion_mode(english))).as_deref(), Some("中"));
    }

    #[test]
    fn builtin_ime_icons_keep_text_badges() {
        assert!(is_builtin_icon_path(r"C:\Windows\System32\InputMethod\Shared\ResourceDll.dll"));
        assert!(is_builtin_icon_path(r"C:\Windows\system32\ime\imejp\IMJPTIP.DLL"));
        assert!(!is_builtin_icon_path(r"C:\Windows\system32\wetype_tip.dll"));
        assert!(!is_builtin_icon_path(""));
    }

    #[test]
    fn third_party_icon_changes_input_method_state() {
        let mut a = input_method_from(0x0804, Some(IME_CMODE_NATIVE.0));
        let b = a.clone();
        assert_eq!(a.icon, None);
        a.icon = Some(InputIcon { file: r"C:\Windows\system32\wetype_tip.dll".into(), index: 0 });
        assert_ne!(a, b);
        assert_eq!(a.layout, "拼");
    }

    #[test]
    fn native_shortcut_changes_input_indicator_state() {
        let chinese = input_method_from(0x0804, Some(IME_CMODE_NATIVE.0));
        let english_mode = input_method_from(0x0804, Some(0));
        let english_layout = input_method_from(0x0409, None);
        assert_eq!(chinese.mode.as_deref(), Some("中"));
        assert_eq!(english_mode.mode.as_deref(), Some("英"));
        assert_eq!(english_layout.mode, None);
        assert_eq!(english_layout.layout, "ENG");
        let mut a = stats();
        a.input_method = chinese;
        let mut b = stats();
        b.input_method = english_layout;
        assert_ne!(a, b, "Win+Space layout change must invalidate the sampled status frame");
        let mut c = stats();
        c.input_method = english_mode;
        assert_ne!(a, c, "Shift 中/英 toggle must invalidate the sampled status frame");
    }

    #[test]
    fn third_party_ime_open_status_switches_mode() {
        let chinese = effective_conversion(Some(IME_CMODE_NATIVE.0), Some(1));
        let english = effective_conversion(Some(IME_CMODE_NATIVE.0), Some(0));
        assert_eq!(input_mode_label(0x0804, chinese).as_deref(), Some("中"));
        assert_eq!(input_mode_label(0x0804, english).as_deref(), Some("英"));
        assert_eq!(
            input_method_from(0x0804, chinese).mode,
            input_method_from(0x0804, Some(IME_CMODE_NATIVE.0)).mode
        );
        assert_eq!(input_method_from(0x0804, english).mode.as_deref(), Some("英"));
    }

    #[test]
    fn builtin_ime_conversion_still_switches_mode() {
        let chinese = effective_conversion(Some(IME_CMODE_NATIVE.0 | 0x400), Some(1));
        let english = effective_conversion(Some(0x400), Some(1));
        assert_eq!(input_mode_label(0x0804, chinese).as_deref(), Some("中"));
        assert_eq!(input_mode_label(0x0804, english).as_deref(), Some("英"));
        assert_eq!(effective_conversion(Some(IME_CMODE_NATIVE.0), None), Some(IME_CMODE_NATIVE.0));
        assert_eq!(effective_conversion(None, Some(0)), None);
    }
}
