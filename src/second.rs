//! What stands on every other screen: only the clock at the top. The dock and the opened programs are on the main
//! screen alone, wherever their windows are. One switch turns it off.
use crate::base::*;
use crate::look::*;
use crate::settings::Settings;
use std::cell::RefCell;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

pub const CLASS: PCWSTR = w!("DocktSecond");
/// Writes what each strip shows into `second.txt`, for the tests.
pub const WM_STATE: u32 = WM_APP + 115;
const WM_APPBAR: u32 = WM_APP + 117;
const WM_MOUSELEAVE: u32 = 0x02A3;
/// How tall a strip is, and the room around what stands on it.
const SLIM: f32 = 32.;
const EDGE: f32 = 8.;

#[derive(Clone, Copy, PartialEq)]
enum Hit {
    Clock,
}

struct Strip {
    hwnd: HWND,
    /// The screen it lies on, as Windows names it.
    screen: isize,
    area: RECT,
    canvas: Canvas,
    registered: bool,
    zones: Vec<(Rect, Hit)>,
    hot: Option<Hit>,
    born: u64,
    /// The first screen has the notch: here its clock stands in the middle too.
    notch: bool,
}

struct Second {
    look: Look,
    square: bool,
    top: bool,
    strips: Vec<Strip>,
}

thread_local! {
    static THE: RefCell<Option<Second>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Second) -> R) -> Option<R> {
    THE.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(f)))
}

/// Every screen but the first one: its name and where it lies. For a test, the first one counts as another.
fn screens() -> Vec<(isize, RECT)> {
    unsafe extern "system" fn each(screen: HMONITOR, _: HDC, _: *mut RECT, all: LPARAM) -> BOOL {
        unsafe {
            let mut about = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            if GetMonitorInfoW(screen, &mut about).as_bool() && (about.dwFlags & 1 == 0 || std::env::var("DOCKT_SECOND_TEST").is_ok()) {
                (*(all.0 as *mut Vec<(isize, RECT)>)).push((screen.0 as isize, about.rcMonitor));
            }
        }
        TRUE
    }
    let mut all: Vec<(isize, RECT)> = Vec::new();
    unsafe { _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut all as *mut _ as isize)) };
    all
}

impl Strip {
    fn place(&mut self, top: bool) {
        unsafe {
            let scale = GetDpiForWindow(self.hwnd) as f32 / 96.;
            let high = (if self.notch { crate::fit::strip() } else { SLIM } * scale).round() as i32;
            // In a test it lies on the first screen, at the edge the bar does not use.
            let top = if std::env::var("DOCKT_SECOND_TEST").is_ok() { !top } else { top };
            let a = self.area;
            let mut data = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: self.hwnd, uCallbackMessage: WM_APPBAR, ..Default::default() };
            if !self.registered {
                SHAppBarMessage(ABM_NEW, &mut data);
                self.registered = true;
            }
            data.uEdge = if top { ABE_TOP } else { ABE_BOTTOM };
            data.rc = if top { RECT { left: a.left, top: a.top, right: a.right, bottom: a.top + high } } else { RECT { left: a.left, top: a.bottom - high, right: a.right, bottom: a.bottom } };
            SHAppBarMessage(ABM_QUERYPOS, &mut data);
            if top {
                data.rc.bottom = data.rc.top + high;
            } else {
                data.rc.top = data.rc.bottom - high;
            }
            SHAppBarMessage(ABM_SETPOS, &mut data);
            let r = data.rc;
            _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
        self.canvas.resize();
        self.redraw();
    }

