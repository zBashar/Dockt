//! Settings: one small text file. Unknown lines are ignored, so an older version can read a newer file.
use crate::base::*;
use crate::kit::{Made, Own, STYLES, Shape};
use crate::look::Theme;
use std::sync::OnceLock;
use windows::Win32::UI::Shell::FOLDERID_LocalAppData;

/// Where the program keeps its own files.
pub fn folder() -> String {
    static PATH: OnceLock<String> = OnceLock::new();
    PATH.get_or_init(|| {
        // Only the tests set this, so that they never touch someone's own settings.
        let path = std::env::var("DOCKT_FOLDER").unwrap_or_else(|_| join(&known_folder(&FOLDERID_LocalAppData), crate::NAME));
        _ = std::fs::create_dir_all(&path);
        path
    })
    .clone()
}

/// The largest gap of the tiling, in units that grow with the screen.
pub const PAD_MOST: u32 = 120;
/// The gap between tiled windows and at every edge, as long as nobody chose another: a hundredth of the height of a
/// large screen, as in the video the tiling follows.
pub const PAD_USUAL: u32 = 16;

/// How the bar and the dock are built: as islands, as one strip from edge to edge, or as flat tiles that fill the edge.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Way {
    Islands,
    Mac,
    Tiling,
}

/// What the bar always shows unless it is taken off: its name in the settings, its words, its sign.
pub const FIXED: [(&str, &str, u16); 7] = [("song", "Music player", 0xE8D6), ("arrow", "Background apps", 0xE70D), ("network", "Network", 0xE701), ("sound", "Sound", 0xE767), ("battery", "Battery", 0xE83F), ("date", "Date", 0xE787), ("clock", "Clock", 0xE823)];

#[derive(Clone, Debug)]
pub struct Settings {
    /// The file as it was read, and the same in the words of this program: what somebody else changes meanwhile is told
    /// from what is changed here.
    read: (String, String),
    /// The dock at the bottom of the screen: there at all, its signs grow under the mouse, it hides until the mouse
    /// comes, and how big a sign is.
    pub dock: bool,
    pub dock_zoom: bool,
    pub dock_hide: bool,
    /// The style someone made that all of Dockt wears, over `look`, `colour` and `dark`; and what each part wears of its
    /// own (`PARTS`). None: what all of Dockt wears.
    pub made: Option<Made>,
    pub wears: [Option<Made>; PARTS.len()],
    /// Where the dock stands: 0 at the bottom, 1 on the left, 2 on the right, on the screen of this key (0: the main
    /// one). Pinned, it cannot be dragged away from there.
    pub dock_side: usize,
    pub dock_on: u32,
    pub dock_pin: bool,
    /// Care for an OLED screen: still things move a pixel now and then and dim when the PC is left alone.
    pub oled: bool,
    /// The moving wallpaper: one of `live::SCENES`, "video:" and a path, or nothing for none.
    pub live: String,
    pub dock_size: u32,
    /// The bar is at the top of the screen, not at the bottom.
    pub top: bool,
    /// Windows' own taskbar is put away while this program runs.
    pub replace: bool,
    /// Which of `kit::STYLES`.
    pub look: usize,
    /// None: as Windows is set.
    pub dark: Option<bool>,
    /// Test versions too.
    pub tests: bool,
    /// The small meters for the processor and the memory.
    pub meters: bool,
    /// Seconds on the clock.
    pub seconds: bool,
    /// Alt+Tab shows this program's cards, not the ones of Windows.
    pub alt_tab: bool,
    /// The Windows key opens this program's search, not the Start of Windows.
    pub win_key: bool,
    /// "ar", "en", or empty for the language of Windows.
    pub language: String,
    /// The words of the song that plays are asked of lrclib.net.
    pub lyrics: bool,
    /// Notifications show in the pill for a moment, with login codes picked out.
    pub notes: bool,
    /// Timers, notifications and login codes use the pill too. Without it the pill is for a song alone and they
    /// show in a small card by the clock.
    pub pill_all: bool,
    /// The name of the window in front stands on the bar, beside the programs.
    pub title: bool,
    /// The first sign on the dock, which opens the menu: "windows", "search", "dockt", or "none" for no sign.
    pub dock_sign: String,
    /// The two sides of the bar change places: the clock's side comes first.
    pub bar_flip: bool,
    /// The colour chosen on the wheel, 0xRRGGBB; None: the style's own.
    pub colour: Option<u32>,
    /// What the bar always shows, taken off by hand: clock, date, network, sound, battery, arrow, song.
    pub hide: Vec<String>,
    /// After how many seconds the song in the bar goes small: 0 keeps it whole.
    pub pill_small: u32,
    /// The song in the bar takes the colour of its cover.
    pub pill_colour: bool,
    /// The small sign of the program that plays, on the cover.
    pub player_sign: bool,
    /// Things move, grow and glide. On unless switched off here: what Windows is set to does not count.
    pub motion: bool,
    /// How much a sign of the dock grows under the mouse, in parts of a hundred, and the room between two signs.
    pub dock_grow: u32,
    pub dock_gap: u32,
    /// The style every sign of the dock is drawn in; empty: as the programs bring them.
    pub pack: String,
    /// A slim bar on every other screen.
    pub second: bool,
    /// How warm the night light is: 1 gentle, 2 normal, 3 strong.
    pub warm: u32,
    /// Whether the night light is on.
    pub night: bool,
    /// Seconds a paused song keeps its pill before it draws back: 0 at once, below 0 for as long as the player lives.
    pub pill_rest: i32,
    /// The town whose weather is shown. Empty: none. Set by typing "weather" and a town in the search.
    pub town: String,
    /// One of `WORLD`, a second clock. Empty: none.
    pub world: String,
    /// The small widgets on the bar, by the names in `MORE`, in the order they are shown.
    pub more: Vec<String>,
    /// The four tiles at the top of the menu, by the names in `TILES`.
    pub tiles: Vec<String>,
    /// The ones of them that are kept on the side of the programs.
    pub left: Vec<String>,
    /// The pieces of the bar from the edge inwards, as they were pulled by hand: "clock", "status", "meters" and the
    /// names in `MORE`. What is not named stands after the rest.
    pub order: Vec<String>,
    /// The stamp of the last style that was made universal and taken here; see `kit.rs`.
    pub kit_seen: u64,
    /// The last choice of a language, made in any of our programs, that this one knows of.
    pub language_seen: u64,
    /// Window tiling, and which of its layouts.
    pub tiling: bool,
    /// The notes for the sound, the language, the screens and what arrives are this program's, not Windows' own.
    pub pops: bool,
    /// One notch in the middle of the top edge in place of the bar's pieces.
    pub notch: bool,
    /// What stands on the board of the notch, as `board::Board` writes it.
    pub board: String,
    /// How many minutes one press on the timer gives, and how it rings: 0 bell, 1 soft, 2 clear, 3 without a sound.
    pub minutes: u32,
    pub ring: u32,
    /// The mouse cursors of the style, in the place of Windows' own. Off until the person turns them on: neither a new
    /// copy, nor an update, nor another style ever changes the person's own cursor.
    pub cursors: bool,
    /// Which set of the library (empty: the one of the style, whatever that is; "own": the person's files), the colour
    /// of it when it is not the style's, and how large it is, in percent.
    pub cursor: String,
    pub cursor_colour: Option<u32>,
    pub cursor_size: u32,
    pub layout: usize,
    /// Screens with a layout of their own, or left alone; the gap; programs never tiled; the one for the big place;
    /// whether new windows join by themselves; whether one alone stays in the middle of a very wide screen; the keys,
    /// whether they are on, and whether tiling was ever used (before that its keys belong to the other programs).
    pub tile_screens: Vec<(u32, Option<usize>)>,
    /// Between windows, then to the top, right, bottom and left, for each screen by its number; 0: all the others.
    pub tile_pads: Vec<(u32, [u32; 5])>,
    pub tile_drag: usize,
    pub tile_speed: usize,
    pub tile_join_at: usize,
    pub tile_fill: bool,
    /// The handle in the gap between two windows; the line round the one in use: none, soft, strong.
    pub tile_handle: bool,
    pub tile_line: usize,
    pub tile_float: Vec<String>,
    pub tile_big: String,
    pub tile_join: bool,
    pub tile_alone: bool,
    pub tile_keys: Vec<(u32, u32)>,
    pub tile_keys_on: bool,
    pub tile_used: bool,
    /// Windows+D moves the windows aside, as on a Mac.
    pub aside: bool,
    /// What each corner of the screen does (top left, top right, bottom left, bottom right; see `corners::DOES`), and
    /// the key that must be held for it (0: none).
    pub corners: [usize; 4],
    pub corner_key: u32,
    /// The screens whose corners do something else, and the programs corners open: what Windows starts and the name.
    pub corner_screens: Vec<(u32, [usize; 4])>,
    pub corner_apps: Vec<(String, String)>,
    /// The keyboard's language was offered on the bar once already.
    pub tongue: bool,
    /// Two kinds of money, as "usd sar": what one of the first is worth in the second. Empty: none.
    pub rate: String,
    /// What stands beside the clock of the notch at rest: the first at its left, the second at its right.
    pub near: Vec<String>,
    /// The numbers of the dock and the notch (`fit`), but for those that have a name of their own here: ask `fits`.
    pub fit: [i32; crate::fit::ALL],
}

