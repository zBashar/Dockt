//! Dockt in place of Windows' whole desktop.
//!
//! Windows starts one program when somebody signs in, and that program is the desktop: its own is `explorer.exe`, with
//! the taskbar, the icons and the Start menu. The person can name another, in the value "Shell" under "Winlogon" of
//! their own registry, and here that is Dockt (`set`). Then nothing of Windows' desktop runs. What that desktop did for
//! every other program is done here instead, for as long as Dockt stands alone (`alone`):
//!
//! - the desktop itself, a window under all others with the wallpaper in it (`desk`),
//! - the place where programs put their signs by the clock (`tray::stand`),
//! - the programs that start with Windows (`startup`),
//! - room at the edges of the screens for the bar and the dock (`appbar`),
//! - the few keys with the Windows key that nothing else answers (`key`).
//!
//! Settings and programs from the Store cannot be shown without Windows' own desktop: their windows are made by it. So
//! the moment one of them opens, Windows' desktop is started after all, underneath and unseen, with its taskbar away
//! as it always is beside Dockt (`engine`). Until then it does not run at all.
//!
//! There is always a way back, and none of them needs Dockt to work: Shift held while signing in, a Dockt that did not
//! stay up twice in a row, a Dockt that ends for any reason, "Use the Windows desktop" in Dockt's menu, and removing
//! Dockt all start Windows' own desktop (`windows_desktop`).
use crate::base::*;
use crate::settings::folder;
use std::cell::RefCell;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCSTR, PCWSTR, PWSTR, s, w};

const WINLOGON: &str = "Software\\Microsoft\\Windows NT\\CurrentVersion\\Winlogon";
/// What the desktop window of ours carries, so that every run of Dockt can tell it from the one of Windows.
const MARK: PCWSTR = w!("DocktDesktop");
/// Asks the desktop's thread to bring Windows' own desktop in underneath. With 1: and then to step aside for good.
const WM_ENGINE: u32 = WM_APP + 1;
const LOOK: usize = 1;

/// This run stands in for Windows' desktop.
static ALONE: AtomicBool = AtomicBool::new(false);
static DESK: AtomicIsize = AtomicIsize::new(0);
/// The strips of the screens that windows leave free: whose, at which edge, and where.
static STRIPS: Mutex<Vec<(isize, u32, RECT)>> = Mutex::new(Vec::new());
/// What is to be opened once Windows' desktop has come in underneath.
static THEN: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Whether this copy of Dockt is what Windows starts in place of its desktop when this person signs in.
pub fn wanted() -> bool {
    reg_text(WINLOGON, "Shell").is_some_and(|v| v.to_lowercase().contains(&own_path().to_lowercase()))
}

/// From the next sign-in on. Another program that somebody put there is left alone.
pub fn set(on: bool) {
    if on {
        reg_write(WINLOGON, "Shell", &format!("\"{}\" --shell", own_path()));
    } else if reg_text(WINLOGON, "Shell").is_some_and(|v| v.to_lowercase().contains("dockt.exe")) {
        reg_remove(WINLOGON, "Shell");
    }
}

pub fn alone() -> bool {
    ALONE.load(Relaxed)
}

/// Whether a desktop is there that is not ours: the one of Windows, or another program in its place.
pub fn windows_own() -> bool {
    unsafe {
        let desktop = GetShellWindow();
        !desktop.is_invalid() && GetPropW(desktop, MARK).is_invalid()
    }
}

fn sign_in() -> String {
    crate::began::signed_in().map_or(String::new(), |t| t.to_string())
}

fn note(name: &str) -> String {
    join(&folder(), name)
}

/// Whether Windows' own desktop was asked for at this sign-in. Then Dockt does not start by itself until the next one.
pub fn off_today() -> bool {
    let now = sign_in();
    !now.is_empty() && std::fs::read_to_string(note("shell-off.txt")).is_ok_and(|t| t.trim() == now)
}

