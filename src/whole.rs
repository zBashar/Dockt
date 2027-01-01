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

/// The names, one after another in one piece of text, and for each one where it begins, how long it is and which folder
/// it lies in. A path is only put together for what was found: so a name takes about a sixth of what a path would.
#[derive(Default)]
pub struct Names {
    text: String,
    items: Vec<(u32, u32, u16)>,
    roots: Vec<String>,
}

/// The folder of an item is one of the roots.
const ROOT: u32 = 1 << 31;

/// Whether `name` holds `word`, which is in small letters already. Almost every name is plain, so nothing is copied.
fn holds(name: &str, word: &str) -> bool {
    if !word.is_ascii() && !name.is_ascii() {
        return crate::words::letters(&name.to_lowercase()).contains(word);
    }
    let (n, w) = (name.as_bytes(), word.as_bytes());
    let Some(&first) = w.first() else { return true };
    n.len() >= w.len() && (0..=n.len() - w.len()).any(|i| n[i].to_ascii_lowercase() == first && n[i..i + w.len()].eq_ignore_ascii_case(w))
}

impl Names {
    fn name(&self, at: usize) -> &str {
        let (from, _, len) = self.items[at];
        &self.text[from as usize..from as usize + len as usize]
    }

    fn path(&self, at: usize) -> String {
        let (mut parts, mut now) = (vec![self.name(at)], self.items[at].1);
        while now & ROOT == 0 {
            parts.push(self.name(now as usize));
            now = self.items[now as usize].1;
        }
        parts.push(self.roots.get((now & !ROOT) as usize).map_or("", String::as_str));
        parts.reverse();
        parts.join("\\")
    }

    fn add(&mut self, name: &str, folder: u32) -> u32 {
        self.items.push((self.text.len() as u32, folder, name.len().min(u16::MAX as usize) as u16));
        self.text += name;
        self.items.len() as u32 - 1
    }

    /// The name in small letters and the whole path of up to `most` that hold all these words.
    pub fn find(&self, words: &[&str], most: usize) -> Vec<(String, String)> {
        (0..self.items.len()).filter(|&i| words.iter().all(|w| holds(self.name(i), w))).take(most).map(|i| (crate::words::letters(&self.name(i).to_lowercase()).into_owned(), self.path(i))).collect()
    }
}

static ALL: Mutex<Option<Arc<Names>>> = Mutex::new(None);

/// What was gathered last.
pub fn all() -> Arc<Names> {
    ALL.lock().ok().and_then(|a| a.clone()).unwrap_or_default()
}

/// How much memory the names take.
pub fn weigh() -> usize {
    let all = all();
    all.text.capacity() + all.items.capacity() * size_of::<(u32, u32, u16)>()
}

fn gather() -> Names {
    let mut found = Names::default();
    // Nearest first: the person's own folder, then each fixed disk, level by level.
    let mut walk: VecDeque<(String, u32)> = VecDeque::new();
    if let Ok(home) = std::env::var("USERPROFILE") {
        found.roots.push(home);
    }
    for letter in b'A'..=b'Z' {
        let root: Vec<u16> = format!("{}:\\", letter as char).encode_utf16().chain([0]).collect();
        if unsafe { GetDriveTypeW(PCWSTR(root.as_ptr())) } == 3 {
            found.roots.push(format!("{}:", letter as char));
        }
    }
    walk.extend(found.roots.iter().enumerate().map(|(i, r)| (r.clone(), ROOT | i as u32)));
    let home = walk.front().map(|w| w.0.to_lowercase()).unwrap_or_default();
    let mut first = true;
    while let Some((folder, own)) = walk.pop_front() {
        let Ok(list) = std::fs::read_dir(format!("{folder}\\")) else { continue };
        for f in list.flatten() {
            let name = f.file_name().to_string_lossy().into_owned();
            let Ok(about) = f.metadata() else { continue };
            // Hidden things, things of the system, and names that begin with a dot or a dollar are left out.
            if about.file_attributes() & 0x6 != 0 || name.starts_with('.') || name.starts_with('$') {
                continue;
            }
            let path = about.is_dir().then(|| format!("{folder}\\{name}"));
            if let Some(path) = &path {
                // The person's own folder was walked first: not a second time from its disk.
                if NOT.contains(&name.to_lowercase().as_str()) || about.file_attributes() & 0x400 != 0 || (!first && path.to_lowercase() == home) {
                    continue;
                }
            }
            let at = found.add(&name, own);
            if let Some(path) = path {
                walk.push_back((path, at));
            }
            if found.items.len() >= MOST {
                walk.clear();
                break;
            }
        }
        first = false;
        // A breath now and then, so that the disk stays free for what the person does.
        if found.items.len() % 64 == 0 {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }
    found.text.shrink_to_fit();
    found.items.shrink_to_fit();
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_found_and_its_path_put_together() {
        let mut n = Names::default();
        n.roots = vec!["C:\\Users\\me".into(), "D:".into()];
        let folder = n.add("Projects", ROOT);
        let deeper = n.add("DUNE", folder);
        n.add("Logo Final.png", deeper);
        n.add("قائمة DUNE.txt", ROOT | 1);
        assert_eq!(n.find(&["logo", "png"], 9), vec![("logo final.png".to_string(), "C:\\Users\\me\\Projects\\DUNE\\Logo Final.png".to_string())]);
        assert_eq!(n.find(&["dune"], 9).len(), 2);
        assert_eq!(n.find(&[&crate::words::letters("قائمة")], 9)[0].1, "D:\\قائمة DUNE.txt");
        assert_eq!(n.find(&["dune"], 1).len(), 1);
        assert!(n.find(&["finals"], 9).is_empty());
    }
}
