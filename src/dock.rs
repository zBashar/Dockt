//! The dock: the programs in a shelf at the bottom of the screen, as on a Mac, while the bar keeps the top. The signs
//! grow under the mouse and settle again, a program that is started hops until its window is there, a dot marks what
//! is open. Beside the programs: the program's own sign for the menu, the Downloads folder and the Recycle Bin.
//!
//! The bar hands over the list of programs (`set`), so both always agree, and with the dock on the bar shows none.
use crate::base::*;
use crate::docks;
use crate::kit::Shape;
use crate::look::*;
use crate::settings::{Settings, Way};
use crate::tasks::{self, Task};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

#[path = "haul.rs"]
mod haul;
pub use haul::{stand, stand_dock};
#[path = "dock_ways.rs"]
mod dock_ways;
pub use dock_ways::{TAKEN, all, anew, calls, follow, picture_of, renamed};

pub const CLASS: PCWSTR = w!("DocktDock");
/// Above the desktop again, after Windows was told to show it.
const WM_UP: u32 = WM_APP + 190;

/// Every dock comes above the desktop again. From any thread.
pub fn come_up() {
    let mut last = None;
    while let Ok(dock) = unsafe { FindWindowExW(None, last, CLASS, None) } {
        unsafe { _ = PostMessageW(Some(dock), WM_UP, WPARAM(0), LPARAM(0)) };
        last = Some(dock);
    }
}
const WM_ICON: u32 = WM_APP + 70;
/// Writes what the dock shows into `dock.txt`, for the tests.
pub const WM_STATE: u32 = WM_APP + 71;
const WM_APPBAR: u32 = WM_APP + 72;
const WM_MENU: u32 = WM_APP + 73;
/// One of `items::COMMANDS` was pressed.
const WM_COMMANDED: u32 = WM_APP + 74;
/// The further docks are other ones now.
const WM_DOCKS: u32 = WM_APP + 75;

/// Room around the shelf that belongs to it, in points.
const SPARE: f32 = 8.;
/// The air over the shelf that belongs to the room it keeps.
pub const OVER: f32 = 4.;

const NAME: f32 = 40.;
/// The same beside a dock that stands upright, where a name is written next to its sign.
const NAME_WIDE: f32 = 240.;

/// The edge of the screen the dock stands at. The top belongs to the notch.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Side {
    Bottom,
    Left,
    Right,
}

impl Side {
    pub fn of(n: usize) -> Side {
        [Side::Bottom, Side::Left, Side::Right][n.min(2)]
    }

    fn upright(self) -> bool {
        self != Side::Bottom
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum What {
    Sign,
    Task(usize),
    Line,
    /// A separator of one's own; it is only in the order.
    Rule(usize),
    Downloads,
    /// A folder of one's own, standing beside Downloads and opening as a stack like it.
    Folder(usize),
    Bin,
    /// The only sign of a further dock that is still empty: it leads to its page of the settings.
    Add,
}

struct Item {
    what: What,
    name: String,
    /// What gives the picture. Empty: drawn by hand.
    icon: String,
    /// How big it is right now, and when it began to hop (in `ticks`, 0: it does not).
    size: f32,
    hop: u64,
    /// When it was pressed last, for what answers with nothing else.
    pressed: u64,
}

impl Dock {
    /// What an item is called in the order kept in `order.txt`.
    fn token(&self, item: &Item) -> String {
        match item.what {
            What::Sign => "sign".into(),
            What::Line => "line".into(),
            What::Rule(k) => format!("rule:{k}"),
            What::Downloads => "downloads".into(),
            What::Bin => "bin".into(),
            What::Add => "add".into(),
            What::Folder(_) => format!("folder:{}", item.icon.to_lowercase()),
            What::Task(t) => self.tasks.get(t).map_or(String::new(), |t| t.key.clone()),
        }
    }

    /// Puts the things on the shelf in the order they were pulled to by hand. What has no place of its own yet stays
    /// where it stands at first: a program before the line, a folder with the folders.
    fn arrange(&self, items: Vec<Item>) -> Vec<Item> {
        if self.order.is_empty() {
            return items;
        }
        let line = items.iter().position(|i| i.what == What::Line).unwrap_or(0);
        let mut placed: Vec<(String, Item)> = Vec::new();
        let mut rest: Vec<(bool, String, Item)> = Vec::new();
        for (n, item) in items.into_iter().enumerate() {
            let token = self.token(&item);
            if self.order.contains(&token) { placed.push((token, item)) } else { rest.push((n < line, token, item)) }
        }
        placed.sort_by_key(|p| self.order.iter().position(|o| *o == p.0));
        for (before, token, item) in rest {
            let line = placed.iter().position(|p| p.0 == "line").unwrap_or(placed.len());
            let at = match item.what {
                What::Sign => 0,
                What::Task(_) if before => line,
                What::Task(_) => (line + 1).min(placed.len()),
                What::Folder(_) => placed.iter().rposition(|p| p.0 == "downloads" || p.0.starts_with("folder:")).map_or(placed.len(), |i| i + 1),
                _ => placed.len(),
            };
            placed.insert(at, (token, item));
        }
        placed.into_iter().map(|p| p.1).collect()
    }

    /// The sign in the hand takes the place nearest to where the mouse holds it, anywhere on the shelf, also past the
    /// line and at the far end; the others glide aside.
    fn carry(&mut self, x: f32) {
        let Some((held, from)) = self.held.clone() else { return };
        let Some(n) = self.items.iter().position(|i| self.token(i) == held) else { return };
        let total = self.total();
        let own = x - self.items[n].size / 2. - self.begin(total);
        // Where it would begin in each place, with the others closed up.
        let (mut at, mut best, mut to, mut now, mut place) = (0., f32::MAX, n, f32::MAX, 0);
        for i in 0..=self.items.len() {
            if i == n {
                continue;
            }
            let first = place == 0 && self.items.first().is_some_and(|i| i.what == What::Sign);
            if !first {
                let far = (own - at).abs();
                if place == n {
                    now = far;
                }
                if far < best {
                    (best, to) = (far, place);
                }
            }
            if let Some(item) = self.items.get(i) {
                at += self.width(item, item.size) + self.gap();
            }
            place += 1;
        }
        // Clearly nearer, so that signs growing and shrinking under the mouse never send it to and fro.
        if to == n || best + 4. > now {
            return;
        }
        self.glide(|d| {
            let item = d.items.remove(n);
            d.items.insert(to, item);
            d.order = d.items.iter().map(|i| d.token(i)).collect();
            d.moved = true;
            d.held = Some((held, from));
        });
        self.open.1 = usize::MAX;
    }

    /// Let go: the new order is kept, and a program that was not pinned is pinned by it.
    fn settle(&mut self) {
        if !std::mem::take(&mut self.moved) {
            return;
        }
        if self.n == 0
            && let Some((held, _)) = &self.held
            && let Some(t) = self.tasks.iter_mut().find(|t| t.key == *held)
            && t.pin.is_empty()
        {
            tasks::place(&Task { key: dock_ways::plain(&t.key).to_string(), ..t.clone() }, usize::MAX);
            t.pin = t.path.clone();
        }
        self.write_order();
        if self.n == 0 {
            tasks::arrange(&self.order);
        }
    }
}

fn order_file() -> String {
    join(&crate::settings::folder(), "order.txt")
}

/// How long one hop of a sign takes, and after how many it stops by itself.
const HOP: u64 = 620;
const HOPS: u64 = 8;

struct Dock {
    /// Which dock it is: the first one is 0, the others have their things in `docks`.
    n: usize,
    own: docks::Own,
    hwnd: HWND,
    /// The program whose windows are shown as small pictures above it, and since when the mouse rests on a program.
    peeked: Option<usize>,
    rested: u64,
    /// When the last step was: the way is the same on every screen, however many pictures it shows.
    stepped: u64,
    care: ((f32, f32), f32),
    canvas: Canvas,
    look: Look,
    theme: Theme,
    settings: Settings,
    /// The programs it shows, and all the bar knows of.
    tasks: Vec<Task>,
    known: Vec<Task>,
    /// Put away (false) or held out (true) with the shortcut; which shortcut that is.
    hand: Option<bool>,
    key: i32,
    /// A window fills its screen; and it went away after a start and waits for the mouse to leave.
    big: bool,
    shy: bool,
    /// The sign that was clicked once and may be clicked again; the windows that call, their app, and since when.
    waits: Option<String>,
    called: Vec<(isize, String, u64)>,
    front: isize,
    items: Vec<Item>,
    pictures: HashMap<String, Picture>,
    icons: HashMap<String, ID2D1Bitmap>,
    zones: Vec<(Rect, usize)>,
    /// The sign that is held down (by its `token`), where that began, and whether it has been pulled away from there.
    held: Option<(String, f32)>,
    pulled: bool,
    /// The dock itself is in the hand, or on its way to another place (`haul.rs`); where the mouse could take hold of it.
    haul: Option<haul::Haul>,
    grip: haul::Grip,
    /// Its ground as it was when it was lifted, still there for a moment after it has landed: since then.
    landed: u64,
    snap: bool,
    kept_turn: f32,
    /// Where the shelf was drawn, as if it lay at the bottom.
    shelf_at: Rect,
    /// Where the mouse swells the signs: it rests while the mouse is between two of them, so that they stay as they are.
    lens: Option<f32>,
    /// The order of everything on the shelf as it was pulled by hand, by `token`. Empty: never changed. And whether
    /// the sign in the hand has changed it.
    order: Vec<String>,
    moved: bool,
    /// How far each sign still stands from its place, by what it shows: after a change of order the signs glide
    /// to their new places and do not jump.
    shift: HashMap<String, f32>,
    /// Files hang over this sign since then, and whether resting there has already done its work.
    over: Option<(usize, u64, bool)>,
    /// The sign the menu was opened on, and what it is: signs may come and go while the menu is open.
    menu_for: Option<usize>,
    menu_token: String,
    /// Where the mouse is over the dock, along it.
    mouse: Option<f32>,
    hot: Option<usize>,
    /// The sign whose panel was just opened by a press: its name is not shown again until the mouse has left it.
    opened: Option<usize>,
    /// How far the shelf is out of the edge of the screen: 0 sunk, 1 there. And where it is going.
    shown: f32,
    out: bool,
    left: u64,
    registered: bool,
    /// The strip it keeps from the other windows, on the screen. Empty: it keeps none. And how far from the edge of the
    /// screen Windows put it, because something else keeps a strip there.
    room: RECT,
    off: i32,
    /// Told that the main screen is filled; the dock may stand on another one.
    told: bool,
    /// The whole window takes the mouse, not only the shelf: while signs are grown.
    open: (bool, usize, bool, i32),
    /// A film or a game fills the screen, or the taskbar of Windows is out for its icons.
    below: bool,
    aside: bool,
    /// Where the window is on the screen, in pixels.
    at: RECT,
}

thread_local! {
    static THE: [RefCell<Option<Dock>>; docks::MOST] = const { [const { RefCell::new(None) }; docks::MOST] };
    /// The dock a message is for. Everything from outside means the first one, or all of them (`each`).
    static NOW: Cell<usize> = const { Cell::new(0) };
}

fn folders_file() -> String {
    join(&crate::settings::folder(), "folders.txt")
}

/// The folders of one's own on the dock, one line each in `folders.txt`.
fn folders(n: usize) -> Vec<String> {
    if n > 0 {
        return docks::of(n).folders;
    }
    crate::base::words_in(folders_file()).map(|t| t.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect()).unwrap_or_default()
}

fn keep_folders(n: usize, all: &[String]) {
    if n > 0 {
        return docks::change(n, |o| o.folders = all.to_vec());
    }
    _ = crate::base::keep(folders_file(), all.iter().map(|f| format!("{f}\r\n")).collect::<String>());
}

fn add_folder(n: usize, folder: &str) {
    let mut all = folders(n);
    if all.iter().any(|f| f.eq_ignore_ascii_case(folder)) {
        return;
    }
    if all.len() >= 8 {
        crate::notch::says(0xE8B7, "8 folders at most");
    } else {
        all.push(folder.to_string());
        keep_folders(n, &all);
    }
}

/// Asks for a folder with the window of Windows for choosing one.
/// Where the person's own picture for the first sign is kept.
pub fn sign_file() -> String {
    join(&crate::settings::folder(), "sign.img")
}

fn pick_folder(owner: HWND) -> Option<String> {
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
    unsafe {
        let ask: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        _ = ask.SetOptions(FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM);
        ask.Show(Some(owner)).ok()?;
        let name = ask.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path = name.to_string().ok();
        CoTaskMemFree(Some(name.0 as *const _));
        path
    }
}

fn with<R>(f: impl FnOnce(&mut Dock) -> R) -> Option<R> {
    let n = NOW.get();
    THE.with(|s| s[n].try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(f)))
}

/// While `f` runs, `with` means the dock with this number.
fn as_dock<R>(n: usize, f: impl FnOnce() -> R) -> R {
    let before = NOW.replace(n);
    let out = f();
    NOW.set(before);
    out
}

fn first<R>(f: impl FnOnce(&mut Dock) -> R) -> Option<R> {
    as_dock(0, || with(f))
}

fn each(f: impl Fn(&mut Dock)) {
    for n in 0..docks::MOST {
        as_dock(n, || with(&f));
    }
}

/// Room under the shelf, and around the signs in it.
fn under() -> f32 {
    crate::fit::px(crate::fit::EDGE)
}

fn around() -> f32 {
    crate::fit::px(crate::fit::PAD)
}

impl Dock {
    /// A slider of the settings moves: the dock follows at once. The room it keeps from the windows comes with the rest.
    fn refit(&mut self) {
        if !self.settings.dock {
            return;
        }
        if self.haul.is_some() {
            return;
        }
        if self.n > 0 {
            self.own = docks::of(self.n);
        }
        let at = self.lies();
        if at != self.at {
            self.at = at;
            unsafe { _ = SetWindowPos(self.hwnd, None, at.left, at.top, at.right - at.left, at.bottom - at.top, SWP_NOACTIVATE | SWP_NOZORDER) };
            self.canvas.resize();
        }
        self.open.1 = usize::MAX;
        self.reach();
        self.redraw();
        self.animate();
    }

