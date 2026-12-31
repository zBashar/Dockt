//! The settings' pages of the window tiling and of the hot corners: which screen, which layout, layouts of one's own
//! drawn on a picture of the screen, the gap, the programs and the keys; and what each corner of the screen does.
use super::*;
use crate::layout::{self, LAYOUTS, Node, OWN, Own};
use crate::tile;

pub const PAGE: usize = 9;
pub const CORNERS: usize = 10;
const DRAGS: [&str; 3] = ["Others move aside", "Swap on release", "Leave it where I drop it"];
const SPEEDS: [&str; 4] = ["Off", "Fast", "Normal", "Slow"];
const JOINS: [&str; 3] = ["Last place", "Main place", "Next to the active window"];
const CLOSES: [&str; 2] = ["Others fill the space", "Keep the space empty"];

/// How many programs the list of a corner shows at once, and all there are: what Windows starts and the name.
pub(super) const SEEN: usize = 8;
static PROGRAMS: std::sync::Mutex<Vec<(String, String)>> = std::sync::Mutex::new(Vec::new());

/// What can be pressed on these pages.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tap {
    /// All screens, or one of them.
    Every,
    Screen(usize),
    /// No tiling on it, a layout, one of one's own to change or to take away, a new one.
    Off,
    Layout(usize),
    Change(usize),
    Away(usize),
    New,
    /// On the drawing: a line, a place cut across or down, all of it kept or thrown away.
    Line(u32),
    Bare(u32),
    Across(usize),
    Down(usize),
    Draw,
    Keep,
    Leave,
    /// The knob of a slider: between windows, all the edges at once, then top, right, bottom and left.
    Pad(usize),
    /// One word of a row: what a pulled window does, how fast, where a new one goes, what a closed one leaves.
    Way(usize, usize),
    /// The rest of the page, shown or put away.
    More,
    /// The shares of columns and rows, and everything, as at first.
    Even,
    Reset,
    /// The program for the big place (0: none), and one that is never tiled.
    Big(usize),
    Float(usize),
    Key(usize),
    Usual,
    /// A corner, what it does, and the key held for it.
    Corner(usize),
    Does(usize),
    Hold(usize),
    /// The screen whose corners are shown, and a program of the list.
    Beside(usize),
    App(usize),
    /// Another program arranges windows too: its own settings, or our tiling off.
    Theirs,
    Yield,
}

#[derive(Default)]
pub struct Tiling {
    /// The screen the layouts are chosen for; none: all of them.
    screen: Option<usize>,
    /// The layout that is being drawn, with where it lies on the page and the line in the hand.
    pub drawing: Option<Own>,
    board: Rect,
    pub line: Option<u32>,
    /// The key that is waited for.
    pub waits: Option<usize>,
    /// The corner whose list is open.
    pub corner: Option<usize>,
    /// Which screen's corners are shown; the programs to choose from, once they are asked for, and the first one seen.
    beside: usize,
    pub picks: bool,
    pub from: usize,
    /// The slider in the hand, and where each one lies.
    pub pad: Option<usize>,
    tracks: [Rect; 6],
    more: bool,
    /// The programs that are open, looked at now and then: the file and the name.
    apps: Vec<(String, String)>,
    apps_at: u64,
    /// Another program that arranges windows: its name and the file to open for its settings.
    other: Option<(&'static str, String)>,
    other_at: u64,
}

/// A key and what is held with it, as people write it.
pub fn key_name((with, key): (u32, u32)) -> String {
    if key == 0 {
        return crate::words::said("None").to_string();
    }
    let mut out = String::new();
    for (bit, name) in [(8, "Win"), (2, "Ctrl"), (1, "Alt"), (4, "Shift")] {
        if with & bit != 0 {
            out += name;
            out += " + ";
        }
    }
    out + &match key {
        0x25 => "←".into(),
        0x26 => "↑".into(),
        0x27 => "→".into(),
        0x28 => "↓".into(),
        0x0D => "Enter".into(),
        0x20 => "Space".into(),
        0x09 => "Tab".into(),
        0xBB => "=".into(),
        0xBD => "−".into(),
        0x21 => "Page Up".into(),
        0x22 => "Page Down".into(),
        0x23 => "End".into(),
        0x24 => "Home".into(),
        0x70..=0x87 => format!("F{}", key - 0x6F),
        0x30..=0x39 | 0x41..=0x5A => char::from_u32(key).unwrap_or('?').to_string(),
        0x60..=0x69 => format!("Num {}", key - 0x60),
        _ => {
            let c = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::MapVirtualKeyW(key, windows::Win32::UI::Input::KeyboardAndMouse::MAPVK_VK_TO_CHAR) } & 0x7FFF;
            char::from_u32(c).filter(|c| !c.is_control()).map_or(format!("{key:X}"), |c| c.to_string())
        }
    }
}

/// A layout in small, drawn from the same places the windows get. The first place, the big one, is stronger.
pub fn mini(canvas: &Canvas, r: Rect, tree: &Node, ink: Color, soft: Color, square: bool) {
    let mut all = Vec::new();
    layout::lay(tree, [r.l, r.t, r.r, r.b], 1.25, &|_, at| at, &[], &mut all);
    for (i, p) in all {
        // Left is left on the screen, in a window laid out from right to left too.
        let p = if canvas.mirrored() { [r.l + r.r - p[2], p[1], r.l + r.r - p[0], p[3]] } else { p };
        canvas.fill(rect(p[0], p[1], p[2], p[3]), if i == 0 { ink } else { soft }, if square { 0. } else { 2.5 });
    }
}

/// The screens as they stand beside each other, fitted into this room.
pub fn stand(screens: &[(isize, u32, [f32; 4])], room: Rect) -> Vec<Rect> {
    let edge = |f: fn(f32, f32) -> f32, i: usize| screens.iter().map(|s| s.2[i]).reduce(f).unwrap_or(0.);
    let (l, t, r, b) = (edge(f32::min, 0), edge(f32::min, 1), edge(f32::max, 2), edge(f32::max, 3));
    let by = (room.w() / (r - l).max(1.)).min(room.h() / (b - t).max(1.));
    let (ox, oy) = (room.l + (room.w() - (r - l) * by) / 2., room.t + (room.h() - (b - t) * by) / 2.);
    screens.iter().map(|s| rect(ox + (s.2[0] - l) * by, oy + (s.2[1] - t) * by, ox + (s.2[2] - l) * by, oy + (s.2[3] - t) * by).inset(2., 2.)).collect()
}