    fn unplace(&mut self) {
        if self.registered {
            let mut data = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: self.hwnd, ..Default::default() };
            unsafe { SHAppBarMessage(ABM_REMOVE, &mut data) };
            self.registered = false;
        }
    }

    fn redraw(&self) {
        unsafe { _ = InvalidateRect(Some(self.hwnd), None, false) }
    }

    fn at(&self, l: LPARAM) -> Option<Hit> {
        let s = self.canvas.scale();
        let p = dot(self.canvas.flip_x((l.0 & 0xFFFF) as i16 as f32 / s), (l.0 >> 16 & 0xFFFF) as i16 as f32 / s);
        self.zones.iter().find(|z| z.0.has(p)).map(|z| z.1)
    }

    fn paint(&mut self, look: &Look, square: bool) {
        if !self.canvas.begin(rgb(0, 0.)) {
            return;
        }
        self.canvas.touched(self.hot.and_then(|h| self.zones.iter().rev().find(|z| z.1 == h).map(|z| z.0)));
        self.canvas.lost.set(false);
        let mut client = RECT::default();
        unsafe { _ = GetClientRect(self.hwnd, &mut client) };
        let wide = client.right as f32 / self.canvas.scale();
        self.canvas.mirror(crate::words::arabic(), wide);
        self.canvas.veil(crate::peek::ease((ticks() - self.born) as f32 / 300.));
        let (top, bottom) = if self.notch { (crate::fit::top(), crate::fit::top() + crate::fit::high()) } else { (3., SLIM - 3.) };
        let round = if square { 0. } else { (bottom - top) / 2. };
        let mut zones = Vec::new();

        // ---- at the end: the time and the date
        let (time, date) = crate::bar::clock_now(false);
        let says = format!("{time}  ·  {date}");
        let w = self.canvas.measure(&says, Font::Small) + 26.;
        let clock = if self.notch {
            // The same small notch as on the first screen, in the same place. Reached with the mouse, the real one comes.
            let (time, w) = crate::notch::small_clock(&self.canvas);
            let clock = rect((wide - w) / 2., crate::fit::top(), (wide + w) / 2., crate::fit::top() + crate::fit::high());
            if !crate::notch::visits(&self.area) {
                self.canvas.surface(clock, if square { 0. } else { crate::fit::round() }, look);
                self.canvas.figures(&time, dot(wide / 2., (clock.t + clock.b) / 2.), crate::fit::figures(), look.text);
            }
            clock
        } else {
            let clock = rect(wide - EDGE - w, top, wide - EDGE, bottom);
            self.canvas.surface(clock, round, look);
            self.canvas.text_in(&says, clock, Font::Small, look.text, Align::Center, false);
            clock
        };
        // Up to the very edge of the screen: the air over it is no gap for the mouse.
        zones.push((rect(clock.l, 0., clock.r, clock.b), Hit::Clock));

        self.zones = zones;
        self.canvas.end();
    }
}

impl Second {
    /// Makes a strip for each other screen that has none, and takes away the strips of screens that are gone or when
    /// the switch is off.
    fn settle(&mut self) {
        let settings = Settings::load();
        let theme = settings.theme_of(crate::settings::NOTCH);
        self.look = Look::read(&theme);
        if settings.notched() {
            self.look = self.look.floating();
        }
        self.square = theme.square();
        self.top = settings.top;
        let wanted = if settings.second { screens() } else { Vec::new() };
        let mut n = 0;
        while n < self.strips.len() {
            if wanted.iter().any(|w| w.0 == self.strips[n].screen) {
                n += 1;
            } else {
                let mut gone = self.strips.remove(n);
                gone.unplace();
                unsafe { _ = DestroyWindow(gone.hwnd) };
            }
        }
        for (screen, area) in wanted {
            if let Some(strip) = self.strips.iter_mut().find(|s| s.screen == screen) {
                (strip.area, strip.notch) = (area, settings.notched());
                _ = strip.canvas.set_fonts(&theme);
                strip.place(self.top);
                continue;
            }
            unsafe {
                let instance = GetModuleHandleW(None).unwrap_or_default();
                let style = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP;
                let Ok(hwnd) = CreateWindowExW(style, CLASS, &h(crate::NAME), WS_POPUP, area.left, area.top, 100, 32, None, None, Some(instance.into()), None) else { continue };
                let Ok(canvas) = Canvas::new(hwnd, &theme) else { continue };
                let mut strip = Strip { hwnd, screen, area, canvas, registered: false, zones: Vec::new(), hot: None, born: ticks(), notch: settings.notched() };
                strip.place(self.top);
                SetTimer(Some(hwnd), 2, 1000, None);
                crate::beat::on(hwnd, 1);
                self.strips.push(strip);
            }
        }
    }
}

