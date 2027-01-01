//! The bar itself: one window along an edge of the screen, drawn as islands. Programs on one side, the pill in the
//! middle, the meters, the quick controls and the clock on the other.
use std::sync::atomic::{AtomicU64, Ordering};
use crate::base::*;
use crate::look::*;
use crate::media::{self, Key, Song};
use crate::lists;
use crate::rate::{self, Rate};
use crate::kit::{STYLES, Shape};
use crate::settings::{MORE, Settings, WORLD, Way, folder};
use crate::weather::{self, Weather};
use crate::system::{Meter, Now};
use crate::tasks::{self, Task};
use crate::{taskbar, update};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::mpsc::{Sender, channel};
use crate::rules;
use windows::Win32::System::Threading::{GetCurrentProcess, GetCurrentProcessId, OpenProcess, PROCESS_TERMINATE, TerminateProcess};
use windows::Win32::Foundation::*;
use windows::Win32::Globalization::*;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

pub const CLASS: PCWSTR = w!("Dockt");
const WM_ICON: u32 = WM_APP + 1;
const WM_NOW: u32 = WM_APP + 2;
const WM_SONG: u32 = WM_APP + 3;
const WM_MADE: u32 = WM_APP + 68;
const WM_COVER: u32 = WM_APP + 4;
const WM_UPDATE: u32 = WM_APP + 5;
/// Writes what is on the bar into `state.txt`, for the tests.
pub const WM_STATE: u32 = WM_APP + 6;
const WM_APPBAR: u32 = WM_APP + 7;
pub const WM_MENU: u32 = WM_APP + 29;
/// What the menus and the settings ask of the bar: a new start, and the end.
pub const RESTART: usize = 298;
pub const QUIT: usize = 299;
/// Another run takes over: leave without bringing Windows' taskbar back.
const WM_LEAVE: u32 = WM_APP + 8;
/// A timer of so many seconds, asked for by the search.
pub const WM_SET_TIMER: u32 = WM_APP + 9;
/// A press in the panel that opens under the pill.
pub const WM_PANEL: u32 = WM_APP + 10;
/// The settings file was changed from outside the bar: read it again.
pub const WM_READ: u32 = WM_APP + 11;
/// The time a paused song keeps its pill may be over: look again.
const WM_RESTED: u32 = WM_APP + 97;
/// For a test: as if the graphics card had been taken away.
const WM_REVIVE: u32 = WM_APP + 154;
/// Something came to the front: look whether it fills the screen.
const WM_FULL: u32 = WM_APP + 98;
const WM_DESK: u32 = WM_APP + 96;
/// The open programs are known anew. And whether they are being asked for: 0 no, 1 yes, 2 once more.
const WM_TASKS: u32 = WM_APP + 151;
static ASKS: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
const WM_WEATHER: u32 = WM_APP + 12;
const WM_RATE: u32 = WM_APP + 13;
const WM_NOTE: u32 = WM_APP + 14;
/// Lets the icons by the clock of Windows out for a moment, as the bar's menu does. For the tests.
pub const WM_TRAY: u32 = WM_APP + 15;
const WM_DROPFILES: u32 = 0x0233;
/// Marks the keys this program presses itself.

/// The height of the bar and of an island on it, in units that Windows scales with the screen.
const BAR: f32 = 42.;
const ISLAND: f32 = 32.;
const EDGE: f32 = 8.;
const GAP: f32 = crate::rules::GAP;
const SLOT: f32 = 36.;

/// How wide the number of a virtual desktop is.
const CELL: f32 = 26.;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Act {
    Start,
    Task(usize),
    Pill,
    /// The moving bars or the play sign at the pill's end: plays and pauses.
    Play,
    /// The small card by the clock.
    Card,
    Meters,
    Widget(usize),
    /// One of the virtual desktops of Windows.
    Desktop(usize),
    Status,
    Clock,
    /// The icons by the clock of Windows.
    Tray,
}

enum Sound {
    Turn(i32),
    Mute,
}

struct Bar {
    hwnd: HWND,
    /// Which picture of the desktop the glass was last drawn from.
    wall_seen: u64,
    /// For an OLED screen: how far everything is moved, and how bright it is drawn.
    care: ((f32, f32), f32),
    canvas: Canvas,
    look: Look,
    settings: Settings,
    tasks: Vec<Task>,
    pictures: HashMap<String, Picture>,
    icons: HashMap<String, Option<ID2D1Bitmap>>,
    front: isize,
    /// The language the keyboard writes, as last shown, and when the shared style was last written.
    keyboard: u16,
    kit_written: u64,
    /// The virtual desktop in use, and how many there are.
    desktops: (usize, usize),
    now: Now,
    /// The last readings of the processor and of the answer time, oldest first, for the small graphs.
    cpu_past: Vec<f32>,
    ping_past: Vec<f32>,
    song: Option<Song>,
    cover: Picture,
    /// Counts the covers, so that the notch knows a new one.
    cover_turn: u64,
    cover_bitmap: Option<ID2D1Bitmap>,
    zones: Vec<(Rect, Act)>,
    /// A piece of the bar that is held down: which one, where the press began, and how far into the piece that was.
    grab: Option<(&'static str, f32, f32)>,
    /// It has been pulled away from there, and follows the mouse, now at this place.
    carrying: bool,
    carry_at: f32,
    /// Every piece that stands on the bar with its place, as last drawn, and whether that is the left side.
    spots: Vec<(Rect, &'static str, bool)>,
    /// The order was changed by hand: at the next drawing every piece glides from where it stood.
    reflow: bool,
    /// Widgets on their way to a new place: how far off each still stands, and when that was last stepped.
    slide: HashMap<&'static str, f32>,
    slide_at: u64,
    hot: Option<Act>,
    /// The small card by the clock (a timer, a notification, a login code) is out, and since when that is so.
    card: bool,
    card_woke: u64,
    /// How wide the card is right now (it follows its aim), when that was last moved on, what it shows and since
    /// when, and when its code was copied (0: not yet).
    card_wide: f32,
    card_at: u64,
    card_what: String,
    card_shown: u64,
    card_copied: u64,
    keys: Sender<Key>,
    sound: Sender<Sound>,
    shell_message: u32,
    registered: bool,
    full_screen: bool,
    /// What Windows itself said about something filling the screen.
    told_full: bool,
    /// The bar goes softly before a film and comes softly after it: since when, and which way.
    fade_from: u64,
    fade_out: bool,
    /// When a press outside last closed the panel.
    shut_at: u64,
    /// A song name too long for the pill travels: seen at the last drawing, and whether the timer runs at its pace.
    runs: bool,
    fast: bool,
    update: String,
    leaving: bool,
    beat: u32,
    panel: Win,
    panel_open: bool,
    /// The pill on the bar, and since when the mouse has rested on it.
    pill: Rect,
    rested: u64,
    /// The cover the panel was given last.
    panel_cover: bool,
    weather: Weather,
    towns: Sender<String>,
    rate: Rate,
    pairs: Sender<String>,
    /// The panel was opened by a press and stays until the mouse has been on it and left, or a second press.
    held: bool,
    /// The PC is kept from sleeping. Never saved, so a new start lets it sleep again.
    awake: bool,
    /// When it may sleep again, in `ticks`; 0 it is not told to.
    awake_until: u64,
    /// What the menu was opened on.
    menu_for: Option<Act>,
    /// How many things there are to do, and how many files lie on the shelf.
    lists: (usize, usize),
    peek: Win,
    /// The program whose windows are shown above the bar, by its place among the programs.
    peeked: Option<usize>,
    peek_rested: u64,
    /// When the mouse came onto what is `hot`, and what it left then, for the small movements.
    warm: u64,
    cold: Option<Act>,
    /// The colour last taken from the picture on the desktop.
    /// Today, and the minutes of it in which the mouse or the keyboard was used.
    screen: (String, u32),
    /// The bar has stepped aside while the taskbar of Windows is out for its icons.
    aside: bool,
    /// The notification the pill shows, until when (`ticks`), and whether its code was copied.
    note: Option<(crate::notes::Note, u64, bool)>,
    /// Something is going on that the pill shows (a song, a timer, a notification), and since when that is so.
    busy: bool,
    woke: u64,
    /// The song in the pill: since when it is whole, how small it is now (0 whole, 1 small), and when that was drawn.
    whole_since: u64,
    /// How far the pill was out when it last began to come or go.
    out_from: f32,
    /// What the pill was like while it was there, so that it leaves as it was: its width, how small, and its song.
    pill_was: (f32, f32, Option<Song>),
    /// When the song was paused; 0 while it plays or there is none.
    paused_at: u64,
    small: f32,
    small_at: u64,
    /// The colour of the cover, and the one the pill wears now on its way there.
    tint: Option<Color>,
    tint_now: Color,
    /// What gives the sign of the program the song comes from, and the site it plays on when that is a browser.
    source: String,
    site: String,
    /// Under which name the site's own sign is kept among the pictures. Empty: no site is known.
    site_sign: String,
}

thread_local! {
    static THE: RefCell<Option<Bar>> = const { RefCell::new(None) };
}

/// What the bar knows right now, for the menu to show in its tiles.
#[derive(Clone, Default)]
pub struct Glance {
    pub now: Now,
    pub weather: Weather,
    pub town: String,
    pub song: Option<Song>,
    /// Seconds left on the timer.
    pub timer: Option<u64>,
    pub seconds: bool,
}

/// None while the bar is busy with a message of its own.
pub fn glance() -> Option<Glance> {
    with(|b| Glance { now: b.now, weather: b.weather.clone(), town: b.settings.town.clone(), song: b.song.clone(), timer: crate::timer::end().map(|end| end.saturating_sub(ticks()).div_ceil(1000)), seconds: b.settings.seconds })
}

impl Bar {
    /// The song has its pill: while it plays, and for a while after it was paused, and always under the mouse or
    /// with its panel open.
    fn song_shown(&self) -> bool {
        if self.song.is_none() {
            return false;
        }
        let rest = self.settings.pill_rest;
        if self.paused_at == 0 || rest < 0 || self.panel_open || matches!(self.hot, Some(Act::Pill | Act::Play)) {
            return true;
        }
        ticks() - self.paused_at < rest as u64 * 1000
    }
}

/// The programs that run, as the bar knows them.
pub fn tasks() -> Vec<Task> {
    with(|b| b.tasks.clone()).unwrap_or_default()
}

/// Previews of windows go away: something else takes the stage.
/// Leaving has begun: should anything on the way out hang, the run still ends a few seconds later.
fn last_resort() {
    static ONCE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if ONCE.swap(true, std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_millis(4000));
        unsafe { _ = TerminateProcess(GetCurrentProcess(), 0) }
    });
}

/// Looks right now whether something fills the screen.
pub fn look_full() {
    unsafe {
        if let Ok(window) = FindWindowW(CLASS, None) {
            _ = PostMessageW(Some(window), WM_FULL, WPARAM(0), LPARAM(0));
        }
    }
}

/// Files hang over the bar, or over the strip with the notch on it: only the notch itself takes them there.
fn over_shelf(at: POINT) -> crate::drops::Onto {
    let on = with(|b| !b.settings.notched() || {
        let mut p = at;
        unsafe { _ = ClientToScreen(b.hwnd, &mut p) };
        crate::notch::home().is_some_and(|r| p.x >= r.left - 40 && p.x < r.right + 40)
    });
    if on == Some(true) { crate::drops::Onto::Said(crate::words::said("Put on the shelf").into(), String::new()) } else { crate::drops::Onto::Nothing }
}

/// Files let go there are put on the shelf, and it opens: only where they are is noted, nothing is moved.
fn shelve(paths: Vec<String>) {
    paths.iter().for_each(|p| lists::add(lists::SHELF, p));
    crate::notch::close();
    with(|b| {
        b.wants();
        b.panel_show();
        b.held = true;
        b.redraw();
    });
}

/// The menu of Dockt at the mouse, for a press on the desktop where it is Dockt's own. Asked from another thread.
pub fn desk_menu() {
    unsafe {
        if let Ok(bar) = FindWindowW(CLASS, None) {
            _ = PostMessageW(Some(bar), WM_DESK, WPARAM(0), LPARAM(0));
        }
    }
}

/// The menu of Dockt, for the notch.
pub fn notch_menu() {
    // Never both: the board closes for the menu.
    crate::notch::close();
    with(|b| {
        b.menu_for = None;
        crate::menu::show(b.hwnd, WM_MENU, b.general(true), false);
    });
}

/// `RESTART` or `QUIT`, from the dock's menu and the settings.
pub fn ask(what: usize) {
    unsafe {
        if let Ok(window) = FindWindowW(CLASS, None) {
            _ = PostMessageW(Some(window), WM_MENU, WPARAM(what), LPARAM(0));
        }
    }
}

pub fn calm() {
    with(|b| b.peek_hide());
}

/// What the notch shows of what the bar knows.
pub fn given() -> Option<crate::notch::Given> {
    with(|b| {
        if b.note.as_ref().is_some_and(|n| ticks() >= n.1) {
            b.note = None;
        }
        crate::notch::Given {
            song: b.song.clone(),
            shown: b.song_shown() && !b.settings.hides("song"),
            cover: if b.cover.pixels.is_empty() { 0 } else { b.cover_turn },
            timer: crate::timer::end(),
            rang: crate::timer::rang(),
            code: b.note.as_ref().map_or(String::new(), |n| n.0.code.clone()),
            now: b.now,
            weather: b.weather.clone(),
            town: b.settings.town.clone(),
            screen: b.screen.1,
            awake: b.awake,
            seconds: b.settings.seconds,
        }
    })
}

/// Keeps the PC awake, or lets it sleep again.
pub fn awake(on: bool) {
    with(|b| {
        b.keep_awake(on);
        b.redraw();
    });
}

/// Looks for a new version now, as the line in the menu does.
pub fn check() {
    with(|b| b.choose(216, None));
}

/// The same for so many minutes.
pub fn awake_for(minutes: u64) {
    with(|b| {
        b.keep_awake(true);
        b.awake_until = ticks() + minutes * 60_000;
        b.redraw();
    });
}

/// Until when the PC is kept awake: `None` it is not, 0 until somebody ends it.
pub fn awake_till() -> Option<u64> {
    with(|b| b.awake.then_some(b.awake_until)).flatten()
}

/// The timer: with the length it is set to (0), with one of the kept ones (from 1 on), or none.
pub fn timer(which: Option<usize>) {
    with(|b| {
        match which { Some(0) => crate::timer::start(crate::timer::whole()), Some(n) => _ = crate::timer::quick().get(n - 1).map(|q| crate::timer::start(*q)), None => crate::timer::stop() }
        b.redraw();
    });
}

/// The next thing the day brings, in one line: a prayer, the sun, else the date by the other calendar.
pub fn next_today() -> String {
    with(|b| {
        let clock = local_clock();
        let w = &b.weather;
        if b.settings.uses("prayer")
            && let Some((name, time)) = w.prayers.iter().find(|p| p.1 > clock)
        {
            return format!("{}  {}", crate::words::said(name), hour_said(time));
        }
        for (name, time) in [("Sunrise", &w.sunrise), ("Sunset", &w.sunset)] {
            if !time.is_empty() && *time > clock {
                return format!("{}  {}", crate::words::said(name), hour_said(time));
            }
        }
        hijri()
    })
    .unwrap_or_default()
}

/// What stands where the weather will be: the town, when one is chosen and its weather is not here (yet).
pub fn sky_waits() -> String {
    with(|b| b.settings.town.clone()).filter(|t| !t.is_empty()).unwrap_or_else(|| "Choose a city".into())
}

/// Reads the weather again when what is known is older than this many seconds, at most once a minute.
pub fn weather_again(older: u64) {
    static ASKED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let now = weather::unix();
    with(|b| {
        if !b.settings.town.is_empty() && now.saturating_sub(b.weather.at) > older && now.saturating_sub(ASKED.swap(now, std::sync::atomic::Ordering::Relaxed)) > 60 {
            _ = b.towns.send(b.settings.town.clone());
        }
    });
}

/// "17:05" as the clock writes it.
pub fn hour_said(at: &str) -> String {
    at.split_once(':').and_then(|(h, m)| Some(time_said(h.parse::<u32>().ok()? * 60 + m.parse::<u32>().ok()?))).unwrap_or_default()
}

/// An hour without its minutes, as the clock writes it: "5 PM", or "17".
pub fn whole_hour(hour: u32) -> String {
    let said = time_said(hour * 60).replacen(":00", "", 1);
    said.strip_prefix('0').filter(|s| s.starts_with(|c: char| c.is_ascii_digit())).map(String::from).unwrap_or(said)
}

/// When the weather was read, as the clock writes it.
pub fn weather_read(w: &Weather) -> String {
    let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    let minutes = now.wHour as i64 * 60 + now.wMinute as i64 - (weather::unix().saturating_sub(w.at) / 60) as i64;
    time_said(minutes.rem_euclid(1440) as u32)
}

/// A time of day in minutes, as the clock writes it.
pub fn time_said(minutes: u32) -> String {
    let at = windows::Win32::Foundation::SYSTEMTIME { wYear: 2026, wMonth: 1, wDay: 1, wHour: (minutes / 60) as u16, wMinute: (minutes % 60) as u16, ..Default::default() };
    let mut time = [0u16; 64];
    unsafe { GetTimeFormatEx(crate::words::locale(), TIME_NOSECONDS, Some(&at), None, Some(&mut time)) };
    text(&time)
}

/// What was written down for this very minute is told as a notification.
fn told_now() {
    let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    let minute = now.wHour as u32 * 60 + now.wMinute as u32;
    let day = format!("{}-{:02}-{:02}", now.wYear, now.wMonth, now.wDay);
    static LAST: std::sync::Mutex<Option<(String, u32)>> = std::sync::Mutex::new(None);
    let before = LAST.lock().unwrap().replace((day.clone(), minute));
    // The first look only notes the time; after that every minute gone by is looked at once, also after a sleep.
    // Another day than at the last look: its first minute counts too.
    let from = match before {
        Some((d, m)) if d == day && m < minute => m as i64,
        Some((d, _)) if d < day => -1,
        _ => return,
    };
    for (_, line) in crate::lists::on_day(&day) {
        if let Some((at, words)) = crate::lists::time_of(&line).filter(|t| t.0 as i64 > from && t.0 <= minute) {
            let title = if words.is_empty() { crate::words::said("Calendar").into_owned() } else { words.to_string() };
            crate::toast::show(crate::notes::ours(title, time_said(at)));
            crate::system::ring(Settings::load().ring);
        }
    }
}

/// The alarms of this minute ring, are told as a notification, and open what they were given to open.
fn alarms() {
    for alarm in crate::alarms::due() {
        let title = if alarm.words.is_empty() { crate::words::said("Alarm").into_owned() } else { alarm.words.clone() };
        // Do Not Disturb does not hold it back: Windows lets alarms through too.
        crate::toast::made(crate::notes::ours(title, time_said(alarm.at)));
        // An alarm is there to be heard, also when timers are silent.
        crate::system::ring(Settings::load().ring.min(2));
        if !alarm.opens.is_empty() {
            crate::tasks::start(&alarm.opens);
        }
    }
}

/// What is written down next for today, its time and its words; without one, the day itself.
pub fn ahead() -> (String, String) {
    let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    let minute = now.wHour as u32 * 60 + now.wMinute as u32;
    let day = format!("{}-{:02}-{:02}", now.wYear, now.wMonth, now.wDay);
    for (_, line) in crate::lists::on_day(&day) {
        if let Some((at, words)) = crate::lists::time_of(&line).filter(|t| t.0 >= minute) {
            return (time_said(at), if words.is_empty() { crate::words::said("Calendar").into_owned() } else { words.to_string() });
        }
    }
    (date_in(crate::words::locale(), w!("d MMM")), date_in(crate::words::locale(), w!("dddd")))
}

pub fn long_date() -> String {
    date_in(crate::words::locale(), w!("dddd d MMMM"))
}

/// Another number with every cover that comes; 0: the song has none.
pub fn cover_now() -> u64 {
    with(|b| if b.cover.pixels.is_empty() { 0 } else { b.cover_turn }).unwrap_or(0)
}

/// The cover of the song that plays, when there is one.
pub fn cover() -> Option<Picture> {
    with(|b| (!b.cover.pixels.is_empty()).then(|| b.cover.clone())).flatten()
}

/// The program the song comes from, ready to be opened.
pub fn player() -> Option<String> {
    with(|b| b.song.as_ref().map(|_| b.source.clone())).flatten().filter(|s| !s.is_empty())
}

/// What these widgets say now: a sign or a short name, the words, and which one it is.
pub fn said(names: &[String]) -> Vec<(u16, String, String, &'static str)> {
    with(|b| b.widgets_of(names, false)).unwrap_or_default()
}

/// The window that shows a program's windows as small live pictures. The dock uses it too.
pub fn peek_window() -> Option<Win> {
    with(|b| b.peek)
}

/// The time and the date as the bar writes them.
pub fn clock_now(seconds: bool) -> (String, String) {
    clock(seconds)
}

pub fn media_key(key: Key) {
    with(|b| _ = b.keys.send(key));
}

