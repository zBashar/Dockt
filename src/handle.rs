//! Between two windows that lie side by side: with the mouse in the gap a small handle grows out of it. Its bar moves
//! both edges, its button lets the two windows change places, and both light up before it is pressed, so that it is
//! clear which two. It works on every gap, upright or lying. The window in use has a line in the accent colour.
use crate::base::{Between, ticks};
use crate::glide::hwnd;
use crate::layout::Four;
use crate::look::*;
use crate::settings::Settings;
use std::cell::RefCell;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DWMWA_BORDER_COLOR, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

pub const CLASS: PCWSTR = w!("DocktHandle");
/// The mouse rests in a gap: the watcher tells the window.
const WM_CAME: u32 = WM_APP + 1;
/// Writes what it stands between into `handle.txt`, for the tests.
pub const WM_STATE: u32 = WM_APP + 2;
/// How thick and how long it is, and how much of its length the button at its end takes, in points.
const THICK: f32 = 26.;
const LONG: f32 = 96.;
const BUTTON: f32 = 30.;
/// How long the mouse rests in a gap first, and how long the handle stays when it has left.
const RESTS: u64 = 160;
const STAYS: u64 = 260;
/// A gap wider than this, in points, is no gap between two neighbours.
const WIDEST: f32 = 90.;
/// How far beside a gap the mouse still finds it.
const BESIDE: f32 = 4.;
const COMES: f32 = 170.;

/// The tiled windows at rest: which, on which screen, and where.
static LAID: Mutex<Vec<(isize, isize, Four)>> = Mutex::new(Vec::new());
static WANTED: AtomicBool = AtomicBool::new(false);
static WATCHES: AtomicBool = AtomicBool::new(false);
static WINDOW: AtomicIsize = AtomicIsize::new(0);
static FOUND: Mutex<Option<Gap>> = Mutex::new(None);

/// A gap: the room between the two, whether it stands upright, and the two windows, the left or upper one first.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Gap {
    at: Four,
    upright: bool,
    pub first: isize,
    pub second: isize,
}

/// The tiling says where its windows lie, or nothing while they move.
pub fn laid(all: Vec<(isize, isize, Four)>) {
    if let Ok(mut l) = LAID.lock()
        && *l != all
    {
        *l = all;
    }
}

/// The gap this point is in, with the two windows nearest to it on either side.
pub fn gap_at(all: &[(isize, isize, Four)], p: [f32; 2], widest: f32) -> Option<Gap> {
    let mut best: Option<Gap> = None;
    for i in [0usize, 1] {
        let j = 1 - i;
        for a in all.iter().filter(|a| a.2[i + 2] <= p[i] && p[j] >= a.2[j] && p[j] < a.2[j + 2]) {
            for b in all.iter().filter(|b| b.1 == a.1 && b.2[i] >= p[i] && p[j] >= b.2[j] && p[j] < b.2[j + 2]) {
                let wide = b.2[i] - a.2[i + 2];
                if wide > widest || wide < 1. || best.is_some_and(|g| g.at[2 + !g.upright as usize] - g.at[!g.upright as usize] <= wide) {
                    continue;
                }
                let mut at = [0.; 4];
                (at[i], at[i + 2]) = (a.2[i + 2], b.2[i]);
                (at[j], at[j + 2]) = (a.2[j].max(b.2[j]), a.2[j + 2].min(b.2[j + 2]));
                best = Some(Gap { at, upright: i == 0, first: a.0, second: b.0 });
            }
        }
    }
    best
}

/// What lies at this point belongs to the desktop, to one of the two, or is the handle: nothing else is in the way.
fn free(p: POINT, gap: &Gap) -> bool {
    unsafe {
        let top = GetAncestor(WindowFromPoint(p), GA_ROOT);
        if [gap.first, gap.second, WINDOW.load(Ordering::Relaxed)].contains(&(top.0 as isize)) || matches!(crate::tasks::class_of(top).as_str(), "Progman" | "WorkerW") {
            return true;
        }
        // The moving wallpaper of our own, which never lies over windows.
        let mut owner = 0;
        GetWindowThreadProcessId(top, Some(&mut owner));
        owner == GetCurrentProcessId() && WINDOW_EX_STYLE(GetWindowLongPtrW(top, GWL_EXSTYLE) as u32).contains(WS_EX_TOPMOST) == false
    }
}

