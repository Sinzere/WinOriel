//! Capsule taskbar geometry and painting: one dark pill for app icons, one for system status
//! (metrics plus the menu bar's status items).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use tiny_skia::{
    Color, FillRule, FilterQuality, LineCap, Paint, Path, PathBuilder, Pixmap, PixmapMut, PixmapPaint, Stroke,
    Transform,
};
use windows::core::PCWSTR;
use windows::Win32::UI::Shell::SHDefExtractIconW;
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, HICON};

use crate::gfx::{self, Font};
use crate::menubar::Net;
use crate::system_stats::{BatteryStatus, InputIcon, SystemStats};

/// Capsule height in DIPs; the corner radius is half of it, so both ends are full semicircles.
pub const CAPSULE_HEIGHT: f64 = 38.0;
/// Gap between the app capsule and the status capsule in DIPs.
pub const CAPSULE_GAP: f64 = 8.0;
/// Horizontal inset of an icon from the app capsule's rounded ends in DIPs.
pub const APPS_CAPSULE_PAD: f64 = 11.0;
/// App icon edge length inside the capsule in DIPs.
pub const CAPSULE_ICON: f64 = 22.0;
/// Gap between neighbouring app icons in DIPs.
pub const CAPSULE_ICON_GAP: f64 = 7.0;

/// Horizontal inset of the status content from either capsule end in DIPs. Sits well inside the
/// 24 DIP semicircular cap, so neither the icons nor the text enter the rounded ends.
const SIDE_PAD: f64 = 16.0;
const ICON_SIZE: f64 = 16.0;
const BATTERY_W: f64 = 22.0;
const ICON_GAP: f64 = 6.0;
const SEG_GAP: f64 = 10.0;
const CLOCK_GAP: f64 = 5.0;
const TEXT_SIZE: f64 = 13.0;
const GLYPH_PX: f64 = 15.0;
const VALUE_WEIGHT: i32 = 600;
const CLOCK_WEIGHT: i32 = 500;
/// Worst-case digit templates for the resource numbers. Their measured width fixes the resource
/// capsule's length so a changing reading never resizes the pill (and shifts the centered taskbar).
const CPU_WIDTH_SAMPLE: &str = "888%";
const MEM_WIDTH_SAMPLE: &str = "888% 888.8 GB";
/// The resource capsule is 1/8 shorter than the full worst-case layout; edge padding absorbs length changes.
const RESOURCE_LEN_FACTOR: f64 = 7.0 / 8.0;
/// Tight gap between the CPU and memory groups, matching the icon-to-text gap.
const RESOURCE_ITEM_GAP: f64 = ICON_GAP;
const VALUE_ALPHA: f32 = 0.95;
const CLOCK_DATE_ALPHA: f32 = 0.84;
const CLOCK_TIME_ALPHA: f32 = 0.95;
/// Room on each side of a clickable status item for its hover pill and hit test.
const SLOT_PAD: f64 = 5.0;
const NET_BANG: f64 = 5.0;

/// Which menu bar status items are enabled by config.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StatusOptions {
    pub tray: bool,
    pub ai: bool,
    pub battery_pct: bool,
}

/// A clickable item in the status capsule, mapped back to the menu bar extra it opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusSlot {
    Tray,
    ImeMode,
    KeyboardLayout,
    Ai,
    Battery,
    Wifi,
    Apps,
    Search,
    ControlCenter,
    Calendar,
    ShowDesktop,
}

/// What a status capsule click asks the app to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusAction {
    Flyout(crate::menubar::Extra),
    ToggleImeMode,
    OpenSettings,
    ShowDesktop,
}

impl StatusSlot {
    pub fn extra(self) -> Option<crate::menubar::Extra> {
        Some(match self {
            StatusSlot::ImeMode | StatusSlot::KeyboardLayout | StatusSlot::ControlCenter | StatusSlot::ShowDesktop => return None,
            StatusSlot::Tray => crate::menubar::Extra::Tray,
            StatusSlot::Ai => crate::menubar::Extra::Ai,
            StatusSlot::Battery => crate::menubar::Extra::Battery,
            StatusSlot::Wifi => crate::menubar::Extra::Wifi,
            StatusSlot::Apps => crate::menubar::Extra::Launchpad,
            StatusSlot::Search => crate::menubar::Extra::Spotlight,
            StatusSlot::Calendar => crate::menubar::Extra::Calendar,
        })
    }

