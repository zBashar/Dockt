//! The search that opens on the Windows key: programs, settings and files by name, sums such as "18% of 240", and
//! things to do such as "timer 10 min". Enter does the first one.
//!
//! The Windows key is held back only when it was pressed alone (see `switch.rs`). With another key, as in Windows + E,
//! it works as always, and when this program is not running the Start of Windows is back.
use crate::base::*;
use crate::look::*;
use crate::settings::{Settings, folder};
use crate::tasks;
use std::cell::RefCell;
use std::collections::HashMap;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

pub const CLASS: PCWSTR = w!("DocktFind");
pub const WM_TOGGLE: u32 = WM_APP + 30;
const WM_ICON: u32 = WM_APP + 31;
const WM_PROGRAMS: u32 = WM_APP + 32;
const WM_FILES: u32 = WM_APP + 33;
/// Writes what is found into `find.txt`, for the tests.
pub const WM_STATE: u32 = WM_APP + 34;

const WIDTH: f32 = 600.;
const FIELD: f32 = 52.;
const ROW: f32 = 44.;
const ROWS: usize = 8;

#[derive(Clone, Debug, PartialEq)]
enum Do {
    /// Start what Windows knows by this name or path.
    Open(String),
    /// Put this text on the clipboard.
    Copy(String),
    /// A timer of so many seconds on the bar.
    Timer(u64),
    /// Lock, sleep, restart, shut down.
    Power(usize),
    /// The weather of this town on the bar.
    Town(String),
    /// What one kind of money is worth in another, on the bar: "usd sar".
    Rate(String),
    /// One more thing to do.
    Todo(String),
}

#[derive(Clone, Debug)]
struct Found {
    name: String,
    kind: String,
    /// What gives the icon. Empty: a sign from the icon font.
    icon: String,
    sign: u16,
    act: Do,
}

/// A program as Windows lists it: desktop programs and the ones from the Store alike.
#[derive(Clone, Default)]
pub struct Program {
    pub name: String,
    pub id: String,
    pub lower: String,
}

/// Every program in the list of Windows (the same that its own Start shows), by name.
pub fn programs() -> Vec<Program> {
    let mut found: Vec<Program> = Vec::new();
    unsafe {
        let Ok(apps) = SHGetKnownFolderItem::<IShellItem>(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None) else { return found };
        let Ok(list) = apps.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems) else { return found };
        loop {
            let mut one = [None];
            let mut got = 0;
            if list.Next(&mut one, Some(&mut got)).is_err() || got == 0 {
                break;
            }
            let Some(item) = one[0].take() else { break };
            let name = item.GetDisplayName(SIGDN_NORMALDISPLAY).map_or(String::new(), owned);
            let id = item.GetDisplayName(SIGDN_PARENTRELATIVEPARSING).map_or(String::new(), owned);
            let lower = name.to_lowercase();
            // Removal programs and web links to a maker's site only stand in the way.
            if name.is_empty() || id.is_empty() || lower.contains("uninstall") || id.starts_with("http") {
                continue;
            }
            found.push(Program { name, id, lower });
        }
    }
    found.sort_by(|a, b| a.lower.cmp(&b.lower));
    found.dedup_by(|a, b| a.id == b.id);
    found
}

/// The pages of Windows' settings people look for most, by the words they would type.
const PAGES: [(&str, &str, &str); 22] = [
    ("Display", "ms-settings:display", "screen resolution scale brightness night light monitor"),
    ("Sound", "ms-settings:sound", "volume speakers microphone audio output"),
    ("Bluetooth and devices", "ms-settings:bluetooth", "headphones pair mouse keyboard"),
    ("Wi-Fi", "ms-settings:network-wifi", "wifi wireless internet network"),
    ("Network and internet", "ms-settings:network", "ethernet vpn proxy"),
    ("Personalization", "ms-settings:personalization", "theme colours colors look"),
    ("Background", "ms-settings:personalization-background", "wallpaper picture desktop"),
    ("Colours", "ms-settings:colors", "dark mode light mode accent colors"),
    ("Apps", "ms-settings:appsfeatures", "installed programs remove uninstall"),
    ("Default apps", "ms-settings:defaultapps", "browser open with"),
    ("Startup apps", "ms-settings:startupapps", "start with windows autostart"),
    ("Windows Update", "ms-settings:windowsupdate", "updates"),
    ("Power and battery", "ms-settings:powersleep", "sleep energy saver"),
    ("Storage", "ms-settings:storagesense", "disk space drive"),
    ("Notifications", "ms-settings:notifications", "do not disturb focus"),
    ("Mouse", "ms-settings:mousetouchpad", "pointer speed scroll touchpad"),
    ("Keyboard and typing", "ms-settings:typing", "language layout"),
    ("Language and region", "ms-settings:regionlanguage", "arabic english input date format"),
    ("Date and time", "ms-settings:dateandtime", "clock time zone"),
    ("Accounts", "ms-settings:yourinfo", "sign in password user"),
    ("Privacy and security", "ms-settings:privacy", "permissions camera location"),
    ("About this PC", "ms-settings:about", "system name processor memory version"),
];

