//! The bar itself: one window along an edge of the screen, drawn as islands. Programs on one side, the pill in the
//! middle, the meters, the quick controls and the clock on the other.
use crate::base::*;
use crate::look::*;
use crate::media::{self, Key, Song};
use crate::settings::{LOOKS, Settings, WORLD, folder};
use crate::weather::{self, Weather};
use crate::system::{Meter, Now};
use crate::tasks::{self, Task};
use crate::{taskbar, update};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::mpsc::{Sender, channel};
use windows::Win32::Foundation::*;
use windows::Win32::Globalization::*;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

pub const CLASS: PCWSTR = w!("Dockt");
const WM_ICON: u32 = WM_APP + 1;
const WM_NOW: u32 = WM_APP + 2;
const WM_SONG: u32 = WM_APP + 3;
const WM_COVER: u32 = WM_APP + 4;
const WM_UPDATE: u32 = WM_APP + 5;
/// Writes what is on the bar into `state.txt`, for the tests.
pub const WM_STATE: u32 = WM_APP + 6;
const WM_APPBAR: u32 = WM_APP + 7;
/// Another run takes over: leave without bringing Windows' taskbar back.
const WM_LEAVE: u32 = WM_APP + 8;
/// A timer of so many seconds, asked for by the search.
pub const WM_SET_TIMER: u32 = WM_APP + 9;
/// A press in the panel that opens under the pill.
pub const WM_PANEL: u32 = WM_APP + 10;
/// The settings file was changed from outside the bar: read it again.
pub const WM_READ: u32 = WM_APP + 11;
const WM_WEATHER: u32 = WM_APP + 12;
/// Marks the keys this program presses itself.
const OURS: usize = 0x446F_636B;
const WM_MOUSELEAVE: u32 = 0x02A3;

/// The height of the bar and of an island on it, in units that Windows scales with the screen.
const BAR: f32 = 48.;
const ISLAND: f32 = 38.;
const EDGE: f32 = 8.;
const GAP: f32 = 6.;
const SLOT: f32 = 40.;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Act {
    Start,
    Task(usize),
    Pill,
    Meters,
    Widget(usize),
    Status,
    Clock,
}

enum Sound {
    Turn(i32),
    Mute,
}

struct Bar {
    hwnd: HWND,
    canvas: Canvas,
    look: Look,
    settings: Settings,
    tasks: Vec<Task>,
    pictures: HashMap<String, Picture>,
    icons: HashMap<String, Option<ID2D1Bitmap>>,
    front: isize,
    now: Now,
    song: Option<Song>,
    cover: Picture,
    cover_bitmap: Option<ID2D1Bitmap>,
    zones: Vec<(Rect, Act)>,
    hot: Option<Act>,
    /// When the timer rings, in `ticks`.
    timer: Option<u64>,
    rang: u64,
    keys: Sender<Key>,
    sound: Sender<Sound>,
    shell_message: u32,
    registered: bool,
    full_screen: bool,
    update: String,
    leaving: bool,
    beat: u32,
    panel: Win,
    panel_open: bool,
    /// The pill on the bar, and since when the mouse has rested on it.
    pill: Rect,
    rested: u64,
    /// The cover the panel was given last.
    panel_cover: bool,
    weather: Weather,
    towns: Sender<String>,
}

thread_local! {
    static THE: RefCell<Option<Bar>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Bar) -> R) -> Option<R> {
    THE.with(|b| b.try_borrow_mut().ok().and_then(|mut b| b.as_mut().map(f)))
}

fn press(keys: &[VIRTUAL_KEY]) {
    let one = |key: VIRTUAL_KEY, up: bool| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: key, dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, dwExtraInfo: OURS, ..Default::default() } } };
    let mut all: Vec<INPUT> = keys.iter().map(|&k| one(k, false)).collect();
    all.extend(keys.iter().rev().map(|&k| one(k, true)));
    unsafe { SendInput(&all, size_of::<INPUT>() as i32) };
}

fn speed(bytes: u64) -> String {
    match bytes {
        b if b >= 1 << 20 => format!("{:.1} MB/s", b as f64 / (1u64 << 20) as f64),
        b => format!("{} KB/s", b >> 10),
    }
}

/// What time it is in one of the towns of `WORLD`.
fn world_time(town: &str) -> Option<String> {
    use windows::Win32::System::SystemInformation::GetSystemTime;
    use windows::Win32::System::Time::*;
    let zone = WORLD.iter().find(|w| w.0 == town)?.1;
    unsafe {
        let mut found = None;
        for i in 0..400 {
            let mut one = DYNAMIC_TIME_ZONE_INFORMATION::default();
            if EnumDynamicTimeZoneInformation(i, &mut one) != 0 {
                break;
            }
            if text(&one.TimeZoneKeyName) == zone {
                found = Some(one);
                break;
            }
        }
        let utc = GetSystemTime();
        let mut local = Default::default();
        SystemTimeToTzSpecificLocalTimeEx(Some(&found?), &utc, &mut local).ok()?;
        let mut time = [0u16; 64];
        GetTimeFormatEx(None, TIME_NOSECONDS, Some(&local), None, Some(&mut time));
        Some(text(&time))
    }
}

fn clock(seconds: bool) -> (String, String) {
    let (mut time, mut date) = ([0u16; 64], [0u16; 64]);
    unsafe {
        GetTimeFormatEx(None, if seconds { TIME_FORMAT_FLAGS(0) } else { TIME_NOSECONDS }, None, None, Some(&mut time));
        GetDateFormatEx(None, ENUM_DATE_FORMATS_FLAGS(0), None, w!("ddd d MMM"), Some(&mut date), None);
    }
    (text(&time), text(&date))
}

impl Bar {
    fn redraw(&self) {
        unsafe { _ = InvalidateRect(Some(self.hwnd), None, false) }
    }

