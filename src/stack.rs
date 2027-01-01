//! A folder on the dock, opened like a fan of cards: the newest things in it, each a press away, without opening a
//! window of the file manager first.
use crate::base::*;
use crate::dock::Side;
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

/// Things have been put back, thrown away for good or taken back again, beside the drawing.
const WM_DONE: u32 = WM_APP + 115;

const COLUMNS: usize = 4;
/// Whole of the Recycle Bin: the button that empties it, and those at its foot for what is chosen.
const EMPTY: usize = usize::MAX - 1;
const RESTORE: usize = usize::MAX - 3;
const DELETE: usize = usize::MAX - 4;
const UNDO: usize = usize::MAX - 5;
/// How long the bin says what was done, with the way back beside it.
const SAID: u64 = 8000;
/// The button "Newest first" in the head.
const NEWEST: usize = usize::MAX - 2;
/// How the others glide aside: swing in seconds, and calm enough not to swing over.
const ASIDE: (f32, f32) = (0.36, 0.9);
const CELL: f32 = 104.;
const PAD: f32 = 14.;
const HEAD: f32 = 44.;
/// The foot of the bin: a row of buttons and the room above it.
const FOOT: f32 = 36.;

/// Which folder, and the place on the dock it rises from: the middle of its sign at the inner edge, in pixels
/// of the screen, and the edge of the screen the dock stands at.
pub struct About {
    pub folder: String,
    pub name: String,
    pub from: (i32, i32),
    pub side: Side,
}

/// One thing of the folder: name, path, picture, and whether it is a folder itself.
type Thing = (String, String, Picture, bool);

/// What a reading of the folder found: the things to show and, with the first answer, the names of all there are.
struct Ready {
    things: Vec<Thing>,
    all: Vec<String>,
}

/// What was done with things of the bin: each with the place it is at now, how many could not be, and what to say of it.
struct Done {
    things: Vec<(String, String)>,
    left: usize,
    way: Act,
}

#[derive(Clone, Copy, PartialEq)]
enum Act {
    Restored,
    Deleted,
}

