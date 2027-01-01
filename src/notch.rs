//! The notch: one shape in the middle of the top edge. Small, it is the clock. The mouse on it, and it grows into a
//! board with everything at once: the song and the settings, the clock with the days and what arrived, the sky, and
//! the PC as living parts. While a song plays it is wider, its cover at one end and moving bars at the other; a timer or a login code stands there too.
//!
//! All of it is one window that never changes its size, so nothing is ever handed from one window to another. While
//! the board is shut the window lets the mouse through, and the strip of the bar under it hears the mouse. The bar
//! stays the one that knows everything; the notch only asks it.
use crate::base::*;
use crate::kit::Shape;
use crate::look::*;
use crate::board::{Board, Laid, MIDDLE, PARTS};
use crate::fit;
use crate::pour::{self, Way};
use crate::settings::Settings;
use std::cell::RefCell;
use std::collections::HashMap;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, GetDpiForWindow, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

pub const CLASS: PCWSTR = w!("DocktNotch");
/// Something the bar knows changed. With 1: the settings or the look did.
const WM_CHANGED: u32 = WM_APP + 100;
const WM_AIR: u32 = WM_APP + 101;
const WM_LIGHT: u32 = WM_APP + 102;
const WM_ICON: u32 = WM_APP + 103;
const WM_BEHIND: u32 = WM_APP + 104;
/// Writes where everything is into `notch.txt`, for the tests.
pub const WM_STATE: u32 = WM_APP + 105;

/// The board was asked for while Start had the shape.
const WM_CALLED: u32 = WM_APP + 107;
/// A moment after the board was asked for with one of its pages.
const LISTS: usize = 7;
/// For a film of a test: so many thousandths of a second go by, and the picture of that moment is drawn.
pub const WM_FILM: u32 = WM_APP + 106;

/// How much wider the notch is at each side while a song plays: the cover at one end, the bars that move with the song at
/// the other, and as much room at both, so that the clock stays where it was.
const SONG: f32 = 27.;
const BARS: f32 = 19.5;
/// The window has room for the notch wherever it may be set to stand.
const TOP_MOST: f32 = fit::FITS[fit::TOP].most as f32;
const END: f32 = 12.;
/// The song's own board, and how much more it is with the sound at its foot.
const TUNE: (f32, f32) = (336., 124.);
const LOUD: f32 = 32.;
const TUNE_ROUND: f32 = 28.;
/// The one distance of all that stands on it from every side, and the corner of the cover that goes with it.
const EDGE: f32 = crate::rules::PAD;
const INNER: f32 = TUNE_ROUND - EDGE;
/// Room beside and under the board, for its shadow of light and for swinging a little over.
pub const ROOM: f32 = 24.;
/// How round the board is.
pub const ROUND: f32 = crate::kit::NOTCH_ROUND;
/// How long the mouse rests on it before it opens, and how long it may be away before it shuts.
const REST: u64 = 130;
const AWAY: u64 = 340;
/// How far beside it the mouse still counts as on it.
const GRACE: f32 = 14.;

/// What the bar tells when it is asked.
#[derive(Clone, Default)]
pub struct Given {
    pub song: Option<crate::media::Song>,
    /// It is shown beside the clock: it plays, or was paused a moment ago.
    pub shown: bool,
    /// Which cover it is; another number, another picture.
    pub cover: u64,
    /// When the timer rings, in `ticks`, and that one has just rung.
    pub timer: Option<u64>,
    pub rang: bool,
    /// A login code that has just arrived.
    pub code: String,
    pub now: crate::system::Now,
    pub weather: crate::weather::Weather,
    pub town: String,
    pub screen: u32,
    pub awake: bool,
    pub seconds: bool,
}

/// The parts that are asked after by themselves, by their numbers among `PARTS`.
const MUSIC: usize = 0;
const SWITCHES: usize = 1;
const CALENDAR: usize = 2;
const NOTE: usize = 3;
const WEATHER: usize = 4;
const TIMER: usize = 11;
/// The pages of the sheet that lie over the days.
const DAY: usize = 10;
const NOTES: usize = 11;
const TASKS: usize = 12;
/// The board is never wider than this, however wide the screen is.
const MOST: f32 = 1440.;
/// The room under the board for the parts that are not on it, while it is being arranged.
const SHELF: f32 = 230.;
/// How the parts glide to their places, and the board to its width.
const GLIDE: (f32, f32) = (0.46, 0.84);

/// A part on its way: how far it is from the middle of the board, how far down and how wide, in hundreds, and how much
/// of it is there.
struct Stood {
    part: usize,
    to: [f32; 3],
    ways: [Way; 3],
    there: Way,
}

/// A part in the hand: where in it the mouse holds it, the board without it, and the board as it would be now.
struct Pulled {
    part: usize,
    grip: Dot,
    rest: Board,
    as_it_would: Board,
    off: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit {
    Previous,
    Play,
    Next,
    /// The switches: 0 Wi-Fi, 1 Bluetooth, 2 quiet, 3 awake, 4 timer, 5 tiling; and the arrow in each.
    Tile(usize),
    Arrow(usize),
    Sound,
    Mute,
    Light,
    /// The round signs at the foot: search, settings, power, the programs in the background.
    Foot(usize),
    Program(usize),
    /// A day of the month, and the clock over them.
    Day(u32),
    Clock,
    Note,
    /// The list of all of them.
    Notes,
    Sky,
    Moon,
    Screen,
    Part(usize),
    /// A card, by its number among `board::PARTS`.
    Card(usize),
    /// Starts the timer: 0 with the length it is set to, else with one of the person's own; stops it. Its page, with the
    /// length being typed, or one more button.
    Quick(usize),
    Halt,
    Length,
    Newquick,
    /// While the board is arranged: a whole part, the sign that takes it off, one that can be put on, and what stands
    /// beside them: done, as it was at first, all settings.
    Whole(usize),
    Gone(usize),
    Add(usize),
    Done,
    Usual,
    Every,
}

/// What moves over the stage while the board comes and goes, each a layer of its own.
#[derive(Clone, Copy)]
enum On {
    /// The ground, its edge and the line around it.
    Shape(Piece),
    /// The words and keys of the song's board, and the bars at the end of the small notch.
    Words,
    /// And where the end of the notch was when they were drawn.
    Bars(f32),
    /// The time that is left, and the sign of the timer at the other end.
    Time(f32),
    Sign(f32),
    /// What else stands beside the clock.
    Near,
    /// The piece the small notch was made of.
    Pill(Rect),
    /// A part of the board, or the day; and how much of it there would be at rest.
    Part(Option<usize>, Rect, f32),
    /// The clock drawn small, and drawn large.
    Clock(bool),
    /// The cover with the corners it has on a board, and round as in the small notch.
    Cover(bool),
}

/// The way the compositor has: towards the open board or away from it, and once it is there how many pictures ago the
/// window's own picture was drawn.
struct Staged {
    /// The song's own board, and not the large one.
    card: bool,
    opens: bool,
    on: Vec<(On, Rect)>,
    drawn: Option<u32>,
    /// How loud it was when the song's board was drawn.
    level: f32,
}

const KNOWS: usize = 47;

/// Letters or a sign at one end of the small notch, and a word or two at the other.
#[derive(Clone, PartialEq)]
struct Note {
    letters: String,
    sign: u16,
    words: String,
}

struct Notch {
    hwnd: HWND,
    canvas: Canvas,
    look: Look,
    square: bool,
    settings: Settings,
    given: Given,
    /// The widest the board may be here, what is on it, where that stands, and how far each part is on its way there.
    most: f32,
    board: Board,
    laid: Laid,
    stood: Vec<Stood>,
    spread: Way,
    /// The board is being arranged: how far its shelf is out, and how tall that is.
    arranges: bool,
    shelf: Way,
    shelf_tall: Way,
    pulled: Option<Pulled>,
    pressed_at: Option<(Dot, Option<usize>)>,
    /// How far the board is open, how much there is of what is on it, how swollen the small notch is, how far the
    /// song and the timer are beside the clock, and how far the song's own small board is open.
    open: Way,
    full: Way,
    swell: Way,
    song: Way,
    side: Way,
    tune: Way,
    /// What the person wants beside the clock at rest: its sign and words, and how much room each side has for it.
    near: Vec<(usize, u16, String)>,
    near_at: Way,
    /// Where each of them is going.
    wants: bool,
    tunes: bool,
    /// The sound at the foot of the song's board: how far it is there, until when it alone keeps the board open, how loud
    /// it is and whether it is off, and the level on its way there.
    loud: Way,
    louds: u64,
    /// The cover and the bars beside the clock: they go out when Start takes the shape.
    tells: Way,
    volume: (u32, bool),
    level: f32,
    /// What it says for a moment beside the clock (another language, tiling on or off), until when, and how far it is there.
    note: Option<Note>,
    note_till: u64,
    /// What each card said last: the bar can be busy for a moment, and then that still stands.
    said: HashMap<usize, (String, String)>,
    noted: Way,
    over: bool,
    /// It was opened by a press or a key: it stays until something else is pressed.
    pinned: bool,
    /// What the board opens on once Start is back, and the page it opens now.
    later: Option<usize>,
    asked: usize,
    /// It was opened with a key and is used with the keys: the arrows go from thing to thing.
    keyed: bool,
    /// The keys were used last, not the mouse.
    ringed: bool,
    /// Where the mouse was.
    lain: (f32, f32),
    /// Another screen than the first one, while the board is open there.
    visits: Option<RECT>,
    /// How much of it is out from behind the top edge of its screen. It travels to another screen by going up behind the
    /// edge of this one and coming down there.
    come: Way,
    /// Where it is going, and what it does there.
    heads: Option<(Option<RECT>, Then)>,
    /// Start comes out of the top of this other screen: until it is back, the notch is behind the edge of the first one.
    apart: Option<RECT>,
    returns: u64,
    /// For which way the slide was handed to the compositor.
    slides: (bool, bool, bool),
    /// How much faster than usual its style moves.
    pace: f32,
    /// Until when it stays there though it is small: something hangs from it.
    leans: u64,
    /// Since when the mouse is on the small notch, and since when it is away.
    rests: u64,
    away: u64,
    /// The song as it was last, so that it leaves as it was; since when it is gone.
    last: Option<crate::media::Song>,
    gone: u64,
    aside: String,
    /// The film or game over the whole screen: the notch steps aside.
    hidden: Way,
    hides: bool,
    /// Which cover it is, and it as pictures of three sizes: a large one squeezed small would flicker as it grows.
    cover: (u64, Vec<ID2D1Bitmap>),
    zones: Vec<(Rect, Hit)>,
    /// What can be pressed on the things that are only pictures while all moves.
    kept: HashMap<usize, Vec<(Rect, Hit)>>,
    hot: Option<Hit>,
    was: Option<Hit>,
    warm: u64,
    held: Option<Hit>,
    tracks: [(f32, f32); 2],
    /// What the parts show now: they follow what is read, so that nothing jumps.
    cores: Vec<f32>,
    levels: [f32; 6],
    /// How far the fan and the light along the lines have come.
    turned: [f32; 3],
    stepped: u64,
    air: (Option<bool>, Option<bool>, String),
    bright: Option<u32>,
    programs: Vec<String>,
    icons: HashMap<String, (Picture, Option<ID2D1Bitmap>)>,
    looked: u64,
    /// Start has the shape now: only what is still leaving the board is drawn here.
    lent: bool,
    /// It is drawn along with Start right now.
    along: bool,
    /// How far a page has come that lies over the group of the settings.
    paged: f32,
    page_over: Rect,
    /// Start has just given it back: it opens again only once the mouse has been away.
    spent: bool,
    /// Something was opened from the board, and it closed for that: it opens again only once the mouse has been away
    /// from this place, where the small one is.
    barred: Option<RECT>,
    staged: Option<Staged>,
    /// The mouse goes through the window right now.
    through: bool,
}

/// What the notch does once it has come to another screen.
#[derive(Clone, Copy)]
enum Then {
    Rest,
    Reveal(bool),
    Call(usize),
    Arrange,
}

/// How far up it goes to be out of sight, with its shadow.
fn up() -> f32 {
    fit::top() + fit::high() + 14.
}

/// How far above its place something stands that is out so far.
pub fn above(out: f32) -> f32 {
    -up() * (1. - out.min(1.))
}

thread_local! {
    /// The corner of the other screen the notch is on for now.
    static VISITS: std::cell::Cell<Option<(i32, i32)>> = const { std::cell::Cell::new(None) };
    static THE: RefCell<Option<Notch>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Notch) -> R) -> Option<R> {
    THE.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(f)))
}

/// A picture no larger than this, each of its points the mean of those it stands for.
fn smaller(p: &Picture, side: i32) -> Picture {
    let by = (p.width.min(p.height) / side.max(1)).max(1);
    if by < 2 {
        return p.clone();
    }
    let (w, h) = (p.width / by, p.height / by);
    let mut pixels = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let mut sum = [0u32; 4];
            for dy in 0..by {
                let from = (((y * by + dy) * p.width + x * by) * 4) as usize;
                for c in p.pixels[from..from + by as usize * 4].chunks_exact(4) {
                    sum.iter_mut().zip(c).for_each(|(s, c)| *s += *c as u32);
                }
            }
            pixels.extend(sum.map(|s| (s / (by * by) as u32) as u8));
        }
    }
    Picture { key: p.key.clone(), width: w, height: h, pixels }
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn between(a: Rect, b: Rect, t: f32) -> Rect {
    rect(mix(a.l, b.l, t), mix(a.t, b.t, t), mix(a.r, b.r, t), mix(a.b, b.b, t))
}
/// Where the cover is in the small notch.
fn small_cover(r: Rect) -> Rect {
    let in_it = (fit::high() - fit::cover()) / 2.;
    rect(r.l + in_it, fit::top() + in_it, r.l + in_it + fit::cover(), fit::top() + in_it + fit::cover())
}

impl Notch {
    fn redraw(&self) {
        unsafe {
            if IsWindowVisible(self.hwnd).as_bool() {
                _ = InvalidateRect(Some(self.hwnd), None, false);
            }
        }
    }

    fn middle(&self) -> f32 {
        self.most / 2. + ROOM
    }

