//! The settings' page of the styles. All of Dockt has one, and every part of it (`settings::PARTS`) can have its own.
//! One of the eight is worn as it is, or made into a style of one's own: colours, glass, line, corners, letters and
//! motion. The dock and the notch change while a knob is moved; what was made can be kept under a name.
use super::*;
use crate::kit::{LIMITS, Made};
use crate::settings::PARTS;

/// The colours that can be chosen, in the order of `Edit::pick`.
const COLOURS: [&str; 5] = ["Accent", "Second colour", "Background", "Text", "Lines"];
/// The knobs: which number of `LIMITS`, its words, and what stands behind it.
const KNOBS: [(usize, &str, &str); 9] = [(0, "See-through", "%"), (1, "Blur", " px"), (2, "Grain", "%"), (3, "Shine", "%"), (8, "Glow", "%"), (6, "Shadow", "%"), (4, "Corner roundness", " px"), (5, "Line width", " px"), (7, "Motion speed", "%")];
const FLAGS: [&str; 4] = ["Bold text", "Monospace text", "Titles in capitals", "Keep text readable"];
/// The line the name is written into.
const NAME: usize = 4;

fn number(m: &mut Made, n: usize) -> &mut Option<f32> {
    match n {
        0 => &mut m.clear,
        1 => &mut m.blur,
        2 => &mut m.grain,
        3 => &mut m.shine,
        4 => &mut m.round,
        5 => &mut m.line,
        6 => &mut m.shadow,
        7 => &mut m.speed,
        _ => &mut m.glow,
    }
}

/// Where a knob stands while the style's own number is in use.
fn usual(m: &Made, n: usize) -> f32 {
    let base = &STYLES[crate::kit::find(&m.base).map_or(0, |f| f.0)];
    match n {
        0 => match base.back { 1 => 0., 3 => 0.5, 4 => 0.4, 5 => 1., _ => 0.6 },
        1 => crate::kit::blur(if base.back == 1 { 4 } else { base.back }) as f32,
        2 => base.grain,
        3 => if base.back == 3 { 0.5 } else { 0. },
        4 => base.corners[0],
        5 => base.edge,
        // A shadow only lies there for whoever asks for one.
        6 => 0.,
        7 => 1.,
        _ => 0.,
    }
}

/// How often the dock and the notch follow a knob in the hand, in thousandths of a second.
const FOLLOW: u64 = 45;

/// The picture on the tile of a style, the same in all our programs.
pub(super) type Little = (Vec<crate::little::Piece>, crate::little::Letters);

/// How wide a tile is, and how high its picture.
const TILE: (f32, f32) = ((RIGHT - LEFT - 3. * 12.) / 4., 100.);

fn little(own: &crate::kit::Own) -> Little {
    crate::little::picture(own, &crate::look::tints_of(own), TILE.0, TILE.1)
}

impl Edit {
    /// The styles as the tiles show them: each of the eight in the colour that is chosen, and the ones that were kept.
    pub(super) fn dress(&mut self) {
        self.suit = self.settings.worn(self.part);
        self.mine = crate::kit::saved().into_iter().map(|m| (little(&self.settings.theme_made(&m).own), m)).collect();
        self.tiles_of_eight();
    }

    fn tiles_of_eight(&mut self) {
        let (colour, dark) = (self.suit.colour, self.suit.dark);
        self.looks = STYLES.iter().map(|s| little(&self.settings.theme_made(&Made { base: s.name.into(), colour, dark, ..Default::default() }).own)).collect();
    }

    /// The colour the wheel turns.
    pub(super) fn turned_colour(&mut self) -> &mut Option<u32> {
        match self.pick {
            0 => &mut self.suit.colour,
            1 => &mut self.suit.second,
            2 => &mut self.suit.ground,
            3 => &mut self.suit.text,
            _ => &mut self.suit.line_colour,
        }
    }

