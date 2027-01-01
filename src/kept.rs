//! Files are copied, moved and put into the bin by Kept, our file explorer, when it runs: with its own small window for
//! the progress and the questions. Without it, or when it says no, everything goes Windows' own way.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use windows::Win32::Foundation::*;
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

/// How many times Kept took one over, for the tests.
pub static TOOK: AtomicU32 = AtomicU32::new(0);
/// When something was handed over last.
static GIVEN: AtomicU64 = AtomicU64::new(0);

/// Whether something was handed over just now: a window that comes to the front then, without a press, is Kept's.
pub fn just_now() -> bool {
    crate::base::ticks().saturating_sub(GIVEN.load(Ordering::Relaxed)) < 4000
}

/// True: Kept does it. It answers at once and works on by itself; the folders are watched anyway.
/// `what`: "copy", "move" or "recycle", the last without a folder.
pub fn does(what: &str, folder: &str, paths: &[String]) -> bool {
    if paths.is_empty() || !paths.iter().all(|p| ours(p)) {
        return false;
    }
    unsafe {
        let Ok(home) = FindWindowW(w!("KeptHome"), None) else { return false };
        let mut process = 0;
        GetWindowThreadProcessId(home, Some(&mut process));
        // Its questions are to be seen in front.
        _ = AllowSetForegroundWindow(process);
        let text: Vec<u16> = format!("{what}\n{folder}\n{}", paths.join("\n")).encode_utf16().collect();
        // The very same once more within a moment is the same wish heard twice: it is being done already.
        static LAST: std::sync::Mutex<(u64, Vec<u16>)> = std::sync::Mutex::new((0, Vec::new()));
        let now = crate::base::ticks();
        if let Ok(last) = LAST.lock()
            && last.1 == text
            && now.saturating_sub(last.0) < 1500
        {
            return true;
        }
        let about = COPYDATASTRUCT { dwData: 2, cbData: (text.len() * 2) as u32, lpData: text.as_ptr() as *mut _ };
        let mut answer = 0usize;
        // Its window can be there before the answer.
        GIVEN.store(crate::base::ticks(), Ordering::Relaxed);
        let sent = SendMessageTimeoutW(home, WM_COPYDATA, WPARAM(0), LPARAM(&about as *const _ as isize), SMTO_ABORTIFHUNG, 5000, Some(&mut answer));
        // It has the message and only answers late: never done a second time by Windows.
        let took = if sent.0 == 0 { GetLastError() == ERROR_TIMEOUT && !IsHungAppWindow(home).as_bool() } else { answer == 2 };
        if took {
            TOOK.fetch_add(1, Ordering::Relaxed);
            if let Ok(mut last) = LAST.lock() {
                *last = (now, text);
            }
        }
        took
    }
}

/// Whether it is a real file that will still be there in a moment. What a program hands out of its own temporary folder
/// (one taken out of an archive, a picture out of a browser) goes as soon as it was let go: that is copied at once.
fn ours(path: &str) -> bool {
    // Both by their long names: the one of the temporary folder is often written short.
    let Ok(real) = std::fs::canonicalize(path) else { return false };
    let passing = std::fs::canonicalize(std::env::temp_dir()).is_ok_and(|t| real.starts_with(t));
    !passing && !path.contains(['\n', '\r']) && std::path::Path::new(path).is_absolute() && !path.to_lowercase().contains("\\$recycle.bin\\")
}
