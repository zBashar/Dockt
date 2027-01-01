//! The settings' page of the wallpapers: Dockt's own ones first, one press each, with the way back to the person's
//! own picture; under them the way to all the others, which open in the window of the wallpapers.
use super::*;
use crate::walls::{KINDS, Wall};
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;

pub const PAGE: usize = 11;
/// A small picture is ready: which, and the picture.
pub const WM_SMALL: u32 = WM_APP + 64;
/// How many stand in a row, and the room between them.
const ACROSS: usize = 4;
const APART: f32 = 12.;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tap {
    Put(usize),
    Back,
    Search,
    Kind(usize),
    Live,
}

/// What is told when the person's own wallpaper could not come back.
pub const GONE: usize = 9;

#[derive(Default)]
pub struct Papers {
    all: Vec<Wall>,
    small: Vec<Option<ID2D1Bitmap>>,
    /// For how large they were asked for, so that each is drawn once.
    asked: u32,
    /// Which one is on the desktop, which one is being put there, and whether there is a way back.
    on: Option<usize>,
    busy: Option<usize>,
    back: bool,
    /// The person's own could not come back.
    pub gone: bool,
    /// Looked at since the page was turned to.
    seen: u64,
}

impl Papers {
    pub fn lost(&mut self) {
        (self.small, self.asked, self.seen) = (Vec::new(), 0, 0);
    }
}

impl Edit {
    /// What is on the desktop now.
    pub(super) fn papers_look(&mut self) {
        (self.papers.on, self.papers.back) = (crate::walls::worn(), crate::walls::can_go_back());
    }

