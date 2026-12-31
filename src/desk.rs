//! Widgets on the desktop itself, cards in the chosen look that lie on the desktop under every window. They hold to
//! each other like magnets: next to each other there is always the same chosen gap, one that grows pushes the others
//! on, and their edges stay in line (`place`). What is on them, and what a press does, is told in `cards`.
use crate::base::*;
use crate::cards::{Card, KINDS, WIDE, Wish};
use crate::look::*;
use crate::place::{self, R};
use crate::settings::{Settings, folder};
use crate::{cards, rules};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, SetFocus, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VIRTUAL_KEY};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

pub const CLASS: PCWSTR = w!("DocktDesk");
/// Writes what stands on the desktop into `desk.txt`'s neighbour `desk-state.txt`, for the tests.
pub const WM_STATE: u32 = WM_APP + 110;
const WM_CHOSEN: u32 = WM_APP + 111;
/// The settings changed: the look is read again.
pub const WM_READ: u32 = WM_APP + 112;
const WM_MOUSELEAVE: u32 = 0x02A3;
/// The keyboard came to a card that nobody pressed.
const WM_UNASKED: u32 = WM_APP + 113;

/// The timers of a card: its movement, its own news, the look whether the desktop came over it, the screens.
const MOVES: usize = 1;
const NEWS: usize = 2;
const LIFTS: usize = 3;
const SCREENS: usize = 4;
const OUTSIDE: usize = 5;

/// Small, medium and large: how much of its full 336 points a card takes.
const SIZES: [(&str, f32); 3] = [("Small", 0.64), ("Medium", 0.8), ("Large", 1.)];
/// The room to the edge of the screen, and how near a card must be let go to hold to another.
const EDGE: f32 = 12.;
const REACH: f32 = 40.;
/// How far the mouse goes before a press is a carrying.
const CARRY: i32 = 5;

/// Somebody wants the times of prayer.
pub static PRAYS: AtomicBool = AtomicBool::new(false);

// ---------------------------------------------------------------- how they look

/// What can be chosen for all cards, or for one alone.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Knob {
    Gap,
    Size,
    Round,
    Clear,
    Text,
}
impl Knob {
    /// Its name in the file, what people read, and from where to where it goes.
    pub fn about(self) -> (&'static str, &'static str, f32, f32) {
        match self {
            Knob::Gap => ("gap", "Spacing", 0., 48.),
            Knob::Size => ("size", "Size", 0.5, 1.5),
            Knob::Round => ("round", "Corners", 0., 48.),
            Knob::Clear => ("clear", "Transparency", 0., 0.8),
            Knob::Text => ("text", "Text size", 0.85, 1.25),
        }
    }
    /// The number as people read it.
    pub fn said(self, value: f32) -> String {
        match self {
            Knob::Gap | Knob::Round => format!("{value:.0}"),
            _ => format!("{:.0}%", value * 100.),
        }
    }
    fn step(self, value: f32) -> f32 {
        let (_, _, from, to) = self.about();
        let step = match self { Knob::Gap | Knob::Round => 1., Knob::Size => 0.02, _ => 0.05 };
        ((value / step).round() * step).between(from, to)
    }
}
const KNOBS: [Knob; 4] = [Knob::Size, Knob::Round, Knob::Clear, Knob::Text];

/// The choices for all, or what one card has chosen for itself (`None`: as all).
#[derive(Clone, Default, PartialEq, Debug)]
struct Own {
    knobs: [Option<f32>; 4],
    colour: Option<Option<u32>>,
}
/// What a card looks like in the end.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Style {
    pub size: f32,
    pub round: f32,
    pub clear: f32,
    pub text: f32,
    pub colour: Option<u32>,
}
const USUAL: Style = Style { size: 0.8, round: 26., clear: 0., text: 1., colour: None };
const GAP: f32 = 16.;

#[derive(Clone, PartialEq, Debug)]
struct Styles {
    gap: f32,
    all: Own,
    one: Vec<Own>,
}
impl Default for Styles {
    fn default() -> Self {
        Styles { gap: GAP, all: Own::default(), one: vec![Own::default(); KINDS.len()] }
    }
}
impl Styles {
    fn of(&self, kind: Option<usize>) -> Style {
        let one = kind.map(|k| &self.one[k]);
        let knob = |n: usize, usual: f32| one.and_then(|o| o.knobs[n]).or(self.all.knobs[n]).unwrap_or(usual);
        Style {
            size: knob(0, USUAL.size),
            round: knob(1, USUAL.round),
            clear: knob(2, USUAL.clear),
            text: knob(3, USUAL.text),
            colour: one.and_then(|o| o.colour).or(self.all.colour).flatten(),
        }
    }

    /// "gap 16", "all size 0.8", "song colour FF8800".
    fn written(&self) -> String {
        let mut out = format!("gap {}\r\n", self.gap);
        for (name, own) in std::iter::once(("all", &self.all)).chain(KINDS.iter().map(|k| k.0).zip(&self.one)) {
            for (knob, value) in KNOBS.iter().zip(own.knobs) {
                if let Some(v) = value {
                    out += &format!("{name} {} {v}\r\n", knob.about().0);
                }
            }
            if let Some(c) = own.colour {
                out += &format!("{name} colour {}\r\n", c.map_or("style".into(), |c| format!("{c:06X}")));
            }
        }
        out
    }

    fn from(text: &str) -> Styles {
        let mut s = Styles::default();
        for line in text.lines() {
            let words: Vec<&str> = line.split_whitespace().collect();
            match words[..] {
                ["gap", v] => s.gap = v.parse().map_or(GAP, |v| Knob::Gap.step(v)),
                [name, what, v] => {
                    let own = match KINDS.iter().position(|k| k.0 == name) {
                        Some(k) => &mut s.one[k],
                        None if name == "all" => &mut s.all,
                        None => continue,
                    };
                    if what == "colour" {
                        own.colour = Some(u32::from_str_radix(v, 16).ok());
                    } else if let (Some(n), Ok(v)) = (KNOBS.iter().position(|k| k.about().0 == what), v.parse::<f32>()) {
                        own.knobs[n] = Some(v.between(KNOBS[n].about().2, KNOBS[n].about().3));
                    }
                }
                _ => {}
            }
        }
        s
    }
}

// ---------------------------------------------------------------- the cards

struct Widget {
    hwnd: HWND,
    canvas: Canvas,
    card: Card,
    look: Look,
    style: Style,
    /// Where it belongs, and where it is on its way there: across, down, wide, tall, each with its speed.
    home: R,
    now: [(f32, f32); 4],
    stepped: u64,
    /// Held down: where in the window; whether it has been carried from its place, or something on it is pulled.
    held: Option<(i32, i32)>,
    carried: bool,
    pulls: bool,
    /// The keyboard is on this card.
    keys: bool,
    born: u64,
    pace: u32,
    /// Lifted above the desktop while Windows shows the desktop over everything.
    raised: bool,
    /// Until when it looks whether the desktop was laid over it.
    look_until: u64,
    /// How far it has faded because something you can see through is open over it: 1 is gone.
    faded: f32,
}

