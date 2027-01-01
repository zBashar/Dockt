//! The dock behaving the way a person chose (`ways`): which apps it shows, what each click does, when it hides and comes
//! out, how it answers an app that starts or calls, and separators of one's own.
use super::*;
use crate::acts::{self, Act};
use crate::{items, ways};
use std::sync::atomic::{AtomicBool, Ordering};

/// Between the name of a program and the number of its window, when every window has an icon of its own.
const PART: char = '\u{1}';
pub const CLICK: usize = 11;
pub const KNOCK: usize = 12;
/// How long the dock stays out for an app that calls.
const CALLED: u64 = 4000;
pub const KEY: i32 = 71;
/// The keys that show and hide the dock belong to another program.
pub static TAKEN: AtomicBool = AtomicBool::new(false);

pub fn plain(key: &str) -> &str {
    key.split(PART).next().unwrap_or(key)
}

/// The apps the dock shows, out of all there are.
pub fn shown(all: &[Task], show: i32, apart: bool, down: impl Fn(isize) -> bool, hidden: impl Fn(&str) -> bool) -> Vec<Task> {
    let mut out = Vec::new();
    for t in all {
        // A command is no app: it stays, whatever is asked of the apps.
        let command = t.path.starts_with("cmd:");
        if hidden(&t.path) && !command {
            continue;
        }
        let mut t = t.clone();
        if !command {
            match show {
                1 if t.windows.is_empty() => continue,
                2 if t.pin.is_empty() => continue,
                3 => {
                    t.windows.retain(|w| down(*w));
                    if t.windows.is_empty() {
                        continue;
                    }
                }
                _ => {}
            }
        }
        if !apart || t.windows.len() < 2 {
            out.push(t);
            continue;
        }
        for (n, w) in t.windows.iter().enumerate() {
            let key = if n == 0 { t.key.clone() } else { format!("{}{PART}{w}", t.key) };
            out.push(Task { key, windows: vec![*w], ..t.clone() });
        }
    }
    out
}

/// The apps of a further dock: with their windows where they are open, else just as signs.
pub fn own_apps(known: &[Task], own: &[(String, String)]) -> Vec<Task> {
    own.iter()
        .map(|(path, name)| {
            let mut t = known.iter().find(|t| t.path.eq_ignore_ascii_case(path) || t.pin.eq_ignore_ascii_case(path)).cloned().unwrap_or_else(|| Task { key: path.to_lowercase(), name: name.clone(), path: path.clone(), pin: String::new(), windows: Vec::new() });
            t.pin = path.clone();
            t
        })
        .collect()
}

impl Dock {
    /// The settings; a further dock has its own place, size and habits in them.
    pub(super) fn take_settings(&mut self) {
        self.settings = Settings::load();
        if self.n > 0 {
            self.own = docks::of(self.n);
            let (s, o) = (&mut self.settings, &self.own);
            (s.dock, s.dock_side, s.dock_on, s.dock_pin, s.dock_hide) = (o.on, o.side, o.screen, o.pin, o.hide);
        }
    }

    pub(super) fn bare(&self) -> bool {
        self.n > 0 && self.own.bare
    }

    /// How far a further dock hangs off its edge, in pixels: never so far that its names would leave the screen.
    pub(super) fn away(&self) -> f32 {
        if self.n == 0 || self.own.away <= 0. {
            return 0.;
        }
        let on = haul::screen_of(self.screen()).0;
        let far = (if self.side().upright() { on.right - on.left } else { on.bottom - on.top }) as f32;
        (self.own.away * far).min(far - self.tall() * self.canvas.scale()).max(0.)
    }

