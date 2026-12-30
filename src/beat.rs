//! The beat of everything that moves. A timer of Windows ticks about 64 times a second at best and not evenly, which
//! shows as small jumps on a fast screen. So one thread waits for each new picture of the screen and then tells every
//! window that is moving to draw its next step: once for each picture the screen shows, never more, never piling up.
use std::sync::{Condvar, Mutex};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::UpdateWindow;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL};
use windows::core::{s, w};
use windows::Win32::UI::WindowsAndMessaging::{GetClassNameW, IsWindow, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_TIMER};

static MOVING: Mutex<Vec<(isize, usize)>> = Mutex::new(Vec::new());
static WAKE: Condvar = Condvar::new();
/// How the steps went, for each window: how many, how long together and the longest, in thousandths of a millisecond,
/// and how many took longer than a picture of a screen that shows 120 a second.
static TOLD: Mutex<Vec<(isize, u64, u64, u64, u64)>> = Mutex::new(Vec::new());

/// Waits for the next picture of the screen. Newer Windows has a clock of its own for that, which follows the quickest
/// screen in use; before, the compositor could only be asked to finish the picture it is at.
fn wait() -> bool {
    type Clock = unsafe extern "system" fn(u32, *const isize, u32) -> u32;
    static CLOCK: std::sync::OnceLock<Option<Clock>> = std::sync::OnceLock::new();
    let clock = CLOCK.get_or_init(|| unsafe {
        let library = LoadLibraryW(w!("dcomp.dll")).ok()?;
        GetProcAddress(library, s!("DCompositionWaitForCompositorClock")).map(|f| std::mem::transmute::<unsafe extern "system" fn() -> isize, Clock>(f))
    });
    match clock {
        // 0: a new picture; anything else: no screen is being drawn.
        Some(clock) => unsafe { clock(0, std::ptr::null(), 50) == 0 },
        None => unsafe { DwmFlush() }.is_ok(),
    }
}

fn run() {
    // The beat only waits and passes on: it must never stand in a queue behind work.
    unsafe { _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL) };
    loop {
        let moving = {
            let mut m = MOVING.lock().unwrap_or_else(|e| e.into_inner());
            while m.is_empty() {
                m = WAKE.wait(m).unwrap_or_else(|e| e.into_inner());
            }
            m.clone()
        };
        let before = std::time::Instant::now();
        if !wait() || before.elapsed().as_micros() < 300 {
            // No pictures are being put together (a locked screen, a remote one): a plain rest instead.
            std::thread::sleep(std::time::Duration::from_millis(7));
        }
        let mut drawn: Vec<isize> = Vec::with_capacity(moving.len());
        for (window, id) in moving {
            let began = std::time::Instant::now();
            let heard = unsafe { SendMessageTimeoutW(HWND(window as _), WM_TIMER, WPARAM(id), LPARAM(0), SMTO_ABORTIFHUNG, 200, None) };
            // A window that is gone is let go. One that only took long over a step keeps its beat.
            if heard.0 == 0 && !unsafe { IsWindow(Some(HWND(window as _))) }.as_bool() {
                MOVING.lock().unwrap_or_else(|e| e.into_inner()).retain(|m| *m != (window, id));
                continue;
            }
            // What the step asked to be drawn is drawn now. Left to the queue of the window it would wait behind everything
            // else that is in it, and come late or together with the next step.
            if !drawn.contains(&window) {
                drawn.push(window);
                unsafe { _ = UpdateWindow(HWND(window as _)) };
            }
            let took = began.elapsed().as_micros() as u64;
            crate::pace::step(took, || format!("step {}", crate::tasks::class_of(HWND(window as _))));
            let mut told = TOLD.lock().unwrap_or_else(|e| e.into_inner());
            let at = match told.iter().position(|t| t.0 == window) {
                Some(at) => at,
                None => {
                    told.push((window, 0, 0, 0, 0));
                    told.len() - 1
                }
            };
            let t = &mut told[at];
            t.1 += 1;
            t.2 += took;
            t.3 = t.3.max(took);
            t.4 += (took > 8_333) as u64;
        }
    }
}

/// From now on the window hears `WM_TIMER` with this number for every picture of the screen, until `off`.
pub fn on(window: HWND, id: usize) {
    static STARTED: std::sync::Once = std::sync::Once::new();
    STARTED.call_once(|| {
        std::thread::spawn(run);
    });
    let mut m = MOVING.lock().unwrap_or_else(|e| e.into_inner());
    if !m.contains(&(window.0 as isize, id)) {
        m.push((window.0 as isize, id));
        WAKE.notify_all();
    }
}

/// Whether the window hears this beat now.
pub fn moves(window: HWND, id: usize) -> bool {
    MOVING.lock().unwrap_or_else(|e| e.into_inner()).contains(&(window.0 as isize, id))
}

pub fn off(window: HWND, id: usize) {
    MOVING.lock().unwrap_or_else(|e| e.into_inner()).retain(|m| *m != (window.0 as isize, id));
}

/// How the steps of every window went so far, a line each: "DocktDock steps 120 mean 0.84 longest 3.10 late 0",
/// in milliseconds. "late" counts the steps that took longer than a picture of a screen that shows 120 a second.
pub fn told() -> String {
    let mut told = TOLD.lock().unwrap_or_else(|e| e.into_inner());
    let mut lines = String::new();
    for t in told.iter().filter(|t| t.1 > 0) {
        let mut name = [0u16; 64];
        let n = unsafe { GetClassNameW(HWND(t.0 as _), &mut name) }.max(0) as usize;
        lines += &format!("{} steps {} mean {:.2} longest {:.2} late {}\r\n", String::from_utf16_lossy(&name[..n]), t.1, t.2 as f64 / t.1 as f64 / 1000., t.3 as f64 / 1000., t.4);
    }
    told.clear();
    lines
}
