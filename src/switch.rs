//! Alt+Tab: every open window as a card that shows the window as it is right now. Tab and Shift+Tab or the arrows move
//! along, a letter or two of a name narrow the cards down, and letting go of Alt goes to the chosen one.
//!
//! Windows shows every key to the watcher below before any program gets it. The watcher holds back Tab while Alt is
//! down, and the keys typed while the cards are open. When this program is not running, Alt+Tab is Windows' own again.
use crate::base::*;
use crate::look::*;
use crate::rules;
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

/// A card from the top: a strip with its number and its cross, the live picture, then two lines of names.
const HEAD: f32 = 24.;
const NAME: f32 = 46.;
/// The line at the foot: what is typed, and what the keys do.
const FOOT: f32 = 36.;
const PAD: f32 = rules::PAD;
const GAP: f32 = rules::GAP;
/// How much of a card that is not the chosen one is there.
const DIM: f32 = 0.5;
/// What the keys do, as the foot says it.
const HINTS: [(&str, &str); 4] = [("Tab", "next"), ("1 \u{2013} 9", "jump"), ("Del", "close"), ("Esc", "cancel")];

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

/// The window in front when the Windows key went down: if another is in front when it goes up, a shortcut opened it.
static FRONT: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

unsafe extern "system" fn watch(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if code == HC_ACTION as i32 && WIN_ON.load(Ordering::Relaxed) {
            let k = &*(l.0 as *const KBDLLHOOKSTRUCT);
            // The key that means nothing, from whomever it comes (also from our other tools, which mark theirs as we
            // mark ours): another program took a key together with the Windows key, so it was not pressed alone.
            if k.vkCode == 0xE8 && WIN.load(Ordering::Relaxed) {
                WIN_USED.store(true, Ordering::Relaxed);
            }
            if k.dwExtraInfo != OURS {
                let down = matches!(w.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
                if k.vkCode == VK_LWIN.0 as u32 || k.vkCode == VK_RWIN.0 as u32 {
                    if down {
                        // A press is new when the key was up until now. What was believed does not count: the lock
                        // screen and questions of Windows take the letting go of a key away from this program.
                        let was_down = GetAsyncKeyState(VK_LWIN.0 as i32) < 0 || GetAsyncKeyState(VK_RWIN.0 as i32) < 0;
                        if !WIN.swap(true, Ordering::Relaxed) || !was_down {
                            WIN_USED.store(false, Ordering::Relaxed);
                            FRONT.store(GetForegroundWindow().0 as isize, Ordering::Relaxed);
                        }
                    } else if WIN.swap(false, Ordering::Relaxed) && !WIN_USED.load(Ordering::Relaxed) && FRONT.load(Ordering::Relaxed) == GetForegroundWindow().0 as isize {
                        // Windows opens its Start when the key goes up with nothing in between. So a key that means
                        // nothing goes in between, and then the Windows key is let go by us.
                        let one = |key: u16, up| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(key), dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, dwExtraInfo: OURS, ..Default::default() } } };
                        SendInput(&[one(0xE8, false), one(0xE8, true), one(k.vkCode as u16, true)], size_of::<INPUT>() as i32);
                        crate::find::toggle();
                        return LRESULT(1);
                    }
                } else if down && WIN.load(Ordering::Relaxed) && GetAsyncKeyState(VK_LWIN.0 as i32) >= 0 && GetAsyncKeyState(VK_RWIN.0 as i32) >= 0 {
                    // The Windows key was let go where this program could not see it.
                    WIN.store(false, Ordering::Relaxed);
                } else if down && WIN.load(Ordering::Relaxed) {
                    WIN_USED.store(true, Ordering::Relaxed);
                    // The shortcuts of Windows for things this program has its own of: quick controls (A), the day
                    // and its notifications (N), the search (Q). With Shift, Ctrl or Alt they stay as they are.
                    let more = [VK_SHIFT, VK_CONTROL, VK_MENU].iter().any(|&m| GetAsyncKeyState(m.0 as i32) < 0);
                    let ours = match k.vkCode as u8 {
                        b'A' => Some(0),
                        b'N' => Some(1),
                        // Windows+S is left alone: Typt may hold it.
                        b'Q' => Some(9),
                        _ => None,
                    };
                    if let Some(which) = ours.filter(|_| !more) {
                        // A key held down says itself again and again: only its first time counts.
                        static HELD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
                        static SINCE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
                        let again = HELD.swap(k.vkCode, Ordering::Relaxed) == k.vkCode && k.time.wrapping_sub(SINCE.load(Ordering::Relaxed)) < 600;
                        SINCE.store(k.time, Ordering::Relaxed);
                        if again {
                            return LRESULT(1);
                        }
                        // A key that means nothing goes in between, so that Windows does not open its Start when the
                        // Windows key is let go.
                        let one = |up| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(0xE8), dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, dwExtraInfo: OURS, ..Default::default() } } };
                        SendInput(&[one(false), one(true)], size_of::<INPUT>() as i32);
                        if which == 9 { crate::find::toggle() } else { crate::sheet::toggle(which) }
                        return LRESULT(1);
                    }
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
                } else if (ALT.load(Ordering::Relaxed) || GetAsyncKeyState(VK_MENU.0 as i32) < 0) && down {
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
    program: String,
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
    /// Where the frame of the chosen card is right now: it glides to the chosen one.
    glide: Option<[f32; 4]>,
    glide_at: u64,
    typed: String,
    thumbs: Vec<isize>,
    pictures: HashMap<String, Picture>,
    icons: HashMap<String, ID2D1Bitmap>,
    zones: Vec<Rect>,
    columns: usize,
    /// How wide a card is and how tall its picture: as big as the screen lets them be for the windows there are.
    card: f32,
    shot: f32,
    /// The bar is at the top: the cards hang under it and grow out of it downwards.
    top: bool,
    /// When the cards came, and when they began to go (0: they stay).
    born: u64,
    gone: u64,
    /// How bright each card is right now, and what Windows was last told about its live picture.
    bright: Vec<f32>,
    told: Vec<u8>,
    bright_at: u64,
    /// The card under the mouse.
    hot: Option<usize>,
}

