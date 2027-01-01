//! What shows for a moment when a key of the keyboard changes something, in the place of the notes Windows itself
//! brings up: how loud the sound is (with the song that plays), how bright the screen is, the language the keyboard
//! writes, and what to show on a second screen. One surface at the lower middle of the screen, above the dock: it takes
//! the size each of them needs without going away in between.
use crate::base::*;
use crate::look::*;
use crate::pour::{self, Way};
use crate::settings::Settings;
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicIsize, Ordering};
use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

pub const CLASS: PCWSTR = w!("DocktPop");
/// A key was pressed: which, as the constants below.
const WM_DO: u32 = WM_APP + 64;
/// How bright the screen is now.
const WM_BRIGHT: u32 = WM_APP + 65;
/// Writes what shows into `pop.txt`, for the tests.
const WM_STATE: u32 = WM_APP + 66;

pub const LOUDER: usize = 0;
pub const QUIETER: usize = 1;
pub const MUTE: usize = 2;
pub const LANGUAGE: usize = 3;
pub const PROJECT: usize = 4;
pub const BACK: usize = 5;
pub const ON: usize = 6;
pub const TAKE: usize = 7;
pub const AWAY: usize = 8;
/// The sound was changed elsewhere: only shown.
pub const SAME: usize = 9;

/// The board of the notch opens, where this hangs: it makes room.
pub const GONE: usize = 10;
/// The keyboard writes another language now, whatever changed it.
pub const WRITES: usize = 11;
/// How far down it hangs under the notch now, in its own measure: notifications go below it.
static HANGS: AtomicI32 = AtomicI32::new(0);
pub fn hangs() -> f32 {
    HANGS.load(Ordering::Relaxed) as f32
}

/// Dockt shows these itself; else the keys go to Windows as ever.
static OWN: AtomicBool = AtomicBool::new(false);
/// The choice of screens is up: the arrows, Enter and Escape belong to it.
static CHOOSES: AtomicBool = AtomicBool::new(false);
static WINDOW: AtomicIsize = AtomicIsize::new(0);

pub fn set(on: bool) {
    OWN.store(on, Ordering::Relaxed);
}
pub fn own() -> bool {
    OWN.load(Ordering::Relaxed)
}
pub fn chooses() -> bool {
    CHOOSES.load(Ordering::Relaxed)
}
/// From any thread, also from the one that listens to the keys: only says it and goes on.
pub fn press(what: usize) {
    unsafe { _ = PostMessageW(Some(HWND(WINDOW.load(Ordering::Relaxed) as _)), WM_DO, WPARAM(what), LPARAM(0)) }
}
/// Watches which language the window in front writes: Alt+Shift, Ctrl+Shift, a click on the sign of Windows and other
/// programs change it without telling anybody. Another window with a language of its own is not a change.
fn listen() {
    let mut was = (0isize, 0isize, 0u64);
    let mut lost = 0u64;
    loop {
        std::thread::sleep(std::time::Duration::from_millis(80));
        let front = unsafe { GetForegroundWindow() }.0 as isize;
        crate::tasks::find_front(&mut lost);
        let now = crate::system::keyboard_of_front();
        if front != was.0 {
            was = (front, now, ticks());
        } else if now != was.1 && now != 0 {
            let settled = ticks() - was.2 > 300 && was.1 != 0;
            was.1 = now;
            if settled {
                press(WRITES);
            }
        }
    }
}

/// What the bar of Windows for the sound and the brightness wants to say, when it comes up although this program took
/// the keys: a headset changed the sound, or a key of the laptop the brightness. True: this program says it itself.
pub fn heard() -> bool {
    if crate::base::demo() {
        press(LOUDER);
        return true;
    }
    let sound = crate::system::volume().map_or(-1, |v| v.0 as i32 * 2 + v.1 as i32);
    if sound >= 0 && SOUND.swap(sound, Ordering::Relaxed) != sound {
        press(SAME);
        return true;
    }
    match crate::system::own_brightness(None) {
        Some(now) if LIGHT.swap(now as i32, Ordering::Relaxed) != now as i32 => {
            bright(now);
            true
        }
        _ => false,
    }
}
/// The brightness was set by our own hand: it is no news.
pub fn lit(part: u32) {
    LIGHT.store(part as i32, Ordering::Relaxed);
}
/// The sound and the brightness as they were last seen, to tell which of the two changed.
static SOUND: AtomicI32 = AtomicI32::new(-1);
static LIGHT: AtomicI32 = AtomicI32::new(-1);
fn known(level: u32, off: bool) {
    SOUND.store(level as i32 * 2 + off as i32, Ordering::Relaxed);
}

/// How bright the screen is was changed by a key.
pub fn bright(part: u32) {
    unsafe { _ = PostMessageW(Some(HWND(WINDOW.load(Ordering::Relaxed) as _)), WM_BRIGHT, WPARAM(part as usize), LPARAM(0)) }
}

