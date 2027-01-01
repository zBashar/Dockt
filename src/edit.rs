//! "Dockt settings": one window for the look, which widgets are on the bar, their order and side, and the switches.
//! Every press is saved and shown on the bar at once; there is nothing to confirm.
use crate::base::*;
use crate::look::*;
use crate::rules;
use crate::update::{Stand, What};
use crate::kit::STYLES;
use crate::settings::{MORE, Settings, WORLD};
use std::cell::RefCell;
use windows::Win32::UI::Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

#[path = "cursors_page.rs"]
mod cursors_page;
#[path = "tiles_page.rs"]
pub mod tiles_page;
#[path = "fit_page.rs"]
mod fit_page;
#[path = "ways_page.rs"]
mod ways_page;
#[path = "style_page.rs"]
mod style_page;
#[path = "papers_page.rs"]
pub mod papers_page;
#[path = "desk_page.rs"]
pub mod desk_page;
#[path = "walk.rs"]
mod walk;
use crate::speak::Kind;

pub const CLASS: PCWSTR = w!("DocktEdit");
const WM_OPEN: u32 = WM_APP + 60;
const WM_BROUGHT: u32 = WM_APP + 62;
const WM_PAPERED: u32 = WM_APP + 63;
/// Writes what the window shows into `edit.txt`, for the tests.
pub const WM_STATE: u32 = WM_APP + 61;

const WIDE: f32 = 940.;
const TALL: f32 = 640.;
/// The sections stand on the left, this wide; what a section holds is on the right of them.
const SECTIONS: f32 = 200.;
const LEFT: f32 = SECTIONS + 24.;
/// As much room as on the left; the scroll bar stands in it, clear of what it moves.
const RIGHT: f32 = WIDE - 24.;
const HEAD: f32 = 64.;
/// The small pictures of what goes with a style.
const OFFER: (f32, f32) = (92., 54.);
const ROW: f32 = 30.;
const ROWS: usize = 12;
const LIST: f32 = HEAD + 28.;
/// The sections: their words and their sign (0 to 2 are drawn here: the bar, the dock, the panes of Windows).
const PAGES: [(&str, u16); 18] = [("Style", 0xE790), ("Bar", 0), ("Dock", 1), ("Music player", 0xE8D6), ("Notch widgets", 0xE71D), ("Windows", 2), ("Language", 0xE774), ("About", 0xE946), ("Cursors", 0xE8B0), ("Tiling", 0xF0E2), ("Hot corners", 0xE744), ("Wallpapers", 0xE8B9), ("Desktop widgets", 0xECA5), ("Dock", 1), ("Dock", 1), ("Alarms", 0xEA8F), ("Backup", 0xE777), ("Dock", 1)];
/// The order they stand in on the left.
const ORDER: [usize; 15] = [0, 8, 11, 12, 1, 2, 9, 10, 3, 4, ways_page::ALARMS, 5, ways_page::BACKUP, 6, 7];

impl Edit {
    /// What a section is called: the one of the bar goes by what stands at the top now.
    fn page_name(&self, page: usize) -> &'static str {
        match page {
            1 if self.settings.notched() => "Notch",
            4 if !self.settings.notched() => "Bar widgets",
            _ => PAGES[page].0,
        }
    }
}

/// Whether a section is one column that scrolls.
fn scrolls(page: usize) -> bool {
    matches!(page, 0 | 1 | 2 | 3 | 5 | 8 | 9 | 11..=17)
}

/// After how many seconds the song goes small.
/// Currency pairs offered as chips.
const PAIRS: [&str; 6] = ["usd sar", "eur sar", "gbp sar", "eur usd", "btc usd", "usd egp"];
/// How long a paused song keeps its pill on the bar.
const REST: [(i32, &str); 4] = [(0, "At once"), (30, "After 30 seconds"), (300, "After 5 minutes"), (-1, "Never")];
const SMALL: [(u32, &str); 4] = [(0, "Never"), (5, "After 5 seconds"), (15, "After 15 seconds"), (60, "After a minute")];
const SIGNS: [(&str, &str); 5] = [("windows", "Windows"), ("search", "Search"), ("dockt", "Dockt"), ("image", "Your image"), ("none", "None")];
/// After this long everything has arrived and the window is at rest.
const ARRIVED: u64 = 600;
/// What the search above the sections finds: the words of a setting, and the section it is in.
const FIND: [(&str, usize); 179] = [
    ("Wallpapers", 11), ("Live wallpapers", 11), ("Search wallpapers", 11), ("Desktop background", 11), ("Restore my wallpaper", 11),
    ("Tiling", 9), ("Layout", 9), ("New layout", 9), ("Padding", 9), ("Each edge", 9), ("When I drag a window", 9), ("Animation speed", 9), ("Proportions", 9), ("When a window closes", 9), ("New windows", 9), ("Main window app", 9), ("Never tile", 9), ("Keyboard shortcuts", 9), ("Screens", 9),
    ("Hot corners", 10), ("Win+D moves windows aside", 10), ("Modifier key", 10),
    ("Padding", 2), ("Space between icons", 2), ("Distance from the edge", 2), ("Corner roundness", 2), ("Divider", 2), ("Dot under open apps", 2),
    ("Height", 1), ("Extra width", 1), ("Distance from the top", 1), ("Clock size", 1), ("Padding when open", 1), ("Space between columns", 1),
    ("Show the notch", 1), ("Notch content", 1),
    ("Cursors", 8),
    ("Custom cursor", 8),
    ("Custom files", 8),
    ("Dockt volume and notification popups", 5),
    ("Window tiling", 9),
    ("Make it universal", 0), ("Apply to all of Dockt", 0), ("Your styles", 0), ("Material and shape", 0), ("Save as your own style", 0), ("See-through", 0), ("Glow", 0), ("Motion speed", 0),
    ("Style", 0), ("Light", 0), ("Dark", 0), ("Colour", 0),
    ("Bar at the top", 1), ("Swap left and right", 1), ("Clock on the left", 1), ("Status on the left", 1), ("Clock on other screens", 1), ("Show on the bar", 1), ("Position", 1), ("Show seconds", 1), ("CPU and RAM", 1), ("Window title", 1),
    ("Show the dock", 2), ("Auto-hide", 2), ("Start button", 2), ("Icon size", 2), ("Magnify on hover", 2), ("Spacing", 2), ("Icon style", 2), ("Lock position", 2), ("Move to the left", 2), ("Move to the right", 2),
    ("Show music player", 3), ("Compact music player", 3), ("Match album colour", 3), ("Show player icon", 3), ("Lyrics (lrclib.net)", 3), ("Show timers and alerts", 3), ("Hide music player when paused", 3),
    ("Notch widgets", 4), ("Weather", 4), ("Currency", 4), ("Desktop widgets", 12), ("Widget spacing", 12), ("Widget size", 12), ("Timer", 12), ("Notes", 12),
    ("Replace the Windows taskbar", 5), ("Replace the Windows desktop at sign-in", 5), ("Windows key opens Dockt", 5), ("Alt+Tab switcher", 5), ("Start with Windows", 5), ("Animations", 5), ("Test versions", 5), ("OLED protection", 5), ("Notifications and login codes", 5), ("Import pins from Windows", 5),
    ("Language", 6), ("Check for updates", 7), ("Copy motion report", 7), ("Restart Dockt", 7), ("Quit Dockt", 7),
    ("Left click", 13), ("Middle click", 13), ("Right click", 13), ("Double click", 13), ("Show", 13), ("One icon per window", 13), ("Lock icons", 13), ("Icon opacity", 13), ("Shadow", 13), ("Reflection", 13),
    ("Show names on hover", 13), ("Text size", 13), ("Show previews on hover", 13), ("Preview size", 13), ("Alignment", 13), ("Offset", 13), ("Layer", 13), ("Keep windows off the dock", 13), ("Show or hide shortcut", 13),
    ("Delay before hiding", 13), ("Delay before showing", 13), ("Effect", 13), ("Only for maximized windows", 13), ("Hide after opening an app", 13), ("Show when an app needs attention", 13), ("When an app starts", 13), ("When an app needs attention", 13), ("Menu size", 13),
    ("Choose an icon", 14), ("Launch options", 14), ("Always run as administrator", 14), ("Hide from the dock", 14), ("Commands on the dock", 14),
    ("Alarms", 15), ("Repeat", 15), ("Backup", 16), ("Restore from a backup", 16), ("Reset", 16), ("Reset everything", 16), ("Battery saver", 5),
    ("Notch", 1), ("Dock", 2), ("Music player", 3), ("Windows", 5), ("About", 7),
    ("Match cursors to style", 8), ("Restore Windows cursor", 8),
    ("Tile new windows", 9), ("Centre a single window on wide screens", 9), ("Use keyboard shortcuts", 9), ("Show handle between windows", 9), ("Active window outline", 9), ("Between windows", 9), ("Screen edges", 9), ("Reset tiling", 9), ("Reset proportions", 9), ("Reset shortcuts", 9),
    ("Reset appearance", 2), ("Copy diagnostics", 7), ("Buy me a cup of tea", 7),
    ("Blur", 0), ("Grain", 0), ("Shine", 0), ("Line width", 0), ("Bold text", 0), ("Titles in capitals", 0), ("Keep text readable", 0),
    ("Reset the dock", 13), ("Hide window previews", 14), ("Hidden apps", 14), ("Automatic backups", 16), ("Save a backup", 16), ("Position on screen", 17), ("Match all widgets", 12),
    ("Add another dock", 17), ("Apps on this dock", 17), ("Show the background", 17),
];
/// What else people call a setting.
const ALSO: [(&str, &str); 44] = [
    ("Colour", "color,accent,hue,لون"), ("Match album colour", "color"), ("Dark", "night,black,theme,mode,ليلي,اسود"), ("Light", "white,theme,mode,نهاري,ابيض"), ("Style", "theme,skin,appearance,look,ثيم,شكل,مظهر"),
    ("See-through", "transparent,transparency,opacity,glass,شفاف,شفافيه,زجاج"), ("Corner roundness", "radius,rounded corners,حواف,دائري"), ("Motion speed", "animation,duration,حركه,سرعه"), ("Animations", "motion,effects,حركه,تاثيرات"),
    ("Padding", "gap,margin,spacing,space,فراغ,هوامش,تباعد"), ("Space between icons", "gap,padding,spacing,فراغ"), ("Spacing", "gap,padding,فراغ"), ("Distance from the edge", "gap,margin,offset,هامش"), ("Distance from the top", "gap,margin,هامش"), ("Between windows", "gap,padding,فراغ"), ("Widget spacing", "gap,padding,فراغ"), ("Space between columns", "gap,padding,فراغ"),
    ("Auto-hide", "hide the dock,hide automatically,اخفاء الشريط,اختفاء"), ("Magnify on hover", "zoom,enlarge,bigger,تكبير,زوم"), ("Icon size", "bigger icons,larger,scale,تكبير الايقونات"), ("Position", "place,edge,side,مكان"), ("Lock position", "pin,fix,تثبيت"),
    ("Start with Windows", "startup,boot,autostart,launch at login,sign in,اقلاع,بدء"), ("Check for updates", "update,upgrade,version,تحديث,نسخه"), ("Quit Dockt", "exit,close,uninstall,turn off,اغلاق,خروج"), ("Language", "arabic,english,عربي,انجليزي"), ("Restart Dockt", "relaunch,reload"),
    ("Window tiling", "snap,split,arrange,grid,تقسيم,ترتيب"), ("Tiling", "snap,split,arrange,grid,تقسيم"), ("Active window outline", "border,frame,focus,حدود"), ("Keyboard shortcuts", "hotkeys,keys,keybindings,مفاتيح"), ("Never tile", "exclude,ignore,float,استثناء"), ("Hot corners", "screen corners,edges,اركان"),
    ("Wallpapers", "background,picture,صور,خلفيه"), ("Live wallpapers", "moving,animated,video,متحركه"), ("Custom cursor", "mouse,pointer,ماوس,فاره,مؤشر"), ("Cursors", "mouse,pointer,ماوس,فاره,مؤشر"),
    ("Dockt volume and notification popups", "sound,osd,brightness,صوت,سطوع,اشعارات"), ("Notifications and login codes", "alerts,otp,اشعارات,رمز"), ("Windows key opens Dockt", "start menu,win key,search,قائمه ابدا,بحث"), ("Replace the Windows desktop at sign-in", "shell,explorer,native,take over,سطح المكتب"), ("Alt+Tab switcher", "switch windows,task view,تبديل"),
    ("Weather", "temperature,forecast,حراره"), ("Prayer times", "salah,salat,azan,adhan,namaz,اذان,صلوات,قبله"), ("Backup", "export,import,save settings,نسخه احتياطيه,تصدير"),
];
/// The kinds of looks, and the first look of each.
const SWITCHES: [&str; 33] = ["Bar at the top", "Show seconds", "CPU and RAM", "Alt+Tab switcher", "Windows key opens Dockt", "Replace the Windows taskbar", "Lyrics (lrclib.net)", "Notifications and login codes", "Show the dock", "Magnify on hover", "Auto-hide", "OLED protection", "Show timers and alerts", "Start with Windows", "Match album colour", "Window title", "Swap left and right", "Clock on the left", "Status on the left", "Test versions", "Show player icon", "Animations", "Clock on other screens", "Window tiling", "Dockt volume and notification popups", "Match cursors to style", "Show the notch", "Tile new windows", "Centre a single window on wide screens", "Use keyboard shortcuts", "Win+D moves windows aside", "Show handle between windows", "Replace the Windows desktop at sign-in"];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit {
    /// The pages of the tiling and of the corners.
    Tile(tiles_page::Tap),
    /// How the dock behaves, its icons, the alarms and the backups.
    Way(ways_page::Tap),
    /// The page of the wallpapers.
    Papers(papers_page::Tap),
    /// Dockt starts anew, or ends (`bar::RESTART`, `bar::QUIT`).
    Ends(usize),
    Close,
    /// The style, colour and shade from before.
    Undo,
    /// A part of the notch: put on it or taken off. And the board itself, opened to pull them about.
    Board(usize),
    Arrange,
    /// A slider of the dock or the notch (`fit`), one of its steps or states, and all of the page back to the usual.
    Fit(usize),
    Turn(usize, i32),
    Usual(bool),
    /// The edge of the screen the dock stands at, and whether it is pinned there.
    Stand(usize),
    Pinned,
    /// Copies what helps to find a fault.
    Tell,
    Motion,
    /// The line for another city (0) or another pair of currencies (1).
    Other(usize),
    /// The search line, and one of the settings it found.
    Find,
    Found(usize),
    Look(usize),
    /// The colour wheel, how light its colours are, and back to the style's own colour.
    Wheel,
    Light,
    Plain,
    /// The other programs of the kit take this style too.
    Universal,
    /// The page of the styles: what is dressed (0 all of Dockt, then its parts), which colour the wheel turns, a style
    /// that was made here, a knob, a switch, back to the style as it comes, back to what Dockt wears, all of Dockt
    /// takes it, and one's own style kept, copied and deleted. And from the page of a part to its style.
    Part(usize),
    Pick(usize),
    Mine(usize),
    Knob(usize),
    Flag(usize),
    Bases,
    Follow,
    Everywhere,
    Keep,
    Twin,
    Forget,
    Dress(usize),
    /// The wallpaper and the cursors of the style, offered: they come only when pressed.
    Paper,
    Pointers,
    /// 0 as Windows, 1 light, 2 dark.
    Shade(usize),
    /// 0 as Windows, 1 English, 2 Arabic.
    Language(usize),
    /// A widget on the bar: pressed and pulled, it moves in the order.
    Row(usize),
    /// The cursors: a set of the library, how large, a file of one's own for one of them, that one taken off, all of
    /// one's own put on, and the point of a picture.
    Set(usize),
    Wide(usize),
    Own(usize),
    Bare(usize),
    OwnOn,
    Point,
    /// Which side of the bar it keeps to.
    Side(usize),
    Off(usize),
    /// The next town for the second clock.
    Town,
    Add(usize),
    City(usize),
    Pair(usize),
    Switch(usize),
    /// A section on the left.
    Section(usize),
    /// One of the bar's own things, shown or not.
    Fixed(usize),
    /// The dock's first sign, its size, and when the song goes small.
    Sign(usize),
    Small(usize),
    Donate,
    /// Looks for a new version: the line on the page about Dockt (true), or the one under the sections.
    Newer(bool),
    Bring,
    /// The page of the widgets on the desktop itself.
    Desk(desk_page::Tap),
    /// How long a paused song keeps its pill.
    Rest(usize),
    /// The style of the dock's icons.
    Pack(usize),
}

