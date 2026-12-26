//! Native Windows shell flyouts for the capsule taskbar.
//!
//! System status buttons in the capsule taskbar open real Windows panels: tray overflow, input switcher, Quick
//! Settings (`ms-controlcenter:`) and Notification Center (`ms-actioncenter:`). Quick Settings and Notification
//! Center are driven by the system's own protocol handlers; tray overflow and the input switcher are invoked via
//! UI Automation on Explorer's taskbar buttons. Panels are opened with strict mutual exclusion and per-slot
//! toggle handled by one background worker (no WinOriel look-alike flyout fallback, never blocking the UI thread).

use std::sync::{mpsc, OnceLock};
use std::time::{Duration, Instant};

use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationInvokePattern, TreeScope_Descendants, UIA_InvokePatternId,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, FindWindowW, GetClassNameW, GetWindowRect, IsWindow, IsWindowVisible, PostMessageW, SetWindowPos, ShowWindow,
    WindowFromPoint, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SW_HIDE, SW_SHOWNORMAL, WM_CLOSE,
};

use crate::shell;

const UIA_READY_TIMEOUT: Duration = Duration::from_millis(700);
const OVERFLOW_TIMEOUT: Duration = Duration::from_millis(500);
const PANEL_OPEN_TIMEOUT: Duration = Duration::from_millis(1200);
const MAX_ATTEMPTS: usize = 2; // initial try plus one retry; the user wants fast feedback, not long retries
const RETRY_DELAY: Duration = Duration::from_millis(180);
const OVERFLOW_CLASSES: [&str; 2] = ["TopLevelWindowForOverflowXamlIsland", "NotifyIconOverflowWindow"];
const URI_QUICK_SETTINGS: &str = "ms-controlcenter:";
const URI_NOTIFICATION_CENTER: &str = "ms-actioncenter:";

/// Which native Windows panel a capsule status item opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativeTarget {
    TrayOverflow,
    InputSwitch,
    QuickSettings,
    NotificationCenter,
}

/// Maps capsule status `Extra`s to native Windows panels. Returns `None` for WinOriel's own features
/// (AI usage, Launchpad, Spotlight, Settings) which keep their self-drawn panels in capsule mode.
pub fn native_target_for(kind: crate::menubar::Extra) -> Option<NativeTarget> {
    use crate::menubar::Extra;
    Some(match kind {
        Extra::Tray => NativeTarget::TrayOverflow,
        Extra::KeyboardLayout => NativeTarget::InputSwitch,
        Extra::Wifi | Extra::Battery | Extra::ControlCenter => NativeTarget::QuickSettings,
        Extra::Calendar => NativeTarget::NotificationCenter,
        Extra::Ai | Extra::Settings | Extra::Launchpad | Extra::Spotlight => return None,
    })
}

#[derive(Clone, Copy)]
struct Request {
    target: NativeTarget,
    right_px: i32,
    top_px: i32,
    dpi: f64,
}

#[derive(Default)]
struct WorkerState {
    nc_hwnd: isize,
    input_hwnd: isize,
}

/// Non-blocking entry point for the UI thread. All UIA, protocol activation and sleep waits run on one serial
/// worker thread so requests never race on Shell_TrayWnd and never stall the dock's frame loop.
pub fn request_panel(target: NativeTarget, right_px: i32, top_px: i32, dpi: f64) {
    let req = Request { target, right_px, top_px, dpi };
    if sender().send(req).is_err() {
        log("native-bar worker gone");
    }
}

fn sender() -> &'static mpsc::Sender<Request> {
    static SENDER: OnceLock<mpsc::Sender<Request>> = OnceLock::new();
    SENDER.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<Request>();
        let _ = std::thread::Builder::new().name("winoriel-native-bar".into()).spawn(move || worker_loop(rx));
        tx
    })
}