    /// Takes the strip along the edge from Windows, so that no window lies under the bar.
    fn place(&mut self) {
        unsafe {
            let scale = GetDpiForWindow(self.hwnd) as f32 / 96.;
            let high = (BAR * scale).round() as i32;
            let (wide, tall) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
            let mut data = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: self.hwnd, uCallbackMessage: WM_APPBAR, ..Default::default() };
            if !self.registered {
                SHAppBarMessage(ABM_NEW, &mut data);
                self.registered = true;
            }
            data.uEdge = if self.settings.top { ABE_TOP } else { ABE_BOTTOM };
            data.rc = if self.settings.top { RECT { left: 0, top: 0, right: wide, bottom: high } } else { RECT { left: 0, top: tall - high, right: wide, bottom: tall } };
            SHAppBarMessage(ABM_QUERYPOS, &mut data);
            if self.settings.top {
                data.rc.bottom = data.rc.top + high;
            } else {
                data.rc.top = data.rc.bottom - high;
            }
            SHAppBarMessage(ABM_SETPOS, &mut data);
            let r = data.rc;
            _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
        self.canvas.resize();
        self.redraw();
    }

    fn unplace(&mut self) {
        if self.registered {
            let mut data = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: self.hwnd, ..Default::default() };
            unsafe { SHAppBarMessage(ABM_REMOVE, &mut data) };
            self.registered = false;
        }
    }

    fn read_look(&mut self) {
        let theme = self.settings.theme();
        self.look = Look::read(&theme);
        _ = self.canvas.set_fonts(&theme);
        self.redraw();
    }

    /// Does what the settings say about Windows' own taskbar.
    fn taskbar(&mut self) {
        if self.settings.replace {
            taskbar::hide();
        } else {
            taskbar::restore();
        }
    }

    fn refresh(&mut self) {
        self.tasks = tasks::list(&self.tasks);
        self.front = tasks::front();
        let size = (32. * self.canvas.scale()).round() as i32;
        let wanted: Vec<String> = self.tasks.iter().map(|t| t.path.clone()).filter(|p| !self.pictures.contains_key(p)).collect();
        for p in &wanted {
            self.pictures.insert(p.clone(), Picture::default());
        }
        tasks::want_icons(Win::of(self.hwnd), WM_ICON, wanted, size);
        self.redraw();
    }

    fn icon(&mut self, path: &str) -> Option<ID2D1Bitmap> {
        if !self.icons.contains_key(path) {
            let made = self.pictures.get(path).filter(|p| !p.pixels.is_empty()).and_then(|p| self.canvas.bitmap(p));
            if made.is_none() {
                return None; // not fetched yet, or nothing is being painted right now
            }
            self.icons.insert(path.into(), made);
        }
        self.icons.get(path).cloned().flatten()
    }

    // ---------------------------------------------------------------- drawing

    /// The shape and colour every island has in this look.
    fn island(&self, r: Rect) {
        let (c, look) = (&self.canvas, &self.look);
        let theme = self.settings.theme();
        let kashkool = theme.style == Style::Kashkool;
        let round = match theme.style {
            Style::Kashkool => 0.,
            Style::Mac => r.h() / 2.,
            Style::Aero => 7.,
            Style::Windows => 9.,
        };
        let through = match theme.back {
            3 => 0.42,
            2 => 0.72,
            _ => 0.9,
        };
        let body = if kashkool { look.base } else { alpha(look.card, through) };
        c.fill(r, body, round);
        if theme.back == 3 && !kashkool {
            c.sheen(r, round, look.dark);
        } else if kashkool {
            c.stroke(r, look.text, 0., 1.5);
        } else {
            c.stroke(r, rgb(if look.dark { 0xFFFFFF } else { 0 }, if look.dark { 0.1 } else { 0.12 }), round, 1.);
        }
        if look.gloss > 0. {
            c.push(rect(r.l, r.t, r.r, r.t + r.h() / 2.));
            c.fill(r, rgb(0xFFFFFF, look.gloss * 0.5), round);
            c.pop();
        }
    }

    /// The small widgets that are switched on: a sign or a short name, and what it says.
    fn widgets(&self) -> Vec<(u16, String, String)> {
        let (s, now) = (&self.settings, &self.now);
        let mut all = Vec::new();
        if !s.town.is_empty() {
            let (_, sign) = weather::sky(self.weather.code);
            let value = if self.weather.town.is_empty() { s.town.clone() } else { format!("{:.0}°  {}", self.weather.degrees, s.town) };
            all.push((sign, String::new(), value));
        }
        if let Some(time) = world_time(&s.world) {
            all.push((0, s.world.clone(), time));
        }
        if s.network {
            all.push((0, "Net".into(), format!("↓ {}  ↑ {}", speed(now.down), speed(now.up))));
        }
        if s.disk {
            all.push((0, "Disk".into(), format!("{:.0} GB free", now.disk_free as f64 / (1u64 << 30) as f64)));
        }
        if s.uptime {
            let minutes = ticks() / 60_000;
            all.push((0, "On for".into(), if minutes >= 1440 { format!("{}d {}h", minutes / 1440, minutes % 1440 / 60) } else { format!("{}h {:02}m", minutes / 60, minutes % 60) }));
        }
        all
    }

    fn widget_width(&self, sign: u16, name: &str, value: &str) -> f32 {
        let lead = if sign != 0 { 24. } else { self.canvas.measure(name, Font::Small) + 8. };
        12. + lead + self.canvas.measure(value, Font::Small) + 14.
    }

    fn widget(&self, r: Rect, index: usize, sign: u16, name: &str, value: &str) {
        self.island(r);
        self.under(r.inset(3., 3.), Act::Widget(index));
        let mut x = r.l + 12.;
        if sign != 0 {
            self.canvas.icon(sign, rect(x - 4., r.t, x + 20., r.b), 15., self.look.accent);
            x += 24.;
        } else {
            let w = self.canvas.measure(name, Font::Small);
            self.canvas.text(name, rect(x, r.t, x + w + 2., r.b), Font::Small, self.look.dim);
            x += w + 8.;
        }
        self.canvas.text(value, rect(x, r.t, r.r - 6., r.b), Font::Small, self.look.text);
    }

    fn under(&self, r: Rect, act: Act) {
        if self.hot == Some(act) {
            let round = if self.look.radius == 0. { 0. } else { 6. };
            self.canvas.fill(r, self.look.hover, round);
        }
    }

    fn paint(&mut self) {
        if !self.canvas.begin(rgb(0, 0.)) {
            return;
        }
        if self.canvas.lost.replace(false) {
            self.icons.clear();
            self.cover_bitmap = None;
        }
        let mut client = RECT::default();
        unsafe { _ = GetClientRect(self.hwnd, &mut client) }
        let scale = self.canvas.scale();
        let (wide, high) = (client.right as f32 / scale, client.bottom as f32 / scale);
        let (top, bottom) = ((high - ISLAND) / 2., (high + ISLAND) / 2.);
        let look = self.look;
        let mut zones = Vec::new();

        // ---- the right side, from the edge inwards
        let mut right = wide - EDGE;
        let (time, date) = clock(self.settings.seconds);
        let (time_w, date_w) = (self.canvas.measure(&time, Font::Strong), self.canvas.measure(&date, Font::Small));
        let r = rect(right - time_w - date_w - 34., top, right, bottom);
        self.island(r);
        self.under(r.inset(3., 3.), Act::Clock);
        self.canvas.text(&time, rect(r.l + 12., r.t, r.r, r.b), Font::Strong, look.text);
        self.canvas.text(&date, rect(r.l + 22. + time_w, r.t, r.r, r.b), Font::Small, look.dim);
        zones.push((r, Act::Clock));
        right = r.l - GAP;

        let now = self.now;
        let mut parts: Vec<(u16, String)> = vec![(if now.online { 0xE774 } else { 0xF384 }, String::new())];
        if let Some(v) = now.volume {
            parts.push((if now.muted || v == 0 { 0xE74F } else { 0xE767 }, v.to_string()));
        }
        if let Some(b) = now.battery {
            parts.push((if now.charging { 0xE85A } else { 0xE850 } + (b / 10).min(9) as u16, format!("{b}%")));
        }
        let width: f32 = parts.iter().map(|(_, t)| 24. + if t.is_empty() { 0. } else { self.canvas.measure(t, Font::Small) + 8. }).sum::<f32>() + 16.;
        let r = rect(right - width, top, right, bottom);
        self.island(r);
        self.under(r.inset(3., 3.), Act::Status);
        let mut x = r.l + 8.;
        for (sign, words) in &parts {
            self.canvas.icon(*sign, rect(x, r.t, x + 24., r.b), 15., look.text);
            x += 24.;
            if !words.is_empty() {
                let w = self.canvas.measure(words, Font::Small);
                self.canvas.text(words, rect(x, r.t, x + w + 2., r.b), Font::Small, look.text);
                x += w + 8.;
            }
        }
        zones.push((r, Act::Status));
        right = r.l - GAP;

        // On a narrow screen the meters make room for the programs and the pill.
        if self.settings.meters && wide >= 1200. {
            let texts = [("CPU", now.processor), ("RAM", now.memory)];
            let r = rect(right - 2. * 104. - 12., top, right, bottom);
            self.island(r);
            self.under(r.inset(3., 3.), Act::Meters);
            for (i, (name, part)) in texts.iter().enumerate() {
                let x = r.l + 12. + i as f32 * 104.;
                self.canvas.text(name, rect(x, r.t, x + 30., r.b), Font::Small, look.dim);
                self.canvas.text_in(&format!("{part}%"), rect(x + 28., r.t, x + 62., r.b), Font::Small, look.text, Align::Right, false);
                let meter = rect(x + 68., (r.t + r.b) / 2. - 2., x + 96., (r.t + r.b) / 2. + 2.);
                let round = if look.radius == 0. { 0. } else { 2. };
                self.canvas.fill(meter, look.line, round);
                let full = rect(meter.l, meter.t, meter.l + meter.w() * *part as f32 / 100., meter.b);
                self.canvas.fill(full, if *part > 90 { look.danger } else { look.accent }, round);
            }
            zones.push((r, Act::Meters));
            right = r.l - GAP;
        }

        // ---- the small widgets: to the right while they leave the pill its place in the middle, the rest on the left
        let widgets = self.widgets();
        let mut later = Vec::new();
        for (i, (sign, name, value)) in widgets.iter().enumerate() {
            let w = self.widget_width(*sign, name, value);
            if right - w >= wide / 2. + 160. + GAP {
                let r = rect(right - w, top, right, bottom);
                self.widget(r, i, *sign, name, value);
                zones.push((r, Act::Widget(i)));
                right = r.l - GAP;
            } else {
                later.push(i);
            }
        }

        // ---- the pill, in the middle of the screen
        // It gives way to the islands at the side, and never takes the room of the first few programs.
        let least = EDGE + SLOT + 14. + 4. * SLOT + GAP;
        let pill_wide = 320f32.min(wide * 0.3).min(right - least).max(120.);
        let pill_right = ((wide + pill_wide) / 2.).min(right);
        let pill = rect(pill_right - pill_wide, top, pill_right, bottom);

        // ---- the programs, from the other edge up to the pill
        let room = pill.l - GAP - EDGE - SLOT - 14.;
        let shown = self.tasks.len().min((room / SLOT).max(0.) as usize);
        let r = rect(EDGE, top, EDGE + SLOT + 10. + shown as f32 * SLOT + 4., bottom);
        self.island(r);
        let start = rect(r.l + 3., r.t + 3., r.l + SLOT + 1., r.b - 3.);
        self.under(start, Act::Start);
        // The program's own sign: a square and a pill, as on the bar.
        let (mx, my) = ((start.l + start.r) / 2., (start.t + start.b) / 2.);
        let round = if look.radius == 0. { 0. } else { 2.5 };
        self.canvas.fill(rect(mx - 9., my - 4.5, mx - 3., my + 4.5), look.accent, round);
        self.canvas.fill(rect(mx - 1., my - 4.5, mx + 9., my + 4.5), look.text, round);
        zones.push((start, Act::Start));
        self.canvas.fill(rect(start.r + 3., r.t + 10., start.r + 4., r.b - 10.), look.line, 0.);
        for i in 0..shown {
            let slot = rect(start.r + 7. + i as f32 * SLOT, r.t + 3., start.r + 7. + (i + 1) as f32 * SLOT, r.b - 3.);
            let (path, open, in_front) = {
                let t = &self.tasks[i];
                (t.path.clone(), !t.windows.is_empty(), t.windows.contains(&self.front))
            };
            if in_front {
                self.canvas.fill(slot.inset(1., 0.), look.hover, if look.radius == 0. { 0. } else { 6. });
            }
            self.under(slot.inset(1., 0.), Act::Task(i));
            let (cx, cy) = ((slot.l + slot.r) / 2., (slot.t + slot.b) / 2. - 1.);
            match self.icon(&path) {
                Some(bitmap) => self.canvas.image(&bitmap, rect(cx - 12., cy - 12., cx + 12., cy + 12.), 1.),
                None => self.canvas.fill(rect(cx - 10., cy - 10., cx + 10., cy + 10.), look.line, 5.),
            }
            if open {
                let half = if in_front { 7. } else { 3. };
                let mark = rect(cx - half, slot.b - 3., cx + half, slot.b);
                self.canvas.fill(mark, if in_front { look.accent } else { look.faint }, if look.radius == 0. { 0. } else { 1.5 });
            }
            zones.push((slot, Act::Task(i)));
        }

        let mut left = r.r + GAP;
        for i in later {
            let (sign, name, value) = &widgets[i];
            let w = self.widget_width(*sign, name, value);
            if left + w + GAP > pill.l {
                break;
            }
            let r = rect(left, top, left + w, bottom);
            self.widget(r, i, *sign, name, value);
            zones.push((r, Act::Widget(i)));
            left = r.r + GAP;
        }

        // ---- what the pill shows: the timer, or the song, or the window in front
        self.island(pill);
        self.under(pill.inset(3., 3.), Act::Pill);
        let inner = pill.inset(12., 0.);
        if let Some(end) = self.timer {
            let left = end.saturating_sub(ticks()).div_ceil(1000);
            self.canvas.circle(dot(inner.l + 6., (pill.t + pill.b) / 2.), 4., look.warn);
            self.canvas.text("Timer", rect(inner.l + 18., pill.t, inner.r - 70., pill.b), Font::Strong, look.text);
            self.canvas.text_in(&format!("{:02}:{:02}", left / 60, left % 60), rect(inner.r - 80., pill.t, inner.r, pill.b), Font::Strong, look.text, Align::Right, false);
        } else if ticks() < self.rang {
            self.canvas.circle(dot(inner.l + 6., (pill.t + pill.b) / 2.), 4., look.danger);
            self.canvas.text("The timer is done", rect(inner.l + 18., pill.t, inner.r, pill.b), Font::Strong, look.text);
        } else if let Some(song) = self.song.clone() {
            let mut x = inner.l - 4.;
            if self.cover_bitmap.is_none() && !self.cover.pixels.is_empty() {
                self.cover_bitmap = self.canvas.bitmap(&self.cover);
            }
            if let Some(cover) = &self.cover_bitmap {
                let side = 26.;
                let (w, h) = (self.cover.width as f32, self.cover.height as f32);
                let (cw, ch) = if w >= h { (side, side * h / w) } else { (side * w / h, side) };
                let cy = (pill.t + pill.b) / 2.;
                self.canvas.image(cover, rect(x + (side - cw) / 2., cy - ch / 2., x + (side + cw) / 2., cy + ch / 2.), 1.);
                x += side + 9.;
            } else {
                self.canvas.icon(0xE8D6, rect(x, pill.t, x + 24., pill.b), 15., look.dim);
                x += 30.;
            }
            let bars = inner.r - 20.;
            let title_w = self.canvas.measure(&song.title, Font::Strong).min((bars - x) * 0.62);
            self.canvas.text(&song.title, rect(x, pill.t, x + title_w + 1., pill.b), Font::Strong, look.text);
            self.canvas.text(&song.artist, rect(x + title_w + 9., pill.t, bars - 6., pill.b), Font::Small, look.dim);
            for k in 0..4 {
                let tall = if song.playing { 4. + ((self.beat as f32 * 0.9 + k as f32 * 1.7).sin().abs()) * 10. } else { 3. };
                let bx = bars + k as f32 * 5.;
                let base = (pill.t + pill.b) / 2. + 7.;
                self.canvas.fill(rect(bx, base - tall, bx + 3., base), look.accent, if look.radius == 0. { 0. } else { 1.5 });
            }
        } else {
            let title = tasks::title_of(HWND(self.front as *mut _));
            let known = self.tasks.iter().any(|t| t.windows.contains(&self.front));
            let words = if known && !title.is_empty() { title } else { crate::NAME.to_string() };
            self.canvas.text_in(&words, inner, Font::Body, look.dim, Align::Center, false);
        }
        zones.push((pill, Act::Pill));
        self.pill = pill;

        self.zones = zones;
        self.canvas.end();
    }

    // ---------------------------------------------------------------- the mouse

    fn at(&self, l: LPARAM) -> Option<Act> {
        let scale = self.canvas.scale();
        let p = dot((l.0 & 0xFFFF) as i16 as f32 / scale, (l.0 >> 16 & 0xFFFF) as i16 as f32 / scale);
        self.zones.iter().find(|(r, _)| r.has(p)).map(|z| z.1)
    }

    fn click(&mut self, act: Act) {
        match act {
            Act::Start if self.settings.win_key => crate::find::toggle(),
            Act::Start => press(&[VK_LWIN]),
            Act::Task(i) => {
                let Some(t) = self.tasks.get(i).cloned() else { return };
                self.front = tasks::front(); // the bar never comes to the front itself, so this is the window in use
                if t.windows.is_empty() {
                    open(&t.path, "");
                } else if let Some(at) = t.windows.iter().position(|&w| w == self.front) {
                    // In front already: one window goes down, of several the next one comes.
                    if t.windows.len() == 1 { tasks::minimize(t.windows[0]) } else { tasks::show(t.windows[(at + 1) % t.windows.len()]) }
                } else {
                    tasks::show(*t.windows.last().unwrap());
                }
            }
            Act::Pill => {
                if self.timer.is_none() && self.song.is_some() {
                    _ = self.keys.send(Key::PlayPause);
                }
                self.rang = 0;
            }
            Act::Meters => _ = open("taskmgr.exe", ""),
            Act::Widget(_) => {}
            Act::Status => press(&[VK_LWIN, VIRTUAL_KEY(0x41)]), // Windows + A: the quick settings of Windows
            Act::Clock => press(&[VK_LWIN, VIRTUAL_KEY(0x4E)]),  // Windows + N: notifications and the calendar
        }
        self.redraw();
    }

    fn menu(&mut self, act: Option<Act>) {
        unsafe {
            let Ok(menu) = CreatePopupMenu() else { return };
            let add = |to: HMENU, id: usize, words: &str, checked: bool| {
                _ = AppendMenuW(to, if checked { MF_CHECKED } else { MF_STRING }, id, &h(words));
            };
            let line = |to: HMENU| _ = AppendMenuW(to, MF_SEPARATOR, 0, None);
            match act {
                Some(Act::Task(i)) if i < self.tasks.len() => {
                    let t = &self.tasks[i];
                    _ = AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, &h(&t.name));
                    line(menu);
                    add(menu, 300, if t.windows.is_empty() { "Open" } else { "New window" }, false);
                    if !t.windows.is_empty() {
                        add(menu, 301, if t.windows.len() > 1 { "Close all windows" } else { "Close window" }, false);
                    }
                }
                Some(Act::Pill) => {
                    if self.song.is_some() {
                        add(menu, 310, "Previous", false);
                        add(menu, 311, if self.song.as_ref().is_some_and(|s| s.playing) { "Pause" } else { "Play" }, false);
                        add(menu, 312, "Next", false);
                        line(menu);
                    }
                    for (id, minutes) in [(320, 5), (321, 10), (322, 25), (323, 60)] {
                        add(menu, id, &format!("Timer for {minutes} minutes"), false);
                    }
                    if self.timer.is_some() {
                        add(menu, 329, "Stop the timer", false);
                    }
                }
                _ => {
                    let s = &self.settings;
                    let looks = CreatePopupMenu().unwrap_or_default();
                    for (i, l) in LOOKS.iter().enumerate() {
                        add(looks, 100 + i, l.0, s.look == i);
                    }
                    _ = AppendMenuW(menu, MF_POPUP, looks.0 as usize, w!("Look"));
                    let shade = CreatePopupMenu().unwrap_or_default();
                    add(shade, 200, "As Windows", s.dark.is_none());
                    add(shade, 201, "Light", s.dark == Some(false));
                    add(shade, 202, "Dark", s.dark == Some(true));
                    _ = AppendMenuW(menu, MF_POPUP, shade.0 as usize, w!("Light or dark"));
                    line(menu);
                    add(menu, 210, "Bar at the top of the screen", s.top);
                    add(menu, 211, "Processor and memory on the bar", s.meters);
                    add(menu, 212, "Seconds on the clock", s.seconds);
                    let widgets = CreatePopupMenu().unwrap_or_default();
                    add(widgets, 220, "Speed of the network", s.network);
                    add(widgets, 221, "Free room on the disk", s.disk);
                    add(widgets, 222, "How long the PC has been on", s.uptime);
                    let world = CreatePopupMenu().unwrap_or_default();
                    add(world, 240, "None", s.world.is_empty());
                    for (i, w) in WORLD.iter().enumerate() {
                        add(world, 241 + i, w.0, s.world == w.0);
                    }
                    _ = AppendMenuW(widgets, MF_POPUP, world.0 as usize, w!("A second clock"));
                    let town = if s.town.is_empty() { "Weather: press the Windows key and type \"weather\" and a town".to_string() } else { format!("Weather of {} (press to take it off)", s.town) };
                    _ = AppendMenuW(widgets, if s.town.is_empty() { MF_STRING | MF_GRAYED } else { MF_STRING }, 223, &h(&town));
                    _ = AppendMenuW(menu, MF_POPUP, widgets.0 as usize, w!("Widgets"));
                    add(menu, 209, "Alt+Tab with live cards", s.alt_tab);
                    add(menu, 208, "The Windows key opens the search", s.win_key);
                    line(menu);
                    add(menu, 213, "Put the taskbar of Windows away", s.replace);
                    add(menu, 214, "Start with Windows", starts_with_windows());
                    line(menu);
                    add(menu, 215, "Get test versions too", s.tests);
                    let about = if self.update.is_empty() { format!("Look for updates ({})", crate::VERSION) } else { self.update.clone() };
                    add(menu, 216, &about, false);
                    line(menu);
                    add(menu, 217, "Task Manager", false);
                    add(menu, 299, &format!("Quit {} and bring the taskbar back", crate::NAME), false);
                }
            }
            let mut at = POINT::default();
            _ = GetCursorPos(&mut at);
            _ = SetForegroundWindow(self.hwnd);
            let chosen = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY, at.x, at.y, None, self.hwnd, None).0 as usize;
            _ = DestroyMenu(menu);
            self.choose(chosen, act);
        }
    }

    fn choose(&mut self, id: usize, act: Option<Act>) {
        let task = match act {
            Some(Act::Task(i)) => self.tasks.get(i).cloned(),
            _ => None,
        };
        match id {
            100..200 if id - 100 < LOOKS.len() => self.settings.look = id - 100,
            200 => self.settings.dark = None,
            201 => self.settings.dark = Some(false),
            202 => self.settings.dark = Some(true),
            208 => {
                self.settings.win_key = !self.settings.win_key;
                crate::switch::set_win(self.settings.win_key);
            }
            209 => {
                self.settings.alt_tab = !self.settings.alt_tab;
                crate::switch::set_on(self.settings.alt_tab);
            }
            210 => self.settings.top = !self.settings.top,
            211 => self.settings.meters = !self.settings.meters,
            212 => self.settings.seconds = !self.settings.seconds,
            213 => self.settings.replace = !self.settings.replace,
            214 => start_with_windows(!starts_with_windows()),
            215 => self.settings.tests = !self.settings.tests,
            216 => {
                self.update = "Looking for updates...".into();
                update::look(Win::of(self.hwnd), WM_UPDATE, self.settings.tests, true);
            }
            217 => _ = open("taskmgr.exe", ""),
            220 => self.settings.network = !self.settings.network,
            221 => self.settings.disk = !self.settings.disk,
            222 => self.settings.uptime = !self.settings.uptime,
            223 => self.settings.town.clear(),
            240 => self.settings.world.clear(),
            241..260 if id - 241 < WORLD.len() => self.settings.world = WORLD[id - 241].0.into(),
            299 => unsafe { _ = PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) },
            300 => {
                if let Some(t) = task {
                    open(&t.path, "");
                }
            }
            301 => {
                for w in task.map(|t| t.windows).unwrap_or_default() {
                    tasks::close(w);
                }
            }
            310 => _ = self.keys.send(Key::Previous),
            311 => _ = self.keys.send(Key::PlayPause),
            312 => _ = self.keys.send(Key::Next),
            320..324 => self.timer = Some(ticks() + [5, 10, 25, 60][id - 320] * 60_000),
            329 => self.timer = None,
            _ => return,
        }
        if (100..216).contains(&id) || (220..260).contains(&id) {
            self.settings.save();
            self.read_look();
            self.taskbar();
            self.place();
        }
        self.redraw();
    }

    /// Opens the panel under the pill, or tells it what changed.
    fn panel_show(&mut self) {
        let mut r = RECT::default();
        unsafe { _ = GetWindowRect(self.hwnd, &mut r) }
        let s = self.canvas.scale();
        let pill = [r.left + (self.pill.l * s) as i32, r.top + (self.pill.t * s) as i32, r.left + (self.pill.r * s) as i32, r.top + (self.pill.b * s) as i32];
        let cover = (!self.panel_cover).then(|| self.cover.clone());
        self.panel_cover = true;
        crate::panel::show(self.panel, crate::panel::About { song: self.song.clone(), cover, timer: self.timer, pill, top: self.settings.top });
        self.panel_open = true;
    }

    fn panel_hide(&mut self) {
        if self.panel_open {
            crate::panel::hide(self.panel);
            self.panel_open = false;
        }
    }

    /// Four times a second: the panel opens when the mouse has rested on the pill, and closes when it has left both.
    fn panel_watch(&mut self) {
        unsafe {
            let mut at = POINT::default();
            _ = GetCursorPos(&mut at);
            let mut bar = RECT::default();
            _ = GetWindowRect(self.hwnd, &mut bar);
            let s = self.canvas.scale();
            let on_pill = at.y >= bar.top && at.y < bar.bottom && (at.x - bar.left) as f32 >= self.pill.l * s && ((at.x - bar.left) as f32) < self.pill.r * s;
            let mut panel = RECT::default();
            _ = GetWindowRect(self.panel.hwnd(), &mut panel);
            // The strip between the pill and the panel counts too, or the panel would close on the way to it.
            let on_panel = self.panel_open && at.x >= panel.left && at.x < panel.right && at.y >= panel.top.min(bar.top) && at.y < panel.bottom.max(bar.bottom);
            if on_pill && !self.panel_open {
                if self.rested == 0 {
                    self.rested = ticks();
                } else if ticks() - self.rested >= 350 {
                    self.panel_show();
                }
            } else if !on_pill {
                self.rested = 0;
                if !on_panel {
                    self.panel_hide();
                }
            }
        }
    }

    fn state(&self) {
        let mut r = RECT::default();
        unsafe { _ = GetWindowRect(self.hwnd, &mut r) }
        let scale = self.canvas.scale();
        let mut out = format!("version {}\r\nbar {} {} {} {}\r\ntaskbar away={} showing={}\r\nlook {}\r\nfront {}\r\n", crate::VERSION, r.left, r.top, r.right, r.bottom, taskbar::away() as u8, taskbar::showing() as u8, LOOKS[self.settings.look].0, self.front);
        for (zone, act) in &self.zones {
            let (x, y) = (r.left + ((zone.l + zone.r) / 2. * scale) as i32, r.top + ((zone.t + zone.b) / 2. * scale) as i32);
            match act {
                Act::Task(i) => out += &format!("task {x} {y} {} {}\r\n", self.tasks[*i].windows.len(), self.tasks[*i].name),
                other => out += &format!("zone {x} {y} {other:?}\r\n"),
            }
        }
        for (i, (_, name, value)) in self.widgets().iter().enumerate() {
            out += &format!("widget {i} {name} {value}\r\n");
        }
        out += &format!("weather {:?}\r\n", self.weather);
        out += &format!("now cpu={} ram={} volume={:?} online={}\r\n", self.now.processor, self.now.memory, self.now.volume, self.now.online as u8);
        out += &format!("song {:?}\r\ntimer {}\r\npanel {}\r\n", self.song, self.timer.is_some() as u8, self.panel_open as u8);
        _ = std::fs::write(join(&folder(), "state.txt"), out);
    }
}

