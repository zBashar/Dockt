//! Wallpapers: pictures for the desktop, looked for by kind or by a word, from places whose pictures are free to
//! use. Each is shown with who made it and under which licence, can be saved as it is or made to the size of this
//! screen, of Full HD or of 4K, and put on the desktop. A picture that is not as wide as the screen is not stretched
//! and not zoomed in: the blanks beside it are filled with the picture itself, blurred.
//!
//! The place: Wikimedia Commons, whose pictures come as large originals with their maker and licence. Each kind
//! opens on pictures chosen by hand (`picks.txt`: links and credits only); a typed word is looked for there freely.
//! Nothing is packed into the program.
use crate::base::*;
use crate::json::Json;
use crate::look::*;
use crate::settings::Settings;
use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows::Win32::UI::Shell::{DESKTOP_SLIDESHOW_OPTIONS, DESKTOP_WALLPAPER_POSITION, DSS_SLIDESHOW, DWPOS_FILL, DesktopWallpaper, FOLDERID_Pictures, IDesktopWallpaper, SHCreateShellItemArrayFromIDLists, SHParseDisplayName, SIGDN_FILESYSPATH};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

pub const CLASS: PCWSTR = w!("DocktWalls");
const WM_OPEN: u32 = WM_APP + 90;
const WM_FOUND: u32 = WM_APP + 91;
const WM_THUMB: u32 = WM_APP + 92;
const WM_DONE: u32 = WM_APP + 93;
/// Writes what the window shows into `walls.txt`, for the tests.
pub const WM_STATE: u32 = WM_APP + 94;
/// The answer of a menu of this window: 1 this screen, 2 all screens, 11 to 14 the sizes to download.
const WM_PICK: u32 = WM_APP + 95;

const WIDE: f32 = 980.;
const HIGH: f32 = 660.;
/// The kinds at the side need so much.
const LEAST: f32 = 600.;
const HEAD: f32 = 58.;
const SIDE: f32 = 172.;
const FOOT: f32 = 34.;
const GAP: f32 = 10.;

/// The kinds, and the words they are looked for with.
pub const KINDS: [(&str, &str); 15] = [
    // Drawn here, one for each style in light and in dark; there is nothing after them.
    ("Dockt styles", "drawn"),
    ("Nature", "cm:incategory:\"Featured pictures on Wikimedia Commons\" forest fog"),
    ("Mountains", "cm:incategory:\"Featured pictures on Wikimedia Commons\" mountain lake"),
    ("Space", "cm:incategory:\"Featured pictures on Wikimedia Commons\" nebula"),
    ("Minimal", "cm:incategory:\"Quality images\" minimalist"),
    ("Datums", "cm:incategory:\"Quality images\" modern facade lines"),
    ("Geometric", "cm:incategory:\"Featured pictures on Wikimedia Commons\" staircase spiral"),
    ("Contrast", "cm:incategory:\"Featured pictures on Wikimedia Commons\" black and white"),
    ("Black", "cm:incategory:\"Featured pictures on Wikimedia Commons\" night dark"),
    ("Architecture", "cm:incategory:\"Featured pictures on Wikimedia Commons\" modern architecture"),
    ("City", "cm:incategory:\"Featured pictures on Wikimedia Commons\" skyline night"),
    ("Retro", "cm:incategory:\"Quality images\" neon sign night"),
    ("Aesthetic", "cm:incategory:\"Featured pictures on Wikimedia Commons\" sunset clouds"),
    ("Aurora", "cm:incategory:\"Featured pictures on Wikimedia Commons\" aurora"),
    // Drawn here, in the spirit of a Mac's desktop; landscapes of that calm kind follow them.
    ("Mac style", "cm:incategory:\"Featured pictures on Wikimedia Commons\" dunes"),
];

/// The ways a picture is made to the size of a screen.
const FITS: [&str; 3] = ["Fit with blur", "Fill", "Fit"];

#[derive(Clone, Default, Debug)]
pub struct Wall {
    pub title: String,
    pub author: String,
    pub licence: String,
    pub licence_page: String,
    /// Its page at the place it comes from.
    pub page: String,
    pub full: String,
    pub small: String,
    pub wide: u32,
    pub tall: u32,
    pub from: String,
}

fn escaped(words: &str) -> String {
    words.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// Text out of a piece of a web page: without its tags, with its signs as they are meant.
fn plain(html: &str) -> String {
    let (mut out, mut inside) = (String::new(), false);
    for c in html.chars() {
        match c {
            '<' => inside = true,
            '>' => inside = false,
            _ if !inside => out.push(c),
            _ => {}
        }
    }
    out.replace("&amp;", "&").replace("&quot;", "\"").replace("&#039;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&nbsp;", " ").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Pictures that are not for a desktop everyone may see.
fn decent(w: &Wall) -> bool {
    let title = w.title.to_lowercase();
    !["nude", "naked", "erotic", "nsfw", "sex", "porn", "topless", "lingerie", "fetish", "bikini"].iter().any(|bad| title.contains(bad))
}


/// The last question found nobody to answer it.
static OFFLINE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// `best`: only what the people of Commons chose as their featured pictures.
fn from_commons(words: &str, page: u32, best: bool) -> Vec<Wall> {
    // "cm:" before the words: asked just as written.
    let (words, best) = match words.strip_prefix("cm:") {
        Some(words) => (words, false),
        None => (words, best),
    };
    let ask = format!("{words} filetype:bitmap filew:>2500{}", if best { " incategory:Featured_pictures_on_Wikimedia_Commons" } else { "" });
    let place = format!(
        "https://commons.wikimedia.org/w/api.php?action=query&format=json&generator=search&gsrnamespace=6&gsrlimit=30&gsroffset={}&gsrsearch={}&prop=imageinfo&iiprop=url%7Csize%7Cextmetadata&iiurlwidth=500&iiextmetadatafilter=Artist%7CLicenseShortName%7CLicenseUrl",
        (page - 1) * 30,
        escaped(&ask)
    );
    let answer = crate::update::fetch(&place, 4 << 20);
    OFFLINE.store(answer.is_none(), Ordering::Relaxed);
    let Some(answer) = answer else { return Vec::new() };
    let Some(json) = Json::read(&String::from_utf8_lossy(&answer)) else { return Vec::new() };
    let mut found: Vec<(f64, Wall)> = json
        .get("query")
        .get("pages")
        .values()
        .into_iter()
        .filter_map(|p| {
            let about = p.get("imageinfo").list().first()?;
            let more = about.get("extmetadata");
            let title = p.get("title").text().trim_start_matches("File:");
            let title = title.rsplit_once('.').map_or(title, |(name, _)| name).replace('_', " ");
            Some((
                p.get("index").number(),
                Wall {
                    title,
                    author: plain(more.get("Artist").get("value").text()),
                    licence: plain(more.get("LicenseShortName").get("value").text()),
                    licence_page: more.get("LicenseUrl").get("value").text().into(),
                    page: about.get("descriptionurl").text().into(),
                    full: about.get("url").text().into(),
                    small: about.get("thumburl").text().into(),
                    wide: about.get("width").number() as u32,
                    tall: about.get("height").number() as u32,
                    from: "Wikimedia Commons".into(),
                },
            ))
        })
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|f| f.1).collect()
}

/// The wallpaper of a style.
fn of_style(n: usize, dark: bool) -> Wall {
    let (style, title) = crate::scenes::SCENES[n];
    let title = format!("{}{}{} ({})", crate::words::said(title), crate::words::comma(), crate::words::said(if dark { "Dark" } else { "Light" }).to_lowercase(), crate::words::said(style));
    let full = format!("drawn:style {n} {}", if dark { "dark" } else { "light" });
    Wall { title, author: "Dockt".into(), licence: "Free to use".into(), small: full.clone(), full, wide: 7680, tall: 4320, from: "Made by Dockt".into(), ..Default::default() }
}

/// Dockt's own wallpapers in their order: light and dark of each style, then the drawn landscapes.
pub fn own_ones() -> Vec<Wall> {
    let mut all: Vec<Wall> = (0..crate::scenes::SCENES.len()).flat_map(|n| [false, true].map(|dark| of_style(n, dark))).collect();
    all.extend(picked("Mac style"));
    all
}

/// Which of `own_ones` is on the desktop.
pub fn worn() -> Option<usize> {
    if !Settings::load().live.is_empty() {
        return None;
    }
    let on: Vec<String> = now_on().into_iter().map(|w| w.1).collect();
    own_ones().iter().position(|w| on.iter().any(|path| is_file_of(path, w)))
}

fn is_file_of(path: &str, w: &Wall) -> bool {
    leaf(path).strip_prefix(&file_name(w)).is_some_and(|rest| rest.starts_with(' ') && rest.trim_start().starts_with(|c: char| c.is_ascii_digit()))
}

/// Whether the wallpaper of this style is the one on the desktop.
pub fn wears(style: &str, dark: bool) -> bool {
    let n = crate::scenes::SCENES.iter().position(|s| s.0 == style).unwrap_or(0);
    worn() == Some(n * 2 + dark as usize)
}

/// Puts one of `own_ones` on every screen, only ever after a press on it. Says when it is there.
pub fn put_own(which: usize, done: impl FnOnce(bool) + Send + 'static) {
    let Some(wall) = own_ones().into_iter().nth(which) else { return done(false) };
    still();
    std::thread::spawn(move || done(work(&wall, Job::Set, 0, screen()).0.starts_with("Wallpaper applied")));
}

/// Puts the wallpaper of a style on the desktop.
pub fn put_of_style(style: &str, dark: bool, done: impl FnOnce(bool) + Send + 'static) {
    let n = crate::scenes::SCENES.iter().position(|s| s.0 == style).unwrap_or(0);
    put_own(n * 2 + dark as usize, done);
}

/// One that moves would lie over a picture: it is turned off.
fn still() {
    let mut settings = Settings::load();
    if !settings.live.is_empty() {
        settings.live.clear();
        settings.save();
        crate::live::read();
    }
}

// ---------------------------------------------------------------- the desktop's own wallpaper

fn desktop() -> Option<IDesktopWallpaper> {
    unsafe { CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL).ok() }
}

