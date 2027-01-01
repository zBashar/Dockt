//! The look: colours, sizes, fonts and drawing. Shared with Kept, so a look means the same in both.
use crate::ruler;
use crate::base::*;

use crate::kit::Shape;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Mutex;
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

#[path = "look/stage.rs"]
mod stage;
pub use stage::{Lies, Moment, Piece, Stand};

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
    if look.contrast { look.base } else { rgb(look.kit.ground, 1.) }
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
    for (i, crate::kit::Style { name, .. }) in crate::kit::STYLES.iter().enumerate() {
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

/// The numbers of the kit's liquid glass, dark and light: always the same two, whatever else is chosen.
fn water(dark: bool) -> &'static crate::kit::Tints {
    static MADE: std::sync::OnceLock<[crate::kit::Tints; 2]> = std::sync::OnceLock::new();
    &MADE.get_or_init(|| [false, true].map(|dark| crate::kit::tints(&crate::kit::Own { look: "Liquid Glass".into(), dark: Some(dark), ..Default::default() }, dark, (0x005FB8, 0x60CDFF), true)))[dark as usize]
}

/// A pane that was made: how big, how round, light or dark, where on the ground and which ground.
type Made = (usize, usize, u32, bool, i32, i32, u64);

/// A part of the screen, taken and made soft for what will lie over it.
struct Taken {
    at: RECT,
    by: f32,
    light: f32,
    along: Vec<f32>,
    picture: Picture,
    seen: Option<Seen>,
    panes: Vec<(Made, Picture)>,
    raw: Vec<u8>,
}

/// Takes a picture of a part of the screen. Knows nothing of any window, so that it can be done beside the drawing.
fn take(at: RECT, scale: f32, own: usize, drops: bool, far: Option<f32>, kept: Option<Vec<u8>>, first: &[Made]) -> Option<Taken> {
    use crate::glass::{smaller, smear};
    let (w, h) = (at.right - at.left, at.bottom - at.top);
    if w <= 0 || h <= 0 || w > 8000 || h > 4000 {
        return None;
    }
    let mut raw = match kept {
        Some(kept) => kept,
        None => grab(at)?,
    };
    let (w, h) = (w as usize, h as usize);
    if own > 0 && own * 2 <= h {
        let row = w * 4;
        for y in 0..own {
            raw.copy_within((2 * own - 1 - y) * row..(2 * own - y) * row, y * row);
        }
    }
    let soften = |pixels: &mut [u8], w: usize, h: usize, reach: usize, times: usize| {
        for _ in 0..times {
            smear(pixels, w, h, reach, false);
            smear(pixels, w, h, reach, true);
        }
    };
    // A big panel blurs more than a small one, as glass does that lies further from what is behind: a bright window
    // behind it becomes a soft glow, not a block with edges. All of it is blurred at a part of its size and stretched
    // again when drawn: the same to the eye, and many times quicker.
    let big = h as f32 / scale > 260.;
    let half = smaller(&raw, w, h, 2);
    let (hw, hh) = ((w / 2).max(1), (h / 2).max(1));
    let (by, mut soft, sw, sh) = if big { (4usize, smaller(&half, hw, hh, 2), (hw / 2).max(1), (hh / 2).max(1)) } else { (2, half.clone(), hw, hh) };
    let mut seen = None;
    if drops {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let reach = (if big { crate::lens::SOFT } else { crate::lens::SOFT * 0.7 } * scale / by as f32).round().max(1.) as usize;
        soften(&mut soft, sw, sh, reach, 2);
        // Only so soft that the bent rim reads as thick glass and not as letters. A big part is kept at half its size:
        // at the rim that cannot be told.
        let (near, mut edge, ew, eh) = if w * h > 300_000 { (2., half, hw, hh) } else { (1., raw.clone(), w, h) };
        soften(&mut edge, ew, eh, (crate::lens::EDGE * scale / near).round().max(1.) as usize, 2);
        seen = Some(Seen {
            // Odd, and far from the numbers of the desktop's pictures.
            id: (1 << 40) + NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            sharp: std::sync::Arc::new(Picture { key: String::new(), width: ew as i32, height: eh as i32, pixels: edge }),
            soft: std::sync::Arc::new(Picture { key: String::new(), width: sw as i32, height: sh as i32, pixels: soft.clone() }),
            by: ((near, near), (by as f32, by as f32)),
        });
    } else {
        // Someone may have said themselves how far it is blurred.
        match far {
            Some(far) if far < 1. => {}
            Some(far) => soften(&mut soft, sw, sh, ((far * 0.45 * scale) as usize / by).max(1), 3),
            None => soften(&mut soft, sw, sh, ((if big { 16. } else { 7. } * scale) as usize / by).max(2), if big { 3 } else { 2 }),
        }
    }
    let bright = |p: &[u8]| (p[2] as u64 * 3 + p[1] as u64 * 6 + p[0] as u64) / 10;
    let mean = |(sum, n): (u64, u64)| sum as f32 / n.max(1) as f32 / 255.;
    let light = mean(soft.chunks_exact(4).step_by(23).fold((0, 0), |m, p| (m.0 + bright(p), m.1 + 1)));
    let along = (0..64usize).map(|c| {
        let from = c * sw / 64;
        let to = ((c + 1) * sw / 64).max(from + 1).min(sw);
        let mut all = (0, 0);
        for y in (0..sh).step_by(5) {
            for x in (from..to).step_by(3) {
                all = (all.0 + bright(&soft[(y * sw + x) * 4..]), all.1 + 1);
            }
        }
        mean(all)
    }).collect();
    let panes = seen.as_ref().map_or_else(Vec::new, |seen| first.iter().map(|key| {
        let key: Made = (key.0, key.1, key.2, key.3, key.4, key.5, seen.id);
        (key, poured(&key, seen, scale))
    }).collect());
    Some(Taken { at, by: by as f32, light, along, picture: Picture { key: String::new(), width: sw as i32, height: sh as i32, pixels: soft }, seen, panes, raw })
}

/// The points of the screen in this box, as they are right now.
fn grab(at: RECT) -> Option<Vec<u8>> {
    use windows::Win32::Graphics::Gdi::*;
    let (w, h) = (at.right - at.left, at.bottom - at.top);
    let mut made = None;
    unsafe {
        let screen = GetDC(None);
        let memory = CreateCompatibleDC(Some(screen));
        let about = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        if let Ok(bitmap) = CreateDIBSection(Some(memory), &about, DIB_RGB_COLORS, &mut bits, None, 0)
            && !bits.is_null()
        {
            let old = SelectObject(memory, bitmap.into());
            if BitBlt(memory, 0, 0, w, h, Some(screen), at.left, at.top, SRCCOPY).is_ok() {
                _ = GdiFlush();
                let mut pixels = std::slice::from_raw_parts(bits as *const u8, w as usize * h as usize * 4).to_vec();
                for p in pixels.chunks_exact_mut(4) {
                    p[3] = 255;
                }
                made = Some(pixels);
            }
            SelectObject(memory, old);
            _ = DeleteObject(bitmap.into());
        }
        _ = DeleteDC(memory);
        ReleaseDC(None, screen);
    }
    made
}

/// The pane of liquid glass that belongs to this key, over what was seen.
fn poured(key: &Made, seen: &Seen, scale: f32) -> Picture {
    use crate::liquid::*;
    let ground = |p: &'_ Picture, by| -> (usize, usize, (f32, f32)) { (p.width as usize, p.height as usize, by) };
    let ((ew, eh, eb), (sw, sh, sb)) = (ground(&seen.sharp, seen.by.0), ground(&seen.soft, seen.by.1));
    let under = Under {
        sharp: Ground { pixels: &seen.sharp.pixels, wide: ew, tall: eh, by: eb },
        soft: Ground { pixels: &seen.soft.pixels, wide: sw, tall: sh, by: sb },
        at: (key.4 as f32, key.5 as f32),
    };
    Picture { key: String::new(), width: key.0 as i32, height: key.1 as i32, pixels: pane(&under, key.0, key.1, key.2 as f32 / 4., scale, water(key.3)) }
}

/// How a sign stands: turned (in rounds) about a point above or below its middle, how large, and moved, both counted in
/// its own size.
#[derive(Clone, Copy, PartialEq)]
pub struct Pose {
    pub turn: f32,
    pub about: f32,
    pub size: f32,
    pub x: f32,
    pub y: f32,
}
pub const REST: Pose = Pose { turn: 0., about: 0., size: 1., x: 0., y: 0. };

/// What a sign does under the mouse, `k` of the way (0 to 1): each in the way of the thing it shows. It is a place on a
/// path and not a film, so it can turn round at any moment, and it ends in a calm pose.
pub fn pose(glyph: u16, k: f32) -> Pose {
    let tau = std::f32::consts::TAU;
    // A swing that dies away: nothing at both ends.
    let swing = |rounds: f32| (k * tau * rounds).sin() * (1. - k);
    let by = |x: f32, y: f32| Pose { x: x * k, y: y * k, ..REST };
    match glyph {
        // The gear turns, a tooth and a half on.
        0xE713 | 0xE90F | 0xF8B0 => Pose { turn: k * 0.25, ..REST },
        // What goes round goes round.
        0xE72C | 0xE895 | 0xE777 | 0xE117 | 0xE8B1 | 0xE8EE => Pose { turn: k * 0.5, ..REST },
        // The bell swings from its top.
        0xEA8F | 0xE7ED | 0xEDAC | 0xE7E7 => Pose { turn: swing(1.5) * 0.07, about: -0.45, size: 1. + 0.06 * k, ..REST },
        // The sun warms: a slow turn, a little larger.
        0xE706 | 0xE793 | 0xEC8A | 0xE945 => Pose { turn: k * 0.125, size: 1. + 0.12 * k, ..REST },
        // The moon rocks back.
        0xE708 | 0xEC46 | 0xF0CE => Pose { turn: -0.05 * k, size: 1. + 0.06 * k, ..REST },
        // The glass goes looking about.
        0xE721 | 0xE71E | 0xE8A3 => Pose { x: swing(1.) * 0.16, y: -(1. - (k * tau).cos()) * 0.05, size: 1. + 0.08 * k, ..REST },
        // The hand of the clock, and the stopwatch, tick on.
        0xE823 | 0xE916 | 0xE81C | 0xE917 => Pose { turn: swing(2.) * 0.035, about: 0.3, size: 1. + 0.05 * k, ..REST },
        // Sound comes out of the loudspeaker; the note bounces.
        0xE767 | 0xE74F | 0xE992..=0xE995 | 0xE7F5 | 0xE7F6 => Pose { size: 1. + 0.1 * k + swing(2.) * 0.07, ..REST },
        0xE8D6 | 0xEC4F => Pose { y: -(swing(1.).max(0.)) * 0.18, turn: swing(1.) * 0.02, ..REST },
        // Arrows go the way they point.
        0xE76C | 0xE72A | 0xE893 | 0xE974 => by(0.14, 0.),
        0xE76B | 0xE72B | 0xE892 | 0xE973 => by(-0.14, 0.),
        0xE70D | 0xE74B | 0xE896 => by(0., 0.13),
        0xE70E | 0xE74A | 0xE898 | 0xE718 => by(0., -0.13),
        0xE8A7 | 0xE8AD => by(0.08, -0.08),
        // The cross and the plus turn a quarter.
        0xE711 | 0xE8BB | 0xE710 => Pose { turn: k * 0.25, size: 1. + 0.06 * k, ..REST },
        // The lock and the bin shake a little, the cup of tea tips.
        0xE72E | 0xE785 | 0xE74D => Pose { turn: swing(2.) * 0.035, about: 0.35, size: 1. + 0.05 * k, ..REST },
        0xEB51 | 0xEC32 => Pose { turn: swing(1.) * 0.045, about: 0.3, size: 1. + 0.08 * k, ..REST },
        // The cloud drifts.
        0xE753 => Pose { x: swing(1.) * 0.12, ..REST },
        // The switch of the PC, play and all others come a little nearer.
        _ => Pose { size: 1. + 0.1 * k, y: -0.02 * k, ..REST },
    }
}

/// The timer with which a window draws the answer of what the mouse is on.
pub const WARM: usize = 77;

/// A thing under the mouse, or one the mouse has just left: how far it is on its way, 0 to 1, evenly in time; the
/// ground it had when it was lit and the one it has at rest; and whether that ground is drawn in this picture already.
struct Warm {
    at: Rect,
    hot: bool,
    much: f32,
    lit: Option<(Rect, Color, f32)>,
    rest: Option<Color>,
    drawn: bool,
}

fn near(a: Rect, b: Rect) -> bool {
    (a.l - b.l).abs() + (a.t - b.t).abs() + (a.r - b.r).abs() + (a.b - b.b).abs() < 10.
}

/// The knob of a slider while it moves: where its tail is, how fast that goes, how much it is pressed, and since when.
#[derive(Clone, Copy)]
struct Knob {
    tail: f32,
    speed: f32,
    press: f32,
    seen: u64,
}

pub fn tint(t: crate::kit::Tint) -> Color {
    rgb(t.rgb, t.a)
}

pub fn mix(a: Color, b: Color, much: f32) -> Color {
    let m = |x: f32, y: f32| x + (y - x) * much;
    Color { r: m(a.r, b.r), g: m(a.g, b.g), b: m(a.b, b.b), a: m(a.a, b.a) }
}

/// How much faster than its base someone made this style move: 1 for each of the eight.
pub fn pace(style: &crate::kit::Style) -> f32 {
    crate::kit::STYLES.iter().find(|s| s.shape == style.shape).map_or(1., |s| s.motion.open as f32 / style.motion.open.max(1) as f32).clamp(0.4, 2.5)
}

