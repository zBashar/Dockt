//! Window tiling, the desktop shown by moving the windows aside, and a window that goes down into its icon: everything
//! that moves the windows of other programs. With tiling on, the open windows lie side by side in a layout and make
//! room for each other: every screen in its own, or left alone. A new window takes its place among them, a window
//! pulled over another changes places with it, a gap pulled with the mouse moves both its sides, and with tiling off
//! every window goes back to where it was.
//!
//! All of it runs on a thread of its own, so that the bar never waits for the window of another program. What is seen
//! while they move is `glide`; where they go is `layout`.
use crate::base::ticks;
use crate::glide::{Stage, four, hwnd, monitor, plain, seen};
use crate::layout::*;
use crate::settings::Settings;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Threading::{GetCurrentProcessId, GetCurrentThreadId};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// How long a window is on its way, a new one on its way in, and how much later each next one sets out.
const TIME: f32 = 650.;
const COMES: f32 = 350.;
const NEXT: u64 = 40;
/// How long the windows take to the edges of the screen and back, and one into its icon.
const ASIDE: f32 = 420.;
/// How closely a line in the hand follows it, in thousandths of a second.
const FOLLOWS: f32 = 13.;
/// How long a program that draws in a second step (Chrome, Electron) needs for a picture of a new size.
const DRAWS: u64 = 48;
/// No program is given longer than this to take a size (thousandths of a second), however long it once took.
const HEAVY: f32 = 160.;
const DOWN: f32 = 320.;
/// How long the pictures stay after the last window has arrived, so that it has drawn itself.
const SETTLE: u64 = 90;
/// The same for one that draws nothing while its size changes.
const DRAWN: u64 = 450;
/// How much of each window still shows at the edge while the desktop is in sight, in units that grow with the screen.
const STRIP: f32 = 12.;
/// No place is made smaller than this, before the scale of the screen.
const SMALL: [f32; 2] = [220., 140.];
/// As small as a place gets while there is another way, so that a window in it can still be worked in; and what is tried
/// after that. The layouts that say themselves how many columns there are begin with the second.
const ROOMY: [[f32; 2]; 2] = [[480., 320.], [330., 220.]];

/// What the person wants of tiling.
#[derive(Clone, PartialEq, Default)]
pub struct Plan {
    pub on: bool,
    pub layout: usize,
    /// Screens that have a layout of their own, or none (`None`).
    pub screens: Vec<(u32, Option<usize>)>,
    /// Between two windows, and to the top, right, bottom and left of the room, for each screen; 0: for all others.
    pub pads: Vec<(u32, [u32; 5])>,
    /// What a pulled window does: the others make room at once, only when it is let go, or it stays where it is put.
    pub drag: usize,
    /// Nought: no movement; quick, usual, slow.
    pub speed: usize,
    /// Where a new window goes: last, to the big place, beside the one in front.
    pub join_at: usize,
    /// The others take the room of a window that is closed or put away.
    pub fill: bool,
    /// Programs that are never tiled, and the one that gets the big place.
    pub float: Vec<String>,
    pub big: String,
    /// New windows take a place by themselves.
    pub join: bool,
    /// A window alone on a very wide screen stays in the middle.
    pub alone: bool,
    pub own: Vec<Own>,
    pub keys: Vec<(u32, u32)>,
    /// The colour of the line round the window in use, as Windows writes it, or none.
    pub line: Option<u32>,
}

/// The accent as strong as it was wished: a soft one lies nearer to the grey of the other windows' lines.
fn line_of(s: &Settings) -> Option<u32> {
    if s.tile_line == 0 || !s.tiling {
        return None;
    }
    let a = crate::look::Look::read(&s.theme()).accent;
    let much = if s.tile_line == 1 { 0.55 } else { 1. };
    let c = |v: f32| ((v * much + 0.42 * (1. - much)) * 255.).round() as u32;
    Some(c(a.r) | c(a.g) << 8 | c(a.b) << 16)
}

impl Plan {
    pub fn of(s: &Settings) -> Plan {
        Plan { on: s.tiling, layout: s.layout, screens: s.tile_screens.clone(), pads: s.tile_pads.clone(), drag: s.tile_drag, speed: s.tile_speed, join_at: s.tile_join_at, fill: s.tile_fill, float: s.tile_float.clone(), big: s.tile_big.clone(), join: s.tile_join, alone: s.tile_alone, own: own_layouts(), keys: if s.tile_keys_on && s.tile_used { s.tile_keys.clone() } else { Vec::new() }, line: line_of(s) }
    }

    /// The layout of a screen. None: its windows are left alone.
    pub fn on_screen(&self, key: u32) -> Option<usize> {
        if !self.on {
            return None;
        }
        self.screens.iter().find(|s| s.0 == key).map_or(Some(self.layout), |s| s.1)
    }
}

/// What each key of tiling does, by what people read, and the keys it has at first: the Windows key, Ctrl, Alt and Shift
/// as Windows counts them (8, 2, 1, 4), and the key. All with the Windows key: Ctrl and Alt alone belong to the programs
/// (in Photoshop Ctrl+Alt+F is the last filter), and are what AltGr writes with. None of those that Windows itself uses.
pub const KEYS: [(&str, u32, u32); 14] = [
    ("Go to window on the left", 11, 0x25),
    ("Go to window above", 11, 0x26),
    ("Go to window on the right", 11, 0x27),
    ("Go to window below", 11, 0x28),
    ("Move window left", 13, 0x25),
    ("Move window up", 13, 0x26),
    ("Move window right", 13, 0x27),
    ("Move window down", 13, 0x28),
    ("Take window out of tiling", 9, 0x4F),
    ("Next layout", 9, 0x4E),
    ("Tiling on or off", 9, 0x5A),
    ("Make main window", 9, 0x24),
    ("Main window wider", 9, 0xBB),
    ("Main window narrower", 9, 0xBD),
];

/// Which of them another program has, one bit for each: the settings say so.
pub static OTHERS: AtomicU32 = AtomicU32::new(0);

/// Takes keys for this program. False: another one has them. Asked for without repeats Windows gives keys that are taken
/// a second time, so they are asked for plainly first.
pub fn claim(window: Option<HWND>, id: i32, with: HOT_KEY_MODIFIERS, again: HOT_KEY_MODIFIERS, key: u32) -> bool {
    unsafe {
        if RegisterHotKey(window, id, with, key).is_err() {
            return false;
        }
        if again.0 == 0 {
            return true;
        }
        _ = UnregisterHotKey(window, id);
        RegisterHotKey(window, id, with | again, key).is_ok()
    }
}

/// The keys of the same things until December 2026.
pub const KEYS_BEFORE: [(u32, u32); 14] = [(3, 0x25), (3, 0x26), (3, 0x27), (3, 0x28), (7, 0x25), (7, 0x26), (7, 0x27), (7, 0x28), (3, 0x46), (3, 0x4C), (3, 0x54), (3, 0x0D), (3, 0xBB), (3, 0xBD)];

/// Those that were never changed become the new ones; what somebody chose stays.
pub fn renew(keys: &mut [(u32, u32)]) {
    let chosen: Vec<(u32, u32)> = keys.iter().zip(KEYS_BEFORE).filter(|(k, was)| **k != *was).map(|(k, _)| *k).collect();
    for ((k, was), new) in keys.iter_mut().zip(KEYS_BEFORE).zip(KEYS) {
        if *k == was {
            *k = if chosen.contains(&(new.1, new.2)) { (0, 0) } else { (new.1, new.2) };
        }
    }
}

enum Ask {
    /// The windows go aside, or come back.
    Desktop,
    /// This window is asked for: the others come back too, when they are aside.
    Wanted(isize),
    /// A window into its icon, or out of it.
    Down(isize, Four),
    Up(isize, Four),
    /// The lines pulled by hand go back to where the layouts have them.
    Even,
    /// Two windows change places.
    Swap(isize, isize),
    /// The line at the right (or, when it lies, at the lower) edge of a window goes here, and is let go.
    Pull(isize, bool, f32),
    Pulled,
}

static PLAN: Mutex<Option<Plan>> = Mutex::new(None);
static ASKS: Mutex<Vec<Ask>> = Mutex::new(Vec::new());
static THREAD: AtomicU32 = AtomicU32::new(0);
/// The desktop is in sight because the windows went aside.
static AWAY: AtomicBool = AtomicBool::new(false);
/// The windows that Dockt has put aside, the hindmost first.
static GONE: Mutex<Vec<isize>> = Mutex::new(Vec::new());
/// Dockt is ending: see `ends`.
static ENDS: AtomicBool = AtomicBool::new(false);
/// When the windows last set out to the edges or back, in `ticks`.
static TURNED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static QUIET: AtomicBool = AtomicBool::new(false);
/// What the thread last said about itself, for the tests.
static TOLD: Mutex<String> = Mutex::new(String::new());
const WM_WAKE: u32 = WM_APP + 1;
const WM_EVENT: u32 = WM_APP + 2;

fn wake() {
    if THREAD.load(Ordering::Relaxed) == 0 {
        let (tell, told) = std::sync::mpsc::channel();
        std::thread::spawn(move || run(tell));
        _ = told.recv();
    }
    unsafe { _ = PostThreadMessageW(THREAD.load(Ordering::Relaxed), WM_WAKE, WPARAM(0), LPARAM(0)) };
}

/// Takes over what the settings say.
pub fn set(settings: &Settings) {
    let plan = Plan::of(settings);
    sides(!plan.on);
    let wanted = {
        let mut now = PLAN.lock().unwrap_or_else(|e| e.into_inner());
        let new = now.as_ref() != Some(&plan);
        let was = now.as_ref().is_some_and(|p| p.on || !p.keys.is_empty());
        let on = plan.on || !plan.keys.is_empty();
        *now = Some(plan);
        new && (on || was)
    };
    if wanted {
        wake();
    }
}

/// Another program that puts windows into places of its own is running: its name, and the file that opens its settings.
pub fn other_arranger() -> Option<(&'static str, String)> {
    const FILES: [&str; 7] = ["powertoys.fancyzones.exe", "komorebi.exe", "glazewm.exe", "aquasnap.daemon.exe", "displayfusion.exe", "maxto.exe", "divvy.exe"];
    const NAMES: [&str; 7] = ["FancyZones", "komorebi", "GlazeWM", "AquaSnap", "DisplayFusion", "MaxTo", "Divvy"];
    let (n, file) = crate::procs::running(&FILES)?;
    // FancyZones is a part of PowerToys, which has the settings.
    let file = if n == 0 { crate::procs::running(&["powertoys.exe"]).map_or(file, |f| f.1) } else { file };
    Some((NAMES[n], file))
}

/// The gaps of a screen: its own, or those of all.
pub fn pads_of(all: &[(u32, [u32; 5])], key: u32) -> [u32; 5] {
    all.iter().find(|p| p.0 == key).or(all.iter().find(|p| p.0 == 0)).map_or([crate::settings::PAD_USUAL; 5], |p| p.1)
}

/// Takes gaps over at once, while a slider is pulled: they are saved when it is let go.
pub fn try_pads(pads: &[(u32, [u32; 5])]) {
    if let Some(plan) = PLAN.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        plan.pads = pads.to_vec();
    }
    wake();
}

fn sides_file() -> String {
    crate::base::join(&crate::settings::folder(), "sides-off")
}

