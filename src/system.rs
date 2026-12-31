//! What the small meters show: processor, memory, battery, sound and whether the PC is online.
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
use windows::Win32::Foundation::{FILETIME, HWND, LPARAM, WPARAM};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::*;
use windows::Win32::Networking::NetworkListManager::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Power::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::GetSystemTimes;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardLayout, GetKeyboardLayoutList, HKL};
use windows::Win32::UI::WindowsAndMessaging::{GUITHREADINFO, GetForegroundWindow, GetGUIThreadInfo, GetWindowThreadProcessId, PostMessageW, WM_INPUTLANGCHANGEREQUEST};

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Now {
    /// Parts of a hundred.
    pub processor: u32,
    pub memory: u32,
    /// None: this PC has no battery.
    pub battery: Option<u32>,
    pub charging: bool,
    /// None: no sound device.
    pub volume: Option<u32>,
    pub muted: bool,
    pub online: bool,
    /// A network cable is in and up; a Wi-Fi network is joined.
    pub cable: bool,
    pub wifi: bool,
    /// Free room on the drive Windows is on, in bytes.
    pub disk_free: u64,
    /// Bytes a second, over every network of this PC.
    pub down: u64,
    pub up: u64,
    /// Memory in use, in bytes.
    pub memory_used: u64,
    /// How long the internet took to answer, in thousandths of a second. None: not asked, or no answer.
    pub ping: Option<u32>,
    /// How many things lie in the Recycle Bin.
    pub bin: u64,
    /// This PC's address on its network. Zeros: none.
    pub address: [u8; 4],
    /// Seconds the battery still lasts, when Windows can tell.
    pub battery_left: Option<u32>,
}

/// What the bar shows of the slower things, so that the rest is never asked for. 1: ping, 2: bin, 4: address.
pub static WANTED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
pub const PING: u32 = 1;
pub const BIN: u32 = 2;
pub const ADDRESS: u32 = 4;

/// The time one of the big name servers takes to pick up. Nothing is sent to it.
fn ping() -> Option<u32> {
    let before = std::time::Instant::now();
    let to = std::net::SocketAddr::from(([1, 1, 1, 1], 443));
    std::net::TcpStream::connect_timeout(&to, std::time::Duration::from_millis(900)).ok()?;
    Some(before.elapsed().as_millis() as u32)
}

/// The address the PC would use towards the internet. Asking for it sends nothing.
fn address() -> [u8; 4] {
    let found = || {
        let socket = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
        socket.connect("8.8.8.8:80").ok()?;
        match socket.local_addr().ok()? {
            std::net::SocketAddr::V4(a) => Some(a.ip().octets()),
            _ => None,
        }
    };
    found().unwrap_or_default()
}

pub fn bin() -> u64 {
    let mut info = windows::Win32::UI::Shell::SHQUERYRBINFO { cbSize: size_of::<windows::Win32::UI::Shell::SHQUERYRBINFO>() as u32, ..Default::default() };
    unsafe { _ = windows::Win32::UI::Shell::SHQueryRecycleBinW(None, &mut info) }
    info.i64NumItems.max(0) as u64
}

/// Reads the PC every time it is asked. The processor's share is counted since the time before.
pub struct Meter {
    before: (u64, u64),
    sound: Option<IAudioEndpointVolume>,
    net: Option<INetworkListManager>,
    looked: u32,
    /// Bytes in and out so far, and when that was read.
    traffic: (u64, u64, u64),
    /// The slower things as they were read last.
    slow: (Option<u32>, u64, [u8; 4]),
}

fn whole(t: FILETIME) -> u64 {
    (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64
}

fn times() -> (u64, u64) {
    let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
    unsafe { _ = GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }
    (whole(idle), whole(kernel) + whole(user))
}

/// Bytes received and sent since Windows started, over the real networks (not the ones a program makes up).
fn traffic() -> (u64, u64, bool, bool) {
    use windows::Win32::NetworkManagement::IpHelper::*;
    let (mut down, mut up, mut cable, mut wifi) = (0u64, 0u64, false, false);
    unsafe {
        let mut table = std::ptr::null_mut();
        if GetIfTable2(&mut table).is_ok() && !table.is_null() {
            let rows = std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize);
            for row in rows {
                // 6: a cable, 71: Wi-Fi. Each also appears as filters and helpers, which would count twice.
                if matches!(row.Type, 6 | 71) && row.InterfaceAndOperStatusFlags._bitfield & 1 != 0 && row.InterfaceAndOperStatusFlags._bitfield & 2 == 0 {
                    down += row.InOctets;
                    up += row.OutOctets;
                    // Up and running: which way this PC is on its network.
                    if row.OperStatus.0 == 1 {
                        if row.Type == 6 { cable = true } else { wifi = true }
                    }
                }
            }
            FreeMibTable(table as *const _);
        }
    }
    (down, up, cable, wifi)
}

fn sound() -> Option<IAudioEndpointVolume> {
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        devices.GetDefaultAudioEndpoint(eRender, eMultimedia).ok()?.Activate(CLSCTX_ALL, None).ok()
    }
}

/// The programs that make sound now: for each its process, its name, how loud it is of a hundred and whether it
/// is muted. With `set`, that process is first given a level (0 to 1) or, with `flip`, muted or let loose.
pub fn app_sounds(set: Option<(u32, Option<f32>, bool)>) -> Vec<(u32, String, u32, bool)> {
    if crate::base::demo() {
        return vec![(1, "Brave".into(), 80, false), (2, "Spotify".into(), 64, false), (3, "Discord".into(), 35, true)];
    }
    use windows::Win32::System::Threading::*;
    use windows::core::Interface;
    let mut out: Vec<(u32, String, u32, bool)> = Vec::new();
    unsafe {
        let Ok(devices) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else { return out };
        let Ok(device) = devices.GetDefaultAudioEndpoint(eRender, eMultimedia) else { return out };
        let Ok(manager) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else { return out };
        let Ok(sessions) = manager.GetSessionEnumerator() else { return out };
        for i in 0..sessions.GetCount().unwrap_or(0) {
            let Ok(session) = sessions.GetSession(i) else { continue };
            let Ok(more) = session.cast::<IAudioSessionControl2>() else { continue };
            let Ok(level) = session.cast::<ISimpleAudioVolume>() else { continue };
            // The sounds of Windows itself are not a program; one that has ended is not shown.
            if more.IsSystemSoundsSession().0 == 0 || session.GetState() == Ok(AudioSessionStateExpired) {
                continue;
            }
            let id = more.GetProcessId().unwrap_or(0);
            if id == 0 {
                continue;
            }
            if let Some((whose, to, flip)) = set {
                if whose == id {
                    if let Some(to) = to {
                        _ = level.SetMasterVolume(to.clamp(0., 1.), std::ptr::null());
                        _ = level.SetMute(false, std::ptr::null());
                    }
                    if flip {
                        _ = level.SetMute(!level.GetMute().map(|m| m.as_bool()).unwrap_or(false), std::ptr::null());
                    }
                }
            }
            let now = (level.GetMasterVolume().unwrap_or(1.) * 100.).round() as u32;
            let muted = level.GetMute().map(|m| m.as_bool()).unwrap_or(false);
            // A program with several streams (a browser's tabs) stands once.
            if out.iter().any(|o| o.0 == id) {
                continue;
            }
            let mut path = [0u16; 520];
            let mut size = path.len() as u32;
            let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id) else { continue };
            let got = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, windows::core::PWSTR(path.as_mut_ptr()), &mut size);
            _ = windows::Win32::Foundation::CloseHandle(process);
            if got.is_err() {
                continue;
            }
            let name = crate::procs::named(&String::from_utf16_lossy(&path[..size as usize]));
            // The helpers of one program (a browser has many) count as that program.
            if let Some(same) = out.iter().position(|o| o.1 == name) {
                if set.is_some_and(|s| s.0 == out[same].0) {
                    if let Some((_, to, flip)) = set {
                        if let Some(to) = to {
                            _ = level.SetMasterVolume(to.clamp(0., 1.), std::ptr::null());
                            _ = level.SetMute(false, std::ptr::null());
                        }
                        if flip {
                            _ = level.SetMute(out[same].3, std::ptr::null());
                        }
                    }
                }
                continue;
            }
            out.push((id, name, now, muted));
        }
    }
    out.truncate(6);
    out
}

