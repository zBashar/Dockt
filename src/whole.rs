//! The names of the files and folders on the whole PC, for the search. Gathered quietly in the background a
//! little after the start and again now and then; only names and where they are, kept in memory, nothing leaves.

use std::collections::VecDeque;
use std::os::windows::fs::MetadataExt;
use std::sync::{Arc, Mutex};
use windows::Win32::Storage::FileSystem::GetDriveTypeW;
use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN};
use windows::core::PCWSTR;

/// No more names than this: it keeps the memory small on a PC with millions of files.
const MOST: usize = 250_000;
/// Folders that hold the insides of Windows and of programs, not things a person looks for.
const NOT: [&str; 12] = ["windows", "program files", "program files (x86)", "programdata", "appdata", "node_modules", "system volume information", "recovery", "msocache", "perflogs", "windows.old", "__pycache__"];

static ALL: Mutex<Option<Arc<Vec<(String, String)>>>> = Mutex::new(None);

/// What was gathered last: the name in small letters, and the whole path.
pub fn all() -> Arc<Vec<(String, String)>> {
    ALL.lock().ok().and_then(|a| a.clone()).unwrap_or_default()
}

/// How much memory the names take, with what the memory's keeper adds to each piece.
pub fn weigh() -> usize {
    all().iter().map(|f| 48 + (f.0.capacity().max(1) + 31) / 16 * 16 + (f.1.capacity().max(1) + 31) / 16 * 16).sum()
}

fn gather() -> Vec<(String, String)> {
    let mut found = Vec::new();
    // Nearest first: the person's own folder, then each fixed disk, level by level.
    let mut walk: VecDeque<String> = VecDeque::new();
    if let Ok(home) = std::env::var("USERPROFILE") {
        walk.push_back(home);
    }
    for letter in b'A'..=b'Z' {
        let root: Vec<u16> = format!("{}:\\", letter as char).encode_utf16().chain([0]).collect();
        if unsafe { GetDriveTypeW(PCWSTR(root.as_ptr())) } == 3 {
            walk.push_back(format!("{}:", letter as char));
        }
    }
    let home = walk.front().cloned().unwrap_or_default().to_lowercase();
    let mut first = true;
    while let Some(folder) = walk.pop_front() {
        let Ok(list) = std::fs::read_dir(format!("{folder}\\")) else { continue };
        for f in list.flatten() {
            let name = f.file_name().to_string_lossy().into_owned();
            let Ok(about) = f.metadata() else { continue };
            // Hidden things, things of the system, and names that begin with a dot or a dollar are left out.
            if about.file_attributes() & 0x6 != 0 || name.starts_with('.') || name.starts_with('$') {
                continue;
            }
            let lower = name.to_lowercase();
            let path = format!("{folder}\\{name}");
            if about.is_dir() {
                // The person's own folder was walked first: not a second time from its disk.
                if NOT.contains(&lower.as_str()) || about.file_attributes() & 0x400 != 0 || (!first && path.to_lowercase() == home) {
                    continue;
                }
                walk.push_back(path.clone());
            }
            found.push((lower, path));
            if found.len() >= MOST {
                return found;
            }
        }
        first = false;
        // A breath now and then, so that the disk stays free for what the person does.
        if found.len() % 64 == 0 {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }
    found
}

/// Starts the gathering: a minute after the start, then every half hour.
pub fn start() {
    std::thread::spawn(|| {
        unsafe { _ = SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN) };
        std::thread::sleep(std::time::Duration::from_secs(if std::env::var("DOCKT_FOLDER").is_ok() { 5 } else { 60 }));
        loop {
            let found = Arc::new(gather());
            if let Ok(mut all) = ALL.lock() {
                *all = Some(found);
            }
            std::thread::sleep(std::time::Duration::from_secs(1800));
        }
    });
}
