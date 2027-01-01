//! Alt+Tab: every open window as a card that shows the window as it is right now. Tab and Shift+Tab or the arrows move
//! along, a letter or two of a name narrow the cards down, and letting go of Alt goes to the chosen one.
//!
//! Windows shows every key to the watcher below before any program gets it. The watcher holds back Tab while Alt is
//! down, and the keys typed while the cards are open. When this program is not running, Alt+Tab is Windows' own again.
use crate::base::*;
use crate::look::*;
use crate::rules;
use crate::settings::Settings;
use crate::tasks;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

const CLASS: PCWSTR = w!("DocktSwitch");
const WM_STEP: u32 = WM_APP + 20;
const WM_KEY: u32 = WM_APP + 21;
const WM_DONE: u32 = WM_APP + 22;
const WM_ICON: u32 = WM_APP + 23;
/// Marks the keys this program presses itself.
const OURS: usize = 0x446F_636B;

/// A card from the top: a strip with its number and its cross, the live picture, then two lines of names.
const HEAD: f32 = 34.;
/// The room round a card's picture, and round a card for the ring of the chosen one.
const EDGE: f32 = 6.;
const RING: f32 = 4.;
/// The line at the foot: what is typed to find a window. It is there only while something is typed.
const FOOT: f32 = 36.;
const PAD: f32 = rules::PAD;
const GAP: f32 = rules::GAP;
/// How much of a card that is not the chosen one is there.
const DIM: f32 = 0.95;

static ON: AtomicBool = AtomicBool::new(false);
static ALT: AtomicBool = AtomicBool::new(false);
static OPEN: AtomicBool = AtomicBool::new(false);
/// The cards were asked for without a key held: they stay until something is chosen, and the keys are theirs.
static STAYS: AtomicBool = AtomicBool::new(false);
/// Windows+D moves the windows aside (`tile::desktop`).
static ASIDE: AtomicBool = AtomicBool::new(false);
static WINDOW: AtomicIsize = AtomicIsize::new(0);
/// The Windows key, pressed alone, opens this program's search.
static WIN_ON: AtomicBool = AtomicBool::new(false);
static WIN: AtomicBool = AtomicBool::new(false);
static WIN_USED: AtomicBool = AtomicBool::new(false);
/// Says to this program's window that the Windows key was let go, as far as is known alone.
const WM_ALONE: u32 = WM_APP + 61;
/// The moment after it is over.
const WM_MOMENT: u32 = WM_APP + 62;
static WAITS: AtomicBool = AtomicBool::new(false);
/// For the tests (`DOCKT_KEYS_TEST`): what was heard of the Windows key and what was made of it, written to `keys.txt`.
static TOLD: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
pub fn note(line: String) {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *ON.get_or_init(|| std::env::var("DOCKT_KEYS_TEST").is_ok() && std::env::var("DOCKT_FOLDER").is_ok()) {
        let mut told = TOLD.lock().unwrap_or_else(|e| e.into_inner());
        *told += &line;
        *told += "\r\n";
        _ = std::fs::write(crate::base::join(&std::env::var("DOCKT_FOLDER").unwrap_or_default(), "keys.txt"), told.as_bytes());
    }
}

/// What is typed between the Windows key and the moment the search has the keyboard: held here, in the order it came, and
/// typed into the search as soon as it listens, so that no letter is lost or lands in the program before. Until when
/// (0: nothing is held), and each key with its scan code and whether it went up. It is never written down anywhere.
static HOLD: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static HELD: std::sync::Mutex<Held> = std::sync::Mutex::new(Held { keys: Vec::new(), down: Vec::new() });
/// The held keys are being typed at this moment.
static GIVES: AtomicBool = AtomicBool::new(false);

struct Held {
    keys: Vec<(u16, u16, bool, bool)>,
    /// Held when they went down, and not up again yet.
    down: Vec<u16>,
}

/// Holds a key back. False: it goes its way.
fn hold(k: &KBDLLHOOKSTRUCT, down: bool) -> bool {
    let until = HOLD.load(Ordering::SeqCst);
    if until == 0 {
        return false;
    }
    let go = matches!(VIRTUAL_KEY(k.vkCode as u16), VK_LWIN | VK_RWIN | VK_LCONTROL | VK_RCONTROL | VK_LMENU | VK_RMENU);
    if go || ticks() > until {
        hand_on();
        return false;
    }
    let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
    // The last of them may have been typed in the meantime.
    if HOLD.load(Ordering::SeqCst) == 0 {
        return false;
    }
    let key = k.vkCode as u16;
    // A key that went down before belongs to the program that saw it go down.
    if down {
        if !held.down.contains(&key) {
            held.down.push(key);
        }
    } else if let Some(at) = held.down.iter().position(|d| *d == key) {
        held.down.remove(at);
    } else {
        return false;
    }
    held.keys.push((key, k.scanCode as u16, k.flags.contains(LLKHF_EXTENDED), !down));
    true
}

/// The keys held back are typed now, into whatever has the keyboard. Windows takes them one by one, so a key pressed
/// meanwhile would overtake the last of them: it is held like the others until none is left.
pub fn hand_on() {
    if HOLD.load(Ordering::SeqCst) == 0 || GIVES.swap(true, Ordering::SeqCst) {
        return;
    }
    loop {
        let keys: Vec<INPUT> = {
            let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
            if held.keys.is_empty() {
                HOLD.store(0, Ordering::SeqCst);
                held.down.clear();
                break;
            }
            HOLD.store(ticks() + 900, Ordering::SeqCst);
            held.keys
                .drain(..)
                .map(|(key, scan, far, up)| {
                    let mut flags = KEYBD_EVENT_FLAGS(0);
                    if up {
                        flags |= KEYEVENTF_KEYUP;
                    }
                    if far {
                        flags |= KEYEVENTF_EXTENDEDKEY;
                    }
                    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(key), wScan: scan, dwFlags: flags, dwExtraInfo: OURS, ..Default::default() } } }
                })
                .collect()
        };
        unsafe { SendInput(&keys, size_of::<INPUT>() as i32) };
    }
    GIVES.store(false, Ordering::SeqCst);
}

/// Whether the cards of Alt+Tab are up.
pub fn is_open() -> bool {
    OPEN.load(Ordering::Relaxed)
}

pub fn set_win(on: bool) {
    WIN_ON.store(on, Ordering::Relaxed);
}

pub fn set_aside(on: bool) {
    ASIDE.store(on, Ordering::Relaxed);
}

/// A hot corner was reached; it acts on the thread that handles the messages.
pub fn corner(does: usize) {
    tell(WM_ALONE, 40 + does);
}

/// All windows as cards, to choose with the mouse or the keys; asked again they go.
pub fn stay() {
    if OPEN.swap(false, Ordering::Relaxed) {
        STAYS.store(false, Ordering::Relaxed);
        tell(WM_DONE, 0);
    } else {
        STAYS.store(true, Ordering::Relaxed);
        OPEN.store(true, Ordering::Relaxed);
        tell(WM_STEP, 0);
    }
}

