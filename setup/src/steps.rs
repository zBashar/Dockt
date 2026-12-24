//! What installing and removing do, without any window.
use crate::{about, name};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const NO_WINDOW: u32 = 0x0800_0000;

fn listed() -> String {
    format!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\{}", name())
}

/// The files that come behind the installer. pack.py says how they lie there. None: this is the uninstaller.
pub fn payload() -> Vec<(String, Vec<u8>)> {
    let mut files = Vec::new();
    let Some(all) = std::env::current_exe().ok().and_then(|p| std::fs::read(p).ok()) else { return files };
    let Some(end) = all.len().checked_sub(16).filter(|&e| &all[e + 8..] == b"KITSETUP") else { return files };
    let mut at = u64::from_le_bytes(all[end..end + 8].try_into().unwrap()) as usize;
    while at + 10 <= end {
        let n = u16::from_le_bytes(all[at..at + 2].try_into().unwrap()) as usize;
        let Some(file) = all.get(at + 2..at + 2 + n) else { break };
        let Some(size) = all.get(at + 2 + n..at + 10 + n) else { break };
        let size = u64::from_le_bytes(size.try_into().unwrap()) as usize;
        let Some(data) = all.get(at + 10 + n..at + 10 + n + size).filter(|_| at + 10 + n + size <= end) else { break };
        // Only a plain name: nothing may be written outside the program's own folder.
        let file = String::from_utf8_lossy(file).into_owned();
        if !file.is_empty() && !file.contains(['\\', '/', ':']) && file != ".." {
            files.push((file, data.to_vec()));
        }
        at += 10 + n + size;
    }
    files
}

/// The installer without the files behind it. That is the uninstaller.
fn alone() -> Option<Vec<u8>> {
    let mut all = std::fs::read(std::env::current_exe().ok()?).ok()?;
    if let Some(end) = all.len().checked_sub(16).filter(|&e| &all[e + 8..] == b"KITSETUP") {
        let stub = u64::from_le_bytes(all[end..end + 8].try_into().unwrap()) as usize;
        all.truncate(stub.min(end));
    }
    Some(all)
}

fn local() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default())
}

/// Where the program lives. SETUP_FOLDER moves it, for the tests.
pub fn home() -> PathBuf {
    std::env::var_os("SETUP_FOLDER").map(PathBuf::from).unwrap_or_else(|| local().join("Programs").join(name()))
}

fn shortcut() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Microsoft\\Windows\\Start Menu\\Programs").join(format!("{}.lnk", name()))
}

fn settings() -> Option<PathBuf> {
    let written = about("settings");
    let path = written.replace("%LOCALAPPDATA%", &local().to_string_lossy()).replace("%APPDATA%", &std::env::var("APPDATA").unwrap_or_default());
    // Never a folder that could hold anything but this program's own things.
    let path = PathBuf::from(path);
    let inside = path.parent().is_some_and(|p| p == local() || Some(p.as_os_str()) == std::env::var_os("APPDATA").as_deref());
    (!written.is_empty() && inside && path.file_name().is_some()).then_some(path)
}

// ---------------------------------------------------------------- the registry, only the person's own part

fn h(text: &str) -> HSTRING {
    HSTRING::from(text)
}

pub fn reg_text(key: &str, value: &str) -> Option<String> {
    let mut out = [0u16; 1024];
    let mut size = 2048u32;
    let got = unsafe { RegGetValueW(HKEY_CURRENT_USER, &h(key), &h(value), RRF_RT_REG_SZ, None, Some(out.as_mut_ptr() as *mut _), Some(&mut size)) };
    (got == ERROR_SUCCESS).then(|| String::from_utf16_lossy(&out[..out.iter().position(|&c| c == 0).unwrap_or(0)]))
}

fn reg_write(key: &str, value: &str, text: &str) -> bool {
    let units: Vec<u16> = text.encode_utf16().chain([0]).collect();
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &h(key), &h(value), REG_SZ.0, Some(units.as_ptr() as *const _), units.len() as u32 * 2) == ERROR_SUCCESS }
}

fn reg_number(key: &str, value: &str, number: u32) {
    unsafe { _ = RegSetKeyValueW(HKEY_CURRENT_USER, &h(key), &h(value), REG_DWORD.0, Some(&number as *const _ as *const _), 4) }
}