fn starts() -> (String, u32) {
    let said = std::fs::read_to_string(note("shell.txt")).unwrap_or_default();
    let mut parts = said.split_whitespace();
    (parts.next().unwrap_or("").to_string(), parts.next().and_then(|n| n.parse().ok()).unwrap_or(0))
}

/// Windows has started Dockt as its desktop. False: Windows' own was started instead and this run is to leave, because
/// Shift is held, or because this version did not stay up the last two times it was started so.
pub fn asked() -> bool {
    let shift = unsafe { GetAsyncKeyState(VK_SHIFT.0 as i32) } < 0;
    let (version, failed) = starts();
    let failed = if version == crate::VERSION { failed } else { 0 };
    if shift || failed >= 2 {
        windows_desktop();
        return false;
    }
    // Counted before anything else is done, and set back only once the bar has stood for a while.
    _ = std::fs::write(note("shell.txt"), format!("{} {}", crate::VERSION, failed + 1));
    true
}

fn start(line: &str) -> bool {
    let mut line: Vec<u16> = line.encode_utf16().chain([0]).collect();
    let (about, mut made) = (STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, ..Default::default() }, PROCESS_INFORMATION::default());
    unsafe {
        let fine = CreateProcessW(None, Some(PWSTR(line.as_mut_ptr())), None, None, false, PROCESS_CREATION_FLAGS(0), None, None, &about, &mut made).is_ok();
        if fine {
            _ = CloseHandle(made.hProcess);
            _ = CloseHandle(made.hThread);
        }
        fine
    }
}

fn explorer() -> bool {
    start(&format!("\"{}\"", join(&std::env::var("SystemRoot").unwrap_or("C:\\Windows".into()), "explorer.exe")))
}

/// The way back: Windows' own desktop for the rest of this sign-in. It takes the place only while no other desktop is
/// there, so this is for a run of Dockt that has none of its own (any more).
pub fn windows_desktop() {
    if windows_own() || unsafe { GetSystemMetrics(SM_SHUTTINGDOWN) } != 0 {
        return;
    }
    _ = std::fs::write(note("shell-off.txt"), sign_in());
    whole_screens();
    explorer();
}

/// Windows' desktop does not ask what was kept free before it came: every screen is given back whole first.
fn whole_screens() {
    for mut screen in screens() {
        unsafe { _ = SystemParametersInfoW(SPI_SETWORKAREA, 0, Some(&mut screen as *mut _ as *mut _), SPIF_SENDCHANGE) };
    }
}

/// After the bar is up. Where Dockt is the desktop and no other is there, everything a desktop owes the other
/// programs begins here.
pub fn stand() {
    if !wanted() || windows_own() || demo() || ALONE.swap(true, Relaxed) {
        return;
    }
    std::thread::spawn(desktop);
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_secs(45));
        _ = std::fs::write(note("shell.txt"), format!("{} 0", crate::VERSION));
    });
}

/// `SetShellWindow` of Windows, which its lists of functions leave out: the window that is the desktop. While one is
/// set, `explorer.exe` opens folders and does not become the desktop itself.
fn set_desktop(window: HWND) {
    unsafe {
        let Ok(user) = GetModuleHandleW(w!("user32.dll")) else { return };
        // The second tells Windows that somebody looks after windows made small, which it then puts out of sight.
        for name in [s!("SetShellWindow"), s!("SetTaskmanWindow")] {
            if let Some(set) = GetProcAddress(user, name) {
                let set: unsafe extern "system" fn(HWND) -> i32 = std::mem::transmute(set);
                set(window);
            }
        }
    }
}

struct Paper {
    /// What Windows names as the wallpaper, and when that file was written.
    of: (String, u64),
    /// One picture for each screen, where it lies in the window.
    parts: Vec<(RECT, Picture)>,
}

thread_local!(static PAPER: RefCell<Option<Paper>> = const { RefCell::new(None) });

