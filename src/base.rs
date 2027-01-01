//! Small things everything else uses: text for Windows, paths, the registry, starting programs.
use std::sync::OnceLock;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::{MSG, PostMessageW, SW_SHOWNORMAL, WM_KEYDOWN, WM_SYSKEYDOWN};
use windows::core::{GUID, HSTRING, PCWSTR, PWSTR};

/// A window that another thread may send messages to.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Win(pub isize);

impl Win {
    pub fn of(h: HWND) -> Win {
        Win(h.0 as isize)
    }
    pub fn hwnd(self) -> HWND {
        HWND(self.0 as *mut _)
    }
    /// Hands `data` to the window. It belongs to whoever handles the message, see `take`.
    pub fn send<T>(self, message: u32, which: usize, data: T) {
        let raw = Box::into_raw(Box::new(data));
        unsafe {
            if PostMessageW(Some(self.hwnd()), message, WPARAM(which), LPARAM(raw as isize)).is_err() {
                drop(Box::from_raw(raw));
            }
        }
    }
    pub fn tell(self, message: u32, which: usize) {
        unsafe { _ = PostMessageW(Some(self.hwnd()), message, WPARAM(which), LPARAM(0)) }
    }
}

/// # Safety
/// Only for a message that was sent with `Win::send` and the same type.
pub unsafe fn take<T>(l: LPARAM) -> Box<T> {
    unsafe { Box::from_raw(l.0 as *mut T) }
}

pub fn h(text: &str) -> HSTRING {
    HSTRING::from(text)
}

/// Text up to the first zero.
pub fn text(units: &[u16]) -> String {
    let end = units.iter().position(|&c| c == 0).unwrap_or(units.len());
    String::from_utf16_lossy(&units[..end])
}

/// Text that Windows allocated for us.
pub fn owned(p: PWSTR) -> String {
    if p.is_null() {
        return String::new();
    }
    unsafe {
        let s = String::from_utf16_lossy(p.as_wide());
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}

/// Care for an OLED screen, where a still, bright thing leaves its mark with the years. Gives how far to move what is
/// drawn (a pixel or two, another place every four minutes, round a small ring) and how bright to draw it: dimmer once
/// nobody has touched the mouse or the keyboard for two minutes, fading over three seconds.
pub fn care() -> ((f32, f32), f32) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    const RING: [(f32, f32); 8] = [(0., 0.), (1., 0.), (2., 1.), (1., 2.), (0., 2.), (-1., 1.), (-2., 0.), (-1., -1.)];
    let minutes = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 60);
    let mut last = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    let idle = if unsafe { GetLastInputInfo(&mut last) }.as_bool() { unsafe { windows::Win32::System::SystemInformation::GetTickCount() }.wrapping_sub(last.dwTime) as f32 / 1000. } else { 0. };
    (RING[(minutes / 4 % 8) as usize], 1. - 0.6 * ((idle - 120.) / 3.).clamp(0., 1.))
}

/// How far the clock of a filmed test has come.
pub static FILM: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Thousandths of a second, from the exact clock: the clock of `GetTickCount` only moves every 16, which shows as
/// jumps in whatever is moving.
/// How many times slower a test lets time pass, and whether it films picture by picture.
pub fn slowness() -> f32 {
    static SLOW: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *SLOW.get_or_init(|| std::env::var("DOCKT_SLOW").ok().and_then(|v| v.parse::<u64>().ok()).filter(|v| (1..=20).contains(v)).unwrap_or(1) as f32)
}
pub fn filmed() -> bool {
    static FILMED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *FILMED.get_or_init(|| std::env::var("DOCKT_FILM").is_ok() && std::env::var("DOCKT_FOLDER").is_ok())
}

/// How far the wheel was turned, in its clicks: a touchpad sends many small parts of one.
pub fn rolled(w: WPARAM) -> f32 {
    (w.0 >> 16) as i16 as f32 / 120.
}

