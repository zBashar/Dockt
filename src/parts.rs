//! What this PC is made of and how hard each part works, for the opened notch: the processor with its cores, the
//! memory with its sticks, the graphics card, the drive and the network. Read only while somebody looks, and only
//! what Windows tells every program: nothing here needs more rights.
use crate::base::*;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

/// What the parts are called. Asked once.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Names {
    pub processor: String,
    pub graphics: String,
    /// A card of its own, with its own memory, and not a part of the processor.
    pub card: bool,
    pub drive: String,
    /// The size of each stick of memory in bytes, and their kind ("DDR5"). Empty: this PC does not say.
    pub sticks: Vec<u64>,
    pub kind: &'static str,
    /// All of the memory Windows can use, in bytes.
    pub memory: u64,
}

/// How busy they are right now.
#[derive(Clone, Default, Debug)]
pub struct Load {
    /// Each thread of the processor, 0 to 1.
    pub cores: Vec<f32>,
    pub processor: f32,
    /// Memory in use: a part of 1, and in bytes.
    pub memory: f32,
    pub used: u64,
    /// None: this PC does not say.
    pub graphics: Option<f32>,
    /// Bytes a second, read and written together.
    pub drive: Option<u64>,
}

static NOW: Mutex<(Option<Names>, Load)> = Mutex::new((None, Load { cores: Vec::new(), processor: 0., memory: 0., used: 0, graphics: None, drive: None }));
/// Until when (in `ticks`) somebody looks.
static WATCHED: AtomicU64 = AtomicU64::new(0);

/// What is known now.
pub fn now() -> (Names, Load) {
    let known = NOW.lock().unwrap_or_else(|e| e.into_inner());
    (known.0.clone().unwrap_or_default(), known.1.clone())
}

