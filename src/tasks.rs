//! The programs on the bar: the ones pinned to Windows' own taskbar, and every open window, grouped by program.
use std::sync::atomic::{AtomicIsize, Ordering};
use crate::base::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::FileSystem::WIN32_FIND_DATAW;
use windows::Win32::System::Com::StructuredStorage::{PropVariantClear, PropVariantToStringAlloc};
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::PropertiesSystem::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

/// One place on the bar.
#[derive(Clone, Default, Debug)]
pub struct Task {
    /// What tells one program from another: the name Windows knows it by, or else its path, in small letters.
    pub key: String,
    pub name: String,
    /// What gives the icon, and what starts another window of it.
    pub path: String,
    /// The shortcut on Windows' taskbar, when it is pinned there.
    pub pin: String,
    /// Open windows, the oldest first.
    pub windows: Vec<isize>,
}

/// System.AppUserModel.ID
const APP_ID: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x9F4C2855_9F79_4B39_A8D0_E1D42DE1D5F3), pid: 5 };

fn app_id(window: HWND) -> String {
    unsafe {
        let Ok(store) = SHGetPropertyStoreForWindow::<IPropertyStore>(window) else { return String::new() };
        let Ok(mut value) = store.GetValue(&APP_ID) else { return String::new() };
        let id = PropVariantToStringAlloc(&value).map_or(String::new(), owned);
        _ = PropVariantClear(&mut value);
        id
    }
}

pub fn program_of(window: HWND) -> String {
    unsafe {
        let mut id = 0;
        GetWindowThreadProcessId(window, Some(&mut id));
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id) else { return String::new() };
        let mut out = [0u16; 1024];
        let mut size = out.len() as u32;
        let got = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(out.as_mut_ptr()), &mut size);
        _ = CloseHandle(process);
        if got.is_ok() { proper(text(&out)) } else { String::new() }
    }
}

/// A program that was updated while it ran goes on running from its old file, which was given another name
/// ("Kept.exe.old..."). It is the program at its proper place all the same: so its sign and its pin are found.
pub fn proper(path: String) -> String {
    // The old file may be gone already, and the new one not yet there: the name it has when all is done counts.
    let path = match path.to_ascii_lowercase().find(".exe.") {
        Some(at) => path[..at + 4].to_string(),
        None => path,
    };
    if !path.to_lowercase().ends_with(".exe") || std::path::Path::new(&path).exists() {
        return path;
    }
    // A program from the Store lies in a folder that is called after its version: with every update in another one.
    if let Some(now) = store_folder(&path) {
        return now;
    }
    // A program that moved (our own tools went to Program Files) is looked for at its place there.
    let name = path.rsplit('\\').next().unwrap_or_default().to_string();
    let moved = format!("{}\\{}\\{name}", std::env::var("ProgramFiles").unwrap_or_default(), &name[..name.len() - 4]);
    if std::path::Path::new(&moved).exists() { moved } else { path }
}

/// What of this path names the package of a program from the Store: its name and its maker, and where the rest begins.
fn package_of(path: &str) -> Option<(&str, &str, usize)> {
    let low = path.to_ascii_lowercase();
    let at = low.find("\\windowsapps\\")? + 13;
    let end = at + low[at..].find('\\')?;
    let mut parts = path[at..end].split('_');
    Some((parts.next()?, parts.next_back()?, end))
}

/// The same file of a program from the Store in the folder it has now, if it is still installed.
fn store_folder(path: &str) -> Option<String> {
    use windows::Win32::Storage::Packaging::Appx::*;
    let (name, maker, end) = package_of(path)?;
    let family = h(&format!("{name}_{maker}"));
    let (mut count, mut long) = (0u32, 0u32);
    unsafe {
        _ = GetPackagesByPackageFamily(&family, &mut count, None, &mut long, None);
        if count == 0 {
            return None;
        }
        let (mut names, mut room) = (vec![PWSTR::null(); count as usize], vec![0u16; long as usize]);
        if GetPackagesByPackageFamily(&family, &mut count, Some(names.as_mut_ptr()), &mut long, Some(PWSTR(room.as_mut_ptr()))).0 != 0 {
            return None;
        }
        names.iter().take(count as usize).find_map(|n| {
            let mut out = [0u16; 1024];
            let mut size = out.len() as u32;
            let ok = GetPackagePathByFullName(windows::core::PCWSTR(n.0), &mut size, Some(PWSTR(out.as_mut_ptr()))).0 == 0;
            let file = format!("{}{}", text(&out), &path[end..]);
            (ok && std::path::Path::new(&file).exists()).then_some(file)
        })
    }
}

/// Starts a kept program. If its file is not where the pin says, it is looked for anew before giving up.
pub fn start(path: &str) -> bool {
    if crate::items::start(path) {
        return true;
    }
    // A name in Windows' own list of programs, even where it ends like a file.
    if path.to_lowercase().starts_with("shell:") {
        return open(path, "");
    }
    // A program from the Store is started by the name Windows knows it by. Its file alone starts without the rights
    // that belong to it, and many of them then end again without a word.
    if let Some((name, maker, _)) = package_of(path) {
        let family = format!("{name}_{maker}!").to_lowercase();
        let known = store_name(&proper(path.to_string())).or_else(|| crate::find::programs().into_iter().find(|p| p.id.to_lowercase().starts_with(&family)).map(|p| format!("shell:AppsFolder\\{}", p.id)));
        if let Some(known) = known {
            return open(&known, "");
        }
    }
    if std::path::Path::new(path).exists() || !path.to_lowercase().contains(".exe") {
        return open(path, "");
    }
    let found = proper(path.to_string());
    std::path::Path::new(&found).exists() && open(&found, "")
}

/// Whether files let go on its sign are opened with it: a program is, a document or a command on the dock is not, nor
/// what shows folders.
pub fn opens_files(task: &Task) -> bool {
    let (path, key) = (task.path.to_lowercase(), task.key.to_lowercase());
    let file = leaf(if path.ends_with(".lnk") { &key } else { &path });
    !matches!(file, "explorer.exe" | "kept.exe" | "dockt.exe") && !path.starts_with("cmd:") && (file.ends_with(".exe") || path.starts_with("shell:appsfolder\\"))
}

/// The file a shortcut leads to. Empty: it leads to no file, or cannot be read.
pub fn leads(link: &str) -> String {
    unsafe {
        if let Ok(shell) = CoCreateInstance::<_, IShellLinkW>(&ShellLink, None, CLSCTX_INPROC_SERVER)
            && let Ok(file) = shell.cast::<IPersistFile>()
            && file.Load(&h(link), STGM_READ).is_ok()
        {
            let mut out = [0u16; 1024];
            if shell.GetPath(&mut out, std::ptr::null_mut::<WIN32_FIND_DATAW>(), 0).is_ok() {
                return text(&out);
            }
        }
    }
    String::new()
}

