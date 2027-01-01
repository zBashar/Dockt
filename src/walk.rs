//! The settings without a mouse: Tab goes from one thing to the next with a ring round it, the arrows go to the thing
//! beside it or move a knob, Space and Enter press.
use super::*;
use crate::fit::FITS;
use crate::speak::Kind;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

#[derive(Default)]
pub(super) struct Walk {
    /// Everything that can be pressed, as it was drawn last: also what a long section has out of sight. `true`: it
    /// lies on the part that scrolls.
    pub all: Vec<(Rect, Hit, bool)>,
    /// The thing with the ring, and the how manieth it was, should it be gone.
    pub on: Option<(Hit, usize)>,
    /// The knobs outside `slides`: their track, and how far along they are.
    pub knobs: Vec<(Hit, Rect, f32)>,
    /// What is known about a thing for a screen reader: what it is, its name, what it says and whether it is on.
    pub about: Vec<(Hit, Kind, String, String, bool)>,
    /// A space that pressed something is not typed as well.
    pub eaten: bool,
}

/// What only the mouse can use, or what is no thing of its own.
fn skipped(hit: Hit) -> bool {
    matches!(hit, Hit::Point | Hit::Tile(tiles_page::Tap::Line(_)))
}

impl Edit {
    /// The places of this drawing, each once.
    pub(super) fn walkable(&mut self, from: usize, long: bool) {
        self.walk.all.clear();
        for (n, (r, hit)) in self.zones.iter().enumerate() {
            if !skipped(*hit) && r.w() > 4. && !self.walk.all.iter().any(|a| a.1 == *hit) {
                self.walk.all.push((*r, *hit, long && n >= from));
            }
        }
        // The cross that closes it comes last.
        if let Some(n) = self.walk.all.iter().position(|a| a.1 == Hit::Close) {
            let close = self.walk.all.remove(n);
            self.walk.all.push(close);
        }
    }

    /// What is here for a screen reader.
    pub(super) fn spoken(&self, view: Rect) {
        if !crate::speak::asked() {
            return;
        }
        let awake = AWAKE.load(std::sync::atomic::Ordering::Relaxed);
        let on = match self.focus {
            0 => self.walk.on.map_or(Hit::Find, |on| on.0),
            n => Hit::Other(n - 1),
        };
        let mut parts = crate::speak::parts(&self.canvas, self.walk.all.iter().map(|a| (a.0, a.1)), |hit, p| {
            if let Some((_, kind, name, says, on)) = self.walk.about.iter().find(|a| a.0 == hit) {
                (p.kind, p.on, p.says) = (*kind, *on, says.clone());
                if !name.is_empty() {
                    p.name = name.clone();
                }
            }
            match hit {
                Hit::Find => (p.kind, p.name, p.says) = (Kind::Line, "Search".into(), self.typed.clone()),
                Hit::Other(n) => (p.kind, p.says) = (Kind::Line, self.other.get(n).cloned().unwrap_or_default()),
                Hit::Close => p.name = "Close".into(),
                Hit::Bare(_) => p.name = "Remove".into(),
                Hit::Wheel => p.name = "Colour".into(),
                Hit::Light => (p.kind, p.name) = (Kind::Slider, "Brightness".into()),
                // What has no words of its own is still there.
                _ if p.name.is_empty() => p.name = "Option".into(),
                _ => {}
            }
            p.focus = awake && hit == on;
        });
        // What lies on the part that scrolls is where it was scrolled to; out of sight it has no place.
        for (p, (r, _, scrolled)) in parts.iter_mut().zip(&self.walk.all) {
            if *scrolled {
                let r = rect(r.l, (r.t - self.slid).max(view.t), r.r, (r.b - self.slid).min(view.b));
                p.place = if r.b - r.t > 6. { crate::speak::pixels(&self.canvas, r) } else { RECT::default() };
            }
        }
        crate::speak::note(self.hwnd, "Dockt settings", parts);
    }