pub fn set_on(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

fn tell(message: u32, w: usize) {
    unsafe { _ = PostMessageW(Some(HWND(WINDOW.load(Ordering::Relaxed) as *mut _)), message, WPARAM(w), LPARAM(0)) }
}

/// The window in front when the Windows key went down: if another is in front when it goes up, a shortcut opened it.
static FRONT: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
/// That window was one of this program's own. If it goes away while the key is held, the press still belongs here:
/// Windows must not answer it with its own Start.
static FRONT_OURS: AtomicBool = AtomicBool::new(false);

/// Whether no other window came to the front since then. This program's own search does not count: pressed twice quickly,
/// the key goes down for the second time just before the search of the first time is there.
fn same_front() -> bool {
    unsafe {
        let now = GetForegroundWindow();
        FRONT.load(Ordering::Relaxed) == now.0 as isize || is_ours(now)
    }
}

fn is_ours(window: HWND) -> bool {
    let mut owner = 0;
    unsafe {
        GetWindowThreadProcessId(window, Some(&mut owner));
        owner == windows::Win32::System::Threading::GetCurrentProcessId()
    }
}

/// The keys whose notes Windows would show itself: this program does what they say and shows its own. True: the key was
/// taken.
fn pops(k: &KBDLLHOOKSTRUCT, down: bool) -> bool {
    use crate::pop;
    static HELD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let key = VIRTUAL_KEY(k.vkCode as u16);
    let sound = match key {
        VK_VOLUME_UP => Some(pop::LOUDER),
        VK_VOLUME_DOWN => Some(pop::QUIETER),
        VK_VOLUME_MUTE => Some(pop::MUTE),
        _ => None,
    };
    if let Some(what) = sound {
        // Held down, louder and quieter go on, but the sound does not go on and off.
        let again = down && HELD.swap(k.vkCode, Ordering::Relaxed) == k.vkCode;
        if !down {
            HELD.store(0, Ordering::Relaxed);
        } else if !(again && what == pop::MUTE) {
            pop::press(what);
        }
        return true;
    }
    if pop::chooses() {
        let what = match key {
            VK_LEFT => Some(if crate::words::arabic() { pop::ON } else { pop::BACK }),
            VK_RIGHT => Some(if crate::words::arabic() { pop::BACK } else { pop::ON }),
            VK_UP => Some(pop::BACK),
            VK_DOWN => Some(pop::ON),
            VK_RETURN => Some(pop::TAKE),
            VK_ESCAPE => Some(pop::AWAY),
            _ => None,
        };
        if let Some(what) = what {
            if down {
                pop::press(what);
            }
            return true;
        }
    }
    if !matches!(key, VK_SPACE | VK_P) {
        return false;
    }
    if !down {
        _ = HELD.compare_exchange(k.vkCode, 0, Ordering::Relaxed, Ordering::Relaxed);
        return false;
    }
    let is = |key: VIRTUAL_KEY| unsafe { GetAsyncKeyState(key.0 as i32) < 0 };
    if !(is(VK_LWIN) || is(VK_RWIN)) || is(VK_CONTROL) || is(VK_MENU) || (key == VK_P && is(VK_SHIFT)) {
        return false;
    }
    // With one language alone there is nothing to go to.
    if key == VK_SPACE && !crate::base::demo() && crate::system::keyboards() < 2 {
        return false;
    }
    WIN_USED.store(true, Ordering::Relaxed);
    if HELD.swap(k.vkCode, Ordering::Relaxed) != k.vkCode {
        nothing();
        pop::press(if key == VK_P { pop::PROJECT } else { pop::LANGUAGE });
    }
    true
}

/// A key that means nothing goes in between, so that Windows does not open its Start when the Windows key is let go.
fn nothing() {
    let one = |up| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(0xE8), dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, dwExtraInfo: OURS, ..Default::default() } } };
    unsafe { SendInput(&[one(false), one(true)], size_of::<INPUT>() as i32) };
}

/// The key pressed last together with the Windows key, for as long as it is held.
static LAST: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static SINCE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

