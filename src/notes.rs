//! The notifications of other programs, with a login code picked out where one comes. They are read from the list Windows
//! itself keeps of them for this person (`wpndatabase.db`), only read: the list stays Windows' own, so nothing is lost
//! when this program ends. Nothing of what is read leaves the PC. `toast.rs` shows them as they arrive.
use crate::base::*;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::UI::Notifications::ToastNotificationManager;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Notifications::*;
use windows::core::*;

pub static ON: AtomicBool = AtomicBool::new(true);
static ALLOWED: AtomicBool = AtomicBool::new(false);
static RECENT: std::sync::Mutex<Vec<Note>> = std::sync::Mutex::new(Vec::new());

/// The notifications that wait in Windows right now, the newest first.
pub fn recent() -> Vec<Note> {
    if crate::base::demo() {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
        // Programs that every Windows has, by the names Windows knows them by, so that their own signs show.
        let one = |app: &str, from: &str, title: &str, body: &str, ago: i64, id: u32| Note { app: app.into(), title: title.into(), body: body.into(), code: String::new(), id, from: from.into(), when: now - ago, ..Default::default() };
        const EDGE: &str = "MSEdge";
        return vec![
            one("Microsoft Edge", EDGE, "Download finished", "logo-files.zip is ready to open", 120, 1),
            one("Microsoft Edge", EDGE, "Sara shared a page", "Brand colours, second round", 2400, 2),
            one("Settings", "windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel", "Update ready", "Restart tonight to finish", 600, 3),
            one("Terminal", "Microsoft.WindowsTerminal_8wekyb3d8bbwe!App", "Build finished", "No errors, 2 warnings", 5400, 4),
        ];
    }
    let mut all = OURS.lock().map(|r| r.clone()).unwrap_or_default();
    all.extend(RECENT.lock().map(|r| r.clone()).unwrap_or_default());
    all.sort_by_key(|n| std::cmp::Reverse(n.when));
    all
}

/// What this program itself has to say: an alarm, a day's reminder, a timer that is over. Windows knows nothing of these, so
/// they are kept here until they are taken away or this run ends.
static OURS: std::sync::Mutex<Vec<Note>> = std::sync::Mutex::new(Vec::new());
pub fn ours(title: String, body: String) -> Note {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0xF000_0000);
    let when = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let note = Note { app: crate::NAME.into(), title, body, id: NEXT.fetch_add(1, Ordering::Relaxed), when, long: true, ..Default::default() };
    if let Ok(mut all) = OURS.lock() {
        all.insert(0, note.clone());
        all.truncate(12);
    }
    note
}

/// Whether what arrives can be read and shown here right now. If not, Windows shows it as ever.
pub fn reads() -> bool {
    ON.load(Ordering::Relaxed) && ALLOWED.load(Ordering::Relaxed)
}

/// False: Windows does not hand notifications to this program.
pub fn allowed() -> bool {
    if crate::base::demo() {
        return true;
    }
    ALLOWED.load(Ordering::Relaxed)
}

/// Takes every notification out of the list of Windows.
pub fn clear() {
    OURS.lock().map(|mut r| r.clear()).unwrap_or_default();
    let gone = RECENT.lock().map(|mut r| std::mem::take(&mut *r)).unwrap_or_default();
    hide(gone.iter().map(|n| n.id).collect());
    std::thread::spawn(move || {
        let _com = Com::start();
        let Ok(history) = ToastNotificationManager::History() else { return };
        let mut from: Vec<&str> = gone.iter().map(|n| n.from.as_str()).collect();
        from.sort();
        from.dedup();
        for one in from {
            _ = history.ClearWithId(&h(one));
        }
    });
}