    /// Takes the programs as the bar knows them, and shows of them what is to be shown. True: something changed.
    pub(super) fn sort_out(&mut self) -> bool {
        let down = |w: isize| unsafe { IsIconic(HWND(w as _)).as_bool() };
        let now = if self.n > 0 {
            shown(&own_apps(&self.known, &docks::of(self.n).apps), 0, ways::on(ways::APART), down, |_| false)
        } else {
            shown(&self.known, ways::get(ways::SHOW), ways::on(ways::APART), down, |p| items::of(p).is_some_and(|o| o.hide))
        };
        let same = self.tasks.len() == now.len() && self.tasks.iter().zip(&now).all(|(a, b)| a.key == b.key && a.windows == b.windows);
        if !same {
            self.tasks = now;
        }
        !same
    }

    /// Where a row this long begins: in the middle of the edge, at one of its ends, and moved from there.
    pub(super) fn begin(&self, total: f32) -> f32 {
        self.begin_in(self.long(), total)
    }

    pub(super) fn begin_in(&self, long: f32, total: f32) -> f32 {
        let room = self.ends() + SPARE;
        let most = (long - total - room).max(room);
        if self.n > 0 {
            let at = self.own.along.map_or((long - total) / 2., |a| a * long - total / 2.);
            return if total + 2. * room >= long { (long - total) / 2. } else { at.between(room, most) };
        }
        let at = match ways::get(ways::ALIGN) {
            0 => room,
            2 => most,
            _ => (long - total) / 2.,
        };
        if total + 2. * room >= long { (long - total) / 2. } else { (at + ways::get(ways::SHIFT) as f32).between(room, most) }
    }

    /// Above the windows, among them, or under them.
    pub(super) fn level(&self) -> HWND {
        match ways::get(ways::LEVEL) {
            _ if self.below => HWND_BOTTOM,
            _ if self.hand == Some(true) => HWND_TOPMOST,
            0 => HWND_TOPMOST,
            1 => HWND_NOTOPMOST,
            _ => HWND_BOTTOM,
        }
    }

    /// Whether it goes away by itself now.
    pub(super) fn hides(&self) -> bool {
        self.hand != Some(true) && self.settings.dock_hide && (!ways::on(ways::HIDE_BIG) || self.big)
    }

