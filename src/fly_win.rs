//! Windows 11–style self-drawn flyouts for the capsule taskbar: Quick Settings and Notification Center
//! (notifications above, month calendar below). Everything lives inside WinOriel's own `Flyout` window and
//! positions once from the capsule slot anchor — no native shell window handle chasing.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use tiny_skia::Pixmap;
use windows::Devices::Radios::RadioState;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use crate::flyout::{white, Cmd, Content, Ui, MARGIN, WM_FLY_DATA};
use crate::i18n;
use crate::sysctl;
use crate::fly_wifi;

const WIN_ACCENT: (u8, u8, u8, u8) = (0x00, 0x78, 0xD4, 0xFF);
const WIN_ACCENT_BRIGHT: (u8, u8, u8, u8) = (0x4C, 0xC2, 0xFF, 0xFF);
const WIN_PANEL_FILL: (u8, u8, u8, u8) = (0x23, 0x23, 0x27, 0xF6);
const CARD_BG: (u8, u8, u8, u8) = (0x2B, 0x2B, 0x30, 0xFF);

type Job<T> = Arc<Mutex<(Option<T>, bool)>>;

/// Latest-value-wins background setter (coalesces rapid slider drags into one draining worker).
fn push_job<T: Send + Copy + 'static>(slot: &Job<T>, v: T, apply: fn(T)) {
    let start = {
        let mut s = slot.lock().unwrap();
        s.0 = Some(v);
        !std::mem::replace(&mut s.1, true)
    };
    if start {
        let slot = slot.clone();
        std::thread::spawn(move || {
            unsafe {
                let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
            }
            loop {
                let next = {
                    let mut s = slot.lock().unwrap();
                    let n = s.0.take();
                    if n.is_none() {
                        s.1 = false;
                    }
                    n
                };
                match next {
                    Some(v) => apply(v),
                    None => break,
                }
            }
        });
    }
}

struct TileArgs<'a> {
    id: u32,
    icon: char,
    label: &'a str,
    on: bool,
    arrow: bool,
}

/// Draw a Windows 11 Quick Settings tile card (accent blue when on, dark card when off).
fn tile_card(ui: &mut Ui, x: f32, y: f32, w: f32, h: f32, t: &TileArgs<'_>) {
    let id = t.id;
    let arrow = t.arrow;
    let aw = if arrow { 22.0 } else { 0.0 };
    let body_hov = ui.hit(id, x, y, w - aw, h);
    let arr_hov = if arrow { ui.hit(id.wrapping_add(0x100), x + w - aw, y, aw, h) } else { false };
    let light_mode = ui.dark_fg;
    let bg = if t.on {
        if body_hov || arr_hov { (0x10, 0x86, 0xE8, 0xFF) } else { WIN_ACCENT }
    } else if light_mode {
        if body_hov || arr_hov { (0xE0, 0xE5, 0xEE, 0xFF) } else { (0xF5, 0xF7, 0xFA, 0xFF) }
    } else if body_hov || arr_hov {
        (0x3A, 0x3A, 0x40, 0xFF)
    } else {
        CARD_BG
    };
    // Light tiles supply their own dark-on-light colours and skip Ui's global white-to-dark remap.
    let prev_dark = ui.dark_fg;
    ui.dark_fg = false;
    ui.fill(x, y, w, h, 4.0, bg);
    if !t.on {
        ui.outline(x, y, w, h, 4.0, 1.0, if light_mode { (0x14, 0x18, 0x20, 0x18) } else { white(0x12) });
    }
    let fg = if !t.on && light_mode { (20, 22, 26, 0xF5) } else { white(0xF5) };
    if arrow {
        ui.line(x + w - aw - 0.5, y + 6.0, x + w - aw - 0.5, y + h - 6.0, 1.0, if light_mode && !t.on { (20, 22, 26, 0x20) } else { white(0x18) });
        ui.glyph(x + w - aw / 2.0, y + h / 2.0, '\u{E70D}', 11.0, fg);
    }
    let icx = x + (w - aw) / 2.0;
    ui.glyph(icx, y + 24.0, t.icon, 18.0, fg);
    let lw = ui.text_w(t.label, 11.5, 400).min(w - aw - 8.0);
    ui.text_mid(icx - lw / 2.0, y + 53.0, t.label, 11.5, 400, fg, w - aw - 8.0);
    ui.dark_fg = prev_dark;
}