fn taken(p: PWSTR) -> String {
    let words = if p.is_null() { String::new() } else { unsafe { p.to_string().unwrap_or_default() } };
    unsafe { CoTaskMemFree(Some(p.0 as *const _)) };
    words
}

/// The screens as the desktop knows them: the name of each and where it is. Unplugged ones are left out.
fn screens(d: &IDesktopWallpaper) -> Vec<(String, RECT)> {
    unsafe {
        (0..d.GetMonitorDevicePathCount().unwrap_or(0))
            .filter_map(|i| {
                let id = taken(d.GetMonitorDevicePathAt(i).ok()?);
                let place = d.GetMonitorRECT(&h(&id)).ok()?;
                (place.right > place.left && place.bottom > place.top).then_some((id, place))
            })
            .collect()
    }
}

/// The picture on every screen: the screen's name, and the file.
fn now_on() -> Vec<(String, String)> {
    let mut all: Vec<(String, String)> = desktop().map(|d| screens(&d).into_iter().filter_map(|(id, _)| Some((id.clone(), taken(unsafe { d.GetWallpaper(&h(&id)) }.ok()?)))).collect()).unwrap_or_default();
    if all.iter().all(|a| a.1.is_empty()) {
        all = vec![(String::new(), reg_text("Control Panel\\Desktop", "WallPaper").unwrap_or_default())];
    }
    all
}

fn before_file() -> String {
    join(&crate::settings::folder(), "wallpaper-before.txt")
}

/// Windows' own copies of what is on the desktop: written over as soon as another picture is put there.
fn windows_copy(d: Option<&IDesktopWallpaper>, id: &str, each: bool) -> Option<Vec<u8>> {
    let folder = join(&std::env::var("APPDATA").ok()?, "Microsoft\\Windows\\Themes");
    let read = |name: &str| std::fs::read(join(&folder, name)).ok().filter(|b| ending(b).is_some());
    let place = d.filter(|_| each && !id.is_empty()).and_then(|d| unsafe { (0..d.GetMonitorDevicePathCount().ok()?).position(|i| d.GetMonitorDevicePathAt(i).is_ok_and(|p| taken(p) == id)) });
    place.and_then(|n| read(&format!("Transcoded_{n:03}")).or_else(|| read(&format!("TranscodedWallpaper_{n:03}")))).or_else(|| read("TranscodedWallpaper"))
}

/// What a file of a picture ends with, by how it begins. None: no picture that Windows puts on the desktop.
fn ending(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0xFF, 0xD8, ..] => Some("jpg"),
        [0x89, b'P', b'N', b'G', ..] => Some("png"),
        [b'B', b'M', ..] => Some("bmp"),
        [b'G', b'I', b'F', ..] => Some("gif"),
        [b'I', b'I', 42, 0, ..] | [b'M', b'M', 0, 42, ..] => Some("tif"),
        [_, _, _, _, b'f', b't', b'y', b'p', ..] => Some("heic"),
        _ => None,
    }
}

/// A copy of the picture of a screen in Dockt's own folder: people clear out their downloads, and Windows' own copy goes
/// with the next picture. Empty when there is nothing to copy.
fn own_copy(path: &str, copy: impl FnOnce() -> Option<Vec<u8>>, id: &str) -> String {
    let small = std::fs::metadata(path).is_ok_and(|m| m.len() < 64 << 20);
    let Some(bytes) = small.then(|| std::fs::read(path).ok()).flatten().filter(|b| ending(b).is_some()).or_else(copy) else { return String::new() };
    let stem = format!("wallpaper-own-{:08x}", id.bytes().fold(0x811C_9DC5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193)));
    let to = join(&crate::settings::folder(), &format!("{stem}.{}", ending(&bytes).unwrap_or("jpg")));
    if crate::base::keep(&to, &bytes).is_err() {
        return String::new();
    }
    // One of an earlier time with another ending.
    for old in ["jpg", "png", "bmp", "gif", "tif", "heic"].map(|e| join(&crate::settings::folder(), &format!("{stem}.{e}"))) {
        if old != to {
            _ = std::fs::remove_file(old);
        }
    }
    to
}

/// The pictures Windows changes by itself, when it does: how, how often, and the folder or the files.
fn slides(d: &IDesktopWallpaper) -> Option<String> {
    unsafe {
        if d.GetStatus().ok()?.0 & DSS_SLIDESHOW.0 == 0 {
            return None;
        }
        let all = d.GetSlideshow().ok()?;
        let paths: Vec<String> = (0..all.GetCount().ok()?.min(500)).filter_map(|i| Some(taken(all.GetItemAt(i).ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?))).collect();
        let (mut how, mut tick) = (DESKTOP_SLIDESHOW_OPTIONS(0), 0u32);
        _ = d.GetSlideshowOptions(&mut how, &mut tick);
        (!paths.is_empty()).then(|| format!("{}\t{tick}\t{}", how.0, paths.join("\t")))
    }
}

fn slides_back(d: &IDesktopWallpaper, said: &str) -> bool {
    unsafe {
        let mut parts = said.split('\t');
        let (Some(how), Some(tick)) = (parts.next().and_then(|n| n.parse().ok()), parts.next().and_then(|n| n.parse().ok())) else { return false };
        let ids: Vec<*const windows::Win32::UI::Shell::Common::ITEMIDLIST> = parts
            .filter_map(|path| {
                let mut id = std::ptr::null_mut();
                SHParseDisplayName(&h(path), None, &mut id, 0, None).ok()?;
                Some(id as *const _)
            })
            .collect();
        let done = !ids.is_empty() && SHCreateShellItemArrayFromIDLists(&ids).is_ok_and(|all| d.SetSlideshow(&all).is_ok());
        if done && tick > 0 {
            _ = d.SetSlideshowOptions(DESKTOP_SLIDESHOW_OPTIONS(how), tick);
        }
        ids.iter().for_each(|id| CoTaskMemFree(Some(*id as *const _)));
        done
    }
}

/// Remembers the person's own picture before one from here takes its place. One of ours is never "their own".
fn remember() {
    let on = now_on();
    let ours = pictures_folder().to_lowercase();
    let is_ours = |path: &str| path.to_lowercase().starts_with(&ours);
    // No picture at all, only a colour, is worth remembering too.
    if on.iter().all(|(_, path)| path.is_empty() || is_ours(path)) && on.iter().any(|(_, path)| is_ours(path)) {
        return;
    }
    // A screen that wears one of ours already keeps what was remembered for it.
    let before = crate::base::words_in(before_file()).unwrap_or_default();
    let known = |id: &str| before.lines().filter_map(|l| l.split_once('\t')).find(|l| l.0 == id).map(|l| l.1.to_string());
    let d = desktop();
    let way = d.as_ref().and_then(|d| unsafe { d.GetPosition() }.ok()).map_or(DWPOS_FILL.0, |p| p.0);
    let mut out = format!("{way}\r\n");
    let mixed = on.iter().any(|(_, path)| is_ours(path));
    if let Some(slides) = if mixed { known("slides") } else { d.as_ref().and_then(slides) } {
        out += &format!("slides\t{slides}\r\n");
    }
    let each = on.iter().any(|o| o.1 != on[0].1);
    for (id, path) in on {
        let line = match known(&id) {
            Some(line) if is_ours(&path) => line,
            _ if path.is_empty() || is_ours(&path) => path,
            _ => format!("{path}\t{}", own_copy(&path, || windows_copy(d.as_ref(), &id, each), &id)),
        };
        out += &format!("{id}\t{line}\r\n");
    }
    _ = crate::base::keep(before_file(), out);
}

/// Whether there is a picture of the person's own to go back to.
pub fn can_go_back() -> bool {
    std::path::Path::new(&before_file()).exists()
}

/// The person's own picture is on the desktop again, as it was. False: neither its file nor a copy of it is there.
pub fn go_back(done: impl FnOnce(bool) + Send + 'static) {
    still();
    std::thread::spawn(move || {
        let _com = Com::start();
        done(back_again());
    });
}

fn back_again() -> bool {
    let there = |path: &str| std::path::Path::new(path).is_file();
    let text = crate::base::words_in(before_file()).unwrap_or_default();
    let mut lines = text.lines();
    let way: i32 = lines.next().and_then(|w| w.parse().ok()).unwrap_or(DWPOS_FILL.0);
    let Some(d) = desktop() else { return false };
    let (mut fine, mut moves) = (false, false);
    for (id, rest) in lines.filter_map(|l| l.split_once('\t')) {
        if id == "slides" {
            moves = slides_back(&d, rest);
            continue;
        }
        let (path, copy) = rest.split_once('\t').unwrap_or((rest, ""));
        if moves {
            continue;
        }
        if path.is_empty() {
            // There was only a colour.
            if id.is_empty() {
                let none = [0u16; 1];
                fine |= unsafe { SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, Some(none.as_ptr() as *mut _), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE) }.is_ok();
            }
            continue;
        }
        // Windows' own copy holds the picture of now, not the one of then.
        let gone = !there(path) || path.to_lowercase().contains("\\microsoft\\windows\\themes\\");
        let path = if gone && there(copy) { copy } else { path };
        if there(path) {
            let name = h(id);
            fine |= unsafe { d.SetWallpaper(if id.is_empty() { PCWSTR::null() } else { PCWSTR(name.as_ptr()) }, &h(path)) }.is_ok();
        }
    }
    if fine || moves {
        unsafe { _ = d.SetPosition(DESKTOP_WALLPAPER_POSITION(way)) };
        _ = std::fs::remove_file(before_file());
    }
    fine || moves
}

/// For the tests: puts one of Dockt's own there, or goes back, and writes into `papers.txt` how it went.
pub fn try_out(which: &str) {
    let _com = Com::start();
    let went = match which.parse::<usize>() {
        Ok(n) => own_ones().get(n).map_or(String::new(), |w| work(w, Job::Set, 0, screen()).0),
        Err(_) => format!("back {}", back_again()),
    };
    _ = std::fs::write(join(&crate::settings::folder(), "papers.txt"), format!("{went}\r\n{:?}\r\n{}", now_on(), crate::base::words_in(before_file()).unwrap_or_default()));
}

