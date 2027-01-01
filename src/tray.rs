//! Programs that live only as a sign by Windows' clock. That clock is out of sight while Dockt runs, so a press on such a
//! program in Dockt's list has to do what a press on its sign does. Windows tells nobody which window waits for that
//! press; only its taskbar is told, when a program puts its sign there. So, for the moment of the press, a window of ours
//! stands where programs look for the taskbar: the one program that was pressed is asked to put up its sign once more (as
//! every program is after the taskbar has come back), what it says is read and handed on to the real taskbar, and then
//! the press goes to that program alone. Nothing of Windows is changed, and afterwards the window is gone.
use crate::base::*;
use std::cell::RefCell;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, w};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Sign {
    window: isize,
    id: u32,
    /// The message it wants to hear of a press with, and in which of the manners.
    message: u32,
    manner: u32,
    hidden: bool,
}

#[derive(Default)]
struct Ear {
    /// The real taskbar.
    main: isize,
    signs: Vec<Sign>,
    /// Where the sign is said to stand: a panel opens beside it.
    spot: RECT,
}

thread_local!(static EAR: RefCell<Ear> = RefCell::default());
/// What was found out before, for each program.
static KNOWN: std::sync::Mutex<Vec<(String, Sign)>> = std::sync::Mutex::new(Vec::new());
/// Where Dockt stands in for Windows' desktop, the window programs take for the taskbar is ours for good, and these are
/// the signs they have put up with it.
static STANDING: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
static SIGNS: std::sync::Mutex<Vec<Sign>> = std::sync::Mutex::new(Vec::new());
/// One press at a time.
static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn pid(window: HWND) -> u32 {
    let mut id = 0;
    unsafe { GetWindowThreadProcessId(window, Some(&mut id)) };
    id
}

/// Reads what a program tells the taskbar about its sign. The same for programs of 32 and 64 bits.
fn read(data: &[u8]) -> Option<(u32, Sign, u32)> {
    let n = |at: usize| data.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    if n(0)? != 0x3475_3423 {
        return None;
    }
    let (what, flags) = (n(4)?, n(20)?);
    let sign = Sign { window: n(12)? as i32 as isize, id: n(16)?, message: if flags & 1 != 0 { n(24)? } else { 0 }, manner: if what == 4 { n(808)? } else { 0 }, hidden: flags & 8 != 0 && n(288).unwrap_or(0) & n(292).unwrap_or(0) & 1 != 0 };
    Some((what, sign, flags))
}

fn heard(what: u32, sign: Sign, flags: u32) {
    EAR.with_borrow_mut(|ear| {
        let at = ear.signs.iter().position(|s| s.window == sign.window && s.id == sign.id);
        match (what, at) {
            (2, Some(at)) => _ = ear.signs.remove(at),
            (4, Some(at)) => ear.signs[at].manner = sign.manner,
            (0 | 1, Some(at)) => {
                if sign.message != 0 {
                    ear.signs[at].message = sign.message;
                }
                if flags & 8 != 0 {
                    ear.signs[at].hidden = sign.hidden;
                }
            }
            (0 | 1, None) if sign.message != 0 => ear.signs.push(sign),
            _ => {}
        }
    });
}

unsafe extern "system" fn ear(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let main = EAR.with_borrow(|e| e.main);
        let on = |message: u32| {
            let mut answer = 0usize;
            SendMessageTimeoutW(HWND(main as _), message, w, l, SMTO_ABORTIFHUNG, 1500, Some(&mut answer));
            LRESULT(answer as isize)
        };
        if message == WM_COPYDATA && l.0 != 0 {
            let about = &*(l.0 as *const COPYDATASTRUCT);
            let data: &[u8] = if about.lpData.is_null() { &[] } else { std::slice::from_raw_parts(about.lpData as *const u8, about.cbData as usize) };
            if about.dwData == 1
                && let Some((what, sign, flags)) = read(data)
            {
                heard(what, sign, flags);
                // No taskbar of Windows to hand it on to: here it is kept, and the program is told that all is well.
                if STANDING.load(std::sync::atomic::Ordering::Relaxed) == window.0 as isize {
                    if let Ok(mut signs) = SIGNS.lock() {
                        *signs = EAR.with_borrow(|e| e.signs.clone());
                    }
                    return LRESULT(1);
                }
                let answer = on(message);
                // The sign stands there already, and the taskbar takes it no second time: for the program that is well.
                return if what == 0 { LRESULT(1) } else { answer };
            }
            // Where does its sign stand? By the notch.
            if about.dwData == 3 && data.len() >= 24 {
                let n = |at: usize| u32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]);
                let spot = EAR.with_borrow(|e| e.signs.iter().any(|s| s.window as u32 == n(16)).then_some(e.spot));
                if let Some(r) = spot {
                    let (x, y) = if n(4) == 1 { (r.left, r.top) } else { (r.right, r.bottom) };
                    return LRESULT(((x as u32 & 0xFFFF) | (y as u32) << 16) as i32 as isize);
                }
            }
            return on(message);
        }
        if message >= WM_USER && main != 0 {
            return on(message);
        }
        DefWindowProcW(window, message, w, l)
    }
}