struct SliderArgs {
    id: u32,
    icon: char,
    value: f32,
}

fn track_geom(ui_w: f32) -> (f32, f32) {
    let x0 = 38.0;
    let end = (ui_w - 48.0).max(x0 + 40.0);
    (x0, end - x0)
}

/// Windows 11 thin slider: icon on the left, thin track with accent fill, white thumb, percentage on the right.
fn wslider(ui: &mut Ui, y: f32, a: SliderArgs) {
    let v = a.value.clamp(0.0, 1.0);
    ui.hit(a.id, 0.0, y, ui.w, 32.0);
    let cy = y + 16.0;
    ui.glyph(16.0, cy, a.icon, 17.0, white(0xE8));
    let (tx, tw) = track_geom(ui.w);
    ui.fill(tx, cy - 2.0, tw, 4.0, 2.0, white(0x38));
    ui.fill(tx, cy - 2.0, tw * v, 4.0, 2.0, WIN_ACCENT_BRIGHT);
    ui.circle(tx + tw * v, cy, 7.5, (0x2A, 0x2A, 0x30, 0xFF));
    ui.circle(tx + tw * v, cy, 6.2, white(0xFF));
    let pct = format!("{}%", (v * 100.0).round() as u32);
    ui.text_mid(ui.w - 38.0, cy, &pct, 11.5, 400, white(0xD8), 38.0);
}

fn slider_frac(ui_w: f32, fx: f32) -> f32 {
    let (tx, tw) = track_geom(ui_w);
    ((fx * ui_w - tx) / tw).clamp(0.0, 1.0)
}

// ------------------------------------------------------------------ Quick Settings

#[derive(Default)]
struct LiveRead {
    wifi_on: Option<bool>,
    bt_on: Option<bool>,
    bright: Option<f32>,
}

const ID_WIFI: u32 = 10;
const ID_WIFI_MORE: u32 = ID_WIFI + 0x100;
const ID_BT: u32 = 11;
const ID_DARK: u32 = 12;
const ID_POWER: u32 = 13;
const ID_DISPLAY: u32 = 14;
const ID_BATT_FOOT: u32 = 15;
const ID_GEAR: u32 = 16;
const ID_BRIGHT: u32 = 17;
const ID_VOL: u32 = 18;

pub struct WinQuickSettings {
    hwnd: isize,
    shared: Arc<Mutex<LiveRead>>,
    busy: Arc<AtomicBool>,
    wifi_on: Option<bool>,
    bt_on: Option<bool>,
    bright: Option<f32>,
    vol: f32,
    dark: bool,
    power: usize,
    drag: Option<(u32, f32)>,
    ui_w: f32,
    vol_job: Job<f32>,
    bright_job: Job<u8>,
}

impl WinQuickSettings {
    pub fn new() -> Self {
        Self {
            hwnd: 0,
            shared: Arc::new(Mutex::new(LiveRead::default())),
            busy: Arc::new(AtomicBool::new(false)),
            wifi_on: None,
            bt_on: None,
            bright: None,
            vol: sysctl::volume().unwrap_or(0.5),
            dark: sysctl::dark(),
            power: sysctl::power_mode(),
            drag: None,
            ui_w: 328.0,
            vol_job: Arc::new(Mutex::new((None, false))),
            bright_job: Arc::new(Mutex::new((None, false))),
        }
    }

    fn refresh(&self) {
        if self.hwnd == 0 || self.busy.swap(true, Ordering::SeqCst) {
            return;
        }
        let shared = self.shared.clone();
        let busy = self.busy.clone();
        let hwnd = self.hwnd;
        std::thread::spawn(move || {
            unsafe {
                let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
            }
            let wifi_on = fly_wifi::is_on();
            let bt_on = sysctl::bluetooth().and_then(|r| r.State().ok()).map(|s| s == RadioState::On);
            let bright = sysctl::brightness().map(|b| b as f32 / 100.0);
            if let Ok(mut s) = shared.lock() {
                s.wifi_on = wifi_on;
                s.bt_on = bt_on;
                s.bright = bright;
            }
            busy.store(false, Ordering::SeqCst);
            unsafe {
                let _ = PostMessageW(HWND(hwnd as *mut _), WM_FLY_DATA, WPARAM(0), LPARAM(0));
            }
        });
    }