/// While Dockt lays out the windows, Windows' own way of doing it by hand is off: the strip that comes out of the top
/// edge as soon as a window is pulled, and the halves at the edges. Only for this sign-in, and put back when the
/// tiling is turned off or Dockt ends. The keys of Windows stay.
pub fn sides(theirs: bool) {
    let file = sides_file();
    let put = |on: bool| unsafe { _ = SystemParametersInfoW(SPI_SETDOCKMOVING, on as u32, Some(on as usize as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
    if theirs {
        if std::fs::remove_file(&file).is_ok() {
            put(true);
        }
        return;
    }
    let mut on = windows::core::BOOL(0);
    unsafe { _ = SystemParametersInfoW(SPI_GETDOCKMOVING, 0, Some(&mut on as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
    if on.as_bool() && std::fs::write(&file, "").is_ok() {
        put(false);
    }
}

/// The windows that lie in the layouts now, for the keys: they are heard on another thread.
static LIE: Mutex<Vec<isize>> = Mutex::new(Vec::new());

/// Whether the window in front lies in a layout.
pub fn holds_front() -> bool {
    let front = unsafe { GetAncestor(GetForegroundWindow(), GA_ROOTOWNER) }.0 as isize;
    LIE.try_lock().is_ok_and(|l| l.contains(&front))
}

/// The window in front goes a place on: 0 left, 1 up, 2 right, 3 down.
pub fn onward(way: usize) {
    unsafe { _ = PostThreadMessageW(THREAD.load(Ordering::Relaxed), WM_HOTKEY, WPARAM(4 + way.min(3)), LPARAM(0)) };
}

fn ask(what: Ask) {
    ASKS.lock().unwrap_or_else(|e| e.into_inner()).push(what);
    wake();
}

/// Shows the desktop, or brings the windows back.
pub fn desktop() {
    ask(Ask::Desktop);
}

/// Dockt brings this window to the front, because somebody asked for it.
pub fn wanted(window: isize) {
    if away() {
        ask(Ask::Wanted(window));
    }
}

/// These two windows change places.
pub fn swap(one: isize, other: isize) {
    ask(Ask::Swap(one, other));
}

/// The right or the lower edge of a window goes here, and what lies beyond it makes room. Only the newest wish counts.
pub fn pull(window: isize, upright: bool, to: f32) {
    if let Ok(mut a) = ASKS.lock() {
        a.retain(|a| !matches!(a, Ask::Pull(..)));
    }
    ask(Ask::Pull(window, upright, to));
}

pub fn pulled() {
    ask(Ask::Pulled);
}

/// Where that edge is meant to be now.
pub fn edge_of(window: isize, upright: bool) -> Option<f32> {
    EDGE.lock().ok().and_then(|e| *e).filter(|e| (e.0, e.1) == (window, upright)).map(|e| e.2)
}
static EDGE: Mutex<Option<(isize, bool, f32)>> = Mutex::new(None);

/// Every column and row has its first share again.
pub fn even() {
    ask(Ask::Even);
}

/// Whether somebody pressed something since the last time this was asked that may bring a window to the front.
fn chosen() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_LWIN, VK_MENU, VK_RBUTTON, VK_RWIN};
    // Every key is asked, so that none is left over for the next time.
    [VK_LBUTTON, VK_RBUTTON, VK_MENU, VK_LWIN, VK_RWIN].iter().filter(|k| unsafe { GetAsyncKeyState(k.0 as i32) } & 1 != 0).count() > 0
}

/// Whether the windows have just been put aside or brought back.
pub fn turned() -> bool {
    ticks().saturating_sub(TURNED.load(Ordering::Relaxed)) < 2500
}

/// Whether the windows are aside.
pub fn away() -> bool {
    AWAY.load(Ordering::Relaxed)
}

/// A window goes down into its icon, which lies at `icon` on the screen.
pub fn down(window: isize, icon: Four) {
    ask(Ask::Down(window, icon));
}

/// A window comes up out of its icon.
pub fn up(window: isize, icon: Four) {
    ask(Ask::Up(window, icon));
}

/// Dockt is about to end and gives its room at the edges back: from here on no window is laid anew and nothing is written
/// down, or the next start would look for the windows at places that they never had.
pub fn ends() {
    ENDS.store(true, Ordering::Relaxed);
}

/// Dockt ends: Windows' own movements are on again for every window.
pub fn leave() {
    sides(true);
    crate::handle::line(0, None);
    // Those that are aside come back first, the hindmost before the others.
    for w in GONE.lock().map(|g| g.clone()).unwrap_or_default() {
        if unsafe { IsIconic(hwnd(w)) }.as_bool() {
            unsafe { _ = ShowWindowAsync(hwnd(w), SW_SHOWNOACTIVATE) };
        }
    }
    crate::tasks::windows().into_iter().for_each(|w| plain(w, false));
}

/// The settings wait for a new key: none of ours may take it.
pub fn hush(on: bool) {
    if QUIET.swap(on, Ordering::Relaxed) != on {
        wake();
    }
}

pub fn told() -> String {
    TOLD.lock().map(|t| t.clone()).unwrap_or_default()
}

// ---------------------------------------------------------------- screens and own layouts

/// A number for a screen that stays the same when it is plugged in again.
pub fn key_of(screen: isize) -> u32 {
    unsafe {
        let mut about = MONITORINFOEXW::default();
        about.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        _ = GetMonitorInfoW(HMONITOR(screen as *mut _), &mut about as *mut _ as *mut MONITORINFO);
        let mut device = DISPLAY_DEVICEW { cb: size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
        // 1: the name of the screen itself, not only of the kind.
        let found = EnumDisplayDevicesW(windows::core::PCWSTR(about.szDevice.as_ptr()), 0, &mut device, 1).as_bool();
        let name = if found && device.DeviceID[0] != 0 { crate::base::text(&device.DeviceID) } else { crate::base::text(&about.szDevice) };
        name.bytes().fold(0x811C_9DC5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193))
    }
}

/// Every screen: its handle, its number and where it lies; the main one first, then from left to right.
pub fn screens() -> Vec<(isize, u32, Four)> {
    unsafe extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> windows::core::BOOL {
        unsafe { (*(l.0 as *mut Vec<isize>)).push(m.0 as isize) };
        true.into()
    }
    let mut all: Vec<isize> = Vec::new();
    unsafe { _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut all as *mut _ as isize)) };
    let mut out: Vec<(isize, u32, Four)> = all.into_iter().map(|m| (m, key_of(m), monitor(m).0)).collect();
    out.sort_by_key(|s| (s.2[0] != 0. || s.2[1] != 0., s.2[0] as i32, s.2[1] as i32));
    out
}

fn own_file() -> String {
    crate::base::join(&crate::settings::folder(), "layouts.txt")
}

/// The layouts drawn by the person: a line for each, its number, the drawing and the name.
pub fn own_layouts() -> Vec<Own> {
    let text = crate::base::words_in(own_file()).unwrap_or_default();
    text.trim_start_matches('\u{feff}')
        .lines()
        .filter_map(|l| {
            let mut parts = l.splitn(3, '\t');
            Some(Own { id: parts.next()?.trim().parse().ok()?, tree: read(parts.next()?)?, name: parts.next()?.trim().to_string() })
        })
        .collect()
}

pub fn keep_layouts(all: &[Own]) {
    let text: String = all.iter().map(|o| format!("{}\t{}\t{}\r\n", o.id, write(&o.tree), o.name.replace(['\t', '\r', '\n'], " "))).collect();
    _ = crate::base::keep(own_file(), text);
}

/// What a layout is called.
pub fn name_of(layout: usize, own: &[Own]) -> String {
    if layout >= OWN { own.iter().find(|o| o.id == layout - OWN).map_or_else(|| LAYOUTS[GOLDEN].into(), |o| o.name.clone()) } else { LAYOUTS[layout.min(LAYOUTS.len() - 1)].into() }
}

// ---------------------------------------------------------------- the windows

struct Tile {
    window: isize,
    /// The file of its program, in small letters.
    program: String,
    /// It draws nothing while a mouse button is held and its size has changed (Illustrator and its family): it gets its new
    /// size only once all is still, and until then a picture of it goes on.
    blank: bool,
    /// It has not got that size yet.
    owed: bool,
    /// The screen it belongs to.
    screen: isize,
    /// Where it was before tiling, and whether it filled the screen.
    before: Four,
    full: bool,
    /// It is on the desktop in use and not put away. One that fills the screen for now keeps its place.
    here: bool,
    large: bool,
    /// It lies in a layout, or the person took it out of all of them.
    tiled: bool,
    float: bool,
    /// It only floats because another one filled the screen when it opened, and joins the others once none does.
    over: bool,
    /// The smallest it can be, as the eye sees it.
    least: [f32; 2],
    /// The room of the screen where it showed that it cannot be smaller: elsewhere, or once that room is another one, it
    /// counts no more.
    learnt: Option<Four>,
    /// It was not where it was sent, and has been asked once more.
    doubt: bool,
    /// It does not let itself be made smaller than it says it can be.
    firm: bool,
    /// Where it should lie, and how it gets there: from where, how fast it was, since when and for how long.
    aim: Option<Four>,
    at: Four,
    from: Four,
    speed: Four,
    since: u64,
    time: f32,
    moving: bool,
    /// It has just opened: it grows, and comes into sight on the way.
    new: bool,
    /// A program has just opened it, and Windows has shown it already: it goes on from there and never leaves sight.
    born: bool,
    /// What was last asked of it, and when: the next step waits until it is done, so that a slow program is never
    /// flooded and always shows its newest place.
    asked: Option<(RECT, u64)>,
    /// How often it was put back after it had moved by itself.
    again: u8,
    /// When it should have arrived.
    late: u64,
    /// See `slow`; looked up once.
    late_drawer: std::cell::OnceCell<bool>,
    /// How long it lately took from being asked for a size to having it, in thousandths of a second.
    pace: std::cell::Cell<f32>,
    come: std::cell::Cell<bool>,
}

fn near(a: Four, b: Four, by: f32) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() <= by)
}

/// The same window in the same column, only higher or lower: while Dockt was not there the taskbar came back, and Windows
/// pushed what would have lain beneath it aside.
fn pushed(is: Four, to: Four, by: f32) -> bool {
    let down = to[1] - is[1];
    down.abs() <= by && near([is[0], is[1] + down, is[2], is[3] + down], to, 2.5)
}

impl Tile {
    /// Its contents come from another process than its window: they follow a new size a moment later.
    fn slow(&self) -> bool {
        // The whole window can be a web page, or hold one, as WhatsApp's does.
        unsafe extern "system" fn each(window: HWND, l: LPARAM) -> windows::core::BOOL {
            let web = crate::tasks::class_of(window).starts_with("Chrome_WidgetWin");
            if web {
                unsafe { *(l.0 as *mut bool) = true };
            }
            (!web).into()
        }
        *self.late_drawer.get_or_init(|| {
            let mut web = crate::tasks::class_of(hwnd(self.window)).starts_with("Chrome_WidgetWin");
            if !web {
                unsafe { _ = EnumChildWindows(Some(hwnd(self.window)), Some(each), LPARAM(&mut web as *mut _ as isize)) };
            }
            web
        })
    }

    /// It has had the time it needs to draw itself at its last size. A heavy program (150 ms for a size) is asked as
    /// seldom as it can follow; its picture glides on meanwhile.
    fn rested(&self, now: u64) -> bool {
        let needs = (self.pace.get() * 1.25).max(if self.slow() { DRAWS as f32 } else { 0. });
        self.asked.is_none_or(|a| now.saturating_sub(a.1) as f32 >= needs)
    }
}

/// Asks a window to go there. False: Windows does not let this program move it.
fn put(tile: &mut Tile, to: Four) -> bool {
    let (_, edge) = seen(tile.window);
    let r = RECT { left: (to[0] + edge[0]).round() as i32, top: (to[1] + edge[1]).round() as i32, right: (to[2] + edge[2]).round() as i32, bottom: (to[3] + edge[3]).round() as i32 };
    if tile.asked.is_some_and(|a| a.0 == r) {
        return true;
    }
    tile.asked = Some((r, ticks()));
    tile.come.set(false);
    // Smaller than it says it can be: then it is not asked first whether it agrees, or Windows would hold it at that size.
    let small = to[2] - to[0] < tile.least[0] - 0.5 || to[3] - to[1] < tile.least[1] - 0.5;
    let how = SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS | if small { SWP_NOSENDCHANGING } else { SET_WINDOW_POS_FLAGS(0) };
    unsafe { SetWindowPos(hwnd(tile.window), None, r.left, r.top, r.right - r.left, r.bottom - r.top, how) }.is_ok()
}

/// Whether what was last asked of it is done, or it had time enough for it.
fn ready(tile: &Tile) -> bool {
    let Some((asked, at)) = tile.asked else { return true };
    let mut now = RECT::default();
    unsafe { _ = GetWindowRect(hwnd(tile.window), &mut now) };
    let took = ticks().saturating_sub(at);
    if now == asked && !tile.come.replace(true) {
        // Slower counts at once, quicker only bit by bit.
        tile.pace.set((took as f32).max(tile.pace.get() * 0.8).min(HEAVY));
    }
    // One that never takes the size it was given is not waited for without end.
    now == asked || took > 400
}

/// Windows that can lie in a layout: those of programs, which can be pulled larger and fill the screen. Small ones that come
/// and go (files being copied, questions, tools, all of one size) stay where their program puts them, as large as they are,
/// and nothing makes room for them.
fn fits(window: isize) -> bool {
    unsafe {
        let style = WINDOW_STYLE(GetWindowLongPtrW(hwnd(window), GWL_STYLE) as u32);
        let more = WINDOW_EX_STYLE(GetWindowLongPtrW(hwnd(window), GWL_EXSTYLE) as u32);
        let owned = GetWindow(hwnd(window), GW_OWNER).is_ok_and(|o| !o.is_invalid() && IsWindowVisible(o).as_bool());
        let mut owner = 0;
        GetWindowThreadProcessId(hwnd(window), Some(&mut owner));
        style.contains(WS_THICKFRAME | WS_MAXIMIZEBOX) && !owned && !more.contains(WS_EX_TOPMOST) && !more.contains(WS_EX_TOOLWINDOW)
            // Files being copied, and the dialogs of Windows, whatever they say about themselves.
            && !matches!(crate::tasks::class_of(hwnd(window)).as_str(), "OperationStatusWindow" | "#32770" | "KeptWork") && GetPropW(hwnd(window), windows::core::w!("KeptPick")).is_invalid() && owner != GetCurrentProcessId()
    }
}

/// The smallest a window says it can be, without its unseen edges.
fn least(window: isize) -> [f32; 2] {
    let mut about = MINMAXINFO::default();
    unsafe {
        let mut out = 0usize;
        if SendMessageTimeoutW(hwnd(window), WM_GETMINMAXINFO, WPARAM(0), LPARAM(&mut about as *mut _ as isize), SMTO_ABORTIFHUNG | SMTO_BLOCK, 40, Some(&mut out)).0 == 0 {
            return [0.; 2];
        }
    }
    let (_, edge) = seen(window);
    [(about.ptMinTrackSize.x as f32 + edge[0] - edge[2]).clamp(0., 4000.), (about.ptMinTrackSize.y as f32 + edge[1] - edge[3]).clamp(0., 3000.)]
}

/// Whether the mouse is in this place. Towards a neighbour a strip of `strip` points does not count, but at the rim of the
/// room there is none: a window carried sideways by its title has the mouse just under the top of the screen all the way.
fn within(p: [f32; 2], r: Four, area: Four, rim: f32, strip: f32) -> bool {
    [0, 1].iter().all(|&i| {
        let low = if (r[i] - area[i]).abs() <= rim { f32::MIN } else { r[i] + strip };
        let high = if (r[i + 2] - area[i + 2]).abs() <= rim { f32::MAX } else { r[i + 2] - strip };
        p[i] >= low && p[i] < high
    })
}

/// The scale of a screen itself. A window can be older than the scale of its screen and tell another one.
pub fn scale_of(screen: isize) -> f32 {
    let (mut x, mut y) = (96, 96);
    unsafe { _ = windows::Win32::UI::HiDpi::GetDpiForMonitor(HMONITOR(screen as _), windows::Win32::UI::HiDpi::MDT_EFFECTIVE_DPI, &mut x, &mut y) };
    x.max(96) as f32 / 96.
}

fn screen_of(window: isize) -> isize {
    unsafe { MonitorFromWindow(hwnd(window), MONITOR_DEFAULTTONEAREST).0 as isize }
}

/// A window in the hand: which, where it and the mouse began, and which of its edges are pulled (none: all of it).
struct Held {
    window: isize,
    from: Four,
    mouse: [f32; 2],
    edges: Option<[bool; 4]>,
    /// The mouse as the line follows it: a hair softer than the hand, so that no single step of the mouse is seen.
    soft: [f32; 2],
    seen: Option<std::time::Instant>,
    /// Every window and its screen in the order they had before, to go back to.
    base: Vec<(isize, isize)>,
    /// The place it would take now: which screen, and which place there (none: a screen without tiling, or an empty
    /// one). The others have made room for it already. And the place the hand is over, since when.
    place: Option<Place>,
    want: Option<(Place, u64)>,
    /// It filled its screen when it was taken.
    filled: bool,
}

type Place = (isize, Option<usize>);

/// The windows gone aside: where each was and where it is now, and for how long it has been going which way.
struct Gone {
    /// Window, home, aside, where it set out from, how fast it was then.
    all: Vec<(isize, Four, Four, Four, Four)>,
    /// True: to the edges; false: home.
    out: bool,
    since: u64,
    moving: bool,
    /// One window would not be put away by us: Windows itself was asked to show the desktop then.
    shown: bool,
    /// The windows themselves have been put away, under their pictures.
    down: bool,
    /// When they were told to go.
    told: u64,
    /// Still pictures of them have been asked for.
    taken: bool,
    /// The window that was in front, to be there again.
    front: isize,
    /// The windows that were already put away before.
    iconic: Vec<isize>,
    /// To the front once all are back.
    then: Option<isize>,
    /// All that were open when it began, those that nobody sees too: Windows gives them the front by itself.
    known: Vec<isize>,
}

/// One window into its icon or out of it.
struct Flight {
    window: isize,
    from: Four,
    to: Four,
    since: u64,
    down: bool,
    /// The window itself has been told.
    told: u64,
    /// When it was told once more to come back.
    again: u64,
}

#[derive(Default)]
struct Tiles {
    /// The order the windows came back in, and when: it is kept for a moment.
    order: Option<(Vec<isize>, u64)>,
    /// A line is being pulled by its handle.
    pulls: bool,
    /// A line between windows was pulled, for the count of pictures.
    pulled: bool,
    plan: Plan,
    /// Every window known, in the order of their places.
    all: Vec<Tile>,
    moved: Moved,
    held: Option<Held>,
    /// Windows that would not be moved: they are left alone.
    left: Vec<isize>,
    rooms: Vec<(isize, Four)>,
    /// Places kept free for windows that were closed or put away: the screen, which place, and the window.
    holes: Vec<(isize, usize, isize)>,
    /// The windows that were open when it was turned on are taken in already.
    settled: bool,
    /// The settings have been read once: what turns it on from now on is the person, not Dockt's own start.
    began: bool,
    /// The lines as they are in the file.
    kept: Moved,
    /// The windows as they are in the other file.
    stands: Vec<Stand>,
    stage: Stage,
    /// The one-window pictures of windows that go into their icon.
    air: Stage,
    flights: Vec<Flight>,
    gone: Option<Gone>,
    /// Since when every window has been where it should be.
    landed: u64,
    /// For the numbers: the time of every picture of the movement now on, and what the last ones came to.
    pictures: Vec<f32>,
    before: Option<std::time::Instant>,
    log: String,
}

/// A window that fills the screen gets its ordinary size back, without coming to the front.
fn open_up(window: isize) {
    let mut place = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    unsafe {
        if GetWindowPlacement(hwnd(window), &mut place).is_ok() {
            place.showCmd = SW_SHOWNOACTIVATE.0 as u32;
            place.flags = WPF_ASYNCWINDOWPLACEMENT;
            if SetWindowPlacement(hwnd(window), &place).is_ok() {
                return;
            }
        }
        _ = ShowWindowAsync(hwnd(window), SW_RESTORE);
    }
}

