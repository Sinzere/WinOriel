//! %APPDATA%\WinOriel\config.json, shared with the C# build (same keys, same defaults as Config.cs).

use serde_json::{json, Map, Value};

#[derive(Clone)]
pub struct Config {
    pub pinned: Vec<String>,
    pub icon_size: f64,
    pub magnify: f64,
    /// Gap between the dock and the screen edge it sits on, in DIPs (0: the plate touches the edge).
    pub dock_gap: f64,
    /// Which screen edge the dock sits on: "left", "bottom" or "right".
    pub dock_position: String,
    /// Dock style: "capsule" (the compact capsule taskbar, the default) or "classic" (the macOS dock).
    pub dock_style: String,
    /// Uniform scale of the capsule taskbar (height, icons, text and gaps); 1.0 keeps the original 38 DIP size.
    pub capsule_scale: f64,
    /// Capsule plate background: false = solid fill, true = frosted glass showing the blurred backdrop.
    pub capsule_glass: bool,
    /// `#RRGGBB` colour of the capsule plates (solid fill colour, or tint over glass).
    pub capsule_color: String,
    /// Solid background opacity (0.3–1.0).
    pub capsule_opacity: f64,
    /// Glass tint strength / colour depth (0.0–1.0) overlaid on the frosted glass.
    pub capsule_tint_strength: f64,
    pub hide_taskbar: bool,
    pub menu_bar: bool,
    pub genie: bool,
    /// Put every app icon on a macOS-style squircle tile.
    pub icon_tiles: bool,
    /// Slide the dock away until the pointer touches the bottom edge (no space reserved for it).
    pub auto_hide: bool,
    /// Red unread badges from window titles and Action Center toasts.
    pub badges: bool,
    /// Host the notification-area icons behind a ^ item in the menu bar.
    pub tray_icons: bool,
    /// A maximized window under the menu bar turns the bar solid (dark or light by theme), as macOS does; off keeps
    /// the bar as it is over every window.
    pub menu_bar_solid: bool,
    /// Claude Code / Codex token burn and limits in the menu bar, read from their local logs.
    pub ai_usage: bool,
    /// Tokens per 5-hour Claude block that count as 100% (Claude Code logs no limit itself). None = no %.
    pub claude_limit_5h: Option<u64>,
    /// Ask Anthropic's usage endpoint (with Claude Code's own login) for Claude's real 5-hour / weekly limits.
    pub claude_usage_oauth: bool,
    /// Dock item key → image or exe the user picked as its icon (right-click → Change Icon…).
    pub icon_overrides: Map<String, Value>,
    /// Up to 3 apps that ran unpinned and quit, newest first, shown after a divider like macOS
    /// ({Key, Launch, Exe, Aumid, Name}).
    pub recent: Vec<Value>,
    pub show_recents: bool,
    /// Ask GitHub for a newer WinOriel release at start and every 6 hours (nothing installs without a click).
    pub update_check: bool,
    /// Hovering an open app fans its window previews (or its single window's preview) out above its icon.
    pub window_fan: bool,
    /// A tap of the Windows key opens Spotlight instead of Start.
    pub win_spotlight: bool,
    /// Alt+Space opens Spotlight. On by default as it always was; off leaves the key to launchers such as Flow Launcher.
    pub spotlight_hotkey: bool,
    /// Christmas touches (snow, festive dock dots, calendar countdown): "auto" (December only), "on", "off"
    pub seasonal: String,
    /// snow drifting through the menu bar while the Christmas theme is on
    pub snow: bool,
    /// A Downloads folder item before the Trash; click lists the newest files.
    pub downloads_stack: bool,
    /// A Batteries tile before Downloads: the charge of wireless mice, keyboards and headsets (wireless.rs).
    pub dock_batteries: bool,
    /// The battery percentage next to the battery icon (off like macOS; still shown at 20% or less).
    pub battery_percent: bool,
    /// Show a dock on secondary monitors, in addition to the primary monitor.
    pub secondary_docks: bool,
    /// macOS-style widgets on the desktop (clock, date, battery, system).
    pub desktop_widgets: bool,
    // the widget layout is its own "Widgets" object (widget_cfg.rs), written by the widget window
    /// macOS-style Alt+Tab: one icon per app in a frosted panel (replaces the Windows switcher).
    pub app_switcher: bool,
    /// Alt+Tab lists only the windows on the monitor it opens on (and the current virtual desktop always).
    pub switcher_this_screen: bool,
    /// Alt+Tab lists each window on its own (titled, in Z-order) instead of one icon per app.
    pub switcher_per_window: bool,
    /// Alt+` cycles through the windows of the app in front while the Alt+Tab switcher is on (Alt+Shift+` goes back).
    pub alt_backtick: bool,
    /// How long the Genie minimize takes, in ms (restoring takes a little less).
    pub genie_ms: f64,
    /// Multiplier on how fast icons grow and shrink under the pointer.
    pub magnify_speed: f64,
    /// How long a hidden dock lingers after the pointer leaves, in ms.
    pub hide_delay_ms: f64,
    /// Multiplier on how fast an auto-hiding dock slides in and out.
    pub hide_speed: f64,
    /// Snap instead of animating: magnification, auto-hide and a very short minimize.
    pub reduce_motion: bool,
    /// The dock's glass shows the app windows behind it, captured live (backdrop.rs). Off: the wallpaper only,
    /// for GPUs or drivers that struggle with window capture.
    pub live_glass: bool,
    /// An app's icon bounces while it starts, as on macOS (#18: some want it still).
    pub launch_bounce: bool,
    /// An app asking for attention (a new message) keeps bouncing until it is opened, instead of five times (#32).
    pub attention_repeat: bool,
    /// A colour laid over the dock's glass: "none" (clear, the default), "auto" (dark in Windows dark mode,
    /// light otherwise), "dark", "light" or "color" (dock_tint_color).
    pub dock_tint: String,
    /// For "color": blue, purple, pink, orange, green, or any "#RRGGBB".
    pub dock_tint_color: String,
    /// How strong the tint is, 0 to 1.
    pub dock_tint_strength: f64,
    /// Interface language: "auto" (follow Windows), "en", "id" or "zh-CN".
    pub language: String,
    pub interface_font: String,
    /// All apps: "apps" (the macOS 26 Apps window, the default) or "classic" (the full-screen Launchpad).
    pub launchpad_style: String,
    /// While a full-screen app is in front (a browser in F11, a video, a borderless game), resting the pointer on
    /// the bottom edge slides the dock up over it, as on macOS. Off (the default): the dock stays away until that
    /// app leaves.
    pub fullscreen_reveal: bool,
    /// What hovering an open app shows: "fan" (the hand of cards, the default) or "picker" (a row
    /// of live previews with titles and close buttons).
    pub window_preview: String,
    /// An app with two windows gets two running dots, with three or more three (off, the default: always one, as
    /// on macOS).
    pub window_dots: bool,
    /// Clicking the icon of the app in front goes to its next window when it has several (off, the default: the
    /// click minimizes them all, as it does for an app with one window).
    pub click_cycles: bool,
    /// The menu bar stays where it is, on top, while a full-screen app is in front (off, the default: it goes
    /// away with the dock until that app leaves). Exclusive full screen, which nothing can be drawn over, still
    /// sends it away.
    pub menu_bar_fullscreen: bool,
    /// Keys we don't know (written by a newer build) survive a save.
    extra: Map<String, Value>,
}

/// Allowed ranges (min, max) of the numeric settings.
pub const ICON_SIZE: (f64, f64) = (16.0, 128.0);
pub const CAPSULE_SCALE: (f64, f64) = (0.75, 1.5);
pub const CAPSULE_OPACITY: (f64, f64) = (0.3, 1.0);
pub const MAGNIFY: (f64, f64) = (1.0, 3.0);
pub const GENIE_MS: (f64, f64) = (150.0, 1500.0);
pub const HIDE_DELAY_MS: (f64, f64) = (0.0, 2000.0);
pub const SPEED: (f64, f64) = (0.25, 4.0);
/// Settings slider range for the gap under the dock, in DIPs
pub const DOCK_GAP: (f64, f64) = (0.0, 24.0);