/// A path between quotes, as programs read their words: a backslash right before the last quote counts only when it
/// stands there twice ("D:\").
fn quoted(path: &str) -> String {
    let ends = path.len() - path.trim_end_matches('\\').len();
    format!("\"{path}{}\"", "\\".repeat(ends))
}

#[test]
fn a_drive_stays_whole_between_quotes() {
    assert_eq!(quoted("D:\\"), "\"D:\\\\\"");
    assert_eq!(quoted("D:\\a b"), "\"D:\\a b\"");
}

/// Opens these files with the program, as letting them go on its sign means.
pub fn open_with(task: &Task, files: Vec<String>) {
    let path = task.path.clone();
    std::thread::spawn(move || {
        unsafe { _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        // A shortcut means the file it leads to, as on Windows' own taskbar.
        let files: Vec<String> = files.into_iter().map(|f| Some(leads(&f)).filter(|t| f.to_lowercase().ends_with(".lnk") && !t.is_empty()).unwrap_or(f)).collect();
        let own = crate::items::of(&path);
        let now = if std::path::Path::new(&path).exists() { path.clone() } else { proper(path.clone()) };
        // One from the Store is handed the files by the name Windows knows it by: its file alone would start without
        // the rights that belong to it.
        let store = if path.to_lowercase().starts_with("shell:") { Some(path.clone()) } else if package_of(&now).is_some() { store_name(&now) } else { None };
        if let Some(id) = store.as_deref().and_then(|s| s.split_once('\\')).map(|s| s.1.to_string()) {
            let given = unsafe {
                files.iter().map(|f| SHCreateItemFromParsingName::<_, _, IShellItem>(&h(f), None)).collect::<Result<Vec<_>>>().and_then(|items| {
                    let ids = items.iter().map(|i| SHGetIDListFromObject(i)).collect::<Result<Vec<_>>>()?;
                    let all = SHCreateShellItemArrayFromIDLists(&ids.iter().map(|i| *i as *const _).collect::<Vec<_>>());
                    ids.iter().for_each(|i| CoTaskMemFree(Some(*i as *const _)));
                    let by: IApplicationActivationManager = CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_ALL)?;
                    by.ActivateForFile(&h(&id), &all?, w!("open")).map(|_| ())
                })
            };
            if given.is_ok() {
                return;
            }
            // Not one of the Store after all, or it takes no files: the way of the taskbar is tried, and last it just opens.
            if path.to_lowercase().starts_with("shell:") || package_of(&now).is_some() {
                _ = start(&path);
                return;
            }
        }
        let (words, admin) = own.map_or((String::new(), false), |o| (o.words, o.admin));
        let files: Vec<String> = files.iter().map(|f| quoted(f)).collect();
        let words = format!("{words} {}", files.join(" "));
        _ = crate::items::launch(&now, words.trim(), admin);
    });
}