/// The sound was changed from a panel: the bar shows it at once, not at its next look.
/// The programs are looked through at once: one was pinned, taken off or got another icon.
pub fn apps_anew() {
    unsafe {
        if let Ok(bar) = FindWindowW(CLASS, None) {
            SetTimer(Some(bar), LOOK_AGAIN, 10, None);
        }
    }
}

pub fn look_again() {
    with(|b| {
        if let Some((volume, muted)) = crate::system::volume() {
            (b.now.volume, b.now.muted) = (Some(volume), muted);
            b.redraw();
        }
    });
}

pub fn play_pause() {
    with(|b| _ = b.keys.send(Key::PlayPause));
}

fn with<R>(f: impl FnOnce(&mut Bar) -> R) -> Option<R> {
    THE.with(|b| b.try_borrow_mut().ok().and_then(|mut b| b.as_mut().map(f)))
}


fn speed(bytes: u64) -> String {
    match bytes {
        b if b >= 1 << 20 => format!("{:.1} MB/s", b as f64 / (1u64 << 20) as f64),
        b => format!("{} KB/s", b >> 10),
    }
}

/// The clock of one of the towns of `WORLD`, now. Windows' list of zones is long: each is looked for once.
pub fn world_at(town: &str) -> Option<SYSTEMTIME> {
    use windows::Win32::System::SystemInformation::GetSystemTime;
    use windows::Win32::System::Time::*;
    thread_local! {
        static ZONES: RefCell<HashMap<&'static str, DYNAMIC_TIME_ZONE_INFORMATION>> = RefCell::new(HashMap::new());
    }
    let zone = WORLD.iter().find(|w| w.0 == town)?.1;
    let known = ZONES.with(|z| z.borrow().get(zone).copied());
    unsafe {
        let found = known.or_else(|| {
            for i in 0..400 {
                let mut one = DYNAMIC_TIME_ZONE_INFORMATION::default();
                if EnumDynamicTimeZoneInformation(i, &mut one) != 0 {
                    break;
                }
                if text(&one.TimeZoneKeyName) == zone {
                    ZONES.with(|z| z.borrow_mut().insert(zone, one));
                    return Some(one);
                }
            }
            None
        })?;
        let utc = GetSystemTime();
        let mut local = Default::default();
        SystemTimeToTzSpecificLocalTimeEx(Some(&found), &utc, &mut local).ok()?;
        Some(local)
    }
}

/// What time it is in one of the towns of `WORLD`.
fn world_time(town: &str) -> Option<String> {
    let at = world_at(town)?;
    Some(time_said(at.wHour as u32 * 60 + at.wMinute as u32))
}

/// The day of the year from 1, the days the year has, and the number of the week as most of the world counts it.
fn year_day() -> (u32, u32, u32) {
    let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    let leap = |y: u32| y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let year = now.wYear as u32;
    let months = [31, if leap(year) { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let day = months[..(now.wMonth as usize - 1).min(11)].iter().sum::<u32>() + now.wDay as u32;
    let days = if leap(year) { 366 } else { 365 };
    // Monday is 1 and Sunday 7. The week with the year's first Thursday is week 1.
    let weekday = if now.wDayOfWeek == 0 { 7 } else { now.wDayOfWeek as u32 };
    let weeks = |y: u32| {
        let p = |y: u32| (y + y / 4 - y / 100 + y / 400) % 7;
        if p(y) == 4 || p(y - 1) == 3 { 53 } else { 52 }
    };
    let week = match (day + 10 - weekday) / 7 {
        0 => weeks(year - 1),
        53 if weeks(year) == 52 => 1,
        w => w,
    };
    (day, days, week)
}

/// The time on this PC as "17:05", which sorts like the times that come from the weather.
fn local_clock() -> String {
    let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!("{:02}:{:02}", now.wHour, now.wMinute)
}

/// How far the moon is on its round at this second of the world's clock: 0 new, a half full, 1 new again. It is the angle
/// between moon and sun with the largest of the moon's swings (after Meeus, Astronomical Algorithms, 48): on a round that is
/// the same every month the lit part was wrong by up to a tenth.
pub fn moon_at(seconds: f64) -> f64 {
    let d = (seconds - 946_728_000.) / 86400.;
    let turn = |at: f64, by: f64| (at + by * d).to_radians();
    let (away, sun, moon) = (turn(297.8501921, 12.19074912), turn(357.5291092, 0.98560028), turn(134.9633964, 13.06499295));
    let swings = 6.289 * moon.sin() - 2.1 * sun.sin() + 1.274 * (2. * away - moon).sin() + 0.658 * (2. * away).sin() + 0.214 * (2. * moon).sin() + 0.11 * away.sin();
    ((away.to_degrees() + swings) / 360.).rem_euclid(1.)
}

fn world_now() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0., |d| d.as_secs_f64())
}

pub fn moon_round() -> f64 {
    moon_at(world_now())
}

const ROUND: f64 = 29.530588 * 86400.;

/// The second at which it next comes to this part of its round.
fn moon_when(from: f64, aim: f64) -> f64 {
    let mut at = from + (aim - moon_at(from)).rem_euclid(1.) * ROUND;
    for _ in 0..6 {
        at += ((aim - moon_at(at) + 0.5).rem_euclid(1.) - 0.5) * ROUND;
    }
    if at < from { moon_when(from + 5. * 86400., aim) } else { at }
}

/// In how many days, by the calendar, it next comes to this part of its round.
pub fn moon_in(aim: f64) -> i64 {
    let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    let today = now.wHour as f64 * 3600. + now.wMinute as f64 * 60. + now.wSecond as f64;
    let from = world_now();
    ((moon_when(from, aim) - from + today) / 86400.).floor() as i64
}

/// The near side of the moon as the earth sees it, north up: 256 by 256 shades of grey, made from NASA's map of the
/// whole moon (CGI Moon Kit of NASA's Scientific Visualization Studio, public domain).
static MOON: &[u8] = include_bytes!("moon.gray");

/// The moon as it stands in the sky of the north of the world: the real face, lit from the right while it grows and

/// The sun or a meteor for the list of what the sky brings, drawn here: a disc that darkens towards its rim with a
/// glow round it, or a bright head with a tail that thins and fades. `kind` 0 the sun, 1 a meteor.
pub fn sky_picture(side: usize, kind: u32) -> Picture {
    let mut pixels = vec![0u8; side * side * 4];
    let half = side as f32 / 2.;
    let mut put = |x: usize, y: usize, colour: [f32; 3], alpha: f32| {
        let (at, alpha) = ((y * side + x) * 4, alpha.clamp(0., 1.));
        pixels[at] = (colour[2] * alpha) as u8;
        pixels[at + 1] = (colour[1] * alpha) as u8;
        pixels[at + 2] = (colour[0] * alpha) as u8;
        pixels[at + 3] = (alpha * 255.) as u8;
    };
    let mix = |a: [f32; 3], b: [f32; 3], t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
    for y in 0..side {
        for x in 0..side {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            if kind == 0 {
                let disc = half * 0.66;
                let d = ((px - half).powi(2) + (py - half).powi(2)).sqrt() / disc;
                if d <= 1. {
                    // Brightest in the middle, deeper orange towards the rim, with a soft last pixel.
                    let towards = (1. - d * d).max(0.).sqrt();
                    let colour = mix([255., 138., 30.], [255., 247., 214.], towards.powf(0.55));
                    put(x, y, colour, ((1. - d) * disc).min(1.).max(0.6));
                } else {
                    put(x, y, [255., 176., 64.], 0.55 * (-(d - 1.) * 6.5).exp());
                }
            } else {
                // The head low on the left, the tail rising to the right.
                let (hx, hy, tx, ty) = (side as f32 * 0.24, side as f32 * 0.76, side as f32 * 0.94, side as f32 * 0.1);
                let (ax, ay) = (tx - hx, ty - hy);
                let long = (ax * ax + ay * ay).sqrt();
                let along = ((px - hx) * ax + (py - hy) * ay) / (long * long);
                let off = ((px - hx) * ay - (py - hy) * ax).abs() / long;
                let head = (-(((px - hx).powi(2) + (py - hy).powi(2)) / (side as f32 * 0.085).powi(2))).exp();
                let tail = if (0. ..=1.).contains(&along) {
                    // It grows out of the head, so that no edge shows where it begins.
                    let wide = side as f32 * 0.06 * (1. - along) + 0.45;
                    (-(off / wide).powi(2)).exp() * (1. - along).powf(1.3) * (along / 0.12).min(1.)
                } else {
                    0.
                };
                let much = (head * 1.2 + tail).min(1.);
                put(x, y, mix([120., 200., 255.], [255., 252., 240.], (head * 1.5 + tail * tail).min(1.)), much);
            }
        }
    }
    Picture { key: format!("sky {kind} {side}"), width: side as i32, height: side as i32, pixels }
}

/// from the left while it wanes, the edge of the shadow soft, craters standing out along it, the dark side faint.
pub fn moon_picture(side: usize, round: f64) -> Picture {
    let angle = round * std::f64::consts::TAU;
    // Where the sun stands, seen from the moon's face: behind it when new, in front when full.
    let (sun_x, sun_z) = (angle.sin() as f32, -angle.cos() as f32);
    let face = |x: f32, y: f32| -> f32 {
        let (u, v) = (((x + 1.) * 127.5).clamp(0., 254.99), ((1. - y) * 127.5).clamp(0., 254.99));
        let (iu, iv, fu, fv) = (u as usize, v as usize, u.fract(), v.fract());
        let at = |a: usize, b: usize| MOON[b * 256 + a] as f32 / 255.;
        (at(iu, iv) * (1. - fu) + at(iu + 1, iv) * fu) * (1. - fv) + (at(iu, iv + 1) * (1. - fu) + at(iu + 1, iv + 1) * fu) * fv
    };
    let fine = if side < 96 { 3 } else { 2 };
    let mut pixels = vec![0u8; side * side * 4];
    for py in 0..side {
        for px in 0..side {
            let (mut light, mut cover) = (0f32, 0f32);
            for sy in 0..fine {
                for sx in 0..fine {
                    let x = (px as f32 + (sx as f32 + 0.5) / fine as f32) / side as f32 * 2. - 1.;
                    let y = 1. - (py as f32 + (sy as f32 + 0.5) / fine as f32) / side as f32 * 2.;
                    let far = x * x + y * y;
                    if far > 1. { continue }
                    let z = (1. - far).sqrt();
                    let ground = face(x, y);
                    // The ground's own rise and fall, read from how its brightness changes towards the sun.
                    let rise = (face(x + 0.012, y) - face(x - 0.012, y)) * sun_x.signum() * 1.6;
                    let plain = x * sun_x + z * sun_z;
                    // The rise only counts near the edge of the shadow, and never lights what the sun cannot reach.
                    let towards = plain + rise * (1. - plain.abs()).max(0.) * 0.5 * ((plain + 0.03) / 0.08).clamp(0., 1.);
                    // Dust scatters light back the way it came: a full moon is as bright at its rim as in its middle.
                    let lit = if towards > 0. { (2. * towards / (towards + z + 0.02)).min(1.) } else { 0. };
                    // The eye takes the lit side for lit up to the edge of the shadow, as the number beside it says.
                    let lit = lit.powf(0.42);
                    // A faint edge all round, as the dark moon shows against the sky, so that a new moon is seen at all.
                    let edge = 0.2 * (1. - (z / 0.35).min(1.));
                    light += (ground.powf(0.9) * 1.22).min(1.) * (0.10 + 0.90 * lit) + edge;
                    cover += 1.;
                }
            }
            if cover == 0. { continue }
            let (shade, alpha) = (light / cover, cover / (fine * fine) as f32);
            let at = (py * side + px) * 4;
            pixels[at] = (shade * 0.93 * alpha * 255.) as u8;
            pixels[at + 1] = (shade * 0.98 * alpha * 255.) as u8;
            pixels[at + 2] = (shade * alpha * 255.) as u8;
            pixels[at + 3] = (alpha * 255.) as u8;
        }
    }
    Picture { key: String::new(), width: side as i32, height: side as i32, pixels }
}

/// The moon as a small disc with its lit part, as seen from the north of the world: it grows from the right.
pub fn draw_moon(c: &Canvas, at: Dot, radius: f32, round: f64, _look: &Look) {
    c.moon(at, radius, round);
}

/// What the moon is called tonight and how much of it is lit, in parts of a hundred.
pub fn moon() -> (&'static str, u32) {
    moon_named(moon_round())
}

fn moon_named(round: f64) -> (&'static str, u32) {
    let lit = ((1. - (round * std::f64::consts::TAU).cos()) / 2. * 100.).round() as u32;
    // The four turns have their name only within half a day of the moment itself, or the name and the figure disagree.
    let near = (round * 4. + 0.5).rem_euclid(1.) - 0.5;
    let name = if near.abs() < 0.5 / 29.530588 * 4. {
        ["New moon", "First quarter", "Full moon", "Last quarter"][(round * 4.).round() as usize % 4]
    } else {
        ["Waxing crescent", "Waxing gibbous", "Waning gibbous", "Waning crescent"][(round * 4.) as usize % 4]
    };
    (name, lit)
}

#[test]
fn the_moon_is_where_it_should_be() {
    let near = |seconds: f64, aim: f64| assert!(((moon_at(seconds) - aim + 0.5).rem_euclid(1.) - 0.5).abs() < 0.004, "{}", moon_at(seconds));
    near(947_182_440., 0.); // new, 6 January 2000, 18:14
    near(1_798_075_680., 0.5); // full, 24 December 2026, 01:28
    near(1_798_657_140., 0.75); // last quarter, 30 December 2026, 18:59
    assert_eq!(moon_named(moon_at(1_798_586_160.)).0, "Waning gibbous"); // the evening before
    assert!((moon_when(1_798_586_160., 0.75) - 1_798_657_140.).abs() < 7200.);
    assert_eq!(moon_named(0.7501), ("Last quarter", 50));
    assert_eq!(moon_named(0.9999).0, "New moon");
}

/// Today's date as it names the file line, and the minutes at the screen noted for it so far.
fn screen_read() -> (String, u32) {
    let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    let today = format!("{}-{:02}-{:02}", now.wYear, now.wMonth, now.wDay);
    let noted = std::fs::read_to_string(join(&folder(), "screen.txt")).unwrap_or_default();
    let minutes = noted.split_once(' ').filter(|n| n.0 == today).and_then(|n| n.1.trim().parse().ok()).unwrap_or(0);
    (today, minutes)
}

thread_local!(static HEARD: std::cell::RefCell<HashMap<(isize, u32, usize), u32>> = Default::default());
/// For the tests: how often each message came, so that one that comes without end is found.
fn heard(m: &MSG) {
    if std::env::var_os("DOCKT_FOLDER").is_some() {
        HEARD.with(|h| *h.borrow_mut().entry((m.hwnd.0 as isize, m.message, if m.message == WM_TIMER { m.wParam.0 } else { 0 })).or_default() += 1);
    }
}

thread_local!(static TOOK: std::cell::RefCell<HashMap<(String, u32, usize), (u32, u64)>> = Default::default());
/// For the tests: what kept this thread longer than a movement can wait.
fn took(m: &MSG, long: u64) {
    crate::pace::step(long, || {
        let class = if unsafe { IsWindow(Some(m.hwnd)) }.as_bool() { tasks::class_of(m.hwnd) } else { String::new() };
        format!("message {} {:x}:{:x}", if class.starts_with("Dockt") { &class } else { "other" }, m.message, if m.message == WM_TIMER { m.wParam.0 } else { 0 })
    });
    if long > 250_000 {
        let class = if unsafe { IsWindow(Some(m.hwnd)) }.as_bool() { tasks::class_of(m.hwnd) } else { String::new() };
        crate::switch::note(format!("held for {} ms until {} by {class} {:x}:{:x}", long / 1000, ticks(), m.message, m.wParam.0 & 0xFFFF));
    }
    if long > 5_000 && std::env::var_os("DOCKT_FOLDER").is_some() {
        let class = if unsafe { IsWindow(Some(m.hwnd)) }.as_bool() { tasks::class_of(m.hwnd) } else { String::new() };
        TOOK.with(|h| {
            let mut h = h.borrow_mut();
            let t = h.entry((class, m.message, m.wParam.0 & 0xFFFF)).or_default();
            *t = (t.0 + 1, t.1.max(long));
        });
    }
}

/// The settings have been written elsewhere: they are read again in a moment.
pub fn reread() {
    unsafe {
        if let Ok(bar) = FindWindowW(CLASS, None) {
            _ = PostMessageW(Some(bar), WM_READ, WPARAM(0), LPARAM(0));
        }
    }
}

/// Today as the Hijri calendar writes it, in Arabic.
pub fn hijri() -> String {
    hijri_of(None)
}

/// The same for any day.
pub fn hijri_of(day: Option<&SYSTEMTIME>) -> String {
    let date_in = |shape: PCWSTR| {
        let mut date = [0u16; 96];
        unsafe { GetDateFormatEx(w!("ar-SA"), ENUM_DATE_FORMATS_FLAGS(0), day.map(|d| d as *const _), shape, Some(&mut date), None) };
        text(&date)
    };
    if !crate::words::arabic() {
        // In English the months carry their usual Latin names.
        const MONTHS: [&str; 12] = ["Muharram", "Safar", "Rabi I", "Rabi II", "Jumada I", "Jumada II", "Rajab", "Shaban", "Ramadan", "Shawwal", "Dhu al-Qadah", "Dhu al-Hijjah"];
        let plain: String = date_in(w!("d M yyyy")).chars().map(|c| if ('\u{660}'..='\u{669}').contains(&c) { char::from(b'0' + (c as u32 - 0x660) as u8) } else { c }).collect();
        // Windows may set marks of direction between the figures: only the figures are read.
        let parts: Vec<u32> = plain.split(|c: char| !c.is_ascii_digit()).filter(|p| !p.is_empty()).filter_map(|p| p.parse().ok()).collect();
        if let [day, month @ 1..=12, year] = parts[..] {
            return format!("{day} {} {year}", MONTHS[month as usize - 1]);
        }
    }
    // The mark before the year keeps the two numbers from standing together on one side of the month's name.
    format!("{} {} \u{200E}{}", date_in(w!("d")), date_in(w!("MMMM")), date_in(w!("yyyy")))
}

/// Whether today lies in Ramadan by Saudi Arabia's own calendar.
pub fn ramadan() -> bool {
    let month: String = date_in(w!("ar-SA"), w!("M")).chars().filter_map(|c| if ('\u{660}'..='\u{669}').contains(&c) { Some(char::from(b'0' + (c as u32 - 0x660) as u8)) } else if c.is_ascii_digit() { Some(c) } else { None }).collect();
    month == "9"
}

fn date_in(locale: PCWSTR, shape: PCWSTR) -> String {
    date_of(None, locale, shape)
}

/// A day with its name and its month: "Thursday 31 December".
pub fn day_long(when: &windows::Win32::Foundation::SYSTEMTIME) -> String {
    date_of(Some(when), crate::words::locale(), w!("dddd d MMMM"))
}

fn date_of(when: Option<&windows::Win32::Foundation::SYSTEMTIME>, locale: PCWSTR, shape: PCWSTR) -> String {
    let mut date = [0u16; 96];
    unsafe { GetDateFormatEx(locale, ENUM_DATE_FORMATS_FLAGS(0), when.map(|w| w as *const _), shape, Some(&mut date), None) };
    crate::words::dated(text(&date))
}

fn clock(seconds: bool) -> (String, String) {
    let (mut time, mut date) = ([0u16; 64], [0u16; 64]);
    // Test pictures may show a time of their own: "21:41".
    let set = std::env::var("DOCKT_CLOCK").ok().filter(|_| crate::base::demo()).and_then(|c| { let p: Vec<u16> = c.split(':').filter_map(|n| n.parse().ok()).collect(); (p.len() > 1).then(|| (p[0], p[1], p.get(2).copied().unwrap_or(0))) });
    let at = set.map(|(h, m, s)| windows::Win32::Foundation::SYSTEMTIME { wYear: 2026, wMonth: 1, wDay: 1, wHour: h, wMinute: m, wSecond: s, ..Default::default() });
    unsafe {
        GetTimeFormatEx(crate::words::locale(), if seconds { TIME_FORMAT_FLAGS(0) } else { TIME_NOSECONDS }, at.as_ref().map(|a| a as *const _), None, Some(&mut time));
        GetDateFormatEx(crate::words::locale(), ENUM_DATE_FORMATS_FLAGS(0), None, w!("ddd d MMM"), Some(&mut date), None);
    }
    (text(&time), crate::words::dated(text(&date)))
}

impl Bar {
    fn redraw(&self) {
        if self.settings.notched() {
            crate::notch::changed(false);
        }
        unsafe { _ = InvalidateRect(Some(self.hwnd), None, false) }
    }