const POWER: [(&str, u16, &str); 4] = [("Lock", 0xE72E, "lock"), ("Sleep", 0xE708, "sleep"), ("Restart", 0xE777, "restart reboot"), ("Shut down", 0xE7E8, "shut down shutdown power off")];

// ---------------------------------------------------------------- sums

struct Sum<'a> {
    rest: &'a [u8],
}

impl Sum<'_> {
    fn space(&mut self) {
        while self.rest.first() == Some(&b' ') {
            self.rest = &self.rest[1..];
        }
    }
    fn eat(&mut self, word: &str) -> bool {
        self.space();
        if self.rest.starts_with(word.as_bytes()) {
            self.rest = &self.rest[word.len()..];
            return true;
        }
        false
    }
    fn number(&mut self) -> Option<f64> {
        self.space();
        if self.eat("(") {
            let v = self.sum()?;
            return self.eat(")").then_some(v);
        }
        if self.eat("-") {
            return Some(-self.number()?);
        }
        let end = self.rest.iter().position(|c| !c.is_ascii_digit() && *c != b'.').unwrap_or(self.rest.len());
        let v: f64 = std::str::from_utf8(&self.rest[..end]).ok()?.parse().ok()?;
        self.rest = &self.rest[end..];
        if self.eat("%") {
            // "18% of 240" is a share of what follows. Alone, a hundredth.
            return Some(if self.eat("of") { v / 100. * self.number()? } else { v / 100. });
        }
        Some(v)
    }
    fn power(&mut self) -> Option<f64> {
        let v = self.number()?;
        if self.eat("^") { Some(v.powf(self.power()?)) } else { Some(v) }
    }
    fn product(&mut self) -> Option<f64> {
        let mut v = self.power()?;
        loop {
            if self.eat("*") || self.eat("x") {
                v *= self.power()?;
            } else if self.eat("/") {
                v /= self.power()?;
            } else {
                return Some(v);
            }
        }
    }
    fn sum(&mut self) -> Option<f64> {
        let mut v = self.product()?;
        loop {
            if self.eat("+") {
                v += self.product()?;
            } else if self.eat("-") {
                v -= self.product()?;
            } else {
                return Some(v);
            }
        }
    }
}

