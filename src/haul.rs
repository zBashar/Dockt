//! Moving the dock itself: taken hold of anywhere but on a sign, it follows the hand, is drawn softly to the bottom, the
//! left or the right edge of the screen the mouse is on, and turns upright on its way to a side while its signs stay
//! upright. Pinned, it cannot be dragged. The strip it keeps from the windows is given back and asked for here too.
use super::*;

/// How far from an edge its pull begins and where it holds the dock fast, in points.
const PULL: (f32, f32) = (300., 70.);
/// Room around the shelf in the window it travels in: for its shadow and signs that are still grown.
const AIR: f32 = 48.;
/// The kept picture of its ground.
const GROUND: usize = 1;
/// How long that picture still lies over the new ground once it has landed.
const FADE: u64 = 180;

/// Where the mouse could take hold of the dock: between two signs or at the divider, at its rim and its ends, or nowhere.
#[derive(Clone, Copy, PartialEq)]
pub enum Grip {
    None,
    Gap,
    Rim,
}

pub struct Haul {
    /// Where it was taken hold of, in pixels of the screen; the hand is still on it; it has left its place.
    from: POINT,
    pub held: bool,
    pub going: bool,
    /// From its middle to the mouse when it was lifted.
    hand: (f32, f32),
    /// Its middle now, in pixels, and how far it is turned: 0 lying, 1 upright.
    at: (f32, f32),
    turn: f32,
    first: f32,
    /// Where it goes when it is let go.
    side: Side,
    screen: isize,
    since: u64,
    /// How big a sign is: on its way the window says nothing about the room along the edge.
    pub(super) base: f32,
}

/// A screen, and what of it is free for windows.
pub fn screen_of(screen: isize) -> (RECT, RECT) {
    let mut about = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe { _ = GetMonitorInfoW(HMONITOR(screen as *mut _), &mut about) };
    (about.rcMonitor, about.rcWork)
}

fn screen_at(at: POINT) -> isize {
    unsafe { MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST).0 as isize }
}

fn mouse() -> POINT {
    let mut at = POINT::default();
    unsafe { _ = GetCursorPos(&mut at) };
    at
}

impl Dock {
    /// The screen it stands on: the main one, also when its own is not plugged in.
    pub(super) fn screen(&self) -> isize {
        let all = crate::tile::screens();
        all.iter().find(|s| self.settings.dock_on != 0 && s.1 == self.settings.dock_on).or(all.first()).map_or(0, |s| s.0)
    }

    pub(super) fn elsewhere(&self) -> bool {
        self.settings.dock_on != 0 && crate::tile::screens().first().is_some_and(|s| s.0 != self.screen())
    }

    /// Where its window lies: along the whole edge, as deep as the signs grow and their names reach.
    pub(super) fn lies(&self) -> RECT {
        let on = screen_of(self.screen()).0;
        let deep = (self.tall() * self.canvas.scale()).round() as i32;
        let off = self.off + self.away() as i32;
        match self.side() {
            Side::Bottom => RECT { top: on.bottom - off - deep, bottom: on.bottom - off, ..on },
            Side::Left => RECT { left: on.left + off, right: on.left + off + deep, ..on },
            Side::Right => RECT { left: on.right - off - deep, right: on.right - off, ..on },
        }
    }

