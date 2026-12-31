//! What runs on this PC right now, program by program: how much of the processor and of the memory each takes, and
//! which of them have no window (they run in the background). Read from Windows on a thread of its own.
use crate::base::*;
use std::collections::HashMap;
use windows::Win32::Foundation::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::ProcessStatus::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::*;
use windows::core::PWSTR;

/// One program, with all the processes it runs as.
#[derive(Clone, Default, Debug)]
pub struct App {
    pub name: String,
    pub path: String,
    /// Bytes of memory it holds.
    pub memory: u64,
    /// Parts of a hundred of the whole processor. Nothing at the first look.
    pub cpu: f32,
    pub ids: Vec<u32>,
    /// It has a window people can go to.
    pub window: bool,
    /// There is something to open: a sign by Windows' clock, or it stands in Start.
    pub opens: bool,
    /// The names of all files it runs as, in small letters.
    files: Vec<String>,
    /// Time of the processor it has used so far, in Windows' own units, for the next look.
    used: u64,
}

fn whole(t: FILETIME) -> u64 {
    (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64
}

/// A name people know it by: the file's name without its ending, with a capital.
/// The name a program gives itself in its file ("Microsoft Edge", not "msedge"). Read once for each file.
fn described(path: &str) -> Option<String> {
    use windows::Win32::Storage::FileSystem::*;
    static KNOWN: std::sync::Mutex<Option<HashMap<String, Option<String>>>> = std::sync::Mutex::new(None);
    let mut known = KNOWN.lock().ok()?;
    let known = known.get_or_insert_with(HashMap::new);
    if let Some(found) = known.get(path) {
        return found.clone();
    }
    let read = || unsafe {
        let file = crate::base::h(path);
        let size = GetFileVersionInfoSizeW(&file, None);
        if size == 0 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        GetFileVersionInfoW(&file, None, size, data.as_mut_ptr() as *mut _).ok()?;
        let (mut at, mut len) = (std::ptr::null_mut::<core::ffi::c_void>(), 0u32);
        // The languages the file speaks; the name is read in the first.
        if !VerQueryValueW(data.as_ptr() as *const _, windows::core::w!("\\VarFileInfo\\Translation"), &mut at, &mut len).as_bool() || len < 4 {
            return None;
        }
        let pair = std::slice::from_raw_parts(at as *const u16, 2);
        let mut said = |what: &str| {
            let key = crate::base::h(&format!("\\StringFileInfo\\{:04x}{:04x}\\{what}", pair[0], pair[1]));
            if !VerQueryValueW(data.as_ptr() as *const _, &key, &mut at, &mut len).as_bool() || len < 2 {
                return None;
            }
            let name = String::from_utf16_lossy(std::slice::from_raw_parts(at as *const u16, len as usize - 1)).trim_matches(['\0', ' ']).to_string();
            (name.len() > 1).then_some(name)
        };
        let name = said("FileDescription");
        // Some write only the bare name of a part there ("PowerToys.Runner"): the product has the name people know.
        let bare = name.as_ref().is_none_or(|n| !n.contains(' ') && n.contains('.'));
        if bare { said("ProductName").or(name) } else { name }
    };
    let found = read();
    known.insert(path.to_string(), found.clone());
    found
}

pub fn named(path: &str) -> String {
    if let Some(name) = described(path) {
        return name;
    }
    let stem = leaf(path).rsplit_once('.').map_or(leaf(path), |s| s.0);
    let mut letters = stem.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().collect::<String>() + letters.as_str(),
        None => String::new(),
    }
}

/// The file of the first of these programs that runs. The names in small letters, with ".exe".
pub fn running(names: &[&str]) -> Option<(usize, String)> {
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
        let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(snap, &mut entry).is_ok();
        let mut found = None;
        while more {
            let len = entry.szExeFile.iter().position(|c| *c == 0).unwrap_or(0);
            let file = String::from_utf16_lossy(&entry.szExeFile[..len]).to_lowercase();
            if let Some(n) = names.iter().position(|n| *n == file) {
                let mut path = [0u16; 520];
                let mut len = path.len() as u32;
                if let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, entry.th32ProcessID) {
                    if QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut len).is_err() {
                        len = 0;
                    }
                    _ = CloseHandle(process);
                } else {
                    len = 0;
                }
                found = Some((n, String::from_utf16_lossy(&path[..len as usize])));
                break;
            }
            more = Process32NextW(snap, &mut entry).is_ok();
        }
        _ = CloseHandle(snap);
        found
    }
}