/// What someone chose: the style in the words of the kit, and what is Dockt's own beside it.
#[derive(Clone, PartialEq, Debug)]
pub struct Theme {
    pub own: crate::kit::Own,
    /// Empty: the font of Windows.
    pub font: String,
    /// 1 is the size Windows uses.
    pub text: f32,
    /// 0 tight, 1 normal, 2 roomy.
    pub room: usize,
}
impl Default for Theme {
    fn default() -> Self {
        Theme { own: Default::default(), font: String::new(), text: 1., room: 1 }
    }
}
impl Theme {
    pub fn shape(&self) -> Shape {
        self.own.style().shape
    }
    /// The two styles without any round corner.
    pub fn square(&self) -> bool {
        matches!(self.shape(), Shape::Linux | Shape::Kashkool)
    }
}

#[derive(Clone, Copy)]
pub struct Look {
    pub dark: bool,
    pub contrast: bool,
    /// The grounds show what is behind them.
    pub glass: bool,
    /// What the window is cleared with before anything is drawn. See-through on glass.
    pub clear: Color,
    pub shape: Shape,
    pub mac: bool,
    /// What the grounds are made of, as the kit counts it: 1 solid, 3 the glass of Windows 7, 4 frosted, 5 clear, 8 liquid.
    pub back: usize,
    /// No round corners.
    pub square: bool,
    pub base: Color,
    pub panel_line: Color,
    pub text: Color,
    pub dim: Color,
    pub faint: Color,
    pub hover: Color,
    pub press: Color,
    /// A light on what is pointed at or pulled: the words on it stay as they are.
    pub selected: Color,
    pub selected_hover: Color,
    /// The one line that is chosen in a list, and the words on it.
    pub chosen: Color,
    pub on_chosen: Color,
    /// The style's colour for buttons and switches, the words on it, the line that holds it where it would vanish, and
    /// the same colour for words and thin signs.
    pub accent: Color,
    pub on_accent: Color,
    pub accent_edge: Color,
    pub accent_text: Color,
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
    /// How thick someone wants the line around a panel.
    pub thick: Option<f32>,
    /// The colour beside the accent, and the light of the accent along the rim of a panel.
    pub second: Color,
    pub glow: f32,
    pub panel_radius: f32,
    /// Every number of the kit for this style, for whoever draws its material.
    pub kit: crate::kit::Tints,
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

pub fn registry(key: PCWSTR, name: PCWSTR, otherwise: u32) -> u32 {
    let (mut value, mut size) = (0u32, 4u32);
    let got = unsafe { RegGetValueW(HKEY_CURRENT_USER, key, name, RRF_RT_REG_DWORD, None, Some(&mut value as *mut _ as *mut _), Some(&mut size)) };
    if got == ERROR_SUCCESS { value } else { otherwise }
}

fn system(index: SYS_COLOR_INDEX) -> Color {
    let c = unsafe { GetSysColor(index) };
    rgb((c & 255) << 16 | (c & 0xFF00) | (c >> 16 & 255), 1.)
}

fn windows_accent(dark: bool) -> u32 {
    // Windows keeps the accent colour in eight shades. Its own apps use a lighter one on dark and a darker one on light.
    let mut shades = [0u8; 32];
    let mut size = 32u32;
    let key = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Accent");
    let got = unsafe { RegGetValueW(HKEY_CURRENT_USER, key, w!("AccentPalette"), RRF_RT_REG_BINARY, None, Some(shades.as_mut_ptr() as *mut _), Some(&mut size)) };
    if got != ERROR_SUCCESS || size != 32 {
        return if dark { 0x60CDFF } else { 0x005FB8 };
    }
    let c = &shades[if dark { 4 } else { 16 }..];
    (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32
}

/// How far Kashkool's hard shadow lies off its sheet.
fn hard(r: Rect) -> f32 {
    if r.h() < 64. { 3. } else { 5. }
}

/// The colours of a style as the little picture of it wants them: its glass is always shown as glass.
pub fn tints_of(own: &crate::kit::Own) -> crate::kit::Tints {
    let dark = registry(w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"), w!("AppsUseLightTheme"), 1) == 0;
    crate::kit::tints(own, dark, (windows_accent(false), windows_accent(true)), true)
}

impl Look {
    /// The line around a ground, for the styles that are held together by one.
    pub fn outline(&self) -> Color {
        if self.shape == Shape::Linux { self.accent_edge } else { self.panel_line }
    }
    pub fn edge(&self) -> f32 {
        self.thick.unwrap_or(if self.square { 2. } else { 1. })
    }

    pub fn read(theme: &Theme) -> Look {
        let themes = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
        let mut high = HIGHCONTRASTW { cbSize: size_of::<HIGHCONTRASTW>() as u32, ..Default::default() };
        let asked = unsafe { SystemParametersInfoW(SPI_GETHIGHCONTRAST, high.cbSize, Some(&mut high as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) }.is_ok();
        let contrast = asked && high.dwFlags.contains(HCF_HIGHCONTRASTON);
        let windows_dark = registry(themes, w!("AppsUseLightTheme"), 1) == 0;
        let transparent = registry(themes, w!("EnableTransparency"), 1) != 0;
        let kit = crate::kit::tints(&theme.own, windows_dark, (windows_accent(false), windows_accent(true)), transparent && !contrast);
        let (dark, glass, shape) = (kit.dark, kit.glass, kit.shape);
        let accent = rgb(kit.accent, 1.);
        // Where what is chosen is one solid colour, a hovered thing gets only a breath of it.
        let light = |t: crate::kit::Tint, much: f32| if t.a > 0.9 { alpha(accent, much) } else { tint(t) };
        let mut look = Look {
            dark,
            contrast,
            glass,
            clear: if glass { rgb(0, 0.) } else { rgb(kit.base, 1.) },
            shape,
            mac: shape == Shape::Mac,
            back: if glass { kit.back } else { 1 },
            square: theme.square(),
            base: rgb(kit.base, 1.),
            panel_line: tint(kit.panel_line),
            text: tint(kit.text),
            dim: tint(kit.dim),
            faint: tint(kit.faint),
            hover: tint(kit.hover),
            press: tint(kit.press),
            line: tint(kit.line),
            field: tint(kit.field),
            field_line: tint(kit.field_line),
            scrim: tint(kit.scrim),
            card: tint(kit.card),
            danger: rgb(kit.danger, 1.),
            warn: rgb(kit.warn, 1.),
            accent,
            on_accent: rgb(kit.on_accent, 1.),
            accent_edge: rgb(kit.accent_edge, 1.),
            accent_text: rgb(kit.accent_text, 1.),
            selected: light(kit.selected, if dark { 0.26 } else { 0.2 }),
            selected_hover: light(kit.selected_hover, if dark { 0.34 } else { 0.28 }),
            chosen: tint(kit.selected),
            on_chosen: rgb(kit.on_selected, 1.),
            row: [26., 32., 38.][theme.room.min(2)] + (theme.text - 1.).max(0.) * 14.,
            place: [28., 32., 37.][theme.room.min(2)] + (theme.text - 1.).max(0.) * 14.,
            radius: kit.radius,
            thick: theme.own.worn().and_then(|m| m.line),
            second: rgb(kit.second, 1.),
            glow: if contrast { 0. } else { kit.glow },
            panel_radius: kit.panel_radius,
            kit,
        };
        if contrast {
            let (back, front) = (system(COLOR_WINDOW), system(COLOR_WINDOWTEXT));
            for c in [&mut look.base, &mut look.field, &mut look.card] {
                *c = back;
            }
            for c in [&mut look.text, &mut look.dim, &mut look.panel_line, &mut look.field_line, &mut look.line, &mut look.danger, &mut look.warn] {
                *c = front;
            }
            look.faint = system(COLOR_GRAYTEXT);
            look.accent = system(COLOR_HIGHLIGHT);
            look.on_accent = system(COLOR_HIGHLIGHTTEXT);
            (look.accent_edge, look.accent_text, look.chosen, look.on_chosen) = (front, front, look.accent, look.on_accent);
            look.hover = alpha(look.accent, 0.25);
            look.press = alpha(look.accent, 0.4);
            look.selected = alpha(look.accent, 0.45);
            look.selected_hover = alpha(look.accent, 0.6);
        }
        look
    }

    /// Whether a window with this ground shows what is really behind it, and so takes a picture of that first.
    pub fn sees(&self) -> bool {
        matches!(self.back, 3 | 4 | DROP)
    }

    /// The quiet ground under a group of things. Liquid glass has none: what belongs together lies on the one sheet of
    /// glass and is told apart by the room around it, as on a printed page.
    pub fn plate(&self) -> Color {
        match self.shape {
            Shape::Liquid | Shape::Linux | Shape::Kashkool => alpha(self.text, 0.),
            Shape::Clear => alpha(self.text, 0.08),
            // On Aero's tinted glass a row is a lighter pane of the same glass.
            Shape::Aero if self.kit.page.a > 0. => rgb(0xFFFFFF, if self.dark { 0.09 } else { 0.5 }),
            _ => alpha(self.text, self.text.a * 0.06),
        }
    }

    /// Where nothing behind the window can be seen, the same style stands on its solid ground.
    pub fn solid(&mut self) {
        if self.glass {
            (self.glass, self.back, self.clear) = (false, 1, self.base);
        }
    }

    /// For the notch and all that pours out of it: a pill in every style but the two that are square on purpose.
    pub fn floating(self) -> Look {
        Look { panel_radius: crate::rules::PANEL, ..self }
    }

    /// The corner a panel, a bar or a piece has in this style, where the kit's own panel would have `round`.
    pub fn corner(&self, round: f32, high: f32) -> f32 {
        if self.square { 0. } else { (round * self.panel_radius / crate::rules::PANEL).min(high / 2.) }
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
    pub const CHEVRON_LEFT: u16 = 0xE76B;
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
    /// How large and how clear the finished picture is shown: Windows itself moves these, see `carry`.
    sized: IDCompositionScaleTransform,
    clear: IDCompositionEffectGroup,
    /// What holds the picture of the window and, while there is one, the stage over it.
    root: IDCompositionVisual,
    stage: RefCell<Option<stage::Stage>>,
}

/// A finished picture on its way in or out, moved by Windows' own compositor and not drawn anew for it.
#[derive(Clone, Copy)]
struct Carried {
    /// What the way belongs to: when the window came and when it went. A new pair is a new way.
    key: (u64, u64),
    /// From and to: size and clearness. When it began, and how long it takes.
    from: (f32, f32),
    to: (f32, f32),
    began: std::time::Instant,
    long: f32,
}

impl Carried {
    /// Where it stands now, by the same curves the compositor has.
    fn now(&self) -> (f32, f32) {
        let u = (self.began.elapsed().as_secs_f32() / self.long).clamp(0., 1.);
        if self.key.1 == 0 {
            let part = |u: f32| 1. - (1. - u).powi(3);
            (self.from.0 + (self.to.0 - self.from.0) * part(u), self.from.1 + (self.to.1 - self.from.1) * part((u / CLEARS).min(1.)))
        } else {
            (self.from.0 + (self.to.0 - self.from.0) * u * u, self.from.1 + (self.to.1 - self.from.1) * u * u)
        }
    }
}

/// A surface is fully clear after this part of its way in: its growing is seen, and not only a fade.
const CLEARS: f32 = 0.5;

enum Surface {
    None,
    Composed(Composed),
    Plain(ID2D1HwndRenderTarget),
}

thread_local! {
    /// What was on a part of the screen before the notch opened over it.
    static ASIDE: RefCell<Option<(RECT, Vec<u8>)>> = const { RefCell::new(None) };
}

/// A picture could not be drawn because the window was busy with itself: it is asked for again in a moment.
pub fn later(window: HWND) {
    unsafe extern "system" fn again(window: HWND, _: u32, id: usize, _: u32) {
        unsafe {
            _ = KillTimer(Some(window), id);
            _ = InvalidateRect(Some(window), None, false);
        }
    }
    unsafe { SetTimer(Some(window), 0x70BF, 15, Some(again)) };
}

/// Hands a way to the compositor: the same curves as `Carried::now`, which it then follows by itself.
fn set_off(c: &Composed, way: &Carried, at: (f32, f32)) -> Result<()> {
    unsafe {
        let device = &c._keep.0;
        let long = way.long as f64;
        let run = |from: f32, to: f32, part: f64| -> Result<IDCompositionAnimation> {
            let (a, far, t) = (device.CreateAnimation()?, to - from, (long * part) as f32);
            if way.key.1 == 0 {
                a.AddCubic(0., from, 3. * far / t, -3. * far / (t * t), far / (t * t * t))?;
            } else {
                a.AddCubic(0., from, 0., far / (t * t), 0.)?;
            }
            a.End(long * part, to)?;
            Ok(a)
        };
        c.sized.SetCenterX2(at.0)?;
        c.sized.SetCenterY2(at.1)?;
        let size = run(way.from.0, way.to.0, 1.)?;
        c.sized.SetScaleX(&size)?;
        c.sized.SetScaleY(&size)?;
        c.clear.SetOpacity(&run(way.from.1, way.to.1, if way.key.1 == 0 { CLEARS as f64 } else { 1. })?)?;
        device.Commit()
    }
}

/// How the pictures of a window went: how many, how long drawing and handing over took together and at most, in
/// thousandths of a millisecond.
type Went = (isize, u64, u64, u64, u64, u64);
static WENT: Mutex<Vec<Went>> = Mutex::new(Vec::new());
/// The same for taking what is behind a window before it opens: how many, together, at most.
static SNAPS: Mutex<(u64, u64, u64)> = Mutex::new((0, 0, 0));

fn note(window: HWND, drawing: u64, handing: u64) {
    crate::pace::step(drawing, || format!("draw {}", crate::tasks::class_of(window)));
    crate::pace::step(handing, || format!("hand over {}", crate::tasks::class_of(window)));
    let mut all = WENT.lock().unwrap_or_else(|e| e.into_inner());
    let at = all.iter().position(|w| w.0 == window.0 as isize).unwrap_or_else(|| {
        all.push((window.0 as isize, 0, 0, 0, 0, 0));
        all.len() - 1
    });
    let w = &mut all[at];
    *w = (w.0, w.1 + 1, w.2 + drawing, w.3.max(drawing), w.4 + handing, w.5.max(handing));
}

/// A line for each window, for the tests, and it begins anew.
pub fn drawn() -> String {
    let mut lines = String::new();
    for w in WENT.lock().unwrap_or_else(|e| e.into_inner()).drain(..) {
        let mut name = [0u16; 64];
        let n = unsafe { GetClassNameW(HWND(w.0 as _), &mut name) }.max(0) as usize;
        let ms = |v: u64| v as f64 / 1000.;
        lines += &format!("{} pictures {} drawing {:.2} longest {:.2} handing over {:.2} longest {:.2}\r\n", String::from_utf16_lossy(&name[..n]), w.1, ms(w.2) / w.1 as f64, ms(w.3), ms(w.4) / w.1 as f64, ms(w.5));
    }
    let s = std::mem::take(&mut *SNAPS.lock().unwrap_or_else(|e| e.into_inner()));
    if s.0 > 0 {
        lines += &format!("behind {} taking {:.2} longest {:.2}\r\n", s.0, s.1 as f64 / s.0 as f64 / 1000., s.2 as f64 / 1000.);
    }
    lines
}

/// The screen this window lies on.
fn screen_of(window: HWND) -> RECT {
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromWindow};
    let mut about = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe { _ = GetMonitorInfoW(MonitorFromWindow(window, MONITOR_DEFAULTTOPRIMARY), &mut about) };
    about.rcMonitor
}

/// A picture of its own that is being drawn: see `Canvas::set_aside`.
pub struct Aside {
    made: ID2D1BitmapRenderTarget,
    main: ID2D1RenderTarget,
    was: (f32, f32),
    r: Rect,
}

/// What tells one laid out line from another: the text, its letters, how wide and tall, and how it stands.
type Line = (String, Font, u32, u32, u8);

pub struct Canvas {
    carried: Cell<Option<Carried>>,
    /// The way that begins with the picture that is being drawn, and the point it grows out of, in points of the screen.
    carries: Cell<Option<(Carried, (f32, f32))>>,
    /// This picture is moved by the compositor: it is drawn whole and at its full size.
    whole: Cell<bool>,
    begun: Cell<Option<std::time::Instant>>,
    window: HWND,
    dpi: Cell<f32>,
    composed: Cell<bool>,
    factory: ID2D1Factory1,
    write: IDWriteFactory,
    fonts: RefCell<Vec<IDWriteTextFormat>>,
    icon_font: String,
    icons: RefCell<HashMap<i32, IDWriteTextFormat>>,
    widths: RefCell<HashMap<(Font, String), f32>>,
    /// The lines of text as they were laid out for the last pictures: what only moves is not laid out again. With the
    /// number of the picture each was last used for.
    /// What was written in this picture and where, while somebody asks what is in the window (`speak`).
    heard: Rc<RefCell<Vec<(Rect, String)>>>,
    lines: Rc<RefCell<HashMap<Line, (IDWriteTextLayout, u32)>>>,
    picture_no: Cell<u32>,
    /// Things drawn once and only moved and faded for as long as everything moves; and where the one that is being
    /// drawn begins.
    asides: Rc<RefCell<HashMap<usize, (ID2D1Bitmap, Rect)>>>,
    away: Cell<(f32, f32)>,
    /// The moons already made for this window, by their size and how far the moon is on its round.
    moons: Rc<RefCell<HashMap<(u32, u32), ID2D1Bitmap>>>,
    /// The letters the fonts were last made for: making them again asks Windows for its whole list of fonts.
    fonts_for: RefCell<Option<(String, u32)>>,
    surface: Rc<RefCell<Surface>>,
    target: Rc<RefCell<Option<ID2D1RenderTarget>>>,
    brush: Rc<RefCell<Option<ID2D1SolidColorBrush>>>,
    /// The screen driver restarted: every bitmap is worth nothing.
    pub lost: Rc<Cell<bool>>,
    /// Arabic: everything is drawn mirrored, in a window this wide.
    rtl: Cell<bool>,
    wide: Cell<f32>,
    veiled: Cell<bool>,
    /// Everything is drawn this far from its place: an OLED screen is spared by moving still things a little.
    nudge: Cell<(f32, f32)>,
    /// How big everything is drawn, and around which point: a pane that comes or goes grows out of where it comes from.
    grown: Cell<(f32, f32, f32)>,
    /// The same for a part of the picture: see `squeeze`.
    squeezed: Cell<(f32, f32, f32)>,
    from_x: Cell<Option<f32>>,
    /// How much of what is drawn right now is there, and how far below its place it still is: for parts that arrive.
    arriving: Cell<(f32, f32)>,
    /// How much smaller than the screen's scale all is drawn, for a window that has less room than it wants.
    fit: Cell<f32>,
    /// The blurred picture of the desktop as a bitmap of this window, and which one it is.
    wall: Rc<RefCell<Option<(u64, ID2D1Bitmap)>>>,
    /// What really was on the screen where the window is, taken just before it showed: for glass over open windows.
    behind: Rc<RefCell<Option<ID2D1Bitmap>>>,
    /// A picture that is being taken beside the drawing, and since when.
    coming: RefCell<Option<(std::sync::mpsc::Receiver<Taken>, u64)>>,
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
    /// The notch, or something that pours out of it: as round as `Look::floating` says.
    pub floats: Cell<bool>,
    /// How light it is along its width.
    behind_along: RefCell<Vec<f32>>,
    /// Liquid glass: whether this window draws it, what it saw behind itself, and the panes made of that.
    pub drops: Cell<bool>,
    /// What the mouse is on and what it was on a moment ago, each on its way in or out; when that last moved; the small
    /// grounds of the picture before and of this one; and whether the window lights its things by itself.
    warm: RefCell<Vec<Warm>>,
    warm_at: Cell<u64>,
    grounds: RefCell<(Vec<(Rect, Color)>, Vec<(Rect, Color)>)>,
    pub own_light: Cell<bool>,
    /// The style this canvas draws in: it says how round things are.
    shape_now: Cell<Shape>,
    /// The style as it is worn, also one that someone made, and how far that one blurs.
    style_now: Cell<&'static crate::kit::Style>,
    /// Whether someone wants a shadow under this window, and the grounds of this picture it lies under.
    shaded: Cell<bool>,
    lying: RefCell<Vec<(Rect, f32)>>,
    far: Cell<Option<f32>>,
    grain: Rc<RefCell<Option<(u32, ID2D1Bitmap)>>>,
    /// When it was looked up whether another window lies beneath, and whether one does.
    on_window: Cell<(u64, bool)>,
    seen: Rc<RefCell<Option<Seen>>>,
    panes: Rc<RefCell<Vec<(Made, ID2D1Bitmap)>>>,
    shapes: Rc<RefCell<HashMap<(u32, u32, u32), ID2D1PathGeometry>>>,
    knobs: Rc<RefCell<HashMap<(i32, i32, i32), Knob>>>,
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

/// The one Direct2D of a thread, and its one device: each holds its own store of drawn letters and pictures, so one for
/// every window would keep the same things many times over.
fn shared_factory() -> Result<ID2D1Factory1> {
    thread_local! {
        static ONE: RefCell<Option<ID2D1Factory1>> = const { RefCell::new(None) };
    }
    if let Some(f) = ONE.with(|o| o.borrow().clone()) {
        return Ok(f);
    }
    let made: ID2D1Factory1 = unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)? };
    ONE.with(|o| *o.borrow_mut() = Some(made.clone()));
    Ok(made)
}

/// What empties a hidden window: its handle, since when it is hidden, and the way to do it.
type Known = (isize, u64, Box<dyn Fn() -> bool>);

thread_local! {
    static DEVICE: RefCell<Option<(ID3D11Device, ID2D1Device)>> = const { RefCell::new(None) };
    static KNOWN: RefCell<Vec<Known>> = const { RefCell::new(Vec::new()) };
}

/// The device that is being made since the program began.
static EARLY: std::sync::Mutex<Option<std::thread::JoinHandle<Option<ID3D11Device>>>> = std::sync::Mutex::new(None);

fn device() -> Option<ID3D11Device> {
    let mut d3d: Option<ID3D11Device> = None;
    for kind in [D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP] {
        if unsafe { D3D11CreateDevice(None, kind, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d3d), None, None) }.is_ok() {
            break;
        }
    }
    d3d
}

/// Right after a sign-in the graphics driver and the list of fonts come from a cold disk. Both are asked for at once,
/// beside the rest of the start; the first window then takes the device that is made here.
pub fn early() {
    *EARLY.lock().unwrap_or_else(|e| e.into_inner()) = Some(std::thread::spawn(|| {
        let made = device();
        crate::began::step("(device)");
        made
    }));
    std::thread::spawn(|| {
        if let Ok(write) = unsafe { DWriteCreateFactory::<IDWriteFactory>(DWRITE_FACTORY_TYPE_SHARED) } {
            _ = installed(&write, &["Segoe Fluent Icons"]);
        }
        crate::began::step("(fonts)");
    });
}

/// One device for all the windows of a thread. One that the graphics card took away is made anew.
fn shared_device(factory: &ID2D1Factory1) -> Result<(ID3D11Device, ID2D1Device)> {
    unsafe {
        if let Some(d) = DEVICE.with(|d| d.borrow().clone()).filter(|d| d.0.GetDeviceRemovedReason().is_ok()) {
            return Ok(d);
        }
        let early = EARLY.lock().unwrap_or_else(|e| e.into_inner()).take().and_then(|t| t.join().ok().flatten());
        let d3d = early.or_else(device).ok_or_else(|| windows::core::Error::from_hresult(E_FAIL))?;
        let dxgi: IDXGIDevice1 = d3d.cast()?;
        let made = (d3d, factory.CreateDevice(&dxgi)?);
        DEVICE.with(|d| *d.borrow_mut() = Some(made.clone()));
        Ok(made)
    }
}

/// The graphics card was taken away (its driver was renewed or hung, or the PC slept) and with it every picture that stood
/// still: all windows let go of what they kept and paint themselves anew. `all`: also when nothing seems to be wrong.
pub fn revive(all: bool) {
    if !all && DEVICE.with(|d| d.borrow().as_ref().is_none_or(|d| unsafe { d.0.GetDeviceRemovedReason() }.is_ok())) {
        return;
    }
    DEVICE.with(|d| *d.borrow_mut() = None);
    KNOWN.with(|k| {
        let Ok(mut k) = k.try_borrow_mut() else { return };
        for (window, _, empty) in k.iter_mut() {
            _ = empty();
            unsafe { _ = InvalidateRect(Some(HWND(*window as _)), None, false) };
        }
    });
}

/// Now and then: a window that has been hidden for a while gives back everything it keeps for drawing. It is made anew
/// when the window is next shown, within its first picture.
pub fn rest() {
    const HIDDEN: u64 = 12_000;
    let now = ticks();
    let mut emptied = false;
    KNOWN.with(|k| {
        let Ok(mut k) = k.try_borrow_mut() else { return };
        k.retain(|k| unsafe { IsWindow(Some(HWND(k.0 as _))) }.as_bool());
        for (window, since, empty) in k.iter_mut() {
            if unsafe { IsWindowVisible(HWND(*window as _)) }.as_bool() {
                *since = 0;
            } else if *since == 0 {
                *since = now;
            } else if now - *since > HIDDEN {
                emptied |= empty();
            }
        }
    });
    if !emptied {
        return;
    }
    if let Some((d3d, d2d)) = DEVICE.with(|d| d.borrow().clone()) {
        unsafe {
            d2d.ClearResources(0);
            if let Ok(context) = d3d.GetImmediateContext() {
                // What was let go is only really given back once the card has been told.
                context.Flush();
            }
            if let Ok(dxgi) = d3d.cast::<IDXGIDevice3>() {
                dxgi.Trim();
            }
        }
    }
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
            let factory = shared_factory()?;
            let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let icon_font = installed(&write, &["Segoe Fluent Icons", "Segoe MDL2 Assets"]);
            let canvas = Canvas {
                carried: Cell::new(None),
                carries: Cell::new(None),
                whole: Cell::new(false),
                begun: Cell::new(None),
                window,
                dpi: Cell::new(GetDpiForWindow(window) as f32),
                composed: Cell::new(true),
                factory,
                write,
                fonts: RefCell::default(),
                icon_font,
                icons: RefCell::default(),
                widths: RefCell::default(),
                heard: Default::default(),
                lines: Default::default(),
                picture_no: Cell::new(0),
                asides: Default::default(),
                away: Cell::new((0., 0.)),
                moons: Default::default(),
                fonts_for: RefCell::default(),
                surface: Rc::new(RefCell::new(Surface::None)),
                target: Default::default(),
                brush: Default::default(),
                lost: Rc::new(Cell::new(false)),
                rtl: Cell::new(false),
                veiled: Cell::new(false),
                nudge: Cell::new((0., 0.)),
                grown: Cell::new((1., 0., 0.)),
                squeezed: Cell::new((1., 0., 0.)),
                from_x: Cell::new(None),
                arriving: Cell::new((1., 0.)),
                fit: Cell::new(1.),
                wall: Default::default(),
                behind: Default::default(),
                behind_light: std::cell::Cell::new(0.),
                behind_by: std::cell::Cell::new(1.),
                behind_at: std::cell::Cell::new(None), coming: RefCell::new(None), own_rows: Cell::new(0), aside: Cell::new(0), floats: Cell::new(false),
                behind_along: Default::default(),
                wide: Cell::new(0.),
                drops: Cell::new(false),
                warm: RefCell::default(),
                warm_at: Cell::new(0),
                grounds: RefCell::default(),
                own_light: Cell::new(false),
                shape_now: Cell::new(Shape::Windows),
                style_now: Cell::new(&crate::kit::STYLES[0]),
                shaded: Cell::new(false),
                lying: RefCell::default(),
                far: Cell::new(None),
                grain: Default::default(),
                on_window: Default::default(),
                seen: Default::default(),
                panes: Default::default(),
                shapes: Default::default(),
                knobs: Default::default(),
                moving: Cell::new(false),
                pressed: Cell::new(None),
            };
            canvas.set_fonts(theme)?;
            crate::began::first("letters");
            canvas.known();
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
        self.lines.borrow_mut().clear();
        // The same letters as last time: nothing to make. A panel opens at once, not a quarter of a second later.
        // On liquid glass the words and the signs are a step heavier.
        self.shape_now.set(theme.shape());
        self.style_now.set(theme.own.style());
        self.shaded.set(theme.own.worn().is_some_and(|m| m.shadow.is_some_and(|s| s > 0.)));
        self.far.set(theme.own.worn().and_then(|m| m.blur));
        let wanted = Some((format!("{} {}", theme.font, theme.own.look), theme.text.to_bits()));
        if *self.fonts_for.borrow() == wanted {
            return Ok(());
        }
        *self.fonts_for.borrow_mut() = wanted.clone();
        self.icons.borrow_mut().clear();
        // Another window has made the same letters: each making asks Windows for its whole list of fonts.
        thread_local! {
            static MADE: RefCell<Vec<(Option<(String, u32)>, Vec<IDWriteTextFormat>)>> = const { RefCell::new(Vec::new()) };
        }
        if let Some(fonts) = MADE.with(|m| m.borrow().iter().find(|m| m.0 == wanted).map(|m| m.1.clone())) {
            *self.fonts.borrow_mut() = fonts;
            return Ok(());
        }
        let own = theme.font.as_str();
        let style = theme.own.style();
        let [plain, strong] = style.weights.map(|w| DWRITE_FONT_WEIGHT(w as i32));
        let make = |names: &[&str], size: f32, weight| unsafe {
            let family = installed(&self.write, names);
            let f = self.write.CreateTextFormat(&h(&family), None, weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size * theme.text, w!(""))?;
            f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            let dots = self.write.CreateEllipsisTrimmingSign(&f)?;
            f.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() }, &dots)?;
            Result::Ok(f)
        };
        // Monospace letters are wide: a step smaller they take the room of the others.
        let (body, title) = if style.mono { (12.5, 18.) } else { (13.5, 20.) };
        *self.fonts.borrow_mut() = vec![
            make(&[own, "Segoe UI Variable Text"], body, plain)?,
            make(&[own, "Segoe UI Variable Text"], body, strong)?,
            make(&[own, "Segoe UI Variable Small"], 12., plain)?,
            make(&[own, "Segoe UI Variable Display"], title, strong)?,
        ];
        MADE.with(|m| {
            let mut m = m.borrow_mut();
            if m.len() > 9 {
                m.remove(0);
            }
            m.push((wanted, self.fonts.borrow().clone()));
        });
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
            let (d3d, on_device) = shared_device(&self.factory)?;
            let dxgi: IDXGIDevice1 = d3d.cast()?;
            _ = dxgi.SetMaximumFrameLatency(1);
            let makes: IDXGIFactory2 = dxgi.GetAdapter()?.GetParent()?;
            let context = on_device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            let (width, height) = self.size();
            let about = DXGI_SWAP_CHAIN_DESC1 {
                Width: width,
                Height: height,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 3,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                ..Default::default()
            };
            let swap = makes.CreateSwapChainForComposition(&d3d, &about, None)?;
            let device: IDCompositionDevice = DCompositionCreateDevice(&dxgi)?;
            let on = device.CreateTargetForHwnd(self.window, true)?;
            let visual = device.CreateVisual()?;
            visual.SetContent(&swap)?;
            let (sized, clear) = (device.CreateScaleTransform()?, device.CreateEffectGroup()?);
            visual.SetTransform(&sized)?;
            visual.SetEffect(&clear)?;
            visual.SetBitmapInterpolationMode(DCOMPOSITION_BITMAP_INTERPOLATION_MODE_LINEAR)?;
            let root = device.CreateVisual()?;
            root.AddVisual(&visual, false, None::<&IDCompositionVisual>)?;
            on.SetRoot(&root)?;
            device.Commit()?;
            self.moons.borrow_mut().clear();
            *self.grain.borrow_mut() = None;
            *self.target.borrow_mut() = Some(context.cast()?);
            let c = Composed { swap, context, _keep: (device, on, visual), sized, clear, root, stage: RefCell::new(None) };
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

