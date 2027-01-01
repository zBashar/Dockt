//! The bar's own panels, in place of the ones of Windows. They come down from the bar and go back into it.
//!
//! One for the PC (a press on the signs beside the clock): how loud the sound is, Wi-Fi and Bluetooth on and off, the
//! Wi-Fi networks around, what plays, and the pages of the settings people go to most. One for the day (a press on
//! the clock): the month, the Hijri date, and the notifications that wait.
use crate::base::*;
use crate::look::*;
use crate::media::Key;
use crate::settings::Settings;
use std::cell::RefCell;
use windows::Devices::Radios::*;
use windows::Win32::Foundation::*;
use windows::Win32::Globalization::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::NetworkManagement::WiFi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

pub const CLASS: PCWSTR = w!("DocktSheet");
const WM_OPEN: u32 = WM_APP + 80;
const WM_FACTS: u32 = WM_APP + 81;
/// Writes what the panel shows into `sheet.txt`, for the tests.
pub const WM_STATE: u32 = WM_APP + 82;
const WM_APPS: u32 = WM_APP + 83;
const WM_ICON: u32 = WM_APP + 84;
/// What was chosen in the small menu of a tile.
const WM_MENU: u32 = WM_APP + 85;
/// How bright the screen is came back from the screen: the number, or 1000 for none.
const WM_BRIGHT: u32 = WM_APP + 86;
/// The power mode Windows is in has been read, beside the drawing: asking for it can take a quarter of a second.
const WM_POWER: u32 = WM_APP + 97;
/// The quick panel of the Mac look: the room around the pieces, between them, and how tall a pill and a level are.
const MAC_EDGE: f32 = 10.;
const MAC_GAP: f32 = 10.;
const MAC_TILE: f32 = 64.;
const MAC_ROW: f32 = 68.;
/// The devices paired over Bluetooth came back.
const WM_BLUES: u32 = WM_APP + 87;
/// The time of a new way of the screen on trial is over; with its number.
const WM_TRIAL: u32 = WM_APP + 88;
/// How many programs the two lists show, and how tall a line of them is.
const APPS: usize = 10;
const SCREEN_ROWS: usize = 8;
const SKY_ROWS: usize = 6;
const WEATHER_DAYS: usize = 5;
const APP: f32 = 40.;

const WIDE: f32 = 380.;
/// So many sizes of the screen stand in the menu, the biggest first.
const SIZES_SHOWN: usize = 14;
/// The times Windows offers too, in seconds; never stands last.
const RESTS: [u32; 14] = [60, 120, 180, 300, 600, 900, 1200, 1800, 2700, 3600, 7200, 10800, 18000, 0];
fn rest_words(seconds: u32) -> String {
    match seconds / 60 {
        0 if seconds == 0 => crate::words::said("Never").into_owned(),
        0 | 1 => crate::words::said("1 minute").into_owned(),
        m if m < 60 => crate::words::count("{} minutes", m as u64).to_string(),
        60..120 => crate::words::said("1 hour").into_owned(),
        m => crate::words::count("{} hours", m as u64 / 60).to_string(),
    }
}
const PAD: f32 = 16.;
/// The cards of the day: today, the month with its six weeks, and what waits.
const TODAY: f32 = 2. * crate::rules::CARD_PAD + 78.;
const WEEK: f32 = 32.;
const MONTH: f32 = 2. * crate::rules::CARD_PAD + 34. + 24. + 6. * WEEK;

#[derive(Clone, Default, Debug)]
struct Net {
    name: String,
    /// Parts of a hundred.
    strength: u32,
    locked: bool,
    /// Windows knows its password already, by this name.
    known: String,
    connected: bool,
    /// It is guarded the newest way (WPA3), which wants its own kind of saved entry.
    newest: bool,
    /// It asks for more than a password (a name, a certificate), as companies and schools do: Windows' own page does that.
    company: bool,
}

/// What takes a moment to find out, read away from the window.
#[derive(Clone, Default, Debug)]
struct Facts {
    /// None: this PC has no such radio.
    wifi: Option<bool>,
    bluetooth: Option<bool>,
    nets: Vec<Net>,
    /// False until the radios were asked once.
    #[allow(dead_code)]
    read: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Hit {
    Mute,
    /// On the page of the weather: a city to choose.
    Town(usize),
    /// Dark mode on or off.
    Darken,
    /// How warm the night light is: 1 to 3.
    Warmth(u32),
    /// The wide colours (HDR) on or off.
    Hdr,
    /// The level of one program that makes sound, and its mute.
    Mix(usize),
    MixOff(usize),
    Slider,
    /// Opens the list of sound devices; one that sound goes out of; one it comes in by.
    Out(usize),
    In(usize),
    /// On a small page: back, on to the settings of Windows, a power mode.
    Back,
    Go,
    Mode(usize),
    /// The slider of the brightness.
    Glow,
    /// On the page of the sound: the level of the microphone, switching it off, a sound to try.
    Mic,
    MicOff,
    Test,
    /// On the page of Bluetooth: take a device out of the paired ones, pair a new one.
    Forget(usize),
    Pair,
    /// A waiting notification: open its program, take it away.
    Note(usize),
    NoteGone(usize),
    /// Everything a row can stand at: the sizes (0) and the rates (1) of the screen, the time until it goes dark (2) and
    /// until the PC sleeps (3). Then for the screen: keep the new way, go back to the old one.
    Choices(u8),
    Keep,
    Undo,
    /// On the page of the network: leave or forget the network of a row, the field of the password, go onto it.
    Drop(usize),
    Secret,
    Join,
    /// Dockt's own night light.
    Warm,
    Wifi,
    Bluetooth,
    Net(usize),
    Page(usize),
    /// Window tiling on or off, and one of its layouts.
    Tiling,
    Layout(usize),
    /// The screen that the layout is chosen for; pressed again: all of them.
    Screen(usize),
    /// On the pages of quiet, awake and the timer: one of the lengths, how it rings, a minute more or less.
    For(usize),
    Ring(u32),
    Usual(bool),
    /// One part of the time, by its seconds: typed over, or changed with the wheel. A button of one's own taken off, a
    /// new one. Starts the timer, or stops it.
    Time(u64),
    Unquick(usize),
    Newquick,
    Begin,
    /// On the page of a day: the field for a new line, putting it there, and taking a line away.
    Write,
    Put,
    Off(usize),
    /// On the page of what there is to do: this line of it is done, or not after all.
    Task(usize),
    /// Windows' switch for the location, without which it lists no networks.
    Place,
    Media(usize),
    Month(i32),
    Clear,
    Allow,
    /// A program in one of the lists, the chip that ends it, Task Manager, and the icons Windows keeps by its clock.
    App(usize),
    End(usize),
    Manager,
}

#[allow(dead_code)]
const PAGES: [(&str, u16, &str); 6] = [
    ("Sound", 0xE767, "ms-settings:sound"),
    ("Display", 0xE7F4, "ms-settings:display"),
    ("Night light", 0xE708, "ms-settings:nightlight"),
    ("Bluetooth", 0xE702, "ms-settings:bluetooth"),
    ("Network", 0xE774, "ms-settings:network"),
    ("Power", 0xE7E8, "ms-settings:powersleep"),
];

/// A small page that lies within the open notch: over which part of it, out of which control it came (both on the
/// window), how far it has come, and how far what is on it is pushed up.
#[derive(Clone, Copy)]
struct Host {
    way: crate::pour::Way,
    from: Rect,
    at: RECT,
    push: f32,
}

impl Host {
    /// How tall the page is that lies in the notch, in units.
    fn tall(&self, scale: f32) -> f32 {
        (self.at.bottom - self.at.top) as f32 / scale
    }
}

/// The lengths offered for quiet and for staying awake, in minutes; 0 is until somebody ends it.
const LENGTHS: [u64; 4] = [30, 60, 180, 0];
const RINGS: [&str; 4] = ["Bell", "Soft", "Chime", "No sound"];

struct Sheet {
    /// The screen the layouts of the tiling are chosen for; none: all.
    screen: Option<usize>,
    host: Option<Host>,
    hwnd: HWND,
    canvas: Canvas,
    look: Look,
    square: bool,
    /// The Mac look: the quick panel is single pieces of glass, each control its own.
    mac: bool,
    /// The cover of the song as it was drawn last, with the size of its pixels to know it again.
    cover: Option<(usize, windows::Win32::Graphics::Direct2D::ID2D1Bitmap)>,
    /// 0: the PC. 1: the day. 2: what runs in the background. 3: what takes the processor and the memory.
    kind: usize,
    /// The programs that run, when they were read, and their signs.
    apps: Vec<crate::procs::App>,
    apps_at: u64,
    pictures: std::collections::HashMap<String, Picture>,
    icons: std::collections::HashMap<String, windows::Win32::Graphics::Direct2D::ID2D1Bitmap>,
    /// The program whose end was asked for once, by its path: a second press ends it.
    ending: String,
    facts: Facts,
    zones: Vec<(Rect, Hit)>,
    hot: Option<Hit>,
    /// The slider is held, and where its track is.
    held: bool,
    /// True while things are drawn that lie on a piece of glass already: they get no glass of their own.
    inside: std::cell::Cell<bool>,
    /// The small page open inside the quick panel: 0 none, 1 sound, 2 display, 3 Bluetooth, 4 network, 5 power.
    sub: usize,
    /// How long the last opening took from the asking to the first picture, in real milliseconds.
    took: u128,
    /// The same at its steps: read, placed, the glass taken, drawn.
    steps: [u128; 8],
    /// What the small pages show: how bright the screen is (None: it does not say), and the power mode.
    bright: Option<u32>,
    power: Option<usize>,
    /// The slider of the brightness is held, and where its track is.
    bright_held: bool,
    /// What the mouse went down on. Let go on something else, nothing was meant.
    down: Option<Hit>,
    bright_track: (f32, f32),
    mic: Option<(u32, bool)>,
    /// The devices paired over Bluetooth (None: still asked for), and the one whose removal waits for a second press.
    blues: Option<Vec<Blue>>,
    /// The network whose password is being typed, the password, its field, and a word on how a joining went.
    /// How the main screen is set, every way it can be, and the way before a change that is still on trial with its
    /// number: it goes back by itself unless it is kept.
    mode: Option<(u32, u32, u32)>,
    modes: Vec<(u32, u32, u32)>,
    trial: Option<((u32, u32, u32), usize)>,
    /// Seconds until the screen goes dark and until the PC sleeps; 0 never.
    idle: [Option<u32>; 2],
    asking: Option<String>,
    secret: String,
    /// The day whose page is open, counted from 1970, and what is being written for it.
    date: i64,
    entry: String,
    /// On the page of the timer: 0 nothing is typed, 1 the time, 2 one more button.
    timing: u8,
    field: crate::field::Field,
    joining: Option<&'static str>,
    sure: Option<usize>,
    mic_held: bool,
    /// The programs that make sound, the one whose level is held, and where each track lies.
    mixes: Vec<(u32, String, u32, bool)>,
    mix_held: Option<usize>,
    mix_tracks: Vec<(f32, f32)>,
    mic_track: (f32, f32),
    /// The sound devices, when their list is open: those sound goes out of, and those it comes in by.
    sounds: Option<(Vec<(String, String, bool)>, Vec<(String, String, bool)>)>,
    track: (f32, f32),
    /// Which month is shown, counted from this one.
    month: i32,
    born: u64,
    gone: u64,
    rest: (i32, i32),
    top: bool,
    /// How tall the surface is now, and how tall what is on it asks it to be: it follows step by step.
    tall: f32,
    aim: f32,
    stepped: u64,
    /// While the open panel goes from one pill to the next: where it is along the screen, how fast it goes there, and
    /// how fast its height changes.
    sliding: bool,
    at_x: f32,
    speed: (f32, f32),
    /// Since when what is on it arrives.
    fresh: u64,
    /// What was on it before the slide and fades.
    old: Option<Old>,
    /// How far above or below its place it still is, after it took the dashboard's.
    off: f32,
    /// Since when the dashboard has its place: only what was on it is still there, and fades.
    ghost: u64,
}

struct Old {
    kind: usize,
    sub: usize,
    month: i32,
    tall: f32,
    /// How much of it was there when it began to go, and when that was.
    much: f32,
    since: u64,
}

/// How long what was on the panel takes to fade when it slides on.
pub const FADES: f32 = 110.;
/// The dashboard under the pill of the song is a window of its own. When one of the two takes the other's place, the new
/// one begins where the other stands and glides on, and the other lets what was on it fade on the way: to the eye it is
/// one panel. This says to the other window that its place is taken.
pub const WM_HAND: u32 = WM_APP + 61;
/// How tall the surface is right now, for the dashboard that begins there.
pub static TALL: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static TAKES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

thread_local! {
    static THE: RefCell<Option<Sheet>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Sheet) -> R) -> Option<R> {
    THE.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(f)))
}

// ---------------------------------------------------------------- radios and networks

fn radios() -> (Option<bool>, Option<bool>) {
    let (mut wifi, mut bluetooth) = (None, None);
    if let Ok(all) = Radio::GetRadiosAsync().and_then(|a| a.join()) {
        for radio in all {
            let on = radio.State() == Ok(RadioState::On);
            match radio.Kind() {
                Ok(RadioKind::WiFi) => wifi = Some(wifi.unwrap_or(false) || on),
                Ok(RadioKind::Bluetooth) => bluetooth = Some(bluetooth.unwrap_or(false) || on),
                _ => {}
            }
        }
    }
    (wifi, bluetooth)
}

/// A device that is paired with this PC over Bluetooth.
#[derive(Clone, Debug)]
struct Blue {
    id: String,
    name: String,
    connected: bool,
}

/// The devices paired over Bluetooth, the connected ones first. Asked of Windows; takes a moment.
fn blue_devices() -> Vec<Blue> {
    if crate::base::demo() {
        let one = |name: &str, connected: bool| Blue { id: name.into(), name: name.into(), connected };
        return vec![one("Headphones", true), one("Keyboard", true), one("Mouse", false), one("Phone", false)];
    }
    use windows::Devices::Bluetooth::*;
    use windows::Devices::Enumeration::DeviceInformation;
    let _com = Com::start();
    let mut found: Vec<Blue> = Vec::new();
    let mut add = |selector: windows::core::Result<windows::core::HSTRING>, low: bool| {
        let Ok(all) = selector.and_then(|s| DeviceInformation::FindAllAsyncAqsFilter(&s)).and_then(|a| a.join()) else { return };
        for d in all {
            let (Ok(id), Ok(name)) = (d.Id(), d.Name()) else { continue };
            let name = name.to_string_lossy();
            if name.is_empty() || found.iter().any(|f| f.name == name) {
                continue;
            }
            let connected = if low {
                BluetoothLEDevice::FromIdAsync(&id).and_then(|a| a.join()).and_then(|b| b.ConnectionStatus()).is_ok_and(|s| s == BluetoothConnectionStatus::Connected)
            } else {
                BluetoothDevice::FromIdAsync(&id).and_then(|a| a.join()).and_then(|b| b.ConnectionStatus()).is_ok_and(|s| s == BluetoothConnectionStatus::Connected)
            };
            found.push(Blue { id: id.to_string_lossy(), name, connected });
        }
    };
    add(BluetoothDevice::GetDeviceSelectorFromPairingState(true), false);
    add(BluetoothLEDevice::GetDeviceSelectorFromPairingState(true), true);
    found.sort_by_key(|f| !f.connected);
    found
}

/// Takes a device out of the paired ones: it has to be paired anew to be used again.
fn blue_forget(id: String) {
    use windows::Devices::Enumeration::DeviceInformation;
    let _com = Com::start();
    _ = DeviceInformation::CreateFromIdAsync(&windows::core::HSTRING::from(id)).and_then(|a| a.join()).and_then(|d| d.Pairing()).and_then(|p| p.UnpairAsync()).and_then(|a| a.join());
}

fn radio_turn(kind: RadioKind, on: bool) {
    std::thread::spawn(move || {
        let _com = Com::start();
        _ = Radio::RequestAccessAsync().and_then(|a| a.join());
        if let Ok(all) = Radio::GetRadiosAsync().and_then(|a| a.join()) {
            for radio in all {
                if radio.Kind() == Ok(kind) {
                    _ = radio.SetStateAsync(if on { RadioState::On } else { RadioState::Off }).and_then(|a| a.join());
                }
            }
        }
    });
}

/// The Wi-Fi networks in reach, the one in use first, then those Windows knows, then the strongest. With `join`, asks Windows to go onto the
/// network it knows by that name instead.
///
/// Windows 11 tells nobody about networks while location is off for programs: `UNSEEN` says so then.
fn networks(join: Option<&str>) -> Vec<Net> {
    let mut found: Vec<Net> = Vec::new();
    unsafe {
        let (mut version, mut wlan) = (0u32, HANDLE::default());
        if WlanOpenHandle(2, None, &mut version, &mut wlan) != 0 {
            return found;
        }
        let mut cards: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
        if WlanEnumInterfaces(wlan, None, &mut cards) == 0 && !cards.is_null() {
            if (*cards).dwNumberOfItems > 0 {
                let card = (*cards).InterfaceInfo[0].InterfaceGuid;
                if let Some(name) = join {
                    let name = h(name);
                    let how = WLAN_CONNECTION_PARAMETERS { wlanConnectionMode: wlan_connection_mode_profile, strProfile: PCWSTR(name.as_ptr()), pDot11Ssid: std::ptr::null_mut(), pDesiredBssidList: std::ptr::null_mut(), dot11BssType: dot11_BSS_type_any, dwFlags: 0 };
                    WlanConnect(wlan, &card, &how, None);
                } else {
                    let mut list: *mut WLAN_AVAILABLE_NETWORK_LIST = std::ptr::null_mut();
                    let answer = WlanGetAvailableNetworkList(wlan, &card, 0, None, &mut list);
                    UNSEEN.store(answer == ERROR_ACCESS_DENIED.0, std::sync::atomic::Ordering::Relaxed);
                    if answer == 0 && !list.is_null() {
                        for n in std::slice::from_raw_parts((*list).Network.as_ptr(), (*list).dwNumberOfItems as usize) {
                            let name = String::from_utf8_lossy(&n.dot11Ssid.ucSSID[..(n.dot11Ssid.uSSIDLength as usize).min(32)]).into_owned();
                            if name.is_empty() {
                                continue;
                            }
                            let net = Net { name, strength: n.wlanSignalQuality, locked: n.bSecurityEnabled.as_bool(), known: text(&n.strProfileName), connected: n.dwFlags & 1 != 0, newest: n.dot11DefaultAuthAlgorithm.0 == 9, company: matches!(n.dot11DefaultAuthAlgorithm.0, 3 | 6 | 8 | 10 | 11) };
                            // Windows lists a network once with its saved name and once without.
                            match found.iter_mut().find(|f| f.name == net.name) {
                                Some(old) => {
                                    if old.known.is_empty() {
                                        old.known = net.known;
                                    }
                                    old.connected |= net.connected;
                                }
                                None => found.push(net),
                            }
                        }
                        WlanFreeMemory(list as *const _);
                    }
                }
            }
            WlanFreeMemory(cards as *const _);
        }
        WlanCloseHandle(wlan, None);
    }
    // Where many are in reach, one's own may be a weak one: those that are known come before all others.
    found.sort_by_key(|n| (!n.connected, n.known.is_empty(), std::cmp::Reverse(n.strength)));
    found.truncate(10);
    found
}

static UNSEEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// What can be done with the Wi-Fi from the page of the network.
enum Wifi {
    /// Leave the network in use.
    Leave,
    /// Forget a saved network, by its saved name.
    Forget(String),
    /// Go onto a network that is new to Windows; the password is None for an open one.
    Join(String, Option<String>, bool),
}

/// Does it, and says whether Windows took it. Joining takes a few seconds after that: the list is read anew then.
fn wifi(what: Wifi) -> bool {
    let mut done = false;
    unsafe {
        let (mut version, mut wlan) = (0u32, HANDLE::default());
        if WlanOpenHandle(2, None, &mut version, &mut wlan) != 0 {
            return false;
        }
        let mut cards: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
        if WlanEnumInterfaces(wlan, None, &mut cards) == 0 && !cards.is_null() {
            if (*cards).dwNumberOfItems > 0 {
                let card = (*cards).InterfaceInfo[0].InterfaceGuid;
                done = match what {
                    Wifi::Leave => WlanDisconnect(wlan, &card, None) == 0,
                    Wifi::Forget(name) => WlanDeleteProfile(wlan, &card, &h(&name), None) == 0,
                    Wifi::Join(name, password, newest) => {
                        let safe = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;");
                        let guard = match &password {
                            Some(p) => format!("<security><authEncryption><authentication>{}</authentication><encryption>AES</encryption><useOneX>false</useOneX></authEncryption><sharedKey><keyType>{}</keyType><protected>false</protected><keyMaterial>{}</keyMaterial></sharedKey></security>", if newest { "WPA3SAE" } else { "WPA2PSK" }, if p.len() == 64 && p.bytes().all(|b| b.is_ascii_hexdigit()) { "networkKey" } else { "passPhrase" }, safe(p)),
                            None => "<security><authEncryption><authentication>open</authentication><encryption>none</encryption><useOneX>false</useOneX></authEncryption></security>".to_string(),
                        };
                        let entry = h(&format!("<?xml version=\"1.0\"?><WLANProfile xmlns=\"http://www.microsoft.com/networking/WLAN/profile/v1\"><name>{0}</name><SSIDConfig><SSID><name>{0}</name></SSID></SSIDConfig><connectionType>ESS</connectionType><connectionMode>auto</connectionMode><MSM>{1}</MSM></WLANProfile>", safe(&name), guard));
                        let mut why = 0u32;
                        if WlanSetProfile(wlan, &card, 0, &entry, None, true, None, &mut why) == 0 {
                            let name = h(&name);
                            let how = WLAN_CONNECTION_PARAMETERS { wlanConnectionMode: wlan_connection_mode_profile, strProfile: PCWSTR(name.as_ptr()), pDot11Ssid: std::ptr::null_mut(), pDesiredBssidList: std::ptr::null_mut(), dot11BssType: dot11_BSS_type_any, dwFlags: 0 };
                            WlanConnect(wlan, &card, &how, None) == 0
                        } else {
                            false
                        }
                    }
                };
            }
            WlanFreeMemory(cards as *const _);
        }
        WlanCloseHandle(wlan, None);
    }
    done
}

/// Does something with the Wi-Fi away from the window, then reads the networks anew: at once, and again when a
/// joining had its time. `which` tells the window what was tried: 1 a joining.
/// Whether Wi-Fi and Bluetooth are on, and the network in use. Asked of Windows; takes a moment.
pub fn air() -> (Option<bool>, Option<bool>, String) {
    if crate::base::demo() {
        return (Some(true), Some(true), "Home 5G".into());
    }
    let _com = Com::start();
    let (wifi, bluetooth) = radios();
    let name = if wifi == Some(true) { networks(None).into_iter().find(|n| n.connected).map(|n| n.name) } else { None };
    (wifi, bluetooth, name.unwrap_or_default())
}

pub fn air_turn(wifi: bool, on: bool) {
    radio_turn(if wifi { RadioKind::WiFi } else { RadioKind::Bluetooth }, on);
}

fn wifi_then(window: Win, what: Wifi) {
    std::thread::spawn(move || {
        if let Wifi::Join(name, ..) = &what {
            let name = name.clone();
            let took = wifi(what);
            return comes(window, name.clone(), took, Some(name));
        }
        wifi(what);
        for wait in [600, 2500] {
            std::thread::sleep(std::time::Duration::from_millis(wait));
            let _com = Com::start();
            let (wifi, bluetooth) = radios();
            window.send(WM_FACTS, 0, Facts { wifi, bluetooth, nets: networks(None), read: true });
        }
    });
}

/// Waits until this network is there, and says when it did not come (1). An entry that was made for it just now and does
/// not work goes again: Windows would try the wrong password for ever.
fn comes(window: Win, name: String, took: bool, made: Option<String>) {
    let _com = Com::start();
    for n in 0..if took { 6 } else { 0 } {
        std::thread::sleep(std::time::Duration::from_millis(if n == 0 { 2000 } else { 2500 }));
        let (radio, bluetooth) = radios();
        let nets = networks(None);
        let there = nets.iter().any(|n| n.connected && n.name == name);
        window.send(WM_FACTS, 0, Facts { wifi: radio, bluetooth, nets, read: true });
        if there {
            return;
        }
    }
    if let Some(entry) = made {
        wifi(Wifi::Forget(entry));
    }
    let (radio, bluetooth) = radios();
    window.send(WM_FACTS, 1, Facts { wifi: radio, bluetooth, nets: networks(None), read: true });
}

