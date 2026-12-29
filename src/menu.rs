//! macOS-style popup menu (port of MenuStyle.xaml): dark rounded panel, blue highlight, check marks and
//! shortcut hints. `popup` is modal like TrackPopupMenu: it runs its own message loop and returns the
//! chosen entry. The window holds the mouse capture, so a click anywhere else closes it.

use std::cell::RefCell;

use tiny_skia::{Color, FillRule, Paint, Pixmap, PixmapPaint, Stroke, Transform};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetCapture, ReleaseCapture, SetCapture, SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_DOWN, VK_ESCAPE, VK_RETURN, VK_UP};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::gfx::{self, Font, Surface};

pub enum Entry {
    Item { text: String, gesture: String, enabled: bool, checked: bool },
    Sep,
}

impl Entry {
    pub fn item(text: impl Into<String>) -> Entry {
        // every menu shows in the interface language; strings without a translation stay English
        let text: String = text.into();
        Self::named(crate::i18n::t(&text))
    }
    /// A filename or window title supplied by the user or another application.
    pub fn named(text: impl Into<String>) -> Entry {
        let text = text.into();
        Entry::Item { text, gesture: String::new(), enabled: true, checked: false }
    }
    pub fn gesture(mut self, g: &str) -> Entry {
        if let Entry::Item { gesture, .. } = &mut self {
            *gesture = g.into();
        }
        self
    }
    pub fn checked(mut self, on: bool) -> Entry {
        if let Entry::Item { checked, .. } = &mut self {
            *checked = on;
        }
        self
    }
    pub fn enabled(mut self, on: bool) -> Entry {
        if let Entry::Item { enabled, .. } = &mut self {
            *enabled = on;
        }
        self
    }
}

/// Where the menu goes, in screen pixels.
#[derive(Clone, Copy)]
pub enum Anchor {
    /// top-left at the point (the pointer)
    Point(i32, i32),
    /// centred on x, its bottom edge at y (above a dock icon)
    Above(i32, i32),
    /// left edge at x, top at y (under a menu bar item)
    Below(i32, i32),
    /// beside a side-dock icon: the near edge at x, vertically centred on y.
    /// `rightward` opens to the right (a left dock); otherwise to the left.
    Beside { x: i32, y: i32, rightward: bool },
}

const MARGIN: f64 = 14.0; // room for the shadow around the panel
const PAD: f64 = 5.0;
const ITEM_H: f64 = 28.0;
const SEP_H: f64 = 11.0;
const MIN_W: f64 = 200.0;
const WM_MOUSELEAVE: u32 = 0x02A3;

/// Non-modal event received by a bubble menu window, handled on the dock's UI thread.
#[derive(Clone, Copy)]
pub enum MenuEv {
    Move(i32, i32),
    Leave,
    Up(i32, i32),
    RightUp,
    Key(u32),
    Deactivated,
}

pub enum MenuAction {
    None,
    Close,
    Chosen(usize),
}

thread_local! {
    // (menu hwnd, owner dock hwnd, attached capsule top screen y)
    static BUBBLE_WINDOWS: RefCell<Vec<(isize, HWND, i32)>> = const { RefCell::new(Vec::new()) };
}

fn push_bubble_event(h: HWND, ev: MenuEv) {
    let owner = BUBBLE_WINDOWS.with(|v| v.borrow().iter().find(|(hw, ..)| *hw == h.0 as isize).map(|(_, o, _)| *o));
    if let Some(owner) = owner {
        crate::push(crate::Ev::Dock(owner, crate::dock::DockEv::Menu(h.0 as isize, ev)));
    }
}

unsafe extern "system" fn bubble_wndproc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let (x, y) = ((lp.0 & 0xFFFF) as i16 as i32, ((lp.0 >> 16) & 0xFFFF) as i16 as i32);
    match msg {
        WM_MOUSEMOVE => push_bubble_event(h, MenuEv::Move(x, y)),
        WM_MOUSELEAVE => push_bubble_event(h, MenuEv::Leave),
        WM_LBUTTONUP => push_bubble_event(h, MenuEv::Up(x, y)),
        WM_RBUTTONUP => push_bubble_event(h, MenuEv::RightUp),
        WM_KEYDOWN => push_bubble_event(h, MenuEv::Key(wp.0 as u32)),
        WM_ACTIVATE if (wp.0 & 0xFFFF) == 0 => push_bubble_event(h, MenuEv::Deactivated),
        WM_NCHITTEST => {
            let sy = ((lp.0 >> 16) & 0xFFFF) as i16 as i32;
            let top = BUBBLE_WINDOWS.with(|v| v.borrow().iter().find(|(hw, ..)| *hw == h.0 as isize).map(|(_, _, t)| *t));
            if let Some(t) = top {
                if sy >= t {
                    // Let clicks in the capsule overlap reach the capsule underneath.
                    return LRESULT(HTTRANSPARENT as isize);
                }
            }
        }
        _ => {}
    }
    DefWindowProcW(h, msg, wp, lp)
}