    pub fn action(self) -> StatusAction {
        match self {
            StatusSlot::ImeMode => StatusAction::ToggleImeMode,
            StatusSlot::KeyboardLayout => StatusAction::Flyout(crate::menubar::Extra::KeyboardLayout),
            // The former Control Center slot now opens WinOriel's own Settings window.
            StatusSlot::ControlCenter => StatusAction::OpenSettings,
            StatusSlot::ShowDesktop => StatusAction::ShowDesktop,
            _ => StatusAction::Flyout(self.extra().unwrap()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum IconKind {
    Cpu,
    Memory,
    Battery,
    Tray,
    Ime,
    Ai,
    Wifi,
    Apps,
    Search,
    Cc,
    Clock,
    ShowDesktop,
}

struct Item {
    icon: IconKind,
    slot: Option<StatusSlot>,
    texts: Vec<String>,
    battery: Option<BatteryStatus>,
    ai: Option<(Option<f64>, bool)>,
    ime_icon: Option<InputIcon>,
    /// Slot is temporarily disabled (e.g. IME mode toggle unavailable while Quick Settings owns foreground).
    disabled: bool,
}



fn font(size: f64, weight: i32, dpi: f64) -> Font {
    Font { face: gfx::ui_face(), px: (size * dpi).round().max(1.0) as i32, weight }
}

fn glyph_font(size: f64, dpi: f64) -> Font {
    Font { face: gfx::ICONS, px: (size * dpi).round().max(1.0) as i32, weight: 400 }
}

fn text_width_dip(s: &str, f: Font, dpi: f64) -> f64 {
    gfx::smooth_text_width(s, f) / dpi
}

fn ai_badge() -> Option<(String, Option<f64>, bool)> {
    let s = crate::ai_usage::summary()?;
    if s.providers().next().is_none() {
        return None;
    }
    let rate = s.active_rate();
    let pct = s.worst_pct();
    let label = if let Some(r) = rate {
        crate::i18n::fmt!("{}/s", "{}/秒", crate::ai_usage::compact(r))
    } else {
        pct.map(|p| format!("{p:.0}%")).unwrap_or_default()
    };
    Some((label, pct, rate.is_some()))
}

fn battery_label(stats: &SystemStats, opts: &StatusOptions) -> String {
    match stats.battery.as_ref() {
        Some(b) if opts.battery_pct || (b.percent <= 20 && !b.plugged_in) => stats.battery_text().unwrap_or_default(),
        _ => String::new(),
    }
}

/// Computer resource usage items (CPU and memory), shown in their own capsule between the app and device capsules.
fn resource_items(stats: &SystemStats) -> Vec<Item> {
    let mut out = Vec::new();
    if let Some(text) = stats.cpu_text() {
        out.push(Item { icon: IconKind::Cpu, slot: None, texts: vec![text], battery: None, ai: None, ime_icon: None, disabled: false });
    }
    if let Some(text) = stats.memory_text() {
        out.push(Item { icon: IconKind::Memory, slot: None, texts: vec![text], battery: None, ai: None, ime_icon: None, disabled: false });
    }
    out
}

/// Device / menu-bar status items shown in the right-hand capsule.
fn items(stats: &SystemStats, opts: &StatusOptions, net: Net) -> Vec<Item> {
    let mut out = Vec::new();
    if opts.tray {
        out.push(Item { icon: IconKind::Tray, slot: Some(StatusSlot::Tray), texts: vec!["\u{E70E}".into()], battery: None, ai: None, ime_icon: None, disabled: false });
    }
    // Keep the 中/英 slot mounted even when conversion mode is unavailable (Quick Settings disables IME mode);
    // a disabled cross placeholder holds its exact width so following icons never shift.
    out.push(Item {
        icon: IconKind::Ime,
        slot: Some(StatusSlot::ImeMode),
        texts: vec![stats.input_method.mode.clone().unwrap_or_default()],
        battery: None,
        ai: None,
        ime_icon: None,
        disabled: stats.input_method.mode.is_none(),
    });
    out.push(Item {
        icon: IconKind::Ime,
        slot: Some(StatusSlot::KeyboardLayout),
        texts: vec![stats.input_method.layout.clone()],
        battery: None,
        ai: None,
        ime_icon: stats.input_method.icon.clone(),
        disabled: false,
    });
    if opts.ai {
        if let Some((label, pct, live)) = ai_badge() {
            out.push(Item { icon: IconKind::Ai, slot: Some(StatusSlot::Ai), texts: vec![label], battery: None, ai: Some((pct, live)), ime_icon: None, disabled: false });
        }
    }
    if let Some(b) = stats.battery.clone() {
        out.push(Item {
            icon: IconKind::Battery,
            slot: Some(StatusSlot::Battery),
            texts: vec![battery_label(stats, opts)],
            battery: Some(b),
            ai: None,
            ime_icon: None,
            disabled: false,
        });
    }
    let _ = net;
    out.push(Item { icon: IconKind::Wifi, slot: Some(StatusSlot::Wifi), texts: Vec::new(), battery: None, ai: None, ime_icon: None, disabled: false });
    out.push(Item { icon: IconKind::Apps, slot: Some(StatusSlot::Apps), texts: vec!["\u{F0E2}".into()], battery: None, ai: None, ime_icon: None, disabled: false });
    out.push(Item { icon: IconKind::Search, slot: Some(StatusSlot::Search), texts: vec!["\u{E721}".into()], battery: None, ai: None, ime_icon: None, disabled: false });
    out.push(Item { icon: IconKind::Cc, slot: Some(StatusSlot::ControlCenter), texts: Vec::new(), battery: None, ai: None, ime_icon: None, disabled: false });
    out.push(Item {
        icon: IconKind::Clock,
        slot: Some(StatusSlot::Calendar),
        texts: vec![stats.date_text(), stats.time_text()],
        battery: None,
        ai: None,
        ime_icon: None,
        disabled: false,
    });
    // Far-right slot, to the right of the clock/date, like the Windows taskbar's Show Desktop strip.
    out.push(Item { icon: IconKind::ShowDesktop, slot: Some(StatusSlot::ShowDesktop), texts: Vec::new(), battery: None, ai: None, ime_icon: None, disabled: false });
    out
}

/// Guard against invalid scale values from untrusted callers (config is already clamped).
pub fn norm_scale(scale: f64) -> f64 {
    if scale.is_finite() && scale > 0.0 { scale } else { 1.0 }
}

pub fn capsule_height(scale: f64) -> f64 {
    CAPSULE_HEIGHT * norm_scale(scale)
}

pub fn capsule_icon(scale: f64) -> f64 {
    CAPSULE_ICON * norm_scale(scale)
}

pub fn icon_gap(scale: f64) -> f64 {
    CAPSULE_ICON_GAP * norm_scale(scale)
}

pub fn apps_pad(scale: f64) -> f64 {
    APPS_CAPSULE_PAD * norm_scale(scale)
}

pub fn capsule_gap(scale: f64) -> f64 {
    CAPSULE_GAP * norm_scale(scale)
}

fn item_width(item: &Item, dpi: f64, scale: f64) -> f64 {
    let s = norm_scale(scale);
    match item.icon {
        IconKind::Cpu | IconKind::Memory => {
            let f = font(TEXT_SIZE * s, VALUE_WEIGHT, dpi);
            (ICON_SIZE + ICON_GAP) * s + item.texts.iter().map(|t| text_width_dip(t, f, dpi)).sum::<f64>()
        }
        IconKind::Battery => {
            let f = font(TEXT_SIZE * s, VALUE_WEIGHT, dpi);
            let text = item.texts.first().map(String::as_str).unwrap_or("");
            if text.is_empty() { BATTERY_W * s } else { (BATTERY_W + ICON_GAP) * s + text_width_dip(text, f, dpi) }
        }
        IconKind::Tray => {
            let f = glyph_font(11.0 * s, dpi);
            item.texts.iter().map(|t| text_width_dip(t, f, dpi)).sum()
        }
        IconKind::Ime => {
            if item.ime_icon.is_some() {
                ICON_SIZE * s
            } else {
                let f = font(TEXT_SIZE * s, 500, dpi);
                if item.disabled {
                    text_width_dip("中", f, dpi)
                } else {
                    item.texts.iter().map(|t| text_width_dip(t, f, dpi)).sum()
                }
            }
        }
        IconKind::Apps | IconKind::Search => {
            let f = glyph_font(GLYPH_PX * s, dpi);
            item.texts.iter().map(|t| text_width_dip(t, f, dpi)).sum()
        }
        IconKind::Ai => {
            let f = font(TEXT_SIZE * s, VALUE_WEIGHT, dpi);
            let text = item.texts.first().map(String::as_str).unwrap_or("");
            if text.is_empty() { 14.0 * s } else { 19.0 * s + text_width_dip(text, f, dpi) }
        }
        IconKind::Wifi => 17.0 * s,
        IconKind::Cc => 17.0 * s,
        IconKind::ShowDesktop => 14.0 * s,
        IconKind::Clock => {
            let f = font(TEXT_SIZE * s, CLOCK_WEIGHT, dpi);
            let mut w = 0.0;
            if let Some(date) = item.texts.first() {
                w += text_width_dip(date, f, dpi);
            }
            if let Some(time) = item.texts.get(1) {
                w += CLOCK_GAP * s + text_width_dip(time, f, dpi);
            }
            w
        }
    }
}

fn content_width(items: &[Item], dpi: f64, scale: f64) -> f64 {
    let s = norm_scale(scale);
    let mut w = 2.0 * SIDE_PAD * s;
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            w += SEG_GAP * s;
        }
        w += item_width(item, dpi, s);
    }
    w
}

/// Fixed width of the computer resource capsule in DIPs; zero when neither CPU nor memory is available.
/// Derived from the worst-case readings and shortened by 1/8: actual content is centered inside it,
/// so growing numbers eat into the symmetric edge gaps instead of resizing the pill.
pub fn resource_width(stats: &SystemStats, dpi: f64, scale: f64) -> f64 {
    let dpi = dpi.max(0.5);
    let s = norm_scale(scale);
    let list = resource_items(stats);
    if list.is_empty() {
        return 0.0;
    }
    let f = font(TEXT_SIZE * s, VALUE_WEIGHT, dpi);
    let mut full = 2.0 * SIDE_PAD * s + SEG_GAP * s * (list.len() - 1) as f64;
    for item in &list {
        let sample = if item.icon == IconKind::Cpu { CPU_WIDTH_SAMPLE } else { MEM_WIDTH_SAMPLE };
        full += (ICON_SIZE + ICON_GAP) * s + text_width_dip(sample, f, dpi);
    }
    (full * RESOURCE_LEN_FACTOR).max(capsule_height(s))
}

/// Width of the device status capsule in DIPs for `stats`.
pub fn status_width(stats: &SystemStats, opts: &StatusOptions, net: Net, dpi: f64, scale: f64) -> f64 {
    let dpi = dpi.max(0.5);
    content_width(&items(stats, opts, net), dpi, scale).max(capsule_height(scale))
}

/// Target item rectangles `(slot, left, width)` for every item in the status capsule, in capsule-local DIPs.
pub fn status_item_boxes(stats: &SystemStats, opts: &StatusOptions, net: Net, dpi: f64, scale: f64) -> Vec<(Option<StatusSlot>, f64, f64)> {
    let dpi = dpi.max(0.5);
    let s = norm_scale(scale);
    let mut out = Vec::new();
    let mut cx = SIDE_PAD * s;
    for item in items(stats, opts, net) {
        let w = item_width(&item, dpi, s);
        out.push((item.slot, cx, w));
        cx += w + SEG_GAP * s;
    }
    out
}

/// Target `(left, width)` of each resource capsule item, in capsule-local DIPs.
/// The metrics sit tightly together, centered in the fixed-width pill; only the edge gaps give way
/// when a reading gets longer.
pub fn resource_item_boxes(stats: &SystemStats, dpi: f64, scale: f64) -> Vec<(f64, f64)> {
    let dpi = dpi.max(0.5);
    let s = norm_scale(scale);
    let list = resource_items(stats);
    if list.is_empty() {
        return Vec::new();
    }
    let widths: Vec<f64> = list.iter().map(|it| item_width(it, dpi, s)).collect();
    let gap = RESOURCE_ITEM_GAP * s;
    let content: f64 = widths.iter().sum::<f64>() + gap * (list.len() - 1) as f64;
    let mut cx = ((resource_width(stats, dpi, s) - content) / 2.0).max(0.0);
    let mut out = Vec::with_capacity(list.len());
    for w in widths {
        out.push((cx, w));
        cx += w + gap;
    }
    out
}

/// Hit test over the (possibly animated) status item boxes currently on screen, so a click hits the drawn icon.
pub fn slot_at_in_boxes(boxes: &[(Option<StatusSlot>, f64, f64)], local_x: f64, scale: f64) -> Option<StatusSlot> {
    let pad = SLOT_PAD * norm_scale(scale);
    boxes
        .iter()
        .filter_map(|(s, x, w)| s.map(|slot| (slot, *x - pad, *w + pad * 2.0)))
        .find(|(_, x, w)| local_x >= *x && local_x < *x + *w)
        .map(|(slot, _, _)| slot)
}

/// Right edge (plus slot padding) of a slot's animated box, matching flyout anchoring under that slot.
pub fn slot_right_in_boxes(boxes: &[(Option<StatusSlot>, f64, f64)], want: StatusSlot, scale: f64) -> Option<f64> {
    boxes.iter().find(|(s, _, _)| *s == Some(want)).map(|(_, x, w)| x + w + SLOT_PAD * norm_scale(scale))
}

/// Clickable slot rectangles in capsule-local DIPs: (slot, left, width).
pub fn status_slots(stats: &SystemStats, opts: &StatusOptions, net: Net, dpi: f64, scale: f64) -> Vec<(StatusSlot, f64, f64)> {
    let pad = SLOT_PAD * norm_scale(scale);
    status_item_boxes(stats, opts, net, dpi, scale)
        .into_iter()
        .filter_map(|(s, x, w)| s.map(|s| (s, x - pad, w + pad * 2.0)))
        .collect()
}

fn fill(pm: &mut PixmapMut, path: &Path, tf: Transform, color: Color) {
    let mut paint = Paint::default();
    paint.anti_alias = true;
    paint.set_color(color);
    pm.fill_path(path, &paint, FillRule::Winding, tf, None);
}

fn stroke(pm: &mut PixmapMut, path: &Path, tf: Transform, color: Color, stroke: &Stroke) {
    let mut paint = Paint::default();
    paint.anti_alias = true;
    paint.set_color(color);
    pm.stroke_path(path, &paint, stroke, tf, None);
}

fn draw_text(
    pm: &mut PixmapMut,
    origin: Transform,
    text: &str,
    f: Font,
    x: f64,
    cy: f32,
    dpi: f32,
    opacity: f32,
    theme: CapsuleTheme,
) {
    if text.is_empty() {
        return;
    }
    let pix = if theme.light_fg {
        gfx::smooth_text(text, f)
    } else {
        gfx::text_ex(text, f, theme.fg)
    };
    let Some(pix) = pix else { return };
    let y = cy - pix.height() as f32 / dpi / 2.0;
    let tf = origin.pre_translate(x as f32, y).pre_scale(1.0 / dpi, 1.0 / dpi);
    let pp = PixmapPaint { opacity, quality: FilterQuality::Bilinear, ..Default::default() };
    pm.draw_pixmap(0, 0, pix.as_ref(), &pp, tf, None);
}

type ImeIconCache = HashMap<(String, i32, u32), Option<Rc<Pixmap>>>;

fn ime_icon_pixmap(icon: &InputIcon, px: u32) -> Option<Rc<Pixmap>> {
    thread_local! {
        static CACHE: RefCell<ImeIconCache> = RefCell::new(HashMap::new());
    }
    let key = (icon.file.to_ascii_lowercase(), icon.index, px);
    if let Some(hit) = CACHE.with(|c| c.borrow().get(&key).cloned()) {
        return hit;
    }
    let pm = load_ime_icon(icon, px).map(Rc::new);
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() >= 64 {
            c.clear();
        }
        c.insert(key, pm.clone());
    });
    pm
}

fn load_ime_icon(icon: &InputIcon, px: u32) -> Option<Pixmap> {
    let px = px.clamp(1, 256);
    let w = crate::shell::wide(&icon.file);
    let mut hicon = HICON::default();
    let result = unsafe { SHDefExtractIconW(PCWSTR(w.as_ptr()), icon.index, 0, Some(&mut hicon), None, px) };
    if hicon.0.is_null() {
        return None;
    }
    let image = result.ok().ok().and_then(|_| gfx::icon_pixmap(hicon, px));
    unsafe {
        let _ = DestroyIcon(hicon);
    }
    image
}