/// The settings have the keyboard. Not kept in them: Windows says so while they are being opened.
static AWAKE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

struct Edit {
    /// The style that is tried on, and how things were before the last changes.
    tries: Option<usize>,
    before: Vec<Worn>,
    /// The row of cities is for the world clock.
    clock: bool,
    /// How many pins came over from Windows: none asked yet, asking (the largest number), or the count.
    brought: Option<usize>,
    hwnd: HWND,
    canvas: Canvas,
    look: Look,
    square: bool,
    settings: Settings,
    /// The colours of every look, for the tiles.
    looks: Vec<style_page::Little>,
    zones: Vec<(Rect, Hit)>,
    /// The mouse went down in the line that is typed in, and pulls a selection there.
    line_held: bool,
    hot: Option<Hit>,
    /// The row that is being pulled.
    pulled: Option<usize>,
    /// The slider in the hand, and where each one lies.
    slide: Option<Hit>,
    /// And how far along its knob is.
    slides: Vec<(Hit, Rect, f32)>,
    /// The way through it with the keyboard.
    walk: walk::Walk,
    /// The last part that was asked for found no room in the notch.
    full: bool,
    /// Rows scrolled past, when there are more than fit.
    first: usize,
    /// The colour wheel as it is drawn: for how light, how large, and the picture. And what of it is being pulled.
    wheel: Option<(u32, u32, windows::Win32::Graphics::Direct2D::ID2D1Bitmap)>,
    turning: Option<Hit>,
    /// What the mouse went down on. Let go on something else, nothing was meant.
    down: Option<Hit>,
    wheel_at: Rect,
    light_at: Rect,
    /// How light the wheel stands, also while the colour in the middle of it is plain grey.
    light: f32,
    /// When it was opened: it grows first, then its parts arrive from the top.
    born: u64,
    /// Since when it goes away.
    gone: u64,
    /// The section that is shown, when it was turned to, and how many rows of looks are scrolled past.
    page: usize,
    turned: u64,
    scroll: usize,
    /// The search above the sections: what is typed, its line, where it lies, and the setting it last led to.
    typed: String,
    line: crate::field::Field,
    line_at: Rect,
    led: Option<&'static str>,
    /// How far a long section is scrolled, where it is going, how deep the section is, when it last moved, and the
    /// section it belongs to. And where the setting lies that the search led to, to bring it into sight once.
    slid: f32,
    slide_to: f32,
    deep: f32,
    slid_at: u64,
    slid_page: usize,
    led_at: std::cell::Cell<Option<f32>>,
    led_fresh: bool,
    grouped: bool,
    /// The diagnostics were just copied.
    told: bool,
    told_motion: bool,
    /// When the style was made universal here.
    shared: u64,
    shared_all: bool,
    /// When a style was last saved: its button says so for a moment.
    stored: u64,
    /// The page of the styles: the part that is dressed, what it wears, which of its colours the wheel turns, the
    /// styles made here, and when the dock and the notch last followed a knob.
    part: Option<usize>,
    suit: crate::kit::Made,
    pick: usize,
    mine: Vec<(style_page::Little, crate::kit::Made)>,
    tried: u64,
    /// Which line the keyboard writes into: 0 the search, 1 another city, 2 another pair of currencies; and those two.
    focus: usize,
    other: [String; 8],
    other_line: [crate::field::Field; 8],
    tiles: tiles_page::Tiling,
    ways: ways_page::Ways,
    papers: papers_page::Papers,
    cards: desk_page::Cards,
    /// The style's wallpaper: 0 offered, 1 being drawn, 2 on the desktop.
    paper: usize,
    /// The small pictures of the style's wallpaper and cursor, and for what they were made.
    offers: Option<((usize, bool, u32, usize), Option<windows::Win32::Graphics::Direct2D::ID2D1Bitmap>, Option<windows::Win32::Graphics::Direct2D::ID2D1Bitmap>)>,
    /// The pictures of the page of cursors.
    shown: cursors_page::Shown,
}

thread_local! {
    static THE: RefCell<Option<Edit>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Edit) -> R) -> Option<R> {
    THE.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(f)))
}

fn words_of(more: &str) -> &'static str {
    MORE.iter().find(|m| m.0 == more).map_or("", |m| m.1)
}

/// The wheel as a picture: every colour there is at this light, grey in the middle, its rim smooth.
fn wheel(size: u32, light: f32) -> Picture {
    let half = size as f32 / 2.;
    let mut pixels = vec![0u8; (size * size * 4) as usize];
    for (i, p) in pixels.chunks_exact_mut(4).enumerate() {
        let (x, y) = ((i as u32 % size) as f32 + 0.5 - half, half - (i as u32 / size) as f32 - 0.5);
        let far = x.hypot(y);
        let there = (half - far).clamp(0., 1.);
        if there > 0. {
            let c = crate::colour::wheel(y.atan2(x) / std::f32::consts::TAU, (far / half).min(1.), light);
            for (n, shift) in [0, 8, 16].into_iter().enumerate() {
                p[n] = ((c >> shift & 255) as f32 * there) as u8;
            }
            p[3] = (there * 255.) as u8;
        }
    }
    Picture { width: size as i32, height: size as i32, pixels, ..Default::default() }
}

/// What one step back brings again.
#[derive(Clone, PartialEq)]
struct Worn {
    look: usize,
    colour: Option<u32>,
    dark: Option<bool>,
    made: Option<crate::kit::Made>,
    wears: [Option<crate::kit::Made>; crate::settings::PARTS.len()],
    more: Vec<String>,
    left: Vec<String>,
    /// The other programs were told of what came after it, so they are told of this again.
    universal: bool,
}

impl Edit {
    fn redraw(&self) {
        unsafe { _ = InvalidateRect(Some(self.hwnd), None, false) }
    }

    /// Reads the settings and the colours again.
    fn read(&mut self) {
        self.settings = Settings::load();
        crate::words::choose(&self.settings.language);
        let theme = self.settings.theme();
        self.look = Look::read(&theme);
        self.square = theme.square();
        _ = self.canvas.set_fonts(&theme);
        self.dress();
        self.first = self.first.min(self.rows().saturating_sub(ROWS));
    }

    /// Saves, tells the bar, and shows the change here too.
    fn apply(&mut self) {
        self.settings.save();
        unsafe {
            if let Ok(bar) = FindWindowW(crate::bar::CLASS, None) {
                _ = PostMessageW(Some(bar), crate::bar::WM_READ, WPARAM(0), LPARAM(0));
            }
        }
        self.read();
        self.redraw();
    }