fn gather(window: Win) {
    std::thread::spawn(move || {
        let _com = Com::start();
        if crate::base::demo() {
            let net = |name: &str, strength: u32, connected: bool, locked: bool| Net { name: name.into(), strength, locked, known: if connected { name.into() } else { String::new() }, connected, newest: false, company: false };
            let nets = vec![net("Home 5G", 92, true, true), net("Home", 80, false, true), net("Studio", 61, false, true), net("Cafe guest", 38, false, false)];
            return window.send(WM_FACTS, 0, Facts { wifi: Some(true), bluetooth: Some(true), nets, read: true });
        }
        let (wifi, bluetooth) = radios();
        window.send(WM_FACTS, 0, Facts { wifi, bluetooth, nets: networks(None), read: true });
    });
}

// ---------------------------------------------------------------- the days

/// Which day of the week a date is (0: Sunday), and how many days its month has.
fn month_of(year: i32, month: i32) -> (i32, i32) {
    let days = match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    // Sakamoto's way of finding the day of the week.
    let t = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let y = if month < 3 { year - 1 } else { year };
    ((y + y / 4 - y / 100 + y / 400 + t[month as usize - 1] + 1).rem_euclid(7), days)
}

/// A day as the file of the days names it.
pub fn day_name(day: i64) -> String {
    let (y, m, d) = crate::panel::day_of(day);
    format!("{y}-{m:02}-{d:02}")
}

fn written(year: i32, month: i32, day: i32, locale: PCWSTR, shape: PCWSTR) -> String {
    let when = SYSTEMTIME { wYear: year as u16, wMonth: month as u16, wDay: day as u16, ..Default::default() };
    let mut out = [0u16; 96];
    unsafe { GetDateFormatEx(locale, ENUM_DATE_FORMATS_FLAGS(0), Some(&when), shape, Some(&mut out), None) };
    crate::words::dated(text(&out))
}

impl Sheet {
    fn redraw(&self) {
        unsafe { _ = InvalidateRect(Some(self.hwnd), None, false) }
    }

    fn visible(&self) -> bool {
        self.gone == 0 && self.ghost == 0 && unsafe { IsWindowVisible(self.hwnd).as_bool() }
    }

    fn risen(&self) -> f32 {
        if self.gone > 0 { crate::rules::left(ticks() - self.gone) } else { crate::rules::ease((ticks() - self.born) as f32 / (crate::rules::GROW * 1.25)) }
    }

    /// One step of coming out of the bar or going back into it. False: nothing moves any more.
    fn rise(&mut self) -> bool {
        if let Some(h) = &mut self.host {
            let aim = if self.gone > 0 { 0. } else { 1. };
            if crate::rules::still() {
                h.way.at = aim;
            }
            let moves = h.way.step(ticks(), aim, if self.gone > 0 { (0.34, 1.) } else { (0.42, 0.9) });
            if self.gone > 0 && !moves {
                self.leave_notch();
                // A board that is used with the keys goes on with them.
                if !crate::notch::listen() {
                    crate::away::hand(self.hwnd);
                }
                unsafe { _ = ShowWindow(self.hwnd, SW_HIDE) }
                return false;
            }
            let moving = self.canvas.moving.replace(false);
            self.redraw();
            return moving || moves || (ticks().saturating_sub(self.fresh) as f32) < 500.;
        }
        if self.ghost > 0 {
            let mut at = RECT::default();
            let done = (ticks() - self.ghost) as f32 >= FADES;
            unsafe {
                if let Some(other) = crate::panel::shown() {
                    _ = GetWindowRect(other, &mut at);
                    _ = SetWindowPos(self.hwnd, None, at.left, self.rest.1, 0, 0, SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER);
                }
                if done {
                    self.ghost = 0;
                    _ = ShowWindow(self.hwnd, SW_HIDE);
                    return false;
                }
            }
            self.redraw();
            return true;
        }
        let risen = self.risen();
        if self.gone > 0 && risen <= 0. {
            self.gone = 0;
            crate::away::hand(self.hwnd);
            unsafe { _ = ShowWindow(self.hwnd, SW_HIDE) }
            return false;
        }
        if self.sliding {
            let now = ticks();
            let passed = ((now - self.stepped) as f32).min(40.);
            self.stepped = now;
            (self.at_x, self.speed.0) = crate::rules::glide(self.at_x, self.speed.0, self.rest.0 as f32, passed);
            self.off = crate::rules::follow(self.off, 0., passed);
            (self.tall, self.speed.1) = crate::rules::glide(self.tall, self.speed.1, self.aim, passed);
            if (self.at_x - self.rest.0 as f32).abs() < 0.5 && (self.tall - self.aim).abs() < 0.5 && self.speed.0.abs() < 0.02 && self.speed.1.abs() < 0.02 {
                (self.sliding, self.tall, self.off) = (false, self.aim, 0.);
                self.place();
            }
        } else if self.tall != self.aim {
            let now = ticks();
            self.tall = crate::rules::follow(self.tall, self.aim, (now - self.stepped) as f32);
            self.stepped = now;
            if (self.tall - self.aim).abs() < 0.5 {
                // Arrived: the window gives back the room it no longer needs.
                self.tall = self.aim;
                self.place();
            }
        }
        let far = if self.canvas.carried_here() { 0 } else { ((1. - risen) * 22. * self.canvas.scale()) as i32 };
        let rests = !self.sliding && self.old.is_none() && self.tall == self.aim && self.canvas.flows(self.born, self.gone);
        unsafe { _ = SetWindowPos(self.hwnd, None, self.at_x.round() as i32, self.rest.1 + self.off.round() as i32 + if self.top { -far } else { far }, 0, 0, SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER) };
        let moving = self.canvas.moving.replace(false);
        if !rests || moving || (ticks().saturating_sub(self.fresh) as f32) < crate::rules::GROW / 2. + 7. * crate::rules::AFTER + crate::rules::CONTENT {
            self.redraw();
        }
        // The beat goes on until the last part has arrived.
        moving || self.gone > 0 || risen < 1. || self.sliding || self.old.is_some() || self.tall != self.aim || (ticks().saturating_sub(self.fresh) as f32) < crate::rules::GROW / 2. + 7. * crate::rules::AFTER + crate::rules::CONTENT
    }

    /// The password of the network that was pressed is asked for now, also anew after a wrong one.
    fn asks(&self) -> bool {
        self.asking.as_ref().is_some_and(|a| self.facts.nets.iter().any(|n| n.name == *a && n.locked && !n.company)) && self.joining != Some("Connecting...")
    }

    /// How tall the notifications are under their heading, and how many of them are shown.
    fn waiting(&self) -> (f32, usize) {
        let count = crate::notes::recent().len().min(4);
        if !crate::notes::allowed() {
            (40., 0)
        } else if count == 0 {
            (24., 0)
        } else {
            (count as f32 * 44. - 4., count)
        }
    }

    /// How tall the panel has to be for what is on it, and nothing more.
    fn needed(&self) -> f32 {
        let gap = crate::rules::GAP;
        if self.kind == 4 {
            let rows = crate::usage::today().len().clamp(1, SCREEN_ROWS);
            return 2. * PAD + 66. + gap + 118. + gap + 2. * crate::rules::CARD_PAD - 8. + rows as f32 * APP;
        }
        if self.kind == 5 {
            return 2. * PAD + 132. + gap + 92. + gap + 2. * crate::rules::CARD_PAD - 8. + 30. + SKY_ROWS as f32 * 32.;
        }
        if self.kind == 6 {
            return 2. * PAD + 104. + 92. + 96. + WEATHER_DAYS as f32 * 28. + 12. + 3. * gap;
        }
        if self.kind >= 2 {
            let rows = self.listed().len();
            return 2. * PAD + if self.kind == 3 { 74. } else { 30. } + 2. * crate::rules::CARD_PAD - 8. + rows.max(1) as f32 * APP + if self.kind == 3 { gap + 36. } else { 0. };
        }
        if self.kind == 0 && self.sub > 0 {
            let body = match self.sub {
                1 => 44. + if self.mixes.is_empty() { 0. } else { 26. + self.mixes.len() as f32 * 36. } + self.sounds.as_ref().map_or(40., |s| 2. * 22. + (s.0.len().max(1) + s.1.len().max(1)) as f32 * 32.) + if self.mic.is_some() { 40. } else { 0. },
                2 => 76. + 40. + if crate::system::hdr(None).is_some() { 40. } else { 0. } + if crate::system::warm_known() == Some(true) { 78. } else { 40. } + if self.mode.is_some() { 76. } else { 0. } + if self.trial.is_some() { 40. } else { 0. },
                3 => 40. + if self.facts.bluetooth == Some(true) { self.blues.as_ref().map_or(1, |b| b.len().max(1)) as f32 * 36. + 40. } else { 0. },
                4 => (if self.facts.nets.is_empty() { 38. } else { self.facts.nets.len() as f32 * 34. }) + if self.asks() { 38. } else { 0. },
                6 => (crate::layout::LAYOUTS.len() + crate::tile::own_layouts().len()).div_ceil(4) as f32 * (76. + gap) + if crate::tile::screens().len() > 1 { 84. } else { 0. },
                7 | 8 => (LENGTHS.len() + 1) as f32 * 40. - 4.,
                10 => 30. + crate::lists::on_day(&day_name(self.date)).len() as f32 * 38. + 46.,
                11 => crate::notes::grouped().len().max(1) as f32 * 50.,
                // Nothing at its foot leads on to Windows.
                12 => {
                    let all = crate::lists::things();
                    42. + all.len().max(1) as f32 * 38. + if all.iter().any(|t| t.done) { 38. } else { 0. } - 36.
                }
                9 => 54. + 48. + 22. + (crate::timer::quick().len() + 1).min(crate::timer::QUICKS).div_ceil(4) as f32 * 42. + 26. + 38.,
                _ => 3. * 36. + self.idle.iter().flatten().count() as f32 * 38. + 6. + if crate::bar::glance().is_some_and(|g| g.now.battery.is_some()) { 30. } else { 0. },
            };
            let calm = if matches!(self.sub, 7 | 11) && crate::notes::calmed() { 42. } else { 0. };
            return 2. * PAD + 40. + calm + body + 10. + 36.;
        }
        if self.kind == 0 && self.mac && self.sub == 0 {
            return self.mac_tall();
        }
        if self.kind == 0 {
            let song = crate::bar::glance().is_some_and(|g| g.song.is_some());
            let rows = self.tiles().len().div_ceil(2) as f32;
            2. * PAD + rows * 64. + (rows - 1.) * gap + 14. + 36. + if self.bright.is_some() { 36. + 22. } else { 0. } + if song { 22. + 58. } else { 0. }
        } else {
            2. * PAD + if self.host.is_some() { 0. } else { TODAY + gap } + self.month_tall() + gap + 2. * crate::rules::CARD_PAD + 30. + self.waiting().0
        }
    }

    /// How tall a week of the calendar is. Within the notch six of them fit into what is seen of the page at once: the whole
    /// month is there without scrolling, today above all.
    fn week_tall(&self) -> f32 {
        // 44: the way back over it. 6: a little of what follows shows that there is more.
        self.host.map_or(WEEK, |h| ((h.tall(self.canvas.scale()) - 44. - PAD - (MONTH - 6. * WEEK) - 6.) / 6.).clamp(22., WEEK))
    }

    fn month_tall(&self) -> f32 {
        MONTH - 6. * (WEEK - self.week_tall())
    }

    /// After something on the panel changed: the surface goes to its new height, the edge at the bar stays.
    fn fit(&mut self) {
        let need = self.needed();
        if need != self.aim && self.gone == 0 {
            self.aim = need;
            self.stepped = ticks();
            self.place();
            crate::beat::on(self.hwnd, 1);
        }
    }

    fn show(&mut self, kind: usize) {
        // The dashboard is open: this begins in its place.
        let from = crate::panel::shown().filter(|_| TAKES.swap(false, std::sync::atomic::Ordering::Relaxed) && !crate::rules::still()).map(|other| {
            let mut at = RECT::default();
            unsafe { _ = GetWindowRect(other, &mut at) };
            (at, f32::from_bits(crate::panel::TALL.load(std::sync::atomic::Ordering::Relaxed)))
        });
        self.ghost = 0;
        let asked = std::time::Instant::now();
        let settings = Settings::load();
        let theme = settings.theme_of(crate::settings::NOTCH);
        self.steps[4] = asked.elapsed().as_millis();
        self.look = Look::read(&theme);
        // Signs drawn for the other ground (light on dark, dark on light) are made anew.
        self.icons.clear();
        self.steps[5] = asked.elapsed().as_millis();
        self.square = theme.square();
        self.mac = settings.mac();
        _ = self.canvas.set_fonts(&theme);
        self.steps[6] = asked.elapsed().as_millis();
        (self.kind, self.month, self.hot, self.held) = (kind, 0, None, false);
        self.sounds = None;
        self.sub = 0;
        (self.asking, self.joining) = (None, None);
        if kind == 0 {
            // What the tiles and the sliders show: the power mode at once, the brightness when the screen answers.
            // The tile shows the mode it last knew until Windows has answered.
            let window = self.hwnd.0 as isize;
            std::thread::spawn(move || {
                power_back(window);
                bright_back(window, None)
            });
        }
        self.steps[7] = asked.elapsed().as_millis();
        (self.born, self.gone, self.top) = (ticks(), 0, settings.top);
        self.aim = self.needed();
        self.tall = self.aim;
        (self.sliding, self.old, self.speed, self.off) = (false, None, (0., 0.), 0.);
        if let Some((at, tall)) = from {
            (self.sliding, self.at_x, self.tall) = (true, at.left as f32, tall);
        }
        self.steps[0] = asked.elapsed().as_millis();
        self.place();
        self.steps[1] = asked.elapsed().as_millis();
        // Liquid glass shows what is really behind the panel: taken now, while the panel is not yet there.
        // Also when another panel stood here a moment ago: it goes first, so that it is not in the picture itself.
        if self.look.sees() {
            unsafe {
                if self.visible() {
                    _ = ShowWindow(self.hwnd, SW_HIDE);
                    _ = windows::Win32::Graphics::Dwm::DwmFlush();
                }
            }
            if from.is_none() || !self.canvas.snap_again() {
                self.canvas.snap_of(self.about());
            }
        } else {
            self.canvas.unsnap();
        }
        self.steps[2] = asked.elapsed().as_millis();
        gather(Win::of(self.hwnd));
        if kind == 2 || kind == 3 {
            self.ending.clear();
            self.read_apps();
        }
        unsafe {
            // The growing starts now, not before the picture of the screen was taken: no part of it is skipped.
            (self.born, self.fresh) = (ticks(), ticks());
            if let Some((at, _)) = from {
                let mut own = RECT::default();
                _ = GetWindowRect(self.hwnd, &mut own);
                self.off = if self.top { at.top - own.top } else { at.bottom - own.bottom } as f32;
                (self.born, self.fresh, self.stepped) = (0, ticks() + (FADES * 0.5) as u64, ticks());
            }
            self.rise();
            _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            crate::beat::on(self.hwnd, 1);
            SetTimer(Some(self.hwnd), 2, 1000, None);
            self.paint();
            self.steps[3] = asked.elapsed().as_millis();
            self.listen();
            if from.is_some() {
                crate::panel::hand();
                self.stepped = ticks();
                self.took = asked.elapsed().as_millis();
                return;
            }
            // Taking the keyboard can wait on another program. The growing starts after it, so that it is seen whole.
            (self.born, self.fresh) = (ticks(), ticks());
        }
        self.took = asked.elapsed().as_millis();
    }

