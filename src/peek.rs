//! Live pictures of a program's windows, shown when the mouse rests on it in the bar. A press brings that window
//! forward, the cross closes it. Windows itself draws the pictures, so nothing is copied or kept.
use crate::base::*;
use crate::dock::Side;
use crate::look::*;
use crate::settings::Settings;
use crate::tasks;
use std::cell::RefCell;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

pub const CLASS: PCWSTR = w!("DocktPeek");
const WM_SHOW: u32 = WM_APP + 50;
const WM_HIDE: u32 = WM_APP + 51;
/// The timer that looks whether the windows in the pictures are still there.
const GONE: usize = 9;

const CARD: f32 = 216.;
const SHOT: f32 = 128.;
const NAME: f32 = 30.;
const PAD: f32 = 12.;
const GAP: f32 = 8.;
/// How long the cards take to come up, in thousandths of a second.
const RISE: u64 = crate::rules::GROW as u64;

/// The screen this place is on, whole.
pub fn monitor_at(x: i32, y: i32) -> RECT {
    let mut about = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe { _ = GetMonitorInfoW(MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST), &mut about) };
    about.rcMonitor
}

/// What the bar hands over.
pub struct About {
    pub windows: Vec<isize>,
    /// The program's place on the bar, in pixels of the screen: left, top, right, bottom.
    pub slot: [i32; 4],
    pub top: bool,
    /// The edge of the screen its dock stands at: the pictures come beside one that stands upright.
    pub side: Side,
}

/// A live picture of `source` inside `room` of the window `on`, as large as fits and never larger than the window
/// itself. 0: Windows has no picture of it.
pub fn picture(on: HWND, source: isize, room: Rect, scale: f32, opacity: u8) -> isize {
    picture_of(on, source, room, scale, opacity, false)
}

/// The same, filling the room: what of the window does not have the room's shape is cut away evenly on both
/// sides, up to two fifths of it. A window of a very different shape keeps the rest and leaves room free.
pub fn filling(on: HWND, source: isize, room: Rect, scale: f32, opacity: u8) -> isize {
    picture_of(on, source, room, scale, opacity, true)
}

fn picture_of(on: HWND, source: isize, room: Rect, scale: f32, opacity: u8, fill: bool) -> isize {
    unsafe {
        let Ok(thumb) = DwmRegisterThumbnail(on, HWND(source as *mut _)) else { return 0 };
        let size = DwmQueryThumbnailSourceSize(thumb).unwrap_or_default();
        // A window that was put down before Windows ever drew it has only its small strip.
        if size.cx < 120 || size.cy < 60 {
            _ = DwmUnregisterThumbnail(thumb);
            return 0;
        }
        let (sw, sh) = (size.cx as f32, size.cy as f32);
        // What of the window is shown, in its own pixels.
        let (mut cw, mut ch) = (sw, sh);
        if fill {
            let shape = room.w() / room.h().max(1.);
            if sw / sh > shape {
                cw = (sh * shape).max(sw * 0.6);
            } else {
                ch = (sw / shape).max(sh * 0.6);
            }
        }
        let part = (room.w() / cw).min(room.h() / ch).min(1. / scale);
        let (tw, th) = (cw * part, ch * part);
        let (cx, cy) = ((room.l + room.r) / 2., (room.t + room.b) / 2.);
        // The points are counted from the corner of the whole window, its unseen edges with it.
        let unseen = if IsIconic(HWND(source as *mut _)).as_bool() { [0.; 4] } else { crate::glide::seen(source as isize).1 };
        let (sl, st) = (((sw - cw) / 2. - unseen[0]) as i32, ((sh - ch) / 2. - unseen[1]) as i32);
        let about = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY | DWM_TNP_SOURCECLIENTAREAONLY | if fill { DWM_TNP_RECTSOURCE } else { 0 },
            rcDestination: RECT { left: ((cx - tw / 2.) * scale) as i32, top: ((cy - th / 2.) * scale) as i32, right: ((cx + tw / 2.) * scale) as i32, bottom: ((cy + th / 2.) * scale) as i32 },
            rcSource: RECT { left: sl, top: st, right: sl + cw as i32, bottom: st + ch as i32 },
            opacity,
            fVisible: true.into(),
            fSourceClientAreaOnly: false.into(),
        };
        _ = DwmUpdateThumbnailProperties(thumb, &about);
        thumb
    }
}

/// Slow at the end, as things that come to rest are.
pub fn ease(part: f32) -> f32 {
    let left = 1. - part.clamp(0., 1.);
    1. - left * left * left
}

struct Peek {
    hwnd: HWND,
    canvas: Canvas,
    look: Look,
    square: bool,
    about: About,
    titles: Vec<String>,
    thumbs: Vec<isize>,
    /// Each card, and the cross in it.
    zones: Vec<(Rect, Rect)>,
    hot: Option<(usize, bool)>,
    born: u64,
    /// Where the window comes to rest, in pixels.
    rest: (i32, i32),
}

