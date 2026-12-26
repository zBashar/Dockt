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
    /// Time of the processor it has used so far, in Windows' own units, for the next look.
    used: u64,
}

fn whole(t: FILETIME) -> u64 {
    (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64
}

/// A name people know it by: the file's name without its ending, with a capital.
fn named(path: &str) -> String {
    let stem = leaf(path).rsplit_once('.').map_or(leaf(path), |s| s.0);
    let mut letters = stem.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().collect::<String>() + letters.as_str(),
        None => String::new(),
    }
}

/// Every program this person runs, the ones that take most memory first. `before`: the look before this one and how
/// many thousandths of a second ago it was, for the share of the processor.
pub fn look(before: &[App], passed: u64) -> Vec<App> {
    let mut apps: HashMap<String, App> = HashMap::new();
    let windows: Vec<String> = crate::tasks::open_windows().into_iter().map(|w| w.3.to_lowercase()).collect();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return Vec::new() };
        let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(snap, &mut entry).is_ok();
        while more {
            let id = entry.th32ProcessID;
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
            let app = apps.entry(path.to_lowercase()).or_insert_with(|| App { name: named(&path), window: windows.contains(&path.to_lowercase()), path, ..Default::default() });
            app.memory += memory;
            app.used += used;
            app.ids.push(id);
        }
        _ = CloseHandle(snap);
        let mut info = SYSTEM_INFO::default();
        GetSystemInfo(&mut info);
        let cores = info.dwNumberOfProcessors.max(1) as f32;
        let mut apps: Vec<App> = apps.into_values().collect();
        for app in &mut apps {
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
            if let Ok(process) = OpenProcess(PROCESS_TERMINATE, false, id) {
                _ = TerminateProcess(process, 1);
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
