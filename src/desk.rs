//! Widgets on the desktop itself: the time, the month, the weather, the song, the PC and the things to do, each a
//! card in the chosen look that lies on the desktop under every window. They are carried with the mouse and settle on
//! a quiet grid; the other mouse button changes their size, takes them away or adds another.
use crate::base::*;
use crate::look::*;
use crate::settings::{Settings, folder};
use std::cell::RefCell;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

pub const CLASS: PCWSTR = w!("DocktDesk");
/// Writes what stands on the desktop into `desk.txt`'s neighbour `desk-state.txt`, for the tests.
pub const WM_STATE: u32 = WM_APP + 110;
const WM_CHOSEN: u32 = WM_APP + 111;
/// The settings changed: the look is read again.
pub const WM_READ: u32 = WM_APP + 112;
const WM_MOUSELEAVE: u32 = 0x02A3;

/// Every kind: its name in the file, what people read, and how wide and tall it is at its largest.
pub const KINDS: [(&str, &str, f32, f32); 6] = [
    // One width for all, and heights of one or two rows with the room between them: side by side or stacked,
    // their edges line up.
    ("clock", "Clock", 336., 168.),
    ("calendar", "Calendar", 336., 352.),
    ("weather", "Weather", 336., 168.),
    ("song", "Now playing", 336., 168.),
    ("pc", "This PC", 336., 168.),
    ("todo", "To do", 336., 352.),
];
/// How much of that the three sizes take.
const SIZES: [f32; 3] = [0.64, 0.8, 1.];
/// The grid they settle on, and the room they keep from the edge of the screen, in pixels of the screen.
const GRID: i32 = 12;
/// The room cards keep from each other and from the icons of the desktop.
const ROOM: i32 = 16;
const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

#[derive(Clone, Copy, PartialEq)]
enum Hit {
    Previous,
    Play,
    Next,
    Done(usize),
    /// The line for a new task.
    Add,
}

struct Widget {
    hwnd: HWND,
    canvas: Canvas,
    kind: usize,
    size: usize,
    /// Held down: where in the window, and whether it has been carried from its place.
    held: Option<(i32, i32)>,
    carried: bool,
    /// On its way to the place it settles on.
    aim: Option<(i32, i32)>,
    zones: Vec<(Rect, Hit)>,
    hot: Option<Hit>,
    cover: Option<(String, ID2D1Bitmap)>,
    born: u64,
    /// Lifted above the desktop while Windows shows the desktop over everything.
    raised: bool,
    /// Until when it looks whether the desktop was laid over it.
    look_until: u64,
    /// The to-do widget's line for a new task.
    typed: String,
    line: crate::field::Field,
}

struct Desk {
    look: Look,
    square: bool,
    widgets: Vec<Widget>,
}

thread_local! {
    static THE: RefCell<Option<Desk>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Desk) -> R) -> Option<R> {
    THE.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(f)))
}

fn file() -> String {
    join(&folder(), "desk.txt")
}

/// Which kinds stand on the desktop now.
pub fn shown() -> Vec<&'static str> {
    with(|d| d.widgets.iter().map(|w| KINDS[w.kind].0).collect()).unwrap_or_default()
}

impl Desk {
    fn save(&self) {
        let mut out = String::new();
        for w in &self.widgets {
            let mut at = RECT::default();
            unsafe { _ = GetWindowRect(w.hwnd, &mut at) };
            let (x, y) = w.aim.unwrap_or((at.left, at.top));
            out += &format!("{}\t{}\t{}\t{}\r\n", KINDS[w.kind].0, x, y, w.size);
        }
        _ = std::fs::write(file(), out);
    }

    fn add(&mut self, kind: usize, at: Option<(i32, i32)>, size: usize) {
        if self.widgets.iter().any(|w| w.kind == kind) {
            return;
        }
        unsafe {
            let instance = GetModuleHandleW(None).unwrap_or_default();
            let style = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP;
            let Ok(hwnd) = CreateWindowExW(style, CLASS, &h(crate::NAME), WS_POPUP, 0, 0, 100, 100, None, None, Some(instance.into()), None) else { return };
            let theme = Settings::load().theme_of(crate::settings::DESK);
            let Ok(canvas) = Canvas::new(hwnd, &theme) else { return };
            let mut widget = Widget { hwnd, canvas, kind, size: size.min(2), held: None, carried: false, aim: None, zones: Vec::new(), hot: None, cover: None, born: ticks(), typed: String::new(), line: Default::default(), raised: false, look_until: 0 };
            // A new one takes the first free place down the right side of the screen.
            let area = work_area();
            let (w, h) = widget.pixels();
            let (x, y) = at.unwrap_or_else(|| {
                let mut y = area.top + 2 * GRID;
                for other in &self.widgets {
                    let mut o = RECT::default();
                    _ = GetWindowRect(other.hwnd, &mut o);
                    if o.right > area.right - w - 4 * GRID {
                        y = y.max(o.bottom + GRID);
                    }
                }
                (area.right - w - 2 * GRID, y.min(area.bottom - h - GRID))
            });
            widget.place(x, y);
            _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            crate::beat::on(hwnd, 1);
            SetTimer(Some(hwnd), 2, 1000, None);
            self.widgets.push(widget);
        }
    }