unsafe extern "system" fn watch(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if code == HC_ACTION as i32 {
            let k = &*(l.0 as *const KBDLLHOOKSTRUCT);
            if k.dwExtraInfo != OURS && k.vkCode != 0xE8 && hold(k, matches!(w.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN)) {
                return LRESULT(1);
            }
        }
        if code == HC_ACTION as i32 && crate::pop::own() {
            let k = &*(l.0 as *const KBDLLHOOKSTRUCT);
            if k.dwExtraInfo != OURS && pops(k, matches!(w.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN)) {
                return LRESULT(1);
            }
        }
        if code == HC_ACTION as i32 && WIN_ON.load(Ordering::Relaxed) {
            let k = &*(l.0 as *const KBDLLHOOKSTRUCT);
            if matches!(k.vkCode, 0x5B | 0x5C | 0xE8) {
                note(format!("{} key {:X} msg {:X} ours {} win {} used {} front {:X} now {:X}", k.time, k.vkCode, w.0, k.dwExtraInfo == OURS, WIN.load(Ordering::Relaxed), WIN_USED.load(Ordering::Relaxed), FRONT.load(Ordering::Relaxed), GetForegroundWindow().0 as isize));
            }
            // The key that means nothing, from whomever it comes (also from our other tools, which mark theirs as we
            // mark ours): another program took a key together with the Windows key, so it was not pressed alone.
            if k.vkCode == 0xE8 && WIN.load(Ordering::Relaxed) {
                WIN_USED.store(true, Ordering::Relaxed);
            }
            if k.dwExtraInfo != OURS {
                let down = matches!(w.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
                // Ctrl+Esc is the Windows key for keyboards without one.
                if k.vkCode == VK_ESCAPE.0 as u32 && down && GetAsyncKeyState(VK_CONTROL.0 as i32) < 0 && GetAsyncKeyState(VK_SHIFT.0 as i32) >= 0 && GetAsyncKeyState(VK_MENU.0 as i32) >= 0 {
                    if LAST.swap(k.vkCode, Ordering::Relaxed) != k.vkCode {
                        tell(WM_ALONE, 19);
                    }
                    return LRESULT(1);
                }
                // Let go it may be pressed again at once.
                if !down {
                    _ = LAST.compare_exchange(k.vkCode, 0, Ordering::Relaxed, Ordering::Relaxed);
                }
                if k.vkCode == VK_LWIN.0 as u32 || k.vkCode == VK_RWIN.0 as u32 {
                    if down {
                        // A press is new when the key was up until now. What was believed does not count: the lock
                        // screen and questions of Windows take the letting go of a key away from this program.
                        let was_down = GetAsyncKeyState(VK_LWIN.0 as i32) < 0 || GetAsyncKeyState(VK_RWIN.0 as i32) < 0;
                        if !WIN.swap(true, Ordering::Relaxed) || !was_down {
                            WIN_USED.store(false, Ordering::Relaxed);
                            // This program listens first from here on, so that the next key is heard here even when
                            // another program takes it away from all who listen after it.
                            first();
                            let front = GetForegroundWindow();
                            FRONT.store(front.0 as isize, Ordering::Relaxed);
                            FRONT_OURS.store(is_ours(front), Ordering::Relaxed);
                            // With a file in the hand the two keys come quickly, and the D may be the first of them.
                            if crate::base::pressed() && ASIDE.load(Ordering::Relaxed) && GetAsyncKeyState(0x44) < 0 {
                                WIN_USED.store(true, Ordering::Relaxed);
                                LAST.store(0x44, Ordering::Relaxed);
                                SINCE.store(k.time, Ordering::Relaxed);
                                nothing();
                                tell(WM_ALONE, 10 + 31);
                            }
                        }
                    } else if WIN.swap(false, Ordering::Relaxed) && !WIN_USED.load(Ordering::Relaxed) && (same_front() || FRONT_OURS.load(Ordering::Relaxed) || crate::tile::turned()) {
                        // Windows opens its Start when the key goes up with nothing in between. So a key that means
                        // nothing goes in between, and then the Windows key is let go by us.
                        let one = |key: u16, up| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(key), dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, dwExtraInfo: OURS, ..Default::default() } } };
                        SendInput(&[one(0xE8, false), one(0xE8, true), one(k.vkCode as u16, true)], size_of::<INPUT>() as i32);
                        // The search opens a moment later, once it is sure that no other key went with it.
                        note("alone".into());
                        // Windows+D put the windows away or brought them back just now: then another one is in front by our
                        // own doing, and the key was still pressed alone.
                        // While something is carried by the mouse the search would only be in the way.
                        if (same_front() || crate::tile::turned()) && !crate::base::pressed() {
                            // One that is just leaving comes back, and the letters are for it.
                            if !crate::find::stays() {
                                HOLD.store(ticks() + 900, Ordering::SeqCst);
                            }
                            tell(WM_ALONE, 0);
                        }
                        return LRESULT(1);
                    }
                } else if down && WIN.load(Ordering::Relaxed) && GetAsyncKeyState(VK_LWIN.0 as i32) >= 0 && GetAsyncKeyState(VK_RWIN.0 as i32) >= 0 {
                    // The Windows key was let go where this program could not see it.
                    WIN.store(false, Ordering::Relaxed);
                } else if down && WIN.load(Ordering::Relaxed) {
                    WIN_USED.store(true, Ordering::Relaxed);
                    // The shortcuts of Windows for things this program has its own of: quick controls (A), the day
                    // and its notifications (N), the search (Q). With Shift, Ctrl or Alt they stay as they are.
                    let more = [VK_SHIFT, VK_CONTROL, VK_MENU].iter().any(|&m| GetAsyncKeyState(m.0 as i32) < 0);
                    let ours = match k.vkCode as u8 {
                        b'A' => Some(0),
                        b'N' => Some(1),
                        // The search, as in Windows: on S and on Q.
                        b'S' | b'Q' => Some(9),
                        // The desktop, with the windows moved aside.
                        b'D' if ASIDE.load(Ordering::Relaxed) => Some(31),
                        // While windows lie in a layout the arrows move the one in front in it. Windows would pull it out.
                        way @ 0x25..=0x28 if crate::tile::holds_front() => Some(100 + (way - 0x25) as usize),
                        // The apps of the dock by their number, and what Windows' own Start button has behind it.
                        n @ b'1'..=b'9' if crate::dock::answers() => Some(110 + (n - b'1') as usize),
                        b'X' if crate::dock::answers() => Some(120),
                        // The apps by the keys alone: Windows' own taskbar is away, and would take the keys unseen.
                        b'T' if crate::dock::answers() && crate::taskbar::away() => Some(122),
                        // The icons by the clock: Windows' own taskbar comes for them.
                        b'B' if crate::dock::answers() && crate::taskbar::away() => Some(121),
                        _ => None,
                    };
                    // With Shift a number asks for one more window of the app.
                    let new = matches!(ours, Some(110..=118)) && GetAsyncKeyState(VK_SHIFT.0 as i32) < 0 && GetAsyncKeyState(VK_CONTROL.0 as i32) >= 0 && GetAsyncKeyState(VK_MENU.0 as i32) >= 0;
                    if let Some(which) = ours.filter(|_| !more || new) {
                        // A key held down says itself again and again: only its first time counts.
                        let again = LAST.swap(k.vkCode, Ordering::Relaxed) == k.vkCode && k.time.wrapping_sub(SINCE.load(Ordering::Relaxed)) < 600;
                        SINCE.store(k.time, Ordering::Relaxed);
                        if again {
                            return LRESULT(1);
                        }
                        // A key that means nothing goes in between, so that Windows does not open its Start when the
                        // Windows key is let go.
                        let one = |up| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(0xE8), dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, dwExtraInfo: OURS, ..Default::default() } } };
                        SendInput(&[one(false), one(true)], size_of::<INPUT>() as i32);
                        _ = PostMessageW(Some(HWND(WINDOW.load(Ordering::Relaxed) as *mut _)), WM_ALONE, WPARAM(10 + which), LPARAM(new as isize));
                        return LRESULT(1);
                    }
                }
            }
        }
        if code == HC_ACTION as i32 && (ON.load(Ordering::Relaxed) || STAYS.load(Ordering::Relaxed)) {
            let k = &*(l.0 as *const KBDLLHOOKSTRUCT);
            if k.dwExtraInfo != OURS {
                let down = matches!(w.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
                if down && k.vkCode == VK_ESCAPE.0 as u32 {
                    // Esc folds the dashboard too; the key itself goes on to whoever has the keyboard.
                    tell(WM_ALONE, 2);
                }
                let key = VIRTUAL_KEY(k.vkCode as u16);
                if STAYS.load(Ordering::Relaxed) && OPEN.load(Ordering::Relaxed) {
                    // Shift and Ctrl go their way: held back, Windows would not know of them (Shift+Tab goes backwards), and
                    // one that was held before would stay held for ever.
                    if matches!(key, VK_SHIFT | VK_LSHIFT | VK_RSHIFT | VK_CONTROL | VK_LCONTROL | VK_RCONTROL) || !down && matches!(key, VK_LWIN | VK_RWIN | VK_LMENU | VK_RMENU | VK_MENU) {
                        if !down && key != VK_LWIN && key != VK_RWIN {
                            ALT.store(false, Ordering::Relaxed);
                        }
                        return CallNextHookEx(None, code, w, l);
                    }
                    if down {
                        match key {
                            VK_ESCAPE | VK_LWIN | VK_RWIN | VK_LMENU | VK_RMENU => {
                                OPEN.store(false, Ordering::Relaxed);
                                tell(WM_DONE, 0);
                                if key != VK_ESCAPE {
                                    return CallNextHookEx(None, code, w, l);
                                }
                            }
                            VK_TAB => tell(WM_STEP, (GetAsyncKeyState(VK_SHIFT.0 as i32) < 0) as usize),
                            _ => tell(WM_KEY, k.vkCode as usize),
                        }
                    }
                    return LRESULT(1);
                }
                if matches!(key, VK_LMENU | VK_RMENU | VK_MENU) {
                    ALT.store(down, Ordering::Relaxed);
                    if !down && OPEN.swap(false, Ordering::Relaxed) {
                        tell(WM_DONE, 1);
                    }
                } else if (ALT.load(Ordering::Relaxed) || GetAsyncKeyState(VK_MENU.0 as i32) < 0) && down {
                    let open = OPEN.load(Ordering::Relaxed);
                    let other = [VK_CONTROL, VK_LWIN, VK_RWIN].iter().any(|&m| GetAsyncKeyState(m.0 as i32) < 0);
                    if key == VK_TAB && !other {
                        if !OPEN.swap(true, Ordering::Relaxed) {
                            // Alt pressed and let go with nothing in between opens the menu of the program in front.
                            // A key that means nothing goes in between.
                            let one = |up| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(0xE8), dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, dwExtraInfo: OURS, ..Default::default() } } };
                            SendInput(&[one(false), one(true)], size_of::<INPUT>() as i32);
                        }
                        tell(WM_STEP, (GetAsyncKeyState(VK_SHIFT.0 as i32) < 0) as usize);
                        return LRESULT(1);
                    }
                    if open && !matches!(key, VK_SHIFT | VK_LSHIFT | VK_RSHIFT) {
                        if key == VK_ESCAPE {
                            OPEN.store(false, Ordering::Relaxed);
                            tell(WM_DONE, 0);
                        } else {
                            tell(WM_KEY, k.vkCode as usize);
                        }
                        return LRESULT(1);
                    }
                } else if ALT.load(Ordering::Relaxed) && OPEN.load(Ordering::Relaxed) && key == VK_TAB {
                    return LRESULT(1); // the letting go of a Tab that was held back
                }
            }
        }
        CallNextHookEx(None, code, w, l)
    }
}

