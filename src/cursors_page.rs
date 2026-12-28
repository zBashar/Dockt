//! The settings' page of the mouse cursors: a library of large pictures that play their moods under the mouse. One
//! press puts a set on, one gives the person's own cursors back. Nothing here is ever put on without that press.
use super::*;
use crate::arrows::{FRAMES, KINDS, Kind, LIBRARY, set};
use crate::cursor::{OWN, own, own_drop, own_picture, own_point, own_spot, own_take, paint};
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;

pub const PAGE: usize = 8;
const SIZES: [(u32, &str); 4] = [(100, "As in Windows"), (125, "Larger"), (150, "Large"), (200, "Largest")];
/// The words for the cursors, in the order of `KINDS`.
const NAMES: [&str; 14] = ["Arrow", "Link", "Text", "Wait", "Working", "Cross", "Up arrow", "Corner, falling", "Corner, rising", "Sideways", "Up and down", "Move", "Not allowed", "Help"];
/// The moods a set plays under the mouse: which cursor, and for how long.
const MOODS: [(usize, u64); 6] = [(0, 420), (0, 560), (1, 900), (2, 760), (3, 1500), (4, 1300)];
/// How far a press is in, over its time: in, held for a moment, out with a small spring.
const PRESS: [f32; 12] = [0., 0.45, 0.85, 1., 1., 1., 0.55, 0.1, -0.3, -0.38, -0.18, 0.];
/// At most so many pictures are drawn anew in one go, so that the page never stands still.
const AT_ONCE: usize = 5;

/// The pictures made so far, and what is being played.
#[derive(Default)]
pub struct Shown {
    /// Of which set, which cursor, which step of its movement, how large; and the colour it was made for.
    all: std::collections::HashMap<(&'static str, usize, usize, u32), (u32, ID2D1Bitmap)>,
    own: Vec<Option<ID2D1Bitmap>>,
    drawn: usize,
    /// Something is still missing.
    pub wanting: bool,
    /// The set under the mouse, and since when.
    mood: Option<(Hit, u64)>,
    /// The picture of the person that is being told where it points.
    pub pointing: Option<usize>,
    pointing_at: Rect,
}

impl Shown {
    pub fn lost(&mut self) {
        self.all.clear();
        self.own.clear();
    }

    /// Whether there is something to move.
    pub fn plays(&self) -> bool {
        self.wanting || self.mood.is_some()
    }
}

/// The set of a place in the library, counted through all groups.
fn at(n: usize) -> (&'static str, &'static str) {
    LIBRARY.iter().flat_map(|g| g.1.iter()).nth(n).copied().unwrap_or(LIBRARY[0].1[0])
}

impl Edit {
    /// The settings' colour that the wheel turns on this page.
    pub(super) fn hue(&mut self) -> &mut Option<u32> {
        if self.page == PAGE { &mut self.settings.cursor_colour } else { &mut self.settings.colour }
    }

    /// One cursor of a set as a picture. While its new colour is still to come, the old one stands.
    fn cursor_picture(&mut self, id: &'static str, kind: usize, step: usize, side: f32) -> Option<ID2D1Bitmap> {
        let pixels = (side * self.canvas.scale()).round() as u32;
        let colour = crate::cursor::colour(&self.settings, &self.look);
        let key = (id, kind, step, pixels);
        let have = self.shown.all.get(&key).cloned();
        if let Some((c, b)) = &have
            && *c == colour
        {
            return Some(b.clone());
        }
        if self.shown.drawn >= AT_ONCE {
            self.shown.wanting = true;
            return have.map(|h| h.1);
        }
        self.shown.drawn += 1;
        let set = set(id, self.look.dark, colour);
        let (_, kind, hot) = KINDS[kind];
        let moves = matches!(kind, Kind::Wait | Kind::Busy);
        let (round, press) = if moves { (step as f32 / FRAMES as f32, 0.) } else { (0., PRESS[step.min(PRESS.len() - 1)]) };
        let mut data = paint(&set, kind, round, press, set.hot(kind, hot), pixels)?;
        for p in data.chunks_exact_mut(4) {
            for n in 0..3 {
                p[n] = (p[n] as u32 * p[3] as u32 / 255) as u8;
            }
        }
        let b = self.canvas.bitmap(&Picture { width: pixels as i32, height: pixels as i32, pixels: data, ..Default::default() })?;
        self.shown.all.insert(key, (colour, b.clone()));
        Some(b)
    }

