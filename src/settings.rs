//! Settings: one small text file. Unknown lines are ignored, so an older version can read a newer file.
use crate::base::*;
use crate::look::{Style, Theme};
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

/// Whole looks: a name, the shapes, the colours, dark or as Windows, and how much one sees through the islands.
pub const LOOKS: [(&str, Style, usize, Option<bool>, usize); 66] = [
    ("Windows", Style::Windows, 0, None, 0),
    ("Mac", Style::Mac, 0, Some(true), 7),
    ("Liquid", Style::Windows, 7, Some(true), 8),
    ("Aero", Style::Aero, 10, None, 3),
    ("Vista", Style::Aero, 11, Some(true), 3),
    ("Sand", Style::Windows, 2, None, 1),
    ("Rose", Style::Mac, 3, None, 1),
    ("Forest", Style::Windows, 4, None, 1),
    ("Ocean", Style::Mac, 5, None, 1),
    ("Lavender", Style::Mac, 6, None, 1),
    ("Graphite", Style::Windows, 1, None, 1),
    ("Midnight", Style::Mac, 7, Some(true), 2),
    ("Black", Style::Windows, 8, Some(true), 1),
    ("Sunset", Style::Mac, 12, None, 1),
    ("Mint", Style::Windows, 13, None, 1),
    ("Coffee", Style::Windows, 14, Some(true), 1),
    ("Neon", Style::Mac, 15, Some(true), 2),
    ("Glass", Style::Windows, 0, None, 3),
    ("Terminal", Style::Kashkool, 8, Some(true), 1),
    ("Kashkool", Style::Kashkool, 9, None, 1),
    // These two take their colour from the picture on the desktop.
    ("Wallpaper", Style::Mac, 0, None, 1),
    ("Wall glass", Style::Windows, 0, None, 3),
    // Black: true black, so those pixels of an OLED screen are off.
    ("Pure black", Style::Windows, 16, Some(true), 1),
    ("Black glass", Style::Mac, 16, Some(true), 3),
    ("Charcoal", Style::Mac, 16, Some(true), 1),
    ("Black ice", Style::Windows, 17, Some(true), 1),
    ("Black gold", Style::Mac, 18, Some(true), 1),
    ("Black rose", Style::Mac, 19, Some(true), 1),
    ("Black mint", Style::Windows, 20, Some(true), 1),
    ("Black lines", Style::Kashkool, 16, Some(true), 1),
    // White.
    ("Pure white", Style::Windows, 21, Some(false), 1),
    ("White glass", Style::Mac, 21, Some(false), 3),
    ("Milk", Style::Mac, 21, Some(false), 1),
    ("Paper", Style::Windows, 22, Some(false), 1),
    ("Snow", Style::Mac, 23, Some(false), 1),
    ("Frost", Style::Windows, 23, Some(false), 2),
    ("White lines", Style::Kashkool, 21, Some(false), 1),
    // In the way of other desktops, and colour sets many people know.
    ("Sequoia", Style::Mac, 24, None, 3),
    ("GNOME", Style::Mac, 25, None, 1),
    ("Plasma", Style::Windows, 26, None, 1),
    ("Ubuntu", Style::Mac, 27, Some(true), 1),
    ("Nord", Style::Windows, 28, Some(true), 1),
    ("Dracula", Style::Mac, 29, Some(true), 1),
    ("Catppuccin", Style::Mac, 30, Some(true), 1),
    ("Gruvbox", Style::Windows, 31, Some(true), 1),
    ("Tokyo Night", Style::Mac, 32, Some(true), 2),
    ("Solarized", Style::Windows, 33, None, 1),
    ("Rose Pine", Style::Mac, 34, Some(true), 1),
    // Frosted glass: the desktop far blurred behind a dark or light pane with one thin bright line. Clear lets more through.
    ("Frosted", Style::Mac, 35, None, 4),
    ("Clear", Style::Mac, 35, None, 5),
    ("Smoke", Style::Mac, 35, Some(true), 4),
    ("Clear smoke", Style::Mac, 35, Some(true), 5),
    ("Milk glass", Style::Mac, 35, Some(false), 4),
    ("Clear milk", Style::Mac, 35, Some(false), 5),
    ("Wall frost", Style::Mac, 35, None, 4),
    ("Ocean glass", Style::Mac, 5, None, 4),
    ("Rose glass", Style::Mac, 3, None, 4),
    ("Forest glass", Style::Mac, 4, None, 4),
    ("Lavender glass", Style::Mac, 6, None, 4),
    ("Sunset glass", Style::Mac, 12, None, 4),
    ("Mint glass", Style::Mac, 13, None, 4),
    ("Midnight glass", Style::Mac, 7, Some(true), 4),
    ("Neon glass", Style::Mac, 15, Some(true), 5),
    ("Gold glass", Style::Mac, 18, Some(true), 4),
    // As the desktops of Linux that lay windows out like tiles.
    ("Tiling", Style::Windows, 32, Some(true), 1),
    // The look Dockt starts with: dark glass capsules, whatever Windows is set to.
    ("Island", Style::Mac, 35, Some(true), 6),
];