unsafe extern "system" fn handle(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_PAINT => {
                with(|b| b.paint());
                _ = ValidateRect(Some(hwnd), None);
            }
            WM_TIMER => {
                with(|b| {
                    b.beat += 1;
                    b.panel_watch();
                    let playing = b.song.as_ref().is_some_and(|s| s.playing);
                    if b.beat % 4 == 0 {
                        taskbar::keep_hidden();
                        if b.timer.is_some_and(|end| ticks() >= end) {
                            b.timer = None;
                            b.rang = ticks() + 20_000;
                            if b.panel_open {
                                b.panel_show();
                            }
                            _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONASTERISK);
                        }
                        b.redraw();
                    } else if playing {
                        b.redraw();
                    }
                    if b.beat % 8 == 0 {
                        b.refresh();
                    }
                    if b.beat % 7200 == 0 {
                        update::look(Win::of(b.hwnd), WM_UPDATE, b.settings.tests, false);
                    }
                });
            }
            WM_MOUSEMOVE => {
                with(|b| {
                    let hot = b.at(l);
                    if hot != b.hot {
                        b.hot = hot;
                        b.redraw();
                    }
                    let mut track = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                    _ = TrackMouseEvent(&mut track);
                });
            }
            WM_MOUSELEAVE => {
                with(|b| {
                    b.hot = None;
                    b.redraw();
                });
            }
            WM_LBUTTONUP => {
                with(|b| {
                    if let Some(act) = b.at(l) {
                        b.click(act);
                    }
                });
            }
            WM_MBUTTONUP => {
                with(|b| match b.at(l) {
                    Some(Act::Task(i)) => {
                        if let Some(t) = b.tasks.get(i) {
                            open(&t.path, "");
                        }
                    }
                    Some(Act::Status) => _ = b.sound.send(Sound::Mute),
                    _ => {}
                });
            }
            WM_RBUTTONUP => {
                // The menu runs a message loop of its own, so the bar must not be held while it is open.
                let act = with(|b| b.at(l)).flatten();
                let taken = THE.with(|b| b.borrow_mut().take());
                if let Some(mut bar) = taken {
                    bar.menu(act);
                    THE.with(|b| *b.borrow_mut() = Some(bar));
                }
            }
            WM_MOUSEWHEEL => {
                with(|b| {
                    let mut p = POINT { x: (l.0 & 0xFFFF) as i16 as i32, y: (l.0 >> 16 & 0xFFFF) as i16 as i32 };
                    _ = ScreenToClient(hwnd, &mut p);
                    let turned = (w.0 >> 16) as i16;
                    match b.at(LPARAM((p.y as isize) << 16 | (p.x as isize & 0xFFFF))) {
                        Some(Act::Status) => _ = b.sound.send(Sound::Turn(if turned > 0 { 2 } else { -2 })),
                        Some(Act::Pill) if b.song.is_some() => _ = b.keys.send(if turned > 0 { Key::Previous } else { Key::Next }),
                        _ => {}
                    }
                });
            }
            WM_ICON => {
                let picture = take::<Picture>(l);
                with(|b| {
                    b.icons.remove(&picture.key);
                    b.pictures.insert(picture.key.clone(), *picture);
                    b.redraw();
                });
            }
            WM_NOW => {
                let now = take::<Now>(l);
                with(|b| {
                    if b.now != *now {
                        b.now = *now;
                        b.redraw();
                    }
                });
            }
            WM_SONG => {
                let song = take::<Option<Song>>(l);
                with(|b| {
                    b.song = *song;
                    b.redraw();
                    if b.panel_open {
                        b.panel_show();
                    }
                });
            }
            WM_COVER => {
                let cover = take::<Picture>(l);
                with(|b| {
                    b.cover = *cover;
                    b.cover_bitmap = None;
                    b.panel_cover = false;
                    b.redraw();
                    if b.panel_open {
                        b.panel_show();
                    }
                });
            }
            WM_UPDATE => {
                let answer = take::<update::Answer>(l);
                let ready = with(|b| {
                    b.update = match answer.what {
                        update::What::Latest => format!("This is the newest version ({})", crate::VERSION),
                        update::What::Ready => format!("Version {} is ready", answer.version),
                        update::What::Unreachable => "The update page could not be reached".into(),
                        update::What::Refused => "The update was damaged and was not used".into(),
                        update::What::Blocked => "The update could not be put in place".into(),
                    };
                    answer.what == update::What::Ready
                });
                // The new version takes over at once: a bar is back in a moment, and nothing is lost by it.
                if ready == Some(true) {
                    open(own_path(), "");
                }
            }
            WM_STATE => {
                with(|b| b.state());
            }
            WM_PANEL => {
                with(|b| {
                    match w.0 {
                        crate::panel::PREVIOUS => _ = b.keys.send(Key::Previous),
                        crate::panel::PLAY => _ = b.keys.send(Key::PlayPause),
                        crate::panel::NEXT => _ = b.keys.send(Key::Next),
                        crate::panel::STOP => b.timer = None,
                        m if m > crate::panel::MINUTES => b.timer = Some(ticks() + (m - crate::panel::MINUTES) as u64 * 60_000),
                        _ => {}
                    }
                    b.panel_show();
                    b.redraw();
                });
            }
            WM_READ => {
                with(|b| {
                    b.settings = Settings::load();
                    b.weather = Weather::default();
                    _ = b.towns.send(b.settings.town.clone());
                    b.read_look();
                    b.taskbar();
                    b.place();
                });
            }
            WM_WEATHER => {
                let weather = take::<Weather>(l);
                with(|b| {
                    b.weather = *weather;
                    b.redraw();
                });
            }
            WM_SET_TIMER => {
                with(|b| {
                    b.timer = Some(ticks() + w.0 as u64 * 1000);
                    b.redraw();
                });
            }
            WM_APPBAR => {
                with(|b| match w.0 as u32 {
                    ABN_POSCHANGED => b.place(),
                    ABN_FULLSCREENAPP => {
                        // A film or a game over the whole screen goes above the bar.
                        b.full_screen = l.0 != 0;
                        _ = SetWindowPos(hwnd, Some(if b.full_screen { HWND_BOTTOM } else { HWND_TOPMOST }), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                    }
                    _ => {}
                });
            }
            WM_DISPLAYCHANGE | WM_DPICHANGED => {
                with(|b| b.place());
            }
            WM_SETTINGCHANGE | WM_THEMECHANGED | WM_SYSCOLORCHANGE => {
                with(|b| b.read_look());
            }
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            WM_LEAVE => {
                with(|b| b.leaving = true);
                _ = DestroyWindow(hwnd);
            }
            WM_QUERYENDSESSION => return LRESULT(1),
            WM_ENDSESSION => {
                // Windows signs out or shuts down: its taskbar is set back first, so that it is right the next time.
                if w.0 != 0 {
                    taskbar::restore();
                }
            }
            WM_CLOSE => _ = DestroyWindow(hwnd),
            WM_DESTROY => {
                let leaving = with(|b| {
                    b.unplace();
                    b.leaving
                });
                if leaving != Some(true) {
                    taskbar::restore();
                }
                PostQuitMessage(0);
            }
            _ => {
                let shell = with(|b| b.shell_message);
                if shell.is_some_and(|m| m == message && m != 0) {
                    with(|b| b.refresh());
                    return LRESULT(0);
                }
                return DefWindowProcW(hwnd, message, w, l);
            }
        }
        LRESULT(0)
    }
}

