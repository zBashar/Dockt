//! The one window: the icon, a few words, one box to tick and one button. Light or dark as Windows is, with the accent
//! colour of Windows, in English or Arabic as Windows is.
use crate::{about, name, steps};
use std::cell::RefCell;
use windows::Win32::Foundation::*;
use windows::Win32::Globalization::GetUserDefaultUILanguage;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

pub enum Job {
    Install(Vec<(String, Vec<u8>)>),
    Remove,
}

#[derive(PartialEq, Clone, Copy)]
enum Stage {
    Asking,
    Working,
    Done,
    Failed,
}

struct State {
    job: Job,
    stage: Stage,
    /// Start with Windows, or: the settings go too.
    ticked: bool,
    /// The program was here already, so this is an update.
    again: bool,
    arabic: bool,
    dark: bool,
    accent: u32,
    error: String,
    /// 1 the button, 2 the box.
    under_mouse: u8,
}

thread_local! { static STATE: RefCell<Option<State>> = const { RefCell::new(None) }; }
const WM_DONE: u32 = WM_APP + 1;
const WIDE: i32 = 460;
const HIGH: i32 = 280;

fn number(key: PCWSTR, value: PCWSTR) -> Option<u32> {
    let (mut out, mut size) = (0u32, 4u32);
    let got = unsafe { RegGetValueW(HKEY_CURRENT_USER, key, value, RRF_RT_REG_DWORD, None, Some(&mut out as *mut _ as *mut _), Some(&mut size)) };
    (got == ERROR_SUCCESS).then_some(out)
}

fn words(s: &State, english: &str, arabic: &str) -> String {
    (if s.arabic { arabic } else { english }).replace("{}", name())
}

fn button_text(s: &State) -> String {
    match (&s.job, s.stage) {
        (Job::Install(_), Stage::Done) => words(s, "Open {}", "فتح {}"),
        (_, Stage::Done | Stage::Failed) => words(s, "Close", "إغلاق"),
        (Job::Install(_), _) if s.again => words(s, "Update", "تحديث"),
        (Job::Install(_), _) => words(s, "Install", "تثبيت"),
        (Job::Remove, _) => words(s, "Remove", "إزالة"),
    }
}

fn body_text(s: &State) -> String {
    match (&s.job, s.stage) {
        (_, Stage::Failed) => format!("{} {}", words(s, "It did not work:", "تعذّر ذلك:"), s.error),
        (Job::Install(_), Stage::Working) => words(s, "Installing…", "جارٍ التثبيت…"),
        (Job::Install(_), Stage::Done) => words(s, "{} is installed. You will find it in the Start menu, and it keeps itself up to date.", "تم تثبيت {}. تجده في قائمة ابدأ، وهو يحدّث نفسه تلقائيًا."),
        (Job::Install(_), _) => words(s, "Installs for you only, without administrator rights. Your settings stay as they are.", "يُثبَّت لحسابك فقط ودون صلاحيات المسؤول. تبقى إعداداتك كما هي."),
        (Job::Remove, Stage::Working) => words(s, "Removing…", "جارٍ الإزالة…"),
        (Job::Remove, Stage::Done) => format!("{} {}", words(s, "{} is removed.", "تمت إزالة {}."), if s.arabic { about("removed ar") } else { about("removed") }),
        (Job::Remove, _) => words(s, "Remove {} from this PC?", "هل تريد إزالة {} من هذا الحاسوب؟"),
    }
}

fn box_text(s: &State) -> String {
    match s.job {
        Job::Install(_) => words(s, "Start with Windows", "التشغيل مع بدء Windows"),
        Job::Remove => words(s, "Also remove my settings", "إزالة إعداداتي أيضًا"),
    }
}

/// A place in the window, given in 96 dpi units from the left, turned for Arabic and scaled.
fn place(hwnd: HWND, s: &State, x: i32, y: i32, w: i32, h: i32) -> RECT {
    let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96) as i32;
    let x = if s.arabic { WIDE - x - w } else { x };
    let to = |v: i32| v * dpi / 96;
    RECT { left: to(x), top: to(y), right: to(x + w), bottom: to(y + h) }
}

fn button_place(hwnd: HWND, s: &State) -> RECT {
    place(hwnd, s, WIDE - 32 - 150, HIGH - 32 - 40, 150, 40)
}

fn box_place(hwnd: HWND, s: &State) -> RECT {
    place(hwnd, s, 32, 172, 300, 28)
}