struct Card {
    window: isize,
    title: String,
    program: String,
    path: String,
    lower: String,
}

struct Switch {
    hwnd: HWND,
    /// The room on the screen it came up on.
    area: RECT,
    canvas: Canvas,
    look: Look,
    square: bool,
    all: Vec<Card>,
    shown: Vec<usize>,
    chosen: usize,
    /// Where the frame of the chosen card is right now: it glides to the chosen one.
    glide: Option<[f32; 4]>,
    glide_at: u64,
    /// What is typed, in the letters of the keyboard's language, and the same keys in Latin ones: either finds a name.
    typed: String,
    latin: String,
    thumbs: Vec<isize>,
    pictures: HashMap<String, Picture>,
    icons: HashMap<String, ID2D1Bitmap>,
    zones: Vec<Rect>,
    /// How wide a card is and how tall its picture: as big as the screen lets them be for the windows there are.
    shot: f32,
    /// The bar is at the top: the cards hang under it and grow out of it downwards.
    top: bool,
    /// When the cards came, and when they began to go (0: they stay).
    born: u64,
    gone: u64,
    /// How bright each card is right now, and what Windows was last told about its live picture.
    bright: Vec<f32>,
    told: Vec<u8>,
    bright_at: u64,
    /// The card under the mouse.
    hot: Option<usize>,
    /// The card, or its cross, the mouse went down on: let go on something else, nothing was meant.
    down: Option<(usize, bool)>,
}

thread_local! {
    static THE: RefCell<Option<Switch>> = const { RefCell::new(None) };
}

/// How wide a window is for its height, also when it is put down.
fn shape(window: HWND) -> f32 {
    unsafe {
        let mut place = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        let mut r = RECT::default();
        if IsIconic(window).as_bool() && GetWindowPlacement(window, &mut place).is_ok() {
            r = place.rcNormalPosition;
        } else {
            _ = GetWindowRect(window, &mut r);
        }
        let (w, h) = ((r.right - r.left) as f32, (r.bottom - r.top) as f32);
        if w < 8. || h < 8. { 1.6 } else { w / h }
    }
}

fn with<R>(f: impl FnOnce(&mut Switch) -> R) -> Option<R> {
    THE.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(f)))
}

impl Switch {
    fn visible(&self) -> bool {
        self.gone == 0 && unsafe { IsWindowVisible(self.hwnd).as_bool() }
    }

    fn drop_thumbs(&mut self) {
        for t in self.thumbs.drain(..) {
            unsafe { _ = DwmUnregisterThumbnail(t) }
        }
    }

    fn open(&mut self) {
        crate::dock::calm();
        crate::bar::calm();
        let settings = Settings::load();
        let theme = settings.theme_of(crate::settings::PANELS);
        self.look = Look::read(&theme);
        // Signs drawn for the other ground (light on dark, dark on light) are made anew.
        self.icons.clear();
        self.square = theme.square();
        self.top = settings.top;
        (self.born, self.gone, self.hot) = (ticks(), 0, None);
        _ = self.canvas.set_fonts(&theme);
        self.all = tasks::open_windows().into_iter().map(|(window, title, program, path)| Card { window, lower: crate::words::letters(&format!("{title} {program}")).to_lowercase(), title, program, path }).collect();
        self.typed.clear();
        self.latin.clear();
        self.filter();
        // The window before this one is one press away.
        // On the bare desktop it is the first one: no window is in use there.
        let bare = unsafe { matches!(tasks::class_of(GetForegroundWindow()).as_str(), "Progman" | "WorkerW") };
        self.chosen = if self.shown.len() > 1 && !bare { 1 } else { 0 };
        self.glide = None;
        let size = (32. * self.canvas.scale()).round() as i32;
        let wanted: Vec<String> = self.all.iter().map(|c| c.path.clone()).filter(|p| !self.pictures.contains_key(p)).collect();
        for p in &wanted {
            self.pictures.insert(p.clone(), Picture::default());
        }
        tasks::want_icons(Win::of(self.hwnd), WM_ICON, wanted, size);
    }

    fn filter(&mut self) {
        let typed = crate::words::letters(&self.typed);
        let found = |typed: &str, i: usize| typed.split_whitespace().all(|w| self.all[i].lower.contains(w));
        self.shown = (0..self.all.len()).filter(|&i| found(&typed, i) || found(&self.latin, i) && !self.latin.trim().is_empty()).collect();
        self.chosen = 0;
        self.glide = None;
        self.lay_out();
    }

