//! Everything a person set, in one file to keep or to take to another PC: an ordinary zip, so that it can be looked
//! into. Only what is named here goes in and comes out again: no lists of what was opened, no notifications, nothing
//! Dockt can make again by itself.
//!
//! What is brought back or thrown away is only written down first (`later`). The next start does it before anything is
//! read, so that no part of a running Dockt can write its old state over it.
use crate::base::*;
use std::io::{Read, Write};

/// The files that go along, and the folders with pictures of one's own.
const FILES: [&str; 30] = [
    "settings.txt", "ways.txt", "pins.txt", "menu.txt", "folders.txt", "order.txt", "plain.txt", "drawn.txt", "sign.img", "own.txt", "layouts.txt", "lines.txt", "cursors.txt", "shortcuts.txt", "panel-order.txt", "desk.txt", "desk-look.txt", "desk-screens.txt",
    "note.txt", "world.txt", "photo.txt", "player.txt", "timer.txt", "todo.txt", "days.txt", "alarms.txt", "docks.txt", "dock-2.txt", "dock-3.txt", "dock-4.txt",
];
const FOLDERS: [&str; 2] = ["icons", "own-cursors"];
/// What belongs to the dock alone.
const DOCK: [&str; 10] = ["ways.txt", "folders.txt", "order.txt", "own.txt", "sign.img", "plain.txt", "docks.txt", "dock-2.txt", "dock-3.txt", "dock-4.txt"];
/// The styles someone made, which all programs of the kit share.
const STYLES: &str = "Kashkool Kit/own.txt";
const LARGEST: usize = 64 << 20;
const MOST: usize = 256 << 20;
/// How many of the backups made by itself are kept.
const KEPT: usize = 5;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Reset {
    Settings,
    Dock,
    All,
}

fn wanted(name: &str) -> bool {
    if name == STYLES || FILES.contains(&name) {
        return true;
    }
    let Some((folder, file)) = name.split_once('/') else { return false };
    // Nothing that could lead out of its folder.
    FOLDERS.contains(&folder) && !file.is_empty() && !file.contains("..") && file.chars().all(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '_' | ' '))
}

// ---------------------------------------------------------------- the zip

struct Entry {
    name: String,
    bytes: Vec<u8>,
}

