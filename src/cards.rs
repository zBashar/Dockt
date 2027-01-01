//! What is on the cards of the desktop: every kind draws itself, answers the mouse and the keys, and keeps what it
//! needs. Where the cards stand, how large they are and in which colours is the business of `desk`.
use crate::base::*;
use crate::field::{Did, Field};
use crate::look::*;
use crate::settings::{Settings, WORLD, folder};
use crate::{lists, rules, timer, words};
use std::collections::HashMap;
use std::sync::Mutex;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// Every kind: its name in the file, what people read, its sign, and whether it is two rows tall.
pub const KINDS: [(&str, &str, u16, bool); 14] = [
    ("clock", "Clock", 0xE823, false),
    ("calendar", "Calendar", 0xE787, true),
    ("weather", "Weather", 0xE706, false),
    ("song", "Music player", 0xE8D6, false),
    ("pc", "This PC", 0xE7F4, false),
    ("todo", "To do", 0xE73A, true),
    ("timer", "Timer", 0xE916, false),
    ("stopwatch", "Stopwatch", 0xEC92, false),
    ("world", "World clock", 0xE774, false),
    ("notes", "Notes", 0xE70B, true),
    ("prayer", "Prayer times", 0xE708, false),
    ("sky", "Sun and moon", 0xE793, false),
    ("cells", "Batteries", 0xE83F, false),
    ("photo", "Photo", 0xEB9F, false),
];
/// The room between the edge of a card and what is on it, the same on all four sides.
const PAD: f32 = 20.;
const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const SHORT: [&str; 7] = ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"];
/// How tall a line of a list is, and how long something small takes to come.
const ROW: f32 = 34.;
const TURN: f32 = 200.;

/// What can be pressed. The number beside it says which one.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum What {
    /// The card itself: it turns to its next page, or back.
    Face,
    Back,
    Page,
    /// Put the timer on the desktop too.
    Timer,
    Months,
    Now,
    Day,
    Off,
    Add,
    City,
    Town,
    Key,
    Seek,
    Player,
    App,
    Ring,
    Words,
    Grip,
    Clear,
    Length,
    Quick,
    Unquick,
    Newquick,
    Less,
    More,
    Start,
    Stop,
    Lap,
    Zone,
    Note,
    Sky,
    Cells,
    Photo,
}
pub type Hit = (What, usize);

/// What is being typed on the card.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Typing {
    Nothing,
    /// A new task, or other words for the one in this line.
    Task,
    Reword(usize),
    /// Something for the chosen day.
    Entry,
    City,
    Length,
    /// One more button of the timer.
    Quick,
    Note,
}

/// What the card asks of the desktop after a press.
#[derive(Clone, PartialEq, Debug)]
pub enum Wish {
    Nothing,
    /// The keyboard, for a line of text.
    Keys,
    /// Another card.
    Card(&'static str),
    Photo,
    /// More room, to show the rest right here; asked for once more, the room it had.
    Grow,
}

pub struct Card {
    pub kind: usize,
    page: usize,
    turned: u64,
    /// The month shown, counted from this one, and the day that is open (0: none), counted as `panel::day_number` does.
    month: i32,
    day: i64,
    typed: String,
    line: Field,
    typing: Typing,
    /// The first line of a list, in points, and how far it can go.
    scroll: f32,
    most: f32,
    /// Where each line of the list is on its way to its place: how high, how fast, and when that was last stepped.
    rows: HashMap<String, (f32, f32)>,
    stepped: u64,
    /// A line that is pulled to another place: its number, and where the mouse has it.
    pulled: Option<(usize, f32, f32)>,
    /// A task or an entry that was begun and left: it waits in its field.
    draft: Option<(Typing, String)>,
    /// The caret of the note went elsewhere: it is brought into sight.
    follow: bool,
    apps: Vec<crate::procs::App>,
    picture: Option<(String, ID2D1Bitmap)>,
    pub zones: Vec<(Rect, Hit)>,
    pub hot: Option<Hit>,
    /// Something on it still moved when it was drawn last.
    pub moves: bool,
    /// It has the room of a tall card for a while, to show more.
    pub grown: bool,
}

/// The programs that use the PC most, when they were read, and whether somebody reads them now.
static APPS: Mutex<(u64, Vec<crate::procs::App>, bool)> = Mutex::new((0, Vec::new(), false));

fn kept(name: &str) -> String {
    crate::base::words_in(join(&folder(), name)).unwrap_or_default()
}

fn keep(name: &str, what: &str) {
    _ = crate::base::keep(join(&folder(), name), what);
}

/// This program plays now: "Open player" opens it again when nothing plays any more.
pub fn played(source: &str) {
    if kept("player.txt") != source {
        keep("player.txt", source);
    }
}

/// The towns whose clocks are shown, at most three.
fn zones() -> Vec<&'static str> {
    let text = kept("world.txt");
    let chosen: Vec<&'static str> = text.lines().filter_map(|l| WORLD.iter().find(|w| w.0 == l.trim())).map(|w| w.0).take(3).collect();
    if chosen.is_empty() { vec!["Riyadh", "London", "New York"] } else { chosen }
}

fn today() -> i64 {
    let now = unsafe { GetLocalTime() };
    crate::panel::day_number(now.wYear as i64, now.wMonth as i64, now.wDay as i64)
}

/// The day of the week of a day so counted, from Sunday.
fn week_day(day: i64) -> usize {
    let now = unsafe { GetLocalTime() };
    (day - today() + now.wDayOfWeek as i64).rem_euclid(7) as usize
}

/// What everything on a card is drawn with.
struct Pen<'a> {
    c: &'a Canvas,
    look: &'a Look,
    /// How large the words are to be: 1 is usual.
    words: f32,
    /// How high the small words must be here at least, in the card's own points, so that they are 11 on the screen.
    least: f32,
    hot: Option<Hit>,
    zones: Vec<(Rect, Hit)>,
}

impl Pen<'_> {
    fn round(&self, r: f32) -> f32 {
        if self.look.square { 0. } else { r }
    }

    fn over(&self, hit: Hit) -> bool {
        self.hot == Some(hit)
    }

    fn zone(&mut self, r: Rect, hit: Hit) {
        self.zones.push((r, hit));
    }

    /// Words of any size. What is too long for its place is written a little smaller, and then cut.
    fn big(&self, text: &str, r: Rect, size: f32, strong: bool, color: Color, align: Align) {
        let text = &*words::said(text);
        let size = size * self.words;
        // The words of the list are 13.5 high, and grow with the chosen size.
        let wide = |t: &str, size: f32| self.c.measure(t, Font::Strong) * size / (13.5 * self.words) * 1.04;
        let whole = wide(text, size);
        if whole <= r.w() || r.w() <= 0. {
            return self.c.large(text, r, size, strong, color, align);
        }
        let size = (size * r.w() / whole).max(size * 0.72);
        let mut cut = text.to_string();
        while cut.chars().count() > 1 && wide(&cut, size) > r.w() {
            // The dots of the last round first: without that it would never get shorter.
            if cut.ends_with('…') {
                cut.pop();
            }
            cut.pop();
            cut.truncate(cut.trim_end().len());
            cut.push('…');
        }
        self.c.large(&cut, r, (size * 2.).round() / 2., strong, color, align);
    }

    fn small(&self, text: &str, r: Rect, color: Color, align: Align) {
        // On a small card the words stay large enough to be read.
        if self.least > 14. {
            return self.big(text, r, self.least / self.words, false, color, align);
        }
        self.c.text_in(text, r, Font::Body, color, align, false);
    }

    /// A round button with a sign on it.
    fn sign(&mut self, r: Rect, sign: u16, size: f32, hit: Hit) {
        if self.over(hit) {
            self.c.fill(r, self.look.hover, self.round(r.h() / 2.));
        }
        self.c.icon(sign, r, size, if self.over(hit) { self.look.text } else { self.look.dim });
        self.zone(r, hit);
    }

    /// A button with words. The one `main` button of a card has the colour of the style.
    fn button(&mut self, r: Rect, says: &str, main: bool, hit: Hit) {
        let (look, round) = (self.look, self.round(10.));
        if main {
            self.c.fill(r, look.accent, round);
            if self.over(hit) {
                self.c.fill(r, alpha(look.on_accent, 0.12), round);
            }
        } else {
            self.c.fill(r, alpha(look.text, if self.over(hit) { 0.16 } else { 0.08 }), round);
        }
        self.c.text_in(says, r.inset(6., 0.), if main { Font::Strong } else { Font::Body }, if main { look.on_accent } else { look.text }, Align::Center, false);
        self.zone(r, hit);
    }

    /// One of several things to choose from.
    fn chip(&mut self, r: Rect, says: &str, on: bool, hit: Hit) {
        let round = self.round(10.);
        self.c.fill(r, if on { self.look.accent } else { alpha(self.look.text, if self.over(hit) { 0.16 } else { 0.08 }) }, round);
        self.big(says, r.inset(4., 0.), 14f32.max(self.least / self.words), on, if on { self.look.on_accent } else { self.look.text }, Align::Center);
        self.zone(r, hit);
    }

    /// How full something is.
    fn bar(&self, r: Rect, part: f32, color: Color) {
        let round = self.round(r.h() / 2.);
        self.c.fill(r, alpha(self.look.text, 0.12), round);
        self.c.fill(rect(r.l, r.t, r.l + (r.w() * part.clamp(0., 1.)).max(r.h()), r.b), color, round);
    }

    /// The line at the head of a page one came to: back, and what the page is.
    fn head(&mut self, inner: Rect, says: &str) -> f32 {
        self.sign(rect(inner.l - 6., inner.t, inner.l + 22., inner.t + 28.), 0xE76B, 12., (What::Back, 0));
        self.big(says, rect(inner.l + 30., inner.t, inner.r, inner.t + 28.), 18., true, self.look.text, Align::Left);
        inner.t + 28.
    }
}