/// `DockPosition` values, in the order Settings shows them.
pub const POSITIONS: [&str; 3] = ["left", "bottom", "right"];


/// Screen edge the dock sits on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DockEdge {
    Left,
    Bottom,
    Right,
}

impl DockEdge {
    pub fn parse(s: &str) -> Self {
        match s {
            "left" => Self::Left,
            "right" => Self::Right,
            _ => Self::Bottom,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Bottom => "bottom",
            Self::Right => "right",
        }
    }

    /// Icons stack vertically on a side edge.
    pub fn vertical(self) -> bool {
        !matches!(self, Self::Bottom)
    }

    /// Which way magnification grows: left is +X, right is −X, bottom is −Y (up).
    pub fn cross_sign(self) -> f64 {
        match self {
            Self::Left => 1.0,
            Self::Right | Self::Bottom => -1.0,
        }
    }
}

/// Centers of items laid out along the dock, in DIPs from the start of the content.
pub fn along_centers(widths: &[f64], gap: f64) -> Vec<f64> {
    let mut x = 0.0;
    let mut out = Vec::with_capacity(widths.len());
    for &w in widths {
        out.push(x + w / 2.0);
        x += w + gap;
    }
    out
}

/// Cross-axis position of an icon's top-left (x on a side dock, y on the bottom).
/// `outer` is the plate edge that touches the screen side: the bottom, the left, or the right.
/// A larger icon stays on that edge and grows inward (`cross_sign`).
pub fn icon_cross(edge: DockEdge, outer: f64, pad: f64, size: f64, bounce: f64) -> f64 {
    match edge {
        DockEdge::Left => outer + pad + bounce,
        DockEdge::Right | DockEdge::Bottom => outer - pad - size - bounce,
    }
}

impl Config {
    /// Per-frame smoothing factor for a rate (1/s) scaled by a speed setting; 1 = jump there now.
    pub fn ease(&self, dt: f64, rate: f64, speed: f64) -> f64 {
        if self.reduce_motion {
            1.0
        } else {
            1.0 - (-dt * rate * speed).exp()
        }
    }

    /// Genie length in seconds for a minimize (false) or a restore (true).
    /// The Christmas theme is on now: always, never, or (auto) through December.
    pub fn festive(&self) -> bool {
        match self.seasonal.as_str() {
            "on" => true,
            "off" => false,
            _ => unsafe { windows::Win32::System::SystemInformation::GetLocalTime() }.wMonth == 12,
        }
    }

    /// Snow is falling: the theme is on, snow is wanted and motion is not reduced.
    pub fn snowing(&self) -> bool {
        self.snow && !self.reduce_motion && self.festive()
    }

    pub fn genie_secs(&self, restore: bool) -> f64 {
        let s = if self.reduce_motion { 0.15 } else { self.genie_ms / 1000.0 };
        if restore { s * 0.5 / 0.56 } else { s }
    }
}

pub fn dir() -> String {
    // A test build keeps to a folder of its own: Config::from_value saves a config that has no AppsInDock yet, so
    // a round-trip test would otherwise replace the config.json of whoever runs `cargo test`, and the dock they
    // have running would pick that up (seen.json, the logs and the widget notes live here too).
    if cfg!(test) {
        return std::env::temp_dir().join(format!("winoriel-test-{}", std::process::id())).to_string_lossy().into_owned();
    }
    format!("{}\\WinOriel", std::env::var("APPDATA").unwrap_or_default())
}

pub fn path() -> String {
    format!("{}\\config.json", dir())
}

/// The dock's Apps item (macOS 26's Launchpad icon): opens the Apps window, or the full-screen Launchpad.
pub const APPS_ITEM: &str = "winoriel:apps";

/// Values of DockTint, in the order Settings shows them.
pub const TINTS: [&str; 5] = ["none", "auto", "dark", "light", "color"];
/// Named DockTintColor values, in the order Settings shows them (macOS accent colours).
pub const TINT_COLORS: [(&str, (u8, u8, u8)); 5] =
    [("blue", (10, 132, 255)), ("purple", (191, 90, 242)), ("pink", (255, 55, 95)), ("orange", (255, 159, 10)), ("green", (48, 209, 88))];

#[cfg(test)]
mod tint_tests {
    use super::*;
    #[test]
    fn tint_defaults_clear_and_parses_colours() {
        let mut c = Config::default();
        assert_eq!(c.dock_tint_rgba(true), None, "clear glass by default, as in 0.7.0");
        c.dock_tint = "auto".into();
        assert_eq!(c.dock_tint_rgba(true), Some((36, 31, 28, 89)));
        assert_eq!(c.dock_tint_rgba(false), Some((249, 247, 245, 89)));
        c.dock_tint = "color".into();
        c.dock_tint_color = "#FF8000".into();
        c.dock_tint_strength = 1.0;
        assert_eq!(c.dock_tint_rgba(false), Some((255, 128, 0, 255)));
        c.dock_tint_strength = 0.0;
        assert_eq!(c.dock_tint_rgba(false), None);
        assert_eq!(tint_rgb("Purple"), Some((191, 90, 242)));
        assert_eq!(tint_rgb("#12345"), None);
        assert_eq!(tint_rgb("nope"), None);
        let v = Config::from_value(Some(serde_json::json!({"DockTint": "dark", "DockTintColor": "#00ff00", "DockTintStrength": 3.0, "AppsInDock": true}))).unwrap();
        assert_eq!((v.dock_tint.as_str(), v.dock_tint_color.as_str(), v.dock_tint_strength), ("dark", "#00ff00", 1.0));
        let back = Config::from_value(Some(v.to_value())).unwrap();
        assert_eq!(back.dock_tint, "dark");
    }
}

/// A DockTintColor as RGB: a name from TINT_COLORS or "#RRGGBB".
pub fn tint_rgb(s: &str) -> Option<(u8, u8, u8)> {
    if let Some(&(_, c)) = TINT_COLORS.iter().find(|(n, _)| n.eq_ignore_ascii_case(s)) {
        return Some(c);
    }
    let h = s.strip_prefix('#')?;
    if h.len() != 6 || !h.is_ascii() {
        return None;
    }
    let p = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    Some((p(0)?, p(2)?, p(4)?))
}

impl Config {
    /// The colour laid over the dock's glass (RGBA), or None for clear glass.
    pub fn dock_tint_rgba(&self, system_dark: bool) -> Option<(u8, u8, u8, u8)> {
        const DARK: (u8, u8, u8) = (36, 31, 28);
        const LIGHT: (u8, u8, u8) = (249, 247, 245);
        let rgb = match self.dock_tint.as_str() {
            "auto" => if system_dark { DARK } else { LIGHT },
            "dark" => DARK,
            "light" => LIGHT,
            "color" => tint_rgb(&self.dock_tint_color)?,
            _ => return None,
        };
        let a = (self.dock_tint_strength.clamp(0.0, 1.0) * 255.0).round() as u8;
        (a > 0).then_some((rgb.0, rgb.1, rgb.2, a))
    }
}

