//! What is on the board of the notch, and where. The clock is always in the middle at the top; under it is one column,
//! and left and right of it stand as many as there is room for. A column holds parts, one under the other. Everything
//! here is plain numbers, so it can be tried without a screen.

/// A part of the board: its name in the settings, its words, its sign, the least it needs in width, the width it likes,
/// and its height.
pub struct Part {
    pub name: &'static str,
    pub words: &'static str,
    pub sign: u16,
    pub least: f32,
    pub wide: f32,
    pub tall: f32,
}

const fn part(name: &'static str, words: &'static str, sign: u16, least: f32, wide: f32, tall: f32) -> Part {
    Part { name, words, sign, least, wide, tall }
}

/// The last ones, from "todo" on, are cards: a sign, a name, and what it says now.
pub const PARTS: [Part; 28] = [
    part("music", "Music player", 0xE8D6, 224., 380., 68.),
    part("switches", "Settings", 0xE713, 224., 380., 302.),
    part("calendar", "Calendar", 0xE787, 224., 256., 170.),
    part("notes", "Notifications", 0xEA8F, 224., 256., 68.),
    part("weather", "Weather", 0xE706, 140., 140., 90.),
    part("moon", "Moon", 0xE708, 140., 140., 130.),
    part("screen", "Screen time", 0xE7F4, 140., 140., 66.),
    part("chip", "Processor", 0xE950, 160., 188., 72.),
    part("memory", "Memory", 0xEEA0, 160., 188., 72.),
    part("graphics", "Graphics", 0xF211, 160., 188., 72.),
    part("lines", "Disk and network", 0xE9D9, 140., 188., 72.),
    part("timer", "Timer", 0xE916, 224., 256., 68.),
    part("todo", "To do", 0xE73A, 160., 188., 56.),
    part("prayer", "Prayer times", 0xE823, 160., 188., 56.),
    part("sun", "Sun", 0xE706, 160., 188., 56.),
    part("world", "World clock", 0xE774, 160., 188., 56.),
    part("rate", "Currency", 0xE8C7, 160., 188., 56.),
    part("hijri", "Hijri date", 0xE787, 160., 188., 56.),
    part("year", "Day progress", 0xE9D9, 160., 188., 56.),
    part("battery", "Battery", 0xE83F, 160., 188., 56.),
    part("disk", "Storage", 0xEDA2, 160., 188., 56.),
    part("network", "Network speed", 0xE968, 160., 188., 56.),
    part("uptime", "Uptime", 0xE823, 160., 188., 56.),
    part("ping", "Ping", 0xEC05, 160., 188., 56.),
    part("address", "IP address", 0xE774, 160., 188., 56.),
    part("bin", "Recycle Bin", 0xE74D, 160., 188., 56.),
    part("keyboard", "Keyboard language", 0xE765, 160., 188., 56.),
    part("desktops", "Virtual desktops", 0xE7C4, 160., 188., 56.),
];

pub fn number(name: &str) -> Option<usize> {
    PARTS.iter().position(|p| p.name == name)
}

/// As it comes.
pub const USUAL: &str = "music+switches|calendar+notes|weather+moon+screen/chip+memory+graphics+lines";

const TALL: f32 = 456.;
pub const MIDDLE: f32 = 256.;
/// What the clock with its date takes at the top of the middle column.
const HEAD: f32 = 106.;
/// From the rim to what stands nearest to it, the same on all four sides.
const EDGE: f32 = 24.;
/// What the person set instead, and how much of the usual room is between the columns.
static OWN: [std::sync::atomic::AtomicU32; 2] = [const { std::sync::atomic::AtomicU32::new(0) }; 2];

pub fn fits(edge: f32, between: f32) {
    [edge, between].iter().zip(&OWN).for_each(|(v, own)| own.store(v.to_bits(), std::sync::atomic::Ordering::Relaxed));
}

fn own(which: usize, usual: f32) -> f32 {
    let v = f32::from_bits(OWN[which].load(std::sync::atomic::Ordering::Relaxed));
    if v > 0. { v } else { usual }
}

pub fn edge() -> f32 {
    own(0, EDGE)
}

