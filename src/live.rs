//! Wallpapers that move. A window of our own lies behind the icons of the desktop, where the picture of the desktop
//! is, and shows either a scene that is drawn as it goes (slow and calm, made here) or a video from the PC, played
//! round and round without its sound. It rests while a program fills the screen, so games and films lose nothing.
use crate::base::*;
use crate::look::*;
use crate::settings::Settings;
use std::cell::RefCell;
use std::sync::Mutex;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
use windows::Win32::System::Threading::{GetCurrentThread, GetCurrentThreadId, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

pub const CLASS: PCWSTR = w!("DocktLive");
const WM_AGAIN: u32 = WM_APP + 102;

/// The scenes that are drawn here: the name in the settings, and what people read.
pub const SCENES: [(&str, &str); 8] = [("aurora", "Aurora"), ("datums", "Datums"), ("datums light", "Datums, light"), ("drift", "Drift"), ("galaxy", "Galaxy"), ("nebula", "Nebula"), ("tide", "Tide"), ("ember", "Ember")];

/// A number between 0 and 1 that is always the same for the same `n`.
fn chance(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65535.
}

/// Draws a scene into `r` as it looks `t` seconds after its start.
pub fn draw(c: &Canvas, r: Rect, scene: &str, t: f32) {
    let (w, h) = (r.w(), r.h());
    // Clouds of light grow with a wide screen too, so that every screen has the same colours and none stays black.
    let big = h.max(w * 0.5625);
    c.push(r);
    match scene {
        "aurora" | "ember" => {
            c.fill(r, rgb(0, 1.), 0.);
            let colours: [u32; 6] = if scene == "aurora" { [0x12D6B0, 0x3E6BFF, 0x8E4DFF, 0x14B8E6, 0xE0489A, 0x1F9D7A] } else { [0xFF5A1F, 0xD81E5B, 0xFFB000, 0x8A1C7C, 0xFF7A45, 0x5B1A8E] };
            for (k, colour) in colours.into_iter().enumerate() {
                let k1 = k as f32;
                let at = dot(r.l + w * (0.5 + 0.42 * (t * (0.021 + 0.004 * k1) + k1 * 1.7).sin()), r.t + h * (0.5 + 0.36 * (t * (0.017 + 0.003 * k1) + k1 * 2.9).cos()));
                let size = big * (0.55 + 0.2 * (t * 0.03 + k1).sin());
                c.glow(at, size, rgb(colour, 0.34));
            }
        }
        "datums" | "datums light" => {
            // Many bars come from above and from below, and all of them stop at one edge that nobody draws: the room
            // between them is the shape. The edge moves a little, like breathing.
            let light = scene == "datums light";
            c.fill(r, rgb(if light { 0xF3F1EC } else { 0 }, 1.), 0.);
            let step = (h / 54.).max(3.);
            let count = (w / step) as u32 + 1;
            let thick = (step * 0.22).max(1.);
            for i in 0..count {
                let x = r.l + i as f32 * step + step / 2.;
                let u = i as f32 / count as f32;
                let edge = r.t + h * (0.5 + 0.2 * (u * 7.2 + t * 0.11).sin() + 0.07 * (u * 23. - t * 0.07).sin());
                let gap = h * (0.035 + 0.05 * (0.5 + 0.5 * (u * 3.1 + t * 0.05).cos()));
                let ink = if i % 11 == 5 { rgb(0xE8552D, 0.95) } else { rgb(if light { 0x14130F } else { 0xFFFFFF }, 0.35 + 0.55 * chance(i)) };
                if i % 2 == 0 {
                    c.fill(rect(x - thick / 2., r.t + h * 0.3 * chance(i + 900), x + thick / 2., edge - gap), ink, 0.);
                } else {
                    c.fill(rect(x - thick / 2., edge + gap, x + thick / 2., r.b - h * 0.3 * chance(i + 500)), ink, 0.);
                }
            }
        }
        "galaxy" => {
            // A spiral of stars seen at a slant, turning very slowly, the inner ones quicker than the outer.
            c.fill(r, rgb(0x020208, 1.), 0.);
            let (cx, cy) = (r.l + w * 0.5, r.t + h * 0.52);
            let reach = h.max(w * 0.42) * 0.62;
            c.glow(dot(cx, cy), reach * 0.9, rgb(0x2A1E5C, 0.4));
            c.glow(dot(cx, cy), reach * 0.34, rgb(0xFFE2B0, 0.55));
            let count = ((w * h) / 420.).clamp(900., 7000.) as u32;
            for i in 0..count {
                let far = 0.04 + 0.96 * chance(i * 7 + 1).powf(1.25);
                let arm = (i % 2) as f32 * std::f32::consts::PI;
                // Thick near the middle of an arm, thin between two arms.
                let off = chance(i * 13 + 500) - 0.5;
                let spread = off * off.abs() * 4.4;
                let angle = arm + far * 4.4 + spread + t * 0.012 * (1.4 - far);
                // The haze of an arm: now and then a soft cloud where its stars are.
                if i % 24 == 0 && off.abs() < 0.25 {
                    let cloud = if i % 48 == 0 { 0x5B6CFF } else { 0xB45BD6 };
                    c.glow(dot(cx + angle.cos() * far * reach * 1.25, cy + angle.sin() * far * reach * 0.5), reach * 0.09, rgb(cloud, 0.05));
                }
                let (x, y) = (cx + angle.cos() * far * reach * 1.25, cy + angle.sin() * far * reach * 0.5);
                let warm = chance(i + 900);
                let colour = if far < 0.25 { 0xFFE9C9 } else if warm < 0.25 { 0xFF9EC4 } else if warm < 0.6 { 0x9EC5FF } else { 0xFFFFFF };
                let shine = (0.35 + 0.65 * (0.5 + 0.5 * (t * (0.3 + warm) + i as f32).sin())) * (1. - far * 0.5);
                c.circle(dot(x, y), (h / 900.).max(0.6) * (0.4 + 1.2 * chance(i + 77).powi(2)), rgb(colour, shine));
            }
            // Stars of the field, nearer than the spiral and still.
            for i in 0..(count / 6) {
                let (x, y) = (r.l + chance(i + 4000) * w, r.t + chance(i + 5000) * h);
                c.circle(dot(x, y), (h / 900.).max(0.6) * 0.8, rgb(0xFFFFFF, 0.25 + 0.4 * (0.5 + 0.5 * (t * 0.5 + i as f32).sin())));
            }
        }
        "nebula" => {
            // Clouds of colour that drift into each other, with stars before them.
            c.fill(r, rgb(0x04030B, 1.), 0.);
            for (k, colour) in [0x7A2E8E_u32, 0x1F4FA8, 0xC2456B, 0x1C8A8A, 0x5B3FC4].into_iter().enumerate() {
                let k1 = k as f32;
                let x = r.l + w * (0.5 + 0.38 * (t * 0.011 * (1. + k1 * 0.3) + k1 * 1.9).sin());
                let y = r.t + h * (0.5 + 0.3 * (t * 0.009 * (1. + k1 * 0.2) + k1 * 2.7).cos());
                c.glow(dot(x, y), big * (0.55 + 0.1 * (t * 0.02 + k1).sin()), rgb(colour, 0.3));
            }
            let count = ((w * h) / 4200.).clamp(80., 1100.) as u32;
            for i in 0..count {
                let (x, y) = (r.l + chance(i) * w, r.t + chance(i + 3000) * h);
                let shine = 0.3 + 0.7 * (0.5 + 0.5 * (t * (0.3 + chance(i + 99)) + i as f32).sin());
                c.circle(dot(x, y), (h / 900.).max(0.6) * (0.5 + 1.4 * chance(i + 7).powi(3)), rgb(0xFFFFFF, shine * (0.4 + 0.6 * chance(i + 7))));
            }
        }
        "drift" => {
            c.fill(r, rgb(0x02030A, 1.), 0.);
            c.glow(dot(r.l + w * 0.72, r.t + h * 0.2), big * 0.9, rgb(0x1B2A6B, 0.35));
            c.glow(dot(r.l + w * 0.2, r.t + h * 0.85), big * 0.7, rgb(0x4A1D6E, 0.25));
            let count = ((w * h) / 5200.).clamp(60., 900.) as u32;
            for i in 0..count {
                let depth = 0.25 + 0.75 * chance(i + 7);
                let x = r.l + (chance(i) * w + t * depth * w * 0.004).rem_euclid(w);
                let y = r.t + chance(i + 3000) * h;
                let shine = 0.35 + 0.65 * (0.5 + 0.5 * (t * (0.4 + chance(i + 99)) + i as f32).sin());
                c.circle(dot(x, y), (h / 900.).max(0.6) * (0.6 + 1.6 * depth * depth), rgb(0xFFFFFF, shine * depth));
            }
        }
        _ => {
            // Tide: a sky at dusk and five slow waves, each a little nearer and darker.
            c.fill(r, rgb(0x0B1026, 1.), 0.);
            c.glow(dot(r.l + w * 0.5, r.t + h * 0.62), h * 0.95, rgb(0xFF7E5F, 0.5));
            c.glow(dot(r.l + w * 0.5, r.t + h * 0.6), h * 0.38, rgb(0xFFD9A0, 0.55));
            let strip = (w / 420.).max(2.);
            for (k, colour) in [0x3A2F6B_u32, 0x2A2459, 0x1C1A47, 0x121236, 0x090A22].into_iter().enumerate() {
                let k1 = k as f32;
                let base = r.t + h * (0.58 + 0.09 * k1);
                let mut x = r.l;
                while x < r.r {
                    let u = (x - r.l) / w;
                    let y = base + h * 0.022 * (u * (5. + k1 * 1.7) + t * (0.16 + 0.05 * k1) + k1 * 2.).sin() + h * 0.01 * (u * 17. - t * 0.21 + k1).sin();
                    c.fill(rect(x, y, x + strip + 0.5, r.b), rgb(colour, 1.), 0.);
                    x += strip;
                }
            }
        }
    }
    c.pop();
}

/// What the player of Windows says while it plays: at the end of the video it is told to start again.
#[implement(IMFPMediaPlayerCallback)]
struct Heard(isize);

impl IMFPMediaPlayerCallback_Impl for Heard_Impl {
    fn OnMediaPlayerEvent(&self, header: *const MFP_EVENT_HEADER) {
        let Some(h) = (unsafe { header.as_ref() }) else { return };
        let what = if h.hrEvent.is_err() { 2 } else if h.eEventType == MFP_EVENT_TYPE_PLAYBACK_ENDED { 1 } else if h.eEventType == MFP_EVENT_TYPE_MEDIAITEM_SET { 3 } else { 0 };
        if what > 0 {
            Win(self.0).tell(WM_AGAIN, what);
        }
    }
}

/// A whole number of 64 bits, as Windows wants a place in a video handed over.
#[repr(C)]
struct Long {
    kind: u16,
    unused: [u16; 3],
    value: i64,
    more: u64,
}

struct Live {
    hwnd: HWND,
    canvas: Canvas,
    /// The screen it covers, and how large that is in pixels.
    place: RECT,
    scene: String,
    player: Option<IMFPMediaPlayer>,
    /// A scene of space, drawn by the graphics card itself.
    space: Option<crate::space::Face>,
    /// The video could not be played.
    refused: bool,
    began: u64,
    drawn: u64,
    /// How long the last picture took to draw, in thousandths of a second.
    cost: u64,
    /// Pictures drawn since the scene was set.
    count: u64,
    /// A program fills the screen: nothing is drawn or played.
    resting: bool,
    /// A scene is drawn, not a video.
    runs: bool,
    behind: bool,
    /// The window of the icons, when ours lies in the same window as it: ours goes right under it.
    under: Option<HWND>,
}

thread_local! {
    /// One for each screen: the same scene on all of them, begun at the same moment.
    static THE: RefCell<Vec<Live>> = const { RefCell::new(Vec::new()) };
}

/// The one of this window.
fn with<R>(window: HWND, f: impl FnOnce(&mut Live) -> R) -> Option<R> {
    THE.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.iter_mut().find(|l| l.hwnd == window).map(f)))
}

