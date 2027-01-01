//! Hot corners: the mouse pushed into a corner of the screen does something, as on a Mac. Off until a corner is given
//! something to do. Every screen has four of its own. Where another screen lies beside a corner the mouse has to rest there
//! a moment, because it may only be passing. Nothing happens while something is dragged or fills the screen, and each
//! corner acts once until the mouse has left it.
use crate::settings::Settings;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::Win32::Foundation::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

/// What a corner can do: its number in the settings and what people read, in the groups they stand in on the list.
pub const DOES: [&[(usize, &str)]; 5] = [
    &[(0, "Nothing")],
    &[(APP, "Open an app…")],
    &[(1, "Show desktop"), (2, "All windows"), (11, "Window tiling")],
    &[(9, "Keep awake"), (6, "Lock"), (7, "Turn off display")],
    &[(12, "Play or pause"), (13, "Mute")],
];
/// From here on: opens the program with this place in `Settings::corner_apps`.
pub const APP: usize = 100;

/// What an older version wrote, as it is counted now: what is gone does nothing, and ending "Keep awake" is the same as it.
pub fn still(does: usize) -> usize {
    match does {
        10 => 9,
        0 | 1 | 2 | 6 | 7 | 9 | 11..=13 | APP..=255 => does,
        _ => 0,
    }
}

/// What a corner does, for people to read.
pub fn name_of(does: usize, s: &Settings) -> String {
    if does >= APP {
        return s.corner_apps.get(does - APP).map_or(String::new(), |a| crate::words::with("Open {}", &[&a.1]));
    }
    DOES.iter().flat_map(|g| g.iter()).find(|d| d.0 == does).map_or(String::new(), |d| crate::words::said(d.1).to_string())
}
/// The key that can be asked for with it.
pub const HOLDS: [&str; 5] = ["No key", "Ctrl", "Alt", "Shift", "Win"];

/// What the corners of a screen do that has none of its own, those that have, the key, and the programs.
#[derive(Default, Clone)]
struct Wanted {
    all: [usize; 4],
    own: Vec<(u32, [usize; 4])>,
    key: u32,
    apps: Vec<(String, String)>,
}
static WANTED: Mutex<Option<Wanted>> = Mutex::new(None);
static RUNS: AtomicBool = AtomicBool::new(false);

impl Wanted {
    fn none(&self) -> bool {
        self.all == [0; 4] && self.own.iter().all(|o| o.1 == [0; 4])
    }
    fn of(&self, screen: u32) -> [usize; 4] {
        self.own.iter().find(|o| o.0 == screen).map_or(self.all, |o| o.1)
    }
}

pub fn set(s: &Settings) {
    let wanted = Wanted { all: s.corners, own: s.corner_screens.clone(), key: s.corner_key, apps: s.corner_apps.clone() };
    let none = wanted.none();
    *WANTED.lock().unwrap() = Some(wanted);
    if !none && !RUNS.swap(true, Ordering::Relaxed) {
        std::thread::spawn(watch);
    }
}