    /// Lets `rest` find what this window keeps for drawing.
    fn known(&self) {
        let (surface, target, brush, wall, behind, seen) = (self.surface.clone(), self.target.clone(), self.brush.clone(), self.wall.clone(), self.behind.clone(), self.seen.clone());
        let (lines, asides) = (self.lines.clone(), self.asides.clone());
        let (panes, moons, grain, shapes, knobs, lost) = (self.panes.clone(), self.moons.clone(), self.grain.clone(), self.shapes.clone(), self.knobs.clone(), self.lost.clone());
        let empty = move || {
            // It is being drawn right now: another time.
            let (Ok(mut s), Ok(mut t)) = (surface.try_borrow_mut(), target.try_borrow_mut()) else { return false };
            if t.is_none() {
                return false;
            }
            *brush.borrow_mut() = None;
            *wall.borrow_mut() = None;
            *behind.borrow_mut() = None;
            *seen.borrow_mut() = None;
            *grain.borrow_mut() = None;
            panes.borrow_mut().clear();
            lines.borrow_mut().clear();
            asides.borrow_mut().clear();
            moons.borrow_mut().clear();
            shapes.borrow_mut().clear();
            knobs.borrow_mut().clear();
            *t = None;
            *s = Surface::None;
            lost.set(true);
            true
        };
        KNOWN.with(|k| k.borrow_mut().push((self.window.0 as isize, 0, Box::new(empty))));
    }