    /// Sizes the window for the cards there are and puts the live pictures in their places: one row by the bar while
    /// the windows fit in it, rows that share the screen when there are too many.
    fn lay_out(&mut self) {
        self.drop_thumbs();
        unsafe {
            // While it is open it stays on the screen it came up on.
            if self.area.right <= self.area.left || !IsWindowVisible(self.hwnd).as_bool() {
                self.area = come_here(self.hwnd).free;
                self.canvas.resize();
            }
            let (scale, area) = (self.canvas.scale(), self.area);
            let (wide, tall) = ((area.right - area.left) as f32 / scale, (area.bottom - area.top) as f32 / scale);
            // Like the switcher of Windows: every card as tall as the others and as wide as its window is,
            // its sign and name on top, in one row while that fits and in more rows after.
            let between = GAP + 2. * RING + 6.;
            let foot = if self.typed.is_empty() { 0. } else { FOOT };
            let (room_w, room_h) = (wide * 0.94 - 2. * PAD, tall * 0.86 - 2. * PAD - foot);
            let shapes: Vec<f32> = self.shown.iter().map(|&i| shape(HWND(self.all[i].window as *mut _))).collect();
            let wrap = |shot: f32| -> Vec<Vec<f32>> {
                let mut rows: Vec<Vec<f32>> = vec![Vec::new()];
                let mut used = 0.;
                for part in &shapes {
                    let w = (shot * part).clamp(shot * 0.7, shot * 2.4) + 2. * EDGE;
                    if used > 0. && used + w > room_w {
                        rows.push(Vec::new());
                        used = 0.;
                    }
                    rows.last_mut().unwrap().push(w);
                    used += w + between;
                }
                rows
            };
            let high = |shot: f32| HEAD + shot + EDGE;
            let mut shot = 240.;
            let mut rows = wrap(shot);
            while shot > 110. {
                let fits = rows.len() as f32 * (high(shot) + between) - between <= room_h;
                // Two rows of large pictures are better than one row of small ones, but one row comes first.
                if fits && (rows.len() == 1 || shot <= 190.) {
                    break;
                }
                shot -= 10.;
                rows = wrap(shot);
            }
            let fit = (((room_h + between) / (high(shot) + between)) as usize).max(1);
            rows.truncate(fit);
            // With more windows than there is room for the last ones used are here; the others are found by typing.
            self.shown.truncate(rows.iter().map(Vec::len).sum());
            self.shot = shot;
            let widest = rows.iter().map(|r| r.iter().sum::<f32>() + between * (r.len().max(1) - 1) as f32).fold(0., f32::max);
            let w = (2. * PAD + 2. * RING + widest).max(360.);
            let h = PAD + RING + rows.len() as f32 * (high(shot) + between) - between + RING + if foot > 0. { foot + PAD / 2. } else { PAD };
            let (pw, ph) = ((w * scale) as i32, (h * scale) as i32);
            let away = (GAP * scale) as i32;
            let x = area.left + (area.right - area.left - pw) / 2;
            // In the middle of the screen, where the eyes are.
            let _ = away;
            let y = area.top + (area.bottom - area.top - ph) / 2;
            if !IsWindowVisible(self.hwnd).as_bool() {
                _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), x, y, pw, ph, SWP_NOACTIVATE);
                self.canvas.ready(self.look.sees());
            }
            _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), x, y, pw, ph, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            self.canvas.resize();
            self.zones.clear();
            let mut n = 0;
            self.canvas.mirror(crate::words::arabic(), w);
            for (row, cards) in rows.iter().enumerate() {
                let all: f32 = cards.iter().sum::<f32>() + between * (cards.len().max(1) - 1) as f32;
                let mut l = (w - all) / 2.;
                let t = PAD + RING + row as f32 * (high(shot) + between);
                for card in cards {
                    let Some(&i) = self.shown.get(n) else { break };
                    self.zones.push(rect(l, t, l + card, t + high(shot)));
                    let source = HWND(self.all[i].window as *mut _);
                    // A window that is put down keeps the picture Windows drew of it last. It comes into sight with its card.
                    self.thumbs.push(crate::peek::filling(self.hwnd, source.0 as isize, self.canvas.flip(rect(l + EDGE, t + HEAD, l + card - EDGE, t + HEAD + shot)), scale, 0));
                    l += card + between;
                    n += 1;
                }
            }
            self.bright = vec![0.; self.zones.len()];
            self.told = vec![0; self.zones.len()];
            crate::beat::on(self.hwnd, 9);
            _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    fn close(&mut self, go: bool) {
        let target = self.shown.get(self.chosen).map(|&i| self.all[i].window);
        // The window comes first and at once. The cards fade away after it, on their own time.
        if go && let Some(window) = target {
            tasks::show(window);
        }
        STAYS.store(false, Ordering::Relaxed);
        self.gone = ticks();
        crate::beat::on(self.hwnd, 9);
        unsafe { _ = InvalidateRect(Some(self.hwnd), None, false) }
    }

    /// The cards are gone: nothing of them is left on the screen.
    fn put_away(&mut self) {
        self.drop_thumbs();
        self.gone = 0;
        crate::beat::off(self.hwnd, 9);
        unsafe { _ = ShowWindow(self.hwnd, SW_HIDE) }
    }

    /// Closes the window of a card. The cards stay, without it.
    fn shut(&mut self, n: usize) {
        let Some(&i) = self.shown.get(n) else { return };
        unsafe { _ = PostMessageW(Some(HWND(self.all[i].window as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0)) }
        self.all.remove(i);
        let chosen = self.chosen;
        self.filter();
        self.chosen = chosen.min(self.shown.len().saturating_sub(1));
        if self.all.is_empty() {
            OPEN.store(false, Ordering::Relaxed);
            self.close(false);
        }
    }

    fn step(&mut self, by: i32) {
        let n = self.shown.len() as i32;
        if n > 0 {
            self.chosen = (self.chosen as i32 + by).rem_euclid(n) as usize;
            unsafe { _ = InvalidateRect(Some(self.hwnd), None, false) }
        }
    }

    /// To the row above or below, onto the picture that stands nearest; from the last row to the first one.
    fn row(&mut self, by: f32) {
        let Some(own) = self.zones.get(self.chosen).copied() else { return };
        let mut tops: Vec<f32> = self.zones.iter().map(|z| z.t).collect();
        tops.dedup();
        let at = tops.iter().position(|t| *t == own.t).unwrap_or(0) as i32;
        let top = tops[(at + by as i32).rem_euclid(tops.len() as i32) as usize];
        let far = |z: &Rect| ((z.l + z.r) / 2. - (own.l + own.r) / 2.).abs();
        if let Some(n) = (0..self.zones.len()).filter(|n| self.zones[*n].t == top).min_by(|a, b| far(&self.zones[*a]).total_cmp(&far(&self.zones[*b]))) {
            self.chosen = n;
            unsafe { _ = InvalidateRect(Some(self.hwnd), None, false) }
        }
    }

    fn key(&mut self, key: u32) {
        match VIRTUAL_KEY(key as u16) {
            // In Arabic the cards begin at the right.
            VK_RIGHT | VK_LEFT => self.step(if (VIRTUAL_KEY(key as u16) == VK_RIGHT) != crate::words::arabic() { 1 } else { -1 }),
            VK_DOWN => self.row(1.),
            VK_UP => self.row(-1.),
            VK_BACK => {
                self.typed.pop();
                self.latin.pop();
                self.filter();
            }
            VK_SPACE => {
                self.typed.push(' ');
                self.latin.push(' ');
                self.filter();
            }
            VK_DELETE => self.shut(self.chosen),
            // A number goes straight to that window, as long as no name is being typed.
            _ if (0x31..=0x39).contains(&key) && self.typed.is_empty() => {
                if (key - 0x31) < self.zones.len() as u32 {
                    self.chosen = (key - 0x31) as usize;
                    OPEN.store(false, Ordering::Relaxed);
                    self.close(true);
                }
            }
            _ => {
                let plain = ((0x30..=0x39).contains(&key) || (0x41..=0x5A).contains(&key)).then(|| (key as u8 as char).to_ascii_lowercase());
                let own = if (0x30..=0x39).contains(&key) { plain } else { crate::system::letter(key).or(plain) };
                if let Some(own) = own {
                    self.typed.push(own);
                    self.latin.push(plain.unwrap_or(own));
                    self.filter();
                }
            }
        }
    }

    fn paint(&mut self) {
        let now = ticks();
        let since = now.saturating_sub(self.born);
        // How much of the whole is there: it grows out of the bar, and goes quicker than it came.
        // This one is used many times a minute, so it is quicker than the other surfaces: there in a twelfth of a second,
        // gone in less.
        let there = if self.gone > 0 { 1. - rules::ease(now.saturating_sub(self.gone) as f32 / 70.) } else { rules::ease(since as f32 / 80.) };
        if self.gone > 0 && there <= 0. {
            self.put_away();
            return;
        }
        self.canvas.grow_mid(there);
        if !self.canvas.begin(rgb(0, 0.)) {
            return;
        }
        self.canvas.touched(self.hot.and_then(|h| self.zones.get(h).copied()));
        if self.canvas.lost.replace(false) {
            self.icons.clear();
        }
        let mut client = RECT::default();
        unsafe { _ = GetClientRect(self.hwnd, &mut client) }
        let scale = self.canvas.scale();
        let look = self.look;
        let shot = self.shot;
        let whole = rect(0., 0., client.right as f32 / scale, client.bottom as f32 / scale);
        self.canvas.mirror(crate::words::arabic(), whole.r);
        self.canvas.veil(there);
        let round = |r: f32| if self.square { 0. } else { r };
        self.canvas.surface(whole, round(rules::PANEL), &look);
        let mut moving = self.gone > 0 || there < 1.;
        if self.shown.is_empty() {
            self.canvas.text_in("No matching windows", rect(0., 0., whole.r, whole.b - if self.typed.is_empty() { 0. } else { FOOT }), Font::Body, look.dim, Align::Center, false);
        }
        // The frame of the chosen card glides from the one before: quick at first, soft at the end.
        let passed = now.saturating_sub(self.glide_at).min(100) as f32;
        self.glide_at = now;
        if let Some(aim) = self.zones.get(self.chosen).map(|z| [z.l, z.t, z.r, z.b]) {
            let mut at = self.glide.unwrap_or(aim);
            let mut far = 0f32;
            for k in 0..4 {
                at[k] = rules::follow(at[k], aim[k], passed * 2.4);
                far = far.max((aim[k] - at[k]).abs());
            }
            if far < 0.4 {
                at = aim;
            } else {
                moving = true;
            }
            self.glide = Some(at);
            let (frame, much) = (rect(at[0], at[1], at[2], at[3]), rules::ease(since as f32 / 70.));
            // A clear ring in the accent, with a little air between it and the card.
            let ring = frame.inset(-RING, -RING);
            self.canvas.stroke(ring, alpha(look.accent_edge, much), round(rules::CARD + RING), 2.5);
        }
        let passed = now.saturating_sub(self.bright_at).min(100) as f32;
        self.bright_at = now;
        for (n, zone) in self.zones.clone().iter().enumerate() {
            let card = &self.all[self.shown[n]];
            let (path, title, program) = (card.path.clone(), card.title.clone(), card.program.clone());
            if !self.icons.contains_key(&path)
                && let Some(made) = self.pictures.get(&path).filter(|p| !p.pixels.is_empty()).and_then(|p| self.canvas.bitmap(&crate::tasks::adapted(p, self.look.dark)))
            {
                self.icons.insert(path.clone(), made);
            }
            // The cards come together and at once, and all but the chosen one stay dimmed.
            let come = rules::ease(since as f32 / 70.);
            let aim = if n == self.chosen { 1. } else { DIM };
            let mut bright = rules::follow(self.bright.get(n).copied().unwrap_or(aim), aim, passed * 2.4);
            if (bright - aim).abs() < 0.01 {
                bright = aim;
            } else {
                moving = true;
            }
            if come < 1. {
                moving = true;
            }
            if let Some(b) = self.bright.get_mut(n) {
                *b = bright;
            }
            let much = come * bright;
            // The live picture is drawn by Windows on top of this window, so it is told how much of it to show.
            let tell = (much * there.clamp(0., 1.) * 255.) as u8;
            if let (Some(&thumb), Some(told)) = (self.thumbs.get(n), self.told.get_mut(n))
                && thumb != 0
                && *told != tell
            {
                *told = tell;
                let about = DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_OPACITY, opacity: tell, ..Default::default() };
                unsafe { _ = DwmUpdateThumbnailProperties(thumb, &about) }
            }
            let ink = |part: f32| alpha(look.text, part * much);
            // The card itself: a quiet plate, on top its sign and name, under them the picture.
            self.canvas.fill(*zone, alpha(look.text, 0.07 * come), round(rules::CARD));
            let icon = self.icons.get(&path);
            let head = rect(zone.l + EDGE + 6., zone.t + 2., zone.r - EDGE - 2., zone.t + HEAD);
            let middle = (head.t + head.b) / 2.;
            if let Some(icon) = icon {
                self.canvas.image(icon, rect(head.l, middle - 10., head.l + 20., middle + 10.), much);
            }
            // At the end of the head: the cross, under the mouse only.
            let end = rect(head.r - 22., middle - 10., head.r, middle + 10.);
            if self.hot == Some(n) {
                self.canvas.fill(end, ink(0.14), round(rules::inner(rules::CARD, EDGE)));
                self.canvas.icon(glyph::CLOSE, end, 9., ink(0.9));
            }
            let _ = &program;
            self.canvas.text(&title, rect(head.l + 30., head.t, if self.hot == Some(n) { end.l - 6. } else { head.r - 4. }, head.b), Font::Body, ink(1.));
            // Where Windows has no picture of a window, its sign stands in.
            if self.thumbs.get(n).is_none_or(|&t| t == 0) {
                let room = rect(zone.l + EDGE, zone.t + HEAD, zone.r - EDGE, zone.t + HEAD + shot);
                let (cx, cy) = ((room.l + room.r) / 2., (room.t + room.b) / 2.);
                self.canvas.fill(room, ink(0.06), round(rules::inner(rules::CARD, EDGE)));
                if let Some(icon) = icon {
                    self.canvas.image(icon, rect(cx - 28., cy - 28., cx + 28., cy + 28.), much);
                }
            }
        }
        if !self.typed.is_empty() {
            self.foot(rect(PAD, whole.b - FOOT - PAD / 4., whole.r - PAD, whole.b - PAD / 4.), rules::ease(since as f32 / 70.));
        }
        self.canvas.end();
        if moving {
            crate::beat::on(self.hwnd, 9);
        } else {
            crate::beat::off(self.hwnd, 9);
        }
    }

    /// The line at the foot: what is typed to find a window.
    fn foot(&self, r: Rect, much: f32) {
        let (look, c) = (self.look, &self.canvas);
        c.icon(glyph::SEARCH, rect(r.l, r.t, r.l + 20., r.b), 12., alpha(look.text, rules::LABEL * much));
        c.text(&self.typed, rect(r.l + 26., r.t, r.r - 8., r.b), Font::Strong, alpha(look.text, much));
    }

    /// The card at this place of the window, and whether it is its cross that lies there.
    fn at(&self, p: Dot) -> Option<(usize, bool)> {
        let n = self.zones.iter().position(|z| z.has(p))?;
        let z = self.zones[n];
        Some((n, rect(z.r - 34., z.t, z.r, z.t + HEAD).has(p)))
    }
}

