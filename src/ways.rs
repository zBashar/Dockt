//! How the dock behaves, each thing with its own word in `ways.txt`: clicks, which apps it shows, how the icons
//! look, names, previews, place, hiding and motion. What the dock looks like as a whole belongs to the styles, its
//! measures to `fit`. Kept in numbers that are read without asking anybody, so the dock can ask for them at every step.
use crate::acts::{ACTS, Act};
use crate::base::*;
use std::sync::Once;
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};

/// What can be chosen, and how the settings show it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Switch,
    Among(&'static [&'static str]),
    /// What a click does: one of `ACTS`.
    Acts,
    /// Its unit, its least, its most, and how far one step goes.
    Slide(&'static str, i32, i32, i32),
}

pub struct Way {
    key: &'static str,
    pub group: &'static str,
    pub words: &'static str,
    pub kind: Kind,
    pub usual: i32,
}

use Kind::*;

const fn way(key: &'static str, group: &'static str, words: &'static str, kind: Kind, usual: i32) -> Way {
    Way { key, group, words, kind, usual }
}

pub const LEFT: usize = 0;
pub const MIDDLE: usize = 1;
pub const RIGHT: usize = 2;
pub const DOUBLE: usize = 3;
pub const SHOW: usize = 4;
pub const APART: usize = 5;
pub const LOCK: usize = 6;
pub const OPACITY: usize = 7;
pub const SHADOW: usize = 8;
pub const MIRROR: usize = 9;
pub const NAMES: usize = 10;
pub const NAME_SIZE: usize = 11;
pub const NAME_PLATE: usize = 12;
pub const PEEKS: usize = 13;
pub const PEEK_SIZE: usize = 14;
pub const PEEK_WAIT: usize = 15;
pub const ALIGN: usize = 16;
pub const SHIFT: usize = 17;
pub const LEVEL: usize = 18;
pub const ROOM: usize = 19;
pub const KEY: usize = 20;
pub const HIDE_WAIT: usize = 21;
pub const SHOW_WAIT: usize = 22;
pub const HIDE_SPEED: usize = 23;
pub const HIDE_HOW: usize = 24;
pub const HIDE_BIG: usize = 25;
pub const HIDE_START: usize = 26;
pub const HIDE_CALL: usize = 27;
pub const START: usize = 28;
pub const CALL: usize = 29;
pub const MENU: usize = 30;
pub const SAVER: usize = 31;
pub const ALL: usize = 32;

pub const WAYS: [Way; ALL] = [
    way("left", "Clicks", "Left click", Acts, 0),
    way("middle", "Clicks", "Middle click", Acts, 2),
    way("right", "Clicks", "Right click", Acts, 8),
    way("double", "Clicks", "Double click", Acts, 9),
    way("show", "Apps", "Show", Among(&["All apps", "Open apps only", "Pinned apps only", "Minimized apps only"]), 0),
    way("apart", "Apps", "One icon per window", Switch, 0),
    way("lock", "Apps", "Lock icons", Switch, 0),
    way("opacity", "Icons", "Icon opacity", Slide("%", 20, 100, 5), 100),
    way("shadow", "Icons", "Shadow", Switch, 0),
    way("mirror", "Icons", "Reflection", Switch, 0),
    way("names", "Names", "Show names on hover", Switch, 1),
    way("name-size", "Names", "Text size", Among(&["Small", "Medium", "Large"]), 0),
    way("name-plate", "Names", "Background", Switch, 1),
    way("previews", "Window previews", "Show previews on hover", Switch, 1),
    way("preview-size", "Window previews", "Preview size", Slide("%", 60, 180, 10), 100),
    way("preview-delay", "Window previews", "Delay", Slide("ms", 0, 1500, 20), 320),
    way("align", "Position", "Alignment", Among(&["At the start", "Centered", "At the end"]), 1),
    way("offset", "Position", "Offset", Slide("px", -400, 400, 10), 0),
    way("level", "Position", "Layer", Among(&["Above windows", "Like a window", "Behind windows"]), 0),
    way("room", "Position", "Keep windows off the dock", Switch, 1),
    way("key", "Position", "Show or hide shortcut", Among(&["None", "Ctrl+Alt+D", "Ctrl+Alt+Space", "Win+Alt+D", "Win+Ctrl+Alt+D"]), 0),
    way("hide-delay", "Auto-hide", "Delay before hiding", Slide("ms", 0, 3000, 100), 700),
    way("show-delay", "Auto-hide", "Delay before showing", Slide("ms", 0, 1500, 50), 0),
    way("hide-speed", "Auto-hide", "Speed", Slide("%", 40, 300, 10), 100),
    way("hide-how", "Auto-hide", "Effect", Among(&["Slide", "Fade", "Slide and fade"]), 0),
    way("hide-maximized", "Auto-hide", "Only for maximized windows", Switch, 0),
    way("hide-start", "Auto-hide", "Hide after opening an app", Switch, 0),
    way("hide-attention", "Auto-hide", "Show when an app needs attention", Switch, 1),
    way("start", "Motion", "When an app starts", Among(&["Bounce", "Pulse", "None"]), 0),
    way("attention", "Motion", "When an app needs attention", Among(&["Bounce", "Pulse", "None"]), 0),
    way("menu", "Menus", "Menu size", Among(&["Small", "Medium", "Large"]), 1),
    way("saver", "Battery saver", "Stop animations and moving wallpapers", Among(&["Never", "On battery", "Below 20%", "With Windows battery saver"]), 0),
];