    fn drop_all(&self) {
        *self.brush.borrow_mut() = None;
        self.asides.borrow_mut().clear();
        *self.wall.borrow_mut() = None;
        // It belongs to the card that is gone: kept, every later picture would fail because of it.
        *self.behind.borrow_mut() = None;
        self.panes.borrow_mut().clear();
        self.moons.borrow_mut().clear();
        *self.grain.borrow_mut() = None;
        *self.target.borrow_mut() = None;
        *self.surface.borrow_mut() = Surface::None;
        self.lost.set(true);
    }

    /// Draws all smaller or larger by this much from the next `resize` on: 1 is as the screen says.
    pub fn fit(&self, by: f32) {
        self.fit.set(by.clamp(0.25, 3.));
    }

    /// How much smaller or larger than usual all is drawn.
    pub fn size_now(&self) -> f32 {
        self.fit.get()
    }

    /// A window nobody sees learns that its screen shows things larger or smaller only when it is moved: what is measured
    /// before that would be cut off or lost in too much room. Its place comes right after this.
    pub fn settle(&self, x: i32, y: i32) {
        crate::base::settle(self.window, x, y);
        self.resize();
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
        ruler::begin();
        self.lying.borrow_mut().clear();
        self.heard.borrow_mut().clear();
        self.begun.set(Some(std::time::Instant::now()));
        let no = self.picture_no.get().wrapping_add(1);
        self.picture_no.set(no);
        let mut lines = self.lines.borrow_mut();
        if lines.len() > 80 {
            lines.retain(|_, l| no.wrapping_sub(l.1) < 4);
        }
        drop(lines);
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
        *self.grain.borrow_mut() = None;
        *self.target.borrow_mut() = Some(p.cast()?);
        *self.surface.borrow_mut() = Surface::Plain(p);
        Ok(())
    }