fn register_bubble() {
    use std::sync::Once;
    static ONCE: Once = Once::new();
    ONCE.call_once(|| unsafe {
        let wc = WNDCLASSW {
            lpfnWndProc: Some(bubble_wndproc),
            hInstance: GetModuleHandleW(None).unwrap().into(),
            lpszClassName: w!("WinOrielBubbleMenu"),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassW(&wc);
    });
}

struct BubbleLayout {
    rows: Vec<(f64, f64, bool)>,
    texts: Vec<Option<(Pixmap, Option<Pixmap>)>>,
    content_w: f64,
    wpx: i32,
    hpx: i32,
    x: i32,
    y: i32,
    paint: crate::capsule::BubblePaint,
}

fn bubble_layout(entries: &[Entry], anchor: crate::capsule::BubbleAnchor, dpi: f64, style: crate::capsule::PlateStyle) -> BubbleLayout {
    let font = Font { face: gfx::ui_face(), px: (14.0 * dpi).round() as i32, weight: 400 };
    let dark_fg = !style.light_fg;
    let mut rows = Vec::new();
    let mut y = 0.0;
    for e in entries {
        match e {
            Entry::Item { enabled, .. } => {
                rows.push((y, ITEM_H, *enabled));
                y += ITEM_H;
            }
            Entry::Sep => {
                rows.push((y, SEP_H, false));
                y += SEP_H;
            }
        }
    }
    let m = (MARGIN * dpi).round() as i32;
    let panel_w_px = (anchor.right_px - anchor.left_px).max(40);
    let content_w = ((panel_w_px as f64 / dpi) - 2.0 * PAD).max(40.0);
    let max_text = (content_w - 38.0).max(20.0);
    let mut texts = Vec::with_capacity(entries.len());
    for e in entries {
        match e {
            Entry::Item { text, gesture, .. } => {
                let t = fit_smooth_text(text, font, max_text, dpi);
                let tw = t.as_ref().map(|p| p.width() as f64 / dpi).unwrap_or(0.0);
                let g = if gesture.is_empty() { None } else { fit_smooth_text(gesture, font, (max_text - tw - 12.0).max(0.0), dpi) };
                texts.push(ink_opt(t, dark_fg).map(|t| (t, ink_opt(g, dark_fg))));
            }
            Entry::Sep => texts.push(None),
        }
    }
    let ph = y + 2.0 * PAD;
    let wpx = panel_w_px + 2 * m;
    let r_cap = anchor.radius_dip;
    let overlap = if style.glass { 4.0 } else { 0.0 };
    let hpx = ((MARGIN + ph + r_cap as f64 + 2.0) * dpi).ceil() as i32;
    let x = anchor.left_px - m;
    let yy = anchor.top_px - ((MARGIN + ph) * dpi).round() as i32;
    let paint = crate::capsule::BubblePaint {
        style,
        x_dip: MARGIN as f32,
        y_dip: MARGIN as f32,
        w_dip: panel_w_px as f32 / dpi as f32,
        cap_top_dip: (MARGIN + ph) as f32,
        r_cap_dip: r_cap,
        overlap_dip: overlap,
        win_screen_x: x as f32,
        win_screen_y: yy as f32,
        glass_src: None,
    };
    BubbleLayout { rows, texts, content_w, wpx, hpx, x, y: yy, paint }
}

/// Non-modal context menu attached to a capsule bubble.
pub struct BubbleMenu {
    hwnd: HWND,
    entries: Vec<Entry>,
    dpi: f64,
    style: crate::capsule::PlateStyle,
    anchor: crate::capsule::BubbleAnchor,
    rows: Vec<(f64, f64, bool)>,
    texts: Vec<Option<(Pixmap, Option<Pixmap>)>>,
    content_w: f64,
    wpx: u32,
    hpx: u32,
    x: i32,
    y: i32,
    hover: Option<usize>,
    tracking: bool,
    surface: Surface,
    paint: crate::capsule::BubblePaint,
    glass: Option<(windows::Win32::Foundation::RECT, std::sync::Arc<Pixmap>)>,
    glass_style: Option<crate::capsule::PlateStyle>,
    /// Draw the blurred drop shadow on this render. Skipped while the capsule is animating.
    shadow: bool,
    pending_shadow: bool,
    last_change: std::time::Instant,
}

impl BubbleMenu {
    pub fn open(owner: HWND, entries: Vec<Entry>, anchor: crate::capsule::BubbleAnchor, dpi: f64) -> Option<BubbleMenu> {
        if entries.is_empty() {
            return None;
        }
        register_bubble();
        let style = crate::capsule::bubble_style();
        let layout = bubble_layout(&entries, anchor, dpi, style);
        let surface = Surface::new(layout.wpx as u32, layout.hpx as u32)?;
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW, w!("WinOrielBubbleMenu"), w!("WinOriel Menu"), WS_POPUP,
                layout.x, layout.y, layout.wpx, layout.hpx, HWND::default(), HMENU::default(), GetModuleHandleW(None).unwrap(), None,
            )
        }.ok()?;
        let top_px = layout.y + (MARGIN * dpi).round() as i32;
        let bottom_px = anchor.top_px + (anchor.radius_dip * dpi as f32).round() as i32;
        let glass = if style.glass { crate::capsule::build_bubble_glass_area(anchor, top_px, bottom_px, dpi as f32, style) } else { None };
        let mut menu = BubbleMenu {
            hwnd, entries, dpi, style, anchor,
            rows: layout.rows, texts: layout.texts, content_w: layout.content_w,
            wpx: layout.wpx as u32, hpx: layout.hpx as u32, x: layout.x, y: layout.y,
            hover: None, tracking: false, surface, paint: layout.paint,
            glass_style: glass.as_ref().map(|_| style),
            glass,
            shadow: true, pending_shadow: false, last_change: std::time::Instant::now(),
        };
        menu.paint.glass_src = menu.glass.clone();
        BUBBLE_WINDOWS.with(|v| v.borrow_mut().push((hwnd.0 as isize, owner, anchor.top_px)));
        menu.render();
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            let _ = SetForegroundWindow(hwnd);
            let _ = SetFocus(hwnd);
        }
        Some(menu)
    }

    pub fn hwnd(&self) -> isize {
        self.hwnd.0 as isize
    }

    pub fn anchor(&self) -> crate::capsule::BubbleAnchor {
        self.anchor
    }

    pub fn update_anchor(&mut self, anchor: crate::capsule::BubbleAnchor) -> bool {
        if self.anchor == anchor {
            return false;
        }
        let style = crate::capsule::bubble_style();
        let layout = bubble_layout(&self.entries, anchor, self.dpi, style);
        self.anchor = anchor;
        self.style = style;
        self.rows = layout.rows;
        self.texts = layout.texts;
        self.content_w = layout.content_w;
        self.wpx = layout.wpx as u32;
        self.hpx = layout.hpx as u32;
        self.x = layout.x;
        self.y = layout.y;
        self.paint = layout.paint;
        let top_px = self.y + (MARGIN * self.dpi).round() as i32;
        let bottom_px = anchor.top_px + (anchor.radius_dip * self.dpi as f32).round() as i32;
        if style.glass {
            let valid = self.glass.as_ref().is_some_and(|g| self.glass_style == Some(style) && crate::capsule::bubble_glass_covers(g, anchor, top_px, bottom_px));
            if !valid {
                self.glass = crate::capsule::build_bubble_glass_area(anchor, top_px, bottom_px, self.dpi as f32, style);
                self.glass_style = Some(style);
            }
        } else {
            self.glass = None;
            self.glass_style = None;
        }
        self.paint.glass_src = self.glass.clone();
        BUBBLE_WINDOWS.with(|v| {
            if let Some(w) = v.borrow_mut().iter_mut().find(|(hw, ..)| *hw == self.hwnd.0 as isize) {
                w.2 = anchor.top_px;
            }
        });
        // The blurred shadow is the expensive part: skip it while the capsule animates, then restore it once settled.
        self.shadow = false;
        self.pending_shadow = true;
        self.last_change = std::time::Instant::now();
        self.render();
        true
    }

    /// Re-render with the drop shadow once resizing has stopped; returns true while that is still pending.
    pub fn tick(&mut self) -> bool {
        if self.pending_shadow && self.last_change.elapsed() >= std::time::Duration::from_millis(140) {
            self.pending_shadow = false;
            self.shadow = true;
            self.render();
        }
        self.pending_shadow
    }

    fn row_at(&self, x: i32, y: i32) -> Option<usize> {
        let (x, y) = (x as f64 / self.dpi - MARGIN - PAD, y as f64 / self.dpi - MARGIN - PAD);
        if x < 0.0 || x > self.content_w {
            return None;
        }
        self.rows.iter().position(|&(t, h, sel)| sel && y >= t && y < t + h)
    }

    fn render(&mut self) {
        if self.surface.w != self.wpx || self.surface.h != self.hpx {
            if let Some(sf) = Surface::new(self.wpx, self.hpx) {
                self.surface = sf;
            } else {
                return;
            }
        }
        let bubble = (self.paint.clone(), !self.style.light_fg);
        paint(&mut self.surface, &self.entries, &self.texts, self.hover, self.content_w, self.dpi, Some(&bubble), self.shadow);
        self.surface.present(self.hwnd, self.x, self.y);
    }

    pub fn handle(&mut self, ev: MenuEv) -> MenuAction {
        match ev {
            MenuEv::Move(x, y) => {
                if !self.tracking {
                    let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: self.hwnd, dwHoverTime: 0 };
                    unsafe { let _ = TrackMouseEvent(&mut t); }
                    self.tracking = true;
                }
                let h = self.row_at(x, y);
                if h != self.hover {
                    self.hover = h;
                    self.render();
                }
                MenuAction::None
            }
            MenuEv::Leave => {
                self.tracking = false;
                if self.hover.take().is_some() {
                    self.render();
                }
                MenuAction::None
            }
            MenuEv::Up(x, y) => {
                if let Some(i) = self.row_at(x, y) {
                    MenuAction::Chosen(i)
                } else {
                    MenuAction::Close
                }
            }
            MenuEv::RightUp => MenuAction::Close,
            MenuEv::Key(vk) => {
                let sel: Vec<usize> = self.rows.iter().enumerate().filter(|r| r.1.2).map(|r| r.0).collect();
                if vk == VK_ESCAPE.0 as u32 {
                    return MenuAction::Close;
                }
                if sel.is_empty() {
                    return MenuAction::None;
                }
                let cur = self.hover.and_then(|h| sel.iter().position(|&i| i == h));
                if vk == VK_DOWN.0 as u32 {
                    self.hover = Some(sel[cur.map(|c| (c + 1) % sel.len()).unwrap_or(0)]);
                    self.render();
                } else if vk == VK_UP.0 as u32 {
                    self.hover = Some(sel[cur.map(|c| (c + sel.len() - 1) % sel.len()).unwrap_or(sel.len() - 1)]);
                    self.render();
                } else if vk == VK_RETURN.0 as u32 {
                    if let Some(h) = self.hover {
                        return MenuAction::Chosen(h);
                    }
                }
                MenuAction::None
            }
            MenuEv::Deactivated => MenuAction::Close,
        }
    }
}