/// For the numbers of before: the windows themselves move, as they did at first.
fn bare() -> bool {
    static BARE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *BARE.get_or_init(|| std::env::var("DOCKT_BARE").is_ok())
}

/// The way of the windows to the edges: off at once, and a long soft end.
fn swing(part: f32) -> f32 {
    let left = 1. - part.clamp(0., 1.);
    1. - left * left * left * (1. + 3. * part.clamp(0., 1.) * 0.35)
}


fn mouse() -> [f32; 2] {
    let mut p = POINT::default();
    unsafe { _ = GetCursorPos(&mut p) };
    [p.x as f32, p.y as f32]
}

/// Windows' own way to show the desktop and to bring everything back: so whatever happens to this program, every window
/// is one press of Windows+D away, with its place and its order.
fn toggle_desktop() {
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Shell::{IShellDispatch4, Shell};
    unsafe {
        let _com = crate::base::Com::start();
        if let Ok(shell) = CoCreateInstance::<_, IShellDispatch4>(&Shell, None, CLSCTX_INPROC_SERVER | CLSCTX_LOCAL_SERVER) {
            _ = shell.ToggleDesktop();
        }
    }
}

/// Whether the desktop can be used now, with none of these windows over it. Only they count: others may lie there for ever
/// that nobody sees, such as an empty one over all screens, and waiting for those kept the covers up for two seconds,
/// in which a file on the desktop could be seen but not taken.
fn desktop_is_up(all: &[isize]) -> bool {
    unsafe {
        let mut at = GetTopWindow(None).ok();
        while let Some(w) = at.filter(|w| !w.is_invalid()) {
            if IsWindowVisible(w).as_bool() {
                let class = crate::tasks::class_of(w);
                if class == "Progman" || class == "WorkerW" {
                    return true;
                }
                if all.contains(&(w.0 as isize)) && crate::tasks::on_taskbar(w) && !IsIconic(w).as_bool() {
                    return false;
                }
            }
            at = GetWindow(w, GW_HWNDNEXT).ok();
        }
        true
    }
}

impl Tiles {
    /// The room for windows on a screen, and half the gap there.
    fn room(&self, screen: isize) -> (Four, f32) {
        let s = scale_of(screen);
        let [between, top, right, bottom, left] = pads_of(&self.plan.pads, key_of(screen)).map(|p| p as f32 * s);
        let half = (between / 2.).round();
        // The strips of the notch and of the dock end a little beyond what is seen of them. That air is part of the gap, or
        // it would be wider there than at the sides.
        let (all, r) = monitor(screen);
        let top = if r[1] > all[1] { (top - crate::kit::NOTCH_GAP * s).max(0.) } else { top };
        let bottom = if r[3] < all[3] { (bottom - crate::dock::OVER * s).max(0.) } else { bottom };
        let right = if r[2] < all[2] { (right - crate::dock::OVER * s).max(0.) } else { right };
        let left = if r[0] > all[0] { (left - crate::dock::OVER * s).max(0.) } else { left };
        // Every window keeps half the gap at each of its sides, also at the edge: so there it is taken off again.
        ([r[0] + left.round() - half, r[1] + top.round() - half, r[2] - right.round() + half, r[3] - bottom.round() + half], half)
    }

    /// How long a movement takes at the speed that was chosen.
    fn long(&self, time: f32) -> f32 {
        if crate::rules::still() { 0. } else { time * [0., 0.6, 1., 1.6][self.plan.speed.min(3)] }
    }

    /// Which place of the layout each of these windows of a screen has: the free ones are left out.
    fn slots(&self, screen: isize, count: usize) -> Vec<usize> {
        let free = |n: &usize| !self.holes.iter().any(|h| h.0 == screen && h.1 == *n);
        (0..).filter(free).take(count).collect()
    }

    /// How many places the layout of a screen has with so many windows.
    fn places(&self, screen: isize, count: usize) -> usize {
        self.slots(screen, count).last().map_or(0, |l| l + 1).max(count + self.holes.iter().filter(|h| h.0 == screen).count())
    }

    fn rule(&self, screen: isize) -> Option<usize> {
        self.plan.on_screen(key_of(screen))
    }

    fn float(&self, program: &str) -> bool {
        self.plan.float.iter().any(|f| f == program)
    }

    /// Looks which windows there are now. True: something is another way than before.
    fn look(&mut self) -> bool {
        let open: Vec<isize> = crate::tasks::windows().into_iter().filter(|w| fits(*w) && !self.left.contains(w)).collect();
        let mut changed = false;
        // Where each one lay, for the places that are to stay free.
        let mut was: Vec<(isize, isize, usize)> = Vec::new();
        if self.plan.fill {
            self.holes.clear();
        } else {
            let mut screens: Vec<isize> = self.all.iter().map(|t| t.screen).collect();
            screens.sort();
            screens.dedup();
            for s in screens {
                let mine = self.on_screen(s);
                was.extend(mine.iter().zip(self.slots(s, mine.len())).filter(|(i, _)| self.all[**i].tiled).map(|(i, slot)| (self.all[*i].window, s, slot)));
            }
        }
        self.all.retain(|t| {
            let there = unsafe { IsWindow(Some(hwnd(t.window))) }.as_bool();
            changed |= !there && t.here;
            there
        });
        for t in &mut self.all {
            let here = open.contains(&t.window) && unsafe { !IsIconic(hwnd(t.window)).as_bool() };
            let large = here && unsafe { IsZoomed(hwnd(t.window)) }.as_bool();
            if here != t.here {
                changed = true;
                t.here = here;
                // Its program made something else of it that no layout is for, a moment after it opened: it is as large again
                // as it was, where it was.
                let stays = !here && t.tiled && unsafe { IsWindowVisible(hwnd(t.window)).as_bool() && !IsIconic(hwnd(t.window)).as_bool() } && !fits(t.window);
                // It may have come back on another screen.
                if here {
                    t.screen = screen_of(t.window);
                }
                // Back from the taskbar it goes to its place from where it comes up.
                (t.asked, t.moving, t.aim, t.at) = (None, false, None, seen(t.window).0);
                if stays {
                    t.tiled = false;
                    put(t, t.before);
                    plain(t.window, false);
                }
            }
            if large != t.large {
                t.large = large;
                if !large && t.tiled {
                    // Small again: back to its place, which was kept for it.
                    changed = true;
                    (t.asked, t.moving, t.aim, t.at) = (None, false, None, seen(t.window).0);
                } else if large {
                    t.moving = false;
                }
            }
        }
        for (window, screen, slot) in was {
            // On another desktop of Windows it is still open: no place is kept for it here.
            let elsewhere = unsafe { IsWindowVisible(hwnd(window)).as_bool() && !IsIconic(hwnd(window)).as_bool() };
            if !elsewhere && !self.all.iter().any(|t| t.window == window && t.here) {
                self.holes.push((screen, slot, window));
            }
        }
        let back: Vec<isize> = self.all.iter().filter(|t| t.here).map(|t| t.window).collect();
        self.holes.retain(|h| !back.contains(&h.2));
        for window in open {
            if self.all.iter().any(|t| t.window == window) || unsafe { IsIconic(hwnd(window)).as_bool() } {
                continue;
            }
            let full = unsafe { IsZoomed(hwnd(window)) }.as_bool();
            let mut place = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
            unsafe { _ = GetWindowPlacement(hwnd(window), &mut place) };
            let at = seen(window).0;
            let before = if full {
                // Windows counts that place from the corner of the room for windows, and with the unseen edges.
                let (all, room) = monitor(screen_of(window));
                let (r, x, y, edge) = (four(place.rcNormalPosition), room[0] - all[0], room[1] - all[1], (7. * scale_of(screen_of(window))).round());
                [r[0] + x + edge, r[1] + y, r[2] + x - edge, r[3] + y - edge]
            } else {
                at
            };
            let file = crate::tasks::program_of(hwnd(window)).to_lowercase();
            let (screen, program, blank) = (screen_of(window), crate::base::leaf(&file).to_string(), file.split(['\\', '/']).any(|p| p.starts_with("adobe")));
            // Over one that fills the screen it opens as large as its program wants it: a place in the layout beneath would
            // be a small window in the middle of nowhere.
            let over = self.settled && self.all.iter().any(|t| t.here && t.large && t.screen == screen);
            let float = self.float(&program) || (self.settled && !self.plan.join);
            let over = over && !float;
            let float = float || over;
            // One that opens as large as the screen joins the others too, once tiling is on.
            let joins = full && self.settled && !float && self.rule(screen).is_some();
            let t = Tile { window, screen, before, full, here: true, large: full && !joins, tiled: false, float, over, least: least(window), learnt: None, doubt: false, firm: false, aim: None, at, from: at, speed: [0.; 4], since: 0, time: TIME, moving: false, new: self.settled, born: self.settled, asked: None, again: 0, late: 0, late_drawer: Default::default(), pace: Default::default(), come: Default::default(), program, blank, owed: false };
            if joins {
                open_up(window);
            }
            // The program for the big place goes first on its screen.
            let hole = (0..self.holes.len()).filter(|&i| self.holes[i].0 == screen && !float).min_by_key(|&i| self.holes[i].1);
            let place = if !self.plan.big.is_empty() && t.program == self.plan.big {
                0
            } else if let Some(hole) = hole {
                // A place that was kept free is taken first.
                let slot = self.holes.remove(hole).1;
                let mine = self.on_screen(screen);
                let before = slot - self.holes.iter().filter(|h| h.0 == screen && h.1 < slot).count().min(slot);
                mine.get(before).copied().unwrap_or(self.all.len())
            } else if !self.settled {
                self.all.len()
            } else {
                match self.plan.join_at {
                    1 => 0,
                    // Beside the one that was in front before it came.
                    2 => crate::tasks::windows().iter().filter(|w| **w != window).find_map(|w| self.all.iter().position(|t| t.window == *w && t.here && t.tiled && t.screen == screen)).map_or(self.all.len(), |i| i + 1),
                    _ => self.all.len(),
                }
            };
            self.all.insert(place, t);
            changed = true;
        }
        for i in 0..self.all.len() {
            if self.all[i].over && self.all[i].here && !self.all[i].large && !self.all.iter().any(|t| t.here && t.large && t.screen == self.all[i].screen) {
                (self.all[i].over, self.all[i].float) = (false, false);
                changed = true;
            }
        }
        changed
    }

    /// Dockt has just started and tiling was on before: the windows still lie as they lay. Each keeps the place it is in,
    /// and one that fills the screen goes on doing so.
    fn found(&mut self) {
        let screens: Vec<isize> = screens().into_iter().map(|s| s.0).collect();
        for screen in screens {
            let Some(layout) = self.rule(screen) else { continue };
            self.all.iter_mut().filter(|t| t.screen == screen).for_each(|t| t.large = t.full);
            let mine = self.on_screen(screen);
            let mut stood = self.known(screen, layout, &mine).or_else(|| self.stood(screen, layout, mine.clone()));
            // One or two that lie over the others were put there by the person: without them all the rest is in its place.
            if !stood.as_ref().is_some_and(|s| s.2) && mine.len() <= 12 {
                let own = mine.iter().copied().filter(|&i| !self.all[i].full).collect::<Vec<_>>();
                let pairs = own.iter().enumerate().flat_map(|(n, &a)| own[n + 1..].iter().map(move |&b| [a, b]));
                let without = own.iter().map(|&a| [a, a]).chain(pairs).find_map(|off| {
                    let rest: Vec<usize> = mine.iter().copied().filter(|i| !off.contains(i)).collect();
                    let all = rest.iter().any(|&i| !self.all[i].full);
                    self.stood(screen, layout, rest).filter(|s| all && s.2).map(|s| (off, s))
                });
                if let Some((off, rest)) = without {
                    off.into_iter().for_each(|i| self.all[i].float = true);
                    stood = Some(rest);
                }
            }
            let Some((order, plan, _)) = stood else { continue };
            for (n, to) in plan {
                let t = &mut self.all[order[n]];
                if !t.full && !t.float && near(t.at, to, 2.5) {
                    (t.aim, t.tiled) = (Some(to), true);
                }
            }
            // Out of the list and in again at the same spots of it, in the order of the places.
            let mut spots = order.clone();
            spots.sort_unstable();
            let mut taken: Vec<Option<Tile>> = std::mem::take(&mut self.all).into_iter().map(Some).collect();
            let own: Vec<Option<Tile>> = order.iter().map(|&i| taken[i].take()).collect();
            for (at, t) in spots.into_iter().zip(own) {
                taken[at] = t;
            }
            self.all = taken.into_iter().flatten().collect();
        }
    }

    /// The windows as they were written down before Dockt ended, when they still lie about there (Windows moves them a
    /// little as soon as Dockt's own room at the edge is free): their order, and which of them lay outside the layout.
    fn known(&mut self, screen: isize, layout: usize, mine: &[usize]) -> Option<(Vec<usize>, Vec<(usize, Four)>, bool)> {
        let far = 120. * scale_of(screen);
        let of = |t: &Tile| self.stands.iter().position(|s| s.window == t.window && s.program == t.program);
        let mut rest: Vec<(usize, usize)> = Vec::new();
        let (mut off, mut moved) = (Vec::new(), 0);
        for &i in mine {
            let t = &self.all[i];
            match of(t) {
                Some(n) if self.stands[n].float => off.push(i),
                Some(n) => {
                    moved += (!t.full && !near(t.at, self.stands[n].at, 2.5) && !pushed(t.at, self.stands[n].at, far)) as usize;
                    rest.push((n, i));
                }
                None => {
                    moved += !t.full as usize;
                    rest.push((usize::MAX, i));
                }
            }
        }
        if rest.is_empty() || moved * 3 > rest.len() {
            return None;
        }
        let room = self.room(screen).0;
        for (n, i) in &rest {
            // How small it can be was learnt by trying.
            if let Some(s) = self.stands.get(*n).filter(|s| s.least[0] > self.all[*i].least[0] + 0.5 || s.least[1] > self.all[*i].least[1] + 0.5) {
                (self.all[*i].least, self.all[*i].learnt) = (s.least, Some(room));
            }
        }
        off.into_iter().for_each(|i| self.all[i].float = true);
        rest.sort();
        let order: Vec<usize> = rest.into_iter().map(|r| r.1).collect();
        let plan = self.plan_of(screen, layout, &order);
        Some((order, plan, true))
    }

    /// Where every window stands, written down for the next start.
    fn keep_stands(&mut self) {
        if self.held.is_some() || self.pulls || !self.settled || self.gone.is_some() || ENDS.load(Ordering::Relaxed) {
            return;
        }
        let all: Vec<Stand> = self.all.iter().filter(|t| t.here && (t.tiled || t.large || t.float && !t.over)).map(|t| Stand { window: t.window, float: t.float, at: if t.float { [0.; 4] } else { t.aim.unwrap_or(t.at).map(f32::round) }, least: t.least.map(f32::round), program: t.program.clone() }).collect();
        if all == self.stands {
            return;
        }
        _ = crate::base::keep(stands_file(), all.iter().map(Stand::line).collect::<Vec<_>>().join("\r\n"));
        self.stands = all;
    }