/// "Dockt wallpapers" in the menu of the desktop, where wallpapers are looked for. `on` false takes it away again.
pub fn in_desktop_menu(on: bool) {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RegDeleteTreeW};
    const PLACE: &str = "Software\\Classes\\DesktopBackground\\Shell\\Dockt";
    if !on {
        unsafe { _ = RegDeleteTreeW(HKEY_CURRENT_USER, &h(PLACE)) };
        return;
    }
    let own = std::env::current_exe().unwrap_or_default().to_string_lossy().into_owned();
    let words = if crate::words::arabic() { "خلفيات Dockt" } else { "Dockt wallpapers" };
    let command = format!("\"{own}\" --wallpapers");
    for (key, name, value) in [(PLACE.to_string(), "MUIVerb", words.to_string()), (PLACE.to_string(), "Icon", format!("\"{own}\",0")), (format!("{PLACE}\\command"), "", command)] {
        if reg_text(&key, name).as_deref() != Some(value.as_str()) {
            reg_write(&key, name, &value);
        }
    }
}

/// The pictures chosen by hand for a kind: one line each in `picks.txt`, with its maker, licence and pages.
fn picked(kind: &str) -> Vec<Wall> {
    if kind == "Dockt styles" {
        // The two of the style that is on come first.
        let on = crate::scenes::SCENES.iter().position(|s| s.0 == Settings::load().style().name).unwrap_or(0);
        let mut order: Vec<usize> = (0..crate::scenes::SCENES.len()).collect();
        order.sort_by_key(|n| *n != on);
        return order.into_iter().flat_map(|n| [true, false].map(|dark| of_style(n, dark))).collect();
    }
    if kind == "Mac style" {
        // These are not fetched: Dockt draws them itself, as large as the screen.
        return crate::drawn::SCENES.iter().map(|(name, title)| Wall { title: crate::words::said(title).into_owned(), author: "Dockt".into(), licence: "Free to use".into(), licence_page: String::new(), page: String::new(), full: format!("drawn:{name}"), small: format!("drawn:{name}"), wide: 7680, tall: 4320, from: "Made by Dockt".into() }).collect();
    }
    include_str!("picks.txt")
        .lines()
        .filter_map(|line| {
            let f: Vec<&str> = line.split('\t').collect();
            (f.len() == 11 && f[0] == kind).then(|| Wall {
                title: f[1].into(),
                author: f[2].into(),
                licence: f[3].into(),
                licence_page: f[4].into(),
                page: f[5].into(),
                full: f[6].into(),
                small: f[7].into(),
                wide: f[8].parse().unwrap_or(0),
                tall: f[9].parse().unwrap_or(0),
                from: f[10].into(),
            })
        })
        .collect()
}

/// Wide and large enough for a desktop, with a licence, and decent.
fn good(w: &Wall) -> bool {
    w.wide >= 1600 && w.wide > w.tall && w.full.starts_with("https://") && w.small.starts_with("https://") && !w.licence.is_empty() && decent(w)
}

/// Pictures for these words from one of the two places (0 Openverse, 1 Wikimedia Commons). Page 1 is the first.
pub fn search(place: usize, words: &str, page: u32, best: bool) -> Vec<Wall> {
    let mut all = match place {
        // Openverse is not asked any more: it stops answering after a handful of questions and hands out small pictures.
        0 => Vec::new(),
        _ => from_commons(words, page, best),
    };
    all.retain(good);
    all
}

// ---------------------------------------------------------------- making a picture fit a screen

fn paste(onto: &mut [u8], wide: usize, tall: usize, p: &Picture, feather: usize) {
    let (pw, ph) = (p.width as usize, p.height as usize);
    let (ox, oy) = ((wide as i64 - pw as i64) / 2, (tall as i64 - ph as i64) / 2);
    // The edges of the picture melt into what is beside it, only where there is something beside it.
    let (soft_x, soft_y) = (if pw < wide { feather } else { 0 }, if ph < tall { feather } else { 0 });
    for y in 0..tall {
        let sy = y as i64 - oy;
        if sy < 0 || sy >= ph as i64 {
            continue;
        }
        let near_y = (sy as usize).min(ph - 1 - sy as usize);
        let part_y = if soft_y > 0 { ((near_y as f32 + 0.5) / soft_y as f32).min(1.) } else { 1. };
        for x in 0..wide {
            let sx = x as i64 - ox;
            if sx < 0 || sx >= pw as i64 {
                continue;
            }
            let near_x = (sx as usize).min(pw - 1 - sx as usize);
            let part_x = if soft_x > 0 { ((near_x as f32 + 0.5) / soft_x as f32).min(1.) } else { 1. };
            let part = part_x * part_y;
            let (from, to) = ((sy as usize * pw + sx as usize) * 4, (y * wide + x) * 4);
            if part >= 1. {
                onto[to..to + 3].copy_from_slice(&p.pixels[from..from + 3]);
            } else {
                // Smooth at both ends, so no line shows where the melting starts.
                let part = part * part * (3. - 2. * part);
                for c in 0..3 {
                    onto[to + c] = (onto[to + c] as f32 + (p.pixels[from + c] as f32 - onto[to + c] as f32) * part) as u8;
                }
            }
        }
    }
}

/// The picture in `bytes` as one of exactly `wide` by `tall`. `fit` 0: whole, with the blanks filled by the picture
/// itself, blurred and a little darker; 1: cut to fill; 2: whole, on black.
pub fn fitted(bytes: &[u8], wide: u32, tall: u32, fit: usize) -> Option<Picture> {
    let (w, h) = (wide as usize, tall as usize);
    let mut pixels = vec![0u8; w * h * 4];
    pixels.chunks_exact_mut(4).for_each(|p| p[3] = 255);
    let (own_w, own_h) = crate::media::size_of_picture(bytes)?;
    // Nearly the same shape already: a sliver cut off is better than a sliver of blur.
    let same = ((own_w as f64 / own_h as f64) / (wide as f64 / tall as f64) - 1.).abs() < 0.04;
    if fit == 1 || same {
        let p = crate::media::decode_fit(bytes, wide, tall, false)?;
        paste(&mut pixels, w, h, &p, 0);
    } else {
        if fit == 0 {
            // What fills the blanks: the picture, large enough to cover the screen, read small, blurred, and spread out.
            let (sw, sh) = ((w / 12).max(8), (h / 12).max(8));
            let small = crate::media::decode_fit(bytes, sw as u32, sh as u32, false)?;
            let (aw, ah) = (small.width as usize, small.height as usize);
            let mut soft = small.pixels.clone();
            for _ in 0..3 {
                crate::glass::smear(&mut soft, aw, ah, (aw / 28).max(2), false);
                crate::glass::smear(&mut soft, aw, ah, (aw / 28).max(2), true);
            }
            let (ox, oy) = ((aw as f32 - sw as f32) / 2., (ah as f32 - sh as f32) / 2.);
            for y in 0..h {
                let fy = ((y as f32 + 0.5) * sh as f32 / h as f32 - 0.5 + oy).clamp(0., ah as f32 - 1.);
                let (y0, ty) = (fy as usize, fy.fract());
                let y1 = (y0 + 1).min(ah - 1);
                for x in 0..w {
                    let fx = ((x as f32 + 0.5) * sw as f32 / w as f32 - 0.5 + ox).clamp(0., aw as f32 - 1.);
                    let (x0, tx) = (fx as usize, fx.fract());
                    let x1 = (x0 + 1).min(aw - 1);
                    for c in 0..3 {
                        let top = soft[(y0 * aw + x0) * 4 + c] as f32 * (1. - tx) + soft[(y0 * aw + x1) * 4 + c] as f32 * tx;
                        let bottom = soft[(y1 * aw + x0) * 4 + c] as f32 * (1. - tx) + soft[(y1 * aw + x1) * 4 + c] as f32 * tx;
                        pixels[(y * w + x) * 4 + c] = ((top * (1. - ty) + bottom * ty) * 0.78) as u8;
                    }
                }
            }
        }
        let p = crate::media::decode_fit(bytes, wide, tall, true)?;
        paste(&mut pixels, w, h, &p, if fit == 0 { (w.max(h) / 28).max(8) } else { 0 });
    }
    Some(Picture { key: String::new(), width: wide as i32, height: tall as i32, pixels })
}

/// The first screen, in its own pixels.
fn screen() -> RECT {
    unsafe { RECT { left: 0, top: 0, right: GetSystemMetrics(SM_CXSCREEN).max(1), bottom: GetSystemMetrics(SM_CYSCREEN).max(1) } }
}

/// The screen this window is on.
fn screen_of(window: HWND) -> RECT {
    let mut about = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    if unsafe { GetMonitorInfoW(MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST), &mut about) }.as_bool() { about.rcMonitor } else { screen() }
}

fn size(r: &RECT) -> (u32, u32) {
    ((r.right - r.left).max(1) as u32, (r.bottom - r.top).max(1) as u32)
}

fn file_name(w: &Wall) -> String {
    let mut name: String = w.title.chars().filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_')).take(60).collect::<String>().trim().to_string();
    if name.is_empty() {
        name = "Wallpaper".into();
    }
    name
}

fn pictures_folder() -> String {
    let folder = join(&known_folder(&FOLDERID_Pictures), "Dockt wallpapers");
    _ = std::fs::create_dir_all(&folder);
    folder
}

/// What can be done with a picture: put on the desktop, or saved for this screen, as Full HD, as 4K, as it is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Job {
    /// On the desktop: on all screens, or on the one that is meant.
    Set,
    Here,
    Screen,
    FullHd,
    FourK,
    Original,
}