/// For the test pictures: the sound as if a key had changed it.
pub fn loud(part: u32) {
    unsafe { _ = PostMessageW(Some(HWND(WINDOW.load(Ordering::Relaxed) as _)), WM_BRIGHT, WPARAM(part as usize), LPARAM(1)) }
}

/// How far below the notch it comes to rest.
pub const UNDER: f32 = LEAD + 12.;
/// So much of the notch's foot lies within the window, so that what pours out can run around its corners.
pub const LEAD: f32 = 16.;
const PAD: f32 = crate::rules::PAD;
const LINE: f32 = 48.;
const SONG: f32 = 60.;
const CHIP: f32 = 44.;
const SCREEN: f32 = 92.;
/// Whether the mouse is over the part of such a window that the notch lies in.
pub fn above(l: LPARAM, top: i32, scale: f32) -> bool {
    ((l.0 >> 16) as i16 as i32) < top + ((UNDER - 2.) * scale) as i32
}
/// How long it stays after the last press, and longer while there is something to choose.
const STAYS: u64 = 2200;
const WAITS: u64 = 9000;
const SCREENS: [&str; 4] = ["PC screen only", "Duplicate", "Extend", "Second screen only"];
const WAY: f32 = 128.;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Sound,
    Bright,
    Language,
    Project,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit {
    Track,
    Mute,
    Song(usize),
    Pick(usize),
}

struct Pop {
    hwnd: HWND,
    canvas: Canvas,
    look: Look,
    square: bool,
    kind: Kind,
    /// The level the track shows now, and the one it goes to, in parts of a hundred.
    level: f32,
    aim: f32,
    off: bool,
    languages: Vec<(String, String)>,
    chosen: usize,
    /// When the next language was last asked for with its key.
    asked: u64,
    /// Where the light behind the chosen one is: it glides.
    light: f32,
    /// Only the screens Windows can really use are offered.
    second: bool,
    cover: Option<(u64, Option<ID2D1Bitmap>)>,
    size: (f32, f32),
    to: (f32, f32),
    born: u64,
    gone: u64,
    until: u64,
    stepped: u64,
    fresh: u64,
    place: RECT,
    /// It pours out of the notch: the small notch as this window counts, and how far out it is.
    spout: Option<Rect>,
    way: Way,
    zones: Vec<(Rect, Hit)>,
    hot: Option<Hit>,
    over: bool,
    held: bool,
    /// What the mouse went down on: let go on something else, nothing was meant.
    down: Option<Hit>,
    track: (f32, f32),
}

thread_local! {
    static THE: RefCell<Option<Pop>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Pop) -> R) -> Option<R> {
    THE.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(f)))
}

/// Which way the screens are used now (0 to 3, as `SCREENS`), and whether there is a second one at all.
fn screens() -> (usize, bool) {
    unsafe {
        let (mut paths, mut modes) = (0u32, 0u32);
        if GetDisplayConfigBufferSizes(QDC_DATABASE_CURRENT, &mut paths, &mut modes).is_err() {
            return (0, false);
        }
        let (mut all, mut how) = (vec![DISPLAYCONFIG_PATH_INFO::default(); paths as usize], vec![DISPLAYCONFIG_MODE_INFO::default(); modes as usize]);
        let mut now = DISPLAYCONFIG_TOPOLOGY_ID::default();
        let known = QueryDisplayConfig(QDC_DATABASE_CURRENT, &mut paths, all.as_mut_ptr(), &mut modes, how.as_mut_ptr(), Some(&mut now)).is_ok();
        let now = match now {
            _ if !known => 0,
            DISPLAYCONFIG_TOPOLOGY_CLONE => 1,
            DISPLAYCONFIG_TOPOLOGY_EXTEND => 2,
            DISPLAYCONFIG_TOPOLOGY_EXTERNAL => 3,
            _ => 0,
        };
        // Every screen that is plugged in, used or not.
        let (mut paths, mut modes) = (0u32, 0u32);
        _ = GetDisplayConfigBufferSizes(QDC_ALL_PATHS, &mut paths, &mut modes);
        let (mut all, mut how) = (vec![DISPLAYCONFIG_PATH_INFO::default(); paths as usize], vec![DISPLAYCONFIG_MODE_INFO::default(); modes as usize]);
        let mut there = Vec::new();
        if QueryDisplayConfig(QDC_ALL_PATHS, &mut paths, all.as_mut_ptr(), &mut modes, how.as_mut_ptr(), None).is_ok() {
            for p in all.iter().take(paths as usize).filter(|p| p.targetInfo.targetAvailable.as_bool()) {
                let one = (p.targetInfo.adapterId.LowPart, p.targetInfo.adapterId.HighPart, p.targetInfo.id);
                if !there.contains(&one) {
                    there.push(one);
                }
            }
        }
        (now, there.len() > 1)
    }
}