impl Edit {
    fn tap(&mut self, r: Rect, t: Tap) {
        self.zones.push((r, Hit::Tile(t)));
    }

    /// What the chosen screen (or all of them) has now.
    fn layout_now(&self, screens: &[(isize, u32, [f32; 4])]) -> Option<usize> {
        let plan = |key| self.settings.tile_screens.iter().find(|s| s.0 == key).map_or(Some(self.settings.layout), |s| s.1);
        if !self.settings.tiling {
            return None;
        }
        match self.tiles.screen.and_then(|s| screens.get(s)) {
            Some(s) => plan(s.1),
            None => Some(self.settings.layout),
        }
    }

    pub(super) fn tiles_page(&mut self) {
        let look = self.look;
        let round = if self.square { 0. } else { rules::CARD };
        let own = tile::own_layouts();
        let screens = tile::screens();
        if self.tiles.screen.is_some_and(|s| s >= screens.len()) {
            self.tiles.screen = None;
        }
        let mut y = self.switches(&[(23, 0)], HEAD);

        // ---- another program that does the same
        if self.tiles.other_at == 0 || ticks() - self.tiles.other_at > 4000 {
            (self.tiles.other, self.tiles.other_at) = (tile::other_arranger(), ticks());
        }
        if let Some((name, _)) = self.tiles.other.clone().filter(|_| self.settings.tiling) {
            let card = rect(LEFT, y + 2., RIGHT, y + 92.);
            self.canvas.fill(card, alpha(look.text, 0.06), round);
            let words = crate::words::with("{} arranges windows too. Use only one of them, or both move the same windows.", &[name]);
            self.canvas.text_in(&words, rect(card.l + 14., card.t + 6., card.r - 14., card.t + 48.), Font::Small, look.text, Align::Left, true);
            let x = self.chip(card.l + 14., card.t + 52., &crate::words::with("Open {}", &[name]), Hit::Tile(Tap::Theirs), true, false);
            self.chip(x, card.t + 52., "Turn off Dockt tiling", Hit::Tile(Tap::Yield), false, false);
            y += 104.;
        }

        // ---- the screens
        if screens.len() > 1 {
            self.label("Screens", y + 4.);
            let room = rect(LEFT, y + 28., RIGHT, y + 28. + 132.);
            self.canvas.fill(room, alpha(look.text, 0.06), round);
            let places = stand(&screens, room.inset(20., 14.));
            for (i, r) in places.into_iter().enumerate() {
                // The picture of the screens is never mirrored: they stand as they stand on the table.
                let r = self.canvas.flip(r);
                let hot = self.hot == Some(Hit::Tile(Tap::Screen(i)));
                let chosen = self.tiles.screen.is_none_or(|s| s == i);
                let small = if self.square { 0. } else { 6. };
                self.canvas.fill(r, alpha(look.text, if hot { 0.16 } else { 0.10 }), small);
                let plan = if self.settings.tiling { self.settings.tile_screens.iter().find(|s| s.0 == screens[i].1).map_or(Some(self.settings.layout), |s| s.1) } else { None };
                match plan {
                    Some(l) => mini(&self.canvas, r.inset(5., 5.), &layout::build(l, layout::shown(l, &own), &own), look.accent, alpha(look.accent, 0.55), self.square),
                    None => self.canvas.text_in("Off", r, Font::Small, look.dim, Align::Center, false),
                }
                if chosen {
                    self.canvas.stroke(r.inset(-2., -2.), look.accent_edge, small + 2., 2.);
                }
                self.tap(r, Tap::Screen(i));
            }
            let mut x = self.chip(LEFT, room.b + 8., "All screens", Hit::Tile(Tap::Every), self.tiles.screen.is_none(), false);
            for i in 0..screens.len() {
                x = self.chip(x, room.b + 8., &crate::words::with("Screen {}", &[&(i + 1).to_string()]), Hit::Tile(Tap::Screen(i)), self.tiles.screen == Some(i), false);
            }
            y = room.b + 48.;
        }

        // ---- the layouts
        self.label("Layout", y + 4.);
        y += 28.;
        let now = self.layout_now(&screens);
        let shape = self.tiles.screen.and_then(|s| screens.get(s)).or(screens.first()).map_or(1.78, |s| (s.2[2] - s.2[0]) / (s.2[3] - s.2[1]).max(1.));
        // The switch above turns it off. One screen by itself is turned off here, and only where there are several.
        let without = (self.settings.tiling && screens.len() > 1 && self.tiles.screen.is_some()) as usize;
        let count = without + LAYOUTS.len() + own.len() + 1;
        let each = (RIGHT - LEFT - 4. * 8.) / 5.;
        let high = 104.;
        for n in 0..count {
            let (l, t) = (LEFT + (n % 5) as f32 * (each + 8.), y + (n / 5) as f32 * (high + 8.));
            let r = rect(l, t, l + each, t + high);
            if n < without {
                let spot = self.choice(r, "Off on this screen", now.is_none(), Hit::Tile(Tap::Off));
                // Windows as they lie by themselves: over each other.
                let (w, h) = (spot.w() * 0.36, spot.h() * 0.5);
                for (dx, dy) in [(0.20, 0.12), (0.42, 0.36)] {
                    let p = rect(spot.l + spot.w() * dx, spot.t + spot.h() * dy, spot.l + spot.w() * dx + w, spot.t + spot.h() * dy + h);
                    self.canvas.fill(p, crate::look::ground(&look), if self.square { 0. } else { 3. });
                    self.canvas.stroke(p, look.dim, if self.square { 0. } else { 3. }, 1.2);
                }
                continue;
            }
            if n == count - 1 {
                let spot = self.choice(r, "New layout", false, Hit::Tile(Tap::New));
                self.canvas.icon(0xE710, spot, 18., look.dim);
                continue;
            }
            let n = n - without;
            let (id, name) = if n < LAYOUTS.len() { (layout::ORDER[n], LAYOUTS[layout::ORDER[n]].to_string()) } else { let o = &own[n - LAYOUTS.len()]; (OWN + o.id, o.name.clone()) };
            let on = now == Some(id);
            // The small signs for one's own lie over the card, so they come first where a press is looked up.
            if matches!(self.hot, Some(Hit::Tile(Tap::Layout(i) | Tap::Change(i) | Tap::Away(i))) if i == id) {
                for (k, (sign, t)) in [(0xE70F, Tap::Change(id)), (0xE711, Tap::Away(id))].into_iter().take(1 + (id >= OWN) as usize).enumerate() {
                    self.tap(rect(r.r - 26. - k as f32 * 26., r.t + 2., r.r - 2. - k as f32 * 26., r.t + 26.), t);
                    _ = sign;
                }
            }
            let spot = self.choice(r, &name, on, Hit::Tile(Tap::Layout(id)));
            // As wide as the screen it is for.
            let w = (spot.w() - 20.).min((spot.h() - 8.) * shape);
            let h = (w / shape).min(spot.h() - 8.);
            let (mx, my) = ((spot.l + spot.r) / 2., (spot.t + spot.b) / 2.);
            let tree = if id >= OWN { own[n - LAYOUTS.len()].tree.clone() } else { layout::build(id, layout::shown(id, &own), &own) };
            let ink = if on { look.accent } else { alpha(look.text, 0.42) };
            mini(&self.canvas, rect(mx - w / 2., my - h / 2., mx + w / 2., my + h / 2.), &tree, ink, Color { a: ink.a * 0.6, ..ink }, self.square);
            if matches!(self.hot, Some(Hit::Tile(Tap::Layout(i) | Tap::Change(i) | Tap::Away(i))) if i == id) {
                for (k, (sign, t)) in [(0xE70F, Tap::Change(id)), (0xE711, Tap::Away(id))].into_iter().take(1 + (id >= OWN) as usize).enumerate() {
                    let s = rect(r.r - 26. - k as f32 * 26., r.t + 2., r.r - 2. - k as f32 * 26., r.t + 26.);
                    self.canvas.fill(s, crate::look::ground(&look), if self.square { 0. } else { 12. });
                    self.canvas.icon(sign, s, 10., if self.hot == Some(Hit::Tile(t)) { look.text } else { look.dim });
                }
            }
        }
        y += count.div_ceil(5) as f32 * (high + 8.);

        if self.tiles.drawing.is_some() {
            y = self.drawing(y + 4., shape);
        }

        // ---- how
        let screen = self.tiles.screen.and_then(|i| screens.get(i)).map_or(0, |s| s.1);
        let pads = tile::pads_of(&self.settings.tile_pads, screen);
        self.label("Padding", y + 4.);
        y = self.pads(&[(0, "Between windows", pads[0]), (1, "Screen edges", pads[1..].iter().copied().max().unwrap_or(0))], y + 28.);
        let ways = |s: &Self, n: usize| [s.settings.tile_drag, s.settings.tile_speed, s.settings.tile_join_at, !s.settings.tile_fill as usize][n];
        for (n, title, words) in [(0, "When I drag a window", &DRAGS[..]), (1, "Animation speed", &SPEEDS[..])] {
            y = self.way(n, title, words, ways(self, n), y);
        }
        // ---- between two windows, and the one in use
        self.label("Between two windows", y + 4.);
        y = self.switches(&[(31, 0)], y + 28.);
        y = self.way(4, "Active window outline", &["None", "Subtle", "Accent colour"], self.settings.tile_line, y);
        // ---- the rest, when it is wanted: a search that leads there opens it
        const REST: [&str; 8] = ["Each edge", "Proportions", "New windows", "When a window closes", "Main window app", "Never tile", "Keyboard shortcuts", "Use keyboard shortcuts"];
        if self.led.is_some_and(|l| REST.contains(&l)) {
            self.tiles.more = true;
        }
        let x = self.chip(LEFT, y + 4., if self.tiles.more { "Fewer options" } else { "More options" }, Hit::Tile(Tap::More), false, false);
        self.chip(x, y + 4., "Reset tiling", Hit::Tile(Tap::Reset), false, false);
        y += 48.;
        if !self.tiles.more {
            return;
        }
        self.label("Each edge", y + 4.);
        y = self.pads(&[(2, "Top", pads[1]), (4, "Bottom", pads[3]), (5, "Left", pads[4]), (3, "Right", pads[2])], y + 28.);
        self.label("Proportions", y + 4.);
        self.canvas.text_in("Drag the space between two windows to change their share. The pencil on a layout sets every column and row.", rect(LEFT + 2., y + 26., RIGHT, y + 62.), Font::Small, look.dim, Align::Left, true);
        self.chip(LEFT, y + 66., "Reset proportions", Hit::Tile(Tap::Even), false, false);
        y += 108.;
        self.label("New windows", y + 4.);
        y = self.switches(&[(27, 0), (28, 0)], y + 28.);
        if self.settings.tile_join {
            y = self.way(2, "", &JOINS, ways(self, 2), y - 24.);
        }
        y = self.way(3, "When a window closes", &CLOSES, ways(self, 3), y);

        // ---- the programs
        if self.tiles.apps.is_empty() || ticks() - self.tiles.apps_at > 4000 {
            self.tiles.apps_at = ticks();
            let mut apps: Vec<(String, String)> = Vec::new();
            let open = crate::tasks::open_windows().into_iter().map(|(w, _, name, _)| (crate::base::leaf(&crate::tasks::program_of(HWND(w as _))).to_lowercase(), name));
            // What was chosen before stays on the list also while it is not open.
            let kept = self.settings.tile_float.iter().chain(Some(&self.settings.tile_big)).map(|p| (p.clone(), p.trim_end_matches(".exe").to_string()));
            for (file, name) in open.chain(kept).filter(|a| !a.0.is_empty()) {
                if !apps.iter().any(|a| a.0 == file) {
                    let mut letters = name.chars();
                    let name = letters.next().map(|c| c.to_uppercase().collect::<String>() + letters.as_str()).unwrap_or_default();
                    apps.push((file, name));
                }
            }
            self.tiles.apps = apps;
        }
        let apps = self.tiles.apps.clone();
        for (words, big) in [("Main window app", true), ("Never tile", false)] {
            self.label(words, y + 4.);
            let (mut x, mut row) = (LEFT, y + 28.);
            if big {
                x = self.chip(x, row, "First opened", Hit::Tile(Tap::Big(0)), self.settings.tile_big.is_empty(), false);
            } else if apps.is_empty() {
                self.canvas.text("Open an app to add it", rect(LEFT + 2., row, RIGHT, row + 28.), Font::Small, look.dim);
            }
            for (i, (file, name)) in apps.iter().enumerate() {
                if x + self.canvas.measure(name, Font::Small) + 24. > RIGHT {
                    (x, row) = (LEFT, row + 36.);
                }
                let (hit, on) = if big { (Tap::Big(i + 1), self.settings.tile_big == *file) } else { (Tap::Float(i), self.settings.tile_float.contains(file)) };
                x = self.chip(x, row, name, Hit::Tile(hit), on, false);
            }
            y = row + 40.;
        }

        // ---- the keys
        self.label("Keyboard shortcuts", y + 4.);
        y = self.switches(&[(29, 0)], y + 28.);
        if self.settings.tile_keys_on {
            let half = (RIGHT - LEFT - 8.) / 2.;
            for (i, (words, _, _)) in tile::KEYS.iter().enumerate() {
                let (l, t) = (LEFT + (i % 2) as f32 * (half + 8.), y + (i / 2) as f32 * 44.);
                let r = rect(l, t, l + half, t + 38.);
                let hot = self.hot == Some(Hit::Tile(Tap::Key(i)));
                let waits = self.tiles.waits == Some(i);
                self.canvas.fill(r, alpha(look.text, if waits { 0.14 } else if hot { 0.10 } else { 0.06 }), if self.square { 0. } else { rules::ROW });
                if waits {
                    self.canvas.stroke(r, look.accent_edge, if self.square { 0. } else { rules::ROW }, 1.5);
                }
                self.canvas.text(words, rect(r.l + 12., r.t, r.r - 160., r.b), Font::Body, look.text);
                let key = if waits { crate::words::said("Press keys...").to_string() } else { key_name(self.settings.tile_keys[i]) };
                self.canvas.text_in(&key, rect(r.r - 170., r.t, r.r - 12., r.b), Font::Small, if waits { look.accent_text } else { look.dim }, Align::Right, false);
                self.tap(r, Tap::Key(i));
            }
            y += tile::KEYS.len().div_ceil(2) as f32 * 44. + 4.;
            let x = self.chip(LEFT, y, "Reset shortcuts", Hit::Tile(Tap::Usual), false, false);
            let others = tile::OTHERS.load(std::sync::atomic::Ordering::Relaxed);
            let taken: Vec<String> = self.settings.tile_keys.iter().enumerate().filter(|(i, k)| others >> i & 1 == 1 && k.1 != 0).map(|(_, k)| key_name(*k)).collect();
            if !taken.is_empty() {
                let words = crate::words::with("Another app uses {}", &[&taken.join(", ")]);
                self.canvas.text(&words, rect(x + 4., y, RIGHT, y + 28.), Font::Small, look.dim);
            }
        }
    }