    /// Puts the window at the middle of the top edge, as large as the open board, and reads the settings.
    fn place(&mut self) {
        if self.staged.take().is_some() {
            self.canvas.stage_leave();
        }
        self.settings = Settings::load();
        let theme = self.settings.theme_of(crate::settings::NOTCH);
        self.look = Look::read(&theme).floating();
        self.canvas.floats.set(true);
        self.square = theme.square();
        self.pace = pace(theme.own.style());
        _ = self.canvas.set_fonts(&theme);
        unsafe {
            if !self.settings.notched() {
                (self.wants, self.tunes, self.pinned) = (false, false, false);
                _ = ShowWindow(self.hwnd, SW_HIDE);
                return;
            }
            // On the first screen, or on another one for as long as it is used there.
            let on = self.visits.unwrap_or(RECT { left: 0, top: 0, right: GetSystemMetrics(SM_CXSCREEN), bottom: GetSystemMetrics(SM_CYSCREEN) });
            let (mut dpi, mut same) = (96, 96);
            _ = GetDpiForMonitor(MonitorFromPoint(POINT { x: (on.left + on.right) / 2, y: on.top + 1 }, MONITOR_DEFAULTTOPRIMARY), MDT_EFFECTIVE_DPI, &mut dpi, &mut same);
            let scale = dpi as f32 / 96.;
            if GetDpiForWindow(self.hwnd) != dpi {
                // Letters and lines are as large as they are on the screen it goes to.
                _ = SetWindowPos(self.hwnd, None, on.left + 1, on.top, 0, 0, SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER);
                _ = self.canvas.set_fonts(&theme);
            }
            let screen = on.right - on.left;
            self.most = (screen as f32 / scale - 64.).between(MIDDLE, MOST).floor();
            if self.pulled.is_none() {
                self.board = Board::read(&self.settings.board);
            }
            let tall = (TOP_MOST + crate::board::tall() + SHELF + ROOM).min((on.bottom - on.top) as f32 / scale);
            let (w, h) = (((self.most + 2. * ROOM) * scale).round() as i32, (tall * scale).round() as i32);
            // A page lies over it: it must not come to lie over the page, as when dark mode is switched there.
            let over = if crate::sheet::on_now().is_some() { SWP_NOZORDER } else { SET_WINDOW_POS_FLAGS(0) };
            // An odd leftover would put it half a pixel beside the middle.
            let w = w + (screen - w).rem_euclid(2);
            _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), on.left + (screen - w) / 2, on.top, w, h, SWP_NOACTIVATE | over | if self.hides { SET_WINDOW_POS_FLAGS(0) } else { SWP_SHOWWINDOW });
            self.canvas.own_rows.set((fit::strip() * scale) as usize);
            self.canvas.aside.set(1);
        }
        self.canvas.resize();
        self.wake();
    }

    fn wake(&self) {
        crate::beat::on(self.hwnd, 2);
        self.redraw();
    }

    /// The mouse goes through the window, or is heard by it.
    fn let_through(&mut self, through: bool) {
        if self.through != through {
            self.through = through;
            unsafe {
                let style = GetWindowLongW(self.hwnd, GWL_EXSTYLE) as u32;
                let style = if through { style | WS_EX_TRANSPARENT.0 } else { style & !WS_EX_TRANSPARENT.0 };
                SetWindowLongW(self.hwnd, GWL_EXSTYLE, style as i32);
            }
        }
    }

    // ------------------------------------------------------------ where things are

    /// The words of the small clock and how wide the notch is for them. The width does not change with the figures.
    fn small(&self) -> (String, f32) {
        clock_of(&self.canvas, self.settings.seconds)
    }

    /// How wide the small notch is, with the song and the timer in it or without.
    fn wide(&self) -> f32 {
        // As much at both ends, whatever stands there: the clock never moves.
        let song = (SONG + fit::cover() - 20.) * self.song.at.max(0.);
        let ends = song + (self.side_room() - song) * self.side.at.max(0.);
        // What it says for a moment takes the place of all.
        self.small().1 + 2. * mix(ends + self.near_at.at.max(0.) * 100., self.note_room(), self.noted.at.max(0.))
    }

    /// How wide one of the things beside the clock is. The width does not change with the figures.
    fn near_wide(&self, says: &str) -> f32 {
        let wide: String = says.chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect();
        (self.canvas.measure(&wide, Font::Strong).ceil() + 22.).min(150.)
    }

    /// As much room at both sides, also for one alone: the clock stays in the middle.
    fn near_room(&self) -> f32 {
        self.near.iter().map(|n| self.near_wide(&n.2) + 11.).fold(0., f32::max)
    }

    fn near_place(&self, n: usize) -> Rect {
        let (m, half, wide) = (self.middle(), self.small().1 / 2. - 3., self.near.get(n).map_or(0., |n| self.near_wide(&n.2)));
        if n == 0 { rect(m - half - wide, fit::top(), m - half, fit::top() + fit::high()) } else { rect(m + half, fit::top(), m + half + wide, fit::top() + fit::high()) }
    }

    fn near_there(&self) -> f32 {
        let room = self.near_room().max(1.);
        self.ends() * pour::soft(self.near_at.at * 100. / room, 0.5, 0.95)
    }

    fn draw_near(&self, n: usize, there: f32) {
        let (Some((_, sign, says)), r, look) = (self.near.get(n), self.near_place(n), self.look) else { return };
        if there > 0.01 {
            self.canvas.icon(*sign, rect(r.l, r.t, r.l + 16., r.b), 13., alpha(look.accent_text, there));
            self.canvas.text_in(says, rect(r.l + 22., r.t, r.r + 2., r.b), Font::Strong, alpha(look.text, look.text.a * there), Align::Left, false);
        }
    }

    fn note_room(&self) -> f32 {
        self.note.as_ref().map_or(0., |n| (self.canvas.measure(&n.words, Font::Strong).ceil() + 8.).max(SONG))
    }

    /// It says something right now, or will not let go of it yet.
    fn says(&self) -> bool {
        self.note.is_some() && ticks() < self.note_till && !self.wants && !self.tunes && !self.lent
    }

    fn noting(&self, r: Rect) {
        let (look, there) = (self.look, pour::soft(self.noted.at, 0.45, 0.95) * (1. - self.open.at * 4.).max(0.));
        let Some(note) = self.note.as_ref().filter(|_| there > 0.01) else { return };
        let (spot, ink) = (small_cover(r), alpha(look.text, look.text.a * there));
        if note.letters.is_empty() {
            self.canvas.icon(note.sign, spot, 14., alpha(look.accent_text, there));
        } else {
            self.canvas.text_in(&note.letters, spot.inset(-4., 0.), Font::Strong, alpha(look.accent_text, there), Align::Center, false);
        }
        self.canvas.text_in(&note.words, rect(r.r - END - self.note_room(), fit::top(), r.r - END, fit::top() + fit::high()), Font::Strong, ink, Align::Right, false);
    }

    fn pill(&self) -> Rect {
        let (m, w) = (self.middle(), self.wide() + 12. * self.swell.at);
        let r = rect(m - w / 2., fit::top(), m + w / 2., fit::top() + fit::high() + 3. * self.swell.at);
        self.whole_points(r, &[&self.swell, &self.song, &self.side, &self.near_at, &self.noted])
    }

    /// Once nothing of these moves any more, a shape ends at whole points of the screen: its line is sharp there.
    fn whole_points(&self, r: Rect, by: &[&Way]) -> Rect {
        if by.iter().any(|w| w.speed.abs() >= 0.00002) {
            return r;
        }
        let scale = self.canvas.scale();
        let on = |v: f32| (v * scale).round() / scale;
        rect(on(r.l), on(r.t), on(r.r), on(r.b))
    }

    fn board(&self) -> Rect {
        let (m, half) = (self.middle(), self.spread.at * 50.);
        let r = rect(m - half, fit::top(), m + half, fit::top() + crate::board::tall() + self.shelf.at.max(0.) * self.shelf_tall.at * 100.);
        self.whole_points(r, &[&self.spread, &self.shelf, &self.shelf_tall])
    }

    /// The one shape as it is right now, and how round.
    fn shape(&self) -> (Rect, f32) {
        let (small, board, p) = (self.tuned(), self.board(), self.open.at);
        let r = between(small, board, p);
        let r = rect(r.l, fit::top(), r.r, r.b.max(fit::top() + fit::high()));
        (r, if self.square { 0. } else { mix(mix(fit::round(), TUNE_ROUND, self.tune.at.clamp(0., 1.)), ROUND, p.clamp(0., 1.)).min(r.h() / 2.) })
    }

    /// The width of the time that is left, or of the login code. It does not change with the figures.
    fn side_wide(&self) -> f32 {
        let wide: String = self.aside.chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect();
        self.canvas.measure(&wide, Font::Strong).ceil()
    }

    /// How much wider the notch is at each end with that in it.
    fn side_room(&self) -> f32 {
        (self.side_wide() + 8.).max(SONG)
    }

    /// The song's own small board when it is all there.
    fn tune_full(&self) -> Rect {
        let m = self.middle();
        self.whole_points(rect(m - TUNE.0 / 2., fit::top(), m + TUNE.0 / 2., fit::top() + TUNE.1 + LOUD * self.loud.at.clamp(0., 1.)), &[&self.loud])
    }

    /// The small notch, or what of the song's own board has grown out of it.
    fn tuned(&self) -> Rect {
        if self.tune.at == 0. { self.pill() } else { between(self.pill(), self.tune_full(), self.tune.at) }
    }

    /// How much there is of the small clock: the song's own board takes its place.
    fn clock_there(&self) -> f32 {
        (1. - pour::soft(self.tune.at, 0.05, 0.35)).max(pour::soft(self.open.at, 0.2, 0.6))
    }

    // ------------------------------------------------------------ moving

    /// One step of everything that moves. False: all is at rest.
    fn step(&mut self) -> bool {
        if !self.settings.notched() {
            return false;
        }
        let now = ticks();
        let passed = now.saturating_sub(std::mem::replace(&mut self.stepped, now)).min(100) as f32;
        let to = |on: bool| if on { 1. } else { 0. };
        if crate::rules::still() {
            for (way, aim) in [(&mut self.open, self.wants), (&mut self.full, self.wants), (&mut self.tune, self.tunes), (&mut self.hidden, self.hides)] {
                (way.at, way.speed) = (to(aim), 0.);
            }
        }
        // It sets off with the glass it will have: a few hundredths of a second at most, and none after a rest of the mouse.
        let waits = self.wants && self.open.at < 0.02 && self.canvas.awaits();
        self.carry_on(now, waits);
        // The knob of the sound still swings a little.
        let swings = self.canvas.moving.replace(false);
        crate::beat::off(self.hwnd, 1);
        let mut moves = self.glide(now, waits) | waits | swings | self.staged.is_some();
        moves |= self.hidden.step(now, to(self.hides), (0.4, 1.));
        self.slide(now);
        if self.come.at < 0.05
            && let Some((to, then)) = self.heads
        {
            self.arrive(to, then);
            moves = true;
        }
        if !self.given.shown && self.last.is_some() && !self.tunes && now.saturating_sub(self.gone) < 1600 {
            moves = true;
        }
        if self.last.is_some() && !self.given.shown && self.song.at < 0.005 && (self.wants || self.open.at >= 0.1 || !self.tunes && now.saturating_sub(self.gone) >= 1500) {
            self.last = self.given.song.clone();
            if self.last.is_none() {
                self.cover = (0, Vec::new());
            }
        }
        if self.hides && self.hidden.rests(1.) {
            unsafe { _ = ShowWindow(self.hwnd, SW_HIDE) }
        }
        if !self.tunes && self.tune.at < 0.02 {
            self.louds = 0;
        }
        if self.note.is_some() && self.noted.at < 0.005 && !self.says() {
            self.note = None;
        }
        if self.loud.at > 0.01 {
            let far = self.volume.0 as f32 - self.level;
            self.level += far * if self.held == Some(Hit::Sound) { 1. } else { 1. - (-passed / 70.).exp() };
            moves |= far.abs() > 0.1;
        }
        if self.open.at > 0.01 {
            if !self.rushes() {
                self.live(passed);
            }
            moves = true;
        }
        self.settle(now);
        if now.saturating_sub(self.warm) < 180 {
            moves = true;
        }
        moves
    }

    /// The board, what is on it and the ends of the notch a step further. Worked out ahead too, for the compositor.
    fn glide(&mut self, now: u64, waits: bool) -> bool {
        pour::at_pace(self.pace, || self.glide_on(now, waits))
    }

    fn glide_on(&mut self, now: u64, waits: bool) -> bool {
        let to = |on: bool| if on { 1. } else { 0. };
        let mut moves = self.open.step(now, to(self.wants && !waits), if self.wants { pour::OPEN } else { pour::SHUT });
        // What is on the board comes when there is room for it, and is gone before the board is small.
        // On the way back it stays on the glass until that is nearly small, so that the glass is never an empty block.
        let there = self.wants && self.open.at > 0.05;
        moves |= self.full.step(now, to(there), if there { (0.4, 1.) } else { (0.5, 1.) });
        if !self.wants {
            self.full.at = self.full.at.min(pour::soft(self.open.at, 0.04, 0.5));
        }
        moves |= self.swell.step(now, to(self.over && !self.wants), pour::SWELL);
        // Only the first screen has the song beside its clock. Under the open board the notch keeps the width it has.
        let song = self.visits.is_none() && self.last.is_some() && (self.given.shown || self.tunes || now.saturating_sub(self.gone) < 1500);
        moves |= self.song.step(now, to(song), if song { pour::PULL } else { (0.34, 0.95) });
        let out = self.comes_out(now);
        moves |= self.come.step(now, to(out), if out { (0.36, 1.) } else { (0.22, 1.) }) | (self.apart.is_some() && self.returns > now);
        let lent = self.lent && self.apart.is_none();
        moves |= self.tells.step(now, to(!lent), if lent { (0.16, 1.) } else { (0.3, 1.) });
        let side = self.visits.is_none() && !self.beside().is_empty();
        moves |= self.near_at.step(now, if self.visits.is_none() { self.near_room() / 100. } else { 0. }, pour::PULL);
        moves |= self.side.step(now, to(side), if side { pour::PULL } else { (0.34, 0.95) });
        moves |= self.tune.step(now, to(self.tunes && song), if self.tunes { (0.46, 0.88) } else { (0.38, 1.) });
        let says = self.note.is_some() && now < self.note_till && !self.wants && !self.tunes && !self.lent;
        moves |= self.noted.step(now, to(says), if says { pour::PULL } else { (0.34, 0.95) });
        let loud = self.louds > 0;
        if self.tune.at < 0.02 {
            // The board comes with it, or without: it does not grow a second time on the way.
            self.loud = Way::rest(to(loud));
        }
        moves |= self.loud.step(now, to(loud), if loud { (0.4, 0.9) } else { (0.36, 1.) });
        moves
    }

    // ------------------------------------------------------------ from screen to screen

    /// Whether the small notch is to be seen on the screen it is on.
    fn comes_out(&self, now: u64) -> bool {
        if self.heads.is_some() {
            return false;
        }
        match self.visits {
            // Where the person wants no clock there is none, but for as long as something hangs from it.
            Some(_) => self.settings.second || now < self.leans,
            None => (self.apart.is_none() || self.returns > 0 && now >= self.returns) && (!fit::hides() || self.wants || self.tunes || self.over || self.lent || self.arranges || self.open.at > 0.01 || now < self.leans.max(self.note_till)),
        }
    }

    /// How far below its place all of it stands now: 0, or less than that on its way behind the edge.
    fn slid(&self) -> f32 {
        above(self.come.at.max(if self.visits.is_some() { pour::soft(self.open.at, 0., 0.35) } else { 0. }))
    }

    /// Hands the way behind the edge and back to the compositor, whenever it begins or turns.
    fn slide(&mut self, now: u64) {
        const EVERY: u64 = 8;
        let key = (self.comes_out(now), self.wants, self.visits.is_some());
        if key == self.slides && self.returns <= now {
            return;
        }
        self.slides = key;
        let was = (self.open, self.full, self.swell, self.song, self.side, self.tune, self.loud, self.tells, self.come, self.noted, self.near_at);
        let mut film = vec![self.slid()];
        for n in 1..160 {
            let moves = self.glide(now + n * EVERY, false);
            film.push(self.slid());
            if !moves {
                break;
            }
        }
        (self.open, self.full, self.swell, self.song, self.side, self.tune, self.loud, self.tells, self.come, self.noted, self.near_at) = was;
        if self.returns > now {
            // The rest of this way is known already.
            self.slides.0 = true;
            self.returns = now;
        }
        self.canvas.slide(&film, EVERY as f32);
    }

    /// Goes to another screen (none: the first one) and does something there.
    fn head(&mut self, to: Option<RECT>, then: Then) {
        if self.heads.is_some() {
            return;
        }
        if to == self.visits {
            return self.then(then);
        }
        // Where a clock stands in its place it only gives that way.
        if self.visits.is_some() && self.settings.second || crate::rules::still() || self.come.at < 0.05 {
            return self.arrive(to, then);
        }
        self.heads = Some((to, then));
        self.wake();
    }

    fn arrive(&mut self, to: Option<RECT>, then: Then) {
        self.heads = None;
        self.come = Way::rest((to.is_some() && self.settings.second || crate::rules::still()) as u8 as f32);
        // Nothing of it is seen before it is drawn for its new screen.
        self.canvas.slide(&[self.slid()], 1.);
        self.go_to(to);
        self.slides = (!self.comes_out(ticks()), false, false);
        self.then(then);
        self.wake();
        unsafe { SetTimer(Some(self.hwnd), 5, 30, None) };
    }

    fn then(&mut self, then: Then) {
        match then {
            Then::Rest => {}
            Then::Reveal(stays) => self.reveal(stays),
            Then::Arrange => {
                self.reveal(true);
                self.arrange(true);
            }
            Then::Call(what) => {
                self.reveal(true);
                self.keyed = true;
                crate::away::take(self.hwnd);
                if what > 0 {
                    // Its place is known once the board is laid out.
                    self.asked = what;
                    unsafe { SetTimer(Some(self.hwnd), LISTS, if self.full.at > 0.9 { 10 } else { 420 }, None) };
                }
            }
        }
    }

    /// Where the small notch is on another screen than the one it is on.
    fn small_on(&self, on: RECT) -> RECT {
        let (mut dpi, mut same) = (96, 96);
        unsafe { _ = GetDpiForMonitor(MonitorFromPoint(POINT { x: (on.left + on.right) / 2, y: on.top + 1 }, MONITOR_DEFAULTTOPRIMARY), MDT_EFFECTIVE_DPI, &mut dpi, &mut same) };
        let s = dpi as f32 / 96.;
        // The song stays on the first screen.
        let (m, w) = ((on.left + on.right) as f32 / 2., self.small().1 * s);
        RECT { left: (m - w / 2.).round() as i32, top: on.top + (fit::top() * s).round() as i32, right: (m + w / 2.).round() as i32, bottom: on.top + ((fit::top() + fit::high()) * s).round() as i32 }
    }

    // ------------------------------------------------------------ moved by the compositor

    /// Whether nothing but the way of the board itself changes now, so that it can be worked out ahead.
    fn plain_way(&self) -> bool {
        self.canvas.stages()
            && self.look.shape != Shape::Kashkool
            && !self.lent
            && !self.hides
            && self.hidden.at < 0.001
            && !self.arranges
            && self.shelf.at < 0.001
            && self.paged == 0.
            && self.noted.at < 0.001
            && self.pulled.is_none()
            && (self.tune.at < 0.01 || self.staged.as_ref().is_some_and(|s| s.card))
            && self.spread.rests(self.board_aim() / 100.)
    }

    /// Hands the way to the compositor when one begins or turns round, and takes the shape back when it is there.
    fn carry_on(&mut self, now: u64, waits: bool) {
        if self.staged.is_some() && !self.canvas.staged() {
            self.staged = None;
        }
        let plain = self.plain_way();
        let card = self.staged.as_ref().map_or(!self.wants && self.open.at < 0.01, |s| s.card);
        if self.staged.is_some() && (!plain || card && !self.plain_card()) {
            return self.take_back();
        }
        let (opens, at) = if card { (self.tunes, self.tune) } else { (self.wants, self.open) };
        let aim = opens as u8 as f32;
        match &mut self.staged {
            Some(s) if s.opens != opens && s.drawn.is_none() => {
                s.opens = opens;
                self.play(now);
            }
            Some(s) => {
                if let Some(ago) = &mut s.drawn {
                    // Its own picture has surely reached the screen by now: one change shows it instead of the stage.
                    *ago += 1;
                    if *ago > 3 {
                        self.staged = None;
                        self.canvas.stage_leave();
                    }
                } else if at.rests(aim) && (card || self.full.rests(aim) || self.full.at == aim) {
                    s.drawn = Some(0);
                    self.redraw();
                }
            }
            None => {
                let begins = !waits && !self.canvas.lost.get() && !at.rests(aim) && if opens { at.at < 0.02 } else { at.at > 0.05 };
                if begins && if card { self.plain_card() } else { plain } {
                    self.set_out(now, card);
                }
            }
        }
    }

    /// The same for the song's own board: the notch has its full width, and so is the sound at its foot.
    fn plain_card(&self) -> bool {
        self.canvas.stages()
            && self.look.shape != Shape::Kashkool
            && !self.lent
            && !self.hides
            && !self.wants
            && self.open.at < 0.01
            && self.visits.is_none()
            && self.given.shown
            && self.song.rests(1.)
            && self.tells.rests(1.)
            && self.noted.at < 0.001
            && self.side.rests(!self.beside().is_empty() as u8 as f32)
            && (self.tune.at < 0.02 || self.loud.rests((self.louds > 0) as u8 as f32))
    }

    /// Something else than the way changes: the window draws itself again from here on.
    fn take_back(&mut self) {
        if self.staged.take().is_some() {
            self.paint();
            self.canvas.stage_leave();
        }
    }

    /// Draws every thing once, on a layer of its own, and sends all of them on their way.
    fn set_out(&mut self, now: u64, card: bool) {
        if !self.canvas.begin(rgb(0, 0.)) {
            return;
        }
        if !self.canvas.stage_new() {
            self.canvas.unseen();
            return;
        }
        self.canvas.touched(None);
        self.canvas.mirror(false, self.most + 2. * ROOM);
        let (look, board, pill) = (self.look, self.board(), self.pill());
        let mut on = Vec::new();
        if card {
            if self.set_card(&mut on) && self.canvas.unseen() && self.canvas.stage_ready() {
                self.staged = Some(Staged { card, opens: self.tunes, on, drawn: None, level: self.level });
                self.play(now);
            }
            return;
        }
        crate::parts::look();
        self.live(1500.);
        let round = if self.square { 0. } else { ROUND };
        on.extend(self.canvas.stage_ground(board, round, &look).into_iter().map(|(p, r)| (On::Shape(p), r)));
        if self.canvas.drops.get() && look.glass && !self.square {
            on.extend(self.canvas.stage_layer(Lies::Within, pill, || self.canvas.parting(pill, pill.h() / 2., 1., &look)).map(|r| (On::Pill(pill), r)));
        }
        // ---- what stands on it, and what can be pressed there
        self.zones.clear();
        self.canvas.mirror(crate::words::arabic(), self.most + 2. * ROOM);
        let m = self.middle() - MIDDLE / 2.;
        let mut parts = vec![(None, rect(m, fit::top() + 30., m + MIDDLE, fit::top() + 136.), 1.)];
        parts.extend(self.stood.iter().map(|s| (Some(s.part), self.spot_of(s), s.there.at)));
        for (part, r, there) in parts {
            let Some(aside) = self.canvas.stage_open(r.inset(-14., -14.)) else { continue };
            match part {
                None => self.date(r),
                Some(part) => self.whole(part, r, 1.),
            }
            on.extend(self.canvas.stage_shut(Lies::Within, aside).map(|at| (On::Part(part, r, there), at)));
        }
        self.canvas.part(1., 0.);
        self.canvas.mirror(false, self.most + 2. * ROOM);
        on.extend(self.canvas.stage_rim(board, round, &look).into_iter().map(|(p, r)| (On::Shape(p), r)));
        // ---- the clock in two sizes, so that it is sharp small and large, and the cover
        let time = self.small().0;
        for large in [false, true] {
            let size = if large { self.tall() } else { fit::figures() };
            let (middle, half) = (dot(self.middle(), fit::top() + 58.), self.canvas.figures_wide(&time) * size / 2. + 8.);
            let r = rect(middle.x - half, middle.y - size * 0.8, middle.x + half, middle.y + size * 0.8);
            on.extend(self.canvas.stage_layer(Lies::Over, r, || self.canvas.figures(&time, middle, size, look.text)).map(|r| (On::Clock(large), r)));
        }
        self.set_ends(&mut on, pill);
        if self.last.is_some() {
            let spot = self.canvas_flip(self.cover_place());
            self.set_cover(&mut on, spot);
        }
        self.clear_below(board);
        self.spoken(board);
        if !self.canvas.unseen() || !self.canvas.stage_ready() {
            return;
        }
        self.staged = Some(Staged { card, opens: self.wants, on, drawn: None, level: self.level });
        self.play(now);
    }

    fn set_cover(&self, on: &mut Vec<(On, Rect)>, spot: Rect) {
        for (small, round) in [(false, INNER), (true, spot.w() / 2.)] {
            let round = if self.square { 0. } else { round };
            on.extend(self.canvas.stage_layer(Lies::Over, spot.inset(-2., -2.), || self.cover_on(spot, round, 1.)).map(|r| (On::Cover(small), r)));
        }
    }

    /// What stands beside the clock at the ends of the small notch, but for the cover.
    fn set_ends(&self, on: &mut Vec<(On, Rect)>, pill: Rect) {
        let end = |w: f32| rect(pill.r - END - w - 1., fit::top(), pill.r - END + 1., fit::top() + fit::high());
        if let Some(song) = self.last.as_ref().filter(|_| self.bars_much() > 0.01) {
            on.extend(self.canvas.stage_layer(Lies::Over, end(BARS), || self.bars(pill, song.playing, 1.)).map(|r| (On::Bars(pill.r), r)));
        }
        for n in 0..self.near.len().min(2) {
            on.extend(self.canvas.stage_layer(Lies::Over, self.near_place(n).inset(-2., 0.), || self.draw_near(n, 1.)).map(|r| (On::Near, r)));
        }
        if self.side.at > 0.5 {
            on.extend(self.canvas.stage_layer(Lies::Over, end(self.side_wide() + 2.), || self.time_left(pill, 1.)).map(|r| (On::Time(pill.r), r)));
            if self.song.at < 0.5 {
                on.extend(self.canvas.stage_layer(Lies::Over, small_cover(pill), || self.time_sign(pill, 1.)).map(|r| (On::Sign(pill.l), r)));
            }
        }
    }

    /// The layers of the song's own board.
    fn set_card(&mut self, on: &mut Vec<(On, Rect)>) -> bool {
        let (look, whole, own, pill) = (self.look, self.tune_full(), if self.square { 0. } else { TUNE_ROUND }, self.pill());
        on.extend(self.canvas.stage_ground(whole, own, &look).into_iter().map(|(p, r)| (On::Shape(p), r)));
        if self.canvas.drops.get() && look.glass && !self.square {
            on.extend(self.canvas.stage_layer(Lies::Within, pill, || self.canvas.parting(pill, pill.h() / 2., 1., &look)).map(|r| (On::Pill(pill), r)));
        }
        let Some(song) = self.last.clone() else {
            self.canvas.unseen();
            return false;
        };
        self.zones.clear();
        if let Some(aside) = self.canvas.stage_open(whole) {
            self.words(whole, &song, 1.);
            self.canvas.part(1., 0.);
            on.extend(self.canvas.stage_shut(Lies::Within, aside).map(|r| (On::Words, r)));
        }
        on.extend(self.canvas.stage_rim(whole, own, &look).into_iter().map(|(p, r)| (On::Shape(p), r)));
        let time = self.small().0;
        let (middle, half) = (dot(self.middle(), fit::top() + 58.), self.canvas.figures_wide(&time) * fit::figures() / 2. + 8.);
        let r = rect(middle.x - half, middle.y - 12., middle.x + half, middle.y + 12.);
        on.extend(self.canvas.stage_layer(Lies::Over, r, || self.canvas.figures(&time, middle, fit::figures(), look.text)).map(|r| (On::Clock(false), r)));
        self.set_ends(on, pill);
        let spot = self.card_cover(whole);
        self.set_cover(on, spot);
        true
    }

    /// Where the cover is on the song's own board.
    fn card_cover(&self, r: Rect) -> Rect {
        rect(r.l + EDGE, fit::top() + EDGE, r.l + EDGE + 64., fit::top() + EDGE + 64.)
    }

    /// Works the way out from where all stands now, and hands it over.
    fn play(&mut self, now: u64) {
        const EVERY: u64 = 8;
        let was = (self.open, self.full, self.swell, self.song, self.side, self.tune, self.loud, self.tells, self.come, self.noted, self.near_at);
        let mut film = vec![self.moment()];
        for n in 1..160 {
            let moves = self.glide(now + n * EVERY, false);
            film.push(self.moment());
            if !moves {
                break;
            }
        }
        (self.open, self.full, self.swell, self.song, self.side, self.tune, self.loud, self.tells, self.come, self.noted, self.near_at) = was;
        if !self.canvas.stage_play(&film, EVERY as f32) {
            self.staged = None;
            self.redraw();
        }
    }

    /// Where everything on the stage is at this moment.
    fn moment(&self) -> Moment {
        let (shape, round) = self.shape();
        let card = self.staged.as_ref().is_some_and(|s| s.card);
        let (board, p) = if card { (self.tune_full(), self.tune.at) } else { (self.board(), self.open.at) };
        let k = self.canvas.corner_now(shape, round, &self.look);
        let whole = self.canvas.corner_now(board, if card { TUNE_ROUND } else { ROUND }, &self.look);
        let c = if self.square { 1. } else { k / whole.max(1.) };
        let (spot, much) = self.last.as_ref().map_or((self.cover_place(), 0.), |_| self.cover_way());
        let (middle, size) = self.clock_way(shape);
        let stand = |on: &On, r: Rect| match *on {
            On::Shape(piece) => self.canvas.piece(piece, r, board, shape, c, p),
            // The small piece is drawn out with the shape while it goes over into the large one.
            On::Pill(was) => Stand::drawn(r, was, shape, 1. - pour::soft(p, 0.005, 0.09)),
            On::Words => {
                let there = pour::soft(p, 0.55, 0.95);
                Stand::low((1. - there) * 6., there)
            }
            On::Bars(end) => Stand { x: shape.r - end, y: 0., wide: 1., high: 1., clear: self.bars_much() * self.ends() },
            On::Time(end) => Stand { x: shape.r - end, y: 0., wide: 1., high: 1., clear: self.time_much() * self.ends() },
            On::Sign(end) => Stand { x: shape.l - end, y: 0., wide: 1., high: 1., clear: self.sign_much() * self.ends() },
            On::Near => Stand { x: 0., y: 0., wide: 1., high: 1., clear: self.near_there() },
            On::Part(part, at, there) => {
                let there = (there * self.comes(part, at)).clamp(0., 1.);
                Stand::low((1. - there) * 10., there)
            }
            On::Clock(large) => {
                let k = size / if large { self.tall() } else { fit::figures() };
                let (w, h) = (r.w() * k / 2., r.h() * k / 2.);
                // The place it was drawn around is the middle of its layer but for a part of a point.
                let (x, y) = (middle.x + ((r.l + r.r) / 2. - self.middle()) * k, middle.y + ((r.t + r.b) / 2. - fit::top() - 58.) * k);
                Stand::onto(r, rect(x - w, y - h, x + w, y + h), if large { pour::soft(size, fit::figures() + 0.5, fit::figures() + 9.) } else { (1. - pour::soft(size, fit::figures() + 5., fit::figures() + 15.)) * self.clock_there() })
            }
            On::Cover(small) => {
                let was = if card { self.card_cover(board) } else { self.canvas_flip(self.cover_place()) };
                let k = spot.w() / was.w();
                Stand { x: spot.l - (was.l - r.l) * k - r.l, y: spot.t - (was.t - r.t) * k - r.t, wide: k, high: k, clear: much * if small { 1. - pour::soft(p, 0.2, 0.4) } else { pour::soft(p, 0.02, 0.2) } }
            }
        };
        let at = self.staged.as_ref().map_or(Vec::new(), |s| s.on.iter().map(|(on, r)| stand(on, *r)).collect());
        Moment { shape: self.canvas.cut_of(shape, &self.look), round: k, at }
    }

    /// The parts of the PC follow what is read of them, the fan turns as fast as the card works.
    fn live(&mut self, passed: f32) {
        crate::parts::look();
        let (names, load) = crate::parts::now();
        let slow = |at: &mut f32, aim: f32| *at += (aim - *at) * (1. - (-passed / 260.).exp());
        let (across, rows) = crate::parts::fields(load.cores.len().max(1));
        let aims = crate::parts::spread(&load.cores, across * rows);
        self.cores.resize(aims.len(), 0.);
        for (at, aim) in self.cores.iter_mut().zip(aims) {
            slow(at, aim);
        }
        let given = &self.given.now;
        // What the lines carry is told on a scale that also shows little: each tenfold is as much more.
        let busy = |bytes: u64| ((bytes.max(1) as f32 / 20_000.).log10() / 4.).clamp(0., 1.);
        let aims = [load.processor, load.memory, load.graphics.unwrap_or(0.), busy(load.drive.unwrap_or(0)), busy(given.down.max(given.up)), names.sticks.len() as f32];
        for (at, aim) in self.levels.iter_mut().zip(aims) {
            slow(at, aim);
        }
        let seconds = passed / 1000.;
        self.turned[0] = (self.turned[0] + seconds * (0.12 + 1.5 * self.levels[2])).fract();
        for (line, level) in [(1, 3), (2, 4)] {
            self.turned[line] = (self.turned[line] + seconds * (0.05 + 0.5 * self.levels[level])).fract();
        }
    }

    /// What stands at the right end of the small notch: the time that is left, or a login code.
    fn beside(&self) -> String {
        if !self.given.code.is_empty() {
            return self.given.code.clone();
        }
        if let Some(end) = self.given.timer {
            let left = end.saturating_sub(ticks()).div_ceil(1000);
            return crate::timer::said(left);
        }
        if self.given.rang { crate::words::said("Time is up").into() } else { String::new() }
    }

    // ------------------------------------------------------------ the mouse

    /// The mouse in this window's own measure.
    fn mouse(&self) -> Dot {
        let (mut p, mut r) = (POINT::default(), RECT::default());
        unsafe {
            _ = GetCursorPos(&mut p);
            _ = GetWindowRect(self.hwnd, &mut r);
        }
        let s = self.canvas.scale();
        dot((p.x - r.left) as f32 / s, (p.y - r.top) as f32 / s)
    }

    /// The mouse came onto the strip under the notch: look where it is until it is gone again.
    fn near(&mut self) {
        if self.lent {
            return;
        }
        if !self.wants && !self.tunes {
            let p = self.mouse();
            let (shape, _) = self.shape();
            let on = |r: Rect| p.x >= r.l - 4. && p.x < r.r + 4. && p.y < r.b + 2.;
            if !on(shape) {
                return;
            }
        }
        if fit::hides() {
            // Out of sight until the mouse reaches the edge there: it comes, and goes again once nobody wants it.
            self.leans = self.leans.max(ticks() + 900);
            self.wake();
        }
        unsafe { SetTimer(Some(self.hwnd), 5, 30, None) };
        self.watch();
    }

    /// While the mouse is near, and as long as something is open: what should be open now?
    fn watch(&mut self) {
        let (now, p) = (ticks(), self.mouse());
        let (shape, _) = self.shape();
        let within = |r: Rect, more: f32| p.x >= r.l - more && p.x < r.r + more && p.y < r.b + more;
        let pressed = unsafe { [VK_LBUTTON, VK_RBUTTON].iter().any(|b| GetAsyncKeyState(b.0 as i32) as u16 & 0x8000 != 0) };
        let (was, tuned) = (self.over, self.tunes);
        self.spent &= within(shape, 4.);
        if self.lent || self.spent {
            return;
        }
        if self.barred.is_some_and(|r| self.open.at < 0.05 && !under_mouse(&r)) {
            self.barred = None;
        }
        if self.wants {
            let on = within(self.board(), GRACE) && (self.open.at > 0.6 || within(shape, 40.));
            // Beside the board the window is only air: what lies behind it is pressed there, not this.
            self.let_through(!on && self.held.is_none() && self.pulled.is_none());
            if on || crate::menu::up() || self.pulled.is_some() || (pressed && self.held.is_some()) {
                self.away = 0;
            } else if self.pinned {
                if pressed {
                    self.shut();
                }
            } else if self.away == 0 {
                self.away = now;
            } else if now - self.away > AWAY {
                self.shut();
            }
            self.over = false;
        } else {
            // What lies over the strip, like the settings, has the mouse for itself.
            let free = self.barred.is_none() && !crate::menu::up() && crate::panel::shown().is_none() && uncovered();
            // On the song's own board the sound is set by hand: the large one does not come over it.
            let on_song = free && self.tunes && within(shape, GRACE);
            let on_small = free && self.come.at > 0.5 && self.heads.is_none() && !self.tunes && within(shape, if self.open.at > 0.05 { 0. } else { 4. });
            self.over = on_small;
            if !on_small {
                self.rests = 0;
            } else if self.rests == 0 {
                self.rests = now;
                if !self.canvas.snapping() {
                    self.prepare();
                }
            }
            if on_small && now - self.rests >= if self.open.at > 0.05 { 0 } else { REST } && !pressed {
                self.reveal(false);
            } else if on_song {
                self.away = 0;
            } else if self.tunes && (self.held.is_some() || now < self.louds) {
                self.away = 0;
            } else if self.tunes {
                if self.away == 0 {
                    self.away = now;
                } else if now - self.away > AWAY {
                    self.tunes = false;
                }
            }
        }
        if !self.wants && (self.tunes || tuned) {
            // Beside the song's board the mouse is for what lies behind.
            let on = self.tunes && within(shape, 0.);
            self.let_through(!on && self.held.is_none());
        }
        if was != self.over || self.tunes != tuned {
            self.wake();
        }
        if self.visits.is_some() && !self.wants && self.open.at < 0.01 && !self.lent && now > self.leans {
            // Small again: it goes back to the first screen, and the clock of the other one stands there again.
            self.head(None, Then::Rest);
        }
        if self.note.is_some() && !self.says() {
            // It has been said: the notch goes back to what it was.
            self.wake();
        }
        let hides = fit::hides() && self.visits.is_none();
        if hides && self.come.at > 0.5 && !self.comes_out(now) {
            self.wake();
        }
        if !(hides && self.come.at > 0.5) && !self.wants && !self.tunes && !self.over && self.rests == 0 && self.open.at < 0.01 && self.barred.is_none() && self.visits.is_none() && self.heads.is_none() && self.note.is_none() {
            unsafe { _ = KillTimer(Some(self.hwnd), 5) };
        }
    }

    fn go_to(&mut self, screen: Option<RECT>) {
        self.visits = screen;
        self.song = Way::rest((screen.is_none() && self.last.is_some() && self.given.shown) as u8 as f32);
        self.side = Way::rest((screen.is_none() && !self.beside().is_empty()) as u8 as f32);
        VISITS.set(screen.map(|r| (r.left, r.top)));
        self.canvas.unsnap();
        self.place();
        crate::second::redraw();
    }

    /// The screen the mouse is on, when it is another one than the first.
    fn under(&self) -> Option<RECT> {
        Some(crate::base::here()).filter(|s| !s.first).map(|s| s.all)
    }

    /// Opens the board. `stays`: until something else is pressed.
    fn reveal(&mut self, stays: bool) {
        self.pinned |= stays;
        (self.spent, self.barred) = (false, None);
        if self.wants || self.hides || self.lent {
            return;
        }
        // A menu that is still up belonged to what was there before.
        crate::menu::hide();
        (self.wants, self.tunes, self.away, self.rests) = (true, false, 0, 0);
        crate::pace::begin("notch opens", 700);
        if !self.canvas.snapping() {
            self.prepare();
        }
        self.let_through(false);
        crate::bar::weather_again(1800);
        unsafe { SetTimer(Some(self.hwnd), 5, 30, None) };
        crate::toast::aside(self.on_screen(self.board()));
        crate::pop::press(crate::pop::GONE);
        self.ask();
        self.wake();
    }

    /// Glass takes its picture of what is behind while the mouse rests on the small notch, beside everything that moves.
    fn prepare(&mut self) {
        crate::parts::look();
        if self.open.at >= 0.02 || !self.look.sees() {
            return;
        }
        let mut at = RECT::default();
        unsafe { _ = GetWindowRect(self.hwnd, &mut at) };
        // As tall as Start may be, which can follow the board.
        at.bottom = at.top + (crate::find::all() * self.canvas.scale()) as i32;
        let b = self.board();
        self.canvas.snap_soon(at, &[(b, self.look.corner(ROUND, b.h()))], self.look.dark);
    }

    /// Something else was opened from here: the board goes, once, and does not come back under a mouse that lies there.
    fn done(&mut self) {
        if self.wants || self.open.at > 0.01 {
            let small = self.wide() / 2. + 12.;
            self.barred = Some(self.on_screen(rect(self.middle() - small, 0., self.middle() + small, fit::strip() + 4.)));
            unsafe { SetTimer(Some(self.hwnd), 5, 30, None) };
            self.shut();
        }
    }

    fn shut(&mut self) {
        if self.wants && !self.lent {
            crate::pace::begin("notch closes", 600);
        }
        (self.wants, self.pinned, self.held, self.away, self.arranges, self.pulled, self.pressed_at) = (false, false, None, 0, false, None, None);
        if self.paged > 0. {
            crate::sheet::leave();
        }
        if std::mem::take(&mut self.keyed) {
            crate::away::hand(self.hwnd);
        }
        self.heat(None);
        self.let_through(true);
        self.wake();
    }

    /// The page of something, whichever part of it is on the board.
    fn turn_to(&mut self, what: usize) {
        let hit = self.zones.iter().map(|z| z.1).find(|h| match what {
            1 => *h == Hit::Notes,
            3 => matches!(h, Hit::Part(_)),
            4 => *h == Hit::Screen,
            5 => *h == Hit::Moon,
            6 => *h == Hit::Sky,
            _ => false,
        });
        if let Some(hit) = hit {
            self.press(hit);
        }
    }

    fn on_screen(&self, r: Rect) -> RECT {
        let mut at = RECT::default();
        unsafe { _ = GetWindowRect(self.hwnd, &mut at) };
        let s = self.canvas.scale();
        RECT { left: at.left + (r.l * s) as i32, top: at.top + (r.t * s) as i32, right: at.left + (r.r * s) as i32, bottom: at.top + (r.b * s) as i32 }
    }

    /// Asks for what takes a moment to know: the radios, the brightness, the programs in the background.
    fn ask(&mut self) {
        let (window, size) = (Win::of(self.hwnd), (32. * self.canvas.scale()).round() as i32);
        std::thread::spawn(move || {
            crate::system::warm();
            window.send(WM_AIR, 0, crate::sheet::air());
            window.tell(WM_LIGHT, crate::system::brightness(None).map_or(1000, |b| b as usize));
        });
        if self.looked == 0 || ticks() - self.looked > 20_000 {
            self.looked = ticks();
            std::thread::spawn(move || {
                let first = crate::procs::look(&[], 0);
                let all: Vec<String> = crate::procs::background(&first).into_iter().map(|a| a.path).filter(|p| !p.is_empty()).take(5).collect();
                window.send(WM_BEHIND, 0, all.clone());
                crate::tasks::want_icons(window, WM_ICON, all, size);
            });
        }
    }

    fn heat(&mut self, hot: Option<Hit>) {
        if hot != self.hot {
            (self.was, self.hot, self.warm) = (self.hot, hot, ticks());
            self.wake();
        }
    }

    /// How much light lies on a thing because the mouse is on it, or was a moment ago.
    fn lit(&self, hit: Hit) -> f32 {
        let part = crate::rules::ease(ticks().saturating_sub(self.warm) as f32 / 140.);
        if self.hot == Some(hit) { part } else if self.was == Some(hit) { 1. - part } else { 0. }
    }

    /// A key on the open board. The arrows go to the nearest thing on that side, Tab to the next one, Enter presses.
    /// On the sound and the brightness, left and right change them.
    fn key(&mut self, key: VIRTUAL_KEY) {
        if self.paged > 0. || crate::base::repeats() && matches!(key, VK_RETURN | VK_SPACE) {
            return;
        }
        self.ringed = true;
        let arabic = crate::words::arabic();
        let (side, down) = match key {
            VK_LEFT => (if arabic { 1. } else { -1. }, 0.),
            VK_RIGHT => (if arabic { -1. } else { 1. }, 0.),
            VK_UP => (0., -1.),
            VK_DOWN => (0., 1.),
            _ => (0., 0.),
        };
        match (key, self.hot) {
            (VK_RETURN | VK_SPACE, Some(hit)) => return self.press(hit),
            (VK_LEFT | VK_RIGHT, Some(hit @ (Hit::Sound | Hit::Light))) => {
                let (from, to) = self.tracks[(hit == Hit::Light) as usize];
                let now = if hit == Hit::Light { self.bright.unwrap_or(50) as f32 } else { self.given.now.volume.unwrap_or(0) as f32 };
                return self.pull(hit, from + (to - from) * (now + 5. * side).clamp(0., 100.) / 100.);
            }
            _ => {}
        }
        let middle = |r: Rect| dot((r.l + r.r) / 2., (r.t + r.b) / 2.);
        let all: Vec<(Dot, Hit)> = self.zones.iter().map(|z| (middle(z.0), z.1)).collect();
        let Some(at) = self.hot.and_then(|h| all.iter().position(|z| z.1 == h)) else {
            // The first press lands on the switches, where the hand most often wants to go.
            let first = all.iter().find(|z| matches!(z.1, Hit::Tile(0))).or(all.first()).map(|z| z.1);
            return self.heat(first);
        };
        let next = if key == VK_TAB {
            let back = unsafe { GetAsyncKeyState(VK_SHIFT.0 as i32) } < 0;
            Some(all[(at + if back { all.len() - 1 } else { 1 }) % all.len()].1)
        } else if side != 0. || down != 0. {
            let from = all[at].0;
            let far = |p: Dot| {
                let (x, y) = (p.x - from.x, p.y - from.y);
                let (along, across) = (x * side + y * down, (x * down).abs() + (y * side).abs());
                (along > 3.).then_some(along + 2.5 * across)
            };
            all.iter().filter_map(|z| far(z.0).map(|f| (f, z.1))).min_by(|a, b| a.0.total_cmp(&b.0)).map(|z| z.1)
        } else {
            None
        };
        if next.is_some() {
            self.heat(next);
        }
    }

    fn at(&self, p: Dot) -> Option<Hit> {
        self.zones.iter().rev().find(|z| z.0.has(p)).map(|z| z.1)
    }

    fn pull(&mut self, hit: Hit, x: f32) {
        let part = pulled_to(self.tracks[(hit == Hit::Light) as usize], x);
        if hit == Hit::Light {
            let to = (part * 100.).round() as u32;
            self.bright = Some(to);
            // The screen takes its time to answer, so only the newest wish is passed on.
            static WISH: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(u32::MAX);
            if WISH.swap(to, std::sync::atomic::Ordering::Relaxed) == u32::MAX {
                std::thread::spawn(|| loop {
                    let to = WISH.load(std::sync::atomic::Ordering::Relaxed);
                    crate::system::brightness(Some(to));
                    if WISH.compare_exchange(to, u32::MAX, std::sync::atomic::Ordering::Relaxed, std::sync::atomic::Ordering::Relaxed).is_ok() {
                        break;
                    }
                });
            }
        } else {
            crate::system::set_volume(part);
            crate::bar::look_again();
            self.given.now.volume = Some((part * 100.).round() as u32);
            self.given.now.muted = false;
            self.volume = ((part * 100.).round() as u32, part == 0.);
            crate::beat::on(self.hwnd, 2);
        }
        self.redraw();
    }

    /// A page of the sheet opens over the group of the settings, out of the control that was pressed.
    fn page(&mut self, page: usize, hit: Hit) {
        let Some(from) = self.zones.iter().find(|z| z.1 == hit).map(|z| self.canvas_flip(z.0)) else { return };
        let b = self.board();
        // As wide as the column the control stands in. A day and the notifications leave the clock above them free.
        let under = matches!(page, DAY | NOTES | TASKS);
        let owner = match hit {
            Hit::Day(_) => CALENDAR,
            Hit::Note | Hit::Notes => NOTE,
            Hit::Card(part) => part,
            Hit::Length | Hit::Newquick => TIMER,
            _ if self.place_of(SWITCHES).is_none() => TIMER,
            _ => SWITCHES,
        };
        // The PC, the screen time and the sky come out of their own part and want the room of a whole panel.
        let large = page >= crate::sheet::LARGE;
        let own = if large { self.zones.iter().find(|z| z.1 == hit).map(|z| z.0) } else { self.place_of(owner) };
        let Some(own) = own else { return };
        let half = (own.w() / 2. + 18.).max(if large { 200. } else if under { 160. } else { 0. }).min(b.w() / 2. - 14.);
        let middle = ((own.l + own.r) / 2.).between(b.l + 14. + half, b.r - 14. - half);
        // The large clock stays free: a page steps to its side, or goes under it where there is no room for that.
        let (time, _) = self.small();
        let (m, clock) = (self.middle(), self.canvas.figures_wide(&time) * self.tall() / 2. + 16.);
        let (l, r) = if middle >= m { ((middle - half).max(m + clock), b.r - 14.) } else { (b.l + 14., (middle + half).min(m - clock)) };
        let beside = large && page != crate::sheet::LARGE + 1 && r - l >= 340.;
        let over = if beside {
            let wide = (2. * half).min(r - l);
            if middle >= m { rect(l, b.t + 14., l + wide, fit::top() + crate::board::tall() - 14.) } else { rect(r - wide, b.t + 14., r, fit::top() + crate::board::tall() - 14.) }
        } else {
            rect(middle - half, if under || large { fit::top() + crate::board::edge() + 108. } else { b.t + 14. }, middle + half, fit::top() + crate::board::tall() - 14.)
        };
        // A part goes as a whole, so one that is only touched at its side would leave a hole beside the page: the page
        // stops before it. One that is mostly under it is covered to its end.
        let clear = if beside { if middle >= m { (m + clock, b.r) } else { (b.l, m - clock) } } else { (b.l, b.r) };
        let mut over = over;
        let parts: Vec<Rect> = self.stood.iter().filter(|s| s.there.at > 0.01).map(|s| self.spot_of(s)).filter(|r| r.b > over.t && r.t < over.b).collect();
        for r in &parts {
            if r.r.min(over.r) - r.l.max(over.l) >= 0.5 * r.w() {
                over.l = over.l.min((r.l - 10.).max(clear.0 + 14.));
                over.r = over.r.max((r.r + 10.).min(clear.1 - 14.));
            }
        }
        // What stays beside it has the room between two parts; a part's ground goes 4 beyond its place.
        for r in &parts {
            if r.r.min(over.r) - r.l.max(over.l) < 0.5 * r.w() {
                if r.l < over.l && r.r + 16. > over.l && over.r - r.r - 16. >= 300. {
                    over.l = r.r + 16.;
                } else if r.r > over.r && r.l - 16. < over.r && r.l - 16. - over.l >= 300. {
                    over.r = r.l - 16.;
                }
            }
        }
        self.page_over = over;
        crate::pace::begin("page opens", 500);
        let at = self.canvas_flip(over);
        let (from, at) = (self.on_screen(from), self.on_screen(at));
        crate::sheet::inside(page, from, at);
        self.heat(None);
    }

    fn press(&mut self, hit: Hit) {
        use crate::media::Key;
        match hit {
            Hit::Previous => crate::bar::media_key(Key::Previous),
            Hit::Play => crate::bar::media_key(Key::PlayPause),
            Hit::Next => crate::bar::media_key(Key::Next),
            Hit::Tile(i @ (0 | 1)) => {
                let now = if i == 0 { &mut self.air.0 } else { &mut self.air.1 };
                match now {
                    Some(on) => {
                        *on = !*on;
                        crate::sheet::air_turn(i == 0, *on);
                        // Looked at again when it had its time: a radio that Windows keeps as it was is shown as it is.
                        if !crate::base::demo() {
                            let window = Win::of(self.hwnd);
                            std::thread::spawn(move || {
                                for wait in [2000, 4000] {
                                    std::thread::sleep(std::time::Duration::from_millis(wait));
                                    window.send(WM_AIR, 0, crate::sheet::air());
                                }
                            });
                        }
                    }
                    None => self.page(if i == 0 { 4 } else { 3 }, hit),
                }
            }
            // Only Windows ends its own: its page for it opens.
            Hit::Tile(2) if !crate::toast::is_quiet() && crate::notes::calmed() => {
                self.done();
                _ = open("ms-settings:notifications", "");
            }
            Hit::Tile(2) => crate::toast::quiet(!crate::toast::is_quiet()),
            Hit::Tile(3) => crate::bar::awake(!self.given.awake),
            Hit::Tile(4) if self.nightly() => {
                // Refused in every way: the page says so.
                if !crate::system::night(crate::system::warm_known() != Some(true)) {
                    self.page(1, hit);
                }
                self.redraw();
            }
            Hit::Tile(4) => crate::bar::timer(if self.given.timer.is_some() { None } else { Some(0) }),
            // The board makes way for what the windows do.
            Hit::Tile(_) => {
                self.done();
                crate::sheet::tiling(|s| s.tiling = !s.tiling);
            }
            // Network, Bluetooth, quiet, awake, timer, tiling, sound, display: as the sheet counts its pages.
            Hit::Arrow(4) if self.nightly() => self.page(1, Hit::Tile(4)),
            Hit::Arrow(i) => self.page([4, 3, 7, 8, 9, 6, 0, 1][i.min(7)], if i < 6 { Hit::Tile(i) } else if i == 6 { Hit::Sound } else { Hit::Light }),
            Hit::Foot(3) => self.page(crate::sheet::LARGE + 2, hit),
            Hit::Mute => {
                crate::system::toggle_mute();
                crate::bar::look_again();
            }
            Hit::Light if self.bright.is_none() => self.page(1, hit),
            Hit::Sound | Hit::Light => {}
            Hit::Foot(2) => self.page(5, hit),
            Hit::Foot(0) => {
                self.shut();
                crate::find::toggle();
            }
            Hit::Foot(_) => self.arrange(true),
            Hit::Done => self.arrange(false),
            Hit::Every => {
                self.done();
                crate::edit::open();
            }
            Hit::Usual => {
                self.board = Board::read(crate::board::USUAL);
                self.keep();
            }
            Hit::Gone(part) => {
                self.board = self.board.without(part);
                self.keep();
            }
            Hit::Add(part) => {
                if let Some(board) = self.board.somewhere(part, self.most) {
                    self.board = board;
                    self.keep();
                }
            }
            Hit::Whole(_) => {}
            Hit::Quick(n) => crate::bar::timer(Some(n)),
            Hit::Halt => crate::bar::timer(None),
            Hit::Length | Hit::Newquick => {
                self.page(9, hit);
                crate::sheet::type_time(hit == Hit::Newquick);
            }
            Hit::Card(part) => match PARTS[part].name {
                "bin" => {
                    self.done();
                    _ = open("shell:RecycleBinFolder", "");
                }
                "disk" => {
                    self.done();
                    _ = open("shell:MyComputerFolder", "");
                }
                "keyboard" => crate::system::next_keyboard(),
                "address" => crate::find::copy(&self.given.now.address.map(|n| n.to_string()).join(".")),
                "todo" => self.page(TASKS, hit),
                "hijri" | "year" | "world" => self.page(crate::sheet::LARGE + 1, hit),
                "prayer" | "sun" => self.page(crate::sheet::LARGE + 5, hit),
                "network" | "ping" | "uptime" | "battery" => self.page(crate::sheet::LARGE + 3, hit),
                _ => {}
            },
            Hit::Program(i) => {
                if let Some(path) = self.programs.get(i) {
                    crate::tasks::start(path);
                    self.done();
                }
            }
            Hit::Clock => self.page(crate::sheet::LARGE + 1, hit),
            Hit::Day(day) => {
                let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
                crate::sheet::of_day(crate::panel::day_number(now.wYear as i64, now.wMonth as i64, day as i64));
                self.page(DAY, hit);
            }
            // What arrived last opens its program, as in the list; the arrow leads to the list.
            Hit::Note => match crate::notes::recent().into_iter().next().filter(|n| crate::notes::allowed() && !n.from.is_empty()) {
                Some(note) => {
                    self.done();
                    note.answer(note.by, note.launch.clone(), None);
                    crate::notes::remove(note.id);
                }
                // With nothing new the card shows what there is to do, and that is where it leads.
                None if !(crate::notes::allowed() && !crate::notes::recent().is_empty()) && !crate::lists::open_things().is_empty() => self.page(TASKS, hit),
                None => self.page(NOTES, hit),
            },
            Hit::Notes => self.page(NOTES, hit),
            Hit::Sky => {
                crate::bar::weather_again(600);
                self.page(crate::sheet::LARGE + 6, hit);
            }
            Hit::Moon => self.page(crate::sheet::LARGE + 5, hit),
            Hit::Screen => self.page(crate::sheet::LARGE + 4, hit),
            Hit::Part(_) => self.page(crate::sheet::LARGE + 3, hit),
        }
        self.redraw();
    }

    // ------------------------------------------------------------ drawing

    fn paint(&mut self) {
        // Start draws this one along with its own picture: a second one for the same moment would come too late.
        let lent = self.lent && self.apart.is_none();
        if lent && self.full.at > 0.01 && !self.along {
            return;
        }
        if let Some(s) = self.staged.as_ref().filter(|s| s.drawn.is_none()) {
            // Only the sound can change on the way, when it is pressed again at once.
            if s.card
                && (s.level - self.level).abs() > 0.3
                && let Some((n, on)) = s.on.iter().enumerate().find(|(_, o)| matches!(o.0, On::Words))
                && let (Some(song), r) = (self.last.clone(), on.1)
                && self.canvas.begin(rgb(0, 0.))
            {
                self.canvas.touched(None);
                self.canvas.mirror(false, self.most + 2. * ROOM);
                match self.canvas.stage_again(n) {
                    Some(aside) => {
                        self.zones.clear();
                        self.words(r, &song, 1.);
                        self.canvas.part(1., 0.);
                        self.canvas.stage_anew(n, aside);
                    }
                    None => _ = self.canvas.unseen(),
                }
                let level = self.level;
                self.staged.iter_mut().for_each(|s| s.level = level);
            }
            return;
        }
        let given = crate::bar::given().unwrap_or_else(|| self.given.clone());
        if self.given.shown && !given.shown {
            self.gone = ticks();
            crate::beat::on(self.hwnd, 2);
        } else if !self.given.shown && given.shown {
            crate::beat::on(self.hwnd, 2);
        }
        if given.song.is_some() && given.shown {
            self.last = given.song.clone();
        }
        self.given = given;
        // Asked for by the person: the same words the board would say, short.
        let near: Vec<(usize, u16, String)> = self.settings.near.iter().filter_map(|name| {
            let part = crate::board::number(name)?;
            let (_, _, says, _) = crate::bar::said(std::slice::from_ref(name)).into_iter().next()?;
            let says = if name == "weather" { says.split("  ").next().unwrap_or_default().to_string() } else { crate::words::said(&says).to_string() };
            // The weather's own sign is what the sky is now, and at night no sun.
            let w = &self.given.weather;
            let sign = if name != "weather" || w.town.is_empty() { PARTS[part].sign } else if w.code == 0 && w.night() { 0xE708 } else { crate::weather::sky(w.code).1 };
            Some((part, sign, says))
        }).collect();
        if near != self.near {
            self.near = near;
            crate::beat::on(self.hwnd, 2);
        }
        let aside = self.beside();
        if aside.is_empty() != (self.side.at < 0.5) {
            crate::beat::on(self.hwnd, 2);
        }
        if !aside.is_empty() {
            self.aside = aside;
        }
        if !self.canvas.begin(rgb(0, 0.)) {
            return;
        }
        self.canvas.touched(self.hot.and_then(|h| self.zones.iter().rev().find(|z| z.1 == h).map(|z| z.0)));
        if self.canvas.lost.replace(false) {
            self.cover = (0, Vec::new());
            self.icons.values_mut().for_each(|i| i.1 = None);
        }
        if self.cover.0 != self.given.cover
            && self.given.cover != 0
            && let Some(cover) = crate::bar::cover()
        {
            self.cover = (self.given.cover, [48, 128, i32::MAX].iter().filter_map(|side| self.canvas.bitmap(&smaller(&cover, *side))).collect());
        }
        self.canvas.veil(1. - self.hidden.at);
        self.canvas.mirror(false, self.most + 2. * ROOM);
        self.zones.clear();
        let look = self.look;
        let (shape, round) = self.shape();
        // ---- the ground: one shape
        if lent {
            self.leaving();
            self.canvas.end();
            return;
        }
        // The glass is made for the larger of what it is and what it will be, once, while the board changes.
        let (b, half) = (self.board(), self.board_aim() / 2.);
        let still = self.spread.rests(half / 50.) && self.shelf.rests(self.arranges as u8 as f32);
        let whole = if still { b } else { rect(ROOM.min(b.l), b.t, (ROOM + self.most).max(b.r), fit::top() + crate::board::tall() + if self.shelf.at > 0. { SHELF } else { 0. }) };
        // The small piece goes out within the first bit of the way.
        let grown = pour::soft(self.open.at, 0.005, 0.09).max(pour::soft(self.tune.at, 0.005, 0.09));
        if grown > 0. {
            if self.open.at > 0.005 {
                self.canvas.through(shape, round, whole, ROUND, &look);
            } else {
                self.canvas.through(shape, round, self.tune_full(), TUNE_ROUND, &look);
            }
            self.canvas.parting(shape, if self.square { 0. } else { round }, 1. - grown, &look);
        } else {
            self.canvas.surface(shape, round, &look);
        }
        // ---- what stands on it
        if self.full.at > 0.01 {
            // Grown, all of it lies within. On the way a straight cut is enough: nothing stands in the corners.
            let cut = self.open.at < 0.98 || self.shelf.at > 0.01 && self.shelf.at < 0.99;
            if cut {
                self.canvas.push(rect(shape.l + 3., shape.t, shape.r - 3., shape.b - 3.));
            }
            self.things();
            if cut {
                self.canvas.pop();
            }
        }
        if self.full.at <= 0.01 && !self.wants {
            self.canvas.forget();
        }
        self.clock(shape);
        self.cover_and_song(shape);
        self.timer(shape);
        self.noting(shape);
        self.clear_below(shape);
        self.spoken(shape);
        self.canvas.end();
    }

    /// Through the style Clear everything beneath is seen sharply: the widgets on the desktop make way while the notch is
    /// open, or their words would lie across its own.
    fn clear_below(&self, shape: Rect) {
        let over = (self.wants && self.look.shape == Shape::Clear).then(|| {
            let (mut at, r) = (RECT::default(), crate::speak::pixels(&self.canvas, shape));
            _ = unsafe { GetWindowRect(self.hwnd, &mut at) };
            RECT { left: at.left + r.left, top: at.top + r.top, right: at.left + r.right, bottom: at.top + r.bottom }
        });
        crate::desk::under(0, over);
    }

    /// A day of the month in full, for a screen reader: "Thursday 31 December, today, 2 entries".
    fn day_said(&self, day: u32) -> String {
        use windows::Win32::System::SystemInformation::GetLocalTime;
        let now = unsafe { GetLocalTime() };
        let when = windows::Win32::Foundation::SYSTEMTIME { wYear: now.wYear, wMonth: now.wMonth, wDay: day as u16, ..Default::default() };
        let mut says = crate::bar::day_long(&when);
        if day == now.wDay as u32 {
            says += &format!("{}{}", crate::words::comma(), crate::words::said("today"));
        }
        let entries = crate::lists::days_of(&format!("{}-{:02}-", now.wYear, now.wMonth)).iter().filter(|d| **d == day).count();
        if entries > 0 {
            says += &format!("{}{}", crate::words::comma(), crate::words::count("{} entries", entries as u64));
        }
        says
    }

    /// What is here for a screen reader.
    fn spoken(&self, shape: Rect) {
        if crate::speak::asked() {
            // The board is mirrored in Arabic and its places are kept as they are drawn; the small notch is not.
            self.canvas.mirror(crate::words::arabic() && self.full.at.max(self.wants as u8 as f32) > 0.01, self.most + 2. * ROOM);
            let parts = crate::speak::parts(&self.canvas, self.zones.iter().copied(), |hit, p| {
                let name = match hit {
                    Hit::Previous => "Previous",
                    Hit::Play => "Play",
                    Hit::Next => "Next",
                    Hit::Sound => "Volume",
                    Hit::Mute => "Mute",
                    // A screen without a brightness to set has the way to the night light in this place.
                    Hit::Light if self.bright.is_none() => {
                        p.name = format!("{}, {}", crate::words::said("Night light"), crate::words::said(if crate::system::warm_known() == Some(true) { "On" } else { "Off" }));
                        return;
                    }
                    Hit::Light => "Brightness",
                    Hit::Day(day) => {
                        p.name = self.day_said(day);
                        return;
                    }
                    Hit::Foot(n) => ["Search", "Settings", "Power", "Background apps"][n.min(3)],
                    Hit::Gone(_) => "Remove",
                    // Several of them stand here: each says what it is the rest of.
                    Hit::Arrow(i) => {
                        let of = match i {
                            6 => crate::words::said("Volume").into_owned(),
                            7 => crate::words::said(if self.bright.is_none() { "Night light" } else { "Brightness" }).into_owned(),
                            _ => self.zones.iter().find(|z| z.1 == Hit::Tile(i)).map(|z| self.canvas.words_on(z.0)).unwrap_or_default(),
                        };
                        p.name = format!("{}, {}", of.split(", ").next().unwrap_or_default(), crate::words::said("More"));
                        return;
                    }
                    _ => return,
                };
                p.name = name.into();
                if hit == Hit::Sound && self.given.now.volume.is_some() || hit == Hit::Light {
                    p.kind = crate::speak::Kind::Slider;
                    p.says = if hit == Hit::Light { self.bright } else { self.given.now.volume.map(|v| v as u32) }.map_or(String::new(), |v| format!("{v}%"));
                }
            });
            self.canvas.mirror(false, self.most + 2. * ROOM);
            // Small it is one thing: the time and what stands beside it, and a press opens it.
            let parts = if parts.is_empty() { {
                let time = clock_of(&self.canvas, self.settings.seconds).0;
                crate::speak::parts(&self.canvas, [(shape, ())], |_, p| p.name = if p.name.is_empty() { time.clone() } else { format!("{time}, {}", p.name) })
            } } else { parts };
            crate::speak::note(self.hwnd, "Notch", parts);
        }
    }

    /// Start has the glass: what stood beside the clock goes, and what was on the board goes out within it, one after another.
    fn leaving(&mut self) {
        let Some((glass, round)) = crate::find::glass() else { return };
        let mut at = RECT::default();
        unsafe { _ = GetWindowRect(self.hwnd, &mut at) };
        let s = self.canvas.scale();
        let glass = rect((glass.left - at.left) as f32 / s, (glass.top - at.top) as f32 / s, (glass.right - at.left) as f32 / s, (glass.bottom - at.top) as f32 / s);
        let (shape, _) = self.shape();
        if self.full.at > 0.01 {
            self.canvas.veil(pour::soft(self.full.at, 0.3, 1.));
            let begun = self.canvas.within(glass, round);
            self.things();
            self.cover_and_song(shape);
            self.canvas.whole_again(begun);
        } else if self.open.at < 0.02 {
            self.cover_and_song(shape);
            self.timer(shape);
        }
    }

    /// The clock: the same figures, small in the notch and large on the board, and all sizes on the way.
    fn clock(&self, shape: Rect) {
        let (at, size) = self.clock_way(shape);
        let text = self.look.text;
        self.canvas.figures(&self.small().0, at, size, alpha(text, text.a * self.clock_there()));
    }

    /// How large the clock stands on the board: 72, and less when the time is longer, with seconds and AM or PM, so that it
    /// never leaves the middle column.
    fn tall(&self) -> f32 {
        let (time, _) = self.small();
        let wide: String = time.chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect();
        (crate::board::MIDDLE / self.canvas.figures_wide(&wide).max(0.1)).min(72.)
    }

    fn clock_way(&self, shape: Rect) -> (Dot, f32) {
        let p = self.open.at;
        let (m, small) = (self.middle(), (shape.b.min(fit::top() + fit::high() + 3.) + fit::top()) / 2.);
        (dot(m, mix(small, fit::top() + crate::board::edge() + 34., p)), mix(fit::figures(), self.tall(), p))
    }

    /// The cover travels from its end of the small notch to its place on the board; the rest of the song comes after it.
    fn cover_way(&self) -> (Rect, f32) {
        let (from, small) = (small_cover(self.pill()), self.tuned());
        let (out, tune, open) = (pour::soft(self.song.at, 0.35, 0.95), self.tune.at.clamp(0., 1.), self.open.at.clamp(0., 1.));
        let tuned = self.card_cover(small);
        let spot = between(between(from, tuned, tune), self.canvas_flip(self.cover_place()), pour::soft(open, 0.1, 1.));
        // On its way it never leaves the shape.
        let (shape, _) = self.shape();
        let edge = mix(4., 20., open);
        let to = if open > 0.02 { spot.l.min(shape.r - edge - spot.w()).max((shape.l + edge).min(from.l)) } else { spot.l };
        let spot = rect(to, spot.t, to + spot.w(), spot.b);
        let much = (out.max(tune) * self.tells.at.clamp(0., 1.) * self.unsaid()).max(if self.wants || self.open.at > 0.3 { pour::soft(self.open.at, 0.1, 0.5) } else { 0. });
        // It goes when a page comes over its column, and when the song has no place on the board.
        let covered = self.place_of(MUSIC).is_some_and(|m| m.l < self.page_over.r && m.r > self.page_over.l && m.b > self.page_over.t);
        let much = if covered { much * (1. - turned(self.paged)) } else { much };
        let much = if self.place_of(MUSIC).is_none() { much * (1. - pour::soft(open, 0., 0.3)) } else { much };
        (spot, much)
    }

    fn cover_on(&self, spot: Rect, round: f32, much: f32) {
        let look = self.look;
        let large = spot.w() * self.canvas.scale();
        match (self.cover.1.iter().find(|b| unsafe { b.GetSize().width } >= large).or(self.cover.1.last()), much > 0.01) {
            (Some(bitmap), true) => self.canvas.picture(bitmap, spot, round, much),
            (None, true) => {
                self.canvas.fill(spot, alpha(look.accent, much), round);
                self.canvas.icon(0xE8D6, spot, spot.h() * 0.42, alpha(look.on_accent, much));
            }
            _ => {}
        }
    }

    /// What stands beside the clock belongs to the small notch alone.
    fn ends(&self) -> f32 {
        (1. - self.tune.at * 2.).max(0.) * (1. - self.open.at * 4.).max(0.) * self.tells.at.clamp(0., 1.) * self.unsaid()
    }

    /// How much of the ends is free of what it says for a moment.
    fn unsaid(&self) -> f32 {
        1. - pour::soft(self.noted.at, 0., 0.45)
    }

    /// The bars: the time that is left takes their place.
    fn bars_much(&self) -> f32 {
        pour::soft(self.song.at, 0.35, 0.95) * (1. - pour::soft(self.side.at, 0., 0.45))
    }

    fn time_much(&self) -> f32 {
        pour::soft(self.side.at, 0.45, 0.95)
    }

    fn sign_much(&self) -> f32 {
        self.time_much() * (1. - pour::soft(self.song.at, 0., 0.35))
    }

    fn cover_and_song(&mut self, shape: Rect) {
        let Some(playing) = self.last.clone().filter(|_| self.song.at > 0.01 || self.open.at > 0.01) else { return };
        let (spot, much) = self.cover_way();
        let (tune, open) = (self.tune.at.clamp(0., 1.), self.open.at.clamp(0., 1.));
        self.cover_on(spot, if self.square { 0. } else { mix(mix(fit::cover() / 2., INNER, tune), INNER, open) }, much);
        // The bars that move with the song.
        let there = self.bars_much() * self.ends();
        if there > 0.01 {
            self.bars(shape, playing.playing, there);
        }
        let there = pour::soft(tune, 0.55, 0.95) * (1. - open * 4.).max(0.);
        if there > 0.01 {
            let begun = self.canvas.within(shape, TUNE_ROUND);
            // It goes along with the cover, so that neither ever lies on the other.
            self.canvas.part(there, 6.);
            self.words(self.tuned(), &playing, there);
            self.canvas.part(1., 0.);
            self.canvas.whole_again(begun);
        }
    }

    /// The words and the keys of the song's board, beside the cover.
    fn words(&mut self, r: Rect, song: &crate::media::Song, there: f32) {
        let look = self.look;
        let (l, right) = (self.card_cover(r).r + 12., r.r - EDGE);
        self.canvas.text(&song.title, rect(l, fit::top() + EDGE, right, fit::top() + EDGE + 20.), Font::Strong, look.text);
        self.canvas.text(&song.artist, rect(l, fit::top() + EDGE + 19., right, fit::top() + EDGE + 37.), Font::Small, look.dim);
        // The first sign begins where the words begin; its plate reaches further.
        self.keys(rect(l - 12.5, fit::top() + 50., l + 107.5, fit::top() + 82.), song.playing);
        self.run(rect(r.l + EDGE, fit::top() + 94., r.r - EDGE, fit::top() + 108.));
        self.sound(r, there);
    }

    /// The bars that move with the song, at the right end of the small notch.
    fn bars(&self, r: Rect, playing: bool, there: f32) {
        let (look, t, y) = (self.look, ticks() as f32 / 1000., fit::top() + fit::high() / 2.);
        for i in 0..4 {
            let high = if playing { 3. + 5. * (0.5 + 0.5 * (t * (5.1 + 1.3 * i as f32) + i as f32 * 1.9).sin()) } else { 2. };
            let x = r.r - END - BARS + i as f32 * 5.5;
            self.canvas.fill(rect(x, y - high, x + 3., y + high), alpha(look.text, look.text.a * there), 1.5);
        }
    }

    /// How loud it is, at the foot of the song's board.
    fn sound(&mut self, r: Rect, there: f32) {
        let much = self.loud.at.clamp(0., 1.);
        if much < 0.01 {
            return;
        }
        let look = self.look;
        self.canvas.part(there * much, 6.);
        let (level, off) = (self.level / 100., self.volume.1);
        let row = rect(r.l + EDGE, fit::top() + TUNE.1 - 5., r.r - EDGE, fit::top() + TUNE.1 + LOUD - EDGE + 5.);
        let y = (row.t + row.b) / 2.;
        let sign = if off { 0xE74F } else { match self.volume.0 { 0..33 => 0xE993, 33..66 => 0xE994, _ => 0xE995 } };
        let spot = rect(row.l - 5.5, y - 13., row.l + 20.5, y + 13.);
        let light = self.lit(Hit::Mute);
        if light > 0. {
            self.canvas.fill(spot, alpha(look.hover, look.hover.a * light), if self.square { 0. } else { 8. });
        }
        self.canvas.icon(sign, spot, 15., look.text);
        // Speaker, line and number stand 12 apart, whatever the number is.
        let figures = self.canvas.measure(if self.volume.0 > 99 { "100" } else if self.volume.0 > 9 { "00" } else { "0" }, Font::Strong);
        let track = rect(row.l + 27., y - 3., row.r - figures - 12., y + 3.);
        self.tracks[0] = (track.l, track.r);
        let (hot, held) = (self.hot == Some(Hit::Sound), self.held == Some(Hit::Sound));
        if self.canvas.drops.get() && look.glass {
            self.canvas.slider(track, level, &look, off, hot, held);
        } else {
            let (round, colour) = (if self.square { 0. } else { 3. }, if off { look.dim } else { look.accent });
            self.canvas.fill(track, look.line, round);
            self.canvas.fill(rect(track.l, track.t, track.l + track.w() * level, track.b), colour, round);
            if hot || held {
                self.canvas.circle(dot(track.l + track.w() * level, y), if held { 9. } else { 7. }, colour);
            }
        }
        self.canvas.text_in(&self.volume.0.to_string(), rect(track.r + 2., row.t, row.r, row.b), Font::Strong, look.text, Align::Right, false);
        self.zones.push((spot, Hit::Mute));
        self.zones.push((rect(track.l - 8., row.t - 4., track.r + 8., row.b + 4.), Hit::Sound));
    }

    fn canvas_flip(&self, r: Rect) -> Rect {
        if crate::words::arabic() { rect(2. * self.middle() - r.r, r.t, 2. * self.middle() - r.l, r.b) } else { r }
    }

    fn cover_place(&self) -> Rect {
        let r = self.place_of(MUSIC).unwrap_or(rect(self.middle() - 34., fit::top() + 30., self.middle() + 34., fit::top() + 98.));
        rect(r.l, r.t, r.l + 68., r.t + 68.)
    }

    /// The timer or a login code beside the clock: its sign at one end, unless the cover of a song is there, and what it
    /// says at the other.
    fn timer(&self, r: Rect) {
        (0..self.near.len().min(2)).for_each(|n| self.draw_near(n, self.near_there()));
        let ends = self.ends();
        if self.time_much() * ends > 0.01 {
            self.time_left(r, self.time_much() * ends);
        }
        if self.sign_much() * ends > 0.01 {
            self.time_sign(r, self.sign_much() * ends);
        }
    }

    fn time_left(&self, r: Rect, there: f32) {
        let text = self.look.text;
        self.canvas.text_in(&self.aside, rect(r.r - END - self.side_wide() - 2., fit::top(), r.r - END, fit::top() + fit::high()), Font::Strong, alpha(text, text.a * there), Align::Right, false);
    }

    fn time_sign(&self, r: Rect, there: f32) {
        self.canvas.icon(if self.given.code.is_empty() { 0xE916 } else { 0xE8D7 }, small_cover(r), 14., alpha(self.look.accent_text, there));
    }

    /// Back, play or pause, and on.
    fn keys(&mut self, r: Rect, playing: bool) {
        let each = r.w() / 3.;
        for (i, (hit, sign, size)) in [(Hit::Previous, 0xE892, 15.), (Hit::Play, if playing { 0xE769 } else { 0xE768 }, 20.), (Hit::Next, 0xE893, 15.)].into_iter().enumerate() {
            let spot = rect(r.l + i as f32 * each, r.t, r.l + (i + 1) as f32 * each, r.b);
            let (cx, cy) = ((spot.l + spot.r) / 2., (spot.t + spot.b) / 2.);
            let light = self.lit(hit);
            if light > 0. {
                self.canvas.fill(rect(cx - 16., cy - 16., cx + 16., cy + 16.), alpha(self.look.hover, self.look.hover.a * light), if self.square { 0. } else { 16. });
            }
            self.canvas.icon(sign, spot, size, self.look.text);
            self.zones.push((spot, hit));
        }
    }

    /// How far the song has come, with its time.
    fn run(&self, r: Rect) {
        let (at, whole) = (crate::media::place(), crate::media::length());
        let look = self.look;
        let y = (r.t + r.b) / 2.;
        let says = format!("{}:{:02}", at / 60_000, at / 1000 % 60);
        let w = self.canvas.measure(&says, Font::Small) + 12.;
        let line = rect(r.l, y - 2., r.r - w, y + 2.);
        let round = if self.square { 0. } else { 2. };
        self.canvas.fill(line, alpha(look.text, 0.14), round);
        if whole > 0 {
            self.canvas.fill(rect(line.l, line.t, line.l + line.w() * (at as f32 / whole as f32).clamp(0., 1.), line.b), look.text, round);
        }
        self.canvas.text_in(&says, rect(r.r - w, r.t, r.r, r.b), Font::Small, look.dim, Align::Right, false);
    }

    /// What is pressed: a ground with light under the mouse.
    fn plate(&mut self, r: Rect, hit: Hit, on: bool, round: f32) {
        let look = self.look;
        let round = if self.square { 0. } else { round };
        let light = self.lit(hit);
        if on {
            self.canvas.fill(r, look.text, round);
        } else {
            self.canvas.fill(r, look.plate(), round);
        }
        if light > 0. {
            self.canvas.fill(r, alpha(if on { self.ink() } else { look.text }, 0.07 * light), round);
        }
        if self.square && !on {
            self.canvas.stroke(r, look.line, 0., 1.);
        }
        self.zones.push((r, hit));
    }

    /// The colour of words on something that is switched on.
    fn ink(&self) -> Color {
        if self.look.text.r + self.look.text.g + self.look.text.b > 1.5 { rgb(0x141416, 1.) } else { rgb(0xFFFFFF, 1.) }
    }

    /// Where a part of the board is right now, if it is on it.
    fn place_of(&self, part: usize) -> Option<Rect> {
        self.stood.iter().find(|s| s.part == part && s.there.at > 0.01).map(|s| self.spot_of(s))
    }

    fn spot_of(&self, s: &Stood) -> Rect {
        let (l, t) = (self.middle() + s.ways[0].at * 100., fit::top() + s.ways[1].at * 100.);
        rect(l, t, l + s.ways[2].at * 100., t + PARTS[s.part].tall)
    }

    /// Whether this PC has what a part shows.
    fn has(&self, part: usize) -> bool {
        match PARTS[part].name {
            "graphics" => {
                let (names, load) = crate::parts::now();
                load.graphics.is_some() && !names.graphics.is_empty()
            }
            "battery" => self.given.now.battery.is_some(),
            _ => true,
        }
    }

    /// How wide the board will be. While it is arranged there is room for the line of words above the shelf.
    fn board_aim(&self) -> f32 {
        self.laid.wide.max(if self.arranges { self.most.min(760.) } else { 0. })
    }

    /// Every part a step nearer to its place, and the board to its size.
    fn settle(&mut self, now: u64) -> bool {
        let board = self.pulled.as_ref().map_or(&self.board, |p| &p.as_it_would).only(|p| self.has(p));
        self.laid = board.lay(self.most);
        let (wide, shut) = (self.laid.wide, self.open.at < 0.01 || crate::rules::still());
        for (part, at) in &self.laid.places {
            let to = [(at[0] - wide / 2.) / 100., at[1] / 100., at[2] / 100.];
            match self.stood.iter_mut().find(|s| s.part == *part) {
                Some(s) => s.to = to,
                None => self.stood.push(Stood { part: *part, to, ways: to.map(Way::rest), there: Way::default() }),
            }
        }
        let aim = self.board_aim() / 100.;
        let tall = self.shelf_rows(aim * 100.).1 / 100.;
        if shut {
            (self.spread, self.shelf, self.shelf_tall) = (Way::rest(aim), Way::default(), Way::rest(tall));
            self.stood.retain(|s| self.laid.places.iter().any(|p| p.0 == s.part));
            for s in &mut self.stood {
                (s.ways, s.there) = (s.to.map(Way::rest), Way::rest(1.));
            }
            return false;
        }
        let mut moves = self.spread.step(now, aim, GLIDE);
        moves |= self.shelf.step(now, self.arranges as u8 as f32, if self.arranges { GLIDE } else { (0.36, 1.) });
        moves |= self.shelf_tall.step(now, tall, GLIDE);
        let held = self.pulled.as_ref().map(|p| p.part);
        for s in &mut self.stood {
            let here = held == Some(s.part) || self.laid.places.iter().any(|p| p.0 == s.part);
            moves |= s.there.step(now, here as u8 as f32, (0.3, 1.));
            for (n, way) in s.ways.iter_mut().enumerate() {
                // The one in the hand goes where the hand goes; its width alone takes its time.
                if held != Some(s.part) || n == 2 {
                    moves |= way.step(now, s.to[n], GLIDE);
                }
            }
        }
        self.stood.retain(|s| s.there.at > 0.004 || self.laid.places.iter().any(|p| p.0 == s.part));
        moves
    }

    fn arrange(&mut self, on: bool) {
        (self.arranges, self.pinned) = (on, on);
        self.heat(None);
        self.wake();
    }

    /// The board as it is now goes into the settings.
    fn keep(&mut self) {
        let (text, before) = (self.board.text(), self.settings.board.clone());
        if text != before {
            self.settings.board = text.clone();
            crate::sheet::tiling(|s| {
                for part in PARTS.iter().filter(|p| text.contains(p.name) && !before.contains(p.name)) {
                    s.prepare(part.name);
                }
                s.board = text;
            });
        }
        self.wake();
    }

    /// The place of the mouse as the board counts, whichever way round it is drawn.
    fn on_board(&self) -> Dot {
        let p = self.mouse();
        dot(self.flip_back(p.x), p.y)
    }

    /// A press on the board: perhaps the start of pulling the part that is there.
    fn take_hold(&mut self) {
        if !self.wants || self.full.at < 0.5 || self.paged > 0. || matches!(self.hot, Some(Hit::Sound | Hit::Light | Hit::Gone(_))) {
            return;
        }
        let p = self.on_board();
        let part = match self.hot {
            Some(Hit::Add(part)) => Some(part),
            _ => self.stood.iter().find(|s| self.spot_of(s).inset(-10., -8.).has(p)).map(|s| s.part),
        };
        self.pressed_at = Some((p, part));
    }

    /// The mouse moves with its button down. True: a part goes along with it.
    fn drags(&mut self) -> bool {
        let p = self.on_board();
        if self.pulled.is_none() {
            let Some((from, Some(part))) = self.pressed_at else { return false };
            if (p.x - from.x).hypot(p.y - from.y) < 8. {
                return false;
            }
            let shelved = !self.board.has(part);
            if shelved {
                // It comes out of the shelf whole, held by its middle.
                let (w, h) = (PARTS[part].wide.min(256.), PARTS[part].tall);
                let ways = [p.x - w / 2. - self.middle(), p.y - h / 2. - fit::top(), w].map(|at| Way::rest(at / 100.));
                self.stood.retain(|s| s.part != part);
                self.stood.push(Stood { part, to: ways.map(|w| w.at), ways, there: Way::default() });
            }
            let Some(at) = self.stood.iter().find(|s| s.part == part).map(|s| self.spot_of(s)) else { return false };
            let grip = if shelved { dot(at.w() / 2., at.h() / 2.) } else { dot(from.x - at.l, from.y - at.t) };
            self.pulled = Some(Pulled { part, grip, rest: self.board.without(part), as_it_would: self.board.clone(), off: false });
            self.held = None;
            self.heat(None);
            unsafe { SetCapture(self.hwnd) };
        }
        let (b, m, most) = (self.board(), self.middle(), self.most);
        let Some(pulled) = &mut self.pulled else { return false };
        let Some(s) = self.stood.iter_mut().find(|s| s.part == pulled.part) else { return false };
        // Its own speed goes with it when it is let go.
        let now = ticks();
        for (n, to) in [(0, p.x - pulled.grip.x - m), (1, p.y - pulled.grip.y - fit::top())] {
            let to = to / 100.;
            s.ways[n].follow(now, to);
        }
        pulled.off = p.x < b.l - 24. || p.x > b.r + 24. || p.y > fit::top() + crate::board::tall() + 16.;
        if pulled.off {
            pulled.as_it_would = pulled.rest.clone();
        } else {
            let laid = pulled.rest.lay(most);
            let mid = (s.ways[0].at + s.ways[2].at / 2., s.ways[1].at * 100. + PARTS[pulled.part].tall / 2.);
            let spot = pulled.rest.spot(&laid, pulled.part, mid.0 * 100. + laid.wide / 2., mid.1);
            if let Some(board) = pulled.rest.with(pulled.part, spot, most) {
                pulled.as_it_would = board;
            }
        }
        self.wake();
        true
    }

    /// The part is let go: it glides into the place that opened for it. True: there was one.
    fn let_down(&mut self) -> bool {
        let Some(pulled) = self.pulled.take() else { return false };
        // Beside the board it is taken off, but only while the board is arranged; else it goes back.
        if !pulled.off || self.arranges {
            self.board = pulled.as_it_would;
            self.keep();
        }
        self.wake();
        true
    }

    /// All of the board comes or goes right now and nothing on it is used: what stands on it is drawn once and only moved
    /// and faded. Drawing every word and line of it anew for each step is what made the steps late.
    fn rushes(&self) -> bool {
        ((self.full.at - 1.).abs() > 0.01 || (self.open.at - 1.).abs() > 0.01) && !self.arranges && self.shelf.at < 0.01 && self.paged == 0. && self.pulled.is_none()
    }

    /// Draws a thing of the board, this much of it there: itself, or the picture that is kept of it while all moves.
    fn hold(&mut self, id: usize, r: Rect, there: f32, draw: impl FnOnce(&mut Self, f32)) {
        if !self.rushes() {
            self.canvas.part(there, 10.);
            return draw(self, there);
        }
        if there <= 0. {
            return;
        }
        if !self.canvas.has_aside(id) {
            let Some(aside) = self.canvas.set_aside(r.inset(-14., -14.)) else {
                self.canvas.part(there, 10.);
                return draw(self, there);
            };
            let zones = self.zones.len();
            draw(self, 1.);
            self.canvas.put_aside(id, aside);
            self.kept.insert(id, self.zones[zones..].to_vec());
        } else if let Some(zones) = self.kept.get(&id) {
            self.zones.extend_from_slice(zones);
        }
        self.canvas.show_aside(id, there, 10.);
    }

    /// How far a part has come that stands here, or (`None`) the day: the middle first, the others a moment after.
    fn comes(&self, part: Option<usize>, r: Rect) -> f32 {
        let place = if part.is_none() { 0 } else {
            let (side, column) = self.laid.columns.iter().find(|c| (c.2 - self.laid.wide / 2. + self.middle() - r.l).abs() < 40.).map_or((1, 0), |c| (c.0, c.1));
            let nth = (r.t > fit::top() + 200.) as usize;
            match side { 1 => 1 + 2 * nth, 0 => 2 + nth, _ => 2 + 2 * column.min(1) }
        };
        pour::soft(self.full.at, 0.045 * place as f32, 0.045 * place as f32 + 0.55)
    }

    /// Everything on the board but the clock and the cover. The middle is there first, the others a moment after one
    /// another, each rising a little into its place.
    fn things(&mut self) {
        self.canvas.mirror(crate::words::arabic(), self.most + 2. * ROOM);
        let m = self.middle() - MIDDLE / 2.;
        if !self.rushes() {
            self.canvas.forget();
            self.kept.clear();
        }
        let date = rect(m, fit::top() + 30., m + MIDDLE, fit::top() + 136.);
        self.hold(1000, date, self.comes(None, date), |n, _| n.date(date));
        // A page lies over some of the parts: what stands there goes exactly as the page comes, never before it. A page
        // that is not on the screen, for whatever reason, takes nothing away.
        if self.paged > 0. && !crate::sheet::within() {
            self.paged = 0.;
        }
        let clear = 1. - turned(self.paged);
        let paged = Some(self.page_over).filter(|_| self.paged > 0.);
        let held = self.pulled.as_ref().map(|p| p.part);
        let all: Vec<(usize, Rect, f32)> = self.stood.iter().map(|s| (s.part, self.spot_of(s), s.there.at)).collect();
        for (part, r, there) in all.iter().copied().filter(|a| Some(a.0) != held) {
            let there = there * self.comes(Some(part), r);
            let there = if paged.is_some_and(|p| r.l < p.r && r.r > p.l && r.b > p.t) { there * clear } else { there };
            self.hold(part, r, there, |n, there| n.whole(part, r, there));
        }
        // Used with the keys, the thing they are on has a line around it, inside its own shape. The mouse needs none.
        if self.ringed
            && self.paged == 0.
            && let Some(r) = self.hot.and_then(|h| self.zones.iter().rev().find(|z| z.1 == h)).map(|z| z.0)
        {
            self.canvas.part(1., 0.);
            let r = if matches!(self.hot, Some(Hit::Arrow(_))) { r.inset(3., 6.) } else { r.inset(1., 1.) };
            let round = if self.square { 0. } else { 17f32.min(r.h() / 2.).min(r.w() / 2.) };
            self.canvas.stroke(r, self.look.accent, round, 2.);
        }
        if self.shelf.at > 0.01 {
            self.canvas.part(pour::soft(self.shelf.at, 0.3, 1.), 10.);
            self.shelf();
        }
        if let Some((part, r, _)) = all.into_iter().find(|a| Some(a.0) == held) {
            // In the hand: a little nearer than the board, on a ground of its own.
            self.canvas.part(1., 0.);
            let look = self.look;
            let ground = r.inset(-14., -12.);
            let round = if self.square { 0. } else { 22. };
            for n in 0..5 {
                let out = 3. * n as f32;
                self.canvas.fill(rect(ground.l - out, ground.t - out + 6., ground.r + out, ground.b + out + 6.), rgb(0, 0.045), round + out);
            }
            // Smoke without a colour of its own where the board takes its colour from what is behind it.
            let own = crate::look::ground(&look);
            let grey = (own.r + own.g + own.b) / 3.;
            let own = if look.glass && !look.contrast { Color { r: grey, g: grey, b: grey, a: 0.86 } } else { Color { a: 0.96, ..own } };
            self.canvas.fill(ground, own, round);
            self.canvas.stroke(ground.inset(0.5, 0.5), look.line, (round - 0.5f32).max(0.), 1.);
            let zones = self.zones.len();
            self.whole(part, r, 1.);
            self.zones.truncate(zones);
        }
        self.canvas.part(1., 0.);
        self.canvas.mirror(false, self.most + 2. * ROOM);
    }

    /// One part of the board, and while the board is arranged its frame and the sign that takes it off.
    fn whole(&mut self, part: usize, r: Rect, there: f32) {
        let much = self.shelf.at.clamp(0., 1.);
        let look = self.look;
        let frame = r.inset(-10., -8.);
        if much > 0.01 {
            let light = self.lit(Hit::Whole(part));
            self.canvas.fill(frame, alpha(look.text, (0.045 + 0.05 * light) * much), if self.square { 0. } else { 18. });
        }
        let zones = self.zones.len();
        match part {
            0 => self.music(r),
            1 => self.switches(r),
            2 => self.month(r),
            3 => self.note(r),
            4 => self.weather(r),
            5 => self.moon(r),
            6 => self.screen_time(r),
            7..=9 => self.piece(part - 7, r, there),
            10 => self.lines(r),
            11 => self.clockwork(r),
            _ => self.card(part, r),
        }
        if !self.arranges {
            return;
        }
        self.zones.truncate(zones);
        self.zones.push((frame, Hit::Whole(part)));
        let off = dot(frame.r - 4., frame.t + 4.);
        let light = self.lit(Hit::Gone(part));
        self.canvas.circle(off, 10. + 1.5 * light, alpha(look.text, much));
        self.canvas.icon(0xE711, rect(off.x - 10., off.y - 10., off.x + 10., off.y + 10.), 8., alpha(self.ink(), much));
        self.zones.push((rect(off.x - 14., off.y - 14., off.x + 14., off.y + 14.), Hit::Gone(part)));
    }

    /// The parts that are not on the board, in rows on the shelf, and how tall the shelf is for them.
    fn shelf_rows(&self, wide: f32) -> (Vec<(usize, Rect)>, f32) {
        let (left, right) = (self.middle() - wide / 2. + 24., self.middle() + wide / 2. - 24.);
        let (mut x, mut y) = (left, fit::top() + crate::board::tall() + 62.);
        let mut all = Vec::new();
        for (n, part) in PARTS.iter().enumerate().filter(|(n, _)| !self.board.has(*n) && self.has(*n)) {
            let w = self.canvas.measure(&crate::words::said(part.words), Font::Body) + 54.;
            if x + w > right {
                (x, y) = (left, y + 44.);
            }
            all.push((n, rect(x, y, x + w, y + 36.)));
            x += w + 8.;
        }
        (all, (y + 36. + 22. - fit::top() - crate::board::tall()).min(SHELF))
    }

    fn shelf(&mut self) {
        let look = self.look;
        let b = self.board();
        let top = fit::top() + crate::board::tall();
        self.canvas.fill(rect(b.l + 24., top, b.r - 24., top + 1.), alpha(look.text, 0.12), 0.);
        // What can be done, at the end of the line.
        let mut end = b.r - 24.;
        for (words, hit, strong) in [("Done", Hit::Done, true), ("All settings", Hit::Every, false), ("Reset", Hit::Usual, false)] {
            let w = self.canvas.measure(&crate::words::said(words), Font::Body) + 30.;
            let r = rect(end - w, top + 14., end, top + 48.);
            self.plate(r, hit, strong, 17.);
            self.canvas.text_in(words, r, Font::Body, if strong { self.ink() } else { look.text }, Align::Center, false);
            end -= w + 8.;
        }
        self.canvas.text("Drag to rearrange, click to add", rect(b.l + 24., top + 14., end - 8., top + 48.), Font::Body, look.dim);
        for (part, r) in self.shelf_rows(b.w()).0 {
            if self.pulled.as_ref().is_some_and(|p| p.part == part) || r.b > top + SHELF {
                continue;
            }
            self.plate(r, Hit::Add(part), false, 18.);
            self.canvas.icon(PARTS[part].sign, rect(r.l + 10., r.t, r.l + 34., r.b), 14., look.dim);
            self.canvas.text(PARTS[part].words, rect(r.l + 40., r.t, r.r - 6., r.b), Font::Body, look.text);
        }
    }

    /// A card: its sign, its name, and what there is to say now.
    fn card(&mut self, part: usize, r: Rect) {
        let look = self.look;
        self.warmth(rect(r.l - 10., r.t - 6., r.r + 10., r.b + 6.), Hit::Card(part));
        let (name, says) = if PARTS[part].name == "todo" {
            let todo = crate::lists::open_things();
            let says = todo.first().cloned().unwrap_or_else(|| crate::words::said("Nothing to do").into());
            (crate::words::said("To do").to_string(), if todo.len() > 1 { format!("{says}  +{}", todo.len() - 1) } else { says })
        } else {
            match crate::bar::said(&[PARTS[part].name.to_string()]).into_iter().next() {
                // The short name is the better one when it says which: a town, a prayer, a currency.
                Some((_, own, says, "prayer" | "sun" | "world" | "rate")) => (crate::words::said(&own).to_string(), says),
                Some((_, _, says, _)) => (crate::words::said(PARTS[part].words).to_string(), says),
                None => self.said.get(&part).cloned().unwrap_or_else(|| (crate::words::said(PARTS[part].words).to_string(), "…".into())),
            }
        };
        self.said.insert(part, (name.clone(), says.clone()));
        let spot = rect(r.l, r.t + 8., r.l + 40., r.t + 48.);
        self.canvas.fill(spot, alpha(look.text, 0.1), if self.square { 0. } else { 12. });
        self.canvas.icon(PARTS[part].sign, spot, 17., look.text);
        self.canvas.text(&name, rect(r.l + 52., r.t + 8., r.r + 8., r.t + 28.), Font::Small, look.dim);
        self.canvas.text(&says, rect(r.l + 52., r.t + 27., r.r + 8., r.t + 48.), Font::Strong, look.text);
    }

    /// The timer with its lengths: a ring that empties while it runs.
    fn clockwork(&mut self, r: Rect) {
        let look = self.look;
        let (middle, y) = (dot(r.l + 30., r.t + 34.), r.t + 34.);
        self.canvas.arc(middle, 27., 1., alpha(look.text, 0.13), 4.);
        if let Some(end) = self.given.timer {
            let left = end.saturating_sub(ticks()) as f32 / 60_000.;
            self.canvas.arc(middle, 27., (left * 60_000. / crate::timer::whole().max(1) as f32).clamp(0.004, 1.), look.accent, 4.);
            self.canvas.icon(0xE916, rect(middle.x - 14., middle.y - 14., middle.x + 14., middle.y + 14.), 16., look.text);
            self.canvas.large(&self.beside(), rect(r.l + 76., y - 20., r.r - 84., y + 20.), 26., true, look.text, Align::Left);
            let stop = rect(r.r - 76., y - 17., r.r, y + 17.);
            self.plate(stop, Hit::Halt, false, 17.);
            return self.canvas.text_in("Stop", stop, Font::Body, look.text, Align::Center, false);
        }
        // The ring starts it, the time beside it is typed over, and under that are the person's own lengths.
        let ring = rect(middle.x - 24., middle.y - 24., middle.x + 24., middle.y + 24.);
        let light = self.lit(Hit::Quick(0));
        self.canvas.circle(middle, 21., alpha(look.accent, 0.16 + 0.2 * light));
        self.canvas.icon(0xE768, ring, 16., look.text);
        self.zones.push((ring, Hit::Quick(0)));
        let says = crate::timer::said(crate::timer::whole() / 1000);
        let time = rect(r.l + 72., r.t - 4., r.l + 72. + 14.5 * says.len() as f32 + 18., r.t + 26.);
        let light = self.lit(Hit::Length);
        if light > 0. {
            self.canvas.fill(rect(time.l - 8., time.t, time.r, time.b), alpha(look.text, 0.1 * light), if self.square { 0. } else { 10. });
        }
        self.canvas.large(&says, time, 24., true, look.text, Align::Left);
        self.zones.push((rect(time.l - 8., time.t, time.r, time.b), Hit::Length));
        self.canvas.text_in("Set time", rect(time.r + 4., time.t, r.r, time.b), Font::Small, alpha(look.dim, light), Align::Right, false);
        // As many as there is room for, and always the place for one more.
        let quick = crate::timer::quick();
        let gap = 6.;
        let wide = r.r - r.l - 72. + gap;
        let shown = quick.len().min((wide / 40.) as usize - 1);
        let w = (wide / (shown + 1) as f32 - gap).min(56.);
        for n in 0..=shown {
            let x = r.l + 72. + n as f32 * (w + gap);
            let t = rect(x, r.t + 32., x + w, r.t + 64.);
            if n == shown {
                // With all six kept it leads to where they are changed.
                self.plate(t, Hit::Newquick, false, 16.);
                self.canvas.icon(if quick.len() < crate::timer::QUICKS { 0xE710 } else { 0xE70F }, t, 12., look.text);
            } else {
                self.plate(t, Hit::Quick(n + 1), false, 16.);
                self.canvas.text_in(&crate::timer::short(quick[n]), t, if quick[n] % 60_000 == 0 { Font::Strong } else { Font::Small }, look.text, Align::Center, false);
            }
        }
    }

    fn music(&mut self, r: Rect) {
        let look = self.look;
        let Some(song) = self.last.clone().or(self.given.song.clone()) else {
            // Nothing plays: the greeting, and what comes next today.
            let hour = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() }.wHour;
            let hello = match hour {
                5..12 => "Good morning",
                12..18 => "Good afternoon",
                _ => "Good evening",
            };
            self.canvas.large(&crate::words::said(hello), rect(r.l, r.t + 6., r.r, r.t + 38.), 24., true, look.text, Align::Left);
            return self.canvas.text(&crate::bar::next_today(), rect(r.l, r.t + 42., r.r, r.t + 62.), Font::Small, look.dim);
        };
        let l = r.l + 84.;
        let wide = r.w() >= 300.;
        let keys = if wide { rect(r.r - 118., r.t, r.r + 6., r.t + 40.) } else { rect(l - 8., r.t + 36., l + 112., r.b) };
        self.canvas.text(&song.title, rect(l, r.t, if wide { keys.l - 4. } else { r.r }, r.t + 21.), Font::Strong, look.text);
        self.canvas.text(&song.artist, rect(l, r.t + 19., if wide { keys.l - 4. } else { r.r }, r.t + 38.), Font::Small, look.dim);
        self.keys(keys, song.playing);
        if wide {
            self.run(rect(l, r.b - 18., r.r, r.b));
        }
    }

    /// The arrow at the end of a control: the way to its page.
    fn way(&mut self, t: Rect, from: f32, hit: Hit, ink: Color) {
        let light = self.lit(hit);
        let at = dot(t.r - from, (t.t + t.b) / 2.);
        self.canvas.icon(glyph::CHEVRON_RIGHT, rect(at.x - 10., at.y - 10., at.x + 10., at.y + 10.), 11., alpha(ink, 0.7 + 0.3 * light));
        self.zones.push((rect(t.r - from - 15., t.t, t.r, t.b), hit));
    }

    /// The night light stands among the switches in place of the timer.
    fn nightly(&self) -> bool {
        self.place_of(TIMER).is_some()
    }

    fn switches(&mut self, r: Rect) {
        let look = self.look;
        let on = |on: bool| crate::words::said(if on { "On" } else { "Off" }).to_string();
        // Windows' own Do Not Disturb holds the cards back just as well, so the tile never says "Off" then.
        let (quiet, calm) = (crate::toast::is_quiet(), crate::notes::calmed());
        let wired = self.air.0.is_none();
        let net = if wired { crate::words::said(if self.given.now.online { "Ethernet" } else { "Not connected" }).to_string() } else if self.air.2.is_empty() { on(self.air.0 == Some(true)) } else { self.air.2.clone() };
        let layout = if self.settings.tiling { crate::words::said(&crate::tile::name_of(self.settings.layout, &crate::tile::own_layouts())).to_string() } else { on(false) };
        // With the timer on the board as a part of its own it does not stand here once more.
        let night = self.nightly();
        let warm = crate::system::warm_known();
        let tiles: [(u16, &str, String, bool); 6] = [
            (if wired { 0xE839 } else { 0xE701 }, if wired { "Network" } else { "Wi-Fi" }, net, self.air.0 == Some(true) || wired && self.given.now.online),
            (0xE702, "Bluetooth", on(self.air.1 == Some(true)), self.air.1 == Some(true)),
            (if quiet || calm { 0xE7ED } else { 0xEA8F }, "Focus", if !quiet && calm { crate::words::said("On in Windows").to_string() } else { on(quiet) }, quiet || calm),
            (0xE708, "Awake", on(self.given.awake), self.given.awake),
            if night { (0xF08C, "Night light", warm.map_or_else(|| crate::words::said("Not available here").to_string(), on), warm == Some(true)) } else { (0xE916, "Timer", self.given.timer.map_or_else(|| crate::timer::spoken(crate::timer::whole()), |_| self.beside()), self.given.timer.is_some()) },
            (0xF0E2, "Tiling", layout, self.settings.tiling),
        ];
        let (gap, tall) = (10., 56.);
        let wide = (r.w() - gap) / 2.;
        let slim = wide < 150.;
        for (i, (sign, name, says, is)) in tiles.into_iter().enumerate() {
            let (x, y) = (r.l + (i % 2) as f32 * (wide + gap), r.t + (i / 2) as f32 * (tall + gap));
            let t = rect(x, y, x + wide, y + tall);
            // One calm pane for each, on or off. What is on is told by the disc behind its sign alone, in the chosen colour;
            // the mouse lights the pane inside its own shape, wherever on it it is.
            let round = if self.square { 0. } else { 18. };
            let light = self.lit(Hit::Tile(i)).max(self.lit(Hit::Arrow(i)));
            // In the plate's own colour: on Aero's light glass that is white, not the ink of the words.
            let plate = look.plate();
            self.canvas.fill(t, if self.square { plate } else { alpha(plate, plate.a.max(0.07)) }, round);
            if light > 0. {
                self.canvas.fill(t, alpha(look.text, 0.09 * light), round);
            }
            if self.square {
                self.canvas.stroke(t, look.line, 0., 1.);
            }
            self.zones.push((t, Hit::Tile(i)));
            let half = if slim { 16. } else { 18. };
            let middle = dot(t.l + if slim { 7. } else { 10. } + half, (t.t + t.b) / 2.);
            let disc = rect(middle.x - half, middle.y - half, middle.x + half, middle.y + half);
            self.canvas.fill(disc, if is { look.accent } else { alpha(look.text, 0.1) }, if self.square { 0. } else { half });
            self.canvas.icon(sign, disc, 16., if is { look.on_accent } else { look.text });
            let (words, end) = (disc.r + if slim { 7. } else { 10. }, t.r - 8.);
            // A name that has no room is written smaller rather than cut.
            let font = if self.canvas.measure(&crate::words::said(name), Font::Strong) > end - words { Font::Small } else { Font::Strong };
            self.canvas.text(name, rect(words, t.t + 10., end, t.t + 29.), font, look.text);
            // The way to its page comes with the mouse or the keys, and the line under the name makes room for it.
            self.canvas.text(&says, rect(words, t.t + 28., end - if light > 0. { 14. } else { 0. }, t.t + 46.), Font::Small, look.dim);
            if light > 0. {
                let at = self.lit(Hit::Arrow(i));
                self.canvas.icon(glyph::CHEVRON_RIGHT, rect(t.r - 23., t.t + 28., t.r - 5., t.t + 46.), 11., alpha(look.text, light * (0.7 + 0.3 * at)));
            }
            self.zones.push((rect(t.r - 34., t.t, t.r, t.b), Hit::Arrow(i)));
        }
        // ---- the sound and the light of the screen
        let y = r.t + 3. * (tall + gap) + 8.;
        let (v, off) = (self.given.now.volume, self.given.now.muted);
        for (i, (hit, sign, part)) in [(Hit::Sound, if off { 0xE74F } else { 0xE767 }, v.map(|v| if off { 0. } else { v as f32 / 100. })), (Hit::Light, 0xE706, self.bright.map(|b| b as f32 / 100.))].into_iter().enumerate() {
            let t = rect(r.l + i as f32 * (wide + gap), y, r.l + i as f32 * (wide + gap) + wide, y + 36.);
            let ends = (self.canvas.flip_x(t.l), self.canvas.flip_x(t.r));
            self.tracks[i] = (ends.0 + if ends.1 > ends.0 { 18. } else { -18. }, ends.1 + if ends.1 > ends.0 { -18. } else { 18. });
            let round = if self.square { 0. } else { 18. };
            self.plate(t, hit, false, 18.);
            let Some(part) = part else {
                // A screen that does not let its brightness be set still has its page, with the night light.
                self.canvas.icon(sign, rect(t.l + 7., t.t, t.l + 31., t.b), 15., look.dim);
                self.canvas.text(if i == 0 { "Sound" } else { "Night light" }, rect(t.l + 38., t.t, t.r - 28., t.b), Font::Small, look.text);
                self.way(t, if slim { 14. } else { 18. }, Hit::Arrow(6 + i), look.text);
                continue;
            };
            let begun = self.canvas.within(t, round);
            let x = t.l + 36. + (t.w() - 36.) * part;
            let (full, over_it) = if matches!(look.shape, Shape::Windows | Shape::Aero) { (look.accent, look.on_accent) } else { (look.text, self.ink()) };
            self.canvas.fill(rect(t.l, t.t, x, t.b), full, if self.square { 0. } else { 18. });
            // The way to its page, at the far end; where what is full lies under it, it turns to the other colour.
            let at = if slim { 14. } else { 18. };
            self.way(t, at, Hit::Arrow(6 + i), if x > t.r - at { over_it } else { look.text });
            self.canvas.whole_again(begun);
            self.canvas.icon(sign, rect(t.l + 7., t.t, t.l + 31., t.b), 15., over_it);
            if i == 0 {
                self.zones.push((rect(t.l, t.t, t.l + 34., t.b), Hit::Mute));
            }
        }
        // ---- the foot: search, settings, power, the programs in the background, and the battery
        let y = r.b - 36.;
        let step = if slim { 42. } else { 46. };
        for (i, sign) in [0xE721u16, 0xE713, 0xE7E8, 0xE70D].into_iter().enumerate() {
            let t = rect(r.l + i as f32 * step, y, r.l + i as f32 * step + 36., y + 36.);
            self.plate(t, Hit::Foot(i), false, 18.);
            self.canvas.icon(sign, t, 14., look.text);
        }
        let mut end = r.r;
        if let Some(part) = self.given.now.battery {
            let says = format!("{part}%");
            let w = self.canvas.measure(&says, Font::Strong);
            self.canvas.text_in(&says, rect(end - w - 2., y, end, y + 36.), Font::Strong, look.text, Align::Right, false);
            self.canvas.icon(crate::bar::cell(part as u32, self.given.now.charging), rect(end - w - 32., y, end - w - 6., y + 36.), 17., look.text);
            end -= w + 44.;
        }
        let from = r.l + 4. * step + 8.;
        let room = ((end - from) / 30.).max(0.) as usize;
        for i in 0..self.programs.len().min(room) {
            let spot = rect(from + i as f32 * 30., y + 3., from + i as f32 * 30. + 30., y + 33.);
            let light = self.lit(Hit::Program(i));
            if light > 0. {
                self.canvas.fill(spot, alpha(look.hover, look.hover.a * light), if self.square { 0. } else { 8. });
            }
            if let Some((picture, bitmap)) = self.icons.get_mut(&self.programs[i]) {
                if bitmap.is_none() {
                    *bitmap = self.canvas.bitmap(&crate::tasks::adapted(picture, look.dark));
                }
                if let Some(bitmap) = bitmap {
                    self.canvas.picture(bitmap, spot.inset(6., 6.), 0., 1.);
                }
            }
            self.zones.push((spot, Hit::Program(i)));
        }
    }

    /// The date under the clock.
    fn date(&mut self, r: Rect) {
        let look = self.look;
        self.zones.push((rect(r.l, r.t, r.r, r.t + 90.), Hit::Clock));
        self.canvas.text_in(&crate::bar::long_date(), rect(r.l, r.t + 68., r.r, r.t + 90.), Font::Body, look.dim, Align::Center, false);
        if self.place_of(WEATHER).is_none() && !self.given.weather.town.is_empty() {
            // The sky has no place of its own here: it is told in one line.
            let says = format!("{:.0}°  {}", self.given.weather.degrees, crate::words::said(crate::weather::sky(self.given.weather.code).0));
            self.canvas.text_in(&says, rect(r.l, r.t + 88., r.r, r.t + 106.), Font::Small, look.dim, Align::Center, false);
        }
    }

    fn month(&mut self, r: Rect) {
        let look = self.look;
        let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        let (y, month) = (now.wYear as i64, now.wMonth as i64);
        let first = crate::panel::day_number(y, month, 1);
        let next = if month == 12 { crate::panel::day_number(y + 1, 1, 1) } else { crate::panel::day_number(y, month + 1, 1) };
        let today = crate::panel::day_number(y, month, now.wDay as i64);
        // The week begins as Windows is set; the names are those of this week's days.
        let begins = crate::system::week_begins();
        let each = r.w() / 7.;
        let head = r.t + 2.;
        let lead = (now.wDayOfWeek as i64 + first - today - begins).rem_euclid(7);
        for i in 0..7 {
            let (yy, mm, dd) = crate::panel::day_of(today - now.wDayOfWeek as i64 + begins + i);
            // In Arabic the names are too long for a column: one letter each, as calendars there have it.
            let name = if crate::words::arabic() { ["ح", "ن", "ث", "ر", "خ", "ج", "س"][((begins + i) % 7) as usize].to_string() } else { crate::panel::week_letter(yy, mm, dd) };
            self.canvas.text_in(&name, rect(r.l + i as f32 * each, head, r.l + (i + 1) as f32 * each, head + 18.), Font::Small, look.dim, Align::Center, false);
        }
        // A point under the days for which something is written down.
        let noted = crate::lists::days_of(&format!("{y}-{month:02}-"));
        let weeks = (lead + next - first + 6) / 7;
        let pitch = if weeks > 5 { 24. } else { 28. };
        for n in 0..next - first {
            let (cell, day) = (lead + n, n as u32 + 1);
            let (cx, cy) = (r.l + (cell % 7) as f32 * each + each / 2., head + 34. + (cell / 7) as f32 * pitch);
            let is = first + n == today;
            let light = self.lit(Hit::Day(day));
            let round = pitch / 2. - 0.5;
            if is {
                self.canvas.circle(dot(cx, cy), round, look.accent);
            } else if light > 0. {
                // The day fills like a drop that lands.
                self.canvas.circle(dot(cx, cy), round * (0.35 + 0.65 * light), alpha(look.hover, look.hover.a * light));
            }
            if noted.contains(&day) {
                self.canvas.circle(dot(cx, cy + 9.5), 1.7, if is { look.on_accent } else { look.accent });
            }
            let ink = if is { look.on_accent } else if first + n < today { look.dim } else { look.text };
            self.canvas.text_in(&day.to_string(), rect(cx - 16., cy - 11., cx + 16., cy + 11.), if is { Font::Strong } else { Font::Body }, ink, Align::Center, false);
            self.zones.push((rect(cx - each / 2., cy - pitch / 2., cx + each / 2., cy + pitch / 2.), Hit::Day(day)));
        }
    }

    /// What arrived last.
    fn note(&mut self, r: Rect) {
        let look = self.look;
        // ---- what arrived last; else what there is to do; else a quiet word, never a hole
        let card = rect(r.l - 10., r.t, r.r + 10., r.b);
        self.plate(card, Hit::Note, false, 20.);
        let notes = if crate::notes::ON.load(std::sync::atomic::Ordering::Relaxed) && crate::notes::allowed() { crate::notes::recent() } else { Vec::new() };
        let todo = crate::lists::open_things();
        let (sign, head, line, right) = match notes.first() {
            Some(n) => {
                let title = if n.title.is_empty() { n.app.clone() } else { n.title.clone() };
                (0xEA8F, title, n.body.lines().next().unwrap_or_default().to_string(), if notes.len() > 1 { format!("+{}", notes.len() - 1) } else { crate::notes::ago(n.when) })
            }
            None if !todo.is_empty() => (0xE73A, crate::words::said("To do").to_string(), todo[0].clone(), if todo.len() > 1 { format!("+{}", todo.len() - 1) } else { String::new() }),
            None => (0xE73E, crate::words::said("No notifications").to_string(), crate::words::said("Nothing new").to_string(), String::new()),
        };
        let spot = rect(card.l + 14., card.t + 14., card.l + 54., card.b - 14.);
        self.canvas.fill(spot, alpha(look.text, 0.1), if self.square { 0. } else { 12. });
        self.canvas.icon(sign, spot, 17., look.text);
        let w = if right.is_empty() { 0. } else { self.canvas.measure(&right, Font::Small) + 10. };
        self.canvas.text(&head, rect(card.l + 66., card.t + 14., card.r - 40. - w, card.t + 34.), Font::Strong, look.text);
        self.canvas.text(&line, rect(card.l + 66., card.t + 34., card.r - 40., card.t + 53.), Font::Small, look.dim);
        self.canvas.text_in(&right, rect(card.r - 40. - w, card.t + 14., card.r - 40., card.t + 34.), Font::Small, look.dim, Align::Right, false);
        self.way(card, 20., Hit::Notes, look.text);
    }

    fn weather(&mut self, r: Rect) {
        let look = self.look;
        let w = self.given.weather.clone();
        self.warmth(rect(r.l - 10., r.t - 8., r.r + 10., r.t + 98.), Hit::Sky);
        if w.town.is_empty() {
            self.canvas.icon(0xE706, rect(r.l, r.t, r.l + 40., r.t + 44.), 26., look.text);
            self.canvas.text("Weather", rect(r.l, r.t + 52., r.r, r.t + 72.), Font::Strong, look.text);
            self.canvas.text(&crate::bar::sky_waits(), rect(r.l, r.t + 71., r.r, r.t + 90.), Font::Small, look.dim);
        } else {
            let (says, _) = crate::weather::sky(w.code);
            let sign = rect(r.l, r.t, r.l + 48., r.t + 42.);
            self.closer(sign, self.lit(Hit::Sky));
            self.weather_sign(dot(r.l + 24., r.t + 21.), w.code);
            self.closer(sign, 0.);
            self.canvas.large(&format!("{:.0}°", w.degrees), rect(r.l + 58., r.t, r.r + 10., r.t + 44.), 32., true, look.text, Align::Left);
            self.canvas.text(says, rect(r.l, r.t + 52., r.r, r.t + 72.), Font::Strong, look.text);
            let day = if w.offline { format!("{}{}", crate::words::comma(), crate::bar::weather_read(&w)) } else { w.coming().next().map_or(String::new(), |(d, _)| format!("{}{:.0}° / {:.0}°", crate::words::comma(), d.0, d.1)) };
            self.canvas.text(&format!("{}{day}", crate::words::said(&w.town)), rect(r.l, r.t + 71., r.r + 8., r.t + 90.), Font::Small, look.dim);
        }
    }

    /// The moon as it stands in the sky tonight.
    fn moon(&mut self, r: Rect) {
        let (look, y) = (self.look, r.t);
        self.warmth(rect(r.l - 10., y - 8., r.r + 10., y + 136.), Hit::Moon);
        let round = crate::bar::moon_round();
        let (name, lit) = crate::bar::moon();
        let ball = rect(r.l - 1., y + 1., r.l + 77., y + 79.);
        self.closer(ball, self.lit(Hit::Moon));
        self.canvas.moon(dot(r.l + 38., y + 40.), 39., round);
        self.closer(ball, 0.);
        self.canvas.large(&format!("{lit}%"), rect(r.l + 88., y + 16., r.r + 12., y + 44.), 20., true, look.text, Align::Left);
        self.canvas.text("lit", rect(r.l + 88., y + 42., r.r + 12., y + 60.), Font::Small, look.dim);
        self.canvas.text(name, rect(r.l, y + 92., r.r + 8., y + 112.), Font::Strong, look.text);
        let (full, new) = (crate::bar::moon_in(0.5), crate::bar::moon_in(0.));
        let (what, days) = if full < new { ("Full moon in {} days", full) } else { ("New moon in {} days", new) };
        let says = match (days, full < new) {
            (0, true) => crate::words::said("Full moon today").into_owned(),
            (0, false) => crate::words::said("New moon today").into_owned(),
            _ => crate::words::count(what, days as u64),
        };
        self.canvas.text(&says, rect(r.l, y + 111., r.r + 8., y + 130.), Font::Small, look.dim);
    }

    /// The time at the screen today, hour by hour.
    fn screen_time(&mut self, r: Rect) {
        let (look, y) = (self.look, r.t);
        self.warmth(rect(r.l - 10., y - 8., r.r + 10., r.b + 8.), Hit::Screen);
        self.canvas.text("Screen time", rect(r.l, y, r.r, y + 18.), Font::Small, look.dim);
        self.canvas.text_in(&crate::usage::spoken(self.given.screen), rect(r.l, y, r.r, y + 18.), Font::Strong, look.text, Align::Right, false);
        let hours = if demo() { [0, 0, 0, 0, 0, 0, 0, 5, 30, 54, 48, 57, 24, 12, 42, 54, 60, 51, 30, 18, 36, 27, 12, 0] } else { crate::usage::hours() };
        let hour = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() }.wHour as usize;
        // The day begins at six here, and at midnight for who was at the screen in the night.
        let from = if hour < 6 || hours[..6].iter().any(|h| *h > 0) { 0 } else { 6 };
        let each = r.w() / (24 - from) as f32;
        for (i, h) in hours[from..].iter().enumerate() {
            let (x, part) = (r.l + i as f32 * each, *h as f32 / 60.);
            let tall = (part * 36.).max(3.);
            let ink = if i + from == hour { look.accent } else { alpha(look.text, if *h == 0 { 0.13 } else { 0.35 + 0.5 * part }) };
            self.canvas.fill(rect(x + 1., r.b - tall, x + each - 1.4, r.b), ink, if self.square { 0. } else { 2.2 });
        }
    }

    /// What is drawn next comes a little nearer, about the middle of this place. 0: as it was.
    fn closer(&self, r: Rect, light: f32) {
        let light = if crate::rules::still() { 0. } else { light };
        self.canvas.sized((r.l + r.r) / 2., (r.t + r.b) / 2., 1. + 0.07 * light);
    }

    /// Light under the mouse for a group that has no ground of its own.
    fn warmth(&mut self, r: Rect, hit: Hit) {
        let light = self.lit(hit);
        if light > 0. {
            self.canvas.fill(r, alpha(self.look.hover, self.look.hover.a * light), if self.square { 0. } else { 16. });
        }
        self.zones.push((r, hit));
    }

    fn weather_sign(&self, at: Dot, code: u32) {
        weather_sign(&self.canvas, at, code, self.given.weather.night());
    }

    // ------------------------------------------------------------ the PC as living parts

    /// The processor (0), the memory (1) or the graphics (2), with how much they do and what they are called.
    fn piece(&mut self, which: usize, r: Rect, there: f32) {
        let look = self.look;
        let (names, load) = crate::parts::now();
        let gb = |bytes: u64| (bytes as f64 / (1u64 << 30) as f64).round();
        let (number, name) = match which {
            0 => (format!("{:.0}%", load.processor * 100.), names.processor.clone()),
            1 => {
                let memory = names.sticks.iter().sum::<u64>().max(names.memory);
                (crate::words::with("{} GB", &[&gb(load.used).to_string()]), format!("{} {}", crate::words::with("of {}", &[&gb(memory).to_string()]), names.kind))
            }
            _ => (format!("{:.0}%", load.graphics.unwrap_or(0.) * 100.), names.graphics.clone()),
        };
        let spot = rect(r.l, r.t, r.l + r.h(), r.b);
        self.warmth(r.inset(-10., -10.), Hit::Part(which));
        let light = self.lit(Hit::Part(which));
        self.closer(spot, light);
        match which {
            0 => self.chip(spot, there),
            1 => self.sticks(spot, names.sticks.len().clamp(1, 4)),
            _ if names.card => self.fan(spot, there, light),
            _ => self.screen_part(spot),
        }
        self.closer(spot, 0.);
        let l = spot.r + 18.;
        self.canvas.large(&number, rect(l, r.t + 12., r.r + 14., r.t + 40.), 22., true, look.text, Align::Left);
        self.canvas.text(&name, rect(l, r.t + 40., r.r + 12., r.t + 58.), Font::Small, look.dim);
    }

    /// What goes to and from the disk and the network, as light that runs along a line.
    fn lines(&mut self, r: Rect) {
        let look = self.look;
        let load = crate::parts::now().1;
        let speed = |bytes: u64| match bytes {
            b if b >= 1 << 20 => format!("{:.0} MB/s", b as f64 / (1u64 << 20) as f64),
            b => format!("{} KB/s", b >> 10),
        };
        let net = &self.given.now;
        let lines = [("Disk", load.drive.map(speed)), ("Network", Some(format!("{} {}", if net.down >= net.up { "↓" } else { "↑" }, speed(net.down.max(net.up)))))];
        for (i, (name, says)) in lines.into_iter().enumerate() {
            let Some(says) = says else { continue };
            let y = r.t + i as f32 * 42.;
            self.canvas.text(name, rect(r.l, y, r.r, y + 18.), Font::Small, look.dim);
            self.canvas.text_in(&says, rect(r.l, y, r.r, y + 18.), Font::Strong, look.text, Align::Right, false);
            self.flow(rect(r.l, y + 23., r.r, y + 28.), self.turned[1 + i], self.levels[3 + i], i == 1);
        }
    }

    fn body(&self) -> (Color, Color) {
        if self.look.dark { (rgb(0x33363D, 1.), rgb(0x17181C, 1.)) } else { (rgb(0xFFFFFF, 1.), rgb(0xDFE1E7, 1.)) }
    }

    /// The accent, and the same with more light in it.
    fn liquid(&self) -> (Color, Color) {
        let a = Color { a: 1., ..self.look.accent };
        (a, Color { r: mix(a.r, 1., 0.45), g: mix(a.g, 1., 0.45), b: mix(a.b, 1., 0.45), a: 1. })
    }

    /// The processor: a chip whose fields light up with what the threads under them do.
    fn chip(&self, r: Rect, there: f32) {
        let (c, look) = (&self.canvas, self.look);
        let (accent, bright) = self.liquid();
        let die = r.inset(4., 4.);
        let pin = alpha(look.text, 0.28);
        for i in 0..6 {
            let at = 11. + i as f32 * (die.w() - 22.) / 5.;
            for p in [rect(die.l + at - 1.4, r.t, die.l + at + 1.4, die.t + 1.), rect(die.l + at - 1.4, die.b - 1., die.l + at + 1.4, r.b), rect(r.l, die.t + at - 1.4, die.l + 1., die.t + at + 1.4), rect(die.r - 1., die.t + at - 1.4, r.r, die.t + at + 1.4)] {
                c.fill(p, pin, 1.);
            }
        }
        let k = if self.square { 0. } else { 1. };
        let (top, low) = self.body();
        c.shade(die, top, low, 14. * k);
        c.stroke(die.inset(0.5, 0.5), alpha(look.text, 0.16), 13.5 * k, 1.);
        let inside = die.inset(7., 7.);
        let (across, rows) = crate::parts::fields(crate::parts::now().1.cores.len().max(1));
        let gap = if across > 6 { 2. } else { 3.5 };
        let (w, h) = ((inside.w() + gap) / across as f32 - gap, (inside.h() + gap) / rows as f32 - gap);
        for (i, load) in self.cores.iter().enumerate().take(across * rows) {
            let (x, y) = (inside.l + (i % across) as f32 * (w + gap), inside.t + (i / across) as f32 * (h + gap));
            let f = rect(x, y, x + w, y + h);
            let round = (w.min(h) * 0.3).min(4.) * k;
            c.fill(f, alpha(look.text, 0.08), round);
            let much = 0.12 + 0.88 * load.clamp(0., 1.);
            if *load > 0.45 {
                c.glow(dot((f.l + f.r) / 2., (f.t + f.b) / 2.), w.max(h) * 1.25, alpha(accent, 0.42 * (load - 0.45) / 0.55 * there));
            }
            c.shade(f, alpha(bright, much), alpha(accent, much), round);
        }
    }

    /// The memory: its sticks, filled as far as they are in use. What fills them moves a little, as liquid does.
    fn sticks(&self, r: Rect, count: usize) {
        let (c, look) = (&self.canvas, self.look);
        let (accent, bright) = self.liquid();
        let gap = 5.;
        let w = ((r.w() + gap) / count as f32 - gap).min(22.);
        let left = r.l + (r.w() - (w + gap) * count as f32 + gap) / 2.;
        let t = ticks() as f32 / 1000.;
        for i in 0..count {
            let s = rect(left + i as f32 * (w + gap), r.t, left + i as f32 * (w + gap) + w, r.b);
            let round = if self.square { 0. } else { 6. };
            c.fill(s, alpha(look.text, 0.08), round);
            let well = s.inset(2.5, 2.5);
            let begun = c.within(well, (round - 2.).max(0.));
            for (ahead, much, high) in [(1.7, 0.35, 2.4), (0., 1., 1.7)] {
                let top = well.b - well.h() * self.levels[1].clamp(0.02, 1.);
                let mut line = vec![(well.l - 1., well.b + 1.)];
                for n in 0..=16 {
                    let part = n as f32 / 16.;
                    line.push((well.l - 1. + (well.w() + 2.) * part, top + (part * 5.6 + t * 1.7 + ahead + i as f32 * 1.3).sin() * high - if much < 1. { 1.5 } else { 0. }));
                }
                line.push((well.r + 1., well.b + 1.));
                c.filled(&line, alpha(bright, much), alpha(accent, much));
            }
            c.whole_again(begun);
            c.stroke(s.inset(0.5, 0.5), alpha(look.text, 0.18), (round - 0.5).max(0.), 1.);
            c.fill(rect(s.l + 4.5, s.t + 6., s.l + 6., s.b - 7.), rgb(0xFFFFFF, 0.24), 0.7);
        }
    }

    /// The graphics card: its fan turns as fast as it works, a ring says how much.
    fn fan(&self, r: Rect, there: f32, light: f32) {
        let (c, look) = (&self.canvas, self.look);
        let (m, radius) = (dot((r.l + r.r) / 2., (r.t + r.b) / 2.), r.w() / 2. - 1.);
        let (accent, _) = self.liquid();
        let (top, low) = self.body();
        c.shade(rect(m.x - radius, m.y - radius, m.x + radius, m.y + radius), top, low, radius);
        c.blades(m, radius - 6.5, self.turned[0] + 0.3 * light, alpha(look.text, 0.1), alpha(look.text, 0.32));
        c.circle(m, 8.5, if look.dark { rgb(0x2A2C32, 1.) } else { rgb(0xFFFFFF, 1.) });
        c.arc(m, radius - 1.5, 1., alpha(look.text, 0.13), 3.);
        let load = self.levels[2];
        if load > 0.3 {
            c.glow(m, radius * 1.3, alpha(accent, 0.16 * load * there));
        }
        c.arc(m, radius - 1.5, load, accent, 3.);
    }

    /// Graphics that are part of the processor have no fan: a small screen that fills with light instead.
    fn screen_part(&self, r: Rect) {
        let (c, look) = (&self.canvas, self.look);
        let (accent, bright) = self.liquid();
        let (top, low) = self.body();
        let k = if self.square { 0. } else { 1. };
        let s = rect(r.l, r.t + 8., r.r, r.b - 16.);
        c.shade(s, top, low, 9. * k);
        c.stroke(s.inset(0.5, 0.5), alpha(look.text, 0.18), 8.5 * k, 1.);
        let glass = s.inset(5., 5.);
        c.fill(glass, alpha(look.text, 0.08), 5. * k);
        let w = glass.w() / 7.;
        for i in 0..7 {
            let t = ticks() as f32 / 1000. * 2.2 + i as f32 * 1.7;
            let high = glass.h() * (self.levels[2] * (0.75 + 0.25 * t.sin())).clamp(0.05, 1.);
            c.shade(rect(glass.l + i as f32 * w + 1.2, glass.b - high, glass.l + (i + 1) as f32 * w - 1.2, glass.b), bright, accent, 2. * k);
        }
        c.fill(rect((r.l + r.r) / 2. - 14., r.b - 10., (r.l + r.r) / 2. + 14., r.b - 7.), alpha(look.text, 0.3), 1.5 * k);
    }

    /// Light that runs along a line, faster and longer the more goes through. `back`: towards the start.
    fn flow(&self, r: Rect, turned: f32, much: f32, back: bool) {
        let (c, look) = (&self.canvas, self.look);
        let (accent, bright) = self.liquid();
        let round = if self.square { 0. } else { r.h() / 2. };
        c.fill(r, alpha(look.text, 0.13), round);
        let begun = c.within(r, round);
        let long = 18. + 54. * much;
        for i in 0..4 {
            let at = (i as f32 / 4. + turned + (i * i) as f32 * 0.031).fract() * (r.w() + 2. * long) - long;
            let (head, tail) = if back { (r.r - at, r.r - at + long) } else { (r.l + at, r.l + at - long) };
            c.streak(r, head, tail, accent, bright);
        }
        c.whole_again(begun);
    }

    fn state(&self) {
        let mut at = RECT::default();
        unsafe { _ = GetWindowRect(self.hwnd, &mut at) };
        let s = self.canvas.scale();
        let on = |r: Rect| format!("{} {} {} {}", at.left + (r.l * s) as i32, at.top + (r.t * s) as i32, at.left + (r.r * s) as i32, at.top + (r.b * s) as i32);
        let (shape, _) = self.shape();
        let mut out = format!("open {:.3}\r\nwants {}\r\npinned {}\r\nthrough {}\r\nshape {}\r\nsmall {}\r\nboard {}\r\n", self.open.at, self.wants as u8, self.pinned as u8, self.through as u8, on(shape), on(self.pill()), on(self.board()));
        out += &format!("out {:.2} apart {}\r\nastray {}\r\nvisits {}\r\nhot {:?}\r\n", self.come.at, self.apart.is_some() as u8, crate::tasks::ASTRAY.load(std::sync::atomic::Ordering::Relaxed), self.visits.is_some() as u8, self.hot);
        out += &format!("arranges {}\r\nboard is {}\r\n", self.arranges as u8, self.board.text());
        let (time, _) = self.small();
        out += &format!("time {time_wide:.0} {size:.0} {time}\r\npage {:?}\r\nweather {} offline: {}\r\n", crate::sheet::on_now(), self.given.weather.town, self.given.weather.offline, time_wide = self.canvas.figures_wide(&time) * self.tall(), size = self.tall());
        out += &format!("says {:.3} {}\r\n", self.noted.at, self.note.as_ref().map_or(String::new(), |n| format!("{} {}", n.letters, n.words)));
        out += &format!("song {:.3}\r\nwith {}\r\ntune {:.3}\r\nside {:.3} {}\r\n", self.song.at, if self.song.at > 0.01 { on(self.pill()) } else { String::new() }, self.tune.at, self.side.at, self.aside);
        for (r, hit) in &self.zones {
            out += &format!("zone {} {hit:?}\r\n", on(if self.full.at > 0.01 { self.canvas_flip(*r) } else { *r }));
        }
        out += &format!("switches quiet {} awake {} tiling {} dark {} night {}\r\n", crate::toast::is_quiet() as u8, self.given.awake as u8, self.settings.tiling as u8, self.look.dark as u8, crate::system::warm_told());
        let (names, load) = crate::parts::now();
        out += &format!("parts {names:?}\r\nload {load:?}\r\n");
        _ = std::fs::write(join(&crate::settings::folder(), "notch.txt"), out);
    }
}

