//! The menu that opens on the Windows key and on the program's own sign on the bar. Before anything is typed it shows
//! what the PC is doing in a few tiles, the programs used most (or all of them), the files opened lately, the folders
//! people keep their things in, and the buttons for the look of the bar, the settings of Windows, locking and
//! shutting down. Typing searches: programs, settings and files by name, sums such as "18% of 240", and things to do
//! such as "timer 10 min". Enter does the first one.
//!
//! The Windows key is held back only when it was pressed alone (see `switch.rs`). With another key, as in Windows + E,
//! it works as always, and when this program is not running the Start of Windows is back.
use crate::base::*;
use crate::look::*;
use crate::pour;
use crate::rules;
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
/// How it grows out of the notch: quicker than the board does, since somebody waits for it with a hand on the keys.
const QUICK: (f32, f32) = (0.42, 0.9);
pub const WM_TOGGLE: u32 = WM_APP + 30;
const WM_ICON: u32 = WM_APP + 31;
const WM_PROGRAMS: u32 = WM_APP + 32;
const WM_FILES: u32 = WM_APP + 33;
/// Writes what is found into `find.txt`, for the tests.
pub const WM_STATE: u32 = WM_APP + 34;

const WM_LATELY: u32 = WM_APP + 35;
pub const WM_FILM: u32 = WM_APP + 36;
/// The menu of a result answers, and one of Dockt's own actions is done once the search is on its way out.
const WM_MENU: u32 = WM_APP + 37;
const WM_RUN: u32 = WM_APP + 38;
/// While that menu is up: is the search still wanted?
const MENU_UP: usize = 13;
/// The pinned programs by the keys, and the timer that waits until they are drawn.
const APPS: usize = 100;
const FIRST: usize = 62;
const WIDTH: f32 = 700.;
/// As one piece with the notch: the row at its top with the clock, and how tall its window is, all in all.
const HEAD: f32 = 46.;
pub fn all() -> f32 {
    crate::fit::top() + HEAD + TALL + crate::notch::ROOM
}
/// The window is never asked to be lower than this, where the screen has the room.
const TALL: f32 = 600.;
const PAD: f32 = rules::PAD;
const TILE: f32 = 86.;
const CELL: f32 = 96.;
/// In the Mac look: the room between the search field and the programs, each a glass piece of its own, and a cell
/// of the calm grid with its large icon.
const MAC_GAP: f32 = 10.;
const MAC_CELL: f32 = 112.;
const COLUMNS: usize = 6;
const STRIP: f32 = 44.;
/// Between the tiles.
const GAP: f32 = rules::CARD_PAD;
/// How tall a line of the files opened lately is: a name and under it the folder.
const LATELY: f32 = 40.;
const FIELD: f32 = 52.;
const ROW: f32 = 44.;
const ROWS: usize = 8;
/// The card at the right that says what can be done with the chosen result, and the line of key hints at the foot.
const SIDE: f32 = 300.;
const FOOT: f32 = 36.;
const WAY: f32 = 34.;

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
    /// From now on this word opens this program. Without a program: the word is forgotten.
    Shortcut(String, String),
    /// Forget what was learnt about what is opened after which letters.
    Forget,
    /// The window with the wallpapers.
    Walls,
    /// One of `items::COMMANDS`, or beyond them a switch of Windows (`DARK`).
    Run(usize),
}

/// The dark mode of Windows, among the actions.
const DARK: usize = 1000;

/// The actions of the dock that the search offers too; the others are there as programs, pages or by themselves.
const ACTIONS: [&str; 11] = ["desktop", "windows", "tiling", "shot", "play", "next", "back", "mute", "off", "awake", "run"];

/// Other names of Windows' own programs: what people call them in Arabic while Windows speaks English, and the other way
/// round. All names on a line mean the same program.
const NAMES: [&[&str]; 30] = [
    &["notepad", "المفكرة"],
    &["calculator", "calc", "الحاسبة", "آلة حاسبة", "الآلة الحاسبة"],
    &["settings", "الإعدادات", "الضبط"],
    &["paint", "mspaint", "الرسام"],
    &["photos", "الصور", "صور microsoft", "microsoft photos"],
    &["camera", "الكاميرا"],
    &["clock", "الساعة", "المنبه", "المنبهات", "alarms & clock"],
    &["calendar", "التقويم"],
    &["mail", "البريد"],
    &["weather", "الطقس"],
    &["maps", "الخرائط"],
    &["snipping tool", "snippingtool", "أداة القص", "أداة القطع", "لقطة الشاشة"],
    &["task manager", "taskmgr", "إدارة المهام", "مدير المهام"],
    &["control panel", "لوحة التحكم"],
    &["file explorer", "مستكشف الملفات"],
    &["command prompt", "موجه الأوامر", "cmd"],
    &["terminal", "المحطة الطرفية", "windows terminal", "wt"],
    &["microsoft store", "المتجر", "متجر microsoft"],
    &["sound recorder", "مسجل الصوت", "voice recorder"],
    &["media player", "مشغل الوسائط"],
    &["remote desktop connection", "اتصال سطح المكتب البعيد"],
    &["disk cleanup", "تنظيف القرص"],
    &["registry editor", "محرر السجل", "regedit"],
    &["character map", "خريطة الأحرف", "مخطط توزيع الأحرف"],
    &["magnifier", "المكبر", "العدسة المكبرة"],
    &["narrator", "الراوي"],
    &["on-screen keyboard", "لوحة المفاتيح على الشاشة"],
    &["sticky notes", "الملاحظات الملصقة"],
    &["windows security", "أمن windows", "أمان windows", "windows defender"],
    &["microsoft edge", "المتصفح"],
];

/// The other names of the program with this one, in small letters.
fn also(lower: &str) -> &'static [&'static str] {
    let own = crate::words::letters(lower);
    NAMES.iter().find(|n| n.iter().any(|n| crate::words::letters(n) == own)).map_or(&[], |n| *n)
}

/// How well one of the other names fits; in Arabic also without the article.
fn fits_also(names: &[&str], typed: &str) -> Option<i32> {
    names.iter().flat_map(|n| [Some(*n), n.strip_prefix("ال")]).flatten().filter_map(|n| fits(n, typed).filter(|f| *f > SOUNDS).map(|f| f + if same(n, typed) { WHOLE } else { 0 })).max()
}

/// What a name gets on top when it was typed in full: that is what was meant.
const WHOLE: i32 = 200;

fn same(name: &str, typed: &str) -> bool {
    crate::words::letters(name) == crate::words::letters(typed)
}

/// An address of the web typed or pasted: with its beginning, or as people write one.
fn address(typed: &str) -> Option<String> {
    let typed = typed.trim();
    let low = typed.to_lowercase();
    if typed.contains(char::is_whitespace) || typed.contains('"') {
        return None;
    }
    for begin in ["https://", "http://"] {
        if let Some(rest) = low.strip_prefix(begin) {
            return rest.starts_with(|c: char| c.is_alphanumeric()).then(|| typed.to_string());
        }
    }
    let host = low.split(['/', '?', '#', ':']).next().unwrap_or("");
    let (name, end) = host.rsplit_once('.')?;
    const ENDS: [&str; 34] = ["com", "org", "net", "io", "ai", "app", "dev", "gov", "edu", "co", "me", "info", "tv", "sa", "ae", "eg", "kw", "qa", "bh", "om", "jo", "uk", "de", "fr", "es", "it", "nl", "ca", "au", "in", "us", "eu", "tools", "design"];
    let good = |p: &str| !p.is_empty() && !p.starts_with('-') && p.chars().all(|c| c.is_alphanumeric() || c == '-');
    (name.split('.').all(good) && (ENDS.contains(&end) || low.starts_with("www.") && good(end))).then(|| format!("https://{typed}"))
}

/// A place on this PC typed or pasted as its path, "%appdata%" and the like included: where it is, and whether it is a
/// folder. A place in the network is not asked for: that could take long.
fn place(typed: &str) -> Option<(String, bool)> {
    let mut path = typed.trim().trim_matches('"').replace('/', "\\");
    if let Some((name, rest)) = path.strip_prefix('%').and_then(|p| p.split_once('%')) {
        path = std::env::var(name).ok()? + rest;
    }
    if path.starts_with("\\\\") {
        return (path.trim_matches('\\').len() > 1).then(|| (path, true));
    }
    let mut begin = path.chars();
    if !begin.next()?.is_ascii_alphabetic() || begin.next() != Some(':') {
        return None;
    }
    if path.len() == 2 {
        path.push('\\');
    }
    let about = std::fs::metadata(&path).ok()?;
    let path = if path.len() > 3 { path.trim_end_matches('\\').to_string() } else { path };
    Some((path, about.is_dir()))
}

/// What a press does on the menu before anything is typed.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Hit {
    /// One of the grid, by its place in it.
    Grid(usize),
    File(usize),
    Place(usize),
    Tile(usize),
    Every,
    Power(usize),
    Yours,
    Walls,
    Settings,
    /// The tile shows the widget before (false) or after (true) the one it shows now.
    Turn(usize, bool),
}

const PLACES: [(&str, u16, &GUID); 6] = [
    ("Documents", 0xE8A5, &FOLDERID_Documents),
    ("Downloads", 0xE896, &FOLDERID_Downloads),
    ("Pictures", 0xE91B, &FOLDERID_Pictures),
    ("Music", 0xE8D6, &FOLDERID_Music),
    ("Videos", 0xE714, &FOLDERID_Videos),
    ("Desktop", 0xE8FC, &FOLDERID_Desktop),
];

/// The files opened last, newest first, as Windows keeps them: their names and where they are.
fn lately() -> Vec<(String, String)> {
    let folder = join(&known_folder(&FOLDERID_Recent), "");
    let mut found = Vec::new();
    let Ok(list) = std::fs::read_dir(folder.trim_end_matches('\\')) else { return found };
    let mut links: Vec<_> = list.flatten().filter(|f| f.file_name().to_string_lossy().to_lowercase().ends_with(".lnk")).filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f.path().to_string_lossy().into_owned()))).collect();
    links.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, link) in links.into_iter().take(40) {
        let target = crate::tasks::leads(&link);
        if !target.is_empty() && std::fs::metadata(&target).is_ok_and(|m| m.is_file()) && !found.iter().any(|f: &(String, String)| f.1 == target) {
            found.push((leaf(&target).to_string(), target));
            if found.len() == 6 {
                break;
            }
        }
    }
    found
}

/// What the card offers for the chosen result.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Way {
    /// What Enter does.
    Enter,
    /// Start the program with the rights of an administrator. Windows asks first.
    Admin,
    /// Show the file in its folder.
    Where,
    /// Put the file's whole path on the clipboard.
    Path,
    /// Keep it among the pinned ones on the menu, or take it from there.
    Pin,
}

/// What can be done with a result: a sign, the words, the keys for it.
fn ways(found: &Found, pins: &[String]) -> Vec<(u16, &'static str, &'static str, Way)> {
    let mut ways = match &found.act {
        // A program whose name in the list of Windows is the path of its file can also show where that file lies.
        Do::Open(what) if what.starts_with("shell:AppsFolder\\") && program_file(what).is_some() => {
            vec![(0xE8A7, "Open", "Enter", Way::Enter), (0xE7EF, "Open as administrator", "Ctrl Shift Enter", Way::Admin), (0xE838, "Open file location", "Ctrl Enter", Way::Where)]
        }
        Do::Open(what) if what.starts_with("shell:AppsFolder\\") => vec![(0xE8A7, "Open", "Enter", Way::Enter), (0xE7EF, "Open as administrator", "Ctrl Shift Enter", Way::Admin)],
        Do::Open(what) if what.contains(":\\") || what.starts_with("\\\\") => vec![(0xE8A7, "Open", "Enter", Way::Enter), (0xE838, "Open file location", "Ctrl Enter", Way::Where), (glyph::COPY, "Copy path", "", Way::Path)],
        Do::Open(_) => vec![(0xE8A7, "Open", "Enter", Way::Enter)],
        Do::Copy(_) => vec![(glyph::COPY, "Copy", "Enter", Way::Enter)],
        Do::Timer(_) => vec![(0xE916, "Start", "Enter", Way::Enter)],
        _ => vec![(glyph::CHECK, "Choose", "Enter", Way::Enter)],
    };
    // What can be opened can be kept on the menu.
    if let Do::Open(what) = &found.act && (what.starts_with("shell:AppsFolder\\") || what.contains(":\\") || what.starts_with("\\\\")) {
        ways.push(if pins.iter().any(|p| p.eq_ignore_ascii_case(what)) { (0xE77A, "Unpin from the menu", "Ctrl P", Way::Pin) } else { (0xE718, "Pin to the menu", "Ctrl P", Way::Pin) });
    }
    ways
}

/// Starts a program as an administrator. Windows shows its own question first.
fn open_as_administrator(what: &str) {
    let (file, verb) = (h(what), h("runas"));
    let mut info = SHELLEXECUTEINFOW { cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_ASYNCOK | SEE_MASK_FLAG_NO_UI, lpVerb: PCWSTR(verb.as_ptr()), lpFile: PCWSTR(file.as_ptr()), nShow: SW_SHOWNORMAL.0, ..Default::default() };
    unsafe { _ = ShellExecuteExW(&mut info) }
}

/// A colour, this much there.
fn faded(color: Color, much: f32) -> Color {
    Color { a: color.a * much.clamp(0., 1.), ..color }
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
/// The file of a program from the list of Windows, when its name there is the path of that file and the file is there.
fn program_file(what: &str) -> Option<&str> {
    let path = what.strip_prefix("shell:AppsFolder\\")?;
    let whole = path.len() > 3 && path.as_bytes()[1] == b':' && path.as_bytes()[2] == b'\\';
    (whole && std::path::Path::new(path).is_file()).then_some(path)
}

#[derive(Clone, Default)]
pub struct Program {
    pub name: String,
    pub id: String,
    pub lower: String,
    /// What else it is called.
    also: &'static [&'static str],
    /// The name of its file, as many know it by heart: "charmap", "msconfig".
    file: String,
}

/// The name of a program's file without its ending, when this is one.
fn stem(path: &str) -> Option<String> {
    let low = leaf(path).to_lowercase();
    low.strip_suffix(".exe").filter(|n| n.len() > 1).map(String::from)
}

/// How well the name of a program's file fits: typed in full, or its beginning.
fn fits_file(file: &str, typed: &str) -> Option<i32> {
    if file.is_empty() || typed.chars().count() < 3 { None } else if file == typed { Some(500 + WHOLE - 10) } else { file.starts_with(typed).then_some(330) }
}

/// What Windows+R would start by this name: a program, a console or a page of the control panel. And whether it opens a
/// window of its own, not one of text that is gone at once.
fn command(typed: &str) -> Option<(String, bool)> {
    if typed.len() < 3 || !typed.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')) || typed.starts_with('.') || typed.contains("..") {
        return None;
    }
    let windows = std::env::var("SystemRoot").ok()?;
    let ends: &[&str] = if [".exe", ".msc", ".cpl"].iter().any(|e| typed.ends_with(e)) { &[""] } else { &[".exe", ".msc", ".cpl"] };
    for end in ends {
        for folder in [format!("{windows}\\System32"), windows.clone()] {
            let path = format!("{folder}\\{typed}{end}");
            if std::fs::metadata(&path).is_ok_and(|m| m.is_file()) {
                let shows = !path.ends_with(".exe") || has_window(&path);
                return Some((path, shows));
            }
        }
    }
    let name = format!("{}.exe", typed.strip_suffix(".exe").unwrap_or(typed));
    let path = program_path(&name)?;
    let shows = has_window(&path);
    Some((path, shows))
}

/// Where a program that told Windows its short name lies.
fn program_path(name: &str) -> Option<String> {
    use windows::Win32::System::Registry::*;
    let key = h(&format!("Software\\Microsoft\\Windows\\CurrentVersion\\App Paths\\{name}"));
    [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].into_iter().find_map(|root| {
        let (mut out, mut size) = ([0u16; 1024], 2048u32);
        let got = unsafe { RegGetValueW(root, &key, None, RRF_RT_REG_SZ, None, Some(out.as_mut_ptr() as *mut _), Some(&mut size)) };
        let path = text(&out).trim_matches('"').to_string();
        (got == ERROR_SUCCESS && std::path::Path::new(&path).is_file()).then_some(path)
    })
}

/// Read from the head of its file: a program with windows, not one of the command line.
fn has_window(path: &str) -> bool {
    use std::io::Read;
    let mut head = [0u8; 1024];
    let Ok(got) = std::fs::File::open(path).and_then(|mut f| f.read(&mut head)) else { return false };
    let at = u32::from_le_bytes([head[60], head[61], head[62], head[63]]) as usize;
    got > at + 93 && head[at + 92] == 2
}

/// Kept stands in the place of File Explorer and is in the list, so it is what a search for the file explorer finds.
fn kept_there(all: &[Program]) -> bool {
    kept_stands_in().is_some() && all.iter().any(|p| p.lower == "kept")
}

/// What people type for a file explorer.
const FILE_EXPLORER: [&str; 4] = ["file explorer", "windows explorer", "files", "مستكشف الملفات"];

/// How the list of Windows names its own file explorer.
const EXPLORER_ID: &str = "Microsoft.Windows.Explorer";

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
            let also = also(&lower);
            // Windows tells where a shortcut leads, and often names the program by its file.
            const LEADS: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xB9B4B3FC_2B51_4A42_B5D8_324146AFCF25), pid: 2 };
            let leads = item.cast::<IShellItem2>().and_then(|i| i.GetString(&LEADS)).map_or(String::new(), owned);
            // A shortcut that starts something with words of its own (a folder in the file explorer, a prompt with its
            // settings) is not the program of that name.
            const WORDS: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x436F2667_14E2_4FEB_B30A_146C53B5B674), pid: 100 };
            let with_words = item.cast::<IShellItem2>().and_then(|i| i.GetString(&WORDS)).map_or(String::new(), owned);
            let file = if id.eq_ignore_ascii_case(EXPLORER_ID) { "explorer".into() } else if !with_words.trim().is_empty() { String::new() } else { stem(&leads).or_else(|| stem(&id)).unwrap_or_default() };
            found.push(Program { name, id, lower, also, file });
        }
    }
    found.sort_by(|a, b| a.lower.cmp(&b.lower));
    // The same program listed twice under one name shows once.
    found.dedup_by(|a, b| a.id == b.id || a.lower == b.lower);
    // While Kept stands in its place, the file explorer of Windows steps back.
    if kept_there(&found) {
        found.retain(|p| p.lower != "file explorer" && !p.id.eq_ignore_ascii_case(EXPLORER_ID));
    }
    found
}

