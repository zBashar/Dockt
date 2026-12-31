//! What a person made of a single thing on the dock: a picture of its own, another name, words handed over at its
//! start, and starting it as administrator. And the commands that can stand on the dock as if they were programs.
//!
//! One line for each in `own.txt`: path, picture, name, words, administrator, hidden, without previews; the pictures lie in `icons`.
use crate::base::*;
use std::sync::Mutex;

/// The largest picture that is taken, in bytes, and how large it is kept, in pixels.
const MOST: u64 = 32 << 20;
const SIDE: u32 = 512;

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Own {
    /// The path of the thing, in small letters.
    pub path: String,
    /// The file in the folder `icons`. Empty: its usual icon.
    pub picture: String,
    pub name: String,
    pub words: String,
    pub admin: bool,
    /// Not on the dock, though it runs; and without pictures of its windows.
    pub hide: bool,
    pub still: bool,
}

impl Own {
    fn plain(&self) -> bool {
        self.picture.is_empty() && self.name.is_empty() && self.words.is_empty() && !self.admin && !self.hide && !self.still
    }
}

fn clean(text: &str) -> String {
    text.replace(['\t', '\r', '\n'], " ").trim().to_string()
}

fn read(text: &str) -> Vec<Own> {
    text.lines()
        .filter_map(|l| {
            let mut p = l.split('\t');
            let path = p.next()?.trim().to_lowercase();
            let mut next = || p.next().unwrap_or("").trim().to_string();
            let own = Own { path, picture: next(), name: next(), words: next(), admin: next() == "1", hide: next() == "1", still: next() == "1" };
            // Only a plain name of a file: nothing outside the folder `icons` is ever read by this.
            let good = own.picture.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-') && !own.picture.contains("..");
            (!own.path.is_empty()).then(|| if good { own } else { Own { picture: String::new(), ..own } })
        })
        .collect()
}

fn write(all: &[Own]) -> String {
    all.iter().map(|o| format!("{}\t{}\t{}\t{}\t{}\t{}\t{}\r\n", clean(&o.path), o.picture, clean(&o.name), clean(&o.words), o.admin as u8, o.hide as u8, o.still as u8)).collect()
}

fn file() -> String {
    join(&crate::settings::folder(), "own.txt")
}

/// Asked for with every name and every icon, so it is read once and kept.
static ALL: Mutex<Option<Vec<Own>>> = Mutex::new(None);

fn all<R>(f: impl FnOnce(&mut Vec<Own>) -> R) -> R {
    let mut all = ALL.lock().unwrap_or_else(|e| e.into_inner());
    f(all.get_or_insert_with(|| read(&std::fs::read_to_string(file()).unwrap_or_default())))
}

/// What was changed about this thing. None: nothing.
pub fn of(path: &str) -> Option<Own> {
    let low = path.to_lowercase();
    all(|a| a.iter().find(|o| o.path == low).cloned())
}

/// Changes something about it, and keeps that.
pub fn change(path: &str, with: impl FnOnce(&mut Own)) {
    let low = clean(&path.to_lowercase());
    let text = all(|a| {
        let mut own = a.iter().find(|o| o.path == low).cloned().unwrap_or(Own { path: low.clone(), ..Default::default() });
        with(&mut own);
        a.retain(|o| o.path != low);
        if !own.plain() {
            a.push(own);
        }
        write(a)
    });
    _ = crate::base::keep(file(), text);
}

/// The apps that are not to be on the dock.
pub fn hidden() -> Vec<String> {
    all(|a| a.iter().filter(|o| o.hide).map(|o| o.path.clone()).collect())
}

/// The name it is shown with.
pub fn name(path: &str, usual: &str) -> String {
    of(path).filter(|o| !o.name.is_empty()).map_or(usual.to_string(), |o| o.name)
}

// ---------------------------------------------------------------- pictures

fn icons() -> String {
    join(&crate::settings::folder(), "icons")
}