/// Something on its way out of the panel: its picture, its name, where it stood, and since when it goes.
struct Leaving {
    bitmap: Option<ID2D1Bitmap>,
    name: String,
    at: (f32, f32),
    since: u64,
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
    side: Side,
    folder: String,
    name: String,
    /// Name, path and picture of each thing, newest first.
    things: Vec<Thing>,
    /// The folder has been read since it was opened.
    known: bool,
    /// The file the mouse went down on, and where: pulled a little from there, it is carried away.
    down: Option<(usize, i32, i32)>,
    /// The button it went down on. Let go on another one, nothing was meant.
    button: Option<usize>,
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
    /// The window of Kept that works on what was let go here.
    beside: isize,
    landed: bool,
    /// Until when the button to empty the Recycle Bin asks whether one is sure, and the one to delete what is chosen.
    sure: u64,
    sure_gone: u64,
    /// Where a choice with Shift begins.
    anchor: usize,
    /// The last press on a thing, for a double click: when, and which.
    tapped: Option<(u64, String)>,
    /// A box is drawn over the things: from where to where, and what was chosen before.
    band: Option<(Dot, Dot, HashSet<String>)>,
    /// What was done last in the bin, until when it is said, and where the things are now.
    done: Option<Done>,
    said: u64,
    busy: bool,
    leaving: Vec<Leaving>,
    /// The bin keeps its size while it is open, so that nothing jumps under the mouse.
    kept: usize,
    /// The names on their one or two lines.
    lines: HashMap<String, (String, String)>,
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
        // Only drives of this PC have one; asking a network drive that is away would take long.
        if !matches!(unsafe { windows::Win32::Storage::FileSystem::GetDriveTypeW(&h(&format!("{}:\\", drive as char))) }, 2 | 3) {
            continue;
        }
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

/// The two files Windows keeps for a thing in the bin lie side by side: this is the one that says where it was.
fn note_of(held: &str) -> Option<String> {
    let (folder, leaf) = held.rsplit_once('\\')?;
    let rest = leaf.strip_prefix("$R").filter(|r| !r.is_empty())?;
    held.to_lowercase().contains(":\\$recycle.bin\\").then(|| format!("{folder}\\$I{rest}"))
}

/// Tells Windows that something changed in the folder of this file, so that its own windows show it.
fn changed(path: &str) {
    use windows::Win32::UI::Shell::*;
    if let Some((folder, _)) = path.rsplit_once('\\') {
        let folder = h(folder);
        unsafe { SHChangeNotify(SHCNE_UPDATEDIR, SHCNF_PATHW, Some(folder.as_ptr() as *const _), None) };
    }
}

/// Deletes a thing of the bin for good. Only ever something that lies in the bin.
fn delete(held: &str) -> bool {
    let Some(note) = note_of(held) else { return false };
    let path = std::path::Path::new(held);
    // A link to a folder is taken away itself, never what it leads to.
    let Ok(about) = std::fs::symlink_metadata(path) else { return false };
    if about.permissions().readonly() {
        let mut free = about.permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        free.set_readonly(false);
        _ = std::fs::set_permissions(path, free);
    }
    let gone = if about.is_dir() { std::fs::remove_dir_all(path) } else { std::fs::remove_file(path) }.is_ok();
    if gone {
        _ = std::fs::remove_file(note);
        changed(held);
    }
    gone
}

/// Puts a thing from the Recycle Bin back where it was, and says where. Never over something that is there now.
fn put_back(all: &[(u64, String, String)], held: &str) -> Option<String> {
    let note = note_of(held)?;
    let was = all.iter().find(|t| t.2 == held)?.1.clone();
    if was.is_empty() || std::path::Path::new(&was).exists() {
        return None;
    }
    if let Some(parent) = std::path::Path::new(&was).parent() {
        _ = std::fs::create_dir_all(parent);
    }
    std::fs::rename(held, &was).ok()?;
    _ = std::fs::remove_file(note);
    changed(held);
    changed(&was);
    Some(was)
}

fn order_file() -> String {
    join(&crate::settings::folder(), "panel-order.txt")
}

/// The order the person gave this folder: when, and the names. One line for each folder, parts parted by tabs.
fn order_of(folder: &str) -> Option<(u64, Vec<String>)> {
    crate::base::words_in(order_file()).ok()?.lines().find_map(|l| {
        let mut parts = l.split('\t');
        (parts.next()?.eq_ignore_ascii_case(folder)).then_some(())?;
        Some((parts.next()?.parse().ok()?, parts.map(String::from).collect()))
    })
}

/// Keeps the order of this folder, or forgets it: then the newest come first again.
fn keep_order(folder: &str, names: Option<&[String]>) {
    let mut lines: Vec<String> = crate::base::words_in(order_file()).unwrap_or_default().lines().filter(|l| !l.split('\t').next().unwrap_or_default().eq_ignore_ascii_case(folder)).map(String::from).collect();
    if let Some(names) = names {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        lines.push(format!("{folder}\t{now}\t{}", names.join("\t")));
    }
    _ = crate::base::keep(order_file(), lines.join("\r\n"));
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
    let names: Vec<String>;
    let mut things: Vec<Thing> = if folder == BIN {
        let all = thrown();
        names = all.iter().map(|t| t.2.clone()).collect();
        all.into_iter().take(COLUMNS * 3).map(|(_, was, held)| (was.rsplit('\\').next().unwrap_or(&was).to_string(), held, Picture::default(), false)).collect()
    } else {
        let secs = |t: std::io::Result<std::time::SystemTime>| t.ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
        let mut all: Vec<_> = std::fs::read_dir(folder)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|f| {
                let about = f.metadata().ok()?;
                // What Windows hides stays hidden here.
                if std::os::windows::fs::MetadataExt::file_attributes(&about) & 2 != 0 {
                    return None;
                }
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
        (2. * PAD + COLUMNS as f32 * CELL, HEAD + self.rows() as f32 * CELL + PAD + if self.footed() { FOOT } else { 0. })
    }

    fn rows(&self) -> usize {
        self.things.len().div_ceil(COLUMNS).max(if self.folder == BIN { self.kept } else { 0 }).max(1)
    }

    /// The bin has a foot: how many things there are, and what can be done with those that are chosen.
    fn footed(&self) -> bool {
        self.folder == BIN && self.kept > 0
    }

    /// The buttons there are now, each with its place.
    fn buttons(&self) -> Vec<(usize, Rect)> {
        let (w, h) = self.size();
        let bin = self.folder == BIN;
        let mut all = vec![(usize::MAX, rect(w - PAD - 96., 9., w - PAD, HEAD - 9.))];
        let second = rect(w - PAD - 200., 9., w - PAD - 104., HEAD - 9.);
        if bin && !self.things.is_empty() {
            all.push((EMPTY, second));
        } else if !bin && self.ordered {
            all.push((NEWEST, second));
        }
        if self.footed() && !self.busy {
            let (t, b) = (h - PAD - 28., h - PAD);
            let wide = |words: &str| self.canvas.measure(&crate::words::said(words), Font::Small) + 28.;
            if !self.chosen.is_empty() {
                let one = self.canvas.measure(&self.put_words(), Font::Small) + 32.;
                let put = rect(w - PAD - one, t, w - PAD, b);
                all.push((RESTORE, put));
                all.push((DELETE, rect(put.l - 8. - wide("Delete permanently"), t, put.l - 8., b)));
            } else if self.done.as_ref().is_some_and(|d| d.way == Act::Restored && !d.things.is_empty()) {
                all.push((UNDO, rect(w - PAD - wide("Undo"), t, w - PAD, b)));
            }
        }
        all
    }

    fn put_words(&self) -> String {
        if self.chosen.len() > 1 { crate::words::with("Restore {}", &[&self.chosen.len().to_string()]) } else { crate::words::said("Restore").into_owned() }
    }

    /// What the foot of the bin says.
    fn foot_words(&self) -> String {
        let with = |words: &str, n: usize| crate::words::with(words, &[&n.to_string()]);
        if !self.chosen.is_empty() {
            return with("{} selected", self.chosen.len());
        }
        match &self.done {
            Some(d) if d.things.is_empty() && d.way == Act::Restored => crate::words::said("Something with this name is already there").into_owned(),
            Some(d) if d.things.is_empty() => crate::words::said("Couldn't delete").into_owned(),
            Some(d) => {
                let words = match (d.way, d.things.len()) {
                    (Act::Restored, 1) => crate::words::said("Restored").into_owned(),
                    (Act::Restored, n) => with("{} restored", n),
                    (Act::Deleted, 1) => crate::words::said("Deleted").into_owned(),
                    (Act::Deleted, n) => with("{} deleted", n),
                };
                if d.left > 0 { format!("{words}  \u{00B7}  {}", with("{} not possible", d.left)) } else { words }
            }
            None if self.all.len() == 1 => crate::words::said("1 item").into_owned(),
            None if self.all.is_empty() => String::new(),
            None => with("{} items", self.all.len()),
        }
    }

    /// Something else is chosen now: the question that was open is not about it.
    fn chose(&mut self) {
        self.sure_gone = 0;
        self.done = None;
        self.redraw();
    }

    /// Chooses as Windows does: one alone, with Ctrl one more or one less, with Shift all from where it began.
    fn choose(&mut self, i: usize, ctrl: bool, shift: bool) {
        let Some(path) = self.things.get(i).map(|t| t.1.clone()) else { return };
        if shift {
            let from = self.anchor.min(self.things.len() - 1);
            if !ctrl {
                self.chosen.clear();
            }
            self.chosen.extend(self.things[from.min(i)..=from.max(i)].iter().map(|t| t.1.clone()));
        } else {
            if ctrl && !self.chosen.remove(&path) {
                self.chosen.insert(path);
            } else if !ctrl {
                self.chosen = HashSet::from([path]);
            }
            self.anchor = i;
        }
        self.last = i;
        self.chose();
    }

    /// The things that are chosen, in their order.
    fn picked(&self) -> Vec<String> {
        self.things.iter().filter(|t| self.chosen.contains(&t.1)).map(|t| t.1.clone()).collect()
    }

    /// Takes things off the panel: they fade where they stand, and the others close up.
    fn let_out(&mut self, paths: &HashSet<String>) {
        let now = ticks();
        let laid = self.laid();
        for (i, slot) in laid {
            let t = &self.things[i];
            if paths.contains(&t.1) {
                let at = self.spots.get(&t.1).map_or_else(|| { let c = self.cell(slot); (c.l, c.t) }, |s| (s.x.at, s.y.at));
                self.leaving.push(Leaving { bitmap: self.bitmaps.get(i).cloned().flatten(), name: t.0.clone(), at, since: now });
            }
        }
        let pictures = std::mem::take(&mut self.bitmaps);
        let old = std::mem::take(&mut self.things);
        (self.things, self.bitmaps) = old.into_iter().enumerate().map(|(i, t)| (t, pictures.get(i).cloned().flatten())).filter(|(t, _)| !paths.contains(&t.1)).unzip();
        self.all.retain(|p| !paths.contains(p));
        self.chosen.retain(|p| !paths.contains(p));
        self.hot = None;
        crate::beat::on(self.hwnd, 1);
    }

    /// Does this with things of the bin, away from the drawing.
    fn act(&mut self, way: Act, paths: Vec<String>) {
        if paths.is_empty() || self.busy {
            return;
        }
        (self.busy, self.sure_gone, self.done) = (true, 0, None);
        let window = Win::of(self.hwnd);
        std::thread::spawn(move || {
            let mut things = Vec::new();
            let all = if way == Act::Restored { thrown() } else { Vec::new() };
            for held in &paths {
                match way {
                    Act::Restored => things.extend(put_back(&all, held).map(|was| (held.clone(), was))),
                    Act::Deleted => things.extend(delete(held).then(|| (held.clone(), String::new()))),
                }
            }
            window.send(WM_DONE, 0, Done { left: paths.len() - things.len(), things, way });
        });
        self.redraw();
    }

    /// It has been done: what is gone from the bin leaves the panel.
    fn over(&mut self, done: Done) {
        self.busy = false;
        self.let_out(&done.things.iter().map(|t| t.0.clone()).collect());
        self.chosen.clear();
        self.done = Some(done);
        self.said = ticks() + SAID;
        unsafe { SetTimer(Some(self.hwnd), 11, SAID as u32 + 50, None) };
        self.again();
        self.redraw();
    }

    /// The last things that were put back go into the bin again.
    fn undo(&mut self) {
        let Some(done) = self.done.take().filter(|d| d.way == Act::Restored) else { return };
        self.busy = true;
        let window = Win::of(self.hwnd);
        std::thread::spawn(move || {
            let _com = Com::start();
            for (_, was) in &done.things {
                recycle(was);
            }
            unsafe { _ = PostMessageW(Some(window.hwnd()), WM_CHANGED, WPARAM(1), LPARAM(0)) };
        });
        self.redraw();
    }

    /// The box that is drawn has come to here: everything it touches is chosen.
    fn drawn_to(&mut self, p: Dot) {
        let Some((from, to, before)) = &mut self.band else { return };
        *to = p;
        let r = rect(from.x.min(p.x), from.y.min(p.y), from.x.max(p.x), from.y.max(p.y));
        let mut now = before.clone();
        for i in 0..self.things.len() {
            let c = self.cell(i).inset(8., 8.);
            if c.l < r.r && c.r > r.l && c.t < r.b && c.b > r.t {
                now.insert(self.things[i].1.clone());
            }
        }
        self.chosen = now;
        self.redraw();
    }

    fn point(&self, l: LPARAM) -> Dot {
        let scale = self.canvas.scale();
        dot(self.canvas.flip_x((l.0 & 0xFFFF) as i16 as f32 / scale), (l.0 >> 16 & 0xFFFF) as i16 as f32 / scale)
    }

    /// The keys move the choice about, as in any folder.
    fn arrow(&mut self, key: VIRTUAL_KEY, shift: bool) {
        if self.things.is_empty() {
            return;
        }
        let side = if crate::words::arabic() { -1 } else { 1 };
        let by = match key {
            VK_LEFT => -side,
            VK_RIGHT => side,
            VK_UP => -(COLUMNS as i32),
            _ => COLUMNS as i32,
        };
        let most = self.things.len() as i32 - 1;
        let to = if self.chosen.is_empty() { 0 } else { let to = self.last as i32 + by; if (0..=most).contains(&to) { to } else { self.last as i32 } };
        self.choose(to.clamp(0, most) as usize, false, shift && !self.chosen.is_empty());
    }

    fn place(&mut self, from: Option<(i32, i32)>) {
        if let Some(from) = from {
            self.canvas.settle(from.0, from.1);
        }
        unsafe {
            let scale = self.canvas.scale();
            let (w, h) = self.size();
            let (w, h) = ((w * scale) as i32, (h * scale) as i32);
            if let Some(from) = from {
                let on = crate::peek::monitor_at(from.0, from.1);
                let gap = (10. * scale) as i32;
                let across = |middle: i32, long: i32, least: i32, most: i32| (middle - long / 2).clamp(least + 8, (most - long - 8).max(least + 8));
                self.rest = match self.side {
                    Side::Bottom => (across(from.0, w, on.left, on.right), from.1 - h - gap),
                    Side::Left => (from.0 + gap, across(from.1, h, on.top, on.bottom)),
                    Side::Right => (from.0 - gap - w, across(from.1, h, on.top, on.bottom)),
                };
                // It grows out of the folder's sign on the dock.
                self.canvas.grow_at((self.side == Side::Bottom).then_some((from.0 - self.rest.0) as f32 / scale));
            } else {
                // More or fewer rows than before: it stays standing on the same line.
                let mut at = RECT::default();
                _ = GetWindowRect(self.hwnd, &mut at);
                self.rest.1 += ((at.bottom - at.top) - h) / if self.side == Side::Bottom { 1 } else { 2 };
                if self.side == Side::Right {
                    self.rest.0 += (at.right - at.left) - w;
                }
            }
            _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), self.rest.0, self.rest.1, w, h, SWP_NOACTIVATE);
            self.canvas.resize();
        }
    }