/// One card is carried: where all stood before, the icons they keep clear of, and where all would stand now.
struct Drag {
    was: Vec<R>,
    icons: Vec<R>,
    laid: Option<Vec<R>>,
}

struct Desk {
    styles: Styles,
    /// The gap in points of the screen the cards stand in now.
    gap: i32,
    widgets: Vec<Widget>,
    drag: Option<Drag>,
    /// How the screens are now, and how all stood with every other way they have been: a game that turns the screen smaller or
    /// a screen pulled out for a while must not cost anybody their order.
    screens: String,
    known: Vec<(String, Vec<(usize, i32, i32)>)>,
    /// The card that has grown to show more, and where all stood before: there they go back to.
    open: Option<(HWND, Vec<R>)>,
}

thread_local! {
    static THE: RefCell<Option<Desk>> = const { RefCell::new(None) };
    /// The card that was pressed for the keyboard.
    static ASKED: std::cell::Cell<isize> = const { std::cell::Cell::new(0) };
}

fn with<R>(f: impl FnOnce(&mut Desk) -> R) -> Option<R> {
    THE.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(f)))
}

fn file() -> String {
    join(&folder(), "desk.txt")
}
fn look_file() -> String {
    join(&folder(), "desk-look.txt")
}

/// The part of a screen the cards may use, by the middle of this place, and how large that screen shows things.
fn area_of(r: &R) -> (R, f32) {
    let mut about = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let (mut dpi, mut other) = (96, 96);
    unsafe {
        let screen = MonitorFromPoint(POINT { x: (r.l + r.r) / 2, y: (r.t + r.b) / 2 }, MONITOR_DEFAULTTONEAREST);
        _ = GetMonitorInfoW(screen, &mut about);
        _ = windows::Win32::UI::HiDpi::GetDpiForMonitor(screen, windows::Win32::UI::HiDpi::MDT_EFFECTIVE_DPI, &mut dpi, &mut other);
    }
    let scale = dpi as f32 / 96.;
    let (edge, w) = ((EDGE * scale).round() as i32, about.rcWork);
    (R { l: w.left + edge, t: w.top + edge, r: w.right - edge, b: w.bottom - edge }, scale)
}

/// The main screen.
fn main_screen() -> R {
    unsafe { R { l: 0, t: 0, r: GetSystemMetrics(SM_CXSCREEN), b: GetSystemMetrics(SM_CYSCREEN) } }
}

/// How wide and tall a card is there. A tall one is as tall as two low ones with the gap between them.
fn size_of_card(kind: usize, size: f32, scale: f32, gap: i32, grown: bool) -> (i32, i32) {
    let (w, low) = ((WIDE * size * scale).round() as i32, (WIDE / 2. * size * scale).round() as i32);
    (w, if KINDS[kind].3 || grown { 2 * low + gap } else { low })
}

fn known_file() -> String {
    join(&folder(), "desk-screens.txt")
}

/// The screens there are, each with its place, its size and its scale.
fn screens() -> String {
    unsafe extern "system" fn one(m: HMONITOR, _: HDC, _: *mut RECT, to: LPARAM) -> windows::core::BOOL {
        let mut about = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let (mut dpi, mut other) = (96, 96);
        unsafe {
            _ = GetMonitorInfoW(m, &mut about);
            _ = windows::Win32::UI::HiDpi::GetDpiForMonitor(m, windows::Win32::UI::HiDpi::MDT_EFFECTIVE_DPI, &mut dpi, &mut other);
            let r = about.rcMonitor;
            (*(to.0 as *mut Vec<String>)).push(format!("{},{},{},{},{dpi}", r.left, r.top, r.right, r.bottom));
        }
        true.into()
    }
    let mut all: Vec<String> = Vec::new();
    unsafe { _ = EnumDisplayMonitors(None, None, Some(one), LPARAM(&mut all as *mut _ as isize)) };
    all.sort();
    all.join(" ")
}

impl Desk {
    /// The screens are others now: all goes to where it stood when they were like this before.
    fn moved_in(&mut self) {
        let now = screens();
        if now.is_empty() || now == self.screens {
            return;
        }
        self.shut();
        self.screens = now;
        let Some(stood) = self.known.iter().find(|k| k.0 == self.screens).map(|k| k.1.clone()) else { return };
        self.gap = self.gap_of(self.styles.gap);
        for w in &mut self.widgets {
            if let Some(&(_, x, y)) = stood.iter().find(|s| s.0 == w.card.kind) {
                let scale = area_of(&place::at(x, y, 100, 100)).1;
                let (wide, tall) = size_of_card(w.card.kind, self.styles.of(Some(w.card.kind)).size, scale, self.gap, false);
                w.home = place::at(x, y, wide, tall);
            }
        }
    }

    fn save(&mut self) {
        let mut out = String::new();
        let stand: Vec<(usize, i32, i32)> = self.widgets.iter().enumerate().map(|(n, w)| {
            let home = self.open.as_ref().and_then(|o| o.1.get(n)).unwrap_or(&w.home);
            (w.card.kind, home.l, home.t)
        }).collect();
        self.known.retain(|k| k.0 != self.screens);
        self.known.insert(0, (self.screens.clone(), stand));
        self.known.truncate(8);
        let lines: String = self.known.iter().flat_map(|(on, all)| all.iter().map(move |(kind, x, y)| format!("{on}\t{}\t{x}\t{y}\r\n", KINDS[*kind].0))).collect();
        _ = crate::base::keep(known_file(), lines);
        out += &format!("screens\t{}\r\n", self.screens);
        for (n, w) in self.widgets.iter().enumerate() {
            // One that has grown does so for a moment only: what is kept is how all stood before.
            let home = self.open.as_ref().and_then(|o| o.1.get(n)).unwrap_or(&w.home);
            let near = (0..SIZES.len()).min_by_key(|n| ((SIZES[*n].1 - w.style.size).abs() * 1000.) as i32).unwrap_or(1);
            out += &format!("{}\t{}\t{}\t{near}\r\n", w.card.name(), home.l, home.t);
        }
        _ = crate::base::keep(file(), out);
        PRAYS.store(self.widgets.iter().any(|w| w.card.name() == "prayer"), Ordering::Relaxed);
    }

    fn gap_of(&self, gap: f32) -> i32 {
        (gap * area_of(&main_screen()).1).round() as i32
    }

    /// All cards as `place` wants to know them, with the sizes the chosen look gives them.
    fn cards(&self, gap: i32) -> Vec<place::Card> {
        self.widgets.iter().map(|w| {
            let (area, scale) = area_of(&w.home);
            let (wide, tall) = size_of_card(w.card.kind, self.styles.of(Some(w.card.kind)).size, scale, gap, w.card.grown);
            place::Card { was: w.home, w: wide, h: tall, area }
        }).collect()
    }

