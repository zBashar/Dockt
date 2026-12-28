//! A slim bar on every other screen: the programs whose windows are there, the song, and the time. It does not repeat
//! the bar or the dock; it gives each extra screen what belongs to it. One switch turns it off.
use crate::base::*;
use crate::look::*;
use crate::settings::Settings;
use crate::tasks::Task;
use std::cell::RefCell;
use std::collections::HashMap;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;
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
const WM_ICON: u32 = WM_APP + 116;
const WM_APPBAR: u32 = WM_APP + 117;
const WM_MOUSELEAVE: u32 = 0x02A3;
/// How tall a strip is, and the room around what stands on it.
const SLIM: f32 = 32.;
const EDGE: f32 = 8.;

#[derive(Clone, Copy, PartialEq)]
enum Hit {
    Window(isize),
    Song,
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
    icons: HashMap<String, ID2D1Bitmap>,
    born: u64,
    /// The first screen has the notch: here its clock stands in the middle too.
    notch: bool,
}

struct Second {
    look: Look,
    square: bool,
    top: bool,
    strips: Vec<Strip>,
    pictures: HashMap<String, Picture>,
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
            let high = (if self.notch { crate::notch::STRIP } else { SLIM } * scale).round() as i32;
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

    /// The programs with a window on this screen: the window to bring forward, the program's path, its name.
    fn programs(&self, tasks: &[Task]) -> Vec<(isize, String, String)> {
        let mut found = Vec::new();
        for t in tasks {
            for w in &t.windows {
                let on = unsafe { MonitorFromWindow(HWND(*w as *mut _), MONITOR_DEFAULTTONULL) };
                if on.0 as isize == self.screen {
                    found.push((*w, t.path.clone(), t.name.clone()));
                    break;
                }
            }
        }
        found
    }

    fn at(&self, l: LPARAM) -> Option<Hit> {
        let s = self.canvas.scale();
        let p = dot(self.canvas.flip_x((l.0 & 0xFFFF) as i16 as f32 / s), (l.0 >> 16 & 0xFFFF) as i16 as f32 / s);
        self.zones.iter().find(|z| z.0.has(p)).map(|z| z.1)
    }

