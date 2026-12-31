//! The shadow under the notch, the dock and the panels, for whoever wants one (Settings, Style, "Shadow"). A window of
//! ours ends right at its shape, so the shadow lies in a window of its own beneath it, which no press ever meets. It comes
//! softly once a shape has arrived, follows it while it changes, and is gone the moment it leaves.

use crate::base::ticks;
use crate::glide::hwnd;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Mutex, Once};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

/// One shape in points of its window: left, top, right, bottom, and how round.
pub type Shape = [f32; 5];

/// How far down it lies, how soft it is and how dark, in points of the screen.
#[derive(Clone, Copy, PartialEq, Default)]
pub struct Soft {
    pub y: f32,
    pub blur: f32,
    pub a: f32,
}

#[derive(Default)]
struct Told {
    shapes: Vec<Shape>,
    soft: Soft,
    /// Not before then: the shape is still on its way.
    from: u64,
}

struct Lies {
    own: isize,
    /// What it was drawn for, and where.
    drawn: (Vec<Shape>, Soft),
    corner: (i32, i32),
    alpha: f32,
    window: RECT,
}

static TOLD: Mutex<Option<HashMap<isize, Told>>> = Mutex::new(None);
static THREAD: AtomicU32 = AtomicU32::new(0);
const CLASS: windows::core::PCWSTR = w!("DocktShade");

/// This window shows these shapes now. None at all: whatever lay beneath it goes.
pub fn lies(window: HWND, shapes: Vec<Shape>, soft: Soft, wait: u64) {
    let key = window.0 as isize;
    {
        let mut told = TOLD.lock().unwrap_or_else(|e| e.into_inner());
        // Nobody wants a shadow: nothing runs for it.
        if shapes.is_empty() || soft.a <= 0. {
            match told.as_mut().and_then(|t| t.get_mut(&key)) {
                Some(t) if !t.shapes.is_empty() => t.shapes.clear(),
                _ => return,
            }
        } else {
            let t = told.get_or_insert_default().entry(key).or_default();
            if t.shapes == shapes && t.soft == soft && wait == 0 {
                return;
            }
            let from = if wait > 0 { ticks() + wait } else { t.from };
            *t = Told { shapes, soft, from };
        }
    }
    static BEGUN: Once = Once::new();
    BEGUN.call_once(|| _ = std::thread::spawn(run));
    let thread = THREAD.load(Relaxed);
    if thread != 0 {
        unsafe { _ = PostThreadMessageW(thread, WM_APP, WPARAM(0), LPARAM(0)) };
    }
}

unsafe extern "system" fn handle(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if message == WM_NCHITTEST { LRESULT(HTTRANSPARENT as isize) } else { unsafe { DefWindowProcW(window, message, w, l) } }
}

fn run() {
    unsafe {
        let class = WNDCLASSW { lpfnWndProc: Some(handle), hInstance: GetModuleHandleW(None).unwrap_or_default().into(), lpszClassName: CLASS, ..Default::default() };
        RegisterClassW(&class);
        let mut m = MSG::default();
        // So that it can be written to from now on.
        _ = PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE);
        THREAD.store(GetCurrentThreadId(), Relaxed);
        let mut all: HashMap<isize, Lies> = HashMap::new();
        loop {
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                _ = DispatchMessageW(&m);
            }
            let wait = step(&mut all);
            MsgWaitForMultipleObjects(None, false, wait, QS_ALLINPUT);
        }
    }
}

/// One look at all of them. Back comes how long nothing has to be done.
unsafe fn step(all: &mut HashMap<isize, Lies>) -> u32 {
    unsafe {
        let now = ticks();
        let mut told = TOLD.lock().unwrap_or_else(|e| e.into_inner());
        let Some(told) = told.as_mut() else { return u32::MAX };
        told.retain(|w, _| IsWindow(Some(hwnd(*w))).as_bool());
        all.retain(|w, l| told.contains_key(w) || { _ = DestroyWindow(hwnd(l.own)); false });
        // At rest it only looks now and then whether a window was moved or hidden without being drawn.
        let mut wait = if told.values().any(|t| !t.shapes.is_empty()) { 150 } else { u32::MAX };
        for (&key, t) in told.iter() {
            let window = hwnd(key);
            let mut at = RECT::default();
            let there = !t.shapes.is_empty() && IsWindowVisible(window).as_bool() && GetWindowRect(window, &mut at).is_ok();
            let Some(l) = all.get_mut(&key) else {
                if there && let Some(own) = made() {
                    all.insert(key, Lies { own, drawn: Default::default(), corner: (0, 0), alpha: 0., window: at });
                    wait = 1;
                }
                continue;
            };
            let own = hwnd(l.own);
            // Moved as a whole: it is on its way somewhere, and the shadow is there again when it stands.
            let went = there && at != l.window;
            l.window = at;
            if !there || went {
                if l.alpha > 0. {
                    l.alpha = 0.;
                    _ = ShowWindow(own, SW_HIDE);
                }
                if went {
                    wait = wait.min(60);
                }
                continue;
            }
            if now < t.from {
                if l.alpha > 0. {
                    l.alpha = 0.;
                    _ = ShowWindow(own, SW_HIDE);
                }
                wait = wait.min((t.from - now) as u32 + 1);
                continue;
            }
            let anew = l.drawn.0 != t.shapes || l.drawn.1 != t.soft;
            let grows = l.alpha < 1.;
            if !anew && !grows {
                if GetWindow(window, GW_HWNDNEXT).ok() != Some(own) {
                    under(own, window);
                }
                continue;
            }
            l.alpha = (l.alpha + 0.1).min(1.);
            if anew {
                if let Some(corner) = draw(own, &t.shapes, t.soft, (at.left, at.top), l.alpha) {
                    l.corner = corner;
                    l.drawn = (t.shapes.clone(), t.soft);
                }
            } else {
                let to = POINT { x: at.left + l.corner.0, y: at.top + l.corner.1 };
                let mix = mixed(l.alpha);
                _ = UpdateLayeredWindow(own, None, Some(&to), None, None, None, COLORREF(0), Some(&mix), ULW_ALPHA);
            }
            if !IsWindowVisible(own).as_bool() {
                under(own, window);
                _ = ShowWindow(own, SW_SHOWNOACTIVATE);
            }
            wait = wait.min(if l.alpha < 1. { 15 } else { 150 });
        }
        wait
    }
}