    /// The order in which these windows stand in the layout now, the places they would have in that order, and whether
    /// each is in its place already.
    fn stood(&self, screen: isize, layout: usize, mut mine: Vec<usize>) -> Option<(Vec<usize>, Vec<(usize, Four)>, bool)> {
        // How small each can be says which place it can have, so the places may be others once the order is.
        for _ in 0..4 {
            let plan = self.plan_of(screen, layout, &mine);
            let is: Vec<Four> = mine.iter().map(|&i| if self.all[i].full { self.all[i].before } else { self.all[i].at }).collect();
            let order = crate::layout::stands(&plan, &is)?;
            if order.iter().enumerate().all(|(n, o)| n == *o) {
                let all = plan.len() == mine.len() && plan.iter().all(|(n, to)| self.all[mine[*n]].full || near(is[*n], *to, 2.5) || pushed(is[*n], *to, 120. * scale_of(screen)));
                return Some((mine, plan, all));
            }
            mine = order.into_iter().map(|o| mine[o]).collect();
        }
        let plan = self.plan_of(screen, layout, &mine);
        Some((mine, plan, false))
    }

    /// Every window on this screen that has a place, in order.
    fn on_screen(&self, screen: isize) -> Vec<usize> {
        (0..self.all.len()).filter(|&i| self.all[i].here && !self.all[i].float && self.all[i].screen == screen).collect()
    }

    /// The layout of a screen as these windows need it: which place each has, and which of them share the place of
    /// another (wholly behind it, since the screen is too small for all of them). And how small each place can be.
    fn tree_of(&self, screen: isize, layout: usize, mine: &[usize]) -> (Node, Vec<(usize, usize)>, Vec<[f32; 2]>) {
        let (area, half) = self.room(screen);
        let (slots, count) = (self.slots(screen, mine.len()), self.places(screen, mine.len()));
        let tiny = SMALL.map(|s| s * scale_of(screen));
        let sizes = |hard: bool| -> Vec<[f32; 2]> {
            (0..count).map(|n| slots.iter().position(|s| *s == n).map_or(tiny, |k| {
                let t = &self.all[mine[k]];
                [0, 1].map(|i| if hard && !t.firm { tiny[i] } else { t.least[i].max(tiny[i]) })
            })).collect()
        };
        // As small as each says it can be; and only if that is not enough, smaller than that.
        let mut need = sizes(false);
        // Places to work in, as long as there is room for that. One drawn by hand is as it was drawn.
        if layout < OWN && count > 1 {
            for roomy in &ROOMY[(layout != GOLDEN) as usize..] {
                let wish = roomy.map(|r| r * scale_of(screen));
                if let Some(tree) = crate::layout::roomy(layout, count, &self.plan.own, area, half, &need, wish) {
                    return (tree, Vec::new(), need);
                }
            }
        }
        let (mut tree, mut behind) = arrange(layout, count, &self.plan.own, area, half, &need);
        if !behind.is_empty() {
            let hard = sizes(true);
            let other = arrange(layout, count, &self.plan.own, area, half, &hard);
            if other.1.len() < behind.len() {
                need = hard;
                (tree, behind) = other;
            }
        }
        for (one, other) in &behind {
            need[*other] = [0, 1].map(|i| need[*other][i].max(need[*one][i]));
        }
        (tree, behind, need)
    }

    /// The places of the windows of a screen.
    fn plan_of(&self, screen: isize, layout: usize, mine: &[usize]) -> Vec<(usize, Four)> {
        let (area, half) = self.room(screen);
        let (slots, count) = (self.slots(screen, mine.len()), self.places(screen, mine.len()));
        let (tree, behind, sizes) = self.tree_of(screen, layout, mine);
        let key = key_of(screen);
        let mut out = Vec::new();
        lay(&tree, area, half, &|id, at| self.moved.get(&(key, layout, id)).copied().unwrap_or(at), &sizes, &mut out);
        for (one, other) in behind {
            if let Some(r) = out.iter().find(|o| o.0 == other).map(|o| o.1) {
                out.push((one, r));
            }
        }
        out = out.into_iter().filter_map(|(n, r)| Some((slots.iter().position(|s| *s == n)?, r))).collect();
        let (w, h) = (area[2] - area[0], area[3] - area[1]);
        if count == 1 && self.plan.alone && w / h.max(1.) > 2.2 {
            // Alone on a very wide screen: in the middle, not stretched over all of it.
            let wide = (h * 1.6).max(sizes[0][0]).min(w);
            // Nobody may be there: a place that is kept free counts too.
            if let Some(one) = out.first_mut() {
                one.1 = [area[0] + (w - wide) / 2., one.1[1], area[0] + (w + wide) / 2., one.1[3]];
            }
        }
        // None of them reaches over the edge, even when there is not enough room for all.
        for (_, r) in &mut out {
            for i in 0..2 {
                let over = (r[i + 2] - (area[i + 2] - half)).max(0.).min(r[i] - area[i] - half).max(0.);
                (r[i], r[i + 2]) = (r[i] - over, r[i + 2] - over);
            }
        }
        out.sort_by_key(|o| o.0);
        out
    }

    /// Sends a window on its way.
    fn send(&mut self, i: usize, to: Four, time: f32, wait: u64) {
        let smooth = self.stage.up();
        let t = &mut self.all[i];
        let now = ticks();
        if !t.moving {
            t.speed = [0.; 4];
            if !smooth || self.landed == 0 && self.stage.since == now.max(1) {
                t.at = seen(t.window).0;
            }
        } else if now >= t.since && t.time > 0. {
            // Still on its way: it goes on from where it is, as fast as it is.
            let (p, step) = ((now - t.since) as f32 / t.time, 8. / t.time);
            if let Some(aim) = t.aim {
                t.speed = [0, 1, 2, 3].map(|i| (bent(t.from[i], aim[i], t.speed[i], p + step, t.time) - bent(t.from[i], aim[i], t.speed[i], p, t.time)) / 8.);
            }
        }
        (t.from, t.aim, t.time, t.since) = (t.at, Some(to), time, now + wait);
        (t.moving, t.asked, t.again, t.late, t.owed) = (true, None, 0, 0, false);
        self.landed = 0;
        if smooth && t.blank && !t.new {
            if !self.stage.slow.contains(&t.window) {
                self.stage.slow.push(t.window);
            }
            self.stage.print(&[t.window]);
        }
    }

    /// Covers the screens on which something is about to move with live pictures. Without them (switched off, or a
    /// window has none) the windows themselves move.
    fn cover(&mut self, screens: &[isize]) {
        if bare() || self.long(1.) == 0. || screens.is_empty() {
            return;
        }
        let fresh = !self.stage.up();
        let mut all: Vec<isize> = screens.to_vec();
        all.extend(self.all.iter().filter(|t| t.moving && t.here).map(|t| t.screen));
        all.sort();
        all.dedup();
        if self.stage.cover(&all) && fresh {
            self.pictures.clear();
            self.before = None;
            for t in &self.all {
                if t.here {
                    plain(t.window, true);
                }
            }
        }
    }

    /// Sends every window to its place. `live`: at once, without a way, as when a gap is pulled.
    fn lay(&mut self, live: bool) {
        if ENDS.load(Ordering::Relaxed) {
            return;
        }
        let mut screens: Vec<isize> = self.all.iter().filter(|t| t.here).map(|t| t.screen).collect();
        screens.sort();
        screens.dedup();
        let mut go: Vec<(usize, Four)> = Vec::new();
        let mut home: Vec<usize> = Vec::new();
        self.rooms.clear();
        for &screen in &screens {
            let room = self.room(screen).0;
            for t in self.all.iter_mut().filter(|t| t.here && t.screen == screen && t.learnt.is_some_and(|r| r != room)) {
                (t.least, t.learnt) = (least(t.window), None);
            }
            self.rooms.push((screen, room));
            let Some(layout) = self.rule(screen) else {
                home.extend((0..self.all.len()).filter(|&i| self.all[i].here && self.all[i].tiled && self.all[i].screen == screen));
                continue;
            };
            home.extend((0..self.all.len()).filter(|&i| self.all[i].here && self.all[i].tiled && self.all[i].float && self.all[i].screen == screen));
            let mine = self.on_screen(screen);
            for (n, to) in self.plan_of(screen, layout, &mine) {
                if let Some(&i) = mine.get(n) {
                    go.push((i, to));
                }
            }
        }
        let held = self.held.as_ref().map(|h| h.window);
        home.retain(|&i| held != Some(self.all[i].window));
        go.retain(|(i, to)| {
            let t = &mut self.all[*i];
            t.tiled = true;
            !(t.large && t.aim.is_some()) && !t.aim.is_some_and(|a| near(a, *to, 0.5))
        });
        if go.is_empty() && home.is_empty() {
            return;
        }
        let mut touched: Vec<isize> = go.iter().map(|g| self.all[g.0].screen).chain(home.iter().map(|h| self.all[*h].screen)).collect();
        // Where it comes from can be another screen than where it goes.
        touched.extend(go.iter().map(|g| screen_of(self.all[g.0].window)));
        self.cover(&touched);
        // Both sides of a line that was let go settle together, else the gap between them would open for a moment.
        let next = if self.pulled { 0 } else { NEXT };
        let mut turn = 0;
        for (i, to) in go {
            if self.all[i].large {
                // It fills the screen for now: only its place is known.
                self.all[i].aim = Some(to);
                continue;
            }
            if held == Some(self.all[i].window) {
                (self.all[i].aim, self.all[i].at) = (Some(to), if live { to } else { self.all[i].at });
                continue;
            }
            if live && self.all[i].aim.is_some() {
                let t = &mut self.all[i];
                (t.aim, t.at, t.from, t.time, t.since, t.moving, t.speed) = (Some(to), to, to, 0., ticks(), true, [0.; 4]);
                self.landed = 0;
                continue;
            }
            let new = std::mem::take(&mut self.all[i].new);
            if new {
                // Brought up from the dock it grows out of its icon, else out of the lower middle of its place.
                let stands = self.all[i].born.then(|| seen(self.all[i].window).0).filter(|s| s[2] - s[0] > 60. && s[3] - s[1] > 40.);
                self.all[i].born = stands.is_some();
                let from = stands.or_else(|| icon_of(self.all[i].window)).unwrap_or_else(|| {
                    let (w, h, middle) = ((to[2] - to[0]) * 0.72, (to[3] - to[1]) * 0.72, (to[0] + to[2]) / 2.);
                    [middle - w / 2., to[3] - h, middle + w / 2., to[3]]
                });
                self.send(i, to, self.long(COMES), 0);
                let t = &mut self.all[i];
                (t.at, t.from, t.new) = (from, from, true);
                continue;
            }
            self.send(i, to, self.long(TIME), turn * next);
            turn += 1;
        }
        for i in home {
            // Out of the layout: back to where it was before, one a little after the other.
            self.all[i].tiled = false;
            let to = if self.all[i].full { monitor(self.all[i].screen).1 } else { self.all[i].before };
            self.send(i, to, self.long(TIME), turn * next);
            turn += 1;
        }
    }

    /// One step of all that moves.
    fn step(&mut self) {
        let now = ticks();
        let smooth = self.stage.up();
        // A line in the hand: programs that draw late get the time to do it, their picture goes on meanwhile.
        let live = self.held.is_some() || self.pulls;
        // Looked at with every step: seen only when the next size is due, the wait itself would count as the program's own
        // slowness, and each wait would be longer than the one before.
        self.all.iter().filter(|t| !t.come.get()).for_each(|t| _ = ready(t));
        let mut lost = Vec::new();
        for t in &mut self.all {
            let Some(aim) = t.aim.filter(|_| t.moving) else { continue };
            let part = if now < t.since { 0. } else if t.time <= 0. { 1. } else { (now - t.since) as f32 / t.time };
            t.at = if part >= 1. { aim } else { [0, 1, 2, 3].map(|i| bent(t.from[i], aim[i], t.speed[i], part, t.time)) };
            if smooth && let Some(h) = self.stage.host(t.window) {
                h.at = t.at;
                h.zoom = t.new && !t.born;
                h.there = if t.new && !t.born { (part * 1.8).clamp(0., 1.) } else { 1. };
            }
            if now < t.since {
                continue;
            }
            if smooth && t.blank && !t.new {
                if part >= 1. {
                    (t.moving, t.owed) = (false, true);
                }
                continue;
            }
            // A new window gets its last size at once and only its picture grows: so it is drawn before it is seen.
            // One that gets larger is asked for its last size at once too: its contents are laid out anew one time, early,
            // and the frame grows over them. One that gets smaller is so when most of the way is done. Under the pictures each lies at its
            // own new place from the start: one that another covers wholly on the way (a browser's) stops drawing itself.
            let to = if t.new {
                aim
            } else if smooth {
                let all = monitor(t.screen).0;
                let mut to = aim;
                for i in [0, 1] {
                    // Two sizes at the most on the whole way: every new one is much work for a browser.
                    let long = (aim[i + 2] - aim[i]).max(if part < 0.5 { t.from[i + 2] - t.from[i] } else { 0. });
                    // Not over the edge of its screen: Windows would count it to the next one.
                    to[i] = aim[i].min(all[i + 2] - long).max(all[i].min(aim[i]));
                    to[i + 2] = to[i] + long;
                }
                to
            } else {
                t.at
            };
            if part >= 1. {
                if live && smooth && !t.rested(now) {
                    continue;
                }
                if ready(t) || !smooth {
                    if !put(t, aim) {
                        lost.push(t.window);
                    }
                    (t.moving, t.new, t.born, t.late) = (false, false, false, now);
                }
            } else if ready(t) && t.rested(now) && !put(t, to) {
                lost.push(t.window);
            }
        }
        if smooth {
            self.stage.printing();
            self.along();
            self.stage.draw();
        }
        if !lost.is_empty() {
            for w in &lost {
                self.stage.drop_host(*w);
            }
            self.all.retain(|t| !lost.contains(&t.window));
            self.left.extend(lost);
            self.lay(false);
        }
    }

    /// The panels of a program stay within its picture, as they do once it has its new size.
    fn along(&mut self) {
        let all: Vec<isize> = self.all.iter().filter(|t| t.blank && t.here && t.tiled && (t.moving || t.owed || t.late > 0)).map(|t| t.window).collect();
        if all.is_empty() {
            return;
        }
        for h in &mut self.stage.hosts {
            let Some(at) = crate::glide::leader(h.window, &all).and_then(|w| self.all.iter().find(|t| t.window == w)).map(|t| t.at) else { continue };
            let is = seen(h.window).0;
            let to = [0, 1].map(|i| is[i].min(at[i + 2] - (is[i + 2] - is[i]) - 8.).max(at[i]));
            h.at = [to[0], to[1], to[0] + is[2] - is[0], to[1] + is[3] - is[1]];
        }
    }

    /// Those that wait for their new size get it now. True: there were some.
    fn owe(&mut self) -> bool {
        let mut some = false;
        for t in self.all.iter_mut().filter(|t| t.owed) {
            t.owed = false;
            if let Some(aim) = t.aim {
                _ = put(t, aim);
                t.late = ticks();
                some = true;
            }
        }
        some
    }