/// Whether the program is on this PC already, and whether it starts with Windows.
pub fn installed() -> bool {
    home().join(about("exe")).exists()
}

pub fn starts_with_windows() -> Option<bool> {
    if reg_text(RUN, about("run")).is_some() {
        return Some(true);
    }
    installed().then_some(false)
}

// ---------------------------------------------------------------- the running program

/// Every running program whose file is `file`, or lies in `folder` when `file` is empty. Never this one.
fn running(folder: &Path, file: &str) -> Vec<HANDLE> {
    let mut found = Vec::new();
    unsafe {
        let Ok(all) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return found };
        let mut one = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(all, &mut one).is_ok();
        while more {
            if one.th32ProcessID != GetCurrentProcessId() {
                if let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, false, one.th32ProcessID) {
                    let mut path = [0u16; 2048];
                    let mut size = path.len() as u32;
                    let known = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut size).is_ok();
                    let path = PathBuf::from(String::from_utf16_lossy(&path[..size as usize]));
                    let same = |a: &Path, b: &Path| a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy());
                    if known && path.parent().is_some_and(|p| same(p, folder)) && (file.is_empty() || same(&path, &folder.join(file))) {
                        found.push(process);
                    } else {
                        _ = CloseHandle(process);
                    }
                }
            }
            more = Process32NextW(all, &mut one).is_ok();
        }
        _ = CloseHandle(all);
    }
    found
}

/// Asks the program to close, wherever it runs from, and waits until it has. What does not leave is ended.
fn close_program() {
    let mut waiting = running(&home(), "");
    unsafe {
        let class = about("class");
        if !class.is_empty() {
            let mut last = None;
            while let Ok(window) = FindWindowExW(None, last, &h(class), None) {
                let mut id = 0;
                GetWindowThreadProcessId(window, Some(&mut id));
                if let Ok(process) = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, false, id) {
                    waiting.push(process);
                }
                _ = PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0));
                last = Some(window);
            }
        }
        // Together they get eight seconds: a program may have a helper that ends a moment after it.
        let until = std::time::Instant::now() + std::time::Duration::from_secs(8);
        for process in waiting {
            let left = until.saturating_duration_since(std::time::Instant::now()).as_millis() as u32;
            if WaitForSingleObject(process, left) != WAIT_OBJECT_0 {
                _ = TerminateProcess(process, 1);
                WaitForSingleObject(process, 3000);
            }
            _ = CloseHandle(process);
        }
    }
}

pub fn open_program() {
    let (file, folder) = (h(&home().join(about("exe")).to_string_lossy()), h(&home().to_string_lossy()));
    unsafe { ShellExecuteW(None, w!("open"), &file, None, &folder, SW_SHOWNORMAL) };
}

// ---------------------------------------------------------------- installing

fn make_shortcut(target: &Path) -> Result<()> {
    unsafe {
        _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&h(&target.to_string_lossy()))?;
        link.SetWorkingDirectory(&h(&home().to_string_lossy()))?;
        link.SetDescription(&h(name()))?;
        let file: IPersistFile = link.cast()?;
        file.Save(&h(&shortcut().to_string_lossy()), true)
    }
}

/// Puts `data` at `path`. A file that is in use cannot be written over, but it can step aside under another name.
fn put(path: &Path, data: &[u8]) -> std::io::Result<()> {
    if std::fs::write(path, data).is_ok() {
        return Ok(());
    }
    let ticks = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    // The same ending the programs give their own old versions, which they sweep away at their next start.
    std::fs::rename(path, format!("{}.old{ticks}", path.to_string_lossy()))?;
    std::fs::write(path, data)
}

