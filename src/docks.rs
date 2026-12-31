//! Further docks beside the first one: up to three, each with its own apps, commands and folders, its own place and
//! size, in a file of its own (`dock-2.txt` to `dock-4.txt`). How a dock behaves and its style are shared by all.
use crate::base::*;
use std::sync::Mutex;

/// How many docks there can be, the first one with them.
pub const MOST: usize = 4;

#[derive(Clone, PartialEq, Debug)]
pub struct Own {
    pub on: bool,
    pub side: usize,
    pub screen: u32,
    pub pin: bool,
    pub hide: bool,
    /// No ground behind the icons; and the windows end before it, when it stands at its edge.
    pub bare: bool,
    pub room: bool,
    pub size: i32,
    /// Where its middle is along the edge, and how far off the edge it hangs: parts of the screen. None: in the middle.
    pub along: Option<f32>,
    pub away: f32,
    /// Its apps and commands, by path and name; its folders; and the order of everything.
    pub apps: Vec<(String, String)>,
    pub folders: Vec<String>,
    pub order: Vec<String>,
}

impl Default for Own {
    fn default() -> Own {
        Own { on: false, side: 2, screen: 0, pin: false, hide: false, bare: false, room: false, size: 46, along: None, away: 0., apps: Vec::new(), folders: Vec::new(), order: Vec::new() }
    }
}

static ALL: Mutex<Option<Vec<Own>>> = Mutex::new(None);

fn file(n: usize) -> String {
    join(&crate::settings::folder(), &format!("dock-{}.txt", n + 1))
}

fn read(text: &str) -> Own {
    let mut o = Own::default();
    for (key, value) in text.lines().filter_map(|l| l.split_once('=')) {
        let (yes, part) = (value == "1", value.parse::<f32>().ok().filter(|v| v.is_finite()));
        match key {
            "on" => o.on = yes,
            "side" => o.side = value.parse().unwrap_or(2).min(2),
            "screen" => o.screen = value.parse().unwrap_or(0),
            "pin" => o.pin = yes,
            "hide" => o.hide = yes,
            "bare" => o.bare = yes,
            "room" => o.room = yes,
            "size" => o.size = value.parse().unwrap_or(46).clamp(28, 96),
            "along" => o.along = part.map(|p| p.clamp(0., 1.)),
            "away" => o.away = part.unwrap_or(0.).clamp(0., 1.),
            "app" => {
                if let Some((path, name)) = value.split_once('\t') {
                    o.apps.push((path.into(), name.into()));
                }
            }
            "folder" => o.folders.push(value.into()),
            "order" => o.order.push(value.into()),
            _ => {}
        }
    }
    o
}

fn write(o: &Own) -> String {
    let b = |on: bool| on as u8;
    let mut out = format!("on={}\r\nside={}\r\nscreen={}\r\npin={}\r\nhide={}\r\nbare={}\r\nroom={}\r\nsize={}\r\naway={}\r\n", b(o.on), o.side, o.screen, b(o.pin), b(o.hide), b(o.bare), b(o.room), o.size, o.away);
    if let Some(along) = o.along {
        out += &format!("along={along}\r\n");
    }
    o.apps.iter().for_each(|(path, name)| out += &format!("app={path}\t{name}\r\n"));
    o.folders.iter().for_each(|f| out += &format!("folder={f}\r\n"));
    o.order.iter().for_each(|f| out += &format!("order={f}\r\n"));
    out
}

fn with<R>(f: impl FnOnce(&mut Vec<Own>) -> R) -> R {
    let mut all = ALL.lock().unwrap_or_else(|e| e.into_inner());
    f(all.get_or_insert_with(|| (0..MOST).map(|n| if n == 0 { Own::default() } else { read(&std::fs::read_to_string(file(n)).unwrap_or_default()) }).collect()))
}

/// The dock with this number; the first one (0) keeps its things in the settings.
pub fn of(n: usize) -> Own {
    with(|all| all.get(n).cloned().unwrap_or_default())
}

pub fn change(n: usize, how: impl FnOnce(&mut Own)) {
    with(|all| {
        let Some(o) = all.get_mut(n).filter(|_| n > 0) else { return };
        let before = o.clone();
        how(o);
        if *o != before {
            _ = crate::base::keep(file(n), write(o));
        }
    });
}

/// The further docks there are, by their numbers.
pub fn there() -> Vec<usize> {
    with(|all| (1..MOST).filter(|&n| all[n].on).collect())
}

/// Another dock: the first number that is free, at an edge where none stands yet. What it held before it was removed
/// is there again.
pub fn another(taken: usize) -> Option<usize> {
    let n = with(|all| (1..MOST).find(|&n| !all[n].on))?;
    let sides: Vec<usize> = there().into_iter().map(|n| of(n).side).chain([taken]).collect();
    let side = [2, 1, 0].into_iter().find(|s| !sides.contains(s)).unwrap_or(2);
    change(n, |o| (o.on, o.side, o.along, o.away) = (true, side, None, 0.));
    Some(n)
}

/// Puts an app or a command on it, or takes it off. True: it is there now.
pub fn turn(n: usize, path: &str, name: &str) -> bool {
    let had = holds(n, path);
    change(n, |o| {
        if had {
            o.apps.retain(|a| !a.0.eq_ignore_ascii_case(path));
        } else {
            o.apps.push((path.into(), name.replace(['\t', '\r', '\n'], " ")));
        }
    });
    !had
}

pub fn holds(n: usize, path: &str) -> bool {
    of(n).apps.iter().any(|a| a.0.eq_ignore_ascii_case(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_is_read_again() {
        let o = Own { on: true, side: 1, screen: 7, bare: true, size: 60, along: Some(0.25), away: 0.5, apps: vec![("c:\\a=b.exe".into(), "A = B".into()), ("cmd:lock".into(), "Lock".into())], folders: vec!["c:\\x".into()], order: vec!["cmd:lock".into(), "rule:1".into()], ..Default::default() };
        assert_eq!(read(&write(&o)), o);
        assert_eq!(read("size=9999\r\nalong=NaN\r\nside=8\r\nnonsense"), Own { size: 96, ..Default::default() });
    }
}
