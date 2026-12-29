//! A folder on the dock, opened like a fan of cards: the newest things in it, each a press away, without opening a
//! window of the file manager first.
use crate::base::*;
use crate::look::*;
use crate::pour::Way;
use crate::settings::Settings;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

pub const CLASS: PCWSTR = w!("DocktStack");
const WM_OPEN: u32 = WM_APP + 110;
const WM_READY: u32 = WM_APP + 111;
/// Writes what it shows into `stack.txt`, for the tests.
pub const WM_STATE: u32 = WM_APP + 112;
/// What was chosen in the menu of a file: its number.
const WM_MENU: u32 = WM_APP + 113;

/// Something came into the folder or left it.
const WM_CHANGED: u32 = WM_APP + 114;

const COLUMNS: usize = 4;
/// The button "Newest first" in the head.
const NEWEST: usize = usize::MAX - 2;
/// How the others glide aside: swing in seconds, and calm enough not to swing over.
const ASIDE: (f32, f32) = (0.36, 0.9);
const CELL: f32 = 104.;
const PAD: f32 = 14.;
const HEAD: f32 = 44.;

/// Which folder, and the place on the dock it rises from: the middle and the upper edge, in pixels of the screen.
pub struct About {
    pub folder: String,
    pub name: String,
    pub from: (i32, i32),
}

/// One thing of the folder: name, path, picture, and whether it is a folder itself.
type Thing = (String, String, Picture, bool);

/// What a reading of the folder found: the things to show and, with the first answer, the names of all there are.
struct Ready {
    things: Vec<Thing>,
    all: Vec<String>,
}

/// Where a thing stands on its way to its place, and since when it has been there.
struct Spot {
    x: Way,
    y: Way,
    since: u64,
}

/// Files let go on the panel, until they have arrived: the place they were let go at, what was there before.
struct Landing {
    slot: usize,
    before: HashSet<String>,
    order: Vec<String>,
    until: u64,
}

struct Stack {
    hwnd: HWND,
    canvas: Canvas,
    look: Look,
    square: bool,
    folder: String,
    name: String,
    /// Name, path and picture of each thing, newest first.
    things: Vec<Thing>,
    /// The file the mouse went down on, and where: pulled a little from there, it is carried away.
    down: Option<(usize, i32, i32)>,
    bitmaps: Vec<Option<ID2D1Bitmap>>,
    /// Raised with each opening, so that the things of an older one are dropped.
    turn: usize,
    hot: Option<usize>,
    /// The thing the open menu is about.
    menu_for: Option<usize>,
    born: u64,
    gone: u64,
    rest: (i32, i32),
    /// The files of this panel that are being carried, and the folder they come from.
    carried: Vec<String>,
    source: String,
    /// The free place the others make for what is carried, the folder that would take it, and the place asked for
    /// since when: the others step aside only for a hand that stays a moment.
    gap: Option<usize>,
    into: Option<usize>,
    want: Option<(usize, u64)>,
    spots: HashMap<String, Spot>,
    /// Chosen with Ctrl or Shift, by path, and the last one of them.
    chosen: HashSet<String>,
    last: usize,
    /// The names of everything in the folder, and files on their way into it.
    all: Vec<String>,
    landing: Option<Landing>,
    /// The person has put this folder into an order of their own.
    ordered: bool,
    /// Open without having the keyboard, because the mouse holds something; and something was let go on it.
    lent: bool,
    landed: bool,
    /// Until when the button to empty the Recycle Bin asks whether one is sure.
    sure: u64,
}

thread_local! {
    static THE: RefCell<Option<Stack>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Stack) -> R) -> Option<R> {
    THE.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(f)))
}

pub const BIN: &str = "shell:RecycleBinFolder";

/// What lies in the Recycle Bin, newest first: when it was thrown away, where it was, and the file that holds it now.
/// Windows keeps two files for each thing: "$I..." says where it was and when, "$R..." is the thing itself.
fn thrown() -> Vec<(u64, String, String)> {
    let mut all = Vec::new();
    for drive in b'A'..=b'Z' {
        let bin = format!("{}:\\$Recycle.Bin", drive as char);
        // Only this person's own folder in it can be read; the others answer with nothing.
        for folder in std::fs::read_dir(&bin).into_iter().flatten().flatten() {
            for file in std::fs::read_dir(folder.path()).into_iter().flatten().flatten() {
                let name = file.file_name().to_string_lossy().into_owned();
                let Some(rest) = name.strip_prefix("$I") else { continue };
                let Ok(bytes) = std::fs::read(file.path()) else { continue };
                if bytes.len() < 28 {
                    continue;
                }
                let when = u64::from_le_bytes(bytes[16..24].try_into().unwrap_or_default());
                let letters = if bytes[0] == 2 { &bytes[28..] } else { &bytes[24..] };
                let was: Vec<u16> = letters.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
                let held = folder.path().join(format!("$R{rest}"));
                if held.exists() {
                    all.push((when, String::from_utf16_lossy(&was), held.to_string_lossy().into_owned()));
                }
            }
        }
    }
    all.sort_by(|a, b| b.0.cmp(&a.0));
    all
}

/// Puts a thing from the Recycle Bin back where it was. Never over something that is there now.
fn put_back(held: &str) -> bool {
    let Some((_, was, _)) = thrown().into_iter().find(|t| t.2 == held) else { return false };
    if was.is_empty() || std::path::Path::new(&was).exists() {
        return false;
    }
    if let Some(parent) = std::path::Path::new(&was).parent() {
        _ = std::fs::create_dir_all(parent);
    }
    if std::fs::rename(held, &was).is_err() {
        return false;
    }
    let leaf = held.rsplit('\\').next().unwrap_or_default();
    _ = std::fs::remove_file(format!("{}$I{}", &held[..held.len() - leaf.len()], &leaf[2..]));
    true
}