/// Takes one notification out of the list of Windows.
pub fn remove(id: u32) {
    if id >= 0xF000_0000
        && let Ok(mut r) = OURS.lock()
        && let Some(i) = r.iter().position(|n| n.id == id)
    {
        r.remove(i);
        return;
    }
    let mut gone = None;
    if let Ok(mut r) = RECENT.lock()
        && let Some(i) = r.iter().position(|n| n.id == id)
    {
        gone = Some(r.remove(i));
    }
    hide(vec![id]);
    let Some(note) = gone.filter(|n| !n.tag.is_empty()) else { return };
    std::thread::spawn(move || {
        let _com = Com::start();
        if let Ok(history) = ToastNotificationManager::History() {
            _ = history.RemoveGroupedTagWithId(&h(&note.tag), &h(&note.group), &h(&note.from));
        }
    });
}

/// Windows can take a notification away singly only where its program gave it a name. The others are left out of the list
/// here, by their numbers, until Windows itself lets them go.
static GONE: std::sync::Mutex<Option<Vec<u32>>> = std::sync::Mutex::new(None);
fn gone_file() -> String {
    join(&crate::settings::folder(), "notes-gone.txt")
}
fn with_gone<R>(f: impl FnOnce(&mut Vec<u32>) -> R) -> R {
    let mut gone = GONE.lock().unwrap_or_else(|e| e.into_inner());
    f(gone.get_or_insert_with(|| crate::base::words_in(gone_file()).unwrap_or_default().split_whitespace().filter_map(|n| n.parse().ok()).collect()))
}
fn hide(ids: Vec<u32>) {
    with_gone(|gone| {
        gone.extend(ids);
        let old = gone.len().saturating_sub(400);
        gone.drain(..old);
        _ = std::fs::write(gone_file(), gone.iter().map(u32::to_string).collect::<Vec<_>>().join(" "));
    });
}

/// How long ago a notification came, in few words.
pub fn ago(when: i64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let passed = (now - when).max(0);
    match passed {
        _ if when == 0 => String::new(),
        0..60 => crate::words::said("now").to_string(),
        60..3600 => crate::words::with("{} min", &[&(passed / 60).to_string()]),
        3600..86400 => crate::words::with("{} h", &[&(passed / 3600).to_string()]),
        _ => crate::words::with("{} d", &[&(passed / 86400).to_string()]),
    }
}