/// The small widgets: the name in the settings file, and what people read.
/// What a tile at the top of the menu can show: four of its own, then the widgets of the bar.
pub const TILES: [&str; 19] = ["clock", "weather", "playing", "pc", "moon", "prayer", "sun", "hijri", "date", "world", "screen", "year", "network", "disk", "battery", "ping", "uptime", "bin", "rate"];

/// Widgets that showed again what another one shows were put together: the week stands with the date, the day
/// with the year. Memory is in the meters and the sound by the clock already. Old names in a settings file lead here.
fn merged(name: &str) -> &str {
    match name {
        "week" => "date",
        "day" => "year",
        other => other,
    }
}

pub const MORE: [(&str, &str); 19] = [
    ("weather", "Weather"),
    ("rate", "Currency"),
    ("world", "World clock"),
    ("network", "Network speed"),
    ("disk", "Storage"),
    ("uptime", "Uptime"),
    ("date", "Date"),
    ("hijri", "Hijri date"),
    ("year", "Day progress"),
    ("address", "IP address"),
    ("ping", "Ping"),
    ("bin", "Recycle Bin"),
    ("sun", "Sun"),
    ("prayer", "Prayer times"),
    ("moon", "Moon"),
    ("screen", "Screen time"),
    ("battery", "Battery"),
    ("keyboard", "Keyboard language"),
    ("desktops", "Virtual desktops"),
];

/// Towns for the second clock, with the names Windows has for their time.
pub const WORLD: [(&str, &str); 12] = [
    ("Riyadh", "Arab Standard Time"),
    ("Dubai", "Arabian Standard Time"),
    ("Cairo", "Egypt Standard Time"),
    ("Istanbul", "Turkey Standard Time"),
    ("London", "GMT Standard Time"),
    ("Paris", "Romance Standard Time"),
    ("Berlin", "W. Europe Standard Time"),
    ("New York", "Eastern Standard Time"),
    ("Los Angeles", "Pacific Standard Time"),
    ("Tokyo", "Tokyo Standard Time"),
    ("Singapore", "Singapore Standard Time"),
    ("Sydney", "AUS Eastern Standard Time"),
];