fn order_file() -> String {
    join(&crate::settings::folder(), "panel-order.txt")
}

/// The order the person gave this folder: when, and the names. One line for each folder, parts parted by tabs.
fn order_of(folder: &str) -> Option<(u64, Vec<String>)> {
    std::fs::read_to_string(order_file()).ok()?.lines().find_map(|l| {
        let mut parts = l.split('\t');
        (parts.next()?.eq_ignore_ascii_case(folder)).then_some(())?;
        Some((parts.next()?.parse().ok()?, parts.map(String::from).collect()))
    })
}

/// Keeps the order of this folder, or forgets it: then the newest come first again.
fn keep_order(folder: &str, names: Option<&[String]>) {
    let mut lines: Vec<String> = std::fs::read_to_string(order_file()).unwrap_or_default().lines().filter(|l| !l.split('\t').next().unwrap_or_default().eq_ignore_ascii_case(folder)).map(String::from).collect();
    if let Some(names) = names {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        lines.push(format!("{folder}\t{now}\t{}", names.join("\t")));
    }
    _ = std::fs::write(order_file(), lines.join("\r\n"));
}

/// Newest first; in a folder with an order of its own what is newer than that order, then the order, then the rest.
fn sort<T>(all: &mut [T], order: Option<&(u64, Vec<String>)>, name: impl Fn(&T) -> &str, time: impl Fn(&T) -> u64) {
    let places: HashMap<&str, usize> = order.iter().flat_map(|o| o.1.iter().enumerate()).map(|(i, n)| (n.as_str(), i)).collect();
    let since = order.map_or(0, |o| o.0);
    all.sort_by_key(|f| match places.get(name(f)) {
        Some(at) => (1, *at as u64),
        None if order.is_none() || time(f) > since => (0, u64::MAX - time(f)),
        None => (2, u64::MAX - time(f)),
    });
}

/// The newest things of a folder, told to the panel as they are known: first their names, at once, then again each
/// time one more picture is ready. A picture that is slow to make (the first page of a PDF) is made last, and never
/// keeps the list itself from showing.
fn newest(folder: &str, tell: impl Fn(Ready)) {
    let _com = Com::start();
    let mut names = Vec::new();
    let mut things: Vec<Thing> = if folder == BIN {
        thrown().into_iter().take(COLUMNS * 3).map(|(_, was, held)| (was.rsplit('\\').next().unwrap_or(&was).to_string(), held, Picture::default(), false)).collect()
    } else {
        let secs = |t: std::io::Result<std::time::SystemTime>| t.ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
        let mut all: Vec<_> = std::fs::read_dir(folder)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|f| {
                let about = f.metadata().ok()?;
                Some((secs(about.modified()), f.file_name().to_string_lossy().to_string(), f.path().to_string_lossy().to_string(), about.is_dir()))
            })
            .filter(|f| !f.1.starts_with('.') && f.1.to_lowercase() != "desktop.ini")
            .collect();
        sort(&mut all, order_of(folder).as_ref(), |f| &f.1, |f| f.0);
        names = all.iter().map(|f| f.1.clone()).collect();
        all.into_iter().take(COLUMNS * 3).map(|(_, name, path, dir)| (name, path, Picture::default(), dir)).collect()
    };
    tell(Ready { things: things.clone(), all: names });
    let slow = |path: &str| path.to_lowercase().ends_with(".pdf");
    let mut order: Vec<usize> = (0..things.len()).collect();
    order.sort_by_key(|i| slow(&things[*i].1));
    for i in order {
        things[i].2 = crate::tasks::small(&things[i].1, 96);
        tell(Ready { things: things.clone(), all: Vec::new() });
    }
}

/// Tells the panel when something comes into the folder or leaves it, as long as it shows this folder.
fn watch(window: Win, folder: String) {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let mine = COUNT.fetch_add(1, Ordering::Relaxed) + 1;
    WATCH.store(mine, Ordering::Relaxed);
    if folder == BIN {
        return;
    }
    std::thread::spawn(move || unsafe {
        use windows::Win32::Storage::FileSystem::*;
        use windows::Win32::System::Threading::WaitForSingleObject;
        let Ok(sign) = FindFirstChangeNotificationW(&h(&folder), false, FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME) else { return };
        while WATCH.load(Ordering::Relaxed) == mine {
            if WaitForSingleObject(sign, 500) == WAIT_OBJECT_0 {
                // Many files that come together are read once.
                std::thread::sleep(std::time::Duration::from_millis(120));
                if FindNextChangeNotification(sign).is_err() {
                    break;
                }
                _ = PostMessageW(Some(window.hwnd()), WM_CHANGED, WPARAM(0), LPARAM(0));
            }
        }
        _ = FindCloseChangeNotification(sign);
    });
}

/// Which watcher is the one of the open panel. 0: none.
static WATCH: AtomicUsize = AtomicUsize::new(0);

/// A mouse button is held.
fn held() -> bool {
    unsafe { [VK_LBUTTON, VK_RBUTTON].iter().any(|b| GetAsyncKeyState(b.0 as i32) as u16 & 0x8000 != 0) }
}

/// Brings the panel to the front and gives it the keyboard.
fn to_front(hwnd: HWND) {
    unsafe {
        if !SetForegroundWindow(hwnd).as_bool() || GetForegroundWindow() != hwnd {
            let front = GetWindowThreadProcessId(GetForegroundWindow(), None);
            let own = GetCurrentThreadId();
            _ = AttachThreadInput(own, front, true);
            _ = BringWindowToTop(hwnd);
            _ = SetForegroundWindow(hwnd);
            _ = AttachThreadInput(own, front, false);
        }
        _ = SetFocus(Some(hwnd));
    }
}