unsafe extern "system" fn handle(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_TIMER if w.0 == crate::look::WARM => {
                _ = InvalidateRect(Some(hwnd), None, false);
                _ = UpdateWindow(hwnd);
            }
            WM_PAINT => {
                if with(|s| s.paint()).is_none() {
                    crate::look::later(hwnd);
                }
                _ = ValidateRect(Some(hwnd), None);
            }
            WM_ALONE if w.0 == 2 => {
                crate::panel::fold();
                // One step back: a page of the notch first, then its board.
                if !crate::sheet::escape() {
                    crate::notch::escape();
                }
            }
            WM_ALONE if w.0 == 41 => crate::tile::desktop(),
            WM_ALONE if (110..114).contains(&w.0) => crate::tile::onward(w.0 - 110),
            WM_ALONE if (120..129).contains(&w.0) => crate::dock::nth(w.0 - 120, l.0 == 1),
            WM_ALONE if w.0 == 130 => crate::dock::start_menu(),
            WM_ALONE if w.0 == 131 => crate::taskbar::glimpse(),
            WM_ALONE if w.0 == 132 => crate::find::apps(),
            WM_ALONE if w.0 >= 40 => crate::corners::act(w.0 - 40),
            WM_ALONE if w.0 == 19 => crate::find::toggle(),
            WM_ALONE if w.0 >= 10 => crate::sheet::ask(w.0 - 10),
            WM_ALONE => {
                // A press before this one that still waits for its moment was alone too: it is not forgotten.
                if WAITS.swap(true, Ordering::Relaxed) {
                    crate::find::toggle();
                }
                note(format!("heard of at {}", ticks()));
                // Not by a timer: Windows hands those out only when nothing else is waiting, however long that takes.
                let own = hwnd.0 as isize;
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(30));
                    _ = PostMessageW(Some(HWND(own as *mut _)), WM_MOMENT, WPARAM(0), LPARAM(0));
                });
                // Should the search not come, nothing that was typed stays held.
                _ = SetTimer(Some(hwnd), 62, 950, None);
            }
            WM_MOMENT => {
                // Two presses close together: the moment of the first settles both.
                if !WAITS.swap(false, Ordering::Relaxed) {
                    return LRESULT(0);
                }
                // Alone means: no key was heard since the Windows key went down, and no window came to the front.
                if !WIN_USED.load(Ordering::Relaxed) && same_front() {
                    crate::find::toggle();
                } else {
                    note(format!("not alone after all: used {} front {:X} now {:X}", WIN_USED.load(Ordering::Relaxed), FRONT.load(Ordering::Relaxed), GetForegroundWindow().0 as isize));
                    hand_on();
                }
            }
            WM_TIMER if w.0 == 62 => {
                _ = KillTimer(Some(hwnd), 62);
                hand_on();
            }
            WM_TIMER if w.0 == 9 => {
                // Not held by a key: a press beside the cards sends them away.
                if STAYS.load(Ordering::Relaxed) && GetAsyncKeyState(VK_LBUTTON.0 as i32) < 0 {
                    let (mut p, mut r) = (POINT::default(), RECT::default());
                    _ = GetCursorPos(&mut p);
                    _ = GetWindowRect(hwnd, &mut r);
                    if !PtInRect(&r, p).as_bool() {
                        OPEN.store(false, Ordering::Relaxed);
                        with(|s| s.close(false));
                    }
                }
                if IsWindowVisible(hwnd).as_bool() {
                    _ = InvalidateRect(Some(hwnd), None, false);
                    _ = UpdateWindow(hwnd);
                } else {
                    crate::beat::off(hwnd, 9);
                }
            }
            WM_MOUSEMOVE => {
                with(|s| {
                    let scale = s.canvas.scale();
                    let p = dot(s.canvas.flip_x((l.0 & 0xFFFF) as i16 as f32 / scale), (l.0 >> 16 & 0xFFFF) as i16 as f32 / scale);
                    let hot = s.at(p).map(|(n, _)| n);
                    if hot != s.hot {
                        s.hot = hot;
                        leaves(hwnd);
                        _ = InvalidateRect(Some(hwnd), None, false);
                    }
                });
            }
            WM_MOUSELEAVE => {
                with(|s| {
                    if s.hot.take().is_some() {
                        _ = InvalidateRect(Some(hwnd), None, false);
                    }
                });
            }
            WM_STEP => {
                with(|s| {
                    if s.visible() {
                        s.step(if w.0 == 1 { -1 } else { 1 });
                    } else {
                        s.open();
                        if w.0 == 1 {
                            s.chosen = 1.min(s.shown.len().saturating_sub(1));
                            s.step(-2);
                        }
                    }
                });
            }
            WM_KEY => {
                with(|s| {
                    if w.0 as u16 == VK_RETURN.0 {
                        OPEN.store(false, Ordering::Relaxed);
                        s.close(true);
                    } else {
                        s.key(w.0 as u32);
                    }
                });
            }
            WM_DONE => {
                with(|s| {
                    if s.visible() {
                        s.close(w.0 == 1);
                    }
                });
            }
            WM_ICON => {
                let picture = take::<Picture>(l);
                with(|s| {
                    s.pictures.insert(picture.key.clone(), *picture);
                    _ = InvalidateRect(Some(hwnd), None, false);
                });
            }
            WM_LBUTTONDOWN | WM_LBUTTONUP => {
                with(|s| {
                    let scale = s.canvas.scale();
                    let p = dot(s.canvas.flip_x((l.0 & 0xFFFF) as i16 as f32 / scale), (l.0 >> 16 & 0xFFFF) as i16 as f32 / scale);
                    if message == WM_LBUTTONDOWN {
                        return s.down = s.at(p);
                    }
                    let down = s.down.take();
                    match s.at(p).filter(|on| down == Some(*on)) {
                        Some((n, true)) => s.shut(n),
                        Some((n, false)) if s.gone == 0 => {
                            s.chosen = n;
                            OPEN.store(false, Ordering::Relaxed);
                            s.close(true);
                        }
                        _ => {}
                    }
                });
            }
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            _ => return DefWindowProcW(hwnd, message, w, l),
        }
        LRESULT(0)
    }
}

