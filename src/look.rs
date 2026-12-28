//! The look: colours, sizes, fonts and drawing. Shared with Kept, so a look means the same in both.
use crate::base::*;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Interface, PCWSTR, Result, w};
use windows_numerics::{Matrix3x2, Vector2};

pub type Color = D2D1_COLOR_F;
pub type Dot = Vector2;

#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub struct Rect {
    pub l: f32,
    pub t: f32,
    pub r: f32,
    pub b: f32,
}

pub const fn rect(l: f32, t: f32, r: f32, b: f32) -> Rect {
    Rect { l, t, r, b }
}
pub const fn dot(x: f32, y: f32) -> Dot {
    Vector2 { x, y }
}

impl Rect {
    pub fn w(&self) -> f32 {
        self.r - self.l
    }
    pub fn h(&self) -> f32 {
        self.b - self.t
    }
    pub fn has(&self, p: Dot) -> bool {
        p.x >= self.l && p.x < self.r && p.y >= self.t && p.y < self.b
    }
    pub fn inset(&self, x: f32, y: f32) -> Rect {
        rect(self.l + x, self.t + y, self.r - x, self.b - y)
    }
    fn d2d(&self) -> D2D_RECT_F {
        D2D_RECT_F { left: self.l, top: self.t, right: self.r, bottom: self.b }
    }
}

pub const fn rgb(c: u32, a: f32) -> Color {
    D2D1_COLOR_F { r: (c >> 16 & 255) as f32 / 255., g: (c >> 8 & 255) as f32 / 255., b: (c & 255) as f32 / 255., a }
}
pub fn fade(c: Color, a: f32) -> Color {
    Color { a: c.a * a, ..c }
}
/// The solid ground of a window that is no pane of glass (the settings, the wallpapers): never see-through, and
/// always the opposite of the words on it.
pub fn ground(look: &Look) -> Color {
    if look.back >= 7 || look.card.a < 0.9 {
        rgb(if look.dark { 0x1E1F23 } else { 0xF3F3F6 }, 1.)
    } else {
        alpha(look.card, 1.)
    }
}

