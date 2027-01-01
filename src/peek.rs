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
const WM_FOLLOW: u32 = WM_APP + 52;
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

/// How large the cards are beside their usual size, and how many stand beside and below each other in this room.
fn grid(wide: f32, deep: f32, count: usize) -> (f32, usize, usize) {
    let mut last = (1., 1, 1);
    for part in [1., 0.85, 0.7, 0.6] {
        let columns = (((wide - 2. * PAD + GAP) / (CARD * part + GAP)) as usize).max(1);
        let rows = (((deep - 2. * PAD + GAP) / (NAME + SHOT * part + GAP)) as usize).max(1);
        if columns * rows >= count {
            let rows = count.div_ceil(columns);
            return (part, count.div_ceil(rows), rows);
        }
        last = (part, columns, rows);
    }
    last
}

/// What tells the names apart: the program's name at the end of all of them, and a long beginning they share, go.
fn apart(mut titles: Vec<String>) -> Vec<String> {
    if titles.len() < 2 {
        return titles;
    }
    for sign in [" - ", " \u{2013} ", " \u{2014} "] {
        if let Some(end) = titles[0].rfind(sign).filter(|at| *at > 0).map(|at| titles[0][at..].to_string())
            && titles.iter().all(|t| t.len() > end.len() && t.ends_with(&end))
        {
            titles.iter_mut().for_each(|t| t.truncate(t.len() - end.len()));
            break;
        }
    }
    let first = titles[0].clone();
    let same = titles.iter().map(|t| t.char_indices().zip(first.chars()).take_while(|(a, b)| a.1 == *b).last().map_or(0, |(a, _)| a.0 + a.1.len_utf8())).min().unwrap_or(0);
    // Cut before a word, never within one, and only where the names are long.
    let cut = first[..same].rfind([' ', '\\', '/']).map_or(0, |at| at + 1);
    if first[..cut].chars().count() > 18 && titles.iter().all(|t| t.len() > cut) {
        titles.iter_mut().for_each(|t| *t = format!("\u{2026}{}", &t[cut..]));
    }
    titles
}

#[test]
fn many_windows_find_room() {
    assert_eq!(grid(1920., 900., 3), (1., 3, 1));
    let (part, columns, rows) = grid(1920., 900., 14);
    assert!(part == 1. && columns * rows >= 14 && rows == 2);
    let (_, columns, rows) = grid(1000., 500., 90);
    assert!(columns * rows < 90 && columns > 4 && rows > 2);
    let named = |all: &[&str]| apart(all.iter().map(|t| t.to_string()).collect());
    assert_eq!(named(&["a.txt - Notepad", "b.txt - Notepad"]), ["a.txt", "b.txt"]);
    assert_eq!(named(&["Untitled - Notepad", "Untitled - Notepad"]), ["Untitled", "Untitled"]);
    assert_eq!(named(&["A very long name of a project, part one", "A very long name of a project, part two"]), ["\u{2026}one", "\u{2026}two"]);
    assert_eq!(named(&["\u{0633}\u{0644}", "x"]), ["\u{0633}\u{0644}", "x"]);
}

struct Peek {
    hwnd: HWND,
    canvas: Canvas,
    look: Look,
    square: bool,
    about: About,
    titles: Vec<String>,
    /// All windows of the program: where there is no room for every picture, the last card leads to the rest.
    all: Vec<isize>,
    more: usize,
    /// A window that was told to close, and since when.
    closing: Option<(isize, u64)>,
    thumbs: Vec<isize>,
    /// Each card, and the cross in it.
    zones: Vec<(Rect, Rect)>,
    hot: Option<(usize, bool)>,
    /// The picture, or its cross, the mouse went down on: let go on something else, nothing was meant.
    down: Option<(usize, bool)>,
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
        self.canvas.fit(crate::ways::get(crate::ways::PEEK_SIZE) as f32 / 100.);
        let [l, t, r, b] = self.about.slot;
        self.canvas.settle((l + r) / 2, (t + b) / 2);
        unsafe {
            let scale = self.canvas.scale();
            let [l, t, r, b] = self.about.slot;
            let on = monitor_at((l + r) / 2, (t + b) / 2);
            let screen = on.right - on.left - if self.about.side == Side::Bottom { 0 } else { 2 * (r - l) };
            // The notch at the top stays free.
            let deep = match self.about.side {
                Side::Bottom if self.about.top => on.bottom - b,
                Side::Bottom => t - on.top,
                _ => on.bottom - on.top,
            } as f32 / scale - 68.;
            let count = self.all.len().max(1);
            let (part, columns, rows) = grid(screen as f32 / scale, deep, count);
            let (card_w, shot) = (CARD * part, SHOT * part);
            let room = columns * rows;
            self.more = if count > room { count - (room - 1).max(1) } else { 0 };
            self.about.windows = self.all.iter().copied().take(if self.more > 0 { count - self.more } else { count }).collect();
            self.titles = self.named();
            let (w, h) = (2. * PAD + columns as f32 * (card_w + GAP) - GAP, 2. * PAD + rows as f32 * (NAME + shot + GAP) - GAP);
            let (pw, ph) = ((w * scale) as i32, (h * scale) as i32);
            let gap = (10. * scale) as i32;
            let (x, y) = match self.about.side {
                Side::Bottom => (((l + r - pw) / 2).between(on.left, (on.right - pw).max(on.left)), if self.about.top { b + gap } else { t - gap - ph }),
                side => (if side == Side::Left { r + gap } else { l - gap - pw }, ((t + b - ph) / 2).between(on.top + gap, (on.bottom - ph - gap).max(on.top + gap))),
            };
            self.rest = (x, y);
            // Laid out anew while they are up, the pictures are there at once.
            let stood = IsWindowVisible(self.hwnd).as_bool();
            if !stood {
                self.born = ticks();
            }
            let seen = if stood { (self.risen() * 255.) as u8 } else { 0 };
            self.hot = None;
            _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), x, y + self.shift(), pw, ph, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            self.canvas.resize();
            self.zones.clear();
            for n in 0..self.about.windows.len() + (self.more > 0) as usize {
                let (l, t) = (PAD + (n % columns) as f32 * (card_w + GAP), PAD + (n / columns) as f32 * (NAME + shot + GAP));
                let card = rect(l, t, l + card_w, t + NAME + shot);
                self.zones.push((card, rect(card.r - 28., card.t + 2., card.r - 2., card.t + NAME - 2.)));
                self.canvas.mirror(crate::words::arabic(), w);
                if let Some(&window) = self.about.windows.get(n) {
                    self.thumbs.push(filling(self.hwnd, window, self.canvas.flip(rect(l, t + NAME, l + card_w, t + NAME + shot)), scale, seen));
                }
            }
            crate::beat::on(self.hwnd, 1);
            SetTimer(Some(self.hwnd), GONE, 200, None);
            _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    fn named(&self) -> Vec<String> {
        apart(self.about.windows.iter().map(|&w| tasks::title_of(HWND(w as *mut _))).collect())
    }

