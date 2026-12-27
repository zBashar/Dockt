//! Icon styles for the dock: every sign, whatever program it belongs to, is drawn again in one manner, so that the
//! row reads as a set. Nothing is fetched and nothing is drawn by hand per program: each style is a way of treating
//! the picture the program brings.
use crate::base::Picture;

/// The styles: the name in the settings, and what people read. The first is the icons as they are.
pub const STYLES: [(&str, &str); 8] = [("", "Original"), ("tile", "Tiles"), ("glass", "Glass tiles"), ("mono", "Monochrome"), ("tint", "Accent"), ("pastel", "Pastel"), ("line", "Outline"), ("pixel", "Pixel")];

/// How much of a rounded square of this size covers the middle of the pixel at x, y: 1 inside, 0 outside, between at
/// the rim, so that the corner is smooth.
fn cover(x: f32, y: f32, size: f32, radius: f32) -> f32 {
    let half = size / 2.;
    let (dx, dy) = ((x + 0.5 - half).abs() - (half - radius), (y + 0.5 - half).abs() - (half - radius));
    let far = (dx.max(0.).powi(2) + dy.max(0.).powi(2)).sqrt() + dx.max(dy).min(0.) - radius;
    (0.5 - far).clamp(0., 1.)
}

/// The picture made smaller into the middle of a field of the same size: each new pixel is the mean of the ones it
/// covers.
fn inset(p: &Picture, part: f32) -> Vec<u8> {
    let (w, h) = (p.width as usize, p.height as usize);
    let (nw, nh) = (((w as f32 * part) as usize).max(1), ((h as f32 * part) as usize).max(1));
    let (ox, oy) = ((w - nw) / 2, (h - nh) / 2);
    let mut out = vec![0u8; w * h * 4];
    for y in 0..nh {
        let (y0, y1) = (y * h / nh, ((y + 1) * h / nh).max(y * h / nh + 1).min(h));
        for x in 0..nw {
            let (x0, x1) = (x * w / nw, ((x + 1) * w / nw).max(x * w / nw + 1).min(w));
            let mut sum = [0u32; 4];
            for sy in y0..y1 {
                for sx in x0..x1 {
                    let at = (sy * w + sx) * 4;
                    for k in 0..4 {
                        sum[k] += p.pixels[at + k] as u32;
                    }
                }
            }
            let n = ((y1 - y0) * (x1 - x0)) as u32;
            let at = ((y + oy) * w + x + ox) * 4;
            for k in 0..4 {
                out[at + k] = (sum[k] / n) as u8;
            }
        }
    }
    out
}