unsafe extern "system" fn handle(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_CALLED => _ = called(w.0),
            WM_TIMER if w.0 == LISTS => {
                _ = KillTimer(Some(hwnd), LISTS);
                with(|n| if n.wants { n.turn_to(n.asked) });
            }
            WM_TIMER if w.0 == crate::look::WARM => {
                _ = InvalidateRect(Some(hwnd), None, false);
                _ = UpdateWindow(hwnd);
            }
            // While it is hidden, `ValidateRect` does nothing and the same message would come again without end, before
            // every timer of the program. What Windows does by itself takes it off.
            WM_PAINT if !IsWindowVisible(hwnd).as_bool() => return DefWindowProcW(hwnd, message, w, l),
            WM_PAINT => {
                if with(|n| n.paint()).is_none() {
                    crate::look::later(hwnd);
                }
                _ = ValidateRect(Some(hwnd), None);
            }
            WM_TIMER if w.0 == 2 => {
                with(|n| {
                    if !n.step() {
                        crate::beat::off(hwnd, 2);
                    }
                    n.redraw();
                });
            }
            WM_TIMER if w.0 == KNOWS => {
                _ = KillTimer(Some(hwnd), KNOWS);
                // Read once ahead, so that the board is complete the first time it opens.
                with(|n| {
                    if n.settings.notched() {
                        crate::parts::look();
                        n.ask();
                    }
                });
            }
            WM_TIMER if w.0 == 5 => _ = with(|n| n.watch()),
            WM_CHANGED => {
                with(|n| if w.0 == 1 { n.place() } else { n.redraw() });
            }
            WM_AIR => {
                let air = take::<(Option<bool>, Option<bool>, String)>(l);
                with(|n| n.air = *air);
            }
            WM_LIGHT => _ = with(|n| if n.held != Some(Hit::Light) { n.bright = (w.0 <= 100).then_some(w.0 as u32) }),
            WM_BEHIND => {
                let all = take::<Vec<String>>(l);
                with(|n| n.programs = *all);
            }
            WM_ICON => {
                let picture = take::<Picture>(l);
                with(|n| n.icons.insert(picture.key.clone(), (*picture, None)));
            }
            WM_STATE => _ = with(|n| n.state()),
            WM_FILM => {
                crate::base::FILM.fetch_add(w.0 as u64, std::sync::atomic::Ordering::Relaxed);
                with(|n| {
                    if n.wants || n.tunes || n.over || n.rests > 0 {
                        n.watch();
                    }
                    n.step();
                    n.paint();
                });
                _ = windows::Win32::Graphics::Dwm::DwmFlush();
            }
            WM_MOUSEMOVE => {
                with(|n| {
                    let p = n.mouse();
                    let goes = n.drags();
                    match n.held {
                        _ if goes => {}
                        Some(hit @ (Hit::Sound | Hit::Light)) => n.pull(hit, p.x),
                        _ => {
                            let on = n.at(if n.full.at > 0.01 { dot(n.flip_back(p.x), p.y) } else { p });
                            n.heat(on);
                            // Windows tells of a mouse that lies still, too.
                            if std::mem::replace(&mut n.lain, (p.x, p.y)) != (p.x, p.y) {
                                n.ringed = false;
                            }
                            let mut track = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                            _ = TrackMouseEvent(&mut track);
                        }
                    }
                });
            }
            WM_KEYDOWN if w.0 as u16 == VK_ESCAPE.0 => {}
            WM_KEYDOWN => _ = with(|n| n.key(VIRTUAL_KEY(w.0 as u16))),
            WM_ACTIVATE if w.0 & 0xFFFF == 0 => {
                // Another program is used: the board goes. Its own page is not another program.
                let mut class = [0u16; 32];
                let count = GetClassNameW(HWND(l.0 as *mut _), &mut class) as usize;
                if !String::from_utf16_lossy(&class[..count]).starts_with("Dockt") {
                    with(|n| if n.keyed { n.shut() });
                }
            }
            WM_MOUSELEAVE => _ = with(|n| if !n.keyed { n.heat(None) }),
            WM_LBUTTONDOWN => {
                with(|n| {
                    n.held = n.hot;
                    n.take_hold();
                    if let Some(hit @ (Hit::Sound | Hit::Light)) = n.hot {
                        SetCapture(hwnd);
                        let x = n.mouse().x;
                        n.pull(hit, x);
                    }
                });
            }
            WM_LBUTTONUP => {
                // First the part is let down: the mouse given back means to a part that it is lost.
                let down = with(|n| {
                    n.pressed_at = None;
                    (n.let_down(), n.held.take())
                });
                _ = ReleaseCapture();
                with(|n| {
                    let Some((false, held)) = down else { return };
                    if let Some(hit) = held.filter(|h| n.hot == Some(*h)) {
                        n.press(hit);
                    }
                });
            }
            WM_RBUTTONUP => {
                // While the parts are being arranged it ends that, else it brings the menu.
                let arranges = with(|n| {
                    let was = n.arranges;
                    if was {
                        n.arrange(false);
                    }
                    was
                });
                if arranges == Some(false) {
                    crate::bar::notch_menu();
                }
            }
            WM_CAPTURECHANGED => {
                with(|n| {
                    if n.pulled.take().is_some() {
                        n.wake();
                    }
                    // A slider lets go too, else it would follow a mouse that holds nothing.
                    if matches!(n.held, Some(Hit::Sound | Hit::Light)) {
                        n.held = None;
                    }
                });
            }
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            _ => return crate::speak::other(hwnd, message, w, l),
        }
        LRESULT(0)
    }
}

