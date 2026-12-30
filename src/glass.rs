//! Glass: what is behind the bar, the dock and the menus, blurred. Behind them is the picture on the desktop (windows
//! keep clear of the bar and the dock), so that picture is read once, laid out as it lies on the screen, made small,
//! blurred and given a little more colour. Every window then paints its own piece of it.
use crate::base::*;
use std::sync::{Arc, Mutex};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, FindWindowW, GetSystemMetrics, GetWindowRect, IsWindowVisible, SM_CXSCREEN, SM_CYSCREEN};
use windows::core::w;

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
    let mut sums = vec![0u32; w * 3];
    for (y, to) in small.chunks_exact_mut(w * 4).enumerate() {
        sums.fill(0);
        for dy in 0..by {
            let from = (y * by + dy).min(tall - 1) * wide * 4;
            for (group, sum) in pixels[from..from + wide * 4].chunks(by * 4).zip(sums.chunks_exact_mut(3)) {
                for p in group.chunks_exact(4) {
                    for c in 0..3 {
                        sum[c] += p[c] as u32;
                    }
                }
            }
        }
        for (to, sum) in to.chunks_exact_mut(4).zip(sums.chunks_exact(3)) {
            for c in 0..3 {
                to[c] = (sum[c] / (by * by) as u32) as u8;
            }
        }
    }
    small
}

/// The desktop as it was last seen, and a number that grows when it has become another one.
static SHOWN: Mutex<Option<(u64, u64, Arc<Picture>)>> = Mutex::new(None);

/// The window the picture of the desktop is drawn in.
fn desktop() -> Option<HWND> {
    unsafe {
        let own = FindWindowW(w!("Progman"), None).ok()?;
        if FindWindowExW(Some(own), None, w!("SHELLDLL_DefView"), None).is_ok() {
            return Some(own);
        }
        // Older Windows: the icons moved into a window of their own, and the picture lies in the one after it.
        let mut after = None;
        while let Ok(next) = FindWindowExW(None, after, w!("WorkerW"), None) {
            if FindWindowExW(Some(next), None, w!("SHELLDLL_DefView"), None).is_ok() {
                return FindWindowExW(None, Some(next), w!("WorkerW"), None).ok().filter(|&w| IsWindowVisible(w).as_bool()).or(Some(own));
            }
            after = Some(next);
        }
        Some(own)
    }
}

/// What the main screen's desktop looks like right now, also where windows cover it. The picture Windows names in its
/// settings is often not the one that is seen: a moving wallpaper lies over it, or each screen has its own.
fn look_at_it() -> Option<Picture> {
    unsafe {
        let window = desktop()?;
        let mut at = RECT::default();
        GetWindowRect(window, &mut at).ok()?;
        let (w, h) = (at.right - at.left, at.bottom - at.top);
        let (sw, sh) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        let (ox, oy) = (-at.left, -at.top);
        if sw <= 0 || sh <= 0 || ox < 0 || oy < 0 || ox + sw > w || oy + sh > h || w as i64 * h as i64 > 80_000_000 {
            return None;
        }
        let screen = GetDC(None);
        let memory = CreateCompatibleDC(Some(screen));
        let about = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let mut found = None;
        if let Ok(bitmap) = CreateDIBSection(Some(memory), &about, DIB_RGB_COLORS, &mut bits, None, 0)
            && !bits.is_null()
        {
            let old = SelectObject(memory, bitmap.into());
            // 2: also what the graphics card drew.
            if PrintWindow(window, memory, PRINT_WINDOW_FLAGS(2)).as_bool() {
                _ = GdiFlush();
                let all = std::slice::from_raw_parts(bits as *const u8, w as usize * h as usize * 4);
                let by = (sw as usize / 1280).max(1);
                let (tw, th) = (sw as usize / by, sh as usize / by);
                let mut small = vec![255u8; tw * th * 4];
                let part = (by * by) as u32;
                for y in 0..th {
                    for x in 0..tw {
                        for c in 0..3 {
                            let mut sum = 0u32;
                            for dy in 0..by {
                                let row = ((oy as usize + y * by + dy) * w as usize + ox as usize + x * by) * 4 + c;
                                sum += (0..by).map(|dx| all[row + dx * 4] as u32).sum::<u32>();
                            }
                            small[(y * tw + x) * 4 + c] = (sum / part) as u8;
                        }
                    }
                }
                // Nothing but black: it was not drawn for us.
                if small.chunks_exact(4).any(|p| p[0].max(p[1]).max(p[2]) > 12) {
                    found = Some(Picture { key: String::new(), width: tw as i32, height: th as i32, pixels: small });
                }
            }
            SelectObject(memory, old);
            _ = DeleteObject(bitmap.into());
        }
        _ = DeleteDC(memory);
        ReleaseDC(None, screen);
        found
    }
}

/// Whether two pictures of the desktop differ so much that glass over them would look different: compared in 32 parts,
/// so that a cloud that drifts by does not count.
fn another(a: &Picture, b: &Picture) -> bool {
    let means = |p: &Picture| -> Vec<[i32; 3]> {
        let (w, h) = (p.width as usize, p.height as usize);
        (0..32).map(|n| {
            let (x0, y0) = (n % 8 * w / 8, n / 8 * h / 4);
            let (mut sum, mut count) = ([0i64; 3], 0i64);
            for y in (y0..y0 + h / 4).step_by(4) {
                for x in (x0..x0 + w / 8).step_by(4) {
                    let at = (y * w + x) * 4;
                    (0..3).for_each(|c| sum[c] += p.pixels[at + c] as i64);
                    count += 1;
                }
            }
            sum.map(|s| (s / count.max(1)) as i32)
        }).collect()
    };
    (a.width, a.height) != (b.width, b.height) || means(a).iter().zip(means(b)).any(|(a, b)| (0..3).any(|c| (a[c] - b[c]).abs() > 14))
}