    fn apply_slider(&mut self, id: u32, fx: f32) {
        let v = slider_frac(self.ui_w, fx);
        self.drag = Some((id, v));
        if id == ID_VOL {
            self.vol = v;
            push_job(&self.vol_job, v, sysctl::set_volume);
        } else {
            self.bright = Some(v);
            let pct = (v * 100.0).round() as u8;
            push_job(&self.bright_job, pct, sysctl::set_brightness);
        }
    }

    fn battery_status(&self) -> Option<(u8, bool, bool)> {
        let mut ps = SYSTEM_POWER_STATUS::default();
        if unsafe { GetSystemPowerStatus(&mut ps) }.is_err() || ps.BatteryFlag == 128 {
            return None;
        }
        Some((ps.BatteryLifePercent.min(100), ps.ACLineStatus == 1, ps.BatteryFlag & 8 != 0))
    }
}

impl Content for WinQuickSettings {
    fn width(&self) -> f32 {
        352.0 + 2.0 * MARGIN
    }

    fn padding(&self) -> (f32, f32) {
        (12.0, 12.0)
    }

    fn panel_radius(&self) -> f32 {
        8.0
    }

    fn panel_fill(&self) -> (u8, u8, u8, u8) {
        WIN_PANEL_FILL
    }

    fn opened(&mut self, hwnd: isize) {
        self.hwnd = hwnd;
        self.refresh();
    }

    fn period_ms(&self) -> u32 {
        3000
    }

    fn tick(&mut self) {
        self.dark = sysctl::dark();
        self.power = sysctl::power_mode();
        if self.drag.map(|d| d.0) != Some(ID_VOL) {
            if let Some(v) = sysctl::volume() {
                self.vol = v;
            }
        }
        self.refresh();
    }

    fn data(&mut self) {
        if let Ok(s) = self.shared.lock() {
            self.wifi_on = s.wifi_on;
            self.bt_on = s.bt_on;
            if self.drag.map(|d| d.0) != Some(ID_BRIGHT) {
                self.bright = s.bright;
            }
        }
    }

    fn release(&mut self, _id: u32, _fx: f32) {
        self.drag = None;
    }

    fn press(&mut self, id: u32, fx: f32) {
        if id == ID_VOL || id == ID_BRIGHT {
            self.apply_slider(id, fx);
        }
    }

    fn drag(&mut self, id: u32, fx: f32) {
        if id == ID_VOL || id == ID_BRIGHT {
            self.apply_slider(id, fx);
        }
    }

    fn click(&mut self, id: u32, fx: f32) -> Cmd {
        match id {
            ID_WIFI_MORE => return Cmd::OpenWifi,
            ID_WIFI => {
                let target = !(self.wifi_on.unwrap_or(false));
                self.wifi_on = Some(target);
                std::thread::spawn(move || {
                    fly_wifi::set_on(target);
                });
                return Cmd::None;
            }
            ID_BT => {
                let next = !(self.bt_on.unwrap_or(false));
                self.bt_on = Some(next);
                let shared = self.shared.clone();
                std::thread::spawn(move || {
                    unsafe {
                        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
                    }
                    if let Some(r) = sysctl::bluetooth() {
                        sysctl::set_radio(&r, next);
                        if let Ok(mut s) = shared.lock() {
                            s.bt_on = Some(next);
                        }
                    }
                });
                return Cmd::None;
            }
            ID_DARK => {
                sysctl::set_dark(!self.dark);
                self.dark = !self.dark;
                return Cmd::None;
            }
            ID_POWER => {
                let next = if self.power == 0 { 1 } else { 0 };
                sysctl::set_power_mode(next);
                self.power = next;
                return Cmd::None;
            }
            ID_DISPLAY => return Cmd::Launch("ms-settings:display".into()),
            ID_GEAR => return Cmd::Launch("ms-settings:".into()),
            ID_BATT_FOOT => return Cmd::Launch("ms-settings:batteries".into()),
            ID_VOL | ID_BRIGHT => {
                self.apply_slider(id, fx);
                self.drag = None;
                return Cmd::None;
            }
            _ => {}
        }
        Cmd::None
    }

