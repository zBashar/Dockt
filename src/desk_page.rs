//! The settings' page of the widgets on the desktop: which ones stand there, and how all of them look, or one alone.
//! Everything shows on the desktop while it is changed.
use super::*;
use crate::cards::KINDS;
use crate::desk::{self, Knob};

pub const PAGE: usize = 12;
const KNOBS: [Knob; 5] = [Knob::Gap, Knob::Size, Knob::Round, Knob::Clear, Knob::Text];
/// Colours that go well as the one colour of a card. The first is the style's own.
const COLOURS: [u32; 9] = [0x0A84FF, 0x5E5CE6, 0xBF5AF2, 0xFF375F, 0xFF453A, 0xFF9F0A, 0xFFD60A, 0x30D158, 0x40C8E0];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tap {
    /// A kind, on the desktop or not.
    Card(usize),
    /// What the choices below are for: all (0), or a kind.
    About(usize),
    Knob(usize),
    /// 0 is the style's own colour.
    Colour(usize),
    Reset,
}

#[derive(Default)]
pub struct Cards {
    /// The slider that is pulled, and where each of them lies.
    pub knob: Option<usize>,
    tracks: [Rect; 5],
    /// Something did not fit on the desktop.
    full: bool,
}

impl Edit {
    pub(super) fn desk_tap(&mut self, tap: Tap) {
        let of = desk::about();
        let was = std::mem::take(&mut self.cards.full);
        match tap {
            Tap::Card(i) => self.cards.full = !desk::toggle(KINDS[i].0),
            Tap::About(i) => desk::talk_about(i.checked_sub(1).map(|i| KINDS[i].0)),
            Tap::Knob(_) => self.cards.full = was,
            Tap::Colour(i) => desk::colour(of, i.checked_sub(1).map(|i| COLOURS[i])),
            Tap::Reset => desk::reset(of),
        }
        self.redraw();
    }

    /// The knob goes with the mouse, and the widgets go with it.
    pub(super) fn pull_knob(&mut self, x: f32) {
        let Some(i) = self.cards.knob else { return };
        let (track, knob) = (self.cards.tracks[i], KNOBS[i]);
        let (_, _, from, to) = knob.about();
        let wanted = from + (to - from) * ((x - track.l) / track.w().max(1.)).clamp(0., 1.);
        desk::choose(desk::about(), knob, wanted);
        // What is not taken did not fit: the knob stays where the widgets still have room.
        self.cards.full = (value(knob) - wanted).abs() > (to - from) * 0.04;
        self.redraw();
    }