    /// Sliders for gaps, one under the other, each with its number.
    fn pads(&mut self, rows: &[(usize, &str, u32)], y: f32) -> f32 {
        const EACH: f32 = 44.;
        let look = self.look;
        let card = rect(LEFT, y, RIGHT, y + rows.len() as f32 * EACH);
        self.canvas.fill(card, alpha(look.text, 0.06), if self.square { 0. } else { rules::CARD });
        for (n, (i, words, px)) in rows.iter().enumerate() {
            let r = rect(LEFT, y + n as f32 * EACH, RIGHT, y + (n + 1) as f32 * EACH);
            if n > 0 {
                self.canvas.fill(rect(r.l + 12., r.t - 0.5, r.r - 12., r.t + 0.5), alpha(look.text, 0.10), 0.);
            }
            self.canvas.text(words, rect(r.l + 12., r.t, r.l + 170., r.b), Font::Body, look.text);
            let track = rect(r.l + 180., (r.t + r.b) / 2. - 3., r.r - 70., (r.t + r.b) / 2. + 3.);
            // Small gaps are the ones people use: they have most of the way.
            let part = (*px as f32 / crate::settings::PAD_MOST as f32).sqrt();
            let hit = Hit::Tile(Tap::Pad(*i));
            self.canvas.slider(track, part, &look, false, self.hot == Some(hit), self.tiles.pad == Some(*i));
            self.canvas.text_in(&crate::words::measured(px, "px"), rect(r.r - 64., r.t, r.r - 12., r.b), Font::Small, look.dim, Align::Right, false);
            self.tiles.tracks[*i] = track;
            self.walk.knobs.push((hit, track, part));
            self.walk.about.push((hit, Kind::Slider, words.to_string(), px.to_string(), false));
            self.zones.push((rect(track.l - 10., r.t, track.r + 10., r.b), hit));
        }
        card.b + 8.
    }