    /// The part of the screen the panel can be in: all along the bar.
    fn about(&self) -> RECT {
        let mut area = RECT::default();
        unsafe { _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut area as *mut _ as *mut _), Default::default()) };
        let most = ((760. * self.canvas.scale()) as i32).min(area.bottom - area.top);
        if self.top { RECT { bottom: area.top + most, ..area } } else { RECT { top: area.bottom - most, ..area } }
    }

    /// One of the small pages opens within the notch: `at` is the part of the screen it may have, `from` the control.
    fn inside(&mut self, page: usize, from: RECT, at: RECT) {
        let settings = Settings::load();
        let theme = settings.theme_of(crate::settings::NOTCH);
        (self.look, self.square, self.mac) = (Look::read(&theme), theme.square(), false);
        _ = self.canvas.set_fonts(&theme);
        self.icons.clear();
        self.canvas.unsnap();
        (self.asking, self.joining) = (None, None);
        (self.kind, self.month, self.hot, self.held, self.sounds, self.old, self.ghost, self.sliding, self.gone) = (0, 0, None, false, None, None, 0, false, 0);
        self.from_notch(page, from, at);
        if page >= LARGE {
            (self.kind, self.sub) = (page - LARGE, 0);
            if self.kind == 3 {
                self.ending.clear();
                self.read_apps();
            }
        } else {
            self.press(Hit::Page(page));
        }
        gather(Win::of(self.hwnd));
        let window = self.hwnd.0 as isize;
        std::thread::spawn(move || {
            power_back(window);
            bright_back(window, None)
        });
        self.fresh = ticks() + 60;
        unsafe {
            _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), at.left, at.top, at.right - at.left, at.bottom - at.top, SWP_NOACTIVATE);
            self.canvas.resize();
            self.rise();
            self.paint();
            _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            crate::beat::on(self.hwnd, 1);
            SetTimer(Some(self.hwnd), 2, 1000, None);
            self.listen();
        }
    }

    /// The keyboard is this window's, also when Windows would rather leave it with another program.
    fn listen(&self) {
        crate::away::take(self.hwnd);
    }

    /// It lies within the notch no more, however that came: the board has all its parts back.
    fn leave_notch(&mut self) {
        (self.gone, self.host) = (0, None);
        WITHIN.store(false, std::sync::atomic::Ordering::Relaxed);
        crate::notch::paged(0.);
    }

    fn from_notch(&mut self, _page: usize, from: RECT, at: RECT) {
        let s = self.canvas.scale();
        let own = |v: i32, by: i32| (v - by) as f32 / s;
        let from = rect(own(from.left, at.left), own(from.top, at.top), own(from.right, at.left), own(from.bottom, at.top));
        self.host = Some(Host { way: Default::default(), from, at, push: 0. });
        WITHIN.store(true, std::sync::atomic::Ordering::Relaxed);
    }

    /// The panel is open and another pill is pressed: it stays, goes to that pill, takes the size the new things need on
    /// the way, and what was on it gives way to them. Also when it was already on its way somewhere, or going away.
    fn go_on(&mut self, kind: usize) {
        let now = ticks();
        if self.gone > 0 {
            // It was going: it turns round from where it is.
            let there = 1. - (1. - crate::rules::left(now - self.gone).clamp(0., 1.)).cbrt();
            (self.born, self.gone) = (now.saturating_sub((there * crate::rules::GROW * 1.25) as u64), 0);
            unsafe { _ = SetTimer(Some(self.hwnd), 2, 1000, None) };
        }
        let much = crate::rules::content(now.saturating_sub(self.fresh), 0);
        self.old = (much > 0.02).then(|| Old { kind: self.kind, sub: self.sub, month: self.month, tall: self.tall, much, since: now });
        (self.kind, self.month, self.hot, self.held, self.sub, self.sounds) = (kind, 0, None, false, 0, None);
        // The new things come while the old ones are still going.
        self.fresh = now + (FADES * 0.5) as u64;
        if kind == 0 {
            let window = self.hwnd.0 as isize;
            std::thread::spawn(move || {
                power_back(window);
                bright_back(window, None)
            });
        }
        self.aim = self.needed();
        self.stepped = now;
        self.sliding = !crate::rules::still();
        if !self.sliding {
            self.tall = self.aim;
        }
        self.place();
        gather(Win::of(self.hwnd));
        if kind == 2 || kind == 3 {
            self.ending.clear();
            self.read_apps();
        }
        crate::beat::on(self.hwnd, 1);
        self.redraw();
    }

    /// Under the end of the bar where the clock is, or above it when the bar is at the bottom.
    fn place(&mut self) {
        if self.host.is_some() {
            return;
        }
        self.canvas.settle(8, 8);
        unsafe {
            let scale = self.canvas.scale();
            let mut area = RECT::default();
            _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut area as *mut _ as *mut _), Default::default());
            // As far from the bar and from the side of the screen as the islands are from each other.
            let gap = (crate::rules::GAP * scale) as i32;
            // While the surface grows or shrinks, the window has the room of the taller of the two.
            let (w, h) = ((WIDE * scale) as i32, ((self.tall.max(self.aim) * scale).ceil() as i32).min(area.bottom - area.top - 2 * gap));
            let x = if crate::words::arabic() { area.left + gap } else { area.right - gap - w };
            // Opened from a pill: its middle under the pill's middle, as far as the screen lets it.
            let under = UNDER.load(std::sync::atomic::Ordering::Relaxed);
            let x = if under != 0 { (under - w / 2).clamp(area.left + gap, (area.right - gap - w).max(area.left + gap)) } else { x };
            self.canvas.grow_at((under != 0).then(|| (under - x) as f32 / scale));
            self.rest = (x, if self.top { area.top + gap } else { area.bottom - gap - h });
            if !self.sliding {
                self.at_x = x as f32;
            }
            crate::toast::aside(RECT { left: x, top: self.rest.1, right: x + w, bottom: self.rest.1 + h });
            _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), self.at_x.round() as i32, self.rest.1 + self.off.round() as i32, w, h, SWP_NOACTIVATE);
            self.canvas.resize();
        }
    }

    fn hide(&mut self) {
        if self.visible() {
            self.gone = ticks();
            self.held = false;
            // A password that was not used does not wait here for the next time.
            self.secret.clear();
            self.field.end();
            unsafe {
                _ = ReleaseCapture();
                _ = KillTimer(Some(self.hwnd), 2);
                crate::beat::on(self.hwnd, 1);
            }
        }
    }

    /// What is drawn from now on is the part at this place from the top: the parts arrive one after another once
    /// the surface has grown. Going away, everything fades together with the surface.
    fn group(&self, place: usize) {
        if self.gone > 0 || self.host.is_some() {
            // Within the notch the whole page comes as one, in step with what goes.
            self.canvas.part(1., 0.);
        } else {
            self.canvas.part(crate::rules::content(ticks().saturating_sub(self.fresh), place), 6.);
        }
    }

    /// Liquid glass draws the quick panel as separate pieces of glass.
    fn pieces(&self) -> bool {
        // Only the front of the quick panel in the Mac look: everywhere else one frame with cards reads calmer.
        self.mac && self.kind == 0 && self.sub == 0
    }

    /// A piece of glass under a group of things that have no plate of their own.
    fn piece(&self, r: Rect) {
        if self.pieces() {
            self.canvas.surface(r, 20., &self.look);
        }
    }

    fn plate(&self, r: Rect, hit: Option<Hit>, round: f32, on: bool) {
        let look = self.look;
        let hot = hit.is_some() && self.hot == hit;
        if self.pieces() && !self.inside.get() {
            // Liquid glass: each control is a piece of glass of its own, with nothing under them all.
            let round = round + 8.;
            self.canvas.surface(r, round, &look);
            if on {
                self.canvas.fill(r, alpha(look.accent, 0.92), round);
            } else if hot {
                self.canvas.fill(r, look.hover, round);
            }
            return;
        }
        let colour = if on { look.accent } else if hot { look.hover } else { look.plate() };
        self.canvas.fill(r, colour, if self.square { 0. } else { round });
        if self.square {
            self.canvas.stroke(r, look.line, 0., 1.);
        }
    }

    fn paint(&mut self) {
        TALL.store(self.tall.to_bits(), std::sync::atomic::Ordering::Relaxed);
        if let Some(h) = self.host {
            return self.paint_inside(h);
        }
        self.canvas.nudge(0., 0.);
        self.canvas.carry(self.born, self.gone, !self.top as usize, if self.gone > 0 { crate::rules::LEAVE } else { crate::rules::GROW * 1.25 });
        if !self.canvas.begin(rgb(0, 0.)) {
            return;
        }
        self.canvas.touched(self.hot.and_then(|h| self.zones.iter().rev().find(|z| z.1 == h).map(|z| z.0)));
        let mut client = RECT::default();
        unsafe { _ = GetClientRect(self.hwnd, &mut client) }
        let scale = self.canvas.scale();
        let room = client.bottom as f32 / scale;
        let tall = self.tall.min(room);
        // The surface keeps the edge that is next to the bar.
        let whole = if self.top { rect(0., 0., client.right as f32 / scale, tall) } else { rect(0., room - tall, client.right as f32 / scale, room) };
        self.canvas.mirror(crate::words::arabic(), whole.r);
        let look = self.look;
        let round = if self.square { 0. } else { crate::rules::PANEL };
        self.canvas.veil(crate::rules::shown(self.risen()));
        // How much of what was here before the slide is still there.
        let left = self.old.as_ref().map_or(0., |o| o.much * (1. - ticks().saturating_sub(o.since) as f32 / FADES));
        let old = self.old.take().filter(|_| left > 0.);
        // The quick panel of the Mac look has no frame of its own: the frame goes and comes with what is on it.
        let bare = self.pieces();
        let was_bare = old.as_ref().map_or(bare, |o| self.mac && o.kind == 0 && o.sub == 0);
        let frame = match (was_bare, bare) {
            (false, false) => 1.,
            (true, false) => 1. - left,
            (false, true) => left,
            _ => 0.,
        };
        let ghost = if self.ghost > 0 { 1. - (ticks() - self.ghost) as f32 / FADES } else { 1. };
        if frame > 0. && self.ghost == 0 {
            let begun = self.canvas.faint(frame);
            self.canvas.surface(whole, round, &look);
            self.canvas.whole_again(begun);
        }
        self.canvas.push(whole);
        if self.canvas.lost.replace(false) {
            self.icons.clear();
            self.cover = None;
        }
        if let Some(mut old) = old {
            let place = if self.top { rect(whole.l, whole.t, whole.r, whole.t + old.tall) } else { rect(whole.l, whole.b - old.tall, whole.r, whole.b) };
            let begun = self.canvas.faint(left);
            let fresh = std::mem::replace(&mut self.fresh, 0);
            self.trade(&mut old);
            self.things(place);
            self.trade(&mut old);
            self.fresh = fresh;
            self.canvas.part(1., 0.);
            self.canvas.whole_again(begun);
            self.old = Some(old);
        }
        // Only what is here now can be pressed.
        self.zones.clear();
        let begun = if self.ghost > 0 { self.canvas.faint(ghost) } else if bare && !was_bare { self.canvas.faint(1. - left) } else { false };
        self.things(whole);
        self.canvas.part(1., 0.);
        self.canvas.whole_again(begun);
        self.canvas.pop();
        self.spoken();
        self.canvas.end();
    }

    /// The page within the notch: all of it comes at once, over its whole place, in the very measure in which the parts of
    /// the board under it go, and it draws near from the control that was pressed. A box that grew left bare ground around
    /// it, because the parts under it were gone before it reached them. It lies on the glass of the notch.
    /// What is here for a screen reader.
    fn spoken(&self) {
        if crate::speak::asked() {
            let parts = crate::speak::parts(&self.canvas, self.zones.iter().map(|z| (z.0, z.1)), |hit, p| {
                let (name, kind) = match hit {
                    Hit::Back => ("Back", crate::speak::Kind::Button),
                    Hit::Mute => ("Mute", crate::speak::Kind::Button),
                    Hit::Slider => ("Volume", crate::speak::Kind::Slider),
                    Hit::Glow => ("Brightness", crate::speak::Kind::Slider),
                    Hit::Mic => ("Microphone volume", crate::speak::Kind::Slider),
                    Hit::MicOff => ("Mute microphone", crate::speak::Kind::Button),
                    Hit::Month(by) => (match (self.kind == 0 && self.sub == 10, by < 0) { (true, true) => "Previous day", (true, false) => "Next day", (false, true) => "Previous month", _ => "Next month" }, crate::speak::Kind::Button),
                    Hit::Put | Hit::Newquick => ("Add", crate::speak::Kind::Button),
                    Hit::Off(_) | Hit::Unquick(_) | Hit::Drop(_) => ("Remove", crate::speak::Kind::Button),
                    Hit::NoteGone(_) => ("Dismiss", crate::speak::Kind::Button),
                    Hit::Write => return p.kind = crate::speak::Kind::Line,
                    Hit::Task(line) => {
                        (p.kind, p.on) = (crate::speak::Kind::Switch, crate::lists::things().iter().any(|t| t.line == line && t.done));
                        return;
                    }
                    // What is typed there is said to nobody.
                    Hit::Secret => ("Password", crate::speak::Kind::Line),
                    _ => return,
                };
                (p.name, p.kind) = (name.into(), kind);
            });
            crate::speak::note(self.hwnd, "Notch", parts);
        }
    }

    fn paint_inside(&mut self, h: Host) {
        self.canvas.grow_from(1., true);
        self.canvas.nudge(0., 0.);
        if !self.canvas.begin(rgb(0, 0.)) {
            crate::look::later(self.hwnd);
            return;
        }
        self.canvas.touched(self.hot.and_then(|h| self.zones.iter().rev().find(|z| z.1 == h).map(|z| z.0)));
        if self.canvas.lost.replace(false) {
            self.icons.clear();
            self.cover = None;
        }
        let s = self.canvas.scale();
        let (w, tall) = ((h.at.right - h.at.left) as f32 / s, (h.at.bottom - h.at.top) as f32 / s);
        let shape = rect(0., 0., w, tall);
        let round = if self.square { 0. } else { 22. };
        let look = self.look;
        self.canvas.mirror(false, w);
        self.canvas.veil(crate::notch::turned(h.way.at));
        self.canvas.squeeze(0.94 + 0.06 * h.way.at.clamp(0., 1.), dot((h.from.l + h.from.r) / 2., (h.from.t + h.from.b) / 2.));
        self.canvas.fill(shape, look.plate(), round);
        if self.square {
            self.canvas.stroke(shape, look.line, 0., 1.);
        }
        let begun = self.canvas.within(shape, round);
        self.canvas.mirror(crate::words::arabic(), w);
        // A panel gets the way back over it; the small pages bring their own.
        let head = if self.kind == 0 { 0. } else { 44. };
        let need = (self.needed() + head).max(tall);
        let push = h.push.between(0., need - tall);
        // What goes on beyond the edge fades out there instead of being cut.
        let fades = need > tall + 1. && self.canvas.fading(shape, push > 1., push < need - tall - 1.);
        self.canvas.nudge(0., -push);
        self.canvas.part(1., 0.);
        self.zones.clear();
        if self.kind == 0 {
            self.small_page(rect(0., 0., w, need));
        } else {
            self.group(0);
            let back = rect(PAD, PAD, PAD + 32., PAD + 32.);
            self.plate(back, Some(Hit::Back), crate::rules::ROW, false);
            self.canvas.icon(0xE72B, back, 12., look.text);
            self.zones.push((back, Hit::Back));
            // What it is about stands at its head already.
            self.canvas.text_in("Back", rect(back.r + 8., back.t, w - PAD, back.b), Font::Small, alpha(look.text, look.text.a * crate::rules::SECOND), Align::Left, false);
            self.things(rect(0., head, w, need));
        }
        self.canvas.nudge(0., 0.);
        self.canvas.part(1., 0.);
        self.canvas.whole_again(fades);
        // Longer than there is room for: a thin mark says how far one is.
        if need > tall + 1. {
            let (long, from) = ((tall - 24.) * tall / need, (tall - 24.) * push / need);
            self.canvas.fill(rect(w - 6., 12. + from, w - 3., 12. + from + long), alpha(look.text, 0.22), 1.5);
        }
        if let Some(h) = &mut self.host {
            h.push = push;
        }
        self.canvas.whole_again(begun);
        self.canvas.squeeze(1., dot(0., 0.));
        self.canvas.unveil();
        // What it lies over goes only once this much of the page has really been drawn: the board is never half empty.
        self.spoken();
        if self.canvas.end() {
            crate::notch::paged(h.way.at);
        } else {
            crate::look::later(self.hwnd);
        }
    }

    /// What is on the panel, whichever it is.
    fn things(&mut self, whole: Rect) {
        match self.kind {
            0 => self.pc(whole),
            1 => self.day(whole),
            4 => self.screen(whole),
            5 => self.sky(whole),
            6 => self.weather(whole),
            _ => self.running(whole),
        }
    }

    /// Puts what was on the panel before in the place of what is on it now, or back.
    fn trade(&mut self, old: &mut Old) {
        std::mem::swap(&mut self.kind, &mut old.kind);
        std::mem::swap(&mut self.sub, &mut old.sub);
        std::mem::swap(&mut self.month, &mut old.month);
    }

    /// Reads the programs again, away from the window.
    fn read_apps(&mut self) {
        let (window, before, passed) = (Win::of(self.hwnd), self.apps.clone(), if self.apps_at > 0 { ticks() - self.apps_at } else { 0 });
        self.apps_at = ticks();
        std::thread::spawn(move || window.send(WM_APPS, 0, crate::procs::look(&before, passed)));
    }

    /// The programs the open list shows: the ones in the background, or the ones that take most.
    fn listed(&self) -> Vec<crate::procs::App> {
        let mut all = if self.kind == 2 { crate::procs::background(&self.apps) } else { self.apps.clone() };
        // Within the notch the list can be scrolled, so there it is whole.
        all.truncate(if self.host.is_some() && self.kind == 2 { 60 } else { APPS });
        all
    }

    fn sign(&mut self, path: &str) -> Option<windows::Win32::Graphics::Direct2D::ID2D1Bitmap> {
        if !self.icons.contains_key(path)
            && let Some(made) = self.pictures.get(path).filter(|p| !p.pixels.is_empty()).and_then(|p| self.canvas.bitmap(&crate::tasks::adapted(p, self.look.dark)))
        {
            self.icons.insert(path.to_string(), made);
        }
        self.icons.get(path).cloned()
    }

    /// Time at the screen: today's whole, the last seven days, and the programs it went to.
    fn screen(&mut self, whole: Rect) {
        let look = self.look;
        let (l, r) = (PAD, whole.r - PAD);
        let second = alpha(look.text, look.text.a * crate::rules::SECOND);
        let label = alpha(look.text, look.text.a * crate::rules::LABEL);
        let square = self.square;
        let round = move |v: f32| if square { 0. } else { v };
        let gap = crate::rules::GAP;
        let week = crate::usage::week();
        let apps = crate::usage::today();
        let mut y = whole.t + PAD;
        self.group(0);
        self.canvas.text("Screen time", rect(l + 2., y, r, y + 22.), Font::Strong, look.text);
        self.canvas.text("Today", rect(l + 2., y + 22., r, y + 40.), Font::Small, label);
        let whole_day = week[6].max(apps.iter().map(|a| a.1).sum());
        self.canvas.text_in(&crate::usage::spoken(whole_day), rect(l, y, r - 2., y + 44.), Font::Title, look.text, Align::Right, false);
        let before = week[5];
        if before > 0 {
            let says = if whole_day >= before { crate::words::with("{} more than yesterday", &[&crate::usage::spoken(whole_day - before)]) } else { crate::words::with("{} less than yesterday", &[&crate::usage::spoken(before - whole_day)]) };
            self.canvas.text_in(&says, rect(l, y + 44., r - 2., y + 62.), Font::Small, second, Align::Right, false);
        }
        y += 66. + gap;

        // ---- the last seven days as bars, today in the look's colour
        self.group(1);
        let card = rect(l, y, r, y + 118.);
        self.canvas.fill(card, look.plate(), round(crate::rules::CARD));
        let most = week.iter().copied().max().unwrap_or(0).max(whole_day).max(60) as f32;
        let each = (card.w() - 24.) / 7.;
        let now = unsafe { GetLocalTime() };
        for (n, minutes) in week.iter().enumerate() {
            let minutes = if n == 6 { whole_day } else { *minutes };
            let x = card.l + 12. + n as f32 * each;
            let (floor, top) = (card.b - 30., card.t + 14.);
            let tall = ((floor - top) * minutes as f32 / most * crate::rules::content(ticks().saturating_sub(self.fresh), 1 + n / 2)).max(3.);
            self.canvas.fill(rect(x + each * 0.24, floor - tall, x + each * 0.76, floor), if n == 6 { look.accent } else { alpha(look.text, 0.22) }, round(4.));
            // The day's first letters, from Windows' own names of the days.
            let (yy, mm, dd) = crate::usage::date(crate::usage::number(now.wYear as i64, now.wMonth as i64, now.wDay as i64) - (6 - n as i64));
            let names = if crate::words::arabic() { w!("ar-EG") } else { PCWSTR::null() };
            self.canvas.text_in(&written(yy, mm, dd, names, w!("ddd")), rect(x, floor + 4., x + each, card.b - 6.), Font::Small, if n == 6 { look.text } else { label }, Align::Center, false);
        }
        y = card.b + gap;

        // ---- the programs the time went to
        self.group(2);
        let pad = crate::rules::CARD_PAD - 4.;
        let shown = apps.len().clamp(1, SCREEN_ROWS);
        let card = rect(l, y, r, y + 2. * pad + shown as f32 * APP);
        self.canvas.fill(card, look.plate(), round(crate::rules::CARD));
        if apps.is_empty() {
            self.canvas.text_in("Tracking starts today", card, Font::Small, second, Align::Center, false);
        }
        let wanted: Vec<String> = apps.iter().take(SCREEN_ROWS).map(|a| a.0.clone()).filter(|p| !self.pictures.contains_key(p)).collect();
        if !wanted.is_empty() {
            for p in &wanted {
                self.pictures.insert(p.clone(), Picture::default());
            }
            crate::tasks::want_icons(Win::of(self.hwnd), WM_ICON, wanted, (32. * self.canvas.scale()).round() as i32);
        }
        let first = apps.first().map_or(1, |a| a.1).max(1) as f32;
        for (n, (path, minutes)) in apps.iter().take(SCREEN_ROWS).enumerate() {
            let row = rect(card.l + 4., card.t + pad + n as f32 * APP, card.r - 4., card.t + pad + (n + 1) as f32 * APP);
            let spot = rect(row.l + 8., row.t + 8., row.l + 32., row.b - 8.);
            match self.sign(path) {
                Some(sign) => self.canvas.image(&sign, spot, 1.),
                None => self.canvas.fill(spot, look.line, round(5.)),
            }
            let time = crate::usage::spoken(*minutes);
            let w = self.canvas.measure(&time, Font::Small);
            self.canvas.text_in(&time, rect(row.r - w - 12., row.t, row.r - 8., row.b), Font::Small, second, Align::Right, false);
            self.canvas.text(&crate::usage::name(path), rect(spot.r + 10., row.t, row.r - w - 20., row.b - 8.), Font::Body, look.text);
            let line = rect(spot.r + 10., row.b - 9., row.r - w - 24., row.b - 6.);
            self.canvas.fill(line, look.line, 1.5);
            self.canvas.fill(rect(line.l, line.t, line.l + line.w() * *minutes as f32 / first, line.b), alpha(look.accent, 0.9), 1.5);
        }
    }

    /// The sky: the moon as it is tonight, the week ahead, and what comes next.
    fn sky(&mut self, whole: Rect) {
        let look = self.look;
        let (l, r) = (PAD, whole.r - PAD);
        let second = alpha(look.text, look.text.a * crate::rules::SECOND);
        let label = alpha(look.text, look.text.a * crate::rules::LABEL);
        let square = self.square;
        let round = move |v: f32| if square { 0. } else { v };
        let gap = crate::rules::GAP;
        let turn = crate::bar::moon_round();
        let (name, lit) = crate::bar::moon();
        let names = if crate::words::arabic() { w!("ar-EG") } else { PCWSTR::null() };
        let now = unsafe { GetLocalTime() };
        let today = crate::usage::number(now.wYear as i64, now.wMonth as i64, now.wDay as i64);
        let on = |days: i64, shape: PCWSTR| {
            let (y, m, d) = crate::usage::date(today + days);
            written(y, m, d, names, shape)
        };
        let mut y = whole.t + PAD;

        // ---- the moon tonight, large
        self.group(0);
        let card = rect(l, y, r, y + 132.);
        self.canvas.fill(card, look.plate(), round(crate::rules::CARD));
        let at = dot(card.l + 66., card.t + 66.);
        self.canvas.glow(at, 64., alpha(look.text, 0.10));
        crate::bar::draw_moon(&self.canvas, at, 44., turn, &look);
        let x = card.l + 132.;
        self.canvas.text("Moon tonight", rect(x, card.t + 14., card.r - 8., card.t + 32.), Font::Small, label);
        self.canvas.text(name, rect(x, card.t + 32., card.r - 8., card.t + 62.), Font::Title, look.text);
        self.canvas.text(&crate::words::with("{}% lit  ·  day {} of 29", &[&lit.to_string(), &((turn * 29.530588) as u32 + 1).min(29).to_string()]), rect(x, card.t + 64., card.r - 8., card.t + 84.), Font::Small, second);
        let to = crate::bar::moon_in;
        self.canvas.text(&crate::words::with("Full moon  {}", &[&on(to(0.5), w!("ddd d MMM"))]), rect(x, card.t + 86., card.r - 8., card.t + 104.), Font::Small, look.text);
        self.canvas.text(&crate::words::with("New moon  {}", &[&on(to(0.), w!("ddd d MMM"))]), rect(x, card.t + 104., card.r - 8., card.t + 122.), Font::Small, look.text);
        y = card.b + gap;

        // ---- the seven nights ahead
        self.group(1);
        let card = rect(l, y, r, y + 92.);
        self.canvas.fill(card, look.plate(), round(crate::rules::CARD));
        let each = (card.w() - 16.) / 7.;
        for n in 0..7 {
            let x = card.l + 8. + n as f32 * each;
            let then = (turn + n as f64 / 29.530588).rem_euclid(1.);
            self.canvas.text_in(&on(n, w!("ddd")), rect(x, card.t + 8., x + each, card.t + 26.), Font::Small, if n == 0 { look.text } else { label }, Align::Center, false);
            crate::bar::draw_moon(&self.canvas, dot(x + each / 2., card.t + 46.), 13., then, &look);
            let lit = ((1. - (then * std::f64::consts::TAU).cos()) / 2. * 100.).round() as u32;
            self.canvas.text_in(&format!("{lit}%"), rect(x, card.t + 66., x + each, card.t + 84.), Font::Small, second, Align::Center, false);
        }
        y = card.b + gap;

        // ---- what the sky brings next
        self.group(2);
        let pad = crate::rules::CARD_PAD - 4.;
        let card = rect(l, y, r, y + 2. * pad + 30. + SKY_ROWS as f32 * 32.);
        self.canvas.fill(card, look.plate(), round(crate::rules::CARD));
        self.canvas.text("Upcoming sky events", rect(card.l + 12., card.t + pad, card.r, card.t + pad + 26.), Font::Small, label);
        for (n, (days, what)) in crate::usage::sky().into_iter().take(SKY_ROWS).enumerate() {
            let row = rect(card.l + 4., card.t + pad + 30. + n as f32 * 32., card.r - 4., card.t + pad + 30. + (n + 1) as f32 * 32.);
            let sign = if what.contains("moon") || what.contains("quarter") { 0xE708u16 } else if what.contains("meteors") { 0xE734 } else { 0xE706 };
            // Each turn of the moon shows the moon as it will stand then.
            let low = what.to_lowercase();
            let turn = if low.contains("last quarter") { Some(0.75) } else if low.contains("first quarter") { Some(0.25) } else if low.contains("full moon") { Some(0.5) } else if low.contains("new moon") { Some(0.) } else { None };
            match turn {
                Some(turn) => self.canvas.moon(dot(row.l + 20., (row.t + row.b) / 2.), 9., turn),
                // A meteor for the nights of meteors, the sun for what the sun does (the turns of the year, an eclipse).
                None if sign == 0xE734 => self.canvas.sky(dot(row.l + 20., (row.t + row.b) / 2.), 10., 1),
                None => self.canvas.sky(dot(row.l + 20., (row.t + row.b) / 2.), 10., 0),
            }
            let when = match days {
                0 => crate::words::said("Tonight").to_string(),
                1 => crate::words::said("Tomorrow").to_string(),
                d if d < 7 => on(d, w!("dddd")),
                d => on(d, w!("d MMM")),
            };
            let w = self.canvas.measure(&when, Font::Small);
            self.canvas.text_in(&when, rect(row.r - w - 12., row.t, row.r - 8., row.b), Font::Small, second, Align::Right, false);
            self.canvas.text(what, rect(row.l + 38., row.t, row.r - w - 16., row.b), Font::Body, look.text);
        }
    }

    /// The weather: now, the coming hours, what the air is like, and the coming days, with the time it was read.
    fn weather(&mut self, whole: Rect) {
        let look = self.look;
        let (l, r) = (PAD, whole.r - PAD);
        let second = alpha(look.text, look.text.a * crate::rules::SECOND);
        let label = alpha(look.text, look.text.a * crate::rules::LABEL);
        let corner = if self.square { 0. } else { crate::rules::CARD };
        let gap = crate::rules::GAP;
        let w = crate::bar::glance().map(|g| g.weather).unwrap_or_default();
        let mut y = whole.t + PAD;
        if w.town.is_empty() {
            self.group(0);
            let card = rect(l, y, r, y + 104.);
            self.canvas.fill(card, look.plate(), corner);
            self.canvas.icon(0xE753, rect(card.l + 12., card.t, card.l + 72., card.b), 34., look.text);
            self.canvas.text("Weather", rect(card.l + 88., card.t + 26., card.r - 8., card.t + 52.), Font::Title, look.text);
            self.canvas.text(&crate::bar::sky_waits(), rect(card.l + 88., card.t + 54., card.r - 8., card.t + 74.), Font::Small, second);
            // No city yet: the big ones near here are one press away.
            self.group(1);
            if crate::bar::glance().is_some_and(|g| g.town.is_empty()) {
                let wide = (r - l - gap) / 2.;
                for (n, town) in crate::weather::towns().iter().take(12).enumerate() {
                    let (x, t) = (l + (n % 2) as f32 * (wide + gap), card.b + gap + (n / 2) as f32 * (44. + gap));
                    let chip = rect(x, t, x + wide, t + 44.);
                    self.canvas.fill(chip, if self.hot == Some(Hit::Town(n)) { alpha(look.text, 0.2) } else { look.plate() }, corner);
                    self.canvas.text(&crate::words::said(town), chip.inset(14., 0.), Font::Body, look.text);
                    self.zones.push((chip, Hit::Town(n)));
                }
            }
            return;
        }
        let now = unsafe { GetLocalTime() };
        // It may have been read yesterday: the days and the hours are counted from then.
        let (age, passed) = (crate::weather::unix().saturating_sub(w.at) as i64, now.wHour as i64 * 3600 + now.wMinute as i64 * 60);
        let days_ago = if age <= passed { 0 } else { 1 + (age - passed) / 86400 };
        let clock = |at: &str| at.split_once(':').and_then(|(h, m)| Some(h.parse::<u32>().ok()? * 60 + m.parse::<u32>().ok()?));
        let (rise, set) = (clock(&w.sunrise).unwrap_or(360), clock(&w.sunset).unwrap_or(1080));
        let dark = |minutes: u32| minutes < rise || minutes >= set;

        // ---- now
        self.group(0);
        let card = rect(l, y, r, y + 104.);
        self.canvas.fill(card, look.plate(), corner);
        let sign = dot(card.l + 52., card.t + 50.);
        let hour_there = w.hours.first().map_or(now.wHour as u32, |h| h.0);
        self.canvas.sized(sign.x, sign.y, 1.5);
        crate::notch::weather_sign(&self.canvas, sign, w.code, dark(hour_there * 60 + 30));
        self.canvas.sized(0., 0., 1.);
        let degrees = format!("{:.0}°", w.degrees);
        self.canvas.large(&degrees, rect(card.l + 100., card.t + 10., card.l + 200., card.t + 64.), 42., true, look.text, Align::Left);
        let x = card.l + 192.;
        self.canvas.text(crate::weather::sky(w.code).0, rect(x, card.t + 14., card.r - 8., card.t + 34.), Font::Strong, look.text);
        self.canvas.text(&crate::words::said(&w.town), rect(x, card.t + 34., card.r - 8., card.t + 52.), Font::Small, second);
        if let Some(d) = w.days.first() {
            self.canvas.text(&format!("{:.0}° / {:.0}°", d.0, d.1), rect(x, card.t + 52., card.r - 8., card.t + 70.), Font::Small, second);
        }
        let read = crate::words::with(if w.offline { "Offline, last updated {}" } else { "Updated {}" }, &[&crate::bar::weather_read(&w)]);
        self.canvas.text(&read, rect(card.l + 104., card.t + 76., card.r - 8., card.t + 94.), Font::Small, label);
        y = card.b + gap;

        // ---- the coming hours
        self.group(1);
        let card = rect(l, y, r, y + 92.);
        self.canvas.fill(card, look.plate(), corner);
        let each = (card.w() - 16.) / 7.;
        let over = w.gone();
        for (n, h) in w.hours.iter().skip(over).take(7).enumerate() {
            // "Now" is what stands above it, not what was expected for this hour.
            let h = &if n == 0 && over == 0 { (h.0, w.degrees, w.code, h.3) } else { *h };
            let x = card.l + 8. + n as f32 * each;
            let when = if n == 0 && !w.offline { crate::words::said("Now").to_string() } else { crate::bar::time_said(h.0 * 60).replace(":00", "") };
            self.canvas.text_in(&when, rect(x, card.t + 8., x + each, card.t + 26.), Font::Small, if n == 0 { look.text } else { label }, Align::Center, false);
            let at = dot(x + each / 2., card.t + 44.);
            self.canvas.sized(at.x, at.y, 0.6);
            crate::notch::weather_sign(&self.canvas, at, h.2, dark(h.0 * 60 + 30));
            self.canvas.sized(0., 0., 1.);
            self.canvas.text_in(&format!("{:.0}°", h.1), rect(x, card.t + 64., x + each, card.t + 84.), Font::Body, look.text, Align::Center, false);
        }
        y = card.b + gap;

        // ---- what the air is like
        self.group(2);
        let card = rect(l, y, r, y + 96.);
        self.canvas.fill(card, look.plate(), corner);
        let each = (card.w() - 24.) / 3.;
        let rain = w.hours.first().map(|h| h.3).unwrap_or(0.).max(w.rains.first().copied().unwrap_or(0.));
        let facts = [
            ("Feels like", format!("{:.0}°", w.feels)),
            ("Wind", crate::words::with("{} km/h", &[&format!("{:.0}", w.wind)])),
            ("Humidity", crate::words::with("{}%", &[&format!("{:.0}", w.humidity)])),
            ("Chance of rain", crate::words::with("{}%", &[&format!("{rain:.0}")])),
            ("Sunrise", crate::bar::hour_said(&w.sunrise)),
            ("Sunset", crate::bar::hour_said(&w.sunset)),
        ];
        for (n, (what, value)) in facts.iter().enumerate() {
            let (x, t) = (card.l + 12. + (n % 3) as f32 * each, card.t + 8. + (n / 3) as f32 * 42.);
            self.canvas.text(what, rect(x, t, x + each - 6., t + 18.), Font::Small, label);
            self.canvas.text(value, rect(x, t + 17., x + each - 6., t + 38.), Font::Strong, look.text);
        }
        y = card.b + gap;

        // ---- the coming days
        self.group(3);
        let card = rect(l, y, r, y + WEATHER_DAYS as f32 * 28. + 12.);
        self.canvas.fill(card, look.plate(), corner);
        let names = if crate::words::arabic() { w!("ar-EG") } else { PCWSTR::null() };
        let today = crate::usage::number(now.wYear as i64, now.wMonth as i64, now.wDay as i64);
        // Every day's line goes from its coldest to its warmest, all on one scale.
        let coming: Vec<(i64, (f32, f32, u32), f32)> = w.days.iter().enumerate().map(|(n, d)| (n as i64 - days_ago, *d, w.rains.get(n).copied().unwrap_or(0.))).filter(|d| d.0 >= 0).take(WEATHER_DAYS).collect();
        let (low, high) = coming.iter().fold((f32::MAX, f32::MIN), |m, d| (m.0.min(d.1.1), m.1.max(d.1.0)));
        for (n, (day, (most, least, code), rain)) in coming.iter().enumerate() {
            let row = rect(card.l + 12., card.t + 6. + n as f32 * 28., card.r - 12., card.t + 34. + n as f32 * 28.);
            let (y4, m, d) = crate::usage::date(today + day);
            let name = if *day == 0 { crate::words::said("Today").to_string() } else { written(y4, m, d, names, w!("dddd")) };
            self.canvas.text(&name, rect(row.l, row.t, row.l + 92., row.b), Font::Body, look.text);
            let at = dot(row.l + 112., (row.t + row.b) / 2. - 1.);
            self.canvas.sized(at.x, at.y, 0.5);
            crate::notch::weather_sign(&self.canvas, at, *code, false);
            self.canvas.sized(0., 0., 1.);
            if *rain >= 10. {
                self.canvas.text(&crate::words::with("{}%", &[&format!("{rain:.0}")]), rect(row.l + 130., row.t, row.l + 172., row.b), Font::Small, second);
            }
            self.canvas.text_in(&format!("{least:.0}°"), rect(row.l + 172., row.t, row.l + 206., row.b), Font::Small, second, Align::Right, false);
            let line = rect(row.l + 216., (row.t + row.b) / 2. - 2., row.r - 42., (row.t + row.b) / 2. + 2.);
            let on = |v: f32| line.l + line.w() * ((v - low) / (high - low).max(1.)).clamp(0., 1.);
            self.canvas.fill(line, look.line, if self.square { 0. } else { 2. });
            self.canvas.fill(rect(on(*least), line.t, on(*most).max(on(*least) + 4.), line.b), alpha(look.accent, 0.9), if self.square { 0. } else { 2. });
            self.canvas.text_in(&format!("{most:.0}°"), rect(row.r - 36., row.t, row.r, row.b), Font::Strong, look.text, Align::Right, false);
        }
    }

    /// The two lists of programs: what runs in the background, and what takes the processor and the memory.
    fn running(&mut self, whole: Rect) {
        let look = self.look;
        let (l, r) = (PAD, whole.r - PAD);
        let second = alpha(look.text, look.text.a * crate::rules::SECOND);
        let label = alpha(look.text, look.text.a * crate::rules::LABEL);
        let square = self.square;
        let round = move |v: f32| if square { 0. } else { v };
        let rows = self.listed();
        let mut y = whole.t + PAD;
        self.group(0);
        if self.kind == 3 {
            // The two meters, large: how busy the processor is, and how much of the memory is held.
            let now = crate::bar::glance().unwrap_or_default().now;
            let half = (r - l - crate::rules::GAP) / 2.;
            for (n, (name, part, more)) in [("Processor", now.processor, String::new()), ("Memory", now.memory, crate::procs::size(now.memory_used))].into_iter().enumerate() {
                let card = rect(l + n as f32 * (half + crate::rules::GAP), y, l + n as f32 * (half + crate::rules::GAP) + half, y + 62.);
                self.canvas.fill(card, look.plate(), round(crate::rules::CARD));
                self.canvas.text(name, rect(card.l + 12., card.t + 6., card.r - 8., card.t + 26.), Font::Small, label);
                let figure = format!("{part}%");
                let w = self.canvas.measure(&figure, Font::Title);
                self.canvas.text(&figure, rect(card.l + 12., card.t + 22., card.r, card.b - 4.), Font::Title, look.text);
                self.canvas.text(&more, rect(card.l + 18. + w, card.t + 30., card.r - 6., card.b - 6.), Font::Small, second);
                let meter = rect(card.l + 12., card.b - 7., card.r - 12., card.b - 4.);
                self.canvas.fill(meter, look.line, 1.5);
                self.canvas.fill(rect(meter.l, meter.t, meter.l + meter.w() * part.min(100) as f32 / 100., meter.b), if part > 90 { look.danger } else { look.accent }, 1.5);
            }
            y += 74.;
        } else {
            self.canvas.text("Background apps", rect(l + 2., y, r, y + 22.), Font::Strong, look.text);
            let count = crate::procs::background(&self.apps).len();
            if count > 0 {
                self.canvas.text_in(&count.to_string(), rect(r - 60., y, r - 2., y + 22.), Font::Small, label, Align::Right, false);
            }
            y += 30.;
        }

        // ---- the programs, on one card
        self.group(1);
        let pad = crate::rules::CARD_PAD - 4.;
        let card = rect(l, y, r, y + 2. * pad + rows.len().max(1) as f32 * APP);
        self.canvas.fill(card, look.plate(), round(crate::rules::CARD));
        if rows.is_empty() {
            let says = if self.apps.is_empty() { "Loading..." } else { "No background apps" };
            self.canvas.text_in(says, rect(card.l, card.t, card.r, card.b), Font::Small, second, Align::Center, false);
        }
        for (n, app) in rows.iter().enumerate() {
            let row = rect(card.l + 4., card.t + pad + n as f32 * APP, card.r - 4., card.t + pad + (n + 1) as f32 * APP);
            let hot = matches!(self.hot, Some(Hit::App(i) | Hit::End(i)) if i == n);
            if hot && app.opens {
                self.canvas.fill(row, look.hover, round(crate::rules::ROW));
            }
            let spot = rect(row.l + 8., row.t + 8., row.l + 32., row.b - 8.);
            match self.sign(&app.path) {
                Some(icon) => self.canvas.image(&icon, spot, 1.),
                None => self.canvas.fill(spot.inset(2., 2.), look.line, 5.),
            }
            let mut right = row.r - 10.;
            if hot {
                // Under the mouse: the chip that ends it. It asks once more before it does.
                let sure = self.ending == app.path;
                let words = if sure { "Confirm" } else { "End" };
                let w = self.canvas.measure(&crate::words::said(words), Font::Small) + 20.;
                let chip = rect(right - w, row.t + 8., right, row.b - 8.);
                self.canvas.fill(chip, if sure { crate::look::on_white(look.danger) } else { alpha(look.text, if self.hot == Some(Hit::End(n)) { 0.2 } else { 0.1 }) }, round(crate::rules::ROW));
                self.canvas.text_in(words, chip, Font::Small, if sure { rgb(0xFFFFFF, 1.) } else { look.text }, Align::Center, false);
                self.zones.push((chip, Hit::End(n)));
                right = chip.l - 10.;
            }
            let memory = crate::procs::size(app.memory);
            let w = self.canvas.measure(&memory, Font::Small).max(54.);
            self.canvas.text_in(&memory, rect(right - w, row.t, right, row.b), Font::Small, second, Align::Right, false);
            right -= w + 8.;
            if self.kind == 3 {
                let cpu = if app.cpu >= 10. { format!("{:.0}%", app.cpu) } else { format!("{:.1}%", app.cpu) };
                self.canvas.text_in(&cpu, rect(right - 44., row.t, right, row.b), Font::Small, if app.cpu > 50. { look.danger } else { look.text }, Align::Right, false);
                right -= 52.;
            }
            self.canvas.text(&app.name, rect(spot.r + 10., row.t, right, row.b), Font::Body, look.text);
            self.zones.push((row, Hit::App(n)));
        }
        y = card.b + crate::rules::GAP;

        // ---- the way on: Task Manager, or the icons Windows itself keeps by its clock
        if self.kind != 3 {
            return;
        }
        self.group(2);
        let (hit, words, sign) = (Hit::Manager, "Task Manager", 0xE9D9u16);
        let button = rect(l, y, r, y + 36.);
        self.plate(button, Some(hit), crate::rules::ROW + 2., false);
        self.canvas.icon(sign, rect(button.l + 6., button.t, button.l + 36., button.b), 14., second);
        self.canvas.text(words, rect(button.l + 38., button.t, button.r - 8., button.b), Font::Small, look.text);
        self.zones.push((button, hit));
    }

    /// The panel for the PC.
    fn pc(&mut self, whole: Rect) {
        let look = self.look;
        let (l, r) = (PAD, whole.r - PAD);
        let glance = crate::bar::glance().unwrap_or_default();
        let mut y = whole.t + PAD;
        let second = alpha(look.text, look.text.a * crate::rules::SECOND);
        if self.sub > 0 {
            return self.small_page(whole);
        }
        if self.mac {
            return self.pc_mac(whole);
        }

        // ---- the tiles: a press switches, the arrow at the end opens its page. Nothing stands here twice, and
        // nothing for what this PC does not have.
        self.group(0);
        let (tl, tr) = if self.pieces() { (l - 8., r + 8.) } else { (l, r) };
        let half = (tr - tl - crate::rules::GAP) / 2.;
        // An odd number of tiles: the first one is wide and the rest stand in pairs, so that no row ends in a hole.
        let odd = self.tiles().len() % 2 == 1;
        for (n, (name, sign, state, says, hit, page)) in self.tiles().into_iter().enumerate() {
            let place = if odd && n > 0 { n + 1 } else { n };
            let (x, top) = (tl + (place % 2) as f32 * (half + crate::rules::GAP), y + (place / 2) as f32 * (64. + crate::rules::GAP));
            let tile = rect(x, top, if odd && n == 0 { tr } else { x + half }, top + 64.);
            let on = state == Some(true);
            self.canvas.sized((tile.l + tile.r) / 2., (tile.t + tile.b) / 2., self.canvas.gives(tile));
            // A quiet tile; what is on shows as a round sign filled with the accent, never as a flooded tile.
            self.plate(tile, Some(hit), crate::rules::CARD, false);
            let (ink, quiet) = (look.text, second);
            let spot = dot(tile.l + 30., (tile.t + tile.b) / 2.);
            self.canvas.circle(spot, 17., if on { look.accent } else { alpha(look.text, 0.1) });
            self.canvas.icon(sign, rect(spot.x - 17., spot.y - 17., spot.x + 17., spot.y + 17.), 15., if on { look.on_accent } else { look.text });
            self.canvas.text(name, rect(tile.l + 56., tile.t + 12., tile.r - 40., tile.t + 34.), Font::Strong, ink);
            self.canvas.text(&says, rect(tile.l + 56., tile.t + 32., tile.r - 40., tile.b - 10.), Font::Small, quiet);
            // The arrow: its own place to press, lit by itself under the mouse.
            let arrow = rect(tile.r - 38., tile.t + 6., tile.r - 6., tile.b - 6.);
            if self.hot == Some(Hit::Page(page)) {
                self.canvas.fill(arrow, alpha(ink, 0.14), self.curve());
            }
            self.canvas.icon(0xE76C, arrow, 11., quiet);
            self.zones.push((arrow, Hit::Page(page)));
            self.zones.push((tile, hit));
            self.canvas.sized(0., 0., 1.);
        }
        let rows = self.tiles().len().div_ceil(2) as f32;
        y += rows * 64. + (rows - 1.) * crate::rules::GAP + 14.;

        // ---- how loud
        self.group(1);
        let (volume, muted) = (glance.now.volume, glance.now.muted);
        self.piece(rect(l - 8., y - 6., r + 8., y + 42.));
        self.inside.set(true);
        let (lead, tail) = self.lines();
        let spot = rect(l + lead, y, l + lead + 36., y + 36.);
        self.plate(spot, Some(Hit::Mute), crate::rules::ROW, false);
        self.canvas.icon(if muted || volume == Some(0) { 0xE74F } else { 0xE767 }, spot, 16., if volume.is_some() { look.text } else { look.faint });
        self.zones.push((spot, Hit::Mute));
        let track = rect(l + if lead > 0. { 56. } else { 50. }, y + 15., r - 80., y + 21.);
        self.track = (track.l, track.r);
        let part = volume.unwrap_or(0) as f32 / 100.;
        self.canvas.slider(track, part, &look, muted, self.hot == Some(Hit::Slider), self.held);
        if let Some(volume) = volume {
            self.canvas.text_in(&volume.to_string(), rect(r - 76., y, r - 40., y + 36.), Font::Strong, look.text, Align::Right, false);
        }
        self.zones.push((rect(track.l - 10., y, track.r + 10., y + 36.), Hit::Slider));
        // The arrow at the end opens the page of the sound: where it goes out, and where it comes in.
        let arrow = rect(r - 34. - tail, y + 1., r - tail, y + 35.);
        self.plate(arrow, Some(Hit::Page(0)), crate::rules::ROW, false);
        self.canvas.icon(0xE76C, arrow, 11., look.text);
        self.zones.push((arrow, Hit::Page(0)));
        y += 36. + 22.;
        // ---- how bright, where the screen lets the PC set it
        if let Some(now) = self.bright {
            self.piece(rect(l - 8., y - 6., r + 8., y + 42.));
            self.glow(l, r, y, now, Some(1));
            y += 36. + 22.;
        }
        self.inside.set(false);

        // ---- what plays
        self.group(2);
        if let Some(song) = &glance.song {
            let card = rect(l, y, r, y + 58.);
            self.plate(card, None, crate::rules::CARD, false);
            // Its cover at the start of the card, rounded with the card.
            let cover = crate::bar::cover();
            let size = cover.as_ref().map_or(0, |c| c.pixels.len() + c.width as usize);
            if self.cover.as_ref().map(|c| c.0) != Some(size) {
                self.cover = cover.as_ref().and_then(|c| self.canvas.bitmap(c)).map(|b| (size, b));
            }
            let start = if self.lines().0 > 0. { 13. } else { 8. };
            let sleeve = rect(card.l + start, card.t + 8., card.l + start + 42., card.b - 8.);
            let round = if self.square { 0. } else { crate::rules::inner(crate::rules::CARD, 8.) };
            match &self.cover {
                Some((_, bitmap)) => self.canvas.picture(bitmap, sleeve, round, 1.),
                None => {
                    self.canvas.fill(sleeve, alpha(look.text, 0.12), round);
                    self.canvas.icon(0xE8D6, sleeve, 18., look.dim);
                }
            }
            self.canvas.text(&song.title, rect(sleeve.r + 12., card.t + 8., card.r - 126., card.t + 32.), Font::Strong, look.text);
            self.canvas.text(&song.artist, rect(sleeve.r + 12., card.t + 30., card.r - 126., card.b - 8.), Font::Small, look.dim);
            for (n, sign) in [0xE892u16, if song.playing { 0xE769 } else { 0xE768 }, 0xE893].into_iter().enumerate() {
                let b = rect(card.r - 118. + n as f32 * 36., card.t + 11., card.r - 82. + n as f32 * 36., card.b - 11.);
                if self.hot == Some(Hit::Media(n)) {
                    self.canvas.fill(b, look.hover, 10.);
                }
                self.canvas.icon(sign, b, 14., look.text);
                self.zones.push((b, Hit::Media(n)));
            }
        }

    }

    /// The quick panel of the Mac look: every control a piece of glass of its own. Pills with a round sign for what
    /// can be switched (the sign switches, the rest opens its page), the song beside them, and a pill each for the
    /// screen and the sound with a thick slider and a round button to their page.
    fn pc_mac(&mut self, whole: Rect) {
        let look = self.look;
        let glance = crate::bar::glance().unwrap_or_default();
        let second = alpha(look.text, look.text.a * crate::rules::SECOND);
        let (l, r, gap) = (whole.l + MAC_EDGE, whole.r - MAC_EDGE, MAC_GAP);
        let half = (r - l - gap) / 2.;
        let mut y = whole.t + MAC_EDGE;
        let tiles = self.tiles();
        let song = glance.song.clone();
        // Where each pill stands: beside the song the first two stand one under the other.
        let beside = if song.is_some() { tiles.len().min(2) } else { 0 };
        let mut spots = Vec::new();
        for n in 0..tiles.len() {
            if n < beside {
                spots.push(rect(l, y + n as f32 * (MAC_TILE + gap), l + half, y + n as f32 * (MAC_TILE + gap) + MAC_TILE));
            } else {
                // An odd number of them: the first is wide and the rest stand in pairs, so that no row ends in a hole
                // and none is stretched alone at the end.
                let odd = (tiles.len() - beside) % 2 == 1;
                let wide = odd && n == beside;
                let m = if odd && n > beside { n - beside + 1 } else { n - beside };
                let top = y + if song.is_some() { 2. * (MAC_TILE + gap) } else { 0. } + (m / 2) as f32 * (MAC_TILE + gap);
                let x = l + (m % 2) as f32 * (half + gap);
                spots.push(rect(x, top, if wide { r } else { x + half }, top + MAC_TILE));
            }
        }
        self.group(0);
        for ((name, sign, state, says, hit, page), tile) in tiles.into_iter().zip(spots.iter().copied()) {
            let on = state == Some(true);
            self.canvas.surface(tile, MAC_TILE / 2., &look);
            if self.hot == Some(Hit::Page(page)) {
                self.canvas.fill(tile, look.hover, MAC_TILE / 2.);
            }
            let spot = dot(tile.l + MAC_TILE / 2., (tile.t + tile.b) / 2.);
            let over = self.hot == Some(hit) && hit != Hit::Page(page);
            self.canvas.circle(spot, 21., if on { rgb(0xFFFFFF, if over { 0.86 } else { 1. }) } else { alpha(look.text, if over { 0.26 } else { 0.14 }) });
            self.canvas.icon(sign, rect(spot.x - 21., spot.y - 21., spot.x + 21., spot.y + 21.), 17., if on { crate::look::on_white(look.accent) } else { look.text });
            self.canvas.text(name, rect(tile.l + MAC_TILE + 2., tile.t + 12., tile.r - 14., tile.t + 34.), Font::Strong, look.text);
            self.canvas.text(&says, rect(tile.l + MAC_TILE + 2., tile.t + 32., tile.r - 14., tile.b - 10.), Font::Small, second);
            self.zones.push((rect(spot.x - 24., spot.y - 24., spot.x + 24., spot.y + 24.), hit));
            self.zones.push((tile, Hit::Page(page)));
        }
        // ---- what plays: its cover, its name, and the three keys
        if let Some(song) = &song {
            let card = rect(l + half + gap, y, r, y + 2. * MAC_TILE + gap);
            self.canvas.surface(card, 26., &look);
            let cover = crate::bar::cover();
            let size = cover.as_ref().map_or(0, |c| c.pixels.len() + c.width as usize);
            if self.cover.as_ref().map(|c| c.0) != Some(size) {
                self.cover = cover.as_ref().and_then(|c| self.canvas.bitmap(c)).map(|b| (size, b));
            }
            let sleeve = rect(card.l + 14., card.t + 14., card.l + 58., card.t + 58.);
            match &self.cover {
                Some((_, bitmap)) => self.canvas.picture(bitmap, sleeve, crate::rules::inner(26., 14.), 1.),
                None => {
                    self.canvas.fill(sleeve, alpha(look.text, 0.12), 9.);
                    self.canvas.icon(0xE8D6, sleeve, 18., second);
                }
            }
            self.canvas.text(&song.title, rect(card.l + 14., card.t + 64., card.r - 12., card.t + 86.), Font::Strong, look.text);
            self.canvas.text(&song.artist, rect(card.l + 14., card.t + 84., card.r - 12., card.t + 104.), Font::Small, second);
            let step = (card.w() - 28.) / 3.;
            for (n, sign) in [0xE892u16, if song.playing { 0xE769 } else { 0xE768 }, 0xE893].into_iter().enumerate() {
                let b = rect(card.l + 14. + n as f32 * step, card.b - 38., card.l + 14. + (n + 1) as f32 * step, card.b - 8.);
                if self.hot == Some(Hit::Media(n)) {
                    self.canvas.fill(b, look.hover, 15.);
                }
                self.canvas.icon(sign, b, if n == 1 { 17. } else { 14. }, look.text);
                self.zones.push((b, Hit::Media(n)));
            }
        }
        y = spots.iter().map(|s| s.b).fold(y, f32::max).max(if song.is_some() { y + 2. * MAC_TILE + gap } else { y }) + gap;

        // ---- the screen and the sound: a name, a thick slider to pull, a round button to their page
        self.group(1);
        let (volume, muted) = (glance.now.volume, glance.now.muted);
        let rows = [(self.bright, "Display", 0xE706u16, Hit::Glow, None, 1usize, 0xE7F4u16), (volume, "Sound", if muted || volume == Some(0) { 0xE74F } else { 0xE767 }, Hit::Slider, Some(Hit::Mute), 0, 0xE7F5)];
        for (now, name, sign, slider, press, page, more) in rows {
            let Some(now) = now else { continue };
            let pill = rect(l, y, r, y + MAC_ROW);
            self.canvas.surface(pill, 26., &look);
            self.canvas.text(name, rect(pill.l + 18., pill.t + 8., pill.r - 70., pill.t + 30.), Font::Strong, look.text);
            let track = rect(pill.l + 16., pill.t + 34., pill.r - 66., pill.t + 56.);
            if slider == Hit::Glow { self.bright_track = (track.l + 22., track.r) } else { self.track = (track.l + 22., track.r) }
            let part = now as f32 / 100.;
            let held = if slider == Hit::Glow { self.bright_held } else { self.held };
            self.canvas.fill(track, alpha(look.text, if held || self.hot == Some(slider) { 0.2 } else { 0.14 }), 11.);
            // The filled part never gets shorter than its round start, where the sign sits.
            let dull = slider == Hit::Slider && muted;
            self.canvas.fill(rect(track.l, track.t, track.l + 22. + (track.w() - 22.) * part, track.b), rgb(0xFFFFFF, if dull { 0.45 } else { 0.94 }), 11.);
            let start = rect(track.l, track.t, track.l + 24., track.b);
            self.canvas.icon(sign, start, 12., rgb(0x1B1B1F, 0.9));
            if let Some(press) = press {
                self.zones.push((start, press));
            }
            self.zones.push((rect(track.l, pill.t + 26., track.r + 6., pill.b), slider));
            let spot = dot(pill.r - 34., pill.t + 45.);
            self.canvas.circle(spot, 17., alpha(look.text, if self.hot == Some(Hit::Page(page)) { 0.28 } else { 0.14 }));
            self.canvas.icon(more, rect(spot.x - 17., spot.y - 17., spot.x + 17., spot.y + 17.), 14., look.text);
            self.zones.push((rect(spot.x - 20., spot.y - 20., spot.x + 20., spot.y + 20.), Hit::Page(page)));
            y += MAC_ROW + gap;
        }
    }

    /// How tall the quick panel of the Mac look is.
    fn mac_tall(&self) -> f32 {
        let song = crate::bar::glance().is_some_and(|g| g.song.is_some());
        let tiles = self.tiles().len();
        let rest = if song { tiles.saturating_sub(2) } else { tiles };
        let rows = if song { 2 } else { 0 } + rest.div_ceil(2);
        let levels = 1 + self.bright.is_some() as usize;
        2. * MAC_EDGE + rows as f32 * (MAC_TILE + MAC_GAP) + levels as f32 * (MAC_ROW + MAC_GAP) - MAC_GAP
    }

    /// The tiles at the top of the quick panel: name, sign, whether it is on (None: nothing to switch), what it says,
    /// what a press on it does, and the page its arrow opens.
    fn tiles(&self) -> Vec<(&'static str, u16, Option<bool>, String, Hit, usize)> {
        let said = |text: &str| crate::words::said(text).to_string();
        let online = crate::bar::glance().is_some_and(|g| g.now.online);
        let mut tiles = Vec::new();
        match self.facts.wifi {
            Some(on) => {
                let name = self.facts.nets.iter().find(|n| n.connected).map(|n| n.name.clone());
                tiles.push(("Wi-Fi", 0xE701, Some(on), name.unwrap_or_else(|| said(if on { "On" } else { "Off" })), Hit::Wifi, 4));
            }
            None => tiles.push(("Network", 0xE839, None, said(if online { "Ethernet" } else { "Not connected" }), Hit::Page(4), 4)),
        }
        if let Some(on) = self.facts.bluetooth {
            tiles.push(("Bluetooth", 0xE702, Some(on), said(if on { "On" } else { "Off" }), Hit::Bluetooth, 3));
        }
        // Night light is Dockt's own: Windows gives no switch for its one. Where nothing works, the tile says so.
        match crate::system::warm_known() {
            Some(on) => tiles.push(("Night light", 0xE708, Some(on), said(if on { "On" } else { "Off" }), Hit::Warm, 2)),
            None => tiles.push(("Night light", 0xE708, None, said("Not available here"), Hit::Page(2), 2)),
        }
        if let Some(mode) = self.power {
            tiles.push(("Power", 0xE7E8, None, said(["Best power efficiency", "Balanced", "Best performance"][mode.min(2)]), Hit::Page(5), 5));
        }
        let settings = crate::settings::Settings::load();
        let says = if settings.tiling { said(&crate::tile::name_of(settings.layout, &crate::tile::own_layouts())) } else { said("Off") };
        tiles.push(("Tiling", 0xF0E2, Some(settings.tiling), says, Hit::Tiling, 6));
        tiles
    }

    /// On one sheet of liquid glass no plate holds a row together, so everything stands on the same lines: the signs of
    /// the sliders under those of the tiles, the arrows under the arrows. How far they move in, at the start and the end.
    fn lines(&self) -> (f32, f32) {
        if self.canvas.drops.get() { (12., 5.) } else { (0., 0.) }
    }

    /// The slider of the brightness: pressed and pulled like the one of the sound. With a page, an arrow at its end
    /// opens that page.
    fn glow(&mut self, l: f32, r: f32, y: f32, now: u32, page: Option<usize>) {
        let look = self.look;
        let second = alpha(look.text, look.text.a * crate::rules::SECOND);
        self.inside.set(true);
        let (lead, tail) = if page.is_some() { self.lines() } else { (0., 0.) };
        self.canvas.icon(0xE706, rect(l + lead, y, l + lead + 36., y + 36.), 16., if lead > 0. { look.text } else { second });
        let end = if page.is_some() { 80. } else { 44. };
        let track = rect(l + if lead > 0. { 56. } else { 50. }, y + 15., r - end, y + 21.);
        self.bright_track = (track.l, track.r);
        let part = now as f32 / 100.;
        self.canvas.slider(track, part, &look, false, self.hot == Some(Hit::Glow), self.bright_held);
        self.canvas.text_in(&now.to_string(), rect(track.r + 4., y, track.r + 40., y + 36.), Font::Strong, look.text, Align::Right, false);
        self.zones.push((rect(track.l - 10., y, track.r + 10., y + 36.), Hit::Glow));
        if let Some(page) = page {
            let arrow = rect(r - 34. - tail, y + 1., r - tail, y + 35.);
            self.plate(arrow, Some(Hit::Page(page)), crate::rules::ROW, false);
            self.canvas.icon(0xE76C, arrow, 11., look.text);
            self.zones.push((arrow, Hit::Page(page)));
        }
        self.inside.set(false);
    }

    /// The sizes the main screen can take, the biggest first.
    fn sizes(&self) -> Vec<(u32, u32)> {
        let mut all: Vec<(u32, u32)> = self.modes.iter().map(|m| (m.0, m.1)).collect();
        all.dedup();
        all
    }

    /// The rates the main screen can run at in its size of now, the quickest first.
    fn rates(&self) -> Vec<u32> {
        let Some(now) = self.mode else { return Vec::new() };
        let mut all: Vec<u32> = self.modes.iter().filter(|m| (m.0, m.1) == (now.0, now.1)).map(|m| m.2).collect();
        all.dedup();
        all
    }

    /// All there is to choose from in a row, in a small menu with what is used now ticked: the sizes of the screen (0), its
    /// rates (1), when the screen goes dark (2) and when the PC sleeps (3).
    fn choices(&self, which: u8) {
        let mut lines: Vec<crate::menu::Line> = Vec::new();
        let mut add = |i: usize, words: String, on: bool| {
            let line = crate::menu::line(100 * (which as usize + 1) + i, 0, &words);
            lines.push(crate::menu::Line { on, ..line });
        };
        match which {
            0 | 1 => {
                let Some(now) = self.mode else { return };
                if which == 0 {
                    self.sizes().iter().enumerate().take(99).filter(|(i, s)| *i < SIZES_SHOWN || **s == (now.0, now.1)).for_each(|(i, s)| add(i, format!("{} \u{00D7} {}", s.0, s.1), *s == (now.0, now.1)));
                } else {
                    self.rates().iter().enumerate().take(99).for_each(|(i, r)| add(i, crate::words::with("{} Hz", &[&r.to_string()]).to_string(), *r == now.2));
                }
            }
            _ => {
                let now = self.idle[which as usize - 2];
                RESTS.iter().enumerate().for_each(|(i, s)| add(i, rest_words(*s), now == Some(*s)));
            }
        }
        crate::menu::show(self.hwnd, WM_MENU, lines, false);
    }

    /// One of them was chosen. A new way of the screen is on trial: kept by a press, else it goes back.
    fn chosen(&mut self, which: usize, i: usize) {
        if which >= 2 {
            if let Some(&time) = RESTS.get(i) {
                self.idle[which - 2] = crate::system::rest(which - 2, Some(time));
                self.redraw();
            }
            return;
        }
        let Some(now) = self.mode else { return };
        let to = if which == 0 {
            let Some(size) = self.sizes().get(i).copied() else { return };
            // The quickest rate of the new size that is not quicker than now, else its quickest.
            let rates: Vec<u32> = self.modes.iter().filter(|m| (m.0, m.1) == size).map(|m| m.2).collect();
            (size.0, size.1, rates.iter().copied().find(|r| *r <= now.2).or(rates.first().copied()).unwrap_or(now.2))
        } else {
            let Some(rate) = self.rates().get(i).copied() else { return };
            (now.0, now.1, rate)
        };
        if to == now {
            return;
        }
        let before = self.trial.map_or(now, |t| t.0);
        if crate::system::set_mode(to, false) {
            let number = self.trial.map_or(1, |t| t.1 + 1);
            self.trial = (to != before).then_some((before, number));
            self.mode = crate::system::mode();
            let window = Win::of(self.hwnd);
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(12));
                window.tell(WM_TRIAL, number);
            });
            self.fit();
        }
    }

    /// The trial of a new way of the screen ends: kept for good, or back to the way before.
    fn settle(&mut self, keep: bool) {
        if let Some((before, _)) = self.trial.take() {
            match (keep, self.mode) {
                (true, Some(now)) => _ = crate::system::set_mode(now, true),
                _ => {
                    crate::system::mode_back();
                    if crate::system::mode() != Some(before) {
                        crate::system::set_mode(before, false);
                    }
                }
            }
            self.mode = crate::system::mode();
            if self.visible() {
                self.fit();
            }
        }
    }

    /// A row with its name, what it stands at, and a press that shows everything it can stand at.
    fn choice(&mut self, row: Rect, name: &str, says: &str, which: Option<u8>) {
        let look = self.look;
        if let Some(which) = which {
            self.plate(row.inset(0., 1.), Some(Hit::Choices(which)), crate::rules::ROW, false);
            self.canvas.icon(0xE70D, rect(row.r - 32., row.t, row.r - 8., row.b), 9., alpha(look.text, look.text.a * crate::rules::SECOND));
            self.zones.push((row, Hit::Choices(which)));
        }
        self.canvas.text(name, rect(row.l + 12., row.t, row.r - 150., row.b), Font::Body, look.text);
        self.canvas.text_in(says, rect(row.r - 170., row.t, row.r - 38., row.b), Font::Strong, look.text, Align::Right, false);
    }

    /// A level to pull, with a sign at its start that can be pressed: the sound or the microphone on their page.
    fn level(&mut self, l: f32, r: f32, y: f32, sign: u16, now: Option<u32>, off: bool, slider: Hit, mute: Hit) {
        let look = self.look;
        let second = alpha(look.text, look.text.a * crate::rules::SECOND);
        let spot = rect(l, y, l + 36., y + 36.);
        if self.hot == Some(mute) {
            self.canvas.fill(spot, look.hover, self.curve());
        }
        self.canvas.icon(sign, spot, 16., if now.is_some() { look.text } else { second });
        self.zones.push((spot, mute));
        let track = rect(l + 50., y + 15., r - 44., y + 21.);
        if slider == Hit::Mic { self.mic_track = (track.l, track.r) } else { self.track = (track.l, track.r) }
        let part = now.unwrap_or(0) as f32 / 100.;
                let held = if slider == Hit::Mic { self.mic_held } else { self.held };
        self.canvas.slider(track, part, &look, off, self.hot == Some(slider), held);
        if let Some(now) = now {
            self.canvas.text_in(&now.to_string(), rect(track.r + 4., y, r, y + 36.), Font::Strong, look.text, Align::Right, false);
        }
        self.zones.push((rect(track.l - 10., y, track.r + 10., y + 36.), slider));
    }

    /// The level of one program follows the mouse.
    fn blend(&mut self, i: usize, x: f32) {
        let (Some(track), Some(whose)) = (self.mix_tracks.get(i).copied(), self.mixes.get(i).map(|m| m.0)) else { return };
        let part = ((x - track.0) / (track.1 - track.0)).clamp(0., 1.);
        crate::system::app_sounds(Some((whose, Some(part), false)));
        if let Some(m) = self.mixes.get_mut(i) {
            (m.2, m.3) = ((part * 100.).round() as u32, false);
        }
        self.redraw();
    }

    /// The level of the microphone follows the mouse.
    fn speak(&mut self, x: f32) {
        let part = ((x - self.mic_track.0) / (self.mic_track.1 - self.mic_track.0)).clamp(0., 1.);
        self.mic = crate::system::mic(Some(part), false);
        self.redraw();
    }

    /// The brightness follows the mouse: the knob at once, the screen as fast as it answers, and the last value
    /// for sure.
    fn glide(&mut self, x: f32) {
        let part = ((x - self.bright_track.0) / (self.bright_track.1 - self.bright_track.0)).clamp(0., 1.);
        self.dim_to((part * 100.).round() as u32);
    }

    fn dim_to(&mut self, to: u32) {
        use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
        static WANT: AtomicU32 = AtomicU32::new(0);
        static BUSY: AtomicBool = AtomicBool::new(false);
        self.bright = Some(to.min(100));
        WANT.store(to.min(100) + 1, Relaxed);
        if !BUSY.swap(true, Relaxed) {
            std::thread::spawn(|| {
                loop {
                    let want = WANT.swap(0, Relaxed);
                    if want == 0 {
                        BUSY.store(false, Relaxed);
                        // One that came in this very moment is not lost.
                        if WANT.load(Relaxed) == 0 || BUSY.swap(true, Relaxed) {
                            break;
                        }
                        continue;
                    }
                    crate::system::brightness(Some(want - 1));
                }
            });
        }
        self.redraw();
    }

    /// How round a row is: not at all in the styles with corners.
    fn curve(&self) -> f32 {
        if self.square { 0. } else { crate::rules::ROW }
    }

    /// A switch, on or off, in the shape of the style.
    fn lever(&self, r: Rect, on: bool) {
        let look = self.look;
        let (at, ink) = (dot(if on { r.r - 10. } else { r.l + 10. }, (r.t + r.b) / 2.), if on { look.on_accent } else { look.text });
        self.canvas.fill(r, if on { look.accent } else { alpha(look.text, 0.18) }, if self.square { 0. } else { 10. });
        if self.square {
            self.canvas.fill(rect(at.x - 6., at.y - 6., at.x + 6., at.y + 6.), ink, 0.);
        } else {
            self.canvas.circle(at, 7., ink);
        }
    }

    /// A small page inside the quick panel: a back arrow and its name, what it sets, and a quiet line that leads on to
    /// the page of Windows for the rest.
    fn small_page(&mut self, whole: Rect) {
        let look = self.look;
        let (l, r) = (PAD, whole.r - PAD);
        let second = alpha(look.text, look.text.a * crate::rules::SECOND);
        let label = alpha(look.text, look.text.a * crate::rules::LABEL);
        let glance = crate::bar::glance().unwrap_or_default();
        let mut y = whole.t + PAD;
        self.piece(rect(l - 8., y - 6., r + 8., whole.b - PAD - 36.));
        self.inside.set(true);
        self.group(0);
        let back = rect(l, y, l + 32., y + 32.);
        self.plate(back, Some(Hit::Back), crate::rules::ROW, false);
        self.canvas.icon(0xE72B, back, 12., look.text);
        self.zones.push((back, Hit::Back));
        let (name, link) = match self.sub {
            1 => ("Sound", "Sound settings"),
            2 => ("Display", "Display settings"),
            3 => ("Bluetooth", "Bluetooth settings"),
            4 => ("Network", "Network settings"),
            6 => ("Layouts", "Tiling settings"),
            7 => ("Focus", "Notification settings"),
            8 => ("Keep awake", "Power settings"),
            9 => ("Timer", "Clock"),
            10 => ("", "Date and time settings"),
            11 => ("Notifications", "Notification settings"),
            12 => ("To do", ""),
            _ => ("Power", "Power settings"),
        };
        self.canvas.text(name, rect(back.r + 10., y, r, y + 32.), Font::Strong, look.text);
        y += 40.;
        self.group(1);
        if matches!(self.sub, 7 | 11) && crate::notes::calmed() {
            // Windows' own holds the cards back too, and only Windows ends it: a press opens its page.
            let row = rect(l, y, r, y + 36.);
            self.plate(row, Some(Hit::Go), crate::rules::ROW, false);
            self.canvas.icon(0xE7ED, rect(row.l + 6., row.t, row.l + 34., row.b), 13., look.accent_text);
            self.canvas.text("Do Not Disturb is on in Windows", rect(row.l + 40., row.t, row.r - 8., row.b), Font::Small, look.text);
            self.zones.push((row, Hit::Go));
            y += 42.;
        }
        match self.sub {
            6 => {
                let settings = crate::settings::Settings::load();
                // The switch stands in the line of the name.
                let spot = rect(r - 42., back.t + 5., r - 2., back.b - 5.);
                let round = if self.square { 0. } else { spot.h() / 2. };
                self.canvas.fill(spot, if settings.tiling { look.accent } else { alpha(look.text, 0.2) }, round);
                let knob = dot(if settings.tiling { spot.r - 11. } else { spot.l + 11. }, (spot.t + spot.b) / 2.);
                let ink = if settings.tiling { look.on_accent } else { look.text };
                if self.square { self.canvas.fill(rect(knob.x - 7., knob.y - 7., knob.x + 7., knob.y + 7.), ink, 0.) } else { self.canvas.circle(knob, 7., ink) }
                self.zones.push((rect(spot.l - 8., back.t, spot.r + 2., back.b), Hit::Tiling));
                // The screens, when there are several: the layout is chosen for the one that is lit, or for all.
                use crate::edit::tiles_page::{mini, stand};
                let (screens, own) = (crate::tile::screens(), crate::tile::own_layouts());
                let plan = |key: u32| if settings.tiling { settings.tile_screens.iter().find(|s| s.0 == key).map_or(Some(settings.layout), |s| s.1) } else { None };
                if screens.len() > 1 {
                    let room = rect(l, y, r, y + 76.);
                    for (i, place) in stand(&screens, room.inset(4., 4.)).into_iter().enumerate() {
                        let place = self.canvas.flip(place);
                        let small = if self.square { 0. } else { 5. };
                        self.canvas.fill(place, alpha(look.text, if self.hot == Some(Hit::Screen(i)) { 0.18 } else { 0.10 }), small);
                        match plan(screens[i].1) {
                            Some(n) => mini(&self.canvas, place.inset(4., 4.), &crate::layout::build(n, crate::layout::shown(n, &own), &own), look.accent, alpha(look.accent, 0.55), self.square),
                            None => self.canvas.text_in("Off", place, Font::Small, second, Align::Center, false),
                        }
                        if self.screen.is_none_or(|s| s == i) {
                            self.canvas.stroke(place.inset(-1.5, -1.5), look.accent_edge, small + 1.5, 2.);
                        }
                        self.zones.push((place, Hit::Screen(i)));
                    }
                    y += 84.;
                }
                let chosen = self.screen.and_then(|s| screens.get(s)).map(|s| s.1);
                let now = match chosen { Some(key) => plan(key), None => settings.tiling.then_some(settings.layout) };
                let shape = screens.iter().find(|s| Some(s.1) == chosen).or(screens.first()).map_or(1.78, |s| (s.2[2] - s.2[0]) / (s.2[3] - s.2[1]).max(1.));
                // Each layout as a small picture of itself, drawn from the same places the windows get.
                let gap = crate::rules::GAP;
                let wide = (r - l - 3. * gap) / 4.;
                let mut cards: Vec<(usize, String)> = crate::layout::ORDER.iter().map(|&i| (i, crate::layout::LAYOUTS[i].to_string())).collect();
                cards.extend(own.iter().map(|o| (crate::layout::OWN + o.id, o.name.clone())));
                for (n, (id, name)) in cards.into_iter().enumerate() {
                    let (cl, ct) = (l + (n % 4) as f32 * (wide + gap), y + (n / 4) as f32 * (76. + gap));
                    let card = rect(cl, ct, cl + wide, ct + 76.);
                    let on = now == Some(id);
                    self.plate(card, Some(Hit::Layout(id)), crate::rules::CARD, false);
                    let (w, h) = { let w = (wide - 16.).min(38. * shape); (w, w / shape) };
                    let (mx, my) = ((card.l + card.r) / 2., card.t + 28.);
                    let tree = crate::layout::build(id, crate::layout::shown(id, &own), &own);
                    let ink = if on { look.accent } else { alpha(look.text, 0.42) };
                    mini(&self.canvas, rect(mx - w / 2., my - h / 2., mx + w / 2., my + h / 2.), &tree, ink, alpha(ink, ink.a * 0.6), self.square);
                    self.canvas.text_in(&name, rect(card.l + 2., card.b - 24., card.r - 2., card.b - 4.), Font::Small, if on { look.text } else { second }, Align::Center, false);
                    self.zones.push((card, Hit::Layout(id)));
                }
            }
            1 => {
                let (outs, ins) = self.sounds.clone().unwrap_or_default();
                // How loud, with a sound to try it; and under the inputs, how much the microphone takes in.
                let (volume, muted) = (glance.now.volume, glance.now.muted);
                self.level(l, r - 70., y, if muted || volume == Some(0) { 0xE74F } else { 0xE767 }, volume, muted, Hit::Slider, Hit::Mute);
                let test = rect(r - 62., y + 3., r, y + 33.);
                self.plate(test, Some(Hit::Test), crate::rules::ROW, false);
                self.canvas.text_in("Test", test, Font::Small, look.text, Align::Center, false);
                self.zones.push((test, Hit::Test));
                y += 44.;
                // Each program that makes sound: its own level, its own mute.
                if !self.mixes.is_empty() {
                    self.canvas.text("Apps", rect(l + 2., y, r, y + 22.), Font::Small, label);
                    y += 22.;
                    self.mix_tracks.clear();
                    for (i, (_, name, now, off)) in self.mixes.clone().into_iter().enumerate() {
                        let spot = rect(l, y, l + 36., y + 36.);
                        if self.hot == Some(Hit::MixOff(i)) {
                            self.canvas.fill(spot, look.hover, self.curve());
                        }
                        self.canvas.icon(if off || now == 0 { 0xE74F } else { 0xE767 }, spot, 14., if off { second } else { look.text });
                        self.zones.push((spot, Hit::MixOff(i)));
                        let split = l + 40. + (r - l - 40.) * 0.38;
                        self.canvas.text(&name, rect(l + 40., y, split - 8., y + 36.), Font::Body, look.text);
                        let track = rect(split, y + 15., r - 44., y + 21.);
                        self.mix_tracks.push((track.l, track.r));
                        let part = now as f32 / 100.;
                        self.canvas.slider(track, part, &look, off, self.hot == Some(Hit::Mix(i)), self.mix_held == Some(i));
                        self.canvas.text_in(&now.to_string(), rect(track.r + 4., y, r, y + 36.), Font::Strong, look.text, Align::Right, false);
                        self.zones.push((rect(track.l - 10., y, track.r + 10., y + 36.), Hit::Mix(i)));
                        y += 36.;
                    }
                    y += 4.;
                }
                for (capture, heading, none, list) in [(false, "Output", "No output devices", outs), (true, "Input", "No input devices", ins)] {
                    self.canvas.text(heading, rect(l + 2., y, r, y + 22.), Font::Small, label);
                    y += 22.;
                    if list.is_empty() {
                        self.canvas.text(none, rect(l + 12., y, r, y + 32.), Font::Body, second);
                        y += 32.;
                    }
                    for (i, (_, name, used)) in list.iter().enumerate() {
                        let row = rect(l, y, r, y + 32.);
                        let hit = if capture { Hit::In(i) } else { Hit::Out(i) };
                        self.plate(row.inset(0., 1.), Some(hit), crate::rules::ROW, false);
                        self.canvas.icon(if capture { 0xE720 } else { 0xE7F5 }, rect(row.l + 4., row.t, row.l + 32., row.b), 13., if *used { look.accent_text } else { second });
                        self.canvas.text(name, rect(row.l + 36., row.t, row.r - 34., row.b), if *used { Font::Strong } else { Font::Body }, look.text);
                        if *used {
                            self.canvas.icon(0xE73E, rect(row.r - 30., row.t, row.r - 4., row.b), 12., look.accent_text);
                        }
                        self.zones.push((row, hit));
                        y += 32.;
                    }
                }
                if let Some((level, off)) = self.mic {
                    self.level(l, r, y, if off { 0xF781 } else { 0xE720 }, Some(level), off, Hit::Mic, Hit::MicOff);
                }
            }
            2 => {
                self.canvas.text("Brightness", rect(l + 2., y, r, y + 22.), Font::Small, label);
                y += 26.;
                match self.bright {
                    Some(now) => self.glow(l, r, y - 4., now, None),
                    None => self.canvas.text("Brightness can't be changed for this display", rect(l + 2., y, r, y + 28.), Font::Body, second),
                }
                y += 44.;
                // The wide colours (HDR), where a screen can show them: on and off right here.
                if let Some(on) = crate::system::hdr(None) {
                    let row = rect(l, y, r, y + 36.);
                    self.plate(row.inset(0., 1.), Some(Hit::Hdr), crate::rules::ROW, false);
                    self.canvas.text("HDR", rect(row.l + 12., row.t, row.r - 70., row.b), Font::Body, look.text);
                    let switch = rect(row.r - 50., row.t + 8., row.r - 10., row.b - 8.);
                    self.lever(switch, on);
                    self.zones.push((row, Hit::Hdr));
                    y += 40.;
                }
                // The night light: on and off right here.
                {
                    let known = crate::system::warm_known();
                    let on = known == Some(true);
                    let row = rect(l, y, r, y + 36.);
                    self.plate(row.inset(0., 1.), Some(Hit::Warm), crate::rules::ROW, false);
                    self.canvas.text("Night light", rect(row.l + 12., row.t, row.r - 70., row.b), Font::Body, look.text);
                    if known.is_none() {
                        self.canvas.text_in("This screen doesn't allow it", rect(row.l + 100., row.t, row.r - 12., row.b), Font::Small, second, Align::Right, false);
                    } else {
                        let switch = rect(row.r - 50., row.t + 8., row.r - 10., row.b - 8.);
                        self.lever(switch, on);
                    }
                    self.zones.push((row, Hit::Warm));
                    y += 40.;
                    if on {
                        // How warm it is: three steps, the chosen one lit.
                        let now = crate::settings::Settings::load().warm;
                        let each = (r - l - 16.) / 3.;
                        for (k, words) in ["Gentle", "Normal", "Strong"].into_iter().enumerate() {
                            let spot = rect(l + k as f32 * (each + 8.), y, l + k as f32 * (each + 8.) + each, y + 30.);
                            let chosen = now == k as u32 + 1;
                            self.plate(spot, Some(Hit::Warmth(k as u32 + 1)), crate::rules::ROW, chosen);
                            self.canvas.text_in(words, spot, Font::Small, if chosen { look.on_accent } else { look.text }, Align::Center, false);
                            self.zones.push((spot, Hit::Warmth(k as u32 + 1)));
                        }
                        y += 38.;
                    }
                }
                // Dark or light, for Windows and for this program together.
                {
                    let on = crate::system::is_dark();
                    let row = rect(l, y, r, y + 36.);
                    self.plate(row.inset(0., 1.), Some(Hit::Darken), crate::rules::ROW, false);
                    self.canvas.text("Dark mode", rect(row.l + 12., row.t, row.r - 70., row.b), Font::Body, look.text);
                    let switch = rect(row.r - 50., row.t + 8., row.r - 10., row.b - 8.);
                    self.lever(switch, on);
                    self.zones.push((row, Hit::Darken));
                    y += 40.;
                }
                // Size and rate of the screen, each with all it can be in a small menu; a new way must be kept, or it goes back.
                if let Some(now) = self.mode {
                    for (which, name, says) in [(0u8, "Resolution", format!("{} \u{00D7} {}", now.0, now.1)), (1, "Refresh rate", crate::words::with("{} Hz", &[&now.2.to_string()]).to_string())] {
                        let many = if which == 0 { self.sizes().len() } else { self.rates().len() };
                        self.choice(rect(l, y, r, y + 36.), name, &says, (many > 1).then_some(which));
                        y += 38.;
                    }
                    if self.trial.is_some() {
                        self.canvas.text("Keep these settings? Reverting in 12 seconds.", rect(l + 12., y, r - 150., y + 36.), Font::Small, second);
                        let keep = rect(r - 142., y + 4., r - 74., y + 32.);
                        self.canvas.fill(keep, look.accent, self.curve());
                        self.canvas.text_in("Keep", keep, Font::Strong, look.on_accent, Align::Center, false);
                        self.zones.push((keep, Hit::Keep));
                        let undo = rect(r - 68., y + 4., r, y + 32.);
                        self.plate(undo, Some(Hit::Undo), crate::rules::ROW, false);
                        self.canvas.text_in("Revert", undo, Font::Small, look.text, Align::Center, false);
                        self.zones.push((undo, Hit::Undo));
                    }
                }
            }
            3 if self.facts.read && self.facts.bluetooth.is_none() => {
                self.canvas.icon(0xE702, rect(l, y, l + 32., y + 34.), 15., second);
                self.canvas.text("No Bluetooth on this PC", rect(l + 38., y, r, y + 34.), Font::Body, look.text);
            }
            3 => {
                // The switch, the paired devices with what they are doing, and the way to pair another.
                let on = self.facts.bluetooth == Some(true);
                let row = rect(l, y, r, y + 36.);
                self.plate(row.inset(0., 1.), Some(Hit::Bluetooth), crate::rules::ROW, false);
                self.canvas.text("Bluetooth", rect(row.l + 12., row.t, row.r - 70., row.b), Font::Body, look.text);
                let switch = rect(row.r - 50., row.t + 8., row.r - 10., row.b - 8.);
                self.lever(switch, on);
                self.zones.push((row, Hit::Bluetooth));
                y += 40.;
                match (&self.blues.clone(), on) {
                    (_, false) => {}
                    (None, _) => self.canvas.text("Searching for devices...", rect(l + 12., y, r, y + 34.), Font::Body, second),
                    (Some(list), _) if list.is_empty() => self.canvas.text("No paired devices", rect(l + 12., y, r, y + 34.), Font::Body, second),
                    (Some(list), _) => {
                        for (i, device) in list.iter().enumerate() {
                            let row = rect(l, y, r, y + 36.);
                            self.canvas.icon(0xE702, rect(row.l + 4., row.t, row.l + 32., row.b), 13., if device.connected { look.accent_text } else { second });
                            self.canvas.text(&device.name, rect(row.l + 36., row.t, row.r - 150., row.b), if device.connected { Font::Strong } else { Font::Body }, look.text);
                            let remove = rect(row.r - 76., row.t + 5., row.r, row.b - 5.);
                            let asked = self.sure == Some(i);
                            if self.hot == Some(Hit::Forget(i)) || asked {
                                self.plate(remove, Some(Hit::Forget(i)), crate::rules::ROW, false);
                                self.canvas.text_in(if asked { "Confirm" } else { "Remove" }, remove, Font::Small, if asked { look.danger } else { look.text }, Align::Center, false);
                            } else {
                                self.canvas.text_in(if device.connected { "Connected" } else { "Paired" }, rect(row.r - 150., row.t, row.r - 6., row.b), Font::Small, look.dim, Align::Right, false);
                            }
                            self.zones.push((row, Hit::Forget(i)));
                            y += 36.;
                        }
                    }
                }
                if on {
                    let add = rect(l, y + 2., r, y + 36.);
                    self.plate(add.inset(0., 1.), Some(Hit::Pair), crate::rules::ROW, false);
                    self.canvas.icon(0xE710, rect(add.l + 4., add.t, add.l + 32., add.b), 12., second);
                    self.canvas.text("Add a device", rect(add.l + 36., add.t, add.r - 8., add.b), Font::Body, look.text);
                    self.zones.push((add, Hit::Pair));
                }
            }
            7 | 8 => {
                // For how long: a press sets it, and what is on says until when.
                let till = if self.sub == 7 { Some(crate::toast::quiet_for()).filter(|_| crate::toast::is_quiet()).map(|t| if t == u64::MAX { 0 } else { t }) } else { crate::bar::awake_till() };
                for n in 0..LENGTHS.len() + 1 {
                    let row = rect(l, y, r, y + 36.);
                    let off = n == LENGTHS.len();
                    let used = match till {
                        None => off,
                        Some(0) => !off && LENGTHS[n] == 0,
                        Some(at) => !off && LENGTHS[n] > 0 && LENGTHS[..n].iter().all(|m| ticks() + m * 60_000 < at) && ticks() + LENGTHS[n] * 60_000 >= at,
                    };
                    self.plate(row, Some(Hit::For(n)), crate::rules::ROW, false);
                    let says = if off { crate::words::said("Off").to_string() } else {
                        match LENGTHS[n] {
                            0 => crate::words::said("Until turned off").to_string(),
                            m if m < 60 => crate::words::count("{} minutes", m as u64),
                            60 => crate::words::said("1 hour").to_string(),
                            m => crate::words::count("{} hours", m as u64 / 60),
                        }
                    };
                    self.canvas.text(&says, rect(row.l + 12., row.t, row.r - 100., row.b), if used { Font::Strong } else { Font::Body }, look.text);
                    if used {
                        self.canvas.icon(0xE73E, rect(row.r - 30., row.t, row.r - 4., row.b), 12., look.accent_text);
                        if let Some(at) = till.filter(|t| *t > 0) {
                            let left = at.saturating_sub(ticks()).div_ceil(60_000);
                            self.canvas.text_in(&crate::words::with("{} min", &[&left.to_string()]), rect(row.r - 110., row.t, row.r - 36., row.b), Font::Small, second, Align::Right, false);
                        }
                    }
                    self.zones.push((row, Hit::For(n)));
                    y += 40.;
                }
            }
            10 => {
                let (year, month, day) = crate::panel::day_of(self.date);
                let names = if crate::words::arabic() { w!("ar-EG") } else { PCWSTR::null() };
                let of = |locale: PCWSTR, shape: PCWSTR| written(year as i32, month as i32, day as i32, locale, shape);
                self.canvas.text(&of(names, w!("dddd d MMMM")), rect(back.r + 10., back.t, r - 72., back.b), Font::Strong, look.text);
                for (n, (by, sign)) in [(-1, glyph::CHEVRON_LEFT), (1, glyph::CHEVRON_RIGHT)].into_iter().enumerate() {
                    let spot = rect(r - 68. + n as f32 * 36., back.t, r - 36. + n as f32 * 36., back.b);
                    self.plate(spot, Some(Hit::Month(by)), 16., false);
                    self.canvas.icon(sign, spot, 11., look.text);
                    self.zones.push((spot, Hit::Month(by)));
                }
                let when = SYSTEMTIME { wYear: year as u16, wMonth: month as u16, wDay: day as u16, ..Default::default() };
                self.canvas.text(&crate::bar::hijri_of(Some(&when)), rect(l + 2., y - 6., r, y + 16.), Font::Small, second);
                y += 24.;
                // The line to write in stays at the top, however many there are.
                let field = rect(l, y, r - 44., y + 36.);
                self.canvas.fill(field, look.plate(), self.curve());
                let entry = self.entry.clone();
                self.field.draw(&self.canvas, &entry, &crate::words::with("{} Call the studio", &[&crate::bar::time_said(870)]), field.inset(12., 0.), Font::Body, &look);
                self.zones.push((field, Hit::Write));
                let put = rect(r - 36., y, r, y + 36.);
                self.plate(put, Some(Hit::Put), 18., !entry.trim().is_empty());
                self.canvas.icon(0xE710, put, 13., if entry.trim().is_empty() { second } else { look.on_accent });
                self.zones.push((put, Hit::Put));
                y += 42.;
                for (line, words) in crate::lists::on_day(&day_name(self.date)) {
                    let row = rect(l, y, r, y + 36.);
                    let hot = matches!(self.hot, Some(Hit::Off(n)) if n == line);
                    self.canvas.fill(row, look.plate(), self.curve());
                    let mut from = l + 12.;
                    let mut says = words.as_str();
                    if let Some((at, rest)) = crate::lists::time_of(&words) {
                        let time = crate::bar::time_said(at);
                        let wide = self.canvas.measure(&time, Font::Strong);
                        self.canvas.text(&time, rect(from, row.t, from + wide + 4., row.b), Font::Strong, look.text);
                        (from, says) = (from + wide + 12., rest);
                    }
                    self.canvas.text(says, rect(from, row.t, r - 34., row.b), Font::Body, look.text);
                    let off = rect(r - 32., y + 4., r - 4., y + 32.);
                    self.canvas.icon(0xE711, off, 9., if hot { look.text } else { second });
                    self.zones.push((off, Hit::Off(line)));
                    y += 38.;
                }
            }
            12 => {
                // What there is to do: a line to write one more, and each with its box.
                let field = rect(l, y, r - 44., y + 36.);
                self.canvas.fill(field, look.plate(), if self.square { 0. } else { crate::rules::ROW });
                let entry = self.entry.clone();
                self.field.draw(&self.canvas, &entry, "Add a task", field.inset(12., 0.), Font::Body, &look);
                self.zones.push((field, Hit::Write));
                let put = rect(r - 36., y, r, y + 36.);
                self.plate(put, Some(Hit::Put), 18., !entry.trim().is_empty());
                self.canvas.icon(0xE710, put, 13., if entry.trim().is_empty() { second } else { look.on_accent });
                self.zones.push((put, Hit::Put));
                y += 42.;
                let all = crate::lists::things();
                if all.is_empty() {
                    self.canvas.text("No tasks", rect(l + 12., y, r, y + 36.), Font::Body, second);
                }
                for thing in &all {
                    let row = rect(l, y, r, y + 36.);
                    self.plate(row, Some(Hit::Task(thing.line)), crate::rules::ROW, false);
                    self.canvas.icon(if thing.done { 0xE73A } else { 0xE739 }, rect(l + 6., y, l + 34., y + 36.), 15., look.accent_text);
                    let since = crate::lists::crossed(&thing.words);
                    self.canvas.crossed(&thing.words, rect(l + 40., y, r - 10., y + 36.), Font::Body, &look, thing.done, since);
                    if thing.done && since < 400 {
                        self.canvas.moving.set(true);
                    }
                    self.zones.push((row, Hit::Task(thing.line)));
                    y += 38.;
                }
                if all.iter().any(|t| t.done) {
                    let wide = self.canvas.measure(&crate::words::said("Clear completed"), Font::Small) + 24.;
                    let clear = rect(r - wide, y + 4., r, y + 34.);
                    self.plate(clear, Some(Hit::Clear), 15., false);
                    self.canvas.text_in("Clear completed", clear, Font::Small, look.text, Align::Center, false);
                    self.zones.push((clear, Hit::Clear));
                }
            }
            11 => {
                let notes = crate::notes::grouped();
                if notes.is_empty() {
                    self.canvas.text("No new notifications", rect(l + 2., y, r, y + 30.), Font::Body, second);
                } else {
                    let clear = rect(r - 82., back.t, r, back.b);
                    self.plate(clear, Some(Hit::Clear), 16., false);
                    self.canvas.text_in("Clear all", clear, Font::Small, look.text, Align::Center, false);
                    self.zones.push((clear, Hit::Clear));
                }
                let keys: Vec<String> = notes.iter().map(|n| format!("shell:AppsFolder\\{}", n.from)).collect();
                let wanted: Vec<String> = keys.iter().filter(|k| k.len() > 16 && !self.pictures.contains_key(*k)).cloned().collect();
                if !wanted.is_empty() {
                    for k in &wanted {
                        self.pictures.insert(k.clone(), Default::default());
                    }
                    crate::tasks::want_icons(Win::of(self.hwnd), WM_ICON, wanted, (28. * self.canvas.scale()).round() as i32);
                }
                for (i, note) in notes.iter().enumerate() {
                    let row = rect(l - 4., y, r + 4., y + 48.);
                    let hot = matches!(self.hot, Some(Hit::Note(n) | Hit::NoteGone(n)) if n == i);
                    self.plate(row, Some(Hit::Note(i)), crate::rules::ROW, false);
                    match self.sign(&keys[i]) {
                        Some(icon) => self.canvas.image(&icon, rect(l + 6., y + 10., l + 34., y + 38.), 1.),
                        None => self.canvas.icon(0xEA8F, rect(l + 6., y + 10., l + 34., y + 38.), 14., second),
                    }
                    let head = if note.title.is_empty() { &note.app } else { &note.title };
                    self.canvas.text(head, rect(l + 44., y + 4., r - 50., y + 25.), Font::Strong, look.text);
                    self.canvas.text(note.body.lines().next().unwrap_or_default(), rect(l + 44., y + 24., r - 8., y + 44.), Font::Small, second);
                    if hot {
                        let end = rect(r - 28., y + 2., r, y + 28.);
                        self.canvas.icon(0xE711, end, 9., look.text);
                        // Before its row: what comes first counts.
                        self.zones.push((end, Hit::NoteGone(i)));
                    } else {
                        self.canvas.text_in(&crate::notes::ago(note.when), rect(r - 60., y + 4., r - 6., y + 25.), Font::Small, look.dim, Align::Right, false);
                    }
                    self.zones.push((row, Hit::Note(i)));
                    y += 50.;
                }
            }
            9 => {
                // The time, large, with a minute less and more beside it; its start; the person's own lengths; the sound.
                let settings = crate::settings::Settings::load();
                let mid = (l + r) / 2.;
                let runs = crate::timer::end();
                let shown = runs.map_or(crate::timer::whole(), |end| end.saturating_sub(ticks())).div_ceil(1000);
                let (says, size) = (crate::timer::said(shown), if shown >= 3600 { 30. } else { 40. });
                let wide = self.canvas.figures_wide(&says) * size;
                if self.timing == 1 {
                    let room = rect(l + 48., y + 2., r - 48., y + 42.);
                    self.canvas.fill(room, look.plate(), if self.square { 0. } else { 12. });
                    self.canvas.stroke(room.inset(0.75, 0.75), look.accent_edge, if self.square { 0. } else { 12. }, 1.5);
                    let entry = self.entry.clone();
                    self.field.draw(&self.canvas, &entry, "10:00", room.inset(12., 0.), Font::Title, &look);
                } else {
                    let mut units = crate::timer::units(shown * 1000).to_vec();
                    if self.canvas.mirrored() {
                        units.reverse();
                    }
                    let each = wide / units.len() as f32;
                    for (n, unit) in units.into_iter().enumerate() {
                        let spot = rect(mid - wide / 2. + n as f32 * each, y, mid - wide / 2. + (n + 1) as f32 * each, y + 44.);
                        if self.hot == Some(Hit::Time(unit)) {
                            self.canvas.fill(spot, look.hover, if self.square { 0. } else { 10. });
                        }
                        self.zones.push((spot, Hit::Time(unit)));
                    }
                    self.canvas.figures(&says, dot(mid, y + 22.), size, look.text);
                }
                for (back, x) in [(true, l), (false, r - 40.)] {
                    let spot = rect(x, y + 2., x + 40., y + 42.);
                    self.plate(spot, Some(Hit::Usual(back)), 20., false);
                    self.canvas.icon(if back { 0xE738 } else { 0xE710 }, spot, 13., look.text);
                    self.zones.push((spot, Hit::Usual(back)));
                }
                y += 54.;
                let start = rect(l, y, r, y + 36.);
                self.plate(start, Some(Hit::Begin), 18., runs.is_none());
                self.canvas.text_in(if runs.is_some() { "Stop" } else { "Start" }, start, Font::Strong, if runs.is_some() { look.text } else { look.on_accent }, Align::Center, false);
                self.zones.push((start, Hit::Begin));
                y += 48.;
                self.canvas.text("Quick timers", rect(l + 2., y, r, y + 20.), Font::Small, label);
                y += 22.;
                let each = (r - l - 3. * 8.) / 4.;
                let quick = crate::timer::quick();
                let slots = (quick.len() + 1).min(crate::timer::QUICKS);
                for n in 0..slots {
                    let (x, top) = (l + (n % 4) as f32 * (each + 8.), y + (n / 4) as f32 * 42.);
                    let spot = rect(x, top, x + each, top + 34.);
                    let Some(long) = quick.get(n) else {
                        self.plate(spot, Some(Hit::Newquick), 17., false);
                        if self.timing == 2 {
                            self.canvas.stroke(spot.inset(0.75, 0.75), look.accent_edge, if self.square { 0. } else { 17. }, 1.5);
                            let entry = self.entry.clone();
                            self.field.draw(&self.canvas, &entry, "15", spot.inset(10., 0.), Font::Body, &look);
                        } else {
                            self.canvas.icon(0xE710, spot, 12., look.text);
                        }
                        self.zones.push((spot, Hit::Newquick));
                        continue;
                    };
                    let (used, off) = (*long == crate::timer::whole(), rect(spot.r - 18., spot.t - 5., spot.r + 4., spot.t + 15.));
                    let hot = matches!(self.hot, Some(Hit::For(h) | Hit::Unquick(h)) if h == n);
                    self.plate(spot, Some(Hit::For(n)), 17., used);
                    self.canvas.text_in(&crate::timer::short(*long), spot, if used { Font::Strong } else { Font::Body }, if used { look.on_accent } else { look.text }, Align::Center, false);
                    if hot {
                        // Under the mouse the button can be taken off.
                        let (at, over) = (dot(spot.r - 7., spot.t + 5.), self.hot == Some(Hit::Unquick(n)));
                        self.canvas.circle(at, 8., if over { look.accent } else { look.text });
                        self.canvas.icon(0xE711, rect(at.x - 8., at.y - 8., at.x + 8., at.y + 8.), 7., if over { look.on_accent } else if look.text.r > 0.5 { rgb(0x202020, 1.) } else { rgb(0xFFFFFF, 1.) });
                        self.zones.push((off, Hit::Unquick(n)));
                    }
                    self.zones.push((spot, Hit::For(n)));
                }
                y += slots.div_ceil(4) as f32 * 42. + 4.;
                self.canvas.text("Sound", rect(l + 2., y, r, y + 20.), Font::Small, label);
                y += 22.;
                for (n, name) in RINGS.into_iter().enumerate() {
                    let x = l + n as f32 * (each + 8.);
                    let spot = rect(x, y, x + each, y + 34.);
                    let used = settings.ring == n as u32;
                    self.plate(spot, Some(Hit::Ring(n as u32)), 17., used);
                    self.canvas.text_in(name, spot, Font::Small, if used { look.on_accent } else { look.text }, Align::Center, false);
                    self.zones.push((spot, Hit::Ring(n as u32)));
                }
            }
            4 => {
                if self.facts.nets.is_empty() && self.facts.wifi == Some(true) && UNSEEN.load(std::sync::atomic::Ordering::Relaxed) {
                    let row = rect(l, y, r, y + 34.);
                    self.plate(row.inset(0., 1.), Some(Hit::Place), crate::rules::ROW, false);
                    self.canvas.icon(0xE707, rect(l, y, l + 32., y + 34.), 15., second);
                    self.canvas.text("Turn on location to see networks", rect(l + 38., y, r - 8., y + 34.), Font::Body, look.text);
                    self.zones.push((row, Hit::Place));
                    y += 38.;
                } else if self.facts.nets.is_empty() {
                    let says = if self.facts.wifi.is_none() && glance.now.online { "Connected via Ethernet" } else if glance.now.online { "Connected" } else if self.facts.wifi == Some(false) { "Wi-Fi is off" } else { "No networks found" };
                    self.canvas.icon(if glance.now.online { 0xE839 } else { 0xF384 }, rect(l, y, l + 32., y + 34.), 15., second);
                    self.canvas.text(says, rect(l + 38., y, r, y + 34.), Font::Body, look.text);
                    y += 38.;
                }
                for (n, net) in self.facts.nets.clone().iter().enumerate() {
                    let row = rect(l, y, r, y + 34.);
                    let asked = self.asking.as_deref() == Some(net.name.as_str());
                    self.plate(row.inset(0., 1.), Some(Hit::Net(n)), crate::rules::ROW, false);
                    self.canvas.icon(0xE701, rect(l + 2., y, l + 30., y + 34.), 14., if net.connected { look.accent_text } else { alpha(look.text, 0.3 + 0.7 * net.strength as f32 / 100.) });
                    self.canvas.text(&net.name, rect(l + 36., y, r - 120., y + 34.), if net.connected { Font::Strong } else { Font::Body }, look.text);
                    // A network Windows knows can be left or forgotten right here, under the mouse.
                    let over = self.hot == Some(Hit::Net(n)) || self.hot == Some(Hit::Drop(n));
                    if over && (net.connected || !net.known.is_empty()) {
                        let drop = rect(r - 96., y + 4., r, y + 30.);
                        self.plate(drop, Some(Hit::Drop(n)), crate::rules::ROW, false);
                        self.canvas.text_in(if net.connected { "Disconnect" } else { "Forget" }, drop, Font::Small, look.text, Align::Center, false);
                        self.zones.push((drop, Hit::Drop(n)));
                    } else {
                        let says = if net.connected { "Connected" } else if asked { self.joining.unwrap_or("") } else if !net.known.is_empty() { "Saved" } else if net.locked { "Secured" } else { "Open" };
                        self.canvas.text_in(says, rect(r - 170., y, r - 6., y + 34.), Font::Small, look.dim, Align::Right, false);
                    }
                    self.zones.push((row, Hit::Net(n)));
                    y += 34.;
                    if asked && self.asks() {
                        // The password is typed right under the network: no other window.
                        let field = rect(l + 36., y + 2., r - 76., y + 32.);
                        self.canvas.fill(field, look.card, self.curve());
                        self.canvas.stroke(field.inset(0.5, 0.5), look.accent_edge, self.curve(), 1.);
                        let dots: String = "\u{2022}".repeat(self.secret.chars().count());
                        self.field.draw(&self.canvas, &dots, "Password", field.inset(10., 0.), Font::Body, &look);
                        self.zones.push((field, Hit::Secret));
                        let join = rect(r - 68., y + 2., r, y + 32.);
                        let ready = self.secret.chars().count() >= 8;
                        self.canvas.fill(join, if ready { look.accent } else { look.line }, self.curve());
                        self.canvas.text_in("Join", join, Font::Strong, if ready { look.on_accent } else { look.dim }, Align::Center, false);
                        self.zones.push((join, Hit::Join));
                        y += 38.;
                    }
                }
            }
            _ => {
                for (m, (name, sign)) in [("Best power efficiency", 0xEC0Au16), ("Balanced", 0xE9E9), ("Best performance", 0xEC4A)].into_iter().enumerate() {
                    let row = rect(l, y, r, y + 36.);
                    let used = self.power == Some(m);
                    self.plate(row.inset(0., 1.), Some(Hit::Mode(m)), crate::rules::ROW, false);
                    self.canvas.icon(sign, rect(row.l + 4., row.t, row.l + 32., row.b), 13., if used { look.accent_text } else { second });
                    self.canvas.text(name, rect(row.l + 36., row.t, row.r - 34., row.b), if used { Font::Strong } else { Font::Body }, look.text);
                    if used {
                        self.canvas.icon(0xE73E, rect(row.r - 30., row.t, row.r - 4., row.b), 12., look.accent_text);
                    }
                    self.zones.push((row, Hit::Mode(m)));
                    y += 36.;
                }
                // When the screen goes dark and the PC sleeps: every time there is, in a small menu.
                for (which, name) in [(0u8, "Turn off the screen after"), (1, "Sleep after")] {
                    let Some(now) = self.idle[which as usize] else { continue };
                    self.choice(rect(l, y + 4., r, y + 40.), name, &rest_words(now), Some(which + 2));
                    y += 38.;
                }
                if let Some(battery) = glance.now.battery {
                    let says = crate::words::with(if glance.now.charging { "Battery {}%, charging" } else { "Battery {}%" }, &[&battery.to_string()]);
                    self.canvas.text(&says, rect(l + 2., y, r, y + 30.), Font::Small, second);
                }
            }
        }
        self.inside.set(false);
        if link.is_empty() {
            return;
        }
        // The quiet way on, at the foot.
        self.group(2);
        let go = rect(l, whole.b - PAD - 30., r, whole.b - PAD + 2.);
        self.plate(go, Some(Hit::Go), crate::rules::ROW, false);
        self.canvas.text(link, rect(go.l + 12., go.t, go.r - 36., go.b), Font::Small, second);
        self.canvas.icon(0xE8A7, rect(go.r - 32., go.t, go.r - 4., go.b), 11., second);
        self.zones.push((go, Hit::Go));
    }

    /// The panel for the day.
    fn day(&mut self, whole: Rect) {
        let look = self.look;
        let (l, r) = (PAD, whole.r - PAD);
        let (p, gap) = (crate::rules::CARD_PAD, crate::rules::GAP);
        let second = alpha(look.text, look.text.a * crate::rules::SECOND);
        let label = alpha(look.text, look.text.a * crate::rules::LABEL);
        let arabic = crate::words::arabic();
        let names = if arabic { w!("ar-EG") } else { PCWSTR::null() };
        let now = unsafe { GetLocalTime() };
        let (year, month, today) = (now.wYear as i32, now.wMonth as i32, now.wDay as i32);
        let mut y = whole.t + PAD;

        // ---- today, in both calendars
        self.group(0);
        // The other calendar: day, month, year. The mark before the year keeps the two numbers from standing
        // together on one side of the month's name, whichever way the line is read.
        let hijri = crate::bar::hijri_of(Some(&SYSTEMTIME { wYear: year as u16, wMonth: month as u16, wDay: today as u16, ..Default::default() }));
        if self.host.is_some() {
            // Within the notch the time and the day stand large right above: only the other calendar is new here. It stands
            // beside the way back.
            self.canvas.text_in(&hijri, rect(l + 90., whole.t + PAD - 44., r - 4., whole.t + PAD - 12.), Font::Small, second, Align::Right, false);
        } else {
            let card = rect(l, y, r, y + TODAY);
            self.plate(card, None, crate::rules::CARD, false);
            let (time, _) = crate::bar::clock_now(false);
            // With a clock of twelve hours, the part after the figures is smaller and quieter, on the same line.
            let (figures, half) = match time.rsplit_once(' ') {
                Some((figures, half)) if !half.chars().any(|c| c.is_ascii_digit()) && figures.chars().any(|c| c.is_ascii_digit()) => (figures, half),
                _ => (time.as_str(), ""),
            };
            let wide = self.canvas.measure(figures, Font::Title);
            self.canvas.text(figures, rect(card.l + p, card.t + p - 4., card.l + p + wide + 2., card.t + p + 34.), Font::Title, look.text);
            if !half.is_empty() {
                // Lower by what the smaller letters are shorter, so both stand on one line.
                self.canvas.text(half, rect(card.l + p + wide + 6., card.t + p + 2., card.r - p, card.t + p + 34.), Font::Small, second);
            }
            self.canvas.text(&written(year, month, today, names, w!("dddd d MMMM yyyy")), rect(card.l + p, card.t + p + 36., card.r - p, card.t + p + 58.), Font::Body, look.text);
            self.canvas.text(&hijri, rect(card.l + p, card.t + p + 58., card.r - p, card.b - p + 2.), Font::Small, second);
            y += TODAY + gap;
        }

        // ---- the month
        self.group(1);
        let (card, week) = (rect(l, y, r, y + self.month_tall()), self.week_tall());
        self.plate(card, None, crate::rules::CARD, false);
        let (cl, cr) = (card.l + p, card.r - p);
        let mut cy = card.t + p;
        let count = year * 12 + month - 1 + self.month;
        let (shown_year, shown_month) = (count.div_euclid(12), count.rem_euclid(12) + 1);
        self.canvas.text(&written(shown_year, shown_month, 1, names, w!("MMMM yyyy")), rect(cl + 4., cy, cr - 80., cy + 30.), Font::Strong, look.text);
        for (n, (by, sign)) in [(-1, glyph::CHEVRON_UP), (1, glyph::CHEVRON_DOWN)].into_iter().enumerate() {
            let b = rect(cr - 64. + n as f32 * 34., cy, cr - 34. + n as f32 * 34., cy + 30.);
            if self.hot == Some(Hit::Month(by)) {
                self.canvas.fill(b, look.hover, if self.square { 0. } else { crate::rules::ROW });
            }
            self.canvas.icon(sign, b, 11., second);
            self.zones.push((b, Hit::Month(by)));
        }
        cy += 34.;
        let cell = (cr - cl) / 7.;
        let days = if arabic { ["ح", "ن", "ث", "ر", "خ", "ج", "س"] } else { ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"] };
        let begins = crate::system::week_begins() as i32;
        for n in 0..7 {
            self.canvas.text_in(days[(n + begins as usize) % 7], rect(cl + n as f32 * cell, cy, cl + (n + 1) as f32 * cell, cy + 22.), Font::Small, label, Align::Center, false);
        }
        cy += 24.;
        self.group(2);
        let (first, length) = month_of(shown_year, shown_month);
        let first = (first - begins).rem_euclid(7);
        let before = (count - 1).div_euclid(12);
        let (_, length_before) = month_of(before, (count - 1).rem_euclid(12) + 1);
        // As many weeks as the month has: a last row of nothing but the next month says nothing. The room below
        // stays, so that nothing jumps from month to month.
        for place in 0..((first + length + 6) / 7) * 7 {
            let day = place - first + 1;
            let c = rect(cl + (place % 7) as f32 * cell, cy + (place / 7) as f32 * week, cl + (place % 7 + 1) as f32 * cell, cy + (place / 7 + 1) as f32 * week);
            if day < 1 || day > length {
                let other = if day < 1 { length_before + day } else { day - length };
                self.canvas.text_in(&other.to_string(), c, Font::Body, alpha(look.text, look.text.a * 0.22), Align::Center, false);
                continue;
            }
            let is_today = self.month == 0 && day == today;
            if is_today {
                let (cx, cy) = ((c.l + c.r) / 2., (c.t + c.b) / 2.);
                let half = (week / 2. - 1.).min(14.);
                if self.square {
                    self.canvas.fill(rect(cx - half, cy - half, cx + half, cy + half), look.accent, 0.);
                } else {
                    self.canvas.circle(dot(cx, cy), half, look.accent);
                }
            }
            self.canvas.text_in(&day.to_string(), c, if is_today { Font::Strong } else { Font::Body }, if is_today { look.on_accent } else { look.text }, Align::Center, false);
        }
        y += self.month_tall() + gap;

        // ---- the notifications that wait
        self.group(4);
        let notes = crate::notes::recent();
        let (body, shown) = self.waiting();
        let card = rect(l, y, r, y + 2. * p + 30. + body);
        self.plate(card, None, crate::rules::CARD, false);
        let (cl, cr) = (card.l + p, card.r - p);
        let mut cy = card.t + p;
        self.canvas.icon(0xEA8F, rect(cl - 4., cy - 2., cl + 16., cy + 22.), 13., second);
        self.canvas.text("Notifications", rect(cl + 20., cy - 2., cr - 90., cy + 22.), Font::Small, second);
        if !notes.is_empty() {
            let b = rect(cr - 76., cy - 2., cr, cy + 22.);
            self.plate(b, Some(Hit::Clear), crate::rules::ROW, false);
            self.canvas.text_in("Clear all", b, Font::Small, look.text, Align::Center, false);
            self.zones.push((b, Hit::Clear));
        }
        cy += 30.;
        if !crate::notes::allowed() {
            // Words on the left, a button on the right that opens the place in Windows where it is allowed.
            let b = rect(cr - 76., cy + 4., cr, cy + 34.);
            self.canvas.text_in("Notifications are turned off for Dockt", rect(cl, cy, b.l - 10., cy + 38.), Font::Small, second, Align::Left, true);
            self.canvas.fill(b, if self.hot == Some(Hit::Allow) { look.selected } else { look.accent }, if self.square { 0. } else { crate::rules::ROW });
            self.canvas.text_in("Allow", b, Font::Small, look.on_accent, Align::Center, false);
            self.zones.push((b, Hit::Allow));
        } else if notes.is_empty() {
            self.canvas.text("No notifications", rect(cl, cy, cr, cy + 24.), Font::Body, second);
        }
        // Each with the sign of its program and how long ago it came; those of one program stand together. A press
        // opens the program; under the mouse a cross takes the one away.
        let notes = crate::notes::grouped();
        let keys: Vec<String> = notes.iter().take(shown).map(|n| format!("shell:AppsFolder\\{}", n.from)).collect();
        let wanted: Vec<String> = keys.iter().filter(|k| k.len() > 16 && !self.pictures.contains_key(*k)).cloned().collect();
        if !wanted.is_empty() {
            for k in &wanted {
                self.pictures.insert(k.clone(), Default::default());
            }
            crate::tasks::want_icons(Win::of(self.hwnd), WM_ICON, wanted, (28. * self.canvas.scale()).round() as i32);
        }
        for (i, note) in notes.iter().take(shown).enumerate() {
            let row = rect(cl - 6., cy, cr + 6., cy + 44.);
            let hot = self.hot == Some(Hit::Note(i)) || self.hot == Some(Hit::NoteGone(i));
            if hot {
                self.canvas.fill(row, look.hover, self.curve());
            }
            let first = i == 0 || notes[i - 1].from != note.from || notes[i - 1].app != note.app;
            if first {
                match self.sign(&keys[i]) {
                    Some(icon) => self.canvas.image(&icon, rect(cl, cy + 8., cl + 28., cy + 36.), 1.),
                    None => self.canvas.icon(0xEA8F, rect(cl, cy + 8., cl + 28., cy + 36.), 14., second),
                }
            }
            let from = if note.app.is_empty() || !first { note.title.clone() } else { format!("{}  \u{00B7}  {}", note.app, note.title) };
            self.canvas.text(&from, rect(cl + 38., cy + 3., cr - 44., cy + 23.), Font::Small, look.text);
            self.canvas.text(&note.body, rect(cl + 38., cy + 21., cr - 8., cy + 41.), Font::Small, second);
            let end = rect(cr - 26., cy + 2., cr + 2., cy + 24.);
            if hot {
                if self.hot == Some(Hit::NoteGone(i)) {
                    self.canvas.fill(end, alpha(look.text, 0.14), 8.);
                }
                self.canvas.icon(0xE711, end, 9., look.text);
                self.zones.push((end, Hit::NoteGone(i)));
            } else {
                self.canvas.text_in(&crate::notes::ago(note.when), rect(cr - 60., cy + 3., cr, cy + 23.), Font::Small, look.dim, Align::Right, false);
            }
            self.zones.push((row, Hit::Note(i)));
            cy += 44.;
        }
    }

    fn at(&self, l: LPARAM) -> (f32, Option<Hit>) {
        let scale = self.canvas.scale();
        let p = dot(self.canvas.flip_x((l.0 & 0xFFFF) as i16 as f32 / scale), (l.0 >> 16 & 0xFFFF) as i16 as f32 / scale);
        // On a page within the notch that is longer than its room, everything lies further up.
        let p = dot(p.x, p.y + self.host.map_or(0., |h| h.push));
        (p.x, self.zones.iter().find(|z| z.0.has(p)).map(|z| z.1))
    }

    fn slide(&mut self, x: f32) {
        let part = ((x - self.track.0) / (self.track.1 - self.track.0)).clamp(0., 1.);
        crate::system::set_volume(part);
        crate::bar::look_again();
        self.redraw();
    }

    fn type_time(&mut self, what: u8) {
        self.entry = if what == 1 { crate::timer::said(crate::timer::whole() / 1000) } else { String::new() };
        self.timing = if what == 2 && crate::timer::quick().len() >= crate::timer::QUICKS { 0 } else { what };
        self.field.end();
        if what == 1 {
            self.field.all();
        }
        self.redraw();
    }

    /// Enter: the time that was typed runs, or is a button from now on. What is no time stays, to be put right.
    fn time_typed(&mut self) {
        match (crate::timer::read(&self.entry), self.timing) {
            (Some(long), 1) => crate::timer::start(long),
            (Some(long), _) => {
                crate::timer::keep(long);
                crate::timer::set(long);
            }
            (None, _) if !self.entry.trim().is_empty() => return,
            _ => {}
        }
        self.timing = 0;
        self.fit();
        crate::notch::changed(false);
        crate::bar::look_again();
        self.redraw();
    }

    fn press(&mut self, hit: Hit) {
        if self.timing > 0 && !matches!(hit, Hit::Time(_) | Hit::Newquick) {
            self.timing = 0;
        }
        match hit {
            Hit::Time(_) => self.type_time(1),
            Hit::Newquick => self.type_time(2),
            Hit::Unquick(n) => {
                crate::timer::unkeep(n);
                self.fit();
                crate::notch::changed(false);
            }
            Hit::Begin => crate::bar::timer(if crate::timer::end().is_some() { None } else { Some(0) }),
            Hit::Town(n) => {
                if let Some(town) = crate::weather::towns().get(n) {
                    let mut settings = crate::settings::Settings::load();
                    settings.town = town.to_string();
                    settings.save();
                    unsafe {
                        if let Ok(bar) = FindWindowW(crate::bar::CLASS, None) {
                            _ = PostMessageW(Some(bar), crate::bar::WM_READ, WPARAM(0), LPARAM(0));
                        }
                    }
                }
            }
            Hit::Mute => {
                crate::system::toggle_mute();
                crate::bar::look_again();
            }
            Hit::Slider => {}
            Hit::Out(i) | Hit::In(i) => {
                let capture = matches!(hit, Hit::In(_));
                let id = self.sounds.as_ref().and_then(|s| if capture { s.1.get(i) } else { s.0.get(i) }).map(|d| d.0.clone());
                if let Some(id) = id {
                    if crate::system::use_sound_device(&id) {
                        self.sounds = Some((crate::system::sound_devices(false), crate::system::sound_devices(true)));
                        crate::bar::look_again();
                    } else {
                        // Windows did not let it be set from here: its own page does it.
                        open("ms-settings:sound", "");
                    }
                }
            }
            Hit::Wifi | Hit::Bluetooth => {
                let (kind, now) = if hit == Hit::Wifi { (RadioKind::WiFi, &mut self.facts.wifi) } else { (RadioKind::Bluetooth, &mut self.facts.bluetooth) };
                if let Some(on) = now {
                    *on = !*on;
                    radio_turn(kind, *on);
                }
            }
            Hit::Net(n) => {
                let Some(net) = self.facts.nets.get(n).cloned() else { return };
                if net.connected {
                    return;
                }
                let window = Win::of(self.hwnd);
                // A field with the password in it is typed on in, not begun anew.
                if self.asking.as_deref() == Some(net.name.as_str()) && self.asks() {
                    return;
                }
                self.secret.clear();
                self.field.end();
                if !net.known.is_empty() {
                    (self.asking, self.joining) = (Some(net.name.clone()), Some("Connecting..."));
                    self.fit();
                    std::thread::spawn(move || {
                        networks(Some(&net.known));
                        comes(window, net.name, true, None);
                    });
                } else if net.company {
                    self.hide();
                    crate::notch::done();
                    open("ms-settings:network-wifi", "");
                } else if net.locked {
                    // Its password is asked for right under it.
                    (self.asking, self.joining) = (Some(net.name.clone()), None);
                    self.fit();
                } else {
                    (self.asking, self.joining) = (Some(net.name.clone()), Some("Connecting..."));
                    wifi_then(window, Wifi::Join(net.name, None, false));
                }
            }
            Hit::Drop(n) => {
                let Some(net) = self.facts.nets.get(n).cloned() else { return };
                wifi_then(Win::of(self.hwnd), if net.connected { Wifi::Leave } else { Wifi::Forget(net.known) });
            }
            Hit::Secret => {}
            Hit::Join => {
                let Some(net) = self.asking.as_ref().and_then(|a| self.facts.nets.iter().find(|n| &n.name == a)).cloned() else { return };
                if self.secret.chars().count() >= 8 {
                    self.joining = Some("Connecting...");
                    wifi_then(Win::of(self.hwnd), Wifi::Join(net.name, Some(std::mem::take(&mut self.secret)), net.newest));
                    self.fit();
                }
            }
            Hit::Page(n) => {
                // The page opens here, in the panel: what is done every day needs no trip to the settings of Windows.
                self.sub = match n { 0 => 1, 1 | 2 => 2, 3 => 3, 4 => 4, 6..=12 => n, _ => 5 };
                if n == 12 {
                    self.entry.clear();
                    self.field.end();
                }
                match self.sub {
                    1 => {
                        self.sounds = Some((crate::system::sound_devices(false), crate::system::sound_devices(true)));
                        self.mic = crate::system::mic(None, false);
                        self.mixes = crate::system::app_sounds(None);
                    }
                    2 => {
                        (self.mode, self.modes) = (crate::system::mode(), crate::system::modes());
                        self.bright = None;
                        let window = self.hwnd.0 as isize;
                        std::thread::spawn(move || bright_back(window, None));
                    }
                    5 => {
                        let window = self.hwnd.0 as isize;
                        std::thread::spawn(move || power_back(window));
                        self.idle = [crate::system::rest(0, None), crate::system::rest(1, None)];
                    }
                    3 => {
                        (self.blues, self.sure) = (None, None);
                        let window = Win::of(self.hwnd);
                        std::thread::spawn(move || window.send(WM_BLUES, 0, blue_devices()));
                    }
                    _ => {}
                }
                self.fit();
            }
            Hit::For(n) => {
                match self.sub {
                    9 => {
                        if let Some(long) = crate::timer::quick().get(n) {
                            crate::timer::set(*long);
                        }
                        crate::notch::changed(false);
                    }
                    sub => match (sub, LENGTHS.get(n)) {
                        (7, None) => crate::toast::quiet(false),
                        (7, Some(0)) => crate::toast::quiet(true),
                        (7, Some(m)) => crate::toast::quiet_until(ticks() + m * 60_000),
                        (_, None) => crate::bar::awake(false),
                        (_, Some(0)) => crate::bar::awake(true),
                        (_, Some(m)) => crate::bar::awake_for(*m),
                    },
                }
            }
            Hit::Usual(back) => {
                crate::timer::step(60, !back);
                crate::notch::changed(false);
            }
            Hit::Ring(kind) => {
                let mut settings = crate::settings::Settings::load();
                settings.ring = kind;
                settings.save();
                crate::system::ring(kind);
            }
            Hit::Back if self.host.is_some() && self.asking.is_none() => self.hide(),
            Hit::Back => {
                (self.sub, self.sounds, self.asking, self.joining, self.timing) = (0, None, None, None, 0);
                self.secret.clear();
                self.fit();
            }
            Hit::Go if self.sub == 6 => {
                self.hide();
                crate::notch::done();
                crate::edit::open_at("Tiling");
            }
            Hit::Go => {
                let page = match self.sub { 1 => "ms-settings:sound", 2 => "ms-settings:display", 3 => "ms-settings:bluetooth", 7 | 11 => "ms-settings:notifications", 10 => "ms-settings:dateandtime", 9 => "ms-clock:", 4 => "ms-settings:network", _ => "ms-settings:powersleep" };
                self.hide();
                crate::notch::done();
                open(page, "");
            }
            Hit::Mode(m) => {
                if crate::system::set_power_mode(m) {
                    self.power = Some(m);
                }
            }
            Hit::Glow => {}
            Hit::Mic | Hit::Mix(_) => {}
            Hit::MixOff(i) => {
                if let Some(whose) = self.mixes.get(i).map(|m| m.0) {
                    crate::system::app_sounds(Some((whose, None, true)));
                    if let Some(m) = self.mixes.get_mut(i) {
                        m.3 = !m.3;
                    }
                }
            }
            Hit::Choices(which) => self.choices(which),
            Hit::Keep => self.settle(true),
            Hit::Undo => self.settle(false),
            Hit::Forget(i) => {
                if self.sure == Some(i) {
                    if let Some(device) = self.blues.as_ref().and_then(|b| b.get(i)).cloned() {
                        let window = Win::of(self.hwnd);
                        std::thread::spawn(move || {
                            blue_forget(device.id);
                            window.send(WM_BLUES, 0, blue_devices());
                        });
                    }
                    self.sure = None;
                } else {
                    self.sure = Some(i);
                }
            }
            Hit::Pair => {
                // The small window of Windows that finds devices near by and pairs them: no settings page.
                self.hide();
                crate::notch::done();
                open("ms-settings-connectabledevices:devicediscovery", "");
            }
            Hit::MicOff => self.mic = crate::system::mic(None, true),
            Hit::Test => crate::system::test_sound(),
            Hit::Hdr => {
                let on = crate::system::hdr(None) == Some(true);
                crate::system::hdr(Some(!on));
                // The night light is made in another way there.
                crate::system::night_again();
            }
            Hit::Warmth(much) => {
                let mut settings = crate::settings::Settings::load();
                settings.warm = much;
                settings.save();
                crate::system::night(true);
            }
            Hit::Darken => {
                // Not what the panel looks like: some styles are dark by day too.
                let dark = !crate::system::is_dark();
                crate::system::darken(dark);
                let mut settings = crate::settings::Settings::load();
                if settings.dark.is_some() {
                    settings.dark = Some(dark);
                    settings.save();
                }
                let theme = settings.theme_of(crate::settings::NOTCH);
                self.look = Look::read(&theme);
                crate::bar::reread();
            }
            Hit::Warm => {
                // What the switch shows afterwards is what the screens took, not the press.
                crate::system::night(crate::system::warm_known() != Some(true));
            }
            Hit::Tiling => {
                tiling(|s| s.tiling = !s.tiling);
                // Pressed on its tile the panel makes way for what the windows do; on its own page it stays.
                if self.sub == 0 {
                    self.hide();
                }
            }
            Hit::Layout(n) => {
                let screen = self.screen.and_then(|i| crate::tile::screens().get(i).map(|s| s.1));
                tiling(|s| {
                    // Pressed again on one screen: that screen is left alone.
                    let same = screen.is_some_and(|key| s.tiling && s.tile_screens.iter().any(|t| *t == (key, Some(n))));
                    s.lay_on(screen, if same { None } else { Some(n) });
                });
            }
            Hit::Screen(i) => self.screen = if self.screen == Some(i) { None } else { Some(i) },
            Hit::Media(n) => crate::bar::media_key(match n { 0 => Key::Previous, 1 => Key::PlayPause, _ => Key::Next }),
            Hit::Month(by) if self.kind == 0 => {
                self.date += by as i64;
                self.fit();
            }
            Hit::Month(by) => self.month += by,
            Hit::Write => {}
            Hit::Place => {
                self.hide();
                crate::notch::done();
                open("ms-settings:privacy-location", "");
            }
            Hit::Put if self.sub == 12 => {
                let words = std::mem::take(&mut self.entry);
                if !words.trim().is_empty() {
                    crate::lists::add(crate::lists::TODO, &words);
                }
                self.field.end();
                self.fit();
                crate::notch::changed(false);
            }
            Hit::Task(line) => {
                crate::lists::cross(line);
                self.fit();
                crate::beat::on(self.hwnd, 1);
                crate::notch::changed(false);
            }
            Hit::Clear if self.sub == 12 => {
                crate::lists::clear_done();
                self.fit();
                crate::notch::changed(false);
            }
            Hit::Put => {
                crate::lists::for_day(&day_name(self.date), &std::mem::take(&mut self.entry));
                self.field.end();
                self.fit();
                crate::notch::changed(false);
            }
            Hit::Off(line) => {
                crate::lists::off_day(line);
                self.fit();
                crate::notch::changed(false);
            }
            Hit::Clear => {
                crate::notes::clear();
                self.fit();
            }
            Hit::Note(i) => {
                // The program of the notification comes to the front.
                if let Some(note) = crate::notes::grouped().get(i).filter(|n| !n.from.is_empty()) {
                    self.hide();
                    crate::notch::done();
                    // As a press on it would do in Windows: the program opens at what it was about.
                    note.answer(note.by, note.launch.clone(), None);
                    crate::notes::remove(note.id);
                }
            }
            Hit::NoteGone(i) => {
                if let Some(note) = crate::notes::grouped().get(i) {
                    crate::notes::remove(note.id);
                    self.fit();
                }
            }
            Hit::Allow => {
                self.hide();
                crate::notch::done();
                open("ms-settings:privacy-notifications", "");
            }
            Hit::App(n) => {
                // In the background: a press brings the program out, as starting it again does for most.
                if let Some(app) = self.listed().get(n).cloned() {
                    // One with a window comes to the front; one in the background is brought out, as starting it
                    // again does for most.
                    let low = app.path.to_lowercase();
                    match crate::tasks::open_windows().into_iter().find(|w| w.3.to_lowercase() == low) {
                        Some(window) => {
                            self.hide();
                            crate::notch::done();
                            crate::tasks::show(window.0);
                        }
                        None if app.opens => {
                            self.hide();
                            crate::notch::done();
                            crate::tray::press(app.ids, app.path, false);
                        }
                        None => {}
                    }
                }
            }
            Hit::End(n) => {
                if let Some(app) = self.listed().get(n).cloned() {
                    if self.ending == app.path {
                        crate::procs::end(&app);
                        self.ending.clear();
                        self.apps.retain(|a| a.path != app.path);
                        self.fit();
                        self.read_apps();
                    } else {
                        self.ending = app.path;
                    }
                }
            }
            Hit::Manager => {
                self.hide();
                crate::notch::done();
                open("taskmgr.exe", "");
            }
        }
        self.redraw();
    }

    fn state(&self) {
        let mut out = format!("took {} (settings {}, look {}, fonts {}, power {}, sized {}, placed {}, glass {}, drawn {})\r\n", self.took, self.steps[4], self.steps[5], self.steps[6], self.steps[7], self.steps[0], self.steps[1], self.steps[2], self.steps[3]);
        out += &format!("visible {}\r\nkind {}\r\nwifi {:?}\r\nbluetooth {:?}\r\nnets {}\r\nmonth {}\r\nsub {}\r\n", self.visible() as u8, self.kind, self.facts.wifi, self.facts.bluetooth, self.facts.nets.len(), self.month, self.sub);
        for (r, hit) in &self.zones {
            out += &format!("zone {:?} {:.0} {:.0}\r\n", hit, self.canvas.flip_x((r.l + r.r) / 2.), (r.t + r.b) / 2.);
        }
        if self.kind == 2 || self.kind == 3 {
            self.listed().iter().enumerate().for_each(|(n, a)| out += &format!("app {n} {} {}\r\n", a.opens as u8, a.name));
        }
        out += &format!("push {:.0}\r\n", self.host.as_ref().map_or(0., |h| h.push));
        _ = std::fs::write(join(&crate::settings::folder(), "sheet.txt"), out);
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
            WM_OPEN => {
                // It may still lie within the notch.
                with(|s| {
                    if s.host.is_some() {
                        s.leave_notch();
                        _ = ShowWindow(hwnd, SW_HIDE);
                    }
                });
                UNDER.store(l.0 as i32, std::sync::atomic::Ordering::Relaxed);
                with(|s| {
                    if s.ghost > 0 {
                        s.show(w.0)
                    } else if s.visible() && s.kind == w.0 {
                        s.hide()
                    } else if IsWindowVisible(hwnd).as_bool() {
                        s.go_on(w.0)
                    } else {
                        s.show(w.0)
                    }
                });
            }
            WM_HAND => {
                with(|s| {
                    if s.host.is_some() {
                        s.leave_notch();
                    }
                    if s.ghost == 0 && IsWindowVisible(hwnd).as_bool() {
                        (s.ghost, s.gone, s.sliding, s.old, s.held) = (ticks(), 0, false, None, false);
                        _ = KillTimer(Some(hwnd), 2);
                        _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE);
                        crate::beat::on(hwnd, 1);
                    }
                });
            }
            WM_ACTIVATE => {
                // The panel stays while the small menu of one of its tiles is up.
                let mut class = [0u16; 32];
                let n = GetClassNameW(HWND(l.0 as *mut _), &mut class) as usize;
                if w.0 & 0xFFFF == 0 && String::from_utf16_lossy(&class[..n]) != "DocktMenu" {
                    with(|s| s.hide());
                }
                if w.0 & 0xFFFF != 0 {
                    _ = SetFocus(Some(hwnd)); // coming to the front can arrive later than it was asked for
                }
            }
            WM_TIMER if w.0 == 1 => {
                if with(|s| s.rise()) == Some(false) {
                    crate::beat::off(hwnd, 1);
                }
            }
            WM_TIMER => {
                with(|s| {
                    if (s.kind == 2 || s.kind == 3) && s.visible() && ticks() - s.apps_at >= 1900 {
                        s.read_apps();
                    }
                    // The radios and the networks are looked at again every few seconds.
                    if ticks() / 1000 % 4 == 0 {
                        gather(Win::of(s.hwnd));
                    }
                    // A song began or ended, a notification came: the panel is as tall as what it holds.
                    s.fit();
                    s.redraw();
                });
            }
            WM_APPS => {
                let apps = take::<Vec<crate::procs::App>>(l);
                with(|s| {
                    s.apps = *apps;
                    let wanted: Vec<String> = s.listed().iter().map(|a| a.path.clone()).filter(|p| !s.pictures.contains_key(p)).collect();
                    for p in &wanted {
                        s.pictures.insert(p.clone(), Picture::default());
                    }
                    crate::tasks::want_icons(Win::of(s.hwnd), WM_ICON, wanted, (32. * s.canvas.scale()).round() as i32);
                    if s.visible() {
                        s.fit();
                    }
                    s.redraw();
                });
            }
            WM_ICON => {
                let picture = take::<Picture>(l);
                with(|s| {
                    s.pictures.insert(picture.key.clone(), *picture);
                    s.redraw();
                });
            }
            WM_TRIAL => {
                with(|s| {
                    if s.trial.is_some_and(|t| t.1 == w.0) {
                        s.settle(false);
                        s.redraw();
                    }
                });
            }
            // For the tests: one of the small pages opens as by a press on its arrow.
            m if m == WM_APP + 99 => {
                with(|s| {
                    s.press(Hit::Page(w.0));
                    s.redraw();
                });
            }
            WM_BLUES => {
                let found = take::<Vec<Blue>>(l);
                with(|s| {
                    s.blues = Some(*found);
                    if s.visible() && s.sub == 3 {
                        s.fit();
                    }
                    s.redraw();
                });
            }
            WM_POWER => {
                with(|s| {
                    let now = (w.0 < 9).then_some(w.0);
                    if s.power != now {
                        let other_room = s.power.is_some() != now.is_some();
                        s.power = now;
                        if other_room && s.visible() {
                            s.fit();
                        }
                        s.redraw();
                    }
                });
            }
            WM_BRIGHT => {
                with(|s| {
                    if s.bright_held {
                        return;
                    }
                    let had = s.bright.is_some();
                    s.bright = (w.0 <= 100).then_some(w.0 as u32);
                    if had != s.bright.is_some() && s.visible() {
                        s.fit();
                    }
                    s.redraw();
                });
            }
            WM_FACTS => {
                let facts = take::<Facts>(l);
                with(|s| {
                    s.facts = *facts;
                    if let Some(asked) = s.asking.clone() {
                        let on = s.facts.nets.iter().any(|n| n.connected && n.name == asked);
                        if on {
                            (s.asking, s.joining) = (None, None);
                            s.secret.clear();
                        } else if w.0 == 1 && s.joining == Some("Connecting...") {
                            // It did not come. The password is asked for once more.
                            s.joining = Some("Couldn't connect");
                        }
                        if s.visible() && s.sub == 4 {
                            s.fit();
                        }
                    }
                    if s.visible() {
                        s.fit();
                    }
                    s.redraw();
                });
            }
            WM_CHAR => {
                with(|s| {
                    if s.kind == 0 && matches!(s.sub, 10 | 12) && w.0 >= 32 {
                        let mut entry = std::mem::take(&mut s.entry);
                        s.field.letter(&mut entry, w.0 as u32);
                        s.entry = entry;
                        return s.redraw();
                    }
                    if s.kind == 0 && s.sub == 9 && w.0 >= 32 {
                        // A figure begins the time by itself.
                        if s.timing == 0 && (48..58).contains(&w.0) {
                            s.type_time(1);
                        }
                        if s.timing > 0 {
                            let mut entry = std::mem::take(&mut s.entry);
                            s.field.letter(&mut entry, w.0 as u32);
                            s.entry = entry;
                        }
                        return s.redraw();
                    }
                    if s.sub == 4 && s.asks() && w.0 >= 32 {
                        let mut secret = std::mem::take(&mut s.secret);
                        s.field.letter(&mut secret, w.0 as u32);
                        s.field.forget();
                        s.secret = secret;
                        s.redraw();
                    }
                });
            }
            WM_KEYDOWN if w.0 as u16 == VK_RETURN.0 && crate::base::repeats() => {}
            WM_KEYDOWN => {
                let key = VIRTUAL_KEY(w.0 as u16);
                with(|s| {
                    let typing = s.sub == 4 && s.asks();
                    if s.kind == 0 && matches!(s.sub, 10 | 12) && key != VK_ESCAPE {
                        if key == VK_RETURN {
                            return s.press(Hit::Put);
                        }
                        // Several lines are several tasks.
                        if s.sub == 12 && key == VK_V && GetKeyState(VK_CONTROL.0 as i32) < 0 && s.entry.is_empty() && crate::lists::add_pasted() {
                            return s.press(Hit::Put);
                        }
                        let mut entry = std::mem::take(&mut s.entry);
                        s.field.key(&mut entry, key);
                        s.entry = entry;
                        return s.redraw();
                    }
                    if s.kind == 0 && s.sub == 9 {
                        match key {
                            VK_ESCAPE if s.timing > 0 => {
                                s.timing = 0;
                                return s.redraw();
                            }
                            VK_RETURN if s.timing > 0 => return s.time_typed(),
                            VK_RETURN => return s.press(Hit::Begin),
                            _ if s.timing > 0 => {
                                let mut entry = std::mem::take(&mut s.entry);
                                s.field.key(&mut entry, key);
                                s.entry = entry;
                            }
                            VK_UP | VK_DOWN => return s.press(Hit::Usual(key == VK_DOWN)),
                            _ => {}
                        }
                        if s.timing > 0 || !matches!(key, VK_ESCAPE | VK_BACK) {
                            return s.redraw();
                        }
                    }
                    if s.host.is_some() && key == VK_BACK && !typing {
                        return s.hide();
                    }
                    if key == VK_ESCAPE {
                        // Esc goes one step back: out of a password first, then a small page, then the panel.
                        if typing {
                            s.asking = None;
                            s.secret.clear();
                            s.fit();
                        } else if s.sub > 0 {
                            s.press(Hit::Back)
                        } else {
                            s.hide()
                        }
                    } else if typing && key == VK_RETURN {
                        s.press(Hit::Join);
                    } else if typing && !(key == VK_C || key == VK_X) {
                        // Everything but copying: a password does not leave its field.
                        let mut secret = std::mem::take(&mut s.secret);
                        s.field.key(&mut secret, key);
                        s.field.forget();
                        s.secret = secret;
                        s.redraw();
                    } else if s.kind == 0 && matches!(key, VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN) {
                        // The arrow keys move the slider: the brightness on its page or under the mouse, else the sound.
                        let up = matches!(key, VK_RIGHT | VK_UP) != (crate::words::arabic() && matches!(key, VK_LEFT | VK_RIGHT));
                        if let Some(now) = s.bright.filter(|_| s.sub == 2 || s.hot == Some(Hit::Glow)) {
                            s.dim_to((now as i32 + if up { 5 } else { -5 }).clamp(0, 100) as u32);
                        } else if let Some(v) = crate::bar::glance().and_then(|g| g.now.volume) {
                            crate::system::set_volume((v as f32 + if up { 2. } else { -2. }) / 100.);
                            crate::bar::look_again();
                        }
                        s.redraw();
                    }
                });
            }
            WM_LBUTTONDOWN => {
                with(|s| {
                    let (x, hit) = s.at(l);
                    s.down = hit;
                    let on = s.zones.iter().find(|z| Some(z.1) == hit && !matches!(z.1, Hit::Slider | Hit::Glow | Hit::Mic | Hit::Mix(_))).map(|z| z.0);
                    s.canvas.touch(l, on, crate::rules::CARD);
                    if hit == Some(Hit::Slider) {
                        s.held = true;
                        SetCapture(hwnd);
                        s.slide(x);
                    } else if hit == Some(Hit::Glow) {
                        s.bright_held = true;
                        SetCapture(hwnd);
                        s.glide(x);
                    } else if hit == Some(Hit::Mic) {
                        s.mic_held = true;
                        SetCapture(hwnd);
                        s.speak(x);
                    } else if let Some(Hit::Mix(i)) = hit {
                        s.mix_held = Some(i);
                        SetCapture(hwnd);
                        s.blend(i, x);
                    }
                });
            }
            WM_MOUSEMOVE => {
                with(|s| {
                    let (x, hit) = s.at(l);
                    if s.held {
                        s.slide(x);
                    } else if s.bright_held {
                        s.glide(x);
                    } else if s.mic_held {
                        s.speak(x);
                    } else if let Some(i) = s.mix_held {
                        s.blend(i, x);
                    } else if hit != s.hot {
                        if !matches!(hit, Some(Hit::End(_))) {
                            s.ending.clear();
                        }
                        s.hot = hit;
                        leaves(hwnd);
                        s.redraw();
                    }
                });
            }
            WM_MOUSELEAVE => {
                with(|s| {
                    if s.hot.take().is_some() {
                        s.redraw();
                    }
                });
            }
            WM_RBUTTONUP if with(|s| matches!(s.at(l).1, Some(Hit::App(_)))) == Some(true) => {
                // The program's own menu, as its sign by Windows' clock has it.
                with(|s| {
                    if let Some(Hit::App(n)) = s.at(l).1
                        && let Some(app) = s.listed().get(n).cloned().filter(|a| a.opens)
                    {
                        s.hide();
                        crate::notch::done();
                        crate::tray::press(app.ids, app.path, true);
                    }
                });
            }
            WM_RBUTTONUP => {
                // A right press on Wi-Fi, Bluetooth, the sound or a network: the way to its settings in Windows.
                let lines = with(|s| match s.at(l).1 {
                    Some(Hit::Wifi) => vec![crate::menu::line(1, 0xE701, "Wi-Fi settings")],
                    Some(Hit::Bluetooth) => vec![crate::menu::line(2, 0xE702, "Bluetooth settings")],
                    Some(Hit::Mute | Hit::Slider) => vec![crate::menu::line(3, 0xE767, "Sound settings"), crate::menu::line(4, 0xE9E9, "Volume mixer")],
                    Some(Hit::Net(_)) => vec![crate::menu::line(1, 0xE701, "Wi-Fi settings"), crate::menu::line(5, 0xE774, "Network settings")],
                    _ => Vec::new(),
                })
                .unwrap_or_default();
                if !lines.is_empty() {
                    crate::menu::show(hwnd, WM_MENU, lines, false);
                }
            }
            WM_MENU if w.0 >= 100 => {
                with(|s| s.chosen(w.0 / 100 - 1, w.0 % 100));
                _ = SetForegroundWindow(hwnd);
            }
            WM_MENU => {
                let page = match w.0 {
                    1 => "ms-settings:network-wifi",
                    2 => "ms-settings:bluetooth",
                    3 => "ms-settings:sound",
                    4 => "ms-settings:apps-volume",
                    _ => "ms-settings:network",
                };
                open(page, "");
                with(|s| s.hide());
            }
            WM_CAPTURECHANGED => _ = with(|s| (s.held, s.bright_held, s.mic_held, s.mix_held) = (false, false, false, None)),
            WM_LBUTTONUP => {
                with(|s| {
                    s.canvas.let_go();
                    let down = s.down.take();
                    if s.held || s.bright_held || s.mic_held || s.mix_held.is_some() {
                        (s.held, s.bright_held, s.mic_held, s.mix_held) = (false, false, false, None);
                        _ = ReleaseCapture();
                        s.redraw();
                    } else if let Some(hit) = s.at(l).1.filter(|h| down == Some(*h)) {
                        s.press(hit);
                    }
                });
            }
            WM_MOUSEWHEEL => {
                with(|s| {
                    let (by, turned) = (rolled(w), clicks(w));
                    let need = s.needed();
                    let scale = s.canvas.scale();
                    // Over the time of the timer the wheel turns that part of it.
                    if let Some(Hit::Time(unit)) = s.hot.filter(|_| s.sub == 9 && s.timing == 0) {
                        (0..turned.abs()).for_each(|_| crate::timer::step(unit, turned > 0));
                        crate::notch::changed(false);
                        return s.redraw();
                    }
                    if let Some(h) = s.host.as_mut().filter(|h| need > (h.at.bottom - h.at.top) as f32 / scale + 1.) {
                        h.push = (h.push - 48. * by).between(0., need - (h.at.bottom - h.at.top) as f32 / scale);
                    } else if s.kind == 1 {
                        s.month -= turned;
                    } else if s.kind >= 2 || turned == 0 {
                    } else if let Some(now) = s.bright.filter(|_| s.sub == 2 || s.hot == Some(Hit::Glow)) {
                        s.dim_to((now as i32 + 5 * turned).clamp(0, 100) as u32);
                    } else if let Some(v) = crate::bar::glance().and_then(|g| g.now.volume) {
                        crate::system::set_volume((v as f32 + 2. * turned as f32) / 100.);
                        crate::bar::look_again();
                    }
                    s.redraw();
                });
            }
            WM_STATE => {
                with(|s| s.state());
            }
            _ => return crate::speak::other(hwnd, message, w, l),
        }
        LRESULT(0)
    }
}