/// The waiting notifications with those of one program standing together, the program of the newest first.
pub fn grouped() -> Vec<Note> {
    let all = recent();
    let mut out: Vec<Note> = Vec::new();
    for note in &all {
        if out.iter().any(|o| o.id == note.id) {
            continue;
        }
        out.extend(all.iter().filter(|n| n.from == note.from && n.app == note.app).cloned());
    }
    out
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Note {
    pub app: String,
    pub title: String,
    pub body: String,
    /// The login code in it, when there is one.
    pub code: String,
    /// The number Windows knows it by, the name Windows knows its program by, and when it came (seconds since 1970).
    pub id: u32,
    pub from: String,
    pub when: i64,
    /// The name its program gave it, to take it away again.
    pub tag: String,
    pub group: String,
    /// What a press on it says to its program, and what its buttons and its field say.
    pub launch: String,
    pub by: By,
    pub acts: Vec<Act>,
    pub reply: Option<Reply>,
    /// A picture of its own, as a file, and whether it is meant to be round.
    pub picture: String,
    pub round: bool,
    /// It stays for longer.
    pub long: bool,
    /// An alarm, a call or a reminder: these stay with Windows, which alone can ring and remind again.
    pub rings: bool,
    /// It is one of those itself, not only something else that Windows has to show.
    pub calls: bool,
    /// Its program asked for no show, only for a place in the list.
    pub quiet: bool,
}

/// Who a press goes to: the program itself, whatever opens a link, or Windows (away with it).
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub enum By {
    #[default]
    Program,
    Link,
    Away,
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Act {
    pub words: String,
    pub says: String,
    pub by: By,
    /// It stands beside the field with this name and sends what is in it.
    pub field: String,
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Reply {
    pub name: String,
    pub hint: String,
}

/// A number of four to eight figures in a text that speaks of a code; also one written in two halves ("482 913").
pub fn code(text: &str) -> String {
    let lower = text.to_lowercase();
    // Whole words: "shopping" speaks of no PIN, and a barcode is none to sign in with.
    let speaks = lower.split(|c: char| !c.is_alphanumeric()).any(|w| matches!(w, "code" | "codes" | "otp" | "verification" | "passcode" | "pin")) || ["رمز", "كود", "التحقق"].iter().any(|w| lower.contains(w));
    if !speaks {
        return String::new();
    }
    let text = crate::words::figures(text);
    let all: Vec<char> = text.chars().collect();
    let figures = |at: usize| all.get(at..at + 3).is_some_and(|p| p.iter().all(char::is_ascii_digit));
    let ends = |at: Option<usize>| at.and_then(|at| all.get(at)).is_none_or(|c| !c.is_ascii_digit() && !matches!(c, '-' | '+'));
    if let Some(at) = (0..all.len().saturating_sub(6)).find(|&at| figures(at) && matches!(all[at + 3], ' ' | '-') && figures(at + 4) && ends(at.checked_sub(1)) && ends(Some(at + 7)) && !(at > 1 && all[at - 1] == ' ' && all[at - 2].is_ascii_digit()) && !(all.get(at + 7) == Some(&' ') && all.get(at + 8).is_some_and(char::is_ascii_digit))) {
        return all[at..at + 7].iter().filter(|c| c.is_ascii_digit()).collect();
    }
    let mut run = String::new();
    for c in text.chars().chain([' ']) {
        if c.is_ascii_digit() {
            run.push(c);
        } else {
            if (4..=8).contains(&run.len()) {
                return run;
            }
            run.clear();
        }
    }
    String::new()
}

/// An address with its letters as they are: in one, a name in Arabic or with a space is written in signs like %D8.
fn plain(address: &str) -> String {
    let (bytes, mut out, mut i) = (address.as_bytes(), Vec::new(), 0);
    while i < bytes.len() {
        match (bytes[i] == b'%').then(|| address.get(i + 1..i + 3)).flatten().filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit())).and_then(|h| u8::from_str_radix(h, 16).ok()) {
            Some(b) => (out.push(b), i += 3).1,
            None => (out.push(bytes[i]), i += 1).1,
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| address.into())
}

/// What a notification says, from the words its program wrote it in. None: nothing to show.
fn read(xml: &str, data: &[(String, String)]) -> Option<Note> {
    use resvg::usvg::roxmltree::*;
    let xml = xml.trim_start_matches('\u{feff}').trim_end_matches('\0');
    let tree = Document::parse_with_options(xml, ParsingOptions { allow_dtd: false, ..Default::default() }).ok()?;
    let toast = tree.root_element();
    // Words in braces stand for what the program fills in later, a progress for one.
    let filled = |words: &str| {
        let words = words.trim();
        match words.strip_prefix('{').and_then(|w| w.strip_suffix('}')) {
            Some(name) => data.iter().find(|d| d.0 == name).map(|d| d.1.clone()).unwrap_or_default(),
            None => words.split_whitespace().collect::<Vec<_>>().join(" "),
        }
    };
    let by = |kind: Option<&str>, says: &str| match kind.unwrap_or_default() {
        "protocol" => By::Link,
        "system" if says == "dismiss" => By::Away,
        _ => By::Program,
    };
    let scenario = toast.attribute("scenario").unwrap_or_default().to_lowercase();
    let calls = matches!(scenario.as_str(), "alarm" | "reminder" | "incomingcall");
    let mut rings = calls;
    let binding = toast.descendants().find(|n| n.has_tag_name("binding"))?;
    let lines: Vec<String> = binding.descendants().filter(|n| n.has_tag_name("text") && n.attribute("placement") != Some("attribution")).map(|n| filled(n.text().unwrap_or_default())).filter(|t| !t.is_empty()).collect();
    let picture = binding.descendants().find(|n| n.has_tag_name("image") && n.attribute("placement").is_some_and(|p| p.eq_ignore_ascii_case("appLogoOverride")));
    let mut note = Note { title: lines.first()?.clone(), body: lines[1..].join(" "), ..Default::default() };
    note.code = code(&format!("{} {}", note.title, note.body));
    note.launch = toast.attribute("launch").unwrap_or_default().into();
    note.by = by(toast.attribute("activationType"), &note.launch);
    note.long = toast.attribute("duration") == Some("long");
    if let Some(p) = picture {
        note.round = p.attribute("hint-crop") == Some("circle");
        let from = p.attribute("src").unwrap_or_default();
        note.picture = plain(from.strip_prefix("file:///").unwrap_or(from)).replace('/', "\\");
        if !note.picture.get(1..3).is_some_and(|d| d == ":\\") {
            note.picture.clear();
        }
    }
    if let Some(actions) = toast.children().find(|n| n.has_tag_name("actions")) {
        for one in actions.children().filter(|n| n.is_element()) {
            match one.tag_name().name() {
                "input" if one.attribute("type") == Some("text") && note.reply.is_none() => note.reply = Some(Reply { name: one.attribute("id").unwrap_or_default().into(), hint: one.attribute("placeHolderContent").unwrap_or_default().into() }),
                // A list to choose from, and more than one field: Windows' own shows these.
                "input" => rings = true,
                "action" if one.attribute("placement") != Some("contextMenu") => {
                    let says = one.attribute("arguments").unwrap_or_default().to_string();
                    let kind = one.attribute("activationType");
                    // Remind me again later: only Windows can.
                    rings |= kind == Some("system") && says == "snooze";
                    let mut words = one.attribute("content").unwrap_or_default().trim().to_string();
                    if words.is_empty() && says == "dismiss" {
                        words = crate::words::said("Dismiss").into();
                    }
                    if !words.is_empty() {
                        note.acts.push(Act { words, by: by(kind, &says), says, field: one.attribute("hint-inputId").unwrap_or_default().into() });
                    }
                }
                _ => {}
            }
        }
    }
    (note.rings, note.calls) = (rings, calls);
    Some(note)
}

/// The list Windows keeps, opened only to be read, through Windows' own SQLite.
struct List {
    db: usize,
    prepare: Prepare,
    step: One,
    end: One,
    blob: Blob,
    bytes: Bytes,
    number: Number,
}
type Open = unsafe extern "system" fn(*const u8, *mut usize, i32, usize) -> i32;
type Prepare = unsafe extern "system" fn(usize, *const u8, i32, *mut usize, usize) -> i32;
type One = unsafe extern "system" fn(usize) -> i32;
type Blob = unsafe extern "system" fn(usize, i32) -> *const u8;
type Bytes = unsafe extern "system" fn(usize, i32) -> i32;
type Number = unsafe extern "system" fn(usize, i32) -> i64;
type Wait = unsafe extern "system" fn(usize, i32) -> i32;

impl List {
    fn open(file: &str) -> Option<List> {
        unsafe {
            use windows::Win32::System::LibraryLoader::*;
            let library = LoadLibraryExW(w!("winsqlite3.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
            macro_rules! of {
                ($name:literal, $kind:ty) => {
                    std::mem::transmute::<unsafe extern "system" fn() -> isize, $kind>(GetProcAddress(library, s!($name))?)
                };
            }
            let mut db = 0;
            let name = format!("{file}\0");
            if of!("sqlite3_open_v2", Open)(name.as_ptr(), &mut db, 1, 0) != 0 {
                of!("sqlite3_close", One)(db);
                return None;
            }
            of!("sqlite3_busy_timeout", Wait)(db, 300);
            Some(List { db, prepare: of!("sqlite3_prepare_v2", Prepare), step: of!("sqlite3_step", One), end: of!("sqlite3_finalize", One), blob: of!("sqlite3_column_blob", Blob), bytes: of!("sqlite3_column_bytes", Bytes), number: of!("sqlite3_column_int64", Number) })
        }
    }

    /// Asks and hands each line of the answer to `each`. False: it could not be asked.
    fn ask(&self, words: &str, mut each: impl FnMut(&dyn Fn(i32) -> String, &dyn Fn(i32) -> i64)) -> bool {
        unsafe {
            let (mut s, words) = (0, format!("{words}\0"));
            if (self.prepare)(self.db, words.as_ptr(), -1, &mut s, 0) != 0 {
                return false;
            }
            let end = loop {
                match (self.step)(s) {
                    100 => each(
                        &|i| {
                            let p = (self.blob)(s, i);
                            let n = (self.bytes)(s, i).max(0) as usize;
                            if p.is_null() { String::new() } else { String::from_utf8_lossy(std::slice::from_raw_parts(p, n)).into_owned() }
                        },
                        &|i| (self.number)(s, i),
                    ),
                    e => break e,
                }
            };
            (self.end)(s);
            end == 101
        }
    }

    /// A number that is another one once anybody wrote into the list.
    fn turn(&self) -> i64 {
        let mut turn = 0;
        self.ask("PRAGMA data_version", |_, number| turn = number(0));
        turn
    }

    /// What waits there now, the newest first.
    fn waiting(&self) -> Option<Vec<Note>> {
        let mut data: Vec<(i64, String, String)> = Vec::new();
        self.ask("SELECT NotificationId, Key, Value FROM NotificationData", |text, number| data.push((number(0), text(1), text(2))));
        let now = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) + 11_644_473_600) * 10_000_000;
        let mut all = Vec::new();
        let went = self.ask(
            "SELECT n.Id, h.PrimaryId, n.Payload, n.Tag, n.[Group], n.ExpiryTime, n.ArrivalTime, (SELECT t.SuppressPopup FROM TransientTable t WHERE t.NotificationId = n.Id) FROM Notification n JOIN NotificationHandler h ON h.RecordId = n.HandlerId WHERE n.Type = 'toast' ORDER BY n.ArrivalTime DESC LIMIT 60",
            |text, number| {
                if number(5) != 0 && number(5) < now {
                    return;
                }
                let own: Vec<(String, String)> = data.iter().filter(|d| d.0 == number(0)).map(|d| (d.1.clone(), d.2.clone())).collect();
                if let Some(mut note) = read(&text(2), &own) {
                    note.id = number(0) as u32;
                    note.from = text(1);
                    (note.tag, note.group) = (text(3), text(4));
                    note.when = number(6) / 10_000_000 - 11_644_473_600;
                    note.quiet = number(7) != 0 || text(7).eq_ignore_ascii_case("true");
                    all.push(note);
                }
            },
        );
        went.then_some(all)
    }
}

/// The name of a program as the person knows it, from the name Windows knows it by.
fn name(from: &str) -> String {
    static KNOWN: std::sync::Mutex<Vec<(String, String)>> = std::sync::Mutex::new(Vec::new());
    if let Some(known) = KNOWN.lock().ok().and_then(|k| k.iter().find(|k| k.0 == from).map(|k| k.1.clone())) {
        return known;
    }
    use windows::Win32::UI::Shell::*;
    let said = unsafe { SHCreateItemFromParsingName::<_, _, IShellItem>(&h(&format!("shell:AppsFolder\\{from}")), None).and_then(|i| i.GetDisplayName(SIGDN_NORMALDISPLAY)).map(owned) }.ok().filter(|n| !n.is_empty() && n != from);
    let said = said.or_else(|| class_text(&format!("AppUserModelId\\{from}"), "DisplayName").filter(|n| !n.starts_with('@') && !n.starts_with("ms-resource"))).unwrap_or_else(|| {
        // Windows' own voices ("Windows.SystemToast.LowDisk") speak as Windows.
        if from.starts_with("Windows.") || from.starts_with("Microsoft.Windows.") { "Windows".into() } else { leaf(from).trim_end_matches(".exe").rsplit(['!', '.']).next().unwrap_or(from).into() }
    });
    if let Ok(mut known) = KNOWN.lock() {
        known.push((from.into(), said.clone()));
    }
    said
}

fn class_text(key: &str, name: &str) -> Option<String> {
    use windows::Win32::System::Registry::*;
    let mut out = [0u16; 512];
    let mut size = 1024u32;
    let got = unsafe { RegGetValueW(HKEY_CLASSES_ROOT, &h(key), &h(name), RRF_RT_REG_SZ, None, Some(out.as_mut_ptr() as *mut _), Some(&mut size)) };
    got.is_ok().then(|| text(&out)).filter(|t| !t.is_empty())
}

/// The part of a program that Windows calls when its notification is answered. None: it has no such part, and only
/// Windows' own notification can hand it an answer.
fn listener(from: &str) -> Option<GUID> {
    use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ToastActivatorCLSID;
    use windows::Win32::UI::Shell::*;
    unsafe {
        if let Some(id) = class_text(&format!("AppUserModelId\\{from}"), "CustomActivator") {
            return CLSIDFromString(&h(&id)).ok();
        }
        let item: IShellItem2 = SHCreateItemFromParsingName(&h(&format!("shell:AppsFolder\\{from}")), None).ok()?;
        item.GetCLSID(&PKEY_AppUserModel_ToastActivatorCLSID).ok().filter(|g| *g != GUID::zeroed())
    }
}

impl Note {
    /// Whether everything that can be pressed on it can be handed on from here. If not, Windows shows it itself.
    pub fn answerable(&self) -> bool {
        !self.rings && (self.acts.iter().all(|a| a.by != By::Program) || listener(&self.from).is_some())
    }

    /// Hands an answer on: `says` for `by`, with what was written. An empty press on a program that does not listen
    /// brings the program itself out.
    pub fn answer(&self, by: By, says: String, written: Option<(String, String)>) {
        let from = self.from.clone();
        std::thread::spawn(move || unsafe {
            let _com = Com::start();
            _ = windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(u32::MAX);
            match by {
                By::Away => return,
                By::Link => {
                    // Only what is a link, never a file or a command of this PC.
                    if says.split_once(':').is_some_and(|(kind, _)| kind.len() > 1 && !kind.eq_ignore_ascii_case("file") && kind.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))) {
                        open(&says, "");
                    }
                    return;
                }
                By::Program => {}
            }
            note_for_tests("asking");
            if let Some(id) = listener(&from)
                && let Ok(ear) = CoCreateInstance::<_, INotificationActivationCallback>(&id, None, CLSCTX_LOCAL_SERVER)
            {
                _ = CoAllowSetForegroundWindow(&ear, None);
                let (name, value) = written.map_or((HSTRING::new(), HSTRING::new()), |w| (h(&w.0), h(&w.1)));
                let field = [NOTIFICATION_USER_INPUT_DATA { Key: PCWSTR(name.as_ptr()), Value: PCWSTR(value.as_ptr()) }];
                let done = ear.Activate(&h(&from), &h(&says), if name.is_empty() { &[] } else { &field });
                note_for_tests(&format!("handed on {done:?}"));
                if done.is_ok() {
                    return;
                }
            } else {
                note_for_tests("nobody listens");
            }
            open(&format!("shell:AppsFolder\\{from}"), "");
        });
    }
}