/// Makes the hidden window for the cards and starts watching the keys. On the thread that handles the messages.
pub fn start(on: bool) {
    unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let class = WNDCLASSW { lpfnWndProc: Some(handle), hInstance: instance.into(), lpszClassName: CLASS, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() };
        RegisterClassW(&class);
        let style = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP;
        let Ok(hwnd) = CreateWindowExW(style, CLASS, &h(crate::NAME), WS_POPUP, 0, 0, 100, 100, None, None, Some(instance.into()), None) else { return };
        let theme = Settings::load().theme_of(crate::settings::PANELS);
        let Ok(canvas) = Canvas::new(hwnd, &theme) else { return };
        let switch = Switch { hwnd, area: RECT::default(), canvas, look: Look::read(&theme), square: false, all: Vec::new(), shown: Vec::new(), chosen: 0, glide: None, glide_at: 0, typed: String::new(), latin: String::new(), thumbs: Vec::new(), pictures: HashMap::new(), icons: HashMap::new(), zones: Vec::new(), shot: 200., top: false, born: 0, gone: 0, bright: Vec::new(), told: Vec::new(), bright_at: 0, hot: None, down: None };
        THE.with(|s| *s.borrow_mut() = Some(switch));
        WINDOW.store(hwnd.0 as isize, Ordering::Relaxed);
        set_on(on);
        // Never ask for the raw keys (RegisterRawInputDevices) in this program: Windows then keeps the keys from the
        // listening below while a window of this program is in front, and a second press of the Windows key, made in
        // the open search, went straight to Windows' own search.
        listen();
        crate::tasks::watch_front();
        crate::bring::first();
        crate::whole::start();
    }
}