fn use_screens(which: usize) {
    let way = [SDC_TOPOLOGY_INTERNAL, SDC_TOPOLOGY_CLONE, SDC_TOPOLOGY_EXTEND, SDC_TOPOLOGY_EXTERNAL][which.min(3)];
    // Away from the drawing: the screens go dark for a moment while they change.
    std::thread::spawn(move || unsafe { _ = SetDisplayConfig(None, None, SDC_APPLY | way) });
}

/// What shows itself on another screen than the first has the notch there with it.
fn follow(stays: u64) {
    // The volume of what is used on another screen shows there, and the notch goes there for it.
    unsafe {
        let mut about = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let front = GetForegroundWindow();
        let on = if front.is_invalid() { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) } else { MonitorFromWindow(front, MONITOR_DEFAULTTOPRIMARY) };
        _ = GetMonitorInfoW(on, &mut about);
        if about.dwFlags & 1 != 0 || !crate::tasks::filled(front) {
            crate::notch::lean((about.dwFlags & 1 == 0).then_some(about.rcMonitor), stays + 900);
        }
    }
}

impl Pop {
    /// Shows the sound that was just changed, where it belongs.
    fn heard(&mut self) {
        // On the open board it has its own place.
        if crate::notch::opened() {
            return;
        }
        if !self.there() {
            follow(STAYS);
        }
        // While a song plays its own pill grows for it.
        if crate::notch::loud(self.aim as u32, self.off, STAYS) {
            if self.there() {
                self.leave();
            }
            return;
        }
        self.come(Kind::Sound, STAYS);
    }

    /// Says which language is written now: the notch does it beside its clock, and without the notch all of them show here.
    fn writes(&mut self, all: Vec<(isize, String, String)>, from: usize) {
        follow(STAYS);
        let Some(new) = all.get(self.chosen) else { return };
        if crate::notch::writes(&new.1, &new.2, 1800) {
            if self.there() && self.kind == Kind::Language {
                self.leave();
            }
            return;
        }
        // The open board shows it by itself.
        if crate::notch::opened() {
            return;
        }
        self.languages = all.into_iter().map(|l| (l.1, l.2)).collect();
        if !(self.there() && self.kind == Kind::Language) {
            self.light = from.min(self.languages.len() - 1) as f32;
        }
        self.come(Kind::Language, STAYS);
    }

    fn song(&self) -> Option<crate::media::Song> {
        (self.kind == Kind::Sound).then(|| crate::bar::glance().and_then(|g| g.song)).flatten()
    }

    fn needed(&self) -> (f32, f32) {
        match self.kind {
            Kind::Sound => (320., LINE + if self.song().is_some() { SONG + crate::rules::GAP } else { 0. } + 8.),
            Kind::Bright => (320., LINE + 8.),
            Kind::Language => (self.languages.iter().map(|l| self.wide(l)).sum::<f32>() + 16. + 4. * (self.languages.len().max(1) - 1) as f32, CHIP + 16.),
            Kind::Project => (4. * WAY + 3. * 4. + 16., SCREEN + 16.),
        }
    }

    fn wide(&self, language: &(String, String)) -> f32 {
        54. + self.canvas.measure(&language.1, Font::Body)
    }

    fn risen(&self) -> f32 {
        if self.gone > 0 { crate::rules::left(ticks() - self.gone) } else { crate::rules::ease((ticks() - self.born) as f32 / crate::rules::GROW) }
    }

    fn press(&mut self, what: usize) {
        let now = ticks();
        match what {
            LOUDER | QUIETER | MUTE | SAME => {
                let Some((level, off)) = (if what == SAME { crate::system::volume() } else { crate::system::press_sound(what) }) else { return };
                known(level, off);
                self.aim = level as f32;
                self.off = off || level == 0;
                if self.kind != Kind::Sound || !self.there() {
                    self.level = self.aim;
                }
                self.heard();
            }
            LANGUAGE => {
                let all = crate::system::languages();
                if all.len() < 2 {
                    return;
                }
                // Pressed again while the window in front has not followed yet, it goes on from the last choice.
                let from = if now.saturating_sub(self.asked) < 700 { self.chosen } else { all.iter().position(|l| l.0 == crate::system::keyboard_of_front()).unwrap_or(0) };
                self.asked = now;
                self.chosen = (from + 1) % all.len();
                crate::system::use_keyboard(all[self.chosen].0);
                self.writes(all, from);
            }
            WRITES => {
                // What was asked for by its own key is already said.
                if now.saturating_sub(self.asked) < 700 {
                    return;
                }
                let all = crate::system::languages();
                let Some(is) = all.iter().position(|l| l.0 == crate::system::keyboard_of_front()) else { return };
                let from = std::mem::replace(&mut self.chosen, is);
                self.writes(all, from);
            }
            PROJECT => {
                if self.there() && self.kind == Kind::Project {
                    return self.press(ON);
                }
                let (is, second) = screens();
                (self.chosen, self.light, self.second) = (is, is as f32, second);
                CHOOSES.store(true, Ordering::Relaxed);
                self.come(Kind::Project, WAITS);
            }
            ON | BACK if self.kind == Kind::Project && self.there() => {
                let count = if self.second { 4 } else { 1 };
                self.chosen = (self.chosen + if what == ON { 1 } else { count - 1 }) % count;
                self.until = now + WAITS;
                crate::beat::on(self.hwnd, 1);
            }
            TAKE if self.kind == Kind::Project && self.there() => {
                use_screens(self.chosen);
                self.leave();
            }
            AWAY => self.leave(),
            GONE if self.spout.is_some() => self.leave(),
            _ => {}
        }
    }

