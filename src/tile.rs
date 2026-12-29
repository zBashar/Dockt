//! Window tiling: with it on, the open windows lie side by side in a layout and make room for each other. A new
//! window takes its place among them, a window pulled over another changes places with it, a gap pulled with the mouse
//! moves both its sides, and with tiling off every window goes back to where it was.
//!
//! All of it runs on a thread of its own, so that the bar never waits for the window of another program.
use crate::base::ticks;
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmFlush, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint, MonitorFromWindow};
use windows::Win32::System::Threading::{GetCurrentProcessId, GetCurrentThreadId};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::*;

/// The layouts, by what people read.
pub const LAYOUTS: [&str; 3] = ["Desk", "Centre and rails", "Rows"];
/// The room between windows and to the edges of the screen, in units that Windows scales with the screen.
const GAP: f32 = 10.;
/// How long a window is on its way, a new one on its way in, and how much later each next one sets out.
const TIME: f32 = 650.;
const COMES: f32 = 350.;
const NEXT: u64 = 40;

/// What is wanted: 0 off, else the layout and 1.
static WANTED: AtomicUsize = AtomicUsize::new(0);
static THREAD: AtomicU32 = AtomicU32::new(0);
/// What the thread last said about itself, for the tests.
static TOLD: Mutex<String> = Mutex::new(String::new());
const WM_WAKE: u32 = WM_APP + 1;
const WM_EVENT: u32 = WM_APP + 2;

/// Turns tiling on or off, or to another layout.
pub fn set(on: bool, layout: usize) {
    let wanted = if on { layout.min(LAYOUTS.len() - 1) + 1 } else { 0 };
    if WANTED.swap(wanted, Ordering::Relaxed) == wanted {
        return;
    }
    if THREAD.load(Ordering::Relaxed) == 0 {
        let (tell, told) = std::sync::mpsc::channel();
        std::thread::spawn(move || run(tell));
        _ = told.recv();
    }
    unsafe { _ = PostThreadMessageW(THREAD.load(Ordering::Relaxed), WM_WAKE, WPARAM(0), LPARAM(0)) };
}

pub fn told() -> String {
    TOLD.lock().map(|t| t.clone()).unwrap_or_default()
}

// ---------------------------------------------------------------- the layouts

/// A place for one window, or a line that parts two of these. `at` is how much of the room the first one has.
pub enum Node {
    Leaf(usize),
    Split { down: bool, id: u32, at: f32, kids: Box<(Node, Node)> },
}

/// Lines moved by hand: the layout, the line, and where it is.
type Moved = HashMap<(usize, u32), f32>;

fn split(down: bool, id: u32, at: f32, a: Node, b: Node) -> Node {
    Node::Split { down, id, at, kids: Box::new((a, b)) }
}

/// Several in a row or a column, all of the same size.
fn share(all: &[usize], down: bool, id: u32) -> Node {
    match all {
        [one] => Node::Leaf(*one),
        _ => split(down, id * 100 + all.len() as u32, 1. / all.len() as f32, Node::Leaf(all[0]), share(&all[1..], down, id)),
    }
}

/// The places of `n` windows; the first is the big one.
pub fn build(layout: usize, n: usize) -> Node {
    let all: Vec<usize> = (0..n.max(1)).collect();
    if n < 2 {
        return Node::Leaf(0);
    }
    match layout {
        1 => {
            // One big in the middle, the others in a column at each side.
            let left: Vec<usize> = all.iter().copied().skip(1).step_by(2).collect();
            let right: Vec<usize> = all.iter().copied().skip(2).step_by(2).collect();
            if right.is_empty() {
                return split(false, 1, 0.3, share(&left, true, 3), Node::Leaf(0));
            }
            split(false, 1, 0.235, share(&left, true, 3), split(false, 2, 0.695, Node::Leaf(0), share(&right, true, 4)))
        }
        2 => {
            let (top, foot) = all.split_at(n / 2);
            split(true, 1, 0.55, share(top, false, 2), share(foot, false, 3))
        }
        _ => {
            // One big at the left, one at the top right, two under it; the fifth halves the big one's place.
            let (mut left, mut top, mut foot) = (vec![0], Vec::new(), Vec::new());
            for i in all.into_iter().skip(1) {
                match i {
                    1 => top.push(i),
                    2 | 3 => foot.push(i),
                    _ => match i % 3 {
                        1 => left.push(i),
                        2 => foot.push(i),
                        _ => top.push(i),
                    },
                }
            }
            let right = if foot.is_empty() { share(&top, false, 3) } else { split(true, 2, 0.55, share(&top, false, 3), share(&foot, false, 4)) };
            split(false, 1, 0.5, share(&left, true, 5), right)
        }
    }
}