impl Notch {
    /// A place as the mouse gives it, on a board that is drawn the other way round for Arabic.
    fn flip_back(&self, x: f32) -> f32 {
        if crate::words::arabic() { 2. * self.middle() - x } else { x }
    }
}

pub fn start() {
    unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let class = WNDCLASSW { lpfnWndProc: Some(handle), hInstance: instance.into(), lpszClassName: CLASS, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() };
        RegisterClassW(&class);
        let style = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP | WS_EX_TRANSPARENT | WS_EX_LAYERED;
        let Ok(hwnd) = CreateWindowExW(style, CLASS, &h(crate::NAME), WS_POPUP, 0, 0, 100, 100, None, None, Some(instance.into()), None) else { return };
        _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);
        let settings = Settings::load();
        let theme = settings.theme_of(crate::settings::NOTCH);
        let Ok(canvas) = Canvas::new(hwnd, &theme) else { return };
        canvas.own_light.set(true);
        let mut notch = Notch {
            hwnd,
            canvas,
            look: Look::read(&theme).floating(),
            square: false,
            settings,
            given: Given::default(),
            most: 1200.,
            board: Board::default(),
            laid: Laid::default(),
            stood: Vec::new(),
            spread: Way::default(),
            arranges: false,
            shelf: Way::default(),
            shelf_tall: Way::default(),
            pulled: None,
            pressed_at: None,
            open: Way::default(),
            full: Way::default(),
            swell: Way::default(),
            song: Way::default(),
            side: Way::default(),
            near: Vec::new(),
            near_at: Way::default(),
            tune: Way::default(),
            wants: false,
            tunes: false,
            loud: Way::default(),
            louds: 0,
            tells: Way::rest(1.),
            volume: (0, false),
            level: 0.,
            over: false,
            pinned: false,
            later: None,
            asked: 0,
            keyed: false,
            ringed: false,
            lain: (0., 0.),
            visits: None,
            come: Way::rest(1.),
            heads: None,
            apart: None,
            returns: 0,
            pace: 1., slides: (true, false, false),
            leans: 0,
            rests: 0,
            away: 0,
            last: None,
            gone: 0,
            aside: String::new(),
            said: HashMap::new(),
            note: None,
            note_till: 0,
            noted: Way::default(),
            hidden: Way::default(),
            hides: false,
            cover: (0, Vec::new()),
            zones: Vec::new(),
            kept: HashMap::new(),
            hot: None,
            was: None,
            warm: 0,
            held: None,
            tracks: [(0., 1.); 2],
            cores: Vec::new(),
            levels: [0.; 6],
            turned: [0.; 3],
            stepped: 0,
            air: (None, None, String::new()),
            bright: None,
            programs: Vec::new(),
            icons: HashMap::new(),
            looked: 0,
            lent: false,
            along: false,
            paged: 0.,
            page_over: rect(0., 0., 0., 0.),
            spent: false,
            barred: None, staged: None,
            through: true,
        };
        notch.place();
        THE.with(|n| *n.borrow_mut() = Some(notch));
        SetTimer(Some(hwnd), KNOWS, 2500, None);
    }
}