/// How handing an answer on went, never what it said; only where a test runs.
fn note_for_tests(how: &str) {
    if std::env::var("DOCKT_FOLDER").is_ok() {
        _ = std::fs::write(crate::base::join(&crate::settings::folder(), "answered.txt"), how);
    }
}

/// Whether the person told Windows not to show what this program sends as it comes, or not to show anything.
fn silent(from: &str) -> bool {
    const HERE: &str = "Software\\Microsoft\\Windows\\CurrentVersion";
    let one = format!("{HERE}\\Notifications\\Settings\\{from}");
    reg_number(&format!("{HERE}\\PushNotifications"), "ToastEnabled") == Some(0) || reg_number(&one, "Enabled") == Some(0) || reg_number(&one, "ShowBanner") == Some(0)
}

/// Do Not Disturb is on, or something fills the screen that wants no company: a game, a film, a presentation.
pub fn undisturbed() -> bool {
    use windows::Win32::UI::Shell::*;
    let (now, state) = calm();
    matches!(now, Some(1 | 2)) || matches!(state, QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE)
}

/// Windows' own Do Not Disturb is on, by a person's hand or by a rule of Windows. Asked at most once a second.
pub fn calmed() -> bool {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    static LAST: AtomicU64 = AtomicU64::new(0);
    let (last, now) = (LAST.load(Relaxed), ticks().max(1));
    if last > 0 && now.saturating_sub(last >> 1) < 1000 {
        return last & 1 == 1;
    }
    let is = matches!(calm().0, Some(1 | 2));
    LAST.store(now << 1 | is as u64, Relaxed);
    is
}

