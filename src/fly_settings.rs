//! WinOriel Settings: every setting in one floating window, applied as it changes.
//!
//! The window keeps its own copy of the config for drawing and sends each change to the app as
//! `Ev::Settings`; the app writes it into the dock's config (the one that gets saved) and redoes what
//! depends on it. Menu bar, desktop widgets, the Alt+Tab switcher and the Claude login option are set up at
//! start, so changing them lights up "Restart WinOriel". Close / minimize / full screen are Windows caption
//! buttons; the title row drags the window.

use crate::config::{self, Config};
use crate::flyout::{white, Cmd, Content, Ui, ACCENT};
use crate::i18n::{t, LANGUAGES};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{AppendMenuW, CreatePopupMenu, DestroyMenu, SetMenuInfo, TrackPopupMenu, MENUINFO, MIM_MAXHEIGHT, TPM_BOTTOMALIGN, MF_CHECKED, MF_STRING, TPM_NONOTIFY, TPM_RETURNCMD};
use crate::{push, Ev};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    IconSize,
    CapsuleScale,
    CapsuleGlass,
    CapsuleColor,
    CapsuleOpacity,
    CapsuleTintStrength,
    Magnify,
    AutoHide,
    Recents,
    WindowFan,
    Downloads,
    Batteries,
    Tiles,
    Badges,
    HideTaskbar,
    MenuBar,
    Widgets,
    Switcher,
    ThisScreen,
    PerWindow,
    WinSpotlight,
    /// Alt+Space opens Spotlight (main.rs registers the hotkey)
    SpotlightHotkey,
    BatteryPct,
    SecondaryDocks,
    AiUsage,
    ClaudeOAuth,
    TrayIcons,
    Genie,
    GenieMs,
    MagnifySpeed,
    HideDelay,
    HideSpeed,
    ReduceMotion,
    LaunchBounce,
    BounceUntilOpened,
    /// index into config::TINTS
    DockTint,
    /// index into config::TINT_COLORS
    DockTintColor,
    DockTintStrength,
    /// the gap between the dock and the screen edge it sits on, in DIPs
    DockGap,
    /// 0 left, 1 bottom, 2 right
    DockPosition,
    /// 0 auto, 1 English, 2 Indonesian, 3 Simplified Chinese
    Language,
    InterfaceFont,
    /// 0 the Apps window, 1 the classic full-screen Launchpad
    LaunchpadStyle,
    /// 0 auto (December), 1 on, 2 off
    Seasonal,
    Snow,
    /// the menu bar goes solid while a maximized window is under it
    MenuBarSolid,
    FullscreenReveal,
    /// 0 the fan of cards, 1 the picker (live previews)
    WindowPreview,
    WindowDots,
    ClickCycles,
    MenuBarFullscreen,
    /// Alt+` cycles through an app's windows while the switcher is on
    AltBacktick,
    /// Run-key login item; stored in the registry, not in Config
    OpenAtLogin,
}

pub enum Change {
    /// a switch (value 0/1), a slider value or a choice; `done` is false while a slider is still being dragged
    Set(Key, f64, bool),
    ResetAnimations,
    /// every setting in this window back to its default (pinned apps, icons and widget layout stay)
    ResetAll,
    Restart,
    OpenConfig,
    Open,
    /// the Edit Widgets window, with this tile picked (usize::MAX: none)
    EditWidgets(usize),
}

const STYLES: [&str; 2] = ["apps", "classic"];
const STYLE_NAMES: [&str; 2] = ["Apps window", "Full screen"];
const SEASONS: [&str; 3] = ["auto", "on", "off"];
const SEASON_NAMES: [&str; 3] = ["December", "On", "Off"];
const PREVIEWS: [&str; 2] = ["fan", "picker"];
const PREVIEW_NAMES: [&str; 2] = ["Fan", "Previews"];
const POS_NAMES: [&str; 3] = ["Left", "Bottom", "Right"];
/// the choice rows, in the order their option ids are numbered (ID_CHOICE + 10 * row + option)
const CHOICES: [Key; 6] = [Key::LaunchpadStyle, Key::Seasonal, Key::DockTint, Key::DockTintColor, Key::WindowPreview, Key::CapsuleColor];
/// Preset colour swatches for capsule plates (plus the Custom… picker at index TINT_CUSTOM).
const CAPSULE_SWATCHES: [&str; 5] = ["#090A0C", "#2B2D31", "#142B45", "#2A1F3D", "#F5F3EE"];

struct StylePreset {
    name: &'static str,
    glass: bool,
    color: &'static str,
    /// Solid opacity when `glass` is false, glass tint strength when true.
    value: f64,
}
const STYLE_PRESETS: [StylePreset; 7] = [
    StylePreset { name: "Classic Black", glass: false, color: "#090A0C", value: 0.91 },
    StylePreset { name: "Graphite", glass: false, color: "#2B2D31", value: 0.95 },
    StylePreset { name: "Deep Blue", glass: false, color: "#142B45", value: 0.90 },
    StylePreset { name: "Night Purple", glass: false, color: "#2A1F3D", value: 0.90 },
    StylePreset { name: "Clear Glass", glass: true, color: "#FFFFFF", value: 0.10 },
    StylePreset { name: "Cream Frost", glass: true, color: "#F7F5F0", value: 0.65 },
    StylePreset { name: "Mist Glass", glass: true, color: "#E8ECF2", value: 0.32 },
];
/// Tint colour option that opens the Windows colour picker (any colour)
const TINT_CUSTOM: usize = 5;
/// A picked colour travels as a value: CUSTOM_RGB + 0xRRGGBB
const CUSTOM_RGB: f64 = 1000.0;