    /// The knob goes with the mouse and the windows on the desktop go with it; they are saved when it is let go.
    pub(super) fn pull_pad(&mut self, x: f32) {
        let Some(i) = self.tiles.pad else { return };
        let track = self.tiles.tracks[i];
        let part = ((x - track.l) / track.w().max(1.)).clamp(0., 1.);
        let px = (part * part * crate::settings::PAD_MOST as f32).round() as u32;
        let screen = self.tiles.screen.and_then(|s| tile::screens().get(s).map(|s| s.1));
        let pads = self.settings.pads(screen);
        let before = *pads;
        match i {
            0 => pads[0] = px,
            1 => pads[1..].fill(px),
            _ => pads[i - 1] = px,
        }
        if before != *pads {
            tile::try_pads(&self.settings.tile_pads);
            self.redraw();
        }
    }

    /// A title and a row of words of which one holds.
    fn way(&mut self, which: usize, title: &str, words: &[&str], now: usize, y: f32) -> f32 {
        if !title.is_empty() {
            self.label(title, y + 4.);
        }
        let mut x = LEFT;
        for (i, w) in words.iter().enumerate() {
            x = self.chip(x, y + 28., w, Hit::Tile(Tap::Way(which, i)), now == i, false);
        }
        y + 68.
    }