/// The devices sound can go out of (or, with `capture`, come in by): for each what Windows calls it by, its name,
/// and whether it is the one in use.
pub fn sound_devices(capture: bool) -> Vec<(String, String, bool)> {
    if crate::base::demo() {
        return if capture { vec![("m1".into(), "Studio microphone".into(), true), ("m2".into(), "Headset microphone".into(), false)] } else { vec![("s1".into(), "Speakers".into(), true), ("s2".into(), "Headphones".into(), false), ("s3".into(), "Living room TV".into(), false)] };
    }
    use windows::Win32::System::Com::StructuredStorage::{PropVariantClear, PropVariantToStringAlloc};
    const NAME: windows::Win32::Foundation::PROPERTYKEY = windows::Win32::Foundation::PROPERTYKEY { fmtid: windows::core::GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0), pid: 14 };
    let flow = if capture { eCapture } else { eRender };
    let mut out = Vec::new();
    unsafe {
        let Ok(devices) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else { return out };
        let now = devices.GetDefaultAudioEndpoint(flow, eMultimedia).ok().and_then(|d| d.GetId().ok()).map(crate::base::owned).unwrap_or_default();
        let Ok(all) = devices.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE) else { return out };
        for n in 0..all.GetCount().unwrap_or(0) {
            let Ok(device) = all.Item(n) else { continue };
            let id = device.GetId().map(crate::base::owned).unwrap_or_default();
            let mut name = String::new();
            if let Ok(store) = device.OpenPropertyStore(STGM_READ)
                && let Ok(mut value) = store.GetValue(&NAME)
            {
                name = PropVariantToStringAlloc(&value).map_or(String::new(), crate::base::owned);
                _ = PropVariantClear(&mut value);
            }
            if !id.is_empty() {
                out.push((id.clone(), if name.is_empty() { "Device".into() } else { name }, id == now));
            }
        }
    }
    out
}

/// Makes a device the one Windows uses, for sound and for calls. Windows has no public way for this: it is done the
/// way its own sound panel does it, and gives false when that way is not there.
pub fn use_sound_device(id: &str) -> bool {
    use windows::core::{GUID, IUnknown, Interface, HRESULT, PCWSTR};
    const POLICY: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
    const IPOLICY: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);
    unsafe {
        let Ok(unknown) = CoCreateInstance::<_, IUnknown>(&POLICY, None, CLSCTX_ALL) else { return false };
        let mut policy: *mut core::ffi::c_void = std::ptr::null_mut();
        if unknown.query(&IPOLICY, &mut policy).is_err() || policy.is_null() {
            return false;
        }
        // Its table of calls: the thirteenth after the three every such thing has sets the device in use.
        let table = *(policy as *const *const usize);
        let set: unsafe extern "system" fn(*mut core::ffi::c_void, PCWSTR, i32) -> HRESULT = std::mem::transmute(*table.add(13));
        let release: unsafe extern "system" fn(*mut core::ffi::c_void) -> u32 = std::mem::transmute(*table.add(2));
        let wide: Vec<u16> = id.encode_utf16().chain([0]).collect();
        let mut ok = true;
        for role in 0..3 {
            ok &= set(policy, PCWSTR(wide.as_ptr()), role).is_ok();
        }
        release(policy);
        ok
    }
}

/// A call of Windows found by its name at the time it is needed: for calls that are not in every Windows.
unsafe fn call(library: &str, name: &[u8]) -> Option<unsafe extern "system" fn() -> isize> {
    unsafe {
        let module = windows::Win32::System::LibraryLoader::LoadLibraryW(&crate::base::h(library)).ok()?;
        windows::Win32::System::LibraryLoader::GetProcAddress(module, windows::core::PCSTR(name.as_ptr()))
    }
}

/// The power modes of Windows 11, from saving most to fastest, by the names Windows knows them by.
const POWER: [u128; 3] = [0x961cc777_2547_4f9d_8174_7d86181b8a7a, 0, 0xded574b5_45a0_4f42_8737_46345c09c238];

/// Which power mode is in use: 0 best efficiency, 1 balanced, 2 best performance. None: this Windows has none.
pub fn power_mode() -> Option<usize> {
    unsafe {
        let get: unsafe extern "system" fn(*mut windows::core::GUID) -> u32 = std::mem::transmute(call("powrprof.dll", b"PowerGetEffectiveOverlayScheme\0")?);
        let mut now = windows::core::GUID::zeroed();
        if get(&mut now) != 0 {
            return None;
        }
        POWER.iter().position(|p| windows::core::GUID::from_u128(*p) == now)
    }
}

pub fn set_power_mode(mode: usize) -> bool {
    unsafe {
        let Some(found) = call("powrprof.dll", b"PowerSetActiveOverlayScheme\0") else { return false };
        let set: unsafe extern "system" fn(*const windows::core::GUID) -> u32 = std::mem::transmute(found);
        set(&windows::core::GUID::from_u128(POWER[mode.min(2)])) == 0
    }
}

/// Whether the main screen is the one built into a laptop.
fn built_in() -> bool {
    use windows::Win32::Devices::Display::*;
    use windows::Win32::Graphics::Gdi::*;
    unsafe {
        let mut about = MONITORINFOEXW::default();
        about.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if !GetMonitorInfoW(MonitorFromPoint(windows::Win32::Foundation::POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY), &mut about.monitorInfo).as_bool() {
            return false;
        }
        let (mut paths, mut modes) = (0u32, 0u32);
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut paths, &mut modes).is_err() {
            return false;
        }
        let (mut path, mut mode) = (vec![DISPLAYCONFIG_PATH_INFO::default(); paths as usize], vec![DISPLAYCONFIG_MODE_INFO::default(); modes as usize]);
        if QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut paths, path.as_mut_ptr(), &mut modes, mode.as_mut_ptr(), None).is_err() {
            return false;
        }
        path.iter().take(paths as usize).filter(|p| matches!(p.targetInfo.outputTechnology.0, i32::MIN | 6 | 11 | 13)).any(|p| {
            let mut name = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
            name.header = DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, size: size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32, adapterId: p.sourceInfo.adapterId, id: p.sourceInfo.id };
            DisplayConfigGetDeviceInfo(&mut name.header) == 0 && name.viewGdiDeviceName == about.szDevice
        })
    }
}