/// Makes the hidden window. On the thread that handles the messages.
pub fn start() {
    unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let class = WNDCLASSW { lpfnWndProc: Some(handle), hInstance: instance.into(), lpszClassName: CLASS, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() };
        RegisterClassW(&class);
        let style = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP;
        let Ok(hwnd) = CreateWindowExW(style, CLASS, &h(crate::NAME), WS_POPUP, 0, 0, 100, 100, None, None, Some(instance.into()), None) else { return };
        let theme = Settings::load().theme_of(crate::settings::NOTCH);
        let Ok(canvas) = Canvas::new(hwnd, &theme) else { return };
        let sheet = Sheet { screen: None, host: None, took: 0, steps: [0; 8], hwnd, canvas, look: Look::read(&theme), square: false, mac: false, cover: None, kind: 0, apps: Vec::new(), apps_at: 0, pictures: Default::default(), icons: Default::default(), ending: String::new(), facts: Facts::default(), zones: Vec::new(), hot: None, held: false, inside: std::cell::Cell::new(false), sub: 0, bright: None, power: None, bright_held: false, down: None, bright_track: (0., 1.), mic: None, blues: None, sure: None, mode: None, modes: Vec::new(), trial: None, idle: [None; 2], asking: None, secret: String::new(), date: 0, entry: String::new(), timing: 0, field: Default::default(), joining: None, mic_held: false, mixes: Vec::new(), mix_held: None, mix_tracks: Vec::new(), mic_track: (0., 1.), sounds: None, track: (0., 1.), month: 0, born: 0, gone: 0, rest: (0, 0), top: true, tall: 330., aim: 330., stepped: 0, sliding: false, at_x: 0., speed: (0., 0.), fresh: 0, old: None, off: 0., ghost: 0 };
        THE.with(|s| *s.borrow_mut() = Some(sheet));
        // Known before the first opening, so that the panel has its full shape at once.
        let window = hwnd.0 as isize;
        std::thread::spawn(move || power_back(window));
    }
}