/// Starts a program from its sign. One that runs already, but without a window, does not always open one when it is
/// started again: then its sign by the clock is pressed, as a hand would.
pub fn launch(task: &Task) {
    let (path, key) = (task.path.clone(), task.key.clone());
    std::thread::spawn(move || {
        unsafe { _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        // A pin can be a shortcut: then its key is the file it leads to.
        let file = leaf(if path.to_lowercase().ends_with(".lnk") { &key } else { &path }).to_lowercase();
        let there = || windows().into_iter().any(|w| leaf(&program_of(HWND(w as _))).to_lowercase() == file);
        // The File Explorer always runs, as the desktop too: its sign by the clock is the one for pulling out drives.
        let runs = if file.ends_with(".exe") && file != "explorer.exe" && !there() { crate::procs::ids_of(&file) } else { Vec::new() };
        let shown = crate::tray::seen_of(&runs).len();
        if !start(&path) || runs.is_empty() {
            return;
        }
        for _ in 0..12 {
            std::thread::sleep(std::time::Duration::from_millis(200));
            if there() || crate::tray::seen_of(&runs).len() > shown {
                return;
            }
        }
        let still: Vec<u32> = crate::procs::ids_of(&file).into_iter().filter(|i| runs.contains(i)).collect();
        if !still.is_empty() {
            crate::tray::press(still, path, false);
        }
    });
}

pub fn class_of(window: HWND) -> String {
    let mut out = [0u16; 128];
    unsafe { GetClassNameW(window, &mut out) };
    text(&out)
}

pub fn title_of(window: HWND) -> String {
    let mut out = [0u16; 512];
    unsafe { GetWindowTextW(window, &mut out) };
    text(&out)
}

/// A window that Windows' own taskbar would show.
pub fn on_taskbar(window: HWND) -> bool {
    unsafe {
        if !IsWindowVisible(window).as_bool() {
            return false;
        }
        let style = GetWindowLongW(window, GWL_EXSTYLE) as u32;
        if style & WS_EX_TOOLWINDOW.0 != 0 {
            return false;
        }
        if GetWindow(window, GW_OWNER).is_ok_and(|o| !o.is_invalid()) && style & WS_EX_APPWINDOW.0 == 0 {
            return false;
        }
        let mut cloaked = 0u32;
        _ = DwmGetWindowAttribute(window, DWMWA_CLOAKED, &mut cloaked as *mut _ as *mut _, 4);
        if cloaked != 0 || GetWindowTextLengthW(window) == 0 {
            return false;
        }
        let class = class_of(window);
        class != "Progman" && class != "WorkerW" && class != "Windows.UI.Core.CoreWindow" && !class.starts_with(crate::NAME)
    }
}

unsafe extern "system" fn each(window: HWND, l: LPARAM) -> BOOL {
    let all = unsafe { &mut *(l.0 as *mut Vec<HWND>) };
    if on_taskbar(window) {
        all.push(window);
    }
    true.into()
}

/// What Windows' taskbar has pinned: the shortcut, its name and where it leads.
/// The names of the programs pinned to the taskbar of Windows, in small letters.
pub fn pinned() -> Vec<String> {
    pins().into_iter().map(|t| t.name.to_lowercase()).collect()
}

fn pins_file() -> String {
    join(&crate::settings::folder(), "pins.txt")
}

/// The programs kept on the dock and the bar, in their order: one line each in `pins.txt`. The first time they are
/// the ones pinned to the taskbar of Windows; from then on the list is our own, changed by pulling a sign to another
/// place or from its menu.
fn pins() -> Vec<Task> {
    stood_in(pins_written(), kept_stands_in())
}

/// While Kept stands in the place of File Explorer, the pin of File Explorer is shown as Kept, once. In the list it
/// stays what it was, so it is there again when Kept is gone or gives the place back.
fn stood_in(mut pins: Vec<Task>, kept: Option<String>) -> Vec<Task> {
    let Some(kept) = kept else { return pins };
    if let Some(at) = pins.iter().position(|t| is_explorer(&t.path)) {
        let key = kept.to_lowercase();
        let was = pins[at].path.clone();
        pins[at] = Task { key: key.clone(), name: "Kept".into(), path: kept, pin: was, windows: Vec::new() };
        let mut n = 0;
        pins.retain(|t| {
            n += 1;
            n - 1 == at || t.key != key
        });
    }
    pins
}

fn is_explorer(path: &str) -> bool {
    leaf(path).eq_ignore_ascii_case("explorer.exe")
}

fn pins_written() -> Vec<Task> {
    match crate::base::words_in(pins_file()) {
        Ok(text) => {
            let mut found: Vec<Task> = text
            .lines()
            .filter_map(|line| {
                let f: Vec<&str> = line.split('\t').collect();
                // A pin made while the program ran from its old file after an update is set right here.
                (f.len() == 3).then(|| {
                    let mut path = proper(f[2].to_string());
                    if let Some(files) = file_explorer(&path) {
                        return Task { key: files.to_lowercase(), name: f[1].into(), pin: files.clone(), path: files, windows: Vec::new() };
                    }
                    // A pin whose file is gone for good is found again by the name of the program, where it is
                    // installed: so one of our own tools stays itself whether it runs or not.
                    if path.to_lowercase().ends_with(".exe") && !std::path::Path::new(&path).exists() {
                        let installed = format!("{}\\{}\\{}.exe", std::env::var("ProgramFiles").unwrap_or_default(), f[1], f[1]);
                        if std::path::Path::new(&installed).exists() {
                            path = installed;
                        }
                    }
                    let key = if path != f[2] && f[0].eq_ignore_ascii_case(f[2]) { path.to_lowercase() } else { f[0].to_string() };
                    // Kept by an older version under the bare name of its file.
                    let bare = leaf(&path).to_lowercase();
                    let name = if bare.strip_suffix(".exe").is_some_and(|b| b == f[1].to_lowercase()) { known_as(&path) } else { f[1].to_string() };
                    Task { key, name, pin: path.clone(), path, windows: Vec::new() }
                })
            })
            .collect();
            let mut seen: Vec<String> = Vec::new();
            found.retain(|t: &Task| !seen.contains(&t.key) && { seen.push(t.key.clone()); true });
            // What was set right stays right: the list is written anew, once.
            let now: String = found.iter().map(|t| format!("{}\t{}\t{}\r\n", t.key, t.name, t.path)).collect();
            if now != text && !found.is_empty() {
                _ = crate::base::keep(pins_file(), now);
            }
            found
        }
        // It is there and cannot be read: nothing is written over it.
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => pins_of_windows(),
        Err(_) => {
            let first = pins_of_windows();
            keep(&first);
            first
        }
    }
}

/// Adds what is pinned to the taskbar of Windows to the kept ones, after them, and none twice.
pub fn bring() {
    let mut all = pins();
    for pin in pins_of_windows() {
        if !all.iter().any(|t| t.key == pin.key || t.pin == pin.pin) {
            all.push(pin);
        }
    }
    keep(&all);
}

fn keep(pins: &[Task]) {
    // A pin of Kept of its own, hidden beside the one it stands in for, stays written too.
    let own: Vec<Task> = if pins.iter().any(|t| is_explorer(&t.pin) && !is_explorer(&t.path)) { pins_written() } else { Vec::new() };
    let mut text = String::new();
    for t in pins {
        if is_explorer(&t.pin) && !is_explorer(&t.path) {
            text += &format!("{}\tFile Explorer\t{}\r\n", t.pin.to_lowercase(), t.pin);
            if let Some(k) = own.iter().find(|o| o.key == t.key) {
                text += &format!("{}\t{}\t{}\r\n", k.key, k.name, k.path);
            }
        } else {
            text += &format!("{}\t{}\t{}\r\n", t.key, t.name, t.path);
        }
    }
    _ = crate::base::keep(pins_file(), text);
}

pub fn kept(key: &str) -> bool {
    pins().iter().any(|t| t.key == key)
}

/// Takes a program off the kept ones. While it has a window it stays, after the kept ones.
pub fn let_go(key: &str) {
    let mut all = pins();
    all.retain(|t| t.key != key);
    keep(&all);
}

/// Puts a program at this place among the kept ones, and keeps it if it was not. Answers with where it is now.
pub fn place(task: &Task, at: usize) -> usize {
    let mut all = pins();
    // The one that stands in for File Explorer stays that, wherever it is put.
    let pin = all.iter().find(|t| t.key == task.key && is_explorer(&t.pin)).map_or(task.path.clone(), |t| t.pin.clone());
    all.retain(|t| t.key != task.key);
    let at = at.min(all.len());
    all.insert(at, Task { pin, windows: Vec::new(), ..task.clone() });
    keep(&all);
    at
}

/// Windows' own pin of File Explorer names no file. It is the same program as the windows it opens, so that it does
/// not stand on the dock twice.
fn file_explorer(pin: &str) -> Option<String> {
    leaf(pin).eq_ignore_ascii_case("File Explorer.lnk").then(|| join(&std::env::var("SystemRoot").unwrap_or("C:\\Windows".into()), "explorer.exe"))
}

/// Puts the kept programs in this order (by their keys); those not named stay behind the rest.
pub fn arrange(order: &[String]) {
    let mut all = pins();
    all.sort_by_key(|t| order.iter().position(|o| *o == t.key).unwrap_or(usize::MAX));
    keep(&all);
}

fn pins_of_windows() -> Vec<Task> {
    let folder = join(&known_folder(&FOLDERID_RoamingAppData), "Microsoft\\Internet Explorer\\Quick Launch\\User Pinned\\TaskBar");
    let mut found = Vec::new();
    let Ok(files) = std::fs::read_dir(&folder) else { return found };
    let mut files: Vec<_> = files.flatten().filter(|f| f.file_name().to_string_lossy().to_lowercase().ends_with(".lnk")).collect();
    files.sort_by_key(|f| f.metadata().and_then(|m| m.created()).ok());
    for f in files {
        let pin = f.path().to_string_lossy().into_owned();
        let name = leaf(&pin).trim_end_matches(".lnk").trim_end_matches(".LNK").to_string();
        if let Some(files) = file_explorer(&pin) {
            found.push(Task { key: files.to_lowercase(), name, pin: files.clone(), path: files, windows: Vec::new() });
            continue;
        }
        let target = leads(&pin);
        let key = if target.is_empty() { pin.to_lowercase() } else { target.to_lowercase() };
        found.push(Task { key, name, path: pin.clone(), pin, windows: Vec::new() });
    }
    found
}

/// Everything for the bar, pinned programs first, then the others in the order their first window opened.
/// `before` keeps that order steady from one look to the next.
pub fn list(before: &[Task]) -> Vec<Task> {
    let mut windows: Vec<HWND> = Vec::new();
    unsafe { _ = EnumWindows(Some(each), LPARAM(&mut windows as *mut _ as isize)) }
    let mut tasks = pins();
    let pinned = tasks.len();
    // Places from before, so that nothing jumps about. EnumWindows goes from front to back, which changes all the time.
    for old in before.iter().filter(|t| t.pin.is_empty()) {
        if tasks[..pinned].iter().any(|p| p.key == old.key) {
            continue;
        }
        tasks.push(Task { windows: Vec::new(), ..old.clone() });
    }
    for window in windows {
        let program = program_of(window);
        let frame = class_of(window) == "ApplicationFrameWindow";
        let id = if frame { app_id(window) } else { String::new() };
        let key = if id.is_empty() { program.to_lowercase() } else { id.to_lowercase() };
        let at = tasks.iter().position(|t| t.key == key).or_else(|| {
            // A pinned Store program is known by its shortcut, an open one by its name with Windows.
            let name = leaf(&program).to_lowercase();
            tasks[..pinned].iter().position(|t| !name.is_empty() && leaf(&t.key) == name)
        });
        let raw = window.0 as isize;
        match at {
            Some(at) => {
                // The program that really runs is the truth: a pin that points at a file that is gone, or at another
                // copy of the same program, takes its sign from the running one.
                if id.is_empty() && !program.is_empty() && !tasks[at].path.eq_ignore_ascii_case(&program) && tasks[at].windows.is_empty() && std::path::Path::new(&program).exists() {
                    tasks[at].path = program.clone();
                }
                tasks[at].windows.push(raw)
            }
            None => {
                let path = if id.is_empty() { program.clone() } else { format!("shell:AppsFolder\\{id}") };
                // The title of such a window is often that of what is open in it, never the program's name for good.
                let name = if id.is_empty() { known_as(&program) } else { Some(known_as(&path)).filter(|n| !n.contains('!') && !n.is_empty()).unwrap_or_else(|| title_of(window)) };
                tasks.push(Task { key, name, path, pin: String::new(), windows: vec![raw] });
            }
        }
    }
    tasks.retain(|t| !t.pin.is_empty() || !t.windows.is_empty());
    for t in &mut tasks {
        // The order of opening: a window's number never changes, its place in front of others does.
        let old = before.iter().find(|b| b.key == t.key);
        t.windows.sort_by_key(|w| old.and_then(|o| o.windows.iter().position(|x| x == w)).unwrap_or(usize::MAX));
    }
    tasks
}

/// For the About page: what is known about the pins and windows of our own tools, so that a wrong sign can be
/// explained from one picture of that page.
pub fn told() -> Vec<String> {
    let ours = |t: &str| ["kept", "snipt", "typt"].iter().any(|o| t.to_lowercase().contains(o));
    let about = |path: &str| {
        let there = std::path::Path::new(path).exists();
        let signs = if path.to_lowercase().ends_with(".exe") { unsafe { ExtractIconExW(&h(path), -1, None, None, 0) } } else { 0 };
        format!("{path} (file {}, icons in it {signs})", if there { "found" } else { "missing" })
    };
    let mut out: Vec<String> = crate::base::words_in(pins_file()).unwrap_or_default().lines().filter(|l| ours(l)).map(|l| format!("pin: {}", about(l.split('\t').nth(2).unwrap_or_default()))).collect();
    for w in open_windows().into_iter().filter(|w| ours(&w.2)) {
        out.push(format!("runs: {}", about(&w.3)));
    }
    out.dedup();
    out
}

/// The windows in the order they were last in front, newest first. Windows' own order from front to back is not that:
/// a window put away goes to the back at once, and one kept on top is always first.
static USED: std::sync::Mutex<Vec<isize>> = std::sync::Mutex::new(Vec::new());

/// A window came to the front.
pub fn used(window: HWND) {
    let root = unsafe { GetAncestor(window, GA_ROOTOWNER) };
    let root = if root.is_invalid() { window } else { root };
    if root.is_invalid() {
        return;
    }
    if let Ok(mut all) = USED.lock() {
        all.retain(|w| *w != root.0 as isize);
        all.insert(0, root.0 as isize);
        all.truncate(200);
    }
}

unsafe extern "system" fn came(_: windows::Win32::UI::Accessibility::HWINEVENTHOOK, _: u32, window: HWND, _: i32, _: i32, _: u32, _: u32) {
    used(window);
    crate::desk::fore(matches!(class_of(window).as_str(), "Progman" | "WorkerW"));
    // Whether a film or a game fills the screen is looked at right now, not at the next beat.
    crate::bar::look_full();
    // The desktop came to the front: Windows was told to show the desktop (Windows+D), which lays it over everything.
    // The bar and the dock belong to the desktop and come back above it: at once, and again when Windows has
    // finished putting the windows away. Only then; nothing raises them all the time.
    if matches!(class_of(window).as_str(), "Progman" | "WorkerW") {
        std::thread::spawn(|| {
            for wait in [60, 250, 700] {
                std::thread::sleep(std::time::Duration::from_millis(wait));
                crate::dock::come_up();
                for class in [crate::bar::CLASS] {
                    unsafe {
                        if let Ok(own) = FindWindowW(class, None)
                            && IsWindowVisible(own).as_bool()
                        {
                            // Taken off the top and put back: asking for the top alone changes nothing for a window
                            // that already counts as being there.
                            _ = SetWindowPos(own, Some(HWND_NOTOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                            _ = SetWindowPos(own, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                        }
                    }
                }
            }
        });
    }
}

/// Starts noting which window comes to the front. On a thread that handles messages.
pub fn watch_front() {
    unsafe {
        used(GetForegroundWindow());
        // 3: a window came to the front. 0x17: a window was brought back from being put away.
        _ = windows::Win32::UI::Accessibility::SetWinEventHook(3, 3, None, Some(came), 0, 0, 0);
    }
}

/// Every open window that a taskbar shows, from the front to the back.
pub fn windows() -> Vec<isize> {
    let mut windows: Vec<HWND> = Vec::new();
    unsafe { _ = EnumWindows(Some(each), LPARAM(&mut windows as *mut _ as isize)) }
    windows.into_iter().map(|w| w.0 as isize).collect()
}

/// Every open window, the one used last first: its number, its title, the name of its program, and what gives its icon.
pub fn open_windows() -> Vec<(isize, String, String, String)> {
    let mut windows: Vec<HWND> = Vec::new();
    unsafe { _ = EnumWindows(Some(each), LPARAM(&mut windows as *mut _ as isize)) }
    // The one in front now is first whatever was noted, then the others as they were last used; a window never
    // seen in front keeps its place behind them.
    let front = unsafe { GetForegroundWindow() };
    let order = USED.lock().map(|u| u.clone()).unwrap_or_default();
    let place = |w: &HWND| if *w == front { 0 } else { order.iter().position(|o| *o == w.0 as isize).map_or(usize::MAX, |p| p + 1) };
    windows.sort_by_key(place);
    windows
        .into_iter()
        .map(|window| {
            let program = program_of(window);
            let id = if class_of(window) == "ApplicationFrameWindow" { app_id(window) } else { String::new() };
            let path = if id.is_empty() { program.clone() } else { format!("shell:AppsFolder\\{id}") };
            let name = known_as(&path);
            (window.0 as isize, title_of(window), name, path)
        })
        .collect()
}

/// Brings a window to the front, as a click on Windows' taskbar does.
pub fn show(window: isize) {
    stays(window);
    // Asked for while the desktop shows: the others come back with it.
    crate::tile::wanted(window);
    let window = HWND(window as *mut _);
    unsafe {
        if IsIconic(window).as_bool() {
            _ = ShowWindow(window, SW_RESTORE);
        }
        if !SetForegroundWindow(window).as_bool() {
            // Windows gives the front only to the program that was last used. A key that means nothing counts as use.
            let key = |up| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(0xE8), dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, ..Default::default() } } };
            SendInput(&[key(false), key(true)], size_of::<INPUT>() as i32);
            _ = SetForegroundWindow(window);
        }
        if GetForegroundWindow() != window {
            // Some of Windows' own windows hold on to the front. Together with them it is given.
            let (front, own) = (GetWindowThreadProcessId(GetForegroundWindow(), None), GetCurrentThreadId());
            _ = AttachThreadInput(own, front, true);
            _ = BringWindowToTop(window);
            _ = SetForegroundWindow(window);
            _ = AttachThreadInput(own, front, false);
        }
    }
}

/// The window in use, as it counts for a press on the dock or the bar: a dialog or a panel of a program counts as its
/// main window, and when one of our own windows (or nothing) has the front, the program that had it before counts.
pub fn in_use() -> isize {
    unsafe {
        let front = GetForegroundWindow();
        let class = class_of(front);
        if front.0.is_null() || class.starts_with("Dockt") || matches!(class.as_str(), "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "XamlExplorerHostIslandWindow") {
            let own = |w: isize| class_of(HWND(w as _)).starts_with("Dockt");
            return USED.lock().ok().and_then(|u| u.iter().copied().find(|&w| IsWindow(Some(HWND(w as _))).as_bool() && !own(w))).unwrap_or(0);
        }
        let root = GetAncestor(front, GA_ROOTOWNER);
        if root.is_invalid() { front.0 as isize } else { root.0 as isize }
    }
}

/// A press on a program that has windows, as on Windows' taskbar: the one in front goes down, else the one used last
/// comes to the front. True: it has several and one of them is in front, so their pictures are to be shown.
/// `icon`: where its sign stands, so that the window goes into it and comes out of it.
pub fn press(task: &Task, icon: Option<[f32; 4]>) -> bool {
    let (now, front) = (in_use(), front());
    let down = |w: isize| unsafe { IsIconic(HWND(w as _)).as_bool() };
    match task.windows.iter().find(|&&w| (w == now || w == front) && !down(w)) {
        Some(&w) if task.windows.len() == 1 => match icon {
            Some(at) => crate::tile::down(w, at),
            None => minimize(w),
        },
        Some(_) => return true,
        None => forward(task, icon),
    }
    false
}

/// The window of it that was used last.
pub fn last_used(task: &Task) -> Option<isize> {
    let order = USED.lock().map(|u| u.clone()).unwrap_or_default();
    task.windows.iter().min_by_key(|w| order.iter().position(|o| o == *w).unwrap_or(usize::MAX)).copied()
}

/// Goes through its windows, one with each press: the one that was not used for the longest time comes to the front.
pub fn through(task: &Task) {
    let order = USED.lock().map(|u| u.clone()).unwrap_or_default();
    if let Some(next) = task.windows.iter().max_by_key(|w| order.iter().position(|o| o == *w).unwrap_or(usize::MAX)) {
        show(*next);
    }
}

/// Brings that window to the front, out of its sign when it was put away.
pub fn forward(task: &Task, icon: Option<[f32; 4]>) {
    if let Some(last) = last_used(task) {
        match icon.filter(|_| unsafe { IsIconic(HWND(last as _)).as_bool() }) {
            Some(at) => crate::tile::up(last, at),
            None => show(last),
        }
    }
}

/// The window that was brought back last: a press just before may still be about to put it away.
static SHOWN: AtomicIsize = AtomicIsize::new(0);

/// It is to be open: what was still about to put it away is called off.
pub fn stays(window: isize) {
    SHOWN.store(window, Ordering::Relaxed);
}

/// Puts a window down. A program that does not follow the first way is asked as its own button would ask it.
pub fn minimize(window: isize) {
    let own = HWND(window as *mut _);
    _ = SHOWN.compare_exchange(window, 0, Ordering::Relaxed, Ordering::Relaxed);
    unsafe { _ = ShowWindowAsync(own, SW_MINIMIZE) }
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(180));
        let own = HWND(window as *mut _);
        unsafe {
            if SHOWN.load(Ordering::Relaxed) != window && !IsIconic(own).as_bool() && IsWindowVisible(own).as_bool() {
                _ = PostMessageW(Some(own), WM_SYSCOMMAND, WPARAM(SC_MINIMIZE as usize), LPARAM(0));
            }
        }
    });
}