impl Drop for BubbleMenu {
    fn drop(&mut self) {
        BUBBLE_WINDOWS.with(|v| v.borrow_mut().retain(|(hw, ..)| *hw != self.hwnd.0 as isize));
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

struct State {
    hover: Option<usize>,
    result: Option<Option<usize>>, // Some(_) once the menu is done
    rows: Vec<(f64, f64, bool)>,    // (top, height, selectable) per entry, DIPs inside the panel's content
    dpi: f64,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    STATE.with(|s| s.try_borrow_mut().ok().and_then(|mut b| b.as_mut().map(f)))
}

fn row_at(st: &State, x: i32, y: i32, w: f64) -> Option<usize> {
    let (x, y) = (x as f64 / st.dpi - MARGIN - PAD, y as f64 / st.dpi - MARGIN - PAD);
    if x < 0.0 || x > w {
        return None;
    }
    st.rows.iter().position(|&(t, h, sel)| sel && y >= t && y < t + h)
}

unsafe extern "system" fn wndproc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let (x, y) = ((lp.0 & 0xFFFF) as i16 as i32, ((lp.0 >> 16) & 0xFFFF) as i16 as i32);
    let mut rc = windows::Win32::Foundation::RECT::default();
    let _ = GetClientRect(h, &mut rc);
    let inside = x >= 0 && y >= 0 && x < rc.right && y < rc.bottom;
    let content_w = |st: &State| rc.right as f64 / st.dpi - 2.0 * (MARGIN + PAD);
    match msg {
        WM_MOUSEMOVE => {
            with(|st| st.hover = row_at(st, x, y, content_w(st)));
        }
        WM_LBUTTONDOWN | WM_RBUTTONDOWN if !inside => {
            with(|st| st.result = Some(None));
        }
        WM_LBUTTONUP | WM_RBUTTONUP if inside => {
            with(|st| {
                if let Some(i) = row_at(st, x, y, content_w(st)) {
                    st.result = Some(Some(i));
                }
            });
        }
        WM_KEYDOWN => {
            let k = wp.0 as u16;
            with(|st| {
                let sel: Vec<usize> = st.rows.iter().enumerate().filter(|r| r.1 .2).map(|r| r.0).collect();
                if sel.is_empty() {
                    if k == VK_ESCAPE.0 {
                        st.result = Some(None);
                    }
                    return;
                }
                let cur = st.hover.and_then(|h| sel.iter().position(|&i| i == h));
                if k == VK_DOWN.0 {
                    st.hover = Some(sel[cur.map(|c| (c + 1) % sel.len()).unwrap_or(0)]);
                } else if k == VK_UP.0 {
                    st.hover = Some(sel[cur.map(|c| (c + sel.len() - 1) % sel.len()).unwrap_or(sel.len() - 1)]);
                } else if k == VK_RETURN.0 {
                    if let Some(h) = st.hover {
                        st.result = Some(Some(h));
                    }
                } else if k == VK_ESCAPE.0 {
                    st.result = Some(None);
                }
            });
        }
        WM_CAPTURECHANGED | WM_CANCELMODE => {
            with(|st| {
                if st.result.is_none() {
                    st.result = Some(None);
                }
            });
        }
        WM_ACTIVATE if (wp.0 & 0xFFFF) == 0 => {
            with(|st| {
                if st.result.is_none() {
                    st.result = Some(None);
                }
            });
        }
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        _ => {}
    }
    DefWindowProcW(h, msg, wp, lp)
}

fn register() {
    use std::sync::Once;
    static ONCE: Once = Once::new();
    ONCE.call_once(|| unsafe {
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: GetModuleHandleW(None).unwrap().into(),
            lpszClassName: w!("WinOrielMenu"),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassW(&wc);
    });
}

pub enum MenuResult {
    Chosen(usize),
    BarClick(i32),
    Dismissed,
}

pub fn popup(owner: HWND, entries: &[Entry], at: Anchor, dpi: f64) -> Option<usize> {
    popup_bubble(owner, entries, at, dpi, None)
}

pub fn popup_bubble(owner: HWND, entries: &[Entry], at: Anchor, dpi: f64, bubble: Option<crate::capsule::BubbleAnchor>) -> Option<usize> {
    match track(owner, entries, at, dpi, false, bubble) {
        MenuResult::Chosen(i) => Some(i),
        _ => None,
    }
}

pub fn bar_popup(owner: HWND, entries: &[Entry], left: i32, top: i32, dpi: f64) -> MenuResult {
    track(owner, entries, Anchor::Below(left, top), dpi, true, None)
}

/// Colourise a white smooth-text pixmap (premultiplied BGRA) to dark ink on light bubble backgrounds.
fn dark_ink(p: &Pixmap) -> Pixmap {
    let mut out = Pixmap::new(p.width(), p.height()).unwrap();
    let mut d = p.data().to_vec();
    for px in d.chunks_exact_mut(4) {
        px[0] = (px[0] as u16 * 20 / 255) as u8;
        px[1] = (px[1] as u16 * 22 / 255) as u8;
        px[2] = (px[2] as u16 * 26 / 255) as u8;
    }
    out.data_mut().copy_from_slice(&d);
    out
}

fn ink_opt(p: Option<Pixmap>, dark: bool) -> Option<Pixmap> {
    p.map(|p| if dark { dark_ink(&p) } else { p })
}

fn fit_smooth_text(text: &str, font: Font, max_w: f64, dpi: f64) -> Option<Pixmap> {
    if max_w <= 8.0 {
        return None;
    }
    let fits = |s: &str| gfx::measure(s, font).0 as f64 / dpi <= max_w;
    if fits(text) {
        return gfx::smooth_text(text, font);
    }
    let mut s = text.to_string();
    while !s.is_empty() && !fits(&format!("{s}…")) {
        s.pop();
    }
    if !s.is_empty() {
        s.push('…');
    }
    gfx::smooth_text(&s, font)
}

fn track(owner: HWND, entries: &[Entry], at: Anchor, dpi: f64, from_bar: bool, bubble: Option<crate::capsule::BubbleAnchor>) -> MenuResult {
    if entries.is_empty() {
        return MenuResult::Dismissed;
    }
    register();
    let font = Font { face: gfx::ui_face(), px: (14.0 * dpi).round() as i32, weight: 400 };
    // texts first: their widths size the panel
    let mut texts: Vec<Option<(Pixmap, Option<Pixmap>)>> = Vec::new();
    let mut rows = Vec::new();
    let (mut y, mut text_w, mut gest_w) = (0.0, 0.0f64, 0.0f64);
    for e in entries {
        match e {
            Entry::Item { text, gesture, enabled, .. } => {
                let t = gfx::smooth_text(text, font);
                let g = if gesture.is_empty() { None } else { gfx::smooth_text(gesture, font) };
                text_w = text_w.max(t.as_ref().map(|p| p.width() as f64 / dpi).unwrap_or(0.0));
                gest_w = gest_w.max(g.as_ref().map(|p| p.width() as f64 / dpi + 28.0).unwrap_or(0.0));
                texts.push(t.map(|t| (t, g)));
                rows.push((y, ITEM_H, *enabled));
                y += ITEM_H;
            }
            Entry::Sep => {
                texts.push(None);
                rows.push((y, SEP_H, false));
                y += SEP_H;
            }
        }
    }
    let m = (MARGIN * dpi).round() as i32;
    let mut bubble_paint = None;
    let mut bubble_glass_src = None;
    let (content_w, wpx, hpx, mut x, mut yy);
    if let Some(b) = bubble {
        use crate::capsule as cap;
        let style = cap::bubble_style();
        let dark_fg = !style.light_fg;
        let panel_w_px = (b.right_px - b.left_px).max(40);
        let cw = ((panel_w_px as f64 / dpi) - 2.0 * PAD).max(40.0);
        let ph = y + 2.0 * PAD;
        content_w = cw;
        let max_text = (content_w - 38.0).max(20.0);
        texts.clear();
        for e in entries {
            match e {
                Entry::Item { text, gesture, .. } => {
                    let t = fit_smooth_text(text, font, max_text, dpi);
                    let tw = t.as_ref().map(|p| p.width() as f64 / dpi).unwrap_or(0.0);
                    let g = if gesture.is_empty() { None } else { fit_smooth_text(gesture, font, (max_text - tw - 12.0).max(0.0), dpi) };
                    texts.push(ink_opt(t, dark_fg).map(|t| (t, ink_opt(g, dark_fg))));
                }
                Entry::Sep => texts.push(None),
            }
        }
        wpx = panel_w_px + 2 * m;
        x = b.left_px - m;
        let overlap_dip = if style.glass { 4.0f32 } else { 0.0 };
        hpx = ((MARGIN + ph + b.radius_dip as f64 + 2.0) * dpi).ceil() as i32;
        yy = b.top_px - ((MARGIN + ph) * dpi).round() as i32;
        if style.glass {
            // Capture once before the menu window is created; menu stays static in place over it.
            let g_reg = windows::Win32::Foundation::RECT {
                left: b.left_px,
                top: (yy + m).max(0),
                right: b.right_px,
                bottom: (b.top_px as f32 + (b.radius_dip + 8.0) * dpi as f32) as i32,
            };
            bubble_glass_src = cap::build_bubble_glass(g_reg, dpi as f32, style);
        }
        bubble_paint = Some((
            cap::BubblePaint {
                style,
                x_dip: MARGIN as f32,
                y_dip: MARGIN as f32,
                w_dip: panel_w_px as f32 / dpi as f32,
                cap_top_dip: (MARGIN + ph) as f32,
                r_cap_dip: b.radius_dip,
                overlap_dip,
                win_screen_x: x as f32,
                win_screen_y: yy as f32,
                glass_src: bubble_glass_src,
            },
            dark_fg,
        ));
    } else {
        content_w = (6.0 + 18.0 + text_w + gest_w + 12.0).max(MIN_W).ceil();
        let (pw, ph) = (content_w + 2.0 * (PAD + MARGIN), y + 2.0 * (PAD + MARGIN));
        wpx = (pw * dpi).ceil() as i32;
        hpx = (ph * dpi).ceil() as i32;
        (x, yy) = match at {
            Anchor::Point(x, y) => (x - m, y - m),
            Anchor::Above(cx, bottom) => (cx - wpx / 2, bottom - hpx + m),
            Anchor::Below(left, top) => (left - m, top - m),
            Anchor::Beside { x: edge, y, rightward } => {
                let left = if rightward { edge - m } else { edge - wpx + m };
                (left, y - hpx / 2)
            }
        };
        unsafe {
            let mon = MonitorFromPoint(POINT { x: x + m, y: yy + m }, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            if GetMonitorInfoW(mon, &mut mi).as_bool() {
                let r = mi.rcMonitor;
                x = x.clamp(r.left - m, (r.right - wpx + m).max(r.left - m));
                if let Anchor::Point(..) = at {
                    if yy + hpx - m > r.bottom {
                        yy -= hpx - 2 * m; // open upwards from the pointer
                    }
                }
                yy = yy.clamp(r.top - m, (r.bottom - hpx + m).max(r.top - m));
            }
        }
    }

    STATE.with(|s| *s.borrow_mut() = Some(State { hover: None, result: None, rows, dpi }));
    let mut surface = Surface::new(wpx as u32, hpx as u32);
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW, w!("WinOrielMenu"), w!("WinOriel Menu"), WS_POPUP,
            x, yy, wpx, hpx, HWND::default(), HMENU::default(), GetModuleHandleW(None).unwrap(), None,
        )
    };
    let Ok(hwnd) = hwnd else {
        STATE.with(|s| *s.borrow_mut() = None);
        return MenuResult::Dismissed;
    };
    let mut drawn_hover = None;
    let mut result = MenuResult::Dismissed;
    unsafe {
        let draw = |surface: &mut Option<Surface>, hover: Option<usize>| {
            if let Some(sf) = surface.as_mut() {
                paint(sf, entries, &texts, hover, content_w, dpi, bubble_paint.as_ref(), true);
                sf.present(hwnd, x, yy);
            }
        };
        draw(&mut surface, None);
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        let previous = GetForegroundWindow();
        let _ = SetForegroundWindow(hwnd);
        let _ = SetFocus(hwnd);
        SetCapture(hwnd);
        let mut pressed_bar = false;
        let mut msg = MSG::default();
        loop {
            if let Some(r) = with(|st| st.result).flatten() {
                if let Some(i) = r { result = MenuResult::Chosen(i); }
                break;
            }
            if GetCapture() != hwnd {
                // something took the capture without telling us (a shell popup): treat as dismiss
                break;
            }
            if !GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
                PostQuitMessage(msg.wParam.0 as i32);
                break;
            }
            // The popup owns capture, including over its shadow and neighbouring bar titles.
            if from_bar && msg.hwnd == hwnd && matches!(msg.message, WM_LBUTTONDOWN | WM_LBUTTONUP) {
                let mut bar = windows::Win32::Foundation::RECT::default();
                let over_bar = GetWindowRect(owner, &mut bar).is_ok()
                    && msg.pt.x >= bar.left && msg.pt.x < bar.right && msg.pt.y >= bar.top && msg.pt.y < bar.bottom;
                if msg.message == WM_LBUTTONDOWN && over_bar {
                    pressed_bar = true;
                    continue;
                }
                if msg.message == WM_LBUTTONUP && pressed_bar {
                    if over_bar { result = MenuResult::BarClick(msg.pt.x - bar.left); }
                    break;
                }
            }
            // keys go to the menu even if the owner still has focus
            if msg.message == WM_KEYDOWN {
                msg.hwnd = hwnd;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
            let hover = with(|st| st.hover).flatten();
            if hover != drawn_hover {
                drawn_hover = hover;
                draw(&mut surface, hover);
            }
        }
        STATE.with(|s| *s.borrow_mut() = None);
        let _ = ReleaseCapture();
        // Destroying an active unowned popup lets Windows select an unrelated app.
        if from_bar && GetForegroundWindow() == hwnd && IsWindow(previous).as_bool() {
            let _ = SetForegroundWindow(previous);
        }
        let _ = DestroyWindow(hwnd);
        if !owner.0.is_null() {
            crate::ensure_no_activate(owner);
        }
    }
    result
}

