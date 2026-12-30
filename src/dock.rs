//! The dock: the programs in a shelf at the bottom of the screen, as on a Mac, while the bar keeps the top. The signs
//! grow under the mouse and settle again, a program that is started hops until its window is there, a dot marks what
//! is open. Beside the programs: the program's own sign for the menu, the Downloads folder and the Recycle Bin.
//!
//! The bar hands over the list of programs (`set`), so both always agree, and with the dock on the bar shows none.
use crate::base::*;
use crate::kit::Shape;
use crate::look::*;
use crate::settings::{Settings, Way};
use crate::tasks::{self, Task};
use std::cell::RefCell;
use std::collections::HashMap;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

pub const CLASS: PCWSTR = w!("DocktDock");
const WM_ICON: u32 = WM_APP + 70;
/// Writes what the dock shows into `dock.txt`, for the tests.
pub const WM_STATE: u32 = WM_APP + 71;
const WM_APPBAR: u32 = WM_APP + 72;
const WM_MENU: u32 = WM_APP + 73;
const WM_MOUSELEAVE: u32 = 0x02A3;

/// Room around the shelf that belongs to it, in points.
const SPARE: f32 = 4.;
/// The air over the shelf that belongs to the room it keeps.
pub const OVER: f32 = 4.;

const NAME: f32 = 40.;

#[derive(Clone, Copy, PartialEq, Debug)]
enum What {
    Sign,
    Task(usize),
    Line,
    Downloads,
    /// A folder of one's own, standing beside Downloads and opening as a stack like it.
    Folder(usize),
    Bin,
}

struct Item {
    what: What,
    name: String,
    /// What gives the picture. Empty: drawn by hand.
    icon: String,
    /// How big it is right now, and when it began to hop (in `ticks`, 0: it does not).
    size: f32,
    hop: u64,
}