    /// What the wheel shows while the style's own colour is in use.
    pub(super) fn picked_now(&self) -> Color {
        let its = self.worn_look();
        match self.pick {
            0 => its.accent,
            1 => its.second,
            2 => its.base,
            3 => its.text,
            _ => its.panel_line,
        }
    }

    fn worn_look(&self) -> Look {
        Look::read(&self.settings.theme_made(&self.suit))
    }

    /// The style changed under the hand: the dock and the notch wear it at once, and it is kept when the hand lets go.
    pub(super) fn try_on(&mut self) {
        self.settings.wear(self.part, self.suit.clone());
        if self.part.is_none() {
            self.look = Look::read(&self.settings.theme());
        }
        self.tiles_of_eight();
        if ticks().saturating_sub(self.tried) >= FOLLOW {
            self.tried = ticks();
            crate::settings::trying(Some(&self.settings));
            crate::dock::dress();
            crate::notch::dress();
        }
        self.redraw();
    }

    /// The hand lets go: kept, and everything wears it.
    pub(super) fn put_on(&mut self) {
        self.settings.wear(self.part, self.suit.clone());
        crate::settings::trying(None);
        self.apply();
    }

    /// A knob is moved.
    pub(super) fn knob(&mut self, n: usize, part: f32) {
        let (_, least, most) = LIMITS[n];
        let step = if most > 2. { if n == 5 { 2. } else { 1. } } else { 100. };
        let value = ((least + part * (most - least)) * step).round() / step;
        if *number(&mut self.suit, n) != Some(value) {
            *number(&mut self.suit, n) = Some(value);
            self.try_on();
        }
    }