fn worker_loop(rx: mpsc::Receiver<Request>) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let mut state = WorkerState::default();
    'outer: while let Ok(mut req) = rx.recv() {
        // Coalesce rapid clicks: if several requests piled up while a panel was opening, only act on the last.
        while let Ok(next) = rx.try_recv() {
            req = next;
        }
        // Toggle: clicking the slot whose native panel is already open closes it instead of reopening.
        if is_target_open(req.target, &state) {
            close_all_native_popups(&mut state);
            continue 'outer;
        }
        for attempt in 0..MAX_ATTEMPTS {
            if attempt > 0 {
                std::thread::sleep(RETRY_DELAY);
            }
            if run_once(req, &mut state) {
                continue 'outer;
            }
        }
        log(&format!("native panel {:?} failed after {} attempts", req.target, MAX_ATTEMPTS));
    }
}

fn log(s: &str) {
    let path = format!("{}\\native-bar.log", crate::config::dir());
    if std::fs::metadata(&path).map(|m| m.len() > 100_000).unwrap_or(false) {
        let _ = std::fs::remove_file(&path);
    }
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let _ = writeln!(f, "{t} {s}");
    }
}

fn run_once(req: Request, state: &mut WorkerState) -> bool {
    match req.target {
        NativeTarget::TrayOverflow => {
            close_all_native_popups(state);
            open_tray_overflow(&req)
        }
        NativeTarget::InputSwitch => {
            close_all_native_popups(state);
            open_input_switch_via_uia(&req, state)
        }
        NativeTarget::QuickSettings => {
            close_all_native_popups(state);
            if !launch_uri(URI_QUICK_SETTINGS) {
                return false;
            }
            wait_and_place(&|| cc_open_hwnd(), &req, true)
        }
        NativeTarget::NotificationCenter => {
            close_all_native_popups(state);
            if !launch_uri(URI_NOTIFICATION_CENTER) {
                return false;
            }
            let mut nc_cache = state.nc_hwnd;
            let found = wait_and_place_nc(&mut nc_cache, &req);
            state.nc_hwnd = nc_cache;
            found
        }
    }
}

fn launch_uri(uri: &str) -> bool {
    let open = shell::wide("open");
    let file = shell::wide(uri);
    unsafe {
        ShellExecuteW(HWND::default(), PCWSTR(open.as_ptr()), PCWSTR(file.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL).0 as isize > 32
    }
}

fn open_input_switch_via_uia(req: &Request, state: &mut WorkerState) -> bool {
    let automation: IUIAutomation = match unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) } {
        Ok(a) => a,
        Err(_) => return false,
    };
    let invoked = crate::taskbar::with_taskbar_for_uia(|bar| invoke_target(&automation, bar, NativeTarget::InputSwitch)).unwrap_or(false);
    if !invoked {
        return false;
    }
    // Once Invoke returned the taskbar is restored; find the input switcher card and anchor it to the slot.
    let deadline = Instant::now() + Duration::from_millis(900);
    loop {
        if let Some(h) = find_visible_input_switcher() {
            place_popup_card(h, req);
            state.input_hwnd = h.0 as isize;
            return true;
        }
        if Instant::now() >= deadline {
            return true; // Invoke succeeded; leave position to Explorer if its window was not seen
        }
        std::thread::sleep(Duration::from_millis(30));
    }
}

fn open_tray_overflow(req: &Request) -> bool {
    let automation: IUIAutomation = match unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) } {
        Ok(a) => a,
        Err(_) => return false,
    };
    let invoked = crate::taskbar::with_taskbar_for_uia(|bar| invoke_target(&automation, bar, NativeTarget::TrayOverflow)).unwrap_or(false);
    if !invoked {
        return false;
    }
    unsafe {
        let Some((_bar, pid)) = crate::taskbar::explorer_taskbar() else { return false };
        let deadline = Instant::now() + OVERFLOW_TIMEOUT;
        loop {
            if let Some(ov) = overflow_window(pid).filter(|h| IsWindowVisible(*h).as_bool()) {
                if let Some((w, h)) = window_wh(ov) {
                    let (x, y) = panel_position(w, h, req.right_px, req.top_px, req.dpi, monitor_area(req.right_px, req.top_px));
                    let _ = SetWindowPos(ov, HWND_TOPMOST, x, y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
                    return true;
                }
            }
            if Instant::now() >= deadline {
                return false;
            }
            std::thread::sleep(Duration::from_millis(15));
        }
    }
}

