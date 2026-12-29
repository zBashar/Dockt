//! What Dockt keeps in memory, for whoever looks into it: only written when a test asks for it.
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::System::Memory::*;
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
use windows::Win32::System::Threading::GetCurrentProcess;
use windows::Win32::UI::WindowsAndMessaging::{EnumThreadWindows, GetClassNameW, GetClientRect, IsWindowVisible};
use windows::core::BOOL;

unsafe extern "system" fn each(window: HWND, l: LPARAM) -> BOOL {
    unsafe {
        let out = &mut *(l.0 as *mut String);
        let (mut r, mut name) = (RECT::default(), [0u16; 64]);
        _ = GetClientRect(window, &mut r);
        let n = GetClassNameW(window, &mut name).max(0) as usize;
        if r.right * r.bottom > 40_000 {
            *out += &format!("window {} {}x{} seen {} two pictures of it {:.1} MB\r\n", String::from_utf16_lossy(&name[..n]), r.right, r.bottom, IsWindowVisible(window).as_bool() as u8, r.right as f64 * r.bottom as f64 * 8. / 1048576.);
        }
    }
    true.into()
}

const MB: f64 = 1048576.;

pub fn told() -> String {
    let mut out = String::new();
    unsafe {
        let mut m = PROCESS_MEMORY_COUNTERS_EX { cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32, ..Default::default() };
        _ = GetProcessMemoryInfo(GetCurrentProcess(), &mut m as *mut _ as *mut PROCESS_MEMORY_COUNTERS, m.cb);
        out += &format!("private {:.1} MB, in the working set {:.1} MB\r\n", m.PrivateUsage as f64 / MB, m.WorkingSetSize as f64 / MB);
        // Every piece of memory that is this program's own, the largest first.
        let (mut at, mut all, mut about) = (0usize, Vec::<(usize, usize)>::new(), MEMORY_BASIC_INFORMATION::default());
        while VirtualQuery(Some(at as *const _), &mut about, size_of::<MEMORY_BASIC_INFORMATION>()) > 0 {
            if about.State == MEM_COMMIT && about.Type == MEM_PRIVATE {
                let base = about.AllocationBase as usize;
                match all.last_mut() {
                    Some(l) if l.0 == base => l.1 += about.RegionSize,
                    _ => all.push((base, about.RegionSize)),
                }
            }
            at = about.BaseAddress as usize + about.RegionSize;
            about = Default::default();
        }
        all.sort_by_key(|a| std::cmp::Reverse(a.1));
        let of = |low: usize, high: usize| {
            let some: Vec<usize> = all.iter().map(|a| a.1).filter(|s| *s >= low && *s < high).collect();
            format!("{} of {:.1} MB together", some.len(), some.iter().sum::<usize>() as f64 / MB)
        };
        out += &format!("pieces over 1 MB: {}; 64 KB to 1 MB: {}; smaller: {}\r\n", of(1 << 20, usize::MAX), of(65536, 1 << 20), of(0, 65536));
        out += &format!("largest {}\r\n", all.iter().take(24).map(|a| format!("{:.1}", a.1 as f64 / MB)).collect::<Vec<_>>().join(" "));
        for (what, bytes) in crate::glass::weigh().into_iter().chain(crate::look::weigh()).chain([("names of files", crate::whole::weigh())]) {
            out += &format!("{what} {:.1} MB\r\n", bytes as f64 / MB);
        }
        _ = EnumThreadWindows(windows::Win32::System::Threading::GetCurrentThreadId(), Some(each), LPARAM(&mut out as *mut _ as isize));
    }
    out
}
