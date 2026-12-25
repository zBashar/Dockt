//! "Make it yours": one window for the look, which widgets are on the bar, their order and side, and the switches.
//! Every press is saved and shown on the bar at once; there is nothing to confirm.
use crate::base::*;
use crate::look::*;
use crate::rules;
use crate::settings::{LOOKS, MORE, Settings, WORLD};
use std::cell::RefCell;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, VK_ESCAPE};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

pub const CLASS: PCWSTR = w!("DocktEdit");
const WM_OPEN: u32 = WM_APP + 60;
/// Writes what the window shows into `edit.txt`, for the tests.
pub const WM_STATE: u32 = WM_APP + 61;

const WIDE: f32 = 900.;
const TALL: f32 = 690.;
const SIDE: f32 = 22.;
const HEAD: f32 = 56.;
const ROW: f32 = 34.;
const ROWS: usize = 7;
const LIST: f32 = 258.;
/// After this long everything has arrived and the window is at rest.
const ARRIVED: u64 = 600;
/// The kinds of looks, and the first look of each.
const GROUPS: [(&str, usize); 6] = [("Colours and glass", 0), ("Black", 22), ("White", 30), ("Other desktops", 37), ("Frosted glass", 48), ("Island", crate::settings::ISLAND)];
const SWITCHES: [&str; 14] = ["Bar at the top", "Seconds on the clock", "Processor and memory", "Alt+Tab with live cards", "The Windows key opens the search", "Put the taskbar of Windows away", "Words of the song, from lrclib.net", "Notifications and login codes on the bar", "Programs in a dock at the bottom", "Dock signs grow under the mouse", "The dock hides until the mouse comes", "Care for an OLED screen", "Timers and notifications in the song pill", "Start with Windows"];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit {
    Close,
    Look(usize),
    /// A kind of looks: colours, black, white, other desktops.
    Group(usize),
    /// Back to the look this copy had before it was moved to the starting look.
    Before,
    /// 0 as Windows, 1 light, 2 dark.
    Shade(usize),
    /// 0 as Windows, 1 English, 2 Arabic.
    Language(usize),
    /// A widget on the bar: pressed and pulled, it moves in the order.
    Row(usize),
    /// Which side of the bar it keeps to.
    Side(usize),
    Off(usize),
    /// The next town for the second clock.
    Town,
    Add(usize),
    Switch(usize),
}

struct Edit {
    hwnd: HWND,
    canvas: Canvas,
    look: Look,
    square: bool,
    settings: Settings,
    /// The colours of every look, for the tiles.
    looks: Vec<Look>,
    zones: Vec<(Rect, Hit)>,
    hot: Option<Hit>,
    /// The row that is being pulled.
    pulled: Option<usize>,
    /// Rows scrolled past, when there are more than fit.
    first: usize,
    /// Which kind of looks is shown.
    group: usize,
    /// When it was opened: it grows first, then its parts arrive from the top.
    born: u64,
}

thread_local! {
    static THE: RefCell<Option<Edit>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Edit) -> R) -> Option<R> {
    THE.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(f)))
}

fn words_of(more: &str) -> &'static str {
    MORE.iter().find(|m| m.0 == more).map_or("", |m| m.1)
}

impl Edit {
    fn redraw(&self) {
        unsafe { _ = InvalidateRect(Some(self.hwnd), None, false) }
    }

    /// Reads the settings and the colours again.
    fn read(&mut self) {
        self.settings = Settings::load();
        crate::words::choose(&self.settings.language);
        let theme = self.settings.theme();
        self.look = Look::read(&theme);
        self.square = theme.style == Style::Kashkool;
        _ = self.canvas.set_fonts(&theme);
        self.looks = (0..LOOKS.len()).map(|i| Look::read(&Settings { look: i, ..self.settings.clone() }.theme())).collect();
        self.first = self.first.min(self.settings.more.len().saturating_sub(ROWS));
    }

    /// Saves, tells the bar, and shows the change here too.
    fn apply(&mut self) {
        self.settings.save();
        unsafe {
            if let Ok(bar) = FindWindowW(crate::bar::CLASS, None) {
                _ = PostMessageW(Some(bar), crate::bar::WM_READ, WPARAM(0), LPARAM(0));
            }
        }
        self.read();
        self.redraw();
    }

