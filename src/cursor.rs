//! The mouse cursors of the chosen style (drawn in `arrows.rs`) in the place of Windows' own, and their moods: calm at
//! rest, a small press and spring at a click, a lively wait.
//!
//! The person's own cursors are never lost: Windows reads its cursors from the registry once and keeps them until the
//! next sign-in. So the addresses are set to our files only for the moment of that reading and set back at once. A copy
//! of them stands in `cursors.txt` as long as ours are shown, should the program end in that very moment.
//! Nothing here stands in the way of the mouse: no hook, only a look at the buttons from a thread of its own.

use crate::arrows::{FRAMES, KINDS, Kind, Set, set as set_of};
use crate::base::{h, join, ticks};
use resvg::{tiny_skia, usvg};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;
use windows::Win32::Foundation::{ERROR_SUCCESS, POINT};
use windows::Win32::Graphics::Gdi::{BITMAP, DeleteObject, EnumDisplayMonitors, GetBitmapBits, GetObjectW, HDC, HMONITOR, MONITOR_DEFAULTTONEAREST, MonitorFromPoint};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_VALUE_TYPE, RRF_NOEXPAND, RRF_RT_ANY, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW};
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, PCWSTR};

const KEY: &str = "Control Panel\\Cursors";

/// What Windows calls each of the cursors in the registry.
fn name_of(kind: Kind) -> &'static str {
    match kind {
        Kind::Arrow => "Arrow",
        Kind::Hand => "Hand",
        Kind::Text => "IBeam",
        Kind::Wait => "Wait",
        Kind::Busy => "AppStarting",
        Kind::Cross => "Crosshair",
        Kind::Up => "UpArrow",
        Kind::Size(45) => "SizeNWSE",
        Kind::Size(-45) => "SizeNESW",
        Kind::Size(0) => "SizeWE",
        Kind::Size(_) => "SizeNS",
        Kind::Move => "SizeAll",
        Kind::No => "No",
        Kind::Help => "Help",
    }
}

#[derive(Clone, PartialEq)]
struct Wish {
    on: bool,
    style: String,
    dark: bool,
    accent: u32,
    motion: bool,
}

static LINE: Mutex<Option<Sender<Option<Wish>>>> = Mutex::new(None);
/// Set when the program leaves: nothing is put on after that.
static OVER: AtomicBool = AtomicBool::new(false);

/// Which cursors there are to be. Called whenever the look may have changed; the same again costs nothing.
pub fn set(on: bool, style: &str, dark: bool, accent: u32, motion: bool) {
    let mut line = LINE.lock().unwrap();
    if line.is_none() {
        if !on {
            return;
        }
        let (tell, hear) = channel();
        std::thread::spawn(move || run(hear));
        *line = Some(tell);
    }
    if let Some(line) = &*line {
        _ = line.send(Some(Wish { on, style: style.into(), dark, accent, motion }));
    }
}

/// Windows has read its cursors anew, or the screens have changed.
pub fn again() {
    if let Some(line) = &*LINE.lock().unwrap() {
        _ = line.send(None);
    }
}

/// The person's own cursors come back: when the program is left, by the run that watches over it, and before removal.
pub fn restore() {
    OVER.store(true, Ordering::SeqCst);
    let _one = READING.lock();
    back();
}

/// At a start: what an earlier run left behind is put right. With new ones about to follow, the old ones stay until then.
pub fn tidy(on: bool) {
    if !on {
        return back();
    }
    if let Ok(kept) = std::fs::read_to_string(note()) {
        give_back(&kept);
    }
}

/// Held while the addresses in the registry are ours.
static READING: Mutex<()> = Mutex::new(());

fn note() -> String {
    join(&crate::settings::folder(), "cursors.txt")
}

fn back() {
    let Ok(kept) = std::fs::read_to_string(note()) else { return };
    give_back(&kept);
    read_anew();
    _ = std::fs::remove_file(note());
}

/// Tells Windows to read its cursors from the registry. Nobody else is told, since nothing the person set has changed.
fn read_anew() {
    unsafe { _ = SystemParametersInfoW(SPI_SETCURSORS, 0, None, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) }
}

/// The addresses as they are, a line each: name, kind of value, bytes. A name without one has no value.
fn keep() -> String {
    KINDS.iter().map(|k| {
        let name = name_of(k.1);
        let (mut kind, mut bytes, mut size) = (REG_VALUE_TYPE(0), vec![0u8; 4096], 4096u32);
        let got = unsafe { RegGetValueW(HKEY_CURRENT_USER, &h(KEY), &h(name), RRF_RT_ANY | RRF_NOEXPAND, Some(&mut kind), Some(bytes.as_mut_ptr() as *mut _), Some(&mut size)) };
        if got != ERROR_SUCCESS {
            return format!("{name}\r\n");
        }
        format!("{name} {} {}\r\n", kind.0, bytes[..size as usize].iter().map(|b| format!("{b:02x}")).collect::<String>())
    }).collect()
}