/// Write a change into a config. Returns false if nothing changed.
pub fn apply(c: &mut Config, k: Key, v: f64) -> bool {
    let on = v >= 0.5;
    let before = (c.icon_size, c.capsule_scale, c.magnify, c.genie_ms, c.magnify_speed, c.hide_delay_ms, c.hide_speed, c.dock_gap);
    let flag = match k {
        Key::IconSize => {
            c.icon_size = v.round().clamp(config::ICON_SIZE.0, config::ICON_SIZE.1);
            None
        }
        Key::CapsuleScale => {
            c.capsule_scale = ((v * 20.0).round() / 20.0).clamp(config::CAPSULE_SCALE.0, config::CAPSULE_SCALE.1);
            None
        }
        Key::Magnify => {
            c.magnify = ((v * 20.0).round() / 20.0).clamp(config::MAGNIFY.0, config::MAGNIFY.1);
            None
        }
        Key::GenieMs => {
            c.genie_ms = ((v / 10.0).round() * 10.0).clamp(config::GENIE_MS.0, config::GENIE_MS.1);
            None
        }
        Key::MagnifySpeed => {
            c.magnify_speed = ((v * 20.0).round() / 20.0).clamp(config::SPEED.0, config::SPEED.1);
            None
        }
        Key::HideDelay => {
            c.hide_delay_ms = ((v / 10.0).round() * 10.0).clamp(config::HIDE_DELAY_MS.0, config::HIDE_DELAY_MS.1);
            None
        }
        Key::HideSpeed => {
            c.hide_speed = ((v * 20.0).round() / 20.0).clamp(config::SPEED.0, config::SPEED.1);
            None
        }
        Key::InterfaceFont => {
            let fonts = crate::gfx::interface_fonts();
            let face = &fonts[(v.round() as usize).min(fonts.len() - 1)];
            let changed = &c.interface_font != face;
            c.interface_font.clone_from(face);
            return changed;
        }
        Key::Language => {
            let l = LANGUAGES[(v.round() as usize).min(LANGUAGES.len() - 1)].0;
            let changed = c.language != l;
            c.language = l.into();
            return changed;
        }
        Key::LaunchpadStyle => {
            let l = STYLES[(v.round() as usize).min(STYLES.len() - 1)];
            let changed = c.launchpad_style != l;
            c.launchpad_style = l.into();
            return changed;
        }
        Key::Seasonal => {
            let s = SEASONS[(v.round() as usize).min(SEASONS.len() - 1)];
            let changed = c.seasonal != s;
            c.seasonal = s.into();
            return changed;
        }
        Key::WindowPreview => {
            let p = PREVIEWS[(v.round() as usize).min(PREVIEWS.len() - 1)];
            let changed = c.window_preview != p;
            c.window_preview = p.into();
            return changed;
        }
        Key::DockPosition => {
            let p = config::POSITIONS[(v.round() as usize).min(config::POSITIONS.len() - 1)];
            let changed = c.dock_position != p;
            c.dock_position = p.into();
            return changed;
        }
        Key::FullscreenReveal => Some(&mut c.fullscreen_reveal),
        Key::WindowDots => Some(&mut c.window_dots),
        Key::ClickCycles => Some(&mut c.click_cycles),
        Key::MenuBarFullscreen => Some(&mut c.menu_bar_fullscreen),
        Key::DockTint => {
            let s = config::TINTS[(v.round() as usize).min(config::TINTS.len() - 1)];
            let changed = c.dock_tint != s;
            c.dock_tint = s.into();
            return changed;
        }
        Key::DockTintColor => {
            let s = if v >= CUSTOM_RGB {
                format!("#{:06X}", (v - CUSTOM_RGB).round() as u32 & 0xFF_FFFF)
            } else if (v.round() as usize) < config::TINT_COLORS.len() {
                config::TINT_COLORS[v.round() as usize].0.to_string()
            } else {
                return false; // "Custom…" itself: the picker sends the colour
            };
            let changed = c.dock_tint_color != s || c.dock_tint != "color";
            c.dock_tint_color = s;
            c.dock_tint = "color".into(); // picking a colour is asking for it
            return changed;
        }
        Key::DockGap => {
            c.dock_gap = v.round().clamp(config::DOCK_GAP.0, config::DOCK_GAP.1);
            None
        }
        Key::DockTintStrength => {
            let s = ((v * 20.0).round() / 20.0).clamp(0.0, 1.0);
            let changed = c.dock_tint_strength != s;
            c.dock_tint_strength = s;
            return changed;
        }
        Key::Snow => Some(&mut c.snow),
        Key::AutoHide => Some(&mut c.auto_hide),
        Key::Recents => Some(&mut c.show_recents),
        Key::WindowFan => Some(&mut c.window_fan),
        Key::Downloads => Some(&mut c.downloads_stack),
        Key::Batteries => Some(&mut c.dock_batteries),
        Key::Tiles => Some(&mut c.icon_tiles),
        Key::Badges => Some(&mut c.badges),
        Key::HideTaskbar => Some(&mut c.hide_taskbar),
        Key::MenuBar => Some(&mut c.menu_bar),
        Key::Widgets => Some(&mut c.desktop_widgets),
        Key::Switcher => Some(&mut c.app_switcher),
        Key::ThisScreen => Some(&mut c.switcher_this_screen),
        Key::PerWindow => Some(&mut c.switcher_per_window),
        Key::AltBacktick => Some(&mut c.alt_backtick),
        Key::WinSpotlight => Some(&mut c.win_spotlight),
        Key::SpotlightHotkey => Some(&mut c.spotlight_hotkey),
        Key::BatteryPct => Some(&mut c.battery_percent),
        Key::SecondaryDocks => Some(&mut c.secondary_docks),
        Key::AiUsage => Some(&mut c.ai_usage),
        Key::ClaudeOAuth => Some(&mut c.claude_usage_oauth),
        Key::TrayIcons => Some(&mut c.tray_icons),
        Key::MenuBarSolid => Some(&mut c.menu_bar_solid),
        Key::Genie => Some(&mut c.genie),
        Key::ReduceMotion => Some(&mut c.reduce_motion),
        Key::CapsuleGlass => Some(&mut c.capsule_glass),
        Key::CapsuleOpacity => {
            let s = ((v * 20.0).round() / 20.0).clamp(config::CAPSULE_OPACITY.0, config::CAPSULE_OPACITY.1);
            let changed = (c.capsule_opacity - s).abs() > 1e-9;
            c.capsule_opacity = s;
            return changed;
        }
        Key::CapsuleTintStrength => {
            let s = ((v * 20.0).round() / 20.0).clamp(0.0, 1.0);
            let changed = (c.capsule_tint_strength - s).abs() > 1e-9;
            c.capsule_tint_strength = s;
            return changed;
        }
        Key::CapsuleColor => {
            let s = if v > CUSTOM_RGB {
                format!("#{:06X}", (v - CUSTOM_RGB).round() as u32 & 0xFF_FFFF)
            } else if (v.round() as usize) < CAPSULE_SWATCHES.len() {
                CAPSULE_SWATCHES[v.round() as usize].to_string()
            } else {
                return false; // Custom… opens the colour picker
            };
            let changed = !c.capsule_color.eq_ignore_ascii_case(&s);
            c.capsule_color = s;
            return changed;
        }        Key::LaunchBounce => Some(&mut c.launch_bounce),
        Key::BounceUntilOpened => Some(&mut c.attention_repeat),
        // Stored in HKCU Run, handled in Settings::set; never written into config.json.
        Key::OpenAtLogin => None,
    };
    match flag {
        Some(f) => {
            let changed = *f != on;
            *f = on;
            changed
        }
        None => before != (c.icon_size, c.capsule_scale, c.magnify, c.genie_ms, c.magnify_speed, c.hide_delay_ms, c.hide_speed, c.dock_gap),
    }
}

pub fn reset_animations(c: &mut Config) {
    let d = Config::default();
    c.genie_ms = d.genie_ms;
    c.magnify_speed = d.magnify_speed;
    c.hide_delay_ms = d.hide_delay_ms;
    c.hide_speed = d.hide_speed;
    c.reduce_motion = d.reduce_motion;
    c.launch_bounce = d.launch_bounce;
    c.attention_repeat = d.attention_repeat;
}

/// The settings in this window whose value differs from the default, with the default value.
pub fn defaults_differing(c: &Config) -> Vec<(Key, f64)> {
    let d = Config::default();
    ALL.iter().filter_map(|&k| {
        let v = value_of(&d, k);
        (value_of(c, k) != v).then_some((k, v))
    }).collect()
}

/// Set up once at start: a change only takes effect after a restart.
fn needs_restart(k: Key) -> bool {
    matches!(k, Key::MenuBar | Key::Widgets | Key::Switcher | Key::ClaudeOAuth)
}

/// The restart-only settings, in the order `Settings::started` keeps them.
fn restart_state(c: &Config) -> [bool; 4] {
    [c.menu_bar, c.desktop_widgets, c.app_switcher, c.claude_usage_oauth]
}