    /// How big its signs were set.
    fn size(&self) -> f32 {
        if self.n > 0 { self.own.size as f32 } else { crate::fit::px(crate::fit::SIZE) }
    }

    /// How big a sign is at rest: as it was set, and smaller where so many would not fit along the edge.
    fn base(&self) -> f32 {
        if let Some(h) = self.haul.as_ref().filter(|h| h.base > 0.) {
            return h.base;
        }
        let size = self.size();
        let signs = self.items.iter().filter(|i| !matches!(i.what, What::Line | What::Rule(_))).count() as f32;
        if signs < 1. || self.at.right <= self.at.left {
            return size;
        }
        let taken = self.gap() * signs + 2. * self.ends() + 24. + if self.side().upright() { 2. * crate::fit::strip() } else { 0. };
        size.min(((self.long() - taken) / signs).max(16.))
    }

    fn side(&self) -> Side {
        Side::of(self.settings.dock_side)
    }

    /// How long the edge is it stands at, and how far its window reaches into the screen, in points.
    fn long(&self) -> f32 {
        (if self.side().upright() { self.at.bottom - self.at.top } else { self.at.right - self.at.left }) as f32 / self.canvas.scale()
    }

    fn deep(&self) -> f32 {
        (if self.side().upright() { self.at.right - self.at.left } else { self.at.bottom - self.at.top }) as f32 / self.canvas.scale()
    }

    /// How long the row of signs is right now.
    fn total(&self) -> f32 {
        self.items.iter().map(|i| self.width(i, i.size)).sum::<f32>() + self.gap() * (self.items.len() as f32 - 1.)
    }

    /// Everything is reckoned as if the dock lay at the bottom. This is where such a box lies in the window: a dock on
    /// the left has its foot on the left and its first sign at the top.
    fn lay(&self, r: Rect) -> Rect {
        let deep = self.deep();
        match self.side() {
            Side::Bottom => r,
            Side::Left => rect(deep - r.b, r.l, deep - r.t, r.r),
            Side::Right => rect(r.t, r.l, r.b, r.r),
        }
    }

    /// The other way: a point of the window, in pixels, as if the dock lay at the bottom.
    fn flat(&self, x: i32, y: i32) -> Dot {
        let scale = self.canvas.scale();
        let (x, y) = (x as f32 / scale, y as f32 / scale);
        match self.side() {
            Side::Bottom => dot(self.canvas.flip_x(x), y),
            Side::Left => dot(y, self.deep() - x),
            Side::Right => dot(y, x),
        }
    }

    /// Where such a box lies on the screen, in pixels.
    fn on_screen(&self, r: Rect) -> [f32; 4] {
        let (r, s) = (self.canvas.flip(self.lay(r)), self.canvas.scale());
        let (x, y) = (self.at.left as f32, self.at.top as f32);
        [x + r.l * s, y + r.t * s, x + r.r * s, y + r.b * s]
    }

    fn grows(&self) -> f32 {
        crate::fit::px(crate::fit::GROW) / 100.
    }

    /// The room between two signs.
    fn gap(&self) -> f32 {
        crate::fit::px(crate::fit::GAP)
    }

    fn shelf(&self) -> f32 {
        self.base() + 2. * around()
    }

    /// The room at the two ends of the shelf: the same as above and under the signs. A capsule needs a little more, or
    /// its round ends would come nearer to the corner signs than its straight sides do.
    fn ends(&self) -> f32 {
        match self.theme.shape() {
            _ if self.theme.square() => around(),
            Shape::Windows | Shape::Aero | Shape::Mac => around(),
            _ => around() + 4.,
        }
    }

    /// How tall the window is: the shelf, the room the signs grow into, and a name above them.
    fn tall(&self) -> f32 {
        under() + self.shelf() + self.size() * (self.grows() - 1.) + if self.side().upright() { NAME_WIDE } else { NAME }
    }

    fn redraw(&self) {
        unsafe { _ = InvalidateRect(Some(self.hwnd), None, false) }
    }

    fn animate(&self) {
        crate::beat::on(self.hwnd, 1);
    }