fn whole() -> RECT {
    unsafe {
        let (x, y) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN));
        RECT { left: x, top: y, right: x + GetSystemMetrics(SM_CXVIRTUALSCREEN), bottom: y + GetSystemMetrics(SM_CYVIRTUALSCREEN) }
    }
}

fn screens() -> Vec<RECT> {
    unsafe extern "system" fn each(_: HMONITOR, _: HDC, place: *mut RECT, all: LPARAM) -> windows::core::BOOL {
        unsafe { (*(all.0 as *mut Vec<RECT>)).push(*place) };
        true.into()
    }
    let mut all: Vec<RECT> = Vec::new();
    unsafe { _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut all as *mut _ as isize)) };
    all
}

fn written(path: &str) -> u64 {
    std::fs::metadata(path).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64)
}

/// Reads the wallpaper anew when Windows names another, or the screens changed.
fn paper() {
    let path = reg_text("Control Panel\\Desktop", "WallPaper").unwrap_or_default();
    let of = (path.clone(), written(&path));
    let all = whole();
    let places: Vec<RECT> = screens().into_iter().map(|s| RECT { left: s.left - all.left, top: s.top - all.top, right: s.right - all.left, bottom: s.bottom - all.top }).collect();
    let same = PAPER.with_borrow(|p| p.as_ref().is_some_and(|p| p.of == of && p.parts.iter().map(|p| p.0).eq(places.iter().copied())));
    if same {
        return;
    }
    let bytes = if path.is_empty() { None } else { bytes_in(&path).ok() };
    let parts = places.into_iter().filter_map(|r| Some((r, crate::walls::fitted(bytes.as_ref()?, (r.right - r.left).max(1) as u32, (r.bottom - r.top).max(1) as u32, 1)?))).collect();
    PAPER.set(Some(Paper { of, parts }));
}

fn paint(to: HDC, window: HWND) {
    unsafe {
        let mut all = RECT::default();
        _ = GetClientRect(window, &mut all);
        // The colour Windows keeps for a desktop without a picture, also between the screens.
        FillRect(to, &all, GetSysColorBrush(COLOR_BACKGROUND));
        PAPER.with_borrow(|p| {
            for (at, picture) in p.iter().flat_map(|p| &p.parts) {
                let about = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: picture.width, biHeight: -picture.height, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
                SetDIBitsToDevice(to, at.left, at.top, picture.width as u32, picture.height as u32, 0, 0, 0, picture.height as u32, picture.pixels.as_ptr() as *const _, &about, DIB_RGB_COLORS);
            }
        });
    }
}

/// Windows' own "Run" window. It is a part of Windows that any program may show.
fn run_window() {
    std::thread::spawn(|| unsafe {
        let _com = Com::start();
        if let Ok(shell) = LoadLibraryW(w!("shell32.dll"))
            && let Some(show) = GetProcAddress(shell, PCSTR(61 as *const u8))
        {
            let show: unsafe extern "system" fn(HWND, isize, PCWSTR, PCWSTR, PCWSTR, u32) -> i32 = std::mem::transmute(show);
            show(HWND::default(), 0, PCWSTR::null(), PCWSTR::null(), PCWSTR::null(), 0);
        }
    });
}

/// What Dockt is about to open, while it stands alone. True: it was seen to here.
pub fn takes(file: &str, with: &str) -> bool {
    if !alone() {
        return false;
    }
    // The "Run" of Windows is asked of its taskbar, which is not there.
    if with.to_lowercase().contains("2559a1f3-21d7-11d4-bdaf-00c04f60b9f0") {
        run_window();
        return true;
    }
    // Settings and what else Windows itself shows as an app: only with its desktop underneath.
    if with.is_empty() && file.to_lowercase().starts_with("ms-") && file.contains(':') {
        engine(Some(file));
        return true;
    }
    false
}