/// Windows' own word for Do Not Disturb (0 off, 1 only what matters, 2 only alarms), and what it says fills the screen.
fn calm() -> (Option<u32>, windows::Win32::UI::Shell::QUERY_USER_NOTIFICATION_STATE) {
    use windows::Win32::System::LibraryLoader::*;
    unsafe {
        type Ask = unsafe extern "system" fn(*const u64, usize, usize, *mut u32, *mut u32, *mut u32) -> i32;
        let ask = GetModuleHandleW(w!("ntdll.dll")).ok().and_then(|library| GetProcAddress(library, s!("NtQueryWnfStateData")));
        let now = ask.and_then(|ask| {
            let ask: Ask = std::mem::transmute(ask);
            let (name, mut turn, mut now, mut size) = (0x0D83_063E_A3BF_1C75u64, 0u32, 0u32, 4u32);
            (ask(&name, 0, 0, &mut turn, &mut now, &mut size) >= 0 && size == 4).then_some(now)
        });
        (now, windows::Win32::UI::Shell::SHQueryUserNotificationState().unwrap_or_default())
    }
}

/// Where Windows keeps the list. A test can name another file.
fn file() -> String {
    match std::env::var("DOCKT_NOTES_TEST") {
        Ok(file) if std::env::var("DOCKT_FOLDER").is_ok() => file,
        _ => std::env::var("LOCALAPPDATA").unwrap_or_default() + "\\Microsoft\\Windows\\Notifications\\wpndatabase.db",
    }
}

