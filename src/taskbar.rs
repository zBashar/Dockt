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
        if let Ok(main) = FindWindowW(w!("Shell_TrayWnd"), None) {
            all.push(main);
        }
        let mut last = None;
        while let Ok(next) = FindWindowExW(None, last, w!("Shell_SecondaryTrayWnd"), None) {
            all.push(next);
            last = Some(next);
        }
    }
    all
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
        set_state(ABS_AUTOHIDE);
    }
    keep_hidden();
}

/// Windows shows its taskbar again by itself now and then, for instance when its Start menu opens.
pub fn keep_hidden() {
    if !away() {
        return;
    }
    // Only the one on the main screen, where the bar is. On other screens the taskbar of Windows stays, hiding itself.
    for bar in bars().into_iter().take(1) {
        unsafe {
            if IsWindowVisible(bar).as_bool() {
                _ = ShowWindow(bar, SW_HIDE);
            }
        }
    }
}

pub fn restore() {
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

/// Starts the second run that waits for this one to end.
pub fn guard() {
    let id = unsafe { GetCurrentProcessId() };
    open(own_path(), &format!("--guard {id}"));
}

/// The second run: waits until the program with this number has ended, however it ended, then brings the taskbar back.
pub fn wait_for(id: u32) {
    unsafe {
        if let Ok(process) = OpenProcess(PROCESS_SYNCHRONIZE, false, id) {
            WaitForSingleObject(process, INFINITE);
            _ = CloseHandle(process);
        }
    }
    // A new run may have started in the meantime (an update restarts the program). Then the taskbar stays away.
    std::thread::sleep(std::time::Duration::from_millis(1500));
    if unsafe { FindWindowW(crate::bar::CLASS, None) }.is_err() {
        restore();
    }
}
