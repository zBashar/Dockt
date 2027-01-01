//! How this start went, step by step, in %LOCALAPPDATA%\Dockt\start.txt: when Windows was turned on, when the person
//! signed in, when Windows ran the program, and how long each step took. A start that comes late on someone's PC can
//! be read there. The last few starts are kept, those that left at once and why as well. No names, no titles.
use crate::base::*;
use std::sync::Mutex;
use windows::Win32::Foundation::*;
use windows::Win32::System::RemoteDesktop::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::*;

const KEPT: usize = 8;
static STEPS: Mutex<Option<(u64, String)>> = Mutex::new(None);

/// Tenths of a microsecond since 1601, the way Windows counts.
fn now() -> u64 {
    whole(unsafe { GetSystemTimePreciseAsFileTime() })
}

fn whole(t: FILETIME) -> u64 {
    (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64
}

pub fn signed_in() -> Option<u64> {
    unsafe {
        let (mut at, mut size) = (windows::core::PWSTR::null(), 0u32);
        WTSQuerySessionInformationW(None, WTS_CURRENT_SESSION, WTSSessionInfo, &mut at, &mut size).ok()?;
        let time = (size as usize >= size_of::<WTSINFOW>()).then(|| (*(at.0 as *const WTSINFOW)).LogonTime);
        WTSFreeMemory(at.0 as *mut _);
        time.filter(|t| *t > 0).map(|t| t as u64)
    }
}

fn run_at() -> u64 {
    let (mut a, mut b, mut c, mut d) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
    unsafe { _ = GetProcessTimes(GetCurrentProcess(), &mut a, &mut b, &mut c, &mut d) };
    whole(a)
}

fn seconds(from: u64, to: u64) -> String {
    format!("{:.2}", (to as f64 - from as f64) / 1e7)
}

pub fn begin(how: &str) {
    let (now, run) = (now(), run_at());
    let on = now - unsafe { GetTickCount64() } * 10_000;
    let t = unsafe { GetLocalTime() };
    let signed = signed_in().map_or("?".into(), |s| seconds(s, run));
    let head = format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02} {} {}: run {signed} s after the sign-in, {} s after Windows began;",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, crate::VERSION, if how.is_empty() { "by hand" } else { how }, seconds(on, run)
    );
    *STEPS.lock().unwrap_or_else(|e| e.into_inner()) = Some((run, head));
    // Until here Windows was loading the program itself.
    step("loaded");
}

/// A step that comes again with every window: only its first time counts.
pub fn first(what: &str) {
    let again = STEPS.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_none_or(|s| s.1.contains(&format!(" {what} ")));
    if !again {
        step(what);
    }
}

/// A step is done. The number is seconds since Windows ran the program.
pub fn step(what: &str) {
    if let Some((run, line)) = STEPS.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        line.push_str(&format!(" {what} {};", seconds(*run, now())));
    }
}

/// The last step: the line goes into the file, away from the window.
pub fn done(what: &str) {
    step(what);
    if let Some((_, line)) = STEPS.lock().unwrap_or_else(|e| e.into_inner()).take() {
        let write = move || {
            let file = join(&crate::settings::folder(), "start.txt");
            let before = std::fs::read_to_string(&file).unwrap_or_default();
            let all: Vec<&str> = before.lines().filter(|l| !l.is_empty()).chain([line.as_str()]).collect();
            _ = std::fs::write(&file, all[all.len().saturating_sub(KEPT)..].join("\r\n") + "\r\n");
        };
        // A run that leaves would not live long enough for a thread.
        if what.starts_with("left") { write() } else { _ = std::thread::spawn(write) }
    }
}