/// Runs for as long as the program does. Answers with `message` and a `Note` for each notification that comes in.
pub fn watch(window: Win, message: u32) {
    std::thread::spawn(move || {
        let _com = Com::start();
        let mut list: Option<List> = None;
        let mut turn = -1;
        let mut newest: Option<u32> = None;
        let mut failed = 0;
        loop {
            std::thread::sleep(std::time::Duration::from_millis(200));
            if !ON.load(Ordering::Relaxed) {
                // What comes while it is off is not told afterwards.
                (turn, newest) = (-1, None);
                continue;
            }
            if list.is_none() {
                list = List::open(&file());
                if list.is_none() {
                    ALLOWED.store(false, Ordering::Relaxed);
                    std::thread::sleep(std::time::Duration::from_secs(10));
                    continue;
                }
            }
            let Some(l) = &list else { continue };
            let now = l.turn();
            if now == turn {
                continue;
            }
            let Some(mut waiting) = l.waiting() else {
                // Locked for longer than a moment, or built differently since an update: Windows shows its own again
                // until this can be read.
                failed += 1;
                if failed > 5 {
                    ALLOWED.store(false, Ordering::Relaxed);
                    (list, turn, newest, failed) = (None, -1, None, 0);
                    std::thread::sleep(std::time::Duration::from_secs(10));
                }
                continue;
            };
            failed = 0;
            ALLOWED.store(true, Ordering::Relaxed);
            turn = now;
            with_gone(|gone| waiting.retain(|n| !gone.contains(&n.id)));
            for note in &mut waiting {
                note.app = name(&note.from);
            }
            // Windows counts them. What was there before this program started is old news.
            let last = waiting.iter().map(|n| n.id).max().unwrap_or(0);
            if let Some(newest) = newest {
                for note in waiting.iter().rev().filter(|n| n.id > newest && !n.quiet) {
                    if !silent(&note.from) {
                        window.send(message, 0, note.clone());
                    }
                }
            }
            newest = Some(newest.unwrap_or(0).max(last));
            if let Ok(mut r) = RECENT.lock() {
                *r = waiting;
            }
        }
    });
}