    /// Takes the strip along the edge from Windows, so that no window lies under the bar.
    fn place(&mut self) {
        unsafe {
            let scale = GetDpiForWindow(self.hwnd) as f32 / 96.;
            if self.settings.notched() && crate::fit::hides() {
                // The notch hides: windows have all of the screen, and only its very edge hears the mouse.
                if self.registered {
                    let mut data = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: self.hwnd, ..Default::default() };
                    crate::shell::appbar(ABM_REMOVE, &mut data);
                    self.registered = false;
                }
                _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, GetSystemMetrics(SM_CXSCREEN), (3. * scale).ceil() as i32, SWP_NOACTIVATE | SWP_SHOWWINDOW);
                self.canvas.resize();
                crate::notch::changed(true);
                return self.redraw();
            }
            let high = (if self.settings.notched() { crate::fit::strip() } else { BAR } * scale).round() as i32;
            let (wide, tall) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
            let mut data = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: self.hwnd, uCallbackMessage: WM_APPBAR, ..Default::default() };
            if !self.registered {
                crate::shell::appbar(ABM_NEW, &mut data);
                self.registered = true;
            }
            data.uEdge = if self.settings.top { ABE_TOP } else { ABE_BOTTOM };
            data.rc = if self.settings.top { RECT { left: 0, top: 0, right: wide, bottom: high } } else { RECT { left: 0, top: tall - high, right: wide, bottom: tall } };
            crate::shell::appbar(ABM_QUERYPOS, &mut data);
            if self.settings.top {
                data.rc.bottom = data.rc.top + high;
            } else {
                data.rc.top = data.rc.bottom - high;
            }
            crate::shell::appbar(ABM_SETPOS, &mut data);
            let r = data.rc;
            _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
        self.canvas.resize();
        crate::notch::changed(true);
        self.redraw();
    }

    fn unplace(&mut self) {
        if self.registered {
            let mut data = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: self.hwnd, ..Default::default() };
            unsafe { crate::shell::appbar(ABM_REMOVE, &mut data) };
            self.registered = false;
        }
    }

    /// How light the picture of the desktop is where the bar lies.
    fn behind(&self) -> f32 {
        let tall = unsafe { GetSystemMetrics(SM_CYSCREEN) }.max(1) as f32;
        let mut at = RECT::default();
        unsafe { _ = GetWindowRect(self.hwnd, &mut at) };
        let high = (at.bottom - at.top).clamp(1, 200) as f32 / tall;
        if self.settings.top { crate::glass::light(0., 0., 1., high) } else { crate::glass::light(0., 1. - high, 1., 1.) }
    }

    fn read_look(&mut self) {
        let mut theme = self.settings.theme_of(crate::settings::NOTCH);
        if self.settings.notched() {
            // Only the notch stands there, in the look's own way.
        } else if self.settings.mac() {
            // The Mac bar is clear: its words are light over a dark picture of the desktop and dark over a light
            // one, whatever is chosen for the panels.
            let light = self.behind();
            BEHIND.store(light.to_bits(), std::sync::atomic::Ordering::Relaxed);
            theme.own.dark = Some(light < 0.5);
        }
        self.look = Look::read(&theme);
        // Signs drawn for the other ground (light on dark, dark on light) are made anew.
        self.icons.clear();
        _ = self.canvas.set_fonts(&theme);
        self.cursors();
        crate::notch::changed(true);
        self.redraw();
    }

    /// The mouse cursors that go with the look.
    fn cursors(&self) {
        let s = &self.settings;
        crate::cursor::set(s.cursors, crate::cursor::chosen(s), self.look.dark, crate::cursor::colour(s, &self.look), s.motion, s.cursor_size);
    }

    /// Does what the settings say about Windows' own taskbar.
    fn taskbar(&mut self) {
        if self.settings.replace {
            taskbar::hide();
        } else {
            taskbar::back();
        }
    }

    /// What is open now. Asking Windows about every window takes a moment, which would be missing in a movement that is
    /// being drawn on this thread: it is done beside it, and one that is asked for meanwhile follows.
    fn refresh(&mut self) {
        if ASKS.swap(2, Ordering::Relaxed) != 0 {
            return;
        }
        let (window, before) = (Win::of(self.hwnd), self.tasks.clone());
        std::thread::spawn(move || {
            let _com = Com::start();
            let mut tasks = before;
            while ASKS.swap(1, Ordering::Relaxed) == 2 {
                tasks = tasks::list(&tasks);
                if ASKS.compare_exchange(1, 0, Ordering::Relaxed, Ordering::Relaxed).is_ok() {
                    break;
                }
            }
            window.send(WM_TASKS, 0, tasks);
        });
    }

    fn refreshed(&mut self, tasks: Vec<tasks::Task>) {
        self.tasks = tasks;
        self.front = tasks::front();
        let size = (32. * self.canvas.scale()).round() as i32;
        let wanted: Vec<String> = self.tasks.iter().map(|t| t.path.clone()).filter(|p| !self.pictures.contains_key(p)).collect();
        for p in &wanted {
            self.pictures.insert(p.clone(), Picture::default());
        }
        tasks::want_icons(Win::of(self.hwnd), WM_ICON, wanted, size);
        crate::dock::set(&self.tasks, self.front);
        crate::peek::follow(self.peek, self.tasks.iter().map(|t| t.windows.clone()).filter(|w| !w.is_empty()).collect());
        self.redraw();
    }

    fn icon(&mut self, path: &str) -> Option<ID2D1Bitmap> {
        if !self.icons.contains_key(path) {
            let made = self.pictures.get(path).filter(|p| !p.pixels.is_empty()).and_then(|p| self.canvas.bitmap(&crate::tasks::adapted(p, self.look.dark)));
            if made.is_none() {
                return None; // not fetched yet, or nothing is being painted right now
            }
            self.icons.insert(path.into(), made);
        }
        self.icons.get(path).cloned().flatten()
    }

    // ---------------------------------------------------------------- drawing

    /// The shape and colour every island has in this look.
    /// How round an island of this size is in the chosen look.
    fn round_of(&self, r: Rect) -> f32 {
        // The style's own corner is made of it by `Look::corner`.
        match self.settings.style().shape {
            Shape::Windows | Shape::Aero => 20.,
            _ => r.h() / 2.,
        }
    }

    fn island(&self, r: Rect) {
        // Where one bar goes across the screen, what stands on it has no ground of its own.
        match self.settings.way() {
            Way::Mac => return,
            Way::Tiling => return self.canvas.stroke(r.inset(0., 3.), self.look.line, 0., 1.),
            Way::Islands => {}
        }
        self.canvas.surface(r, self.round_of(r), &self.look);
    }

    /// The small widgets that are switched on: a sign or a short name, what it says, and which one it is.
    fn widgets(&self) -> Vec<(u16, String, String, &'static str)> {
        self.widgets_of(&self.settings.more, true)
    }

    /// The same for any list of them. `own`: with the ones that come by themselves (things to do, the shelf).
    fn widgets_of(&self, list: &[String], own: bool) -> Vec<(u16, String, String, &'static str)> {
        let (s, now) = (&self.settings, &self.now);
        let mut all: Vec<(u16, String, String, &'static str)> = Vec::new();
        if own && self.lists.0 > 0 {
            all.push((0xE73A, String::new(), crate::words::with("{} to do", &[&self.lists.0.to_string()]), "todo"));
        }
        if own && self.lists.1 > 0 {
            all.push((0xE8B7, String::new(), crate::words::count("{} files", self.lists.1 as u64), "shelf"));
        }
        if own && self.awake {
            all.push((0, "Keep awake".into(), "on".into(), "awake"));
        }
        let (day, days, week) = year_day();
        for more in list {
            match more.as_str() {
                "weather" => {
                    let (_, sign) = weather::sky(self.weather.code);
                    let value = if self.weather.town.is_empty() { s.town.clone() } else { format!("{:.0}°  {}", self.weather.degrees, s.town) };
                    all.push((sign, String::new(), value, "weather"));
                }
                "rate" => {
                    if let Some((from, to)) = rate::pair(&s.rate) {
                        let value = if self.rate.pair == s.rate { format!("{} {}", rate::written(self.rate.worth), to.to_uppercase()) } else { to.to_uppercase() };
                        all.push((0, from.to_uppercase(), value, "rate"));
                    }
                }
                "world" => {
                    if let Some(time) = world_time(&s.world) {
                        all.push((0, s.world.clone(), time, "world"));
                    }
                }
                "network" => all.push((0, "Net".into(), format!("↓ {}  ↑ {}", speed(now.down), speed(now.up)), "network")),
                "disk" => all.push((0, "Disk".into(), crate::words::with("{} GB free", &[&format!("{:.0}", now.disk_free as f64 / (1u64 << 30) as f64)]), "disk")),
                "uptime" => {
                    // Since the PC was started, not since Dockt was.
                    let minutes = unsafe { windows::Win32::System::SystemInformation::GetTickCount64() } / 60_000;
                    all.push((0, "Uptime".into(), if minutes >= 1440 { crate::words::with("{}d {}h", &[&(minutes / 1440).to_string(), &(minutes % 1440 / 60).to_string()]) } else { crate::usage::spoken(minutes as u32) }, "uptime"));
                }
                "date" => all.push((0xE787, String::new(), format!("{}  ·  {}", date_in(crate::words::locale(), w!("dddd d MMMM")), crate::words::with("week {}", &[&week.to_string()])), "date")),
                "hijri" => all.push((0, "Hijri".into(), hijri(), "hijri")),
                "year" => {
                    // How far the day and the year have gone, side by side.
                    let clock = local_clock();
                    let minutes = clock[..2].parse::<u32>().unwrap_or(0) * 60 + clock[3..].parse::<u32>().unwrap_or(0);
                    all.push((0, "Day · Year".into(), format!("{}% · {}%", minutes * 100 / 1440, (day - 1) * 100 / days), "year"));
                }
                "address" if now.address != [0; 4] => all.push((0, "Address".into(), now.address.map(|n| n.to_string()).join("."), "address")),
                "desktops" => all.push((0xE7C4, String::new(), format!("{} / {}", self.desktops.0 + 1, self.desktops.1), "desktops")),
                "keyboard" => all.push((0xE765, String::new(), crate::system::keyboard_name(crate::system::keyboard()), "keyboard")),
                "ping" => all.push((0, "Ping".into(), now.ping.map_or("No response".into(), |p| format!("{p} ms")), "ping")),
                "sun" if !self.weather.sunset.is_empty() => {
                    let clock = local_clock();
                    let (w, at) = (&self.weather, |t: &str| t > clock.as_str());
                    all.push(if at(&w.sunrise) || !at(&w.sunset) { (0, "Sunrise".into(), hour_said(&w.sunrise), "sun") } else { (0, "Sunset".into(), hour_said(&w.sunset), "sun") });
                }
                "prayer" => {
                    let clock = local_clock();
                    // The next one today, or the first one of tomorrow.
                    if let Some((name, time)) = self.weather.prayers.iter().find(|p| p.1 > clock).or(self.weather.prayers.first()) {
                        // Times worked out here say so; the word goes when the place that knows them answers again.
                        let name = if self.weather.worked { format!("{} · {}", crate::words::said(name), crate::words::said("Calculated")) } else { crate::words::said(name).into_owned() };
                        all.push((0, name, hour_said(time), "prayer"));
                    }
                }
                "moon" => {
                    all.push((1, String::new(), moon().0.into(), "moon"));
                }
                "screen" => all.push((0, "Screen".into(), crate::usage::spoken(self.screen.1 as u32), "screen")),
                "battery" => {
                    if let Some(part) = now.battery {
                        let left = now.battery_left.map_or(String::new(), |s| format!("  {}", crate::usage::spoken(s as u32 / 60)));
                        all.push((0xE83F, String::new(), format!("{part}%{left}"), "battery"));
                    }
                }
                "bin" => all.push((0xE74D, String::new(), if now.bin == 0 { "empty".into() } else { now.bin.to_string() }, "bin")),
                _ => {}
            }
        }
        all
    }

    /// Tells the meter which of the slower things are shown, and counts the two lists again.
    fn wants(&mut self) {
        use crate::system::*;
        weather::PRAYERS.store(self.settings.uses("prayer") || crate::desk::PRAYS.load(std::sync::atomic::Ordering::Relaxed), std::sync::atomic::Ordering::Relaxed);
        crate::notes::ON.store(self.settings.notes, std::sync::atomic::Ordering::Relaxed);
        crate::lyrics::ON.store(self.settings.lyrics, std::sync::atomic::Ordering::Relaxed);
        let s = &self.settings;
        let wanted = if s.uses("ping") { PING } else { 0 } | if s.uses("bin") { BIN } else { 0 } | if s.uses("address") { ADDRESS } else { 0 };
        WANTED.store(wanted, std::sync::atomic::Ordering::Relaxed);
        self.lists = (lists::open_things().len(), lists::read(lists::SHELF).len());
    }

    fn widget_width(&self, sign: u16, name: &str, value: &str) -> f32 {
        let lead = if sign != 0 { 24. } else { self.canvas.measure(name, Font::Small) + 8. };
        // The answer time has its small line after it.
        12. + lead + self.canvas.measure(value, Font::Small).ceil() + 20. + if name == "Ping" && self.ping_past.len() > 1 { 34. } else { 0. }
    }

    /// The name of the piece a press lies on, when it can be carried to another place.
    fn piece_of(&self, act: Act) -> Option<&'static str> {
        match act {
            Act::Clock => Some("clock"),
            Act::Status | Act::Tray => Some("status"),
            Act::Meters => Some("meters"),
            Act::Widget(i) => self.widgets().get(i).map(|w| w.3),
            Act::Desktop(_) => Some("desktops"),
            _ => None,
        }
    }

    /// Every piece the bar could show, in the order it stands from the edge of its side inwards: as pulled there by
    /// hand, and what was never pulled after that.
    fn pieces(&self, widgets: &[(u16, String, String, &'static str)]) -> Vec<&'static str> {
        let mut all = vec!["clock", "status", "meters"];
        all.extend(widgets.iter().map(|w| w.3));
        let place = |name: &str| self.settings.order.iter().position(|o| o == name).unwrap_or(usize::MAX);
        all.sort_by_key(|name| place(name));
        all
    }

    /// While a piece is carried: of the places on the side it is held over it takes the nearest, and the others
    /// glide aside. True when something moved.
    fn carry(&mut self, x: f32) -> bool {
        let Some((which, _, into)) = self.grab else { return false };
        self.carry_at = x;
        let Some(own) = self.spots.iter().find(|s| s.1 == which).map(|s| s.0) else { return false };
        let mut client = RECT::default();
        unsafe { _ = GetClientRect(self.hwnd, &mut client) }
        let wide = client.right as f32 / self.canvas.scale();
        let left = x - into + own.w() / 2. < wide / 2.;
        // How far the piece's outer side is from the edge of the screen, and where it would stand in each place.
        let far = if left { x - into - EDGE } else { wide - EDGE - (x - into + own.w()) };
        let widgets = self.widgets();
        let mut names = self.pieces(&widgets);
        names.retain(|n| *n != which);
        let (mut at, mut best, mut before) = (0., f32::MAX, None);
        // `before`: the piece it stands right after, None for the first place.
        let mut last = None;
        for name in std::iter::once(None).chain(names.iter().map(Some)) {
            if let Some(name) = name {
                let Some(spot) = self.spots.iter().find(|s| s.1 == *name && s.2 == left) else { continue };
                at += spot.0.w() + GAP;
                last = Some(*name);
            }
            if (far - at).abs() < best {
                (best, before) = ((far - at).abs(), last);
            }
        }
        // Right after that piece; in the first place it goes before everything on this side.
        let place = match before {
            Some(name) => names.iter().position(|n| *n == name).map_or(0, |i| i + 1),
            None => names.iter().position(|n| self.spots.iter().any(|s| s.1 == *n && s.2 == left)).unwrap_or(0),
        };
        names.insert(place, which);
        let was_left = self.settings.left.iter().any(|l| l == which);
        // What is not on the bar right now (a list with nothing in it) keeps its place behind the rest.
        let mut order: Vec<String> = names.iter().map(|n| n.to_string()).collect();
        for old in &self.settings.order {
            if !order.contains(old) {
                order.push(old.clone());
            }
        }
        if order == self.settings.order && was_left == left {
            return false;
        }
        let same = |a: &[String], b: &[&str]| a.iter().filter(|n| b.contains(&n.as_str())).map(|n| n.as_str()).eq(b.iter().copied());
        let moved = was_left != left || !same(&self.settings.order, &names);
        self.settings.order = order;
        if was_left != left {
            self.settings.left.retain(|l| l != which);
            if left {
                self.settings.left.push(which.to_string());
            }
        }
        self.reflow |= moved;
        moved
    }

    /// How wide a piece is. None: it has nothing to show, or no room.
    fn piece_wide(&self, name: &'static str, widgets: &[(u16, String, String, &'static str)], wide: f32) -> Option<f32> {
        match name {
            "clock" => self.clock_wide(),
            "status" => self.status_wide(),
            // On a narrow screen the meters make room for the programs and the pill.
            "meters" => (self.settings.meters && wide >= 1200.).then_some(2. * 104. + 12.),
            "desktops" => widgets.iter().any(|w| w.3 == name).then(|| self.desktops.1 as f32 * CELL + 8.),
            _ => widgets.iter().find(|w| w.3 == name).map(|(sign, name, value, _)| self.widget_width(*sign, name, value)),
        }
    }

    fn piece_draw(&self, name: &'static str, widgets: &[(u16, String, String, &'static str)], r: Rect) {
        match name {
            "clock" => self.clock_island(r),
            "status" => self.status_island(r),
            "meters" => self.meters_island(r),
            "desktops" => self.desktops_island(r),
            _ => {
                if let Some((i, (sign, name, value, _))) = widgets.iter().enumerate().find(|(_, w)| w.3 == name) {
                    self.widget(r, i, *sign, name, value);
                }
            }
        }
    }

    /// Where a press on a piece leads.
    fn piece_zones(&self, name: &'static str, widgets: &[(u16, String, String, &'static str)], r: Rect, zones: &mut Vec<(Rect, Act)>) {
        match name {
            "clock" => zones.push((r, Act::Clock)),
            "status" => {
                if !self.settings.hides("arrow") {
                    zones.push((rect(r.l + 3., r.t + 3., r.l + 27., r.b - 3.), Act::Tray));
                }
                if !self.status_parts().is_empty() {
                    zones.push((r, Act::Status));
                }
            }
            "meters" => zones.push((r, Act::Meters)),
            "desktops" => zones.extend((0..self.desktops.1).map(|n| (rect(r.l + 4. + n as f32 * CELL, r.t, r.l + 4. + (n + 1) as f32 * CELL, r.b), Act::Desktop(n)))),
            _ => zones.extend(widgets.iter().position(|w| w.3 == name).map(|i| (r, Act::Widget(i)))),
        }
    }

    /// A piece in its place, or on its way there. The one in the hand is drawn after everything else.
    fn piece_placed(&self, name: &'static str, widgets: &[(u16, String, String, &'static str)], r: Rect) {
        if self.carrying && self.grab.is_some_and(|g| g.0 == name) {
            return;
        }
        let by = self.slide.get(name).copied().unwrap_or(0.);
        self.piece_draw(name, widgets, rect(r.l + by, r.t, r.r + by, r.b));
    }

    /// The virtual desktops of Windows as numbers; the one in use is filled, a press goes to another.
    fn desktops_island(&self, r: Rect) {
        self.island(r);
        for n in 0..self.desktops.1 {
            let cell = rect(r.l + 4. + n as f32 * CELL, r.t + 4., r.l + 4. + (n + 1) as f32 * CELL, r.b - 4.).inset(1., 0.);
            let round = (self.round_of(r) - 4.).between(0., cell.h() / 2.);
            let now = n == self.desktops.0;
            if now {
                self.canvas.fill(cell, self.look.accent, round);
            }
            self.light(cell, round, self.grown(Act::Desktop(n)));
            self.canvas.text_in(&(n + 1).to_string(), cell, Font::Small, if now { self.look.on_accent } else { self.look.dim }, Align::Center, false);
        }
    }

    fn widget(&self, r: Rect, index: usize, sign: u16, name: &str, value: &str) {
        self.island(r);
        self.under(r, Act::Widget(index));
        let mut x = r.l + 12.;
        if sign == 1 {
            // The moon as it stands in the sky tonight.
            draw_moon(&self.canvas, dot(x + 8., (r.t + r.b) / 2.), 8., moon_round(), &self.look);
            x += 24.;
        } else if sign != 0 {
            // A sign only says what the reading is: the accent is kept for what one does.
            self.canvas.icon(sign, rect(x - 4., r.t, x + 20., r.b), 15., alpha(self.look.text, 0.7));
            x += 24.;
        } else {
            let w = self.canvas.measure(name, Font::Small);
            self.canvas.text(name, rect(x, r.t, x + w + 2., r.b), Font::Small, self.look.dim);
            x += w + 8.;
        }
        self.canvas.text(value, rect(x, r.t, r.r - 2., r.b), Font::Small, self.look.text);
        if name == "Ping" && self.ping_past.len() > 1 {
            self.graph(rect(r.r - 40., (r.t + r.b) / 2. - 6., r.r - 12., (r.t + r.b) / 2. + 6.), &self.ping_past, 0., self.look.accent_edge);
        }
    }

    /// A small calm line of readings, oldest at the left. `most`: the reading that reaches the top, or 0 for the
    /// highest of them.
    fn graph(&self, r: Rect, past: &[f32], most: f32, color: Color) {
        let most = if most > 0. { most } else { past.iter().copied().fold(1., f32::max) };
        let step = r.w() / 19.;
        let first = r.r - step * (past.len() - 1) as f32;
        let at = |i: usize| dot(first + i as f32 * step, r.b - 1. - (past[i] / most).clamp(0., 1.) * (r.h() - 2.));
        for i in 1..past.len() {
            self.canvas.line(at(i - 1), at(i), color, 1.5);
        }
    }

    /// How far the small movement under the mouse has come for this place: 0 at rest, 1 fully there.
    fn grown(&self, act: Act) -> f32 {
        let part = crate::peek::ease((ticks() - self.warm) as f32 / 140.);
        if self.hot == Some(act) {
            part
        } else if self.cold == Some(act) {
            1. - part
        } else {
            0.
        }
    }

    /// The piece itself lights up under the mouse, in its own shape: a breath of light on it and a brighter rim.
    fn under(&self, r: Rect, act: Act) {
        self.light(r, self.round_of(r), self.grown(act));
    }

    fn light(&self, r: Rect, round: f32, much: f32) {
        if much > 0. {
            let dark = self.look.dark;
            if self.look.square {
                self.canvas.fill(r.inset(1.5, 1.5), alpha(self.look.accent, 0.22 * much), 0.);
                return;
            }
            self.canvas.fill(r, if dark { rgb(0xFFFFFF, 0.13 * much) } else { rgb(0, 0.075 * much) }, round);
            self.canvas.stroke(r.inset(0.5, 0.5), if dark { rgb(0xFFFFFF, 0.3 * much) } else { rgb(0, 0.16 * much) }, (round - 0.5).max(0.), 1.);
        }
    }

    /// The mouse is on another place now: the small movements start.
    fn heat(&mut self, hot: Option<Act>) {
        if hot != self.hot {
            self.cold = self.hot;
            self.hot = hot;
            self.warm = ticks();
            crate::beat::on(self.hwnd, 2);
            self.redraw();
        }
    }

    /// Four times a second: the pictures of a program's windows come up when the mouse has rested on it, and go
    /// when it has left both the program and the pictures.
    fn peek_watch(&mut self) {
        unsafe {
            let mut at = POINT::default();
            _ = GetCursorPos(&mut at);
            let mut bar = RECT::default();
            _ = GetWindowRect(self.hwnd, &mut bar);
            let on_bar = at.x >= bar.left && at.x < bar.right && at.y >= bar.top && at.y < bar.bottom;
            let on = match self.hot {
                Some(Act::Task(i)) if on_bar && self.tasks.get(i).is_some_and(|t| !t.windows.is_empty()) => Some(i),
                _ => None,
            };
            if let Some(i) = on {
                if self.peeked == Some(i) || crate::switch::is_open() {
                    return;
                }
                if self.peek_rested == 0 {
                    self.peek_rested = ticks();
                }
                // Once pictures are up, the next program's come at once.
                if self.peeked.is_some() || ticks().saturating_sub(self.peek_rested) >= 400 {
                    let Some(zone) = self.zones.iter().find(|z| z.1 == Act::Task(i)).map(|z| z.0) else { return };
                    let s = self.canvas.scale();
                    let zone = self.canvas.flip(zone);
                    let slot = [bar.left + (zone.l * s) as i32, bar.top, bar.left + (zone.r * s) as i32, bar.bottom];
                    crate::peek::show(self.peek, crate::peek::About { windows: self.tasks[i].windows.clone(), slot, top: self.settings.top, side: crate::dock::Side::Bottom });
                    self.peeked = Some(i);
                    self.panel_hide();
                }
            } else {
                self.peek_rested = 0;
                if self.peeked.is_some() {
                    let mut peek = RECT::default();
                    _ = GetWindowRect(self.peek.hwnd(), &mut peek);
                    // The strip between the bar and the pictures counts too.
                    let on_peek = at.x >= peek.left && at.x < peek.right && at.y >= peek.top.min(bar.top) && at.y < peek.bottom.max(bar.bottom) && !on_bar;
                    let still = on_peek && IsWindowVisible(self.peek.hwnd()).as_bool();
                    if !still && !(on_bar && self.hot.is_none()) || !IsWindowVisible(self.peek.hwnd()).as_bool() {
                        self.peek_hide();
                    }
                }
            }
        }
    }

    /// A film or a game over the whole screen: everything of ours on that screen goes, and comes back with its end.
    fn full(&mut self) {
        let full = tasks::filled(self.hwnd) || (self.told_full && unsafe { !tasks::desktop_over_window(GetForegroundWindow()) } && tasks::filled_by_any(self.hwnd));
        crate::second::full();
        if full == self.full_screen {
            // Whatever showed the bar meanwhile, it stays away as long as the screen is filled.
            if full && !self.leaving && ticks().saturating_sub(self.fade_from) > 400 && unsafe { IsWindowVisible(self.hwnd).as_bool() } {
                unsafe { _ = ShowWindow(self.hwnd, SW_HIDE) }
            }
            return;
        }
        self.full_screen = full;
        crate::live::rest(full || crate::system::saves());
        crate::dock::give_way(full, self.aside);
        crate::notch::give_way(full);
        if full {
            self.peek_hide();
        }
        if !self.aside && !self.leaving {
            (self.fade_from, self.fade_out, self.woke) = (ticks(), full, ticks());
            crate::beat::on(self.hwnd, 4);
            unsafe {
                if full {
                    // It fades first; the beat takes it away when it is gone.
                    if rules::still() {
                        _ = ShowWindow(self.hwnd, SW_HIDE);
                    }
                } else {
                    _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
                    _ = InvalidateRect(Some(self.hwnd), None, false);
                }
            }
        }
    }

    fn peek_hide(&mut self) {
        if self.peeked.take().is_some() {
            crate::peek::hide(self.peek);
        }
        self.peek_rested = 0;
    }

    /// The widths of the time and of the date, each 0 when it is taken off.
    fn clock_parts(&self) -> (String, String, f32, f32) {
        let (time, date) = clock(self.settings.seconds);
        let time_w = if self.settings.hides("clock") { 0. } else { self.canvas.measure(&time, Font::Strong) };
        let date_w = if self.settings.hides("date") { 0. } else { self.canvas.measure(&date, Font::Small) };
        (time, date, time_w, date_w)
    }

    fn clock_wide(&self) -> Option<f32> {
        let (_, _, time_w, date_w) = self.clock_parts();
        (time_w + date_w > 0.).then_some(time_w + date_w + if time_w == 0. || date_w == 0. { 24. } else { 34. })
    }

    /// The island of the clock and the date.
    fn clock_island(&self, r: Rect) {
        let (time, date, time_w, date_w) = self.clock_parts();
        self.island(r);
        self.under(r, Act::Clock);
        if time_w > 0. {
            self.canvas.text(&time, rect(r.l + 12., r.t, r.r, r.b), Font::Strong, self.look.text);
        }
        if date_w > 0. {
            self.canvas.text(&date, rect(r.l + if time_w == 0. { 12. } else { 22. + time_w }, r.t, r.r, r.b), Font::Small, self.look.dim);
        }
    }

    /// What the island of network, sound and battery shows: signs, each with a word or none.
    fn status_parts(&self) -> Vec<(u16, String)> {
        let now = self.now;
        // How this PC is on its network: by cable, by Wi-Fi, some other way, or not at all.
        let mut parts: Vec<(u16, String)> = Vec::new();
        if !self.settings.hides("network") {
            parts.push((if now.cable { 0xE839 } else if now.wifi { 0xE701 } else if now.online { 0xE774 } else { 0xF384 }, String::new()));
        }
        if let Some(v) = now.volume.filter(|_| !self.settings.hides("sound")) {
            parts.push((if now.muted || v == 0 { 0xE74F } else { 0xE767 }, v.to_string()));
        }
        if let Some(b) = now.battery.filter(|_| !self.settings.hides("battery")) {
            parts.push((cell(b as u32, now.charging), format!("{b}%")));
        }
        parts
    }

    fn status_wide(&self) -> Option<f32> {
        let parts = self.status_parts();
        let arrow = if self.settings.hides("arrow") { 0. } else { 24. };
        if parts.is_empty() {
            return (arrow > 0.).then_some(arrow + 6.);
        }
        Some(arrow + 16. + parts.iter().map(|(_, t)| 24. + if t.is_empty() { 0. } else { self.canvas.measure(t, Font::Small) + 8. }).sum::<f32>())
    }

    /// The island of network, sound and battery, with the arrow to the programs in the background.
    fn status_island(&self, r: Rect) {
        let look = self.look;
        // An arrow towards where the panel comes: the programs that run in the background.
        let arrow = if self.settings.hides("arrow") { 0. } else { 24. };
        self.island(r);
        self.light(r, self.round_of(r), self.grown(Act::Status).max(self.grown(Act::Tray)));
        if arrow > 0. {
            let spot = rect(r.l + 3., r.t + 3., r.l + 3. + arrow, r.b - 3.);
            let on = self.grown(Act::Tray);
            self.canvas.icon(if self.settings.top { 0xE70D } else { 0xE70E }, spot, 10. + 2. * on, alpha(look.text, look.dim.a + (1. - look.dim.a) * on));
        }
        let mut x = r.l + 8. + arrow;
        for (sign, words) in &self.status_parts() {
            self.canvas.icon(*sign, rect(x, r.t, x + 24., r.b), 15., look.text);
            x += 24.;
            if !words.is_empty() {
                let w = self.canvas.measure(words, Font::Small);
                self.canvas.text(words, rect(x, r.t, x + w + 2., r.b), Font::Small, look.text);
                x += w + 8.;
            }
        }
    }

    /// The island of the processor and the memory.
    fn meters_island(&self, r: Rect) {
        let look = self.look;
        self.island(r);
        self.under(r, Act::Meters);
        for (i, (name, part)) in [("CPU", self.now.processor), ("RAM", self.now.memory)].iter().enumerate() {
            let x = r.l + 12. + i as f32 * 104.;
            self.canvas.text(name, rect(x, r.t, x + 30., r.b), Font::Small, look.dim);
            self.canvas.text_in(&format!("{part}%"), rect(x + 28., r.t, x + 62., r.b), Font::Small, look.text, Align::Right, false);
            if i == 0 && self.cpu_past.len() > 1 {
                // The processor's last readings as a small line.
                self.graph(rect(x + 68., (r.t + r.b) / 2. - 6., x + 96., (r.t + r.b) / 2. + 6.), &self.cpu_past, 100., if *part > 90 { look.danger } else { look.accent_edge });
                continue;
            }
            let meter = rect(x + 68., (r.t + r.b) / 2. - 2., x + 96., (r.t + r.b) / 2. + 2.);
            let round = if look.radius == 0. { 0. } else { 2. };
            self.canvas.fill(meter, look.line, round);
            let full = rect(meter.l, meter.t, meter.l + meter.w() * *part as f32 / 100., meter.b);
            self.canvas.fill(full, if *part > 90 { look.danger } else { look.accent }, round);
        }
    }

    fn paint(&mut self) {
        self.canvas.nudge(self.care.0.0, self.care.0.1);
        if !self.canvas.begin(rgb(0, 0.)) {
            return;
        }
        self.canvas.touched(self.hot.and_then(|h| self.zones.iter().rev().find(|z| z.1 == h).map(|z| z.0)));
        let part = rules::ease(ticks().saturating_sub(self.fade_from) as f32 / rules::LEAVE);
        self.canvas.veil(self.care.1 * if self.fade_out { 1. - part } else { part });
        if self.canvas.lost.replace(false) {
            self.icons.clear();
            self.cover_bitmap = None;
        }
        let mut client = RECT::default();
        unsafe { _ = GetClientRect(self.hwnd, &mut client) }
        let scale = self.canvas.scale();
        let (wide, high) = (client.right as f32 / scale, client.bottom as f32 / scale);
        self.canvas.mirror(crate::words::arabic() != self.settings.bar_flip, wide);
        let (top, bottom) = ((high - ISLAND) / 2., (high + ISLAND) / 2.);
        let look = self.look;
        if self.settings.notched() {
            // The strip is only kept free, and hears the mouse for the notch.
            self.zones.clear();
            self.spots.clear();
            self.busy = false;
            self.canvas.end();
            return;
        }
        let mut zones = Vec::new();
        if self.settings.mac() {
            // One quiet strip from edge to edge. Dense enough that its words stay readable over anything, a white
            // page as well as a black one (4.5 to 1 at the least); the picture behind still shows through.
            // As good as nothing over a picture that is clearly dark or clearly light; the nearer the picture is to
            // the middle, the more of a veil, so that the words keep 4.5 to 1.
            let light = f32::from_bits(BEHIND.load(std::sync::atomic::Ordering::Relaxed));
            let middle = 1. - ((light - 0.5).abs() * 2.6).min(1.);
            let veil = 0.1 + 0.5 * middle;
            self.canvas.fill(rect(0., 0., wide, high), if look.dark { rgb(0x0A0B0E, veil) } else { rgb(0xFFFFFF, veil) }, 0.);
        }

        match self.settings.way() {
            Way::Tiling => self.canvas.fill(rect(0., 0., wide, high), alpha(look.base, 1.), 0.),
            Way::Mac | Way::Islands => {}
        }

        // ---- the right side, from the edge inwards
        let mut right = wide - EDGE;
        // Each piece stands on the side and in the order it was pulled to. The card comes in after the clock and the
        // status, wherever they stand on this side.
        let widgets = self.widgets();
        let names = self.pieces(&widgets);
        let on_left = |s: &Settings, what: &str| s.left.iter().any(|l| l == what);
        let mut spots: Vec<(Rect, &'static str, bool)> = Vec::new();
        let mut later: Vec<&'static str> = Vec::new();
        let first = names.iter().rposition(|n| matches!(*n, "clock" | "status") && !on_left(&self.settings, n)).map_or(0, |i| i + 1);
        let mut one = |bar: &Bar, name: &'static str, right: &mut f32| {
            let Some(w) = bar.piece_wide(name, &widgets, wide) else { return };
            // On the right while it leaves the pill its place in the middle, else on the left.
            let fixed = matches!(name, "clock" | "status" | "meters");
            if on_left(&bar.settings, name) || (!fixed && *right - w < wide / 2. + 160. + GAP) {
                later.push(name);
                return;
            }
            spots.push((rect(*right - w, top, *right, bottom), name, false));
            *right -= w + GAP;
        };
        for name in &names[..first] {
            one(self, name, &mut right);
        }

        // ---- the small card by the clock: a notification, a login code or a timer. The pill is for a song alone,
        // unless the settings give it these too. The card slides out from the clock's side and back into it.
        if self.note.as_ref().is_some_and(|n| ticks() >= n.1) {
            self.note = None;
        }
        let aside = !self.settings.pill_all;
        let card = aside && (self.note.is_some() || crate::timer::end().is_some() || crate::timer::rang());
        if card != self.card {
            (self.card, self.card_woke) = (card, ticks());
            crate::beat::on(self.hwnd, 4);
        }
        // What it shows: when that changes, what is on it comes anew, one thing after another.
        let what = match &self.note {
            Some((note, _, _)) => format!("{} {} {}", note.app, note.title, note.code),
            None if crate::timer::end().is_some() => "timer".into(),
            None if card => "rang".into(),
            None => String::new(),
        };
        if card && what != self.card_what {
            (self.card_what, self.card_shown, self.card_copied) = (what, ticks(), 0);
            crate::beat::on(self.hwnd, 4);
        }
        let green = rgb(0x30B85A, 1.);
        let mix = |a: Color, b: Color, much: f32| Color { r: a.r + (b.r - a.r) * much, g: a.g + (b.g - a.g) * much, b: a.b + (b.b - a.b) * much, a: a.a + (b.a - a.a) * much };
        let code = self.note.as_ref().map(|n| n.0.code.clone()).filter(|c| !c.is_empty());
        let copied_for = if self.card_copied > 0 { ticks().saturating_sub(self.card_copied) } else { 0 };
        // A while after the code was copied the card folds to the code and a tick.
        let folded = self.card_copied > 0 && copied_for > 1200;
        let cell = 15.;
        let figures = code.as_ref().map_or(0., |c| c.chars().count() as f32 * cell);
        let (label, from) = match (&code, &self.note) {
            (Some(_), Some((note, _, _))) => (crate::words::said("Login code").to_string(), note.app.clone()),
            _ => (String::new(), String::new()),
        };
        let label_w = if code.is_some() { self.canvas.measure(&label, Font::Strong) + if from.is_empty() { 0. } else { self.canvas.measure(&from, Font::Small).min(90.) + 8. } } else { 0. };
        let button_w = self.canvas.measure("Copied", Font::Small).max(self.canvas.measure("Copy", Font::Small)) + 34.;
        let full = match &self.note {
            Some(_) if code.is_some() && folded => 12. + 30. + figures + 30.,
            Some(_) if code.is_some() => (12. + 30. + label_w + 14. + figures + 12. + button_w + 6.).min(wide * 0.4),
            Some(_) => 300f32.min(wide * 0.24),
            None if crate::timer::end().is_some() => 104.,
            None => 176.,
        };
        // The surface first: its width follows where it should be, quick first and soft at the end.
        let moment = ticks();
        let passed = moment.saturating_sub(self.card_at).min(100) as f32;
        self.card_at = moment;
        let aim = if card { full } else { 0. };
        self.card_wide = crate::rules::follow(self.card_wide, aim, passed);
        if (aim - self.card_wide).abs() < 0.5 {
            self.card_wide = aim;
        } else {
            crate::beat::on(self.hwnd, 4);
        }
        if aside && self.card_wide > 2. {
            let since = moment.saturating_sub(self.card_shown.max(self.card_woke));
            // What is on it: nothing while it goes away, else each part in its turn.
            let there = |place: usize| if card { crate::rules::content(since, place) } else { 0. };
            let rise = |place: usize| (1. - there(place)) * 5.;
            let r = rect(right - self.card_wide, top, right, bottom);
            self.island(r);
            self.under(r, Act::Card);
            let inner = rect(r.l + 12., top, right - 12., bottom);
            let cy = (top + bottom) / 2.;
            let round = |r: f32| if look.radius == 0. { 0. } else { r };
            self.canvas.push(rect(r.l + 2., top, r.r - 2., bottom));
            if let Some((note, _, copied)) = self.note.clone() {
                let sign = if copied && !note.code.is_empty() { mix(look.accent, green, crate::rules::ease(copied_for as f32 / crate::rules::CONTENT)) } else { look.accent };
                self.canvas.circle(dot(inner.l + 8., cy), 11., alpha(sign, 0.2 * there(0)));
                self.canvas.icon(if note.code.is_empty() { 0xE8BD } else { 0xE72E }, rect(inner.l - 4., cy - 12., inner.l + 20., cy + 12.), 12., alpha(sign, there(0)));
                let mut x = inner.l + 28.;
                if note.code.is_empty() {
                    let from = if note.app.is_empty() { note.title.clone() } else { note.app.clone() };
                    let says = if note.app.is_empty() { note.body.clone() } else { format!("{}  {}", note.title, note.body) };
                    let w = self.canvas.measure(&from, Font::Strong).min(110.);
                    self.canvas.text(&from, rect(x, top + rise(0), x + w + 1., bottom + rise(0)), Font::Strong, alpha(look.text, there(0)));
                    self.canvas.text(&says, rect(x + w + 9., top + rise(1), inner.r, bottom + rise(1)), Font::Small, alpha(look.dim, look.dim.a * there(1)));
                } else {
                    // Folding and unfolding: the words and the button fade as the room for them goes.
                    let open = if folded { 1. - crate::rules::ease(copied_for.saturating_sub(1200) as f32 / crate::rules::LEAVE) } else { 1. };
                    if open > 0.02 {
                        let lw = self.canvas.measure(&label, Font::Strong);
                        self.canvas.text(&label, rect(x, top + rise(0), x + lw + 1., bottom + rise(0)), Font::Strong, alpha(look.text, there(0) * open));
                        if !from.is_empty() {
                            self.canvas.text(&from, rect(x + lw + 8., top + rise(0), x + label_w + 1., bottom + rise(0)), Font::Small, alpha(look.text, crate::rules::SECOND * there(0) * open));
                        }
                    }
                    x += (label_w + 14.) * open;
                    // The figures, one after another; once copied each gets a green tile, one after another too.
                    for (n, figure) in note.code.chars().enumerate() {
                        let spot = rect(x + n as f32 * cell, cy - 11., x + (n + 1) as f32 * cell, cy + 11.);
                        if copied {
                            let tile = crate::rules::ease((copied_for as f32 - n as f32 * crate::rules::AFTER) / crate::rules::CONTENT);
                            self.canvas.fill(spot.inset(1., 0.), alpha(green, 0.3 * tile * there(1 + n)), round(crate::rules::CHIP));
                        }
                        let up = rise(1 + n);
                        self.canvas.text_in(&figure.to_string(), rect(spot.l - 2., spot.t + up, spot.r + 2., spot.b + up), Font::Strong, alpha(look.text, there(1 + n)), Align::Center, false);
                    }
                    let end = x + figures;
                    if folded {
                        self.canvas.icon(0xE73E, rect(end + 2., top, end + 24., bottom), 12., alpha(green, 1. - open));
                    }
                    if open > 0.02 {
                        // The button keeps its place and changes its colour and words.
                        let turned = if copied { crate::rules::ease(copied_for as f32 / crate::rules::GROW) } else { 0. };
                        let b = rect(inner.r - button_w + 6., cy - 11., inner.r + 6., cy + 11.);
                        let at = there(note.code.chars().count() + 1) * open;
                        self.canvas.fill(b, alpha(mix(look.accent, green, turned), at), round(11.));
                        let ink = mix(look.on_accent, rgb(0xFFFFFF, 1.), turned);
                        if turned < 1. {
                            self.canvas.text_in("Copy", b, Font::Small, alpha(ink, at * (1. - turned)), Align::Center, false);
                        }
                        if turned > 0. {
                            self.canvas.icon(0xE73E, rect(b.l + 5., b.t, b.l + 21., b.b), 10., alpha(ink, at * turned));
                            self.canvas.text_in("Copied", rect(b.l + 16., b.t, b.r, b.b), Font::Small, alpha(ink, at * turned), Align::Center, false);
                        }
                    }
                }
            } else if let Some(end) = crate::timer::end() {
                let left = end.saturating_sub(ticks()).div_ceil(1000);
                self.canvas.icon(0xE916, rect(inner.l - 4., top, inner.l + 18., bottom), 13., alpha(look.text, 0.7 * there(0)));
                self.canvas.text_in(&crate::timer::said(left), rect(inner.l + 20., top, inner.r, bottom), Font::Strong, alpha(look.text, there(0)), Align::Right, false);
            } else if card {
                self.canvas.circle(dot(inner.l + 4., cy), 4., alpha(look.danger, there(0)));
                self.canvas.text("Timer finished", rect(inner.l + 16., top + rise(0), inner.r, bottom + rise(0)), Font::Strong, alpha(look.text, there(0)));
            }
            self.canvas.pop();
            if card {
                zones.push((r, Act::Card));
            }
            right = r.l - GAP * (self.card_wide / full.max(1.)).min(1.);
        }

        for name in &names[first..] {
            one(self, name, &mut right);
        }

        // ---- the pill, in the middle of the screen
        // It gives way to the islands at the side, and never takes the room of the first few programs.
        let least = EDGE + SLOT + 14. + 4. * SLOT + GAP;
        let mut pill_wide = 320f32.min(wide * 0.3).min(right - least).max(120.);
        // With only a timer in it the pill is as wide as what it says, and no wider.
        if self.song.is_none() && self.settings.pill_all && self.note.is_none() {
            let says = if crate::timer::end().is_some() { Some(self.canvas.measure("Timer", Font::Strong) + 14. + self.canvas.measure("00:00", Font::Strong)) } else if crate::timer::rang() { Some(self.canvas.measure("Timer finished", Font::Strong)) } else { None };
            if let Some(says) = says {
                pill_wide = pill_wide.min((says + 18. + 28.).min(220.));
            }
        }
        // The pill is there only while something goes on: a notification, a timer, a song. It grows out of its middle
        // when that starts, and draws back into it when it is over, from wherever it is at that moment.
        let busy = (self.song_shown() && !self.settings.hides("song")) || (self.settings.pill_all && (self.note.is_some() || crate::timer::end().is_some() || crate::timer::rang()));
        let reached = |b: &Bar| {
            let come = crate::peek::ease((ticks() - b.woke) as f32 / 260.);
            b.out_from + (if b.busy { 1. } else { 0. } - b.out_from) * come
        };
        if busy != self.busy {
            self.out_from = reached(self);
            self.busy = busy;
            self.woke = ticks();
            crate::beat::on(self.hwnd, 4);
        }
        let out = reached(self);
        // A song alone goes small after a while: its cover and the moving bars. It is whole again under the mouse, with
        // its panel open, and for each new song.
        let alone = self.song_shown() && !(self.settings.pill_all && (self.note.is_some() || crate::timer::end().is_some() || crate::timer::rang()));
        if (matches!(self.hot, Some(Act::Pill | Act::Play)) || self.panel_open) && self.whole_since < ticks() {
            self.whole_since = ticks();
        }
        // Small at rest; whole under the mouse, with its panel open, and for a moment for each new song.
        let aim = if alone && self.settings.pill_small > 0 && ticks() > self.whole_since + 300 { 1. } else { 0. };
        let passed = ticks().saturating_sub(self.small_at).min(100) as f32;
        self.small_at = ticks();
        self.small = if !busy { self.pill_was.1 } else if (self.small - aim).abs() < 0.004 { aim } else { crate::rules::follow(self.small, aim, passed) };
        if busy && self.small != aim {
            crate::beat::on(self.hwnd, 4);
        }
        let small = if alone || !busy { self.small } else { 0. };
        pill_wide += (76f32.min(pill_wide) - pill_wide) * small;
        if busy {
            self.pill_was = (pill_wide, small, self.song.clone().filter(|_| alone));
        } else if out > 0. {
            pill_wide = self.pill_was.0;
        }
        // Its song goes with it, also when the player has forgotten it already.
        let worn = if busy { self.song.clone() } else { self.pill_was.2.clone() };
        if let Some(tint) = self.tint {
            let much = 1. - (-passed / 120.).exp();
            let m = |x: f32, y: f32| x + (y - x) * much;
            self.tint_now = Color { r: m(self.tint_now.r, tint.r), g: m(self.tint_now.g, tint.g), b: m(self.tint_now.b, tint.b), a: 1. };
            if (self.tint_now.r - tint.r).abs() + (self.tint_now.g - tint.g).abs() + (self.tint_now.b - tint.b).abs() > 0.01 {
                crate::beat::on(self.hwnd, 4);
            }
        }
        let pill_right = ((wide + pill_wide) / 2.).min(right);
        let place = rect(pill_right - pill_wide, top, pill_right, bottom);
        let mid = (place.l + place.r) / 2.;

        // ---- the programs, from the other edge up to the pill, or to what stands on the right when there is none
        let free = if out > 0. { place.l } else { right - 240. };
        let room = free - GAP - EDGE - SLOT - 14.;
        // With the dock on, the programs are there and the bar keeps only its own sign.
        let shown = if self.settings.dock { 0 } else { self.tasks.len().min((room / SLOT).max(0.) as usize) };
        // First on the bar: the way to the search and the menu, as a looking glass and a word.
        let search_w = if shown == 0 { self.canvas.measure(&crate::words::said("Search"), Font::Small) + 12. } else { 0. };
        // With the programs in the dock nothing stands here: the menu opens from the dock's first sign and the Windows key.
        let no_search = shown == 0;
        let r = if no_search { rect(EDGE - GAP, top, EDGE - GAP, bottom) } else { rect(EDGE, top, EDGE + SLOT + search_w + if shown == 0 { 2. } else { 10. + shown as f32 * SLOT + 4. }, bottom) };
        if !no_search {
            self.island(r);
        }
        let start = rect(r.l + 3., r.t + 3., r.l + SLOT + 1. + search_w, r.b - 3.);
        if !no_search {
        self.under(start, Act::Start);
        self.canvas.icon(glyph::SEARCH, rect(start.l, start.t, start.l + SLOT - 2., start.b), 14., look.text);
        if search_w > 0. {
            self.canvas.text("Search", rect(start.l + SLOT - 4., start.t, start.r, start.b), Font::Small, look.dim);
        }
        zones.push((start, Act::Start));
        }
        if shown > 0 {
            self.canvas.fill(rect(start.r + 3., r.t + 10., start.r + 4., r.b - 10.), look.line, 0.);
        }
        for i in 0..shown {
            let slot = rect(start.r + 7. + i as f32 * SLOT, r.t + 3., start.r + 7. + (i + 1) as f32 * SLOT, r.b - 3.);
            let (path, open, in_front) = {
                let t = &self.tasks[i];
                (t.path.clone(), !t.windows.is_empty(), t.windows.contains(&self.front))
            };
            if in_front {
                self.canvas.fill(slot.inset(1., 0.), look.hover, if look.radius == 0. { 0. } else { 6. });
            }
            self.under(slot.inset(1., 0.), Act::Task(i));
            // Under the mouse the sign grows a little and rises, and settles again when the mouse has left.
            let grown = self.grown(Act::Task(i));
            let (cx, cy) = ((slot.l + slot.r) / 2., (slot.t + slot.b) / 2. - 1. - 1.5 * grown);
            let half = 12. + 2. * grown;
            match self.icon(&path) {
                Some(bitmap) => self.canvas.image(&bitmap, rect(cx - half, cy - half, cx + half, cy + half), 1.),
                None => self.canvas.fill(rect(cx - 10., cy - 10., cx + 10., cy + 10.), look.line, 5.),
            }
            if open {
                let half = if in_front { 7. } else { 3. };
                let mark = rect(cx - half, slot.b - 3., cx + half, slot.b);
                self.canvas.fill(mark, if in_front { look.accent } else { look.faint }, if look.radius == 0. { 0. } else { 1.5 });
            }
            zones.push((slot, Act::Task(i)));
        }

        let mut left = r.r + GAP;
        for name in later {
            let Some(w) = self.piece_wide(name, &widgets, wide) else { continue };
            if left + w + GAP > if out > 0. { place.l } else { right } {
                break;
            }
            spots.push((rect(left, top, left + w, bottom), name, true));
            left += w + GAP;
        }
        // After a change by hand every piece starts from where it stood and glides to its new place.
        if std::mem::take(&mut self.reflow) {
            for (r, name, _) in &spots {
                if let Some(was) = self.spots.iter().find(|s| s.1 == *name)
                    && (was.0.l - r.l).abs() > 0.5
                {
                    *self.slide.entry(name).or_insert(0.) += was.0.l - r.l;
                    self.slide_at = ticks();
                }
            }
        }
        for (r, name, _) in &spots {
            self.piece_placed(name, &widgets, *r);
            self.piece_zones(name, &widgets, *r, &mut zones);
        }
        // The piece in the hand comes last, above the others, a little lit.
        if let Some((which, _, into)) = self.grab.filter(|_| self.carrying)
            && let Some((r, ..)) = spots.iter().find(|s| s.1 == which)
        {
            let l = (self.carry_at - into).between(EDGE, (wide - EDGE - r.w()).max(EDGE));
            let r = rect(l, r.t, l + r.w(), r.b);
            self.piece_draw(which, &widgets, r);
            self.light(r, self.round_of(r), 1.);
        }
        self.spots = spots;

        // ---- the window in front, by its name, beside the programs
        let title = tasks::title_of(HWND(self.front as *mut _));
        let end = if out > 0. { place.l } else { right } - GAP - 6.;
        if self.settings.title && !title.is_empty() && self.tasks.iter().any(|t| t.windows.contains(&self.front)) && end - left >= 80. {
            // On an island of its own, so that it reads on any picture.
            let w = self.canvas.measure(&title, Font::Body).min(end - left - 28.).min(320.);
            let r = rect(left, top, left + w + 28., bottom);
            self.island(r);
            self.canvas.text(&title, rect(r.l + 14., top, r.r - 12., bottom), Font::Body, look.dim);
        }

        let mut sign: Option<Rect> = None;
        // As a whole: the pill comes and goes in its own shape, never squeezed.
        let pill = place;
        self.canvas.sized(mid, (top + bottom) / 2., out.max(0.01));
        // ---- what the pill shows: a notification, the timer, or the song
        if out > 0.02 {
            if self.settings.mac() {
                self.canvas.surface(pill, pill.h() / 2., &self.look);
            } else {
                self.island(pill);
            }
        }
        // The song may wear the colour of its cover: text turns light or dark to stay readable on it.
        let mut look = look.clone();
        if (alone || !busy && worn.is_some()) && self.settings.pill_colour && self.tint.is_some() && out > 0.02 {
            let c = self.tint_now;
            let round = self.round_of(pill);
            self.canvas.fill(pill, alpha(c, 0.92), round);
            let light = 0.299 * c.r + 0.587 * c.g + 0.114 * c.b < 0.6;
            look.text = if light { rgb(0xFFFFFF, 1.) } else { rgb(0x101010, 1.) };
            look.dim = alpha(look.text, 0.72);
            // The bars and the line of the song carry the stronger colour.
            let strong = |x: f32| if light { (x * 3.2).min(1.) } else { x * 0.55 };
            look.accent = Color { r: strong(c.r), g: strong(c.g), b: strong(c.b), a: 1. };
        }
        let look = &look;
        if out > 0.02 {
            self.under(pill, Act::Pill);
        }
        let inner = place.inset(12., 0.);
        self.canvas.push(rect(place.l + 2., top, place.r - 2., bottom));
        let all = self.settings.pill_all;
        // Nothing of it is drawn when it is gone.
        if out <= 0.02 {
        } else if let Some((note, _, copied)) = self.note.clone().filter(|_| all) {
            // A notification that just came in: who it is from and what it says, or the login code in it.
            let cy = (pill.t + pill.b) / 2.;
            let tile = rect(inner.l - 5., cy - 13., inner.l + 21., cy + 13.);
            self.canvas.fill(tile, alpha(look.accent, 0.22), if look.radius == 0. { 0. } else { 6. });
            self.canvas.icon(if note.code.is_empty() { 0xE8BD } else { 0xE72E }, tile, 13., look.accent_text);
            let x = tile.r + 10.;
            if note.code.is_empty() {
                let from = if note.app.is_empty() { note.title.clone() } else { note.app.clone() };
                let says = if note.app.is_empty() { note.body.clone() } else { format!("{}  {}", note.title, note.body) };
                let w = self.canvas.measure(&from, Font::Strong).min((inner.r - x) * 0.4);
                self.canvas.text(&from, rect(x, pill.t, x + w + 1., pill.b), Font::Strong, look.text);
                self.canvas.text(&says, rect(x + w + 9., pill.t, inner.r, pill.b), Font::Small, look.dim);
            } else {
                let code = crate::words::with("Code {}", &[&note.code]);
                let w = self.canvas.measure(&code, Font::Strong);
                self.canvas.text(&code, rect(x, pill.t, x + w + 1., pill.b), Font::Strong, look.text);
                self.canvas.text_in(if copied { "copied" } else { "press to copy" }, rect(x + w + 9., pill.t, inner.r, pill.b), Font::Small, look.dim, Align::Right, false);
            }
        } else if let Some(end) = crate::timer::end().filter(|_| all) {
            let left = end.saturating_sub(ticks()).div_ceil(1000);
            self.canvas.circle(dot(inner.l + 6., (pill.t + pill.b) / 2.), 4., alpha(look.text, 0.7));
            let clock_w = self.canvas.measure("00:00", Font::Strong);
            self.canvas.text("Timer", rect(inner.l + 18., pill.t, inner.r - clock_w - 8., pill.b), Font::Strong, look.text);
            self.canvas.text_in(&crate::timer::said(left), rect(inner.r - 80., pill.t, inner.r, pill.b), Font::Strong, look.text, Align::Right, false);
        } else if all && crate::timer::rang() {
            self.canvas.circle(dot(inner.l + 6., (pill.t + pill.b) / 2.), 4., look.danger);
            self.canvas.text("Timer finished", rect(inner.l + 18., pill.t, inner.r, pill.b), Font::Strong, look.text);
        } else if let Some(song) = worn {
            let cy = (pill.t + pill.b) / 2.;
            // The cover rounds with the pill: the same room at the start, above and below, and its corner is the
            // pill's corner less that room. In a fully round pill it is a circle.
            let room = 4.;
            let side = pill.h() - 2. * room;
            let round = crate::rules::inner(self.round_of(pill), room);
            let tile = rect(pill.l + room, cy - side / 2., pill.l + room + side, cy + side / 2.);
            if self.cover_bitmap.is_none() && !self.cover.pixels.is_empty() {
                self.cover_bitmap = self.canvas.bitmap(&self.cover);
            }
            if let Some(cover) = &self.cover_bitmap {
                // The cover fills its shape: what does not fit is cut off at the sides, as on a record sleeve.
                self.canvas.picture(cover, tile, round, 1.);
            } else if busy {
                // Sound from a browser comes without a cover: a tile in the look's own colour stands in.
                self.canvas.fill(tile, alpha(look.accent, 0.22), round);
                self.canvas.icon(0xE8D6, tile, 13., look.accent_text);
            }
            // The sign of the program that plays, small, on the corner of the cover.
            let source = self.sign_of_source();
            if let Some(sign) = self.icon(&source).filter(|_| self.shows_player()) {
                self.canvas.image(&sign, rect(tile.r - 9., tile.b - 9., tile.r + 5., tile.b + 5.), 1.);
            }
            let x = tile.r + 12.;
            let end = inner.r - 22.;
            // Arabic and Hebrew names start from the right, so they sit against the right end of their room.
            let from_right = |t: &str| t.chars().find(|c| c.is_alphabetic()).is_some_and(|c| ('\u{0590}'..='\u{08FF}').contains(&c) || ('\u{FB1D}'..='\u{FEFC}').contains(&c));
            let said = (1. - small * 1.6).max(0.);
            if said <= 0. || end - x < 24. {
            } else {
                let full = self.canvas.measure(&song.title, Font::Strong);
                let room = if song.artist.is_empty() { end - 6. - x } else { full.min((end - x) * 0.64) };
                let ink = fade(look.text, said);
                if full > room + 2. && song.playing && small <= 0. && !rules::still() {
                    // A name too long for its room travels: it rests, glides to its end, rests, and glides back.
                    let (way, pace) = (full - room, 26.);
                    let (rest, go) = (2600., way / pace * 1000.);
                    let at = (ticks() % (2. * (rest + go)) as u64) as f32;
                    let part = if at < rest { 0. } else if at < rest + go { (at - rest) / go } else if at < 2. * rest + go { 1. } else { 1. - (at - 2. * rest - go) / go };
                    let part = if from_right(&song.title) { 1. - part } else { part };
                    self.canvas.push(rect(x, pill.t, x + room, pill.b));
                    self.canvas.text(&song.title, rect(x - way * part, pill.t, x - way * part + full + 4., pill.b), Font::Strong, ink);
                    self.canvas.pop();
                    self.runs = true;
                } else if song.artist.is_empty() {
                    self.canvas.text_in(&song.title, rect(x, pill.t, x + room, pill.b), Font::Strong, ink, if from_right(&song.title) { Align::Right } else { Align::Left }, false);
                } else {
                    self.canvas.text(&song.title, rect(x, pill.t, x + room + 1., pill.b), Font::Strong, ink);
                }
                if !song.artist.is_empty() {
                    self.canvas.text(&song.artist, rect(x + room + 9., pill.t, end - 6., pill.b), Font::Small, fade(look.dim, said));
                }
            }
            if song.playing {
                // Four bars that swell and sink around the middle line, each at its own pace.
                let time = ticks() as f32 / 1000.;
                for k in 0..4 {
                    let swing = ((time * (5.2 + k as f32 * 1.3) + k as f32 * 1.9).sin() * 0.5 + 0.5) * ((time * 2.1 + k as f32).cos() * 0.25 + 0.75);
                    let half = 2. + swing * 6.;
                    let bx = end + k as f32 * 5.;
                    self.canvas.fill(rect(bx, cy - half, bx + 3., cy + half), look.accent, if look.radius == 0. { 0. } else { 1.5 });
                }
            } else {
                // Stopped: the sign says what a press does.
                self.canvas.icon(0xE768, rect(end - 2., pill.t, end + 20., pill.b), 11., look.text);
            }
            sign = Some(rect(end - 6., pill.t, pill.r, pill.b));
        }
        self.canvas.pop();
        self.canvas.sized(0., 0., 1.);
        if busy {
            // The sign's own place lies over the pill's, so it is found first.
            if let Some(sign) = sign {
                zones.push((sign, Act::Play));
            }
            zones.push((pill, Act::Pill));
        }
        self.pill = self.canvas.flip(pill); // where it is on the screen

        self.zones = zones;
        self.canvas.end();
    }

    // ---------------------------------------------------------------- the mouse

    fn at(&self, l: LPARAM) -> Option<Act> {
        let scale = self.canvas.scale();
        let p = dot(self.canvas.flip_x((l.0 & 0xFFFF) as i16 as f32 / scale), (l.0 >> 16 & 0xFFFF) as i16 as f32 / scale);
        self.zones.iter().find(|(r, _)| r.has(p)).map(|z| z.1)
    }

    fn click(&mut self, act: Act) {
        // A press anywhere else on the bar sends the menu away.
        if act != Act::Start {
            crate::find::close();
        }
        match act {
            Act::Start => crate::find::toggle(),
            Act::Task(i) => {
                self.peek_hide();
                // Not again for this rest of the mouse.
                self.peek_rested = ticks() + 3_600_000;
                let Some(t) = self.tasks.get(i).cloned() else { return };
                self.front = tasks::front(); // the bar never comes to the front itself, so this is the window in use
                if t.windows.is_empty() {
                    crate::tasks::launch(&t);
                } else if tasks::press(&t, None) {
                    // Several, and one of them is in front: their pictures, at the next look.
                    self.peek_rested = 1;
                }
            }
            Act::Card if self.note.is_none() => crate::timer::stop(),
            Act::Pill | Act::Card if self.note.is_some() && (matches!(act, Act::Card) || self.settings.pill_all) => {
                // A press copies the code and keeps it a moment longer; without a code it puts the notification away.
                match &mut self.note {
                    Some((note, until, copied)) if !note.code.is_empty() && !*copied => {
                        crate::find::copy(&note.code);
                        (*until, *copied) = (ticks() + 4000, true);
                        self.card_copied = ticks();
                        crate::beat::on(self.hwnd, 4);
                    }
                    _ => self.note = None,
                }
            }
            Act::Play => {
                if self.song.is_some() {
                    _ = self.keys.send(Key::PlayPause);
                }
            }
            Act::Pill => {
                // A press on the pill opens the large panel under it; the same press again closes it.
                if self.panel_open {
                    self.panel_hide();
                } else {
                    self.panel_show();
                }
            }
            Act::Card => {}
            Act::Meters => crate::sheet::toggle_at(3, self.spot(act)),
            Act::Widget(i) => match self.widgets().get(i).map(|w| w.3) {
                Some("todo" | "shelf") => {
                    if self.panel_open {
                        self.held = false;
                        self.panel_hide();
                    } else if ticks().saturating_sub(self.shut_at) < 500 {
                        // This very press already closed it (seen as a press outside): it does not open it again.
                    } else {
                        self.panel_show();
                        self.held = true;
                    }
                }
                Some("bin") => _ = open("shell:RecycleBinFolder", ""),
                Some("date" | "hijri" | "year") => crate::sheet::toggle_at(1, self.spot(act)),
                Some("screen") => crate::sheet::toggle_at(4, self.spot(act)),
                Some("moon" | "sun") => crate::sheet::toggle_at(5, self.spot(act)),
                Some("awake") => self.keep_awake(false),
                Some("keyboard") => crate::system::next_keyboard(),
                _ => {}
            },
            Act::Desktop(n) => crate::system::go_desktop(self.desktops.0, n),
            Act::Tray => crate::sheet::toggle_at(2, self.spot(act)),
            Act::Status => crate::sheet::toggle_at(0, self.spot(act)),
            Act::Clock => crate::sheet::toggle_at(1, self.spot(act)),
        }
        self.redraw();
    }

    /// The lines about Dockt itself, on the bar and on the notch.
    fn general(&self, notch: bool) -> Vec<crate::menu::Line> {
        use crate::menu::{line, rule};
        let mut lines = vec![line(219, 0xE771, "Customize Dockt")];
        if notch {
            lines.push(line(297, 0xE70F, "Arrange the notch"));
        }
        let mut awake = line(218, 0xE708, "Keep awake");
        awake.on = self.awake;
        lines.push(awake);
        if notch && !lists::read(lists::SHELF).is_empty() {
            lines.push(line(296, 0xE8B7, "Shelf"));
        }
        lines.push(line(217, 0xE9D9, "Task Manager"));
        lines.push(crate::menu::stay(216, 0xE895, "Check for updates"));
        lines.push(rule());
        lines.push(line(RESTART, 0xE72C, "Restart Dockt"));
        lines.push(line(QUIT, 0xE7E8, "Quit Dockt"));
        lines
    }

    fn menu(&mut self, act: Option<Act>) {
        use crate::menu::{line, rule};
        let mut lines = Vec::new();
        match act {
            Some(Act::Task(i)) if i < self.tasks.len() => {
                let t = &self.tasks[i];
                lines.push(line(300, 0xE8A7, if t.windows.is_empty() { "Open" } else { "New window" }));
                if !t.windows.is_empty() {
                    lines.push(line(301, 0xE8BB, if t.windows.len() > 1 { "Close all windows" } else { "Close window" }));
                }
            }
            Some(Act::Pill) => {
                if self.song.is_some() {
                    lines.push(line(310, 0xE892, "Previous"));
                    lines.push(line(311, if self.song.as_ref().is_some_and(|s| s.playing) { 0xE769 } else { 0xE768 }, if self.song.as_ref().is_some_and(|s| s.playing) { "Pause" } else { "Play" }));
                    lines.push(line(312, 0xE893, "Next"));
                    lines.push(rule());
                }
                for (n, long) in crate::timer::quick().into_iter().enumerate() {
                    lines.push(line(320 + n, 0xE916, &if long % 60_000 == 0 { crate::words::count("Timer for {} minutes", long / 60_000) } else { crate::words::with("Timer for {}", &[&crate::timer::said(long / 1000)]) }));
                }
                if crate::timer::end().is_some() {
                    lines.push(line(329, 0xE71A, "Stop the timer"));
                }
            }
            _ => {
                lines = self.general(false);
            }
        }
        self.menu_for = act;
        crate::notch::close();
        crate::menu::show(self.hwnd, WM_MENU, lines, !self.settings.top);
    }

    /// Where on the screen the middle of the pressed thing is, so that its panel opens right under it. 0: not known.
    fn spot(&self, act: Act) -> isize {
        let Some(zone) = self.zones.iter().find(|z| z.1 == act).map(|z| self.canvas.flip(z.0)) else { return 0 };
        let mut bar = RECT::default();
        unsafe { _ = GetWindowRect(self.hwnd, &mut bar) };
        (bar.left as f32 + (zone.l + zone.r) / 2. * self.canvas.scale()) as isize
    }

    fn choose(&mut self, id: usize, act: Option<Act>) {
        let task = match act {
            Some(Act::Task(i)) => self.tasks.get(i).cloned(),
            _ => None,
        };
        match id {
            100..200 if id - 100 < STYLES.len() => self.settings.look = id - 100,
            200 => self.settings.dark = None,
            201 => self.settings.dark = Some(false),
            202 => self.settings.dark = Some(true),
            208 => {
                self.settings.win_key = !self.settings.win_key;
                crate::switch::set_win(self.settings.win_key);
            }
            209 => {
                self.settings.alt_tab = !self.settings.alt_tab;
                crate::switch::set_on(self.settings.alt_tab);
            }
            210 => self.settings.top = !self.settings.top,
            211 => self.settings.meters = !self.settings.meters,
            212 => self.settings.seconds = !self.settings.seconds,
            213 => self.settings.replace = !self.settings.replace,
            214 => start_with_windows(!starts_with_windows()),
            215 => self.settings.tests = !self.settings.tests,
            216 => {
                self.update = "Checking for updates...".into();
                update::stands(update::Stand::Looking);
                crate::menu::change(216, 0xE895, "Checking for updates...", true);
                update::look(Win::of(self.hwnd), WM_UPDATE, self.settings.tests, true);
            }
            217 => _ = open("taskmgr.exe", ""),
            218 => self.keep_awake(!self.awake),
            220 => taskbar::glimpse(),
            219 => crate::edit::open(),
            241..260 if id - 241 < WORLD.len() => {
                self.settings.world = WORLD[id - 241].0.into();
                if !self.settings.has("world") {
                    self.settings.more.push("world".into());
                }
            }
            260..290 if id - 260 < MORE.len() => {
                let name = MORE[id - 260].0;
                let on = !self.settings.has(name);
                self.settings.turn(name, on);
            }
            296 => {
                self.wants();
                self.panel_show();
                self.held = true;
            }
            297 => crate::notch::arrange(),
            RESTART => _ = open(own_path(), ""),
            QUIT => unsafe { _ = PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) },
            300 => {
                if let Some(t) = task {
                    crate::tasks::launch(&t);
                }
            }
            301 => {
                for w in task.map(|t| t.windows).unwrap_or_default() {
                    tasks::close(w);
                }
            }
            310 => _ = self.keys.send(Key::Previous),
            311 => _ = self.keys.send(Key::PlayPause),
            312 => _ = self.keys.send(Key::Next),
            320..326 => _ = crate::timer::quick().get(id - 320).map(|q| crate::timer::start(*q)),
            329 => crate::timer::stop(),
            _ => return,
        }
        if (100..216).contains(&id) || (220..290).contains(&id) {
            self.settings.save();
            self.wants();
            _ = self.towns.send(self.settings.town.clone());
            self.read_look();
            self.taskbar();
            self.place();
        }
        self.redraw();
    }

    /// Keeps the PC and its screen from sleeping, or lets them again.
    fn keep_awake(&mut self, on: bool) {
        use windows::Win32::System::Power::*;
        (self.awake, self.awake_until) = (on, 0);
        unsafe { SetThreadExecutionState(if on { ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED } else { ES_CONTINUOUS }) };
    }

    /// Opens the panel under the pill, or tells it what changed.
    /// Which program the song comes from, for its sign: Spotify, a browser, whatever plays. In a browser the name of
    /// the site is read off the title of its window, at this moment only; nothing of it is kept.
    /// The picture that stands for where the song plays: the site's when it is known and has come, else the program's.
    /// Whether the small sign of the player stands on the cover: only when asked for, and never a browser's.
    fn shows_player(&self) -> bool {
        let from = self.source.to_lowercase();
        let browser = ["brave", "chrome", "msedge", "firefox", "opera", "vivaldi", "arc.exe", "zen.exe", "edge"].iter().any(|b| from.contains(b));
        self.settings.player_sign && !browser
    }

    fn sign_of_source(&self) -> String {
        if self.pictures.get(&self.site_sign).is_some_and(|p| !p.pixels.is_empty()) { self.site_sign.clone() } else { self.source.clone() }
    }

    fn find_source(&mut self) {
        (self.source, self.site, self.site_sign) = (String::new(), String::new(), String::new());
        let Some(song) = &self.song else { return };
        if song.source.is_empty() {
            return;
        }
        let id = song.source.to_lowercase();
        let task = self.tasks.iter().find(|t| t.key.ends_with(&id) || t.path.to_lowercase().ends_with(&id) || t.path.to_lowercase().ends_with(&format!("\\{id}")));
        self.source = match task {
            Some(t) => t.path.clone(),
            None => format!("shell:AppsFolder\\{}", song.source),
        };
        crate::cards::played(&self.source);
        if let Some(t) = task {
            let title = song.title.to_lowercase();
            let titles: Vec<String> = t.windows.iter().map(|&w| tasks::title_of(HWND(w as *mut _))).collect();
            let window = titles.iter().find(|w| w.to_lowercase().contains(&title)).or(titles.first());
            if let Some(window) = window {
                const SITES: [(&str, &str); 10] = [("YouTube Music", "music.youtube.com"), ("YouTube", "www.youtube.com"), ("SoundCloud", "soundcloud.com"), ("Spotify", "open.spotify.com"), ("Apple Music", "music.apple.com"), ("Anghami", "play.anghami.com"), ("Deezer", "www.deezer.com"), ("Twitch", "www.twitch.tv"), ("Netflix", "www.netflix.com"), ("Bandcamp", "bandcamp.com")];
                if let Some(&(name, place)) = SITES.iter().find(|s| window.contains(s.0)) {
                    self.site = name.to_string();
                    // The site's own sign stands in for the browser's, once it has come.
                    self.site_sign = format!("site:{place}");
                    if !self.pictures.contains_key(&self.site_sign) {
                        self.pictures.insert(self.site_sign.clone(), Picture::default());
                        tasks::want_site(Win::of(self.hwnd), WM_ICON, self.site_sign.clone(), place);
                    }
                }
            }
        }
        if !self.pictures.contains_key(&self.source) {
            self.pictures.insert(self.source.clone(), Picture::default());
            tasks::want_icons(Win::of(self.hwnd), WM_ICON, vec![self.source.clone()], (32. * self.canvas.scale()).round() as i32);
        }
    }

}