/// Whether a file that is let go on a sign can become its picture.
pub fn is_picture(path: &str) -> bool {
    let low = path.to_lowercase();
    [".png", ".ico", ".svg", ".jpg", ".jpeg", ".webp", ".bmp", ".gif", ".tif", ".tiff"].iter().any(|e| low.ends_with(e))
}

/// A drawing or a picture, whole, at most `side` pixels wide and high.
fn made(bytes: &[u8], svg: bool, side: u32) -> Option<Picture> {
    if !svg {
        return crate::media::decode(bytes, side);
    }
    use resvg::{tiny_skia, usvg};
    let tree = usvg::Tree::from_data(bytes, &usvg::Options::default(), &usvg::Resolvers::default()).ok()?;
    let (w, h) = (tree.size().width(), tree.size().height());
    let k = side as f32 / w.max(h);
    let (wide, high) = (((w * k).round() as u32).max(1), ((h * k).round() as u32).max(1));
    let mut map = tiny_skia::Pixmap::new(wide, high)?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(k, k), &mut map.as_mut());
    let mut pixels = map.take();
    pixels.chunks_exact_mut(4).for_each(|c| c.swap(0, 2));
    Some(Picture { key: String::new(), width: wide as i32, height: high as i32, pixels })
}

/// A picture that is not square stands in the middle of one, never stretched. Dockt draws every sign as a square.
fn square(p: Picture) -> Picture {
    let (w, h) = (p.width.max(0) as usize, p.height.max(0) as usize);
    if w == h || p.pixels.len() != w * h * 4 {
        return p;
    }
    let side = w.max(h);
    let (left, top) = ((side - w) / 2, (side - h) / 2);
    let mut pixels = vec![0; side * side * 4];
    for y in 0..h {
        let to = ((y + top) * side + left) * 4;
        pixels[to..to + w * 4].copy_from_slice(&p.pixels[y * w * 4..(y + 1) * w * 4]);
    }
    Picture { width: side as i32, height: side as i32, pixels, ..p }
}

/// Gives the thing this picture. A copy is kept, so the file may be moved or deleted afterwards. False: it is no
/// picture that can be read, and everything stays as it was.
pub fn wear(path: &str, from: &str) -> bool {
    if !is_picture(from) || std::fs::metadata(from).map_or(true, |m| m.len() > MOST) {
        return false;
    }
    let svg = from.to_lowercase().ends_with(".svg");
    let Ok(bytes) = std::fs::read(from) else { return false };
    if made(&bytes, svg, 64).is_none() {
        return false;
    }
    let mut seal = 0xCBF2_9CE4_8422_2325u64;
    path.to_lowercase().bytes().chain(bytes.iter().copied()).for_each(|b| seal = (seal ^ b as u64).wrapping_mul(0x100_0000_01B3));
    let name = format!("{seal:016x}.{}", if svg { "svg" } else { "img" });
    _ = std::fs::create_dir_all(icons());
    if std::fs::write(join(&icons(), &name), bytes).is_err() {
        return false;
    }
    let before = of(path).map(|o| o.picture).unwrap_or_default();
    change(path, |o| o.picture = name.clone());
    forget(&before, &name);
    true
}

/// Back to its usual icon.
pub fn unwear(path: &str) {
    let before = of(path).map(|o| o.picture).unwrap_or_default();
    change(path, |o| o.picture.clear());
    forget(&before, "");
}

/// The copy of a picture goes once nothing wears it.
fn forget(picture: &str, now: &str) {
    if !picture.is_empty() && picture != now && !all(|a| a.iter().any(|o| o.picture == picture)) {
        _ = std::fs::remove_file(join(&icons(), picture));
    }
}

/// The picture a person gave it, which the dock shows as it is, or the one drawn for a command.
pub fn picture(path: &str, side: i32) -> Option<Picture> {
    given(path, side).or_else(|| command(path).and_then(|c| drawn(c.sign, side)).map(|p| Picture { key: path.into(), ..p }))
}