/// Somebody looks: the parts are read twice a second from now on, until this is not called for two seconds.
pub fn look() {
    let now = ticks();
    if WATCHED.swap(now + 2000, Ordering::Relaxed) >= now {
        return;
    }
    if demo() {
        let mut known = NOW.lock().unwrap_or_else(|e| e.into_inner());
        let gb = 1u64 << 30;
        known.0 = Some(Names { processor: "Ryzen 9 7950X".into(), graphics: "RTX 4090".into(), card: true, drive: "990 PRO 2TB".into(), sticks: vec![16 * gb; 4], kind: "DDR5", memory: 64 * gb });
        let cores = [0.95, 0.3, 0.12, 0.62, 0.2, 0.75, 0.4, 0.1, 0.08, 0.35, 0.88, 0.22, 0.5, 0.15, 0.28, 0.66];
        known.1 = Load { cores: cores.to_vec(), processor: 0.41, memory: 0.45, used: 29 * gb, graphics: Some(0.58), drive: Some(84 << 20) };
        return;
    }
    std::thread::spawn(|| {
        let mut watch = Watch::new();
        // The first look only gives the clocks to count from: told as it is, it would say that the processor rests.
        watch.read();
        if NOW.lock().unwrap_or_else(|e| e.into_inner()).0.is_none() {
            let names = names();
            NOW.lock().unwrap_or_else(|e| e.into_inner()).0 = Some(names);
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
        while WATCHED.load(Ordering::Relaxed) > ticks() {
            let load = watch.read();
            NOW.lock().unwrap_or_else(|e| e.into_inner()).1 = load;
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
    });
}

/// A part's name without what only a shop needs: "AMD Ryzen 9 7950X 16-Core Processor" is "Ryzen 9 7950X".
pub fn short(name: &str) -> String {
    let mut name = name.replace("(R)", " ").replace("(TM)", " ").replace("(tm)", " ");
    for end in [" @", " with ", " w/ "] {
        if let Some(at) = name.find(end) {
            name.truncate(at);
        }
    }
    let words = name.split_whitespace().filter(|w| {
        let low = w.to_lowercase();
        !matches!(low.as_str(), "amd" | "intel" | "nvidia" | "geforce" | "cpu" | "processor" | "graphics" | "samsung" | "ssd" | "nvme" | "corporation" | "gen" | "11th" | "12th" | "13th" | "14th" | "10th") && !low.ends_with("-core")
    });
    let made = words.collect::<Vec<_>>().join(" ");
    if made.is_empty() { name.split_whitespace().collect::<Vec<_>>().join(" ") } else { made }
}

/// The sticks of memory out of what the mainboard's own list (SMBIOS) says: their sizes in bytes and their kind.
pub fn sticks(table: &[u8]) -> (Vec<u64>, &'static str) {
    let (mut found, mut kind) = (Vec::new(), "");
    let mut at = 0;
    while at + 4 <= table.len() {
        let (what, long) = (table[at], table[at + 1] as usize);
        if long < 4 || at + long > table.len() {
            break;
        }
        let entry = &table[at..at + long];
        if what == 17 && long >= 0x13 {
            let small = u16::from_le_bytes([entry[0x0C], entry[0x0D]]);
            let size = match small {
                0 | 0xFFFF => 0,
                0x7FFF if long >= 0x20 => (u32::from_le_bytes([entry[0x1C], entry[0x1D], entry[0x1E], entry[0x1F]]) as u64 & 0x7FFF_FFFF) << 20,
                kilo if kilo & 0x8000 != 0 => ((kilo & 0x7FFF) as u64) << 10,
                mega => (mega as u64) << 20,
            };
            if size > 0 {
                found.push(size);
                kind = match entry[0x12] {
                    0x18 => "DDR3",
                    0x1A => "DDR4",
                    0x1E => "LPDDR4",
                    0x22 => "DDR5",
                    0x23 => "LPDDR5",
                    _ => "",
                };
            }
        }
        if what == 127 {
            break;
        }
        // After each entry come its words, and then two zeros.
        at += long;
        while at + 1 < table.len() && (table[at] != 0 || table[at + 1] != 0) {
            at += 1;
        }
        at += 2;
    }
    (found, kind)
}

/// How the chip's face is parted for so many threads: how many beside each other and how many rows. Many threads
/// share a field, so that a field never gets too small to be seen.
pub fn fields(threads: usize) -> (usize, usize) {
    match threads {
        0..=1 => (1, 1),
        2 => (2, 1),
        3..=4 => (2, 2),
        5..=6 => (3, 2),
        7..=8 => (4, 2),
        9..=12 => (4, 3),
        13..=16 => (4, 4),
        17..=20 => (5, 4),
        21..=24 => (6, 4),
        25..=28 => (7, 4),
        29..=36 => (6, 6),
        _ => (8, 6),
    }
}

/// The load of each field: of the threads that fall into it, together.
pub fn spread(cores: &[f32], fields: usize) -> Vec<f32> {
    (0..fields)
        .map(|f| {
            let (from, to) = (f * cores.len() / fields, ((f + 1) * cores.len()).div_ceil(fields).min(cores.len()));
            let of = &cores[from.min(to)..to];
            if of.is_empty() { 0. } else { of.iter().sum::<f32>() / of.len() as f32 }
        })
        .collect()
}

fn names() -> Names {
    use windows::Win32::Graphics::Dxgi::*;
    use windows::Win32::System::SystemInformation::*;
    let mut names = Names { processor: short(&reg_machine("HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0", "ProcessorNameString")), ..Default::default() };
    unsafe {
        let mut memory = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        _ = GlobalMemoryStatusEx(&mut memory);
        names.memory = memory.ullTotalPhys;
        let size = GetSystemFirmwareTable(RSMB, 0, None);
        let mut table = vec![0u8; size as usize];
        if size > 8 && GetSystemFirmwareTable(RSMB, 0, Some(&mut table)) == size {
            (names.sticks, names.kind) = sticks(&table[8..]);
        }
        // The card with the most memory of its own; a PC with two shows the one that does the work.
        if let Ok(all) = CreateDXGIFactory1::<IDXGIFactory1>() {
            let mut most = 0;
            for i in 0.. {
                let Ok(one) = all.EnumAdapters1(i) else { break };
                let Ok(about) = one.GetDesc1() else { continue };
                if about.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
                    continue;
                }
                if names.graphics.is_empty() || about.DedicatedVideoMemory > most {
                    most = about.DedicatedVideoMemory;
                    names.graphics = short(&text(&about.Description));
                    names.card = most >= 1 << 30;
                }
            }
        }
        names.drive = drive().unwrap_or_default();
    }
    names
}

fn reg_machine(key: &str, name: &str) -> String {
    use windows::Win32::System::Registry::*;
    let mut out = [0u16; 128];
    let mut size = size_of_val(&out) as u32;
    unsafe {
        if RegGetValueW(HKEY_LOCAL_MACHINE, &h(key), &h(name), RRF_RT_REG_SZ, None, Some(out.as_mut_ptr() as *mut _), Some(&mut size)).is_err() {
            return String::new();
        }
    }
    text(&out)
}

/// What the drive Windows stands on is called. Asking needs no rights: nothing on it is opened.
fn drive() -> Option<String> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::Storage::FileSystem::*;
    use windows::Win32::System::IO::DeviceIoControl;
    use windows::Win32::System::Ioctl::*;
    let letter = std::env::var("SystemDrive").unwrap_or("C:".into());
    unsafe {
        let disk = CreateFileW(&h(&format!("\\\\.\\{letter}")), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, Default::default(), None).ok()?;
        let ask = STORAGE_PROPERTY_QUERY { PropertyId: StorageDeviceProperty, QueryType: PropertyStandardQuery, ..Default::default() };
        // In 32s, so that the answer lies where its parts can be read.
        let mut answer = [0u32; 256];
        let mut got = 0;
        let ok = DeviceIoControl(disk, IOCTL_STORAGE_QUERY_PROPERTY, Some(&ask as *const _ as *const _), size_of_val(&ask) as u32, Some(answer.as_mut_ptr() as *mut _), size_of_val(&answer) as u32, Some(&mut got), None);
        _ = CloseHandle(disk);
        ok.ok()?;
        let bytes = std::slice::from_raw_parts(answer.as_ptr() as *const u8, (got as usize).min(size_of_val(&answer)));
        let at = (*(answer.as_ptr() as *const STORAGE_DEVICE_DESCRIPTOR)).ProductIdOffset as usize;
        let name: Vec<u8> = bytes.get(at..).filter(|_| at > 0)?.iter().copied().take_while(|b| *b != 0).collect();
        Some(short(String::from_utf8_lossy(&name).trim()))
    }
}