/// Does it, and says in a line how it went. The second answer: the file that was written.
/// `meant` is the screen it is asked for on.
fn work(w: &Wall, job: Job, fit: usize, meant: RECT) -> (String, String) {
    let _com = Com::start();
    let drawn = w.full.strip_prefix("drawn:");
    let bytes = if drawn.is_some() { Vec::new() } else {
        let Some(bytes) = crate::update::fetch(&w.full, 160 << 20) else { return ("Couldn't download the image".into(), String::new()) };
        bytes
    };
    let (name, folder) = (file_name(w), pictures_folder());
    // A drawn picture has no file of its own: its "original" is the picture made for this screen.
    let job = if drawn.is_some() && job == Job::Original { Job::Screen } else { job };
    if job == Job::Original {
        let ending = w.full.rsplit_once('.').map(|(_, e)| e.to_lowercase()).filter(|e| matches!(e.as_str(), "jpg" | "jpeg" | "png" | "webp" | "gif" | "tif" | "tiff")).unwrap_or_else(|| "jpg".into());
        let path = join(&folder, &format!("{name}.{ending}"));
        return if std::fs::write(&path, &bytes).is_ok() { ("Saved to Pictures, Dockt wallpapers".into(), path) } else { ("Couldn't save the file".into(), String::new()) };
    }
    let (wide, tall) = match job {
        Job::FullHd => (1920, 1080),
        Job::FourK => (3840, 2160),
        _ => size(&meant),
    };
    if matches!(job, Job::Set | Job::Here) {
        return put(w, &bytes, fit, meant, job == Job::Set);
    }
    let picture = match drawn {
        Some(name) => crate::drawn::draw(name, wide as usize, tall as usize),
        None => match fitted(&bytes, wide, tall, fit) { Some(p) => p, None => return ("Couldn't open the image".into(), String::new()) },
    };
    let path = join(&folder, &format!("{name} {wide}x{tall}.jpg"));
    if !crate::media::save_jpeg(&path, &picture) {
        return ("Couldn't save the file".into(), String::new());
    }
    ("Saved to Pictures, Dockt wallpapers".into(), path)
}

/// On the desktop: made for each screen exactly as large as it is, so that Windows only has to show it.
fn put(w: &Wall, bytes: &[u8], fit: usize, meant: RECT, all: bool) -> (String, String) {
    remember();
    let mut made: Vec<((u32, u32), String)> = Vec::new();
    let mut file = |(wide, tall): (u32, u32)| -> std::result::Result<String, &'static str> {
        if let Some(m) = made.iter().find(|m| m.0 == (wide, tall)) {
            return Ok(m.1.clone());
        }
        let picture = match w.full.strip_prefix("drawn:") {
            Some(name) => crate::drawn::draw(name, wide as usize, tall as usize),
            None => fitted(bytes, wide, tall, fit).ok_or("Couldn't open the image")?,
        };
        let path = join(&pictures_folder(), &format!("{} {wide}x{tall}.jpg", file_name(w)));
        if !crate::media::save_jpeg(&path, &picture) {
            return Err("Couldn't save the file");
        }
        made.push(((wide, tall), path.clone()));
        Ok(path)
    };
    let d = desktop();
    let places = d.as_ref().map(screens).unwrap_or_default();
    let mut last = String::new();
    if let Some(d) = d.filter(|_| places.len() > 1) {
        let mut fine = false;
        for (id, place) in places.iter().filter(|(_, r)| all || (r.left, r.top) == (meant.left, meant.top)) {
            match file(size(place)) {
                Ok(path) => {
                    fine |= unsafe { d.SetWallpaper(&h(id), &h(&path)) }.is_ok();
                    last = path;
                }
                Err(why) => return (why.into(), String::new()),
            }
        }
        unsafe { _ = d.SetPosition(DWPOS_FILL) };
        return (if fine { "Wallpaper applied" } else { "Couldn't set the wallpaper" }.into(), last);
    }
    let path = match file(size(&meant)) {
        Ok(path) => path,
        Err(why) => return (why.into(), String::new()),
    };
    reg_write("Control Panel\\Desktop", "WallpaperStyle", "10");
    reg_write("Control Panel\\Desktop", "TileWallpaper", "0");
    let wide_path: Vec<u16> = path.encode_utf16().chain([0]).collect();
    let set = unsafe { SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, Some(wide_path.as_ptr() as *mut _), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE) };
    (if set.is_ok() { "Wallpaper applied" } else { "Couldn't set the wallpaper" }.into(), path)
}

fn pick_video(owner: HWND) -> Option<String> {
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::{FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH};
    unsafe {
        let ask: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        _ = ask.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: w!("Videos"), pszSpec: w!("*.mp4;*.m4v;*.mov;*.wmv;*.avi;*.mkv;*.webm") }]);
        ask.Show(Some(owner)).ok()?;
        let name = ask.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path = name.to_string().ok();
        CoTaskMemFree(Some(name.0 as *const _));
        path
    }
}

// ---------------------------------------------------------------- the window

#[derive(Clone, Copy, Debug, PartialEq)]
enum Hit {
    Close,
    Kind(usize),
    Field,
    Tile(usize),
    Back,
    Fit(usize),
    /// The one main button, and the sizes to download.
    Put,
    Download,
    Page,
    Licence,
    Folder,
    /// The wallpapers that move: the list of them, one of the scenes, a video from the PC, none.
    Moving,
    Scene(usize),
    Space(usize),
    Video,
    Still,
    /// Makes the window small, out of the way of the desktop, or big again.
    Tiny,
}

struct Walls {
    hwnd: HWND,
    canvas: Canvas,
    look: Look,
    square: bool,
    /// The kind that is shown, when no word was typed for.
    kind: usize,
    typed: String,
    /// The words the pictures on show were looked for with.
    asked: String,
    /// Raised with every new question, so that late answers to an old one are dropped.
    turn: usize,
    page: u32,
    waiting: bool,
    /// How many of the two places have not answered yet, and whether one of them had something.
    pending: usize,
    came: bool,
    /// The last page came back empty: there is no more.
    ended: bool,
    found: Vec<Wall>,
    small: Vec<Option<(ID2D1Bitmap, u64)>>,
    /// The stills of the scenes of space, while they are on show.
    stills: Vec<Option<ID2D1Bitmap>>,
    kept: Vec<Option<Picture>>,
    /// How far the pictures are moved up, and how far they are meant to be: the first follows the second softly.
    moved: f32,
    aim: f32,
    open: Option<usize>,
    opened: u64,
    fit: usize,
    /// The line a word is typed into, and where its text is.
    line: crate::field::Field,
    line_at: Rect,
    /// The window is small, out of the way, and how big it was before.
    tiny: bool,
    full: (i32, i32),
    busy: bool,
    note: String,
    zones: Vec<(Rect, Hit)>,
    hot: Option<Hit>,
    /// What the mouse went down on: let go on something else, nothing was meant.
    down: Option<Hit>,
    born: u64,
    gone: u64,
    /// For choosing pictures by eye in the tests: each shows its number.
    numbered: bool,
    /// The wallpapers that move are on show.
    moving: bool,
    /// How high the window is: less than it would like on a small screen.
    tall: f32,
}

thread_local! {
    static THE: RefCell<Option<Walls>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Walls) -> R) -> Option<R> {
    THE.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(f)))
}

impl Walls {
    fn redraw(&self) {
        unsafe { _ = InvalidateRect(Some(self.hwnd), None, false) }
    }

    fn visible(&self) -> bool {
        unsafe { IsWindowVisible(self.hwnd).as_bool() }
    }

    fn risen(&self) -> f32 {
        if self.gone > 0 { crate::rules::left(ticks() - self.gone) } else { crate::rules::ease((ticks() - self.born) as f32 / (crate::rules::GROW + crate::rules::CONTENT)) }
    }

    /// One step of everything that moves here. False: all is at rest.
    fn step(&mut self) -> bool {
        if self.gone > 0 && ticks() - self.gone >= crate::rules::LEAVE as u64 {
            self.gone = 0;
            unsafe { _ = ShowWindow(self.hwnd, SW_HIDE) };
            return false;
        }
        let far = self.aim - self.moved;
        self.moved = if far.abs() < 0.5 { self.aim } else { self.moved + far * 0.22 };
        let young = self.small.iter().flatten().any(|s| ticks() - s.1 < 260);
        self.redraw();
        self.gone > 0 || (self.moving && self.visible()) || ((ticks() - self.born) as f32) < crate::rules::GROW / 2. + 4. * crate::rules::AFTER + crate::rules::CONTENT || ticks() - self.opened < 260 || self.moved != self.aim || young
    }

    fn stir(&self) {
        crate::beat::on(self.hwnd, 1);
    }