fn watch() {
    let mut since: Option<(Gap, u64)> = None;
    loop {
        if !WANTED.load(Ordering::Relaxed) {
            WATCHES.store(false, Ordering::Relaxed);
            return;
        }
        let all = LAID.lock().map(|l| l.clone()).unwrap_or_default();
        std::thread::sleep(std::time::Duration::from_millis(if all.len() > 1 { 40 } else { 400 }));
        let mut p = POINT::default();
        if all.len() < 2 || unsafe { GetCursorPos(&mut p) }.is_err() || unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } < 0 {
            since = None;
            continue;
        }
        let scale = crate::tile::scale_of(unsafe { MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST) }.0 as isize);
        // A narrow gap is hard to meet: a little beside it counts too.
        let near = |by: [f32; 2]| gap_at(&all, [p.x as f32 + by[0] * scale, p.y as f32 + by[1] * scale], WIDEST * scale);
        let Some(gap) = [[0., 0.], [BESIDE, 0.], [-BESIDE, 0.], [0., BESIDE], [0., -BESIDE]].into_iter().find_map(near).filter(|g| free(p, g)) else {
            since = None;
            continue;
        };
        match since {
            Some((g, at)) if g == gap => {
                if ticks() - at >= RESTS {
                    if let Ok(mut f) = FOUND.lock() {
                        *f = Some(gap);
                    }
                    unsafe { _ = PostMessageW(Some(HWND(WINDOW.load(Ordering::Relaxed) as _)), WM_CAME, WPARAM(0), LPARAM(0)) };
                }
            }
            _ => since = Some((gap, ticks())),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Part {
    Bar,
    Swap,
}

struct Handle {
    hwnd: HWND,
    canvas: Canvas,
    look: Look,
    square: bool,
    gap: Option<Gap>,
    /// Its place on the screen, in pixels.
    at: RECT,
    /// How much of it is there, and whether it comes or goes.
    there: f32,
    comes: bool,
    stepped: u64,
    /// When the mouse was last on it or in its gap.
    seen: u64,
    hot: Option<Part>,
    /// The bar is in the hand: from the line to the mouse.
    held: Option<f32>,
    /// The soft light over the two windows, and how strong it is.
    lights: [HWND; 2],
    lit: f32,
}

thread_local! {
    static THE: RefCell<Option<Handle>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Handle) -> R) -> Option<R> {
    THE.with(|h| h.try_borrow_mut().ok().and_then(|mut h| h.as_mut().map(f)))
}

fn mouse() -> POINT {
    let mut p = POINT::default();
    unsafe { _ = GetCursorPos(&mut p) };
    p
}