    /// Which cursor of the moods is shown so long after the mouse came, which step of it, and how far it has arrived.
    fn mood(since: u64) -> (usize, usize, f32) {
        let mut t = since % MOODS.iter().map(|m| m.1).sum::<u64>();
        for (n, (kind, long)) in MOODS.iter().enumerate() {
            if t < *long {
                let step = match kind {
                    3 | 4 => (t as usize * 30 / 1000) % FRAMES,
                    _ if n == 1 => (t as usize / 22).min(PRESS.len() - 1),
                    _ => 0,
                };
                let come = if n == 0 && since < 420 || n == 1 { 1. } else { rules::ease(t as f32 / 150.) };
                return (*kind, step, come);
            }
            t -= long;
        }
        (0, 0, 1.)
    }

    /// The ground a cursor is judged on: half light, half dark.
    fn halves(&self, r: Rect, round: f32) {
        self.canvas.fill(r, rgb(0xF1F2F5, 1.), round);
        let middle = (r.l + r.r) / 2.;
        self.canvas.push(rect(middle, r.t, r.r, r.b));
        self.canvas.fill(r, rgb(0x24262B, 1.), round);
        self.canvas.pop();
    }

    pub(super) fn cursors_page(&mut self) {
        let look = self.look;
        let round = if self.square { 0. } else { rules::CARD };
        if self.canvas.lost.replace(false) {
            self.shown.lost();
            self.wheel = None;
        }
        (self.shown.drawn, self.shown.wanting) = (0, false);
        // What is under the mouse begins to play from its start.
        let plays = self.hot.filter(|h| matches!(h, Hit::Set(_)) && !rules::still());
        if plays != self.shown.mood.map(|m| m.0) {
            self.shown.mood = plays.map(|h| (h, ticks()));
        }

        // ---- what is on now
        let s = self.settings.clone();
        let now = crate::cursor::chosen(&s).to_string();
        let card = rect(LEFT, HEAD, RIGHT, HEAD + 156.);
        self.canvas.fill(card, look.plate(), round);
        let ground = rect(card.l + 12., card.t + 12., card.l + 12. + 176., card.b - 12.);
        self.halves(ground, if self.square { 0. } else { rules::ROW });
        let known = LIBRARY.iter().flat_map(|g| g.1.iter()).find(|x| x.0 == now).copied();
        let big = 72.;
        let (mx, my) = ((ground.l + ground.r) / 2., (ground.t + ground.b) / 2.);
        for (side, kind) in [(-1., 0), (1., 1)] {
            let r = rect(mx + side * 44. - big / 2., my - big / 2., mx + side * 44. + big / 2., my + big / 2.);
            let b = match known {
                _ if !s.cursors => None,
                Some((id, _)) => self.cursor_picture(id, kind, 0, big),
                None => self.own_shown(kind),
            };
            match b {
                Some(b) => self.canvas.picture(&b, r, 0., 1.),
                None => self.canvas.icon(if kind == 0 { 0xE8B0 } else { 0xE815 }, r, 26., rgb(if side < 0. { 0x5A5D66 } else { 0xB9BCC6 }, 1.)),
            }
        }
        let (l, r) = (ground.r + 20., card.r - 200.);
        let title = if !s.cursors { "Your own cursor" } else { known.map_or("Your files", |k| k.1) };
        self.canvas.text(title, rect(l, card.t + 14., r, card.t + 40.), Font::Strong, look.text);
        let says = if !s.cursors {
            "Dockt never changes your cursor by itself. Press a set to put it on."
        } else if s.cursor.is_empty() {
            "It follows the style. Your own comes back with one press."
        } else {
            "Your own comes back with one press."
        };
        for (n, line) in self.lines(says, r - l).into_iter().take(3).enumerate() {
            self.canvas.text(&line, rect(l, card.t + 42. + n as f32 * 18., r, card.t + 60. + n as f32 * 18.), Font::Small, look.dim);
        }
        if s.cursors {
            self.chip(l, card.b - 42., "Give me my own back", Hit::Switch(25), false, false);
        }
        // ---- the colour, for the sets that take one
        let at = rect(card.r - 180., card.t + 12., card.r - 180. + 100., card.t + 112.);
        self.small_wheel(at, rect(card.r - 60., card.t + 12., card.r - 40., card.t + 112.));
        self.chip(at.l, card.b - 40., "The style's own colour", Hit::Plain, s.cursor_colour.is_none(), false);

        // ---- how large
        let mut y = card.b + 12.;
        self.label("Size", y);
        let mut x = LEFT;
        for (i, (percent, words)) in SIZES.iter().enumerate() {
            x = self.chip(x, y + 24., words, Hit::Wide(i), s.cursor_size == *percent, false);
        }
        y += 68.;

        // ---- the library
        let each = (RIGHT - LEFT - 3. * 12.) / 4.;
        let mut n = 0;
        for (group, sets) in LIBRARY {
            self.label(group, y);
            y += 26.;
            for (i, (id, words)) in sets.iter().enumerate() {
                let (l, t) = (LEFT + (i % 4) as f32 * (each + 12.), y + (i / 4) as f32 * 130.);
                self.set_card(rect(l, t, l + each, t + 118.), n, id, words, s.cursors && now == *id);
                n += 1;
            }
            y += sets.len().div_ceil(4) as f32 * 130. + 8.;
        }

        // ---- files of one's own
        self.label("Your files", y);
        self.canvas.text("A cursor (.cur, .ani) or a picture (.png). For a picture you press the point that points.", rect(LEFT + 2., y + 20., RIGHT, y + 40.), Font::Small, look.dim);
        y += 48.;
        let each = (RIGHT - LEFT - 6. * 8.) / 7.;
        for (i, words) in NAMES.iter().enumerate() {
            let (l, t) = (LEFT + (i % 7) as f32 * (each + 8.), y + (i / 7) as f32 * 98.);
            let r = rect(l, t, l + each, t + 90.);
            let hot = matches!(self.hot, Some(Hit::Own(k) | Hit::Bare(k)) if k == i);
            self.canvas.fill(r, alpha(look.text, if hot { 0.10 } else { 0.06 }), round);
            let spot = rect((l + l + each) / 2. - 20., t + 14., (l + l + each) / 2. + 20., t + 54.);
            let there = own(KINDS[i].1).is_some();
            match self.own_shown(i) {
                Some(b) => self.canvas.picture(&b, spot, 0., 1.),
                None => self.canvas.icon(0xE710, spot, 14., look.faint),
            }
            self.canvas.text_in(words, rect(l + 2., r.b - 28., r.r - 2., r.b - 8.), Font::Small, if there { look.text } else { look.dim }, Align::Center, false);
            if there && hot {
                let off = rect(r.r - 24., t + 2., r.r - 2., t + 24.);
                self.canvas.icon(0xE711, off, 9., if self.hot == Some(Hit::Bare(i)) { look.text } else { look.dim });
                self.zones.push((off, Hit::Bare(i)));
            }
            self.zones.push((r, Hit::Own(i)));
        }
        y += 2. * 98. + 4.;
        if KINDS.iter().any(|k| own(k.1).is_some()) {
            let on = s.cursors && now == OWN;
            let r = self.chip(LEFT, y, if on { "Your files are on" } else { "Put your files on" }, Hit::OwnOn, on, false);
            self.canvas.text("The others stay as Windows has them", rect(r + 4., y, RIGHT, y + 28.), Font::Small, look.dim);
        }
        if self.shown.plays() {
            crate::beat::on(self.hwnd, 5);
        }
    }

