//! The rules everything is drawn and moved by, in one place, so that the bar, the panels, the search and the window
//! switcher are one thing and not each tuned by itself. Sizes are in units that Windows scales with the screen,
//! times in thousandths of a second.

/// Corners, one family: each step inward is about half the one outside it.
pub const PANEL: f32 = 22.;
pub const CARD: f32 = 12.;
pub const ROW: f32 = 8.;
pub const CHIP: f32 = 4.;

/// Room: between islands and between cards, inside a panel, inside a card.
pub const GAP: f32 = 8.;
pub const PAD: f32 = 16.;
pub const CARD_PAD: f32 = 12.;

/// How much of the text colour the second line and the labels have.
pub const SECOND: f32 = 0.6;
pub const LABEL: f32 = 0.4;

/// A surface grows out of where it comes from, then what is on it comes, then all of it settles.
pub const GROW: f32 = 210.;
pub const CONTENT: f32 = 170.;
pub const SETTLE: f32 = 250.;
/// Going away is the same way back, and quicker.
pub const LEAVE: f32 = 200.;
/// Things in a row come one after another, this far apart.
pub const AFTER: f32 = 28.;
/// The frame or ground of what is chosen slides to the next in about this time.
pub const SLIDE: f32 = 100.;

/// Quick first, soft at the end: the one curve for everything. 0 at the start, 1 at rest.
/// The corner of a thing that sits inside something round: the outer corner less the room between the two, so that
/// both curves run side by side. Never below a small corner of its own, and square where the outer one is square.
pub fn inner(outer: f32, gap: f32) -> f32 {
    if outer <= 0. { 0. } else { (outer - gap).max(2.) }
}

pub fn ease(part: f32) -> f32 {
    let left = 1. - part.clamp(0., 1.);
    1. - left * left * left
}

/// How far a surface has grown, `since` its start: 0 to 1.
pub fn grown(since: u64) -> f32 {
    if still() {
        return 1.;
    }
    ease(since as f32 / GROW)
}

thread_local! {
    static WHOLE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The picture that is being drawn now is moved as a whole by Windows' compositor: what is on it comes with it, and is
/// drawn once instead of again for every step.
pub fn whole(on: bool) {
    WHOLE.set(on);
}

/// How much of what is on a surface is there, `since` the surface began to grow: it starts when the surface is half
/// grown. `place` counts things from the top, so that they come one after another.
pub fn content(since: u64, place: usize) -> f32 {
    if still() {
        // Only a short fade is left, all of it at once.
        return ease(since as f32 / CONTENT);
    }
    if WHOLE.get() {
        return 1.;
    }
    // What is on it comes with it, not after it: the first thing at once, the next ones close behind.
    ease((since as f32 - place as f32 * AFTER) / CONTENT)
}

/// A small way still to go while everything settles, `since` the start: from 1 to 0, soft, without a bounce.
pub fn settling(since: u64) -> f32 {
    if still() {
        return 0.;
    }
    let part = (since as f32 / (GROW + SETTLE)).clamp(0., 1.);
    (1. - part) * (1. - part) * (1. - part)
}

/// One step of something that follows its aim (a chosen frame, a size): where it is after `passed` thousandths.
pub fn follow(at: f32, aim: f32, passed: f32) -> f32 {
    if still() {
        return aim;
    }
    at + (aim - at) * (1. - (-passed / (SLIDE / 3.)).exp())
}

/// One step of something on its way to a place that may change while it goes: soft at the start and at the end, and it
/// keeps its speed when it is sent somewhere else half way. Where it is and how fast, after `passed` thousandths.
pub fn glide(at: f32, speed: f32, aim: f32, passed: f32) -> (f32, f32) {
    const PULL: f32 = 0.0175;
    let far = at - aim;
    let turn = (speed + PULL * far) * passed;
    let left = (-PULL * passed).exp();
    (aim + (far + turn) * left, (speed - PULL * turn) * left)
}

#[test]
fn a_glide_arrives_and_turns_without_a_jump() {
    let (mut at, mut speed, mut most) = (0., 0., 0f32);
    for n in 0..60 {
        let was = at;
        // Sent back half way.
        (at, speed) = glide(at, speed, if n < 8 { 500. } else { 100. }, 8.);
        most = most.max((at - was).abs());
    }
    assert!((at - 100.).abs() < 2. && speed.abs() < 0.03, "{at} {speed}");
    assert!(most < 32., "{most}");
}

/// Whether the person switched the animations of Dockt off: then nothing moves or grows, only short fades stay.
/// What Windows is set to does not count: many keep its own animations off and still want these.
/// Read from the settings every two seconds at most.
pub fn still() -> bool {
    use std::sync::atomic::{AtomicU64, Ordering};
    static KNOWN: AtomicU64 = AtomicU64::new(0);
    let now = crate::base::ticks();
    let known = KNOWN.load(Ordering::Relaxed);
    if known != 0 && now.saturating_sub(known >> 1) < 2000 {
        return known & 1 == 1;
    }
    let still = !crate::settings::Settings::load().motion || crate::system::saves();
    KNOWN.store(now.max(1) << 1 | still as u64, Ordering::Relaxed);
    still
}

/// How much of a surface is still there, `since` it began to go: 1 to 0. It starts slowly and then hurries back
/// into the thing it came from, so that the eye can follow where it goes.
pub fn left(since: u64) -> f32 {
    if still() {
        return 1. - ease(since as f32 / (LEAVE * 0.5));
    }
    let part = (since as f32 / LEAVE).clamp(0., 1.);
    1. - part * part
}

/// How clearly a surface shows that has grown this far (0 to 1): solid long before it has its full size, so that
/// its growing is seen and not only a fade.
pub fn shown(grown: f32) -> f32 {
    (grown * 3.).clamp(0., 1.)
}