    fn there(&self) -> bool {
        self.gone == 0 && unsafe { IsWindowVisible(self.hwnd).as_bool() }
    }

    fn come(&mut self, kind: Kind, stays: u64) {
        let now = ticks();
        if kind != Kind::Project {
            CHOOSES.store(false, Ordering::Relaxed);
        }
        let there = unsafe { IsWindowVisible(self.hwnd).as_bool() };
        if !there {
            let settings = Settings::load();
            let theme = settings.theme_of(crate::settings::NOTCH);
            self.look = Look::read(&theme);
            self.canvas.floats.set(settings.notched());
            if settings.notched() {
                self.look = self.look.floating();
            }
            self.square = theme.square();
            _ = self.canvas.set_fonts(&theme);
            self.cover = None;
            follow(stays);
            (self.spout, self.way) = (crate::notch::spout().map(|_| Rect::default()), Way::default());
        }
        if kind != self.kind || !there {
            self.fresh = now;
            self.hot = None;
        }
        self.kind = kind;
        self.until = now + stays;
        crate::notch::stay(stays + 900);
        if self.gone > 0 {
            // It was going: it comes back from where it is.
            let risen = 1. - (1. - crate::rules::left(now - self.gone).clamp(0., 1.)).cbrt();
            (self.gone, self.born) = (0, now.saturating_sub((risen * crate::rules::GROW) as u64));
        }
        self.to = self.needed();
        if !there {
            (self.size, self.born, self.stepped) = (self.to, now, now);
        }
        unsafe {
            self.put();
            if !there {
                if self.look.sees() { self.canvas.snap() } else { self.canvas.unsnap() }
                self.born = ticks();
                self.canvas.grow_at(None);
                self.paint();
                _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                SetTimer(Some(self.hwnd), 2, 100, None);
            }
        }
        self.stepped = ticks();
        crate::beat::on(self.hwnd, 1);
    }

    fn leave(&mut self) {
        CHOOSES.store(false, Ordering::Relaxed);
        if self.there() {
            self.gone = ticks();
            self.held = false;
            unsafe { _ = ReleaseCapture() };
            crate::beat::on(self.hwnd, 1);
        }
    }

