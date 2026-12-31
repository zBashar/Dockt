//! Two short lists kept as text files, one line each: things to do, and the files put on the shelf.
use crate::base::*;
use crate::settings::folder;
use std::sync::Mutex;

pub const TODO: &str = "todo.txt";
pub const SHELF: &str = "shelf.txt";

/// What was read last of each list, and when: the notch asks for every picture it draws.
static KEPT: Mutex<Vec<(String, u64, Vec<String>)>> = Mutex::new(Vec::new());

pub fn read(list: &str) -> Vec<String> {
    let mut kept = KEPT.lock().unwrap();
    if let Some(k) = kept.iter().find(|k| k.0 == list && ticks().saturating_sub(k.1) < 1000) {
        return k.2.clone();
    }
    let bytes = std::fs::read(join(&folder(), list)).unwrap_or_default();
    let lines: Vec<String> = String::from_utf8_lossy(&bytes).lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect();
    kept.retain(|k| k.0 != list);
    kept.push((list.into(), ticks(), lines.clone()));
    lines
}

fn write(list: &str, lines: &[String]) {
    _ = crate::base::keep(join(&folder(), list), lines.join("\r\n"));
    KEPT.lock().unwrap().retain(|k| k.0 != list);
}

/// Adds a line at the end, once.
pub fn add(list: &str, line: &str) {
    let line = line.trim().replace(['\r', '\n'], " ");
    let mut lines = read(list);
    // The same thing once more: what was crossed out is open again.
    if list == TODO {
        lines.retain(|l| l.strip_prefix(DONE) != Some(line.as_str()));
    }
    if !line.is_empty() && !lines.contains(&line) {
        lines.push(line);
        write(list, &lines);
    }
}

pub fn remove(list: &str, index: usize) {
    let mut lines = read(list);
    if index < lines.len() {
        lines.remove(index);
        write(list, &lines);
    }
}

/// What stands before a thing that is done. It stays in its place in the file, so that taken back it is where it was.
const DONE: &str = "\u{2713} ";
/// The one crossed out last, and when: it is crossed out before the eyes, and only then goes below the others.
static CROSSED: Mutex<(String, u64)> = Mutex::new((String::new(), 0));

#[derive(Clone, PartialEq, Debug)]
pub struct Thing {
    /// Its line in the file.
    pub line: usize,
    pub words: String,
    pub done: bool,
}

/// The things to do as they are shown: the open ones, then the ones crossed out.
pub fn things() -> Vec<Thing> {
    let mut all: Vec<Thing> = read(TODO).into_iter().enumerate().map(|(line, l)| match l.strip_prefix(DONE) {
        Some(words) => Thing { line, words: words.into(), done: true },
        None => Thing { line, words: l, done: false },
    }).collect();
    all.sort_by_key(|t| t.done && crossed(&t.words) > 450);
    all
}

/// How long ago this one was crossed out, in thousandths of a second. Long ago for all but the last.
pub fn crossed(words: &str) -> u64 {
    let last = CROSSED.lock().unwrap();
    if last.0 == words { ticks().saturating_sub(last.1) } else { u64::MAX }
}

/// How many are still open.
pub fn open_things() -> Vec<String> {
    things().into_iter().filter(|t| !t.done).map(|t| t.words).collect()
}

/// Crosses it out, or takes that back.
pub fn cross(line: usize) {
    let mut lines = read(TODO);
    let Some(l) = lines.get_mut(line) else { return };
    match l.strip_prefix(DONE) {
        Some(words) => *l = words.into(),
        None => {
            *CROSSED.lock().unwrap() = (l.clone(), ticks());
            *l = format!("{DONE}{l}");
        }
    }
    write(TODO, &lines);
}

/// Takes all away that are crossed out.
pub fn clear_done() {
    let mut lines = read(TODO);
    lines.retain(|l| !l.starts_with(DONE));
    write(TODO, &lines);
}