    /// Whether a window fills the screen the dock stands on: asked now and then, and whenever another comes to the front.
    pub(super) fn look_for_big(&mut self) {
        if !self.settings.dock_hide || !ways::on(ways::HIDE_BIG) {
            self.big = false;
            return;
        }
        let screen = self.screen();
        let big = self.known.iter().flat_map(|t| &t.windows).any(|&w| unsafe {
            let w = HWND(w as _);
            IsZoomed(w).as_bool() && !IsIconic(w).as_bool() && IsWindowVisible(w).as_bool() && MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST).0 as isize == screen
        });
        if big != self.big {
            self.big = big;
            self.left = ticks();
            self.out = !self.hides() || self.mouse.is_some();
            self.animate();
        }
    }

    /// How see-through and how far sunk it is on its way in or out: it slides, it fades, or both.
    pub(super) fn way_out(&self) -> (f32, f32) {
        let gone = 1. - self.shown;
        match ways::get(ways::HIDE_HOW) {
            0 => (gone, 1.),
            1 => (0., self.shown),
            _ => (gone, self.shown),
        }
    }

    /// The mouse has reached the edge while the dock is away: it comes, at once or after the wait that was chosen.
    pub(super) fn knock(&mut self) {
        if self.out || self.hand == Some(false) || self.shy {
            return;
        }
        match ways::get(ways::SHOW_WAIT) {
            0 => self.out = true,
            wait => unsafe { _ = SetTimer(Some(self.hwnd), KNOCK, wait as u32, None) },
        }
    }

    /// The shortcut: away with it, or back.
    pub(super) fn toggle(&mut self) {
        if !self.settings.dock {
            return;
        }
        let there = self.out && self.shown > 0.5 && ways::get(ways::LEVEL) == 0 || self.hand == Some(true);
        self.hand = match (there, self.settings.dock_hide || ways::get(ways::LEVEL) != 0) {
            // Put away by hand it stays away, unless it goes by itself anyway.
            (true, false) => Some(false),
            (true, true) => None,
            (false, true) => Some(true),
            (false, false) => None,
        };
        (self.out, self.left) = (self.hand != Some(false) && !self.hides(), 0);
        self.keep_room();
        unsafe { _ = SetWindowPos(self.hwnd, Some(self.level()), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
        self.animate();
    }

    /// The shortcut that was chosen, asked of Windows. Another program may have it already; then nothing happens.
    pub(super) fn shortcut(&mut self) {
        let which = if self.settings.dock && self.n == 0 { ways::get(ways::KEY) } else { 0 };
        if which == self.key {
            return;
        }
        self.key = which;
        unsafe {
            _ = UnregisterHotKey(Some(self.hwnd), KEY);
            TAKEN.store(false, Ordering::Relaxed);
            let (with, key) = match which {
                1 => (MOD_CONTROL | MOD_ALT, 0x44),
                2 => (MOD_CONTROL | MOD_ALT, 0x20),
                3 => (MOD_WIN | MOD_ALT, 0x44),
                4 => (MOD_WIN | MOD_CONTROL | MOD_ALT, 0x44),
                _ => return,
            };
            // Another program may have them already: then the settings say so, beside the choice.
            TAKEN.store(!crate::tile::claim(Some(self.hwnd), KEY, with, MOD_NOREPEAT, key), Ordering::Relaxed);
            crate::edit::told();
        }
    }

    // ------------------------------------------------------------ clicks

    /// The left button was let go on a sign. It waits for a second click only when a double click has something to do.
    pub(super) fn clicked(&mut self, n: usize) {
        let app = matches!(self.items.get(n).map(|i| i.what), Some(What::Task(_)));
        if !app {
            return self.press(n, false);
        }
        let held = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) < 0 };
        // As on Windows' own taskbar.
        if held(VK_SHIFT) {
            return self.act(n, if held(VK_CONTROL) { Act::Admin } else { Act::New });
        }
        if ways::click(3) == Act::Nothing {
            return self.act(n, ways::click(0));
        }
        let token = self.token(&self.items[n]);
        unsafe {
            if self.waits.take().is_some_and(|w| w == token) {
                _ = KillTimer(Some(self.hwnd), CLICK);
                return self.act(n, ways::click(3));
            }
            self.waits = Some(token);
            SetTimer(Some(self.hwnd), CLICK, GetDoubleClickTime(), None);
        }
    }

    /// No second click came.
    pub(super) fn single(&mut self) {
        if let Some(token) = self.waits.take()
            && let Some(n) = self.items.iter().position(|i| self.token(i) == token)
        {
            self.act(n, ways::click(0));
        }
    }

    pub(super) fn act(&mut self, n: usize, act: Act) {
        let Some(What::Task(t)) = self.items.get(n).map(|i| i.what) else { return };
        let Some(task) = self.tasks.get(t).cloned() else { return };
        if let Some(command) = items::command(&task.path) {
            match act {
                Act::Menu => self.menu(Some(n)),
                Act::Switch | Act::New | Act::Admin | Act::Forward => {
                    // Not while the dock is in use: what the command opens may ask the dock something.
                    self.items[n].pressed = ticks();
                    unsafe { _ = PostMessageW(Some(self.hwnd), WM_COMMANDED, WPARAM(items::COMMANDS.iter().position(|c| c.id == command.id).unwrap_or(0)), LPARAM(0)) };
                }
                _ => {}
            }
            return self.animate();
        }
        match acts::now(act, task.windows.len()) {
            Act::Nothing => {}
            Act::Switch => {
                if tasks::press(&task, self.icon_at(n)) {
                    self.pictures_of(n, t);
                }
            }
            Act::New => {
                self.starts(n);
                tasks::launch(&task);
            }
            Act::Admin => {
                self.starts(n);
                items::launch(&task.path, &items::of(&task.path).map(|o| o.words).unwrap_or_default(), true);
            }
            Act::Forward => tasks::forward(&task, self.icon_at(n)),
            Act::Minimize => task.windows.iter().filter(|w| unsafe { !IsIconic(HWND(**w as _)).as_bool() }).for_each(|w| tasks::minimize(*w)),
            Act::Previews => self.pictures_of(n, t),
            Act::Close => {
                if let Some(w) = tasks::last_used(&task) {
                    tasks::close(w);
                }
            }
            Act::CloseAll => task.windows.iter().for_each(|w| tasks::close(*w)),
            Act::Menu => self.menu(Some(n)),
        }
        self.animate();
    }

    /// A program is being started from this sign.
    pub(super) fn starts(&mut self, n: usize) {
        if ways::get(ways::START) != 2 {
            self.items[n].hop = ticks();
        }
        if self.settings.dock_hide && ways::on(ways::HIDE_START) {
            // Away at once, and not back before the mouse has left it.
            (self.shy, self.out, self.mouse, self.lens, self.hot) = (true, false, None, None, None);
        }
    }

    // ------------------------------------------------------------ an app calls

    pub(super) fn calls(&mut self, window: isize) {
        let Some(task) = self.tasks.iter().find(|t| t.windows.contains(&window)) else { return };
        if window == self.front || !self.settings.dock {
            return;
        }
        let key = task.key.clone();
        let known = self.called.iter().any(|c| c.0 == window);
        if !known {
            self.called.push((window, key, ticks()));
            if self.hides() && !self.out && ways::on(ways::HIDE_CALL) && self.hand != Some(false) {
                (self.out, self.left) = (true, ticks() + CALLED);
            }
        }
        self.animate();
    }

    /// Since when this app calls. None: it does not.
    pub(super) fn calling(&self, task: &Task) -> Option<u64> {
        self.called.iter().find(|c| task.windows.contains(&c.0)).map(|c| c.2)
    }

    /// How high a sign is lifted and how bright it is, while its app starts or calls.
    pub(super) fn stir(&self, item: &Item) -> (f32, f32) {
        let hop = |since: u64| (((ticks() - since) as f32 / HOP as f32 * std::f32::consts::PI).sin().abs()) * self.base() * 0.42;
        let pulse = |since: u64| 0.72 + 0.28 * ((ticks() - since) as f32 / 900. * std::f32::consts::TAU).cos();
        if item.hop > 0 {
            return if ways::get(ways::START) == 1 { (0., pulse(item.hop)) } else { (hop(item.hop), 1.) };
        }
        // An app that calls does so twice; after that its dot tells of it.
        if let What::Task(t) = item.what
            && let Some(since) = self.tasks.get(t).and_then(|t| self.calling(t))
            && ticks() - since < 1800
        {
            return match ways::get(ways::CALL) {
                0 if ticks() - since < 1240 => (hop(since), 1.),
                1 => (0., pulse(since)),
                _ => (0., 1.),
            };
        }
        (0., 1.)
    }

    pub(super) fn stirs(&self) -> bool {
        self.called.iter().any(|c| ticks() - c.2 < 1900)
    }

    // ------------------------------------------------------------ separators

    /// Puts a separator behind this sign.
    pub(super) fn part_after(&mut self, n: usize) {
        let mut order: Vec<String> = self.items.iter().map(|i| self.token(i)).collect();
        let new = (1..).find(|k| !order.contains(&format!("rule:{k}"))).unwrap_or(1);
        order.insert((n + 1).min(order.len()), format!("rule:{new}"));
        self.reorder(order);
    }

    pub(super) fn unpart(&mut self, n: usize) {
        let mut order: Vec<String> = self.items.iter().map(|i| self.token(i)).collect();
        order.remove(n);
        self.reorder(order);
    }

    fn reorder(&mut self, order: Vec<String>) {
        self.order = order;
        self.write_order();
        self.fill();
    }

    /// The order without the windows that stood apart: their numbers mean nothing the next time.
    pub(super) fn write_order(&self) {
        if self.n > 0 {
            return docks::change(self.n, |o| o.order = self.order.iter().filter(|o| !o.contains(PART)).cloned().collect());
        }
        _ = crate::base::keep(order_file(), self.order.iter().filter(|o| !o.contains(PART)).map(|o| format!("{o}\r\n")).collect::<String>());
    }

    // ------------------------------------------------------------ how a sign looks

    /// The picture of a sign with its shadow, its reflection and as see-through as it was chosen.
    pub(super) fn show_sign(&mut self, icon: &str, bitmap: &ID2D1Bitmap, spot: Rect, bright: f32) {
        let clear = ways::get(ways::OPACITY) as f32 / 100. * bright;
        let size = spot.w();
        if ways::on(ways::SHADOW) {
            // Under its foot, soft: the sign stands on something.
            self.canvas.glow(dot((spot.l + spot.r) / 2., spot.b - size * 0.1), size * 0.46, rgb(0, 0.34 * clear));
        }
        if ways::on(ways::MIRROR) && self.side() == Side::Bottom && self.haul.is_none() {
            let key = format!("mirror:{icon}");
            if !self.icons.contains_key(&key)
                && let Some(made) = self.pictures.get(icon).and_then(mirrored).and_then(|p| self.canvas.bitmap(&p))
            {
                self.icons.insert(key.clone(), made);
            }
            if let Some(under) = self.icons.get(&key).cloned() {
                self.canvas.push(rect(spot.l, spot.b, spot.r, self.shelf_at.b));
                self.canvas.image(&under, rect(spot.l, spot.b, spot.r, spot.b + size).inset(size * 0.04, 0.), clear);
                self.canvas.pop();
            }
        }
        self.canvas.image(bitmap, spot.inset(size * 0.04, size * 0.04), clear);
    }

    /// The name of a sign, on its plate or without one.
    pub(super) fn name_plate(&self, name: &str, spot: Rect) {
        let (look, side, square) = (self.look, self.side(), self.theme.square());
        let (font, high) = [(Font::Small, 26.), (Font::Body, 30.), (Font::Strong, 34.)][ways::get(ways::NAME_SIZE).clamp(0, 2) as usize];
        let wide = self.long();
        let w = self.canvas.measure(name, font) + 22.;
        let plate = if side.upright() {
            // Beside it, towards the middle of the screen.
            let (w, y) = (w.min(NAME_WIDE - 24.), (spot.t + spot.b - high) / 2.);
            let l = if side == Side::Left { spot.r + 12. } else { spot.l - 12. - w };
            rect(l, y, l + w, y + high)
        } else {
            let middle = ((spot.l + spot.r) / 2.).between(w / 2. + 4., (wide - w / 2. - 4.).max(w / 2. + 4.));
            let top = (spot.t - high - 8.).max(2.);
            rect(middle - w / 2., top, middle + w / 2., top + high)
        };
        let round = if square { 0. } else { high / 2. };
        if ways::on(ways::NAME_PLATE) {
            self.canvas.fill(plate, if square { look.base } else { alpha(crate::look::ground(&look), 0.97) }, round);
            self.canvas.stroke(plate, if square { look.text } else { look.line }, round, 1.);
            self.canvas.text_in(name, plate, font, look.text, Align::Center, false);
            return;
        }
        // Straight on whatever lies behind: white with a dark edge can be read on anything.
        for (dx, dy) in [(-1., 0.), (1., 0.), (0., -1.), (0., 1.), (0., 2.)] {
            self.canvas.text_in(name, rect(plate.l + dx, plate.t + dy, plate.r + dx, plate.b + dy), font, rgb(0, 0.45), Align::Center, false);
        }
        self.canvas.text_in(name, plate, font, rgb(0xFFFFFF, 1.), Align::Center, false);
    }

    /// The page of the settings changed something.
    pub(super) fn follow(&mut self) {
        self.sort_out();
        self.look_for_big();
        self.pictures.retain(|k, p| k == &sign_file() || !p.pixels.is_empty());
        self.read();
    }
}

