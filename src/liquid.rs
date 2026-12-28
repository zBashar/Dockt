//! Draws a sheet of liquid glass from two pictures of what lies behind it, a sharp one and a soft one, that are made
//! once and kept while the sheet moves about over them. What it looks like is said in `lens.rs`, the same file in all the
//! programs of the kit; this is `lens::pane`, taken apart so that it keeps up with a panel that slides and grows.
use crate::kit::Tints;
use crate::lens;

/// A picture of a part of the screen, blue green red and one unused, and how many points of the screen one of it is.
#[derive(Clone, Copy)]
pub struct Ground<'a> {
    pub pixels: &'a [u8],
    pub wide: usize,
    pub tall: usize,
    pub by: (f32, f32),
}

impl Ground<'_> {
    /// The colour (red green blue) at a place given in points of the screen, evened out between the four nearest.
    fn at(&self, x: f32, y: f32) -> [f32; 3] {
        let (x, y) = ((x / self.by.0 - 0.5).clamp(0., self.wide as f32 - 1.), (y / self.by.1 - 0.5).clamp(0., self.tall as f32 - 1.));
        let (l, t) = (x as usize, y as usize);
        let (fx, fy) = (x - l as f32, y - t as f32);
        let (r, b) = ((l + 1).min(self.wide - 1), (t + 1).min(self.tall - 1));
        let point = |x: usize, y: usize| &self.pixels[(y * self.wide + x) * 4..(y * self.wide + x) * 4 + 3];
        let (a, b, c, d) = (point(l, t), point(r, t), point(l, b), point(r, b));
        let (wa, wb, wc, wd) = ((1. - fx) * (1. - fy), fx * (1. - fy), (1. - fx) * fy, fx * fy);
        [2, 1, 0].map(|i| a[i] as f32 * wa + b[i] as f32 * wb + c[i] as f32 * wc + d[i] as f32 * wd)
    }
}

/// What a pane is made over, and where the pane's upper left corner lies in it, in points of the screen.
#[derive(Clone, Copy)]
pub struct Under<'a> {
    pub sharp: Ground<'a>,
    pub soft: Ground<'a>,
    pub at: (f32, f32),
}

/// Points along the outline that `lens::edge` describes, from the upper left on, for a path. The middle is 0, 0.
pub fn outline(wide: f32, tall: f32, round: f32) -> Vec<(f32, f32)> {
    const STEPS: usize = 20;
    let half = (wide / 2.).min(tall / 2.);
    let deep = round.clamp(0., half) * (1. - std::f32::consts::FRAC_1_SQRT_2);
    let reach = (deep / 0.159_103_6).min(half);
    let square = if reach < half { 4. } else { (-1. / (1. - deep / reach.max(0.01)).log2()).clamp(2., 4.) };
    let (w, h) = (wide / 2. - reach, tall / 2. - reach);
    let mut all = Vec::with_capacity(4 * (STEPS + 1));
    for corner in 0..4 {
        for i in 0..=STEPS {
            let turn = i as f32 / STEPS as f32 * std::f32::consts::FRAC_PI_2;
            let (a, b) = (turn.cos().max(0.).powf(2. / square) * reach, turn.sin().max(0.).powf(2. / square) * reach);
            all.push(match corner {
                0 => (-w - a, -h - b),
                1 => (w + b, -h - a),
                2 => (w + a, h + b),
                _ => (-w - b, h + a),
            });
        }
    }
    all
}