/// Other words for one; none at all take it away.
pub fn reword(line: usize, words: &str) {
    let words = words.trim().replace(['\r', '\n'], " ");
    let mut lines = read(TODO);
    let Some(l) = lines.get(line) else { return };
    // The same thing stands there already: it is not there twice.
    let twice = lines.iter().enumerate().any(|(n, l)| n != line && l.strip_prefix(DONE).unwrap_or(l) == words);
    if words.is_empty() || twice {
        lines.remove(line);
    } else {
        lines[line] = if l.starts_with(DONE) { format!("{DONE}{words}") } else { words };
    }
    write(TODO, &lines);
}

/// Pulls one to the place of another.
pub fn pull(line: usize, to: usize) {
    let mut lines = read(TODO);
    if line < lines.len() && to < lines.len() && line != to {
        let l = lines.remove(line);
        lines.insert(to, l);
        write(TODO, &lines);
    }
}

/// What is written down for the days, a line each: the day, a tab, the words.
const DAYS: &str = "days.txt";

/// What there is for one day, those with a time first and in their order, each with its number among all lines.
pub fn on_day(day: &str) -> Vec<(usize, String)> {
    let mut all: Vec<(usize, String)> = read(DAYS).into_iter().enumerate().filter_map(|(n, l)| Some((n, l.strip_prefix(day)?.strip_prefix('\t')?.to_string()))).collect();
    all.sort_by_key(|(n, l)| (time_of(l).map_or(u32::MAX, |t| t.0), *n));
    all
}

/// The days of a month ("2026-12-") for which there is something.
pub fn days_of(month: &str) -> Vec<u32> {
    read(DAYS).iter().filter_map(|l| l.strip_prefix(month)?.split('\t').next()?.parse().ok()).collect()
}

pub fn for_day(day: &str, words: &str) {
    if !words.trim().is_empty() {
        add(DAYS, &format!("{day}\t{}", words.trim()));
    }
}

pub fn off_day(line: usize) {
    remove(DAYS, line);
}

/// A time at the start of what was written, in minutes, and the words after it: "14:30 Call", "9 am Call", "9:15pm",
/// "2:30 م".
pub fn time_of(words: &str) -> Option<(u32, &str)> {
    let words = words.trim();
    let end = words.find(|c: char| !c.is_ascii_digit()).unwrap_or(words.len());
    let mut hour: u32 = words.get(..end)?.parse().ok()?;
    let (mut rest, mut minute, mut sure) = (&words[end..], 0, false);
    if let Some(after) = rest.strip_prefix(':') {
        minute = after.get(..2)?.parse().ok()?;
        (rest, sure) = (&after[2..], true);
    }
    let low = rest.trim_start().to_lowercase();
    for (half, more) in [("am", 0), ("pm", 12), ("ص", 0), ("م", 12)] {
        if low.starts_with(half) && !low[2..].starts_with(|c: char| c.is_alphanumeric()) && (1..=12).contains(&hour) {
            (hour, sure) = (hour % 12 + more, true);
            rest = &rest.trim_start()[2..];
            break;
        }
    }
    (sure && hour < 24 && minute < 60 && !rest.starts_with(|c: char| c.is_alphanumeric())).then(|| (hour * 60 + minute, rest.trim()))
}

#[cfg(test)]
mod tests {
    use super::time_of;

    #[test]
    fn a_time_at_the_start_is_read() {
        for (words, is) in [("14:30 Call", Some((870, "Call"))), ("9 am Call", Some((540, "Call"))), ("9:15pm", Some((1275, ""))), ("12 am x", Some((0, "x"))), ("12pm", Some((720, ""))), ("3 eggs", None), ("5 amber lamps", None), ("25:00 no", None), ("Call at 9", None), ("9:5", None), ("7:30 مكالمة", Some((450, "مكالمة"))), ("2:30 م اتصال", Some((870, "اتصال"))), ("2:30 PM Call", Some((870, "Call"))), ("", None)] {
            assert_eq!(time_of(words), is, "{words}");
        }
    }
}