/// Sets them back, if they are ours: what the person has chosen since then stays.
fn give_back(kept: &str) {
    let home = join(&crate::settings::folder(), "cursors").to_lowercase();
    if !KINDS.iter().any(|k| crate::base::reg_text(KEY, name_of(k.1)).is_some_and(|t| t.to_lowercase().starts_with(&home))) {
        return;
    }
    for line in kept.lines() {
        let mut part = line.split(' ');
        let Some(name) = part.next().filter(|n| KINDS.iter().any(|k| name_of(k.1) == *n)) else { continue };
        unsafe {
            match part.next().and_then(|k| k.parse::<u32>().ok()) {
                Some(kind) => {
                    let hex = part.next().unwrap_or("");
                    let bytes: Vec<u8> = (0..hex.len() / 2).filter_map(|n| u8::from_str_radix(hex.get(n * 2..n * 2 + 2)?, 16).ok()).collect();
                    _ = RegSetKeyValueW(HKEY_CURRENT_USER, &h(KEY), &h(name), kind, Some(bytes.as_ptr() as *const _), bytes.len() as u32);
                }
                None => _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, &h(KEY), &h(name)),
            }
        }
    }
}

/// Lets Windows read our files, and sets the addresses back at once.
fn put_on(files: &str) {
    let _one = READING.lock();
    if OVER.load(Ordering::SeqCst) {
        return;
    }
    // What is there now is the person's, unless a run ended in the middle: `tidy` has put that right before.
    let kept = keep();
    if std::fs::write(note(), &kept).is_err() {
        return;
    }
    for (_, kind, _) in KINDS {
        let path: Vec<u16> = join(files, &file_of(kind)).encode_utf16().chain([0]).collect();
        unsafe { _ = RegSetKeyValueW(HKEY_CURRENT_USER, &h(KEY), &h(name_of(kind)), 1, Some(path.as_ptr() as *const _), path.len() as u32 * 2) };
    }
    read_anew();
    give_back(&kept);
}

fn file_of(kind: Kind) -> String {
    format!("{}.{}", name_of(kind), if matches!(kind, Kind::Wait | Kind::Busy) { "ani" } else { "cur" })
}

/// One cursor as pixels (B, G, R, A; the colours not multiplied), top row first.
fn paint(set: &Set, kind: Kind, at: f32, press: f32, hot: (f32, f32), size: u32) -> Option<Vec<u8>> {
    let tree = usvg::Tree::from_data(set.draw(kind, at, press, hot).as_bytes(), &usvg::Options::default(), &usvg::Resolvers::default()).ok()?;
    let mut map = tiny_skia::Pixmap::new(size, size)?;
    let k = size as f32 / 32.;
    resvg::render(&tree, tiny_skia::Transform::from_scale(k, k), &mut map.as_mut());
    Some(map.pixels().iter().flat_map(|p| {
        let c = p.demultiply();
        [c.blue(), c.green(), c.red(), c.alpha()]
    }).collect())
}

/// The picture inside a cursor file: a header, the rows from the bottom up, and the old mask of one bit.
fn body(pixels: &[u8], size: u32) -> Vec<u8> {
    let mut out = Vec::new();
    for n in [40, size, size * 2, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] {
        out.extend(n.to_le_bytes());
    }
    let row = size as usize * 4;
    pixels.chunks_exact(row).rev().for_each(|r| out.extend(r));
    let wide = (size as usize).div_ceil(32) * 4;
    for r in pixels.chunks_exact(row).rev() {
        let mut mask = vec![0u8; wide];
        r.chunks_exact(4).enumerate().filter(|(_, c)| c[3] == 0).for_each(|(n, _)| mask[n / 8] |= 128 >> (n % 8));
        out.extend(mask);
    }
    out
}