fn draw_ime_icon(pm: &mut PixmapMut, origin: Transform, left: f32, cy: f32, icon: &InputIcon, dpi: f64, scale: f64) {
    let edge = ICON_SIZE * norm_scale(scale);
    let px = (edge * dpi).round().max(1.0) as u32;
    let Some(pix) = ime_icon_pixmap(icon, px) else { return };
    let top = cy - (edge / 2.0) as f32;
    let tf = origin.pre_translate(left, top).pre_scale(1.0 / dpi as f32, 1.0 / dpi as f32);
    let pp = PixmapPaint { opacity: VALUE_ALPHA, quality: FilterQuality::Bilinear, ..Default::default() };
    pm.draw_pixmap(0, 0, pix.as_ref().as_ref(), &pp, tf, None);
}

#[derive(Clone, Copy)]
struct IconScale {
    sc: f32,
    theme: CapsuleTheme,
}

impl IconScale {
    fn new(theme: CapsuleTheme, _dpi: f64) -> Self {
        let s = norm_scale(theme.scale);
        Self { sc: s as f32, theme }
    }
}

fn draw_icon(pm: &mut PixmapMut, tf: Transform, left: f32, cy: f32, item: &Item, net: Net, is: IconScale) {
    // Draw all shapes in base (unscaled) offsets from the slot's left-center; the transform applies `scale` to both
    // geometry and stroke widths, so the vector details never drift from their 1.0 layout.
    let sc = is.sc;
    let tf = tf.pre_translate(left, cy).pre_scale(sc, sc);
    let left = 0.0f32;
    let cy = 0.0f32;
    let cx = left + (ICON_SIZE / 2.0) as f32;
    let top = cy - (ICON_SIZE / 2.0) as f32;
    let white = is.theme.fg_color(246);
    match item.icon {
        IconKind::Cpu => {
            let blue = Color::from_rgba8(255, 132, 10, 255); // RGB (10, 132, 255)
            if let Some(tile) = gfx::rrect(left, top, ICON_SIZE as f32, ICON_SIZE as f32, 4.5) {
                fill(pm, &tile, tf, blue);
            }
            let st = Stroke { width: 1.35, line_cap: LineCap::Round, ..Default::default() };
            if let Some(chip) = gfx::rrect(cx - 3.3, cy - 3.3, 6.6, 6.6, 1.2) {
                stroke(pm, &chip, tf, white, &st);
            }
            if let Some(dot) = gfx::rrect(cx - 1.0, cy - 1.0, 2.0, 2.0, 0.6) {
                fill(pm, &dot, tf, white);
            }
        }
        IconKind::Memory => {
            let purple = Color::from_rgba8(222, 82, 175, 255); // RGB (175, 82, 222)
            if let Some(tile) = gfx::rrect(left, top, ICON_SIZE as f32, ICON_SIZE as f32, 4.5) {
                fill(pm, &tile, tf, purple);
            }
            for i in 0..3 {
                let bx = left + 4.675 + i as f32 * 2.45;
                if let Some(bar) = gfx::rrect(bx, cy - 3.4, 1.75, 6.8, 0.85) {
                    fill(pm, &bar, tf, white);
                }
            }
        }
        IconKind::Battery => {
            // Windows 11 taskbar battery: horizontal outline, terminal nub, proportional fill and a bolt when charging.
            let (bw, bh) = (19.0, 12.0);
            let (bx, by) = (left, cy - bh / 2.0);
            let st = Stroke { width: 1.35, line_cap: LineCap::Round, line_join: tiny_skia::LineJoin::Round, ..Default::default() };
            if let Some(outline) = gfx::rrect(bx + 0.7, by + 0.7, bw - 1.4, bh - 1.4, 2.4) {
                stroke(pm, &outline, tf, is.theme.fg_color(0xC8), &st);
            }
            if let Some(nub) = gfx::rrect(bx + bw + 0.2, cy - 2.1, 2.0, 4.2, 1.0) {
                fill(pm, &nub, tf, is.theme.fg_color(0xC8));
            }
            if let Some(b) = &item.battery {
                let pct = f32::from(b.percent.min(100)) / 100.0;
                let iw = ((bw - 5.0) * pct).max(if pct > 0.0 { 1.5 } else { 0.0 });
                let color = if b.charging {
                    Color::from_rgba8(0x59, 0xC7, 0x34, 255) // Windows charging green
                } else if b.percent <= 10 && !b.plugged_in {
                    Color::from_rgba8(0x3A, 0x45, 0xFF, 255)
                } else if b.percent <= 20 && !b.plugged_in {
                    Color::from_rgba8(0x0A, 0x9F, 0xFF, 255)
                } else {
                    is.theme.fg_color(0xF0)
                };
                if iw > 0.05 {
                    if let Some(level) = gfx::rrect(bx + 2.5, by + 2.5, iw, bh - 5.0, 1.2) {
                        fill(pm, &level, tf, color);
                    }
                }
                if b.plugged_in {
                    let (cx0, cy0) = (bx + bw / 2.0, cy);
                    let mut pb = PathBuilder::new();
                    pb.move_to(cx0 + 1.0, cy0 - 4.8);
                    pb.line_to(cx0 - 2.4, cy0 + 0.6);
                    pb.line_to(cx0 - 0.2, cy0 + 0.6);
                    pb.line_to(cx0 - 1.0, cy0 + 4.8);
                    pb.line_to(cx0 + 2.4, cy0 - 0.6);
                    pb.line_to(cx0 + 0.2, cy0 - 0.6);
                    pb.close();
                    if let Some(bolt) = pb.finish() {
                        fill(pm, &bolt, tf, is.theme.fg_color(255));
                    }
                }
            }
        }
        IconKind::Clock => {}
        IconKind::Ai => {
            if let Some((pct, live)) = item.ai {
                draw_ai_ring(pm, tf, (left + 7.0, cy, 6.0), pct, live, is.theme);
            }
        }
        IconKind::Wifi => draw_net(pm, tf, left, cy, net, is),
        IconKind::Cc => draw_gear(pm, tf, left, cy, is.theme),
        IconKind::ShowDesktop => {
            // Crisp white ring centred in the 14 DIP slot (local base coords under the icon transform).
            let st = Stroke { width: 1.5, line_cap: LineCap::Round, ..Default::default() };
            if let Some(ring) = PathBuilder::from_circle(7.0, cy, 5.5) {
                stroke(pm, &ring, tf, white, &st);
            }
        }
        IconKind::Tray | IconKind::Ime | IconKind::Apps | IconKind::Search => {}
    }
}

fn draw_ai_ring(pm: &mut PixmapMut, tf: Transform, (cx, cy, r): (f32, f32, f32), pct: Option<f64>, live: bool, theme: CapsuleTheme) {
    let ring = |pm: &mut PixmapMut, from: f32, to: f32, color: Color| {
        let mut pb = PathBuilder::new();
        let n = ((to - from) / 0.12).ceil().max(2.0) as usize;
        for i in 0..=n {
            let t = from + (to - from) * i as f32 / n as f32;
            let (x, y) = (cx + r * t.sin(), cy - r * t.cos());
            if i == 0 { pb.move_to(x, y); } else { pb.line_to(x, y); }
        }
        if let Some(p) = pb.finish() {
            let st = Stroke { width: 1.8, line_cap: LineCap::Round, ..Default::default() };
            stroke(pm, &p, tf, color, &st);
        }
    };
    let tau = std::f32::consts::TAU;
    ring(pm, 0.0, tau, theme.fg_color(0x55));
    if let Some(p) = pct.filter(|p| *p > 0.0) {
        let (r_, g, b) = crate::fly_ai::level(p);
        ring(pm, 0.0, tau * (p.min(100.0) / 100.0) as f32, Color::from_rgba8(b, g, r_, 255));
    }
    if live {
        if let Some(c) = PathBuilder::from_circle(cx, cy, 2.2) {
            fill(pm, &c, tf, theme.fg_color(0xF0));
        }
    }
}

fn draw_net(pm: &mut PixmapMut, tf: Transform, left: f32, cy: f32, net: Net, is: IconScale) {
    let (w, h) = (17.0, 12.5);
    let y = cy - h / 2.0;
    let theme = is.theme;
    match net {
        Net::Wired => draw_glyph_shape(pm, tf, "\u{E839}", left, cy, theme),
        Net::Wifi(b) => draw_wifi(pm, tf, left, y, w, h, b, false, theme),
        Net::WifiLimited => {
            draw_wifi(pm, tf, left, y, w, h, 0, true, theme);
            draw_bang(pm, tf, left + w + (NET_BANG * 0.55) as f32, y, h, theme);
        }
        Net::WiredLimited => {
            draw_glyph_shape(pm, tf, "\u{E839}", left, cy, theme);
            draw_bang(pm, tf, left + w + (NET_BANG * 0.55) as f32, y, h, theme);
        }
        Net::Off => draw_wifi_slashed(pm, tf, left, y, w, h, theme),
    }
}

fn draw_glyph_shape(pm: &mut PixmapMut, tf: Transform, ch: &str, x: f32, cy: f32, theme: CapsuleTheme) {
    // Rasterized at the scaled physical pixel size and drawn through the base-DIP transform so it stays crisp.
    let px = (30.0 * norm_scale(theme.scale)).round().max(1.0) as i32;
    let font = Font { face: gfx::ICONS, px, weight: 400 };
    let pix = if theme.light_fg { gfx::smooth_text(ch, font) } else { gfx::text_ex(ch, font, theme.fg) };
    let Some(pix) = pix else { return };
    let s = 15.0 / pix.height() as f32;
    pm.draw_pixmap(0, 0, pix.as_ref(), &PixmapPaint::default(), tf.pre_translate(x, cy - 7.5).pre_scale(s, s), None);
}

fn draw_wifi(pm: &mut PixmapMut, tf: Transform, x: f32, y: f32, w: f32, h: f32, bars: u8, off: bool, theme: CapsuleTheme) {
    // Windows 11 Wi-Fi: three concentric arcs over the dot, with missing bars dimmed.
    let (cx, cy) = (x + w / 2.0, y + h * 0.92);
    let width = (h * 0.15).max(1.2);
    let st = Stroke { width, line_cap: LineCap::Round, ..Default::default() };
    let s45 = std::f32::consts::FRAC_1_SQRT_2;
    for i in 1..=3u8 {
        let r = h * (0.06 + 0.29 * i as f32);
        let (x0, y0, x1) = (cx - r * s45, cy - r * s45, cx + r * s45);
        let k = 0.5523 * r;
        let mut pb = PathBuilder::new();
        pb.move_to(x0, y0);
        pb.cubic_to(x0 + k * s45, y0 - k * s45, x1 - k * s45, y0 - k * s45, x1, y0);
        let lit = !off && bars >= i;
        if let Some(p) = pb.finish() {
            stroke(pm, &p, tf, theme.fg_color(if lit { 255 } else { 0x4D }), &st);
        }
    }
    let dot = (h * 0.11).max(1.2);
    if let Some(c) = PathBuilder::from_circle(cx, cy - dot, dot) {
        fill(pm, &c, tf, theme.fg_color(if !off && bars >= 1 { 255 } else { 0x4D }));
    }
}

