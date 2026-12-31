//! Updates, from the project's own releases on GitHub. This is the only file that goes online.
//!
//! Next to the program, every release holds a small text with its version and its SHA-256. When that version is newer, the
//! program is downloaded, checked against the SHA-256 and put in the place of the old one. Windows does not let a running
//! program be overwritten, but it can be renamed, so the old one steps aside. The new one runs from the next start.
use crate::base::*;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::Win32::Networking::WinHttp::*;
use windows::Win32::Security::Cryptography::*;
use windows::core::*;

const RELEASES: &str = "https://github.com/zBashar/Dockt/releases";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum What {
    Latest,
    Ready,
    Unreachable,
    Refused,
    Blocked,
}

/// How far the search for a new version is: what the settings show, wherever it was asked for.
#[derive(Clone, PartialEq, Debug)]
pub enum Stand {
    /// Nobody has asked yet.
    Quiet,
    Looking,
    Found(What, String),
}

static STAND: Mutex<Stand> = Mutex::new(Stand::Quiet);

pub fn stand() -> Stand {
    STAND.lock().unwrap().clone()
}

/// Notes what came of it, and lets the settings show it.
pub fn stands(stand: Stand) {
    *STAND.lock().unwrap() = stand;
    crate::edit::told();
}

pub struct Answer {
    pub what: What,
    pub version: String,
    /// Someone pressed "Look for updates" and waits for an answer.
    pub asked: bool,
}

/// 1.4.0-test.2 comes after 1.4.0-test.1 and before 1.4.0.
pub fn newer(candidate: &str, current: &str) -> bool {
    let parts = |v: &str| {
        let (main, test) = v.split_once("-test.").map_or((v, u32::MAX), |(m, t)| (m, t.parse().unwrap_or(0)));
        let mut n: Vec<u32> = main.split('.').map(|p| p.parse().unwrap_or(0)).collect();
        n.resize(3, 0);
        if v.is_empty() { (vec![0; 3], 0) } else { (n, test) }
    };
    parts(candidate) > parts(current)
}

struct Net(*mut std::ffi::c_void);
impl Net {
    fn of(raw: *mut std::ffi::c_void) -> Option<Net> {
        (!raw.is_null()).then_some(Net(raw))
    }
}
impl Drop for Net {
    fn drop(&mut self) {
        unsafe { _ = WinHttpCloseHandle(self.0) }
    }
}

pub fn fetch(url: &str, limit: usize) -> Option<Vec<u8>> {
    unsafe {
        let (secure, rest) = url.strip_prefix("https://").map(|r| (true, r)).or_else(|| url.strip_prefix("http://").map(|r| (false, r)))?;
        let (host, path) = rest.split_at(rest.find('/')?);
        let (host, port) = host.split_once(':').map_or((host, if secure { 443 } else { 80 }), |(h, p)| (h, p.parse().unwrap_or(80)));
        let session = Net::of(WinHttpOpen(&h(&format!("Dockt/{}", crate::VERSION)), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0))?;
        _ = WinHttpSetTimeouts(session.0, 10000, 10000, 15000, 30000);
        let connection = Net::of(WinHttpConnect(session.0, &h(host), port, 0))?;
        let flags = WINHTTP_FLAG_REFRESH | if secure { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) };
        let request = Net::of(WinHttpOpenRequest(connection.0, w!("GET"), &h(path), None, None, std::ptr::null(), flags))?;
        WinHttpSendRequest(request.0, None, None, 0, 0, 0).ok()?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut()).ok()?;
        let (mut status, mut size) = (0u32, 4u32);
        WinHttpQueryHeaders(request.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut status as *mut _ as *mut _), &mut size, std::ptr::null_mut()).ok()?;
        if status != 200 {
            return None;
        }
        let mut body = Vec::new();
        let mut chunk = vec![0u8; 64 * 1024];
        loop {
            let mut got = 0;
            WinHttpReadData(request.0, chunk.as_mut_ptr() as *mut _, chunk.len() as u32, &mut got).ok()?;
            if got == 0 {
                return Some(body);
            }
            if body.len() + got as usize > limit {
                return None;
            }
            body.extend_from_slice(&chunk[..got as usize]);
        }
    }
}

pub fn sha256(data: &[u8]) -> String {
    let mut hash = [0u8; 32];
    if unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, data, &mut hash) }.is_err() {
        return String::new();
    }
    hash.iter().map(|b| format!("{b:02x}")).collect()
}

/// Enough for {"version":"1.0.0","sha256":"..."}
fn value(json: &str, name: &str) -> String {
    let start = format!("\"{name}\":\"");
    json.find(&start).and_then(|at| json[at + start.len()..].split('"').next()).unwrap_or("").into()
}