pub fn close(window: isize) {
    unsafe { _ = PostMessageW(Some(HWND(window as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0)) }
}

/// How often the keyboard was with no window that can be seen, and was given back.
pub static ASTRAY: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Looks whether the keyboard is with a window nobody sees: one that is gone, put away or hidden, as is left behind now
/// and then when a panel or a sign by the clock closes. What is typed goes nowhere then, and no program seems to be in
/// use. After a good half second the program that was used last gets it back, or the desktop when none is open.
/// `lost`: since when it is so.
pub fn find_front(lost: &mut u64) {
    unsafe {
        let front = GetForegroundWindow();
        let mut cloaked = 0u32;
        if !front.is_invalid() {
            _ = windows::Win32::Graphics::Dwm::DwmGetWindowAttribute(front, windows::Win32::Graphics::Dwm::DWMWA_CLOAKED, &mut cloaked as *mut _ as *mut _, 4);
        }
        if !front.is_invalid() && IsWindowVisible(front).as_bool() && !IsIconic(front).as_bool() && cloaked == 0 {
            *lost = 0;
            return;
        }
        let now = ticks();
        if *lost == 0 {
            *lost = now;
        }
        if now - *lost < 550 || [VK_LBUTTON, VK_RBUTTON, VK_MENU].iter().any(|k| GetAsyncKeyState(k.0 as i32) as u16 & 0x8000 != 0) {
            return;
        }
        // A menu belongs to such a hidden window on purpose, and on the lock screen nothing is ours.
        let mut about = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        if GetGUIThreadInfo(0, &mut about).is_ok() && about.flags.0 & (GUI_INMENUMODE | GUI_POPUPMENUMODE | GUI_SYSTEMMENUMODE).0 != 0 {
            return;
        }
        if locked() {
            return;
        }
        // Many programs draw the menu of their sign by the clock themselves: it closes as soon as another window is used.
        if now - *lost < 30_000 && !front.is_invalid() && crate::tray::hangs(front) {
            return;
        }
        *lost = now;
        let there = |w: &isize| {
            let w = HWND(*w as _);
            IsWindowVisible(w).as_bool() && !IsIconic(w).as_bool() && !class_of(w).starts_with("Dockt")
        };
        // While the desktop shows, it is the desktop's: a window that nobody sees would bring all the others back.
        let to = windows().into_iter().find(there).filter(|_| !crate::tile::away()).unwrap_or(GetShellWindow().0 as isize);
        ASTRAY.fetch_add(1, Ordering::Relaxed);
        show(to);
    }
}

/// The lock screen is up, or Windows asks for a yes with everything else dark: nobody sees the desktop.
pub fn locked() -> bool {
    use windows::Win32::System::StationsAndDesktops::*;
    unsafe { OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_SWITCHDESKTOP).map(|d| _ = CloseDesktop(d)).is_err() }
}