/// The finished pane, with its outline: blue green red and how solid it is, already multiplied. `round` and the size are
/// in points of the screen, of which `scale` make a unit.
pub fn pane(under: &Under, wide: usize, tall: usize, round: f32, scale: f32, t: &Tints) -> Vec<u8> {
    let mut all = vec![0u8; wide * tall * 4];
    if wide == 0 || tall == 0 || under.sharp.pixels.is_empty() || under.soft.pixels.is_empty() {
        return all;
    }
    let veils = lens::veils(t);
    let smoke = [16, 8, 0].map(|by| (t.pane.rgb >> by & 255) as f32);
    let which = !t.dark as usize;
    let (glow, ring) = (lens::GLOW[which], lens::RING[which]);
    let (fw, fh, rim, line) = (wide as f32, tall as f32, lens::RIM * scale, scale.max(1.));
    let rows = |from: usize, part: &mut [u8]| {
        for (n, row) in part.chunks_exact_mut(wide * 4).enumerate() {
            let y = from + n;
            let more = lens::feather(y as f32 / fh, lens::SMOKE, 0., 0., lens::FALL, lens::STEEP);
            for (x, p) in row.chunks_exact_mut(4).enumerate() {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                // Most of a sheet is its clear middle: nothing to work out there.
                let inside = x.min(wide - 1 - x).min(y).min(tall - 1 - y) as f32;
                let (d, nx, ny) = if inside > rim + round { (-inside, 0., 0.) } else { lens::edge(px - fw / 2., py - fh / 2., fw, fh, round) };
                let solid = (0.5 - d).clamp(0., 1.);
                if solid <= 0. {
                    continue;
                }
                let deep = (-d).max(0.);
                let mut c = under.soft.at(under.at.0 + px, under.at.1 + py);
                let bright = (c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722).clamp(0., 255.);
                let low = veils[bright as usize];
                let mut veil = low + (veils[bright as usize + 1] - low) * bright.fract();
                if deep < rim {
                    let (much, near) = (lens::bend(deep, scale), 1. - deep / rim);
                    let (sx, sy) = (under.at.0 + px - nx * much, under.at.1 + py - ny * much);
                    let (bent, soft) = (under.sharp.at(sx, sy), under.soft.at(sx, sy));
                    let crisp = lens::CRISP * near * near * (3. - 2. * near);
                    c = [0, 1, 2].map(|i| soft[i] + (bent[i] - soft[i]) * crisp);
                    // No words stand on the bent edge: it may be clearer.
                    // Light glass stays as white there: a darker rim looks like a bevel.
                    veil *= if t.dark { 1. - 0.3 * near } else { 1. };
                }
                let grey = c[0] * 0.299 + c[1] * 0.587 + c[2] * 0.114;
                let veil = (veil + more).min(0.94);
                let shine = if deep < rim * 0.5 { glow * (1. - deep / (rim * 0.5)).powi(2) } else { 0. };
                let edge = if deep < line + 1. { lens::light(nx, ny, t.dark) * (line + 0.5 - deep).clamp(0., 1.) } else { 0. };
                let ring = if deep < line { ring * (line - deep).clamp(0., 1.) } else { 0. };
                for i in 0..3 {
                    let v = (grey + (c[i] - grey) * lens::VIVID).clamp(0., 255.);
                    let v = v + (smoke[i] - v) * veil;
                    let v = v + (255. - v) * shine;
                    let v = (v + (255. - v) * edge) * (1. - ring);
                    p[2 - i] = (v * solid + 0.5) as u8;
                }
                p[3] = (solid * 255. + 0.5) as u8;
            }
        }
    };
    // A big pane is made by a few hands at once, so that one that moves keeps up with the screen.
    let hands = if wide * tall > 60_000 { std::thread::available_parallelism().map_or(1, |n| n.get()).clamp(1, 6) } else { 1 };
    let (each, rows) = (tall.div_ceil(hands), &rows);
    if hands == 1 {
        rows(0, &mut all);
    } else {
        std::thread::scope(|s| {
            for (n, part) in all.chunks_mut(each * wide * 4).enumerate() {
                s.spawn(move || rows(n * each, part));
            }
        });
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_path_runs_along_the_edge() {
        for (w, h, r) in [(100., 40., 20.), (400., 300., 22.), (64., 64., 18.), (300., 36., 12.)] {
            for (x, y) in outline(w, h, r) {
                assert!(lens::edge(x, y, w, h, r).0.abs() < 0.2, "{w} {h} {r}: {x} {y}");
            }
        }
    }
}
