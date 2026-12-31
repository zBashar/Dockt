//! Keeps the times of what moves, so that a jerk on somebody's PC can be found and not guessed at: for each opening and
//! closing how the pictures of the screen came, and what this program was doing at the longest wait. Numbers and names of
//! its own parts only, in one small file on this PC; it is read when the person copies the report, and sent nowhere.
use crate::base::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::System::SystemInformation::GetLocalTime;

const FILE: &str = "motion.txt";
/// So many movements are kept.
const KEPT: usize = 400;
/// A step shorter than this, in thousandths of a millisecond, holds nothing up.
const SHORT: u64 = 1_500;

struct Move {
    what: &'static str,
    from: Instant,
    to: Instant,
    /// What was done meanwhile: when it was finished, how long it took, and its name.
    steps: Vec<(Instant, u64, String)>,
}

static MOVES: Mutex<Vec<Move>> = Mutex::new(Vec::new());
static WAKE: Condvar = Condvar::new();
static GOING: AtomicBool = AtomicBool::new(false);

/// Something begins to move, for about so many milliseconds.
pub fn begin(what: &'static str, long: u64) {
    if crate::rules::still() {
        return;
    }
    static STARTED: std::sync::Once = std::sync::Once::new();
    STARTED.call_once(|| _ = std::thread::spawn(run));
    let now = Instant::now();
    let mut moves = MOVES.lock().unwrap_or_else(|e| e.into_inner());
    // The one before is over with it.
    if let Some(last) = moves.last_mut() {
        last.to = last.to.min(now);
    }
    moves.push(Move { what, from: now, to: now + Duration::from_millis(long), steps: Vec::new() });
    GOING.store(true, Ordering::Relaxed);
    WAKE.notify_all();
}

/// A step of this program has just ended.
pub fn step(took: u64, name: impl FnOnce() -> String) {
    if took < SHORT || !GOING.load(Ordering::Relaxed) {
        return;
    }
    if let Some(last) = MOVES.lock().unwrap_or_else(|e| e.into_inner()).last_mut().filter(|m| m.steps.len() < 200) {
        last.steps.push((Instant::now(), took, name()));
    }
}

fn run() {
    loop {
        {
            let mut moves = MOVES.lock().unwrap_or_else(|e| e.into_inner());
            while moves.is_empty() {
                GOING.store(false, Ordering::Relaxed);
                moves = WAKE.wait(moves).unwrap_or_else(|e| e.into_inner());
            }
        }
        let (mut ticks, mut lines) = (Vec::new(), Vec::new());
        loop {
            let before = Instant::now();
            if unsafe { DwmFlush() }.is_err() || before.elapsed().as_micros() < 300 {
                std::thread::sleep(Duration::from_millis(4));
            } else {
                ticks.push(Instant::now());
            }
            let now = Instant::now();
            let mut moves = MOVES.lock().unwrap_or_else(|e| e.into_inner());
            while moves.first().is_some_and(|m| m.to <= now) {
                let done = moves.remove(0);
                lines.extend(line(&done, &ticks));
            }
            if moves.is_empty() {
                break;
            }
        }
        keep(lines);
    }
}

fn line(m: &Move, ticks: &[Instant]) -> Option<String> {
    let within: Vec<Instant> = ticks.iter().copied().filter(|t| *t >= m.from && *t <= m.to).collect();
    let mut gaps: Vec<(f64, Instant)> = within.windows(2).map(|w| ((w[1] - w[0]).as_micros() as f64 / 1000., w[1])).collect();
    if gaps.len() < 4 {
        return None;
    }
    gaps.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (usual, (longest, at)) = (gaps[gaps.len() / 2].0, gaps[gaps.len() - 1]);
    let late = gaps.iter().filter(|g| g.0 > usual * 1.6).count();
    let began = at - Duration::from_micros((longest * 1000.) as u64);
    // What was going on within the longest wait; else the longest step of all, which held up nothing.
    let during = m.steps.iter().filter(|s| s.0 >= began && s.0 - Duration::from_micros(s.1).min(s.0 - m.from.min(s.0)) <= at).max_by_key(|s| s.1);
    let most = m.steps.iter().max_by_key(|s| s.1);
    let told = |s: Option<&(Instant, u64, String)>| s.map_or("nothing".into(), |s| format!("{} {:.1}", s.2, s.1 as f64 / 1000.));
    let now = unsafe { GetLocalTime() };
    Some(format!("{:02}-{:02} {:02}:{:02}\t{}\tpictures {}\tusual {usual:.1}\tlongest {longest:.1}\tlate {late}\tthen: {}\tlongest step: {}", now.wMonth, now.wDay, now.wHour, now.wMinute, m.what, gaps.len(), told(during), told(most)))
}

fn keep(lines: Vec<String>) {
    if lines.is_empty() {
        return;
    }
    let file = join(&crate::settings::folder(), FILE);
    let mut all: Vec<String> = std::fs::read_to_string(&file).unwrap_or_default().lines().map(String::from).collect();
    all.extend(lines);
    let from = all.len().saturating_sub(KEPT);
    _ = std::fs::write(file, all[from..].join("\r\n") + "\r\n");
}

/// What the person copies: the movements as they came, the newest last.
pub fn report() -> String {
    format!("Dockt {}, motion in milliseconds\r\n{}", crate::VERSION, std::fs::read_to_string(join(&crate::settings::folder(), FILE)).unwrap_or_default())
}