    /// When all have arrived: the pictures go as soon as the windows under them are where they are seen.
    fn land(&mut self) {
        if self.all.iter().any(|t| t.moving) || self.held.is_some() || self.gone.is_some() {
            return;
        }
        if self.all.iter().any(|t| t.owed) {
            // Its picture first: the live one goes as soon as its size changes.
            if !self.stage.printing() {
                self.owe();
            }
            return;
        }
        let now = ticks();
        let rooms = self.rooms.clone();
        let mut waits = false;
        let mut grown = false;
        for t in self.all.iter_mut().filter(|t| t.here && t.late > 0) {
            let Some(aim) = t.aim else { continue };
            let is = seen(t.window).0;
            if near(is, aim, 1.6) {
                (t.late, t.doubt) = (0, false);
                continue;
            }
            if now - t.late < 260 {
                waits = true;
                continue;
            }
            if !std::mem::replace(&mut t.doubt, true) {
                // Perhaps it only had no time yet, or Windows moved it since: it is asked once more before it counts
                // as one that cannot be that small.
                (t.asked, t.late) = (None, now);
                _ = put(t, aim);
                waits = true;
                continue;
            }
            (t.late, t.doubt) = (0, false);
            // It cannot be as small as its place: that is remembered, and the others make room for it.
            let (w, h) = (is[2] - is[0], is[3] - is[1]);
            // Larger than all the room there is says nothing about how small it can be: Windows gave it another size on
            // its way from a screen with another scale. It is sent to its place again.
            let Some(room) = rooms.iter().find(|r| r.0 == t.screen).map(|r| r.1) else { continue };
            if w > room[2] - room[0] || h > room[3] - room[1] {
                if t.again < 3 {
                    (t.asked, t.late) = (None, now);
                    t.again += 1;
                    _ = put(t, aim);
                    waits = true;
                }
                continue;
            }
            // It was asked to be smaller than it says it can be, and did not take it.
            if t.tiled && !t.firm && t.again < 3 && (w > aim[2] - aim[0] + 3. && aim[2] - aim[0] < t.least[0] - 0.5 || h > aim[3] - aim[1] + 3. && aim[3] - aim[1] < t.least[1] - 0.5) {
                self.log += &format!("firm {} {w:.0}x{h:.0}\r\n", t.program);
                (t.firm, t.aim, t.at) = (true, None, is);
                t.again += 1;
                grown = true;
                continue;
            }
            if t.tiled && (w > aim[2] - aim[0] + 3. && w > t.least[0] + 1. || h > aim[3] - aim[1] + 3. && h > t.least[1] + 1.) && t.again < 3 {
                t.least = [t.least[0].max(if w > aim[2] - aim[0] + 3. { w } else { 0. }), t.least[1].max(if h > aim[3] - aim[1] + 3. { h } else { 0. })];
                (t.aim, t.at, t.learnt) = (None, is, Some(room));
                t.again += 1;
                grown = true;
            }
        }
        if grown {
            let tries: Vec<(isize, u8)> = self.all.iter().map(|t| (t.window, t.again)).collect();
            self.lay(false);
            self.all.iter_mut().zip(tries).for_each(|(t, a)| t.again = a.1);
            return;
        }
        if waits {
            return;
        }
        if self.landed == 0 {
            self.landed = now.max(1);
        }
        if self.stage.up() {
            let printed = self.all.iter().any(|t| t.blank && self.stage.printed(t.window));
            // With a large file open it can take far longer until it has drawn itself: nobody sees it empty.
            let drew = !printed || self.stage.drew(self.landed);
            if !drew && now - self.landed >= SETTLE {
                // All the others can be used meanwhile.
                if !self.stage.narrow {
                    self.narrow();
                } else if !self.stage.beside() {
                    self.stage.down();
                }
                return;
            }
            if !drew || now - self.landed < if printed { DRAWN } else { SETTLE } {
                return;
            }
        }
        let back: Vec<isize> = self.all.iter().filter(|t| t.full && t.here && !t.tiled && t.aim.is_some()).map(|t| t.window).collect();
        for t in self.all.iter_mut().filter(|t| !t.tiled) {
            t.aim = None;
        }
        if !back.is_empty() {
            // What had filled the screen fills it again, still under the pictures.
            self.log += &format!("fills again {back:?}\r\n");
            back.iter().for_each(|w| unsafe { _ = ShowWindowAsync(hwnd(*w), SW_SHOWMAXIMIZED) });
            self.all.iter_mut().filter(|t| back.contains(&t.window)).for_each(|t| t.full = false);
            self.landed = now;
            if self.stage.up() {
                return;
            }
        }
        if self.stage.up() {
            self.stage.down();
            for t in &self.all {
                // In a layout Windows' own way of putting away and making large stays off: it would be a second movement
                // beside that of the others.
                plain(t.window, t.tiled && t.here && !t.float);
            }
            let what = if std::mem::take(&mut self.pulled) { "line pulled" } else { "tiling" };
            self.count(what);
        } else if bare() && !self.pictures.is_empty() {
            self.count("tiling, the old way");
        }
        if !self.plan.on {
            self.all.clear();
            self.settled = false;
        }
    }

    /// Only programs that draw late keep their still picture.
    fn narrow(&mut self) {
        let late: Vec<isize> = self.all.iter().filter(|t| t.blank && self.stage.printed(t.window)).map(|t| t.window).collect();
        self.stage.only(&late);
    }

    /// Puts down how smooth the movement was: how many pictures, how long each took, and how many came late.
    fn count(&mut self, what: &str) {
        let mut p = std::mem::take(&mut self.pictures);
        self.before = None;
        if p.len() < 5 {
            return;
        }
        let whole: f32 = p.iter().sum();
        p.sort_by(f32::total_cmp);
        let usual = p[p.len() / 2];
        let late = p.iter().filter(|t| **t > usual * 1.6).count();
        self.log += &format!("glide {what} pictures {} in {:.0} ms usual {:.2} longest {:.2} late {}\r\n", p.len(), whole, usual, p[p.len() - 1], late);
        if self.log.len() > 6000 {
            self.log = self.log.split_off(self.log.len() - 3000);
        }
    }

    fn take(&mut self, plan: Plan) {
        if plan == self.plan {
            return;
        }
        let was = std::mem::replace(&mut self.plan, plan);
        self.began |= !self.plan.on;
        if was.float != self.plan.float {
            let float = self.plan.float.clone();
            for t in &mut self.all {
                let (now, then) = (float.contains(&t.program), was.float.contains(&t.program));
                if now != then {
                    (t.float, t.over) = (now, false);
                }
            }
        }
        if was.big != self.plan.big && !self.plan.big.is_empty() {
            let big = self.plan.big.clone();
            self.all.sort_by_key(|t| t.program != big);
        }
        if !self.plan.on {
            self.held = None;
        } else if !self.settled {
            self.left.clear();
            // Off a moment ago and still on the way back: the places from before are known already.
            self.look();
            if !std::mem::replace(&mut self.began, true) {
                self.found();
                self.settled = true;
                return self.lay(false);
            }
            // Windows that fill the screen join in, on every screen, and none of them comes to the front by it.
            let large: Vec<isize> = self.all.iter().filter(|t| t.large && !t.float && self.rule(t.screen).is_some()).map(|t| t.window).collect();
            if !large.is_empty() {
                self.cover(&self.all.iter().filter(|t| large.contains(&t.window)).map(|t| t.screen).collect::<Vec<_>>());
                for t in self.all.iter_mut().filter(|t| large.contains(&t.window)) {
                    open_up(t.window);
                    t.large = false;
                }
            }
            self.settled = true;
        }
        self.lay(false);
    }

    fn line(&self, screen: isize, layout: usize) -> impl Fn(u32, f32, &Node) -> f32 + use<> {
        let (key, moved) = (key_of(screen), self.moved.clone());
        move |id, at, _| moved.get(&(key, layout, id)).copied().unwrap_or(at)
    }

    /// While a window is in the hand. Pulled by an edge, the line there goes with the mouse and all windows follow live.
    fn hold(&mut self) {
        let Some(held) = &mut self.held else { return };
        let (now, from) = (seen(held.window).0, held.from);
        if held.edges.is_none() {
            let moved = [0, 1, 2, 3].map(|i| (now[i] - from[i]).abs() >= 1.5);
            if !moved.iter().any(|m| *m) {
                return;
            }
            let whole = (moved[0] && moved[2] || !moved[0] && !moved[2]) && (moved[1] && moved[3] || !moved[1] && !moved[3]);
            held.edges = Some(if whole { [false; 4] } else { moved });
        }
        let (edges, window, began) = (held.edges.unwrap_or_default(), held.window, held.mouse);
        if edges == [false; 4] {
            if let Some(h) = self.stage.host(window) {
                h.at = now;
            }
            return if self.plan.drag == 0 { self.make_room(false) };
        }
        let Some(at) = self.all.iter().position(|t| t.window == window && t.here && t.tiled) else { return };
        let screen = self.all[at].screen;
        let Some(layout) = self.rule(screen) else { return };
        let mine = self.on_screen(screen);
        let Some(leaf) = mine.iter().position(|&i| i == at) else { return };
        let (area, half) = self.room(screen);
        let (tree, behind, _) = self.tree_of(screen, layout, &mine);
        let leaf = self.slots(screen, mine.len())[leaf];
        let leaf = behind.iter().find(|b| b.0 == leaf).map_or(leaf, |b| b.1);
        let (key, to) = (key_of(screen), mouse());
        let Some(held) = &mut self.held else { return };
        let time = held.seen.replace(std::time::Instant::now()).map_or(8., |t| t.elapsed().as_secs_f32() * 1000.);
        let much = 1. - (-time / FOLLOWS).exp();
        let hand = [0, 1].map(|i| if (to[i] - held.soft[i]).abs() < 0.3 { to[i] } else { held.soft[i] + (to[i] - held.soft[i]) * much });
        held.soft = hand;
        let mut any = false;
        for edge in (0..4).filter(|e| edges[*e]) {
            if let Some((id, r)) = line_at(&tree, area, leaf, edge, layout_line(&self.line(screen, layout))) {
                let i = edge % 2;
                let line = from[edge] + hand[i] - began[i] + if edge >= 2 { half } else { -half };
                let part = ((line - r[i]) / (r[i + 2] - r[i]).max(1.)).clamp(0.08, 0.92);
                any |= self.moved.insert((key, layout, id), part) != Some(part);
            }
        }
        if any {
            self.lay(true);
            if let Some(h) = self.stage.host(window) {
                h.at = self.all[at].at;
            }
        }
    }

    /// Tells the handle between the windows where they lie, and which of them wears the line.
    fn beside(&self) {
        let calm = self.plan.on && self.gone.is_none() && self.held.is_none();
        let still = calm && !self.busy() && self.flights.is_empty();
        let all = || self.all.iter().filter(|t| t.here && t.tiled && !t.float && !t.large);
        crate::handle::laid(if still { all().filter_map(|t| Some((t.window, t.screen, t.aim?))).collect() } else { Vec::new() });
        let front = unsafe { GetAncestor(GetForegroundWindow(), GA_ROOTOWNER) }.0 as isize;
        // Something of Dockt's own in front, or the desktop: the line stays where it was last.
        if !self.plan.on {
            crate::handle::line(0, None);
        } else if let Some(t) = all().find(|t| t.window == front) {
            // Alone on its screen it needs none.
            let more = all().filter(|o| o.screen == t.screen).count() > 1;
            crate::handle::line(front, self.plan.line.filter(|_| more));
        }
    }

    /// A line pulled by its handle.
    fn pull(&mut self, window: isize, upright: bool, to: f32) {
        let Some(at) = self.all.iter().position(|t| t.window == window && t.here && t.tiled) else { return };
        let screen = self.all[at].screen;
        let Some(layout) = self.rule(screen) else { return };
        let mine = self.on_screen(screen);
        let Some(leaf) = mine.iter().position(|&i| i == at) else { return };
        let (area, half) = self.room(screen);
        let (tree, behind, _) = self.tree_of(screen, layout, &mine);
        let leaf = self.slots(screen, mine.len())[leaf];
        let leaf = behind.iter().find(|b| b.0 == leaf).map_or(leaf, |b| b.1);
        let (edge, i) = if upright { (2, 0) } else { (3, 1) };
        let Some((id, r)) = line_at(&tree, area, leaf, edge, layout_line(&self.line(screen, layout))) else { return };
        let part = ((to + half - r[i]) / (r[i + 2] - r[i]).max(1.)).clamp(0.08, 0.92);
        self.pulls = true;
        if self.moved.insert((key_of(screen), layout, id), part) != Some(part) {
            self.lay(true);
        }
        if let (Ok(mut e), Some(aim)) = (EDGE.lock(), self.all[at].aim) {
            *e = Some((window, upright, aim[edge]));
        }
    }

    /// The windows as they were before one was taken in the hand.
    fn as_before(&mut self) {
        let Some(base) = self.held.as_ref().map(|h| h.base.clone()) else { return };
        let place = |w: isize| base.iter().position(|b| b.0 == w);
        for t in &mut self.all {
            if let Some(n) = place(t.window) {
                t.screen = base[n].1;
            }
        }
        self.all.sort_by_key(|t| place(t.window).unwrap_or(usize::MAX));
    }

    /// The window in the hand is carried over the others: the one whose place it is over glides to the place that has
    /// become free, at once, not only when it is let go; and back again when the hand goes on. `now`: it is let go,
    /// what is under it counts without waiting.
    fn make_room(&mut self, now: bool) {
        let Some(held) = &self.held else { return };
        let (window, chosen) = (held.window, held.place);
        let Some(at) = self.all.iter().position(|t| t.window == window && t.here) else { return };
        if self.all[at].large {
            // Pulled off the top of the screen, it does not fill it any more.
            self.all[at].large = unsafe { IsZoomed(hwnd(window)) }.as_bool();
        }
        if self.all[at].float || self.all[at].large {
            return;
        }
        let p = mouse();
        let screen = unsafe { MonitorFromPoint(POINT { x: p[0] as i32, y: p[1] as i32 }, MONITOR_DEFAULTTONEAREST).0 as isize };
        let mut mine = self.on_screen(screen);
        let place = match self.rule(screen).filter(|_| mine.iter().any(|&i| i != at)) {
            None => Some((screen, None)),
            Some(layout) => {
                // On another screen than its own the places are those with one window more.
                if !mine.contains(&at) {
                    mine.push(at);
                }
                // Between two places a strip belongs to neither: there the last choice stays, so nothing flickers.
                let edge = if now { 0. } else { 22. * scale_of(screen) };
                let all = self.plan_of(screen, layout, &mine);
                let (area, half) = self.room(screen);
                let in_it = all.iter().find_map(|(n, r)| {
                    let place = (screen, Some(*n));
                    let e = if chosen == Some(place) { 0. } else { edge };
                    within(p, *r, area, half + 2., e).then_some(place)
                });
                // Just come to this screen, or let go on a strip of it: the nearest place, never one on the last screen.
                in_it.or_else(|| {
                    let far = |r: &Four| [0, 1].map(|i| (r[i] - p[i]).max(p[i] - r[i + 2]).max(0.)).iter().sum::<f32>();
                    let near = all.iter().min_by(|a, b| far(&a.1).total_cmp(&far(&b.1)));
                    near.filter(|_| chosen.is_none_or(|c| c.0 != screen)).map(|(n, _)| (screen, Some(*n)))
                })
            }
        };
        let Some(held) = &mut self.held else { return };
        let Some(place) = place.filter(|p| chosen != Some(*p)) else {
            held.want = None;
            return;
        };
        let since = held.want.filter(|w| w.0 == place).map_or(ticks(), |w| w.1);
        held.want = Some((place, since));
        if !now && ticks() - since < 60 {
            return;
        }
        (held.place, held.want) = (Some(place), None);
        self.as_before();
        let Some(at) = self.all.iter().position(|t| t.window == window) else { return };
        if self.all[at].screen != place.0 {
            self.carry(at, place.0, place.1);
        } else if let Some(over) = place.1.and_then(|n| self.on_screen(place.0).get(n).copied()).filter(|o| *o != at) {
            self.all.swap(at, over);
        }
        self.lay(false);
    }