    /// The board a layout is drawn on: a picture of the screen with its lines, pulled with the mouse. A place under the
    /// mouse shows two signs that cut it, a line shows one that takes it away.
    fn drawing(&mut self, y: f32, shape: f32) -> f32 {
        let look = self.look;
        let Some(own) = self.tiles.drawing.clone() else { return y };
        let wide = (RIGHT - LEFT).min(300. * shape);
        let tall = wide / shape;
        let l = LEFT + (RIGHT - LEFT - wide) / 2.;
        let board = rect(l, y, l + wide, y + tall);
        self.tiles.board = board;
        // The board shows the screen as it is, so it is drawn from left to right in every language.
        let under = board;
        let board = self.canvas.flip(board);
        let turned = self.canvas.mirror(false, crate::edit::WIDE);
        self.canvas.fill(board, alpha(look.text, 0.06), if self.square { 0. } else { rules::CARD });
        let area = [board.l + 4., board.t + 4., board.r - 4., board.b - 4.];
        let (mut places, mut lines) = (Vec::new(), Vec::new());
        layout::lay(&own.tree, area, 4., &|_, at| at, &[], &mut places);
        layout::lines(&own.tree, area, &mut lines);
        let round = if self.square { 0. } else { rules::ROW };
        let mut over: Vec<(Rect, Hit)> = Vec::new();
        for (id, down, at, r) in &lines {
            let spot = if *down { rect(r[0], at - 7., r[2], at + 7.) } else { rect(at - 7., r[1], at + 7., r[3]) };
            let held = self.tiles.line == Some(*id);
            let hot = held || matches!(self.hot, Some(Hit::Tile(Tap::Line(i) | Tap::Bare(i))) if i == *id);
            let (mx, my) = ((spot.l + spot.r) / 2., (spot.t + spot.b) / 2.);
            if hot && !held {
                over.push((rect(mx - 11., my - 11., mx + 11., my + 11.), Hit::Tile(Tap::Bare(*id))));
            }
            over.push((spot, Hit::Tile(Tap::Line(*id))));
        }
        for (i, p) in &places {
            let r = rect(p[0], p[1], p[2], p[3]);
            let (mx, my) = ((r.l + r.r) / 2., (r.t + r.b) / 2.);
            let hot = matches!(self.hot, Some(Hit::Tile(Tap::Across(k) | Tap::Down(k))) if k == *i);
            self.canvas.fill(r, if *i == 0 { alpha(look.accent, 0.55) } else { alpha(look.text, if hot { 0.20 } else { 0.14 }) }, round);
            self.canvas.text_in(&if *i == 0 { crate::words::said("Main").to_string() } else { (i + 1).to_string() }, rect(r.l, r.t + 4., r.r, r.t + 24.), Font::Small, if *i == 0 { look.text } else { look.dim }, Align::Center, false);
            if r.w() > 74. && r.h() > 56. && places.len() < 12 {
                for (side, t) in [(-1., Tap::Across(*i)), (1., Tap::Down(*i))] {
                    let s = rect(mx + side * 17. - 14., my - 8., mx + side * 17. + 14., my + 20.);
                    let lit = self.hot == Some(Hit::Tile(t));
                    self.canvas.fill(s, alpha(look.text, if lit { 0.24 } else { 0.10 }), if self.square { 0. } else { 8. });
                    // A small window with the line that would come.
                    let w = s.inset(7., 8.);
                    self.canvas.stroke(w, if lit { look.text } else { look.dim }, 1.5, 1.2);
                    let (cx, cy) = ((w.l + w.r) / 2., (w.t + w.b) / 2.);
                    self.canvas.fill(if side < 0. { rect(cx - 0.6, w.t, cx + 0.6, w.b) } else { rect(w.l, cy - 0.6, w.r, cy + 0.6) }, if lit { look.text } else { look.dim }, 0.);
                    over.push((s, Hit::Tile(t)));
                }
            }
        }
        for (id, down, at, r) in &lines {
            let hot = self.tiles.line == Some(*id) || matches!(self.hot, Some(Hit::Tile(Tap::Line(i) | Tap::Bare(i))) if i == *id);
            if hot {
                let line = if *down { rect(r[0] + 6., at - 1.5, r[2] - 6., at + 1.5) } else { rect(at - 1.5, r[1] + 6., at + 1.5, r[3] - 6.) };
                self.canvas.fill(line, look.accent, 1.5);
                if self.tiles.line.is_none() {
                    let c = dot((line.l + line.r) / 2., (line.t + line.b) / 2.);
                    self.canvas.circle(c, 11., look.accent);
                    self.canvas.icon(0xE711, rect(c.x - 11., c.y - 11., c.x + 11., c.y + 11.), 9., look.on_accent);
                }
            }
        }
        self.canvas.mirror(turned, crate::edit::WIDE);
        let over: Vec<(Rect, Hit)> = over.into_iter().map(|(r, hit)| (self.canvas.flip(r), hit)).collect();
        self.zones.extend(over);
        let board = under;
        self.tap(board, Tap::Draw);
        // ---- its name, and keeping it
        let t = board.b + 10.;
        let field = rect(LEFT, t, LEFT + 230., t + 32.);
        let focus = self.focus == 3;
        self.canvas.fill(field, alpha(look.text, if focus { 0.12 } else { 0.07 }), round);
        if focus {
            self.canvas.stroke(field, look.accent_edge, round, 1.5);
        }
        let typed = self.other[2].clone();
        let within = rect(field.l + 10., field.t, field.r - 8., field.b);
        if focus {
            self.other_line[2].draw(&self.canvas, &typed, "Layout name", within, Font::Body, &look);
        } else {
            self.canvas.text(if typed.is_empty() { "Layout name" } else { &typed }, within, Font::Body, if typed.is_empty() { look.faint } else { look.text });
        }
        self.zones.push((field, Hit::Other(2)));
        let x = self.chip(field.r + 12., t + 2., "Save layout", Hit::Tile(Tap::Keep), true, false);
        self.chip(x, t + 2., "Cancel", Hit::Tile(Tap::Leave), false, false);
        t + 48.
    }

    /// The line in the hand follows the mouse.
    pub(super) fn draw_line(&mut self, p: Dot) {
        let (Some(line), board) = (self.tiles.line, self.tiles.board) else { return };
        let Some(own) = &mut self.tiles.drawing else { return };
        let mut lines = Vec::new();
        layout::lines(&own.tree, [board.l + 4., board.t + 4., board.r - 4., board.b - 4.], &mut lines);
        if let Some((_, down, _, r)) = lines.iter().find(|l| l.0 == line) {
            let i = *down as usize;
            let mut part = ((if *down { p.y } else if self.canvas.mirrored() { board.l + board.r - p.x } else { p.x }) - r[i]) / (r[i + 2] - r[i]).max(1.);
            // It holds on to the halves, thirds and quarters a little.
            for stop in [0.25, 1. / 3., 0.5, 2. / 3., 0.75] {
                if (part - stop).abs() < 0.012 {
                    part = stop;
                }
            }
            layout::shift(&mut own.tree, line, part);
            self.redraw();
        }
    }