    fn set_card(&mut self, r: Rect, n: usize, id: &'static str, words: &str, on: bool) {
        let look = self.look;
        let round = if self.square { 0. } else { rules::CARD };
        let hot = self.hot == Some(Hit::Set(n));
        self.canvas.fill(r, alpha(look.text, if on { 0.14 } else if hot { 0.10 } else { 0.06 }), round);
        let ground = rect(r.l + 6., r.t + 6., r.r - 6., r.b - 30.);
        self.halves(ground, if self.square { 0. } else { rules::CARD - 6. });
        let (side, mx, my) = (56., (ground.l + ground.r) / 2., (ground.t + ground.b) / 2.);
        let field = |x: f32| rect(x - side / 2., my - side / 2., x + side / 2., my + side / 2.);
        let quarter = ground.w() / 4.;
        // At rest the arrow stands on the light half and the hand on the dark one. Played, the moods come one after
        // the other on both.
        match self.shown.mood {
            Some((Hit::Set(m), since)) if m == n => {
                let (kind, step, come) = Self::mood(ticks().saturating_sub(since));
                if let Some(b) = self.cursor_picture(id, kind, step, side) {
                    for x in [mx - quarter, mx + quarter] {
                        self.canvas.picture(&b, field(x), 0., come);
                    }
                }
            }
            _ => {
                for (kind, x) in [(0, mx - quarter), (1, mx + quarter)] {
                    if let Some(b) = self.cursor_picture(id, kind, 0, side) {
                        self.canvas.picture(&b, field(x), 0., 1.);
                    }
                }
            }
        }
        if on {
            self.canvas.stroke(r, look.accent_edge, round, 2.);
        }
        self.canvas.text_in(words, rect(r.l + 4., r.b - 27., r.r - 4., r.b - 5.), Font::Small, if on || hot { look.text } else { look.dim }, Align::Center, false);
        self.zones.push((r, Hit::Set(n)));
    }

