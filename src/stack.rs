//! A folder on the dock, opened like a fan of cards: the newest things in it, each a press away, without opening a
//! window of the file manager first.
use crate::base::*;
use crate::look::*;
use crate::settings::Settings;
use std::cell::RefCell;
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

const COLUMNS: usize = 4;
const CELL: f32 = 104.;
const PAD: f32 = 14.;
const HEAD: f32 = 44.;

/// Which folder, and the place on the dock it rises from: the middle and the upper edge, in pixels of the screen.
pub struct About {
    pub folder: String,
    pub name: String,
    pub from: (i32, i32),
}

struct Stack {
    hwnd: HWND,
    canvas: Canvas,
    look: Look,
    square: bool,
    folder: String,
    name: String,
    /// Name, path and picture of each thing, newest first.
    things: Vec<(String, String, Picture)>,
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

/// The newest things of a folder, told to the panel as they are known: first their names, at once, then again each
/// time one more picture is ready. A picture that is slow to make (the first page of a PDF) is made last, and never
/// keeps the list itself from showing.
fn newest(folder: &str, tell: impl Fn(Vec<(String, String, Picture)>)) {
    let _com = Com::start();
    let mut things: Vec<(String, String, Picture)> = if folder == BIN {
        thrown().into_iter().take(COLUMNS * 3).map(|(_, was, held)| (was.rsplit('\\').next().unwrap_or(&was).to_string(), held, Picture::default())).collect()
    } else {
        let mut all: Vec<_> = std::fs::read_dir(folder).into_iter().flatten().flatten().filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f.file_name().to_string_lossy().to_string(), f.path().to_string_lossy().to_string()))).filter(|f| !f.1.starts_with('.') && f.1.to_lowercase() != "desktop.ini").collect();
        all.sort_by(|a, b| b.0.cmp(&a.0));
        all.into_iter().take(COLUMNS * 3).map(|(_, name, path)| (name, path, Picture::default())).collect()
    };
    tell(things.clone());
    let slow = |path: &str| path.to_lowercase().ends_with(".pdf");
    let mut order: Vec<usize> = (0..things.len()).collect();
    order.sort_by_key(|i| slow(&things[*i].1));
    for i in order {
        things[i].2 = crate::tasks::small(&things[i].1, 96);
        tell(things.clone());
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
        (self.born, self.gone) = (ticks(), 0);
        self.place(Some(about.from));
        let (window, turn) = (Win::of(self.hwnd), self.turn);
        std::thread::spawn(move || newest(&about.folder, |things| window.send(WM_READY, turn, things)));
        self.canvas.ready(self.look.sees());
        unsafe {
            _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            if !SetForegroundWindow(self.hwnd).as_bool() || GetForegroundWindow() != self.hwnd {
                let front = GetWindowThreadProcessId(GetForegroundWindow(), None);
                let own = GetCurrentThreadId();
                _ = AttachThreadInput(own, front, true);
                _ = BringWindowToTop(self.hwnd);
                _ = SetForegroundWindow(self.hwnd);
                _ = AttachThreadInput(own, front, false);
            }
            _ = SetFocus(Some(self.hwnd));
        }
        crate::beat::on(self.hwnd, 1);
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
            unsafe { _ = ShowWindow(self.hwnd, SW_HIDE) };
            return false;
        }
        if !self.canvas.flows(self.born, self.gone) {
            self.redraw();
        }
        self.gone > 0 || ticks() - self.born < 520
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
            n if n == usize::MAX - 1 => rect(w - PAD - 200., 9., w - PAD - 104., HEAD - 9.),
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
            self.canvas.text(&crate::words::file_name(&thing.0, 60), rect(PAD + 22. + named, 0., w - 130., HEAD), Font::Small, look.dim);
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
        if self.things.is_empty() {
            self.canvas.text_in(if bin { "The Recycle Bin is empty" } else { "This folder is empty" }, rect(0., HEAD, w, h - PAD), Font::Small, look.dim, Align::Center, false);
        } else if bin {
            self.canvas.text_in("Click an item to restore it", rect(0., h - PAD - 16., w, h - 8.), Font::Small, look.faint, Align::Center, false);
        }
        for i in 0..self.things.len() {
            // Each card comes a little after the one before it, from a little lower: like a fan that opens.
            let late = i as f32 * 22.;
            let come = if self.gone > 0 { 1. } else { crate::rules::ease(((ticks() - self.born) as f32 - crate::rules::GROW / 2. - late) / crate::rules::CONTENT) };
            let cell = self.cell(i);
            let cell = rect(cell.l, cell.t + (1. - come) * 14., cell.r, cell.b + (1. - come) * 14.);
            if self.hot == Some(i) {
                self.canvas.fill(cell.inset(3., 3.), look.hover, if self.square { 0. } else { crate::rules::ROW });
            }
            let size = 46.;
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
        (0..self.things.len()).find(|&i| self.cell(i).has(p))
    }

    fn state(&self) {
        let mut out = format!("visible {}\r\nfolder {}\r\nthings {}\r\n", self.visible() as u8, self.folder, self.things.len());
        for (i, t) in self.things.iter().enumerate() {
            let c = self.cell(i);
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
                let things = take::<Vec<(String, String, Picture)>>(l);
                with(|s| {
                    if w.0 == s.turn {
                        // Only a list of another length changes the panel's shape; a picture more is just drawn.
                        let other = s.things.len() != things.len() || s.things.iter().zip(things.iter()).any(|(a, b)| a.1 != b.1);
                        s.things = *things;
                        s.bitmaps = s.things.iter().map(|t| if t.2.pixels.is_empty() { None } else { s.canvas.bitmap(&t.2) }).collect();
                        if other {
                            s.born = ticks();
                            s.place(None);
                            crate::beat::on(s.hwnd, 1);
                        }
                        s.redraw();
                    }
                });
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
                if w.0 & 0xFFFF == 0 && String::from_utf16_lossy(&class[..n]) != "DocktMenu" && !CARRIED.load(std::sync::atomic::Ordering::Relaxed) {
                    with(|s| s.hide());
                }
                if w.0 & 0xFFFF != 0 {
                    // The keys, Escape among them, come here from now on.
                    _ = SetFocus(Some(hwnd));
                }
            }
            WM_KEYDOWN => {
                if VIRTUAL_KEY(w.0 as u16) == VK_ESCAPE {
                    with(|s| s.hide());
                }
            }
            WM_LBUTTONDOWN => {
                with(|s| {
                    let at = s.at(l);
                    s.down = at.filter(|i| *i < s.things.len()).map(|i| (i, (l.0 & 0xFFFF) as i16 as i32, (l.0 >> 16 & 0xFFFF) as i16 as i32));
                });
            }
            WM_DROPFILES => {
                // What is let go on the panel goes into its folder, or into the bin.
                use windows::Win32::UI::Shell::{DragFinish, DragQueryFileW, HDROP};
                let drop = HDROP(w.0 as *mut _);
                let mut paths = Vec::new();
                for i in 0..DragQueryFileW(drop, u32::MAX, None) {
                    let mut path = [0u16; 1024];
                    DragQueryFileW(drop, i, Some(&mut path));
                    paths.push(text(&path));
                }
                DragFinish(drop);
                if let Some(folder) = with(|s| s.folder.clone()) {
                    take_in(&folder, &paths);
                    with(|s| s.again());
                }
            }
            WM_MOUSEMOVE => {
                // A file pulled a little way is carried: to the bin, a folder of the dock, the desktop, a program.
                let pulled = with(|s| {
                    let (x, y) = ((l.0 & 0xFFFF) as i16 as i32, (l.0 >> 16 & 0xFFFF) as i16 as i32);
                    match s.down {
                        Some((i, fx, fy)) if w.0 & 1 != 0 && ((x - fx).abs() > 6 || (y - fy).abs() > 6) && s.folder != BIN => {
                            s.down = None;
                            s.things.get(i).map(|t| t.1.clone())
                        }
                        _ => None,
                    }
                })
                .flatten();
                if let Some(path) = pulled {
                    carry(hwnd, &path);
                    with(|s| s.again());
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
            WM_LBUTTONUP => {
                with(|s| {
                    s.down = None;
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

/// Moves a file or folder to the Recycle Bin of Windows, never deletes it for good.
/// A file is being carried out of the panel: it stays open meanwhile.
static CARRIED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Carries a file out of the panel the way Windows does it: its picture under the pointer, and whatever it is let
/// go on decides whether it is moved, copied or linked. Esc lets it fall back.
fn carry(hwnd: HWND, path: &str) {
    use windows::Win32::System::Com::IDataObject;
    use windows::Win32::System::Ole::*;
    use windows::Win32::UI::Shell::*;
    unsafe {
        _ = OleInitialize(None);
        let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(&h(path), None) else { return };
        let Ok(data) = item.BindToHandler::<_, IDataObject>(None, &BHID_DataObject) else { return };
        CARRIED.store(true, std::sync::atomic::Ordering::Relaxed);
        _ = SHDoDragDrop(Some(hwnd), &data, None, DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK);
        CARRIED.store(false, std::sync::atomic::Ordering::Relaxed);
    }
}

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

const WM_DROPFILES: u32 = 0x0233;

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
        windows::Win32::UI::Shell::DragAcceptFiles(hwnd, true);
        let theme = Settings::load().theme();
        let Ok(canvas) = Canvas::new(hwnd, &theme) else { return };
        let stack = Stack { hwnd, canvas, look: Look::read(&theme), square: false, folder: String::new(), name: String::new(), things: Vec::new(), down: None, bitmaps: Vec::new(), turn: 0, hot: None, menu_for: None, born: 0, gone: 0, rest: (0, 0), sure: 0 };
        THE.with(|s| *s.borrow_mut() = Some(stack));
    }
}

/// Opens the folder as a stack above its place on the dock, or closes it when it is the one that is open.
/// The panel stands open on this folder.
pub fn shows(folder: &str) -> bool {
    with(|s| s.visible() && s.gone == 0 && s.folder == folder).unwrap_or(false)
}

pub fn toggle(about: About) {
    unsafe {
        if let Ok(window) = FindWindowW(CLASS, None) {
            Win::of(window).send(WM_OPEN, 0, about);
        }
    }
}