/// The lower part of a picture upside down, fading away quickly.
fn mirrored(p: &Picture) -> Option<Picture> {
    let (w, h) = (p.width.max(0) as usize, p.height.max(0) as usize);
    if w == 0 || p.pixels.len() != w * h * 4 {
        return None;
    }
    let mut pixels = vec![0; p.pixels.len()];
    let deep = h * 2 / 5;
    for y in 0..deep {
        let much = 0.38 * (1. - y as f32 / deep as f32);
        let from = (h - 1 - y) * w * 4;
        for x in 0..w * 4 {
            pixels[y * w * 4 + x] = (p.pixels[from + x] as f32 * much) as u8;
        }
    }
    Some(Picture { key: String::new(), pixels, ..*p })
}

/// Changes one thing about how the dock behaves, and shows it.
pub fn follow() {
    each(|d| d.follow());
}

/// The picture of this thing, or its name, is another one now.
pub fn anew(path: &str) {
    each(|d| {
        d.pictures.remove(path);
        d.icons.remove(path);
        d.icons.remove(&format!("mirror:{path}"));
        d.sort_out();
        d.fill();
    });
}

/// Only a name changed.
pub fn renamed() {
    each(|d| {
        d.fill();
    });
}

/// The picture of this thing as it stands on the dock.
pub fn picture_of(path: &str) -> Option<Picture> {
    (0..docks::MOST).find_map(|n| as_dock(n, || with(|d| d.pictures.get(path).filter(|p| !p.pixels.is_empty()).cloned())).flatten())
}