    pub(super) fn desk_page(&mut self) {
        let look = self.look;
        let on_desk = desk::shown();
        let hit = |tap: Tap| Hit::Desk(tap);
        self.canvas.text("On the desktop", rect(LEFT, HEAD, RIGHT, HEAD + 24.), Font::Small, look.dim);
        let (each, tall) = ((RIGHT - LEFT - 6. * 8.) / 7., 64.);
        for (i, kind) in KINDS.iter().enumerate() {
            let (l, t) = (LEFT + (i % 7) as f32 * (each + 8.), HEAD + 28. + (i / 7) as f32 * (tall + 8.));
            let tile = rect(l, t, l + each, t + tall);
            let (on, hot) = (on_desk.contains(&kind.0), self.hot == Some(hit(Tap::Card(i))));
            let round = if self.square { 0. } else { rules::ROW + 2. };
            self.canvas.fill(tile, if on { alpha(look.accent, if hot { 0.34 } else { 0.24 }) } else { alpha(look.text, if hot { 0.14 } else { 0.07 }) }, round);
            if on {
                self.canvas.stroke(tile.inset(0.5, 0.5), alpha(look.accent_edge, 0.8), round, 1.);
            }
            self.canvas.icon(kind.2, rect(tile.l, tile.t + 5., tile.r, tile.t + 30.), 18., look.text);
            self.canvas.named(kind.1, rect(tile.l + 4., tile.t + 30., tile.r - 4., tile.b - 1.), Font::Small, look.text);
            self.zones.push((tile, hit(Tap::Card(i))));
        }
        let mut y = HEAD + 28. + 2. * (tall + 8.) + 12.;
        if on_desk.is_empty() {
            self.canvas.text("Press a widget to put it on the desktop.", rect(LEFT, y, RIGHT, y + 28.), Font::Body, look.dim);
            return;
        }

        // ---- what the choices are for
        let of = desk::about();
        let mut x = LEFT;
        let names = std::iter::once((0, "All widgets")).chain(KINDS.iter().enumerate().filter(|(_, k)| on_desk.contains(&k.0)).map(|(i, k)| (i + 1, k.1)));
        for (i, name) in names {
            if x + self.canvas.measure(name, Font::Small) + 24. > RIGHT {
                (x, y) = (LEFT, y + 34.);
            }
            x = self.chip(x, y, name, hit(Tap::About(i)), of == i.checked_sub(1).map(|i| KINDS[i].0), false);
        }
        y += 40.;

        // ---- the sliders. The gap is one for all: that is what keeps them in line.
        const EACH: f32 = 38.;
        let rows: Vec<usize> = (0..KNOBS.len()).filter(|i| of.is_none() || *i > 0).collect();
        let card = rect(LEFT, y, RIGHT, y + (rows.len() as f32 + 1.) * EACH + 6.);
        self.canvas.fill(card, alpha(look.text, 0.06), if self.square { 0. } else { rules::CARD });
        for (n, &i) in rows.iter().enumerate() {
            let r = rect(LEFT, y + n as f32 * EACH, RIGHT, y + (n + 1) as f32 * EACH);
            let (knob, value) = (KNOBS[i], value(KNOBS[i]));
            let (_, words, from, to) = knob.about();
            // The styles without round corners have none here either.
            let off = knob == Knob::Round && self.square;
            self.canvas.text(words, rect(r.l + 12., r.t, r.l + 170., r.b), Font::Body, if off { look.faint } else { look.text });
            let track = rect(r.l + 180., (r.t + r.b) / 2. - 3., r.r - 80., (r.t + r.b) / 2. + 3.);
            let tap = hit(Tap::Knob(i));
            self.canvas.slider(track, if off { 0. } else { (value - from) / (to - from) }, &look, off, !off && self.hot == Some(tap), self.cards.knob == Some(i));
            self.canvas.text_in(&if off { "0".into() } else { knob.said(value) }, rect(r.r - 64., r.t, r.r - 12., r.b), Font::Small, look.dim, Align::Right, false);
            self.cards.tracks[i] = track;
            if !off {
                self.walk.about.push((tap, Kind::Slider, words.to_string(), knob.said(value), false));
                self.walk.knobs.push((tap, track, (value - from) / (to - from)));
                self.zones.push((rect(track.l - 10., r.t, track.r + 10., r.b), tap));
            }
        }
        let r = rect(LEFT, y + rows.len() as f32 * EACH, RIGHT, card.b);
        let mid = (r.t + r.b) / 2.;
        self.canvas.text("Colour", rect(r.l + 12., r.t, r.l + 170., r.b), Font::Body, look.text);
        let chosen = desk::style(of).1.colour;
        for i in 0..=COLOURS.len() {
            let at = dot(r.l + 190. + i as f32 * 36., mid);
            let ink = match i.checked_sub(1) { Some(i) => rgb(COLOURS[i], 1.), None => look.accent };
            let big = if self.hot == Some(hit(Tap::Colour(i))) { 12.5 } else { 11. };
            let spot = |by: f32| rect(at.x - by, at.y - by, at.x + by, at.y + by);
            let round = |by: f32| if self.square { 0. } else { by };
            self.canvas.fill(spot(big), ink, round(big));
            if i == 0 {
                self.canvas.text_in("A", spot(big), Font::Small, look.on_accent, Align::Center, false);
            }
            if chosen == i.checked_sub(1).map(|i| COLOURS[i]) {
                self.canvas.stroke(spot(15.), look.text, round(15.), 1.5);
            }
            self.zones.push((spot(18.), hit(Tap::Colour(i))));
        }
        y = card.b + 10.;
        if self.cards.full {
            self.canvas.text("No more room on the desktop. Make widgets smaller or remove one.", rect(LEFT, y, RIGHT - 150., y + 28.), Font::Body, look.warn);
        }
        if desk::chosen(of) {
            let words = if of.is_some() { "Match all widgets" } else { "Reset" };
            let wide = self.canvas.measure(words, Font::Small) + 24.;
            self.chip(RIGHT - wide, y, words, hit(Tap::Reset), false, false);
        }
    }
}

fn value(knob: Knob) -> f32 {
    let (gap, s) = desk::style(desk::about());
    match knob {
        Knob::Gap => gap,
        Knob::Size => s.size,
        Knob::Round => s.round,
        Knob::Clear => s.clear,
        Knob::Text => s.text,
    }
}