fn given(path: &str, side: i32) -> Option<Picture> {
    let own = of(path).filter(|o| !o.picture.is_empty())?;
    let bytes = std::fs::read(join(&icons(), &own.picture)).ok()?;
    let mut p = square(made(&bytes, own.picture.ends_with(".svg"), (side.max(16) as u32).min(SIDE))?);
    p.key = path.into();
    Some(p)
}

// ---------------------------------------------------------------- commands

/// What a command does, for `run`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Does {
    /// One of the things a hot corner can do as well.
    Corner(usize),
    /// Opens this, as a double click would.
    Opens(&'static str, &'static str),
    /// Presses these keys.
    Keys(&'static [u16]),
    Screenshot,
    EmptyBin,
    Settings,
}

pub struct Command {
    /// Its path on the dock is `cmd:` and this.
    pub id: &'static str,
    pub name: &'static str,
    pub sign: u16,
    pub group: &'static str,
    pub does: Does,
}

const fn c(id: &'static str, name: &'static str, sign: u16, group: &'static str, does: Does) -> Command {
    Command { id, name, sign, group, does }
}

/// Restarting and shutting down go through Dockt's own menu, which asks first: one slip on the dock must not close
/// everything.
pub const COMMANDS: [Command; 21] = [
    c("desktop", "Show desktop", 0xE7F4, "Desktop", Does::Corner(1)),
    c("windows", "All windows", 0xE7C4, "Desktop", Does::Corner(2)),
    c("tiling", "Tiling on or off", 0xF0E2, "Desktop", Does::Corner(11)),
    c("shot", "Screenshot", 0xE722, "Desktop", Does::Screenshot),
    c("play", "Play or pause", 0xE768, "Media", Does::Corner(12)),
    c("next", "Next song", 0xE893, "Media", Does::Keys(&[0xB0])),
    c("back", "Previous song", 0xE892, "Media", Does::Keys(&[0xB1])),
    c("mute", "Mute", 0xE74F, "Media", Does::Corner(13)),
    c("lock", "Lock", 0xE72E, "System", Does::Corner(6)),
    c("off", "Turn off screen", 0xE7E8, "System", Does::Corner(7)),
    c("awake", "Stay awake", 0xE708, "System", Does::Corner(9)),
    c("empty", "Empty Recycle Bin", 0xE74D, "System", Does::EmptyBin),
    c("tasks", "Task Manager", 0xE9D9, "System", Does::Opens("taskmgr.exe", "")),
    c("run", "Run", 0xE756, "System", Does::Opens("explorer.exe", "shell:::{2559a1f3-21d7-11d4-bdaf-00c04f60b9f0}")),
    c("settings", "Windows settings", 0xE713, "Settings", Does::Opens("ms-settings:", "")),
    c("display", "Display", 0xE7F8, "Settings", Does::Opens("ms-settings:display", "")),
    c("sound", "Sound settings", 0xE767, "Settings", Does::Opens("ms-settings:sound", "")),
    c("network", "Network settings", 0xE774, "Settings", Does::Opens("ms-settings:network", "")),
    c("bluetooth", "Bluetooth", 0xE702, "Settings", Does::Opens("ms-settings:bluetooth", "")),
    c("apps", "Installed apps", 0xE71D, "Settings", Does::Opens("ms-settings:appsfeatures", "")),
    c("dockt", "Dockt settings", 0xE771, "Settings", Does::Settings),
];

/// The command that stands behind a path on the dock.
pub fn command(path: &str) -> Option<&'static Command> {
    let id = path.strip_prefix("cmd:")?;
    COMMANDS.iter().find(|c| c.id == id)
}

