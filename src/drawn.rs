//! Wallpapers drawn here, in the spirit of a Mac's desktop: flowing bands of colour, soft hills, dunes, each for the
//! day and for the night. Nothing is fetched and nothing is copied: every picture is worked out point by point, so
//! it is sharp at any size and shape of screen.

use crate::base::Picture;

/// What can be drawn: its name in the link (`drawn:<name>`) and the name people read.
pub const SCENES: [(&str, &str); 6] = [
    ("waves-day", "Colour waves, day"),
    ("waves-night", "Colour waves, night"),
    ("hills-day", "Soft hills, morning"),
    ("hills-night", "Soft hills, night"),
    ("dunes-day", "Dunes, day"),
    ("dunes-night", "Dunes, dusk"),
];

type Colour = [f32; 3];

struct Scene {
    /// The sky from its top over its middle to the ground.
    sky: [Colour; 3],
    /// A glow in the sky: where (across in parts of the width, down in parts of the height), how wide, its colour.
    glow: Option<(f32, f32, f32, Colour)>,
    stars: bool,
    /// The bands from the farthest to the nearest: how far down each begins, and its colour at its top and far below.
    bands: Vec<(f32, Colour, Colour)>,
    /// How high the bands swing, how much their slopes are lit, and how bright their upper rim is.
    swing: f32,
    slope: f32,
    rim: f32,
    seed: u32,
}

fn scene(name: &str) -> Scene {
    let dim = |c: Colour, by: f32| [c[0] * by, c[1] * by, c[2] * by];
    match name {
        "waves-night" => {
            let mut s = scene("waves-day");
            s.sky = [[0.02, 0.03, 0.09], [0.04, 0.04, 0.13], [0.07, 0.05, 0.17]];
            s.bands = s.bands.iter().map(|b| (b.0, dim(b.1, 0.50), dim(b.2, 0.22))).collect();
            s.rim = 0.07;
            s
        }
        "hills-day" => Scene {
            sky: [[0.50, 0.72, 0.95], [0.80, 0.88, 0.96], [0.99, 0.90, 0.80]],
            glow: Some((0.70, 0.40, 0.38, [1.0, 0.94, 0.78])),
            stars: false,
            bands: vec![(0.50, [0.72, 0.82, 0.92], [0.64, 0.76, 0.88]), (0.58, [0.57, 0.73, 0.82], [0.48, 0.66, 0.74]), (0.67, [0.43, 0.64, 0.63], [0.34, 0.56, 0.52]), (0.77, [0.31, 0.55, 0.43], [0.23, 0.46, 0.33]), (0.88, [0.21, 0.45, 0.29], [0.13, 0.33, 0.19])],
            swing: 0.07, slope: 0.22, rim: 0.05, seed: 21,
        },
        "hills-night" => Scene {
            sky: [[0.02, 0.03, 0.09], [0.06, 0.07, 0.21], [0.17, 0.15, 0.34]],
            glow: Some((0.72, 0.28, 0.22, [0.75, 0.82, 1.0])),
            stars: true,
            bands: vec![(0.50, [0.15, 0.16, 0.36], [0.12, 0.13, 0.30]), (0.58, [0.11, 0.12, 0.29], [0.08, 0.09, 0.23]), (0.67, [0.075, 0.085, 0.215], [0.055, 0.06, 0.16]), (0.77, [0.05, 0.055, 0.15], [0.03, 0.035, 0.10]), (0.88, [0.028, 0.032, 0.09], [0.012, 0.014, 0.045])],
            swing: 0.07, slope: 0.18, rim: 0.035, seed: 21,
        },
        "dunes-day" => Scene {
            sky: [[0.48, 0.70, 0.93], [0.82, 0.89, 0.95], [0.99, 0.93, 0.83]],
            glow: Some((0.25, 0.30, 0.45, [1.0, 0.97, 0.88])),
            stars: false,
            bands: vec![(0.52, [0.97, 0.86, 0.69], [0.93, 0.79, 0.60]), (0.60, [0.95, 0.78, 0.57], [0.89, 0.69, 0.47]), (0.69, [0.91, 0.70, 0.47], [0.83, 0.59, 0.37]), (0.79, [0.86, 0.61, 0.38], [0.75, 0.49, 0.29]), (0.89, [0.78, 0.51, 0.30], [0.62, 0.38, 0.21])],
            swing: 0.065, slope: 0.55, rim: 0.07, seed: 34,
        },
        "dunes-night" => Scene {
            sky: [[0.09, 0.06, 0.21], [0.43, 0.21, 0.38], [0.97, 0.56, 0.34]],
            glow: Some((0.30, 0.52, 0.35, [1.0, 0.72, 0.42])),
            stars: true,
            bands: vec![(0.52, [0.45, 0.24, 0.31], [0.36, 0.18, 0.27]), (0.60, [0.34, 0.17, 0.27], [0.26, 0.12, 0.22]), (0.69, [0.245, 0.115, 0.22], [0.18, 0.08, 0.17]), (0.79, [0.16, 0.075, 0.165], [0.11, 0.05, 0.12]), (0.89, [0.09, 0.045, 0.105], [0.045, 0.022, 0.06])],
            swing: 0.065, slope: 0.5, rim: 0.05, seed: 34,
        },
        _ => Scene {
            sky: [[0.95, 0.96, 1.0], [0.88, 0.92, 1.0], [0.80, 0.87, 0.99]],
            glow: None,
            stars: false,
            bands: vec![(0.26, [0.66, 0.82, 0.99], [0.52, 0.70, 0.97]), (0.38, [0.52, 0.66, 0.98], [0.42, 0.52, 0.93]), (0.50, [0.62, 0.52, 0.95], [0.50, 0.40, 0.86]), (0.62, [0.88, 0.50, 0.82], [0.76, 0.38, 0.70]), (0.74, [0.99, 0.56, 0.58], [0.92, 0.44, 0.46]), (0.86, [1.0, 0.76, 0.48], [0.96, 0.62, 0.38])],
            swing: 0.085, slope: 0.10, rim: 0.10, seed: 8,
        },
    }
}