thread_local! {
    static THE: RefCell<Option<Switch>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Switch) -> R) -> Option<R> {
    THE.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(f)))
}

impl Switch {
    fn visible(&self) -> bool {
        self.gone == 0 && unsafe { IsWindowVisible(self.hwnd).as_bool() }
    }

    fn drop_thumbs(&mut self) {
        for t in self.thumbs.drain(..) {
            unsafe { _ = DwmUnregisterThumbnail(t) }
        }
    }

    fn open(&mut self) {
        crate::dock::calm();
        crate::bar::calm();
        let settings = Settings::load();
        let theme = settings.theme();
        self.look = Look::read(&theme);
        self.square = theme.style == Style::Kashkool;
        self.top = settings.top;
        (self.born, self.gone, self.hot) = (ticks(), 0, None);
        _ = self.canvas.set_fonts(&theme);
        self.all = tasks::open_windows().into_iter().map(|(window, title, program, path)| Card { window, lower: format!("{} {}", title.to_lowercase(), program.to_lowercase()), title, program, path }).collect();
        self.typed.clear();
        self.filter();
        // The window before this one is one press away.
        self.chosen = if self.shown.len() > 1 { 1 } else { 0 };
        self.glide = None;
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
        self.glide = None;
        self.lay_out();
    }