thread_local!(static REPEATS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
/// Told of every message before it is handed out: whether it is a key that is still held and comes once more.
pub fn hear_key(m: &MSG) {
    if matches!(m.message, WM_KEYDOWN | WM_SYSKEYDOWN) {
        REPEATS.set(m.lParam.0 >> 30 & 1 == 1);
    }
}

/// The key that is being heard is held, not pressed anew: what does something once does it once.
pub fn repeats() -> bool {
    REPEATS.get()
}

/// The whole clicks the wheel was turned, for what goes step by step. The small parts of a touchpad are added up until
/// they make one; a rest, or the other way, begins anew.
pub fn clicks(w: WPARAM) -> i32 {
    static REST: std::sync::Mutex<(i32, u64)> = std::sync::Mutex::new((0, 0));
    let Ok(mut rest) = REST.lock() else { return 0 };
    let (by, now) = ((w.0 >> 16) as i16 as i32, ticks());
    rest.0 = added(if now.saturating_sub(rest.1) > 400 { 0 } else { rest.0 }, by);
    rest.1 = now;
    let whole = rest.0 / 120;
    rest.0 %= 120;
    whole
}

fn added(rest: i32, by: i32) -> i32 {
    if rest.signum() * by.signum() < 0 { by } else { rest + by }
}

pub fn ticks() -> u64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    // For looking at what moves, a test can let time pass more slowly (DOCKT_SLOW=6: six times slower).
    static SLOW: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    // Filmed picture by picture: time stands still, and goes on only when the test says so.
    static FILMED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *FILMED.get_or_init(|| std::env::var("DOCKT_FILM").is_ok() && std::env::var("DOCKT_FOLDER").is_ok()) {
        return 1_000_000 + FILM.load(std::sync::atomic::Ordering::Relaxed);
    }
    let slow = *SLOW.get_or_init(|| std::env::var("DOCKT_SLOW").ok().and_then(|v| v.parse().ok()).filter(|v| (1..=20).contains(v)).unwrap_or(1));
    1_000_000 + START.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64 / slow
}

/// Whether the left mouse button is held: something may be carried just now.
pub fn pressed() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
    unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) < 0 }
}

/// For the pictures a test takes: made-up things stand in for what a test machine does not have (a song, sound,
/// Wi-Fi, Bluetooth, notifications). Only when the test's own folder is set as well, so that a copy in use never
/// shows them.
pub fn demo() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("DOCKT_DEMO").is_ok() && std::env::var("DOCKT_FOLDER").is_ok())
}

/// For the test that presses everything: the PC is not locked, darkened or shut down under it.
pub fn harmless() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("DOCKT_HARMLESS").is_ok() && std::env::var("DOCKT_FOLDER").is_ok())
}

/// A made-up cover for the test pictures: a sunset over dunes, drawn here.
pub fn demo_cover() -> Picture {
    let side = 256i32;
    let mut pixels = Vec::with_capacity((side * side * 4) as usize);
    for y in 0..side {
        for x in 0..side {
            let (fx, fy) = (x as f32 / side as f32, y as f32 / side as f32);
            // Sky from violet to orange, a sun, and two dunes in front.
            let mut c = [0.36 + 0.60 * fy, 0.18 + 0.38 * fy, 0.58 - 0.34 * fy];
            let sun = ((fx - 0.62).powi(2) + (fy - 0.52).powi(2)).sqrt();
            if sun < 0.17 {
                c = [1.0, 0.86, 0.55];
            }
            let far = 0.66 + 0.07 * (fx * 5.2).sin();
            let near = 0.80 + 0.09 * (fx * 3.1 + 1.4).sin();
            if fy > far {
                c = [0.45, 0.20, 0.24];
            }
            if fy > near {
                c = [0.20, 0.09, 0.16];
            }
            pixels.extend_from_slice(&[(c[2] * 255.) as u8, (c[1] * 255.) as u8, (c[0] * 255.) as u8, 255]);
        }
    }
    Picture { key: "demo".into(), width: side, height: side, pixels }
}

/// An icon or a cover, as pixels.
#[derive(Default, Clone)]
pub struct Picture {
    pub key: String,
    pub width: i32,
    pub height: i32,
    /// BGRA, premultiplied. Empty: there is none.
    pub pixels: Vec<u8>,
}

pub fn join(folder: &str, name: &str) -> String {
    if folder.ends_with('\\') { format!("{folder}{name}") } else { format!("{folder}\\{name}") }
}

/// Reads a file of our own. One that is there but cannot be opened this very moment (a virus scanner or a backup has its
/// hands on it) is tried again: taken for missing, what is in it would be written over.
pub fn words_in(file: impl AsRef<std::path::Path>) -> std::io::Result<String> {
    bytes_in(file).map(|b| String::from_utf8(b).unwrap_or_else(|b| String::from_utf8_lossy(b.as_bytes()).into_owned()))
}

