//! Alt+Tab: every open window as a card that shows the window as it is right now. Tab and Shift+Tab or the arrows move
//! along, a letter or two of a name narrow the cards down, and letting go of Alt goes to the chosen one.
//!
//! Windows shows every key to the watcher below before any program gets it. The watcher holds back Tab while Alt is
//! down, and the keys typed while the cards are open. When this program is not running, Alt+Tab is Windows' own again.
use crate::base::*;
use crate::look::*;
use crate::settings::Settings;
use crate::tasks;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

const CLASS: PCWSTR = w!("DocktSwitch");
const WM_STEP: u32 = WM_APP + 20;
const WM_KEY: u32 = WM_APP + 21;
const WM_DONE: u32 = WM_APP + 22;
const WM_ICON: u32 = WM_APP + 23;
/// Marks the keys this program presses itself.
const OURS: usize = 0x446F_636B;

const CARD: f32 = 208.;
const SHOT: f32 = 124.;
const NAME: f32 = 34.;
const PAD: f32 = 14.;
const GAP: f32 = 10.;

static ON: AtomicBool = AtomicBool::new(false);
static ALT: AtomicBool = AtomicBool::new(false);
static OPEN: AtomicBool = AtomicBool::new(false);
static WINDOW: AtomicIsize = AtomicIsize::new(0);
/// The Windows key, pressed alone, opens this program's search.
static WIN_ON: AtomicBool = AtomicBool::new(false);
static WIN: AtomicBool = AtomicBool::new(false);
static WIN_USED: AtomicBool = AtomicBool::new(false);

pub fn set_win(on: bool) {
    WIN_ON.store(on, Ordering::Relaxed);
}

pub fn set_on(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

fn tell(message: u32, w: usize) {
    unsafe { _ = PostMessageW(Some(HWND(WINDOW.load(Ordering::Relaxed) as *mut _)), message, WPARAM(w), LPARAM(0)) }
}

unsafe extern "system" fn watch(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if code == HC_ACTION as i32 && WIN_ON.load(Ordering::Relaxed) {
            let k = &*(l.0 as *const KBDLLHOOKSTRUCT);
            if k.dwExtraInfo != OURS {
                let down = matches!(w.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
                if k.vkCode == VK_LWIN.0 as u32 || k.vkCode == VK_RWIN.0 as u32 {
                    if down {
                        if !WIN.swap(true, Ordering::Relaxed) {
                            WIN_USED.store(false, Ordering::Relaxed);
                        }
                    } else if WIN.swap(false, Ordering::Relaxed) && !WIN_USED.load(Ordering::Relaxed) {
                        // Windows opens its Start when the key goes up with nothing in between. So a key that means
                        // nothing goes in between, and then the Windows key is let go by us.
                        let one = |key: u16, up| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(key), dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, dwExtraInfo: OURS, ..Default::default() } } };
                        SendInput(&[one(0xE8, false), one(0xE8, true), one(k.vkCode as u16, true)], size_of::<INPUT>() as i32);
                        crate::find::toggle();
                        return LRESULT(1);
                    }
                } else if down && WIN.load(Ordering::Relaxed) {
                    WIN_USED.store(true, Ordering::Relaxed);
                }
            }
        }
        if code == HC_ACTION as i32 && ON.load(Ordering::Relaxed) {
            let k = &*(l.0 as *const KBDLLHOOKSTRUCT);
            if k.dwExtraInfo != OURS {
                let down = matches!(w.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
                let key = VIRTUAL_KEY(k.vkCode as u16);
                if matches!(key, VK_LMENU | VK_RMENU | VK_MENU) {
                    ALT.store(down, Ordering::Relaxed);
                    if !down && OPEN.swap(false, Ordering::Relaxed) {
                        tell(WM_DONE, 1);
                    }
                } else if ALT.load(Ordering::Relaxed) && down {
                    let open = OPEN.load(Ordering::Relaxed);
                    let other = [VK_CONTROL, VK_LWIN, VK_RWIN].iter().any(|&m| GetAsyncKeyState(m.0 as i32) < 0);
                    if key == VK_TAB && !other {
                        if !OPEN.swap(true, Ordering::Relaxed) {
                            // Alt pressed and let go with nothing in between opens the menu of the program in front.
                            // A key that means nothing goes in between.
                            let one = |up| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(0xE8), dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, dwExtraInfo: OURS, ..Default::default() } } };
                            SendInput(&[one(false), one(true)], size_of::<INPUT>() as i32);
                        }
                        tell(WM_STEP, (GetAsyncKeyState(VK_SHIFT.0 as i32) < 0) as usize);
                        return LRESULT(1);
                    }
                    if open && !matches!(key, VK_SHIFT | VK_LSHIFT | VK_RSHIFT) {
                        if key == VK_ESCAPE {
                            OPEN.store(false, Ordering::Relaxed);
                            tell(WM_DONE, 0);
                        } else {
                            tell(WM_KEY, k.vkCode as usize);
                        }
                        return LRESULT(1);
                    }
                } else if ALT.load(Ordering::Relaxed) && OPEN.load(Ordering::Relaxed) && key == VK_TAB {
                    return LRESULT(1); // the letting go of a Tab that was held back
                }
            }
        }
        CallNextHookEx(None, code, w, l)
    }
}