impl Dock {
    /// What an item is called in the order kept in `order.txt`.
    fn token(&self, item: &Item) -> String {
        match item.what {
            What::Sign => "sign".into(),
            What::Line => "line".into(),
            What::Downloads => "downloads".into(),
            What::Bin => "bin".into(),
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
        let wide = (self.at.right - self.at.left) as f32 / self.canvas.scale();
        let total: f32 = self.items.iter().map(|i| self.width(i, i.size)).sum::<f32>() + self.gap() * (self.items.len() as f32 - 1.);
        let own = x - self.items[n].size / 2. - (wide - total) / 2.;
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
        if let Some((held, _)) = &self.held
            && let Some(t) = self.tasks.iter_mut().find(|t| t.key == *held)
            && t.pin.is_empty()
        {
            tasks::place(t, usize::MAX);
            t.pin = t.path.clone();
        }
        _ = std::fs::write(order_file(), self.order.iter().map(|o| format!("{o}\r\n")).collect::<String>());
        tasks::arrange(&self.order);
    }
}

fn order_file() -> String {
    join(&crate::settings::folder(), "order.txt")
}

struct Dock {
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
    tasks: Vec<Task>,
    front: isize,
    items: Vec<Item>,
    pictures: HashMap<String, Picture>,
    icons: HashMap<String, ID2D1Bitmap>,
    zones: Vec<(Rect, usize)>,
    /// The sign that is held down (by its `token`), where that began, and whether it has been pulled away from there.
    held: Option<(String, f32)>,
    pulled: bool,
    /// The order of everything on the shelf as it was pulled by hand, by `token`. Empty: never changed. And whether
    /// the sign in the hand has changed it.
    order: Vec<String>,
    moved: bool,
    /// How far each sign still stands from its place, by what it shows: after a change of order the signs glide
    /// to their new places and do not jump.
    shift: HashMap<String, f32>,
    /// Files hang over this sign since then, and whether resting there has already done its work.
    over: Option<(usize, u64, bool)>,
    /// The sign the menu was opened on.
    menu_for: Option<usize>,
    /// Where the mouse is over the dock, from the left of the window.
    mouse: Option<f32>,
    hot: Option<usize>,
    /// The sign whose panel was just opened by a press: its name is not shown again until the mouse has left it.
    opened: Option<usize>,
    /// How far the shelf is out of the edge of the screen: 0 sunk, 1 there. And where it is going.
    shown: f32,
    out: bool,
    left: u64,
    registered: bool,
    /// Where the room it keeps from the other windows begins, from the top of the screen. 0: it keeps none.
    room_top: i32,
    /// The whole window takes the mouse, not only the shelf: while signs are grown.
    open: (bool, usize, bool, i32),
    /// A film or a game fills the screen, or the taskbar of Windows is out for its icons.
    below: bool,
    aside: bool,
    /// Where the window is on the screen, in pixels.
    at: RECT,
}

thread_local! {
    static THE: RefCell<Option<Dock>> = const { RefCell::new(None) };
}

fn folders_file() -> String {
    join(&crate::settings::folder(), "folders.txt")
}

/// The folders of one's own on the dock, one line each in `folders.txt`.
fn folders() -> Vec<String> {
    std::fs::read_to_string(folders_file()).map(|t| t.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect()).unwrap_or_default()
}

fn keep_folders(all: &[String]) {
    _ = std::fs::write(folders_file(), all.iter().map(|f| format!("{f}\r\n")).collect::<String>());
}

fn add_folder(folder: &str) {
    let mut all = folders();
    if !all.iter().any(|f| f.eq_ignore_ascii_case(folder)) && all.len() < 8 {
        all.push(folder.to_string());
        keep_folders(&all);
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
    THE.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(f)))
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
        let high = (self.tall() * self.canvas.scale()).round() as i32;
        if high != self.at.bottom - self.at.top {
            self.at.top = self.at.bottom - high;
            unsafe { _ = SetWindowPos(self.hwnd, None, self.at.left, self.at.top, self.at.right - self.at.left, high, SWP_NOACTIVATE | SWP_NOZORDER) };
            self.canvas.resize();
        }
        self.open.1 = usize::MAX;
        self.reach();
        self.redraw();
        self.animate();
    }

    fn base(&self) -> f32 {
        crate::fit::px(crate::fit::SIZE)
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
        under() + self.shelf() + self.base() * (self.grows() - 1.) + NAME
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
            let scale = self.canvas.scale();
            if tasks::desktop_over((self.at.left + self.at.right) / 2, self.at.bottom - ((under() + self.shelf() / 2.) * scale) as i32) {
                unsafe { _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
            }
        }
        if self.room_top == 0 || self.aside || !self.registered {
            return;
        }
        unsafe {
            let mut area = RECT::default();
            _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut area as *mut _ as *mut _), Default::default());
            if area.bottom > self.room_top + 2 {
                let mut data = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: self.hwnd, ..Default::default() };
                SHAppBarMessage(ABM_REMOVE, &mut data);
                self.registered = false;
                self.read();
            }
        }
    }

    /// Reads the settings and takes its place at the bottom of the screen, or goes.
    fn read(&mut self) {
        let (pack, dark, grown) = (self.settings.pack.clone(), self.look.dark, self.base() * self.grows());
        self.settings = Settings::load();
        // The person's own picture for the first sign is read anew: it may be another one now.
        self.pictures.remove(&sign_file());
        self.icons.remove(&sign_file());
        if self.settings.dock_sign == "image"
            && let Some(picture) = std::fs::read(sign_file()).ok().and_then(|bytes| crate::media::decode(&bytes, 256))
        {
            self.pictures.insert(sign_file(), picture);
        }
        self.theme = self.settings.theme();
        self.look = Look::read(&self.theme);
        _ = self.canvas.set_fonts(&self.theme);
        unsafe {
            let mut data = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: self.hwnd, uCallbackMessage: WM_APPBAR, ..Default::default() };
            let keeps_room = self.settings.dock && !self.settings.dock_hide;
            if !keeps_room && self.registered {
                SHAppBarMessage(ABM_REMOVE, &mut data);
                self.registered = false;
            }
            if !self.settings.dock {
                _ = ShowWindow(self.hwnd, SW_HIDE);
                return;
            }
            let scale = self.canvas.scale();
            let (wide, tall) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
            let high = (self.tall() * scale).round() as i32;
            let mut bottom = tall;
            self.room_top = 0;
            SetTimer(Some(self.hwnd), 7, 1000, None);
            if keeps_room {
                // The windows of other programs end above the shelf.
                if !self.registered {
                    SHAppBarMessage(ABM_NEW, &mut data);
                    self.registered = true;
                }
                let room = ((under() + self.shelf() + OVER) * scale).round() as i32;
                data.uEdge = ABE_BOTTOM;
                data.rc = RECT { left: 0, top: tall - room, right: wide, bottom: tall };
                SHAppBarMessage(ABM_QUERYPOS, &mut data);
                data.rc.top = data.rc.bottom - room;
                SHAppBarMessage(ABM_SETPOS, &mut data);
                bottom = data.rc.bottom;
                self.room_top = data.rc.top;
            }
            self.at = RECT { left: 0, top: bottom - high, right: wide, bottom };
            self.out = !self.settings.dock_hide || self.mouse.is_some();
            _ = SetWindowPos(self.hwnd, Some(if self.below { HWND_BOTTOM } else { HWND_TOPMOST }), 0, bottom - high, wide, high, SWP_NOACTIVATE | if self.aside || self.below { SWP_HIDEWINDOW } else { SWP_SHOWWINDOW });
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
        self.items.iter_mut().for_each(|i| i.size = 0.);
        self.fill();
        self.animate();
    }

    /// The things on the shelf, for the programs there are now. What was there keeps its size, so nothing jumps.
    fn fill(&mut self) {
        let base = self.base();
        let old: HashMap<String, (f32, u64)> = self.items.drain(..).map(|i| (format!("{:?}{}", std::mem::discriminant(&i.what), i.icon), (i.size, i.hop))).collect();
        // The first sign opens the menu. People choose what it looks like, or do without it.
        let mut items = Vec::new();
        if self.settings.dock_sign != "none" {
            items.push(Item { what: What::Sign, name: "Menu".into(), icon: String::new(), size: base, hop: 0 });
        }
        // A file manager belongs with the folders and the bin, past the line: Kept, and File Explorer.
        let files = |path: &str| {
            let name = leaf(path).to_lowercase();
            name.starts_with("kept.exe") || name == "explorer.exe"
        };
        for (n, t) in self.tasks.iter().enumerate().filter(|(_, t)| !files(&t.path)) {
            items.push(Item { what: What::Task(n), name: t.name.clone(), icon: t.path.clone(), size: base, hop: 0 });
        }
        items.push(Item { what: What::Line, name: String::new(), icon: String::new(), size: base, hop: 0 });
        for (n, t) in self.tasks.iter().enumerate().filter(|(_, t)| files(&t.path)) {
            items.push(Item { what: What::Task(n), name: t.name.clone(), icon: t.path.clone(), size: base, hop: 0 });
        }
        items.push(Item { what: What::Downloads, name: "Downloads".into(), icon: known_folder(&FOLDERID_Downloads), size: base, hop: 0 });
        for (n, folder) in folders().into_iter().enumerate() {
            items.push(Item { what: What::Folder(n), name: leaf(&folder).to_string(), icon: folder, size: base, hop: 0 });
        }
        items.push(Item { what: What::Bin, name: "Recycle Bin".into(), icon: "shell:RecycleBinFolder".into(), size: base, hop: 0 });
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
                i.hop = 0;
            }
        }
        self.items = items;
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
        let wide = self.at.right as f32 / self.canvas.scale();
        let total: f32 = self.items.iter().map(|i| self.width(i, base)).sum::<f32>() + self.gap() * (self.items.len() as f32 - 1.);
        let mut x = (wide - total) / 2.;
        let reach = base * 2.6;
        self.items
            .iter()
            .map(|i| {
                let w = self.width(i, base);
                let middle = x + w / 2.;
                x += w + self.gap();
                match self.mouse {
                    Some(mouse) if i.what != What::Line && (mouse - middle).abs() < reach => {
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
            (i.icon.clone(), at)
        }).collect()
    }

    /// Changes the order with `change`; every sign that got another place glides there from where it stood.
    fn glide(&mut self, change: impl FnOnce(&mut Dock)) {
        let before = self.places();
        let wide: f32 = before.last().map_or(0., |l| l.1);
        change(self);
        let after = self.places();
        let now: f32 = after.last().map_or(0., |l| l.1);
        for (key, at) in &after {
            if key.is_empty() {
                continue;
            }
            if let Some((_, was)) = before.iter().find(|b| &b.0 == key) {
                // The row stands in the middle: a row that grew moved each sign by half of that too.
                let by = (was - wide / 2.) - (at - now / 2.);
                if by.abs() > 0.5 {
                    *self.shift.entry(key.clone()).or_insert(0.) += by;
                }
            }
        }
    }

    fn step(&mut self) -> bool {
        let mut moving = false;
        let now = ticks();
        // After a rest the first step is as long as one picture; a late one makes up for it, within reason.
        let passed = match now - self.stepped { 0 => 1., p if p > 200 => 16., p => (p as f32).min(50.) } / 16.67;
        self.stepped = now;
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
            if i.hop > 0 && ticks() - i.hop > 12_000 {
                i.hop = 0;
            }
        }
        // Hidden until the mouse comes: it sinks a moment after the mouse has left.
        if self.settings.dock_hide && self.mouse.is_none() && self.out && ticks() - self.left > 700 {
            self.out = false;
        }
        let goal = if self.out { 1. } else { 0. };
        if (self.shown - goal).abs() > 0.004 {
            self.shown += (goal - self.shown) * part(0.2);
            moving = true;
        } else {
            self.shown = goal;
        }
        moving |= self.settings.dock_hide && self.out && self.mouse.is_none();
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
            let (wide, high) = (self.at.right - self.at.left, self.at.bottom - self.at.top);
            let part = if grown {
                CreateRectRgn(0, 0, wide, high)
            } else if self.shown < 0.5 {
                CreateRectRgn(wide / 4, high - (3. * scale) as i32, wide * 3 / 4, high)
            } else {
                // A few points more than the shelf on every side: it lies between two pixels, and is shifted by one now and
                // then to spare the screen. Cut exactly, its rim was missing at the right end.
                let half = (total / 2. + SPARE) * scale;
                let (l, r) = (wide as f32 / 2. - half, wide as f32 / 2. + half);
                CreateRectRgn(l.floor() as i32, high - ((under() + self.shelf() + SPARE) * scale).ceil() as i32, r.ceil() as i32, high)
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
        self.canvas.nudge(self.care.0.0, self.care.0.1);
        if !self.canvas.begin(rgb(0, 0.)) {
            return;
        }
        self.canvas.veil(self.care.1);
        if self.canvas.lost.replace(false) {
            self.icons.clear();
        }
        let scale = self.canvas.scale();
        let (wide, high) = ((self.at.right - self.at.left) as f32 / scale, (self.at.bottom - self.at.top) as f32 / scale);
        self.canvas.mirror(crate::words::arabic(), wide);
        let (look, base) = (self.look, self.base());
        let kashkool = self.theme.square();
        let sunk = (1. - self.shown) * (under() + self.shelf() + 6.);
        let total: f32 = self.items.iter().map(|i| self.width(i, i.size)).sum::<f32>() + self.gap() * (self.items.len() as f32 - 1.);
        let floor = high - under() + sunk;
        let shelf = rect((wide - total) / 2. - self.ends(), floor - self.shelf(), (wide + total) / 2. + self.ends(), floor);

        // ---- the shelf, in the way of the look
        let way = self.settings.way();
        // A full capsule where the style is round, as the bar's islands are; `Look::corner` makes the style's own of it.
        let round = match self.theme.shape() {
            _ if self.theme.square() => 0.,
            // The person's own, whatever the style makes of its corners.
            _ if crate::fit::get(crate::fit::ROUND) >= 0 => self.shelf() / 2. * crate::fit::px(crate::fit::ROUND) / 100. * crate::rules::PANEL / look.panel_radius.max(0.1),
            Shape::Windows | Shape::Aero | Shape::Mac => crate::rules::PANEL * 1.6,
            _ => self.shelf() / 2.,
        };
        // A square shelf keeps a little off the rim of its window, so that all four of its lines are whole, also
        // when the picture is shifted a pixel to spare the screen.
        let shelf = if round == 0. { rect(shelf.l + 2., shelf.t + 2., shelf.r - 2., shelf.b) } else { shelf };
        // Its glass is made for the shelf at rest and drawn out as the icons grow: not made anew for every step.
        let still: f32 = self.items.iter().map(|i| self.width(i, base)).sum::<f32>() + self.gap() * (self.items.len() as f32 - 1.);
        let rest = rect((wide - still) / 2. - self.ends(), high - under() - self.shelf(), (wide + still) / 2. + self.ends(), high - under());
        self.canvas.drawn_out(shelf, round, rest, &look);
        // ---- what stands on it
        let mut zones = Vec::new();
        let mut x = (wide - total) / 2.;
        let mut name: Option<(String, f32, f32)> = None;
        for n in 0..self.items.len() {
            let (what, size, icon, hop) = (self.items[n].what, self.items[n].size, self.items[n].icon.clone(), self.items[n].hop);
            let w = self.width(&self.items[n], size);
            if what == What::Line && crate::fit::get(crate::fit::LINES) == 0 {
                x += w + self.gap();
                continue;
            }
            if what == What::Line {
                self.canvas.fill(rect(x + 4., shelf.t + 12., x + 5., shelf.b - 12.), look.line, 0.);
                x += w + self.gap();
                continue;
            }
            // A program that is starting hops, each hop a little lower than the one before would be on a hard floor.
            let up = if hop > 0 { ((ticks() - hop) as f32 / 620. * std::f32::consts::PI).sin().abs() * base * 0.42 } else { 0. };
            // On its way to a new place it stands a little off; held and pulled, it follows the mouse, lifted.
            let lifted = self.pulled && self.held.as_ref().is_some_and(|h| h.0 == self.token(&self.items[n]));
            let dx = match self.mouse {
                Some(m) if lifted => m - size / 2. - x,
                _ => self.shift.get(&icon).copied().unwrap_or(0.),
            };
            let up = up + if lifted { 7. } else { 0. };
            let spot = rect(x + dx, floor - around() - size - up, x + dx + size, floor - around() - up);
            zones.push((rect(x - self.gap() / 2., shelf.t - (size - base), x + size + self.gap() / 2., high), n));
            match what {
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
                    Some(bitmap) => self.canvas.image(&bitmap, spot.inset(size * 0.04, size * 0.04), 1.),
                    None => self.canvas.fill(spot.inset(size * 0.12, size * 0.12), look.line, size * 0.2),
                },
            }
            if let What::Task(t) = what
                && let Some(task) = self.tasks.get(t)
                && !task.windows.is_empty()
                && crate::fit::get(crate::fit::DOT) < 2
            {
                let in_front = task.windows.contains(&self.front);
                let half = if way == Way::Tiling || crate::fit::get(crate::fit::DOT) == 1 { if in_front { size * 0.4 } else { size * 0.2 } } else if in_front { 6. } else { 2. };
                let (cx, y) = ((spot.l + spot.r) / 2., floor - (around() / 2. + 1.75).min(6.));
                self.canvas.fill(rect(cx - half, y, cx + half, y + 3.5), if in_front { look.accent } else { look.dim }, if kashkool { 0. } else { 1.75 });
            }
            if self.hot == Some(n) && self.mouse.is_some() && self.opened != Some(n) {
                name = Some((self.items[n].name.clone(), (spot.l + spot.r) / 2., spot.t));
            }
            x += w + self.gap();
        }

        // ---- the name of what is under the mouse, above it
        if let Some((name, middle, top)) = name.filter(|n| !n.0.is_empty()) {
            let w = self.canvas.measure(&name, Font::Small) + 22.;
            let middle = middle.clamp(w / 2. + 4., wide - w / 2. - 4.);
            let plate = rect(middle - w / 2., (top - 34.).max(2.), middle + w / 2., (top - 34.).max(2.) + 26.);
            self.canvas.fill(plate, if kashkool { look.base } else { alpha(crate::look::ground(&look), 0.97) }, if kashkool { 0. } else { 13. });
            self.canvas.stroke(plate, if kashkool { look.text } else { look.line }, if kashkool { 0. } else { 13. }, 1.);
            self.canvas.text_in(&name, plate, Font::Small, look.text, Align::Center, false);
        }
        self.zones = zones;
        self.tell_icons();
        self.canvas.end();
    }

    fn at(&self, l: LPARAM) -> (f32, Option<usize>) {
        let scale = self.canvas.scale();
        let p = dot(self.canvas.flip_x((l.0 & 0xFFFF) as i16 as f32 / scale), (l.0 >> 16 & 0xFFFF) as i16 as f32 / scale);
        (p.x, self.zones.iter().find(|z| z.0.has(p)).map(|z| z.1))
    }

    /// Where a sign stands on the screen when the mouse is not on the dock, in pixels.
    fn icon_at(&self, n: usize) -> Option<[f32; 4]> {
        let zone = self.canvas.flip(self.zones.iter().find(|z| z.1 == n)?.0);
        let (s, size) = (self.canvas.scale(), self.base());
        let (middle, foot) = ((zone.l + zone.r) / 2., self.at.bottom as f32 - (under() + 8.) * s);
        let x = self.at.left as f32 + middle * s;
        Some([x - size * s / 2., foot - size * s, x + size * s / 2., foot])
    }

    /// Tells the others where each window's program stands.
    fn tell_icons(&self) {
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
            What::Task(t) => {
                let Some(task) = self.tasks.get(t).cloned() else { return };
                if task.windows.is_empty() || new {
                    self.items[n].hop = ticks();
                    crate::tasks::start(&task.path);
                } else if tasks::press(&task, self.icon_at(n)) {
                    self.pictures_of(n, t);
                }
            }
            What::Downloads | What::Folder(_) | What::Bin => {
                // The folder opens as a stack of its newest things, standing on its sign. So does the Recycle Bin.
                let (folder, name) = (item.icon.clone(), item.name.clone());
                let s = self.canvas.scale();
                let middle = self.zones.iter().find(|z| z.1 == n).map_or(0., |z| { let z = self.canvas.flip(z.0); (z.l + z.r) / 2. });
                let from = (self.at.left + (middle * s) as i32, self.at.bottom - ((under() + self.shelf()) * s) as i32);
                // Its name goes first: the panel takes a picture of what is behind it, and the name would be in it.
                self.opened = Some(n);
                self.paint();
                unsafe { _ = windows::Win32::Graphics::Dwm::DwmFlush() };
                crate::stack::toggle(crate::stack::About { folder, name: crate::words::said(&name).into_owned(), from });
            }
            What::Line => {}
        }
        self.animate();
    }

    /// The small live pictures of a program's windows, above its sign: they come when the mouse rests on it and go
    /// when it has left both the sign and the pictures. False: there is nothing to watch any more.
    fn peek(&mut self) -> bool {
        let Some(peek) = crate::bar::peek_window() else { return true };
        let task = self.hot.and_then(|n| match self.items.get(n).map(|i| i.what) {
            Some(What::Task(t)) if self.tasks.get(t).is_some_and(|t| !t.windows.is_empty()) => Some((n, t)),
            _ => None,
        });
        unsafe {
            let mut at = POINT::default();
            _ = GetCursorPos(&mut at);
            if let Some((n, t)) = task {
                if self.peeked != Some(t) && ticks() - self.rested >= 320 {
                    let Some(zone) = self.zones.iter().find(|z| z.1 == n).map(|z| self.canvas.flip(z.0)) else { return true };
                    let s = self.canvas.scale();
                    let top = self.at.bottom - ((under() + self.shelf() + 8.) * s) as i32;
                    let slot = [self.at.left + (zone.l * s) as i32, top, self.at.left + (zone.r * s) as i32, self.at.bottom];
                    crate::peek::show(peek, crate::peek::About { windows: self.tasks[t].windows.clone(), slot, top: false });
                    self.peeked = Some(t);
                }
                return true;
            }
            if self.peeked.is_some() {
                let mut over = RECT::default();
                _ = GetWindowRect(peek.hwnd(), &mut over);
                // The strip between the pictures and the dock counts too, so the way to them is safe.
                if at.x >= over.left && at.x < over.right && at.y >= over.top && at.y < self.at.bottom {
                    return true;
                }
                crate::peek::hide(peek);
                self.peeked = None;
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

    fn menu(&mut self, n: Option<usize>) {
        use crate::menu::{line, rule};
        let task = n.and_then(|n| match self.items.get(n).map(|i| i.what) {
            Some(What::Task(t)) => self.tasks.get(t).cloned(),
            _ => None,
        });
        let folder = matches!(n.and_then(|n| self.items.get(n)), Some(Item { what: What::Folder(_), .. }));
        let mut lines = Vec::new();
        if let Some(task) = &task {
            lines.push(line(1, 0xE8A7, "New window"));
            if !task.windows.is_empty() {
                lines.push(line(2, 0xE8BB, if task.windows.len() > 1 { "Close all windows" } else { "Close window" }));
            }
            lines.push(line(6, 0xE718, if tasks::kept(&task.key) { "Unpin from the dock" } else { "Pin to the dock" }));
            // A program with a drawn logo can show its own icon instead, and go back.
            if crate::logos::of(&task.path).is_some() {
                lines.push(line(9, 0xE8B9, if tasks::draws(&task.path) { "Use original icon" } else { "Use Dockt icon" }));
            }
            lines.push(rule());
        }
        if folder {
            lines.push(line(7, 0xE74D, "Remove from the dock"));
            lines.push(rule());
        }
        lines.push(line(8, 0xE8F4, "Add a folder"));
        let mut hide = line(4, 0xE70D, "Auto-hide");
        hide.on = self.settings.dock_hide;
        lines.push(hide);
        let mut zoom = line(5, 0xE8A3, "Magnify on hover");
        zoom.on = self.settings.dock_zoom;
        lines.push(zoom);
        lines.push(rule());
        lines.push(line(3, 0xE771, "Customize Dockt"));
        lines.push(line(crate::bar::RESTART, 0xE72C, "Restart Dockt"));
        lines.push(line(crate::bar::QUIT, 0xE7E8, "Quit Dockt"));
        self.menu_for = n;
        crate::menu::show(self.hwnd, WM_MENU, lines, true);
    }

    /// What was chosen in the menu, for the sign it was opened on.
    fn chosen(&mut self, chosen: i32) {
        let n = self.menu_for.take();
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
                1 => {
                    if let (Some(n), Some(task)) = (n, &task) {
                        self.items[n].hop = ticks();
                        crate::tasks::start(&task.path);
                    }
                }
                2 => task.iter().flat_map(|t| t.windows.iter()).for_each(|&w| tasks::close(w)),
                3 => crate::edit::open_at("Dock"),
                298 | 299 => crate::bar::ask(chosen as usize),
                7 => {
                    if let Some(folder) = &folder {
                        let mut all = folders();
                        all.retain(|f| f != folder);
                        keep_folders(&all);
                        self.fill();
                    }
                }
                8 => {
                    if let Some(folder) = pick_folder(self.hwnd) {
                        add_folder(&folder);
                        self.fill();
                    }
                }
                6 => {
                    if let Some(task) = &task {
                        if tasks::kept(&task.key) { tasks::let_go(&task.key) } else { _ = tasks::place(task, usize::MAX) }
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
        let covered = tasks::desktop_over((self.at.left + self.at.right) / 2, self.at.bottom - ((under() + self.shelf() / 2.) * self.canvas.scale()) as i32);
        out += &format!("covered {}\r\n", covered as u8);
        for (r, n) in &self.zones {
            let i = &self.items[*n];
            let (x, y) = (self.canvas.flip_x((r.l + r.r) / 2.), self.at.bottom as f32 / scale - under() - self.shelf() / 2.);
            if let What::Task(t) = i.what {
                self.tasks.get(t).iter().flat_map(|t| &t.windows).for_each(|w| out += &format!("window {w}\r\n"));
            }
            out += &format!("item {} {} {:?} {:.0} {}\r\n", (x * scale) as i32, (y * scale) as i32, i.what, i.size, i.name);
        }
        _ = std::fs::write(join(&crate::settings::folder(), "dock.txt"), out);
    }
}

unsafe extern "system" fn handle(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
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
            WM_LBUTTONDOWN => {
                with(|d| {
                    if let (x, Some(n)) = d.at(l)
                        && !matches!(d.items[n].what, What::Sign | What::Line)
                    {
                        (d.held, d.pulled, d.moved) = (Some((d.token(&d.items[n]), x)), false, false);
                        SetCapture(hwnd);
                    }
                });
            }
            WM_MOUSEMOVE => {
                with(|d| {
                    let (x, hot) = d.at(l);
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
                    (d.mouse, d.hot, d.out) = (Some(x), hot, true);
                    d.animate();
                });
            }
            WM_MOUSELEAVE => {
                with(|d| {
                    (d.mouse, d.hot, d.left) = (None, None, ticks());
                    d.animate();
                });
            }
            WM_LBUTTONUP | WM_MBUTTONUP => {
                with(|d| {
                    let pulled = d.pulled;
                    // Let go, the sign settles softly into its place from where the mouse left it.
                    if pulled && let (Some((held, _)), Some(m)) = (d.held.clone(), d.mouse) {
                        let scale = d.canvas.scale();
                        let wide = (d.at.right - d.at.left) as f32 / scale;
                        let places = d.places();
                        let total = places.last().map_or(0., |l| l.1) + d.items.last().map_or(0., |i| d.width(i, i.size));
                        if let Some(n) = d.items.iter().position(|i| d.token(i) == held) {
                            let at = (wide - total) / 2. + places[n].1;
                            d.shift.insert(d.items[n].icon.clone(), m - d.items[n].size / 2. - at);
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
                    if let (_, Some(n)) = d.at(l) {
                        d.press(n, message == WM_MBUTTONUP);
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
                    let n = d.at(l).1;
                    d.menu(n);
                });
            }
            WM_MENU => {
                with(|d| d.chosen(w.0 as i32));
            }
            WM_ICON => {
                let mut picture = take::<Picture>(l);
                with(|d| {
                    // A sign of one dark colour would be lost on a dark shelf: it is turned light, and the other way round.
                    tasks::adapt(&mut picture, d.look.dark);
                    // The chosen style, for every sign but the person's own picture.
                    if picture.key != sign_file() {
                        let a = d.look.accent;
                        crate::packs::style(&mut picture, &d.settings.pack, ((a.r * 255.) as u8, (a.g * 255.) as u8, (a.b * 255.) as u8), d.look.dark);
                    }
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
                with(|d| d.read());
            }
            _ => return DefWindowProcW(hwnd, message, w, l),
        }
        LRESULT(0)
    }
}

/// Makes the dock. On the thread that handles the messages.
pub fn start() {
    unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let class = WNDCLASSW { lpfnWndProc: Some(handle), hInstance: instance.into(), lpszClassName: CLASS, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() };
        RegisterClassW(&class);
        let style = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP | WS_EX_NOACTIVATE;
        let Ok(hwnd) = CreateWindowExW(style, CLASS, &h(crate::NAME), WS_POPUP, 0, 0, 100, 100, None, None, Some(instance.into()), None) else { return };
        let settings = Settings::load();
        let theme = settings.theme();
        let Ok(canvas) = Canvas::new(hwnd, &theme) else { return };
        let dock = Dock { opened: None, over: None, shift: HashMap::new(), menu_for: None, hwnd, peeked: None, rested: 0, stepped: 0, care: ((0., 0.), 1.), canvas, look: Look::read(&theme), theme, settings, tasks: Vec::new(), front: 0, items: Vec::new(), pictures: HashMap::new(), icons: HashMap::new(), zones: Vec::new(), held: None, pulled: false, moved: false, order: std::fs::read_to_string(order_file()).unwrap_or_default().lines().map(String::from).collect(), mouse: None, hot: None, shown: 0., out: true, left: 0, registered: false, room_top: 0, open: (false, 0, false, 0), below: false, aside: false, at: RECT::default() };
        THE.with(|s| *s.borrow_mut() = Some(dock));
        DragAcceptFiles(hwnd, true);
        crate::drops::listen(hwnd, crate::drops::Ways { over: hung, leave: hung_away, drop: dropped, into: |_| {} });
        with(|d| d.read());
    }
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
    with(|d| {
        if !d.settings.dock {
            return;
        }
        let same = d.tasks.len() == tasks.len() && d.tasks.iter().zip(tasks).all(|(a, b)| a.key == b.key && a.windows == b.windows);
        if !same {
            d.tasks = tasks.to_vec();
            d.fill();
        }
        if d.front != front {
            d.front = front;
            d.redraw();
        }
    });
}

/// The settings have changed.
pub fn read() {
    with(|d| d.read());
}

pub fn refit() {
    with(|d| d.refit());
}

/// How far to move and how bright to draw, for an OLED screen.
pub fn care(care: ((f32, f32), f32)) {
    with(|d| {
        d.care = care;
        d.redraw();
    });
}

/// A film or a game fills the screen (it goes above the dock), or the taskbar of Windows is out (the dock makes room).
pub fn give_way(below: bool, aside: bool) {
    with(|d| {
        if (d.below, d.aside) != (below, aside) {
            (d.below, d.aside) = (below, aside);
            d.read();
        }
    });
}

/// Something bigger opens over the screen (switching windows, the menu): the small pictures above the dock go.
/// What is let go on the dock stays on it: a folder as a stack, anything else as a sign to open it. On a folder of
/// the dock or on the bin, it goes in there.
fn dropped(paths: Vec<String>, at: POINT) {
    let onto = with(|d| {
        let (_, n) = d.at(LPARAM((at.x as isize & 0xFFFF) | (at.y as isize) << 16));
        match n.and_then(|n| d.items.get(n)) {
            Some(Item { what: What::Folder(_) | What::Downloads, icon, .. }) => Some(icon.clone()),
            Some(Item { what: What::Bin, .. }) => Some(crate::stack::BIN.to_string()),
            _ => None,
        }
    })
    .flatten();
    if let Some(folder) = onto {
        crate::stack::take_in(&folder, &paths);
        return;
    }
    with(|d| {
        for path in paths {
            if std::path::Path::new(&path).is_dir() {
                add_folder(&path);
            } else {
                let name = leaf(&path);
                let name = name.rsplit_once('.').map_or(name, |(n, _)| n).to_string();
                _ = tasks::place(&Task { key: path.to_lowercase(), name, path: path.clone(), pin: path.clone(), windows: Vec::new() }, usize::MAX);
            }
        }
        d.fill();
    });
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
            d.mouse = Some(x);
            d.over = n.map(|n| (n, ticks(), false));
            crate::beat::on(d.hwnd, 1);
            d.redraw();
        }
        d.mouse = Some(x);
        let Some(item) = n.and_then(|n| d.items.get(n)) else { return Onto::Own(4) };
        let rested = d.over.is_some_and(|o| !o.2 && ticks() - o.1 > 450);
        let folder = item.icon.clone();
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
                Onto::Nothing
            }
            _ => Onto::Own(4),
        }
    })
    .unwrap_or(Onto::Nothing)
}

fn hung_away() {
    with(|d| {
        d.over = None;
        d.hot = None;
        d.mouse = None;
        crate::beat::on(d.hwnd, 1);
        d.redraw();
    });
}

pub fn calm() {
    with(|d| {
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
    with(|d| {
        if d.registered {
            let mut data = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: d.hwnd, ..Default::default() };
            unsafe { SHAppBarMessage(ABM_REMOVE, &mut data) };
            d.registered = false;
        }
    });
}
