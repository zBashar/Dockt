//! What the eye sees while windows of other programs move. The windows themselves can only be asked to move, and each
//! answers when it has drawn itself anew: a slow program jerks, and several never step together. So for as long as
//! something is on its way, live pictures of the windows, which Windows itself draws, lie over them and move with every
//! picture of the screen, while the real windows take their new size underneath. When all have arrived the pictures go,
//! and nothing on the screen changes by it.
use crate::base::ticks;
use crate::layout::Four;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, PCWSTR, w};

pub const CLASS: PCWSTR = w!("DocktGlide");
/// A press on one of the pictures: which window it is of.
pub const WM_PRESSED: u32 = WM_APP + 3;

pub fn hwnd(window: isize) -> HWND {
    HWND(window as *mut _)
}

pub fn four(r: RECT) -> Four {
    [r.left as f32, r.top as f32, r.right as f32, r.bottom as f32]
}

/// Where the window is as the eye sees it, and how much its own rectangle is larger at each side.
pub fn seen(window: isize) -> (Four, Four) {
    let (mut own, mut eye) = (RECT::default(), RECT::default());
    unsafe {
        _ = GetWindowRect(hwnd(window), &mut own);
        if DwmGetWindowAttribute(hwnd(window), DWMWA_EXTENDED_FRAME_BOUNDS, &mut eye as *mut _ as *mut _, size_of::<RECT>() as u32).is_err() {
            eye = own;
        }
    }
    let (own, eye) = (four(own), four(eye));
    // While a window comes or goes the two do not fit together: then it has the thin edge every window has.
    let edge = [0, 1, 2, 3].map(|i| own[i] - eye[i]);
    (eye, if edge.iter().all(|e| e.abs() <= 40.) { edge } else { [0.; 4] })
}

pub fn monitor(screen: isize) -> (Four, Four) {
    let mut about = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe { _ = GetMonitorInfoW(HMONITOR(screen as *mut _), &mut about) };
    (four(about.rcMonitor), four(about.rcWork))
}

fn touch(a: &Four, b: &Four) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

unsafe extern "system" fn handle(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_LBUTTONDOWN | WM_RBUTTONDOWN => {
                _ = PostThreadMessageW(windows::Win32::System::Threading::GetCurrentThreadId(), WM_PRESSED, WPARAM(GetWindowLongPtrW(window, GWLP_USERDATA) as usize), LPARAM(0));
                LRESULT(0)
            }
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            WM_ERASEBKGND => LRESULT(1),
            WM_PAINT => {
                _ = ValidateRect(Some(window), None);
                LRESULT(0)
            }
            _ => DefWindowProcW(window, message, w, l),
        }
    }
}

/// A window of ours that holds nothing itself.
fn sheet(round: bool) -> isize {
    unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        static MADE: std::sync::Once = std::sync::Once::new();
        MADE.call_once(|| {
            let class = WNDCLASSW { lpfnWndProc: Some(handle), hInstance: instance.into(), lpszClassName: CLASS, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() };
            RegisterClassW(&class);
        });
        let style = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP;
        let Ok(h) = CreateWindowExW(style, CLASS, w!("Dockt"), WS_POPUP, 0, 0, 10, 10, None, None, Some(instance.into()), None) else { return 0 };
        // It is there or not there at once: Windows does not fade it.
        let yes: BOOL = true.into();
        _ = DwmSetWindowAttribute(h, DWMWA_TRANSITIONS_FORCEDISABLED, &yes as *const _ as *const _, 4);
        if round {
            let corner = DWMWCP_ROUND;
            _ = DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE, &corner as *const _ as *const _, 4);
        }
        h.0 as isize
    }
}
/// A piece of a picture: what of the window it shows, and where on ours. None: it is not needed now.
type Piece = Option<(RECT, RECT)>;

fn piece(thumb: isize, piece: Piece, opacity: u8) {
    let about = match piece {
        Some((from, to)) => DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_RECTSOURCE | DWM_TNP_VISIBLE | DWM_TNP_OPACITY | DWM_TNP_SOURCECLIENTAREAONLY,
            rcDestination: to,
            rcSource: from,
            opacity,
            fVisible: true.into(),
            fSourceClientAreaOnly: false.into(),
        },
        None => DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_VISIBLE, fVisible: false.into(), ..Default::default() },
    };
    unsafe { _ = DwmUpdateThumbnailProperties(thumb, &about) };
}

/// How a picture of `size` is shown in a frame of `frame`, never pulled out of shape: how much larger than it is, and how
/// much of it is seen, from its top left. `zoom`: it fills the frame, else it keeps its own size and what it does not
/// reach is left over.
fn fit(size: [f32; 2], frame: [f32; 2], zoom: bool) -> (f32, [f32; 2]) {
    let by = if zoom { (frame[0] / size[0]).max(frame[1] / size[1]) } else { 1. };
    (by, [(frame[0] / by).min(size[0]), (frame[1] / by).min(size[1])])
}

/// A still picture of a whole window, taken while it was drawn as it should be. A window of ours far beside all screens holds
/// it, so that it is shown in the same way as a live one. For what gives up its live picture: a program that is put away,
/// and one that draws nothing while its size changes.
struct Print {
    own: isize,
    size: [f32; 2],
    edge: Four,
}

/// As it was taken: a bitmap and its size.
struct Raw {
    map: isize,
    wide: i32,
    tall: i32,
    edge: Four,
    looks: Looks,
}

/// What a picture looks like, roughly: in each field of it the mean brightness, and how many of its points differ from
/// the one beside them. So it can be told whether a program has drawn itself.
#[derive(Clone, Default, Debug)]
struct Looks(Vec<[u8; 2]>);

/// So many fields, and so many points looked at in each, both ways.
const FIELDS: [usize; 2] = [24, 16];
const POINTS: usize = 10;