/// How much of a page is there, and as much of what it lies over is gone, when it has come this far.
pub fn turned(much: f32) -> f32 {
    pour::soft(much, 0.04, 0.6)
}

/// A page within the notch has come this far.
pub fn paged(much: f32) {
    with(|n| {
        n.paged = if much < 0.003 { 0. } else { much };
        if n.paged > 0. {
            n.take_back();
        }
        n.redraw();
    });
}

/// Something the bar knows changed. `all`: the settings or the look did.
pub fn changed(all: bool) {
    unsafe {
        if let Some(window) = with(|n| n.hwnd) {
            if all {
                _ = PostMessageW(Some(window), WM_CHANGED, WPARAM(1), LPARAM(0));
            } else if IsWindowVisible(window).as_bool() {
                _ = InvalidateRect(Some(window), None, false);
            }
        }
    }
}

fn under_mouse(r: &RECT) -> bool {
    let mut p = POINT::default();
    unsafe { _ = GetCursorPos(&mut p) };
    p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom
}

/// Whether the mouse is on the strip itself, not on a window that lies over it.
fn uncovered() -> bool {
    let mut p = POINT::default();
    let mut class = [0u16; 32];
    unsafe {
        _ = GetCursorPos(&mut p);
        let count = GetClassNameW(GetAncestor(WindowFromPoint(p), GA_ROOT), &mut class).max(0) as usize;
        matches!(String::from_utf16_lossy(&class[..count]).as_str(), "Dockt" | "DocktNotch" | "DocktSecond" | "DocktToast" | "DocktPop")
    }
}