thread_local! {
    static THE: RefCell<Option<Peek>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Peek) -> R) -> Option<R> {
    THE.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(f)))
}

impl Peek {
    fn drop_thumbs(&mut self) {
        for t in self.thumbs.drain(..) {
            if t != 0 {
                unsafe { _ = DwmUnregisterThumbnail(t) }
            }
        }
    }

    fn risen(&self) -> f32 {
        ease((ticks() - self.born) as f32 / RISE as f32)
    }

    fn show(&mut self) {
        self.drop_thumbs();
        let theme = Settings::load().theme_of(crate::settings::PANELS);
        self.look = Look::read(&theme);
        self.square = theme.square();
        _ = self.canvas.set_fonts(&theme);
        self.titles = self.about.windows.iter().map(|&w| tasks::title_of(HWND(w as *mut _))).collect();
        self.canvas.fit(crate::ways::get(crate::ways::PEEK_SIZE) as f32 / 100.);
        let [l, t, r, b] = self.about.slot;
        self.canvas.settle((l + r) / 2, (t + b) / 2);
        unsafe {
            let scale = self.canvas.scale();
            let [l, t, r, b] = self.about.slot;
            let on = monitor_at((l + r) / 2, (t + b) / 2);
            let screen = on.right - on.left - if self.about.side == Side::Bottom { 0 } else { 2 * (r - l) };
            let most = (((screen as f32 / scale - 2. * PAD + GAP) / (CARD + GAP)) as usize).max(1);
            self.about.windows.truncate(most);
            let count = self.about.windows.len().max(1) as f32;
            let (w, h) = (2. * PAD + count * (CARD + GAP) - GAP, 2. * PAD + NAME + SHOT);
            let (pw, ph) = ((w * scale) as i32, (h * scale) as i32);
            let gap = (10. * scale) as i32;
            let (x, y) = match self.about.side {
                Side::Bottom => (((l + r - pw) / 2).between(on.left, (on.right - pw).max(on.left)), if self.about.top { b + gap } else { t - gap - ph }),
                side => (if side == Side::Left { r + gap } else { l - gap - pw }, ((t + b - ph) / 2).between(on.top + gap, (on.bottom - ph - gap).max(on.top + gap))),
            };
            self.rest = (x, y);
            self.born = ticks();
            self.hot = None;
            _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), x, y + self.shift(), pw, ph, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            self.canvas.resize();
            self.zones.clear();
            for (n, &window) in self.about.windows.iter().enumerate() {
                let l = PAD + n as f32 * (CARD + GAP);
                let card = rect(l, PAD, l + CARD, PAD + NAME + SHOT);
                self.zones.push((card, rect(card.r - 28., card.t + 2., card.r - 2., card.t + NAME - 2.)));
                self.canvas.mirror(crate::words::arabic(), w);
                self.thumbs.push(filling(self.hwnd, window, self.canvas.flip(rect(l, PAD + NAME, l + CARD, PAD + NAME + SHOT)), scale, 0));
            }
            crate::beat::on(self.hwnd, 1);
            SetTimer(Some(self.hwnd), GONE, 200, None);
            _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    /// A window that was closed meanwhile takes its picture with it, and the last one everything.
    fn look_after(&mut self) {
        let before = self.about.windows.len();
        self.about.windows.retain(|&w| unsafe { IsWindow(Some(HWND(w as *mut _))).as_bool() && IsWindowVisible(HWND(w as *mut _)).as_bool() });
        if self.about.windows.is_empty() {
            self.hide();
        } else if self.about.windows.len() < before {
            self.show();
        }
    }

    /// How far from its place the window still is while it comes up, in pixels.
    fn shift(&self) -> i32 {
        let far = ((1. - self.risen()) * 12. * self.canvas.scale()) as i32;
        if self.about.side != Side::Bottom { 0 } else if self.about.top { -far } else { far }
    }

    /// One step of coming up. False: it has arrived.
    fn rise(&mut self) -> bool {
        let risen = self.risen();
        unsafe {
            _ = SetWindowPos(self.hwnd, None, self.rest.0, self.rest.1 + self.shift(), 0, 0, SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER);
            for &t in self.thumbs.iter().filter(|&&t| t != 0) {
                let about = DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_OPACITY, opacity: (risen * 255.) as u8, ..Default::default() };
                _ = DwmUpdateThumbnailProperties(t, &about);
            }
            _ = InvalidateRect(Some(self.hwnd), None, false);
        }
        risen < 1.
    }

    fn hide(&mut self) {
        self.drop_thumbs();
        unsafe {
            crate::beat::off(self.hwnd, 1);
            _ = KillTimer(Some(self.hwnd), GONE);
            _ = ShowWindow(self.hwnd, SW_HIDE);
        }
    }