/// A whole cursor file with one picture for every size.
fn file(set: &Set, kind: Kind, at: f32, hot: (f32, f32), sizes: &[u32]) -> Option<Vec<u8>> {
    let all: Vec<(u32, Vec<u8>)> = sizes.iter().map(|s| Some((*s, body(&paint(set, kind, at, 0., hot, *s)?, *s)))).collect::<Option<_>>()?;
    let mut out = Vec::new();
    for n in [0u16, 2, all.len() as u16] {
        out.extend(n.to_le_bytes());
    }
    let mut at = 6 + 16 * all.len() as u32;
    for (size, body) in &all {
        let side = if *size > 255 { 0 } else { *size as u8 };
        out.extend([side, side, 0, 0]);
        out.extend(spot(hot.0, *size).to_le_bytes());
        out.extend(spot(hot.1, *size).to_le_bytes());
        out.extend((body.len() as u32).to_le_bytes());
        out.extend(at.to_le_bytes());
        at += body.len() as u32;
    }
    all.into_iter().for_each(|(_, body)| out.extend(body));
    Some(out)
}

fn spot(at: f32, size: u32) -> u16 {
    (at * size as f32 / 32.).round() as u16
}

/// Many cursor files as one that moves: 30 pictures a second.
fn moving(frames: Vec<Vec<u8>>) -> Vec<u8> {
    let chunk = |name: &[u8; 4], data: &[u8]| {
        let mut c = name.to_vec();
        c.extend((data.len() as u32).to_le_bytes());
        c.extend(data);
        if data.len() % 2 == 1 {
            c.push(0);
        }
        c
    };
    let count = frames.len() as u32;
    let head: Vec<u8> = [36, count, count, 0, 0, 0, 0, 2, 1].iter().flat_map(|n: &u32| n.to_le_bytes()).collect();
    let mut list = b"fram".to_vec();
    frames.iter().for_each(|f| list.extend(chunk(b"icon", f)));
    let mut all = b"ACON".to_vec();
    all.extend(chunk(b"anih", &head));
    all.extend(chunk(b"LIST", &list));
    chunk(b"RIFF", &all)
}

/// The sizes the screens of this PC ask for, by their scale and by the size chosen in Windows, so that no cursor is
/// ever stretched; and the usual ones.
fn sizes() -> Vec<u32> {
    unsafe extern "system" fn one(m: HMONITOR, _: HDC, _: *mut windows::Win32::Foundation::RECT, l: windows::Win32::Foundation::LPARAM) -> BOOL {
        unsafe { (*(l.0 as *mut Vec<u32>)).push(dpi(m)) };
        true.into()
    }
    let mut scales: Vec<u32> = Vec::new();
    unsafe { _ = EnumDisplayMonitors(None, None, Some(one), windows::Win32::Foundation::LPARAM(&mut scales as *mut _ as isize)) };
    let base = crate::base::reg_number(KEY, "CursorBaseSize").unwrap_or(32).clamp(32, 256);
    let mut all = vec![32, 48, 64, base];
    all.extend(scales.iter().map(|d| (base * d / 96).clamp(32, 256)));
    all.sort();
    all.dedup();
    all
}

fn dpi(m: HMONITOR) -> u32 {
    let (mut x, mut y) = (96, 96);
    unsafe { _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y) };
    x
}

/// Draws a style's files where they are not there yet. Gives back their folder.
fn files(wish: &Wish, set: &Set, sizes: &[u32], lively: bool) -> Option<String> {
    let home = join(&crate::settings::folder(), "cursors");
    let sign: String = sizes.iter().map(|s| format!("-{s}")).collect();
    let name = format!("{}-{}-{:06x}{sign}{}-{}", wish.style.replace(' ', "_"), wish.dark as u8, wish.accent, if lively { "" } else { "-calm" }, env!("CARGO_PKG_VERSION"));
    let folder = join(&home, &name);
    let done = join(&folder, "done");
    if std::path::Path::new(&done).exists() {
        return Some(folder);
    }
    // Only one is kept.
    _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&folder).ok()?;
    for (_, kind, hot) in KINDS {
        let data = if matches!(kind, Kind::Wait | Kind::Busy) {
            let count = if lively { FRAMES } else { 1 };
            moving((0..count).map(|n| file(set, kind, if lively { n as f32 / count as f32 } else { 0.25 }, hot, sizes)).collect::<Option<_>>()?)
        } else {
            file(set, kind, 0., hot, sizes)?
        };
        std::fs::write(join(&folder, &file_of(kind)), data).ok()?;
    }
    std::fs::write(done, "").ok()?;
    Some(folder)
}

/// A cursor of Windows' own kind, from one picture.
fn make(set: &Set, kind: Kind, press: f32, hot: (f32, f32), size: u32) -> Option<HCURSOR> {
    let mut data = spot(hot.0, size).to_le_bytes().to_vec();
    data.extend(spot(hot.1, size).to_le_bytes());
    data.extend(body(&paint(set, kind, 0., press, hot, size)?, size));
    unsafe { CreateIconFromResourceEx(&data, false, 0x30000, size as i32, size as i32, LR_DEFAULTCOLOR).ok().map(|i| HCURSOR(i.0)) }
}