    /// Everything finds its place: the card that was let go (or, with none, each in turn) stays clear of the icons
    /// of the desktop, and a card that lies under another moves aside, down or to the side, whichever is nearer.
    fn arrange(&mut self, moved: Option<usize>) {
        let icons = icons();
        let scale = self.widgets.first().map_or(1., |w| unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(w.hwnd) } as f32 / 96.);
        let room = (ROOM as f32 * scale) as i32;
        let area = work_area();
        let mut rects: Vec<RECT> = self.widgets.iter().map(|w| {
            let mut at = RECT::default();
            unsafe { _ = GetWindowRect(w.hwnd, &mut at) };
            let (x, y) = w.aim.unwrap_or((at.left, at.top));
            let (wide, tall) = w.pixels();
            RECT { left: x, top: y, right: x + wide, bottom: y + tall }
        }).collect();
        let before = rects.clone();
        // The one that was let go keeps its place; the others give way in the order they stand.
        let mut order: Vec<usize> = (0..rects.len()).collect();
        if let Some(m) = moved.filter(|m| *m < rects.len()) {
            order.retain(|i| *i != m);
            order.insert(0, m);
        }
        let hits = |a: &RECT, b: &RECT, by: i32| a.left < b.right + by && b.left < a.right + by && a.top < b.bottom + by && b.top < a.bottom + by;
        let held = |r: &mut RECT| {
            let (w, h) = (r.right - r.left, r.bottom - r.top);
            r.left = r.left.clamp(area.left + GRID, (area.right - w - GRID).max(area.left + GRID));
            r.top = r.top.clamp(area.top + GRID, (area.bottom - h - GRID).max(area.top + GRID));
            (r.right, r.bottom) = (r.left + w, r.top + h);
        };
        for _ in 0..6 {
            for (n, &i) in order.iter().enumerate() {
                // Clear of the icons: to the right of the ones it lies on.
                for _ in 0..8 {
                    let Some(edge) = icons.iter().filter(|c| hits(&rects[i], c, 0)).map(|c| c.right).max() else { break };
                    let w = rects[i].right - rects[i].left;
                    if edge + room + w > area.right {
                        break;
                    }
                    (rects[i].left, rects[i].right) = (edge + room, edge + room + w);
                }
                // Clear of the cards that come before it.
                for &j in &order[..n] {
                    if !hits(&rects[i], &rects[j], room) {
                        continue;
                    }
                    let (w, h) = (rects[i].right - rects[i].left, rects[i].bottom - rects[i].top);
                    let (down, right) = (rects[j].bottom + room - rects[i].top, rects[j].right + room - rects[i].left);
                    let (up, left) = (rects[i].bottom + room - rects[j].top, rects[i].right + room - rects[j].left);
                    // The nearest way out that stays on the screen.
                    let mut ways = vec![(down, 0, down, rects[i].bottom + down <= area.bottom), (right, right, 0, rects[i].right + right <= area.right), (up, 0, -up, rects[i].top - up >= area.top), (left, -left, 0, rects[i].left - left >= area.left)];
                    ways.retain(|w| w.3);
                    ways.sort_by_key(|w| w.0);
                    if let Some(&(_, dx, dy, _)) = ways.first() {
                        rects[i] = RECT { left: rects[i].left + dx, top: rects[i].top + dy, right: rects[i].left + dx + w, bottom: rects[i].top + dy + h };
                    }
                }
                held(&mut rects[i]);
            }
        }
        for (i, w) in self.widgets.iter_mut().enumerate() {
            if rects[i].left != before[i].left || rects[i].top != before[i].top {
                w.aim = Some((rects[i].left, rects[i].top));
                crate::beat::on(w.hwnd, 1);
            }
        }
    }

    fn remove(&mut self, hwnd: HWND) {
        if let Some(n) = self.widgets.iter().position(|w| w.hwnd == hwnd) {
            let w = self.widgets.remove(n);
            unsafe {
                crate::beat::off(w.hwnd, 1);
                _ = DestroyWindow(w.hwnd);
            }
        }
        self.save();
    }
}