fn pack(all: &[Entry]) -> Vec<u8> {
    let (mut out, mut list) = (Vec::new(), Vec::new());
    for e in all {
        let mut small = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
        _ = small.write_all(&e.bytes);
        let small = small.finish().unwrap_or_default();
        let mut crc = flate2::Crc::new();
        crc.update(&e.bytes);
        // Version 2.0, names in UTF-8, deflated, 1 January 2026.
        let mut head = Vec::new();
        for v in [20u16, 0x800, 8, 0, 0x5C21] {
            head.extend(v.to_le_bytes());
        }
        for v in [crc.sum(), small.len() as u32, e.bytes.len() as u32] {
            head.extend(v.to_le_bytes());
        }
        head.extend((e.name.len() as u16).to_le_bytes());
        head.extend(0u16.to_le_bytes());
        let at = out.len() as u32;
        out.extend(0x0403_4B50u32.to_le_bytes());
        out.extend(&head);
        out.extend(e.name.as_bytes());
        out.extend(small);
        list.extend(0x0201_4B50u32.to_le_bytes());
        list.extend(20u16.to_le_bytes());
        list.extend(&head);
        list.extend([0u8; 10]);
        list.extend(at.to_le_bytes());
        list.extend(e.name.as_bytes());
    }
    let (at, long, count) = (out.len() as u32, list.len() as u32, all.len() as u16);
    out.extend(list);
    out.extend(0x0605_4B50u32.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend(count.to_le_bytes());
    out.extend(count.to_le_bytes());
    out.extend(long.to_le_bytes());
    out.extend(at.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out
}

/// What is in a zip and wanted here. None: it is none, or broken; then nothing of it is used.
fn unpack(zip: &[u8]) -> Option<Vec<Entry>> {
    let two = |at: usize| Some(u16::from_le_bytes(zip.get(at..at.checked_add(2)?)?.try_into().ok()?) as usize);
    let four = |at: usize| Some(u32::from_le_bytes(zip.get(at..at.checked_add(4)?)?.try_into().ok()?) as usize);
    let end = (0..=zip.len().checked_sub(22)?).rev().take(66_000).find(|&at| four(at) == Some(0x0605_4B50))?;
    let (count, mut at) = (two(end + 10)?, four(end + 16)?);
    let (mut out, mut whole) = (Vec::new(), 0);
    for _ in 0..count {
        if four(at)? != 0x0201_4B50 {
            return None;
        }
        let (way, sum, small, large) = (two(at + 10)?, four(at + 16)?, four(at + 20)?, four(at + 24)?);
        let (named, more, words, from) = (two(at + 28)?, two(at + 30)?, two(at + 32)?, four(at + 42)?);
        let name = String::from_utf8_lossy(zip.get(at + 46..at + 46 + named)?).replace('\\', "/");
        at += 46 + named + more + words;
        if !wanted(&name) {
            continue;
        }
        whole += large;
        if large > LARGEST || whole > MOST || four(from)? != 0x0403_4B50 {
            return None;
        }
        let begin = from + 30 + two(from + 26)? + two(from + 28)?;
        let packed = zip.get(begin..begin.checked_add(small)?)?;
        let mut bytes = Vec::new();
        match way {
            0 => bytes.extend(packed),
            8 => _ = flate2::read::DeflateDecoder::new(packed).take(large as u64 + 1).read_to_end(&mut bytes).ok()?,
            _ => return None,
        }
        let mut crc = flate2::Crc::new();
        crc.update(&bytes);
        if bytes.len() != large || crc.sum() as usize != sum {
            return None;
        }
        out.push(Entry { name, bytes });
    }
    // Every backup holds the settings: without them it is some other zip.
    out.iter().any(|e| e.name == "settings.txt").then_some(out)
}

// ---------------------------------------------------------------- to and from the folder

fn all_of(home: &str) -> Vec<Entry> {
    let mut names: Vec<String> = FILES.iter().map(|f| f.to_string()).collect();
    for folder in FOLDERS {
        let mut inside: Vec<String> = std::fs::read_dir(join(home, folder)).into_iter().flatten().flatten().map(|f| format!("{folder}/{}", f.file_name().to_string_lossy())).filter(|n| wanted(n)).collect();
        inside.sort();
        names.extend(inside);
    }
    let mut out: Vec<Entry> = names.into_iter().filter_map(|name| Some(Entry { bytes: crate::base::bytes_in(join(home, &name.replace('/', "\\"))).ok().filter(|b| b.len() <= LARGEST)?, name })).collect();
    if let Some(bytes) = crate::kit::own_file().and_then(|f| std::fs::read(f).ok()).filter(|b| !b.is_empty()) {
        out.push(Entry { name: STYLES.into(), bytes });
    }
    out
}

/// Writes everything into this file.
pub fn save(to: &str) -> bool {
    let all = all_of(&crate::settings::folder());
    all.iter().any(|e| e.name == "settings.txt") && std::fs::write(to, pack(&all)).is_ok()
}

fn today() -> String {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!("{}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay)
}

/// The name a new backup is offered with.
pub fn name() -> String {
    format!("Dockt backup {}.zip", today())
}

fn own_backups() -> String {
    join(&crate::settings::folder(), "backups")
}

/// The backups Dockt made by itself before something was brought back or reset, the newest first.
pub fn made() -> Vec<(String, String)> {
    let mut all: Vec<String> = std::fs::read_dir(own_backups()).into_iter().flatten().flatten().map(|f| f.file_name().to_string_lossy().into_owned()).filter(|n| n.ends_with(".zip")).collect();
    all.sort_by(|a, b| b.cmp(a));
    all.into_iter().map(|n| (join(&own_backups(), &n), n.trim_end_matches(".zip").to_string())).collect()
}

fn save_first() -> bool {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    _ = std::fs::create_dir_all(own_backups());
    let ok = save(&join(&own_backups(), &format!("{} {:02}.{:02}.{:02}.zip", today(), t.wHour, t.wMinute, t.wSecond)));
    for (old, _) in made().into_iter().skip(KEPT) {
        _ = std::fs::remove_file(old);
    }
    ok
}

fn later() -> String {
    join(&crate::settings::folder(), "bring-back.zip")
}

fn reset_later() -> String {
    join(&crate::settings::folder(), "reset.txt")
}

/// This file is to be brought back at the next start. False: it is no backup of Dockt, and nothing was changed.
pub fn bring(from: &str) -> bool {
    if std::fs::metadata(from).map_or(true, |m| m.len() as usize > MOST) {
        return false;
    }
    let Ok(bytes) = crate::base::bytes_in(from) else { return false };
    unpack(&bytes).is_some() && save_first() && std::fs::write(later(), bytes).is_ok()
}

/// Back to how it was at first, at the next start. What there is now is kept as a backup before.
pub fn reset(which: Reset) -> bool {
    save_first() && std::fs::write(reset_later(), format!("{which:?}")).is_ok()
}

/// Before anything is read: does what was asked for.
pub fn begin() {
    let home = crate::settings::folder();
    if let Ok(which) = crate::base::words_in(reset_later()) {
        _ = std::fs::remove_file(reset_later());
        clear(&home, match which.trim() { "Settings" => Reset::Settings, "Dock" => Reset::Dock, "All" => Reset::All, _ => return });
    }
    if let Ok(zip) = crate::base::bytes_in(later()) {
        _ = std::fs::remove_file(later());
        if let Some(all) = unpack(&zip) {
            put(&home, &all);
        }
    }
}

/// What the backup does not have was not there when it was made: it goes too, so that all is as it was then.
fn put(home: &str, all: &[Entry]) {
    clear(home, Reset::All);
    for e in all {
        if e.name == STYLES {
            styles(&String::from_utf8_lossy(&e.bytes));
            continue;
        }
        let to = join(home, &e.name.replace('/', "\\"));
        if let Some((folder, _)) = e.name.split_once('/') {
            _ = std::fs::create_dir_all(join(home, folder));
        }
        _ = std::fs::write(to, &e.bytes);
    }
}

/// Styles that are not there yet come back; one of the same name that is there stays, since other programs wear it.
fn styles(text: &str) {
    let there = crate::kit::saved();
    for made in text.lines().filter_map(crate::kit::Made::read).filter(|m| !m.name.is_empty()) {
        if !there.iter().any(|t| t.name == made.name) {
            crate::kit::save(&made);
        }
    }
}

fn clear(home: &str, which: Reset) {
    let gone = |names: &[&str]| names.iter().for_each(|f| _ = std::fs::remove_file(join(home, f)));
    let settings = join(home, "settings.txt");
    let lines = |keep: fn(&str) -> bool| {
        let text = crate::base::words_in(&settings).unwrap_or_default();
        _ = std::fs::write(&settings, text.lines().filter(|l| keep(l)).map(|l| format!("{l}\r\n")).collect::<String>());
    };
    // What it was at the last start is not what is wanted back when little or nothing is left in the settings.
    gone(&["settings-before.txt"]);
    match which {
        // The language is no matter of taste: who set it could not read the settings without it.
        Reset::Settings => {
            lines(|l| l.starts_with("language=") || l.starts_with("replace=") || l.starts_with("dock="));
            gone(&["ways.txt", "shortcuts.txt", "panel-order.txt", "lines.txt"]);
        }
        Reset::Dock => {
            lines(|l| !l.starts_with("dock_") && !l.starts_with("pack=") && !l.starts_with("fit="));
            gone(&DOCK);
            _ = std::fs::remove_dir_all(join(home, "icons"));
        }
        Reset::All => {
            gone(&FILES);
            FOLDERS.iter().for_each(|f| _ = std::fs::remove_dir_all(join(home, f)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(name: &str, bytes: &[u8]) -> Entry {
        Entry { name: name.into(), bytes: bytes.into() }
    }

    #[test]
    fn a_zip_holds_what_went_in() {
        let big: Vec<u8> = (0..200_000u32).map(|n| (n.wrapping_mul(n) >> 7) as u8).collect();
        let zip = pack(&[e("settings.txt", b"look=mac\r\n"), e("icons/00ff.img", &big), e("note.txt", "قهوة".as_bytes()), e("usage.txt", b"private"), e("../x.txt", b"out")]);
        let back = unpack(&zip).unwrap();
        assert_eq!(back.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["settings.txt", "icons/00ff.img", "note.txt"]);
        assert_eq!((back[0].bytes.as_slice(), back[1].bytes.len(), back[2].bytes.as_slice()), (&b"look=mac\r\n"[..], big.len(), "قهوة".as_bytes()));
    }

    #[test]
    fn a_broken_zip_changes_nothing() {
        let zip = pack(&[e("settings.txt", &[7; 900])]);
        for cut in 0..zip.len() {
            assert!(unpack(&zip[..cut]).is_none(), "cut at {cut}");
        }
        for at in 0..zip.len() {
            let mut bad = zip.clone();
            bad[at] ^= 0x55;
            _ = unpack(&bad); // never a panic
        }
        assert!(unpack(b"").is_none() && unpack(&[0; 100]).is_none());
        assert!(unpack(&pack(&[e("note.txt", b"x")])).is_none(), "no settings, no backup");
    }

    #[test]
    fn only_what_is_named_goes_in() {
        assert!(wanted("settings.txt") && wanted("icons/00ff.img") && wanted("own-cursors/a b.cur"));
        for bad in ["usage.txt", "notes.txt", "icons/", "icons/..", "icons/../x", "icons/a/b", "c:/x", "/settings.txt", "sites/x"] {
            assert!(!wanted(bad), "{bad}");
        }
    }

    #[test]
    fn brought_back_and_reset() {
        let home = join(&std::env::temp_dir().to_string_lossy(), &format!("dockt-backup-{}", std::process::id()));
        _ = std::fs::create_dir_all(join(&home, "icons"));
        let there = |f: &str| crate::base::words_in(join(&home, f)).ok();
        for (f, t) in [("settings.txt", "language=ar\r\ndock_size=60\r\nlook=mac\r\n"), ("pins.txt", "a"), ("ways.txt", "w"), ("usage.txt", "mine"), ("icons\\1.img", "p")] {
            _ = std::fs::write(join(&home, f), t);
        }
        clear(&home, Reset::Dock);
        assert_eq!(there("settings.txt").unwrap(), "language=ar\r\nlook=mac\r\n");
        assert!(there("ways.txt").is_none() && there("icons\\1.img").is_none() && there("pins.txt").is_some());
        clear(&home, Reset::Settings);
        assert_eq!(there("settings.txt").unwrap(), "language=ar\r\n");
        put(&home, &[e("settings.txt", b"new"), e("icons/2.img", b"q")]);
        assert_eq!((there("settings.txt").unwrap().as_str(), there("icons\\2.img").unwrap().as_str()), ("new", "q"));
        assert!(there("pins.txt").is_none() && there("usage.txt").unwrap() == "mine");
        _ = std::fs::remove_dir_all(&home);
    }
}