    fn open(&mut self) {
        self.read();
        self.group = GROUPS.iter().rposition(|g| g.1 <= self.settings.look).unwrap_or(0);
        unsafe {
            self.canvas.fit(1.);
            self.canvas.resize();
            let scale = self.canvas.scale();
            // Inside the room the bar and the dock leave, with a little to spare.
            let mut area = RECT { left: 0, top: 0, right: GetSystemMetrics(SM_CXSCREEN), bottom: GetSystemMetrics(SM_CYSCREEN) };
            _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut area as *mut _ as *mut _), Default::default());
            let gap = (rules::GAP * scale) as i32;
            let (w, h) = (((WIDE * scale) as i32).min(area.right - area.left - 2 * gap), ((TALL * scale) as i32).min(area.bottom - area.top - 2 * gap));
            // With less room than it wants, all of it is drawn smaller, so that nothing is cut off.
            let fit = (h as f32 / (TALL * scale)).min(w as f32 / (WIDE * scale)).min(1.);
            self.canvas.fit(fit);
            let (w, h) = ((WIDE * scale * fit) as i32, (TALL * scale * fit) as i32);
            let (x, y) = (area.left + (area.right - area.left - w) / 2, (area.top + (area.bottom - area.top - h) / 2).max(area.top + gap));
            _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), x, y, w, h, SWP_SHOWWINDOW);
            self.canvas.resize();
            _ = SetForegroundWindow(self.hwnd);
        }
        self.born = ticks();
        crate::beat::on(self.hwnd, 5);
        self.redraw();
    }

    fn switched(&self, i: usize) -> bool {
        let s = &self.settings;
        match i {
            0 => s.top,
            1 => s.seconds,
            2 => s.meters,
            3 => s.alt_tab,
            4 => s.win_key,
            5 => s.replace,
            6 => s.lyrics,
            7 => s.notes,
            8 => s.dock,
            9 => s.dock_zoom,
            10 => s.dock_hide,
            11 => s.oled,
            12 => s.pill_all,
            _ => starts_with_windows(),
        }
    }

    fn press(&mut self, hit: Hit) {
        let s = &mut self.settings;
        match hit {
            Hit::Close => {
                unsafe { _ = ShowWindow(self.hwnd, SW_HIDE) };
                return;
            }
            Hit::Look(i) => {
                s.look = i;
                if LOOKS[i].0 == s.before {
                    s.before.clear();
                }
            }
            Hit::Before => {
                if let Some(i) = LOOKS.iter().position(|l| l.0 == s.before) {
                    s.look = i;
                    self.group = GROUPS.iter().rposition(|g| g.1 <= i).unwrap_or(0);
                }
                s.before.clear();
            }
            Hit::Group(i) => {
                self.group = i;
                self.redraw();
                return;
            }
            Hit::Shade(i) => s.dark = [None, Some(false), Some(true)][i],
            Hit::Language(i) => s.language = ["", "en", "ar"][i].into(),
            Hit::Row(_) => return,
            Hit::Side(i) => {
                let Some(name) = s.more.get(i).cloned() else { return };
                if s.left.contains(&name) { s.left.retain(|l| *l != name) } else { s.left.push(name) }
            }
            Hit::Off(i) => {
                let Some(name) = s.more.get(i).cloned() else { return };
                s.turn(&name, false);
            }
            Hit::Town => {
                let at = WORLD.iter().position(|w| w.0 == s.world).map_or(0, |at| (at + 1) % WORLD.len());
                s.world = WORLD[at].0.into();
            }
            Hit::Add(i) => s.turn(MORE[i].0, true),
            Hit::Switch(i) => match i {
                0 => s.top = !s.top,
                1 => s.seconds = !s.seconds,
                2 => s.meters = !s.meters,
                3 => s.alt_tab = !s.alt_tab,
                4 => s.win_key = !s.win_key,
                5 => s.replace = !s.replace,
                6 => s.lyrics = !s.lyrics,
                7 => s.notes = !s.notes,
                8 => s.dock = !s.dock,
                9 => s.dock_zoom = !s.dock_zoom,
                10 => s.dock_hide = !s.dock_hide,
                11 => s.oled = !s.oled,
                12 => s.pill_all = !s.pill_all,
                _ => start_with_windows(!starts_with_windows()),
            },
        }
        self.apply();
    }

    /// While a row is pulled: it takes the place the mouse is over.
    fn pull(&mut self, y: f32) {
        let Some(from) = self.pulled else { return };
        let count = self.settings.more.len();
        let to = (((y - LIST) / ROW).floor().max(0.) as usize + self.first).min(count.saturating_sub(1));
        if to != from && from < count {
            let name = self.settings.more.remove(from);
            self.settings.more.insert(to, name);
            self.pulled = Some(to);
            self.apply();
        }
    }

    /// A rounded word to press. Gives back where the next one starts.
    fn chip(&mut self, x: f32, y: f32, words: &str, hit: Hit, on: bool, asleep: bool) -> f32 {
        let look = self.look;
        let w = self.canvas.measure(words, Font::Small) + 24.;
        let r = rect(x, y, x + w, y + 28.);
        let round = if self.square { 0. } else { 14. };
        let hot = self.hot == Some(hit) && !asleep;
        // What is chosen is a brighter ground with full text, never the accent: colour is kept for what one does.
        self.canvas.fill(r, if on { alpha(look.text, if hot { 0.22 } else { 0.16 }) } else if hot { look.selected } else { look.hover }, round);
        self.canvas.text_in(words, r, Font::Small, if asleep { look.faint } else { look.text }, Align::Center, false);
        if !asleep {
            self.zones.push((r, hit));
        }
        r.r + 8.
    }

    fn paint(&mut self) {
        // The pane grows out of its top edge first, then its groups arrive one after another.
        let since = ticks().saturating_sub(self.born);
        self.canvas.grow_from(rules::grown(since), true);
        if !self.canvas.begin(rgb(0, 0.)) {
            return;
        }
        self.zones.clear();
        self.canvas.mirror(crate::words::arabic(), WIDE);
        let look = self.look;
        let whole = rect(0., 0., WIDE, TALL);
        let round = if self.square { 0. } else { rules::PANEL };
        let card = if self.square { 0. } else { rules::CARD };
        let ground = alpha(look.text, 0.06);
        let below = LIST + ROWS as f32 * ROW + 20.;
        self.canvas.veil(rules::grown(since));
        self.canvas.fill(whole, alpha(look.card, 1.), round);
        self.canvas.stroke(whole, if self.square { look.text } else { look.line }, round, if self.square { 1.5 } else { 1. });
        self.canvas.text("Make it yours", rect(SIDE, 12., 400., HEAD), Font::Title, look.text);
        let close = rect(WIDE - 50., 14., WIDE - 16., 46.);
        if self.hot == Some(Hit::Close) {
            self.canvas.fill(close, look.hover, if self.square { 0. } else { 8. });
        }
        self.canvas.icon(0xE711, close, 12., look.dim);
        self.zones.push((close, Hit::Close));

        // ---- the look: one tile each, in its own colours
        self.canvas.part(rules::content(since, 0), 6.);
        self.canvas.fill(rect(SIDE - 10., 52., WIDE - SIDE + 10., 226.), ground, card);
        self.canvas.text("Look", rect(SIDE, 58., 300., 80.), Font::Small, look.dim);
        let mut x = SIDE + self.canvas.measure("Look", Font::Small) + 18.;
        // The kind the program starts with comes first in the row, though its look is the last in the list.
        let order = std::iter::once(GROUPS.len() - 1).chain(0..GROUPS.len() - 1);
        for (g, (words, _)) in order.map(|g| (g, GROUPS[g])) {
            let w = self.canvas.measure(words, Font::Small) + 18.;
            let r = rect(x, 58., x + w, 80.);
            let on = self.group == g;
            if on || self.hot == Some(Hit::Group(g)) {
                self.canvas.fill(r, if on { look.selected } else { look.hover }, if self.square { 0. } else { 11. });
            }
            self.canvas.text_in(words, r, Font::Small, if on { look.text } else { look.dim }, Align::Center, false);
            self.zones.push((r, Hit::Group(g)));
            x += w + 4.;
        }
        if !self.settings.before.is_empty() {
            // One press brings back the look this copy had before it was moved to the starting look.
            let words = "Back to the look before";
            let w = self.canvas.measure(words, Font::Small) + 18.;
            let r = rect(x + 10., 58., x + 10. + w, 80.);
            self.canvas.fill(r, if self.hot == Some(Hit::Before) { look.selected } else { look.hover }, if self.square { 0. } else { 11. });
            self.canvas.text_in(words, r, Font::Small, look.accent, Align::Center, false);
            self.zones.push((r, Hit::Before));
        }
        let each = (WIDE - 2. * SIDE - 10. * 6.) / 11.;
        let from = GROUPS[self.group].1;
        let to = GROUPS.get(self.group + 1).map_or(LOOKS.len(), |g| g.1);
        for i in from..to {
            let (col, row) = ((i - from) % 11, (i - from) / 11);
            let l = SIDE + col as f32 * (each + 6.);
            let t = 84. + row as f32 * 50.;
            let tile = rect(l, t, l + each, t + 42.);
            let its = self.looks.get(i).copied().unwrap_or(look);
            let round = match LOOKS[i].1 {
                Style::Kashkool => 0.,
                Style::Mac => 14.,
                _ => 8.,
            };
            // A glass look shows its glass: the desktop behind this very tile.
            if its.back >= 2 && !its.square { self.canvas.surface(tile, round, &its) } else { self.canvas.fill(tile, alpha(its.card, 1.), round) }
            self.canvas.stroke(tile, if self.settings.look == i { look.accent } else { look.line }, round, if self.settings.look == i { 2.5 } else { 1. });
            self.canvas.fill(rect(tile.l + 10., tile.b - 9., tile.l + 26., tile.b - 6.), its.accent, 1.5);
            self.canvas.text_in(LOOKS[i].0, rect(tile.l + 2., tile.t + 2., tile.r - 2., tile.b - 10.), Font::Small, its.text, Align::Center, false);
            self.zones.push((tile, Hit::Look(i)));
        }
        let mut x = SIDE;
        let shade = match self.settings.dark {
            None => 0,
            Some(false) => 1,
            Some(true) => 2,
        };
        for (i, words) in ["Light or dark as Windows", "Light", "Dark"].into_iter().enumerate() {
            x = self.chip(x, 190., words, Hit::Shade(i), shade == i, false);
        }
        x += 14.;
        let language = match self.settings.language.as_str() {
            "en" => 1,
            "ar" => 2,
            _ => 0,
        };
        for (i, words) in ["Language as Windows", "English", "العربية"].into_iter().enumerate() {
            x = self.chip(x, 190., words, Hit::Language(i), language == i, false);
        }

        // ---- what is on the bar, in its order
        let middle = 456.;
        self.canvas.part(rules::content(since, 1), 6.);
        self.canvas.fill(rect(SIDE - 10., 230., middle - 12., below), ground, card);
        self.canvas.fill(rect(middle - 6., 230., WIDE - SIDE + 10., below), ground, card);
        self.canvas.text("On the bar  ·  pull a line to move it", rect(SIDE, 232., middle - 12., 254.), Font::Small, look.dim);
        let more = self.settings.more.clone();
        if more.is_empty() {
            self.canvas.text("Nothing yet. Press one on the right.", rect(SIDE, LIST, middle - 12., LIST + ROW), Font::Body, look.faint);
        }
        for (n, name) in more.iter().enumerate().skip(self.first).take(ROWS) {
            let t = LIST + (n - self.first) as f32 * ROW;
            let row = rect(SIDE - 6., t, middle - 16., t + ROW - 3.);
            let round = if self.square { 0. } else { rules::ROW };
            let pulled = self.pulled == Some(n);
            if pulled || matches!(self.hot, Some(Hit::Row(i) | Hit::Side(i) | Hit::Off(i)) if i == n) {
                self.canvas.fill(row, if pulled { look.selected } else { look.hover }, round);
            }
            self.canvas.icon(0xE700, rect(row.l + 2., row.t, row.l + 30., row.b), 12., look.faint);
            let off = rect(row.r - 30., row.t, row.r, row.b);
            let left = self.settings.left.contains(name);
            let side_w = self.canvas.measure("Right", Font::Small) + 20.;
            let side = rect(off.l - side_w - 4., row.t + 4., off.l - 4., row.b - 4.);
            let words = match name.as_str() {
                "weather" => crate::words::with("Weather of {}", &[&self.settings.town]),
                "rate" => crate::words::with("What {} is worth", &[&self.settings.rate.to_uppercase()]),
                "world" => crate::words::with("Clock of {}  ·  press for the next town", &[&self.settings.world]),
                other => words_of(other).to_string(),
            };
            // A long name takes the smaller letters before it is cut.
            let room = rect(row.l + 34., row.t, side.l - 6., row.b);
            let font = if self.canvas.measure(&words, Font::Body) > room.w() - 2. { Font::Small } else { Font::Body };
            self.canvas.text(&words, room, font, look.text);
            self.canvas.fill(side, if self.hot == Some(Hit::Side(n)) { look.selected } else { look.hover }, if self.square { 0. } else { 10. });
            self.canvas.text_in(if left != crate::words::arabic() { "Left" } else { "Right" }, side, Font::Small, look.dim, Align::Center, false);
            self.canvas.icon(0xE711, off, 10., if self.hot == Some(Hit::Off(n)) { look.text } else { look.dim });
            // The small things to press come first, so that they win over the line they sit on.
            self.zones.push((side, Hit::Side(n)));
            self.zones.push((off, Hit::Off(n)));
            if name == "world" {
                self.zones.push((rect(row.l + 34., row.t, side.l - 6., row.b), Hit::Town));
            }
            self.zones.push((row, Hit::Row(n)));
        }
        if more.len() > ROWS {
            self.canvas.text(&crate::words::with("{} to {} of {}  ·  the wheel shows the rest", &[&(self.first + 1).to_string(), &(self.first + ROWS).min(more.len()).to_string(), &more.len().to_string()]), rect(SIDE, LIST + ROWS as f32 * ROW, middle - 12., LIST + ROWS as f32 * ROW + 20.), Font::Small, look.faint);
        }

        // ---- what can be added
        self.canvas.text("Add to the bar", rect(middle + 6., 232., WIDE - SIDE, 254.), Font::Small, look.dim);
        let (mut x, mut y) = (middle + 6., LIST);
        for (i, (name, words)) in MORE.iter().enumerate() {
            if self.settings.has(name) {
                continue;
            }
            // Weather and money need a word that is typed into the search.
            let asleep = matches!(*name, "weather" | "rate") || matches!(*name, "sun" | "prayer") && self.settings.town.is_empty();
            if x + self.canvas.measure(words, Font::Small) + 24. > WIDE - SIDE {
                (x, y) = (middle + 6., y + 34.);
            }
            x = self.chip(x, y, words, Hit::Add(i), false, asleep);
        }
        let hint = rect(300., LIST + ROWS as f32 * ROW + 28., WIDE - SIDE, LIST + ROWS as f32 * ROW + 50.);
        self.canvas.text_in("Weather and money: press the Windows key, then type \"weather Riyadh\" or \"rate usd sar\".", hint, Font::Small, look.faint, Align::Right, false);

        // ---- the switches
        let top = LIST + ROWS as f32 * ROW + 28.;
        self.canvas.part(rules::content(since, 2), 6.);
        self.canvas.fill(rect(SIDE - 10., top - 4., WIDE - SIDE + 10., TALL - 10.), ground, card);
        self.canvas.text("Switches", rect(SIDE, top, 300., top + 22.), Font::Small, look.dim);
        let (mut x, mut y) = (SIDE, top + 26.);
        for (i, words) in SWITCHES.into_iter().enumerate() {
            if x + self.canvas.measure(words, Font::Small) + 24. > WIDE - SIDE {
                (x, y) = (SIDE, y + 34.);
            }
            let on = self.switched(i);
            x = self.chip(x, y, words, Hit::Switch(i), on, false);
        }
        self.canvas.end();
    }

    fn spot(&self, l: LPARAM) -> Dot {
        let scale = self.canvas.scale();
        dot(self.canvas.flip_x((l.0 & 0xFFFF) as i16 as f32 / scale), (l.0 >> 16 & 0xFFFF) as i16 as f32 / scale)
    }

    fn at(&self, l: LPARAM) -> Option<Hit> {
        let p = self.spot(l);
        self.zones.iter().find(|z| z.0.has(p)).map(|z| z.1)
    }

    fn state(&self) {
        let mut r = RECT::default();
        unsafe { _ = GetWindowRect(self.hwnd, &mut r) }
        let scale = self.canvas.scale();
        let mut out = format!("more {}\r\nleft {}\r\nlook {}\r\n", self.settings.more.join(","), self.settings.left.join(","), LOOKS[self.settings.look].0);
        for (zone, hit) in &self.zones {
            let zone = self.canvas.flip(*zone);
            out += &format!("zone {} {} {hit:?}\r\n", r.left + ((zone.l + zone.r) / 2. * scale) as i32, r.top + ((zone.t + zone.b) / 2. * scale) as i32);
        }
        _ = std::fs::write(join(&crate::settings::folder(), "edit.txt"), out);
    }
}