/// Left, top, right and bottom, as the eye sees the window.
pub type Four = [f32; 4];

fn parts(node: &Node, r: Four, layout: usize, moved: &Moved) -> Option<(Four, Four)> {
    let Node::Split { down, id, at, .. } = node else { return None };
    let at = moved.get(&(layout, *id)).copied().unwrap_or(*at);
    let i = *down as usize;
    let line = r[i] + (r[i + 2] - r[i]) * at;
    let (mut a, mut b) = (r, r);
    (a[i + 2], b[i]) = (line, line);
    Some((a, b))
}

/// Where each window lies, with half the gap taken off all around.
pub fn places(node: &Node, r: Four, half: f32, layout: usize, moved: &Moved, out: &mut Vec<(usize, Four)>) {
    match (node, parts(node, r, layout, moved)) {
        (Node::Split { kids, .. }, Some((a, b))) => {
            places(&kids.0, a, half, layout, moved, out);
            places(&kids.1, b, half, layout, moved, out);
        }
        (Node::Leaf(i), _) => out.push((*i, [r[0] + half, r[1] + half, r[2] - half, r[3] - half])),
        _ => {}
    }
}

fn holds(node: &Node, leaf: usize) -> bool {
    match node {
        Node::Leaf(i) => *i == leaf,
        Node::Split { kids, .. } => holds(&kids.0, leaf) || holds(&kids.1, leaf),
    }
}

/// The line that a window's edge lies on (0 left, 1 top, 2 right, 3 bottom): which, and the room it parts.
fn line_at(node: &Node, r: Four, leaf: usize, edge: usize, layout: usize, moved: &Moved) -> Option<(u32, Four)> {
    let Node::Split { down, id, kids, .. } = node else { return None };
    let (a, b) = parts(node, r, layout, moved)?;
    let first = holds(&kids.0, leaf);
    if !first && !holds(&kids.1, leaf) {
        return None;
    }
    let deeper = if first { line_at(&kids.0, a, leaf, edge, layout, moved) } else { line_at(&kids.1, b, leaf, edge, layout, moved) };
    deeper.or((*down as usize == edge % 2 && first == (edge >= 2)).then_some((*id, r)))
}

/// How far a window has come on its way, both from 0 to 1. Taken from the video Bashar chose, picture by picture:
/// it gets going softly, is fastest before the middle and has a long soft end, without going too far.
pub fn way(part: f32) -> f32 {
    let part = part.clamp(0., 1.);
    let curve = |s: f32, a: f32, b: f32| 3. * (1. - s) * (1. - s) * s * a + 3. * (1. - s) * s * s * b + s * s * s;
    let (mut low, mut high) = (0f32, 1f32);
    for _ in 0..16 {
        let s = (low + high) / 2.;
        if curve(s, 0.4, 0.4) < part { low = s } else { high = s }
    }
    if part >= 1. { 1. } else { curve((low + high) / 2., 0., 0.95) }
}

// ---------------------------------------------------------------- the windows

struct Tile {
    window: isize,
    /// The screen it belongs to.
    screen: isize,
    /// Where it was before tiling, and whether it filled the screen.
    before: Four,
    full: bool,
    /// It is on the desktop in use, neither put away nor filling the screen.
    here: bool,
    /// Where it should lie, and how it gets there: from where, since when and for how long.
    aim: Option<Four>,
    from: Four,
    since: u64,
    time: f32,
    moving: bool,
    /// What was last asked of it, and when: the next step waits until it is done, so that a slow program is never
    /// flooded and always shows its newest place.
    asked: Option<(RECT, u64)>,
    /// How often it was put back after it had moved by itself.
    again: u8,
}