/// How bright the main screen is, 0 to 100; with `set` it is set first. The screen of a laptop is asked through Windows,
/// any other one itself over its cable. None: it does not say. Slow (a part of a second): never on the thread that draws.
pub fn brightness(set: Option<u32>) -> Option<u32> {
    if built_in()
        && let Some(now) = own_brightness(set)
    {
        if set.is_some() {
            crate::pop::lit(now);
        }
        return Some(now);
    }
    by_cable(set)
}

fn by_cable(set: Option<u32>) -> Option<u32> {
    if crate::base::demo() {
        return Some(set.unwrap_or(70));
    }
    use windows::Win32::Graphics::Gdi::*;
    #[repr(C, packed)]
    struct Physical {
        handle: isize,
        name: [u16; 128],
    }
    unsafe {
        let monitor = MonitorFromPoint(windows::Win32::Foundation::POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let count: unsafe extern "system" fn(HMONITOR, *mut u32) -> i32 = std::mem::transmute(call("dxva2.dll", b"GetNumberOfPhysicalMonitorsFromHMONITOR\0")?);
        let list: unsafe extern "system" fn(HMONITOR, u32, *mut Physical) -> i32 = std::mem::transmute(call("dxva2.dll", b"GetPhysicalMonitorsFromHMONITOR\0")?);
        let read: unsafe extern "system" fn(isize, *mut u32, *mut u32, *mut u32) -> i32 = std::mem::transmute(call("dxva2.dll", b"GetMonitorBrightness\0")?);
        let write: unsafe extern "system" fn(isize, u32) -> i32 = std::mem::transmute(call("dxva2.dll", b"SetMonitorBrightness\0")?);
        let free: unsafe extern "system" fn(u32, *mut Physical) -> i32 = std::mem::transmute(call("dxva2.dll", b"DestroyPhysicalMonitors\0")?);
        let mut n = 0u32;
        if count(monitor, &mut n) == 0 || n == 0 || n > 8 {
            return None;
        }
        let mut all: Vec<Physical> = (0..n).map(|_| Physical { handle: 0, name: [0; 128] }).collect();
        if list(monitor, n, all.as_mut_ptr()) == 0 {
            return None;
        }
        let handle = all[0].handle;
        let (mut least, mut now, mut most) = (0u32, 0u32, 0u32);
        let mut out = None;
        if read(handle, &mut least, &mut now, &mut most) != 0 && most > least {
            if let Some(part) = set {
                let to = least + (most - least) * part.min(100) / 100;
                if write(handle, to) != 0 {
                    now = to;
                }
            }
            out = Some((now.saturating_sub(least) * 100 / (most - least)).min(100));
        }
        free(n, all.as_mut_ptr());
        out
    }
}

/// How bright the built-in screen of a laptop is, of a hundred; with `set` it is set first. None: there is no such
/// screen. Other screens answer through `brightness`.
pub fn own_brightness(set: Option<u32>) -> Option<u32> {
    use windows::Win32::Foundation::*;
    use windows::Win32::Storage::FileSystem::*;
    use windows::Win32::System::IO::DeviceIoControl;
    const READ: u32 = 0x23_0498;
    const WRITE: u32 = 0x23_049C;
    if crate::base::demo() {
        return Some(set.unwrap_or(70));
    }
    unsafe {
        let screen = CreateFileW(windows::core::w!(r"\\.\LCD"), (GENERIC_READ | GENERIC_WRITE).0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None).ok()?;
        // Which of the two that follow counts (1 on battery, 2 on power, 3 both), and the two.
        let mut now = [0u8; 3];
        let mut got = 0u32;
        if let Some(part) = set {
            let to = [3u8, part.min(100) as u8, part.min(100) as u8];
            _ = DeviceIoControl(screen, WRITE, Some(to.as_ptr() as *const _), 3, None, 0, Some(&mut got), None);
        }
        let went = DeviceIoControl(screen, READ, None, 0, Some(now.as_mut_ptr() as *mut _), 3, Some(&mut got), None).is_ok();
        _ = CloseHandle(screen);
        (went && got == 3).then_some(if now[0] == 1 { now[1] } else { now[2] } as u32)
    }
}

#[repr(C)]
struct HdrSet {
    header: windows::Win32::Devices::Display::DISPLAYCONFIG_DEVICE_INFO_HEADER,
    on: u32,
}

/// What a screen can do with HDR: the first bit, it can show it; the second, it is on. Since Windows 11 24H2 the older
/// question also says yes to colours that Windows manages without HDR, so the newer one is asked first.
fn wide(p: &windows::Win32::Devices::Display::DISPLAYCONFIG_PATH_INFO) -> u32 {
    use windows::Win32::Devices::Display::*;
    #[repr(C)]
    struct Newer {
        header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
        bits: u32,
        coding: i32,
        deep: u32,
        mode: i32,
    }
    let head = |kind, size: usize| DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: kind, size: size as u32, adapterId: p.targetInfo.adapterId, id: p.targetInfo.id };
    unsafe {
        let mut newer = Newer { header: head(DISPLAYCONFIG_DEVICE_INFO_TYPE(15), size_of::<Newer>()), bits: 0, coding: 0, deep: 0, mode: 0 };
        if DisplayConfigGetDeviceInfo(&mut newer.header) == 0 {
            return (newer.bits >> 4 & 1) | ((newer.mode == 2) as u32) << 1;
        }
        let mut colour = DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO::default();
        colour.header = head(DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO, size_of::<DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO>());
        if DisplayConfigGetDeviceInfo(&mut colour.header) == 0 { colour.Anonymous.value } else { 0 }
    }
}

/// The screens by the names Windows draws on them with, each with whether HDR is on there.
fn screens() -> Vec<(Vec<u16>, bool)> {
    use windows::Win32::Devices::Display::*;
    let mut found = Vec::new();
    unsafe {
        let (mut paths, mut modes) = (0u32, 0u32);
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut paths, &mut modes).is_err() {
            return found;
        }
        let mut path = vec![DISPLAYCONFIG_PATH_INFO::default(); paths as usize];
        let mut mode = vec![DISPLAYCONFIG_MODE_INFO::default(); modes as usize];
        if QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut paths, path.as_mut_ptr(), &mut modes, mode.as_mut_ptr(), None).is_err() {
            return found;
        }
        for p in &path[..paths as usize] {
            let mut name = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
            name.header = DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, size: size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32, adapterId: p.sourceInfo.adapterId, id: p.sourceInfo.id };
            if DisplayConfigGetDeviceInfo(&mut name.header) != 0 {
                continue;
            }
            let hdr = wide(p) & 2 != 0;
            let end = name.viewGdiDeviceName.iter().position(|c| *c == 0).unwrap_or(0);
            let mut gdi = name.viewGdiDeviceName[..end].to_vec();
            gdi.push(0);
            found.push((gdi, hdr));
        }
    }
    found
}