pub fn bytes_in(file: impl AsRef<std::path::Path>) -> std::io::Result<Vec<u8>> {
    patient(|| std::fs::read(file.as_ref()))
}

/// Up to a tenth of a second, and only where another program holds the file.
fn patient<R>(what: impl Fn() -> std::io::Result<R>) -> std::io::Result<R> {
    for _ in 0..7 {
        match what() {
            // 5: not allowed, 32: in use by another, 33: a part of it is locked.
            Err(e) if matches!(e.raw_os_error(), Some(5 | 32 | 33)) => std::thread::sleep(std::time::Duration::from_millis(15)),
            other => return other,
        }
    }
    what()
}

/// Writes a file beside its place and then puts it there: whoever reads it never finds half of it, and on a full disk the
/// old one stays.
pub fn keep(file: impl AsRef<std::path::Path>, text: impl AsRef<[u8]>) -> std::io::Result<()> {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let file = file.as_ref();
    let mut beside = file.as_os_str().to_owned();
    beside.push(format!(".{}-{}.tmp", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let done = std::fs::write(&beside, text.as_ref()).and_then(|_| patient(|| std::fs::rename(&beside, file)));
    if done.is_err() {
        _ = std::fs::remove_file(&beside);
    }
    done
}

/// The last part of a path.
pub fn leaf(path: &str) -> &str {
    path.trim_end_matches('\\').rsplit('\\').next().unwrap_or(path)
}

/// The name without what tells the kind of file.
pub fn stem(path: &str) -> &str {
    let name = leaf(path);
    name.rsplit_once('.').map_or(name, |n| if n.0.is_empty() { name } else { n.0 })
}

pub fn parent(path: &str) -> &str {
    path.trim_end_matches('\\').rsplit_once('\\').map_or("", |p| p.0)
}

pub fn exists(path: &str) -> bool {
    unsafe { GetFileAttributesW(&h(path)) != INVALID_FILE_ATTRIBUTES }
}

pub fn own_path() -> &'static str {
    static PATH: OnceLock<String> = OnceLock::new();
    PATH.get_or_init(|| std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default())
}

pub fn known_folder(id: &GUID) -> String {
    unsafe { SHGetKnownFolderPath(id, KF_FLAG_DONT_VERIFY, None) }.map_or(String::new(), owned)
}

/// Starts COM on this thread and ends it again.
pub struct Com;
impl Com {
    pub fn start() -> Com {
        unsafe { _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
        Com
    }
}
impl Drop for Com {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}

/// Kept, while it stands in the place of File Explorer: chosen in Kept, which notes it for this person.
pub fn kept_stands_in() -> Option<String> {
    reg_text("Software\\Kept", "Program").filter(|p| !p.is_empty() && std::path::Path::new(p).exists())
}

/// Opens a file, a program or an address the way a double click would. A folder and the Recycle Bin open in Kept
/// while Kept stands in the place of File Explorer, and in File Explorer itself when it does not.
pub fn open(file: &str, arguments: &str) -> bool {
    // While Dockt stands in for Windows' desktop, a few things are seen to by Dockt itself.
    if crate::shell::takes(file, arguments) {
        return true;
    }
    if arguments.is_empty()
        && let Some(kept) = kept_stands_in()
    {
        if file.eq_ignore_ascii_case("shell:RecycleBinFolder") {
            return run(&kept, "--bin");
        }
        if std::path::Path::new(file).is_dir() {
            return run(&kept, &format!("\"{}\"", file.trim_end_matches('\\')));
        }
    }
    run(file, arguments)
}

/// The folder a program is started in: its own, as the File Explorer does it. Some look for their files where they are
/// started, and Dockt itself often stands in a folder of Windows.
pub fn place_of(file: &str) -> Option<windows::core::HSTRING> {
    // A folder in the network may be away, and asking for it would take long.
    let own = std::path::Path::new(file);
    let place = (!file.starts_with("\\\\") && own.is_absolute() && own.is_file()).then(|| own.parent().map(|p| p.to_string_lossy().into_owned())).flatten();
    // A terminal and the like begin where the person has their things.
    place.or_else(|| std::env::var("USERPROFILE").ok()).map(|p| h(&p))
}

/// Something new was installed, or a variable was changed: what is started from here on gets the variables of now, as
/// from the taskbar of Windows. Without this it would get those of the moment Dockt was started.
pub fn variables_anew() {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Security::{TOKEN_DUPLICATE, TOKEN_QUERY};
    use windows::Win32::System::Environment::{CreateEnvironmentBlock, DestroyEnvironmentBlock, SetEnvironmentVariableW};
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY | TOKEN_DUPLICATE, &mut token).is_err() {
            return;
        }
        let mut block = std::ptr::null_mut();
        if CreateEnvironmentBlock(&mut block, Some(token), false).is_ok() && !block.is_null() {
            let mut at = block as *const u16;
            while *at != 0 {
                let line = PCWSTR(at).to_string().unwrap_or_default();
                at = at.add(PCWSTR(at).len() + 1);
                // The first letter may be a "=": such lines are Windows' own.
                if let Some((name, value)) = line.split_once('=').filter(|l| !l.0.is_empty()) {
                    _ = SetEnvironmentVariableW(PCWSTR(h(name).as_ptr()), PCWSTR(h(value).as_ptr()));
                }
            }
            _ = DestroyEnvironmentBlock(block);
        }
        _ = CloseHandle(token);
    }
}