/// How the bar and the dock are built: as islands; as one clear strip from edge to edge; as a black strip over a
/// round dash; as panels that float a little off the edge; or as flat tiles with a line of colour around them.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Way {
    Islands,
    Mac,
    Gnome,
    Plasma,
    Tiling,
}

/// Looks that differed from another only in their colour. They are no longer offered: the colour is a choice of its
/// own now. Each names the look that stands in for it and the colour (a place in the palettes) it brings along.
pub const MERGED: [(&str, &str, usize); 52] = [
    ("Vista", "Aero", 11), ("Sand", "Windows", 2), ("Rose", "Windows", 3), ("Forest", "Windows", 4),
    ("Ocean", "Windows", 5), ("Lavender", "Windows", 6), ("Graphite", "Windows", 1), ("Black", "Pure black", 8),
    ("Sunset", "Windows", 12), ("Mint", "Windows", 13), ("Coffee", "Midnight", 14), ("Neon", "Midnight", 15),
    ("Glass", "Liquid", 0), ("Wall glass", "Liquid", 0), ("Black glass", "Pure black", 0), ("Charcoal", "Pure black", 0),
    ("Black ice", "Pure black", 17), ("Black gold", "Pure black", 18), ("Black rose", "Pure black", 19), ("Black mint", "Pure black", 20),
    ("Black lines", "Terminal", 16), ("White glass", "Pure white", 0), ("Milk", "Pure white", 0), ("Paper", "Pure white", 22),
    ("Snow", "Pure white", 23), ("Frost", "Pure white", 23), ("White lines", "Kashkool", 21), ("Sequoia", "Mac", 24),
    ("KDE", "Plasma", 0), ("Ubuntu", "Midnight", 27), ("Nord", "Midnight", 28),
    ("Dracula", "Midnight", 29), ("Catppuccin", "Midnight", 30), ("Gruvbox", "Midnight", 31), ("Tokyo Night", "Midnight", 32),
    ("Solarized", "Windows", 33), ("Rose Pine", "Midnight", 34), ("Clear", "Frosted", 0), ("Smoke", "Frosted", 0),
    ("Clear smoke", "Frosted", 0), ("Milk glass", "Frosted", 0), ("Clear milk", "Frosted", 0), ("Wall frost", "Frosted", 0),
    ("Ocean glass", "Frosted", 5), ("Rose glass", "Frosted", 3), ("Forest glass", "Frosted", 4), ("Lavender glass", "Frosted", 6),
    ("Sunset glass", "Frosted", 12), ("Mint glass", "Frosted", 13), ("Midnight glass", "Frosted", 7), ("Neon glass", "Frosted", 15),
    ("Gold glass", "Frosted", 18),
];

/// The colours offered beside the looks: places in the palettes. 0 is the look's own.
pub const TONES: [usize; 11] = [0, 5, 3, 4, 6, 12, 13, 2, 14, 15, 18];