impl Looks {
    fn of(all: &[u32], wide: usize, tall: usize) -> Looks {
        let light = |x: usize, y: usize| {
            let p = all[y.min(tall - 1) * wide + x.min(wide - 1)];
            ((p >> 16 & 255) * 3 + (p >> 8 & 255) * 6 + (p & 255)) / 10
        };
        let mut out = Vec::with_capacity(FIELDS[0] * FIELDS[1]);
        for n in 0..FIELDS[0] * FIELDS[1] {
            let (l, t) = (n % FIELDS[0] * wide / FIELDS[0], n / FIELDS[0] * tall / FIELDS[1]);
            let (mut sum, mut busy) = (0, 0u8);
            for i in 0..POINTS * POINTS {
                let (x, y) = (l + i % POINTS * wide / (FIELDS[0] * POINTS), t + i / POINTS * tall / (FIELDS[1] * POINTS));
                let v = light(x, y);
                sum += v;
                busy += (v.abs_diff(light(x + 2, y)).max(v.abs_diff(light(x, y + 2))) > 10) as u8;
            }
            out.push([(sum / (POINTS * POINTS) as u32) as u8, busy]);
        }
        Looks(out)
    }

    /// How much there is to see: in all of it, and in its middle, where the work itself lies.
    fn much(&self) -> [u32; 2] {
        let middle = |n: usize| (FIELDS[0] / 5..FIELDS[0] * 7 / 10).contains(&(n % FIELDS[0])) && (FIELDS[1] / 5..FIELDS[1] * 4 / 5).contains(&(n / FIELDS[0]));
        let of = |all: bool| self.0.iter().enumerate().filter(|(n, _)| all || middle(*n)).map(|f| f.1[1] as u32).sum();
        [of(true), of(false)]
    }

    /// It is the same picture, but for a cursor or a small thing that moves.
    fn alike(&self, other: &Looks) -> bool {
        self.0.len() == other.0.len() && self.0.iter().zip(&other.0).filter(|(a, b)| a[0].abs_diff(b[0]) > 5 || a[1].abs_diff(b[1]) > 12).count() <= 8
    }

    /// Next to this earlier picture of the same window hardly anything is drawn.
    fn bare(&self, before: &Looks) -> bool {
        let (is, was) = (self.much(), before.much());
        is[0] * 5 < was[0] * 2 || is[1] * 4 < was[1]
    }
}

impl Drop for Raw {
    fn drop(&mut self) {
        unsafe { _ = DeleteObject(HBITMAP(self.map as *mut _).into()) };
    }
}

/// What a window looks like, also where others cover it. None: it may not be photographed, or drew nothing.
fn photograph(window: isize) -> Option<Raw> {
    unsafe {
        let (mut r, mut kept) = (RECT::default(), 0u32);
        GetWindowRect(hwnd(window), &mut r).ok()?;
        _ = GetWindowDisplayAffinity(hwnd(window), &mut kept);
        let (wide, tall) = (r.right - r.left, r.bottom - r.top);
        if kept != 0 || wide < 8 || tall < 8 || wide as i64 * tall as i64 > 16_000_000 || IsIconic(hwnd(window)).as_bool() || IsHungAppWindow(hwnd(window)).as_bool() {
            return None;
        }
        let screen = GetDC(None);
        let ours = CreateCompatibleDC(Some(screen));
        let about = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: wide, biHeight: -tall, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let map = CreateDIBSection(Some(ours), &about, DIB_RGB_COLORS, &mut bits, None, 0);
        let mut raw = None;
        if let Ok(map) = map && !bits.is_null() {
            let mut made = Raw { map: map.0 as isize, wide, tall, edge: seen(window).1, looks: Looks::default() };
            let was = SelectObject(ours, map.into());
            // 2: also what the graphics card drew.
            let taken = windows::Win32::Storage::Xps::PrintWindow(hwnd(window), ours, windows::Win32::Storage::Xps::PRINT_WINDOW_FLAGS(2)).as_bool();
            _ = GdiFlush();
            SelectObject(ours, was);
            // Nothing but black: it was not drawn for us.
            let all = std::slice::from_raw_parts_mut(bits as *mut u32, wide as usize * tall as usize);
            // Its thin line and what is unseen around it come out black: they take on what lies beside them.
            let (w, h) = (wide as usize, tall as usize);
            let rim = |e: f32| (e.abs().round() as usize + 2).min(w.min(h) / 4);
            let (l, right, low) = (rim(made.edge[0]), w - 1 - rim(made.edge[2]), h - 1 - rim(made.edge[3]));
            for row in all.chunks_exact_mut(w) {
                let (a, b) = (row[l], row[right]);
                row[..l].fill(a);
                row[right + 1..].fill(b);
            }
            for y in low + 1..h {
                all.copy_within(low * w..(low + 1) * w, y * w);
            }
            made.looks = Looks::of(all, w, h);
            raw = (taken && !IsIconic(hwnd(window)).as_bool() && all.iter().step_by(997).any(|p| p & 0x00F0_F0F0 != 0)).then_some(made);
        }
        _ = DeleteDC(ours);
        ReleaseDC(None, screen);
        raw
    }
}

impl Print {
    fn of(raw: &Raw) -> Option<Print> {
        unsafe {
            let style = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TRANSPARENT;
            let own = CreateWindowExW(style, CLASS, w!("Dockt"), WS_POPUP, FAR, FAR, raw.wide, raw.tall, None, None, Some(GetModuleHandleW(None).unwrap_or_default().into()), None).ok()?;
            let screen = GetDC(None);
            let ours = CreateCompatibleDC(Some(screen));
            let was = SelectObject(ours, HBITMAP(raw.map as *mut _).into());
            let (size, at, from) = (SIZE { cx: raw.wide, cy: raw.tall }, POINT { x: FAR, y: FAR }, POINT::default());
            let shown = UpdateLayeredWindow(own, Some(screen), Some(&at), Some(&size), Some(ours), Some(&from), COLORREF(0), None, ULW_OPAQUE).is_ok();
            SelectObject(ours, was);
            _ = DeleteDC(ours);
            ReleaseDC(None, screen);
            if !shown {
                _ = DestroyWindow(own);
                return None;
            }
            let yes: BOOL = true.into();
            _ = DwmSetWindowAttribute(own, DWMWA_TRANSITIONS_FORCEDISABLED, &yes as *const _ as *const _, 4);
            _ = ShowWindow(own, SW_SHOWNOACTIVATE);
            Some(Print { own: own.0 as isize, size: [raw.wide as f32, raw.tall as f32], edge: raw.edge })
        }
    }
}

/// How long a still picture is waited for.
const WAITS: u64 = 500;

/// Beside every screen there can be.
const FAR: i32 = -30000;

