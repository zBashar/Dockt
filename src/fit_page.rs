//! The sliders of the settings: what can be set about the dock and the notch in numbers (`fit`). The dock and the notch
//! themselves change while a knob is moved; it is kept once the knob is let go.
use super::*;
use crate::fit::{self, FITS};

/// Which numbers belong to the dock, and which to the notch.
pub(super) fn of(dock: bool) -> &'static [usize] {
    if dock {
        &[fit::SIZE, fit::GAP, fit::PAD, fit::EDGE, fit::ROUND, fit::GROW, fit::LINES, fit::DOT]
    } else {
        &[fit::HIGH, fit::WIDE, fit::TEXT, fit::TOP, fit::NOTCH_ROUND, fit::OPEN_PAD, fit::OPEN_GAP, fit::HIDE]
    }
}

impl Edit {
    /// Sliders one under the other in one card: what a press on it means, its words, how far along its knob is (0 to 1)
    /// and what it says at the end. Answers where the next thing goes. `slid_to` hears of every move of a knob, and
    /// `slid_out` when it is let go.
    pub(super) fn sliders(&mut self, rows: &[(Hit, &str, f32, String)], y: f32) -> f32 {
        const EACH: f32 = 44.;
        let look = self.look;
        let card = rect(LEFT, y, RIGHT, y + rows.len() as f32 * EACH);
        self.canvas.fill(card, alpha(look.text, 0.06), if self.square { 0. } else { rules::CARD });
        for (n, (hit, words, part, says)) in rows.iter().enumerate() {
            let r = rect(LEFT, y + n as f32 * EACH, RIGHT, y + (n + 1) as f32 * EACH);
            if n > 0 {
                self.canvas.fill(rect(r.l + 12., r.t - 0.5, r.r - 12., r.t + 0.5), alpha(look.text, 0.10), 0.);
            }
            self.canvas.text(words, rect(r.l + 12., r.t, r.l + 200., r.b), Font::Body, look.text);
            let track = rect(r.l + 210., (r.t + r.b) / 2. - 3., r.r - 80., (r.t + r.b) / 2. + 3.);
            self.canvas.slider(track, part.clamp(0., 1.), &look, false, self.hot == Some(*hit), self.slide == Some(*hit));
            self.canvas.text_in(says, rect(r.r - 72., r.t, r.r - 12., r.b), Font::Small, look.dim, Align::Right, false);
            self.walk.about.push((*hit, Kind::Slider, words.to_string(), says.clone(), false));
            self.slides.push((*hit, track, part.clamp(0., 1.)));
            self.zones.push((rect(track.l - 10., r.t, track.r + 10., r.b), *hit));
        }
        card.b + 8.
    }

    /// The numbers of the dock or of the notch, what of them is a choice, and the way back.
    pub(super) fn fits_of(&mut self, dock: bool, y: f32) -> f32 {
        let now = self.settings.fits();
        let square = self.look.square;
        let rows: Vec<(Hit, &str, f32, String)> = of(dock).iter().filter(|&&i| !FITS[i].unit.is_empty() && !(square && matches!(i, fit::ROUND | fit::NOTCH_ROUND))).map(|&i| {
            let f = &FITS[i];
            // The dock's corners are the style's own until they are set.
            let part = if now[i] < f.least { 0.5 } else { (now[i] - f.least) as f32 / (f.most - f.least) as f32 };
            let says = if now[i] < f.least { crate::words::said("Style").to_string() } else { crate::words::measured(now[i], f.unit) };
            (Hit::Fit(i), f.words, part, says)
        }).collect();
        let usual = of(dock).iter().all(|&i| now[i] == FITS[i].usual);
        // Its colours, glass and corners are on the page of the styles, where every part has its own.
        self.label("Style", y + 4.);
        self.chip(LEFT, y + 28., "Customize style", Hit::Dress(if dock { crate::settings::DOCK } else { crate::settings::NOTCH }), false, false);
        let y = y + 64.;
        self.label("Size and spacing", y + 4.);
        let mut y = self.sliders(&rows, y + 28.);
        if dock {
            self.label("Dot under open apps", y + 4.);
            let mut x = LEFT;
            for (n, words) in ["Dot", "Line", "None"].into_iter().enumerate() {
                x = self.chip(x, y + 28., words, Hit::Turn(fit::DOT, n as i32), now[fit::DOT] == n as i32, false);
            }
            y = self.group(&[(0, "Divider", now[fit::LINES] == 1, Hit::Turn(fit::LINES, 1 - now[fit::LINES]))], y + 68.);
        } else {
            y = self.group(&[(0, "Auto-hide", now[fit::HIDE] == 1, Hit::Turn(fit::HIDE, 1 - now[fit::HIDE]))], y + 4.);
        }
        self.chip(LEFT, y + 4., "Reset appearance", Hit::Usual(dock), false, usual);
        y + 48.
    }

    /// A knob is moved: what it is about follows at once.
    pub(super) fn slid_to(&mut self, hit: Hit, x: f32) {
        let Some(track) = self.slides.iter().find(|s| s.0 == hit).map(|s| s.1) else { return };
        let part = ((x - track.l) / track.w().max(1.)).clamp(0., 1.);
        if let Hit::Knob(n) = hit {
            return self.knob(n, part);
        }
        if let Hit::Fit(i) = hit {
            let f = &FITS[i];
            let value = f.least + (part * (f.most - f.least) as f32).round() as i32;
            if value == self.settings.fits()[i] {
                return;
            }
            self.settings.set_fit(i, value);
            fit::put(i, value);
            if of(true).contains(&i) { crate::dock::refit() } else { crate::notch::refit() }
        }
        if let Hit::Way(tap) = hit {
            self.way_slid(tap, part);
        }
        self.redraw();
    }

    /// It is let go: kept, and the windows of others get the room that is left.
    pub(super) fn slid_out(&mut self, hit: Hit) {
        match hit {
            Hit::Fit(_) => self.apply(),
            Hit::Knob(_) => self.put_on(),
            _ => {}
        }
        if let Hit::Way(tap) = hit {
            self.way_slid_out(tap);
        }
        self.redraw();
    }
}