/// Whether the wide colours (HDR) are on: None where no screen can show them. With `set`, they are switched first,
/// on every screen that can.
pub fn hdr(set: Option<bool>) -> Option<bool> {
    use windows::Win32::Devices::Display::*;
    let (mut can, mut on) = (false, false);
    unsafe {
        let (mut paths, mut modes) = (0u32, 0u32);
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut paths, &mut modes).is_err() {
            return None;
        }
        let mut path = vec![DISPLAYCONFIG_PATH_INFO::default(); paths as usize];
        let mut mode = vec![DISPLAYCONFIG_MODE_INFO::default(); modes as usize];
        if QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut paths, path.as_mut_ptr(), &mut modes, mode.as_mut_ptr(), None).is_err() {
            return None;
        }
        for p in &path[..paths as usize] {
            if wide(p) & 1 == 0 {
                continue;
            }
            can = true;
            if let Some(want) = set {
                // Windows 11 since 24H2 has a switch for HDR alone.
                let newer = HdrSet { header: DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_TYPE(16), size: size_of::<HdrSet>() as u32, adapterId: p.targetInfo.adapterId, id: p.targetInfo.id }, on: want as u32 };
                if DisplayConfigSetDeviceInfo(&newer.header) == 0 {
                    on |= wide(p) & 2 != 0;
                    continue;
                }
                let mut state = DISPLAYCONFIG_SET_ADVANCED_COLOR_STATE::default();
                state.header = DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_SET_ADVANCED_COLOR_STATE, size: size_of::<DISPLAYCONFIG_SET_ADVANCED_COLOR_STATE>() as u32, adapterId: p.targetInfo.adapterId, id: p.targetInfo.id };
                state.Anonymous.value = want as u32;
                _ = DisplayConfigSetDeviceInfo(&state.header);
            }
            on |= wide(p) & 2 != 0;
        }
    }
    can.then_some(on)
}

fn ramp_file(n: usize) -> String {
    crate::base::join(&crate::settings::folder(), &format!("ramp-{n}.bin"))
}

type Ramp = [u16; 768];

/// Reads (set None) or sets the colour ramp of a screen: how each of red, green and blue is sent to it.
fn ramp(screen: &[u16], set: Option<&Ramp>) -> Option<Ramp> {
    use windows::Win32::Graphics::Gdi::*;
    unsafe {
        let get: unsafe extern "system" fn(HDC, *mut Ramp) -> i32 = std::mem::transmute(call("gdi32.dll", b"GetDeviceGammaRamp\0")?);
        let put: unsafe extern "system" fn(HDC, *const Ramp) -> i32 = std::mem::transmute(call("gdi32.dll", b"SetDeviceGammaRamp\0")?);
        let dc = CreateDCW(windows::core::PCWSTR(screen.as_ptr()), windows::core::PCWSTR(screen.as_ptr()), None, None);
        if dc.is_invalid() {
            return None;
        }
        let mut now = [0u16; 768];
        let fine = match set {
            Some(new) => put(dc, new) != 0 && get(dc, &mut now) != 0,
            None => get(dc, &mut now) != 0,
        };
        _ = DeleteDC(dc);
        fine.then_some(now)
    }
}

/// Dockt's own night light: whether it is on, None where this PC took it in none of the ways there are.
pub fn warm() -> Option<bool> {
    // It was on when the PC was switched off, or something else has put the colours back: laid on anew.
    if LAID.load(Relaxed) == 1 && !ramps_lie() {
        set_warm(true);
    }
    warm_known()
}

pub fn warm_known() -> Option<bool> {
    match LAID.load(Relaxed) {
        3 => None,
        way => Some(way != 0),
    }
}
/// How it is made now, for the tests.
pub fn warm_told() -> u8 {
    LAID.load(Relaxed)
}

/// What the night light is made with now: 0 it is off, 1 the ramps of the screens, 2 the colours of the whole picture,
/// 3 nothing worked.
static LAID: AtomicU8 = AtomicU8::new(0);
/// One change at a time: it is asked for from the notch, the panel and the bar.
static WARMING: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Whether the ramps that were laid are still there: a game, or a screen that was switched on, sets its own.
fn ramps_lie() -> bool {
    screens().iter().enumerate().all(|(n, (screen, _))| {
        let Some(was) = std::fs::read(ramp_file(n)).ok().filter(|k| k.len() == 1536) else { return false };
        let before = u16::from_le_bytes([was[1400], was[1401]]) as f32;
        ramp(screen, None).is_some_and(|now| (now[700] as f32) < before * 0.9)
    })
}

/// Puts the PC to sleep. Asked for directly: by way of rundll32 it would hibernate wherever that is switched on. Newer
/// laptops know no such sleep and refuse: they sleep by themselves as soon as their screen is off.
pub fn sleep() {
    use windows::Win32::Foundation::*;
    use windows::Win32::Security::*;
    use windows::Win32::System::Threading::*;
    std::thread::spawn(|| unsafe {
        let mut own = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut own).is_ok() {
            let mut may = TOKEN_PRIVILEGES { PrivilegeCount: 1, ..Default::default() };
            may.Privileges[0].Attributes = SE_PRIVILEGE_ENABLED;
            if LookupPrivilegeValueW(None, SE_SHUTDOWN_NAME, &mut may.Privileges[0].Luid).is_ok() {
                _ = AdjustTokenPrivileges(own, false, Some(&may), 0, None, None);
            }
            _ = CloseHandle(own);
        }
        if windows::Win32::System::Power::SetSuspendState(0, 0, 0) == 0 {
            crate::corners::act(7);
        }
    });
}

/// The night light as the person switches it: it is remembered, so it is there again after a new start.
pub fn night(on: bool) -> bool {
    let mut settings = crate::settings::Settings::load();
    settings.night = on;
    settings.save();
    set_warm(on)
}

/// As the person left it: at the start, and when a screen came, went or changed.
pub fn night_again() {
    if crate::settings::Settings::load().night {
        std::thread::spawn(|| {
            // A screen that has just changed gets its own colours a moment later.
            std::thread::sleep(std::time::Duration::from_millis(900));
            if LAID.load(Relaxed) != 1 || !ramps_lie() || screens().iter().any(|s| s.1) {
                set_warm(true);
            }
        });
    }
}

/// Warms the colours of the screens, or puts back what was there before. The gentlest way comes first: the ramp of each
/// screen, which costs nothing. Screens with HDR ignore it, and some drivers refuse it: then the whole picture is
/// coloured by Windows itself, the way its colour filters do it. True: it is as asked.
pub fn set_warm(on: bool) -> bool {
    let _one = WARMING.lock();
    // How warm: a little, as a lamp, or as a candle.
    let much = match crate::settings::Settings::load().warm { 1 => 0.5, 3 => 1.5, _ => 1. };
    unramp();
    if !on {
        if LAID.swap(0, Relaxed) == 2 {
            colour(None);
        }
        return true;
    }
    let was = LAID.load(Relaxed);
    let all = screens();
    let plain = !all.is_empty() && all.iter().all(|s| !s.1) && std::env::var("DOCKT_WARM").is_err();
    let way = if plain && ramps(&all, much) {
        1
    } else {
        // Never both on one screen.
        unramp();
        if colour(Some(much)) { 2 } else { 3 }
    };
    if was == 2 && way == 1 {
        colour(None);
    }
    LAID.store(way, Relaxed);
    way != 3
}