impl Card {
    pub fn new(kind: usize) -> Card {
        Card {
            kind,
            page: 0,
            turned: 0,
            month: 0,
            day: 0,
            typed: if KINDS[kind].0 == "notes" { kept("note.txt").replace("\r\n", "\n") } else { String::new() },
            line: Field::of(KINDS[kind].0 == "notes"),
            draft: None,
            typing: if KINDS[kind].0 == "notes" { Typing::Note } else { Typing::Nothing },
            scroll: 0.,
            most: 0.,
            rows: HashMap::new(),
            stepped: 0,
            pulled: None,
            follow: false,
            apps: Vec::new(),
            picture: None,
            zones: Vec::new(),
            hot: None,
            moves: false,
            grown: false,
        }
    }

    pub fn name(&self) -> &'static str {
        KINDS[self.kind].0
    }

    /// How it stands, for the tests.
    /// Whether what it shows now has more to it, for which it can grow.
    pub fn grows(&self) -> bool {
        self.name() == "sky" || self.name() == "pc" && self.page > 0
    }

    pub fn told(&self) -> String {
        format!("grown {} page {} month {} day {} typing {:?} scroll {}", self.grown as u8, self.page, self.month, self.day, self.typing, self.scroll)
    }

    /// The pictures belong to a drawing that is gone.
    pub fn lost(&mut self) {
        self.picture = None;
    }

    /// It grows now: what comes with that comes softly.
    pub fn opened(&mut self) {
        if self.name() == "sky" {
            self.turned = ticks();
        }
    }

    fn turn(&mut self, page: usize) {
        (self.page, self.turned, self.scroll) = (page, ticks(), 0.);
    }

    /// How often it changes by itself, in thousandths of a second.
    pub fn pace(&self) -> u32 {
        match self.name() {
            "stopwatch" if timer::counted().1 => 60,
            "timer" if timer::rang() => 60,
            // Often enough that a second changes here as it changes in the notch.
            "timer" if timer::end().is_some() && !timer::paused() => 200,
            _ => 1000,
        }
    }

    // ------------------------------------------------------------ drawing

    /// Draws it into a room this wide and tall. `keys`: the keyboard is here. True: something still moves.
    pub fn paint(&mut self, c: &Canvas, look: &Look, w: f32, h: f32, text: f32, corner: f32, keys: bool) -> bool {
        let whole = rect(0., 0., w, h);
        let inner = whole.inset(PAD, PAD);
        let mut p = Pen { c, look, words: text, least: 11. / c.size_now().max(0.3), hot: self.hot, zones: Vec::new() };
        let turning = rules::ease(ticks().saturating_sub(self.turned) as f32 / TURN);
        let begun = c.faint(turning);
        let mut moves = turning < 1.;
        match self.name() {
            "clock" => self.clock(&mut p, whole, inner),
            "calendar" if self.day != 0 => self.one_day(&mut p, inner, keys),
            "calendar" => self.calendar(&mut p, inner),
            "weather" => self.weather(&mut p, whole, inner, keys),
            "song" => self.song(&mut p, whole, corner),
            "pc" => self.pc(&mut p, inner),
            "todo" => moves |= self.todo(&mut p, inner, keys),
            "timer" => self.timer(&mut p, inner, keys),
            "stopwatch" => self.stopwatch(&mut p, inner),
            "world" if self.page == 1 => self.cities(&mut p, inner),
            "world" => {
                self.world(&mut p, inner);
                p.zone(whole, (What::Face, 0));
            }
            "notes" => self.notes(&mut p, whole, inner, keys),
            "prayer" => self.prayer(&mut p, inner, keys),
            "sky" => self.sky(&mut p, whole, rect(inner.l, inner.t, inner.r, WIDE / 2. - PAD)),
            "cells" => self.cells(&mut p, whole, inner),
            _ => self.photo(&mut p, whole, corner),
        }
        c.whole_again(begun);
        self.zones = p.zones;
        moves
    }

    /// How a screen reader calls what can be pressed here, where the words on it don't say enough.
    pub fn spoken(&self, hit: Hit, part: &mut crate::speak::Part) {
        use crate::speak::Kind;
        let name = words::said(KINDS[self.kind].1).into_owned();
        let (what, n) = hit;
        let known = match what {
            // The card itself is called by what it is and says what stands on it.
            What::Face | What::Player | What::Note | What::Sky | What::Cells | What::Photo => {
                let says = std::mem::take(&mut part.name);
                part.name = if says.is_empty() || says == name { name } else { format!("{name}, {says}") };
                return;
            }
            What::Back => "Back",
            What::Months => ["Previous month", "Next month"][n.min(1)],
            What::Key => ["Previous", "Play", "Next"][n.min(2)],
            What::Seek => {
                part.kind = Kind::Slider;
                "Position"
            }
            What::Add => {
                part.kind = Kind::Line;
                return;
            }
            What::Ring => {
                let thing = lists::things().into_iter().find(|t| t.line == n);
                part.kind = Kind::Switch;
                part.on = thing.as_ref().is_some_and(|t| t.done);
                part.name = thing.map(|t| t.words).unwrap_or_default();
                return;
            }
            // Pulling a line to another place needs the mouse.
            What::Grip => "",
            What::Off | What::Unquick => "Remove",
            What::Newquick => "Add",
            What::Length => "Set the time",
            What::More if part.name.is_empty() => "Longer",
            What::Less => "Shorter",
            What::Stop if part.name.is_empty() => "Stop",
            _ => return,
        };
        part.name = known.into();
    }

    fn clock(&mut self, p: &mut Pen, whole: Rect, inner: Rect) {
        if self.page == 1 {
            self.world(p, inner);
            return p.zone(whole, (What::Face, 0));
        }
        let (time, _) = crate::bar::clock_now(false);
        let now = unsafe { GetLocalTime() };
        // The figures large, what comes after them (AM, PM) small beside.
        let (figures, rest) = time.split_once(' ').map_or((time.as_str(), ""), |(a, b)| (a, b));
        let side = if rest.is_empty() { 0. } else { 44. };
        p.big(figures, rect(inner.l, inner.t - 4., inner.r - side, inner.t + 84.), 72., true, p.look.text, Align::Left);
        if side > 0. {
            p.big(rest, rect(inner.r - side, inner.t, inner.r, inner.t + 28.), 18., true, p.look.dim, Align::Right);
        }
        let date = format!("{}{} {} {}", words::said(DAYS[now.wDayOfWeek.min(6) as usize]), words::comma(), now.wDay, words::said(MONTHS[now.wMonth.clamp(1, 12) as usize - 1]));
        p.big(&date, rect(inner.l + 2., inner.b - 32., inner.r - 44., inner.b), 18., false, p.look.dim, Align::Left);
        p.sign(rect(inner.r - 24., inner.b - 32., inner.r + 8., inner.b), 0xE916, 16., (What::Timer, 0));
        p.zone(whole, (What::Face, 1));
    }

    /// The clocks of three towns, and how many days they are ahead or behind.
    fn world(&mut self, p: &mut Pen, inner: Rect) {
        let all = zones();
        let each = inner.h() / 3.;
        let top = inner.t + (inner.h() - each * all.len() as f32) / 2.;
        let here = unsafe { GetLocalTime() };
        for (n, town) in all.iter().enumerate() {
            let row = rect(inner.l, top + n as f32 * each, inner.r, top + (n + 1) as f32 * each);
            let Some(at) = crate::bar::world_at(town) else { continue };
            let days = crate::panel::day_number(at.wYear as i64, at.wMonth as i64, at.wDay as i64) - crate::panel::day_number(here.wYear as i64, here.wMonth as i64, here.wDay as i64);
            p.big(town, rect(row.l, row.t, row.l + 128., row.b), 17., true, p.look.text, Align::Left);
            p.small(if days > 0 { "Tomorrow" } else if days < 0 { "Yesterday" } else { "" }, rect(row.l + 132., row.t, row.l + 204., row.b), p.look.dim, Align::Left);
            p.big(&crate::bar::time_said(at.wHour as u32 * 60 + at.wMinute as u32), rect(row.r - 92., row.t, row.r, row.b), 20., false, p.look.text, Align::Right);
        }
    }

    /// The towns to choose from for the clocks.
    fn cities(&mut self, p: &mut Pen, inner: Rect) {
        let top = p.head(inner, "Cities") + 10.;
        let (across, chosen) = (4, zones());
        let (wide, tall) = ((inner.w() - 6. * 3.) / 4., (inner.b - top - 12.) / 3.);
        for (n, (town, _)) in WORLD.iter().enumerate() {
            let at = rect(inner.l + (n % across) as f32 * (wide + 6.), top + (n / across) as f32 * (tall + 6.), 0., 0.);
            let chip = rect(at.l, at.t, at.l + wide, at.t + tall);
            p.chip(chip, town, chosen.contains(town), (What::Zone, n));
        }
    }

    fn shown_month(&self) -> (i64, i64) {
        let now = unsafe { GetLocalTime() };
        let months = now.wYear as i64 * 12 + now.wMonth as i64 - 1 + self.month as i64;
        (months.div_euclid(12), months.rem_euclid(12) + 1)
    }

    fn calendar(&mut self, p: &mut Pen, inner: Rect) {
        let (year, month) = self.shown_month();
        let first = crate::panel::day_number(year, month, 1);
        let next = if month == 12 { crate::panel::day_number(year + 1, 1, 1) } else { crate::panel::day_number(year, month + 1, 1) };
        let begins = crate::system::week_begins() as usize;
        let (days, today, lead) = ((next - first) as usize, today(), (week_day(first) + 7 - begins) % 7);
        let says = format!("{} {year}", words::said(MONTHS[month as usize - 1]));
        // The name of the month brings back this one.
        let name = rect(inner.l, inner.t - 2., inner.r - 72., inner.t + 28.);
        p.big(&says, name, 20., true, if p.over((What::Now, 0)) && self.month != 0 { p.look.accent_text } else { p.look.text }, Align::Left);
        p.zone(name, (What::Now, 0));
        p.sign(rect(inner.r - 64., inner.t - 2., inner.r - 34., inner.t + 28.), 0xE76B, 12., (What::Months, 0));
        p.sign(rect(inner.r - 28., inner.t - 2., inner.r + 2., inner.t + 28.), 0xE76C, 12., (What::Months, 1));
        let (cell, top) = (inner.w() / 7., inner.t + 38.);
        for n in 0..7 {
            p.small(SHORT[(n + begins) % 7], rect(inner.l + n as f32 * cell, top, inner.l + (n + 1) as f32 * cell, top + 24.), p.look.dim, Align::Center);
        }
        let taken = lists::days_of(&format!("{year}-{month:02}-"));
        let each = ((inner.b - top - 28.) / ((lead + days) as f32 / 7.).ceil()).min(44.);
        for d in 0..days {
            let at = lead + d;
            let c = rect(inner.l + (at % 7) as f32 * cell, top + 28. + (at / 7) as f32 * each, inner.l + (at % 7 + 1) as f32 * cell, top + 28. + (at / 7 + 1) as f32 * each);
            let (now, hit) = (first + d as i64 == today, (What::Day, d + 1));
            let half = (each.min(cell) / 2. - 1.).min(18.);
            let (cx, cy) = ((c.l + c.r) / 2., (c.t + c.b) / 2.);
            let ring = rect(cx - half, cy - half, cx + half, cy + half);
            if now {
                p.c.fill(ring, p.look.accent, p.round(half));
            } else if p.over(hit) {
                p.c.fill(ring, p.look.hover, p.round(half));
            }
            let ink = if now { p.look.on_accent } else { p.look.text };
            p.c.text_in(&(d + 1).to_string(), rect(c.l, cy - 14., c.r, cy + 10.), if now { Font::Strong } else { Font::Body }, ink, Align::Center, false);
            if taken.contains(&(d as u32 + 1)) {
                p.c.circle(dot(cx, cy + half - 6.), 2., if now { p.look.on_accent } else { p.look.accent_text });
            }
            p.zone(c, hit);
        }
    }

    /// What is written down for one day, and a line for more.
    fn one_day(&mut self, p: &mut Pen, inner: Rect, keys: bool) {
        let (_, m, d) = crate::panel::day_of(self.day);
        let top = p.head(inner, &format!("{}, {d} {}", words::said(DAYS[week_day(self.day)]), words::said(MONTHS[m as usize - 1]))) + 14.;
        let field = self.entry(p, inner, keys, Typing::Entry, &words::with("Add something, such as {} Call", &[&crate::bar::time_said(870)]));
        let all = lists::on_day(&crate::sheet::day_name(self.day));
        if all.is_empty() {
            p.small("Nothing on this day", rect(inner.l, top, inner.r, top + ROW), p.look.dim, Align::Left);
        }
        let room = rect(inner.l - 8., top, inner.r + 8., field.t - 8.);
        self.most = (all.len() as f32 * ROW - room.h()).max(0.);
        self.scroll = self.scroll.min(self.most);
        p.c.push(room);
        for (n, (line, words)) in all.iter().enumerate() {
            let y = top + n as f32 * ROW - self.scroll;
            let row = rect(room.l, y, room.r, y + ROW);
            if row.b < room.t || row.t > room.b {
                continue;
            }
            let hit = (What::Off, *line);
            let on = p.over(hit) || p.over((What::App, *line));
            if on {
                p.c.fill(row, p.look.hover, p.round(10.));
                p.sign(rect(row.r - 32., row.t + 3., row.r - 4., row.b - 3.), 0xE711, 10., hit);
            }
            let words = match lists::time_of(words) {
                Some((at, rest)) => format!("{}  {rest}", crate::bar::time_said(at)),
                None => words.clone(),
            };
            p.c.text(&words, rect(inner.l, row.t, row.r - if on { 36. } else { 8. }, row.b), Font::Body, p.look.text);
            p.zone(row, (What::App, *line));
        }
        p.c.pop();
    }

    /// The line at the foot of a card where something new is typed.
    fn entry(&mut self, p: &mut Pen, inner: Rect, keys: bool, what: Typing, hint: &str) -> Rect {
        let field = rect(inner.l, inner.b - 36., inner.r, inner.b);
        self.typing_line(p, field, keys && self.typing == what, hint, Font::Body);
        p.c.icon(0xE710, rect(field.l + 4., field.t, field.l + 32., field.b), 12., p.look.dim);
        p.zone(field, (What::Add, 0));
        field
    }

    fn typing_line(&mut self, p: &Pen, field: Rect, here: bool, hint: &str, font: Font) {
        p.c.fill(field, alpha(p.look.text, if p.over((What::Add, 0)) || here { 0.13 } else { 0.08 }), p.round(10.));
        if here {
            p.c.stroke(field.inset(0.75, 0.75), p.look.accent_edge, p.round(10.), 1.5);
        }
        let room = rect(field.l + 36., field.t, field.r - 10., field.b);
        p.c.push(field);
        if here {
            let typed = self.typed.clone();
            self.line.draw(p.c, &typed, hint, room, font, p.look);
        } else {
            match &self.draft {
                Some((_, begun)) => p.c.text(begun, room, font, p.look.text),
                None => p.c.text(hint, room, font, p.look.dim),
            }
        }
        p.c.pop();
    }

    fn weather(&mut self, p: &mut Pen, whole: Rect, inner: Rect, keys: bool) {
        let glance = crate::bar::glance().unwrap_or_default();
        let w = &glance.weather;
        if self.page == 3 {
            return self.towns(p, inner, keys);
        }
        if glance.town.is_empty() {
            return self.choose(p, inner, 0xE753, "Weather");
        }
        if w.town.is_empty() {
            p.c.icon(0xE753, rect(inner.l, inner.t, inner.l + 56., inner.t + 56.), 40., p.look.dim);
            p.big(&glance.town, rect(inner.l + 72., inner.t, inner.r, inner.t + 56.), 22., true, p.look.text, Align::Left);
            p.small("Weather loads when you're online", rect(inner.l, inner.b - 32., inner.r - 90., inner.b), p.look.dim, Align::Left);
            p.button(rect(inner.r - 82., inner.b - 34., inner.r, inner.b), "City", false, (What::City, 0));
            return;
        }
        match self.page {
            1 | 2 => {
                let hours = self.page == 1;
                let few: Vec<(String, f32, Option<f32>, u32, f32)> = if hours {
                    // Every third hour, so that a card reaches over most of a day.
                    // What was read some hours ago begins with the hour it is now, and "now" is what the first page says.
                    let gone = w.gone();
                    w.hours.iter().skip(gone).step_by(3).take(5).enumerate().map(|(n, h)| if n == 0 && gone == 0 { ("Now".into(), w.degrees, None, w.code, h.3) } else { (crate::bar::time_said(h.0 * 60).replace(":00", ""), h.1, None, h.2, h.3) }).collect()
                } else {
                    let day = today();
                    w.days.iter().enumerate().take(5).map(|(n, d)| (if n == 0 { "Today".to_string() } else { words::said(DAYS[week_day(day + n as i64)]).chars().take(if words::arabic() { 12 } else { 3 }).collect() }, d.0, Some(d.1), d.2, w.rains.get(n).copied().unwrap_or(0.))).collect()
                };
                let room = rect(inner.l - 4., inner.t, inner.r - 8., inner.b);
                let each = room.w() / few.len().max(1) as f32;
                for (n, (name, warm, cold, code, rain)) in few.iter().enumerate() {
                    let c = rect(room.l + n as f32 * each, room.t, room.l + (n + 1) as f32 * each, room.b);
                    p.small(name, rect(c.l, c.t, c.r, c.t + 22.), p.look.dim, Align::Center);
                    p.c.icon(crate::weather::sky(*code).1, rect(c.l, c.t + 26., c.r, c.t + 56.), 22., p.look.text);
                    p.big(&format!("{warm:.0}°"), rect(c.l, c.t + 60., c.r, c.t + 86.), 18., true, p.look.text, Align::Center);
                    match cold {
                        Some(cold) => p.big(&format!("{cold:.0}°"), rect(c.l, c.t + 86., c.r, c.t + 108.), 15., false, p.look.dim, Align::Center),
                        None => p.small(&if *rain >= 5. { format!("{rain:.0}%") } else { String::new() }, rect(c.l, c.t + 86., c.r, c.t + 108.), p.look.accent_text, Align::Center),
                    }
                }
            }
            _ => {
                let (sky, sign) = crate::weather::sky(w.code);
                p.big(&format!("{:.0}°", w.degrees), rect(inner.l, inner.t - 4., inner.r - 84., inner.t + 84.), 72., true, p.look.text, Align::Left);
                p.c.icon(sign, rect(inner.r - 56., inner.t, inner.r + 2., inner.t + 72.), 48., p.look.text);
                // The town is a button of its own: it can be changed right here.
                let wide = (p.c.measure(&glance.town, Font::Body) + 36.).min(150.);
                let town = rect(inner.r + 6. - wide, inner.b - 32., inner.r + 6., inner.b);
                p.big(sky, rect(inner.l + 2., inner.b - 32., town.l - 8., inner.b), 18., false, p.look.dim, Align::Left);
                if p.over((What::City, 0)) {
                    p.c.fill(town, p.look.hover, p.round(10.));
                }
                p.c.icon(0xE707, rect(town.l + 4., town.t, town.l + 26., town.b), 13., p.look.dim);
                p.small(&glance.town, rect(town.l + 28., town.t, town.r - 6., town.b), p.look.dim, Align::Left);
                p.zone(town, (What::City, 0));
            }
        }
        // Which of the three pages this is.
        for n in 0..3 {
            let on = n == self.page;
            p.c.circle(dot(whole.r - 10., (whole.t + whole.b) / 2. + (n as f32 - 1.) * 10.), if on { 3. } else { 2.5 }, if on { p.look.text } else { alpha(p.look.text, 0.3) });
        }
        p.zone(whole, (What::Face, 0));
    }

    /// Nothing can be shown before a town is known.
    fn choose(&mut self, p: &mut Pen, inner: Rect, sign: u16, name: &str) {
        p.c.icon(sign, rect(inner.l, inner.t, inner.l + 56., inner.t + 56.), 40., p.look.dim);
        p.big(name, rect(inner.l + 72., inner.t, inner.r, inner.t + 56.), 22., true, p.look.text, Align::Left);
        p.button(rect(inner.l, inner.b - 40., inner.r, inner.b), "Choose a city", true, (What::City, 0));
    }

    fn towns(&mut self, p: &mut Pen, inner: Rect, keys: bool) {
        let head = rect(inner.l, inner.t, inner.r, inner.t + 34.);
        p.sign(rect(head.l - 6., head.t + 3., head.l + 22., head.b - 3.), 0xE76B, 12., (What::Back, 0));
        let field = rect(head.l + 30., head.t, head.r, head.b);
        self.typing_line(p, field, keys && self.typing == Typing::City, "Type a city", Font::Body);
        p.c.icon(0xE721, rect(field.l + 4., field.t, field.l + 32., field.b), 13., p.look.dim);
        p.zone(field, (What::Add, 0));
        let (wide, top) = ((inner.w() - 16.) / 3., head.b + 10.);
        let tall = (inner.b - top - 8.) / 2.;
        let town = Settings::load().town;
        for (n, name) in crate::weather::towns().iter().take(6).enumerate() {
            let (x, y) = (inner.l + (n % 3) as f32 * (wide + 8.), top + (n / 3) as f32 * (tall + 8.));
            p.chip(rect(x, y, x + wide, y + tall), name, *name == town, (What::Town, n));
        }
    }

    fn song(&mut self, p: &mut Pen, whole: Rect, corner: f32) {
        // The cover keeps the same room on three sides and rounds with the card.
        const EDGE: f32 = 16.;
        let art = rect(EDGE, EDGE, whole.h() - EDGE, whole.b - EDGE);
        let round = p.round(rules::inner(corner, EDGE));
        let (x, r) = (art.r + EDGE, whole.r - EDGE);
        let Some(song) = crate::bar::glance().unwrap_or_default().song else {
            self.picture = None;
            p.c.fill(art, alpha(p.look.text, 0.08), round);
            p.c.icon(0xE8D6, art, 40., p.look.dim);
            p.big("Nothing playing", rect(x, art.t + 4., r, art.t + 40.), 17., true, p.look.text, Align::Left);
            return p.button(rect(x, art.b - 40., r, art.b), "Open player", false, (What::Player, 0));
        };
        // By the cover itself, not by the song: the name comes first, and until its cover is here the old one still is.
        let turn = crate::bar::cover_now().to_string();
        if self.picture.as_ref().is_none_or(|c| c.0 != turn) {
            self.picture = crate::bar::cover().and_then(|b| p.c.bitmap(&b)).map(|b| (turn, b));
        }
        match &self.picture {
            Some((_, cover)) => p.c.picture(cover, art, round, if p.over((What::Player, 0)) { 0.88 } else { 1. }),
            None => {
                p.c.fill(art, alpha(p.look.text, if p.over((What::Player, 0)) { 0.13 } else { 0.08 }), round);
                p.c.icon(0xE8D6, art, 40., p.look.dim);
            }
        }
        p.zone(art, (What::Player, 0));
        p.big(&song.title, rect(x, art.t, r, art.t + 26.), 18., true, p.look.text, Align::Left);
        p.big(&song.artist, rect(x, art.t + 26., r, art.t + 48.), 14.5, false, p.look.dim, Align::Left);
        let step = (r - x - 40.) / 2.;
        for (n, sign) in [0xE892u16, if song.playing { 0xE769 } else { 0xE768 }, 0xE893].into_iter().enumerate() {
            let b = rect(x + n as f32 * step, art.t + 62., x + n as f32 * step + 40., art.t + 102.);
            let hit = (What::Key, n);
            if p.over(hit) {
                p.c.fill(b, p.look.hover, p.round(20.));
            }
            p.c.icon(sign, b, if n == 1 { 24. } else { 17. }, p.look.text);
            p.zone(b, hit);
        }
        // Where the song is: a press on the line goes there.
        let (long, at) = (crate::media::length(), crate::media::place());
        if long > 0 {
            let more = if p.over((What::Seek, 0)) { 3. } else { 2. };
            let y = art.b - 8.;
            p.bar(rect(x, y - more, r, y + more), at as f32 / long as f32, p.look.accent);
            p.zone(rect(x, y - 12., r, y + 8.), (What::Seek, 0));
        }
    }

    fn pc(&mut self, p: &mut Pen, inner: Rect) {
        let now = crate::bar::glance().unwrap_or_default().now;
        if self.page > 0 {
            let memory = self.page == 2;
            let top = p.head(inner, if memory { "RAM" } else { "CPU" });
            p.big(&format!("{}%", if memory { now.memory } else { now.processor }), rect(inner.r - 80., inner.t, inner.r, inner.t + 28.), 18., false, p.look.dim, Align::Right);
            self.read_apps();
            let mut apps = self.apps.clone();
            apps.sort_by(|a, b| if memory { b.memory.cmp(&a.memory) } else { b.cpu.total_cmp(&a.cpu) });
            // Three on the usual card, as many as there is room for on one that has grown.
            let each = (WIDE / 2. - 2. * PAD - 32.) / 3. + (inner.b - top - 100.).max(0.) * 0.0163;
            let room = (((inner.b - top - 4.) / each + 0.05) as usize).max(3);
            if apps.is_empty() {
                p.small("Loading…", rect(inner.l, top + 4., inner.r, top + 4. + each), p.look.dim, Align::Left);
            }
            for (n, app) in apps.iter().take(room).enumerate() {
                let row = rect(inner.l - 8., top + 4. + n as f32 * each, inner.r + 8., top + 4. + (n + 1) as f32 * each);
                if p.over((What::App, n)) {
                    p.c.fill(row, p.look.hover, p.round(10.));
                }
                p.c.text(&app.name, rect(inner.l, row.t, inner.r - 84., row.b), Font::Body, p.look.text);
                p.small(&if memory { crate::procs::size(app.memory) } else { format!("{:.0}%", app.cpu) }, rect(inner.r - 80., row.t, inner.r, row.b), p.look.dim, Align::Right);
                p.zone(row, (What::App, n));
            }
            return;
        }
        let mut lines = vec![("CPU", now.processor), ("RAM", now.memory)];
        if let Some(b) = now.battery {
            lines.push(("Battery", b));
        }
        let each = inner.h() / lines.len() as f32;
        for (n, (name, part)) in lines.iter().enumerate() {
            let row = rect(inner.l - 8., inner.t + n as f32 * each + 2., inner.r + 8., inner.t + (n + 1) as f32 * each - 2.);
            let (battery, hit) = (*name == "Battery", (What::Page, n + 1));
            if p.over(hit) {
                p.c.fill(row, p.look.hover, p.round(12.));
            }
            let mid = (row.t + row.b) / 2.;
            p.big(name, rect(inner.l, row.t, inner.l + 80., row.b), 17., true, p.look.text, Align::Left);
            p.big(&format!("{part}%"), rect(inner.r - 58., row.t, inner.r, row.b), 17., false, p.look.dim, Align::Right);
            let warm = !battery && *part > 90 || battery && *part < 15;
            p.bar(rect(inner.l + 84., mid - 4., inner.r - 66., mid + 4.), *part as f32 / 100., if warm { p.look.danger } else { p.look.accent });
            p.zone(row, hit);
        }
    }

    /// Asks for the programs on a thread of its own, every two seconds while they are shown.
    fn read_apps(&mut self) {
        let mut all = APPS.lock().unwrap_or_else(|e| e.into_inner());
        if ticks().saturating_sub(all.0) < 6000 {
            self.apps = all.1.clone();
        }
        if !all.2 && ticks().saturating_sub(all.0) > 2000 {
            all.2 = true;
            let (before, at) = (std::mem::take(&mut all.1), all.0);
            drop(all);
            std::thread::spawn(move || {
                let mut passed = ticks().saturating_sub(at);
                let mut first = before;
                // The share of the processor is told by two looks, not too far apart.
                if first.is_empty() || passed > 10_000 {
                    first = crate::procs::look(&[], 0);
                    std::thread::sleep(std::time::Duration::from_millis(500));
                    passed = 500;
                }
                let found = crate::procs::look(&first, passed);
                *APPS.lock().unwrap_or_else(|e| e.into_inner()) = (ticks(), found, false);
            });
        }
    }

    fn todo(&mut self, p: &mut Pen, inner: Rect, keys: bool) -> bool {
        let things = lists::things();
        let (open, done) = (things.iter().filter(|t| !t.done).count(), things.iter().any(|t| t.done));
        p.big("To do", rect(inner.l, inner.t - 2., inner.l + 120., inner.t + 28.), 20., true, p.look.text, Align::Left);
        p.big(&open.to_string(), rect(inner.r - 40., inner.t - 2., inner.r, inner.t + 28.), 18., false, p.look.dim, Align::Right);
        if done {
            let wide = p.c.measure("Clear completed", Font::Body) + 16.;
            let clear = rect(inner.r - 40. - wide, inner.t - 1., inner.r - 40., inner.t + 27.);
            if p.over((What::Clear, 0)) {
                p.c.fill(clear, p.look.hover, p.round(10.));
            }
            p.c.text_in("Clear completed", clear, Font::Body, p.look.accent_text, Align::Center, false);
            p.zone(clear, (What::Clear, 0));
        }
        let field = self.entry(p, inner, keys, Typing::Task, "Add a task");
        let mut room = rect(inner.l - 8., inner.t + 38., inner.r + 8., field.t - 8.);
        // With more of them than there is room for, whole rows are seen, and a thin line at the side says that more follow.
        let more = things.len() as f32 * ROW > room.h() + 1.;
        if more {
            room.b = room.t + (room.h() / ROW).floor().max(1.) * ROW;
        }
        if things.is_empty() {
            p.small("Nothing to do", rect(inner.l, room.t, inner.r, room.t + ROW), p.look.dim, Align::Left);
        }
        self.most = (things.len() as f32 * ROW - room.h()).max(0.);
        self.scroll = self.scroll.between(0., self.most);
        let passed = ticks().saturating_sub(self.stepped).min(40) as f32;
        self.stepped = ticks();
        // The one that is pulled takes the place it is over; the others make way.
        let mut order: Vec<usize> = (0..things.len()).collect();
        if let Some((line, _, y)) = self.pulled
            && let Some(at) = things.iter().position(|t| t.line == line)
        {
            let to = (((y - room.t + self.scroll) / ROW).round().max(0.) as usize).min(open.saturating_sub(1));
            order.remove(at);
            order.insert(to, at);
        }
        // The one just crossed out goes below the others in a moment.
        let mut moves = things.iter().any(|t| t.done && lists::crossed(&t.words) < 500);
        self.rows.retain(|w, _| things.iter().any(|t| t.words == *w));
        p.c.push(room);
        let mut held = None;
        for (place, &n) in order.iter().enumerate() {
            let thing = &things[n];
            let aim = place as f32 * ROW;
            let at = self.rows.entry(thing.words.clone()).or_insert((aim, 0.));
            if rules::still() { *at = (aim, 0.) } else { *at = rules::glide(at.0, at.1, aim, passed) }
            if (at.0 - aim).abs() < 0.3 && at.1.abs() < 0.01 { *at = (aim, 0.) } else { moves = true }
            let y = room.t + at.0 - self.scroll;
            if self.pulled.is_some_and(|f| f.0 == thing.line) {
                held = Some((n, self.pulled.unwrap().2));
            } else if y + ROW > room.t && y < room.b {
                self.task(p, room, thing, y, keys, false);
            }
        }
        if let Some((n, y)) = held {
            let y = y.between(room.t, room.b - ROW);
            self.rows.insert(things[n].words.clone(), (y - room.t + self.scroll, 0.));
            self.task(p, room, &things[n], y, keys, true);
        }
        p.c.pop();
        if more {
            let long = (room.h() * room.h() / (things.len() as f32 * ROW)).max(18.);
            let y = room.t + (room.h() - long) * (self.scroll / self.most.max(1.)).clamp(0., 1.);
            p.c.fill(rect(room.r + 3., y, room.r + 6., y + long), alpha(p.look.text, 0.35), p.round(1.5));
        }
        moves
    }

    fn task(&mut self, p: &mut Pen, room: Rect, thing: &lists::Thing, y: f32, keys: bool, held: bool) {
        let row = rect(room.l, y, room.r, y + ROW);
        let line = thing.line;
        let on = held || [What::Ring, What::Words, What::Grip, What::Off].iter().any(|w| p.over((*w, line)));
        let writes = keys && self.typing == Typing::Reword(line);
        if on || writes {
            p.c.fill(row, if held { p.look.selected } else { p.look.hover }, p.round(10.));
        }
        // A ring to press when it is done; under the mouse it shows the tick it will get.
        let ring = rect(row.l + 8., row.t + 8., row.l + 26., row.b - 8.);
        let over = p.over((What::Ring, line));
        if thing.done {
            p.c.fill(ring, p.look.accent, p.round(9.));
        } else {
            p.c.stroke(ring, if over { p.look.accent_text } else { p.look.dim }, p.round(9.), 1.5);
        }
        if thing.done || over {
            p.c.icon(0xE73E, ring, 10., if thing.done { p.look.on_accent } else { p.look.text });
        }
        let words = rect(ring.r + 10., row.t, row.r - if on { 64. } else { 8. }, row.b);
        if writes {
            let typed = self.typed.clone();
            self.line.draw(p.c, &typed, "", words, Font::Body, p.look);
        } else {
            p.c.crossed(&thing.words, words, Font::Body, p.look, thing.done, lists::crossed(&thing.words));
        }
        // What is out of the room is not pressed either.
        if row.t < room.t - ROW / 2. || row.b > room.b + ROW / 2. {
            return;
        }
        if on {
            if !thing.done {
                p.c.icon(0xE76F, rect(row.r - 60., row.t, row.r - 34., row.b), 12., p.look.dim);
                p.zone(rect(row.r - 62., row.t, row.r - 34., row.b), (What::Grip, line));
            }
            p.sign(rect(row.r - 32., row.t + 3., row.r - 4., row.b - 3.), 0xE711, 10., (What::Off, line));
        }
        p.zone(rect(row.l, row.t, ring.r + 6., row.b), (What::Ring, line));
        p.zone(rect(ring.r + 6., row.t, row.r, row.b), (What::Words, line));
    }

    fn timer(&mut self, p: &mut Pen, inner: Rect, keys: bool) {
        let (look, end, paused, rang) = (p.look, timer::end(), timer::paused(), timer::rang());
        let runs = end.is_some();
        let whole = timer::whole();
        let left = end.map_or(whole, |e| e.saturating_sub(ticks()));
        let mid = dot(inner.l + 64., (inner.t + inner.b) / 2.);
        let (radius, thick) = (59., 8.);
        p.c.arc(mid, radius, 1., alpha(look.text, 0.12), thick);
        if rang {
            // It breathes until somebody answers.
            let breath = if rules::still() { 1. } else { 0.65 + 0.35 * (ticks() as f32 / 260.).sin() };
            p.c.arc(mid, radius, 1., alpha(look.accent, breath), thick);
        } else {
            p.c.arc(mid, radius, left as f32 / whole.max(1) as f32, if paused { look.dim } else { look.accent }, thick);
        }
        let figures = rect(mid.x - 48., mid.y - 20., mid.x + 48., mid.y + 20.);
        // Each part of the time by itself: the wheel over it, or the arrows above and under it, change only that one.
        let shown = left.div_ceil(1000) * 1000;
        let mut units = timer::units(shown).to_vec();
        if p.c.mirrored() {
            units.reverse();
        }
        let part = |n: usize| {
            let (wide, half) = (if units.len() == 3 { 26. } else { 40. }, (units.len() - 1) as f32 / 2.);
            let x = mid.x + (n as f32 - half) * wide;
            rect(x - wide / 2., figures.t, x + wide / 2., figures.b)
        };
        if keys && self.typing == Typing::Length {
            let typed = self.typed.clone();
            let wide = p.c.measure(if typed.is_empty() { "10:00" } else { &typed }, Font::Title).min(88.);
            let room = rect(mid.x - wide / 2., figures.t, mid.x + wide / 2. + 8., figures.b);
            self.line.draw(p.c, &typed, "10:00", room, Font::Title, look);
        } else {
            for (n, unit) in units.iter().enumerate().filter(|_| !runs && !rang) {
                let (r, hit) = (part(n), (What::Length, *unit as usize));
                let (up, down) = ((What::More, *unit as usize), (What::Less, *unit as usize));
                if p.over(hit) || p.over(up) || p.over(down) {
                    p.c.fill(r, look.hover, p.round(10.));
                }
                for (hit, sign, at) in [(up, 0xE70Eu16, rect(r.l, r.t - 20., r.r, r.t)), (down, 0xE70D, rect(r.l, r.b, r.r, r.b + 20.))] {
                    p.c.icon(sign, at, 10., if p.over(hit) { look.text } else { look.dim });
                    p.zone(at, hit);
                }
                p.zone(r, hit);
            }
            p.big(&if rang { "Time's up".to_string() } else { timer::said(left.div_ceil(1000)) }, figures.inset(4., 0.), if rang { 19. } else { 30. }, true, look.text, Align::Center);
        }
        let (x, r) = (inner.l + 148., inner.r);
        let rows = [(inner.t, 32.), (inner.t + 44., 32.), (inner.b - 40., 40.)];
        let half = (r - x - 8.) / 2.;
        let place = |row: usize, n: usize| rect(x + n as f32 * (half + 8.), rows[row].0, x + n as f32 * (half + 8.) + half, rows[row].0 + rows[row].1);
        if rang {
            p.big("Timer", rect(x, rows[0].0, r, rows[0].0 + 32.), 18., true, look.text, Align::Left);
            p.button(rect(x, rows[1].0, r, rows[1].0 + 32.), "+5 min", false, (What::More, 5));
            p.button(rect(x, rows[2].0, r, inner.b), "Dismiss", true, (What::Stop, 0));
        } else if runs {
            let says = if paused {
                "Paused".to_string()
            } else {
                let now = unsafe { GetLocalTime() };
                let at = now.wHour as u64 * 3600 + now.wMinute as u64 * 60 + now.wSecond as u64 + left / 1000;
                words::with("Ends {}", &[&crate::bar::time_said((at / 60 % 1440) as u32)])
            };
            p.big(&says, rect(x, rows[0].0, r, rows[0].0 + 32.), 17., false, look.dim, Align::Left);
            p.button(place(1, 0), "+1 min", false, (What::More, 1));
            p.button(place(1, 1), "+5 min", false, (What::More, 5));
            let stop = rect(r - 40., rows[2].0, r, inner.b);
            p.button(rect(x, rows[2].0, stop.l - 8., inner.b), if paused { "Resume" } else { "Pause" }, true, (What::Start, 0));
            p.button(stop, "", false, (What::Stop, 0));
            p.c.icon(0xE711, stop, 13., look.text);
        } else {
            // The person's own lengths, and after them the place for one more.
            let each = (r - x - 16.) / 3.;
            let slot = |n: usize| rect(x + (n % 3) as f32 * (each + 8.), rows[n / 3].0, x + (n % 3) as f32 * (each + 8.) + each, rows[n / 3].0 + 32.);
            let quick = timer::quick();
            for (n, q) in quick.iter().enumerate() {
                let (chip, off) = (slot(n), (What::Unquick, n));
                if p.over((What::Quick, n)) || p.over(off) {
                    p.zone(rect(chip.r - 16., chip.t - 4., chip.r + 4., chip.t + 14.), off);
                }
                p.chip(chip, &timer::short(*q), *q == whole, (What::Quick, n));
                if p.over((What::Quick, n)) || p.over(off) {
                    let at = dot(chip.r - 5., chip.t + 5.);
                    p.c.circle(at, 8., if p.over(off) { look.accent } else { look.text });
                    p.c.icon(0xE711, rect(at.x - 8., at.y - 8., at.x + 8., at.y + 8.), 7., if p.over(off) { look.on_accent } else if look.text.r > 0.5 { rgb(0x202020, 1.) } else { rgb(0xFFFFFF, 1.) });
                }
            }
            if quick.len() < timer::QUICKS {
                let (chip, hit) = (slot(quick.len()), (What::Newquick, 0));
                if keys && self.typing == Typing::Quick {
                    p.c.fill(chip, alpha(look.text, 0.08), p.round(10.));
                    p.c.stroke(chip.inset(0.75, 0.75), look.accent_edge, p.round(10.), 1.5);
                    let typed = self.typed.clone();
                    self.line.draw(p.c, &typed, "15", rect(chip.l + 8., chip.t, chip.r - 4., chip.b), Font::Body, look);
                } else {
                    p.chip(chip, "", false, hit);
                    p.c.icon(0xE710, chip, 12., look.text);
                }
            }
            p.button(rect(x, rows[2].0, r, inner.b), "Start", true, (What::Start, 0));
        }
    }

    fn stopwatch(&mut self, p: &mut Pen, inner: Rect) {
        let (ms, runs) = timer::counted();
        let (laps, last) = timer::laps();
        // Every figure keeps its place, so that nothing trembles while it runs.
        let says = timer::tenths(ms);
        let size = if says.len() > 7 { 44. } else { 52. } * p.words.min(1.1);
        let wide = |c: char| if c.is_ascii_digit() { size * 0.57 } else { size * 0.27 };
        // Figures read from the left in every language.
        let mut x = if p.c.mirrored() { inner.r - says.chars().map(wide).sum::<f32>() } else { inner.l };
        for c in says.chars() {
            let wide = wide(c);
            p.c.large(&c.to_string(), p.c.flip(rect(x, inner.t - 4., x + wide, inner.t + 56.)), size, true, p.look.text, Align::Center);
            x += wide;
        }
        if laps > 0 {
            p.small(&words::with("Lap {}  ·  {}", &[&laps.to_string(), &timer::tenths(last)]), rect(inner.l + 2., inner.t + 56., inner.r, inner.t + 80.), p.look.dim, Align::Left);
        }
        let half = (inner.w() - 8.) / 2.;
        let low = inner.b - 40.;
        p.button(rect(inner.l, low, inner.l + if ms > 0 { half } else { inner.w() }, inner.b), if runs { "Pause" } else if ms > 0 { "Resume" } else { "Start" }, true, (What::Start, 1));
        if ms > 0 {
            p.button(rect(inner.r - half, low, inner.r, inner.b), if runs { "Lap" } else { "Reset" }, false, if runs { (What::Lap, 0) } else { (What::Stop, 1) });
        }
    }

    fn notes(&mut self, p: &mut Pen, whole: Rect, inner: Rect, keys: bool) {
        p.c.push(rect(inner.l - 4., inner.t, inner.r + 4., inner.b));
        if self.typed.is_empty() {
            p.c.text("Write a note", rect(inner.l + 4., inner.t, inner.r, inner.t + 24.), Font::Body, p.look.dim);
        }
        let text = Lines::new(p.c, &self.typed, inner.w());
        let tall = text.as_ref().map_or(0., |t| t.tall);
        self.most = (tall + 20. - inner.h()).max(0.);
        if let Some(t) = &text
            && std::mem::take(&mut self.follow)
        {
            let (_, y, high) = t.place(self.line.caret(&self.typed));
            self.scroll = self.scroll.between((y + high + 4. - inner.h()).max(0.), y.max(0.));
        }
        self.scroll = self.scroll.between(0., self.most);
        if let Some(t) = &text {
            let (from, to) = self.line.span(&self.typed);
            let top = inner.t - self.scroll;
            if keys && from != to {
                for r in t.boxes(from, to) {
                    p.c.fill(p.c.flip(rect(inner.l + r.l, top + r.t, inner.l + r.r, top + r.b)), alpha(p.look.accent, 0.38), 3.);
                }
            }
            for part in t.parts.iter().filter(|o| top + o.top < inner.b && top + o.top + o.high > inner.t) {
                p.c.draw(&part.layout, dot(inner.l, top + part.top), p.look.text);
            }
            if keys {
                let (x, y, high) = t.place(self.line.caret(&self.typed));
                p.c.fill(p.c.flip(rect(inner.l + x, top + y + 1., inner.l + x + 1.5, top + y + high - 1.)), p.look.accent, 0.);
            }
        }
        p.c.pop();
        p.zone(whole, (What::Note, 0));
    }

    fn prayer(&mut self, p: &mut Pen, inner: Rect, keys: bool) {
        let glance = crate::bar::glance().unwrap_or_default();
        if self.page == 3 {
            return self.towns(p, inner, keys);
        }
        if glance.town.is_empty() {
            return self.choose(p, inner, 0xE708, "Prayer times");
        }
        let all = &glance.weather.prayers;
        if all.is_empty() {
            p.big(&glance.town, rect(inner.l, inner.t, inner.r, inner.t + 40.), 22., true, p.look.text, Align::Left);
            p.small("Prayer times load when you're online", rect(inner.l, inner.t + 40., inner.r, inner.t + 66.), p.look.dim, Align::Left);
            return p.button(rect(inner.l, inner.b - 40., inner.r, inner.b), "Change city", false, (What::City, 0));
        }
        let now = unsafe { GetLocalTime() };
        let now = now.wHour as i32 * 60 + now.wMinute as i32;
        let minutes = |t: &str| t.split_once(':').and_then(|(h, m)| Some(h.parse::<i32>().ok()? * 60 + m.parse::<i32>().ok()?)).unwrap_or(0);
        let next = all.iter().position(|a| minutes(&a.1) > now).unwrap_or(0);
        let to = (minutes(&all[next].1) - now).rem_euclid(1440) as u32;
        // The next one large on the left, the whole day on the right.
        p.small("Next", rect(inner.l, inner.t, inner.l + 130., inner.t + 24.), p.look.dim, Align::Left);
        p.big(&all[next].0, rect(inner.l, inner.t + 24., inner.l + 130., inner.t + 60.), 26., true, p.look.text, Align::Left);
        p.big(&words::with("in {}", &[&crate::usage::spoken(to)]), rect(inner.l, inner.t + 60., inner.l + 130., inner.t + 86.), 16., false, p.look.dim, Align::Left);
        let town = rect(inner.l - 6., inner.b - 28., inner.l + 124., inner.b + 2.);
        if p.over((What::City, 0)) {
            p.c.fill(town, p.look.hover, p.round(10.));
        }
        p.c.icon(0xE707, rect(town.l + 4., town.t, town.l + 24., town.b), 13., p.look.dim);
        p.small(&glance.town, rect(town.l + 28., town.t, town.r - 6., town.b), p.look.dim, Align::Left);
        p.zone(town, (What::City, 0));
        let (x, each) = (inner.l + 142., inner.h() / all.len().max(1) as f32);
        for (n, (name, time)) in all.iter().enumerate() {
            let row = rect(x, inner.t + n as f32 * each, inner.r, inner.t + (n + 1) as f32 * each);
            if n == next {
                p.c.fill(row, p.look.accent, p.round(8.));
            }
            let (ink, soft) = if n == next { (p.look.on_accent, p.look.on_accent) } else { (p.look.text, p.look.dim) };
            p.small(name, rect(row.l + 10., row.t, row.l + 78., row.b), ink, Align::Left);
            p.small(&crate::bar::hour_said(time), rect(row.r - 76., row.t, row.r - 10., row.b), soft, Align::Right);
        }
    }

    fn sky(&mut self, p: &mut Pen, whole: Rect, inner: Rect) {
        let w = crate::bar::glance().unwrap_or_default().weather;
        let (name, lit) = crate::bar::moon();
        p.c.moon(dot(inner.l + 56., (inner.t + inner.b) / 2.), 56., crate::bar::moon_round());
        let x = inner.l + 132.;
        let sun = !w.sunrise.is_empty();
        let each = inner.h() / if sun { 4. } else { 2. };
        let line = |n: f32| rect(x, inner.t + n * each, inner.r, inner.t + (n + 1.) * each);
        p.big(name, line(0.), 18., true, p.look.text, Align::Left);
        p.big(&words::with("{}% lit", &[&lit.to_string()]), line(1.), 15.5, false, p.look.dim, Align::Left);
        if sun {
            for (n, says, time) in [(2., "Sunrise", &w.sunrise), (3., "Sunset", &w.sunset)] {
                let r = line(n);
                p.big(says, rect(r.l, r.t, r.r - 72., r.b), 15.5, false, p.look.dim, Align::Left);
                p.big(&crate::bar::hour_said(time), rect(r.r - 72., r.t, r.r, r.b), 15.5, true, p.look.text, Align::Right);
            }
        }
        p.zone(whole, (What::Sky, 0));
        if whole.h() < WIDE / 2. + 24. {
            return;
        }
        // Grown: the four phases that come next, each with its day, and the seven nights ahead.
        let below = rect(inner.l, inner.b + 12., inner.r, whole.b - PAD);
        let come = rules::content(ticks().saturating_sub(self.turned), 2);
        p.c.fill(rect(below.l, below.t - 1., below.r, below.t), alpha(p.look.text, 0.12 * come), 0.);
        let mut next = [(0., "New moon"), (0.25, "First quarter"), (0.5, "Full moon"), (0.75, "Last quarter")].map(|(turn, name)| (crate::bar::moon_in(turn), turn, name));
        next.sort_by_key(|n| n.0);
        let each = below.w() / 4.;
        for (n, (days, turn, name)) in next.into_iter().enumerate() {
            let (x, top) = (below.l + n as f32 * each, below.t + 16.);
            p.c.moon(dot(x + each / 2., top + 20.), 20., turn);
            p.big(name, rect(x + 1., top + 46., x + each - 1., top + 64.), 12.5, false, p.look.text, Align::Center);
            let says = match days { 0 => words::said("Tonight").to_string(), 1 => words::said("Tomorrow").to_string(), d => crate::sheet::date_said(d) };
            p.c.text_in(&says, rect(x, top + 63., x + each, top + 81.), Font::Small, p.look.dim, Align::Center, false);
        }
        // The nights end where the card's edge begins, once it is as tall as it gets.
        let (top, each) = ((below.b - 46.).max(below.t + 108.), below.w() / 7.);
        for n in 0..7 {
            let x = below.l + n as f32 * each;
            let turn = (crate::bar::moon_round() + n as f64 / 29.530588).rem_euclid(1.);
            p.c.text_in(&crate::sheet::day_said(n), rect(x, top, x + each, top + 18.), Font::Small, if n == 0 { p.look.text } else { p.look.dim }, Align::Center, false);
            p.c.moon(dot(x + each / 2., top + 35.), 11., turn);
        }
    }

    fn cells(&mut self, p: &mut Pen, whole: Rect, inner: Rect) {
        let mut all = crate::cells::known();
        if let Some(own) = crate::bar::glance().unwrap_or_default().now.battery {
            all.insert(0, crate::cells::Cell { name: "This PC".into(), part: own });
        }
        if all.is_empty() {
            p.big("No batteries found", rect(inner.l, inner.t, inner.r, inner.t + 36.), 19., true, p.look.text, Align::Left);
            p.c.text_in("Bluetooth devices that report their battery show here.", rect(inner.l, inner.t + 38., inner.r, inner.t + 82.), Font::Body, p.look.dim, Align::Left, true);
            return p.button(rect(inner.l, inner.b - 36., inner.r, inner.b), "Bluetooth settings", false, (What::Cells, 0));
        }
        let each = inner.h() / all.len().clamp(2, 4) as f32;
        for (n, cell) in all.iter().take(4).enumerate() {
            let row = rect(inner.l, inner.t + n as f32 * each, inner.r, inner.t + (n + 1) as f32 * each);
            let mid = (row.t + row.b) / 2.;
            p.big(&cell.name, rect(row.l, row.t, row.l + 128., row.b), 16., true, p.look.text, Align::Left);
            p.big(&format!("{}%", cell.part), rect(row.r - 52., row.t, row.r, row.b), 16., false, p.look.dim, Align::Right);
            p.bar(rect(row.l + 136., mid - 4., row.r - 60., mid + 4.), cell.part as f32 / 100., if cell.part < 15 { p.look.danger } else { p.look.accent });
        }
        p.zone(whole, (What::Cells, 0));
    }

    fn photo(&mut self, p: &mut Pen, whole: Rect, corner: f32) {
        let path = kept("photo.txt").trim().to_string();
        if self.picture.as_ref().is_none_or(|c| c.0 != path) && !path.is_empty() {
            self.picture = std::fs::read(&path).ok().and_then(|b| crate::media::decode(&b, 1400)).and_then(|b| p.c.bitmap(&b)).map(|b| (path.clone(), b));
        }
        match &self.picture {
            Some((_, photo)) => p.c.picture(photo, whole.inset(8., 8.), p.round(rules::inner(corner, 8.)), if p.over((What::Photo, 1)) { 0.92 } else { 1. }),
            None => {
                let inner = whole.inset(PAD, PAD);
                p.c.icon(0xEB9F, rect(inner.l, inner.t, inner.l + 56., inner.t + 56.), 36., p.look.dim);
                p.big("Photo", rect(inner.l + 72., inner.t, inner.r, inner.t + 56.), 22., true, p.look.text, Align::Left);
                return p.button(rect(inner.l, inner.b - 40., inner.r, inner.b), "Choose a photo", true, (What::Photo, 0));
            }
        }
        p.zone(whole, (What::Photo, 1));
    }

    // ------------------------------------------------------------ the mouse and the keys

    fn write(&mut self, what: Typing, with: String) -> Wish {
        if self.typing != what {
            self.leave();
        }
        let with = if with.is_empty() && self.draft.as_ref().is_some_and(|d| d.0 == what) { self.draft.take().map_or(with, |d| d.1) } else { with };
        (self.typing, self.typed) = (what, with);
        self.line.end();
        Wish::Keys
    }

    /// The keyboard went elsewhere: what was typed as other words for a task counts, a task or an entry that was
    /// only begun waits in its field, and the rest is let go.
    pub fn leave(&mut self) {
        if let Typing::Reword(line) = self.typing {
            lists::reword(line, &self.typed);
        }
        if matches!(self.typing, Typing::Task | Typing::Entry) {
            self.draft = Some((self.typing, std::mem::take(&mut self.typed))).filter(|d| !d.1.trim().is_empty());
        }
        if self.typing != Typing::Note {
            self.typing = Typing::Nothing;
            self.typed.clear();
        }
    }

    fn town(&mut self, name: &str) {
        let mut s = Settings::load();
        s.town = name.trim().into();
        s.save();
        crate::desk::reread();
        self.leave();
        self.turn(0);
    }

    /// The mouse went down on something that is pulled, and not on the card: true. `x` and `y` in the card's points.
    pub fn grab(&mut self, c: &Canvas, x: f32, y: f32, keys: bool) -> bool {
        let hit = self.zones.iter().find(|z| z.0.has(dot(x, y))).map(|z| z.1);
        match hit {
            Some((What::Grip, line)) => {
                let row = self.zones.iter().find(|z| z.1 == (What::Grip, line)).map_or(y, |z| z.0.t);
                self.pulled = Some((line, y - row, row));
                true
            }
            // While a note is written, the mouse selects in it; by its edge it is still carried.
            Some((What::Note, _)) if keys && x > PAD && x < WIDE - PAD && y > PAD => {
                self.point(c, x, y, unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0);
                true
            }
            _ => false,
        }
    }

    pub fn pull(&mut self, c: &Canvas, x: f32, y: f32) {
        match &mut self.pulled {
            Some(p) => p.2 = y - p.1,
            None if self.typing == Typing::Note => self.point(c, x, y, true),
            None => {}
        }
    }

    pub fn let_go(&mut self) {
        let Some((line, _, y)) = self.pulled.take() else { return };
        let things = lists::things();
        let open = things.iter().filter(|t| !t.done).count();
        let to = (((y - PAD - 38. + self.scroll) / ROW).round().max(0.) as usize).min(open.saturating_sub(1));
        if let Some(other) = things.get(to) {
            lists::pull(line, other.line);
        }
    }

    /// The wheel over the card. True: it was meant for it.
    /// `by`: how far, for what glides; `clicks`: the whole ones, for what goes step by step.
    pub fn wheel(&mut self, by: f32, clicks: i32) -> bool {
        match self.name() {
            "timer" if !timer::rang() => {
                let unit = self.hot.filter(|h| matches!(h.0, What::Length | What::More | What::Less) && timer::end().is_none()).map_or(60, |h| h.1 as u64);
                (0..clicks.abs()).for_each(|_| timer::step(unit, clicks > 0));
            }
            "calendar" if self.day == 0 && clicks == 0 => {}
            "calendar" if self.day == 0 => (self.month, self.turned) = (self.month - clicks, ticks()),
            _ if self.most > 0. => self.scroll = (self.scroll - by * ROW * 1.5).between(0., self.most),
            _ => return false,
        }
        true
    }

    pub fn press(&mut self, c: &Canvas, hit: Hit, x: f32, y: f32) -> Wish {
        use crate::media::Key;
        let (what, mut n) = hit;
        // Other words for a task are kept as something else is pressed. None at all take it away, and every line after it
        // moves up: what was pressed is still meant.
        if let Typing::Reword(line) = self.typing
            && self.typed.trim().is_empty()
            && matches!(what, What::Off | What::Ring | What::Words)
            && !(what == What::Words && n == line)
        {
            self.leave();
            if n == line {
                return Wish::Nothing;
            }
            n -= (n > line) as usize;
        }
        let hit = (what, n);
        if !matches!(what, What::Add | What::Words | What::Length | What::Newquick | What::Note) {
            self.leave();
        }
        match what {
            What::Face => match self.name() {
                "weather" => self.turn((self.page + 1) % 3),
                "world" => self.turn(1),
                _ => self.turn(n),
            },
            What::Back => {
                self.day = 0;
                self.turn(0);
            }
            What::Page if n == 3 => _ = open("ms-settings:powersleep", ""),
            What::Page => self.turn(n),
            What::Timer => return Wish::Card("timer"),
            What::Months => (self.month, self.turned) = (self.month + if n == 0 { -1 } else { 1 }, ticks()),
            What::Now if self.month != 0 => (self.month, self.turned) = (0, ticks()),
            What::Now => {}
            What::Day => {
                let (year, month) = self.shown_month();
                self.day = crate::panel::day_number(year, month, n as i64);
                self.turn(0);
            }
            What::Off if self.name() == "todo" => lists::remove(lists::TODO, n),
            What::Off => lists::off_day(n),
            What::Add => {
                let what = match self.name() { "todo" => Typing::Task, "calendar" => Typing::Entry, _ => Typing::City };
                if self.typing == what {
                    self.line.press(c, &self.typed, x);
                    self.line.held = false;
                    return Wish::Keys;
                }
                return self.write(what, String::new());
            }
            What::City => {
                self.turn(3);
                return self.write(Typing::City, String::new());
            }
            What::Town => {
                if let Some(town) = crate::weather::towns().get(n) {
                    self.town(town);
                }
            }
            What::Key => crate::bar::media_key([Key::Previous, Key::PlayPause, Key::Next].into_iter().nth(n).unwrap_or(Key::PlayPause)),
            What::Seek => {
                if let Some(line) = self.zones.iter().find(|z| z.1 == hit) {
                    let part = ((x - line.0.l) / line.0.w()).clamp(0., 1.);
                    crate::bar::media_key(Key::Seek((crate::media::length() as f32 * part) as u64));
                }
            }
            What::Player => {
                // The one that plays, the one that played last, or whatever Windows opens music with.
                let last = kept("player.txt");
                let what = crate::bar::player().or_else(|| Some(last.trim().to_string()).filter(|l| !l.is_empty())).unwrap_or_else(|| "mswindowsmusic:".into());
                open(&what, "");
            }
            What::App if self.name() == "pc" => return Wish::Grow,
            What::App => {}
            What::Ring => lists::cross(n),
            What::Words => {
                let Some(thing) = lists::things().into_iter().find(|t| t.line == n) else { return Wish::Nothing };
                if self.typing == Typing::Reword(n) {
                    self.line.press(c, &self.typed, x);
                    self.line.held = false;
                    return Wish::Keys;
                }
                return self.write(Typing::Reword(n), thing.words);
            }
            What::Grip => {}
            What::Clear => lists::clear_done(),
            What::Length => {
                let wish = self.write(Typing::Length, timer::said(timer::whole() / 1000));
                self.line.all();
                return wish;
            }
            What::Quick => _ = timer::quick().get(n).map(|q| timer::set(*q)),
            What::Unquick => timer::unkeep(n),
            What::Newquick => return self.write(Typing::Quick, String::new()),
            What::Less => timer::step(n as u64, false),
            What::More if timer::rang() => timer::start(n.max(1) as u64 * 60_000),
            What::More if timer::end().is_some() => timer::more(n.max(1) as u64 * 60_000),
            What::More => timer::step(n as u64, true),
            What::Start if n == 1 => timer::count(),
            What::Start if timer::end().is_some() => timer::pause(),
            What::Start => timer::start(timer::whole()),
            What::Stop if n == 1 => timer::clear(),
            What::Stop => timer::stop(),
            What::Lap => timer::lap(),
            What::Zone => {
                let mut all: Vec<&str> = zones();
                match all.iter().position(|z| *z == WORLD[n].0) {
                    Some(at) if all.len() > 1 => _ = all.remove(at),
                    Some(_) => {}
                    None => {
                        // A fourth takes the place of the last.
                        all.truncate(2);
                        all.push(WORLD[n].0);
                    }
                }
                keep("world.txt", &all.join("\r\n"));
            }
            What::Note => {
                self.point(c, x, y, false);
                return Wish::Keys;
            }
            What::Sky => return Wish::Grow,
            What::Cells => _ = open("ms-settings:bluetooth", ""),
            What::Photo if n == 1 => _ = open(kept("photo.txt").trim(), ""),
            What::Photo => return Wish::Photo,
        }
        Wish::Nothing
    }

    /// The caret goes to where the mouse is, or the selection reaches there.
    fn point(&mut self, c: &Canvas, x: f32, y: f32, keep: bool) {
        // The writing lies as wide as it was drawn: the card is 336 wide.
        let at = Lines::new(c, &self.typed, WIDE - 2. * PAD).map_or(0, |t| t.at(if c.mirrored() { WIDE - x } else { x } - PAD, y - PAD + self.scroll));
        self.line.go(at, keep);
    }

    /// A letter was typed. True: it was taken.
    pub fn letter(&mut self, code: u32) -> bool {
        if self.typing == Typing::Nothing {
            return false;
        }
        let taken = self.line.letter(&mut self.typed, code);
        if taken && self.typing == Typing::Note {
            self.noted();
        }
        taken
    }

    fn noted(&mut self) {
        keep("note.txt", &self.typed.replace('\n', "\r\n"));
        // The line that is written stays in sight.
        self.follow = true;
    }

    /// A key that is no letter. True: something changed. `Escape` and `Enter` may end the typing.
    pub fn key(&mut self, c: &Canvas, key: VIRTUAL_KEY) -> bool {
        match (self.typing, key) {
            (Typing::Nothing, _) => return false,
            (Typing::Note, VK_RETURN) => {
                self.line.put(&mut self.typed, "\n");
                self.noted();
            }
            (Typing::Note, VK_UP | VK_DOWN) => {
                let Some(t) = Lines::new(c, &self.typed, WIDE - 2. * PAD) else { return false };
                let (x, y, high) = t.place(self.line.caret(&self.typed));
                let to = t.at(x, if key == VK_UP { y - high / 2. } else { y + high * 1.5 });
                self.line.go(to, unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0);
                self.follow = true;
            }
            (Typing::Note, VK_ESCAPE) => return false,
            (_, VK_ESCAPE) => {
                self.typing = Typing::Nothing;
                self.typed.clear();
            }
            // Several lines are several tasks.
            (Typing::Task, VK_V) if self.typed.is_empty() && unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0 && lists::add_pasted() => self.scroll = f32::MAX,
            (what, VK_RETURN) => {
                let typed = self.typed.trim().to_string();
                match what {
                    Typing::Task => lists::add(lists::TODO, &typed),
                    Typing::Entry => lists::for_day(&crate::sheet::day_name(self.day), &typed),
                    Typing::City if !typed.is_empty() => self.town(&typed),
                    Typing::Length => _ = timer::read(&typed).map(timer::start),
                    Typing::Quick => {
                        if let Some(long) = timer::read(&typed) {
                            timer::keep(long);
                            timer::set(long);
                        }
                    }
                    _ => {}
                }
                // Tasks and entries come one after another; everything else is done with this.
                if matches!(what, Typing::Task | Typing::Entry) {
                    self.typed.clear();
                    self.line.end();
                    self.scroll = f32::MAX;
                } else {
                    self.leave();
                }
            }
            _ => {
                let did = self.line.key(&mut self.typed, key);
                if did == Did::Nothing {
                    return false;
                }
                if self.typing == Typing::Note {
                    if did == Did::Changed { self.noted() } else { self.follow = true }
                }
            }
        }
        true
    }

    /// The lines of its own in the menu of the other button.
    pub fn offers(&self) -> Vec<(usize, u16, &'static str)> {
        match self.name() {
            "weather" | "prayer" => vec![(40, 0xE707, "Change city")],
            "world" => vec![(41, 0xE774, "Choose cities")],
            "todo" if lists::things().iter().any(|t| t.done) => vec![(42, 0xE73E, "Clear completed")],
            "photo" => vec![(43, 0xEB9F, "Choose a photo")],
            "stopwatch" => vec![(44, 0xE72C, "Reset")],
            _ => Vec::new(),
        }
    }

    pub fn chosen(&mut self, c: &Canvas, id: usize) -> Wish {
        match id {
            40 => return self.press(c, (What::City, 0), 0., 0.),
            41 => self.turn(1),
            42 => lists::clear_done(),
            43 => return Wish::Photo,
            44 => timer::clear(),
            _ => {}
        }
        Wish::Nothing
    }

    /// A photo was chosen in Windows' own window.
    pub fn takes(&mut self, path: &str) {
        keep("photo.txt", path);
        self.picture = None;
    }
}