/// Where the icons of the desktop lie, on the screen. Empty when they are hidden or Windows does not say.
fn icons() -> Vec<RECT> {
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Shell::Common::ITEMIDLIST;
    use windows::Win32::UI::Shell::*;
    let mut found = Vec::new();
    unsafe {
        let look = || -> Result<Vec<RECT>> {
            let mut found = Vec::new();
            let windows: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
            let mut hwnd = 0i32;
            use windows::Win32::System::Variant::{VARIANT, VT_I4};
            // The desktop among the places of the shell: the whole number 0.
            let mut desktop = VARIANT::default();
            (*desktop.Anonymous.Anonymous).vt = VT_I4;
            let none = VARIANT::default();
            let shown = windows.FindWindowSW(&desktop, &none, SWC_DESKTOP, &mut hwnd, SWFO_NEEDDISPATCH)?;
            let provider: IServiceProvider = shown.cast()?;
            let browser: IShellBrowser = provider.QueryService(&SID_STopLevelBrowser)?;
            let view = browser.QueryActiveShellView()?;
            let folder: IFolderView2 = view.cast()?;
            if folder.GetCurrentFolderFlags()? & FWF_NOICONS.0 as u32 != 0 {
                return Ok(found);
            }
            let mut step = POINT::default();
            _ = folder.GetSpacing(&mut step);
            let (step_x, step_y) = (if step.x > 0 { step.x } else { 76 }, if step.y > 0 { step.y } else { 100 });
            // The list of icons spans every screen: its corner is the corner of all of them together.
            let (ox, oy) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN));
            let all: IEnumIDList = folder.Items(SVGIO_ALLVIEW)?;
            loop {
                let mut one: [*mut ITEMIDLIST; 1] = [std::ptr::null_mut()];
                let mut got = 0u32;
                if all.Next(&mut one, Some(&mut got)).is_err() || got == 0 || one[0].is_null() {
                    break;
                }
                if let Ok(at) = folder.GetItemPosition(one[0]) {
                    found.push(RECT { left: ox + at.x, top: oy + at.y, right: ox + at.x + step_x, bottom: oy + at.y + step_y });
                }
                CoTaskMemFree(Some(one[0] as *const _));
                if found.len() > 600 {
                    break;
                }
            }
            Ok(found)
        };
        if let Ok(list) = look() {
            found = list;
        }
    }
    found
}

fn work_area() -> RECT {
    let mut area = RECT::default();
    unsafe { _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut area as *mut _ as *mut _), Default::default()) };
    area
}

