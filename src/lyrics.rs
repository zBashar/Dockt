//! The words of the song that plays, line by line in time with it, from LRCLIB (lrclib.net), which asks for no account
//! and no key. Only the song's name and the singer's go out, and only while the switch for it is on.
use crate::base::*;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

pub static ON: AtomicBool = AtomicBool::new(true);
/// The song the lines belong to, and each line with the thousandth of a second it starts at.
static LINES: Mutex<(String, Vec<(u64, String)>)> = Mutex::new((String::new(), Vec::new()));

fn escaped(text: &str) -> String {
    text.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// The text after `"name":"` up to its closing mark, with what JSON writes in a roundabout way put straight.
fn field(json: &str, name: &str) -> Option<String> {
    let key = format!("\"{name}\":\"");
    let mut rest = json[json.find(&key)? + key.len()..].chars();
    let mut units: Vec<u16> = Vec::new();
    let push = |units: &mut Vec<u16>, c: char| units.extend(c.encode_utf16(&mut [0; 2]).iter());
    while let Some(c) = rest.next() {
        match c {
            '"' => break,
            '\\' => match rest.next()? {
                'n' => push(&mut units, '\n'),
                't' => push(&mut units, ' '),
                'r' => {}
                'u' => {
                    let code: String = rest.by_ref().take(4).collect();
                    units.push(u16::from_str_radix(&code, 16).ok()?);
                }
                other => push(&mut units, other),
            },
            c => push(&mut units, c),
        }
    }
    Some(String::from_utf16_lossy(&units))
}

/// "[01:23.45] words" on each line.
fn timed(text: &str) -> Vec<(u64, String)> {
    let mut lines = Vec::new();
    for line in text.lines() {
        let Some((stamp, words)) = line.strip_prefix('[').and_then(|l| l.split_once(']')) else { continue };
        let Some((minutes, seconds)) = stamp.split_once(':') else { continue };
        let (Ok(minutes), Ok(seconds)) = (minutes.parse::<u64>(), seconds.parse::<f64>()) else { continue };
        lines.push((minutes * 60_000 + (seconds * 1000.) as u64, words.trim().to_string()));
    }
    lines
}

pub fn read(artist: &str, title: &str) -> Vec<(u64, String)> {
    let places = [
        format!("https://lrclib.net/api/get?artist_name={}&track_name={}", escaped(artist), escaped(title)),
        format!("https://lrclib.net/api/search?artist_name={}&track_name={}", escaped(artist), escaped(title)),
    ];
    for place in places {
        let Some(answer) = crate::update::fetch(&place, 1 << 20) else { continue };
        if let Some(words) = field(&String::from_utf8_lossy(&answer), "syncedLyrics") {
            let lines = timed(&words);
            if !lines.is_empty() {
                return lines;
            }
        }
    }
    Vec::new()
}

/// Called when another song starts. The lines come in a moment later, away from whoever asked.
pub fn song(artist: &str, title: &str) {
    let name = format!("{title}\n{artist}");
    let Ok(mut lines) = LINES.lock() else { return };
    if lines.0 == name {
        return;
    }
    *lines = (name.clone(), Vec::new());
    if !ON.load(Ordering::Relaxed) || artist.is_empty() || title.is_empty() {
        return;
    }
    let (artist, title) = (artist.to_string(), title.to_string());
    std::thread::spawn(move || {
        let found = read(&artist, &title);
        if let Ok(mut lines) = LINES.lock()
            && lines.0 == name
        {
            lines.1 = found;
        }
    });
}

/// The line that is sung at this thousandth of a second. None: no words are known for the song.
pub fn line(at: u64) -> Option<String> {
    if !ON.load(Ordering::Relaxed) {
        return None;
    }
    let lines = LINES.lock().ok()?;
    if lines.1.is_empty() {
        return None;
    }
    Some(lines.1.iter().take_while(|l| l.0 <= at + 200).last().map_or(String::new(), |l| l.1.clone()))
}

/// For the tests: asks for one song and writes down how many lines came, never the words themselves.
pub fn try_out(artist: &str, title: &str) {
    let lines = read(artist, title);
    let last = lines.last().map_or(0, |l| l.0 / 1000);
    _ = std::fs::write(join(&crate::settings::folder(), "lyrics.txt"), format!("lines {} until second {}", lines.len(), last));
}