    fn show(&mut self, about: About) {
        let theme = Settings::load().theme_of(crate::settings::PANELS);
        self.look = Look::read(&theme);
        self.square = theme.square();
        _ = self.canvas.set_fonts(&theme);
        self.turn += 1;
        self.side = about.side;
        (self.folder, self.name, self.hot) = (about.folder.clone(), about.name, None);
        self.things.clear();
        self.known = false;
        self.bitmaps.clear();
        self.spots.clear();
        self.chosen.clear();
        self.all.clear();
        self.leaving.clear();
        self.lines.clear();
        (self.done, self.band, self.tapped, self.busy, self.sure, self.sure_gone, self.kept, self.anchor, self.last) = (None, None, None, false, 0, 0, 0, 0, 0);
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
        moves |= !self.leaving.is_empty();
        self.leaving.retain(|t| now - t.since < crate::rules::LEAVE as u64);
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
            if self.folder == BIN && self.own() {
                // Out of the bin into the bin: nothing.
                return Onto::Nothing;
            }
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
        if !self.own() || self.folder == BIN {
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
        self.known = true;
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
        let (first, before) = (self.things.is_empty() && self.kept == 0, self.size());
        // What the hand or a menu is on stays the same thing, also when something new has come before it.
        let path = |i: usize| self.things.get(i).map(|t| t.1.clone());
        let (pressed, asked) = (self.down.and_then(|d| Some((path(d.0)?, d.1, d.2))), self.menu_for.and_then(path));
        let (last, anchor) = (path(self.last), path(self.anchor));
        let mut old: HashMap<String, Picture> = std::mem::take(&mut self.things).into_iter().map(|t| (t.1, t.2)).collect();
        self.things = found.things;
        if self.folder == BIN {
            if self.things.is_empty() {
                self.all.clear();
            }
            self.kept = self.kept.max(self.things.len().div_ceil(COLUMNS));
        }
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
        let now = |path: Option<String>| path.and_then(|p| self.things.iter().position(|t| t.1 == p));
        let down = pressed.and_then(|(path, x, y)| Some((now(Some(path))?, x, y)));
        (self.menu_for, self.last, self.anchor) = (now(asked), now(last).unwrap_or(0), now(anchor).unwrap_or(0));
        self.down = down;
        if first && !self.things.is_empty() {
            self.born = ticks();
            self.spots.clear();
        }
        // Only another number of rows changes the panel's shape.
        if first || before != self.size() {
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
        self.canvas.carry(self.born, self.gone, if self.side == Side::Bottom { 1 } else { 2 }, if self.gone > 0 { crate::rules::LEAVE } else { crate::rules::GROW * 1.25 });
        if !self.canvas.begin(rgb(0, 0.)) {
            return;
        }
        if self.canvas.lost.replace(false) {
            self.bitmaps = self.things.iter().map(|t| self.canvas.bitmap(&t.2)).collect();
        }
        for t in &self.things {
            if !self.lines.contains_key(&t.0) {
                self.lines.insert(t.0.clone(), crate::words::two_lines(&t.0, |part| self.canvas.measure(part, Font::Small) <= CELL - 10.));
            }
        }
        let look = self.look;
        let (w, h) = self.size();
        let buttons = self.buttons();
        let on = |n: usize| buttons.iter().find(|b| b.0 == n).map(|b| b.1);
        self.canvas.touched(self.hot.and_then(|n| if n < self.things.len() { Some(self.cell(n)) } else { on(n) }));
        self.canvas.mirror(crate::words::arabic(), w);
        let risen = self.risen();
        self.canvas.veil(crate::rules::shown(risen));
        let round = if self.square { 0. } else { crate::rules::PANEL };
        let whole = rect(0., 0., w, h);
        self.canvas.surface(whole, round, &look);
        // The head always says which folder this is; the whole name of what lies under the mouse stands beside it where
        // the grid has to shorten it.
        let named = self.canvas.measure(&self.name, Font::Strong);
        self.canvas.text(&self.name, rect(PAD + 4., 0., PAD + 8. + named, HEAD), Font::Strong, look.text);
        if let Some(thing) = self.hot.and_then(|i| self.things.get(i)).filter(|t| self.lines.get(&t.0).is_some_and(|(a, b)| a.contains('\u{2026}') || b.contains('\u{2026}'))) {
            self.canvas.text(&crate::words::file_name(&thing.0, 60), rect(PAD + 22. + named, 0., w - if self.ordered || self.folder == BIN { 234. } else { 130. }, HEAD), Font::Small, look.dim);
        }
        let bin = self.folder == BIN;
        let hot = |n: usize| self.hot == Some(n);
        let plate = |n: usize, r: Rect, words: &str, ground: Color, ink: Color| {
            _ = n;
            self.canvas.fill(r, ground, if self.square { 0. } else { crate::rules::CARD });
            self.canvas.text_in(words, r, Font::Small, ink, Align::Center, false);
        };
        let quiet = |n: usize| if hot(n) { look.selected } else { look.hover };
        let white = rgb(0xFFFFFF, 1.);
        for &(n, r) in &buttons {
            // What cannot be undone asks first: the button turns into the question.
            let asks = n == EMPTY && ticks() < self.sure || n == DELETE && ticks() < self.sure_gone;
            match n {
                _ if asks => plate(n, r, "Confirm", crate::look::on_white(look.danger), white),
                usize::MAX => plate(n, r, "Show all", quiet(n), look.text),
                EMPTY => plate(n, r, "Empty", quiet(n), look.text),
                NEWEST => plate(n, r, "Newest first", quiet(n), look.text),
                RESTORE => plate(n, r, &self.put_words(), if hot(n) { alpha(look.accent, 0.86) } else { look.accent }, look.on_accent),
                DELETE => plate(n, r, "Delete permanently", quiet(n), look.text),
                _ => plate(n, r, "Undo", quiet(n), look.text),
            }
        }
        if self.things.is_empty() && self.known {
            self.canvas.text_in(if bin { "The Recycle Bin is empty" } else { "This folder is empty" }, rect(0., HEAD, w, h - PAD - if self.footed() { FOOT } else { 0. }), Font::Small, look.dim, Align::Center, false);
        }
        if self.footed() {
            let end = buttons.iter().filter(|b| b.0 <= RESTORE).map(|b| b.1.l).fold(w - PAD, f32::min);
            self.canvas.text(&self.foot_words(), rect(PAD + 4., h - PAD - 28., end - 8., h - PAD), Font::Small, look.dim);
        }
        for t in &self.leaving {
            // What goes grows a little smaller where it stood.
            let left = crate::rules::left(ticks() - t.since);
            let (mid, size) = (t.at.0 + CELL / 2., 46. * (0.8 + 0.2 * left));
            if let Some(b) = &t.bitmap {
                self.canvas.image(b, rect(mid - size / 2., t.at.1 + 34. - size / 2., mid + size / 2., t.at.1 + 34. + size / 2.), left);
            }
            self.named(&t.name, rect(t.at.0, t.at.1, t.at.0 + CELL, t.at.1 + CELL), left);
        }
        let foot = self.cell(self.rows() * COLUMNS - 1).b;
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
            self.named(&self.things[i].0, cell, come);
        }
        if let Some((from, to, _)) = &self.band {
            let r = rect(from.x.min(to.x), from.y.min(to.y), from.x.max(to.x), from.y.max(to.y));
            self.canvas.fill(r, look.hover, if self.square { 0. } else { 4. });
            self.canvas.stroke(r, look.dim, if self.square { 0. } else { 4. }, 1.);
        }
        if crate::speak::asked() {
            let zones = (0..self.things.len()).map(|i| (self.cell(i), i)).chain(buttons.iter().map(|b| (b.1, b.0)));
            let parts = crate::speak::parts(&self.canvas, zones, |n, p| {
                if let Some(t) = self.things.get(n) {
                    (p.kind, p.name, p.on) = (crate::speak::Kind::Choice, t.0.clone(), self.chosen.contains(&t.1));
                }
            });
            crate::speak::note(self.hwnd, &self.name, parts);
        }
        self.canvas.end();
    }

    /// The name of a thing under its picture, on one line or two.
    fn named(&self, name: &str, cell: Rect, come: f32) {
        let Some((one, two)) = self.lines.get(name) else { return };
        let ink = alpha(self.look.text, come);
        self.canvas.text_in(one, rect(cell.l + 4., cell.t + 62., cell.r - 4., cell.t + 79.), Font::Small, ink, Align::Center, false);
        if !two.is_empty() {
            self.canvas.text_in(two, rect(cell.l + 4., cell.t + 79., cell.r - 4., cell.t + 96.), Font::Small, ink, Align::Center, false);
        }
    }

    /// A button is pressed, or its key.
    fn press(&mut self, button: usize) {
        let now = ticks();
        match button {
            usize::MAX => {
                _ = open(&self.folder, "");
                self.hide();
            }
            EMPTY if now < self.sure => {
                // A full bin takes a while: beside the drawing, or all of Dockt would stand still until it is empty.
                std::thread::spawn(|| {
                    let _com = Com::start();
                    unsafe { _ = windows::Win32::UI::Shell::SHEmptyRecycleBinW(None, PCWSTR::null(), 7) };
                });
                self.hide();
            }
            EMPTY => {
                // The question stays for four seconds, then the button is itself again.
                self.sure = now + 4000;
                unsafe { SetTimer(Some(self.hwnd), 9, 4100, None) };
            }
            NEWEST => {
                keep_order(&self.folder, None);
                self.ordered = false;
                self.landing = None;
                self.again();
            }
            RESTORE => self.act(Act::Restored, self.picked()),
            DELETE if self.folder != BIN => {
                let paths = self.picked();
                std::thread::spawn(move || {
                    let _com = Com::start();
                    if !crate::kept::does("recycle", "", &paths) {
                        paths.iter().for_each(|p| _ = recycle(p));
                    }
                });
            }
            DELETE if now < self.sure_gone => self.act(Act::Deleted, self.picked()),
            DELETE => {
                self.sure_gone = now + 4000;
                unsafe { SetTimer(Some(self.hwnd), 9, 4100, None) };
            }
            UNDO => self.undo(),
            _ => {}
        }
        self.redraw();
    }

    /// Reads the folder anew: something was carried out of it or let go on it.
    fn again(&mut self) {
        self.turn += 1;
        let (window, turn, folder) = (Win::of(self.hwnd), self.turn, self.folder.clone());
        std::thread::spawn(move || newest(&folder, |things| window.send(WM_READY, turn, things)));
    }

    fn at(&self, l: LPARAM) -> Option<usize> {
        let p = self.point(l);
        if let Some(b) = self.buttons().iter().find(|b| b.1.has(p)) {
            return Some(b.0);
        }
        (0..self.things.len()).find(|&i| self.cell(i).has(p))
    }

    fn state(&self) {
        let mut out = format!("visible {}\r\nfolder {}\r\nthings {}\r\n", self.visible() as u8, self.folder, self.things.len());
        out += &format!("by kept {}\r\n", crate::kept::TOOK.load(Ordering::Relaxed));
        out += &format!("ordered {}\r\ngap {}\r\ninto {}\r\nchosen {}\r\ncarried {}\r\n", self.ordered as u8, self.gap.map_or(-1, |g| g as i32), self.into.map_or("", |i| &self.things[i].0), self.chosen.len(), self.carried.len());
        for (n, b) in self.buttons() {
            let name = match n { usize::MAX => "all", EMPTY => "empty", NEWEST => "newest", RESTORE => "restore", DELETE => "delete", _ => "undo" };
            out += &format!("button {:.0} {:.0} {name}\r\n", self.canvas.flip_x((b.l + b.r) / 2.), (b.t + b.b) / 2.);
        }
        out += &format!("foot {}\r\nsure {}\r\n", if self.footed() { self.foot_words() } else { String::new() }, (ticks() < self.sure_gone) as u8);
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
                with(|s| {
                    if w.0 == 1 {
                        s.busy = false;
                    }
                    s.again();
                });
            }
            WM_DONE => {
                let done = take::<Done>(l);
                with(|s| if s.folder == BIN { s.over(*done) });
            }
            WM_TIMER if w.0 == 11 => {
                _ = KillTimer(Some(hwnd), 11);
                with(|s| if ticks() >= s.said {
                    s.done = None;
                    s.redraw();
                });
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
            WM_TIMER if w.0 == 12 => {
                let (front, beside) = (GetForegroundWindow(), with(|s| s.beside).unwrap_or(0));
                if front.0 as isize == beside || held() {
                    return LRESULT(0);
                }
                if front != hwnd && crate::tasks::class_of(front) == "KeptWork" {
                    with(|s| s.beside = front.0 as isize);
                    return LRESULT(0);
                }
                _ = KillTimer(Some(hwnd), 12);
                // It has ended by itself, or somebody went on elsewhere.
                if front != hwnd && with(|s| s.visible()) == Some(true) {
                    if IsWindowVisible(HWND(beside as *mut _)).as_bool() { with(|s| s.hide()); } else { to_front(hwnd) }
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
                    // Kept's window for what was just let go here: the panel shows how the files come in meanwhile.
                    let by_kept = GetForegroundWindow();
                    let its = crate::tasks::class_of(by_kept) == "KeptWork";
                    if !held() && (its || crate::kept::just_now()) {
                        with(|s| s.beside = if its { by_kept.0 as isize } else { 0 });
                        SetTimer(Some(hwnd), 12, 100, None);
                        return LRESULT(0);
                    }
                    with(|s| if held() { s.lend() } else if !s.lent { s.hide() });
                }
                if w.0 & 0xFFFF != 0 {
                    // The keys, Escape among them, come here from now on.
                    _ = SetFocus(Some(hwnd));
                }
            }
            WM_KEYDOWN => {
                let (key, ctrl, shift) = (VIRTUAL_KEY(w.0 as u16), GetKeyState(VK_CONTROL.0 as i32) < 0, GetKeyState(VK_SHIFT.0 as i32) < 0);
                with(|s| match key {
                    VK_ESCAPE => s.hide(),
                    VK_A if ctrl => {
                        s.chosen = s.things.iter().map(|t| t.1.clone()).collect();
                        s.chose();
                    }
                    VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN => s.arrow(key, shift),
                    VK_C if ctrl && s.folder != BIN && !s.chosen.is_empty() => copy(&s.picked()),
                    VK_DELETE if !s.chosen.is_empty() => s.press(DELETE),
                    // Nothing in the bin opens, and a key never puts anything back.
                    VK_RETURN if !crate::base::repeats() && s.folder != BIN && !s.chosen.is_empty() => {
                        for path in s.picked() {
                            _ = open(&path, "");
                        }
                        s.hide();
                    }
                    _ => {}
                });
            }
            WM_LBUTTONDOWN => {
                with(|s| {
                    let at = s.at(l);
                    s.button = at.filter(|i| *i >= s.things.len());
                    s.down = at.filter(|i| *i < s.things.len()).map(|i| (i, (l.0 & 0xFFFF) as i16 as i32, (l.0 >> 16 & 0xFFFF) as i16 as i32));
                    let bare = w.0 & 12 == 0;
                    if let Some((i, ..)) = s.down {
                        // One that is chosen already may be about to be carried, with the others.
                        if bare && !s.chosen.contains(&s.things[i].1) {
                            s.choose(i, false, false);
                        }
                    } else if at.is_none() {
                        // On empty ground: nothing is chosen any more, and a box can be drawn.
                        if bare && !s.chosen.is_empty() {
                            s.chosen.clear();
                            s.chose();
                        }
                        let p = s.point(l);
                        s.band = Some((p, p, s.chosen.clone()));
                    }
                });
                // A quick pull has left the panel before the next word of the mouse comes: it must come here all the same.
                SetCapture(hwnd);
            }
            WM_MOUSEMOVE => {
                // A file pulled a little way is carried: to the desktop, a window, a program, the bin, another place here.
                let pulled = with(|s| {
                    let (x, y) = ((l.0 & 0xFFFF) as i16 as i32, (l.0 >> 16 & 0xFFFF) as i16 as i32);
                    match s.down {
                        Some((i, fx, fy)) if w.0 & 1 != 0 && ((x - fx).abs() > 5 || (y - fy).abs() > 5) && !s.busy => {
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
                    if s.band.is_some() && w.0 & 1 != 0 {
                        return s.drawn_to(s.point(l));
                    }
                    let hot = s.at(l);
                    if hot != s.hot {
                        s.hot = hot;
                        leaves(hwnd);
                        s.redraw();
                    }
                });
            }
            WM_MOUSELEAVE => {
                with(|s| {
                    if s.hot.take().is_some() {
                        s.redraw();
                    }
                });
            }
            WM_CAPTURECHANGED => {
                with(|s| {
                    s.down = None;
                    if s.band.take().is_some() {
                        s.redraw();
                    }
                });
            }
            WM_LBUTTONUP => {
                let (down, drew, button) = with(|s| (s.down.take().map(|d| d.0), s.band.take().is_some(), s.button.take())).unwrap_or_default();
                _ = ReleaseCapture();
                with(|s| {
                    if drew {
                        return s.chose();
                    }
                    let Some(i) = s.at(l) else { return };
                    if i >= s.things.len() {
                        return if button == Some(i) { s.press(i) };
                    }
                    // Let go on another thing than the one pressed: nothing was meant.
                    if down != Some(i) {
                        return;
                    }
                    s.choose(i, w.0 & 8 != 0, w.0 & 4 != 0);
                    // A press chooses; only the second one, right after it, opens. In the bin nothing does.
                    let path = s.things[i].1.clone();
                    let twice = s.tapped.take().is_some_and(|t| t.1 == path && ticks() - t.0 <= GetDoubleClickTime() as u64);
                    if w.0 & 12 == 0 && twice && s.folder != BIN {
                        _ = open(&path, "");
                        return s.hide();
                    }
                    s.tapped = (w.0 & 12 == 0).then(|| (ticks(), path));
                });
            }
            WM_RBUTTONUP => {
                with(|s| {
                    let Some(i) = s.at(l).filter(|i| *i < s.things.len()) else { return };
                    s.menu_for = Some(i);
                    if !s.chosen.contains(&s.things[i].1) {
                        s.choose(i, false, false);
                    }
                    use crate::menu::{line, rule};
                    let lines = if s.folder == BIN {
                        vec![line(1, 0xE7A7, &s.put_words()), rule(), line(7, 0xE74D, "Delete permanently")]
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
                        1 => return s.press(RESTORE),
                        5 | 7 => return s.press(DELETE),
                        2 => s.with_it(i).iter().for_each(|p| _ = open(p, "")),
                        3 => crate::find::show_in_folder(&path),
                        4 => return copy(&s.with_it(i)),
                        6 => properties(&path),
                        _ => return,
                    }
                    s.hide();
                });
            }
            WM_STATE => {
                with(|s| s.state());
            }
            _ => return crate::speak::other(hwnd, message, w, l),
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
        if crate::kept::does("recycle", "", paths) {
            return;
        }
        // Windows may ask something, and a large one takes its time: beside the drawing.
        let paths = paths.to_vec();
        std::thread::spawn(move || {
            let _com = Com::start();
            paths.iter().for_each(|p| _ = recycle(p));
        });
        return;
    }
    let others: Vec<String> = paths.iter().filter(|p| std::path::Path::new(p).parent().is_none_or(|parent| !parent.to_string_lossy().eq_ignore_ascii_case(folder))).cloned().collect();
    if crate::kept::does("move", folder, &others) {
        return;
    }
    let from: Vec<u16> = paths
        .iter()
        // Out of the bin only Windows' own way knows their real names.
        .filter(|p| note_of(p).is_none())
        .filter(|p| std::path::Path::new(p).parent().is_none_or(|parent| !parent.to_string_lossy().eq_ignore_ascii_case(folder)))
        .flat_map(|p| p.encode_utf16().chain([0]))
        .chain([0])
        .collect();
    if from.len() < 2 {
        return;
    }
    let to: Vec<u16> = folder.encode_utf16().chain([0, 0]).collect();
    std::thread::spawn(move || {
        let _com = Com::start();
        let mut how = SHFILEOPSTRUCTW { wFunc: FO_MOVE, pFrom: PCWSTR(from.as_ptr()), pTo: PCWSTR(to.as_ptr()), fFlags: (FOF_ALLOWUNDO.0 | FOF_NOCONFIRMMKDIR.0) as u16, ..Default::default() };
        unsafe { _ = SHFileOperationW(&mut how) };
    });
}

/// Moves a file or folder to the Recycle Bin of Windows, never deletes it for good: where there is no bin (another PC's
/// folder, a stick, a file too large for it) Windows asks first. It also says when a file is still in use.
fn recycle(path: &str) -> bool {
    // What lies in the bin stays as it is there.
    if note_of(path).is_some() {
        return false;
    }
    use windows::Win32::UI::Shell::*;
    let from: Vec<u16> = path.encode_utf16().chain([0, 0]).collect();
    let mut how = SHFILEOPSTRUCTW { wFunc: FO_DELETE, pFrom: PCWSTR(from.as_ptr()), fFlags: (FOF_ALLOWUNDO.0 | FOF_NOCONFIRMATION.0 | FOF_SILENT.0 | FOF_WANTNUKEWARNING.0) as u16, ..Default::default() };
    unsafe { SHFileOperationW(&mut how) == 0 && !how.fAnyOperationsAborted.as_bool() }
}

/// Puts the files on the clipboard, as File Explorer does on Ctrl+C.
fn copy(paths: &[String]) {
    use windows::Win32::System::DataExchange::*;
    use windows::Win32::System::Memory::*;
    let units: Vec<u16> = paths.iter().flat_map(|p| p.encode_utf16().chain([0])).chain([0]).collect();
    unsafe {
        if !crate::field::clipboard() {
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
        let theme = Settings::load().theme_of(crate::settings::PANELS);
        let Ok(canvas) = Canvas::new(hwnd, &theme) else { return };
        let stack = Stack { hwnd, canvas, look: Look::read(&theme), square: false, side: Side::Bottom, folder: String::new(), name: String::new(), things: Vec::new(), known: false, down: None, button: None, bitmaps: Vec::new(), turn: 0, hot: None, menu_for: None, born: 0, gone: 0, rest: (0, 0), sure: 0, sure_gone: 0, anchor: 0, tapped: None, band: None, done: None, said: 0, busy: false, leaving: Vec::new(), kept: 0, lines: HashMap::new(), carried: Vec::new(), source: String::new(), gap: None, into: None, want: None, spots: HashMap::new(), chosen: HashSet::new(), last: 0, all: Vec::new(), landing: None, ordered: false, lent: false, beside: 0, landed: false };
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