struct Card {
    window: isize,
    title: String,
    path: String,
    lower: String,
}

struct Switch {
    hwnd: HWND,
    canvas: Canvas,
    look: Look,
    square: bool,
    all: Vec<Card>,
    shown: Vec<usize>,
    chosen: usize,
    typed: String,
    thumbs: Vec<isize>,
    pictures: HashMap<String, Picture>,
    icons: HashMap<String, ID2D1Bitmap>,
    zones: Vec<Rect>,
    columns: usize,
}

thread_local! {
    static THE: RefCell<Option<Switch>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Switch) -> R) -> Option<R> {
    THE.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(f)))
}

impl Switch {
    fn visible(&self) -> bool {
        unsafe { IsWindowVisible(self.hwnd).as_bool() }
    }

    fn drop_thumbs(&mut self) {
        for t in self.thumbs.drain(..) {
            unsafe { _ = DwmUnregisterThumbnail(t) }
        }
    }

    fn open(&mut self) {
        let settings = Settings::load();
        let theme = settings.theme();
        self.look = Look::read(&theme);
        self.square = theme.style == Style::Kashkool;
        _ = self.canvas.set_fonts(&theme);
        self.all = tasks::open_windows().into_iter().map(|(window, title, program, path)| Card { window, lower: format!("{} {}", title.to_lowercase(), program.to_lowercase()), title, path }).collect();
        self.typed.clear();
        self.filter();
        // The window before this one is one press away.
        self.chosen = if self.shown.len() > 1 { 1 } else { 0 };
        let size = (32. * self.canvas.scale()).round() as i32;
        let wanted: Vec<String> = self.all.iter().map(|c| c.path.clone()).filter(|p| !self.pictures.contains_key(p)).collect();
        for p in &wanted {
            self.pictures.insert(p.clone(), Picture::default());
        }
        tasks::want_icons(Win::of(self.hwnd), WM_ICON, wanted, size);
    }

    fn filter(&mut self) {
        let words: Vec<&str> = self.typed.split_whitespace().collect();
        self.shown = (0..self.all.len()).filter(|&i| words.iter().all(|w| self.all[i].lower.contains(w))).collect();
        self.chosen = 0;
        self.lay_out();
    }

