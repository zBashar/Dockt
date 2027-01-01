//! What opens when the mouse rests on the pill, one dashboard made of cards: a greeting with the day and the time,
//! the song with its cover and keys, the timer and what there is to do, the week, the newest notification, and the
//! two lists. Nothing is said twice: one thing to do stands in its tile only, the list comes from two on.
//! It grows out of the pill, its parts come one after another from the top, and it goes back the same way.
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
/// As if one of this window's own things were pressed: for the checks, which cannot know where the cards lie.
const WM_OWN: u32 = WM_APP + 42;

/// Another panel has taken this one's place.
const WM_HAND: u32 = WM_APP + 43;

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
    /// Only the shelf, as it opens under the notch.
    pub shelf: bool,
}

/// What a press asks of the bar, as the first number of `bar::WM_PANEL`.
pub const PREVIOUS: usize = 1;
pub const PLAY: usize = 2;
pub const NEXT: usize = 3;
pub const STOP: usize = 9;
/// One of the lists changed.
pub const CHANGED: usize = 10;
/// The panel lost the keyboard to another program.
pub const CLOSE: usize = 11;
/// From these on, the lines of the lists: done with a thing to do, open a file of the shelf, take it off the shelf.
const DONE: usize = 1000;
/// The line for a new task.
const FIELD: usize = 900;
const OPEN: usize = 2000;
/// All that is crossed out goes from the list.
const CROSSED: usize = OPEN - 1;
const OFF: usize = 3000;
/// No more lines than this of the shelf are shown, and no more than this of the things to do.
const LINES: usize = 6;
const FEW: usize = 3;
const LINE: f32 = 30.;
/// Above this: the timer, with one of the lengths the person keeps.
pub const MINUTES: usize = 100;
/// This window's own business, never told to the bar: open card 1 to 5 (timer, to do, calendar, notifications,
/// weather), back, the month before and after, clear the notifications, choose a city.
const CARD: usize = 500;
const BACK: usize = 510;
const EARLIER: usize = 511;
const LATER: usize = 512;
const CLEAR: usize = 513;
const CITY: usize = 514;
/// The towns to choose from in the card of the weather: this and the next ones.
const TOWN: usize = 520;

/// As wide as the other panels of the bar: they take each other's place.
const WIDTH: f32 = 380.;
const PAD: f32 = crate::rules::PAD;
/// How tall the parts are: the greeting, the song, the two tiles, the week.
const HEAD: f32 = 46.;
const SONG: f32 = 84.;
const WORDS: f32 = 26.;
const TILES: f32 = 68.;
const WEEK: f32 = 86.;
const NOTE: f32 = 62.;
/// How long it takes to be gone: what is on it fades first, then it draws back into the pill.
const GONE: u64 = (crate::rules::LEAVE * 1.35) as u64;

/// How tall the surface is right now, for the panel that begins in its place.
pub static TALL: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// Until when (in `ticks`) it waits for another panel to take its place, instead of folding up.
static KEEP: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

struct Panel {
    /// How far from its place it still is after it began where another panel stood, and how fast it comes.
    off: (f32, f32),
    speed: f32,
    stepped: u64,
    /// Since when what is on it arrives.
    fresh: u64,
    /// Since when another panel has its place: only what was on it is still there, and fades.
    ghost: u64,
    /// The towns are shown to choose from in the card of the weather.
    choosing: bool,
    hwnd: HWND,
    canvas: Canvas,
    look: Look,
    square: bool,
    about: About,
    cover: Picture,
    bitmap: Option<ID2D1Bitmap>,
    zones: Vec<(Rect, usize)>,
    hot: Option<usize>,
    /// What the mouse went down on. Let go on something else, nothing was meant.
    down: Option<usize>,
    todo: Vec<lists::Thing>,
    /// The line for a new task in the to-do card: what is typed, its field, where it lies.
    typed: String,
    line: crate::field::Field,
    line_at: Rect,
    shelf: Vec<String>,
    /// How many notifications wait in Windows, and the newest: whose it is and its first line.
    notes: usize,
    note: (String, String),
    had_words: bool,
    badge: Option<ID2D1Bitmap>,
    /// When it began to grow out of the pill and, if it is drawing back, since when. In `ticks`.
    born: u64,
    gone: u64,
    /// The pill in the window: left, top, right, bottom.
    from: [f32; 4],
    /// How tall the surface is right now: it follows the height the parts need, so nothing jumps when a song starts
    /// or a timer ends. And when it was last moved.
    tall: f32,
    tall_at: u64,
    /// The greeting, the month, and the seven days of this week: short name, day of the month, whether it is today.
    hello: &'static str,
    month: String,
    week: Vec<(String, u16, bool)>,
    /// The card that is open in place of the others: 0 none, else as `CARD` counts them. And how many months the
    /// open calendar is away from this one.
    open: usize,
    turn: i64,
}

thread_local! {
    static THE: RefCell<Option<Panel>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Panel) -> R) -> Option<R> {
    THE.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(f)))
}

fn day() -> String {
    let mut date = [0u16; 96];
    unsafe { GetDateFormatEx(crate::words::locale(), DATE_LONGDATE, None, None, Some(&mut date), None) };
    crate::words::dated(text(&date))
}

fn written(when: &SYSTEMTIME, shape: PCWSTR) -> String {
    let mut out = [0u16; 96];
    unsafe { GetDateFormatEx(crate::words::locale(), ENUM_DATE_FORMATS_FLAGS(0), Some(when), shape, Some(&mut out), None) };
    crate::words::dated(text(&out))
}

/// The number of a day, counted from one far back, and the day of such a number: to step over the ends of months.
pub fn day_number(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy
}
pub fn day_of(n: i64) -> (i64, i64, i64) {
    let era = n.div_euclid(146097);
    let doe = n - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    (yoe + era * 400 + (m <= 2) as i64, m, d)
}

/// The name of the day of the week, as short as it is written.
pub fn week_letter(y: i64, m: i64, d: i64) -> String {
    let when = SYSTEMTIME { wYear: y as u16, wMonth: m as u16, wDay: d as u16, ..Default::default() };
    let name = written(&when, w!("ddd"));
    // Arabic names of days are not cut to one letter: several begin alike.
    if crate::words::arabic() { name } else { name.chars().take(1).collect() }
}

/// The same look with everything on it only this much there: for a part that is still coming or already going.
fn faded(look: &Look, much: f32) -> Look {
    let mut f = *look;
    for c in [&mut f.text, &mut f.dim, &mut f.faint, &mut f.hover, &mut f.selected, &mut f.accent, &mut f.on_accent, &mut f.line, &mut f.warn] {
        c.a *= much;
    }
    f
}