/// How far along a slider the mouse is. In Arabic it runs from the right to the left, so its end lies before its start.
fn pulled_to((from, to): (f32, f32), x: f32) -> f32 {
    let long = to - from;
    if long.abs() < 1. { 0. } else { ((x - from) / long).clamp(0., 1.) }
}

#[cfg(test)]
mod tests {
    use super::pulled_to;

    #[test]
    fn a_slider_runs_both_ways() {
        for (track, x, is) in [((10., 110.), 60., 0.5), ((110., 10.), 60., 0.5), ((110., 10.), 85., 0.25), ((110., 10.), 200., 0.), ((110., 10.), 0., 1.), ((5., 5.), 9., 0.)] {
            assert_eq!(pulled_to(track, x), is, "{track:?} {x}");
        }
    }
}

/// Closes the board, when it is open.
pub fn close() {
    with(|n| if n.wants { n.shut() });
}

/// A window was opened from the board or one of its pages: the board goes and stays away.
pub fn done() {
    // Asked from within the notch itself this does nothing: there it is done already.
    with(|n| n.done());
}

/// The mouse moves over the strip under the notch.
pub fn near() {
    with(|n| n.near());
}

/// A press on the strip: on the small notch it opens the board, which then stays.
pub fn pressed() {
    with(|n| {
        let p = n.mouse();
        let (shape, _) = n.shape();
        if p.x >= shape.l - 4. && p.x < shape.r + 4. {
            n.reveal(true);
        }
    });
}