impl Stack {
    fn redraw(&self) {
        unsafe { _ = InvalidateRect(Some(self.hwnd), None, false) }
    }

    fn visible(&self) -> bool {
        unsafe { IsWindowVisible(self.hwnd).as_bool() }
    }

    fn risen(&self) -> f32 {
        if self.gone > 0 { crate::rules::left(ticks() - self.gone) } else { crate::rules::ease((ticks() - self.born) as f32 / (crate::rules::GROW * 1.25)) }
    }

    fn size(&self) -> (f32, f32) {
        let rows = self.things.len().div_ceil(COLUMNS).max(1);
        (2. * PAD + COLUMNS as f32 * CELL, HEAD + rows as f32 * CELL + PAD + if self.folder == BIN && !self.things.is_empty() { 18. } else { 0. })
    }

    fn place(&mut self, from: Option<(i32, i32)>) {
        unsafe {
            let scale = self.canvas.scale();
            let (w, h) = self.size();
            let (w, h) = ((w * scale) as i32, (h * scale) as i32);
            if let Some(from) = from {
                let wide = GetSystemMetrics(SM_CXSCREEN);
                self.rest = ((from.0 - w / 2).clamp(8, (wide - w - 8).max(8)), from.1 - h - (10. * scale) as i32);
                // It grows out of the folder's sign on the dock.
                self.canvas.grow_at(Some((from.0 - self.rest.0) as f32 / scale));
            } else {
                // More or fewer rows than before: it stays standing on the same line.
                let mut at = RECT::default();
                _ = GetWindowRect(self.hwnd, &mut at);
                self.rest.1 += (at.bottom - at.top) - h;
            }
            _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), self.rest.0, self.rest.1, w, h, SWP_NOACTIVATE);
            self.canvas.resize();
        }
    }

    fn show(&mut self, about: About) {
        let theme = Settings::load().theme();
        self.look = Look::read(&theme);
        self.square = theme.square();
        _ = self.canvas.set_fonts(&theme);
        self.turn += 1;
        (self.folder, self.name, self.hot) = (about.folder.clone(), about.name, None);
        self.things.clear();
        self.bitmaps.clear();
        self.spots.clear();
        self.chosen.clear();
        self.all.clear();
        (self.gap, self.into, self.want, self.landing, self.down) = (None, None, None, None, None);
        (self.lent, self.landed) = (false, false);
        self.ordered = order_of(&self.folder).is_some();
        let quiet = QUIET.swap(false, Ordering::Relaxed);
        watch(Win::of(self.hwnd), self.folder.clone());
        (self.born, self.gone) = (ticks(), 0);
        self.place(Some(about.from));
        let (window, turn) = (Win::of(self.hwnd), self.turn);
        std::thread::spawn(move || newest(&about.folder, |things| window.send(WM_READY, turn, things)));
        self.canvas.ready(self.look.sees());
        unsafe {
            _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            if quiet {
                // The mouse holds something of another window: taking the keyboard now would make that window drop it.
                self.lend();
            } else {
                to_front(self.hwnd);
            }
        }
        crate::beat::on(self.hwnd, 1);
    }

    /// Stays open without the keyboard as long as a mouse button is held.
    fn lend(&mut self) {
        self.lent = true;
        unsafe { SetTimer(Some(self.hwnd), 8, 40, None) };
    }

    /// The files of this panel are on their way, and this is the folder they come from.
    fn own(&self) -> bool {
        !self.carried.is_empty() && self.source == self.folder
    }

    /// Which thing stands on which place now: what is carried is not there, and the free place is left out.
    fn laid(&self) -> Vec<(usize, usize)> {
        let own = self.own();
        let free = if own { self.carried.len() } else { 1 };
        let mut slot = 0;
        let mut all = Vec::new();
        for (i, t) in self.things.iter().enumerate() {
            if own && self.carried.contains(&t.1) {
                continue;
            }
            if self.gap == Some(slot) {
                slot += free;
            }
            all.push((i, slot));
            slot += 1;
        }
        all
    }

    /// Everything glides on towards its place. True: something moves.
    fn glide(&mut self) -> bool {
        let now = ticks();
        if let Some((slot, since)) = self.want
            && self.gap != Some(slot)
            && (self.gap.is_none() || now - since >= 70)
        {
            self.gap = Some(slot);
        }
        let laid = self.laid();
        let mut moves = self.want.is_some_and(|w| self.gap != Some(w.0));
        let still = crate::rules::still();
        let mut spots = std::mem::take(&mut self.spots);
        spots.retain(|path, _| laid.iter().any(|(i, _)| self.things[*i].1 == *path));
        for (i, slot) in laid {
            let to = self.cell(slot);
            let path = &self.things[i].1;
            match spots.get_mut(path) {
                Some(s) if still => (s.x, s.y) = (Way::rest(to.l), Way::rest(to.t)),
                Some(s) => {
                    moves |= s.x.step(now, to.l, ASIDE);
                    moves |= s.y.step(now, to.t, ASIDE);
                    moves |= now - s.since < crate::rules::CONTENT as u64;
                }
                None => {
                    spots.insert(path.clone(), Spot { x: Way::rest(to.l), y: Way::rest(to.t), since: now });
                    moves = true;
                }
            }
        }
        self.spots = spots;
        moves
    }

    /// Files hang above the panel, here in its window.
    fn hung(&mut self, at: POINT, copy: bool) -> crate::drops::Onto {
        use crate::drops::Onto;
        if !self.visible() || self.gone > 0 {
            return Onto::Nothing;
        }
        self.hot = None;
        let scale = self.canvas.scale();
        let p = dot(self.canvas.flip_x(at.x as f32 / scale), at.y as f32 / scale);
        let rows = self.things.len().div_ceil(COLUMNS).max(1);
        let (col, row) = ((((p.x - PAD) / CELL).max(0.) as usize).min(COLUMNS - 1), (((p.y - HEAD) / CELL).max(0.) as usize).min(rows - 1));
        let slot = row * COLUMNS + col;
        let laid = self.laid();
        let before = (self.gap, self.into, self.want.map(|w| w.0));
        let cell = self.cell(slot);
        // The middle of a folder takes them into it; at its edges it steps aside like the others.
        let inner = (p.x - (cell.l + cell.r) / 2.).abs() < CELL * 0.3 && (p.y - (cell.t + cell.b) / 2.).abs() < CELL * 0.36;
        let folder = laid.iter().find(|(i, s)| *s == slot && inner && self.things[*i].3 && self.folder != BIN).map(|l| l.0);
        let onto = if let Some(i) = folder {
            (self.into, self.want) = (Some(i), None);
            Onto::Folder(self.things[i].1.clone())
        } else {
            self.into = None;
            if self.folder == BIN || (self.own() && copy) {
                (self.gap, self.want) = (None, None);
            } else {
                let slot = slot.min(laid.len());
                if self.want.is_none_or(|w| w.0 != slot) {
                    self.want = Some((slot, ticks()));
                }
            }
            if self.own() && !copy { Onto::Own(2) } else { Onto::Folder(self.folder.clone()) }
        };
        if before != (self.gap, self.into, self.want.map(|w| w.0)) {
            crate::beat::on(self.hwnd, 1);
            self.redraw();
        }
        onto
    }

    fn hung_away(&mut self) {
        (self.gap, self.into, self.want) = (None, None, None);
        crate::beat::on(self.hwnd, 1);
        self.redraw();
    }

    /// Files are about to be let go on this folder.
    fn falls(&mut self, folder: &str) {
        self.landed = true;
        if folder == self.folder && folder != BIN {
            let slot = self.want.map(|w| w.0).or(self.gap).unwrap_or(0);
            self.landing = Some(Landing { slot, before: self.all.iter().cloned().collect(), order: self.things.iter().map(|t| t.0.clone()).collect(), until: ticks() + 60_000 });
        }
        // The Recycle Bin says nothing of its own accord.
        unsafe { SetTimer(Some(self.hwnd), 10, 700, None) };
    }

    /// The panel's own files were let go on a place of it: they take it.
    fn moved(&mut self, at: POINT) {
        self.landed = true;
        if !self.own() {
            return;
        }
        let Some(slot) = self.want.map(|w| w.0).or(self.gap) else { return };
        let old = std::mem::take(&mut self.things);
        let pictures = std::mem::take(&mut self.bitmaps);
        let (mut hand, mut rest): (Vec<_>, Vec<_>) = (Vec::new(), Vec::new());
        for (i, t) in old.into_iter().enumerate() {
            let both = (t, pictures.get(i).cloned().flatten());
            if self.carried.contains(&both.0.1) { hand.push(both) } else { rest.push(both) }
        }
        let scale = self.canvas.scale();
        let p = dot(self.canvas.flip_x(at.x as f32 / scale), at.y as f32 / scale);
        for (t, _) in &hand {
            // From the hand it glides into its place.
            self.spots.insert(t.1.clone(), Spot { x: Way::rest(p.x - CELL / 2.), y: Way::rest(p.y - 34.), since: 0 });
        }
        let slot = slot.min(rest.len());
        rest.splice(slot..slot, hand);
        (self.things, self.bitmaps) = rest.into_iter().unzip();
        self.carried.clear();
        (self.gap, self.want) = (None, None);
        keep_order(&self.folder, Some(&self.things.iter().map(|t| t.0.clone()).collect::<Vec<_>>()));
        self.ordered = true;
        self.chosen.clear();
        crate::beat::on(self.hwnd, 1);
        self.redraw();
    }

    /// A reading of the folder has come in.
    fn ready(&mut self, found: Ready) {
        if !found.all.is_empty() {
            if let Some(landing) = &mut self.landing {
                let new: Vec<String> = found.all.iter().filter(|n| !landing.before.contains(*n)).cloned().collect();
                if ticks() > landing.until {
                    self.landing = None;
                } else if !new.is_empty() {
                    // What was let go here has arrived: it takes the place it was let go at.
                    let slot = landing.slot.min(landing.order.len());
                    landing.before.extend(new.iter().cloned());
                    landing.slot = slot + new.len();
                    landing.order.splice(slot..slot, new);
                    keep_order(&self.folder, Some(&landing.order));
                    self.ordered = true;
                    self.all = found.all;
                    return self.again();
                }
            }
            self.all = found.all;
        }
        let (first, rows) = (self.things.is_empty(), self.things.len().div_ceil(COLUMNS));
        let mut old: HashMap<String, Picture> = std::mem::take(&mut self.things).into_iter().map(|t| (t.1, t.2)).collect();
        self.things = found.things;
        for t in &mut self.things {
            // A picture that is known stays until the new one is there.
            if t.2.pixels.is_empty()
                && let Some(known) = old.remove(&t.1)
            {
                t.2 = known;
            }
        }
        self.bitmaps = self.things.iter().map(|t| if t.2.pixels.is_empty() { None } else { self.canvas.bitmap(&t.2) }).collect();
        self.into = None;
        self.chosen.retain(|p| self.things.iter().any(|t| t.1 == *p));
        if first && !self.things.is_empty() {
            self.born = ticks();
            self.spots.clear();
        }
        // Only another number of rows changes the panel's shape.
        if first || rows != self.things.len().div_ceil(COLUMNS) {
            self.place(None);
        }
        crate::beat::on(self.hwnd, 1);
        self.redraw();
    }

    /// The files a pull on this one carries: all that are chosen when it is one of them.
    fn with_it(&self, i: usize) -> Vec<String> {
        let Some(t) = self.things.get(i) else { return Vec::new() };
        if self.chosen.contains(&t.1) { self.things.iter().filter(|t| self.chosen.contains(&t.1)).map(|t| t.1.clone()).collect() } else { vec![t.1.clone()] }
    }

    fn hide(&mut self) {
        if self.gone == 0 && self.visible() {
            self.gone = ticks();
            crate::beat::on(self.hwnd, 1);
        }
    }

    /// One step of coming or going. False: it is at rest.
    fn step(&mut self) -> bool {
        if self.gone > 0 && ticks() - self.gone >= crate::rules::LEAVE as u64 {
            self.gone = 0;
            WATCH.store(0, Ordering::Relaxed);
            unsafe { _ = ShowWindow(self.hwnd, SW_HIDE) };
            return false;
        }
        let glides = self.glide();
        if glides || !self.canvas.flows(self.born, self.gone) {
            self.redraw();
        }
        glides || self.gone > 0 || ticks() - self.born < 520
    }

    fn cell(&self, i: usize) -> Rect {
        let (col, row) = (i % COLUMNS, i / COLUMNS);
        rect(PAD + col as f32 * CELL, HEAD + row as f32 * CELL, PAD + (col + 1) as f32 * CELL, HEAD + (row + 1) as f32 * CELL)
    }

    fn paint(&mut self) {
        self.canvas.carry(self.born, self.gone, 1, if self.gone > 0 { crate::rules::LEAVE } else { crate::rules::GROW * 1.25 });
        if !self.canvas.begin(rgb(0, 0.)) {
            return;
        }
        if self.canvas.lost.replace(false) {
            self.bitmaps = self.things.iter().map(|t| self.canvas.bitmap(&t.2)).collect();
        }
        let look = self.look;
        let (w, h) = self.size();
        self.canvas.touched(self.hot.map(|n| match n {
            usize::MAX => rect(w - PAD - 96., 9., w - PAD, HEAD - 9.),
            n if n >= NEWEST => rect(w - PAD - 200., 9., w - PAD - 104., HEAD - 9.),
            n => self.cell(n),
        }));
        self.canvas.mirror(crate::words::arabic(), w);
        let risen = self.risen();
        self.canvas.veil(crate::rules::shown(risen));
        let round = if self.square { 0. } else { crate::rules::PANEL };
        let whole = rect(0., 0., w, h);
        self.canvas.surface(whole, round, &look);
        // The whole name of what lies under the mouse stands in the head, where there is room for it.
        // The head always says which folder this is; the whole name of what lies under the mouse stands beside it.
        let named = self.canvas.measure(&self.name, Font::Strong);
        self.canvas.text(&self.name, rect(PAD + 4., 0., PAD + 8. + named, HEAD), Font::Strong, look.text);
        if let Some(thing) = self.hot.and_then(|i| self.things.get(i)) {
            self.canvas.text(&crate::words::file_name(&thing.0, 60), rect(PAD + 22. + named, 0., w - if self.ordered || self.folder == BIN { 234. } else { 130. }, HEAD), Font::Small, look.dim);
        }
        let all = rect(w - PAD - 96., 9., w - PAD, HEAD - 9.);
        self.canvas.fill(all, if self.hot == Some(usize::MAX) { look.selected } else { look.hover }, if self.square { 0. } else { crate::rules::CARD });
        self.canvas.text_in("Show all", all, Font::Small, look.text, Align::Center, false);
        let bin = self.folder == BIN;
        if bin && !self.things.is_empty() {
            // Emptying asks first: the button turns into the question.
            let empty = rect(all.l - 8. - 96., 9., all.l - 8., HEAD - 9.);
            let sure = ticks() < self.sure;
            self.canvas.fill(empty, if sure { look.danger } else if self.hot == Some(usize::MAX - 1) { look.selected } else { look.hover }, if self.square { 0. } else { crate::rules::CARD });
            self.canvas.text_in(if sure { "Confirm" } else { "Empty" }, empty, Font::Small, if sure { rgb(0xFFFFFF, 1.) } else { look.text }, Align::Center, false);
        }
        if self.ordered && !bin {
            // The way back from an order of one's own.
            let newest = rect(all.l - 8. - 96., 9., all.l - 8., HEAD - 9.);
            self.canvas.fill(newest, if self.hot == Some(NEWEST) { look.selected } else { look.hover }, if self.square { 0. } else { crate::rules::CARD });
            self.canvas.text_in("Newest first", newest, Font::Small, look.text, Align::Center, false);
        }
        if self.things.is_empty() {
            self.canvas.text_in(if bin { "The Recycle Bin is empty" } else { "This folder is empty" }, rect(0., HEAD, w, h - PAD), Font::Small, look.dim, Align::Center, false);
        } else if bin {
            self.canvas.text_in("Click an item to restore it", rect(0., h - PAD - 16., w, h - 8.), Font::Small, look.faint, Align::Center, false);
        }
        let foot = self.cell(self.things.len().max(1).div_ceil(COLUMNS) * COLUMNS - 1).b;
        for (i, slot) in self.laid() {
            // Each card comes a little after the one before it, from a little lower: like a fan that opens.
            let late = i as f32 * 22.;
            let come = if self.gone > 0 { 1. } else { crate::rules::ease(((ticks() - self.born) as f32 - crate::rules::GROW / 2. - late) / crate::rules::CONTENT) };
            let mut cell = self.cell(slot);
            let mut come = come;
            if let Some(s) = self.spots.get(&self.things[i].1) {
                cell = rect(s.x.at, s.y.at, s.x.at + CELL, s.y.at + CELL);
                if s.since > self.born + 600 {
                    come *= crate::rules::ease((ticks() - s.since) as f32 / crate::rules::CONTENT);
                }
            }
            // Pushed over the edge of the panel it fades.
            come *= ((foot - cell.t) / CELL).clamp(0., 1.);
            let cell = rect(cell.l, cell.t + (1. - come) * 14., cell.r, cell.b + (1. - come) * 14.);
            let chosen = self.into == Some(i) || self.chosen.contains(&self.things[i].1);
            if chosen || self.hot == Some(i) {
                self.canvas.fill(cell.inset(3., 3.), if chosen { look.selected } else { look.hover }, if self.square { 0. } else { crate::rules::ROW });
            }
            let size = if self.into == Some(i) { 52. } else { 46. };
            let mid = (cell.l + cell.r) / 2.;
            if let Some(Some(bitmap)) = self.bitmaps.get(i) {
                self.canvas.image(bitmap, rect(mid - size / 2., cell.t + 34. - size / 2., mid + size / 2., cell.t + 34. + size / 2.), come);
            }
            self.canvas.text_in(&crate::words::file_name(&self.things[i].0, 26), rect(cell.l + 4., cell.t + 62., cell.r - 4., cell.b - 4.), Font::Small, alpha(look.text, come), Align::Center, true);
        }
        self.canvas.end();
    }

    /// Reads the folder anew: something was carried out of it or let go on it.
    fn again(&mut self) {
        self.turn += 1;
        let (window, turn, folder) = (Win::of(self.hwnd), self.turn, self.folder.clone());
        std::thread::spawn(move || newest(&folder, |things| window.send(WM_READY, turn, things)));
    }

    fn at(&self, l: LPARAM) -> Option<usize> {
        let scale = self.canvas.scale();
        let p = dot(self.canvas.flip_x((l.0 & 0xFFFF) as i16 as f32 / scale), (l.0 >> 16 & 0xFFFF) as i16 as f32 / scale);
        let (w, _) = self.size();
        if rect(w - PAD - 96., 9., w - PAD, HEAD - 9.).has(p) {
            return Some(usize::MAX);
        }
        if self.folder == BIN && !self.things.is_empty() && rect(w - PAD - 200., 9., w - PAD - 104., HEAD - 9.).has(p) {
            return Some(usize::MAX - 1);
        }
        if self.folder != BIN && self.ordered && rect(w - PAD - 200., 9., w - PAD - 104., HEAD - 9.).has(p) {
            return Some(NEWEST);
        }
        (0..self.things.len()).find(|&i| self.cell(i).has(p))
    }

    fn state(&self) {
        let mut out = format!("visible {}\r\nfolder {}\r\nthings {}\r\n", self.visible() as u8, self.folder, self.things.len());
        out += &format!("ordered {}\r\ngap {}\r\ninto {}\r\nchosen {}\r\ncarried {}\r\n", self.ordered as u8, self.gap.map_or(-1, |g| g as i32), self.into.map_or("", |i| &self.things[i].0), self.chosen.len(), self.carried.len());
        for (i, slot) in self.laid() {
            let (t, c) = (&self.things[i], self.cell(slot));
            out += &format!("thing {:.0} {:.0} {}\r\n", self.canvas.flip_x((c.l + c.r) / 2.), (c.t + c.b) / 2., t.0);
        }
        _ = std::fs::write(join(&crate::settings::folder(), "stack.txt"), out);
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
                if with(|s| s.paint()).is_none() {
                    crate::look::later(hwnd);
                }
                _ = ValidateRect(Some(hwnd), None);
            }
            WM_OPEN => {
                let about = take::<About>(l);
                with(|s| if s.visible() && s.gone == 0 && s.folder == about.folder { s.hide() } else { s.show(*about) });
            }
            WM_READY => {
                let found = take::<Ready>(l);
                with(|s| {
                    if w.0 == s.turn {
                        s.ready(*found);
                    }
                });
            }
            WM_CHANGED => {
                with(|s| s.again());
            }
            WM_TIMER if w.0 == 10 => {
                _ = KillTimer(Some(hwnd), 10);
                with(|s| s.again());
            }
            WM_TIMER if w.0 == 8 => {
                if held() || CARRIED.load(Ordering::Relaxed) {
                    return LRESULT(0);
                }
                _ = KillTimer(Some(hwnd), 8);
                // What was held is let go: here, then the panel stays and shows it; elsewhere, then it closes.
                let landed = with(|s| {
                    s.lent = false;
                    let landed = std::mem::take(&mut s.landed);
                    if !landed && GetForegroundWindow() != hwnd {
                        s.hide();
                    }
                    landed
                });
                if landed == Some(true) {
                    to_front(hwnd);
                }
            }
            WM_TIMER if w.0 == 9 => {
                _ = KillTimer(Some(hwnd), 9);
                with(|s| s.redraw());
            }
            WM_TIMER => {
                if with(|s| s.step()) == Some(false) {
                    crate::beat::off(hwnd, 1);
                }
            }
            WM_ACTIVATE => {
                // The panel stays while the menu of one of its files is up.
                let mut class = [0u16; 32];
                let n = GetClassNameW(HWND(l.0 as *mut _), &mut class) as usize;
                if w.0 & 0xFFFF == 0 && String::from_utf16_lossy(&class[..n]) != "DocktMenu" && !CARRIED.load(Ordering::Relaxed) {
                    // Pressed elsewhere: perhaps a file there is about to be carried here. So it waits for the button.
                    with(|s| if held() { s.lend() } else if !s.lent { s.hide() });
                }
                if w.0 & 0xFFFF != 0 {
                    // The keys, Escape among them, come here from now on.
                    _ = SetFocus(Some(hwnd));
                }
            }
            WM_KEYDOWN => {
                if VIRTUAL_KEY(w.0 as u16) == VK_ESCAPE {
                    with(|s| s.hide());
                } else if w.0 == 0x41 && GetKeyState(VK_CONTROL.0 as i32) < 0 {
                    with(|s| {
                        if s.folder != BIN {
                            s.chosen = s.things.iter().map(|t| t.1.clone()).collect();
                            s.redraw();
                        }
                    });
                }
            }
            WM_LBUTTONDOWN => {
                with(|s| {
                    let at = s.at(l);
                    s.down = at.filter(|i| *i < s.things.len()).map(|i| (i, (l.0 & 0xFFFF) as i16 as i32, (l.0 >> 16 & 0xFFFF) as i16 as i32));
                });
                // A quick pull has left the panel before the next word of the mouse comes: it must come here all the same.
                SetCapture(hwnd);
            }
            WM_MOUSEMOVE => {
                // A file pulled a little way is carried: to the desktop, a window, a program, the bin, another place here.
                let pulled = with(|s| {
                    let (x, y) = ((l.0 & 0xFFFF) as i16 as i32, (l.0 >> 16 & 0xFFFF) as i16 as i32);
                    match s.down {
                        Some((i, fx, fy)) if w.0 & 1 != 0 && ((x - fx).abs() > 5 || (y - fy).abs() > 5) && s.folder != BIN => {
                            s.down = None;
                            s.carried = s.with_it(i);
                            (s.source, s.hot) = (s.folder.clone(), None);
                            Some(s.carried.clone())
                        }
                        _ => None,
                    }
                })
                .flatten();
                if let Some(paths) = pulled {
                    CARRIED.store(true, Ordering::Relaxed);
                    _ = ReleaseCapture();
                    crate::drops::carry(hwnd, &paths);
                    CARRIED.store(false, Ordering::Relaxed);
                    with(|s| {
                        s.carried.clear();
                        s.landed = false;
                        s.hung_away();
                        s.again();
                        if GetForegroundWindow() != hwnd {
                            s.hide();
                        }
                    });
                    return LRESULT(0);
                }
                with(|s| {
                    let hot = s.at(l);
                    if hot != s.hot {
                        s.hot = hot;
                        s.redraw();
                    }
                });
            }
            WM_CAPTURECHANGED => {
                with(|s| s.down = None);
            }
            WM_LBUTTONUP => {
                let down = with(|s| s.down.take()).flatten().map(|d| d.0);
                _ = ReleaseCapture();
                with(|s| {
                    // Let go on another thing than the one pressed: nothing was meant.
                    if s.at(l).is_some_and(|i| i < s.things.len() && down != Some(i)) {
                        return;
                    }
                    let bin = s.folder == BIN;
                    match s.at(l) {
                        Some(usize::MAX) => _ = open(&s.folder, ""),
                        Some(i) if i == usize::MAX - 1 => {
                            if ticks() < s.sure {
                                _ = windows::Win32::UI::Shell::SHEmptyRecycleBinW(None, PCWSTR::null(), 7);
                            } else {
                                // The question stays for four seconds, then the button is itself again.
                                s.sure = ticks() + 4000;
                                SetTimer(Some(hwnd), 9, 4100, None);
                                return s.redraw();
                            }
                        }
                        Some(NEWEST) => {
                            keep_order(&s.folder, None);
                            s.ordered = false;
                            s.landing = None;
                            return s.again();
                        }
                        Some(i) if !bin && w.0 & 12 != 0 => {
                            // Ctrl chooses one more, Shift all from the last one to this.
                            if w.0 & 4 != 0 {
                                let (from, to) = (s.last.min(i), s.last.max(i));
                                s.chosen.extend(s.things[from.min(s.things.len() - 1)..=to.min(s.things.len() - 1)].iter().map(|t| t.1.clone()));
                            } else {
                                let path = s.things[i].1.clone();
                                if !s.chosen.remove(&path) {
                                    s.chosen.insert(path);
                                }
                                s.last = i;
                            }
                            return s.redraw();
                        }
                        Some(i) if bin => {
                            if put_back(&s.things[i].1) {
                                s.things.remove(i);
                                if i < s.bitmaps.len() {
                                    s.bitmaps.remove(i);
                                }
                                s.place(None);
                            }
                            return s.redraw();
                        }
                        Some(i) => _ = open(&s.things[i].1, ""),
                        None => return,
                    }
                    s.hide();
                });
            }
            WM_RBUTTONUP => {
                with(|s| {
                    let Some(i) = s.at(l).filter(|i| *i < s.things.len()) else { return };
                    s.menu_for = Some(i);
                    use crate::menu::{line, rule};
                    let lines = if s.folder == BIN {
                        vec![line(1, 0xE7A7, "Restore")]
                    } else {
                        vec![line(2, 0xE8E5, "Open"), line(3, 0xE838, "Show in folder"), rule(), line(4, 0xE8C8, "Copy"), line(5, 0xE74D, "Move to Recycle Bin"), rule(), line(6, 0xE946, "Properties")]
                    };
                    crate::menu::show(hwnd, WM_MENU, lines, false);
                });
            }
            WM_MENU => {
                with(|s| {
                    let Some(i) = s.menu_for.take().filter(|i| *i < s.things.len()) else { return };
                    let path = s.things[i].1.clone();
                    match w.0 {
                        1 | 5 => {
                            if (w.0 == 1 && put_back(&path)) || (w.0 == 5 && recycle(&path)) {
                                s.things.remove(i);
                                if i < s.bitmaps.len() {
                                    s.bitmaps.remove(i);
                                }
                                s.place(None);
                            }
                            return s.redraw();
                        }
                        2 => _ = open(&path, ""),
                        3 => _ = open(path.rsplit_once('\\').map_or(path.as_str(), |p| p.0), ""),
                        4 => return copy(&path),
                        6 => properties(&path),
                        _ => return,
                    }
                    s.hide();
                });
            }
            WM_STATE => {
                with(|s| s.state());
            }
            _ => return DefWindowProcW(hwnd, message, w, l),
        }
        LRESULT(0)
    }
}