impl Widget {
    /// Its width and height in pixels of the screen.
    fn pixels(&self) -> (i32, i32) {
        self.canvas.fit(SIZES[self.size]);
        let s = unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(self.hwnd) } as f32 / 96. * SIZES[self.size];
        ((KINDS[self.kind].2 * s).round() as i32, (KINDS[self.kind].3 * s).round() as i32)
    }

    fn place(&mut self, x: i32, y: i32) {
        let (w, h) = self.pixels();
        unsafe { _ = SetWindowPos(self.hwnd, Some(if self.raised { HWND_TOP } else { HWND_BOTTOM }), x, y, w, h, SWP_NOACTIVATE) };
        self.canvas.resize();
    }

    fn redraw(&self) {
        unsafe { _ = InvalidateRect(Some(self.hwnd), None, false) }
    }

    /// Where it settles when let go at this place: on the grid, and inside the screen it is on.
    fn settled(&self, x: i32, y: i32) -> (i32, i32) {
        let (w, h) = self.pixels();
        let mut about = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        unsafe { _ = GetMonitorInfoW(MonitorFromPoint(POINT { x: x + w / 2, y: y + h / 2 }, MONITOR_DEFAULTTONEAREST), &mut about) };
        let area = about.rcWork;
        let snap = |v: i32, from: i32| from + ((v - from) as f32 / GRID as f32).round() as i32 * GRID;
        (snap(x, area.left).clamp(area.left + GRID, (area.right - w - GRID).max(area.left + GRID)), snap(y, area.top).clamp(area.top + GRID, (area.bottom - h - GRID).max(area.top + GRID)))
    }

    /// One step on its way to where it settles. False when it has arrived.
    fn step(&mut self) -> bool {
        let Some((ax, ay)) = self.aim else { return ticks() - self.born < 500 };
        let mut at = RECT::default();
        unsafe { _ = GetWindowRect(self.hwnd, &mut at) };
        let (dx, dy) = (ax - at.left, ay - at.top);
        if dx.abs() <= 1 && dy.abs() <= 1 {
            unsafe { _ = SetWindowPos(self.hwnd, None, ax, ay, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
            self.aim = None;
            return false;
        }
        let near = |d: i32| if d == 0 { 0 } else { ((d as f32 * 0.28) as i32).abs().max(1) * d.signum() };
        unsafe { _ = SetWindowPos(self.hwnd, None, at.left + near(dx), at.top + near(dy), 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
        true
    }

    fn at(&self, l: LPARAM) -> Option<Hit> {
        let s = self.canvas.scale();
        let p = dot(self.canvas.flip_x((l.0 & 0xFFFF) as i16 as f32 / s), (l.0 >> 16 & 0xFFFF) as i16 as f32 / s);
        self.zones.iter().find(|z| z.0.has(p)).map(|z| z.1)
    }

    fn paint(&mut self, look: &Look, square: bool) {
        // It comes softly, growing a little.
        let come = crate::peek::ease((ticks() - self.born) as f32 / 320.);
        if !self.canvas.begin(rgb(0, 0.)) {
            return;
        }
        self.canvas.touched(self.hot.and_then(|h| self.zones.iter().rev().find(|z| z.1 == h).map(|z| z.0)));
        if self.canvas.lost.replace(false) {
            self.cover = None;
        }
        let (w, h) = (KINDS[self.kind].2, KINDS[self.kind].3);
        self.canvas.mirror(crate::words::arabic(), w);
        self.canvas.veil(come);
        let whole = rect(0., 0., w, h);
        self.canvas.surface(whole, if square { 0. } else { 26. }, look);
        // Carried: a little lit, so that it reads as lifted.
        if self.carried {
            self.canvas.fill(whole, alpha(look.text, 0.05), if square { 0. } else { 26. });
        }
        let glance = crate::bar::glance().unwrap_or_default();
        let pad = 22.;
        let inner = whole.inset(pad, pad - 4.);
        let mut zones = Vec::new();
        let round = |r: f32| if square { 0. } else { r };
        match KINDS[self.kind].0 {
            "clock" => {
                let (time, _) = crate::bar::clock_now(false);
                let mut now = unsafe { GetLocalTime() };
                now.wMonth = now.wMonth.clamp(1, 12);
                // The figures large, what comes after them (AM, PM) small beside.
                let (figures, rest) = time.split_once(' ').map_or((time.as_str(), ""), |(a, b)| (a, b));
                self.canvas.large(figures, rect(inner.l, inner.t, inner.r, inner.t + 86.), 72., true, look.text, Align::Left);
                if !rest.is_empty() {
                    self.canvas.large(rest, rect(inner.l, inner.t + 8., inner.r, inner.t + 40.), 20., true, look.dim, Align::Right);
                }
                let day = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"][now.wDayOfWeek.min(6) as usize];
                let date = format!("{}, {} {}", crate::words::said(day), now.wDay, crate::words::said(MONTHS[now.wMonth as usize - 1]));
                self.canvas.large(&date, rect(inner.l + 2., inner.t + 92., inner.r, inner.b), 19., false, look.dim, Align::Left);
            }
            "calendar" => {
                let now = unsafe { GetLocalTime() };
                let (year, month, today) = (now.wYear as i32, now.wMonth.clamp(1, 12) as usize, now.wDay as i32);
                let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
                let days = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][month - 1];
                // The day of the week the first of the month falls on, counted from Sunday.
                let first = (now.wDayOfWeek as i32 - (today - 1) % 7 + 7) % 7;
                self.canvas.large(&crate::words::said(MONTHS[month - 1]), rect(inner.l + 4., inner.t, inner.r, inner.t + 34.), 22., true, look.text, Align::Left);
                self.canvas.large(&year.to_string(), rect(inner.l, inner.t, inner.r - 4., inner.t + 34.), 18., false, look.dim, Align::Right);
                let cell = (inner.w()) / 7.;
                let top = inner.t + 44.;
                for (n, letter) in ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"].iter().enumerate() {
                    self.canvas.text_in(letter, rect(inner.l + n as f32 * cell, top, inner.l + (n + 1) as f32 * cell, top + 24.), Font::Small, look.faint, Align::Center, false);
                }
                let rows = ((first + days) as f32 / 7.).ceil();
                let each = ((inner.b - top - 28.) / rows).min(42.);
                for day in 1..=days {
                    let at = first + day - 1;
                    let c = rect(inner.l + (at % 7) as f32 * cell, top + 28. + (at / 7) as f32 * each, inner.l + (at % 7 + 1) as f32 * cell, top + 28. + (at / 7 + 1) as f32 * each);
                    if day == today {
                        let half = (each.min(cell) / 2. - 2.).min(17.);
                        let (cx, cy) = ((c.l + c.r) / 2., (c.t + c.b) / 2.);
                        self.canvas.fill(rect(cx - half, cy - half, cx + half, cy + half), look.accent, round(half));
                    }
                    self.canvas.text_in(&day.to_string(), c, if day == today { Font::Strong } else { Font::Body }, if day == today { look.on_accent } else { look.text }, Align::Center, false);
                }
            }
            "weather" => {
                if glance.weather.town.is_empty() {
                    self.canvas.icon(0xE753, rect(inner.l, inner.t + 6., inner.l + 56., inner.t + 62.), 40., look.faint);
                    self.canvas.large(&crate::words::said("Weather"), rect(inner.l + 70., inner.t + 6., inner.r, inner.t + 62.), 24., true, look.text, Align::Left);
                    self.canvas.text_in("Choose a city", rect(inner.l, inner.t + 74., inner.r, inner.b), Font::Body, look.dim, Align::Left, true);
                } else {
                    let (sky, sign) = crate::weather::sky(glance.weather.code);
                    self.canvas.large(&format!("{:.0}°", glance.weather.degrees), rect(inner.l, inner.t, inner.r, inner.t + 86.), 72., true, look.text, Align::Left);
                    self.canvas.icon(sign, rect(inner.r - 72., inner.t + 8., inner.r, inner.t + 80.), 52., look.text);
                    self.canvas.large(&format!("{}  ·  {}", crate::words::said(sky), glance.town), rect(inner.l + 2., inner.t + 92., inner.r, inner.b), 19., false, look.dim, Align::Left);
                }
            }
            "song" => {
                // The cover keeps the same room on three sides and rounds with the card.
                let art = rect(whole.l + 14., whole.t + 14., whole.l + h - 14., whole.b - 14.);
                match &glance.song {
                    Some(song) => {
                        if self.cover.as_ref().is_none_or(|c| c.0 != song.title) {
                            self.cover = crate::bar::cover().and_then(|p| self.canvas.bitmap(&p)).map(|b| (song.title.clone(), b));
                        }
                        match &self.cover {
                            Some((_, cover)) => self.canvas.picture(cover, art, round(crate::rules::inner(26., 14.)), 1.),
                            None => {
                                self.canvas.fill(art, alpha(look.text, 0.08), round(crate::rules::inner(26., 14.)));
                                self.canvas.icon(0xE8D6, art, 40., look.faint);
                            }
                        }
                        let x = art.r + 18.;
                        self.canvas.large(&song.title, rect(x, inner.t + 2., inner.r, inner.t + 32.), 20., true, look.text, Align::Left);
                        self.canvas.large(&song.artist, rect(x, inner.t + 32., inner.r, inner.t + 58.), 16., false, look.dim, Align::Left);
                        let keys = [(Hit::Previous, 0xE892u16), (Hit::Play, if song.playing { 0xE769 } else { 0xE768 }), (Hit::Next, 0xE893)];
                        for (n, (hit, sign)) in keys.into_iter().enumerate() {
                            let b = rect(x - 6. + n as f32 * 52., inner.t + 74., x + 38. + n as f32 * 52., inner.t + 118.);
                            if self.hot == Some(hit) {
                                self.canvas.fill(b, look.selected, round(22.));
                            }
                            self.canvas.icon(sign, b, if hit == Hit::Play { 24. } else { 18. }, look.text);
                            zones.push((b, hit));
                        }
                    }
                    None => {
                        self.cover = None;
                        self.canvas.fill(art, alpha(look.text, 0.08), round(crate::rules::inner(26., 14.)));
                        self.canvas.icon(0xE8D6, art, 40., look.faint);
                        self.canvas.large(&crate::words::said("Nothing playing"), rect(art.r + 18., art.t, inner.r, art.b), 20., true, look.dim, Align::Left);
                    }
                }
            }
            "pc" => {
                let mut lines = vec![("CPU", glance.now.processor), ("RAM", glance.now.memory)];
                if let Some(b) = glance.now.battery {
                    lines.push(("Battery", b));
                }
                let each = inner.h() / lines.len() as f32;
                for (n, (name, part)) in lines.iter().enumerate() {
                    let row = rect(inner.l, inner.t + n as f32 * each, inner.r, inner.t + (n + 1) as f32 * each);
                    let mid = (row.t + row.b) / 2.;
                    self.canvas.large(&crate::words::said(name), rect(row.l, row.t, row.l + 90., row.b), 18., true, look.text, Align::Left);
                    self.canvas.large(&format!("{part}%"), rect(row.r - 70., row.t, row.r, row.b), 18., false, look.dim, Align::Right);
                    let bar = rect(row.l + 92., mid - 5., row.r - 76., mid + 5.);
                    self.canvas.fill(bar, alpha(look.text, 0.12), round(5.));
                    let warm = *name != "Battery" && *part > 90 || *name == "Battery" && *part < 15;
                    self.canvas.fill(rect(bar.l, bar.t, bar.l + (bar.w() * (*part).min(100) as f32 / 100.).max(10.), bar.b), if warm { look.danger } else { look.accent }, round(5.));
                }
            }
            _ => {
                let things = crate::lists::read(crate::lists::TODO);
                self.canvas.large(&crate::words::said("To do"), rect(inner.l + 2., inner.t, inner.r, inner.t + 34.), 22., true, look.text, Align::Left);
                self.canvas.large(&things.len().to_string(), rect(inner.l, inner.t, inner.r - 2., inner.t + 34.), 18., false, look.dim, Align::Right);
                // A new task is typed on the widget itself: a press on the line takes the keyboard, Enter adds it.
                let field = rect(inner.l - 2., inner.b - 32., inner.r + 2., inner.b);
                self.canvas.fill(field, alpha(look.text, if self.hot == Some(Hit::Add) { 0.14 } else { 0.08 }), round(10.));
                self.canvas.icon(0xE710, rect(field.l + 2., field.t, field.l + 30., field.b), 12., look.dim);
                let typed = self.typed.clone();
                self.line.draw(&self.canvas, &typed, "Add a task", rect(field.l + 32., field.t, field.r - 8., field.b), Font::Body, &look);
                zones.push((field, Hit::Add));
                let fit = (((field.t - 6. - inner.t - 42.) / 34.).floor() as usize).max(1);
                if things.is_empty() {
                    self.canvas.text_in("Nothing to do", rect(inner.l + 2., inner.t + 44., inner.r, inner.t + 74.), Font::Body, look.dim, Align::Left, false);
                }
                for (n, thing) in things.iter().enumerate().take(fit) {
                    let row = rect(inner.l - 6., inner.t + 42. + n as f32 * 34., inner.r + 6., inner.t + 42. + (n + 1) as f32 * 34.);
                    let hit = Hit::Done(n);
                    if self.hot == Some(hit) {
                        self.canvas.fill(row, look.selected, round(10.));
                    }
                    // A ring to press when it is done; under the mouse it shows the tick it will get.
                    let ring = rect(row.l + 8., row.t + 8., row.l + 26., row.b - 8.);
                    self.canvas.stroke(ring, look.dim, round(9.), 1.5);
                    if self.hot == Some(hit) {
                        self.canvas.icon(0xE73E, ring, 10., look.text);
                    }
                    self.canvas.text_in(thing, rect(ring.r + 10., row.t, row.r - 8., row.b), Font::Body, look.text, Align::Left, false);
                    zones.push((row, hit));
                }
            }
        }
        self.zones = zones;
        self.canvas.end();
    }

    fn press(&mut self, hit: Hit) {
        use crate::media::Key;
        match hit {
            Hit::Previous => crate::bar::media_key(Key::Previous),
            Hit::Play => crate::bar::media_key(Key::PlayPause),
            Hit::Next => crate::bar::media_key(Key::Next),
            Hit::Done(n) => crate::lists::remove(crate::lists::TODO, n),
            Hit::Add => {
                self.line.end();
                unsafe { _ = SetForegroundWindow(self.hwnd) };
            }
        }
        self.redraw();
    }
}

/// The desktop came to the front, or something else did. Shown over everything by Windows+D, the desktop would cover
/// the widgets: they are lifted above it then, and laid back under the windows when a window comes again.
pub fn fore(desktop: bool) {
    with(|d| {
        for w in &mut d.widgets {
            unsafe {
                if desktop {
                    // Looked at a few times: Windows takes a moment to put the windows away.
                    w.look_until = ticks() + 1500;
                    SetTimer(Some(w.hwnd), 3, 120, None);
                } else if w.raised {
                    w.raised = false;
                    _ = SetWindowPos(w.hwnd, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                }
            }
        }
    });
}

/// The settings changed: the widgets take the new look.
pub fn read() {
    with(|d| {
        let theme = Settings::load().theme_of(crate::settings::DESK);
        d.look = Look::read(&theme);
        d.square = theme.square();
        for x in &d.widgets {
            _ = x.canvas.set_fonts(&theme);
            x.redraw();
        }
    });
}

/// Puts a kind on the desktop, or takes it away.
pub fn toggle(kind: &str) {
    let Some(n) = KINDS.iter().position(|k| k.0 == kind) else { return };
    with(|d| {
        match d.widgets.iter().find(|w| w.kind == n).map(|w| w.hwnd) {
            Some(hwnd) => d.remove(hwnd),
            None => {
                d.add(n, None, 1);
                d.arrange(None);
                d.save();
            }
        }
    });
}

unsafe extern "system" fn handle(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_TIMER if w.0 == crate::look::WARM => {
                _ = InvalidateRect(Some(hwnd), None, false);
                _ = UpdateWindow(hwnd);
            }
            WM_PAINT => {
                with(|d| {
                    let (look, square) = (d.look, d.square);
                    if let Some(widget) = d.widgets.iter_mut().find(|x| x.hwnd == hwnd) {
                        widget.paint(&look, square);
                    }
                });
                _ = ValidateRect(Some(hwnd), None);
            }
            WM_TIMER if w.0 == 1 => {
                let moving = with(|d| d.widgets.iter_mut().find(|x| x.hwnd == hwnd).map(|x| {
                    let moving = x.step();
                    x.redraw();
                    moving
                })).flatten();
                // Only once it has arrived. A step that comes while something else is being done with the desktop finds
                // nothing to move; when that ended the way, a card let go was left lying beside its place.
                if moving == Some(false) {
                    crate::beat::off(hwnd, 1);
                    with(|d| d.widgets.iter().find(|x| x.hwnd == hwnd).map(|x| x.redraw()));
                }
            }
            // Once a second: the time, the song, the PC.
            WM_TIMER if w.0 == 2 => {
                with(|d| d.widgets.iter().find(|x| x.hwnd == hwnd).map(|x| x.redraw()));
            }
            WM_TIMER if w.0 == 3 => {
                with(|d| {
                    if let Some(x) = d.widgets.iter_mut().find(|x| x.hwnd == hwnd) {
                        let mut at = RECT::default();
                        _ = GetWindowRect(hwnd, &mut at);
                        let front = crate::tasks::class_of(GetForegroundWindow());
                        if !matches!(front.as_str(), "Progman" | "WorkerW") {
                            _ = KillTimer(Some(hwnd), 3);
                        } else if crate::tasks::desktop_over((at.left + at.right) / 2, (at.top + at.bottom) / 2) {
                            x.raised = true;
                            _ = SetWindowPos(hwnd, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                        }
                        // Not for ever: a second and a half after the desktop came.
                        if ticks() > x.look_until {
                            _ = KillTimer(Some(hwnd), 3);
                        }
                    }
                });
            }
            // It never comes above a window by being pressed.
            WM_WINDOWPOSCHANGING => {
                let raised = with(|d| d.widgets.iter().find(|x| x.hwnd == hwnd).is_some_and(|x| x.raised)).unwrap_or(false);
                let pos = &mut *(l.0 as *mut WINDOWPOS);
                if !raised && pos.flags.0 & SWP_NOZORDER.0 == 0 {
                    pos.hwndInsertAfter = HWND_BOTTOM;
                }
            }
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            WM_LBUTTONDOWN => {
                with(|d| {
                    if let Some(x) = d.widgets.iter_mut().find(|x| x.hwnd == hwnd) {
                        x.held = Some(((l.0 & 0xFFFF) as i16 as i32, (l.0 >> 16 & 0xFFFF) as i16 as i32));
                        x.carried = false;
                        SetCapture(hwnd);
                    }
                });
            }
            WM_MOUSEMOVE => {
                with(|d| {
                    let Some(x) = d.widgets.iter_mut().find(|x| x.hwnd == hwnd) else { return };
                    let (mx, my) = ((l.0 & 0xFFFF) as i16 as i32, (l.0 >> 16 & 0xFFFF) as i16 as i32);
                    if let Some((hx, hy)) = x.held {
                        if x.carried || (mx - hx).abs() + (my - hy).abs() > 5 {
                            if !x.carried {
                                x.carried = true;
                                x.aim = None;
                                x.redraw();
                            }
                            let mut at = RECT::default();
                            _ = GetWindowRect(hwnd, &mut at);
                            _ = SetWindowPos(hwnd, None, at.left + mx - hx, at.top + my - hy, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
                        }
                        return;
                    }
                    let hot = x.at(l);
                    if hot != x.hot {
                        x.hot = hot;
                        x.redraw();
                    }
                    let mut track = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                    _ = TrackMouseEvent(&mut track);
                });
            }
            WM_MOUSELEAVE => {
                with(|d| {
                    if let Some(x) = d.widgets.iter_mut().find(|x| x.hwnd == hwnd) {
                        x.hot = None;
                        x.redraw();
                    }
                });
            }
            WM_LBUTTONUP => {
                _ = ReleaseCapture();
                with(|d| {
                    let Some(x) = d.widgets.iter_mut().find(|x| x.hwnd == hwnd) else { return };
                    if x.held.take().is_none() {
                        return;
                    }
                    if x.carried {
                        // It glides to its place on the grid.
                        x.carried = false;
                        let mut at = RECT::default();
                        _ = GetWindowRect(hwnd, &mut at);
                        x.aim = Some(x.settled(at.left, at.top));
                        crate::beat::on(hwnd, 1);
                        let moved = d.widgets.iter().position(|x| x.hwnd == hwnd);
                        d.arrange(moved);
                        d.save();
                    } else if let Some(hit) = x.at(l) {
                        x.press(hit);
                    }
                });
            }
            WM_CHAR => {
                with(|d| {
                    if let Some(x) = d.widgets.iter_mut().find(|x| x.hwnd == hwnd) {
                        if x.line.letter(&mut x.typed, w.0 as u32) {
                            x.redraw();
                        }
                    }
                });
            }
            WM_KEYDOWN => {
                use windows::Win32::UI::Input::KeyboardAndMouse::{VIRTUAL_KEY, VK_ESCAPE, VK_RETURN};
                with(|d| {
                    let Some(x) = d.widgets.iter_mut().find(|x| x.hwnd == hwnd) else { return };
                    let key = VIRTUAL_KEY(w.0 as u16);
                    if key == VK_RETURN {
                        let task = x.typed.trim().to_string();
                        if !task.is_empty() {
                            crate::lists::add(crate::lists::TODO, &task);
                            x.typed.clear();
                            x.line.end();
                            crate::bar::look_again();
                        }
                    } else if key == VK_ESCAPE {
                        x.typed.clear();
                        x.line.end();
                    } else if x.line.key(&mut x.typed, key) == crate::field::Did::Nothing {
                        return;
                    }
                    x.redraw();
                });
            }
            WM_RBUTTONUP => {
                let lines = with(|d| {
                    let x = d.widgets.iter().find(|x| x.hwnd == hwnd)?;
                    let mut lines = vec![
                        crate::menu::Line { id: 1, sign: 0, words: "Small".into(), on: x.size == 0, stay: false, spin: false },
                        crate::menu::Line { id: 2, sign: 0, words: "Medium".into(), on: x.size == 1, stay: false, spin: false },
                        crate::menu::Line { id: 3, sign: 0, words: "Large".into(), on: x.size == 2, stay: false, spin: false },
                        crate::menu::rule(),
                    ];
                    for (n, kind) in KINDS.iter().enumerate() {
                        if !d.widgets.iter().any(|w| w.kind == n) {
                            lines.push(crate::menu::Line { id: 20 + n, sign: 0xE710, words: crate::words::with("Add {}", &[&crate::words::said(kind.1)]), on: false, stay: false, spin: false });
                        }
                    }
                    lines.push(crate::menu::Line { id: 9, sign: 0xE74D, words: "Remove from the desktop".into(), on: false, stay: false, spin: false });
                    Some(lines)
                })
                .flatten();
                if let Some(lines) = lines {
                    crate::menu::show(hwnd, WM_CHOSEN, lines, false);
                }
            }
            WM_CHOSEN => {
                with(|d| match w.0 {
                    1..=3 => {
                        if let Some(x) = d.widgets.iter_mut().find(|x| x.hwnd == hwnd) {
                            x.size = w.0 - 1;
                            let mut at = RECT::default();
                            _ = GetWindowRect(hwnd, &mut at);
                            x.place(at.left, at.top);
                            x.aim = Some(x.settled(at.left, at.top));
                            crate::beat::on(hwnd, 1);
                        }
                        d.save();
                    }
                    9 => d.remove(hwnd),
                    n if n >= 20 && n - 20 < KINDS.len() => {
                        d.add(n - 20, None, 1);
                        d.arrange(None);
                        d.save();
                    }
                    _ => {}
                });
            }
            WM_READ => read(),
            WM_DISPLAYCHANGE | WM_DPICHANGED => {
                with(|d| {
                    if let Some(x) = d.widgets.iter_mut().find(|x| x.hwnd == hwnd) {
                        let mut at = RECT::default();
                        _ = GetWindowRect(hwnd, &mut at);
                        let (nx, ny) = x.settled(at.left, at.top);
                        x.place(nx, ny);
                        x.redraw();
                    }
                });
            }
            WM_STATE => {
                with(|d| {
                    let mut out = String::new();
                    for x in &d.widgets {
                        let mut at = RECT::default();
                        _ = GetWindowRect(x.hwnd, &mut at);
                        out += &format!("widget {} {} {} {} {} size {} raised {}\r\n", KINDS[x.kind].0, at.left, at.top, at.right, at.bottom, x.size, x.raised as u8);
                    }
                    _ = std::fs::write(join(&folder(), "desk-state.txt"), out);
                });
            }
            _ => return DefWindowProcW(hwnd, message, w, l),
        }
        LRESULT(0)
    }
}

/// Reads which widgets stand where and puts them on the desktop. On the thread that handles the messages.
pub fn start() {
    unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let class = WNDCLASSW { lpfnWndProc: Some(handle), hInstance: instance.into(), lpszClassName: CLASS, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() };
        RegisterClassW(&class);
    }
    let theme = Settings::load().theme_of(crate::settings::DESK);
    let desk = Desk { look: Look::read(&theme), square: theme.square(), widgets: Vec::new() };
    THE.with(|s| *s.borrow_mut() = Some(desk));
    let kept = std::fs::read_to_string(file()).unwrap_or_default();
    with(|d| {
        for line in kept.lines() {
            let mut parts = line.split('\t');
            let (Some(kind), Some(x), Some(y), Some(size)) = (parts.next(), parts.next(), parts.next(), parts.next()) else { continue };
            let (Some(kind), Ok(x), Ok(y), Ok(size)) = (KINDS.iter().position(|k| k.0 == kind), x.parse::<i32>(), y.parse::<i32>(), size.trim().parse::<usize>()) else { continue };
            d.add(kind, Some((x, y)), size);
            // A place kept from a screen that is no longer there comes back inside one that is.
            if let Some(w) = d.widgets.last_mut() {
                let (nx, ny) = w.settled(x, y);
                if (nx - x).abs() > GRID || (ny - y).abs() > GRID {
                    w.place(nx, ny);
                }
            }
        }
        // None on the icons of the desktop, none on another.
        d.arrange(None);
    });
}

/// Takes all of them away, when Dockt goes.
pub fn close() {
    with(|d| {
        for w in d.widgets.drain(..) {
            unsafe { _ = DestroyWindow(w.hwnd) };
        }
    });
}
