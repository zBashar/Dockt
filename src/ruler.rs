//! For the tests only (DOCKT_RULER beside the test's own folder): what a window drew last, with its place, and how far
//! it all stands from the rim. So the room inside every panel, card and menu can be read off and compared, in every
//! style, and is not left to the eye. Nothing of this runs in a copy in use.
use crate::look::{Rect, rect};
use std::cell::RefCell;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// The body of a window: a panel, the notch, a menu.
    Ground,
    /// A card, a row, a button.
    Box,
    Words,
    Sign,
    Picture,
}

#[derive(Clone, Debug)]
pub struct Item {
    pub kind: Kind,
    pub r: Rect,
    pub round: f32,
    pub says: String,
}

thread_local! {
    static ALL: RefCell<Vec<Item>> = const { RefCell::new(Vec::new()) };
    /// What of a page that scrolls is seen: what goes beyond it is cut off and does not count.
    static VIEW: std::cell::Cell<Option<Rect>> = const { std::cell::Cell::new(None) };
}

pub fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("DOCKT_RULER").is_ok() && std::env::var("DOCKT_FOLDER").is_ok())
}

pub fn view(r: Option<Rect>) {
    VIEW.set(r);
}

pub fn note(kind: Kind, r: Rect, round: f32, says: impl FnOnce() -> String) {
    if on() && r.w() > 0.5 && r.h() > 0.5 && VIEW.get().is_none_or(|v| within(r, v)) {
        ALL.with(|a| a.borrow_mut().push(Item { kind, r, round, says: says() }));
    }
}

/// A picture begins: what was noted for the last one goes.
pub fn begin() {
    if on() {
        ALL.with(|a| a.borrow_mut().clear());
    }
}

/// The picture is there: written down under the name of its window.
pub fn done(window: &str) {
    if !on() {
        return;
    }
    let all = ALL.with(|a| std::mem::take(&mut *a.borrow_mut()));
    let mut out = String::new();
    for i in &all {
        out += &format!("{:?} {:.1} {:.1} {:.1} {:.1} round {:.1} {}\r\n", i.kind, i.r.l, i.r.t, i.r.r, i.r.b, i.round, i.says);
    }
    for (what, sides) in rooms(&all) {
        out += &format!("room {} {:.0}x{:.0} round {:.1}: left {:.1} top {:.1} right {:.1} bottom {:.1}\r\n", if what.kind == Kind::Ground { "ground" } else { "box" }, what.r.w(), what.r.h(), what.round, sides[0], sides[1], sides[2], sides[3]);
    }
    _ = std::fs::write(crate::base::join(&crate::settings::folder(), &format!("ruler-{window}.txt")), out);
}

fn within(a: Rect, b: Rect) -> bool {
    a.l >= b.l - 0.6 && a.t >= b.t - 0.6 && a.r <= b.r + 0.6 && a.b <= b.b + 0.6
}

/// Every body and box that holds something, with the room to what is nearest at its left, top, right and bottom. What
/// is as large as the box itself (its light, its line) does not count, nor what is cut off while a list scrolls.
pub fn rooms(all: &[Item]) -> Vec<(Item, [f32; 4])> {
    let mut out: Vec<(Item, [f32; 4])> = Vec::new();
    for (n, a) in all.iter().enumerate().filter(|(_, a)| matches!(a.kind, Kind::Ground | Kind::Box)) {
        let mut sides = [f32::MAX; 4];
        for (m, b) in all.iter().enumerate() {
            // The frame inside a glass frame and a hard shadow are part of the body.
            let own = if b.kind == Kind::Box { 16. } else { 8. };
            // A line along the rim or a scroll bar is not something that stands in the room.
            let same = b.kind == Kind::Box && (b.r.w() < 4.5 && b.r.h() > 40. || b.r.w() < 2.5 || b.r.h() < 2.5) || (b.r.w() > a.r.w() - own && b.r.h() > a.r.h() - own) || m == n;
            if same || !within(b.r, a.r) {
                continue;
            }
            for (side, gap) in sides.iter_mut().zip([b.r.l - a.r.l, b.r.t - a.r.t, a.r.r - b.r.r, a.r.b - b.r.b]) {
                *side = side.min(gap);
            }
        }
        if sides[0] < f32::MAX && !out.iter().any(|o| o.0.r == a.r) {
            out.push((a.clone(), sides));
        }
    }
    out
}

/// The place of a sign: its font draws it into a square of its size, in the middle of the room it is given.
pub fn square(r: Rect, size: f32) -> Rect {
    let (x, y) = ((r.l + r.r) / 2., (r.t + r.b) / 2.);
    rect(x - size / 2., y - size / 2., x + size / 2., y + size / 2.)
}