/// The place on the screen under which the panel opens: the middle of the pill that was pressed. 0: at the bar's end.
static UNDER: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

/// Opens the panel for the PC (0) or for the day (1), or closes it when it is the one that is open.
/// The panel's window while it is there and in its own place.
pub fn shown() -> Option<HWND> {
    unsafe { FindWindowW(CLASS, None).ok().filter(|w| IsWindowVisible(*w).as_bool()) }
}

/// From this number on, a page within the notch is one of the panels themselves: 3 the PC, 4 the screen time, 5 the sky.
pub const LARGE: usize = 100;

/// One of the panels, asked for by a key or by Start: within the notch where there is one.
pub fn ask(kind: usize) {
    if !crate::notch::called(kind) {
        toggle(kind);
    }
}

/// Whether a page lies within the notch now.
static WITHIN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Which page is open, for the checks.
pub fn on_now() -> Option<(usize, u32)> {
    with(|s| s.visible().then_some((s.kind, s.sub as u32))).flatten()
}

pub fn within() -> bool {
    WITHIN.load(std::sync::atomic::Ordering::Relaxed)
}

/// Opens a small page within the notch: `at` is the part of the screen it may have, `from` the control it comes out of.
pub fn inside(page: usize, from: RECT, at: RECT) {
    with(|s| s.inside(page, from, at));
}