    /// The ring, when what it stands round is on this part.
    pub(super) fn ring(&self, scrolled: bool) {
        let Some((hit, _)) = self.walk.on else { return };
        if let Some((r, ..)) = self.walk.all.iter().find(|a| a.1 == hit && a.2 == scrolled) {
            self.canvas.stroke(r.inset(1., 1.), self.look.text, if self.square { 0. } else { rules::ROW }, 2.);
        }
    }

    fn walk_to(&mut self, n: usize) {
        let Some(&(r, hit, scrolled)) = self.walk.all.get(n) else { return };
        self.walk.on = Some((hit, n));
        // Out of sight on a long section: it comes into sight.
        if scrolled {
            let (top, foot) = (HEAD - 10. + 24., TALL - 16. - 24.);
            if r.t - self.slide_to < top {
                self.slide_to = (r.t - top).max(0.);
            } else if r.b - self.slide_to > foot {
                self.slide_to = r.b - foot;
            }
            self.slid_at = ticks();
            crate::beat::on(self.hwnd, 5);
        }
        self.redraw();
    }

    /// Tab: the next thing. The sections are one stop, and the arrows go through them.
    fn next(&mut self, back: bool) {
        let all = &self.walk.all;
        if all.is_empty() {
            return;
        }
        let section = |n: usize| matches!(all[n].1, Hit::Section(_));
        let own = all.iter().position(|a| a.1 == Hit::Section(ways_page::parent(self.page)));
        let now = self.walk.on.map(|(hit, n)| all.iter().position(|a| a.1 == hit).unwrap_or(n.min(all.len() - 1)));
        // Without a ring the search line has the keyboard.
        let mut n = now.or(all.iter().position(|a| a.1 == Hit::Find)).unwrap_or(0);
        let from_section = section(n);
        for _ in 0..all.len() {
            n = (n + if back { all.len() - 1 } else { 1 }) % all.len();
            if !(section(n) && from_section) {
                break;
            }
        }
        if section(n) {
            n = own.unwrap_or(n);
        }
        self.walk_to(n);
    }

    /// An arrow: the nearest thing that way.
    fn beside(&mut self, key: VIRTUAL_KEY) {
        let Some((hit, _)) = self.walk.on else { return };
        let place = |a: &(Rect, Hit, bool)| {
            let slid = if a.2 { self.slide_to } else { 0. };
            (a.0.l, a.0.t - slid, a.0.r, a.0.b - slid)
        };
        let Some(from) = self.walk.all.iter().find(|a| a.1 == hit).map(place) else { return };
        // The things lie as they are drawn; in Arabic all of it is mirrored.
        let key = match key {
            VK_LEFT if crate::words::arabic() => VK_RIGHT,
            VK_RIGHT if crate::words::arabic() => VK_LEFT,
            key => key,
        };
        let gap = |a0: f32, a1: f32, b0: f32, b1: f32| (b0 - a1).max(a0 - b1).max(0.);
        let near = self.walk.all.iter().enumerate().filter(|(_, a)| a.1 != hit).filter_map(|(n, a)| {
            // Up and down stay among the sections, or outside of them.
            if matches!(key, VK_UP | VK_DOWN) && matches!(a.1, Hit::Section(_)) != matches!(hit, Hit::Section(_)) {
                return None;
            }
            let to = place(a);
            let (along, aside) = match key {
                VK_LEFT => (from.0 - to.2, gap(from.1, from.3, to.1, to.3)),
                VK_RIGHT => (to.0 - from.2, gap(from.1, from.3, to.1, to.3)),
                VK_UP => (from.1 - to.3, gap(from.0, from.2, to.0, to.2)),
                _ => (to.1 - from.3, gap(from.0, from.2, to.0, to.2)),
            };
            (along > -4.).then_some((n, along.max(0.) + aside * 3.))
        });
        if let Some((n, _)) = near.min_by(|a, b| a.1.total_cmp(&b.1)) {
            self.walk_to(n);
        }
    }