/// Right beneath its window, wherever that lies.
unsafe fn under(own: HWND, window: HWND) {
    unsafe { _ = SetWindowPos(own, Some(window), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOSENDCHANGING) };
}

fn mixed(alpha: f32) -> BLENDFUNCTION {
    BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: (crate::rules::ease(alpha) * 255.) as u8, AlphaFormat: AC_SRC_ALPHA as u8 }
}

fn made() -> Option<isize> {
    unsafe {
        let style = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TRANSPARENT;
        let own = CreateWindowExW(style, CLASS, None, WS_POPUP, 0, 0, 1, 1, None, None, Some(GetModuleHandleW(None).unwrap_or_default().into()), None).ok()?;
        Some(own.0 as isize)
    }
}

/// How far a point lies outside a shape; less than nothing: within.
fn beyond(s: &Shape, x: f32, y: f32) -> f32 {
    let (hw, hh) = ((s[2] - s[0]) / 2., (s[3] - s[1]) / 2.);
    let round = s[4].min(hw).min(hh);
    let (dx, dy) = ((x - s[0] - hw).abs() - hw + round, (y - s[1] - hh).abs() - hh + round);
    dx.max(0.).hypot(dy.max(0.)) + dx.max(dy).min(0.) - round
}

/// How dark it is at a point, 0 to 1: darkest at the edge, gone at `blur`. Nothing within a shape, or glass would turn grey.
fn dark(shapes: &[Shape], soft: Soft, x: f32, y: f32) -> f32 {
    let (mut much, mut open) = (0f32, 1f32);
    for s in shapes {
        let far = beyond(s, x, y - soft.y);
        let part = (1. - (far + soft.blur * 0.25).max(0.) / (soft.blur * 1.25)).clamp(0., 1.);
        much = much.max(part * part * (3. - 2. * part));
        open = open.min((beyond(s, x, y) + 0.5).clamp(0., 1.));
    }
    much * open * soft.a
}

/// Draws it anew and says where it begins, seen from the corner of its window.
unsafe fn draw(own: HWND, shapes: &[Shape], soft: Soft, at: (i32, i32), alpha: f32) -> Option<(i32, i32)> {
    let edge = |f: fn(f32, f32) -> f32, n: usize, start: f32| shapes.iter().map(|s| s[n]).fold(start, f);
    let (l, t) = ((edge(f32::min, 0, f32::MAX) - soft.blur).floor(), (edge(f32::min, 1, f32::MAX) - soft.blur + soft.y.min(0.)).floor());
    let (r, b) = ((edge(f32::max, 2, f32::MIN) + soft.blur).ceil(), (edge(f32::max, 3, f32::MIN) + soft.blur + soft.y.max(0.)).ceil());
    let (w, h) = ((r - l) as i32, (b - t) as i32);
    if !(1..=8000).contains(&w) || !(1..=8000).contains(&h) {
        return None;
    }
    unsafe {
        let head = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut bits = std::ptr::null_mut();
        let map = CreateDIBSection(None, &head, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        let all = std::slice::from_raw_parts_mut(bits as *mut u32, (w * h) as usize);
        for (y, row) in all.chunks_exact_mut(w as usize).enumerate() {
            for (x, p) in row.iter_mut().enumerate() {
                *p = ((dark(shapes, soft, l + x as f32 + 0.5, t + y as f32 + 0.5) * 255.) as u32) << 24;
            }
        }
        let ours = CreateCompatibleDC(None);
        let was = SelectObject(ours, map.into());
        let (to, size, from, mix) = (POINT { x: at.0 + l as i32, y: at.1 + t as i32 }, SIZE { cx: w, cy: h }, POINT::default(), mixed(alpha));
        let fine = UpdateLayeredWindow(own, None, Some(&to), Some(&size), Some(ours), Some(&from), COLORREF(0), Some(&mix), ULW_ALPHA).is_ok();
        SelectObject(ours, was);
        _ = DeleteDC(ours);
        _ = DeleteObject(map.into());
        fine.then_some((l as i32, t as i32))
    }
}
