//! Keeps Windows' own notes out of sight while this program shows its own: the bar for the sound and the brightness, and
//! the notification that slides in. They are only moved off the screen, each time they come, and nothing is set for good:
//! when this program ends, however it ends, the next one is where it always was. One that this program does not answer
//! with its own goes back to its place at once, so that nothing is missed.
use crate::base::*;
use std::sync::Mutex;
use std::sync::atomic::{AtomicIsize, AtomicU64, Ordering};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThread, GetCurrentThreadId, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Where they are put: far left of every screen.
const OUT: i32 = -20000;
/// When this program last showed a notification itself, and until when Windows shows its own.
static SHOWN: AtomicU64 = AtomicU64::new(0);
/// Windows shows its notes one after the other, each for some seconds: when several come at once the last is due long after
/// ours was seen. Until then about it is busy with those that were shown here.
static BUSY: AtomicU64 = AtomicU64::new(0);
static LEFT: AtomicU64 = AtomicU64::new(0);
/// How often in a row one of Windows came and nothing of ours did. After two, this program no longer trusts what it reads
/// and leaves them all alone until it has shown one again.
static MISSED: AtomicU64 = AtomicU64::new(0);
/// The notification of Windows that was moved away: which, where it was, and since when.
static MOVED: Mutex<Option<(isize, RECT, u64)>> = Mutex::new(None);
/// The bar for the sound, while it is taken away.
static BAR: Mutex<Option<isize>> = Mutex::new(None);
/// The window of another program that had the keyboard last.
static FRONT: AtomicIsize = AtomicIsize::new(0);

/// This program shows the notification that comes now. `long`: Windows would leave it there longer.
pub fn shown(long: bool) {
    let now = ticks();
    SHOWN.store(now, Ordering::Relaxed);
    // So long each one stands, as it is set in Windows, and the time to come and to go.
    let mut stands = 5u32;
    unsafe { _ = SystemParametersInfoW(SPI_GETMESSAGEDURATION, 0, Some(&mut stands as *mut _ as *mut _), Default::default()) };
    let each = if long { stands.max(25) } else { stands }.min(60) as u64 * 1000 + 3000;
    BUSY.store((BUSY.load(Ordering::Relaxed).max(now) + each).min(now + 180_000), Ordering::Relaxed);
    MISSED.store(0, Ordering::Relaxed);
}

/// Windows shows the one that comes now: it can do with it what this program cannot.
pub fn leave() {
    // Its turn may come only after those that were shown here. Better one of them twice than this one not at all.
    LEFT.store(BUSY.load(Ordering::Relaxed).max(ticks()) + 8000, Ordering::Relaxed);
    back();
}

fn move_to(window: HWND, x: i32, y: i32) {
    unsafe { _ = SetWindowPos(window, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS) }
}

fn back() {
    if let Some((window, was, _)) = MOVED.lock().ok().and_then(|mut m| m.take()) {
        let mut now = RECT::default();
        unsafe { _ = GetWindowRect(HWND(window as _), &mut now) }
        if now.left <= OUT / 2 {
            move_to(HWND(window as _), was.left, was.top);
        }
    }
}

fn program(window: HWND) -> String {
    leaf(&crate::tasks::program_of(window)).to_lowercase()
}

fn screen_of(window: HWND) -> RECT {
    let mut about = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe { _ = GetMonitorInfoW(MonitorFromWindow(window, MONITOR_DEFAULTTOPRIMARY), &mut about) }
    about.rcMonitor
}

/// Hears when windows of this one's program move: only of the two programs of Windows that show such things. To hear it of
/// every program would wake this thread with each step of any window and of the mouse.
unsafe fn follow(window: HWND) {
    thread_local!(static HEARD: std::cell::RefCell<Vec<(u32, HWINEVENTHOOK)>> = const { std::cell::RefCell::new(Vec::new()) });
    unsafe {
        let mut id = 0;
        GetWindowThreadProcessId(window, Some(&mut id));
        HEARD.with_borrow_mut(|all| {
            if id == 0 || all.iter().any(|h| h.0 == id) {
                return;
            }
            // Programs that ended are let go; there are never more than a handful.
            if all.len() > 5 {
                _ = UnhookWinEvent(all.remove(0).1);
            }
            all.push((id, SetWinEventHook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE, None, Some(came), id, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS)));
        });
    }
}

unsafe extern "system" fn came(_: HWINEVENTHOOK, event: u32, window: HWND, object: i32, child: i32, _: u32, _: u32) {
    if object != 0 || child != 0 || window.is_invalid() || !crate::pop::own() {
        return;
    }
    unsafe {
        if event == EVENT_SYSTEM_FOREGROUND {
            return front(window);
        }
        let mut class = [0u16; 40];
        let n = GetClassNameW(window, &mut class) as usize;
        let class = String::from_utf16_lossy(&class[..n]);
        if matches!(class.as_str(), "Windows.UI.Core.CoreWindow" | "XamlExplorerHostIslandWindow") {
            follow(window);
        }
        match class.as_str() {
            "Windows.UI.Core.CoreWindow" if matches!(event, EVENT_OBJECT_UNCLOAKED | EVENT_OBJECT_SHOW | EVENT_OBJECT_LOCATIONCHANGE) => banner(window),
            "XamlExplorerHostIslandWindow" => bar(window, event),
            _ => {}
        }
    }
}

/// When a panel of this program closes, Windows gives the keyboard to the next window, and that can be the notification
/// that was moved off the screen: nobody would see where the keys go. The program that was used before gets it back.
unsafe fn front(window: HWND) {
    unsafe {
        let mut r = RECT::default();
        if GetWindowRect(window, &mut r).is_ok() && r.left > OUT / 2 || IsIconic(window).as_bool() {
            FRONT.store(window.0 as isize, Ordering::Relaxed);
            return;
        }
        let before = HWND(FRONT.load(Ordering::Relaxed) as _);
        crate::tasks::show(if IsWindowVisible(before).as_bool() { before } else { GetShellWindow() }.0 as isize);
    }
}