/// Puts back exactly the ramps that were there: also one that a colour profile had loaded.
fn unramp() {
    for (n, (screen, _)) in screens().iter().enumerate() {
        let file = ramp_file(n);
        let Ok(kept) = std::fs::read(&file) else { continue };
        if kept.len() == 1536 {
            let mut was = [0u16; 768];
            for (i, pair) in kept.chunks_exact(2).enumerate() {
                was[i] = u16::from_le_bytes([pair[0], pair[1]]);
            }
            ramp(screen, Some(&was));
        }
        _ = std::fs::remove_file(&file);
    }
}

/// True: every screen took it, read back from it. What was there is kept in a file first, so that it comes back after
/// a crash too.
fn ramps(all: &[(Vec<u16>, bool)], much: f32) -> bool {
    all.iter().enumerate().all(|(n, (screen, _))| {
        let Some(was) = ramp(screen, None) else { return false };
        let bytes: Vec<u8> = was.iter().flat_map(|v| v.to_le_bytes()).collect();
        if std::fs::write(ramp_file(n), bytes).is_err() {
            return false;
        }
        // The warmth of a lamp: all of the red, less green, much less blue, on top of what was there.
        let mut new = was;
        for i in 0..256 {
            new[256 + i] = (was[256 + i] as f32 * (1. - 0.16 * much)) as u16;
            new[512 + i] = (was[512 + i] as f32 * (1. - 0.38 * much)) as u16;
        }
        ramp(screen, Some(&new)).is_some_and(|now| now[700].abs_diff(new[700]) < 512)
    })
}

/// Colours the whole picture of all screens, or lets it be as it is. Windows takes it back by itself when this program
/// ends, however it ends. All of it is done on one thread, which stays, and comes and goes softly.
fn colour(much: Option<f32>) -> bool {
    use std::sync::mpsc::{Sender, channel};
    static ASK: std::sync::Mutex<Option<Sender<(f32, Sender<bool>)>>> = std::sync::Mutex::new(None);
    let Ok(mut ask) = ASK.lock() else { return false };
    if ask.is_none() && much.is_none() {
        return true;
    }
    let ask = ask.get_or_insert_with(|| {
        let (give, take) = channel::<(f32, Sender<bool>)>();
        std::thread::spawn(move || {
            let mut is = 0f32;
            while let Ok((to, back)) = take.recv() {
                let from = is;
                let mut fine = true;
                for step in 1..=20 {
                    is = from + (to - from) * step as f32 / 20.;
                    fine = unsafe { matrix(is) };
                    if !fine {
                        is = from;
                        break;
                    }
                    // Whoever asked is not kept waiting for the whole way.
                    if step == 1 {
                        _ = back.send(true);
                    }
                    std::thread::sleep(std::time::Duration::from_millis(14));
                }
                _ = back.send(fine);
            }
        });
        give
    });
    let (give, take) = channel();
    ask.send((much.unwrap_or(0.), give)).is_ok() && take.recv_timeout(std::time::Duration::from_secs(2)).unwrap_or(false)
}

/// Every point of the picture times these: red as it is, less green, much less blue. Read back, so that a no is known.
unsafe fn matrix(much: f32) -> bool {
    unsafe {
        let (Some(begin), Some(put), Some(get)) = (call("magnification.dll", b"MagInitialize\0"), call("magnification.dll", b"MagSetFullscreenColorEffect\0"), call("magnification.dll", b"MagGetFullscreenColorEffect\0")) else { return false };
        let put: unsafe extern "system" fn(*const [f32; 25]) -> i32 = std::mem::transmute(put);
        let get: unsafe extern "system" fn(*mut [f32; 25]) -> i32 = std::mem::transmute(get);
        static BEGUN: std::sync::Once = std::sync::Once::new();
        BEGUN.call_once(|| _ = begin());
        let mut to = [0f32; 25];
        (to[0], to[6], to[12], to[18], to[24]) = (1., 1. - 0.16 * much, 1. - 0.38 * much, 1., 1.);
        let mut now = [0f32; 25];
        put(&to) != 0 && get(&mut now) != 0 && (now[12] - to[12]).abs() < 0.01
    }
}

const NIGHT: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\CloudStore\\Store\\DefaultAccount\\Current\\default$windows.data.bluelightreduction.bluelightreductionstate\\windows.data.bluelightreduction.bluelightreductionstate";

fn night_data() -> Option<Vec<u8>> {
    use windows::Win32::System::Registry::*;
    let mut data = vec![0u8; 256];
    let mut size = data.len() as u32;
    let got = unsafe { RegGetValueW(HKEY_CURRENT_USER, &crate::base::h(NIGHT), &crate::base::h("Data"), RRF_RT_REG_BINARY, None, Some(data.as_mut_ptr() as *mut _), Some(&mut size)) };
    (got == windows::Win32::Foundation::ERROR_SUCCESS).then(|| data[..size as usize].to_vec())
}

/// Whether the night light of Windows is on. None: it cannot be told on this PC, in a way that is known.
#[allow(dead_code)]
pub fn night_light() -> Option<bool> {
    let data = night_data()?;
    match (data.len(), data.get(18)) {
        (43, Some(0x15)) => Some(true),
        (41, Some(0x13)) => Some(false),
        _ => None,
    }
}

/// Switches the night light of Windows. Windows has no public way for it: its own note of the state is rewritten the
/// way its switch does. NOT USED: on a real PC the note changed and the screen did not. Only when that note looks exactly as expected; else nothing is touched and false comes back.
#[allow(dead_code)]
pub fn toggle_night_light() -> bool {
    use windows::Win32::System::Registry::*;
    let (Some(on), Some(data)) = (night_light(), night_data()) else { return false };
    let mut new = if on {
        let mut new = vec![0u8; 41];
        new[..22].copy_from_slice(&data[..22]);
        new[23..41].copy_from_slice(&data[25..43]);
        new[18] = 0x13;
        new
    } else {
        let mut new = vec![0u8; 43];
        new[..22].copy_from_slice(&data[..22]);
        new[25..43].copy_from_slice(&data[23..41]);
        (new[18], new[23], new[24]) = (0x15, 0x10, 0x00);
        new
    };
    // Its time stamp moves on, or Windows takes no notice.
    for b in &mut new[10..15] {
        if *b != 0xff {
            *b += 1;
            break;
        }
    }
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &crate::base::h(NIGHT), &crate::base::h("Data"), REG_BINARY.0, Some(new.as_ptr() as *const _), new.len() as u32) == windows::Win32::Foundation::ERROR_SUCCESS }
}

/// Sets how loud the sound is, 0 to 1. A sound that was off comes on again.
pub fn set_volume(part: f32) {
    if let Some(s) = sound() {
        unsafe {
            _ = s.SetMasterVolumeLevelScalar(part.clamp(0., 1.), std::ptr::null());
            if part > 0. {
                _ = s.SetMute(false, std::ptr::null());
            }
        }
    }
}