fn draw_wifi_slashed(pm: &mut PixmapMut, tf: Transform, x: f32, y: f32, w: f32, h: f32, theme: CapsuleTheme) {
    draw_wifi(pm, tf, x, y, w, h, 0, true, theme);
    let width = (h * 0.14).max(1.2);
    let st = Stroke { width, line_cap: LineCap::Round, ..Default::default() };
    let (cx, s) = (x + w / 2.0, h * 0.45);
    let mut pb = PathBuilder::new();
    pb.move_to(cx - s, y + h * 0.02);
    pb.line_to(cx + s, y + h * 1.0);
    if let Some(p) = pb.finish() {
        stroke(pm, &p, tf, theme.fg_color(255), &st);
    }
}

fn draw_bang(pm: &mut PixmapMut, tf: Transform, x: f32, y: f32, h: f32, theme: CapsuleTheme) {
    let width = (h * 0.16).max(1.4);
    let st = Stroke { width, line_cap: LineCap::Round, ..Default::default() };
    let mut pb = PathBuilder::new();
    pb.move_to(x, y + h * 0.12);
    pb.line_to(x, y + h * 0.58);
    if let Some(p) = pb.finish() {
        stroke(pm, &p, tf, theme.fg_color(255), &st);
    }
    if let Some(c) = PathBuilder::from_circle(x, y + h * 0.86, width * 0.62) {
        fill(pm, &c, tf, theme.fg_color(255));
    }
}

fn draw_disabled_cross(pm: &mut PixmapMut, origin: Transform, cx: f32, cy: f32, theme: CapsuleTheme) {
    // Soft "temporarily disabled" cross drawn with round vector strokes so it is crisp at any DPI.
    let s = norm_scale(theme.scale) as f32;
    let st = Stroke { width: 1.6 * s, line_cap: LineCap::Round, ..Default::default() };
    let col = theme.fg_color(0xA8);
    let r = 4.6 * s;
    for (x0, y0, x1, y1) in [(cx - r, cy - r, cx + r, cy + r), (cx - r, cy + r, cx + r, cy - r)] {
        let mut pb = PathBuilder::new();
        pb.move_to(x0, y0);
        pb.line_to(x1, y1);
        if let Some(p) = pb.finish() {
            stroke(pm, &p, origin, col, &st);
        }
    }
}

fn draw_gear(pm: &mut PixmapMut, tf: Transform, x: f32, cy: f32, theme: CapsuleTheme) {
    // Segoe Fluent Icons gear centred in the 17 DIP slot (same visual size as neighbouring icons).
    let font = Font { face: gfx::ICONS, px: (30.0 * norm_scale(theme.scale)).round().max(1.0) as i32, weight: 400 };
    let pix = if theme.light_fg { gfx::smooth_text("\u{E713}", font) } else { gfx::text_ex("\u{E713}", font, theme.fg) };
    let Some(pix) = pix else { return };
    let s = 15.0 / pix.height() as f32;
    let w = pix.width() as f32 * s;
    let gx = x + (17.0 - w) / 2.0;
    let paint = PixmapPaint { opacity: 0.96, ..Default::default() };
    pm.draw_pixmap(0, 0, pix.as_ref(), &paint, tf.pre_translate(gx, cy - 7.5).pre_scale(s, s), None);
}

/// Perceived brightness (0..1) of an sRGB colour using Rec.601 luma weights.
pub fn rel_luminance(rgb: (u8, u8, u8)) -> f32 {
    (0.299 * f32::from(rgb.0) + 0.587 * f32::from(rgb.1) + 0.114 * f32::from(rgb.2)) / 255.0
}

/// Whether foreground text/icons should be light on a background of this effective luminance.
pub fn light_fg_for_lum(lum: f32) -> bool {
    lum < 0.5
}

/// Subsampled average luminance of a pixmap (bytes are BGRA on the dock surface).
pub fn pixmap_lum(pm: &Pixmap) -> f32 {
    let d = pm.data();
    if d.is_empty() {
        return 0.5;
    }
    let mut sum = 0u64;
    let mut n = 0u64;
    for px in d.chunks_exact(4).step_by(31) {
        let (b, g, r) = (px[0] as u64, px[1] as u64, px[2] as u64);
        sum += (299 * r + 587 * g + 114 * b) / 1000;
        n += 1;
    }
    (sum as f32 / n.max(1) as f32) / 255.0
}

/// Capsule plate theme: solid fill or glass already painted by the dock, plus foreground colour.
#[derive(Clone, Copy)]
pub struct CapsuleTheme {
    pub glass: bool,
    pub bg: (u8, u8, u8),
    pub alpha: f32,
    pub fg: (u8, u8, u8),
    pub light_fg: bool,
    pub scale: f64,
}

impl Default for CapsuleTheme {
    fn default() -> Self {
        // Matches the classic near-black pill: RGB (9, 10, 12) at ~91% alpha, white text.
        Self { glass: false, bg: (9, 10, 12), alpha: 0.91, fg: (255, 255, 255), light_fg: true, scale: 1.0 }
    }
}

impl CapsuleTheme {
    /// `Color` for the BGRA surface: bytes come out BGRA.
    pub fn fg_color(self, alpha: u8) -> Color {
        Color::from_rgba8(self.fg.2, self.fg.1, self.fg.0, alpha)
    }
}

/// Style shared by capsule plates and the bubble flyouts/menus attached to them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlateStyle {
    pub glass: bool,
    pub bg: (u8, u8, u8),
    pub alpha: f32,
    pub tint_a: f32,
    pub fg: (u8, u8, u8),
    pub light_fg: bool,
    pub scale: f64,
}



impl Default for PlateStyle {
    fn default() -> Self {
        Self { glass: false, bg: (9, 10, 12), alpha: 0.91, tint_a: 0.0, fg: (255, 255, 255), light_fg: true, scale: 1.0 }
    }
}

impl From<PlateStyle> for CapsuleTheme {
    fn from(s: PlateStyle) -> Self {
        Self { glass: s.glass, bg: s.bg, alpha: s.alpha, fg: s.fg, light_fg: s.light_fg, scale: s.scale }
    }
}

/// Source-over blend of an sRGB `rgb` tint with `alpha` (0..1) onto premultiplied BGRA pixels.
pub fn composite_tint(data: &mut [u8], rgb: (u8, u8, u8), alpha: f32) {
    let pa = (alpha.clamp(0.0, 1.0) * 255.0).round() as u32;
    if pa == 0 {
        return;
    }
    let inv = 255 - pa;
    for px in data.chunks_exact_mut(4) {
        px[0] = (px[0] as u32 * inv / 255 + rgb.2 as u32 * pa / 255).min(255) as u8;
        px[1] = (px[1] as u32 * inv / 255 + rgb.1 as u32 * pa / 255).min(255) as u8;
        px[2] = (px[2] as u32 * inv / 255 + rgb.0 as u32 * pa / 255).min(255) as u8;
    }
}

/// Screen-px rectangle and pill corner radius of the capsule a bubble attaches to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BubbleAnchor {
    pub left_px: i32,
    pub right_px: i32,
    pub top_px: i32,
    pub radius_dip: f32,
}

impl BubbleAnchor {
    pub fn width_dip(self, dpi: f32) -> f32 {
        (self.right_px - self.left_px).max(1) as f32 / dpi
    }
}

pub const BUBBLE_R_TOP: f32 = 22.0;

static BUBBLE_STYLE: std::sync::Mutex<PlateStyle> = std::sync::Mutex::new(PlateStyle {
    glass: false, bg: (9, 10, 12), alpha: 0.91, tint_a: 0.0,
    fg: (255, 255, 255), light_fg: true, scale: 1.0,
});

pub fn publish_bubble_style(style: PlateStyle) {
    *BUBBLE_STYLE.lock().unwrap() = style;
}

pub fn bubble_style() -> PlateStyle {
    *BUBBLE_STYLE.lock().unwrap()
}

/// Capture the screen region behind a bubble once and pre-tint the blurred result (matching the
/// capsule glass blur and tint) so subsequent bubble repaints are pure integer blits.
pub fn build_bubble_glass(region: windows::Win32::Foundation::RECT, dpi: f32, style: PlateStyle) -> Option<(windows::Win32::Foundation::RECT, std::sync::Arc<Pixmap>)> {
    let w = (region.right - region.left).max(1) as u32;
    let h = (region.bottom - region.top).max(1) as u32;
    if w < 8 || h < 8 {
        return None;
    }
    let mut p = gfx::capture_screen(region.left, region.top, w, h)?;
    gfx::blur(&mut p, 18.0 * dpi / 1.5);
    composite_tint(p.data_mut(), style.bg, style.tint_a);
    Some((region, std::sync::Arc::new(p)))
}

/// Generous capture region around a bubble so small capsule moves/resizes reuse the same blurred
/// background without recapturing (which would also capture the bubble window itself).
pub fn build_bubble_glass_area(anchor: BubbleAnchor, top_px: i32, bottom_px: i32, dpi: f32, style: PlateStyle) -> Option<(windows::Win32::Foundation::RECT, std::sync::Arc<Pixmap>)> {
    let pad_x = (92.0 * dpi) as i32;
    let region = windows::Win32::Foundation::RECT {
        left: anchor.left_px - pad_x,
        top: (top_px - (24.0 * dpi) as i32).max(0),
        right: anchor.right_px + pad_x,
        bottom: bottom_px + (32.0 * dpi) as i32,
    };
    build_bubble_glass(region, dpi, style)
}

pub fn bubble_glass_covers(src: &(windows::Win32::Foundation::RECT, std::sync::Arc<Pixmap>), anchor: BubbleAnchor, top_px: i32, bottom_px: i32) -> bool {
    let r = src.0;
    r.left <= anchor.left_px && r.right >= anchor.right_px && r.top <= top_px && r.bottom >= bottom_px
}