/// The hint over an app in the grid: its clock, how long the mouse rests before it comes, and how long it fades in.
const HINT: usize = 8;
const HINT_AFTER: u64 = 450;
const HINT_COMES: u64 = 140;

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

/// What the card says before each of them: the sign, the question, what will happen, the word on the button.
const ASKS: [(u16, &str, &str, &str); 5] = [
    (0xE72E, "Lock this PC?", "Your apps stay open. Sign in to continue.", "Lock"),
    (0xE708, "Put this PC to sleep?", "Your apps stay open and the PC uses very little power.", "Sleep"),
    (0xE777, "Restart this PC?", "All apps will close. Save your work first.", "Restart"),
    (0xE7E8, "Shut down this PC?", "All apps will close. Save your work first.", "Shut down"),
    (0xF3B1, "Sign out of this PC?", "All apps will close. Save your work first.", "Sign out"),
];
const POWER: [(&str, u16, &str); 5] = [("Lock", 0xE72E, "lock"), ("Sleep", 0xE708, "sleep"), ("Restart", 0xE777, "restart reboot"), ("Shut down", 0xE7E8, "shut down shutdown power off"), ("Sign out", 0xF3B1, "sign out signout log out logout log off logoff")];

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
    /// "200 + 15%" means 15 percent of the 200, as on every calculator: so much of what stands before, if that is all.
    fn share(&mut self) -> Option<f64> {
        let before = self.rest;
        self.space();
        let end = self.rest.iter().position(|c| !c.is_ascii_digit() && *c != b'.').unwrap_or(self.rest.len());
        let part: Option<f64> = std::str::from_utf8(&self.rest[..end]).ok().and_then(|n| n.parse().ok());
        self.rest = &self.rest[end..];
        if self.eat("%") {
            self.space();
            if matches!(self.rest.first(), None | Some(b'+' | b'-' | b')')) {
                return part.map(|p| p / 100.);
            }
        }
        self.rest = before;
        None
    }
    fn sum(&mut self) -> Option<f64> {
        let mut v = self.product()?;
        loop {
            if self.eat("+") {
                v += match self.share() { Some(part) => v * part, None => self.product()? };
            } else if self.eat("-") {
                v -= match self.share() { Some(part) => v * part, None => self.product()? };
            } else {
                return Some(v);
            }
        }
    }
}

/// What a sum comes to, written the short way. None: this is not a sum.
pub fn sum(typed: &str) -> Option<String> {
    // Nobody writes a sum this long; a pasted text full of brackets would be looked into without end.
    if typed.len() > 300 {
        return None;
    }
    let plain = crate::words::figures(typed).to_lowercase().replace('×', "*").replace('÷', "/").replace(',', "");
    // "= 2 + 3" and "2 + 3 =", as on a calculator.
    let plain = plain.trim().trim_start_matches('=').trim_end_matches('=');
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
    let lower = crate::words::figures(typed).trim().to_lowercase();
    let rest = ["timer", "focus", "مؤقت", "موقت"].iter().find_map(|w| lower.strip_prefix(w))?.trim();
    // "timer 1:30", as on the timer itself.
    if rest.contains(':') {
        return crate::timer::read(rest).map(|long| long / 1000).filter(|s| (1..=86400).contains(s));
    }
    let end = rest.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(rest.len());
    let amount: f64 = rest[..end].parse().ok()?;
    let each = match rest[end..].trim() {
        "" | "m" | "min" | "mins" | "minute" | "minutes" | "دقيقة" | "دقائق" | "دقيقه" | "دقايق" => 60.,
        "s" | "sec" | "secs" | "second" | "seconds" | "ثانية" | "ثانيه" | "ثواني" | "ثوان" => 1.,
        "h" | "hr" | "hour" | "hours" | "ساعة" | "ساعه" | "ساعات" => 3600.,
        _ => return None,
    };
    let seconds = (amount * each) as u64;
    (1..=86400).contains(&seconds).then_some(seconds)
}

fn length(seconds: u64) -> String {
    if crate::words::arabic() {
        return match seconds {
            3600 => crate::words::said("1 hour").into_owned(),
            s if s % 3600 == 0 => crate::words::count("{} hours", s / 3600),
            s if s % 60 == 0 => crate::words::count("{} minutes", s / 60),
            s => format!("{s} ثانية"),
        };
    }
    match seconds {
        s if s % 3600 == 0 => format!("{} hour{}", s / 3600, if s == 3600 { "" } else { "s" }),
        s if s % 60 == 0 => format!("{} minute{}", s / 60, if s == 60 { "" } else { "s" }),
        s => format!("{s} seconds"),
    }
}

// ---------------------------------------------------------------- finding what is meant

/// How a name sounds, roughly, in Latin letters without vowels: "WhatsApp" and "واتساب" both give "wtsb". So a
/// program is found by its name written in Arabic letters, and by a name typed carelessly.
pub fn sound(text: &str) -> String {
    let mut latin = String::new();
    for (n, c) in text.to_lowercase().chars().enumerate() {
        let said = match c {
            'و' if n == 0 => "w",
            'و' | 'ي' | 'ا' | 'أ' | 'إ' | 'آ' | 'ى' | 'ة' | 'ع' | 'ء' | 'ئ' | 'ؤ' | 'ح' | 'ه' => "a",
            'ب' | 'پ' => "b",
            'ت' | 'ط' | 'ث' => "t",
            'ج' | 'غ' | 'گ' | 'چ' => "j",
            'خ' | 'ك' | 'ق' => "k",
            'د' | 'ض' | 'ذ' => "d",
            'ر' => "r",
            'ز' | 'س' | 'ص' | 'ظ' | 'ش' => "s",
            'ف' | 'ڤ' => "f",
            'ل' => "l",
            'م' => "m",
            'ن' => "n",
            _ => "",
        };
        latin.push_str(said);
        if c.is_ascii_alphanumeric() {
            latin.push(c);
        }
    }
    let letters: Vec<char> = latin.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < letters.len() {
        let (c, next) = (letters[i], letters.get(i + 1).copied().unwrap_or(' '));
        let said: &str = match c {
            'p' if next == 'h' => "f",
            'c' if matches!(next, 'e' | 'i' | 'y') => "s",
            'c' | 'q' | 'k' => "k",
            'x' => "ks",
            'g' | 'j' => "j",
            'z' | 's' => "s",
            'p' | 'b' => "b",
            'v' | 'f' => "f",
            'w' if i == 0 => "w",
            'a' | 'e' | 'i' | 'o' | 'u' | 'y' | 'h' | 'w' => "",
            'd' => "d",
            't' => "t",
            'r' => "r",
            'l' => "l",
            'm' => "m",
            'n' => "n",
            _ => "",
        };
        for s in said.chars() {
            if !out.ends_with(s) {
                out.push(s);
            }
        }
        if c.is_ascii_digit() {
            out.push(c);
        }
        i += 1;
    }
    out
}

/// What was typed, had the keyboard been set to the other language: Arabic keys read as the Latin letters on them.
pub fn other_keys(text: &str) -> String {
    const KEYS: [(char, char); 31] = [
        ('ض', 'q'), ('ص', 'w'), ('ث', 'e'), ('ق', 'r'), ('ف', 't'), ('غ', 'y'), ('ع', 'u'), ('ه', 'i'), ('خ', 'o'), ('ح', 'p'), ('ش', 'a'), ('س', 's'), ('ي', 'd'), ('ب', 'f'), ('ل', 'g'), ('ا', 'h'),
        ('ت', 'j'), ('ن', 'k'), ('م', 'l'), ('ئ', 'z'), ('ء', 'x'), ('ؤ', 'c'), ('ر', 'v'), ('ى', 'n'), ('ة', 'm'), ('و', ','), ('ز', '.'), ('ظ', '/'), ('ك', ';'), ('ط', '\''), ('ج', '['),
    ];
    text.chars().map(|c| KEYS.iter().find(|k| k.0 == c).map_or(c, |k| k.1)).collect()
}

/// One letter wrong, missing or too many at the start of the name still counts, from four letters on.
fn near(typed: &str, name: &str) -> bool {
    let (t, n): (Vec<char>, Vec<char>) = (typed.chars().collect(), name.chars().collect());
    if t.len() < 4 {
        return false;
    }
    (t.len() - 1..=t.len() + 1).any(|len| {
        let n = &n[..len.min(n.len())];
        let mut row: Vec<usize> = (0..=n.len()).collect();
        for (i, a) in t.iter().enumerate() {
            let mut before = row[0];
            row[0] = i + 1;
            for (j, b) in n.iter().enumerate() {
                let now = (before + (a != b) as usize).min(row[j] + 1).min(row[j + 1] + 1);
                before = row[j + 1];
                row[j + 1] = now;
            }
        }
        row[n.len()] <= 1
    })
}

/// The points of a name that only sounds like what was typed.
const SOUNDS: i32 = 200;

/// How well a name fits what was typed. None: not at all.
fn fits(name: &str, typed: &str) -> Option<i32> {
    let (name, typed) = (&*crate::words::letters(name), &*crate::words::letters(typed));
    if name.starts_with(typed) {
        Some(500)
    } else if name.split(|c: char| !c.is_alphanumeric()).any(|word| word.starts_with(typed)) {
        Some(420)
    } else if name.contains(typed) {
        Some(320)
    } else if typed.contains(' ') && typed.split_whitespace().all(|t| name.split(|c: char| !c.is_alphanumeric()).any(|word| word.starts_with(t))) {
        // "visual code" for "Visual Studio Code": each word begins one of the name.
        Some(310)
    } else if near(typed, name) {
        Some(220)
    } else {
        let said = sound(typed);
        // Two consonants begin half of all names: they must be the whole of it, as in "زوم" and "Zoom".
        let alike = |name: &str| if said.chars().count() > 2 { sound(name).starts_with(&said) } else { sound(name) == said };
        (said.chars().count() >= 2 && (alike(name) || name.split(|c: char| !c.is_alphanumeric()).any(|word| word.len() > 2 && alike(word)))).then_some(SOUNDS)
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
            found.push((crate::words::letters(&name.to_lowercase()).into_owned(), path));
            if found.len() >= 60_000 {
                return found;
            }
        }
    }
    found
}

// ---------------------------------------------------------------- the window

#[derive(Clone, Copy)]
struct Grown {
    way: pour::Way,
    from: Rect,
    round: f32,
    clock: f32,
    small: Rect,
    /// Since when it leaves the board's shape for the small one, which is where it goes back to.
    since: u64,
    origin: Dot,
    /// It comes from behind the top edge of its screen and goes back there.
    hangs: bool,
    apart: bool,
}

/// What the compositor moves while Start comes out of the notch and goes back into it.
#[derive(Clone, Copy)]
enum On {
    /// The ground, its edge and the line around it.
    Shape(Piece),
    Pill(Rect),
    /// Everything Start shows.
    All,
    Clock,
}

struct OnWay {
    shape: Rect,
    round: f32,
    clock: Dot,
    size: f32,
    clear: f32,
}

struct Staged {
    opens: bool,
    on: Vec<(On, Rect)>,
    /// So many pictures ago the window drew itself: it can take over.
    drawn: Option<u32>,
}

struct Find {
    staged: Option<Staged>,
    /// Something on it changed since it was drawn.
    stale: std::cell::Cell<bool>,
    /// What the four tiles show, by the names in `settings::TILES`, and which one changed last and when.
    tiles: Vec<String>,
    turned: (usize, u64),
    hwnd: HWND,
    canvas: Canvas,
    /// The screen it was asked for on.
    screen: Screen,
    look: Look,
    square: bool,
    typed: String,
    all: Vec<Program>,
    files: Vec<(String, String)>,
    uses: HashMap<String, u32>,
    found: Vec<Found>,
    chosen: usize,
    /// Where the bright ground of the chosen line is right now, in lines: it slides to the chosen one.
    slid: f32,
    slid_at: u64,
    /// Since when the results are listed (they come one after another), which result the card shows and since when.
    listed: u64,
    carded: String,
    card_at: u64,
    /// Where the results end and the card begins, where a press on the card does what, and which is under the mouse.
    split: f32,
    /// Where each result was drawn, so that the pointer always finds the one it is on.
    lines: Vec<Rect>,
    acts: Vec<(Rect, Way)>,
    hot_way: Option<usize>,
    /// The chip that closes the window.
    esc: Rect,
    armed: bool,
    pictures: HashMap<String, Picture>,
    icons: HashMap<String, ID2D1Bitmap>,
    copied: bool,
    /// Where a press does what, before anything is typed.
    zones: Vec<(Rect, Hit)>,
    hot: Option<Hit>,
    /// The arrows or Tab went there, not the mouse, which stands at the point beside it since then.
    keyed: bool,
    over: Dot,
    /// Since when the mouse rests on it: a moment later a hint says what the other button does.
    rested: u64,
    /// All programs are shown, from this row on.
    every: bool,
    first: usize,
    lately: Vec<(String, String)>,
    pinned: Vec<String>,
    /// What was opened after which letters: how often, and when last (seconds since 1970).
    habits: HashMap<(String, String), (u32, u64)>,
    /// The person's own words for programs.
    shortcuts: HashMap<String, String>,
    /// When it began to come up and, if it is leaving, since when. In `ticks`.
    born: u64,
    gone: u64,
    /// Where the window rests once it has come up.
    rest: (i32, i32),
    top: bool,
    /// The window itself keeps one size, the tallest the surface may get. The surface is as tall as what it shows and
    /// keeps the edge by the bar: how tall it may get, how tall it is now and wants to be, when that was last
    /// reckoned, and where on the window it lies.
    cap: f32,
    tall: f32,
    aim: f32,
    tall_at: u64,
    panel: Rect,
    /// It is the notch, grown: how far, out of which shape on this window and how round that was, how big the clock was
    /// in it, and where on the window what it shows begins. `None`: it is a surface of its own beside the bar.
    notch: Option<Grown>,
    /// Lock, sleep, restart or shut down was asked for: a card asks first. Where its two buttons are (cancel, do it).
    power: Option<usize>,
    ask: [Rect; 2],
    /// The line one types into, and where it is.
    field: crate::field::Field,
    line: Rect,
    /// What the person pinned to the menu, in their order: programs as Windows names them, files and folders by path.
    menu: Vec<String>,
    /// What the grid shows right now: what a press opens.
    shown: Vec<String>,
    /// The result whose menu is up.
    /// Where the mouse went down. Let go on something else, nothing was meant.
    went: Option<Dot>,
    menu_on: Option<Do>,
}

