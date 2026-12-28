//! Glass: what is behind the bar, the dock and the menus, blurred. Behind them is the picture on the desktop (windows
//! keep clear of the bar and the dock), so that picture is read once, laid out as it lies on the screen, made small,
//! blurred and given a little more colour. Every window then paints its own piece of it.
use crate::base::*;
use std::sync::{Arc, Mutex};
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};

struct Kept {
    key: String,
    looked: u64,
    id: u64,
    picture: Arc<Picture>,
}

/// The far blurred picture, and the one for clear glass: blurred less, so one still knows what is behind.
static KEPT: [Mutex<Option<Kept>>; 4] = [const { Mutex::new(None) }; 4];

/// Which picture is meant: far blurred, for clear glass, and the sharp and the soft one liquid glass is made of.
pub const FAR: usize = 0;
pub const CLEAR: usize = 1;
pub const SHARP: usize = 2;
pub const SOFT: usize = 3;

/// One pass of a blur along the rows: each pixel becomes the mean of those within `reach` of it.
pub fn smear(pixels: &mut [u8], wide: usize, tall: usize, reach: usize, down: bool) {
    let (lines, length, step, jump) = if down { (wide, tall, wide * 4, 4) } else { (tall, wide, 4, wide * 4) };
    let mut row = vec![0u32; length * 3];
    for line in 0..lines {
        let start = line * jump;
        for i in 0..length {
            for c in 0..3 {
                row[i * 3 + c] = pixels[start + i * step + c] as u32;
            }
        }
        for c in 0..3 {
            let mut sum: u32 = (0..=reach.min(length - 1)).map(|i| row[i * 3 + c]).sum::<u32>() + row[c] * reach as u32;
            for i in 0..length {
                pixels[start + i * step + c] = (sum / (2 * reach as u32 + 1)) as u8;
                let leaves = row[i.saturating_sub(reach) * 3 + c];
                let comes = row[(i + reach + 1).min(length - 1) * 3 + c];
                sum = sum + comes - leaves;
            }
        }
    }
}

/// The same picture this many times smaller, each point the mean of those it stands for.
pub fn smaller(pixels: &[u8], wide: usize, tall: usize, by: usize) -> Vec<u8> {
    if by <= 1 {
        return pixels.to_vec();
    }
    let (w, h) = ((wide / by).max(1), (tall / by).max(1));
    let mut small = vec![255u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            for c in 0..3 {
                let mut sum = 0u32;
                for dy in 0..by {
                    for dx in 0..by {
                        sum += pixels[((y * by + dy).min(tall - 1) * wide + (x * by + dx).min(wide - 1)) * 4 + c] as u32;
                    }
                }
                small[(y * w + x) * 4 + c] = (sum / (by * by) as u32) as u8;
            }
        }
    }
    small
}

fn make(path: &str, screen: (i32, i32), which: usize) -> Picture {
    let wide = [384usize, 768, 1536, 768][which];
    let tall = ((wide as i64 * screen.1 as i64 / screen.0.max(1) as i64) as usize).max(1);
    let mut pixels = vec![0u8; wide * tall * 4];
    let source = std::fs::read(path).ok().and_then(|bytes| crate::media::decode(&bytes, wide.max(1024) as u32));
    match source {
        Some(s) if s.width > 0 && s.height > 0 => {
            // As Windows lays it out by default: it fills the screen, and what does not fit is cut off evenly.
            let (sw, sh) = (s.width as f32, s.height as f32);
            let scale = (wide as f32 / sw).max(tall as f32 / sh);
            let (ox, oy) = ((sw - wide as f32 / scale) / 2., (sh - tall as f32 / scale) / 2.);
            for y in 0..tall {
                for x in 0..wide {
                    let (sx, sy) = (((x as f32 + 0.5) / scale + ox) as usize, ((y as f32 + 0.5) / scale + oy) as usize);
                    let from = (sy.min(s.height as usize - 1) * s.width as usize + sx.min(s.width as usize - 1)) * 4;
                    pixels[(y * wide + x) * 4..(y * wide + x) * 4 + 4].copy_from_slice(&s.pixels[from..from + 4]);
                }
            }
        }
        _ => {
            // No picture: the plain colour of the desktop, as "red green blue".
            let colour: Vec<u8> = reg_text("Control Panel\\Colors", "Background").unwrap_or_default().split_whitespace().filter_map(|n| n.parse().ok()).collect();
            let (r, g, b) = if colour.len() == 3 { (colour[0], colour[1], colour[2]) } else { (24, 28, 36) };
            pixels.chunks_exact_mut(4).for_each(|p| p.copy_from_slice(&[b, g, r, 255]));
        }
    }
    let reach = [7, 4, 0, 2][which];
    for _ in 0..if reach > 0 { 3 } else { 0 } {
        smear(&mut pixels, wide, tall, reach, false);
        smear(&mut pixels, wide, tall, reach, true);
    }
    // Liquid glass gives the colour itself, when it is made.
    let vivid = if which >= SHARP { 1. } else { 1.35 };
    // A little more colour, as glass gives what lies behind it.
    for p in pixels.chunks_exact_mut(4) {
        let grey = (p[0] as f32 * 0.114 + p[1] as f32 * 0.587 + p[2] as f32 * 0.299).round();
        for c in &mut p[..3] {
            *c = (grey + (*c as f32 - grey) * vivid).clamp(0., 255.) as u8;
        }
        p[3] = 255;
    }
    Picture { key: path.into(), width: wide as i32, height: tall as i32, pixels }
}

