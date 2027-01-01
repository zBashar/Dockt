//! A short menu drawn by Dockt itself, in the look that is chosen: the same ground, corners and motion as its panels.
//! It stands in for the white menu of Windows. A press outside, or Esc, closes it.

use crate::base::*;
use crate::look::*;
use crate::settings::Settings;
use std::cell::RefCell;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

pub const CLASS: PCWSTR = w!("DocktMenu");
pub const WM_STATE: u32 = WM_APP + 131;
/// The timer that looks for a press beside the menu.
const LOOKS: usize = 7;

const WM_MOUSELEAVE: u32 = 0x02A3;
const ROW: f32 = 34.;
const PAD: f32 = 6.;

/// One line: its number for the one who asked (0: a thin line between groups), its sign, its words, and whether it
/// is ticked.
pub struct Line {
    pub id: usize,
    pub sign: u16,
    pub words: String,
    pub on: bool,
    /// The menu stays open when this line is chosen: what it does is shown in the line itself.
    pub stay: bool,
    /// Something is being done: the sign turns.
    pub spin: bool,
}

pub fn line(id: usize, sign: u16, words: &str) -> Line {
    Line { id, sign, words: crate::words::said(words).into_owned(), on: false, stay: false, spin: false }
}

pub fn rule() -> Line {
    Line { id: 0, sign: 0, words: String::new(), on: false, stay: false, spin: false }
}

struct Menu {
    hwnd: HWND,
    canvas: Canvas,
    look: Look,
    square: bool,
    lines: Vec<Line>,
    /// Who asked, and the message it gets with the number of the chosen line.
    owner: HWND,
    answer: u32,
    hot: Option<usize>,
    born: u64,
    gone: u64,
    wide: f32,
    /// Whether it grows upwards from the mouse (asked from the dock) or downwards.
    up: bool,
    clear: Option<Clear>,
}

/// The line a menu keeps clear of, on the screen: the edge of a dock. It stands wholly beyond it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Clear {
    Above(i32),
    RightOf(i32),
    LeftOf(i32),
}

thread_local! {
    static THE: RefCell<Option<Menu>> = const { RefCell::new(None) };
    static AT: std::cell::Cell<Option<(i32, i32)>> = const { std::cell::Cell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Menu) -> R) -> Option<R> {
    THE.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(f)))
}

impl Menu {
    fn redraw(&self) {
        unsafe { _ = InvalidateRect(Some(self.hwnd), None, false) }
    }

    fn visible(&self) -> bool {
        unsafe { IsWindowVisible(self.hwnd).as_bool() }
    }

    fn risen(&self) -> f32 {
        if self.gone > 0 { crate::rules::left(ticks() - self.gone) } else { crate::rules::ease((ticks() - self.born) as f32 / crate::rules::GROW) }
    }

    fn top(&self, n: usize) -> f32 {
        PAD + self.lines[..n].iter().map(|l| if l.id == 0 { 9. } else { ROW }).sum::<f32>()
    }

    fn high(&self) -> f32 {
        self.top(self.lines.len()) + PAD
    }