    pub(super) fn tile_press(&mut self, t: Tap) {
        let screens = tile::screens();
        let screen = self.tiles.screen.and_then(|s| screens.get(s)).map(|s| s.1);
        let own = tile::own_layouts();
        self.tiles.waits = None;
        match t {
            Tap::Every => self.tiles.screen = None,
            Tap::Screen(i) => self.tiles.screen = if self.tiles.screen == Some(i) { None } else { Some(i) },
            Tap::Off => self.settings.lay_on(screen, None),
            Tap::Layout(n) => self.settings.lay_on(screen, Some(n)),
            Tap::New => {
                // It begins with a wide middle, or with a big one at the left on a screen that is not so wide.
                let wide = screens.first().is_some_and(|s| (s.2[2] - s.2[0]) / (s.2[3] - s.2[1]).max(1.) > 2.2);
                let tree = layout::read(if wide { "|25(1 |66.7(0 2))" } else { "|60(0 -50(1 2))" }).unwrap_or(Node::Leaf(0));
                self.other[2] = crate::words::with("Layout {}", &[&(own.len() + 1).to_string()]);
                self.other_line[2].end();
                self.tiles.drawing = Some(Own { id: own.iter().map(|o| o.id).max().unwrap_or(0) + 1, name: String::new(), tree });
            }
            Tap::Change(n) => {
                // One of ours is not changed itself: a copy with as many places as there are windows is drawn further.
                let next = own.iter().map(|o| o.id).max().unwrap_or(0) + 1;
                let count = crate::tasks::windows().len().clamp(2, 6);
                let copy = (n < OWN).then(|| Own { id: next, name: crate::words::said(LAYOUTS[n]).into_owned(), tree: layout::build(n, count, &own) });
                if let Some(o) = copy.or(own.into_iter().find(|o| OWN + o.id == n)) {
                    self.other[2] = o.name.clone();
                    self.other_line[2].end();
                    self.tiles.drawing = Some(o);
                }
            }
            Tap::Away(n) => {
                tile::keep_layouts(&own.into_iter().filter(|o| OWN + o.id != n).collect::<Vec<_>>());
                // Where it was in use the usual one comes.
                if self.settings.layout == n {
                    self.settings.layout = layout::GOLDEN;
                }
                for s in &mut self.settings.tile_screens {
                    if s.1 == Some(n) {
                        s.1 = Some(layout::GOLDEN);
                    }
                }
            }
            Tap::Across(i) | Tap::Down(i) => {
                if let Some(o) = &mut self.tiles.drawing {
                    let next = layout::leaves(&o.tree);
                    layout::cut(&mut o.tree, i, matches!(t, Tap::Down(_)), next);
                    // Written and read again every line has a number of its own.
                    o.tree = layout::read(&layout::write(&o.tree)).unwrap_or(o.tree.clone());
                }
                return self.redraw();
            }
            Tap::Bare(line) => {
                if let Some(o) = &mut self.tiles.drawing {
                    layout::join(&mut o.tree, line);
                }
                return self.redraw();
            }
            Tap::Line(_) | Tap::Draw => return,
            Tap::Leave => {
                self.tiles.drawing = None;
                return self.redraw();
            }
            Tap::Keep if self.tiles.picks => return self.tile_press(Tap::App(0)),
            Tap::Keep => {
                if let Some(mut o) = self.tiles.drawing.take() {
                    let name = self.other[2].trim().to_string();
                    o.name = if name.is_empty() { crate::words::with("Layout {}", &[&o.id.to_string()]) } else { name };
                    let id = OWN + o.id;
                    let mut all: Vec<Own> = own.into_iter().filter(|x| x.id != o.id).collect();
                    all.push(o);
                    all.sort_by_key(|o| o.id);
                    tile::keep_layouts(&all);
                    self.settings.lay_on(screen, Some(id));
                }
            }
            Tap::Pad(_) => return,
            Tap::Way(n, i) => match n {
                0 => self.settings.tile_drag = i,
                1 => self.settings.tile_speed = i,
                2 => self.settings.tile_join_at = i,
                4 => self.settings.tile_line = i,
                _ => self.settings.tile_fill = i == 0,
            },
            Tap::More => {
                (self.tiles.more, self.led) = (!self.tiles.more, None);
                return self.redraw();
            }
            Tap::Even => return tile::even(),
            Tap::Reset => {
                self.settings.tile_reset();
                self.tiles.screen = None;
                tile::even();
            }
            Tap::Big(i) => self.settings.tile_big = if i == 0 { String::new() } else { self.tiles.apps.get(i - 1).map(|a| a.0.clone()).unwrap_or_default() },
            Tap::Float(i) => {
                if let Some((file, _)) = self.tiles.apps.get(i) {
                    let f = &mut self.settings.tile_float;
                    if f.contains(file) { f.retain(|x| x != file) } else { f.push(file.clone()) }
                }
            }
            Tap::Key(i) => {
                self.tiles.waits = Some(i);
                // While a key is waited for the ones in use now do nothing, so that they can be pressed here.
                tile::hush(true);
                return self.redraw();
            }
            Tap::Usual => self.settings.tile_keys = tile::KEYS.iter().map(|k| (k.1, k.2)).collect(),
            Tap::Corner(i) => {
                self.tiles.corner = if self.tiles.corner == Some(i) { None } else { Some(i) };
                (self.tiles.picks, self.focus) = (false, 0);
                return self.redraw();
            }
            Tap::Beside(i) => {
                (self.tiles.beside, self.tiles.corner, self.tiles.picks) = (i, None, false);
                return self.redraw();
            }
            Tap::Does(crate::corners::APP) => {
                (self.tiles.picks, self.tiles.from, self.focus) = (true, 0, 3);
                self.other[2].clear();
                self.other_line[2].end();
                let window = Win::of(self.hwnd);
                std::thread::spawn(move || {
                    unsafe { _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED) };
                    let all = crate::find::programs();
                    *PROGRAMS.lock().unwrap() = all.into_iter().map(|p| (p.id, p.name)).collect();
                    window.tell(WM_TIMER, 6);
                });
                return self.redraw();
            }
            Tap::Does(n) => self.corner_does(n),
            Tap::App(i) => {
                let app = self.picked().get(i).cloned();
                if let Some((id, name)) = app {
                    let id = if id.contains(":\\") && !id.starts_with("shell:") { id } else { format!("shell:AppsFolder\\{id}") };
                    let n = self.settings.corner_app(&id, &name);
                    self.corner_does(n);
                }
            }
            Tap::Hold(n) => self.settings.corner_key = n as u32,
            Tap::Theirs => {
                if let Some((name, file)) = &self.tiles.other {
                    _ = crate::base::open(file, if *name == "FancyZones" { "--open-settings=FancyZones" } else { "" });
                    self.tiles.other_at = 0;
                }
                return;
            }
            Tap::Yield => self.settings.tiling = false,
        }
        tile::hush(false);
        self.apply();
    }

    /// A key was pressed while one is waited for. True: it was taken.
    pub(super) fn tile_key(&mut self, key: u32) -> bool {
        use windows::Win32::UI::Input::KeyboardAndMouse::*;
        let Some(i) = self.tiles.waits else { return false };
        let k = VIRTUAL_KEY(key as u16);
        if matches!(k, VK_CONTROL | VK_MENU | VK_SHIFT | VK_LWIN | VK_RWIN | VK_LCONTROL | VK_RCONTROL | VK_LMENU | VK_RMENU | VK_LSHIFT | VK_RSHIFT) {
            return true;
        }
        let down = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) } < 0;
        let with = (down(VK_MENU) as u32) | (down(VK_CONTROL) as u32) << 1 | (down(VK_SHIFT) as u32) << 2 | ((down(VK_LWIN) || down(VK_RWIN)) as u32) << 3;
        self.tiles.waits = None;
        if k == VK_BACK || k == VK_DELETE {
            // Without a key.
            self.settings.tile_keys[i] = (0, 0);
        } else if k != VK_ESCAPE && with & 11 != 0 {
            // A key that was another one's goes from there to here.
            for other in &mut self.settings.tile_keys {
                if *other == (with, key) {
                    *other = (0, 0);
                }
            }
            self.settings.tile_keys[i] = (with, key);
        }
        tile::hush(false);
        self.apply();
        true
    }

    /// The corner whose list is open does this from now on.
    fn corner_does(&mut self, does: usize) {
        (self.tiles.picks, self.focus) = (false, 0);
        let screens = tile::screens();
        if let (Some(c), Some(s)) = (self.tiles.corner.take(), screens.get(self.tiles.beside)) {
            self.settings.corner_set(s.1, screens.len() == 1, c, does);
        }
    }

    /// What this corner of the shown screen does now, as a line of its list.
    pub(super) fn corner_now(&self, corner: usize) -> usize {
        tile::screens().get(self.tiles.beside).map_or(0, |s| self.settings.corners_of(s.1)[corner.min(3)]).min(crate::corners::APP)
    }

    /// The programs whose name holds what is typed; those that begin with it come first.
    pub(super) fn picked(&self) -> Vec<(String, String)> {
        let want = self.other[2].trim().to_lowercase();
        let mut all: Vec<_> = PROGRAMS.lock().unwrap().iter().filter(|p| p.1.to_lowercase().contains(&want)).cloned().collect();
        all.sort_by_key(|p| !p.1.to_lowercase().starts_with(&want));
        all
    }

    /// The wheel over the open list of programs. True: it was for the list.
    pub(super) fn corner_wheel(&mut self, up: bool) -> bool {
        if self.page != CORNERS || !self.tiles.picks {
            return false;
        }
        let most = self.picked().len().saturating_sub(SEEN);
        self.tiles.from = if up { self.tiles.from.saturating_sub(3) } else { (self.tiles.from + 3).min(most) };
        self.redraw();
        true
    }

    pub(super) fn corners_page(&mut self) {
        let look = self.look;
        let round = if self.square { 0. } else { rules::CARD };
        let small = if self.square { 0. } else { rules::ROW };
        let mut y = self.switches(&[(30, 0)], HEAD);
        let screens = tile::screens();
        self.tiles.beside = self.tiles.beside.min(screens.len().saturating_sub(1));
        let Some(&(_, key, place)) = screens.get(self.tiles.beside) else { return };
        // ---- which screen
        if screens.len() > 1 {
            self.label("Screens", y + 4.);
            let room = rect(LEFT, y + 28., RIGHT, y + 28. + 84.);
            self.canvas.fill(room, alpha(look.text, 0.06), round);
            for (i, r) in stand(&screens, room.inset(20., 12.)).into_iter().enumerate() {
                // The picture of the screens is never mirrored: they stand as they stand on the table.
                let r = self.canvas.flip(r);
                let (hot, chosen) = (self.hot == Some(Hit::Tile(Tap::Beside(i))), self.tiles.beside == i);
                self.canvas.fill(r, alpha(look.text, if hot { 0.16 } else { 0.10 }), small.min(6.));
                self.canvas.text_in(&(i + 1).to_string(), r, Font::Strong, if chosen { look.text } else { look.dim }, Align::Center, false);
                if chosen {
                    self.canvas.stroke(r.inset(-2., -2.), look.accent_edge, small.min(6.) + 2., 2.);
                }
                self.tap(r, Tap::Beside(i));
            }
            y = room.b + 8.;
        }
        if self.led == Some("Hot corners") || screens.len() == 1 {
            self.label("Hot corners", y + 4.);
        } else {
            self.label(&crate::words::with("Hot corners on screen {}", &[&(self.tiles.beside + 1).to_string()]), y + 4.);
        }
        let room = rect(LEFT, y + 28., RIGHT, y + 28. + 232.);
        self.canvas.fill(room, alpha(look.text, 0.06), round);
        // The screen in the middle, and at each of its corners what that corner does.
        let (mx, my) = ((room.l + room.r) / 2., (room.t + room.b) / 2. - 6.);
        let shape = (place[2] - place[0]) / (place[3] - place[1]).max(1.);
        let (w, h) = if shape > 248. / 140. { (248., 248. / shape) } else { (140. * shape, 140.) };
        let screen = rect(mx - w / 2., my - h / 2., mx + w / 2., my + h / 2.);
        self.canvas.fill(screen, alpha(look.text, 0.10), small);
        self.canvas.stroke(screen, look.dim, small, 1.4);
        self.canvas.fill(rect(mx - 22., screen.b, mx + 22., screen.b + 16.), alpha(look.text, 0.10), 0.);
        self.canvas.fill(rect(mx - 46., screen.b + 14., mx + 46., screen.b + 18.), alpha(look.text, 0.20), 2.);
        let now = self.settings.corners_of(key);
        let mut fields = Vec::new();
        for i in 0..4 {
            // The corners of a screen are where they are, whatever the language: never mirrored.
            let left = (i % 2 == 0) != crate::words::arabic();
            let top = i < 2;
            let does = now[i];
            let (cx, cy) = (if left { screen.l } else { screen.r }, if top { screen.t } else { screen.b });
            let field = if left { rect(room.l + 16., cy - 17., mx - 150., cy + 17.) } else { rect(mx + 150., cy - 17., room.r - 16., cy + 17.) };
            let open = self.tiles.corner == Some(i);
            let hot = open || self.hot == Some(Hit::Tile(Tap::Corner(i)));
            let ends = if left { (field.r, cx) } else { (cx, field.l) };
            self.canvas.fill(rect(ends.0, cy - 0.75, ends.1, cy + 0.75), if does > 0 { look.accent } else { look.line }, 0.);
            self.canvas.circle(dot(cx, cy), if hot { 7. } else { 5.5 }, if does > 0 { look.accent } else { look.dim });
            self.canvas.fill(field, alpha(look.text, if hot { 0.16 } else { 0.10 }), small);
            self.canvas.text(&crate::corners::name_of(does, &self.settings), rect(field.l + 10., field.t, field.r - 24., field.b), Font::Small, if does > 0 { look.text } else { look.dim });
            self.canvas.icon(0xE70D, rect(field.r - 26., field.t, field.r - 4., field.b), 9., look.dim);
            fields.push(field);
        }
        let y = room.b + 12.;
        self.label("Modifier key", y);
        let mut x = LEFT;
        for (i, words) in crate::corners::HOLDS.iter().enumerate() {
            x = self.chip(x, y + 24., words, Hit::Tile(Tap::Hold(i)), self.settings.corner_key == i as u32, false);
        }
        self.canvas.text("Corners act once until the pointer leaves, and never in full screen or while dragging.", rect(LEFT + 2., y + 60., RIGHT, y + 82.), Font::Small, look.dim);
        // The open list lies over everything else: it is drawn last, and looked up first.
        if let Some(c) = self.tiles.corner {
            const EACH: f32 = 30.;
            let f = fields[c];
            let tall = if self.tiles.picks { 48. + SEEN as f32 * EACH + 4. } else { crate::corners::DOES.iter().map(|g| g.len()).sum::<usize>() as f32 * EACH + (crate::corners::DOES.len() - 1) as f32 * 9. + 8. };
            let t = (f.b + 4.).min(TALL - 18. - tall);
            let list = rect(f.l, t, f.r.max(f.l + 230.), t + tall);
            let list = if list.r > RIGHT { rect(list.l - (list.r - RIGHT), list.t, RIGHT, list.b) } else { list };
            self.canvas.fill(list, crate::look::ground(&look), if self.square { 0. } else { rules::CARD });
            self.canvas.stroke(list, look.line, if self.square { 0. } else { rules::CARD }, 1.);
            let mut over = Vec::new();
            let row = |s: &Self, r: Rect, words: &str, t: Tap, on: bool| {
                if s.hot == Some(Hit::Tile(t)) {
                    s.canvas.fill(r, look.hover, small);
                }
                s.canvas.text(words, rect(r.l + 10., r.t, r.r - 26., r.b), Font::Small, look.text);
                if on {
                    s.canvas.icon(0xE73E, rect(r.r - 26., r.t, r.r - 4., r.b), 10., look.accent_text);
                }
                (r, Hit::Tile(t))
            };
            if self.tiles.picks {
                let field = rect(list.l + 8., list.t + 8., list.r - 8., list.t + 40.);
                self.canvas.fill(field, alpha(look.text, 0.10), small);
                let typed = self.other[2].clone();
                self.other_line[2].draw(&self.canvas, &typed, "Search apps", rect(field.l + 10., field.t, field.r - 8., field.b), Font::Small, &look);
                over.push((field, Hit::Other(2)));
                let all = self.picked();
                let from = self.tiles.from.min(all.len().saturating_sub(SEEN));
                let mine = now[c].checked_sub(crate::corners::APP).and_then(|n| self.settings.corner_apps.get(n)).map(|a| a.1.clone());
                for (n, (_, name)) in all.iter().enumerate().skip(from).take(SEEN) {
                    let t = list.t + 48. + (n - from) as f32 * EACH;
                    over.push(row(self, rect(list.l + 4., t, list.r - 4., t + EACH), name, Tap::App(n), mine.as_ref() == Some(name)));
                }
                if all.is_empty() {
                    let words = if PROGRAMS.lock().unwrap().is_empty() { "Loading…" } else { "No results" };
                    self.canvas.text(words, rect(list.l + 14., list.t + 48., list.r - 14., list.t + 48. + EACH), Font::Small, look.dim);
                }
                if all.len() > SEEN {
                    let (high, part) = (SEEN as f32 * EACH, SEEN as f32 / all.len() as f32);
                    let t = list.t + 48. + high * from as f32 / all.len() as f32;
                    self.canvas.fill(rect(list.r - 4., t, list.r - 1., t + (high * part).max(16.)), alpha(look.text, 0.22), 1.5);
                }
            } else {
                let mut t = list.t + 4.;
                for (g, group) in crate::corners::DOES.iter().enumerate() {
                    if g > 0 {
                        self.canvas.fill(rect(list.l + 12., t + 4., list.r - 12., t + 5.), look.line, 0.);
                        t += 9.;
                    }
                    for (n, words) in group.iter() {
                        let on = now[c] == *n || *n == crate::corners::APP && now[c] >= *n;
                        over.push(row(self, rect(list.l + 4., t, list.r - 4., t + EACH), words, Tap::Does(*n), on));
                        t += EACH;
                    }
                }
            }
            for (r, hit) in &over {
                if let Hit::Tile(t @ (Tap::Does(_) | Tap::App(_))) = hit {
                    let on = matches!(t, Tap::Does(n) if *n == now[c].min(crate::corners::APP));
                    self.walk.about.push((*hit, crate::speak::Kind::MenuLine, self.canvas.words_on(*r), String::new(), on));
                }
            }
            over.push((list, Hit::Tile(Tap::Draw)));
            self.zones.extend(over);
        }
        for (i, f) in fields.into_iter().enumerate() {
            self.tap(f, Tap::Corner(i));
            let place = ["Top left", "Top right", "Bottom left", "Bottom right"][i.min(3)];
            self.walk.about.push((Hit::Tile(Tap::Corner(i)), crate::speak::Kind::Button, format!("{}{}{}", crate::words::said(place), crate::words::comma(), self.canvas.words_on(f)), String::new(), self.tiles.corner == Some(i)));
        }
    }
}