/// The numbers of all that run from a file of this name, in small letters.
pub fn ids_of(file: &str) -> Vec<u32> {
    let mut found = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return found };
        let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(snap, &mut entry).is_ok();
        while more {
            let len = entry.szExeFile.iter().position(|c| *c == 0).unwrap_or(0);
            if String::from_utf16_lossy(&entry.szExeFile[..len]).to_lowercase() == file {
                found.push(entry.th32ProcessID);
            }
            more = Process32NextW(snap, &mut entry).is_ok();
        }
        _ = CloseHandle(snap);
    }
    found
}

/// Every program this person runs, the ones that take most memory first. `before`: the look before this one and how
/// many thousandths of a second ago it was, for the share of the processor.
pub fn look(before: &[App], passed: u64) -> Vec<App> {
    let mut apps: HashMap<String, App> = HashMap::new();
    // Every process first: its number, the one that started it, its file, memory, time of the processor.
    let mut all: Vec<(u32, u32, String, u64, u64)> = Vec::new();
    let mut born: HashMap<u32, u64> = HashMap::new();
    let windows: Vec<String> = crate::tasks::open_windows().into_iter().map(|w| w.3.to_lowercase()).collect();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return Vec::new() };
        let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(snap, &mut entry).is_ok();
        while more {
            let (id, parent) = (entry.th32ProcessID, entry.th32ParentProcessID);
            more = Process32NextW(snap, &mut entry).is_ok();
            // What belongs to Windows itself or to someone else cannot be opened, and is left out.
            let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id) else { continue };
            let mut name = [0u16; 520];
            let mut len = name.len() as u32;
            let path = if QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(name.as_mut_ptr()), &mut len).is_ok() { String::from_utf16_lossy(&name[..len as usize]) } else { String::new() };
            let (mut made, mut ended, mut kernel, mut user) = Default::default();
            let used = if GetProcessTimes(process, &mut made, &mut ended, &mut kernel, &mut user).is_ok() { whole(kernel) + whole(user) } else { 0 };
            let mut counters = PROCESS_MEMORY_COUNTERS::default();
            let memory = if K32GetProcessMemoryInfo(process, &mut counters, size_of::<PROCESS_MEMORY_COUNTERS>() as u32).as_bool() { counters.WorkingSetSize as u64 } else { 0 };
            _ = CloseHandle(process);
            if path.is_empty() {
                continue;
            }
            born.insert(id, whole(made));
            all.push((id, parent, path, memory, used));
        }
        _ = CloseHandle(snap);
        // A helper stands under the program that started it: followed upwards for as long as the one above is a
        // program of this person and not a part of Windows (which starts everything).
        let system = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into()).to_lowercase();
        // Dockt starts programs for people: they are not its helpers.
        let own = std::env::current_exe().map(|p| p.to_string_lossy().to_lowercase()).unwrap_or_default();
        let of = |id: u32| all.iter().find(|p| p.0 == id);
        // One with a sign of its own by the clock is a program of its own, whoever started it.
        let signs = crate::tray::with_signs();
        let signed = |path: &str| signs.as_ref().is_some_and(|s| s.contains(&leaf(path).to_lowercase()));
        // Start's list is read once; it says whether a press can open anything, and what is a program of its own.
        static START: std::sync::OnceLock<Vec<(String, String)>> = std::sync::OnceLock::new();
        let start = START.get_or_init(|| crate::find::programs().into_iter().map(|p| (p.lower, p.id.to_lowercase())).collect());
        // A browser that a link in a chat has started is not a part of the chat: ending the chat must not end it. A
        // helper lies in the folder of its program, or has neither a window nor a place in Start.
        let alone = |path: &str, above: &str| {
            let (path, above) = (path.to_lowercase(), above.to_lowercase());
            let home = |p: &str| p.rsplit_once('\\').map_or(String::new(), |h| format!("{}\\", h.0));
            let (own, over) = (home(&path), home(&above));
            !own.starts_with(&over) && !over.starts_with(&own) && (windows.contains(&path) || start.iter().any(|p| p.1.ends_with(&format!("\\{}", leaf(&path)))))
        };
        for (id, parent, path, memory, used) in &all {
            let mut top = path.clone();
            let (mut above, mut below) = (*parent, *id);
            for _ in 0..8 {
                if signed(&top) {
                    break;
                }
                match of(above) {
                    // Windows gives numbers again: who came later cannot have started it.
                    Some(p) if p.0 != *id && born.get(&p.0) <= born.get(&below) && !alone(&top, &p.2) && !p.2.to_lowercase().starts_with(&system) && p.2.to_lowercase() != own => {
                        top = p.2.clone();
                        (above, below) = (p.1, p.0);
                    }
                    _ => break,
                }
            }
            // A part of Windows that someone's program started stays its own line.
            let top = if path.to_lowercase().starts_with(&system) { path.clone() } else { top };
            let app = apps.entry(top.to_lowercase()).or_insert_with(|| App { name: crate::tasks::known_as(&top), window: windows.contains(&top.to_lowercase()), path: top.clone(), ..Default::default() });
            app.window |= windows.contains(&path.to_lowercase());
            app.memory += memory;
            app.used += used;
            app.ids.push(*id);
            let file = leaf(path).to_lowercase();
            if !app.files.contains(&file) {
                app.files.push(file);
            }
        }
        let mut info = SYSTEM_INFO::default();
        GetSystemInfo(&mut info);
        let cores = info.dwNumberOfProcessors.max(1) as f32;
        let mut apps: Vec<App> = apps.into_values().collect();
        for app in &mut apps {
            let (name, file) = (app.name.to_lowercase(), leaf(&app.path).to_lowercase());
            app.opens = app.window || signs.as_ref().is_none_or(|s| app.files.iter().any(|f| s.contains(f))) || start.iter().any(|p| p.0 == name || p.1.ends_with(&file));
            if let Some(was) = before.iter().find(|b| b.path == app.path).filter(|_| passed > 0) {
                // Windows counts in ten-millionths of a second.
                app.cpu = (app.used.saturating_sub(was.used) as f32 / 10_000. / passed as f32 / cores * 100.).clamp(0., 100.);
            }
        }
        apps.sort_by(|a, b| b.memory.cmp(&a.memory).then(a.name.cmp(&b.name)));
        apps
    }
}