/// How tall the board is: what stands on it needs the same height whatever the padding.
pub fn tall() -> f32 {
    TALL + 2. * (edge() - EDGE)
}
/// Between the middle and what stands beside it, between two columns, and the least of both.
const BESIDE: f32 = 60.;
const BETWEEN: f32 = 52.;
const LEAST: f32 = 28.;
/// Between two parts: at least this, and at most.
const NEAR: f32 = 16.;
const FAR: f32 = 64.;

/// The columns as numbers into `PARTS`, in the order they are read.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Board {
    pub left: Vec<Vec<usize>>,
    pub middle: Vec<usize>,
    pub right: Vec<Vec<usize>>,
}

/// Where a part would go: the side (0 left, 1 middle, 2 right), the column, whether it is a new one, and the place in it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Spot {
    pub side: usize,
    pub column: usize,
    pub fresh: bool,
    pub at: usize,
}

/// A part, and its left, top, width and height on the board.
pub type Place = (usize, [f32; 4]);

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Laid {
    pub wide: f32,
    pub places: Vec<Place>,
    /// Side, column, its left and its right.
    pub columns: Vec<(usize, usize, f32, f32)>,
}

fn heights(parts: &[usize]) -> f32 {
    parts.iter().map(|&p| PARTS[p].tall).sum()
}

fn room(side: usize) -> f32 {
    TALL - 2. * EDGE - if side == 1 { HEAD } else { 0. }
}

/// Whether these can stand under one another.
fn holds(parts: &[usize], side: usize) -> bool {
    heights(parts) + NEAR * parts.len().saturating_sub(1) as f32 <= room(side)
}

impl Board {
    /// Unknown names are passed over and none is there twice, so any text gives a board.
    pub fn read(text: &str) -> Board {
        let mut seen = Vec::new();
        let mut column = |text: &str| {
            let parts: Vec<usize> = text.split('+').filter_map(|n| number(n.trim())).collect();
            parts.into_iter().filter(|p| !seen.contains(p) && { seen.push(*p); true }).collect::<Vec<_>>()
        };
        let sides: Vec<&str> = text.split('|').collect();
        let mut side = |n: usize| sides.get(n).unwrap_or(&"").split('/').map(&mut column).filter(|c| !c.is_empty()).collect::<Vec<_>>();
        let (left, middle, right) = (side(0), side(1), side(2));
        Board { left, middle: middle.into_iter().flatten().collect(), right }
    }

    pub fn text(&self) -> String {
        let column = |c: &Vec<usize>| c.iter().map(|&p| PARTS[p].name).collect::<Vec<_>>().join("+");
        let side = |s: &Vec<Vec<usize>>| s.iter().map(column).collect::<Vec<_>>().join("/");
        format!("{}|{}|{}", side(&self.left), column(&self.middle), side(&self.right))
    }

    pub fn has(&self, part: usize) -> bool {
        self.left.iter().chain(&self.right).chain([&self.middle]).any(|c| c.contains(&part))
    }

    pub fn without(&self, part: usize) -> Board {
        let clear = |s: &Vec<Vec<usize>>| s.iter().map(|c| c.iter().copied().filter(|p| *p != part).collect::<Vec<_>>()).filter(|c: &Vec<usize>| !c.is_empty()).collect();
        Board { left: clear(&self.left), middle: self.middle.iter().copied().filter(|p| *p != part).collect(), right: clear(&self.right) }
    }

    /// Only what this PC has.
    pub fn only(&self, there: impl Fn(usize) -> bool) -> Board {
        (0..PARTS.len()).filter(|p| !there(*p)).fold(self.clone(), |b, p| b.without(p))
    }

    fn side(&self, side: usize) -> &Vec<Vec<usize>> {
        if side == 0 { &self.left } else { &self.right }
    }

    /// The board with a part more, or `None` when there is no room for it there.
    pub fn with(&self, part: usize, spot: Spot, most: f32) -> Option<Board> {
        let mut b = self.clone();
        let column = match (spot.side, spot.fresh) {
            (1, _) => &mut b.middle,
            (side, fresh) => {
                let side = if side == 0 { &mut b.left } else { &mut b.right };
                if fresh {
                    side.insert(spot.column.min(side.len()), Vec::new());
                }
                let last = side.len().checked_sub(1)?;
                &mut side[spot.column.min(last)]
            }
        };
        column.insert(spot.at.min(column.len()), part);
        (holds(column, spot.side) && b.least() <= most).then_some(b)
    }

