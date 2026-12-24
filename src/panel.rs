//! What opens when the mouse rests on the pill: the song with its cover and keys, the timer, and the day.
//! The bar says what to show and where; a press here goes back to the bar as a message.
use crate::base::*;
use crate::lists;
use crate::look::*;
use crate::media::Song;
use crate::settings::Settings;
use std::cell::RefCell;
use windows::Win32::Foundation::*;
use windows::Win32::Globalization::*;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

pub const CLASS: PCWSTR = w!("DocktPanel");
const WM_SHOW: u32 = WM_APP + 40;
const WM_HIDE: u32 = WM_APP + 41;

/// What the bar hands over.
pub struct About {
    pub song: Option<Song>,
    /// None: the cover did not change.
    pub cover: Option<Picture>,
    /// When the timer rings, in `ticks`.
    pub timer: Option<u64>,
    /// The pill on the screen, in pixels: left, top, right, bottom.
    pub pill: [i32; 4],
    pub top: bool,
    /// The sign of the program the song comes from, and the site it plays on in a browser.
    pub source: Option<Picture>,
    pub site: String,
}

/// What a press asks of the bar, as the first number of `bar::WM_PANEL`.
pub const PREVIOUS: usize = 1;
pub const PLAY: usize = 2;
pub const NEXT: usize = 3;
pub const STOP: usize = 9;
/// One of the lists changed.
pub const CHANGED: usize = 10;
/// From these on, the lines of the lists: done with a thing to do, open a file of the shelf, take it off the shelf.
const DONE: usize = 1000;
const OPEN: usize = 2000;
const OFF: usize = 3000;
/// No more lines than this of each list are shown.
const LINES: usize = 6;
const LINE: f32 = 30.;
/// Above this: a timer of so many minutes more than it.
pub const MINUTES: usize = 100;

const WIDTH: f32 = 340.;
const PAD: f32 = 14.;

struct Panel {
    hwnd: HWND,
    canvas: Canvas,
    look: Look,
    square: bool,
    about: About,
    cover: Picture,
    bitmap: Option<ID2D1Bitmap>,
    zones: Vec<(Rect, usize)>,
    hot: Option<usize>,
    todo: Vec<String>,
    shelf: Vec<String>,
    had_words: bool,
    badge: Option<ID2D1Bitmap>,
    /// When it began to grow out of the pill and, if it is drawing back, since when. In `ticks`.
    born: u64,
    gone: u64,
    /// The pill in the window: left, top, right, bottom.
    from: [f32; 4],
}

thread_local! {
    static THE: RefCell<Option<Panel>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Panel) -> R) -> Option<R> {
    THE.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(f)))
}

fn day() -> String {
    let mut date = [0u16; 96];
    unsafe { GetDateFormatEx(None, DATE_LONGDATE, None, None, Some(&mut date), None) };
    text(&date)
}

impl Panel {
    fn height(&self) -> f32 {
        let list = |n: usize| if n == 0 { 0. } else { 26. + n.min(LINES) as f32 * LINE + 8. };
        PAD + if self.about.song.is_some() { 84. + if self.words().is_some() { 30. } else { 0. } } else { 0. } + 44. + list(self.todo.len()) + list(self.shelf.len()) + 30. + 4.
    }

    /// One of the two lists: a heading, then a line each with something to press at its start.
    fn list(&mut self, y: &mut f32, heading: &str, lines: &[String], shelf: bool) {
        if lines.is_empty() {
            return;
        }
        let look = self.look;
        self.canvas.fill(rect(PAD, *y - 7., WIDTH - PAD, *y - 6.), look.line, 0.);
        let more = if lines.len() > LINES { crate::words::with("{}  ·  {} more", &[&crate::words::said(heading), &(lines.len() - LINES).to_string()]) } else { heading.to_string() };
        self.canvas.text(&more, rect(PAD, *y - 2., WIDTH - PAD, *y + 20.), Font::Small, look.dim);
        *y += 26.;
        let round = if self.square { 0. } else { 7. };
        for (i, line) in lines.iter().take(LINES).enumerate() {
            let row = rect(PAD - 4., *y, WIDTH - PAD + 4., *y + LINE - 2.);
            let (main, side) = if shelf { (OPEN + i, OFF + i) } else { (DONE + i, DONE + i) };
            if self.hot == Some(main) || self.hot == Some(side) {
                self.canvas.fill(row, look.hover, round);
            }
            let mark = rect(row.l + 2., row.t, row.l + 30., row.b);
            if shelf {
                self.canvas.icon(0xE8A5, mark, 15., look.accent);
                let off = rect(row.r - 30., row.t, row.r, row.b);
                self.canvas.icon(0xE711, off, 11., if self.hot == Some(side) { look.text } else { look.dim });
                self.zones.push((off, side));
            } else {
                self.canvas.icon(if self.hot == Some(main) { 0xE73A } else { 0xE739 }, mark, 15., look.accent);
            }
            let words = if shelf { leaf(line) } else { line.as_str() };
            self.canvas.text(words, rect(mark.r + 4., row.t, row.r - if shelf { 32. } else { 6. }, row.b), Font::Body, look.text);
            self.zones.push((row, main));
            *y += LINE;
        }
        *y += 8.;
    }