/// How wide a cursor is in pixels.
fn wide(cursor: HCURSOR) -> u32 {
    unsafe {
        let mut info = ICONINFO::default();
        if GetIconInfo(HICON(cursor.0), &mut info).is_err() {
            return 0;
        }
        let mut map = BITMAP::default();
        GetObjectW(info.hbmMask.into(), size_of::<BITMAP>() as i32, Some(&mut map as *mut _ as *mut _));
        _ = DeleteObject(info.hbmMask.into());
        if !info.hbmColor.is_invalid() {
            _ = DeleteObject(info.hbmColor.into());
        }
        map.bmWidth as u32
    }
}

/// What the arrow looks like now, as one number: another one than ours means that Windows has read its cursors anew,
/// because the person chose others or another size, or because a theme came. Windows does not always say so.
fn sign() -> u64 {
    use std::hash::{Hash, Hasher};
    let mut all = std::hash::DefaultHasher::new();
    unsafe {
        let mut info = ICONINFO::default();
        let Ok(arrow) = LoadCursorW(None, IDC_ARROW) else { return 0 };
        if GetIconInfo(HICON(arrow.0), &mut info).is_err() {
            return 0;
        }
        let map = if info.hbmColor.is_invalid() { info.hbmMask } else { info.hbmColor };
        let mut bits = vec![0u8; 256 * 256 * 4];
        let got = GetBitmapBits(map, bits.len() as i32, bits.as_mut_ptr() as *mut _);
        (info.xHotspot, info.yHotspot, &bits[..got.max(0) as usize]).hash(&mut all);
        _ = DeleteObject(info.hbmMask.into());
        if !info.hbmColor.is_invalid() {
            _ = DeleteObject(info.hbmColor.into());
        }
    }
    all.finish()
}

/// The steps of a press going in and springing out, and the last of them at rest.
const IN: [f32; 3] = [0.45, 0.85, 1.];
const OUT: [f32; 6] = [0.55, 0.1, -0.3, -0.38, -0.18, 0.];

/// The pictures of a press for the arrow and the hand, made for one size.
struct Presses {
    size: u32,
    all: Vec<(u32, Vec<HCURSOR>)>,
}

impl Presses {
    fn new(set: &Set, size: u32) -> Presses {
        let steps = || IN.iter().chain(&OUT);
        Presses { size, all: KINDS[..2].iter().map(|(id, kind, hot)| (*id, steps().filter_map(|p| make(set, *kind, *p, *hot, size)).collect())).collect() }
    }

    fn show(&self, id: u32, step: usize) {
        let Some(cursor) = self.all.iter().find(|a| a.0 == id).and_then(|a| a.1.get(step)) else { return };
        // Windows takes what it is given for good, so it gets a copy.
        unsafe {
            if let Ok(copy) = CopyIcon(HICON(cursor.0)) {
                _ = SetSystemCursor(HCURSOR(copy.0), SYSTEM_CURSOR_ID(id));
            }
        }
    }
}

impl Drop for Presses {
    fn drop(&mut self) {
        for c in self.all.iter().flat_map(|a| &a.1) {
            unsafe { _ = DestroyIcon(HICON(c.0)) };
        }
    }
}

/// High contrast has cursors of its own that a person needs: then ours stay away.
fn contrast() -> bool {
    let mut c = HIGHCONTRASTW { cbSize: size_of::<HIGHCONTRASTW>() as u32, ..Default::default() };
    unsafe { SystemParametersInfoW(SPI_GETHIGHCONTRAST, c.cbSize, Some(&mut c as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)).is_ok() && c.dwFlags.contains(HCF_HIGHCONTRASTON) }
}