    /// The first place that has room for one more: at the foot of a column, else in a column of its own.
    pub fn somewhere(&self, part: usize, most: f32) -> Option<Board> {
        let (l, r) = (self.left.len(), self.right.len());
        let old = (0..r).rev().map(|c| (2, c, false)).chain((0..l).map(|c| (0, c, false))).chain([(1, 0, false)]);
        let fresh = if self.least_of(0) < self.least_of(2) { [(0, 0, true), (2, r, true)] } else { [(2, r, true), (0, 0, true)] };
        old.chain(fresh).find_map(|(side, column, fresh)| self.with(part, Spot { side, column, fresh, at: usize::MAX }, most))
    }

    /// All that is on it, as it is read: column by column, each from the top down.
    pub fn parts(&self) -> Vec<usize> {
        self.left.iter().chain([&self.middle]).chain(&self.right).flatten().copied().collect()
    }

    /// The board with one part in the place of another, which steps aside. `None`: neither that nor a swap has room.
    pub fn moved(&self, part: usize, onto: usize, most: f32) -> Option<Board> {
        let spot_of = |b: &Board, part: usize| {
            let find = |side: usize, all: &[Vec<usize>]| all.iter().enumerate().find_map(|(column, c)| c.iter().position(|p| *p == part).map(|at| Spot { side, column, fresh: false, at }));
            find(0, &b.left).or_else(|| find(1, std::slice::from_ref(&b.middle))).or_else(|| find(2, &b.right))
        };
        let all = self.parts();
        let down = all.iter().position(|p| *p == part)? < all.iter().position(|p| *p == onto)?;
        let without = self.without(part);
        let spot = spot_of(&without, onto)?;
        without.with(part, Spot { at: spot.at + down as usize, ..spot }, most).or_else(|| {
            let mut b = self.clone();
            let swap = |c: &mut Vec<usize>| c.iter_mut().for_each(|p| *p = if *p == part { onto } else if *p == onto { part } else { *p });
            b.left.iter_mut().chain([&mut b.middle]).chain(b.right.iter_mut()).for_each(swap);
            let sound = b.left.iter().all(|c| holds(c, 0)) && holds(&b.middle, 1) && b.right.iter().all(|c| holds(c, 2)) && b.least() <= most;
            sound.then_some(b)
        })
    }

    fn least_of(&self, side: usize) -> f32 {
        self.side(side).iter().map(|c| c.iter().map(|&p| PARTS[p].least).fold(0., f32::max) + LEAST).sum::<f32>()
    }

    /// The narrowest this board can be.
    fn least(&self) -> f32 {
        MIDDLE + 2. * (self.least_of(0).max(self.least_of(2)) + edge())
    }