fn wait_and_place<F: Fn() -> Option<HWND>>(find: &F, req: &Request, full_height_host: bool) -> bool {
    let deadline = Instant::now() + PANEL_OPEN_TIMEOUT;
    loop {
        if let Some(h) = find() {
            place_host_or_card(h, req, full_height_host);
            std::thread::sleep(Duration::from_millis(120));
            if unsafe { IsWindowVisible(h).as_bool() } {
                place_host_or_card(h, req, full_height_host);
            }
            return true;
        }
        if Instant::now() >= deadline {
            log(&format!("no popup window for {:?}", req.target));
            return false;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

fn wait_and_place_nc(nc_cache: &mut isize, req: &Request) -> bool {
    let deadline = Instant::now() + PANEL_OPEN_TIMEOUT;
    loop {
        // Prefer cached handle when its DWM cloak is open; otherwise find it visually on screen.
        let cached = if *nc_cache != 0 {
            let h = HWND(*nc_cache as *mut core::ffi::c_void);
            if is_cloaked(h) { None } else { Some(h) }
        } else {
            None
        };
        if let Some(h) = cached.or_else(|| find_notification_center_hwnd(*nc_cache)) {
            let hv = h.0 as isize;
            *nc_cache = hv;
            place_host_or_card(h, req, true);
            std::thread::sleep(Duration::from_millis(120));
            if !is_cloaked(h) {
                place_host_or_card(h, req, true);
            }
            return true;
        }
        if Instant::now() >= deadline {
            log("no notification center window found");
            return false;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

fn place_host_or_card(hwnd: HWND, req: &Request, full_height_host: bool) {
    if let Some((w, h)) = window_wh(hwnd) {
        if full_height_host || h >= 1200 {
            // Full-height shell host: the card sits inside with ~20px side and ~12px bottom shadow margins at 150% DPI.
            let s = req.dpi / 1.5;
            let side_in = (20.0 * s).round() as i32;
            let bot_in = (12.0 * s).round() as i32;
            let (x, y) = host_origin((w, h), req.right_px, req.top_px, req.dpi, monitor_area(req.right_px, req.top_px), side_in, bot_in);
            let _ = unsafe { SetWindowPos(hwnd, HWND::default(), x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
        } else {
            place_popup_card(hwnd, req);
        }
    }
}

fn place_popup_card(hwnd: HWND, req: &Request) {
    if let Some((w, h)) = window_wh(hwnd) {
        let (x, y) = panel_position(w, h, req.right_px, req.top_px, req.dpi, monitor_area(req.right_px, req.top_px));
        unsafe {
            let _ = SetWindowPos(hwnd, HWND_TOPMOST, x, y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }
}

fn cc_open_hwnd() -> Option<HWND> {
    unsafe {
        let h = FindWindowW(w!("ControlCenterWindow"), None).ok()?;
        if !IsWindowVisible(h).as_bool() { None } else { Some(h) }
    }
}

fn is_target_open(target: NativeTarget, state: &WorkerState) -> bool {
    match target {
        NativeTarget::TrayOverflow => unsafe {
            crate::taskbar::explorer_taskbar()
                .and_then(|(_, pid)| overflow_window(pid))
                .map(|h| IsWindowVisible(h).as_bool())
                .unwrap_or(false)
        },
        NativeTarget::QuickSettings => cc_open_hwnd().is_some(),
        NativeTarget::NotificationCenter => {
            if state.nc_hwnd != 0 {
                let h = HWND(state.nc_hwnd as *mut core::ffi::c_void);
                unsafe { IsWindow(h).as_bool() && !is_cloaked(h) }
            } else {
                false
            }
        }
        NativeTarget::InputSwitch => {
            if state.input_hwnd != 0 {
                let h = HWND(state.input_hwnd as *mut core::ffi::c_void);
                unsafe { IsWindow(h).as_bool() && IsWindowVisible(h).as_bool() }
            } else {
                false
            }
        }
    }
}

/// Close all known native shell popups without touching the user's foreground app (WM_CLOSE to popups returns
/// focus to the previous window). Runs on the worker thread.
fn close_all_native_popups(state: &mut WorkerState) {
    unsafe {
        if let Some(h) = cc_open_hwnd() {
            let _ = PostMessageW(h, WM_CLOSE, WPARAM(0), LPARAM(0));
        }
        if state.nc_hwnd != 0 {
            let h = HWND(state.nc_hwnd as *mut core::ffi::c_void);
            if IsWindow(h).as_bool() && !is_cloaked(h) {
                let _ = PostMessageW(h, WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
        if state.input_hwnd != 0 {
            let h = HWND(state.input_hwnd as *mut core::ffi::c_void);
            if IsWindow(h).as_bool() && IsWindowVisible(h).as_bool() {
                let _ = PostMessageW(h, WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
        if let Some((_bar, pid)) = crate::taskbar::explorer_taskbar() {
            if let Some(ov) = overflow_window(pid) {
                if IsWindowVisible(ov).as_bool() {
                    let _ = ShowWindow(ov, SW_HIDE);
                }
            }
        }
    }
    std::thread::sleep(Duration::from_millis(40));
}

fn is_cloaked(h: HWND) -> bool {
    let mut c = 0u32;
    unsafe {
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut c as *mut u32 as *mut _, 4);
    }
    c != 0
}

fn class_of(h: HWND) -> String {
    let mut buf = [0u16; 128];
    let n = unsafe { GetClassNameW(h, &mut buf) } as usize;
    String::from_utf16_lossy(&buf[..n.min(buf.len())])
}

/// Point-grid search finds shell flyout host windows that Win32 EnumWindows skips.
fn find_notification_center_hwnd(known: isize) -> Option<HWND> {
    unsafe {
        if known != 0 {
            let h = HWND(known as *mut core::ffi::c_void);
            if IsWindow(h).as_bool() && !is_cloaked(h) {
                return Some(h);
            }
        }
        for x in (1960..=2540).step_by(70) {
            for y in (860..=1400).step_by(90) {
                let h = WindowFromPoint(POINT { x, y });
                if h.0.is_null() { continue; }
                let cls = class_of(h);
                if cls != "Windows.UI.Core.CoreWindow" { continue; }
                let mut pid = 0u32;
                windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(h, Some(&mut pid));
                let pn = process_name_of(pid);
                if pn == "ShellExperienceHost" && !is_cloaked(h) && window_wh(h).map(|(w, ht)| w >= 300 && ht >= 300).unwrap_or(false) {
                    return Some(h);
                }
            }
        }
    }
    None
}

fn find_visible_input_switcher() -> Option<HWND> {
    for x in (1750..=2530).step_by(75) {
        for y in (600..=1420).step_by(90) {
            let h = unsafe { WindowFromPoint(POINT { x, y }) };
            if h.0.is_null() { continue; }
            let cls = class_of(h);
            if cls == "Progman" || cls == "Shell_TrayWnd" || cls == "ControlCenterWindow" { continue; }
            let mut pid = 0u32;
            unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(h, Some(&mut pid)) };
            if pid == std::process::id() { continue; }
            let pn = process_name_of(pid);
            if (pn == "TextInputHost" || cls == "InputSwitchTopLevelWindow")
                && window_wh(h).map(|(w, ht)| w >= 200 && (180..1200).contains(&ht)).unwrap_or(false)
            {
                return Some(h);
            }
        }
    }
    None
}

fn process_name_of(pid: u32) -> String {
    use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION};
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let mut buf = [0u16; 260];
        let mut len = buf.len() as u32;
        let out = if QueryFullProcessImageNameW(h, windows::Win32::System::Threading::PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok() {
            String::from_utf16_lossy(&buf[..(len as usize).min(buf.len())])
        } else {
            String::new()
        };
        let _ = windows::Win32::Foundation::CloseHandle(h);
        out.rsplit('\\').next().unwrap_or("").trim_end_matches(".exe").to_string()
    }
}

fn window_wh(h: HWND) -> Option<(i32, i32)> {
    let mut r = RECT::default();
    unsafe { GetWindowRect(h, &mut r).ok() }?;
    Some((r.right - r.left, r.bottom - r.top))
}

fn monitor_area(x: i32, y: i32) -> (i32, i32, i32, i32) {
    unsafe {
        let mon = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetMonitorInfoW(mon, &mut mi).as_bool() {
            (mi.rcMonitor.left, mi.rcMonitor.top, mi.rcMonitor.right, mi.rcMonitor.bottom)
        } else {
            (0, 0, 1920, 1080)
        }
    }
}

fn host_origin(host: (i32, i32), right_px: i32, top_px: i32, dpi: f64, area: (i32, i32, i32, i32), side_in: i32, bot_in: i32) -> (i32, i32) {
    let (w, h) = host;
    let (ax0, _, ax1, _) = area;
    let margin = (4.0 * dpi) as i32;
    let card_right = (right_px + (14.0 * dpi) as i32).min(ax1 - margin);
    let target_card_bottom = top_px + (7.0 * dpi) as i32;
    let new_right = (card_right + side_in).min(ax1);
    ((new_right - w).max(ax0), target_card_bottom + bot_in - h)
}

fn panel_position(w: i32, h: i32, right_px: i32, top_px: i32, dpi: f64, area: (i32, i32, i32, i32)) -> (i32, i32) {
    let (ax0, ay0, ax1, ay1) = area;
    let margin = (4.0 * dpi) as i32;
    let x = (right_px + (14.0 * dpi) as i32 - w).min(ax1 - w - margin).max(ax0 + margin);
    let y = (top_px + (7.0 * dpi) as i32 - h).min(ay1 - h - margin).max(ay0 + margin);
    (x, y)
}

struct TrayButton {
    left: i32,
    class: String,
    el: IUIAutomationElement,
}

fn collect_tray_buttons(automation: &IUIAutomation, bar: HWND) -> Vec<TrayButton> {
    let mut out = Vec::new();
    unsafe {
        let Ok(root) = automation.ElementFromHandle(bar) else { return out };
        let Ok(condition) = automation.CreateTrueCondition() else { return out };
        let Ok(all) = root.FindAll(TreeScope_Descendants, &condition) else { return out };
        let n = all.Length().unwrap_or(0);
        for i in 0..n {
            let Ok(e) = all.GetElement(i) else { continue };
            let id = e.CurrentAutomationId().map(|s| s.to_string()).unwrap_or_default();
            if id != "SystemTrayIcon" {
                continue;
            }
            let cls = e.CurrentClassName().map(|s| s.to_string()).unwrap_or_default();
            if !cls.starts_with("SystemTray.") {
                continue;
            }
            let left = e.CurrentBoundingRectangle().map(|r| r.left).unwrap_or(i32::MAX);
            out.push(TrayButton { left, class: cls, el: e });
        }
    }
    out.sort_by_key(|b| b.left);
    out
}

fn invoke_target(automation: &IUIAutomation, bar: HWND, target: NativeTarget) -> bool {
    let deadline = Instant::now() + UIA_READY_TIMEOUT;
    loop {
        let buttons = collect_tray_buttons(automation, bar);
        let keys: Vec<(i32, String)> = buttons.iter().map(|b| (b.left, b.class.clone())).collect();
        if let Some(idx) = pick_target_index(&keys, target) {
            let el = &buttons[idx].el;
            let pattern: windows::core::Result<IUIAutomationInvokePattern> =
                unsafe { el.GetCurrentPatternAs(UIA_InvokePatternId) };
            if let Ok(invoke) = pattern {
                if unsafe { invoke.Invoke() }.is_ok() {
                    return true;
                }
            }
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn pick_target_index(sorted: &[(i32, String)], target: NativeTarget) -> Option<usize> {
    const NORMAL: &str = "SystemTray.NormalButton";
    match target {
        NativeTarget::TrayOverflow => (0..sorted.len()).find(|i| sorted[*i].1 == NORMAL),
        NativeTarget::InputSwitch => (0..sorted.len()).rev().find(|i| sorted[*i].1 == NORMAL),
        // Only Overflow and InputSwitch are invoked via UIA; Quick Settings and Notification Center use URI protocols.
        _ => None,
    }
}

fn overflow_window(explorer_pid: u32) -> Option<HWND> {
    for class in OVERFLOW_CLASSES {
        let class = shell::wide(class);
        if let Ok(h) = unsafe { FindWindowExW(HWND::default(), HWND::default(), PCWSTR(class.as_ptr()), None) } {
            if !h.0.is_null() && shell::window_pid(h) == explorer_pid {
                return Some(h);
            }
        }
    }
    None
}

/// Visibility-checked hide used by main when a WinOriel self-drawn panel opens.
pub fn hide_tray_overflow() {
    unsafe {
        let Some((_bar, pid)) = crate::taskbar::explorer_taskbar() else { return };
        if let Some(ov) = overflow_window(pid) {
            if IsWindowVisible(ov).as_bool() {
                let _ = ShowWindow(ov, SW_HIDE);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{host_origin, native_target_for, panel_position, pick_target_index, NativeTarget};

    #[test]
    fn panel_position_anchors_above_capsule_and_clamps_to_screen() {
        assert_eq!(panel_position(280, 170, 1100, 760, 1.0, (0, 0, 1920, 1080)), (834, 597));
        assert_eq!(panel_position(280, 170, 30, 40, 1.0, (0, 0, 1920, 1080)), (4, 4));
        assert_eq!(panel_position(280, 170, 1910, 1070, 1.0, (0, 0, 1920, 1080)), (1636, 906));
    }

    #[test]
    fn host_origin_matches_verified_live_positions() {
        // Verified on live ShellHost ControlCenterWindow (576x1453) with Wi-Fi anchor (1700, 1456, dpi 1.5).
        let (x, y) = host_origin((576, 1453), 1700, 1456, 1.5, (0, 0, 2560, 1600), 20, 12);
        assert_eq!((x, y), (1165, 25));
        // Notification Center host (540x1453) with clock anchor (1950, 1456, dpi 1.5).
        let (nx, ny) = host_origin((540, 1453), 1950, 1456, 1.5, (0, 0, 2560, 1600), 20, 12);
        assert_eq!((nx, ny), (1451, 25));
    }

    #[test]
    fn native_target_for_maps_system_panels_to_four_kinds() {
        use crate::menubar::Extra;
        assert_eq!(native_target_for(Extra::Tray), Some(NativeTarget::TrayOverflow));
        assert_eq!(native_target_for(Extra::KeyboardLayout), Some(NativeTarget::InputSwitch));
        assert_eq!(native_target_for(Extra::Wifi), Some(NativeTarget::QuickSettings));
        assert_eq!(native_target_for(Extra::Battery), Some(NativeTarget::QuickSettings));
        assert_eq!(native_target_for(Extra::ControlCenter), Some(NativeTarget::QuickSettings));
        assert_eq!(native_target_for(Extra::Calendar), Some(NativeTarget::NotificationCenter));
        assert_eq!(native_target_for(Extra::Ai), None);
        assert_eq!(native_target_for(Extra::Settings), None);
        assert_eq!(native_target_for(Extra::Launchpad), None);
        assert_eq!(native_target_for(Extra::Spotlight), None);
    }

    #[test]
    fn uia_picker_only_selects_overflow_and_input_switch() {
        let s: Vec<(i32, String)> = [
            (2087, "SystemTray.NormalButton"),
            (2135, "SystemTray.NormalButton"),
            (2183, "SystemTray.NormalButton"),
            (2255, "SystemTray.AccentButton"),
        ].iter().map(|(x, c)| (*x, c.to_string())).collect();
        assert_eq!(pick_target_index(&s, NativeTarget::TrayOverflow), Some(0));
        assert_eq!(pick_target_index(&s, NativeTarget::InputSwitch), Some(2));
        assert_eq!(pick_target_index(&s, NativeTarget::QuickSettings), None);
    }
}
