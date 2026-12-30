//! What a person can set about the dock and the notch in numbers: sizes, padding, gaps, corners. Kept here so that a
//! slider changes them at once; `Settings` keeps them for good.
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};

pub const SIZE: usize = 0;
pub const GAP: usize = 1;
pub const PAD: usize = 2;
pub const EDGE: usize = 3;
pub const ROUND: usize = 4;
pub const GROW: usize = 5;
pub const LINES: usize = 6;
pub const DOT: usize = 7;
pub const HIGH: usize = 8;
pub const WIDE: usize = 9;
pub const TOP: usize = 10;
pub const NOTCH_ROUND: usize = 11;
pub const TEXT: usize = 12;
pub const OPEN_PAD: usize = 13;
pub const OPEN_GAP: usize = 14;
pub const HIDE: usize = 15;
pub const ALL: usize = 16;

/// The words of a slider, what it counts in, and its least, its most and its usual value. -1: as the style has it.
pub struct Fit {
    pub words: &'static str,
    pub unit: &'static str,
    pub least: i32,
    pub most: i32,
    pub usual: i32,
}

const fn fit(words: &'static str, unit: &'static str, least: i32, most: i32, usual: i32) -> Fit {
    Fit { words, unit, least, most, usual }
}

pub const FITS: [Fit; ALL] = [
    fit("Icon size", "px", 28, 96, 46),
    fit("Space between icons", "px", 0, 32, 8),
    fit("Padding", "px", 4, 28, 9),
    fit("Distance from the edge", "px", 0, 40, 8),
    fit("Corner roundness", "%", 0, 100, -1),
    fit("Magnify on hover", "%", 100, 220, 160),
    fit("Divider", "", 0, 1, 1),
    fit("Dot under open apps", "", 0, 2, 0),
    fit("Height", "px", 26, 48, crate::kit::NOTCH_HIGH as i32),
    fit("Extra width", "px", 0, 200, 0),
    fit("Distance from the top", "px", 0, 24, crate::kit::NOTCH_GAP as i32),
    fit("Corner roundness", "%", 0, 100, 100),
    fit("Clock size", "%", 80, 150, 100),
    fit("Padding when open", "px", 14, 48, 24),
    fit("Space between columns", "%", 50, 160, 100),
    fit("Auto-hide", "", 0, 1, 0),
];

static NOW: [AtomicI32; ALL] = {
    let mut all = [const { AtomicI32::new(0) }; ALL];
    let mut n = 0;
    while n < ALL {
        all[n] = AtomicI32::new(FITS[n].usual);
        n += 1;
    }
    all
};

pub fn get(which: usize) -> i32 {
    NOW[which].load(Relaxed)
}

/// A slider moves: shown at once, kept only by the settings.
pub fn put(which: usize, value: i32) {
    NOW[which].store(value, Relaxed);
    crate::board::fits(get(OPEN_PAD) as f32, get(OPEN_GAP) as f32 / 100.);
}

pub fn set(all: [i32; ALL]) {
    all.into_iter().enumerate().for_each(|(n, v)| put(n, v));
}

pub fn px(which: usize) -> f32 {
    get(which) as f32
}

// ---- the notch at rest

/// How far under the edge of the screen it stands, and how tall it is.
pub fn top() -> f32 {
    px(TOP)
}

pub fn high() -> f32 {
    px(HIGH)
}

/// The strip that is kept free for it: as much air under the pill as over it.
pub fn strip() -> f32 {
    high() + 2. * top()
}

/// The cover in it: as far from its rim at the end as above and below.
pub fn cover() -> f32 {
    high() - 12.
}

/// How large the figures of its clock are.
pub fn figures() -> f32 {
    (15. * px(TEXT) / 100.).min(high() * 0.62)
}

pub fn round() -> f32 {
    high() / 2. * px(NOTCH_ROUND) / 100.
}

pub fn hides() -> bool {
    get(HIDE) == 1
}