    /// Where everything stands on a board of at most this width. On a narrow screen what stands next to the middle
    /// steps aside, column by column.
    pub fn lay(&self, most: f32) -> Laid {
        let mut board = self.clone();
        while board.least() > most {
            if board.least_of(0) > board.least_of(2) { _ = board.left.pop() } else { _ = board.right.remove(0) }
        }
        // As wide as they like, or as much less as it takes: the gaps and the columns give way together.
        let likes = |side: usize, k: f32| -> (Vec<f32>, f32, f32, f32) {
            let columns: Vec<f32> = board.side(side).iter().map(|c| {
                let (least, wide) = c.iter().fold((0f32, 0f32), |a, &p| (a.0.max(PARTS[p].least), a.1.max(PARTS[p].wide)));
                least + (wide - least) * k
            }).collect();
            let (beside, between, pad) = (LEAST + (BESIDE * own(1, 1.) - LEAST).max(0.) * k, LEAST + (BETWEEN * own(1, 1.) - LEAST).max(0.) * k, edge());
            let gaps = if columns.is_empty() { 0. } else { beside + between * (columns.len() - 1) as f32 };
            let all = columns.iter().sum::<f32>() + gaps;
            (columns, all, between, pad)
        };
        let whole = |k: f32| MIDDLE + 2. * (likes(0, k).1.max(likes(2, k).1) + edge());
        let mut k = 1.;
        while k > 0. && whole(k) > most {
            k = f32::max(k - 0.02, 0.);
        }
        let wide = whole(k).round();
        let mut laid = Laid { wide, ..Default::default() };
        let from = (wide - MIDDLE) / 2.;
        let mut stand = |side: usize, n: usize, parts: &[usize], l: f32, w: f32| {
            laid.columns.push((side, n, l, l + w));
            let top = edge() + if side == 1 { HEAD } else { 0. };
            let gap = if parts.len() < 2 { 0. } else { ((room(side) - heights(parts)) / (parts.len() - 1) as f32).min(FAR) };
            let mut y = top;
            for &p in parts {
                laid.places.push((p, [l, y, w, PARTS[p].tall]));
                y += PARTS[p].tall + gap;
            }
        };
        stand(1, 0, &board.middle, from, MIDDLE);
        for side in [0, 2] {
            let (columns, all, between, pad) = likes(side, k);
            // What the other side needs more goes to the columns first, up to what they like, and the rest between them.
            let mut spare = from - pad - all;
            let likes: Vec<f32> = board.side(side).iter().map(|c| c.iter().map(|&p| PARTS[p].wide).fold(0., f32::max)).collect();
            let lacks: f32 = likes.iter().zip(&columns).map(|(a, b)| a - b).sum();
            let more = if lacks > 0. { (spare / lacks).clamp(0., 1.) } else { 0. };
            // Both sides end the same way from the rim: what is left makes the columns a little wider still, and only
            // then the room between them.
            spare -= lacks * more;
            let wider = (spare / columns.len().max(1) as f32).clamp(0., 60.);
            let columns: Vec<f32> = likes.iter().zip(&columns).map(|(a, b)| b + (a - b) * more + wider).collect();
            let all = all + lacks * more + wider * columns.len() as f32;
            spare = (spare - wider * columns.len() as f32) / columns.len().max(1) as f32;
            let mut x = if side == 0 { pad } else { from + MIDDLE + all - columns.iter().sum::<f32>() - between * columns.len().saturating_sub(1) as f32 + spare };
            for (n, w) in columns.iter().enumerate() {
                stand(side, n, &board.side(side)[n], x, *w);
                x += w + between + spare;
            }
        }
        laid
    }