    fn open(&mut self) {
        crate::pace::begin("settings open", 500);
        self.read();
        self.light = self.hue().map_or(1., |c| crate::colour::place(c).2);
        // Open already: it only turns to the page, and does not come a second time.
        let mut was = RECT::default();
        let there = self.gone == 0 && unsafe { IsWindowVisible(self.hwnd).as_bool() && GetWindowRect(self.hwnd, &mut was).is_ok() };
        let mut stays = false;
        unsafe {
            // On the screen it was asked for on.
            let area = come_here(self.hwnd).free;
            self.canvas.fit(1.);
            self.canvas.resize();
            let scale = self.canvas.scale();
            // Inside the room the bar and the dock leave, with a little to spare.
            let gap = (rules::GAP * scale) as i32;
            let (w, h) = (((WIDE * scale) as i32).min(area.right - area.left - 2 * gap), ((TALL * scale) as i32).min(area.bottom - area.top - 2 * gap));
            // With less room than it wants, all of it is drawn smaller, so that nothing is cut off.
            let fit = (h as f32 / (TALL * scale)).min(w as f32 / (WIDE * scale)).min(1.);
            self.canvas.fit(fit);
            let (w, h) = ((WIDE * scale * fit) as i32, (TALL * scale * fit) as i32);
            let (x, y) = (area.left + (area.right - area.left - w) / 2, (area.top + (area.bottom - area.top - h) / 2).max(area.top + gap));
            stays |= there && was == RECT { left: x, top: y, right: x + w, bottom: y + h };
            _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), x, y, w, h, SWP_SHOWWINDOW);
            self.canvas.resize();
            crate::away::take(self.hwnd);
        }
        if stays {
            self.turned = ticks();
        } else {
            (self.born, self.gone) = (ticks(), 0);
        }
        crate::beat::on(self.hwnd, 5);
        self.redraw();
    }

    /// It goes the way it came, and is hidden when it has gone.
    fn leave(&mut self) {
        if self.gone == 0 && unsafe { IsWindowVisible(self.hwnd) }.as_bool() {
            self.gone = ticks();
            self.waits_no_more();
            crate::pace::begin("settings close", 400);
            crate::beat::on(self.hwnd, 5);
            self.redraw();
        }
    }

    /// A key that was waited for, and a first press that asks for a second one, are over: something else was done.
    fn waits_no_more(&mut self) {
        if self.tiles.waits.take().is_some() {
            crate::tile::hush(false);
        }
        self.ways.sure = None;
    }

    fn switched(&self, i: usize) -> bool {
        let s = &self.settings;
        match i {
            0 => s.top,
            1 => s.seconds,
            2 => s.meters,
            3 => s.alt_tab,
            4 => s.win_key,
            5 => s.replace,
            6 => s.lyrics,
            7 => s.notes,
            8 => s.dock,
            9 => s.dock_zoom,
            10 => s.dock_hide,
            11 => s.oled,
            12 => s.pill_all,
            14 => s.pill_colour,
            15 => s.title,
            16 => s.bar_flip,
            17 => s.left.iter().any(|l| l == "clock"),
            18 => s.left.iter().any(|l| l == "status"),
            19 => s.tests,
            20 => s.player_sign,
            21 => s.motion,
            22 => s.second,
            23 => s.tiling,
            24 => s.pops,
            25 => s.cursors,
            26 => s.notched(),
            27 => s.tile_join,
            28 => s.tile_alone,
            29 => s.tile_keys_on,
            30 => s.aside,
            31 => s.tile_handle,
            32 => crate::shell::wanted(),
            _ => starts_with_windows(),
        }
    }

    /// The tile the arrow keys stand on. Nothing is worn before Enter or a press.
    fn stand(&mut self, style: Option<usize>) {
        if self.tries != style {
            self.tries = style;
            self.redraw();
        }
    }

    /// The styles as they are, before one of them changes, here or in all the programs.
    fn note(&mut self, universal: bool) {
        let s = &self.settings;
        let now = Worn { look: s.look, colour: s.colour, dark: s.dark, made: s.made.clone(), wears: s.wears.clone(), more: s.more.clone(), left: s.left.clone(), universal };
        if self.before.last() != Some(&now) {
            self.before.push(now);
        }
        if self.before.len() > 40 {
            self.before.remove(0);
        }
    }

    /// One step back.
    fn undo(&mut self) {
        while let Some(was) = self.before.pop() {
            let s = &mut self.settings;
            if !was.universal && (s.look, s.colour, s.dark, &s.made, &s.wears) == (was.look, was.colour, was.dark, &was.made, &was.wears) {
                continue;
            }
            (s.look, s.colour, s.dark, s.made, s.wears, s.more, s.left) = (was.look, was.colour, was.dark, was.made, was.wears, was.more, was.left);
            if was.universal {
                s.universal();
            }
            self.paper = 0;
            self.stand(None);
            self.apply();
            self.other[4] = self.suit.name.clone();
            return;
        }
        self.redraw();
    }

    fn press(&mut self, hit: Hit) {
        if !matches!(hit, Hit::Way(_)) {
            self.waits_no_more();
        }
        if hit == Hit::Undo {
            return self.undo();
        }
        if self.style_press(hit) {
            return;
        }
        if !matches!(hit, Hit::Find | Hit::Found(_)) {
            self.led = None;
        }
        if hit != Hit::Tell {
            self.told = false;
        }
        if hit != Hit::Motion {
            self.told_motion = false;
        }
        self.focus = if let Hit::Other(n) = hit { n + 1 } else { 0 };
        if let Hit::Other(n) = hit {
            self.other_line[n].end();
            return self.redraw();
        }
        let of_clock = self.of_clock();
        // The dock may have been moved by hand meanwhile.
        let kept = Settings::load();
        let s = &mut self.settings;
        (s.dock_side, s.dock_on, s.dock_pin) = (kept.dock_side, kept.dock_on, kept.dock_pin);
        match hit {
            Hit::Find | Hit::Other(_) | Hit::Undo => {}
            Hit::Found(n) => self.lead(n),
            Hit::Close => {
                self.leave();
                return;
            }
            Hit::Wheel | Hit::Light | Hit::Point => return,
            // The page of the styles sees to these itself.
            Hit::Look(_) | Hit::Shade(_) | Hit::Universal | Hit::Part(_) | Hit::Pick(_) | Hit::Mine(_) | Hit::Knob(_) | Hit::Flag(_) | Hit::Bases | Hit::Follow | Hit::Everywhere | Hit::Keep | Hit::Twin | Hit::Forget | Hit::Dress(_) => return,
            Hit::Plain => *self.hue() = None,
            Hit::Set(_) | Hit::Wide(_) | Hit::Own(_) | Hit::Bare(_) | Hit::OwnOn => self.cursor_press(hit),
            Hit::Paper => {
                if self.paper == 1 {
                    return;
                }
                self.paper = 1;
                let window = Win::of(self.hwnd);
                crate::walls::put_of_style(self.settings.style().name, self.look.dark, move |ok| window.tell(WM_PAPERED, if ok { 2 } else { 0 }));
                return self.redraw();
            }
            Hit::Tile(t) => return self.tile_press(t),
            Hit::Way(t) => return self.way_press(t),
            Hit::Papers(t) => return self.paper_press(t),
            Hit::Ends(what) => return crate::bar::ask(what),
            Hit::Pointers => (s.cursor, s.cursors) = (String::new(), true),
            Hit::Section(i) => {
                (self.tiles.corner, self.tiles.picks, self.tiles.drawing) = (None, false, None);
                (self.page, self.turned) = (i, ticks());
                crate::beat::on(self.hwnd, 5);
                self.redraw();
                return;
            }
            // The board keeps itself in the settings.
            Hit::Board(part) => {
                self.full = !crate::notch::put(part);
                self.settings = Settings::load();
                self.forget_near();
                return self.redraw();
            }
            Hit::Arrange => return crate::notch::arrange(),
            Hit::Fit(_) => return,
            Hit::Turn(i, value) => s.set_fit(i, value),
            Hit::Stand(side) => {
                s.dock_side = side;
                crate::dock::stand(side);
                return self.redraw();
            }
            Hit::Pinned => s.dock_pin = !s.dock_pin,
            Hit::Usual(dock) => fit_page::of(dock).iter().for_each(|&i| s.set_fit(i, crate::fit::FITS[i].usual)),
            Hit::Fixed(i) => {
                let name = crate::settings::FIXED[i].0;
                if s.hides(name) { s.hide.retain(|h| h != name) } else { s.hide.push(name.into()) }
            }
            Hit::Sign(i) if SIGNS[i].0 == "image" => {
                // Their own picture: asked for with the window of Windows, and a copy of it is kept, so that moving
                // the file later breaks nothing.
                let Some(file) = pick_image(self.hwnd) else { return };
                if std::fs::copy(&file, crate::dock::sign_file()).is_err() {
                    return;
                }
                s.dock_sign = "image".into();
            }
            Hit::Sign(i) => s.dock_sign = SIGNS[i].0.into(),
            Hit::Small(i) => s.pill_small = SMALL[i].0,
            Hit::Rest(i) => s.pill_rest = REST[i].0,
            Hit::Pack(i) => s.pack = crate::packs::STYLES[i].0.into(),
            Hit::Tell => {
                let mut said = format!("Dockt {}\r\n", crate::VERSION);
                said += &std::fs::read_to_string(join(&crate::settings::folder(), "media.txt")).unwrap_or_default();
                for line in crate::tasks::told() {
                    said += &format!("{line}\r\n");
                }
                crate::find::copy(&said);
                self.told = true;
            }
            Hit::Motion => {
                crate::find::copy(&crate::pace::report());
                self.told_motion = true;
            }
            Hit::Bring => {
                // Windows needs a few seconds for its list, so away from the window; the row says when it is done.
                self.brought = Some(usize::MAX);
                let window = Win::of(self.hwnd);
                std::thread::spawn(move || {
                    let _com = Com::start();
                    crate::tasks::bring();
                    let came = crate::bring::bring();
                    window.tell(WM_BROUGHT, came);
                });
                self.redraw();
                return;
            }
            Hit::Newer(_) => {
                if !matches!(crate::update::stand(), Stand::Looking | Stand::Found(What::Ready, _)) {
                    crate::bar::check();
                }
                return;
            }
            Hit::Donate => {
                crate::base::open("https://github.com/sponsors/zBashar", "");
                return;
            }
            Hit::Language(i) => s.choose_language(crate::tongue::ALL[i]),
            Hit::Row(_) => return,
            Hit::Side(i) if s.notched() => {
                // Beside the clock at rest, or not. Two at the most: a third takes the place of the first.
                let Some(name) = crate::board::Board::read(&s.board).parts().get(i).map(|p| crate::board::PARTS[*p].name.to_string()) else { return };
                if s.near.contains(&name) { s.near.retain(|n| *n != name) } else { s.near.push(name) }
                if s.near.len() > 2 {
                    s.near.remove(0);
                }
            }
            Hit::Off(i) if s.notched() => {
                if let Some(part) = crate::board::Board::read(&s.board).parts().get(i) {
                    self.press(Hit::Board(*part));
                }
                return;
            }
            Hit::Side(i) => {
                let Some(name) = s.more.get(i).cloned() else { return };
                if s.left.contains(&name) { s.left.retain(|l| *l != name) } else { s.left.push(name) }
            }
            Hit::Off(i) => {
                let Some(name) = s.more.get(i).cloned() else { return };
                s.turn(&name, false);
            }
            Hit::Town => {
                // The row of cities below is for this clock now, or for the weather again.
                self.clock = !self.clock;
                self.redraw();
                return;
            }
            Hit::Desk(tap) => return self.desk_tap(tap),
            Hit::Add(i) => {
                let name = MORE[i].0;
                let on = !s.has(name);
                // Weather and currency start with a choice that can be changed in the row below.
                if on && name == "weather" && s.town.is_empty() {
                    s.town = "Riyadh".into();
                }
                if on && matches!(name, "sun" | "prayer") && s.town.is_empty() {
                    s.town = "Riyadh".into();
                }
                if on && name == "rate" && s.rate.is_empty() {
                    s.rate = PAIRS[0].into();
                }
                s.turn(name, on);
            }
            Hit::City(i) if of_clock => s.world = WORLD[i].0.into(),
            Hit::City(i) => s.town = WORLD[i].0.into(),
            Hit::Pair(i) => s.rate = PAIRS[i].into(),
            Hit::Switch(i) => match i {
                0 => s.top = !s.top,
                1 => s.seconds = !s.seconds,
                2 => s.meters = !s.meters,
                3 => s.alt_tab = !s.alt_tab,
                4 => s.win_key = !s.win_key,
                5 => s.replace = !s.replace,
                6 => s.lyrics = !s.lyrics,
                7 => s.notes = !s.notes,
                8 => s.dock = !s.dock,
                9 => s.dock_zoom = !s.dock_zoom,
                10 => s.dock_hide = !s.dock_hide,
                11 => s.oled = !s.oled,
                12 => s.pill_all = !s.pill_all,
                14 => s.pill_colour = !s.pill_colour,
                15 => s.title = !s.title,
                16 => s.bar_flip = !s.bar_flip,
                19 => s.tests = !s.tests,
                20 => s.player_sign = !s.player_sign,
                21 => s.motion = !s.motion,
                22 => s.second = !s.second,
                23 => s.tiling = !s.tiling,
                24 => s.pops = !s.pops,
                25 => s.cursors = !s.cursors,
                27 => s.tile_join = !s.tile_join,
                28 => s.tile_alone = !s.tile_alone,
                29 => s.tile_keys_on = !s.tile_keys_on,
                30 => s.aside = !s.aside,
                31 => s.tile_handle = !s.tile_handle,
                // Dockt in place of Windows' whole desktop, from the next sign-in on.
                32 => crate::shell::set(!crate::shell::wanted()),
                // The notch hangs from the top edge, so it brings the bar there.
                26 => {
                    s.notch = !s.notched();
                    s.top |= s.notch;
                }
                17 | 18 => {
                    let what = if i == 17 { "clock" } else { "status" };
                    if s.left.iter().any(|l| l == what) { s.left.retain(|l| l != what) } else { s.left.push(what.into()) }
                }
                _ => start_with_windows(!starts_with_windows()),
            },
        }
        self.apply();
    }

    /// While a row is pulled: it takes the place the mouse is over.
    fn pull(&mut self, y: f32) {
        let Some(from) = self.pulled else { return };
        let parts = self.settings.notched().then(|| crate::board::Board::read(&self.settings.board).parts());
        let count = parts.as_ref().map_or(self.settings.more.len(), Vec::len);
        let to = (((y - LIST) / ROW).floor().max(0.) as usize + self.first).min(count.saturating_sub(1));
        if let Some(parts) = parts {
            if to != from && from < count && crate::notch::shift(parts[from], parts[to]) {
                self.settings = Settings::load();
                // A swap of two large parts puts it where the other was, wherever that is in the list.
                self.pulled = crate::board::Board::read(&self.settings.board).parts().iter().position(|p| *p == parts[from]);
                self.redraw();
            }
            return;
        }
        if to != from && from < count {
            let name = self.settings.more.remove(from);
            self.settings.more.insert(to, name);
            self.pulled = Some(to);
            self.apply();
        }
    }

    /// A rounded word to press. Gives back where the next one starts.
    fn chip(&mut self, x: f32, y: f32, words: &str, hit: Hit, on: bool, asleep: bool) -> f32 {
        let look = self.look;
        let w = self.canvas.measure(words, Font::Small) + 24.;
        let r = rect(x, y, x + w, y + 28.);
        let round = if self.square { 0. } else { 14. };
        let hot = self.hot == Some(hit) && !asleep;
        // What is chosen is filled with the accent, so that it is told from the others at a glance.
        self.canvas.fill(r, if on { look.accent } else if hot { look.selected } else { look.hover }, round);
        self.canvas.text_in(words, r, Font::Small, if asleep { look.faint } else if on { look.on_accent } else { look.text }, Align::Center, false);
        if !asleep {
            self.zones.push((r, hit));
            self.walk.about.push((hit, if on { Kind::Choice } else { Kind::Button }, words.into(), String::new(), on));
        }
        r.r + 8.
    }

    /// A small heading over a group of choices.
    fn label(&self, words: &str, y: f32) {
        // The heading the search led to is lit.
        let led = self.led == Some(words);
        if led {
            self.led_at.set(Some(y));
        }
        self.canvas.text(words, rect(LEFT + 2., y, RIGHT, y + 20.), Font::Small, if led { self.look.accent_text } else { self.look.dim });
    }

    /// The settings whose words hold what is typed, in English or in the language shown: at most nine.
    fn found(&self) -> Vec<(&'static str, usize)> {
        let want = crate::words::bare(&self.typed);
        if want.is_empty() {
            return Vec::new();
        }
        // What only the bar has is not found by somebody who has the notch.
        let bar = ["Bar at the top", "Swap left and right", "Clock on the left", "Status on the left", "Show on the bar", "CPU and RAM", "Window title", "Compact music player", "Match album colour", "Show player icon", "Lyrics (lrclib.net)", "Show timers and alerts"];
        let all = FIND.iter().copied().filter(|(words, _)| !self.settings.notched() || !bar.contains(words)).chain(crate::board::PARTS.iter().map(|p| (p.words, 4))).chain(crate::cards::KINDS.iter().map(|k| (k.1, 12)));
        let mut found: Vec<(u8, (&'static str, usize))> = Vec::new();
        for one in all {
            let names = [crate::words::bare(one.0), crate::words::bare(&crate::words::said(one.0))];
            // What begins with it comes first, then what holds it, then what other people call it.
            let rank = if names.iter().any(|n| n.starts_with(&want)) {
                0
            } else if names.iter().any(|n| n.contains(&want)) {
                1
            } else if want.chars().count() > 1 && ALSO.iter().any(|(words, others)| *words == one.0 && others.split(',').any(|o| crate::words::bare(o).starts_with(&want))) {
                2
            } else {
                continue;
            };
            if !found.iter().any(|f| f.1 == one) {
                found.push((rank, one));
            }
        }
        found.sort_by_key(|f| f.0);
        found.into_iter().take(9).map(|f| f.1).collect()
    }

    /// Goes to a setting the search found.
    fn lead(&mut self, n: usize) {
        if let Some((words, page)) = self.found().get(n).copied() {
            (self.page, self.turned, self.led) = (page, ticks(), Some(words));
            self.led_fresh = true;
            self.typed.clear();
            self.line.end();
            self.redraw();
        }
    }

    /// A tile with a sign, words and a switch at its end.
    fn switch(&mut self, r: Rect, sign: u16, words: &str, on: bool, hit: Hit) {
        self.walk.about.push((hit, Kind::Switch, words.into(), String::new(), on));
        let look = self.look;
        let round = if self.square { 0. } else { rules::CARD };
        let hot = self.hot == Some(hit);
        // In a group the ground is the group's: a row only lights under the mouse.
        if !self.grouped {
            self.canvas.fill(r, alpha(look.text, if hot { 0.10 } else { 0.06 }), round);
        } else if hot {
            self.canvas.fill(r, alpha(look.text, 0.05), round);
        }
        if self.led == Some(words) {
            // The setting the search led to wears a ring until something else is pressed.
            self.canvas.stroke(r.inset(1., 1.), look.accent_edge, round, 2.);
            self.led_at.set(Some(r.t));
        }
        let mut x = r.l + 12.;
        if sign != 0 {
            self.canvas.icon(sign, rect(r.l + 8., r.t, r.l + 40., r.b), 15., if on { look.text } else { look.dim });
            x = r.l + 44.;
        }
        let end = rect(r.r - 48., (r.t + r.b) / 2. - 10., r.r - 12., (r.t + r.b) / 2. + 10.);
        let room = rect(x, r.t, end.l - 8., r.b);
        let font = if self.canvas.measure(&crate::words::said(words), Font::Body) > room.w() - 2. { Font::Small } else { Font::Body };
        self.canvas.text(words, room, font, if on { look.text } else { look.dim });
        self.canvas.fill(end, if on { look.accent } else { alpha(look.text, 0.18) }, if self.square { 0. } else { 10. });
        let knob = if on { end.r - 10. } else { end.l + 10. };
        let (at, ink) = (dot(knob, (end.t + end.b) / 2.), if on { look.on_accent } else if look.dark { rgb(0xFFFFFF, 0.85) } else { alpha(look.text, 0.65) });
        if self.square { self.canvas.fill(rect(at.x - 6., at.y - 6., at.x + 6., at.y + 6.), ink, 0.) } else { self.canvas.circle(at, 7., ink) }
        self.zones.push((r, hit));
    }

    /// The ground of a tile that holds a picture of a choice, with its name under the picture.
    fn choice(&mut self, r: Rect, words: &str, on: bool, hit: Hit) -> Rect {
        let look = self.look;
        let round = if self.square { 0. } else { rules::CARD };
        let hot = self.hot == Some(hit);
        self.canvas.fill(r, alpha(look.text, if on { 0.14 } else if hot { 0.10 } else { 0.06 }), round);
        if on {
            self.canvas.stroke(r, look.accent_edge, round, 2.);
        }
        self.canvas.text_in(words, rect(r.l + 4., r.b - 26., r.r - 4., r.b - 6.), Font::Small, if on { look.text } else { look.dim }, Align::Center, false);
        self.zones.push((r, hit));
        self.walk.about.push((hit, Kind::Choice, words.into(), String::new(), on));
        rect(r.l, r.t + 6., r.r, r.b - 28.)
    }

    /// Switches as one group, a row each, from `y` on: the words at the start, the switch at the end, a thin line
    /// between two rows. Gives back where the group ends.
    fn switches(&mut self, which: &[(usize, u16)], y: f32) -> f32 {
        let rows: Vec<(u16, &str, bool, Hit)> = which.iter().map(|(i, sign)| (*sign, SWITCHES[*i], self.switched(*i), Hit::Switch(*i))).collect();
        self.group(&rows, y)
    }

    fn group(&mut self, rows: &[(u16, &str, bool, Hit)], y: f32) -> f32 {
        const EACH: f32 = 44.;
        let look = self.look;
        let whole = rect(LEFT, y, RIGHT, y + rows.len() as f32 * EACH);
        self.canvas.fill(whole, alpha(look.text, 0.06), if self.square { 0. } else { rules::CARD });
        self.grouped = true;
        for (n, (sign, words, on, hit)) in rows.iter().enumerate() {
            let r = rect(LEFT, y + n as f32 * EACH, RIGHT, y + (n + 1) as f32 * EACH);
            if n > 0 {
                self.canvas.fill(rect(r.l + if *sign != 0 { 44. } else { 12. }, r.t - 0.5, r.r - 12., r.t + 0.5), alpha(look.text, 0.10), 0.);
            }
            self.switch(r, *sign, words, *on, *hit);
        }
        self.grouped = false;
        whole.b + 8.
    }


    fn paint(&mut self) {
        // The pane grows out of its top edge first, then its groups arrive one after another.
        let since = ticks().saturating_sub(self.born);
        self.canvas.carry(self.born, self.gone, 2, if self.gone > 0 { rules::LEAVE } else { rules::GROW * 1.25 });
        if !self.canvas.begin(rgb(0, 0.)) {
            return;
        }
        // The places are kept as they are seen; on a page that scrolls the things are drawn further down.
        let slid = if scrolls(self.page) { self.slid } else { 0. };
        self.canvas.touched(self.hot.and_then(|h| self.zones.iter().rev().find(|z| z.1 == h).map(|z| if z.0.l >= LEFT { rect(z.0.l, z.0.t + slid, z.0.r, z.0.b + slid) } else { z.0 })));
        self.zones.clear();
        self.slides.clear();
        self.walk.knobs.clear();
        self.walk.about.clear();
        self.canvas.mirror(crate::words::arabic(), WIDE);
        let look = self.look;
        let whole = rect(0., 0., WIDE, TALL);
        let round = if self.square { 0. } else { rules::PANEL };
        self.canvas.veil(rules::grown(since));
        self.canvas.fill(whole, crate::look::ground(&look), round);
        // The sections stand on a ground of their own, a shade apart from what they open.
        self.canvas.push(rect(0., 0., SECTIONS, TALL));
        self.canvas.fill(whole, alpha(look.text, 0.05), round);
        self.canvas.pop();
        self.canvas.stroke(whole, if self.square { look.text } else { look.line }, round, if self.square { 1.5 } else { 1. });
        self.canvas.text("Dockt settings", rect(20., 16., SECTIONS - 8., 48.), Font::Strong, look.text);
        let close = rect(WIDE - 48., 16., WIDE - 16., 48.);
        if self.hot == Some(Hit::Close) {
            self.canvas.fill(close, look.hover, if self.square { 0. } else { 16. });
        }
        self.canvas.icon(0xE711, close, 12., look.dim);
        self.zones.push((close, Hit::Close));

        // ---- the sections, under a line that finds a setting by its words
        self.canvas.part(rules::content(since, 0), 6.);
        let field = rect(12., HEAD - 6., SECTIONS - 12., HEAD + 26.);
        self.canvas.fill(field, alpha(look.text, 0.07), if self.square { 0. } else { rules::ROW });
        self.canvas.icon(0xE721, rect(field.l + 2., field.t, field.l + 30., field.b), 12., look.dim);
        self.line_at = rect(field.l + 30., field.t, field.r - 8., field.b);
        let typed = self.typed.clone();
        // One caret at a time: in the line one types in, and only while this window has the keyboard.
        let awake = AWAKE.load(std::sync::atomic::Ordering::Relaxed) && unsafe { GetForegroundWindow() } == self.hwnd;
        self.line.quiet = self.focus != 0 || !awake || self.walk.on.is_some_and(|on| on.0 != Hit::Find);
        self.other_line.iter_mut().for_each(|l| l.quiet = !awake);
        self.line.draw(&self.canvas, &typed, "Search", self.line_at, Font::Body, &look);
        self.zones.push((field, Hit::Find));
        let found = self.found();
        for (n, (words, page)) in found.iter().enumerate() {
            let r = rect(12., HEAD + 36. + n as f32 * 46., SECTIONS - 12., HEAD + 36. + n as f32 * 46. + 44.);
            if self.hot == Some(Hit::Found(n)) || n == 0 {
                self.canvas.fill(r, alpha(look.text, if self.hot == Some(Hit::Found(n)) { 0.12 } else { 0.06 }), if self.square { 0. } else { rules::ROW });
            }
            self.canvas.text(words, rect(r.l + 10., r.t + 3., r.r - 6., r.t + 24.), Font::Body, look.text);
            self.canvas.text(self.page_name(*page), rect(r.l + 10., r.t + 22., r.r - 6., r.b - 2.), Font::Small, look.dim);
            self.zones.push((r, Hit::Found(n)));
        }
        if !typed.trim().is_empty() && found.is_empty() {
            self.canvas.text("No results", rect(22., HEAD + 40., SECTIONS - 12., HEAD + 70.), Font::Body, look.dim);
        }
        for (place, n) in ORDER.into_iter().enumerate().filter(|_| typed.trim().is_empty()) {
            let (words, sign) = (self.page_name(n), &PAGES[n].1);
            let r = rect(12., HEAD + 36. + place as f32 * 30., SECTIONS - 12., HEAD + 36. + place as f32 * 30. + 29.);
            let on = ways_page::parent(self.page) == n;
            let hot = self.hot == Some(Hit::Section(n));
            if on || hot {
                self.canvas.fill(r, if on { alpha(look.text, 0.12) } else { alpha(look.text, 0.06) }, if self.square { 0. } else { rules::ROW });
            }
            let ink = if on { look.text } else { look.dim };
            let spot = rect(r.l + 6., r.t, r.l + 38., r.b);
            let (mx, my) = ((spot.l + spot.r) / 2., (spot.t + spot.b) / 2.);
            match sign {
                // The bar: a screen with a strip at its top. The dock: one with a shelf at its foot.
                0 | 1 => {
                    self.canvas.stroke(rect(mx - 9., my - 7., mx + 9., my + 7.), ink, 3., 1.2);
                    if *sign == 0 { self.canvas.fill(rect(mx - 6., my - 4.5, mx + 6., my - 2.), ink, 1.) } else { self.canvas.fill(rect(mx - 5., my + 1.5, mx + 5., my + 4.5), ink, 1.5) }
                }
                2 => {
                    for (dx, dy) in [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)] {
                        self.canvas.fill(rect(mx + dx * 4. - 3., my + dy * 4. - 3., mx + dx * 4. + 3., my + dy * 4. + 3.), ink, 1.);
                    }
                }
                glyph => self.canvas.icon(*glyph, spot, 15., ink),
            }
            self.canvas.text(words, rect(r.l + 42., r.t, r.r - 6., r.b), if on { Font::Strong } else { Font::Body }, ink);
            self.zones.push((r, Hit::Section(n)));
            self.walk.about.push((Hit::Section(n), Kind::Page, words.into(), String::new(), on));
        }
        self.newer(rect(12., TALL - 92., SECTIONS - 12., TALL - 46.), false);
        let half = (SECTIONS - 24. - 6.) / 2.;
        // Two halves, unless the longer word needs more than its own.
        let first = half.max(self.canvas.measure(&crate::words::said("Restart"), Font::Small) + 16.);
        for (words, what, l, right) in [("Restart", crate::bar::RESTART, 12., 12. + first), ("Quit", crate::bar::QUIT, 18. + first, SECTIONS - 12.)] {
            let r = rect(l, TALL - 40., right, TALL - 12.);
            self.canvas.fill(r, alpha(look.text, if self.hot == Some(Hit::Ends(what)) { 0.12 } else { 0.06 }), if self.square { 0. } else { 14. });
            self.canvas.text_in(words, r, Font::Small, look.text, Align::Center, false);
            self.zones.push((r, Hit::Ends(what)));
        }

        // ---- what the section holds: it arrives a little after a turn, from just below its place
        let turn = if self.turned > self.born { rules::ease(ticks().saturating_sub(self.turned) as f32 / 180.) } else { rules::content(since, 1) };
        self.canvas.part(turn, 6.);
        self.canvas.text(self.page_name(self.page), rect(LEFT + 2., 16., RIGHT - 60., 48.), Font::Title, look.text);
        self.tabs();
        // A section with more than fits is one column that scrolls, softly, under its heading.
        let long = scrolls(self.page);
        let view = rect(SECTIONS + 1., HEAD - 10., WIDE - 2., TALL - 16.);
        let from = self.zones.len();
        if self.slid_page != self.page {
            (self.slid_page, self.slid, self.slide_to) = (self.page, 0., 0.);
        }
        if long {
            let now = ticks();
            if (self.slid - self.slide_to).abs() > 0.5 {
                self.slid = rules::follow(self.slid, self.slide_to, now.saturating_sub(self.slid_at).min(50) as f32);
            } else {
                self.slid = self.slide_to;
            }
            self.slid_at = now;
            self.canvas.push(view);
            self.canvas.nudge(0., -self.slid);
            crate::ruler::view(Some(rect(view.l, view.t + self.slid, view.r, view.b + self.slid)));
            self.canvas.part(turn, 6.);
        }
        self.led_at.set(None);
        match self.page {
            0 => self.looks_page(),
            1 => self.bar_page(),
            2 => self.dock_page(),
            3 => self.song_page(),
            4 => self.widgets_page(),
            cursors_page::PAGE => self.cursors_page(),
            tiles_page::PAGE => self.tiles_page(),
            tiles_page::CORNERS => self.corners_page(),
            papers_page::PAGE => self.papers_page(),
            ways_page::BEHAVES => self.behaves_page(),
            ways_page::APPS => self.apps_page(),
            ways_page::DOCKS => self.docks_page(),
            ways_page::ALARMS => self.alarms_page(),
            ways_page::BACKUP => self.backup_page(),
            desk_page::PAGE => self.desk_page(),
            5 => {
                self.label("Replace in Windows", HEAD);
                let y = self.switches(&[(5, 0), (32, 0), (4, 0), (3, 0), (24, 0)], HEAD + 24.);
                self.label("General", y + 8.);
                let y = self.switches(&[(13, 0), (7, 0), (21, 0), (19, 0)], y + 32.);
                self.label("Display", y + 8.);
                let y = self.switches(&[(11, 0)], y + 32.);
                let y = self.ways_of(&["Battery saver"], y + 8.);
                self.label("From Windows", y + 8.);
                let r = rect(LEFT, y + 32., RIGHT, y + 32. + 56.);
                let hot = self.hot == Some(Hit::Bring);
                self.canvas.fill(r, alpha(look.text, if hot { 0.10 } else { 0.06 }), if self.square { 0. } else { rules::CARD });
                self.canvas.icon(0xE718, rect(r.l + 8., r.t, r.l + 44., r.b), 15., look.dim);
                self.canvas.text("Import pins from Windows", rect(r.l + 48., r.t + 8., r.r - 40., r.t + 30.), Font::Body, look.text);
                let said = match self.brought {
                    None => "Copies your pinned taskbar and Start apps".to_string(),
                    Some(usize::MAX) => "Loading...".to_string(),
                    Some(0) => "All pins already imported".to_string(),
                    Some(n) => crate::words::with("{} imported", &[&n.to_string()]),
                };
                self.canvas.text(&said, rect(r.l + 48., r.t + 28., r.r - 40., r.b - 6.), Font::Small, look.dim);
                self.zones.push((r, Hit::Bring));
            }
            6 => {
                self.label("Language", HEAD);
                let language = match self.settings.language.as_str() {
                    "en" => 1,
                    "ar" => 2,
                    _ => 0,
                };
                let each = (RIGHT - LEFT - 16.) / 3.;
                for (i, (words, letters)) in [("Match Windows", "Aa ع"), ("English", "Aa"), ("العربية", "ع")].into_iter().enumerate() {
                    let r = rect(LEFT + i as f32 * (each + 8.), HEAD + 24., LEFT + i as f32 * (each + 8.) + each, HEAD + 24. + 120.);
                    let picture = self.choice(r, words, language == i, Hit::Language(i));
                    self.canvas.text_in(letters, picture, Font::Title, look.text, Align::Center, false);
                }
            }
            _ => {
                let card = rect(LEFT, HEAD, RIGHT, HEAD + 96.);
                self.canvas.fill(card, alpha(look.text, 0.06), if self.square { 0. } else { rules::CARD });
                self.canvas.text(crate::NAME, rect(card.l + 16., card.t + 12., card.r, card.t + 48.), Font::Title, look.text);
                self.canvas.text(&crate::words::with("Version {}", &[crate::VERSION]), rect(card.l + 16., card.t + 52., card.r, card.t + 72.), Font::Small, look.dim);
                // Looking for a new version, a new start and leaving stand at the left, on every page.
                // One quiet line, here and nowhere else.
                let r = rect(LEFT, card.b + 8., RIGHT, card.b + 8. + 56.);
                let hot = self.hot == Some(Hit::Donate);
                self.canvas.fill(r, alpha(look.text, if hot { 0.10 } else { 0.06 }), if self.square { 0. } else { rules::CARD });
                self.canvas.icon(0xEB51, rect(r.l + 8., r.t, r.l + 44., r.b), 15., look.dim);
                self.canvas.text("Buy me a cup of tea", rect(r.l + 48., r.t + 8., r.r - 40., r.t + 30.), Font::Body, look.text);
                self.canvas.text("Dockt is free. Support its development.", rect(r.l + 48., r.t + 28., r.r - 40., r.b - 6.), Font::Small, look.dim);
                self.canvas.icon(0xE8A7, rect(r.r - 40., r.t, r.r - 8., r.b), 12., look.dim);
                self.zones.push((r, Hit::Donate));
                // What Windows says about its players and what is known about the dock's signs: not shown, but one
                // press copies it, for sending along when something is wrong.
                let r = rect(LEFT, r.b + 12., RIGHT, r.b + 12. + 56.);
                let hot = self.hot == Some(Hit::Tell);
                self.canvas.fill(r, alpha(look.text, if hot { 0.10 } else { 0.06 }), if self.square { 0. } else { rules::CARD });
                self.canvas.icon(0xE8C8, rect(r.l + 8., r.t, r.l + 44., r.b), 15., look.dim);
                self.canvas.text("Copy diagnostics", rect(r.l + 48., r.t + 8., r.r - 40., r.t + 30.), Font::Body, look.text);
                self.canvas.text(if self.told { "Copied" } else { "For bug reports" }, rect(r.l + 48., r.t + 28., r.r - 40., r.b - 6.), Font::Small, look.dim);
                self.zones.push((r, Hit::Tell));
                // How the movements went on this PC: numbers only, and only when it is pressed.
                let r = rect(LEFT, r.b + 12., RIGHT, r.b + 12. + 56.);
                let hot = self.hot == Some(Hit::Motion);
                self.canvas.fill(r, alpha(look.text, if hot { 0.10 } else { 0.06 }), if self.square { 0. } else { rules::CARD });
                self.canvas.icon(0xE916, rect(r.l + 8., r.t, r.l + 44., r.b), 15., look.dim);
                self.canvas.text("Copy motion report", rect(r.l + 48., r.t + 8., r.r - 40., r.t + 30.), Font::Body, look.text);
                self.canvas.text(if self.told_motion { "Copied" } else { "Animation timings on this PC" }, rect(r.l + 48., r.t + 28., r.r - 40., r.b - 6.), Font::Small, look.dim);
                self.zones.push((r, Hit::Motion));
            }
        }
        self.walkable(from, long);
        if long {
            self.ring(true);
            crate::ruler::view(None);
            self.canvas.nudge(0., 0.);
            self.canvas.part(turn, 6.);
            self.canvas.pop();
            // What was drawn lies where it was scrolled to: so do the places that answer the mouse.
            let slid = self.slid;
            self.deep = self.zones[from..].iter().map(|z| z.0.b).fold(0., f32::max) + 20.;
            let mut kept = Vec::new();
            for (mut r, hit) in self.zones.split_off(from) {
                (r.t, r.b) = ((r.t - slid).max(view.t), (r.b - slid).min(view.b));
                if r.b - r.t > 6. {
                    kept.push((r, hit));
                }
            }
            self.zones.extend(kept);
            let most = (self.deep - view.b).max(0.);
            self.slide_to = self.slide_to.between(0., most);
            if std::mem::take(&mut self.led_fresh)
                && let Some(y) = self.led_at.get()
            {
                // The setting the search led to comes into sight.
                self.slide_to = (y - 220.).between(0., most);
                crate::beat::on(self.hwnd, 5);
            }
            if most > 0. {
                let track = rect(WIDE - 9., view.t + 6., WIDE - 5., view.b - 6.);
                let part = (view.b - view.t) / (self.deep - view.t);
                let top = track.t + (track.b - track.t) * (1. - part) * (self.slid / most).clamp(0., 1.);
                self.canvas.fill(rect(track.l, top, track.r, top + (track.b - track.t) * part), alpha(look.text, 0.22), 2.);
            }
        } else {
            self.led_fresh = false;
        }
        self.canvas.part(1., 0.);
        self.spoken(view);
        self.ring(false);
        if self.page == cursors_page::PAGE {
            self.point_out();
        }
        self.canvas.end();
    }

    /// The styles, each as a small picture of itself in its own material, and under them the one colour.
    /// The one colour: a wheel to pull a point about on, how light it is, and what becomes of it in this style.
    fn colour(&mut self, top: f32) {
        let look = self.look;
        let card = rect(LEFT, top, RIGHT, top + 252.);
        self.canvas.fill(card, look.plate(), if self.square { 0. } else { rules::CARD });
        let size = card.h() - 32.;
        let at = rect(card.l + 16., card.t + 16., card.l + 16. + size, card.t + 16. + size);
        self.wheel_at = at;
        let pixels = (size * self.canvas.scale()).round() as u32;
        if self.canvas.lost.replace(false) {
            self.wheel = None;
            self.offers = None;
            self.shown.lost();
            self.papers.lost();
        }
        if self.wheel.as_ref().is_none_or(|w| (w.0, w.1) != (60, pixels)) {
            self.wheel = self.canvas.bitmap(&wheel(pixels, 1.)).map(|b| (60, pixels, b));
        }
        if let Some((_, _, picture)) = &self.wheel {
            self.canvas.picture(picture, at, 0., 1.);
        }
        let now = self.picked_now();
        let chosen = *self.turned_colour();
        let shown = [now.r, now.g, now.b].iter().fold(0u32, |all, v| all << 8 | (v * 255.).round() as u32);
        let (turn, out, _) = crate::colour::place(chosen.unwrap_or(shown));
        let (y, x) = (turn * std::f32::consts::TAU).sin_cos();
        let spot = dot((at.l + at.r) / 2. + x * out * size / 2., (at.t + at.b) / 2. - y * out * size / 2.);
        // The wheel turns the same way in Arabic, so the point is set there where the picture has it.
        let spot = if crate::words::arabic() { dot(at.l + at.r - spot.x, spot.y) } else { spot };
        let big = if self.turning == Some(Hit::Wheel) || self.hot == Some(Hit::Wheel) { 12. } else { 10. };
        self.canvas.circle(spot, big + 1., rgb(0, 0.35));
        self.canvas.circle(spot, big, rgb(0xFFFFFF, 1.));
        self.canvas.circle(spot, big - 2.5, rgb(chosen.unwrap_or(shown), 1.));
        self.zones.push((at, Hit::Wheel));

        let (l, r) = (at.r + 28., card.r - 20.);
        self.canvas.text("Colour", rect(l, card.t + 12., r, card.t + 36.), Font::Strong, look.text);
        if chosen.is_some() {
            let w = self.canvas.measure("Reset colour", Font::Small) + 24.;
            self.chip(r - w, card.t + 10., "Reset colour", Hit::Plain, false, false);
        }
        // ---- how light
        let line = rect(l, card.t + 56., r, card.t + 72.);
        self.light_at = line;
        let (h, c) = (turn, out);
        for n in 0..24 {
            let part = |n: f32| line.l + line.w() * n / 24.;
            self.canvas.fill(rect(part(n as f32), line.t, part(n as f32 + 1.) + 0.5, line.b), rgb(crate::colour::wheel(h, c.max(0.02), (n as f32 + 0.5) / 24.), 1.), 0.);
        }
        self.canvas.stroke(line, look.line, 0., 1.);
        let x = line.l + line.w() * self.light;
        self.canvas.circle(dot(x, (line.t + line.b) / 2.), 11., rgb(0, 0.35));
        self.canvas.circle(dot(x, (line.t + line.b) / 2.), 10., rgb(0xFFFFFF, 1.));
        self.zones.push((rect(line.l - 8., line.t - 8., line.r + 8., line.b + 8.), Hit::Light));
        // ---- what goes with the style: offered, and never put on without a press.
        let (style, dark) = (self.settings.look, look.dark);
        let accent = crate::cursor::colour(&self.settings, &look);
        let pixels = |v: f32| (v * self.canvas.scale()).round().max(1.) as usize;
        if self.offers.as_ref().is_none_or(|o| o.0 != (style, dark, accent, pixels(1.))) {
            let name = STYLES[style].name;
            let (w, h) = (pixels(OFFER.0), pixels(OFFER.1));
            let scene = crate::scenes::SCENES.iter().position(|s| s.0 == name).unwrap_or(0);
            let paper = self.canvas.bitmap(&Picture { width: w as i32, height: h as i32, pixels: crate::scenes::draw(scene, dark, w, h), ..Default::default() });
            let side = pixels(30.) as u32;
            let set = crate::arrows::set(name, dark, accent);
            let arrow = crate::cursor::paint(&set, crate::arrows::Kind::Arrow, 0., 0., set.hot(crate::arrows::Kind::Arrow, (0., 0.)), side).and_then(|mut data| {
                for p in data.chunks_exact_mut(4) {
                    for n in 0..3 {
                        p[n] = (p[n] as u32 * p[3] as u32 / 255) as u8;
                    }
                }
                self.canvas.bitmap(&Picture { width: side as i32, height: side as i32, pixels: data, ..Default::default() })
            });
            self.offers = Some(((style, dark, accent, pixels(1.)), paper, arrow));
            if self.paper != 1 {
                self.paper = if crate::walls::wears(name, dark) { 2 } else { 0 };
            }
        }
        let round = if self.square { 0. } else { rules::ROW };
        let on = self.settings.cursors && self.settings.cursor.is_empty();
        for (n, (title, words, hit, used)) in [
            ("Wallpaper", ["Use wallpaper", "Applying...", "Wallpaper in use"][self.paper.min(2)], Hit::Paper, self.paper == 2),
            ("Cursors", if on { "Cursors in use" } else { "Use cursors" }, Hit::Pointers, on),
        ].into_iter().enumerate() {
            let top = card.b - 16. - 2. * OFFER.1 - 12. + n as f32 * (OFFER.1 + 12.);
            let small = rect(l, top, l + OFFER.0, top + OFFER.1);
            self.canvas.fill(small, look.hover, round);
            if let Some((_, paper, arrow)) = &self.offers {
                let middle = dot((small.l + small.r) / 2., (small.t + small.b) / 2.);
                match (n, paper, arrow) {
                    (0, Some(p), _) => self.canvas.picture(p, small, round, 1.),
                    (1, _, Some(a)) => self.canvas.picture(a, rect(middle.x - 15., middle.y - 15., middle.x + 15., middle.y + 15.), 0., 1.),
                    _ => {}
                }
            }
            self.canvas.stroke(small, look.line, round, 1.);
            self.canvas.text(title, rect(small.r + 14., top, r - 170., top + OFFER.1), Font::Body, look.text);
            // What is in use is said, with a tick; only what can be pressed looks like a button.
            let (w, y) = (self.canvas.measure(words, Font::Small), top + OFFER.1 / 2.);
            if used {
                self.canvas.icon(0xE73E, rect(r - w - 24., y - 10., r - w - 4., y + 10.), 12., look.accent_text);
                self.canvas.text(words, rect(r - w, y - 14., r + 4., y + 14.), Font::Small, look.text);
            } else {
                self.chip(r - w - 24., y - 14., words, hit, false, hit == Hit::Paper && self.paper == 1);
            }
        }
    }

    /// The line that looks for a new version: what it does, and what came of it under that.
    fn newer(&mut self, r: Rect, own: bool) {
        let hit = Hit::Newer(own);
        let look = self.look;
        let stand = crate::update::stand();
        let version = crate::words::with("Version {}", &[crate::VERSION]);
        let (sign, words, says, busy) = match &stand {
            Stand::Quiet => (0xE895u16, "Check for updates", version, false),
            Stand::Looking => (0xE895, "Checking for updates...", version, true),
            Stand::Found(What::Latest, _) => (0xE73E, "Up to date", version, false),
            Stand::Found(What::Ready, v) => (0xE895, "Updating...", if v.is_empty() { version } else { crate::words::with("Version {} is ready", &[v]) }, true),
            Stand::Found(What::Unreachable, _) => (0xEB55, "No connection", crate::words::said("Press to try again").to_string(), false),
            Stand::Found(What::Refused, _) => (0xE7BA, "The update file was damaged", crate::words::said("Press to try again").to_string(), false),
            Stand::Found(What::Blocked, _) => (0xE7BA, "Couldn't install the update", crate::words::said("Press to try again").to_string(), false),
        };
        let hot = self.hot == Some(hit);
        self.canvas.fill(r, alpha(look.text, if hot { 0.10 } else { 0.06 }), if self.square { 0. } else { rules::CARD });
        let spot = rect(r.l + 8., r.t, r.l + 44., r.b);
        if busy {
            // The two arrows go round for as long as it takes.
            let turn = if rules::still() { 0. } else { (ticks() % 1100) as f32 / 1100. };
            self.canvas.posed(sign, spot, 15., look.text, Pose { turn, ..crate::look::REST });
            crate::beat::on(self.hwnd, 5);
        } else {
            self.canvas.icon(sign, spot, 15., look.dim);
        }
        let middle = (r.t + r.b) / 2.;
        let room = rect(r.l + 46., middle - 20., r.r - 6., middle + 2.);
        let font = if self.canvas.measure(&crate::words::said(words), Font::Body) > room.w() - 2. { Font::Small } else { Font::Body };
        self.canvas.text(words, room, font, look.text);
        self.canvas.text(&says, rect(room.l, middle, room.r, middle + 20.), Font::Small, look.dim);
        self.zones.push((r, hit));
    }

    /// The point on the wheel, or the light, follows the mouse. The settings are written when it is let go.
    fn turn_wheel(&mut self, l: LPARAM) {
        let Some(what) = self.turning else { return };
        let mut p = self.spot(l);
        if scrolls(self.page) {
            p.y += self.slid;
        }
        let of_cursors = self.page == cursors_page::PAGE;
        let (turn, out, _) = self.hue().map_or((0., 0., 0.), crate::colour::place);
        let picked = Some(if what == Hit::Light {
            let at = self.light_at;
            self.light = if of_cursors { (at.b - p.y) / at.h() } else { (p.x - at.l) / at.w() }.clamp(0., 1.);
            crate::colour::wheel(turn, out, self.light)
        } else {
            let at = self.wheel_at;
            let (mut x, y) = ((p.x - (at.l + at.r) / 2.) / (at.w() / 2.), ((at.t + at.b) / 2. - p.y) / (at.h() / 2.));
            if crate::words::arabic() {
                x = -x;
            }
            // A colour is wanted as the wheel shows it: out of near black it comes back to full light.
            if self.light < 0.2 {
                self.light = 1.;
            }
            crate::colour::wheel(y.atan2(x) / std::f32::consts::TAU, x.hypot(y).min(1.), self.light)
        });
        self.turned_to(picked);
    }

    /// The wheel or its light was moved to this colour, by the mouse or by the keys.
    fn turned_to(&mut self, picked: Option<u32>) {
        *self.hue() = picked;
        if self.page == cursors_page::PAGE {
            return self.redraw();
        }
        // A background is worn as it was picked: light or dark follows it, instead of turning it.
        if let (2, Some(ground)) = (self.pick, picked) {
            self.suit.dark = Some(crate::colour::on(ground) == 0xFFFFFF);
        }
        self.try_on();
    }

    /// The bar: a picture of it as it is set, and each of its own things to show or to take off.
    /// The small notch as it is with a song.
    fn notch_picture(&mut self) -> Rect {
        let look = self.look;
        let round = if self.square { 0. } else { rules::CARD };
        let card = rect(LEFT, HEAD, RIGHT, HEAD + 72.);
        self.canvas.backdrop(card, round);
        self.canvas.fill(card, alpha(look.base, 0.25), round);
        let own = |r: f32| if look.radius == 0. { 0. } else { r };
        let (time, w) = crate::notch::small_clock(&self.canvas);
        let (mid, t, b) = ((card.l + card.r) / 2., card.t + 8., card.t + 40.);
        // One piece, as wide on both sides of the time: the cover at the left, what plays at the right.
        let whole = rect(mid - w / 2. - 30., t, mid + w / 2. + 30., b);
        self.canvas.surface(whole, own(16.), &look);
        self.canvas.figures(&time, dot(mid, (t + b) / 2.), 15., look.text);
        self.canvas.fill(rect(whole.l + 6., t + 6., whole.l + 26., b - 6.), look.accent, own(10.));
        for (k, tall) in [5f32, 9., 7., 4.].into_iter().enumerate() {
            let x = whole.r - 28. + k as f32 * 5.;
            self.canvas.fill(rect(x, (t + b) / 2. - tall, x + 3., (t + b) / 2. + tall), look.text, own(1.5));
        }
        card
    }

    /// The notch: how it looks when it is small, what is on it when it is open, and where it stands.
    fn notch_page(&mut self) {
        let card = self.notch_picture();
        self.label("Notch content", card.b + 14.);
        let board = crate::board::Board::read(&self.settings.board);
        let (mut x, mut y) = (LEFT, card.b + 38.);
        for (n, part) in crate::board::PARTS.iter().enumerate().filter(|(n, _)| crate::notch::knows(*n)) {
            if x > LEFT && x + self.canvas.measure(&crate::words::said(part.words), Font::Small) + 24. > RIGHT {
                (x, y) = (LEFT, y + 34.);
            }
            x = self.chip(x, y, part.words, Hit::Board(n), board.has(n), false);
        }
        y += 44.;
        self.chip(LEFT, y, "Customize", Hit::Arrange, false, false);
        y += 44.;
        self.label("Position", y);
        let y = self.switches(&[(26, 0xE96D), (1, 0xE916), (22, 0xE7F4)], y + 24.);
        self.fits_of(false, y);
    }

    fn bar_page(&mut self) {
        if self.settings.notched() {
            return self.notch_page();
        }
        let look = self.look;
        let s = self.settings.clone();
        let card = rect(LEFT, HEAD, RIGHT, HEAD + 72.);
        let round = if self.square { 0. } else { rules::CARD };
        self.canvas.backdrop(card, round);
        self.canvas.fill(card, alpha(look.base, 0.25), round);
        let (t, b) = if s.top { (card.t + 12., card.t + 36.) } else { (card.b - 36., card.b - 12.) };
        let pill = |c: &Canvas, l: f32, r: f32| c.surface(rect(l, t, r, b), if look.radius == 0. { 0. } else { 12. }, &look);
        // What stands at the end with the clock: from the edge inwards. Swapped, the picture is turned around.
        let turned = s.bar_flip;
        let at = |from_end: f32, w: f32| if turned { (card.l + 12. + from_end, card.l + 12. + from_end + w) } else { (card.r - 12. - from_end - w, card.r - 12. - from_end) };
        let mut used = 0.;
        let (clock, date) = (!s.hides("clock"), !s.hides("date"));
        if clock || date {
            let w = if clock && date { 104. } else { 60. };
            let (l, r) = at(used, w);
            pill(&self.canvas, l, r);
            let says = match (clock, date) {
                (true, true) => "11:57  ·  Sat 26",
                (true, false) => "11:57",
                _ => "Sat 26",
            };
            self.canvas.text_in(says, rect(l, t, r, b), Font::Small, look.text, Align::Center, false);
            used += w + 6.;
        }
        let signs: Vec<u16> = [("arrow", 0xE70Du16), ("network", 0xE701), ("sound", 0xE767), ("battery", 0xE83F)].iter().filter(|f| !s.hides(f.0)).map(|f| f.1).collect();
        if !signs.is_empty() {
            let w = 14. + signs.len() as f32 * 22.;
            let (l, r) = at(used, w);
            pill(&self.canvas, l, r);
            for (n, sign) in signs.iter().enumerate() {
                let x = if turned { l + 7. + (signs.len() - 1 - n) as f32 * 22. } else { l + 7. + n as f32 * 22. };
                self.canvas.icon(*sign, rect(x, t, x + 22., b), 12., look.text);
            }
            used += w + 6.;
        }
        if s.meters {
            let (l, r) = at(used, 66.);
            pill(&self.canvas, l, r);
            self.canvas.text_in("CPU  RAM", rect(l, t, r, b), Font::Small, look.dim, Align::Center, false);
        }
        if !s.hides("song") {
            let mid = (card.l + card.r) / 2.;
            pill(&self.canvas, mid - 50., mid + 50.);
            self.canvas.fill(rect(mid - 43., t + 5., mid - 29., b - 5.), look.accent, 3.);
            self.canvas.text("Music", rect(mid - 23., t, mid + 26., b), Font::Small, look.text);
            for k in 0..3 {
                self.canvas.fill(rect(mid + 28. + k as f32 * 5., t + 7. + k as f32 * 2., mid + 31. + k as f32 * 5., b - 7. - k as f32 * 2.), look.accent, 1.5);
            }
        }
        if s.title {
            let (l, r) = if turned { (card.r - 12. - 110., card.r - 12.) } else { (card.l + 12., card.l + 122.) };
            pill(&self.canvas, l, r);
            self.canvas.text_in("Window title", rect(l, t, r, b), Font::Small, look.dim, Align::Center, false);
        }

        self.label("Show on the bar", card.b + 12.);
        let mut rows: Vec<(u16, &str, bool, Hit)> = crate::settings::FIXED.iter().enumerate().map(|(i, (name, words, sign))| (*sign, *words, !s.hides(name), Hit::Fixed(i))).collect();
        rows.push((0xE9D9, SWITCHES[2], s.meters, Hit::Switch(2)));
        rows.push((0xE8A7, SWITCHES[15], s.title, Hit::Switch(15)));
        rows.push((0xE916, SWITCHES[1], s.seconds, Hit::Switch(1)));
        let y = self.group(&rows, card.b + 36.) + 4.;
        self.label("Position", y);
        self.switches(&[(26, 0xE96D), (0, 0xE74A), (16, 0xE8AB), (17, 0xE823), (18, 0xE701), (22, 0xE7F4)], y + 24.);
    }

    /// The dock: a picture of it as it is set, its first sign, its size, and how it behaves.
    fn dock_page(&mut self) {
        let look = self.look;
        let s = self.settings.clone();
        let round = if self.square { 0. } else { rules::CARD };
        let card = rect(LEFT, HEAD, RIGHT, HEAD + 104.);
        self.canvas.backdrop(card, round);
        self.canvas.fill(card, alpha(look.base, 0.25), round);
        if s.dock {
            let count = if s.dock_sign == "none" { 5. } else { 6. };
            // As it is set, a little smaller where it would not fit into the picture.
            let (size, gap) = (s.dock_size as f32, s.dock_gap as f32);
            let fits = ((card.w() - 54.) / (count * (size + gap))).min(68. / size).min(1.);
            let (size, gap) = (size * fits, gap * fits);
            let w = count * (size + gap) + 14.;
            let shelf = rect((card.l + card.r - w) / 2., card.b - 14. - size - 12., (card.l + card.r + w) / 2., card.b - 14.);
            self.canvas.surface(shelf, if look.radius == 0. { 0. } else { (size + 12.) * 0.3 }, &look);
            let mut x = shelf.l + 7.;
            if s.dock_sign != "none" {
                self.first_sign(rect(x + 3., shelf.t + 6., x + 3. + size, shelf.t + 6. + size), &s.dock_sign);
                x += size + gap;
            }
            for k in 0..5 {
                let spot = rect(x + 3., shelf.t + 6., x + 3. + size, shelf.t + 6. + size);
                self.canvas.fill(spot.inset(size * 0.08, size * 0.08), alpha(look.text, 0.16 + 0.08 * (k % 3) as f32), if self.square { 0. } else { size * 0.22 });
                x += size + gap;
            }
        } else {
            self.canvas.text_in("The dock is off. Apps appear on the bar.", card, Font::Small, look.dim, Align::Center, false);
        }

        self.label("Start button", card.b + 12.);
        let each = (RIGHT - LEFT - 32.) / 5.;
        let top = card.b + 36.;
        for (i, (name, words)) in SIGNS.iter().enumerate() {
            let r = rect(LEFT + i as f32 * (each + 8.), top, LEFT + i as f32 * (each + 8.) + each, top + 66.);
            let picture = self.choice(r, words, s.dock_sign == *name, Hit::Sign(i));
            let (mx, my) = ((picture.l + picture.r) / 2., (picture.t + picture.b) / 2.);
            if *name == "image" {
                self.canvas.icon(0xEB9F, rect(mx - 14., my - 14., mx + 14., my + 14.), 17., look.dim);
            } else if *name == "none" {
                self.canvas.stroke(rect(mx - 13., my - 13., mx + 13., my + 13.), look.line, 7., 1.5);
            } else {
                self.first_sign(rect(mx - 14., my - 14., mx + 14., my + 14.), name);
            }
        }
        self.canvas.text("Your image: PNG or JPG, at least 256 x 256 px", rect(LEFT, top + 70., RIGHT, top + 88.), Font::Small, look.faint);
        let top = top + 66. + 32.;
        let y = self.switches(&[(8, 0), (10, 0)], top);
        self.label("Position", y + 4.);
        let mut x = LEFT;
        for (n, words) in ["Bottom", "Left", "Right"].into_iter().enumerate() {
            x = self.chip(x, y + 28., words, Hit::Stand(n), s.dock_side == n, false);
        }
        self.canvas.text("Or drag the dock from between two icons", rect(x + 8., y + 28., RIGHT, y + 56.), Font::Small, look.dim);
        let y = self.group(&[(0, "Lock position", s.dock_pin, Hit::Pinned)], y + 68.);
        let y = self.fits_of(true, y);
        self.label("Icon style", y + 4.);
        // Each style shows what it does to a sign: the same small sign, drawn in that style.
        let pack = self.settings.pack.clone();
        let each = (RIGHT - LEFT - 7. * 8.) / 8.;
        let a = look.accent;
        for (i, (name, words)) in crate::packs::STYLES.iter().enumerate() {
            let r = rect(LEFT + i as f32 * (each + 8.), y + 26., LEFT + i as f32 * (each + 8.) + each, y + 26. + 66.);
            let picture = self.choice(r, words, pack == *name, Hit::Pack(i));
            let (mx, my) = ((picture.l + picture.r) / 2., (picture.t + picture.b) / 2.);
            let mut sample = sample_sign();
            crate::packs::style(&mut sample, name, ((a.r * 255.) as u8, (a.g * 255.) as u8, (a.b * 255.) as u8), look.dark);
            if let Some(bitmap) = self.canvas.bitmap(&sample) {
                self.canvas.image(&bitmap, rect(mx - 14., my - 14., mx + 14., my + 14.), 1.);
            }
        }
    }

    /// The dock's first sign, as the dock draws it.
    fn first_sign(&self, spot: Rect, which: &str) {
        let look = self.look;
        let unit = spot.w() / 44.;
        let (mx, my) = ((spot.l + spot.r) / 2., (spot.t + spot.b) / 2.);
        self.canvas.fill(spot.inset(2. * unit, 2. * unit), alpha(look.text, 0.09), if self.square { 0. } else { spot.w() * 0.26 });
        match which {
            "dockt" => {
                // Dockt's own mark: a window above, and under it a small square and a long pill (the dock).
                let f = 26. * unit / 272.;
                let p = |x: f32, y: f32, w: f32, h: f32| rect(mx + (x - 256.) * f, my + (y - 250.) * f, mx + (x + w - 256.) * f, my + (y + h - 250.) * f);
                let round = if self.square { 0. } else { 14. * f };
                self.canvas.stroke(p(132., 132., 248., 136.), look.text, round, (24. * f).max(1.2));
                let low = look.accent;
                self.canvas.fill(p(120., 308., 72., 72.), low, round);
                self.canvas.fill(p(216., 308., 176., 72.), low, round);
            }
            "search" => self.canvas.icon(0xE721, spot, 19. * unit, look.text),
            _ => {
                let (pane, gap) = (9.5 * unit, 1.6 * unit);
                for (dx, dy) in [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)] {
                    let (cx, cy) = (mx + dx * (pane + gap) / 2., my + dy * (pane + gap) / 2.);
                    self.canvas.fill(rect(cx - pane / 2., cy - pane / 2., cx + pane / 2., cy + pane / 2.), look.accent, if self.square { 0. } else { 1.6 * unit });
                }
            }
        }
    }

    /// The song in the bar: whole and small, when it goes small, and what it wears.
    fn song_page(&mut self) {
        let look = self.look;
        let s = self.settings.clone();
        // In the notch the song has one shape, and the rest of what can be chosen is for the bar alone.
        if s.notched() {
            let card = self.notch_picture();
            self.label("Content", card.b + 12.);
            let y = self.group(&[(0xE8D6u16, "Show music player", !s.hides("song"), Hit::Fixed(0))], card.b + 36.) + 4.;
            self.label("Hide music player when paused", y);
            let mut x = LEFT;
            for (i, (seconds, words)) in REST.iter().enumerate() {
                x = self.chip(x, y + 24., words, Hit::Rest(i), s.pill_rest == *seconds, false);
            }
            return;
        }
        let round = if self.square { 0. } else { rules::CARD };
        let card = rect(LEFT, HEAD, RIGHT, HEAD + 88.);
        self.canvas.backdrop(card, round);
        self.canvas.fill(card, alpha(look.base, 0.25), round);
        // The two shapes side by side: the whole one, and the small one it draws back to.
        let colour = rgb(0x8E5BD9, 1.);
        let my = (card.t + card.b) / 2.;
        for (l, r, whole) in [(card.l + 40., card.l + 300., true), (card.r - 200., card.r - 124., false)] {
            let pill = rect(l, my - 16., r, my + 16.);
            self.canvas.surface(pill, if look.radius == 0. { 0. } else { 16. }, &look);
            if s.pill_colour {
                self.canvas.fill(pill, alpha(colour, 0.86), if look.radius == 0. { 0. } else { 16. });
            }
            let ink = if s.pill_colour { rgb(0xFFFFFF, 1.) } else { look.text };
            self.canvas.fill(rect(l + 8., my - 11., l + 30., my + 11.), if s.pill_colour { alpha(ink, 0.9) } else { colour }, if self.square { 0. } else { 6. });
            if whole {
                self.canvas.text("Song title", rect(l + 40., pill.t, r - 34., pill.b), Font::Small, ink);
            }
            for k in 0..4 {
                let half = [5., 8., 4., 7.][k];
                self.canvas.fill(rect(r - 32. + k as f32 * 5., my - half, r - 29. + k as f32 * 5., my + half), if s.pill_colour { ink } else { look.accent }, 1.5);
            }
        }
        self.canvas.icon(0xE72A, rect(card.l + 300., card.t, card.r - 200., card.b), 14., look.dim);

        self.label("Compact music player", card.b + 12.);
        let mut x = LEFT;
        for (i, (seconds, words)) in SMALL.iter().enumerate() {
            x = self.chip(x, card.b + 36., words, Hit::Small(i), s.pill_small == *seconds, false);
        }
        self.label("Content", card.b + 80.);
        let rows = [
            (0xE8D6u16, "Show music player", !s.hides("song"), Hit::Fixed(0)),
            (0xE790, SWITCHES[14], self.switched(14), Hit::Switch(14)),
            (0xE8D6, SWITCHES[20], self.switched(20), Hit::Switch(20)),
            (0xE8C1, SWITCHES[6], self.switched(6), Hit::Switch(6)),
            (0xE916, SWITCHES[12], self.switched(12), Hit::Switch(12)),
        ];
        let y = self.group(&rows, card.b + 104.) + 4.;
        self.label("Hide music player when paused", y);
        let mut x = LEFT;
        for (i, (seconds, words)) in REST.iter().enumerate() {
            x = self.chip(x, y + 24., words, Hit::Rest(i), s.pill_rest == *seconds, false);
        }
    }

    /// How many things there are in the list of the widgets: on the bar, or in the notch.
    fn rows(&self) -> usize {
        if self.settings.notched() { crate::board::Board::read(&self.settings.board).parts().len() } else { self.settings.more.len() }
    }

    /// What was taken out of the notch does not stay beside its clock.
    fn forget_near(&mut self) {
        let board = crate::board::Board::read(&self.settings.board);
        let near: Vec<String> = self.settings.near.iter().filter(|n| crate::board::number(n).is_some_and(|p| board.has(p))).cloned().collect();
        if near != self.settings.near {
            self.settings.near = near;
            self.apply();
        }
    }

    /// The city, the currencies and so on go by what is shown, wherever that is.
    fn shows(&self, name: &str) -> bool {
        if self.settings.notched() { self.settings.uses(name) } else { self.settings.has(name) }
    }

    /// Something on the bar goes by the city.
    fn by_place(&self) -> bool {
        ["weather", "sun", "prayer"].iter().any(|n| self.shows(n))
    }

    /// The row of cities is for the world clock: it was asked for, or nothing else needs a city.
    fn of_clock(&self) -> bool {
        self.shows("world") && (self.clock || !self.by_place())
    }

    /// What is in the notch, as it is read there. The pin puts one or two of them beside the clock at rest.
    fn notch_list(&mut self, middle: f32, below: f32) {
        let look = self.look;
        self.canvas.text("In the notch  ·  drag to reorder", rect(LEFT + 12., HEAD + 4., middle - 12., HEAD + 26.), Font::Small, look.dim);
        let parts = crate::board::Board::read(&self.settings.board).parts();
        if parts.is_empty() {
            self.canvas.text("Nothing added yet", rect(LEFT + 12., LIST, middle - 12., LIST + ROW), Font::Body, look.faint);
        }
        for (n, part) in parts.iter().enumerate().skip(self.first).take(ROWS) {
            let (t, part) = (LIST + (n - self.first) as f32 * ROW, &crate::board::PARTS[*part]);
            let row = rect(LEFT + 6., t, middle - 10., t + ROW - 4.);
            let round = if self.square { 0. } else { rules::ROW };
            let pulled = self.pulled == Some(n);
            if pulled || matches!(self.hot, Some(Hit::Row(i) | Hit::Side(i) | Hit::Off(i)) if i == n) {
                self.canvas.fill(row, if pulled { look.selected } else { look.hover }, round);
            }
            self.canvas.icon(0xE700, rect(row.l + 2., row.t, row.l + 30., row.b), 12., look.faint);
            let off = rect(row.r - 30., row.t, row.r, row.b);
            let mut end = off.l - 6.;
            // Only what can say something in a word or two can stand beside the clock.
            if MORE.iter().any(|m| m.0 == part.name) {
                let on = self.settings.near.iter().any(|m| m == part.name);
                let side = rect(off.l - self.canvas.measure(&crate::words::said("By the clock"), Font::Small) - 24., row.t + 4., off.l - 4., row.b - 4.);
                self.canvas.fill(side, if on { look.accent } else if self.hot == Some(Hit::Side(n)) { look.selected } else { look.hover }, if self.square { 0. } else { 10. });
                self.canvas.text_in("By the clock", side, Font::Small, if on { look.on_accent } else { look.dim }, Align::Center, false);
                self.zones.push((side, Hit::Side(n)));
                self.walk.about.push((Hit::Side(n), Kind::Choice, format!("{}{}{}", crate::words::said(part.words), crate::words::comma(), crate::words::said("By the clock")), String::new(), on));
                end = side.l - 6.;
            }
            let room = rect(row.l + 34., row.t, end, row.b);
            let words = match part.name {
                "world" if !self.settings.world.is_empty() => crate::words::with("{} time", &[&crate::words::said(&self.settings.world)]),
                _ => crate::words::said(part.words).to_string(),
            };
            let font = if self.canvas.measure(&words, Font::Body) > room.w() - 2. { Font::Small } else { Font::Body };
            self.canvas.text(&words, room, font, look.text);
            self.canvas.icon(0xE711, off, 10., if self.hot == Some(Hit::Off(n)) { look.text } else { look.dim });
            self.zones.push((off, Hit::Off(n)));
            self.walk.about.push((Hit::Off(n), Kind::Button, crate::words::with("Remove {}", &[&crate::words::said(part.words)]), String::new(), false));
            if part.name == "world" {
                self.zones.push((room, Hit::Town));
            }
            self.zones.push((row, Hit::Row(n)));
        }
        let foot = rect(LEFT + 12., LIST + ROWS as f32 * ROW, middle - 12., below - 4.);
        if self.full {
            self.canvas.text("The notch is full. Take something out first.", foot, Font::Small, look.text);
        } else if parts.len() > ROWS {
            self.canvas.text(&crate::words::with("{} to {} of {}  ·  scroll for more", &[&(self.first + 1).to_string(), &(self.first + ROWS).min(parts.len()).to_string(), &parts.len().to_string()]), foot, Font::Small, look.faint);
        }
    }

    /// What is on the bar, in its order.
    fn bar_list(&mut self, middle: f32, below: f32) {
        let look = self.look;
        self.canvas.text("On the bar  ·  drag to reorder", rect(LEFT + 12., HEAD + 4., middle - 12., HEAD + 26.), Font::Small, look.dim);
        let more = self.settings.more.clone();
        if more.is_empty() {
            self.canvas.text("Nothing added yet", rect(LEFT + 12., LIST, middle - 12., LIST + ROW), Font::Body, look.faint);
        }
        for (n, name) in more.iter().enumerate().skip(self.first).take(ROWS) {
            let t = LIST + (n - self.first) as f32 * ROW;
            let row = rect(LEFT + 6., t, middle - 10., t + ROW - 4.);
            let round = if self.square { 0. } else { rules::ROW };
            let pulled = self.pulled == Some(n);
            if pulled || matches!(self.hot, Some(Hit::Row(i) | Hit::Side(i) | Hit::Off(i)) if i == n) {
                self.canvas.fill(row, if pulled { look.selected } else { look.hover }, round);
            }
            self.canvas.icon(0xE700, rect(row.l + 2., row.t, row.l + 30., row.b), 12., look.faint);
            let off = rect(row.r - 30., row.t, row.r, row.b);
            let left = self.settings.left.contains(name);
            let side_w = self.canvas.measure("Right", Font::Small) + 20.;
            let side = rect(off.l - side_w - 4., row.t + 4., off.l - 4., row.b - 4.);
            let words = match name.as_str() {
                "weather" => crate::words::with("Weather in {}", &[&self.settings.town]),
                "rate" => crate::words::with("{} rate", &[&self.settings.rate.to_uppercase()]),
                "world" => crate::words::with("{} time  ·  click to change city", &[&self.settings.world]),
                other => words_of(other).to_string(),
            };
            // A long name takes the smaller letters before it is cut.
            let room = rect(row.l + 34., row.t, side.l - 6., row.b);
            let font = if self.canvas.measure(&words, Font::Body) > room.w() - 2. { Font::Small } else { Font::Body };
            self.canvas.text(&words, room, font, look.text);
            self.canvas.fill(side, if self.hot == Some(Hit::Side(n)) { look.selected } else { look.hover }, if self.square { 0. } else { 10. });
            self.canvas.text_in(if left != crate::words::arabic() { "Left" } else { "Right" }, side, Font::Small, look.dim, Align::Center, false);
            self.canvas.icon(0xE711, off, 10., if self.hot == Some(Hit::Off(n)) { look.text } else { look.dim });
            // The small things to press come first, so that they win over the line they sit on.
            self.zones.push((side, Hit::Side(n)));
            self.zones.push((off, Hit::Off(n)));
            self.walk.about.push((Hit::Off(n), Kind::Button, crate::words::with("Remove {}", &[&words]), String::new(), false));
            if name == "world" {
                self.zones.push((rect(row.l + 34., row.t, side.l - 6., row.b), Hit::Town));
            }
            self.zones.push((row, Hit::Row(n)));
        }
        if more.len() > ROWS {
            self.canvas.text(&crate::words::with("{} to {} of {}  ·  scroll for more", &[&(self.first + 1).to_string(), &(self.first + ROWS).min(more.len()).to_string(), &more.len().to_string()]), rect(LEFT + 12., LIST + ROWS as f32 * ROW, middle - 12., below - 4.), Font::Small, look.faint);
        }
    }

    /// The small widgets: what is in the notch or on the bar, and what can be added.
    fn widgets_page(&mut self) {
        let look = self.look;
        let card = if self.square { 0. } else { rules::CARD };
        let ground = alpha(look.text, 0.06);
        // Every name on the tiles stands whole: they have the larger half.
        let middle = LEFT + (RIGHT - LEFT) * if self.settings.notched() { 0.42 } else { 0.5 };
        let below = LIST + ROWS as f32 * ROW + 28.;
        self.canvas.fill(rect(LEFT, HEAD, middle - 4., below), ground, card);
        self.canvas.fill(rect(middle + 4., HEAD, RIGHT, below), ground, card);
        let notched = self.settings.notched();
        if notched {
            self.notch_list(middle, below);
        } else {
            self.bar_list(middle, below);
        }

        // ---- every widget as a tile: a press puts it on the bar, or into the notch, or takes it off
        self.canvas.text(if notched { "Add to the notch" } else { "Add to bar" }, rect(middle + 16., HEAD + 4., RIGHT - 12., HEAD + 26.), Font::Small, look.dim);
        let battery = unsafe {
            let mut power = windows::Win32::System::Power::SYSTEM_POWER_STATUS::default();
            windows::Win32::System::Power::GetSystemPowerStatus(&mut power).is_ok() && power.BatteryFlag & 128 == 0 && power.BatteryFlag != 255
        };
        let tiles: Vec<(u16, &str, bool, Hit)> = if notched {
            let board = crate::board::Board::read(&self.settings.board);
            crate::board::PARTS.iter().enumerate().filter(|(n, _)| crate::notch::knows(*n)).map(|(n, p)| (p.sign, p.words, board.has(n), Hit::Board(n))).collect()
        } else {
            // A PC without a battery is not offered one.
            MORE.iter().enumerate().filter(|(_, m)| m.0 != "battery" || battery || self.settings.has(m.0)).map(|(i, (name, words))| {
                let sign = match *name {
                    "weather" => 0xE706, "rate" => 0xE8EF, "world" => 0xE909, "network" => 0xEC05, "disk" => 0xEDA2, "uptime" => 0xE823, "date" => 0xE787, "hijri" => 0xE787,
                    "year" => 0xE9D9, "address" => 0xE968, "ping" => 0xE774, "bin" => 0xE74D, "sun" => 0xE706, "prayer" => 0xE823, "moon" => 0xE708, "screen" => 0xE7F4, "keyboard" => 0xE765, "desktops" => 0xE7C4, _ => 0xE83F
                };
                (sign, *words, self.settings.has(name), Hit::Add(i))
            }).collect()
        };
        let across = 3;
        let gap = 6.;
        let each = (RIGHT - middle - 4. - 24. - gap * (across - 1) as f32) / across as f32;
        let high = ((below - 12. - LIST + gap) / tiles.len().div_ceil(across) as f32 - gap).min(44.);
        for (n, (sign, words, on, hit)) in tiles.into_iter().enumerate() {
            let (l, t) = (middle + 16. + (n % across) as f32 * (each + gap), LIST + (n / across) as f32 * (high + gap));
            let (tile, hot) = (rect(l, t, l + each, t + high), self.hot == Some(hit));
            let round = if self.square { 0. } else { rules::ROW };
            self.canvas.fill(tile, if on { alpha(look.accent, if hot { 0.34 } else { 0.24 }) } else { alpha(look.text, if hot { 0.14 } else { 0.07 }) }, round);
            if on {
                self.canvas.stroke(tile.inset(0.5, 0.5), alpha(look.accent_edge, 0.8), round, 1.);
            }
            self.canvas.icon(sign, rect(tile.l + 4., tile.t, tile.l + 28., tile.b), 14., if on { look.text } else { look.dim });
            // On one line in the middle of the tile, beside its sign; a name of two words that is too long takes two.
            let room = rect(tile.l + 30., tile.t, tile.r - 4., tile.b);
            if self.canvas.measure(&crate::words::said(words), Font::Small) <= room.w() {
                self.canvas.text(words, room, Font::Small, look.text);
            } else {
                let (mid, line) = ((tile.t + tile.b) / 2., 16.);
                self.canvas.text_in(words, rect(room.l, mid - line, room.r, mid + line), Font::Small, look.text, Align::Left, true);
            }
            self.zones.push((tile, hit));
        }
        // ---- what the weather, the sun, the prayers and the currency need, chosen right here
        let mut y = below + 12.;
        let clock = self.of_clock();
        if clock || self.by_place() {
            let mut x = LEFT;
            let says = if clock { "World clock" } else { "City" };
            self.canvas.text(says, rect(x, y, x + 140., y + 28.), Font::Small, look.dim);
            x += self.canvas.measure(&crate::words::said(says), Font::Small) + 14.;
            for (i, (town, _)) in WORLD.iter().enumerate() {
                if x + self.canvas.measure(town, Font::Small) + 24. > RIGHT {
                    break;
                }
                x = self.chip(x, y, town, Hit::City(i), (if clock { &self.settings.world } else { &self.settings.town }).eq_ignore_ascii_case(town), false);
            }
            y += 36.;
        }
        if self.shows("rate") {
            let mut x = LEFT;
            self.canvas.text("Currency", rect(x, y, x + 90., y + 28.), Font::Small, look.dim);
            x += self.canvas.measure("Currency", Font::Small) + 14.;
            for (i, pair) in PAIRS.iter().enumerate() {
                x = self.chip(x, y, &pair.to_uppercase().replace(' ', " / "), Hit::Pair(i), self.settings.rate == *pair, false);
            }
            y += 36.;
        }
        // Any other city or pair of currencies is typed right here; Enter takes it.
        let mut x = LEFT;
        for (n, (words, hint, shown)) in [("Other city", "Jeddah", self.shows("weather") || self.shows("sun") || self.shows("prayer")), ("Other currencies", "EUR / USD", self.shows("rate"))].into_iter().enumerate() {
            if !shown {
                continue;
            }
            self.canvas.text(words, rect(x, y, x + 150., y + 30.), Font::Small, look.dim);
            x += self.canvas.measure(&crate::words::said(words), Font::Small) + 12.;
            let field = rect(x, y, x + 170., y + 30.);
            self.canvas.fill(field, alpha(look.text, if self.focus == n + 1 { 0.12 } else { 0.07 }), if self.square { 0. } else { rules::ROW });
            if self.focus == n + 1 {
                self.canvas.stroke(field, look.accent_edge, if self.square { 0. } else { rules::ROW }, 1.5);
            }
            let typed = self.other[n].clone();
            if self.focus == n + 1 {
                self.other_line[n].draw(&self.canvas, &typed, hint, rect(field.l + 10., field.t, field.r - 8., field.b), Font::Body, &look);
            } else {
                self.canvas.text(if typed.is_empty() { hint } else { &typed }, rect(field.l + 10., field.t, field.r - 8., field.b), Font::Body, look.faint);
            }
            self.zones.push((field, Hit::Other(n)));
            x = field.r + 28.;
        }
    }

    fn spot(&self, l: LPARAM) -> Dot {
        let scale = self.canvas.scale();
        dot(self.canvas.flip_x((l.0 & 0xFFFF) as i16 as f32 / scale), (l.0 >> 16 & 0xFFFF) as i16 as f32 / scale)
    }

    fn at(&self, l: LPARAM) -> Option<Hit> {
        let p = self.spot(l);
        self.zones.iter().find(|z| z.0.has(p)).map(|z| z.1)
    }

    fn state(&self) {
        let mut r = RECT::default();
        unsafe { _ = GetWindowRect(self.hwnd, &mut r) }
        let scale = self.canvas.scale();
        let mut out = format!("more {}\r\nleft {}\r\nlook {}\r\n", self.settings.more.join(","), self.settings.left.join(","), self.settings.style().name);
        out += &format!("page {}\r\n", self.page);
        out += &format!("ring {:?}\r\nkeyboard {}\r\n", self.walk.on, (unsafe { GetForegroundWindow() } == self.hwnd) as u8);
        for (zone, hit) in &self.zones {
            let zone = self.canvas.flip(*zone);
            out += &format!("zone {} {} {hit:?}\r\n", r.left + ((zone.l + zone.r) / 2. * scale) as i32, r.top + ((zone.t + zone.b) / 2. * scale) as i32);
        }
        _ = std::fs::write(join(&crate::settings::folder(), "edit.txt"), out);
    }
}