/// The sign of a command in white on a dark plate, so that it stands among the icons of programs like one of them.
fn drawn(sign: u16, side: i32) -> Option<Picture> {
    use windows::Win32::Foundation::{COLORREF, RECT};
    use windows::Win32::Graphics::Gdi::*;
    let side = side.clamp(16, SIDE as i32);
    let mut pixels = vec![0u8; (side * side * 4) as usize];
    unsafe {
        let dc = CreateCompatibleDC(None);
        let about = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: side, biHeight: -side, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut bits = std::ptr::null_mut();
        let Ok(map) = CreateDIBSection(Some(dc), &about, DIB_RGB_COLORS, &mut bits, None, 0) else {
            _ = DeleteDC(dc);
            return None;
        };
        let old = SelectObject(dc, map.into());
        // Windows 11 has the first of them, Windows 10 the second; both know the same signs.
        let font = |name: &str| CreateFontW(-(side * 46 / 100), 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, &h(name));
        let mut face = font("Segoe Fluent Icons");
        let before = SelectObject(dc, face.into());
        let mut there = [0u16; 32];
        GetTextFaceW(dc, Some(&mut there));
        if text(&there) != "Segoe Fluent Icons" {
            let other = font("Segoe MDL2 Assets");
            SelectObject(dc, other.into());
            _ = DeleteObject(face.into());
            face = other;
        }
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, COLORREF(0xFFFFFF));
        let mut room = RECT { left: 0, top: 0, right: side, bottom: side };
        DrawTextW(dc, &mut [sign], &mut room, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
        _ = GdiFlush();
        if !bits.is_null() {
            pixels.copy_from_slice(std::slice::from_raw_parts(bits as *const u8, (side * side * 4) as usize));
        }
        SelectObject(dc, before);
        SelectObject(dc, old);
        _ = DeleteObject(face.into());
        _ = DeleteObject(map.into());
        _ = DeleteDC(dc);
    }
    Some(Picture { key: String::new(), width: side, height: side, pixels: plated(&pixels, side as usize) })
}

/// White where the drawing is bright, on a dark plate with round corners.
fn plated(drawing: &[u8], side: usize) -> Vec<u8> {
    let mut out = vec![0; drawing.len()];
    let (edge, round) = (side as f32 * 0.04, side as f32 * 0.24);
    let half = side as f32 / 2. - edge;
    for (n, c) in out.chunks_exact_mut(4).enumerate() {
        let (x, y) = ((n % side) as f32 + 0.5 - side as f32 / 2., (n / side) as f32 + 0.5 - side as f32 / 2.);
        let (dx, dy) = ((x.abs() - half + round).max(0.), (y.abs() - half + round).max(0.));
        let cover = (round - dx.hypot(dy) + 0.5).clamp(0., 1.).min((half - x.abs().max(y.abs()) + 0.5).clamp(0., 1.));
        let ink = drawing[n * 4 + 1] as f32 / 255.;
        for (k, dark) in [58., 50., 46.].into_iter().enumerate() {
            c[k] = ((dark + (250. - dark) * ink) * cover) as u8;
        }
        c[3] = (255. * cover) as u8;
    }
    out
}

/// Does what the command says. On the thread that handles the messages.
pub fn run(command: &Command) {
    match command.does {
        Does::Corner(n) => crate::corners::act(n),
        Does::Opens(file, words) => _ = open(file, words),
        Does::Keys(keys) => crate::switch::keys(keys),
        Does::Screenshot => {
            // Snipt when it is there, else the tool of Windows.
            let snipt = format!("{}\\Snipt\\Snipt.exe", std::env::var("ProgramFiles").unwrap_or_default());
            if exists(&snipt) { _ = open(&snipt, "area") } else { _ = open("ms-screenclip:", "") }
        }
        Does::EmptyBin => {
            // Windows asks its own question first, and waits for the answer: not on the thread that draws the dock.
            std::thread::spawn(|| unsafe { _ = windows::Win32::UI::Shell::SHEmptyRecycleBinW(None, windows::core::PCWSTR::null(), windows::Win32::UI::Shell::SHERB_NOSOUND) });
        }
        Does::Settings => crate::edit::open_at("Dock"),
    }
}

/// Starts it with the words and the rights the person chose. False: nothing of the kind was chosen, or it is a
/// command; then it starts as it always did.
pub fn start(path: &str) -> bool {
    if let Some(command) = command(path) {
        run(command);
        return true;
    }
    let Some(own) = of(path).filter(|o| o.admin || !o.words.is_empty()) else { return false };
    launch(path, &own.words, own.admin)
}

