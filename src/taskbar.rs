//! Windows' own taskbar: put away while this program runs, and always brought back.
//!
//! Nothing of Windows is changed for good. The taskbar is told to hide itself and its window is hidden; what it was set
//! to before is written to a small file first. `restore` undoes both and may be called any number of times. It runs when
//! the program quits, when Windows signs out, from a second small run of the program that waits for the first to end
//! (so a crash or a kill brings the taskbar back too), at every start, and by hand with `Dockt.exe --restore`.
use crate::base::*;
use crate::settings::folder;
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

fn note() -> String {
    join(&folder(), "taskbar.txt")
}

fn bars() -> Vec<HWND> {
    let mut all = Vec::new();
    unsafe {
        // For a moment there can be one of ours in its place (tray.rs).
        let mut last = None;
        while let Ok(main) = FindWindowExW(None, last, w!("Shell_TrayWnd"), None) {
            let mut id = 0;
            GetWindowThreadProcessId(main, Some(&mut id));
            if id != GetCurrentProcessId() {
                all.push(main);
                break;
            }
            last = Some(main);
        }
        let mut last = None;
        while let Ok(next) = FindWindowExW(None, last, w!("Shell_SecondaryTrayWnd"), None) {
            all.push(next);
            last = Some(next);
        }
    }
    all
}

/// The taskbar of Windows itself; 0: there is none.
pub fn main() -> isize {
    bars().first().map_or(0, |b| b.0 as isize)
}

fn state() -> u32 {
    let mut data = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, ..Default::default() };
    unsafe { SHAppBarMessage(ABM_GETSTATE, &mut data) as u32 }
}

fn set_state(state: u32) {
    let Some(&main) = bars().first() else { return };
    let mut data = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: main, lParam: LPARAM(state as isize), ..Default::default() };
    unsafe { SHAppBarMessage(ABM_SETSTATE, &mut data) };
}

/// Whether Windows' taskbar can be seen now.
pub fn showing() -> bool {
    bars().first().is_some_and(|&b| unsafe { IsWindowVisible(b).as_bool() })
}

/// Whether this program has put it away and not brought it back yet.
pub fn away() -> bool {
    exists(&note())
}

pub fn hide() {
    if bars().is_empty() {
        return;
    }
    if !away() {
        // What it was set to goes into the file before anything is touched.
        if std::fs::write(note(), state().to_string()).is_err() {
            return;
        }
    }
    // Also when it is put away already: Windows' desktop may have begun anew since, with the taskbar as it was before.
    set_state(ABS_AUTOHIDE);
    keep_hidden();
}

/// Windows' desktop began anew and its taskbar with it, as it was set before: it would keep its strip of the screen.
pub fn again() {
    if away() && !bars().is_empty() {
        set_state(ABS_AUTOHIDE);
        keep_hidden();
    }
}

/// Windows shows its taskbar again by itself now and then, for instance when its Start menu opens.
pub fn keep_hidden() {
    if !away() || glimpsing() {
        return;
    }
    // On every screen: a taskbar that only hides itself slides out again when a window asks for attention.
    for bar in bars() {
        unsafe {
            if IsWindowVisible(bar).as_bool() {
                _ = ShowWindow(bar, SW_HIDE);
            }
        }
    }
}

/// The taskbar of Windows is let out for a moment, so that the icons by its clock can be reached.
static GLIMPSE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Shows the taskbar of Windows with its hidden icons open. It goes away again by itself once the mouse and the
/// keyboard have left it.
pub fn glimpse() {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    let Some(&main) = bars().first() else { return };
    GLIMPSE.store(ticks().max(1), std::sync::atomic::Ordering::Relaxed);
    unsafe {
        _ = ShowWindow(main, SW_SHOWNOACTIVATE);
        // Windows + B puts the keyboard on the first of the icons by the clock, which also slides the taskbar in.
        let key = |k: VIRTUAL_KEY, up: bool| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: k, dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, dwExtraInfo: 0x446F_636B, ..Default::default() } } };
        SendInput(&[key(VK_LWIN, false), key(VIRTUAL_KEY(0x42), false), key(VIRTUAL_KEY(0x42), true), key(VK_LWIN, true)], size_of::<INPUT>() as i32);
    }
}