impl Handle {
    fn come(&mut self) {
        let Some(gap) = FOUND.lock().ok().and_then(|f| *f) else { return };
        self.seen = ticks();
        if self.gap == Some(gap) && self.comes || self.held.is_some() || self.hot.is_some() && self.gap.is_some() {
            return;
        }
        let p = mouse();
        let scale = crate::tile::scale_of(unsafe { MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST) }.0 as isize);
        // Its bar comes under the mouse. Along the gap it never reaches beyond the two windows.
        let (thick, long) = ((THICK * scale).round(), (LONG * scale).round());
        let (i, j) = if gap.upright { (0, 1) } else { (1, 0) };
        let (across, along) = ((gap.at[i] + gap.at[i + 2]) / 2., [p.x as f32, p.y as f32][j]);
        if gap.at[j + 2] - gap.at[j] < long {
            return;
        }
        let first = (along - (LONG - BUTTON) / 2. * scale).between(gap.at[j], gap.at[j + 2] - long).round() as i32;
        let side = (across - thick / 2.).round() as i32;
        let (thick, long) = (thick as i32, long as i32);
        self.at = if gap.upright { RECT { left: side, top: first, right: side + thick, bottom: first + long } } else { RECT { left: first, top: side, right: first + long, bottom: side + thick } };
        (self.gap, self.comes, self.there, self.stepped) = (Some(gap), true, 0., ticks());
        let r = self.at;
        unsafe { _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOACTIVATE | SWP_SHOWWINDOW) };
        self.canvas.resize();
        self.paint();
        crate::beat::on(self.hwnd, 1);
    }

    fn go(&mut self) {
        (self.comes, self.hot, self.held) = (false, None, None);
        crate::beat::on(self.hwnd, 1);
    }

    fn step(&mut self) {
        let now = ticks();
        let passed = (now - self.stepped).min(50) as f32;
        self.stepped = now;
        let p = mouse();
        let on = p.x >= self.at.left && p.x < self.at.right && p.y >= self.at.top && p.y < self.at.bottom;
        if on || self.held.is_some() {
            self.seen = now;
        }
        if self.comes && now - self.seen > STAYS {
            self.go();
        }
        let quick = if crate::rules::still() { 1. } else { passed / COMES };
        self.there = (self.there + if self.comes { quick } else { -quick }).clamp(0., 1.);
        let lit = if self.hot == Some(Part::Swap) && self.comes { 1. } else { 0. };
        self.lit += (lit - self.lit).clamp(-quick, quick);
        self.light();
        if !self.comes && self.there <= 0. && self.lit <= 0. {
            self.gap = None;
            unsafe { _ = ShowWindow(self.hwnd, SW_HIDE) };
            return crate::beat::off(self.hwnd, 1);
        }
        self.paint();
    }

    /// Both windows shine softly while the button is under the mouse.
    fn light(&mut self) {
        let Some(gap) = self.gap else { return };
        for (n, window) in [gap.first, gap.second].into_iter().enumerate() {
            unsafe {
                if self.lit <= 0. {
                    _ = ShowWindow(self.lights[n], SW_HIDE);
                    continue;
                }
                if !IsWindowVisible(self.lights[n]).as_bool() {
                    let r = crate::glide::seen(window).0.map(|v| v as i32);
                    _ = SetWindowPos(self.lights[n], Some(HWND_TOPMOST), r[0], r[1], r[2] - r[0], r[3] - r[1], SWP_NOACTIVATE | SWP_SHOWWINDOW);
                    _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                }
                _ = SetLayeredWindowAttributes(self.lights[n], COLORREF(0), (self.lit * 44.) as u8, LWA_ALPHA);
            }
        }
    }

    /// Its bar and its button within the window, in points.
    fn parts(&self) -> (Rect, Rect) {
        let upright = self.gap.is_none_or(|g| g.upright);
        if upright { (rect(0., 0., THICK, LONG - BUTTON), rect(0., LONG - BUTTON, THICK, LONG)) } else { (rect(0., 0., LONG - BUTTON, THICK), rect(LONG - BUTTON, 0., LONG, THICK)) }
    }

    fn paint(&mut self) {
        let Some(gap) = self.gap else { return };
        if !self.canvas.begin(rgb(0, 0.)) {
            return;
        }
        let much = crate::rules::ease(self.there);
        self.canvas.veil((much * 1.6).min(1.));
        // It grows out of the gap: as thin as that at first, then as thick as it is.
        let scale = self.canvas.scale();
        let thin = if gap.upright { gap.at[2] - gap.at[0] } else { gap.at[3] - gap.at[1] } / scale;
        let (off, short) = ((1. - much) * (THICK - thin.min(THICK)) / 2. + 1., (1. - much) * LONG * 0.3 + 1.);
        let whole = if gap.upright { rect(off, short, THICK - off, LONG - short) } else { rect(short, off, LONG - short, THICK - off) };
        // As round as it can be, in every style that has round corners.
        let round = if self.square { 0. } else { 400. };
        self.canvas.surface(whole, round, &self.look);
        let look = self.look;
        // Beside a hard shadow the sheet is smaller: what stands on it keeps to its middle.
        let body = self.canvas.body(whole, &look);
        let by = ((body.l + body.r - whole.l - whole.r) / 2., (body.t + body.b - whole.t - whole.b) / 2.);
        let (bar, button) = self.parts();
        let moved = |r: Rect| rect(r.l + by.0, r.t + by.1, r.r + by.0, r.b + by.1);
        let (bar, button) = (moved(bar), moved(button));
        let ink = |hot: bool| if hot { look.text } else { look.dim };
        // The bar: a short line along the gap that gets longer under the mouse.
        let hot = self.hot == Some(Part::Bar) || self.held.is_some();
        let (half, thick) = (if hot { 17. } else { 13. } * much, 1.5);
        let (x, y) = ((bar.l + bar.r) / 2., (bar.t + bar.b) / 2. + if gap.upright { 3. } else { 0. });
        let grip = if gap.upright { rect(x - thick, y - half, x + thick, y + half) } else { rect(x + 3. - half, y - thick, x + 3. + half, y + thick) };
        self.canvas.fill(grip, ink(hot), if self.square { 0. } else { thick });
        // The button: two arrows that go the way the windows will.
        let hot = self.hot == Some(Part::Swap);
        if hot {
            self.canvas.fill(button.inset(3., 3.), alpha(look.text, 0.14), if self.square { 0. } else { button.w().min(button.h()) / 2. - 3. });
        }
        self.canvas.icon(if gap.upright { 0xE8AB } else { 0xE8CB }, button, 12. * much.max(0.4), ink(hot));
        self.canvas.end();
    }

    fn at_point(&self, l: LPARAM) -> Option<Part> {
        let s = self.canvas.scale();
        let p = dot((l.0 & 0xFFFF) as i16 as f32 / s, (l.0 >> 16 & 0xFFFF) as i16 as f32 / s);
        let (bar, button) = self.parts();
        if button.has(p) { Some(Part::Swap) } else { bar.has(p).then_some(Part::Bar) }
    }

    /// The bar goes with the hand, and the handle with it.
    fn pull(&mut self) {
        let (Some(gap), Some(off)) = (self.gap, self.held) else { return };
        let p = mouse();
        let to = if gap.upright { p.x } else { p.y } as f32 - off;
        crate::tile::pull(gap.first, gap.upright, to);
        // Where the line really is, says the window beside it: it may not get any smaller.
        let is = crate::tile::edge_of(gap.first, gap.upright).unwrap_or(to) + if gap.upright { gap.at[2] - gap.at[0] } else { gap.at[3] - gap.at[1] } / 2.;
        let (wide, high) = (self.at.right - self.at.left, self.at.bottom - self.at.top);
        if gap.upright { self.at.left = is.round() as i32 - wide / 2 } else { self.at.top = is.round() as i32 - high / 2 }
        (self.at.right, self.at.bottom) = (self.at.left + wide, self.at.top + high);
        unsafe { _ = SetWindowPos(self.hwnd, None, self.at.left, self.at.top, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
    }
}

unsafe extern "system" fn handle(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_CAME => _ = with(|h| h.come()),
            WM_TIMER if w.0 == 1 => _ = with(|h| h.step()),
            WM_TIMER if w.0 == crate::look::WARM => _ = with(|h| h.paint()),
            WM_PAINT => {
                with(|h| h.paint());
                _ = ValidateRect(Some(window), None);
            }
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            WM_SETCURSOR => {
                let shape = with(|h| if h.hot == Some(Part::Swap) { IDC_HAND } else if h.gap.is_none_or(|g| g.upright) { IDC_SIZEWE } else { IDC_SIZENS }).unwrap_or(IDC_ARROW);
                SetCursor(LoadCursorW(None, shape).ok());
                return LRESULT(1);
            }
            WM_MOUSEMOVE => _ = with(|h| {
                if h.held.is_some() {
                    return h.pull();
                }
                h.hot = h.at_point(l);
                h.seen = ticks();
                crate::beat::on(window, 1);
                let mut track = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: window, dwHoverTime: 0 };
                _ = TrackMouseEvent(&mut track);
            }),
            0x02A3 => _ = with(|h| if h.held.is_none() { h.hot = None }),
            WM_LBUTTONDOWN => _ = with(|h| {
                if let (Some(Part::Bar), Some(gap)) = (h.at_point(l), h.gap) {
                    let p = mouse();
                    let line = if gap.upright { gap.at[0] } else { gap.at[1] };
                    h.held = Some(if gap.upright { p.x } else { p.y } as f32 - line);
                    SetCapture(window);
                }
            }),
            WM_CAPTURECHANGED => {
                if with(|h| h.held.take().is_some()) == Some(true) {
                    crate::tile::pulled();
                    with(|h| h.go());
                }
            }
            WM_LBUTTONUP => {
                let held = with(|h| h.held.is_some()) == Some(true);
                if held {
                    // The rest happens as the mouse is given back.
                    _ = ReleaseCapture();
                } else if let Some(gap) = with(|h| h.gap.filter(|_| h.at_point(l) == Some(Part::Swap))).flatten() {
                    // Gone at once: the windows are about to pass where it stands.
                    with(|h| {
                        (h.there, h.lit) = (0., 0.);
                        h.light();
                        h.go();
                        h.step();
                    });
                    crate::tile::swap(gap.first, gap.second);
                }
            }
            WM_STATE => _ = with(|h| {
                let r = h.at;
                let out = format!("gap {:?}\r\nat {} {} {} {}\r\nthere {:.2}\r\nhot {:?}\r\nlit {:.2}\r\nlined {}\r\n", h.gap, r.left, r.top, r.right, r.bottom, h.there, h.hot, h.lit, LINED.load(Ordering::Relaxed));
                _ = std::fs::write(crate::base::join(&crate::settings::folder(), "handle.txt"), out);
            }),
            _ => return DefWindowProcW(window, message, w, l),
        }
        LRESULT(0)
    }
}