    fn paint(&mut self, look: &Look, square: bool, pictures: &HashMap<String, Picture>) -> Vec<String> {
        let mut wanted = Vec::new();
        if !self.canvas.begin(rgb(0, 0.)) {
            return wanted;
        }
        self.canvas.touched(self.hot.and_then(|h| self.zones.iter().rev().find(|z| z.1 == h).map(|z| z.0)));
        if self.canvas.lost.replace(false) {
            self.icons.clear();
        }
        let mut client = RECT::default();
        unsafe { _ = GetClientRect(self.hwnd, &mut client) };
        let wide = client.right as f32 / self.canvas.scale();
        self.canvas.mirror(crate::words::arabic(), wide);
        self.canvas.veil(crate::peek::ease((ticks() - self.born) as f32 / 300.));
        let (top, bottom) = if self.notch { (crate::notch::TOP, crate::notch::TOP + crate::notch::SMALL) } else { (3., SLIM - 3.) };
        let round = if square { 0. } else { (bottom - top) / 2. };
        let mut zones = Vec::new();
        let glance = crate::bar::glance().unwrap_or_default();

        // ---- at the end: the time and the date
        let (time, date) = crate::bar::clock_now(false);
        let says = format!("{time}  ·  {date}");
        let w = self.canvas.measure(&says, Font::Small) + 26.;
        let clock = if self.notch {
            // The same small notch as on the first screen, in the same place. Reached with the mouse, the real one comes.
            let (time, w) = crate::notch::small_clock(&self.canvas);
            let clock = rect((wide - w) / 2., crate::notch::TOP, (wide + w) / 2., crate::notch::TOP + crate::notch::SMALL);
            if !crate::notch::visits(&self.area) {
                self.canvas.surface(clock, if square { 0. } else { clock.h() / 2. }, look);
                self.canvas.figures(&time, dot(wide / 2., (clock.t + clock.b) / 2.), 15., look.text);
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

        // ---- at the start: the programs with a window on this screen
        let programs = self.programs(&crate::bar::tasks());
        let mut left = EDGE;
        if !programs.is_empty() {
            let each = 30.;
            let room = ((clock.l - 240. - EDGE) / each).max(1.) as usize;
            let shown = programs.len().min(room);
            let island = rect(EDGE, top, EDGE + shown as f32 * each + 8., bottom);
            self.canvas.surface(island, round, look);
            let front = unsafe { GetForegroundWindow().0 as isize };
            for (n, (window, path, _)) in programs.iter().take(shown).enumerate() {
                let cell = rect(island.l + 4. + n as f32 * each, top, island.l + 4. + (n + 1) as f32 * each, bottom);
                if self.hot == Some(Hit::Window(*window)) {
                    self.canvas.fill(cell.inset(2., 2.), look.selected, if square { 0. } else { 9. });
                }
                if !self.icons.contains_key(path) {
                    match pictures.get(path).filter(|p| !p.pixels.is_empty()).and_then(|p| self.canvas.bitmap(&crate::tasks::adapted(p, look.dark))) {
                        Some(made) => _ = self.icons.insert(path.clone(), made),
                        None if !pictures.contains_key(path) => wanted.push(path.clone()),
                        None => {}
                    }
                }
                let (cx, cy) = ((cell.l + cell.r) / 2., (cell.t + cell.b) / 2.);
                match self.icons.get(path) {
                    Some(icon) => self.canvas.image(icon, rect(cx - 9., cy - 9., cx + 9., cy + 9.), 1.),
                    None => self.canvas.fill(rect(cx - 8., cy - 8., cx + 8., cy + 8.), look.line, 4.),
                }
                // The one in front has its small line.
                if *window == front {
                    self.canvas.fill(rect(cx - 5., bottom - 3.5, cx + 5., bottom - 1.5), look.accent, 1.);
                }
                zones.push((cell, Hit::Window(*window)));
            }
            left = island.r + EDGE;
        }

        // ---- in the middle: the song that plays
        if let Some(song) = glance.song.filter(|s| s.playing) {
            let says = if song.artist.is_empty() { song.title.clone() } else { format!("{}  ·  {}", song.title, song.artist) };
            let w = (self.canvas.measure(&says, Font::Small) + 48.).min(420.).min(clock.l - left - 2. * EDGE);
            if w > 90. {
                let l = if self.notch { clock.l - EDGE - w } else { (wide / 2. - w / 2.).max(left) };
                let pill = rect(l, top, l + w, bottom);
                self.canvas.surface(pill, round, look);
                if self.hot == Some(Hit::Song) {
                    self.canvas.fill(pill, look.hover, round);
                }
                self.canvas.icon(0xE8D6, rect(pill.l + 6., top, pill.l + 30., bottom), 12., look.dim);
                self.canvas.text_in(&says, rect(pill.l + 32., top, pill.r - 12., bottom), Font::Small, look.text, Align::Left, false);
                zones.push((rect(pill.l, 0., pill.r, pill.b), Hit::Song));
            }
        }
        self.zones = zones;
        self.canvas.end();
        wanted
    }
}

impl Second {
    /// Makes a strip for each other screen that has none, and takes away the strips of screens that are gone or when
    /// the switch is off.
    fn settle(&mut self) {
        let settings = Settings::load();
        let theme = settings.theme();
        self.look = Look::read(&theme);
        if settings.notched() {
            self.look = self.look.floating();
        }
        // Signs drawn for the other ground (light on dark, dark on light) are made anew.
        self.strips.iter_mut().for_each(|s| s.icons.clear());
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
                let mut strip = Strip { hwnd, screen, area, canvas, registered: false, zones: Vec::new(), hot: None, icons: HashMap::new(), born: ticks(), notch: settings.notched() };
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
                let wanted = with(|s| {
                    let (look, square) = (s.look, s.square);
                    let pictures = &s.pictures;
                    s.strips.iter_mut().find(|x| x.hwnd == hwnd).map(|x| x.paint(&look, square, pictures)).unwrap_or_default()
                })
                .unwrap_or_default();
                _ = ValidateRect(Some(hwnd), None);
                if !wanted.is_empty() {
                    with(|s| {
                        for p in &wanted {
                            s.pictures.insert(p.clone(), Picture::default());
                        }
                    });
                    let size = (18. * GetDpiForWindow(hwnd) as f32 / 96.).round() as i32;
                    crate::tasks::want_icons(Win::of(hwnd), WM_ICON, wanted, size);
                }
            }
            WM_ICON => {
                let picture = take::<Picture>(l);
                with(|s| {
                    s.pictures.insert(picture.key.clone(), *picture);
                    for x in &s.strips {
                        x.redraw();
                    }
                });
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
                match hit {
                    Some(Hit::Window(window)) => crate::tasks::show(window),
                    Some(Hit::Song) => crate::bar::play_pause(),
                    Some(Hit::Clock) | None => {}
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
            WM_DISPLAYCHANGE => read(),
            WM_STATE => {
                with(|s| {
                    let mut out = format!("strips {}\r\n", s.strips.len());
                    for x in &s.strips {
                        let mut at = RECT::default();
                        _ = GetWindowRect(x.hwnd, &mut at);
                        out += &format!("strip {} {} {} {} programs {}\r\n", at.left, at.top, at.right, at.bottom, x.programs(&crate::bar::tasks()).len());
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
    let theme = Settings::load().theme();
    let second = Second { look: Look::read(&theme), square: theme.square(), top: true, strips: Vec::new(), pictures: HashMap::new() };
    THE.with(|s| *s.borrow_mut() = Some(second));
    read();
}