/// An app asks for attention.
pub fn calls(window: isize) {
    each(|d| d.calls(window));
}

/// The apps and commands the dock knows, for the settings: path, usual name, and whether it is kept there.
pub fn all() -> Vec<(String, String, bool)> {
    first(|d| d.known.iter().map(|t| (t.path.clone(), t.name.clone(), !t.pin.is_empty())).collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(key: &str, pin: bool, windows: &[isize]) -> Task {
        Task { key: key.into(), name: key.into(), path: key.into(), pin: if pin { key.into() } else { String::new() }, windows: windows.to_vec() }
    }

    fn keys(all: &[Task], show: i32, apart: bool) -> Vec<String> {
        shown(all, show, apart, |w| w == 7, |p| p == "hidden").into_iter().map(|t| t.key.replace(PART, "/")).collect()
    }

    #[test]
    fn only_the_apps_asked_for() {
        let all = [t("a", true, &[]), t("b", true, &[1, 7]), t("c", false, &[2]), t("cmd:lock", true, &[]), t("hidden", true, &[3])];
        assert_eq!(keys(&all, 0, false), ["a", "b", "c", "cmd:lock"]);
        assert_eq!(keys(&all, 1, false), ["b", "c", "cmd:lock"]);
        assert_eq!(keys(&all, 2, false), ["a", "b", "cmd:lock"]);
        assert_eq!(keys(&all, 3, false), ["b", "cmd:lock"]);
        assert_eq!(keys(&all, 0, true), ["a", "b", "b/7", "c", "cmd:lock"]);
        assert_eq!(plain(&format!("b{PART}7")), "b");
    }

    #[test]
    fn a_further_dock_shows_only_its_own() {
        let all = [t("a", true, &[4]), t("b", false, &[])];
        let own = own_apps(&all, &[("A".into(), "x".into()), ("C:\\new.exe".into(), "New".into())]);
        assert_eq!((own.len(), own[0].windows.clone(), own[0].name.as_str(), own[1].key.as_str(), own[1].name.as_str()), (2, vec![4], "a", "c:\\new.exe", "New"));
    }

    #[test]
    fn a_reflection_fades() {
        let p = mirrored(&Picture { key: String::new(), width: 10, height: 10, pixels: vec![200; 400] }).unwrap();
        assert!(p.pixels[0] > 60 && p.pixels[0] < 90 && p.pixels[40 * 2] < p.pixels[0] && p.pixels[399] == 0);
    }
}