    /// Let go: over another window the two change places, on another screen it goes there, else it goes back.
    fn drop(&mut self) {
        // A line that was let go still has a hair to go to where the hand left it: all beside it settle there softly.
        if let Some(h) = self.held.as_mut().filter(|h| h.edges.is_some_and(|e| e != [false; 4])) {
            (h.soft, h.seen) = (mouse(), None);
            self.pulled = true;
            let was: Vec<Four> = self.all.iter().map(|t| t.at).collect();
            self.hold();
            for (t, at) in self.all.iter_mut().zip(was).filter(|(t, _)| t.here && t.tiled && !t.large) {
                if !near(t.at, at, 0.5) {
                    (t.at, t.aim, t.moving) = (at, None, false);
                }
            }
        }
        if self.held.as_ref().is_some_and(|h| h.edges == Some([false; 4])) {
            // Escape: Windows ends the pull while the button is still held, and all goes back.
            if unsafe { GetAsyncKeyState(VK_ESCAPE.0 as i32) as u16 & 0x8000 != 0 || GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000 != 0 } {
                self.as_before();
            } else if self.plan.drag == 2 {
                // It stays where it is put, over the others or beside them, and they share its room.
                if let Some(t) = self.held.as_ref().map(|h| h.window).and_then(|w| self.all.iter_mut().find(|t| t.window == w && !t.large)) {
                    (t.float, t.over, t.tiled, t.aim, t.moving) = (true, false, false, None, false);
                    (t.before, t.screen) = (seen(t.window).0, screen_of(t.window));
                }
                self.held = None;
                return self.lay(false);
            } else {
                self.make_room(true);
            }
        }
        let Some(held) = self.held.take() else { return };
        let Some(at) = self.all.iter().position(|t| t.window == held.window) else { return };
        let p = mouse();
        let zoomed = unsafe { IsZoomed(hwnd(held.window)) }.as_bool();
        self.log += &format!("pull ends at {p:?} edges {:?} place {:?} filled {} {zoomed} lies {:?} full {} large {}\r\n", held.edges, held.place, held.filled, seen(held.window).0, self.all[at].full, self.all[at].large);
        if zoomed && !held.filled && held.edges.is_some() {
            // Between two screens of another scale Windows takes the hand to be at the top edge, and lets the window
            // fill the screen it came from. Nobody asked for that.
            open_up(held.window);
            self.all[at].large = false;
        }
        let zoomed = zoomed && held.filled;
        let screen = unsafe { MonitorFromPoint(POINT { x: p[0] as i32, y: p[1] as i32 }, MONITOR_DEFAULTTONEAREST).0 as isize };
        let whole = held.edges == Some([false; 4]);
        let was = held.base.iter().find(|b| b.0 == held.window).map_or(self.all[at].screen, |b| b.1);
        self.all[at].large = zoomed;
        if !self.all[at].tiled {
            // One that floats lies where it is put.
            (self.all[at].screen, self.all[at].before) = (screen, seen(held.window).0);
            if self.all[at].float || !whole || self.rule(screen).is_none() || self.all[at].large {
                return;
            }
        }
        if self.all[at].large {
            // Let go at the top of a screen it fills that one, and has its place there.
            if whole && self.all[at].screen != screen {
                self.carry(at, screen, None);
            }
            if let Some(at) = self.all.iter().position(|t| t.window == held.window) {
                self.settles(at, was);
                self.all[at].aim = None;
            }
            return self.lay(false);
        }
        if whole {
            self.settles(at, was);
            if self.rule(screen).is_none() {
                // To a screen without tiling: it stays where it was let go.
                let now = seen(held.window).0;
                let t = &mut self.all[at];
                (t.screen, t.before, t.tiled, t.aim, t.full) = (screen, now, false, None, false);
                return self.lay(false);
            }
        }
        // Wherever it was let go, it has a way to go from there.
        for t in self.all.iter_mut().filter(|t| t.window == held.window) {
            (t.aim, t.asked, t.at, t.moving) = (None, None, if whole { seen(t.window).0 } else { t.at }, false);
        }
        self.lay(false);
        if whole {
            self.stage.front(held.window);
        }
    }

    /// To another screen, as the window with this number there: those from there on move up by one, and none leaves.
    fn carry(&mut self, at: usize, screen: isize, n: Option<usize>) {
        let mut t = self.all.remove(at);
        t.screen = screen;
        let others = self.on_screen(screen);
        let to = n.and_then(|n| others.get(n).copied()).or(others.last().map(|l| l + 1)).unwrap_or(self.all.len());
        self.all.insert(to, t);
    }

    /// It belongs to another screen for good. Once tiling is off it goes back to a place there, not to the old screen.
    fn settles(&mut self, at: usize, was: isize) {
        let t = &mut self.all[at];
        if t.screen == was {
            return;
        }
        let (a, b) = (monitor(was).1, monitor(t.screen).1);
        for i in 0..2 {
            let wide = (t.before[i + 2] - t.before[i]).min(b[i + 2] - b[i]);
            let from = (b[i] + t.before[i] - a[i]).min(b[i + 2] - wide).max(b[i]);
            (t.before[i], t.before[i + 2]) = (from, from + wide);
        }
        (t.least, t.learnt, t.again) = (least(t.window), None, 0);
    }

    /// Now and then: a window that moved by itself is put back, a few times at most, and a screen whose room is
    /// another one (the dock came or went) is laid out anew.
    fn care(&mut self) {
        if self.stage.up() || self.gone.is_some() {
            return;
        }
        // Brought to another screen in some other way than by hand (a key, a program itself, its screen was unplugged): it
        // belongs there now. First of all, since a screen that is gone has no room to lay anything into.
        let mut other = false;
        for i in 0..self.all.len() {
            let (window, was) = (self.all[i].window, self.all[i].screen);
            if !self.all[i].here || self.all[i].moving || screen_of(window) == was {
                continue;
            }
            other = true;
            self.all[i].screen = screen_of(window);
            self.settles(i, was);
            let free = self.rule(self.all[i].screen).is_none();
            let t = &mut self.all[i];
            (t.aim, t.asked, t.at) = (None, None, seen(window).0);
            if free && !t.large {
                // Without tiling there it stays where it was brought.
                (t.tiled, t.before, t.full) = (false, t.at, false);
            }
        }
        if other {
            return self.lay(false);
        }
        if self.rooms.iter().any(|(s, r)| self.room(*s).0 != *r) {
            for t in self.all.iter_mut().filter(|t| t.tiled) {
                t.at = seen(t.window).0;
            }
            return self.lay(false);
        }
        let mut away = Vec::new();
        for (i, t) in self.all.iter_mut().enumerate().filter(|(_, t)| t.here && t.tiled && !t.large && !t.moving && t.again < 3) {
            if let Some(aim) = t.aim {
                let now = seen(t.window).0;
                // A window can have a smallest size of its own: that is known by now. Windows moves windows by itself
                // when the room of a screen changes, and leaves them the size they had.
                let big = |i: usize| now[i + 2] - now[i] > (aim[i + 2] - aim[i]).max(t.least[i]) + 3.;
                if (now[0] - aim[0]).abs() > 3. || (now[1] - aim[1]).abs() > 3. || big(0) || big(1) {
                    away.push((i, aim, t.again + 1));
                    t.at = now;
                }
            }
        }
        if !away.is_empty() {
            self.cover(&away.iter().map(|a| self.all[a.0].screen).collect::<Vec<_>>());
            for (i, aim, again) in away {
                self.send(i, aim, self.long(TIME), 0);
                self.all[i].again = again;
            }
        }
    }

    // ---------------------------------------------------------------- by keys

    fn key(&mut self, n: usize) {
        if n == 10 {
            return crate::sheet::tiling(|s| s.tiling = !s.tiling);
        }
        if !self.plan.on || self.gone.is_some() {
            return;
        }
        let front = unsafe { GetAncestor(GetForegroundWindow(), GA_ROOTOWNER) }.0 as isize;
        let Some(at) = self.all.iter().position(|t| t.window == front && t.here) else {
            // Nothing of ours is in front: the first window is.
            if n < 4 && let Some(t) = self.all.iter().find(|t| t.here && t.tiled) {
                crate::tasks::show(t.window);
            }
            return;
        };
        let screen = self.all[at].screen;
        match n {
            0..=7 => {
                // Over the edge of a screen it goes on to the next one.
                let places: Vec<(usize, Four)> = (0..self.all.len()).filter(|&i| i != at && self.all[i].here && (self.all[i].tiled || n < 4)).map(|i| (i, self.all[i].aim.unwrap_or(self.all[i].at))).collect();
                let from = self.all[at].aim.unwrap_or(seen(front).0);
                match beside(&places, from, n % 4) {
                    Some(to) if n < 4 => crate::tasks::show(self.all[to].window),
                    Some(to) if self.all[at].tiled => {
                        let there = self.all[to].screen;
                        if there == screen {
                            self.all.swap(at, to);
                        } else {
                            // On the next screen it gets a place of its own: nobody has to leave for it.
                            let n = self.on_screen(there).iter().position(|&i| i == to);
                            self.carry(at, there, n);
                            if let Some(at) = self.all.iter().position(|t| t.window == front) {
                                self.settles(at, screen);
                            }
                        }
                        self.lay(false);
                    }
                    // Nothing lies there, but perhaps a screen without windows.
                    None if n >= 4 => {
                        let empty: Vec<(usize, Four)> = screens().iter().enumerate().filter(|(_, s)| s.0 != screen).map(|(i, s)| (i, s.2)).collect();
                        if let Some(to) = beside(&empty, from, n % 4) {
                            self.all[at].screen = screens().get(to).map_or(screen, |s| s.0);
                            self.settles(at, screen);
                            self.lay(false);
                        }
                    }
                    _ => {}
                }
            }
            8 => {
                let t = &mut self.all[at];
                (t.float, t.over) = (!t.float, false);
                if !t.float {
                    t.before = seen(t.window).0;
                    t.at = t.before;
                    t.full = false;
                    if t.large {
                        open_up(t.window);
                        t.large = false;
                    }
                }
                self.lay(false);
            }
            9 => {
                let mut every: Vec<usize> = ORDER.to_vec();
                every.extend(self.plan.own.iter().map(|o| OWN + o.id));
                let now = self.rule(screen).unwrap_or(GOLDEN);
                let next = every[(every.iter().position(|l| *l == now).map_or(0, |p| p + 1)) % every.len()];
                let key = key_of(screen);
                crate::sheet::tiling(|s| s.lay_on(Some(key), Some(next)));
            }
            11 => {
                if let Some(first) = self.on_screen(screen).first().copied().filter(|f| *f != at && self.all[at].tiled) {
                    self.all.swap(at, first);
                    self.lay(false);
                }
            }
            _ => {
                // The main window wider or narrower: the line beside it.
                let Some(layout) = self.rule(screen) else { return };
                let mine = self.on_screen(screen);
                let tree = self.tree_of(screen, layout, &mine).0;
                let (area, _) = self.room(screen);
                let by = if n == 12 { 0.04 } else { -0.04 };
                let line = self.line(screen, layout);
                for edge in [2, 0] {
                    if let Some((id, r)) = line_at(&tree, area, 0, edge, layout_line(&line)) {
                        let mut all = Vec::new();
                        lines(&tree, area, &mut all);
                        let usual = all.iter().find(|l| l.0 == id).map_or(0.5, |l| (l.2 - r[0]) / (r[2] - r[0]).max(1.));
                        let now = self.moved.get(&(key_of(screen), layout, id)).copied().unwrap_or(usual);
                        self.moved.insert((key_of(screen), layout, id), (now + if edge == 2 { by } else { -by }).clamp(0.1, 0.9));
                        break;
                    }
                }
                self.lay(false);
            }
        }
    }

    // ---------------------------------------------------------------- the desktop in sight

    fn desktop(&mut self, then: Option<isize>) {
        let now = ticks();
        TURNED.store(now, Ordering::Relaxed);
        chosen();
        self.log += &format!("desktop at {now} {}for {}\r\n", if self.gone.as_ref().is_some_and(|g| g.out) { "home " } else { "out " }, then.unwrap_or(0));
        if let Some(g) = &mut self.gone {
            // Halfway or all the way out: it turns round from where it is, as fast as it is.
            let p = if g.moving { ((now - g.since) as f32 / ASIDE).min(1.) } else { 1. };
            let (out, step) = (g.out, 8. / ASIDE);
            for (window, home, aside, from, speed) in &mut g.all {
                let to = if out { *aside } else { *home };
                let at = |p: f32| [0, 1, 2, 3].map(|i| from[i] + (to[i] - from[i]) * swing(p) + speed[i] * ASIDE * p.min(1.) * (1. - p.min(1.)).powi(4));
                let (is, soon) = (at(p), at(p + step));
                *speed = if g.moving { [0, 1, 2, 3].map(|i| (soon[i] - is[i]) / 8.) } else { [0.; 4] };
                *from = is;
                if let Some(h) = self.stage.host(*window) {
                    h.at = is;
                }
            }
            (g.out, g.since, g.moving) = (!out, now, true);
            if then.is_some() {
                g.then = then;
            }
            if !g.out {
                AWAY.store(false, Ordering::Relaxed);
                self.home();
            } else {
                AWAY.store(true, Ordering::Relaxed);
                g.down = false;
            }
            return;
        }
        // What tiles still have to do is done first.
        self.finish(0);
        let screens: Vec<(isize, u32, Four)> = screens();
        let rects: Vec<Four> = screens.iter().map(|s| s.2).collect();
        let order = crate::glide::ordinary(&rects);
        if order.is_empty() || crate::rules::still() || bare() || !self.stage.cover(&screens.iter().map(|s| s.0).collect::<Vec<_>>()) {
            std::thread::spawn(toggle_desktop);
            return;
        }
        let mut turn = false;
        let mut ways: Vec<(isize, f32)> = Vec::new();
        // Those that others belong to come first: a panel goes the way of its program, not one of its own.
        let mut first: Vec<(isize, Option<isize>)> = order.iter().map(|w| (*w, crate::glide::leader(*w, &order).filter(|l| screen_of(*l) == screen_of(*w)))).collect();
        first.sort_by_key(|f| f.1.is_some());
        let mut all: Vec<(isize, Four, Four, Four, Four)> = first.iter().filter_map(|(w, lead)| {
            let h = self.stage.host(*w)?;
            let screen = screens.iter().find(|s| s.0 == screen_of(*w))?;
            let r = h.at;
            // Nothing slides onto the screen beside it: the picture ends at the edge of its own.
            h.within = Some([screen.2[0].min(r[0].max(screen.2[0])), screen.2[1], screen.2[2], screen.2[3]]);
            let strip = STRIP * unsafe { GetDpiForWindow(hwnd(*w)) }.max(96) as f32 / 96.;
            let far = (r[0] + r[2]) / 2. - (screen.2[0] + screen.2[2]) / 2.;
            // To the side it is nearer to; those in the very middle go in turns.
            let by = match lead.and_then(|l| ways.iter().find(|x| x.0 == l)) {
                Some(way) => way.1,
                None => {
                    let left = if far.abs() < 24. { turn = !turn; turn } else { far < 0. };
                    if left { screen.2[0] + strip - r[2] } else { screen.2[2] - strip - r[0] }
                }
            };
            ways.push((*w, by));
            Some((*w, r, [r[0] + by, r[1], r[2] + by, r[3]], r, [0.; 4]))
        }).collect();
        all.sort_by_key(|a| order.iter().position(|w| *w == a.0));
        let every = crate::tasks::windows();
        let iconic: Vec<isize> = every.iter().copied().filter(|w| unsafe { IsIconic(hwnd(*w)) }.as_bool()).collect();
        let known = all.iter().map(|a| a.0).chain(every.into_iter().filter(|w| !iconic.contains(w))).collect();
        self.stage.over = true;
        self.stage.lift();
        self.pictures.clear();
        self.gone = Some(Gone { all, out: true, since: now, moving: true, shown: false, down: false, told: 0, taken: false, front: unsafe { GetForegroundWindow() }.0 as isize, iconic, known, then: None });
        AWAY.store(true, Ordering::Relaxed);
    }

