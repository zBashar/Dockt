//! Time at the screen, by program and by day. Kept in `usage.txt` on this PC and nowhere else: one line a day and
//! program, "2026-12-27<tab>path<tab>minutes". Eight days are kept.
use crate::base::*;
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

fn file() -> String {
    join(&crate::settings::folder(), "usage.txt")
}

/// A day as it is written, `back` days before today.
pub fn day(back: i64) -> String {
    let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    // Days since a fixed start, and back again: so that a month's end needs no table here.
    let (y, m, d) = (now.wYear as i64, now.wMonth as i64, now.wDay as i64);
    let (y2, m2) = if m <= 2 { (y - 1, m + 12) } else { (y, m) };
    let days = 365 * y2 + y2 / 4 - y2 / 100 + y2 / 400 + (153 * (m2 - 3) + 2) / 5 + d - 1 - back;
    let y = (10000 * days + 14780) / 3652425;
    let mut left = days - (365 * y + y / 4 - y / 100 + y / 400);
    let y = if left < 0 { left = days - (365 * (y - 1) + (y - 1) / 4 - (y - 1) / 100 + (y - 1) / 400); y - 1 } else { y };
    let mi = (100 * left + 52) / 3060;
    let (month, year, dom) = ((mi + 2) % 12 + 1, y + (mi + 2) / 12, left - (mi * 306 + 5) / 10 + 1);
    format!("{year}-{month:02}-{dom:02}")
}

fn read() -> Vec<(String, String, u32)> {
    crate::base::words_in(file()).unwrap_or_default().lines().filter_map(|l| {
        let mut parts = l.split('\t');
        Some((parts.next()?.to_string(), parts.next()?.to_string(), parts.next()?.trim().parse().ok()?))
    }).collect()
}

/// The minutes at the screen in each hour of today, in `hours.txt`: the day, then 24 numbers.
pub fn hours() -> [u32; 24] {
    // The open board asks at every picture: once in a few seconds is enough for the disk.
    static LAST: std::sync::Mutex<(u64, [u32; 24])> = std::sync::Mutex::new((0, [0; 24]));
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let now = crate::base::ticks();
    if last.0 == 0 || now.saturating_sub(last.0) > 3000 {
        *last = (now.max(1), hours_read());
    }
    last.1
}

fn hours_read() -> [u32; 24] {
    let mut out = [0; 24];
    let text = crate::base::words_in(join(&crate::settings::folder(), "hours.txt")).unwrap_or_default();
    let mut words = text.split_whitespace();
    if words.next() == Some(day(0).as_str()) {
        for (slot, word) in out.iter_mut().zip(words) {
            *slot = word.parse::<u32>().unwrap_or(0).min(60);
        }
    }
    out
}

/// One more minute for the program in front.
pub fn note() {
    let mut hours = hours_read();
    let hour = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() }.wHour as usize % 24;
    hours[hour] = (hours[hour] + 1).min(60);
    _ = crate::base::keep(join(&crate::settings::folder(), "hours.txt"), format!("{} {}", day(0), hours.map(|h| h.to_string()).join(" ")));
    let path = crate::tasks::program_of(unsafe { GetForegroundWindow() });
    if path.is_empty() {
        return;
    }
    let today = day(0);
    let oldest = day(7);
    let mut all = read();
    all.retain(|l| l.0 >= oldest);
    match all.iter_mut().find(|l| l.0 == today && l.1.eq_ignore_ascii_case(&path)) {
        Some(line) => line.2 += 1,
        None => all.push((today, path, 1)),
    }
    let out: String = all.iter().map(|l| format!("{}\t{}\t{}\r\n", l.0, l.1, l.2)).collect();
    _ = crate::base::keep(file(), out);
}

/// The name a program is shown under: its file's name without the ending, with a capital.
pub fn name(path: &str) -> String {
    if path.contains('\\') {
        return crate::tasks::known_as(path);
    }
    let stem = path.rsplit(['\\', '/']).next().unwrap_or(path);
    let stem = stem.rsplit_once('.').map_or(stem, |s| s.0);
    let mut letters = stem.chars();
    letters.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + letters.as_str())
}