/// The keyboard is this window's, also when Windows would rather leave it with another program.
pub fn take(window: HWND) {
    unsafe {
        if !SetForegroundWindow(window).as_bool() || GetForegroundWindow() != window {
            let front = GetWindowThreadProcessId(GetForegroundWindow(), None);
            let own = GetCurrentThreadId();
            _ = AttachThreadInput(own, front, true);
            _ = BringWindowToTop(window);
            _ = SetForegroundWindow(window);
            _ = AttachThreadInput(own, front, false);
        }
        _ = SetFocus(Some(window));
    }
}

/// Before a window of this program hides: as long as it has the front it may hand it on, and it goes to the program that
/// was used before, not to whatever Windows finds next.
pub fn hand(window: HWND) {
    unsafe {
        let before = HWND(FRONT.load(Ordering::Relaxed) as _);
        if GetForegroundWindow() == window && IsWindowVisible(before).as_bool() && !IsIconic(before).as_bool() {
            _ = SetForegroundWindow(before);
        }
    }
}

/// A notification slides in: a window of Windows' own shell that is not as tall as the screen (that would be the list
/// of the notifications, or the calendar) and that did not take the keyboard.
unsafe fn banner(window: HWND) {
    unsafe {
        let mut r = RECT::default();
        if GetWindowRect(window, &mut r).is_err() || r.left <= OUT / 2 || r.right - r.left < 100 || GetForegroundWindow() == window {
            return;
        }
        let mut cloaked = 0u32;
        _ = windows::Win32::Graphics::Dwm::DwmGetWindowAttribute(window, windows::Win32::Graphics::Dwm::DWMWA_CLOAKED, &mut cloaked as *mut _ as *mut _, 4);
        let whole = screen_of(window);
        if cloaked != 0 || (r.bottom - r.top) * 10 > (whole.bottom - whole.top) * 8 || program(window) != "shellexperiencehost.exe" {
            return;
        }
        let now = ticks();
        if now < LEFT.load(Ordering::Relaxed) || MISSED.load(Ordering::Relaxed) >= 2 || !crate::notes::reads() {
            return;
        }
        if let Ok(mut moved) = MOVED.lock() {
            let since = moved.filter(|m| m.0 == window.0 as isize).map_or(now, |m| m.2);
            *moved = Some((window.0 as isize, r, since));
        }
        move_to(window, OUT, r.top);
    }
}

/// The bar for the sound or the brightness: a small window at the lower middle that never takes the keyboard. It is
/// taken away when this program knows what it wants to say, and says it itself.
unsafe fn bar(window: HWND, event: u32) {
    unsafe {
        let taken = BAR.lock().is_ok_and(|b| *b == Some(window.0 as isize));
        if event == EVENT_OBJECT_HIDE {
            if taken && let Ok(mut b) = BAR.lock() {
                *b = None;
            }
            return;
        }
        if !matches!(event, EVENT_OBJECT_SHOW | EVENT_OBJECT_LOCATIONCHANGE) || !IsWindowVisible(window).as_bool() {
            return;
        }
        let (mut r, whole) = (RECT::default(), screen_of(window));
        let more = GetWindowLongW(window, GWL_EXSTYLE) as u32;
        if GetWindowRect(window, &mut r).is_err() || r.left <= OUT / 2 || more & WS_EX_NOACTIVATE.0 == 0 || more & WS_EX_TOOLWINDOW.0 == 0 {
            return;
        }
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let middle = (r.left + r.right - whole.left - whole.right).abs() / 2 < (whole.right - whole.left) / 20;
        if w * 2 > whole.right - whole.left || h * 5 > whole.bottom - whole.top || !middle {
            return;
        }
        if !taken {
            if event != EVENT_OBJECT_SHOW || !crate::pop::heard() {
                return;
            }
            if let Ok(mut b) = BAR.lock() {
                *b = Some(window.0 as isize);
            }
        }
        move_to(window, OUT, r.top);
    }
}

/// Listens on a thread of its own, so that what comes is gone before it is seen.
pub fn start() {
    std::thread::spawn(|| unsafe {
        let _com = Com::start();
        // What Windows shows has to be gone before the next picture of the screen, also while the PC is busy. This thread
        // sleeps nearly always and does next to nothing when it wakes.
        _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
        FRONT.store(GetForegroundWindow().0 as isize, Ordering::Relaxed);
        let hooks = [(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND), (EVENT_OBJECT_SHOW, EVENT_OBJECT_HIDE), (EVENT_OBJECT_UNCLOAKED, EVENT_OBJECT_UNCLOAKED)];
        for (from, to) in hooks {
            SetWinEventHook(from, to, None, Some(came), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
        }
        SetTimer(None, 0, 150, None);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            if m.message == WM_TIMER {
                // Nothing of ours came for it: Windows' own is shown after all.
                let waits = MOVED.lock().ok().and_then(|m| *m);
                if let Some((_, _, since)) = waits.filter(|w| ticks() - w.2 > 900) {
                    if (SHOWN.load(Ordering::Relaxed) + 2500).max(BUSY.load(Ordering::Relaxed)) < since {
                        LEFT.store(ticks() + 6000, Ordering::Relaxed);
                        MISSED.fetch_add(1, Ordering::Relaxed);
                        back();
                    } else if let Ok(mut moved) = MOVED.lock() {
                        *moved = None;
                    }
                }
            }
            DispatchMessageW(&m);
        }
    });
}