impl Default for Config {
    fn default() -> Self {
        Config {
            pinned: [
                r"shell:AppsFolder\Microsoft.Windows.Explorer",
                APPS_ITEM,
                r"shell:AppsFolder\Chrome",
                r"shell:AppsFolder\Microsoft.OutlookForWindows_8wekyb3d8bbwe!Microsoft.OutlookforWindows",
                r"shell:AppsFolder\Microsoft.WindowsTerminal_8wekyb3d8bbwe!App",
                r"shell:AppsFolder\Microsoft.VisualStudioCode",
                r"shell:AppsFolder\com.squirrel.Discord.Discord",
                r"shell:AppsFolder\windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel",
            ]
            .iter()
            .map(|s| s.to_string())
            .collect(),
            icon_size: 52.0,
            magnify: 1.75,
            dock_gap: 6.0,
            dock_position: "bottom".into(),
            dock_style: "capsule".into(),
            capsule_scale: 1.0,
            capsule_glass: false,
            capsule_color: "#090A0C".into(),
            capsule_opacity: 0.91,
            capsule_tint_strength: 0.2,
            hide_taskbar: true,
            menu_bar: true,
            genie: true,
            icon_tiles: true,
            auto_hide: false,
            badges: true,
            tray_icons: true,
            menu_bar_solid: false,
            ai_usage: true,
            claude_limit_5h: None,
            claude_usage_oauth: false,
            icon_overrides: Map::new(),
            recent: Vec::new(),
            show_recents: true,
            update_check: true,
            window_fan: true,
            win_spotlight: false,
            spotlight_hotkey: true, // as it has always been; Flow Launcher and the like can ask for the key off
            seasonal: "auto".into(),
            snow: true,
            downloads_stack: true,
            dock_batteries: true,
            desktop_widgets: true,
            app_switcher: true,
            switcher_this_screen: false, // opt in: existing multi-monitor setups keep the all-screens list
            switcher_per_window: false, // opt in: the one-icon-per-app list stays the default
            alt_backtick: true,
            battery_percent: false,
            secondary_docks: true,
            genie_ms: 560.0,
            magnify_speed: 1.0,
            hide_delay_ms: 350.0,
            hide_speed: 1.0,
            reduce_motion: false,
            live_glass: true,
            launch_bounce: true,
            attention_repeat: false,
            dock_tint: "none".into(),
            dock_tint_color: "blue".into(),
            dock_tint_strength: 0.35,
            language: "auto".into(),
            interface_font: "auto".into(),
            launchpad_style: "apps".into(),
            // the window and full-screen options are opt in: an upgraded dock acts as it did until they are turned on
            fullscreen_reveal: false,
            window_preview: "fan".into(),
            window_dots: false,
            click_cycles: false,
            menu_bar_fullscreen: false, // a full-screen video keeps the whole screen unless asked
            extra: Map::new(),
        }
    }
}

fn backup_path() -> String {
    format!("{}.bak", path())
}