    /// Sizes the window for the cards there are and puts the live pictures in their places: one row by the bar while
    /// the windows fit in it, rows that share the screen when there are too many.
    fn lay_out(&mut self) {
        self.drop_thumbs();
        unsafe {
            let scale = self.canvas.scale();
            let mut area = RECT::default();
            _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut area as *mut _ as *mut _), Default::default());
            if area.right <= area.left || area.bottom <= area.top {
                area = RECT { left: 0, top: 0, right: GetSystemMetrics(SM_CXSCREEN), bottom: GetSystemMetrics(SM_CYSCREEN) };
            }
            let (wide, tall) = ((area.right - area.left) as f32 / scale, (area.bottom - area.top) as f32 / scale);
            let count = self.shown.len().max(1);
            // On a very wide screen it stays within an easy glance, not spread from end to end.
            let (room_w, room_h) = ((wide * 0.94).min(2200.) - 2. * PAD, tall * 0.84 - 2. * PAD - FOOT);
            let high = |card: f32| HEAD + card * 0.6 + NAME;
            // One row, as big as it lets the pictures be. Only when they would get too small do they share rows.
            let row = ((room_w + GAP) / count as f32 - GAP).min(440.).min((room_h - HEAD - NAME) / 0.6);
            let mut best = (count, row);
            if row < 200. {
                best = (count.min(8), 0.);
                for columns in 1..=count.min(8) {
                    let rows = count.div_ceil(columns) as f32;
                    let by_width = (room_w + GAP) / columns as f32 - GAP;
                    let by_height = ((room_h + GAP) / rows - GAP - HEAD - NAME) / 0.6;
                    let card = by_width.min(by_height).min(440.);
                    if card > best.1 + 1. {
                        best = (columns, card);
                    }
                }
            }
            self.columns = best.0;
            self.card = best.1.max(190.).min(room_w);
            self.shot = self.card * 0.6;
            let (card, shot) = (self.card, self.shot);
            let rows = count.div_ceil(self.columns).min((((room_h + GAP) / (high(card) + GAP)) as usize).max(1));
            let w = (2. * PAD + self.columns as f32 * (card + GAP) - GAP).max(360.);
            let h = PAD + rows as f32 * (high(card) + GAP) - GAP + FOOT + PAD / 2.;
            let (pw, ph) = ((w * scale) as i32, (h * scale) as i32);
            let away = (GAP * scale) as i32;
            let x = area.left + (area.right - area.left - pw) / 2;
            // In the middle of the screen, where the eyes are.
            let _ = away;
            let y = area.top + (area.bottom - area.top - ph) / 2;
            if !IsWindowVisible(self.hwnd).as_bool() {
                _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), x, y, pw, ph, SWP_NOACTIVATE);
                self.canvas.ready(self.look.back == 7);
            }
            _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), x, y, pw, ph, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            self.canvas.resize();
            self.zones.clear();
            let first = (w - (self.columns as f32 * (card + GAP) - GAP)) / 2.;
            for (n, &i) in self.shown.iter().enumerate().take(rows * self.columns) {
                let (col, row) = (n % self.columns, n / self.columns);
                let l = first + col as f32 * (card + GAP);
                let t = PAD + row as f32 * (high(card) + GAP);
                self.zones.push(rect(l, t, l + card, t + high(card)));
                let source = HWND(self.all[i].window as *mut _);
                // A window that is put down keeps the picture Windows drew of it last. It comes into sight with its card.
                self.canvas.mirror(crate::words::arabic(), w);
                self.thumbs.push(crate::peek::filling(self.hwnd, source.0 as isize, self.canvas.flip(rect(l + 8., t + HEAD, l + card - 8., t + HEAD + shot - 2.)), scale, 0));
            }
            self.bright = vec![0.; self.zones.len()];
            self.told = vec![0; self.zones.len()];
            crate::beat::on(self.hwnd, 9);
            _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    fn close(&mut self, go: bool) {
        let target = self.shown.get(self.chosen).map(|&i| self.all[i].window);
        // The window comes first and at once. The cards fade away after it, on their own time.
        if go && let Some(window) = target {
            tasks::show(window);
        }
        self.gone = ticks();
        crate::beat::on(self.hwnd, 9);
        unsafe { _ = InvalidateRect(Some(self.hwnd), None, false) }
    }

    /// The cards are gone: nothing of them is left on the screen.
    fn put_away(&mut self) {
        self.drop_thumbs();
        self.gone = 0;
        crate::beat::off(self.hwnd, 9);
        unsafe { _ = ShowWindow(self.hwnd, SW_HIDE) }
    }

    /// Closes the window of a card. The cards stay, without it.
    fn shut(&mut self, n: usize) {
        let Some(&i) = self.shown.get(n) else { return };
        unsafe { _ = PostMessageW(Some(HWND(self.all[i].window as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0)) }
        self.all.remove(i);
        let chosen = self.chosen;
        self.filter();
        self.chosen = chosen.min(self.shown.len().saturating_sub(1));
        if self.all.is_empty() {
            OPEN.store(false, Ordering::Relaxed);
            self.close(false);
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
            VK_DELETE => self.shut(self.chosen),
            // A number goes straight to that window, as long as no name is being typed.
            _ if (0x31..=0x39).contains(&key) && self.typed.is_empty() => {
                if (key - 0x31) < self.zones.len() as u32 {
                    self.chosen = (key - 0x31) as usize;
                    OPEN.store(false, Ordering::Relaxed);
                    self.close(true);
                }
            }
            _ if (0x30..=0x39).contains(&key) || (0x41..=0x5A).contains(&key) => {
                self.typed.push((key as u8 as char).to_ascii_lowercase());
                self.filter();
            }
            _ => {}
        }
    }

    fn paint(&mut self) {
        let now = ticks();
        let since = now.saturating_sub(self.born);
        // How much of the whole is there: it grows out of the bar, and goes quicker than it came.
        // This one is used many times a minute, so it is quicker than the other surfaces: there in a twelfth of a second,
        // gone in less.
        let there = if self.gone > 0 { 1. - rules::ease(now.saturating_sub(self.gone) as f32 / 70.) } else { rules::ease(since as f32 / 80.) };
        if self.gone > 0 && there <= 0. {
            self.put_away();
            return;
        }
        self.canvas.grow_mid(there);
        if !self.canvas.begin(rgb(0, 0.)) {
            return;
        }
        if self.canvas.lost.replace(false) {
            self.icons.clear();
        }
        let mut client = RECT::default();
        unsafe { _ = GetClientRect(self.hwnd, &mut client) }
        let scale = self.canvas.scale();
        let look = self.look;
        let shot = self.shot;
        let whole = rect(0., 0., client.right as f32 / scale, client.bottom as f32 / scale);
        self.canvas.mirror(crate::words::arabic(), whole.r);
        self.canvas.veil(there);
        let round = |r: f32| if self.square { 0. } else { r };
        self.canvas.surface(whole, round(rules::PANEL), &look);
        let mut moving = self.gone > 0 || there < 1.;
        if self.shown.is_empty() {
            self.canvas.text_in("No matching windows", rect(0., 0., whole.r, whole.b - FOOT), Font::Body, look.dim, Align::Center, false);
        }
        // The frame of the chosen card glides from the one before: quick at first, soft at the end.
        let passed = now.saturating_sub(self.glide_at).min(100) as f32;
        self.glide_at = now;
        if let Some(aim) = self.zones.get(self.chosen).map(|z| [z.l, z.t, z.r, z.b]) {
            let mut at = self.glide.unwrap_or(aim);
            let mut far = 0f32;
            for k in 0..4 {
                at[k] = rules::follow(at[k], aim[k], passed * 2.4);
                far = far.max((aim[k] - at[k]).abs());
            }
            if far < 0.4 {
                at = aim;
            } else {
                moving = true;
            }
            self.glide = Some(at);
            let (frame, much) = (rect(at[0], at[1], at[2], at[3]), rules::ease(since as f32 / 70.));
            self.canvas.fill(frame, alpha(look.selected, look.selected.a * much), round(rules::CARD));
            self.canvas.stroke(frame.inset(1., 1.), alpha(look.text, 0.7 * much), round(rules::CARD - 1.), 1.5);
        }
        let passed = now.saturating_sub(self.bright_at).min(100) as f32;
        self.bright_at = now;
        for (n, zone) in self.zones.clone().iter().enumerate() {
            let card = &self.all[self.shown[n]];
            let (path, title, program) = (card.path.clone(), card.title.clone(), card.program.clone());
            if !self.icons.contains_key(&path)
                && let Some(made) = self.pictures.get(&path).filter(|p| !p.pixels.is_empty()).and_then(|p| self.canvas.bitmap(p))
            {
                self.icons.insert(path.clone(), made);
            }
            // The cards come together and at once, and all but the chosen one stay dimmed.
            let come = rules::ease(since as f32 / 70.);
            let aim = if n == self.chosen { 1. } else { DIM };
            let mut bright = rules::follow(self.bright.get(n).copied().unwrap_or(aim), aim, passed * 2.4);
            if (bright - aim).abs() < 0.01 {
                bright = aim;
            } else {
                moving = true;
            }
            if come < 1. {
                moving = true;
            }
            if let Some(b) = self.bright.get_mut(n) {
                *b = bright;
            }
            let much = come * bright;
            // The live picture is drawn by Windows on top of this window, so it is told how much of it to show.
            let tell = (much * there.clamp(0., 1.) * 255.) as u8;
            if let (Some(&thumb), Some(told)) = (self.thumbs.get(n), self.told.get_mut(n))
                && thumb != 0
                && *told != tell
            {
                *told = tell;
                let about = DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_OPACITY, opacity: tell, ..Default::default() };
                unsafe { _ = DwmUpdateThumbnailProperties(thumb, &about) }
            }
            let ink = |part: f32| alpha(look.text, part * much);
            // The strip on top: the number that jumps to it, and the cross that closes it.
            if n < 9 {
                let badge = rect(zone.l + 8., zone.t + 4., zone.l + 26., zone.t + HEAD - 3.);
                self.canvas.fill(badge, ink(0.12), round(rules::CHIP));
                self.canvas.text_in(&(n + 1).to_string(), badge, Font::Small, ink(0.9), Align::Center, false);
            }
            if self.hot == Some(n) || n == self.chosen {
                let cross = rect(zone.r - 26., zone.t + 4., zone.r - 8., zone.t + HEAD - 3.);
                if self.hot == Some(n) {
                    self.canvas.fill(cross, ink(0.12), round(rules::CHIP));
                }
                self.canvas.icon(glyph::CLOSE, cross, 9., ink(if self.hot == Some(n) { 0.9 } else { rules::LABEL }));
            }
            let icon = self.icons.get(&path);
            let line = rect(zone.l + 10., zone.b - NAME + 4., zone.r - 10., zone.b - 6.);
            let middle = (line.t + line.b) / 2.;
            if let Some(icon) = icon {
                self.canvas.image(icon, rect(line.l, middle - 10., line.l + 20., middle + 10.), much);
            }
            self.canvas.text(&title, rect(line.l + 28., line.t, line.r, middle), Font::Small, ink(1.));
            self.canvas.text(&program, rect(line.l + 28., middle, line.r, line.b), Font::Small, ink(rules::SECOND));
            // Where Windows has no picture of a window, its sign stands in.
            if self.thumbs.get(n).is_none_or(|&t| t == 0) {
                let (cx, cy) = ((zone.l + zone.r) / 2., zone.t + HEAD + shot / 2. - 1.);
                self.canvas.fill(rect(zone.l + 8., zone.t + HEAD, zone.r - 8., zone.t + HEAD + shot - 2.), ink(0.06), round(rules::ROW));
                if let Some(icon) = icon {
                    self.canvas.image(icon, rect(cx - 28., cy - 28., cx + 28., cy + 28.), much);
                }
            }
        }
        self.foot(rect(PAD, whole.b - FOOT - PAD / 4., whole.r - PAD, whole.b - PAD / 4.), rules::ease(since as f32 / 70.));
        self.canvas.end();
        if moving {
            crate::beat::on(self.hwnd, 9);
        } else {
            crate::beat::off(self.hwnd, 9);
        }
    }

    /// The line at the foot: what is typed to find a window, and at the other end what the keys do.
    fn foot(&self, r: Rect, much: f32) {
        let (look, c) = (self.look, &self.canvas);
        let round = if self.square { 0. } else { rules::CHIP };
        let middle = (r.t + r.b) / 2.;
        // The hints, from the far end inwards. They give way when the line is too short for them.
        let mut right = r.r;
        let needed: f32 = HINTS.iter().map(|(key, word)| c.measure(key, Font::Small) + c.measure(word, Font::Small) + 30.).sum();
        if needed + 190. < r.w() {
            for (key, word) in HINTS.iter().rev() {
                let (key_w, word_w) = (c.measure(key, Font::Small) + 12., c.measure(word, Font::Small));
                c.text_in(word, rect(right - word_w - 2., r.t, right, r.b), Font::Small, alpha(look.text, rules::LABEL * much), Align::Right, false);
                let chip = rect(right - word_w - 8. - key_w, middle - 10., right - word_w - 8., middle + 10.);
                c.fill(chip, alpha(look.text, 0.1 * much), round);
                c.text_in(key, chip, Font::Small, alpha(look.text, rules::SECOND * much), Align::Center, false);
                right = chip.l - 12.;
            }
        }
        c.icon(glyph::SEARCH, rect(r.l, r.t, r.l + 20., r.b), 12., alpha(look.text, rules::LABEL * much));
        let words = rect(r.l + 26., r.t, right - 8., r.b);
        if self.typed.is_empty() {
            c.text("Type to search windows", words, Font::Small, alpha(look.text, rules::LABEL * much));
        } else {
            c.text(&self.typed, words, Font::Strong, alpha(look.text, much));
        }
    }

    /// The card at this place of the window, and whether it is its cross that lies there.
    fn at(&self, p: Dot) -> Option<(usize, bool)> {
        let n = self.zones.iter().position(|z| z.has(p))?;
        let z = self.zones[n];
        Some((n, rect(z.r - 30., z.t, z.r, z.t + HEAD).has(p)))
    }
}