/// How well text reads on its ground in every look, light and dark, as the rule for the web counts it
/// (4.5 to 1 or more for running text). One line a look: for whoever checks, and for the test.
pub fn contrast_report() -> String {
    fn light(c: Color) -> f32 {
        let part = |v: f32| if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
        0.2126 * part(c.r) + 0.7152 * part(c.g) + 0.0722 * part(c.b)
    }
    fn over(c: Color, under: Color) -> Color {
        Color { r: c.r * c.a + under.r * (1. - c.a), g: c.g * c.a + under.g * (1. - c.a), b: c.b * c.a + under.b * (1. - c.a), a: 1. }
    }
    fn ratio(a: Color, b: Color) -> f32 {
        let (x, y) = (light(a), light(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }
    let mut out = String::new();
    for (i, (name, ..)) in crate::settings::LOOKS.iter().enumerate() {
        if crate::settings::MERGED.iter().any(|m| m.0 == *name) {
            continue;
        }
        for dark in [false, true] {
            let mut settings = crate::settings::Settings::default();
            settings.look = i;
            settings.dark = Some(dark);
            let look = Look::read(&settings.theme());
            let under = ground(&look);
            // Text on the ground of a panel, and on a card and a hovered line that lie on it.
            let card = over(alpha(look.text, 0.07), under);
            let hover = over(look.hover, under);
            let worst = |c: Color| ratio(over(c, under), under).min(ratio(over(c, card), card)).min(ratio(over(c, hover), hover));
            out += &format!("contrast {name} {} text {:.2} dim {:.2}\r\n", if look.dark { "dark" } else { "light" }, worst(look.text), worst(look.dim));
        }
    }
    out
}

pub fn alpha(c: Color, a: f32) -> Color {
    Color { a, ..c }
}
/// The accent colour for a sign on a white circle: the same colour, darker until it reads (4.5 to 1).
pub fn on_white(c: Color) -> Color {
    let whole = |c: Color| ((c.r * 255.) as u32) << 16 | ((c.g * 255.) as u32) << 8 | (c.b * 255.) as u32;
    let mut c = c;
    for _ in 0..20 {
        if crate::kit::contrast(whole(c), 0xFFFFFF) >= 4.5 {
            break;
        }
        c = Color { r: c.r * 0.92, g: c.g * 0.92, b: c.b * 0.92, ..c };
    }
    c
}
/// The last part of the screen that was taken: where, how much smaller, how light it is in all and along its width.
type Strip = ((i32, i32), f32, f32, Vec<f32>, Picture);
static STRIP: std::sync::Mutex<Option<Strip>> = std::sync::Mutex::new(None);

/// The ground of the style Liquid: every pane is a drop of water, made in `liquid.rs`.
pub const DROP: usize = 8;

/// What was on the screen, kept for liquid glass: sharp and soft, how much smaller each is, and a number of its own.
#[derive(Clone)]
struct Seen {
    id: u64,
    sharp: std::sync::Arc<Picture>,
    soft: std::sync::Arc<Picture>,
    by: ((f32, f32), (f32, f32)),
}
static SEEN: std::sync::Mutex<Option<Seen>> = std::sync::Mutex::new(None);

/// The colours of the kit's liquid glass, dark and light: always the same two, whatever else is chosen.
fn water(dark: bool) -> crate::kit::Tints {
    static MADE: std::sync::OnceLock<[crate::kit::Tints; 2]> = std::sync::OnceLock::new();
    MADE.get_or_init(|| [false, true].map(|dark| crate::kit::tints(&crate::kit::Own { look: "Liquid".into(), dark: Some(dark), ..Default::default() }, dark, (0x005FB8, 0x60CDFF), true, None)))[dark as usize].clone()
}

/// A pane that was made: how big, how round, light or dark, where on the ground and which ground.
type Made = (usize, usize, u32, bool, i32, i32, u64);

/// The knob of a slider while it moves: where its tail is, how fast that goes, how much it is pressed, and since when.
#[derive(Clone, Copy)]
struct Knob {
    tail: f32,
    speed: f32,
    press: f32,
    seen: u64,
}

fn mix(a: Color, b: Color, much: f32) -> Color {
    let m = |x: f32, y: f32| x + (y - x) * much;
    Color { r: m(a.r, b.r), g: m(a.g, b.g), b: m(a.b, b.b), a: m(a.a, b.a) }
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Style {
    #[default]
    Windows,
    Mac,
    /// The house style of Kashkool: square corners and plain lines.
    Kashkool,
    /// Glass and a shine on the bars, as Windows 7 and Vista had, with today's shapes.
    Aero,
}

/// What someone chose. The default is Windows as it is.
#[derive(Clone, PartialEq, Debug)]
pub struct Theme {
    pub style: Style,
    /// None: as Windows is set.
    pub dark: Option<bool>,
    /// 0: the colours of Windows, else a place in PALETTES.
    pub palette: usize,
    pub accent: Option<u32>,
    /// What is behind the window: 0 as the colours say, 1 plain, 2 Mica (the wallpaper, blurred far), 3 glass (what is behind, blurred), 4 frosted glass with one thin line, 5 the same but clearer, 6 dark glass whatever Windows is set to.
    pub back: usize,
    /// Which folder Kept draws: 0 soft, 1 flat, 2 line, 3 glass, 4 the one of Windows.
    pub folder: usize,
    /// Empty: the font of Windows.
    pub font: String,
    /// 1 is the size Windows uses.
    pub text: f32,
    /// 0 tight, 1 normal, 2 roomy.
    pub room: usize,
}
impl Default for Theme {
    fn default() -> Self {
        Theme { style: Style::Windows, dark: None, palette: 0, accent: None, back: 0, folder: 0, font: String::new(), text: 1., room: 1 }
    }
}

/// Name, then the window and the panel in light, then in dark, then the accent in light and dark.
pub const PALETTES: [(&str, [u32; 6]); 36] = [
    ("Windows", [0xF3F3F3, 0xFBFBFB, 0x202020, 0x272727, 0, 0]),
    ("Graphite", [0xE9EAEC, 0xF6F7F8, 0x1A1B1E, 0x222327, 0x4B5563, 0xA9B1BD]),
    ("Sand", [0xF1EADF, 0xFAF6EF, 0x25201A, 0x2E2820, 0xA8672A, 0xE0A66A]),
    ("Rose", [0xF7E9EC, 0xFDF6F7, 0x27191D, 0x312025, 0xBE3A5F, 0xF58CA8]),
    ("Forest", [0xE6EEE7, 0xF5F9F5, 0x16201A, 0x1D2A22, 0x2E7D4F, 0x7CCB98]),
    ("Ocean", [0xE3EDF3, 0xF4F9FC, 0x121E27, 0x182833, 0x0E6E96, 0x6CC4E8]),
    ("Lavender", [0xECE9F6, 0xF8F6FD, 0x1E1A2B, 0x272238, 0x6B4FC8, 0xB5A0F5]),
    ("Midnight", [0xDFE4F0, 0xF2F5FB, 0x0B0F1C, 0x121829, 0x3457D5, 0x86A3FF]),
    ("Black", [0xFFFFFF, 0xFFFFFF, 0x000000, 0x0B0B0B, 0x1F1F1F, 0xE6E6E6]),
    ("Kashkool", [0xD8D8D3, 0xE6E6E1, 0x070707, 0x141414, 0xD97757, 0x6EE81C]),
    ("Aero", [0xD6E6F5, 0xF4F9FE, 0x13212F, 0x1B2C3D, 0x1F74D1, 0x7FBDF7]),
    ("Vista", [0xD3DEE2, 0xF2F6F7, 0x0C1316, 0x152024, 0x12898A, 0x5FD8CC]),
    ("Sunset", [0xF8E7DC, 0xFFF6F0, 0x2A1820, 0x36202A, 0xD9542B, 0xFF9E6B]),
    ("Mint", [0xDFF3EA, 0xF4FCF8, 0x0F211B, 0x152C24, 0x0E8F66, 0x6FE3B8]),
    ("Coffee", [0xEBE1D6, 0xF8F2EA, 0x1E1712, 0x2A2019, 0x7A4B24, 0xD6A66E]),
    ("Neon", [0xECE4F7, 0xF8F3FE, 0x120A1F, 0x1B102E, 0xB31F8E, 0xFF5CD0]),
    // True black, for screens whose black pixels are off, and the whites to go with it.
    ("Pure black", [0xFFFFFF, 0xFFFFFF, 0x000000, 0x000000, 0x111111, 0xFFFFFF]),
    ("Black ice", [0xF4F8FB, 0xFFFFFF, 0x000000, 0x000000, 0x0067C0, 0x4CC2FF]),
    ("Black gold", [0xFBF8F0, 0xFFFFFF, 0x000000, 0x000000, 0x9A6B00, 0xE8C36A]),
    ("Black rose", [0xFCF5F7, 0xFFFFFF, 0x000000, 0x000000, 0xC2255C, 0xFF7AA8]),
    ("Black mint", [0xF2FAF8, 0xFFFFFF, 0x000000, 0x000000, 0x0F766E, 0x5EEAD4]),
    ("Pure white", [0xFFFFFF, 0xFFFFFF, 0x000000, 0x000000, 0x111111, 0xFFFFFF]),
    ("Paper", [0xF7F3EA, 0xFFFDF7, 0x1B1916, 0x23201C, 0xB4552D, 0xE39A78]),
    ("Snow", [0xF5F8FC, 0xFFFFFF, 0x0D1117, 0x161B22, 0x2F6FED, 0x79A8FF]),
    // The colours of other desktops, and colour sets many people know.
    ("Sequoia", [0xECECEC, 0xF6F6F6, 0x1E1E1E, 0x2A2A2A, 0x007AFF, 0x0A84FF]),
    ("Adwaita", [0xFAFAFA, 0xFFFFFF, 0x242424, 0x303030, 0x3584E4, 0x78AEED]),
    ("Breeze", [0xEFF0F1, 0xFCFCFC, 0x1B1E20, 0x2A2E32, 0x3DAEE9, 0x3DAEE9]),
    ("Yaru", [0xF7F7F7, 0xFFFFFF, 0x2C2C2C, 0x3B3B3B, 0xE95420, 0xE95420]),
    ("Nord", [0xECEFF4, 0xF8F9FB, 0x2E3440, 0x3B4252, 0x5E81AC, 0x88C0D0]),
    ("Dracula", [0xF8F8F2, 0xFFFFFF, 0x282A36, 0x343746, 0x7C3AED, 0xBD93F9]),
    ("Catppuccin", [0xEFF1F5, 0xFFFFFF, 0x1E1E2E, 0x313244, 0x8839EF, 0xCBA6F7]),
    ("Gruvbox", [0xFBF1C7, 0xF9F5D7, 0x282828, 0x3C3836, 0xD65D0E, 0xFE8019]),
    ("Tokyo Night", [0xE1E2E7, 0xF0F1F5, 0x1A1B26, 0x24283B, 0x2E7DE9, 0x7AA2F7]),
    ("Solarized", [0xFDF6E3, 0xFFFBEF, 0x002B36, 0x073642, 0x268BD2, 0x2AA198]),
    ("Rose Pine", [0xFAF4ED, 0xFFFAF3, 0x191724, 0x26233A, 0xD7827E, 0xEBBCBA]),
    // Neutral, for frosted glass: nearly black or nearly white, with one soft blue.
    ("Smoke", [0xF1F2F4, 0xFFFFFF, 0x111214, 0x17181B, 0x0A6CFF, 0x1A84FF]),
];

#[derive(Clone, Copy, Default)]
pub struct Look {
    pub dark: bool,
    pub contrast: bool,
    /// Windows draws its Mica material behind the window.
    pub glass: bool,
    /// The glass shows what is behind the window, not only the wallpaper.
    pub near: bool,
    /// Glass like a drop of water: panels one sees through, with a bright rim and a shine on top.
    pub liquid: bool,
    /// What the window is cleared with before anything is drawn. See-through on glass.
    pub clear: Color,
    /// How strong the shine on the bars is. 0: none.
    pub gloss: f32,
    pub mac: bool,
    /// What the grounds are made of: 0 and 1 plain, 2 frosted, 3 glass. And the house style: square, with lines.
    pub back: usize,
    pub square: bool,
    pub base: Color,
    pub bar: Color,
    pub side: Color,
    pub panel: Color,
    pub panel_line: Color,
    pub text: Color,
    pub dim: Color,
    pub faint: Color,
    pub hover: Color,
    pub press: Color,
    pub selected: Color,
    pub selected_hover: Color,
    pub accent: Color,
    pub on_accent: Color,
    pub field: Color,
    pub field_line: Color,
    pub line: Color,
    pub scrim: Color,
    pub card: Color,
    pub danger: Color,
    pub warn: Color,

    // Sizes, in units that Windows scales with the screen.
    pub row: f32,
    pub place: f32,
    pub radius: f32,
    pub panel_radius: f32,
}

pub const TITLE: f32 = 42.;
pub const TAB: f32 = 240.;
pub const TAB_LEAST: f32 = 96.;
pub const CAPTION: f32 = 46.;
pub const NAV: f32 = 48.;
pub const TOOLS: f32 = 44.;
pub const STATUS: f32 = 28.;
pub const HEADER: f32 = 32.;
pub const BUTTON: f32 = 32.;

fn registry(key: PCWSTR, name: PCWSTR, otherwise: u32) -> u32 {
    let (mut value, mut size) = (0u32, 4u32);
    let got = unsafe { RegGetValueW(HKEY_CURRENT_USER, key, name, RRF_RT_REG_DWORD, None, Some(&mut value as *mut _ as *mut _), Some(&mut size)) };
    if got == ERROR_SUCCESS { value } else { otherwise }
}

fn system(index: SYS_COLOR_INDEX) -> Color {
    let c = unsafe { GetSysColor(index) };
    rgb((c & 255) << 16 | (c & 0xFF00) | (c >> 16 & 255), 1.)
}

fn windows_accent(dark: bool) -> Color {
    // Windows keeps the accent colour in eight shades. Its own apps use a lighter one on dark and a darker one on light.
    let mut shades = [0u8; 32];
    let mut size = 32u32;
    let key = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Accent");
    let got = unsafe { RegGetValueW(HKEY_CURRENT_USER, key, w!("AccentPalette"), RRF_RT_REG_BINARY, None, Some(shades.as_mut_ptr() as *mut _), Some(&mut size)) };
    if got != ERROR_SUCCESS || size != 32 {
        return if dark { rgb(0x60CDFF, 1.) } else { rgb(0x005FB8, 1.) };
    }
    let c = &shades[if dark { 4 } else { 16 }..];
    rgb((c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32, 1.)
}

impl Look {
    pub fn read(theme: &Theme) -> Look {
        let themes = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
        let mut high = HIGHCONTRASTW { cbSize: size_of::<HIGHCONTRASTW>() as u32, ..Default::default() };
        let asked = unsafe { SystemParametersInfoW(SPI_GETHIGHCONTRAST, high.cbSize, Some(&mut high as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) }.is_ok();
        let contrast = asked && high.dwFlags.contains(HCF_HIGHCONTRASTON);
        let windows_dark = registry(themes, w!("AppsUseLightTheme"), 1) == 0;
        // Dark glass is dark, whatever was chosen for the other looks.
        let dark = theme.back == 6 || theme.dark.unwrap_or(windows_dark);
        let transparent = registry(themes, w!("EnableTransparency"), 1) != 0;
        // Mica takes its colour from the wallpaper, so a palette of one's own is painted instead.
        let glass = transparent && !contrast && match theme.back { 0 => theme.palette == 0, 1 => false, _ => true };
        let near = glass && theme.back == 3;
        let (kashkool, aero) = (theme.style == Style::Kashkool, theme.style == Style::Aero);
        let mac = theme.style == Style::Mac;
        let (_, p) = PALETTES[theme.palette.min(PALETTES.len() - 1)];

        let accent = match (theme.accent, theme.palette) {
            (Some(c), _) => rgb(c, 1.),
            (None, 0) => windows_accent(dark),
            _ => rgb(p[if dark { 5 } else { 4 }], 1.),
        };
        let bright = accent.r * 0.299 + accent.g * 0.587 + accent.b * 0.114;
        let ink = if dark { 0xFFFFFF } else { 0x000000 };
        let i = |a: f32| rgb(ink, a);
        let (base, panel) = if dark { (rgb(p[2], 1.), rgb(p[3], 1.)) } else { (rgb(p[0], 1.), rgb(p[1], 1.)) };
        let mut look = Look {
            dark,
            contrast,
            glass,
            near,
            liquid: near && !kashkool,
            // The colours of Windows leave the material as it is. Colours of one's own tint it.
            clear: if !glass { base } else if theme.palette == 0 { rgb(0, 0.) } else { alpha(base, if near { 0.1 } else { 0.3 }) },
            gloss: if !aero { 0. } else if dark { 0.07 } else { 0.5 },
            mac,
            back: if contrast { 1 } else { theme.back },
            square: kashkool,
            base,
            bar: if dark { rgb(0xFFFFFF, 0.055) } else { rgb(0xFFFFFF, if mac { 0.45 } else { 0.7 }) },
            side: if dark { rgb(0xFFFFFF, 0.04) } else { rgb(0xFFFFFF, 0.5) },
            panel: match (glass, dark) {
                (true, _) if theme.palette != 0 => alpha(panel, if near { 0.22 } else { 0.42 }),
                (true, true) if near => rgb(0xFFFFFF, 0.06),
                (true, false) if near => rgb(0xFFFFFF, 0.28),
                (true, true) => rgb(0x3A3A3A, 0.3),
                (true, false) => rgb(0xFFFFFF, 0.5),
                _ => panel,
            },
            panel_line: rgb(0, if dark { 0.1 } else { 0.058 }),
            text: i(if dark { 1. } else { 0.894 }),
            dim: i(if dark { 0.786 } else { 0.606 }),
            faint: i(if dark { 0.5 } else { 0.446 }),
            hover: i(if dark { 0.06 } else { 0.04 }),
            press: i(if dark { 0.035 } else { 0.025 }),
            line: i(if dark { 0.084 } else { 0.08 }),
            field: rgb(0xFFFFFF, if dark { 0.06 } else { 0.7 }),
            field_line: i(if dark { 0.09 } else { 0.08 }),
            scrim: rgb(0, if dark { 0.55 } else { 0.35 }),
            card: if dark && p[3] == 0 { rgb(0, 1.) } else if dark { mix(panel, rgb(0xFFFFFF, 1.), 0.03) } else { rgb(0xFFFFFF, 1.) },
            danger: rgb(if dark { 0xFF99A4 } else { 0xC42B1C }, 1.),
            warn: rgb(if dark { 0xFCE100 } else { 0x9D5D00 }, 1.),
            accent,
            on_accent: rgb(if bright > 0.55 { 0 } else { 0xFFFFFF }, 1.),
            selected: alpha(accent, if dark { 0.2 } else { 0.14 }),
            selected_hover: alpha(accent, if dark { 0.28 } else { 0.2 }),
            row: [26., 32., 38.][theme.room.min(2)] + (theme.text - 1.).max(0.) * 14.,
            place: [28., 32., 37.][theme.room.min(2)] + (theme.text - 1.).max(0.) * 14.,
            radius: if kashkool { 0. } else if mac { 7. } else if aero { 5. } else { 4. },
            panel_radius: if kashkool { 0. } else if mac { 12. } else { 8. },
        };
        if kashkool {
            // One strong line around everything, and the accent where the mouse is.
            look.line = i(0.55);
            look.panel_line = i(0.85);
            look.field_line = i(0.85);
            look.hover = alpha(accent, 0.22);
            look.press = alpha(accent, 0.34);
            look.selected = alpha(accent, if dark { 0.3 } else { 0.4 });
            look.selected_hover = alpha(accent, if dark { 0.4 } else { 0.5 });
        }
        if look.liquid {
            look.bar = rgb(0xFFFFFF, if dark { 0.04 } else { 0.22 });
            look.side = rgb(0xFFFFFF, if dark { 0.05 } else { 0.24 });
            look.field = rgb(0xFFFFFF, if dark { 0.07 } else { 0.4 });
            look.panel_line = rgb(0xFFFFFF, if dark { 0.2 } else { 0.75 });
            look.radius = look.radius.max(9.);
            look.panel_radius = look.panel_radius.max(18.);
            look.gloss = look.gloss.max(if dark { 0.05 } else { 0.3 });
        }
        if look.back >= 4 {
            // Frosted glass: everything on it is a faint lighter fill, and one thin bright line holds it together.
            look.hover = rgb(if dark { 0xFFFFFF } else { 0 }, if dark { 0.09 } else { 0.06 });
            look.press = rgb(if dark { 0xFFFFFF } else { 0 }, if dark { 0.06 } else { 0.04 });
            look.field = rgb(0xFFFFFF, if dark { 0.08 } else { 0.5 });
            look.panel_line = rgb(0xFFFFFF, if dark { 0.14 } else { 0.7 });
            // What is chosen is a bright pane, not a coloured one.
            look.selected = rgb(if dark { 0xFFFFFF } else { 0 }, if dark { 0.2 } else { 0.1 });
            look.selected_hover = rgb(if dark { 0xFFFFFF } else { 0 }, if dark { 0.26 } else { 0.14 });
            look.radius = look.radius.max(8.);
            look.panel_radius = look.panel_radius.max(14.);
        }
        if look.back >= 7 {
            // On liquid glass each control is a lighter piece of its own, and what is chosen is solid and bright.
            look.card = rgb(0xFFFFFF, if dark { 0.1 } else { 0.3 });
            look.hover = rgb(0xFFFFFF, if dark { 0.14 } else { 0.4 });
            look.selected = rgb(0xFFFFFF, if dark { 0.24 } else { 0.55 });
            look.selected_hover = rgb(0xFFFFFF, if dark { 0.3 } else { 0.65 });
            look.panel_line = rgb(0xFFFFFF, if dark { 0.22 } else { 0.8 });
            look.radius = look.radius.max(12.);
            look.panel_radius = crate::rules::PANEL;
            look.gloss = 0.;
        }
        if look.back == DROP && !contrast {
            // One sheet of glass: what is pointed at or chosen is a light laid on it. The kit says how much.
            let t = water(dark);
            let c = |t: crate::kit::Tint| rgb(t.rgb, t.a);
            (look.text, look.dim, look.card, look.field) = (c(t.text), c(t.dim), c(t.card), c(t.field));
            (look.hover, look.press, look.selected, look.selected_hover) = (c(t.hover), c(t.press), c(t.selected), c(t.selected_hover));
            (look.line, look.field_line, look.panel_line) = (c(t.line), c(t.field_line), c(t.panel_line));
        }
        if look.back == 6 {
            look.panel_line = rgb(0xFFFFFF, 0.1);
            look.selected = rgb(0xFFFFFF, 0.16);
            look.selected_hover = rgb(0xFFFFFF, 0.22);
            look.radius = crate::rules::ROW;
            look.panel_radius = crate::rules::PANEL;
        }
        if aero {
            look.panel_line = alpha(accent, 0.35);
            look.selected = alpha(accent, if dark { 0.3 } else { 0.22 });
            look.selected_hover = alpha(accent, if dark { 0.38 } else { 0.3 });
        }
        if contrast {
            let (back, front) = (system(COLOR_WINDOW), system(COLOR_WINDOWTEXT));
            for c in [&mut look.base, &mut look.bar, &mut look.side, &mut look.panel, &mut look.field, &mut look.card] {
                *c = back;
            }
            for c in [&mut look.text, &mut look.dim, &mut look.panel_line, &mut look.field_line, &mut look.line, &mut look.danger, &mut look.warn] {
                *c = front;
            }
            look.faint = system(COLOR_GRAYTEXT);
            look.accent = system(COLOR_HIGHLIGHT);
            look.on_accent = system(COLOR_HIGHLIGHTTEXT);
            look.hover = alpha(look.accent, 0.25);
            look.press = alpha(look.accent, 0.4);
            look.selected = alpha(look.accent, 0.45);
            look.selected_hover = alpha(look.accent, 0.6);
        }
        look
    }

    /// Whether a window with this ground shows what is really behind it, and so takes a picture of that first.
    pub fn sees(&self) -> bool {
        matches!(self.back, 7 | DROP)
    }

    /// The quiet ground under a group of things. Liquid glass has none: what belongs together lies on the one sheet of
    /// glass and is told apart by the room around it, as on a printed page.
    pub fn plate(&self) -> Color {
        alpha(self.text, if self.back == DROP { 0. } else { self.text.a * 0.06 })
    }

    /// Without Mica the panels have to stand out by themselves.
    pub fn solid(&mut self) {
        if self.glass {
            self.glass = false;
            self.near = false;
            self.liquid = false;
            self.clear = self.base;
            self.panel = rgb(PALETTES[0].1[if self.dark { 3 } else { 1 }], 1.);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Font {
    Body,
    Strong,
    Small,
    Title,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

/// Codes in "Segoe Fluent Icons" (Windows 11), the same in "Segoe MDL2 Assets" (Windows 10).
pub mod glyph {
    pub const BACK: u16 = 0xE72B;
    pub const FORWARD: u16 = 0xE72A;
    pub const UP: u16 = 0xE74A;
    pub const REFRESH: u16 = 0xE72C;
    pub const SEARCH: u16 = 0xE721;
    pub const CLOSE: u16 = 0xE711;
    pub const ADD: u16 = 0xE710;
    pub const CUT: u16 = 0xE8C6;
    pub const COPY: u16 = 0xE8C8;
    pub const PASTE: u16 = 0xE77F;
    pub const RENAME: u16 = 0xE8AC;
    pub const DELETE: u16 = 0xE74D;
    pub const SORT: u16 = 0xE8CB;
    pub const GRID: u16 = 0xF0E2;
    pub const MORE: u16 = 0xE712;
    pub const TOOLS: u16 = 0xE71D;
    pub const PANE: u16 = 0xE8A0;
    pub const CHEVRON_RIGHT: u16 = 0xE76C;
    pub const CHEVRON_DOWN: u16 = 0xE70D;
    pub const CHEVRON_UP: u16 = 0xE70E;
    pub const MINIMIZE: u16 = 0xE921;
    pub const MAXIMIZE: u16 = 0xE922;
    pub const RESTORE: u16 = 0xE923;
    pub const CLOSE_WINDOW: u16 = 0xE8BB;
    pub const LIST: u16 = 0xEA37;
    pub const PIN: u16 = 0xE718;
    pub const CHECK: u16 = 0xE73E;
    pub const SETTINGS: u16 = 0xE713;
}

// ---------------------------------------------------------------- drawing

struct Composed {
    swap: IDXGISwapChain1,
    context: ID2D1DeviceContext,
    _keep: (IDCompositionDevice, IDCompositionTarget, IDCompositionVisual),
}

enum Surface {
    None,
    Composed(Composed),
    Plain(ID2D1HwndRenderTarget),
}

thread_local! {
    /// What was on a part of the screen before the notch opened over it.
    static ASIDE: RefCell<Option<(RECT, Vec<u8>)>> = const { RefCell::new(None) };
}

pub struct Canvas {
    window: HWND,
    dpi: Cell<f32>,
    composed: Cell<bool>,
    factory: ID2D1Factory1,
    write: IDWriteFactory,
    fonts: RefCell<Vec<IDWriteTextFormat>>,
    icon_font: String,
    icons: RefCell<HashMap<i32, IDWriteTextFormat>>,
    widths: RefCell<HashMap<(Font, String), f32>>,
    /// The moons already made for this window, by their size and how far the moon is on its round.
    moons: RefCell<HashMap<(u32, u32), ID2D1Bitmap>>,
    /// The letters the fonts were last made for: making them again asks Windows for its whole list of fonts.
    fonts_for: RefCell<Option<(String, u32)>>,
    surface: RefCell<Surface>,
    target: RefCell<Option<ID2D1RenderTarget>>,
    brush: RefCell<Option<ID2D1SolidColorBrush>>,
    /// The screen driver restarted: every bitmap is worth nothing.
    pub lost: Cell<bool>,
    /// Arabic: everything is drawn mirrored, in a window this wide.
    rtl: Cell<bool>,
    wide: Cell<f32>,
    veiled: Cell<bool>,
    /// Everything is drawn this far from its place: an OLED screen is spared by moving still things a little.
    nudge: Cell<(f32, f32)>,
    /// How big everything is drawn, and around which point: a pane that comes or goes grows out of where it comes from.
    grown: Cell<(f32, f32, f32)>,
    from_x: Cell<Option<f32>>,
    /// How much of what is drawn right now is there, and how far below its place it still is: for parts that arrive.
    arriving: Cell<(f32, f32)>,
    /// How much smaller than the screen's scale all is drawn, for a window that has less room than it wants.
    fit: Cell<f32>,
    /// The blurred picture of the desktop as a bitmap of this window, and which one it is.
    wall: RefCell<Option<(u64, ID2D1Bitmap)>>,
    /// What really was on the screen where the window is, taken just before it showed: for glass over open windows.
    behind: RefCell<Option<ID2D1Bitmap>>,
    /// How bright that picture is, 0 to 1: bright things behind call for more tint, so that words stay readable.
    behind_light: std::cell::Cell<f32>,
    behind_by: std::cell::Cell<f32>,
    /// Where on the screen that picture was taken, when it is of more than the window's own place.
    behind_at: std::cell::Cell<Option<(i32, i32)>>,
    /// So many rows at the top of such a picture hold this program's own notch: what lies under them stands in.
    pub own_rows: Cell<usize>,
    /// The picture of the screen is put aside (1) for another window that opens where this one stands, or is taken from
    /// there (2), since the screen itself shows this program by then.
    pub aside: Cell<u8>,
    /// How light it is along its width.
    behind_along: RefCell<Vec<f32>>,
    /// Liquid glass: whether this window draws it, what it saw behind itself, and the panes made of that.
    pub drops: Cell<bool>,
    seen: RefCell<Option<Seen>>,
    panes: RefCell<Vec<(Made, ID2D1Bitmap)>>,
    shapes: RefCell<HashMap<(u32, u32, u32), ID2D1PathGeometry>>,
    knobs: RefCell<HashMap<(i32, i32, i32), Knob>>,
    /// Something of the canvas itself still moves (the knob of a slider): the window goes on drawing.
    pub moving: Cell<bool>,
    /// What is pressed on liquid glass: its place, how round, where the finger is, since when, and when it was let go.
    pressed: Cell<Option<(Rect, f32, Dot, u64, u64)>>,
}

fn installed(write: &IDWriteFactory, names: &[&str]) -> String {
    unsafe {
        let mut all = None;
        if write.GetSystemFontCollection(&mut all, false).is_ok()
            && let Some(all) = all
        {
            for n in names.iter().filter(|n| !n.is_empty()) {
                let (mut index, mut there) = (0, false.into());
                if all.FindFamilyName(&h(n), &mut index, &mut there).is_ok() && there.as_bool() {
                    return n.to_string();
                }
            }
        }
    }
    "Segoe UI".into()
}

impl Canvas {
    pub fn new(window: HWND, theme: &Theme) -> Result<Canvas> {
        Canvas::made(window, theme, false)
    }

    /// For a window that lies inside another one: drawn straight onto the window.
    pub fn plainly(window: HWND, theme: &Theme) -> Result<Canvas> {
        Canvas::made(window, theme, true)
    }

    fn made(window: HWND, theme: &Theme, plain: bool) -> Result<Canvas> {
        unsafe {
            let factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let icon_font = installed(&write, &["Segoe Fluent Icons", "Segoe MDL2 Assets"]);
            let canvas = Canvas {
                window,
                dpi: Cell::new(GetDpiForWindow(window) as f32),
                composed: Cell::new(true),
                factory,
                write,
                fonts: RefCell::default(),
                icon_font,
                icons: RefCell::default(),
                widths: RefCell::default(),
                moons: RefCell::default(),
                fonts_for: RefCell::default(),
                surface: RefCell::new(Surface::None),
                target: RefCell::default(),
                brush: RefCell::default(),
                lost: Cell::new(false),
                rtl: Cell::new(false),
                veiled: Cell::new(false),
                nudge: Cell::new((0., 0.)),
                grown: Cell::new((1., 0., 0.)),
                from_x: Cell::new(None),
                arriving: Cell::new((1., 0.)),
                fit: Cell::new(1.),
                wall: RefCell::new(None),
                behind: RefCell::new(None),
                behind_light: std::cell::Cell::new(0.),
                behind_by: std::cell::Cell::new(1.),
                behind_at: std::cell::Cell::new(None), own_rows: Cell::new(0), aside: Cell::new(0),
                behind_along: Default::default(),
                wide: Cell::new(0.),
                drops: Cell::new(false),
                seen: RefCell::default(),
                panes: RefCell::default(),
                shapes: RefCell::default(),
                knobs: RefCell::default(),
                moving: Cell::new(false),
                pressed: Cell::new(None),
            };
            canvas.set_fonts(theme)?;
            if plain || canvas.compose().is_err() {
                canvas.composed.set(false);
                canvas.drop_all();
            }
            Ok(canvas)
        }
    }

    pub fn set_fonts(&self, theme: &Theme) -> Result<()> {
        let high = Look::read(theme).back;
        self.drops.set(high == DROP);
        if high != DROP {
            *self.seen.borrow_mut() = None;
            self.panes.borrow_mut().clear();
        }
        // What was measured in the old letters, or in another language, no longer holds.
        self.widths.borrow_mut().clear();
        // The same letters as last time: nothing to make. A panel opens at once, not a quarter of a second later.
        // On liquid glass the words and the signs are a step heavier.
        let drops = self.drops.get();
        let wanted = Some((format!("{} {drops}", theme.font), theme.text.to_bits()));
        if *self.fonts_for.borrow() == wanted {
            return Ok(());
        }
        *self.fonts_for.borrow_mut() = wanted;
        self.icons.borrow_mut().clear();
        let own = theme.font.as_str();
        let plain = DWRITE_FONT_WEIGHT(if drops { 500 } else { 400 });
        let make = |names: &[&str], size: f32, weight| unsafe {
            let family = installed(&self.write, names);
            let f = self.write.CreateTextFormat(&h(&family), None, weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size * theme.text, w!(""))?;
            f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            let dots = self.write.CreateEllipsisTrimmingSign(&f)?;
            f.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() }, &dots)?;
            Result::Ok(f)
        };
        *self.fonts.borrow_mut() = vec![
            make(&[own, "Segoe UI Variable Text"], 13.5, plain)?,
            make(&[own, "Segoe UI Variable Text"], 13.5, DWRITE_FONT_WEIGHT_SEMI_BOLD)?,
            make(&[own, "Segoe UI Variable Small"], 12., plain)?,
            make(&[own, "Segoe UI Variable Display"], 20., DWRITE_FONT_WEIGHT_SEMI_BOLD)?,
        ];
        self.widths.borrow_mut().clear();
        Ok(())
    }

    pub fn font_names(&self) -> Vec<String> {
        let mut names = Vec::new();
        unsafe {
            let mut all = None;
            if self.write.GetSystemFontCollection(&mut all, false).is_err() {
                return names;
            }
            let Some(all) = all else { return names };
            for i in 0..all.GetFontFamilyCount() {
                let Ok(list) = all.GetFontFamily(i).and_then(|f| f.GetFamilyNames()) else { continue };
                let (mut at, mut there) = (0, false.into());
                if list.FindLocaleName(w!("en-us"), &mut at, &mut there).is_err() || !there.as_bool() {
                    at = 0;
                }
                let mut name = vec![0u16; list.GetStringLength(at).unwrap_or(0) as usize + 1];
                if list.GetString(at, &mut name).is_ok() {
                    names.push(text(&name));
                }
            }
        }
        names.sort_by_key(|n| n.to_lowercase());
        names
    }

    pub fn scale(&self) -> f32 {
        self.dpi.get() / 96.
    }
    pub fn glass(&self) -> bool {
        self.composed.get()
    }

    fn size(&self) -> (u32, u32) {
        let mut r = RECT::default();
        unsafe { _ = GetClientRect(self.window, &mut r) }
        (r.right.max(1) as u32, r.bottom.max(1) as u32)
    }

    /// A picture that can be see-through, so that Mica shows behind it.
    fn compose(&self) -> Result<()> {
        unsafe {
            // One device for all the windows of the program: making one takes a moment and a good deal of memory,
            // and there are many windows. A device that the graphics card took away is made anew.
            thread_local! {
                static SHARED: RefCell<Option<ID3D11Device>> = const { RefCell::new(None) };
            }
            let mut d3d: Option<ID3D11Device> = SHARED.with(|s| s.borrow().clone()).filter(|d| d.GetDeviceRemovedReason().is_ok());
            if d3d.is_none() {
                for kind in [D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP] {
                    if D3D11CreateDevice(None, kind, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d3d), None, None).is_ok() {
                        break;
                    }
                }
                SHARED.with(|s| *s.borrow_mut() = d3d.clone());
            }
            let d3d = d3d.ok_or_else(|| windows::core::Error::from_hresult(E_FAIL))?;
            let dxgi: IDXGIDevice1 = d3d.cast()?;
            _ = dxgi.SetMaximumFrameLatency(1);
            let makes: IDXGIFactory2 = dxgi.GetAdapter()?.GetParent()?;
            let context = self.factory.CreateDevice(&dxgi)?.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            let (width, height) = self.size();
            let about = DXGI_SWAP_CHAIN_DESC1 {
                Width: width,
                Height: height,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                ..Default::default()
            };
            let swap = makes.CreateSwapChainForComposition(&d3d, &about, None)?;
            let device: IDCompositionDevice = DCompositionCreateDevice(&dxgi)?;
            let on = device.CreateTargetForHwnd(self.window, true)?;
            let visual = device.CreateVisual()?;
            visual.SetContent(&swap)?;
            on.SetRoot(&visual)?;
            device.Commit()?;
            self.moons.borrow_mut().clear();
            *self.target.borrow_mut() = Some(context.cast()?);
            let c = Composed { swap, context, _keep: (device, on, visual) };
            self.back_buffer(&c)?;
            *self.surface.borrow_mut() = Surface::Composed(c);
        }
        Ok(())
    }

    fn back_buffer(&self, c: &Composed) -> Result<()> {
        unsafe {
            let surface: IDXGISurface = c.swap.GetBuffer(0)?;
            let dpi = self.dpi.get();
            let about = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: dpi,
                dpiY: dpi,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                ..Default::default()
            };
            let bitmap = c.context.CreateBitmapFromDxgiSurface(&surface, Some(&about))?;
            c.context.SetTarget(&bitmap);
            c.context.SetDpi(dpi, dpi);
            c.context.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE); // coloured edges need a solid background
        }
        Ok(())
    }

    fn drop_all(&self) {
        *self.brush.borrow_mut() = None;
        *self.wall.borrow_mut() = None;
        self.panes.borrow_mut().clear();
        self.moons.borrow_mut().clear();
        *self.target.borrow_mut() = None;
        *self.surface.borrow_mut() = Surface::None;
        self.lost.set(true);
    }

    /// Draws all smaller by this much from the next `resize` on: 1 is as the screen says.
    pub fn fit(&self, by: f32) {
        self.fit.set(by.clamp(0.5, 1.));
    }

    pub fn resize(&self) {
        self.dpi.set(unsafe { GetDpiForWindow(self.window) } as f32 * self.fit.get());
        let (width, height) = self.size();
        let ok = unsafe {
            match &*self.surface.borrow() {
                Surface::Composed(c) => {
                    c.context.SetTarget(None);
                    c.swap.ResizeBuffers(0, width, height, DXGI_FORMAT_UNKNOWN, Default::default()).and_then(|_| self.back_buffer(c)).is_ok()
                }
                Surface::Plain(p) => {
                    p.SetDpi(self.dpi.get(), self.dpi.get());
                    p.Resize(&D2D_SIZE_U { width, height }).is_ok()
                }
                Surface::None => true,
            }
        };
        if !ok {
            self.drop_all();
        }
    }

    pub fn begin(&self, back: Color) -> bool {
        if self.target.borrow().is_none() {
            let made = if self.composed.get() { self.compose() } else { self.plain() };
            if made.is_err() {
                self.drop_all();
                return false;
            }
        }
        let t = self.t();
        unsafe {
            t.BeginDraw();
            t.SetTransform(&self.home());
            t.Clear(Some(&back));
        }
        true
    }

    fn plain(&self) -> Result<()> {
        let (width, height) = self.size();
        let about = D2D1_RENDER_TARGET_PROPERTIES { dpiX: self.dpi.get(), dpiY: self.dpi.get(), ..Default::default() };
        let on = D2D1_HWND_RENDER_TARGET_PROPERTIES { hwnd: self.window, pixelSize: D2D_SIZE_U { width, height }, presentOptions: D2D1_PRESENT_OPTIONS_NONE };
        let p = unsafe { self.factory.CreateHwndRenderTarget(&about, &on)? };
        self.moons.borrow_mut().clear();
        *self.target.borrow_mut() = Some(p.cast()?);
        *self.surface.borrow_mut() = Surface::Plain(p);
        Ok(())
    }

    /// Everything drawn from now until `end` is this much there: 0 not at all, 1 fully. For windows that come and go.
    pub fn veil(&self, much: f32) {
        if much >= 1. || self.veiled.get() {
            return;
        }
        let t = self.t();
        unsafe {
            let Ok(layer) = t.CreateLayer(None) else { return };
            let about = D2D1_LAYER_PARAMETERS {
                contentBounds: D2D_RECT_F { left: -1.0e6, top: -1.0e6, right: 1.0e6, bottom: 1.0e6 },
                geometricMask: std::mem::ManuallyDrop::new(None),
                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: Matrix3x2::identity(),
                opacity: much.max(0.),
                opacityBrush: std::mem::ManuallyDrop::new(None),
                layerOptions: D2D1_LAYER_OPTIONS_NONE,
            };
            t.PushLayer(&about, &layer);
            self.veiled.set(true);
        }
    }

    /// Everything drawn from now until `whole_again` is this much there, all of it together. False: nothing was begun.
    pub fn faint(&self, much: f32) -> bool {
        if much >= 1. {
            return false;
        }
        let t = self.t();
        unsafe {
            let Ok(layer) = t.CreateLayer(None) else { return false };
            let about = D2D1_LAYER_PARAMETERS {
                contentBounds: D2D_RECT_F { left: -1.0e6, top: -1.0e6, right: 1.0e6, bottom: 1.0e6 },
                geometricMask: std::mem::ManuallyDrop::new(None),
                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: Matrix3x2::identity(),
                opacity: much.max(0.),
                opacityBrush: std::mem::ManuallyDrop::new(None),
                layerOptions: D2D1_LAYER_OPTIONS_NONE,
            };
            t.PushLayer(&about, &layer);
        }
        true
    }

    /// Ends what `faint` began.
    pub fn whole_again(&self, begun: bool) {
        if begun {
            unsafe { self.t().PopLayer() }
        }
    }

    /// The veil ends here and not with the picture.
    pub fn unveil(&self) {
        if self.veiled.replace(false) {
            unsafe { self.t().PopLayer() }
        }
    }

    /// False: it could not be shown and has to be painted again.
    /// The glass answers a press at once: it lights up under the finger, and that spreads and fades when it is let go.
    /// `at` is the place in the window as Windows gives it.
    pub fn touch(&self, at: LPARAM, on: Option<Rect>, round: f32) {
        if self.drops.get() && let Some(on) = on {
            let scale = self.scale();
            let at = dot((at.0 & 0xFFFF) as i16 as f32 / scale, (at.0 >> 16 & 0xFFFF) as i16 as f32 / scale);
            self.pressed.set(Some((on, round, at, ticks(), 0)));
            unsafe { _ = InvalidateRect(Some(self.window), None, false) };
        }
    }

    pub fn let_go(&self) {
        if let Some(mut p) = self.pressed.get().filter(|p| p.4 == 0) {
            // A quick press is still seen.
            p.4 = ticks().max(p.3 + 110);
            self.pressed.set(Some(p));
            unsafe { _ = InvalidateRect(Some(self.window), None, false) };
        }
    }

    /// How much a thing is pressed right now, 0 to 1.
    fn pressing(&self) -> f32 {
        const AWAY: f32 = crate::lens::SETTLE.0 * 1000.;
        let Some((_, _, _, down, up)) = self.pressed.get() else { return 0. };
        let now = ticks();
        let here = crate::rules::ease(now.saturating_sub(down) as f32 / (crate::lens::PRESS.1 * 1000.));
        if up == 0 || now < up { here } else { 1. - crate::rules::ease((now - up) as f32 / AWAY) }
    }

    /// How big something is drawn that may be pressed: it gives way a little under the finger.
    pub fn gives(&self, r: Rect) -> f32 {
        if crate::rules::still() || self.pressed.get().is_none_or(|p| p.0 != r) { 1. } else { 1. - (1. - crate::lens::PRESS.0) * self.pressing() }
    }

    fn lights(&self) {
        let Some((on, round, at, down, up)) = self.pressed.get() else { return };
        let much = self.pressing();
        if up > 0 && much <= 0. {
            return self.pressed.set(None);
        }
        let r = self.flip(on);
        let t = self.t();
        let wide = 46. + 70. * if up == 0 { 0. } else { 1. - much };
        unsafe {
            let light = |a: f32| rgb(0xFFFFFF, crate::lens::PRESS_LIGHT * a * much);
            let stops = [D2D1_GRADIENT_STOP { position: 0., color: light(1.4) }, D2D1_GRADIENT_STOP { position: 1., color: light(0.35) }];
            if let Ok(stops) = t.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) {
                let about = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES { center: at, gradientOriginOffset: dot(0., 0.), radiusX: wide, radiusY: wide };
                if let (Ok(brush), Some(shape)) = (t.CreateRadialGradientBrush(&about, None, &stops), self.shape(r, round)) {
                    self.placed(&t, r, || {
                        // The brush is laid out in the window, the shape about its own middle.
                        brush.SetCenter(dot(at.x - (r.l + r.r) / 2., at.y - (r.t + r.b) / 2.));
                        t.FillGeometry(&shape, &brush, None)
                    });
                }
            }
            // The window draws again soon, also one that has no beat of its own right now.
            unsafe extern "system" fn again(window: HWND, _: u32, id: usize, _: u32) {
                unsafe {
                    _ = KillTimer(Some(window), id);
                    _ = InvalidateRect(Some(window), None, false);
                }
            }
            if up > 0 || ticks() - down < 120 {
                SetTimer(Some(self.window), 0x70BE, 10, Some(again));
            }
        }
    }

    pub fn end(&self) -> bool {
        self.lights();
        self.arriving.set((1., 0.));
        if self.veiled.replace(false) {
            unsafe { self.t().PopLayer() }
        }
        let mut ok = unsafe { self.t().EndDraw(None, None) }.is_ok();
        if let Surface::Composed(c) = &*self.surface.borrow() {
            ok = ok && unsafe { c.swap.Present(1, DXGI_PRESENT(0)) }.is_ok();
        }
        if !ok {
            self.drop_all();
        }
        ok
    }

    fn t(&self) -> ID2D1RenderTarget {
        self.target.borrow().clone().expect("only between begin and end")
    }

    fn brush(&self, t: &ID2D1RenderTarget, color: Color) -> ID2D1SolidColorBrush {
        let color = Color { a: color.a * self.arriving.get().0, ..color };
        let mut slot = self.brush.borrow_mut();
        match &*slot {
            Some(b) => {
                unsafe { b.SetColor(&color) }
                b.clone()
            }
            None => {
                let b = unsafe { t.CreateSolidColorBrush(&color, None) }.expect("a brush");
                *slot = Some(b.clone());
                b
            }
        }
    }

    /// From now on everything is drawn the other way round, in a window of this width. Answers what it was.
    fn home(&self) -> Matrix3x2 {
        let (x, y) = self.nudge.get();
        let (s, ox, oy) = self.grown.get();
        Matrix3x2 { m11: s, m12: 0., m21: 0., m22: s, m31: x + ox * (1. - s), m32: y + oy * (1. - s) + self.arriving.get().1 * s }
    }
    /// What is drawn from now on is a part that arrives: `much` of it is there (0 to 1), and it still lies
    /// `(1 - much) * rise` below its place. `part(1., 0.)` ends it. Grounds made with `backdrop` are not touched.
    pub fn part(&self, much: f32, rise: f32) {
        let much = much.clamp(0., 1.);
        self.arriving.set((much, (1. - much) * rise));
        if self.target.borrow().is_some() {
            unsafe { self.t().SetTransform(&self.home()) }
        }
    }
    /// From the next picture on the pane is drawn a little smaller the less of it is there (0 to 1), around the middle
    /// of the edge it comes from: its top or its bottom.
    pub fn grow_from(&self, much: f32, top: bool) {
        let (w, h) = self.size();
        let scale = self.scale();
        // Out of the thing that was pressed, when that is known: from about its size. Else from the middle of its edge,
        // and from nearer its full size, since nothing marks where it comes from.
        let from = self.from_x.get();
        let start = if from.is_some() { 0.16 } else { 0.7 };
        let s = start + (1. - start) * much.clamp(0., 1.);
        self.grown.set((s, from.unwrap_or(w as f32 / scale / 2.).clamp(0., w as f32 / scale), if top { 0. } else { h as f32 / scale }));
    }
    /// Where along the window's width (from its left, as on the screen) the thing lies that it grows out of.
    pub fn grow_at(&self, x: Option<f32>) {
        self.from_x.set(x);
    }
    /// The same about the middle of the window: for what comes up in place.
    pub fn grow_mid(&self, much: f32) {
        let (w, h) = self.size();
        let scale = self.scale();
        let s = 0.88 + 0.12 * much.clamp(0., 1.);
        self.grown.set((s, w as f32 / scale / 2., h as f32 / scale / 2.));
    }
    /// From the next picture on, everything is drawn this far from its place.
    pub fn nudge(&self, x: f32, y: f32) {
        self.nudge.set((x, y));
    }
    pub fn mirror(&self, on: bool, width: f32) -> bool {
        self.wide.set(width);
        self.rtl.replace(on)
    }
    pub fn mirrored(&self) -> bool {
        self.rtl.get()
    }
    /// Where this lands on the screen.
    pub fn flip(&self, r: Rect) -> Rect {
        if self.rtl.get() { rect(self.wide.get() - r.r, r.t, self.wide.get() - r.l, r.b) } else { r }
    }
    pub fn flip_x(&self, x: f32) -> f32 {
        if self.rtl.get() { self.wide.get() - x } else { x }
    }

    pub fn fill(&self, r: Rect, color: Color, radius: f32) {
        let r = self.flip(r);
        let t = self.t();
        let b = self.brush(&t, color);
        unsafe {
            if radius > 3. && self.drops.get() && let Some(shape) = self.shape(r, radius) {
                self.placed(&t, r, || t.FillGeometry(&shape, &b, None));
            } else if radius > 0. {
                t.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: radius, radiusY: radius }, &b);
            } else {
                t.FillRectangle(&r.d2d(), &b);
            }
        }
    }

    pub fn stroke(&self, r: Rect, color: Color, radius: f32, width: f32) {
        let r = self.flip(r);
        let t = self.t();
        let b = self.brush(&t, color);
        let rect = r.inset(width / 2., width / 2.).d2d();
        unsafe {
            let line = r.inset(width / 2., width / 2.);
            if radius > 3. && self.drops.get() && let Some(shape) = self.shape(line, radius) {
                self.placed(&t, line, || t.DrawGeometry(&shape, &b, width, None));
            } else if radius > 0. {
                t.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect, radiusX: radius, radiusY: radius }, &b, width, None);
            } else {
                t.DrawRectangle(&rect, &b, width, None);
            }
        }
    }

    /// The outline of liquid glass for a rectangle of this size, its middle at 0, 0: kept, because the same few sizes come
    /// again with every picture.
    fn shape(&self, r: Rect, radius: f32) -> Option<ID2D1PathGeometry> {
        let key = ((r.w() * 8.).round() as u32, (r.h() * 8.).round() as u32, (radius * 8.).round() as u32);
        if let Some(shape) = self.shapes.borrow().get(&key) {
            return Some(shape.clone());
        }
        let points: Vec<Dot> = crate::liquid::outline(r.w(), r.h(), radius).into_iter().map(|(x, y)| dot(x, y)).collect();
        let shape = unsafe {
            let shape: ID2D1PathGeometry = self.factory.cast::<ID2D1Factory>().ok()?.CreatePathGeometry().ok()?;
            let pen = shape.Open().ok()?;
            pen.BeginFigure(points[0], D2D1_FIGURE_BEGIN_FILLED);
            pen.AddLines(&points[1..]);
            pen.EndFigure(D2D1_FIGURE_END_CLOSED);
            pen.Close().ok()?;
            shape
        };
        let mut shapes = self.shapes.borrow_mut();
        if shapes.len() > 160 {
            shapes.clear();
        }
        shapes.insert(key, shape.clone());
        Some(shape)
    }

    /// Draws something made about 0, 0 in the middle of a rectangle.
    fn placed(&self, t: &ID2D1RenderTarget, r: Rect, draw: impl FnOnce()) {
        unsafe {
            let mut was = Matrix3x2::default();
            t.GetTransform(&mut was);
            let (x, y) = ((r.l + r.r) / 2., (r.t + r.b) / 2.);
            t.SetTransform(&Matrix3x2 { m31: x * was.m11 + y * was.m21 + was.m31, m32: x * was.m12 + y * was.m22 + was.m32, ..was });
            draw();
            t.SetTransform(&was);
        }
    }

    /// A pane of liquid glass over what is really behind the window, or over the desktop's picture. False: it could not
    /// be made.
    fn sheet(&self, r: Rect, radius: f32, dark: bool) -> bool {
        use crate::liquid::*;
        let r = self.flip(r);
        let scale = self.scale();
        let (x, y) = ((r.l * scale).round() as i32, (r.t * scale).round() as i32);
        let (w, h) = (((r.r * scale).round() as i32 - x).max(0) as usize, ((r.b * scale).round() as i32 - y).max(0) as usize);
        if w == 0 || h == 0 || w * h > 12_000_000 {
            return false;
        }
        let mut at = RECT::default();
        unsafe { _ = GetWindowRect(self.window, &mut at) };
        let seen = self.seen.borrow().clone();
        // Where the pane lies on the picture: on the part of the screen that was taken, or on the whole screen.
        let from = if seen.is_some() { self.behind_at.get().unwrap_or((at.left, at.top)) } else { (0, 0) };
        let seen = seen.unwrap_or_else(|| {
            let ((id, soft), (_, sharp)) = (crate::glass::wall_of(crate::glass::SOFT), crate::glass::wall_of(crate::glass::SHARP));
            let screen = unsafe { (GetSystemMetrics(SM_CXSCREEN) as f32, GetSystemMetrics(SM_CYSCREEN) as f32) };
            let by = |p: &Picture| (screen.0 / p.width.max(1) as f32, screen.1 / p.height.max(1) as f32);
            Seen { id, by: (by(&sharp), by(&soft)), sharp, soft }
        });
        let place = (at.left + x - from.0, at.top + y - from.1);
        let key: Made = (w, h, (radius * scale * 4.) as u32, dark, place.0, place.1, seen.id);
        let there = Rect { l: x as f32 / scale, t: y as f32 / scale, r: (x + w as i32) as f32 / scale, b: (y + h as i32) as f32 / scale };
        let mut panes = self.panes.borrow_mut();
        let bitmap = match panes.iter().position(|p| p.0 == key) {
            Some(n) => {
                let pane = panes.remove(n);
                panes.push(pane);
                panes.last().map(|p| p.1.clone())
            }
            None => {
                let ground = |p: &'_ std::sync::Arc<Picture>, by| (p.clone(), by);
                let ((sharp, sharp_by), (soft, soft_by)) = (ground(&seen.sharp, seen.by.0), ground(&seen.soft, seen.by.1));
                let under = Under {
                    sharp: Ground { pixels: &sharp.pixels, wide: sharp.width as usize, tall: sharp.height as usize, by: sharp_by },
                    soft: Ground { pixels: &soft.pixels, wide: soft.width as usize, tall: soft.height as usize, by: soft_by },
                    at: (place.0 as f32, place.1 as f32),
                };
                let pixels = pane(&under, w, h, radius * scale, scale, &water(dark));
                let made = self.bitmap(&Picture { key: String::new(), width: w as i32, height: h as i32, pixels });
                if let Some(b) = &made {
                    if panes.len() > 24 {
                        panes.remove(0);
                    }
                    panes.push((key, b.clone()));
                }
                made
            }
        };
        let Some(bitmap) = bitmap else { return false };
        unsafe { self.t().DrawBitmap(&bitmap, Some(&there.d2d()), 1., D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None) };
        true
    }

    /// A slider: how far it is pulled (0 to 1) and its knob. In liquid glass the knob is a drop: it swells and turns clear
    /// under the finger, its tail comes after it, and it settles when the finger stops. The level itself never waits.
    pub fn slider(&self, track: Rect, part: f32, look: &Look, off: bool, over: bool, held: bool) {
        let colour = if off { look.faint } else { look.accent };
        let knob = if off { look.dim } else { look.accent };
        let (at, middle) = (track.l + track.w() * part, (track.t + track.b) / 2.);
        let level = |more: f32| {
            let round = if look.square { 0. } else { 3. + more };
            self.fill(rect(track.l, track.t - more, track.r, track.b + more), look.line, round);
            self.fill(rect(track.l, track.t - more, at, track.b + more), colour, round);
        };
        level(0.);
        if !self.drops.get() {
            self.circle(dot(at, middle), if over || held { 9. } else { 7. }, knob);
            return;
        }
        let now = ticks();
        let mut knobs = self.knobs.borrow_mut();
        // Two sliders above each other each have their own drop.
        knobs.retain(|_, k| now.saturating_sub(k.seen) < 1000);
        let k = knobs.entry((track.l as i32, track.t as i32, track.w() as i32)).or_insert(Knob { tail: at, speed: 0., press: 0., seen: now });
        let passed = now.saturating_sub(k.seen);
        k.seen = now;
        if passed > 400 || crate::rules::still() {
            (k.tail, k.speed) = (at, 0.);
            k.press = if held { 1. } else { 0. };
        }
        for _ in 0..passed.min(60) {
            // A spring that swings over once, hardly to be seen.
            k.speed += (at - k.tail) * 0.0009 - k.speed * 0.042;
            k.tail += k.speed;
        }
        k.press = crate::rules::follow(k.press, if held { 1. } else if over { 0.25 } else { 0. }, passed.min(60) as f32);
        if (k.tail - at).abs() > 0.1 || k.speed.abs() > 0.005 || (held && k.press < 0.99) || (!held && !over && k.press > 0.01) {
            self.moving.set(true);
            crate::beat::on(self.window, 1);
        }
        let (press, tail) = (k.press, k.tail.clamp(at - 26., at + 26.));
        drop(knobs);
        let long = (at - tail).abs();
        let (half, high) = (11. + 6. * press, (7.5 + 5. * press) * (1. - long * 0.008));
        let body = rect(at.min(tail) - half, middle - high, at.max(tail) + half, middle + high);
        self.fill(body.inset(-1., -1.), rgb(0, 0.16), high + 1.);
        self.fill(body, rgb(0xFFFFFF, 0.97 - 0.77 * press), high);
        if press > 0.05 {
            // Through the drop the track is seen a little larger.
            let begun = self.faint(press);
            self.push(body.inset(3., 2.));
            level(2.5);
            self.pop();
            self.whole_again(begun);
            self.stroke(body, rgb(0xFFFFFF, 0.75 * press), high, 1.);
        }
    }

    /// Fills a shape with what is behind the window, blurred: the piece of the desktop's picture that lies there.
    pub fn backdrop(&self, r: Rect, radius: f32) {
        self.backdrop_of(r, radius, false)
    }

    /// Before a window is shown: glass takes its picture of what is behind while the window is still hidden, and
    /// every other ground forgets an old one. A window that already stands keeps the picture it has.
    pub fn ready(&self, glass: bool) {
        if !glass {
            self.unsnap();
        } else if unsafe { !IsWindowVisible(self.window).as_bool() } {
            self.snap();
        }
    }

    /// Takes a picture of what is on the screen where this window will be, softly blurred, so that glass shows the
    /// windows that are really behind it and not only the desktop's picture. Call it while the window is hidden.
    pub fn snap(&self) {
        let mut at = RECT::default();
        unsafe { _ = GetWindowRect(self.window, &mut at) };
        self.snap_of(at);
        self.behind_at.set(None);
    }

    /// The same for a part of the screen the window will move about in.
    pub fn snap_of(&self, at: RECT) {
        use windows::Win32::Graphics::Gdi::*;
        *self.behind.borrow_mut() = None;
        self.behind_light.set(0.);
        self.behind_at.set(Some((at.left, at.top)));
        unsafe {
            let (w, h) = (at.right - at.left, at.bottom - at.top);
            if w <= 0 || h <= 0 || w > 8000 || h > 4000 {
                return;
            }
            let screen = GetDC(None);
            let memory = CreateCompatibleDC(Some(screen));
            let about = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
            if let Ok(bitmap) = CreateDIBSection(Some(memory), &about, DIB_RGB_COLORS, &mut bits, None, 0)
                && !bits.is_null()
            {
                let old = SelectObject(memory, bitmap.into());
                let kept = if self.aside.get() == 2 { ASIDE.with(|k| k.borrow().as_ref().filter(|k| k.0 == at).map(|k| k.1.clone())) } else { None };
                if kept.is_some() || BitBlt(memory, 0, 0, w, h, Some(screen), at.left, at.top, SRCCOPY).is_ok() {
                    let mut pixels = kept.unwrap_or_else(|| std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize).to_vec());
                    if self.aside.get() == 1 {
                        ASIDE.with(|k| *k.borrow_mut() = Some((at, pixels.clone())));
                    }
                    for p in pixels.chunks_exact_mut(4) {
                        p[3] = 255;
                    }
                    let (row, own) = (w as usize * 4, self.own_rows.get());
                    if own > 0 && own * 2 <= h as usize {
                        for y in 0..own {
                            pixels.copy_within((2 * own - 1 - y) * row..(2 * own - y) * row, y * row);
                        }
                    }
                    if self.drops.get() {
                        self.see(&pixels, w as usize, h as usize);
                    }
                    // A big panel blurs more than a small one, as glass does that lies further from what is behind:
                    // a bright window behind it becomes a soft glow, not a block with edges.
                    let big = h as f32 / self.scale() > 260.;
                    // Blurred at a part of its size and stretched again when drawn: the same to the eye, and many
                    // times quicker, so that the panel is there at once after the press.
                    let by = if big { 4usize } else { 2 };
                    let (sw, sh) = ((w as usize / by).max(1), (h as usize / by).max(1));
                    let mut small = vec![0u8; sw * sh * 4];
                    for y in 0..sh {
                        for x in 0..sw {
                            let mut sum = [0u32; 3];
                            for dy in 0..by {
                                let from = ((y * by + dy) * w as usize + x * by) * 4;
                                for dx in 0..by {
                                    for c in 0..3 {
                                        sum[c] += pixels[from + dx * 4 + c] as u32;
                                    }
                                }
                            }
                            let to = (y * sw + x) * 4;
                            for c in 0..3 {
                                small[to + c] = (sum[c] / (by * by) as u32) as u8;
                            }
                            small[to + 3] = 255;
                        }
                    }
                    let (pixels, w, h) = (&mut small, sw as i32, sh as i32);
                    self.behind_by.set(by as f32);
                    let reach = ((if big { 16. } else { 7. } * self.scale()) as usize / by).max(2);
                    for _ in 0..if big { 3 } else { 2 } {
                        crate::glass::smear(pixels, w as usize, h as usize, reach, false);
                        crate::glass::smear(pixels, w as usize, h as usize, reach, true);
                    }
                    let pixels = small;
                    let (mut sum, mut n) = (0u64, 0u64);
                    for p in pixels.chunks_exact(4).step_by(23) {
                        (sum, n) = (sum + (p[2] as u64 * 3 + p[1] as u64 * 6 + p[0] as u64) / 10, n + 1);
                    }
                    self.behind_light.set(sum as f32 / n.max(1) as f32 / 255.);
                    *self.behind_along.borrow_mut() = (0..64usize).map(|c| {
                        let (from, to) = (c * w as usize / 64, ((c + 1) * w as usize / 64).max(c * w as usize / 64 + 1).min(w as usize));
                        let (mut sum, mut n) = (0u64, 0u64);
                        for y in (0..h as usize).step_by(5) {
                            for x in (from..to).step_by(3) {
                                let p = &pixels[(y * w as usize + x) * 4..];
                                (sum, n) = (sum + (p[2] as u64 * 3 + p[1] as u64 * 6 + p[0] as u64) / 10, n + 1);
                            }
                        }
                        sum as f32 / n.max(1) as f32 / 255.
                    }).collect();
                    let picture = Picture { key: String::new(), width: w, height: h, pixels };
                    *self.behind.borrow_mut() = self.bitmap(&picture);
                    if let Ok(mut strip) = STRIP.lock() {
                        *strip = Some(((at.left, at.top), by as f32, self.behind_light.get(), self.behind_along.borrow().clone(), picture));
                    }
                }
                SelectObject(memory, old);
                _ = DeleteObject(bitmap.into());
            }
            _ = DeleteDC(memory);
            ReleaseDC(None, screen);
        }
    }

    /// Keeps what is behind for liquid glass: nearly sharp for the rim, and soft for the middle.
    fn see(&self, pixels: &[u8], w: usize, h: usize) {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        // A big part of the screen is kept at half its size: at the rim that cannot be told.
        let by = if w * h > 1_200_000 { 2 } else { 1 };
        let (ew, eh) = ((w / by).max(1), (h / by).max(1));
        let mut edge = crate::glass::smaller(pixels, w, h, by);
        // Only so soft that the bent rim reads as thick glass and not as letters.
        let reach = (crate::lens::EDGE * self.scale() / by as f32).round().max(1.) as usize;
        for _ in 0..2 {
            crate::glass::smear(&mut edge, ew, eh, reach, false);
            crate::glass::smear(&mut edge, ew, eh, reach, true);
        }
        let sharp = Picture { key: String::new(), width: ew as i32, height: eh as i32, pixels: edge };
        let (sw, sh) = ((w / 2).max(1), (h / 2).max(1));
        let mut soft = crate::glass::smaller(pixels, w, h, 2);
        let reach = ((if h as f32 / self.scale() > 260. { crate::lens::SOFT } else { crate::lens::SOFT * 0.7 }) * self.scale() / 2.).round().max(1.) as usize;
        for _ in 0..2 {
            crate::glass::smear(&mut soft, sw, sh, reach, false);
            crate::glass::smear(&mut soft, sw, sh, reach, true);
        }
        let seen = Seen {
            // Odd, and far from the numbers of the desktop's pictures.
            id: (1 << 40) + NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            sharp: std::sync::Arc::new(sharp),
            soft: std::sync::Arc::new(Picture { key: String::new(), width: sw as i32, height: sh as i32, pixels: soft }),
            by: ((by as f32, by as f32), (2., 2.)),
        };
        if let Ok(mut last) = SEEN.lock() {
            *last = Some(seen.clone());
        }
        *self.seen.borrow_mut() = Some(seen);
    }

    /// Takes over what another of our windows took of the same part of the screen: that window still stands there, and a
    /// new picture would show it. False: there is none.
    pub fn snap_again(&self) -> bool {
        let Ok(strip) = STRIP.lock() else { return false };
        let Some((at, by, light, along, picture)) = strip.as_ref() else { return false };
        self.behind_at.set(Some(*at));
        self.behind_by.set(*by);
        self.behind_light.set(*light);
        *self.behind_along.borrow_mut() = along.clone();
        *self.behind.borrow_mut() = self.bitmap(picture);
        if self.drops.get() {
            *self.seen.borrow_mut() = SEEN.lock().ok().and_then(|s| s.clone());
        }
        true
    }

    /// Forgets the picture taken by `snap`.
    pub fn unsnap(&self) {
        *self.seen.borrow_mut() = None;
        *self.behind.borrow_mut() = None;
    }

    /// Fills with what was taken by `snap`, when there is such a picture. `grown` draws it larger about the middle of `r`.
    fn behind(&self, r: Rect, radius: f32, band: f32) -> bool {
        let behind = self.behind.borrow();
        let Some(bitmap) = behind.as_ref() else { return false };
        let r = self.flip(r);
        let t = self.t();
        unsafe {
            let k = self.behind_by.get() / self.scale();
            let (cx, cy) = ((r.l + r.r) / 2., (r.t + r.b) / 2.);
            let (kx, ky) = if band > 0. { (1. + (2.4 * band / r.w().max(1.)).min(0.2), 1. + (2.4 * band / r.h().max(1.)).min(0.5)) } else { (1., 1.) };
            // Where the picture begins, seen from this window.
            let (ox, oy) = self.behind_at.get().map_or((0., 0.), |(x, y)| {
                let mut at = RECT::default();
                _ = GetWindowRect(self.window, &mut at);
                ((x - at.left) as f32 / self.scale(), (y - at.top) as f32 / self.scale())
            });
            let lay = D2D1_BRUSH_PROPERTIES { opacity: if band > 0. { 0.9 } else { 1. }, transform: Matrix3x2 { m11: k * kx, m12: 0., m21: 0., m22: k * ky, m31: cx * (1. - kx) + ox * kx, m32: cy * (1. - ky) + oy * ky } };
            let how = D2D1_BITMAP_BRUSH_PROPERTIES { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_LINEAR };
            let Ok(brush) = t.CreateBitmapBrush(bitmap, Some(&how), Some(&lay)) else { return false };
            if band > 0. {
                let rim = r.inset(band / 2., band / 2.);
                t.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rim.d2d(), radiusX: (radius - band / 2.).max(0.), radiusY: (radius - band / 2.).max(0.) }, &brush, band, None);
            } else if radius > 0. {
                t.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: radius, radiusY: radius }, &brush);
            } else {
                t.FillRectangle(&r.d2d(), &brush);
            }
        }
        true
    }

    /// The same, and for clear glass the picture that is blurred less.
    pub fn backdrop_of(&self, r: Rect, radius: f32, clear: bool) {
        if self.behind(r, radius, 0.) {
            return;
        }
        let (id, picture) = crate::glass::wall_of(if clear { crate::glass::CLEAR } else { crate::glass::FAR });
        if self.wall.borrow().as_ref().is_none_or(|w| w.0 != id) {
            *self.wall.borrow_mut() = self.bitmap(&picture).map(|b| (id, b));
        }
        let wall = self.wall.borrow();
        let Some((_, bitmap)) = wall.as_ref() else { return };
        let r = self.flip(r);
        let t = self.t();
        unsafe {
            let mut at = RECT::default();
            _ = GetWindowRect(self.window, &mut at);
            let scale = self.scale();
            let size = bitmap.GetSize();
            let (sx, sy) = (GetSystemMetrics(SM_CXSCREEN) as f32 / scale / size.width, GetSystemMetrics(SM_CYSCREEN) as f32 / scale / size.height);
            let lay = D2D1_BRUSH_PROPERTIES { opacity: 1., transform: Matrix3x2 { m11: sx, m12: 0., m21: 0., m22: sy, m31: -at.left as f32 / scale, m32: -at.top as f32 / scale } };
            let how = D2D1_BITMAP_BRUSH_PROPERTIES { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_LINEAR };
            let Ok(brush) = t.CreateBitmapBrush(bitmap, Some(&how), Some(&lay)) else { return };
            if radius > 0. {
                t.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: radius, radiusY: radius }, &brush);
            } else {
                t.FillRectangle(&r.d2d(), &brush);
            }
        }
    }

    /// A brush that runs from one colour to the next along a line.
    fn run(&self, from: Dot, to: Dot, stops: &[(f32, Color)]) -> Option<ID2D1LinearGradientBrush> {
        let t = self.t();
        unsafe {
            let stops: Vec<D2D1_GRADIENT_STOP> = stops.iter().map(|s| D2D1_GRADIENT_STOP { position: s.0, color: s.1 }).collect();
            let stops = t.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP).ok()?;
            t.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: from, endPoint: to }, None, &stops).ok()
        }
    }

    /// Glass bends what is behind it where it curves away, at its rim: there the picture behind is drawn a little
    /// larger, so that it does not line up with the middle.
    fn lens(&self, r: Rect, radius: f32, clear: bool) {
        if self.behind(r, radius, (r.h() * 0.16).clamp(3., 7.)) {
            return;
        }
        let wall = self.wall.borrow();
        let Some((_, bitmap)) = wall.as_ref() else { return };
        let _ = clear;
        let r = self.flip(r);
        let t = self.t();
        let band = (r.h() * 0.16).clamp(3., 7.);
        unsafe {
            let mut at = RECT::default();
            _ = GetWindowRect(self.window, &mut at);
            let scale = self.scale();
            let size = bitmap.GetSize();
            let (sx, sy) = (GetSystemMetrics(SM_CXSCREEN) as f32 / scale / size.width, GetSystemMetrics(SM_CYSCREEN) as f32 / scale / size.height);
            // Larger by a part of the pane's own height, about the pane's middle.
            let (cx, cy) = ((r.l + r.r) / 2., (r.t + r.b) / 2.);
            let (kx, ky) = (1. + (2.4 * band / r.w().max(1.)).min(0.2), 1. + (2.4 * band / r.h().max(1.)).min(0.5));
            let lay = D2D1_BRUSH_PROPERTIES { opacity: 0.9, transform: Matrix3x2 { m11: sx * kx, m12: 0., m21: 0., m22: sy * ky, m31: -at.left as f32 / scale * kx + cx * (1. - kx), m32: -at.top as f32 / scale * ky + cy * (1. - ky) } };
            let how = D2D1_BITMAP_BRUSH_PROPERTIES { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_LINEAR };
            let Ok(brush) = t.CreateBitmapBrush(bitmap, Some(&how), Some(&lay)) else { return };
            let rim = r.inset(band / 2., band / 2.);
            t.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rim.d2d(), radiusX: (radius - band / 2.).max(0.), radiusY: (radius - band / 2.).max(0.) }, &brush, band, None);
        }
    }

    /// The light on a pane of glass, as Apple draws it: light falls in from above and fades, the foot is a little
    /// darker, and the rim catches the light where it comes from and, fainter, on the far side. A hair of dark outside
    /// sets the pane off from what is behind.
    fn lit(&self, r: Rect, radius: f32, dark: bool) {
        self.stroke(rect(r.l - 0.5, r.t - 0.5, r.r + 0.5, r.b + 0.5), rgb(0, if dark { 0.3 } else { 0.1 }), radius + 0.5, 1.);
        let r = self.flip(r);
        let t = self.t();
        let shape = D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: radius, radiusY: radius };
        let white = |a: f32| rgb(0xFFFFFF, a);
        unsafe {
            let high = (r.h() * 0.55).min(90.);
            if let Some(b) = self.run(dot(r.l, r.t), dot(r.l, r.t + high), &[(0., white(if dark { 0.09 } else { 0.3 })), (1., white(0.))]) {
                t.FillRoundedRectangle(&shape, &b);
            }
            let low = (r.h() * 0.4).min(60.);
            if let Some(b) = self.run(dot(r.l, r.b - low), dot(r.l, r.b), &[(0., rgb(0, 0.)), (1., rgb(0, if dark { 0.2 } else { 0.06 }))]) {
                t.FillRoundedRectangle(&shape, &b);
            }
            // The rim: bright where the light comes in, at the top and a little from the left; nearly gone at the
            // sides; and a second, fainter light at the foot.
            let lean = r.h() * 0.5;
            let stops = if dark { [(0., white(0.46)), (0.3, white(0.1)), (0.72, white(0.05)), (1., white(0.24))] } else { [(0., white(0.95)), (0.3, white(0.4)), (0.72, white(0.25)), (1., white(0.7))] };
            if let Some(b) = self.run(dot(r.l, r.t), dot(r.l + lean, r.b), &stops) {
                let rim = r.inset(0.5, 0.5);
                t.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rim.d2d(), radiusX: (radius - 0.5).max(0.), radiusY: (radius - 0.5).max(0.) }, &b, 1., None);
            }
        }
    }

    /// How light it is behind a part of this window: by the picture that was taken of it, else by the desktop's.
    fn light_behind(&self, r: Rect) -> f32 {
        if let Some(behind) = self.behind.borrow().as_ref() {
            let (Some((x, _)), along) = (self.behind_at.get(), self.behind_along.borrow()) else { return self.behind_light.get() };
            let (r, mut at) = (self.flip(r), RECT::default());
            unsafe { _ = GetWindowRect(self.window, &mut at) };
            let width = unsafe { behind.GetSize() }.width * self.behind_by.get();
            let column = |v: f32| ((((at.left - x) as f32 + v * self.scale()) / width.max(1.) * 64.).clamp(0., 63.)) as usize;
            let part = along.get(column(r.l)..=column(r.r)).unwrap_or_default();
            return if part.is_empty() { self.behind_light.get() } else { part.iter().sum::<f32>() / part.len() as f32 };
        }
        let (r, scale, mut at) = (self.flip(r), self.scale(), RECT::default());
        let (w, h) = unsafe {
            _ = GetWindowRect(self.window, &mut at);
            (GetSystemMetrics(SM_CXSCREEN).max(1) as f32, GetSystemMetrics(SM_CYSCREEN).max(1) as f32)
        };
        let part = |v: f32, from: i32, whole: f32| ((from as f32 + v * scale) / whole).clamp(0., 1.);
        crate::glass::light(part(r.l, at.left, w), part(r.t, at.top, h), part(r.r, at.left, w), part(r.b, at.top, h))
    }

    /// How much of a pane's colour lies over what is behind it: at least `much`, and more where the quiet words would
    /// not read (light glass over a dark picture, dark glass over a white page). The picture is never one even tone,
    /// so it is asked for a little more than the rule for the web.
    fn pane(&self, r: Rect, pane: Color, much: f32, look: &Look) -> f32 {
        let behind = self.light_behind(r);
        let level = |c: Color| 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b;
        let grey = |v: f32| { let v = (v.clamp(0., 1.) * 255.) as u32; v << 16 | v << 8 | v };
        let (pane, dim) = (level(pane), look.dim);
        let mut much = much;
        while much < 0.94 {
            let under = pane * much + behind * (1. - much);
            let words = level(dim) * dim.a + under * (1. - dim.a);
            if crate::kit::contrast(grey(words), grey(under)) >= if look.dark { 6. } else { 5.2 } {
                break;
            }
            much += 0.03;
        }
        much.min(0.94)
    }

    /// The ground of two shapes that run into each other, `neck` apart: one sheet with one rim, in the way of the look.
    /// Once they have parted, each has its own. Only what lies in `part` is drawn. `down`: one stands under the other.
    pub fn joined(&self, a: crate::pour::Blob, b: crate::pour::Blob, neck: f32, down: bool, part: Rect, look: &Look) {
        let box_of = |s: &crate::pour::Blob| rect(s.l, s.t, s.r, s.b);
        let made = if look.square { Default::default() } else { crate::pour::outline(&a, &b, neck, down) };
        self.push(part);
        if made.shapes.len() != 1 || made.necks.is_empty() && neck < 0.5 {
            // Apart, or a look with corners, where the two only slide.
            self.surface(box_of(&a), a.round, look);
            self.surface(box_of(&b), b.round, look);
            self.pop();
            return;
        }
        let whole = rect(a.l.min(b.l), if down { part.t.max(a.t.min(b.t)) } else { a.t.min(b.t) }, a.r.max(b.r), a.b.max(b.b));
        let line = |points: &[(f32, f32)], closed: bool| -> Option<ID2D1PathGeometry> {
            let at = |p: &(f32, f32)| dot(self.flip_x(p.0), p.1);
            unsafe {
                let shape: ID2D1PathGeometry = self.factory.cast::<ID2D1Factory>().ok()?.CreatePathGeometry().ok()?;
                let pen = shape.Open().ok()?;
                pen.BeginFigure(at(points.first()?), if closed { D2D1_FIGURE_BEGIN_FILLED } else { D2D1_FIGURE_BEGIN_HOLLOW });
                pen.AddLines(&points[1..].iter().map(at).collect::<Vec<_>>());
                pen.EndFigure(if closed { D2D1_FIGURE_END_CLOSED } else { D2D1_FIGURE_END_OPEN });
                pen.Close().ok()?;
                Some(shape)
            }
        };
        let t = self.t();
        let mut begun = false;
        unsafe {
            if let Some(shape) = line(&made.shapes[0], true).and_then(|s| s.cast::<ID2D1Geometry>().ok())
                && let Ok(layer) = t.CreateLayer(None)
            {
                let mut about = D2D1_LAYER_PARAMETERS {
                    contentBounds: D2D_RECT_F { left: -1.0e6, top: -1.0e6, right: 1.0e6, bottom: 1.0e6 },
                    geometricMask: std::mem::ManuallyDrop::new(Some(shape)),
                    maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                    maskTransform: Matrix3x2::identity(),
                    opacity: 1.,
                    opacityBrush: std::mem::ManuallyDrop::new(None),
                    layerOptions: D2D1_LAYER_OPTIONS_NONE,
                };
                t.PushLayer(&about, &layer);
                std::mem::ManuallyDrop::drop(&mut about.geometricMask);
                begun = true;
            }
        }
        // The outer ends keep the corners, and so the rim, that each has by itself.
        self.surface(whole, if down { 0. } else { a.round.max(b.round) }, look);
        self.whole_again(begun);
        // The light runs on along the neck, and around the body that hangs from it.
        let bright = look.back >= 4;
        let ink = |at: f32| match (bright, look.dark) {
            (true, true) => rgb(0xFFFFFF, at),
            (true, false) => rgb(0xFFFFFF, at * 2.4),
            (false, true) => rgb(0xFFFFFF, 0.1),
            (false, false) => rgb(0, 0.12),
        };
        if let Some(brush) = self.run(dot(whole.l, whole.t), dot(whole.l, whole.b), &[(0., ink(0.3)), (0.4, ink(0.12)), (1., ink(0.24))]) {
            let lines = if down { &made.shapes } else { &made.necks };
            for shape in lines.iter().filter_map(|n| line(n, down)) {
                unsafe { t.DrawGeometry(&shape, &brush, 1., None) }
            }
        }
        self.pop();
    }

    /// The ground of something that pours down out of the notch, `way` of it out. Gives the body as it is now.
    pub fn poured(&self, from: Rect, whole: Rect, round: f32, way: f32, look: &Look) -> Rect {
        use crate::pour::*;
        let blob = |r: Rect, round: f32| Blob { l: r.l, t: r.t, r: r.r, b: r.b, round };
        let (body, neck) = body(&blob(from, if look.square { 0. } else { from.h() / 2. }), &blob(whole, round), way);
        let body = if look.square { Blob { round: 0., ..body } } else { body };
        let at = rect(body.l, body.t, body.r, body.b);
        // The notch itself is the bar's: here only what has come out of it.
        let under = rect(-4000., from.b - 1., 8000., 8000.);
        if neck < 0.5 {
            self.push(under);
            self.surface(at, body.round, look);
            self.pop();
        } else {
            self.joined(blob(from, from.h() / 2.), body, neck, true, under, look);
        }
        at
    }

    /// The ground of a card, a bar or a shelf, in the way of the look: plain, frosted, or glass like a drop of water.
    pub fn surface(&self, r: Rect, radius: f32, look: &Look) {
        if look.square {
            self.fill(r, look.base, 0.);
            // The line lies wholly inside the shape: at the rim of a window the outer half would be cut away.
            self.stroke(r.inset(0.75, 0.75), look.text, 0., 1.5);
            return;
        }
        match look.back {
            // Windows' "Transparency effects" are off: the same shape, solid.
            DROP if !look.glass => {
                self.fill(r, ground(look), radius);
                self.stroke(r, look.panel_line, radius, 1.);
            }
            DROP if self.sheet(r, radius, look.dark) => return,
            6 => {
                // Dark glass: the desktop far blurred, nearly black over it, and one thin line of light.
                self.backdrop(r, radius);
                self.lens(r, radius, false);
                self.fill(r, rgb(0, 0.6), radius);
                self.lit(r, radius, true);
            }
            7 | DROP => {
                // Liquid glass: what is behind stays vivid and nearly sharp, bent along the rim, with only a breath
                // of tint so that words read, and a hairline of light around it.
                self.backdrop_of(r, radius, true);
                self.lens(r, radius, true);
                // Over something bright the glass darkens (or, in a light look, whitens) more, as much as words need.
                // The glass has a body of its own: lighter than a black window behind it, darker than a white one, so it
                // is seen as a pane on both and words read on it. More of it the brighter the things behind are.
                let more = if self.behind.borrow().is_some() { self.behind_light.get() } else { 0.5 };
                self.fill(r, if look.dark { rgb(0x2B2D33, 0.56 + 0.28 * more) } else { rgb(0xFAFAFC, 0.74 + 0.2 * (1. - more)) }, radius);
                self.lit(r, radius, look.dark);
            }
            4 | 5 => {
                // Frosted glass evens out what is behind it, so that words read on it; clear glass lets more through.
                self.backdrop_of(r, radius, look.back == 5);
                self.lens(r, radius, look.back == 5);
                let tint = match (look.back, look.dark) {
                    (4, true) => 0.44,
                    (4, false) => 0.48,
                    (_, true) => 0.24,
                    _ => 0.22,
                };
                self.fill(r, alpha(look.base, self.pane(r, look.base, tint, look)), radius);
                self.lit(r, radius, look.dark);
            }
            2 | 3 => {
                self.backdrop(r, radius);
                let tint = match (look.back, look.dark) {
                    (3, true) => 0.34,
                    (3, false) => 0.26,
                    (_, true) => 0.74,
                    _ => 0.7,
                };
                self.fill(r, alpha(look.card, self.pane(r, look.card, tint, look)), radius);
                if look.back == 3 {
                    self.lens(r, radius, false);
                    self.lit(r, radius, look.dark);
                } else {
                    self.stroke(r, rgb(if look.dark { 0xFFFFFF } else { 0 }, if look.dark { 0.1 } else { 0.12 }), radius, 1.);
                }
            }
            _ => {
                self.fill(r, alpha(look.card, 1.), radius);
                self.stroke(r, rgb(if look.dark { 0xFFFFFF } else { 0 }, if look.dark { 0.1 } else { 0.12 }), radius, 1.);
            }
        }
        if look.gloss > 0. {
            self.push(rect(r.l, r.t, r.r, r.t + r.h() / 2.));
            self.fill(r, rgb(0xFFFFFF, look.gloss * 0.5), radius);
            self.pop();
        }
    }

    pub fn sheen(&self, r: Rect, radius: f32, dark: bool) {
        let high = (r.h() * 0.3).min(70.);
        let part = if dark { 0.014 } else { 0.05 };
        for k in 0..5 {
            self.push(rect(r.l, r.t, r.r, r.t + high * (5 - k) as f32 / 5.));
            self.fill(r, rgb(0xFFFFFF, part), radius);
            self.pop();
        }
        self.stroke(r, rgb(0, if dark { 0.35 } else { 0.1 }), radius, 1.);
        self.stroke(r.inset(1., 1.), rgb(0xFFFFFF, if dark { 0.16 } else { 0.7 }), (radius - 1.).max(0.), 1.);
    }

    /// A soft light: the colour in the middle, fading to nothing at the edge.
    pub fn glow(&self, at: Dot, radius: f32, color: Color) {
        let t = self.t();
        unsafe {
            let stops = [D2D1_GRADIENT_STOP { position: 0., color }, D2D1_GRADIENT_STOP { position: 0.55, color: Color { a: color.a * 0.42, ..color } }, D2D1_GRADIENT_STOP { position: 1., color: Color { a: 0., ..color } }];
            let Ok(stops) = t.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) else { return };
            let about = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES { center: at, gradientOriginOffset: dot(0., 0.), radiusX: radius, radiusY: radius };
            let Ok(brush) = t.CreateRadialGradientBrush(&about, None, &stops) else { return };
            t.FillRectangle(&D2D_RECT_F { left: at.x - radius, top: at.y - radius, right: at.x + radius, bottom: at.y + radius }, &brush);
        }
    }

    /// A shape on its way to `whole`. Liquid glass is made once, for the whole, and seen through the shape: making it
    /// anew for every size on the way would cost far more time than a picture of the screen has.
    pub fn through(&self, r: Rect, radius: f32, whole: Rect, round: f32, look: &Look) {
        if !self.drops.get() || look.square || !look.glass {
            return self.surface(r, radius, look);
        }
        let t = self.t();
        let begun = self.within(r, radius);
        self.surface(whole, round, look);
        self.whole_again(begun);
        let r = self.flip(r).inset(0.5, 0.5);
        let ink = |a: f32| rgb(0xFFFFFF, if look.dark { a } else { a * 2.2 });
        if let Some(b) = self.run(dot(r.l, r.t), dot(r.l, r.b), &[(0., ink(0.34)), (0.4, ink(0.08)), (1., ink(0.2))]) {
            unsafe { t.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: radius - 0.5, radiusY: radius - 0.5 }, &b, 1., None) }
        }
    }

    /// Only what lies in this rounded box is drawn from now until `whole_again`.
    pub fn within(&self, r: Rect, radius: f32) -> bool {
        let t = self.t();
        let r = self.flip(rect(r.l, r.t, r.r.max(r.l), r.b.max(r.t)));
        unsafe {
            let Ok(shape) = self.factory.CreateRoundedRectangleGeometry(&D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: radius, radiusY: radius }) else { return false };
            let (Ok(shape), Ok(layer)) = (shape.cast::<ID2D1Geometry>(), t.CreateLayer(None)) else { return false };
            let mut about = D2D1_LAYER_PARAMETERS {
                contentBounds: r.d2d(),
                geometricMask: std::mem::ManuallyDrop::new(Some(shape)),
                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: Matrix3x2::identity(),
                opacity: 1.,
                opacityBrush: std::mem::ManuallyDrop::new(None),
                layerOptions: D2D1_LAYER_OPTIONS_NONE,
            };
            t.PushLayer(&about, &layer);
            std::mem::ManuallyDrop::drop(&mut about.geometricMask);
        }
        true
    }

    /// A rounded box that goes from one colour at its top to another at its foot.
    pub fn shade(&self, r: Rect, from: Color, to: Color, radius: f32) {
        let r = self.flip(r);
        let there = self.arriving.get().0;
        let ink = |c: Color| Color { a: c.a * there, ..c };
        if let Some(b) = self.run(dot(r.l, r.t), dot(r.l, r.b), &[(0., ink(from)), (1., ink(to))]) {
            unsafe { self.t().FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: radius, radiusY: radius }, &b) }
        }
    }

    /// Light that runs along a line: at `at` (0 to 1 of the box) its head, behind it a tail that fades.
    pub fn streak(&self, r: Rect, head: f32, tail: f32, color: Color, bright: Color) {
        let there = self.arriving.get().0;
        let ink = |c: Color, a: f32| Color { a: c.a * a * there, ..c };
        let (from, to) = (self.flip_x(tail), self.flip_x(head));
        if let Some(b) = self.run(dot(from, r.t), dot(to, r.t), &[(0., ink(color, 0.)), (0.85, ink(color, 1.)), (1., ink(bright, 1.))]) {
            let spot = rect(from.min(to), r.t, from.max(to), r.b);
            unsafe { self.t().FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: spot.d2d(), radiusX: r.h() / 2., radiusY: r.h() / 2. }, &b) }
        }
    }

    /// The outline that these points make, filled from `top` to `foot`.
    pub fn filled(&self, points: &[(f32, f32)], from: Color, to: Color) {
        let (Some(first), there) = (points.first(), self.arriving.get().0) else { return };
        let at = |p: &(f32, f32)| dot(self.flip_x(p.0), p.1);
        let (top, foot) = points.iter().fold((f32::MAX, f32::MIN), |m, p| (m.0.min(p.1), m.1.max(p.1)));
        unsafe {
            let Ok(shape) = self.factory.cast::<ID2D1Factory>().and_then(|f| f.CreatePathGeometry()) else { return };
            let Ok(pen) = shape.Open() else { return };
            pen.BeginFigure(at(first), D2D1_FIGURE_BEGIN_FILLED);
            pen.AddLines(&points[1..].iter().map(at).collect::<Vec<_>>());
            pen.EndFigure(D2D1_FIGURE_END_CLOSED);
            _ = pen.Close();
            if let Some(b) = self.run(dot(0., top), dot(0., foot), &[(0., Color { a: from.a * there, ..from }), (1., Color { a: to.a * there, ..to })]) {
                self.t().FillGeometry(&shape, &b, None);
            }
        }
    }

    /// A part of a ring: from the top on, `part` of the way round.
    pub fn arc(&self, middle: Dot, radius: f32, part: f32, color: Color, width: f32) {
        let part = part.clamp(0., 1.);
        let middle = dot(self.flip_x(middle.x), middle.y);
        let t = self.t();
        let b = self.brush(&t, color);
        unsafe {
            if part > 0.999 {
                return t.DrawEllipse(&D2D1_ELLIPSE { point: middle, radiusX: radius, radiusY: radius }, &b, width, None);
            }
            if part < 0.002 {
                return;
            }
            let round = D2D1_STROKE_STYLE_PROPERTIES { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, dashCap: D2D1_CAP_STYLE_ROUND, lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 1., ..Default::default() };
            let Ok(factory) = self.factory.cast::<ID2D1Factory>() else { return };
            let (Ok(shape), Ok(style)) = (factory.CreatePathGeometry(), factory.CreateStrokeStyle(&round, None)) else { return };
            let Ok(pen) = shape.Open() else { return };
            let end = part * std::f32::consts::TAU;
            pen.BeginFigure(dot(middle.x, middle.y - radius), D2D1_FIGURE_BEGIN_HOLLOW);
            pen.AddArc(&D2D1_ARC_SEGMENT { point: dot(middle.x + radius * end.sin(), middle.y - radius * end.cos()), size: D2D_SIZE_F { width: radius, height: radius }, rotationAngle: 0., sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE, arcSize: if part > 0.5 { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL } });
            pen.EndFigure(D2D1_FIGURE_END_OPEN);
            _ = pen.Close();
            t.DrawGeometry(&shape, &b, width, &style);
        }
    }

    /// The blades of a fan about this place, turned so far (in rounds).
    pub fn blades(&self, middle: Dot, radius: f32, turned: f32, near: Color, far: Color) {
        const BLADES: usize = 9;
        let middle = dot(self.flip_x(middle.x), middle.y);
        let there = self.arriving.get().0;
        let t = self.t();
        unsafe {
            let Ok(shape) = self.factory.cast::<ID2D1Factory>().and_then(|f| f.CreatePathGeometry()) else { return };
            let Ok(pen) = shape.Open() else { return };
            let k = radius / 36.;
            let p = |x: f32, y: f32| dot(x * k, y * k);
            pen.BeginFigure(p(7., -3.), D2D1_FIGURE_BEGIN_FILLED);
            for (a, b) in [(p(22., -15.), p(35., -8.)), (p(39., 2.), p(33.5, 7.)), (p(20., -3.), p(8., 4.))] {
                pen.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT { point1: a, point2: b });
            }
            pen.EndFigure(D2D1_FIGURE_END_CLOSED);
            _ = pen.Close();
            let Some(b) = self.run(p(8., 0.), p(36., 0.), &[(0., Color { a: near.a * there, ..near }), (1., Color { a: far.a * there, ..far })]) else { return };
            for i in 0..BLADES {
                let (s, c) = ((turned + i as f32 / BLADES as f32) * std::f32::consts::TAU).sin_cos();
                t.SetTransform(&(Matrix3x2 { m11: c, m12: s, m21: -s, m22: c, m31: middle.x, m32: middle.y } * self.home()));
                t.FillGeometry(&shape, &b, None);
            }
            t.SetTransform(&self.home());
        }
    }

    /// Figures that grow and shrink smoothly: always drawn from one size, and never set onto whole pixels on the way.
    pub fn figures(&self, text: &str, middle: Dot, size: f32, color: Color) {
        const FULL: f32 = 72.;
        // The format is made by `large`, which keeps it.
        let nothing = rect(-9000., -9000., -8999., -8999.);
        self.large("0", nothing, FULL, true, color, Align::Center);
        let formats = self.icons.borrow();
        let Some(format) = formats.get(&(-((FULL * 4.) as i32) * 2 - 2)) else { return };
        let t = self.t();
        let b = self.brush(&t, color);
        let middle = dot(self.flip_x(middle.x), middle.y);
        let k = size / FULL;
        let wide: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            _ = format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
            t.SetTransform(&(Matrix3x2 { m11: k, m12: 0., m21: 0., m22: k, m31: middle.x, m32: middle.y } * self.home()));
            t.DrawText(&wide, format, &D2D_RECT_F { left: -400., top: -100., right: 400., bottom: 100. }, &b, D2D1_DRAW_TEXT_OPTIONS_NO_SNAP, DWRITE_MEASURING_MODE_NATURAL);
            t.SetTransform(&self.home());
        }
    }

    /// How wide words are at the size of `figures`, for each unit of that size.
    pub fn figures_wide(&self, text: &str) -> f32 {
        let formats = self.icons.borrow();
        let Some(format) = formats.get(&(-288 * 2 - 2)) else { return text.chars().count() as f32 * 0.56 };
        let wide: Vec<u16> = text.encode_utf16().collect();
        let mut m = DWRITE_TEXT_METRICS::default();
        unsafe {
            if let Ok(layout) = self.write.CreateTextLayout(&wide, format, 10000., 200.) {
                _ = layout.GetMetrics(&mut m);
            }
        }
        m.widthIncludingTrailingWhitespace / 72.
    }

    pub fn line(&self, from: Dot, to: Dot, color: Color, width: f32) {
        let (from, to) = (dot(self.flip_x(from.x), from.y), dot(self.flip_x(to.x), to.y));
        let t = self.t();
        let b = self.brush(&t, color);
        unsafe { t.DrawLine(from, to, &b, width, None) }
    }

    pub fn circle(&self, at: Dot, radius: f32, color: Color) {
        let at = dot(self.flip_x(at.x), at.y);
        let t = self.t();
        let b = self.brush(&t, color);
        unsafe { t.FillEllipse(&D2D1_ELLIPSE { point: at, radiusX: radius, radiusY: radius }, &b) }
    }

    pub fn layout(&self, text: &str, font: Font, width: f32, height: f32) -> Option<IDWriteTextLayout> {
        let text = &*crate::words::said(text);
        let units: Vec<u16> = text.encode_utf16().collect();
        let fonts = self.fonts.borrow();
        unsafe { self.write.CreateTextLayout(&units, &fonts[font as usize], width.max(0.), height.max(0.)).ok() }
    }

    /// How tall a text is when it is wrapped into this width.
    pub fn tall(&self, text: &str, font: Font, width: f32) -> f32 {
        let Some(layout) = self.layout(text, font, width, 4000.) else { return 0. };
        let mut m = DWRITE_TEXT_METRICS::default();
        unsafe {
            _ = layout.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP);
            _ = layout.GetMetrics(&mut m);
        }
        m.height.ceil()
    }

    pub fn draw(&self, layout: &IDWriteTextLayout, at: Dot, color: Color) {
        let t = self.t();
        let b = self.brush(&t, color);
        unsafe { t.DrawTextLayout(at, layout, &b, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT) }
    }

    pub fn text_in(&self, text: &str, r: Rect, font: Font, color: Color, align: Align, wrap: bool) {
        if text.is_empty() || r.w() <= 0. {
            return;
        }
        let text = &*crate::words::said(text);
        let r = self.flip(r);
        // In Arabic the window is mirrored, so what was on the left is on the right. A text without any Arabic in it,
        // such as an English file name or a size, is still written from left to right.
        let mirrored = self.rtl.get();
        let arabic = mirrored && text.chars().any(|c| matches!(c, '\u{0590}'..='\u{08FF}' | '\u{FB1D}'..='\u{FEFC}'));
        let align = match align {
            Align::Left if mirrored && !arabic => Align::Right,
            Align::Right if mirrored && !arabic => Align::Left,
            other => other,
        };
        let Some(layout) = self.layout(text, font, r.w(), r.h()) else { return };
        if arabic {
            unsafe { _ = layout.SetReadingDirection(DWRITE_READING_DIRECTION_RIGHT_TO_LEFT) }
        }
        let t = self.t();
        let b = self.brush(&t, color);
        unsafe {
            _ = layout.SetTextAlignment(match align {
                Align::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                Align::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                Align::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
            });
            if wrap {
                _ = layout.SetWordWrapping(DWRITE_WORD_WRAPPING_EMERGENCY_BREAK); // a word longer than the line is broken too
                _ = layout.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR);
            }
            t.DrawTextLayout(dot(r.l, r.t), &layout, &b, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT | D2D1_DRAW_TEXT_OPTIONS_CLIP);
        }
    }

    pub fn text(&self, text: &str, r: Rect, font: Font, color: Color) {
        self.text_in(text, r, font, color, Align::Left, false);
    }

    /// In the middle of the box.
    pub fn icon(&self, glyph: u16, r: Rect, size: f32, color: Color) {
        let mut icons = self.icons.borrow_mut();
        // On liquid glass the signs are drawn with a thicker line, so that they hold over whatever is behind.
        let thick = self.drops.get();
        let format = icons.entry((size * 4.) as i32 * if thick { -1 } else { 1 }).or_insert_with(|| unsafe {
            let weight = if thick { DWRITE_FONT_WEIGHT_SEMI_BOLD } else { DWRITE_FONT_WEIGHT_NORMAL };
            let f = self.write.CreateTextFormat(&h(&self.icon_font), None, weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!("")).expect("a font");
            _ = f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
            _ = f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            f
        });
        let t = self.t();
        let b = self.brush(&t, color);
        let r = self.flip(r);
        // Arrows that point along the reading direction point the other way in Arabic.
        let turn = self.rtl.get() && matches!(glyph, glyph::BACK | glyph::FORWARD | glyph::CHEVRON_RIGHT);
        unsafe {
            if turn {
                let home = self.home();
                t.SetTransform(&Matrix3x2 { m11: -home.m11, m12: 0., m21: 0., m22: home.m22, m31: home.m11 * (r.l + r.r) + home.m31, m32: home.m32 });
            }
            t.DrawText(&[glyph], &*format, &r.d2d(), &b, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
            if turn {
                t.SetTransform(&self.home());
            }
        }
    }

    /// Words at any size, for the few places that show something large: the time on the desktop, a temperature.
    pub fn large(&self, text: &str, r: Rect, size: f32, strong: bool, color: Color, align: Align) {
        let mut formats = self.icons.borrow_mut();
        let format = formats.entry(-((size * 4.) as i32) * 2 - strong as i32 - 1).or_insert_with(|| unsafe {
            let family = installed(&self.write, &["Segoe UI Variable Display"]);
            let weight = if strong { DWRITE_FONT_WEIGHT_SEMI_BOLD } else { DWRITE_FONT_WEIGHT_NORMAL };
            let f = self.write.CreateTextFormat(&h(&family), None, weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!("")).expect("a font");
            _ = f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            f
        });
        let r = self.flip(r);
        let align = match align {
            Align::Left if self.rtl.get() => Align::Right,
            Align::Right if self.rtl.get() => Align::Left,
            other => other,
        };
        let t = self.t();
        let b = self.brush(&t, color);
        let wide: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            _ = format.SetTextAlignment(match align {
                Align::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                Align::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                Align::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
            });
            t.DrawText(&wide, &*format, &r.d2d(), &b, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
        }
    }

    pub fn image(&self, bitmap: &ID2D1Bitmap, r: Rect, opacity: f32) {
        let r = self.flip(r);
        unsafe { self.t().DrawBitmap(bitmap, Some(&r.d2d()), opacity * self.arriving.get().0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None) }
    }

    /// A picture that fills a rounded shape: made as large as the shape needs, what does not fit is cut off evenly.
    pub fn picture(&self, bitmap: &ID2D1Bitmap, r: Rect, radius: f32, opacity: f32) {
        let r = self.flip(r);
        let t = self.t();
        unsafe {
            let size = bitmap.GetSize();
            if size.width <= 0. || size.height <= 0. {
                return;
            }
            let scale = (r.w() / size.width).max(r.h() / size.height);
            let (x, y) = (r.l + (r.w() - size.width * scale) / 2., r.t + (r.h() - size.height * scale) / 2.);
            let lay = D2D1_BRUSH_PROPERTIES { opacity: opacity * self.arriving.get().0, transform: Matrix3x2 { m11: scale, m12: 0., m21: 0., m22: scale, m31: x, m32: y } };
            let how = D2D1_BITMAP_BRUSH_PROPERTIES { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_LINEAR };
            let Ok(brush) = t.CreateBitmapBrush(bitmap, Some(&how), Some(&lay)) else { return };
            if radius > 0. {
                t.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: radius, radiusY: radius }, &brush);
            } else {
                t.FillRectangle(&r.d2d(), &brush);
            }
        }
    }

    /// What is drawn from now on is this much of its size, around this point. 1 is as it was.
    pub fn sized(&self, x: f32, y: f32, much: f32) {
        let x = self.flip_x(x);
        let small = Matrix3x2 { m11: much, m12: 0., m21: 0., m22: much, m31: x * (1. - much), m32: y * (1. - much) };
        unsafe { self.t().SetTransform(&(small * self.home())) }
    }

    pub fn push(&self, clip: Rect) {
        // Turned inside out it would show what lies between its edges; it is to show nothing.
        let clip = self.flip(rect(clip.l, clip.t, clip.r.max(clip.l), clip.b.max(clip.t)));
        unsafe { self.t().PushAxisAlignedClip(&clip.d2d(), D2D1_ANTIALIAS_MODE_ALIASED) }
    }
    pub fn pop(&self) {
        unsafe { self.t().PopAxisAlignedClip() }
    }

    pub fn measure(&self, text: &str, font: Font) -> f32 {
        if let Some(&w) = self.widths.borrow().get(&(font, text.to_string())) {
            return w;
        }
        let mut m = DWRITE_TEXT_METRICS::default();
        if let Some(layout) = self.layout(text, font, 10000., 100.) {
            unsafe { _ = layout.GetMetrics(&mut m) }
        }
        let mut widths = self.widths.borrow_mut();
        if widths.len() > 4000 {
            widths.clear();
        }
        widths.insert((font, text.to_string()), m.widthIncludingTrailingWhitespace);
        m.widthIncludingTrailingWhitespace
    }

    /// The real moon, lit as it is at this place of its round (0 new, a half full), drawn sharp at any size.
    pub fn moon(&self, at: Dot, radius: f32, round: f64) {
        let side = ((radius * 2. * self.scale()).ceil() as u32).clamp(8, 512);
        let key = (side, (round.rem_euclid(1.) * 720.) as u32);
        let known = self.moons.borrow().get(&key).cloned();
        let bitmap = match known {
            Some(b) => b,
            None => {
                let Some(b) = self.bitmap(&crate::bar::moon_picture(side as usize, key.1 as f64 / 720.)) else { return };
                let mut moons = self.moons.borrow_mut();
                if moons.len() > 96 { moons.clear() }
                moons.insert(key, b.clone());
                b
            }
        };
        self.image(&bitmap, rect(at.x - radius, at.y - radius, at.x + radius, at.y + radius), 1.);
    }

    /// The sun (`kind` 0) or a meteor (1), drawn like the moon and kept the same way.
    pub fn sky(&self, at: Dot, radius: f32, kind: u32) {
        let side = ((radius * 2. * self.scale()).ceil() as u32).clamp(8, 512);
        let key = (side, 10_000 + kind);
        let known = self.moons.borrow().get(&key).cloned();
        let bitmap = match known {
            Some(b) => b,
            None => {
                let Some(b) = self.bitmap(&crate::bar::sky_picture(side as usize, kind)) else { return };
                self.moons.borrow_mut().insert(key, b.clone());
                b
            }
        };
        self.image(&bitmap, rect(at.x - radius, at.y - radius, at.x + radius, at.y + radius), 1.);
    }

    pub fn bitmap(&self, p: &Picture) -> Option<ID2D1Bitmap> {
        let target = self.target.borrow();
        let t = target.as_ref()?;
        if p.pixels.is_empty() {
            return None;
        }
        let about = D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96., dpiY: 96. };
        unsafe { t.CreateBitmap(D2D_SIZE_U { width: p.width as u32, height: p.height as u32 }, Some(p.pixels.as_ptr() as *const _), p.width as u32 * 4, &about).ok() }
    }
}

/// The tags a file or folder can carry. They are kept by Kept and show only in Kept.
pub const TAGS: [(&str, u32); 7] = [("Red", 0xE5484D), ("Orange", 0xF08C2E), ("Yellow", 0xE9B824), ("Green", 0x46A758), ("Blue", 0x3E8BF0), ("Purple", 0x9A63D9), ("Grey", 0x8B8D98)];