    fn show(&mut self) {
        let settings = Settings::load();
        let theme = settings.theme();
        self.look = Look::read(&theme);
        self.square = theme.square();
        _ = self.canvas.set_fonts(&theme);
        (self.born, self.gone, self.hot) = (ticks(), 0, None);
        self.tiny = false;
        unsafe {
            let area = come_here(self.hwnd).free;
            self.canvas.fit(1.);
            self.canvas.resize();
            let whole = self.canvas.scale();
            // On a small screen, or a large one that shows everything large, all of it is drawn smaller: nothing is cut off.
            let room = ((area.right - area.left) as f32, (area.bottom - area.top) as f32 - 16. * whole);
            self.canvas.fit((room.0 / (WIDE * whole)).min(room.1 / (LEAST * whole)).min(1.));
            self.canvas.resize();
            let scale = self.canvas.scale();
            let (w, h) = (((WIDE * scale) as i32).min(area.right - area.left), ((HIGH * scale) as i32).min(room.1 as i32));
            let (x, y) = (area.left + (area.right - area.left - w) / 2, area.top + (area.bottom - area.top - h) / 2);
            _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE);
            self.tall = h as f32 / scale;
            self.canvas.resize();
            _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            if !SetForegroundWindow(self.hwnd).as_bool() || GetForegroundWindow() != self.hwnd {
                let front = GetWindowThreadProcessId(GetForegroundWindow(), None);
                let own = GetCurrentThreadId();
                _ = AttachThreadInput(own, front, true);
                _ = BringWindowToTop(self.hwnd);
                _ = SetForegroundWindow(self.hwnd);
                _ = AttachThreadInput(own, front, false);
            }
            _ = SetFocus(Some(self.hwnd));
        }
        if self.found.is_empty() && !self.waiting {
            self.ask(KINDS[self.kind].1.to_string());
        } else if self.open.is_none() && !self.waiting && self.small.iter().any(|s| s.is_none()) {
            // Without the internet some pictures stayed empty: asked for once more.
            self.ask(self.asked.clone());
        }
        self.stir();
    }

    fn hide(&mut self) {
        if self.gone == 0 && self.visible() {
            self.gone = ticks();
            self.stir();
        }
    }

    /// Looks for other pictures: everything on show goes.
    fn ask(&mut self, words: String) {
        self.turn += 1;
        (self.asked, self.page, self.ended) = (words, 0, false);
        self.found.clear();
        self.small.clear();
        self.kept.clear();
        (self.moved, self.aim, self.open) = (0., 0., None);
        self.note.clear();
        self.more();
    }

    /// The next page of the same question.
    fn more(&mut self) {
        if self.waiting && self.page > 0 || self.ended {
            return;
        }
        self.page += 1;
        self.waiting = true;
        let (window, turn, words, page) = (Win::of(self.hwnd), self.turn, self.asked.clone(), self.page);
        let best = self.typed.is_empty();
        // A kind opens on pictures chosen by hand; what the places answer follows only further down.
        let chosen = if best && !self.asked.starts_with("cm:") || self.asked == KINDS[self.kind].1 { picked(KINDS[self.kind].0) } else { Vec::new() };
        if !chosen.is_empty() && page == 1 {
            (self.pending, self.came) = (1, false);
            self.found(turn, chosen);
            self.ended = self.asked == "drawn";
            return;
        }
        let page = if chosen.is_empty() { page } else { page - 1 };
        // Each place answers for itself, so a slow one does not hold up the other.
        (self.pending, self.came) = (2, false);
        for place in 0..2 {
            let words = words.clone();
            std::thread::spawn(move || window.send(WM_FOUND, turn, search(place, &words, page, best)));
        }
        self.redraw();
    }

    fn found(&mut self, turn: usize, walls: Vec<Wall>) {
        if turn != self.turn {
            return;
        }
        self.pending = self.pending.saturating_sub(1);
        self.came |= !walls.is_empty();
        self.waiting = self.pending > 0;
        self.ended = !self.waiting && !self.came;
        let first = self.found.len();
        let fresh: Vec<Wall> = walls.into_iter().filter(|w| !self.found.iter().any(|f| f.full == w.full)).collect();
        if self.found.is_empty() && fresh.is_empty() && !self.waiting && OFFLINE.load(Ordering::Relaxed) {
            self.note = "No internet connection".into();
        }
        // The small pictures are fetched four at a time, away from the window.
        let list: Arc<Vec<(usize, String)>> = Arc::new(fresh.iter().enumerate().map(|(i, w)| (first + i, w.small.clone())).collect());
        let next = Arc::new(AtomicUsize::new(0));
        for _ in 0..4 {
            let (list, next, window) = (list.clone(), next.clone(), Win::of(self.hwnd));
            std::thread::spawn(move || {
                let _com = Com::start();
                while let Some((index, place)) = list.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let picture = match place.strip_prefix("drawn:") {
                        Some(name) => Some(crate::drawn::draw(name, 640, 360)),
                        None => crate::update::fetch(place, 4 << 20).and_then(|bytes| crate::media::decode(&bytes, 640)),
                    };
                    if let Some(picture) = picture {
                        window.send(WM_THUMB, turn << 16 | index, picture);
                    }
                }
            });
        }
        self.found.extend(fresh);
        self.small.resize_with(self.found.len(), || None);
        self.kept.resize_with(self.found.len(), || None);
        self.redraw();
    }

    fn thumb(&mut self, which: usize, picture: Picture) {
        let (turn, index) = (which >> 16, which & 0xFFFF);
        if turn != self.turn & 0xFFFF_FFFF_FFFF || index >= self.kept.len() {
            return;
        }
        self.small[index] = self.canvas.bitmap(&picture).map(|b| (b, ticks()));
        self.kept[index] = Some(picture);
        self.stir();
    }

    fn act(&mut self, job: Job) {
        let Some(wall) = self.open.and_then(|i| self.found.get(i)).cloned() else { return };
        if self.busy {
            return;
        }
        self.busy = true;
        self.note = "Working on it…".into();
        let (window, fit, meant) = (Win::of(self.hwnd), self.fit, screen_of(self.hwnd));
        if matches!(job, Job::Set | Job::Here) {
            still();
        }
        std::thread::spawn(move || window.send(WM_DONE, 0, work(&wall, job, fit, meant)));
        self.redraw();
    }

    fn press(&mut self, hit: Hit) {
        match hit {
            Hit::Close => self.hide(),
            Hit::Moving => {
                (self.moving, self.open, self.moved, self.aim) = (true, None, 0., 0.);
                self.note.clear();
                self.stir();
            }
            Hit::Space(i) => self.move_it(crate::space::SCENES[i].name.to_string()),
            Hit::Scene(i) => self.move_it(crate::live::SCENES[i].0.to_string()),
            Hit::Still => self.move_it(String::new()),
            Hit::Video => {
                if let Some(path) = pick_video(self.hwnd) {
                    self.move_it(format!("video:{path}"));
                }
            }
            Hit::Kind(i) => {
                self.moving = false;
                self.kind = i;
                self.typed.clear();
                self.ask(KINDS[i].1.to_string());
            }
            Hit::Field => {}
            Hit::Tile(i) => {
                self.moving = false;
                (self.open, self.opened) = (Some(i), ticks());
                self.note.clear();
                self.stir();
            }
            Hit::Back => {
                (self.open, self.opened) = (None, ticks());
                self.note.clear();
                self.stir();
            }
            Hit::Fit(i) => self.fit = i,
            Hit::Tiny => {
                // Small, it is a strip with its name where its corner was; big again, it is as it was.
                self.tiny = !self.tiny;
                unsafe {
                    let mut r = RECT::default();
                    _ = GetWindowRect(self.hwnd, &mut r);
                    let scale = self.canvas.scale();
                    let (w, h) = if self.tiny {
                        self.full = (r.right - r.left, r.bottom - r.top);
                        ((250. * scale) as i32, (HEAD * scale) as i32)
                    } else {
                        self.full
                    };
                    _ = SetWindowPos(self.hwnd, None, 0, 0, w, h, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
                    self.canvas.resize();
                }
                self.hot = None;
                self.stir();
            }
            Hit::Put => {
                // With more than one screen it asks which: this one or all.
                if unsafe { GetSystemMetrics(SM_CMONITORS) } > 1 {
                    crate::menu::show(self.hwnd, WM_PICK, vec![crate::menu::line(1, 0xE7F4, "This screen"), crate::menu::line(2, 0xE7F5, "All screens")], true);
                } else {
                    self.act(Job::Set);
                }
            }
            Hit::Download => {
                let (w, t) = size(&screen_of(self.hwnd));
                let mut lines = vec![
                    crate::menu::line(11, 0xE7F4, &format!("{}  {w} × {t}", crate::words::said("This screen"))),
                    crate::menu::line(12, 0xE91B, "Full HD  1920 × 1080"),
                    crate::menu::line(13, 0xE91B, "4K  3840 × 2160"),
                ];
                if let Some(wall) = self.open.and_then(|i| self.found.get(i)).filter(|w| !w.full.starts_with("drawn:")) {
                    lines.push(crate::menu::line(14, 0xE896, &format!("{}  {} × {}", crate::words::said("Original"), wall.wide, wall.tall)));
                }
                crate::menu::show(self.hwnd, WM_PICK, lines, true);
            }
            Hit::Page => {
                if let Some(w) = self.open.and_then(|i| self.found.get(i)).filter(|w| w.page.starts_with("https://")) {
                    open(&w.page, "");
                }
            }
            Hit::Licence => {
                if let Some(w) = self.open.and_then(|i| self.found.get(i)).filter(|w| w.licence_page.starts_with("http")) {
                    open(&w.licence_page, "");
                }
            }
            Hit::Folder => _ = open(&pictures_folder(), ""),
        }
        self.redraw();
    }

    fn chip(&mut self, x: f32, y: f32, words: &str, hit: Hit, on: bool, strong: bool) -> f32 {
        let look = self.look;
        let w = self.canvas.measure(words, Font::Small) + 26.;
        let r = rect(x, y, x + w, y + 30.);
        let round = if self.square { 0. } else { 15. };
        let hot = self.hot == Some(hit);
        let ground = if on || strong { look.accent } else if hot { look.selected } else { look.hover };
        self.canvas.fill(r, if strong && hot { alpha(ground, 0.85) } else { ground }, round);
        self.canvas.text_in(words, r, Font::Small, if on || strong { look.on_accent } else { look.text }, Align::Center, false);
        self.zones.push((r, hit));
        r.r + 8.
    }

    /// What is drawn from now on is the part at this place from the top: the parts arrive one after another once
    /// the surface has grown. Going away, everything fades together with the surface.
    fn group(&self, place: usize) {
        if self.gone > 0 {
            self.canvas.part(1., 0.);
        } else {
            self.canvas.part(crate::rules::content(ticks() - self.born, place), 6.);
        }
    }

    fn paint(&mut self) {
        self.canvas.carry(self.born, self.gone, 2, if self.gone > 0 { crate::rules::LEAVE } else { crate::rules::GROW * 1.25 });
        if !self.canvas.begin(rgb(0, 0.)) {
            return;
        }
        self.canvas.touched(self.hot.and_then(|h| self.zones.iter().rev().find(|z| z.1 == h).map(|z| z.0)));
        if self.canvas.lost.replace(false) {
            for i in 0..self.small.len() {
                self.small[i] = self.kept[i].as_ref().and_then(|p| self.canvas.bitmap(p)).map(|b| (b, 0));
            }
            self.stills.clear();
        }
        let look = self.look;
        if self.tiny {
            // Out of the way: only its name, the way back and the cross.
            self.canvas.mirror(crate::words::arabic(), 250.);
            self.canvas.veil(self.risen());
            self.zones.clear();
            self.canvas.surface(rect(0., 0., 250., HEAD), if self.square { 0. } else { crate::rules::PANEL }, &look);
            self.canvas.text("Wallpapers", rect(20., 0., 170., HEAD), Font::Strong, look.text);
            for (hit, sign, x) in [(Hit::Tiny, 0xE740u16, 170.), (Hit::Close, 0xE711, 208.)] {
                let button = rect(x, (HEAD - 32.) / 2., x + 32., (HEAD + 32.) / 2.);
                if self.hot == Some(hit) {
                    self.canvas.fill(button, look.hover, if self.square { 0. } else { crate::rules::ROW });
                }
                self.canvas.icon(sign, button, 12., look.dim);
                self.zones.push((button, hit));
            }
            self.spoken();
            self.canvas.end();
            return;
        }
        self.canvas.mirror(crate::words::arabic(), WIDE);
        self.canvas.veil(self.risen());
        self.zones.clear();
        let whole = rect(0., 0., WIDE, self.tall);
        let round = if self.square { 0. } else { crate::rules::PANEL };
        self.canvas.surface(whole, round, &look);

        // ---- the top: the name, the field for a word, the cross
        self.group(0);
        self.canvas.text("Wallpapers", rect(20., 0., SIDE, HEAD), Font::Title, look.text);
        let field = rect(SIDE + 16., 13., WIDE - 108., 45.);
        self.canvas.fill(field, look.hover, if self.square { 0. } else { crate::rules::CARD });
        self.canvas.icon(0xE721, rect(field.l + 6., field.t, field.l + 34., field.b), 13., look.dim);
        self.line_at = rect(field.l + 38., field.t, field.r - 10., field.b);
        self.line.draw(&self.canvas, &self.typed, "Search wallpapers", self.line_at, Font::Body, &look);
        self.zones.push((field, Hit::Field));
        // Beside the cross: out of the way, so that the desktop shows.
        let tiny = rect(WIDE - 90., 13., WIDE - 58., 45.);
        if self.hot == Some(Hit::Tiny) {
            self.canvas.fill(tiny, look.hover, if self.square { 0. } else { crate::rules::ROW });
        }
        self.canvas.icon(0xE921, tiny, 12., look.dim);
        self.zones.push((tiny, Hit::Tiny));
        let close = rect(WIDE - 52., 13., WIDE - 20., 45.);
        if self.hot == Some(Hit::Close) {
            self.canvas.fill(close, look.hover, if self.square { 0. } else { crate::rules::ROW });
        }
        self.canvas.icon(0xE711, close, 12., look.dim);
        self.zones.push((close, Hit::Close));

        // ---- the kinds: first the ones that move
        self.group(1);
        let first = rect(12., HEAD + 4., SIDE, HEAD + 32.);
        if self.moving || self.hot == Some(Hit::Moving) {
            self.canvas.fill(first, if self.moving { look.selected } else { look.hover }, if self.square { 0. } else { crate::rules::ROW });
        }
        if self.moving {
            self.canvas.fill(rect(first.l, first.t + 8., first.l + 3., first.b - 8.), look.accent, 1.5);
        }
        self.canvas.icon(0xE768, rect(first.r - 30., first.t, first.r - 8., first.b), 10., if self.moving { look.text } else { look.dim });
        self.canvas.text("Live", rect(first.l + 14., first.t, first.r - 32., first.b), Font::Body, if self.moving { look.text } else { look.dim });
        self.zones.push((first, Hit::Moving));
        for (i, (name, _)) in KINDS.into_iter().enumerate() {
            let r = rect(12., HEAD + 35. + i as f32 * 31., SIDE, HEAD + 35. + i as f32 * 31. + 28.);
            let on = !self.moving && self.typed.is_empty() && self.kind == i && self.asked == KINDS[i].1;
            if on || self.hot == Some(Hit::Kind(i)) {
                self.canvas.fill(r, if on { look.selected } else { look.hover }, if self.square { 0. } else { crate::rules::ROW });
            }
            if on {
                self.canvas.fill(rect(r.l, r.t + 8., r.l + 3., r.b - 8.), look.accent, 1.5);
            }
            self.canvas.text(name, rect(r.l + 14., r.t, r.r - 6., r.b), Font::Body, if on { look.text } else { look.dim });
            self.zones.push((r, Hit::Kind(i)));
        }

        if !self.moving {
            self.stills.clear();
        }
        self.group(2);
        let room = rect(SIDE + 16., HEAD + 4., WIDE - 20., self.tall - FOOT - 6.);
        match self.open.filter(|i| *i < self.found.len()) {
            _ if self.moving => self.paint_moving(room),
            Some(i) => self.paint_one(i, room),
            None => self.paint_all(room),
        }

        // ---- the bottom: where the pictures come from, and how the last thing went
        self.group(3);
        let foot = rect(20., self.tall - FOOT, WIDE - 20., self.tall - 6.);
        if self.note.is_empty() {
            self.canvas.text(if self.moving { "Space images: NASA Earth Observatory, NASA, ESA, CSA, STScI" } else if self.asked == "drawn" { "Made by Dockt for your screen resolution" } else { "Free images from Wikimedia Commons" }, foot, Font::Small, look.faint);
        } else {
            self.canvas.text(&self.note, foot, Font::Small, look.text);
            let w = self.canvas.measure("Open folder", Font::Small) + 20.;
            let r = rect(foot.r - w, foot.t + 2., foot.r, foot.b - 2.);
            if self.note.starts_with("Saved") || self.note.starts_with("Wallpaper applied") {
                self.canvas.fill(r, if self.hot == Some(Hit::Folder) { look.selected } else { look.hover }, if self.square { 0. } else { crate::rules::CARD });
                self.canvas.text_in("Open folder", r, Font::Small, look.text, Align::Center, false);
                self.zones.push((r, Hit::Folder));
            }
        }
        self.canvas.part(1., 0.);
        self.spoken();
        self.canvas.end();
    }

    /// What is here for a screen reader.
    fn spoken(&self) {
        use crate::speak::Kind;
        if !crate::speak::asked() {
            return;
        }
        let now = Settings::load().live;
        let parts = crate::speak::parts(&self.canvas, self.zones.iter().copied(), |hit, p| {
            let (kind, name, on) = match hit {
                Hit::Close => (Kind::Button, Some("Close".to_string()), false),
                Hit::Tiny => (Kind::Button, Some(if self.tiny { "Make larger" } else { "Make smaller" }.into()), false),
                Hit::Field => {
                    p.says = self.typed.clone();
                    (Kind::Line, Some("Search wallpapers".into()), false)
                }
                Hit::Moving => (Kind::Page, None, self.moving),
                Hit::Kind(i) => (Kind::Page, None, !self.moving && self.typed.is_empty() && self.kind == i),
                Hit::Tile(i) => (Kind::Choice, self.found.get(i).map(|w| w.title.clone()), false),
                Hit::Space(i) => (Kind::Choice, Some(crate::space::SCENES[i].title.into()), now == crate::space::SCENES[i].name),
                Hit::Scene(i) => (Kind::Choice, Some(crate::live::SCENES[i].1.into()), now == crate::live::SCENES[i].0),
                Hit::Video => (Kind::Choice, Some("Choose a video".into()), now.starts_with("video:")),
                Hit::Still => (Kind::Choice, Some("None".into()), now.is_empty()),
                Hit::Fit(n) => (Kind::Choice, None, self.fit == n),
                _ => (Kind::Button, None, false),
            };
            (p.kind, p.on) = (kind, on);
            if let Some(name) = name {
                p.name = name;
            }
        });
        crate::speak::note(self.hwnd, "Wallpapers", parts);
    }

    /// How large one small picture is, and how many stand in a row.
    fn tile(room: Rect) -> (f32, f32) {
        let w = (room.w() - 2. * GAP) / 3.;
        (w, (w * 9. / 16.).floor())
    }

    fn paint_all(&mut self, room: Rect) {
        let look = self.look;
        let (w, h) = Self::tile(room);
        let round = if self.square { 0. } else { crate::rules::CARD };
        // The pictures leave softly at the pane's edge: full in the middle, thinning out over the last stretch
        // below, and above too once they have been moved.
        const SOFT: f32 = 24.;
        let above = if self.moved > 0.5 { SOFT } else { 0. };
        let mut bands = vec![(rect(room.l - 4., room.t + above, room.r + 4., room.b - SOFT), 1.)];
        for k in 0..6 {
            let (from, much) = (k as f32 * SOFT / 6., 1. - (k as f32 + 0.5) / 6.);
            bands.push((rect(room.l - 4., room.b - SOFT + from, room.r + 4., room.b - SOFT + from + SOFT / 6.), much));
            if above > 0. {
                bands.push((rect(room.l - 4., room.t + SOFT - from - SOFT / 6., room.r + 4., room.t + SOFT - from), much));
            }
        }
        for i in 0..self.found.len() {
            let (col, row) = (i % 3, i / 3);
            let t = room.t + row as f32 * (h + GAP) - self.moved;
            let r = rect(room.l + col as f32 * (w + GAP), t, room.l + col as f32 * (w + GAP) + w, t + h);
            if r.b < room.t || r.t > room.b {
                continue;
            }
            for &(band, much) in bands.iter().filter(|(band, _)| band.b > r.t - 2. && band.t < r.b + 2.) {
                self.canvas.push(band);
                self.canvas.fill(r, fade(look.hover, much), round);
                if let Some((bitmap, since)) = self.small.get(i).and_then(|s| s.as_ref()) {
                    self.canvas.picture(bitmap, r, round, much * crate::peek::ease((ticks() - since) as f32 / 240.));
                }
                if self.hot == Some(Hit::Tile(i)) {
                    self.canvas.stroke(r, fade(look.text, much), round, 2.);
                    let band = rect(r.l, r.b - 30., r.r, r.b);
                    self.canvas.push(band);
                    self.canvas.fill(r, rgb(0, 0.62 * much), round);
                    self.canvas.pop();
                    let by = if self.found[i].author.is_empty() { self.found[i].title.clone() } else { format!("{}  ·  {}", self.found[i].title, self.found[i].author) };
                    self.canvas.text(&by, rect(band.l + 10., band.t, band.r - 10., band.b), Font::Small, rgb(0xFFFFFF, 0.95 * much));
                }
                if self.numbered {
                    self.canvas.fill(rect(r.l, r.t, r.l + 34., r.t + 22.), rgb(0, 0.8), 0.);
                    self.canvas.text_in(&i.to_string(), rect(r.l, r.t, r.l + 34., r.t + 22.), Font::Small, rgb(0xFFFFFF, 1.), Align::Center, false);
                }
                self.canvas.pop();
            }
            self.zones.push((rect(r.l, r.t.max(room.t), r.r, r.b.min(room.b)), Hit::Tile(i)));
        }
        if self.found.is_empty() {
            let words = if self.waiting { "Searching…" } else if OFFLINE.load(Ordering::Relaxed) { "No internet connection" } else { "No results. Try another search." };
            self.canvas.text_in(words, room, Font::Body, look.dim, Align::Center, false);
        }
    }

    /// The wallpapers that move: each scene as it moves, a video from the PC, and none.
    fn paint_moving(&mut self, room: Rect) {
        let look = self.look;
        let (w, h) = Self::tile(room);
        let round = if self.square { 0. } else { crate::rules::CARD };
        let now = Settings::load().live;
        let t = (ticks() - self.born) as f32 / 1000. + 40.;
        // Space first, then the drawn ones, then a video and none.
        let space = crate::space::SCENES.len();
        let count = space + crate::live::SCENES.len();
        if self.stills.is_empty() {
            self.stills = crate::space::SCENES.iter().map(|s| crate::media::decode(s.still, 640).and_then(|p| self.canvas.bitmap(&p))).collect();
        }
        self.canvas.push(room);
        for i in 0..count + 2 {
            let (col, row) = (i % 3, i / 3);
            let top = room.t + row as f32 * (h + 34. + GAP) - self.moved;
            if top > room.b || top + h + 30. < room.t {
                continue;
            }
            let r = rect(room.l + col as f32 * (w + GAP), top, room.l + col as f32 * (w + GAP) + w, top + h);
            let (hit, name, on) = match i {
                i if i < space => (Hit::Space(i), crate::space::SCENES[i].title, now == crate::space::SCENES[i].name),
                i if i < count => (Hit::Scene(i - space), crate::live::SCENES[i - space].1, now == crate::live::SCENES[i - space].0),
                i if i == count => (Hit::Video, "Choose a video", now.starts_with("video:")),
                _ => (Hit::Still, "None", now.is_empty()),
            };
            if i < space {
                self.canvas.fill(r, rgb(0, 1.), 0.);
                if let Some(Some(still)) = self.stills.get(i) {
                    self.canvas.picture(still, r, 0., 1.);
                }
            } else if i < count {
                crate::live::draw(&self.canvas, r, crate::live::SCENES[i - space].0, t);
            } else {
                self.canvas.fill(r, look.hover, round);
                self.canvas.icon(if i == count { 0xE714 } else { 0xE71A }, r, 26., look.dim);
            }
            let hot = self.hot == Some(hit);
            self.canvas.stroke(r, if on { look.text } else if hot { alpha(look.text, 0.6) } else { look.line }, if i < count { 0. } else { round }, if on || hot { 2. } else { 1. });
            self.canvas.text(name, rect(r.l + 2., r.b + 4., r.r, r.b + 28.), Font::Small, if on { look.text } else { look.dim });
            self.zones.push((rect(r.l, r.t.max(room.t), r.r, r.b.min(room.b)), hit));
        }
        self.canvas.pop();
    }

    fn move_it(&mut self, live: String) {
        let mut settings = Settings::load();
        self.note = if live.is_empty() { "Live wallpaper turned off".into() } else { "Live wallpaper applied. It pauses in full screen.".into() };
        settings.live = live;
        settings.save();
        crate::live::read();
        self.redraw();
    }

    /// How far the pictures can be moved up at most.
    fn reach(&self) -> f32 {
        let room = rect(SIDE + 16., HEAD + 4., WIDE - 20., self.tall - FOOT - 6.);
        let (_, h) = Self::tile(room);
        if self.moving {
            let rows = (crate::space::SCENES.len() + crate::live::SCENES.len() + 2).div_ceil(3);
            return (rows as f32 * (h + 34. + GAP) - GAP - room.h()).max(0.);
        }
        (self.found.len().div_ceil(3) as f32 * (h + GAP) - GAP - room.h()).max(0.)
    }

    fn paint_one(&mut self, i: usize, room: Rect) {
        let look = self.look;
        let Some(wall) = self.found.get(i).cloned() else { return };
        let come = crate::peek::ease((ticks() - self.opened) as f32 / 240.);
        let round = if self.square { 0. } else { crate::rules::CARD };
        self.chip(room.l, room.t, "‹  All pictures", Hit::Back, false, false);

        // ---- how it will lie on this screen, in the shape of this screen
        let (sw, sh) = size(&screen_of(self.hwnd));
        let space = rect(room.l, room.t + 40., room.r, room.b - 122.);
        let part = (space.w() / sw as f32).min(space.h() / sh as f32);
        let (pw, ph) = (sw as f32 * part, sh as f32 * part);
        let grow = 0.96 + 0.04 * come;
        let mid = dot((space.l + space.r) / 2., (space.t + space.b) / 2.);
        let frame = rect(mid.x - pw * grow / 2., mid.y - ph * grow / 2., mid.x + pw * grow / 2., mid.y + ph * grow / 2.);
        self.canvas.fill(frame, rgb(0, 1.), round);
        let mut same = wall.full.starts_with("drawn:");
        if let Some((bitmap, _)) = self.small.get(i).and_then(|s| s.as_ref()) {
            let shape = wall.wide as f32 / wall.tall.max(1) as f32;
            let whole = if shape > pw / ph { (frame.w(), frame.w() / shape) } else { (frame.h() * shape, frame.h()) };
            let inner = rect(mid.x - whole.0 / 2., mid.y - whole.1 / 2., mid.x + whole.0 / 2., mid.y + whole.1 / 2.);
            same = (shape / (pw / ph) - 1.).abs() < 0.04;
            if self.fit == 1 || same {
                self.canvas.picture(bitmap, frame, round, come);
            } else {
                if self.fit == 0 {
                    // The blanks, as near as a small picture can show them: the picture itself behind, dimmed.
                    self.canvas.picture(bitmap, frame, round, 0.42 * come);
                }
                self.canvas.picture(bitmap, inner, 0., come);
            }
        }
        self.canvas.stroke(frame, look.line, round, 1.);

        // ---- how it fits, above the picture that shows it; a picture of the screen's own shape has nothing to choose
        if !same {
            let words = [1, 2, 0].map(|n| (n, FITS[n]));
            let wide: f32 = words.iter().map(|(_, w)| self.canvas.measure(w, Font::Small) + 24.).sum();
            let (soft, inner) = if self.square { (0., 0.) } else { (15., 13.) };
            let whole = rect(room.r - wide - 4., room.t, room.r, room.t + 30.);
            self.canvas.fill(whole, look.hover, soft);
            let mut x = whole.l + 2.;
            for (n, words) in words {
                let w = self.canvas.measure(words, Font::Small) + 24.;
                let r = rect(x, whole.t + 2., x + w, whole.b - 2.);
                if self.fit == n || self.hot == Some(Hit::Fit(n)) {
                    self.canvas.fill(r, if self.fit == n { look.selected } else { look.hover }, inner);
                }
                self.canvas.text_in(words, r, Font::Small, if self.fit == n { look.text } else { look.dim }, Align::Center, false);
                self.zones.push((r, Hit::Fit(n)));
                x += w;
            }
        }

        // ---- what it is; whose it is stands under it, small, with its two links
        let mut y = room.b - 112.;
        self.canvas.text(&wall.title, rect(room.l, y, room.r, y + 26.), Font::Strong, look.text);
        y += 26.;
        let mut about = Vec::new();
        if !wall.author.is_empty() {
            let maker: String = wall.author.chars().take(48).collect();
            about.push(crate::words::with("by {}", &[&maker]));
        }
        about.push(crate::words::said(&wall.licence).into_owned());
        let about = about.join("  ·  ");
        let mut x = room.l + self.canvas.measure(&about, Font::Small) + 4.;
        self.canvas.text(&about, rect(room.l, y, room.r, y + 22.), Font::Small, look.dim);
        for (words, hit, there) in [("View source", Hit::Page, wall.page.starts_with("https://")), ("License", Hit::Licence, wall.licence_page.starts_with("http"))] {
            if there {
                let w = self.canvas.measure(words, Font::Small);
                self.canvas.text("·", rect(x + 4., y, x + 16., y + 22.), Font::Small, look.dim);
                let r = rect(x + 16., y, x + 16. + w + 2., y + 22.);
                let hot = self.hot == Some(hit);
                self.canvas.text(words, r, Font::Small, if hot { look.text } else { look.dim });
                self.canvas.fill(rect(r.l, r.b - 4., r.l + w, r.b - 3.), if hot { look.text } else { look.line }, 0.);
                self.zones.push((r, hit));
                x = r.r + 4.;
            }
        }
        y += 34.;

        // ---- the one thing to do with it, and beside it, quieter, the way to keep it as a file
        let round = if self.square { 0. } else { 19. };
        let mut x = room.l;
        for (words, hit, main, sign) in [("Set as wallpaper", Hit::Put, true, 0u16), ("Download", Hit::Download, false, 0xE70D)] {
            let w = self.canvas.measure(words, if main { Font::Strong } else { Font::Body }) + if sign > 0 { 60. } else { 48. };
            let r = rect(x, y, x + w, y + 38.);
            let hot = self.hot == Some(hit);
            if main {
                self.canvas.fill(r, if hot { alpha(look.accent, 0.85) } else { look.accent }, round);
                self.canvas.text_in(words, r, Font::Strong, look.on_accent, Align::Center, false);
            } else {
                self.canvas.fill(r, if hot { look.selected } else { look.hover }, round);
                self.canvas.text(words, rect(r.l + 20., r.t, r.r - 28., r.b), Font::Body, look.text);
                self.canvas.icon(sign, rect(r.r - 34., r.t, r.r - 12., r.b), 9., look.dim);
            }
            self.zones.push((r, hit));
            x = r.r + 10.;
        }
    }

    fn at(&self, l: LPARAM) -> Option<Hit> {
        let scale = self.canvas.scale();
        let p = dot(self.canvas.flip_x((l.0 & 0xFFFF) as i16 as f32 / scale), (l.0 >> 16 & 0xFFFF) as i16 as f32 / scale);
        self.zones.iter().rev().find(|(r, _)| r.has(p)).map(|(_, hit)| *hit)
    }

    fn state(&self) {
        let mut out = format!(
            "visible {}\r\nasked {}\r\nfound {}\r\nsmall {}\r\nopen {}\r\nfit {}\r\nbusy {}\r\nnote {}\r\n",
            self.visible() as u8,
            self.asked,
            self.found.len(),
            self.small.iter().flatten().count(),
            self.open.map_or(-1, |i| i as i32),
            self.fit,
            self.busy as u8,
            self.note
        );
        for w in self.found.iter().take(6) {
            out += &format!("wall {}x{} | {} | {} | {}\r\n", w.wide, w.tall, w.licence, w.from, w.author);
        }
        if self.numbered {
            for (i, w) in self.found.iter().enumerate() {
                out += &format!("pick {i}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\r\n", w.title, w.author, w.licence, w.licence_page, w.page, w.full, w.small, w.wide, w.tall, w.from);
            }
        }
        for (r, hit) in &self.zones {
            out += &format!("zone {:?} {:.0} {:.0}\r\n", hit, self.canvas.flip_x((r.l + r.r) / 2.), (r.t + r.b) / 2.);
        }
        _ = std::fs::write(join(&crate::settings::folder(), "walls.txt"), out);
    }
}