fn hwnd(window: isize) -> HWND {
    HWND(window as *mut _)
}

fn four(r: RECT) -> Four {
    [r.left as f32, r.top as f32, r.right as f32, r.bottom as f32]
}

/// Where the window is as the eye sees it, and how much its own rectangle is larger at each side.
fn seen(window: isize) -> (Four, Four) {
    let (mut own, mut eye) = (RECT::default(), RECT::default());
    unsafe {
        _ = GetWindowRect(hwnd(window), &mut own);
        if DwmGetWindowAttribute(hwnd(window), DWMWA_EXTENDED_FRAME_BOUNDS, &mut eye as *mut _ as *mut _, size_of::<RECT>() as u32).is_err() {
            eye = own;
        }
    }
    let (own, eye) = (four(own), four(eye));
    // While a window comes or goes the two do not fit together: then it has the thin edge every window has.
    let edge = [0, 1, 2, 3].map(|i| own[i] - eye[i]);
    (eye, if edge.iter().all(|e| e.abs() <= 40.) { edge } else { [0.; 4] })
}

fn near(a: Four, b: Four, by: f32) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() <= by)
}

/// Asks a window to go there. False: Windows does not let this program move it.
fn put(tile: &mut Tile, to: Four) -> bool {
    let (_, edge) = seen(tile.window);
    let r = RECT { left: (to[0] + edge[0]).round() as i32, top: (to[1] + edge[1]).round() as i32, right: (to[2] + edge[2]).round() as i32, bottom: (to[3] + edge[3]).round() as i32 };
    if tile.asked.is_some_and(|a| a.0 == r) {
        return true;
    }
    tile.asked = Some((r, ticks()));
    unsafe { SetWindowPos(hwnd(tile.window), None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS) }.is_ok()
}

/// Whether what was last asked of it is done, or it had time enough for it.
fn ready(tile: &Tile) -> bool {
    let Some((asked, at)) = tile.asked else { return true };
    let mut now = RECT::default();
    unsafe { _ = GetWindowRect(hwnd(tile.window), &mut now) };
    now == asked || ticks().saturating_sub(at) > 60
}

/// Windows that can lie in a layout: ordinary ones whose size can be changed.
fn fits(window: isize) -> bool {
    unsafe {
        let style = WINDOW_STYLE(GetWindowLongPtrW(hwnd(window), GWL_STYLE) as u32);
        let more = WINDOW_EX_STYLE(GetWindowLongPtrW(hwnd(window), GWL_EXSTYLE) as u32);
        let mut owner = 0;
        GetWindowThreadProcessId(hwnd(window), Some(&mut owner));
        style.contains(WS_THICKFRAME) && !more.contains(WS_EX_TOPMOST) && owner != GetCurrentProcessId()
    }
}

/// The room for windows on a screen, and half the gap there.
fn room(screen: isize, scale: f32) -> (Four, f32) {
    let mut about = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe { _ = GetMonitorInfoW(HMONITOR(screen as *mut _), &mut about) };
    let half = (GAP * scale / 2.).round();
    let r = four(about.rcWork);
    ([r[0] + half, r[1] + half, r[2] - half, r[3] - half], half)
}

fn screen_of(window: isize) -> isize {
    unsafe { MonitorFromWindow(hwnd(window), MONITOR_DEFAULTTONEAREST).0 as isize }
}

/// A window in the hand: which, where it began, and whether one of its edges is pulled (else all of it).
struct Held {
    window: isize,
    from: Four,
    edge: Option<bool>,
}

#[derive(Default)]
struct Tiles {
    /// 0: off, else the layout and 1.
    on: usize,
    /// Every window known, in the order of their places.
    all: Vec<Tile>,
    moved: Moved,
    held: Option<Held>,
    /// Windows that would not be moved: they are left alone.
    left: Vec<isize>,
    rooms: Vec<Four>,
    /// The windows that were open when it was turned on are taken in already.
    settled: bool,
}