impl Panel {
    /// The parts it has now, from the top, and how tall each is: 0 greeting, 1 song, 2 tiles, 3 week, 4 to do,
    /// 5 shelf, 6 notifications.
    fn parts(&self) -> Vec<(usize, f32)> {
        let list = |n: usize, most: usize| 2. * crate::rules::CARD_PAD + 20. + n.min(most) as f32 * LINE;
        if self.about.shelf {
            return vec![(5, list(self.shelf.len().max(1), LINES))];
        }
        let mut parts = vec![(0, HEAD)];
        if self.open > 0 {
            let p = 2. * crate::rules::CARD_PAD + 34.;
            parts.push((10 + self.open, p + match self.open {
                1 => 86.,
                2 => self.todo.len().clamp(1, 8) as f32 * LINE + 44.,
                3 => 22. + self.weeks() as f32 * 30. + 26.,
                4 => crate::notes::recent().len().clamp(1, 6) as f32 * 44.,
                _ => {
                    // While a city is being chosen the card is as tall as its rows of cities.
                    let towns = crate::weather::towns().len().min(12);
                    let choosing = (crate::settings::Settings::load().town.is_empty() || self.choosing) && towns > 0;
                    if choosing {
                        32. + towns.div_ceil(3) as f32 * 40.
                    } else if crate::bar::glance().is_some_and(|g| !g.weather.town.is_empty()) {
                        150.
                    } else {
                        76.
                    }
                }
            }));
            return parts;
        }
        if self.about.song.is_some() {
            parts.push((1, SONG + if self.words().is_some() { WORDS } else { 0. }));
        }
        parts.push((2, TILES));
        parts.push((3, WEEK));
        if self.notes > 0 {
            parts.push((6, NOTE));
        }
        parts.push((7, NOTE));
        // One thing to do is in its tile already.
        if self.todo.len() >= 2 {
            parts.push((4, list(self.todo.len(), FEW)));
        }
        if !self.shelf.is_empty() {
            parts.push((5, list(self.shelf.len(), LINES)));
        }
        parts
    }

    fn height(&self) -> f32 {
        let parts = self.parts();
        2. * PAD - 6. + parts.iter().map(|p| p.1).sum::<f32>() + (parts.len() - 1) as f32 * crate::rules::GAP
    }

    /// The ground of a card.
    fn card(&self, r: Rect, look: &Look) {
        if self.square {
            self.canvas.stroke(r, look.line, 0., 1.);
        } else {
            self.canvas.fill(r, look.plate(), crate::rules::CARD);
        }
    }

    /// One of the two lists as a card: a heading, then a line each with something to press at its start.
    fn list(&mut self, card: Rect, heading: &str, lines: &[String], shelf: bool, look: &Look) {
        let most = if shelf { LINES } else { FEW };
        self.card(card, look);
        let p = crate::rules::CARD_PAD;
        let more = if lines.len() > most { crate::words::with("{}  ·  {} more", &[&crate::words::said(heading), &(lines.len() - most).to_string()]) } else { heading.to_string() };
        self.canvas.text(&more, rect(card.l + p, card.t + p - 4., card.r - p, card.t + p + 16.), Font::Small, look.dim);
        let mut y = card.t + p + 20.;
        let round = if self.square { 0. } else { crate::rules::ROW };
        if lines.is_empty() {
            self.canvas.text("The shelf is empty", rect(card.l + p, y, card.r - p, y + LINE - 2.), Font::Body, look.text);
        }
        for (i, line) in lines.iter().take(most).enumerate() {
            let row = rect(card.l + p - 6., y, card.r - p + 6., y + LINE - 2.);
            let (main, side) = if shelf { (OPEN + i, OFF + i) } else { let id = DONE + self.todo.get(i).map_or(0, |t| t.line); (id, id) };
            if self.hot == Some(main) || self.hot == Some(side) {
                self.canvas.fill(row, look.hover, round);
            }
            let mark = rect(row.l + 2., row.t, row.l + 30., row.b);
            if shelf {
                self.canvas.icon(0xE8A5, mark, 15., look.accent_text);
                let off = rect(row.r - 30., row.t, row.r, row.b);
                self.canvas.icon(0xE711, off, 11., if self.hot == Some(side) { look.text } else { look.dim });
                self.zones.push((off, side));
            } else {
                let done = self.todo.get(i).is_some_and(|t| t.done);
                self.canvas.icon(if done || self.hot == Some(main) { 0xE73A } else { 0xE739 }, mark, 15., look.accent_text);
            }
            let words = if shelf { leaf(line) } else { line.as_str() };
            let done = !shelf && self.todo.get(i).is_some_and(|t| t.done);
            self.canvas.crossed(words, rect(mark.r + 4., row.t, row.r - if shelf { 32. } else { 6. }, row.b), Font::Body, look, done, if shelf { u64::MAX } else { lists::crossed(words) });
            self.zones.push((row, main));
            y += LINE;
        }
    }