unsafe extern "system" fn handle(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if message == WM_ACTIVATE {
            AWAKE.store(w.0 & 0xFFFF != 0, std::sync::atomic::Ordering::Relaxed);
            _ = InvalidateRect(Some(hwnd), None, false);
        }
        match message {
            WM_TIMER if w.0 == crate::look::WARM => {
                _ = InvalidateRect(Some(hwnd), None, false);
                _ = UpdateWindow(hwnd);
            }
            WM_PAINT => {
                if with(|e| e.paint()).is_none() {
                    crate::look::later(hwnd);
                }
                _ = ValidateRect(Some(hwnd), None);
            }
            WM_OPEN => {
                // The open notch would lie over it, and under a mouse that rests there it would stay.
                crate::notch::done();
                _ = with(|e| {
                    // Opened from a place: its own page comes first.
                    if w.0 > 0 && w.0 <= PAGES.len() {
                        e.page = w.0 - 1;
                        e.scroll = 0;
                        e.forget_signs();
                        if l.0 == 1 {
                            (e.led, e.led_fresh) = (Some("Desktop"), true);
                        }
                    }
                    e.open()
                })
            }
            WM_TIMER if w.0 == 5 => {
                // Only while it arrives: after that nothing here moves by itself.
                let still = with(|e| {
                    if e.gone > 0 && ticks() - e.gone >= rules::LEAVE as u64 {
                        e.gone = 0;
                        _ = ShowWindow(e.hwnd, SW_HIDE);
                        return false;
                    }
                    // While the compositor carries the whole window there is nothing to draw, unless something on it moves.
                    if !e.canvas.flows(e.born, e.gone) || ticks().saturating_sub(e.turned) < 400 || (e.slid - e.slide_to).abs() > 0.5 || e.page == cursors_page::PAGE || !matches!(crate::update::stand(), Stand::Quiet | Stand::Found(What::Latest, _)) {
                        e.redraw();
                    }
                    if e.gone > 0 {
                        return true;
                    }
                    (ticks().saturating_sub(e.born) < ARRIVED || ticks().saturating_sub(e.turned) < 260 || (e.slid - e.slide_to).abs() > 0.5 || e.page == cursors_page::PAGE && e.shown.plays() || matches!(crate::update::stand(), Stand::Looking | Stand::Found(What::Ready, _))) && IsWindowVisible(e.hwnd).as_bool()
                });
                if still == Some(false) {
                    crate::beat::off(hwnd, 5);
                }
            }
            WM_TIMER if w.0 == 6 => {
                _ = KillTimer(Some(hwnd), 6);
                with(|e| e.redraw());
            }
            WM_STATE => _ = with(|e| e.state()),
            WM_NCHITTEST => {
                // The top of the window moves it, as a title bar does.
                let mut at = POINT { x: (l.0 & 0xFFFF) as i16 as i32, y: (l.0 >> 16 & 0xFFFF) as i16 as i32 };
                _ = ScreenToClient(hwnd, &mut at);
                let caption = with(|e| {
                    let scale = e.canvas.scale();
                    let p = dot(e.canvas.flip_x(at.x as f32 / scale), at.y as f32 / scale);
                    p.y < 52. && p.x < WIDE - 56. && !e.zones.iter().any(|z| z.0.has(p))
                });
                return LRESULT(if caption == Some(true) { HTCAPTION } else { HTCLIENT } as isize);
            }
            WM_MOUSEMOVE => {
                with(|e| {
                    if e.line_held {
                        let x = e.spot(l).x;
                        match e.focus {
                            0 => e.line.pull(&e.canvas, &e.typed, x),
                            n => e.other_line[n - 1].pull(&e.canvas, &e.other[n - 1], x),
                        }
                        return e.redraw();
                    }
                    if e.turning.is_some() {
                        return e.turn_wheel(l);
                    }
                    if e.tiles.pad.is_some() {
                        let p = e.spot(l);
                        return e.pull_pad(p.x);
                    }
                    if e.cards.knob.is_some() {
                        let p = e.spot(l);
                        return e.pull_knob(p.x);
                    }
                    if let Some(hit) = e.slide {
                        let p = e.spot(l);
                        return e.slid_to(hit, p.x);
                    }
                    if e.tiles.line.is_some() {
                        let p = e.spot(l);
                        return e.draw_line(dot(p.x, p.y + e.slid));
                    }
                    if e.pulled.is_some() {
                        let y = e.spot(l).y;
                        return e.pull(y);
                    }
                    let hot = e.at(l);
                    if hot != e.hot {
                        e.hot = hot;
                        e.redraw();
                        let mut track = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                        _ = TrackMouseEvent(&mut track);
                    }
                });
            }
            WM_MOUSELEAVE => {
                with(|e| {
                    e.hot = None;
                    e.stand(None);
                });
            }
            WM_CHAR => {
                with(|e| {
                    if std::mem::take(&mut e.walk.eaten) && w.0 == 32 {
                        return;
                    }
                    let did = match e.focus {
                        0 => e.line.letter(&mut e.typed, w.0 as u32),
                        n => e.other_line[n - 1].letter(&mut e.other[n - 1], w.0 as u32),
                    };
                    if did {
                        e.walk.on = None;
                        e.typed_way();
                        e.tiles.from = 0;
                        e.redraw();
                    }
                });
            }
            WM_KEYDOWN | WM_SYSKEYDOWN if with(|e| e.tile_key(w.0 as u32)) == Some(true) => {}
            WM_KEYDOWN => {
                use windows::Win32::UI::Input::KeyboardAndMouse::*;
                let key = VIRTUAL_KEY(w.0 as u16);
                if with(|e| e.walked(key)) == Some(true) {
                    return LRESULT(0);
                }
                let styles = with(|e| {
                    if e.page != 0 || e.focus > 0 || !e.typed.is_empty() {
                        return false;
                    }
                    let back = crate::words::arabic() != (key == VK_LEFT);
                    let at = e.tries.or(STYLES.iter().position(|s| s.name == e.suit.base)).unwrap_or(0);
                    let to = match key {
                        VK_Z if GetKeyState(VK_CONTROL.0 as i32) < 0 => {
                            e.undo();
                            return true;
                        }
                        VK_LEFT | VK_RIGHT => if back { at.checked_sub(1) } else { Some(at + 1) },
                        VK_UP => at.checked_sub(4),
                        VK_DOWN => Some(at + 4),
                        VK_RETURN if e.tries.is_some() => {
                            e.press(Hit::Look(at));
                            return true;
                        }
                        VK_ESCAPE if e.tries.is_some() => {
                            e.stand(None);
                            return true;
                        }
                        _ => return false,
                    };
                    if let Some(to) = to.filter(|t| *t < STYLES.len()) {
                        e.stand(Some(to));
                    }
                    true
                });
                if styles == Some(true) {
                    return LRESULT(0);
                }
                with(|e| match key {
                    VK_ESCAPE if e.shown.pointing.is_some() => {
                        e.shown.pointing = None;
                        e.redraw();
                    }
                    VK_ESCAPE if e.tiles.corner.is_some() || e.tiles.drawing.is_some() => {
                        if let Some(c) = e.tiles.corner {
                            e.walk.on = Some((Hit::Tile(tiles_page::Tap::Corner(c)), 0));
                        }
                        (e.tiles.corner, e.tiles.picks, e.tiles.drawing, e.focus) = (None, false, None, 0);
                        e.redraw();
                    }
                    VK_ESCAPE if !e.typed.is_empty() && e.focus == 0 => {
                        e.typed.clear();
                        e.line.end();
                        e.redraw();
                    }
                    VK_RETURN | VK_ESCAPE if e.focus > 5 => {
                        e.focus = 0;
                        e.redraw();
                    }
                    VK_ESCAPE => e.leave(),
                    VK_RETURN if e.focus == 5 => e.press(Hit::Keep),
                    VK_RETURN if e.focus == 4 => e.press(Hit::Papers(papers_page::Tap::Search)),
                    VK_RETURN if e.focus == 3 => e.press(Hit::Tile(tiles_page::Tap::Keep)),
                    VK_RETURN if e.focus > 0 => {
                        // Another city, or another pair of currencies ("eur usd"), taken as typed.
                        let typed = e.other[e.focus - 1].trim().to_string();
                        if !typed.is_empty() {
                            if e.focus == 1 {
                                e.settings.town = typed;
                            } else {
                                e.settings.rate = typed.to_lowercase().replace(['/', ',', '-'], " ").split_whitespace().collect::<Vec<_>>().join(" ");
                            }
                            e.other[e.focus - 1].clear();
                            e.focus = 0;
                            e.apply();
                        }
                    }
                    key if e.focus > 0 => {
                        let n = e.focus - 1;
                        if e.other_line[n].key(&mut e.other[n], key) != crate::field::Did::Nothing {
                            e.typed_way();
                            e.redraw();
                        }
                    }
                    VK_RETURN => e.lead(0),
                    key => {
                        if e.line.key(&mut e.typed, key) != crate::field::Did::Nothing {
                            e.redraw();
                        }
                    }
                });
            }
            WM_LBUTTONDOWN => {
                with(|e| {
                    e.walk.on = None;
                    e.down = e.at(l);
                    if e.at(l) == Some(Hit::Find) {
                        let x = e.spot(l).x;
                        let typed = e.typed.clone();
                        (e.focus, e.line_held) = (0, true);
                        e.line.press(&e.canvas, &typed, x);
                        SetCapture(hwnd);
                        return e.redraw();
                    }
                    if let Some(hit @ Hit::Other(n)) = e.at(l) {
                        let x = e.spot(l).x;
                        if e.focus != n + 1 {
                            // Drawn once as a line that is typed in: then it knows where its letters stand.
                            e.press(hit);
                            e.paint();
                        }
                        let typed = e.other[n].clone();
                        e.other_line[n].press(&e.canvas, &typed, x);
                        e.line_held = true;
                        SetCapture(hwnd);
                        return e.redraw();
                    }
                    if e.at(l) == Some(Hit::Point) {
                        let p = e.spot(l);
                        return e.point_at(p);
                    }
                    if let Some(hit @ (Hit::Wheel | Hit::Light)) = e.at(l) {
                        if e.page == 0 {
                            e.note(false);
                        }
                        e.turning = Some(hit);
                        SetCapture(hwnd);
                        return e.turn_wheel(l);
                    }
                    if let Some(Hit::Tile(tiles_page::Tap::Pad(i))) = e.at(l) {
                        e.tiles.pad = Some(i);
                        SetCapture(hwnd);
                        let p = e.spot(l);
                        e.pull_pad(p.x);
                        return e.redraw();
                    }
                    if let Some(Hit::Desk(desk_page::Tap::Knob(i))) = e.at(l) {
                        e.cards.knob = Some(i);
                        SetCapture(hwnd);
                        let p = e.spot(l);
                        return e.pull_knob(p.x);
                    }
                    if let Some(hit) = e.at(l).filter(|h| e.slides.iter().any(|s| s.0 == *h)) {
                        if e.page == 0 {
                            e.note(false);
                        }
                        e.slide = Some(hit);
                        SetCapture(hwnd);
                        let p = e.spot(l);
                        e.slid_to(hit, p.x);
                        return e.redraw();
                    }
                    if let Some(Hit::Tile(tiles_page::Tap::Line(id))) = e.at(l) {
                        e.tiles.line = Some(id);
                        SetCapture(hwnd);
                        return e.redraw();
                    }
                    if let Some(Hit::Row(i)) = e.at(l) {
                        e.pulled = Some(i);
                        SetCapture(hwnd);
                        e.redraw();
                    }
                });
            }
            WM_LBUTTONUP => {
                with(|e| {
                    let down = e.down.take();
                    if std::mem::take(&mut e.line_held) {
                        _ = ReleaseCapture();
                        e.line.held = false;
                        e.other_line.iter_mut().for_each(|l| l.held = false);
                        if let Some(Hit::Other(_)) = down {
                            return;
                        }
                    }
                    if e.turning.take().is_some() {
                        _ = ReleaseCapture();
                        return if e.page == 0 { e.put_on() } else { e.apply() };
                    }
                    if e.tiles.pad.take().is_some() {
                        _ = ReleaseCapture();
                        return e.apply();
                    }
                    if e.cards.knob.take().is_some() {
                        _ = ReleaseCapture();
                        return e.redraw();
                    }
                    if let Some(hit) = e.slide.take() {
                        _ = ReleaseCapture();
                        return e.slid_out(hit);
                    }
                    if e.tiles.line.take().is_some() {
                        _ = ReleaseCapture();
                        return e.redraw();
                    }
                    if e.pulled.take().is_some() {
                        _ = ReleaseCapture();
                        return e.redraw();
                    }
                    if let Some(hit) = e.at(l).filter(|h| down == Some(*h)) {
                        e.press(hit);
                    }
                });
            }
            // Something else took the mouse away while a knob was in the hand: it is let go where it is.
            WM_CAPTURECHANGED => {
                with(|e| {
                    (e.line.held, e.line_held) = (false, false);
                    e.other_line.iter_mut().for_each(|l| l.held = false);
                    if e.turning.take().is_some() {
                        return if e.page == 0 { e.put_on() } else { e.apply() };
                    }
                    if e.tiles.pad.take().is_some() {
                        return e.apply();
                    }
                    if let Some(hit) = e.slide.take() {
                        return e.slid_out(hit);
                    }
                    (e.cards.knob, e.tiles.line, e.pulled) = (None, None, None);
                    e.redraw();
                });
            }
            WM_ACTIVATE if w.0 & 0xFFFF == 0 => {
                // A press outside closes it. Not when one of Dockt's own windows takes over (a picker opened from here),
                // and not in the tests, where other windows come and go.
                let mut other = 0;
                GetWindowThreadProcessId(HWND(l.0 as *mut _), Some(&mut other));
                if other != windows::Win32::System::Threading::GetCurrentProcessId() && std::env::var("DOCKT_FOLDER").is_err() {
                    with(|e| e.leave());
                }
            }
            WM_PAPERED => {
                with(|e| {
                    e.papers.gone = w.0 == papers_page::GONE;
                    e.paper = if e.papers.gone { 0 } else { w.0 };
                    e.papered();
                    e.redraw();
                });
            }
            papers_page::WM_SMALL => {
                let picture = take::<Picture>(l);
                with(|e| e.paper_small(w.0, *picture));
            }
            WM_BROUGHT => {
                with(|e| {
                    e.brought = Some(w.0);
                    e.redraw();
                });
            }
            WM_MOUSEWHEEL => {
                with(|e| {
                    let (by, turned) = (rolled(w), clicks(w));
                    if e.corner_wheel(turned) {
                        return;
                    }
                    if scrolls(e.page) {
                        e.slide_to = (e.slide_to - 88. * by).max(0.);
                        e.slid_at = ticks();
                        // The beat carries the scrolling until it has arrived.
                        crate::beat::on(e.hwnd, 5);
                    }
                    let most = e.rows().saturating_sub(ROWS);
                    e.first = e.first.saturating_add_signed(-turned as isize).min(most);
                    e.redraw();
                });
            }
            WM_CLOSE => _ = with(|e| e.leave()),
            _ => return crate::speak::other(hwnd, message, w, l),
        }
        LRESULT(0)
    }
}