/// Brings Windows' desktop in underneath, and opens this once it is there.
pub fn engine(then: Option<&str>) {
    if let (Some(then), Ok(mut all)) = (then, THEN.lock()) {
        all.push(then.into());
    }
    let desk = DESK.load(Relaxed);
    if desk != 0 {
        unsafe { _ = PostMessageW(Some(HWND(desk as _)), WM_ENGINE, WPARAM(0), LPARAM(0)) };
    }
}

/// This run ends: its desktop goes first, so that the run after it, or Windows' own desktop, can take the place.
pub fn leave() {
    let desk = DESK.load(Relaxed);
    if desk != 0 {
        unsafe { _ = PostMessageW(Some(HWND(desk as _)), WM_ENGINE, WPARAM(1), LPARAM(0)) };
    }
}

/// A window of an app from the Store that nothing frames: Windows' desktop is not there to do it. Its name for Windows
/// and its process.
fn unframed() -> Option<(String, u32)> {
    unsafe extern "system" fn each(window: HWND, found: LPARAM) -> windows::core::BOOL {
        unsafe {
            if IsWindowVisible(window).as_bool() && crate::tasks::class_of(window) == "Windows.UI.Core.CoreWindow" {
                let mut id = 0;
                GetWindowThreadProcessId(window, Some(&mut id));
                if let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id) {
                    let (mut name, mut length) = ([0u16; 256], 256u32);
                    if windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId(process, &mut length, Some(PWSTR(name.as_mut_ptr()))) == ERROR_SUCCESS {
                        *(found.0 as *mut Option<(String, u32)>) = Some((text(&name), id));
                    }
                    _ = CloseHandle(process);
                }
            }
            (*(found.0 as *mut Option<(String, u32)>)).is_none().into()
        }
    }
    let mut found: Option<(String, u32)> = None;
    unsafe { _ = EnumWindows(Some(each), LPARAM(&mut found as *mut _ as isize)) };
    found
}

