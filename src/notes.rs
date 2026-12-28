//! The notifications of other programs, shown for a moment in the pill, with a login code picked out where one comes.
//! Windows hands them only to a program that is allowed to read them (Settings, Privacy, Notifications); where it is
//! not, nothing is shown. Nothing of what is read leaves the PC or is kept.
use crate::base::*;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::UI::Notifications::Management::*;
use windows::UI::Notifications::{KnownNotificationBindings, NotificationKinds, UserNotification};

pub static ON: AtomicBool = AtomicBool::new(true);
static ALLOWED: AtomicBool = AtomicBool::new(true);
static RECENT: std::sync::Mutex<Vec<Note>> = std::sync::Mutex::new(Vec::new());

/// The notifications that wait in Windows right now, the newest first.
pub fn recent() -> Vec<Note> {
    if crate::base::demo() {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
        // Programs that every Windows has, by the names Windows knows them by, so that their own signs show.
        let one = |app: &str, from: &str, title: &str, body: &str, ago: i64, id: u32| Note { app: app.into(), title: title.into(), body: body.into(), code: String::new(), id, from: from.into(), when: now - ago };
        const EDGE: &str = "MSEdge";
        return vec![
            one("Microsoft Edge", EDGE, "Download finished", "logo-files.zip is ready to open", 120, 1),
            one("Microsoft Edge", EDGE, "Sara shared a page", "Brand colours, second round", 2400, 2),
            one("Settings", "windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel", "Update ready", "Restart tonight to finish", 600, 3),
            one("Terminal", "Microsoft.WindowsTerminal_8wekyb3d8bbwe!App", "Build finished", "No errors, 2 warnings", 5400, 4),
        ];
    }
    RECENT.lock().map(|r| r.clone()).unwrap_or_default()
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
    if let Ok(mut r) = RECENT.lock() {
        r.clear();
    }
    std::thread::spawn(|| {
        let _com = Com::start();
        if let Ok(listener) = UserNotificationListener::Current() {
            _ = listener.ClearNotifications();
        }
    });
}

/// Takes one notification out of the list of Windows.
pub fn remove(id: u32) {
    if let Ok(mut r) = RECENT.lock() {
        r.retain(|n| n.id != id);
    }
    std::thread::spawn(move || {
        let _com = Com::start();
        if let Ok(listener) = UserNotificationListener::Current() {
            _ = listener.RemoveNotification(id);
        }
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
}

/// A number of four to eight figures in a text that speaks of a code.
pub fn code(text: &str) -> String {
    let lower = text.to_lowercase();
    if !["code", "otp", "verification", "passcode", "pin", "رمز", "كود", "التحقق"].iter().any(|w| lower.contains(w)) {
        return String::new();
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

fn read(note: &UserNotification) -> Option<Note> {
    let app = note.AppInfo().and_then(|a| a.DisplayInfo()).and_then(|d| d.DisplayName()).map_or(String::new(), |n| n.to_string_lossy());
    let binding = note.Notification().ok()?.Visual().ok()?.GetBinding(&KnownNotificationBindings::ToastGeneric().ok()?).ok()?;
    let mut lines: Vec<String> = Vec::new();
    for line in binding.GetTextElements().ok()? {
        let words = line.Text().map_or(String::new(), |t| t.to_string_lossy());
        if !words.trim().is_empty() {
            lines.push(words.replace(['\r', '\n'], " "));
        }
    }
    let title = lines.first().cloned().unwrap_or_default();
    let body = lines.iter().skip(1).cloned().collect::<Vec<_>>().join(" ");
    let code = code(&format!("{title} {body}"));
    let id = note.Id().unwrap_or(0);
    let from = note.AppInfo().and_then(|a| a.AppUserModelId()).map_or(String::new(), |n| n.to_string_lossy());
    let when = note.CreationTime().map_or(0, |t| t.universal_time / 10_000_000 - 11_644_473_600);
    (!title.is_empty()).then_some(Note { app, title, body, code, id, from, when })
}

/// Runs for as long as the program does. Answers with `message` and a `Note` for each notification that comes in.
pub fn watch(window: Win, message: u32) {
    std::thread::spawn(move || {
        let _com = Com::start();
        let Ok(listener) = UserNotificationListener::Current() else { return };
        let mut asked = false;
        let mut seen: Vec<u32> = Vec::new();
        let mut first = true;
        loop {
            std::thread::sleep(std::time::Duration::from_millis(if first { 200 } else { 1500 }));
            if !ON.load(Ordering::Relaxed) {
                continue;
            }
            let may = listener.GetAccessStatus() == Ok(UserNotificationListenerAccessStatus::Allowed);
            ALLOWED.store(may, Ordering::Relaxed);
            if !may {
                // Asked once. Where Windows says no, it is looked at again now and then, in case it was allowed since.
                if !asked {
                    asked = true;
                    _ = listener.RequestAccessAsync().and_then(|a| a.join());
                } else {
                    std::thread::sleep(std::time::Duration::from_secs(30));
                }
                continue;
            }
            let Ok(list) = listener.GetNotificationsAsync(NotificationKinds::Toast).and_then(|a| a.join()) else { continue };
            let mut now = Vec::new();
            let mut waiting = Vec::new();
            for note in list {
                let Ok(id) = note.Id() else { continue };
                now.push(id);
                if let Some(read) = read(&note) {
                    waiting.push(read);
                }
                // What was there before the program started is old news.
                if !first && !seen.contains(&id)
                    && let Some(note) = read(&note)
                {
                    window.send(message, 0, note);
                }
            }
            waiting.reverse();
            if let Ok(mut r) = RECENT.lock() {
                *r = waiting;
            }
            seen = now;
            first = false;
        }
    });
}

/// For the tests: writes into `notes.txt` how far the asking got.
pub fn try_out() {
    let _com = Com::start();
    let mut out = String::new();
    match UserNotificationListener::Current() {
        Err(e) => out += &format!("listener: {e}\r\n"),
        Ok(listener) => {
            out += &format!("status before: {:?}\r\n", listener.GetAccessStatus().map(|s| s.0));
            match listener.RequestAccessAsync().and_then(|a| a.join()) {
                Ok(status) => out += &format!("asked: {}\r\n", status.0),
                Err(e) => out += &format!("asking: {e}\r\n"),
            }
            match listener.GetNotificationsAsync(NotificationKinds::Toast).and_then(|a| a.join()) {
                Ok(list) => out += &format!("read: {:?}\r\n", list.Size()),
                Err(e) => out += &format!("reading: {e}\r\n"),
            }
        }
    }
    _ = std::fs::write(join(&crate::settings::folder(), "notes.txt"), out);
}