    /// Windows can forget the room the dock keeps: when its shell starts anew, after sleep, or when the dock was there
    /// before the shell was. Then windows would lie under the dock, so the room is asked for again.
    fn guard(&mut self) {
        // Showing the desktop (Windows+D) puts the desktop above everything. The dock belongs to the desktop, so it
        // comes back above it.
        if self.settings.dock && !self.below && !self.aside && self.out && unsafe { IsWindowVisible(self.hwnd).as_bool() } {
            let (x, y) = self.middle();
            if self.haul.is_none() && crate::ways::get(crate::ways::LEVEL) == 0 && tasks::desktop_over(x, y) {
                unsafe { _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
            }
        }
        self.look_for_big();
        // Which windows are put away is told by nobody.
        if crate::ways::get(crate::ways::SHOW) == 3 && self.held.is_none() && self.sort_out() {
            self.fill();
        }
        // On another screen than the main one it looks itself whether a film fills that screen.
        if self.settings.dock && !self.aside && self.haul.is_none() {
            let below = if self.elsewhere() { tasks::filled(self.hwnd) } else { self.told };
            if below != self.below {
                self.below = below;
                self.read();
            }
        }
        if self.room == RECT::default() || self.aside || !self.registered || self.haul.is_some() {
            return;
        }
        let free = haul::screen_of(self.screen()).1;
        let lost = match self.side() {
            Side::Bottom => free.bottom > self.room.top + 2,
            Side::Left => free.left < self.room.right - 2,
            Side::Right => free.right > self.room.left + 2,
        };
        if lost {
            self.give_room();
            self.read();
        }
    }

    /// Where the middle of its shelf is on the screen.
    fn middle(&self) -> (i32, i32) {
        let foot = self.deep() - under() - self.shelf() / 2.;
        let total = self.total();
        let along = self.begin(total) + total / 2.;
        let r = self.on_screen(rect(along, foot, along, foot));
        (r[0] as i32, r[1] as i32)
    }

    /// Reads the settings and takes its place at the bottom of the screen, or goes.
    fn read(&mut self) {
        if self.haul.is_some() {
            return;
        }
        let (pack, dark, grown) = (self.settings.pack.clone(), self.look.dark, self.base() * self.grows());
        self.take_settings();
        if self.n == 0 {
            ANSWERS.store(self.settings.dock && self.settings.replace, std::sync::atomic::Ordering::Relaxed);
        }
        // The person's own picture for the first sign is read anew: it may be another one now.
        self.pictures.remove(&sign_file());
        self.icons.remove(&sign_file());
        if self.settings.dock_sign == "image"
            && let Some(picture) = std::fs::read(sign_file()).ok().and_then(|bytes| crate::media::decode(&bytes, 256))
        {
            self.pictures.insert(sign_file(), picture);
        }
        self.theme = self.settings.theme_of(crate::settings::DOCK);
        self.look = Look::read(&self.theme);
        _ = self.canvas.set_fonts(&self.theme);
        if !self.settings.dock {
            self.give_room();
            unsafe { _ = ShowWindow(self.hwnd, SW_HIDE) };
            return;
        }
        unsafe {
            SetTimer(Some(self.hwnd), 7, 1000, None);
            // On its screen first: another one may have another scale, and everything is measured in that.
            for _ in 0..2 {
                self.at = self.lies();
                _ = SetWindowPos(self.hwnd, None, self.at.left, self.at.top, self.at.right - self.at.left, self.at.bottom - self.at.top, SWP_NOACTIVATE | SWP_NOZORDER);
                self.canvas.resize();
            }
            self.keep_room();
            self.at = self.lies();
            self.shortcut();
            self.out = self.hand != Some(false) && (!self.hides() || self.mouse.is_some());
            _ = SetWindowPos(self.hwnd, Some(self.level()), self.at.left, self.at.top, self.at.right - self.at.left, self.at.bottom - self.at.top, SWP_NOACTIVATE | if self.aside || self.below { SWP_HIDEWINDOW } else { SWP_SHOWWINDOW });
            self.canvas.resize();
            self.open.1 = usize::MAX; // so that `reach` sets the part that takes the mouse anew
            self.reach();
        }
        // Another style or shade: every sign is fetched and drawn anew.
        if pack != self.settings.pack || dark != self.look.dark || self.base() * self.grows() > grown + 0.5 {
            let own = sign_file();
            self.pictures.retain(|k, _| *k == own);
            self.icons.clear();
        }
        self.fill();
        self.animate();
    }

    /// The things on the shelf, for the programs there are now. What was there keeps its size, so nothing jumps.
    fn fill(&mut self) {
        let base = self.base();
        let old: HashMap<String, (f32, u64)> = self.items.drain(..).map(|i| (format!("{:?}{}", std::mem::discriminant(&i.what), i.icon), (i.size, i.hop))).collect();
        // The first sign opens the menu. People choose what it looks like, or do without it.
        let mut items = Vec::new();
        if self.n == 0 && self.settings.dock_sign != "none" {
            items.push(Item { what: What::Sign, name: "Menu".into(), icon: String::new(), size: base, hop: 0, pressed: 0 });
        }
        // A file manager belongs with the folders and the bin, past the line: Kept, and File Explorer.
        let files = |path: &str| {
            if self.n > 0 {
                return false;
            }
            let name = leaf(path).to_lowercase();
            name.starts_with("kept.exe") || name == "explorer.exe"
        };
        for (n, t) in self.tasks.iter().enumerate().filter(|(_, t)| !files(&t.path)) {
            items.push(Item { what: What::Task(n), name: t.name.clone(), icon: t.path.clone(), size: base, hop: 0, pressed: 0 });
        }
        if self.n == 0 {
            items.push(Item { what: What::Line, name: String::new(), icon: String::new(), size: base, hop: 0, pressed: 0 });
        }
        for (n, t) in self.tasks.iter().enumerate().filter(|(_, t)| files(&t.path)) {
            items.push(Item { what: What::Task(n), name: t.name.clone(), icon: t.path.clone(), size: base, hop: 0, pressed: 0 });
        }
        if self.n == 0 {
            items.push(Item { what: What::Downloads, name: "Downloads".into(), icon: known_folder(&FOLDERID_Downloads), size: base, hop: 0, pressed: 0 });
        }
        for (n, folder) in folders(self.n).into_iter().enumerate() {
            items.push(Item { what: What::Folder(n), name: leaf(&folder).to_string(), icon: folder, size: base, hop: 0, pressed: 0 });
        }
        if self.n == 0 {
            items.push(Item { what: What::Bin, name: "Recycle Bin".into(), icon: "shell:RecycleBinFolder".into(), size: base, hop: 0, pressed: 0 });
        } else if items.is_empty() {
            items.push(Item { what: What::Add, name: "Add apps".into(), icon: String::new(), size: base, hop: 0, pressed: 0 });
        }
        for rule in self.order.iter().filter_map(|o| o.strip_prefix("rule:")?.parse().ok()) {
            items.push(Item { what: What::Rule(rule), name: String::new(), icon: String::new(), size: base, hop: 0, pressed: 0 });
        }
        for i in items.iter_mut().filter(|i| !i.icon.is_empty()) {
            i.name = crate::items::name(&i.icon, &i.name);
        }
        let mut items = self.arrange(items);
        for i in &mut items {
            match old.get(&format!("{:?}{}", std::mem::discriminant(&i.what), i.icon)) {
                Some(&(size, hop)) if size > 0. => (i.size, i.hop) = (size, hop),
                // New on the shelf: it grows into its place.
                _ if !old.is_empty() => i.size = 4.,
                _ => {}
            }
            // A program that was started has its window: the hopping ends with the hop it is in.
            if let What::Task(n) = i.what
                && i.hop > 0
                && !self.tasks[n].windows.is_empty()
            {
                // The last of its hops, at the same height as it is now.
                i.hop = ticks().saturating_sub((HOPS - 1) * HOP + (ticks() - i.hop) % HOP).max(1);
            }
        }
        self.items = items;
        // A press can come before the next drawing: what is gone cannot be pressed any more.
        let there = self.items.len();
        self.zones.retain(|z| z.1 < there);
        // As big as a sign gets under the mouse, so that it is never stretched.
        let size = (self.base() * self.grows() * self.canvas.scale()).ceil() as i32;
        let wanted: Vec<String> = self.items.iter().map(|i| i.icon.clone()).filter(|p| !p.is_empty() && !self.pictures.contains_key(p)).collect();
        for p in &wanted {
            self.pictures.insert(p.clone(), Picture::default());
        }
        tasks::want_icons(Win::of(self.hwnd), WM_ICON, wanted, size);
        self.animate();
        self.redraw();
    }

    /// How big each thing wants to be: bigger the nearer the mouse is to its place at rest.
    fn wanted(&self) -> Vec<f32> {
        let (base, grows) = (self.base(), self.grows());
        let total: f32 = self.items.iter().map(|i| self.width(i, base)).sum::<f32>() + self.gap() * (self.items.len() as f32 - 1.);
        let mut x = self.begin(total);
        let reach = base * 2.6;
        self.items
            .iter()
            .map(|i| {
                let w = self.width(i, base);
                let middle = x + w / 2.;
                x += w + self.gap();
                match self.lens {
                    Some(mouse) if !matches!(i.what, What::Line | What::Rule(_)) && (mouse - middle).abs() < reach => {
                        let near = (std::f32::consts::FRAC_PI_2 * (mouse - middle).abs() / reach).cos();
                        base * (1. + (grows - 1.) * near * near)
                    }
                    _ => base,
                }
            })
            .collect()
    }

    fn width(&self, item: &Item, size: f32) -> f32 {
        match item.what {
            What::Line if crate::fit::get(crate::fit::LINES) == 1 => 9.,
            // Not there, and the room beside it neither.
            What::Line => -self.gap(),
            What::Rule(_) => 9.,
            _ => size,
        }
    }

    /// One step of every movement. False: all is at rest.
    /// Where each sign begins, counted from the left end of the row, by what it shows.
    fn places(&self) -> Vec<(String, f32)> {
        let mut x = 0.;
        self.items.iter().map(|i| {
            let at = x;
            x += self.width(i, i.size) + self.gap();
            (self.token(i), at)
        }).collect()
    }

    /// Changes the order with `change`; every sign that got another place glides there from where it stood.
    fn glide(&mut self, change: impl FnOnce(&mut Dock)) {
        let before = self.places();
        change(self);
        let after = self.places();
        for (key, at) in &after {
            if key.is_empty() {
                continue;
            }
            if let Some((_, was)) = before.iter().find(|b| &b.0 == key) {
                // The same signs in another order: the row is as long as before, and begins where it did.
                let by = was - at;
                if by.abs() > 0.5 {
                    *self.shift.entry(key.clone()).or_insert(0.) += by;
                }
            }
        }
    }

    fn step(&mut self) -> bool {
        if self.haul.as_ref().is_some_and(|h| h.going) {
            return self.haul_step();
        }
        let mut moving = false;
        let now = ticks();
        // After a rest the first step is as long as one picture; a late one makes up for it, within reason.
        let passed = match now - self.stepped { 0 => 1., p if p > 200 => 16., p => (p as f32).min(50.) } / 16.67;
        self.stepped = now;
        let passed = passed * pace(self.theme.own.style());
        let part = |of: f32| 1. - (1. - of).powf(passed);
        // Signs on their way to a new place: quick first, soft at the end.
        self.shift.retain(|_, by| {
            *by *= 1. - part(0.26);
            by.abs() > 0.3
        });
        moving |= !self.shift.is_empty();
        let wanted = self.wanted();
        for (i, want) in self.items.iter_mut().zip(wanted) {
            if (i.size - want).abs() > 0.15 {
                i.size += (want - i.size) * part(0.26);
                moving = true;
            } else {
                i.size = want;
            }
            moving |= i.hop > 0;
            // A program that never opened a window stops hopping after a while.
            if i.hop > 0 && ticks() - i.hop >= HOPS * HOP {
                i.hop = 0;
            }
        }
        // Hidden until the mouse comes: it sinks a moment after the mouse has left.
        if self.hides() && self.mouse.is_none() && self.out && ticks().saturating_sub(self.left) > crate::ways::get(crate::ways::HIDE_WAIT) as u64 {
            self.out = false;
        }
        let goal = if self.out { 1. } else { 0. };
        if (self.shown - goal).abs() > 0.004 {
            self.shown += (goal - self.shown) * part(1. - 0.8f32.powf(crate::ways::get(crate::ways::HIDE_SPEED) as f32 / 100.));
            moving = true;
        } else {
            self.shown = goal;
        }
        moving |= self.hides() && self.out && self.mouse.is_none();
        moving |= self.stirs() || self.items.iter().any(|i| i.pressed > 0 && ticks() - i.pressed < 400);
        moving |= self.landed > 0;
        self.reach();
        self.redraw();
        moving
    }

    /// Only the shelf takes the mouse while nothing is grown, so what is above it stays within reach of the windows
    /// behind. Sunk into the edge, a thin strip waits for the mouse.
    fn reach(&mut self) {
        let grown = self.mouse.is_some() || self.items.iter().any(|i| i.size > self.base() + 0.5 || i.hop > 0);
        let total: f32 = self.items.iter().map(|i| self.width(i, self.base())).sum::<f32>() + self.gap() * (self.items.len() as f32 - 1.) + 2. * self.ends();
        let now = (grown, self.items.len(), self.shown < 0.5, total.ceil() as i32);
        if now == self.open {
            return;
        }
        self.open = now;
        unsafe {
            let scale = self.canvas.scale();
            let (long, deep) = (self.long(), self.deep());
            let part = if grown {
                CreateRectRgn(0, 0, self.at.right - self.at.left, self.at.bottom - self.at.top)
            } else {
                // A few points more than the shelf on every side: it lies between two pixels, and is shifted by one now and
                // then to spare the screen. Cut exactly, its rim was missing at the right end. Sunk, a thin strip waits.
                let first = self.begin(total - 2. * self.ends()) - self.ends();
                let r = if self.shown < 0.5 { {
                    let (from, to) = if self.n > 0 { (first, first + total) } else { (first.min(long / 4.), (first + total).max(long * 3. / 4.)) };
                    rect(from, deep - 3., to, deep)
                } } else { rect(first - SPARE, deep - under() - self.shelf() - SPARE, first + total + SPARE, deep) };
                let r = self.canvas.flip(self.lay(r));
                CreateRectRgn((r.l * scale).floor() as i32, (r.t * scale).floor() as i32, (r.r * scale).ceil() as i32, (r.b * scale).ceil() as i32)
            };
            SetWindowRgn(self.hwnd, Some(part), false);
        }
    }

    fn picture(&mut self, path: &str) -> Option<ID2D1Bitmap> {
        if !self.icons.contains_key(path)
            && let Some(made) = self.pictures.get(path).filter(|p| !p.pixels.is_empty()).and_then(|p| self.canvas.bitmap(p))
        {
            self.icons.insert(path.to_string(), made);
        }
        self.icons.get(path).cloned()
    }

    fn paint(&mut self) {
        if self.haul.as_ref().is_some_and(|h| h.going) {
            return self.haul_paint();
        }
        self.canvas.nudge(self.care.0.0, self.care.0.1);
        if !self.canvas.begin(rgb(0, 0.)) {
            return;
        }
        let (gone, seen) = self.way_out();
        self.canvas.veil(self.care.1 * seen);
        if self.canvas.lost.replace(false) {
            self.icons.clear();
        }
        let (wide, high) = (self.long(), self.deep());
        let side = self.side();
        self.canvas.mirror(crate::words::arabic() && !side.upright(), wide);
        let (look, base) = (self.look, self.base());
        let kashkool = self.theme.square();
        let sunk = gone * (under() + self.shelf() + 6.);
        let total = self.total();
        let floor = high - under() + sunk;
        let first = self.begin(total);
        let shelf = rect(first - self.ends(), floor - self.shelf(), first + total + self.ends(), floor);

        // ---- the shelf, in the way of the look
        let way = self.settings.way();
        let round = self.round();
        // A square shelf keeps a little off the rim of its window, so that all four of its lines are whole, also
        // when the picture is shifted a pixel to spare the screen.
        let shelf = if round == 0. { rect(shelf.l + 2., shelf.t + 2., shelf.r - 2., shelf.b) } else { shelf };
        // Its glass is made for the shelf at rest and drawn out as the icons grow: not made anew for every step.
        let still: f32 = self.items.iter().map(|i| self.width(i, base)).sum::<f32>() + self.gap() * (self.items.len() as f32 - 1.);
        let begun = self.begin(still);
        let rest = rect(begun - self.ends(), high - under() - self.shelf(), begun + still + self.ends(), high - under());
        self.shelf_at = shelf;
        if !self.bare() {
            self.canvas.drawn_out(self.lay(shelf), round, self.lay(rest), &look);
            self.ground_kept(self.lay(shelf), round);
        }
        // ---- what stands on it
        let mut zones = Vec::new();
        let mut x = first;
        let mut name: Option<(String, Rect)> = None;
        for n in 0..self.items.len() {
            let (what, size) = (self.items[n].what, self.items[n].size);
            let w = self.width(&self.items[n], size);
            if what == What::Line && crate::fit::get(crate::fit::LINES) == 0 {
                x += w + self.gap();
                continue;
            }
            if what == What::Line {
                self.canvas.fill(self.lay(rect(x + 4., shelf.t + 12., x + 5., shelf.b - 12.)), look.line, 0.);
                x += w + self.gap();
                continue;
            }
            if matches!(what, What::Rule(_)) {
                let dx = self.shift.get(&self.token(&self.items[n])).copied().unwrap_or(0.);
                zones.push((rect(x - self.gap() / 2., shelf.t, x + w + self.gap() / 2., high), n));
                self.canvas.fill(self.lay(rect(x + dx + 4., shelf.t + 12., x + dx + 5., shelf.b - 12.)), if self.hot == Some(n) { look.dim } else { look.line }, 0.);
                x += w + self.gap();
                continue;
            }
            // A program that is starting hops, and so does one that calls.
            let up = self.stir(&self.items[n]).0;
            // On its way to a new place it stands a little off; held and pulled, it follows the mouse, lifted.
            let lifted = self.pulled && self.held.as_ref().is_some_and(|h| h.0 == self.token(&self.items[n]));
            let dx = match self.mouse {
                Some(m) if lifted => m - size / 2. - x,
                _ => self.shift.get(&self.token(&self.items[n])).copied().unwrap_or(0.),
            };
            let up = up + if lifted { 7. } else { 0. };
            let spot = self.lay(rect(x + dx, floor - around() - size - up, x + dx + size, floor - around() - up));
            zones.push((rect(x - self.gap() / 2., shelf.t - (size - base), x + size + self.gap() / 2., high), n));
            self.sign(n, spot);
            if let What::Task(t) = what
                && let Some(task) = self.tasks.get(t)
                && !task.windows.is_empty()
                && crate::fit::get(crate::fit::DOT) < 2
            {
                let in_front = task.windows.contains(&self.front);
                let calls = self.calling(task).is_some();
                let half = if way == Way::Tiling || crate::fit::get(crate::fit::DOT) == 1 { if in_front { size * 0.4 } else { size * 0.2 } } else if in_front { 6. } else { 2. };
                let (cx, y) = (x + dx + size / 2., floor - (around() / 2. + 1.75).min(6.));
                self.canvas.fill(self.lay(rect(cx - half, y, cx + half, y + 3.5)), if calls { look.danger } else if in_front { look.second } else { look.dim }, if kashkool { 0. } else { 1.75 });
            }
            if self.hot == Some(n) && self.mouse.is_some() && self.opened != Some(n) {
                // Every window for itself: then its title tells them apart.
                let title = match what {
                    What::Task(t) if crate::ways::on(crate::ways::APART) => self.tasks.get(t).and_then(|t| t.windows.first()).map(|w| tasks::title_of(HWND(*w as _))),
                    _ => None,
                };
                name = Some((title.filter(|t| !t.is_empty()).unwrap_or_else(|| self.items[n].name.clone()), spot));
            }
            x += w + self.gap();
        }

        // ---- the name of what is under the mouse, above it
        if let Some((name, spot)) = name.filter(|n| !n.0.is_empty() && !(self.peeked.is_some() && crate::bar::peek_window().is_some_and(|p| unsafe { IsWindowVisible(p.hwnd()).as_bool() })) && crate::ways::on(crate::ways::NAMES) && !crate::menu::up()) {
            self.name_plate(&name, spot);
        }
        self.zones = zones;
        self.tell_icons();
        if crate::speak::asked() {
            let parts = self.zones.iter().filter_map(|(r, n)| {
                let i = self.items.get(*n).filter(|i| !i.name.is_empty())?;
                let [l, t, right, b] = self.on_screen(*r).map(|v| v as i32);
                let place = RECT { left: l - self.at.left, top: t - self.at.top, right: right - self.at.left, bottom: b - self.at.top };
                // An app with open windows says so.
                let on = matches!(i.what, What::Task(t) if self.tasks.get(t).is_some_and(|t| !t.windows.is_empty()));
                Some(crate::speak::Part { name: crate::words::said(&i.name).into_owned(), on, place, ..Default::default() })
            });
            crate::speak::note(self.hwnd, "Dock", parts.collect());
        }
        self.canvas.end();
    }

    /// One sign, upright in this place of the window, whatever way the dock stands.
    fn sign(&mut self, n: usize, spot: Rect) {
        let (what, size, icon) = (self.items[n].what, self.items[n].size, self.items[n].icon.clone());
        let (look, kashkool) = (self.look, self.theme.square());
            match what {
                What::Add => {
                    self.canvas.stroke(spot.inset(size * 0.08, size * 0.08), look.line, if kashkool { 0. } else { size * 0.24 }, 1.5);
                    self.canvas.icon(0xE710, spot, size * 0.36, look.text);
                }
                What::Sign => {
                    // The program's own sign: a square and a pill on a plate.
                    let unit = size / 44.;
                    let (mx, my) = ((spot.l + spot.r) / 2., (spot.t + spot.b) / 2.);
                    // In the flat icon styles the plate goes, so the first sign sits like the others.
                    let pack = self.settings.pack.clone();
                    let flat = matches!(pack.as_str(), "mono" | "tint" | "pastel" | "line" | "pixel");
                    if !flat || kashkool {
                        self.canvas.fill(spot.inset(2. * unit, 2. * unit), if kashkool { look.base } else { alpha(look.text, 0.09) }, if kashkool { 0. } else { size * 0.26 });
                    }
                    let plain = matches!(pack.as_str(), "mono" | "line");
                    if kashkool {
                        self.canvas.stroke(spot.inset(2. * unit, 2. * unit), look.text, 0., 1.5);
                    }
                    match self.settings.dock_sign.as_str() {
                        "image" => {
                            // Their own picture, whole and never stretched: fitted into the square by its longer side.
                            let file = sign_file();
                            let shape = self.pictures.get(&file).map(|p| (p.width.max(1) as f32, p.height.max(1) as f32));
                            if let (Some(bitmap), Some((w, h))) = (self.picture(&file), shape) {
                                let side = spot.w() - 6. * unit;
                                let (w, h) = if w >= h { (side, side * h / w) } else { (side * w / h, side) };
                                self.canvas.image(&bitmap, rect(mx - w / 2., my - h / 2., mx + w / 2., my + h / 2.), 1.);
                            }
                        }
                        "dockt" => {
                            // Dockt's own mark: a window above, and under it a small square and a long pill (the dock).
                            let f = 26. * unit / 272.;
                            let p = |x: f32, y: f32, w: f32, h: f32| rect(mx + (x - 256.) * f, my + (y - 250.) * f, mx + (x + w - 256.) * f, my + (y + h - 250.) * f);
                            let round = if kashkool { 0. } else { 14. * f };
                            self.canvas.stroke(p(132., 132., 248., 136.), look.text, round, (24. * f).max(1.2));
                            let low = if plain { alpha(look.text, 0.6) } else { look.accent };
                            self.canvas.fill(p(120., 308., 72., 72.), low, round);
                            self.canvas.fill(p(216., 308., 176., 72.), low, round);
                        }
                        "search" => self.canvas.icon(glyph::SEARCH, spot, 19. * unit, look.text),
                        _ => {
                            // Four panes, as the Start button of Windows has them.
                            let (pane, gap, round) = (9.5 * unit, 1.6 * unit, if kashkool { 0. } else { 1.6 * unit });
                            for (dx, dy) in [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)] {
                                let (cx, cy) = (mx + dx * (pane + gap) / 2., my + dy * (pane + gap) / 2.);
                                let r = rect(cx - pane / 2., cy - pane / 2., cx + pane / 2., cy + pane / 2.);
                                if pack == "line" {
                                    self.canvas.stroke(r.inset(0.75, 0.75), look.text, round, 1.5);
                                } else {
                                    self.canvas.fill(r, if plain { look.text } else { look.accent }, round);
                                }
                            }
                        }
                    }
                }
                _ => match self.picture(&icon) {
                    Some(bitmap) => {
                        let (bright, pressed) = (self.stir(&self.items[n]).1, ticks().saturating_sub(self.items[n].pressed));
                        // A command answers its press by dipping for a moment.
                        let dip = if pressed < 260 { size * 0.06 * (pressed as f32 / 260. * std::f32::consts::PI).sin() } else { 0. };
                        self.show_sign(&icon, &bitmap, spot.inset(dip, dip), bright);
                    }
                    None => {
                        self.canvas.fill(spot.inset(size * 0.12, size * 0.12), look.line, size * 0.2);
                        // Windows has no picture for it (the program is gone): never an empty tile.
                        if self.pictures.get(&icon).is_some_and(|p| !p.key.is_empty()) {
                            self.canvas.icon(0xECAA, spot, size * 0.42, look.text);
                        }
                    }
                },
            }
    }