/// A window that fills the screen gets its ordinary size back, without coming to the front.
fn open_up(window: isize) {
    let mut place = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    unsafe {
        if GetWindowPlacement(hwnd(window), &mut place).is_ok() {
            place.showCmd = SW_SHOWNOACTIVATE.0 as u32;
            place.flags = WPF_ASYNCWINDOWPLACEMENT;
            if SetWindowPlacement(hwnd(window), &place).is_ok() {
                return;
            }
        }
        _ = ShowWindowAsync(hwnd(window), SW_RESTORE);
    }
}

impl Tiles {
    fn scale(&self) -> f32 {
        self.all.iter().find(|t| t.here).map_or(1., |t| unsafe { GetDpiForWindow(hwnd(t.window)) }.max(96) as f32 / 96.)
    }

    /// Looks which windows there are now. True: something is another way than before.
    fn look(&mut self) -> bool {
        let open: Vec<isize> = crate::tasks::windows().into_iter().filter(|w| fits(*w) && !self.left.contains(w)).collect();
        let mut changed = false;
        self.all.retain(|t| unsafe { IsWindow(Some(hwnd(t.window))) }.as_bool());
        for t in &mut self.all {
            let here = open.contains(&t.window) && unsafe { !IsIconic(hwnd(t.window)).as_bool() && !IsZoomed(hwnd(t.window)).as_bool() };
            if here != t.here {
                changed = true;
                t.here = here;
                // It may have come back on another screen.
                if here {
                    t.screen = screen_of(t.window);
                }
                // Back from the taskbar it goes to its place from where it comes up.
                (t.asked, t.moving, t.aim) = (None, false, None);
            }
        }
        for window in open {
            if self.all.iter().any(|t| t.window == window) || unsafe { IsIconic(hwnd(window)).as_bool() } {
                continue;
            }
            let full = unsafe { IsZoomed(hwnd(window)) }.as_bool();
            let mut place = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
            unsafe { _ = GetWindowPlacement(hwnd(window), &mut place) };
            let before = if full { four(place.rcNormalPosition) } else { seen(window).0 };
            // One that opens as large as the screen joins the others too, once tiling is on.
            let joins = full && self.on > 0 && self.settled;
            if joins {
                open_up(window);
            }
            self.all.push(Tile { window, screen: screen_of(window), before, full, here: !full || joins, aim: None, from: before, since: 0, time: TIME, moving: false, asked: None, again: 0 });
            changed = true;
        }
        changed
    }

    /// Every window on this screen that has a place, in order.
    fn on_screen(&self, screen: isize) -> Vec<usize> {
        (0..self.all.len()).filter(|&i| self.all[i].here && self.all[i].screen == screen).collect()
    }

    /// Sends every window to its place. `fresh`: windows that were not there before grow into theirs. `live`: at
    /// once, without a way, as when a gap is pulled.
    fn lay(&mut self, fresh: bool, live: bool) {
        if self.on == 0 {
            return;
        }
        let (layout, scale, now) = (self.on - 1, self.scale(), ticks());
        let mut screens: Vec<isize> = self.all.iter().filter(|t| t.here).map(|t| t.screen).collect();
        screens.sort();
        screens.dedup();
        self.rooms = screens.iter().map(|s| room(*s, scale).0).collect();
        let mut turn = 0;
        for screen in screens {
            let mine = self.on_screen(screen);
            let (area, half) = room(screen, scale);
            let mut out = Vec::new();
            places(&build(layout, mine.len()), area, half, layout, &self.moved, &mut out);
            out.sort_by_key(|o| o.0);
            for (n, to) in out {
                let Some(t) = mine.get(n).map(|&i| &mut self.all[i]) else { continue };
                if t.aim.is_some_and(|a| near(a, to, 0.5)) {
                    continue;
                }
                let new = t.aim.is_none() && fresh;
                t.aim = Some(to);
                t.again = 0;
                if self.held.as_ref().is_some_and(|h| h.window == t.window) {
                    continue;
                }
                t.from = if new {
                    // It grows out of the lower middle of its place, from where the dock is.
                    let (w, h) = ((to[2] - to[0]) * 0.72, (to[3] - to[1]) * 0.72);
                    let middle = (to[0] + to[2]) / 2.;
                    [middle - w / 2., to[3] - h, middle + w / 2., to[3]]
                } else {
                    seen(t.window).0
                };
                t.time = if live || crate::rules::still() { 0. } else if new { COMES } else { TIME };
                t.since = now + if live || new { 0 } else { turn * NEXT };
                turn += 1;
                t.moving = true;
            }
        }
    }