/// The windows are asked by a message each, never while one of them is held: Windows may call back in between.
fn all() -> Vec<HWND> {
    THE.with(|s| s.try_borrow().map(|s| s.iter().map(|l| l.hwnd).collect()).unwrap_or_default())
}

fn places() -> Vec<RECT> {
    crate::tile::screens().iter().map(|s| RECT { left: s.2[0] as i32, top: s.2[1] as i32, right: s.2[2] as i32, bottom: s.2[3] as i32 }).collect()
}

/// The window of the desktop that lies behind its icons. Windows only makes it when asked to.
fn behind_the_icons() -> Option<HWND> {
    unsafe {
        let desktop = FindWindowW(w!("Progman"), None).ok()?;
        // Dockt's own desktop, where it stands in for the one of Windows: the wallpaper lies right in it.
        if crate::shell::alone() {
            return Some(desktop);
        }
        _ = SendMessageTimeoutW(desktop, 0x052C, WPARAM(0xD), LPARAM(1), SMTO_NORMAL, 1000, None);
        // Newer Windows 11: the picture of the desktop and the icons are both inside the desktop's own window. Ours
        // goes in there too, between the two.
        if FindWindowExW(Some(desktop), None, w!("WorkerW"), None).is_ok() {
            return Some(desktop);
        }
        // Older: the icons moved into one window of this kind, and the one after it is the one behind them.
        let mut after: Option<HWND> = None;
        loop {
            let Ok(next) = FindWindowExW(None, after, w!("WorkerW"), None) else { break };
            if FindWindowExW(Some(next), None, w!("SHELLDLL_DefView"), None).is_ok() {
                return FindWindowExW(None, Some(next), w!("WorkerW"), None).ok();
            }
            after = Some(next);
        }
        None
    }
}