/// The microphone in use: how much it takes in, in parts of a hundred, and whether it is off. None: there is none.
pub fn mic(set: Option<f32>, flip: bool) -> Option<(u32, bool)> {
    if crate::base::demo() {
        return Some((set.map_or(80, |s| (s * 100.) as u32), flip));
    }
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let m: IAudioEndpointVolume = devices.GetDefaultAudioEndpoint(eCapture, eMultimedia).ok()?.Activate(CLSCTX_ALL, None).ok()?;
        if let Some(part) = set {
            _ = m.SetMasterVolumeLevelScalar(part.clamp(0., 1.), std::ptr::null());
        }
        if flip {
            let muted = m.GetMute().is_ok_and(|x| x.as_bool());
            _ = m.SetMute(!muted, std::ptr::null());
        }
        Some(((m.GetMasterVolumeLevelScalar().ok()? * 100.).round() as u32, m.GetMute().is_ok_and(|x| x.as_bool())))
    }
}

/// Plays the short sound of Windows, to hear where the sound goes out and how loud it is.
/// How a timer that has run out sounds: 0 a bell, 1 soft, 2 clear, 3 nothing. The sounds are the ones set in Windows.
pub fn ring(kind: u32) {
    use windows::Win32::UI::WindowsAndMessaging::*;
    let sound = match kind {
        0 => MB_ICONASTERISK,
        1 => MB_OK,
        2 => MB_ICONEXCLAMATION,
        _ => return,
    };
    unsafe { _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(sound) };
}

pub fn test_sound() {
    unsafe { _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(windows::Win32::UI::WindowsAndMessaging::MB_OK) };
}

pub fn toggle_mute() {
    if let Some(s) = sound() {
        unsafe {
            let muted = s.GetMute().is_ok_and(|m| m.as_bool());
            _ = s.SetMute(!muted, std::ptr::null());
        }
    }
}

/// Whether the battery is to be spared now, as it was chosen: then nothing moves that need not.
pub fn saves() -> bool {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let when = crate::ways::get(crate::ways::SAVER);
    if when == 0 {
        return false;
    }
    let mut power = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut power) }.is_err() || power.BatteryFlag & 128 != 0 || power.ACLineStatus != 0 {
        return false;
    }
    match when {
        1 => true,
        2 => power.BatteryLifePercent < 20,
        _ => power.SystemStatusFlag == 1,
    }
}

/// How loud the sound is right now, in parts of a hundred, and whether it is off.
pub fn volume() -> Option<(u32, bool)> {
    if crate::base::demo() {
        return Some((62, false));
    }
    let s = sound()?;
    unsafe { Some(((s.GetMasterVolumeLevelScalar().ok()? * 100.).round() as u32, s.GetMute().is_ok_and(|m| m.as_bool()))) }
}

impl Meter {
    /// On a thread where COM was started.
    pub fn new() -> Meter {
        Meter { before: times(), sound: None, net: unsafe { CoCreateInstance(&NetworkListManager, None, CLSCTX_ALL).ok() }, looked: 0, traffic: (0, 0, 0), slow: (None, 0, [0; 4]) }
    }

    pub fn read(&mut self) -> Now {
        let mut now = Now::default();
        let (idle, all) = times();
        let (was_idle, was_all) = self.before;
        if all > was_all {
            now.processor = (100 - (idle - was_idle) * 100 / (all - was_all)).min(100) as u32;
        }
        self.before = (idle, all);
        let mut memory = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        unsafe {
            if GlobalMemoryStatusEx(&mut memory).is_ok() {
                now.memory = memory.dwMemoryLoad;
                now.memory_used = memory.ullTotalPhys - memory.ullAvailPhys;
            }
            let mut power = SYSTEM_POWER_STATUS::default();
            if GetSystemPowerStatus(&mut power).is_ok() && power.BatteryFlag & 128 == 0 && power.BatteryLifePercent <= 100 {
                now.battery = Some(power.BatteryLifePercent as u32);
                now.charging = power.ACLineStatus == 1;
                now.battery_left = (power.BatteryLifeTime != u32::MAX).then_some(power.BatteryLifeTime);
            }
            // Headphones plugged in become another device, so it is looked up afresh now and then.
            if self.sound.is_none() || self.looked % 10 == 0 {
                self.sound = sound();
            }
            // The slower things only when the bar shows them, and not every second.
            let wanted = WANTED.load(std::sync::atomic::Ordering::Relaxed);
            if wanted & PING != 0 && self.looked % 20 == 1 {
                self.slow.0 = ping();
            }
            if wanted & BIN != 0 && self.looked % 5 == 1 {
                self.slow.1 = bin();
            }
            if wanted & ADDRESS != 0 && self.looked % 20 == 1 {
                self.slow.2 = address();
            }
            (now.ping, now.bin, now.address) = (if wanted & PING != 0 { self.slow.0 } else { None }, self.slow.1, self.slow.2);
            self.looked += 1;
            if let Some(s) = &self.sound {
                now.volume = s.GetMasterVolumeLevelScalar().ok().map(|v| (v * 100.).round() as u32);
                now.muted = s.GetMute().is_ok_and(|m| m.as_bool());
            }
            let mut free = 0u64;
            let drive = std::env::var("SystemDrive").unwrap_or("C:".into()) + "\\";
            if windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(&windows::core::HSTRING::from(drive), Some(&mut free), None, None).is_ok() {
                now.disk_free = free;
            }
            let (down, up, cable, wifi) = traffic();
            (now.cable, now.wifi) = (cable, wifi);
            let at = GetTickCount64();
            let (was_down, was_up, was_at) = self.traffic;
            if was_at != 0 && at > was_at + 500 {
                now.down = down.saturating_sub(was_down) * 1000 / (at - was_at);
                now.up = up.saturating_sub(was_up) * 1000 / (at - was_at);
                self.traffic = (down, up, at);
            } else if was_at == 0 {
                self.traffic = (down, up, at);
            }
            now.online = self.net.as_ref().and_then(|n| n.IsConnectedToInternet().ok()).is_some_and(|c| c.as_bool());
        }
        if crate::base::demo() {
            (now.volume, now.muted, now.online, now.wifi, now.cable) = (Some(62), false, true, true, false);
        }
        now
    }

    /// Louder or quieter by so many parts of a hundred.
    pub fn turn(&mut self, by: i32) {
        if let Some(s) = self.sound.as_ref().or(sound().as_ref()) {
            unsafe {
                let now = s.GetMasterVolumeLevelScalar().unwrap_or(0.);
                _ = s.SetMasterVolumeLevelScalar((now + by as f32 / 100.).clamp(0., 1.), std::ptr::null());
            }
        }
    }

    pub fn mute(&mut self) {
        if let Some(s) = self.sound.as_ref().or(sound().as_ref()) {
            unsafe {
                let muted = s.GetMute().is_ok_and(|m| m.as_bool());
                _ = s.SetMute(!muted, std::ptr::null());
            }
        }
    }
}