/// Whether the taskbar is out for a moment. It ends when neither the mouse nor the keyboard is on anything of it.
pub fn glimpsing() -> bool {
    use std::sync::atomic::Ordering::Relaxed;
    let since = GLIMPSE.load(Relaxed);
    if since == 0 {
        return false;
    }
    let busy = unsafe {
        let mut at = POINT::default();
        _ = GetCursorPos(&mut at);
        let mut place = RECT::default();
        let on_it = bars().first().is_some_and(|&b| GetWindowRect(b, &mut place).is_ok() && at.x >= place.left && at.x < place.right && at.y >= place.top - 8 && at.y < place.bottom);
        // What opens from the icons belongs to Windows' own shell, or is a menu of the program behind an icon.
        let mut name = [0u16; 64];
        GetClassNameW(GetForegroundWindow(), &mut name);
        let front = text(&name);
        on_it || ["Shell_TrayWnd", "TopLevelWindowForOverflowXamlIsland", "NotifyIconOverflowWindow", "Xaml_WindowedPopupClass", "#32768"].contains(&front.as_str())
    };
    if busy {
        GLIMPSE.store(ticks(), Relaxed);
    } else if ticks() - since > 2500 {
        GLIMPSE.store(0, Relaxed);
        return false;
    }
    true
}

pub fn restore() {
    // The colours of the screens too, if this program had warmed them.
    crate::system::set_warm(false);
    back();
}

/// Windows' own taskbar alone.
pub fn back() {
    let Ok(was) = std::fs::read_to_string(note()) else { return };
    set_state(was.trim().parse().unwrap_or(0));
    for bar in bars() {
        unsafe { _ = ShowWindow(bar, SW_SHOWNOACTIVATE) }
    }
    // The file goes only when the taskbar is there again. Without a taskbar to bring back (Windows is restarting its
    // shell), the next start tries again.
    if bars().is_empty() || showing() {
        _ = std::fs::remove_file(note());
    }
}

/// Said by every run that shows the bar, from its first moment to its last. A slow PC may need seconds from there
/// to its window, and in that time the run that watches over the one before must not put the taskbar back: the two
/// would cross, and the taskbar's own setting would be lost.
pub fn here() {
    unsafe {
        // Never closed: it goes with the run.
        _ = CreateMutexW(None, false, w!("Local\\DocktBarRuns"));
    }
}

/// Whether a run that shows the bar is there, with or without its window.
pub fn running() -> bool {
    unsafe {
        let Ok(sign) = windows::Win32::System::Threading::CreateMutexW(None, false, w!("Local\\DocktBarRuns")) else { return false };
        let there = windows::Win32::Foundation::GetLastError() == windows::Win32::Foundation::ERROR_ALREADY_EXISTS;
        _ = CloseHandle(sign);
        there
    }
}

/// Starts the second run that waits for this one to end.
pub fn guard() {
    let id = unsafe { GetCurrentProcessId() };
    open(own_path(), &format!("--guard {id}"));
}

/// Whether a program that ended with this number stopped on a fault of its own. Ended from outside, closed or signed out it
/// did not.
fn fault(code: u32) -> bool {
    code >> 28 == 0xC && !matches!(code, 0xC000_013A | 0xC000_0142)
}

/// The second run: waits until the program with this number has ended, however it ended, then brings the taskbar back.
pub fn wait_for(id: u32) {
    let (began, mut code) = (ticks(), 0u32);
    unsafe {
        if let Ok(process) = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, false, id) {
            WaitForSingleObject(process, INFINITE);
            _ = GetExitCodeProcess(process, &mut code);
            _ = CloseHandle(process);
        }
    }
    // A new run may have started in the meantime (an update restarts the program). Then the taskbar stays away.
    std::thread::sleep(std::time::Duration::from_millis(1500));
    if unsafe { FindWindowW(crate::bar::CLASS, None) }.is_err() && !running() {
        // Dockt was the desktop, and no other is there. Windows starts its desktop again by itself when that ended
        // badly, and Dockt counts such starts (`shell::asked`). When it does not come, or was closed, Windows' own
        // desktop does. Never while Windows signs the person out.
        if crate::shell::wanted() && !crate::shell::windows_own() {
            for _ in 0..16 {
                std::thread::sleep(std::time::Duration::from_millis(250));
                if running() {
                    return;
                }
            }
            crate::cursor::restore();
            restore();
            return crate::shell::windows_desktop();
        }
        // It stopped on a fault of its own after it had run for a while: nobody should have to start it again by hand.
        if fault(code) && ticks() - began > 60_000 {
            open(own_path(), "--run");
            for _ in 0..40 {
                std::thread::sleep(std::time::Duration::from_millis(250));
                if running() {
                    return;
                }
            }
        }
        crate::cursor::restore();
        restore();
    }
}
