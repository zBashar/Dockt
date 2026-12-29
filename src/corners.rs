//! Hot corners: the mouse pushed into a corner of the screen does something, as on a Mac. Off until a corner is given
//! something to do. Only corners at the outside of all screens count, nothing happens while something is dragged or
//! fills the screen, and each corner acts once until the mouse has left it.
use crate::settings::Settings;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use windows::Win32::Foundation::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

/// What a corner can do, by what people read.
pub const DOES: [&str; 11] = ["Nothing", "Show desktop", "All windows", "Start", "Notifications", "Open the notch", "Lock", "Turn off display", "Screen saver", "Keep awake", "Stop keeping awake"];
/// The key that can be asked for with it.
pub const HOLDS: [&str; 5] = ["No key", "Ctrl", "Alt", "Shift", "Win"];

/// The four corners and the key, packed: one byte for each.
static WANTED: AtomicU64 = AtomicU64::new(0);
static RUNS: AtomicBool = AtomicBool::new(false);

pub fn set(s: &Settings) {
    let packed = s.corners.iter().enumerate().fold(0u64, |all, (i, c)| all | (*c as u64) << (i * 8)) | (s.corner_key as u64) << 32;
    WANTED.store(packed, Ordering::Relaxed);
    if packed & 0xFFFF_FFFF != 0 && !RUNS.swap(true, Ordering::Relaxed) {
        std::thread::spawn(watch);
    }
}

/// Which corner of this screen the point is in (0 top left, 1 top right, 2 bottom left, 3 bottom right), if that
/// corner lies at the outside of all screens.
fn corner(screens: &[[f32; 4]], x: f32, y: f32) -> Option<usize> {
    let within = |s: &[f32; 4], x: f32, y: f32| x >= s[0] && x < s[2] && y >= s[1] && y < s[3];
    let s = screens.iter().find(|s| within(s, x, y))?;
    let right = if x < s[0] + 2. { false } else if x >= s[2] - 2. { true } else { return None };
    let foot = if y < s[1] + 2. { false } else if y >= s[3] - 2. { true } else { return None };
    let (ox, oy) = (if right { s[2] + 1. } else { s[0] - 2. }, if foot { s[3] + 1. } else { s[1] - 2. });
    // Another screen beside or above it: the mouse only passes here on its way there.
    let open = |x: f32, y: f32| !screens.iter().any(|o| within(o, x, y));
    (open(ox, y) && open(x, oy)).then_some(right as usize + 2 * foot as usize)
}

/// Something fills this whole screen: a game, a film, a slideshow.
fn filled(x: i32, y: i32) -> bool {
    unsafe {
        let front = GetForegroundWindow();
        let class = crate::tasks::class_of(front);
        if front.is_invalid() || class.starts_with("Dockt") || matches!(class.as_str(), "Progman" | "WorkerW") {
            return false;
        }
        let mut r = RECT::default();
        _ = GetWindowRect(front, &mut r);
        let screen = windows::Win32::Graphics::Gdi::MonitorFromPoint(POINT { x, y }, windows::Win32::Graphics::Gdi::MONITOR_DEFAULTTONEAREST).0 as isize;
        let s = crate::glide::monitor(screen).0;
        r.left as f32 <= s[0] && r.top as f32 <= s[1] && r.right as f32 >= s[2] && r.bottom as f32 >= s[3] && !IsZoomed(front).as_bool()
    }
}