/// Whether Windows itself is to move.
fn animated() -> bool {
    let mut on = BOOL(1);
    unsafe { _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut on as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
    on.as_bool()
}

/// Which of the two that can be pressed is shown right now, and its size.
fn shown() -> Option<(u32, u32)> {
    unsafe {
        let mut info = CURSORINFO { cbSize: size_of::<CURSORINFO>() as u32, ..Default::default() };
        GetCursorInfo(&mut info).ok()?;
        let id = KINDS[..2].iter().map(|k| k.0).find(|id| LoadCursorW(None, PCWSTR(*id as usize as *const u16)).is_ok_and(|c| c == info.hCursor))?;
        Some((id, wide(info.hCursor)))
    }
}

fn run(hear: Receiver<Option<Wish>>) {
    let (mut wish, mut worn): (Option<Wish>, Option<(Wish, Vec<u32>, bool)>) = (None, None);
    let mut presses: Option<Presses> = None;
    let mut set = set_of("", true, 0);
    let (mut lively, mut last, mut still, mut screen) = (false, POINT::default(), 0u32, 0u32);
    let mut held = false;
    // What the arrow is to look like, when that was last looked at, and how often in a row it was another one.
    let (mut ours, mut looked, mut lost) = (0u64, 0u64, 0u32);
    loop {
        let got = if worn.is_some() { hear.recv_timeout(Duration::from_millis(if !lively { 2000 } else if still > 100 { 40 } else { 15 })) } else { hear.recv().map_err(|_| RecvTimeoutError::Disconnected) };
        match got {
            Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {}
            Ok(first) => {
                // Several at once (a change of the look tells more than once) are one.
                let mut anew = false;
                let mut next = Some(first);
                while let Some(one) = next {
                    match one {
                        Some(w) => wish = Some(w),
                        None => anew = true,
                    }
                    next = hear.recv_timeout(Duration::from_millis(60)).ok();
                }
                let Some(w) = wish.clone() else { continue };
                if !w.on || contrast() {
                    if worn.take().is_some() {
                        presses = None;
                        let _one = READING.lock();
                        back();
                    }
                    continue;
                }
                let sizes = sizes();
                lively = w.motion && animated();
                let now = (w.clone(), sizes.clone(), lively);
                if !anew && worn.as_ref() == Some(&now) {
                    continue;
                }
                set = set_of(&w.style, w.dark, w.accent);
                let Some(folder) = files(&w, &set, &sizes, lively) else { continue };
                put_on(&folder);
                presses = None;
                worn = Some(now);
                (ours, looked, lost) = (sign(), ticks(), 0);
                continue;
            }
        }
        if !held && ticks() - looked > 2000 && let Some((w, sizes, _)) = &mut worn {
            looked = ticks();
            if sign() == ours {
                lost = 0;
            } else if lost < 5 {
                // Another program that keeps changing them has its way after a few rounds.
                lost += 1;
                let now = self::sizes();
                if let Some(folder) = files(w, &set, &now, lively) {
                    put_on(&folder);
                    (*sizes, presses, ours) = (now, None, sign());
                }
            }
        }
        if !lively {
            continue;
        }
        let mut at = POINT::default();
        unsafe { _ = GetCursorPos(&mut at) };
        still = if at == last { still.saturating_add(1) } else { 0 };
        last = at;
        // The left button, or the right one for those who have them the other way around: a press is a press.
        let down = unsafe { GetAsyncKeyState(1) < 0 || GetAsyncKeyState(2) < 0 };
        // On a screen with another scale Windows is asked again, so that the cursor is sharp there too.
        if still == 0 && !down {
            let there = dpi(unsafe { MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST) });
            if screen != 0 && there != screen && presses.take().is_some() && let Some((w, sizes, lively)) = &worn && let Some(folder) = files(w, &set, sizes, *lively) {
                put_on(&folder);
                ours = sign();
            }
            screen = there;
        }
        if down == held || OVER.load(Ordering::SeqCst) {
            continue;
        }
        held = down;
        still = 0;
        let Some((id, size)) = shown() else { continue };
        if size == 0 {
            continue;
        }
        if presses.as_ref().is_none_or(|p| p.size != size) {
            presses = Some(Presses::new(&set, size));
        }
        let Some(p) = &presses else { continue };
        let steps = if down { 0..IN.len() } else { IN.len()..IN.len() + OUT.len() };
        for step in steps {
            p.show(id, step);
            std::thread::sleep(Duration::from_millis(if down { 14 } else { 22 }));
        }
        // Pressed on one and let go over the other: both are at rest again.
        if !down {
            KINDS[..2].iter().filter(|k| k.0 != id).for_each(|k| p.show(k.0, IN.len() + OUT.len() - 1));
            (ours, looked) = (sign(), ticks());
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_file_has_every_size_and_a_moving_one_every_picture() {
        let set = super::set_of("Mac", true, 0x0A84FF);
        let one = super::file(&set, super::Kind::Arrow, 0., (4., 3.), &[32, 48]).unwrap();
        assert_eq!(&one[..6], [0, 0, 2, 0, 2, 0]);
        assert_eq!(one.len(), 6 + 32 + (40 + 32 * 32 * 4 + 32 * 4) + (40 + 48 * 48 * 4 + 48 * 8));
        let all = super::moving(vec![one.clone(), one]);
        assert_eq!(u32::from_le_bytes(all[4..8].try_into().unwrap()) as usize, all.len() - 8);
    }
}