unsafe extern "system" fn handle(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_TIMER if w.0 == crate::look::WARM => {
                _ = InvalidateRect(Some(hwnd), None, false);
                _ = UpdateWindow(hwnd);
            }
            WM_PAINT => {
                if with(|s| s.paint()).is_none() {
                    crate::look::later(hwnd);
                }
                _ = ValidateRect(Some(hwnd), None);
            }
            WM_OPEN => {
                // 0 opens or closes it; with a number it opens there: 1 for words typed elsewhere, 2 for the ones that
                // move, from 10 on a kind.
                with(|s| {
                    if w.0 == 0 {
                        return if s.visible() && s.gone == 0 { s.hide() } else { s.show() };
                    }
                    (s.moving, s.open) = (false, None);
                    match w.0 {
                        1 => {
                            s.typed = std::mem::take(&mut *WORDS.lock().unwrap_or_else(|e| e.into_inner()));
                            s.line.end();
                            s.ask(s.typed.trim().to_string());
                        }
                        2 => (s.moving, s.moved, s.aim) = (true, 0., 0.),
                        n => s.press(Hit::Kind((n - 10).min(KINDS.len() - 1))),
                    }
                    s.show();
                });
            }
            WM_TIMER => {
                if with(|s| s.step()) == Some(false) {
                    crate::beat::off(hwnd, 1);
                }
            }
            WM_FOUND => {
                let walls = take::<Vec<Wall>>(l);
                with(|s| s.found(w.0, *walls));
            }
            WM_THUMB => {
                let picture = take::<Picture>(l);
                with(|s| s.thumb(w.0, *picture));
            }
            WM_DONE => {
                let answer = take::<(String, String)>(l);
                with(|s| {
                    s.busy = false;
                    s.note = answer.0.clone();
                    s.redraw();
                });
                crate::bar::look_again();
            }
            WM_PICK => {
                with(|s| {
                    let job = match w.0 { 1 => Job::Here, 2 => Job::Set, 11 => Job::Screen, 12 => Job::FullHd, 13 => Job::FourK, 14 => Job::Original, _ => return };
                    s.act(job);
                });
            }
            WM_CHAR => {
                with(|s| {
                    if s.line.letter(&mut s.typed, w.0 as u32) {
                        s.redraw();
                    }
                });
            }
            WM_KEYDOWN => {
                with(|s| match VIRTUAL_KEY(w.0 as u16) {
                    VK_ESCAPE if s.open.is_some() => s.press(Hit::Back),
                    VK_ESCAPE if !s.typed.is_empty() => {
                        s.typed.clear();
                        s.redraw();
                    }
                    VK_ESCAPE => s.hide(),
                    VK_RETURN if !s.typed.trim().is_empty() => {
                        // Also from the page of those that move: what was looked for is what is shown.
                        s.moving = false;
                        s.ask(s.typed.trim().to_string());
                    }
                    key => {
                        if s.line.key(&mut s.typed, key) != crate::field::Did::Nothing {
                            s.redraw();
                        }
                    }
                });
            }
            WM_NCHITTEST => {
                // The top of the window moves it, as a title bar does.
                let mut at = POINT { x: (l.0 & 0xFFFF) as i16 as i32, y: (l.0 >> 16 & 0xFFFF) as i16 as i32 };
                _ = ScreenToClient(hwnd, &mut at);
                let caption = with(|s| {
                    let scale = s.canvas.scale();
                    (at.y as f32) < HEAD * scale && s.canvas.flip_x(at.x as f32 / scale) < if s.tiny { 165. } else { SIDE }
                });
                return LRESULT(if caption == Some(true) { HTCAPTION } else { HTCLIENT } as isize);
            }
            WM_LBUTTONDOWN => {
                with(|s| {
                    let scale = s.canvas.scale();
                    let p = dot(s.canvas.flip_x((l.0 & 0xFFFF) as i16 as f32 / scale), (l.0 >> 16 & 0xFFFF) as i16 as f32 / scale);
                    if !s.tiny && s.line_at.has(p) {
                        s.line.press(&s.canvas, &s.typed, p.x);
                        SetCapture(hwnd);
                        s.redraw();
                    }
                    s.down = s.at(l);
                });
            }
            WM_CAPTURECHANGED => _ = with(|s| s.line.held = false),
            WM_MOUSEMOVE | WM_LBUTTONUP if with(|s| s.line.held) == Some(true) => {
                with(|s| {
                    let scale = s.canvas.scale();
                    s.line.pull(&s.canvas, &s.typed, s.canvas.flip_x((l.0 & 0xFFFF) as i16 as f32 / scale));
                    if message == WM_LBUTTONUP {
                        s.line.held = false;
                        _ = ReleaseCapture();
                    }
                    s.redraw();
                });
            }
            WM_MOUSEMOVE => {
                with(|s| {
                    let hit = s.at(l);
                    if hit != s.hot {
                        s.hot = hit;
                        leaves(hwnd);
                        s.redraw();
                    }
                });
            }
            WM_MOUSELEAVE => {
                with(|s| {
                    if s.hot.take().is_some() {
                        s.redraw();
                    }
                });
            }
            WM_LBUTTONUP => {
                with(|s| {
                    let down = s.down.take();
                    if let Some(hit) = s.at(l).filter(|h| down == Some(*h)) {
                        s.press(hit);
                    }
                });
            }
            WM_MOUSEWHEEL => {
                with(|s| {
                    if s.open.is_none() {
                        let turned = (w.0 >> 16) as i16 as f32 / 120.;
                        s.aim = (s.aim - turned * 150.).between(0., s.reach());
                        if !s.moving && s.aim > s.reach() - 300. {
                            s.more();
                        }
                        s.stir();
                    }
                });
            }
            WM_STATE => {
                with(|s| {
                    // Only while pictures are being chosen for the kinds: a word is asked for through a small file.
                    let asking = join(&crate::settings::folder(), "ask.txt");
                    if s.numbered && let Ok(words) = crate::base::words_in(&asking) {
                        _ = std::fs::remove_file(&asking);
                        s.ask(words.trim().to_string());
                    }
                    s.state()
                });
            }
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
        let Ok(hwnd) = CreateWindowExW(style, CLASS, &h("Wallpapers"), WS_POPUP, 0, 0, 100, 100, None, None, Some(instance.into()), None) else { return };
        let theme = Settings::load().theme();
        let Ok(canvas) = Canvas::new(hwnd, &theme) else { return };
        let walls = Walls {
            hwnd,
            canvas,
            look: Look::read(&theme),
            square: false,
            kind: 0,
            typed: String::new(),
            asked: String::new(),
            turn: 0,
            page: 0,
            waiting: false,
            pending: 0,
            came: false,
            ended: false,
            found: Vec::new(),
            small: Vec::new(),
            stills: Vec::new(),
            kept: Vec::new(),
            moved: 0.,
            aim: 0.,
            open: None,
            opened: 0,
            fit: 1,
            line: Default::default(),
            line_at: Rect::default(),
            tiny: false,
            full: (0, 0),
            busy: false,
            note: String::new(),
            zones: Vec::new(),
            hot: None,
            down: None,
            born: 0,
            gone: 0,
            numbered: std::env::var("DOCKT_PICK").is_ok(),
            tall: HIGH,
            moving: false,
        };
        THE.with(|s| *s.borrow_mut() = Some(walls));
    }
}

/// Opens the window with the wallpapers, or closes it when it is open.
pub fn toggle() {
    unsafe {
        if let Ok(window) = FindWindowW(CLASS, None) {
            _ = PostMessageW(Some(window), WM_OPEN, WPARAM(0), LPARAM(0));
        }
    }
}

/// The words that were typed on the page of the settings, on their way here.
static WORDS: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// Opens the window with what these words find, with the wallpapers that move, or with one of `KINDS`.
pub fn look_for(words: &str) {
    *WORDS.lock().unwrap_or_else(|e| e.into_inner()) = words.to_string();
    open_at(1);
}

pub fn open_at(place: usize) {
    unsafe {
        if let Ok(window) = FindWindowW(CLASS, None) {
            _ = PostMessageW(Some(window), WM_OPEN, WPARAM(place), LPARAM(0));
        }
    }
}