impl Way {
    /// The nearest value that can be chosen.
    pub fn within(&self, value: i32) -> i32 {
        match self.kind {
            Switch => (value != 0) as i32,
            Among(all) => if (0..all.len() as i32).contains(&value) { value } else { self.usual },
            Acts => if (0..ACTS.len() as i32).contains(&value) { value } else { self.usual },
            Slide(_, least, most, step) => (((value - least) as f32 / step as f32).round() as i32 * step + least).clamp(least, most),
        }
    }

    /// The words of each choice. None: it is no choice among several.
    pub fn choices(&self) -> Vec<&'static str> {
        match self.kind {
            Among(all) => all.to_vec(),
            Acts => ACTS.iter().map(|a| a.2).collect(),
            _ => Vec::new(),
        }
    }
}

static NOW: [AtomicI32; ALL] = {
    let mut all = [const { AtomicI32::new(0) }; ALL];
    let mut n = 0;
    while n < ALL {
        all[n] = AtomicI32::new(WAYS[n].usual);
        n += 1;
    }
    all
};
static READ: Once = Once::new();

fn file() -> String {
    join(&crate::settings::folder(), "ways.txt")
}

fn read(text: &str) -> [i32; ALL] {
    let mut all = std::array::from_fn(|n| WAYS[n].usual);
    for line in text.lines() {
        if let Some((key, value)) = line.split_once('=')
            && let Some(n) = WAYS.iter().position(|w| w.key == key.trim())
            && let Ok(value) = value.trim().parse()
        {
            all[n] = WAYS[n].within(value);
        }
    }
    all
}

fn write(all: &[i32; ALL]) -> String {
    WAYS.iter().zip(all).filter(|(w, v)| w.usual != **v).map(|(w, v)| format!("{}={v}\r\n", w.key)).collect()
}

pub fn get(which: usize) -> i32 {
    READ.call_once(|| {
        for (n, v) in read(&std::fs::read_to_string(file()).unwrap_or_default()).into_iter().enumerate() {
            NOW[n].store(v, Relaxed);
        }
    });
    NOW[which].load(Relaxed)
}

pub fn on(which: usize) -> bool {
    get(which) != 0
}

/// Changed at once; `keep` writes it down.
pub fn put(which: usize, value: i32) {
    get(which);
    NOW[which].store(WAYS[which].within(value), Relaxed);
}

pub fn keep() {
    _ = crate::base::keep(file(), write(&std::array::from_fn(get)));
}

/// Everything as it was at first.
pub fn usual() {
    (0..ALL).for_each(|n| put(n, WAYS[n].usual));
    keep();
}

pub fn is_usual() -> bool {
    (0..ALL).all(|n| get(n) == WAYS[n].usual)
}

/// What the left (0), middle (1), right (2) and double (3) click do.
pub fn click(which: usize) -> Act {
    ACTS[get(LEFT + which.min(3)).clamp(0, ACTS.len() as i32 - 1) as usize].0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kept_and_read_again() {
        let mut all: [i32; ALL] = std::array::from_fn(|n| WAYS[n].usual);
        assert_eq!(write(&all), "");
        all[OPACITY] = 55;
        all[RIGHT] = 9;
        all[SHIFT] = -120;
        assert_eq!(read(&write(&all)), all);
        assert_eq!(read("opacity=9999\r\nshow=77\r\nrubbish\r\nnames=x")[OPACITY], 100);
        assert_eq!(read("show=77")[SHOW], 0);
    }

    #[test]
    fn every_way_is_sound_and_has_its_arabic() {
        for (n, w) in WAYS.iter().enumerate() {
            assert!(!WAYS[..n].iter().any(|o| o.key == w.key), "{} twice", w.key);
            assert_eq!(w.within(w.usual), w.usual, "{}", w.key);
            for words in w.choices().into_iter().chain([w.words, w.group]) {
                assert!(words.contains('+') || crate::words::knows(words), "no Arabic: {words}");
            }
        }
        assert_eq!([0, 1, 2, 3].map(click), [Act::Switch, Act::New, Act::Menu, Act::Nothing]);
    }
}