/// Makes the hidden window. On the thread that handles the messages.
pub fn start() {
    unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let class = WNDCLASSW { lpfnWndProc: Some(handle), hInstance: instance.into(), lpszClassName: CLASS, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() };
        RegisterClassW(&class);
        let style = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP;
        let Ok(hwnd) = CreateWindowExW(style, CLASS, &h(crate::NAME), WS_POPUP, 0, 0, 100, 100, None, None, Some(instance.into()), None) else { return };
        let settings = Settings::load();
        let theme = settings.theme();
        let Ok(canvas) = Canvas::new(hwnd, &theme) else { return };
        let edit = Edit { hwnd, canvas, look: Look::read(&theme), square: false, settings, looks: Vec::new(), zones: Vec::new(), hot: None, pulled: None, slide: None, slides: Vec::new(), walk: Default::default(), full: false, first: 0, wheel: None, turning: None, down: None, wheel_at: rect(0., 0., 0., 0.), light_at: rect(0., 0., 0., 0.), light: 1., born: 0, gone: 0, page: 0, turned: 0, scroll: 0, typed: String::new(), line: Default::default(), line_at: rect(0., 0., 0., 0.), led: None, slid: 0., slide_to: 0., deep: 0., slid_at: 0, slid_page: 0, led_at: std::cell::Cell::new(None), led_fresh: false, grouped: false, told: false, told_motion: false, shared: 0, shared_all: false, stored: 0, part: None, suit: Default::default(), pick: 0, mine: Vec::new(), tried: 0, focus: 0, other: Default::default(), other_line: Default::default(), tiles: Default::default(), ways: Default::default(), papers: Default::default(), cards: Default::default(), paper: 0, offers: None, shown: Default::default(), brought: None, tries: None, before: Vec::new(), clock: false, line_held: false };
        THE.with(|s| *s.borrow_mut() = Some(edit));
    }
}