impl Live {
    fn size(&self) -> (i32, i32) {
        (self.place.right - self.place.left, self.place.bottom - self.place.top)
    }

    fn set(&mut self) {
        let scene = Settings::load().live;
        if scene == self.scene && (scene.is_empty() || self.behind) {
            return;
        }
        self.scene = scene;
        (self.count, self.refused) = (0, false);
        if let Some(p) = self.player.take() {
            unsafe { _ = p.Shutdown() }
        }
        self.runs = false;
        self.space = None;
        unsafe {
            if self.scene.is_empty() {
                _ = ShowWindow(self.hwnd, SW_HIDE);
                return;
            }
            if !self.behind && let Some(back) = behind_the_icons() {
                SetWindowLongPtrW(self.hwnd, GWL_STYLE, (WS_CHILD | WS_VISIBLE).0 as isize);
                // The desktop of newer Windows is put together by the graphics card, and a plain window inside it
                // would not be seen: one that says how see-through it is (not at all) is.
                SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, (WS_EX_LAYERED | WS_EX_NOACTIVATE).0 as isize);
                _ = SetLayeredWindowAttributes(self.hwnd, COLORREF(0), 255, LWA_ALPHA);
                self.behind = SetParent(self.hwnd, Some(back)).is_ok();
                self.under = FindWindowExW(Some(back), None, w!("SHELLDLL_DefView"), None).ok();
            }
            if !self.behind {
                // Without a place behind the icons it would lie over them: better no moving wallpaper.
                _ = ShowWindow(self.hwnd, SW_HIDE);
                return;
            }
            let (w, h) = self.size();
            // Inside the desktop's window, which begins at the corner of the screen furthest left and up.
            let mut corner = [POINT { x: self.place.left, y: self.place.top }];
            MapWindowPoints(None, GetParent(self.hwnd).ok(), &mut corner);
            // Under the icons, where they are in the same window, and over the picture of the desktop.
            _ = SetWindowPos(self.hwnd, self.under, corner[0].x, corner[0].y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW | if self.under.is_some() { SET_WINDOW_POS_FLAGS(0) } else { SWP_NOZORDER });
            self.canvas.resize();
        }
        match self.scene.strip_prefix("video:").map(String::from) {
            Some(path) => {
                self.play(&path);
                self.give_up();
            }
            None => match crate::space::number(&self.scene) {
                Some(n) => {
                    self.space = crate::space::Face::new(self.hwnd, n, self.size());
                    (self.runs, self.refused) = (self.space.is_some(), self.space.is_none());
                    if self.refused {
                        // This PC cannot draw it: the picture of the desktop is better than a black one.
                        unsafe { _ = ShowWindow(self.hwnd, SW_HIDE) }
                    }
                }
                None => self.runs = true,
            },
        }
        self.redraw();
    }

    fn play(&mut self, path: &str) {
        type Create = unsafe extern "system" fn(PCWSTR, i32, u32, *mut std::ffi::c_void, HWND, *mut *mut std::ffi::c_void) -> HRESULT;
        unsafe {
            let Ok(library) = LoadLibraryW(w!("mfplay.dll")) else { return self.refused = true };
            let Some(create) = GetProcAddress(library, s!("MFPCreateMediaPlayer")) else { return self.refused = true };
            let create: Create = std::mem::transmute(create);
            let heard: IMFPMediaPlayerCallback = Heard(self.hwnd.0 as isize).into();
            let mut out = std::ptr::null_mut();
            let address = h(path);
            let made = create(PCWSTR(address.as_ptr()), 1, 0, heard.as_raw(), self.hwnd, &mut out);
            if made.is_err() || out.is_null() {
                self.refused = true;
                return;
            }
            let player = IMFPMediaPlayer::from_raw(out);
            _ = player.SetMute(true);
            self.player = Some(player);
        }
    }

    /// The player says something: 1 the video is over, 2 it cannot be played, 3 it is loaded.
    fn heard(&mut self, what: usize) {
        let Some(player) = &self.player else { return };
        unsafe {
            match what {
                1 => {
                    let start = Long { kind: 20, unused: [0; 3], value: 0, more: 0 };
                    _ = player.SetPosition(&MFP_POSITIONTYPE_100NS, &start as *const _ as *const _);
                    _ = player.Play();
                }
                3 => {
                    // It fills the screen: what does not fit is cut off evenly, nothing is stretched.
                    let (mut size, mut shape) = (SIZE::default(), SIZE::default());
                    if player.GetNativeVideoSize(Some(&mut size), Some(&mut shape)).is_ok() && size.cx > 0 && size.cy > 0 {
                        let video = size.cx as f32 / size.cy as f32;
                        let screen = self.size().0 as f32 / self.size().1.max(1) as f32;
                        let (w, h) = if video > screen { (screen / video, 1.) } else { (1., video / screen) };
                        let part = MFVideoNormalizedRect { left: (1. - w) / 2., top: (1. - h) / 2., right: (1. + w) / 2., bottom: (1. + h) / 2. };
                        _ = player.SetVideoSourceRect(&part);
                        _ = player.SetAspectRatioMode(0);
                    }
                }
                _ => self.refused = true,
            }
        }
        self.give_up();
    }

    /// A video that cannot be played, or is there no more: the picture of the desktop is better than a black one.
    fn give_up(&mut self) {
        if self.refused {
            unsafe { _ = ShowWindow(self.hwnd, SW_HIDE) }
        }
    }

    fn redraw(&self) {
        unsafe { _ = InvalidateRect(Some(self.hwnd), None, false) }
    }

    fn rest(&mut self, rest: bool) {
        if rest == self.resting {
            return;
        }
        self.resting = rest;
        if let Some(p) = &self.player {
            unsafe { _ = if rest { p.Pause() } else { p.Play() } }
        }
    }

    /// In how many thousandths of a second the next picture is due. A picture never takes more than a quarter of the
    /// time: on a PC that draws slowly there are fewer of them, and everything else stays quick.
    fn due(&self) -> Option<u64> {
        (self.runs && !self.resting).then(|| (self.cost * 4).clamp(33, 250).saturating_sub(ticks() - self.drawn))
    }

    /// The next picture, if it is time for it. The scenes are slow, so thirty pictures a second are plenty for them.
    fn step(&mut self) {
        if self.due() != Some(0) {
            return;
        }
        self.drawn = ticks();
        self.paint();
        self.cost = ticks() - self.drawn;
    }

    fn paint(&mut self) {
        if self.player.is_some() {
            unsafe { _ = self.player.as_ref().map(|p| p.UpdateVideo()) }
            return;
        }
        if self.space.is_some() || crate::space::number(&self.scene).is_some() {
            let t = (ticks() - self.began) as f32 / 1000.;
            if self.space.as_mut().is_some_and(|s| s.paint(t)) {
                self.count += 1;
            }
            return;
        }
        if self.scene.is_empty() || !self.canvas.begin(rgb(0, 1.)) {
            return;
        }
        let scale = self.canvas.scale();
        let (w, h) = (self.size().0 as f32 / scale, self.size().1 as f32 / scale);
        draw(&self.canvas, rect(0., 0., w, h), &self.scene, (ticks() - self.began) as f32 / 1000. + 40.);
        self.canvas.end();
        self.count += 1;
    }

    fn state(&self) -> String {
        let mut name = [0u16; 64];
        let n = unsafe { GetClassNameW(GetParent(self.hwnd).unwrap_or_default(), &mut name) }.max(0) as usize;
        format!(
            "scene {}\r\nvisible {}\r\nbehind {}\r\ninside {}\r\ndrawn {}\r\nresting {}\r\nplayer {}\r\nrefused {}\r\n",
            self.scene,
            unsafe { IsWindowVisible(self.hwnd).as_bool() } as u8,
            self.behind as u8,
            String::from_utf16_lossy(&name[..n]),
            self.count,
            self.resting as u8,
            self.player.is_some() as u8,
            self.refused as u8
        ) + &format!("on {} {} {} {}\r\n", self.place.left, self.place.top, self.place.right, self.place.bottom)
    }
}

