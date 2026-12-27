//! Small things everything else uses: text for Windows, paths, the registry, starting programs.
use std::sync::OnceLock;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, SW_SHOWNORMAL};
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

/// Thousandths of a second, from the exact clock: the clock of `GetTickCount` only moves every 16, which shows as
/// jumps in whatever is moving.
pub fn ticks() -> u64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    // For looking at what moves, a test can let time pass more slowly (DOCKT_SLOW=6: six times slower).
    static SLOW: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    let slow = *SLOW.get_or_init(|| std::env::var("DOCKT_SLOW").ok().and_then(|v| v.parse().ok()).filter(|v| (1..=20).contains(v)).unwrap_or(1));
    1_000_000 + START.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64 / slow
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

/// The last part of a path.
pub fn leaf(path: &str) -> &str {
    path.trim_end_matches('\\').rsplit('\\').next().unwrap_or(path)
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

/// Kept, our file explorer, when it is installed on this PC.
pub fn kept() -> Option<String> {
    let files = std::env::var("ProgramFiles").unwrap_or_else(|_| "C:\\Program Files".into());
    let path = format!("{files}\\Kept\\Kept.exe");
    std::path::Path::new(&path).exists().then_some(path)
}

/// Opens a file, a program or an address the way a double click would. A folder and the Recycle Bin open in Kept
/// when Kept is installed, and in File Explorer when it is not.
pub fn open(file: &str, arguments: &str) -> bool {
    if arguments.is_empty()
        && let Some(kept) = kept()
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

fn run(file: &str, arguments: &str) -> bool {
    let (file, arguments) = (h(file), h(arguments));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_ASYNCOK | SEE_MASK_FLAG_LOG_USAGE | SEE_MASK_FLAG_NO_UI,
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: if arguments.is_empty() { PCWSTR::null() } else { PCWSTR(arguments.as_ptr()) },
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    unsafe { ShellExecuteExW(&mut info).is_ok() }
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

pub fn start_with_windows(on: bool) {
    if on {
        reg_write(RUN, crate::NAME, &format!("\"{}\"", own_path()));
    } else {
        reg_remove(RUN, crate::NAME);
    }
}