/// The settings were changed, perhaps from the notch or by a key while this window is open: it shows them as they are.
pub fn again() {
    with(|e| {
        let used = e.focus > 0 || e.tries.is_some() || e.turning.is_some() || e.slide.is_some() || e.pulled.is_some() || e.tiles.pad.is_some() || e.tiles.line.is_some() || e.cards.knob.is_some();
        if !used && e.gone == 0 && unsafe { IsWindowVisible(e.hwnd) }.as_bool() {
            e.read();
            e.redraw();
        }
    });
}

/// Something it shows has come from elsewhere.
pub fn told() {
    with(|e| e.redraw());
}

pub fn open() {
    open_at("")
}

/// Opens the settings where this icon of the dock is changed; without one, where commands are added.
pub fn open_icon(path: &str) {
    if !path.is_empty() {
        with(|e| e.work_on(path.to_string()));
    }
    unsafe {
        if let Ok(window) = FindWindowW(CLASS, None) {
            _ = PostMessageW(Some(window), WM_OPEN, WPARAM(ways_page::APPS + 1), LPARAM(if path.is_empty() { 1 } else { 0 }));
        }
    }
}

/// Opens the settings where this further dock is changed.
pub fn open_dock(n: usize) {
    with(|e| e.look_at_dock(n));
    unsafe {
        if let Ok(window) = FindWindowW(CLASS, None) {
            _ = PostMessageW(Some(window), WM_OPEN, WPARAM(ways_page::DOCKS + 1), LPARAM(0));
        }
    }
}