    /// Everything drawn from now until `end` is this much there: 0 not at all, 1 fully. For windows that come and go.
    pub fn veil(&self, much: f32) {
        if much >= 1. || self.veiled.get() || self.whole.get() {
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

    /// Everything drawn from now until `whole_again` fades out towards the upper and the lower edge of this place.
    pub fn fading(&self, r: Rect, above: bool, below: bool) -> bool {
        let (h, t) = (r.h().max(1.), self.t());
        let (ink, none) = (rgb(0, 1.), rgb(0, 0.));
        let Some(brush) = self.run(dot(r.l, r.t), dot(r.l, r.b), &[(0., if above { none } else { ink }), (22. / h, ink), (1. - 34. / h, ink), (1. - 6. / h, if below { none } else { ink })]) else { return false };
        unsafe {
            let Ok(layer) = t.CreateLayer(None) else { return false };
            let mut about = D2D1_LAYER_PARAMETERS {
                contentBounds: D2D_RECT_F { left: -1.0e6, top: -1.0e6, right: 1.0e6, bottom: 1.0e6 },
                geometricMask: std::mem::ManuallyDrop::new(None),
                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: Matrix3x2::identity(),
                opacity: 1.,
                opacityBrush: std::mem::ManuallyDrop::new(brush.cast().ok()),
                layerOptions: D2D1_LAYER_OPTIONS_NONE,
            };
            t.PushLayer(&about, &layer);
            std::mem::ManuallyDrop::drop(&mut about.opacityBrush);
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
        if ruler::on() {
            let mut name = [0u16; 64];
            let n = unsafe { GetClassNameW(self.window, &mut name) }.max(0) as usize;
            ruler::done(&String::from_utf16_lossy(&name[..n]));
        }
        self.lights();
        self.cooled();
        self.arriving.set((1., 0.));
        if self.veiled.replace(false) {
            unsafe { self.t().PopLayer() }
        }
        let mut ok = unsafe { self.t().EndDraw(None, None) }.is_ok();
        let drew = std::time::Instant::now();
        if let Surface::Composed(c) = &*self.surface.borrow() {
            ok = ok && unsafe { // The beat has waited for the screen already: waiting here once more would hold up every other window.
                c.swap.Present(0, DXGI_PRESENT(0)) }.is_ok();
            let way = self.carries.take().filter(|_| ok);
            let still = way.map_or(0, |(way, _)| (way.long * 1000.) as u64);
            let leaves = self.carried.get().filter(|_| way.is_none()).or(way.map(|w| w.0)).is_some_and(|w| w.to.1 <= 0.);
            self.under(if leaves { Vec::new() } else { self.lying.take() }, still);
            if let Some((way, at)) = way {
                self.carried.set(Some(way));
                _ = set_off(c, &way, at);
            }
        }
        self.whole.set(false);
        crate::rules::whole(false);
        if let Some(begun) = self.begun.take() {
            note(self.window, drew.duration_since(begun).as_micros() as u64, drew.elapsed().as_micros() as u64);
        }
        if !ok {
            self.drop_all();
        }
        ok
    }

    /// Tells what the mouse is on, once for every picture and before anything is drawn. Everything in it then answers by
    /// itself, each sign in its own way: the ground, the signs, the pictures and the words.
    pub fn touched(&self, on: Option<Rect>) {
        let now = ticks();
        let passed = now.saturating_sub(self.warm_at.replace(now)).min(40) as f32;
        let still = crate::rules::still();
        let mut warm = self.warm.borrow_mut();
        for w in warm.iter_mut() {
            w.hot = on.is_some_and(|r| near(r, w.at));
            if w.hot {
                w.at = on.unwrap_or(w.at);
            }
            let step = if still { 1. } else if w.hot { passed / 300. } else { -passed / 240. };
            w.much = (w.much + if still && !w.hot { -1. } else { step }).clamp(0., 1.);
            w.drawn = false;
        }
        warm.retain(|w| w.hot || w.much > 0.);
        if let Some(at) = on.filter(|_| !warm.iter().any(|w| w.hot)) {
            warm.push(Warm { at, hot: true, much: if still { 1. } else { 0. }, lit: None, rest: None, drawn: false });
        }
    }

    /// After a picture: whether the next one is needed for it.
    fn cooled(&self) {
        {
            let mut g = self.grounds.borrow_mut();
            let (old, new) = &mut *g;
            std::mem::swap(old, new);
            new.clear();
        }
        if self.warm.borrow().iter().any(|w| if w.hot { w.much < 1. } else { w.much > 0. }) {
            crate::beat::on(self.window, WARM);
        } else {
            crate::beat::off(self.window, WARM);
        }
    }

    /// How warm the thing is that this place belongs to: 0 at rest, 1 under the mouse, soft at both ends.
    fn warmth(&self, x: f32, y: f32) -> f32 {
        let p = dot(x, y);
        let much = self.warm.borrow().iter().filter(|w| w.at.has(p)).fold(0f32, |m, w| m.max(w.much));
        much * much * (3. - 2. * much)
    }

    /// The colour of a small ground on its way between lit and at rest.
    fn tempered(&self, r: Rect, color: Color, radius: f32) -> Color {
        if self.own_light.get() || r.h() < 16. || r.h() > 130. || r.w() < 16. {
            return color;
        }
        let mut g = self.grounds.borrow_mut();
        if g.1.len() < 400 {
            g.1.push((r, color));
        }
        let mut warm = self.warm.borrow_mut();
        let Some(w) = warm.iter_mut().find(|w| near(w.at, r)) else { return color };
        if std::mem::replace(&mut w.drawn, true) {
            return color;
        }
        let much = w.much * w.much * (3. - 2. * w.much);
        if w.hot {
            w.lit = Some((r, color, radius));
            let rest = *w.rest.get_or_insert_with(|| g.0.iter().find(|b| near(b.0, r)).map_or(fade(color, 0.), |b| b.1));
            mix(rest, color, much)
        } else {
            w.lit.map_or(color, |l| mix(color, l.1, much))
        }
    }

    /// A ground that is only there while it is lit goes softly too: it is drawn before the first thing that lies on it.
    fn afterglow(&self, r: Rect) {
        if self.own_light.get() {
            return;
        }
        let p = dot((r.l + r.r) / 2., (r.t + r.b) / 2.);
        let left = self.warm.borrow_mut().iter_mut().find(|w| !w.hot && !w.drawn && w.at.has(p)).and_then(|w| {
            w.drawn = true;
            w.lit.map(|(r, c, round)| (r, fade(c, w.much * w.much * (3. - 2. * w.much)), round))
        });
        if let Some((r, color, radius)) = left {
            self.filled_box(r, color, self.own_corner(r, radius));
        }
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
                // A card that has just been taken away gives none. One from elsewhere makes this picture fail, and the next is
                // painted with a new card.
                let elsewhere = || unsafe { self.factory.CreateDCRenderTarget(&Default::default()).and_then(|t| t.CreateSolidColorBrush(&color, None)) };
                let b = unsafe { t.CreateSolidColorBrush(&color, None) }.or_else(|_| elsewhere()).expect("a brush");
                *slot = Some(b.clone());
                b
            }
        }
    }

    /// From now on everything is drawn the other way round, in a window of this width. Answers what it was.
    fn home(&self) -> Matrix3x2 {
        let (x, y) = self.nudge.get();
        let (s, ox, oy) = self.grown.get();
        let (k, kx, ky) = self.squeezed.get();
        Matrix3x2 { m11: s * k, m12: 0., m21: 0., m22: s * k, m31: x - self.away.get().0 + ox * (1. - s) + kx * (1. - k) * s, m32: y - self.away.get().1 + oy * (1. - s) + (ky * (1. - k) + self.arriving.get().1 * k) * s }
    }
    /// What is drawn from now on is `k` times its size around this place: what stands on a drop that still grows. 1 ends it.
    pub fn squeeze(&self, k: f32, about: Dot) {
        let about = dot(self.flip_x(about.x), about.y);
        self.squeezed.set((k.clamp(0.05, 1.), about.x, about.y));
        if self.target.borrow().is_some() {
            unsafe { self.t().SetTransform(&self.home()) }
        }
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
    /// What is drawn from now on goes onto a picture of its own, as large as `r`, until `put_aside`. False: it could not
    /// be made and nothing changed.
    pub fn set_aside(&self, r: Rect) -> Option<Aside> {
        let scale = self.scale();
        let r = self.flip(r);
        // On whole points of the screen: put back at its place it is as sharp as drawn there.
        let on = |v: f32| (v * scale).floor() / scale;
        let r = rect(on(r.l), on(r.t), on(r.r) + 1. / scale, on(r.b) + 1. / scale);
        let main = self.t();
        let made = unsafe { main.CreateCompatibleRenderTarget(Some(&D2D_SIZE_F { width: r.w(), height: r.h() }), None, None, D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE) }.ok()?;
        let own: ID2D1RenderTarget = made.cast().ok()?;
        let was = self.arriving.replace((1., 0.));
        self.away.set((r.l, r.t));
        unsafe {
            own.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            own.BeginDraw();
            own.Clear(None);
            own.SetTransform(&self.home());
        }
        *self.target.borrow_mut() = Some(own);
        Some(Aside { made, main, was, r })
    }

    /// Ends what `set_aside` began, and keeps the picture under this number until `forget`.
    pub fn put_aside(&self, id: usize, aside: Aside) {
        unsafe { _ = aside.made.EndDraw(None, None) };
        *self.target.borrow_mut() = Some(aside.main);
        self.away.set((0., 0.));
        self.arriving.set(aside.was);
        if let Ok(bitmap) = unsafe { aside.made.GetBitmap() } {
            self.asides.borrow_mut().insert(id, (bitmap, aside.r));
        }
    }

    pub fn has_aside(&self, id: usize) -> bool {
        self.asides.borrow().contains_key(&id)
    }

    /// Shows a kept picture at its place: this much of it, and `(1 - much) * rise` lower, as `part` has it.
    pub fn show_aside(&self, id: usize, much: f32, rise: f32) {
        let much = much.clamp(0., 1.);
        if let Some((bitmap, r)) = self.asides.borrow().get(&id) {
            self.part(1., 0.);
            let low = (1. - much) * rise;
            unsafe { self.t().DrawBitmap(bitmap, Some(&rect(r.l, r.t + low, r.r, r.b + low).d2d()), much, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None) };
        }
    }

    /// Shows a kept picture with its middle here, turned by this much (in quarters of a turn), this much of it there.
    pub fn turn_aside(&self, id: usize, middle: Dot, quarters: f32, much: f32) {
        if let Some((bitmap, r)) = self.asides.borrow().get(&id) {
            let (s, c) = (quarters * std::f32::consts::FRAC_PI_2).sin_cos();
            let t = self.t();
            unsafe {
                t.SetTransform(&(Matrix3x2 { m11: c, m12: s, m21: -s, m22: c, m31: middle.x, m32: middle.y } * self.home()));
                t.DrawBitmap(bitmap, Some(&rect(-r.w() / 2., -r.h() / 2., r.w() / 2., r.h() / 2.).d2d()), much.clamp(0., 1.), D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
                t.SetTransform(&self.home());
            }
        }
    }

    pub fn forget(&self) {
        self.asides.borrow_mut().clear();
    }

    /// The window comes (`gone` 0, since `born`) or goes (since `gone`): from the next picture on it is drawn whole and at
    /// its full size, and Windows' compositor lets it grow and fade by itself, at the pace of the screen it is on, even
    /// while this program is busy. Sent back half way it goes on from where it stands. `edge` 0 grows from the top, 1 from
    /// the foot, 2 about the middle.
    pub fn carry(&self, born: u64, gone: u64, edge: usize, long: f32) {
        if !self.carried_here() {
            // Motion was just switched off: the compositor may still hold the last way out, and nothing would be seen.
            if self.carried.take().is_some() && let Surface::Composed(c) = &*self.surface.borrow() {
                unsafe {
                    _ = c.sized.SetScaleX2(1.);
                    _ = c.sized.SetScaleY2(1.);
                    _ = c.clear.SetOpacity2(1.);
                    _ = c._keep.0.Commit();
                }
            }
            let much = if gone > 0 { crate::rules::left(ticks() - gone) } else { crate::rules::ease((ticks() - born) as f32 / long) };
            return if edge == 2 { self.grow_mid(much) } else { self.grow_from(much, edge == 0) };
        }
        self.grown.set((1., 0., 0.));
        self.whole.set(true);
        crate::rules::whole(true);
        let key = (born, gone);
        let was = self.carried.get();
        if was.is_some_and(|w| w.key == key) {
            return;
        }
        let small = if edge == 2 { 0.88 } else if self.from_x.get().is_some() { 0.3 } else { 0.8 };
        // One that only vanished, without a way out, comes from the beginning.
        let from = match was {
            Some(w) if gone > 0 || w.key.1 > 0 => w.now(),
            _ if gone > 0 => (1., 1.),
            _ => (small, 0.),
        };
        let from = if gone == 0 && from.1 <= 0.01 { (small, 0.) } else { from };
        let (w, h) = self.size();
        let x = self.from_x.get().map_or(w as f32 / 2., |x| (x * self.scale()).clamp(0., w as f32));
        let y = match edge { 0 => 0., 1 => h as f32, _ => h as f32 / 2. };
        let long = long * crate::base::slowness() / 1000. / pace(self.style_now.get());
        let way = Carried { key, from, to: if gone > 0 { (1. - (1. - small) * 0.6, 0.) } else { (1., 1.) }, began: std::time::Instant::now(), long };
        self.carries.set(Some((way, (x, y))));
    }

    /// Whether ways in and out are the compositor's here, and nothing else has to move the window for them.
    pub fn carried_here(&self) -> bool {
        self.composed.get() && !crate::base::filmed() && !crate::rules::still()
    }

    /// Whether the compositor carries this very way right now: nothing has to be drawn anew for it.
    pub fn flows(&self, born: u64, gone: u64) -> bool {
        self.carried.get().is_some_and(|w| w.key == (born, gone) && self.composed.get())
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

    /// How round a row, a button or a card is in this style. What is a circle or a capsule on purpose stays one.
    pub fn own_corner(&self, r: Rect, radius: f32) -> f32 {
        let half = r.h().min(r.w()) / 2.;
        if radius < 3.5 || radius > half - 0.75 {
            return radius;
        }
        let much = match self.shape_now.get() {
            Shape::Windows => 0.5,
            Shape::Mac => 0.75,
            Shape::Liquid => 1.,
            Shape::Aero => 0.4,
            Shape::Clear => 1.3,
            Shape::Linux | Shape::Kashkool => 0.,
            Shape::Frosted => 1.6,
        };
        (radius * much).min(half)
    }

    pub fn fill(&self, r: Rect, color: Color, radius: f32) {
        self.filled_box(r, self.tempered(r, color, radius), self.own_corner(r, radius));
    }

    pub fn stroke(&self, r: Rect, color: Color, radius: f32, width: f32) {
        self.outlined(r, color, self.own_corner(r, radius), width);
    }

    /// The same with exactly this corner.
    fn filled_box(&self, r: Rect, color: Color, radius: f32) {
        let r = self.flip(r);
        if color.a > 0.02 {
            ruler::note(ruler::Kind::Box, r, radius, String::new);
        }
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

    fn outlined(&self, r: Rect, color: Color, radius: f32, width: f32) {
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

    /// What tells one pane from another, and where it lies in the window. `from`: where the ground begins on the screen.
    fn keyed(&self, r: Rect, radius: f32, dark: bool, from: (i32, i32), id: u64) -> (Made, Rect) {
        let r = self.flip(r);
        let scale = self.scale();
        let (x, y) = ((r.l * scale).round() as i32, (r.t * scale).round() as i32);
        let (w, h) = (((r.r * scale).round() as i32 - x).max(0), ((r.b * scale).round() as i32 - y).max(0));
        let mut at = RECT::default();
        unsafe { _ = GetWindowRect(self.window, &mut at) };
        let there = Rect { l: x as f32 / scale, t: y as f32 / scale, r: (x + w) as f32 / scale, b: (y + h) as f32 / scale };
        ((w as usize, h as usize, (radius * scale * 4.) as u32, dark, at.left + x - from.0, at.top + y - from.1, id), there)
    }

    /// A pane of liquid glass over what is really behind the window, or over the desktop's picture, and its place.
    fn pane_of(&self, r: Rect, radius: f32, dark: bool) -> Option<(ID2D1Bitmap, Rect)> {
        let seen = self.seen.borrow().clone();
        // Where the pane lies on the picture: on the part of the screen that was taken, or on the whole screen.
        let from = if seen.is_some() {
            self.behind_at.get().unwrap_or_else(|| {
                let mut at = RECT::default();
                unsafe { _ = GetWindowRect(self.window, &mut at) };
                (at.left, at.top)
            })
        } else {
            (screen_of(self.window).left, screen_of(self.window).top)
        };
        let seen = seen.unwrap_or_else(|| {
            let ((id, soft), (_, sharp)) = (crate::glass::wall_of(crate::glass::SOFT), crate::glass::wall_of(crate::glass::SHARP));
            let on = screen_of(self.window);
            let screen = ((on.right - on.left) as f32, (on.bottom - on.top) as f32);
            let by = |p: &Picture| (screen.0 / p.width.max(1) as f32, screen.1 / p.height.max(1) as f32);
            Seen { id, by: (by(&sharp), by(&soft)), sharp, soft }
        });
        let (key, there) = self.keyed(r, radius, dark, from, seen.id);
        if key.0 == 0 || key.1 == 0 || key.0 * key.1 > 12_000_000 {
            return None;
        }
        let mut panes = self.panes.borrow_mut();
        if let Some(n) = panes.iter().position(|p| p.0 == key) {
            let pane = panes.remove(n);
            panes.push(pane.clone());
            return Some((pane.1, there));
        }
        let made = self.bitmap(&poured(&key, &seen, self.scale()))?;
        if panes.len() > 24 {
            panes.remove(0);
        }
        panes.push((key, made.clone()));
        Some((made, there))
    }

    /// Draws such a pane, this much there. False: it could not be made.
    fn sheet(&self, r: Rect, radius: f32, dark: bool, much: f32) -> bool {
        let Some((bitmap, there)) = self.pane_of(r, radius, dark) else { return false };
        unsafe { self.t().DrawBitmap(&bitmap, Some(&there.d2d()), much, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None) };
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
        let began = std::time::Instant::now();
        *self.behind.borrow_mut() = None;
        self.behind_light.set(0.);
        self.behind_at.set(Some((at.left, at.top)));
        *self.coming.borrow_mut() = None;
        let kept = if self.aside.get() == 2 { ASIDE.with(|k| k.borrow().as_ref().filter(|k| k.0 == at).map(|k| k.1.clone())) } else { None };
        if let Some(taken) = take(at, self.scale(), self.own_reach(at), self.drops.get(), self.far(), kept, &[]) {
            self.put(taken);
        }
        let took = began.elapsed().as_micros() as u64;
        crate::pace::step(took, || "glass".into());
        let mut s = SNAPS.lock().unwrap_or_else(|e| e.into_inner());
        *s = (s.0 + 1, s.1 + took, s.2.max(took));
    }

    /// How many rows at the top of that part show this window itself and the shadow beneath it, which must not be seen
    /// through its glass either.
    fn own_reach(&self, at: RECT) -> usize {
        let (own, soft) = (self.own_rows.get(), self.soft());
        if own == 0 || !self.shaded.get() || soft.a <= 0. {
            return own;
        }
        (own + (soft.y + soft.blur).ceil().max(0.) as usize).min((at.bottom - at.top).max(0) as usize / 2).max(own)
    }

    /// The shadow under this window. The room under a bar at the edge of the screen is small: neither far down nor wider
    /// than a finger.
    fn soft(&self) -> crate::shade::Soft {
        let (k, s) = (self.scale(), self.style_now.get().shadow);
        crate::shade::Soft { y: s.y.min(8.) * k, blur: s.blur.clamp(10., 30.) * k, a: s.a }
    }

    /// The same beside the drawing, so that nothing that moves stands still for it. The panes that will be needed first
    /// (their place, how round) are made there too. `awaits` tells when it is there.
    pub fn snap_soon(&self, at: RECT, first: &[(Rect, f32)], dark: bool) {
        let (scale, own, drops, far) = (self.scale(), self.own_reach(at), self.drops.get(), self.far());
        let first: Vec<Made> = if drops { first.iter().map(|(r, round)| self.keyed(*r, *round, dark, (at.left, at.top), 0).0).collect() } else { Vec::new() };
        let (give, get) = std::sync::mpsc::channel();
        *self.coming.borrow_mut() = Some((get, ticks()));
        std::thread::spawn(move || {
            if let Some(taken) = take(at, scale, own, drops, far, None, &first) {
                _ = give.send(taken);
            }
        });
    }

    /// One was asked for a moment ago and is still good.
    pub fn snapping(&self) -> bool {
        self.coming.borrow().as_ref().is_some_and(|c| ticks() - c.1 < 700)
    }

    /// What `snap_soon` was asked for is not there yet. Once it is, it is taken over; what takes too long is left.
    pub fn awaits(&self) -> bool {
        use std::sync::mpsc::TryRecvError;
        let mut coming = self.coming.borrow_mut();
        let Some((get, since)) = coming.as_ref() else { return false };
        match get.try_recv() {
            Ok(taken) => self.put(taken),
            Err(TryRecvError::Empty) if ticks() - since < 220 => return true,
            Err(_) => {}
        }
        *coming = None;
        false
    }

    fn put(&self, taken: Taken) {
        self.behind_at.set(Some((taken.at.left, taken.at.top)));
        self.behind_by.set(taken.by);
        self.behind_light.set(taken.light);
        *self.behind_along.borrow_mut() = taken.along.clone();
        *self.behind.borrow_mut() = self.bitmap(&taken.picture);
        if self.aside.get() == 1 {
            ASIDE.with(|k| *k.borrow_mut() = Some((taken.at, taken.raw)));
        }
        if let Some(seen) = taken.seen {
            let mut panes = self.panes.borrow_mut();
            // Panes over an older picture never come again: kept, they were megabytes more with every opening.
            panes.retain(|p| p.0.6 == seen.id);
            for (key, picture) in taken.panes {
                if let Some(b) = self.bitmap(&picture) {
                    panes.push((key, b));
                }
            }
            if let Ok(mut last) = SEEN.lock() {
                *last = Some(seen.clone());
            }
            *self.seen.borrow_mut() = Some(seen);
        }
        if let Ok(mut strip) = STRIP.lock() {
            *strip = Some(((taken.at.left, taken.at.top), taken.by, taken.light, taken.along, taken.picture));
        }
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
        *self.coming.borrow_mut() = None;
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

    /// How far someone wants what is behind to be blurred. Liquid glass has its own way.
    fn far(&self) -> Option<f32> {
        self.far.get()
    }

    /// The same, and for clear glass the picture that is blurred less.
    pub fn backdrop_of(&self, r: Rect, radius: f32, clear: bool) {
        if self.behind(r, radius, 0.) {
            return;
        }
        let which = match self.far() {
            Some(far) if far < 3. => crate::glass::SHARP,
            Some(far) if far < 15. => crate::glass::CLEAR,
            Some(_) => crate::glass::FAR,
            None if clear => crate::glass::CLEAR,
            None => crate::glass::FAR,
        };
        let (id, picture) = crate::glass::wall_of(which);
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
            let on = screen_of(self.window);
            let (sx, sy) = ((on.right - on.left) as f32 / scale / size.width, (on.bottom - on.top) as f32 / scale / size.height);
            let lay = D2D1_BRUSH_PROPERTIES { opacity: 1., transform: Matrix3x2 { m11: sx, m12: 0., m21: 0., m22: sy, m31: (on.left - at.left) as f32 / scale, m32: (on.top - at.top) as f32 / scale } };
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
        unsafe { _ = GetWindowRect(self.window, &mut at) };
        let on = screen_of(self.window);
        let (w, h) = ((on.right - on.left).max(1) as f32, (on.bottom - on.top).max(1) as f32);
        let part = |v: f32, from: i32, whole: f32| ((from as f32 + v * scale) / whole).clamp(0., 1.);
        crate::glass::light(part(r.l, at.left - on.left, w), part(r.t, at.top - on.top, h), part(r.r, at.left - on.left, w), part(r.b, at.top - on.top, h))
    }

    /// How much of a pane's colour lies over what is behind it, by the kit's own rule. The picture is never one even
    /// tone, so it gets a little more than the rule asks for.
    fn pane(&self, r: Rect, look: &Look) -> f32 {
        let v = (self.light_behind(r).clamp(0., 1.) * 255.) as u32;
        let least = look.kit.veil(v << 16 | v << 8 | v);
        if least > look.kit.pane.a { (least + 0.08).min(0.94) } else { least }
    }

    /// The ground of two shapes that run into each other, `neck` apart: one sheet with one rim, in the way of the look.
    /// Once they have parted, each has its own. Only what lies in `part` is drawn. `down`: one stands under the other.
    pub fn joined(&self, a: crate::pour::Blob, b: crate::pour::Blob, neck: f32, down: bool, part: Rect, look: &Look) {
        let box_of = |s: &crate::pour::Blob| rect(s.l, s.t, s.r, s.b);
        let shaped = |s: &crate::pour::Blob| crate::pour::Blob { round: look.corner(s.round, s.b - s.t), ..*s };
        let made = if look.square { Default::default() } else { crate::pour::outline(&shaped(&a), &shaped(&b), neck, down) };
        self.push(part);
        if look.square && neck >= 0.5 {
            self.bridge(box_of(&a), box_of(&b), neck, down, look);
            self.pop();
            return;
        }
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
        // The rim runs on along the neck, and around the body that hangs from it: light on glass, the style's own line on
        // what is solid. Frosted has none.
        let ink = |at: f32| match look.back {
            3 | DROP => rgb(0xFFFFFF, if look.dark { at } else { at * 2.4 }),
            _ => look.panel_line,
        };
        if look.panel_line.a > 0. && let Some(brush) = self.run(dot(whole.l, whole.t), dot(whole.l, whole.b), &[(0., ink(0.3)), (0.4, ink(0.12)), (1., ink(0.24))]) {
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
        // The notch itself is the bar's: here only what has come out of it, and the rim they share.
        let begun = self.around(from.inset(1.5, 1.5), if look.square { 0. } else { from.h() / 2. - 1.5 });
        if neck < 0.5 {
            self.surface(at, body.round, look);
        } else {
            self.joined(blob(from, from.h() / 2.), body, neck, true, rect(-4000., -4000., 8000., 8000.), look);
        }
        self.whole_again(begun);
        at
    }

    /// Two square boxes that part: a bar between them that thins from both sides and breaks, in the style's own line.
    fn bridge(&self, a: Rect, b: Rect, neck: f32, down: bool, look: &Look) {
        self.surface(a, 0., look);
        self.surface(b, 0., look);
        let edge = look.edge();
        let (a, b) = (self.body(a, look), self.body(b, look));
        let (gap, room) = if down { (b.t - a.b, a.w().min(b.w())) } else { ((b.l - a.r).max(a.l - b.r), a.h().min(b.h())) };
        let much = (1. - gap.max(0.) / neck.max(1.)).clamp(0., 1.);
        let half = room / 2. * much * much;
        if gap <= 0. || half < edge {
            return;
        }
        let bar = if down {
            let x = ((a.l + a.r) / 2.).clamp(b.l + half, (b.r - half).max(b.l + half));
            rect(x - half, a.b - edge, x + half, b.t + edge)
        } else {
            let y = (a.t.max(b.t) + a.b.min(b.b)) / 2.;
            let (l, r) = if a.r < b.l { (a.r, b.l) } else { (b.r, a.l) };
            rect(l - edge, y - half, r + edge, y + half)
        };
        let ink = look.outline();
        self.filled_box(bar, rgb(look.kit.under(), 1.), 0.);
        if down {
            self.filled_box(rect(bar.l, bar.t, bar.l + edge, bar.b), ink, 0.);
            self.filled_box(rect(bar.r - edge, bar.t, bar.r, bar.b), ink, 0.);
        } else {
            self.filled_box(rect(bar.l, bar.t, bar.r, bar.t + edge), ink, 0.);
            self.filled_box(rect(bar.l, bar.b - edge, bar.r, bar.b), ink, 0.);
        }
    }

    /// What of a ground is the sheet itself: Kashkool's leaves room for its hard shadow at the foot and to the right.
    pub fn body(&self, r: Rect, look: &Look) -> Rect {
        let off = if look.shape == Shape::Kashkool && !look.contrast { hard(r) } else { 0. };
        if self.rtl.get() { rect(r.l + off, r.t, r.r, r.b - off) } else { rect(r.l, r.t, r.r - off, r.b - off) }
    }

    /// The ground of a card, a bar or a shelf, in the material of the style.
    pub fn surface(&self, r: Rect, radius: f32, look: &Look) {
        self.lies(r, radius, look);
        // A dock that stands upright is as much a bar as one that lies.
        let short = r.h().min(r.w());
        let radius = look.corner(radius, short);
        ruler::note(ruler::Kind::Ground, self.flip(r), radius, String::new);
        let solid = rgb(look.kit.ground, 1.);
        if look.contrast {
            self.filled_box(r, look.base, radius);
            return self.outlined(r, look.text, radius, 1.);
        }
        // How much this is a panel and no longer a bar: a growing shape goes over from one to the other.
        let tall = crate::rules::ease(((short - 64.) / 80.).clamp(0., 1.));
        match look.shape {
            Shape::Windows | Shape::Mac => {
                self.stuff(r, radius, look);
                self.outlined(r, look.panel_line, radius, look.edge());
                if look.dark {
                    // One hair of light inside the line, as both systems have it on dark panels.
                    self.outlined(r.inset(1., 1.), rgb(0xFFFFFF, if look.mac { 0.09 } else { 0.04 }), (radius - 1.).max(0.), 1.);
                }
            }
            Shape::Linux => {
                self.stuff(r, 0., look);
                self.outlined(r, look.outline(), 0., look.edge());
            }
            Shape::Kashkool => {
                let (body, ink, edge) = (self.body(r, look), look.outline(), look.edge());
                let off = hard(r);
                let side = if self.rtl.get() { -off } else { off };
                self.filled_box(rect(body.l + side, body.t + off, body.r + side, body.b + off), ink, 0.);
                if look.glass {
                    self.stuff(body, 0., look);
                }
                self.filled_box(body, tint(look.kit.page), 0.);
                if tall > 0. {
                    // The grid stands still on the paper while the sheet grows.
                    self.push(body.inset(edge, edge));
                    let line = fade(tint(look.kit.grid), tall);
                    let (mut x, mut y) = ((body.l / 16.).ceil() * 16., (body.t / 16.).ceil() * 16.);
                    while x < body.r {
                        self.filled_box(rect(x, body.t, x + 1., body.b), line, 0.);
                        x += 16.;
                    }
                    while y < body.b {
                        self.filled_box(rect(body.l, y, body.r, y + 1.), line, 0.);
                        y += 16.;
                    }
                    self.pop();
                }
                self.outlined(body, ink, 0., edge);
            }
            Shape::Liquid => {
                // Windows' "Transparency effects" are off, or the picture is not there: the same shape, solid.
                if !look.glass || !self.sheet(r, radius, look.dark, 1.) {
                    self.filled_box(r, solid, radius);
                    self.outlined(r, look.panel_line, radius, 1.);
                }
            }
            Shape::Aero => {
                let pane = tint(look.kit.pane);
                if look.glass {
                    self.backdrop_of(r, radius, true);
                }
                self.filled_box(r, alpha(pane, if look.glass { self.pane(r, look) } else { 1. }), radius);
                // The shine ends at a sharp line in the middle, as it did.
                let (gloss, high) = (look.kit.gloss, (r.h() / 2.).min(44.));
                self.push(rect(r.l, r.t, r.r, r.t + high));
                self.shaded(r, high, rgb(0xFFFFFF, gloss), rgb(0xFFFFFF, gloss * 0.35), radius);
                self.pop();
                if tall > 0. {
                    let page = r.inset(7., 7.);
                    let round = (radius - 4.).max(2.);
                    // The page is glass too (`kit.page` is made for that), and the shine lies once more over its upper part.
                    self.filled_box(page, fade(tint(look.kit.page), tall), round);
                    let shine = page.h().min(96.) * 0.62;
                    self.push(rect(page.l, page.t, page.r, page.t + shine));
                    let white = if look.dark { 0.1 } else { 0.62 };
                    self.shaded(page, shine, rgb(0xFFFFFF, white * tall), rgb(0xFFFFFF, white * 0.3 * tall), round);
                    self.pop();
                    self.outlined(page, fade(look.panel_line, tall * 0.7), (radius - 4.).max(2.), 1.);
                }
                self.outlined(r, look.panel_line, radius, look.edge());
                self.outlined(r.inset(1., 1.), rgb(0xFFFFFF, if look.dark { 0.3 } else { 0.7 }), (radius - 1.).max(0.), 1.);
            }
            Shape::Clear => {
                // Nothing of a pane: what is behind stays sharp, and only a thin film lies under the words.
                // Over another window that film is as good as closed, or its words would run through ours.
                let film = tint(look.kit.film);
                let more = if look.glass && tall > 0. && self.on_window(r) { (0.94 - film.a).max(0.) * tall } else { 0. };
                self.filled_box(r, if look.glass { alpha(film, film.a + more) } else { solid }, radius);
                self.outlined(r, look.panel_line, radius, look.edge());
            }
            Shape::Frosted => {
                if look.glass {
                    self.backdrop_of(r, radius, false);
                }
                self.filled_box(r, alpha(tint(look.kit.pane), if look.glass { self.pane(r, look) } else { 1. }), radius);
                self.grain(r, radius);
                if look.thick.is_some_and(|t| t > 0.) {
                    self.outlined(r, look.panel_line, radius, look.edge());
                }
            }
        }
        if look.shape != Shape::Frosted {
            self.grain(r, radius);
        }
        self.lit(r, radius, look);
    }

    /// Another window lies beneath this ground, not only the desktop. Looked up anew after a moment, so that it stays the
    /// same while the ground grows.
    fn on_window(&self, r: Rect) -> bool {
        let (now, (then, was)) = (crate::base::ticks(), self.on_window.get());
        if then != 0 && now.saturating_sub(then) < 700 {
            return was;
        }
        let class = crate::tasks::class_of(self.window);
        // The notch and the search still grow: what counts is where they will lie.
        let r = if matches!(class.as_str(), "DocktNotch" | "DocktFind") {
            let (mid, half) = ((r.l + r.r) / 2., (r.w() / 2.).max(590.));
            rect(mid - half, r.t, mid + half, r.b.max(r.t + 460.))
        } else {
            r
        };
        let mut at = RECT::default();
        _ = unsafe { GetWindowRect(self.window, &mut at) };
        let (p, x, y) = (crate::speak::pixels(self, r), at.left as f32, at.top as f32);
        let is = class != "DocktDesk" && crate::glide::beneath(self.window.0 as isize, [x + p.left as f32, y + p.top as f32, x + p.right as f32, y + p.bottom as f32]);
        self.on_window.set((now, is));
        is
    }

    /// This ground has a shadow, when someone wants one. What lies on another has none of its own.
    fn lies(&self, r: Rect, radius: f32, look: &Look) {
        if self.shaded.get() && !look.contrast && self.away.get() == (0., 0.) {
            let (r, mut lying) = (self.flip(r), self.lying.borrow_mut());
            if !lying.iter().any(|(o, _)| r.l >= o.l - 0.5 && r.t >= o.t - 0.5 && r.r <= o.r + 0.5 && r.b <= o.b + 0.5) {
                lying.push((r, self.corner_now(r, radius, look)));
            }
        }
    }

    /// Hands the grounds of this window over to their shadow, which comes after so many thousandths of a second.
    fn under(&self, lying: Vec<(Rect, f32)>, wait: u64) {
        let mut name = [0u16; 64];
        let n = unsafe { GetClassNameW(self.window, &mut name) }.max(0) as usize;
        let name = String::from_utf16_lossy(&name[..n]);
        // The settings show styles in small, widgets lie on the desktop itself, and a page within the notch is part of it.
        let none = !self.shaded.get() || matches!(name.as_str(), "DocktEdit" | "DocktDesk" | "DocktWalls" | "DocktHandle" | "DocktGlide") || name == "DocktSheet" && crate::sheet::within();
        let (k, soft) = (self.scale(), self.soft());
        let shapes = if none { Vec::new() } else { lying.into_iter().map(|(r, round)| [r.l * k, r.t * k, r.r * k, r.b * k, round * k]).collect() };
        crate::shade::lies(self.window, shapes, soft, wait);
    }

    /// What a solid style is made of; seen through where someone wants it so.
    fn stuff(&self, r: Rect, radius: f32, look: &Look) {
        if look.glass {
            self.backdrop_of(r, radius, false);
        }
        self.filled_box(r, if look.glass { alpha(tint(look.kit.pane), self.pane(r, look)) } else { rgb(look.kit.ground, 1.) }, radius);
    }

    /// Light of the accent along the rim, strongest at the edge and gone a finger further in.
    fn lit(&self, r: Rect, radius: f32, look: &Look) {
        if look.glow <= 0. {
            return;
        }
        const DEEP: usize = 9;
        for n in 0..DEEP {
            let part = 1. - n as f32 / DEEP as f32;
            self.outlined(r.inset(n as f32, n as f32), alpha(look.accent, look.glow * 0.6 * part * part), (radius - n as f32).max(0.), 1.);
        }
    }

    /// The milk of frosted glass is never quite even: a fine grain that stays where it is on the screen.
    fn grain(&self, r: Rect, radius: f32) {
        const SIDE: usize = 256;
        let much = self.style_now.get().grain;
        if much <= 0. {
            return;
        }
        if self.grain.borrow().as_ref().is_none_or(|g| g.0 != much.to_bits()) {
            let mut pixels = vec![0u8; SIDE * SIDE * 4];
            for (i, p) in pixels.chunks_exact_mut(4).enumerate() {
                let g = crate::kit::grain((i % SIDE) as u32, (i / SIDE) as u32, much);
                let a = g.unsigned_abs().min(255) as u8;
                p.copy_from_slice(&if g > 0 { [a, a, a, a] } else { [0, 0, 0, a] });
            }
            *self.grain.borrow_mut() = self.bitmap(&Picture { width: SIDE as _, height: SIDE as _, pixels, ..Default::default() }).map(|b| (much.to_bits(), b));
        }
        let grain = self.grain.borrow();
        let Some((_, bitmap)) = grain.as_ref() else { return };
        let (t, r, scale) = (self.t(), self.flip(r), self.scale());
        unsafe {
            let mut at = RECT::default();
            _ = GetWindowRect(self.window, &mut at);
            let lay = D2D1_BRUSH_PROPERTIES { opacity: self.arriving.get().0, transform: Matrix3x2 { m11: 1. / scale, m12: 0., m21: 0., m22: 1. / scale, m31: -at.left as f32 / scale, m32: -at.top as f32 / scale } };
            let how = D2D1_BITMAP_BRUSH_PROPERTIES { extendModeX: D2D1_EXTEND_MODE_WRAP, extendModeY: D2D1_EXTEND_MODE_WRAP, interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR };
            let Ok(brush) = t.CreateBitmapBrush(bitmap, Some(&how), Some(&lay)) else { return };
            t.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: radius, radiusY: radius }, &brush);
        }
    }

    /// A box whose upper part goes from one colour to another, `high` deep.
    fn shaded(&self, r: Rect, high: f32, from: Color, to: Color, radius: f32) {
        let r = self.flip(r);
        if let Some(b) = self.run(dot(r.l, r.t), dot(r.l, r.t + high), &[(0., from), (1., to)]) {
            unsafe { self.t().FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: radius, radiusY: radius }, &b) }
        }
    }

    /// A soft light: the colour in the middle, fading to nothing at the edge.
    pub fn glow(&self, at: Dot, radius: f32, color: Color) {
        let at = dot(self.flip_x(at.x), at.y);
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
        self.lies(r, radius, look);
        self.through_to(r, radius, whole, round, look, true);
    }

    /// The ground of a shape alone, without the line around it: `rim` draws that.
    pub fn bare(&self, r: Rect, radius: f32, look: &Look) {
        if self.drops.get() && !look.square && look.glass {
            return self.through_to(r, radius, r, radius, look, false);
        }
        // Its own line lies just outside of what is seen of it.
        let out = if look.shape == Shape::Linux { look.edge() + 0.5 } else { 2. };
        self.surface(r.inset(-out, -out), radius + out, look);
    }

    fn through_to(&self, r: Rect, radius: f32, whole: Rect, round: f32, look: &Look, rim: bool) {
        if !self.drops.get() || look.square || !look.glass {
            return self.surface(r, radius, look);
        }
        ruler::note(ruler::Kind::Ground, self.flip(r), radius, String::new);
        let t = self.t();
        // How far the shape reaches beyond what it becomes. A little, as when it swings past its end: the same glass is
        // drawn out with it. More: glass that reaches as far as the shape, the same one all the way, so that not every
        // picture asks for another.
        let more = (whole.l - r.l).max(r.r - whole.r).max(r.b - whole.b).max(0.);
        let of = if more > 40. { rect(whole.l - if whole.l - r.l > 280. { 460. } else { 300. }, whole.t, whole.r + if whole.l - r.l > 280. { 460. } else { 300. }, whole.b + 240.) } else { whole };
        let Some((pane, there)) = self.pane_of(of, look.corner(round, of.h()), look.dark) else { return self.surface(r, radius, look) };
        let shape = self.flip(rect(r.l, r.t, r.r.max(r.l), r.b.max(r.t)));
        let (corner, onto) = (self.panel_corner(r, radius), rect(there.l.min(shape.l), there.t.min(shape.t), there.r.max(shape.r), there.b.max(shape.b)));
        // Filled with the pane instead of cut out of it: a cut needs a second picture as large as the window every time.
        unsafe {
            let size = pane.GetSize();
            let lay = D2D1_BRUSH_PROPERTIES { opacity: 1., transform: Matrix3x2 { m11: onto.w() / size.width.max(1.), m12: 0., m21: 0., m22: onto.h() / size.height.max(1.), m31: onto.l, m32: onto.t } };
            let how = D2D1_BITMAP_BRUSH_PROPERTIES { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_LINEAR };
            if let Ok(brush) = t.CreateBitmapBrush(&pane, Some(&how), Some(&lay)) {
                t.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: shape.d2d(), radiusX: corner, radiusY: corner }, &brush);
            }
        }
        if rim {
            self.lit_rim(r, radius, look);
        }
    }

    /// The light along the edge of liquid glass.
    fn lit_rim(&self, r: Rect, radius: f32, look: &Look) {
        let r = self.flip(r).inset(0.5, 0.5);
        let ink = |a: f32| rgb(0xFFFFFF, if look.dark { a } else { a * 2.2 });
        if let Some(b) = self.run(dot(r.l, r.t), dot(r.l, r.b), &[(0., ink(0.34)), (0.4, ink(0.08)), (1., ink(0.2))]) {
            unsafe { self.t().DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: radius - 0.5, radiusY: radius - 0.5 }, &b, 1., None) }
        }
    }

