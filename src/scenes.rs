//! Wallpapers of our own, one for each style in light and in dark. They are not pictures but drawn: every point is
//! reckoned for the very screen it is shown on, so they are sharp at any size, on a very wide one too.

/// The styles that have one, by their names in `kit.rs`, and what it shows.
pub const SCENES: [(&str, &str); 8] = [
    ("Windows", "Sails"),
    ("Mac", "Ranges"),
    ("Liquid Glass", "Drops"),
    ("Aero", "Aurora"),
    ("Clear", "Halo"),
    ("Linux", "Contours"),
    ("Kashkool", "Blocks"),
    ("Frosted", "Reeded glass"),
];

type C = [f32; 3];

fn hex(c: u32) -> C {
    [(c >> 16 & 255) as f32 / 255., (c >> 8 & 255) as f32 / 255., (c & 255) as f32 / 255.]
}

fn mix(a: C, b: C, t: f32) -> C {
    let t = t.clamp(0., 1.);
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn add(a: C, b: C, t: f32) -> C {
    [a[0] + b[0] * t, a[1] + b[1] * t, a[2] + b[2] * t]
}

/// Light on light: never beyond white.
fn screen(a: C, b: C, t: f32) -> C {
    [0, 1, 2].map(|n| 1. - (1. - a[n].min(1.)) * (1. - (b[n] * t).clamp(0., 1.)))
}

fn step(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// A run of colours: places from 0 to 1 with a colour each.
fn run(stops: &[(f32, u32)], t: f32) -> C {
    let n = stops.iter().position(|s| s.0 >= t).unwrap_or(stops.len() - 1);
    if n == 0 {
        return hex(stops[0].1);
    }
    let (a, b) = (stops[n - 1], stops[n]);
    mix(hex(a.1), hex(b.1), step(a.0, b.0, t))
}

fn chance(x: i32, y: i32) -> f32 {
    let mut n = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    n = (n ^ n >> 15).wrapping_mul(0x2C1B_3C6D);
    n = (n ^ n >> 12).wrapping_mul(0x297A_2D39);
    (n ^ n >> 15) as f32 / u32::MAX as f32
}

/// Smooth hills of chance, from 0 to 1.
fn noise(x: f32, y: f32) -> f32 {
    let (i, j) = (x.floor(), y.floor());
    let (u, v) = (x - i, y - j);
    let (u, v) = (u * u * u * (u * (u * 6. - 15.) + 10.), v * v * v * (v * (v * 6. - 15.) + 10.));
    let (i, j) = (i as i32, j as i32);
    let (a, b, c, d) = (chance(i, j), chance(i + 1, j), chance(i, j + 1), chance(i + 1, j + 1));
    a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v
}

fn hills(x: f32, y: f32, times: usize) -> f32 {
    let (mut sum, mut much, mut whole, mut k) = (0., 1., 0., 1.);
    for n in 0..times {
        sum += much * noise(x * k + 17.3 * n as f32, y * k - 9.1 * n as f32);
        whole += much;
        (much, k) = (much * 0.5, k * 2.03);
    }
    sum / whole
}

/// One point: `x` from the middle, `y` from the top, both counted in heights of the screen; `e` is one pixel.
fn point(scene: usize, dark: bool, x: f32, y: f32, e: f32) -> C {
    match scene {
        0 => sails(dark, x, y, e),
        1 => ranges(dark, x, y, e),
        2 => drops(dark, x, y, e),
        3 => aurora(dark, x, y),
        4 => halo(dark, x, y, e),
        5 => contours(dark, x, y, e),
        6 => blocks(dark, x, y, e),
        _ => reeded(dark, x, y),
    }
}

/// Large sheets one over the other, each lit along its edge and in the shadow of the next.
fn sails(dark: bool, x: f32, y: f32, e: f32) -> C {
    let back: &[(f32, u32)] = if dark { &[(0., 0x050B1C), (0.6, 0x0A1A3D), (1., 0x0B2450)] } else { &[(0., 0xEAF3FC), (0.55, 0xCFE4F8), (1., 0xB4D3F2)] };
    let mut c = run(back, y);
    let sheets: [(u32, u32); 6] = if dark {
        [(0x0C2C66, 0x13479B), (0x0D3A85, 0x1A62C8), (0x0F4AA3, 0x2A82E8), (0x1358BD, 0x47A2F7), (0x0E3F92, 0x3390EE), (0x0A2A66, 0x1C6BD0)]
    } else {
        [(0xBBD9F6, 0xE3F1FE), (0x9CC8F3, 0xD6EAFD), (0x78B3EF, 0xC2E0FC), (0x5B9FEA, 0xABD4FB), (0x7DB7F0, 0xCFE6FD), (0xA5CDF5, 0xE9F4FE)]
    };
    for (n, (deep, pale)) in sheets.into_iter().enumerate() {
        let n = n as f32;
        // The edge of a sheet: a long bow that falls from the upper right to the lower left.
        let bow = 0.16 + n * 0.135 - 0.20 * (x * 0.62 - 0.35 + n * 0.10).sin() - 0.10 * (x * 1.25 + n * 0.55).cos() + 0.03 * n * (x * 0.8).sin();
        let slope = -0.20 * 0.62 * (x * 0.62 - 0.35 + n * 0.10).cos() + 0.125 * (x * 1.25 + n * 0.55).sin() + 0.024 * n * (x * 0.8).cos();
        // Measured straight across the edge.
        let d = (y - bow) / (1. + slope * slope).sqrt();
        // Its shadow lies on what is behind it.
        let shade = (-(d.min(0.)).abs() / 0.045).exp() * if dark { 0.55 } else { 0.20 };
        if d < 0. {
            c = mix(c, if dark { [0., 0.01, 0.04] } else { hex(0x2D6DB5) }, shade);
        }
        let on = step(-e, e, d);
        if on > 0. {
            let light = 0.5 + 0.5 * (x * 0.9 + n * 1.3).sin();
            let mut s = mix(hex(pale), hex(deep), step(0., 0.34, d + 0.05 * (1. - light)));
            // The rim catches the light.
            s = screen(s, [0.75, 0.9, 1.], (-d / 0.0035).exp() * (if dark { 0.55 } else { 0.75 }) * (0.35 + 0.65 * light));
            s = screen(s, [0.45, 0.75, 1.], (-d / 0.035).exp() * 0.22 * light);
            c = mix(c, s, on);
        }
    }
    c
}

/// Mountains behind mountains, paler the farther they are, and a low sun in the haze.
fn ranges(dark: bool, x: f32, y: f32, e: f32) -> C {
    let sky: &[(f32, u32)] = if dark { &[(0., 0x0B1026), (0.3, 0x1D2450), (0.52, 0x4B3B78), (0.66, 0x9A5684), (0.8, 0xD97F79)] } else { &[(0., 0x7FB4DC), (0.3, 0xB5D5E8), (0.5, 0xF2E3D0), (0.66, 0xFBD0A4), (0.8, 0xF7B587)] };
    let mut c = run(sky, y);
    let (sx, sy) = (0.32, if dark { 0.37 } else { 0.38 });
    let d = (x - sx).hypot(y - sy);
    c = screen(c, if dark { hex(0xFFB48A) } else { hex(0xFFF3D6) }, (-d / 0.22).exp() * if dark { 0.42 } else { 0.7 });
    c = mix(c, if dark { hex(0xFFD9B8) } else { hex(0xFFFDF4) }, 1. - step(0.052 - e, 0.052 + e, d));
    if dark && y < 0.45 {
        // A few stars, high up.
        let (gx, gy) = ((x * 34.).floor(), (y * 34.).floor());
        let r = chance(gx as i32 + 900, gy as i32 + 40);
        if r > 0.86 {
            let (px, py) = ((gx + 0.2 + 0.6 * chance(gx as i32, 7 + gy as i32)) / 34., (gy + 0.2 + 0.6 * chance(3 + gy as i32, gx as i32)) / 34.);
            let size = 0.0006 + 0.0011 * (r - 0.86) / 0.14;
            c = screen(c, [1., 0.96, 0.92], (1. - step(size - e, size + e, (x - px).hypot(y - py))) * step(0.45, 0.1, y) * 0.9);
        }
    }
    let far = if dark { hex(0xB0688A) } else { hex(0xE9C4AE) };
    let near = if dark { hex(0x0A0E22) } else { hex(0x24506B) };
    for n in 0..6 {
        let k = n as f32 / 5.;
        let base = 0.56 + 0.085 * n as f32 + 0.02 * k;
        let wide = 1.5 + 0.5 * k;
        // Sharp at the crests, broad in the valleys.
        let crest = |x: f32| {
            let s = x * wide + 31. * n as f32 + 5.;
            let fold = 1. - (2. * hills(s, 3.7 * n as f32, 2) - 1.).abs();
            0.10 * fold * fold + 0.085 * hills(s * 1.7, 8., 5) + 0.012 * noise(s * 14., 2.)
        };
        let top = base - (1.15 - 0.35 * k) * crest(x);
        let on = step(-e, e, y - top);
        if on > 0. {
            let body = mix(far, near, k.powf(0.85));
            // Haze gathers at the foot of each.
            let haze = step(0.0, 0.20, y - top) * (1. - k) * 0.75;
            // The side towards the sun is a little lighter.
            let lit = ((crest(x + 0.012) - crest(x - 0.012)) * -14. * (sx - x).signum()).clamp(-1., 1.);
            let mut s = mix(body, mix(far, hex(if dark { 0xE79A88 } else { 0xFBE3CB }), 0.5), haze);
            s = add(s, if dark { [0.5, 0.25, 0.22] } else { [0.5, 0.42, 0.32] }, lit * 0.10 * (1. - 0.6 * k) * step(0.16, 0., y - top));
            c = mix(c, s, on);
        }
    }
    c
}

/// A wash of colour, and glass lying on it: it bends what is behind it and catches the light along its rim.
fn drops(dark: bool, x: f32, y: f32, e: f32) -> C {
    let wash = |x: f32, y: f32| {
        let (u, v) = (x + 0.22 * (y * 3.1 + 0.4).sin(), y + 0.13 * (x * 2.3).sin());
        let ground: &[(f32, u32)] = if dark { &[(0., 0x0A0B1E), (0.5, 0x15123A), (1., 0x0B1A3A)] } else { &[(0., 0xF6F2FF), (0.5, 0xE6EEFF), (1., 0xFBEFF4)] };
        let mut c = run(ground, v);
        let spots: [(f32, f32, f32, u32); 6] = if dark {
            [(-1.25, 0.25, 0.55, 0x2747E8), (-0.55, 0.86, 0.50, 0x8A2BE2), (0.10, 0.18, 0.46, 0x0FA3E0), (0.62, 0.78, 0.52, 0xE8407A), (1.30, 0.30, 0.55, 0x5B3DF0), (1.62, 0.95, 0.42, 0xF08A3C)]
        } else {
            [(-1.25, 0.25, 0.55, 0x7FA8FF), (-0.55, 0.86, 0.50, 0xC79BFF), (0.10, 0.18, 0.46, 0x86DBFF), (0.62, 0.78, 0.52, 0xFFA3C1), (1.30, 0.30, 0.55, 0xA9A0FF), (1.62, 0.95, 0.42, 0xFFC796)]
        };
        for (px, py, r, colour) in spots {
            let d = (u - px).hypot(v - py) / r;
            c = mix(c, hex(colour), (-d * d * 1.6).exp() * if dark { 0.72 } else { 0.85 });
        }
        // Fine folds in it, so that there is something to bend.
        let fold = ((u * 5.2 + v * 6.4 + 1.6 * (v * 3.).sin()).sin() * 0.5 + 0.5).powi(3);
        screen(c, [0.8, 0.85, 1.], fold * if dark { 0.10 } else { 0.30 })
    };
    // Drops that run together where they come near each other.
    let glass = |x: f32, y: f32| {
        let mut field = 10f32;
        for (px, py, r) in [(-0.98, 0.60, 0.235), (-0.58, 0.40, 0.115), (0.0, 0.52, 0.30), (0.50, 0.36, 0.085), (0.88, 0.62, 0.185), (1.15, 0.41, 0.12), (-1.52, 0.30, 0.09), (1.60, 0.72, 0.10)] {
            let d = (x - px).hypot(y - py) - r;
            let k: f32 = 0.15;
            let h = (0.5 + 0.5 * (d - field) / k).clamp(0., 1.);
            field = d + (field - d) * h - k * h * (1. - h);
        }
        field
    };
    let d = glass(x, y);
    // Its shadow, below it.
    let shade = step(0.10, -0.02, glass(x, y - 0.035));
    let behind = mix(wash(x, y), if dark { [0., 0., 0.03] } else { hex(0x5560A8) }, shade * if dark { 0.5 } else { 0.20 });
    if d > e {
        return behind;
    }
    let s = 0.0015;
    let (gx, gy) = ((glass(x + s, y) - glass(x - s, y)) / (2. * s), (glass(x, y + s) - glass(x, y - s)) / (2. * s));
    // The glass falls away over its rim; the middle is flat.
    let rim = 0.095;
    let t = (1. + d / rim).clamp(0., 1.);
    let bend = t.powf(2.6) * 0.17;
    // The colours part a little where it bends most.
    let part = |k: f32| wash(x - gx * bend * k, y - gy * bend * k);
    let (r, g, b) = (part(0.94), part(1.), part(1.06));
    let mut c = [r[0], g[1], b[2]];
    c = mix(c, if dark { [0.75, 0.82, 1.] } else { [1.; 3] }, if dark { 0.06 } else { 0.22 });
    // Light from the upper left, its answer at the lower right, and the thin line of the edge.
    let facing = -(gx * 0.55 + gy * 0.83);
    c = screen(c, [1.; 3], t.powi(5) * step(0.1, 1., facing) * 0.75);
    c = screen(c, [0.9, 0.95, 1.], t.powi(7) * step(0.25, 1., -facing) * 0.50);
    c = screen(c, [1.; 3], step(-0.0045, -0.001, d) * (0.25 + 0.55 * facing.abs()));
    mix(behind, c, step(e, -e, d))
}

/// Curtains of light over a quiet horizon.
fn aurora(dark: bool, x: f32, y: f32) -> C {
    let back: &[(f32, u32)] = if dark { &[(0., 0x020B1E), (0.45, 0x062B4F), (0.78, 0x0A4E74), (1., 0x04203C)] } else { &[(0., 0x4FA6DF), (0.45, 0x8CCBF0), (0.78, 0xD3EEF8), (1., 0x9FD6EC)] };
    let mut c = run(back, y);
    for n in 0..4 {
        let k = n as f32;
        // The foot of the curtain winds; from it the light rises and fades.
        let foot = 0.70 - 0.085 * k + 0.09 * (x * (1.1 + 0.25 * k) + k * 1.9).sin() + 0.045 * (x * (2.7 + 0.4 * k) - k).sin();
        let up = foot - y;
        let tall = 0.36 + 0.16 * noise(x * 1.3 + 9. * k, 4.);
        let light = if up > 0. { step(0., 0.05, up) * (-(up / tall) * 2.1).exp() } else { (up / 0.012).exp() * 0.0 };
        // Fine rays stand in it.
        let lean = x + up * 0.10;
        let rays = 0.55 + 0.30 * noise(lean * 9. + 13. * k, 1. + k) + 0.28 * noise(lean * 34. + 5. * k, 7. + k);
        let colour = run(if dark { &[(0., 0x5CFFC0), (0.35, 0x2BD9D0), (0.75, 0x3C7BFF), (1., 0x8A4DFF)] } else { &[(0., 0xE9FFF2), (0.35, 0xC9FBF3), (0.75, 0xBFDcFF), (1., 0xE2D3FF)] }, (up / 0.62).clamp(0., 1.));
        c = screen(c, colour, light * rays * (0.80 - 0.13 * k) * (0.55 + 0.45 * noise(x * 0.8 + 3. * k, 2.)));
    }
    // Two long gleams, as on polished glass.
    for (at, wide, much) in [(-0.75, 0.24, 0.055), (0.95, 0.38, 0.07)] {
        let s = x + (y - 0.5) * 0.62 - at;
        let on = step(-wide, -wide + 0.02, s) * step(wide, wide - 0.30, s);
        c = screen(c, [0.85, 0.96, 1.], on * much * step(1., 0.1, y) * if dark { 1. } else { 2. });
    }
    // Still water below.
    let level = 0.86;
    if y > level {
        let deep = (y - level) / (1. - level);
        c = mix(c, if dark { hex(0x031A30) } else { hex(0x7FBFDD) }, 0.35 + 0.5 * deep);
        let wave = noise(x * 5., y * 210.) * noise(x * 19. + 4., y * 330.);
        c = screen(c, if dark { hex(0x54E8D2) } else { [1.; 3] }, wave * (1. - deep) * if dark { 0.42 } else { 0.6 });
    }
    c
}

/// Nearly nothing: a ring of light around a dark or a pale disc.
fn halo(dark: bool, x: f32, y: f32, e: f32) -> C {
    let back: &[(f32, u32)] = if dark { &[(0., 0x08090B), (0.6, 0x0E1013), (1., 0x15181D)] } else { &[(0., 0xF7F8FA), (0.6, 0xEFF1F4), (1., 0xE3E6EB)] };
    let mut c = run(back, y);
    let (px, py, r) = (0., 0.52, 0.29);
    let (dx, dy) = (x - px, y - py);
    let d = dx.hypot(dy) - r;
    let toward = (dx * 0.45 - dy * 0.89) / dx.hypot(dy).max(1e-4);
    // Brightest at the upper right.
    let much = 0.14 + 0.86 * step(-0.35, 1., toward);
    let light = if dark { hex(0xDDE8F6) } else { [1.; 3] };
    if d > 0. {
        let glow = 0.50 * (-d / 0.030).exp() + 0.24 * (-d / 0.13).exp() + 0.10 * (-d / 0.5).exp();
        c = if dark { screen(c, light, glow * much) } else { mix(c, hex(0x8FA0BC), glow * much * 0.75) };
    } else {
        // The disc itself, lit a very little from behind.
        let ball = if dark { mix(hex(0x07080A), hex(0x1B1F26), (1. + d / r).powi(6) * much) } else { mix([1.; 3], hex(0xDCE2EB), (1. + d / r).powi(4) * (1.1 - much)) };
        c = mix(c, ball, step(e, -e, d));
    }
    let line = (1. - step(0.0008, 0.0008 + 2. * e, d.abs())) * much;
    if dark { screen(c, [1.; 3], line) } else { mix(c, [1.; 3], line) }
}

/// The lines of a map of hills, every fifth one stronger.
fn contours(dark: bool, x: f32, y: f32, e: f32) -> C {
    let land = |x: f32, y: f32| {
        let (u, v) = (x * 1.25 + 4., y * 1.25 + 2.);
        let bend = noise(u * 0.8 + 7., v * 0.8);
        hills(u + bend * 0.9, v - bend * 0.6, 2)
    };
    let h = land(x, y);
    let s = 0.001;
    let steep = ((land(x + s, y) - land(x - s, y)).hypot(land(x, y + s) - land(x, y - s)) / (2. * s)).max(0.02);
    let count = 34.;
    let ground = if dark { mix(hex(0x0C0D14), hex(0x1E2233), step(0.2, 0.85, h)) } else { mix(hex(0xE4E7EF), hex(0xFAFBFD), step(0.2, 0.85, h)) };
    let mut c = ground;
    let near = (h * count).round();
    // How far the next line is, in heights of the screen.
    let d = (h * count - near).abs() / count / steep;
    let strong = near as i32 % 5 == 0;
    let half = if strong { 0.0011 } else { 0.00055f32 }.max(e * 0.5);
    let on = 1. - step(half - e * 0.5, half + e, d);
    // The colour goes from the valleys to the tops.
    let ink = run(if dark { &[(0.2, 0x3B4B8F), (0.45, 0x5A8BF0), (0.65, 0x4FD1C5), (0.85, 0xF6C177)] } else { &[(0.2, 0x8B9BD6), (0.45, 0x3D6BE0), (0.65, 0x12938A), (0.85, 0xC87A1C)] }, h);
    // It thins out where the flats are, so that no blots stand there.
    let calm = step(0.02, 0.18, steep);
    c = mix(c, ink, on * calm * if strong { 0.90 } else { 0.42 });
    c
}

/// Ink, paper and orange, in squares: a sun over fields, shaded only by how many squares are filled.
fn blocks(dark: bool, x: f32, y: f32, e: f32) -> C {
    let cell = 1. / 90.;
    let (paper, ink, sun) = if dark { (hex(0x141414), hex(0xECEAE2), hex(0xFF7A2F)) } else { (hex(0xF1EFE7), hex(0x161616), hex(0xF26A1B)) };
    // Counted from the middle, so that both sides of any screen are cut alike.
    let (gx, gy) = ((x / cell).floor(), (y / cell).floor());
    let (cx, cy) = ((gx + 0.5) * cell, (gy + 0.5) * cell);
    let (u, v) = ((x / cell - gx) * cell, (y / cell - gy) * cell);
    const ORDER: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
    let limit = (ORDER[gy.rem_euclid(4.) as usize][gx.rem_euclid(4.) as usize] as f32 + 0.5) / 16.;
    // Every square keeps a hair of the ground around itself.
    let gap = (cell * 0.07).max(e);
    let inside = u.min(cell - u).min(v.min(cell - v));
    let body = step(gap - e, gap + e, inside);
    let (sx, sy, r) = (0.42, 0.44, 0.205);
    let from_sun = (cx - sx).hypot(cy - sy);
    let mut c = paper;
    let mut put = |colour: C, much: f32| c = mix(c, colour, body * much);
    let fields = [(0.66, 0.050, 1.3, 0.2), (0.76, 0.060, 0.9, 2.1), (0.88, 0.045, 1.7, 4.0)];
    let mut under = None;
    for (n, (base, tall, wide, shift)) in fields.into_iter().enumerate() {
        let top = base - tall * (cx * wide + shift).sin() - 0.02 * (cx * wide * 2.3 + shift).cos();
        if cy > top {
            under = Some((n, cy - top));
        }
    }
    match under {
        Some((n, deep)) => {
            // Each field is darkest at its crest.
            let fill = [0.42, 0.72, 1.0][n] * (1.12 - deep * [2.6, 2.9, 0.2][n]);
            if fill > limit {
                put(ink, 1.);
            }
        }
        None if from_sun < r => put(sun, 1.),
        None => {
            // The sky: rare squares, more of them towards the top.
            let fill = 0.30 * step(0.42, -0.10, cy) + 0.10 * step(r + 0.14, r, from_sun);
            if fill > limit {
                put(if from_sun < r + 0.14 { sun } else { ink }, if from_sun < r + 0.14 { 0.85 } else { 0.55 });
            }
        }
    }
    c
}

/// Soft colours seen through panes of reeded glass, with a fine grain over all.
fn reeded(dark: bool, x: f32, y: f32) -> C {
    let reed = 0.052;
    let n = (x / reed).floor();
    let t = x / reed - n - 0.5;
    // Every reed is a lens of its own: it shows a wide part of what is behind, turned round.
    let u = (n + 0.5) * reed - t * 0.42 - t * t * t * 0.9;
    let v = y + 0.02 * t;
    let back: &[(f32, u32)] = if dark { &[(0., 0x12131C), (1., 0x1B1826)] } else { &[(0., 0xF2EFF2), (1., 0xE9E8F0)] };
    let mut c = run(back, y);
    let spots: [(f32, f32, f32, f32, u32); 5] = if dark {
        [(-1.15, 0.72, 0.42, 0.40, 0x4A5BD0), (-0.35, 0.28, 0.40, 0.34, 0xA45A9A), (0.35, 0.74, 0.44, 0.36, 0xE07A5F), (1.05, 0.34, 0.40, 0.38, 0x3F87A6), (1.65, 0.80, 0.36, 0.36, 0x7A5BC0)]
    } else {
        [(-1.15, 0.72, 0.42, 0.40, 0x9DB2F2), (-0.35, 0.28, 0.40, 0.34, 0xE9B4D4), (0.35, 0.74, 0.44, 0.36, 0xFFB99A), (1.05, 0.34, 0.40, 0.38, 0x9AD0DE), (1.65, 0.80, 0.36, 0.36, 0xC4AEF0)]
    };
    for (px, py, rx, ry, colour) in spots {
        let d = ((u - px) / rx).powi(2) + ((v - py) / ry).powi(2);
        c = mix(c, hex(colour), (-d * 1.15).exp() * 0.92);
    }
    // The light on each reed, and the dark line where two of them meet.
    c = screen(c, [1.; 3], step(0.30, 0.0, (t + 0.20).abs()) * if dark { 0.07 } else { 0.22 });
    let seam = step(0.36, 0.5, t.abs());
    mix(c, if dark { [0.02, 0.02, 0.05] } else { hex(0x8C86A8) }, seam * if dark { 0.34 } else { 0.20 })
}

/// The whole picture, B G R A, the rows from the top.
pub fn draw(scene: usize, dark: bool, wide: usize, tall: usize) -> Vec<u8> {
    let mut out = vec![255u8; wide * tall * 4];
    let hands = std::thread::available_parallelism().map_or(4, |n| n.get()).min(16);
    let each = tall.div_ceil(hands);
    std::thread::scope(|s| {
        for (k, rows) in out.chunks_mut(wide * 4 * each).enumerate() {
            s.spawn(move || {
                let e = 1. / tall as f32;
                let half = wide as f32 * e / 2.;
                // Grain as large as a point of a usual screen, whatever the size.
                let grain = (tall as f32 / 1080.).round().max(1.) as i32;
                for (row, line) in rows.chunks_exact_mut(wide * 4).enumerate() {
                    let py = k * each + row;
                    let y = (py as f32 + 0.5) * e;
                    for (px, p) in line.chunks_exact_mut(4).enumerate() {
                        let x = (px as f32 + 0.5) * e - half;
                        let c = point(scene, dark, x, y, e);
                        // A breath of chance keeps soft runs of colour from showing steps; Frosted wears it as grain.
                        let r = if scene == 7 { (chance(px as i32 / grain, py as i32 / grain) - 0.5) * 15. + chance(py as i32, px as i32) - 0.5 } else if scene == 6 { 0. } else { chance(px as i32, py as i32) - 0.5 };
                        for (to, v) in p.iter_mut().zip([c[2], c[1], c[0]]) {
                            *to = (v * 255. + r + 0.5).clamp(0., 255.) as u8;
                        }
                    }
                }
            });
        }
    });
    out
}