/// Puts a newer program from one of these places where `exe` is, and says which version that is.
pub fn update_from(places: &[String], exe: &str, current: &str) -> (What, String) {
    let (mut version, mut found, mut answered) = (current.to_string(), None, false);
    for place in places {
        let Some(about) = fetch(&format!("{place}/dockt.json"), 4096) else { continue };
        answered = true;
        let about = String::from_utf8_lossy(&about);
        let v = value(&about, "version");
        if newer(&v, &version) {
            version = v;
            found = Some((place, value(&about, "sha256")));
        }
    }
    let Some((place, hash)) = found else { return (if answered { What::Latest } else { What::Unreachable }, version) };
    let Some(program) = fetch(&format!("{place}/Dockt.exe"), 64 << 20) else { return (What::Unreachable, version) };
    if hash.len() != 64 || sha256(&program) != hash {
        return (What::Refused, version);
    }
    let (fresh, old) = (format!("{exe}.new"), format!("{exe}.old"));
    let whole = std::fs::File::create(&fresh).and_then(|mut f| std::io::Write::write_all(&mut f, &program).and_then(|_| f.sync_all()));
    if whole.is_ok() {
        // Another copy may still be running from the older "old" file. Then that one steps aside too.
        if exists(&old) && std::fs::remove_file(&old).is_err() {
            _ = std::fs::rename(&old, format!("{old}{}", ticks()));
        }
        if std::fs::rename(exe, &old).is_ok() {
            if std::fs::rename(&fresh, exe).is_ok() {
                return (What::Ready, version);
            }
            _ = std::fs::rename(&old, exe); // it did not work: the old one goes straight back
        }
    }
    _ = std::fs::remove_file(&fresh);
    (What::Blocked, version)
}

/// Put in place by the setup program: the folder of the program cannot be written by the program itself. Then the
/// setup's own task of Windows ("Dockt update") brings new versions, and the bar only starts anew when one has come.
pub fn installed() -> bool {
    static INSTALLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *INSTALLED.get_or_init(|| {
        // Only the tests set this: their machines may write everywhere.
        if std::env::var("DOCKT_INSTALLED").is_ok() {
            return true;
        }
        let probe = join(parent(own_path()), &format!("write{}.tmp", std::process::id()));
        let writable = std::fs::File::create(&probe).is_ok();
        _ = std::fs::remove_file(&probe);
        !writable
    })
}

/// The size and the time of the program's own file. They change when the task has put a newer one there.
fn own_file() -> Option<(u64, std::time::SystemTime)> {
    let about = std::fs::metadata(own_path()).ok()?;
    Some((about.len(), about.modified().ok()?))
}

/// Whether the file at the program's own path is another one than the one that was started.
pub fn replaced() -> bool {
    static AT_START: std::sync::OnceLock<Option<(u64, std::time::SystemTime)>> = std::sync::OnceLock::new();
    let first = *AT_START.get_or_init(own_file);
    first.is_some() && own_file().is_some_and(|now| Some(now) != first)
}

/// For an installed copy: tells the task whether test versions are wanted, lets it look now when asked, and says
/// whether a newer program has been put in place.
fn look_installed(tests: bool, asked: bool) -> What {
    use std::os::windows::process::CommandExt;
    let folder = join(&std::env::var("ProgramData").unwrap_or_else(|_| "C:\\ProgramData".into()), crate::NAME);
    let wanted = join(&folder, "test-versions");
    if tests {
        _ = std::fs::create_dir_all(&folder);
        _ = std::fs::write(&wanted, "");
    } else {
        _ = std::fs::remove_file(&wanted);
    }
    if replaced() {
        return What::Ready;
    }
    if !asked {
        return What::Latest;
    }
    // The task says nothing about the network, so without one the answer would be a false "up to date".
    if fetch(&format!("{RELEASES}/latest/download/dockt.json"), 4096).is_none() && fetch(&format!("{RELEASES}/download/test/dockt.json"), 4096).is_none() {
        return What::Unreachable;
    }
    // An empty file tells the updater to ask now, also for a copy that does not follow test versions.
    _ = std::fs::create_dir_all(&folder);
    _ = std::fs::write(join(&folder, "look-now"), "");
    let ran = std::process::Command::new("schtasks").args(["/run", "/tn", "Dockt update"]).creation_flags(0x0800_0000).status();
    if !ran.is_ok_and(|s| s.success()) {
        return What::Unreachable;
    }
    for _ in 0..45 {
        std::thread::sleep(std::time::Duration::from_secs(2));
        if replaced() {
            return What::Ready;
        }
    }
    What::Latest
}

pub fn sweep_old_versions() {
    // In the setup's folder the old files are the setup's to clear away.
    if installed() {
        _ = replaced(); // notes the file as it is at the start
        return;
    }
    let exe = own_path();
    let start = format!("{}.old", leaf(exe));
    for f in std::fs::read_dir(parent(exe)).into_iter().flatten().flatten() {
        if f.file_name().to_string_lossy().starts_with(&start) {
            _ = std::fs::remove_file(f.path());
        }
    }
}

/// Answers with `message` and an `Answer`.
pub fn look(window: Win, message: u32, tests: bool, asked: bool) {
    static BUSY: AtomicBool = AtomicBool::new(false);
    static PLACED: Mutex<Option<String>> = Mutex::new(None);
    if BUSY.swap(true, Ordering::Relaxed) {
        return;
    }
    std::thread::spawn(move || {
        if installed() {
            let what = look_installed(tests, asked);
            BUSY.store(false, Ordering::Relaxed);
            window.send(message, 0, Answer { what, version: String::new(), asked });
            return;
        }
        let mut placed = PLACED.lock().unwrap();
        let current = placed.clone().unwrap_or(crate::VERSION.into());
        let mut places = vec![format!("{RELEASES}/latest/download")];
        // A copy that is a test version itself goes on getting them, switch or not.
        if tests || crate::VERSION.contains("-test.") {
            places.push(format!("{RELEASES}/download/test"));
        }
        let (mut what, version) = update_from(&places, own_path(), &current);
        if what == What::Ready {
            *placed = Some(version.clone());
        } else if what == What::Latest && placed.is_some() {
            what = What::Ready; // waiting for a restart
        }
        BUSY.store(false, Ordering::Relaxed);
        window.send(message, 0, Answer { what, version, asked });
    });
}