/// The window among these that this one belongs to, as a panel of tools does to its program: it goes where that goes.
pub fn leader(window: isize, among: &[isize]) -> Option<isize> {
    let (mut at, mut found) = (hwnd(window), None);
    for _ in 0..8 {
        at = match unsafe { GetWindow(at, GW_OWNER) } {
            Ok(w) if !w.is_invalid() => w,
            _ => break,
        };
        if among.contains(&(at.0 as isize)) {
            found = Some(at.0 as isize);
        }
    }
    found
}

/// The live picture of one window.
pub struct Host {
    own: isize,
    /// The window's picture, and what goes on from its edges where the frame is larger than the window still is: its last
    /// points at the right, at the foot and in the corner, drawn out. So a frame never shows bare ground.
    thumbs: [isize; 4],
    /// The window it shows.
    pub window: isize,
    /// Where the eye sees it, and how much of it is there.
    pub at: Four,
    pub there: f32,
    /// It grows and shrinks as a whole, as on the way to the dock. Else its contents keep their size and place, as in a
    /// window that is pulled at its edge.
    pub zoom: bool,
    /// It never reaches over the edge of this, so that nothing slides onto the next screen.
    pub within: Option<Four>,
    /// Its unseen edges, and how many points of its picture one of the screen is: a program that knows nothing of the
    /// scale of the screen draws itself smaller.
    edge: Four,
    dots: f32,
    /// Windows gives the size of the picture as the eye sees it, though its points are counted from the corner of the whole
    /// window (`tools/size.ps1`). True: this one is given with its unseen edges.
    whole: bool,
    drawn: Option<(RECT, [Piece; 4], u8)>,
    /// What it showed last, as a still picture over it; 0: none. And how far in it lies from
    /// the corner of the whole picture.
    still: isize,
    into: [f32; 2],
    /// A still picture of the whole window, shown in place of the live one, and what it was made of.
    print: Option<Print>,
    raw: Option<Raw>,
}

impl Host {
    fn source(&self) -> isize {
        self.print.as_ref().map_or(self.window, |p| p.own)
    }

    /// From here on the still picture is shown. It lies there before the live one goes, so that nothing is seen of it.
    fn take(&mut self, raw: Raw) {
        let Some(print) = Print::of(&raw).filter(|_| self.print.is_none() && (self.dots - 1.).abs() < 0.01) else { return };
        let was = std::mem::take(&mut self.thumbs);
        self.print = Some(print);
        self.raw = Some(raw);
        self.drawn = None;
        self.show();
        for t in was.into_iter().filter(|t| *t != 0) {
            unsafe { _ = DwmUnregisterThumbnail(t) };
        }
    }

    /// Puts it where it is to be seen now.
    fn show(&mut self) {
        let whole = RECT { left: self.at[0].round() as i32, top: self.at[1].round() as i32, right: self.at[2].round() as i32, bottom: self.at[3].round() as i32 };
        let mut r = whole;
        if let Some(w) = self.within {
            if whole.right <= w[0] as i32 || whole.left >= w[2] as i32 || whole.bottom <= w[1] as i32 || whole.top >= w[3] as i32 {
                // Wholly beside its screen: not even a line of it stays at the edge.
                if self.drawn.take().is_some() {
                    unsafe { _ = SetWindowPos(hwnd(self.own), None, FAR, FAR, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER) };
                }
                return;
            }
            r = RECT { left: r.left.max(w[0] as i32), top: r.top.max(w[1] as i32), right: r.right.min(w[2] as i32), bottom: r.bottom.min(w[3] as i32) };
        }
        (r.right, r.bottom) = (r.right.max(r.left + 1), r.bottom.max(r.top + 1));
        let (now, edge) = seen(self.window);
        if !unsafe { IsIconic(hwnd(self.window)) }.as_bool() {
            self.edge = edge;
        }
        // The size of the picture itself: the window can have taken another one that is not drawn yet.
        let e = self.print.as_ref().map_or(self.edge, |p| p.edge);
        let dots = if self.print.is_some() { 1. } else { self.dots };
        let size = unsafe { DwmQueryThumbnailSourceSize(self.thumbs[0]) }.unwrap_or_default();
        let size = if let Some(p) = &self.print {
            [p.size[0] - (e[2] - e[0]), p.size[1] - (e[3] - e[1])]
        } else if size.cx > 0 && size.cy > 0 {
            let [wide, tall] = if self.whole { [e[2] - e[0], e[3] - e[1]] } else { [0.; 2] };
            [size.cx as f32 / dots - wide, size.cy as f32 / dots - tall]
        } else { [now[2] - now[0], now[3] - now[1]] };
        let size = size.map(|s| s.max(8.));
        let frame = [(whole.right - whole.left).max(1) as f32, (whole.bottom - whole.top).max(1) as f32];
        let (by, part) = fit(size, frame, self.zoom);
        let (x, y) = ((whole.left - r.left) as f32, (whole.top - r.top) as f32);
        // The picture is of the whole window: its unseen edges are left out.
        let from = |l: f32, t: f32, r: f32, b: f32| {
            let on = |v: f32, by: f32| ((v - by) * dots).round() as i32;
            RECT { left: on(l, e[0]), top: on(t, e[1]), right: on(r, e[0]).max(on(l, e[0]) + 1), bottom: on(b, e[1]).max(on(t, e[1]) + 1) }
        };
        let to = |l: f32, t: f32, r: f32, b: f32| RECT { left: (x + l).round() as i32, top: (y + t).round() as i32, right: (x + r).round() as i32, bottom: (y + b).round() as i32 };
        let has = [part[0] * by, part[1] * by];
        let (wide, tall) = (frame[0] - has[0] >= 1., frame[1] - has[1] >= 1.);
        // A little in from its rim, which has a line of its own.
        let last = [size[0] - 4., size[1] - 4.];
        let pieces: [Piece; 4] = [
            Some((from(0., 0., part[0], part[1]), to(0., 0., has[0], has[1]))),
            wide.then(|| (from(last[0], 0., last[0] + 1., part[1]), to(has[0], 0., frame[0], has[1]))),
            tall.then(|| (from(0., last[1], part[0], last[1] + 1.), to(0., has[1], has[0], frame[1]))),
            (wide && tall).then(|| (from(last[0], last[1], last[0] + 1., last[1] + 1.), to(has[0], has[1], frame[0], frame[1]))),
        ];
        let opacity = (self.there.clamp(0., 1.) * 255.) as u8;
        let next = Some((r, pieces, opacity));
        if self.drawn == next {
            return;
        }
        let was = self.drawn.map(|d| d.1);
        let larger = self.drawn.is_none_or(|o| r.right - r.left > o.0.right - o.0.left || r.bottom - r.top > o.0.bottom - o.0.top);
        let place = || unsafe { _ = SetWindowPos(hwnd(self.own), None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOCOPYBITS | SWP_NOREDRAW) };
        if !larger {
            place();
        }
        for (i, p) in pieces.iter().enumerate() {
            if self.thumbs[i] == 0 && p.is_some() {
                self.thumbs[i] = unsafe { DwmRegisterThumbnail(hwnd(self.own), hwnd(self.source())) }.unwrap_or(0);
            }
            if self.thumbs[i] != 0 && (p.is_some() || was.is_none_or(|w| w[i].is_some())) {
                piece(self.thumbs[i], *p, opacity);
            }
        }
        if larger {
            place();
        }
        if self.still != 0 {
            let to = [self.at[0] + self.into[0], self.at[1] + self.into[1]].map(|v| v.round() as i32);
            unsafe { _ = SetWindowPos(hwnd(self.still), None, to[0], to[1], 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER) };
        }
        self.drawn = next;
    }