    /// How round the shelf is. A full capsule where the style is round, as the bar's islands are; `Look::corner` makes the
    /// style's own of it.
    fn round(&self) -> f32 {
        match self.theme.shape() {
            _ if self.theme.square() => 0.,
            // The person's own, whatever the style makes of its corners.
            _ if crate::fit::get(crate::fit::ROUND) >= 0 => self.shelf() / 2. * crate::fit::px(crate::fit::ROUND) / 100. * crate::rules::PANEL / self.look.panel_radius.max(0.1),
            Shape::Windows | Shape::Aero | Shape::Mac => crate::rules::PANEL * 1.6,
            _ => self.shelf() / 2.,
        }
    }

    fn at(&self, l: LPARAM) -> (f32, Option<usize>) {
        let p = self.point(l);
        (p.x, self.zones.iter().find(|z| z.0.has(p)).map(|z| z.1))
    }

    fn point(&self, l: LPARAM) -> Dot {
        self.flat((l.0 & 0xFFFF) as i16 as i32, (l.0 >> 16 & 0xFFFF) as i16 as i32)
    }

    /// Where a sign stands on the screen when the mouse is not on the dock, in pixels.
    fn icon_at(&self, n: usize) -> Option<[f32; 4]> {
        let zone = self.zones.iter().find(|z| z.1 == n)?.0;
        let (size, middle, foot) = (self.base(), (zone.l + zone.r) / 2., self.deep() - under() - 8.);
        Some(self.on_screen(rect(middle - size / 2., foot - size, middle + size / 2., foot)))
    }