    /// The ground of a long thing that grows and shrinks along its length or slides: liquid glass is made for `rest` and
    /// its middle drawn out, while both ends stay as they are.
    pub fn drawn_out(&self, r: Rect, radius: f32, rest: Rect, look: &Look) {
        let still = [r.l - rest.l, r.t - rest.t, r.r - rest.r, r.b - rest.b].iter().all(|d| d.abs() < 0.05);
        if still || !self.drops.get() || look.square || !look.glass || (r.h() - rest.h()).abs() > 0.05 && (r.w() - rest.w()).abs() > 0.05 {
            return self.surface(if still { rest } else { r }, radius, look);
        }
        let Some((pane, _)) = self.pane_of(rest, look.corner(radius, rest.h().min(rest.w())), look.dark) else { return self.surface(r, radius, look) };
        let (t, r) = (self.t(), self.flip(r));
        unsafe {
            let size = pane.GetSize();
            let k = rest.w() / size.width.max(1.);
            // Standing upright, it is drawn out from top to foot in the same way.
            if (r.h() - rest.h()).abs() > 0.05 {
                let k = rest.h() / size.height.max(1.);
                let end = (rest.w() / 2. + 24.).min(rest.h() / 2.).min(r.h() / 2.);
                let how = D2D1_BITMAP_BRUSH_PROPERTIES { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_LINEAR };
                let was = t.GetAntialiasMode();
                t.SetAntialiasMode(D2D1_ANTIALIAS_MODE_ALIASED);
                let pull = (r.h() - 2. * end) / (rest.h() - 2. * end).max(1.);
                for (top, foot, along, begins) in [(r.t, r.t + end, 1., r.t), (r.t + end, r.b - end, pull, r.t + end - end * pull), (r.b - end, r.b, 1., r.b - rest.h())] {
                    let lay = D2D1_BRUSH_PROPERTIES { opacity: 1., transform: Matrix3x2 { m11: r.w() / size.width.max(1.), m12: 0., m21: 0., m22: k * along, m31: r.l, m32: begins } };
                    if let Ok(brush) = t.CreateBitmapBrush(&pane, Some(&how), Some(&lay)) {
                        t.FillRectangle(&D2D_RECT_F { left: r.l, top, right: r.r, bottom: foot }, &brush);
                    }
                }
                t.SetAntialiasMode(was);
                return;
            }
            let end = (rest.h() / 2. + 24.).min(rest.w() / 2.).min(r.w() / 2.);
            let how = D2D1_BITMAP_BRUSH_PROPERTIES { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_LINEAR };
            let was = t.GetAntialiasMode();
            // Where two of the three parts meet each point of the screen belongs to one of them: no line between them.
            t.SetAntialiasMode(D2D1_ANTIALIAS_MODE_ALIASED);
            let pull = (r.w() - 2. * end) / (rest.w() - 2. * end).max(1.);
            for (l, to, across, begins) in [(r.l, r.l + end, 1., r.l), (r.l + end, r.r - end, pull, r.l + end - end * pull), (r.r - end, r.r, 1., r.r - rest.w())] {
                let lay = D2D1_BRUSH_PROPERTIES { opacity: 1., transform: Matrix3x2 { m11: k * across, m12: 0., m21: 0., m22: r.h() / size.height.max(1.), m31: begins, m32: r.t } };
                if let Ok(brush) = t.CreateBitmapBrush(&pane, Some(&how), Some(&lay)) {
                    t.FillRectangle(&D2D_RECT_F { left: l, top: r.t, right: to, bottom: r.b }, &brush);
                }
            }
            t.SetAntialiasMode(was);
        }
    }