/// The settings or the screens changed.
/// A film or a game filling a screen takes that screen's strip away, and its end brings it back.
pub fn full() {
    with(|s| {
        for x in &s.strips {
            unsafe {
                let (full, seen) = (crate::tasks::filled(x.hwnd), IsWindowVisible(x.hwnd).as_bool());
                if full && seen {
                    _ = ShowWindow(x.hwnd, SW_HIDE);
                } else if !full && !seen {
                    _ = SetWindowPos(x.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
                }
            }
        }
    });
}

/// The notch has come to one of these screens, or gone from it.
pub fn redraw() {
    with(|s| s.strips.iter().for_each(|x| x.redraw()));
}

pub fn read() {
    with(|s| s.settle());
}

/// Windows' desktop has started again and knows nothing of the strips: they ask for their room once more.
pub fn again() {
    with(|s| {
        let top = s.top;
        for x in &mut s.strips {
            x.unplace();
            x.place(top);
        }
    });
    full();
}

/// Gives the room at the edge of each screen back, when Dockt goes.
pub fn close() {
    with(|s| {
        for mut strip in s.strips.drain(..) {
            strip.unplace();
            unsafe { _ = DestroyWindow(strip.hwnd) };
        }
    });
}

unsafe extern "system" fn handle(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_TIMER if w.0 == crate::look::WARM => {
                _ = InvalidateRect(Some(hwnd), None, false);
                _ = UpdateWindow(hwnd);
            }
            WM_PAINT => {
                with(|s| {
                    let (look, square) = (s.look, s.square);
                    if let Some(x) = s.strips.iter_mut().find(|x| x.hwnd == hwnd) {
                        x.paint(&look, square);
                    }
                });
                _ = ValidateRect(Some(hwnd), None);
            }
            WM_TIMER if w.0 == 3 => {
                _ = KillTimer(Some(hwnd), 3);
                // Still there after a moment, not only on the way over it.
                if let Some(area) = with(|s| s.strips.iter().find(|x| x.hwnd == hwnd && x.hot == Some(Hit::Clock)).map(|x| x.area)).flatten() {
                    crate::notch::visit(area, false);
                }
            }
            // It comes softly; after that it is drawn once a second, for the time and the windows.
            WM_TIMER if w.0 == 1 => {
                with(|s| {
                    if let Some(x) = s.strips.iter().find(|x| x.hwnd == hwnd) {
                        x.redraw();
                        if ticks() - x.born > 400 {
                            crate::beat::off(hwnd, 1);
                        }
                    }
                });
            }
            WM_TIMER => {
                // Windows' own "show the desktop" puts the desktop above everything: the clock comes back above it.
                let mut own = RECT::default();
                if IsWindowVisible(hwnd).as_bool() && GetWindowRect(hwnd, &mut own).is_ok() && crate::tasks::desktop_over((own.left + own.right) / 2, (own.top + own.bottom) / 2) {
                    _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                }
                with(|s| s.strips.iter().find(|x| x.hwnd == hwnd).map(|x| x.redraw()));
            }
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            WM_MOUSEMOVE => {
                with(|s| {
                    if let Some(x) = s.strips.iter_mut().find(|x| x.hwnd == hwnd) {
                        let hot = x.at(l);
                        if hot != x.hot {
                            if x.notch && hot == Some(Hit::Clock) {
                                SetTimer(Some(hwnd), 3, 90, None);
                            }
                            x.hot = hot;
                            x.redraw();
                        }
                    }
                });
                let mut track = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                _ = TrackMouseEvent(&mut track);
            }
            WM_MOUSELEAVE => {
                with(|s| {
                    if let Some(x) = s.strips.iter_mut().find(|x| x.hwnd == hwnd) {
                        x.hot = None;
                        x.redraw();
                    }
                });
            }
            WM_LBUTTONUP => {
                let hit = with(|s| s.strips.iter().find(|x| x.hwnd == hwnd).and_then(|x| x.at(l))).flatten();
                if hit == Some(Hit::Clock)
                    && let Some(area) = with(|s| s.strips.iter().find(|x| x.hwnd == hwnd && x.notch).map(|x| x.area)).flatten()
                {
                    crate::notch::visit(area, true);
                }
            }
            WM_RBUTTONUP => crate::edit::open(),
            WM_APPBAR if w.0 as u32 == ABN_POSCHANGED => {
                with(|s| {
                    let top = s.top;
                    if let Some(x) = s.strips.iter_mut().find(|x| x.hwnd == hwnd) {
                        x.place(top);
                    }
                });
            }
            WM_APPBAR if w.0 as u32 == ABN_FULLSCREENAPP => {
                // A film or a game over the whole screen goes above it.
                _ = SetWindowPos(hwnd, Some(if l.0 != 0 { HWND_BOTTOM } else { HWND_TOPMOST }), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
            WM_DISPLAYCHANGE | WM_DPICHANGED => read(),
            WM_STATE => {
                with(|s| {
                    let mut out = format!("strips {}\r\n", s.strips.len());
                    for x in &s.strips {
                        let mut at = RECT::default();
                        _ = GetWindowRect(x.hwnd, &mut at);
                        out += &format!("strip {} {} {} {} things {}\r\n", at.left, at.top, at.right, at.bottom, x.zones.len());
                    }
                    _ = std::fs::write(join(&crate::settings::folder(), "second.txt"), out);
                });
            }
            _ => return DefWindowProcW(hwnd, message, w, l),
        }
        LRESULT(0)
    }
}

/// On the thread that handles the messages.
pub fn start() {
    unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let class = WNDCLASSW { lpfnWndProc: Some(handle), hInstance: instance.into(), lpszClassName: CLASS, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() };
        RegisterClassW(&class);
    }
    let theme = Settings::load().theme_of(crate::settings::NOTCH);
    let second = Second { look: Look::read(&theme), square: theme.square(), top: true, strips: Vec::new() };
    THE.with(|s| *s.borrow_mut() = Some(second));
    read();
}