    /// A press on this page. False: it is for another one.
    pub(super) fn style_press(&mut self, hit: Hit) -> bool {
        match hit {
            Hit::Dress(part) => {
                self.press(Hit::Section(0));
                self.turn_to(Some(part));
                return true;
            }
            Hit::Part(n) => {
                self.turn_to(n.checked_sub(1));
                return true;
            }
            Hit::Pick(n) => {
                self.pick = n;
                self.light = self.turned_colour().map_or(1., |c| crate::colour::place(c).2);
                self.redraw();
                return true;
            }
            _ => {}
        }
        if self.page != 0 || !matches!(hit, Hit::Look(_) | Hit::Mine(_) | Hit::Shade(_) | Hit::Plain | Hit::Flag(_) | Hit::Bases | Hit::Follow | Hit::Everywhere | Hit::Universal | Hit::Keep | Hit::Twin | Hit::Forget) {
            return false;
        }
        self.focus = 0;
        self.stand(None);
        if !matches!(hit, Hit::Keep | Hit::Universal) {
            self.note(false);
        }
        match hit {
            Hit::Look(i) => {
                self.suit = Made { base: STYLES[i].name.into(), colour: self.suit.colour, dark: self.suit.dark, ..Default::default() };
                self.other[NAME].clear();
                self.paper = 0;
                // The numbers of the desktops at the left belong to that kind of bar.
                let s = &mut self.settings;
                if self.part.is_none() && STYLES[i].shape == crate::kit::Shape::Linux && !s.has("desktops") {
                    s.turn("desktops", true);
                    s.left.retain(|l| l != "desktops");
                    s.left.push("desktops".into());
                }
            }
            Hit::Mine(i) => {
                let Some((_, made)) = self.mine.get(i) else { return true };
                self.suit = made.clone();
                self.other[NAME] = made.name.clone();
            }
            Hit::Shade(i) => self.suit.dark = [None, Some(false), Some(true)][i],
            Hit::Plain => *self.turned_colour() = None,
            Hit::Flag(n) => {
                let base = &STYLES[crate::kit::find(&self.suit.base).map_or(0, |f| f.0)];
                let on = self.flag(n);
                match n {
                    0 => self.suit.bold = Some(!on),
                    1 => self.suit.mono = Some(!on).filter(|v| *v != base.mono),
                    2 => self.suit.capitals = Some(!on).filter(|v| *v != base.capitals),
                    _ => self.suit.free_text = on.then_some(true),
                }
            }
            Hit::Bases => {
                self.suit = Made { base: self.suit.base.clone(), name: self.suit.name.clone(), dark: self.suit.dark, ..Default::default() };
            }
            Hit::Follow => {
                if let Some(part) = self.part {
                    self.settings.wears[part] = None;
                    self.apply();
                    self.turn_to(self.part);
                }
                return true;
            }
            Hit::Everywhere => {
                self.settings.wear(None, self.suit.clone());
                self.settings.wears = Default::default();
                self.apply();
                self.said(1);
                return true;
            }
            Hit::Universal => {
                self.note(true);
                self.settings.wear(None, self.suit.clone());
                self.settings.wears = Default::default();
                self.settings.universal();
                self.apply();
                self.said(2);
                return true;
            }
            Hit::Keep | Hit::Twin => {
                let typed = self.other[NAME].trim().chars().take(40).collect::<String>().trim().to_string();
                let named = |name: &str| self.mine.iter().any(|m| m.1.name == name);
                let free = |name: &str| (2..).map(|n| format!("{name} {n}")).find(|n| !named(n)).unwrap_or_default();
                let name = if hit == Hit::Twin {
                    free(&self.suit.name)
                } else if typed.is_empty() {
                    let name = crate::words::said("My style").to_string();
                    if named(&name) { free(&name) } else { name }
                } else {
                    typed
                };
                self.suit.name = name.clone();
                _ = crate::kit::save(&self.suit);
                self.other[NAME] = name;
                // A row more above: the name and its buttons stay under the hand.
                let tall = |n: usize| if n == 0 { 0. } else { 28. + n.div_ceil(4) as f32 * 132. };
                let more = tall(crate::kit::saved().len()) - tall(self.mine.len());
                if more > 0. {
                    (self.slid, self.slide_to) = (self.slid + more, self.slide_to + more);
                }
                self.stored = ticks();
                unsafe { SetTimer(Some(self.hwnd), 6, 2600, None) };
            }
            Hit::Forget => {
                _ = crate::kit::forget(&self.suit.name);
                let tall = |n: usize| if n == 0 { 0. } else { 28. + n.div_ceil(4) as f32 * 132. };
                let less = tall(self.mine.len()) - tall(crate::kit::saved().len());
                if less > 0. {
                    (self.slid, self.slide_to) = ((self.slid - less).max(0.), (self.slide_to - less).max(0.));
                }
                // It is still worn, only without a name: nothing on the screen changes, and it can be saved again.
                self.suit.name.clear();
            }
            _ => {}
        }
        self.put_on();
        true
    }

    fn said(&mut self, which: u8) {
        (self.shared, self.shared_all) = (ticks(), which == 2);
        unsafe { SetTimer(Some(self.hwnd), 6, 2600, None) };
    }

    fn turn_to(&mut self, part: Option<usize>) {
        (self.part, self.pick) = (part, 0);
        self.dress();
        self.other[NAME] = self.suit.name.clone();
        self.light = self.suit.colour.map_or(1., |c| crate::colour::place(c).2);
        self.stand(None);
        self.redraw();
    }

    fn flag(&self, n: usize) -> bool {
        let base = &STYLES[crate::kit::find(&self.suit.base).map_or(0, |f| f.0)];
        match n {
            0 => self.suit.bold.unwrap_or(false),
            1 => self.suit.mono.unwrap_or(base.mono),
            2 => self.suit.capitals.unwrap_or(base.capitals),
            _ => !self.suit.free_text.unwrap_or(false),
        }
    }

