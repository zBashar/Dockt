//! The rules everything is drawn and moved by, in one place, so that the bar, the panels, the search and the window
//! switcher are one thing and not each tuned by itself. Sizes are in units that Windows scales with the screen,
//! times in thousandths of a second.

/// Corners, one family: each step inward is about half the one outside it.
pub const PANEL: f32 = 22.;
pub const CARD: f32 = 12.;
pub const ROW: f32 = 8.;
pub const CHIP: f32 = 5.;

/// Room: between islands and between cards, inside a panel, inside a card.
pub const GAP: f32 = 8.;
pub const PAD: f32 = 18.;
pub const CARD_PAD: f32 = 12.;

/// How much of the text colour the second line and the labels have.
pub const SECOND: f32 = 0.6;
pub const LABEL: f32 = 0.4;

/// A surface grows out of where it comes from, then what is on it comes, then all of it settles.
pub const GROW: f32 = 130.;
pub const CONTENT: f32 = 120.;
pub const SETTLE: f32 = 250.;
/// Going away is the same way back, and quicker.
pub const LEAVE: f32 = 160.;
/// Things in a row come one after another, this far apart.
pub const AFTER: f32 = 45.;
/// The frame or ground of what is chosen slides to the next in about this time.
pub const SLIDE: f32 = 100.;

/// Quick first, soft at the end: the one curve for everything. 0 at the start, 1 at rest.
pub fn ease(part: f32) -> f32 {
    let left = 1. - part.clamp(0., 1.);
    1. - left * left * left
}

/// How far a surface has grown, `since` its start: 0 to 1.
pub fn grown(since: u64) -> f32 {
    ease(since as f32 / GROW)
}

/// How much of what is on a surface is there, `since` the surface began to grow: it starts when the surface is half
/// grown. `place` counts things from the top, so that they come one after another.
pub fn content(since: u64, place: usize) -> f32 {
    ease((since as f32 - GROW / 2. - place as f32 * AFTER) / CONTENT)
}

/// A small way still to go while everything settles, `since` the start: from 1 to 0, soft, without a bounce.
pub fn settling(since: u64) -> f32 {
    let part = (since as f32 / (GROW + SETTLE)).clamp(0., 1.);
    (1. - part) * (1. - part) * (1. - part)
}

/// One step of something that follows its aim (a chosen frame, a size): where it is after `passed` thousandths.
pub fn follow(at: f32, aim: f32, passed: f32) -> f32 {
    at + (aim - at) * (1. - (-passed / (SLIDE / 3.)).exp())
}