    fn show(&mut self, owner: HWND, answer: u32, lines: Vec<Line>, up: bool, clear: Option<Clear>) {
        let theme = Settings::load().theme_of(crate::settings::MENUS);
        self.look = Look::read(&theme);
        self.square = theme.square();
        _ = self.canvas.set_fonts(&theme);
        (self.owner, self.answer, self.lines, self.up, self.clear, self.hot) = (owner, answer, lines, up, clear, None);
        (self.born, self.gone) = (ticks(), 0);
        self.canvas.fit([0.88, 1., 1.2][crate::ways::get(crate::ways::MENU).clamp(0, 2) as usize]);
        let mut at = POINT::default();
        unsafe { _ = GetCursorPos(&mut at) };
        // Asked for with a key it stands where it belongs, not where the mouse happens to be.
        if let Some((x, y)) = AT.take() {
            at = POINT { x, y };
        }
        self.canvas.settle(at.x, at.y);
        self.wide = self.lines.iter().map(|l| self.canvas.measure(&l.words, Font::Body)).fold(120., f32::max) + 44. + 40.;
        unsafe {
            let scale = self.canvas.scale();
            let (w, h) = ((self.wide * scale) as i32, (self.high() * scale) as i32);
            let screen = monitor_of(at);
            let x = match self.clear {
                Some(Clear::RightOf(edge)) => edge + 8,
                Some(Clear::LeftOf(edge)) => edge - w - 8,
                _ => at.x - if crate::words::arabic() { w } else { 0 },
            }
            .clamp(screen.left + 8, (screen.right - w - 8).max(screen.left + 8));
            let y = match self.clear {
                Some(Clear::Above(edge)) => edge - h - 8,
                Some(_) => at.y - h / 2,
                None if up => at.y - h - 8,
                None => at.y + 8,
            }
            .clamp(screen.top + 8, (screen.bottom - h - 8).max(screen.top + 8));
            _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE);
            self.canvas.resize();
            self.canvas.ready(self.look.sees());
            _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            if !SetForegroundWindow(self.hwnd).as_bool() || GetForegroundWindow() != self.hwnd {
                let front = GetWindowThreadProcessId(GetForegroundWindow(), None);
                let own = GetCurrentThreadId();
                _ = AttachThreadInput(own, front, true);
                _ = BringWindowToTop(self.hwnd);
                _ = SetForegroundWindow(self.hwnd);
                _ = AttachThreadInput(own, front, false);
            }
            _ = SetFocus(Some(self.hwnd));
        }
        crate::beat::on(self.hwnd, 1);
    }

    fn pressed_beside(&self) -> bool {
        unsafe {
            let (mut at, mut r) = (POINT::default(), RECT::default());
            _ = GetCursorPos(&mut at);
            _ = GetWindowRect(self.hwnd, &mut r);
            let within = at.x >= r.left && at.x < r.right && at.y >= r.top && at.y < r.bottom;
            !within && [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON].iter().any(|b| GetAsyncKeyState(b.0 as i32) as u16 & 0x8000 != 0)
        }
    }

    fn hide(&mut self) {
        if self.gone == 0 && self.visible() {
            self.gone = ticks();
            crate::beat::on(self.hwnd, 1);
        }
    }

    fn step(&mut self) -> bool {
        if self.gone > 0 && ticks() - self.gone >= crate::rules::LEAVE as u64 {
            self.gone = 0;
            unsafe { _ = ShowWindow(self.hwnd, SW_HIDE) };
            return false;
        }
        // A press beside it on something that never takes the front, like the notch or the dock, closes it as well.
        if self.gone == 0 && ticks() - self.born > 120 && self.pressed_beside() {
            self.hide();
        }
        if self.gone == 0 && ticks() - self.born >= 420 && !self.lines.iter().any(|l| l.spin) {
            // At rest it only looks for that press, and draws nothing.
            crate::beat::off(self.hwnd, 1);
            unsafe { _ = SetTimer(Some(self.hwnd), LOOKS, 40, None) };
            return true;
        }
        if !self.canvas.flows(self.born, self.gone) || self.lines.iter().any(|l| l.spin) {
            self.redraw();
        }
        self.gone > 0 || ticks() - self.born < 420 || self.lines.iter().any(|l| l.spin)
    }

    fn paint(&mut self) {
        self.canvas.carry(self.born, self.gone, self.up as usize, if self.gone > 0 { crate::rules::LEAVE } else { crate::rules::GROW });
        if !self.canvas.begin(rgb(0, 0.)) {
            return;
        }
        let look = self.look;
        let (w, h) = (self.wide, self.high());
        self.canvas.touched(self.hot.map(|n| rect(PAD, self.top(n), w - PAD, self.top(n) + ROW)));
        self.canvas.mirror(crate::words::arabic(), w);
        self.canvas.veil(crate::rules::shown(self.risen()));
        let round = if self.square { 0. } else { 14. };
        self.canvas.surface(rect(0., 0., w, h), round, &look);
        for n in 0..self.lines.len() {
            let top = self.top(n);
            let l = &self.lines[n];
            if l.id == 0 {
                self.canvas.fill(rect(PAD + 8., top + 4., w - PAD - 8., top + 5.), look.line, 0.);
                continue;
            }
            // Each line comes a moment after the one above it.
            let come = if self.gone > 0 { 1. } else { crate::rules::content(ticks() - self.born, n.min(6)) };
            let row = rect(PAD, top, w - PAD, top + ROW);
            if self.hot == Some(n) {
                self.canvas.fill(row.inset(0., 1.), look.hover, if self.square { 0. } else { crate::rules::ROW });
            }
            if l.spin {
                // Eight points in a ring, the brightest going round: something is being done.
                let (cx, cy) = (row.l + 20., (row.t + row.b) / 2.);
                let turn = (ticks() % 900) as f32 / 900. * 8.;
                for k in 0..8 {
                    let angle = k as f32 * std::f32::consts::TAU / 8.;
                    let behind = (turn - k as f32).rem_euclid(8.) / 8.;
                    self.canvas.circle(dot(cx + angle.cos() * 6., cy + angle.sin() * 6.), 1.4, alpha(look.text, (1. - behind) * 0.9 * come + 0.08));
                }
            } else {
                self.canvas.icon(l.sign, rect(row.l + 6., row.t, row.l + 34., row.b), 14., alpha(look.dim, come));
            }
            self.canvas.text(&l.words, rect(row.l + if l.sign == 0 && !l.spin { 14. } else { 40. }, row.t, row.r - 30., row.b), Font::Body, alpha(look.text, come));
            if l.on {
                self.canvas.icon(0xE73E, rect(row.r - 30., row.t, row.r - 4., row.b), 12., alpha(look.accent_text, come));
            }
        }
        if crate::speak::asked() {
            let rows = (0..self.lines.len()).filter(|n| self.lines[*n].id != 0).map(|n| (rect(PAD, self.top(n), w - PAD, self.top(n) + ROW), n));
            let parts = crate::speak::parts(&self.canvas, rows, |n, p| (p.kind, p.name, p.on, p.focus) = (crate::speak::Kind::MenuLine, self.lines[n].words.to_string(), self.lines[n].on, self.hot == Some(n)));
            crate::speak::note(self.hwnd, "Menu", parts);
        }
        self.canvas.end();
    }

    fn at(&self, l: LPARAM) -> Option<usize> {
        let y = (l.0 >> 16 & 0xFFFF) as i16 as f32 / self.canvas.scale();
        (0..self.lines.len()).find(|&n| self.lines[n].id != 0 && y >= self.top(n) && y < self.top(n) + ROW)
    }

    fn choose(&mut self, n: usize) {
        let mut stay = false;
        if let Some(l) = self.lines.get_mut(n) {
            unsafe { _ = PostMessageW(Some(self.owner), self.answer, WPARAM(l.id), LPARAM(0)) };
            if l.stay {
                (stay, l.spin) = (true, true);
                crate::beat::on(self.hwnd, 1);
            }
        }
        if !stay {
            self.hide();
        }
    }

    fn state(&self) {
        let mut out = format!("visible {}\r\n", (self.visible() && self.gone == 0) as u8);
        for (n, l) in self.lines.iter().enumerate() {
            if l.id != 0 {
                out += &format!("line {} {:.0} {:.0} {}\r\n", l.id, self.wide / 2., self.top(n) + ROW / 2., l.words);
            }
        }
        _ = std::fs::write(join(&crate::settings::folder(), "menu-state.txt"), out);
    }
}