pub fn run() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match arguments.first().map(String::as_str) {
        Some("--restore") => return taskbar::restore(),
        Some("--guard") => return taskbar::wait_for(arguments.get(1).and_then(|a| a.parse().ok()).unwrap_or(0)),
        _ => {}
    }
    unsafe {
        // One bar at a time. A new run takes the place of the one before, which is how an update comes in.
        if let Ok(old) = FindWindowW(CLASS, None) {
            _ = PostMessageW(Some(old), WM_LEAVE, WPARAM(0), LPARAM(0));
            for _ in 0..60 {
                if FindWindowW(CLASS, None).is_err() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
        }
        let _com = Com::start();
        update::sweep_old_versions();
        let settings = Settings::load();
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let class = WNDCLASSW { lpfnWndProc: Some(handle), hInstance: instance.into(), lpszClassName: CLASS, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() };
        RegisterClassW(&class);
        let style = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP;
        let Ok(hwnd) = CreateWindowExW(style, CLASS, &h(crate::NAME), WS_POPUP, 0, 0, 100, 48, None, None, Some(instance.into()), None) else { return };
        let theme = settings.theme();
        let Ok(canvas) = Canvas::new(hwnd, &theme) else { return };
        let (keys, key_end) = channel();
        let (sound, sound_end) = channel::<Sound>();
        let (towns, towns_end) = channel::<String>();
        let shell_message = RegisterWindowMessageW(w!("SHELLHOOK"));
        _ = RegisterShellHookWindow(hwnd);
        let mut bar = Bar {
            hwnd,
            canvas,
            look: Look::read(&theme),
            settings,
            tasks: Vec::new(),
            pictures: HashMap::new(),
            icons: HashMap::new(),
            front: 0,
            now: Now::default(),
            song: None,
            cover: Picture::default(),
            cover_bitmap: None,
            zones: Vec::new(),
            hot: None,
            timer: None,
            rang: 0,
            keys,
            sound,
            shell_message,
            registered: false,
            full_screen: false,
            update: String::new(),
            leaving: false,
            beat: 0,
            panel: crate::panel::start(),
            panel_open: false,
            pill: Rect::default(),
            rested: 0,
            panel_cover: false,
            weather: Weather::default(),
            towns,
        };
        // Whatever an earlier run left behind is put right first. Only then is the taskbar put away, with the guard watching.
        taskbar::restore();
        if bar.settings.replace {
            taskbar::guard();
        }
        bar.taskbar();
        bar.place();
        bar.refresh();
        _ = bar.towns.send(bar.settings.town.clone());
        let tests = bar.settings.tests;
        crate::find::start();
        crate::switch::set_win(bar.settings.win_key);
        crate::switch::start(bar.settings.alt_tab);
        THE.with(|b| *b.borrow_mut() = Some(bar));

        let window = Win::of(hwnd);
        media::watch(window, WM_SONG, WM_COVER, key_end);
        weather::watch(window, WM_WEATHER, towns_end);
        std::thread::spawn(move || {
            let _com = Com::start();
            let mut meter = Meter::new();
            loop {
                match sound_end.recv_timeout(std::time::Duration::from_millis(1000)) {
                    Ok(Sound::Turn(by)) => meter.turn(by),
                    Ok(Sound::Mute) => meter.mute(),
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
                    Err(_) => {}
                }
                window.send(WM_NOW, 0, meter.read());
            }
        });
        if std::env::var("DOCKT_QUIET").is_err() {
            update::look(window, WM_UPDATE, tests, false);
        }
        SetTimer(Some(hwnd), 1, 250, None);
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}