    /// The way back begins: the covers lie over the desktop again, and Windows brings the real windows back under them.
    fn home(&mut self) {
        let every: Vec<isize> = screens().iter().map(|s| s.0).collect();
        self.stage.cover(&every);
        let Some(g) = &mut self.gone else { return };
        let names: Vec<isize> = g.all.iter().map(|a| a.0).collect();
        // One that opened meanwhile stands where it is.
        for h in &mut self.stage.hosts {
            if !g.all.iter().any(|a| a.0 == h.window) {
                h.at = seen(h.window).0;
            }
        }
        if std::mem::take(&mut g.shown) && desktop_is_up(&names) {
            std::thread::spawn(toggle_desktop);
            return;
        }
        // Under the covers the windows are open again from the beginning, so that the pictures coming back are alive.
        for (window, ..) in g.all.iter().rev() {
            if unsafe { IsIconic(hwnd(*window)) }.as_bool() && !g.iconic.contains(window) {
                plain(*window, true);
                unsafe { _ = ShowWindowAsync(hwnd(*window), SW_SHOWNOACTIVATE) };
            }
        }
    }

    /// Some programs, and Windows itself, bring a window to the front once more a moment after all are back.
    fn keep_order(&mut self) {
        let Some((all, since)) = &self.order else { return };
        let front = unsafe { GetForegroundWindow() }.0 as isize;
        let own = chosen();
        if self.gone.is_some() || ticks() - since > 900 || own {
            self.log += &format!("order let go at {} chosen {own} front {front} of {all:?}\r\n", ticks());
            self.order = None;
        } else {
            crate::glide::in_order(all);
            // Nobody asked for that one: it came to the front by itself. Not while something is carried by the mouse.
            if !crate::base::pressed() && all.contains(&front) && all[0] != front && !unsafe { IsIconic(hwnd(all[0])) }.as_bool() {
                crate::tasks::show(all[0]);
            }
        }
    }

    fn aside(&mut self) {
        let now = ticks();
        let Some(g) = &mut self.gone else { return };
        if !g.moving {
            return;
        }
        let part = ((now - g.since) as f32 / ASIDE).min(1.);
        let names: Vec<isize> = g.all.iter().map(|a| a.0).collect();
        for (window, home, aside, from, speed) in &g.all {
            let to = if g.out { aside } else { home };
            if let Some(h) = self.stage.host(*window) {
                h.at = if part >= 1. { *to } else { [0, 1, 2, 3].map(|i| from[i] + (to[i] - from[i]) * swing(part) + speed[i] * ASIDE * part * (1. - part).powi(4)) };
            }
        }
        // Coming back, the live pictures take over once the windows had a moment to draw themselves.
        if !g.out && now - g.since > 50 {
            self.stage.thaw();
        }
        // Early on the way, so that nothing has to be waited for at its end.
        if g.out && !g.down && now - g.since > 120 && !g.taken {
            // Coming back a program that was put away has no picture at first, or one with holes: a still one, taken while
            // it is whole, is shown instead until it is there again. The front ones are what is seen.
            g.taken = true;
            let front: Vec<isize> = g.all.iter().map(|a| a.0).filter(|w| !g.iconic.contains(w)).take(10).collect();
            self.stage.print(&front);
        }
        // Not for long: the desktop is wanted for something that lies on it.
        let waits = self.stage.printing() && now - g.since < ASIDE as u64 + 300;
        // A moment later than the last step, so that the screen has it.
        if g.out && !g.down && g.taken && !waits && now - g.since > ASIDE as u64 + 60 {
            // The pictures are aside and the covers still over them: only now the windows go away beneath, the hindmost
            // first, since a browser stops drawing at once when it is put away and its picture went black on the way.
            // Windows' own way of showing the desktop is not used: it forgets some of them when others come back in between.
            g.down = true;
            g.told = now;
            self.stage.freeze();
            if let Ok(mut gone) = GONE.lock() {
                *gone = g.all.iter().rev().map(|a| a.0).filter(|w| !g.iconic.contains(w)).collect();
            }
            for (window, ..) in g.all.iter().rev() {
                plain(*window, true);
                if crate::tasks::on_taskbar(hwnd(*window)) {
                    unsafe { _ = ShowWindowAsync(hwnd(*window), SW_SHOWMINNOACTIVE) };
                }
            }
        }
        if g.out && g.down && !g.shown && now - g.told > 500 && g.all.iter().any(|a| crate::tasks::on_taskbar(hwnd(a.0)) && !unsafe { IsIconic(hwnd(a.0)) }.as_bool()) {
            // One belongs to a program with more rights than ours, or is busy: Windows puts that away.
            g.shown = true;
            std::thread::spawn(toggle_desktop);
        }
        // Windows puts the desktop over everything a moment after it was asked to.
        if g.out && now - g.since < 900 + ASIDE as u64 && desktop_is_up(&names) && self.stage.over {
            self.stage.lift();
        }
        self.stage.draw();
        if part < 1. {
            return;
        }
        if g.out {
            // The desktop itself is there now, to be used; only the strips stay. It must really be there first.
            if g.down && (desktop_is_up(&names) || now - g.told > 1000) {
                g.moving = false;
                self.stage.uncover();
                self.stage.lift();
                self.count("aside");
            }
            return;
        }
        // Home: every window that was open is open again, then the pictures go.
        for (window, ..) in g.all.iter().rev() {
            if unsafe { IsIconic(hwnd(*window)) }.as_bool() && !g.iconic.contains(window) {
                plain(*window, true);
                unsafe { _ = ShowWindowAsync(hwnd(*window), SW_SHOWNOACTIVATE) };
            }
        }
        let there = !desktop_is_up(&names) && g.all.iter().all(|a| unsafe { !IsWindow(Some(hwnd(a.0))).as_bool() || !IsIconic(hwnd(a.0)).as_bool() });
        if there && now - g.since > ASIDE as u64 + SETTLE || now - g.since > 2000 {
            let g = self.gone.take();
            if let Ok(mut gone) = GONE.lock() {
                gone.clear();
            }
            // Each program opens its windows again in its own time: the last one would lie on top.
            if let Some(g) = &g {
                let mut all: Vec<isize> = g.all.iter().map(|a| a.0).collect();
                if let Some(at) = g.then.and_then(|then| all.iter().position(|w| *w == then)) {
                    all[..=at].rotate_right(1);
                }
                crate::glide::in_order(&all);
                chosen();
                self.order = Some((all, now));
                unsafe { _ = windows::Win32::Graphics::Dwm::DwmFlush() };
            }
            self.stage.over = false;
            if self.plan.on && self.all.iter().any(|t| t.blank && t.here && self.stage.printed(t.window)) {
                // It was given its size anew and has not drawn itself: its picture stays until it has.
                self.narrow();
                self.landed = now;
            } else {
                self.stage.down();
            }
            self.count("home");
            if let Some(g) = g {
                g.all.iter().for_each(|a| plain(a.0, self.all.iter().any(|t| t.window == a.0 && t.tiled && !t.float)));
                // The desktop itself was in use, as after a file was carried from it: then the window that lay highest is.
                let desk = matches!(crate::tasks::class_of(hwnd(g.front)).as_str(), "Progman" | "WorkerW" | "DocktDesk" | "");
                let highest = g.all.iter().map(|a| a.0).find(|w| !g.iconic.contains(w) && crate::tasks::on_taskbar(hwnd(*w)));
                // One can have the front and yet lie under others, given it by Windows and not by anybody: it stays there.
                let above = |w: isize| unsafe { GetWindowLongW(hwnd(w), GWL_EXSTYLE) } as u32 & WS_EX_TOPMOST.0 != 0;
                let first = g.all.iter().map(|a| a.0).find(|w| !g.iconic.contains(w) && crate::tasks::on_taskbar(hwnd(*w)) && !above(*w));
                let under = first.filter(|_| !above(g.front) && g.all.iter().any(|a| a.0 == g.front));
                let front = g.then.or(highest.filter(|_| desk)).or(under).unwrap_or(g.front);
                if g.then.is_some() || g.all.iter().any(|a| a.0 == front) {
                    crate::tasks::show(front);
                }
                self.log += &format!("home at {} then {:?} had {} gets {front} of {:?}\r\n", ticks(), g.then, g.front, g.all.iter().map(|a| a.0).collect::<Vec<_>>());
            }
            for h in &mut self.stage.hosts {
                h.within = None;
            }
        }
    }

    /// What is on its way arrives now.
    /// `pressed`: on the picture of this window.
    fn finish(&mut self, pressed: isize) {
        if self.all.iter().any(|t| t.moving) {
            for t in &mut self.all {
                if let Some(aim) = t.aim.filter(|_| t.moving) {
                    (t.time, t.since, t.at, t.asked) = (0., 0, aim, None);
                }
            }
            self.step();
        }
        self.owe();
        if self.stage.up() && self.gone.is_none() {
            // Pictures of programs that have not drawn themselves lie over those alone: they are in nobody's way.
            if self.all.iter().any(|t| t.blank && t.window != pressed && self.stage.printed(t.window)) {
                if !self.stage.narrow {
                    self.narrow();
                    self.landed = ticks();
                }
            } else {
                self.stage.down();
            }
            self.all.iter().for_each(|t| plain(t.window, t.tiled && t.here && !t.float));
            self.count("cut short");
        }
    }

    // ---------------------------------------------------------------- into the icon and out of it

    fn fly(&mut self, window: isize, icon: Four, down: bool) {
        if let Some(f) = self.flights.iter_mut().find(|f| f.window == window) {
            // Pressed again on the way: it turns round. While it goes down the window itself is still open, and for a moment
            // after it was told to go, so that the same press asks for the same again.
            if f.down != down || down {
                let p = (ticks().saturating_sub(f.since) as f32 / DOWN).min(1.);
                f.since = ticks() - ((1. - p) * DOWN) as u64;
                (f.from, f.to, f.down, f.told) = (f.to, f.from, !f.down, 0);
                if !f.down {
                    crate::tasks::stays(window);
                }
            }
            return;
        }
        let iconic = unsafe { IsIconic(hwnd(window)) }.as_bool();
        // The press came while the window was still going: it has arrived meanwhile, and is to come back.
        let down = down && !iconic;
        let simple = |w| if down { crate::tasks::minimize(w) } else { crate::tasks::show(w) };
        if iconic == down || crate::rules::still() || bare() || self.gone.is_some() {
            return simple(window);
        }
        // In a layout it comes up from the icon by itself, and its place is made at the same time.
        if !down && self.plan.on && self.rule(screen_of(window)).is_some() && self.all.iter().any(|t| t.window == window && !t.float) {
            plain(window, true);
            if let Some(t) = self.all.iter_mut().find(|t| t.window == window) {
                (t.new, t.born) = (true, false);
            }
            return crate::tasks::show(window);
        }
        let open = if down { seen(window).0 } else { place_of(window) };
        // The screens the window stands on are covered with their own picture, so that the window can stay open beneath
        // while its picture is on the way: a browser stops drawing at once when it is put away, and its picture went black.
        let screens: Vec<isize> = screens().iter().filter(|s| open[0] < s.2[2] && open[2] > s.2[0] && open[1] < s.2[3] && open[3] > s.2[1]).map(|s| s.0).collect();
        self.air.over = true;
        let covered = !self.stage.up() && self.air.cover(&screens);
        if self.air.add(window).is_none() {
            if self.flights.is_empty() {
                self.air.down();
            }
            return simple(window);
        }
        let (from, to) = if down { (open, icon) } else { (icon, open) };
        if let Some(h) = self.air.host(window) {
            (h.at, h.there) = (from, if down { 1. } else { 0. });
        }
        self.air.front(window);
        self.air.lift();
        plain(window, true);
        let now = ticks();
        // Coming up, the window opens under the cover at once and its picture is alive on the way.
        if covered && !down {
            // Beside the drawing: a program may take its time to open its window again.
            std::thread::spawn(move || crate::tasks::show(window));
        } else if !covered && down {
            simple(window);
        }
        self.flights.push(Flight { window, from, to, since: now, down, told: if covered != down { now } else { 0 }, again: 0 });
    }

    fn fall(&mut self, window: isize) {
        let from = self.all.iter().find(|t| t.window == window && t.tiled && t.here && !t.float).map(|t| t.at);
        let (Some(from), Some(icon)) = (from, icon_of(window)) else { return };
        if crate::rules::still() || bare() || self.flights.iter().any(|f| f.window == window) || self.air.add(window).is_none() {
            return;
        }
        if let Some(h) = self.air.host(window) {
            (h.at, h.there) = (from, 1.);
        }
        self.air.over = true;
        self.air.lift();
        let now = ticks();
        self.flights.push(Flight { window, from, to: icon, since: now, down: true, told: now, again: 0 });
    }

    fn flying(&mut self) {
        let now = ticks();
        let mut done = Vec::new();
        for f in &mut self.flights {
            let part = (now.saturating_sub(f.since) as f32 / DOWN).min(1.);
            // `much`: how far it is on its way into the icon.
            let much = if f.down { way_in(part) } else { 1. - way_in(1. - part) };
            if let Some(h) = self.air.host(f.window) {
                // It narrows first and falls then, so that it seems to be drawn in.
                let (a, b) = (f.from, f.to);
                let narrow = if f.down { much.sqrt() } else { much * much };
                let side = |i: usize| a[i] + (b[i] - a[i]) * if f.down { narrow * 0.55 + much * 0.45 } else { much };
                h.at = [side(0), a[1] + (b[1] - a[1]) * much, side(2), a[3] + (b[3] - a[3]) * much];
                h.there = if f.down { ((1. - part) * 3.2).min(1.) } else { (part * 3.2).min(1.) };
            }
            if part >= 1. {
                if f.told == 0 {
                    f.told = now.max(1);
                    if f.down { crate::tasks::minimize(f.window) } else { crate::tasks::show(f.window) }
                }
                let iconic = unsafe { IsIconic(hwnd(f.window)) }.as_bool();
                // A slow program may obey the press before only now, after it was told to come back.
                if iconic && !f.down && now - f.told > 200 && now - f.again > 150 {
                    f.again = now;
                    crate::tasks::show(f.window);
                }
                if iconic == f.down && now - f.told > if f.down { 30 } else { 120 } || now - f.told > 600 {
                    done.push((f.window, f.down));
                }
            }
        }
        self.air.draw();
        for (w, down) in done {
            self.flights.retain(|f| f.window != w);
            // One that came up stays in the picture as long as the cover lies over it for another.
            if down || !self.air.up() {
                self.air.drop_host(w);
            }
            if self.flights.is_empty() {
                self.air.down();
            }
            plain(w, self.plan.on && self.all.iter().any(|t| t.window == w && t.tiled && !t.float));
            if self.flights.is_empty() {
                self.count("icon");
            }
        }
    }

    fn busy(&self) -> bool {
        self.all.iter().any(|t| t.moving) || self.held.is_some() || (self.stage.up() && self.gone.is_none()) || self.gone.as_ref().is_some_and(|g| g.moving) || !self.flights.is_empty()
    }

    /// Lines moved by hand are there again the next time Dockt starts.
    fn keep_lines(&mut self) {
        if self.held.is_some() || self.pulls || self.moved == self.kept {
            return;
        }
        self.kept = self.moved.clone();
        let mut all: Vec<String> = self.moved.iter().map(|((key, layout, id), at)| format!("{key} {layout} {id} {at}")).collect();
        all.sort();
        _ = crate::base::keep(lines_file(), all.join("\r\n"));
    }