    fn draw(&mut self, ui: &mut Ui) -> f32 {
        self.ui_w = ui.w;
        let w = ui.w;
        let (tw, th, gap) = ((w - 16.0) / 3.0, 74.0, 8.0);

        // Row 1: Wi-Fi (with flyout chevron), Bluetooth, Dark mode
        let wifi_label = match self.wifi_on {
            Some(false) => "Wi-Fi".to_string(),
            Some(true) => crate::menubar::net::current().map(|(s, _)| s).unwrap_or_else(|| "Wi-Fi".to_string()),
            None => "Wi-Fi".to_string(),
        };
        tile_card(ui, 0.0, 0.0, tw, th, &TileArgs { id: ID_WIFI, icon: '\u{E701}', label: &wifi_label, on: self.wifi_on == Some(true), arrow: true });
        tile_card(ui, tw + gap, 0.0, tw, th, &TileArgs { id: ID_BT, icon: '\u{E702}', label: i18n::t("Bluetooth"), on: self.bt_on == Some(true), arrow: false });
        tile_card(ui, 2.0 * (tw + gap), 0.0, tw, th, &TileArgs { id: ID_DARK, icon: '\u{E708}', label: i18n::t("Dark mode"), on: self.dark, arrow: false });

        // Row 2: Power mode, Display settings, and one clean empty cell like unpinned Win11 QS tiles
        let y2 = th + gap;
        tile_card(ui, 0.0, y2, tw, th, &TileArgs { id: ID_POWER, icon: '\u{E83F}', label: i18n::t("Power mode"), on: self.power == 0, arrow: false });
        tile_card(ui, tw + gap, y2, tw, th, &TileArgs { id: ID_DISPLAY, icon: '\u{E7F4}', label: i18n::t("Display settings"), on: false, arrow: false });

        let mut y = y2 + th + 14.0;
        if let Some(b) = self.bright {
            let v = if self.drag.map(|d| d.0) == Some(ID_BRIGHT) { self.drag.unwrap().1 } else { b };
            wslider(ui, y, SliderArgs { id: ID_BRIGHT, icon: '\u{E706}', value: v });
            y += 36.0;
        }
        let vol_v = self.drag.filter(|d| d.0 == ID_VOL).map(|d| d.1).unwrap_or(self.vol);
        let vg = if vol_v <= 0.001 { '\u{E74F}' } else if vol_v < 0.34 { '\u{E993}' } else if vol_v < 0.67 { '\u{E994}' } else { '\u{E995}' };
        wslider(ui, y, SliderArgs { id: ID_VOL, icon: vg, value: vol_v });
        y += 42.0;

        ui.fill(0.0, y, w, 1.0, 0.0, white(0x16));
        y += 8.0;
        // Footer: battery status (opens battery settings) and Windows Settings gear
        if let Some((pct, ac, charging)) = self.battery_status() {
            if ui.hit(ID_BATT_FOOT, 0.0, y, w - 52.0, 32.0) {
                ui.fill(0.0, y, w - 52.0, 32.0, 4.0, white(0x10));
            }
            ui.battery(8.0, y + 9.0, 20.0, 14.0, pct, ac, charging);
            let s = format!("{pct}%");
            ui.text_mid(34.0, y + 16.0, &s, 12.0, 500, white(0xEE), 80.0);
        }
        if ui.hit(ID_GEAR, w - 40.0, y - 2.0, 40.0, 34.0) {
            ui.fill(w - 40.0, y - 2.0, 40.0, 34.0, 4.0, white(0x14));
        }
        ui.glyph(w - 20.0, y + 15.0, '\u{E713}', 15.0, white(0xE8));
        y + 32.0
    }
}

// ------------------------------------------------------------------ Notification Center

const MONTHS: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December",
];
const DAY_KEYS: [&str; 7] = ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"];
const FULL_DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

const ID_NOTE: u32 = 500;
const ID_PREV: u32 = 900;
const ID_NEXT: u32 = 901;
const ID_TODAY: u32 = 902;
const ID_DAY_BASE: u32 = 1000;
const ID_DT_SETTINGS: u32 = 903;

struct NoteCard {
    app_name: String,
    launch: String,
    title: String,
    body: String,
    time_label: String,
    icon: Option<Pixmap>,
}

