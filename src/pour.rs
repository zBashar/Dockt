//! The droplet: how one shape comes out of another as liquid does. While they are near, a neck joins them; it thins
//! as they part, and breaks. Song, search, volume and notifications all leave the notch this way and flow back into it.
//! Here are the motion (a spring that keeps its speed when it is sent elsewhere half way) and the outline of two
//! rounded shapes that run into each other.

/// Swing in seconds and how calm (1: no swinging over): the notch opens, closes, and a droplet pulls off.
pub const OPEN: (f32, f32) = (0.54, 0.86);
pub const SHUT: (f32, f32) = (0.44, 1.);
pub const PULL: (f32, f32) = (0.62, 0.5);
pub const SWELL: (f32, f32) = (0.34, 0.8);
/// How far apart two shapes may be and still be joined is half of this.
pub const NECK: f32 = 26.;

/// How strong the neck is of a droplet that is `out` this far. On its way out it holds on until it is a little further
/// than where it will rest, then breaks; coming back it is caught when it is near.
pub fn neck(out: f32, back: bool) -> f32 {
    let (from, to) = if back { (0.8, 0.98) } else { (0.92, 1.08) };
    NECK * soft(out, 0.08, 0.45) * (1. - soft(out, from, to))
}

/// Something on its way between 0 and 1.
#[derive(Clone, Copy, Default)]
pub struct Way {
    pub at: f32,
    pub speed: f32,
    stepped: u64,
}

thread_local! {
    /// How much faster than usual everything moves that is reckoned now (`pace`).
    static PACE: std::cell::Cell<f32> = const { std::cell::Cell::new(1.) };
}

/// What `run` reckons moves this much faster, or slower.
pub fn at_pace<R>(pace: f32, run: impl FnOnce() -> R) -> R {
    let was = PACE.replace(pace);
    let out = run();
    PACE.set(was);
    out
}

impl Way {
    /// Resting here.
    pub fn rest(at: f32) -> Way {
        Way { at, ..Default::default() }
    }

    /// One step towards `aim`. True: it still moves.
    pub fn step(&mut self, now: u64, aim: f32, (swing, calm): (f32, f32)) -> bool {
        let passed = now.saturating_sub(std::mem::replace(&mut self.stepped, now));
        // It lay still until now: the time since then is not part of the way, or it would begin with a jump.
        let passed = if passed > 100 { 8 } else { passed.min(40) };
        if self.rests(aim) {
            (self.at, self.speed) = (aim, 0.);
            return false;
        }
        let w = std::f32::consts::TAU / swing / 1000. * PACE.get();
        for _ in 0..passed {
            self.speed += (aim - self.at) * w * w - 2. * calm * w * self.speed;
            self.at += self.speed;
        }
        true
    }

    /// Goes where the hand goes, and takes up its speed, so that it goes on from there when it is let go.
    pub fn follow(&mut self, now: u64, to: f32) {
        let passed = now.saturating_sub(self.stepped).clamp(1, 40) as f32;
        let speed = (to - self.at) / passed;
        self.speed += (speed.clamp(-0.02, 0.02) - self.speed) * (passed / 40.).min(1.);
        (self.at, self.stepped) = (to, now);
    }

    pub fn rests(&self, aim: f32) -> bool {
        (self.at - aim).abs() < 0.0012 && self.speed.abs() < 0.00002
    }
}