/// How wide every card is, in its own points.
pub const WIDE: f32 = 336.;

/// A text over several lines as it is laid out: where each letter stands. Places are counted in letters. Every line that
/// was ended by hand is laid out by itself, because each reads from the side its own words begin at.
struct Lines {
    parts: Vec<Piece>,
    tall: f32,
}

struct Piece {
    layout: windows::Win32::Graphics::DirectWrite::IDWriteTextLayout,
    /// Its first letter in the whole text.
    from: usize,
    /// For each letter where it begins in Windows' own count, and the end.
    begins: Vec<u32>,
    top: f32,
    high: f32,
}

impl Lines {
    fn new(c: &Canvas, text: &str, wide: f32) -> Option<Lines> {
        use windows::Win32::Graphics::DirectWrite::*;
        let (mut parts, mut from, mut top) = (Vec::new(), 0, 0.);
        // A line without words goes on as the one before it.
        let mut right = text.chars().find(|c| c.is_alphabetic()).map_or(crate::words::arabic(), arabic);
        for line in text.split('\n') {
            right = line.chars().find(|c| c.is_alphabetic()).map_or(right, arabic);
            let layout = c.layout(line, Font::Body, wide, 40_000.)?;
            let mut m = DWRITE_TEXT_METRICS::default();
            unsafe {
                _ = layout.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR);
                _ = layout.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING);
                _ = layout.SetReadingDirection(if right { DWRITE_READING_DIRECTION_RIGHT_TO_LEFT } else { DWRITE_READING_DIRECTION_LEFT_TO_RIGHT });
                _ = layout.SetWordWrapping(DWRITE_WORD_WRAPPING_EMERGENCY_BREAK);
                layout.GetMetrics(&mut m).ok()?;
            }
            let mut begins = vec![0];
            for c in line.chars() {
                begins.push(begins[begins.len() - 1] + c.len_utf16() as u32);
            }
            let letters = begins.len();
            parts.push(Piece { layout, from, begins, top, high: m.height });
            (from, top) = (from + letters, top + m.height);
        }
        Some(Lines { parts, tall: top })
    }

    /// Where the caret stands before this letter: across, down, and how high the line is.
    fn place(&self, letter: usize) -> (f32, f32, f32) {
        let Some(p) = self.parts.iter().rev().find(|p| p.from <= letter) else { return (0., 0., 20.) };
        let mut m = Default::default();
        let (mut x, mut y) = (0., 0.);
        unsafe { _ = p.layout.HitTestTextPosition(p.begins[(letter - p.from).min(p.begins.len() - 1)], false, &mut x, &mut y, &mut m) };
        (x, p.top + y, m.height)
    }

    fn at(&self, x: f32, y: f32) -> usize {
        let y = y.max(0.);
        let Some(p) = self.parts.iter().find(|p| y < p.top + p.high).or(self.parts.last()) else { return 0 };
        let (mut trailing, mut inside, mut m) = (Default::default(), Default::default(), Default::default());
        unsafe { _ = p.layout.HitTestPoint(x, y - p.top, &mut trailing, &mut inside, &mut m) };
        let unit = m.textPosition + if trailing.as_bool() { m.length } else { 0 };
        p.from + p.begins.iter().position(|b| *b >= unit).unwrap_or(p.begins.len() - 1)
    }

    /// What lies behind the letters from one to another.
    fn boxes(&self, from: usize, to: usize) -> Vec<Rect> {
        let mut all = Vec::new();
        for p in &self.parts {
            let end = p.from + p.begins.len() - 1;
            let (a, b) = (from.max(p.from), to.min(end));
            if a < b {
                let mut found = vec![Default::default(); 256];
                let mut count = 0;
                let (a, b) = (p.begins[a - p.from], p.begins[b - p.from]);
                if unsafe { p.layout.HitTestTextRange(a, b - a, 0., p.top, Some(&mut found), &mut count) }.is_ok() {
                    let found: &[windows::Win32::Graphics::DirectWrite::DWRITE_HIT_TEST_METRICS] = &found[..count as usize];
                    all.extend(found.iter().map(|m| rect(m.left, m.top, m.left + m.width.max(4.), m.top + m.height)));
                }
            }
            // The end of a line that is taken along, seen above all where the line is empty.
            if from <= end && to > end && p.begins.len() == 1 {
                let (x, y, high) = self.place(end);
                let x = x.min(WIDE - 2. * PAD - 5.);
                all.push(rect(x, y, x + 5., y + high));
            }
        }
        all
    }
}

fn arabic(c: char) -> bool {
    matches!(c, '\u{0590}'..='\u{08FF}' | '\u{FB1D}'..='\u{FEFC}')
}