/// The ones that run without a window and are not a part of Windows.
pub fn background(apps: &[App]) -> Vec<App> {
    let windows = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into()).to_lowercase();
    let own = std::env::current_exe().map(|p| p.to_string_lossy().to_lowercase()).unwrap_or_default();
    apps.iter().filter(|a| !a.window && !a.path.to_lowercase().starts_with(&windows) && a.path.to_lowercase() != own).cloned().collect()
}

/// Ends a program: every process it runs as. What it had not saved is lost.
pub fn end(app: &App) {
    for &id in &app.ids {
        unsafe {
            if let Ok(process) = OpenProcess(PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION, false, id) {
                // The number may belong to another program by now.
                let mut name = [0u16; 520];
                let mut len = name.len() as u32;
                if QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(name.as_mut_ptr()), &mut len).is_ok() && app.files.contains(&leaf(&String::from_utf16_lossy(&name[..len as usize])).to_lowercase()) {
                    _ = TerminateProcess(process, 1);
                }
                _ = CloseHandle(process);
            }
        }
    }
}

/// Written as people say it: megabytes below a thousand of them, gigabytes above.
pub fn size(bytes: u64) -> String {
    let mb = bytes as f64 / (1u64 << 20) as f64;
    if mb >= 1000. { format!("{:.1} GB", mb / 1024.) } else { format!("{mb:.0} MB") }
}
