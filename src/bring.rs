//! Brings over what is pinned in Windows: the Start menu's pins come into the menu of Dockt, in the same order.
//! Windows itself is asked for the list (its own "Export-StartLayout"), so nothing of it is read behind its back.

use crate::base::*;
use std::os::windows::process::CommandExt;

/// The values of one name in the list Windows wrote, in their order, with what kind each is.
fn named(text: &str) -> Vec<(u8, String)> {
    let mut found = Vec::new();
    for (kind, name) in [(0u8, "\"packagedAppId\""), (0, "\"desktopAppId\""), (1, "\"desktopAppLink\"")] {
        let mut from = 0;
        while let Some(at) = text[from..].find(name) {
            let start = from + at + name.len();
            from = start;
            let Some(open) = text[start..].find('"') else { break };
            let rest = &text[start + open + 1..];
            let mut value = String::new();
            let mut letters = rest.chars();
            while let Some(c) = letters.next() {
                match c {
                    '"' => break,
                    '\\' => value.extend(letters.next()),
                    c => value.push(c),
                }
            }
            found.push((start, kind, value));
        }
    }
    found.sort_by_key(|f| f.0);
    found.into_iter().map(|f| (f.1, f.2)).collect()
}

/// A path with names like %APPDATA% in it, written out.
fn whole(path: &str) -> String {
    let mut out = String::new();
    let mut parts = path.split('%');
    out += parts.next().unwrap_or_default();
    while let Some(name) = parts.next() {
        match (std::env::var(name), parts.next()) {
            (Ok(value), Some(after)) => out = out + &value + after,
            (_, Some(after)) => out = out + "%" + name + "%" + after,
            (_, None) => out = out + "%" + name,
        }
    }
    out
}

/// What is pinned to the Start menu of Windows, as the menu of Dockt keeps its pins. Takes a few seconds.
pub fn start_pins() -> Vec<String> {
    let file = join(&std::env::temp_dir().to_string_lossy(), "dockt-start.json");
    _ = std::fs::remove_file(&file);
    _ = std::process::Command::new("powershell").args(["-NoProfile", "-NonInteractive", "-Command", "Export-StartLayout", "-Path", &format!("'{file}'")]).current_dir(std::env::temp_dir()).creation_flags(0x0800_4000).status();
    let bytes = std::fs::read(&file).unwrap_or_default();
    _ = std::fs::remove_file(&file);
    // Windows writes it with two bytes a letter or with one, as it likes.
    let text = if bytes.starts_with(&[0xFF, 0xFE]) { String::from_utf16_lossy(&bytes[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()) } else { String::from_utf8_lossy(&bytes).into_owned() };
    let all = crate::find::programs();
    let mut pins = Vec::new();
    for (kind, value) in named(&text) {
        let pin = if kind == 0 {
            all.iter().find(|p| p.id.eq_ignore_ascii_case(&value)).map(|p| format!("shell:AppsFolder\\{}", p.id))
        } else {
            let path = whole(&value);
            let name = path.rsplit('\\').next().unwrap_or_default().trim_end_matches(".lnk").to_lowercase();
            match all.iter().find(|p| p.lower == name) {
                Some(p) => Some(format!("shell:AppsFolder\\{}", p.id)),
                None => std::path::Path::new(&path).exists().then_some(path),
            }
        };
        if let Some(pin) = pin && !pins.iter().any(|p: &String| p.eq_ignore_ascii_case(&pin)) {
            pins.push(pin);
        }
    }
    pins
}

/// Adds the Start menu's pins to the menu's own, the ones of Windows first, and none twice. Says how many came.
pub fn bring() -> usize {
    let file = join(&crate::settings::folder(), "menu.txt");
    let mut all = start_pins();
    // Read only now: asking Windows took seconds, and a pin may have been set meanwhile.
    let own: Vec<String> = std::fs::read_to_string(&file).unwrap_or_default().lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect();
    let came = all.iter().filter(|p| !own.iter().any(|o| o.eq_ignore_ascii_case(p))).count();
    for pin in own {
        if !all.iter().any(|p| p.eq_ignore_ascii_case(&pin)) {
            all.push(pin);
        }
    }
    if came > 0 {
        _ = std::fs::write(&file, all.join("\r\n"));
    }
    _ = std::fs::write(join(&crate::settings::folder(), "brought.txt"), format!("{came}\r\n"));
    came
}

/// The first time Dockt runs on a PC, the pins come by themselves.
pub fn first() {
    if !std::path::Path::new(&join(&crate::settings::folder(), "brought.txt")).exists() {
        std::thread::spawn(|| {
            // Not in the first moments, when the bar itself is busy coming up.
            std::thread::sleep(std::time::Duration::from_secs(20));
            let _com = Com::start();
            bring();
        });
    }
}