/// While the panel of the pill is open, and only then, every press of a mouse button is heard: asking four times a
/// second whether a button is down misses a quick press when another program asked first.
/// How light the desktop is behind the Mac bar, as the bits of a number between 0 and 1.
static BEHIND: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

fn mouse_heard(on: bool) {
    static HEARD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if HEARD.swap(on, std::sync::atomic::Ordering::Relaxed) != on {
        crate::switch::presses(on);
    }
}

impl Bar {
    fn panel_show(&mut self) {
        let mut r = RECT::default();
        unsafe { _ = GetWindowRect(self.hwnd, &mut r) }
        let s = self.canvas.scale();
        // The notch has pages for everything else: under it only the shelf opens.
        let shelf = self.settings.notched();
        let notch = crate::notch::home().filter(|_| shelf).map(|r| [r.left, r.top, r.right, r.bottom]);
        let pill = notch.unwrap_or([r.left + (self.pill.l * s) as i32, r.top + (self.pill.t * s) as i32, r.left + (self.pill.r * s) as i32, r.top + (self.pill.b * s) as i32]);
        let cover = (!self.panel_cover).then(|| self.cover.clone());
        self.panel_cover = true;
        let source = self.pictures.get(&self.sign_of_source()).filter(|p| !p.pixels.is_empty() && self.shows_player()).cloned();
        crate::panel::show(self.panel, crate::panel::About { song: self.song.clone(), cover, timer: crate::timer::end(), pill, top: self.settings.top || shelf, source, site: self.site.clone(), shelf });
        if !self.panel_open {
            // The press that opens it never counts as a press elsewhere.
            self.rested = ticks();
        }
        self.panel_open = true;
        mouse_heard(true);
        self.peek_hide();
    }