    /// Tells the others where each window's program stands.
    fn tell_icons(&self) {
        if self.n > 0 {
            return;
        }
        let mut all = Vec::new();
        for (_, n) in &self.zones {
            if let What::Task(t) = self.items[*n].what
                && let (Some(task), Some(at)) = (self.tasks.get(t), self.icon_at(*n))
            {
                all.extend(task.windows.iter().map(|w| (*w, at)));
                if let Ok(mut i) = PROGRAMS.lock() {
                    i.retain(|p| p.0 != task.path);
                    i.push((task.path.clone(), at));
                }
            }
        }
        if let Ok(mut i) = ICONS.lock() {
            *i = all;
        }
    }

    fn press(&mut self, n: usize, new: bool) {
        let Some(item) = self.items.get(n) else { return };
        match item.what {
            What::Sign => crate::find::toggle(),
            What::Add => crate::edit::open_dock(self.n),
            What::Task(_) => self.act(n, if new { crate::acts::Act::New } else { crate::acts::Act::Switch }),
            What::Downloads | What::Folder(_) | What::Bin => {
                // The folder opens as a stack of its newest things, standing on its sign. So does the Recycle Bin.
                let (folder, name) = (item.icon.clone(), item.name.clone());
                let zone = self.zones.iter().find(|z| z.1 == n).map_or(rect(0., 0., 0., 0.), |z| z.0);
                let r = self.on_screen(rect(zone.l, self.deep() - under() - self.shelf(), zone.r, self.deep()));
                let side = self.side();
                let from = match side {
                    Side::Bottom => (((r[0] + r[2]) / 2.) as i32, r[1] as i32),
                    Side::Left => (r[2] as i32, ((r[1] + r[3]) / 2.) as i32),
                    Side::Right => (r[0] as i32, ((r[1] + r[3]) / 2.) as i32),
                };
                // Its name goes first: the panel takes a picture of what is behind it, and the name would be in it.
                self.opened = Some(n);
                self.paint();
                unsafe { _ = windows::Win32::Graphics::Dwm::DwmFlush() };
                crate::stack::toggle(crate::stack::About { folder, name: crate::words::said(&name).into_owned(), from, side });
            }
            What::Line | What::Rule(_) => {}
        }
        self.animate();
    }

    /// The small live pictures of a program's windows, above its sign: they come when the mouse rests on it and go
    /// when it has left both the sign and the pictures. False: there is nothing to watch any more.
    fn peek(&mut self) -> bool {
        let Some(peek) = crate::bar::peek_window() else { return true };
        // Never over the menu: they come again when it is gone.
        if crate::menu::up() {
            return true;
        }
        // Asked for by a click they come in any case.
        let asked = self.rested == 0;
        let task = self.hot.and_then(|n| match self.items.get(n).map(|i| i.what) {
            Some(What::Task(t)) if self.tasks.get(t).is_some_and(|t| !t.windows.is_empty()) => Some((n, t)),
            _ => None,
        });
        unsafe {
            let mut at = POINT::default();
            _ = GetCursorPos(&mut at);
            if let Some((n, t)) = task {
                let own = crate::items::of(&self.tasks[t].path).is_some_and(|o| o.still);
                if self.peeked.is_none() && !asked && (own || !crate::ways::on(crate::ways::PEEKS)) {
                    return true;
                }
                if self.peeked != Some(t) && ticks() - self.rested >= crate::ways::get(crate::ways::PEEK_WAIT) as u64 {
                    let Some(zone) = self.zones.iter().find(|z| z.1 == n).map(|z| z.0) else { return true };
                    let slot = self.on_screen(rect(zone.l, self.deep() - under() - self.shelf() - 8., zone.r, self.deep())).map(|v| v as i32);
                    crate::peek::show(peek, crate::peek::About { windows: self.tasks[t].windows.clone(), slot, top: false, side: self.side() });
                    self.peeked = Some(t);
                    self.redraw();
                }
                return true;
            }
            if self.peeked.is_some() {
                let mut over = RECT::default();
                _ = GetWindowRect(peek.hwnd(), &mut over);
                // The strip between the pictures and the dock counts too, so the way to them is safe.
                match self.side() {
                    Side::Bottom => over.bottom = self.at.bottom,
                    Side::Left => over.left = self.at.left,
                    Side::Right => over.right = self.at.right,
                }
                if at.x >= over.left && at.x < over.right && at.y >= over.top && at.y < over.bottom {
                    return true;
                }
                crate::peek::hide(peek);
                self.peeked = None;
                self.redraw();
            }
            self.hot.is_some()
        }
    }

    /// The pictures of its windows at once, without waiting for the mouse to rest.
    fn pictures_of(&mut self, n: usize, t: usize) {
        if self.peeked != Some(t) {
            (self.hot, self.rested) = (Some(n), 0);
            self.peek();
        }
    }

    /// The menu takes the place of the pictures and stands beyond the shelf, whichever edge the dock is at.
    fn show_menu(&mut self, lines: Vec<crate::menu::Line>) {
        use crate::menu::Clear;
        if self.peeked.take().is_some()
            && let Some(peek) = crate::bar::peek_window()
        {
            crate::peek::hide(peek);
        }
        let shelf = self.on_screen(rect(0., self.deep() - under() - self.shelf(), 1., self.deep())).map(|v| v as i32);
        let clear = match self.side() {
            Side::Bottom => Clear::Above(shelf[1]),
            Side::Left => Clear::RightOf(shelf[2]),
            Side::Right => Clear::LeftOf(shelf[0]),
        };
        self.menu_token = self.menu_for.and_then(|n| self.items.get(n)).map_or(String::new(), |i| self.token(i));
        crate::menu::show_clear(self.hwnd, WM_MENU, lines, clear);
        // The name over the sign would lie on the menu: it goes.
        self.redraw();
    }

    fn menu(&mut self, n: Option<usize>) {
        use crate::menu::{line, rule};
        let task = n.and_then(|n| match self.items.get(n).map(|i| i.what) {
            Some(What::Task(t)) => self.tasks.get(t).cloned(),
            _ => None,
        });
        let folder = matches!(n.and_then(|n| self.items.get(n)), Some(Item { what: What::Folder(_), .. }));
        let mut lines = Vec::new();
        if let Some(task) = &task {
            let command = task.path.starts_with("cmd:");
            if !command {
                lines.push(line(1, 0xE8A7, "New window"));
                if task.path.to_lowercase().ends_with(".exe") || task.path.to_lowercase().ends_with(".lnk") {
                    lines.push(line(10, 0xE7EF, "Run as administrator"));
                }
            }
            if !task.windows.is_empty() {
                lines.push(line(2, 0xE8BB, if task.windows.len() > 1 { "Close all windows" } else { "Close window" }));
            }
            lines.push(if self.n > 0 { line(6, 0xE77A, "Remove from this dock") } else { line(6, 0xE718, if tasks::kept(dock_ways::plain(&task.key)) { "Unpin from the dock" } else { "Pin to the dock" }) });
            for k in docks::there().into_iter().filter(|k| *k != self.n && !docks::holds(*k, &task.path)) {
                lines.push(line(40 + k, 0xE710, ["", "Add to dock 2", "Add to dock 3", "Add to dock 4"][k]));
            }
            lines.push(line(11, 0xE70F, "Customize this icon"));
            if Settings::load().tiling && let Some(file) = file_of(task) {
                let mut never = line(18, 0xE73F, "Never tile this app");
                never.on = Settings::load().tile_float.contains(&file);
                lines.push(never);
            }
            // A program with a drawn logo can show its own icon instead, and go back.
            if crate::logos::of(&task.path).is_some() {
                lines.push(line(9, 0xE8B9, if tasks::draws(&task.path) { "Use original icon" } else { "Use Dockt icon" }));
            }
            lines.push(rule());
        }
        if matches!(n.and_then(|n| self.items.get(n)).map(|i| i.what), Some(What::Rule(_))) {
            lines.push(line(13, 0xE74D, "Remove separator"));
            lines.push(rule());
        }
        let what = n.and_then(|n| self.items.get(n)).map(|i| i.what);
        if what == Some(What::Sign) {
            lines = start_lines();
        }
        if matches!(what, Some(What::Folder(_) | What::Downloads | What::Bin)) {
            lines.push(line(19, 0xE8DA, "Open"));
            if what == Some(What::Bin) && crate::system::bin() > 0 {
                lines.push(line(24, 0xE74D, "Empty Recycle Bin"));
            }
            lines.push(rule());
        }
        if folder {
            lines.push(line(7, 0xE74D, "Remove from the dock"));
            lines.push(rule());
        }
        if n.is_some() && what != Some(What::Sign) {
            lines.push(line(12, 0xE76F, "Add a separator"));
        }
        // On an app, a folder or a separator the menu is about that alone. What is about the dock is one step further.
        if matches!(n.and_then(|n| self.items.get(n)).map(|i| i.what), Some(What::Task(_) | What::Folder(_) | What::Rule(_) | What::Sign | What::Downloads | What::Bin)) {
            lines.push(rule());
            lines.push(line(35, 0xE90E, "Dock options"));
            self.menu_for = n;
            return self.show_menu(lines);
        }
        lines.push(line(14, 0xE710, "Add a command"));
        lines.push(line(8, 0xE8F4, "Add a folder"));
        lines.push(rule());
        // Arrows are turned round in Arabic, where they follow the reading; left stays left on the screen.
        let (left, right) = if crate::words::arabic() { (0xE72A, 0xE72B) } else { (0xE72B, 0xE72A) };
        for (id, sign, words, side) in [(30, 0xE74B, "Move to the bottom", Side::Bottom), (31, left, "Move to the left", Side::Left), (32, right, "Move to the right", Side::Right)] {
            if side != self.side() {
                lines.push(line(id, sign, words));
            }
        }
        if crate::tile::screens().len() > 1 {
            lines.push(line(34, 0xE7F4, "Move to the next screen"));
        }
        let mut pin = line(33, 0xE718, "Lock position");
        pin.on = self.settings.dock_pin;
        lines.push(pin);
        lines.push(rule());
        let mut hide = line(4, 0xE70D, "Auto-hide");
        hide.on = self.settings.dock_hide;
        lines.push(hide);
        if self.n > 0 {
            let mut bare = line(16, 0xE7F8, "Hide the background");
            bare.on = self.own.bare;
            lines.push(bare);
            lines.push(rule());
            lines.push(line(3, 0xE771, "Customize this dock"));
            lines.push(line(17, 0xE74D, "Remove this dock"));
            self.menu_for = n;
            return self.show_menu(lines);
        }
        let mut zoom = line(5, 0xE8A3, "Magnify on hover");
        zoom.on = self.settings.dock_zoom;
        lines.push(zoom);
        lines.push(rule());
        if docks::there().len() + 1 < docks::MOST {
            lines.push(line(15, 0xE710, "Add another dock"));
        }
        lines.push(line(3, 0xE771, "Customize Dockt"));
        lines.push(line(crate::bar::RESTART, 0xE72C, "Restart Dockt"));
        lines.push(line(crate::bar::QUIT, 0xE7E8, "Quit Dockt"));
        self.menu_for = n;
        self.show_menu(lines);
    }