    /// Asks Windows for the strip along its edge, so that the windows of other programs end before the shelf. One it had
    /// at another edge or on another screen is given back.
    pub(super) fn keep_room(&mut self) {
        self.off = 0;
        if self.settings.dock_hide || !(if self.n > 0 { self.own.room && self.own.away <= 0. } else { crate::ways::on(crate::ways::ROOM) }) || self.hand == Some(false) {
            return self.give_room();
        }
        let (on, side) = (screen_of(self.screen()).0, self.side());
        let deep = ((under() + self.shelf() + OVER) * self.canvas.scale()).round() as i32;
        let edge = match side {
            Side::Bottom => ABE_BOTTOM,
            Side::Left => ABE_LEFT,
            Side::Right => ABE_RIGHT,
        };
        let cut = |r: RECT| match side {
            Side::Bottom => RECT { top: r.bottom - deep, ..r },
            Side::Left => RECT { right: r.left + deep, ..r },
            Side::Right => RECT { left: r.right - deep, ..r },
        };
        let had = self.room;
        let same = had != RECT::default()
            && match side {
                Side::Bottom => had.right - had.left > had.bottom - had.top && had.top >= on.top && had.bottom <= on.bottom && had.left >= on.left && had.right <= on.right,
                Side::Left => had.bottom - had.top > had.right - had.left && had.left >= on.left && had.right < (on.left + on.right) / 2,
                Side::Right => had.bottom - had.top > had.right - had.left && had.right <= on.right && had.left > (on.left + on.right) / 2,
            };
        if !same {
            self.give_room();
        }
        unsafe {
            let mut data = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: self.hwnd, uCallbackMessage: WM_APPBAR, ..Default::default() };
            if !self.registered {
                crate::shell::appbar(ABM_NEW, &mut data);
                self.registered = true;
            }
            data.uEdge = edge;
            data.rc = cut(on);
            crate::shell::appbar(ABM_QUERYPOS, &mut data);
            data.rc = cut(data.rc);
            crate::shell::appbar(ABM_SETPOS, &mut data);
            self.room = data.rc;
        }
        self.off = match side {
            Side::Bottom => on.bottom - self.room.bottom,
            Side::Left => self.room.left - on.left,
            Side::Right => on.right - self.room.right,
        }
        .max(0);
    }

    pub(super) fn give_room(&mut self) {
        self.room = RECT::default();
        if self.registered {
            let mut data = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: self.hwnd, ..Default::default() };
            unsafe { crate::shell::appbar(ABM_REMOVE, &mut data) };
            self.registered = false;
        }
    }

    /// The settings as they are here now are kept, and the bar hears of it.
    pub(super) fn keep(&mut self) {
        let (side, on, pin) = (self.settings.dock_side, self.settings.dock_on, self.settings.dock_pin);
        if self.n > 0 {
            crate::docks::change(self.n, |o| (o.side, o.screen, o.pin) = (side, on, pin));
            return self.take_settings();
        }
        self.settings = Settings::load();
        (self.settings.dock_side, self.settings.dock_on, self.settings.dock_pin) = (side, on, pin);
        self.settings.save();
        unsafe {
            if let Ok(bar) = FindWindowW(crate::bar::CLASS, None) {
                _ = PostMessageW(Some(bar), crate::bar::WM_READ, WPARAM(0), LPARAM(0));
            }
        }
    }

    // ---- the hand on it

    /// What the mouse is on, for taking hold of the dock. Between two signs there is always enough to grasp, however
    /// narrow the gap was set.
    pub(super) fn grip_at(&self, p: Dot) -> Grip {
        let shelf = self.shelf_at;
        if self.shown < 0.9 || p.x < shelf.l - SPARE || p.x > shelf.r + SPARE || p.y < shelf.t - SPARE {
            return Grip::None;
        }
        let least = (self.gap() / 2.).max(6.);
        let sign = self.zones.iter().find(|z| p.x >= z.0.l + least && p.x < z.0.r - least);
        match sign {
            // Over a sign only the rim of the shelf is left, above it and at its foot.
            Some(z) if p.y < z.0.t || p.y > shelf.b - around() * 0.4 => Grip::Rim,
            Some(z) if self.items.get(z.1).is_some_and(|i| i.size < self.base() + 1.) && p.y < shelf.t + around() * 0.6 => Grip::Rim,
            Some(_) => Grip::None,
            None if p.x < shelf.l + self.ends() || p.x > shelf.r - self.ends() => Grip::Rim,
            None => Grip::Gap,
        }
    }

    pub(super) fn takes_hold(&self) -> bool {
        self.haul.as_ref().is_some_and(|h| h.held) || self.grip != Grip::None && self.held.is_none() && !self.settings.dock_pin
    }

    pub(super) fn hold(&mut self) {
        self.haul = Some(self.hauling(self.side(), self.screen(), true));
    }

    fn hauling(&self, side: Side, screen: isize, held: bool) -> Haul {
        let middle = self.middle();
        let turn = if self.side().upright() { 1. } else { 0. };
        Haul { from: mouse(), held, going: false, hand: (0., 0.), at: (middle.0 as f32, middle.1 as f32), turn, first: turn, side, screen, since: ticks(), base: self.base() }
    }

    /// The mouse moved with the button down: a little way does nothing yet.
    pub(super) fn hauled(&mut self) {
        let Some(h) = &mut self.haul else { return };
        let at = mouse();
        if !h.going && h.held && ((at.x - h.from.x).abs()).max((at.y - h.from.y).abs()) > 6 {
            h.hand = (h.from.x as f32 - h.at.0, h.from.y as f32 - h.at.1);
            self.lift();
        }
    }

    /// The button is up. False: it was never moved, only pressed.
    pub(super) fn let_go(&mut self) -> bool {
        let Some(h) = &mut self.haul else { return false };
        h.held = false;
        if !h.going {
            return false;
        }
        let (side, screen, at) = (h.side, h.screen, h.at);
        if self.n > 0 {
            self.hang(side, screen, at);
        }
        self.settle_at(side, screen);
        true
    }

    /// A further dock stays where it was let go: along its edge, and off it when it was let go away from there. Near the
    /// edge, or near the middle of it, it takes the last bit by itself.
    fn hang(&mut self, side: Side, screen: isize, at: (f32, f32)) {
        let (on, scale) = (screen_of(screen).0, self.canvas.scale());
        let (wide, high) = ((on.right - on.left) as f32, (on.bottom - on.top) as f32);
        let (along, far) = match side {
            Side::Bottom => ((at.0 - on.left as f32) / wide, on.bottom as f32 - at.1),
            Side::Left => ((at.1 - on.top as f32) / high, at.0 - on.left as f32),
            Side::Right => ((at.1 - on.top as f32) / high, on.right as f32 - at.0),
        };
        let along = if side == Side::Bottom && crate::words::arabic() { 1. - along } else { along };
        let off = far - (under() + self.shelf() / 2.) * scale;
        let (long, deep) = if side.upright() { (high, wide) } else { (wide, high) };
        crate::docks::change(self.n, |o| {
            o.along = ((along - 0.5).abs() * long > 24. * scale).then_some(along.clamp(0., 1.));
            o.away = if off < 40. * scale { 0. } else { off / deep };
        });
        self.own = crate::docks::of(self.n);
    }

    /// Chosen in the menu or the settings: it goes there by itself.
    pub(super) fn move_to(&mut self, side: Side, screen: isize) {
        if self.haul.is_some() || side == self.side() && screen == self.screen() && self.away() <= 0. && (self.n == 0 || self.own.along.is_none()) {
            return;
        }
        self.haul = Some(self.hauling(side, screen, false));
        if self.n > 0 {
            crate::docks::change(self.n, |o| (o.along, o.away) = (None, 0.));
            self.own = crate::docks::of(self.n);
        }
        self.lift();
        self.settle_at(side, screen);
    }

    /// Its new place is kept at once, and the windows make room while it is still on its way.
    fn settle_at(&mut self, side: Side, screen: isize) {
        let all = crate::tile::screens();
        self.settings.dock_side = side as usize;
        // The main screen stays the main one, whichever that will be.
        self.settings.dock_on = all.iter().position(|s| s.0 == screen).filter(|n| *n > 0).map_or(0, |n| all[n].1);
        self.keep();
        self.keep_room();
        self.animate();
    }

    /// Off its place: from now on its window is as large as the shelf is long, both ways, so that it can turn in there.
    fn lift(&mut self) {
        if let Some(peek) = crate::bar::peek_window() {
            crate::peek::hide(peek);
        }
        (self.peeked, self.mouse, self.lens, self.hot, self.opened) = (None, None, None, None, None);
        self.snap = true;
        self.paint();
        self.snap = false;
        if let Some(h) = &mut self.haul {
            h.going = true;
            self.kept_turn = h.first;
            h.since = ticks();
        }
        unsafe { SetWindowRgn(self.hwnd, None, false) };
        self.carry_window(true);
        self.paint();
        self.animate();
    }

    /// The window comes along with the shelf. `sized`: it also gets its size anew.
    fn carry_window(&mut self, sized: bool) {
        let Some(h) = &self.haul else { return };
        let still: f32 = self.items.iter().map(|i| self.width(i, self.base())).sum::<f32>() + self.gap() * (self.items.len() as f32 - 1.);
        let half = ((still / 2. + self.ends() + AIR) * self.canvas.scale()).ceil() as i32;
        let (x, y) = (h.at.0.round() as i32 - half, h.at.1.round() as i32 - half);
        self.at = RECT { left: x, top: y, right: x + 2 * half, bottom: y + 2 * half };
        unsafe {
            _ = SetWindowPos(self.hwnd, None, x, y, 2 * half, 2 * half, SWP_NOACTIVATE | SWP_NOZORDER | if sized { Default::default() } else { SWP_NOSIZE });
        }
        if sized {
            self.canvas.resize();
        }
    }

    /// The middle of the shelf when it stands at that edge of that screen, in pixels.
    fn stands_at(&self, side: Side, screen: isize) -> (f32, f32) {
        let on = screen_of(screen).0;
        let deep = (under() + self.shelf() / 2.) * self.canvas.scale() + if self.haul.as_ref().is_some_and(|h| !h.held) { self.off as f32 + self.away() } else { 0. };
        // Along the edge as it is set: in the middle, or towards one of its ends.
        let still = self.items.iter().map(|i| self.width(i, self.base())).sum::<f32>() + self.gap() * (self.items.len() as f32 - 1.);
        let scale = self.canvas.scale();
        let along = |from: i32, to: i32, turned: bool| {
            let long = (to - from) as f32 / scale;
            let at = self.begin_in(long, still) + still / 2.;
            from as f32 + if turned { long - at } else { at } * scale
        };
        let (x, y) = (along(on.left, on.right, crate::words::arabic()), along(on.top, on.bottom, false));
        match side {
            Side::Bottom => (x, on.bottom as f32 - deep),
            Side::Left => (on.left as f32 + deep, y),
            Side::Right => (on.right as f32 - deep, y),
        }
    }

    pub(super) fn haul_step(&mut self) -> bool {
        let now = ticks();
        let passed = match now - self.stepped { 0 => 1., p if p > 200 => 16., p => (p as f32).min(50.) } / 16.67;
        self.stepped = now;
        let part = |of: f32| 1. - (1. - of).powf(passed);
        let base = self.base();
        for i in &mut self.items {
            i.size += (base - i.size) * part(0.3);
            if (i.size - base).abs() < 0.2 {
                i.size = base;
            }
        }
        let scale = self.canvas.scale();
        let mut goal = None;
        if let Some(h) = &mut self.haul
            && h.held
        {
            let at = mouse();
            h.screen = screen_at(at);
            let on = screen_of(h.screen).0;
            let (wide, high) = ((on.right - on.left) as f32, (on.bottom - on.top) as f32);
            let (left, right, foot) = ((at.x - on.left) as f32, (on.right - at.x) as f32, (on.bottom - at.y) as f32);
            // The nearest edge, and it takes a clear step over to change one's mind.
            let near = |side: Side, d: f32| if h.side == side { d * 0.8 } else { d };
            let (l, r, b) = (near(Side::Left, left / wide * 1.9), near(Side::Right, right / wide * 1.9), near(Side::Bottom, foot / high));
            h.side = if b <= l && b <= r { Side::Bottom } else if l <= r { Side::Left } else { Side::Right };
            let far = match h.side { Side::Bottom => foot, Side::Left => left, Side::Right => right } / scale;
            // Turned, it is held at the same place of the shelf.
            let (s, c) = ((h.turn - h.first) * turning() * std::f32::consts::FRAC_PI_2).sin_cos();
            let hand = (h.hand.0 * c - h.hand.1 * s, h.hand.0 * s + h.hand.1 * c);
            goal = Some(((at.x as f32 - hand.0, at.y as f32 - hand.1), 1. - crate::rules::ease(((far - PULL.1) / (PULL.0 - PULL.1)).clamp(0., 1.))));
        }
        let Some((side, screen)) = self.haul.as_ref().map(|h| (h.side, h.screen)) else { return false };
        let mut place = self.stands_at(side, screen);
        // In the hand, a further dock is drawn to the edge only, not along it.
        if self.n > 0
            && let Some((free, _)) = goal
        {
            if side.upright() { place.1 = free.1 } else { place.0 = free.0 }
        }
        let still = crate::rules::still();
        let Some(h) = &mut self.haul else { return false };
        let to = goal.map_or(place, |(free, pull)| (free.0 + (place.0 - free.0) * pull, free.1 + (place.1 - free.1) * pull));
        let upright = if h.side.upright() { 1. } else { 0. };
        let k = if still { 1. } else { part(if h.held { 0.3 } else { 0.2 }) };
        h.at = (h.at.0 + (to.0 - h.at.0) * k, h.at.1 + (to.1 - h.at.1) * k);
        h.turn += (upright - h.turn) * if still { 1. } else { part(0.17) };
        let there = !h.held && (to.0 - h.at.0).abs() < 0.6 && (to.1 - h.at.1).abs() < 0.6 && (upright - h.turn).abs() < 0.004;
        // It never stays on its way, whatever happens to the pictures.
        if there || !h.held && now - h.since > 60_000 {
            self.haul = None;
            self.landed = now.max(1);
            (self.shown, self.out) = (1., true);
            self.read();
            self.paint();
            return true;
        }
        self.carry_window(false);
        // Come to a screen of another scale, its window gets the size it has there.
        if (unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(self.hwnd) } as f32 / 96. - scale).abs() > 0.01 {
            self.canvas.resize();
            self.carry_window(true);
        }
        self.paint();
        true
    }

    /// The shelf on its way: its ground turned as a whole, every sign upright at its place along it.
    pub(super) fn haul_paint(&mut self) {
        let Some((turn, first)) = self.haul.as_ref().map(|h| (h.turn, h.first)) else { return };
        self.canvas.nudge(0., 0.);
        if !self.canvas.begin(rgb(0, 0.)) {
            return;
        }
        self.canvas.veil(self.care.1);
        self.canvas.mirror(false, 0.);
        let scale = self.canvas.scale();
        let half = (self.at.right - self.at.left) as f32 / scale / 2.;
        let middle = dot(half, half);
        let total = self.total();
        if self.bare() {
        } else if self.canvas.has_aside(GROUND) {
            self.canvas.turn_aside(GROUND, middle, (turn - first) * turning(), 1.);
        } else {
            // Nothing was kept: a plain one, straight, which way it is nearer to.
            let (a, b) = (total / 2. + self.ends(), self.shelf() / 2.);
            let (w, h) = if turn < 0.5 { (a, b) } else { (b, a) };
            self.canvas.fill(rect(half - w, half - h, half + w, half + h), alpha(crate::look::ground(&self.look), 0.9), self.round());
        }
        let (s, c) = (turn * std::f32::consts::FRAC_PI_2).sin_cos();
        let way = turning();
        let mut x = -total / 2.;
        for n in 0..self.items.len() {
            let (what, size) = (self.items[n].what, self.items[n].size);
            let w = self.width(&self.items[n], size);
            let along = x + w / 2.;
            x += w + self.gap();
            let at = dot(half + along * c * way, half + along * s);
            if matches!(what, What::Line | What::Rule(_)) {
                if what != What::Line || crate::fit::get(crate::fit::LINES) != 0 {
                    let long = self.shelf() / 2. - 12.;
                    let (w, h) = (0.5 + (long - 0.5) * s, long + (0.5 - long) * s);
                    self.canvas.fill(rect(at.x - w, at.y - h, at.x + w, at.y + h), self.look.line, 0.);
                }
                continue;
            }
            self.sign(n, rect(at.x - size / 2., at.y - size / 2., at.x + size / 2., at.y + size / 2.));
        }
        self.canvas.end();
    }

    /// Right after `paint` has drawn the shelf: its ground is kept for the way, or the kept one fades over the new one.
    pub(super) fn ground_kept(&mut self, shelf: Rect, round: f32) {
        if self.snap {
            if let Some(own) = self.canvas.set_aside(shelf.inset(-12., -12.)) {
                self.canvas.surface(shelf, round, &self.look);
                self.canvas.put_aside(GROUND, own);
            }
        } else if self.landed > 0 {
            let much = 1. - (ticks() - self.landed) as f32 / FADE as f32;
            if much <= 0. {
                self.landed = 0;
                self.canvas.forget();
            } else {
                let first = if self.canvas.has_aside(GROUND) { self.kept_turn } else { 0. };
                let now = if self.side().upright() { 1. } else { 0. };
                self.canvas.turn_aside(GROUND, dot((shelf.l + shelf.r) / 2., (shelf.t + shelf.b) / 2.), (now - first) * turning(), much);
            }
        }
    }
}

/// Which way it turns when it stands up: the first sign comes to the top. In Arabic the first one lies on the right.
fn turning() -> f32 {
    if crate::words::arabic() { -1. } else { 1. }
}

/// From the settings: the edge of the screen it stands at, and whether it is pinned there.
pub fn stand(side: usize) {
    first(|d| {
        let screen = d.screen();
        d.move_to(Side::of(side), screen);
    });
}

/// The same for one of the further docks, there on the screen that comes `by` screens after its own.
pub fn stand_dock(n: usize, side: usize, by: usize) {
    as_dock(n, || {
        with(|d| {
            let all = crate::tile::screens();
            let now = all.iter().position(|s| s.0 == d.screen()).unwrap_or(0);
            let screen = all.get((now + by) % all.len().max(1)).map_or(0, |s| s.0);
            d.move_to(Side::of(side), screen);
        });
    });
}