/// Opens the settings on the page of this name, or where they were.
pub fn open_at(page: &str) {
    unsafe {
        if let Ok(window) = FindWindowW(CLASS, None) {
            let at = PAGES.iter().position(|(name, _)| *name == page).map(|n| n + 1).unwrap_or(0);
            _ = PostMessageW(Some(window), WM_OPEN, WPARAM(at), LPARAM(0));
        }
    }
}


/// Asks for a picture file with the window of Windows for opening files.
/// A small made-up sign for showing what an icon style does: a blue folder with a lighter flap and a white line.
fn sample_sign() -> Picture {
    let side = 56i32;
    let mut pixels = vec![0u8; (side * side * 4) as usize];
    for y in 0..side {
        for x in 0..side {
            let (fx, fy) = (x as f32 / side as f32, y as f32 / side as f32);
            let body = (0.08..0.92).contains(&fx) && (0.26..0.86).contains(&fy);
            let flap = (0.08..0.46).contains(&fx) && (0.14..0.30).contains(&fy);
            let line = (0.22..0.78).contains(&fx) && (0.52..0.60).contains(&fy);
            let c: Option<[u8; 3]> = if line { Some([255, 255, 255]) } else if body { Some([58, 140, 240]) } else if flap { Some([120, 180, 250]) } else { None };
            if let Some([r, g, b]) = c {
                let at = ((y * side + x) * 4) as usize;
                pixels[at..at + 4].copy_from_slice(&[b, g, r, 255]);
            }
        }
    }
    Picture { key: "sample".into(), width: side, height: side, pixels }
}

pub fn pick_image(owner: HWND) -> Option<String> {
    pick_file(owner, w!("Pictures"), w!("*.png;*.jpg;*.jpeg;*.bmp;*.gif;*.ico;*.webp"))
}

fn pick_file(owner: HWND, words: PCWSTR, ends: PCWSTR) -> Option<String> {
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::{FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH};
    unsafe {
        let ask: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        _ = ask.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: words, pszSpec: ends }]);
        ask.Show(Some(owner)).ok()?;
        let name = ask.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path = name.to_string().ok();
        CoTaskMemFree(Some(name.0 as *const _));
        path
    }
}