    /// The ground of a shape that has just become another one, on its way out: this much of it is still there.
    pub fn parting(&self, r: Rect, radius: f32, much: f32, look: &Look) {
        if self.drops.get() && !look.square && look.glass && much > 0. {
            self.sheet(r, look.corner(radius, r.h()), look.dark, much);
        }
    }

    /// The same corner as `Look::corner` gives the ground.
    fn panel_corner(&self, r: Rect, radius: f32) -> f32 {
        if self.floats.get() {
            return radius.min(r.h() / 2.);
        }
        let own = self.style_now.get().corners[0];
        (radius * own / crate::rules::PANEL).min(r.h() / 2.)
    }

    /// Only what lies outside of this rounded box is drawn from now until `whole_again`.
    fn around(&self, r: Rect, radius: f32) -> bool {
        let t = self.t();
        let r = self.flip(r);
        let all = D2D_RECT_F { left: -4000., top: -4000., right: 8000., bottom: 8000. };
        unsafe {
            let Ok(factory) = self.factory.cast::<ID2D1Factory>() else { return false };
            let (Ok(out), Ok(hole)) = (factory.CreateRectangleGeometry(&all), factory.CreateRoundedRectangleGeometry(&D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: radius, radiusY: radius })) else { return false };
            let both = [out.cast::<ID2D1Geometry>().ok(), hole.cast::<ID2D1Geometry>().ok()];
            let (Ok(shape), Ok(layer)) = (factory.CreateGeometryGroup(D2D1_FILL_MODE_ALTERNATE, &both).and_then(|g| g.cast::<ID2D1Geometry>()), t.CreateLayer(None)) else { return false };
            let mut about = D2D1_LAYER_PARAMETERS {
                contentBounds: all,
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

    /// Only what lies in this rounded box is drawn from now until `whole_again`.
    pub fn within(&self, r: Rect, radius: f32) -> bool {
        let radius = self.panel_corner(r, radius);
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

    /// A plain box from the little picture of a style: exactly these colours and corners, whatever style is worn now.
    pub fn little(&self, p: &crate::little::Piece, at: Dot) {
        let r = self.flip(rect(at.x + p.l, at.y + p.t, at.x + p.r, at.y + p.b));
        let there = self.arriving.get().0;
        let ink = |t: crate::kit::Tint| { let c = tint(t); Color { a: c.a * there, ..c } };
        let shape = |r: Rect, round: f32| D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: round, radiusY: round };
        unsafe {
            if p.from == p.to {
                self.t().FillRoundedRectangle(&shape(r, p.round), &self.brush(&self.t(), ink(p.from)));
            } else {
                // Halfway stands on the line between the two other corners.
                let (w, h) = (r.w().max(1.), r.h().max(1.));
                let long = 2. / (1. / (w * w) + 1. / (h * h));
                let (from, way) = if self.rtl.get() { (dot(r.r, r.t), -1.) } else { (dot(r.l, r.t), 1.) };
                if let Some(b) = self.run(from, dot(from.x + way * long / w, from.y + long / h), &[(0., ink(p.from)), (1., ink(p.to))]) {
                    self.t().FillRoundedRectangle(&shape(r, p.round), &b);
                }
            }
            if p.thick > 0. {
                self.t().DrawRoundedRectangle(&shape(r.inset(p.thick / 2., p.thick / 2.), (p.round - p.thick / 2.).max(0.)), &self.brush(&self.t(), ink(p.line)), p.thick, None);
            }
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
        // With an Arabic word beside the figures the line reads from the right.
        let arabic = text.chars().any(|c| ('\u{621}'..='\u{64A}').contains(&c));
        let wide: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            _ = format.SetReadingDirection(if arabic { DWRITE_READING_DIRECTION_RIGHT_TO_LEFT } else { DWRITE_READING_DIRECTION_LEFT_TO_RIGHT });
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

    /// What somebody types, exactly as wide as it is, and how wide that is. It is never put into another language, and
    /// in an Arabic window a text with Arabic in it reads from the right.
    pub fn typed(&self, text: &str, font: Font, height: f32) -> Option<(IDWriteTextLayout, f32)> {
        let units: Vec<u16> = text.encode_utf16().collect();
        let fonts = self.fonts.borrow();
        let layout = unsafe { self.write.CreateTextLayout(&units, &fonts[font as usize], 100_000., height.max(0.)) }.ok()?;
        let mut m = DWRITE_TEXT_METRICS::default();
        unsafe {
            layout.GetMetrics(&mut m).ok()?;
            if self.rtl.get() && text.chars().any(|c| matches!(c, '\u{0590}'..='\u{08FF}' | '\u{FB1D}'..='\u{FEFC}')) {
                _ = layout.SetReadingDirection(DWRITE_READING_DIRECTION_RIGHT_TO_LEFT);
            }
            _ = layout.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING);
            _ = layout.SetMaxWidth(m.widthIncludingTrailingWhitespace);
        }
        Some((layout, m.widthIncludingTrailingWhitespace))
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
        self.afterglow(r);
        // Quiet words grow a little firmer under the mouse.
        let color = if color.a > 0.4 && color.a < 1. { alpha(color, color.a + (1. - color.a) * 0.6 * self.warmth((r.l + r.r) / 2., (r.t + r.b) / 2.)) } else { color };
        let text = &*crate::words::said(text);
        // Kashkool writes its large headings in capitals.
        let large = (font == Font::Title && self.style_now.get().capitals).then(|| text.to_uppercase());
        let text = large.as_deref().unwrap_or(text);
        self.hear(text, r);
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
        // A box that slides is a hair wider or narrower at each step by the way numbers are kept: that is the same line.
        let (w, h) = ((r.w().max(0.) * 16.).round(), (r.h().max(0.) * 16.).round());
        let stands = arabic as u8 | (wrap as u8) << 1 | match align { Align::Left => 0, Align::Center => 4, Align::Right => 8 };
        let key: Line = (text.to_string(), font, w as u32, h as u32, stands);
        let mut lines = self.lines.borrow_mut();
        if !lines.contains_key(&key) {
            let Some(layout) = self.layout(text, font, w / 16., h / 16.) else { return };
            unsafe {
                if arabic {
                    _ = layout.SetReadingDirection(DWRITE_READING_DIRECTION_RIGHT_TO_LEFT);
                }
                _ = layout.SetTextAlignment(match align {
                    Align::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                    Align::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                    Align::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
                });
                if wrap {
                    _ = layout.SetWordWrapping(DWRITE_WORD_WRAPPING_EMERGENCY_BREAK); // a word longer than the line is broken too
                    _ = layout.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR);
                }
            }
            lines.insert(key.clone(), (layout, 0));
        }
        let Some(line) = lines.get_mut(&key) else { return };
        line.1 = self.picture_no.get();
        let layout = line.0.clone();
        drop(lines);
        if ruler::on() {
            let mut m = DWRITE_TEXT_METRICS::default();
            _ = unsafe { layout.GetMetrics(&mut m) };
            ruler::note(ruler::Kind::Words, rect(r.l + m.left, r.t + m.top, r.l + m.left + m.width, r.t + m.top + m.height), 0., || text.to_string());
        }
        let t = self.t();
        let b = self.brush(&t, color);
        unsafe {
            t.DrawTextLayout(dot(r.l, r.t), &layout, &b, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT | D2D1_DRAW_TEXT_OPTIONS_CLIP);
        }
    }

    fn hear(&self, text: &str, r: Rect) {
        // Signs are letters too, but nothing anybody could read out.
        if crate::speak::asked() && text.chars().any(|c| !matches!(c, '\u{E000}'..='\u{F8FF}')) {
            self.heard.borrow_mut().push((r, text.to_string()));
        }
    }

    /// The words that stand on this place, from the first to the last.
    pub fn words_on(&self, place: Rect) -> String {
        let heard = self.heard.borrow();
        let mut out: Vec<&str> = Vec::new();
        for (r, text) in heard.iter() {
            let (over, middle) = (r.r.min(place.r) - r.l.max(place.l), (r.t + r.b) / 2.);
            if over > r.w() * 0.6 && middle >= place.t && middle <= place.b && !out.contains(&text.as_str()) {
                out.push(text);
            }
        }
        out.join(", ")
    }

    /// The name under a sign, in the middle: on two lines where one is too short for it.
    pub fn named(&self, text: &str, r: Rect, font: Font, color: Color) {
        let long = self.measure(text, font) > r.w();
        self.text_in(text, r, font, color, Align::Center, long);
    }

    pub fn text(&self, text: &str, r: Rect, font: Font, color: Color) {
        self.text_in(text, r, font, color, Align::Left, false);
    }

    /// A thing to do: once it is `done` it is paler and a line goes through it, drawn from its first letter on. `since`:
    /// how long ago that was.
    pub fn crossed(&self, text: &str, r: Rect, font: Font, look: &Look, done: bool, since: u64) {
        let much = if !done { 0. } else if crate::rules::still() { 1. } else { crate::rules::ease(since.min(100_000) as f32 / 260.) };
        self.text(text, r, font, mix(look.text, look.dim, much));
        if much > 0. {
            let (wide, y) = (self.measure(text, font).min(r.w()), ((r.t + r.b) / 2.).round() + 0.5);
            let plain = self.mirrored() && !text.chars().any(|c| matches!(c, '\u{0590}'..='\u{08FF}'));
            // English words in a mirrored window begin at their other end.
            if plain { self.line(dot(r.l + wide, y), dot(r.l + wide * (1. - much), y), look.dim, 1.5) } else { self.line(dot(r.l, y), dot(r.l + wide * much, y), look.dim, 1.5) }
        }
        if much > 0. && much < 1. {
            later(self.window);
        }
    }

    /// In the middle of the box.
    pub fn icon(&self, glyph: u16, r: Rect, size: f32, color: Color) {
        self.afterglow(r);
        let warm = self.warmth((r.l + r.r) / 2., (r.t + r.b) / 2.);
        self.posed(glyph, r, size, color, if warm > 0. && !crate::rules::still() { pose(glyph, warm) } else { REST });
    }

    /// A sign turned, sized and moved about its middle.
    pub fn posed(&self, glyph: u16, r: Rect, size: f32, color: Color, pose: Pose) {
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
        ruler::note(ruler::Kind::Sign, ruler::square(r, size), 0., || format!("{glyph:x}"));
        // Arrows that point along the reading direction point the other way in Arabic.
        let turn = self.rtl.get() && matches!(glyph, glyph::BACK | glyph::FORWARD | glyph::CHEVRON_LEFT | glyph::CHEVRON_RIGHT);
        unsafe {
            let moved = turn || pose != REST;
            if moved {
                let (x, y) = ((r.l + r.r) / 2., (r.t + r.b) / 2.);
                let (sin, cos) = (pose.turn * std::f32::consts::TAU).sin_cos();
                // Things that point along the reading go the other way in Arabic.
                let (way, by) = if self.rtl.get() { (if turn { -1. } else { 1. }, -pose.x) } else { (1., pose.x) };
                let own = Matrix3x2 { m11: cos * pose.size * way, m12: sin * pose.size * way, m21: -sin * pose.size, m22: cos * pose.size, m31: 0., m32: 0. };
                // About the point it hangs from or stands on.
                let (ax, ay) = (x, y + pose.about * size);
                let (px, py) = (ax * own.m11 + ay * own.m21, ax * own.m12 + ay * own.m22);
                t.SetTransform(&(Matrix3x2 { m31: ax - px + by * size, m32: ay - py + pose.y * size, ..own } * self.home()));
            }
            t.DrawText(&[glyph], &*format, &r.d2d(), &b, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
            if moved {
                t.SetTransform(&self.home());
            }
        }
    }

    /// Words at any size, for the few places that show something large: the time on the desktop, a temperature.
    pub fn large(&self, text: &str, r: Rect, size: f32, strong: bool, color: Color, align: Align) {
        self.lettered(text, r, size, strong, false, color, align);
    }

    /// The same, in the letters of a typewriter where `mono` says so.
    pub fn lettered(&self, text: &str, r: Rect, size: f32, strong: bool, mono: bool, color: Color, align: Align) {
        let mut formats = self.icons.borrow_mut();
        let format = formats.entry(-((size * 4.) as i32) * 2 - strong as i32 - 1 - if mono { 100_000 } else { 0 }).or_insert_with(|| unsafe {
            let family = installed(&self.write, if mono { &["Cascadia Mono", "Consolas"] } else { &["Segoe UI Variable Display"] });
            let weight = if strong { DWRITE_FONT_WEIGHT_SEMI_BOLD } else { DWRITE_FONT_WEIGHT_NORMAL };
            let f = self.write.CreateTextFormat(&h(&family), None, weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!("")).expect("a font");
            _ = f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            f
        });
        self.hear(text, r);
        let r = self.flip(r);
        let align = match align {
            Align::Left if self.rtl.get() => Align::Right,
            Align::Right if self.rtl.get() => Align::Left,
            other => other,
        };
        let t = self.t();
        let b = self.brush(&t, color);
        let wide: Vec<u16> = text.encode_utf16().collect();
        // With Arabic in it the line reads from the right: else a sign or the م of a time stands at the wrong end of it.
        // The line then begins at the right.
        let arabic = self.rtl.get() && text.chars().any(|c| matches!(c, '\u{0590}'..='\u{08FF}' | '\u{FB1D}'..='\u{FEFC}'));
        unsafe {
            _ = format.SetReadingDirection(if arabic { DWRITE_READING_DIRECTION_RIGHT_TO_LEFT } else { DWRITE_READING_DIRECTION_LEFT_TO_RIGHT });
            _ = format.SetTextAlignment(match align {
                Align::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                Align::Left if !arabic => DWRITE_TEXT_ALIGNMENT_LEADING,
                Align::Right if arabic => DWRITE_TEXT_ALIGNMENT_LEADING,
                _ => DWRITE_TEXT_ALIGNMENT_TRAILING,
            });
            t.DrawText(&wide, &*format, &r.d2d(), &b, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
        }
    }

    pub fn image(&self, bitmap: &ID2D1Bitmap, r: Rect, opacity: f32) {
        self.afterglow(r);
        // A program's sign lifts a little under the mouse, and settles again.
        let warm = if r.w() < 90. && !crate::rules::still() { self.warmth((r.l + r.r) / 2., (r.t + r.b) / 2.) } else { 0. };
        let (more, up) = (r.w() * 0.045 * warm, r.w() * 0.04 * warm);
        let r = rect(r.l - more, r.t - more - up, r.r + more, r.b + more - up);
        let r = self.flip(r);
        ruler::note(ruler::Kind::Picture, r, 0., String::new);
        unsafe { self.t().DrawBitmap(bitmap, Some(&r.d2d()), opacity * self.arriving.get().0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None) }
    }

    /// A picture that fills a rounded shape: made as large as the shape needs, what does not fit is cut off evenly.
    pub fn picture(&self, bitmap: &ID2D1Bitmap, r: Rect, radius: f32, opacity: f32) {
        let r = self.flip(r);
        ruler::note(ruler::Kind::Picture, r, radius, String::new);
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
        // The window rested and gave everything back: a picture for it needs what it is drawn with.
        if self.target.borrow().is_none() && self.composed.get() {
            _ = self.compose();
        }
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

/// What the pictures of the screen behind opened windows take.
pub fn weigh() -> Vec<(&'static str, usize)> {
    vec![
        ("screen behind the notch", ASIDE.with(|a| a.borrow().as_ref().map_or(0, |a| a.1.len()))),
        ("screen behind the last panel", STRIP.lock().ok().and_then(|s| s.as_ref().map(|s| s.4.pixels.len())).unwrap_or(0)),
        ("screen behind the last panel, for liquid glass", SEEN.lock().ok().and_then(|s| s.as_ref().map(|s| s.sharp.pixels.len() + s.soft.pixels.len())).unwrap_or(0)),
    ]
}