/// `start`: whether it starts with Windows. None keeps what was chosen before, or what app.txt says for a first time.
pub fn install(files: &[(String, Vec<u8>)], start: Option<bool>) -> std::result::Result<(), String> {
    let home = home();
    let said = |what: &str, e: &dyn std::fmt::Display| format!("{what}: {e}");
    let start = start.or_else(starts_with_windows).unwrap_or(about("start") == "yes");
    close_program();
    std::fs::create_dir_all(&home).map_err(|e| said(&home.to_string_lossy(), &e))?;
    for (file, data) in files {
        put(&home.join(file), data).map_err(|e| said(file, &e))?;
    }
    let (program, remover) = (home.join(about("exe")), home.join("Uninstall.exe"));
    put(&remover, &alone().ok_or("the installer cannot read itself")?).map_err(|e| said("Uninstall.exe", &e))?;
    // From here on nothing is worth failing for: the program is there and works.
    _ = make_shortcut(&program);
    let (key, program, remover) = (listed(), program.to_string_lossy().into_owned(), remover.to_string_lossy().into_owned());
    reg_write(&key, "DisplayName", name());
    reg_write(&key, "DisplayVersion", crate::VERSION);
    reg_write(&key, "Publisher", about("publisher"));
    reg_write(&key, "DisplayIcon", &program);
    reg_write(&key, "InstallLocation", &home.to_string_lossy());
    reg_write(&key, "URLInfoAbout", about("about"));
    reg_write(&key, "UninstallString", &format!("\"{remover}\""));
    reg_write(&key, "QuietUninstallString", &format!("\"{remover}\" /quiet"));
    reg_number(&key, "NoModify", 1);
    reg_number(&key, "NoRepair", 1);
    reg_number(&key, "EstimatedSize", (files.iter().map(|f| f.1.len()).sum::<usize>() / 1024) as u32);
    if !about("run").is_empty() {
        if start {
            reg_write(RUN, about("run"), &format!("\"{program}\""));
        } else {
            unsafe { _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, &h(RUN), &h(about("run"))) }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- removing

pub fn remove(all: bool) -> std::result::Result<(), String> {
    let home = home();
    let own = std::env::current_exe().map_err(|e| e.to_string())?;
    // Only ever from inside the folder that is taken away: a stray copy of this file must not remove anything.
    if own.parent() != Some(home.as_path()) {
        return Err(format!("{} is not in {}", own.to_string_lossy(), home.to_string_lossy()));
    }
    close_program();
    let program = home.join(about("exe"));
    if !about("before removal").is_empty() && program.exists() {
        if let Ok(mut run) = std::process::Command::new(&program).args(about("before removal").split(' ')).spawn() {
            // It gets ten seconds, then removal goes on without it.
            for _ in 0..100 {
                if !matches!(run.try_wait(), Ok(None)) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            _ = run.kill();
        }
    }
    unsafe {
        // The value that starts it with Windows, unless it starts another copy, one that is not being removed.
        let ours = reg_text(RUN, about("run")).is_some_and(|v| v.to_lowercase().contains(&home.to_string_lossy().to_lowercase()));
        if ours {
            _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, &h(RUN), &h(about("run")));
        }
        _ = RegDeleteTreeW(HKEY_CURRENT_USER, &h(&listed()));
        _ = RegDeleteKeyW(HKEY_CURRENT_USER, &h(&listed()));
    }
    _ = std::fs::remove_file(shortcut());
    if all {
        if let Some(settings) = settings() {
            _ = std::fs::remove_dir_all(settings);
        }
    }
    let mut left = false;
    for entry in std::fs::read_dir(&home).into_iter().flatten().flatten() {
        let path = entry.path();
        if path != own {
            let gone = if path.is_dir() { std::fs::remove_dir_all(&path) } else { std::fs::remove_file(&path) };
            left |= gone.is_err();
        }
    }
    if left { Err("some files are still in use".into()) } else { Ok(()) }
}

/// The last thing the uninstaller does. A running program cannot delete its own file, so the command line of Windows
/// does it a moment after this one has ended, and then the folder, which goes only when it is empty.
pub fn leave() {
    let (home, Ok(own)) = (home(), std::env::current_exe()) else { return };
    if own.parent() != Some(home.as_path()) {
        return;
    }
    let orders = format!("/d /s /c \"ping -n 3 127.0.0.1 >nul & del /f /q \"{}\" & rmdir \"{}\"\"", own.to_string_lossy(), home.to_string_lossy());
    _ = std::process::Command::new("cmd.exe").raw_arg(orders).current_dir(std::env::temp_dir()).creation_flags(NO_WINDOW).spawn();
}