    fn reach(&self) -> i32 {
        (REACH * area_of(&main_screen()).1) as i32
    }

    /// The card grows to show the rest of what it knows, and the others make way for it. Pressed again it goes back.
    fn grow(&mut self, hwnd: HWND) {
        if self.shut() == Some(hwnd) {
            return;
        }
        let Some(n) = self.widgets.iter().position(|w| w.hwnd == hwnd && w.card.grows()) else { return };
        let was: Vec<R> = self.widgets.iter().map(|w| w.home).collect();
        self.widgets[n].card.grown = true;
        self.widgets[n].card.opened();
        let all = self.cards(self.gap);
        let laid = place::again(&all, &icons(), place::Gap { was: self.gap, now: self.gap, reach: self.reach() });
        self.open = Some((hwnd, was));
        // It opens where it was pressed: a way in which it would have to leave for another column is none.
        let stays = |a: &R, b: &R| a.l < b.l + b.w() && b.l < a.l + a.w() && a.t < b.t + b.h() && b.t < a.t + a.h();
        if laid.fits && stays(&laid.at[n], &all[n].was) {
            self.go(&laid.at);
        } else {
            // No room to make way: it lies over its neighbours until it is shut, all of it on the screen.
            let (c, w) = (all[n], &mut self.widgets[n]);
            w.home = place::at(c.was.l, c.was.t.min(c.area.b - c.h).max(c.area.t), c.w, c.h);
            w.go();
            for w in self.widgets.iter().filter(|w| w.hwnd != hwnd && !w.raised) {
                unsafe { _ = SetWindowPos(w.hwnd, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
            }
            if self.widgets[n].raised {
                unsafe { _ = SetWindowPos(hwnd, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
            }
        }
        unsafe { SetTimer(Some(hwnd), OUTSIDE, 40, None) };
    }

    /// The card that has grown goes back, and all others to where they stood. Which one it was.
    fn shut(&mut self) -> Option<HWND> {
        let (hwnd, was) = self.open.take()?;
        unsafe { _ = KillTimer(Some(hwnd), OUTSIDE) };
        for w in &mut self.widgets {
            w.card.grown = false;
        }
        self.go(&was);
        Some(hwnd)
    }

    /// The sizes or the gap changed: everything makes way or closes up, and glides there. False: they would not fit any
    /// more, and nothing was changed.
    fn lay(&mut self, must: bool) -> bool {
        self.shut();
        let gap = self.gap_of(self.styles.gap);
        let laid = place::again(&self.cards(gap), &icons(), place::Gap { was: self.gap, now: gap, reach: self.reach() });
        if !laid.fits && !must {
            return false;
        }
        self.gap = gap;
        self.go(&laid.at);
        true
    }

    fn go(&mut self, to: &[R]) {
        for (w, r) in self.widgets.iter_mut().zip(to) {
            w.home = *r;
            w.go();
        }
    }

    /// The first free place for a card of this size: down the right side of the main screen, then further left.
    fn free(&self, wide: i32, tall: i32, icons: &[R]) -> Option<R> {
        let (area, _) = area_of(&main_screen());
        let gap = self.gap.max(self.gap_of(self.styles.gap));
        let mut tops: Vec<i32> = self.widgets.iter().map(|w| w.home.b + gap).filter(|t| *t > area.t).collect();
        tops.push(area.t);
        tops.sort();
        // Under the edges that are there already, before a new column is begun.
        let mut rights: Vec<i32> = self.widgets.iter().flat_map(|w| [w.home.r, w.home.l - gap]).filter(|r| *r <= area.r).collect();
        rights.push(area.r);
        rights.sort_by_key(|r| -r);
        rights.dedup();
        for r in rights {
            for t in &tops {
                let at = place::at(r - wide, *t, wide, tall);
                if at.l >= area.l && at.b <= area.b && !self.widgets.iter().any(|w| w.home.hits(&at, gap)) && !icons.iter().any(|i| i.hits(&at, 0)) {
                    return Some(at);
                }
            }
        }
        None
    }

    /// Puts a kind on the desktop, at this place or at the first free one. False: there was none.
    fn add(&mut self, kind: usize, at: Option<(i32, i32)>) -> bool {
        if self.widgets.iter().any(|w| w.card.kind == kind) {
            return true;
        }
        self.shut();
        let gap = self.gap_of(self.styles.gap);
        let home = match at {
            Some((x, y)) => {
                let (_, scale) = area_of(&place::at(x, y, 100, 100));
                let (w, h) = size_of_card(kind, self.styles.of(Some(kind)).size, scale, gap, false);
                place::at(x, y, w, h)
            }
            None => {
                let (icons, scale) = (icons(), area_of(&main_screen()).1);
                let mut found = None;
                // Where the chosen size finds no room any more, a smaller one may.
                for size in [None, Some(0.8), Some(0.64), Some(0.5)] {
                    let own = self.styles.of(Some(kind)).size;
                    if size.is_some_and(|s| s >= own) {
                        continue;
                    }
                    let (w, h) = size_of_card(kind, size.unwrap_or(own), scale, gap, false);
                    if let Some(r) = self.free(w, h, &icons) {
                        if size.is_some() {
                            self.styles.one[kind].knobs[0] = size;
                            _ = crate::base::keep(look_file(), self.styles.written());
                        }
                        found = Some(r);
                        break;
                    }
                }
                match found {
                    Some(r) => r,
                    None => return false,
                }
            }
        };
        unsafe {
            let instance = GetModuleHandleW(None).unwrap_or_default();
            let style = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP;
            let Ok(hwnd) = CreateWindowExW(style, CLASS, &h(&format!("{} {}", crate::NAME, KINDS[kind].1)), WS_POPUP, home.l, home.t, home.w(), home.h(), None, None, Some(instance.into()), None) else { return false };
            let (style, theme) = (self.styles.of(Some(kind)), self.theme(kind));
            let Ok(canvas) = Canvas::new(hwnd, &theme) else { return false };
            let now = [home.l, home.t, home.w(), home.h()].map(|v| (v as f32, 0.));
            let mut widget = Widget { hwnd, canvas, card: Card::new(kind), look: Look::read(&theme), style, home, now, stepped: ticks(), held: None, carried: false, pulls: false, keys: false, born: ticks(), pace: 0, raised: false, look_until: 0, faded: 0. };
            widget.set(true);
            _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            crate::beat::on(hwnd, MOVES);
            widget.keep_pace();
            self.widgets.push(widget);
        }
        true
    }

    fn theme(&self, kind: usize) -> Theme {
        let mut theme = Settings::load().theme_of(crate::settings::DESK);
        let style = self.styles.of(Some(kind));
        theme.text = style.text;
        if style.colour.is_some() {
            theme.own.colour = style.colour;
        }
        theme
    }

    /// The look was changed: every card takes it.
    fn wear(&mut self) {
        for n in 0..self.widgets.len() {
            let kind = self.widgets[n].card.kind;
            let theme = self.theme(kind);
            let style = self.styles.of(Some(kind));
            let w = &mut self.widgets[n];
            (w.look, w.style) = (Look::read(&theme), style);
            _ = w.canvas.set_fonts(&theme);
            w.redraw();
        }
    }

    fn at(&mut self, hwnd: HWND) -> Option<&mut Widget> {
        self.widgets.iter_mut().find(|w| w.hwnd == hwnd)
    }

    fn remove(&mut self, hwnd: HWND) {
        self.shut();
        if let Some(n) = self.widgets.iter().position(|w| w.hwnd == hwnd) {
            let w = self.widgets.remove(n);
            unsafe {
                crate::beat::off(w.hwnd, MOVES);
                _ = DestroyWindow(w.hwnd);
            }
        }
        self.save();
    }

    /// The card is carried to where the mouse has it: the others make way for it while it moves.
    fn carry(&mut self, n: usize, over: R) {
        if self.drag.is_none() {
            self.shut();
            self.drag = Some(Drag { was: self.widgets.iter().map(|w| w.home).collect(), icons: icons(), laid: None });
        }
        let gap = place::Gap { was: self.gap, now: self.gap, reach: self.reach() };
        let Some(drag) = &self.drag else { return };
        let mut all = self.cards(self.gap);
        for (c, was) in all.iter_mut().zip(&drag.was) {
            c.was = *was;
        }
        // On another screen it has that one's size.
        let (area, scale) = area_of(&over);
        let kind = self.widgets[n].card.kind;
        (all[n].w, all[n].h) = size_of_card(kind, self.styles.of(Some(kind)).size, scale, self.gap, false);
        all[n].area = area;
        let laid = place::held(&all, &drag.icons, gap, n, place::at(over.l, over.t, all[n].w, all[n].h));
        let was = drag.was.clone();
        let to = if laid.fits { laid.at.clone() } else { was };
        if let Some(drag) = &mut self.drag {
            drag.laid = laid.fits.then_some(laid.at);
        }
        for (i, w) in self.widgets.iter_mut().enumerate() {
            if i != n && w.home != to[i] {
                w.home = to[i];
                w.go();
            }
        }
    }

    /// Let go: all glide to where they belong now. Where there was no room, everything goes back.
    fn drop(&mut self) {
        let Some(drag) = self.drag.take() else { return };
        let to = drag.laid.unwrap_or(drag.was);
        self.go(&to);
        self.save();
    }
}

/// Where the icons of the desktop lie, on the screen. Empty when they are hidden or Windows does not say.
fn icons() -> Vec<R> {
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Shell::Common::ITEMIDLIST;
    use windows::Win32::UI::Shell::*;
    let mut found = Vec::new();
    unsafe {
        let look = || -> Result<Vec<R>> {
            let mut found = Vec::new();
            let windows: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
            let mut hwnd = 0i32;
            use windows::Win32::System::Variant::{VARIANT, VT_I4};
            // The desktop among the places of the shell: the whole number 0.
            let mut desktop = VARIANT::default();
            (*desktop.Anonymous.Anonymous).vt = VT_I4;
            let none = VARIANT::default();
            let shown = windows.FindWindowSW(&desktop, &none, SWC_DESKTOP, &mut hwnd, SWFO_NEEDDISPATCH)?;
            let provider: IServiceProvider = shown.cast()?;
            let browser: IShellBrowser = provider.QueryService(&SID_STopLevelBrowser)?;
            let view = browser.QueryActiveShellView()?;
            let folder: IFolderView2 = view.cast()?;
            if folder.GetCurrentFolderFlags()? & FWF_NOICONS.0 as u32 != 0 {
                return Ok(found);
            }
            let mut step = POINT::default();
            _ = folder.GetSpacing(&mut step);
            let (step_x, step_y) = (if step.x > 0 { step.x } else { 76 }, if step.y > 0 { step.y } else { 100 });
            // The list of icons spans every screen: its corner is the corner of all of them together.
            let (ox, oy) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN));
            let all: IEnumIDList = folder.Items(SVGIO_ALLVIEW)?;
            loop {
                let mut one: [*mut ITEMIDLIST; 1] = [std::ptr::null_mut()];
                let mut got = 0u32;
                if all.Next(&mut one, Some(&mut got)).is_err() || got == 0 || one[0].is_null() {
                    break;
                }
                if let Ok(at) = folder.GetItemPosition(one[0]) {
                    found.push(place::at(ox + at.x, oy + at.y, step_x, step_y));
                }
                CoTaskMemFree(Some(one[0] as *const _));
                if found.len() > 600 {
                    break;
                }
            }
            Ok(found)
        };
        if let Ok(list) = look() {
            found = list;
        }
    }
    found
}

impl Widget {
    fn redraw(&self) {
        unsafe { _ = InvalidateRect(Some(self.hwnd), None, false) }
    }

    /// Something you can see through lies open over it.
    fn covered(&self) -> bool {
        let (at, mut both) = (RECT { left: self.home.l, top: self.home.t, right: self.home.r, bottom: self.home.b }, RECT::default());
        let over = OVER.lock().unwrap_or_else(|e| e.into_inner());
        over.iter().flatten().any(|o| unsafe { IntersectRect(&mut both, o, &at) }.as_bool())
    }

    /// It sets out for where it belongs.
    fn go(&mut self) {
        if !crate::beat::moves(self.hwnd, MOVES) {
            self.stepped = ticks();
        }
        crate::beat::on(self.hwnd, MOVES);
    }

    /// The window goes to where the card is now. What is on it grows and shrinks with it.
    fn set(&mut self, whole: bool) {
        let [x, y, w, h] = self.now.map(|v| v.0.round() as i32);
        let mut at = RECT::default();
        unsafe {
            _ = GetWindowRect(self.hwnd, &mut at);
            let sized = whole || (at.right - at.left, at.bottom - at.top) != (w, h);
            if sized || (at.left, at.top) != (x, y) {
                let place = if whole { Default::default() } else { SWP_NOZORDER };
                _ = SetWindowPos(self.hwnd, Some(if self.raised { HWND_TOP } else { HWND_BOTTOM }), x, y, w, h, SWP_NOACTIVATE | place | if sized { Default::default() } else { SWP_NOSIZE });
            }
            if sized {
                self.fit();
                if !whole {
                    self.paint();
                }
            }
        }
    }

    /// However large the window is, the card is as many points wide as ever.
    fn fit(&self) {
        self.canvas.fit(self.now[2].0.round() * 96. / (WIDE * unsafe { GetDpiForWindow(self.hwnd) }.max(1) as f32));
        self.canvas.resize();
    }

    /// One step on its way. False when it has arrived and nothing on it moves either.
    fn step(&mut self) -> bool {
        let passed = ticks().saturating_sub(self.stepped).min(40) as f32;
        self.stepped = ticks();
        let aim = [self.home.l, self.home.t, self.home.w(), self.home.h()].map(|v| v as f32);
        let mut on = false;
        for n in 0..4 {
            // Where it is while it is carried is the mouse's business.
            if n < 2 && self.carried {
                continue;
            }
            let (at, speed) = &mut self.now[n];
            if rules::still() { (*at, *speed) = (aim[n], 0.) } else { (*at, *speed) = rules::glide(*at, *speed, aim[n], passed) }
            if (*at - aim[n]).abs() < 0.4 && speed.abs() < 0.02 { (*at, *speed) = (aim[n], 0.) } else { on = true }
        }
        let aim = if self.covered() { 1. } else { 0. };
        if self.faded != aim {
            let step = if rules::still() { 1. } else { passed / 140. };
            self.faded = if aim > self.faded { (self.faded + step).min(1.) } else { (self.faded - step).max(0.) };
            on = true;
        }
        self.set(false);
        on || ticks() - self.born < 500
    }

    /// Where the mouse is, in the card's own points.
    fn point(&self, l: LPARAM) -> (f32, f32) {
        let s = self.canvas.scale();
        (self.canvas.flip_x((l.0 & 0xFFFF) as i16 as f32 / s), (l.0 >> 16 & 0xFFFF) as i16 as f32 / s)
    }

    fn hit(&self, l: LPARAM) -> Option<cards::Hit> {
        let (x, y) = self.point(l);
        self.card.zones.iter().find(|z| z.0.has(dot(x, y))).map(|z| z.1)
    }

    /// A stopwatch that runs shows its tenths; most cards have news once a second.
    fn keep_pace(&mut self) {
        let pace = self.card.pace();
        if pace != self.pace {
            self.pace = pace;
            unsafe { SetTimer(Some(self.hwnd), NEWS, pace, None) };
        }
    }

    fn paint(&mut self) {
        // It comes softly.
        let come = crate::peek::ease((ticks() - self.born) as f32 / 320.);
        if !self.canvas.begin(rgb(0, 0.)) {
            return;
        }
        let hot = self.card.hot;
        self.canvas.touched(hot.filter(|h| h.0 != cards::What::Face).and_then(|h| self.card.zones.iter().find(|z| z.1 == h).map(|z| z.0)));
        if self.canvas.lost.replace(false) {
            self.card.lost();
        }
        let high = self.now[3].0.round() / self.canvas.scale();
        self.canvas.mirror(crate::words::arabic(), WIDE);
        self.canvas.veil(come * (1. - rules::ease(self.faded)));
        let whole = rect(0., 0., WIDE, high);
        let begun = self.canvas.faint(1. - self.style.clear);
        self.canvas.surface(whole, self.style.round, &self.look);
        self.canvas.whole_again(begun);
        let corner = self.look.corner(self.style.round, high);
        // Under the mouse it is a breath lighter, carried a little more, so that it reads as lifted.
        let light = if self.carried { 0.07 } else if hot.is_some() { 0.025 } else { 0. };
        if light > 0. {
            self.canvas.fill(whole, alpha(self.look.text, light), corner);
        }
        let moves = self.card.paint(&self.canvas, &self.look, WIDE, high, self.style.text, corner, self.keys);
        if crate::speak::asked() {
            // What is scrolled out of the card is not there.
            let seen = self.card.zones.iter().copied().filter(|z| z.0.b > 4. && z.0.t < high - 4.);
            let parts = crate::speak::parts(&self.canvas, seen, |hit, p| self.card.spoken(hit, p));
            crate::speak::note(self.hwnd, KINDS[self.card.kind].1, parts);
        }
        self.canvas.end();
        if moves {
            crate::beat::on(self.hwnd, MOVES);
            self.card.moves = true;
        } else {
            self.card.moves = false;
        }
    }
}

// ---------------------------------------------------------------- what others ask

/// Where the notch and the search lie open over the desktop, when one can see through them.
static OVER: std::sync::Mutex<[Option<RECT>; 2]> = std::sync::Mutex::new([None; 2]);

/// The notch (0) or the search (1) is open there and lets everything through: the widgets beneath it fade until it has
/// gone, so that their words don't mix with its own.
pub fn under(who: usize, place: Option<RECT>) {
    if std::mem::replace(&mut OVER.lock().unwrap_or_else(|e| e.into_inner())[who], place) != place {
        with(|d| d.widgets.iter_mut().filter(|w| w.covered() != (w.faded > 0.99)).for_each(|w| w.go()));
    }
}

/// Which kinds stand on the desktop now.
pub fn shown() -> Vec<&'static str> {
    with(|d| d.widgets.iter().map(|w| w.card.name()).collect()).unwrap_or_default()
}

/// The desktop came to the front, or something else did. Shown over everything by Windows+D, the desktop would cover
/// the widgets: they are lifted above it then, and laid back under the windows when a window comes again.
pub fn fore(desktop: bool) {
    // One of them took the keyboard: it stays where it is, and so do the others.
    if !desktop && crate::tasks::class_of(unsafe { GetForegroundWindow() }) == "DocktDesk" {
        return;
    }
    with(|d| {
        for w in &mut d.widgets {
            unsafe {
                if desktop {
                    // Looked at a few times: Windows takes a moment to put the windows away.
                    w.look_until = ticks() + 1500;
                    SetTimer(Some(w.hwnd), LIFTS, 120, None);
                } else if w.raised {
                    w.raised = false;
                    _ = SetWindowPos(w.hwnd, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                }
            }
        }
    });
}

/// The settings changed: the widgets take the new look.
pub fn read() {
    with(|d| d.wear());
}

/// Something the bar keeps too was changed on a card, such as the town: it reads its settings again.
pub fn reread() {
    unsafe {
        if let Ok(bar) = FindWindowW(crate::bar::CLASS, None) {
            _ = PostMessageW(Some(bar), crate::bar::WM_READ, WPARAM(0), LPARAM(0));
        }
    }
}

/// Puts a kind on the desktop, or takes it away. False: there is no room for one more.
pub fn toggle(kind: &str) -> bool {
    let Some(n) = KINDS.iter().position(|k| k.0 == kind) else { return true };
    let done = with(|d| {
        if let Some(hwnd) = d.widgets.iter().find(|w| w.card.kind == n).map(|w| w.hwnd) {
            d.remove(hwnd);
            return true;
        }
        let done = d.add(n, None);
        d.save();
        done
    }).unwrap_or(true);
    if kind == "prayer" {
        reread();
    }
    done
}

fn kind_of(name: Option<&str>) -> Option<usize> {
    name.and_then(|n| KINDS.iter().position(|k| k.0 == n))
}

/// How all cards look, or this one.
pub fn style(of: Option<&str>) -> (f32, Style) {
    with(|d| (d.styles.gap, d.styles.of(kind_of(of)))).unwrap_or((GAP, USUAL))
}

/// Whether something was chosen: for this card alone, or for all.
pub fn chosen(of: Option<&str>) -> bool {
    with(|d| match kind_of(of) {
        Some(k) => d.styles.one[k] != Own::default(),
        None => d.styles != Styles::default(),
    }).unwrap_or(false)
}

/// Changes one thing for all cards or for one, and shows it at once. What would not fit on the screen is not taken.
pub fn choose(of: Option<&str>, knob: Knob, value: f32) {
    let value = knob.step(value);
    change(|s| match (KNOBS.iter().position(|k| *k == knob), kind_of(of)) {
        (None, _) => s.gap = value,
        (Some(n), Some(k)) => s.one[k].knobs[n] = Some(value),
        (Some(n), None) => {
            s.all.knobs[n] = Some(value);
            // One for all is for all: what a card had chosen in this gives way.
            s.one.iter_mut().for_each(|o| o.knobs[n] = None);
        }
    });
}

/// A colour for all or for one. None: the colour of the style.
pub fn colour(of: Option<&str>, colour: Option<u32>) {
    change(|s| match kind_of(of) {
        Some(k) => s.one[k].colour = Some(colour),
        None => {
            s.all.colour = colour.map(Some);
            s.one.iter_mut().for_each(|o| o.colour = None);
        }
    });
}

/// Everything as it came: for one card, as all the others are.
pub fn reset(of: Option<&str>) {
    change(|s| match kind_of(of) {
        Some(k) => s.one[k] = Own::default(),
        None => *s = Styles::default(),
    });
}

fn change(f: impl FnOnce(&mut Styles)) {
    with(|d| {
        let was = d.styles.clone();
        f(&mut d.styles);
        if d.styles == was {
            return;
        }
        let sized = d.styles.gap != was.gap || (0..KINDS.len()).any(|k| d.styles.of(Some(k)).size != was.of(Some(k)).size);
        if sized && !d.lay(false) {
            d.styles = was;
            return;
        }
        d.wear();
        _ = crate::base::keep(look_file(), d.styles.written());
        if sized {
            d.save();
        }
    });
}

/// Which card the page of settings was opened for.
static ABOUT: std::sync::Mutex<Option<&'static str>> = std::sync::Mutex::new(None);
pub fn about() -> Option<&'static str> {
    ABOUT.lock().unwrap_or_else(|e| e.into_inner()).filter(|k| shown().contains(k))
}
pub fn talk_about(kind: Option<&'static str>) {
    *ABOUT.lock().unwrap_or_else(|e| e.into_inner()) = kind;
}

// ---------------------------------------------------------------- the windows

/// What a card asked for, done once nothing holds the desk any more.
fn grant(hwnd: HWND, wish: Wish) {
    // Something was done on another card, or on this one there is nothing left to show more of.
    with(|d| {
        if d.open.as_ref().is_some_and(|o| o.0 != hwnd || !d.widgets.iter().any(|w| w.hwnd == hwnd && w.card.grows())) {
            d.shut();
        }
    });
    match wish {
        Wish::Nothing => {}
        Wish::Grow => _ = with(|d| d.grow(hwnd)),
        Wish::Keys => unsafe {
            ASKED.set(hwnd.0 as isize);
            _ = SetForegroundWindow(hwnd);
            _ = SetFocus(Some(hwnd));
            with(|d| d.at(hwnd).map(|w| w.keys = true));
        },
        Wish::Card(kind) => {
            // Asked for once more, the card that is there shows where it stands.
            if !shown().contains(&kind) {
                toggle(kind);
            } else {
                with(|d| {
                    if let Some(w) = d.widgets.iter_mut().find(|w| w.card.name() == kind) {
                        w.born = ticks();
                        crate::beat::on(w.hwnd, MOVES);
                    }
                });
            }
        }
        Wish::Photo => {
            if let Some(path) = crate::edit::pick_image(hwnd) {
                with(|d| d.at(hwnd).map(|w| w.card.takes(&path)));
            }
        }
    }
    // The lists and the timer are shown on several cards and in the notch.
    with(|d| {
        for w in &mut d.widgets {
            w.keep_pace();
            w.redraw();
        }
    });
    crate::bar::look_again();
}

unsafe extern "system" fn handle(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_TIMER if w.0 == crate::look::WARM => {
                _ = InvalidateRect(Some(hwnd), None, false);
                _ = UpdateWindow(hwnd);
            }
            WM_PAINT => {
                with(|d| d.at(hwnd).map(|x| x.paint()));
                _ = ValidateRect(Some(hwnd), None);
            }
            WM_TIMER if w.0 == MOVES => {
                let moving = with(|d| d.at(hwnd).map(|x| {
                    let moving = x.step();
                    x.redraw();
                    moving || x.card.moves
                })).flatten();
                // Only once it has arrived. A step that comes while something else is being done with the desktop finds
                // nothing to move; when that ended the way, a card let go was left lying beside its place.
                if moving == Some(false) {
                    crate::beat::off(hwnd, MOVES);
                }
            }
            // The time, the song, the PC.
            WM_TIMER if w.0 == NEWS => {
                with(|d| d.at(hwnd).map(|x| {
                    x.keep_pace();
                    x.redraw();
                }));
            }
            WM_TIMER if w.0 == LIFTS => {
                with(|d| {
                    let Some(x) = d.at(hwnd) else { return };
                    let mut at = RECT::default();
                    _ = GetWindowRect(hwnd, &mut at);
                    let front = crate::tasks::class_of(GetForegroundWindow());
                    if !matches!(front.as_str(), "Progman" | "WorkerW") {
                        _ = KillTimer(Some(hwnd), LIFTS);
                    } else if crate::tasks::desktop_over((at.left + at.right) / 2, (at.top + at.bottom) / 2) {
                        x.raised = true;
                        _ = SetWindowPos(hwnd, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                    }
                    // Not for ever: a second and a half after the desktop came.
                    if ticks() > x.look_until {
                        _ = KillTimer(Some(hwnd), LIFTS);
                    }
                });
            }
            // A press anywhere else shuts the card that has grown. One on another card does so once it is let go: nothing
            // moves away under the mouse. The menu belongs to the card.
            WM_TIMER if w.0 == OUTSIDE => {
                if windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(windows::Win32::UI::Input::KeyboardAndMouse::VK_LBUTTON.0 as i32) < 0 {
                    let mut at = POINT::default();
                    _ = GetCursorPos(&mut at);
                    if !matches!(crate::tasks::class_of(WindowFromPoint(at)).as_str(), "DocktDesk" | "DocktMenu") {
                        with(|d| d.shut());
                    }
                }
            }
            // The screens are others now: everything finds its place on them.
            WM_TIMER if w.0 == SCREENS => {
                _ = KillTimer(Some(hwnd), SCREENS);
                with(|d| {
                    d.moved_in();
                    d.lay(true);
                    // High contrast, dark and light, Windows' colour.
                    d.wear();
                    d.widgets.iter().for_each(|x| x.fit());
                    d.save();
                });
            }
            // It never comes above a window by being pressed. (While the desk itself moves it, it knows where to.)
            WM_WINDOWPOSCHANGING => {
                let raised = with(|d| d.at(hwnd).is_some_and(|x| x.raised)).unwrap_or(true);
                let pos = &mut *(l.0 as *mut WINDOWPOS);
                if !raised && pos.flags.0 & SWP_NOZORDER.0 == 0 {
                    pos.hwndInsertAfter = HWND_BOTTOM;
                }
            }
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            WM_LBUTTONDOWN => {
                with(|d| {
                    let Some(x) = d.at(hwnd) else { return };
                    let (px, py) = x.point(l);
                    x.held = Some(((l.0 & 0xFFFF) as i16 as i32, (l.0 >> 16 & 0xFFFF) as i16 as i32));
                    x.carried = false;
                    x.pulls = x.card.grab(&x.canvas, px, py, x.keys);
                    SetCapture(hwnd);
                    x.redraw();
                });
            }
            WM_MOUSEMOVE => {
                with(|d| {
                    let Some(n) = d.widgets.iter().position(|x| x.hwnd == hwnd) else { return };
                    let x = &mut d.widgets[n];
                    let (mx, my) = ((l.0 & 0xFFFF) as i16 as i32, (l.0 >> 16 & 0xFFFF) as i16 as i32);
                    if let Some((hx, hy)) = x.held {
                        if x.pulls {
                            let (px, py) = x.point(l);
                            x.card.pull(&x.canvas, px, py);
                            crate::beat::on(hwnd, MOVES);
                            x.redraw();
                        } else if x.carried || (mx - hx).abs() + (my - hy).abs() > CARRY {
                            x.carried = true;
                            let (nx, ny) = (x.now[0].0 as i32 + mx - hx, x.now[1].0 as i32 + my - hy);
                            (x.now[0], x.now[1]) = ((nx as f32, 0.), (ny as f32, 0.));
                            x.set(false);
                            x.redraw();
                            let (wide, tall) = (x.home.w(), x.home.h());
                            // One that has grown is carried as small as it was, still under the mouse.
                            if d.open.as_ref().is_some_and(|o| o.0 == hwnd) {
                                d.shut();
                                let x = &mut d.widgets[n];
                                let up = (hy - x.home.h() / 2).max(0);
                                if hy >= x.home.h() {
                                    x.held = Some((hx, hy - up));
                                    x.now[1].0 += up as f32;
                                }
                                let over = place::at(nx, x.now[1].0 as i32, wide, x.home.h());
                                return d.carry(n, over);
                            }
                            d.carry(n, place::at(nx, ny, wide, tall));
                        }
                        return;
                    }
                    let hot = x.hit(l);
                    if hot != x.card.hot {
                        x.card.hot = hot;
                        x.redraw();
                    }
                    let mut track = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                    _ = TrackMouseEvent(&mut track);
                });
            }
            WM_MOUSELEAVE => {
                with(|d| {
                    if let Some(x) = d.at(hwnd) {
                        x.card.hot = None;
                        x.redraw();
                    }
                });
            }
            WM_LBUTTONUP => {
                let wish = with(|d| {
                    let x = d.at(hwnd)?;
                    x.held.take()?;
                    if x.pulls {
                        x.pulls = false;
                        x.card.let_go();
                        crate::beat::on(hwnd, MOVES);
                        return Some(Wish::Nothing);
                    }
                    if x.carried {
                        x.carried = false;
                        x.stepped = ticks();
                        x.redraw();
                        d.drop();
                        return None;
                    }
                    let (hit, (px, py)) = (x.hit(l)?, x.point(l));
                    let wish = x.card.press(&x.canvas, hit, px, py);
                    crate::beat::on(hwnd, MOVES);
                    Some(wish)
                }).flatten();
                _ = ReleaseCapture();
                if let Some(wish) = wish {
                    grant(hwnd, wish);
                }
            }
            // The mouse was taken away while it carried a card: that stays where it was let go.
            WM_CAPTURECHANGED => {
                with(|d| {
                    let Some(x) = d.at(hwnd) else { return };
                    let carried = std::mem::take(&mut x.carried);
                    (x.held, x.pulls) = (None, false);
                    if carried {
                        d.drop();
                    }
                });
            }
            WM_MOUSEWHEEL => {
                with(|d| {
                    let Some(x) = d.at(hwnd) else { return };
                    if x.card.wheel((w.0 >> 16) as i16 as f32 / 120.) {
                        crate::beat::on(hwnd, MOVES);
                        x.redraw();
                    }
                });
            }
            WM_SETFOCUS if ASKED.get() == hwnd.0 as isize => _ = with(|d| d.at(hwnd).map(|x| x.keys = true)),
            // Windows gives the keyboard to some window when a program goes. What is typed then must not land in a note.
            WM_SETFOCUS => _ = PostMessageW(Some(hwnd), WM_UNASKED, WPARAM(0), LPARAM(0)),
            WM_UNASKED => {
                if ASKED.get() != hwnd.0 as isize && GetForegroundWindow() == hwnd {
                    _ = SetForegroundWindow(GetShellWindow());
                }
            }
            WM_KILLFOCUS => {
                // A menu of ours gives it back afterwards, another program doesn't.
                if w.0 == 0 {
                    ASKED.set(0);
                }
                with(|d| d.at(hwnd).map(|x| {
                    x.keys = false;
                    x.card.leave();
                    x.redraw();
                }));
            }
            WM_CHAR if ASKED.get() == hwnd.0 as isize => {
                with(|d| d.at(hwnd).map(|x| if x.card.letter(w.0 as u32) {
                    x.redraw();
                }));
            }
            WM_KEYDOWN if ASKED.get() == hwnd.0 as isize => {
                let changed = with(|d| d.at(hwnd).is_some_and(|x| x.card.key(&x.canvas, VIRTUAL_KEY(w.0 as u16)))).unwrap_or(false);
                if changed {
                    grant(hwnd, Wish::Nothing);
                }
                // Escape ends the writing, in a note too: the desktop has the keyboard again.
                if w.0 as u16 == windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE.0 {
                    ASKED.set(0);
                    _ = SetForegroundWindow(GetShellWindow());
                }
            }
            WM_RBUTTONUP => {
                let lines = with(|d| {
                    let x = d.at(hwnd)?;
                    let kind = x.card.kind;
                    let line = |id: usize, sign: u16, words: &str, on: bool| crate::menu::Line { id, sign, words: words.into(), on, stay: false, spin: false };
                    let mut lines: Vec<_> = SIZES.iter().enumerate().map(|(n, s)| line(1 + n, 0, s.0, (x.style.size - s.1).abs() < 0.011)).collect();
                    lines.push(crate::menu::rule());
                    lines.extend(x.card.offers().into_iter().map(|(id, sign, words)| line(id, sign, words, false)));
                    lines.push(line(5, 0xE771, "Customize", false));
                    if d.styles.one[kind] != Own::default() {
                        lines.push(line(6, 0xE7A7, "Match all widgets", false));
                    }
                    lines.push(line(7, 0xE710, "Add widgets", false));
                    lines.push(crate::menu::rule());
                    lines.push(line(9, 0xE74D, "Remove from the desktop", false));
                    Some(lines)
                }).flatten();
                if let Some(lines) = lines {
                    crate::menu::show(hwnd, WM_CHOSEN, lines, false);
                }
            }
            WM_CHOSEN => {
                let Some(kind) = with(|d| d.at(hwnd).map(|x| x.card.name())).flatten() else { return LRESULT(0) };
                match w.0 {
                    n @ 1..=3 => choose(Some(kind), Knob::Size, SIZES[n - 1].1),
                    n @ (5 | 7) => {
                        talk_about((n == 5).then_some(kind));
                        crate::edit::open_at("Desktop widgets");
                    }
                    6 => reset(Some(kind)),
                    9 => {
                        with(|d| d.remove(hwnd));
                    }
                    n => {
                        let wish = with(|d| d.at(hwnd).map(|x| x.card.chosen(&x.canvas, n))).flatten();
                        grant(hwnd, wish.unwrap_or(Wish::Nothing));
                    }
                }
            }
            WM_READ => read(),
            WM_DISPLAYCHANGE | WM_DPICHANGED | WM_SETTINGCHANGE | WM_SYSCOLORCHANGE | WM_THEMECHANGED => {
                // Windows says it several times while it changes the screens.
                SetTimer(Some(hwnd), SCREENS, 400, None);
            }
            WM_STATE => {
                with(|d| {
                    let mut out = format!("gap {}\r\n", d.gap);
                    for x in &d.widgets {
                        let mut at = RECT::default();
                        _ = GetWindowRect(x.hwnd, &mut at);
                        let near = (0..SIZES.len()).min_by_key(|n| ((SIZES[*n].1 - x.style.size).abs() * 1000.) as i32).unwrap_or(1);
                        out += &format!("widget {} {} {} {} {} size {near} raised {} keys {}\r\n", x.card.name(), at.left, at.top, at.right, at.bottom, x.raised as u8, x.keys as u8);
                        out += &format!("card {} {}\r\n", x.card.name(), x.card.told());
                        // Where everything lies that can be pressed, in points of the screen.
                        let s = x.canvas.scale();
                        for (r, hit) in &x.card.zones {
                            let f = x.canvas.flip(*r);
                            out += &format!("zone {} {:?} {} {} {}\r\n", x.card.name(), hit.0, hit.1, at.left + ((f.l + f.r) / 2. * s) as i32, at.top + ((f.t + f.b) / 2. * s) as i32);
                        }
                    }
                    _ = std::fs::write(join(&folder(), "desk-state.txt"), out);
                });
            }
            _ => return crate::speak::other(hwnd, message, w, l),
        }
        LRESULT(0)
    }
}