thread_local! {
    /// Where its glass is on the screen, and how round.
    static GLASS: std::cell::Cell<Option<(RECT, f32)>> = const { std::cell::Cell::new(None) };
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
        if !crate::field::clipboard() {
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
        self.stale.set(true);
        unsafe { _ = InvalidateRect(Some(self.hwnd), None, false) }
    }

    fn visible(&self) -> bool {
        self.gone == 0 && unsafe { IsWindowVisible(self.hwnd).as_bool() }
    }

    /// How far it has come up: 0 not there, 1 at rest.
    fn risen(&self) -> f32 {
        if self.gone > 0 { crate::rules::left(ticks() - self.gone) } else { crate::peek::ease((ticks() - self.born) as f32 / 240.) }
    }

    /// One step of coming or going. False: nothing moves any more.
    fn rise(&mut self) -> bool {
        let now = ticks();
        let coming = !self.typed.is_empty() && (now.saturating_sub(self.listed) < 700 || now.saturating_sub(self.card_at) < 200);
        // At the start the groups go on arriving a little after the window has come up.
        let arriving = self.typed.is_empty() && now.saturating_sub(self.born) < 450;
        self.carry_on(now);
        if let Some(g) = &mut self.notch {
            let aim = if self.gone > 0 { 0. } else { 1. };
            if rules::still() {
                g.way.at = aim;
            }
            let moves = g.way.step(now, aim, if self.gone > 0 { pour::SHUT } else { QUICK });
            if self.gone > 0 && !moves {
                self.gone = 0;
                GLASS.set(None);
                crate::notch::back();
                unsafe { _ = ShowWindow(self.hwnd, SW_HIDE) }
                if self.staged.take().is_some() {
                    self.canvas.stage_leave();
                }
                return false;
            }
            let since = g.since;
            let own = now - self.turned.1 < 240 || self.slid != self.chosen as f32 || self.tall != self.aim || coming || arriving;
            // On its way out nothing on it changes any more.
            if self.staged.as_ref().is_none_or(|s| s.drawn.is_some()) || own && self.gone == 0 {
                self.redraw();
            }
            return moves || own || self.staged.is_some() || now.saturating_sub(since) < 400;
        }
        let risen = self.risen();
        if self.gone > 0 && risen <= 0. {
            self.gone = 0;
            unsafe { _ = ShowWindow(self.hwnd, SW_HIDE) }
            return false;
        }
        let far = ((1. - risen) * 18. * self.canvas.scale()) as i32;
        unsafe {
            _ = SetWindowPos(self.hwnd, None, self.rest.0, self.rest.1 + if self.top { -far } else { far }, 0, 0, SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER);
        }
        self.redraw();
        self.gone > 0 || risen < 1. || now - self.turned.1 < 240 || self.slid != self.chosen as f32 || self.tall != self.aim || coming || arriving
    }

    /// What the start shows below the tiles, so that it fits: how many rows of programs, how many of files, and how
    /// tall all of it is.
    fn plan(&self) -> (usize, usize, f32) {
        if self.look.mac {
            // Nothing but the programs, in a calm grid, and the foot.
            let tall = |rows: usize| FIELD + MAC_GAP + 14. + 30. + rows as f32 * MAC_CELL + 8. + 12. + STRIP + PAD;
            let rows = [3, 2].into_iter().find(|r| tall(*r) <= self.cap).unwrap_or(1);
            return (rows, 0, tall(rows).min(self.cap));
        }
        let files = self.lately.len().div_ceil(2).min(2);
        let tall = |pinned: usize, recent: usize| FIELD + PAD + TILE + PAD + 30. + pinned as f32 * CELL + 8. + if recent > 0 { 26. + recent as f32 * LATELY + 10. } else { 0. } + 34. + PAD + STRIP + PAD;
        [(2, files), (2, files.min(1)), (2, 0)].into_iter().find(|p| tall(p.0, p.1) <= self.cap).map_or((1, 0, tall(1, 0).min(self.cap)), |p| (p.0, p.1, tall(p.0, p.1)))
    }

    /// How tall the surface wants to be for what it shows now.
    fn needed(&self) -> f32 {
        if self.typed.is_empty() {
            return self.plan().2;
        }
        // At least five lines, so that it does not jump at every letter, and room for the card with the most to offer.
        let most = self.found.iter().map(|f| ways(f, &self.menu).len()).max().unwrap_or(0);
        let card = if self.found.is_empty() { 0. } else { 150. + most as f32 * WAY + 12. };
        (FIELD + 8. + (self.found.len().max(5) as f32 * ROW).max(card) + 8. + FOOT + if self.look.mac { MAC_GAP } else { 0. }).min(self.cap)
    }

    /// What the grid shows, as what a press opens and its name: all programs by name, or what was pinned to the menu
    /// and after it the programs opened most from here.
    fn grid(&self) -> Vec<(String, String)> {
        let program = |i: usize| (format!("shell:AppsFolder\\{}", self.all[i].id), self.all[i].name.clone());
        if self.every {
            return (0..self.all.len()).map(program).collect();
        }
        let mut grid: Vec<(String, String)> = Vec::new();
        // While Kept stands in its place, every pin of Windows' own file explorer stands for Kept, whichever way it
        // was written: as Windows lists it, or as a shortcut.
        let kept = if kept_there(&self.all) { self.all.iter().position(|p| p.lower == "kept") } else { None };
        let explorer = |pin: &str| {
            let name = leaf(pin).to_lowercase();
            name == "file explorer.lnk" || name == "explorer.exe" || name == EXPLORER_ID.to_lowercase()
        };
        for pin in &self.menu {
            if let Some(i) = kept.filter(|_| explorer(pin)) {
                grid.push(program(i));
                continue;
            }
            match pin.strip_prefix("shell:AppsFolder\\") {
                Some(id) => {
                    if let Some(i) = self.all.iter().position(|p| p.id.eq_ignore_ascii_case(id)) {
                        grid.push(program(i));
                    }
                }
                None => {
                    // A file is known by its name, not by its kind.
                    let name = leaf(pin);
                    let end = [".lnk", ".exe", ".url"].iter().find(|e| name.to_lowercase().ends_with(**e)).map_or(0, |e| e.len());
                    grid.push((pin.clone(), name[..name.len() - end].to_string()));
                }
            }
        }
        let mut seen = Vec::new();
        grid.retain(|g| !seen.contains(&g.0) && { seen.push(g.0.clone()); true });
        // What was opened most from here comes next; before anything was, what is pinned to the taskbar.
        let mut rest: Vec<usize> = (0..self.all.len()).collect();
        rest.sort_by_key(|&i| std::cmp::Reverse((self.uses.get(&self.all[i].id).copied().unwrap_or(0), self.pinned.contains(&self.all[i].lower))));
        for i in rest {
            let item = program(i);
            if !grid.iter().any(|g| g.0.eq_ignore_ascii_case(&item.0)) && !(kept.is_some() && explorer(&item.0)) {
                grid.push(item);
            }
        }
        grid.truncate(self.plan().0 * COLUMNS);
        grid
    }

    /// Over the app the mouse rests on: what the other mouse button does with it.
    fn hint(&self, zones: &[(Rect, Hit)], whole: Rect) {
        let Some(Hit::Grid(n)) = self.hot.filter(|_| !self.keyed) else { return };
        let come = ticks().saturating_sub(self.rested).saturating_sub(HINT_AFTER) as f32 / HINT_COMES as f32;
        let (Some(what), Some(cell)) = (self.shown.get(n), zones.iter().find(|z| z.1 == Hit::Grid(n)).map(|z| z.0)) else { return };
        if come <= 0. || self.gone > 0 {
            return;
        }
        let words = if self.menu.iter().any(|p| p.eq_ignore_ascii_case(what)) { "Right-click to unpin" } else { "Right-click to pin" };
        let (look, high) = (self.look, 26.);
        let half = self.canvas.measure(&crate::words::said(words), Font::Small) / 2. + 12.;
        let middle = ((cell.l + cell.r) / 2.).between(whole.l + PAD + half, whole.r - PAD - half);
        let plate = rect(middle - half, cell.t - high + 2., middle + half, cell.t + 2.);
        let round = if self.square { 0. } else { high / 2. };
        self.canvas.part(crate::peek::ease(come.min(1.)), 0.);
        self.canvas.fill(plate, alpha(crate::look::ground(&look), 1.), round);
        self.canvas.stroke(plate, look.line, round, 1.);
        self.canvas.text_in(words, plate, Font::Small, look.text, Align::Center, false);
        self.canvas.part(1., 0.);
    }

    /// Keeps this among the pinned ones on the menu, or takes it from there.
    fn pin(&mut self, what: &str) {
        match self.menu.iter().position(|p| p.eq_ignore_ascii_case(what)) {
            Some(at) => _ = self.menu.remove(at),
            None => self.menu.push(what.to_string()),
        }
        _ = crate::base::keep(join(&folder(), "menu.txt"), self.menu.join("\r\n"));
    }

    fn want(&mut self, wanted: Vec<String>) {
        let size = (52. * self.canvas.scale()).round() as i32;
        let wanted: Vec<String> = wanted.into_iter().filter(|p| !p.is_empty() && !self.pictures.contains_key(p)).collect();
        for p in &wanted {
            self.pictures.insert(p.clone(), Picture::default());
        }
        tasks::want_icons(Win::of(self.hwnd), WM_ICON, wanted, size);
    }

    fn picture(&mut self, path: &str) -> Option<ID2D1Bitmap> {
        if !self.icons.contains_key(path)
            && let Some(made) = self.pictures.get(path).filter(|p| !p.pixels.is_empty()).and_then(|p| self.canvas.bitmap(&crate::tasks::adapted(p, self.look.dark)))
        {
            self.icons.insert(path.to_string(), made);
        }
        self.icons.get(path).cloned()
    }

    fn launch(&mut self, what: &str) {
        if let Some(id) = what.strip_prefix("shell:AppsFolder\\") {
            *self.uses.entry(id.to_string()).or_insert(0) += 1;
            let mut lines: Vec<String> = self.uses.iter().map(|(id, n)| format!("{n}\t{id}")).collect();
            lines.sort();
            _ = crate::base::keep(uses_file(), lines.join("\r\n"));
        }
        self.hide();
        open(what, "");
    }

    fn power_off(&mut self, i: usize) {
        self.hide();
        if harmless() {
            return;
        }
        match i {
            0 => unsafe { _ = windows::Win32::System::Shutdown::LockWorkStation() },
            1 => crate::system::sleep(),
            2 => _ = open("shutdown.exe", "/r /t 0"),
            4 => _ = open("shutdown.exe", "/l"),
            _ => _ = open("shutdown.exe", "/s /t 0"),
        }
    }

    /// The arrows and Tab go through what is there before anything is typed: from the line into the pinned programs, and
    /// on from there to the nearest thing that way.
    fn go(&mut self, key: VIRTUAL_KEY, back: bool) {
        let all: Vec<(Rect, Hit)> = self.zones.iter().copied().filter(|z| !matches!(z.1, Hit::Turn(..))).collect();
        let now = self.hot.filter(|_| self.keyed).and_then(|h| all.iter().position(|z| z.1 == h));
        let grid = all.iter().position(|z| matches!(z.1, Hit::Grid(_)));
        let key = match key {
            VK_LEFT if crate::words::arabic() => VK_RIGHT,
            VK_RIGHT if crate::words::arabic() => VK_LEFT,
            key => key,
        };
        let to = match (key, now) {
            _ if all.is_empty() => return,
            (VK_TAB, Some(n)) => Some((n + if back { all.len() - 1 } else { 1 }) % all.len()),
            (VK_TAB, None) if back => Some(all.len() - 1),
            (VK_TAB, None) => Some(0),
            (VK_DOWN, None) => grid.or(Some(0)),
            (_, None) => return,
            (_, Some(n)) => {
                // All programs: the list goes along where there is more of it.
                if let (true, Hit::Grid(g), VK_UP | VK_DOWN) = (self.every, all[n].1, key) {
                    let next = if key == VK_DOWN { (g + COLUMNS).min(self.shown.len().saturating_sub(1)) } else { g.saturating_sub(COLUMNS) };
                    let (row, rows) = (next / COLUMNS, all.iter().filter(|z| matches!(z.1, Hit::Grid(_))).count().div_ceil(COLUMNS).max(1));
                    if next / COLUMNS != g / COLUMNS {
                        self.first = self.first.min(row).max((row + 1).saturating_sub(rows));
                        self.hot = Some(Hit::Grid(next));
                        return self.redraw();
                    }
                }
                let from = all[n].0;
                let gap = |a0: f32, a1: f32, b0: f32, b1: f32| (b0 - a1).max(a0 - b1).max(0.);
                let near = all.iter().enumerate().filter(|(m, _)| *m != n).filter_map(|(m, (r, _))| {
                    let (along, aside) = match key {
                        VK_LEFT => (from.l - r.r, gap(from.t, from.b, r.t, r.b)),
                        VK_RIGHT => (r.l - from.r, gap(from.t, from.b, r.t, r.b)),
                        VK_UP => (from.t - r.b, gap(from.l, from.r, r.l, r.r)),
                        _ => (r.t - from.b, gap(from.l, from.r, r.l, r.r)),
                    };
                    // Straight on comes before aslant, and of several the one whose middle is nearest.
                    let middle = match key {
                        VK_LEFT | VK_RIGHT => (r.t + r.b - from.t - from.b).abs(),
                        _ => (r.l + r.r - from.l - from.r).abs(),
                    };
                    (along > -4.).then_some((m, along.max(0.) + aside * 3. + middle * 0.05))
                });
                near.min_by(|a, b| a.1.total_cmp(&b.1)).map(|n| n.0)
            }
        };
        match to {
            Some(n) => (self.hot, self.keyed) = (Some(all[n].1), true),
            // Above the first of them the line has the keys again.
            None if key == VK_UP => (self.hot, self.keyed) = (None, false),
            None => {}
        }
        self.redraw();
    }

    /// A press on the menu before anything is typed.
    fn press(&mut self, hit: Hit) {
        match hit {
            Hit::Grid(n) => {
                if let Some(what) = self.shown.get(n).cloned() {
                    self.launch(&what);
                }
            }
            Hit::File(i) => {
                if let Some(f) = self.lately.get(i).cloned() {
                    self.launch(&f.1);
                }
            }
            Hit::Place(i) => {
                let folder = known_folder(PLACES[i].2);
                self.launch(&folder);
            }
            Hit::Tile(n) => match self.tiles.get(n).map(String::as_str) {
                Some("weather" | "sun" | "prayer" | "rate") => {
                    // The city and the currencies are chosen in the settings, with chips and a line for any other.
                    self.hide();
                    crate::edit::open_at("Notch widgets");
                }
                Some("playing") => {
                    crate::bar::play_pause();
                    self.redraw();
                }
                Some("pc") => {
                    self.hide();
                    crate::sheet::ask(3);
                }
                Some("clock" | "date" | "hijri" | "moon" | "year") => {
                    self.hide();
                    crate::sheet::ask(1);
                }
                Some("network" | "battery") => {
                    self.hide();
                    crate::sheet::ask(0);
                }
                Some("disk") => self.launch("ms-settings:storagesense"),
                Some("bin") => self.launch("shell:RecycleBinFolder"),
                _ => {}
            },
            Hit::Turn(n, forward) => {
                // The next one in the library that no tile shows yet.
                let all = crate::settings::TILES;
                let Some(mut at) = self.tiles.get(n).and_then(|t| all.iter().position(|a| a == t)) else { return };
                for _ in 0..all.len() {
                    at = (at + if forward { 1 } else { all.len() - 1 }) % all.len();
                    if !self.tiles.iter().any(|t| t == all[at]) {
                        break;
                    }
                }
                self.tiles[n] = all[at].to_string();
                self.turned = (n, ticks());
                let mut settings = Settings::load();
                settings.tiles = self.tiles.clone();
                settings.save();
                unsafe {
                    if let Ok(bar) = FindWindowW(crate::bar::CLASS, None) {
                        _ = PostMessageW(Some(bar), crate::bar::WM_READ, WPARAM(0), LPARAM(0));
                    }
                }
                crate::beat::on(self.hwnd, 1);
                self.redraw();
            }
            Hit::Every => {
                (self.every, self.first) = (!self.every, 0);
                let wanted = self.grid().into_iter().map(|g| g.0).collect();
                self.want(wanted);
                self.redraw();
            }
            // A card asks first, and says what will happen.
            Hit::Power(i) => {
                self.power = Some(i);
                self.redraw();
            }
            Hit::Yours => {
                self.hide();
                crate::edit::open();
            }
            Hit::Walls => {
                self.hide();
                crate::walls::toggle();
            }
            Hit::Settings => self.launch("ms-settings:"),
        }
    }

    fn search(&mut self) {
        if !self.typed.is_empty() && std::mem::take(&mut self.keyed) {
            self.hot = None;
        }
        let typed = self.typed.trim().to_lowercase();
        let mut found = Vec::new();
        (self.armed, self.copied) = (false, false);
        if let Some(answer) = sum(&typed) {
            found.push(Found { name: format!("= {answer}"), kind: "Press Enter to copy".into(), icon: String::new(), sign: 0xE8EF, act: Do::Copy(answer) });
        }
        if let Some(seconds) = timer(&typed) {
            let focus = typed.starts_with("focus");
            found.push(Found { name: crate::words::with(if focus { "Focus for {}" } else { "Timer for {}" }, &[&length(seconds)]), kind: "Shows a countdown".into(), icon: String::new(), sign: 0xE916, act: Do::Timer(seconds) });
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
                found.push(Found { name: crate::words::with("To do: {}", &[&thing]), kind: "Shown until completed".into(), icon: String::new(), sign: 0xE73A, act: Do::Todo(thing) });
            }
        }
        if let Some(address) = address(&self.typed) {
            found.push(Found { name: address.clone(), kind: "Open in the browser".into(), icon: String::new(), sign: 0xE774, act: Do::Open(address) });
        }
        if let Some((path, folder)) = place(&self.typed) {
            found.push(Found { name: path.clone(), kind: if folder { "Folder" } else { "File" }.into(), icon: if path.starts_with("\\\\") { String::new() } else { path.clone() }, sign: 0xE8B7, act: Do::Open(path) });
        }
        // ---- everything else gets points: how well the name fits, how often it was opened, and above all what was
        // opened after these very letters before. A program whose name fits comes before settings and files.
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let habit = |key: &str| -> i32 {
            self.habits.iter().filter(|(k, _)| k.1 == key && !typed.is_empty() && k.0.starts_with(&typed)).map(|(k, v)| (if k.0 == typed { 600 } else { 250 }) + v.0.min(10) as i32 * 20 + if now.saturating_sub(v.1) < 86_400 { 30 } else { 0 }).max().unwrap_or(0)
        };
        let other = other_keys(&typed);
        // The key of the letter b writes two letters in Arabic, the same ones as g and h.
        let another = if other != typed && other.contains("gh") { other.replace("gh", "b") } else { String::new() };
        let others = |f: &dyn Fn(&str) -> Option<i32>| [&other, &another].into_iter().filter(|o| !o.is_empty() && **o != typed).filter_map(|o| f(o).map(|f| f - 20)).max();
        let fit = |name: &str| -> Option<i32> { fits(name, &typed).or_else(|| others(&|o| fits(name, o))) };
        let mut scored: Vec<(i32, Found)> = Vec::new();
        if !typed.is_empty() {
            let mut programs: Vec<(i32, usize)> = Vec::new();
            // What only sounds like it is for when nothing is written like it.
            let place = typed.chars().count() >= 2 && PLACES.iter().any(|(name, ..)| [&*name.to_lowercase(), crate::words::in_arabic(name), crate::words::in_arabic(name).trim_start_matches("ال")].into_iter().any(|n| n.starts_with(&typed) || n.starts_with(&other)));
            let named = |p: &Program| {
                let also = fits_also(p.also, &typed).or_else(|| others(&|o| fits_also(p.also, o)));
                fit(&p.lower).map(|f| f + if same(&p.lower, &typed) { WHOLE } else { 0 }).max(also).max(fits_file(&p.file, &typed))
            };
            let written = place || self.all.iter().any(|p| named(p).is_some_and(|f| f > SOUNDS));
            let kept = kept_there(&self.all);
            for (i, p) in self.all.iter().enumerate() {
                let path = format!("shell:AppsFolder\\{}", p.id);
                let own = self.shortcuts.get(&typed).is_some_and(|id| *id == p.id);
                let learnt = habit(&path);
                let explorer = if kept && p.lower == "kept" { FILE_EXPLORER.iter().filter_map(|w| fit(w)).filter(|f| *f >= 400).max().max(fits_file("explorer", &typed)) } else { None };
                let Some(fit) = named(p).filter(|f| !written || *f > SOUNDS).max(explorer).or(if own || learnt > 0 { Some(0) } else { None }) else { continue };
                programs.push((fit + self.uses.get(&p.id).copied().unwrap_or(0).min(40) as i32 * 3 + learnt + if own { 5000 } else { 0 }, i));
            }
            programs.sort_by(|a, b| b.0.cmp(&a.0));
            for (score, i) in programs.into_iter().take(6) {
                let p = &self.all[i];
                let path = format!("shell:AppsFolder\\{}", p.id);
                let kind = if score >= 5000 { "Your shortcut" } else { "App" };
                scored.push((score, Found { name: p.name.clone(), kind: kind.into(), icon: path.clone(), sign: 0, act: Do::Open(path) }));
            }
        }
        if typed.chars().count() >= 2 {
            // The folders everybody has, by their English and their Arabic name in either language.
            for (name, sign, id) in PLACES {
                let arabic = crate::words::in_arabic(name);
                let begins = |n: &str| crate::words::letters(n).starts_with(&*crate::words::letters(&typed)) || n.starts_with(&other);
                if [&*name.to_lowercase(), arabic, arabic.trim_start_matches("ال")].into_iter().any(begins) {
                    let named = [name.to_lowercase(), arabic.to_string(), arabic.trim_start_matches("ال").to_string()];
                    // Its very name typed in full: that is what was meant.
                    let whole = named.iter().any(|n| same(n, &typed));
                    let score = named.iter().filter_map(|n| fit(n)).max().unwrap_or(0) + if whole { WHOLE } else { 0 };
                    let path = known_folder(id);
                    if !path.is_empty() {
                        scored.push((score.max(270) + habit(&path), Found { name: name.into(), kind: "Folder".into(), icon: String::new(), sign, act: Do::Open(path) }));
                    }
                }
            }
            // What Windows+R starts by this name, unless an app has it. One of the command line is gone again at once, so
            // it comes after everything else.
            if let Some((path, shows)) = command(&typed).filter(|c| !self.all.iter().any(|p| stem(&c.0).is_some_and(|s| s == p.file))) {
                let score = if typed.contains('.') { 700 } else if shows { 300 } else { 120 };
                scored.push((score + habit(&path), Found { name: leaf(&path).into(), kind: "Windows command".into(), icon: path.clone(), sign: 0xE756, act: Do::Open(path) }));
            }
            // The bin, Dockt's own actions and the dark mode.
            if let Some(score) = fits_also(&["recycle bin", "trash", "سلة المحذوفات", "سلة المهملات"], &typed) {
                scored.push((score, Found { name: "Recycle Bin".into(), kind: "Folder".into(), icon: String::new(), sign: 0xE74D, act: Do::Open("shell:RecycleBinFolder".into()) }));
            }
            let actions = ACTIONS.iter().filter_map(|id| crate::items::COMMANDS.iter().position(|c| c.id == *id)).map(|n| (n, crate::items::COMMANDS[n].name, crate::items::COMMANDS[n].sign));
            for (n, name, sign) in actions.chain([(DARK, "Dark mode", 0xE708)]) {
                // Some of them Windows lists as programs too.
                if scored.iter().any(|s| s.1.name.eq_ignore_ascii_case(name)) {
                    continue;
                }
                if let Some(score) = fits_also(&[&name.to_lowercase(), crate::words::in_arabic(name)], &typed) {
                    scored.push((score - 60, Found { name: name.into(), kind: if n == DARK { "Turn on or off" } else { "Action" }.into(), icon: String::new(), sign, act: Do::Run(n) }));
                }
            }
            let bare = crate::words::bare(&typed);
            for (name, page, words) in PAGES.into_iter().filter(|_| !bare.is_empty()) {
                if crate::words::bare(name).contains(&bare) || crate::words::bare(crate::words::in_arabic(name)).contains(&bare) || words.split(' ').any(|w| w.starts_with(&typed)) {
                    // Its very name comes before what only begins like it.
                    let whole = [name.to_lowercase().as_str(), crate::words::in_arabic(name)].iter().any(|n| same(n, &typed));
                    scored.push((if whole { 640 } else { 260 } + habit(page), Found { name: name.into(), kind: "Settings".into(), icon: String::new(), sign: 0xE713, act: Do::Open(page.into()) }));
                }
            }
            for (i, (name, sign, words)) in POWER.iter().enumerate() {
                if words.split(' ').any(|w| w.starts_with(&typed)) || words.starts_with(&typed) || crate::words::letters(crate::words::in_arabic(name)).starts_with(&*crate::words::letters(&typed)) {
                    let whole = [name.to_lowercase().as_str(), crate::words::in_arabic(name)].iter().any(|n| same(n, &typed));
                    scored.push((if whole { 660 } else { 250 }, Found { name: (*name).into(), kind: if i >= 2 { "Press Enter twice".into() } else { "This PC".into() }, icon: String::new(), sign: *sign, act: Do::Power(i) }));
                }
            }
            let typed = crate::words::letters(&typed).into_owned();
            let words: Vec<&str> = typed.split_whitespace().collect();
            let raw = self.typed.trim().to_lowercase();
            // Of very many the best six, not the best of the first ones.
            let usual: std::collections::HashMap<&str, i32> = self.habits.keys().filter(|k| k.0.starts_with(&raw)).map(|k| (k.1.as_str(), habit(&k.1))).collect();
            let rank = |f: &&(String, String)| (std::cmp::Reverse(usual.get(f.1.as_str()).copied().unwrap_or(0)), !f.0.starts_with(&typed), f.0.len());
            let mut files: Vec<&(String, String)> = self.files.iter().filter(|f| words.iter().all(|w| f.0.contains(w))).collect();
            if files.len() > 6 {
                files.select_nth_unstable_by_key(5, rank);
                files.truncate(6);
            }
            files.sort_by_key(rank);
            for (name, path) in files {
                scored.push((if name.starts_with(&typed) { 230 } else { 180 } + habit(path), Found { name: leaf(path).into(), kind: parent(path).into(), icon: path.clone(), sign: 0, act: Do::Open(path.clone()) }));
            }
            // ---- the whole PC: what the near folders did not hold. Fewer points, so that near things come first.
            if typed.chars().count() >= 3 {
                let whole = crate::whole::all();
                let mut far = whole.find(&words, 400);
                far.retain(|f| !scored.iter().any(|s| s.1.icon.eq_ignore_ascii_case(&f.1)));
                far.sort_by_key(|f| (std::cmp::Reverse(habit(&f.1)), !f.0.starts_with(&typed), f.0.len()));
                for (name, path) in far.into_iter().take(5) {
                    scored.push((if name.starts_with(&typed) { 170 } else { 140 } + habit(&path), Found { name: leaf(&path).into(), kind: parent(&path).into(), icon: path.clone(), sign: 0, act: Do::Open(path.clone()) }));
                }
            }
            // ---- "w = whatsapp": the person's own word for a program. "w =" takes it back.
            if let Some((word, program)) = self.typed.split_once('=').map(|(w, p)| (w.trim().to_lowercase(), p.trim().to_lowercase())).filter(|(w, _)| !w.is_empty() && !w.contains(' ') && sum(&typed).is_none()) {
                if program.is_empty() && self.shortcuts.contains_key(&word) {
                    scored.push((9000, Found { name: crate::words::with("Remove shortcut {}", &[&word]), kind: "Your shortcut".into(), icon: String::new(), sign: 0xE74D, act: Do::Shortcut(word, String::new()) }));
                } else if let Some(p) = self.all.iter().filter_map(|p| fits(&p.lower, &program).map(|f| (f, p))).max_by_key(|f| f.0).map(|f| f.1) {
                    scored.push((9000, Found { name: crate::words::with("{} now opens {}", &[&word, &p.name]), kind: "Your shortcut".into(), icon: format!("shell:AppsFolder\\{}", p.id), sign: 0, act: Do::Shortcut(word, p.id.clone()) }));
                }
            }
            let walls = ["wallpapers", "backgrounds", "wallpaper", "background", "خلفيات", "خلفية"];
            if typed.chars().count() >= 3 && walls.iter().any(|w| w.starts_with(typed.as_str())) {
                // The word in full is meant; its beginning is also that of other programs, which come first.
                scored.push((if walls.contains(&typed.as_str()) { 8000 } else { 410 }, Found { name: "Wallpapers".into(), kind: "Wallpapers by category".into(), icon: String::new(), sign: 0xE91B, act: Do::Walls }));
            }
            if ["forget habits", "forget my habits", "انس عاداتي"].contains(&typed.as_str()) {
                scored.push((9000, Found { name: "Clear search history".into(), kind: "Stored on this PC only".into(), icon: String::new(), sign: 0xE74D, act: Do::Forget }));
            }
        }
        scored.sort_by(|a, b| b.0.cmp(&a.0));
        found.extend(scored.into_iter().map(|f| f.1));
        // One of the usual folders is there once, not a second time as a file that was found; so is a path that was typed.
        let own: Vec<String> = PLACES.iter().map(|p| known_folder(p.2).to_lowercase()).chain(place(&self.typed).map(|p| p.0.to_lowercase())).collect();
        let mut had = Vec::new();
        found.retain(|f| match &f.act {
            Do::Open(path) if own.contains(&path.to_lowercase()) => {
                let first = !had.contains(&path.to_lowercase());
                had.push(path.to_lowercase());
                first
            }
            _ => true,
        });
        found.truncate(ROWS);
        // Results that take the place of the menu or of nothing come one after another.
        if self.found.is_empty() && !found.is_empty() && !typed.is_empty() {
            self.listed = ticks();
            crate::beat::on(self.hwnd, 1);
        }
        self.found = found;
        self.hot_way = None;
        self.chosen = 0;
        self.slid = 0.;
        let mut wanted: Vec<String> = self.found.iter().map(|f| f.icon.clone()).collect();
        if typed.is_empty() {
            wanted.extend(self.grid().into_iter().map(|g| g.0));
            wanted.extend(self.lately.iter().map(|f| f.1.clone()));
        }
        self.want(wanted);
        self.redraw();
    }

    /// The window: always the same size, next to the bar, in the middle. The surface on it is as tall as what it shows.
    fn size(&mut self) {
        unsafe {
            // On the screen it was asked for on; the notch has gone there already.
            if !IsWindowVisible(self.hwnd).as_bool() || self.screen == Screen::default() {
                self.screen = come_here(self.hwnd);
                self.canvas.resize();
            }
            let (scale, area, all) = (self.canvas.scale(), self.screen.free, self.screen.all);
            let gap = (10. * scale) as i32;
            // About half the screen at the most; on a small screen what the start needs, as far as there is room.
            let room = (area.bottom - area.top - 2 * gap) as f32 / scale;
            if self.notch.is_some() {
                // Where the board of the notch is, so that one grows out of the other; about half the screen tall.
                let mut old = RECT::default();
                if self.notch.is_some_and(|g| !g.apart)
                    && let Ok(notch) = FindWindowW(crate::notch::CLASS, None) {
                    _ = GetWindowRect(notch, &mut old);
                }
                let w = if old.right > old.left { old.right - old.left } else { ((WIDTH + 2. * crate::notch::ROOM) * scale) as i32 };
                // An odd leftover would put it half a pixel beside the middle.
                let w = w + (all.right - all.left - w).rem_euclid(2);
                self.cap = TALL.min((area.bottom - all.top) as f32 / scale - crate::fit::top() - HEAD - 16.);
                (self.top, self.rest) = (true, ((all.left + all.right - w) / 2, all.top));
                _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), self.rest.0, self.rest.1, w, (self::all() * scale) as i32, SWP_NOACTIVATE);
                self.canvas.own_rows.set((crate::fit::strip() * scale) as usize);
                self.canvas.resize();
                return;
            }
            self.cap = (room * 0.55).max(TALL).min(room);
            let (w, h) = (((WIDTH * scale) as i32).min(area.right - area.left - 16), (self.cap * scale) as i32);
            self.top = Settings::load().top;
            self.rest = ((area.left + area.right - w) / 2, if self.top { area.top + gap } else { area.bottom - gap - h });
            _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), self.rest.0, self.rest.1, w, h, SWP_NOACTIVATE);
            self.canvas.resize();
        }
    }

    fn show(&mut self) {
        crate::pace::begin("Start opens", 600);
        self.take_back();
        let settings = Settings::load();
        let theme = settings.theme_of(crate::settings::PANELS);
        self.look = Look::read(&theme);
        self.canvas.floats.set(settings.notched());
        if settings.notched() {
            self.look = self.look.floating();
        }
        // Signs drawn for the other ground (light on dark, dark on light) are made anew.
        self.icons.clear();
        self.square = theme.square();
        self.tiles = settings.tiles.clone();
        _ = self.canvas.set_fonts(&theme);
        self.uses = crate::base::words_in(uses_file()).unwrap_or_default().lines().filter_map(|l| l.split_once('\t')).filter_map(|(n, id)| Some((id.to_string(), n.parse().ok()?))).collect();
        self.habits = crate::base::words_in(join(&folder(), "habits.txt")).unwrap_or_default().lines().filter_map(|l| {
            let mut parts = l.splitn(4, '\t');
            let (count, last, typed, key) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?, parts.next()?, parts.next()?);
            Some(((typed.to_string(), key.to_string()), (count, last)))
        }).collect();
        self.shortcuts = crate::base::words_in(join(&folder(), "shortcuts.txt")).unwrap_or_default().lines().filter_map(|l| l.split_once('\t')).map(|(w, id)| (w.to_string(), id.to_string())).collect();
        self.typed.clear();
        self.field = Default::default();
        self.menu = crate::base::words_in(join(&folder(), "menu.txt")).unwrap_or_default().lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect();
        (self.every, self.first, self.power, self.hot, self.keyed) = (false, 0, None, None, false);
        (self.born, self.gone) = (ticks(), 0);
        LEAVES.store(false, std::sync::atomic::Ordering::SeqCst);
        (self.tall, self.aim) = (0., 0.);
        self.pinned = tasks::pinned();
        let still_here = self.notch.filter(|_| unsafe { IsWindowVisible(self.hwnd).as_bool() });
        let lent = if still_here.is_some() { None } else { crate::notch::lend() };
        self.notch = still_here.or(lent.as_ref().map(|_| Grown { way: Default::default(), from: Rect::default(), round: 0., clock: crate::fit::figures(), small: Rect::default(), since: 0, origin: dot(0., 0.), hangs: lent.as_ref().is_some_and(|l| l.hangs), apart: lent.as_ref().is_some_and(|l| l.apart) }));
        self.size();
        // What lies sharply beneath it on the desktop makes way.
        if self.look.shape == crate::kit::Shape::Clear {
            let (s, all) = (self.canvas.scale(), self.screen.all);
            let (mid, half) = ((all.left + all.right) / 2, (WIDTH * s / 2.) as i32);
            crate::desk::under(1, Some(RECT { left: mid - half, top: self.rest.1, right: mid + half, bottom: self.rest.1 + (self::all() * s) as i32 }));
        }
        // Notifications that are out make room for it and come again beside it.
        if self.notch.is_some() {
            let (s, all) = (self.canvas.scale(), self.screen.all);
            let (mid, half) = ((all.left + all.right) / 2, (WIDTH * s / 2.) as i32);
            crate::toast::aside(RECT { left: mid - half, top: all.top, right: mid + half, bottom: all.top + (self::all() * s) as i32 });
        }
        if let (Some(g), Some(crate::notch::Lent { shape, round, open, .. })) = (&mut self.notch, lent) {
            let (s, (x, y)) = (self.canvas.scale(), self.rest);
            let own = |r: RECT| rect((r.left - x) as f32 / s, (r.top - y) as f32 / s, (r.right - x) as f32 / s, (r.bottom - y) as f32 / s);
            let mut size = RECT::default();
            unsafe { _ = GetClientRect(self.hwnd, &mut size) };
            (g.from, g.round, g.clock) = (own(shape), round, { let small = crate::fit::figures(); small + (72. - small) * open });
            g.small = crate::notch::home().map_or(g.from, own);
            // Straight out of the small one there is nothing to leave.
            g.since = if open > 0.02 { ticks() } else { 0 };
            g.origin = dot((size.right as f32 / s - WIDTH) / 2., crate::fit::top() + HEAD);
            self.canvas.aside.set(if open > 0.02 { 2 } else { 0 });
            // The board leaves within this shape from the first picture on.
            GLASS.set(Some((shape, round)));
        }
        self.search();
        let window = Win::of(self.hwnd);
        std::thread::spawn(move || {
            let _com = Com::start();
            window.send(WM_LATELY, 0, lately());
            window.send(WM_PROGRAMS, 0, programs());
            window.send(WM_FILES, 0, files());
        });
        self.canvas.ready(self.look.sees());
        unsafe {
            (self.aim, self.tall) = (self.needed(), self.needed());
            self.rise();
            _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            if self.notch.is_some() {
                self.paint();
                crate::notch::over();
            }
            crate::beat::on(self.hwnd, 1);
            SetTimer(Some(self.hwnd), 2, 1000, None);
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
            crate::switch::hand_on();
            // Coming to the front laid it over what is still leaving the board.
            if self.notch.is_some_and(|g| g.since > 0) {
                crate::notch::over();
            }
        }
    }

    /// It draws back the way it came, and is gone a moment later.
    fn hide(&mut self) {
        if self.gone == 0 && unsafe { IsWindowVisible(self.hwnd).as_bool() } {
            self.gone = ticks();
            LEAVES.store(true, std::sync::atomic::Ordering::SeqCst);
            crate::desk::under(1, None);
            crate::notch::returns();
            crate::pace::begin("Start closes", 500);
            if self.notch.is_some() {
                // What is typed from now on is for the program that was in front; a moment later, so that one that is
                // being opened from here may still come to the front.
                unsafe { SetTimer(Some(self.hwnd), 6, 60, None) };
            }
            unsafe {
                _ = KillTimer(Some(self.hwnd), 2);
                crate::beat::on(self.hwnd, 1);
            }
        }
    }

    /// One of the things the card offers for a result.
    fn way(&mut self, index: usize, way: Way) {
        let Some(found) = self.found.get(index).cloned() else { return };
        match (way, &found.act) {
            (Way::Admin, Do::Open(what)) if what.starts_with("shell:AppsFolder\\") => {
                self.hide();
                open_as_administrator(what);
            }
            (Way::Where, Do::Open(what)) if what.contains(":\\") || what.starts_with("\\\\") => {
                self.hide();
                let what = program_file(what).unwrap_or(what.as_str());
                show_in_folder(what);
            }
            (Way::Path, Do::Open(what)) => {
                copy(what);
                self.copied = true;
                self.redraw();
            }
            (Way::Pin, Do::Open(what)) => {
                self.pin(what);
                self.redraw();
            }
            (Way::Enter, _) => self.act(index),
            _ => {}
        }
    }

    fn act(&mut self, index: usize) {
        let Some(found) = self.found.get(index).cloned() else { return };
        match found.act {
            Do::Open(what) => {
                // What is opened after these letters comes first the next time they are typed.
                let typed = self.typed.trim().to_lowercase();
                if !typed.is_empty() {
                    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
                    let habit = self.habits.entry((typed, what.clone())).or_insert((0, 0));
                    *habit = (habit.0 + 1, now);
                    // The oldest go once there are very many.
                    if self.habits.len() > 1500 {
                        let mut when: Vec<u64> = self.habits.values().map(|v| v.1).collect();
                        when.sort_unstable();
                        let from = when[when.len() - 1200];
                        self.habits.retain(|_, v| v.1 >= from);
                    }
                    let mut lines: Vec<String> = self.habits.iter().map(|(k, v)| format!("{}\t{}\t{}\t{}", v.0, v.1, k.0, k.1)).collect();
                    lines.sort();
                    _ = crate::base::keep(join(&folder(), "habits.txt"), lines.join("\r\n"));
                }
                self.launch(&what);
            }
            Do::Shortcut(word, id) => {
                if id.is_empty() { self.shortcuts.remove(&word) } else { self.shortcuts.insert(word, id) };
                let mut lines: Vec<String> = self.shortcuts.iter().map(|(w, id)| format!("{w}\t{id}")).collect();
                lines.sort();
                _ = crate::base::keep(join(&folder(), "shortcuts.txt"), lines.join("\r\n"));
                self.typed.clear();
                self.search();
            }
            Do::Run(what) => {
                self.hide();
                // Once this is through: what is done may look at the search.
                unsafe { _ = PostMessageW(Some(self.hwnd), WM_RUN, WPARAM(what), LPARAM(0)) };
            }
            Do::Walls => {
                self.hide();
                crate::walls::toggle();
            }
            Do::Forget => {
                self.habits.clear();
                self.uses.clear();
                _ = std::fs::remove_file(join(&folder(), "habits.txt"));
                _ = std::fs::remove_file(uses_file());
                self.typed.clear();
                self.search();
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
                // A card asks first, and says what will happen.
                self.power = Some(i);
                self.redraw();
            }
        }
    }

    fn paint(&mut self) {
        let mut staged = self.staged.as_ref().filter(|s| s.drawn.is_none()).map(|s| s.on.iter().position(|o| matches!(o.0, On::All)));
        if staged.is_some() {
            if !self.stale.replace(false) {
                return;
            }
            if self.needed() != self.tall {
                // It becomes taller or shorter on its way: from here on the window draws all of it.
                self.staged = None;
                staged = None;
                self.canvas.stage_leave();
            }
        }
        if self.staged.is_none()
            && let Some(g) = self.notch
        {
            self.canvas.slide(&[self.slid(g)], 1.);
        }
        if self.notch.is_some() {
            self.canvas.grow_from(1., true);
            self.canvas.nudge(0., 0.);
        } else {
            self.canvas.grow_from(self.risen(), self.top);
        }
        if !self.canvas.begin(rgb(0, 0.)) {
            return;
        }
        self.canvas.touched(self.hot.and_then(|h| self.zones.iter().rev().find(|z| z.1 == h).map(|z| z.0)));
        self.canvas.mirror(self.notch.is_none() && crate::words::arabic(), WIDTH);
        if self.canvas.lost.replace(false) {
            self.icons.clear();
        }
        let mut client = RECT::default();
        unsafe { _ = GetClientRect(self.hwnd, &mut client) }
        let scale = self.canvas.scale();
        let look = self.look;
        // The surface follows the height it wants, quick first and soft at the end; the edge by the bar stays.
        let now = ticks();
        self.aim = self.needed();
        if self.tall <= 0. || (self.aim - self.tall).abs() < 0.5 {
            self.tall = self.aim;
        } else {
            self.tall = rules::follow(self.tall, self.aim, now.saturating_sub(self.tall_at).min(100) as f32);
            crate::beat::on(self.hwnd, 1);
        }
        self.tall_at = now;
        let full = client.bottom as f32 / scale;
        let tall = self.tall.min(full);
        let whole = if self.top { rect(0., 0., client.right as f32 / scale, tall) } else { rect(0., full - tall, client.right as f32 / scale, full) };
        let whole = if self.notch.is_some() { rect(0., 0., WIDTH, self.tall.min(self.cap)) } else { whole };
        self.panel = if self.notch.is_some() { rect(0., -HEAD, WIDTH, whole.b) } else { whole };
        let o = whole.t;
        let round = if self.square { 0. } else { rules::PANEL };
        let mut begun = None;
        let again = staged.flatten().and_then(|n| Some((n, self.canvas.stage_again(n)?)));
        if staged.is_some() && again.is_none() {
            self.canvas.unseen();
            return;
        }
        if let (Some(_), Some(g)) = (&again, self.notch) {
            self.onto(g);
        } else if let Some(g) = self.notch {
            begun = self.grown(g, whole, round);
        } else {
            self.canvas.veil(crate::rules::shown(self.risen()));
        }
        // In the Mac look the search field is a glass piece of its own, and what it finds another under it.
        let mac = look.mac && !self.square && self.notch.is_none();
        let below = if mac { rect(whole.l, o + MAC_GAP, whole.r, whole.b) } else { whole };
        if mac {
            self.canvas.surface(rect(whole.l, o, whole.r, o + FIELD), FIELD / 2., &look);
            self.canvas.surface(rect(whole.l, o + FIELD + MAC_GAP, whole.r, whole.b), rules::PANEL + 6., &look);
        } else if self.notch.is_none() {
            self.canvas.surface(whole, round, &look);
        }
        self.inner(whole, below, mac);
        if let Some((n, aside)) = again {
            self.canvas.stage_anew(n, aside);
            return;
        }
        match begun {
            Some(true) => self.canvas.whole_again(true),
            Some(false) => self.canvas.pop(),
            None => {}
        }
        if crate::speak::asked() {
            self.spoken();
        }
        self.canvas.end();
        if self.notch.is_some() {
            crate::notch::along();
        }
    }

    /// What Start shows: the field, and under it the start or what was found.
    fn inner(&mut self, whole: Rect, below: Rect, mac: bool) {
        let (o, look) = (whole.t, self.look);
        self.canvas.push(whole);
        self.canvas.icon(glyph::SEARCH, rect(PAD, o, PAD + 16., o + FIELD), 16., look.dim);
        // A chip that says which key closes it. A press on it does the same.
        let esc_w = self.canvas.measure("esc", Font::Small) + 14.;
        self.esc = rect(whole.r - PAD - esc_w, o + FIELD / 2. - 10., whole.r - PAD, o + FIELD / 2. + 10.);
        self.canvas.fill(self.esc, alpha(look.text, 0.08), if self.square { 0. } else if mac { 10. } else { rules::CHIP });
        self.canvas.text_in("esc", self.esc, Font::Small, alpha(look.text, rules::SECOND), Align::Center, false);
        let field = rect(PAD + 16. + GAP, o, self.esc.l - GAP, o + FIELD);
        self.line = field;
        self.field.draw(&self.canvas, &self.typed, "Search apps, files and settings", field, Font::Body, &look);
        if !mac {
            self.canvas.fill(rect(0., o + FIELD - 1., whole.r, o + FIELD), look.line, 0.);
        }
        if self.typed.is_empty() {
            self.home(below);
        } else {
            self.results(below);
        }
        if let Some(i) = self.power {
            self.asking(whole, i);
        }
        self.canvas.pop();
    }

    /// From here on what is drawn stands where Start is within the window of the notch.
    fn onto(&self, g: Grown) {
        self.canvas.mirror(crate::words::arabic(), WIDTH);
        self.canvas.nudge(g.origin.x, g.origin.y);
        self.canvas.part(1., 0.);
    }

    // ------------------------------------------------------------ moved by the compositor

    fn plain_way(&self) -> bool {
        self.canvas.stages()
            && self.look.shape != crate::kit::Shape::Kashkool
            && self.power.is_none()
            && self.tall > 0.
            && self.tall == self.aim
            // Out of the open board something still leaves it, drawn picture by picture.
            && self.notch.is_some_and(|g| g.since == 0 || ticks().saturating_sub(g.since) > 420)
    }

    /// Hands the way to the compositor when one begins or turns round, and takes the shape back when it is there.
    fn carry_on(&mut self, now: u64) {
        let Some(g) = self.notch else { return };
        if self.staged.is_some() && !self.canvas.staged() {
            self.staged = None;
        }
        let opens = self.gone == 0;
        match &mut self.staged {
            Some(s) if s.opens != opens && s.drawn.is_none() => {
                s.opens = opens;
                self.play(now);
            }
            Some(s) => {
                if let Some(ago) = &mut s.drawn {
                    *ago += 1;
                    if *ago > 3 {
                        self.staged = None;
                        self.canvas.stage_leave();
                    }
                } else if opens && g.way.rests(1.) {
                    s.drawn = Some(0);
                }
            }
            None => {
                if if opens { g.way.at < 0.02 } else { g.way.at > 0.05 } && !self.canvas.lost.get() && self.plain_way() {
                    self.set_out(now);
                }
            }
        }
    }

    fn take_back(&mut self) {
        if self.staged.take().is_some() {
            if unsafe { IsWindowVisible(self.hwnd).as_bool() } {
                self.paint();
            }
            self.canvas.stage_leave();
        }
    }

    /// Draws the ground, the line around it, the clock and all that Start shows, each once, and sends them on their way.
    fn set_out(&mut self, now: u64) {
        let Some(g) = self.notch else { return };
        self.canvas.grow_from(1., true);
        self.canvas.nudge(0., 0.);
        if !self.canvas.begin(rgb(0, 0.)) {
            return;
        }
        if !self.canvas.stage_new() {
            self.canvas.unseen();
            return;
        }
        self.canvas.touched(None);
        self.canvas.mirror(false, WIDTH);
        let whole = rect(0., 0., WIDTH, self.tall.min(self.cap));
        self.panel = rect(0., -HEAD, WIDTH, whole.b);
        let (look, square) = (self.look, self.square);
        let (end, round) = (self.end(g), if square { 0. } else { rules::PANEL.max(crate::notch::ROUND) });
        let mut on = Vec::new();
        on.extend(self.canvas.stage_ground(end, round, &look).into_iter().map(|(p, r)| (On::Shape(p), r)));
        if self.canvas.drops.get() && look.glass && !square {
            let pill = g.small;
            on.extend(self.canvas.stage_layer(Lies::Within, pill, || self.canvas.parting(pill, pill.h() / 2., 1., &look)).map(|r| (On::Pill(pill), r)));
        }
        if let Some(aside) = self.canvas.stage_open(rect(end.l, g.origin.y, end.r, end.b)) {
            self.onto(g);
            self.inner(whole, whole, false);
            self.canvas.part(1., 0.);
            self.canvas.nudge(0., 0.);
            self.canvas.mirror(false, WIDTH);
            on.extend(self.canvas.stage_shut(Lies::Within, aside).map(|r| (On::All, r)));
        }
        on.extend(self.canvas.stage_rim(end, round, &look).into_iter().map(|(p, r)| (On::Shape(p), r)));
        let (time, _) = crate::bar::clock_now(Settings::load().seconds);
        let (middle, half) = (dot((end.l + end.r) / 2., crate::fit::top() + 26.), self.canvas.figures_wide(&time) * 10. + 8.);
        on.extend(self.canvas.stage_layer(Lies::Over, rect(middle.x - half, middle.y - 16., middle.x + half, middle.y + 16.), || self.canvas.figures(&time, middle, 20., look.text)).map(|r| (On::Clock, r)));
        if !self.canvas.unseen() || !self.canvas.stage_ready() {
            return;
        }
        self.stale.set(false);
        // The droplets of the notch stay out of the place Start takes.
        let s = self.canvas.scale();
        let px = |v: f32| (v * s).round() as i32;
        GLASS.set(Some((RECT { left: self.rest.0 + px(end.l), top: self.rest.1 + px(end.t), right: self.rest.0 + px(end.r), bottom: self.rest.1 + px(end.b) }, round)));
        self.staged = Some(Staged { opens: self.gone == 0, on, drawn: None });
        self.play(now);
    }

    fn play(&mut self, now: u64) {
        const EVERY: u64 = 8;
        let Some(mut g) = self.notch else { return };
        let (aim, swing) = if self.gone > 0 { (0., pour::SHUT) } else { (1., QUICK) };
        let mut slides = vec![self.slid(g)];
        let mut film = vec![self.moment(g, now)];
        for n in 1..160 {
            let moves = g.way.step(now + n * EVERY, aim, swing);
            film.push(self.moment(g, now + n * EVERY));
            slides.push(self.slid(g));
            if !moves {
                break;
            }
        }
        if !self.canvas.stage_play(&film, EVERY as f32) {
            self.staged = None;
            self.redraw();
        } else {
            self.canvas.slide(&slides, EVERY as f32);
        }
    }

    /// How far above its place all of it stands: on a screen without a clock it comes from behind the edge, and out of
    /// the open board it does not come but only goes.
    fn slid(&self, g: Grown) -> f32 {
        if g.hangs && (g.since == 0 || self.gone > 0) { crate::notch::above(pour::soft(g.way.at, 0., 0.35)) } else { 0. }
    }

    fn moment(&self, g: Grown, now: u64) -> Moment {
        let way = self.on_way(g, now);
        let (shape, end) = (way.shape, self.end(g));
        let round = self.canvas.corner_now(shape, way.round, &self.look);
        let c = if self.square { 1. } else { round / self.canvas.corner_now(end, rules::PANEL.max(crate::notch::ROUND), &self.look).max(1.) };
        let k = way.size / 20.;
        let at = self.staged.as_ref().map_or(Vec::new(), |s| {
            s.on.iter()
                .map(|(on, r)| match *on {
                    On::Shape(piece) => self.canvas.piece(piece, *r, end, shape, c, g.way.at),
                    On::Pill(was) => Stand::drawn(*r, was, shape, 1. - pour::soft(g.way.at, 0.005, 0.09)),
                    On::All => Stand::low((1. - way.clear) * 8., way.clear),
                    On::Clock => {
                        let was = dot((end.l + end.r) / 2., crate::fit::top() + 26.);
                        Stand { x: way.clock.x - (was.x - r.l) * k - r.l, y: way.clock.y - (was.y - r.t) * k - r.t, wide: k, high: k, clear: 1. }
                    }
                })
                .collect()
        });
        Moment { shape: self.canvas.cut_of(shape, &self.look), round, at }
    }

    /// Where Start stands in the window when it is all there.
    fn end(&self, g: Grown) -> Rect {
        rect(g.origin.x, crate::fit::top(), g.origin.x + WIDTH, g.origin.y + self.tall.min(self.cap))
    }

    /// The shape at this moment, how round, the clock on it, and how much there is of the rest.
    fn on_way(&self, g: Grown, now: u64) -> OnWay {
        let p = g.way.at;
        let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let between = |a: Rect, b: Rect, t: f32| rect(mix(a.l, b.l, t), mix(a.t, b.t, t), mix(a.r, b.r, t), mix(a.b, b.b, t));
        // Out of the board it changes straight into Start, while where it would go back to becomes the small notch.
        let over = if g.since == 0 { 1. } else { pour::soft(now.saturating_sub(g.since) as f32, 0., 320.) };
        let shape = between(between(g.from, g.small, over), self.end(g), p);
        let shape = rect(shape.l, crate::fit::top(), shape.r, shape.b.max(g.small.b));
        let round = if self.square { 0. } else { mix(mix(g.round, g.small.h() / 2., over), rules::PANEL.max(crate::notch::ROUND), p.clamp(0., 1.)).min(shape.h() / 2.) };
        // From the size it had to a quiet one at the top, and back into the notch.
        let (size, high) = (mix(g.clock, crate::fit::figures(), over), mix(crate::fit::top() + mix(16., 58., ((g.clock - crate::fit::figures()) / (72. - crate::fit::figures())).max(0.)), g.small.b / 2. + crate::fit::top() / 2., over));
        // Out of the open board it waits until what was on it has gone.
        let (from, to) = if g.clock > 20. { (0.45, 0.85) } else { (0.03, 0.45) };
        // Back the same way it came: it goes as the room for it goes, and never leaves an empty shape behind.
        let clear = pour::soft(p, from, to);
        OnWay { shape, round, clock: dot((shape.l + shape.r) / 2., mix(high, crate::fit::top() + 26., p)), size: mix(size, 20., p), clear }
    }

    /// The notch, grown into Start: its shape on the way, the clock that goes along, and from here on what Start shows,
    /// within the shape and as clear as there is room for it. Answers whether the shape cuts what follows.
    fn grown(&mut self, g: Grown, whole: Rect, round: f32) -> Option<bool> {
        let OnWay { shape, round: own, clock, size, clear } = self.on_way(g, ticks());
        let end = rect(g.origin.x, crate::fit::top(), g.origin.x + WIDTH, g.origin.y + whole.b);
        self.canvas.through(shape, own, end, round.max(crate::notch::ROUND), &self.look);
        let s = self.canvas.scale();
        let on = |v: f32| (v * s).round() as i32;
        GLASS.set(Some((RECT { left: self.rest.0 + on(shape.l), top: self.rest.1 + on(shape.t), right: self.rest.0 + on(shape.r), bottom: self.rest.1 + on(shape.b) }, own)));
        let (time, _) = crate::bar::clock_now(Settings::load().seconds);
        self.canvas.figures(&time, clock, size, self.look.text);
        // ---- the rest
        self.canvas.veil(clear);
        // On the way a straight cut is enough. One that follows the corners needs a second picture as large as this.
        let begun = if g.way.rests(1.) { self.canvas.within(shape, own).then_some(true) } else {
            self.canvas.push(rect(shape.l + 3., shape.t, shape.r - 3., shape.b - 3.));
            Some(false)
        };
        self.onto(g);
        begun
    }

    /// Where the mouse is, on what is shown.
    fn mouse(&self, l: LPARAM) -> Dot {
        let (scale, from) = (self.canvas.scale(), self.notch.map_or(dot(0., 0.), |g| g.origin));
        dot(self.canvas.flip_x((l.0 & 0xFFFF) as i16 as f32 / scale - from.x), (l.0 >> 16 & 0xFFFF) as i16 as f32 / scale - from.y)
    }

    /// The card that asks before the PC is locked, put to sleep, started again or turned off: what will happen, in
    /// words, and two buttons. Everything behind it goes dark.
    fn asking(&mut self, whole: Rect, i: usize) {
        let look = self.look;
        let round = |r: f32| if self.square { 0. } else { r };
        self.canvas.part(1., 0.);
        self.canvas.fill(whole, rgb(0, 0.5), round(rules::PANEL));
        let (sign, title, says, does) = ASKS[i.min(ASKS.len() - 1)];
        let (w, h) = (380f32.min(whole.w() - 40.), 196.);
        let card = rect((whole.l + whole.r - w) / 2., (whole.t + whole.b - h) / 2., (whole.l + whole.r + w) / 2., (whole.t + whole.b + h) / 2.);
        self.canvas.surface(card, round(rules::PANEL - 4.), &look);
        let pad = rules::PAD;
        self.canvas.circle(dot(card.l + pad + 18., card.t + pad + 18.), 18., alpha(look.text, 0.1));
        self.canvas.icon(sign, rect(card.l + pad, card.t + pad, card.l + pad + 36., card.t + pad + 36.), 16., look.text);
        self.canvas.text(title, rect(card.l + pad + 48., card.t + pad, card.r - pad, card.t + pad + 36.), Font::Strong, look.text);
        self.canvas.text_in(says, rect(card.l + pad, card.t + pad + 50., card.r - pad, card.b - 64.), Font::Body, alpha(look.text, 0.78), Align::Left, true);
        let each = (w - 2. * pad - rules::GAP) / 2.;
        let cancel = rect(card.l + pad, card.b - pad - 36., card.l + pad + each, card.b - pad);
        let go = rect(cancel.r + rules::GAP, cancel.t, card.r - pad, cancel.b);
        self.canvas.fill(cancel, alpha(look.text, 0.1), round(rules::ROW + 2.));
        self.canvas.text_in("Cancel", cancel, Font::Strong, look.text, Align::Center, false);
        self.canvas.fill(go, if i >= 2 { crate::look::on_white(look.danger) } else { look.accent }, round(rules::ROW + 2.));
        self.canvas.text_in(does, go, Font::Strong, if i >= 2 { rgb(0xFFFFFF, 1.) } else { look.on_accent }, Align::Center, false);
        self.ask = [cancel, go];
    }

    /// Whether the press that ends here began on something else.
    fn slid_off(&mut self, l: LPARAM) -> bool {
        let to = self.mouse(l);
        let Some(from) = self.went.take() else { return true };
        let on = |p: Dot| {
            if self.esc.has(p) || !self.panel.has(p) {
                return (true, None, None, None);
            }
            if self.typed.is_empty() { (false, self.zones.iter().find(|z| z.0.has(p)).map(|z| z.1), None, None) } else { (false, None, self.acts.iter().position(|a| a.0.has(p)), self.lines.iter().position(|r| r.has(p))) }
        };
        on(from) != on(to)
    }

    /// A small chip for a key, its right edge at `right`. Gives back where it begins.
    fn key(&self, right: f32, middle: f32, words: &str, ink: Color, much: f32) -> f32 {
        let w = self.canvas.measure(words, Font::Small) + 12.;
        let r = rect(right - w, middle - 10., right, middle + 10.);
        self.canvas.fill(r, faded(alpha(ink, 0.08), much), if self.square { 0. } else { rules::CHIP });
        self.canvas.text_in(words, r, Font::Small, faded(alpha(ink, rules::SECOND), much), Align::Center, false);
        r.l
    }

    fn results(&mut self, whole: Rect) {
        let look = self.look;
        let now = ticks();
        // Everything below is reckoned from the top of the surface.
        let top = whole.t + FIELD;
        self.acts.clear();
        self.lines.clear();
        if self.found.is_empty() {
            self.split = whole.r;
            self.canvas.text_in("No results", rect(0., top + 8., whole.r, top + 8. + ROW), Font::Body, look.dim, Align::Center, false);
            return;
        }
        let square = self.square;
        let round = move |r: f32| if square { 0. } else { r };
        self.split = whole.r - SIDE - 10.;
        // The ground of the chosen line slides to it: quick at first, soft at the end.
        let aim = self.chosen as f32;
        let passed = now.saturating_sub(self.slid_at).min(100) as f32;
        self.slid_at = now;
        self.slid = rules::follow(self.slid, aim, passed);
        if (aim - self.slid).abs() < 0.01 {
            self.slid = aim;
        } else {
            crate::beat::on(self.hwnd, 1);
        }
        self.lines = (0..self.found.len()).map(|i| rect(0., top + 8. + i as f32 * ROW, self.split, top + 8. + (i + 1) as f32 * ROW)).collect();
        let since = now.saturating_sub(self.listed) as f32;
        let t = top + 8. + self.slid * ROW;
        self.canvas.fill(rect(8., t, self.split - rules::GAP, t + ROW), faded(look.chosen, rules::ease(since / rules::CONTENT)), round(rules::inner(rules::PANEL, 8.)));
        let chosen = self.found[self.chosen].clone();
        for (i, f) in self.found.clone().iter().enumerate() {
            // The lines come one after another, each from a little lower.
            let much = rules::ease((since - i as f32 * rules::AFTER) / rules::CONTENT);
            let low = (1. - much) * 6.;
            let row = rect(8., top + 8. + i as f32 * ROW + low, self.split - rules::GAP, top + 8. + (i + 1) as f32 * ROW + low);
            let spot = rect(row.l + 10., row.t + (ROW - 28.) / 2., row.l + 38., row.t + (ROW + 28.) / 2.);
            // On the chosen line the words and the sign take the colour that reads on it, as the ground slides there.
            let over = 1. - (i as f32 - self.slid).abs().min(1.);
            let ink = crate::look::mix(look.text, look.on_chosen, if over > 0.5 { 1. } else { 0. });
            match self.picture(&f.icon) {
                Some(icon) => self.canvas.image(&icon, spot, much),
                None if f.sign != 0 => self.canvas.icon(f.sign, spot, 17., faded(alpha(ink, 0.8), much)),
                None => {}
            }
            let mut kind = f.kind.clone();
            let mut right = row.r - 12.;
            if i == self.chosen {
                if self.armed {
                    kind = "Press Enter again to confirm".into();
                } else if self.copied {
                    kind = "Copied".into();
                }
                // What Enter does with the chosen one, and the key for it.
                let words = ways(f, &self.menu).first().map_or("Open", |w| w.1);
                right = self.key(right, (row.t + row.b) / 2., "Enter", look.on_chosen, much) - 8.;
                let w = self.canvas.measure(words, Font::Small);
                self.canvas.text_in(words, rect(right - w - 2., row.t, right, row.b), Font::Small, faded(alpha(look.on_chosen, rules::SECOND), much), Align::Right, false);
                right -= w + 12.;
            }
            let words = rect(spot.r + 12., row.t, right, row.b);
            self.canvas.text(&f.name, rect(words.l, row.t + 4., words.r, row.t + 25.), if matches!(f.act, Do::Copy(_)) { Font::Strong } else { Font::Body }, faded(ink, much));
            self.canvas.text(&kind, rect(words.l, row.t + 22., words.r, row.b - 4.), Font::Small, faded(alpha(ink, rules::LABEL + 0.1), much));
        }

        // The card of the chosen result: what it is, and what can be done with it. It fades over when another is chosen.
        if self.carded != chosen.name {
            self.carded = chosen.name.clone();
            self.card_at = now;
            crate::beat::on(self.hwnd, 1);
        }
        let much = rules::ease(now.saturating_sub(self.card_at) as f32 / rules::CONTENT).min(rules::ease((since - rules::AFTER) / rules::CONTENT));
        // As tall as the room beside the list.
        let card = rect(self.split, top + 8., whole.r - 10., whole.b - FOOT - 8.);
        self.canvas.fill(card, faded(if look.back == DROP { look.plate() } else { alpha(look.text, 0.05) }, rules::ease(since / rules::CONTENT)), round(rules::CARD));
        let middle = (card.l + card.r) / 2.;
        let spot = rect(middle - 28., card.t + 26., middle + 28., card.t + 82.);
        match self.picture(&chosen.icon) {
            Some(icon) => self.canvas.image(&icon, spot, much),
            None if chosen.sign != 0 => {
                self.canvas.circle(dot(middle, card.t + 54.), 28., faded(alpha(look.text, 0.08), much));
                self.canvas.icon(chosen.sign, spot, 24., faded(look.text, much));
            }
            None => {}
        }
        self.canvas.text_in(&chosen.name, rect(card.l + rules::CARD_PAD, card.t + 92., card.r - rules::CARD_PAD, card.t + 116.), Font::Strong, faded(look.text, much), Align::Center, false);
        self.canvas.text_in(&chosen.kind, rect(card.l + rules::CARD_PAD, card.t + 114., card.r - rules::CARD_PAD, card.t + 134.), Font::Small, faded(alpha(look.text, rules::SECOND), much), Align::Center, false);
        for (n, (sign, words, keys, way)) in ways(&chosen, &self.menu).into_iter().enumerate() {
            let row = rect(card.l + 8., card.t + 150. + n as f32 * WAY, card.r - 8., card.t + 150. + (n + 1) as f32 * WAY);
            if self.hot_way == Some(n) {
                self.canvas.fill(row, look.hover, round(rules::inner(rules::PANEL, 8.)));
            }
            self.canvas.icon(sign, rect(row.l + 6., row.t, row.l + 30., row.b), 14., faded(alpha(look.text, rules::SECOND), much));
            // One quiet chip for the keys, and only where the words still fit beside it: the words come first.
            let mut right = row.r - 8.;
            let keys = keys.split_whitespace().collect::<Vec<_>>().join("+");
            let said = self.canvas.measure(&crate::words::said(words), Font::Small);
            if !keys.is_empty() && row.l + 36. + said + 8. + self.canvas.measure(&keys, Font::Small) + 12. <= right {
                right = self.key(right, (row.t + row.b) / 2., &keys, look.text, much * 0.7) - 4.;
            }
            self.canvas.text(words, rect(row.l + 36., row.t, right - 4., row.b), Font::Small, faded(look.text, much));
            self.acts.push((row, way));
        }

        // The keys, at the foot.
        let foot = (whole.b - FOOT + whole.b) / 2.;
        self.canvas.fill(rect(0., whole.b - FOOT, whole.r, whole.b - FOOT + 1.), look.line, 0.);
        let mut x = PAD;
        for (keys, words) in [("\u{2191} \u{2193}", "move"), ("Enter", "choose")] {
            for key in keys.split_whitespace() {
                let w = self.canvas.measure(key, Font::Small) + 12.;
                self.key(x + w, foot, key, look.text, 1.);
                x += w + 4.;
            }
            let w = self.canvas.measure(words, Font::Small);
            self.canvas.text(words, rect(x + 4., whole.b - FOOT, x + w + 8., whole.b), Font::Small, alpha(look.text, rules::LABEL + 0.1));
            x += w + 22.;
        }
    }

    /// A soft plate for a tile or a button, a little stronger under the mouse.
    fn plate(&self, r: Rect, hit: Hit, round: f32, rest: f32) {
        let look = self.look;
        let hot = self.hot == Some(hit);
        if hot || rest > 0. {
            self.canvas.fill(r, if hot { look.hover } else { alpha(look.text, rest) }, if self.square { 0. } else { round });
        }
        if self.square && rest > 0. {
            self.canvas.stroke(r, look.line, 0., 1.);
        }
        if hot && self.keyed {
            self.canvas.stroke(r.inset(1., 1.), look.text, if self.square { 0. } else { round - 1. }.max(0.), 2.);
        }
    }

    /// What the menu shows before anything is typed.
    fn home(&mut self, whole: Rect) {
        let look = self.look;
        let mut zones = Vec::new();
        let glance = crate::bar::glance().unwrap_or_default();
        let (l, r) = (PAD, whole.r - PAD);

        // Each group arrives after the one above it, once the window has begun to grow.
        let since = ticks().saturating_sub(self.born);
        let arrive = |c: &Canvas, place: usize| c.part(rules::content(since, place), 6.);

        // ---- four tiles: the time, the weather, what plays, the PC
        let mut y = whole.t + FIELD + if look.mac && !self.square { 14. } else { PAD };
        let (pinned, recent, _) = self.plan();
        arrive(&self.canvas, 0);
        let tile_w = (r - l - 3. * GAP) / 4.;
        let mac = look.mac && !self.square;
        let cell_h = if mac { MAC_CELL } else { CELL };
        for n in 0..if mac { 0 } else { 4 } {
            let t = rect(l + n as f32 * (tile_w + GAP), y, l + n as f32 * (tile_w + GAP) + tile_w, y + TILE);
            self.plate(t, Hit::Tile(n), 14., 0.055);
            zones.push((t, Hit::Tile(n)));
            let inner = t.inset(14., 10.);
            let name = self.tiles.get(n).cloned().unwrap_or_default();
            // A tile that was just changed lets its new words come in softly.
            let come = if self.turned.0 == n { crate::peek::ease((ticks().saturating_sub(self.turned.1)) as f32 / 220.) } else { 1. };
            let (upper, lower) = (rect(inner.l, inner.t, inner.r, inner.t + 38.), rect(inner.l, inner.t + 38., inner.r, inner.b));
            match name.as_str() {
                // Out of the notch the time stands at the top already: here comes what is next today, or the day.
                "clock" if self.notch.is_some() => {
                    let (large, small) = crate::bar::ahead();
                    self.canvas.text(&large, upper, Font::Title, look.text);
                    self.canvas.text(&small, lower, Font::Small, look.dim);
                }
                "clock" => {
                    let (time, date) = crate::bar::clock_now(glance.seconds);
                    self.canvas.text(&time, upper, Font::Title, look.text);
                    self.canvas.text(&date, lower, Font::Small, look.dim);
                }
                "weather" if glance.weather.town.is_empty() => {
                    // The sign small above, and under it room for the words on two lines.
                    self.canvas.icon(0xE753, rect(inner.l - 4., inner.t, inner.l + 22., inner.t + 24.), 18., look.faint);
                    self.canvas.text_in(&if glance.town.is_empty() { "Choose a city".to_string() } else { glance.town.clone() }, rect(inner.l, inner.t + 26., inner.r, t.b - 6.), Font::Small, look.dim, Align::Left, true);
                }
                "weather" => {
                    let (sky, sign) = crate::weather::sky(glance.weather.code);
                    self.canvas.icon(sign, rect(inner.l - 4., upper.t, inner.l + 28., upper.b), 22., look.text);
                    self.canvas.text(&format!("{:.0}°", glance.weather.degrees), rect(inner.l + 36., upper.t, inner.r, upper.b), Font::Title, look.text);
                    self.canvas.text(&format!("{}  {}", crate::words::said(sky), crate::words::said(&glance.town)), lower, Font::Small, look.dim);
                }
                "playing" => match (&glance.song, glance.timer) {
                    (_, Some(left)) => {
                        self.canvas.text(&format!("{:02}:{:02}", left / 60, left % 60), upper, Font::Title, look.text);
                        self.canvas.text("Timer", lower, Font::Small, look.dim);
                    }
                    (Some(song), _) => {
                        self.canvas.icon(if song.playing { 0xE769 } else { 0xE768 }, rect(inner.l - 6., upper.t, inner.l + 22., upper.b), 16., look.text);
                        self.canvas.text(&song.title, rect(inner.l + 28., upper.t, inner.r, upper.b), Font::Strong, look.text);
                        self.canvas.text(&song.artist, lower, Font::Small, look.dim);
                    }
                    _ => {
                        self.canvas.icon(0xE8D6, rect(inner.l - 4., upper.t, inner.l + 28., upper.b), 22., look.faint);
                        self.canvas.text("Nothing playing", lower, Font::Small, look.dim);
                    }
                },
                "pc" => {
                    let mut lines = vec![("CPU", glance.now.processor), ("RAM", glance.now.memory)];
                    if let Some(b) = glance.now.battery {
                        lines.push(("Battery", b));
                    }
                    let each = inner.h() / lines.len() as f32;
                    for (k, (name, part)) in lines.iter().enumerate() {
                        let row = rect(inner.l, inner.t + k as f32 * each, inner.r, inner.t + (k + 1) as f32 * each);
                        let name_w = self.canvas.measure(name, Font::Small) + 8.;
                        self.canvas.text(name, row, Font::Small, look.dim);
                        let bar = rect(row.l + name_w.max(38.), (row.t + row.b) / 2. - 2.5, row.r, (row.t + row.b) / 2. + 2.5);
                        let round = if self.square { 0. } else { 2.5 };
                        self.canvas.fill(bar, look.line, round);
                        let warm = *name != "Battery" && *part > 90 || *name == "Battery" && *part < 15;
                        self.canvas.fill(rect(bar.l, bar.t, bar.l + bar.w() * (*part).min(100) as f32 / 100., bar.b), if warm { look.danger } else { look.accent }, round);
                    }
                }
                other => {
                    // A widget of the bar, large: what it is above, what it says below.
                    let said = crate::bar::said(&[other.to_string()]).into_iter().next();
                    let title = crate::settings::MORE.iter().find(|m| m.0 == other).map_or(other, |m| m.1);
                    self.canvas.text(title, rect(inner.l, inner.t, inner.r, inner.t + 20.), Font::Small, alpha(look.dim, come));
                    let value = rect(inner.l, inner.t + 22., inner.r, inner.b);
                    match said {
                        Some((1, _, words, _)) => {
                            crate::bar::draw_moon(&self.canvas, dot(inner.l + 15., (value.t + value.b) / 2.), 14., crate::bar::moon_round(), &look);
                            self.canvas.text(&words, rect(inner.l + 40., value.t, inner.r, value.b), Font::Strong, alpha(look.text, come));
                        }
                        Some((sign, name, words, _)) => {
                            let mut x = inner.l;
                            if sign > 1 {
                                self.canvas.icon(sign, rect(x - 4., value.t, x + 24., value.b), 18., alpha(look.text, 0.8 * come));
                                x += 32.;
                            }
                            let words = if name.is_empty() || title.contains(name.as_str()) { words } else { format!("{name}  {words}") };
                            self.canvas.text(&words, rect(x, value.t, inner.r, value.b), Font::Title, alpha(look.text, come));
                        }
                        None => self.canvas.text("No data yet", value, Font::Small, alpha(look.faint, come)),
                    }
                }
            }
            // Under the mouse: two small arrows that change what the tile shows.
            if matches!(self.hot, Some(Hit::Tile(h) | Hit::Turn(h, _)) if h == n) {
                for (k, forward) in [(0., false), (1., true)] {
                    let arrow = rect(t.r - 46. + k * 22., t.t + 4., t.r - 24. + k * 22., t.t + 26.);
                    if self.hot == Some(Hit::Turn(n, forward)) {
                        self.canvas.fill(arrow, look.selected, if self.square { 0. } else { 11. });
                    }
                    self.canvas.icon(if forward { 0xE76C } else { 0xE76B }, arrow, 9., look.dim);
                    zones.push((arrow, Hit::Turn(n, forward)));
                }
            }
        }
        if !mac {
            y += TILE + PAD;
        }

        // ---- the programs: the ones used most, or all of them
        arrive(&self.canvas, 1);
        let strip = whole.b - STRIP - PAD;
        let head = rect(l, y, r, y + 26.);
        self.canvas.text(if self.every { "All apps" } else { "Pinned" }, head, Font::Small, alpha(look.text, rules::LABEL + 0.1));
        // The way to the other list: quiet words like the label, with a ground only under the mouse.
        let words = if self.every { "Pinned" } else { "All apps" };
        let chip_w = self.canvas.measure(&crate::words::said(words), Font::Small) + 30.;
        // Its arrow ends where the tiles end; the ground under the mouse reaches a little further.
        let chip = rect(r - chip_w, y + 1., r + 8., y + 25.);
        self.plate(chip, Hit::Every, rules::ROW, 0.);
        self.canvas.text_in(words, rect(chip.l + 8., chip.t, chip.r - 20., chip.b), Font::Small, alpha(look.text, if self.hot == Some(Hit::Every) { 1. } else { rules::SECOND }), Align::Right, false);
        self.canvas.icon(if self.every { 0xE76B } else { 0xE76C }, rect(chip.r - 20., chip.t, chip.r - 4., chip.b), 8., alpha(look.text, rules::SECOND));
        zones.push((chip, Hit::Every));
        y += 30.;
        let grid = self.grid();
        let cell_w = (r - l) / COLUMNS as f32;
        // All of them take the room down to the foot; the pinned ones as many rows as the plan gives them.
        let rows = if self.every { ((strip - 8. - y) / cell_h).max(1.) as usize } else { pinned };
        let all_rows = grid.len().div_ceil(COLUMNS);
        self.first = self.first.min(all_rows.saturating_sub(rows));
        self.shown = grid.iter().map(|g| g.0.clone()).collect();
        for (n, (path, name)) in grid.iter().enumerate().skip(self.first * COLUMNS).take(rows * COLUMNS) {
            let (col, row) = (n % COLUMNS, n / COLUMNS - self.first);
            let cell = rect(l + col as f32 * cell_w, y + row as f32 * cell_h, l + (col + 1) as f32 * cell_w, y + (row + 1) as f32 * cell_h);
            let hit = Hit::Grid(n);
            self.plate(cell.inset(2., 2.), hit, if mac { 18. } else { 12. }, 0.);
            zones.push((cell, hit));
            // Under the mouse, a small pin says that this one was pinned: the other mouse button pins and unpins.
            if self.hot == Some(hit) && self.menu.iter().any(|p| p.eq_ignore_ascii_case(path)) {
                self.canvas.icon(0xE718, rect(cell.r - 22., cell.t + 4., cell.r - 6., cell.t + 20.), 9., alpha(look.text, rules::SECOND));
            }
            let lift = if self.hot == Some(hit) { 2. } else { 0. };
            let (cx, cy) = ((cell.l + cell.r) / 2., cell.t + if mac { 38. } else { 30. } - lift);
            let half = if mac { 24. } else { 18. } + lift / 2.;
            match self.picture(path) {
                Some(icon) => self.canvas.image(&icon, rect(cx - half, cy - half, cx + half, cy + half), 1.),
                None => self.canvas.fill(rect(cx - 16., cy - 16., cx + 16., cy + 16.), look.line, 8.),
            }
            self.canvas.text_in(name, rect(cell.l + 6., cell.t + if mac { 68. } else { 52. }, cell.r - 6., cell.b - 6.), Font::Small, look.text, Align::Center, true);
        }
        if self.every && all_rows > rows {
            // A thin mark at the side for how far down the list is.
            let track = rect(whole.r - 7., y, whole.r - 4., y + rows as f32 * cell_h);
            let part = rows as f32 / all_rows as f32;
            let from = track.t + track.h() * self.first as f32 / all_rows as f32;
            self.canvas.fill(rect(track.l, from, track.r, from + track.h() * part), look.faint, 1.5);
        }
        y += rows as f32 * cell_h + 8.;

        if !self.every && !mac {
            // ---- the files opened last
            if recent > 0 {
                arrive(&self.canvas, 2);
                self.canvas.text("Recent", rect(l, y, r, y + 26.), Font::Small, alpha(look.text, rules::LABEL + 0.1));
                y += 26.;
                let half = (r - l) / 2.;
                for (n, (name, path)) in self.lately.clone().iter().enumerate().take(recent * 2) {
                    let row = rect(l + (n % 2) as f32 * half, y + (n / 2) as f32 * LATELY, l + (n % 2 + 1) as f32 * half, y + (n / 2 + 1) as f32 * LATELY);
                    let hit = Hit::File(n);
                    self.plate(row.inset(2., 1.), hit, rules::ROW, 0.);
                    zones.push((row, hit));
                    let spot = rect(row.l + 10., row.t + 8., row.l + 32., row.b - 8.);
                    match self.picture(path) {
                        Some(icon) => self.canvas.image(&icon, spot, 1.),
                        None => self.canvas.icon(0xE8A5, spot, 15., look.dim),
                    }
                    // Under the name: the folder it lies in.
                    let folder = std::path::Path::new(path).parent().and_then(|p| p.file_name()).map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
                    self.canvas.text(name, rect(spot.r + 10., row.t + 2., row.r - 10., row.t + 21.), Font::Small, look.text);
                    self.canvas.text(&folder, rect(spot.r + 10., row.t + 18., row.r - 10., row.b - 2.), Font::Small, alpha(look.text, rules::LABEL));
                }
                y += recent as f32 * LATELY + 10.;
            }
            // ---- the folders people keep their things in
            if strip - y >= 40. {
                arrive(&self.canvas, 3);
                let each = (r - l - 5. * 8.) / 6.;
                // All as wide as each other, unless a name needs more: then each has its own width, and the rest is shared.
                let needs = PLACES.map(|p| 40. + self.canvas.measure(&crate::words::said(p.0), Font::Small));
                let spare = if needs.iter().any(|n| *n > each) { Some((each * 6. - needs.iter().sum::<f32>()) / 6.) } else { None };
                let mut from = l;
                for (n, (name, sign, _)) in PLACES.iter().enumerate() {
                    let chip = rect(from, y, from + spare.map_or(each, |s| needs[n] + s), y + 34.);
                    from = chip.r + 8.;
                    self.plate(chip, Hit::Place(n), 10., 0.055);
                    zones.push((chip, Hit::Place(n)));
                    self.canvas.icon(*sign, rect(chip.l + 6., chip.t, chip.l + 32., chip.b), 14., alpha(look.text, rules::SECOND));
                    self.canvas.text(name, rect(chip.l + 34., chip.t, chip.r - 4., chip.b), Font::Small, look.text);
                }
            }
        }

        // ---- the strip at the bottom: who is at the PC, and the buttons
        arrive(&self.canvas, 4);
        // A card of its own, like the tiles: the name at one end, the signs at the other.
        let (l, r) = (PAD + 9., whole.r - PAD - 2.);
        let round = if self.square { 0. } else if mac { STRIP / 2. } else { rules::inner(crate::kit::NOTCH_ROUND, PAD) };
        self.canvas.fill(rect(PAD, strip, whole.r - PAD, strip + STRIP), if look.back == DROP && look.plate().a > 0.02 { look.plate() } else { alpha(look.text, 0.06) }, round);
        let cy = strip + STRIP / 2.;
        let user = std::env::var("USERNAME").unwrap_or_default();
        self.canvas.circle(dot(l + 13., cy), 13., alpha(look.text, 0.12));
        self.canvas.text_in(&user.chars().take(1).collect::<String>().to_uppercase(), rect(l, cy - 13., l + 26., cy + 13.), Font::Strong, look.text, Align::Center, false);
        let buttons = [(Hit::Power(3), 0xE7E8u16, "Shut down"), (Hit::Power(2), 0xE777, "Restart"), (Hit::Power(1), 0xE708, "Sleep"), (Hit::Power(0), 0xE72E, "Lock"), (Hit::Yours, 0xE713, "Dockt Settings"), (Hit::Walls, 0xE91B, "Wallpapers")];
        let mut x = r;
        for (hit, sign, _) in buttons {
            let b = rect(x - 36., cy - 18., x, cy + 18.);
            self.plate(b, hit, rules::ROW, 0.);
            self.canvas.icon(sign, b, 16., look.text);
            zones.push((b, hit));
            x -= 40.;
        }
        // Beside the name: what the button under the mouse does, or what waits for a second press.
        let says = match self.hot {
            Some(Hit::Settings) => "Windows Settings".to_string(),
            Some(hot) => buttons.iter().find(|b| b.0 == hot).map_or(user.clone(), |b| b.2.to_string()),
            _ => user.clone(),
        };
        // The name and the picture open the settings of Windows; the gear opens Dockt's own.
        let who = rect(PAD, strip, (l + 44. + self.canvas.measure(&user, Font::Small)).min(x), strip + STRIP);
        self.plate(who, Hit::Settings, round, 0.);
        zones.push((who, Hit::Settings));
        self.canvas.text(&says, rect(l + 36., strip, x, strip + STRIP), Font::Small, look.text);
        self.canvas.part(1., 0.);
        self.hint(&zones, whole);
        self.zones = zones;
    }

    /// What is here for a screen reader: the line, then the results and what the chosen one offers, or the menu.
    fn spoken(&self) {
        use crate::speak::{Kind, Part, parts, pixels};
        let from = self.notch.map_or(dot(0., 0.), |g| g.origin);
        let moved = |r: Rect| rect(r.l + from.x, r.t + from.y, r.r + from.x, r.b + from.y);
        let mut all = vec![Part { kind: Kind::Line, name: crate::words::said("Search").into_owned(), says: self.typed.clone(), focus: !self.keyed && (self.typed.is_empty() || self.found.is_empty()), place: pixels(&self.canvas, moved(self.line)), ..Default::default() }];
        if self.typed.is_empty() {
            all.extend(parts(&self.canvas, self.zones.iter().map(|z| (z.0, z.1)), |hit, p| {
                match hit {
                    Hit::Power(n) => p.name = ["Lock", "Sleep", "Restart", "Shut down", "Sign out"][n.min(4)].into(),
                    Hit::Yours => p.name = "Dockt settings".into(),
                    Hit::Walls => p.name = "Wallpapers".into(),
                    Hit::Turn(_, on) => p.name = if on { "Next" } else { "Previous" }.into(),
                    _ => {}
                }
                p.focus = self.keyed && self.hot == Some(hit);
            }));
        } else {
            for (n, (r, f)) in self.lines.iter().zip(&self.found).enumerate() {
                let name = [&*crate::words::said(&f.name), &*crate::words::said(&f.kind)].iter().filter(|w| !w.is_empty()).copied().collect::<Vec<_>>().join(", ");
                all.push(Part { kind: Kind::Row, name, focus: n == self.chosen, place: pixels(&self.canvas, moved(*r)), ..Default::default() });
            }
            if let Some(f) = self.found.get(self.chosen) {
                for ((r, _), way) in self.acts.iter().zip(ways(f, &self.menu)) {
                    all.push(Part { name: crate::words::said(way.1).into_owned(), place: pixels(&self.canvas, moved(*r)), ..Default::default() });
                }
            }
        }
        crate::speak::note(self.hwnd, "Search", all);
    }

    fn state(&self) {
        let mut out = format!("typed {}\r\nvisible {}\r\nprograms {}\r\nfiles {}\r\n", self.typed, self.visible() as u8, self.all.len(), self.files.len());
        out += &format!("home {} zones {} lately {} every {}\r\n", self.typed.is_empty() as u8, self.zones.len(), self.lately.len(), self.every as u8);
        let from = self.notch.map_or(dot(0., 0.), |g| g.origin);
        out += &format!("origin {:.0} {:.0}\r\nkeyed {} {:?}\r\n", from.x, from.y, self.keyed as u8, self.hot);
        for (r, hit) in &self.zones {
            out += &format!("zone {:?} {:.0} {:.0}\r\n", hit, (r.l + r.r) / 2., (r.t + r.b) / 2.);
        }
        if self.typed.is_empty() {
            self.grid().iter().for_each(|g| out += &format!("shown {}\r\n", g.1));
        }
        for f in &self.found {
            out += &format!("found {}\t{}\t{:?}\r\n", f.name, f.kind, f.act);
        }
        // The card of the chosen result and what it offers, with where a press lands.
        if let Some(i) = self.power {
            out += &format!("ask {i} {:.0} {:.0} {:.0} {:.0}\r\n", (self.ask[0].l + self.ask[0].r) / 2., (self.ask[0].t + self.ask[0].b) / 2., (self.ask[1].l + self.ask[1].r) / 2., (self.ask[1].t + self.ask[1].b) / 2.);
        }
        out += &format!("pins {}\r\nselected {}\r\n", self.menu.join("|"), self.field.selected(&self.typed));
        out += &format!("line {:.0} {:.0} {:.0}\r\n", self.line.l, self.line.r, (self.line.t + self.line.b) / 2.);
        out += &format!("esc {:.0} {:.0}\r\n", (self.esc.l + self.esc.r) / 2., (self.esc.t + self.esc.b) / 2.);
        if !self.typed.is_empty() && let Some(f) = self.found.get(self.chosen) {
            out += &format!("card {}\r\n", f.name);
            for (n, r) in self.lines.iter().enumerate() {
                out += &format!("row {n} {:.0} {:.0}\r\n", (r.l + r.r) / 2., (r.t + r.b) / 2.);
            }
            for (n, (r, way)) in self.acts.iter().enumerate() {
                let words = ways(f, &self.menu).get(n).map_or("", |w| w.1);
                out += &format!("action {n} {way:?} {:.0} {:.0} {words}\r\n", (r.l + r.r) / 2., (r.t + r.b) / 2.);
            }
        }
        _ = std::fs::write(join(&folder(), "find.txt"), out);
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
            WM_TOGGLE => {
                let done = with(|s| {
                    let was = s.visible();
                    match w.0 {
                        0 if was => s.hide(),
                        0 => s.show(),
                        // The pinned programs by the keys: the first of them, and each time the next.
                        APPS => {
                            if !was {
                                s.show();
                            }
                            SetTimer(Some(hwnd), FIRST, if was { 10 } else { 120 }, None);
                        }
                        // Asked for from outside: only the card that asks first.
                        n => {
                            if !was {
                                s.show();
                            }
                            s.power = Some((n - 1).min(ASKS.len() - 1));
                            s.redraw();
                        }
                    }
                    was
                });
                crate::switch::note(format!("search asked for: {}, shown now {}", done.map_or("busy", |was| if was { "was open" } else { "was closed" }), IsWindowVisible(hwnd).as_bool()));
                // In the middle of something: the press is not lost, it counts a moment later.
                if done.is_none() {
                    LATER.store(w.0, std::sync::atomic::Ordering::Relaxed);
                    SetTimer(Some(hwnd), 61, 30, None);
                }
            }
            WM_TIMER if w.0 == FIRST => {
                // Once they are drawn there is a place to go to.
                let waits = with(|s| {
                    if s.visible() && s.typed.is_empty() && s.zones.is_empty() {
                        return true;
                    }
                    if s.visible() && s.typed.is_empty() {
                        s.go(if s.keyed && s.hot.is_some() { VK_TAB } else { VK_DOWN }, false);
                    }
                    false
                });
                if waits == Some(false) {
                    _ = KillTimer(Some(hwnd), FIRST);
                }
            }
            WM_TIMER if w.0 == 61 => {
                _ = KillTimer(Some(hwnd), 61);
                _ = PostMessageW(Some(hwnd), WM_TOGGLE, WPARAM(LATER.load(std::sync::atomic::Ordering::Relaxed)), LPARAM(0));
            }
            WM_ACTIVATE => {
                if w.0 & 0xFFFF == 0 {
                    // It stays while the menu of one of its results is up.
                    if tasks::class_of(HWND(l.0 as *mut _)) == "DocktMenu" {
                        SetTimer(Some(hwnd), MENU_UP, 100, None);
                        return LRESULT(0);
                    }
                    with(|s| s.hide());
                } else {
                    // Coming to the front can arrive after it was asked for: without this the keys, Escape among them,
                    // would go nowhere.
                    _ = SetFocus(Some(hwnd));
                }
            }
            WM_CHAR => {
                with(|s| {
                    if s.power.is_none() && s.field.letter(&mut s.typed, w.0 as u32) {
                        s.search();
                    }
                });
            }
            // The card that asks takes the keys while it is there: Enter does it, Escape leaves it.
            WM_KEYDOWN if with(|s| s.power.is_some()) == Some(true) => {
                with(|s| match VIRTUAL_KEY(w.0 as u16) {
                    // Held a little long, the key that asked must not be the one that says yes.
                    VK_RETURN if !crate::base::repeats() => {
                        if let Some(i) = s.power.take() {
                            s.power_off(i);
                        }
                    }
                    VK_ESCAPE => {
                        s.power = None;
                        s.redraw();
                    }
                    _ => {}
                });
            }
            WM_KEYDOWN => {
                with(|s| match VIRTUAL_KEY(w.0 as u16) {
                    VK_ESCAPE => s.hide(),
                    VK_RETURN if crate::base::repeats() => {}
                    VK_RETURN if s.typed.is_empty() && s.keyed => {
                        if let Some(hit) = s.hot {
                            s.press(hit);
                        }
                    }
                    VK_UP | VK_DOWN | VK_LEFT | VK_RIGHT | VK_TAB if s.typed.is_empty() => s.go(VIRTUAL_KEY(w.0 as u16), GetKeyState(VK_SHIFT.0 as i32) < 0),
                    VK_P if GetKeyState(VK_CONTROL.0 as i32) < 0 => {
                        if s.found.get(s.chosen).is_some_and(|f| ways(f, &s.menu).iter().any(|w| w.3 == Way::Pin)) {
                            s.way(s.chosen, Way::Pin);
                        }
                    }
                    VK_RETURN => {
                        let (ctrl, shift) = (GetKeyState(VK_CONTROL.0 as i32) < 0, GetKeyState(VK_SHIFT.0 as i32) < 0);
                        let offered: Vec<Way> = s.found.get(s.chosen).map(|f| ways(f, &s.menu).into_iter().map(|w| w.3).collect()).unwrap_or_default();
                        if ctrl && shift && offered.contains(&Way::Admin) {
                            s.way(s.chosen, Way::Admin);
                        } else if ctrl && !shift && offered.contains(&Way::Where) {
                            s.way(s.chosen, Way::Where);
                        } else {
                            s.act(s.chosen);
                        }
                    }
                    VK_TAB if !s.found.is_empty() && GetKeyState(VK_SHIFT.0 as i32) < 0 => {
                        s.chosen = (s.chosen + s.found.len() - 1) % s.found.len();
                        (s.armed, s.copied) = (false, false);
                        s.redraw();
                    }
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
                    key => match s.field.key(&mut s.typed, key) {
                        crate::field::Did::Changed => s.search(),
                        crate::field::Did::Moved => s.redraw(),
                        crate::field::Did::Nothing => {}
                    },
                });
            }
            WM_TIMER if w.0 == MENU_UP => {
                if !crate::menu::up() {
                    _ = KillTimer(Some(hwnd), MENU_UP);
                    let front = GetForegroundWindow();
                    // Gone by a press on another program, the search goes too; else the keys are its own again.
                    if front != hwnd && !front.is_invalid() && !tasks::class_of(front).starts_with("Dockt") {
                        with(|s| s.hide());
                    } else if with(|s| s.gone == 0) == Some(true) && IsWindowVisible(hwnd).as_bool() {
                        _ = SetForegroundWindow(hwnd);
                        _ = SetFocus(Some(hwnd));
                    }
                }
            }
            WM_MENU => {
                with(|s| {
                    let Some((found, way)) = s.menu_on.take().zip([Way::Enter, Way::Admin, Way::Where, Way::Path, Way::Pin].get(w.0.wrapping_sub(1)).copied()) else { return };
                    if let Some(index) = s.found.iter().position(|f| f.act == found) {
                        s.chosen = index;
                        s.way(index, way);
                    }
                });
            }
            WM_RUN => {
                if w.0 == DARK {
                    let dark = !crate::system::is_dark();
                    crate::system::darken(dark);
                    // Dockt goes along where it was told to be dark or light itself.
                    let mut settings = Settings::load();
                    if settings.dark.is_some() {
                        settings.dark = Some(dark);
                        settings.save();
                        crate::bar::reread();
                    }
                } else if let Some(command) = crate::items::COMMANDS.get(w.0) {
                    crate::items::run(command);
                }
            }
            WM_TIMER if w.0 == 6 => {
                _ = KillTimer(Some(hwnd), 6);
                if with(|s| s.gone > 0) == Some(true) {
                    crate::away::hand(hwnd);
                }
            }
            // A film of a test: see `notch.rs`, whose clock it goes by.
            WM_FILM => {
                with(|s| {
                    if IsWindowVisible(hwnd).as_bool() && s.rise() {
                        s.paint();
                    }
                });
            }
            WM_TIMER if w.0 == HINT => {
                // Once to begin with, then a few steps while the hint fades in.
                let on = with(|s| {
                    s.redraw();
                    matches!(s.hot, Some(Hit::Grid(_))) && ticks().saturating_sub(s.rested) < HINT_AFTER + HINT_COMES
                });
                if on == Some(false) {
                    _ = KillTimer(Some(hwnd), HINT);
                } else {
                    SetTimer(Some(hwnd), HINT, 15, None);
                }
            }
            WM_TIMER if w.0 == 1 => {
                if with(|s| s.rise()) == Some(false) {
                    crate::beat::off(hwnd, 1);
                }
            }
            WM_TIMER => {
                // The tiles show the time and what the PC does, so they are drawn anew every second.
                with(|s| if s.typed.is_empty() { s.redraw() });
            }
            WM_MOUSEWHEEL => {
                with(|s| {
                    if s.every && s.typed.is_empty() {
                        s.first = s.first.saturating_add_signed(-clicks(w) as isize);
                        s.redraw();
                    }
                });
            }
            WM_MOUSEMOVE | WM_LBUTTONUP | WM_LBUTTONDOWN | WM_RBUTTONUP if with(|s| s.power.is_some()) == Some(true) => {
                with(|s| {
                    let p = s.mouse(l);
                    if message == WM_LBUTTONUP {
                        // The second button does it; anything else leaves the card.
                        match s.power.take() {
                            Some(i) if s.ask[1].has(p) => s.power_off(i),
                            _ => s.redraw(),
                        }
                    }
                });
            }
            WM_LBUTTONDOWN => {
                with(|s| {
                    let p = s.mouse(l);
                    s.went = Some(p);
                    if s.line.has(p) {
                        s.field.press(&s.canvas, &s.typed, p.x);
                        SetCapture(hwnd);
                        s.redraw();
                    }
                });
            }
            WM_CAPTURECHANGED => _ = with(|s| s.field.held = false),
            WM_MOUSEMOVE | WM_LBUTTONUP if with(|s| s.field.held) == Some(true) => {
                with(|s| {
                    s.field.pull(&s.canvas, &s.typed, s.mouse(l).x);
                    if message == WM_LBUTTONUP {
                        s.field.held = false;
                        _ = ReleaseCapture();
                    }
                    s.redraw();
                });
            }
            WM_MOUSELEAVE => {
                with(|s| {
                    if !s.keyed && s.hot.take().is_some() {
                        s.redraw();
                    }
                });
            }
            WM_RBUTTONUP => {
                // On a result it brings what can be done with it.
                let lines = with(|s| {
                    let p = s.mouse(l);
                    let row = s.lines.iter().position(|r| r.has(p)).filter(|n| !s.typed.is_empty() && *n < s.found.len())?;
                    s.chosen = row;
                    s.menu_on = Some(s.found[row].act.clone());
                    s.redraw();
                    Some(ways(&s.found[row], &s.menu).into_iter().map(|w| crate::menu::line(1 + [Way::Enter, Way::Admin, Way::Where, Way::Path, Way::Pin].iter().position(|o| *o == w.3).unwrap_or(0), w.0, w.1)).collect::<Vec<_>>())
                }).flatten();
                if let Some(lines) = lines {
                    crate::menu::show(hwnd, WM_MENU, lines, false);
                    return LRESULT(0);
                }
                // The other mouse button on one of the grid pins it to the menu, or takes it from there.
                with(|s| {
                    let p = s.mouse(l);
                    if !s.typed.is_empty() {
                        return;
                    }
                    if let Some(Hit::Grid(n)) = s.zones.iter().find(|z| z.0.has(p)).map(|z| z.1)
                        && let Some(what) = s.shown.get(n).cloned()
                    {
                        s.pin(&what);
                        let wanted = s.grid().into_iter().map(|g| g.0).collect();
                        s.want(wanted);
                        s.redraw();
                    }
                });
            }
            // Went down on one thing and was let go on another.
            WM_LBUTTONUP if with(|s| s.slid_off(l)) == Some(true) => {}
            WM_MOUSEMOVE | WM_LBUTTONUP if with(|s| s.typed.is_empty()) == Some(true) => {
                with(|s| {
                    let p = s.mouse(l);
                    // A press beside the surface, on the part of the window that shows nothing, sends it away.
                    if message == WM_LBUTTONUP && (s.esc.has(p) || !s.panel.has(p)) {
                        return s.hide();
                    }
                    let hit = s.zones.iter().find(|z| z.0.has(p)).map(|z| z.1);
                    // The mouse that only stands there takes nothing from the keys.
                    let still = (p.x - s.over.x).abs() + (p.y - s.over.y).abs() < 2.;
                    if message == WM_MOUSEMOVE && s.keyed && still {
                        return;
                    }
                    (s.over, s.keyed) = (p, false);
                    if message == WM_LBUTTONUP {
                        if let Some(hit) = hit {
                            s.press(hit);
                        }
                    } else if hit != s.hot {
                        (s.hot, s.rested) = (hit, ticks());
                        leaves(hwnd);
                        if matches!(hit, Some(Hit::Grid(_))) {
                            SetTimer(Some(hwnd), HINT, HINT_AFTER as u32, None);
                        }
                        s.redraw();
                    }
                });
            }
            WM_MOUSEMOVE | WM_LBUTTONUP => {
                with(|s| {
                    let p = s.mouse(l);
                    // A press beside the surface, on the part of the window that shows nothing, sends it away.
                    if message == WM_LBUTTONUP && (s.esc.has(p) || !s.panel.has(p)) {
                        return s.hide();
                    }
                    // The card: what can be done with the chosen result.
                    let on = s.acts.iter().position(|a| a.0.has(p));
                    if let (WM_LBUTTONUP, Some(n)) = (message, on) {
                        let way = s.acts[n].1;
                        return s.way(s.chosen, way);
                    }
                    if on != s.hot_way {
                        s.hot_way = on;
                        s.redraw();
                    }
                    if let Some(row) = s.lines.iter().position(|r| r.has(p)).filter(|n| *n < s.found.len()) {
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
            WM_LATELY => {
                let lately = take::<Vec<(String, String)>>(l);
                with(|s| {
                    s.lately = *lately;
                    if s.typed.is_empty() {
                        let wanted = s.lately.iter().map(|f| f.1.clone()).collect();
                        s.want(wanted);
                        s.redraw();
                    }
                });
            }
            WM_FILES => {
                let files = take::<Vec<(String, String)>>(l);
                with(|s| {
                    // Typed faster than they were read: the first time they come late.
                    let late = s.files.is_empty() && !s.typed.is_empty() && s.chosen == 0;
                    s.files = *files;
                    if late {
                        s.search();
                    }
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
        let theme = Settings::load().theme_of(crate::settings::PANELS);
        let Ok(canvas) = Canvas::new(hwnd, &theme) else { return };
        let find = Find { tiles: Settings::load().tiles, turned: (0, 0), hwnd, canvas, screen: Screen::default(), look: Look::read(&theme), square: false, typed: String::new(), all: Vec::new(), files: Vec::new(), uses: HashMap::new(), found: Vec::new(), chosen: 0, slid: 0., slid_at: 0, listed: 0, carded: String::new(), card_at: 0, split: 0., lines: Vec::new(), acts: Vec::new(), hot_way: None, esc: rect(0., 0., 0., 0.), armed: false, pictures: HashMap::new(), icons: HashMap::new(), copied: false, zones: Vec::new(), hot: None, keyed: false, over: Dot::default(), rested: 0, every: false, first: 0, lately: Vec::new(), pinned: Vec::new(), habits: HashMap::new(), shortcuts: HashMap::new(), born: 0, gone: 0, rest: (0, 0), top: false, cap: TALL, tall: 0., aim: 0., tall_at: 0, panel: rect(0., 0., 0., 0.), notch: None, staged: None, stale: Default::default(), power: None, ask: [Rect::default(); 2], field: Default::default(), line: Rect::default(), menu: Vec::new(), shown: Vec::new(), menu_on: None, went: None };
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

/// The glass of Start while it is the notch: where on the screen, and how round.
pub fn glass() -> Option<(RECT, f32)> {
    GLASS.get()
}

/// Sends the menu away, if it is out: something else on the bar was pressed.
pub fn close() {
    with(|s| s.hide());
}

/// Whether it stands there now. Asked from any thread.
pub fn shown() -> bool {
    unsafe { FindWindowW(CLASS, None).is_ok_and(|w| IsWindowVisible(w).as_bool()) }
}

/// It is on its way out: still seen, but what is typed is no longer for it.
static LEAVES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether it stands there and stays. Asked from any thread.
pub fn stays() -> bool {
    !LEAVES.load(std::sync::atomic::Ordering::SeqCst) && shown()
}

pub fn toggle() {
    called(0);
}

/// The pinned programs by the keys: opens with the first of them chosen, and goes to the next when asked again.
pub fn apps() {
    called(APPS);
}

/// Lock, sleep, restart, shut down or sign out (0 to 4) was asked for elsewhere: the card asks first, as ever.
pub fn ask(which: usize) {
    called(which + 1);
}

static LATER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn called(what: usize) {
    crate::panel::fold();
    unsafe {
        if let Ok(window) = FindWindowW(CLASS, None) {
            _ = PostMessageW(Some(window), WM_TOGGLE, WPARAM(what), LPARAM(0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_things_have_an_answer() {
        for (name, typed) in [("notepad", "المفكرة"), ("calculator", "الحاسبه"), ("settings", "اعدادات"), ("settings", "الإعدادات"), ("المفكرة", "notepad"), ("الإعدادات", "settings"), ("task manager", "ادارة المهام")] {
            assert!(fits_also(also(name), typed).is_some_and(|f| f >= 500), "{name} {typed}");
        }
        assert!(also("whatsapp").is_empty());
        for (typed, is) in [("https://example.com", "https://example.com"), ("example.com/A?b=1", "https://example.com/A?b=1"), ("www.dune.coffee", "https://www.dune.coffee"), ("HTTP://x.y", "HTTP://x.y")] {
            assert_eq!(address(typed).as_deref(), Some(is));
        }
        for typed in ["notepad.exe", "report.pdf", "3.14", "a b.com", ".com", "https://", "com", "1.5*2", "https://a\" b"] {
            assert_eq!(address(typed), None, "{typed}");
        }
        assert_eq!(place("c:"), Some(("c:\\".into(), true)));
        assert!(place("C:/Windows/").is_some_and(|p| p == ("C:\\Windows".into(), true)));
        assert!(place("%windir%\\notepad.exe").is_some_and(|p| !p.1));
        assert!(place("C:\\no such place").is_none() && place("notepad").is_none() && place("").is_none() && place("50%").is_none());
        for id in ACTIONS {
            assert!(crate::items::COMMANDS.iter().any(|c| c.id == id), "{id}");
        }
    }

    #[test]
    fn names_are_found_by_their_sound() {
        for (arabic, latin) in [("واتساب", "whatsapp"), ("كروم", "chrome"), ("فوتوشوب", "photoshop"), ("اكسل", "excel"), ("وورد", "word"), ("تيليجرام", "telegram"), ("ديسكورد", "discord"), ("سبوتيفاي", "spotify"), ("ويندوز", "windows"), ("جوجل", "google")] {
            assert!(sound(latin).starts_with(&sound(arabic)), "{arabic} {} / {latin} {}", sound(arabic), sound(latin));
        }
        assert_eq!(fits("whatsapp", "واتس"), Some(200));
        assert_eq!(fits("whatsapp", "whatsap"), Some(500));
        assert_eq!(fits("zoom", "زوم"), Some(200));
        assert_eq!(fits("visual studio code", "visual code"), Some(310));
        assert_eq!(fits("visual studio code", "visual paint"), None);
        assert_eq!(fits("get started", "سطح"), None);
        assert_eq!(fits("inno setup compiler", "سطح"), None);
        assert_eq!(fits("whatsapp", "whtasapp"), None.or(fits("whatsapp", "whtasapp")));
        assert!(near("watsapp", "whatsapp"));
        assert!(!near("notepad", "whatsapp"));
        assert_eq!(other_keys("صاشفسشحح"), "whatsapp");
    }
}

/// Opens the folder a file lies in, with the file chosen in it. Kept does it when it stands in for File Explorer.
pub fn show_in_folder(what: &str) {
    match kept_stands_in() {
        Some(kept) => _ = open(&kept, &format!("\"{what}\"")),
        None => _ = open("explorer.exe", &format!("/select,\"{what}\"")),
    }
}

#[cfg(test)]
mod sums {
    #[test]
    fn what_people_write() {
        for (typed, is) in [("200 + 15%", "230"), ("200 - 15% ", "170"), ("18% of 240", "43.2"), ("200 * 15%", "30"), ("2+3=", "5"), ("10 + 5% of 200", "20"), ("(100+10%)*2", "220"), ("٢٠٠ + ١٠%", "220"), ("1,200 / 4", "300")] {
            assert_eq!(super::sum(typed).as_deref(), Some(is), "{typed}");
        }
        for typed in ["w = whatsapp", "c++", "2026", "a-b", "="] {
            assert_eq!(super::sum(typed), None, "{typed}");
        }
        assert_eq!((super::timer("timer 1:30"), super::timer("timer 10 min"), super::timer("focus 25")), (Some(90), Some(600), Some(1500)));
    }
}