    /// One step of all that moves.
    fn step(&mut self) {
        let now = ticks();
        let mut lost = Vec::new();
        for t in &mut self.all {
            let Some(aim) = t.aim.filter(|_| t.moving && now >= t.since) else { continue };
            if !ready(t) {
                continue;
            }
            let part = if t.time <= 0. { 1. } else { (now - t.since) as f32 / t.time };
            let much = way(part);
            let to = [0, 1, 2, 3].map(|i| t.from[i] + (aim[i] - t.from[i]) * much);
            if !put(t, to) {
                lost.push(t.window);
            }
            if part >= 1. {
                t.moving = false;
            }
        }
        if !lost.is_empty() {
            self.all.retain(|t| !lost.contains(&t.window));
            self.left.extend(lost);
            self.lay(false, false);
        }
        if self.on == 0 && !self.all.iter().any(|t| t.moving) {
            // Everything is back where it was: what had filled the screen fills it again.
            for t in &self.all {
                if t.full && t.here {
                    unsafe { _ = ShowWindowAsync(hwnd(t.window), SW_SHOWMAXIMIZED) };
                }
            }
            self.all.clear();
        }
    }

    fn turn(&mut self, wanted: usize) {
        if wanted == self.on {
            return;
        }
        let was = std::mem::replace(&mut self.on, wanted);
        if wanted == 0 {
            // Off: all of them go back, one a little after the other.
            self.settled = false;
            self.held = None;
            for (turn, t) in self.all.iter_mut().filter(|t| t.here).enumerate() {
                (t.from, t.aim) = (seen(t.window).0, Some(t.before));
                (t.since, t.moving, t.asked) = (ticks() + turn as u64 * NEXT, true, None);
                t.time = if crate::rules::still() { 0. } else { TIME };
            }
            return;
        }
        if was == 0 {
            // Off a moment ago and still on the way back: the places from before are known already.
            for t in &mut self.all {
                t.aim = None;
            }
            self.left.clear();
            self.look();
            // Windows that fill the screen join in, on every screen, and none of them comes to the front by it.
            for t in self.all.iter_mut().filter(|t| t.full && !t.here) {
                open_up(t.window);
                t.here = true;
            }
            self.settled = true;
        }
        self.lay(false, false);
    }

    /// While a window is in the hand. Pulled by an edge, the line there goes with it and the others follow live.
    fn hold(&mut self) {
        let Some(held) = &mut self.held else { return };
        let (now, from) = (seen(held.window).0, held.from);
        if held.edge.is_none() {
            let same = [0, 1, 2, 3].map(|i| (now[i] - from[i]).abs() < 1.5);
            if same.iter().all(|s| *s) {
                return;
            }
            held.edge = Some((same[0] || same[2]) && (same[1] || same[3]));
        }
        if held.edge != Some(true) || self.on == 0 {
            return;
        }
        let window = held.window;
        let Some(at) = self.all.iter().position(|t| t.window == window && t.here) else { return };
        let (layout, screen) = (self.on - 1, self.all[at].screen);
        let mine = self.on_screen(screen);
        let Some(leaf) = mine.iter().position(|&i| i == at) else { return };
        let (area, half) = room(screen, self.scale());
        let tree = build(layout, mine.len());
        let mut any = false;
        for edge in 0..4 {
            if (now[edge] - from[edge]).abs() < 1.5 {
                continue;
            }
            if let Some((id, r)) = line_at(&tree, area, leaf, edge, layout, &self.moved) {
                let i = edge % 2;
                let line = now[edge] + if edge >= 2 { half } else { -half };
                let part = ((line - r[i]) / (r[i + 2] - r[i]).max(1.)).clamp(0.12, 0.88);
                any |= self.moved.insert((layout, id), part) != Some(part);
            }
        }
        if any {
            self.lay(false, true);
        }
    }

