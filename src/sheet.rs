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
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

pub const CLASS: PCWSTR = w!("DocktSheet");
const WM_OPEN: u32 = WM_APP + 80;
const WM_FACTS: u32 = WM_APP + 81;
/// Writes what the panel shows into `sheet.txt`, for the tests.
pub const WM_STATE: u32 = WM_APP + 82;

const WIDE: f32 = 380.;
const PAD: f32 = 16.;

#[derive(Clone, Default, Debug)]
struct Net {
    name: String,
    /// Parts of a hundred.
    strength: u32,
    locked: bool,
    /// Windows knows its password already, by this name.
    known: String,
    connected: bool,
}

/// What takes a moment to find out, read away from the window.
#[derive(Clone, Default, Debug)]
struct Facts {
    /// None: this PC has no such radio.
    wifi: Option<bool>,
    bluetooth: Option<bool>,
    nets: Vec<Net>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Hit {
    Mute,
    Slider,
    Wifi,
    Bluetooth,
    Net(usize),
    Page(usize),
    Media(usize),
    Month(i32),
    Clear,
    Allow,
}

const PAGES: [(&str, u16, &str); 6] = [
    ("Sound", 0xE767, "ms-settings:sound"),
    ("Display", 0xE7F4, "ms-settings:display"),
    ("Night light", 0xE708, "ms-settings:nightlight"),
    ("Bluetooth", 0xE702, "ms-settings:bluetooth"),
    ("Network", 0xE774, "ms-settings:network"),
    ("Power", 0xE7E8, "ms-settings:powersleep"),
];

struct Sheet {
    hwnd: HWND,
    canvas: Canvas,
    look: Look,
    square: bool,
    /// 0: the PC. 1: the day.
    kind: usize,
    facts: Facts,
    zones: Vec<(Rect, Hit)>,
    hot: Option<Hit>,
    /// The slider is held, and where its track is.
    held: bool,
    track: (f32, f32),
    /// Which month is shown, counted from this one.
    month: i32,
    born: u64,
    gone: u64,
    rest: (i32, i32),
    top: bool,
    tall: f32,
}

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

/// The Wi-Fi networks in reach, the one in use first, then the strongest. With `join`, asks Windows to go onto the
/// network it knows by that name instead.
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
                    if WlanGetAvailableNetworkList(wlan, &card, 0, None, &mut list) == 0 && !list.is_null() {
                        for n in std::slice::from_raw_parts((*list).Network.as_ptr(), (*list).dwNumberOfItems as usize) {
                            let name = String::from_utf8_lossy(&n.dot11Ssid.ucSSID[..(n.dot11Ssid.uSSIDLength as usize).min(32)]).into_owned();
                            if name.is_empty() {
                                continue;
                            }
                            let net = Net { name, strength: n.wlanSignalQuality, locked: n.bSecurityEnabled.as_bool(), known: text(&n.strProfileName), connected: n.dwFlags & 1 != 0 };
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
    found.sort_by_key(|n| (!n.connected, std::cmp::Reverse(n.strength)));
    found.truncate(5);
    found
}

fn gather(window: Win) {
    std::thread::spawn(move || {
        let _com = Com::start();
        let (wifi, bluetooth) = radios();
        window.send(WM_FACTS, 0, Facts { wifi, bluetooth, nets: networks(None) });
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

fn written(year: i32, month: i32, day: i32, locale: PCWSTR, shape: PCWSTR) -> String {
    let when = SYSTEMTIME { wYear: year as u16, wMonth: month as u16, wDay: day as u16, ..Default::default() };
    let mut out = [0u16; 96];
    unsafe { GetDateFormatEx(locale, ENUM_DATE_FORMATS_FLAGS(0), Some(&when), shape, Some(&mut out), None) };
    text(&out)
}

impl Sheet {
    fn redraw(&self) {
        unsafe { _ = InvalidateRect(Some(self.hwnd), None, false) }
    }

    fn visible(&self) -> bool {
        self.gone == 0 && unsafe { IsWindowVisible(self.hwnd).as_bool() }
    }

    fn risen(&self) -> f32 {
        if self.gone > 0 { 1. - crate::rules::ease((ticks() - self.gone) as f32 / crate::rules::LEAVE) } else { crate::rules::ease((ticks() - self.born) as f32 / (crate::rules::GROW + crate::rules::CONTENT)) }
    }

    /// One step of coming out of the bar or going back into it. False: nothing moves any more.
    fn rise(&mut self) -> bool {
        let risen = self.risen();
        if self.gone > 0 && risen <= 0. {
            self.gone = 0;
            unsafe { _ = ShowWindow(self.hwnd, SW_HIDE) }
            return false;
        }
        let far = ((1. - risen) * 22. * self.canvas.scale()) as i32;
        unsafe { _ = SetWindowPos(self.hwnd, None, self.rest.0, self.rest.1 + if self.top { -far } else { far }, 0, 0, SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER) };
        self.redraw();
        // The beat goes on until the last part has arrived.
        self.gone > 0 || risen < 1. || ((ticks() - self.born) as f32) < crate::rules::GROW / 2. + 7. * crate::rules::AFTER + crate::rules::CONTENT
    }

    fn show(&mut self, kind: usize) {
        let settings = Settings::load();
        let theme = settings.theme();
        self.look = Look::read(&theme);
        self.square = theme.style == Style::Kashkool;
        _ = self.canvas.set_fonts(&theme);
        (self.kind, self.month, self.hot, self.held) = (kind, 0, None, false);
        (self.born, self.gone, self.top) = (ticks(), 0, settings.top);
        self.tall = if kind == 0 { 470. } else { 590. };
        self.place();
        gather(Win::of(self.hwnd));
        unsafe {
            self.rise();
            _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            crate::beat::on(self.hwnd, 1);
            SetTimer(Some(self.hwnd), 2, 1000, None);
            self.paint();
            if !SetForegroundWindow(self.hwnd).as_bool() || GetForegroundWindow() != self.hwnd {
                let front = GetWindowThreadProcessId(GetForegroundWindow(), None);
                let own = GetCurrentThreadId();
                _ = AttachThreadInput(own, front, true);
                _ = BringWindowToTop(self.hwnd);
                _ = SetForegroundWindow(self.hwnd);
                _ = AttachThreadInput(own, front, false);
            }
            _ = SetFocus(Some(self.hwnd));
        }
    }

    /// Under the end of the bar where the clock is, or above it when the bar is at the bottom.
    fn place(&mut self) {
        unsafe {
            let scale = self.canvas.scale();
            let mut area = RECT::default();
            _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut area as *mut _ as *mut _), Default::default());
            let gap = (8. * scale) as i32;
            let (w, h) = ((WIDE * scale) as i32, ((self.tall * scale) as i32).min(area.bottom - area.top - 2 * gap));
            let x = if crate::words::arabic() { area.left + gap } else { area.right - gap - w };
            self.rest = (x, if self.top { area.top + gap } else { area.bottom - gap - h });
            _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), self.rest.0, self.rest.1, w, h, SWP_NOACTIVATE);
            self.canvas.resize();
        }
    }

    fn hide(&mut self) {
        if self.gone == 0 && unsafe { IsWindowVisible(self.hwnd).as_bool() } {
            self.gone = ticks();
            self.held = false;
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
        if self.gone > 0 {
            self.canvas.part(1., 0.);
        } else {
            self.canvas.part(crate::rules::content(ticks() - self.born, place), 6.);
        }
    }

    fn plate(&self, r: Rect, hit: Option<Hit>, round: f32, on: bool) {
        let look = self.look;
        let hot = hit.is_some() && self.hot == hit;
        let colour = if on { look.accent } else if hot { look.hover } else { alpha(look.text, 0.06) };
        self.canvas.fill(r, colour, if self.square { 0. } else { round });
        if self.square {
            self.canvas.stroke(r, look.line, 0., 1.);
        }
    }

    fn paint(&mut self) {
        self.canvas.grow_from(self.risen(), self.top);
        if !self.canvas.begin(rgb(0, 0.)) {
            return;
        }
        self.canvas.lost.set(false);
        let mut client = RECT::default();
        unsafe { _ = GetClientRect(self.hwnd, &mut client) }
        let scale = self.canvas.scale();
        let whole = rect(0., 0., client.right as f32 / scale, client.bottom as f32 / scale);
        self.canvas.mirror(crate::words::arabic(), whole.r);
        let look = self.look;
        let round = if self.square { 0. } else { crate::rules::PANEL };
        self.canvas.veil(self.risen());
        self.canvas.surface(whole, round, &look);
        self.zones.clear();
        if self.kind == 0 { self.pc(whole) } else { self.day(whole) }
        self.canvas.part(1., 0.);
        self.canvas.end();
    }

    /// The panel for the PC.
    fn pc(&mut self, whole: Rect) {
        let look = self.look;
        let (l, r) = (PAD, whole.r - PAD);
        let glance = crate::bar::glance().unwrap_or_default();
        let mut y = PAD;

        // ---- Wi-Fi and Bluetooth
        self.group(0);
        let half = (r - l - crate::rules::GAP) / 2.;
        for (n, (name, sign, state, hit)) in [("Wi-Fi", 0xE701u16, self.facts.wifi, Hit::Wifi), ("Bluetooth", 0xE702, self.facts.bluetooth, Hit::Bluetooth)].into_iter().enumerate() {
            let tile = rect(l + n as f32 * (half + crate::rules::GAP), y, l + n as f32 * (half + crate::rules::GAP) + half, y + 64.);
            let on = state == Some(true);
            self.plate(tile, Some(hit), crate::rules::CARD, on);
            let ink = if on { look.on_accent } else { look.text };
            let says = match state {
                None => "Not on this PC",
                Some(true) => "On",
                Some(false) => "Off",
            };
            // A small label with its sign at the top, and under it what it says.
            let pad = crate::rules::CARD_PAD;
            self.canvas.icon(sign, rect(tile.l + pad - 4., tile.t + 8., tile.l + pad + 16., tile.t + 30.), 13., if on { look.on_accent } else { look.dim });
            self.canvas.text(name, rect(tile.l + pad + 20., tile.t + 8., tile.r - 8., tile.t + 30.), Font::Small, if on { look.on_accent } else { look.dim });
            self.canvas.text(says, rect(tile.l + pad, tile.t + 30., tile.r - 8., tile.b - 8.), Font::Strong, ink);
            if state.is_some() {
                self.zones.push((tile, hit));
            }
        }
        y += 64. + 14.;

        // ---- how loud
        self.group(1);
        let (volume, muted) = (glance.now.volume, glance.now.muted);
        let spot = rect(l, y, l + 36., y + 36.);
        self.plate(spot, Some(Hit::Mute), crate::rules::ROW, false);
        self.canvas.icon(if muted || volume == Some(0) { 0xE74F } else { 0xE767 }, spot, 16., if volume.is_some() { look.text } else { look.faint });
        self.zones.push((spot, Hit::Mute));
        let track = rect(spot.r + 14., y + 15., r - 44., y + 21.);
        self.track = (track.l, track.r);
        let part = volume.unwrap_or(0) as f32 / 100.;
        self.canvas.fill(track, look.line, 3.);
        self.canvas.fill(rect(track.l, track.t, track.l + track.w() * part, track.b), if muted { look.faint } else { look.accent }, 3.);
        let knob = if self.held || self.hot == Some(Hit::Slider) { 9. } else { 7. };
        self.canvas.circle(dot(track.l + track.w() * part, y + 18.), knob, if muted { look.dim } else { look.accent });
        self.canvas.text_in(&volume.map_or("–".to_string(), |v| v.to_string()), rect(r - 40., y, r, y + 36.), Font::Strong, look.text, Align::Right, false);
        self.zones.push((rect(track.l - 10., y, track.r + 10., y + 36.), Hit::Slider));
        y += 36. + 14.;

        // ---- what plays
        self.group(2);
        if let Some(song) = &glance.song {
            let card = rect(l, y, r, y + 58.);
            self.plate(card, None, crate::rules::CARD, false);
            self.canvas.text(&song.title, rect(card.l + 14., card.t + 8., card.r - 126., card.t + 32.), Font::Strong, look.text);
            self.canvas.text(&song.artist, rect(card.l + 14., card.t + 30., card.r - 126., card.b - 8.), Font::Small, look.dim);
            for (n, sign) in [0xE892u16, if song.playing { 0xE769 } else { 0xE768 }, 0xE893].into_iter().enumerate() {
                let b = rect(card.r - 118. + n as f32 * 36., card.t + 11., card.r - 82. + n as f32 * 36., card.b - 11.);
                if self.hot == Some(Hit::Media(n)) {
                    self.canvas.fill(b, look.hover, 10.);
                }
                self.canvas.icon(sign, b, 14., look.text);
                self.zones.push((b, Hit::Media(n)));
            }
            y += 58. + 14.;
        }

        // ---- the networks around
        self.group(3);
        self.canvas.text("Networks", rect(l, y, r, y + 22.), Font::Small, look.dim);
        y += 24.;
        if self.facts.nets.is_empty() {
            let says = if self.facts.wifi.is_none() && glance.now.online { "Connected by cable" } else if glance.now.online { "Connected" } else if self.facts.wifi == Some(false) { "Wi-Fi is off" } else { "No network in reach" };
            self.canvas.icon(if glance.now.online { 0xE839 } else { 0xF384 }, rect(l, y, l + 32., y + 34.), 15., look.dim);
            self.canvas.text(says, rect(l + 38., y, r, y + 34.), Font::Body, look.text);
            y += 38.;
        }
        for (n, net) in self.facts.nets.clone().iter().enumerate() {
            let row = rect(l - 6., y, r + 6., y + 34.);
            if self.hot == Some(Hit::Net(n)) {
                self.canvas.fill(row, look.hover, if self.square { 0. } else { crate::rules::ROW });
            }
            self.canvas.icon(0xE701, rect(l, y, l + 28., y + 34.), 14., if net.connected { look.accent } else { alpha(look.text, 0.3 + 0.7 * net.strength as f32 / 100.) });
            self.canvas.text(&net.name, rect(l + 36., y, r - 110., y + 34.), if net.connected { Font::Strong } else { Font::Body }, look.text);
            let says = if net.connected { "Connected" } else if !net.known.is_empty() { "Saved" } else if net.locked { "Asks for a password" } else { "Open" };
            self.canvas.text_in(says, rect(r - 150., y, r, y + 34.), Font::Small, look.dim, Align::Right, false);
            self.zones.push((row, Hit::Net(n)));
            y += 34.;
        }
        y += 8.;

        // ---- the pages of the settings people go to
        self.group(5);
        let each = (r - l - 2. * 8.) / 3.;
        let rows_top = y.max(whole.b - PAD - 2. * 44. - 8.);
        for (n, (name, sign, _)) in PAGES.iter().enumerate() {
            let b = rect(l + (n % 3) as f32 * (each + 8.), rows_top + (n / 3) as f32 * 52., l + (n % 3) as f32 * (each + 8.) + each, rows_top + (n / 3) as f32 * 52. + 44.);
            self.plate(b, Some(Hit::Page(n)), crate::rules::ROW, false);
            self.canvas.icon(*sign, rect(b.l + 4., b.t, b.l + 34., b.b), 14., look.accent);
            self.canvas.text(name, rect(b.l + 36., b.t, b.r - 4., b.b), Font::Small, look.text);
            self.zones.push((b, Hit::Page(n)));
        }
    }

    /// The panel for the day.
    fn day(&mut self, whole: Rect) {
        let look = self.look;
        let (l, r) = (PAD, whole.r - PAD);
        let arabic = crate::words::arabic();
        let names = if arabic { w!("ar-EG") } else { PCWSTR::null() };
        let now = unsafe { GetLocalTime() };
        let (year, month, today) = (now.wYear as i32, now.wMonth as i32, now.wDay as i32);
        let mut y = PAD;

        // ---- today, in both calendars
        self.group(0);
        let (time, _) = crate::bar::clock_now(false);
        self.canvas.text(&time, rect(l, y, r, y + 40.), Font::Title, look.text);
        self.canvas.text(&written(year, month, today, names, w!("dddd d MMMM yyyy")), rect(l, y + 40., r, y + 62.), Font::Body, look.text);
        self.canvas.text(&written(year, month, today, w!("ar-SA"), w!("d MMMM yyyy")), rect(l, y + 62., r, y + 84.), Font::Small, look.dim);
        y += 96.;
        self.canvas.fill(rect(0., y - 6., whole.r, y - 5.), look.line, 0.);

        // ---- the month
        self.group(1);
        let count = year * 12 + month - 1 + self.month;
        let (shown_year, shown_month) = (count.div_euclid(12), count.rem_euclid(12) + 1);
        self.canvas.text(&written(shown_year, shown_month, 1, names, w!("MMMM yyyy")), rect(l, y, r - 80., y + 32.), Font::Strong, look.text);
        for (n, (by, sign)) in [(-1, glyph::CHEVRON_UP), (1, glyph::CHEVRON_DOWN)].into_iter().enumerate() {
            let b = rect(r - 68. + n as f32 * 36., y, r - 36. + n as f32 * 36., y + 32.);
            if self.hot == Some(Hit::Month(by)) {
                self.canvas.fill(b, look.hover, 9.);
            }
            self.canvas.icon(sign, b, 11., look.text);
            self.zones.push((b, Hit::Month(by)));
        }
        y += 38.;
        let cell = (r - l) / 7.;
        let days = if arabic { ["ح", "ن", "ث", "ر", "خ", "ج", "س"] } else { ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"] };
        for (n, name) in days.iter().enumerate() {
            self.canvas.text_in(name, rect(l + n as f32 * cell, y, l + (n + 1) as f32 * cell, y + 24.), Font::Small, look.faint, Align::Center, false);
        }
        y += 26.;
        self.group(2);
        let (first, length) = month_of(shown_year, shown_month);
        for day in 1..=length {
            let place = first + day - 1;
            let c = rect(l + (place % 7) as f32 * cell, y + (place / 7) as f32 * 34., l + (place % 7 + 1) as f32 * cell, y + (place / 7 + 1) as f32 * 34.);
            let is_today = self.month == 0 && day == today;
            if is_today {
                let (cx, cy) = ((c.l + c.r) / 2., (c.t + c.b) / 2.);
                if self.square {
                    self.canvas.fill(rect(cx - 15., cy - 15., cx + 15., cy + 15.), look.accent, 0.);
                } else {
                    self.canvas.circle(dot(cx, cy), 15., look.accent);
                }
            }
            self.canvas.text_in(&day.to_string(), c, if is_today { Font::Strong } else { Font::Body }, if is_today { look.on_accent } else { look.text }, Align::Center, false);
        }
        y += 6. * 34. + 8.;
        self.canvas.fill(rect(0., y - 4., whole.r, y - 3.), look.line, 0.);

        // ---- the notifications that wait
        self.group(4);
        let notes = crate::notes::recent();
        self.canvas.text("Notifications", rect(l, y, r - 90., y + 28.), Font::Strong, look.text);
        if !notes.is_empty() {
            let b = rect(r - 84., y + 2., r, y + 26.);
            self.plate(b, Some(Hit::Clear), crate::rules::ROW, false);
            self.canvas.text_in("Clear all", b, Font::Small, look.text, Align::Center, false);
            self.zones.push((b, Hit::Clear));
        }
        y += 32.;
        if !crate::notes::allowed() {
            self.canvas.text_in("Windows does not hand them over yet. Press here to allow it in the settings.", rect(l, y, r, y + 44.), Font::Small, look.dim, Align::Left, true);
            self.zones.push((rect(l, y, r, y + 44.), Hit::Allow));
        } else if notes.is_empty() {
            self.canvas.text("Nothing waits", rect(l, y, r, y + 30.), Font::Body, look.dim);
        }
        for note in notes.iter().take(((whole.b - y - 6.) / 46.).max(0.) as usize) {
            let from = if note.app.is_empty() { note.title.clone() } else { format!("{}  ·  {}", note.app, note.title) };
            self.canvas.text(&from, rect(l, y, r, y + 22.), Font::Small, look.text);
            self.canvas.text(&note.body, rect(l, y + 20., r, y + 42.), Font::Small, look.dim);
            y += 46.;
        }
    }

    fn at(&self, l: LPARAM) -> (f32, Option<Hit>) {
        let scale = self.canvas.scale();
        let p = dot(self.canvas.flip_x((l.0 & 0xFFFF) as i16 as f32 / scale), (l.0 >> 16 & 0xFFFF) as i16 as f32 / scale);
        (p.x, self.zones.iter().find(|z| z.0.has(p)).map(|z| z.1))
    }

    fn slide(&mut self, x: f32) {
        let part = ((x - self.track.0) / (self.track.1 - self.track.0)).clamp(0., 1.);
        crate::system::set_volume(part);
        crate::bar::look_again();
        self.redraw();
    }

    fn press(&mut self, hit: Hit) {
        match hit {
            Hit::Mute => {
                crate::system::toggle_mute();
                crate::bar::look_again();
            }
            Hit::Slider => {}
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
                if net.known.is_empty() {
                    // A new network asks for its password in the list of Windows.
                    self.hide();
                    open("ms-availablenetworks:", "");
                } else {
                    std::thread::spawn(move || _ = networks(Some(&net.known)));
                }
            }
            Hit::Page(n) => {
                self.hide();
                open(PAGES[n].2, "");
            }
            Hit::Media(n) => crate::bar::media_key(match n { 0 => Key::Previous, 1 => Key::PlayPause, _ => Key::Next }),
            Hit::Month(by) => self.month += by,
            Hit::Clear => crate::notes::clear(),
            Hit::Allow => {
                self.hide();
                open("ms-settings:privacy-notifications", "");
            }
        }
        self.redraw();
    }

    fn state(&self) {
        let mut out = format!("visible {}\r\nkind {}\r\nwifi {:?}\r\nbluetooth {:?}\r\nnets {}\r\nmonth {}\r\n", self.visible() as u8, self.kind, self.facts.wifi, self.facts.bluetooth, self.facts.nets.len(), self.month);
        for (r, hit) in &self.zones {
            out += &format!("zone {:?} {:.0} {:.0}\r\n", hit, self.canvas.flip_x((r.l + r.r) / 2.), (r.t + r.b) / 2.);
        }
        _ = std::fs::write(join(&crate::settings::folder(), "sheet.txt"), out);
    }
}

unsafe extern "system" fn handle(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_PAINT => {
                with(|s| s.paint());
                _ = ValidateRect(Some(hwnd), None);
            }
            WM_OPEN => {
                with(|s| if s.visible() && s.kind == w.0 { s.hide() } else { s.show(w.0) });
            }
            WM_ACTIVATE => {
                if w.0 & 0xFFFF == 0 {
                    with(|s| s.hide());
                }
            }
            WM_TIMER if w.0 == 1 => {
                if with(|s| s.rise()) == Some(false) {
                    crate::beat::off(hwnd, 1);
                }
            }
            WM_TIMER => {
                with(|s| {
                    // The radios and the networks are looked at again every few seconds.
                    if ticks() / 1000 % 4 == 0 {
                        gather(Win::of(s.hwnd));
                    }
                    s.redraw();
                });
            }
            WM_FACTS => {
                let facts = take::<Facts>(l);
                with(|s| {
                    s.facts = *facts;
                    s.redraw();
                });
            }
            WM_KEYDOWN => {
                if VIRTUAL_KEY(w.0 as u16) == VK_ESCAPE {
                    with(|s| s.hide());
                }
            }
            WM_LBUTTONDOWN => {
                with(|s| {
                    let (x, hit) = s.at(l);
                    if hit == Some(Hit::Slider) {
                        s.held = true;
                        SetCapture(hwnd);
                        s.slide(x);
                    }
                });
            }
            WM_MOUSEMOVE => {
                with(|s| {
                    let (x, hit) = s.at(l);
                    if s.held {
                        s.slide(x);
                    } else if hit != s.hot {
                        s.hot = hit;
                        s.redraw();
                    }
                });
            }
            WM_LBUTTONUP => {
                with(|s| {
                    if s.held {
                        s.held = false;
                        _ = ReleaseCapture();
                        s.redraw();
                    } else if let (_, Some(hit)) = s.at(l) {
                        s.press(hit);
                    }
                });
            }
            WM_MOUSEWHEEL => {
                with(|s| {
                    let up = (w.0 >> 16) as i16 > 0;
                    if s.kind == 1 {
                        s.month += if up { -1 } else { 1 };
                    } else if let Some(v) = crate::bar::glance().and_then(|g| g.now.volume) {
                        crate::system::set_volume((v as f32 + if up { 2. } else { -2. }) / 100.);
                        crate::bar::look_again();
                    }
                    s.redraw();
                });
            }
            WM_STATE => {
                with(|s| s.state());
            }
            _ => return DefWindowProcW(hwnd, message, w, l),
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
        let theme = Settings::load().theme();
        let Ok(canvas) = Canvas::new(hwnd, &theme) else { return };
        let sheet = Sheet { hwnd, canvas, look: Look::read(&theme), square: false, kind: 0, facts: Facts::default(), zones: Vec::new(), hot: None, held: false, track: (0., 1.), month: 0, born: 0, gone: 0, rest: (0, 0), top: true, tall: 470. };
        THE.with(|s| *s.borrow_mut() = Some(sheet));
    }
}

/// Opens the panel for the PC (0) or for the day (1), or closes it when it is the one that is open.
pub fn toggle(kind: usize) {
    unsafe {
        if let Ok(window) = FindWindowW(CLASS, None) {
            _ = PostMessageW(Some(window), WM_OPEN, WPARAM(kind), LPARAM(0));
        }
    }
}