    /// Takes what the screen shows of it now as a still picture and lays that over it. A browser gives up its picture some
    /// time after it was put away, and what is left of it at the edge would turn black.
    fn freeze(&mut self) {
        let Some((r, ..)) = self.drawn else { return };
        let (wide, tall) = (r.right - r.left, r.bottom - r.top);
        let mut kept = 0u32;
        unsafe {
            // What may not be photographed would be black in the still picture.
            _ = GetWindowDisplayAffinity(hwnd(self.window), &mut kept);
            if self.still != 0 || kept != 0 || wide < 1 || tall < 1 || wide > 200 {
                return;
            }
            let style = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TRANSPARENT;
            let Ok(own) = CreateWindowExW(style, CLASS, w!("Dockt"), WS_POPUP, r.left, r.top, wide, tall, None, None, Some(GetModuleHandleW(None).unwrap_or_default().into()), None) else { return };
            let screen = GetDC(None);
            let ours = CreateCompatibleDC(Some(screen));
            let map = CreateCompatibleBitmap(screen, wide, tall);
            let was = SelectObject(ours, map.into());
            let taken = BitBlt(ours, 0, 0, wide, tall, Some(screen), r.left, r.top, SRCCOPY).is_ok();
            let (size, at, from) = (SIZE { cx: wide, cy: tall }, POINT { x: r.left, y: r.top }, POINT::default());
            let shown = taken && UpdateLayeredWindow(own, Some(screen), Some(&at), Some(&size), Some(ours), Some(&from), COLORREF(0), None, ULW_OPAQUE).is_ok();
            SelectObject(ours, was);
            _ = DeleteObject(map.into());
            _ = DeleteDC(ours);
            ReleaseDC(None, screen);
            if !shown {
                _ = DestroyWindow(own);
                return;
            }
            let yes: BOOL = true.into();
            _ = DwmSetWindowAttribute(own, DWMWA_TRANSITIONS_FORCEDISABLED, &yes as *const _ as *const _, 4);
            self.still = own.0 as isize;
            self.into = [r.left as f32 - self.at[0], r.top as f32 - self.at[1]];
        }
    }

    fn thaw(&mut self) {
        let own = std::mem::take(&mut self.still);
        if own != 0 {
            unsafe { _ = DestroyWindow(hwnd(own)) };
        }
    }

    fn free(&mut self) {
        self.thaw();
        unsafe {
            _ = ShowWindow(hwnd(self.own), SW_HIDE);
            for t in std::mem::take(&mut self.thumbs).into_iter().filter(|t| *t != 0) {
                _ = DwmUnregisterThumbnail(t);
            }
            if let Some(p) = self.print.take() {
                _ = DestroyWindow(hwnd(p.own));
            }
        }
    }
}

struct Back {
    own: isize,
    screen: isize,
    thumbs: Vec<isize>,
}

/// All that lies over the screens while something moves.
#[derive(Default)]
pub struct Stage {
    pub hosts: Vec<Host>,
    backs: Vec<Back>,
    /// Windows of ours that are not in use right now.
    spare: Vec<isize>,
    flat: Vec<isize>,
    /// Since when it is up; 0: it is not.
    pub since: u64,
    /// Over the desktop too, while Windows shows that above every window.
    pub over: bool,
    /// Still pictures that were asked for: they are taken on a thread of their own, as a program can take long to give one.
    asked: Vec<(isize, u64)>,
    came: std::sync::Arc<std::sync::Mutex<Vec<(isize, Option<Raw>)>>>,
    /// For which landing it is watched whether the programs behind still pictures have drawn themselves, and which have.
    /// Who watches stops as soon as nobody asks any more.
    watch: Option<(u64, std::sync::Arc<std::sync::Mutex<Vec<isize>>>)>,
    /// Still pictures of programs that had not drawn themselves when the stage went, and until when they are good: a new
    /// one would show an empty window.
    kept: Vec<(isize, Raw, u64)>,
    /// Only still pictures are left of it, each right over its own window: everything else can be used already.
    pub narrow: bool,
    /// The programs that draw late: only of them a picture is kept.
    pub slow: Vec<isize>,
}

/// How long one is waited for at the most, and how long a picture of it is kept.
const LONGEST: u64 = 3000;
const KEPT: u64 = 6000;

/// Waits until this window has drawn itself: it answers, shows about as much as it did in the picture before, and its
/// picture stays the same for a while.
fn watch(window: isize, before: Looks, done: std::sync::Weak<std::sync::Mutex<Vec<isize>>>) {
    let (began, mut last, mut same) = (ticks(), None::<Looks>, 0);
    while ticks() - began < LONGEST && done.strong_count() > 0 {
        let answers = unsafe { SendMessageTimeoutW(hwnd(window), WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 300, None) }.0 != 0;
        let now = if answers { photograph(window).map(|r| r.looks.clone()) } else { None };
        same = match (&now, &last) {
            (Some(now), Some(last)) if now.alike(last) && !now.bare(&before) => same + 1,
            _ => 0,
        };
        if same >= 2 {
            break;
        }
        last = now;
        std::thread::sleep(std::time::Duration::from_millis(110));
    }
    if let Some(all) = done.upgrade() && let Ok(mut all) = all.lock() {
        all.push(window);
    }
}