unsafe extern "system" fn handle(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_PAINT => {
                if with(hwnd, |s| s.paint()).is_none() {
                    crate::look::later(hwnd);
                }
                _ = ValidateRect(Some(hwnd), None);
            }
            WM_ERASEBKGND => return LRESULT(1),
            WM_AGAIN => {
                with(hwnd, |s| s.heard(w.0));
            }
            _ => return DefWindowProcW(hwnd, message, w, l),
        }
        LRESULT(0)
    }
}

/// What the thread of the moving wallpaper is told.
const READ: u32 = WM_APP + 110;
const TELL: u32 = WM_APP + 111;
const REST: u32 = WM_APP + 112;
const LEAVE: u32 = WM_APP + 113;

/// The thread that draws, once there is something to draw. It is one of its own: a picture as large as the screen,
/// thirty times a second, may never make the notch or the dock wait. And a window inside the desktop's window ties
/// its thread to that of Windows Explorer, which may not hold up the rest of the program either.
static THREAD: Mutex<Option<(u32, std::thread::JoinHandle<()>)>> = Mutex::new(None);

fn told(what: u32, with: usize) -> bool {
    let thread = THREAD.lock().unwrap_or_else(|e| e.into_inner());
    thread.as_ref().is_some_and(|t| unsafe { PostThreadMessageW(t.0, what, WPARAM(with), LPARAM(0)) }.is_ok())
}

