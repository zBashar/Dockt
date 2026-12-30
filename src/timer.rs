//! The one timer and the one stopwatch of this PC: the notch, the bar and the card on the desktop show the same. They
//! are kept in `timer.txt`, so that a new version coming in, or a restart, does not lose the time that runs.
use crate::base::*;
use std::sync::Mutex;

#[derive(Clone, Debug, PartialEq)]
struct Kept {
    /// How long it is set to, in thousandths of a second.
    whole: u64,
    /// When it rings, by the clock of the world. 0: it does not run.
    end: u64,
    /// What was left when it was paused. 0: it is not paused.
    left: u64,
    /// The lengths the person keeps as buttons, the shortest first.
    quick: Vec<u64>,
    /// The stopwatch: since when it runs (0: it stands), what it had counted before, and its last lap and when that was.
    since: u64,
    counted: u64,
    laps: Vec<u64>,
}

/// So many buttons at most.
pub const QUICKS: usize = 6;
pub const LONGEST: u64 = 24 * 3_600_000 - 1000;

/// What is kept, and when it rang last (`ticks`).
static THE: Mutex<Option<Kept>> = Mutex::new(None);
static RANG: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn now() -> u64 {
    // Counted from one look at the clock on, so that it goes no faster in a slowed test, and no jump of the clock
    // stops it.
    static START: std::sync::OnceLock<(u64, u64)> = std::sync::OnceLock::new();
    let (unix, from) = *START.get_or_init(|| (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64), ticks()));
    unix + ticks().saturating_sub(from)
}

fn file() -> String {
    join(&crate::settings::folder(), "timer.txt")
}

impl Kept {
    fn usual(whole: u64) -> Kept {
        Kept { whole, end: 0, left: 0, quick: vec![300_000, 600_000, 1_500_000], since: 0, counted: 0, laps: Vec::new() }
    }

    fn written(&self) -> String {
        let all = |of: &[u64]| of.iter().map(|l| l.to_string()).collect::<Vec<_>>().join(" ");
        format!("timer {} {} {}\r\nquick {}\r\nstopwatch {} {} {}\r\n", self.whole, self.end, self.left, all(&self.quick), self.since, self.counted, all(&self.laps))
    }

    fn from(text: &str, now: u64, whole: u64) -> Kept {
        let mut k = Kept::usual(whole);
        for line in text.lines() {
            let mut words = line.split_whitespace();
            let name = words.next().unwrap_or_default();
            let n: Vec<u64> = words.filter_map(|w| w.parse().ok()).collect();
            match (name, n.as_slice()) {
                ("timer", [whole, end, left]) if (1000..=LONGEST).contains(whole) => (k.whole, k.end, k.left) = (*whole, *end, (*left).min(LONGEST)),
                ("quick", _) => {
                    k.quick = Vec::new();
                    n.iter().for_each(|q| k.keep(*q));
                }
                ("stopwatch", [since, counted, laps @ ..]) if *since <= now => (k.since, k.counted, k.laps) = (*since, *counted, laps.to_vec()),
                _ => {}
            }
        }
        // It ended while nobody was here to ring: long ago is no news any more.
        if k.end > 0 && (now > k.end + 600_000 || k.end > now + LONGEST) {
            k.end = 0;
        }
        k
    }

    /// One more button, in its place among the others.
    fn keep(&mut self, length: u64) {
        if self.quick.len() < QUICKS && !self.quick.contains(&length) && (1000..=LONGEST).contains(&length) {
            self.quick.push(length);
            self.quick.sort_unstable();
        }
    }

    /// A step up or down of one unit (in seconds: 3600, 60 or 1, which goes by five). Never under it, never to nothing.
    fn stepped(ms: u64, unit: u64, up: bool) -> u64 {
        let by = if unit == 1 { 5 } else { unit };
        let now = ms / 1000;
        let to = match (unit, up) {
            (1, true) => (now / by + 1) * by,
            (1, false) => now.saturating_sub(1) / by * by,
            (_, true) => now + by,
            _ => now.saturating_sub(by),
        };
        if to == 0 { ms } else { (to * 1000).min(LONGEST) }
    }
}

fn with<R>(f: impl FnOnce(&mut Kept) -> R) -> R {
    let mut the = THE.lock().unwrap_or_else(|e| e.into_inner());
    let kept = the.get_or_insert_with(|| Kept::from(&std::fs::read_to_string(file()).unwrap_or_default(), now(), crate::settings::Settings::load().minutes as u64 * 60_000));
    let before = kept.clone();
    let out = f(kept);
    if *kept != before {
        _ = std::fs::write(file(), kept.written());
    }
    out
}