/// The window in front, when it is one of the bar's.
pub fn front() -> isize {
    unsafe { GetForegroundWindow().0 as isize }
}

// ---------------------------------------------------------------- icons

fn pixels(bitmap: HBITMAP, p: &mut Picture) -> bool {
    unsafe {
        let mut info = BITMAP::default();
        if GetObjectW(bitmap.into(), size_of::<BITMAP>() as i32, Some(&mut info as *mut _ as *mut _)) == 0 || info.bmWidth <= 0 || info.bmHeight == 0 {
            return false;
        }
        let (width, height) = (info.bmWidth, info.bmHeight.abs());
        let mut want = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: width, biHeight: -height, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut out = vec![0u8; width as usize * height as usize * 4];
        let dc = GetDC(None);
        let ok = GetDIBits(dc, bitmap, 0, height as u32, Some(out.as_mut_ptr() as *mut _), &mut want, DIB_RGB_COLORS) == height;
        ReleaseDC(None, dc);
        if !ok {
            return false;
        }
        let clear = info.bmBitsPixel != 32 || out.iter().skip(3).step_by(4).all(|&a| a == 0);
        for c in out.as_chunks_mut::<4>().0 {
            if clear {
                c[3] = 255; // no transparency at all means it was left out
            }
            for i in 0..3 {
                c[i] = c[i].min(c[3]);
            }
        }
        (p.width, p.height, p.pixels) = (width, height, out);
        true
    }
}