    fn paint(&mut self) {
        self.canvas.carry(self.born, 0, if self.about.side != Side::Bottom { 2 } else { !self.about.top as usize }, RISE as f32);
        if !self.canvas.begin(rgb(0, 0.)) {
            return;
        }
        let risen = self.risen();
        let look = self.look;
        let mut client = RECT::default();
        unsafe { _ = GetClientRect(self.hwnd, &mut client) }
        let scale = self.canvas.scale();
        let whole = rect(0., 0., client.right as f32 / scale, client.bottom as f32 / scale);
        self.canvas.mirror(crate::words::arabic(), whole.r);
        self.canvas.touched(self.hot.and_then(|h| self.zones.get(h.0).map(|z| if h.1 { z.1 } else { z.0 })));
        let round = if self.square { 0. } else { crate::rules::PANEL - 4. };
        self.canvas.veil(risen);
        self.canvas.surface(whole, round, &look);
        for (n, (card, cross)) in self.zones.iter().enumerate() {
            let round = if self.square { 0. } else { crate::rules::CARD };
            let hot = self.hot.filter(|h| h.0 == n);
            if hot.is_some() {
                self.canvas.fill(*card, look.hover, round);
            }
            let title = self.titles.get(n).map_or("", String::as_str);
            self.canvas.text(title, rect(card.l + 4., card.t, cross.l - 4., card.t + NAME), Font::Small, alpha(if hot.is_some() { look.text } else { look.dim }, risen));
            if let Some((_, on_cross)) = hot {
                if on_cross {
                    self.canvas.fill(cross.inset(2., 3.), crate::look::on_white(look.danger), if self.square { 0. } else { crate::rules::CHIP });
                }
                self.canvas.icon(0xE711, *cross, 10., if on_cross { rgb(0xFFFFFF, 1.) } else { look.dim });
            }
            if self.thumbs.get(n).is_none_or(|&t| t == 0) {
                self.canvas.text_in("No preview available", rect(card.l + 8., card.t + NAME, card.r - 8., card.b - 6.), Font::Small, alpha(look.dim, risen), Align::Center, false);
            }
        }
        self.canvas.end();
    }

    fn at(&self, l: LPARAM) -> Option<(usize, bool)> {
        let scale = self.canvas.scale();
        let p = dot(self.canvas.flip_x((l.0 & 0xFFFF) as i16 as f32 / scale), (l.0 >> 16 & 0xFFFF) as i16 as f32 / scale);
        self.zones.iter().position(|z| z.0.has(p)).map(|n| (n, self.zones[n].1.has(p)))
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
                if with(|p| p.paint()).is_none() {
                    crate::look::later(hwnd);
                }
                _ = ValidateRect(Some(hwnd), None);
            }
            WM_SHOW => {
                let about = take::<About>(l);
                with(|p| {
                    p.about = *about;
                    p.show();
                });
            }
            WM_HIDE => _ = with(|p| p.hide()),
            WM_TIMER if w.0 == GONE => _ = with(|p| p.look_after()),
            WM_TIMER => {
                if with(|p| p.rise()) == Some(false) {
                    crate::beat::off(hwnd, 1);
                }
            }
            WM_MOUSEMOVE => {
                with(|p| {
                    let hot = p.at(l);
                    if hot != p.hot {
                        p.hot = hot;
                        _ = InvalidateRect(Some(hwnd), None, false);
                    }
                });
            }
            WM_LBUTTONUP | WM_MBUTTONUP => {
                with(|p| {
                    let Some((n, on_cross)) = p.at(l) else { return };
                    let Some(&window) = p.about.windows.get(n) else { return };
                    if on_cross || message == WM_MBUTTONUP {
                        tasks::close(window);
                    } else {
                        tasks::show(window);
                    }
                    p.hide();
                });
            }
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            _ => return DefWindowProcW(hwnd, message, w, l),
        }
        LRESULT(0)
    }
}

/// Makes the hidden window. On the thread that handles the messages.
pub fn start() -> Win {
    unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let class = WNDCLASSW { lpfnWndProc: Some(handle), hInstance: instance.into(), lpszClassName: CLASS, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() };
        RegisterClassW(&class);
        let style = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP;
        let Ok(hwnd) = CreateWindowExW(style, CLASS, &h(crate::NAME), WS_POPUP, 0, 0, 100, 100, None, None, Some(instance.into()), None) else { return Win(0) };
        let theme = Settings::load().theme_of(crate::settings::PANELS);
        let Ok(canvas) = Canvas::new(hwnd, &theme) else { return Win(0) };
        let peek = Peek { hwnd, canvas, look: Look::read(&theme), square: false, about: About { windows: Vec::new(), slot: [0; 4], top: false, side: Side::Bottom }, titles: Vec::new(), thumbs: Vec::new(), zones: Vec::new(), hot: None, born: 0, rest: (0, 0) };
        THE.with(|s| *s.borrow_mut() = Some(peek));
        Win::of(hwnd)
    }
}

pub fn show(peek: Win, about: About) {
    // While the windows are being switched nothing else pops up.
    if crate::switch::is_open() {
        return;
    }
    peek.send(WM_SHOW, 0, about);
}

pub fn hide(peek: Win) {
    peek.tell(WM_HIDE, 0);
}