/// Bubble path in destination-window DIPs. Bottom flat segment sits at `cap_top + overlap`; the side
/// fillets curve smoothly down to the capsule's midline (`cap_top + r_cap`) where outer sides meet it.
pub fn bubble_path(x: f32, y: f32, w: f32, cap_top: f32, r_cap: f32, r_top: f32, overlap: f32) -> Option<Path> {
    let r_cap = r_cap.min(w / 2.0).max(1.0);
    let r_top = r_top.min(w / 2.0);
    let y_flat = (cap_top + overlap).min(cap_top + r_cap - 0.5);
    let y_tip = cap_top + r_cap;
    let dh = (y_tip - y_flat).max(1.0);
    let (l, r) = (x, x + w);
    let mut pb = PathBuilder::new();
    pb.move_to(l + r_top, y);
    pb.line_to(r - r_top, y);
    pb.quad_to(r, y, r, y + r_top);
    pb.line_to(r, y_tip);
    pb.cubic_to(r, y_flat + dh * 0.45, r - r_cap * 0.55, y_flat, r - r_cap, y_flat);
    pb.line_to(l + r_cap, y_flat);
    pb.cubic_to(l + r_cap * 0.55, y_flat, l, y_flat + dh * 0.45, l, y_tip);
    pb.line_to(l, y + r_top);
    pb.quad_to(l, y, l + r_top, y);
    pb.close();
    pb.finish()
}

/// Paint frosted glass (straight sample of the shared blurred strip + `rgb` tint at `tint_a`) inside
/// `path_win` (already in `pm` pixel coordinates). Used by both capsule plates and attached bubbles so
/// overlapping glass pixels are bit-identical. `dst_origin` is screen px of `pm`'s pixel (0, 0).
pub fn paint_glass_into(
    pm: &mut PixmapMut,
    path_win: &Path,
    rgb: (u8, u8, u8),
    tint_a: f32,
    behind: Option<(windows::Win32::Foundation::RECT, &Pixmap)>,
    dst_origin: (f32, f32),
) -> bool {
    if let Some((region, src)) = behind {
        if let Some(mut mask) = tiny_skia::Mask::new(pm.width(), pm.height()) {
            mask.fill_path(path_win, FillRule::Winding, true, Transform::identity());
            // Integer pixel shift (no resampling): exact texel copy from the blurred strip.
            let dx = region.left - dst_origin.0.round() as i32;
            let dy = region.top - dst_origin.1.round() as i32;
            let srcp: &Pixmap = src;
            pm.draw_pixmap(dx, dy, srcp.as_ref(), &PixmapPaint { quality: FilterQuality::Nearest, ..Default::default() }, Transform::identity(), Some(&mask));
            let pa = (tint_a.clamp(0.0, 1.0) * 255.0).round() as u8;
            if pa > 0 {
                let mut paint = Paint::default();
                paint.set_color(Color::from_rgba8(rgb.2, rgb.1, rgb.0, pa));
                pm.fill_path(path_win, &paint, FillRule::Winding, Transform::identity(), None);
            }
            return true;
        }
    }
    false
}

#[derive(Clone)]
pub struct BubblePaint {
    pub style: PlateStyle,
    pub x_dip: f32,
    pub y_dip: f32,
    pub w_dip: f32,
    /// Capsule top line position in the same window-DIP space as `y_dip`.
    pub cap_top_dip: f32,
    pub r_cap_dip: f32,
    pub overlap_dip: f32,
    /// Screen px position of the destination pixmap's pixel (0, 0).
    pub win_screen_x: f32,
    pub win_screen_y: f32,
    /// Pre-tinted, pre-blurred background captured once for this bubble (screen rect + pixels).
    pub glass_src: Option<(windows::Win32::Foundation::RECT, std::sync::Arc<Pixmap>)>,
}