    pub(super) fn papers_page(&mut self) {
        let look = self.look;
        if self.papers.seen != self.turned.max(self.born) {
            self.papers.seen = self.turned.max(self.born);
            self.papers.all = crate::walls::own_ones();
            self.papers.gone = false;
            self.papers_look();
        }
        let wide = (RIGHT - LEFT - APART * (ACROSS - 1) as f32) / ACROSS as f32;
        let tall = (wide * 9. / 16.).round();
        let pixels = (wide * self.canvas.scale()).round() as u32;
        if self.papers.asked != pixels {
            self.papers.asked = pixels;
            self.papers.small = vec![None; self.papers.all.len()];
            let (window, names) = (Win::of(self.hwnd), self.papers.all.iter().map(|w| w.full.trim_start_matches("drawn:").to_string()).collect::<Vec<_>>());
            std::thread::spawn(move || {
                for (n, name) in names.into_iter().enumerate() {
                    window.send(WM_SMALL, n, crate::drawn::draw(&name, pixels as usize, pixels as usize * 9 / 16));
                }
            });
        }
        let styles = crate::scenes::SCENES.len() * 2;
        let round = if self.square { 0. } else { rules::CARD };
        let mut y = HEAD;
        self.label(if self.papers.gone { "Couldn't restore your wallpaper, its file is gone" } else { "By Dockt, drawn for your screen" }, y);
        if self.papers.back {
            let w = self.canvas.measure("Restore my wallpaper", Font::Small) + 24.;
            self.chip(RIGHT - w, y - 4., "Restore my wallpaper", Hit::Papers(Tap::Back), false, false);
        }
        y += 32.;
        for n in 0..self.papers.all.len() {
            // The landscapes begin a row of their own.
            let (row, column) = if n < styles { (n / ACROSS, n % ACROSS) } else { (styles.div_ceil(ACROSS) + (n - styles) / ACROSS, (n - styles) % ACROSS) };
            let (l, t) = (LEFT + column as f32 * (wide + APART), y + row as f32 * (tall + 34.));
            let r = rect(l, t, l + wide, t + tall);
            let hit = Hit::Papers(Tap::Put(n));
            let hot = self.hot == Some(hit);
            self.canvas.fill(r, alpha(look.text, 0.06), round);
            if let Some(Some(b)) = self.papers.small.get(n) {
                self.canvas.picture(b, r, round, 1.);
            }
            let on = self.papers.on == Some(n);
            if on || hot {
                self.canvas.stroke(r, if on { look.accent_edge } else { look.dim }, round, if on { 2.5 } else { 1.5 });
            }
            if on || self.papers.busy == Some(n) {
                let c = dot(r.r - 16., r.t + 16.);
                self.canvas.circle(c, 10., look.accent);
                self.canvas.icon(if on { 0xE73E } else { 0xE895 }, rect(c.x - 10., c.y - 10., c.x + 10., c.y + 10.), 10., look.on_accent);
            }
            // The name of the scene for the two of a style, the whole name for a landscape.
            let words = if n < styles { format!("{} · {}", crate::words::said(crate::scenes::SCENES[n / 2].0), crate::words::said(if n % 2 == 1 { "Dark" } else { "Light" })) } else { self.papers.all[n].title.clone() };
            self.canvas.text(&words, rect(r.l + 2., r.b + 3., r.r, r.b + 23.), Font::Small, if on { look.text } else { look.dim });
            self.zones.push((rect(r.l, r.t, r.r, r.b + 24.), hit));
        }
        let rows = styles.div_ceil(ACROSS) + (self.papers.all.len() - styles.min(self.papers.all.len())).div_ceil(ACROSS);
        y += rows as f32 * (tall + 34.) + 8.;

        // ---- all the others
        self.label("More wallpapers", y);
        y += 26.;
        let round = if self.square { 0. } else { rules::ROW };
        let button = self.canvas.measure("Search", Font::Small) + 32.;
        let field = rect(LEFT, y, RIGHT - button - 10., y + 36.);
        let focus = self.focus == 4;
        self.canvas.fill(field, alpha(look.text, 0.07), round);
        if focus {
            self.canvas.stroke(field, look.accent_edge, round, 1.5);
        }
        self.canvas.icon(0xE721, rect(field.l + 4., field.t, field.l + 34., field.b), 13., look.dim);
        let typed = self.other[3].clone();
        let within = rect(field.l + 36., field.t, field.r - 8., field.b);
        if focus {
            self.other_line[3].draw(&self.canvas, &typed, "Search wallpapers", within, Font::Body, &look);
        } else {
            self.canvas.text(if typed.is_empty() { "Search wallpapers" } else { &typed }, within, Font::Body, if typed.is_empty() { look.faint } else { look.text });
        }
        self.zones.push((field, Hit::Other(3)));
        self.chip(RIGHT - button + 8., y + 4., "Search", Hit::Papers(Tap::Search), true, false);
        y += 48.;
        let mut x = self.chip(LEFT, y, "Live", Hit::Papers(Tap::Live), false, false);
        for (n, (words, _)) in KINDS.into_iter().enumerate().filter(|(_, k)| !matches!(k.0, "Dockt styles" | "Mac style")) {
            if x + self.canvas.measure(words, Font::Small) + 24. > RIGHT {
                (x, y) = (LEFT, y + 36.);
            }
            x = self.chip(x, y, words, Hit::Papers(Tap::Kind(n)), false, false);
        }
    }

    pub(super) fn paper_press(&mut self, tap: Tap) {
        let window = Win::of(self.hwnd);
        match tap {
            Tap::Put(n) if self.papers.busy.is_none() && self.papers.on != Some(n) => {
                self.papers.busy = Some(n);
                crate::walls::put_own(n, move |ok| window.tell(WM_PAPERED, if ok { 2 } else { 0 }));
            }
            Tap::Put(_) => {}
            Tap::Back => crate::walls::go_back(move |ok| window.tell(WM_PAPERED, if ok { 0 } else { GONE })),
            Tap::Search if self.other[3].trim().is_empty() => {
                self.focus = 4;
                self.other_line[3].end();
            }
            Tap::Search => crate::walls::look_for(self.other[3].trim()),
            Tap::Kind(n) => crate::walls::open_at(10 + n),
            Tap::Live => crate::walls::open_at(2),
        }
        self.redraw();
    }

    pub(super) fn paper_small(&mut self, n: usize, picture: Picture) {
        let made = self.canvas.bitmap(&picture);
        if let Some(place) = self.papers.small.get_mut(n).filter(|_| picture.width as u32 == self.papers.asked) {
            *place = made;
            self.redraw();
        }
    }

    pub(super) fn papered(&mut self) {
        self.papers.busy = None;
        self.papers_look();
    }
}