/// Every ordinary window that is seen on these screens, the front one first.
pub fn ordinary(screens: &[Four]) -> Vec<isize> {
    unsafe extern "system" fn each(window: HWND, l: LPARAM) -> BOOL {
        let (screens, out) = unsafe { &mut *(l.0 as *mut (&[Four], Vec<isize>)) };
        if usual(window) && screens.iter().any(|s| touch(s, &seen(window.0 as isize).0)) {
            out.push(window.0 as isize);
        }
        true.into()
    }
    let mut about = (screens, Vec::new());
    unsafe { _ = EnumWindows(Some(each), LPARAM(&mut about as *mut _ as isize)) };
    about.1
}

/// Whether an ordinary window lies beneath this one of ours, at this place of the screen.
pub fn beneath(own: isize, place: Four) -> bool {
    unsafe extern "system" fn each(window: HWND, l: LPARAM) -> BOOL {
        let (own, place, past, found) = unsafe { &mut *(l.0 as *mut (isize, Four, bool, bool)) };
        if window.0 as isize == *own {
            *past = true;
        } else if *past && usual(window) && touch(place, &seen(window.0 as isize).0) {
            let class = crate::tasks::class_of(window);
            *found = !class.starts_with("Dockt") || class == "DocktEdit";
        }
        (!*found).into()
    }
    let mut about = (own, place, false, false);
    unsafe { _ = EnumWindows(Some(each), LPARAM(&mut about as *mut _ as isize)) };
    about.3
}

/// A window that is seen among the ordinary ones: neither the desktop nor something that always lies on top.
fn usual(window: HWND) -> bool {
    unsafe {
        if !IsWindowVisible(window).as_bool() || IsIconic(window).as_bool() {
            return false;
        }
        let more = WINDOW_EX_STYLE(GetWindowLongPtrW(window, GWL_EXSTYLE) as u32);
        if more.contains(WS_EX_TOPMOST) {
            return false;
        }
        let mut cloaked = 0u32;
        _ = DwmGetWindowAttribute(window, DWMWA_CLOAKED, &mut cloaked as *mut _ as *mut _, 4);
        let mut r = RECT::default();
        _ = GetWindowRect(window, &mut r);
        if cloaked != 0 || r.right - r.left < 2 || r.bottom - r.top < 2 {
            return false;
        }
        !matches!(crate::tasks::class_of(window).as_str(), "Progman" | "WorkerW" | "DocktGlide" | "DocktDesk" | "DocktLive") && !unseen(window, more, &r)
    }
}

/// A window that is there for Windows but not for the eye: some programs lay an empty one over all screens, to draw on it
/// now and then. Its live picture is not empty but BLACK, and hid the wallpaper and every window under it.
fn unseen(window: HWND, more: WINDOW_EX_STYLE, r: &RECT) -> bool {
    unsafe {
        if more.contains(WS_EX_TRANSPARENT) {
            return true;
        }
        if more.contains(WS_EX_LAYERED) {
            let (mut alpha, mut how) = (255u8, LAYERED_WINDOW_ATTRIBUTES_FLAGS(0));
            if GetLayeredWindowAttributes(window, None, Some(&mut alpha), Some(&mut how)).is_ok() && how.contains(LWA_ALPHA) && alpha < 8 {
                return true;
            }
        }
        let screens = whole_screens(r);
        // What fills a screen is a program one can switch to, and what fills several at once is one that is being used.
        screens > 0 && !crate::tasks::on_taskbar(window) || screens > 1 && GetForegroundWindow() != window
    }
}

/// How many screens this covers wholly.
fn whole_screens(r: &RECT) -> usize {
    unsafe extern "system" fn each(_: HMONITOR, _: HDC, at: *mut RECT, l: LPARAM) -> BOOL {
        let (r, n) = unsafe { &mut *(l.0 as *mut (RECT, usize)) };
        let m = unsafe { *at };
        *n += (r.left <= m.left + 2 && r.top <= m.top + 2 && r.right >= m.right - 2 && r.bottom >= m.bottom - 2) as usize;
        true.into()
    }
    let mut about = (*r, 0usize);
    unsafe { _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut about as *mut _ as isize)) };
    about.1
}

/// A window that forbids pictures of itself: a live one of it would be black.
fn shy(window: isize) -> bool {
    let mut kept = 0u32;
    unsafe { GetWindowDisplayAffinity(hwnd(window), &mut kept) }.is_ok() && kept != 0
}

/// Puts these windows over each other again as they were, the front one first.
pub fn in_order(windows: &[isize]) {
    let there: Vec<HWND> = windows.iter().map(|w| hwnd(*w)).filter(|w| unsafe { IsWindowVisible(*w).as_bool() && !IsIconic(*w).as_bool() && !IsHungAppWindow(*w).as_bool() }).collect();
    let mut is = Vec::new();
    unsafe {
        let mut at = GetTopWindow(None).ok();
        while let Some(w) = at.filter(|w| !w.is_invalid()) {
            if there.contains(&w) {
                is.push(w);
            }
            at = GetWindow(w, GW_HWNDNEXT).ok();
        }
        if is == there {
            return;
        }
        for pair in there.windows(2) {
            _ = SetWindowPos(pair[1], Some(pair[0]), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOSENDCHANGING);
        }
    }
}

/// What lies under every window: the desktop with its picture and its icons, and our own things on it.
fn ground() -> Vec<(isize, Four)> {
    unsafe extern "system" fn each(window: HWND, l: LPARAM) -> BOOL {
        unsafe {
            let out = &mut *(l.0 as *mut Vec<(isize, Four)>);
            if IsWindowVisible(window).as_bool() && matches!(crate::tasks::class_of(window).as_str(), "Progman" | "WorkerW" | "DocktDesk" | "DocktLive") {
                let mut r = RECT::default();
                _ = GetWindowRect(window, &mut r);
                out.push((window.0 as isize, four(r)));
            }
        }
        true.into()
    }
    let mut out: Vec<(isize, Four)> = Vec::new();
    unsafe { _ = EnumWindows(Some(each), LPARAM(&mut out as *mut _ as isize)) };
    out.reverse();
    out
}