    fn panel_hide(&mut self) {
        if self.panel_open {
            crate::panel::hide(self.panel);
            self.panel_open = false;
            mouse_heard(false);
        }
    }

    /// Four times a second: the panel opens when the mouse has rested on the pill, and closes when it has left both.
    fn panel_watch(&mut self) {
        unsafe {
            let mut at = POINT::default();
            _ = GetCursorPos(&mut at);
            let mut bar = RECT::default();
            _ = GetWindowRect(self.hwnd, &mut bar);
            let s = self.canvas.scale();
            let on_pill = self.busy && at.y >= bar.top && at.y < bar.bottom && (at.x - bar.left) as f32 >= self.pill.l * s && ((at.x - bar.left) as f32) < self.pill.r * s;
            let mut panel = RECT::default();
            _ = GetWindowRect(self.panel.hwnd(), &mut panel);
            // The strip between the pill and the panel counts too, or the panel would close on the way to it.
            let on_panel = self.panel_open && at.x >= panel.left && at.x < panel.right && at.y >= panel.top.min(bar.top) && at.y < panel.bottom.max(bar.bottom);
            // The panel opens by a press on the pill, and closes by a press anywhere else.
            let _ = on_pill;
            // Down now, or pressed and let go since the last look: a quick press is not missed between two looks.
            let pressed = [1, 2].iter().any(|&b| windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(b) as u16 & 0x8001 != 0);
            // And every press since the last look, as Windows itself told of it: the quickest one too.
            let pressed = crate::switch::PRESSED.swap(false, std::sync::atomic::Ordering::Relaxed) || pressed;
            // The press that opened it does not count: only one made after it has been open a moment.
            if !self.panel_open {
                self.rested = ticks();
                mouse_heard(false);
            }
            // Another picture on the desktop: the clear Mac bar may need its words in the other colour.
            if self.settings.mac() && !self.settings.notched() && (self.behind() - f32::from_bits(BEHIND.load(std::sync::atomic::Ordering::Relaxed))).abs() > 0.02 {
                self.read_look();
            }
            // A press on a pill with a panel of its own is no press elsewhere: that panel takes the place of this one.
            let takes = at.y >= bar.top && at.y < bar.bottom && matches!(self.hot, Some(Act::Meters | Act::Tray | Act::Status | Act::Clock | Act::Widget(_)));
            if self.panel_open && pressed && !on_pill && !on_panel && !takes && ticks() - self.rested > 500 {
                self.held = false;
                self.panel_hide();
                self.shut_at = ticks();
            }
        }
    }