/// Shows the moving wallpaper that is set, if one is.
pub fn start() {
    read();
}

/// The setting was changed, or the screens were: show what it says now.
pub fn read() {
    if told(READ, 0) || Settings::load().live.is_empty() {
        return;
    }
    let (tell, hear) = std::sync::mpsc::channel();
    let hand = std::thread::spawn(move || {
        unsafe {
            // It is only what lies behind everything else.
            _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
            // Asking once makes the queue that the others post to.
            _ = PeekMessageW(&mut MSG::default(), None, 0, 0, PM_NOREMOVE);
            _ = tell.send(GetCurrentThreadId());
            let _com = Com::start();
            let instance = GetModuleHandleW(None).unwrap_or_default();
            let class = WNDCLASSW { lpfnWndProc: Some(handle), hInstance: instance.into(), lpszClassName: CLASS, ..Default::default() };
            RegisterClassW(&class);
        }
        read_here();
        run();
    });
    if let Ok(id) = hear.recv() {
        *THREAD.lock().unwrap_or_else(|e| e.into_inner()) = Some((id, hand));
    }
}

fn run() {
    let mut m = MSG::default();
    loop {
        while unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool() {
            match m.message {
                READ if m.hwnd.is_invalid() => read_here(),
                TELL if m.hwnd.is_invalid() => state_here(),
                REST if m.hwnd.is_invalid() => all().into_iter().for_each(|w| _ = with(w, |s| s.rest(m.wParam.0 != 0))),
                LEAVE if m.hwnd.is_invalid() => return leave_here(),
                _ => unsafe {
                    _ = DispatchMessageW(&m);
                },
            }
        }
        // How long until the next picture is due; without one, until something is said.
        let next = THE.with(|s| s.borrow().iter().filter_map(|l| l.due()).min());
        if next == Some(0) {
            for window in all() {
                with(window, |s| s.step());
            }
            continue;
        }
        unsafe { MsgWaitForMultipleObjects(None, false, next.map_or(u32::MAX, |n| n as u32), QS_ALLINPUT) };
    }
}