enum Row {
    Dropdown(Key),
    /// label on the left, a popup menu of these options on the right
    Menu(Key, &'static str, &'static [&'static str]),
    Switch(Key, &'static str),
    Slider(Key, &'static str, f64, f64),
    /// a segmented control: one of these options
    Choice(Key, &'static str, &'static [&'static str]),
    /// grey explanation under the rows above
    Note(&'static str),
    /// colour dots for a choice, the last one opening the colour picker
    Swatches(Key, &'static str),
    /// grid of capsule background preset cards
    Presets,
}

const ID_RESTART: u32 = 100;
const ID_CONFIG: u32 = 101;
const ID_RESET: u32 = 102;
const ID_RESET_ALL: u32 = 103;
const ID_WIDGETS: u32 = 104;
const ID_CLOSE: u32 = 110;
const ID_MIN: u32 = 111;
const ID_ZOOM: u32 = 112;
const ID_CHOICE: u32 = 200; // 200 + option index
const ID_LANGUAGE: u32 = 113;
const ID_FONT: u32 = 114;
const ID_DOCK_POS: u32 = 115;
const ID_PRESET: u32 = 160; // 160 + preset index (7 cards)

const W: f32 = 700.0;
const COL_GAP: f32 = 22.0;
const SWITCH_H: f32 = 36.0;
const SLIDER_H: f32 = 56.0;
const CHOICE_H: f32 = 44.0;
const GROUP_R: f32 = 10.0;
const INSET: f32 = 12.0;
/// the title row, which drags the window
const TITLE_H: f32 = 22.0;

/// The sidebar's pages: title, icon (Segoe Fluent glyph) and its tile colour.
const PANES: [(&str, char, (u8, u8, u8)); 7] = [
    ("Dock", '\u{E75B}', (10, 132, 255)),
    ("Style", '\u{E790}', (168, 85, 247)),
    ("Appearance", '\u{E765}', (191, 90, 242)),
    ("Taskbar", '\u{E700}', (90, 96, 110)),
    ("Desktop", '\u{E7F4}', (48, 176, 199)),
    ("Animation", '\u{E945}', (255, 149, 0)),
    ("General", '\u{E713}', (142, 142, 147)),
];
const ID_PANE: u32 = 120; // 120 + page
const SIDE_W: f32 = 168.0;
/// every page gets the same height, so the window doesn't jump when switching: the tallest, the Dock page with
/// "Windows on hover" showing, fits
const PANE_H: f32 = 648.0;
const PRESETS_H: f32 = 128.0;

/// A page's groups: (title, rows); rows that do nothing in the current setup are left out.
fn pane_groups(p: usize, c: &Config) -> Vec<(&'static str, Vec<Row>)> {
    let mut v: Vec<(&'static str, Vec<Row>)> = Vec::new();
    match p {
        0 => {
            v.push(("", vec![
                Row::Slider(Key::CapsuleScale, "Capsule size", config::CAPSULE_SCALE.0, config::CAPSULE_SCALE.1),
                Row::Slider(Key::Magnify, "Magnification", 1.0, 3.0),
                Row::Slider(Key::DockGap, "Distance from the screen edge", config::DOCK_GAP.0, config::DOCK_GAP.1),
                Row::Menu(Key::DockPosition, "Dock position screen", &POS_NAMES),
            ]));
            let mut dock = vec![
                Row::Switch(Key::AutoHide, "Automatically hide the dock"),
                Row::Switch(Key::FullscreenReveal, "Show dock over full-screen apps"),
                Row::Switch(Key::Recents, "Show recent apps"),
                Row::Switch(Key::WindowFan, "Show an app's windows on hover"),
            ];
            if c.window_fan { dock.push(Row::Choice(Key::WindowPreview, "Windows on hover", &PREVIEW_NAMES)); }
            dock.extend([
                Row::Switch(Key::WindowDots, "A dot for each window"),
                Row::Switch(Key::ClickCycles, "Click cycles through an app's windows"),
                Row::Switch(Key::Badges, "Notification badges"),
            ]);
            v.push(("", dock));
        }
        1 => {
            v.push(("Presets", vec![Row::Presets]));
            let mut bg = vec![
                Row::Switch(Key::CapsuleGlass, "Glass background"),
                Row::Swatches(Key::CapsuleColor, "Colour"),
            ];
            if c.capsule_glass {
                bg.push(Row::Slider(Key::CapsuleTintStrength, "Colour strength", 0.0, 1.0));
            } else {
                bg.push(Row::Slider(Key::CapsuleOpacity, "Background opacity", config::CAPSULE_OPACITY.0, config::CAPSULE_OPACITY.1));
            }
            v.push(("", bg));
        }
        2 => {
            v.push(("", vec![Row::Dropdown(Key::InterfaceFont), Row::Choice(Key::LaunchpadStyle, "All apps", &STYLE_NAMES)]));
            let mut xmas = vec![Row::Choice(Key::Seasonal, "Christmas theme", &SEASON_NAMES)];
            if c.seasonal != "off" { xmas.push(Row::Switch(Key::Snow, "Snow in the menu bar")); }
            v.push(("Christmas", xmas));
        }
        3 => {
            // Capsule has no top menu bar, but these switches drive the status capsule's items.
            let mut bar = vec![
                Row::Switch(Key::BatteryPct, "Battery percentage"),
                Row::Switch(Key::TrayIcons, "Tray icons in the menu bar"),
                Row::Switch(Key::AiUsage, "AI usage in the menu bar"),
            ];
            if c.ai_usage { bar.push(Row::Switch(Key::ClaudeOAuth, "Claude limits from your Claude login")); }
            v.push(("", bar));
            v.push(("", vec![Row::Switch(Key::HideTaskbar, "Hide the Windows taskbar")]));
        }
        4 => {
            v.push(("", vec![Row::Switch(Key::Widgets, "Desktop widgets")]));
            let mut tab = vec![Row::Switch(Key::Switcher, "Mac-style Alt+Tab")];
            if c.app_switcher {
                tab.push(Row::Switch(Key::ThisScreen, "Alt+Tab: windows on this screen only"));
                tab.push(Row::Switch(Key::PerWindow, "Alt+Tab: one entry per window"));
                tab.push(Row::Switch(Key::AltBacktick, "Alt+` switches between an app's windows"));
            }
            v.push(("", tab));
            v.push(("", vec![Row::Switch(Key::WinSpotlight, "Windows key opens Spotlight"), Row::Switch(Key::SpotlightHotkey, "Alt+Space opens Spotlight"), Row::Switch(Key::SecondaryDocks, "Bottom dock on every monitor")]));
        }
        5 => {
            let mut a = vec![Row::Switch(Key::Genie, "Genie effect when minimizing")];
            if c.genie { a.push(Row::Slider(Key::GenieMs, "Minimize duration", config::GENIE_MS.0, 1200.0)); }
            v.push(("", a));
            v.push(("", vec![
                Row::Slider(Key::MagnifySpeed, "Magnification speed", config::SPEED.0, 3.0),
                Row::Slider(Key::HideSpeed, "Dock show / hide speed", config::SPEED.0, 3.0),
                Row::Slider(Key::HideDelay, "Hide delay", 0.0, 1500.0),
            ]));
            v.push(("", vec![
                Row::Switch(Key::LaunchBounce, "Bounce icons while apps open"),
                Row::Switch(Key::BounceUntilOpened, "Keep bouncing until a waiting app is opened"),
                Row::Switch(Key::ReduceMotion, "Reduce motion"),
                Row::Note("Reduce motion snaps the dock instead of animating it. Turn the Genie effect off to minimize with the Windows animation."),
            ]));
        }
        _ => {
            v.push(("", vec![Row::Switch(Key::OpenAtLogin, "Open WinOriel at Login")]));
            v.push(("", vec![Row::Dropdown(Key::Language)]));
        }
    }
    v
}

// Dimensions and coordinates are in screen pixels, including on monitors above the primary.
fn font_menu_layout(anchor_y: i32, top: i32, bottom: i32, dpi: u32) -> (i32, u32, bool) {
    let px = |dip: i32| (dip * dpi as i32 + 48) / 96;
    let field_top = anchor_y - px(26);
    let above = (field_top - top - px(8)).max(0);
    let below = (bottom - anchor_y - px(8)).max(0);
    let limit = px(280);
    if below < limit && above > below {
        (field_top, above.min(limit).max(1) as u32, true)
    } else {
        (anchor_y, below.min(limit).max(1) as u32, false)
    }
}

fn font_name(index: usize) -> &'static str {
    if index == 0 { t("Auto") } else { &crate::gfx::interface_fonts()[index] }
}

pub struct Settings {
    cfg: Config,
    /// the restart-only settings as this process started with them
    started: [bool; 4],
    /// "Reset to Defaults" was clicked once: the next click on it resets
    confirm_reset: bool,
    /// the sidebar page shown
    pane: usize,
    /// live Run-key login state (kept outside Config so config.json is never the source of truth for it)
    login_at: bool,
}

impl Settings {
    pub fn new(cfg: &Config) -> Settings {
        let login_at = if cfg!(test) { false } else { crate::menubar::at_login() };
        Settings { cfg: cfg.clone(), started: restart_state(cfg), confirm_reset: false, pane: 0, login_at }
    }

    /// The restart-only settings this process is actually running with.
    pub fn set_started(&mut self, started: [bool; 4]) {
        self.started = started;
    }

    fn restart_due(&self) -> bool {
        restart_state(&self.cfg) != self.started
    }

    fn value(&self, k: Key) -> f64 {
        if k == Key::OpenAtLogin {
            return if self.login_at { 1.0 } else { 0.0 };
        }
        value_of(&self.cfg, k)
    }

    fn label(&self, k: Key) -> String {
        let v = self.value(k);
        match k {
            Key::IconSize | Key::DockGap => crate::i18n::fmt!("{v:.0} px", "{v:.0} 像素"),
            Key::CapsuleScale => format!("{:.0}%", v * 100.0),
            Key::Magnify => {
                if v <= 1.001 {
                    t("Off").into()
                } else {
                    format!("{v:.2}×")
                }
            }
            Key::GenieMs | Key::HideDelay => crate::i18n::fmt!("{:.2} s", "{:.2} 秒", v / 1000.0),
            Key::MagnifySpeed | Key::HideSpeed => format!("{v:.2}×"),
            Key::DockTintStrength | Key::CapsuleOpacity | Key::CapsuleTintStrength => format!("{:.0}%", v * 100.0),
            _ => String::new(),
        }
    }

    /// A slider's min and max as drawn; None for switches and choices. Checks both solid and glass
    /// states because only one of the background sliders is visible at a time.
    fn range(k: Key) -> Option<(f64, f64)> {
        for glass in [false, true] {
            let mut every = Config::default();
            every.capsule_glass = glass;
            (every.dock_tint, every.seasonal) = ("color".into(), "on".into());
            (every.menu_bar, every.ai_usage, every.app_switcher, every.genie) = (true, true, true, true);
            if let Some(r) = (0..PANES.len()).flat_map(|p| pane_groups(p, &every)).flat_map(|(_, rows)| rows).find_map(|r| match r {
                Row::Slider(key, _, lo, hi) if key == k => Some((lo, hi)),
                _ => None,
            }) {
                return Some(r);
            }
        }
        None
    }

    fn key_of(id: u32) -> Option<Key> {
        ALL.get(id.checked_sub(1)? as usize).copied()
    }

    fn slider_of(id: u32) -> Option<(Key, f64, f64)> {
        let k = Self::key_of(id)?;
        Self::range(k).map(|(lo, hi)| (k, lo, hi))
    }

    fn set(&mut self, k: Key, v: f64, done: bool) {
        if k == Key::OpenAtLogin {
            // Tests must never touch the user's real HKCU Run key.
            #[cfg(not(test))]
            {
                crate::menubar::set_at_login(v >= 0.5);
                self.login_at = crate::menubar::at_login();
            }
            #[cfg(test)]
            {
                self.login_at = v >= 0.5;
            }
            return;
        }
        if apply(&mut self.cfg, k, v) || done {
            if k == Key::Language {
                crate::i18n::set(&self.cfg.language); // this window redraws before the app sees the change
            }
            if k == Key::InterfaceFont { crate::gfx::set_interface_font(&self.cfg.interface_font); }
            push(Ev::Settings(Change::Set(k, v, done)));
        }
    }

    fn slide(&mut self, id: u32, fx: f32, done: bool) {
        let Some((k, lo, hi)) = Self::slider_of(id) else { return };
        self.set(k, lo + (hi - lo) * fx.clamp(0.0, 1.0) as f64, done);
    }

    fn group(&mut self, ui: &mut Ui, x: f32, y: f32, w: f32, title: &str, rows: &[Row]) -> f32 {
        let top = if title.is_empty() { y } else {
            ui.text(x + 4.0, y, t(title), 12.0, 600, white(0x99), 0.0);
            y + 22.0
        };
        let h: f32 = rows
            .iter()
            .map(|r| match r {
                Row::Switch(..) => SWITCH_H,
                Row::Slider(..) => SLIDER_H,
                Row::Dropdown(_) | Row::Menu(..) | Row::Choice(..) | Row::Swatches(..) => CHOICE_H,
                Row::Presets => PRESETS_H,
                Row::Note(s) => note_h(ui, t(s), w),
            })
            .sum();
        ui.fill(x, top, w, h, GROUP_R, white(0x0F));
        let mut ry = top;
        let n = rows.len();
        for (i, r) in rows.iter().enumerate() {
            match *r {
                Row::Switch(k, label) => {
                    let label = t(label);
                    ui.text_mid(x + INSET, ry + SWITCH_H / 2.0, label, 13.0, 400, white(0xEB), w - 90.0);
                    if needs_restart(k) {
                        let lw = ui.text_w(label, 13.0, 400);
                        ui.text_mid(x + INSET + lw + 6.0, ry + SWITCH_H / 2.0 + 1.0, t("restart"), 10.5, 400, white(0x66), 0.0);
                    }
                    ui.switch(id_of(k), x + w - INSET - 36.0, ry + (SWITCH_H - 20.0) / 2.0, self.value(k) >= 0.5);
                    ry += SWITCH_H;
                }
                Row::Slider(k, label, lo, hi) => {
                    ui.text_mid(x + INSET, ry + 17.0, t(label), 13.0, 400, white(0xEB), w - 110.0);
                    let val = self.label(k);
                    let vw = ui.text_w(&val, 12.0, 400);
                    ui.text_mid(x + w - INSET - vw, ry + 17.0, &val, 12.0, 400, white(0x8C), 0.0);
                    let f = ((self.value(k) - lo) / (hi - lo)).clamp(0.0, 1.0) as f32;
                    slider(ui, id_of(k), x + INSET, ry + 30.0, w - 2.0 * INSET, f);
                    ry += SLIDER_H;
                }
                Row::Menu(key, caption, opts) => {
                    let selected = (self.value(key) as usize).min(opts.len() - 1);
                    let cy = ry + CHOICE_H / 2.0;
                    ui.text_mid(x + INSET, cy, t(caption), 13.0, 400, white(0xEB), 0.0);
                    let name = t(opts[selected]);
                    let width = 132.0;
                    let left = x + w - INSET - width;
                    let hover = ui.hit(ID_DOCK_POS, left, cy - 13.0, width, 26.0);
                    ui.fill(left, cy - 13.0, width, 26.0, 7.0, white(if hover { 0x42 } else { 0x28 }));
                    ui.text_mid(left + 10.0, cy, name, 12.0, 500, white(0xEB), width - 36.0);
                    ui.glyph(left + width - 14.0, cy, '\u{E70D}', 10.0, white(0xC0));
                    ry += CHOICE_H;
                }
                Row::Dropdown(key) => {
                    let selected = self.value(key) as usize;
                    let (id, caption, name) = if key == Key::InterfaceFont {
                        (ID_FONT, "Interface font", font_name(selected))
                    } else {
                        (ID_LANGUAGE, "Language", t(LANGUAGES[selected].1))
                    };
                    let cy = ry + CHOICE_H / 2.0;
                    ui.text_mid(x + INSET, cy, t(caption), 13.0, 400, white(0xEB), 0.0);
                    let width = if key == Key::InterfaceFont {
                        w - 2.0 * INSET - ui.text_w(t(caption), 13.0, 400) - 12.0
                    } else { 132.0 };
                    let left = x + w - INSET - width;
                    let hover = ui.hit(id, left, cy - 13.0, width, 26.0);
                    ui.fill(left, cy - 13.0, width, 26.0, 7.0, white(if hover { 0x42 } else { 0x28 }));
                    ui.text_mid(left + 10.0, cy, name, 12.0, 500, white(0xEB), width - 36.0);
                    ui.glyph(left + width - 14.0, cy, '\u{E70D}', 10.0, white(0xC0));
                    ry += CHOICE_H;
                }
                Row::Choice(k, label, opts) => {
                    ui.text_mid(x + INSET, ry + CHOICE_H / 2.0, t(label), 13.0, 400, white(0xEB), 0.0);
                    let cur = self.value(k).round() as usize;
                    // segments shrink their padding to leave room for the label (five options: Glass tint)
                    let text_w: Vec<f32> = opts.iter().map(|o| ui.text_w(t(o), 12.0, 500)).collect();
                    let room = w - 2.0 * INSET - ui.text_w(t(label), 13.0, 400) - 16.0;
                    let pad = ((room - text_w.iter().sum::<f32>()) / opts.len() as f32).clamp(10.0, 22.0);
                    let seg_w: Vec<f32> = text_w.iter().map(|tw| tw + pad).collect();
                    let total: f32 = seg_w.iter().sum();
                    let (sx, sy, sh) = (x + w - INSET - total, ry + (CHOICE_H - 26.0) / 2.0, 26.0);
                    ui.fill(sx, sy, total, sh, 7.0, white(0x1A));
                    let mut cx = sx;
                    for (j, o) in opts.iter().enumerate() {
                        let sw = seg_w[j];
                        let row = CHOICES.iter().position(|&key| key == k).unwrap() as u32;
                        let hov = ui.hit(ID_CHOICE + 10 * row + j as u32, cx, sy, sw, sh);
                        if j == cur {
                            ui.fill(cx + 2.0, sy + 2.0, sw - 4.0, sh - 4.0, 5.5, white(0x5C));
                        } else if hov {
                            ui.fill(cx + 2.0, sy + 2.0, sw - 4.0, sh - 4.0, 5.5, white(0x24));
                        }
                        ui.text_mid(cx + pad / 2.0, sy + sh / 2.0, t(o), 12.0, 500, white(if j == cur { 0xFF } else { 0xB3 }), 0.0);
                        cx += sw;
                    }
                    ry += CHOICE_H;
                }
                Row::Swatches(k, label) => {
                    let cy = ry + CHOICE_H / 2.0;
                    ui.text_mid(x + INSET, cy, t(label), 13.0, 400, white(0xEB), 0.0);
                    let row = CHOICES.iter().position(|&key| key == k).unwrap() as u32;
                    let cur = self.value(k).round() as usize;
                    let hexes: Vec<(u8, u8, u8)> = if k == Key::CapsuleColor {
                        CAPSULE_SWATCHES.iter().filter_map(|h| config::tint_rgb(h)).collect()
                    } else {
                        config::TINT_COLORS.iter().map(|(_, c)| *c).collect()
                    };
                    let cur_str = if k == Key::CapsuleColor { &self.cfg.capsule_color } else { &self.cfg.dock_tint_color };
                    let custom = config::tint_rgb(cur_str).filter(|_| cur == TINT_CUSTOM);
                    const R: f32 = 9.0;
                    const STEP: f32 = 28.0;
                    let n = hexes.len() + 1;
                    let x0 = x + w - INSET - R - (n - 1) as f32 * STEP;
                    for j in 0..n {
                        let cx = x0 + j as f32 * STEP;
                        let hov = ui.hit(ID_CHOICE + 10 * row + j as u32, cx - R - 3.0, cy - R - 3.0, 2.0 * R + 6.0, 2.0 * R + 6.0);
                        if hov || j == cur { ui.circle(cx, cy, R + 3.0, white(if j == cur { 0xD0 } else { 0x40 })); }
                        if let Some(&(r, g, b)) = hexes.get(j) {
                            ui.circle(cx, cy, R, (r, g, b, 255));
                        } else if let Some((r, g, b)) = custom {
                            ui.circle(cx, cy, R, (r, g, b, 255));
                        } else {
                            // the picker: a ring of the named colours around a plus
                            for (q, &(r, g, b)) in hexes.iter().enumerate() {
                                let a = q as f32 / hexes.len().max(1) as f32 * std::f32::consts::TAU;
                                ui.circle(cx + 4.5 * a.cos(), cy + 4.5 * a.sin(), 4.6, (r, g, b, 255));
                            }
                            ui.glyph(cx, cy, '\u{E710}', 8.0, white(0xFF));
                        }
                        if j == cur { ui.circle(cx, cy, 3.0, white(0xFF)); }
                    }
                    ry += CHOICE_H;
                }
                Row::Presets => {
                    const COLS: usize = 4;
                    const PAD: f32 = 10.0;
                    const GAP: f32 = 8.0;
                    const CARD_H: f32 = 54.0;
                    let card_w = (w - 2.0 * PAD - (COLS - 1) as f32 * GAP) / COLS as f32;
                    let cur_rgb = config::tint_rgb(&self.cfg.capsule_color);
                    for (j, p) in STYLE_PRESETS.iter().enumerate() {
                        let col = j % COLS;
                        let row = j / COLS;
                        let cx = x + PAD + col as f32 * (card_w + GAP);
                        let cy = ry + 6.0 + row as f32 * (CARD_H + GAP);
                        let active = p.glass == self.cfg.capsule_glass
                            && config::tint_rgb(p.color) == cur_rgb
                            && if p.glass { (self.cfg.capsule_tint_strength - p.value).abs() < 0.03 } else { (self.cfg.capsule_opacity - p.value).abs() < 0.03 };
                        let hov = ui.hit(ID_PRESET + j as u32, cx, cy, card_w, CARD_H);
                        if active {
                            ui.fill(cx, cy, card_w, CARD_H, 7.0, (ACCENT.0, ACCENT.1, ACCENT.2, 255));
                            ui.fill(cx + 1.5, cy + 1.5, card_w - 3.0, CARD_H - 3.0, 6.0, (42, 43, 48, 255));
                        } else {
                            ui.fill(cx, cy, card_w, CARD_H, 7.0, white(if hov { 0x1C } else { 0x10 }));
                        }
                        // Miniature backdrop with a couple of coloured patches behind the translucent pill preview.
                        let px = cx + 9.0;
                        let pw = card_w - 18.0;
                        ui.fill(px, cy + 6.0, pw, 20.0, 10.0, (58, 66, 82, 255));
                        if p.glass {
                            ui.circle(px + pw * 0.28, cy + 15.0, 6.5, (90, 150, 220, 255));
                            ui.circle(px + pw * 0.72, cy + 15.0, 6.5, (210, 120, 150, 255));
                        }
                        if let Some((r, g, b)) = config::tint_rgb(p.color) {
                            let a = if p.glass { (p.value * 0.85 * 255.0) as u8 } else { (p.value * 255.0) as u8 };
                            ui.fill(px, cy + 6.0, pw, 20.0, 10.0, (r, g, b, a));
                        }
                        ui.text_mid(cx + 4.0, cy + 42.0, t(p.name), 10.5, if active { 600 } else { 400 }, white(if active { 0xFF } else { 0xC8 }), card_w - 8.0);
                    }
                    ry += PRESETS_H;
                }
                Row::Note(s) => {
                    let s = t(s);
                    let nh = note_h(ui, s, w);
                    ui.text_wrap(x + INSET, ry + 8.0, s, 11.5, 400, white(0x80), w - 2.0 * INSET);
                    ry += nh;
                }
            }
            if i + 1 < n && !matches!(rows[i + 1], Row::Note(_)) {
                ui.fill(x + INSET, ry - 0.5, w - 2.0 * INSET, 1.0, 0.0, white(0x14));
            }
        }
        ry
    }
}

/// A setting's value as the window shows it: a switch as 0/1, a choice as its index.
fn value_of(c: &Config, k: Key) -> f64 {
    let b = |x: bool| if x { 1.0 } else { 0.0 };
    match k {
        Key::IconSize => c.icon_size, // legacy Config field, no row in capsule Settings
        Key::CapsuleScale => c.capsule_scale,
        Key::Magnify => c.magnify,
        Key::GenieMs => c.genie_ms,
        Key::MagnifySpeed => c.magnify_speed,
        Key::HideDelay => c.hide_delay_ms,
        Key::HideSpeed => c.hide_speed,
        Key::InterfaceFont => crate::gfx::interface_font_index(&c.interface_font) as f64,
        Key::Language => LANGUAGES.iter().position(|&(code, _)| code == c.language).unwrap_or(0) as f64,
        Key::LaunchpadStyle => STYLES.iter().position(|l| *l == c.launchpad_style).unwrap_or(0) as f64,
        Key::Seasonal => SEASONS.iter().position(|l| *l == c.seasonal).unwrap_or(0) as f64,
        Key::WindowPreview => PREVIEWS.iter().position(|l| *l == c.window_preview).unwrap_or(0) as f64,
        Key::DockPosition => config::POSITIONS.iter().position(|l| *l == c.dock_position).unwrap_or(1) as f64,
        Key::FullscreenReveal => b(c.fullscreen_reveal),
        Key::WindowDots => b(c.window_dots),
        Key::ClickCycles => b(c.click_cycles),
        Key::MenuBarFullscreen => b(c.menu_bar_fullscreen),
        Key::DockTint => config::TINTS.iter().position(|l| *l == c.dock_tint).unwrap_or(0) as f64,
        // a #RRGGBB from config.json highlights none of the named ones
        Key::DockTintColor => config::TINT_COLORS.iter().position(|(n, _)| n.eq_ignore_ascii_case(&c.dock_tint_color)).map_or(TINT_CUSTOM as f64, |i| i as f64),
        Key::DockTintStrength => c.dock_tint_strength,
        Key::DockGap => c.dock_gap,
        Key::Snow => b(c.snow),
        Key::AutoHide => b(c.auto_hide),
        Key::Recents => b(c.show_recents),
        Key::WindowFan => b(c.window_fan),
        Key::Downloads => b(c.downloads_stack),
        Key::Batteries => b(c.dock_batteries),
        Key::Tiles => b(c.icon_tiles),
        Key::Badges => b(c.badges),
        Key::HideTaskbar => b(c.hide_taskbar),
        Key::MenuBar => b(c.menu_bar),
        Key::Widgets => b(c.desktop_widgets),
        Key::Switcher => b(c.app_switcher),
        Key::ThisScreen => b(c.switcher_this_screen),
        Key::PerWindow => b(c.switcher_per_window),
        Key::AltBacktick => b(c.alt_backtick),
        Key::WinSpotlight => b(c.win_spotlight),
        Key::SpotlightHotkey => b(c.spotlight_hotkey),
        Key::BatteryPct => b(c.battery_percent),
        Key::SecondaryDocks => b(c.secondary_docks),
        Key::AiUsage => b(c.ai_usage),
        Key::ClaudeOAuth => b(c.claude_usage_oauth),
        Key::TrayIcons => b(c.tray_icons),
        Key::MenuBarSolid => b(c.menu_bar_solid),
        Key::Genie => b(c.genie),
        Key::ReduceMotion => b(c.reduce_motion),
        Key::CapsuleGlass => b(c.capsule_glass),
        Key::CapsuleOpacity => c.capsule_opacity,
        Key::CapsuleTintStrength => c.capsule_tint_strength,
        Key::CapsuleColor => CAPSULE_SWATCHES.iter().position(|h| h.eq_ignore_ascii_case(&c.capsule_color)).map_or(TINT_CUSTOM as f64, |i| i as f64),
        Key::LaunchBounce => b(c.launch_bounce),
        Key::BounceUntilOpened => b(c.attention_repeat),
        // Always default-equal in value_of so "Reset to Defaults" leaves the user's startup choice alone.
        Key::OpenAtLogin => 0.0,
    }
}

fn note_h(ui: &Ui, s: &str, w: f32) -> f32 {
    let lines = ui.wrapped_lines(s, 11.5, 400, w - 2.0 * INSET);
    lines.len() as f32 * ui.line_h(11.5, 400) + 16.0
}

const ALL: [Key; 53] = [
    Key::IconSize, Key::CapsuleScale, Key::CapsuleGlass, Key::CapsuleColor, Key::CapsuleOpacity, Key::CapsuleTintStrength,
    Key::Magnify, Key::AutoHide, Key::Recents, Key::WindowFan, Key::Downloads, Key::Batteries, Key::Tiles, Key::Badges,
    Key::HideTaskbar, Key::MenuBar, Key::Widgets, Key::Switcher, Key::ThisScreen, Key::PerWindow, Key::AltBacktick, Key::WinSpotlight, Key::SpotlightHotkey, Key::BatteryPct, Key::AiUsage, Key::ClaudeOAuth,
    Key::TrayIcons, Key::SecondaryDocks, Key::Genie, Key::GenieMs, Key::MagnifySpeed, Key::HideDelay, Key::HideSpeed, Key::ReduceMotion,
    Key::Language, Key::InterfaceFont, Key::LaunchpadStyle, Key::Seasonal, Key::Snow, Key::LaunchBounce, Key::BounceUntilOpened,
    Key::DockTint, Key::DockTintColor, Key::DockTintStrength, Key::DockGap, Key::DockPosition, Key::MenuBarSolid,
    Key::FullscreenReveal, Key::WindowPreview, Key::WindowDots, Key::ClickCycles, Key::MenuBarFullscreen, Key::OpenAtLogin,
];

fn id_of(k: Key) -> u32 {
    ALL.iter().position(|&x| x == k).unwrap_or(0) as u32 + 1
}

const KNOB: f32 = 9.0;

/// macOS settings slider: thin track, accent fill up to a white knob.
pub(crate) fn slider(ui: &mut Ui, id: u32, x: f32, y: f32, w: f32, f: f32) {
    // the spot spans the track exactly, so the press fraction is the value
    ui.hit(id, x, y - 6.0, w, 2.0 * KNOB + 12.0);
    let cy = y + KNOB;
    ui.fill(x, cy - 2.0, w, 4.0, 2.0, white(0x33));
    let kx = x + w * f;
    ui.fill(x, cy - 2.0, (kx - x).max(4.0), 4.0, 2.0, (ACCENT.0, ACCENT.1, ACCENT.2, 255));
    let kx = kx.clamp(x + KNOB, x + w - KNOB);
    ui.circle(kx, cy + 1.0, KNOB, (0, 0, 0, 0x40));
    ui.circle(kx, cy, KNOB, white(255));
}

pub(crate) fn button(ui: &mut Ui, id: u32, x: f32, y: f32, w: f32, text: &str, primary: bool) {
    let hov = ui.hit(id, x, y, w, 30.0);
    let fill = match (primary, hov) {
        (true, false) => (ACCENT.0, ACCENT.1, ACCENT.2, 255),
        (true, true) => (0x30, 0x98, 0xFF, 255),
        (false, false) => white(0x1C),
        (false, true) => white(0x2A),
    };
    ui.fill(x, y, w, 30.0, 4.0, fill);
    let tw = ui.text_w(text, 13.0, 500);
    ui.text_mid(x + (w - tw) / 2.0, y + 15.0, text, 13.0, 500, white(0xF2), 0.0);
}

/// A button for a step that cannot be undone, asking to be clicked again.
pub(crate) fn button_red(ui: &mut Ui, id: u32, x: f32, y: f32, w: f32, text: &str) {
    let hov = ui.hit(id, x, y, w, 30.0);
    ui.fill(x, y, w, 30.0, 4.0, if hov { (0xFF, 0x4D, 0x45, 255) } else { (0xE5, 0x3E, 0x36, 255) });
    let tw = ui.text_w(text, 13.0, 500);
    ui.text_mid(x + (w - tw) / 2.0, y + 15.0, text, 13.0, 500, white(0xFF), 0.0);
}

/// Width of the three Windows caption buttons at the right of a panel title row.
pub(crate) const CAPTION_W: f32 = 96.0;

/// Windows 11 caption buttons at the right of the title row: minimize, maximize, close.
pub(crate) fn traffic_lights(ui: &mut Ui, cy: f32) {
    const BW: f32 = 32.0;
    const BH: f32 = 22.0;
    let x0 = ui.w - BW * 3.0;
    let y0 = cy - BH / 2.0;
    // Windows order left to right: minimize, maximize, close; ids stay close, min, zoom.
    for (id, i) in [(ID_CLOSE + 1, 0u8), (ID_CLOSE + 2, 1), (ID_CLOSE, 2)] {
        let x = x0 + i as f32 * BW;
        let hov = ui.hit(id, x, y0, BW, BH);
        if hov {
            let bg = if i == 2 { (0xE8, 0x11, 0x23, 255) } else { white(0x22) };
            ui.fill(x + 2.0, y0 + 1.0, BW - 4.0, BH - 2.0, 3.0, bg);
        }
        let c = white(if hov { 0xFF } else { 0xD9 });
        let cx = x + BW / 2.0;
        let d = 4.5;
        match i {
            0 => ui.line(cx - 5.0, cy, cx + 5.0, cy, 1.1, c),
            1 => {
                ui.line(cx - d, cy - d, cx + d, cy - d, 1.1, c);
                ui.line(cx + d, cy - d, cx + d, cy + d, 1.1, c);
                ui.line(cx + d, cy + d, cx - d, cy + d, 1.1, c);
                ui.line(cx - d, cy + d, cx - d, cy - d, 1.1, c);
            }
            _ => {
                ui.line(cx - d, cy - d, cx + d, cy + d, 1.1, c);
                ui.line(cx - d, cy + d, cx + d, cy - d, 1.1, c);
            }
        }
    }
}

impl Content for Settings {
    fn width(&self) -> f32 {
        W
    }

    fn padding(&self) -> (f32, f32) {
        (20.0, 14.0)
    }

    fn drag_area(&self, _x: f32, y: f32) -> bool {
        y < TITLE_H + 4.0
    }

    fn redraw_on_move(&self) -> bool {
        false // rows light up per spot; a slider being dragged redraws through the press
    }

    fn draw(&mut self, ui: &mut Ui) -> f32 {
        if !cfg!(test) {
            // Stay in sync if Startup apps (Task Manager) or the Run key changed while Settings is open.
            self.login_at = crate::menubar::at_login();
        }
        let cw = ui.w;
        traffic_lights(ui, TITLE_H / 2.0);
        let ver = format!("v{}", crate::update::CURRENT);
        let vw = ui.text_w(&ver, 11.5, 400);
        ui.text_mid(cw - CAPTION_W - 8.0 - vw, TITLE_H / 2.0, &ver, 11.5, 400, white(0x66), 0.0);
        let top = TITLE_H + 14.0;

        // sidebar: one page at a time, like System Settings
        let mut sy = top;
        for (i, &(name, icon, (r, g, b))) in PANES.iter().enumerate() {
            let hov = ui.hit(ID_PANE + i as u32, 0.0, sy, SIDE_W, 30.0);
            if i == self.pane {
                ui.fill(0.0, sy, SIDE_W, 30.0, 7.0, (ACCENT.0, ACCENT.1, ACCENT.2, 255));
            } else if hov {
                ui.fill(0.0, sy, SIDE_W, 30.0, 7.0, white(0x14));
            }
            ui.fill(8.0, sy + 5.0, 20.0, 20.0, 5.5, (r, g, b, 255));
            ui.glyph(18.0, sy + 15.0, icon, 11.0, white(0xFF));
            ui.text_mid(38.0, sy + 15.0, t(name), 13.0, if i == self.pane { 600 } else { 400 }, white(if i == self.pane { 0xFF } else { 0xE0 }), SIDE_W - 44.0);
            sy += 32.0;
        }
        let due = self.restart_due();
        let bottom = top + PANE_H;
        if due {
            let msg = t("Restart WinOriel to apply the menu bar, widgets and Alt+Tab changes.");
            let mh = ui.wrapped_lines(msg, 11.5, 400, SIDE_W - 8.0).len() as f32 * ui.line_h(11.5, 400);
            ui.text_wrap(4.0, bottom - 40.0 - mh - 8.0, msg, 11.5, 400, white(0xD9), SIDE_W - 8.0);
            button(ui, ID_RESTART, 0.0, bottom - 30.0, SIDE_W, t("Restart WinOriel"), true);
        }

        // the page
        let x = SIDE_W + COL_GAP;
        let pw = cw - x;
        ui.text(x + 4.0, top - 4.0, t(PANES[self.pane].0), 20.0, 700, white(0xF2), 0.0);
        let mut y = top + 34.0;
        for (title, rows) in pane_groups(self.pane, &self.cfg.clone()) {
            y = self.group(ui, x, y, pw, title, &rows) + 16.0;
        }
        let bw = (pw - 10.0) / 2.0;
        match PANES[self.pane].0 {
            "Desktop" => {
                button(ui, ID_WIDGETS, x, y, pw, t("Edit Widgets…"), false);
                y += 40.0;
            }
            "Animation" => {
                button(ui, ID_RESET, x, y, bw, t("Reset Animations"), false);
                y += 40.0;
            }
            "General" => {
                y += ui.text_wrap(x + 4.0, y, t("Changes apply right away and are saved to config.json."), 11.5, 400, white(0x80), pw - 8.0) + 10.0;
                button(ui, ID_RESTART, x, y, bw, t("Restart WinOriel"), due);
                button(ui, ID_CONFIG, x + bw + 10.0, y, bw, t("Open config.json"), false);
                y += 40.0;
                if self.confirm_reset {
                    button_red(ui, ID_RESET_ALL, x, y, bw, t("Click again to reset"));
                } else {
                    button(ui, ID_RESET_ALL, x, y, bw, t("Reset to Defaults"), false);
                }
                y += 40.0;
            }
            _ => {}
        }
        y.max(bottom)
    }

    fn press(&mut self, id: u32, fx: f32) {
        self.slide(id, fx, false);
    }

    fn drag(&mut self, id: u32, fx: f32) {
        self.slide(id, fx, false);
    }

    fn release(&mut self, id: u32, fx: f32) {
        self.slide(id, fx, true);
    }

    fn click_at(&mut self, id: u32, fx: f32, owner: HWND, anchor: (i32, i32)) -> Cmd {
        let (key, options): (Key, Vec<&str>) = match id {
            ID_LANGUAGE => (Key::Language, LANGUAGES.iter().map(|&(_, name)| t(name)).collect()),
            ID_DOCK_POS => (Key::DockPosition, POS_NAMES.iter().copied().map(t).collect()),
            ID_FONT => (Key::InterfaceFont, (0..crate::gfx::interface_fonts().len()).map(font_name).collect()),
            _ if id == ID_CHOICE + 10 * CHOICES.iter().position(|&k| k == Key::CapsuleColor).unwrap() as u32 + TINT_CUSTOM as u32 => {
                if let Some(rgb) = pick_colour(owner, config::tint_rgb(&self.cfg.capsule_color).unwrap_or((9, 10, 12))) {
                    self.set(Key::CapsuleColor, CUSTOM_RGB + ((rgb.0 as u32) << 16 | (rgb.1 as u32) << 8 | rgb.2 as u32) as f64, true);
                }
                return Cmd::None;
            }
            _ => return self.click(id, fx),
        };
        let selected = self.value(key) as usize;
        unsafe {
            let Ok(menu) = CreatePopupMenu() else { return Cmd::None };
            for (index, name) in options.iter().enumerate() {
                let label = crate::shell::wide(name);
                let flags = if index == selected { MF_STRING | MF_CHECKED } else { MF_STRING };
                if AppendMenuW(menu, flags, index + 1, PCWSTR(label.as_ptr())).is_err() {
                    let _ = DestroyMenu(menu);
                    return Cmd::None;
                }
            }
            let mut flags = TPM_RETURNCMD | TPM_NONOTIFY;
            let mut y = anchor.1;
            if id == ID_FONT {
                let dpi = GetDpiForWindow(owner).max(96);
                let monitor = MonitorFromPoint(POINT { x: anchor.0, y }, MONITOR_DEFAULTTONEAREST);
                let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
                let height = if GetMonitorInfoW(monitor, &mut mi).as_bool() {
                    let (edge, height, upwards) = font_menu_layout(y, mi.rcWork.top, mi.rcWork.bottom, dpi);
                    y = edge;
                    if upwards { flags |= TPM_BOTTOMALIGN; }
                    height
                } else {
                    280 * dpi / 96
                };
                let info = MENUINFO { cbSize: std::mem::size_of::<MENUINFO>() as u32, fMask: MIM_MAXHEIGHT, cyMax: height, ..Default::default() };
                if SetMenuInfo(menu, &info).is_err() {
                    let _ = DestroyMenu(menu);
                    return Cmd::None;
                }
            }
            let choice = TrackPopupMenu(menu, flags, anchor.0, y, 0, owner, None).0;
            let _ = DestroyMenu(menu);
            if choice > 0 {
                self.set(key, (choice - 1) as f64, true);
            }
        }
        Cmd::None
    }

    fn click(&mut self, id: u32, _fx: f32) -> Cmd {
        // a second click on Reset to Defaults confirms it; anything else in between cancels
        let confirming = std::mem::take(&mut self.confirm_reset);
        match id {
            ID_RESET_ALL if !confirming => self.confirm_reset = true,
            ID_RESET_ALL => {
                for (k, v) in defaults_differing(&self.cfg) {
                    apply(&mut self.cfg, k, v);
                }
                crate::i18n::set(&self.cfg.language);
                push(Ev::Settings(Change::ResetAll));
            }
            ID_CLOSE => return Cmd::Close,
            ID_MIN => return Cmd::Minimize,
            ID_ZOOM => return Cmd::Zoom,
            ID_RESTART => push(Ev::Settings(Change::Restart)),
            _ if (ID_PANE..ID_PANE + PANES.len() as u32).contains(&id) => self.pane = (id - ID_PANE) as usize,
            ID_CONFIG => push(Ev::Settings(Change::OpenConfig)),
            ID_WIDGETS => push(Ev::Settings(Change::EditWidgets(usize::MAX))),
            ID_RESET => {
                reset_animations(&mut self.cfg);
                push(Ev::Settings(Change::ResetAnimations));
            }
            _ if (ID_PRESET..ID_PRESET + STYLE_PRESETS.len() as u32).contains(&id) => {
                let p = &STYLE_PRESETS[(id - ID_PRESET) as usize];
                if let Some((r, g, b)) = config::tint_rgb(p.color) {
                    self.set(Key::CapsuleGlass, if p.glass { 1.0 } else { 0.0 }, true);
                    self.set(Key::CapsuleColor, CUSTOM_RGB + ((r as u32) << 16 | (g as u32) << 8 | b as u32) as f64, true);
                    if p.glass {
                        self.set(Key::CapsuleTintStrength, p.value, true);
                    } else {
                        self.set(Key::CapsuleOpacity, p.value, true);
                    }
                }
            }
            _ if (ID_CHOICE..ID_CHOICE + 10 * CHOICES.len() as u32).contains(&id) => {
                let offset = id - ID_CHOICE;
                self.set(CHOICES[(offset / 10) as usize], (offset % 10) as f64, true)
            }
            _ => {
                if let Some(k) = Self::key_of(id).filter(|&k| Self::range(k).is_none()) {
                    let v = if self.value(k) >= 0.5 { 0.0 } else { 1.0 };
                    self.set(k, v, true);
                }
            }
        }
        Cmd::None
    }
}

/// The Windows colour picker, opened on `start`; the picked colour, or None when cancelled.
fn pick_colour(owner: HWND, start: (u8, u8, u8)) -> Option<(u8, u8, u8)> {
    use windows::Win32::Foundation::COLORREF;
    use windows::Win32::UI::Controls::Dialogs::{ChooseColorW, CHOOSECOLORW, CC_ANYCOLOR, CC_FULLOPEN, CC_RGBINIT};
    thread_local! {
        // the picker's 16 custom colour slots, kept while WinOriel runs
        static SLOTS: std::cell::RefCell<[COLORREF; 16]> = const { std::cell::RefCell::new([COLORREF(0xFFFFFF); 16]) };
    }
    let bgr = |(r, g, b): (u8, u8, u8)| COLORREF(r as u32 | (g as u32) << 8 | (b as u32) << 16);
    SLOTS.with(|slots| {
        let mut slots = slots.borrow_mut();
        let mut cc = CHOOSECOLORW {
            lStructSize: std::mem::size_of::<CHOOSECOLORW>() as u32,
            hwndOwner: owner,
            rgbResult: bgr(start),
            lpCustColors: slots.as_mut_ptr(),
            Flags: CC_RGBINIT | CC_FULLOPEN | CC_ANYCOLOR,
            ..Default::default()
        };
        unsafe { ChooseColorW(&mut cc) }.as_bool().then(|| {
            let c = cc.rgbResult.0;
            ((c & 0xFF) as u8, (c >> 8 & 0xFF) as u8, (c >> 16 & 0xFF) as u8)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tint_colour_from_the_picker() {
        let mut c = Config::default();
        assert!(apply(&mut c, Key::DockTintColor, CUSTOM_RGB + 0x12AB34 as f64));
        assert_eq!((c.dock_tint.as_str(), c.dock_tint_color.as_str()), ("color", "#12AB34"));
        assert_eq!(value_of(&c, Key::DockTintColor), TINT_CUSTOM as f64);
        assert!(!apply(&mut c, Key::DockTintColor, TINT_CUSTOM as f64), "Custom… alone changes nothing");
        assert!(apply(&mut c, Key::DockTintColor, 1.0));
        assert_eq!(c.dock_tint_color, "purple");
    }

    #[test]
    fn switches_toggle_and_sliders_clamp() {
        let mut c = Config::default();
        assert!(apply(&mut c, Key::SecondaryDocks, 0.0));
        assert!(!c.secondary_docks);
        assert!(apply(&mut c, Key::SecondaryDocks, 1.0));
        assert!(c.secondary_docks);
        assert!(apply(&mut c, Key::AutoHide, 1.0));
        assert!(c.auto_hide);
        assert!(!apply(&mut c, Key::AutoHide, 1.0));
        apply(&mut c, Key::GenieMs, 99999.0);
        assert_eq!(c.genie_ms, config::GENIE_MS.1);
        apply(&mut c, Key::IconSize, 47.6);
        assert_eq!(c.icon_size, 48.0);
        assert!(apply(&mut c, Key::Language, 2.0));
        assert_eq!(c.language, "id");
        assert!(apply(&mut c, Key::Language, 3.0));
        assert_eq!(c.language, "zh-CN");
        c.reduce_motion = true;
        reset_animations(&mut c);
        assert!(!c.reduce_motion);
        assert_eq!(c.genie_ms, 560.0);
    }

    #[test]
    fn font_menu_fits_the_work_area() {
        assert_eq!(font_menu_layout(100, 0, 900, 96), (100, 280, false));
        assert_eq!(font_menu_layout(830, 0, 900, 96), (804, 280, true));
        assert_eq!(font_menu_layout(-90, -400, 0, 144), (-129, 259, true));
        assert_eq!(font_menu_layout(140, 0, 300, 96), (140, 152, false));
    }

    #[test]
    fn reset_all_brings_every_setting_back() {
        let mut c = Config::default();
        assert!(defaults_differing(&c).is_empty());
        c.pinned = vec!["x.exe".into()];
        apply(&mut c, Key::IconSize, 80.0);
        apply(&mut c, Key::WindowFan, 0.0);
        apply(&mut c, Key::Language, 2.0);
        apply(&mut c, Key::ReduceMotion, 1.0);
        let diff = defaults_differing(&c);
        assert_eq!(diff.len(), 4);
        for (k, v) in diff {
            apply(&mut c, k, v);
        }
        assert!(defaults_differing(&c).is_empty());
        assert_eq!(c.pinned, vec!["x.exe".to_string()]); // not a setting of this window
    }

    #[test]
    fn capsule_scale_slider_scales_and_clamps_independently_of_classic_size() {
        assert_eq!(Config::default().capsule_scale, 1.0);
        assert_eq!(Settings::range(Key::CapsuleScale), Some((config::CAPSULE_SCALE.0, config::CAPSULE_SCALE.1)));
        assert_eq!(Settings::range(Key::IconSize), None, "classic size slider is not shown in capsule Settings");
        let mut c = Config::default();
        assert!(apply(&mut c, Key::CapsuleScale, 1.24));
        assert_eq!(c.capsule_scale, 1.25);
        assert_eq!(Settings { cfg: c.clone(), started: restart_state(&c), confirm_reset: false, pane: 0, login_at: false }.label(Key::CapsuleScale), "125%");
        assert_eq!(c.icon_size, 52.0, "changing capsule size must not rewrite the classic icon size");
        assert!(apply(&mut c, Key::CapsuleScale, 0.1));
        assert_eq!(c.capsule_scale, config::CAPSULE_SCALE.0);
        assert!(apply(&mut c, Key::CapsuleScale, 3.0));
        assert_eq!(c.capsule_scale, config::CAPSULE_SCALE.1);
        assert!(!apply(&mut c, Key::CapsuleScale, 3.0));

        let capsule_groups = pane_groups(0, &Config::default());
        assert!(capsule_groups[0].1.iter().any(|r| matches!(r, Row::Slider(Key::CapsuleScale, ..))));
        assert!(!capsule_groups[0].1.iter().any(|r| matches!(r, Row::Slider(Key::IconSize, ..))));
        let flat: Vec<Row> = (0..PANES.len()).flat_map(|p| pane_groups(p, &Config::default())).flat_map(|(_, rows)| rows).collect();
        assert!(!flat.iter().any(|r| matches!(r, Row::Switch(Key::MenuBar | Key::Downloads | Key::Batteries | Key::MenuBarSolid, _))));
    }

    #[test]
    fn capsule_style_page_modes_swatches_and_presets() {
        assert_eq!(PANES[1].0, "Style");
        let solid = pane_groups(1, &Config::default());
        assert!(solid.iter().any(|(_, rows)| rows.iter().any(|r| matches!(r, Row::Slider(Key::CapsuleOpacity, ..)))));
        assert!(!solid.iter().any(|(_, rows)| rows.iter().any(|r| matches!(r, Row::Slider(Key::CapsuleTintStrength, ..)))));
        assert_eq!(Settings::range(Key::CapsuleOpacity), Some(config::CAPSULE_OPACITY));
        assert_eq!(Settings::range(Key::CapsuleTintStrength), Some((0.0, 1.0)));

        let mut c = Config::default();
        assert!(apply(&mut c, Key::CapsuleGlass, 1.0));
        assert!(c.capsule_glass);
        assert!(apply(&mut c, Key::CapsuleColor, 2.0));
        assert_eq!(c.capsule_color, CAPSULE_SWATCHES[2]);
        assert!(apply(&mut c, Key::CapsuleTintStrength, 0.64));
        assert_eq!(c.capsule_tint_strength, 0.65);
        assert!(apply(&mut c, Key::CapsuleOpacity, 0.51));
        assert_eq!(c.capsule_opacity, 0.5);
        // Custom colour from picker
        assert!(apply(&mut c, Key::CapsuleColor, CUSTOM_RGB + 0x12AB34 as f64));
        assert_eq!(c.capsule_color, "#12AB34");
        assert_eq!(value_of(&c, Key::CapsuleColor), TINT_CUSTOM as f64);
        // Defaults reset restores solid classic black
        let defaults = defaults_differing(&c);
        assert!(defaults.iter().any(|&(k, _)| k == Key::CapsuleColor));
    }

    #[test]
    #[ignore]
    fn style_pane_snapshot() {
        crate::i18n::set("zh-CN");
        for (glass, file) in [(false, "settings_style_solid"), (true, "settings_style_glass")] {
            let mut s = Settings::new(&Config::default());
            s.pane = 1;
            s.set(Key::CapsuleGlass, if glass { 1.0 } else { 0.0 }, true);
            let (w, h, px) = crate::flyout::snapshot(&mut s, 1.5);
            let path = format!(r"{}\target\{file}.png", env!("CARGO_MANIFEST_DIR"));
            assert!(crate::gfx::save_png(&path, w, h, &px));
        }
        crate::i18n::set("en");
    }

    #[test]
    fn open_at_login_switch_lives_outside_config_and_reset_all() {
        let g = pane_groups(6, &Config::default());
        assert!(g[0].1.iter().any(|r| matches!(r, Row::Switch(Key::OpenAtLogin, "Open WinOriel at Login"))));
        let mut s = Settings::new(&Config::default());
        assert_eq!(value_of(&s.cfg, Key::OpenAtLogin), 0.0);
        s.set(Key::OpenAtLogin, 1.0, true);
        assert!(s.value(Key::OpenAtLogin) >= 0.5);
        s.set(Key::OpenAtLogin, 0.0, true);
        assert!(s.value(Key::OpenAtLogin) < 0.5);
        assert!(defaults_differing(&s.cfg).is_empty(), "Run-key state must not be written into Config or Reset to Defaults");
    }

    #[test]
    fn dock_gap_rounds_and_clamps() {
        let mut c = Config::default();
        assert_eq!(c.dock_gap, 6.0, "the default keeps the dock where it was");
        assert!(apply(&mut c, Key::DockGap, 0.4));
        assert_eq!(c.dock_gap, 0.0);
        assert!(apply(&mut c, Key::DockGap, 99.0));
        assert_eq!(c.dock_gap, config::DOCK_GAP.1);
    }

    #[test]
    fn every_key_has_an_id() {
        for (i, k) in ALL.iter().enumerate() {
            assert_eq!(id_of(*k), i as u32 + 1);
            assert_eq!(Settings::key_of(i as u32 + 1), Some(*k));
        }
        assert!(ALL.len() < ID_RESTART as usize);
    }

    /// Render General pane's login switch off/on (cargo test general_pane_snapshot -- --ignored --test-threads=1).
    /// Pure offscreen render under cfg(test): writes PNGs to target/ and never touches HKCU Run or config.json.
    #[test]
    #[ignore]
    fn general_pane_snapshot() {
        crate::i18n::set("zh-CN");
        for (on, file) in [(false, "settings_general_off"), (true, "settings_general_on")] {
            let mut s = Settings::new(&Config::default());
            s.pane = 6;
            s.set(Key::OpenAtLogin, if on { 1.0 } else { 0.0 }, true);
            let (w, h, px) = crate::flyout::snapshot(&mut s, 1.5);
            let path = format!(r"{}\target\{file}.png", env!("CARGO_MANIFEST_DIR"));
            assert!(crate::gfx::save_png(&path, w, h, &px));
        }
        crate::i18n::set("en");
    }

    /// Render the window to target/settings.png and settings_id.png (cargo test snapshot -- --ignored).
    #[test]
    #[ignore]
    fn snapshot() {
        for (lang, file) in [("en", "settings"), ("id", "settings_id"), ("zh-CN", "settings_zh_cn")] {
            crate::i18n::set(lang);
            let mut s = Settings::new(&Config::default());
            s.cfg.menu_bar = false; // show the restart state
            s.cfg.language = lang.into();
            let (w, h, px) = crate::flyout::snapshot(&mut s, 1.25);
            let path = format!(r"{}\target\{file}.png", env!("CARGO_MANIFEST_DIR"));
            assert!(crate::gfx::save_png(&path, w, h, &px));
            if crate::gfx::interface_fonts().len() > 1 {
                assert!(apply(&mut s.cfg, Key::InterfaceFont, 1.0));
                crate::gfx::set_interface_font(&s.cfg.interface_font);
                assert_eq!(crate::gfx::ui_face(), s.cfg.interface_font);
                let (_, _, alternate) = crate::flyout::snapshot(&mut s, 1.25);
                assert_ne!(alternate.as_slice(), px.as_slice(), "font selection should repaint Settings");
                crate::gfx::set_interface_font("auto");
            }
        }
        crate::i18n::set("en");
    }
}