/// The icon a window shows in its own title bar, for a program whose file holds none.
fn icon_of_window(path: &str) -> Option<Picture> {
    let lower = path.to_lowercase();
    let window = open_windows().into_iter().find(|w| w.3.to_lowercase() == lower)?.0;
    unsafe {
        let window = HWND(window as *mut _);
        let mut answer = 0usize;
        // The large one first, then the small one, then the one of the window's class.
        for which in [1usize, 2, 0] {
            _ = SendMessageTimeoutW(window, WM_GETICON, WPARAM(which), LPARAM(0), SMTO_ABORTIFHUNG, 300, Some(&mut answer));
            if answer != 0 {
                break;
            }
        }
        if answer == 0 {
            answer = GetClassLongPtrW(window, GCLP_HICON);
        }
        if answer == 0 {
            return None;
        }
        let mut info = ICONINFO::default();
        GetIconInfo(HICON(answer as *mut _), &mut info).ok()?;
        let mut p = Picture { key: path.into(), ..Default::default() };
        let ok = !info.hbmColor.is_invalid() && pixels(info.hbmColor, &mut p);
        _ = DeleteObject(info.hbmColor.into());
        _ = DeleteObject(info.hbmMask.into());
        ok.then_some(p)
    }
}

/// The name Windows knows a program from the Store by, read from the list that lies in its folder: with it the
/// shell hands out the big picture of the program instead of the small one inside its file.
fn store_name(path: &str) -> Option<String> {
    let low = path.to_ascii_lowercase();
    let at = low.find("\\windowsapps\\")? + 13;
    let end = at + low[at..].find('\\')?;
    let package = &path[at..end];
    let mut parts = package.split('_');
    let (name, maker) = (parts.next()?, parts.next_back()?);
    let list = std::fs::read_to_string(format!("{}\\AppxManifest.xml", &path[..end])).ok()?;
    // One package may hold several programs: the one that this file belongs to, else the first.
    let file = format!("{}\"", leaf(path).to_lowercase());
    let app = list.split("<Application ").skip(1).find(|a| a.split('>').next().is_some_and(|a| a.to_lowercase().contains(&file))).or_else(|| list.split("<Application ").nth(1))?;
    let id = &app[app.find("Id=\"")? + 4..];
    Some(format!("shell:AppsFolder\\{name}_{maker}!{}", &id[..id.find('"')?]))
}

/// The name people know a program by, as Start shows it: for one from the Store the name it has with Windows, for any
/// other the one it gives itself in its file. Never the bare name of a file where there is a better one.
pub fn known_as(path: &str) -> String {
    static KNOWN: std::sync::Mutex<Vec<(String, String)>> = std::sync::Mutex::new(Vec::new());
    let low = path.to_lowercase();
    if !low.starts_with("shell:appsfolder\\") && !low.contains("\\windowsapps\\") {
        return crate::procs::named(path);
    }
    if let Some(found) = KNOWN.lock().ok().and_then(|k| k.iter().find(|k| k.0 == low).map(|k| k.1.clone())) {
        return found;
    }
    let listed = if low.starts_with("shell:") { Some(path.to_string()) } else { store_name(path) };
    let said = listed.and_then(|l| unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(&h(&l), None).ok()?;
        let name = item.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?;
        let found = name.to_string().ok();
        CoTaskMemFree(Some(name.0 as *const _));
        found.filter(|n| !n.is_empty() && !n.contains('!'))
    });
    let name = said.unwrap_or_else(|| crate::procs::named(path));
    if let Ok(mut known) = KNOWN.lock() {
        known.push((low, name.clone()));
    }
    name
}

/// Makes a picture smaller by taking the mean of every pixel that falls into a new one: no jagged edges, as
/// happen when a big picture is drawn small in one go.
fn shrink(p: &mut Picture, size: i32) {
    if p.pixels.is_empty() || p.width <= size || p.width != p.height || size < 8 {
        return;
    }
    let (from, to) = (p.width as usize, size as usize);
    let mut out = vec![0u8; to * to * 4];
    for y in 0..to {
        let (y0, y1) = (y * from / to, ((y + 1) * from / to).max(y * from / to + 1));
        for x in 0..to {
            let (x0, x1) = (x * from / to, ((x + 1) * from / to).max(x * from / to + 1));
            let mut sum = [0u32; 4];
            for row in y0..y1 {
                for c in p.pixels[(row * from + x0) * 4..(row * from + x1) * 4].chunks_exact(4) {
                    for i in 0..4 {
                        sum[i] += c[i] as u32;
                    }
                }
            }
            let n = ((y1 - y0) * (x1 - x0)) as u32;
            for i in 0..4 {
                out[(y * to + x) * 4 + i] = ((sum[i] + n / 2) / n) as u8;
            }
        }
    }
    (p.width, p.height, p.pixels) = (size, size, out);
}