fn make(place: RECT, began: u64) -> Option<Live> {
    unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let hwnd = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, CLASS, &h("Live wallpaper"), WS_POPUP, 0, 0, 100, 100, None, None, Some(instance.into()), None).ok()?;
        let Ok(canvas) = Canvas::plainly(hwnd, &Settings::load().theme()) else {
            _ = DestroyWindow(hwnd);
            return None;
        };
        Some(Live { hwnd, canvas, place, scene: String::new(), player: None, space: None, refused: false, began, drawn: 0, cost: 0, count: 0, resting: false, runs: false, behind: false, under: None })
    }
}

/// Without a moving wallpaper there is no window at all.
fn read_here() {
    let wanted = if Settings::load().live.is_empty() { Vec::new() } else { places() };
    // When Windows' desktop ends, the windows that lay in it are gone with it.
    let same = THE.with(|s| s.try_borrow().is_ok_and(|s| s.iter().map(|l| l.place).eq(wanted.iter().copied()) && s.iter().all(|l| unsafe { IsWindow(Some(l.hwnd)).as_bool() })));
    if !same {
        leave_here();
        let began = ticks();
        let made: Vec<Live> = wanted.into_iter().filter_map(|p| make(p, began)).collect();
        THE.with(|s| *s.borrow_mut() = made);
    }
    for window in all() {
        with(window, |s| s.set());
    }
    if THE.with(|s| s.try_borrow().is_ok_and(|s| s.iter().all(|l| l.space.is_none()))) {
        crate::space::done();
    }
}