    /// Where a part goes that is held over this place; `laid` is the board without it.
    pub fn spot(&self, laid: &Laid, part: usize, x: f32, y: f32) -> Spot {
        let mut columns = laid.columns.clone();
        columns.sort_by(|a, b| a.2.total_cmp(&b.2));
        let at = |side: usize, column: usize| {
            let parts = if side == 1 { &self.middle } else { &self.side(side)[column] };
            parts.iter().filter(|p| laid.places.iter().any(|(q, r)| q == *p && r[1] + r[3] / 2. < y)).count()
        };
        // Over a column, or nearer to it than to the middle of the gap beside it.
        const OWN: f32 = 16.;
        if let Some(c) = columns.iter().find(|c| x >= c.2 - OWN && x < c.3 + OWN) {
            return Spot { side: c.0, column: c.1, fresh: false, at: at(c.0, c.1) };
        }
        _ = part;
        // Between two of them, or outside: a column of its own.
        let after = columns.iter().rposition(|c| c.3 <= x);
        match after.map(|n| columns[n]) {
            None => Spot { side: 0, column: 0, fresh: true, at: 0 },
            Some((0, n, ..)) => Spot { side: 0, column: n + 1, fresh: true, at: 0 },
            Some((1, ..)) => Spot { side: 2, column: 0, fresh: true, at: 0 },
            Some((_, n, ..)) => Spot { side: 2, column: n + 1, fresh: true, at: 0 },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sound(b: &Board, most: f32) {
        let laid = b.lay(most);
        assert!(laid.wide <= most, "{} > {most}", laid.wide);
        for (n, (p, a)) in laid.places.iter().enumerate() {
            assert!(a[0] >= 19. && a[0] + a[2] <= laid.wide - 19., "{} beside the board {a:?} of {}", PARTS[*p].name, laid.wide);
            assert!(a[1] >= EDGE && a[1] + a[3] <= TALL - EDGE + 0.1, "{} below the board {a:?}", PARTS[*p].name);
            for (q, b) in &laid.places[..n] {
                assert!(a[0] + a[2] <= b[0] || b[0] + b[2] <= a[0] || a[1] + a[3] <= b[1] || b[1] + b[3] <= a[1], "{} on {}", PARTS[*p].name, PARTS[*q].name);
            }
        }
    }

    #[test]
    fn as_it_comes() {
        let b = Board::read(USUAL);
        assert_eq!(b.text(), USUAL);
        let laid = b.lay(1440.);
        assert_eq!(laid.wide, 1184.);
        let of = |n: &str| laid.places.iter().find(|p| p.0 == number(n).unwrap()).unwrap().1;
        assert_eq!(of("music"), [24., 24., 380., 68.]);
        assert_eq!(of("calendar")[0], 464.);
        assert_eq!(of("weather")[0], 780.);
        assert_eq!(of("chip")[0], 972.);
        for most in [1440., 1200., 976., 800., 640.] {
            sound(&b, most);
        }
    }

    /// Where the other side needs the room, the switches still take what is free: their names and arrows need it.
    #[test]
    fn the_switches_use_what_is_free() {
        for (text, most) in [(USUAL, 1060.), (USUAL, 1016.), ("music+switches|calendar+notes|weather+moon/chip+memory/graphics+lines", 1440.)] {
            let b = Board::read(text);
            sound(&b, most);
            let w = b.lay(most).places.iter().find(|p| p.0 == 1).unwrap().1[2];
            assert!(w >= 310., "{w} at {most}");
        }
    }

    #[test]
    fn anything_can_go_anywhere_and_never_overlaps() {
        let mut seed = 7u32;
        let mut next = |n: usize| { seed = seed.wrapping_mul(1664525).wrapping_add(1013904223); (seed >> 8) as usize % n };
        for most in [1440., 1200., 976., 760.] {
            let mut b = Board::read(USUAL).only(|_| true);
            let mut moved = 0;
            for _ in 0..4000 {
                let p = next(PARTS.len());
                let rest = b.without(p);
                assert!(!rest.has(p));
                let laid = rest.lay(most);
                let spot = rest.spot(&laid, p, next(laid.wide as usize + 80) as f32 - 40., next(TALL as usize) as f32);
                if let Some(new) = rest.with(p, spot, most) {
                    assert!(new.has(p) && new.without(p) == rest);
                    assert_eq!(Board::read(&new.text()), new);
                    sound(&new, most);
                    b = new;
                    moved += 1;
                } else if next(3) == 0 {
                    b = rest;
                    sound(&b, most);
                }
            }
            assert!(moved > 300, "{moved}");
        }
    }

    #[test]
    fn any_part_takes_the_place_of_any_other() {
        for text in [USUAL, "weather+moon|calendar|music", "hijri+year/ping|notes|bin+disk+uptime"] {
            let b = Board::read(text);
            let all = b.parts();
            let mut done = 0;
            for &part in &all {
                for &onto in all.iter().filter(|p| **p != part) {
                    let Some(new) = b.moved(part, onto, 1240.) else { continue };
                    sound(&new, 1240.);
                    let (mut one, mut two) = (all.clone(), new.parts());
                    (one.sort(), two.sort());
                    assert_eq!(one, two);
                    assert_ne!(b, new);
                    done += 1;
                }
            }
            assert!(done > 4, "{text} {done}");
        }
    }

    #[test]
    fn odd_texts_give_a_board() {
        for text in ["", "|||", "music", "music+music|calendar/notes|nothing/moon", "|clock|"] {
            sound(&Board::read(text), 1200.);
        }
        assert_eq!(Board::read("music+music").left, vec![vec![0]]);
        assert!(Board::default().somewhere(1, 800.).is_some());
    }
}