/// Reads which widgets stand where and puts them on the desktop. On the thread that handles the messages.
pub fn start() {
    unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let class = WNDCLASSW { lpfnWndProc: Some(handle), hInstance: instance.into(), lpszClassName: CLASS, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() };
        RegisterClassW(&class);
    }
    let kept = std::fs::read_to_string(file()).unwrap_or_default();
    let chosen = std::fs::read_to_string(look_file()).ok();
    let mut styles = chosen.as_deref().map(Styles::from).unwrap_or_default();
    let mut all = Vec::new();
    // What stands in the file was laid for these screens; with others, all stands as it did there the last time.
    let mut known: Vec<(String, Vec<(usize, i32, i32)>)> = Vec::new();
    for line in std::fs::read_to_string(known_file()).unwrap_or_default().lines() {
        let parts: Vec<&str> = line.split('\t').collect();
        let [on, kind, x, y] = parts[..] else { continue };
        let (Some(kind), Ok(x), Ok(y)) = (KINDS.iter().position(|k| k.0 == kind), x.parse::<i32>(), y.parse::<i32>()) else { continue };
        match known.iter_mut().find(|k| k.0 == on) {
            Some(k) => k.1.push((kind, x, y)),
            None => known.push((on.into(), vec![(kind, x, y)])),
        }
    }
    let now = screens();
    let laid_for = kept.lines().find_map(|l| l.strip_prefix("screens\t")).unwrap_or(&now).to_string();
    let stood = known.iter().find(|k| laid_for != now && k.0 == now).map(|k| k.1.clone()).unwrap_or_default();
    for line in kept.lines() {
        let parts: Vec<&str> = line.split('\t').collect();
        let [kind, x, y, size] = parts[..] else { continue };
        let (Some(kind), Ok(x), Ok(y)) = (KINDS.iter().position(|k| k.0 == kind), x.parse::<i32>(), y.parse::<i32>()) else { continue };
        // Before there was a file for how they look, the size stood here.
        if chosen.is_none()
            && let Some(size) = size.trim().parse::<usize>().ok().and_then(|n| SIZES.get(n)).filter(|s| s.1 != USUAL.size)
        {
            styles.one[kind].knobs[0] = Some(size.1);
        }
        all.push(stood.iter().find(|s| s.0 == kind).copied().unwrap_or((kind, x, y)));
    }
    let desk = Desk { styles, gap: 0, widgets: Vec::new(), drag: None, screens: now, known, open: None };
    THE.with(|s| *s.borrow_mut() = Some(desk));
    with(|d| {
        d.gap = d.gap_of(d.styles.gap);
        for (kind, x, y) in all {
            d.add(kind, Some((x, y)));
        }
        // The weather was asked for before anybody knew of this widget: the bar asks once more, with the times.
        PRAYS.store(d.widgets.iter().any(|w| w.card.name() == "prayer"), Ordering::Relaxed);
        if PRAYS.load(Ordering::Relaxed) {
            reread();
        }
        if d.widgets.is_empty() {
            return;
        }
        // Everything in line and at one distance, none on the icons, none on another, none on a screen that is gone.
        d.lay(true);
        _ = crate::base::keep(look_file(), d.styles.written());
        d.save();
        for w in &mut d.widgets {
            w.now = [w.home.l, w.home.t, w.home.w(), w.home.h()].map(|v| (v as f32, 0.));
            w.set(true);
        }
    });
}

/// Takes all of them away, when Dockt goes.
pub fn close() {
    with(|d| {
        for w in d.widgets.drain(..) {
            crate::beat::off(w.hwnd, MOVES);
            unsafe { _ = DestroyWindow(w.hwnd) };
        }
    });
}