/// Draws the picture again in a style. `accent` is the look's colour as red, green, blue; `dark` whether the dock is.
pub fn style(p: &mut Picture, style: &str, accent: (u8, u8, u8), dark: bool) {
    let (w, h) = (p.width as usize, p.height as usize);
    if style.is_empty() || w < 8 || h < 8 || p.pixels.len() != w * h * 4 {
        return;
    }
    let size = w.min(h) as f32;
    match style {
        "tile" | "glass" => {
            // One shape for all: a rounded tile, the program's picture smaller upon it.
            let small = inset(p, 0.68);
            let glass = style == "glass";
            let (tone, strength) = match (glass, dark) {
                (false, true) => (46f32, 1.),
                (false, false) => (250., 1.),
                (true, true) => (255., 0.16),
                (true, false) => (255., 0.5),
            };
            for y in 0..h {
                for x in 0..w {
                    let at = (y * w + x) * 4;
                    let c = cover(x as f32, y as f32, size, size * 0.24) * if x < w && y < h { 1. } else { 0. };
                    // Lighter towards the top, and a thin bright rim on glass.
                    let lift = 1. + 0.06 * (1. - y as f32 / h as f32);
                    let rim = if glass { (c - cover(x as f32 - 0., y as f32 - 0., size, size * 0.24).min(cover(x as f32, y as f32 + 1.5, size, size * 0.24))).max(0.) * 0.5 } else { 0. };
                    let ta = (c * strength + rim).min(1.);
                    let tile = [(tone * lift).min(255.) * ta, (tone * lift).min(255.) * ta, (tone * lift).min(255.) * ta, 255. * ta];
                    let sa = small[at + 3] as f32 / 255.;
                    for k in 0..4 {
                        p.pixels[at + k] = (small[at + k] as f32 * c + tile[k] * (1. - sa * c)).min(255.) as u8;
                    }
                }
            }
        }
        "mono" | "tint" | "pastel" => {
            for c in p.pixels.chunks_exact_mut(4) {
                let a = c[3] as f32;
                if a < 1. {
                    continue;
                }
                let (b, g, r) = (c[0] as f32 / a, c[1] as f32 / a, c[2] as f32 / a);
                let light = 0.114 * b + 0.587 * g + 0.299 * r;
                let (nr, ng, nb) = match style {
                    // Shades of one grey: light ones on a dark dock, dark ones on a light dock.
                    "mono" => {
                        let v = if dark { 0.45 + 0.55 * light } else { 0.1 + 0.6 * light };
                        (v, v, v)
                    }
                    // From the look's colour in the dark parts to white in the light parts.
                    "tint" => {
                        let (ar, ag, ab) = (accent.0 as f32 / 255., accent.1 as f32 / 255., accent.2 as f32 / 255.);
                        let t = light.powf(0.8);
                        (ar * 0.55 + (1. - ar * 0.55) * t, ag * 0.55 + (1. - ag * 0.55) * t, ab * 0.55 + (1. - ab * 0.55) * t)
                    }
                    // Half of the colour taken out, and all of it made lighter.
                    _ => {
                        let soft = |v: f32| ((v * 0.55 + light * 0.45) * 0.72 + 0.28).min(1.);
                        (soft(r), soft(g), soft(b))
                    }
                };
                (c[0], c[1], c[2]) = ((nb * a) as u8, (ng * a) as u8, (nr * a) as u8);
            }
        }
        "line" => {
            // Only the edge of the shape and the strong edges inside it, in one colour, like a drawing.
            let source = p.pixels.clone();
            let value = |x: i32, y: i32| -> (f32, f32) {
                if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
                    return (0., 0.);
                }
                let at = (y as usize * w + x as usize) * 4;
                let a = source[at + 3] as f32 / 255.;
                (a, (0.114 * source[at] as f32 + 0.587 * source[at + 1] as f32 + 0.299 * source[at + 2] as f32) / 255.)
            };
            let reach = (size / 40.).max(1.) as i32;
            let ink = if dark { 245u8 } else { 28 };
            for y in 0..h as i32 {
                for x in 0..w as i32 {
                    let (l, r, u, d) = (value(x - reach, y), value(x + reach, y), value(x, y - reach), value(x, y + reach));
                    let edge = ((l.0 - r.0).abs() + (u.0 - d.0).abs()) * 1.6 + ((l.1 - r.1).abs() + (u.1 - d.1).abs()) * 1.4;
                    let a = ((edge - 0.12) * 2.2).clamp(0., 1.);
                    let at = (y as usize * w + x as usize) * 4;
                    let v = (ink as f32 * a) as u8;
                    (p.pixels[at], p.pixels[at + 1], p.pixels[at + 2], p.pixels[at + 3]) = (v, v, v, (255. * a) as u8);
                }
            }
        }
        "pixel" => {
            // Sixteen large squares each way, like an old game.
            let cells = 16usize;
            let source = p.pixels.clone();
            for cy in 0..cells {
                for cx in 0..cells {
                    let (x0, x1, y0, y1) = (cx * w / cells, (cx + 1) * w / cells, cy * h / cells, (cy + 1) * h / cells);
                    let mut sum = [0u32; 4];
                    for y in y0..y1 {
                        for x in x0..x1 {
                            let at = (y * w + x) * 4;
                            for k in 0..4 {
                                sum[k] += source[at + k] as u32;
                            }
                        }
                    }
                    let n = ((x1 - x0) * (y1 - y0)).max(1) as u32;
                    // A square is there or it is not: no soft edges.
                    let solid = sum[3] / n > 110;
                    let a = (sum[3] / n).max(1);
                    for y in y0..y1 {
                        for x in x0..x1 {
                            let at = (y * w + x) * 4;
                            for k in 0..3 {
                                p.pixels[at + k] = if solid { (sum[k] / n * 255 / a).min(255) as u8 } else { 0 };
                            }
                            p.pixels[at + 3] = if solid { 255 } else { 0 };
                        }
                    }
                }
            }
        }
        _ => {}
    }
}