/// Paint the bubble's shadow and background (matching the capsule's solid or glass look) into `pm`
/// at the `scale` DPI transform, returning the bubble path in window pixel coordinates.
pub fn paint_bubble_bg(pm: &mut PixmapMut, tf: Transform, p: &BubblePaint, shadow: bool) -> Option<Path> {
    let path_local = bubble_path(p.x_dip, p.y_dip, p.w_dip, p.cap_top_dip, p.r_cap_dip, BUBBLE_R_TOP, p.overlap_dip)?;
    let path_win = path_local.clone().transform(tf)?;
    let s = tf.sx;
    if shadow {
        // Clip the shadow above the capsule's top edge so the bubble casts no shadow onto its own capsule.
        if let Some(mut smask) = tiny_skia::Mask::new(pm.width(), pm.height()) {
            let limit_y = (p.cap_top_dip * tf.sy).round().max(0.0);
            if let Some(r) = tiny_skia::Rect::from_xywh(0.0, 0.0, pm.width() as f32, limit_y) {
                smask.fill_path(&PathBuilder::from_rect(r), FillRule::Winding, true, Transform::identity());
            }
            // Feather the mask's bottom edge so there is no hard horizontal shadow cut line at the seam.
            let fade_px = 16.0 * s;
            let w_px = smask.width();
            let h_px = smask.height();
            let smd = smask.data_mut();
            for y in 0..(limit_y as u32).min(h_px) {
                let yf = y as f32 + 0.5;
                let factor = ((limit_y - yf) / fade_px).clamp(0.0, 1.0);
                if factor < 1.0 {
                    let row = &mut smd[(y * w_px) as usize..((y + 1) * w_px) as usize];
                    for v in row {
                        *v = (*v as f32 * factor).round() as u8;
                    }
                }
            }
            let base = tf.pre_translate(0.0, 4.0);
            if let Some(sp) = path_local.clone().transform(base) {
                if let Some((sh, ox, oy)) = gfx::shadow(&sp, 12.0 * s, (0, 0, 0, 0x70)) {
                    pm.draw_pixmap(ox.round() as i32, oy.round() as i32, sh.as_ref(), &PixmapPaint::default(), Transform::identity(), Some(&smask));
                }
            }
        }
    }
    // Clear shadow under the bubble itself so translucent fills don't darken.
    let clear = Paint { blend_mode: tiny_skia::BlendMode::Clear, anti_alias: true, ..Default::default() };
    pm.fill_path(&path_win, &clear, FillRule::Winding, Transform::identity(), None);

    if p.style.glass {
        if let Some((region, src)) = &p.glass_src {
            if (region.top as f32) <= (p.win_screen_y + p.y_dip * tf.sy) + 2.0 {
                // `src` is already tinted for this style: blit straight through the bubble mask.
                let mut mask = tiny_skia::Mask::new(pm.width(), pm.height())?;
                mask.fill_path(&path_win, FillRule::Winding, true, Transform::identity());
                let dx = region.left - p.win_screen_x.round() as i32;
                let dy = region.top - p.win_screen_y.round() as i32;
                let srcp: &Pixmap = src;
                pm.draw_pixmap(dx, dy, srcp.as_ref(), &PixmapPaint { quality: tiny_skia::FilterQuality::Nearest, ..Default::default() }, Transform::identity(), Some(&mask));
                return Some(path_win);
            }
        }
        let base_a = (p.style.tint_a.max(0.68) * 255.0).round().clamp(0.0, 255.0) as u8;
        let mut paint = Paint { anti_alias: true, ..Default::default() };
        paint.set_color(Color::from_rgba8(p.style.bg.2, p.style.bg.1, p.style.bg.0, base_a));
        pm.fill_path(&path_win, &paint, FillRule::Winding, Transform::identity(), None);
        return Some(path_win);
    }
    let a = (p.style.alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    let mut paint = Paint { anti_alias: true, ..Default::default() };
    paint.set_color(Color::from_rgba8(p.style.bg.2, p.style.bg.1, p.style.bg.0, a));
    pm.fill_path(&path_win, &paint, FillRule::Winding, Transform::identity(), None);
    Some(path_win)
}

/// Paint the solid capsule background for `[x, y, w, h]` in DIPs through `base`. In glass mode the
/// frosted backdrop is painted by `dock` beforehand and this only adds a thin rim.
pub fn draw_capsule(pm: &mut PixmapMut, base: Transform, x: f32, y: f32, w: f32, h: f32, theme: CapsuleTheme) {
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let Some(pill) = gfx::rrect(x, y, w, h, h / 2.0) else { return };
    if !theme.glass {
        let a = (theme.alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
        fill(pm, &pill, base, Color::from_rgba8(theme.bg.2, theme.bg.1, theme.bg.0, a));
    } else {
        let st = Stroke { width: 1.0, ..Default::default() };
        let rim = if theme.light_fg { Color::from_rgba8(255, 255, 255, 0x28) } else { Color::from_rgba8(0, 0, 0, 0x18) };
        stroke(pm, &pill, base, rim, &st);
    }
}

/// Paint the computer resource capsule (CPU and memory) at `(x, y)` in DIPs.
#[derive(Clone, Copy)]
pub struct CapsuleRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub struct StatusCapsulePaint<'a> {
    pub rect: CapsuleRect,
    pub stats: &'a SystemStats,
    pub opts: &'a StatusOptions,
    pub net: Net,
    pub dpi: f64,
    pub theme: CapsuleTheme,
    pub hover: Option<StatusSlot>,
    pub pos: &'a [(f64, f64)],
}

pub fn draw_resource_capsule(pm: &mut PixmapMut, base: Transform, rect: CapsuleRect, stats: &SystemStats, dpi: f64, pos: &[(f64, f64)], theme: CapsuleTheme) {
    let CapsuleRect { x, y, w: pill_w, h } = rect;
    let dpi = dpi.max(0.5);
    let s = norm_scale(theme.scale);
    let list = resource_items(stats);
    if list.is_empty() {
        return;
    }
    draw_capsule(pm, base, x, y, pill_w, h, theme);
    let origin = base.pre_translate(x, y);
    let cy = h / 2.0;
    let dpi32 = dpi as f32;
    let fallback;
    let boxes: &[(f64, f64)] = if pos.len() == list.len() {
        pos
    } else {
        fallback = resource_item_boxes(stats, dpi, s);
        &fallback
    };
    let is = IconScale::new(theme, dpi);
    for (i, item) in list.iter().enumerate() {
        let (cx, w) = boxes[i];
        draw_icon(pm, origin, cx as f32, cy, item, Net::Off, is);
        let f = font(TEXT_SIZE * s, VALUE_WEIGHT, dpi);
        let right = cx + w;
        for text in &item.texts {
            // Right-align inside the reserved slot: the number's end stays pinned even when its glyphs change.
            let tx = right - text_width_dip(text, f, dpi);
            draw_text(pm, origin, text, f, tx, cy, dpi32, VALUE_ALPHA, theme);
        }
    }
}

/// Paint the device status capsule with the given pill rect and currently displayed (animated) item positions.
pub fn draw_status_capsule(pm: &mut PixmapMut, base: Transform, p: &StatusCapsulePaint<'_>) {
    let StatusCapsulePaint { rect: CapsuleRect { x, y, w: pill_w, h }, stats, opts, net: nets, dpi, theme, hover, pos } = *p;
    let dpi = dpi.max(0.5);
    let s = norm_scale(theme.scale);
    draw_capsule(pm, base, x, y, pill_w, h, theme);

    let list = items(stats, opts, nets);
    let origin = base.pre_translate(x, y);
    let cy = h / 2.0;
    let dpi32 = dpi as f32;
    let fallback;
    let boxes: &[(f64, f64)] = if pos.len() == list.len() {
        pos
    } else {
        fallback = status_item_boxes(stats, opts, nets, dpi, s).into_iter().map(|(_, ix, iw)| (ix, iw)).collect::<Vec<_>>();
        &fallback
    };

    let is = IconScale::new(theme, dpi);
    for (i, item) in list.iter().enumerate() {
        let (cx, w) = boxes[i];
        if let Some(slot) = item.slot {
            if hover == Some(slot) {
                let pad = (SLOT_PAD * s) as f32;
                if let Some(pill) = gfx::rrect((cx as f32) - pad, cy - (15.0 * s) as f32, (w as f32) + pad * 2.0, (30.0 * s) as f32, (8.0 * s) as f32) {
                    fill(pm, &pill, origin, theme.fg_color(0x26));
                }
            }
        }
        let x_dip = cx as f32;
        match item.icon {
            IconKind::Cpu | IconKind::Memory => {
                draw_icon(pm, origin, x_dip, cy, item, nets, is);
                let f = font(TEXT_SIZE * s, VALUE_WEIGHT, dpi);
                let right = cx + w;
                for text in &item.texts {
                    let tx = right - text_width_dip(text, f, dpi);
                    draw_text(pm, origin, text, f, tx, cy, dpi32, VALUE_ALPHA, theme);
                }
            }
            IconKind::Battery => {
                draw_icon(pm, origin, x_dip, cy, item, nets, is);
                let text = item.texts.first().map(String::as_str).unwrap_or("");
                if !text.is_empty() {
                    let f = font(TEXT_SIZE * s, VALUE_WEIGHT, dpi);
                    draw_text(pm, origin, text, f, cx + (BATTERY_W + ICON_GAP) * s, cy, dpi32, VALUE_ALPHA, theme);
                }
            }
            IconKind::Clock => {
                let f = font(TEXT_SIZE * s, CLOCK_WEIGHT, dpi);
                let date = item.texts.first().map(String::as_str).unwrap_or("");
                draw_text(pm, origin, date, f, cx, cy, dpi32, CLOCK_DATE_ALPHA, theme);
                let time = item.texts.get(1).map(String::as_str).unwrap_or("");
                let tx = cx + text_width_dip(date, f, dpi) + CLOCK_GAP * s;
                draw_text(pm, origin, time, f, tx, cy, dpi32, CLOCK_TIME_ALPHA, theme);
            }
            IconKind::Tray | IconKind::Apps | IconKind::Search => {
                let f = glyph_font(if item.icon == IconKind::Tray { 11.0 } else { GLYPH_PX } * s, dpi);
                let text = item.texts.first().map(String::as_str).unwrap_or("");
                draw_text(pm, origin, text, f, cx, cy, dpi32, VALUE_ALPHA, theme);
            }
            IconKind::Ime => {
                if item.disabled {
                    draw_disabled_cross(pm, origin, (cx + w / 2.0) as f32, cy, theme);
                } else if let Some(icon) = &item.ime_icon {
                    draw_ime_icon(pm, origin, cx as f32, cy, icon, dpi, s);
                } else {
                    let f = font(TEXT_SIZE * s, 500, dpi);
                    let text = item.texts.first().map(String::as_str).unwrap_or("");
                    draw_text(pm, origin, text, f, cx, cy, dpi32, VALUE_ALPHA, theme);
                }
            }
            IconKind::Ai => {
                draw_icon(pm, origin, x_dip, cy, item, nets, is);
                let text = item.texts.first().map(String::as_str).unwrap_or("");
                if !text.is_empty() {
                    let f = font(TEXT_SIZE * s, VALUE_WEIGHT, dpi);
                    draw_text(pm, origin, text, f, cx + 19.0 * s, cy, dpi32, VALUE_ALPHA, theme);
                }
            }
            IconKind::Wifi | IconKind::Cc | IconKind::ShowDesktop => {
                draw_icon(pm, origin, x_dip, cy, item, nets, is);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system_stats::ClockInfo;

    fn clock_stats() -> SystemStats {
        SystemStats {
            cpu_percent: None,
            mem_percent: None,
            mem_used_gb: None,
            mem_total_gb: None,
            battery: None,
            clock: ClockInfo { hour: 12, minute: 12, day: 1, weekday: 2, month: 12 },
            input_method: crate::system_stats::InputMethod { mode: Some("中".into()), layout: "拼".into(), lang: 0x0804, conversion: Some(1), icon: None },
        }
    }

    fn default_opts() -> StatusOptions {
        StatusOptions::default()
    }

    #[test]
    fn resource_width_grows_when_cpu_and_memory_appear() {
        let mut s = clock_stats();
        assert_eq!(resource_width(&s, 1.0, 1.0), 0.0);
        s.cpu_percent = Some(37.0);
        let with_cpu = resource_width(&s, 1.0, 1.0);
        assert!(with_cpu >= CAPSULE_HEIGHT);
        s.mem_percent = Some(52.0);
        s.mem_used_gb = Some(8.2);
        let with_mem = resource_width(&s, 1.0, 1.0);
        assert!(with_mem > with_cpu);
        assert!(status_width(&s, &default_opts(), Net::Off, 1.0, 1.0) == status_width(&clock_stats(), &default_opts(), Net::Off, 1.0, 1.0));
    }

    #[test]
    fn resource_capsule_is_one_eighth_shorter() {
        for dpi in [1.0, 1.25, 1.5, 2.0] {
            for scale in [0.75, 1.0, 1.2, 1.5] {
                let s = clock_stats_with_resources(37.0, 52.0, 8.2);
                let sc = norm_scale(scale);
                let f = font(TEXT_SIZE * sc, VALUE_WEIGHT, dpi);
                let full = 2.0 * SIDE_PAD * sc + SEG_GAP * sc
                    + (ICON_SIZE + ICON_GAP) * sc + text_width_dip(CPU_WIDTH_SAMPLE, f, dpi)
                    + (ICON_SIZE + ICON_GAP) * sc + text_width_dip(MEM_WIDTH_SAMPLE, f, dpi);
                assert!((resource_width(&s, dpi, scale) - (full * 7.0 / 8.0).max(capsule_height(sc))).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn resource_centered_growth_eats_edge_gaps() {
        let samples = [
            (1.0, 0.0, 0.0),
            (8.0, 9.0, 0.9),
            (37.0, 52.0, 8.2),
            (100.0, 100.0, 99.9),
            (100.0, 100.0, 999.9),
        ];
        for dpi in [1.0, 1.25, 2.0] {
            for scale in [1.0, 1.2] {
                let s = norm_scale(scale);
                let f = font(TEXT_SIZE * s, VALUE_WEIGHT, dpi);
                let widest = [CPU_WIDTH_SAMPLE, MEM_WIDTH_SAMPLE];
                let width = resource_width(&clock_stats_with_resources(samples[0].0, samples[0].1, samples[0].2), dpi, scale);
                let mut edges = Vec::new();
                for (cpu, mem, gb) in samples {
                    let st = clock_stats_with_resources(cpu, mem, gb);
                    assert_eq!(resource_width(&st, dpi, scale), width);
                    let boxes = resource_item_boxes(&st, dpi, scale);
                    assert_eq!(boxes.len(), 2);
                    let left_edge = boxes[0].0;
                    let right_edge = width - (boxes[1].0 + boxes[1].1);
                    assert!((left_edge - right_edge).abs() < 0.01, "content must stay centered");
                    assert!(left_edge >= 0.0 && right_edge >= 0.0);
                    assert!((boxes[1].0 - (boxes[0].0 + boxes[0].1) - RESOURCE_ITEM_GAP * s).abs() < 0.01, "no middle hole");
                    for (i, item) in resource_items(&st).iter().enumerate() {
                        let text = &item.texts[0];
                        assert!((boxes[i].1 - ((ICON_SIZE + ICON_GAP) * s + text_width_dip(text, f, dpi))).abs() < 0.01);
                        assert!(text_width_dip(text, f, dpi) <= text_width_dip(widest[i], f, dpi) + 0.01);
                    }
                    edges.push(left_edge);
                }
                for pair in edges.windows(2) {
                    assert!(pair[0] > pair[1], "longer readings must consume the edge gaps");
                }
            }
        }
    }

    fn clock_stats_with_resources(cpu: f64, mem: f64, gb: f64) -> SystemStats {
        let mut s = clock_stats();
        s.cpu_percent = Some(cpu as f32);
        s.mem_percent = Some(mem as f32);
        s.mem_used_gb = Some(gb as f32);
        s
    }

    #[test]
    fn status_width_grows_as_device_segments_appear() {
        let s = clock_stats();
        let clock_only = status_width(&s, &StatusOptions { tray: true, ai: false, battery_pct: true }, Net::Off, 1.0, 1.0);
        let mut with_battery_stats = s.clone();
        with_battery_stats.battery = Some(BatteryStatus { percent: 80, plugged_in: false, charging: false });
        let with_battery = status_width(&with_battery_stats, &StatusOptions { tray: true, ai: false, battery_pct: true }, Net::Off, 1.0, 1.0);
        assert!(with_battery > clock_only);
        let no_tray = status_width(&with_battery_stats, &StatusOptions::default(), Net::Off, 1.0, 1.0);
        assert!(with_battery > no_tray);
    }

    #[test]
    fn status_width_is_never_smaller_than_the_capsule_height() {
        for dpi in [1.0, 1.25, 1.5, 2.0] {
            let s = clock_stats();
            assert!(status_width(&s, &default_opts(), Net::Off, dpi, 1.0) >= CAPSULE_HEIGHT);
        }
    }

    #[test]
    fn charging_battery_does_not_change_width() {
        let mut a = clock_stats();
        let mut b = clock_stats();
        a.battery = Some(BatteryStatus { percent: 55, plugged_in: true, charging: false });
        b.battery = Some(BatteryStatus { percent: 55, plugged_in: true, charging: true });
        assert_eq!(status_width(&a, &default_opts(), Net::Off, 1.0, 1.0), status_width(&b, &default_opts(), Net::Off, 1.0, 1.0));
    }

    #[test]
    fn empty_stats_show_only_the_clock() {
        let list = items(&clock_stats(), &default_opts(), Net::Off);
        let clocks: Vec<&Item> = list.iter().filter(|it| it.icon == IconKind::Clock).collect();
        assert_eq!(clocks.len(), 1);
        assert_eq!(clocks[0].texts, vec!["1 Tue".to_string(), "12:12".to_string()]);
        assert_eq!(clocks[0].slot, Some(StatusSlot::Calendar));
    }

    #[test]
    fn stats_build_device_segments_without_battery_fields() {
        let mut s = clock_stats();
        s.cpu_percent = Some(10.0);
        s.mem_percent = Some(40.0);
        let list = items(&s, &default_opts(), Net::Off);
        let kinds: Vec<_> = list.iter().map(|it| it.icon).collect();
        assert_eq!(kinds, vec![IconKind::Ime, IconKind::Ime, IconKind::Wifi, IconKind::Apps, IconKind::Search, IconKind::Cc, IconKind::Clock, IconKind::ShowDesktop]);
        assert!(!list.iter().any(|it| it.icon == IconKind::Battery));
        let res = resource_items(&s);
        let rk: Vec<_> = res.iter().map(|it| it.icon).collect();
        assert_eq!(rk, vec![IconKind::Cpu, IconKind::Memory]);
    }

    #[test]
    fn status_slots_cover_all_menu_bar_actions() {
        let mut s = clock_stats();
        s.battery = Some(BatteryStatus { percent: 80, plugged_in: false, charging: false });
        let opts = StatusOptions { tray: true, ai: false, battery_pct: true };
        let slots = status_slots(&s, &opts, Net::Off, 1.0, 1.0);
        let kinds: Vec<_> = slots.iter().map(|(k, _, _)| *k).collect();
        assert_eq!(kinds, vec![
            StatusSlot::Tray, StatusSlot::ImeMode, StatusSlot::KeyboardLayout, StatusSlot::Battery, StatusSlot::Wifi, StatusSlot::Apps,
            StatusSlot::Search, StatusSlot::ControlCenter, StatusSlot::Calendar, StatusSlot::ShowDesktop,
        ]);
        assert_eq!(StatusSlot::ShowDesktop.extra(), None);
        assert_eq!(StatusSlot::ShowDesktop.action(), StatusAction::ShowDesktop);
        for (_, x, w) in &slots {
            assert!(*x >= 0.0 && *x + *w <= status_width(&s, &opts, Net::Off, 1.0, 1.0) + 0.01);
        }
    }

    #[test]
    fn third_party_ime_icon_uses_icon_width_and_slot() {
        let mut s = clock_stats();
        let opts = StatusOptions { tray: true, ai: false, battery_pct: true };
        let text_w = status_width(&s, &opts, Net::Off, 1.0, 1.0);
        s.input_method.icon = Some(crate::system_stats::InputIcon { file: "x.dll".into(), index: 0 });
        let icon_w = status_width(&s, &opts, Net::Off, 1.0, 1.0);
        assert!(icon_w > text_w);
        let slots = status_slots(&s, &opts, Net::Off, 1.0, 1.0);
        let layout = slots.iter().find(|(slot, _, _)| *slot == StatusSlot::KeyboardLayout).copied().unwrap();
        assert!(layout.2 >= ICON_SIZE);
    }

    #[test]
    fn input_method_buttons_toggle_mode_and_switch_layout() {
        let s = clock_stats();
        let opts = StatusOptions { tray: true, ai: false, battery_pct: true };
        let slots = status_slots(&s, &opts, Net::Off, 1.0, 1.0);
        let pos = |slot| slots.iter().find(|(k, _, _)| *k == slot).map(|(_, x, w)| (*x, *w)).unwrap();
        let tray = pos(StatusSlot::Tray);
        let mode = pos(StatusSlot::ImeMode);
        let layout = pos(StatusSlot::KeyboardLayout);
        assert!(mode.0 >= tray.0 + tray.1, "mode toggle must be right of the tray button");
        assert!(layout.0 >= mode.0 + mode.1, "layout button must be right of the mode toggle");
        let boxes = status_item_boxes(&s, &opts, Net::Off, 1.0, 1.0);
        let hit_mode = slot_at_in_boxes(&boxes, mode.0 + mode.1 / 2.0, 1.0);
        let hit_layout = slot_at_in_boxes(&boxes, layout.0 + layout.1 / 2.0, 1.0);
        assert_eq!(hit_mode, Some(StatusSlot::ImeMode));
        assert_eq!(hit_mode.unwrap().action(), StatusAction::ToggleImeMode);
        assert_eq!(hit_layout, Some(StatusSlot::KeyboardLayout));
        assert_eq!(hit_layout.unwrap().action(), StatusAction::Flyout(crate::menubar::Extra::KeyboardLayout));
        assert_eq!(StatusSlot::Tray.action(), StatusAction::Flyout(crate::menubar::Extra::Tray));
        assert_eq!(StatusSlot::ControlCenter.action(), StatusAction::OpenSettings);
        assert_eq!(StatusSlot::ControlCenter.extra(), None);
        // Show Desktop is the last slot to the right of the clock/date, and its box hits and grows with scale.
        let cal = pos(StatusSlot::Calendar);
        let sd = pos(StatusSlot::ShowDesktop);
        assert!(sd.0 >= cal.0 + cal.1, "Show Desktop must sit to the right of the clock");
        assert_eq!(slot_at_in_boxes(&boxes, sd.0 + sd.1 / 2.0, 1.0), Some(StatusSlot::ShowDesktop));
        let sd_small = status_item_boxes(&s, &opts, Net::Off, 1.0, 0.75).iter().find(|(k, _, _)| *k == Some(StatusSlot::ShowDesktop)).copied().unwrap();
        let sd_big = status_item_boxes(&s, &opts, Net::Off, 1.0, 1.5).iter().find(|(k, _, _)| *k == Some(StatusSlot::ShowDesktop)).copied().unwrap();
        let sd_box_w = boxes.iter().find(|(k, _, _)| *k == Some(StatusSlot::ShowDesktop)).unwrap().2;
        assert!(sd_small.2 < sd_box_w && sd_box_w < sd_big.2);
    }

    #[test]
    fn english_layout_shows_disabled_cross_and_keeps_layout_button() {
        let mut s = clock_stats();
        s.input_method = crate::system_stats::input_method_from(0x0409, None);
        let slots = status_slots(&s, &StatusOptions { tray: true, ai: false, battery_pct: true }, Net::Off, 1.0, 1.0);
        let kinds: Vec<_> = slots.iter().map(|(k, _, _)| *k).collect();
        assert_eq!(kinds.first(), Some(&StatusSlot::Tray));
        assert!(kinds.contains(&StatusSlot::ImeMode));
        assert!(kinds.contains(&StatusSlot::KeyboardLayout));
        let boxes = status_item_boxes(&s, &StatusOptions { tray: true, ai: false, battery_pct: true }, Net::Off, 1.0, 1.0);
        let off_ime = items(&s, &StatusOptions { tray: true, ai: false, battery_pct: true }, Net::Off).into_iter().find(|it| it.slot == Some(StatusSlot::ImeMode)).unwrap();
        assert!(off_ime.disabled);
        let (ix, iw) = off_boxes_ime(&boxes);
        assert_eq!(slot_at_in_boxes(&boxes, ix + iw / 2.0, 1.0), Some(StatusSlot::ImeMode));
    }

    fn off_boxes_ime(boxes: &[(Option<StatusSlot>, f64, f64)]) -> (f64, f64) {
        boxes.iter().find(|(s, _, _)| *s == Some(StatusSlot::ImeMode)).map(|(_, x, w)| (*x, *w)).unwrap()
    }

    #[test]
    fn input_method_text_changes_slot_width() {
        let mut s = clock_stats();
        s.input_method.layout = "ENG".into();
        let wide = status_width(&s, &default_opts(), Net::Off, 1.0, 1.0);
        s.input_method.layout = "拼".into();
        let narrow = status_width(&s, &default_opts(), Net::Off, 1.0, 1.0);
        assert!(wide > narrow);
    }

    #[test]
    fn side_inset_clears_the_semicircular_caps() {
        let r = CAPSULE_HEIGHT / 2.0;
        let dy = ICON_SIZE / 2.0;
        let cap_x = r - (r * r - dy * dy).sqrt();
        assert!(SIDE_PAD >= 16.0);
        assert!(SIDE_PAD > cap_x + 8.0);
    }

    #[test]
    fn compact_capsule_keeps_running_dot_and_status_hover_clearances() {
        // Dock draws the 3 DIP running pill 2.5 DIP below the bottom-anchored icon; leave >= 2 DIP below it.
        let bottom_room = (CAPSULE_HEIGHT - CAPSULE_ICON) / 2.0;
        assert!(bottom_room >= 2.5 + 3.0 + 2.0, "bottom room {bottom_room} crowds the running indicator");
        // Status hover pill is painted 30 DIP tall; keep at least 4 DIP to the capsule edge on each side.
        let (h, icon, icon_gap) = (CAPSULE_HEIGHT, CAPSULE_ICON, CAPSULE_ICON_GAP);
        assert!(h >= 30.0 + 8.0);
        assert!(icon >= 20.0 && icon_gap >= 5.0);
    }

    /// Render the status capsule to target/capsule_status.png (cargo test capsule_snapshot -- --ignored).
    #[test]
    #[ignore]
    fn capsule_snapshot() {
        let dpi = 1.5;
        let s = SystemStats {
            cpu_percent: Some(39.0),
            mem_percent: Some(85.0),
            mem_used_gb: Some(27.0),
            mem_total_gb: Some(31.8),
            battery: Some(BatteryStatus { percent: 84, plugged_in: false, charging: false }),
            clock: ClockInfo { hour: 12, minute: 12, day: 1, weekday: 2, month: 12 },
            input_method: crate::system_stats::InputMethod { mode: Some("中".into()), layout: "拼".into(), lang: 0x0804, conversion: Some(1), icon: None },
        };
        let opts = StatusOptions { tray: true, ai: false, battery_pct: true };
        let rw = resource_width(&s, dpi, 1.0);
        let w = status_width(&s, &opts, Net::Wifi(3), dpi, 1.0);
        let pad = 12.0;
        let total = rw + CAPSULE_GAP + w;
        let (pw, ph) = (((total + pad * 2.0) * dpi).round() as u32, ((CAPSULE_HEIGHT + pad * 2.0) * dpi).round() as u32);
        let mut pm = tiny_skia::Pixmap::new(pw, ph).unwrap();
        pm.fill(Color::from_rgba8(96, 86, 72, 255));
        let base = Transform::from_scale(dpi as f32, dpi as f32).pre_translate(pad as f32, pad as f32);
        draw_resource_capsule(&mut pm.as_mut(), base, CapsuleRect { x: 0.0, y: 0.0, w: rw as f32, h: CAPSULE_HEIGHT as f32 }, &s, dpi, &[], CapsuleTheme::default());
        let paint = StatusCapsulePaint {
            rect: CapsuleRect { x: (rw + CAPSULE_GAP) as f32, y: 0.0, w: w as f32, h: CAPSULE_HEIGHT as f32 },
            stats: &s,
            opts: &opts,
            net: Net::Wifi(3),
            dpi,
            theme: CapsuleTheme::default(),
            hover: Some(StatusSlot::Battery),
            pos: &[],
        };
        draw_status_capsule(&mut pm.as_mut(), base, &paint);
        assert!(gfx::save_png("target/capsule_status.png", pw, ph, pm.data()));
    }

    #[test]
    fn animated_boxes_drive_hit_test_and_anchor_together() {
        let mut s = clock_stats();
        s.cpu_percent = Some(5.0);
        let opts = StatusOptions { tray: true, ai: false, battery_pct: true };
        let boxes = status_item_boxes(&s, &opts, Net::Off, 1.0, 1.0);
        // Mid-animation positions shifted right by 12 DIP: hit test must follow the drawn boxes, not target stats.
        let shifted: Vec<_> = boxes.iter().map(|(slot, x, w)| (*slot, x + 12.0, *w)).collect();
        let wifi_edge = boxes.iter().find(|(sl, _, _)| *sl == Some(StatusSlot::Wifi)).map(|(_, x, _)| x - SLOT_PAD).unwrap();
        assert_ne!(slot_at_in_boxes(&boxes, wifi_edge, 1.0), slot_at_in_boxes(&shifted, wifi_edge, 1.0));
        assert_eq!(slot_at_in_boxes(&shifted, wifi_edge + 12.0, 1.0), Some(StatusSlot::Wifi));
        let target_right = slot_right_in_boxes(&boxes, StatusSlot::Calendar, 1.0).unwrap();
        assert_eq!(slot_right_in_boxes(&shifted, StatusSlot::Calendar, 1.0), Some(target_right + 12.0));
    }

    #[test]
    fn disabled_ime_mode_keeps_slot_width_and_neighbors_in_place() {
        let opts = StatusOptions { tray: true, ai: false, battery_pct: true };
        let mut on = clock_stats();
        on.input_method.mode = Some("中".into());
        let mut off = on.clone();
        off.input_method.mode = None;
        assert_eq!(status_width(&on, &opts, Net::Off, 1.0, 1.0), status_width(&off, &opts, Net::Off, 1.0, 1.0));
        let on_boxes = status_item_boxes(&on, &opts, Net::Off, 1.0, 1.0);
        let off_boxes = status_item_boxes(&off, &opts, Net::Off, 1.0, 1.0);
        assert_eq!(on_boxes.len(), off_boxes.len());
        assert_eq!(slot_right_in_boxes(&on_boxes, StatusSlot::KeyboardLayout, 1.0), slot_right_in_boxes(&off_boxes, StatusSlot::KeyboardLayout, 1.0));
        assert!(off_boxes.iter().any(|(s, _, _)| *s == Some(StatusSlot::ImeMode)));
        let (x, w) = off_boxes.iter().find(|(s, _, _)| *s == Some(StatusSlot::ImeMode)).map(|(_, x, w)| (*x, *w)).unwrap();
        assert_eq!(slot_at_in_boxes(&off_boxes, x + w / 2.0, 1.0), Some(StatusSlot::ImeMode));
        let off_items = items(&off, &opts, Net::Off);
        let off_ime = off_items.iter().find(|it| it.slot == Some(StatusSlot::ImeMode)).unwrap();
        assert!(off_ime.disabled);
        let on_ime = items(&on, &opts, Net::Off).into_iter().find(|it| it.slot == Some(StatusSlot::ImeMode)).unwrap();
        assert!(!on_ime.disabled);
    }

    #[test]
    fn scaled_capsule_layout_hit_and_paint_agree() {
        let mut s = clock_stats();
        s.cpu_percent = Some(39.0);
        s.mem_percent = Some(85.0);
        s.battery = Some(BatteryStatus { percent: 84, plugged_in: false, charging: false });
        let opts = StatusOptions { tray: true, ai: false, battery_pct: true };
        let scales = [0.75, 1.0, 1.5];
        let widths: Vec<f64> = scales.iter().map(|&sc| status_width(&s, &opts, Net::Wifi(3), 1.0, sc)).collect();
        assert!(widths[0] < widths[1] && widths[1] < widths[2]);
        for &sc in &scales {
            assert!((capsule_height(sc) - CAPSULE_HEIGHT * sc).abs() < 1e-9);
            let boxes = status_item_boxes(&s, &opts, Net::Wifi(3), 1.0, sc);
            for (slot, x, w) in &boxes {
                assert!(*x >= 0.0 && x + w <= status_width(&s, &opts, Net::Wifi(3), 1.0, sc) + 0.01);
                if let Some(slot) = slot {
                    assert_eq!(slot_at_in_boxes(&boxes, x + w / 2.0, sc), Some(*slot));
                    let right = slot_right_in_boxes(&boxes, *slot, sc).unwrap();
                    assert!((right - (x + w + SLOT_PAD * sc)).abs() < 1e-6);
                }
            }
            assert_eq!(slot_at_in_boxes(&boxes, 0.0, sc), None, "the outer side pad must not be a slot hit");

            // Paint the full scaled pill into a surface just big enough for it: nothing may clip or panic.
            let h = capsule_height(sc);
            let w = status_width(&s, &opts, Net::Wifi(3), 1.5, sc);
            let (pw, ph) = (((w + 8.0) * 1.5).round() as u32, ((h + 8.0) * 1.5).round() as u32);
            let mut pm = tiny_skia::Pixmap::new(pw, ph).unwrap();
            let base = Transform::from_scale(1.5, 1.5).pre_translate(4.0, 4.0);
            let boxes_local: Vec<(f64, f64)> = status_item_boxes(&s, &opts, Net::Wifi(3), 1.5, sc).into_iter().map(|(_, x, bw)| (x, bw)).collect();
            let paint = StatusCapsulePaint {
                rect: CapsuleRect { x: 0.0, y: 0.0, w: w as f32, h: h as f32 },
                stats: &s,
                opts: &opts,
                net: Net::Wifi(3),
                dpi: 1.5,
                theme: CapsuleTheme { scale: sc, ..CapsuleTheme::default() },
                hover: Some(StatusSlot::Battery),
                pos: &boxes_local,
            };
            draw_status_capsule(&mut pm.as_mut(), base, &paint);
            assert!(pm.data().iter().any(|&b| b != 0));
        }
    }

    #[test]
    fn capsule_theme_solid_fill_and_glass_rim_paint() {
        let mut pm = tiny_skia::Pixmap::new(120, 40).unwrap();
        let base = Transform::from_scale(1.0, 1.0);
        let light = CapsuleTheme { bg: (245, 243, 240), alpha: 1.0, fg: (20, 22, 26), light_fg: false, ..CapsuleTheme::default() };
        draw_capsule(&mut pm.as_mut(), base, 0.0, 0.0, 100.0, 38.0, light);
        let idx = (19 * 120 + 50) * 4;
        assert!(pm.data()[idx] >= 240 && pm.data()[idx + 1] >= 240, "solid fill colour reaches the plate");

        // Glass mode must not paint an opaque solid fill over the already-painted glass behind it.
        let mut glass_pm = tiny_skia::Pixmap::new(120, 40).unwrap();
        glass_pm.fill(Color::from_rgba8(100, 120, 140, 255));
        let before = glass_pm.data().to_vec();
        let glass = CapsuleTheme { glass: true, alpha: 0.5, ..light };
        draw_capsule(&mut glass_pm.as_mut(), base, 0.0, 0.0, 100.0, 38.0, glass);
        assert_eq!(&glass_pm.data()[idx..idx + 4], &before[idx..idx + 4], "glass interior untouched by draw_capsule");
    }

    #[test]
    fn luminance_picks_readable_foreground() {
        assert!(light_fg_for_lum(rel_luminance((9, 10, 12))));
        assert!(!light_fg_for_lum(rel_luminance((245, 243, 240))));
        assert!(light_fg_for_lum(rel_luminance((20, 40, 90))));
    }

    #[test]
    fn bubble_path_width_and_join_match_capsule() {
        // Capsule top at y=200, overlap 0.5, pill radius 19: side tips at midline 219, never below.
        let p = bubble_path(10.0, 20.0, 320.0, 200.0, 19.0, BUBBLE_R_TOP, 0.5).unwrap();
        let b = p.bounds();
        assert!((b.left() - 10.0).abs() < 0.01 && (b.right() - 330.0).abs() < 0.01);
        assert!((b.top() - 20.0).abs() < 0.01);
        assert!((b.bottom() - 219.0).abs() < 0.01);
        assert!(b.bottom() <= 200.0 + 19.0 + 0.001);

        // Inside the panel the fill is opaque/solid with the chosen colour; below cap_top it only overlaps.
        let mut pm = Pixmap::new(360, 240).unwrap();
        let st = PlateStyle { glass: false, bg: (12, 34, 56), alpha: 0.8, ..PlateStyle::default() };
        paint_bubble_bg(&mut pm.as_mut(), Transform::from_scale(1.0, 1.0), &BubblePaint {
            style: st, x_dip: 10.0, y_dip: 20.0, w_dip: 320.0, cap_top_dip: 200.0, r_cap_dip: 19.0, overlap_dip: 0.0, win_screen_x: 0.0, win_screen_y: 0.0, glass_src: None,
        }, false);
        let idx = (120 * 360 + 170) * 4;
        // 80% of blue-ish bg (BGR 56,34,12) over transparent -> alpha ~204
        assert!((pm.data()[idx + 3] as i32 - 204).abs() <= 2);
        assert_eq!(pm.data()[idx], 45); // premultiplied BGR: 56 * 0.8
        // Outside the bubble and capsule (near top-left corner) stays transparent.
        assert_eq!(pm.data()[(25 * 360 + 12) * 4 + 3], 0);
    }
}