    /// The window has the room of the larger of what it is and what it becomes, on the screen the person is at.
    fn put(&mut self) {
        unsafe {
            let mut mouse = POINT::default();
            _ = GetCursorPos(&mut mouse);
            let front = GetForegroundWindow();
            let screen = if front.is_invalid() { MonitorFromPoint(mouse, MONITOR_DEFAULTTOPRIMARY) } else { MonitorFromWindow(front, MONITOR_DEFAULTTOPRIMARY) };
            let mut about = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            _ = GetMonitorInfoW(screen, &mut about);
            self.canvas.settle(about.rcWork.left + 8, about.rcWork.top + 8);
            let scale = self.canvas.scale();
            let (w, h) = ((self.size.0.max(self.to.0) * scale).ceil() as i32, (self.size.1.max(self.to.1) * scale).ceil() as i32);
            if self.spout.is_some()
                && let Some(n) = crate::notch::home()
            {
                let (nw, nh) = ((n.right - n.left) as f32 / scale, (n.bottom - n.top) as f32 / scale);
                let w = w.max(n.right - n.left);
                let (x, y) = ((n.left + n.right - w) / 2, n.bottom - (LEAD * scale) as i32);
                let edge = (n.bottom - y) as f32 / scale;
                self.canvas.own_rows.set((n.bottom - y) as usize);
                let mid = w as f32 / scale / 2.;
                self.spout = Some(rect(mid - nw / 2., edge - nh, mid + nw / 2., edge));
                HANGS.store((self.to.1 + UNDER) as i32, Ordering::Relaxed);
                self.place = RECT { left: x, top: y, right: x + w, bottom: y + h + (UNDER * scale) as i32 };
                _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), x, y, self.place.right - x, self.place.bottom - y, SWP_NOACTIVATE);
                self.canvas.resize();
                crate::toast::room();
                return;
            }
            self.canvas.own_rows.set(0);
            let gap = (crate::rules::GAP * 2. * scale) as i32;
            let area = about.rcWork;
            let (x, y) = ((area.left + area.right - w) / 2, area.bottom - gap - h);
            self.place = RECT { left: x, top: y, right: x + w, bottom: y + h };
            _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE);
            self.canvas.resize();
        }
    }

    /// One step. False: nothing moves any more.
    fn step(&mut self) -> bool {
        let now = ticks();
        let passed = ((now - self.stepped) as f32).min(60.);
        self.stepped = now;
        let mut risen = self.risen();
        if self.spout.is_some() {
            let on = self.gone == 0;
            if crate::rules::still() {
                self.way = Way::rest(on as u8 as f32);
            }
            let moves = self.way.step(now, on as u8 as f32, if on { pour::OPEN } else { pour::SHUT });
            risen = if on { if moves { 0.5 } else { 1. } } else if self.way.at > 0.02 { 0.5 } else { 0. };
            if !on && HANGS.swap(0, Ordering::Relaxed) > 0 {
                crate::toast::room();
            }
        }
        if self.gone > 0 && risen <= 0. {
            self.gone = 0;
            unsafe {
                _ = ShowWindow(self.hwnd, SW_HIDE);
                _ = KillTimer(Some(self.hwnd), 2);
            }
            return false;
        }
        let follow = |at: f32, aim: f32, near: f32| if (at - aim).abs() < near { aim } else { crate::rules::follow(at, aim, passed) };
        let was = self.size;
        self.size = (follow(self.size.0, self.to.0, 0.4), follow(self.size.1, self.to.1, 0.4));
        self.level = follow(self.level, self.aim, 0.1);
        self.light = follow(self.light, self.chosen as f32, 0.004);
        if self.size == self.to && was != self.to {
            self.put();
        }
        unsafe { _ = InvalidateRect(Some(self.hwnd), None, false) };
        let moving = self.canvas.moving.replace(false);
        moving || self.gone > 0 || risen < 1. || self.size != self.to || self.level != self.aim || self.light != self.chosen as f32 || ((now - self.fresh) as f32) < crate::rules::CONTENT + 3. * crate::rules::AFTER
    }

    fn part(&self, place: usize) {
        if self.spout.is_some() && (self.gone > 0 || self.way.at < 0.98) {
            return self.canvas.part(pour::there(self.way.at, place), 5.);
        }
        self.canvas.part(if self.gone > 0 { 1. } else { crate::rules::content(ticks() - self.fresh, place) }, 5.);
    }

    fn paint(&mut self) {
        let risen = if self.spout.is_some() { 1. } else { self.risen() };
        self.canvas.grow_from(risen, false);
        if !self.canvas.begin(rgb(0, 0.)) {
            return;
        }
        self.canvas.touched(self.hot.and_then(|h| self.zones.iter().rev().find(|z| z.1 == h).map(|z| z.0)));
        if self.canvas.lost.replace(false) {
            self.cover = None;
        }
        let scale = self.canvas.scale();
        let (w, h) = ((self.place.right - self.place.left) as f32 / scale, (self.place.bottom - self.place.top) as f32 / scale);
        self.canvas.mirror(crate::words::arabic(), w);
        let look = self.look;
        let whole = rect((w - self.size.0) / 2., h - self.size.1, (w + self.size.0) / 2., h);
        let whole = if self.spout.is_some() { rect(whole.l, UNDER, whole.r, UNDER + self.size.1) } else { whole };
        let round = if self.square { 0. } else { if self.spout.is_some() { crate::notch::ROUND } else { crate::rules::PANEL }.min(whole.h() / 2.) };
        self.canvas.veil(crate::rules::shown(risen));
        let mut off = 0.;
        let begun = match self.spout {
            Some(from) => {
                let at = self.canvas.poured(from, whole, round, self.way.at, &look);
                // What stands on it goes along with its middle.
                off = ((at.t + at.b) - (whole.t + whole.b)) / 2.;
                let within = self.canvas.within(at, round.min(at.h() / 2.));
                self.canvas.squeeze((at.w() / whole.w()).min(at.h() / whole.h()).min(1.), dot((at.l + at.r) / 2., (at.t + at.b) / 2.));
                within
            }
            None => {
                self.canvas.surface(whole, round, &look);
                false
            }
        };
        let whole = rect(whole.l, whole.t + off, whole.r, whole.b + off);
        self.canvas.push(whole);
        self.zones.clear();
        match self.kind {
            Kind::Sound | Kind::Bright => self.level(whole, round),
            Kind::Language => self.words(whole, round),
            Kind::Project => self.project(whole, round),
        }
        self.canvas.part(1., 0.);
        self.canvas.pop();
        self.canvas.squeeze(1., dot(0., 0.));
        self.canvas.whole_again(begun);
        self.canvas.end();
    }

    fn level(&mut self, whole: Rect, _: f32) {
        let look = self.look;
        let sound = self.kind == Kind::Sound;
        // Alone it is a capsule, whose round ends want a little more room; under a song it stands on the edge of that.
        let edge = if self.song().is_some() { PAD } else { 20. };
        let (l, r) = (whole.l + edge, whole.r - edge);
        self.part(0);
        // The level lies at the foot, so that it stays where it is when a song comes above it.
        let y = whole.b - 4. - LINE;
        let sign = if !sound { 0xE706 } else if self.off { 0xE74F } else { match self.aim as u32 { 0..33 => 0xE993, 33..66 => 0xE994, _ => 0xE995 } };
        let spot = rect(l - 8., y + 8., l + 24., y + 40.);
        if sound {
            if self.hot == Some(Hit::Mute) {
                self.canvas.fill(spot, look.hover, if self.square { 0. } else { crate::rules::ROW });
            }
            self.zones.push((spot, Hit::Mute));
        }
        self.canvas.icon(sign, spot, 16., look.text);
        // Sign, line and number stand 12 apart, whatever the number is.
        let figures = self.canvas.measure(if self.aim > 99.5 { "100" } else if self.aim > 9.5 { "00" } else { "0" }, Font::Strong);
        let track = rect(l + 28., y + LINE / 2. - 3., r - figures - 12., y + LINE / 2. + 3.);
        self.track = (track.l, track.r);
        let at = track.l + track.w() * self.level / 100.;
        let colour = if self.off { look.dim } else { look.accent };
        let round = if self.square { 0. } else { 3. };
        if look.back == DROP {
            self.canvas.slider(track, self.level / 100., &look, self.off, self.over, self.held);
        } else {
            self.canvas.fill(track, look.line, round);
            self.canvas.fill(rect(track.l, track.t, at, track.b), colour, round);
        }
        if look.back != DROP && (self.over || self.held) {
            self.canvas.circle(dot(at, y + LINE / 2.), if self.held { 9. } else { 7. }, colour);
        }
        self.zones.push((rect(track.l - 8., y, track.r + 8., y + LINE), Hit::Track));
        self.canvas.text_in(&format!("{:.0}", self.aim), rect(track.r + 2., y, r, y + LINE), Font::Strong, look.text, Align::Right, false);
        let Some(song) = self.song() else { return };
        // ---- what plays
        self.part(1);
        let card = rect(whole.l + 8., whole.t + 8., whole.r - 8., whole.t + 8. + SONG);
        let round = if self.square { 0. } else { crate::rules::inner(crate::rules::PANEL, 8.) };
        let turn = crate::bar::cover_now();
        if self.cover.as_ref().map(|c| c.0) != Some(turn) {
            self.cover = Some((turn, crate::bar::cover().and_then(|c| self.canvas.bitmap(&c))));
        }
        let art = rect(card.l + 8., card.t + 8., card.l + 52., card.b - 8.);
        match self.cover.as_ref().and_then(|c| c.1.as_ref()) {
            Some(b) => self.canvas.picture(b, art, if self.square { 0. } else { crate::rules::inner(round, 8.) }, 1.),
            None => {
                self.canvas.fill(art, alpha(look.text, 0.08), if self.square { 0. } else { crate::rules::inner(round, 8.) });
                self.canvas.icon(0xE8D6, art, 16., look.dim);
            }
        }
        self.canvas.text(&song.title, rect(art.r + 12., card.t + 11., card.r - 112., card.t + 31.), Font::Strong, look.text);
        self.canvas.text(&song.artist, rect(art.r + 12., card.t + 30., card.r - 112., card.t + 48.), Font::Small, look.dim);
        for (n, sign) in [0xE892u16, if song.playing { 0xE769 } else { 0xE768 }, 0xE893].into_iter().enumerate() {
            let l = card.r - 98.5 + n as f32 * 34.;
            let key = rect(l, card.t + 14., l + 32., card.t + 46.);
            if self.hot == Some(Hit::Song(n)) {
                self.canvas.fill(key, look.hover, if self.square { 0. } else { 16. });
            }
            self.canvas.icon(sign, key, 13., look.text);
            self.zones.push((key, Hit::Song(n)));
        }
    }

    fn words(&mut self, whole: Rect, round: f32) {
        let look = self.look;
        let wide: Vec<f32> = self.languages.iter().map(|l| self.wide(l)).collect();
        let place = |n: usize| {
            let l = whole.l + 8. + wide[..n].iter().sum::<f32>() + 4. * n as f32;
            (l, l + wide[n])
        };
        let (y, b) = (whole.t + 8., whole.b - 8.);
        // The light goes from one to the next and takes its width on the way.
        let (from, part) = (self.light.floor() as usize, self.light.fract());
        let (a, c) = (place(from.min(wide.len() - 1)), place((from + 1).min(wide.len() - 1)));
        self.part(0);
        let round = if self.square { 0. } else { crate::rules::inner(round, 8.) };
        self.canvas.fill(rect(a.0 + (c.0 - a.0) * part, y, a.1 + (c.1 - a.1) * part, b), look.selected, round);
        for n in 0..wide.len() {
            let (l, r) = place(n);
            if self.hot == Some(Hit::Pick(n)) && n != self.chosen {
                self.canvas.fill(rect(l, y, r, b), look.hover, round);
            }
            let ink = if n == self.chosen { look.text } else { look.dim };
            self.canvas.text_in(&self.languages[n].0, rect(l + 8., y, l + 36., b), Font::Strong, if n == self.chosen { look.accent_text } else { look.dim }, Align::Center, false);
            self.canvas.text(&self.languages[n].1, rect(l + 40., y, r - 6., b), Font::Body, ink);
            self.zones.push((rect(l, y, r, b), Hit::Pick(n)));
        }
    }

    fn project(&mut self, whole: Rect, round: f32) {
        let look = self.look;
        let round = if self.square { 0. } else { crate::rules::inner(round, 8.) };
        let place = |n: f32| rect(whole.l + 8. + n * (WAY + 4.), whole.t + 8., whole.l + 8. + WAY + n * (WAY + 4.), whole.b - 8.);
        self.part(0);
        self.canvas.fill(place(self.light), look.selected, round);
        for (n, name) in SCREENS.into_iter().enumerate() {
            let (r, can) = (place(n as f32), n == 0 || self.second);
            if can && self.hot == Some(Hit::Pick(n)) && n != self.chosen {
                self.canvas.fill(r, look.hover, round);
            }
            let ink = if n == self.chosen { look.text } else if can { look.dim } else { look.faint };
            // Two screens side by side: a lit one is filled; showing the same, they lie over each other.
            let (tone, middle, bend) = (if n == self.chosen { look.accent } else { ink }, (r.l + r.r) / 2., if self.square { 0. } else { 3. });
            let apart = if n == 1 { 7. } else { 14. };
            for (side, lit) in [(-1., n != 3), (1., n != 0)] {
                let down = if n == 1 { side * 3. } else { 0. };
                let screen = rect(middle + side * apart - 12., r.t + 21. + down, middle + side * apart + 12., r.t + 38. + down);
                if lit {
                    self.canvas.fill(screen, alpha(tone, tone.a * 0.32), bend);
                }
                self.canvas.stroke(screen, if lit { tone } else { alpha(tone, tone.a * 0.55) }, bend, 1.5);
            }
            self.canvas.text_in(name, rect(r.l + 6., r.t + 52., r.r - 6., r.b - 8.), Font::Small, ink, Align::Center, true);
            if can {
                self.zones.push((r, Hit::Pick(n)));
            }
        }
    }

    fn at(&self, l: LPARAM) -> (f32, Option<Hit>) {
        let scale = self.canvas.scale();
        let p = dot(self.canvas.flip_x((l.0 & 0xFFFF) as i16 as f32 / scale), (l.0 >> 16 & 0xFFFF) as i16 as f32 / scale);
        (p.x, self.zones.iter().find(|z| z.0.has(p)).map(|z| z.1))
    }

    fn slide(&mut self, x: f32) {
        let part = ((x - self.track.0) / (self.track.1 - self.track.0).max(1.)).clamp(0., 1.);
        (self.level, self.aim, self.off) = (part * 100., (part * 100.).round(), part == 0.);
        if self.kind == Kind::Sound {
            crate::system::set_volume(part);
            known((part * 100.).round() as u32, part == 0.);
        } else {
            let part = (part * 100.) as u32;
            LIGHT.store(part as i32, Ordering::Relaxed);
            // One after the other, and only the newest: else an older one could be the last to arrive.
            static WISH: AtomicI32 = AtomicI32::new(-1);
            if WISH.swap(part as i32, Ordering::Relaxed) < 0 {
                std::thread::spawn(|| loop {
                    let to = WISH.load(Ordering::Relaxed);
                    crate::system::own_brightness(Some(to as u32));
                    if WISH.compare_exchange(to, -1, Ordering::Relaxed, Ordering::Relaxed).is_ok() {
                        break;
                    }
                });
            }
        }
        unsafe { _ = InvalidateRect(Some(self.hwnd), None, false) };
    }

    fn click(&mut self, hit: Hit) {
        self.until = ticks() + STAYS;
        match hit {
            Hit::Mute => self.press(MUTE),
            Hit::Song(n) => crate::bar::media_key(match n { 0 => crate::media::Key::Previous, 1 => crate::media::Key::PlayPause, _ => crate::media::Key::Next }),
            Hit::Pick(n) if self.kind == Kind::Project => {
                self.chosen = n;
                self.press(TAKE);
            }
            Hit::Pick(n) => {
                if let Some(l) = crate::system::languages().get(n) {
                    self.chosen = n;
                    crate::system::use_keyboard(l.0);
                    crate::beat::on(self.hwnd, 1);
                }
            }
            Hit::Track => {}
        }
    }

    fn told(&self) -> String {
        format!("visible {}\r\nkind {:?}\r\nlevel {:.0}\r\noff {}\r\nchosen {}\r\nlanguages {}\r\nsecond {}\r\nplace {} {} {} {}\r\n", self.there() as u8, self.kind, self.aim, self.off as u8, self.chosen, self.languages.iter().map(|l| l.0.as_str()).collect::<Vec<_>>().join(","), self.second as u8, self.place.left, self.place.top, self.place.right, self.place.bottom)
    }
}

