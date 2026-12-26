//! Native Windows shell flyouts for the capsule taskbar.
//!
//! WinOriel replaces the Explorer taskbar, but the tray overflow and keyboard switcher should remain the real
//! Windows ones. Windows 11 exposes them through the taskbar's XAML UI Automation buttons
//! (`SystemTray.NormalButton` / `SystemTrayIcon`): invoking the hidden-icons button opens
//! `TopLevelWindowForOverflowXamlIsland`, and invoking the input indicator opens the native language switcher.
//! When the taskbar is hidden by WinOriel, it is moved off-screen briefly for the UI Automation call and restored.

use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationInvokePattern, TreeScope_Descendants,
    UIA_InvokePatternId,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GetSystemMetrics, GetWindowRect, IsWindowVisible, SetWindowPos, ShowWindow, SM_CXSCREEN, SM_CYSCREEN,
    SWP_NOACTIVATE, SWP_NOZORDER, SWP_NOSIZE, SW_HIDE,
};

use crate::shell;

const UIA_READY_TIMEOUT: Duration = Duration::from_millis(700);
const OVERFLOW_TIMEOUT: Duration = Duration::from_millis(500);
const OVERFLOW_CLASSES: [&str; 2] = ["TopLevelWindowForOverflowXamlIsland", "NotifyIconOverflowWindow"];

fn overflow_window(explorer_pid: u32) -> Option<HWND> {
    for class in OVERFLOW_CLASSES {
        let class = shell::wide(class);
        if let Ok(h) = unsafe { FindWindowExW(HWND::default(), HWND::default(), windows::core::PCWSTR(class.as_ptr()), None) } {
            if !h.0.is_null() && shell::window_pid(h) == explorer_pid {
                return Some(h);
            }
        }
    }
    None
}

/// The taskbar's right-side buttons: hidden-icons first, input indicator (mode/layout) immediately after it.
/// Sorting by left edge matches the fixed Windows 11 status-area order without depending on localized names.
fn normal_buttons(automation: &IUIAutomation, bar: HWND) -> Vec<IUIAutomationElement> {
    unsafe {
        let Ok(root) = automation.ElementFromHandle(bar) else { return Vec::new() };
        let Ok(condition) = automation.CreateTrueCondition() else { return Vec::new() };
        let Ok(all) = root.FindAll(TreeScope_Descendants, &condition) else { return Vec::new() };
        let n = all.Length().unwrap_or(0);
        let mut out = Vec::new();
        for i in 0..n {
            let Ok(e) = all.GetElement(i) else { continue };
            let id = e.CurrentAutomationId().map(|s| s.to_string()).unwrap_or_default();
            let cls = e.CurrentClassName().map(|s| s.to_string()).unwrap_or_default();
            if id == "SystemTrayIcon" && cls == "SystemTray.NormalButton" {
                out.push(e);
            }
        }
        out.sort_by_key(|e| e.CurrentBoundingRectangle().map(|r| r.left).unwrap_or(i32::MAX));
        out
    }
}

/// `rightmost`: false picks the hidden-icons chevron, true picks the input/layout indicator.
fn invoke_taskbar_button(bar: HWND, rightmost: bool) -> bool {
    let Ok(automation) = (unsafe { CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }) else {
        return false;
    };
    let deadline = Instant::now() + UIA_READY_TIMEOUT;
    loop {
        let buttons = normal_buttons(&automation, bar);
        let target = if rightmost { buttons.last() } else { buttons.first() };
        if let Some(el) = target {
            let pattern: windows::core::Result<IUIAutomationInvokePattern> = unsafe { el.GetCurrentPatternAs(UIA_InvokePatternId) };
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

fn overflow_position(w: i32, h: i32, right_px: i32, top_px: i32, dpi: f64, screen_w: i32, screen_h: i32) -> (i32, i32) {
    let margin = (4.0 * dpi) as i32;
    let x = (right_px + (14.0 * dpi) as i32 - w).min(screen_w - w - margin).max(margin);
    let y = (top_px + (7.0 * dpi) as i32 - h).min(screen_h - h - margin).max(margin);
    (x, y)
}

/// Show the native Windows hidden-icons overflow above the capsule's tray slot, or hide it if already open.
pub fn toggle_tray_overflow(right_px: i32, top_px: i32, dpi: f64) -> bool {
    unsafe {
        let Some((_bar, pid)) = crate::taskbar::explorer_taskbar() else { return false };
        if let Some(ov) = overflow_window(pid) {
            if IsWindowVisible(ov).as_bool() {
                let _ = ShowWindow(ov, SW_HIDE);
                return true;
            }
        }
        let invoked = crate::taskbar::with_taskbar_for_uia(|bar| invoke_taskbar_button(bar, false)).unwrap_or(false);
        if !invoked {
            return false;
        }
        let deadline = Instant::now() + OVERFLOW_TIMEOUT;
        loop {
            if let Some(ov) = overflow_window(pid).filter(|h| IsWindowVisible(*h).as_bool()) {
                let mut r = RECT::default();
                if GetWindowRect(ov, &mut r).is_ok() {
                    let (x, y) = overflow_position(
                        r.right - r.left,
                        r.bottom - r.top,
                        right_px,
                        top_px,
                        dpi,
                        GetSystemMetrics(SM_CXSCREEN),
                        GetSystemMetrics(SM_CYSCREEN),
                    );
                    let _ = SetWindowPos(ov, HWND::default(), x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
                }
                return true;
            }
            if Instant::now() >= deadline {
                return false;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

/// Hide the native tray overflow when another capsule panel opens.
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

/// Open the native Windows input/language switcher from the capsule's layout button.
pub fn open_input_switch() -> bool {
    crate::taskbar::with_taskbar_for_uia(|bar| invoke_taskbar_button(bar, true)).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::overflow_position;

    #[test]
    fn overflow_anchors_above_the_capsule_and_stays_on_screen() {
        assert_eq!(overflow_position(280, 170, 1100, 760, 1.0, 1920, 1080), (834, 597));
        assert_eq!(overflow_position(280, 170, 30, 40, 1.0, 1920, 1080), (4, 4));
        assert_eq!(overflow_position(280, 170, 1910, 1070, 1.0, 1920, 1080), (1636, 906));
    }
}