/// Write text through a temporary file and a rename, so a crash or power cut mid-write never leaves a
/// half-written file (which the next start would read as no config at all). Retries rename briefly in case
/// antivirus or an editor momentarily holds the destination, and reports success to the caller.
fn write_atomic(s: &str) -> bool {
    let tmp = format!("{}.tmp", path());
    if std::fs::write(&tmp, s).is_err() {
        return false;
    }
    for attempt in 0..4 {
        if std::fs::rename(&tmp, path()).is_ok() {
            return true;
        }
        if attempt < 3 {
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
    }
    let _ = std::fs::remove_file(&tmp);
    std::fs::write(path(), s).is_ok()
}

fn bytes_hash(b: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &x in b {
        h ^= x as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

pub(crate) fn raw_fingerprint(raw: &str) -> u64 {
    bytes_hash(raw.as_bytes())
}

pub(crate) fn disk_fingerprint() -> Option<u64> {
    std::fs::read(path()).ok().map(|b| bytes_hash(&b))
}

pub(crate) fn read_disk_raw() -> Option<String> {
    std::fs::read_to_string(path()).ok()
}

/// Write `val` to config.json atomically and refresh the last-good `.bak` from the previous valid config.
/// Returns the FNV fingerprint of the exact bytes written.
fn write_config_value(val: &Value) -> Option<u64> {
    let s = serde_json::to_string_pretty(val).ok()?;
    if serde_json::from_str::<Value>(&s).is_err() {
        return None;
    }
    let _ = std::fs::create_dir_all(dir());
    if let Ok(prev) = std::fs::read_to_string(path()) {
        if serde_json::from_str::<Value>(prev.trim_start_matches('\u{feff}')).is_ok() {
            let _ = std::fs::copy(path(), backup_path());
        }
    }
    if write_atomic(&s) {
        Some(raw_fingerprint(&s))
    } else {
        None
    }
}

fn parse_raw_config(raw: &str) -> Option<(Config, bool)> {
    let v: Value = serde_json::from_str(raw.trim_start_matches('\u{feff}')).ok()?;
    let need_marker = v.get("AppsInDock").is_none();
    let c = Config::from_value(Some(v))?;
    Some((c, need_marker))
}

/// Merge the in-memory config onto what is currently on disk: only keys that changed in memory since
/// `base` overwrite `disk`. Keys edited externally on disk meanwhile (and unknown keys) are left intact.
pub(crate) fn merge_for_save(cur: &Value, base: &Value, disk: Option<Value>) -> Value {
    let (Some(cur_obj), Some(base_obj)) = (cur.as_object(), base.as_object()) else { return cur.clone() };
    let mut out: Map<String, Value> = match disk {
        Some(Value::Object(d)) => d,
        _ => cur_obj.clone(),
    };
    let keys: std::collections::BTreeSet<&String> = cur_obj.keys().chain(base_obj.keys()).collect();
    for k in keys {
        let cv = cur_obj.get(k);
        let bv = base_obj.get(k);
        if cv != bv {
            match cv {
                Some(v) => {
                    out.insert(k.clone(), v.clone());
                }
                None => {
                    out.remove(k);
                }
            }
        }
    }
    Value::Object(out)
}

impl Config {
    /// Read the config from disk. Only a genuinely missing file gets a fresh default written; a file that
    /// exists but is locked or unreadable right now is retried, never overwritten with defaults. If it is
    /// permanently unreadable, fall back to the last-good `.bak` or defaults in memory only.
    pub fn load() -> Config {
        if !std::path::Path::new(&path()).exists() {
            let mut c = Config::default();
            c.extra.insert("AppsInDock".into(), Value::Bool(true));
            c.save();
            return c;
        }
        for attempt in 0..5 {
            if let Ok(raw) = std::fs::read_to_string(path()) {
                if let Some((c, need_marker)) = parse_raw_config(&raw) {
                    if need_marker {
                        c.save();
                    }
                    return c;
                }
            }
            if attempt < 4 {
                std::thread::sleep(std::time::Duration::from_millis(80));
            }
        }
        if let Ok(raw) = std::fs::read_to_string(backup_path()) {
            if let Some((c, _)) = parse_raw_config(&raw) {
                return c;
            }
        }
        let mut c = Config::default();
        c.extra.insert("AppsInDock".into(), Value::Bool(true));
        c
    }

    pub(crate) fn from_value(value: Option<Value>) -> Option<Config> {
        let mut c = Config::default();
        let Some(Value::Object(mut v)) = value else { return None };
        let mut b = |k: &str, d: &mut bool| {
            if let Some(x) = v.remove(k).and_then(|x| x.as_bool()) {
                *d = x;
            }
        };
        b("HideTaskbar", &mut c.hide_taskbar);
        b("MenuBar", &mut c.menu_bar);
        b("Genie", &mut c.genie);
        b("IconTiles", &mut c.icon_tiles);
        b("AutoHide", &mut c.auto_hide);
        b("Badges", &mut c.badges);
        b("TrayIcons", &mut c.tray_icons);
        b("MenuBarSolidWhenMaximized", &mut c.menu_bar_solid);
        b("AiUsage", &mut c.ai_usage);
        b("ClaudeUsageOAuth", &mut c.claude_usage_oauth);
        b("ShowRecents", &mut c.show_recents);
        b("UpdateCheck", &mut c.update_check);
        b("WindowFan", &mut c.window_fan);
        b("WinKeySpotlight", &mut c.win_spotlight);
        b("SpotlightHotkey", &mut c.spotlight_hotkey);
        b("Snow", &mut c.snow);
        b("DownloadsStack", &mut c.downloads_stack);
        b("DockBatteries", &mut c.dock_batteries);
        b("BatteryPercent", &mut c.battery_percent);
        b("SecondaryDocks", &mut c.secondary_docks);
        b("DesktopWidgets", &mut c.desktop_widgets);
        b("AppSwitcher", &mut c.app_switcher);
        b("SwitcherThisScreen", &mut c.switcher_this_screen);
        b("SwitcherPerWindow", &mut c.switcher_per_window);
        b("AltBacktick", &mut c.alt_backtick);
        b("ReduceMotion", &mut c.reduce_motion);
        // "DockLiquidGlass" is the name people guessed for it (#12); LiveGlass wins when both are there
        b("DockLiquidGlass", &mut c.live_glass);
        b("LiveGlass", &mut c.live_glass);
        b("LaunchBounce", &mut c.launch_bounce);
        b("BounceUntilOpened", &mut c.attention_repeat);
        b("FullscreenReveal", &mut c.fullscreen_reveal);
        b("WindowDots", &mut c.window_dots);
        b("ClickCycles", &mut c.click_cycles);
        b("MenuBarFullscreen", &mut c.menu_bar_fullscreen);
        if let Some(s) = v.remove("Seasonal").and_then(|x| x.as_str().map(String::from)) {
            if ["auto", "on", "off"].contains(&s.as_str()) {
                c.seasonal = s;
            }
        }
        let mut f = |k: &str, d: &mut f64, lo: f64, hi: f64| {
            if let Some(x) = v.remove(k).and_then(|x| x.as_f64()) {
                *d = x.clamp(lo, hi);
            }
        };
        f("GenieDuration", &mut c.genie_ms, GENIE_MS.0, GENIE_MS.1);
        f("MagnifySpeed", &mut c.magnify_speed, SPEED.0, SPEED.1);
        f("AutoHideDelay", &mut c.hide_delay_ms, HIDE_DELAY_MS.0, HIDE_DELAY_MS.1);
        f("AutoHideSpeed", &mut c.hide_speed, SPEED.0, SPEED.1);
        f("DockTintStrength", &mut c.dock_tint_strength, 0.0, 1.0);
        if let Some(Value::String(face)) = v.remove("InterfaceFont") {
            c.interface_font = face;
        }
        if let Some(l) = v.remove("Language").and_then(|x| x.as_str().map(String::from)) {
            if crate::i18n::LANGUAGES.iter().any(|&(code, _)| code == l) {
                c.language = l;
            }
        }
        if let Some(s) = v.remove("DockTint").and_then(|x| x.as_str().map(String::from)) {
            if TINTS.contains(&s.as_str()) {
                c.dock_tint = s;
            }
        }
        if let Some(s) = v.remove("DockTintColor").and_then(|x| x.as_str().map(String::from)) {
            if tint_rgb(&s).is_some() {
                c.dock_tint_color = s;
            }
        }
        if let Some(l) = v.remove("LaunchpadStyle").and_then(|x| x.as_str().map(String::from)) {
            if ["apps", "classic"].contains(&l.as_str()) {
                c.launchpad_style = l;
            }
        }
        if let Some(l) = v.remove("WindowPreview").and_then(|x| x.as_str().map(String::from)) {
            if ["picker", "fan"].contains(&l.as_str()) {
                c.window_preview = l;
            }
        }
        if let Some(l) = v.remove("DockPosition").and_then(|x| x.as_str().map(String::from)) {
            if POSITIONS.contains(&l.as_str()) {
                c.dock_position = l;
            }
        }
        // The classic Mac dock is retired: any legacy DockStyle ("classic" or other) loads as capsule and is
        // rewritten as "capsule" on the next save. Unknown keys stay in `extra` untouched.
        v.remove("DockStyle");
        if let Some(Value::Array(r)) = v.remove("Recent") {
            c.recent = r.into_iter().filter(|x| x.get("Key").and_then(|k| k.as_str()).is_some()).collect();
        }
        c.claude_limit_5h = v.remove("ClaudeLimit5h").and_then(|x| x.as_u64()).filter(|x| *x > 0);
        if let Some(Value::Object(o)) = v.remove("IconOverrides") {
            c.icon_overrides = o;
        }
        if let Some(Value::Array(p)) = v.remove("Pinned") {
            c.pinned = p.iter().filter_map(|s| s.as_str().map(String::from)).collect();
        }
        if let Some(x) = v.remove("IconSize").and_then(|x| x.as_f64()) {
            c.icon_size = x.clamp(ICON_SIZE.0, ICON_SIZE.1);
        }
        if let Some(x) = v.remove("Magnify").and_then(|x| x.as_f64()) {
            c.magnify = x.clamp(MAGNIFY.0, MAGNIFY.1);
        }
        if let Some(x) = v.remove("DockGap").and_then(|x| x.as_f64()) {
            c.dock_gap = x.clamp(DOCK_GAP.0, DOCK_GAP.1);
        }
        if let Some(x) = v.remove("CapsuleScale").and_then(|x| x.as_f64()) {
            if x.is_finite() {
                c.capsule_scale = x.clamp(CAPSULE_SCALE.0, CAPSULE_SCALE.1);
            }
        }
        if let Some(b) = v.remove("CapsuleGlass").and_then(|x| x.as_bool()) {
            c.capsule_glass = b;
        }
        if let Some(s) = v.remove("CapsuleColor").and_then(|x| x.as_str().map(String::from)) {
            if tint_rgb(&s).is_some() {
                c.capsule_color = s;
            }
        }
        if let Some(x) = v.remove("CapsuleOpacity").and_then(|x| x.as_f64()) {
            if x.is_finite() {
                c.capsule_opacity = x.clamp(CAPSULE_OPACITY.0, CAPSULE_OPACITY.1);
            }
        }
        if let Some(x) = v.remove("CapsuleTintStrength").and_then(|x| x.as_f64()) {
            if x.is_finite() {
                c.capsule_tint_strength = x.clamp(0.0, 1.0);
            }
        }
        c.extra = v;
        // docks set up before the Apps item existed get it once, after Finder (File Explorer) as on macOS;
        // removed later, it stays removed. Pure parse: Config::load persists the marker when needed.
        if !c.extra.contains_key("AppsInDock") {
            if !c.pinned.iter().any(|p| p == APPS_ITEM) {
                c.pinned.insert(c.pinned.len().min(1), APPS_ITEM.into());
            }
            c.extra.insert("AppsInDock".into(), Value::Bool(true));
        }
        Some(c)
    }

    /// A string setting this build has no field for (read-only, kept as it is on save).
    pub fn extra_str(&self, key: &str) -> Option<String> {
        self.extra.get(key).and_then(|v| v.as_str()).map(String::from)
    }

    /// One-time capsule import of native taskbar pins. Existing `Pinned` entries keep their order first and
    /// native shortcuts not already present are appended after them. Versioned marker in `extra`; skipped on
    /// later launches, and never marked if the native shortcut folder cannot be read.
    pub fn import_windows_taskbar_pins_once(&mut self) -> bool {
        const MARKER: &str = "CapsulePinsImportV1";
        if self.extra.contains_key(MARKER) {
            return false;
        }
        let Some(shortcuts) = crate::shell::taskbar_ordered_pin_specs().or_else(crate::shell::taskbar_pin_specs) else {
            return false;
        };
        self.pinned = import_pins_first(&self.pinned, &shortcuts);
        self.extra.insert(MARKER.into(), Value::Bool(true));
        true
    }

    /// Mirror the native Windows taskbar pinned shortcuts into the capsule taskbar. Previously imported Windows
    /// pins are replaced with the current set (so stale pins do not linger and new pins appear), while WinOriel-only
    /// pins stay. Duplicates are merged using native shortcut identity (AUMID, normalized target exe and profile).
    #[allow(dead_code)]
    pub fn sync_windows_taskbar_pins(&mut self) -> bool {
        let Some(specs) = crate::shell::taskbar_pin_specs() else { return false };
        let extras: Vec<String> = self.pinned.iter().filter(|p| !crate::shell::is_taskbar_pin_spec(p)).cloned().collect();
        let next = merge_taskbar_pins(&extras, &specs);
        let marker_was = self.extra.remove("TaskbarPinsSynced").is_some();
        let changed = next != self.pinned;
        self.pinned = next;
        changed || marker_was
    }

    pub(crate) fn to_value(&self) -> Value {
        let mut m = self.extra.clone();
        let fields = json!({
            "Pinned": self.pinned,
            "IconSize": self.icon_size,
            "Magnify": self.magnify,
            "HideTaskbar": self.hide_taskbar,
            "MenuBar": self.menu_bar,
            "Genie": self.genie,
            "IconTiles": self.icon_tiles,
            "AutoHide": self.auto_hide,
            "Badges": self.badges,
            "TrayIcons": self.tray_icons,
            "AiUsage": self.ai_usage,
            "ClaudeLimit5h": self.claude_limit_5h,
            "ClaudeUsageOAuth": self.claude_usage_oauth,
            "IconOverrides": self.icon_overrides,
            "Recent": self.recent,
            "ShowRecents": self.show_recents,
            "UpdateCheck": self.update_check,
            "WindowFan": self.window_fan,
            "WinKeySpotlight": self.win_spotlight,
            "SpotlightHotkey": self.spotlight_hotkey,
            "Seasonal": self.seasonal,
            "Snow": self.snow,
            "DownloadsStack": self.downloads_stack,
            "DockBatteries": self.dock_batteries,
            "BatteryPercent": self.battery_percent,
            "SecondaryDocks": self.secondary_docks,
            "DesktopWidgets": self.desktop_widgets,
            "AppSwitcher": self.app_switcher,
            "SwitcherThisScreen": self.switcher_this_screen,
            "SwitcherPerWindow": self.switcher_per_window,
            "AltBacktick": self.alt_backtick,
            "GenieDuration": self.genie_ms,
            "MagnifySpeed": self.magnify_speed,
            "AutoHideDelay": self.hide_delay_ms,
            "AutoHideSpeed": self.hide_speed,
            "ReduceMotion": self.reduce_motion,
            "LiveGlass": self.live_glass,
            "LaunchBounce": self.launch_bounce,
            "BounceUntilOpened": self.attention_repeat,
            "DockTint": self.dock_tint,
            "DockTintColor": self.dock_tint_color,
            "DockTintStrength": self.dock_tint_strength,
            "Language": self.language,
            "InterfaceFont": self.interface_font,
            "LaunchpadStyle": self.launchpad_style,
            "FullscreenReveal": self.fullscreen_reveal,
            "WindowPreview": self.window_preview,
            "WindowDots": self.window_dots,
            "ClickCycles": self.click_cycles,
            "MenuBarFullscreen": self.menu_bar_fullscreen,
        });
        if let Value::Object(f) = fields {
            m.extend(f);
        }
        // written apart: one more key in the json! above overflows the macro's recursion limit
        m.insert("DockGap".into(), json!(self.dock_gap));
        m.insert("DockPosition".into(), json!(self.dock_position));
        m.insert("DockStyle".into(), json!(self.dock_style));
        m.insert("CapsuleScale".into(), json!(self.capsule_scale));
        m.insert("CapsuleGlass".into(), json!(self.capsule_glass));
        m.insert("CapsuleColor".into(), json!(self.capsule_color));
        m.insert("CapsuleOpacity".into(), json!(self.capsule_opacity));
        m.insert("CapsuleTintStrength".into(), json!(self.capsule_tint_strength));
        m.insert("MenuBarSolidWhenMaximized".into(), json!(self.menu_bar_solid));
        Value::Object(m)
    }

    pub fn save(&self) {
        let mut val = self.to_value();
        // the widget window writes its layout on its own: keep what is on disk, not the copy read at start
        if let Some(Value::Object(disk_map)) = read_disk() {
            if let Value::Object(ref mut m) = val {
                for key in ["Widgets", "WidgetItems", "WidgetPosition", "WidgetOffset"] {
                    match disk_map.get(key) {
                        Some(v) => m.insert(key.to_string(), v.clone()),
                        None => m.remove(key),
                    };
                }
            }
        }
        write_config_value(&val);
    }

    /// Save `self` onto the latest on-disk JSON, writing back only keys changed since `baseline` so edits
    /// made to config.json by another writer meanwhile are not overwritten. Returns `(merged_json, hash)`.
    pub(crate) fn save_merged(&self, baseline: &Value) -> Option<(Value, u64)> {
        let merged = merge_for_save(&self.to_value(), baseline, read_disk());
        let hash = write_config_value(&merged)?;
        Some((merged, hash))
    }

}

/// The Alt+Tab "this screen only" switch as it is on disk now (read per Alt+Tab, so it applies at once).
pub fn switcher_this_screen() -> bool {
    read_disk().and_then(|v| v.get("SwitcherThisScreen").and_then(Value::as_bool)).unwrap_or(Config::default().switcher_this_screen)
}

/// The Alt+Tab "one entry per window" switch as it is on disk now (read per Alt+Tab, so it applies at once).
pub fn switcher_per_window() -> bool {
    read_disk().and_then(|v| v.get("SwitcherPerWindow").and_then(Value::as_bool)).unwrap_or(Config::default().switcher_per_window)
}

/// config.json as it is on disk now.
pub fn read_disk() -> Option<Value> {
    std::fs::read_to_string(path()).ok().and_then(|s| serde_json::from_str::<Value>(s.trim_start_matches('\u{feff}')).ok())
}

/// Set one top-level key in config.json, leaving the rest as it is on disk.
pub fn save_key(key: &str, value: Value) {
    let mut disk = read_disk().unwrap_or_else(|| Config::default().to_value());
    if let Value::Object(ref mut m) = disk {
        m.insert(key.into(), value);
    }
    let _ = std::fs::create_dir_all(dir());
    if let Ok(s) = serde_json::to_string_pretty(&disk) {
        write_atomic(&s);
    }
}

type PinKey = (Option<String>, Option<String>, Option<String>, Option<String>); // aumid, exe, profile, special

fn pin_identity(spec: &str) -> PinKey {
    let lower = spec.to_lowercase();
    if spec == APPS_ITEM {
        return (None, None, None, Some("apps".into()));
    }
    const APPS: &str = "shell:AppsFolder\\";
    if lower.starts_with(&APPS.to_lowercase()) {
        let aumid = spec[APPS.len()..].to_lowercase();
        let exe = if aumid == "microsoft.windows.explorer" {
            Some(format!("{}\\explorer.exe", std::env::var("WINDIR").unwrap_or("C:\\Windows".into())).to_lowercase())
        } else {
            crate::shell::link_target(spec).filter(|t| t.to_lowercase().ends_with(".exe")).map(|t| t.to_lowercase())
        };
        return (Some(aumid), exe, None, None);
    }
    if lower.ends_with(".lnk") {
        let (aumid, profile) = crate::shell::shortcut_identity(spec);
        let aumid = aumid.or_else(|| crate::shell::item_aumid(spec));
        let exe = crate::shell::link_target(spec);
        return (aumid.map(|s| s.to_lowercase()), exe.map(|s| s.to_lowercase()), profile.map(|s| s.to_lowercase()), None);
    }
    if std::path::Path::new(spec).is_dir() {
        return (None, None, None, Some(format!("dir:{}", lower)));
    }
    (None, Some(crate::shell::normalize_path(spec).to_lowercase()), None, None)
}

fn same_identity(a: &PinKey, b: &PinKey) -> bool {
    let eq = |x: &Option<String>, y: &Option<String>| x.as_deref().zip(y.as_deref()).is_some_and(|(a, b)| a.eq_ignore_ascii_case(b));
    if eq(&a.3, &b.3) && a.3.is_some() {
        return true;
    }
    if eq(&a.0, &b.0) && a.0.is_some() {
        return true;
    }
    if eq(&a.1, &b.1) && a.1.is_some() {
        return match (&a.2, &b.2) {
            (Some(x), Some(y)) => x.eq_ignore_ascii_case(y),
            (None, None) => true,
            _ => false,
        };
    }
    false
}

fn merge_taskbar_pins(pinned: &[String], shortcuts: &[String]) -> Vec<String> {
    merge_taskbar_pins_with(pinned, shortcuts, pin_identity)
}

/// Whether two launch specs refer to the same pinned app (AUMID, normalized exe/profile or special entry).
pub fn pin_eq(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b) || same_identity(&pin_identity(a), &pin_identity(b))
}

/// One-time import merge: existing pins stay in their exact order first; native shortcuts not already
/// present by identity are appended in native order, with duplicate identities removed.
fn import_pins_first(pinned: &[String], shortcuts: &[String]) -> Vec<String> {
    import_pins_first_with(pinned, shortcuts, pin_identity)
}

fn import_pins_first_with(pinned: &[String], shortcuts: &[String], ident: impl Fn(&str) -> PinKey) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut seen: Vec<PinKey> = Vec::new();
    for s in pinned.iter().chain(shortcuts.iter()) {
        let k = ident(s);
        if seen.iter().any(|x| same_identity(x, &k)) {
            continue;
        }
        seen.push(k);
        out.push(s.clone());
    }
    out
}

/// Runtime capsule mirror: the native taskbar shortcuts in their display order, using a matching existing user
/// pin spec when its app identity matches (so Explorer keeps its AppsFolder identity and running-window match).
/// Never writes back to the config. Legacy mirror, kept for reference after moving capsule to Config.Pinned.
#[allow(dead_code)]
pub fn mirror_taskbar_pins(pinned: &[String], shortcuts: &[String]) -> Vec<String> {
    mirror_taskbar_pins_with(pinned, shortcuts, pin_identity)
}

fn mirror_taskbar_pins_with(pinned: &[String], shortcuts: &[String], ident: impl Fn(&str) -> PinKey) -> Vec<String> {
    let keys: Vec<_> = pinned.iter().map(|p| ident(p)).collect();
    let mut out = Vec::new();
    for s in shortcuts {
        let sk = ident(s);
        let spec = pinned
            .iter()
            .enumerate()
            .find(|(i, _)| same_identity(&sk, &keys[*i]))
            .map(|(_, p)| p.clone())
            .unwrap_or_else(|| s.clone());
        if !out.iter().any(|p: &String| p.eq_ignore_ascii_case(&spec)) {
            out.push(spec);
        }
    }
    out
}

fn merge_taskbar_pins_with(pinned: &[String], shortcuts: &[String], ident: impl Fn(&str) -> PinKey) -> Vec<String> {
    let keys: Vec<_> = pinned.iter().map(|p| ident(p)).collect();
    let shortcut_keys: Vec<_> = shortcuts.iter().map(|s| ident(s)).collect();
    let mut used = vec![false; pinned.len()];
    let mut out = Vec::new();
    for (si, s) in shortcuts.iter().enumerate() {
        let sk = &shortcut_keys[si];
        if let Some(i) = pinned.iter().enumerate().position(|(i, _)| same_identity(sk, &keys[i])) {
            used[i] = true;
            if !out.iter().any(|p: &String| p.eq_ignore_ascii_case(&pinned[i])) {
                out.push(pinned[i].clone());
            }
        } else if !out.iter().any(|p| p.eq_ignore_ascii_case(s)) {
            out.push(s.clone());
        }
    }
    for (i, p) in pinned.iter().enumerate() {
        if !used[i] && !out.iter().any(|x| x.eq_ignore_ascii_case(p)) {
            out.push(p.clone());
        }
    }
    let mut dedup: Vec<String> = Vec::new();
    let mut seen: Vec<PinKey> = Vec::new();
    for p in out {
        let k = ident(&p);
        if seen.iter().any(|x| same_identity(x, &k)) {
            continue;
        }
        seen.push(k);
        dedup.push(p);
    }
    dedup
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spotlight_hotkey_and_alt_backtick_round_trip() {
        // a config from before these settings keeps Alt+Space and Alt+` on, as they were or as the feature's default
        let old = Config::from_value(Some(json!({ "AppsInDock": true }))).unwrap();
        assert!(old.spotlight_hotkey && old.alt_backtick);
        let saved = old.to_value();
        assert_eq!(saved["SpotlightHotkey"], Value::Bool(true));
        assert_eq!(saved["AltBacktick"], Value::Bool(true));

        let off = Config::from_value(Some(json!({ "SpotlightHotkey": false, "AltBacktick": false, "AppsInDock": true }))).unwrap();
        assert!(!off.spotlight_hotkey && !off.alt_backtick);
        let again = Config::from_value(Some(off.to_value())).unwrap();
        assert!(!again.spotlight_hotkey && !again.alt_backtick);
    }

    #[test]
    fn window_and_fullscreen_settings_default_off_and_round_trip() {
        // a config written before these existed (every 0.8.0 one) gets the defaults, which keep the dock as it was,
        // and keeps everything else
        let old = Config::from_value(Some(json!({ "AutoHide": true, "IconSize": 48.0, "AppsInDock": true }))).unwrap();
        assert!(!old.fullscreen_reveal && !old.window_dots && !old.click_cycles && !old.menu_bar_fullscreen);
        assert_eq!(old.window_preview, "fan");
        assert!(old.auto_hide);
        assert_eq!(old.icon_size, 48.0);
        let saved = old.to_value();
        assert_eq!(saved["FullscreenReveal"], Value::Bool(false));
        assert_eq!(saved["WindowDots"], Value::Bool(false));
        assert_eq!(saved["ClickCycles"], Value::Bool(false));
        assert_eq!(saved["MenuBarFullscreen"], Value::Bool(false));
        assert_eq!(saved["WindowPreview"], Value::String("fan".into()));

        // each one turned on survives a save and a load
        let set = Config::from_value(Some(json!({
            "FullscreenReveal": true, "WindowPreview": "picker", "WindowDots": true, "ClickCycles": true,
            "MenuBarFullscreen": true, "AppsInDock": true,
        }))).unwrap();
        assert!(set.fullscreen_reveal && set.window_dots && set.click_cycles && set.menu_bar_fullscreen);
        assert_eq!(set.window_preview, "picker");
        let again = Config::from_value(Some(set.to_value())).unwrap();
        assert!(again.fullscreen_reveal && again.window_dots && again.click_cycles && again.menu_bar_fullscreen);
        assert_eq!(again.window_preview, "picker");
        // a value this build does not know falls back to the default instead of breaking the hover
        let odd = Config::from_value(Some(json!({ "WindowPreview": "grid", "AppsInDock": true }))).unwrap();
        assert_eq!(odd.window_preview, "fan");
    }

    #[test]
    fn tests_never_write_the_real_config() {
        let real = format!("{}\\WinOriel", std::env::var("APPDATA").unwrap_or_default()).to_ascii_lowercase();
        assert!(!dir().to_ascii_lowercase().starts_with(&real));
        assert!(path().starts_with(&dir()));
    }

    #[test]
    fn interface_font_round_trips() {
        let mut cfg = Config::default();
        assert_eq!(cfg.interface_font, "auto");
        cfg.interface_font = "测试字体".into();
        assert_eq!(Config::from_value(Some(cfg.to_value())).unwrap().interface_font, "测试字体");
    }

    #[test]
    fn language_choices_round_trip() {
        for &(code, _) in crate::i18n::LANGUAGES {
            let mut cfg = Config::default();
            cfg.language = code.into();
            assert_eq!(Config::from_value(Some(cfg.to_value())).unwrap().language, code);
        }
    }

    #[test]
    fn secondary_docks_default_true_and_round_trip() {
        let default = Config::default();
        assert!(default.secondary_docks);
        assert_eq!(default.to_value()["SecondaryDocks"], Value::Bool(true));

        let parsed = Config::from_value(Some(json!({ "SecondaryDocks": false, "AppsInDock": true }))).unwrap();
        assert!(!parsed.secondary_docks);
        let legacy = Config::from_value(Some(json!({ "MenuBar": true, "AppsInDock": true }))).unwrap();
        assert!(legacy.secondary_docks);
        assert_eq!(Config::from_value(Some(json!({ "SecondaryDocks": "false", "AppsInDock": true }))).unwrap().secondary_docks, true);
        let legacy_saved = legacy.to_value();
        assert_eq!(legacy_saved["SecondaryDocks"], Value::Bool(true));
    }

    #[test]
    fn menu_bar_solid_is_off_by_default_and_saved_under_its_name() {
        assert!(!Config::default().menu_bar_solid);
        let on = Config::from_value(Some(json!({ "MenuBarSolidWhenMaximized": true, "AppsInDock": true }))).unwrap();
        assert!(on.menu_bar_solid);
        assert_eq!(on.to_value()["MenuBarSolidWhenMaximized"], Value::Bool(true));
    }

    #[test]
    fn dock_position_round_trips_and_unknown_falls_back() {
        assert_eq!(Config::default().dock_position, "bottom");
        assert_eq!(DockEdge::parse("bottom").as_str(), "bottom");
        assert_eq!(Config::default().to_value()["DockPosition"], Value::String("bottom".into()));
        for pos in ["left", "bottom", "right"] {
            let parsed = Config::from_value(Some(json!({ "DockPosition": pos, "AppsInDock": true }))).unwrap();
            assert_eq!(parsed.dock_position, pos);
            let again = Config::from_value(Some(parsed.to_value())).unwrap();
            assert_eq!(again.dock_position, pos);
        }
        let odd = Config::from_value(Some(json!({ "DockPosition": "top", "AppsInDock": true }))).unwrap();
        assert_eq!(odd.dock_position, "bottom");
        let legacy = Config::from_value(Some(json!({ "IconSize": 40.0, "AppsInDock": true }))).unwrap();
        assert_eq!(legacy.dock_position, "bottom");
        assert_eq!(legacy.icon_size, 40.0);
    }

    #[test]
    fn windows_taskbar_pins_merge_in_order_without_duplicates() {
        let pinned = vec!["winoriel:apps".to_string(), r"shell:AppsFolder\Chrome".to_string(), r"C:\Tools\notes.exe".to_string()];
        let shortcuts = vec![r"C:\Pins\Chrome.lnk".to_string(), r"C:\Pins\Obsidian.lnk".to_string(), r"C:\Pins\QQ.lnk".to_string()];
        let ident = |s: &str| -> PinKey {
            let l = s.to_lowercase();
            if l == "winoriel:apps" { return (None, None, None, Some("apps".into())); }
            if l.ends_with(".lnk") {
                let stem = l.rsplit(['\\', '/']).next().unwrap().trim_end_matches(".lnk").to_string();
                return (Some(stem.clone()), Some(format!("{stem}.exe")), None, None);
            }
            if l.starts_with("shell:appsfolder\\") { return (Some(l["shell:appsfolder\\".len()..].to_string()), None, None, None); }
            (None, Some(l), None, None)
        };
        let out = merge_taskbar_pins_with(&pinned, &shortcuts, ident);
        assert_eq!(out, vec![
            r"shell:AppsFolder\Chrome".to_string(),
            r"C:\Pins\Obsidian.lnk".to_string(),
            r"C:\Pins\QQ.lnk".to_string(),
            "winoriel:apps".to_string(),
            r"C:\Tools\notes.exe".to_string(),
        ]);
    }

    #[test]
    fn capsule_import_keeps_existing_order_and_appends_native() {
        let pinned = vec!["winoriel:apps".to_string(), r"C:\Pins\Chrome.lnk".to_string(), r"shell:AppsFolder\QQ".to_string()];
        let shortcuts = vec![
            r"C:\Pins\Chrome.lnk".to_string(),
            r"C:\Pins\File Explorer.lnk".to_string(),
            r"C:\Pins\QQ.lnk".to_string(),
            r"C:\Pins\Notion.lnk".to_string(),
        ];
        let ident = |s: &str| -> PinKey {
            let l = s.to_lowercase();
            if l == "winoriel:apps" { return (None, None, None, Some("apps".into())); }
            if l.ends_with("file explorer.lnk") { return (Some("explorer".into()), None, None, None); }
            if l.ends_with("chrome.lnk") || l == "shell:appsfolder\\chrome" { return (Some("chrome".into()), None, None, None); }
            if l.ends_with("qq.lnk") || l == "shell:appsfolder\\qq" { return (Some("qq".into()), None, None, None); }
            (None, Some(l), None, None)
        };
        let out = import_pins_first_with(&pinned, &shortcuts, ident);
        assert_eq!(out, vec![
            "winoriel:apps".to_string(),
            r"C:\Pins\Chrome.lnk".to_string(),
            r"shell:AppsFolder\QQ".to_string(),
            r"C:\Pins\File Explorer.lnk".to_string(),
            r"C:\Pins\Notion.lnk".to_string(),
        ]);
        let again = import_pins_first_with(&out, &shortcuts, ident);
        assert_eq!(again, out, "re-importing never duplicates pins");
    }

    #[test]
    fn runtime_mirror_follows_native_order_and_reuses_matching_specs() {
        let pinned = vec![
            "winoriel:apps".to_string(),
            r"shell:AppsFolder\Explorer".to_string(),
            r"C:\Pins\Chrome.lnk".to_string(),
            r"C:\Pins\Missing.lnk".to_string(),
        ];
        let shortcuts = vec![r"C:\Pins\Chrome.lnk".to_string(), r"C:\Pins\File Explorer.lnk".to_string()];
        let ident = |s: &str| -> PinKey {
            let l = s.to_lowercase();
            if l == "winoriel:apps" { return (None, None, None, Some("apps".into())); }
            if l == r"shell:appsfolder\explorer" || l.ends_with("file explorer.lnk") {
                return (Some("explorer".into()), None, None, None);
            }
            if l.ends_with("chrome.lnk") { return (Some("chrome".into()), None, None, None); }
            (None, Some(l), None, None)
        };
        assert_eq!(
            mirror_taskbar_pins_with(&pinned, &shortcuts, ident),
            vec![r"C:\Pins\Chrome.lnk".to_string(), r"shell:AppsFolder\Explorer".to_string()]
        );
    }

    #[test]
    fn dock_style_is_always_capsule_and_unknown_keys_survive() {
        assert_eq!(Config::default().dock_style, "capsule");
        assert_eq!(Config::default().to_value()["DockStyle"], Value::String("capsule".into()));
        for style in ["capsule", "classic", "grid"] {
            let parsed = Config::from_value(Some(json!({ "DockStyle": style, "AppsInDock": true }))).unwrap();
            assert_eq!(parsed.dock_style, "capsule");
            let again = Config::from_value(Some(parsed.to_value())).unwrap();
            assert_eq!(again.dock_style, "capsule");
        }
        let unknown = Config::from_value(Some(json!({ "DockStyle": "classic", "FutureSetting": 7, "AppsInDock": true }))).unwrap();
        let saved = unknown.to_value();
        assert_eq!(saved["DockStyle"], Value::String("capsule".into()));
        assert_eq!(saved["FutureSetting"], json!(7));
    }

    #[test]
    fn capsule_plate_style_defaults_clamps_and_round_trips() {
        let d = Config::default();
        assert!(!d.capsule_glass);
        assert_eq!(d.capsule_color, "#090A0C");
        assert!((d.capsule_opacity - 0.91).abs() < 1e-9);
        let c = Config::from_value(Some(json!({
            "CapsuleGlass": true, "CapsuleColor": "#12AB34", "CapsuleOpacity": 4.0,
            "CapsuleTintStrength": -2.0, "FutureKey": "keep", "AppsInDock": true,
        }))).unwrap();
        assert!(c.capsule_glass);
        assert_eq!(c.capsule_color, "#12AB34");
        assert_eq!(c.capsule_opacity, CAPSULE_OPACITY.1);
        assert_eq!(c.capsule_tint_strength, 0.0);
        let saved = c.to_value();
        assert_eq!(saved["CapsuleGlass"], json!(true));
        assert_eq!(saved["CapsuleColor"], json!("#12AB34"));
        assert_eq!(saved["FutureKey"], json!("keep"));
        let bad = Config::from_value(Some(json!({ "CapsuleColor": "not-a-color", "AppsInDock": true }))).unwrap();
        assert_eq!(bad.capsule_color, "#090A0C");
    }

    #[test]
    fn capsule_scale_defaults_clamps_and_round_trips() {
        assert_eq!(Config::default().capsule_scale, 1.0);
        let legacy = Config::from_value(Some(json!({ "AppsInDock": true }))).unwrap();
        assert_eq!(legacy.capsule_scale, 1.0);
        let big = Config::from_value(Some(json!({ "AppsInDock": true, "CapsuleScale": 1.25, "FutureKey": "keep" }))).unwrap();
        assert_eq!(big.capsule_scale, 1.25);
        let again = Config::from_value(Some(big.to_value())).unwrap();
        assert_eq!(again.capsule_scale, 1.25);
        assert_eq!(again.to_value()["FutureKey"], json!("keep"));
        for raw in [-3.0, 0.0, 99.0, 0.6] {
            let c = Config::from_value(Some(json!({ "AppsInDock": true, "CapsuleScale": raw }))).unwrap();
            assert!(c.capsule_scale >= CAPSULE_SCALE.0 && c.capsule_scale <= CAPSULE_SCALE.1);
        }
    }

    #[test]
    fn merge_for_save_keeps_external_edits_and_parse_is_pure() {
        let base = json!({ "Magnify": 1.7, "DockGap": 6.0, "KeepMe": "old" });
        let cur = json!({ "Magnify": 2.0, "DockGap": 6.0, "KeepMe": "old", "IconSize": 48.0 });
        let disk = json!({ "Magnify": 1.7, "DockGap": 11.0, "KeepMe": "edited-outside", "ExternalOnly": true });
        let merged = merge_for_save(&cur, &base, Some(disk));
        assert_eq!(merged["Magnify"], json!(2.0), "local change wins for the key we changed");
        assert_eq!(merged["DockGap"], json!(11.0), "external change to untouched key is kept");
        assert_eq!(merged["KeepMe"], json!("edited-outside"), "external edit to untouched key is kept");
        assert_eq!(merged["ExternalOnly"], json!(true), "unknown external key survives");
        assert_eq!(merged["IconSize"], json!(48.0));

        // Local deletion of a key present in baseline removes it from disk copy too.
        let base2 = json!({ "RemoveMe": true, "Same": 1 });
        let cur2 = json!({ "Same": 1 });
        let disk2 = json!({ "RemoveMe": true, "Same": 1 });
        assert!(merge_for_save(&cur2, &base2, Some(disk2)).get("RemoveMe").is_none());

        // Pure parser: valid BOM JSON with missing marker reports need_marker without touching disk.
        let raw = "\u{feff}{ \"Magnify\": 2.2, \"FutureKey\": 9 }";
        let (c, need_marker) = parse_raw_config(raw).unwrap();
        assert!(need_marker);
        assert_eq!(c.magnify, 2.2);
        assert_eq!(c.extra.get("AppsInDock"), Some(&Value::Bool(true)));
        assert_eq!(c.extra.get("FutureKey"), Some(&json!(9)));
        assert!(parse_raw_config("{ not valid json").is_none());
    }

    #[test]
    fn settings_changes_survive_full_json_save_and_reload() {
        use crate::fly_settings::{apply, Key};
        const KEYS: &[Key] = &[
            Key::IconSize, Key::CapsuleScale, Key::Magnify, Key::AutoHide, Key::Recents, Key::WindowFan, Key::Downloads,
            Key::Batteries, Key::Tiles, Key::Badges, Key::HideTaskbar, Key::MenuBar, Key::Widgets, Key::Switcher,
            Key::ThisScreen, Key::PerWindow, Key::AltBacktick, Key::WinSpotlight, Key::SpotlightHotkey, Key::BatteryPct,
            Key::AiUsage, Key::ClaudeOAuth, Key::TrayIcons, Key::SecondaryDocks, Key::Genie, Key::GenieMs, Key::MagnifySpeed,
            Key::HideDelay, Key::HideSpeed, Key::ReduceMotion, Key::Language, Key::InterfaceFont, Key::LaunchpadStyle,
            Key::Seasonal, Key::Snow, Key::LaunchBounce, Key::BounceUntilOpened, Key::DockTint,
            Key::DockTintColor, Key::DockTintStrength, Key::DockGap, Key::DockPosition, Key::MenuBarSolid,
            Key::CapsuleGlass, Key::CapsuleColor, Key::CapsuleOpacity, Key::CapsuleTintStrength,
            Key::FullscreenReveal, Key::WindowPreview, Key::WindowDots, Key::ClickCycles, Key::MenuBarFullscreen,
        ];
        for &k in KEYS {
            let mut c = Config::default();
            c.extra.insert("AppsInDock".into(), json!(true));
            let before = c.to_value();
            // Try candidate inputs until the config value actually changes (switches toggle, sliders move).
            for v in [1.0, 0.0, 0.7, 1.25, 0.55, 2.5, 80.0, 17.0, 3.0, 2.0] {
                apply(&mut c, k, v);
                if c.to_value() != before {
                    break;
                }
            }
            assert_ne!(c.to_value(), before, "test could not change {k:?}");
            let saved = c.to_value();
            let loaded = Config::from_value(Some(saved.clone())).unwrap();
            assert_eq!(loaded.to_value(), saved, "{k:?} did not survive Config JSON round-trip");
        }
    }

    #[test]
    fn cross_axis_grows_inward() {
        assert_eq!(DockEdge::Left.cross_sign(), 1.0);
        assert_eq!(DockEdge::Right.cross_sign(), -1.0);
        assert_eq!(DockEdge::Bottom.cross_sign(), -1.0);
        assert!(DockEdge::Left.vertical() && DockEdge::Right.vertical() && !DockEdge::Bottom.vertical());
        assert_eq!(along_centers(&[40.0, 40.0], 8.0), vec![20.0, 68.0]);
        // a bigger icon stays on the screen edge and extends inward
        let left_small = icon_cross(DockEdge::Left, 6.0, 8.0, 40.0, 0.0);
        let left_big = icon_cross(DockEdge::Left, 6.0, 8.0, 70.0, 0.0);
        assert_eq!(left_small, left_big);
        assert!(left_big + 70.0 > left_small + 40.0);
        let right_small = icon_cross(DockEdge::Right, 200.0, 8.0, 40.0, 0.0);
        let right_big = icon_cross(DockEdge::Right, 200.0, 8.0, 70.0, 0.0);
        assert!(right_big < right_small);
        assert!((right_big + 70.0 - (200.0 - 8.0)).abs() < 0.01);
        let bottom_small = icon_cross(DockEdge::Bottom, 800.0, 8.0, 40.0, 0.0);
        let bottom_big = icon_cross(DockEdge::Bottom, 800.0, 8.0, 70.0, 0.0);
        assert!(bottom_big < bottom_small);
    }

    #[test]
    fn live_glass_default_on_and_takes_the_guessed_name() {
        assert!(Config::default().live_glass);
        let off = Config::from_value(Some(json!({ "LiveGlass": false, "AppsInDock": true }))).unwrap();
        assert!(!off.live_glass);
        // #12 wrote "DockLiquidGlass": it now works, and is saved back under the real name
        let guessed = Config::from_value(Some(json!({ "DockLiquidGlass": false, "AppsInDock": true }))).unwrap();
        assert!(!guessed.live_glass);
        let saved = guessed.to_value();
        assert_eq!(saved["LiveGlass"], Value::Bool(false));
        assert!(saved.get("DockLiquidGlass").is_none());
        let both = Config::from_value(Some(json!({ "DockLiquidGlass": false, "LiveGlass": true, "AppsInDock": true }))).unwrap();
        assert!(both.live_glass);
    }
}