/// Where the look Dockt starts with stands in `LOOKS`.
pub const ISLAND: usize = LOOKS.len() - 1;

/// The strongest colour of the picture on the desktop. None: there is no picture, or it is all grey.
/// Looked at again only when the picture is another one, or was changed.
pub fn wallpaper() -> Option<u32> {
    use std::sync::Mutex;
    static LAST: Mutex<(String, Option<std::time::SystemTime>, Option<u32>)> = Mutex::new((String::new(), None, None));
    let file = reg_text("Control Panel\\Desktop", "WallPaper").unwrap_or_default();
    // What is really seen on the desktop counts, also when a moving wallpaper lies over the picture.
    let shown = crate::glass::shown();
    if file.is_empty() && shown.is_none() {
        return None;
    }
    let changed = std::fs::metadata(&file).and_then(|m| m.modified()).ok();
    let path = format!("{file}|{}", shown.as_ref().map_or(0, |s| s.0));
    let mut last = LAST.lock().ok()?;
    if last.0 == path && last.1 == changed {
        return last.2;
    }
    let picture = match &shown {
        Some((_, p)) => {
            let by = (p.width as usize / 64).max(1);
            Picture { pixels: crate::glass::smaller(&p.pixels, p.width as usize, p.height as usize, by), ..Default::default() }
        }
        None => crate::tasks::small(&file, 64),
    };
    // Colours are sorted by their place on the colour wheel; the fullest slice wins, counting strong colours for more.
    let mut slices = [(0f32, 0f32, 0f32, 0f32); 18];
    for p in picture.pixels.chunks_exact(4) {
        let (b, g, r) = (p[0] as f32 / 255., p[1] as f32 / 255., p[2] as f32 / 255.);
        let (most, least) = (r.max(g).max(b), r.min(g).min(b));
        let spread = most - least;
        if spread < 0.12 || most < 0.2 {
            continue;
        }
        let turn = if most == r { ((g - b) / spread).rem_euclid(6.) } else if most == g { (b - r) / spread + 2. } else { (r - g) / spread + 4. };
        let weight = spread * spread * most;
        let slice = &mut slices[((turn * 3.) as usize).min(17)];
        *slice = (slice.0 + weight, slice.1 + r * weight, slice.2 + g * weight, slice.3 + b * weight);
    }
    let best = slices.iter().copied().fold((0., 0., 0., 0.), |a, b| if b.0 > a.0 { b } else { a });
    let found = (best.0 > 2.).then(|| {
        let part = |v: f32| ((v / best.0).clamp(0., 1.) * 255.) as u32;
        part(best.1) << 16 | part(best.2) << 8 | part(best.3)
    });
    *last = (path, changed, found);
    found
}

/// What the bar always shows unless it is taken off: its name in the settings, its words, its sign.
pub const FIXED: [(&str, &str, u16); 7] = [("song", "Now playing", 0xE8D6), ("arrow", "Background apps", 0xE70D), ("network", "Network", 0xE701), ("sound", "Sound", 0xE767), ("battery", "Battery", 0xE83F), ("date", "Date", 0xE787), ("clock", "Clock", 0xE823)];