    /// The program has opened a window, or closed one: the pictures are laid out anew, each in the order it had.
    fn follow(&mut self, programs: &[Vec<isize>]) {
        if !unsafe { IsWindowVisible(self.hwnd).as_bool() } {
            return;
        }
        let Some(now) = programs.iter().find(|p| p.iter().any(|w| self.all.contains(w))) else { return };
        let new: Vec<isize> = now.iter().copied().filter(|w| !self.all.contains(w)).collect();
        if !new.is_empty() {
            self.all.extend(new);
            self.show();
        }
    }

    /// A window that was closed meanwhile takes its picture with it, and the last one everything.
    fn look_after(&mut self) {
        let before = self.all.len();
        self.all.retain(|&w| unsafe { IsWindow(Some(HWND(w as *mut _))).as_bool() && IsWindowVisible(HWND(w as *mut _)).as_bool() });
        // Told to close and still there: it asks something first, and the pictures would lie over the question.
        let asks = self.closing.is_some_and(|c| self.all.contains(&c.0) && ticks() - c.1 > 700);
        if self.all.is_empty() || asks {
            self.hide();
        } else if self.all.len() < before {
            self.closing = None;
            self.show();
        } else if let titles = self.named()
            && titles != self.titles
        {
            self.titles = titles;
            unsafe { _ = InvalidateRect(Some(self.hwnd), None, false) }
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
            if n >= self.about.windows.len() {
                self.canvas.text_in(&format!("+{}", self.more), *card, Font::Title, alpha(look.text, risen), Align::Center, false);
                continue;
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
                    p.all = p.about.windows.clone();
                    p.closing = None;
                    p.show();
                });
            }
            WM_FOLLOW => {
                let programs = take::<Vec<Vec<isize>>>(l);
                with(|p| p.follow(&programs));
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
                        leaves(hwnd);
                        _ = InvalidateRect(Some(hwnd), None, false);
                    }
                });
            }
            WM_MOUSELEAVE => {
                with(|p| {
                    if p.hot.take().is_some() {
                        _ = InvalidateRect(Some(hwnd), None, false);
                    }
                });
            }
            WM_LBUTTONDOWN | WM_MBUTTONDOWN => _ = with(|p| p.down = p.at(l)),
            WM_LBUTTONUP | WM_MBUTTONUP => {
                with(|p| {
                    let down = p.down.take();
                    let Some((n, on_cross)) = p.at(l).filter(|on| down == Some(*on)) else { return };
                    let Some(&window) = p.about.windows.get(n) else {
                        // The card at the end: the windows that found no room come first now.
                        let shown = p.about.windows.len().min(p.all.len());
                        p.all.rotate_left(shown);
                        return p.show();
                    };
                    if on_cross || message == WM_MBUTTONUP {
                        tasks::close(window);
                        if p.all.len() > 1 {
                            // The others stay.
                            p.closing = Some((window, ticks()));
                            return;
                        }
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
        let peek = Peek { hwnd, canvas, look: Look::read(&theme), square: false, about: About { windows: Vec::new(), slot: [0; 4], top: false, side: Side::Bottom }, titles: Vec::new(), all: Vec::new(), more: 0, closing: None, thumbs: Vec::new(), zones: Vec::new(), hot: None, down: None, born: 0, rest: (0, 0) };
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

/// The windows of each program, whenever they have changed.
pub fn follow(peek: Win, programs: Vec<Vec<isize>>) {
    peek.send(WM_FOLLOW, 0, programs);
}

pub fn hide(peek: Win) {
    peek.tell(WM_HIDE, 0);
}