/// When it rings, in `ticks`. While it is paused that moves on with the time, so that what is left stays.
pub fn end() -> Option<u64> {
    let left = with(|k| if k.left > 0 { Some(k.left) } else if k.end > 0 { Some(k.end.saturating_sub(now())) } else { None });
    left.map(|l| ticks() + l)
}

pub fn paused() -> bool {
    with(|k| k.left > 0)
}

/// How long it is set to.
pub fn whole() -> u64 {
    with(|k| k.whole)
}

/// The buttons of the person's own, the shortest first; one more; one less.
pub fn quick() -> Vec<u64> {
    with(|k| k.quick.clone())
}

pub fn keep(length: u64) {
    with(|k| k.keep(length));
}

pub fn unkeep(n: usize) {
    with(|k| if n < k.quick.len() { _ = k.quick.remove(n) });
}

/// The parts of the time that is shown, in seconds: hours only where there are some.
pub fn units(ms: u64) -> &'static [u64] {
    if ms >= 3_600_000 { &[3600, 60, 1] } else { &[60, 1] }
}

/// A step more or less of one part. While it runs what is left changes, else how long it is set to.
pub fn step(unit: u64, up: bool) {
    with(|k| {
        if k.left == 0 && k.end == 0 {
            return k.whole = Kept::stepped(k.whole, unit, up);
        }
        let left = if k.left > 0 { k.left } else { k.end.saturating_sub(now()) };
        let to = Kept::stepped(left, unit, up);
        if k.left > 0 { k.left = to } else { k.end = now() + to }
        k.whole = k.whole.max(to);
    });
}

/// Sets how long it will run; one that runs already is left alone.
pub fn set(length: u64) {
    with(|k| if k.end == 0 && k.left == 0 { k.whole = length.clamp(1000, LONGEST) });
}

pub fn start(length: u64) {
    let length = length.clamp(1000, LONGEST);
    RANG.store(0, std::sync::atomic::Ordering::Relaxed);
    with(|k| {
        (k.whole, k.end, k.left) = (length, now() + length, 0);
    });
}

/// Stands still, or goes on.
pub fn pause() {
    with(|k| {
        if k.left > 0 {
            (k.end, k.left) = (now() + k.left, 0);
        } else if k.end > 0 {
            (k.left, k.end) = (k.end.saturating_sub(now()).max(1), 0);
        }
    });
}

/// More time while it runs.
pub fn more(by: u64) {
    with(|k| {
        if k.left > 0 {
            k.left = (k.left + by).min(LONGEST);
        } else if k.end > 0 {
            k.end = (k.end + by).min(now() + LONGEST);
        }
        let left = if k.left > 0 { k.left } else { k.end.saturating_sub(now()) };
        k.whole = k.whole.max(left.div_ceil(1000) * 1000);
    });
}

/// Back to its length, and the ringing is over.
pub fn stop() {
    RANG.store(0, std::sync::atomic::Ordering::Relaxed);
    with(|k| (k.end, k.left) = (0, 0));
}

/// Looked at a few times a second: true once, when the time is up.
pub fn due() -> bool {
    let due = with(|k| {
        let due = k.end > 0 && now() >= k.end;
        if due {
            k.end = 0;
        }
        due
    });
    if due {
        RANG.store(ticks(), std::sync::atomic::Ordering::Relaxed);
    }
    due
}

/// It rang a moment ago, and nobody has answered yet.
pub fn rang() -> bool {
    let at = RANG.load(std::sync::atomic::Ordering::Relaxed);
    at > 0 && ticks().saturating_sub(at) < 20_000
}

/// "04:30", "1:04:30".
pub fn said(seconds: u64) -> String {
    if seconds >= 3600 { format!("{}:{:02}:{:02}", seconds / 3600, seconds / 60 % 60, seconds % 60) } else { format!("{:02}:{:02}", seconds / 60, seconds % 60) }
}

/// A length as the quick keys say it, in minutes where it is whole ones: "10", "1:30".
pub fn short(length: u64) -> String {
    let seconds = length / 1000;
    if seconds % 60 == 0 { (seconds / 60).to_string() } else { format!("{}:{:02}", seconds / 60, seconds % 60) }
}

