//! Signs that can be seen: whatever part of a program's icon would be lost on the ground it stands on is made light
//! there, or dark. Looked at part by part, so that a black sign inside a coloured ring is caught as well as an icon
//! of one colour. Colours that can be seen, and signs on a tile of their own, stay as they are.

/// A pixel as it is meant to look, without what its transparency took: blue, green, red, each 0 to 1.
fn own(c: &[u8]) -> [f32; 3] {
    let a = c[3].max(1) as f32;
    [0, 1, 2].map(|i| (c[i] as f32 / a).min(1.))
}

/// How bright a colour is to the eye, 0 to 1.
fn bright(c: [f32; 3]) -> f32 {
    0.0722 * c[0].powf(2.2) + 0.7152 * c[1].powf(2.2) + 0.2126 * c[2].powf(2.2)
}

fn colourful(c: [f32; 3]) -> f32 {
    c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2])
}

/// Whether a colour can be told from a dark or a light ground.
fn stands_out(c: [f32; 3], dark: bool) -> bool {
    if dark { bright(c) > 0.075 } else { bright(c) < 0.62 || colourful(c) > 0.16 }
}

/// The parts of a picture, each a number per pixel from 1 on (0: nothing there), and how many there are. Two parts
/// are apart when only clear or nearly clear pixels lie between them; those belong to the part they lie next to.
fn parts(pixels: &[u8], w: usize, h: usize) -> (Vec<u32>, usize) {
    let mut of = vec![0u32; w * h];
    let mut count = 0;
    let mut next = Vec::new();
    let around = |at: usize| {
        let (x, y) = (at % w, at / w);
        (y.saturating_sub(1)..(y + 2).min(h)).flat_map(move |y| (x.saturating_sub(1)..(x + 2).min(w)).map(move |x| y * w + x))
    };
    for start in 0..w * h {
        if of[start] != 0 || pixels[start * 4 + 3] <= 90 {
            continue;
        }
        count += 1;
        of[start] = count;
        next.push(start);
        while let Some(at) = next.pop() {
            for n in around(at) {
                if of[n] == 0 && pixels[n * 4 + 3] > 90 {
                    of[n] = count;
                    next.push(n);
                }
            }
        }
    }
    // The soft edges, step by step outwards.
    let mut edge: Vec<usize> = (0..w * h).filter(|&i| of[i] != 0).collect();
    while !edge.is_empty() {
        let mut more = Vec::new();
        for at in edge {
            for n in around(at) {
                if of[n] == 0 && pixels[n * 4 + 3] > 0 {
                    of[n] = of[at];
                    more.push(n);
                }
            }
        }
        edge = more;
    }
    (of, count as usize)
}

/// The numbers of the parts that would be lost on this ground.
fn lost(pixels: &[u8], of: &[u32], count: usize, dark: bool) -> Vec<bool> {
    let mut sum = vec![(0usize, 0usize); count + 1];
    for (c, &n) in pixels.chunks_exact(4).zip(of).filter(|(c, n)| c[3] > 90 && **n != 0) {
        sum[n as usize].0 += 1;
        sum[n as usize].1 += stands_out(own(c), dark) as usize;
    }
    let all: usize = sum.iter().map(|s| s.0).sum();
    // A speck does not count, and a sign on a tile shows the tile: a few clear pixels in a hundred are enough.
    sum.iter().map(|&(n, seen)| n > 3 && n * 100 >= all && seen * 40 < n).collect()
}

/// Whether some part of the picture (blue, green, red, how much, multiplied) cannot be seen on this ground.
pub fn hidden(pixels: &[u8], w: usize, h: usize, dark: bool) -> bool {
    if pixels.len() != w * h * 4 {
        return false;
    }
    let (of, count) = parts(pixels, w, h);
    lost(pixels, &of, count, dark).contains(&true)
}

/// Makes every part that would be lost light on a dark ground and dark on a light one. Shades are kept, and a dark
/// colour keeps its tone and only gets lighter.
pub fn show(pixels: &mut [u8], w: usize, h: usize, dark: bool) {
    if pixels.len() != w * h * 4 {
        return;
    }
    let (of, count) = parts(pixels, w, h);
    let lost = lost(pixels, &of, count, dark);
    if !lost.contains(&true) {
        return;
    }
    for (c, n) in pixels.chunks_exact_mut(4).zip(of) {
        if n == 0 || !lost[n as usize] {
            continue;
        }
        let toned = colourful(own(c)) > 0.16;
        for i in 0..3 {
            let turned = c[3] - c[i].min(c[3]);
            c[i] = if toned && dark { c[i].min(c[3]) + (turned as u32 * 6 / 10) as u8 } else { turned };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ring of one colour with a spot of another inside, and air between them.
    fn ring(ring: [u8; 3], spot: [u8; 3]) -> Vec<u8> {
        let mut all = vec![0u8; 48 * 48 * 4];
        for y in 0..48 {
            for x in 0..48 {
                let far = ((x as f32 - 23.5).powi(2) + (y as f32 - 23.5).powi(2)).sqrt();
                let c = if far < 8. { spot } else if (16. ..22.).contains(&far) { ring } else { continue };
                all[(y * 48 + x) * 4..][..4].copy_from_slice(&[c[0], c[1], c[2], 255]);
            }
        }
        all
    }

    #[test]
    fn a_black_sign_in_a_green_ring_turns_light_on_dark_only() {
        let first = ring([102, 211, 37], [0, 0, 0]);
        let middle = (24 * 48 + 24) * 4;
        let mut on_dark = first.clone();
        show(&mut on_dark, 48, 48, true);
        assert_eq!(on_dark[middle..middle + 4], [255, 255, 255, 255]);
        assert_eq!(on_dark[(24 * 48 + 4) * 4..][..3], [102, 211, 37]);
        let mut on_light = first.clone();
        show(&mut on_light, 48, 48, false);
        assert_eq!(on_light, first);
    }

    #[test]
    fn a_dark_tile_with_a_light_sign_stays() {
        let mut tile = [20u8, 20, 20, 255].repeat(48 * 48);
        for i in 20 * 48 + 10..20 * 48 + 38 {
            for row in 0..4 {
                tile[(i + row * 48) * 4..][..3].copy_from_slice(&[255, 255, 255]);
            }
        }
        let first = tile.clone();
        show(&mut tile, 48, 48, true);
        assert_eq!(tile, first);
    }

    #[test]
    fn a_full_square_of_one_colour_is_not_missed() {
        let mut black = [0u8, 0, 0, 255].repeat(32 * 32);
        assert!(hidden(&black, 32, 32, true) && !hidden(&black, 32, 32, false));
        show(&mut black, 32, 32, true);
        assert!(!hidden(&black, 32, 32, true));
        let white = [255u8; 32 * 32 * 4];
        assert!(hidden(&white, 32, 32, false) && !hidden(&white, 32, 32, true));
    }
}