fn watch() {
    let (mut screens, mut looked) = (Vec::new(), std::time::Instant::now());
    let (mut was, mut acted): (Option<usize>, Option<(f32, f32)>) = (None, None);
    loop {
        std::thread::sleep(std::time::Duration::from_millis(30));
        let wanted = WANTED.load(Ordering::Relaxed);
        if wanted & 0xFFFF_FFFF == 0 {
            RUNS.store(false, Ordering::Relaxed);
            return;
        }
        if screens.is_empty() || looked.elapsed().as_secs() >= 3 {
            screens = crate::tile::screens().into_iter().map(|s| s.2).collect::<Vec<_>>();
            looked = std::time::Instant::now();
        }
        let mut p = POINT::default();
        if unsafe { GetCursorPos(&mut p) }.is_err() {
            continue;
        }
        let (x, y) = (p.x as f32, p.y as f32);
        if let Some((ax, ay)) = acted {
            // Once, until the mouse has really left.
            if (x - ax).abs() < 60. && (y - ay).abs() < 60. {
                continue;
            }
            acted = None;
        }
        let now = corner(&screens, x, y);
        // Two looks in a row: not when the mouse is only flung past.
        let there = now.is_some() && now == was;
        was = now;
        let Some(which) = now.filter(|_| there) else { continue };
        let does = (wanted >> (which * 8) & 0xFF) as usize;
        let down = |k: VIRTUAL_KEY| unsafe { GetAsyncKeyState(k.0 as i32) } < 0;
        let held = match wanted >> 32 {
            1 => down(VK_CONTROL),
            2 => down(VK_MENU),
            3 => down(VK_SHIFT),
            4 => down(VK_LWIN) || down(VK_RWIN),
            _ => true,
        };
        if does == 0 || !held || down(VK_LBUTTON) || down(VK_RBUTTON) || filled(p.x, p.y) {
            continue;
        }
        acted = Some((x, y));
        if matches!(wanted >> 32, 2 | 4) {
            // The key held for it must not open a menu or Start when it is let go.
            crate::switch::keys(&[0xE8]);
        }
        crate::switch::corner(does);
    }
}

/// Does it. On the thread that handles the messages.
pub fn act(does: usize) {
    match does {
        1 => crate::tile::desktop(),
        2 => crate::switch::stay(),
        3 => crate::find::toggle(),
        4 => crate::sheet::ask(1),
        5 => _ = crate::notch::called(0),
        6 => unsafe { _ = windows::Win32::System::Shutdown::LockWorkStation() },
        7 | 8 => {
            std::thread::spawn(move || unsafe {
                // The mouse comes to rest first: every movement would wake the screen again.
                std::thread::sleep(std::time::Duration::from_millis(700));
                let set = crate::base::reg_text("Control Panel\\Desktop", "SCRNSAVE.EXE").is_some_and(|s| !s.is_empty());
                if does == 8 && !set {
                    let own = format!("{}\\System32\\scrnsave.scr", std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into()));
                    _ = crate::base::open(&own, "/s");
                    return;
                }
                if let Ok(bar) = FindWindowW(w!("Dockt"), None) {
                    let (what, how) = if does == 7 { (SC_MONITORPOWER, 2) } else { (0xF140, 0) };
                    _ = PostMessageW(Some(bar), WM_SYSCOMMAND, WPARAM(what as usize), LPARAM(how));
                }
            });
        }
        9 | 10 => {
            crate::bar::awake(does == 9);
            crate::notch::changed(false);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_corners_at_the_outside_count() {
        let all = [[0., 0., 5120., 1440.], [5120., 200., 7680., 1640.]];
        assert_eq!(corner(&all, 0., 0.), Some(0));
        assert_eq!(corner(&all, 0., 1439.), Some(2));
        assert_eq!(corner(&all, 7679., 200.), Some(1));
        assert_eq!(corner(&all, 7679., 1639.), Some(3));
        // Between the two screens the mouse passes.
        assert_eq!(corner(&all, 5119., 1439.), None);
        assert_eq!(corner(&all, 5120., 200.), None);
        // The edge of the main screen above the second one is a corner of its own.
        assert_eq!(corner(&all, 5119., 0.), Some(1));
        assert_eq!(corner(&all, 5120., 1639.), Some(2));
        assert_eq!(corner(&all, 2000., 0.), None);
        assert_eq!(corner(&all, 40., 40.), None);
    }
}