/// Writes how it stands into `live.txt`, for the tests, the main screen first. (The windows lie inside the desktop,
/// so they cannot be found from outside to be asked themselves.)
pub fn state() {
    if !told(TELL, 0) {
        state_here();
    }
}

fn state_here() {
    let mut out: String = all().into_iter().filter_map(|w| with(w, |s| s.state())).collect();
    if out.is_empty() {
        out = "scene \r\nvisible 0\r\n".into();
    }
    _ = std::fs::write(join(&crate::settings::folder(), "live.txt"), out);
}

/// A program fills the screen, or stopped doing so.
pub fn rest(rest: bool) {
    told(REST, rest as usize);
}

/// The windows leave the desktop, so that nothing of them is left when the program ends.
pub fn leave() {
    if !told(LEAVE, 0) {
        return;
    }
    let Some((_, hand)) = THREAD.lock().unwrap_or_else(|e| e.into_inner()).take() else { return };
    // Windows takes the windows away in any case once the program is over, so a stuck desktop is not waited for.
    let since = std::time::Instant::now();
    while !hand.is_finished() && since.elapsed().as_millis() < 600 {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

fn leave_here() {
    for mut one in THE.with(|s| s.try_borrow_mut().map(|mut s| std::mem::take(&mut *s)).unwrap_or_default()) {
        if let Some(p) = one.player.take() {
            unsafe { _ = p.Shutdown() }
        }
        unsafe { _ = DestroyWindow(one.hwnd) }
    }
}