/// A number between 0 and 1 that is always the same for the same two numbers.
fn chance(a: u32, b: u32) -> f32 {
    let mut n = a.wrapping_mul(0x9E3779B1) ^ b.wrapping_mul(0x85EBCA77);
    n ^= n >> 15; n = n.wrapping_mul(0x2C1B3C6D); n ^= n >> 12; n = n.wrapping_mul(0x297A2D39); n ^= n >> 15;
    (n >> 8) as f32 / 16_777_216.
}

fn mix(a: Colour, b: Colour, t: f32) -> Colour {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// The picture of that name, exactly this many points wide and tall.
pub fn draw(name: &str, wide: usize, tall: usize) -> Picture {
    // The wallpapers of the styles: "style 3 dark".
    if let Some((which, shade)) = name.strip_prefix("style ").and_then(|n| n.split_once(' ')) {
        let (wide, tall) = (wide.max(2), tall.max(2));
        return Picture { width: wide as i32, height: tall as i32, pixels: crate::scenes::draw(which.parse().unwrap_or(0), shade == "dark", wide, tall), ..Default::default() };
    }
    let s = scene(name);
    let (wide, tall) = (wide.max(2), tall.max(2));
    let shape = wide as f32 / tall as f32;
    // Each band's rim is three long swells laid over each other.
    let swells: Vec<[(f32, f32, f32); 3]> = (0..s.bands.len() as u32).map(|i| {
        let one = |k: u32, size: f32, often: f32| (s.swing * size * (0.7 + 0.6 * chance(s.seed + i, k)), often * (0.8 + 0.5 * chance(s.seed + i, k + 9)), 6.283 * chance(s.seed + i, k + 20));
        [one(0, 1., 1.5), one(1, 0.45, 3.4), one(2, 0.16, 7.5)]
    }).collect();
    // What does not change down a column is worked out once for it.
    let columns: Vec<Vec<(f32, f32)>> = (0..wide).map(|px| {
        let x = (px as f32 + 0.5) / tall as f32;
        swells.iter().zip(&s.bands).map(|(w, band)| {
            let (mut rim, mut lean) = (band.0, 0.);
            for (size, often, start) in w {
                rim += size * (often * x + start).sin();
                lean += size * often * (often * x + start).cos();
            }
            (rim, lean)
        }).collect()
    }).collect();
    let soft = 1.2 / tall as f32;
    let mut pixels = vec![0u8; wide * tall * 4];
    let rows: Vec<(usize, &mut [u8])> = pixels.chunks_exact_mut(wide * 4).enumerate().collect();
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).min(16);
    let share = rows.len().div_ceil(threads);
    let mut rows = rows;
    std::thread::scope(|scope| {
        while !rows.is_empty() {
            let part: Vec<(usize, &mut [u8])> = rows.drain(..share.min(rows.len())).collect();
            let (s, columns) = (&s, &columns);
            scope.spawn(move || {
                for (py, row) in part {
                    let y = (py as f32 + 0.5) / tall as f32;
                    let sky = if y < 0.5 { mix(s.sky[0], s.sky[1], y * 2.) } else { mix(s.sky[1], s.sky[2], ((y - 0.5) * 2.).min(1.)) };
                    for px in 0..wide {
                        let x = (px as f32 + 0.5) / tall as f32;
                        let mut c = sky;
                        if let Some((gx, gy, reach, glow)) = s.glow {
                            let far = (((x - gx * shape) * (x - gx * shape) + (y - gy) * (y - gy)).sqrt() / reach).min(1.);
                            let much = (1. - far) * (1. - far);
                            c = mix(c, glow, much * 0.85);
                        }
                        if s.stars && y < 0.62 {
                            let (cx, cy) = ((x / 0.012) as u32, (y / 0.012) as u32);
                            if chance(cx + 77 * s.seed, cy) > 0.90 {
                                let (sx, sy) = ((cx as f32 + 0.2 + 0.6 * chance(cx, cy + 5)) * 0.012, (cy as f32 + 0.2 + 0.6 * chance(cx + 3, cy)) * 0.012);
                                let size = 0.0007 + 0.0011 * chance(cx + 11, cy + 2);
                                let near = (-((x - sx) * (x - sx) + (y - sy) * (y - sy)) / (size * size)).exp();
                                let bright = near * (0.35 + 0.65 * chance(cx + 1, cy + 9)) * (1. - y / 0.62);
                                c = [c[0] + bright, c[1] + bright, c[2] + bright];
                            }
                        }
                        for (i, band) in s.bands.iter().enumerate() {
                            let (rim, lean) = columns[px][i];
                            let under = y - rim;
                            if under < -soft { continue }
                            let there = ((under + soft) / (2. * soft)).clamp(0., 1.);
                            let deep = (under / (1.02 - rim).max(0.05)).clamp(0., 1.);
                            let mut b = mix(band.1, band.2, deep.powf(0.7));
                            // The side of a swell that faces the light is brighter, the far side darker, most of all near the rim.
                            let lit = 1. + s.slope * (-lean * 4.).clamp(-1., 1.) * (-under * 5.).exp();
                            let edge = s.rim * (-under * 55.).exp();
                            b = [b[0] * lit + edge, b[1] * lit + edge, b[2] * lit + edge];
                            c = mix(c, b, there);
                        }
                        // A grain too fine to see keeps the long slopes of colour from breaking into steps.
                        let grain = (chance(px as u32, py as u32) - 0.5) / 160.;
                        let at = px * 4;
                        row[at] = ((c[2] + grain).clamp(0., 1.) * 255.) as u8;
                        row[at + 1] = ((c[1] + grain).clamp(0., 1.) * 255.) as u8;
                        row[at + 2] = ((c[0] + grain).clamp(0., 1.) * 255.) as u8;
                        row[at + 3] = 255;
                    }
                }
            });
        }
    });
    Picture { key: format!("drawn:{name}"), width: wide as i32, height: tall as i32, pixels }
}