    /// Does what a line of a list was pressed for. True: the lists changed.
    fn press(&mut self, id: usize) -> bool {
        match id {
            DONE..OPEN => lists::remove(lists::TODO, id - DONE),
            OPEN..OFF => {
                if let Some(file) = self.shelf.get(id - OPEN) {
                    open(file, "");
                }
                return false;
            }
            _ => lists::remove(lists::SHELF, id - OFF),
        }
        true
    }

    /// The line of the song that is sung now, when its words are known.
    fn words(&self) -> Option<String> {
        self.about.song.as_ref()?;
        crate::lyrics::line(crate::media::place())
    }

    fn show(&mut self) {
        self.had_words = self.words().is_some();
        self.todo = lists::read(lists::TODO);
        self.shelf = lists::read(lists::SHELF);
        let theme = Settings::load().theme();
        self.look = Look::read(&theme);
        self.square = theme.style == Style::Kashkool;
        _ = self.canvas.set_fonts(&theme);
        unsafe {
            let scale = self.canvas.scale();
            let (w, h) = ((WIDTH * scale) as i32, (self.height() * scale) as i32);
            let [l, t, r, b] = self.about.pill;
            let gap = (8. * scale) as i32;
            let x = ((l + r - w) / 2).clamp(0, (GetSystemMetrics(SM_CXSCREEN) - w).max(0));
            _ = gap;
            // It lies over the pill and reaches down from it (or up, at the bottom of the screen), as if the pill grew.
            let y = if self.about.top { t } else { b - h };
            self.from = [(l - x) as f32 / scale, (t - y) as f32 / scale, (r - x) as f32 / scale, (b - y) as f32 / scale];
            if !IsWindowVisible(self.hwnd).as_bool() || self.gone > 0 {
                (self.born, self.gone) = (ticks(), 0);
                SetTimer(Some(self.hwnd), 2, 15, None);
            }
            _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            self.canvas.resize();
            _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    /// How far it has grown out of the pill: 0 the pill itself, 1 all of it. It runs a little past and settles.
    fn grown(&self) -> f32 {
        if self.gone > 0 {
            return 1. - crate::peek::ease((ticks() - self.gone) as f32 / 220.);
        }
        let part = ((ticks() - self.born) as f32 / 380.).clamp(0., 1.);
        let left = part - 1.;
        1. + 2.2 * left * left * left + 1.2 * left * left
    }

    fn button(&mut self, r: Rect, id: usize, sign: u16, words: &str) {
        let look = self.look;
        let round = if self.square { 0. } else { 7. };
        self.canvas.fill(r, if self.hot == Some(id) { look.selected } else { look.hover }, round);
        if sign != 0 {
            self.canvas.icon(sign, r, 15., look.text);
        } else {
            self.canvas.text_in(words, r, Font::Small, look.text, Align::Center, false);
        }
        self.zones.push((r, id));
    }

    fn paint(&mut self) {
        if !self.canvas.begin(rgb(0, 0.)) {
            return;
        }
        if self.canvas.lost.replace(false) {
            self.bitmap = None;
        }
        self.zones.clear();
        self.canvas.mirror(crate::words::arabic(), WIDTH);
        let look = self.look;
        let grown = self.grown();
        let full = rect(0., 0., WIDTH, self.height());
        let pill = self.canvas.flip(rect(self.from[0], self.from[1], self.from[2], self.from[3]));
        let between = |a: f32, b: f32| a + (b - a) * grown;
        let whole = rect(between(pill.l, full.l), between(pill.t, full.t), between(pill.r, full.r), between(pill.b, full.b));
        let round = if self.square { 0. } else { between(pill.h() / 2., 20.) };
        self.canvas.fill(whole, alpha(look.card, 1.), round);
        self.canvas.stroke(whole, if self.square { look.text } else { look.line }, round, if self.square { 1.5 } else { 1. });
        // What is in it comes into sight as the room for it opens.
        self.canvas.push(whole);
        self.canvas.veil(((grown - 0.3) / 0.7).clamp(0., 1.));
        let mut y = PAD;
        if let Some(song) = self.about.song.clone() {
            let side = 72.;
            let spot = rect(PAD, y, PAD + side, y + side);
            if self.bitmap.is_none() && !self.cover.pixels.is_empty() {
                self.bitmap = self.canvas.bitmap(&self.cover);
            }
            match &self.bitmap {
                Some(cover) => {
                    let (w, h) = (self.cover.width as f32, self.cover.height as f32);
                    let (cw, ch) = if w >= h { (side, side * h / w) } else { (side * w / h, side) };
                    let (cx, cy) = ((spot.l + spot.r) / 2., (spot.t + spot.b) / 2.);
                    self.canvas.image(cover, rect(cx - cw / 2., cy - ch / 2., cx + cw / 2., cy + ch / 2.), 1.);
                }
                None => {
                    self.canvas.fill(spot, look.hover, if self.square { 0. } else { 8. });
                    self.canvas.icon(0xE8D6, spot, 24., look.dim);
                }
            }
            let x = spot.r + 14.;
            // The sign of the program that plays, and in a browser the site.
            if self.badge.is_none() && let Some(source) = &self.about.source {
                self.badge = self.canvas.bitmap(source);
            }
            let mut end = WIDTH - PAD;
            if let Some(badge) = &self.badge {
                self.canvas.image(badge, rect(end - 20., y, end, y + 20.), 1.);
                end -= 26.;
            }
            self.canvas.text(&song.title, rect(x, y - 2., end, y + 20.), Font::Strong, look.text);
            let by = if self.about.site.is_empty() || song.artist.is_empty() { format!("{}{}", song.artist, self.about.site) } else { format!("{}  ·  {}", song.artist, self.about.site) };
            self.canvas.text(&by, rect(x, y + 19., WIDTH - PAD, y + 38.), Font::Small, look.dim);
            // How far the song is.
            let length = crate::media::length();
            if length > 0 {
                let part = (crate::media::place() as f32 / length as f32).clamp(0., 1.);
                let line = rect(PAD, y + 79., WIDTH - PAD, y + 82.);
                self.canvas.fill(line, look.line, 1.5);
                self.canvas.fill(rect(line.l, line.t, line.l + line.w() * part, line.b), look.accent, 1.5);
            }
            for (i, (id, sign)) in [(PREVIOUS, 0xE892u16), (PLAY, if song.playing { 0xE769 } else { 0xE768 }), (NEXT, 0xE893)].into_iter().enumerate() {
                self.button(rect(x + i as f32 * 48., y + 42., x + i as f32 * 48. + 42., y + 72.), id, sign, "");
            }
            y += 84.;
            if let Some(words) = self.words() {
                self.canvas.text_in(if words.is_empty() { "♪" } else { &words }, rect(PAD, y - 6., WIDTH - PAD, y + 20.), Font::Body, look.accent, Align::Center, false);
                y += 30.;
            }
        }
        // The timer: what is left of it, or a few lengths to start one.
        if let Some(end) = self.about.timer {
            let left = end.saturating_sub(ticks()).div_ceil(1000);
            self.canvas.circle(dot(PAD + 6., y + 16.), 4., look.warn);
            self.canvas.text("Timer", rect(PAD + 18., y, 120., y + 32.), Font::Body, look.dim);
            self.canvas.text(&format!("{:02}:{:02}", left / 60, left % 60), rect(120., y, 220., y + 32.), Font::Title, look.text);
            self.button(rect(WIDTH - PAD - 72., y + 1., WIDTH - PAD, y + 31.), STOP, 0, "Stop");
        } else {
            let each = (WIDTH - 2. * PAD - 3. * 8.) / 4.;
            for (i, minutes) in [5usize, 10, 25, 60].into_iter().enumerate() {
                let l = PAD + i as f32 * (each + 8.);
                self.button(rect(l, y + 1., l + each, y + 31.), MINUTES + minutes, 0, &crate::words::with("{} min", &[&minutes.to_string()]));
            }
        }
        y += 44.;
        let (todo, shelf) = (self.todo.clone(), self.shelf.clone());
        self.list(&mut y, "To do", &todo, false);
        self.list(&mut y, "Shelf", &shelf, true);
        self.canvas.fill(rect(PAD, y - 7., WIDTH - PAD, y - 6.), look.line, 0.);
        self.canvas.text(&day(), rect(PAD, y - 2., WIDTH - PAD, y + 24.), Font::Small, look.dim);
        self.canvas.pop();
        self.canvas.end();
    }

    fn at(&self, l: LPARAM) -> Option<usize> {
        let scale = self.canvas.scale();
        let p = dot(self.canvas.flip_x((l.0 & 0xFFFF) as i16 as f32 / scale), (l.0 >> 16 & 0xFFFF) as i16 as f32 / scale);
        self.zones.iter().find(|z| z.0.has(p)).map(|z| z.1)
    }
}

unsafe extern "system" fn handle(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_PAINT => {
                with(|p| p.paint());
                _ = ValidateRect(Some(hwnd), None);
            }
            WM_SHOW => {
                let about = take::<About>(l);
                with(|p| {
                    let mut about = *about;
                    if let Some(cover) = about.cover.take() {
                        p.cover = cover;
                        p.bitmap = None;
                    }
                    p.badge = None;
                    p.about = about;
                    p.show();
                });
                SetTimer(Some(hwnd), 1, 250, None);
            }
            WM_HIDE => {
                // It draws back into the pill, and is gone when it is there.
                _ = KillTimer(Some(hwnd), 1);
                with(|p| {
                    if p.gone == 0 && IsWindowVisible(hwnd).as_bool() {
                        p.gone = ticks();
                        SetTimer(Some(hwnd), 2, 15, None);
                    }
                });
            }
            WM_TIMER if w.0 == 2 => {
                with(|p| {
                    if p.gone > 0 && ticks() - p.gone >= 220 {
                        p.gone = 0;
                        _ = KillTimer(Some(hwnd), 2);
                        _ = ShowWindow(hwnd, SW_HIDE);
                    } else if p.gone == 0 && ticks() - p.born > 400 {
                        _ = KillTimer(Some(hwnd), 2);
                    }
                    _ = InvalidateRect(Some(hwnd), None, false);
                });
            }
            WM_TIMER => {
                // The seconds of the timer, and the words of the song as they come.
                with(|p| {
                    let words = p.words();
                    if words.is_some() != p.had_words {
                        p.had_words = words.is_some();
                        p.show(); // another height
                    } else if p.about.timer.is_some() || words.is_some() {
                        _ = InvalidateRect(Some(hwnd), None, false);
                    }
                });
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
            WM_LBUTTONUP => {
                if let Some(Some(mut id)) = with(|p| p.at(l)) {
                    if id >= DONE {
                        // The lists are this window's own business; the bar only hears that they changed.
                        if with(|p| p.press(id)) != Some(true) {
                            return LRESULT(0);
                        }
                        id = CHANGED;
                    }
                    if let Ok(bar) = FindWindowW(crate::bar::CLASS, None) {
                        _ = PostMessageW(Some(bar), crate::bar::WM_PANEL, WPARAM(id), LPARAM(0));
                    }
                }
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
        let theme = Settings::load().theme();
        let Ok(canvas) = Canvas::new(hwnd, &theme) else { return Win(0) };
        let panel = Panel { hwnd, canvas, look: Look::read(&theme), square: false, about: About { song: None, cover: None, timer: None, pill: [0; 4], top: false, source: None, site: String::new() }, cover: Picture::default(), bitmap: None, zones: Vec::new(), hot: None, todo: Vec::new(), shelf: Vec::new(), had_words: false, badge: None, born: 0, gone: 0, from: [0.; 4] };
        THE.with(|s| *s.borrow_mut() = Some(panel));
        Win::of(hwnd)
    }
}

pub fn show(panel: Win, about: About) {
    panel.send(WM_SHOW, 0, about);
}

pub fn hide(panel: Win) {
    panel.tell(WM_HIDE, 0);
}