/// Lets messages through until something is so, at most this long.
fn until(most: u64, mut so: impl FnMut() -> bool) -> bool {
    let since = ticks();
    loop {
        unsafe {
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&m);
            }
        }
        if so() {
            return true;
        }
        if ticks() - since >= most {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(8));
    }
}

/// Every window of these processes that is no child of another one.
fn windows_of(ids: &[u32]) -> Vec<isize> {
    unsafe extern "system" fn each(window: HWND, l: LPARAM) -> BOOL {
        let (ids, out) = unsafe { &mut *(l.0 as *mut (&[u32], Vec<isize>)) };
        if ids.contains(&pid(window)) {
            out.push(window.0 as isize);
        }
        true.into()
    }
    let mut about = (ids, Vec::new());
    unsafe { _ = EnumWindows(Some(each), LPARAM(&mut about as *mut _ as isize)) };
    about.1
}

/// The ones of them that can be seen, with where they are.
pub fn seen_of(ids: &[u32]) -> Vec<(isize, RECT)> {
    use windows::Win32::Graphics::Dwm::*;
    windows_of(ids).into_iter().filter_map(|w| unsafe {
        let window = HWND(w as _);
        let (mut r, mut cloaked) = (RECT::default(), 0u32);
        _ = GetWindowRect(window, &mut r);
        _ = DwmGetWindowAttribute(window, DWMWA_CLOAKED, &mut cloaked as *mut _ as *mut _, 4);
        (IsWindowVisible(window).as_bool() && !IsIconic(window).as_bool() && cloaked == 0 && r.right - r.left > 60 && r.bottom - r.top > 40).then_some((w, r))
    }).collect()
}

/// Whether the program of this unseen window has a menu or a small panel of its own over everything.
pub fn hangs(window: HWND) -> bool {
    // What is ours always has the dock up there, and Windows' own shell its taskbar.
    let shell = unsafe { pid(GetShellWindow()) };
    if [std::process::id(), shell].contains(&pid(window)) {
        return false;
    }
    windows_of(&[pid(window)]).into_iter().any(|w| unsafe {
        let window = HWND(w as _);
        let (mut r, style) = (RECT::default(), GetWindowLongPtrW(window, GWL_EXSTYLE) as u32);
        _ = GetWindowRect(window, &mut r);
        IsWindowVisible(window).as_bool() && style & WS_EX_TOPMOST.0 != 0 && style & WS_EX_TRANSPARENT.0 == 0 && r.right - r.left > 40 && r.bottom - r.top > 20 && !crate::tasks::on_taskbar(window)
    })
}

fn tell(sign: &Sign, what: u32, at: POINT) {
    // The new manner says where the mouse is, and which sign it was beside the message.
    let (w, l) = if sign.manner >= 4 { ((at.x as u32 & 0xFFFF | (at.y as u32) << 16) as usize, (what & 0xFFFF | sign.id << 16) as isize) } else { (sign.id as usize, what as isize) };
    unsafe { _ = SendNotifyMessageW(HWND(sign.window as _), sign.message, WPARAM(w), LPARAM(l)) };
}

fn press_on(sign: &Sign, right: bool, twice: bool, at: POINT) {
    let (down, up) = if right { (WM_RBUTTONDOWN, WM_RBUTTONUP) } else { (WM_LBUTTONDOWN, WM_LBUTTONUP) };
    tell(sign, WM_MOUSEMOVE, at);
    tell(sign, if twice { WM_LBUTTONDBLCLK } else { down }, at);
    tell(sign, up, at);
    if sign.manner >= 3 && !twice {
        tell(sign, if right { WM_CONTEXTMENU } else { WM_USER }, at);
    }
}