fn key_now() -> (String, String, (i32, i32)) {
    let path = reg_text("Control Panel\\Desktop", "WallPaper").unwrap_or_default();
    let screen = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
    let changed = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
    (format!("{path} {changed:?} {screen:?}"), path, screen)
}

/// The blurred picture of the desktop, and a number that changes when it is another one. Only the very first call
/// makes the picture itself (at the start, before anything shows). Later a new picture on the desktop is noticed and
/// blurred away from the window, and this goes on giving the old one until the new one is ready: so no step of
/// something that moves ever waits for it.
pub fn wall() -> (u64, Arc<Picture>) {
    wall_of(FAR)
}

/// How light the picture of the desktop is in a part of the screen, each side given as a share of the whole: 0 is
/// black, 1 is white.
pub fn light(l: f32, t: f32, r: f32, b: f32) -> f32 {
    let (_, p) = wall();
    let (w, h) = (p.width.max(1) as usize, p.height.max(1) as usize);
    if p.pixels.len() < w * h * 4 {
        return 0.5;
    }
    let (x0, x1) = (((l * w as f32) as usize).min(w - 1), ((r * w as f32).ceil() as usize).clamp(1, w));
    let (y0, y1) = (((t * h as f32) as usize).min(h - 1), ((b * h as f32).ceil() as usize).clamp(1, h));
    let (mut sum, mut n) = (0u64, 0u64);
    // The picture is blurred, so a few points of it say the same as all of them.
    for y in (y0..y1.max(y0 + 1)).step_by(((y1.max(y0 + 1) - y0) / 16).max(1)) {
        for x in (x0..x1.max(x0 + 1)).step_by(((x1.max(x0 + 1) - x0) / 24).max(1)) {
            let c = &p.pixels[(y * w + x) * 4..];
            sum += (c[0] as u64 * 114 + c[1] as u64 * 587 + c[2] as u64 * 299) / 1000;
            n += 1;
        }
    }
    sum as f32 / n.max(1) as f32 / 255.
}

/// The same for one of the four pictures. No two of them ever have the same number.
pub fn wall_of(which: usize) -> (u64, Arc<Picture>) {
    static LOOKING: [std::sync::atomic::AtomicBool; 4] = [const { std::sync::atomic::AtomicBool::new(false) }; 4];
    let first = 4 + which as u64;
    let mut kept = KEPT[which].lock().unwrap_or_else(|e| e.into_inner());
    match kept.as_mut() {
        None => {
            let (key, path, screen) = key_now();
            let picture = Arc::new(make(&path, screen, which));
            *kept = Some(Kept { key, looked: ticks(), id: first, picture: picture.clone() });
            (first, picture)
        }
        Some(k) => {
            if ticks() - k.looked >= 3000 && !LOOKING[which].swap(true, std::sync::atomic::Ordering::Relaxed) {
                k.looked = ticks();
                let had = k.key.clone();
                std::thread::spawn(move || {
                    let _com = Com::start();
                    let (key, path, screen) = key_now();
                    if key != had {
                        let picture = Arc::new(make(&path, screen, which));
                        let mut kept = KEPT[which].lock().unwrap_or_else(|e| e.into_inner());
                        let id = kept.as_ref().map_or(first, |k| k.id + 4);
                        *kept = Some(Kept { key, looked: ticks(), id, picture });
                    }
                    LOOKING[which].store(false, std::sync::atomic::Ordering::Relaxed);
                });
            }
            (k.id, k.picture.clone())
        }
    }
}