/// Puts a window of ours over all ordinary ones, but under everything that always lies on top. `over`: also over the
/// desktop when Windows shows that above everything; then it lies right under our own dock.
fn raise(own: isize, over: bool) {
    unsafe {
        let keep = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER;
        if over {
            // Under the lowest of our own things that lie on top: the dock, the notch, a panel.
            let mut under = None;
            let mut at = GetTopWindow(None).ok();
            while let Some(w) = at.filter(|w| !w.is_invalid() && WINDOW_EX_STYLE(GetWindowLongPtrW(*w, GWL_EXSTYLE) as u32).contains(WS_EX_TOPMOST)) {
                let class = crate::tasks::class_of(w);
                if class.starts_with("Dockt") && class != "DocktGlide" && IsWindowVisible(w).as_bool() {
                    under = Some(w);
                }
                at = GetWindow(w, GW_HWNDNEXT).ok();
            }
            _ = SetWindowPos(hwnd(own), Some(HWND_TOPMOST), 0, 0, 0, 0, keep);
            if let Some(under) = under {
                _ = SetWindowPos(hwnd(own), Some(under), 0, 0, 0, 0, keep);
            }
            return;
        }
        _ = SetWindowPos(hwnd(own), Some(HWND_TOPMOST), 0, 0, 0, 0, keep);
        _ = SetWindowPos(hwnd(own), Some(HWND_NOTOPMOST), 0, 0, 0, 0, keep);
    }
}

/// There for Windows, but not on the screen.
fn cloak(own: isize, on: bool) {
    let on: BOOL = on.into();
    unsafe { _ = DwmSetWindowAttribute(hwnd(own), DWMWA_CLOAK, &on as *const _ as *const _, 4) };
}

impl Stage {
    pub fn up(&self) -> bool {
        self.since > 0
    }

    /// Makes a few windows ahead, so that the first movement does not wait for them.
    /// Asks for still pictures of these windows, one after the other.
    pub fn print(&mut self, windows: &[isize]) {
        let new: Vec<isize> = windows.iter().copied().filter(|w| !self.asked.iter().any(|a| a.0 == *w) && self.hosts.iter().any(|h| h.window == *w && h.print.is_none())).collect();
        if new.is_empty() {
            return;
        }
        self.asked.extend(new.iter().map(|w| (*w, ticks())));
        let came = self.came.clone();
        std::thread::spawn(move || {
            for w in new {
                let raw = photograph(w);
                if let Ok(mut c) = came.lock() {
                    c.push((w, raw));
                }
            }
        });
    }

    /// Shows those that have come. True: some are still on their way, and not for so long that they are given up.
    pub fn printing(&mut self) -> bool {
        if self.asked.is_empty() {
            return false;
        }
        for (window, raw) in self.came.lock().map(|mut c| std::mem::take(&mut *c)).unwrap_or_default() {
            // One that was given up and comes after all shows the window as it was then.
            let wanted = self.asked.iter().any(|a| a.0 == window && ticks() - a.1 < WAITS);
            self.asked.retain(|a| a.0 != window);
            // It had not drawn itself yet when this was taken: the picture from before goes on.
            let kept = self.kept.iter().position(|k| k.0 == window).map(|n| self.kept.remove(n)).filter(|k| ticks() < k.2).map(|k| k.1);
            let raw = match (raw, kept) {
                (Some(raw), Some(kept)) if raw.looks.bare(&kept.looks) => Some(kept),
                (raw, kept) => raw.or(kept),
            };
            if let Some(raw) = raw.filter(|_| wanted) && let Some(h) = self.host(window) {
                h.take(raw);
            }
        }
        self.asked.iter().any(|a| ticks() - a.1 < WAITS)
    }

    /// Whether every program behind a still picture has drawn itself since this landing. Given up after a while.
    pub fn drew(&mut self, landed: u64) -> bool {
        if self.watch.as_ref().is_none_or(|w| w.0 != landed) {
            let done = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
            for h in &self.hosts {
                if let Some(raw) = &h.raw {
                    let (window, looks, done) = (h.window, raw.looks.clone(), std::sync::Arc::downgrade(&done));
                    std::thread::spawn(move || watch(window, looks, done));
                }
            }
            self.watch = Some((landed, done));
        }
        ticks() - landed >= LONGEST || self.hosts.iter().all(|h| h.raw.is_none() || self.done(h.window))
    }

    fn done(&self, window: isize) -> bool {
        self.watch.as_ref().is_some_and(|w| w.1.lock().is_ok_and(|all| all.contains(&window)))
    }

    /// Pictures that were kept for a next movement are let go once there was none.
    pub fn forget(&mut self) {
        self.kept.retain(|k| ticks() < k.2);
        self.slow.retain(|w| unsafe { IsWindow(Some(hwnd(*w))) }.as_bool());
    }

    pub fn printed(&self, window: isize) -> bool {
        self.hosts.iter().any(|h| h.window == window && h.print.is_some())
    }

    pub fn prepare(&mut self) {
        while self.spare.len() + self.hosts.len() < 8 {
            let own = sheet(true);
            if own == 0 {
                return;
            }
            self.spare.push(own);
        }
        if self.flat.is_empty() && self.backs.is_empty() {
            self.flat.push(sheet(false));
        }
    }

    pub fn host(&mut self, window: isize) -> Option<&mut Host> {
        self.hosts.iter_mut().find(|h| h.window == window)
    }

    /// A live picture of this window, where the window is. None: Windows gives none.
    pub fn add(&mut self, window: isize) -> Option<&mut Host> {
        if let Some(i) = self.hosts.iter().position(|h| h.window == window) {
            return Some(&mut self.hosts[i]);
        }
        let own = self.spare.pop().unwrap_or_else(|| sheet(true));
        let thumb = unsafe { DwmRegisterThumbnail(hwnd(own), hwnd(window)) }.unwrap_or(0);
        if own == 0 || thumb == 0 {
            if own != 0 {
                self.spare.push(own);
            }
            return None;
        }
        unsafe { SetWindowLongPtrW(hwnd(own), GWLP_USERDATA, window) };
        let (at, edge) = seen(window);
        let mut whole = RECT::default();
        let size = unsafe {
            _ = GetWindowRect(hwnd(window), &mut whole);
            DwmQueryThumbnailSourceSize(thumb)
        }
        .unwrap_or_default();
        let (outer, eye) = ((whole.right - whole.left) as f32, at[2] - at[0]);
        let whole = outer > 200. && size.cx as f32 == outer && outer != eye;
        let dots = if size.cx > 0 && outer > 200. && eye > 100. { size.cx as f32 / if whole { outer } else { eye } } else { 1. };
        let dots = if (dots - 1.).abs() < 0.03 { 1. } else { dots };
        self.hosts.push(Host { own, thumbs: [thumb, 0, 0, 0], window, at, there: 1., zoom: true, within: None, edge, dots, whole, drawn: None, still: 0, into: [0.; 2], print: None, raw: None });
        // It has not drawn itself since the last movement: its picture from before goes on at once.
        if let Some(n) = self.kept.iter().position(|k| k.0 == window && ticks() < k.2) {
            let raw = self.kept.remove(n).1;
            if let Some(h) = self.hosts.last_mut() {
                h.take(raw);
            }
        }
        self.hosts.last_mut()
    }