/// Soft at both ends: 0 before `from`, 1 after `to`.
pub fn soft(at: f32, from: f32, to: f32) -> f32 {
    let t = ((at - from) / (to - from)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// A rounded box: left, top, right, bottom, and its corners.
#[derive(Clone, Copy, Debug)]
pub struct Blob {
    pub l: f32,
    pub t: f32,
    pub r: f32,
    pub b: f32,
    pub round: f32,
}

impl Blob {
    /// How far outside of it a place is; less than 0 inside.
    fn far(&self, x: f32, y: f32) -> f32 {
        let (hw, hh) = ((self.r - self.l) / 2., (self.b - self.t) / 2.);
        let round = self.round.min(hw).min(hh).max(0.);
        let (qx, qy) = ((x - (self.l + self.r) / 2.).abs() - hw + round, (y - (self.t + self.b) / 2.).abs() - hh + round);
        qx.max(0.).hypot(qy.max(0.)) + qx.max(qy).min(0.) - round
    }
}

/// How far outside both a place is, where they run into each other over `neck`.
fn both(a: &Blob, b: &Blob, neck: f32, x: f32, y: f32) -> f32 {
    let (p, q) = (a.far(x, y), b.far(x, y));
    if neck < 0.01 {
        return p.min(q);
    }
    let h = (neck - (p - q).abs()).max(0.) / neck;
    p.min(q) - h * h * neck * 0.25
}

/// What `outline` gives: closed shapes, and the open lines along the neck alone, for the light on its rim.
#[derive(Default)]
pub struct Outline {
    pub shapes: Vec<Vec<(f32, f32)>>,
    pub necks: Vec<Vec<(f32, f32)>>,
}

/// The outline of two shapes that stand on one line, beside each other or (`down`) one under the other, and run into
/// each other over `neck`.
pub fn outline(a: &Blob, b: &Blob, neck: f32, down: bool) -> Outline {
    // Worked out lying down: along the line both stand on, how far out the edge is on either side.
    let turn = |s: &Blob| if down { Blob { l: s.t, t: s.l, r: s.b, b: s.r, round: s.round } } else { *s };
    let (a, b) = (turn(a), turn(b));
    let mid = (b.t + b.b) / 2.;
    let most = ((a.b - a.t) / 2.).max((b.b - b.t) / 2.);
    let edge = |x: f32| {
        if both(&a, &b, neck, x, mid) >= 0. {
            return 0.;
        }
        let (mut low, mut high) = (0., most);
        if both(&a, &b, neck, x, mid + high) < 0. {
            return most;
        }
        for _ in 0..13 {
            let half = (low + high) / 2.;
            if both(&a, &b, neck, x, mid + half) < 0. { low = half } else { high = half }
        }
        (low + high) / 2.
    };
    let (from, to) = (a.l.min(b.l), a.r.max(b.r));
    let mut spots = vec![from];
    let ends = [a.l, a.r, b.l, b.r];
    let mut x = from;
    while x < to {
        // Close to an end the edge turns quickly: small steps there.
        let near = ends.iter().map(|e| (e - x).abs()).fold(f32::MAX, f32::min);
        x += if near < 1.5 { 0.12 } else if near < 8. { 0.4 } else { 1. };
        spots.push(x.min(to));
    }
    let place = |x: f32, y: f32| if down { (y, x) } else { (x, y) };
    let mut out = Outline::default();
    let mut run: Vec<(f32, f32)> = Vec::new();
    let mut close = |run: &mut Vec<(f32, f32)>| {
        if run.len() > 2 {
            let mut shape: Vec<(f32, f32)> = run.iter().map(|&(x, h)| place(x, mid - h)).collect();
            shape.extend(run.iter().rev().map(|&(x, h)| place(x, mid + h)));
            out.shapes.push(shape);
            // The neck: what neither of the two has by itself.
            for side in [-1., 1.] {
                let mut line = Vec::new();
                for &(x, h) in run.iter() {
                    // Where it is as thick as the shapes themselves, their own edge runs on.
                    if h < most - 0.4 && a.far(x, mid + h).min(b.far(x, mid + h)) > 0.05 {
                        line.push(place(x, mid + side * h));
                    } else if line.len() > 1 {
                        out.necks.push(std::mem::take(&mut line));
                    } else {
                        line.clear();
                    }
                }
                if line.len() > 1 {
                    out.necks.push(line);
                }
            }
        }
        run.clear();
    };
    for x in spots {
        let h = edge(x);
        if h > 0. { run.push((x, h)) } else { close(&mut run) }
    }
    close(&mut run);
    out
}

/// A thing that pours down out of the notch: what it is like when `way` of it is out. The body, and how strong the
/// neck is. `from` is the notch, `whole` where it ends up.
pub fn body(from: &Blob, whole: &Blob, way: f32) -> (Blob, f32) {
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let mid = mix((from.l + from.r) / 2., (whole.l + whole.r) / 2., way);
    // First a drop comes out, then it widens; its top leaves the notch last.
    let half = mix(((from.r - from.l) / 2. - 4.).min(24.), (whole.r - whole.l) / 2., way * way.abs());
    let b = mix(from.b - 3., whole.b, way);
    let t = mix(from.t + 6., whole.t, soft(way, 0., 0.7)).min(b - 8.);
    let round = whole.round.max(16.).min((b - t) / 2.).min(half);
    let round = if way > 0.9 { mix(round, whole.round.min((b - t) / 2.), (way - 0.9) * 10.) } else { round };
    (Blob { l: mid - half, t, r: mid + half, b, round }, NECK * (1. - soft(way, 0.62, 0.86)))
}

/// How much of what is on a surface is there when `way` of the surface is: the things come one after another, and go
/// all before the surface does.
pub fn there(way: f32, place: usize) -> f32 {
    let from = 0.5 + 0.045 * place.min(5) as f32;
    soft(way, from, from + 0.27)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pill(l: f32, r: f32) -> Blob {
        Blob { l, t: 0., r, b: 32., round: 16. }
    }

    #[test]
    fn near_shapes_are_one_and_far_ones_two() {
        let clock = pill(100., 200.);
        assert_eq!(outline(&clock, &pill(20., 92.), NECK, false).shapes.len(), 1);
        assert_eq!(outline(&clock, &pill(20., 80.), NECK, false).shapes.len(), 2);
        assert_eq!(outline(&clock, &pill(20., 92.), 0., false).shapes.len(), 2);
        assert!(!outline(&clock, &pill(20., 92.), NECK, false).necks.is_empty());
    }

    #[test]
    fn the_edge_never_leaves_the_height_of_the_notch() {
        for gap in -30..14 {
            for shape in outline(&pill(100., 200.), &pill(20., 100. - gap as f32), NECK, false).shapes {
                assert!(shape.iter().all(|p| p.1 >= -0.01 && p.1 <= 32.01));
            }
        }
    }

    #[test]
    fn a_spring_turned_half_way_never_jumps() {
        let mut way = Way::default();
        let (mut now, mut most, mut was) = (1000, 0f32, 0f32);
        way.step(now, 0., OPEN);
        for n in 0..200 {
            now += 8;
            way.step(now, if n < 18 { 1. } else { 0. }, if n < 18 { OPEN } else { SHUT });
            most = most.max((way.at - was).abs());
            was = way.at;
        }
        assert!(most < 0.08, "{most}");
        assert_eq!(way.at, 0.);
    }

    #[test]
    fn it_begins_inside_the_notch_and_ends_in_its_place() {
        let whole = Blob { l: -200., t: 42., r: 400., b: 500., round: 22. };
        let (first, _) = body(&pill(60., 140.), &whole, 0.);
        assert!(first.l > 60. && first.r < 140. && first.t > 0. && first.b < 32.);
        let (last, neck) = body(&pill(60., 140.), &whole, 1.);
        assert!((last.l + 200.).abs() < 0.01 && (last.t - 42.).abs() < 0.01 && (last.b - 500.).abs() < 0.01 && neck < 0.01, "{last:?} {neck}");
    }
}