/// A program that only has a small picture gets it back as a speck in a big empty frame. That speck is set on a
/// quiet tile, at a whole multiple of its own size so that it stays sharp, and fills the place like other signs.
fn tidy(p: &mut Picture) -> bool {
    let side = p.width as usize;
    if p.pixels.is_empty() || p.width != p.height || side < 64 {
        return false;
    }
    // Windows sets a small picture in the middle of a frame of one colour with a thin line around it. That frame
    // does not count as the picture: what has the frame's colour, and the line at its rim, is taken as empty.
    let ground = {
        let at = (side / 8 * side + side / 8) * 4;
        (p.pixels[at + 3] > 24).then(|| [p.pixels[at], p.pixels[at + 1], p.pixels[at + 2], p.pixels[at + 3]])
    };
    // Only a frame counts as one: its colour fills most of the picture. A sheet of paper or a window does not.
    let ground = ground.filter(|g| {
        let same = (0..side * side).filter(|i| (0..4).all(|c| p.pixels[i * 4 + c].abs_diff(g[c]) <= 14)).count();
        same * 10 >= side * side * 7
    });
    let framed = ground.is_some();
    let coloured = ground.is_some_and(|g| g[..3].iter().max().zip(g[..3].iter().min()).is_some_and(|(a, b)| a - b > 24));
    // The frame's thin line lies at the rim, also where the frame is empty inside: the rim never counts.
    let rim = side / 12;
    let pixels = p.pixels.clone();
    let there = move |x: usize, y: usize| {
        let at = (y * side + x) * 4;
        if pixels[at + 3] <= 24 {
            return false;
        }
        x >= rim && y >= rim && x < side - rim && y < side - rim && ground.is_none_or(|g| (0..4).any(|i| pixels[at + i].abs_diff(g[i]) > 14))
    };
    let (mut l, mut t, mut r, mut b) = (side, side, 0usize, 0usize);
    for y in 0..side {
        for x in 0..side {
            if there(x, y) {
                (l, t, r, b) = (l.min(x), t.min(y), r.max(x + 1), b.max(y + 1));
            }
        }
    }
    if r <= l || b <= t {
        return false;
    }
    let (w, h) = (r - l, b - t);
    // Letters on a tile of one colour are the program's own sign, not a small picture in a frame of Windows: such a
    // picture is never larger than 64 points, and its frame has no colour.
    if w.max(h) * 2 > side || framed && (w.max(h) > 64 || coloured) {
        return false;
    }
    let by = (side * 56 / 100 / w.max(h)).max(1);
    let mut out = vec![0u8; side * side * 4];
    // The tile: a soft grey that sits on dark and on light grounds alike, with round corners.
    let round = side as f32 * 0.22;
    for y in 0..side {
        for x in 0..side {
            let dx = (round - x as f32 - 0.5).max(x as f32 + 0.5 - (side as f32 - round)).max(0.);
            let dy = (round - y as f32 - 0.5).max(y as f32 + 0.5 - (side as f32 - round)).max(0.);
            let cover = (round - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0., 1.);
            let a = cover * 0.26;
            out[(y * side + x) * 4..(y * side + x) * 4 + 4].copy_from_slice(&[(150. * a) as u8, (140. * a) as u8, (140. * a) as u8, (255. * a) as u8]);
        }
    }
    let (ox, oy) = ((side - w * by) / 2, (side - h * by) / 2);
    for y in 0..h * by {
        for x in 0..w * by {
            let from = ((t + y / by) * side + l + x / by) * 4;
            let to = ((oy + y) * side + ox + x) * 4;
            // The sign over the tile: both hold their colours already multiplied by how much of them is there.
            if !there(l + x / by, t + y / by) {
                continue;
            }
            let a = p.pixels[from + 3] as u32;
            for i in 0..4 {
                out[to + i] = (p.pixels[from + i] as u32 + out[to + i] as u32 * (255 - a) / 255).min(255) as u8;
            }
        }
    }
    p.pixels = out;
    true
}

fn icon(path: &str, size: i32) -> Picture {
    if let Some(own) = crate::items::picture(path, size) {
        return own;
    }
    let drawn = |path: &str| crate::logos::of(path).and_then(|name| crate::logos::draw(name, path, size));
    if draws(path) && let Some(found) = drawn(path) {
        return found;
    }
    let first = path;
    // The icon Windows itself shows for it: the biggest picture there is, made smaller with care. Never a small one stretched.
    let mut p = Picture { key: path.into(), ..Default::default() };
    let source = store_name(path).unwrap_or_else(|| path.to_string());
    let (path, wanted, size) = (source.as_str(), size, size.max(256));
    // A program file without any icon in it gets the plain sign of Windows from the shell: its window knows better.
    // Only a file can be looked into: a name in the list of Windows ends the same way and never holds one.
    if path.to_lowercase().ends_with(".exe") && !path.to_lowercase().starts_with("shell:")
        && unsafe { ExtractIconExW(&h(path), -1, None, None, 0) } == 0
    {
        if let Some(found) = drawn(first).or_else(|| icon_of_window(path)) {
            return found;
        }
    }
    unsafe {
        if let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(&h(path), None)
            && let Ok(factory) = item.cast::<IShellItemImageFactory>()
            && let Ok(bitmap) = factory.GetImage(SIZE { cx: size, cy: size }, SIIGBF_ICONONLY)
        {
            pixels(bitmap, &mut p);
            _ = DeleteObject(bitmap.into());
        }
    }
    // It stays the program's own in any case: a drawing of a logo grows old, the program's sign doesn't.
    tidy(&mut p);
    shrink(&mut p, wanted);
    p
}

/// Whether this program wears Dockt's drawing: folders and the bin always did, a program only when that was chosen.
pub fn draws(path: &str) -> bool {
    crate::logos::of(path).is_some_and(|name| if name.starts_with("dockt-") { !plain(path) } else { listed("drawn.txt", path) })
}

/// The things that keep their own icon in any case: one path a line in `plain.txt`.
fn plain(path: &str) -> bool {
    listed("plain.txt", path)
}

fn listed(file: &str, path: &str) -> bool {
    let low = path.to_lowercase();
    crate::base::words_in(join(&crate::settings::folder(), file)).is_ok_and(|all| all.lines().any(|l| l.trim().to_lowercase() == low))
}

/// Sets whether something wears Dockt's drawing or its own icon.
pub fn set_draws(path: &str, on: bool) {
    let low = path.to_lowercase();
    for (file, there) in [("plain.txt", !on), ("drawn.txt", on)] {
        let file = join(&crate::settings::folder(), file);
        let was = crate::base::words_in(&file).unwrap_or_default();
        let mut all: Vec<String> = was.lines().map(|l| l.trim().to_lowercase()).filter(|l| !l.is_empty() && *l != low).collect();
        if there {
            all.push(low.clone());
        }
        if there || !was.is_empty() {
            _ = std::fs::write(&file, all.join("\r\n"));
        }
    }
}