    /// One style as a tile: the desktop, the notch at its top, and an opened panel under it.
    fn style_tile(&mut self, l: f32, t: f32, each: f32, name: &str, its: &Little, chosen: bool, hit: Hit, tried: bool) {
        let look = self.look;
        let hot = self.hot == Some(hit) || tried;
        let tile = rect(l, t, l + each, t + 100.);
        let cut = self.canvas.within(tile, if self.square { 0. } else { 12. });
        for p in &its.0 {
            self.canvas.little(p, dot(l, t));
        }
        let aa = &its.1;
        // The letters are laid by the middle of their line, a little above the line they stand on.
        let middle = t + aa.y - aa.size * 0.41;
        self.canvas.lettered("Aa", rect(l + aa.x, middle - aa.size, l + aa.x + 60., middle + aa.size), aa.size, true, aa.mono, rgb(aa.ink, 1.), Align::Left);
        self.canvas.whole_again(cut);
        self.canvas.stroke(tile, if chosen { look.accent_edge } else if hot { look.dim } else { look.line }, if self.square { 0. } else { 12. }, if chosen { 2.5 } else { 1. });
        self.canvas.text_in(name, rect(l, t + 104., l + each, t + 124.), Font::Small, if chosen || hot { look.text } else { look.dim }, Align::Center, false);
        if chosen {
            let at = dot(tile.r - 15., tile.t + 15.);
            self.canvas.circle(at, 10., look.accent);
            self.canvas.icon(0xE73E, rect(at.x - 10., at.y - 10., at.x + 10., at.y + 10.), 10., look.on_accent);
        }
        self.zones.push((rect(l, t, l + each, t + 126.), hit));
    }