    fn state(&self) {
        let mut r = RECT::default();
        unsafe { _ = GetWindowRect(self.hwnd, &mut r) }
        let scale = self.canvas.scale();
        let mut out = format!("version {}\r\nbar {} {} {} {}\r\ntaskbar away={} showing={}\r\nlook {}\r\nfront {}\r\n", crate::VERSION, r.left, r.top, r.right, r.bottom, taskbar::away() as u8, taskbar::showing() as u8, self.settings.style().name, self.front);
        if let Some((note, _, _)) = &self.note {
            // Only Dockt's own notes are named: those of other programs are private.
            out += &format!("note {}\r\n", if note.app == "Dockt" { note.title.as_str() } else { "other" });
        }
        for (zone, act) in &self.zones {
            let zone = self.canvas.flip(*zone);
            let (x, y) = (r.left + ((zone.l + zone.r) / 2. * scale) as i32, r.top + ((zone.t + zone.b) / 2. * scale) as i32);
            match act {
                Act::Task(i) => out += &format!("task {x} {y} {} {}\r\n", self.tasks[*i].windows.len(), self.tasks[*i].name),
                other => out += &format!("zone {x} {y} {other:?}\r\n"),
            }
        }
        for (i, (_, name, value, which)) in self.widgets().iter().enumerate() {
            out += &format!("widget {i} {which} {name} {value}\r\n");
        }
        out += &format!("weather {:?}\r\nrate {:?}\r\nnote {}\r\n", self.weather, self.rate, self.note.is_some());
        out += &format!("now cpu={} ram={} volume={:?} online={}\r\n", self.now.processor, self.now.memory, self.now.volume, self.now.online as u8);
        out += &format!("song {:?}\r\ntimer {}\r\npanel {}\r\npeek {}\r\n", self.song, crate::timer::end().is_some() as u8, self.panel_open as u8, self.peeked.map_or(0, |i| self.tasks.get(i).map_or(0, |t| t.windows.len())));
        out += &format!("pill {}\r\n", self.zones.iter().filter(|z| matches!(z.1, Act::Pill | Act::Play)).map(|z| z.0.w() as i32).max().unwrap_or(0));
        out += &crate::tile::told();
        _ = std::fs::write(join(&folder(), "state.txt"), out);
    }
}

/// The list of the windows is looked through again when this timer is over; when that is, and until when Windows is
/// moving a window (0: it is not).
const LOOK_AGAIN: usize = 71;
static AGAIN_AT: AtomicU64 = AtomicU64::new(0);
static MOVES_UNTIL: AtomicU64 = AtomicU64::new(0);

/// Windows says that something happened to a window. For one that is put away or made large it WAITS for the answer
/// before it moves it, so nothing is done here but to say where its icon stands. Everything else comes after the movement.
fn told_of_window(hwnd: HWND, w: WPARAM, l: LPARAM) -> LRESULT {
    const MOVES: usize = 5;
    const OPENED: usize = 1;
    const CLOSED: usize = 2;
    const FRONT: usize = 4;
    let now = ticks();
    let what = w.0 & 0x7FFF;
    // A program flashes its sign: it wants to be looked at.
    if w.0 == 0x8006 {
        crate::dock::calls(l.0);
        return LRESULT(0);
    }
    let mut answer = 0;
    let wait = match what {
        MOVES => {
            MOVES_UNTIL.store(now + 340, Ordering::Relaxed);
            #[repr(C)]
            struct Info {
                window: HWND,
                small: RECT,
            }
            if l.0 != 0 {
                let info = unsafe { &mut *(l.0 as *mut Info) };
                if let Some(at) = crate::dock::stands(info.window.0 as isize) {
                    info.small = RECT { left: at[0] as i32, top: at[1] as i32, right: at[2] as i32, bottom: at[3] as i32 };
                    answer = 1;
                }
            }
            340
        }
        OPENED | CLOSED | FRONT => 30,
        _ => 200,
    };
    let at = (now + wait).max(MOVES_UNTIL.load(Ordering::Relaxed));
    let set = AGAIN_AT.load(Ordering::Relaxed);
    if set == 0 || at < set || what == MOVES {
        AGAIN_AT.store(at, Ordering::Relaxed);
        unsafe { SetTimer(Some(hwnd), LOOK_AGAIN, (at - now).max(10) as u32, None) };
    }
    LRESULT(answer)
}

static BORN: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
const DESKTOP_AGAIN: usize = 77;

/// What Windows' desktop forgets when it ends and starts again: that its taskbar is away, which strips of the screen are
/// ours, and the moving wallpaper that lay in it.
fn desktop_again() {
    with(|b| {
        // Also the first time it comes, where Dockt stood alone until now.
        b.taskbar();
        b.unplace();
        b.place();
    });
    crate::dock::again();
    crate::second::again();
    crate::live::read();
}