    /// An arrow on a knob: one step of it, or ten with Shift. False: there is no knob there.
    fn turn(&mut self, hit: Hit, more: bool, many: bool) -> bool {
        use tiles_page::Tap as Tile;
        if matches!(hit, Hit::Light) {
            if self.page == 0 {
                self.note(false);
            }
            let (turn, out, _) = self.hue().map_or((0., 0., 0.), crate::colour::place);
            self.light = (self.light + if more { 0.05 } else { -0.05 }).clamp(0., 1.);
            self.turned_to(Some(crate::colour::wheel(turn, out, self.light)));
            if self.page == 0 { self.put_on() } else { self.apply() }
            return true;
        }
        let Some((track, part)) = self.slides.iter().chain(&self.walk.knobs).find(|s| s.0 == hit).map(|s| (s.1, s.2)) else { return false };
        let steps = match hit {
            Hit::Fit(i) => (FITS[i].most - FITS[i].least) as f32,
            Hit::Knob(n) => match crate::kit::LIMITS[n] {
                (_, least, most) if most > 2. => (most - least) * if n == 5 { 2. } else { 1. },
                (_, least, most) => (most - least) * 50.,
            },
            Hit::Way(tap) => ways_page::steps(tap),
            Hit::Tile(Tile::Pad(_)) => crate::settings::PAD_MOST as f32,
            _ => 20.,
        };
        let by = if more { 1. } else { -1. } * if many { 10. } else { 1. } / steps.max(1.);
        // The gaps between windows have most of their way for the small ones: a step is a pixel all the same.
        let to = if let Hit::Tile(Tile::Pad(_)) = hit { (part * part + by).clamp(0., 1.).sqrt() } else { (part + by).clamp(0., 1.) };
        let x = track.l + to * track.w();
        match hit {
            Hit::Tile(Tile::Pad(i)) => {
                self.tiles.pad = Some(i);
                self.pull_pad(x);
                self.tiles.pad = None;
                self.apply();
            }
            Hit::Desk(desk_page::Tap::Knob(i)) => {
                self.cards.knob = Some(i);
                self.pull_knob(x);
                self.cards.knob = None;
            }
            _ => {
                if self.page == 0 {
                    self.note(false);
                }
                self.slid_to(hit, x);
                self.slid_out(hit);
            }
        }
        self.redraw();
        true
    }

    /// The colour wheel: left and right go round it, up and down in and out.
    fn round(&mut self, key: VIRTUAL_KEY) {
        if self.page == 0 {
            self.note(false);
        }
        let (turn, out, _) = self.hue().map_or((0., 0.5, 0.), crate::colour::place);
        if self.light < 0.2 {
            self.light = 1.;
        }
        let (turn, out) = match key {
            VK_LEFT => (turn + 1. / 36., out.max(0.1)),
            VK_RIGHT => (turn - 1. / 36., out.max(0.1)),
            VK_UP => (turn, (out + 0.1).min(1.)),
            _ => (turn, (out - 0.1).max(0.)),
        };
        self.turned_to(Some(crate::colour::wheel(turn, out, self.light)));
        if self.page == 0 { self.put_on() } else { self.apply() }
    }