    pub(super) fn looks_page(&mut self) {
        let look = self.look;
        // ---- what is dressed
        let mut x = self.chip(LEFT, HEAD, "All of Dockt", Hit::Part(0), self.part.is_none(), false);
        for (n, (_, words)) in PARTS.iter().enumerate() {
            x = self.chip(x, HEAD, words, Hit::Part(n + 1), self.part == Some(n), false);
        }
        // ---- where it goes from here
        let mut y = HEAD + 40.;
        let said = |on: bool, all: bool| if !on { None } else { Some(all) };
        let done = said(self.shared > 0 && ticks().saturating_sub(self.shared) < 2500, self.shared_all);
        let own = self.settings.wears.iter().any(Option::is_some);
        let mut x = self.chip(LEFT, y, if done == Some(false) { "Applied to all of Dockt" } else { "Apply to all of Dockt" }, Hit::Everywhere, false, self.part.is_none() && !own);
        x = self.chip(x, y, if done == Some(true) { "Applied to all apps" } else { "Make it universal" }, Hit::Universal, false, false);
        if self.part.is_some_and(|p| self.settings.wears[p].is_some()) {
            self.chip(x, y, "Use Dockt's style", Hit::Follow, false, false);
        }
        if !self.before.is_empty() {
            let w = self.canvas.measure("Undo", Font::Small) + 24.;
            self.chip(RIGHT - w, y, "Undo", Hit::Undo, false, false);
        }
        y += 44.;
        // ---- the eight, and the ones that were made here
        let each = TILE.0;
        let place = |n: usize, top: f32| (LEFT + (n % 4) as f32 * (each + 12.), top + (n / 4) as f32 * 132.);
        for (i, style) in STYLES.iter().enumerate() {
            let (l, t) = place(i, y);
            let Some(its) = self.looks.get(i).cloned() else { continue };
            let chosen = self.suit.name.is_empty() && self.suit.base == style.name;
            self.style_tile(l, t, each, style.name, &its, chosen, Hit::Look(i), self.tries == Some(i));
        }
        y += 2. * 132.;
        if !self.mine.is_empty() {
            self.label("Your styles", y + 4.);
            y += 28.;
            for (i, (its, made)) in self.mine.clone().into_iter().enumerate() {
                let (l, t) = place(i, y);
                self.style_tile(l, t, each, &made.name, &its, self.suit.name == made.name, Hit::Mine(i), false);
            }
            y += self.mine.len().div_ceil(4) as f32 * 132.;
        }
        // ---- its colours
        self.label("Colours", y + 4.);
        y += 28.;
        let mut x = LEFT;
        for (n, words) in COLOURS.into_iter().enumerate() {
            x = self.chip(x, y, words, Hit::Pick(n), self.pick == n, false);
        }
        let shade = match self.suit.dark { None => 0, Some(false) => 1, Some(true) => 2 };
        y += 36.;
        self.colour(y);
        y += 252. + 12.;
        let mut x = LEFT;
        for (i, words) in ["Match Windows", "Light", "Dark"].into_iter().enumerate() {
            x = self.chip(x, y, words, Hit::Shade(i), shade == i, false);
        }
        y += 44.;
        // ---- its material and its shape
        let its = self.worn_look();
        let mut suit = self.suit.clone();
        let back = STYLES[crate::kit::find(&suit.base).map_or(0, |f| f.0)].back;
        let glass = suit.clear.map_or(back != 1, |c| c > 0.);
        let rows: Vec<(Hit, &str, f32, String)> = KNOBS.iter().filter(|(n, ..)| match n {
            // Clear and Liquid Glass bend what is behind them instead of blurring it, and what is solid shows nothing.
            1 => glass && !matches!(back, 5 | 8),
            8 => !its.square,
            _ => true,
        }).map(|&(n, words, unit)| {
            let (_, least, most) = LIMITS[n];
            let own = *number(&mut suit, n);
            let v = own.unwrap_or(usual(&suit, n));
            let says = match own {
                None => crate::words::said("Style").to_string(),
                Some(v) if unit == "%" => format!("{}%", (v * 100.).round()),
                Some(v) => crate::words::measured(v, unit),
            };
            (Hit::Knob(n), words, (v - least) / (most - least), says)
        }).collect();
        self.label("Material and shape", y);
        y = self.sliders(&rows, y + 24.);
        let flags: Vec<(u16, &str, bool, Hit)> = FLAGS.iter().enumerate().map(|(n, words)| (0, *words, self.flag(n), Hit::Flag(n))).collect();
        self.label("Text", y + 4.);
        y = self.group(&flags, y + 28.);
        // ---- kept under a name
        self.label("Save as your own style", y + 4.);
        y += 28.;
        let field = rect(LEFT, y, LEFT + 240., y + 30.);
        let round = if self.square { 0. } else { rules::ROW };
        self.canvas.fill(field, alpha(look.text, if self.focus == NAME + 1 { 0.12 } else { 0.07 }), round);
        let typed = self.other[NAME].clone();
        let inner = rect(field.l + 10., field.t, field.r - 8., field.b);
        if self.focus == NAME + 1 {
            self.canvas.stroke(field, look.accent_edge, round, 1.5);
            self.other_line[NAME].draw(&self.canvas, &typed, "Name", inner, Font::Body, &look);
        } else {
            self.canvas.text(if typed.is_empty() { "Name" } else { &typed }, inner, Font::Body, if typed.is_empty() { look.faint } else { look.text });
        }
        self.zones.push((field, Hit::Other(NAME)));
        let kept = self.mine.iter().find(|m| m.1.name == self.suit.name).map(|m| m.1.clone());
        // Another style of theirs has this name already.
        let other = typed.trim() != self.suit.name && self.mine.iter().any(|m| m.1.name == typed.trim());
        let same = kept.as_ref() == Some(&self.suit) && typed.trim() == self.suit.name;
        let mut x = self.chip(field.r + 12., y + 1., if same && self.stored > 0 && ticks().saturating_sub(self.stored) < 2500 { "Saved" } else if other { "Replace" } else { "Save" }, Hit::Keep, false, same);
        if kept.is_some() {
            x = self.chip(x, y + 1., "Duplicate", Hit::Twin, false, false);
            x = self.chip(x, y + 1., "Delete style", Hit::Forget, false, false);
        }
        let plain = self.suit == Made { base: self.suit.base.clone(), name: self.suit.name.clone(), dark: self.suit.dark, ..Default::default() };
        self.chip(x, y + 1., "Reset style", Hit::Bases, false, plain);
        // The page ends here, with the room it has at its other edges.
        self.canvas.fill(rect(LEFT, y + 46., LEFT, y + 46.), rgb(0, 0.), 0.);
    }
}