fn has_box(s: &State) -> bool {
    s.stage == Stage::Asking && (matches!(s.job, Job::Remove) || !about("run").is_empty())
}

fn colour(rgb: u32) -> COLORREF {
    COLORREF((rgb >> 16 & 255) | (rgb & 0xff00) | (rgb & 255) << 16)
}

fn paint(hwnd: HWND, s: &State) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let screen = BeginPaint(hwnd, &mut ps);
        let mut all = RECT::default();
        _ = GetClientRect(hwnd, &mut all);
        // Drawn aside first and shown in one go, so nothing flickers.
        let dc = CreateCompatibleDC(Some(screen));
        let picture = CreateCompatibleBitmap(screen, all.right, all.bottom);
        let before = SelectObject(dc, picture.into());
        let dpi = GetDpiForWindow(hwnd).max(96) as i32;
        let (back, ink, quiet, line) = if s.dark { (0x1f1f1f, 0xf3f3f3, 0xa6a6a6, 0x5a5a5a) } else { (0xf6f6f6, 0x1b1b1b, 0x5f5f5f, 0x8a8a8a) };
        let fill = |r: &RECT, rgb: u32, edge: u32, round: i32| {
            let (brush, pen) = (CreateSolidBrush(colour(rgb)), CreatePen(PS_SOLID, dpi / 96, colour(edge)));
            let (b, p) = (SelectObject(dc, brush.into()), SelectObject(dc, pen.into()));
            _ = RoundRect(dc, r.left, r.top, r.right, r.bottom, round * dpi / 96, round * dpi / 96);
            SelectObject(dc, b);
            SelectObject(dc, p);
            _ = DeleteObject(brush.into());
            _ = DeleteObject(pen.into());
        };
        let write = |text: &str, r: RECT, size: i32, weight: i32, rgb: u32, how: DRAW_TEXT_FORMAT| {
            let font = CreateFontW(-size * dpi / 96, 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI"));
            let old = SelectObject(dc, font.into());
            SetTextColor(dc, colour(rgb));
            SetBkMode(dc, TRANSPARENT);
            let mut units: Vec<u16> = text.encode_utf16().collect();
            let mut r = r;
            let side = if how.contains(DT_CENTER) { DT_CENTER } else if s.arabic { DT_RIGHT | DT_RTLREADING } else { DT_LEFT };
            DrawTextW(dc, &mut units, &mut r, how | side | DT_NOPREFIX);
            SelectObject(dc, old);
            _ = DeleteObject(font.into());
        };
        fill(&RECT { left: -2, top: -2, right: all.right + 2, bottom: all.bottom + 2 }, back, back, 0);
        let icon = place(hwnd, s, 32, 32, 56, 56);
        let module = GetModuleHandleW(None).unwrap_or_default();
        if let Ok(image) = LoadImageW(Some(module.into()), PCWSTR(1 as _), IMAGE_ICON, icon.right - icon.left, icon.bottom - icon.top, LR_DEFAULTCOLOR) {
            _ = DrawIconEx(dc, icon.left, icon.top, HICON(image.0), icon.right - icon.left, icon.bottom - icon.top, 0, None, DI_NORMAL);
            _ = DestroyIcon(HICON(image.0));
        }
        write(name(), place(hwnd, s, 108, 30, 320, 36), 26, 600, ink, DT_SINGLELINE);
        write(&format!("{} {}", words(s, "Version", "الإصدار"), crate::VERSION), place(hwnd, s, 108, 66, 320, 22), 14, 400, quiet, DT_SINGLELINE);
        write(&body_text(s), place(hwnd, s, 32, 112, WIDE - 64, 56), 15, 400, if s.stage == Stage::Failed { 0xd84a3a } else { ink }, DT_WORDBREAK);
        if has_box(s) {
            let row = box_place(hwnd, s);
            let square = place(hwnd, s, 32, 176, 20, 20);
            fill(&square, if s.ticked { s.accent } else { back }, if s.ticked { s.accent } else if s.under_mouse == 2 { ink } else { line }, 6);
            if s.ticked {
                let pen = CreatePen(PS_SOLID, 2 * dpi / 96, colour(on(s.accent)));
                let old = SelectObject(dc, pen.into());
                let (w, h) = (square.right - square.left, square.bottom - square.top);
                _ = MoveToEx(dc, square.left + w * 5 / 20, square.top + h * 10 / 20, None);
                _ = LineTo(dc, square.left + w * 9 / 20, square.top + h * 14 / 20);
                _ = LineTo(dc, square.left + w * 15 / 20, square.top + h * 6 / 20);
                SelectObject(dc, old);
                _ = DeleteObject(pen.into());
            }
            let label = place(hwnd, s, 62, 172, 270, 28);
            write(&box_text(s), RECT { top: row.top, bottom: row.bottom, ..label }, 15, 400, ink, DT_SINGLELINE | DT_VCENTER);
        }
        if s.stage != Stage::Working {
            let button = button_place(hwnd, s);
            let shade = if s.under_mouse == 1 { mix(s.accent, if s.dark { 0xffffff } else { 0x000000 }, 28) } else { s.accent };
            fill(&button, shade, shade, 10);
            write(&button_text(s), button, 15, 600, on(s.accent), DT_SINGLELINE | DT_VCENTER | DT_CENTER);
        }
        _ = BitBlt(screen, 0, 0, all.right, all.bottom, Some(dc), 0, 0, SRCCOPY);
        SelectObject(dc, before);
        _ = DeleteObject(picture.into());
        _ = DeleteDC(dc);
        _ = EndPaint(hwnd, &ps);
    }
}