unsafe extern "system" fn handle(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_TIMER if w.0 == crate::look::WARM => {
                _ = InvalidateRect(Some(hwnd), None, false);
                _ = UpdateWindow(hwnd);
            }
            WM_PAINT => {
                if with(|b| b.paint()).is_none() {
                    crate::look::later(hwnd);
                }
                _ = ValidateRect(Some(hwnd), None);
            }
            WM_TASKS => {
                let tasks = take::<Vec<tasks::Task>>(l);
                with(|b| b.refreshed(*tasks));
            }
            WM_TIMER if w.0 == DESKTOP_AGAIN => {
                _ = KillTimer(Some(hwnd), DESKTOP_AGAIN);
                desktop_again();
            }
            WM_TIMER if w.0 == LOOK_AGAIN => {
                _ = KillTimer(Some(hwnd), LOOK_AGAIN);
                AGAIN_AT.store(0, Ordering::Relaxed);
                with(|b| b.refresh());
            }
            WM_TIMER if w.0 == 2 => {
                // The small movements under the mouse: a few quick pictures, then rest.
                with(|b| {
                    if ticks() - b.warm > 160 {
                        crate::beat::off(hwnd, 2);
                        b.cold = None;
                    }
                    b.redraw();
                });
            }
            WM_TIMER if w.0 == 4 => {
                // The pill comes or goes.
                with(|b| {
                    // Widgets on their way to a new place: quick first, soft at the end, the same at every refresh rate.
                    let passed = ticks().saturating_sub(b.slide_at).min(100) as f32;
                    b.slide_at = ticks();
                    b.slide.retain(|_, by| {
                        *by *= 0.74f32.powf(passed / 16.7);
                        by.abs() > 0.3
                    });
                    if b.full_screen && b.fade_out && !b.leaving && ticks().saturating_sub(b.fade_from) as f32 >= rules::LEAVE && IsWindowVisible(hwnd).as_bool() {
                        _ = ShowWindow(hwnd, SW_HIDE);
                    }
                    // The card's parts come one after another, and a copied code goes on moving for a while.
                    let still = (b.small == 0. || b.small == 1.) && b.slide.is_empty();
                    let worn = b.tint.is_none_or(|t| (b.tint_now.r - t.r).abs() + (b.tint_now.g - t.g).abs() + (b.tint_now.b - t.b).abs() <= 0.01);
                    if still && worn && ticks() - b.woke > 300 && ticks() - b.card_woke > 300 && ticks().saturating_sub(b.card_shown) > 900 && ticks().saturating_sub(b.card_copied) > 1700 {
                        crate::beat::off(hwnd, 4);
                    }
                    b.redraw();
                });
            }
            WM_TIMER if w.0 == 3 => {
                // The bars beside a song that plays.
                with(|b| {
                    if b.song.as_ref().is_some_and(|s| s.playing) && crate::timer::end().is_none() && !b.full_screen {
                        // A travelling name is drawn at every frame; the bars alone need far fewer.
                        let runs = std::mem::take(&mut b.runs);
                        if runs != b.fast {
                            b.fast = runs;
                            SetTimer(Some(hwnd), 3, if runs { 16 } else { 70 }, None);
                        }
                        b.redraw();
                    } else {
                        _ = KillTimer(Some(hwnd), 3);
                    }
                });
            }
            WM_TIMER => {
                with(|b| {
                    b.beat += 1;
                    if b.beat % 16 == 0 {
                        crate::look::rest();
                    }
                    if b.beat % 4 == 0 {
                        crate::look::revive(false);
                    }
                    b.full();
                    // Windows can forget the strip the bar keeps (its shell started anew, the PC slept, the bar was there
                    // first): then windows would lie under the bar, so the strip is asked for again.
                    // Showing the desktop (Windows+D) puts the desktop above everything: the bar comes back above it.
                    if b.beat % 4 == 0 && !b.aside && !b.leaving && !b.full_screen && IsWindowVisible(b.hwnd).as_bool() {
                        let mut own = RECT::default();
                        _ = GetWindowRect(b.hwnd, &mut own);
                        if tasks::desktop_over(own.right - 30, (own.top + own.bottom) / 2) {
                            _ = SetWindowPos(b.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                        }
                    }
                    if b.beat % 12 == 0 && b.registered && !b.aside && !b.leaving && IsWindowVisible(b.hwnd).as_bool() {
                        let (mut area, mut own) = (RECT::default(), RECT::default());
                        _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut area as *mut _ as *mut _), Default::default());
                        _ = GetWindowRect(b.hwnd, &mut own);
                        if (b.settings.top && area.top < own.bottom - 2) || (!b.settings.top && area.bottom > own.top + 2) {
                            b.unplace();
                            b.place();
                        }
                    }
                    // While the taskbar of Windows is out for its icons, the bar makes room for it.
                    let out = taskbar::glimpsing();
                    if out != b.aside {
                        b.aside = out;
                        crate::dock::give_way(b.full_screen, out);
                        _ = ShowWindow(hwnd, if out || b.full_screen { SW_HIDE } else { SW_SHOWNOACTIVATE });
                        if !out {
                            taskbar::keep_hidden();
                        }
                    }
                    b.panel_watch();
                    b.peek_watch();
                    // Another window in front, or Windows+Space: the keyboard writes another language now.
                    if b.settings.uses("keyboard") {
                        let now = crate::system::keyboard();
                        if now != b.keyboard {
                            b.keyboard = now;
                            b.redraw();
                        }
                    }
                    if b.settings.uses("desktops") {
                        let now = crate::system::desktops();
                        if now != b.desktops {
                            b.desktops = now;
                            b.redraw();
                        }
                    }
                    if b.beat % 4 == 0 {
                        told_now();
                        alarms();
                        // On a battery that is to be spared nothing moves on the desktop, and none is seen while the PC is locked.
                        crate::live::rest(b.full_screen || crate::system::saves() || tasks::locked());
                    }
                    // Another program made its style universal, or its language was chosen: Dockt takes it too.
                    if b.beat % 4 == 0 {
                        if b.settings.take_language() {
                            _ = PostMessageW(Some(hwnd), WM_READ, WPARAM(0), LPARAM(0));
                        }
                        let written = crate::kit::written();
                        if written != b.kit_written {
                            b.kit_written = written;
                            if b.settings.take() {
                                _ = PostMessageW(Some(hwnd), WM_READ, WPARAM(0), LPARAM(0));
                            } else if written == 0 {
                                b.settings.tell();
                                b.kit_written = crate::kit::written();
                            }
                        }
                    }
                    let playing = b.song.as_ref().is_some_and(|s| s.playing);
                    if b.beat % 4 == 0 {
                        taskbar::keep_hidden();
                        if crate::timer::due() {
                            if b.panel_open {
                                b.panel_show();
                            }
                            crate::system::ring(b.settings.ring);
                            // The small notch says it itself. Open, it shows other things, and so does the bar's place on a page.
                            let note = crate::notes::ours(crate::words::said("Time is up").into_owned(), crate::timer::said(crate::timer::whole() / 1000));
                            if crate::notch::opened() {
                                crate::toast::made(note);
                            }
                        }
                        if b.awake_until > 0 && ticks() >= b.awake_until {
                            b.keep_awake(false);
                        }
                        b.redraw();
                    } else if playing {
                        SetTimer(Some(hwnd), 3, 70, None);
                        b.fast = false; // in case it was stopped for a timer or a film
                    }
                    if b.beat % 8 == 0 && ticks() > MOVES_UNTIL.load(Ordering::Relaxed) {
                        b.refresh();
                    }
                    // An OLED screen is spared: what is still moves a little, and dims when the PC is left alone.
                    let care = if b.settings.oled { care() } else { ((0., 0.), 1.) };
                    if care != b.care {
                        b.care = care;
                        crate::dock::care(care);
                        b.redraw();
                    }
                    // Once a minute: was the mouse or the keyboard used in it? Then it counts as time at the screen.
                    if b.beat % 240 == 0 {
                        let mut last = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
                        let used = GetLastInputInfo(&mut last).as_bool() && windows::Win32::System::SystemInformation::GetTickCount().wrapping_sub(last.dwTime) < 60_000;
                        let (today, minutes) = screen_read();
                        b.screen = (today, minutes + used as u32);
                        if used {
                            crate::usage::note();
                        }
                        _ = std::fs::write(join(&folder(), "screen.txt"), format!("{} {}", b.screen.0, b.screen.1));
                    }
                    // A new picture on the desktop: glass shows what is behind it, so it is drawn anew.
                    if b.beat % 8 == 0 && b.look.glass && b.look.shape != Shape::Clear {
                        let seen = crate::glass::wall_of(match b.look.back { 3 => crate::glass::CLEAR, DROP => crate::glass::SOFT, _ => crate::glass::FAR }).0;
                        if seen != b.wall_seen {
                            b.wall_seen = seen;
                            b.redraw();
                            crate::dock::read();
                        }
                    }
                    if b.beat % 7200 == 0 && std::env::var("DOCKT_QUIET").is_err() {
                        update::look(Win::of(b.hwnd), WM_UPDATE, b.settings.tests, false);
                    }
                    // Every two minutes the keys are watched anew.
                    if b.beat % 480 == 0 {
                        crate::switch::watch_again();
                    }
                    // An installed copy: the setup's task has put a newer program in place. It takes over at once.
                    if b.beat % 20 == 0 && update::installed() && update::replaced() {
                        // Once only: a slow machine may need longer than this to bring the new one up.
                        static ASKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
                        if !ASKED.swap(true, std::sync::atomic::Ordering::Relaxed) {
                            open(own_path(), "");
                        }
                    }
                });
            }
            WM_LBUTTONDOWN => {
                with(|b| {
                    if let Some(act) = b.at(l)
                        && let Some(which) = b.piece_of(act)
                        && let Some(r) = b.spots.iter().find(|s| s.1 == which).map(|s| s.0)
                    {
                        let x = b.canvas.flip_x((l.0 & 0xFFFF) as i16 as f32 / b.canvas.scale());
                        b.grab = Some((which, x, x - r.l));
                        b.carrying = false;
                        b.canvas.touch(l, Some(r), b.round_of(r));
                        SetCapture(hwnd);
                    }
                });
            }
            WM_CAPTURECHANGED => {
                with(|b| {
                    if b.grab.take().is_some() {
                        b.carrying = false;
                        b.canvas.let_go();
                        b.redraw();
                    }
                });
            }
            WM_MOUSEMOVE if with(|b| b.grab.is_some()) == Some(true) => {
                let moved = with(|b| {
                    let x = b.canvas.flip_x((l.0 & 0xFFFF) as i16 as f32 / b.canvas.scale());
                    if b.carrying || b.grab.is_some_and(|g| (x - g.1).abs() > 8.) {
                        b.carrying = true;
                        let moved = b.carry(x);
                        b.redraw();
                        if moved {
                            crate::beat::on(hwnd, 4);
                        }
                        return moved;
                    }
                    false
                });
                if moved == Some(true) {
                    // At once, so that the next step of the mouse sees the new places.
                    _ = UpdateWindow(hwnd);
                }
            }
            WM_LBUTTONUP if with(|b| b.grab.is_some()) == Some(true) => {
                with(|b| {
                    // In here, so that losing the mouse by our own doing is not taken for losing it.
                    _ = ReleaseCapture();
                    b.canvas.let_go();
                    let Some((which, _, into)) = b.grab.take() else { return };
                    if !b.carrying {
                        // Not pulled anywhere: a plain press.
                        if let Some(act) = b.at(l) {
                            b.click(act);
                        }
                        return;
                    }
                    b.carrying = false;
                    // It glides from the hand into its place, and the new order is kept.
                    if let Some(r) = b.spots.iter().find(|s| s.1 == which).map(|s| s.0) {
                        b.slide.insert(which, b.carry_at - into - r.l);
                        b.slide_at = ticks();
                    }
                    b.settings.save();
                    crate::beat::on(hwnd, 4);
                    b.redraw();
                });
            }
            WM_MOUSEMOVE if with(|b| b.settings.notched()) == Some(true) => crate::notch::near(),
            WM_LBUTTONUP if with(|b| b.settings.notched()) == Some(true) => crate::notch::pressed(),
            WM_MOUSEMOVE => {
                with(|b| {
                    let hot = b.at(l);
                    if hot != b.hot && !matches!(hot, Some(Act::Task(_))) {
                        b.peek_rested = 0;
                    }
                    b.heat(hot);
                    let mut track = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                    _ = TrackMouseEvent(&mut track);
                });
            }
            WM_MOUSELEAVE => {
                with(|b| b.heat(None));
            }
            WM_LBUTTONUP => {
                with(|b| {
                    if let Some(act) = b.at(l) {
                        b.click(act);
                    }
                });
            }
            WM_MBUTTONUP => {
                with(|b| match b.at(l) {
                    Some(Act::Task(i)) => {
                        if let Some(t) = b.tasks.get(i) {
                            crate::tasks::launch(&t);
                        }
                    }
                    Some(Act::Status) => _ = b.sound.send(Sound::Mute),
                    _ => {}
                });
            }
            WM_RBUTTONUP => {
                with(|b| {
                    let act = b.at(l);
                    b.menu(act);
                });
            }
            WM_DESK => notch_menu(),
            WM_MENU => {
                with(|b| {
                    let act = b.menu_for.take();
                    b.choose(w.0, act);
                });
            }
            WM_MOUSEWHEEL => {
                with(|b| {
                    let mut p = POINT { x: (l.0 & 0xFFFF) as i16 as i32, y: (l.0 >> 16 & 0xFFFF) as i16 as i32 };
                    _ = ScreenToClient(hwnd, &mut p);
                    let turned = clicks(w);
                    if turned == 0 {
                        return;
                    }
                    match b.at(LPARAM((p.y as isize) << 16 | (p.x as isize & 0xFFFF))) {
                        Some(Act::Status) => _ = b.sound.send(Sound::Turn(2 * turned)),
                        Some(Act::Pill) if b.song.is_some() => _ = b.keys.send(if turned > 0 { Key::Previous } else { Key::Next }),
                        _ => {}
                    }
                });
            }
            WM_ICON => {
                let picture = take::<Picture>(l);
                with(|b| {
                    b.icons.remove(&picture.key);
                    b.pictures.insert(picture.key.clone(), *picture);
                    b.redraw();
                });
            }
            WM_NOW => {
                let now = take::<Now>(l);
                with(|b| {
                    // Every reading goes into the small graphs, also one that says the same as the last.
                    b.cpu_past.push(now.processor as f32);
                    if let Some(p) = now.ping {
                        b.ping_past.push(p as f32);
                    }
                    for past in [&mut b.cpu_past, &mut b.ping_past] {
                        if past.len() > 20 {
                            past.remove(0);
                        }
                    }
                    b.now = *now;
                    b.redraw();
                });
            }
            WM_FULL => _ = with(|b| b.full()),
            WM_RESTED => {
                with(|b| b.redraw());
            }
            WM_SONG => {
                let song = take::<Option<Song>>(l);
                with(|b| {
                    if b.song.as_ref().map(|s| &s.title) != song.as_ref().as_ref().map(|s| &s.title) {
                        b.whole_since = ticks() + 2700;
                    }
                    let had = b.song.is_some();
                    b.song = *song;
                    // A paused song keeps its pill for a while, then the pill draws back; it returns when something
                    // plays again. The song stays in the quick panel and the dashboard meanwhile.
                    match b.song.as_ref().map(|s| s.playing) {
                        // A song that was paused before Dockt came does not bring the pill at all.
                        Some(false) if b.paused_at == 0 && !had => b.paused_at = ticks().saturating_sub(100_000_000).max(1),
                        Some(false) if b.paused_at == 0 => {
                            b.paused_at = ticks();
                            let (window, rest) = (hwnd.0 as isize, b.settings.pill_rest);
                            if rest > 0 {
                                std::thread::spawn(move || {
                                    std::thread::sleep(std::time::Duration::from_millis(rest as u64 * 1000 + 300));
                                    _ = PostMessageW(Some(HWND(window as *mut _)), WM_RESTED, WPARAM(0), LPARAM(0));
                                });
                            }
                        }
                        Some(false) => {}
                        _ => b.paused_at = 0,
                    }
                    b.find_source();
                    if b.song.as_ref().is_some_and(|s| s.playing) {
                        SetTimer(Some(hwnd), 3, 70, None);
                        b.fast = false;
                    }
                    b.redraw();
                    if b.panel_open {
                        b.panel_show();
                    }
                });
            }
            // Made-up songs for the tests: 0 none, 1 plays, 2 paused, 3 another one.
            // 10: the brightness is told; 11 and 12: a notification comes; 13: the sound is told; 14: a timer of so
            // many minutes, or none.
            WM_MADE if crate::base::demo() && w.0 >= 10 => match w.0 {
                10 => crate::pop::bright(l.0 as u32),
                13 => crate::pop::loud(l.0 as u32),
                14 if l.0 > 0 => {
                    crate::timer::start(l.0 as u64 * 60_000);
                    with(|b| b.redraw());
                }
                14 => timer(None),
                n => {
                    let (app, title, body) = if n == 11 { ("Messages", "Sara Al-Qahtani", "The new menu cards are ready. Can you have a look before four?") } else { ("Photos", "12 pictures saved", "They are in the album Riyadh") };
                    crate::toast::made(crate::notes::Note { id: n as u32, app: app.into(), title: title.into(), body: body.into(), when: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64), ..Default::default() });
                }
            },
            WM_MADE if crate::base::demo() => {
                let title = if w.0 == 3 { "Another Night" } else { "Desert Night Drive" };
                Win::of(hwnd).send(WM_SONG, 0, (w.0 > 0).then(|| Song { title: title.into(), artist: "Noor Sami".into(), playing: w.0 != 2, source: "Brave".into() }));
            }
            WM_COVER => {
                let cover = take::<Picture>(l);
                with(|b| {
                    b.cover_turn += 1;
                    // The colour of the cover: the mean of its points, a little deeper so that it reads as a colour.
                    let (mut r, mut g, mut bl, mut n) = (0u64, 0u64, 0u64, 0u64);
                    for p in cover.pixels.chunks_exact(4).step_by(7) {
                        (bl, g, r, n) = (bl + p[0] as u64, g + p[1] as u64, r + p[2] as u64, n + 1);
                    }
                    // Only the hue is taken from the cover, never its brightness: the pill stays dark in a dark
                    // look and light in a light one. A grey or white cover gives the usual pill.
                    let dark = b.look.dark;
                    b.tint = (n > 0).then(|| (r as f32 / n as f32 / 255., g as f32 / n as f32 / 255., bl as f32 / n as f32 / 255.)).and_then(|(r, g, bl)| {
                        let (most, least) = (r.max(g).max(bl), r.min(g).min(bl));
                        if most - least < 0.08 {
                            return None;
                        }
                        // The pure hue, then mixed towards black or white.
                        let pure = |x: f32| (x - least) / (most - least);
                        let (ground, much) = if dark { (0.07, 0.3) } else { (0.95, 0.22) };
                        let mix = |x: f32| ground + (pure(x) - ground) * much;
                        Some(Color { r: mix(r), g: mix(g), b: mix(bl), a: 1. })
                    });
                    b.cover = *cover;
                    b.cover_bitmap = None;
                    b.panel_cover = false;
                    b.redraw();
                    if b.panel_open {
                        b.panel_show();
                    }
                });
            }
            WM_UPDATE => {
                let answer = take::<update::Answer>(l);
                // What nobody asked for is told only when there is something new.
                // Asked for while one was under way already, that one answers.
                if answer.asked || answer.what == update::What::Ready || update::stand() == update::Stand::Looking {
                    update::stands(update::Stand::Found(answer.what, answer.version.clone()));
                }
                let ready = with(|b| {
                    b.update = match answer.what {
                        update::What::Latest => crate::words::with("Dockt is up to date ({})", &[crate::VERSION]),
                        update::What::Ready if answer.version.is_empty() => "A new version is ready".into(),
                        update::What::Ready => crate::words::with("Version {} is ready", &[&answer.version]),
                        update::What::Unreachable => "Couldn't reach the update server".into(),
                        update::What::Refused => "The update file was damaged".into(),
                        update::What::Blocked => "Couldn't install the update".into(),
                    };
                    // The open menu shows it in its own line: a tick when nothing is newer, the ring while the new one comes.
                    let ready = answer.what == update::What::Ready;
                    let words = if ready { "Updating...".to_string() } else if answer.what == update::What::Latest { "Up to date".to_string() } else { b.update.clone() };
                    crate::menu::change(216, if answer.what == update::What::Latest { 0xE73E } else { 0xE895 }, &words, ready);
                    ready
                });
                // The new version takes over at once: a bar is back in a moment, and nothing is lost by it.
                if ready == Some(true) {
                    open(own_path(), "");
                }
            }
            WM_STATE => {
                with(|b| b.state());
                if std::env::var("DOCKT_FOLDER").is_ok() {
                    _ = std::fs::write(join(&crate::settings::folder(), "memory.txt"), crate::weigh::told());
                }
                _ = std::fs::write(join(&crate::settings::folder(), "frames.txt"), crate::beat::told() + &crate::look::drawn() + &TOOK.with(|h| h.borrow_mut().drain().map(|h| format!("kept {} {:x} {:x}: {} times, longest {:.1} ms\r\n", h.0.0, h.0.1, h.0.2, h.1.0, h.1.1 as f64 / 1000.)).collect::<String>()) + &HEARD.with(|h| h.borrow().iter().filter(|h| *h.1 > 200).map(|h| format!("heard {:x} {:x} {:x}: {}\r\n", h.0.0, h.0.1, h.0.2, h.1)).collect::<String>()));
                crate::live::state();
            }
            WM_PANEL => {
                with(|b| {
                    if w.0 == crate::panel::CLOSE {
                        if !b.panel_open {
                            return;
                        }
                        // The panel had the keyboard and another program took it: it folds up, as by a press elsewhere.
                        b.held = false;
                        b.panel_hide();
                        b.shut_at = ticks();
                        return b.redraw();
                    }
                    match w.0 {
                        crate::panel::PREVIOUS => _ = b.keys.send(Key::Previous),
                        crate::panel::PLAY => _ = b.keys.send(Key::PlayPause),
                        crate::panel::NEXT => _ = b.keys.send(Key::Next),
                        crate::panel::STOP => crate::timer::stop(),
                        crate::panel::CHANGED => b.wants(),
                        m if m > crate::panel::MINUTES => _ = crate::timer::quick().get(m - crate::panel::MINUTES - 1).map(|q| crate::timer::start(*q)),
                        _ => {}
                    }
                    b.panel_show();
                    b.redraw();
                });
            }
            WM_READ => {
                crate::desk::read();
                crate::second::read();
                crate::live::read();
                if w.0 == 1 {
                    // A style is only tried on or taken off again: nothing else is read anew.
                    with(|b| {
                        b.settings = Settings::load();
                        b.read_look();
                        b.redraw();
                    });
                    crate::notch::changed(true);
                    crate::dock::read();
                    return LRESULT(0);
                }
                crate::edit::again();
                with(|b| {
                    let town = std::mem::replace(&mut b.settings, Settings::load()).town;
                    crate::fit::set(b.settings.fits());
                    if town != b.settings.town {
                        b.weather = Weather::default();
                    }
                    b.wants();
                    // The times of prayer are only asked for where somebody wants them: from now on they may be.
                    let prays = weather::PRAYERS.load(Ordering::Relaxed) && b.weather.prayers.is_empty() && !b.settings.town.is_empty();
                    if b.weather.town.is_empty() || prays {
                        _ = b.towns.send(b.settings.town.clone());
                    }
                    if b.rate.pair != b.settings.rate {
                        b.rate = Rate::default();
                        _ = b.pairs.send(b.settings.rate.clone());
                    }
                    b.wants();
                    crate::words::choose(&b.settings.language);
                    crate::switch::set_win(b.settings.win_key);
                    crate::switch::set_on(b.settings.alt_tab);
                    crate::switch::set_aside(b.settings.aside);
                    crate::tile::set(&b.settings);
                    crate::corners::set(&b.settings);
                    crate::handle::read(&b.settings);
                    crate::pop::set(b.settings.pops);
                    b.read_look();
                    b.taskbar();
                    b.place();
                    crate::dock::read();
                    crate::dock::set(&b.tasks, b.front);
                });
            }
            WM_WEATHER => {
                let weather = take::<Weather>(l);
                with(|b| {
                    // Nothing came: the last word on the same town still stands.
                    if weather.town.is_empty() && !b.weather.town.is_empty() {
                        b.weather.offline = true;
                        b.redraw();
                        return;
                    }
                    b.weather = *weather;
                    b.redraw();
                });
            }
            WM_TRAY => taskbar::glimpse(),
            WM_NOTE => {
                let note = take::<crate::notes::Note>(l);
                // Shown as a card of its own, by this program or by Windows, it need not stand in the pill too.
                if !note.from.is_empty() && crate::pop::own() {
                    crate::toast::show(*note);
                    return LRESULT(0);
                }
                if !note.from.is_empty() && (crate::notes::undisturbed() || crate::toast::is_quiet() && !note.calls) {
                    return LRESULT(0);
                }
                with(|b| {
                    let long = if note.code.is_empty() { 8_000 } else { 20_000 };
                    b.note = Some((*note, ticks() + long, false));
                    b.redraw();
                });
            }
            WM_RATE => {
                let rate = take::<Rate>(l);
                with(|b| {
                    b.rate = *rate;
                    b.redraw();
                });
            }
            WM_DROPFILES => {
                // Files let go on the bar are put on the shelf: only where they are is noted, nothing is moved.
                let drop = HDROP(w.0 as *mut _);
                let mut paths = Vec::new();
                for i in 0..DragQueryFileW(drop, u32::MAX, None) {
                    let mut path = [0u16; 1024];
                    DragQueryFileW(drop, i, Some(&mut path));
                    paths.push(text(&path));
                }
                DragFinish(drop);
                shelve(paths);
            }
            WM_REVIVE => crate::look::revive(true),
            WM_SET_TIMER => {
                with(|b| {
                    crate::timer::start(w.0 as u64 * 1000);
                    b.redraw();
                });
            }
            WM_APPBAR => {
                with(|b| match w.0 as u32 {
                    ABN_POSCHANGED => b.place(),
                    ABN_FULLSCREENAPP => {
                        // A film or a game over the whole screen goes above the bar.
                        b.told_full = l.0 != 0;
                        b.full();
                    }
                    _ => {}
                });
            }
            // Windows' desktop has started again. Once more after a while: at first not all of it is there.
            _ if message == *BORN.get_or_init(|| RegisterWindowMessageW(w!("TaskbarCreated"))) => {
                desktop_again();
                _ = SetTimer(Some(hwnd), DESKTOP_AGAIN, 4000, None);
            }
            WM_DISPLAYCHANGE | WM_DPICHANGED => {
                with(|b| b.place());
                crate::cursor::again();
                crate::live::read();
                crate::system::night_again();
            }
            WM_SETTINGCHANGE | WM_THEMECHANGED | WM_SYSCOLORCHANGE => {
                // The person chose other cursors or another size for them, or high contrast came or went.
                if message == WM_SETTINGCHANGE && matches!(SYSTEM_PARAMETERS_INFO_ACTION(w.0 as u32), SPI_SETCURSORS | SPI_SETHIGHCONTRAST | SPI_SETCLIENTAREAANIMATION) || message == WM_THEMECHANGED {
                    crate::cursor::again();
                }
                if message == WM_SETTINGCHANGE && l.0 != 0 && w.0 == 0 && PCWSTR(l.0 as *const u16).to_string().is_ok_and(|s| s == "Environment") {
                    crate::base::variables_anew();
                }
                with(|b| b.read_look());
            }
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            WM_LEAVE => {
                // The desktop, where it is ours, is free for the run that comes after this one.
                crate::shell::leave();
                with(|b| b.leaving = true);
                last_resort();
                _ = DestroyWindow(hwnd);
            }
            WM_QUERYENDSESSION => return LRESULT(1),
            WM_ENDSESSION => {
                // Windows signs out or shuts down: its taskbar is set back first, so that it is right the next time.
                if w.0 != 0 {
                    crate::tile::ends();
                    crate::cursor::restore();
                    crate::walls::in_desktop_menu(false);
                    taskbar::restore();
                }
            }
            WM_CLOSE => _ = DestroyWindow(hwnd),
            WM_DESTROY => {
                crate::tile::ends();
                last_resort();
                crate::dock::leave();
                crate::live::leave();
                crate::second::close();
                crate::desk::close();
                let leaving = with(|b| {
                    b.unplace();
                    b.leaving
                });
                if leaving != Some(true) {
                    crate::cursor::restore();
                    taskbar::restore();
                }
                crate::tile::leave();
                PostQuitMessage(0);
            }
            _ => {
                let shell = with(|b| b.shell_message);
                if shell.is_some_and(|m| m == message && m != 0) {
                    return told_of_window(hwnd, w, l);
                }
                return DefWindowProcW(hwnd, message, w, l);
            }
        }
        LRESULT(0)
    }
}