unsafe extern "system" fn handle(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_PAINT => {
                with(|e| e.paint());
                _ = ValidateRect(Some(hwnd), None);
            }
            WM_OPEN => _ = with(|e| e.open()),
            WM_TIMER if w.0 == 5 => {
                // Only while it arrives: after that nothing here moves by itself.
                let still = with(|e| {
                    e.redraw();
                    ticks().saturating_sub(e.born) < ARRIVED && IsWindowVisible(e.hwnd).as_bool()
                });
                if still != Some(true) {
                    crate::beat::off(hwnd, 5);
                }
            }
            WM_STATE => _ = with(|e| e.state()),
            WM_NCHITTEST => {
                // The top of the window moves it, as a title bar does.
                let mut at = POINT { x: (l.0 & 0xFFFF) as i16 as i32, y: (l.0 >> 16 & 0xFFFF) as i16 as i32 };
                _ = ScreenToClient(hwnd, &mut at);
                let caption = with(|e| {
                    let scale = e.canvas.scale();
                    (at.y as f32) < HEAD * scale && e.canvas.flip_x(at.x as f32 / scale) < WIDE - 56.
                });
                return LRESULT(if caption == Some(true) { HTCAPTION } else { HTCLIENT } as isize);
            }
            WM_MOUSEMOVE => {
                with(|e| {
                    if e.pulled.is_some() {
                        let y = e.spot(l).y;
                        return e.pull(y);
                    }
                    let hot = e.at(l);
                    if hot != e.hot {
                        e.hot = hot;
                        e.redraw();
                    }
                });
            }
            WM_LBUTTONDOWN => {
                with(|e| {
                    if let Some(Hit::Row(i)) = e.at(l) {
                        e.pulled = Some(i);
                        SetCapture(hwnd);
                        e.redraw();
                    }
                });
            }
            WM_LBUTTONUP => {
                with(|e| {
                    if e.pulled.take().is_some() {
                        _ = ReleaseCapture();
                        return e.redraw();
                    }
                    if let Some(hit) = e.at(l) {
                        e.press(hit);
                    }
                });
            }
            WM_MOUSEWHEEL => {
                with(|e| {
                    let up = (w.0 >> 16) as i16 > 0;
                    let most = e.settings.more.len().saturating_sub(ROWS);
                    e.first = if up { e.first.saturating_sub(1) } else { (e.first + 1).min(most) };
                    e.redraw();
                });
            }
            WM_KEYDOWN if w.0 == VK_ESCAPE.0 as usize => _ = ShowWindow(hwnd, SW_HIDE),
            WM_CLOSE => _ = ShowWindow(hwnd, SW_HIDE),
            _ => return DefWindowProcW(hwnd, message, w, l),
        }
        LRESULT(0)
    }
}

/// Makes the hidden window. On the thread that handles the messages.
pub fn start() {
    unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let class = WNDCLASSW { lpfnWndProc: Some(handle), hInstance: instance.into(), lpszClassName: CLASS, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() };
        RegisterClassW(&class);
        let style = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP;
        let Ok(hwnd) = CreateWindowExW(style, CLASS, &h(crate::NAME), WS_POPUP, 0, 0, 100, 100, None, None, Some(instance.into()), None) else { return };
        let settings = Settings::load();
        let theme = settings.theme();
        let Ok(canvas) = Canvas::new(hwnd, &theme) else { return };
        let edit = Edit { hwnd, canvas, look: Look::read(&theme), square: false, settings, looks: Vec::new(), zones: Vec::new(), hot: None, pulled: None, first: 0, group: 0, born: 0 };
        THE.with(|s| *s.borrow_mut() = Some(edit));
    }
}

pub fn open() {
    unsafe {
        if let Ok(window) = FindWindowW(CLASS, None) {
            _ = PostMessageW(Some(window), WM_OPEN, WPARAM(0), LPARAM(0));
        }
    }
}
