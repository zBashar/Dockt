//! For the tests: when the thread that draws does not answer for a second, where it stood then, written to `stuck.txt`:
//! names of the libraries and of their functions, innermost first. Nothing of this runs on a person's PC.
use std::sync::atomic::{AtomicU64, Ordering};
use windows::Win32::UI::WindowsAndMessaging::{MSG, WM_NULL};

/// Marks the messages that only ask whether anybody is there.
const ASKED: usize = 0x5713;
static SEEN: AtomicU64 = AtomicU64::new(0);

/// Called for every message that is handed out.
pub fn heard(m: &MSG) {
    if m.message == WM_NULL && m.wParam.0 == ASKED {
        SEEN.store(m.lParam.0 as u64, Ordering::Relaxed);
    }
}

#[cfg(not(target_arch = "x86_64"))]
pub fn watch(_: windows::Win32::Foundation::HWND) {}

/// From the thread that is to be watched, with a window of its own.
#[cfg(target_arch = "x86_64")]
pub fn watch(window: windows::Win32::Foundation::HWND) {
    use windows::Win32::Foundation::*;
    use windows::Win32::System::Threading::*;
    use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
    if std::env::var_os("DOCKT_FOLDER").is_none() {
        return;
    }
    let (window, thread) = (window.0 as isize, unsafe { GetCurrentThreadId() });
    std::thread::spawn(move || unsafe {
        let Ok(thread) = OpenThread(THREAD_GET_CONTEXT | THREAD_SUSPEND_RESUME | THREAD_QUERY_INFORMATION, false, thread) else { return };
        let mut told = String::new();
        for turn in 1u64.. {
            if PostMessageW(Some(HWND(window as _)), WM_NULL, WPARAM(ASKED), LPARAM(turn as isize)).is_err() {
                return;
            }
            let began = std::time::Instant::now();
            let mut looks = 0;
            while SEEN.load(Ordering::Relaxed) < turn {
                std::thread::sleep(std::time::Duration::from_millis(100));
                if began.elapsed().as_millis() > 1000 * (looks + 1) as u128 && looks < 4 {
                    looks += 1;
                    told += &format!("{} no answer for {} ms\r\n{}", crate::base::ticks(), began.elapsed().as_millis(), stands(thread));
                }
            }
            if looks > 0 {
                told += &format!("{} answered after {} ms\r\n", crate::base::ticks(), began.elapsed().as_millis());
                _ = std::fs::write(crate::base::join(&crate::settings::folder(), "stuck.txt"), &told);
            }
            std::thread::sleep(std::time::Duration::from_millis(700));
        }
    });
}

/// Where the thread stands, one line for each function.
#[cfg(target_arch = "x86_64")]
unsafe fn stands(thread: windows::Win32::Foundation::HANDLE) -> String {
    use windows::Win32::System::Diagnostics::Debug::*;
    use windows::Win32::System::Threading::{ResumeThread, SuspendThread};
    #[repr(C, align(16))]
    struct Own(CONTEXT);
    const DEEP: usize = 48;
    let mut at = [0u64; DEEP];
    unsafe {
        let mut own: Own = std::mem::zeroed();
        own.0.ContextFlags = CONTEXT_FLAGS(0x10_000B);
        // Nothing is asked of the memory while it stands still: it may be the one that holds it.
        if SuspendThread(thread) == u32::MAX {
            return String::new();
        }
        if GetThreadContext(thread, &mut own.0).is_ok() {
            for slot in &mut at {
                *slot = own.0.Rip;
                let mut base = 0;
                let entry = RtlLookupFunctionEntry(own.0.Rip, &mut base, None);
                if entry.is_null() {
                    own.0.Rip = std::ptr::read(own.0.Rsp as *const u64);
                    own.0.Rsp += 8;
                } else {
                    let (mut data, mut frame) = (std::ptr::null_mut(), 0);
                    RtlVirtualUnwind(RTL_VIRTUAL_UNWIND_HANDLER_TYPE(0), base, own.0.Rip, entry, &mut own.0, &mut data, &mut frame, None);
                }
                if own.0.Rip == 0 {
                    break;
                }
            }
        }
        ResumeThread(thread);
        at.iter().take_while(|a| **a != 0).map(|a| format!("    {}\r\n", named(*a as usize))).collect()
    }
}

/// The library an address lies in, and the nearest function before it that the library offers to others.
#[cfg(target_arch = "x86_64")]
unsafe fn named(at: usize) -> String {
    use windows::Win32::Foundation::HMODULE;
    use windows::Win32::System::LibraryLoader::*;
    unsafe {
        let mut module = HMODULE::default();
        if GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, windows::core::PCWSTR(at as *const u16), &mut module).is_err() {
            return format!("{at:x}");
        }
        let mut name = [0u16; 260];
        let n = GetModuleFileNameW(Some(module), &mut name) as usize;
        let name = String::from_utf16_lossy(&name[..n]);
        let name = name.rsplit('\\').next().unwrap_or_default().to_string();
        let base = module.0 as usize;
        let read = |at: usize| std::ptr::read_unaligned((base + at) as *const u32) as usize;
        let table = read(read(0x3C) + 0x88);
        let mut near = (0, String::new());
        if table != 0 {
            let (names, all, list, order) = (read(table + 24), read(table + 28), read(table + 32), read(table + 36));
            for i in 0..names {
                let place = std::ptr::read_unaligned((base + order + 2 * i) as *const u16) as usize;
                let starts = read(all + 4 * place);
                if starts <= at - base && starts > near.0 {
                    near = (starts, std::ffi::CStr::from_ptr((base + read(list + 4 * i)) as *const _).to_string_lossy().into_owned());
                }
            }
        }
        format!("{name}+{:x} {}+{:x}", at - base, near.1, at - base - near.0)
    }
}