/// The same where there is room for a word: "10 min", "1:30".
pub fn spoken(length: u64) -> String {
    if length % 60_000 == 0 { crate::words::with("{} min", &[&short(length)]) } else { said(length / 1000) }
}

/// What was typed as a length: "12" minutes, "1:30", "1:00:00", "90s", "2h". None: it is no length.
pub fn read(typed: &str) -> Option<u64> {
    let typed = typed.trim().to_lowercase();
    let seconds = if typed.contains(':') {
        let parts: Vec<u64> = typed.split(':').map(|p| p.trim().parse().ok()).collect::<Option<_>>()?;
        if parts.len() > 3 { return None }
        parts.iter().try_fold(0u64, |all, p| all.checked_mul(60)?.checked_add(*p))?
    } else {
        let end = typed.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(typed.len());
        let number: f64 = typed[..end].parse().ok()?;
        (number * match typed[end..].trim() { "" | "m" | "min" | "mins" | "minutes" | "د" | "دقيقة" | "دقائق" => 60., "s" | "sec" | "seconds" | "ث" | "ثانية" => 1., "h" | "hour" | "hours" | "س" | "ساعة" => 3600., _ => return None }) as u64
    };
    (1..=LONGEST / 1000).contains(&seconds).then_some(seconds * 1000)
}

// ---------------------------------------------------------------- the stopwatch

/// What it has counted, in thousandths of a second, and whether it runs.
pub fn counted() -> (u64, bool) {
    with(|k| (k.counted + if k.since > 0 { now().saturating_sub(k.since) } else { 0 }, k.since > 0))
}

pub fn count() {
    with(|k| if k.since > 0 { (k.counted, k.since) = (k.counted + now().saturating_sub(k.since), 0) } else { k.since = now().max(1) });
}

pub fn clear() {
    with(|k| (k.since, k.counted, k.laps) = (0, 0, Vec::new()));
}

/// Notes a lap: how long since the one before.
pub fn lap() {
    let (all, _) = counted();
    with(|k| if k.laps.len() < 999 { k.laps.push(all) });
}

/// How many laps there are, and how long the last one was.
pub fn laps() -> (usize, u64) {
    with(|k| (k.laps.len(), k.laps.last().map_or(0, |l| l - k.laps.iter().rev().nth(1).copied().unwrap_or(0).min(*l))))
}

/// "1:04.3", with the tenths; "1:02:04" from an hour on.
pub fn tenths(ms: u64) -> String {
    let s = ms / 1000;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{:02}:{:02}.{}", s / 60, s % 60, ms / 100 % 10) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_length_is_read_as_people_write_it() {
        for (typed, is) in [("12", Some(720)), ("1:30", Some(90)), ("1:00:00", Some(3600)), ("90s", Some(90)), ("2h", Some(7200)), ("1.5", Some(90)), ("0", None), ("", None), ("x", None), ("25:00", Some(1500)), ("99999", None), ("1:2:3:4", None)] {
            assert_eq!(read(typed), is.map(|s: u64| s * 1000), "{typed}");
        }
    }

    #[test]
    fn it_is_kept_with_the_buttons_of_the_person() {
        let mut k = Kept { end: 5_000_000, laps: vec![5, 9], since: 7, ..Kept::usual(600_000) };
        assert_eq!(Kept::from(&k.written(), 4_900_000, 1000), k);
        assert_eq!(Kept::from(&k.written(), 9_900_000, 1000).end, 0);
        for more in [720_000, 90_000, 90_000, 0, 60_000, 30_000] {
            k.keep(more);
        }
        assert_eq!(k.quick, [60_000, 90_000, 300_000, 600_000, 720_000, 1_500_000]);
        k.quick.clear();
        assert_eq!(Kept::from(&k.written(), 4_900_000, 1000), k);
        assert_eq!(Kept::from("", 1, 420_000).whole, 420_000);
        let steps = [(600_000, 60, true, 660_000), (90_000, 60, false, 30_000), (30_000, 60, false, 30_000), (62_000, 1, true, 65_000), (62_000, 1, false, 60_000), (5_000, 1, false, 5_000), (600_000, 3600, true, 4_200_000), (LONGEST, 60, true, LONGEST)];
        for (from, unit, up, to) in steps {
            assert_eq!(Kept::stepped(from, unit, up), to, "{from} {unit} {up}");
        }
        assert_eq!((said(90), said(3725), short(90_000), short(720_000), tenths(64_320)), ("01:30".into(), "1:02:05".into(), "1:30".into(), "12".into(), "01:04.3".into()));
    }
}