/// Opens it with these words, as administrator when asked (Windows shows its own question then).
pub fn launch(path: &str, words: &str, admin: bool) -> bool {
    use windows::Win32::UI::Shell::{SEE_MASK_ASYNCOK, SEE_MASK_FLAG_NO_UI, SHELLEXECUTEINFOW, ShellExecuteExW};
    use windows::core::PCWSTR;
    let place = place_of(path);
    let (file, words, verb) = (h(path), h(words), h("runas"));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_ASYNCOK | SEE_MASK_FLAG_NO_UI,
        lpVerb: if admin { PCWSTR(verb.as_ptr()) } else { PCWSTR::null() },
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: if words.is_empty() { PCWSTR::null() } else { PCWSTR(words.as_ptr()) },
        lpDirectory: place.as_ref().map_or(PCWSTR::null(), |p| PCWSTR(p.as_ptr())),
        nShow: 1,
        ..Default::default()
    };
    unsafe { ShellExecuteExW(&mut info).is_ok() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_is_read_again() {
        let all = vec![
            Own { path: "c:\\a b\\dune.exe".into(), picture: "00ff.img".into(), name: "قهوة DUNE".into(), words: "--new \"x y\"".into(), admin: true, hide: false, still: true },
            Own { path: "cmd:lock".into(), name: "Lock\tit\r\n".into(), ..Default::default() },
        ];
        let back = read(&write(&all));
        assert_eq!(back[0], all[0]);
        assert_eq!(back[1].name, "Lock it");
    }

    #[test]
    fn no_picture_from_outside_the_folder() {
        for bad in ["..\\..\\x.img", "c:\\x.img", "a/b.img", "..", "x:y"] {
            assert_eq!(read(&format!("c:\\a.exe\t{bad}\tName\t\t0"))[0].picture, "", "{bad}");
        }
        assert!(read("\t\t\t").is_empty());
        assert_eq!(read("c:\\a.exe").len(), 1);
    }

    #[test]
    fn a_wide_picture_is_not_stretched() {
        let p = square(Picture { key: String::new(), width: 4, height: 2, pixels: vec![9; 32] });
        assert_eq!((p.width, p.height, p.pixels.len()), (4, 4, 64));
        assert!(p.pixels[..16].iter().all(|b| *b == 0) && p.pixels[16..48].iter().all(|b| *b == 9) && p.pixels[48..].iter().all(|b| *b == 0));
    }

    #[test]
    fn a_drawing_becomes_a_picture() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 10"><rect width="20" height="10" fill="#ff0000"/></svg>"##;
        let p = made(svg, true, 40).unwrap();
        assert_eq!((p.width, p.height), (40, 20));
        assert_eq!(&p.pixels[..4], &[0, 0, 255, 255]);
        assert!(made(b"no drawing", true, 40).is_none());
    }

    #[test]
    fn a_plate_has_round_corners_and_a_white_sign() {
        let mut drawing = vec![0; 64 * 64 * 4];
        let middle = (32 * 64 + 32) * 4;
        drawing[middle..middle + 4].fill(255);
        let p = plated(&drawing, 64);
        assert_eq!((p[3], p[middle], p[middle + 3]), (0, 250, 255));
        assert_eq!(p[(32 * 64 + 10) * 4 + 3], 255);
        assert!(p.chunks_exact(4).all(|c| c[0] <= c[3] && c[1] <= c[3] && c[2] <= c[3]));
    }

    #[test]
    fn every_command_is_there_once_and_has_its_arabic() {
        for (n, c) in COMMANDS.iter().enumerate() {
            assert!(!COMMANDS[..n].iter().any(|o| o.id == c.id || o.name == c.name), "{}", c.id);
            assert_eq!(command(&format!("cmd:{}", c.id)).unwrap().name, c.name);
            assert!(crate::words::knows(c.name) && crate::words::knows(c.group), "no Arabic: {} / {}", c.name, c.group);
        }
        assert!(command("c:\\lock").is_none() && command("cmd:nothing").is_none());
    }
}