unsafe extern "system" fn handle(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match message {
            // The foot of the notch is the notch's.
            WM_NCHITTEST if with(|p| p.spout.is_some() && above(l, p.place.top, p.canvas.scale())) == Some(true) => return LRESULT(HTTRANSPARENT as isize),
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
            WM_DO => _ = with(|p| p.press(w.0)),
            WM_BRIGHT => {
                with(|p| {
                    p.aim = w.0 as f32;
                    p.off = false;
                    let kind = if l.0 == 1 { Kind::Sound } else { Kind::Bright };
                    if p.kind != kind || !p.there() {
                        p.level = p.aim;
                    }
                    if kind == Kind::Sound { p.heard() } else { p.come(kind, STAYS) }
                });
            }
            WM_STATE => {
                if let Some(told) = with(|p| p.told()) {
                    _ = std::fs::write(join(&crate::settings::folder(), "pop.txt"), told);
                }
            }
            WM_TIMER if w.0 == 1 => {
                if with(|p| p.step()) == Some(false) {
                    crate::beat::off(hwnd, 1);
                }
            }
            WM_TIMER => {
                with(|p| {
                    let mut mouse = POINT::default();
                    _ = GetCursorPos(&mut mouse);
                    let over = PtInRect(&p.place, mouse).as_bool();
                    if over != p.over {
                        (p.over, p.hot) = (over, p.hot.filter(|_| over));
                        _ = InvalidateRect(Some(hwnd), None, false);
                    }
                    if over || p.held {
                        p.until = p.until.max(ticks() + 900);
                    } else if ticks() >= p.until {
                        p.leave();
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
            WM_MOUSEMOVE => {
                with(|p| {
                    let (x, hot) = p.at(l);
                    if p.held {
                        p.slide(x);
                    }
                    if hot != p.hot {
                        p.hot = hot;
                        leaves(hwnd);
                        _ = InvalidateRect(Some(hwnd), None, false);
                    }
                });
            }
            WM_LBUTTONDOWN => {
                with(|p| {
                    let (x, hit) = p.at(l);
                    p.down = hit;
                    let on = p.zones.iter().find(|z| Some(z.1) == hit && z.1 != Hit::Track).map(|z| z.0);
                    p.canvas.touch(l, on, crate::rules::ROW);
                    if hit == Some(Hit::Track) {
                        p.held = true;
                        SetCapture(hwnd);
                        p.slide(x);
                    }
                });
            }
            WM_CAPTURECHANGED => _ = with(|p| p.held = false),
            WM_LBUTTONUP => {
                with(|p| {
                    p.canvas.let_go();
                    let down = p.down.take();
                    if std::mem::take(&mut p.held) {
                        _ = ReleaseCapture();
                    } else if let Some(hit) = p.at(l).1.filter(|h| down == Some(*h)) {
                        p.click(hit);
                    }
                });
            }
            WM_MOUSEWHEEL => _ = with(|p| if p.kind == Kind::Sound { {
                let turned = clicks(w);
                (0..turned.abs()).for_each(|_| p.press(if turned > 0 { LOUDER } else { QUIETER }));
            } }),
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            _ => return DefWindowProcW(hwnd, message, w, l),
        }
        LRESULT(0)
    }
}

/// Makes the hidden window. On the thread that handles the messages.
pub fn start() {
    std::thread::spawn(listen);
    unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let class = WNDCLASSW { lpfnWndProc: Some(handle), hInstance: instance.into(), lpszClassName: CLASS, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() };
        RegisterClassW(&class);
        let style = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP;
        let Ok(hwnd) = CreateWindowExW(style, CLASS, &h(crate::NAME), WS_POPUP, 0, 0, 320, 60, None, None, Some(instance.into()), None) else { return };
        let theme = Settings::load().theme_of(crate::settings::NOTCH);
        let Ok(canvas) = Canvas::new(hwnd, &theme) else { return };
        let pop = Pop { hwnd, canvas, look: Look::read(&theme), square: false, kind: Kind::Sound, level: 0., aim: 0., off: false, languages: Vec::new(), chosen: 0, asked: 0, light: 0., second: false, cover: None, size: (320., 56.), to: (320., 56.), born: 0, gone: 0, until: 0, stepped: 0, fresh: 0, place: RECT::default(), spout: None, way: Way::default(), zones: Vec::new(), hot: None, over: false, held: false, down: None, track: (0., 1.) };
        THE.with(|s| *s.borrow_mut() = Some(pop));
        WINDOW.store(hwnd.0 as isize, Ordering::Relaxed);
        std::thread::spawn(|| {
            let _com = crate::base::Com::start();
            if let Some((level, off)) = crate::system::volume() {
                known(level, off);
            }
            if let Some(now) = crate::system::own_brightness(None) {
                LIGHT.store(now as i32, Ordering::Relaxed);
            }
        });
    }
}