pub fn run(file: &str, arguments: &str) -> bool {
    let place = place_of(file);
    let (file, arguments) = (h(file), h(arguments));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_ASYNCOK | SEE_MASK_FLAG_LOG_USAGE | SEE_MASK_FLAG_NO_UI,
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: if arguments.is_empty() { PCWSTR::null() } else { PCWSTR(arguments.as_ptr()) },
        lpDirectory: place.as_ref().map_or(PCWSTR::null(), |p| PCWSTR(p.as_ptr())),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    unsafe { ShellExecuteExW(&mut info).is_ok() }
}

// ---------------------------------------------------------------- the screens

/// A screen: the whole of it, and what the bars leave of it.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Screen {
    pub all: RECT,
    pub free: RECT,
    pub first: bool,
}

/// The screen the mouse is on: where something was asked for, there it opens.
pub fn here() -> Screen {
    use windows::Win32::Graphics::Gdi::*;
    let mut at = POINT::default();
    let mut about = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe {
        _ = windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut at);
        _ = GetMonitorInfoW(MonitorFromPoint(at, MONITOR_DEFAULTTOPRIMARY), &mut about);
    }
    Screen { all: about.rcMonitor, free: about.rcWork, first: about.dwFlags & 1 != 0 }
}

/// Brings a window of ours to that screen before it is measured, so that it has the letters and lines of that screen.
/// Its size follows; it answers with the screen.
pub fn come_here(window: HWND) -> Screen {
    use windows::Win32::UI::WindowsAndMessaging::*;
    let (screen, mut now) = (here(), RECT::default());
    unsafe {
        _ = GetWindowRect(window, &mut now);
        let a = screen.all;
        if now.left < a.left || now.left >= a.right || now.top < a.top || now.top >= a.bottom {
            _ = SetWindowPos(window, None, a.left + 8, a.top + 8, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
        settle(window, a.left + 8, a.top + 8);
    }
    screen
}

/// The window has the letters and lines of the screen this place is on. (Hidden ones miss it when that screen's scale is
/// changed, or when they were last on another one.)
pub fn settle(window: HWND, x: i32, y: i32) {
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::UI::{HiDpi::*, WindowsAndMessaging::*};
    let (mut dpi, mut other, mut now) = (96, 96, RECT::default());
    unsafe {
        if GetDpiForMonitor(MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST), MDT_EFFECTIVE_DPI, &mut dpi, &mut other).is_err() || GetDpiForWindow(window) == dpi {
            return;
        }
        _ = GetWindowRect(window, &mut now);
        // To the same place would be no movement at all.
        let x = x + ((now.left, now.top) == (x, y)) as i32;
        _ = SetWindowPos(window, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

// ---------------------------------------------------------------- the registry, only the person's own part

pub fn reg_number(key: &str, name: &str) -> Option<u32> {
    let (mut value, mut size) = (0u32, 4u32);
    let got = unsafe { RegGetValueW(HKEY_CURRENT_USER, &h(key), &h(name), RRF_RT_REG_DWORD, None, Some(&mut value as *mut _ as *mut _), Some(&mut size)) };
    (got == ERROR_SUCCESS).then_some(value)
}

pub fn reg_text(key: &str, name: &str) -> Option<String> {
    let mut out = [0u16; 1024];
    let mut size = 2048u32;
    let got = unsafe { RegGetValueW(HKEY_CURRENT_USER, &h(key), &h(name), RRF_RT_REG_SZ, None, Some(out.as_mut_ptr() as *mut _), Some(&mut size)) };
    (got == ERROR_SUCCESS).then(|| text(&out))
}

pub fn reg_bytes(key: &str, name: &str) -> Option<Vec<u8>> {
    let mut out = vec![0u8; 1024];
    let mut size = out.len() as u32;
    let got = unsafe { RegGetValueW(HKEY_CURRENT_USER, &h(key), &h(name), RRF_RT_REG_BINARY, None, Some(out.as_mut_ptr() as *mut _), Some(&mut size)) };
    out.truncate(size as usize);
    (got == ERROR_SUCCESS).then_some(out)
}

pub fn reg_write(key: &str, name: &str, value: &str) -> bool {
    let units: Vec<u16> = value.encode_utf16().chain([0]).collect();
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &h(key), &h(name), REG_SZ.0, Some(units.as_ptr() as *const _), units.len() as u32 * 2) == ERROR_SUCCESS }
}

pub fn reg_remove(key: &str, name: &str) {
    unsafe { _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, &h(key), &h(name)) }
}

const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

pub fn starts_with_windows() -> bool {
    reg_text(RUN, crate::NAME).is_some()
}

/// "--run" tells a start by Windows from one by hand: a bar that is there already stays.
fn run_line() -> String {
    format!("\"{}\" --run", own_path())
}

/// The value a version before wrote, or the installer, gets the words of today. Only when it means this very file.
pub fn renew_start() {
    if wanted_at_sign_in() && reg_text(RUN, crate::NAME) != Some(run_line()) {
        reg_write(RUN, crate::NAME, &run_line());
    }
}

pub fn start_with_windows(on: bool) {
    if on {
        reg_write(RUN, crate::NAME, &run_line());
    } else {
        reg_remove(RUN, crate::NAME);
    }
}

/// Asked by the task at the sign-in, which is long before Windows gets to what stands under "Run": whether this copy
/// is to start for this person at all. The value under "Run" stays the switch, and so does the list of Windows itself
/// (Settings > Apps > Startup, Task Manager), whose no is an odd first number.
pub fn wanted_at_sign_in() -> bool {
    let ours = reg_text(RUN, crate::NAME).is_some_and(|v| v.to_lowercase().contains(&own_path().to_lowercase()));
    ours && !reg_bytes("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run", crate::NAME).is_some_and(|b| b.first().is_some_and(|b| b & 1 == 1))
}

/// The sign-in is so early that Windows may not have its desktop yet. Until its taskbar shows there is nowhere to put
/// a sign or a bar, so this waits for it, and never longer than a slow PC needs.
pub fn await_desktop() {
    let since = std::time::Instant::now();
    loop {
        let taskbar = unsafe { windows::Win32::UI::WindowsAndMessaging::FindWindowW(windows::core::w!("Shell_TrayWnd"), None) };
        let waited = since.elapsed().as_secs();
        // There but not to be seen: something else has put it away, and that is no reason to wait on.
        if taskbar.is_ok_and(|t| unsafe { windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(t) }.as_bool() || waited >= 3) || waited >= 30 {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// Holds a value between two others like `clamp`, but never stops the program when the two have crossed, which happens
/// where something has less room than it needs, or by the last digit of a sum. Then the upper one counts.
pub trait Between {
    fn between(self, least: Self, most: Self) -> Self;
}

impl Between for f32 {
    fn between(self, least: f32, most: f32) -> f32 {
        self.max(least).min(most)
    }
}

impl Between for i32 {
    fn between(self, least: i32, most: i32) -> i32 {
        self.max(least).min(most)
    }
}

/// The mouse has left the window. Only told to one that asked for it with `leaves`, once for each time it was asked.
pub const WM_MOUSELEAVE: u32 = 0x02A3;

/// Asks Windows to tell this window when the mouse leaves it, so that nothing on it stays lit then.
pub fn leaves(window: windows::Win32::Foundation::HWND) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};
    let mut track = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: window, dwHoverTime: 0 };
    unsafe { _ = TrackMouseEvent(&mut track) };
}

#[cfg(test)]
mod tests {
    #[test]
    fn small_parts_of_the_wheel_make_a_click() {
        assert_eq!((0..10).fold(0, |rest, _| super::added(rest, 12)), 120);
        assert_eq!(super::added(90, -30), -30);
    }
}