impl Default for Settings {
    fn default() -> Settings {
        Settings { read: Default::default(), language_seen: 0, warm: 2, night: false, dock_grow: 160, dock_gap: 8, pack: String::new(), second: true, pill_rest: 30, motion: true, top: true, dock: true, dock_zoom: true, dock_hide: false, made: None, wears: [const { None }; PARTS.len()], dock_side: 0, dock_on: 0, dock_pin: false, oled: false, live: String::new(), dock_size: 46, replace: true, look: 0, dark: None, tests: crate::VERSION.contains("-test"), meters: true, seconds: false, alt_tab: true, win_key: true, language: String::new(), lyrics: true, notes: true, pill_all: false, title: false, dock_sign: "windows".into(), bar_flip: false, colour: None, player_sign: false, hide: Vec::new(), pill_small: 5, pill_colour: false, town: String::new(), world: String::new(), more: Vec::new(), tiles: TILES[..4].iter().map(|t| t.to_string()).collect(), left: Vec::new(), order: Vec::new(), kit_seen: 0, tongue: false, pops: true, notch: true, board: crate::board::USUAL.into(), minutes: 10, ring: 0, cursors: false, cursor: String::new(), cursor_colour: None, cursor_size: 100, tiling: false, layout: crate::layout::GOLDEN, tile_screens: Vec::new(), tile_pads: vec![(0, [PAD_USUAL; 5])], tile_drag: 0, tile_speed: 2, tile_join_at: 0, tile_fill: true, tile_handle: true, tile_line: 1, tile_float: Vec::new(), tile_big: String::new(), tile_join: true, tile_alone: true, tile_keys: crate::tile::KEYS.iter().map(|k| (k.1, k.2)).collect(), tile_keys_on: true, tile_used: false, aside: true, corners: [0; 4], corner_key: 0, corner_screens: Vec::new(), corner_apps: Vec::new(), rate: String::new(), near: Vec::new(), fit: crate::fit::FITS.each_ref().map(|f| f.usual) }
    }
}

fn file() -> String {
    join(&folder(), "settings.txt")
}