/// The shape that Start takes over: where it is on the screen, how round, and how far the board was open.
pub struct Lent {
    pub shape: RECT,
    pub round: f32,
    pub open: f32,
    /// No clock stands there: it comes from behind the edge and goes back there.
    pub hangs: bool,
    /// The notch itself is on another screen.
    pub apart: bool,
}

/// Start begins to go back: on the first screen the notch comes down again as the other one goes up.
pub fn returns() {
    with(|n| {
        if n.apart.is_some() && n.returns == 0 {
            n.returns = ticks() + 130;
            n.wake();
        }
    });
}

/// Start takes the shape as it is. `None`: there is no notch.
pub fn lend() -> Option<Lent> {
    with(|n| {
        if !n.settings.notched() {
            return None;
        }
        n.take_back();
        // Out of the board that is open there; or, on another screen, out of its clock or from behind its edge, while
        // the notch goes up on the first one.
        let to = n.under();
        let there = if n.heads.is_some() { None } else { n.visits };
        if to != there && (there.is_some() || n.heads.is_some()) {
            n.shut();
            (n.open, n.full, n.heads) = (Way::default(), Way::default(), None);
            n.arrive(None, Then::Rest);
        }
        if let Some(on) = to.filter(|_| to != n.visits) {
            n.shut();
            (n.lent, n.apart, n.returns) = (true, Some(on), 0);
            VISITS.set(Some((on.left, on.top)));
            crate::second::redraw();
            n.wake();
            return Some(Lent { shape: n.small_on(on), round: fit::round(), open: 0., hangs: !n.settings.second, apart: true });
        }
        let (shape, round) = n.shape();
        let open = n.open.at;
        n.lent = true;
        n.come = Way::rest(1.);
        n.canvas.slide(&[0.], 1.);
        n.shut();
        // The search draws the shape from here on, and brings its own shadow.
        crate::shade::lies(n.hwnd, Vec::new(), Default::default(), 0);
        Some(Lent { shape: n.on_screen(shape), round, open, hangs: if n.visits.is_some() { !n.settings.second } else { fit::hides() }, apart: false })
    })
    .flatten()
}