#[derive(Clone, Debug)]
pub struct Settings {
    /// The dock at the bottom of the screen: there at all, its signs grow under the mouse, it hides until the mouse
    /// comes, and how big a sign is.
    pub dock: bool,
    pub dock_zoom: bool,
    pub dock_hide: bool,
    /// Care for an OLED screen: still things move a pixel now and then and dim when the PC is left alone.
    pub oled: bool,
    /// The moving wallpaper: one of `live::SCENES`, "video:" and a path, or nothing for none.
    pub live: String,
    pub dock_size: u32,
    /// The bar is at the top of the screen, not at the bottom.
    pub top: bool,
    /// Windows' own taskbar is put away while this program runs.
    pub replace: bool,
    /// Which of `LOOKS`.
    pub look: usize,
    /// The look this copy had before it was moved to the starting look, once. Empty: none to go back to.
    pub before: String,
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
    /// The colour chosen beside the look: a place in the palettes, 0 for the look's own.
    pub tone: usize,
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
    /// Window tiling, and which of its layouts.
    pub tiling: bool,
    /// The notes for the sound, the language, the screens and what arrives are this program's, not Windows' own.
    pub pops: bool,
    /// One notch in the middle of the top edge in place of the bar's pieces.
    pub notch: bool,
    /// How many minutes one press on the timer gives, and how it rings: 0 bell, 1 soft, 2 clear, 3 without a sound.
    pub minutes: u32,
    pub ring: u32,
    /// The mouse cursors of the style, in the place of Windows' own. Off until the person turns them on: neither a new
    /// copy, nor an update, nor another style ever changes the person's own cursor.
    pub cursors: bool,
    pub layout: usize,
    /// The keyboard's language was offered on the bar once already.
    pub tongue: bool,
    /// Two kinds of money, as "usd sar": what one of the first is worth in the second. Empty: none.
    pub rate: String,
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
        Settings { warm: 2, dock_grow: 160, dock_gap: 8, pack: String::new(), second: true, pill_rest: 30, motion: true, top: true, dock: true, dock_zoom: true, dock_hide: false, oled: false, live: String::new(), dock_size: 46, replace: true, look: ISLAND, before: String::new(), dark: None, tests: true, meters: true, seconds: false, alt_tab: true, win_key: true, language: String::new(), lyrics: true, notes: true, pill_all: false, title: false, dock_sign: "windows".into(), bar_flip: false, tone: 0, player_sign: false, hide: Vec::new(), pill_small: 5, pill_colour: false, town: String::new(), world: String::new(), more: Vec::new(), tiles: TILES[..4].iter().map(|t| t.to_string()).collect(), left: Vec::new(), order: Vec::new(), kit_seen: 0, tongue: false, pops: true, notch: true, minutes: 10, ring: 0, cursors: false, tiling: false, layout: 0, rate: String::new() }
    }
}