/// Something is being carried out of the panel: it stays open meanwhile.
static CARRIED: AtomicBool = AtomicBool::new(false);
/// The next opening is for files that hang above the dock: the panel leaves the keyboard where it is.
static QUIET: AtomicBool = AtomicBool::new(false);

/// Moves files into a folder, or into the bin, with the undo of Windows. Files already there are left alone.
pub fn take_in(folder: &str, paths: &[String]) {
    use windows::Win32::UI::Shell::*;
    if folder == BIN {
        for path in paths {
            recycle(path);
        }
        return;
    }
    let from: Vec<u16> = paths
        .iter()
        .filter(|p| std::path::Path::new(p).parent().is_none_or(|parent| !parent.to_string_lossy().eq_ignore_ascii_case(folder)))
        .flat_map(|p| p.encode_utf16().chain([0]))
        .chain([0])
        .collect();
    if from.len() < 2 {
        return;
    }
    let to: Vec<u16> = folder.encode_utf16().chain([0, 0]).collect();
    let mut how = SHFILEOPSTRUCTW { wFunc: FO_MOVE, pFrom: PCWSTR(from.as_ptr()), pTo: PCWSTR(to.as_ptr()), fFlags: (FOF_ALLOWUNDO.0 | FOF_NOCONFIRMMKDIR.0) as u16, ..Default::default() };
    unsafe { _ = SHFileOperationW(&mut how) };
}