static HOOK: AtomicIsize = AtomicIsize::new(0);

/// Windows drops a watcher of the keys without a word when it once answered too slowly. So it is set anew now and
/// then, and what was believed about held keys is forgotten. On the thread that handles the messages.
pub fn watch_again() {
    // Never while a key of ours is held: its letting go must still be seen.
    if WIN.load(Ordering::Relaxed) || ALT.load(Ordering::Relaxed) || OPEN.load(Ordering::Relaxed) {
        return;
    }
    first();
}

/// The listening to the keyboard lives on a thread of its own that does nothing else. Windows waits only a moment
/// for an answer about each key, and passes the key on by itself when the answer is late: on the thread that draws,
/// a second press of the Windows key while the search was still opening went to Windows' own Start that way.
static LISTENER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
const AGAIN: u32 = WM_APP + 70;
const MOUSE_ON: u32 = WM_APP + 71;
const MOUSE_OFF: u32 = WM_APP + 72;
/// A press of a mouse button anywhere, heard while asked for with `presses`.
pub static PRESSED: AtomicBool = AtomicBool::new(false);

unsafe extern "system" fn mouse(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code >= 0 && matches!(w.0 as u32, WM_LBUTTONDOWN | WM_RBUTTONDOWN) {
        PRESSED.store(true, Ordering::Relaxed);
    }
    unsafe { CallNextHookEx(None, code, w, l) }
}

fn listen() {
    std::thread::spawn(|| unsafe {
        use windows::Win32::System::Threading::*;
        _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
        let instance = GetModuleHandleW(None).unwrap_or_default();
        // The queue of messages exists from the first asking on, so that nothing sent early is lost.
        let mut m = MSG::default();
        _ = PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE);
        LISTENER.store(GetCurrentThreadId(), Ordering::Relaxed);
        HOOK.store(SetWindowsHookExW(WH_KEYBOARD_LL, Some(watch), Some(instance.into()), 0).map_or(0, |h| h.0 as isize), Ordering::Relaxed);
        let mut mouse_hook = 0isize;
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            match m.message {
                // Set anew, this program stands before all who listen to the keyboard already. The new listening
                // stands before the old one is taken away, and both are this program's, so no key is lost in between.
                AGAIN => {
                    let old = HOOK.load(Ordering::Relaxed);
                    if let Ok(new) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(watch), Some(instance.into()), 0) {
                        HOOK.store(new.0 as isize, Ordering::Relaxed);
                        if old != 0 {
                            _ = UnhookWindowsHookEx(HHOOK(old as *mut _));
                        }
                    }
                }
                MOUSE_ON if mouse_hook == 0 => {
                    PRESSED.store(false, Ordering::Relaxed);
                    mouse_hook = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), Some(instance.into()), 0).map_or(0, |h| h.0 as isize);
                }
                MOUSE_OFF if mouse_hook != 0 => {
                    _ = UnhookWindowsHookEx(HHOOK(mouse_hook as *mut _));
                    mouse_hook = 0;
                }
                _ => {}
            }
        }
    });
}

fn first() {
    unsafe { _ = PostThreadMessageW(LISTENER.load(Ordering::Relaxed), AGAIN, WPARAM(0), LPARAM(0)) }
}

/// Whether every press of a mouse button is to be heard (see `PRESSED`): only while something waits for a press
/// elsewhere, since it costs a little with every move of the mouse.
pub fn presses(on: bool) {
    unsafe { _ = PostThreadMessageW(LISTENER.load(Ordering::Relaxed), if on { MOUSE_ON } else { MOUSE_OFF }, WPARAM(0), LPARAM(0)) }
}

/// Presses keys together, as Dockt itself, so that its own hook lets them through.
pub fn keys(all: &[u16]) {
    let one = |key: u16, up| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(key), dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) } | if matches!(key, 0x25..=0x28 | 0x5B) { KEYEVENTF_EXTENDEDKEY } else { KEYBD_EVENT_FLAGS(0) }, dwExtraInfo: OURS, ..Default::default() } } };
    let every: Vec<INPUT> = all.iter().map(|k| one(*k, false)).chain(all.iter().rev().map(|k| one(*k, true))).collect();
    unsafe { SendInput(&every, size_of::<INPUT>() as i32) };
}
