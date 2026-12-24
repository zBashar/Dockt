//! What the small meters show: processor, memory, battery, sound and whether the PC is online.
use windows::Win32::Foundation::FILETIME;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::*;
use windows::Win32::Networking::NetworkListManager::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Power::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::GetSystemTimes;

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
}

/// Reads the PC every time it is asked. The processor's share is counted since the time before.
pub struct Meter {
    before: (u64, u64),
    sound: Option<IAudioEndpointVolume>,
    net: Option<INetworkListManager>,
    looked: u32,
}

fn whole(t: FILETIME) -> u64 {
    (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64
}

fn times() -> (u64, u64) {
    let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
    unsafe { _ = GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }
    (whole(idle), whole(kernel) + whole(user))
}

fn sound() -> Option<IAudioEndpointVolume> {
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        devices.GetDefaultAudioEndpoint(eRender, eMultimedia).ok()?.Activate(CLSCTX_ALL, None).ok()
    }
}

impl Meter {
    /// On a thread where COM was started.
    pub fn new() -> Meter {
        Meter { before: times(), sound: None, net: unsafe { CoCreateInstance(&NetworkListManager, None, CLSCTX_ALL).ok() }, looked: 0 }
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
            }
            let mut power = SYSTEM_POWER_STATUS::default();
            if GetSystemPowerStatus(&mut power).is_ok() && power.BatteryFlag & 128 == 0 && power.BatteryLifePercent <= 100 {
                now.battery = Some(power.BatteryLifePercent as u32);
                now.charging = power.ACLineStatus == 1;
            }
            // Headphones plugged in become another device, so it is looked up afresh now and then.
            if self.sound.is_none() || self.looked % 10 == 0 {
                self.sound = sound();
            }
            self.looked += 1;
            if let Some(s) = &self.sound {
                now.volume = s.GetMasterVolumeLevelScalar().ok().map(|v| (v * 100.).round() as u32);
                now.muted = s.GetMute().is_ok_and(|m| m.as_bool());
            }
            now.online = self.net.as_ref().and_then(|n| n.IsConnectedToInternet().ok()).is_some_and(|c| c.as_bool());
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