    /// Does what a line of a list was pressed for. True: the lists changed.
    fn press(&mut self, id: usize) -> bool {
        match id {
            CROSSED => lists::clear_done(),
            DONE..OPEN => lists::cross(id - DONE),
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

    /// The greeting for this time of day, the month, and the week around today.
    fn today(&mut self) {
        let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        self.hello = match now.wHour {
            5..12 => "Good morning",
            12..18 => "Good afternoon",
            _ => "Good evening",
        };
        self.month = written(&now, w!("MMMM yyyy"));
        let first = day_number(now.wYear as i64, now.wMonth as i64, now.wDay as i64) - (now.wDayOfWeek as i64 - crate::system::week_begins()).rem_euclid(7);
        let today = day_number(now.wYear as i64, now.wMonth as i64, now.wDay as i64);
        self.week = (0..7)
            .map(|i| {
                let (y, m, d) = day_of(first + i);
                let when = SYSTEMTIME { wYear: y as u16, wMonth: m as u16, wDay: d as u16, ..Default::default() };
                (written(&when, w!("ddd")), d as u16, first + i == today)
            })
            .collect();
    }

    /// Looks at the notifications that wait. Only a copy of what is already read: nothing is asked of Windows here.
    fn noted(&mut self) {
        let notes = if crate::notes::ON.load(std::sync::atomic::Ordering::Relaxed) && crate::notes::allowed() { crate::notes::recent() } else { Vec::new() };
        self.notes = notes.len();
        self.note = notes.into_iter().next().map(|n| {
            let line = if n.title.is_empty() { n.body } else { n.title };
            (n.app, line.lines().next().unwrap_or_default().to_string())
        }).unwrap_or_default();
    }

    fn show(&mut self) {
        self.had_words = self.words().is_some();
        self.noted();
        self.todo = lists::things();
        self.shelf = lists::read(lists::SHELF);
        self.today();
        let theme = Settings::load().theme_of(crate::settings::NOTCH);
        self.look = Look::read(&theme);
        self.badge = None;
        self.square = theme.square();
        _ = self.canvas.set_fonts(&theme);
        self.canvas.settle(8, 8);
        unsafe {
            let scale = self.canvas.scale();
            let (w, h) = ((WIDTH * scale) as i32, (self.height() * scale) as i32);
            let [l, t, r, b] = self.about.pill;
            let x = ((l + r - w) / 2).between(0, (GetSystemMetrics(SM_CXSCREEN) - w).max(0));
            // It lies under the pill (or above it, at the bottom of the screen) and comes out of it: the pill itself
            // stays in sight on the bar.
            let gap = (crate::rules::GAP * scale) as i32;
            let y = if self.about.top { b + gap } else { t - gap - h };
            self.from = [(l - x) as f32 / scale, (t - y) as f32 / scale, (r - x) as f32 / scale, (b - y) as f32 / scale];
            let mut after = None;
            if !IsWindowVisible(self.hwnd).as_bool() || self.gone > 0 || self.ghost > 0 {
                (self.open, self.turn) = (0, 0);
                (self.born, self.gone, self.fresh, self.ghost) = (ticks(), 0, ticks(), 0);
                (self.tall, self.tall_at) = (self.height(), ticks());
                (self.off, self.speed) = ((0., 0.), 0.);
                // Another panel of the bar is open: this one begins in its place and glides to its own.
                after = crate::sheet::shown().filter(|_| !crate::rules::still());
                if let Some(other) = after {
                    let mut at = RECT::default();
                    _ = GetWindowRect(other, &mut at);
                    self.off = ((at.left - x) as f32, if self.about.top { at.top - y } else { at.bottom - (y + h) } as f32);
                    self.tall = f32::from_bits(crate::sheet::TALL.load(std::sync::atomic::Ordering::Relaxed));
                    (self.born, self.fresh, self.stepped) = (0, ticks() + (crate::sheet::FADES * 0.5) as u64, ticks());
                }
            }
            let h = if self.off.0 != 0. { h.max((self.tall * scale) as i32) } else { h };
            let y = if self.about.top { y } else { t - gap - h };
            crate::toast::aside(RECT { left: x, top: y, right: x + w, bottom: y + h });
            let (x, y) = (x + self.off.0.round() as i32, y + self.off.1.round() as i32);
            // Also when it only got another height: the surface follows it step by step.
            crate::beat::on(self.hwnd, 2);
            if !IsWindowVisible(self.hwnd).as_bool() {
                _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE);
                if !self.look.sees() {
                    self.canvas.unsnap();
                } else if after.is_none() || !self.canvas.snap_again() {
                    self.canvas.snap_of(self.along());
                }
            }
            _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            self.canvas.resize();
            _ = InvalidateRect(Some(self.hwnd), None, false);
            if let Some(other) = after {
                self.paint();
                _ = PostMessageW(Some(other), crate::sheet::WM_HAND, WPARAM(0), LPARAM(0));
            }
        }
    }

    /// The part of the screen this panel and the others of the bar can be in.
    fn along(&self) -> RECT {
        let mut area = RECT::default();
        unsafe { _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut area as *mut _ as *mut _), Default::default()) };
        let most = ((760. * self.canvas.scale()) as i32).min(area.bottom - area.top);
        if self.about.top { RECT { bottom: area.top + most, ..area } } else { RECT { top: area.bottom - most, ..area } }
    }

    /// One step on the way from where another panel stood, or along with the one that took this place.
    fn glide(&mut self) {
        let now = ticks();
        unsafe {
            let mut at = RECT::default();
            _ = GetWindowRect(self.hwnd, &mut at);
            if self.ghost > 0 {
                if let Some(other) = crate::sheet::shown() {
                    let mut to = RECT::default();
                    _ = GetWindowRect(other, &mut to);
                    _ = SetWindowPos(self.hwnd, None, to.left, at.top, 0, 0, SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER);
                }
            } else if self.off != (0., 0.) {
                let was = (self.off.0.round() as i32, self.off.1.round() as i32);
                let passed = ((now - self.stepped) as f32).min(40.);
                self.stepped = now;
                (self.off.0, self.speed) = crate::rules::glide(self.off.0, self.speed, 0., passed);
                self.off.1 = crate::rules::follow(self.off.1, 0., passed);
                if self.off.0.abs() < 0.5 && self.speed.abs() < 0.02 && self.off.1.abs() < 0.5 {
                    self.off = (0., 0.);
                }
                let by = (self.off.0.round() as i32 - was.0, self.off.1.round() as i32 - was.1);
                _ = SetWindowPos(self.hwnd, None, at.left + by.0, at.top + by.1, 0, 0, SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER);
                if self.off == (0., 0.) {
                    self.show(); // the window gives back the room it no longer needs
                }
            }
        }
    }

    /// How far the surface has grown out of the pill: 0 the pill itself, 1 all of it.
    fn grown(&self) -> f32 {
        if self.gone > 0 {
            // What is on it fades first, then the surface goes back.
            return 1. - crate::rules::ease(((ticks() - self.gone) as f32 - crate::rules::LEAVE * 0.35) / crate::rules::LEAVE);
        }
        crate::rules::grown(ticks() - self.born)
    }

    /// How much of the part at this place from the top is there.
    fn there(&self, place: usize) -> f32 {
        let came = crate::rules::content(ticks().saturating_sub(self.fresh), place);
        if self.ghost > 0 {
            return came * (1. - (ticks() - self.ghost) as f32 / crate::sheet::FADES).max(0.);
        }
        if self.gone > 0 { came * (1. - crate::rules::ease((ticks() - self.gone) as f32 / (crate::rules::LEAVE * 0.5))) } else { came }
    }

    /// False: everything is at rest and nothing has to be drawn for the next picture of the screen.
    fn moving(&self) -> bool {
        self.gone > 0 || self.ghost > 0 || self.off != (0., 0.) || ticks().saturating_sub(self.fresh) as f32 <= crate::rules::GROW + crate::rules::SETTLE + 7. * crate::rules::AFTER + crate::rules::CONTENT || (self.tall - self.height()).abs() > 0.3
    }

    fn button(&mut self, r: Rect, id: usize, sign: u16, words: &str, look: &Look) {
        let round = if self.square { 0. } else { crate::rules::ROW };
        // On liquid glass the song's keys lie together on one piece, and only the one under the mouse lights up.
        let shared = self.canvas.drops.get() && matches!(id, PREVIOUS | PLAY | NEXT);
        if self.hot == Some(id) || !shared {
            self.canvas.fill(r, if self.hot == Some(id) { look.selected } else { look.hover }, round);
        }
        if sign != 0 {
            self.canvas.icon(sign, r, 15., look.text);
        } else {
            self.canvas.text_in(words, r, Font::Small, look.text, Align::Center, false);
        }
        self.zones.push((r, id));
    }

    /// The greeting with the day under it, and the time large at the other end.
    fn head(&mut self, r: Rect, look: &Look) {
        let (time, _) = crate::bar::clock_now(false);
        // With a clock of twelve hours, the part after the figures is smaller and quieter, on the same line.
        let (figures, half) = match time.rsplit_once(' ') {
            Some((figures, half)) if !half.chars().any(|c| c.is_ascii_digit()) && figures.chars().any(|c| c.is_ascii_digit()) => (figures, half),
            _ => (time.as_str(), ""),
        };
        let small = if half.is_empty() { 0. } else { self.canvas.measure(half, Font::Small) + 4. };
        let w = self.canvas.measure(figures, Font::Title) + small;
        self.canvas.text(self.hello, rect(r.l + 4., r.t, r.r - w - 12., r.t + 22.), Font::Strong, look.text);
        self.canvas.text(&day(), rect(r.l + 4., r.t + 21., r.r - w - 12., r.t + 40.), Font::Small, look.dim);
        self.canvas.text_in(figures, rect(r.r - w - 6., r.t, r.r - 4. - small, r.t + 40.), Font::Title, look.text, Align::Right, false);
        if !half.is_empty() {
            // Lower by what the smaller letters are shorter, so both stand on one line.
            self.canvas.text_in(half, rect(r.r - 4. - small, r.t + 6., r.r - 4., r.t + 40.), Font::Small, alpha(look.text, look.text.a * crate::rules::SECOND), Align::Right, false);
        }
    }

    fn song(&mut self, card: Rect, song: &Song, look: &Look) {
        self.card(card, look);
        let p = crate::rules::CARD_PAD;
        let side = SONG - 2. * p;
        let spot = rect(card.l + p, card.t + p, card.l + p + side, card.t + p + side);
        if self.bitmap.is_none() && !self.cover.pixels.is_empty() {
            self.bitmap = self.canvas.bitmap(&self.cover);
        }
        match &self.bitmap {
            Some(cover) => {
                self.canvas.picture(cover, spot, if self.square { 0. } else { crate::rules::inner(crate::rules::CARD, p).max(6.) }, look.text.a / self.look.text.a.max(0.01));
            }
            None => {
                self.canvas.fill(spot, look.hover, if self.square { 0. } else { crate::rules::ROW });
                self.canvas.icon(0xE8D6, spot, 22., look.dim);
            }
        }
        // The keys at the far end, the names between.
        let keys = card.r - p - 3. * 32. - 2. * 4.;
        if self.canvas.drops.get() {
            self.canvas.fill(rect(keys, card.t + p, keys + 104., card.t + p + 30.), look.hover, crate::rules::ROW);
        }
        for (i, (id, sign)) in [(PREVIOUS, 0xE892u16), (PLAY, if song.playing { 0xE769 } else { 0xE768 }), (NEXT, 0xE893)].into_iter().enumerate() {
            let l = keys + i as f32 * 36.;
            self.button(rect(l, card.t + p, l + 32., card.t + p + 30.), id, sign, "", look);
        }
        let x = spot.r + 12.;
        self.canvas.text(&song.title, rect(x, card.t + p - 3., keys - 8., card.t + p + 17.), Font::Strong, look.text);
        let by = if self.about.site.is_empty() || song.artist.is_empty() { format!("{}{}", song.artist, self.about.site) } else { format!("{}  ·  {}", song.artist, self.about.site) };
        self.canvas.text(&by, rect(x, card.t + p + 16., keys - 8., card.t + p + 34.), Font::Small, look.dim);
        // The sign of the program that plays, and in a browser the site.
        if self.badge.is_none() && let Some(source) = &self.about.source {
            self.badge = self.canvas.bitmap(&crate::tasks::adapted(source, self.look.dark));
        }
        let mut end = card.r - p;
        if let Some(badge) = &self.badge {
            self.canvas.image(badge, rect(end - 18., card.t + p + 38., end, card.t + p + 56.), look.text.a / self.look.text.a.max(0.01));
            end -= 26.;
        }
        // How far the song is.
        let length = crate::media::length();
        if length > 0 {
            let part = (crate::media::place() as f32 / length as f32).clamp(0., 1.);
            let line = rect(x, card.t + p + 46., end, card.t + p + 49.);
            self.canvas.fill(line, look.line, 1.5);
            self.canvas.fill(rect(line.l, line.t, line.l + line.w() * part, line.b), look.accent, 1.5);
        }
        if let Some(words) = self.words() {
            self.canvas.text_in(if words.is_empty() { "♪" } else { &words }, rect(card.l + p, card.t + SONG - 8., card.r - p, card.b - 6.), Font::Body, look.accent_text, Align::Center, false);
        }
    }

    /// Two tiles side by side: the timer, and how much there is to do.
    fn tiles(&mut self, r: Rect, look: &Look) {
        let p = crate::rules::CARD_PAD;
        let half = (r.w() - crate::rules::GAP) / 2.;
        let (timer, todo) = (rect(r.l, r.t, r.l + half, r.b), rect(r.r - half, r.t, r.r, r.b));
        for (tile, sign, name) in [(timer, 0xE916u16, "Timer"), (todo, 0xE73A, "To do")] {
            self.card(tile, look);
            self.canvas.icon(sign, rect(tile.l + p - 3., tile.t + p - 4., tile.l + p + 15., tile.t + p + 14.), 13., look.dim);
            self.canvas.text(name, rect(tile.l + p + 20., tile.t + p - 5., tile.r - p, tile.t + p + 15.), Font::Small, look.dim);
        }
        let low = rect(timer.l + p, timer.b - p - 26., timer.r - p, timer.b - p + 2.);
        if let Some(end) = self.about.timer {
            let left = end.saturating_sub(ticks()).div_ceil(1000);
            self.canvas.text(&crate::timer::said(left), rect(low.l, low.t, low.r - 60., low.b), Font::Strong, look.text);
            self.button(rect(low.r - 54., low.t + 1., low.r, low.b - 1.), STOP, 0, "Stop", look);
        } else {
            let each = (low.w() - 6.) / 2.;
            for (i, long) in crate::timer::quick().into_iter().enumerate().take(2) {
                let l = low.l + i as f32 * (each + 6.);
                self.button(rect(l, low.t + 1., l + each, low.b - 1.), MINUTES + 1 + i, 0, &crate::timer::spoken(long), look);
            }
        }
        let low = rect(todo.l + p, todo.b - p - 26., todo.r - p, todo.b - p + 2.);
        match self.todo.first() {
            Some(first) => {
                let left = crate::words::with("{} left", &[&self.todo.iter().filter(|t| !t.done).count().to_string()]);
                self.canvas.text_in(&left, rect(todo.l + 70., todo.t + p - 5., todo.r - p, todo.t + p + 15.), Font::Small, look.faint, Align::Right, false);
                if self.todo.len() == 1 {
                    // The only one has no line below, so it is ticked off here.
                    let mark = rect(low.l - 4., low.t, low.l + 20., low.b);
                    let (id, done, words) = (DONE + first.line, first.done, first.words.clone());
                    self.canvas.icon(if done || self.hot == Some(id) { 0xE73A } else { 0xE739 }, mark, 15., look.accent_text);
                    self.canvas.crossed(&words, rect(mark.r + 4., low.t, low.r, low.b), Font::Strong, look, done, lists::crossed(&words));
                    self.zones.push((low, id));
                } else {
                    self.canvas.crossed(&first.words, low, Font::Strong, look, first.done, lists::crossed(&first.words));
                }
            }
            None => self.canvas.text("No tasks", low, Font::Body, look.faint),
        }
        // The whole tile opens its card; what is on it was asked first.
        self.zones.push((timer, CARD + 1));
        self.zones.push((todo, CARD + 2));
    }

    /// The newest notification: whose it is and its first line, and how many wait.
    fn note(&mut self, card: Rect, look: &Look) {
        self.lit(card, CARD + 4, look);
        let p = crate::rules::CARD_PAD;
        self.canvas.icon(0xEA8F, rect(card.l + p - 3., card.t + p - 4., card.l + p + 15., card.t + p + 14.), 13., look.dim);
        let count = crate::words::with("{} waiting", &[&self.notes.to_string()]);
        let wide = self.canvas.measure(&count, Font::Small);
        self.canvas.text("Notifications", rect(card.l + p + 20., card.t + p - 5., card.r - p - wide - 8., card.t + p + 15.), Font::Small, look.dim);
        self.canvas.text_in(&count, rect(card.r - p - wide - 2., card.t + p - 5., card.r - p, card.t + p + 15.), Font::Small, look.faint, Align::Right, false);
        let low = rect(card.l + p, card.b - p - 22., card.r - p, card.b - p + 2.);
        let (app, line) = (self.note.0.clone(), self.note.1.clone());
        let mut x = low.l;
        if !app.is_empty() && !line.is_empty() {
            let w = self.canvas.measure(&app, Font::Strong).min(low.w() * 0.4);
            self.canvas.text(&app, rect(x, low.t, x + w + 2., low.b), Font::Strong, look.text);
            x += w + 10.;
        }
        let rest = if line.is_empty() { &app } else { &line };
        self.canvas.text(rest, rect(x, low.t, low.r, low.b), if line.is_empty() { Font::Strong } else { Font::Body }, if line.is_empty() { look.text } else { alpha(look.text, look.text.a * crate::rules::SECOND) });
    }

    /// The seven days of this week, today in a circle of the accent.
    fn week(&mut self, card: Rect, look: &Look) {
        self.lit(card, CARD + 3, look);
        let p = crate::rules::CARD_PAD;
        self.canvas.text(&self.month, rect(card.l + p, card.t + p - 5., card.r - p, card.t + p + 15.), Font::Small, look.dim);
        let each = (card.w() - 2. * p) / 7.;
        for (i, (name, day, today)) in self.week.iter().enumerate() {
            let c = rect(card.l + p + i as f32 * each, card.t + p + 18., card.l + p + (i + 1) as f32 * each, card.b - p + 4.);
            self.canvas.text_in(name, rect(c.l, c.t, c.r, c.t + 18.), Font::Small, if *today { look.text } else { look.faint }, Align::Center, false);
            let number = rect(c.l, c.t + 19., c.r, c.b);
            if *today {
                if self.square {
                    self.canvas.fill(number.inset((each - 26.) / 2., (number.h() - 26.) / 2.), look.accent, 0.);
                } else {
                    self.canvas.circle(dot((c.l + c.r) / 2., (number.t + number.b) / 2.), 13., look.accent);
                }
            }
            self.canvas.text_in(&day.to_string(), number, if *today { Font::Strong } else { Font::Body }, if *today { look.on_accent } else { look.text }, Align::Center, false);
        }
    }

    /// How many rows of weeks the open calendar's month takes: four to six, never an empty one.
    fn weeks(&self) -> i64 {
        let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        let months = now.wYear as i64 * 12 + now.wMonth as i64 - 1 + self.turn;
        let (year, month) = (months.div_euclid(12), months.rem_euclid(12) + 1);
        let today = day_number(now.wYear as i64, now.wMonth as i64, now.wDay as i64);
        let start = day_number(year, month, 1);
        let next = day_number(if month == 12 { year + 1 } else { year }, if month == 12 { 1 } else { month + 1 }, 1);
        let lead = (now.wDayOfWeek as i64 + start - today - crate::system::week_begins()).rem_euclid(7);
        (lead + next - start + 6) / 7
    }

    /// A card that opens when pressed: it lights up a little under the mouse, in its own shape.
    fn lit(&mut self, card: Rect, id: usize, look: &Look) {
        self.card(card, look);
        if self.hot == Some(id) {
            self.canvas.fill(card, look.hover, if self.square { 0. } else { crate::rules::CARD });
        }
        self.zones.push((card, id));
    }

    /// What a press on this window's own things does.
    fn own(&mut self, id: usize) {
        match id {
            BACK => (self.open, self.turn) = (0, 0),
            EARLIER => self.turn -= 1,
            LATER => self.turn += 1,
            CLEAR => {
                crate::notes::clear();
                self.open = 0;
            }
            CITY => {
                // With towns to choose from, the choice opens right in the card; else the settings do.
                if crate::weather::towns().is_empty() {
                    crate::edit::open();
                    return;
                }
                self.choosing = !self.choosing;
            }
            TOWN..=539 => {
                if let Some(town) = crate::weather::towns().get(id - TOWN) {
                    let mut settings = Settings::load();
                    settings.town = town.to_string();
                    settings.save();
                    unsafe {
                        if let Ok(bar) = FindWindowW(crate::bar::CLASS, None) {
                            _ = PostMessageW(Some(bar), crate::bar::WM_READ, WPARAM(0), LPARAM(0));
                        }
                    }
                }
                self.choosing = false;
            }
            _ => self.open = id - CARD,
        }
        self.hot = None;
        self.show();
        if self.open == 2 {
            // The to-do card takes the keyboard, so that a task can be typed at once.
            self.typed.clear();
            self.line.end();
            unsafe { _ = SetForegroundWindow(self.hwnd) };
        }
    }

    /// The weather as a small card: the sky and the degrees of the town.
    fn sky(&mut self, card: Rect, look: &Look) {
        self.lit(card, CARD + 5, look);
        let p = crate::rules::CARD_PAD;
        let weather = crate::bar::glance().map(|g| g.weather).unwrap_or_default();
        self.canvas.icon(0xE706, rect(card.l + p - 3., card.t + p - 4., card.l + p + 15., card.t + p + 14.), 13., look.dim);
        self.canvas.text("Weather", rect(card.l + p + 20., card.t + p - 5., card.r - p, card.t + p + 15.), Font::Small, look.dim);
        let low = rect(card.l + p, card.b - p - 22., card.r - p, card.b - p + 2.);
        if weather.town.is_empty() {
            self.canvas.text(&crate::bar::sky_waits(), low, Font::Body, look.faint);
        } else {
            let (says, sign) = crate::weather::sky(weather.code);
            let sign = if weather.code == 0 && weather.night() { 0xE708 } else { sign };
            let degrees = format!("{:.0}°", weather.degrees);
            let w = self.canvas.measure(&degrees, Font::Strong);
            self.canvas.text(&degrees, rect(low.l, low.t, low.l + w + 2., low.b), Font::Strong, look.text);
            self.canvas.icon(sign, rect(low.l + w + 8., low.t, low.l + w + 30., low.b), 14., look.text);
            self.canvas.text(says, rect(low.l + w + 36., low.t, low.r - 110., low.b), Font::Body, look.text);
            self.canvas.text_in(&weather.town, rect(low.r - 110., low.t, low.r, low.b), Font::Small, look.faint, Align::Right, false);
        }
    }

    /// The open card, in place of the others: a way back with its name, then a small version of the whole thing.
    fn opened(&mut self, card: Rect, look: &Look) {
        self.card(card, look);
        let p = crate::rules::CARD_PAD;
        let (l, r) = (card.l + p, card.r - p);
        let second = alpha(look.text, look.text.a * crate::rules::SECOND);
        let back = rect(l - 4., card.t + p - 4., l + 24., card.t + p + 24.);
        self.button(back, BACK, 0xE72B, "", look);
        let name = ["Timer", "To do", "Calendar", "Notifications", "Weather"][(self.open - 1).min(4)];
        self.canvas.text(name, rect(back.r + 10., back.t, r - 90., back.b), Font::Strong, look.text);
        let mut y = card.t + p + 34.;
        match self.open {
            1 => {
                if let Some(end) = self.about.timer {
                    let left = end.saturating_sub(ticks()).div_ceil(1000);
                    self.canvas.text_in(&crate::timer::said(left), rect(l, y, r, y + 46.), Font::Title, look.text, Align::Center, false);
                    self.button(rect((l + r) / 2. - 50., y + 52., (l + r) / 2. + 50., y + 82.), STOP, 0, "Stop", look);
                } else {
                    // The person's own lengths, started with one press.
                    let each = (r - l - 2. * 6.) / 3.;
                    for (i, long) in crate::timer::quick().into_iter().enumerate() {
                        let (x, top) = (l + (i % 3) as f32 * (each + 6.), y + (i / 3) as f32 * 44.);
                        self.button(rect(x, top, x + each, top + 38.), MINUTES + 1 + i, 0, &crate::timer::spoken(long), look);
                    }
                }
            }
            2 => {
                let todo = self.todo.clone();
                if todo.is_empty() {
                    self.canvas.text("No tasks", rect(l, y, r, y + LINE), Font::Body, look.faint);
                    y += LINE;
                }
                for thing in todo.iter().take(8) {
                    let row = rect(l - 4., y, r + 4., y + LINE);
                    let id = DONE + thing.line;
                    if self.hot == Some(id) {
                        self.canvas.fill(row, look.hover, if self.square { 0. } else { crate::rules::ROW });
                    }
                    self.canvas.icon(if thing.done || self.hot == Some(id) { 0xE73A } else { 0xE739 }, rect(row.l, y, row.l + 28., y + LINE), 15., look.accent_text);
                    self.canvas.crossed(&thing.words, rect(row.l + 32., y, r, y + LINE), Font::Body, &look, thing.done, lists::crossed(&thing.words));
                    self.zones.push((row, id));
                    y += LINE;
                }
                // A new task is typed right here; Enter adds it.
                let mut field = rect(l - 4., y + 8., r + 4., y + 40.);
                if todo.iter().any(|t| t.done) {
                    let wide = self.canvas.measure("Clear completed", Font::Small) + 24.;
                    self.button(rect(field.r - wide, field.t, field.r, field.b), CROSSED, 0, "Clear completed", look);
                    field.r -= wide + 8.;
                }
                self.canvas.fill(field, alpha(look.text, 0.08), if self.square { 0. } else { crate::rules::ROW });
                self.canvas.icon(0xE710, rect(field.l + 2., field.t, field.l + 30., field.b), 12., look.dim);
                self.line_at = rect(field.l + 32., field.t, field.r - 8., field.b);
                let typed = self.typed.clone();
                self.line.draw(&self.canvas, &typed, "Add a task", self.line_at, Font::Body, &look);
                self.zones.push((field, FIELD));
            }
            3 => {
                let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
                let months = now.wYear as i64 * 12 + now.wMonth as i64 - 1 + self.turn;
                let (year, month) = (months.div_euclid(12), months.rem_euclid(12) + 1);
                let first = SYSTEMTIME { wYear: year as u16, wMonth: month as u16, wDay: 1, ..Default::default() };
                self.canvas.text_in(&written(&first, w!("MMMM yyyy")), rect(l + 40., back.t, r - 64., back.b), Font::Small, second, Align::Right, false);
                self.button(rect(r - 58., back.t, r - 30., back.b), EARLIER, 0xE70E, "", look);
                self.button(rect(r - 28., back.t, r, back.b), LATER, 0xE70D, "", look);
                let today = day_number(now.wYear as i64, now.wMonth as i64, now.wDay as i64);
                let start = day_number(year, month, 1);
                // The day of the week of the first: counted from today's.
                let lead = (now.wDayOfWeek as i64 + start - today - crate::system::week_begins()).rem_euclid(7);
                let each = (r - l) / 7.;
                for i in 0..7i64 {
                    let (yy, mm, dd) = day_of(today - now.wDayOfWeek as i64 + crate::system::week_begins() + i);
                    let when = SYSTEMTIME { wYear: yy as u16, wMonth: mm as u16, wDay: dd as u16, ..Default::default() };
                    self.canvas.text_in(&written(&when, w!("ddd")), rect(l + i as f32 * each, y, l + (i + 1) as f32 * each, y + 20.), Font::Small, look.faint, Align::Center, false);
                }
                y += 22.;
                let weeks = self.weeks();
                for cell in 0..weeks * 7 {
                    let n = start - lead + cell;
                    let (_, mm, dd) = day_of(n);
                    let c = rect(l + (cell % 7) as f32 * each, y + (cell / 7) as f32 * 30., l + (cell % 7 + 1) as f32 * each, y + (cell / 7 + 1) as f32 * 30.);
                    if n == today {
                        let mid = dot((c.l + c.r) / 2., (c.t + c.b) / 2.);
                        if self.square { self.canvas.fill(rect(mid.x - 13., mid.y - 13., mid.x + 13., mid.y + 13.), look.accent, 0.) } else { self.canvas.circle(mid, 13., look.accent) }
                    }
                    let ink = if n == today { look.on_accent } else if mm == month { look.text } else { look.faint };
                    self.canvas.text_in(&dd.to_string(), c, if n == today { Font::Strong } else { Font::Body }, ink, Align::Center, false);
                }
                y += weeks as f32 * 30.;
                self.canvas.text(&crate::bar::hijri(), rect(l, y + 2., r, y + 24.), Font::Small, second);
            }
            4 => {
                let notes = crate::notes::recent();
                if notes.is_empty() {
                    self.canvas.text("No notifications", rect(l, y, r, y + 40.), Font::Body, look.faint);
                } else {
                    self.button(rect(r - 84., back.t + 2., r, back.b - 2.), CLEAR, 0, "Clear all", look);
                }
                for note in notes.iter().take(6) {
                    let line = if note.title.is_empty() { &note.body } else { &note.title };
                    self.canvas.text(&note.app, rect(l, y, r - 60., y + 20.), Font::Strong, look.text);
                    self.canvas.text_in(&crate::notes::ago(note.when), rect(r - 60., y, r, y + 20.), Font::Small, look.dim, Align::Right, false);
                    self.canvas.text(line.lines().next().unwrap_or_default(), rect(l, y + 19., r, y + 40.), Font::Body, second);
                    y += 44.;
                }
            }
            _ => {
                let weather = crate::bar::glance().map(|g| g.weather).unwrap_or_default();
                let towns = crate::weather::towns();
                let chosen = crate::settings::Settings::load().town;
                if (chosen.is_empty() || self.choosing) && !towns.is_empty() {
                    // The town is chosen right here, by a press: the big ones of where the PC's clock is set.
                    self.canvas.text("Choose a city", rect(l, y, r, y + 24.), Font::Strong, look.text);
                    y += 32.;
                    let each = (r - l - 2. * 8.) / 3.;
                    for (i, town) in towns.iter().take(12).enumerate() {
                        let x = l + (i % 3) as f32 * (each + 8.);
                        let top = y + (i / 3) as f32 * 40.;
                        self.button(rect(x, top, x + each, top + 32.), TOWN + i, 0, town, look);
                    }
                } else if weather.town.is_empty() && chosen.is_empty() {
                    self.canvas.text("No city selected", rect(l, y, r, y + 30.), Font::Body, second);
                    self.button(rect(l, y + 40., l + 150., y + 72.), CITY, 0, "Dockt Settings", look);
                } else if weather.town.is_empty() {
                    self.canvas.text("Reading the weather...", rect(l, y, r, y + 30.), Font::Body, second);
                } else {
                    let (says, sign) = crate::weather::sky(weather.code);
            let sign = if weather.code == 0 && weather.night() { 0xE708 } else { sign };
                    self.canvas.icon(sign, rect(l, y, l + 44., y + 44.), 28., look.text);
                    self.canvas.text(&format!("{:.0}°", weather.degrees), rect(l + 52., y, l + 130., y + 44.), Font::Title, look.text);
                    self.canvas.text_in(says, rect(l + 130., y, r, y + 22.), Font::Strong, look.text, Align::Right, false);
                    self.canvas.text_in(&weather.town, rect(l + 130., y + 22., r, y + 44.), Font::Small, second, Align::Right, false);
                    y += 52.;
                    let facts = [(0xE945u16, crate::words::with("{}%", &[&format!("{:.0}", weather.humidity)])), (0xE9CA, crate::words::with("{} km/h", &[&format!("{:.0}", weather.wind)])), (0xE706, crate::bar::hour_said(&weather.sunrise)), (0xE708, crate::bar::hour_said(&weather.sunset))];
                    let each = (r - l) / 4.;
                    for (i, (sign, says)) in facts.iter().enumerate() {
                        let x = l + i as f32 * each;
                        self.canvas.icon(*sign, rect(x, y, x + 22., y + 24.), 12., look.dim);
                        self.canvas.text(says, rect(x + 24., y, x + each, y + 24.), Font::Small, look.text);
                    }
                    y += 34.;
                    // The days to come: the day, its sky, warmest and coldest.
                    let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
                    let today = day_number(now.wYear as i64, now.wMonth as i64, now.wDay as i64);
                    let each = (r - l) / 5.;
                    for (i, (most, least, kind)) in weather.coming().map(|d| d.0).take(5).enumerate() {
                        let (yy, mm, dd) = day_of(today + i as i64);
                        let when = SYSTEMTIME { wYear: yy as u16, wMonth: mm as u16, wDay: dd as u16, ..Default::default() };
                        let c = rect(l + i as f32 * each, y, l + (i + 1) as f32 * each, y + 64.);
                        self.canvas.text_in(&written(&when, w!("ddd")), rect(c.l, c.t, c.r, c.t + 18.), Font::Small, look.faint, Align::Center, false);
                        self.canvas.icon(crate::weather::sky(kind).1, rect(c.l, c.t + 18., c.r, c.t + 42.), 15., look.text);
                        self.canvas.text_in(&format!("{most:.0}°  {least:.0}°"), rect(c.l, c.t + 42., c.r, c.b), Font::Small, second, Align::Center, false);
                    }
                }
            }
        }
    }

    fn paint(&mut self) {
        if !self.canvas.begin(rgb(0, 0.)) {
            return;
        }
        self.canvas.touched(self.hot.and_then(|h| self.zones.iter().rev().find(|z| z.1 == h).map(|z| z.0)));
        if self.canvas.lost.replace(false) {
            self.bitmap = None;
            self.badge = None;
        }
        self.zones.clear();
        // One that was crossed out a moment ago goes below the others by itself.
        if self.todo.iter().any(|t| t.done) {
            self.todo = lists::things();
        }
        self.canvas.mirror(crate::words::arabic(), WIDTH);
        let look = self.look;
        // The surface follows the height its parts need.
        let now = ticks();
        self.tall = crate::rules::follow(self.tall, self.height(), now.saturating_sub(self.tall_at).min(100) as f32);
        self.tall_at = now;
        let mut client = RECT::default();
        unsafe { _ = GetClientRect(self.hwnd, &mut client) }
        let high = client.bottom as f32 / self.canvas.scale();
        let grown = self.grown();
        let full = if self.about.top { rect(0., 0., WIDTH, self.tall) } else { rect(0., high - self.tall, WIDTH, high) };
        let pill = self.canvas.flip(rect(self.from[0], self.from[1], self.from[2], self.from[3]));
        let between = |a: f32, b: f32| a + (b - a) * grown;
        let whole = rect(between(pill.l, full.l), between(pill.t, full.t), between(pill.r, full.r), between(pill.b, full.b));
        let round = if self.square { 0. } else { between(pill.h() / 2., crate::rules::PANEL) };
        TALL.store(self.tall.to_bits(), std::sync::atomic::Ordering::Relaxed);
        if self.ghost == 0 {
            self.canvas.surface(whole, round, &look);
        }
        // What is on it comes when the room for it is there: one part after another from the top, each rising a
        // little into its place, and all of it settles softly.
        self.canvas.push(whole);
        let from = if self.about.top { -1. } else { 1. };
        let settle = if self.gone > 0 { 0. } else { crate::rules::settling(now - self.born) * 4. * from };
        let (l, r) = (PAD - 4., WIDTH - PAD + 4.);
        let mut y = full.t + PAD - 4.;
        let song = self.about.song.clone();
        let (todo, shelf): (Vec<String>, _) = (self.todo.iter().map(|t| t.words.clone()).collect(), self.shelf.clone());
        for (place, (part, tall)) in self.parts().into_iter().enumerate() {
            let there = self.there(place);
            if there > 0.01 {
                let its = faded(&look, there);
                let top = y + (1. - there) * 7. * from + settle;
                let at = rect(l, top, r, top + tall);
                match part {
                    0 => self.head(at, &its),
                    1 => {
                        if let Some(song) = &song {
                            self.song(at, song, &its);
                        }
                    }
                    2 => self.tiles(at, &its),
                    3 => self.week(at, &its),
                    4 => self.list(at, "To do", &todo, false, &its),
                    6 => self.note(at, &its),
                    7 => self.sky(at, &its),
                    11..=15 => self.opened(at, &its),
                    _ => self.list(at, "Shelf", &shelf, true, &its),
                }
            }
            y += tall + crate::rules::GAP;
        }
        self.canvas.pop();
        if crate::speak::asked() {
            crate::speak::note(self.hwnd, "Music player", crate::speak::parts(&self.canvas, self.zones.iter().copied(), |_, _| {}));
        }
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
            WM_OWN => {
                with(|p| if IsWindowVisible(hwnd).as_bool() && (CARD..CARD + 100).contains(&w.0) { p.own(w.0) });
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
                    if p.ghost == 0 && KEEP.load(std::sync::atomic::Ordering::Relaxed) < ticks() && p.gone == 0 && IsWindowVisible(hwnd).as_bool() {
                        p.gone = ticks();
                        crate::beat::on(hwnd, 2);
                    }
                });
            }
            WM_HAND => {
                with(|p| {
                    if IsWindowVisible(hwnd).as_bool() {
                        (p.ghost, p.gone, p.off) = (ticks(), 0, (0., 0.));
                        _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE);
                        crate::beat::on(hwnd, 2);
                    }
                });
            }
            WM_TIMER if w.0 == 2 => {
                with(|p| {
                    p.glide();
                    if p.ghost > 0 && (ticks() - p.ghost) as f32 >= crate::sheet::FADES {
                        p.ghost = 0;
                        crate::beat::off(hwnd, 2);
                        crate::away::hand(hwnd);
                        _ = ShowWindow(hwnd, SW_HIDE);
                    } else if p.gone > 0 && ticks() - p.gone >= GONE {
                        p.gone = 0;
                        crate::beat::off(hwnd, 2);
                        crate::away::hand(hwnd);
                        _ = ShowWindow(hwnd, SW_HIDE);
                    } else if !p.moving() {
                        crate::beat::off(hwnd, 2);
                    }
                    _ = InvalidateRect(Some(hwnd), None, false);
                });
            }
            WM_TIMER => {
                // The seconds of the timer, and the words of the song as they come.
                with(|p| {
                    let words = p.words();
                    let waited = p.notes > 0;
                    p.noted();
                    if words.is_some() != p.had_words || waited != (p.notes > 0) {
                        p.had_words = words.is_some();
                        p.show(); // another height
                    } else {
                        // The seconds of the timer, the place in the song, the clock.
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
                        leaves(hwnd);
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
            WM_LBUTTONDOWN => {
                with(|p| {
                    p.down = p.at(l);
                    let on = p.at(l).and_then(|id| p.zones.iter().find(|z| z.1 == id)).map(|z| z.0);
                    p.canvas.touch(l, on, crate::rules::CARD);
                });
            }
            WM_LBUTTONUP => {
                with(|p| p.canvas.let_go());
                if let Some(Some(mut id)) = with(|p| { let down = p.down.take(); p.at(l).filter(|id| down == Some(*id)) }) {
                    if (CARD..CARD + 100).contains(&id) {
                        with(|p| p.own(id));
                        return LRESULT(0);
                    }
                    if id == FIELD {
                        with(|p| p.line.end());
                        _ = SetForegroundWindow(hwnd);
                        return LRESULT(0);
                    }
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
            WM_CHAR => {
                with(|p| {
                    if p.open == 2 && p.line.letter(&mut p.typed, w.0 as u32) {
                        _ = InvalidateRect(Some(hwnd), None, false);
                    }
                });
            }
            WM_KEYDOWN => {
                use windows::Win32::UI::Input::KeyboardAndMouse::{VIRTUAL_KEY, VK_ESCAPE, VK_RETURN};
                let added = with(|p| {
                    if p.open != 2 {
                        return false;
                    }
                    let key = VIRTUAL_KEY(w.0 as u16);
                    if key == VK_RETURN {
                        let task = p.typed.trim().to_string();
                        if task.is_empty() {
                            return false;
                        }
                        lists::add(lists::TODO, &task);
                        p.todo = lists::things();
                        p.typed.clear();
                        p.line.end();
                        p.show();
                        return true;
                    }
                    if key == VK_ESCAPE {
                        p.open = 0;
                        p.show();
                    } else if p.line.key(&mut p.typed, key) != crate::field::Did::Nothing {
                        _ = InvalidateRect(Some(hwnd), None, false);
                    }
                    false
                });
                if added == Some(true) {
                    if let Ok(bar) = FindWindowW(crate::bar::CLASS, None) {
                        _ = PostMessageW(Some(bar), crate::bar::WM_PANEL, WPARAM(CHANGED), LPARAM(0));
                    }
                }
            }
            WM_ACTIVATE if w.0 & 0xFFFF == 0 => {
                // It only has the keyboard while a task is typed. When another program takes over, it folds up.
                let mut other = 0;
                GetWindowThreadProcessId(HWND(l.0 as *mut _), Some(&mut other));
                if other != windows::Win32::System::Threading::GetCurrentProcessId() && IsWindowVisible(hwnd).as_bool() {
                    if let Ok(bar) = FindWindowW(crate::bar::CLASS, None) {
                        _ = PostMessageW(Some(bar), crate::bar::WM_PANEL, WPARAM(CLOSE), LPARAM(0));
                    }
                }
            }
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            _ => return crate::speak::other(hwnd, message, w, l),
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
        let theme = Settings::load().theme_of(crate::settings::NOTCH);
        let Ok(canvas) = Canvas::new(hwnd, &theme) else { return Win(0) };
        let panel = Panel { off: (0., 0.), speed: 0., stepped: 0, fresh: 0, ghost: 0, typed: String::new(), line: Default::default(), line_at: rect(0., 0., 0., 0.), choosing: false, hwnd, canvas, look: Look::read(&theme), square: false, about: About { song: None, cover: None, timer: None, pill: [0; 4], top: false, source: None, site: String::new(), shelf: false }, cover: Picture::default(), bitmap: None, zones: Vec::new(), hot: None, down: None, todo: Vec::new(), shelf: Vec::new(), notes: 0, note: Default::default(), had_words: false, badge: None, born: 0, gone: 0, from: [0.; 4], tall: 0., tall_at: 0, hello: "", month: String::new(), week: Vec::new(), open: 0, turn: 0 };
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

/// The dashboard's window while it is there.
pub fn shown() -> Option<HWND> {
    unsafe { FindWindowW(CLASS, None).ok().filter(|w| IsWindowVisible(*w).as_bool()) }
}

/// Another panel is about to take its place: it waits for that a moment and does not fold up.
pub fn keep() {
    KEEP.store(ticks() + 300, std::sync::atomic::Ordering::Relaxed);
}

/// Another panel stands in its place now.
pub fn hand() {
    if let Some(window) = shown() {
        unsafe { _ = PostMessageW(Some(window), WM_HAND, WPARAM(0), LPARAM(0)) };
    }
}

/// Another panel opens, or Esc was pressed: the dashboard folds up.
pub fn fold() {
    unsafe {
        if let Ok(bar) = FindWindowW(crate::bar::CLASS, None) {
            _ = PostMessageW(Some(bar), crate::bar::WM_PANEL, WPARAM(CLOSE), LPARAM(0));
        }
    }
}