    /// Let go: over another window the two change places, on another screen it goes there, else it goes back.
    fn drop(&mut self) {
        let Some(held) = self.held.take() else { return };
        let Some(at) = self.all.iter().position(|t| t.window == held.window) else { return };
        if self.on == 0 || unsafe { IsZoomed(hwnd(held.window)) }.as_bool() {
            return;
        }
        let mut mouse = POINT::default();
        let screen = unsafe {
            _ = GetCursorPos(&mut mouse);
            MonitorFromPoint(mouse, MONITOR_DEFAULTTONEAREST).0 as isize
        };
        let p = [mouse.x as f32, mouse.y as f32];
        if held.edge == Some(false) {
            let over = (0..self.all.len()).find(|&i| i != at && self.all[i].here && self.all[i].aim.is_some_and(|a| p[0] >= a[0] && p[0] < a[2] && p[1] >= a[1] && p[1] < a[3]));
            if let Some(over) = over {
                let (a, b) = (self.all[at].screen, self.all[over].screen);
                (self.all[at].screen, self.all[over].screen) = (b, a);
                self.all.swap(at, over);
            } else {
                self.all[at].screen = screen;
            }
        }
        // Wherever it was let go, it has a way to go from there.
        for t in self.all.iter_mut().filter(|t| t.window == held.window) {
            (t.aim, t.asked) = (None, None);
        }
        self.lay(false, false);
    }

    /// Now and then: a window that moved by itself is put back, a few times at most, and a screen whose room is
    /// another one (the dock came or went) is laid out anew.
    fn care(&mut self) {
        let scale = self.scale();
        let mut screens: Vec<isize> = self.all.iter().filter(|t| t.here).map(|t| t.screen).collect();
        screens.sort();
        screens.dedup();
        if screens.iter().map(|s| room(*s, scale).0).collect::<Vec<_>>() != self.rooms {
            return self.lay(false, false);
        }
        // Brought to another screen in some other way than by hand (a key, a program itself): it belongs there now.
        let mut other = false;
        for t in self.all.iter_mut().filter(|t| t.here && !t.moving && t.aim.is_some()) {
            let screen = screen_of(t.window);
            if screen != t.screen {
                (t.screen, t.aim, t.asked) = (screen, None, None);
                other = true;
            }
        }
        if other {
            return self.lay(false, false);
        }
        let mut away = false;
        for t in self.all.iter_mut().filter(|t| t.here && !t.moving && t.again < 3) {
            if let Some(aim) = t.aim {
                let now = seen(t.window).0;
                // A window can have a smallest size of its own: then only its corner counts.
                if (now[0] - aim[0]).abs() > 3. || (now[1] - aim[1]).abs() > 3. {
                    t.again += 1;
                    (t.from, t.since, t.time, t.moving, t.asked) = (now, ticks(), TIME, true, None);
                    away = true;
                }
            }
        }
        _ = away;
    }

    fn tell(&self) {
        let mut out = format!("tiling {}\r\n", self.on);
        for t in &self.all {
            let now = seen(t.window).0;
            let aim = t.aim.unwrap_or(now);
            out += &format!("tile {} {} {} {} aim {} {} {} {} here {} {}\r\n", now[0], now[1], now[2], now[3], aim[0].round(), aim[1].round(), aim[2].round(), aim[3].round(), t.here as u8, crate::tasks::title_of(hwnd(t.window)));
        }
        if let Ok(mut told) = TOLD.lock() {
            *told = out;
        }
    }
}

unsafe extern "system" fn event(_: HWINEVENTHOOK, event: u32, window: HWND, object: i32, child: i32, _: u32, _: u32) {
    // Only whole windows, not what is in them.
    if object == 0 && child == 0 && !window.is_invalid() {
        unsafe { _ = PostThreadMessageW(GetCurrentThreadId(), WM_EVENT, WPARAM(event as usize), LPARAM(window.0 as isize)) };
    }
}