    /// Sizes the window for the cards there are and puts the live pictures in their places.
    fn lay_out(&mut self) {
        self.drop_thumbs();
        unsafe {
            let scale = self.canvas.scale();
            let (wide, tall) = (GetSystemMetrics(SM_CXSCREEN) as f32 / scale, GetSystemMetrics(SM_CYSCREEN) as f32 / scale);
            let most = (((wide - 80. - 2. * PAD + GAP) / (CARD + GAP)) as usize).clamp(1, 7);
            let count = self.shown.len().max(1);
            self.columns = count.min(most);
            let rows = count.div_ceil(self.columns).min((((tall - 160.) / (SHOT + NAME + GAP)) as usize).max(1));
            let head = if self.typed.is_empty() { 0. } else { 34. };
            let w = 2. * PAD + self.columns as f32 * (CARD + GAP) - GAP;
            let h = 2. * PAD + head + rows as f32 * (SHOT + NAME + GAP) - GAP;
            let (pw, ph) = ((w * scale) as i32, (h * scale) as i32);
            let (x, y) = ((GetSystemMetrics(SM_CXSCREEN) - pw) / 2, (GetSystemMetrics(SM_CYSCREEN) - ph) / 2);
            _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), x, y, pw, ph, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            self.canvas.resize();
            self.zones.clear();
            for (n, &i) in self.shown.iter().enumerate().take(rows * self.columns) {
                let (col, row) = (n % self.columns, n / self.columns);
                let l = PAD + col as f32 * (CARD + GAP);
                let t = PAD + head + row as f32 * (SHOT + NAME + GAP);
                self.zones.push(rect(l, t, l + CARD, t + SHOT + NAME));
                let source = HWND(self.all[i].window as *mut _);
                if IsIconic(source).as_bool() {
                    self.thumbs.push(0);
                    continue;
                }
                let Ok(thumb) = DwmRegisterThumbnail(self.hwnd, source) else {
                    self.thumbs.push(0);
                    continue;
                };
                let size = DwmQueryThumbnailSourceSize(thumb).unwrap_or_default();
                let (sw, sh) = (size.cx.max(1) as f32, size.cy.max(1) as f32);
                let room = rect(l + 8., t + 8., l + CARD - 8., t + SHOT - 2.);
                let part = (room.w() / sw).min(room.h() / sh).min(1. / scale); // never larger than the window is
                let (tw, th) = (sw * part, sh * part);
                let (cx, cy) = ((room.l + room.r) / 2., (room.t + room.b) / 2.);
                let about = DWM_THUMBNAIL_PROPERTIES {
                    dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY | DWM_TNP_SOURCECLIENTAREAONLY,
                    rcDestination: RECT { left: ((cx - tw / 2.) * scale) as i32, top: ((cy - th / 2.) * scale) as i32, right: ((cx + tw / 2.) * scale) as i32, bottom: ((cy + th / 2.) * scale) as i32 },
                    opacity: 255,
                    fVisible: true.into(),
                    fSourceClientAreaOnly: false.into(),
                    ..Default::default()
                };
                _ = DwmUpdateThumbnailProperties(thumb, &about);
                self.thumbs.push(thumb);
            }
            _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    fn close(&mut self, go: bool) {
        let target = self.shown.get(self.chosen).map(|&i| self.all[i].window);
        self.drop_thumbs();
        unsafe { _ = ShowWindow(self.hwnd, SW_HIDE) }
        if go && let Some(window) = target {
            tasks::show(window);
        }
    }

    fn step(&mut self, by: i32) {
        let n = self.shown.len() as i32;
        if n > 0 {
            self.chosen = (self.chosen as i32 + by).rem_euclid(n) as usize;
            unsafe { _ = InvalidateRect(Some(self.hwnd), None, false) }
        }
    }

    fn key(&mut self, key: u32) {
        let columns = self.columns.max(1) as i32;
        match VIRTUAL_KEY(key as u16) {
            VK_RIGHT => self.step(1),
            VK_LEFT => self.step(-1),
            VK_DOWN => self.step(columns),
            VK_UP => self.step(-columns),
            VK_BACK => {
                self.typed.pop();
                self.filter();
            }
            VK_SPACE => {
                self.typed.push(' ');
                self.filter();
            }
            _ if (0x30..=0x39).contains(&key) || (0x41..=0x5A).contains(&key) => {
                self.typed.push((key as u8 as char).to_ascii_lowercase());
                self.filter();
            }
            _ => {}
        }
    }

    fn paint(&mut self) {
        if !self.canvas.begin(rgb(0, 0.)) {
            return;
        }
        if self.canvas.lost.replace(false) {
            self.icons.clear();
        }
        let mut client = RECT::default();
        unsafe { _ = GetClientRect(self.hwnd, &mut client) }
        let scale = self.canvas.scale();
        let (look, c) = (self.look, &self.canvas);
        let whole = rect(0., 0., client.right as f32 / scale, client.bottom as f32 / scale);
        let round = if self.square { 0. } else { 16. };
        c.fill(whole, alpha(look.card, 0.96), round);
        c.stroke(whole, if self.square { look.text } else { look.line }, round, if self.square { 1.5 } else { 1. });
        if !self.typed.is_empty() {
            c.icon(glyph::SEARCH, rect(PAD, PAD - 4., PAD + 24., PAD + 24.), 14., look.dim);
            c.text(&self.typed, rect(PAD + 30., PAD - 4., whole.r - PAD, PAD + 24.), Font::Strong, look.text);
        }
        if self.shown.is_empty() {
            c.text_in("No window with that name", whole.inset(PAD, PAD + 20.), Font::Body, look.dim, Align::Center, false);
        }
        for (n, zone) in self.zones.clone().iter().enumerate() {
            let card = &self.all[self.shown[n]];
            let round = if self.square { 0. } else { 10. };
            if n == self.chosen {
                self.canvas.fill(*zone, look.selected, round);
                self.canvas.stroke(*zone, look.accent, round, 2.);
            }
            let path = card.path.clone();
            if !self.icons.contains_key(&path)
                && let Some(made) = self.pictures.get(&path).filter(|p| !p.pixels.is_empty()).and_then(|p| self.canvas.bitmap(p))
            {
                self.icons.insert(path.clone(), made);
            }
            let icon = self.icons.get(&path);
            let line = rect(zone.l + 10., zone.b - NAME, zone.r - 10., zone.b - 2.);
            if let Some(icon) = icon {
                self.canvas.image(icon, rect(line.l, (line.t + line.b) / 2. - 9., line.l + 18., (line.t + line.b) / 2. + 9.), 1.);
            }
            self.canvas.text(&card.title, rect(line.l + 26., line.t, line.r, line.b), Font::Small, if n == self.chosen { look.text } else { look.dim });
            // A window that is put down has no picture of itself. Its sign stands in.
            if self.thumbs.get(n).is_none_or(|&t| t == 0) {
                let (cx, cy) = ((zone.l + zone.r) / 2., zone.t + SHOT / 2. + 2.);
                self.canvas.fill(rect(zone.l + 8., zone.t + 8., zone.r - 8., zone.t + SHOT - 2.), look.hover, if self.square { 0. } else { 6. });
                if let Some(icon) = icon {
                    self.canvas.image(icon, rect(cx - 20., cy - 20., cx + 20., cy + 20.), 1.);
                }
            }
        }
        self.canvas.end();
    }
}

unsafe extern "system" fn handle(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_PAINT => {
                with(|s| s.paint());
                _ = ValidateRect(Some(hwnd), None);
            }
            WM_STEP => {
                with(|s| {
                    if s.visible() {
                        s.step(if w.0 == 1 { -1 } else { 1 });
                    } else {
                        s.open();
                        if w.0 == 1 {
                            s.step(-2);
                        }
                    }
                });
            }
            WM_KEY => {
                with(|s| {
                    if w.0 as u16 == VK_RETURN.0 {
                        OPEN.store(false, Ordering::Relaxed);
                        s.close(true);
                    } else {
                        s.key(w.0 as u32);
                    }
                });
            }
            WM_DONE => {
                with(|s| {
                    if s.visible() {
                        s.close(w.0 == 1);
                    }
                });
            }
            WM_ICON => {
                let picture = take::<Picture>(l);
                with(|s| {
                    s.pictures.insert(picture.key.clone(), *picture);
                    _ = InvalidateRect(Some(hwnd), None, false);
                });
            }
            WM_LBUTTONUP => {
                with(|s| {
                    let scale = s.canvas.scale();
                    let p = dot((l.0 & 0xFFFF) as i16 as f32 / scale, (l.0 >> 16 & 0xFFFF) as i16 as f32 / scale);
                    if let Some(n) = s.zones.iter().position(|z| z.has(p)) {
                        s.chosen = n;
                        OPEN.store(false, Ordering::Relaxed);
                        s.close(true);
                    }
                });
            }
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            _ => return DefWindowProcW(hwnd, message, w, l),
        }
        LRESULT(0)
    }
}

/// Makes the hidden window for the cards and starts watching the keys. On the thread that handles the messages.
pub fn start(on: bool) {
    unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let class = WNDCLASSW { lpfnWndProc: Some(handle), hInstance: instance.into(), lpszClassName: CLASS, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() };
        RegisterClassW(&class);
        let style = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP;
        let Ok(hwnd) = CreateWindowExW(style, CLASS, &h(crate::NAME), WS_POPUP, 0, 0, 100, 100, None, None, Some(instance.into()), None) else { return };
        let theme = Settings::load().theme();
        let Ok(canvas) = Canvas::new(hwnd, &theme) else { return };
        let switch = Switch { hwnd, canvas, look: Look::read(&theme), square: false, all: Vec::new(), shown: Vec::new(), chosen: 0, typed: String::new(), thumbs: Vec::new(), pictures: HashMap::new(), icons: HashMap::new(), zones: Vec::new(), columns: 1 };
        THE.with(|s| *s.borrow_mut() = Some(switch));
        WINDOW.store(hwnd.0 as isize, Ordering::Relaxed);
        set_on(on);
        _ = SetWindowsHookExW(WH_KEYBOARD_LL, Some(watch), Some(instance.into()), 0);
    }
}