/// The screen the point is on, without what bars keep for themselves.
fn monitor_of(at: POINT) -> RECT {
    unsafe {
        let mut about = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        _ = GetMonitorInfoW(MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST), &mut about);
        about.rcMonitor
    }
}

unsafe extern "system" fn handle(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_TIMER if w.0 == crate::look::WARM => {
                _ = InvalidateRect(Some(hwnd), None, false);
                _ = UpdateWindow(hwnd);
            }
            WM_PAINT => {
                if with(|m| m.paint()).is_none() {
                    crate::look::later(hwnd);
                }
                _ = ValidateRect(Some(hwnd), None);
            }
            WM_TIMER if w.0 == LOOKS => {
                if with(|m| {
                    if m.gone == 0 && m.visible() && m.pressed_beside() {
                        m.hide();
                    }
                    m.gone == 0 && m.visible()
                }) == Some(false) {
                    _ = KillTimer(Some(hwnd), LOOKS);
                }
            }
            WM_TIMER => {
                if with(|m| m.step()) == Some(false) {
                    crate::beat::off(hwnd, 1);
                }
            }
            WM_MOUSEMOVE => {
                with(|m| {
                    let hot = m.at(l);
                    if hot != m.hot {
                        m.hot = hot;
                        m.redraw();
                    }
                    let mut track = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                    _ = TrackMouseEvent(&mut track);
                });
            }
            WM_MOUSELEAVE => {
                with(|m| {
                    m.hot = None;
                    m.redraw();
                });
            }
            WM_LBUTTONDOWN => {
                with(|m| {
                    let on = m.at(l).map(|n| rect(PAD, m.top(n), m.wide - PAD, m.top(n) + ROW).inset(0., 1.));
                    m.canvas.touch(l, on, crate::rules::ROW);
                });
            }
            WM_LBUTTONUP => {
                with(|m| m.canvas.let_go());
                with(|m| {
                    if let Some(n) = m.at(l) {
                        m.choose(n);
                    }
                });
            }
            WM_KEYDOWN => {
                with(|m| {
                    let real: Vec<usize> = (0..m.lines.len()).filter(|&n| m.lines[n].id != 0).collect();
                    let at = m.hot.and_then(|h| real.iter().position(|&n| n == h));
                    match VIRTUAL_KEY(w.0 as u16) {
                        VK_ESCAPE => m.hide(),
                        VK_DOWN => m.hot = real.get(at.map_or(0, |a| (a + 1) % real.len().max(1))).copied(),
                        VK_UP => m.hot = real.get(at.map_or(real.len().saturating_sub(1), |a| (a + real.len() - 1) % real.len().max(1))).copied(),
                        VK_RETURN if !crate::base::repeats() => {
                            if let Some(n) = m.hot {
                                m.choose(n);
                            }
                        }
                        _ => {}
                    }
                    m.redraw();
                });
            }
            // A press anywhere else takes the front from it: it goes.
            WM_ACTIVATE if w.0 & 0xFFFF == 0 => {
                with(|m| m.hide());
            }
            WM_STATE => {
                with(|m| m.state());
            }
            _ => return crate::speak::other(hwnd, message, w, l),
        }
        LRESULT(0)
    }
}