/// The counters that stay open while somebody looks.
struct Watch {
    query: Option<windows::Win32::System::Performance::PDH_HQUERY>,
    graphics: Option<windows::Win32::System::Performance::PDH_HCOUNTER>,
    drive: Option<windows::Win32::System::Performance::PDH_HCOUNTER>,
    /// What each thread had done at the last look: idle, and altogether.
    before: Vec<(i64, i64)>,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Thread {
    idle: i64,
    kernel: i64,
    user: i64,
    rest: [i64; 2],
    count: u32,
}

#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtQuerySystemInformation(which: i32, out: *mut core::ffi::c_void, size: u32, got: *mut u32) -> i32;
}

impl Watch {
    fn new() -> Watch {
        use windows::Win32::System::Performance::*;
        let mut watch = Watch { query: None, graphics: None, drive: None, before: Vec::new() };
        unsafe {
            let mut query = PDH_HQUERY::default();
            if PdhOpenQueryW(None, 0, &mut query) == 0 {
                let add = |path: &str| {
                    let mut counter = PDH_HCOUNTER::default();
                    (PdhAddEnglishCounterW(query, &h(path), 0, &mut counter) == 0).then_some(counter)
                };
                watch.graphics = add("\\GPU Engine(*engtype_3D)\\Utilization Percentage");
                watch.drive = add("\\PhysicalDisk(_Total)\\Disk Bytes/sec");
                _ = PdhCollectQueryData(query);
                watch.query = Some(query);
            }
        }
        watch.threads();
        // The first two looks lie close together, so that the parts wake at once.
        std::thread::sleep(std::time::Duration::from_millis(120));
        watch
    }

    fn threads(&mut self) -> Vec<f32> {
        let mut all = [Thread::default(); 256];
        let mut got = 0;
        if unsafe { NtQuerySystemInformation(8, all.as_mut_ptr() as *mut _, size_of_val(&all) as u32, &mut got) } < 0 {
            return Vec::new();
        }
        // The time of the kernel holds the idle time too.
        let now: Vec<(i64, i64)> = all[..(got as usize / size_of::<Thread>()).min(256)].iter().map(|t| (t.idle, t.kernel + t.user)).collect();
        let load = if self.before.len() == now.len() {
            now.iter().zip(&self.before).map(|(n, b)| if n.1 > b.1 { (1. - (n.0 - b.0) as f32 / (n.1 - b.1) as f32).clamp(0., 1.) } else { 0. }).collect()
        } else {
            vec![0.; now.len()]
        };
        self.before = now;
        load
    }