/// On the page of the timer: the time is typed right away, or one more button.
pub fn type_time(new: bool) {
    with(|s| if s.sub == 9 { s.type_time(if new { 2 } else { 1 }) });
}

/// A day so many days from now, as people write it: "3 Jan", and its name: "Sun".
pub fn date_said(days: i64) -> String {
    day_as(days, w!("d MMM"))
}
pub fn day_said(days: i64) -> String {
    day_as(days, w!("ddd"))
}
fn day_as(days: i64, shape: PCWSTR) -> String {
    let now = unsafe { GetLocalTime() };
    let (y, m, d) = crate::usage::date(crate::usage::number(now.wYear as i64, now.wMonth as i64, now.wDay as i64) + days);
    written(y, m, d, if crate::words::arabic() { w!("ar-EG") } else { PCWSTR::null() }, shape)
}

/// Which day the page of a day is about.
pub fn of_day(day: i64) {
    with(|s| {
        s.date = day;
        s.entry.clear();
        s.field.end();
    });
}

/// Escape was pressed while another program has the keyboard: the page goes too. True: there was one.
pub fn escape() -> bool {
    with(|s| {
        // Also while it is still on its way back: one press is one step.
        let there = s.host.is_some();
        if there && s.gone == 0 && unsafe { GetForegroundWindow() } != s.hwnd {
            s.hide();
        }
        there
    }) == Some(true)
}