/// Does what a press on the program's own sign by the clock does. `ids`: its processes, `path`: its file.
/// The window programs take for the taskbar, for as long as Dockt stands in for Windows' desktop. On the thread that
/// calls, which has to let messages through. Every program is asked to put up its sign anew.
pub fn stand() {
    unsafe {
        let instance: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let class = WNDCLASSW { lpfnWndProc: Some(ear), hInstance: instance, lpszClassName: w!("Shell_TrayWnd"), ..Default::default() };
        RegisterClassW(&class);
        let Ok(own) = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("Shell_TrayWnd"), w!(""), WS_POPUP, 0, 0, 0, 0, None, None, Some(instance), None) else { return };
        // Seen, though there is nothing of it: programs wait for the taskbar to show before they begin.
        _ = ShowWindow(own, SW_SHOWNA);
        let middle = GetSystemMetrics(SM_CXSCREEN) / 2;
        EAR.with_borrow_mut(|e| *e = Ear { main: 0, signs: Vec::new(), spot: RECT { left: middle - 16, top: 0, right: middle + 16, bottom: 32 } });
        STANDING.store(own.0 as isize, std::sync::atomic::Ordering::Relaxed);
        _ = SendNotifyMessageW(HWND_BROADCAST, RegisterWindowMessageW(w!("TaskbarCreated")), WPARAM(0), LPARAM(0));
    }
}

/// Windows' own taskbar comes: ours goes, on the thread that made it.
pub fn sit() {
    unsafe {
        let own = STANDING.swap(0, std::sync::atomic::Ordering::Relaxed);
        if own != 0 {
            _ = DestroyWindow(HWND(own as _));
            _ = UnregisterClassW(w!("Shell_TrayWnd"), Some(GetModuleHandleW(None).unwrap_or_default().into()));
        }
        if let Ok(mut signs) = SIGNS.lock() {
            signs.clear();
        }
    }
}

pub fn press(ids: Vec<u32>, path: String, right: bool) {
    use std::sync::atomic::Ordering;
    if BUSY.swap(true, Ordering::Relaxed) {
        return;
    }
    std::thread::spawn(move || {
        go(&ids, &path, right);
        BUSY.store(false, Ordering::Relaxed);
    });
}