    /// What was chosen in the menu, for the sign it was opened on.
    fn chosen(&mut self, chosen: i32) {
        let token = std::mem::take(&mut self.menu_token);
        let n = self.menu_for.take().and_then(|_| self.items.iter().position(|i| self.token(i) == token));
        let task = n.and_then(|n| match self.items.get(n).map(|i| i.what) {
            Some(What::Task(t)) => self.tasks.get(t).cloned(),
            _ => None,
        });
        let folder = n.and_then(|n| match self.items.get(n) {
            Some(Item { what: What::Folder(_), icon, .. }) => Some(icon.clone()),
            _ => None,
        });
        unsafe {
            match chosen {
                35 => self.menu(None),
                19 => n.and_then(|n| self.items.get(n)).map(|i| i.icon.clone()).into_iter().for_each(|f| _ = open(&f, "")),
                24 => _ = std::thread::spawn(|| _ = windows::Win32::UI::Shell::SHEmptyRecycleBinW(None, windows::core::PCWSTR::null(), windows::Win32::UI::Shell::SHERB_NOSOUND)),
                60..=71 => start_does(chosen as usize - 60),
                1 => {
                    if let (Some(n), Some(task)) = (n, &task) {
                        self.starts(n);
                        crate::tasks::launch(&task);
                    }
                }
                2 => task.iter().flat_map(|t| t.windows.iter()).for_each(|&w| tasks::close(w)),
                3 if self.n > 0 => crate::edit::open_dock(self.n),
                3 => crate::edit::open_at("Dock"),
                15 => {
                    if let Some(n) = docks::another(self.settings.dock_side) {
                        crate::edit::open_dock(n);
                    }
                    _ = PostMessageW(Some(self.hwnd), WM_DOCKS, WPARAM(0), LPARAM(0));
                }
                16 => {
                    docks::change(self.n, |o| o.bare = !o.bare);
                    self.read();
                }
                17 => {
                    docks::change(self.n, |o| o.on = false);
                    self.read();
                }
                41..=43 => {
                    if let Some(task) = &task {
                        docks::turn(chosen as usize - 40, &task.path, &task.name);
                        _ = PostMessageW(Some(self.hwnd), WM_DOCKS, WPARAM(0), LPARAM(0));
                    }
                }
                10 => n.into_iter().for_each(|n| self.act(n, crate::acts::Act::Admin)),
                11 => {
                    if let Some(task) = &task {
                        crate::edit::open_icon(&task.path);
                    }
                }
                12 => n.into_iter().for_each(|n| self.part_after(n)),
                13 => n.into_iter().for_each(|n| self.unpart(n)),
                14 if self.n > 0 => crate::edit::open_dock(self.n),
                14 => crate::edit::open_icon(""),
                30..=32 => self.move_to(Side::of(chosen as usize - 30), self.screen()),
                33 => {
                    self.settings.dock_pin = !self.settings.dock_pin;
                    self.keep();
                }
                34 => {
                    let all = crate::tile::screens();
                    let now = all.iter().position(|s| s.0 == self.screen()).unwrap_or(0);
                    if let Some(next) = all.get((now + 1) % all.len().max(1)) {
                        self.move_to(self.side(), next.0);
                    }
                }
                298 | 299 => crate::bar::ask(chosen as usize),
                7 => {
                    if let Some(folder) = &folder {
                        let mut all = folders(self.n);
                        all.retain(|f| f != folder);
                        keep_folders(self.n, &all);
                        self.fill();
                    }
                }
                18 => {
                    if let Some(file) = task.as_ref().and_then(file_of) {
                        crate::sheet::tiling(|s| if s.tile_float.contains(&file) { s.tile_float.retain(|f| *f != file) } else { s.tile_float.push(file) });
                    }
                }
                6 if self.n > 0 => {
                    if let Some(task) = &task {
                        docks::turn(self.n, &task.path, "");
                        self.follow();
                    }
                }
                6 => {
                    if let Some(task) = &task {
                        let task = Task { key: dock_ways::plain(&task.key).to_string(), ..task.clone() };
                        if tasks::kept(&task.key) { tasks::let_go(&task.key) } else { _ = tasks::place(&task, usize::MAX) }
                    }
                }
                9 => {
                    if let Some(task) = &task {
                        tasks::set_draws(&task.path, !tasks::draws(&task.path));
                        // Fetched anew, here and wherever else it shows.
                        self.pictures.remove(&task.path);
                        self.read();
                        crate::bar::look_again();
                    }
                }
                4 if self.n > 0 => {
                    docks::change(self.n, |o| o.hide = !o.hide);
                    self.read();
                }
                4 | 5 | 20..=23 => {
                    match chosen {
                        4 => self.settings.dock_hide = !self.settings.dock_hide,
                        5 => self.settings.dock_zoom = !self.settings.dock_zoom,
                        n => self.settings.dock_sign = ["windows", "search", "dockt", "none"][(n - 20) as usize].into(),
                    }
                    self.settings.save();
                    self.read();
                    if let Ok(bar) = FindWindowW(crate::bar::CLASS, None) {
                        _ = PostMessageW(Some(bar), crate::bar::WM_READ, WPARAM(0), LPARAM(0));
                    }
                }
                _ => {}
            }
        }
        self.animate();
    }