/// Opens the search or the settings of the Dockt that runs, whichever program asks.
fn open_part(what: &str) {
    match what {
        "--settings" => crate::edit::open(),
        "--search" if !crate::find::stays() => crate::find::toggle(),
        _ => {}
    }
}

pub fn run() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match arguments.first().map(String::as_str) {
        Some("--restore") => {
            crate::cursor::restore();
            crate::tile::sides(true);
            taskbar::restore();
            // Dockt is being removed: Windows starts its own desktop again from the next sign-in, and right now where
            // none is left.
            crate::shell::set(false);
            if !taskbar::running() {
                crate::shell::windows_desktop();
            }
            return;
        }
        // The installer's box "Use Dockt in place of the Windows desktop", and the same switch in the settings: from
        // the next sign-in.
        Some(which @ ("--shell-on" | "--shell-off")) => return crate::shell::set(which == "--shell-on"),
        // The installer's box "Use Dockt in place of the Windows taskbar": saved for this person, and a running bar
        // follows at once. Nothing is shown.
        Some(which @ ("--default-on" | "--default-off")) => {
            let on = which == "--default-on";
            let mut settings = Settings::load();
            (settings.replace, settings.win_key, settings.dock) = (on, on, on);
            settings.save();
            unsafe {
                if let Ok(bar) = FindWindowW(CLASS, None) {
                    _ = PostMessageW(Some(bar), WM_READ, WPARAM(0), LPARAM(0));
                }
            }
            return;
        }
        Some("--lyrics") => return crate::lyrics::try_out(arguments.get(1).map_or("", String::as_str), arguments.get(2).map_or("", String::as_str)),
        Some("--eye") => return crate::eye::watch(arguments.get(1).map_or("eye.txt", String::as_str), arguments.get(2).and_then(|a| a.parse().ok()).unwrap_or(5.)),
        Some("--notes") => return crate::notes::try_out(),
        Some("--paper") if std::env::var("DOCKT_FOLDER").is_ok() => return crate::walls::try_out(arguments.get(1).map_or("", String::as_str)),
        Some("--contrast") => {
            _ = std::fs::write(join(&folder(), "contrast.txt"), crate::look::contrast_report());
            return;
        }
        // From the menu of the desktop: a Dockt that runs shows them, else it starts and shows them then.
        Some("--wallpapers") if unsafe { FindWindowW(crate::walls::CLASS, None) }.is_ok() => {
            unsafe { _ = AllowSetForegroundWindow(ASFW_ANY) };
            return crate::walls::open_at(10);
        }
        // From our other programs: a Dockt that runs opens its search or its settings, else it starts and opens them then.
        Some(what @ ("--search" | "--settings")) if unsafe { FindWindowW(CLASS, None) }.is_ok() => {
            unsafe { _ = AllowSetForegroundWindow(ASFW_ANY) };
            return open_part(what);
        }
        Some("--guard") => return taskbar::wait_for(arguments.get(1).and_then(|a| a.parse().ok()).unwrap_or(0)),
        _ => {}
    }
    // Windows itself starts the bar: at the sign-in by the task ("--signin"), and later once more by the value under
    // "Run" ("--run"). The second finds the first there and leaves.
    let early = arguments.first().is_some_and(|a| a == "--signin");
    let by_windows = early || arguments.first().is_some_and(|a| a == "--run");
    crate::began::begin(arguments.first().map_or("", String::as_str));
    // Started by Windows as its desktop. With Shift held, or after two starts that did not last, Windows' own comes.
    if arguments.first().is_some_and(|a| a == "--shell") && !crate::shell::asked() {
        return crate::began::done("left, Windows' own desktop was started");
    }
    if early && !wanted_at_sign_in() {
        return crate::began::done("left, not wanted at the sign-in");
    }
    // Where Dockt is the desktop, Windows starts it as that, and the task has nothing to do. After Windows' own desktop
    // was asked for, Dockt comes again only when somebody starts it.
    if early && crate::shell::wanted() || by_windows && crate::shell::off_today() {
        return crate::began::done("left, Dockt is the desktop or Windows' own was asked for");
    }
    if by_windows && taskbar::running() {
        return crate::began::done("left, a bar is there");
    }
    crate::look::early();
    // Should the program ever stop on a fault of its own, the reason is left in a small file for whoever looks into it.
    std::panic::set_hook(Box::new(|what| {
        _ = std::fs::write(join(&folder(), "crash.txt"), format!("{} {what}", crate::VERSION));
    }));
    unsafe {
        // One bar at a time. A new run takes the place of the one before, which is how an update comes in.
        taskbar::here();
        if let Ok(old) = FindWindowW(CLASS, None) {
            _ = PostMessageW(Some(old), WM_LEAVE, WPARAM(0), LPARAM(0));
            for _ in 0..60 {
                if FindWindowW(CLASS, None).is_err() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            // An old run that does not answer is ended by hand: two bars must never stand at once.
            if let Ok(still) = FindWindowW(CLASS, None) {
                let mut id = 0u32;
                GetWindowThreadProcessId(still, Some(&mut id));
                if id != 0
                    && id != GetCurrentProcessId()
                    && let Ok(process) = OpenProcess(PROCESS_TERMINATE, false, id)
                {
                    _ = TerminateProcess(process, 0);
                    _ = CloseHandle(process);
                }
            }
        }
        crate::began::step("alone");
        let _com = Com::start();
        update::sweep_old_versions();
        crate::backup::begin();
        crate::settings::note_sound();
        crate::began::step("tidy");
        let mut settings = Settings::load();
        settings.take_language();
        crate::words::choose(&settings.language);
        crate::fit::set(settings.fits());
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let class = WNDCLASSW { lpfnWndProc: Some(handle), hInstance: instance.into(), lpszClassName: CLASS, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() };
        RegisterClassW(&class);
        let style = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP;
        let Ok(hwnd) = CreateWindowExW(style, CLASS, &h(crate::NAME), WS_POPUP, 0, 0, 100, 48, None, None, Some(instance.into()), None) else { return };
        let theme = settings.theme_of(crate::settings::NOTCH);
        crate::began::step("window");
        let Ok(canvas) = Canvas::new(hwnd, &theme) else { return };
        crate::began::step("canvas");
        let (keys, key_end) = channel();
        let (sound, sound_end) = channel::<Sound>();
        let (towns, towns_end) = channel::<String>();
        let (pairs, pairs_end) = channel::<String>();
        let shell_message = RegisterWindowMessageW(w!("SHELLHOOK"));
        _ = RegisterShellHookWindow(hwnd);
        let mut bar = Bar {
            wall_seen: 0,
            care: ((0., 0.), 1.),
            hwnd,
            canvas,
            look: Look::read(&theme),
            settings,
            tasks: Vec::new(),
            pictures: HashMap::new(),
            icons: HashMap::new(),
            front: 0,
            keyboard: 0,
            kit_written: u64::MAX,
            desktops: crate::system::desktops(),
            now: Now::default(),
            cpu_past: Vec::new(),
            ping_past: Vec::new(),
            song: None,
            cover: Picture::default(),
            cover_turn: 1,
            cover_bitmap: None,
            zones: Vec::new(),
            grab: None,
            carrying: false,
            carry_at: 0.,
            spots: Vec::new(),
            reflow: false,
            slide: HashMap::new(),
            slide_at: 0,
            hot: None,
            card: false,
            card_woke: 0,
            card_wide: 0.,
            card_at: 0,
            card_what: String::new(),
            card_shown: 0,
            card_copied: 0,
            keys,
            sound,
            shell_message,
            registered: false,
            full_screen: false,
            told_full: false,
            fade_from: 0,
            fade_out: false,
            shut_at: 0,
            runs: false,
            fast: false,
            update: String::new(),
            leaving: false,
            beat: 0,
            panel: crate::panel::start(),
            panel_open: false,
            pill: Rect::default(),
            rested: 0,
            panel_cover: false,
            weather: Weather::default(),
            towns,
            rate: Rate::default(),
            pairs,
            held: false,
            awake: false,
            awake_until: 0,
            menu_for: None,
            lists: (0, 0),
            peek: crate::peek::start(),
            peeked: None,
            peek_rested: 0,
            warm: 0,
            cold: None,
            screen: screen_read(),
            aside: false,
            note: None,
            busy: false,
            woke: 0,
            whole_since: 0,
            out_from: 0.,
            pill_was: (0., 0., None),
            paused_at: 0,
            small: 0.,
            small_at: 0,
            tint: None,
            tint_now: rgb(0x202020, 1.),
            source: String::new(),
            site: String::new(),
            site_sign: String::new(),
        };
        bar.wants();
        DragAcceptFiles(hwnd, true);
        crate::drops::listen(hwnd, crate::drops::Ways { over: |at, _| over_shelf(at), leave: || {}, drop: |paths, _| shelve(paths), into: |_| {} });
        _ = bar.pairs.send(bar.settings.rate.clone());
        // The glass is made ready before anything shows, so that the first picture does not wait for it.
        _ = crate::glass::wall();
        crate::began::step("glass");
        if early {
            await_desktop();
        }
        crate::began::step("desktop there");
        renew_start();
        // Whatever an earlier run left behind is put right first. Only then is the taskbar put away, with the guard watching.
        taskbar::restore();
        crate::cursor::tidy(bar.settings.cursors);
        // Always, since what it gives back can be switched on later.
        taskbar::guard();
        // Where Dockt was started in place of Windows' desktop, it is the desktop from here on.
        crate::shell::stand();
        bar.taskbar();
        crate::began::step("taskbar away");
        bar.place();
        crate::began::step("placed");
        let first = tasks::list(&bar.tasks);
        bar.refreshed(first);
        _ = bar.towns.send(bar.settings.town.clone());
        let tests = bar.settings.tests;
        // The bar's own ground decides about its words (a clear Mac strip, GNOME's black one), from the first picture on.
        crate::began::step("programs");
        bar.read_look();
        // This thread moves what the person looks at: a program that keeps every core busy may not hold it up.
        _ = windows::Win32::System::Threading::SetThreadPriority(windows::Win32::System::Threading::GetCurrentThread(), windows::Win32::System::Threading::THREAD_PRIORITY_HIGHEST);
        // The notch is what the person sees first; the windows that only open when asked for come after it.
        crate::notch::start();
        crate::began::step("notch");
        crate::find::start();
        crate::dock::start();
        crate::began::step("dock");
        crate::sheet::start();
        crate::walls::start();
        crate::walls::in_desktop_menu(true);
        if arguments.first().is_some_and(|a| a == "--wallpapers") {
            crate::walls::open_at(10);
        }
        crate::stack::start();
        crate::menu::start();
        crate::live::start();
        crate::system::night_again();
        crate::desk::start();
        crate::second::start();
        crate::handle::start(&bar.settings);
        crate::edit::start();
        open_part(arguments.first().map_or("", String::as_str));
        crate::switch::set_win(bar.settings.win_key);
        crate::switch::set_aside(bar.settings.aside);
        crate::switch::start(bar.settings.alt_tab);
        crate::tile::set(&bar.settings);
        crate::corners::set(&bar.settings);
        crate::pop::start();
        crate::toast::start();
        crate::away::start();
        crate::pop::set(bar.settings.pops);
        bar.cursors();
        THE.with(|b| *b.borrow_mut() = Some(bar));

        let window = Win::of(hwnd);
        if crate::base::demo() {
            // A made-up song with a drawn cover, for the pictures a test takes.
            _ = key_end;
            window.send(WM_SONG, 0, Some(Song { title: if std::env::var("DOCKT_DEMO").is_ok_and(|v| v == "2") { "Desert Night Drive Through the Empty Quarter (Extended Live Version)" } else { "Desert Night Drive" }.into(), artist: "Noor Sami".into(), playing: true, source: "Brave".into() }));
            window.send(WM_COVER, 0, crate::base::demo_cover());
        } else {
            media::watch(window, WM_SONG, WM_COVER, key_end);
        }
        weather::watch(window, WM_WEATHER, towns_end);
        rate::watch(window, WM_RATE, pairs_end);
        crate::notes::watch(window, WM_NOTE);
        // A copy that has just updated itself says so once, by the clock.
        // The licences of the logos of other programs go along with the program, where a person can read them.
        let notice = join(&crate::settings::folder(), "Logos-NOTICE.txt");
        if !std::path::Path::new(&notice).exists() {
            _ = std::fs::write(&notice, include_str!("logos/NOTICE.txt"));
        }
        let seen = join(&crate::settings::folder(), "version.txt");
        let before = std::fs::read_to_string(&seen).unwrap_or_default();
        if before.trim() != crate::VERSION {
            _ = std::fs::write(&seen, crate::VERSION);
            // Windows keeps the pictures of programs it has seen; it is told to look at them again, for a new icon.
            SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
            if !before.trim().is_empty() {
                // "0.1.0-test.153" reads as "test 153"; a public version as its number.
                let short = crate::VERSION.split_once('-').map_or(crate::VERSION.to_string(), |v| v.1.replace('.', " "));
                window.send(WM_NOTE, 0, crate::notes::Note { app: "Dockt".into(), title: crate::words::with("Updated to {}", &[&short]), ..Default::default() });
            }
        }
        std::thread::spawn(move || {
            let _com = Com::start();
            let mut meter = Meter::new();
            loop {
                match sound_end.recv_timeout(std::time::Duration::from_millis(1000)) {
                    Ok(Sound::Turn(by)) => meter.turn(by),
                    Ok(Sound::Mute) => meter.mute(),
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
                    Err(_) => {}
                }
                window.send(WM_NOW, 0, meter.read());
            }
        });
        if std::env::var("DOCKT_QUIET").is_err() {
            update::look(window, WM_UPDATE, tests, false);
        }
        crate::began::done("all");
        SetTimer(Some(hwnd), 1, 250, None);
        crate::stuck::watch(hwnd);
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            heard(&message);
            crate::stuck::heard(&message);
            crate::base::hear_key(&message);
            _ = TranslateMessage(&message);
            let began = std::time::Instant::now();
            DispatchMessageW(&message);
            took(&message, began.elapsed().as_micros() as u64);
        }
        // Everything was given back as the window went. Now the run ends at once: something of Windows that is still
        // being waited for on another thread could hold it, and while it lasts the taskbar would not be brought back.
        _ = TerminateProcess(GetCurrentProcess(), 0);
    }
}

/// The sign of a battery that is this full. The full ones stand apart from the others in Windows' typeface.
pub fn cell(part: u32, charging: bool) -> u16 {
    match (part, charging) {
        (95.., true) => 0xEA93,
        (95.., false) => 0xE83F,
        (_, true) => 0xE85A + (part / 10) as u16,
        (_, false) => 0xE850 + (part / 10) as u16,
    }
}