/// The window that wears the line now.
static LINED: AtomicIsize = AtomicIsize::new(0);

/// The line round the window in use, in this colour (as Windows writes it), or none. Windows draws it itself.
pub fn line(window: isize, colour: Option<u32>) {
    static WORN: Mutex<Option<u32>> = Mutex::new(None);
    let window = if colour.is_some() { window } else { 0 };
    let Ok(mut worn) = WORN.lock() else { return };
    let before = LINED.swap(window, Ordering::Relaxed);
    if before == window && *worn == colour {
        return;
    }
    *worn = colour;
    let put = |w: isize, c: u32| unsafe { _ = DwmSetWindowAttribute(hwnd(w), DWMWA_BORDER_COLOR, &c as *const _ as *const _, 4) };
    if before != 0 && before != window {
        // As Windows has it.
        put(before, 0xFFFF_FFFF);
    }
    if let (true, Some(c)) = (window != 0, colour) {
        put(window, c);
    }
}

/// Takes over what the settings say. On the thread that handles the messages.
pub fn read(s: &Settings) {
    let theme = s.theme_of(crate::settings::MENUS);
    with(|h| {
        h.look = Look::read(&theme);
        h.square = theme.square();
        _ = h.canvas.set_fonts(&theme);
        // The light over the windows has the accent's colour.
        let a = h.look.accent;
        let c = COLORREF((a.r * 255.) as u32 | ((a.g * 255.) as u32) << 8 | ((a.b * 255.) as u32) << 16);
        for w in h.lights {
            unsafe {
                let old = SetClassLongPtrW(w, GCLP_HBRBACKGROUND, CreateSolidBrush(c).0 as isize);
                _ = DeleteObject(HGDIOBJ(old as _));
                _ = InvalidateRect(Some(w), None, true);
            }
        }
    });
    let wanted = s.tiling && s.tile_handle;
    WANTED.store(wanted, Ordering::Relaxed);
    if wanted && !WATCHES.swap(true, Ordering::Relaxed) {
        std::thread::spawn(watch);
    }
}