#[allow(clippy::too_many_arguments)]
fn paint(sf: &mut Surface, entries: &[Entry], texts: &[Option<(Pixmap, Option<Pixmap>)>], hover: Option<usize>, cw: f64, dpi: f64, bubble: Option<&(crate::capsule::BubblePaint, bool)>, shadow: bool) {
    let (pw, ph) = (sf.w as f64 / dpi - 2.0 * MARGIN, sf.h as f64 / dpi - 2.0 * MARGIN);
    let mut pm = sf.pixmap();
    pm.fill(Color::TRANSPARENT);
    let base = Transform::from_scale(dpi as f32, dpi as f32);
    let mut paint = Paint { anti_alias: true, ..Default::default() };
    if let Some((bp, _)) = bubble {
        if crate::capsule::paint_bubble_bg(&mut pm, base, bp, shadow).is_none() {
            return;
        }
    } else {
        let Some(panel) = gfx::rrect(MARGIN as f32, MARGIN as f32, pw as f32, ph as f32, 10.0) else { return };
        if let Some(sp) = panel.clone().transform(base.pre_translate(0.0, 5.0)) {
            if let Some((sh, ox, oy)) = gfx::shadow(&sp, (20.0 * dpi) as f32 / 2.0, (0, 0, 0, 0x73)) {
                pm.draw_pixmap(ox.round() as i32, oy.round() as i32, sh.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
            }
        }
        paint.blend_mode = tiny_skia::BlendMode::Clear;
        pm.fill_path(&panel, &paint, FillRule::Winding, base, None);
        paint.blend_mode = tiny_skia::BlendMode::SourceOver;
        paint.set_color(Color::from_rgba8(0x2E, 0x2A, 0x2A, 0xEE));
        pm.fill_path(&panel, &paint, FillRule::Winding, base, None);
        paint.set_color(Color::from_rgba8(255, 255, 255, 0x4D));
        pm.stroke_path(&panel, &paint, &Stroke { width: 0.8, ..Default::default() }, base, None);
    }
    let dark_fg = bubble.is_some_and(|(_, d)| *d);
    let (left, top) = (MARGIN + PAD, MARGIN + PAD);
    let mut y = top;
    let check_raw = gfx::smooth_text("✓", Font { face: gfx::ui_face(), px: (12.0 * dpi).round() as i32, weight: 400 });
    let check = ink_opt(check_raw, dark_fg);
    for (i, e) in entries.iter().enumerate() {
        match e {
            Entry::Sep => {
                if let Some(r) = tiny_skia::Rect::from_xywh((left + 10.0) as f32, (y + 5.0) as f32, (cw - 20.0).max(4.0) as f32, 1.0) {
                    if dark_fg { paint.set_color(Color::from_rgba8(20, 22, 26, 0x24)); } else { paint.set_color(Color::from_rgba8(255, 255, 255, 0x2E)); }
                    pm.fill_rect(r, &paint, base, None);
                }
                y += SEP_H;
            }
            Entry::Item { enabled, checked, .. } => {
                let op = if *enabled { 1.0 } else { 0.4 };
                if hover == Some(i) && *enabled {
                    if let Some(hl) = gfx::rrect(left as f32, y as f32, cw as f32, ITEM_H as f32, 5.0) {
                        paint.set_color(Color::from_rgba8(0xFF, 0x84, 0x0A, 0xFF));
                        pm.fill_path(&hl, &paint, FillRule::Winding, base, None);
                    }
                }
                if let Some((t, g)) = &texts[i] {
                    let ty = ((y + (ITEM_H - t.height() as f64 / dpi) / 2.0) * dpi).round() as f32;
                    let pp = PixmapPaint { opacity: op, ..Default::default() };
                    pm.draw_pixmap(0, 0, t.as_ref(), &pp, Transform::from_translate(((left + 24.0) * dpi).round() as f32, ty), None);
                    if let Some(g) = g {
                        let gx = ((left + cw - 12.0) * dpi).round() as f32 - g.width() as f32;
                        let gp = PixmapPaint { opacity: op * 0.72, ..Default::default() };
                        pm.draw_pixmap(0, 0, g.as_ref(), &gp, Transform::from_translate(gx, ty), None);
                    }
                    if *checked {
                        if let Some(c) = &check {
                            let cx = ((left + 6.0 + 9.0) * dpi).round() as f32 - c.width() as f32 / 2.0;
                            let cy = ((y + ITEM_H / 2.0) * dpi).round() as f32 - c.height() as f32 / 2.0;
                            pm.draw_pixmap(0, 0, c.as_ref(), &pp, Transform::from_translate(cx, cy), None);
                        }
                    }
                }
                y += ITEM_H;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bubble_menu_layout_matches_capsule_width_and_follows_anchor() {
        let entries = vec![Entry::named("Window"), Entry::Sep, Entry::named("Pin to Taskbar"), Entry::named("Settings")];
        let style = crate::capsule::PlateStyle::default();
        let dpi = 1.5;
        let a = crate::capsule::BubbleAnchor { left_px: 400, right_px: 1000, top_px: 1533, radius_dip: 21.0 };
        let l = bubble_layout(&entries, a, dpi, style);
        let m = (MARGIN * dpi).round() as i32;
        assert_eq!(l.wpx, (1000 - 400) + 2 * m);
        assert_eq!(l.x, 400 - m);
        assert!((l.paint.w_dip - 600.0 / 1.5).abs() < 0.01);
        assert_eq!(l.paint.win_screen_x as i32, l.x);
        assert_eq!(l.paint.win_screen_y as i32, l.y);
        assert_eq!(l.rows.len(), entries.len());

        // Widening / moving the capsule (e.g. hover magnification) updates the bubble width and x.
        let a2 = crate::capsule::BubbleAnchor { left_px: 380, right_px: 1040, top_px: 1533, radius_dip: 21.0 };
        let l2 = bubble_layout(&entries, a2, dpi, style);
        assert_eq!(l2.wpx, (1040 - 380) + 2 * m);
        assert_eq!(l2.x, 380 - m);
        assert!((l2.paint.w_dip - 660.0 / 1.5).abs() < 0.01);
    }
}