    fn read(&mut self) -> Load {
        use windows::Win32::System::Performance::*;
        use windows::Win32::System::SystemInformation::*;
        let cores = self.threads();
        let mut load = Load { processor: if cores.is_empty() { 0. } else { cores.iter().sum::<f32>() / cores.len() as f32 }, cores, ..Default::default() };
        unsafe {
            let mut memory = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
            _ = GlobalMemoryStatusEx(&mut memory);
            load.used = memory.ullTotalPhys.saturating_sub(memory.ullAvailPhys);
            load.memory = load.used as f32 / memory.ullTotalPhys.max(1) as f32;
            if let Some(query) = self.query
                && PdhCollectQueryData(query) == 0
            {
                if let Some(counter) = self.drive {
                    let mut value = PDH_FMT_COUNTERVALUE::default();
                    if PdhGetFormattedCounterValue(counter, PDH_FMT_DOUBLE, None, &mut value) == 0 {
                        load.drive = Some(value.Anonymous.doubleValue.max(0.) as u64);
                    }
                }
                if let Some(counter) = self.graphics {
                    // One line for each program that draws: together they are the card's work.
                    let (mut size, mut count) = (0, 0);
                    _ = PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, None);
                    let each = size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
                    let mut all: Vec<PDH_FMT_COUNTERVALUE_ITEM_W> = vec![Default::default(); (size as usize).div_ceil(each)];
                    if size > 0 && PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, Some(all.as_mut_ptr())) == 0 {
                        let sum: f64 = all.iter().take(count as usize).map(|v| v.FmtValue.Anonymous.doubleValue.max(0.)).sum();
                        load.graphics = Some((sum / 100.).clamp(0., 1.) as f32);
                    }
                }
            }
        }
        load
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        if let Some(query) = self.query {
            unsafe { _ = windows::Win32::System::Performance::PdhCloseQuery(query) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_short() {
        for (long, wanted) in [
            ("AMD Ryzen 9 7950X 16-Core Processor            ", "Ryzen 9 7950X"),
            ("Intel(R) Core(TM) i7-10700K CPU @ 3.80GHz", "Core i7-10700K"),
            ("13th Gen Intel(R) Core(TM) i9-13900K", "Core i9-13900K"),
            ("AMD Ryzen 7 7840U w/ Radeon 780M Graphics", "Ryzen 7 7840U"),
            ("NVIDIA GeForce RTX 4090", "RTX 4090"),
            ("Samsung SSD 990 PRO 2TB", "990 PRO 2TB"),
            ("Intel(R) UHD Graphics 770", "UHD 770"),
            ("Virtual Disk", "Virtual Disk"),
        ] {
            assert_eq!(short(long), wanted);
        }
    }

    #[test]
    fn sticks_are_read() {
        let stick = |size: u16, more: u32, kind: u8| {
            let mut e = vec![0u8; 0x22];
            (e[0], e[1], e[0x12]) = (17, 0x22, kind);
            e[0x0C..0x0E].copy_from_slice(&size.to_le_bytes());
            e[0x1C..0x20].copy_from_slice(&more.to_le_bytes());
            e.extend(b"DIMM 0\0Bank\0\0");
            e
        };
        let table = [vec![1, 4, 0, 0, 0, 0], stick(16384, 0, 0x22), stick(0, 0, 0), stick(0x7FFF, 32768, 0x22), vec![127, 4, 0, 0, 0, 0]].concat();
        assert_eq!(sticks(&table), (vec![16 << 30, 32 << 30], "DDR5"));
        assert_eq!(sticks(&[17, 200, 0]), (Vec::new(), ""));
    }

    #[test]
    fn every_thread_has_its_field() {
        for threads in 1..=256 {
            let (across, rows) = fields(threads);
            let each = spread(&vec![1.; threads], across * rows);
            assert!(each.iter().all(|f| (*f - 1.).abs() < 0.001), "{threads}");
        }
    }
}