/// The notch closes: its page goes with it, at once.
pub fn leave() {
    with(|s| {
        if s.host.is_some() {
            s.hide();
        }
    });
}

pub fn toggle_at(kind: usize, x: isize) {
    TAKES.store(crate::panel::shown().is_some(), std::sync::atomic::Ordering::Relaxed);
    if crate::panel::shown().is_some() {
        crate::panel::keep();
    }
    crate::panel::fold();
    unsafe {
        if let Ok(window) = FindWindowW(CLASS, None) {
            _ = PostMessageW(Some(window), WM_OPEN, WPARAM(kind), LPARAM(x));
        }
    }
}

pub fn toggle(kind: usize) {
    crate::panel::fold();
    unsafe {
        if let Ok(window) = FindWindowW(CLASS, None) {
            _ = PostMessageW(Some(window), WM_OPEN, WPARAM(kind), LPARAM(0));
        }
    }
}

/// Asks the screen how bright it is, or sets it, away from the drawing, and tells the panel what came of it.
/// Changes the tiling in the settings and tells the bar, which sends the windows on their way.
pub fn tiling(change: impl FnOnce(&mut crate::settings::Settings)) {
    let mut settings = crate::settings::Settings::load();
    change(&mut settings);
    settings.save();
    unsafe {
        if let Ok(bar) = FindWindowW(crate::bar::CLASS, None) {
            _ = PostMessageW(Some(bar), crate::bar::WM_READ, WPARAM(0), LPARAM(0));
        }
    }
}

fn power_back(window: isize) {
    let now = crate::system::power_mode().unwrap_or(9);
    unsafe { _ = PostMessageW(Some(HWND(window as *mut _)), WM_POWER, WPARAM(now), LPARAM(0)) };
}

fn bright_back(window: isize, set: Option<u32>) {
    let now = crate::system::brightness(set).map_or(1000, |b| b as usize);
    unsafe { _ = PostMessageW(Some(HWND(window as *mut _)), WM_BRIGHT, WPARAM(now), LPARAM(0)) };
}
