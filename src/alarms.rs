//! Alarms: at one time of the day, once or on chosen days, with words of one's own and, if wanted, something to open.
//! One line each in `alarms.txt`. The bar asks `due` in its own beat, as it asks the timer.
use crate::base::*;
use std::sync::Mutex;

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Alarm {
    pub on: bool,
    /// Minutes since midnight.
    pub at: u32,
    /// Sunday is the first bit. 0: once, then it turns itself off.
    pub days: u8,
    pub words: String,
    /// A program, a file or an address. Empty: only the ring.
    pub opens: String,
}

pub const MOST: usize = 24;

fn read(text: &str) -> Vec<Alarm> {
    text.lines()
        .filter_map(|l| {
            let mut p = l.split('\t');
            let on = p.next()? == "1";
            let at = p.next()?.trim().parse().ok().filter(|m| *m < 1440)?;
            let days = p.next()?.trim().parse::<u8>().ok()? & 0x7F;
            let mut next = || p.next().unwrap_or("").trim().to_string();
            Some(Alarm { on, at, days, words: next(), opens: next() })
        })
        .take(MOST)
        .collect()
}

fn write(all: &[Alarm]) -> String {
    let clean = |t: &str| t.replace(['\t', '\r', '\n'], " ").trim().to_string();
    all.iter().map(|a| format!("{}\t{}\t{}\t{}\t{}\r\n", a.on as u8, a.at, a.days, clean(&a.words), clean(&a.opens))).collect()
}

/// For how many minutes an alarm is still of use.
const LATE: i64 = 10;

/// Which of them ring between two looks at the clock. `from` and `to` are minutes since some Sunday at midnight, and
/// `from` itself was already dealt with. A PC that slept through one rings it on waking, unless that is long ago: an
/// alarm for every morning at seven is of no use at noon. One that rings only once is told all the same: it would
/// otherwise stay silent today and ring tomorrow.
fn ringing(all: &[Alarm], from: i64, to: i64) -> Vec<usize> {
    let mut out = Vec::new();
    for minute in from.max(to - 1440) + 1..=to {
        let (day, at) = (minute.div_euclid(1440).rem_euclid(7), minute.rem_euclid(1440) as u32);
        for (n, a) in all.iter().enumerate() {
            if a.on && a.at == at && (a.days == 0 || minute > to - LATE && a.days >> day & 1 == 1) && !out.contains(&n) {
                out.push(n);
            }
        }
    }
    out
}

/// In how many minutes this one rings next. None: it is off.
pub fn next(a: &Alarm, now: i64) -> Option<i64> {
    if !a.on {
        return None;
    }
    (0..=7).map(|d| (now.div_euclid(1440) + d) * 1440 + a.at as i64).find(|t| *t > now && (a.days == 0 || a.days >> t.div_euclid(1440).rem_euclid(7) & 1 == 1)).map(|t| t - now)
}

/// The clock on the wall as minutes since a Sunday long ago.
pub fn now() -> i64 {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    // Day 0 of `day_number` is a Thursday, or whatever it is: the day of the week comes from Windows.
    let day = crate::panel::day_number(t.wYear as i64, t.wMonth as i64, t.wDay as i64);
    let sunday = day - t.wDayOfWeek as i64;
    (sunday.div_euclid(7) * 7 + t.wDayOfWeek as i64) * 1440 + t.wHour as i64 * 60 + t.wMinute as i64
}

fn file() -> String {
    join(&crate::settings::folder(), "alarms.txt")
}

struct State {
    all: Vec<Alarm>,
    seen: i64,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn state<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(s.get_or_insert_with(|| State { all: read(&std::fs::read_to_string(file()).unwrap_or_default()), seen: now() }))
}

pub fn list() -> Vec<Alarm> {
    state(|s| s.all.clone())
}

/// Changes the list and keeps it.
pub fn change<R>(f: impl FnOnce(&mut Vec<Alarm>) -> R) -> R {
    state(|s| {
        let out = f(&mut s.all);
        s.all.truncate(MOST);
        _ = crate::base::keep(file(), write(&s.all));
        out
    })
}

/// Those that ring now, each told once. What one of them opens is opened by whoever asks.
pub fn due() -> Vec<Alarm> {
    state(|s| {
        let now = now();
        // The clock was set back: nothing rings a second time.
        let from = std::mem::replace(&mut s.seen, now).min(now);
        if from == now || s.all.is_empty() {
            return Vec::new();
        }
        let which = ringing(&s.all, from, now);
        let out: Vec<Alarm> = which.iter().map(|&n| s.all[n].clone()).map(|a| {
            // Told long after its time, it opens nothing any more.
            let late = (now - a.at as i64).rem_euclid(1440) > LATE;
            Alarm { opens: if late { String::new() } else { a.opens }, ..a }
        }).collect();
        let once: Vec<usize> = which.into_iter().filter(|&n| s.all[n].days == 0).collect();
        if !once.is_empty() {
            once.into_iter().for_each(|n| s.all[n].on = false);
            _ = crate::base::keep(file(), write(&s.all));
        }
        out
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(at: u32, days: u8) -> Alarm {
        Alarm { on: true, at, days, words: "Dune".into(), opens: String::new() }
    }

    #[test]
    fn kept_and_read_again() {
        let all = vec![Alarm { words: "a\tb".into(), opens: "C:\\x y.exe".into(), ..a(1439, 0x7F) }, Alarm { on: false, ..a(0, 0) }];
        let back = read(&write(&all));
        assert_eq!((back.len(), back[0].words.as_str(), back[0].opens.as_str(), back[1].on), (2, "a b", "C:\\x y.exe", false));
        assert!(read("1\t1440\t0\t\t\r\n1\tx\t0\nrubbish").is_empty());
    }

    #[test]
    fn rings_once_at_its_minute() {
        // Sunday 07:00, on Sundays only.
        let all = [a(420, 1)];
        assert_eq!(ringing(&all, 419, 420), [0]);
        assert!(ringing(&all, 420, 421).is_empty());
        assert!(ringing(&all, 1440 + 419, 1440 + 420).is_empty(), "not on Monday");
        assert_eq!(ringing(&all, 7 * 1440 + 419, 7 * 1440 + 420), [0], "a week later");
    }

    #[test]
    fn after_sleep_only_what_is_still_of_use() {
        let all = [a(420, 0x7F)];
        assert_eq!(ringing(&all, 60, 425), [0]);
        assert!(ringing(&all, 60, 720).is_empty());
        assert_eq!(ringing(&[a(420, 0)], 60, 720), [0], "the one that rings once is told");
        // Over midnight, from Saturday into Sunday.
        assert_eq!(ringing(&[a(1, 1)], 7 * 1440 - 1, 7 * 1440 + 2), [0]);
    }

    #[test]
    fn the_next_one() {
        assert_eq!(next(&a(420, 0), 400), Some(20));
        assert_eq!(next(&a(420, 0), 420), Some(1440));
        assert_eq!(next(&a(420, 1), 420), Some(7 * 1440));
        assert_eq!(next(&a(420, 0b10), 0), Some(1440 + 420));
        assert_eq!(next(&Alarm { on: false, ..a(1, 0) }, 0), None);
    }

    #[test]
    fn the_clock_knows_its_day() {
        let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        assert_eq!(now().div_euclid(1440).rem_euclid(7), t.wDayOfWeek as i64);
    }
}
