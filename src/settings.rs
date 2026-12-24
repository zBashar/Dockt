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
pub const LOOKS: [(&str, Style, usize, Option<bool>, usize); 20] = [
    ("Windows", Style::Windows, 0, None, 0),
    ("Mac", Style::Mac, 0, None, 0),
    ("Liquid", Style::Mac, 5, None, 3),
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
];

#[derive(Clone, Debug)]
pub struct Settings {
    /// The bar is at the top of the screen, not at the bottom.
    pub top: bool,
    /// Windows' own taskbar is put away while this program runs.
    pub replace: bool,
    /// Which of `LOOKS`.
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
    /// Small widgets: free room on the disk, the speed of the network, how long the PC has been on.
    pub disk: bool,
    pub network: bool,
    pub uptime: bool,
    /// The town whose weather is shown. Empty: none. Set by typing "weather" and a town in the search.
    pub town: String,
    /// One of `WORLD`, a second clock. Empty: none.
    pub world: String,
    /// More small widgets, by the names in `MORE`.
    pub more: Vec<String>,
    /// Two kinds of money, as "usd sar": what one of the first is worth in the second. Empty: none.
    pub rate: String,
}

/// More small widgets: the name in the settings file, and the line in the menu.
pub const MORE: [(&str, &str); 8] = [
    ("date", "The day and the month"),
    ("hijri", "The Hijri date"),
    ("week", "The number of the week"),
    ("year", "How much of the year has passed"),
    ("memory", "Memory in use"),
    ("address", "This PC's address on the network"),
    ("ping", "How fast the internet answers"),
    ("bin", "What lies in the Recycle Bin"),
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
        Settings { top: false, replace: true, look: 0, dark: None, tests: true, meters: true, seconds: false, alt_tab: true, win_key: true, disk: false, network: false, uptime: false, town: String::new(), world: String::new(), more: Vec::new(), rate: String::new() }
    }
}

fn file() -> String {
    join(&folder(), "settings.txt")
}

impl Settings {
    pub fn load() -> Settings {
        let mut s = Settings::default();
        let Ok(bytes) = std::fs::read(file()) else { return s };
        for line in String::from_utf8_lossy(&bytes).lines() {
            let Some((name, value)) = line.split_once('=') else { continue };
            let on = value == "1";
            match name {
                "top" => s.top = on,
                "replace" => s.replace = on,
                "look" => s.look = LOOKS.iter().position(|l| l.0 == value).unwrap_or(0),
                "dark" => s.dark = match value { "1" => Some(true), "0" => Some(false), _ => None },
                "tests" => s.tests = on,
                "meters" => s.meters = on,
                "seconds" => s.seconds = on,
                "alt_tab" => s.alt_tab = on,
                "win_key" => s.win_key = on,
                "disk" => s.disk = on,
                "network" => s.network = on,
                "uptime" => s.uptime = on,
                "town" => s.town = value.trim().into(),
                "world" => s.world = value.trim().into(),
                "more" => s.more = value.split(',').map(str::trim).filter(|m| MORE.iter().any(|k| k.0 == *m)).map(String::from).collect(),
                "rate" => s.rate = value.trim().to_lowercase(),
                _ => {}
            }
        }
        s
    }

    pub fn save(&self) {
        let dark = match self.dark { Some(true) => "1", Some(false) => "0", None => "" };
        let b = |v: bool| v as u8;
        let text = format!(
            "top={}\r\nreplace={}\r\nlook={}\r\ndark={dark}\r\ntests={}\r\nmeters={}\r\nseconds={}\r\nalt_tab={}\r\nwin_key={}\r\ndisk={}\r\nnetwork={}\r\nuptime={}\r\ntown={}\r\nworld={}\r\nmore={}\r\nrate={}\r\n",
            b(self.top), b(self.replace), LOOKS[self.look].0, b(self.tests), b(self.meters), b(self.seconds), b(self.alt_tab), b(self.win_key), b(self.disk), b(self.network), b(self.uptime), self.town, self.world, self.more.join(","), self.rate
        );
        _ = std::fs::write(file(), text);
    }

    pub fn has(&self, more: &str) -> bool {
        self.more.iter().any(|m| m == more)
    }

    pub fn theme(&self) -> Theme {
        let (_, style, palette, dark, back) = LOOKS[self.look.min(LOOKS.len() - 1)];
        Theme { style, palette, dark: self.dark.or(dark), back, ..Default::default() }
    }
}