fn run(tell: std::sync::mpsc::Sender<()>) {
    unsafe {
        let mut m = MSG::default();
        // Makes the queue, so that nothing sent to it is lost.
        _ = PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE);
        THREAD.store(GetCurrentThreadId(), Ordering::Relaxed);
        _ = tell.send(());
        let mut tiles = Tiles::default();
        let mut hooks: Vec<HWINEVENTHOOK> = Vec::new();
        // When the windows are to be looked at again, and when they were last cared for.
        let (mut due, mut cared) = (0u64, 0u64);
        loop {
            let moving = tiles.all.iter().any(|t| t.moving) || tiles.held.is_some();
            if moving {
                let before = std::time::Instant::now();
                if DwmFlush().is_err() || before.elapsed().as_micros() < 500 {
                    std::thread::sleep(std::time::Duration::from_millis(7));
                }
            } else {
                let wait = if due > 0 { due.saturating_sub(ticks()).clamp(1, 500) as u32 } else if tiles.on > 0 { 500 } else { u32::MAX };
                MsgWaitForMultipleObjects(None, false, wait, QS_ALLINPUT);
            }
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                match m.message {
                    WM_EVENT if tiles.on > 0 => {
                        let window = m.lParam.0;
                        match m.wParam.0 as u32 {
                            EVENT_SYSTEM_MOVESIZESTART => {
                                if let Some(t) = tiles.all.iter_mut().find(|t| t.window == window && t.here) {
                                    t.moving = false;
                                    tiles.held = Some(Held { window, from: seen(window).0, edge: None });
                                }
                            }
                            EVENT_SYSTEM_MOVESIZEEND => tiles.drop(),
                            // A new window is asked after a moment later: by then it has its size.
                            _ => due = if due == 0 { ticks() + 40 } else { due },
                        }
                    }
                    WM_EVENT | WM_WAKE => {}
                    _ => _ = DispatchMessageW(&m),
                }
            }
            let wanted = WANTED.load(Ordering::Relaxed);
            if wanted != tiles.on {
                tiles.turn(wanted);
                if wanted > 0 && hooks.is_empty() {
                    let mut hook = |from: u32, to: u32| hooks.push(SetWinEventHook(from, to, None, Some(event), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS));
                    hook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND);
                    hook(EVENT_SYSTEM_MOVESIZESTART, EVENT_SYSTEM_MOVESIZEEND);
                    hook(EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND);
                    hook(EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE);
                    hook(EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED);
                } else if wanted == 0 {
                    for hook in hooks.drain(..) {
                        _ = UnhookWinEvent(hook);
                    }
                }
            }
            if due > 0 && ticks() >= due {
                due = 0;
                if tiles.on > 0 && tiles.held.is_none() && tiles.look() {
                    tiles.lay(true, false);
                }
            }
            tiles.hold();
            tiles.step();
            if tiles.on > 0 && tiles.held.is_none() && ticks().saturating_sub(cared) > 500 {
                cared = ticks();
                if tiles.look() {
                    tiles.lay(true, false);
                }
                tiles.care();
                tiles.tell();
            } else if tiles.on == 0 && tiles.all.is_empty() {
                tiles.tell();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_fill_the_room_and_never_overlap() {
        for layout in 0..LAYOUTS.len() {
            for n in 1..12 {
                let mut out = Vec::new();
                places(&build(layout, n), [0., 0., 1920., 1000.], 5., layout, &Moved::new(), &mut out);
                assert_eq!(out.len(), n);
                let room: f32 = out.iter().map(|(_, r)| (r[2] - r[0] + 10.) * (r[3] - r[1] + 10.)).sum();
                assert!((room - 1920. * 1000.).abs() < 50., "{layout} {n}: {room}");
                for (i, (_, a)) in out.iter().enumerate() {
                    for (_, b) in &out[i + 1..] {
                        assert!(a[2] <= b[0] || b[2] <= a[0] || a[3] <= b[1] || b[3] <= a[1]);
                    }
                }
            }
        }
    }

    #[test]
    fn the_way_is_soft_and_does_not_go_too_far() {
        assert_eq!((way(0.) * 100.).round(), 0.);
        assert_eq!(way(1.), 1.);
        for i in 0..100 {
            let (a, b) = (way(i as f32 / 100.), way((i + 1) as f32 / 100.));
            assert!(b >= a && b <= 1.);
        }
    }
}