    fn state(&self) {
        let scale = self.canvas.scale();
        let visible = unsafe { IsWindowVisible(self.hwnd).as_bool() };
        let mut out = format!("on {}\r\nvisible {}\r\nshown {:.2}\r\ntop {}\r\nbottom {}\r\n", self.settings.dock as u8, visible as u8, self.shown, self.at.top, self.at.bottom);
        let (x, y) = self.middle();
        let covered = tasks::desktop_over(x, y);
        out += &format!("side {:?}\r\npinned {}\r\nshelf {}\r\n", self.side(), self.settings.dock_pin as u8, self.on_screen(self.shelf_at).map(|v| format!("{v:.0}")).join(" "));
        out += &format!("covered {}\r\ntaken {}\r\nhops {}\r\n", covered as u8, dock_ways::TAKEN.load(std::sync::atomic::Ordering::Relaxed) as u8, self.items.iter().filter(|i| i.hop > 0).count());
        out += &format!("out {}\r\nhand {:?}\r\ncalls {}\r\nregion {:?}\r\n", self.out as u8, self.hand, self.called.len(), self.open);
        for (r, n) in &self.zones {
            let i = &self.items[*n];
            let middle = self.deep() - under() - self.shelf() / 2.;
            let at = self.on_screen(rect(r.l, middle, r.r, middle));
            let (x, y) = ((at[0] + at[2]) / 2. / scale, (at[1] + at[3]) / 2. / scale);
            if let What::Task(t) = i.what {
                self.tasks.get(t).iter().flat_map(|t| &t.windows).for_each(|w| out += &format!("window {w}\r\n"));
            }
            out += &format!("item {} {} {:?} {:.0} {}\r\n", (x * scale) as i32, (y * scale) as i32, i.what, i.size, i.name);
        }
        _ = std::fs::write(join(&crate::settings::folder(), &if self.n == 0 { "dock.txt".to_string() } else { format!("dock-{}-shown.txt", self.n + 1) }), out);
    }
}

unsafe extern "system" fn handle(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // Its number is kept with the window.
    let n = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as usize;
    as_dock(n.min(docks::MOST - 1), || unsafe { handled(hwnd, message, w, l) })
}

unsafe fn handled(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_PAINT => {
                if with(|d| d.paint()).is_none() {
                    crate::look::later(hwnd);
                }
                _ = ValidateRect(Some(hwnd), None);
            }
            WM_TIMER if w.0 == 7 => {
                with(|d| d.guard());
            }
            WM_TIMER if w.0 == dock_ways::CLICK => {
                if with(|d| d.single()).is_some() {
                    _ = KillTimer(Some(hwnd), dock_ways::CLICK);
                }
            }
            WM_TIMER if w.0 == dock_ways::KNOCK => {
                if with(|d| {
                    if d.mouse.is_some() && d.hand != Some(false) {
                        d.out = true;
                        d.animate();
                    }
                }).is_some() {
                    _ = KillTimer(Some(hwnd), dock_ways::KNOCK);
                }
            }
            WM_DOCKS => stand_up(),
            WM_UP if IsWindowVisible(hwnd).as_bool() => {
                // Taken off the top and put back; one that belongs among the windows or under them only comes above the desktop.
                let top = with(|d| d.level() == HWND_TOPMOST) != Some(false);
                for at in if top { [HWND_NOTOPMOST, HWND_TOPMOST] } else { [HWND_TOPMOST, HWND_NOTOPMOST] } {
                    _ = SetWindowPos(hwnd, Some(at), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                }
            }
            WM_HOTKEY => {
                with(|d| d.toggle());
            }
            WM_COMMANDED => {
                if let Some(command) = crate::items::COMMANDS.get(w.0) {
                    crate::items::run(command);
                }
            }
            WM_TIMER if w.0 == 9 => {
                if with(|d| d.peek()) == Some(false) {
                    _ = KillTimer(Some(hwnd), 9);
                }
            }
            WM_TIMER => {
                if with(|d| d.step()) == Some(false) {
                    crate::beat::off(hwnd, 1);
                }
            }
            WM_SETCURSOR if with(|d| d.takes_hold()) == Some(true) => {
                SetCursor(LoadCursorW(None, IDC_HAND).ok());
                return LRESULT(1);
            }
            WM_LBUTTONDOWN => {
                with(|d| {
                    if d.takes_hold() {
                        d.hold();
                        SetCapture(hwnd);
                        return;
                    }
                    if let (x, Some(n)) = d.at(l)
                        && !matches!(d.items[n].what, What::Sign | What::Line | What::Add)
                        && !crate::ways::on(crate::ways::LOCK)
                    {
                        (d.held, d.pulled, d.moved) = (Some((d.token(&d.items[n]), x)), false, false);
                        SetCapture(hwnd);
                    }
                });
            }
            WM_MOUSEMOVE => {
                with(|d| {
                    if d.haul.is_some() {
                        return d.hauled();
                    }
                    let (x, hot) = d.at(l);
                    d.grip = if d.held.is_none() { d.grip_at(d.point(l)) } else { haul::Grip::None };
                    // Beside a dock that stands upright its window reaches far for the names: out there the mouse has left.
                    if d.held.is_none() && d.side().upright() && d.point(l).y < d.deep() - under() - d.shelf() - d.base() * (d.grows() - 1.) - 12. {
                        if d.mouse.is_some() {
                            (d.mouse, d.lens, d.hot, d.left) = (None, None, None, ticks());
                            d.animate();
                        }
                        return;
                    }
                    if d.grip != haul::Grip::Gap || d.lens.is_none_or(|l| (l - x).abs() > 24.) {
                        d.lens = (d.grip != haul::Grip::Gap).then_some(x).or(d.lens);
                    }
                    // A sign that is held and pulled sideways follows the mouse and takes the place nearest to it.
                    if let Some(from) = d.held.as_ref().map(|h| h.1)
                        && (d.pulled || (x - from).abs() > 8.)
                    {
                        d.pulled = true;
                        d.carry(x);
                    }
                    if d.mouse.is_none() {
                        crate::pace::begin("over the dock", 700);
                        let mut track = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                        _ = TrackMouseEvent(&mut track);
                    }
                    if hot != d.hot {
                        d.rested = ticks();
                        SetTimer(Some(hwnd), 9, 100, None);
                    }
                    if d.shy {
                        return;
                    }
                    (d.mouse, d.hot) = (Some(x), hot);
                    d.knock();
                    d.animate();
                });
            }
            WM_MOUSELEAVE => {
                with(|d| {
                    (d.mouse, d.lens, d.hot, d.left, d.grip, d.shy) = (None, None, None, ticks(), haul::Grip::None, false);
                    d.animate();
                });
            }
            WM_LBUTTONUP | WM_MBUTTONUP => {
                with(|d| {
                    // Let go somewhere, the dock goes on to its place there. Only pressed, it was a press on the sign beside.
                    if d.haul.is_some() {
                        if d.let_go() {
                            _ = ReleaseCapture();
                            return;
                        }
                        d.haul = None;
                        _ = ReleaseCapture();
                    }
                    let pulled = d.pulled;
                    // What was pressed is meant, also when the signs have moved under the mouse meanwhile.
                    let pressed = d.held.as_ref().filter(|_| message == WM_LBUTTONUP).map(|h| h.0.clone());
                    // Let go, the sign settles softly into its place from where the mouse left it.
                    if pulled && let (Some((held, _)), Some(m)) = (d.held.clone(), d.mouse) {
                        let places = d.places();
                        let total = places.last().map_or(0., |l| l.1) + d.items.last().map_or(0., |i| d.width(i, i.size));
                        if let Some(n) = d.items.iter().position(|i| d.token(i) == held) {
                            let at = d.begin(total) + places[n].1;
                            d.shift.insert(held.clone(), m - d.items[n].size / 2. - at);
                        }
                        d.animate();
                    }
                    if message == WM_LBUTTONUP {
                        d.settle();
                        (d.held, d.pulled) = (None, false);
                        _ = ReleaseCapture();
                    }
                    if pulled {
                        return;
                    }
                    let meant = match pressed {
                        Some(token) => d.at(l).1.and_then(|_| d.items.iter().position(|i| d.token(i) == token)),
                        None => d.at(l).1,
                    };
                    if let Some(n) = meant {
                        match message {
                            WM_LBUTTONUP => d.clicked(n),
                            _ if matches!(d.items[n].what, What::Task(_)) => d.act(n, crate::ways::click(1)),
                            _ => d.press(n, true),
                        }
                    }
                });
            }
            WM_CAPTURECHANGED => {
                with(|d| {
                    if d.haul.as_ref().is_some_and(|h| h.held) && !d.let_go() {
                        d.haul = None;
                    }
                    // Taken out of the hand, by the lock screen or another window: the sign stays where it is by now.
                    if d.held.is_some() {
                        d.settle();
                        (d.held, d.pulled) = (None, false);
                        d.animate();
                    }
                });
            }
            WM_DROPFILES => {
                let drop = HDROP(w.0 as *mut _);
                let mut paths = Vec::new();
                for i in 0..DragQueryFileW(drop, u32::MAX, None) {
                    let mut path = [0u16; 1024];
                    DragQueryFileW(drop, i, Some(&mut path));
                    paths.push(text(&path));
                }
                let mut at = POINT::default();
                _ = DragQueryPoint(drop, &mut at);
                DragFinish(drop);
                dropped(paths, at);
            }
            WM_RBUTTONUP => {
                with(|d| {
                    match d.at(l).1 {
                        Some(n) if matches!(d.items[n].what, What::Task(_)) => d.act(n, crate::ways::click(2)),
                        n => d.menu(n),
                    }
                });
            }
            // Asked for with the dock free: it goes on living while the window for choosing is open.
            WM_MENU if w.0 == 8 => {
                with(|d| d.menu_for = None);
                if let Some(folder) = pick_folder(hwnd) {
                    with(|d| {
                        add_folder(d.n, &folder);
                        d.fill();
                    });
                }
            }
            WM_MENU => {
                with(|d| d.chosen(w.0 as i32));
            }
            WM_ICON => {
                let mut picture = take::<Picture>(l);
                with(|d| {
                    // A sign of one dark colour would be lost on a dark shelf: it is turned light, and the other way round.
                    // The person's own pictures stay as they are.
                    let own = picture.key == sign_file() || crate::items::of(&picture.key).is_some_and(|o| !o.picture.is_empty());
                    if !own {
                        tasks::adapt(&mut picture, d.look.dark);
                        // The chosen style, for every sign but these.
                        let a = d.look.accent;
                        crate::packs::style(&mut picture, &d.settings.pack, ((a.r * 255.) as u8, (a.g * 255.) as u8, (a.b * 255.) as u8), d.look.dark);
                    }
                    d.icons.remove(&format!("mirror:{}", picture.key));
                    d.icons.remove(&picture.key);
                    d.pictures.insert(picture.key.clone(), *picture);
                    d.redraw();
                });
            }
            WM_APPBAR => {
                if w.0 as u32 == ABN_POSCHANGED {
                    with(|d| d.read());
                }
            }
            WM_STATE => {
                with(|d| d.state());
            }
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            WM_DISPLAYCHANGE | WM_DPICHANGED => {
                with(|d| d.read()); // on its way it looks after its size itself
            }
            _ => return crate::speak::other(hwnd, message, w, l),
        }
        LRESULT(0)
    }
}

/// Makes the docks. On the thread that handles the messages.
pub fn start() {
    unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let class = WNDCLASSW { lpfnWndProc: Some(handle), hInstance: instance.into(), lpszClassName: CLASS, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() };
        RegisterClassW(&class);
    }
    make(0);
    stand_up();
}

/// Every further dock that was asked for is made, and shows what it holds now.
pub fn stand_up() {
    let known = first(|d| (d.known.clone(), d.front));
    for n in 1..docks::MOST {
        let made = as_dock(n, || with(|_| ())).is_some();
        if !made && docks::of(n).on {
            make(n);
        }
        if made || docks::of(n).on {
            as_dock(n, || {
                with(|d| {
                    if let Some((known, front)) = known.clone() {
                        (d.known, d.front) = (known, front);
                    }
                    d.order = docks::of(n).order;
                    d.follow();
                })
            });
        }
    }
}

fn make(n: usize) {
    unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let style = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP | WS_EX_NOACTIVATE;
        let Ok(hwnd) = CreateWindowExW(style, CLASS, &h(&if n == 0 { crate::NAME.to_string() } else { format!("{} {}", crate::NAME, n + 1) }), WS_POPUP, 0, 0, 100, 100, None, None, Some(instance.into()), None) else { return };
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, n as _);
        let settings = Settings::load();
        let theme = settings.theme_of(crate::settings::DOCK);
        let Ok(canvas) = Canvas::new(hwnd, &theme) else { return };
        let dock = Dock { n, own: docks::of(n), opened: None, over: None, shift: HashMap::new(), menu_for: None, menu_token: String::new(), hwnd, peeked: None, rested: 0, stepped: 0, care: ((0., 0.), 1.), canvas, look: Look::read(&theme), theme, settings, tasks: Vec::new(), known: Vec::new(), hand: None, key: 0, big: false, shy: false, waits: None, called: Vec::new(), front: 0, items: Vec::new(), pictures: HashMap::new(), icons: HashMap::new(), zones: Vec::new(), held: None, pulled: false, moved: false, order: if n > 0 { docks::of(n).order } else { crate::base::words_in(order_file()).unwrap_or_default().lines().map(String::from).collect() }, mouse: None, hot: None, shown: 0., out: true, left: 0, registered: false, room: RECT::default(), off: 0, told: false, haul: None, grip: haul::Grip::None, landed: 0, snap: false, kept_turn: 0., shelf_at: rect(0., 0., 0., 0.), lens: None, open: (false, 0, false, 0), below: false, aside: false, at: RECT::default() };
        THE.with(|s| *s[n].borrow_mut() = Some(dock));
        DragAcceptFiles(hwnd, true);
        crate::drops::listen(hwnd, [drops_of::<0>, drops_of::<1>, drops_of::<2>, drops_of::<3>][n]());
        as_dock(n, || with(|d| d.read()));
    }
}

/// What the dock with this number does with files that are carried over it.
fn drops_of<const N: usize>() -> crate::drops::Ways {
    crate::drops::Ways { over: |at, own| as_dock(N, || hung(at, own)), leave: || as_dock(N, hung_away), drop: |paths, at| as_dock(N, || dropped(paths, at)), into: |_| {} }
}

/// The programs as the bar knows them now, and the window in front.
static ICONS: std::sync::Mutex<Vec<(isize, [f32; 4])>> = std::sync::Mutex::new(Vec::new());
static PROGRAMS: std::sync::Mutex<Vec<(String, [f32; 4])>> = std::sync::Mutex::new(Vec::new());

/// Where the sign of a window's program stands on the dock, in pixels of the screen. One that has just opened is known
/// by its program.
pub fn icon_of(window: isize) -> Option<[f32; 4]> {
    if let Some(at) = ICONS.lock().ok()?.iter().find(|i| i.0 == window) {
        return Some(at.1);
    }
    let program = tasks::program_of(HWND(window as *mut _));
    PROGRAMS.lock().ok()?.iter().find(|p| p.0.eq_ignore_ascii_case(&program)).map(|p| p.1)
}

/// The same without asking Windows anything, for an answer that must come at once.
pub fn stands(window: isize) -> Option<[f32; 4]> {
    ICONS.try_lock().ok()?.iter().find(|i| i.0 == window).map(|i| i.1)
}

pub fn set(tasks: &[Task], front: isize) {
    each(|d| {
        d.known = tasks.to_vec();
        if !d.settings.dock {
            return;
        }
        // Pictures that are up belong to a program, not to its number in the row.
        let shown = d.peeked.and_then(|t| d.tasks.get(t)).map(|t| t.key.clone());
        if d.sort_out() {
            d.peeked = shown.and_then(|key| d.tasks.iter().position(|t| t.key == key)).or(d.peeked.map(|_| usize::MAX));
            d.called.retain(|c| tasks.iter().any(|t| t.windows.contains(&c.0)));
            d.fill();
        }
        if d.front != front {
            d.front = front;
            d.called.retain(|c| c.0 != front);
            d.look_for_big();
            d.redraw();
        }
    });
}