/// Looks at the desktop anew when the last look is older than three minutes, or `now`. It is not done more often, since
/// Windows can only draw all of it at full size, which takes much memory for a moment on large screens. Never from a window's own thread:
/// Dockt's moving wallpaper is part of what is looked at.
fn look_again(now: bool) -> u64 {
    let Ok(mut shown) = SHOWN.lock() else { return 0 };
    if !now && let Some(s) = shown.as_mut() && ticks() - s.0 < 180_000 {
        return s.1;
    }
    let had = shown.as_ref().map_or(0, |s| s.1);
    match look_at_it() {
        Some(p) if shown.as_ref().is_none_or(|s| s.2.pixels.is_empty() || another(&s.2, &p)) => *shown = Some((ticks(), had + 1, Arc::new(p))),
        Some(_) => shown.as_mut().unwrap().0 = ticks(),
        None => *shown = Some((ticks(), had, shown.take().map_or_else(Default::default, |s| s.2))),
    }
    shown.as_ref().map_or(0, |s| s.1)
}

/// The desktop as it was last seen, if it was.
pub fn shown() -> Option<(u64, Arc<Picture>)> {
    SHOWN.lock().ok()?.as_ref().filter(|s| !s.2.pixels.is_empty()).map(|s| (s.1, s.2.clone()))
}

/// Brings the whole picture nearer to its one main tone, so that the bar at the top and the dock at the bottom look
/// like one material, whatever lies behind each: `much` of it, the rest stays the place's own.
fn together(pixels: &mut [u8], much: f32) {
    let (mut sum, mut all, mut light) = ([0f64; 3], 0f64, 0f64);
    let mut n = 0f64;
    let bright = |c: [f64; 3]| c[0] * 0.114 + c[1] * 0.587 + c[2] * 0.299;
    for p in pixels.chunks_exact(4).step_by(7) {
        let c = [p[0] as f64, p[1] as f64, p[2] as f64];
        // Strong colours count for more, or the tone of a colourful picture would be mud.
        let weight = 12. + c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2]);
        (0..3).for_each(|i| sum[i] += c[i] * weight);
        (all, light, n) = (all + weight, light + bright(c), n + 1.);
    }
    if n == 0. {
        return;
    }
    let tone = sum.map(|s| s / all);
    let k = (light / n) / bright(tone).max(1.);
    let tone = tone.map(|c| (c * k).min(255.) as f32);
    for p in pixels.chunks_exact_mut(4) {
        (0..3).for_each(|i| p[i] = (p[i] as f32 + (tone[i] - p[i] as f32) * much) as u8);
    }
}

fn make(path: &str, screen: (i32, i32), which: usize) -> Picture {
    let wide = [384usize, 768, 1536, 768][which];
    let tall = ((wide as i64 * screen.1 as i64 / screen.0.max(1) as i64) as usize).max(1);
    let mut pixels = vec![0u8; wide * tall * 4];
    // What is really seen on the desktop, else the picture Windows names.
    let source = shown().map(|s| s.1).or_else(|| std::fs::read(path).ok().and_then(|bytes| crate::media::decode(&bytes, wide.max(1024) as u32)).map(Arc::new));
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
    let reach = [7, 4, 2, 5][which];
    for _ in 0..if reach > 0 { 3 } else { 0 } {
        smear(&mut pixels, wide, tall, reach, false);
        smear(&mut pixels, wide, tall, reach, true);
    }
    together(&mut pixels, [0.65, 0.5, 0.5, 0.5][which]);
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
            // Looked at properly at the next call, away from the window.
            *kept = Some(Kept { key, looked: 0, id: first, picture: picture.clone() });
            (first, picture)
        }
        Some(k) => {
            if ticks() - k.looked >= 3000 && !LOOKING[which].swap(true, std::sync::atomic::Ordering::Relaxed) {
                k.looked = ticks();
                let had = k.key.clone();
                std::thread::spawn(move || {
                    let _com = Com::start();
                    let (key, path, screen) = key_now();
                    let seen = look_again(!had.starts_with(&key));
                    let key = format!("{key} {seen}");
                    if key != had && calm() {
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

/// A wallpaper that moves can name a new picture to Windows every few seconds, and glass made anew each time flickers.
/// So a few changes close together are followed at once, as somebody makes them who is choosing, and then no more than
/// one in three minutes.
fn calm() -> bool {
    static LAST: Mutex<Vec<u64>> = Mutex::new(Vec::new());
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let now = ticks();
    last.retain(|t| now - t < 180_000);
    // Four sizes of the picture may be in use, each of which asks for itself.
    let free = last.len() < 4 * 4;
    if free {
        last.push(now);
    }
    free
}

/// What the pictures of the desktop take.
pub fn weigh() -> Vec<(&'static str, usize)> {
    let kept = KEPT.iter().filter_map(|k| k.lock().ok().and_then(|k| k.as_ref().map(|k| k.picture.pixels.len()))).sum();
    vec![("desktop as it is seen", SHOWN.lock().ok().and_then(|s| s.as_ref().map(|s| s.2.pixels.len())).unwrap_or(0)), ("desktop blurred for the glass", kept)]
}