/// Moves a file or folder to the Recycle Bin of Windows, never deletes it for good.
fn recycle(path: &str) -> bool {
    use windows::Win32::UI::Shell::*;
    let from: Vec<u16> = path.encode_utf16().chain([0, 0]).collect();
    let mut how = SHFILEOPSTRUCTW { wFunc: FO_DELETE, pFrom: PCWSTR(from.as_ptr()), fFlags: (FOF_ALLOWUNDO.0 | FOF_NOCONFIRMATION.0 | FOF_SILENT.0 | FOF_NOERRORUI.0) as u16, ..Default::default() };
    unsafe { SHFileOperationW(&mut how) == 0 && !how.fAnyOperationsAborted.as_bool() }
}

/// Puts the file on the clipboard, as File Explorer does on Ctrl+C.
fn copy(path: &str) {
    use windows::Win32::System::DataExchange::*;
    use windows::Win32::System::Memory::*;
    let units: Vec<u16> = path.encode_utf16().chain([0, 0]).collect();
    unsafe {
        if OpenClipboard(None).is_err() {
            return;
        }
        _ = EmptyClipboard();
        // A list of dropped files: twenty bytes that say where the names begin and that they are wide, then the names.
        if let Ok(memory) = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, 20 + units.len() * 2) {
            let to = GlobalLock(memory) as *mut u8;
            if !to.is_null() {
                *(to as *mut u32) = 20;
                *(to.add(16) as *mut u32) = 1;
                std::ptr::copy_nonoverlapping(units.as_ptr(), to.add(20) as *mut u16, units.len());
                _ = GlobalUnlock(memory);
                _ = SetClipboardData(15, Some(HANDLE(memory.0))); // 15: a list of files
            }
        }
        _ = CloseClipboard();
    }
}