/// The settings have changed.
pub fn read() {
    each(|d| d.read());
}

/// Whether the first dock stands for Windows' taskbar, with its keys: the settings say so. Asked for by the thread of the keys.
static ANSWERS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn answers() -> bool {
    ANSWERS.load(std::sync::atomic::Ordering::Relaxed)
}

/// The app with this number, counted from 0 as they stand there: started, brought to the front, or made small. Of
/// several windows the next one comes, as pictures could not be chosen with the keys. `new`: one more window of it.
pub fn nth(n: usize, new: bool) {
    first(|d| {
        let Some((at, what)) = d.items.iter().enumerate().filter(|(_, i)| matches!(i.what, What::Task(_))).nth(n).map(|i| (i.0, i.1.what)) else { return };
        let several = match what {
            What::Task(t) => d.tasks.get(t).filter(|t| t.windows.len() > 1 && crate::items::command(&t.path).is_none()).cloned(),
            _ => None,
        };
        match several {
            Some(task) if !new => {
                let now = crate::tasks::in_use();
                if task.windows.contains(&now) { crate::tasks::through(&task) } else { crate::tasks::forward(&task, d.icon_at(at)) }
            }
            _ => d.act(at, if new { crate::acts::Act::New } else { crate::acts::Act::Switch }),
        }
    });
}

/// The menu of the Start button, over the dock.
pub fn start_menu() {
    first(|d| {
        let sign = d.items.iter().position(|i| i.what == What::Sign);
        let zone = d.zones.iter().find(|z| Some(z.1) == sign).or(d.zones.first()).map(|z| z.0);
        if let Some(zone) = zone {
            let r = d.on_screen(rect(zone.l, d.deep() - under() - d.shelf(), zone.r, d.deep())).map(|v| v as i32);
            crate::menu::at((r[0] + r[2]) / 2, (r[1] + r[3]) / 2);
        }
        d.menu_for = sign;
        d.show_menu(start_lines());
    });
}

/// What Windows has behind its own Start button.
const START: [(&str, u16, &str, &str); 12] = [
    ("Installed apps", 0xE71D, "ms-settings:appsfeatures", ""),
    ("Device Manager", 0xE772, "devmgmt.msc", ""),
    ("Disk Management", 0xEDA2, "diskmgmt.msc", ""),
    ("Terminal", 0xE756, "wt.exe", ""),
    ("Terminal (administrator)", 0xE7EF, "wt.exe", "admin"),
    ("Task Manager", 0xE9D9, "taskmgr.exe", ""),
    ("Windows settings", 0xE713, "ms-settings:", ""),
    ("Run", 0xE756, "explorer.exe", "shell:::{2559a1f3-21d7-11d4-bdaf-00c04f60b9f0}"),
    ("Sleep", 0xE708, "", "1"),
    ("Sign out", 0xF3B1, "", "4"),
    ("Restart", 0xE777, "", "2"),
    ("Shut down", 0xE7E8, "", "3"),
];
fn start_lines() -> Vec<crate::menu::Line> {
    use crate::menu::{line, rule};
    let mut lines: Vec<_> = START.iter().enumerate().map(|(n, s)| line(60 + n, s.1, s.0)).collect();
    lines.insert(8, rule());
    lines.insert(6, rule());
    lines.insert(3, rule());
    lines
}
fn start_does(n: usize) {
    match START[n] {
        // Each asks first.
        (_, _, "", which) => crate::find::ask(which.parse().unwrap_or(3)),
        (_, _, "wt.exe", with) => {
            // Without Windows' terminal its older one.
            let there = exists(&format!("{}\\Microsoft\\WindowsApps\\wt.exe", std::env::var("LOCALAPPDATA").unwrap_or_default()));
            _ = crate::items::launch(if there { "wt.exe" } else { "powershell.exe" }, "", with == "admin");
        }
        (_, _, file, with) => _ = open(file, with),
    }
}

/// Windows' desktop began anew and knows nothing of the strips it gave the docks.
pub fn again() {
    each(|d| {
        d.give_room();
        d.read();
    });
}

/// A style is being made in the settings: the dock wears it while the knob is still in the hand.
pub fn dress() {
    each(|d| {
        if !d.settings.dock || d.haul.is_some() {
            return;
        }
        let dark = d.look.dark;
        d.theme = d.settings.theme_of(crate::settings::DOCK);
        d.look = Look::read(&d.theme);
        _ = d.canvas.set_fonts(&d.theme);
        if dark != d.look.dark {
            d.icons.clear();
        }
        d.refit();
    });
}

pub fn refit() {
    each(|d| d.refit());
}

/// How far to move and how bright to draw, for an OLED screen.
pub fn care(care: ((f32, f32), f32)) {
    each(|d| {
        d.care = care;
        d.redraw();
    });
}

/// A film or a game fills the screen (it goes above the dock), or the taskbar of Windows is out (the dock makes room).
pub fn give_way(below: bool, aside: bool) {
    each(|d| {
        d.told = below;
        let below = if d.elsewhere() { d.below } else { below };
        if (d.below, d.aside) != (below, aside) {
            (d.below, d.aside) = (below, aside);
            d.read();
        }
    });
}

/// Where files over the dock would go.
enum Falls {
    /// Into a folder, or the bin.
    Into(String),
    /// They are opened with this program.
    With(Task),
    /// Onto the dock, as signs of their own.
    Beside,
    Nowhere,
}

impl Dock {
    /// On a sign they are for what it stands for; between two, and on a separator, they are pinned. The signs touch
    /// each other for the mouse, so the outer parts of an app's place count as what lies between two.
    fn falls(&self, at: POINT) -> Falls {
        let (x, n) = self.at(LPARAM((at.x as isize & 0xFFFF) | (at.y as isize) << 16));
        let Some(item) = n.and_then(|n| self.items.get(n)) else { return Falls::Beside };
        match item.what {
            What::Folder(_) | What::Downloads => Falls::Into(item.icon.clone()),
            What::Bin => Falls::Into(crate::stack::BIN.into()),
            What::Task(t) => {
                let edge = self.zones.iter().find(|z| Some(z.1) == n).is_some_and(|z| (x - z.0.l).min(z.0.r - x) < (self.gap() / 2.).max(4.));
                match self.tasks.get(t) {
                    _ if edge => Falls::Beside,
                    Some(task) if tasks::opens_files(task) => Falls::With(task.clone()),
                    // A file pinned here opens nothing: another one goes beside it.
                    Some(task) if task.windows.is_empty() && std::path::Path::new(&task.path).is_file() && !task.path.to_lowercase().ends_with(".exe") => Falls::Beside,
                    _ => Falls::Nowhere,
                }
            }
            _ => Falls::Beside,
        }
    }
}

/// Something bigger opens over the screen (switching windows, the menu): the small pictures above the dock go.
/// What is let go on the dock stays on it: a folder as a stack, anything else as a sign to open it. On a folder of
/// the dock or on the bin, it goes in there.
fn dropped(paths: Vec<String>, at: POINT) {
    match with(|d| d.falls(at)) {
        Some(Falls::Into(folder)) => return crate::stack::take_in(&folder, &paths),
        Some(Falls::With(task)) => return tasks::open_with(&task, paths),
        Some(Falls::Nowhere) | None => return,
        Some(Falls::Beside) => {}
    }
    with(|d| {
        for path in paths {
            if std::path::Path::new(&path).is_dir() {
                add_folder(d.n, &path);
            } else {
                let name = leaf(&path);
                let name = name.rsplit_once('.').map_or(name, |(n, _)| n).to_string();
                if d.n > 0 {
                    if !docks::holds(d.n, &path) {
                        docks::turn(d.n, &path, &name);
                    }
                    d.sort_out();
                    continue;
                }
                _ = tasks::place(&Task { key: path.to_lowercase(), name, path: path.clone(), pin: path.clone(), windows: Vec::new() }, usize::MAX);
            }
        }
        d.fill();
    });
}

/// The file of a program as the tiling knows it, in small letters.
fn file_of(task: &Task) -> Option<String> {
    let path = task.windows.first().map_or_else(|| task.path.clone(), |w| tasks::program_of(HWND(*w as *mut _))).to_lowercase();
    path.ends_with(".exe").then(|| crate::base::leaf(&path).to_string())
}

/// Files hang over the dock. The sign under them lights up; resting on a folder or the bin opens its panel, so that
/// they can be let go inside it, and resting on a program brings its window forward, like the taskbar of Windows.
fn hung(at: POINT, _: bool) -> crate::drops::Onto {
    use crate::drops::Onto;
    with(|d| {
        let (x, n) = d.at(LPARAM((at.x as isize & 0xFFFF) | (at.y as isize) << 16));
        if d.hot != n || d.mouse.is_none() {
            if d.opened.is_some() && d.opened != n {
                d.opened = None;
            }
            d.hot = n;
            (d.mouse, d.lens) = (Some(x), Some(x));
            d.over = n.map(|n| (n, ticks(), false));
            crate::beat::on(d.hwnd, 1);
            d.redraw();
        }
        (d.mouse, d.lens) = (Some(x), Some(x));
        let pinned = || Onto::Said(crate::words::said("Pin to the dock").into(), String::new());
        let falls = d.falls(at);
        let Some(item) = n.and_then(|n| d.items.get(n)) else { return pinned() };
        let rested = d.over.is_some_and(|o| !o.2 && ticks() - o.1 > 450);
        let (folder, name) = (item.icon.clone(), item.name.clone());
        match item.what {
            What::Folder(_) | What::Downloads | What::Bin => {
                if rested && let Some(n) = n {
                    d.over = d.over.map(|o| (o.0, o.1, true));
                    if !crate::stack::shows(&folder) {
                        crate::stack::quietly();
                        d.press(n, false);
                    }
                }
                Onto::Folder(folder)
            }
            What::Task(t) => {
                if rested {
                    d.over = d.over.map(|o| (o.0, o.1, true));
                    if let Some(window) = d.tasks.get(t).and_then(|t| t.windows.first()) {
                        tasks::show(*window);
                    }
                }
                match falls {
                    Falls::With(_) => Onto::Said(crate::words::said("Open with {}").replace("{}", "%1"), name),
                    Falls::Beside => pinned(),
                    _ => Onto::Nothing,
                }
            }
            _ => pinned(),
        }
    })
    .unwrap_or(Onto::Nothing)
}

fn hung_away() {
    with(|d| {
        d.over = None;
        d.hot = None;
        (d.mouse, d.lens) = (None, None);
        crate::beat::on(d.hwnd, 1);
        d.redraw();
    });
}

pub fn calm() {
    each(|d| {
        if d.peeked.take().is_some()
            && let Some(peek) = crate::bar::peek_window()
        {
            crate::peek::hide(peek);
        }
        d.hot = None;
        d.redraw();
    });
}

/// Before the program ends: the room at the bottom is given back.
pub fn leave() {
    each(|d| d.give_room());
}