impl Default for Meter {
    fn default() -> Self {
        Meter::new()
    }
}

/// How the main screen is set now: width, height, pictures a second.
pub fn mode() -> Option<(u32, u32, u32)> {
    use windows::Win32::Graphics::Gdi::*;
    let mut now = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
    unsafe { EnumDisplaySettingsW(None, ENUM_CURRENT_SETTINGS, &mut now).as_bool() }.then_some((now.dmPelsWidth, now.dmPelsHeight, now.dmDisplayFrequency))
}

/// Every way the main screen can be set, each once, the biggest first.
pub fn modes() -> Vec<(u32, u32, u32)> {
    use windows::Win32::Graphics::Gdi::*;
    let mut all = Vec::new();
    let mut n = 0;
    loop {
        let mut one = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
        if !unsafe { EnumDisplaySettingsW(None, ENUM_DISPLAY_SETTINGS_MODE(n), &mut one) }.as_bool() {
            break;
        }
        let mode = (one.dmPelsWidth, one.dmPelsHeight, one.dmDisplayFrequency);
        if one.dmBitsPerPel == 32 && one.dmPelsWidth >= 1024 && one.dmPelsHeight >= 720 && !all.contains(&mode) {
            all.push(mode);
        }
        n += 1;
    }
    all.sort_by(|a, b| b.cmp(a));
    all
}

/// Sets the main screen. Without `keep` it holds only until `mode_back` or the next start of Windows: a way that
/// shows nothing can so be left again without seeing anything.
pub fn set_mode(mode: (u32, u32, u32), keep: bool) -> bool {
    use windows::Win32::Graphics::Gdi::*;
    let mut now = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
    unsafe {
        if !EnumDisplaySettingsW(None, ENUM_CURRENT_SETTINGS, &mut now).as_bool() {
            return false;
        }
        (now.dmPelsWidth, now.dmPelsHeight, now.dmDisplayFrequency) = mode;
        now.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYFREQUENCY;
        ChangeDisplaySettingsW(Some(&now), if keep { CDS_UPDATEREGISTRY } else { CDS_TYPE(0) }) == DISP_CHANGE_SUCCESSFUL
    }
}

/// The main screen goes back to the way that was kept last.
pub fn mode_back() {
    use windows::Win32::Graphics::Gdi::*;
    unsafe { _ = ChangeDisplaySettingsW(None, CDS_TYPE(0)) };
}

/// After how many seconds without anyone at the PC the screen goes dark (0) or the PC goes to sleep (1), with the
/// power it runs on now, cable or battery. 0 seconds: never. With `set`, changes it. None: Windows does not say.
pub fn rest(which: usize, set: Option<u32>) -> Option<u32> {
    use windows::core::GUID;
    let (group, value) = if which == 0 {
        (GUID::from_u128(0x7516b95f_f776_4464_8c53_06167f40cc99), GUID::from_u128(0x3c0bc021_c8a8_4e07_a973_6b14cbcb2b7e))
    } else {
        (GUID::from_u128(0x238c9fa8_0aad_41ed_83f4_97be242c8f20), GUID::from_u128(0x29f6c1db_86da_48c5_9fdb_f2b67b1f44da))
    };
    unsafe {
        let mut power = SYSTEM_POWER_STATUS::default();
        let cable = GetSystemPowerStatus(&mut power).is_err() || power.ACLineStatus != 0;
        type Read = unsafe extern "system" fn(isize, *const GUID, *const GUID, *const GUID, *mut u32) -> u32;
        type Write = unsafe extern "system" fn(isize, *const GUID, *const GUID, *const GUID, u32) -> u32;
        let scheme: unsafe extern "system" fn(isize, *mut *mut GUID) -> u32 = std::mem::transmute(call("powrprof.dll", b"PowerGetActiveScheme\0")?);
        let mut plan: *mut GUID = std::ptr::null_mut();
        if scheme(0, &mut plan) != 0 || plan.is_null() {
            return None;
        }
        let mut found = None;
        if let Some(seconds) = set {
            let write: Write = std::mem::transmute(call("powrprof.dll", if cable { b"PowerWriteACValueIndex\0" as &[u8] } else { b"PowerWriteDCValueIndex\0" })?);
            let apply: unsafe extern "system" fn(isize, *const GUID) -> u32 = std::mem::transmute(call("powrprof.dll", b"PowerSetActiveScheme\0")?);
            if write(0, plan, &group, &value, seconds) == 0 {
                apply(0, plan);
            }
        }
        let read: Read = std::mem::transmute(call("powrprof.dll", if cable { b"PowerReadACValueIndex\0" as &[u8] } else { b"PowerReadDCValueIndex\0" })?);
        let mut seconds = 0u32;
        if read(0, plan, &group, &value, &mut seconds) == 0 {
            found = Some(seconds);
        }
        _ = windows::Win32::Foundation::LocalFree(Some(windows::Win32::Foundation::HLOCAL(plan as *mut _)));
        found
    }
}

// ---- the language the keyboard writes

/// How many languages the keyboard can write.
pub fn keyboards() -> usize {
    let mut all = [HKL::default(); 32];
    let n = unsafe { GetKeyboardLayoutList(Some(&mut all)) }.clamp(0, 32) as usize;
    let mut all: Vec<u16> = all[..n].iter().map(|k| k.0 as usize as u16).collect();
    all.sort();
    all.dedup();
    all.len()
}

/// The part of the window in front that is written into, and the keyboard it has now.
fn writing() -> (HWND, HKL) {
    unsafe {
        let front = GetForegroundWindow();
        let mut thread = GetWindowThreadProcessId(front, None);
        let mut about = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        // The field itself can belong to another program than its frame, as in programs from the Store.
        let into = if GetGUIThreadInfo(thread, &mut about).is_ok() && !about.hwndFocus.is_invalid() { about.hwndFocus } else { front };
        if into != front {
            thread = GetWindowThreadProcessId(into, None);
        }
        (into, GetKeyboardLayout(thread))
    }
}

/// The language the keyboard writes in the window in front. While nothing is in front: the last one.
pub fn keyboard() -> u16 {
    static LAST: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(0);
    let now = writing().1.0 as usize as u16;
    if now != 0 {
        LAST.store(now, std::sync::atomic::Ordering::Relaxed);
        return now;
    }
    match LAST.load(std::sync::atomic::Ordering::Relaxed) {
        0 => unsafe { GetKeyboardLayout(0).0 as usize as u16 },
        last => last,
    }
}

/// The letter this key writes in the language the keyboard writes now, in small. None: it writes no letter.
pub fn letter(key: u32) -> Option<char> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{MAPVK_VK_TO_CHAR, MapVirtualKeyExW};
    let said = unsafe { MapVirtualKeyExW(key, MAPVK_VK_TO_CHAR, Some(writing().1)) };
    // The highest bit says that it only waits for the next key.
    char::from_u32(said & 0x7FFF_FFFF).filter(|c| said >> 31 == 0 && c.is_alphabetic()).and_then(|c| c.to_lowercase().next())
}