/// On the desktop's thread: ours goes, Windows' own comes, and Dockt is beside it as it is on any other PC. `start`
/// false: Windows' desktop is there already, or this run ends.
fn engine_here(window: HWND, start: bool, stays: bool) {
    if !ALONE.swap(false, Relaxed) {
        return;
    }
    unsafe {
        crate::tray::sit();
        for key in 1..=3 {
            _ = UnregisterHotKey(Some(window), key);
        }
        _ = KillTimer(Some(window), LOOK);
        // Whatever starts with Windows has been started: its desktop is not to do it a second time.
        started_for_windows();
        DESK.store(0, Relaxed);
        _ = DestroyWindow(window);
        // Whatever comes now, Windows' desktop or the next run of Dockt, finds every screen whole and keeps its own
        // strips free. Windows' desktop leaves what it finds kept as it is.
        if let Ok(mut strips) = STRIPS.lock() {
            strips.clear();
        }
        whole_screens();
        if start {
            explorer();
        }
    }
    if !stays {
        return;
    }
    std::thread::spawn(|| unsafe {
        // Its taskbar is put away the moment it is there, and the strips of the screens are asked of it anew.
        let bar = FindWindowW(crate::bar::CLASS, None).ok();
        let born = RegisterWindowMessageW(w!("TaskbarCreated"));
        for _ in 0..4000 {
            if crate::taskbar::main() != 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        if let Some(bar) = bar {
            _ = PostMessageW(Some(bar), born, WPARAM(0), LPARAM(0));
        }
        // What was asked for is opened when Windows' desktop can frame it.
        for _ in 0..400 {
            if FindWindowW(w!("ApplicationManager_DesktopShellWindow"), None).is_ok() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        std::thread::sleep(std::time::Duration::from_millis(600));
        let all = THEN.lock().map(|mut t| std::mem::take(&mut *t)).unwrap_or_default();
        for what in all {
            _ = open(&what, "");
        }
    });
}

unsafe extern "system" fn desk(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_ERASEBKGND => return LRESULT(1),
            WM_PAINT => {
                let mut about = PAINTSTRUCT::default();
                let to = BeginPaint(window, &mut about);
                paint(to, window);
                _ = EndPaint(window, &about);
                return LRESULT(0);
            }
            WM_PRINTCLIENT => {
                paint(HDC(w.0 as _), window);
                return LRESULT(0);
            }
            // Under every other window, whatever is pressed.
            WM_WINDOWPOSCHANGING => {
                let place = &mut *(l.0 as *mut WINDOWPOS);
                if place.flags.0 & SWP_NOZORDER.0 == 0 {
                    place.hwndInsertAfter = HWND_BOTTOM;
                }
            }
            WM_DISPLAYCHANGE => {
                let all = whole();
                _ = SetWindowPos(window, Some(HWND_BOTTOM), all.left, all.top, all.right - all.left, all.bottom - all.top, SWP_NOACTIVATE);
                paper();
                _ = InvalidateRect(Some(window), None, false);
                rooms();
            }
            WM_SETTINGCHANGE if matches!(SYSTEM_PARAMETERS_INFO_ACTION(w.0 as u32), SPI_SETDESKWALLPAPER | SPI_SETDESKPATTERN) || w.0 == 0 => {
                paper();
                _ = InvalidateRect(Some(window), None, false);
            }
            WM_SYSCOLORCHANGE => _ = InvalidateRect(Some(window), None, false),
            WM_RBUTTONUP => crate::bar::desk_menu(),
            WM_HOTKEY => match w.0 {
                1 => run_window(),
                2 => _ = open(&known_folder(&FOLDERID_Profile), ""),
                _ => engine(Some("ms-settings:")),
            },
            WM_TIMER if w.0 == LOOK => {
                let desktop = GetShellWindow();
                if desktop.is_invalid() {
                    // The run before this one still held the place when this one asked for it.
                    set_desktop(window);
                } else if desktop != window {
                    // Another desktop is there after all: ours makes way.
                    return { engine_here(window, false, true); LRESULT(0) };
                }
                // Under the widgets of the desktop too, which go to the bottom themselves.
                _ = SetWindowPos(window, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                // An app from the Store has opened, and nothing frames it.
                if let Some((app, id)) = unframed() {
                    // Begun without a frame it stays empty even in one: it is ended, and opened anew once Windows'
                    // desktop is there.
                    if let Ok(process) = OpenProcess(PROCESS_TERMINATE, false, id) {
                        _ = TerminateProcess(process, 0);
                        _ = CloseHandle(process);
                    }
                    engine(Some(&format!("shell:AppsFolder\\{app}")));
                }
            }
            WM_ENGINE => engine_here(window, w.0 == 0, w.0 == 0),
            // Alt+F4 on the desktop: it stays.
            WM_CLOSE => return LRESULT(0),
            WM_DESTROY => PostQuitMessage(0),
            _ => {}
        }
        DefWindowProcW(window, message, w, l)
    }
}

fn desktop() {
    unsafe {
        let _com = Com::start();
        let instance: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let class = WNDCLASSW { lpfnWndProc: Some(desk), hInstance: instance, lpszClassName: w!("Progman"), hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() };
        RegisterClassW(&class);
        let all = whole();
        // Named as Windows names its own, which is how other programs find the desktop.
        let Ok(window) = CreateWindowExW(WS_EX_TOOLWINDOW, w!("Progman"), w!("Program Manager"), WS_POPUP | WS_CLIPCHILDREN | WS_CLIPSIBLINGS, all.left, all.top, all.right - all.left, all.bottom - all.top, None, None, Some(instance), None) else {
            ALONE.store(false, Relaxed);
            return;
        };
        _ = SetPropW(window, MARK, Some(HANDLE(1 as _)));
        paper();
        set_desktop(window);
        _ = SetWindowPos(window, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        DESK.store(window.0 as isize, Relaxed);
        // A window made small is put away, as it is beside a taskbar. Without this it lies at the foot of the screen.
        let mut small = MINIMIZEDMETRICS { cbSize: size_of::<MINIMIZEDMETRICS>() as u32, ..Default::default() };
        if SystemParametersInfoW(SPI_GETMINIMIZEDMETRICS, small.cbSize, Some(&mut small as *mut _ as *mut _), Default::default()).is_ok() {
            small.iArrange = MINIMIZEDMETRICS_ARRANGE(small.iArrange.0 | ARW_HIDE as i32);
            _ = SystemParametersInfoW(SPI_SETMINIMIZEDMETRICS, small.cbSize, Some(&mut small as *mut _ as *mut _), SPIF_SENDCHANGE);
        }
        crate::tray::stand();
        rooms();
        for (key, letter) in [(1, b'R'), (2, b'E'), (3, b'I')] {
            _ = RegisterHotKey(Some(window), key, MOD_WIN | MOD_NOREPEAT, letter as u32);
        }
        SetTimer(Some(window), LOOK, 1000, None);
        std::thread::spawn(startup);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            DispatchMessageW(&m);
        }
    }
}

// ---- room at the edges of the screens

/// `SHAppBarMessage` for Dockt's own bars. Windows' taskbar keeps the strips of the screens that windows leave free;
/// while Dockt stands alone it keeps them itself.
/// # Safety
/// As `SHAppBarMessage`: `data` is what Windows is told.
pub unsafe fn appbar(message: u32, data: &mut APPBARDATA) -> usize {
    if !alone() {
        return unsafe { SHAppBarMessage(message, data) };
    }
    let own = data.hWnd.0 as isize;
    match message {
        ABM_SETPOS => {
            if let Ok(mut all) = STRIPS.lock() {
                all.retain(|s| s.0 != own);
                all.push((own, data.uEdge, data.rc));
            }
            rooms();
        }
        ABM_REMOVE => {
            let had = STRIPS.lock().is_ok_and(|mut all| {
                let before = all.len();
                all.retain(|s| s.0 != own);
                all.len() != before
            });
            if had {
                rooms();
            }
        }
        _ => {}
    }
    1
}

/// Tells Windows what of each screen is left for windows.
fn rooms() {
    let strips = STRIPS.lock().map(|s| s.clone()).unwrap_or_default();
    for screen in screens() {
        let mut room = screen;
        for (_, edge, at) in &strips {
            let on = at.left < screen.right && at.right > screen.left && at.top < screen.bottom && at.bottom > screen.top;
            if !on {
                continue;
            }
            match *edge {
                ABE_TOP => room.top = room.top.max(at.bottom),
                ABE_BOTTOM => room.bottom = room.bottom.min(at.top),
                ABE_LEFT => room.left = room.left.max(at.right),
                _ => room.right = room.right.min(at.left),
            }
        }
        unsafe { _ = SystemParametersInfoW(SPI_SETWORKAREA, 0, Some(&mut room as *mut _ as *mut _), SPIF_SENDCHANGE) };
    }
}

// ---- what starts with Windows

const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const APPROVED: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved";

/// Every value of a key: its name and what it says, with names like %APPDATA% filled in.
fn values(root: HKEY, key: &str, narrow: bool) -> Vec<(String, String)> {
    let mut all = Vec::new();
    unsafe {
        let mut open = HKEY::default();
        let rights = KEY_READ | if narrow { KEY_WOW64_32KEY } else { REG_SAM_FLAGS(0) };
        if RegOpenKeyExW(root, &h(key), None, rights, &mut open).is_err() {
            return all;
        }
        for n in 0..500 {
            let (mut name, mut length) = ([0u16; 512], 512u32);
            let (mut said, mut size, mut kind) = ([0u16; 2048], 4096u32, 0u32);
            if RegEnumValueW(open, n, Some(PWSTR(name.as_mut_ptr())), &mut length, None, Some(&mut kind), Some(said.as_mut_ptr() as *mut u8), Some(&mut size)).is_err() {
                break;
            }
            if kind == REG_SZ.0 || kind == REG_EXPAND_SZ.0 {
                let mut full = [0u16; 4096];
                let filled = windows::Win32::System::Environment::ExpandEnvironmentStringsW(&h(&text(&said)), Some(&mut full));
                all.push((text(&name), if filled > 0 { text(&full) } else { text(&said) }));
            }
        }
        _ = RegCloseKey(open);
    }
    all
}

/// Whether the person switched it off in Windows' list of what starts (Settings, Task Manager): an odd first number.
fn refused(root: HKEY, list: &str, name: &str) -> bool {
    let mut said = [0u8; 16];
    let mut size = 16u32;
    unsafe { RegGetValueW(root, &h(&format!("{APPROVED}\\{list}")), &h(name), RRF_RT_REG_BINARY, None, Some(said.as_mut_ptr() as *mut _), Some(&mut size)) == ERROR_SUCCESS && said[0] & 1 == 1 }
}

/// Tells Windows' own desktop, should it come later, that this sign-in's programs have been started.
fn started_for_windows() {
    unsafe {
        let mut session = 0u32;
        _ = windows::Win32::System::RemoteDesktop::ProcessIdToSessionId(GetCurrentProcessId(), &mut session);
        // One for the Startup folders, one for the lists in the registry. Gone by themselves when the person signs out.
        for name in ["StartupHasBeenRun", "RunStuffHasBeenRun"] {
            let key = format!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\SessionInfo\\{session}\\{name}");
            let mut made = HKEY::default();
            if RegCreateKeyExW(HKEY_CURRENT_USER, &h(&key), None, None, REG_OPTION_VOLATILE, KEY_WRITE, None, &mut made, None).is_ok() {
                _ = RegCloseKey(made);
            }
        }
    }
}

/// The programs that start with Windows, once for each sign-in: the lists "Run" of the person and of the PC, what is
/// to run once, and the two Startup folders. What the person switched off stays off.
fn startup() {
    let now = sign_in();
    if !now.is_empty() && std::fs::read_to_string(note("shell-started.txt")).is_ok_and(|t| t.trim() == now) {
        return;
    }
    _ = std::fs::write(note("shell-started.txt"), &now);
    started_for_windows();
    // The bar and the dock first.
    std::thread::sleep(std::time::Duration::from_millis(1500));
    let mut lines: Vec<String> = Vec::new();
    for (root, narrow, list) in [(HKEY_LOCAL_MACHINE, false, "Run"), (HKEY_LOCAL_MACHINE, true, "Run32"), (HKEY_CURRENT_USER, false, "Run")] {
        for (name, line) in values(root, RUN, narrow) {
            let own = root == HKEY_CURRENT_USER && name == crate::NAME;
            if !own && !line.trim().is_empty() && !refused(root, list, &name) {
                lines.push(line);
            }
        }
    }
    let once = format!("{RUN}Once");
    for (name, line) in values(HKEY_CURRENT_USER, &once, false) {
        reg_remove(&once, &name);
        lines.push(line);
    }
    for line in lines {
        // A line is a program and what it is started with; one that Windows cannot read so is opened like a file.
        if !start(&line) {
            _ = crate::base::run(line.trim_matches('"'), "");
        }
        std::thread::sleep(std::time::Duration::from_millis(120));
    }
    for (root, id) in [(HKEY_LOCAL_MACHINE, &FOLDERID_CommonStartup), (HKEY_CURRENT_USER, &FOLDERID_Startup)] {
        let Ok(files) = std::fs::read_dir(known_folder(id)) else { continue };
        for file in files.flatten() {
            let name = file.file_name().to_string_lossy().into_owned();
            if !name.eq_ignore_ascii_case("desktop.ini") && !refused(root, "StartupFolder", &name) {
                _ = crate::base::run(&file.path().to_string_lossy(), "");
                std::thread::sleep(std::time::Duration::from_millis(120));
            }
        }
    }
}