/// What is to be written: `new`, but a line that is still as it was here (`mine`) while the file no longer is as it was
/// read (`read`) is taken as the file has it `now`.
fn joined(new: &str, mine: &str, read: &str, now: &str) -> String {
    fn of<'a>(text: &'a str, name: &str) -> Option<&'a str> {
        text.lines().find_map(|l| l.split_once('=').filter(|l| l.0 == name)).map(|l| l.1)
    }
    let theirs = |name: &str| of(now, name) != of(read, name) && of(new, name) == of(mine, name);
    let mut out = String::new();
    for (name, value) in new.lines().filter_map(|l| l.split_once('=')) {
        // One that is gone from the file was taken off there. All but these are always written.
        let own = name == "made" || name.starts_with("wears_");
        match of(now, name) {
            Some(other) if theirs(name) => out += &format!("{name}={other}\r\n"),
            None if own && theirs(name) => {}
            _ => out += &format!("{name}={value}\r\n"),
        }
    }
    for (name, value) in now.lines().filter_map(|l| l.split_once('=')) {
        if of(new, name).is_none() && (name == "made" || name.starts_with("wears_")) && theirs(name) {
            out += &format!("{name}={value}\r\n");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::joined;

    #[test]
    fn what_others_changed_stays() {
        let read = "a=1\r\nb=1\r\nc=1\r\nold=5\r\n";
        let mine = "a=1\r\nb=1\r\nc=2\r\n";
        // Here b was changed, there a and b: a stays theirs, b is ours, and what was only renewed at reading is written.
        assert_eq!(joined("a=1\r\nb=3\r\nc=2\r\n", mine, read, "a=7\r\nb=8\r\nc=1\r\nold=5\r\n"), "a=7\r\nb=3\r\nc=2\r\n");
        // A style of one's own that came or went elsewhere.
        assert_eq!(joined("a=1\r\n", "a=1\r\n", "a=1\r\n", "a=1\r\nmade=x\r\n"), "a=1\r\nmade=x\r\n");
        assert_eq!(joined("a=1\r\nmade=x\r\n", "a=1\r\nmade=x\r\n", "a=1\r\nmade=x\r\n", "a=1\r\n"), "a=1\r\n");
        // Nobody else was there.
        assert_eq!(joined("a=2\r\n", "a=1\r\n", "a=1\r\n", "a=1\r\n"), "a=2\r\n");
    }
}

fn before_file() -> String {
    join(&folder(), "settings-before.txt")
}

fn whole(bytes: &[u8]) -> bool {
    bytes.contains(&b'=') && !bytes.contains(&0)
}

/// At every start: what is sound now is there should the file ever be found empty.
pub fn note_sound() {
    if let Ok(bytes) = std::fs::read(file()).map_err(|_| ())
        && whole(&bytes)
        && std::fs::read(before_file()).ok().as_ref() != Some(&bytes)
    {
        _ = crate::base::keep(before_file(), &bytes);
    }
}

/// The parts of Dockt that can wear a style of their own: what they are called in the settings file, and in words.
/// What all of Dockt and each of its parts would wear, while a knob of the settings is in the hand.
static IN_HAND: std::sync::RwLock<Option<(Made, [Option<Made>; PARTS.len()])>> = std::sync::RwLock::new(None);

/// A style is in the hand and not kept yet; None: it was let go.
pub fn trying(settings: Option<&Settings>) {
    if let Ok(mut tried) = IN_HAND.write() {
        *tried = settings.map(|s| (s.worn(None), s.wears.clone()));
    }
}

pub const PARTS: [(&str, &str); 5] = [("dock", "Dock"), ("notch", "Notch"), ("panels", "Search and panels"), ("desk", "Desktop widgets"), ("menus", "Menus")];
pub const DOCK: usize = 0;
pub const NOTCH: usize = 1;
pub const PANELS: usize = 2;
pub const DESK: usize = 3;
pub const MENUS: usize = 4;

/// The style that is only tried on, and the chosen one it goes back to.
static TRIED: std::sync::Mutex<Option<(usize, usize)>> = std::sync::Mutex::new(None);
fn tried() -> Option<(usize, usize)> {
    TRIED.lock().ok().and_then(|t| *t)
}

/// Tries a style on over the chosen one, or takes it off again. True: something changed.
pub fn try_on(style: Option<usize>, own: usize) -> bool {
    let Ok(mut t) = TRIED.lock() else { return false };
    let new = style.filter(|s| *s != own).map(|s| (s, own));
    let other = *t != new;
    *t = new;
    other
}

fn corners(value: &str) -> [usize; 4] {
    let mut out = [0; 4];
    value.trim().split(',').take(4).enumerate().for_each(|(i, v)| out[i] = crate::corners::still(v.parse().unwrap_or(0)));
    out
}

impl Settings {
    /// The notch stands at the top; at the foot of the screen there is only the bar.
    pub fn notched(&self) -> bool {
        self.notch && self.top
    }

    /// Whether one of the bar's own things was taken off.
    pub fn hides(&self, what: &str) -> bool {
        self.hide.iter().any(|h| h == what)
    }

    pub fn load() -> Settings {
        let mut s = Settings::default();
        let mut old: Vec<String> = Vec::new();
        s.read.1 = s.text();
        let Ok(mut bytes) = crate::base::bytes_in(file()) else {
            s.offer();
            return s;
        };
        // The power went away while it was written: there is nothing in it. Then it is as it was at the last start.
        if !whole(&bytes)
            && let Ok(before) = std::fs::read(before_file())
            && whole(&before)
        {
            _ = crate::base::keep(file(), &before);
            bytes = before;
        }
        // The style in the words of the kit, which also knows every old name and every old number of a colour. A colour
        // chosen by hand counts more than the one an old name brings along, wherever its line stands.
        let mut own = Own::default();
        let (mut tone, mut dark, mut moved) = (String::new(), None, false);
        for line in String::from_utf8_lossy(&bytes).lines() {
            let Some((name, value)) = line.split_once('=') else { continue };
            let on = value == "1";
            match name {
                "top" => s.top = on,
                "replace" => s.replace = on,
                "dock" => s.dock = on,
                "dock_zoom" => s.dock_zoom = on,
                "dock_hide" => s.dock_hide = on,
                "made" => s.made = Made::read(value),
                key if key.starts_with("wears_") => {
                    if let Some(part) = PARTS.iter().position(|p| p.0 == &key[6..]) {
                        s.wears[part] = Made::read(value);
                    }
                }
                "dock_side" => s.dock_side = value.trim().parse().unwrap_or(0).min(2),
                "dock_on" => s.dock_on = value.trim().parse().unwrap_or(0),
                "dock_pin" => s.dock_pin = on,
                "oled" => s.oled = on,
                "live" => s.live = value.trim().into(),
                "dock_size" => s.dock_size = value.trim().parse().unwrap_or(46),
                "look" => {
                    own.line("kit_style", value);
                    moved = !STYLES.iter().any(|k| k.name == value.trim());
                }
                "colour" => tone = format!("kit_style_colour={value}"),
                "tone" if tone.is_empty() && value.trim() != "0" => tone = format!("kit_style_tone={value}"),
                "dark" => dark = match value.trim() { "1" => Some(true), "0" => Some(false), _ => None },
                "tests" => s.tests = on,
                "meters" => s.meters = on,
                "seconds" => s.seconds = on,
                "alt_tab" => s.alt_tab = on,
                "win_key" => s.win_key = on,
                "lyrics" => s.lyrics = on,
                "notes" => s.notes = on,
                "pill_all" => s.pill_all = on,
                "title" => s.title = on,
                "bar_flip" => s.bar_flip = on,
                "hide" => s.hide = value.split(',').map(|v| v.trim().to_string()).filter(|v| FIXED.iter().any(|f| f.0 == v)).collect(),
                "pill_small" => s.pill_small = value.trim().parse().unwrap_or(5).min(600),
                "pill_colour" => s.pill_colour = on,
                "player_sign" => s.player_sign = on,
                "motion" => s.motion = on,
                "second" => s.second = on,
                "night" => s.night = value.trim() == "1",
                "warm" => s.warm = value.trim().parse().unwrap_or(2).clamp(1, 3),
                "dock_grow" => s.dock_grow = value.trim().parse().unwrap_or(160).clamp(100, 220),
                "dock_gap" => s.dock_gap = value.trim().parse().unwrap_or(8).clamp(0, 32),
                "pack" if crate::packs::STYLES.iter().any(|p| p.0 == value.trim()) => s.pack = value.trim().into(),
                "pill_rest" => s.pill_rest = value.trim().parse().unwrap_or(30),
                "dock_sign" if ["windows", "search", "dockt", "image", "none"].contains(&value.trim()) => s.dock_sign = value.trim().into(),
                "language" => s.language = value.trim().into(),
                // How these three were kept before there was one list.
                "disk" | "network" | "uptime" if on => old.push(name.to_string()),
                "town" => s.town = value.trim().into(),
                "world" => s.world = value.trim().into(),
                "more" => {
                    s.more.clear();
                    for m in value.split(',').map(|m| merged(m.trim())).filter(|m| MORE.iter().any(|k| k.0 == *m)) {
                        if !s.more.iter().any(|have| have == m) {
                            s.more.push(m.into());
                        }
                    }
                }
                "tiles" => {
                    let tiles: Vec<String> = value.split(',').map(|t| merged(t.trim())).filter(|t| TILES.contains(t)).map(String::from).collect();
                    if tiles.len() == 4 {
                        s.tiles = tiles;
                    }
                }
                "left" => s.left = value.split(',').map(str::trim).filter(|m| !m.is_empty()).map(String::from).collect(),
                "order" => s.order = value.split(',').map(str::trim).filter(|m| !m.is_empty()).map(String::from).collect(),
                "language_seen" => s.language_seen = value.trim().parse().unwrap_or(0),
                "kit_seen" => s.kit_seen = value.trim().parse().unwrap_or(0),
                "tongue" => s.tongue = on,
                "tiling" => s.tiling = on,
                "pops" => s.pops = on,
                "notch" => s.notch = on,
                "board" => s.board = crate::board::Board::read(value).text(),
                "cursors" => s.cursors = on,
                "cursor" => s.cursor = value.trim().into(),
                "cursor_colour" => s.cursor_colour = u32::from_str_radix(value.trim(), 16).ok(),
                "cursor_size" => s.cursor_size = value.trim().parse().unwrap_or(100).clamp(100, 300),
                "minutes" => s.minutes = value.parse().unwrap_or(10).clamp(1, 600),
                "ring" => s.ring = value.parse().unwrap_or(0).min(3),
                "layout" => s.layout = value.trim().parse().ok().filter(|l| *l < crate::layout::LAYOUTS.len() || *l >= crate::layout::OWN).unwrap_or(crate::layout::GOLDEN),
                "tile_screens" => {
                    s.tile_screens = value.trim().split(';').filter_map(|p| p.split_once(':')).filter_map(|(k, l)| Some((k.parse().ok()?, l.parse().ok()))).collect();
                }
                // One gap for everything, as it was up to test.285.
                // Ten was what it was at first: nobody chose it.
                "tile_gap" => s.tile_pads = vec![(0, [value.trim().parse().ok().filter(|g| *g != 10).unwrap_or(PAD_USUAL).min(PAD_MOST); 5])],
                "tile_pads" => {
                    let read = |p: &str| {
                        let (key, all) = p.split_once(':')?;
                        let all: Vec<u32> = all.split(',').filter_map(|n| n.parse().ok()).map(|n: u32| n.min(PAD_MOST)).collect();
                        Some((key.parse().ok()?, all.try_into().ok()?))
                    };
                    let pads: Vec<(u32, [u32; 5])> = value.trim().split(';').filter_map(read).collect();
                    if pads.iter().any(|p| p.0 == 0) {
                        s.tile_pads = pads;
                    }
                }
                "tile_drag" => s.tile_drag = value.trim().parse().unwrap_or(0).min(2),
                "tile_speed" => s.tile_speed = value.trim().parse().unwrap_or(2).min(3),
                "tile_join_at" => s.tile_join_at = value.trim().parse().unwrap_or(0).min(2),
                "tile_fill" => s.tile_fill = on,
                "tile_handle" => s.tile_handle = on,
                "tile_line" => s.tile_line = value.trim().parse().unwrap_or(1).min(2),
                "tile_float" => s.tile_float = value.trim().split('|').filter(|p| !p.is_empty()).map(|p| p.to_lowercase()).collect(),
                "tile_big" => s.tile_big = value.trim().to_lowercase(),
                "tile_join" => s.tile_join = on,
                "tile_alone" => s.tile_alone = on,
                "tile_keys" => {
                    for (i, k) in value.trim().split(',').enumerate().take(s.tile_keys.len()) {
                        if let Some((a, b)) = k.split_once('+').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))) {
                            s.tile_keys[i] = (a, b);
                        }
                    }
                }
                "tile_keys_on" => s.tile_keys_on = on,
                "tile_used" => s.tile_used = on,
                "aside" => s.aside = on,
                "corners" => s.corners = corners(value),
                "corner_screens" => s.corner_screens = value.trim().split(';').filter_map(|p| p.split_once(':')).filter_map(|(k, c)| Some((k.parse().ok()?, corners(c)))).collect(),
                "corner_apps" => s.corner_apps = value.trim().split('|').filter_map(|a| a.split_once('>')).map(|(id, name)| (id.into(), name.into())).collect(),
                "corner_key" => s.corner_key = value.trim().parse().unwrap_or(0).min(4),
                "fit" => s.fit.iter_mut().zip(&crate::fit::FITS).zip(value.split(',')).for_each(|((to, f), v)| if let Ok(v) = v.trim().parse::<i32>() { *to = if v == -1 { f.usual } else { v.clamp(f.least, f.most) } }),
                "near" => s.near = value.split(',').map(|n| n.trim().to_string()).filter(|n| MORE.iter().any(|m| m.0 == *n)).take(2).collect(),
                "rate" => s.rate = value.trim().to_lowercase(),
                _ => {}
            }
        }
        // Whoever never chose another layout has the golden spiral from now on.
        let text = String::from_utf8_lossy(&bytes);
        if text.contains("\ntile_keys_on=") && !text.contains("\ngolden=1") {
            let new = |l: &mut usize| if *l == 0 { *l = crate::layout::GOLDEN };
            new(&mut s.layout);
            s.tile_screens.iter_mut().filter_map(|t| t.1.as_mut()).for_each(new);
        }
        if text.contains("\ntile_keys=") && !text.contains("\nwin_keys=1") {
            crate::tile::renew(&mut s.tile_keys);
        }
        s.more.extend(old);
        if let Some((key, value)) = tone.split_once('=') {
            own.line(key, value);
        }
        (s.look, s.colour, s.dark) = (crate::kit::find(&own.look).map_or(0, |f| f.0), own.colour, dark.or(own.dark));
        s.settle();
        s.read = (text.into_owned(), s.text());
        if moved {
            s.save();
        }
        if s.offer() {
            s.save();
        }
        if let Some((tried, _)) = tried() {
            s.look = tried;
        }
        s
    }

    /// Who writes in more than one language finds the keyboard's language on the bar, once; taken off, it stays off.
    fn offer(&mut self) -> bool {
        if self.tongue {
            return false;
        }
        self.tongue = true;
        if crate::system::keyboards() > 1 && !self.has("keyboard") {
            self.more.insert(0, "keyboard".into());
        }
        true
    }

    /// Whether the style is shared with the other programs. Tests keep to themselves unless they say where.
    fn shares() -> bool {
        std::env::var_os("DOCKT_FOLDER").is_none() || std::env::var_os("KASHKOOL_STYLE").is_some()
    }

    /// The style in the words that all the programs know.
    fn own(&self) -> Own {
        Own { look: self.style().name.into(), colour: self.colour, dark: self.dark, follow: true, seen: self.kit_seen, made: self.made.clone() }
    }

    pub fn style(&self) -> &'static crate::kit::Style {
        &STYLES[self.look.min(STYLES.len() - 1)]
    }

    /// Dockt is the standard: the style chosen here is told to the others. One that was made universal elsewhere and
    /// is not taken yet is never written over.
    pub fn tell(&self) {
        if !Settings::shares() {
            return;
        }
        let mut own = self.own();
        match crate::kit::Shared::read() {
            Some(s) if s.stamp != self.kit_seen || (s.look == own.look && s.colour == own.colour && s.dark == own.dark && s.made.as_ref() == own.worn()) => {}
            _ => {
                let (colour, dark) = (own.colour, own.dark);
                own.tuned(colour, dark, true);
            }
        }
    }

    /// Takes a style that was made universal in another program. True: it is another one now, and saved.
    pub fn take(&mut self) -> bool {
        if !Settings::shares() {
            return false;
        }
        let Some(shared) = crate::kit::Shared::read().filter(|s| s.stamp != self.kit_seen) else { return false };
        let mut own = self.own();
        own.take();
        self.kit_seen = shared.stamp;
        (self.look, self.colour, self.dark) = (crate::kit::find(&own.look).map_or(self.look, |f| f.0), own.colour, own.dark);
        self.made = own.made;
        self.save();
        true
    }

    /// Takes the language that was chosen in another of our programs since the last look. True: saved with it.
    pub fn take_language(&mut self) -> bool {
        if !Settings::shares() {
            return false;
        }
        let Some(language) = crate::tongue::news(&mut self.language_seen) else { return false };
        self.language = language.into();
        self.save();
        true
    }

    /// A language was chosen here: our other programs take it too.
    pub fn choose_language(&mut self, language: &str) {
        self.language = language.into();
        if Settings::shares() {
            crate::tongue::chose(language, "Dockt", &mut self.language_seen);
        }
    }

    /// "Make it universal": all the programs take the style that is chosen here.
    pub fn universal(&mut self) {
        if !Settings::shares() {
            return;
        }
        let mut own = self.own();
        own.universal("Dockt");
        self.kit_seen = own.seen;
        self.save();
    }

    /// What a part of Dockt wears (`PARTS`), or all of it: as a style someone made, also where it is one of the eight.
    pub fn worn(&self, part: Option<usize>) -> Made {
        if let Some(own) = part.and_then(|p| self.wears[p].clone()) {
            return own;
        }
        let base = self.style().name;
        Made { base: base.into(), colour: self.colour, dark: self.dark, ..self.made.clone().filter(|m| m.base == base).unwrap_or_default() }
    }

    /// Gives a part its own style, or all of Dockt another one: the parts with a style of their own keep it.
    pub fn wear(&mut self, part: Option<usize>, made: Made) {
        if let Some(part) = part {
            self.wears[part] = Some(made);
            return;
        }
        (self.look, self.colour, self.dark) = (crate::kit::find(&made.base).map_or(0, |f| f.0), made.colour, made.dark);
        let plain = Made { base: made.base.clone(), colour: made.colour, dark: made.dark, ..Default::default() };
        self.made = (made != plain).then_some(made);
    }

    /// The theme of one part: its own style where it has one. While a style is being made, the one in the hand.
    pub fn theme_of(&self, part: usize) -> Theme {
        if let Ok(tried) = IN_HAND.read()
            && let Some((whole, wears)) = tried.as_ref()
        {
            return self.theme_made(wears[part].as_ref().unwrap_or(whole));
        }
        self.wears[part].as_ref().map_or_else(|| self.theme(), |made| self.theme_made(made))
    }

    /// The theme of a style someone made.
    pub fn theme_made(&self, made: &Made) -> Theme {
        let mut own = Own { seen: self.kit_seen, ..Default::default() };
        own.chose_made(made, false);
        Theme { font: if own.style().mono { "Cascadia Mono".into() } else { String::new() }, own, ..Default::default() }
    }

    /// Puts a widget on the bar or takes it off.
    pub fn turn(&mut self, more: &str, on: bool) {
        self.more.retain(|m| m != more);
        if on {
            self.more.push(more.into());
            match more {
                "world" if self.world.is_empty() => self.world = WORLD[0].0.into(),
                _ => {}
            }
        } else {
            match more {
                "weather" => self.town.clear(),
                "rate" => self.rate.clear(),
                "world" => self.world.clear(),
                _ => {}
            }
        }
    }

    /// The three widgets that need a word to work are on the list exactly when they have theirs, and nothing is twice.
    fn settle(&mut self) {
        for (name, has) in [("weather", !self.town.is_empty()), ("rate", !self.rate.is_empty()), ("world", !self.world.is_empty())] {
            if has && !self.has(name) {
                self.more.insert(0, name.into());
            } else if !has {
                self.more.retain(|m| m != name);
            }
        }
        let mut seen: Vec<String> = Vec::new();
        self.more.retain(|m| if seen.contains(m) { false } else { seen.push(m.clone()); true });
    }

    /// What others changed in the file since it was read here, and what was not touched here, stays theirs: the settings
    /// lie open while the notch, a key or a menu turn something.
    pub fn save(&mut self) {
        self.settle();
        let now = std::fs::read(file()).ok().filter(|b| whole(b)).map(|b| String::from_utf8_lossy(&b).into_owned());
        let own = self.text();
        let all = now.map_or_else(|| own.clone(), |now| joined(&own, &self.read.1, &self.read.0, &now));
        _ = crate::base::keep(file(), all);
        self.read = (own.clone(), own);
        self.tell();
    }

    /// All of it as it is written down.
    fn text(&mut self) -> String {
        // A style that is only tried on is written nowhere.
        let worn = self.look;
        if let Some((tried, own)) = tried()
            && tried == worn
        {
            self.look = own;
        }
        let dark = match self.dark { Some(true) => "1", Some(false) => "0", None => "" };
        let b = |v: bool| v as u8;
        let text = format!(
            "live={}\r\ntiles={}\r\noled={}\r\ntop={}\r\ndock={}\r\ndock_zoom={}\r\ndock_hide={}\r\ndock_side={}\r\ndock_on={}\r\ndock_pin={}\r\ndock_size={}\r\nreplace={}\r\nlook={}\r\ndark={dark}\r\ntests={}\r\nmeters={}\r\nseconds={}\r\nalt_tab={}\r\nwin_key={}\r\nlyrics={}\r\nnotes={}\r\npill_all={}\r\ntitle={}\r\nbar_flip={}\r\nhide={}\r\npill_small={}\r\npill_colour={}\r\ndock_sign={}\r\nlanguage={}\r\ntown={}\r\nworld={}\r\nmore={}\r\nleft={}\r\ngolden=1\r\nwin_keys=1\r\nrate={}\r\nnear={}\r\nfit={}\r\ncolour={}\r\nplayer_sign={}\r\nmotion={}\r\npill_rest={}\r\nsecond={}\r\npack={}\r\ndock_grow={}\r\ndock_gap={}\r\nwarm={}\r\nnight={}\r\norder={}\r\nlanguage_seen={}\r\nkit_seen={}\r\ntongue={}\r\ntiling={}\r\nlayout={}\r\npops={}\r\ncursors={}\r\nnotch={}\r\nminutes={}\r\nring={}\r\nboard={}\r\ncursor={}\r\ncursor_colour={}\r\ncursor_size={}\r\ntile_screens={}\r\ntile_pads={}\r\ntile_drag={}\r\ntile_speed={}\r\ntile_join_at={}\r\ntile_fill={}\r\ntile_float={}\r\ntile_big={}\r\ntile_join={}\r\ntile_alone={}\r\ntile_keys={}\r\ntile_keys_on={}\r\ntile_used={}\r\naside={}\r\ncorners={}\r\ncorner_key={}\r\ncorner_screens={}\r\ncorner_apps={}\r\n",
            self.live, self.tiles.join(","), b(self.oled), b(self.top), b(self.dock), b(self.dock_zoom), b(self.dock_hide), self.dock_side, self.dock_on, b(self.dock_pin), self.dock_size, b(self.replace), self.style().name, b(self.tests), b(self.meters), b(self.seconds), b(self.alt_tab), b(self.win_key), b(self.lyrics), b(self.notes), b(self.pill_all), b(self.title), b(self.bar_flip), self.hide.join(","), self.pill_small, b(self.pill_colour), self.dock_sign, self.language, self.town, self.world, self.more.join(","), self.left.join(","), self.rate, self.near.join(","), self.fit.map(|v| v.to_string()).join(",")
            , self.colour.map(|c| format!("{c:06X}")).unwrap_or_default(), b(self.player_sign), b(self.motion), self.pill_rest, b(self.second), self.pack, self.dock_grow, self.dock_gap, self.warm, b(self.night), self.order.join(","), self.language_seen, self.kit_seen, b(self.tongue), b(self.tiling), self.layout, b(self.pops), b(self.cursors), b(self.notch), self.minutes, self.ring, self.board, self.cursor, self.cursor_colour.map(|c| format!("{c:06X}")).unwrap_or_default(), self.cursor_size
            , self.tile_screens.iter().map(|(k, l)| format!("{k}:{}", l.map_or("off".into(), |l| l.to_string()))).collect::<Vec<_>>().join(";"), self.tile_pads.iter().map(|(k, p)| format!("{k}:{}", p.map(|n| n.to_string()).join(","))).collect::<Vec<_>>().join(";"), self.tile_drag, self.tile_speed, self.tile_join_at, b(self.tile_fill), self.tile_float.join("|"), self.tile_big, b(self.tile_join), b(self.tile_alone), self.tile_keys.iter().map(|(a, k)| format!("{a}+{k}")).collect::<Vec<_>>().join(","), b(self.tile_keys_on), b(self.tile_used || self.tiling), b(self.aside), self.corners.map(|c| c.to_string()).join(","), self.corner_key
            , self.corner_screens.iter().map(|(k, c)| format!("{k}:{}", c.map(|c| c.to_string()).join(","))).collect::<Vec<_>>().join(";"), self.corner_apps.iter().map(|(id, name)| format!("{id}>{name}")).collect::<Vec<_>>().join("|"));
        let made: String = self.made.iter().map(|m| format!("made={}\r\n", m.line())).chain(self.wears.iter().zip(PARTS).filter_map(|(w, p)| Some(format!("wears_{}={}\r\n", p.0, w.as_ref()?.line())))).collect();
        self.look = worn;
        text + &format!("tile_handle={}\r\ntile_line={}\r\n", self.tile_handle as u8, self.tile_line) + &made
    }

    /// What the corners of this screen do.
    pub fn corners_of(&self, screen: u32) -> [usize; 4] {
        self.corner_screens.iter().find(|s| s.0 == screen).map_or(self.corners, |s| s.1)
    }

    /// Gives a corner of a screen something to do. With a single screen (`only`) it is what every screen gets.
    pub fn corner_set(&mut self, screen: u32, only: bool, corner: usize, does: usize) {
        let mut now = self.corners_of(screen);
        now[corner] = does;
        if only {
            self.corners = now;
            self.corner_screens.retain(|s| s.0 != screen);
        } else {
            self.corner_screens.retain(|s| s.0 != screen);
            self.corner_screens.push((screen, now));
        }
    }

    /// The number for a corner that opens this program. A place no corner uses any more is taken again.
    pub fn corner_app(&mut self, id: &str, name: &str) -> usize {
        let clean = |t: &str| t.replace(['|', '>', '\r', '\n'], " ");
        let app = (clean(id), clean(name));
        let used = |n: usize| self.corners.contains(&n) || self.corner_screens.iter().any(|s| s.1.contains(&n));
        let i = match self.corner_apps.iter().position(|a| *a == app) {
            Some(i) => i,
            None => (0..self.corner_apps.len()).find(|i| !used(crate::corners::APP + i)).unwrap_or(self.corner_apps.len()),
        };
        if i == self.corner_apps.len() { self.corner_apps.push(app) } else { self.corner_apps[i] = app }
        crate::corners::APP + i
    }

    /// The gaps of a screen, or those of all, to change. A screen gets gaps of its own by it.
    pub fn pads(&mut self, screen: Option<u32>) -> &mut [u32; 5] {
        let key = screen.unwrap_or(0);
        if screen.is_none() {
            // Changed for all: none keeps something else.
            self.tile_pads.retain(|p| p.0 == 0);
        }
        let i = self.tile_pads.iter().position(|p| p.0 == key).unwrap_or_else(|| {
            let now = crate::tile::pads_of(&self.tile_pads, key);
            self.tile_pads.push((key, now));
            self.tile_pads.len() - 1
        });
        &mut self.tile_pads[i].1
    }

    /// All of the tiling as it is at first. Whether it is on stays, and so do the layouts drawn by hand.
    pub fn tile_reset(&mut self) {
        let first = Settings::default();
        let on = self.tiling;
        (self.layout, self.tile_screens, self.tile_pads, self.tile_drag, self.tile_speed, self.tile_join_at, self.tile_fill, self.tile_handle, self.tile_line) = (first.layout, first.tile_screens, first.tile_pads, first.tile_drag, first.tile_speed, first.tile_join_at, first.tile_fill, first.tile_handle, first.tile_line);
        (self.tile_float, self.tile_big, self.tile_join, self.tile_alone, self.tile_keys, self.tile_keys_on, self.tiling) = (first.tile_float, first.tile_big, first.tile_join, first.tile_alone, first.tile_keys, first.tile_keys_on, on);
    }

    /// Gives a screen (none: all of them) a layout, or takes it out of the tiling. Tiling goes on by it.
    pub fn lay_on(&mut self, screen: Option<u32>, layout: Option<usize>) {
        let Some(key) = screen else {
            if let Some(layout) = layout {
                (self.tiling, self.layout) = (true, layout);
                self.tile_screens.clear();
            } else {
                self.tiling = false;
            }
            return;
        };
        if layout.is_some() && !self.tiling {
            // The first screen that is turned on by itself: the others stay as they are.
            self.tile_screens = crate::tile::screens().iter().map(|s| (s.1, None)).collect();
            self.tiling = true;
        }
        self.tile_screens.retain(|s| s.0 != key);
        self.tile_screens.push((key, layout));
        // None is left: tiling is off, and the next time it is on it is on everywhere.
        let all = crate::tile::screens();
        if all.iter().all(|s| self.tile_screens.iter().any(|t| t.0 == s.1 && t.1.is_none())) {
            self.tiling = false;
            self.tile_screens.clear();
        }
    }

    /// All the numbers of the dock and the notch, as `fit` counts them.
    pub fn fits(&self) -> [i32; crate::fit::ALL] {
        let mut all = self.fit;
        (all[crate::fit::SIZE], all[crate::fit::GAP]) = ((self.dock_size as i32).clamp(28, 96), self.dock_gap as i32);
        all[crate::fit::GROW] = if self.dock_zoom { self.dock_grow as i32 } else { 100 };
        all
    }

    pub fn set_fit(&mut self, which: usize, value: i32) {
        match which {
            crate::fit::SIZE => self.dock_size = value as u32,
            crate::fit::GAP => self.dock_gap = value as u32,
            crate::fit::GROW => (self.dock_zoom, self.dock_grow) = (value > 100, value.max(100) as u32),
            _ => self.fit[which] = value,
        }
    }

    pub fn has(&self, more: &str) -> bool {
        self.more.iter().any(|m| m == more) || self.tiles.iter().any(|m| m == more)
    }

    /// Whether something shows this, on the bar or on the board of the notch, so that it has to be known.
    pub fn uses(&self, more: &str) -> bool {
        self.has(more) || self.notched() && (self.near.iter().any(|p| p == more) || self.board.split(['+', '/', '|']).any(|p| p == more))
    }

    /// What some parts need before they can say anything: a city, a pair of currencies, a second town.
    pub fn prepare(&mut self, more: &str) {
        match more {
            "weather" | "sun" | "prayer" if self.town.is_empty() => self.town = "Riyadh".into(),
            "rate" if self.rate.is_empty() => self.rate = "usd sar".into(),
            "world" if self.world.is_empty() => self.world = WORLD[0].0.into(),
            _ => {}
        }
    }

    /// How the bar and the dock of this style are built, beyond their colours.
    pub fn way(&self) -> Way {
        match self.style().shape {
            Shape::Mac => Way::Mac,
            Shape::Linux => Way::Tiling,
            _ => Way::Islands,
        }
    }

    /// The whole Mac feeling: one bar across the screen, panels like its control centre.
    pub fn mac(&self) -> bool {
        self.style().shape == Shape::Mac
    }

    pub fn theme(&self) -> Theme {
        let own = self.own();
        Theme { font: if own.style().mono { "Cascadia Mono".into() } else { String::new() }, own, ..Default::default() }
    }
}