fn days_from_civil(y: i32, m: i32, d: i32) -> i64 {
    let y = y as i64 - if m <= 2 { 1 } else { 0 };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = m as i64 + if m > 2 { -3 } else { 9 };
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// Local UTC offset in seconds (from current system clock vs local clock), then local HH:MM for a FILETIME.
fn filetime_hhmm(ft: i64) -> String {
    unsafe {
        use windows::Win32::System::SystemInformation::{GetLocalTime, GetSystemTime};
        let l = GetLocalTime();
        let u = GetSystemTime();
        let local_days = days_from_civil(l.wYear as i32, l.wMonth as i32, l.wDay as i32) * 86400
            + l.wHour as i64 * 3600 + l.wMinute as i64 * 60 + l.wSecond as i64;
        let utc_days = days_from_civil(u.wYear as i32, u.wMonth as i32, u.wDay as i32) * 86400
            + u.wHour as i64 * 3600 + u.wMinute as i64 * 60 + u.wSecond as i64;
        let off = local_days - utc_days;
        let local_unix = ft / 10_000_000 - 11_644_473_600 + off;
        let tod = local_unix.rem_euclid(86400);
        format!("{:02}:{:02}", tod / 3600, (tod % 3600) / 60)
    }
}

fn build_cards(raw: Vec<crate::badges::ToastNote>) -> Vec<NoteCard> {
    raw.into_iter()
        .map(|n| {
            let is_path = n.app.to_ascii_lowercase().ends_with(".exe") || n.app.contains('\\');
            let icon_target = if is_path { n.app.clone() } else { format!("shell:AppsFolder\\{}", n.app) };
            let launch = icon_target.clone();
            let app_name = if is_path {
                crate::shell::friendly_name(Some(&n.app), None, &n.app)
            } else {
                crate::shell::friendly_name(None, Some(&n.app), &n.app)
            };
            let icon = crate::shell::icon(&icon_target, 64);
            let title = if n.title.is_empty() { app_name.clone() } else { n.title };
            NoteCard { app_name, launch, title, body: n.body, time_label: filetime_hhmm(n.time), icon }
        })
        .collect()
}

pub struct WinNotificationCenter {
    hwnd: isize,
    notes: Vec<NoteCard>,
    pending: Arc<Mutex<Option<Vec<NoteCard>>>>,
    busy: Arc<AtomicBool>,
    vy: i32,
    vm: i32,
    selected: (i32, i32, i32),
}

impl WinNotificationCenter {
    pub fn new() -> Self {
        let (y, m, d) = crate::fly_cal::today();
        Self { hwnd: 0, notes: Vec::new(), pending: Arc::new(Mutex::new(None)), busy: Arc::new(AtomicBool::new(false)), vy: y, vm: m, selected: (y, m, d) }
    }

    fn refresh(&self) {
        if self.hwnd == 0 || self.busy.swap(true, Ordering::SeqCst) {
            return;
        }
        let pending = self.pending.clone();
        let busy = self.busy.clone();
        let hwnd = self.hwnd;
        std::thread::spawn(move || {
            unsafe {
                let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
            }
            let cards = build_cards(crate::badges::toast_notes(10));
            if let Ok(mut p) = pending.lock() {
                *p = Some(cards);
            }
            busy.store(false, Ordering::SeqCst);
            unsafe {
                let _ = PostMessageW(HWND(hwnd as *mut _), WM_FLY_DATA, WPARAM(0), LPARAM(0));
            }
        });
    }

    fn step_month(&mut self, delta: i32) {
        let mut m = self.vm + delta;
        let mut y = self.vy;
        while m < 1 {
            m += 12;
            y -= 1;
        }
        while m > 12 {
            m -= 12;
            y += 1;
        }
        self.vy = y;
        self.vm = m;
    }

    fn draw_calendar(&self, ui: &mut Ui, y0: f32) -> f32 {
        let w = ui.w;
        let (ty, tm, td) = crate::fly_cal::today();
        let (sy, sm, sd) = self.selected;
        let is_today_view = (self.vy, self.vm) == (ty, tm);
        let mut y = y0;

        // Date title (click to return to today) and month chevrons on the right
        let zh = i18n::lang() == i18n::Lang::ZhCn;
        let wk_idx = crate::fly_cal::weekday(sy, sm, sd) as usize;
        let full_date = if zh {
            format!("{}月{}日 {}", sm, sd, i18n::t(FULL_DAYS[wk_idx]))
        } else {
            format!("{} {}, {}", i18n::t(MONTHS[sm as usize - 1]), sd, i18n::t(FULL_DAYS[wk_idx]))
        };
        if ui.hit(ID_TODAY, 0.0, y, w - 72.0, 28.0) {
            ui.fill(0.0, y, w - 72.0, 28.0, 4.0, white(0x10));
        }
        ui.text_mid(4.0, y + 14.0, &full_date, 13.5, 600, if is_today_view { white(0xF5) } else { WIN_ACCENT_BRIGHT }, w - 80.0);
        for (id, x, g) in [(ID_PREV, w - 66.0, '\u{E76B}'), (ID_NEXT, w - 32.0, '\u{E76C}')] {
            if ui.hit(id, x, y, 30.0, 28.0) {
                ui.fill(x, y, 30.0, 28.0, 4.0, white(0x14));
            }
            ui.glyph(x + 15.0, y + 14.0, g, 11.0, white(0xD8));
        }
        y += 34.0;

        // Weekday headers (Sunday first, matching fly_cal)
        let cw = w / 7.0;
        for (i, key) in DAY_KEYS.iter().enumerate() {
            let label = i18n::t(key);
            ui.text_mid(i as f32 * cw + (cw - ui.text_w(label, 10.5, 500)) / 2.0, y + 10.0, label, 10.5, 500, white(0x90), cw);
        }
        y += 24.0;

        let rh = 34.0;
        let dim = crate::fly_cal::days_in(self.vy, self.vm);
        let first_wd = crate::fly_cal::weekday(self.vy, self.vm, 1);
        for d in 1..=dim {
            let cell = first_wd + d - 1;
            let col = cell % 7;
            let row = cell / 7;
            let (cx, cy) = (col as f32 * cw, y + row as f32 * rh);
            let id = ID_DAY_BASE + d as u32;
            let hov = ui.hit(id, cx, cy, cw, rh);
            let is_today = (self.vy, self.vm, d) == (ty, tm, td);
            let is_sel = (sy, sm, sd) == (self.vy, self.vm, d);
            let mid_x = cx + cw / 2.0;
            if is_today {
                ui.circle(mid_x, cy + rh / 2.0, 12.5, WIN_ACCENT);
            } else if is_sel {
                ui.circle(mid_x, cy + rh / 2.0, 12.5, white(0x24));
            } else if hov {
                ui.circle(mid_x, cy + rh / 2.0, 12.5, white(0x14));
            }
            let s = d.to_string();
            let sw = ui.text_w(&s, 12.0, if is_today { 600 } else { 400 });
            let fg = if is_today { white(0xFF) } else if col == 0 || col == 6 { white(0xA8) } else { white(0xE8) };
            ui.text_mid(mid_x - sw / 2.0, cy + rh / 2.0, &s, 12.0, if is_today { 600 } else { 400 }, fg, cw - 4.0);
        }
        y += ((first_wd + dim - 1) / 7 + 1) as f32 * rh + 4.0;
        y
    }
}

impl Content for WinNotificationCenter {
    fn width(&self) -> f32 {
        364.0 + 2.0 * MARGIN
    }

    fn padding(&self) -> (f32, f32) {
        (12.0, 12.0)
    }

    fn panel_radius(&self) -> f32 {
        8.0
    }

    fn panel_fill(&self) -> (u8, u8, u8, u8) {
        WIN_PANEL_FILL
    }

    fn opened(&mut self, hwnd: isize) {
        self.hwnd = hwnd;
        self.refresh();
    }

    fn period_ms(&self) -> u32 {
        5000
    }

    fn tick(&mut self) {
        self.refresh();
    }

    fn data(&mut self) {
        if let Ok(mut p) = self.pending.lock() {
            if let Some(list) = p.take() {
                self.notes = list;
            }
        }
    }

    fn draw(&mut self, ui: &mut Ui) -> f32 {
        let w = ui.w;
        let mut y = 0.0;
        if self.notes.is_empty() {
            ui.glyph(w / 2.0, y + 34.0, '\u{EA8F}', 22.0, white(0x60));
            ui.text_mid((w - ui.text_w(i18n::t("No new notifications"), 12.0, 400)) / 2.0, y + 68.0, i18n::t("No new notifications"), 12.0, 400, white(0x90), w);
            y += 92.0;
        } else {
            for (i, n) in self.notes.iter().enumerate() {
                let card_h = if n.body.is_empty() { 52.0 } else { 74.0 };
                let hov = ui.hit(ID_NOTE + i as u32, 0.0, y, w, card_h);
                ui.fill(0.0, y, w, card_h, 4.0, if hov { (0x35, 0x35, 0x3B, 0xFF) } else { CARD_BG });
                if let Some(icon) = &n.icon {
                    ui.image(icon, 12.0, y + 10.0, 18.0, 18.0);
                } else {
                    ui.circle(21.0, y + 19.0, 9.0, white(0x18));
                }
                ui.text_mid(38.0, y + 19.0, &n.app_name, 11.0, 400, white(0xB0), w - 90.0);
                let tw = ui.text_w(&n.time_label, 10.5, 400);
                ui.text_mid(w - 12.0 - tw, y + 19.0, &n.time_label, 10.5, 400, white(0x88), tw + 4.0);
                ui.text_mid(12.0, y + 40.0, &n.title, 12.5, 600, white(0xF5), w - 24.0);
                if !n.body.is_empty() {
                    ui.text_mid(12.0, y + 59.0, &n.body, 11.5, 400, white(0xC8), w - 24.0);
                }
                y += card_h + 8.0;
            }
        }

        y += 4.0;
        ui.fill(0.0, y, w, 1.0, 0.0, white(0x16));
        y += 10.0;
        y = self.draw_calendar(ui, y);

        ui.fill(0.0, y, w, 1.0, 0.0, white(0x16));
        y += 6.0;
        if ui.hit(ID_DT_SETTINGS, 0.0, y, w, 34.0) {
            ui.fill(0.0, y, w, 34.0, 4.0, white(0x12));
        }
        ui.glyph(18.0, y + 17.0, '\u{E713}', 14.0, white(0xD8));
        ui.text_mid(36.0, y + 17.0, i18n::t("Date & time settings"), 12.0, 400, white(0xEC), w - 44.0);
        y + 34.0
    }

    fn click(&mut self, id: u32, _fx: f32) -> Cmd {
        match id {
            ID_PREV => {
                self.step_month(-1);
                Cmd::None
            }
            ID_NEXT => {
                self.step_month(1);
                Cmd::None
            }
            ID_TODAY => {
                let (y, m, d) = crate::fly_cal::today();
                self.vy = y;
                self.vm = m;
                self.selected = (y, m, d);
                Cmd::None
            }
            ID_DT_SETTINGS => Cmd::Launch("ms-settings:dateandtime".into()),
            n if (ID_DAY_BASE..ID_DAY_BASE + 31).contains(&n) => {
                self.selected = (self.vy, self.vm, (n - ID_DAY_BASE) as i32);
                Cmd::None
            }
            n if (ID_NOTE..ID_NOTE + self.notes.len() as u32).contains(&n) => {
                let target = self.notes[(n - ID_NOTE) as usize].launch.clone();
                if target.is_empty() { Cmd::None } else { Cmd::Launch(target) }
            }
            _ => Cmd::None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{days_from_civil, slider_frac};

    #[test]
    fn slider_value_maps_track_edges() {
        let ui_w = 328.0; // track: 38.0 .. 280.0 (width 242)
        assert_eq!(slider_frac(ui_w, 0.0), 0.0);
        assert_eq!(slider_frac(ui_w, 38.0 / ui_w), 0.0);
        assert_eq!(slider_frac(ui_w, 280.0 / ui_w), 1.0);
        let mid = slider_frac(ui_w, (38.0 + 121.0) / ui_w);
        assert!((mid - 0.5).abs() < 1e-6);
    }

    #[test]
    fn civil_days_match_known_epoch() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(2024, 2, 29), days_from_civil(2024, 2, 28) + 1);
        assert_eq!(days_from_civil(2024, 3, 1) - days_from_civil(2024, 2, 28), 2);
    }
}

#[cfg(test)]
#[test]
#[ignore = "renders preview PNGs to target/ for visual inspection"]
fn win_panels_snapshot() {
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
    }
    let mut qs = WinQuickSettings::new();
    qs.bright = Some(0.72);
    let (w1, h1, b1) = crate::flyout::snapshot(&mut qs, 1.5);
    crate::gfx::save_png("target/win_qs.png", w1, h1, &b1);
    let mut nc = WinNotificationCenter::new();
    let (w2, h2, b2) = crate::flyout::snapshot(&mut nc, 1.5);
    crate::gfx::save_png("target/win_nc.png", w2, h2, &b2);
    let mut lay = crate::fly_layout::KeyboardLayoutFly::new_win();
    let (w3, h3, b3) = crate::flyout::snapshot(&mut lay, 1.5);
    crate::gfx::save_png("target/win_layout.png", w3, h3, &b3);
    assert!(w1 > 0 && h1 > 0 && w2 > 0 && h2 > 0 && w3 > 0 && h3 > 0);
}