    /// The wheel with how light it is beside it, small.
    fn small_wheel(&mut self, at: Rect, line: Rect) {
        let look = self.look;
        (self.wheel_at, self.light_at) = (at, line);
        let pixels = (at.w() * self.canvas.scale()).round() as u32;
        let step = (self.light * 60.).round() as u32;
        if self.wheel.as_ref().is_none_or(|w| (w.0, w.1) != (step, pixels)) {
            self.wheel = self.canvas.bitmap(&wheel(pixels, step as f32 / 60.)).map(|b| (step, pixels, b));
        }
        if let Some((_, _, picture)) = &self.wheel {
            self.canvas.picture(picture, at, 0., 1.);
        }
        let colour = crate::cursor::colour(&self.settings, &look);
        let (turn, out, _) = crate::colour::place(colour);
        let (y, x) = (turn * std::f32::consts::TAU).sin_cos();
        let mut spot = dot((at.l + at.r) / 2. + x * out * at.w() / 2., (at.t + at.b) / 2. - y * out * at.w() / 2.);
        if crate::words::arabic() {
            spot.x = at.l + at.r - spot.x;
        }
        self.canvas.circle(spot, 9., rgb(0, 0.35));
        self.canvas.circle(spot, 8., rgb(0xFFFFFF, 1.));
        self.canvas.circle(spot, 6., rgb(colour, 1.));
        self.zones.push((at, Hit::Wheel));
        for n in 0..20 {
            let part = |n: f32| line.b - line.h() * n / 20.;
            self.canvas.fill(rect(line.l + 6., part(n as f32 + 1.) - 0.5, line.r - 6., part(n as f32)), rgb(crate::colour::wheel(turn, out.max(0.02), (n as f32 + 0.5) / 20.), 1.), 0.);
        }
        let knob = dot((line.l + line.r) / 2., line.b - line.h() * self.light);
        self.canvas.circle(knob, 8., rgb(0, 0.35));
        self.canvas.circle(knob, 7., rgb(0xFFFFFF, 1.));
        self.zones.push((line.inset(-6., -6.), Hit::Light));
    }

    fn own_shown(&mut self, i: usize) -> Option<ID2D1Bitmap> {
        if self.shown.own.len() != KINDS.len() {
            let side = (72. * self.canvas.scale()).round() as u32;
            self.shown.own = KINDS.iter().map(|k| own_picture(k.1, side).and_then(|p| self.canvas.bitmap(&p))).collect();
        }
        self.shown.own.get(i).cloned().flatten()
    }