pub fn start(s: &Settings) {
    unsafe {
        let instance: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(handle), hInstance: instance, lpszClassName: CLASS, ..Default::default() });
        unsafe extern "system" fn plain(w: HWND, m: u32, a: WPARAM, b: LPARAM) -> LRESULT {
            unsafe { DefWindowProcW(w, m, a, b) }
        }
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(plain), hInstance: instance, lpszClassName: w!("DocktLight"), ..Default::default() });
        let style = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE;
        let Ok(window) = CreateWindowExW(style | WS_EX_NOREDIRECTIONBITMAP, CLASS, w!("Dockt"), WS_POPUP, 0, 0, THICK as i32, LONG as i32, None, None, Some(instance), None) else { return };
        let light = || CreateWindowExW(style | WS_EX_LAYERED | WS_EX_TRANSPARENT, w!("DocktLight"), w!("Dockt"), WS_POPUP, 0, 0, 10, 10, None, None, Some(instance), None).unwrap_or_default();
        let theme = s.theme_of(crate::settings::MENUS);
        let Ok(canvas) = Canvas::new(window, &theme) else { return };
        _ = GetDpiForWindow(window);
        THE.with(|h| {
            *h.borrow_mut() = Some(Handle { hwnd: window, canvas, look: Look::read(&theme), square: theme.square(), gap: None, at: RECT::default(), there: 0., comes: false, stepped: 0, seen: 0, hot: None, held: None, lights: [light(), light()], lit: 0. })
        });
        WINDOW.store(window.0 as isize, Ordering::Relaxed);
    }
    read(s);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_gap_beside_the_mouse() {
        // One on the left, two above each other on the right.
        let all = [(1, 9, [0., 0., 100., 200.]), (2, 9, [110., 0., 200., 90.]), (3, 9, [110., 100., 200., 200.])];
        let g = |x, y| gap_at(&all, [x, y], 40.).map(|g| (g.first, g.second, g.upright));
        assert_eq!(g(105., 40.), Some((1, 2, true)));
        assert_eq!(g(105., 150.), Some((1, 3, true)));
        assert_eq!(g(150., 95.), Some((2, 3, false)));
        assert_eq!(g(50., 50.), None);
        assert_eq!(gap_at(&all, [105., 40.], 5.), None);
    }
}