/// Makes the hidden window. On the thread that handles the messages.
pub fn start() {
    unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let class = WNDCLASSW { lpfnWndProc: Some(handle), hInstance: instance.into(), lpszClassName: CLASS, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() };
        RegisterClassW(&class);
        let style = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP;
        let Ok(hwnd) = CreateWindowExW(style, CLASS, &h(crate::NAME), WS_POPUP, 0, 0, 100, 100, None, None, Some(instance.into()), None) else { return };
        let theme = Settings::load().theme_of(crate::settings::MENUS);
        let Ok(canvas) = Canvas::new(hwnd, &theme) else { return };
        let menu = Menu { hwnd, canvas, look: Look::read(&theme), square: false, lines: Vec::new(), owner: HWND::default(), answer: 0, hot: None, born: 0, gone: 0, wide: 200., up: false, clear: None };
        THE.with(|s| *s.borrow_mut() = Some(menu));
    }
}

/// A line that stays when it is chosen and shows in itself what happens.
pub fn stay(id: usize, sign: u16, words: &str) -> Line {
    Line { stay: true, ..line(id, sign, words) }
}

/// Changes a line of the open menu: its sign, its words, and whether it still turns.
pub fn change(id: usize, sign: u16, words: &str, spin: bool) {
    with(|m| {
        if let Some(l) = m.lines.iter_mut().find(|l| l.id == id) {
            (l.sign, l.words, l.spin) = (sign, crate::words::said(words).into_owned(), spin);
            if spin {
                crate::beat::on(m.hwnd, 1);
            }
            m.redraw();
        }
    });
}

/// Whether a menu is up: what it belongs to stays as long.
pub fn up() -> bool {
    with(|m| m.visible() && m.gone == 0) == Some(true)
}

/// Shows the menu at the mouse. The chosen line's number comes to `owner` as `answer`.
pub fn show(owner: HWND, answer: u32, lines: Vec<Line>, up: bool) {
    with(|m| m.show(owner, answer, lines, up, None));
}

/// The next one stands here instead of at the mouse.
pub fn at(x: i32, y: i32) {
    AT.set(Some((x, y)));
}

/// The same for a dock: the menu stands beyond the dock's edge, so neither hides anything of the other.
pub fn show_clear(owner: HWND, answer: u32, lines: Vec<Line>, clear: Clear) {
    with(|m| m.show(owner, answer, lines, matches!(clear, Clear::Above(_)), Some(clear)));
}

/// Takes the menu away: something else is used.
pub fn hide() {
    with(|m| m.hide());
}