    fn tell(&self) {
        let every = |l: Option<usize>| l.map_or(0, |l| l + 1);
        let mut out = format!("tiling {}\r\naway {} stage {} hosts {}\r\nothers {}\r\n", if self.plan.on { self.plan.layout + 1 } else { 0 }, self.gone.is_some() as u8, self.stage.up() as u8, self.stage.hosts.len(), OTHERS.load(Ordering::Relaxed));
        for (screen, key, r) in screens() {
            out += &format!("screen {key} {} {} {} {} layout {}\r\n", r[0], r[1], r[2], r[3], every(self.rule(screen)));
        }
        for t in &self.all {
            let now = seen(t.window).0;
            let aim = t.aim.unwrap_or(now);
            out += &format!("tile {} {} {} {} aim {} {} {} {} here {} {}\r\n", now[0], now[1], now[2], now[3], aim[0].round(), aim[1].round(), aim[2].round(), aim[3].round(), (t.here && t.tiled) as u8, crate::tasks::title_of(hwnd(t.window)));
        }
        out += &self.log;
        if let Ok(mut told) = TOLD.lock() {
            *told = out;
        }
    }
}

fn layout_line<'a>(f: &'a impl Fn(u32, f32, &Node) -> f32) -> &'a dyn Fn(u32, f32, &Node) -> f32 {
    f
}

/// Slow at first, then ever quicker: something that is drawn in.
fn way_in(part: f32) -> f32 {
    let p = part.clamp(0., 1.);
    p * p * (1.9 - 0.9 * p)
}

/// Where a window that is put away will lie when it comes back, as the eye sees it.
fn place_of(window: isize) -> Four {
    let mut place = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    unsafe { _ = GetWindowPlacement(hwnd(window), &mut place) };
    let r = place.rcNormalPosition;
    let screen = unsafe { MonitorFromRect(&r, MONITOR_DEFAULTTONEAREST).0 as isize };
    let (all, free) = monitor(screen);
    if place.flags.contains(WPF_RESTORETOMAXIMIZED) {
        return free;
    }
    // Windows counts these from the room that is left free, not from the screen.
    let (x, y) = (free[0] - all[0], free[1] - all[1]);
    let edge = 7. * unsafe { GetDpiForWindow(hwnd(window)) }.max(96) as f32 / 96.;
    [r.left as f32 + x + edge, r.top as f32 + y, r.right as f32 + x - edge, r.bottom as f32 + y - edge]
}

/// Where the dock shows the program of a window, if it does.
fn icon_of(window: isize) -> Option<Four> {
    crate::dock::icon_of(window)
}

unsafe extern "system" fn event(_: HWINEVENTHOOK, event: u32, window: HWND, object: i32, child: i32, _: u32, _: u32) {
    // Only whole windows, not what is in them.
    if object == 0 && child == 0 && !window.is_invalid() {
        unsafe { _ = PostThreadMessageW(GetCurrentThreadId(), WM_EVENT, WPARAM(event as usize), LPARAM(window.0 as isize)) };
    }
}

/// Whether the mouse or the keys are moving this window, or one of its edges, now.
fn carried(window: isize) -> bool {
    let mut about = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    unsafe { GetGUIThreadInfo(GetWindowThreadProcessId(hwnd(window), None), &mut about) }.is_ok() && about.flags.contains(GUI_INMOVESIZE)
}

/// One window as it stood when Dockt ended.
#[derive(Clone, Debug, PartialEq)]
struct Stand {
    window: isize,
    float: bool,
    at: Four,
    least: [f32; 2],
    program: String,
}

impl Stand {
    fn line(&self) -> String {
        let (a, l) = (self.at, self.least);
        format!("{} {} {} {} {} {} {} {} {}", self.window, self.float as u8, a[0], a[1], a[2], a[3], l[0], l[1], self.program)
    }

    fn read(line: &str) -> Option<Stand> {
        let p: Vec<&str> = line.splitn(9, ' ').collect();
        let n = |i: usize| p.get(i)?.parse::<f32>().ok().filter(|n| n.is_finite());
        Some(Stand { window: p[0].parse().ok()?, float: n(1)? != 0., at: [n(2)?, n(3)?, n(4)?, n(5)?], least: [n(6)?, n(7)?], program: p.get(8)?.to_string() })
    }
}

#[test]
fn a_window_that_stood_is_read_again() {
    let s = Stand { window: 1234, float: false, at: [-8., 64., 900., 1000.], least: [320., 200.], program: "a program.exe".into() };
    assert_eq!(Stand::read(&s.line()), Some(s));
    assert_eq!(Stand::read("12 0 1 2"), None);
    assert_eq!(Stand::read(""), None);
}

fn stands_file() -> String {
    crate::base::join(&crate::settings::folder(), "stands.txt")
}

fn lines_file() -> String {
    crate::base::join(&crate::settings::folder(), "lines.txt")
}

fn lines_read(text: &str) -> Moved {
    text.lines().filter_map(|l| {
        let p: Vec<&str> = l.split_whitespace().collect();
        let [key, layout, id, at] = p[..] else { return None };
        let at: f32 = at.parse().ok()?;
        (at > 0. && at < 1.).then_some(((key.parse().ok()?, layout.parse().ok()?, id.parse().ok()?), at))
    }).collect()
}

fn run(tell: std::sync::mpsc::Sender<()>) {
    unsafe {
        let mut m = MSG::default();
        // Makes the queue, so that nothing sent to it is lost.
        _ = PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE);
        THREAD.store(GetCurrentThreadId(), Ordering::Relaxed);
        _ = tell.send(());
        // What moves with the picture of the screen comes before what can wait.
        _ = windows::Win32::System::Threading::SetThreadPriority(windows::Win32::System::Threading::GetCurrentThread(), windows::Win32::System::Threading::THREAD_PRIORITY_HIGHEST);
        let mut tiles = Tiles::default();
        tiles.stage.prepare();
        tiles.moved = lines_read(&crate::base::words_in(lines_file()).unwrap_or_default());
        tiles.kept = tiles.moved.clone();
        tiles.stands = crate::base::words_in(stands_file()).unwrap_or_default().lines().filter_map(Stand::read).collect();
        let mut hooks: Vec<HWINEVENTHOOK> = Vec::new();
        let mut keys: Vec<(u32, u32)> = Vec::new();
        // When the windows are to be looked at again, and when they were last cared for.
        let (mut due, mut cared) = (0u64, 0u64);
        let mut lone = 0;
        loop {
            if tiles.busy() {
                let before = std::time::Instant::now();
                if DwmFlush().is_err() || before.elapsed().as_micros() < 500 {
                    std::thread::sleep(std::time::Duration::from_millis(7));
                }
                let now = std::time::Instant::now();
                if let Some(last) = tiles.before.replace(now) {
                    tiles.pictures.push((now - last).as_secs_f32() * 1000.);
                } else {
                    crate::pace::begin("windows move", 600);
                }
            } else {
                tiles.before = None;
                let wait = if due > 0 { due.saturating_sub(ticks()).clamp(1, 500) as u32 } else if tiles.order.is_some() { 120 } else if tiles.plan.on || tiles.gone.is_some() { 500 } else { u32::MAX };
                MsgWaitForMultipleObjects(None, false, wait, QS_ALLINPUT);
            }
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                match m.message {
                    WM_EVENT => {
                        let (window, event) = (m.lParam.0, m.wParam.0 as u32);
                        // A window was opened or brought to the front while the others are aside: all come back.
                        if event == EVENT_SYSTEM_FOREGROUND && tiles.gone.as_ref().is_some_and(|g| g.out && ticks() - g.since > 500) && IsWindowVisible(hwnd(window)).as_bool() && !IsIconic(hwnd(window)).as_bool() && crate::tasks::windows().contains(&window) {
                            // While they go, Windows itself puts the next one to the front each time: nobody asked for that.
                            if tiles.gone.as_ref().is_some_and(|g| (!g.moving && ticks() - g.told > 3000) || !g.known.contains(&window)) || chosen() {
                                tiles.desktop(Some(window));
                            }
                            continue;
                        }
                        if !tiles.plan.on || tiles.gone.is_some() {
                            continue;
                        }
                        match event {
                            EVENT_SYSTEM_MOVESIZESTART => {
                                tiles.finish(0);
                                if let Some(t) = tiles.all.iter_mut().find(|t| t.window == window && t.here) {
                                    t.moving = false;
                                    let place = t.tiled.then_some((t.screen, window));
                                    let base = tiles.all.iter().map(|t| (t.window, t.screen)).collect();
                                    let place = place.map(|(screen, w)| (screen, tiles.on_screen(screen).iter().position(|&i| tiles.all[i].window == w).filter(|_| tiles.on_screen(screen).len() > 1)));
                                    tiles.held = Some(Held { window, from: seen(window).0, mouse: mouse(), edges: None, soft: mouse(), seen: None, base, place, want: None, filled: IsZoomed(hwnd(window)).as_bool() });
                                }
                            }
                            EVENT_SYSTEM_MOVESIZEEND => tiles.drop(),
                            // Put away by its own button: its picture goes into the icon while the others take its room.
                            EVENT_SYSTEM_MINIMIZESTART => {
                                tiles.fall(window);
                                due = ticks().max(1);
                            }
                            // A new window is taken in as soon as it shows, and looked at again when it has its size.
                            EVENT_OBJECT_SHOW | EVENT_OBJECT_UNCLOAKED if fits(window) => due = ticks().max(1),
                            _ => due = if due == 0 { ticks() + 40 } else { due },
                        }
                    }
                    WM_HOTKEY => tiles.key(m.wParam.0),
                    crate::glide::WM_PRESSED => {
                        if tiles.gone.is_some() {
                            tiles.desktop(Some(m.wParam.0 as isize));
                        } else {
                            tiles.finish(m.wParam.0 as isize);
                        }
                    }
                    WM_WAKE => {}
                    _ => _ = DispatchMessageW(&m),
                }
            }
            for ask in ASKS.lock().map(|mut a| std::mem::take(&mut *a)).unwrap_or_default() {
                match ask {
                    Ask::Desktop => tiles.desktop(None),
                    Ask::Wanted(w) => {
                        if tiles.gone.as_ref().is_some_and(|g| g.out && ticks() - g.since > 300) && crate::tasks::windows().contains(&w) {
                            tiles.desktop(Some(w));
                        }
                    }
                    Ask::Down(w, icon) => tiles.fly(w, icon, true),
                    Ask::Up(w, icon) => tiles.fly(w, icon, false),
                    Ask::Swap(one, other) => {
                        let place = |w: isize| tiles.all.iter().position(|t| t.window == w && t.here && t.tiled);
                        if let (Some(a), Some(b)) = (place(one), place(other)) {
                            tiles.all.swap(a, b);
                            tiles.lay(false);
                        }
                    }
                    Ask::Pull(w, upright, to) => tiles.pull(w, upright, to),
                    Ask::Pulled => tiles.pulls = false,
                    Ask::Even => {
                        tiles.moved.clear();
                        if tiles.plan.on && tiles.gone.is_none() {
                            tiles.lay(false);
                        }
                    }
                }
            }
            let mut plan = PLAN.lock().ok().and_then(|p| p.clone()).unwrap_or_default();
            if QUIET.load(Ordering::Relaxed) {
                plan.keys.clear();
            }
            // While tiling is off only the key that turns it on is taken: all others are free for the programs.
            if !plan.on {
                plan.keys.iter_mut().enumerate().filter(|(i, _)| *i != 10).for_each(|(_, k)| *k = (0, 0));
            }
            if plan.keys != keys {
                (0..keys.len()).for_each(|i| _ = UnregisterHotKey(None, i as i32));
                keys = plan.keys.clone();
                let mut others = 0;
                for (i, (with, key)) in keys.iter().enumerate().filter(|(_, k)| k.1 != 0) {
                    // Held down it says itself again only where that makes sense. One that is taken stays with its owner.
                    let again = if i >= 12 { HOT_KEY_MODIFIERS(0) } else { MOD_NOREPEAT };
                    if !claim(None, i as i32, HOT_KEY_MODIFIERS(*with), again, *key) {
                        others |= 1 << i;
                    }
                }
                OTHERS.store(others, Ordering::Relaxed);
            }
            if tiles.gone.is_none() {
                tiles.take(plan);
            }
            if let Ok(mut l) = LIE.lock() {
                l.clear();
                if tiles.plan.on && tiles.gone.is_none() {
                    l.extend(tiles.all.iter().filter(|t| t.here && t.tiled).map(|t| t.window));
                }
            }
            let listen = tiles.plan.on || tiles.gone.is_some();
            if listen && hooks.is_empty() {
                let mut hook = |from: u32, to: u32| hooks.push(SetWinEventHook(from, to, None, Some(event), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS));
                hook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND);
                hook(EVENT_SYSTEM_MOVESIZESTART, EVENT_SYSTEM_MOVESIZEEND);
                hook(EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND);
                hook(EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE);
                hook(EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED);
            } else if !listen && !hooks.is_empty() {
                hooks.drain(..).for_each(|h| _ = UnhookWinEvent(h));
            }
            if due > 0 && ticks() >= due {
                due = 0;
                if tiles.plan.on && tiles.held.is_none() && tiles.gone.is_none() && tiles.look() {
                    tiles.lay(false);
                }
            }
            if tiles.gone.is_some() {
                tiles.aside();
            } else {
                // Its program ended while it was in the hand: nobody says any more that it was let go.
                if tiles.held.as_ref().is_some_and(|h| !IsWindow(Some(hwnd(h.window))).as_bool()) {
                    tiles.held = None;
                    tiles.look();
                    tiles.lay(false);
                }
                tiles.hold();
                tiles.step();
                if tiles.stage.up() && tiles.stage.buried() {
                    let screens: Vec<isize> = tiles.all.iter().filter(|t| t.moving && t.here).map(|t| t.screen).collect();
                    tiles.cover(&screens);
                }
                if tiles.stage.up() || !tiles.all.is_empty() {
                    tiles.land();
                }
            }
            if !tiles.flights.is_empty() {
                tiles.flying();
            }
            tiles.beside();
            tiles.keep_order();
            if ticks().saturating_sub(cared) > 500 {
                cared = ticks();
                tiles.stage.forget();
                // Windows did not say that it was let go, or the word was lost: without this the windows would wait for ever.
                let hangs = tiles.held.as_ref().is_some_and(|h| !crate::base::pressed() && !carried(h.window));
                lone = if hangs { lone + 1 } else { 0 };
                if lone > 1 {
                    lone = 0;
                    tiles.drop();
                }
                if tiles.plan.on && tiles.held.is_none() && tiles.gone.is_none() {
                    if tiles.look() {
                        tiles.lay(false);
                    }
                    tiles.care();
                }
                tiles.tell();
                tiles.keep_lines();
                tiles.keep_stands();
            } else if !tiles.busy() && !tiles.plan.on {
                tiles.tell();
            }
        }
    }
}

#[cfg(test)]
mod keys {
    #[test]
    fn a_window_carried_along_the_top_finds_its_place() {
        let (area, right) = ([8., 47., 1912., 1000.], [1193., 55., 1904., 992.]);
        let at = |x: f32, y: f32| super::within([x, y], right, area, 10., 22.);
        assert!(at(1435., 69.) && at(1435., 50.) && at(1910., 500.));
        assert!(!at(1200., 69.) && !at(1100., 69.) && at(1220., 69.));
    }

    #[test]
    fn only_untouched_keys_are_renewed() {
        let mut k = super::KEYS_BEFORE.to_vec();
        (k[8], k[9], k[10]) = ((3, 0x47), (0, 0), (9, 0x4F));
        super::renew(&mut k);
        assert_eq!((k[8], k[9], k[10], k[0]), ((3, 0x47), (0, 0), (9, 0x4F), (11, 0x25)));
        let mut k = super::KEYS_BEFORE.to_vec();
        k[0] = (9, 0x4F);
        super::renew(&mut k);
        assert_eq!((k[0], k[8]), ((9, 0x4F), (0, 0)));
    }
}