    /// All of it goes but the still pictures of these windows.
    pub fn only(&mut self, windows: &[isize]) {
        self.narrow = true;
        self.over = false;
        self.beside();
        unsafe { _ = DwmFlush() };
        let mut i = 0;
        while i < self.hosts.len() {
            if windows.contains(&self.hosts[i].window) {
                i += 1;
            } else {
                unsafe { _ = ShowWindow(hwnd(self.hosts[i].own), SW_HIDE) };
                self.remove(i);
            }
        }
        self.uncover();
        self.beside();
    }

    /// Each still picture lies right over its own window, wherever that is among the others. False: a window is gone or
    /// was put away.
    pub fn beside(&mut self) -> bool {
        let mut well = true;
        for h in self.hosts.iter_mut().filter(|h| h.print.is_some()) {
            unsafe {
                let (own, real) = (hwnd(h.own), hwnd(h.window));
                if !IsWindow(Some(real)).as_bool() || IsIconic(real).as_bool() {
                    well = false;
                    continue;
                }
                h.at = seen(h.window).0;
                h.show();
                let top = |w: HWND| GetWindowLongPtrW(w, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0;
                match GetWindow(real, GW_HWNDPREV) {
                    Ok(before) if before == own && !top(own) => {}
                    Ok(before) if !before.is_invalid() && before != own && !top(before) => _ = SetWindowPos(own, Some(before), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER),
                    _ => _ = SetWindowPos(own, Some(HWND_NOTOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER),
                }
            }
        }
        well
    }

    /// Covers these screens with the desktop and every window on them, just as they are. Called again it takes in what
    /// is new and puts all in the right order. False: a window has no picture, so nothing is covered.
    pub fn cover(&mut self, screens: &[isize]) -> bool {
        self.narrow = false;
        let rects: Vec<Four> = screens.iter().map(|s| monitor(*s).0).collect();
        let order = ordinary(&rects);
        if order.iter().any(|w| shy(*w)) {
            self.down();
            return false;
        }
        for w in &order {
            if self.add(*w).is_none() && !unsafe { IsWindow(Some(hwnd(*w))) }.as_bool() {
                continue;
            }
            if self.host(*w).is_none() {
                self.down();
                return false;
            }
        }
        let new: Vec<usize> = (0..screens.len()).filter(|&i| !self.backs.iter().any(|b| b.screen == screens[i])).collect();
        if !new.is_empty() {
            let ground = ground();
            for i in new {
                let own = self.flat.pop().unwrap_or_else(|| sheet(false));
                let at = rects[i];
                let mut thumbs = Vec::new();
                for (window, r) in ground.iter().filter(|g| touch(&g.1, &at)) {
                    if let Ok(t) = unsafe { DwmRegisterThumbnail(hwnd(own), hwnd(*window)) } {
                        // Asked for by its place: with several screens Windows takes the desktop's picture to be only
                        // as large as the first of them, and would draw that out over all.
                        let (l, top, right, b) = (r[0].max(at[0]), r[1].max(at[1]), r[2].min(at[2]), r[3].min(at[3]));
                        let part = |x: f32, y: f32| RECT { left: (l - x) as i32, top: (top - y) as i32, right: (right - x) as i32, bottom: (b - y) as i32 };
                        piece(t, Some((part(r[0], r[1]), part(at[0], at[1]))), 255);
                        thumbs.push(t);
                    }
                }
                unsafe { _ = SetWindowPos(hwnd(own), None, at[0] as i32, at[1] as i32, (at[2] - at[0]) as i32, (at[3] - at[1]) as i32, SWP_NOZORDER | SWP_NOACTIVATE) };
                self.backs.push(Back { own, screen: screens[i], thumbs });
            }
        }
        // The front window last, so that it ends up over the others.
        let place = |w: isize| order.iter().position(|o| *o == w).unwrap_or(usize::MAX);
        self.hosts.sort_by_key(|h| std::cmp::Reverse(place(h.window)));
        self.lift();
        if self.since == 0 {
            self.since = ticks().max(1);
        }
        true
    }

    /// Everything of ours over the ordinary windows, in order, and seen.
    pub fn lift(&mut self) {
        for h in &mut self.hosts {
            h.show();
        }
        unsafe {
            // Under the dock the last one put there lies highest, as on top of all.
            let backs: Vec<isize> = self.backs.iter().map(|b| b.own).collect();
            let hosts: Vec<isize> = self.hosts.iter().flat_map(|h| [h.own, h.still]).filter(|w| *w != 0).collect();
            // The highest goes up first and every other one right beneath the one before it, the covers last. From below,
            // the covers would lie over all the pictures for a moment, and the screen showed the bare desktop. While a
            // line is pulled this comes with every movement of the hand: nothing is touched that lies right already.
            let order: Vec<isize> = backs.iter().chain(&hosts).rev().copied().collect();
            let right = !self.over
                && order.windows(2).all(|two| GetWindow(hwnd(two[0]), GW_HWNDNEXT).is_ok_and(|w| w.0 as isize == two[1]))
                && order.first().is_none_or(|w| GetWindowLongPtrW(hwnd(*w), GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 == 0)
                && !self.buried();
            if !right && let Some(first) = order.first() {
                raise(*first, self.over);
                for two in order.windows(2) {
                    _ = SetWindowPos(hwnd(two[1]), Some(hwnd(two[0])), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
                }
            }
            // The pictures of the windows are seen first, where the windows are, and only then what covers the windows
            // themselves: the other way round the screen would be empty for a moment. The covers are made ready unseen,
            // so that their picture of the desktop is there when they are.
            let hidden = |own: &&isize| !IsWindowVisible(hwnd(**own)).as_bool();
            let (new, covers): (Vec<isize>, Vec<isize>) = (hosts.iter().filter(hidden).copied().collect(), backs.iter().filter(hidden).copied().collect());
            covers.iter().for_each(|own| cloak(*own, true));
            new.iter().chain(&covers).for_each(|own| _ = ShowWindow(hwnd(*own), SW_SHOWNOACTIVATE));
            if !covers.is_empty() {
                _ = DwmFlush();
                _ = DwmFlush();
                covers.iter().for_each(|own| cloak(*own, false));
            }
        }
    }

    /// Whether an ordinary window has come over ours since.
    pub fn buried(&self) -> bool {
        let Some(top) = self.hosts.last().map(|h| h.own) else { return false };
        unsafe {
            let mut at = GetWindow(hwnd(top), GW_HWNDPREV);
            while let Ok(w) = at {
                if w.is_invalid() {
                    break;
                }
                if usual(w) {
                    return true;
                }
                at = GetWindow(w, GW_HWNDPREV);
            }
        }
        false
    }

    /// Brings one picture over all the others.
    pub fn front(&mut self, window: isize) {
        if let Some(i) = self.hosts.iter().position(|h| h.window == window) {
            let h = self.hosts.remove(i);
            raise(h.own, self.over);
            self.hosts.push(h);
        }
    }

    /// One picture of the screen: every host where it is now.
    pub fn draw(&mut self) {
        for h in &mut self.hosts {
            h.show();
        }
    }

    /// Takes away the pictures of windows that are gone.
    pub fn clean(&mut self) {
        let mut i = 0;
        while i < self.hosts.len() {
            if unsafe { IsWindow(Some(hwnd(self.hosts[i].window))) }.as_bool() { i += 1 } else { self.remove(i) }
        }
    }

    fn remove(&mut self, i: usize) {
        let mut h = self.hosts.remove(i);
        h.free();
        self.spare.push(h.own);
    }

    pub fn drop_host(&mut self, window: isize) {
        if let Some(i) = self.hosts.iter().position(|h| h.window == window) {
            self.remove(i);
        }
    }

    /// Still pictures over those that stay at the edge, for as long as the windows themselves are put away.
    pub fn freeze(&mut self) {
        self.hosts.iter_mut().for_each(Host::freeze);
        self.lift();
        // They are on the screen before anything beneath them changes.
        unsafe { _ = DwmFlush() };
    }

    pub fn thaw(&mut self) {
        self.hosts.iter_mut().for_each(Host::thaw);
    }

    /// The covers go, the pictures stay: for windows that were moved aside.
    pub fn uncover(&mut self) {
        for mut b in self.backs.drain(..) {
            unsafe {
                _ = ShowWindow(hwnd(b.own), SW_HIDE);
                b.thumbs.drain(..).for_each(|t| _ = DwmUnregisterThumbnail(t));
            }
            self.flat.push(b.own);
        }
    }

    /// All of it goes at once, in one step, and the real windows are there.
    pub fn down(&mut self) {
        let all: Vec<isize> = self.hosts.iter().rev().map(|h| h.own).chain(self.backs.iter().map(|b| b.own)).collect();
        unsafe {
            if let Ok(mut together) = BeginDeferWindowPos(all.len() as i32) {
                for own in &all {
                    match DeferWindowPos(together, hwnd(*own), None, 0, 0, 0, 0, SWP_HIDEWINDOW | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) {
                        Ok(t) => together = t,
                        Err(_) => break,
                    }
                }
                _ = EndDeferWindowPos(together);
            }
        }
        for n in 0..self.hosts.len() {
            let window = self.hosts[n].window;
            if self.slow.contains(&window) && !self.done(window) && let Some(raw) = self.hosts[n].raw.take() {
                self.kept.retain(|k| k.0 != window);
                self.kept.push((window, raw, ticks() + KEPT));
            }
        }
        self.watch = None;
        self.narrow = false;
        while !self.hosts.is_empty() {
            self.remove(self.hosts.len() - 1);
        }
        self.uncover();
        self.asked.clear();
        self.since = 0;
    }
}

/// Windows' own coming and going of a window, off or as it was, so that ours is the only one that is seen.
pub fn plain(window: isize, on: bool) {
    let on: BOOL = on.into();
    unsafe { _ = DwmSetWindowAttribute(hwnd(window), DWMWA_TRANSITIONS_FORCEDISABLED, &on as *const _ as *const _, 4) };
}

#[cfg(test)]
mod tests {
    use super::{Looks, fit};

    #[test]
    fn a_picture_is_never_pulled_out_of_shape() {
        // Its frame is smaller: it is cut off. Larger: the rest is left over.
        assert_eq!(fit([800., 600.], [500., 400.], false), (1., [500., 400.]));
        assert_eq!(fit([800., 600.], [1000., 400.], false), (1., [800., 400.]));
        // On its way to the dock it is smaller as a whole, and fills its frame.
        assert_eq!(fit([800., 600.], [80., 80.], true), (80. / 600., [80. / (80. / 600.); 2]));
        assert_eq!(fit([800., 600.], [800., 600.], true), (1., [800., 600.]));
    }

    /// A window with lines all over it, as a program draws itself, or only at its rim.
    fn drawn(wide: usize, tall: usize, rim: bool, step: usize) -> Looks {
        let all: Vec<u32> = (0..wide * tall).map(|n| {
            let (x, y) = (n % wide, n / wide);
            if (!rim || x > wide * 4 / 5) && (x / step + y / step) % 2 == 0 { 0xFFFFFF } else { 0x323232 }
        }).collect();
        Looks::of(&all, wide, tall)
    }

    #[test]
    fn an_empty_window_is_told_from_one_that_is_drawn() {
        let before = drawn(900, 700, false, 7);
        assert!(drawn(900, 700, true, 7).bare(&before));
        assert!(Looks::of(&vec![0x323232; 900 * 700], 900, 700).bare(&before));
        // In another size there is as much to see.
        assert!(!drawn(600, 700, false, 7).bare(&before));
        assert!(before.alike(&drawn(900, 700, false, 7)) && !before.alike(&drawn(900, 700, true, 7)));
    }
}