    /// Over the page: the picture large, to press the point that points.
    pub(super) fn point_out(&mut self) {
        let Some(i) = self.shown.pointing else { return };
        let look = self.look;
        self.zones.clear();
        self.canvas.fill(rect(0., 0., WIDE, TALL), rgb(0, 0.45), if self.square { 0. } else { rules::PANEL });
        let (mx, my) = (WIDE / 2., TALL / 2.);
        let card = rect(mx - 200., my - 236., mx + 200., my + 236.);
        let round = if self.square { 0. } else { rules::PANEL };
        self.canvas.fill(card, crate::look::ground(&look), round);
        self.canvas.stroke(card, look.line, round, 1.);
        self.canvas.text_in("Press the point that points", rect(card.l, card.t + 16., card.r, card.t + 44.), Font::Strong, look.text, Align::Center, false);
        let at = rect(mx - 160., card.t + 60., mx + 160., card.t + 380.);
        self.halves(at, if self.square { 0. } else { rules::ROW });
        self.shown.pointing_at = at;
        if let Some(b) = own_picture(KINDS[i].1, (320. * self.canvas.scale()) as u32).and_then(|p| self.canvas.bitmap(&p)) {
            self.canvas.picture(&b, at, 0., 1.);
        }
        let (x, y) = own_spot(KINDS[i].1);
        let x = if crate::words::arabic() { 32. - x } else { x };
        let spot = dot(at.l + x * 10., at.t + y * 10.);
        for (colour, wide) in [(rgb(0, 0.6), 3.), (rgb(0xFFFFFF, 1.), 1.5)] {
            let half = wide / 2.;
            self.canvas.push(at);
            self.canvas.fill(rect(spot.x - 16., spot.y - half, spot.x + 16., spot.y + half), colour, 0.);
            self.canvas.fill(rect(spot.x - half, spot.y - 16., spot.x + half, spot.y + 16.), colour, 0.);
            self.canvas.pop();
        }
        self.zones.push((at, Hit::Point));
        let w = self.canvas.measure("Put it on", Font::Small) + 24.;
        self.chip(mx - w / 2., card.b - 48., "Put it on", Hit::OwnOn, true, false);
    }

    /// The point that points, where the mouse is.
    pub(super) fn point_at(&mut self, p: Dot) {
        let (Some(i), at) = (self.shown.pointing, self.shown.pointing_at) else { return };
        let x = (p.x - at.l) / at.w() * 32.;
        own_point(KINDS[i].1, (if crate::words::arabic() { 32. - x } else { x }, (p.y - at.t) / at.h() * 32.));
        self.redraw();
    }

    pub(super) fn cursor_press(&mut self, hit: Hit) {
        let s = &mut self.settings;
        match hit {
            Hit::Set(n) => {
                // The set of the style that is on goes with the style from then on.
                let id = at(n).0;
                s.cursor = if id == s.style().name { String::new() } else { id.into() };
                s.cursors = true;
            }
            Hit::Wide(i) => s.cursor_size = SIZES[i].0,
            Hit::OwnOn => {
                self.shown.pointing = None;
                (s.cursor, s.cursors) = (OWN.into(), true);
            }
            Hit::Own(i) => {
                let Some(path) = pick_file(self.hwnd, w!("Cursors and pictures"), w!("*.cur;*.ani;*.png")) else { return };
                let Some(picture) = own_take(KINDS[i].1, &path) else { return };
                self.shown.own.clear();
                if picture {
                    self.shown.pointing = Some(i);
                } else {
                    (s.cursor, s.cursors) = (OWN.into(), true);
                }
            }
            Hit::Bare(i) => {
                own_drop(KINDS[i].1);
                self.shown.own.clear();
                if s.cursor == OWN && KINDS.iter().all(|k| own(k.1).is_none()) {
                    (s.cursor, s.cursors) = (String::new(), false);
                }
            }
            _ => {}
        }
    }

    /// Words broken into lines no wider than this.
    fn lines(&self, words: &str, wide: f32) -> Vec<String> {
        let mut lines = vec![String::new()];
        for word in crate::words::said(words).split(' ') {
            let line = lines.last_mut().unwrap();
            let longer = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if line.is_empty() || self.canvas.measure(&longer, Font::Small) <= wide { *line = longer } else { lines.push(word.into()) }
        }
        lines
    }
}