/// What a sum comes to, written the short way. None: this is not a sum.
pub fn sum(typed: &str) -> Option<String> {
    let plain = typed.to_lowercase().replace('×', "*").replace('÷', "/").replace(',', "");
    let has_sign = plain.contains(['+', '*', '/', '^', '%']) || plain.contains(" x ") || plain.trim_start_matches('-').contains('-');
    if !has_sign || !plain.contains(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let mut s = Sum { rest: plain.as_bytes() };
    let v = s.sum()?;
    s.space();
    if !s.rest.is_empty() || !v.is_finite() {
        return None;
    }
    let rounded = (v * 1e10).round() / 1e10;
    Some(if rounded == rounded.trunc() && rounded.abs() < 1e15 { format!("{rounded:.0}") } else { format!("{rounded}") })
}

/// "timer 10 min", "timer 90s", "focus 25": how many seconds. Minutes when no unit is given.
pub fn timer(typed: &str) -> Option<u64> {
    let lower = typed.trim().to_lowercase();
    let rest = ["timer", "focus", "مؤقت"].iter().find_map(|w| lower.strip_prefix(w))?.trim();
    let end = rest.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(rest.len());
    let amount: f64 = rest[..end].parse().ok()?;
    let each = match rest[end..].trim() {
        "" | "m" | "min" | "mins" | "minute" | "minutes" | "دقيقة" | "دقائق" => 60.,
        "s" | "sec" | "secs" | "second" | "seconds" | "ثانية" => 1.,
        "h" | "hr" | "hour" | "hours" | "ساعة" => 3600.,
        _ => return None,
    };
    let seconds = (amount * each) as u64;
    (1..=86400).contains(&seconds).then_some(seconds)
}

fn length(seconds: u64) -> String {
    if crate::words::arabic() {
        return match seconds {
            s if s % 3600 == 0 => format!("{} ساعة", s / 3600),
            s if s % 60 == 0 => format!("{} دقيقة", s / 60),
            s => format!("{s} ثانية"),
        };
    }
    match seconds {
        s if s % 3600 == 0 => format!("{} hour{}", s / 3600, if s == 3600 { "" } else { "s" }),
        s if s % 60 == 0 => format!("{} minute{}", s / 60, if s == 60 { "" } else { "s" }),
        s => format!("{s} seconds"),
    }
}

// ---------------------------------------------------------------- files

/// The names in the folders people keep their things in, a few levels deep. Not the whole PC.
fn files() -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut walk: Vec<(String, u32)> = [&FOLDERID_Desktop, &FOLDERID_Documents, &FOLDERID_Downloads, &FOLDERID_Pictures, &FOLDERID_Videos, &FOLDERID_Music].iter().map(|id| (known_folder(id), 0)).filter(|f| !f.0.is_empty()).collect();
    while let Some((folder, depth)) = walk.pop() {
        let Ok(list) = std::fs::read_dir(&folder) else { continue };
        for f in list.flatten() {
            let name = f.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || name.starts_with('$') || name.eq_ignore_ascii_case("desktop.ini") {
                continue;
            }
            let path = join(&folder, &name);
            if depth < 3 && f.file_type().is_ok_and(|t| t.is_dir()) {
                walk.push((path.clone(), depth + 1));
            }
            found.push((name.to_lowercase(), path));
            if found.len() >= 60_000 {
                return found;
            }
        }
    }
    found
}

// ---------------------------------------------------------------- the window

struct Find {
    hwnd: HWND,
    canvas: Canvas,
    look: Look,
    square: bool,
    typed: String,
    all: Vec<Program>,
    files: Vec<(String, String)>,
    uses: HashMap<String, u32>,
    found: Vec<Found>,
    chosen: usize,
    armed: bool,
    pictures: HashMap<String, Picture>,
    icons: HashMap<String, ID2D1Bitmap>,
    copied: bool,
}

thread_local! {
    static THE: RefCell<Option<Find>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Find) -> R) -> Option<R> {
    THE.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(f)))
}

fn uses_file() -> String {
    join(&folder(), "uses.txt")
}

pub fn copy(text: &str) {
    unsafe {
        let units: Vec<u16> = text.encode_utf16().chain([0]).collect();
        if OpenClipboard(None).is_err() {
            return;
        }
        _ = EmptyClipboard();
        if let Ok(memory) = GlobalAlloc(GMEM_MOVEABLE, units.len() * 2) {
            let to = GlobalLock(memory) as *mut u16;
            if !to.is_null() {
                std::ptr::copy_nonoverlapping(units.as_ptr(), to, units.len());
                _ = GlobalUnlock(memory);
                _ = SetClipboardData(13, Some(HANDLE(memory.0))); // 13: text in Windows' own letters
            }
        }
        _ = CloseClipboard();
    }
}

impl Find {
    fn redraw(&self) {
        unsafe { _ = InvalidateRect(Some(self.hwnd), None, false) }
    }

    fn visible(&self) -> bool {
        unsafe { IsWindowVisible(self.hwnd).as_bool() }
    }