/// The day a week begins with, as Windows is set: 0 is Sunday, 1 Monday, 6 Saturday.
pub fn week_begins() -> i64 {
    use windows::Win32::Globalization::{GetLocaleInfoEx, LOCALE_IFIRSTDAYOFWEEK};
    let mut says = [0u16; 4];
    // Windows counts from Monday.
    let n = unsafe { GetLocaleInfoEx(windows::core::PCWSTR::null(), LOCALE_IFIRSTDAYOFWEEK, Some(&mut says)) };
    if n > 0 && (0x30..0x37).contains(&says[0]) { (says[0] as i64 - 0x30 + 1) % 7 } else { 0 }
}

/// Its short name, as people know it from the keys: EN, FR, and for Arabic its own letter.
pub fn keyboard_name(language: u16) -> String {
    if language & 0x3FF == 1 {
        return "ع".into();
    }
    let mut name = [0u16; 9];
    let n = unsafe { windows::Win32::Globalization::GetLocaleInfoW(language as u32, windows::Win32::Globalization::LOCALE_SISO639LANGNAME, Some(&mut name)) };
    String::from_utf16_lossy(&name[..(n.max(1) - 1) as usize]).to_uppercase()
}

/// The languages of the keyboard in the order Windows has them: which it is, its short name and its whole name.
pub fn languages() -> Vec<(isize, String, String)> {
    if crate::base::demo() {
        return vec![(1, "EN".into(), "English".into()), (2, "ع".into(), "العربية".into())];
    }
    use windows::Win32::Globalization::*;
    let mut all = [HKL::default(); 32];
    let n = unsafe { GetKeyboardLayoutList(Some(&mut all)) }.clamp(0, 32) as usize;
    let all: Vec<isize> = all[..n].iter().map(|k| k.0 as isize).collect();
    let said = |language: u16, what: u32| {
        let mut name = [0u16; 80];
        let n = unsafe { GetLocaleInfoW(language as u32, what, Some(&mut name)) };
        String::from_utf16_lossy(&name[..(n.max(1) - 1) as usize])
    };
    let same = |a: isize| all.iter().filter(|b| **b & 0x3FF == a & 0x3FF).count() > 1;
    all.iter()
        .map(|&k| {
            let language = k as usize as u16;
            // Two kinds of one language are told apart by their country.
            let mut name = said(language, if same(k) { LOCALE_SNATIVEDISPLAYNAME } else { LOCALE_SNATIVELANGUAGENAME });
            if let Some(first) = name.chars().next() {
                name = first.to_uppercase().collect::<String>() + &name[first.len_utf8()..];
            }
            (k, keyboard_name(language), name)
        })
        .collect()
}

/// The keyboard of the window in front, as `languages` names it.
pub fn keyboard_of_front() -> isize {
    if crate::base::demo() { 1 } else { writing().1.0 as isize }
}

/// The window in front writes with this one from now on.
pub fn use_keyboard(which: isize) {
    if crate::base::demo() {
        return;
    }
    unsafe { _ = PostMessageW(Some(writing().0), WM_INPUTLANGCHANGEREQUEST, WPARAM(0), LPARAM(which)) }
}

/// What a key for the sound does: 0 louder, 1 quieter, 2 off or on again, in steps of two like Windows. Says how loud it
/// is then and whether it is off. None: nothing here makes sound.
pub fn press_sound(what: usize) -> Option<(u32, bool)> {
    if crate::base::demo() {
        static NOW: std::sync::Mutex<(u32, bool)> = std::sync::Mutex::new((62, false));
        let mut now = NOW.lock().unwrap_or_else(|e| e.into_inner());
        *now = match what {
            0 => ((now.0 + 2).min(100), false),
            1 => (now.0.saturating_sub(2), now.1),
            _ => (now.0, !now.1),
        };
        return Some(*now);
    }
    let s = sound()?;
    unsafe {
        let now = (s.GetMasterVolumeLevelScalar().ok()? * 100.).round();
        let off = s.GetMute().is_ok_and(|m| m.as_bool());
        let (to, off) = match what {
            0 => ((now + 2.).min(100.), false),
            1 => ((now - 2.).max(0.), off),
            _ => (now, !off),
        };
        if to != now {
            _ = s.SetMasterVolumeLevelScalar(to / 100., std::ptr::null());
        }
        _ = s.SetMute(off, std::ptr::null());
        Some((to as u32, off))
    }
}

/// The next language, in the window in front. A window that does not listen gets the keys of Windows for it.
pub fn next_keyboard() {
    let mut all = [HKL::default(); 32];
    let n = unsafe { GetKeyboardLayoutList(Some(&mut all)) }.clamp(0, 32) as usize;
    if n < 2 {
        return;
    }
    let (into, now) = writing();
    let next = all[(all[..n].iter().position(|k| *k == now).map_or(0, |i| i + 1)) % n];
    unsafe { _ = PostMessageW(Some(into), WM_INPUTLANGCHANGEREQUEST, WPARAM(0), LPARAM(next.0 as isize)) };
    let now = now.0 as usize;
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(200));
        if writing().1.0 as usize == now {
            crate::switch::keys(&[0x5B, 0x20]);
        }
    });
}

// ---- the virtual desktops of Windows

/// The one in use, counted from 0, and how many there are. Windows keeps both in the registry, 16 bytes for each.
pub fn desktops() -> (usize, usize) {
    const KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\VirtualDesktops";
    let all = crate::base::reg_bytes(KEY, "VirtualDesktopIDs").unwrap_or_default();
    let now = crate::base::reg_bytes(KEY, "CurrentVirtualDesktop").unwrap_or_default();
    let at = all.chunks_exact(16).position(|d| d == now.as_slice()).unwrap_or(0);
    (at, (all.len() / 16).clamp(1, 12))
}

/// Goes there step by step, with the keys of Windows for it, so that Windows slides as it always does.
pub fn go_desktop(now: usize, to: usize) {
    for _ in 0..now.abs_diff(to) {
        crate::switch::keys(&[0x5B, 0x11, if to > now { 0x27 } else { 0x25 }]);
    }
}

/// Whether Windows has its programs dark.
pub fn is_dark() -> bool {
    crate::look::registry(windows::core::w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"), windows::core::w!("AppsUseLightTheme"), 1) == 0
}

/// Windows itself goes dark or light: its programs and its own surfaces, as its settings do it.
pub fn darken(on: bool) {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_DWORD, RegSetKeyValueW};
    use windows::Win32::UI::WindowsAndMessaging::{HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SETTINGCHANGE};
    let light = (!on) as u32;
    for name in ["AppsUseLightTheme", "SystemUsesLightTheme"] {
        unsafe { _ = RegSetKeyValueW(HKEY_CURRENT_USER, windows::core::w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"), &windows::core::HSTRING::from(name), REG_DWORD.0, Some(&light as *const _ as *const _), 4) };
    }
    // Told from a thread of its own: a program that is slow to answer holds nothing up here.
    std::thread::spawn(|| unsafe {
        let what = windows::core::w!("ImmersiveColorSet");
        _ = SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, windows::Win32::Foundation::WPARAM(0), windows::Win32::Foundation::LPARAM(what.0 as isize), SMTO_ABORTIFHUNG, 200, None);
    });
}