/// Makes every part of a sign that would be lost on a dark or a light ground light or dark: see `seen.rs`.
pub fn adapt(p: &mut Picture, dark: bool) {
    let (w, h) = (p.width.max(0) as usize, p.height.max(0) as usize);
    crate::seen::show(&mut p.pixels, w, h, dark);
}

/// The picture as it should be shown on a dark or a light ground: see `adapt`.
pub fn adapted(p: &Picture, dark: bool) -> Picture {
    let mut own = p.clone();
    adapt(&mut own, dark);
    own
}

/// A small copy of a picture file, as File Explorer shows it.
pub fn small(path: &str, size: i32) -> Picture {
    // A PDF shows its first page, like a picture shows itself.
    if path.to_ascii_lowercase().ends_with(".pdf")
        && let Some(page) = crate::media::page(path, size as u32 * 2)
    {
        return page;
    }
    let mut p = Picture { key: path.into(), ..Default::default() };
    unsafe {
        if let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(&h(path), None)
            && let Ok(factory) = item.cast::<IShellItemImageFactory>()
            && let Ok(bitmap) = factory.GetImage(SIZE { cx: size, cy: size }, SIIGBF_RESIZETOFIT)
        {
            pixels(bitmap, &mut p);
            _ = DeleteObject(bitmap.into());
        }
    }
    p
}

/// Fetches icons away from the window. Answers with `message` and a `Picture` for each path.
/// The sign of a site that plays a song in a browser: its own small picture, asked for from the site itself once
/// and kept in the folder. Nothing comes when the site gives none; the browser's sign stays then.
pub fn want_site(window: Win, message: u32, key: String, site: &'static str) {
    std::thread::spawn(move || {
        let _com = Com::start();
        let folder = join(&crate::settings::folder(), "sites");
        let file = join(&folder, &format!("{site}.ico"));
        let bytes = std::fs::read(&file).ok().or_else(|| {
            let bytes = crate::update::fetch(&format!("https://{site}/favicon.ico"), 1 << 20)?;
            _ = std::fs::create_dir_all(&folder);
            _ = std::fs::write(&file, &bytes);
            Some(bytes)
        });
        if let Some(mut picture) = bytes.and_then(|b| crate::media::decode(&b, 64)) {
            picture.key = key;
            window.send(message, 0, picture);
        }
    });
}

pub fn want_icons(window: Win, message: u32, paths: Vec<String>, size: i32) {
    if paths.is_empty() {
        return;
    }
    std::thread::spawn(move || {
        let _com = Com::start();
        for path in paths {
            window.send(message, 0, icon(&path, size));
        }
    });
}

/// The screen a window lies on.
fn whole_screen(own: HWND) -> Option<RECT> {
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow};
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe { GetMonitorInfoW(MonitorFromWindow(own, MONITOR_DEFAULTTONEAREST), &mut info).as_bool() }.then_some(info.rcMonitor)
}

/// Whether this window is one that fills this screen: not the desktop, not one of ours, not a tool's veil.
fn fills(window: HWND, whole: &RECT) -> bool {
    unsafe {
        if window.0.is_null() || !IsWindowVisible(window).as_bool() || IsIconic(window).as_bool() {
            return false;
        }
        let class = class_of(window);
        if class.starts_with("Dockt") || matches!(class.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "XamlExplorerHostIslandWindow" | "Windows.UI.Core.CoreWindow" | "LockScreenBackstopFrame") {
            return false;
        }
        // A tool's veil over the screen (a screenshot being taken) is no film.
        let more = GetWindowLongW(window, GWL_EXSTYLE) as u32;
        if more & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) != 0 {
            return false;
        }
        let mut cloaked = 0u32;
        _ = DwmGetWindowAttribute(window, DWMWA_CLOAKED, &mut cloaked as *mut _ as *mut _, 4);
        if cloaked != 0 {
            return false;
        }
        // Its inside, without title and frame, must cover the screen: a large window with a title bar in
        // sight is an ordinary window, however big.
        let mut r = RECT::default();
        _ = GetClientRect(window, &mut r);
        let (mut from, mut to) = (POINT { x: r.left, y: r.top }, POINT { x: r.right, y: r.bottom });
        _ = windows::Win32::Graphics::Gdi::ClientToScreen(window, &mut from);
        _ = windows::Win32::Graphics::Gdi::ClientToScreen(window, &mut to);
        let fills = from.x <= whole.left && from.y <= whole.top && to.x >= whole.right && to.y >= whole.bottom;
        // For whoever looks into it: what was judged, without any name of a window.
        if std::env::var("DOCKT_FULL_TEST").is_ok() {
            use std::io::Write;
            if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(crate::base::join(&crate::settings::folder(), "full.txt")) {
                _ = writeln!(file, "{class} {} {} {} {} of {} {} {} {} fills {}", from.x, from.y, to.x, to.y, whole.left, whole.top, whole.right, whole.bottom, fills as u8);
            }
        }
        fills
    }
}

/// Windows says that something fills the screen. It also says so for the clear frame a recording tool lays over
/// everything, so there must be a window that really does.
pub fn filled_by_any(own: HWND) -> bool {
    unsafe extern "system" fn each(window: HWND, l: LPARAM) -> windows::core::BOOL {
        let (whole, found) = unsafe { &mut *(l.0 as *mut (RECT, bool)) };
        *found = fills(window, whole);
        (!*found).into()
    }
    let Some(whole) = whole_screen(own) else { return false };
    let mut about = (whole, false);
    unsafe { _ = EnumWindows(Some(each), LPARAM(&mut about as *mut _ as isize)) };
    about.1
}

/// Whether something fills the whole screen this window of ours lies on: a film, a game, a slideshow.
/// Judged by the real rectangle of what is in front or in sight there, since not every player tells Windows.
/// A window made as large as it goes is not that (it leaves the bar's strip), nor is the desktop.
pub fn filled(own: HWND) -> bool {
    let Some(whole) = whole_screen(own) else { return false };
    unsafe {
        let front = GetForegroundWindow();
        if fills(front, &whole) {
            return true;
        }
        // Nothing of ours in the way: what lies in the middle of the screen and near its corner.
        for (x, y) in [((whole.left + whole.right) / 2, (whole.top + whole.bottom) / 2), (whole.left + 40, (whole.top + whole.bottom) / 2)] {
            let under = GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT);
            if fills(under, &whole) {
                return true;
            }
        }
        false
    }
}

/// Whether this window is the desktop itself.
pub fn desktop_over_window(window: HWND) -> bool {
    matches!(class_of(window).as_str(), "Progman" | "WorkerW")
}

/// True when the desktop lies over this place of the screen: Windows was told to show the desktop, which puts it above
/// everything, also above what is meant to stay.
pub fn desktop_over(x: i32, y: i32) -> bool {
    unsafe {
        let under = WindowFromPoint(POINT { x, y });
        let root = GetAncestor(under, GA_ROOT);
        matches!(class_of(root).as_str(), "Progman" | "WorkerW")
    }
}
