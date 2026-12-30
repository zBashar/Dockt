//! How full the batteries of mice, keyboards, headphones and the like are, as far as Windows knows. It keeps that with
//! the devices themselves, where its own page for Bluetooth reads it too.
use crate::base::*;
use std::sync::Mutex;
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::Properties::*;
use windows::Win32::Foundation::DEVPROPKEY;
use windows::core::{GUID, PCWSTR};

#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    pub name: String,
    pub part: u32,
}

static KNOWN: Mutex<(u64, Vec<Cell>)> = Mutex::new((0, Vec::new()));

/// What was read last. Reads again on a thread of its own once that is a minute old.
pub fn known() -> Vec<Cell> {
    if demo() {
        return [("Headphones", 82), ("Mouse", 46), ("Keyboard", 12)].iter().map(|c| Cell { name: c.0.into(), part: c.1 }).collect();
    }
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    if known.0 == 0 || ticks().saturating_sub(known.0) > 60_000 {
        known.0 = ticks();
        std::thread::spawn(|| {
            let found = read();
            KNOWN.lock().unwrap_or_else(|e| e.into_inner()).1 = found;
        });
    }
    known.1.clone()
}

/// One property of a device, as its bytes.
fn property(device: u32, key: &DEVPROPKEY) -> Option<Vec<u8>> {
    let (mut kind, mut size, mut bytes) = (DEVPROPTYPE(0), 512u32, vec![0u8; 512]);
    let got = unsafe { CM_Get_DevNode_PropertyW(device, key, &mut kind, Some(bytes.as_mut_ptr()), &mut size, 0) };
    (got == CR_SUCCESS).then(|| {
        bytes.truncate(size as usize);
        bytes
    })
}

fn said(bytes: Vec<u8>) -> String {
    let units: Vec<u16> = bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    text(&units)
}

fn read() -> Vec<Cell> {
    const BATTERY: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x104EA319_6EE2_4701_BD47_8DDBF425BBE5), pid: 2 };
    const JOINED: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x83DA6326_97A6_4088_9453_A1923F573B29), pid: 15 };
    const NAME: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0xA45C254E_DF1C_4EFD_8020_67D146A850E0), pid: 14 };
    let mut found: Vec<Cell> = Vec::new();
    unsafe {
        for from in ["BTHENUM", "BTHLE", "BTHLEDEVICE", "HID"] {
            let from = h(from);
            let flags = CM_GETIDLIST_FILTER_ENUMERATOR | CM_GETIDLIST_FILTER_PRESENT;
            let mut len = 0u32;
            if CM_Get_Device_ID_List_SizeW(&mut len, &from, flags) != CR_SUCCESS || len < 2 {
                continue;
            }
            let mut all = vec![0u16; len as usize];
            if CM_Get_Device_ID_ListW(&from, &mut all, flags) != CR_SUCCESS {
                continue;
            }
            for id in all.split(|u| *u == 0).filter(|i| !i.is_empty()) {
                let id: Vec<u16> = id.iter().copied().chain([0]).collect();
                let mut device = 0u32;
                if CM_Locate_DevNodeW(&mut device, PCWSTR(id.as_ptr()), CM_LOCATE_DEVNODE_NORMAL) != CR_SUCCESS {
                    continue;
                }
                let Some(part) = property(device, &BATTERY).and_then(|b| b.first().copied()).filter(|p| *p <= 100) else { continue };
                // One that is paired but away keeps its last figure: that is no news.
                if property(device, &JOINED).is_some_and(|j| j.first() == Some(&0)) {
                    continue;
                }
                let name = property(device, &NAME).map(said).unwrap_or_default();
                // Headphones say it through the part of them that takes calls.
                let name = name.trim_end_matches(" Hands-Free AG").trim_end_matches(" Hands-Free").trim().to_string();
                if !name.is_empty() && !found.iter().any(|f| f.name == name) {
                    found.push(Cell { name, part: part as u32 });
                }
            }
        }
    }
    found
}