/// Start has drawn the shape anew: what is leaving the board stays within it.
pub fn along() {
    with(|n| {
        if n.lent && n.apart.is_none() && n.full.at > 0.01 {
            n.along = true;
            n.paint();
            n.along = false;
        }
    });
}

/// Start lies there now: what is leaving the board goes out over it.
pub fn over() {
    with(|n| {
        if n.apart.is_some() {
            return;
        }
        n.paint();
        unsafe { _ = SetWindowPos(n.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
    });
}

/// Where the small notch is on the screen: Start goes back to there.
pub fn home() -> Option<RECT> {
    with(|n| match n.apart.or(n.heads.and_then(|h| h.0)) {
        Some(on) => n.small_on(on),
        None => n.on_screen(rect(n.middle() - n.wide() / 2., fit::top(), n.middle() + n.wide() / 2., fit::top() + fit::high())),
    })
}

/// Asked for from elsewhere, by a key or by Start: the board opens and stays (0), on the list of the notifications (1),
/// or on the page of the PC (3), the screen time (4) or the sky (5). Asked again it goes. False: there is no notch to
/// open.
pub fn called(what: usize) -> bool {
    with(|n| {
        if !n.settings.notched() || n.hides {
            return false;
        }
        if n.lent {
            // Start has the shape: once it is back, the board follows out of it.
            n.later = Some(what);
            return true;
        }
        if n.wants && (what == 0 || n.paged > 0.) {
            n.done();
            n.wake();
            return true;
        }
        let to = if n.wants { n.visits } else { n.under() };
        n.head(to, Then::Call(what));
        true
    }) == Some(true)
}

/// A page has gone: the keys are the board's again, if it is used with them.
pub fn listen() -> bool {
    let window = with(|n| (n.wants && n.keyed).then_some(n.hwnd)).flatten();
    if let Some(window) = window {
        crate::away::take(window);
    }
    window.is_some()
}

/// Escape was pressed, in whichever program: the board goes.
pub fn escape() {
    with(|n| {
        if n.wants {
            if n.arranges { n.press(Hit::Done) } else { n.done() }
        }
    });
}

/// The sky in colour: a sun, clouds, rain, snow or lightning.
pub fn weather_sign(c: &Canvas, at: Dot, code: u32, night: bool) {
    let clouded = code >= 1;
    let sun = if clouded { dot(at.x - 8., at.y - 6.) } else { at };
    if code <= 2 {
        if night {
            c.moon(sun, if clouded { 13. } else { 18. }, crate::bar::moon_round());
        } else {
            c.sky(sun, if clouded { 21. } else { 28. }, 0);
        }
    }
    if clouded {
        let (x, y) = (at.x + 2., at.y + 6.);
        let (top, low) = if code >= 51 { (rgb(0xE3E7EF, 1.), rgb(0x9AA3B5, 1.)) } else { (rgb(0xFFFFFF, 1.), rgb(0xC3CAD8, 1.)) };
        // One outline, so that no edges show inside the cloud.
        let (mut line, puffs) = (vec![(x - 17., y + 11.)], [(x - 11., y + 3., 8.), (x + 1., y - 4., 11.), (x + 13., y + 3., 8.)]);
        for i in 0..=34 {
            let px = x - 19. + i as f32 * 40. / 34.;
            let up = puffs.iter().filter_map(|p| { let d: f32 = p.2 * p.2 - (px - p.0).powi(2); (d > 0.).then(|| p.1 - d.sqrt()) }).fold(y + 11., f32::min);
            line.push((px, up.min(y + 11.)));
        }
        line.push((x + 19., y + 11.));
        c.filled(&line, top, low);
        let wet = rgb(0x5AA9F5, 1.);
        for i in 0..3 {
            let (px, py) = (x - 10. + i as f32 * 9., y + 15.);
            match code {
                71..=77 | 85 | 86 => c.circle(dot(px, py + 2.), 1.8, rgb(0xFFFFFF, 1.)),
                51..=99 => c.line(dot(px + 1.5, py), dot(px - 1., py + 6.), wet, 2.),
                _ => {}
            }
        }
        if code >= 95 {
            c.filled(&[(x + 1., y + 8.), (x - 5., y + 18.), (x, y + 18.), (x - 2., y + 26.), (x + 6., y + 15.), (x + 1., y + 15.), (x + 5., y + 8.)], rgb(0xFFE07A, 1.), rgb(0xFFB52E, 1.));
        }
    }
}

fn clock_of(canvas: &Canvas, seconds: bool) -> (String, f32) {
    let (time, _) = crate::bar::clock_now(seconds);
    let wide: String = time.chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect();
    (time, (canvas.figures_wide(&wide) * fit::figures() + 34.).max(84.) + fit::px(fit::WIDE).ceil())
}

/// The time as the small notch says it, and how wide that is, for the other screens.
pub fn small_clock(canvas: &Canvas) -> (String, f32) {
    clock_of(canvas, with(|n| n.settings.seconds) == Some(true))
}

/// What this PC can show on the board.
pub fn knows(part: usize) -> bool {
    with(|n| n.has(part)) != Some(false)
}

/// From the settings: a part is put on the board, where there is room, or taken off. False: there is no room for it.
pub fn put(part: usize) -> bool {
    with(|n| {
        let board = if n.board.has(part) { Some(n.board.without(part)) } else { n.board.somewhere(part, n.most) };
        board.map(|board| {
            n.board = board;
            n.keep();
        }).is_some()
    }) == Some(true)
}

/// From the settings: a part takes the place of another on the board. False: it has no room there.
pub fn shift(part: usize, onto: usize) -> bool {
    with(|n| {
        n.board.moved(part, onto, n.most).map(|board| {
            n.board = board;
            n.keep();
        }).is_some()
    }) == Some(true)
}

/// A style is being made in the settings: the notch wears it while the knob is still in the hand.
pub fn dress() {
    with(|n| {
        n.take_back();
        let theme = n.settings.theme_of(crate::settings::NOTCH);
        n.look = Look::read(&theme).floating();
        n.square = theme.square();
        n.pace = pace(theme.own.style());
        _ = n.canvas.set_fonts(&theme);
        if n.open.at < 0.01 {
            n.canvas.unsnap();
        }
        n.wake();
        n.redraw();
    });
}

/// A slider of the settings moves: the notch takes the new numbers at once.
pub fn refit() {
    with(|n| {
        n.canvas.own_rows.set((fit::strip() * n.canvas.scale()) as usize);
        if n.open.at < 0.01 {
            n.canvas.unsnap();
        }
        n.wake();
    });
}

/// From the settings: the board opens to be arranged.
pub fn arrange() {
    with(|n| {
        let to = if n.wants { n.visits } else { n.under() };
        n.head(to, Then::Arrange);
    });
}

/// The clock on another screen was reached: the notch comes there and opens.
pub fn visit(screen: RECT, stays: bool) {
    with(|n| {
        let waits = !stays && n.barred.is_some_and(|r| under_mouse(&r));
        if n.settings.notched() && !n.hides && !n.lent && !n.wants && n.open.at < 0.01 && !waits {
            n.head(Some(screen), Then::Reveal(stays));
        }
    });
}

/// Something is to hang from the small notch on this screen for a while: it goes there. `None`: the first screen.
pub fn lean(screen: Option<RECT>, long: u64) {
    with(|n| {
        if n.settings.notched() && !n.hides && !n.lent && !n.wants && n.open.at < 0.05 {
            n.leans = ticks() + long;
            if n.visits != screen {
                n.head(screen, Then::Rest);
            }
            unsafe { SetTimer(Some(n.hwnd), 5, 30, None) };
        }
    });
}

/// The sound was changed while a song plays: the notch grows into the board of the song with the sound on it. False: there
/// is no song in it now, and something else has to show it.
pub fn loud(level: u32, off: bool, long: u64) -> bool {
    with(|n| {
        let can = n.settings.notched() && !n.hides && !n.lent && !n.wants && n.open.at < 0.05 && n.visits.is_none() && n.given.shown && n.last.is_some() && n.song.at > 0.6;
        if !can {
            return false;
        }
        if n.louds == 0 {
            n.level = if n.tune.at < 0.02 { level as f32 } else { n.level };
        }
        if n.tune.at < 0.02 {
            // It grows with the sound on it from the first moment.
            n.loud = Way::rest(1.);
        }
        (n.volume, n.louds, n.tunes, n.away) = ((level, off), ticks() + long, true, 0);
        unsafe { SetTimer(Some(n.hwnd), 5, 30, None) };
        n.wake();
        true
    }) == Some(true)
}

/// Says something beside the clock for a moment, in the way the song stands there: the notch gets wider for it and small
/// again after. False: it is not there, or open, and something else has to say it.
fn note(new: Note, long: u64) -> bool {
    with(|n| {
        if !n.settings.notched() || n.hides || n.lent || n.wants || n.open.at >= 0.05 {
            return false;
        }
        (n.tunes, n.louds) = (false, 0);
        (n.note, n.note_till) = (Some(new), ticks() + long);
        unsafe { SetTimer(Some(n.hwnd), 5, 30, None) };
        n.wake();
        true
    }) == Some(true)
}

/// The language the keyboard writes now: its letters and its name.
pub fn writes(letters: &str, name: &str, long: u64) -> bool {
    note(Note { letters: letters.into(), sign: 0, words: name.into() }, long)
}

/// A switch that was turned from elsewhere.
pub fn says(sign: u16, words: &str) -> bool {
    note(Note { letters: String::new(), sign, words: crate::words::said(words).into() }, 1800)
}

/// What hangs from it stays longer.
pub fn stay(long: u64) {
    with(|n| if n.visits.is_some() { n.leans = n.leans.max(ticks() + long) });
}

/// Whether the notch is at the top of this screen now, instead of the clock that stands there.
pub fn visits(screen: &RECT) -> bool {
    VISITS.get() == Some((screen.left, screen.top))
}

/// Where the small notch is, when something can pour out of it: it is there, small, and not lent to Start.
pub fn spout() -> Option<RECT> {
    with(|n| n.settings.notched() && !n.hides && !n.lent && !n.wants && n.open.at < 0.05).filter(|can| *can).and_then(|_| home())
}

/// The board is open, with the sound and the brightness on it.
pub fn opened() -> bool {
    with(|n| n.settings.notched() && !n.hides && n.wants) == Some(true)
}

/// Where the open board lies on the screen.
pub fn open_on() -> Option<RECT> {
    with(|n| (n.settings.notched() && !n.hides && n.wants).then(|| n.on_screen(n.board()))).flatten()
}

/// The shape comes back from Start, small.
pub fn back() {
    with(|n| {
        if n.lent {
            if n.apart.take().is_some() {
                n.returns = 0;
                VISITS.set(n.visits.map(|r| (r.left, r.top)));
                crate::second::redraw();
            }
            (n.lent, n.spent, n.open, n.full, n.swell) = (false, true, Way::default(), Way::default(), Way::default());
            unsafe { SetTimer(Some(n.hwnd), 5, 30, None) };
            n.paint();
            n.wake();
            if let Some(what) = n.later.take() {
                unsafe { _ = PostMessageW(Some(n.hwnd), WM_CALLED, WPARAM(what), LPARAM(0)) };
            }
        }
    });
}

/// Something fills the whole screen, or no longer does.
pub fn give_way(full: bool) {
    with(|n| {
        if n.hides != full && n.settings.notched() {
            n.hides = full;
            if full {
                n.shut();
            } else {
                unsafe { _ = SetWindowPos(n.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW) };
            }
            n.wake();
        }
    });
}