fn mix(a: u32, b: u32, of_b: u32) -> u32 {
    let part = |shift: u32| ((a >> shift & 255) * (255 - of_b) + (b >> shift & 255) * of_b) / 255 << shift;
    part(16) | part(8) | part(0)
}

/// Black or white, whichever reads better on this colour.
fn on(rgb: u32) -> u32 {
    let light = (rgb >> 16 & 255) * 299 + (rgb >> 8 & 255) * 587 + (rgb & 255) * 114;
    if light > 150_000 { 0x101010 } else { 0xffffff }
}

fn inside(r: &RECT, x: i32, y: i32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

/// The button was pressed, with the mouse or with Enter.
fn go(hwnd: HWND) {
    // What to do is decided first and done afterwards: closing the window sends messages that read the state again.
    let (mut close, mut open) = (false, false);
    let work = STATE.with_borrow_mut(|state| {
        let s = state.as_mut()?;
        match s.stage {
            Stage::Asking => {
                s.stage = Stage::Working;
                Some(match &s.job {
                    Job::Install(files) => (Some(files.clone()), s.ticked),
                    Job::Remove => (None, s.ticked),
                })
            }
            Stage::Working => None,
            Stage::Done | Stage::Failed => {
                open = s.stage == Stage::Done && matches!(s.job, Job::Install(_));
                close = true;
                None
            }
        }
    });
    if open {
        steps::open_program();
    }
    if close {
        unsafe { _ = DestroyWindow(hwnd) }
    }
    let Some((files, ticked)) = work else { return };
    unsafe { _ = InvalidateRect(Some(hwnd), None, false) }
    let window = hwnd.0 as isize;
    std::thread::spawn(move || {
        let done = match files {
            Some(files) => steps::install(&files, Some(ticked)),
            None => steps::remove(ticked),
        };
        let error = Box::into_raw(Box::new(done.err().unwrap_or_default()));
        unsafe { _ = PostMessageW(Some(HWND(window as _)), WM_DONE, WPARAM(0), LPARAM(error as isize)) }
    });
}

extern "system" fn handle(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let (x, y) = ((lparam.0 & 0xffff) as i16 as i32, (lparam.0 >> 16 & 0xffff) as i16 as i32);
    let redraw = || unsafe { _ = InvalidateRect(Some(hwnd), None, false) };
    match message {
        WM_PAINT => STATE.with_borrow(|s| s.as_ref().map(|s| paint(hwnd, s))).unwrap_or(()),
        WM_ERASEBKGND => return LRESULT(1),
        WM_MOUSEMOVE => {
            let changed = STATE.with_borrow_mut(|s| {
                let s = s.as_mut()?;
                let now = if s.stage != Stage::Working && inside(&button_place(hwnd, s), x, y) { 1 } else if has_box(s) && inside(&box_place(hwnd, s), x, y) { 2 } else { 0 };
                (now != std::mem::replace(&mut s.under_mouse, now)).then_some(())
            });
            if changed.is_some() {
                redraw();
            }
        }
        WM_LBUTTONUP => {
            let hit = STATE.with_borrow_mut(|s| {
                let s = s.as_mut()?;
                if s.stage != Stage::Working && inside(&button_place(hwnd, s), x, y) {
                    return Some(1);
                }
                if has_box(s) && inside(&box_place(hwnd, s), x, y) {
                    s.ticked = !s.ticked;
                    return Some(2);
                }
                None
            });
            match hit {
                Some(1) => go(hwnd),
                Some(_) => redraw(),
                None => {}
            }
        }
        WM_KEYDOWN => match VIRTUAL_KEY(wparam.0 as u16) {
            VK_RETURN => go(hwnd),
            VK_ESCAPE => {
                if STATE.with_borrow(|s| s.as_ref().is_some_and(|s| s.stage != Stage::Working)) {
                    unsafe { _ = DestroyWindow(hwnd) }
                }
            }
            VK_SPACE => {
                STATE.with_borrow_mut(|s| {
                    if let Some(s) = s.as_mut().filter(|s| has_box(s)) {
                        s.ticked = !s.ticked;
                    }
                });
                redraw();
            }
            _ => {}
        },
        WM_DONE => {
            let error = unsafe { Box::from_raw(lparam.0 as *mut String) };
            STATE.with_borrow_mut(|s| {
                if let Some(s) = s.as_mut() {
                    s.stage = if error.is_empty() { Stage::Done } else { Stage::Failed };
                    s.error = *error;
                }
            });
            redraw();
        }
        WM_CLOSE => {
            // Not in the middle of the work.
            if STATE.with_borrow(|s| s.as_ref().is_some_and(|s| s.stage != Stage::Working)) {
                unsafe { _ = DestroyWindow(hwnd) }
            }
        }
        WM_DPICHANGED => unsafe {
            let r = &*(lparam.0 as *const RECT);
            _ = SetWindowPos(hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
        },
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        _ => return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
    LRESULT(0)
}

pub fn run(job: Job) {
    unsafe {
        if matches!(&job, Job::Install(files) if files.is_empty()) {
            MessageBoxW(None, w!("There is nothing to install in this file."), &HSTRING::from(name()), MB_OK);
            return;
        }
        let personal = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
        let dark = number(personal, w!("AppsUseLightTheme")) == Some(0);
        // Windows keeps its accent colour as blue, green, red.
        let accent = number(w!("Software\\Microsoft\\Windows\\DWM"), w!("AccentColor")).map_or(0x0067c0, |c| (c & 255) << 16 | (c & 0xff00) | (c >> 16 & 255));
        let again = steps::installed();
        let ticked = match job {
            Job::Install(_) => steps::starts_with_windows().unwrap_or(about("start") == "yes"),
            Job::Remove => false,
        };
        let arabic = std::env::var("SETUP_LANGUAGE").map_or(GetUserDefaultUILanguage() & 0x3ff == 1, |l| l == "ar");
        STATE.set(Some(State { job, stage: Stage::Asking, ticked, again, arabic, dark, accent, error: String::new(), under_mouse: 0 }));

        let module = GetModuleHandleW(None).unwrap_or_default();
        let class = WNDCLASSW {
            lpfnWndProc: Some(handle),
            hInstance: module.into(),
            lpszClassName: w!("KitSetup"),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hIcon: LoadIconW(Some(module.into()), PCWSTR(1 as _)).unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassW(&class);
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let Ok(hwnd) = CreateWindowExW(WINDOW_EX_STYLE(0), w!("KitSetup"), &HSTRING::from(name()), style, 0, 0, 100, 100, None, None, Some(module.into()), None) else { return };
        let on: i32 = dark as i32;
        _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &on as *const _ as *const _, 4);
        // The size the inside needs at this screen's zoom, in the middle of the screen the window is on.
        let dpi = GetDpiForWindow(hwnd).max(96) as i32;
        let mut frame = RECT { left: 0, top: 0, right: WIDE * dpi / 96, bottom: HIGH * dpi / 96 };
        _ = windows::Win32::UI::HiDpi::AdjustWindowRectExForDpi(&mut frame, style, false, WINDOW_EX_STYLE(0), dpi as u32);
        let (w, h) = (frame.right - frame.left, frame.bottom - frame.top);
        let mut screen = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        _ = GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTOPRIMARY), &mut screen);
        let area = screen.rcWork;
        _ = SetWindowPos(hwnd, None, area.left + (area.right - area.left - w) / 2, area.top + (area.bottom - area.top - h) / 2, w, h, SWP_NOZORDER);
        _ = ShowWindow(hwnd, SW_SHOW);
        _ = SetForegroundWindow(hwnd);
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        if STATE.with_borrow(|s| s.as_ref().is_some_and(|s| matches!(s.job, Job::Remove) && s.stage != Stage::Asking)) {
            steps::leave();
        }
    }
}