unsafe extern "system" fn handle(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_INPUT => {
                use windows::Win32::UI::Input::*;
                let mut raw = RAWINPUT::default();
                let mut size = size_of::<RAWINPUT>() as u32;
                if GetRawInputData(HRAWINPUT(l.0 as *mut _), RID_INPUT, Some(&mut raw as *mut _ as *mut _), &mut size, size_of::<RAWINPUTHEADER>() as u32) as i32 > 0 && raw.header.dwType == RIM_TYPEKEYBOARD.0 {
                    let key = raw.data.keyboard;
                    let other = ![VK_LWIN.0, VK_RWIN.0, 0xE8, 0xFF].contains(&key.VKey);
                    if other && key.Flags & 1 == 0 && WIN.load(Ordering::Relaxed) {
                        WIN_USED.store(true, Ordering::Relaxed);
                    }
                }
                return DefWindowProcW(hwnd, message, w, l);
            }
            WM_PAINT => {
                with(|s| s.paint());
                _ = ValidateRect(Some(hwnd), None);
            }
            WM_TIMER if w.0 == 9 => {
                if IsWindowVisible(hwnd).as_bool() {
                    _ = InvalidateRect(Some(hwnd), None, false);
                    _ = UpdateWindow(hwnd);
                } else {
                    crate::beat::off(hwnd, 9);
                }
            }
            WM_MOUSEMOVE => {
                with(|s| {
                    let scale = s.canvas.scale();
                    let p = dot(s.canvas.flip_x((l.0 & 0xFFFF) as i16 as f32 / scale), (l.0 >> 16 & 0xFFFF) as i16 as f32 / scale);
                    let hot = s.at(p).map(|(n, _)| n);
                    if hot != s.hot {
                        s.hot = hot;
                        _ = InvalidateRect(Some(hwnd), None, false);
                    }
                });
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
                    let p = dot(s.canvas.flip_x((l.0 & 0xFFFF) as i16 as f32 / scale), (l.0 >> 16 & 0xFFFF) as i16 as f32 / scale);
                    match s.at(p) {
                        Some((n, true)) => s.shut(n),
                        Some((n, false)) if s.gone == 0 => {
                            s.chosen = n;
                            OPEN.store(false, Ordering::Relaxed);
                            s.close(true);
                        }
                        _ => {}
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
        let switch = Switch { hwnd, canvas, look: Look::read(&theme), square: false, all: Vec::new(), shown: Vec::new(), chosen: 0, glide: None, glide_at: 0, typed: String::new(), thumbs: Vec::new(), pictures: HashMap::new(), icons: HashMap::new(), zones: Vec::new(), columns: 1, card: 208., shot: 124., top: false, born: 0, gone: 0, bright: Vec::new(), told: Vec::new(), bright_at: 0, hot: None };
        THE.with(|s| *s.borrow_mut() = Some(switch));
        WINDOW.store(hwnd.0 as isize, Ordering::Relaxed);
        set_on(on);
        // The keys as the keyboard itself reports them, also those another program holds back before this one sees
        // them (Kept takes the E of Windows + E that way): so the Windows key is known not to have been pressed alone.
        {
            use windows::Win32::UI::Input::*;
            _ = RegisterRawInputDevices(&[RAWINPUTDEVICE { usUsagePage: 1, usUsage: 6, dwFlags: RIDEV_INPUTSINK, hwndTarget: hwnd }], size_of::<RAWINPUTDEVICE>() as u32);
        }
        HOOK.store(SetWindowsHookExW(WH_KEYBOARD_LL, Some(watch), Some(instance.into()), 0).map_or(0, |h| h.0 as isize), Ordering::Relaxed);
        crate::tasks::watch_front();
        crate::bring::first();
        crate::whole::start();
    }
}

static HOOK: AtomicIsize = AtomicIsize::new(0);

/// Windows drops a watcher of the keys without a word when it once answered too slowly. So it is set anew now and
/// then, and what was believed about held keys is forgotten. On the thread that handles the messages.
pub fn watch_again() {
    unsafe {
        // Never while a key of ours is held: its letting go must still be seen.
        if WIN.load(Ordering::Relaxed) || ALT.load(Ordering::Relaxed) || OPEN.load(Ordering::Relaxed) {
            return;
        }
        let old = HOOK.load(Ordering::Relaxed);
        let instance = GetModuleHandleW(None).unwrap_or_default();
        if let Ok(new) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(watch), Some(instance.into()), 0) {
            HOOK.store(new.0 as isize, Ordering::Relaxed);
            if old != 0 {
                _ = UnhookWindowsHookEx(HHOOK(old as *mut _));
            }
        }
    }
}