/// Today's programs with their minutes, most first.
pub fn today() -> Vec<(String, u32)> {
    let today = day(0);
    let mut all: Vec<(String, u32)> = read().into_iter().filter(|l| l.0 == today).map(|l| (l.1, l.2)).collect();
    all.sort_by(|a, b| b.1.cmp(&a.1));
    all
}

/// The minutes of the last seven days, oldest first, today last.
pub fn week() -> [u32; 7] {
    let all = read();
    let mut out = [0; 7];
    for (n, slot) in out.iter_mut().enumerate() {
        let d = day(6 - n as i64);
        *slot = all.iter().filter(|l| l.0 == d).map(|l| l.2).sum();
    }
    out
}

pub fn spoken(minutes: u32) -> String {
    if minutes >= 60 { crate::words::with("{}h {}m", &[&(minutes / 60).to_string(), &format!("{:02}", minutes % 60)]) } else { crate::words::with("{}m", &[&minutes.to_string()]) }
}

/// A day as a number that grows by one each day.
pub fn number(y: i64, m: i64, d: i64) -> i64 {
    let (y2, m2) = if m <= 2 { (y - 1, m + 12) } else { (y, m) };
    365 * y2 + y2 / 4 - y2 / 100 + y2 / 400 + (153 * (m2 - 3) + 2) / 5 + d - 1
}

/// The year, month and day of such a number.
pub fn date(days: i64) -> (i32, i32, i32) {
    let y = (10000 * days + 14780) / 3652425;
    let mut left = days - (365 * y + y / 4 - y / 100 + y / 400);
    let y = if left < 0 { left = days - (365 * (y - 1) + (y - 1) / 4 - (y - 1) / 100 + (y - 1) / 400); y - 1 } else { y };
    let mi = (100 * left + 52) / 3060;
    ((y + (mi + 2) / 12) as i32, ((mi + 2) % 12 + 1) as i32, (left - (mi * 306 + 5) / 10 + 1) as i32)
}

/// What the sky brings next: in how many days, and what. The moon's turns are reckoned; the showers come on the same
/// nights each year; the eclipses are the ones of 2027 and 2028.
pub fn sky() -> Vec<(i64, &'static str)> {
    let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    let today = number(now.wYear as i64, now.wMonth as i64, now.wDay as i64);
    let mut all: Vec<(i64, &'static str)> = Vec::new();
    let to = crate::bar::moon_in;
    all.push((to(0.5), "Full moon"));
    all.push((to(0.), "New moon"));
    all.push((to(0.25), "First quarter"));
    all.push((to(0.75), "Last quarter"));
    const YEARLY: [(i64, i64, &str); 12] = [(1, 3, "Quadrantid meteors"), (3, 20, "Spring equinox"), (4, 22, "Lyrid meteors"), (5, 6, "Eta Aquariid meteors"), (6, 21, "Summer solstice"), (8, 12, "Perseid meteors"), (9, 22, "Autumn equinox"), (10, 21, "Orionid meteors"), (11, 17, "Leonid meteors"), (12, 14, "Geminid meteors"), (12, 21, "Winter solstice"), (12, 22, "Ursid meteors")];
    for (m, d, name) in YEARLY {
        let this = number(now.wYear as i64, m, d);
        all.push((if this >= today { this } else { number(now.wYear as i64 + 1, m, d) } - today, name));
    }
    const ONCE: [(i64, i64, i64, &str); 10] = [(2027, 2, 6, "Annular solar eclipse"), (2027, 2, 20, "Penumbral lunar eclipse"), (2027, 7, 18, "Penumbral lunar eclipse"), (2027, 8, 2, "Total solar eclipse"), (2027, 8, 17, "Penumbral lunar eclipse"), (2028, 1, 12, "Partial lunar eclipse"), (2028, 1, 26, "Annular solar eclipse"), (2028, 7, 6, "Partial lunar eclipse"), (2028, 7, 22, "Total solar eclipse"), (2028, 12, 31, "Total lunar eclipse")];
    for (y, m, d, name) in ONCE {
        let at = number(y, m, d);
        if at >= today {
            all.push((at - today, name));
        }
    }
    all.sort();
    all
}