/// For the tests: writes into `notes.txt` what is read of the list.
pub fn try_out() {
    let _com = Com::start();
    let mut out = String::new();
    match List::open(&file()) {
        None => out += "the list does not open\r\n",
        Some(list) => {
            for mut note in list.waiting().unwrap_or_default() {
                note.app = name(&note.from);
                out += &format!("answerable {} listener {:?} {note:?}\r\n", note.answerable(), listener(&note.from));
            }
        }
    }
    out += &format!("undisturbed {} {:?}\r\n", undisturbed(), calm());
    _ = std::fs::write(join(&crate::settings::folder(), "notes.txt"), out);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_code_is_one() {
        assert_eq!((plain("C:/a%20b/%D8%B3/100%.png"), plain("C:/%zz")), ("C:/a b/س/100%.png".into(), "C:/%zz".to_string()));
        for (text, is) in [("Your code is 482913", "482913"), ("G-482913 is your verification code.", "482913"), ("Your code: 482 913.", "482913"), ("Use 482-913 as your PIN", "482913"), ("رمز التحقق ٤٨٢٩", "4829"), ("Shopping: order 48291 is on its way", ""), ("Call 555 123 4567 for a code", "4567"), ("Barcode 48291", "")] {
            assert_eq!(code(text), is, "{text}");
        }
    }

    #[test]
    fn a_notification_is_read_whole() {
        let xml = r#"<toast launch="open=1" duration="long"><visual><binding template="ToastGeneric"><text>Sara</text><text>Are we still on
 for four?</text><text placement="attribution">via Web</text><image placement="appLogoOverride" hint-crop="circle" src="file:///C:/Users/a%20b/face.png"/></binding></visual><actions><input id="answer" type="text" placeHolderContent="Reply"/><action content="Send" arguments="send" hint-inputId="answer"/><action content="Later" arguments="https://example.com/later" activationType="protocol"/></actions></toast>"#;
        let note = read(xml, &[]).unwrap();
        assert_eq!((note.title.as_str(), note.body.as_str(), note.launch.as_str()), ("Sara", "Are we still on for four?", "open=1"));
        assert_eq!((note.picture.as_str(), note.round, note.long, note.rings), ("C:\\Users\\a b\\face.png", true, true, false));
        assert_eq!(note.reply, Some(Reply { name: "answer".into(), hint: "Reply".into() }));
        assert_eq!(note.acts.iter().map(|a| (a.words.as_str(), a.by, a.field.as_str())).collect::<Vec<_>>(), [("Send", By::Program, "answer"), ("Later", By::Link, "")]);
        let alarm = read(r#"<toast scenario="alarm"><visual><binding template="ToastGeneric"><text>{t}</text></binding></visual></toast>"#, &[("t".into(), "Wake up".into())]).unwrap();
        assert!(alarm.rings && alarm.title == "Wake up");
        assert!(read("<toast><visual/></toast>", &[]).is_none());
        assert_eq!(read(r#"<toast><visual><binding template="ToastText02"><text id="1">Your code is 482913</text><text id="2"/></binding></visual></toast>"#, &[]).unwrap().code, "482913");
    }
}