    /// A key while the list of a corner is open. True: it was for the list.
    fn listed(&mut self, corner: usize, key: VIRTUAL_KEY) -> bool {
        use tiles_page::Tap;
        let ring = |t: Tap| Some((Hit::Tile(t), 0));
        if self.tiles.picks {
            let count = self.picked().len();
            let at = match self.walk.on {
                Some((Hit::Tile(Tap::App(n)), _)) => Some(n),
                _ => None,
            };
            match key {
                VK_DOWN | VK_UP if count > 0 => match (key == VK_DOWN, at) {
                    (true, _) => self.walk.on = ring(Tap::App(at.map_or(0, |n| (n + 1).min(count - 1)))),
                    (false, Some(n)) if n > 0 => self.walk.on = ring(Tap::App(n - 1)),
                    _ => self.walk.on = None,
                },
                VK_RETURN if count > 0 => {
                    self.press(Hit::Tile(Tap::App(at.unwrap_or(0).min(count - 1))));
                    self.walk.on = ring(Tap::Corner(corner));
                }
                VK_RETURN => {}
                _ => return false,
            }
            if let Some((Hit::Tile(Tap::App(n)), _)) = self.walk.on {
                self.tiles.from = self.tiles.from.min(n).max((n + 1).saturating_sub(tiles_page::SEEN));
            }
        } else {
            let all: Vec<usize> = crate::corners::DOES.iter().flat_map(|g| g.iter().map(|d| d.0)).collect();
            let on = match self.walk.on {
                Some((Hit::Tile(Tap::Does(n)), _)) => n,
                _ => self.corner_now(corner),
            };
            let at = all.iter().position(|n| *n == on).unwrap_or(0);
            let to = match key {
                VK_DOWN => (at + 1) % all.len(),
                VK_UP => (at + all.len() - 1) % all.len(),
                VK_HOME => 0,
                VK_END => all.len() - 1,
                VK_RETURN | VK_SPACE => {
                    self.walk.eaten = key == VK_SPACE;
                    self.press(Hit::Tile(Tap::Does(all[at])));
                    self.walk.on = if self.tiles.picks { None } else { ring(Tap::Corner(corner)) };
                    self.redraw();
                    return true;
                }
                _ => return false,
            };
            self.walk.on = ring(Tap::Does(all[to]));
        }
        self.redraw();
        true
    }

    /// A key was pressed. True: it was for walking, and means nothing else.
    pub(super) fn walked(&mut self, key: VIRTUAL_KEY) -> bool {
        let down = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) } < 0;
        if down(VK_CONTROL) || down(VK_MENU) {
            return false;
        }
        if crate::base::repeats() && matches!(key, VK_SPACE | VK_RETURN) && (self.walk.on.is_some() || self.tiles.corner.is_some()) {
            self.walk.eaten = key == VK_SPACE;
            return true;
        }
        if let Some(corner) = self.tiles.corner {
            if key == VK_TAB {
                (self.tiles.corner, self.tiles.picks, self.focus) = (None, false, 0);
                self.walk.on = Some((Hit::Tile(tiles_page::Tap::Corner(corner)), 0));
            } else if self.listed(corner, key) {
                return true;
            }
        }
        if key == VK_TAB {
            // Out of a line that is being typed in: what stands there stays.
            if self.focus > 0 {
                self.walk.on = Some((Hit::Other(self.focus - 1), 0)).filter(|on| self.walk.all.iter().any(|a| a.1 == on.0)).or(self.walk.on);
                self.focus = 0;
            }
            self.next(down(VK_SHIFT));
            return true;
        }
        let Some((hit, _)) = self.walk.on.filter(|_| self.focus == 0) else { return false };
        match key {
            // In the search line the keys are the line's own, but down leads out of it.
            _ if hit == Hit::Find => {
                if key == VK_DOWN {
                    self.next(false);
                }
                key == VK_DOWN
            }
            VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN if hit == Hit::Wheel => {
                self.round(key);
                true
            }
            VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN => {
                // Further along the track is to the right, in Arabic to the left.
                let more = key == VK_UP || key == if crate::words::arabic() { VK_LEFT } else { VK_RIGHT };
                if !self.turn(hit, more, down(VK_SHIFT)) {
                    self.beside(key);
                }
                true
            }
            VK_SPACE | VK_RETURN => {
                self.walk.eaten = key == VK_SPACE;
                if !matches!(hit, Hit::Wheel | Hit::Light) && !self.slides.iter().chain(&self.walk.knobs).any(|s| s.0 == hit) {
                    self.press(hit);
                    // A list that opened: the keys are in it from here on.
                    if let Hit::Tile(tiles_page::Tap::Corner(c)) = hit
                        && self.tiles.corner == Some(c)
                    {
                        self.walk.on = Some((Hit::Tile(tiles_page::Tap::Does(self.corner_now(c))), 0));
                        self.redraw();
                    }
                }
                true
            }
            _ => false,
        }
    }
}