fn go(ids: &[u32], path: &str, right: bool) {
    unsafe {
        let mut at = POINT::default();
        _ = GetCursorPos(&mut at);
        let screen = MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST);
        let mut about = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        _ = GetMonitorInfoW(screen, &mut about);
        let area = about.rcMonitor;
        let middle = (area.left + area.right) / 2;
        let main = crate::taskbar::main();
        EAR.with_borrow_mut(|e| *e = Ear { main, signs: Vec::new(), spot: RECT { left: middle - 16, top: area.top, right: middle + 16, bottom: area.top + 32 } });
        // ---- the ear
        let instance: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        // Where ours stands for good, the signs are known already.
        let standing = STANDING.load(std::sync::atomic::Ordering::Relaxed) != 0;
        let own = if standing {
            None
        } else {
            let class = WNDCLASSW { lpfnWndProc: Some(ear), hInstance: instance, lpszClassName: w!("Shell_TrayWnd"), ..Default::default() };
            RegisterClassW(&class);
            CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("Shell_TrayWnd"), w!(""), WS_POPUP, 0, 0, 0, 0, None, None, Some(instance), None).ok()
        };
        if let Some(own) = own {
            _ = SetWindowPos(own, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
        let began = ticks();
        let before = KNOWN.lock().ok().and_then(|k| k.iter().find(|k| k.0 == path).map(|k| k.1)).filter(|s| IsWindow(Some(HWND(s.window as _))).as_bool() && ids.contains(&pid(HWND(s.window as _))));
        let sign = match before {
            Some(sign) => {
                EAR.with_borrow_mut(|e| e.signs.push(sign));
                Some(sign)
            }
            None => {
                let of = |signs: &[Sign]| signs.iter().filter(|s| ids.contains(&pid(HWND(s.window as _)))).min_by_key(|s| s.hidden).copied();
                let find = || if standing { SIGNS.lock().ok().and_then(|s| of(&s)) } else { EAR.with_borrow(|e| of(&e.signs)) };
                if find().is_none() {
                    let back = RegisterWindowMessageW(w!("TaskbarCreated"));
                    for window in windows_of(ids) {
                        _ = SendNotifyMessageW(HWND(window as _), back, WPARAM(0), LPARAM(0));
                    }
                }
                until(1000, || find().is_some());
                // Its manner comes right after it.
                until(150, || find().is_some_and(|s| s.manner > 0));
                find()
            }
        };
        // The notch has closed and given the keyboard back: a panel that closes when it loses the keyboard stays.
        until(420u64.saturating_sub(ticks() - began), || false);
        let was: Vec<isize> = seen_of(ids).into_iter().map(|w| w.0).collect();
        let new = || {
            let menu = FindWindowW(w!("#32768"), None).is_ok_and(|m| IsWindowVisible(m).as_bool() && ids.contains(&pid(m)));
            if menu { return Some((0, RECT::default())) }
            seen_of(ids).into_iter().find(|w| !was.contains(&w.0))
        };
        for id in ids {
            _ = AllowSetForegroundWindow(*id);
        }
        let mut came = None;
        if let Some(sign) = sign {
            if let Ok(mut known) = KNOWN.lock() {
                known.retain(|k| k.0 != path);
                known.push((path.into(), sign));
            }
            press_on(&sign, right, false, at);
            until(900, || { came = new(); came.is_some() });
            // A menu stays by the mouse, where its program put it.
            if right && came.is_some() || came.is_some_and(|c| c.0 != 0 && crate::tasks::class_of(HWND(c.0 as _)) == "#32768") {
                came = Some((0, RECT::default()));
            }
            if came.is_none() && !right {
                // Some open only after two presses.
                press_on(&sign, false, true, at);
                until(1100, || { came = new(); came.is_some() });
            }
        }
        match came {
            Some((0, _)) => {}
            Some((window, _)) if crate::tasks::on_taskbar(HWND(window as _)) => {
                if GetForegroundWindow() != HWND(window as _) {
                    crate::tasks::show(window);
                }
            }
            Some((window, _)) => {
                // Its panel belongs by the clock at the edge of the screen; here it hangs under the notch.
                for wait in [0, 200, 350] {
                    until(wait, || false);
                    let mut r = RECT::default();
                    if GetWindowRect(HWND(window as _), &mut r).is_err() || !IsWindowVisible(HWND(window as _)).as_bool() {
                        break;
                    }
                    let (wide, high) = (r.right - r.left, r.bottom - r.top);
                    if wide > (area.right - area.left) * 7 / 10 && high > (area.bottom - area.top) * 7 / 10 {
                        break;
                    }
                    let to = (middle - wide / 2, area.top + under(screen));
                    if (r.left - to.0).abs() > 2 || (r.top - to.1).abs() > 2 {
                        _ = SetWindowPos(HWND(window as _), None, to.0, to.1, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
                    }
                    if wait > 0 && !ids.contains(&pid(GetForegroundWindow())) {
                        _ = SetForegroundWindow(HWND(window as _));
                    }
                }
            }
            // No sign, or it stays silent: starting it again brings most programs out.
            None if !right => _ = crate::tasks::start(path),
            None => {}
        }
        until(300, || false);
        if std::env::var_os("DOCKT_FOLDER").is_some() {
            _ = std::fs::write(join(&crate::settings::folder(), "tray.txt"), format!("sign {sign:?}\r\ncame {came:?}\r\ntook {}\r\n", ticks() - began));
        }
        if let Some(own) = own {
            _ = DestroyWindow(own);
            _ = UnregisterClassW(w!("Shell_TrayWnd"), Some(instance));
        }
    }
}

/// How far under the edge of the screen the notch ends, and a little more.
fn under(screen: HMONITOR) -> i32 {
    use windows::Win32::UI::HiDpi::*;
    let (mut x, mut y) = (96, 96);
    unsafe { _ = GetDpiForMonitor(screen, MDT_EFFECTIVE_DPI, &mut x, &mut y) };
    ((crate::fit::strip() + 12.) * x as f32 / 96.) as i32
}

/// The files of all programs that ever had a sign by the clock, in small letters. None: this Windows keeps no such list.
pub fn with_signs() -> Option<Vec<String>> {
    const KEY: &str = "Control Panel\\NotifyIconSettings";
    let mut found = Vec::new();
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, &h(KEY), None, KEY_READ, &mut key).is_err() {
            return None;
        }
        for n in 0..2000 {
            let (mut name, mut len) = ([0u16; 256], 256u32);
            if RegEnumKeyExW(key, n, Some(windows::core::PWSTR(name.as_mut_ptr())), &mut len, None, None, None, None).is_err() {
                break;
            }
            if let Some(path) = reg_text(&format!("{KEY}\\{}", text(&name)), "ExecutablePath") {
                found.push(leaf(&path).to_lowercase());
            }
        }
        _ = RegCloseKey(key);
    }
    Some(found)
}

#[test]
fn what_a_program_says_about_its_sign() {
    let mut data = vec![0u8; 964];
    let mut put = |at: usize, v: u32| data[at..at + 4].copy_from_slice(&v.to_le_bytes());
    [(0, 0x3475_3423), (4, 0), (8, 956), (12, 0x10204), (16, 7), (20, 1 | 2 | 4), (24, 0x8001)].iter().for_each(|p| put(p.0, p.1));
    assert_eq!(read(&data), Some((0, Sign { window: 0x10204, id: 7, message: 0x8001, manner: 0, hidden: false }, 7)));
    let mut put = |at: usize, v: u32| data[at..at + 4].copy_from_slice(&v.to_le_bytes());
    [(4, 4), (808, 4)].iter().for_each(|p| put(p.0, p.1));
    assert_eq!(read(&data).map(|r| r.1.manner), Some(4));
    assert_eq!(read(&data[..100]), None);
    assert_eq!(read(b"x"), None);
}