/// Which screen the point is on and which corner of it (0 top left, 1 top right, 2 bottom left, 3 bottom right), and
/// whether the mouse can only pass here on its way to another screen.
fn corner(screens: &[[f32; 4]], x: f32, y: f32) -> Option<(usize, usize, bool)> {
    let within = |s: &[f32; 4], x: f32, y: f32| x >= s[0] && x < s[2] && y >= s[1] && y < s[3];
    let n = screens.iter().position(|s| within(s, x, y))?;
    let s = &screens[n];
    let right = if x < s[0] + 2. { false } else if x >= s[2] - 2. { true } else { return None };
    let foot = if y < s[1] + 2. { false } else if y >= s[3] - 2. { true } else { return None };
    let (ox, oy) = (if right { s[2] + 1. } else { s[0] - 2. }, if foot { s[3] + 1. } else { s[1] - 2. });
    let taken = |x: f32, y: f32| screens.iter().any(|o| within(o, x, y));
    Some((n, right as usize + 2 * foot as usize, taken(ox, y) || taken(x, oy)))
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
    let (mut screens, mut places, mut looked) = (Vec::new(), Vec::new(), std::time::Instant::now());
    let (mut was, mut acted): (Option<(usize, usize, std::time::Instant)>, Option<(f32, f32)>) = (None, None);
    loop {
        std::thread::sleep(std::time::Duration::from_millis(30));
        let mut p = POINT::default();
        if unsafe { GetCursorPos(&mut p) }.is_err() {
            continue;
        }
        if screens.is_empty() || looked.elapsed().as_secs() >= 3 {
            let all = crate::tile::screens();
            (screens, places) = (all.iter().map(|s| s.1).collect::<Vec<_>>(), all.iter().map(|s| s.2).collect::<Vec<_>>());
            looked = std::time::Instant::now();
            if WANTED.lock().unwrap().as_ref().is_none_or(|w| w.none()) {
                RUNS.store(false, Ordering::Relaxed);
                return;
            }
        }
        let (x, y) = (p.x as f32, p.y as f32);
        if let Some((ax, ay)) = acted {
            // Once, until the mouse has really left.
            if (x - ax).abs() < 60. && (y - ay).abs() < 60. {
                continue;
            }
            acted = None;
        }
        let Some((screen, which, passing)) = corner(&places, x, y) else {
            was = None;
            continue;
        };
        // Not when the mouse is only flung past.
        let Some(since) = was.filter(|w| (w.0, w.1) == (screen, which)).map(|w| w.2) else {
            was = Some((screen, which, std::time::Instant::now()));
            continue;
        };
        if passing && since.elapsed().as_millis() < 260 {
            continue;
        }
        let Some((does, key)) = WANTED.lock().unwrap().as_ref().map(|w| (w.of(screens[screen])[which], w.key)) else { continue };
        let down = |k: VIRTUAL_KEY| unsafe { GetAsyncKeyState(k.0 as i32) } < 0;
        let held = match key {
            1 => down(VK_CONTROL),
            2 => down(VK_MENU),
            3 => down(VK_SHIFT),
            4 => down(VK_LWIN) || down(VK_RWIN),
            _ => true,
        };
        // A file taken from the desktop goes back to the windows by the same corner.
        let carries = down(VK_LBUTTON) && !(does == 1 && crate::tile::away());
        if does == 0 || !held || carries || down(VK_RBUTTON) || filled(p.x, p.y) {
            continue;
        }
        acted = Some((x, y));
        if matches!(key, 2 | 4) {
            // The key held for it must not open a menu or Start when it is let go.
            crate::switch::keys(&[0xE8]);
        }
        crate::switch::corner(does);
    }
}

/// Does it. On the thread that handles the messages.
pub fn act(does: usize) {
    match does {
        6 | 7 if crate::base::harmless() => {}
        1 => crate::tile::desktop(),
        2 => crate::switch::stay(),
        6 => unsafe { _ = windows::Win32::System::Shutdown::LockWorkStation() },
        7 => {
            std::thread::spawn(move || unsafe {
                // The mouse comes to rest first: every movement would wake the screen again.
                std::thread::sleep(std::time::Duration::from_millis(700));
                if let Ok(bar) = FindWindowW(w!("Dockt"), None) {
                    _ = PostMessageW(Some(bar), WM_SYSCOMMAND, WPARAM(SC_MONITORPOWER as usize), LPARAM(2));
                }
            });
        }
        9 => {
            let on = crate::bar::awake_till().is_none();
            crate::bar::awake(on);
            crate::notch::changed(false);
            crate::notch::says(0xE708, if on { "Stays awake" } else { "May sleep" });
        }
        11 => {
            let mut on = false;
            crate::sheet::tiling(|s| {
                s.tiling = !s.tiling;
                on = s.tiling;
            });
            crate::notch::says(0xF0E2, if on { "Tiling on" } else { "Tiling off" });
        }
        12 => crate::bar::play_pause(),
        13 => {
            crate::system::toggle_mute();
        }
        APP.. => {
            let id = WANTED.lock().unwrap().as_ref().and_then(|w| w.apps.get(does - APP).cloned());
            if let Some((id, _)) = id {
                // Away from the thread that moves things: Windows takes its time with some of them.
                std::thread::spawn(move || crate::tasks::start(&id));
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_screen_has_four() {
        let all = [[0., 0., 5120., 1440.], [5120., 200., 7680., 1640.]];
        assert_eq!(corner(&all, 0., 0.), Some((0, 0, false)));
        assert_eq!(corner(&all, 0., 1439.), Some((0, 2, false)));
        assert_eq!(corner(&all, 7679., 200.), Some((1, 1, false)));
        assert_eq!(corner(&all, 7679., 1639.), Some((1, 3, false)));
        // Between the two screens the mouse may only be passing.
        assert_eq!(corner(&all, 5119., 1439.), Some((0, 3, true)));
        assert_eq!(corner(&all, 5120., 200.), Some((1, 0, true)));
        assert_eq!(corner(&all, 5119., 0.), Some((0, 1, false)));
        assert_eq!(corner(&all, 5120., 1639.), Some((1, 2, false)));
        assert_eq!(corner(&all, 2000., 0.), None);
        assert_eq!(corner(&all, 40., 40.), None);
    }

    #[test]
    fn older_choices_are_understood() {
        assert_eq!((0..=11).map(still).collect::<Vec<_>>(), [0, 1, 2, 0, 0, 0, 6, 7, 0, 9, 9, 11]);
    }
}