    fn search(&mut self) {
        let typed = self.typed.trim().to_lowercase();
        let mut found = Vec::new();
        (self.armed, self.copied) = (false, false);
        if let Some(answer) = sum(&typed) {
            found.push(Found { name: format!("= {answer}"), kind: "Enter copies it".into(), icon: String::new(), sign: 0xE8EF, act: Do::Copy(answer) });
        }
        if let Some(seconds) = timer(&typed) {
            let focus = typed.starts_with("focus");
            found.push(Found { name: crate::words::with(if focus { "Focus for {}" } else { "Timer for {}" }, &[&length(seconds)]), kind: "Counts down in the pill".into(), icon: String::new(), sign: 0xE916, act: Do::Timer(seconds) });
        }
        if let Some(town) = ["weather ", "الطقس "].iter().find_map(|w| typed.strip_prefix(w)).map(str::trim).filter(|t| t.chars().count() >= 2) {
            let town: String = self.typed.trim().split_once(' ').map_or(town.to_string(), |t| t.1.trim().to_string());
            found.push(Found { name: crate::words::with("Weather of {} on the bar", &[&town]), kind: "From Open-Meteo".into(), icon: String::new(), sign: 0xE753, act: Do::Town(town) });
        }
        if let Some(pair) = ["rate ", "سعر "].iter().find_map(|w| typed.strip_prefix(w)).filter(|p| crate::rate::pair(p).is_some()) {
            let (from, to) = crate::rate::pair(pair).unwrap_or_default();
            found.push(Found { name: crate::words::with("{} in {} on the bar", &[&from.to_uppercase(), &to.to_uppercase()]), kind: "From the free currency list".into(), icon: String::new(), sign: 0xE8EF, act: Do::Rate(format!("{from} {to}")) });
        }
        if ["todo ", "to do ", "مهمة "].iter().any(|w| typed.starts_with(w)) {
            let thing = self.typed.trim().split_once(' ').map_or("", |t| t.1).trim_start();
            let thing = thing.strip_prefix("do ").filter(|_| typed.starts_with("to do ")).unwrap_or(thing).trim().to_string();
            if !thing.is_empty() {
                found.push(Found { name: crate::words::with("To do: {}", &[&thing]), kind: "Kept in the pill until it is done".into(), icon: String::new(), sign: 0xE73A, act: Do::Todo(thing) });
            }
        }
        // Programs: the start of the name first, then the start of a word in it, then anywhere. Among equals, what is used most.
        let mut fit: Vec<(u8, u32, usize)> = Vec::new();
        for (i, p) in self.all.iter().enumerate() {
            let rank = if typed.is_empty() || p.lower.starts_with(&typed) {
                0
            } else if p.lower.split(|c: char| !c.is_alphanumeric()).any(|word| word.starts_with(&typed)) {
                1
            } else if p.lower.contains(&typed) {
                2
            } else {
                continue;
            };
            fit.push((rank, self.uses.get(&p.id).copied().unwrap_or(0), i));
        }
        fit.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)));
        for (_, _, i) in fit.into_iter().take(if typed.is_empty() { ROWS } else { 5 }) {
            let p = &self.all[i];
            let path = format!("shell:AppsFolder\\{}", p.id);
            found.push(Found { name: p.name.clone(), kind: "Program".into(), icon: path.clone(), sign: 0, act: Do::Open(path) });
        }
        if typed.chars().count() >= 2 {
            for (name, page, words) in PAGES {
                if name.to_lowercase().contains(&typed) || crate::words::said(name).contains(&typed) || words.split(' ').any(|w| w.starts_with(&typed)) {
                    found.push(Found { name: name.into(), kind: "Settings".into(), icon: String::new(), sign: 0xE713, act: Do::Open(page.into()) });
                }
            }
            for (i, (name, sign, words)) in POWER.iter().enumerate() {
                if words.split(' ').any(|w| w.starts_with(&typed)) || words.starts_with(&typed) || crate::words::said(name).starts_with(&typed) {
                    found.push(Found { name: (*name).into(), kind: if i >= 2 { "Enter twice".into() } else { "This PC".into() }, icon: String::new(), sign: *sign, act: Do::Power(i) });
                }
            }
            let words: Vec<&str> = typed.split_whitespace().collect();
            let mut files: Vec<&(String, String)> = self.files.iter().filter(|f| words.iter().all(|w| f.0.contains(w))).take(400).collect();
            files.sort_by_key(|f| (!f.0.starts_with(&typed), f.0.len()));
            for (_, path) in files.into_iter().take(6) {
                found.push(Found { name: leaf(path).into(), kind: parent(path).into(), icon: path.clone(), sign: 0, act: Do::Open(path.clone()) });
            }
        }
        found.truncate(ROWS);
        self.found = found;
        self.chosen = 0;
        self.size();
        let size = (32. * self.canvas.scale()).round() as i32;
        let wanted: Vec<String> = self.found.iter().map(|f| f.icon.clone()).filter(|p| !p.is_empty() && !self.pictures.contains_key(p)).collect();
        for p in &wanted {
            self.pictures.insert(p.clone(), Picture::default());
        }
        tasks::want_icons(Win::of(self.hwnd), WM_ICON, wanted, size);
        self.redraw();
    }

    /// As tall as what was found, and next to the bar.
    fn size(&mut self) {
        unsafe {
            let scale = self.canvas.scale();
            let mut area = RECT::default();
            _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut area as *mut _ as *mut _), Default::default());
            let rows = self.found.len().max(1) as f32;
            let (w, h) = (((WIDTH * scale) as i32).min(area.right - area.left - 16), ((FIELD + rows * ROW + 10.) * scale) as i32);
            let gap = (10. * scale) as i32;
            let top = Settings::load().top;
            let (x, y) = ((area.left + area.right - w) / 2, if top { area.top + gap } else { area.bottom - gap - h });
            _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE);
            self.canvas.resize();
        }
    }

    fn show(&mut self) {
        let settings = Settings::load();
        let theme = settings.theme();
        self.look = Look::read(&theme);
        self.square = theme.style == Style::Kashkool;
        _ = self.canvas.set_fonts(&theme);
        self.uses = std::fs::read_to_string(uses_file()).unwrap_or_default().lines().filter_map(|l| l.split_once('\t')).filter_map(|(n, id)| Some((id.to_string(), n.parse().ok()?))).collect();
        self.typed.clear();
        self.search();
        let window = Win::of(self.hwnd);
        std::thread::spawn(move || {
            let _com = Com::start();
            window.send(WM_PROGRAMS, 0, programs());
            window.send(WM_FILES, 0, files());
        });
        unsafe {
            _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            self.paint();
            // Windows gives the keyboard only to the program in front. Being asked for by a key is not always enough for
            // it, so this joins the program that is in front for a moment.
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

    fn hide(&mut self) {
        unsafe { _ = ShowWindow(self.hwnd, SW_HIDE) }
    }

    fn act(&mut self, index: usize) {
        let Some(found) = self.found.get(index).cloned() else { return };
        match found.act {
            Do::Open(what) => {
                if let Some(id) = what.strip_prefix("shell:AppsFolder\\") {
                    *self.uses.entry(id.to_string()).or_insert(0) += 1;
                    let mut lines: Vec<String> = self.uses.iter().map(|(id, n)| format!("{n}\t{id}")).collect();
                    lines.sort();
                    _ = std::fs::write(uses_file(), lines.join("\r\n"));
                }
                self.hide();
                open(&what, "");
            }
            Do::Copy(text) => {
                copy(&text);
                self.copied = true;
                self.redraw();
            }
            Do::Timer(seconds) => {
                self.hide();
                unsafe {
                    if let Ok(bar) = FindWindowW(crate::bar::CLASS, None) {
                        _ = PostMessageW(Some(bar), crate::bar::WM_SET_TIMER, WPARAM(seconds as usize), LPARAM(0));
                    }
                }
            }
            Do::Town(town) => {
                self.hide();
                let mut settings = Settings::load();
                settings.town = town;
                settings.save();
                unsafe {
                    if let Ok(bar) = FindWindowW(crate::bar::CLASS, None) {
                        _ = PostMessageW(Some(bar), crate::bar::WM_READ, WPARAM(0), LPARAM(0));
                    }
                }
            }
            Do::Rate(pair) => {
                self.hide();
                let mut settings = Settings::load();
                settings.rate = pair;
                settings.save();
                unsafe {
                    if let Ok(bar) = FindWindowW(crate::bar::CLASS, None) {
                        _ = PostMessageW(Some(bar), crate::bar::WM_READ, WPARAM(0), LPARAM(0));
                    }
                }
            }
            Do::Todo(thing) => {
                self.hide();
                crate::lists::add(crate::lists::TODO, &thing);
                unsafe {
                    if let Ok(bar) = FindWindowW(crate::bar::CLASS, None) {
                        _ = PostMessageW(Some(bar), crate::bar::WM_READ, WPARAM(0), LPARAM(0));
                    }
                }
            }
            Do::Power(i) => {
                // Restart and shut down end everything that is open, so they ask for a second press.
                if i >= 2 && !self.armed {
                    self.armed = true;
                    return self.redraw();
                }
                self.hide();
                match i {
                    0 => unsafe { _ = windows::Win32::System::Shutdown::LockWorkStation() },
                    1 => _ = open("rundll32.exe", "powrprof.dll,SetSuspendState 0,1,0"),
                    2 => _ = open("shutdown.exe", "/r /t 0"),
                    _ => _ = open("shutdown.exe", "/s /t 0"),
                }
            }
        }
    }

    fn paint(&mut self) {
        if !self.canvas.begin(rgb(0, 0.)) {
            return;
        }
        self.canvas.mirror(crate::words::arabic(), WIDTH);
        if self.canvas.lost.replace(false) {
            self.icons.clear();
        }
        let mut client = RECT::default();
        unsafe { _ = GetClientRect(self.hwnd, &mut client) }
        let scale = self.canvas.scale();
        let look = self.look;
        let whole = rect(0., 0., client.right as f32 / scale, client.bottom as f32 / scale);
        let round = if self.square { 0. } else { 14. };
        self.canvas.fill(whole, alpha(look.card, 1.), round);
        self.canvas.stroke(whole, if self.square { look.text } else { look.line }, round, if self.square { 1.5 } else { 1. });
        self.canvas.icon(glyph::SEARCH, rect(10., 0., 46., FIELD), 16., look.dim);
        let field = rect(50., 0., whole.r - 16., FIELD);
        if self.typed.is_empty() {
            self.canvas.text("Programs, files, settings, a sum, or \"timer 10 min\"", field, Font::Body, look.faint);
        } else {
            self.canvas.text(&self.typed, field, Font::Body, look.text);
        }
        let caret = field.l + self.canvas.measure(&self.typed, Font::Body).min(field.w()) + 1.;
        self.canvas.fill(rect(caret, FIELD / 2. - 9., caret + 1.5, FIELD / 2. + 9.), look.accent, 0.);
        self.canvas.fill(rect(0., FIELD - 1., whole.r, FIELD), look.line, 0.);
        if self.found.is_empty() {
            self.canvas.text_in("Nothing with that name", rect(0., FIELD, whole.r, FIELD + ROW), Font::Body, look.dim, Align::Center, false);
        }
        for (i, f) in self.found.clone().iter().enumerate() {
            let row = rect(6., FIELD + 5. + i as f32 * ROW, whole.r - 6., FIELD + 5. + (i + 1) as f32 * ROW);
            if i == self.chosen {
                self.canvas.fill(row, look.selected, if self.square { 0. } else { 8. });
            }
            let spot = rect(row.l + 10., row.t + (ROW - 26.) / 2., row.l + 36., row.t + (ROW + 26.) / 2.);
            if !f.icon.is_empty() && !self.icons.contains_key(&f.icon)
                && let Some(made) = self.pictures.get(&f.icon).filter(|p| !p.pixels.is_empty()).and_then(|p| self.canvas.bitmap(p))
            {
                self.icons.insert(f.icon.clone(), made);
            }
            match self.icons.get(&f.icon) {
                Some(icon) => self.canvas.image(icon, spot, 1.),
                None if f.sign != 0 => self.canvas.icon(f.sign, spot, 17., look.accent),
                None => {}
            }
            let mut kind = f.kind.clone();
            if i == self.chosen && self.armed {
                kind = "Enter again to do it".into();
            } else if i == self.chosen && self.copied {
                kind = "Copied".into();
            }
            let kind_w = self.canvas.measure(&kind, Font::Small).min(row.w() * 0.45);
            self.canvas.text(&f.name, rect(spot.r + 12., row.t, row.r - kind_w - 26., row.b), if matches!(f.act, Do::Copy(_)) { Font::Strong } else { Font::Body }, look.text);
            self.canvas.text_in(&kind, rect(row.r - kind_w - 14., row.t, row.r - 12., row.b), Font::Small, look.faint, Align::Right, false);
        }
        self.canvas.end();
    }

    fn state(&self) {
        let mut out = format!("typed {}\r\nvisible {}\r\nprograms {}\r\nfiles {}\r\n", self.typed, self.visible() as u8, self.all.len(), self.files.len());
        for f in &self.found {
            out += &format!("found {}\t{}\t{:?}\r\n", f.name, f.kind, f.act);
        }
        _ = std::fs::write(join(&folder(), "find.txt"), out);
    }
}

unsafe extern "system" fn handle(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_PAINT => {
                with(|s| s.paint());
                _ = ValidateRect(Some(hwnd), None);
            }
            WM_TOGGLE => {
                with(|s| if s.visible() { s.hide() } else { s.show() });
            }
            WM_ACTIVATE => {
                if w.0 & 0xFFFF == 0 {
                    with(|s| s.hide());
                }
            }
            WM_CHAR => {
                with(|s| {
                    if let Some(c) = char::from_u32(w.0 as u32).filter(|c| !c.is_control()) {
                        s.typed.push(c);
                        s.search();
                    }
                });
            }
            WM_KEYDOWN => {
                with(|s| match VIRTUAL_KEY(w.0 as u16) {
                    VK_ESCAPE => s.hide(),
                    VK_RETURN => s.act(s.chosen),
                    VK_DOWN | VK_TAB if !s.found.is_empty() => {
                        s.chosen = (s.chosen + 1) % s.found.len();
                        (s.armed, s.copied) = (false, false);
                        s.redraw();
                    }
                    VK_UP if !s.found.is_empty() => {
                        s.chosen = (s.chosen + s.found.len() - 1) % s.found.len();
                        (s.armed, s.copied) = (false, false);
                        s.redraw();
                    }
                    VK_BACK => {
                        if GetKeyState(VK_CONTROL.0 as i32) < 0 {
                            s.typed.clear();
                        } else {
                            s.typed.pop();
                        }
                        s.search();
                    }
                    _ => {}
                });
            }
            WM_MOUSEMOVE | WM_LBUTTONUP => {
                with(|s| {
                    let scale = s.canvas.scale();
                    let y = (l.0 >> 16 & 0xFFFF) as i16 as f32 / scale - FIELD - 5.;
                    if y >= 0. && ((y / ROW) as usize) < s.found.len() {
                        let row = (y / ROW) as usize;
                        if message == WM_LBUTTONUP {
                            s.chosen = row;
                            s.act(row);
                        } else if row != s.chosen {
                            s.chosen = row;
                            (s.armed, s.copied) = (false, false);
                            s.redraw();
                        }
                    }
                });
            }
            WM_ICON => {
                let picture = take::<Picture>(l);
                with(|s| {
                    s.pictures.insert(picture.key.clone(), *picture);
                    s.redraw();
                });
            }
            WM_PROGRAMS => {
                let all = take::<Vec<Program>>(l);
                with(|s| {
                    let first = s.all.is_empty();
                    s.all = *all;
                    if first || s.typed.is_empty() {
                        s.search();
                    }
                });
            }
            WM_FILES => {
                let files = take::<Vec<(String, String)>>(l);
                with(|s| s.files = *files);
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
        let find = Find { hwnd, canvas, look: Look::read(&theme), square: false, typed: String::new(), all: Vec::new(), files: Vec::new(), uses: HashMap::new(), found: Vec::new(), chosen: 0, armed: false, pictures: HashMap::new(), icons: HashMap::new(), copied: false };
        THE.with(|s| *s.borrow_mut() = Some(find));
        // The list of programs takes a moment the first time, so it is read before anyone asks.
        let window = Win::of(hwnd);
        std::thread::spawn(move || {
            let _com = Com::start();
            window.send(WM_PROGRAMS, 0, programs());
            window.send(WM_FILES, 0, files());
        });
    }
}

pub fn toggle() {
    unsafe {
        if let Ok(window) = FindWindowW(CLASS, None) {
            _ = PostMessageW(Some(window), WM_TOGGLE, WPARAM(0), LPARAM(0));
        }
    }
}