fn file() -> String {
    join(&folder(), "settings.txt")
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
        let Ok(bytes) = std::fs::read(file()) else {
            s.offer();
            return s;
        };
        // A file from before there was the starting look names the look in the old way: none meant the first.
        let (mut moved, mut named) = (false, false);
        let mut fused: Option<(usize, Option<bool>)> = None;
        for line in String::from_utf8_lossy(&bytes).lines() {
            let Some((name, value)) = line.split_once('=') else { continue };
            let on = value == "1";
            match name {
                "top" => s.top = on,
                "replace" => s.replace = on,
                "dock" => s.dock = on,
                "dock_zoom" => s.dock_zoom = on,
                "dock_hide" => s.dock_hide = on,
                "oled" => s.oled = on,
                "live" => s.live = value.trim().into(),
                "dock_size" => s.dock_size = value.trim().parse().unwrap_or(46),
                "look" => {
                    // A look that was given another name keeps being chosen.
                    let name = match value.trim() { "Onyx" => "Charcoal", other => other };
                    // A look that only was another colour of a look becomes that look with its colour.
                    let name = match MERGED.iter().find(|m| m.0 == name) {
                        Some((_, stands, tone)) => {
                            fused = Some((*tone, LOOKS.iter().find(|l| l.0 == name).and_then(|l| l.3)));
                            *stands
                        }
                        None => name,
                    };
                    s.look = LOOKS.iter().position(|l| l.0 == name).unwrap_or(0);
                    named = true;
                }
                "island" => moved = true,
                "before" => s.before = value.trim().into(),
                "dark" => s.dark = match value { "1" => Some(true), "0" => Some(false), _ => None },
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
                "tone" => s.tone = value.trim().parse().unwrap_or(0),
                "hide" => s.hide = value.split(',').map(|v| v.trim().to_string()).filter(|v| FIXED.iter().any(|f| f.0 == v)).collect(),
                "pill_small" => s.pill_small = value.trim().parse().unwrap_or(5).min(600),
                "pill_colour" => s.pill_colour = on,
                "player_sign" => s.player_sign = on,
                "motion" => s.motion = on,
                "second" => s.second = on,
                "warm" => s.warm = value.trim().parse().unwrap_or(2).clamp(1, 3),
                "dock_grow" => s.dock_grow = value.trim().parse().unwrap_or(160).clamp(110, 220),
                "dock_gap" => s.dock_gap = value.trim().parse().unwrap_or(8).clamp(2, 24),
                "pack" if crate::packs::STYLES.iter().any(|p| p.0 == value.trim()) => s.pack = value.trim().into(),
                "pill_rest" => s.pill_rest = value.trim().parse().unwrap_or(30),
                "dock_sign" if ["windows", "search", "dockt", "none"].contains(&value.trim()) => s.dock_sign = value.trim().into(),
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
                "kit_seen" => s.kit_seen = value.trim().parse().unwrap_or(0),
                "tongue" => s.tongue = on,
                "tiling" => s.tiling = on,
                "pops" => s.pops = on,
                "notch" => s.notch = on,
                "cursors" => s.cursors = on,
                "minutes" => s.minutes = value.parse().unwrap_or(10).clamp(1, 600),
                "ring" => s.ring = value.parse().unwrap_or(0).min(3),
                "layout" => s.layout = value.trim().parse().unwrap_or(0).min(crate::tile::LAYOUTS.len() - 1),
                "rate" => s.rate = value.trim().to_lowercase(),
                _ => {}
            }
        }
        s.more.extend(old);
        if let Some((tone, dark)) = fused {
            if tone > 0 {
                s.tone = tone;
            }
            if LOOKS[s.look].3.is_none() && s.dark.is_none() {
                s.dark = dark;
            }
        }
        s.settle();
        if !moved {
            // Once: a copy from before moves to the starting look and remembers the one it had. All else stays.
            if !named {
                s.look = 0;
            }
            if s.look != ISLAND {
                s.before = LOOKS[s.look].0.into();
                s.look = ISLAND;
            }
            s.save();
        }
        if s.offer() {
            s.save();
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
    fn own(&self) -> crate::kit::Own {
        let (at, tone) = crate::kit::find(LOOKS[self.look.min(LOOKS.len() - 1)].0).unwrap_or((0, 0));
        crate::kit::Own { look: crate::kit::STYLES[at].name.into(), tone: if self.tone > 0 { self.tone } else { tone }, dark: self.dark, follow: true, seen: self.kit_seen }
    }

    /// Dockt is the standard: the style chosen here is told to the others. One that was made universal elsewhere and
    /// is not taken yet is never written over.
    pub fn tell(&self) {
        if !Settings::shares() {
            return;
        }
        let mut own = self.own();
        match crate::kit::Shared::read() {
            Some(s) if s.stamp != self.kit_seen || (s.look == own.look && s.tone == own.tone && s.dark == own.dark) => {}
            _ => {
                let (look, tone, dark) = (own.look.clone(), own.tone, own.dark);
                own.chose(&look, tone, dark, true);
            }
        }
    }

    /// Takes a style that was made universal in another program. True: it is another one now, and saved.
    pub fn take(&mut self) -> bool {
        if !Settings::shares() {
            return false;
        }
        let Some(shared) = crate::kit::Shared::read().filter(|s| s.stamp != self.kit_seen) else { return false };
        let (old, mut own) = (self.own(), self.own());
        own.take();
        self.kit_seen = shared.stamp;
        if (&own.look, own.tone, own.dark) != (&old.look, old.tone, old.dark) {
            if let Some(at) = LOOKS.iter().position(|l| l.0 == own.look) {
                self.look = at;
            }
            (self.tone, self.dark) = (own.tone, own.dark);
        }
        self.save();
        true
    }

    /// "Make it universal": all the programs take the style that is chosen here.
    pub fn universal(&mut self) {
        if !Settings::shares() {
            return;
        }
        let mut own = self.own();
        own.universal("Dockt", if own.look == "Wallpaper" { wallpaper() } else { None });
        self.kit_seen = own.seen;
        self.save();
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

    pub fn save(&mut self) {
        self.settle();
        let dark = match self.dark { Some(true) => "1", Some(false) => "0", None => "" };
        let b = |v: bool| v as u8;
        let text = format!(
            "island=1\r\nbefore={}\r\nlive={}\r\ntiles={}\r\noled={}\r\ntop={}\r\ndock={}\r\ndock_zoom={}\r\ndock_hide={}\r\ndock_size={}\r\nreplace={}\r\nlook={}\r\ndark={dark}\r\ntests={}\r\nmeters={}\r\nseconds={}\r\nalt_tab={}\r\nwin_key={}\r\nlyrics={}\r\nnotes={}\r\npill_all={}\r\ntitle={}\r\nbar_flip={}\r\nhide={}\r\npill_small={}\r\npill_colour={}\r\ndock_sign={}\r\nlanguage={}\r\ntown={}\r\nworld={}\r\nmore={}\r\nleft={}\r\nrate={}\r\ntone={}\r\nplayer_sign={}\r\nmotion={}\r\npill_rest={}\r\nsecond={}\r\npack={}\r\ndock_grow={}\r\ndock_gap={}\r\nwarm={}\r\norder={}\r\nkit_seen={}\r\ntongue={}\r\ntiling={}\r\nlayout={}\r\npops={}\r\ncursors={}\r\nnotch={}\r\nminutes={}\r\nring={}\r\n",
            self.before, self.live, self.tiles.join(","), b(self.oled), b(self.top), b(self.dock), b(self.dock_zoom), b(self.dock_hide), self.dock_size, b(self.replace), LOOKS[self.look].0, b(self.tests), b(self.meters), b(self.seconds), b(self.alt_tab), b(self.win_key), b(self.lyrics), b(self.notes), b(self.pill_all), b(self.title), b(self.bar_flip), self.hide.join(","), self.pill_small, b(self.pill_colour), self.dock_sign, self.language, self.town, self.world, self.more.join(","), self.left.join(","), self.rate
        , self.tone, b(self.player_sign), b(self.motion), self.pill_rest, b(self.second), self.pack, self.dock_grow, self.dock_gap, self.warm, self.order.join(","), self.kit_seen, b(self.tongue), b(self.tiling), self.layout, b(self.pops), b(self.cursors), b(self.notch), self.minutes, self.ring);
        _ = std::fs::write(file(), text);
        self.tell();
    }

    pub fn has(&self, more: &str) -> bool {
        self.more.iter().any(|m| m == more) || self.tiles.iter().any(|m| m == more)
    }

    /// How the bar and the dock of this look are built, beyond their colours.
    pub fn way(&self) -> Way {
        match LOOKS[self.look.min(LOOKS.len() - 1)].0 {
            "Mac" => Way::Mac,
            "GNOME" => Way::Gnome,
            "Plasma" => Way::Plasma,
            "Tiling" => Way::Tiling,
            _ => Way::Islands,
        }
    }

    /// The look that is the whole Mac feeling: one bar across the screen, panels like its control centre.
    pub fn mac(&self) -> bool {
        LOOKS[self.look.min(LOOKS.len() - 1)].0 == "Mac"
    }

    pub fn theme(&self) -> Theme {
        let (_, style, palette, dark, back) = LOOKS[self.look.min(LOOKS.len() - 1)];
        let palette = if self.tone > 0 { self.tone } else { palette };
        let name = LOOKS[self.look.min(LOOKS.len() - 1)].0;
        let accent = if name.starts_with("Wall") { wallpaper() } else { None };
        Theme { style, palette, dark: self.dark.or(dark), back, accent, font: if name == "Tiling" { "Consolas".into() } else { String::new() }, ..Default::default() }
    }
}