/// Opens the Properties window of Windows for the file.
fn properties(path: &str) {
    use windows::Win32::UI::Shell::*;
    let (file, verb) = (h(path), h("properties"));
    let mut how = SHELLEXECUTEINFOW { cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_INVOKEIDLIST, lpVerb: PCWSTR(verb.as_ptr()), lpFile: PCWSTR(file.as_ptr()), nShow: 1, ..Default::default() };
    unsafe { _ = ShellExecuteExW(&mut how) };
}

/// Makes the hidden window. On the thread that handles the messages.
pub fn start() {
    unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let class = WNDCLASSW { lpfnWndProc: Some(handle), hInstance: instance.into(), lpszClassName: CLASS, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() };
        RegisterClassW(&class);
        let style = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP;
        let Ok(hwnd) = CreateWindowExW(style, CLASS, &h(crate::NAME), WS_POPUP, 0, 0, 100, 100, None, None, Some(instance.into()), None) else { return };
        let theme = Settings::load().theme();
        let Ok(canvas) = Canvas::new(hwnd, &theme) else { return };
        let stack = Stack { hwnd, canvas, look: Look::read(&theme), square: false, folder: String::new(), name: String::new(), things: Vec::new(), down: None, bitmaps: Vec::new(), turn: 0, hot: None, menu_for: None, born: 0, gone: 0, rest: (0, 0), sure: 0, carried: Vec::new(), source: String::new(), gap: None, into: None, want: None, spots: HashMap::new(), chosen: HashSet::new(), last: 0, all: Vec::new(), landing: None, ordered: false, lent: false, landed: false };
        THE.with(|s| *s.borrow_mut() = Some(stack));
        crate::drops::listen(
            hwnd,
            crate::drops::Ways {
                over: |at, copy| with(|s| s.hung(at, copy)).unwrap_or(crate::drops::Onto::Nothing),
                leave: || _ = with(|s| s.hung_away()),
                drop: |_, at| _ = with(|s| s.moved(at)),
                into: |folder| _ = with(|s| s.falls(folder)),
            },
        );
    }
}

/// Opens the folder as a stack above its place on the dock, or closes it when it is the one that is open.
/// The panel stands open on this folder.
pub fn shows(folder: &str) -> bool {
    with(|s| s.visible() && s.gone == 0 && s.folder == folder).unwrap_or(false)
}

/// Opens it for files that hang above its sign on the dock.
pub fn quietly() {
    QUIET.store(true, Ordering::Relaxed);
}

pub fn toggle(about: About) {
    unsafe {
        if let Ok(window) = FindWindowW(CLASS, None) {
            Win::of(window).send(WM_OPEN, 0, about);
        }
    }
}
