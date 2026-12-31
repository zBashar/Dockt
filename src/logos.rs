//! The logos of well known programs as drawings, so that they stay sharp at any size: on the dock, in the menu, in
//! the search, when switching windows. A program wears one only when the table names it by its file or its package;
//! every other program keeps its own icon. The drawings travel inside the program; nothing is asked of any server.
use crate::base::Picture;
use resvg::{tiny_skia, usvg};
use std::io::Read;
use std::sync::OnceLock;

#[path = "logos/table.rs"]
mod table;

static PACK: OnceLock<Vec<(String, String)>> = OnceLock::new();

fn pack() -> &'static Vec<(String, String)> {
    PACK.get_or_init(|| {
        let mut text = String::new();
        _ = flate2::read::GzDecoder::new(&include_bytes!("logos/pack.gz")[..]).read_to_string(&mut text);
        let mut lines = text.lines();
        let mut all = Vec::new();
        while let (Some(name), Some(drawing)) = (lines.next(), lines.next()) {
            all.push((name.to_string(), drawing.to_string()));
        }
        all
    })
}

/// The name of the logo a program wears, by the path of its file. None: it keeps its own icon.
pub fn of(path: &str) -> Option<&'static str> {
    let low = path.to_lowercase();
    // Dockt's own drawings: the bin, the folder of the downloads, any other folder.
    if low == "shell:recyclebinfolder" {
        return Some("dockt-bin");
    }
    if !low.ends_with(".exe") && !low.ends_with(".lnk") && std::path::Path::new(path).is_dir() {
        return Some(if low.trim_end_matches('\\').ends_with("\\downloads") { "dockt-downloads" } else { "dockt-folder" });
    }
    // A program as the list of Windows names it: by its package, or by the path of its file.
    if let Some(rest) = low.strip_prefix("shell:appsfolder\\") {
        if let Some((family, _)) = rest.split_once('!') {
            let name = family.split('_').next().unwrap_or("");
            return table::BY_PACKAGE.iter().find(|(p, _)| *p == name).map(|f| f.1);
        }
        let stem = rest.rsplit('\\').next().unwrap_or("").strip_suffix(".exe")?;
        return table::BY_FILE.iter().find(|(f, _)| *f == stem).map(|f| f.1);
    }
    // A program from the Store is known by its package, whatever its file is called.
    if let Some(at) = low.find("\\windowsapps\\") {
        let package = low[at + 13..].split('\\').next().unwrap_or("");
        let name = package.split('_').next().unwrap_or("");
        if let Some(found) = table::BY_PACKAGE.iter().find(|(p, _)| *p == name) {
            return Some(found.1);
        }
    }
    let file = low.rsplit('\\').next().unwrap_or("");
    let stem = file.strip_suffix(".exe")?;
    table::BY_FILE.iter().find(|(f, _)| *f == stem).map(|f| f.1)
}

/// The cup of tea that all our tools show beside "Buy me a cup of tea", in this colour (0xRRGGBB).
pub fn tea(size: i32, colour: u32) -> Option<Picture> {
    let drawing = include_str!("tea.svg").replace("#000", &format!("#{colour:06x}"));
    let tree = usvg::Tree::from_data(drawing.as_bytes(), &usvg::Options::default(), &usvg::Resolvers::default()).ok()?;
    let mut map = tiny_skia::Pixmap::new(size as u32, size as u32)?;
    let k = size as f32 / tree.size().width();
    resvg::render(&tree, tiny_skia::Transform::from_scale(k, k), &mut map.as_mut());
    let mut pixels = map.take();
    pixels.chunks_exact_mut(4).for_each(|c| c.swap(0, 2));
    Some(Picture { key: "tea".into(), width: size, height: size, pixels })
}

/// Draws a logo at exactly this many pixels, with a little air around it as the icons of Windows have.
pub fn draw(name: &str, key: &str, size: i32) -> Option<Picture> {
    let drawing = &pack().iter().find(|(n, _)| n == name)?.1;
    let tree = usvg::Tree::from_data(drawing.as_bytes(), &usvg::Options::default(), &usvg::Resolvers::default()).ok()?;
    let size = size.clamp(16, 512);
    let mut map = tiny_skia::Pixmap::new(size as u32, size as u32)?;
    let (w, h) = (tree.size().width(), tree.size().height());
    let room = size as f32 * 0.86;
    let k = (room / w).min(room / h);
    let lay = tiny_skia::Transform::from_scale(k, k).post_translate((size as f32 - w * k) / 2., (size as f32 - h * k) / 2.);
    resvg::render(&tree, lay, &mut map.as_mut());
    let mut pixels = map.take();
    for c in pixels.chunks_exact_mut(4) {
        c.swap(0, 2);
    }
    Some(Picture { key: key.into(), width: size, height: size, pixels })
}

#[cfg(test)]
mod tests {
    /// No drawing has a part that is lost on a dark or a light ground once it is made ready for it.
    #[test]
    fn every_drawing_can_be_seen() {
        for (name, _) in super::pack() {
            for size in [20, 32, 48, 96] {
                for dark in [true, false] {
                    let mut p = super::draw(name, "", size).unwrap_or_else(|| panic!("{name} is not drawn"));
                    let side = size as usize;
                    crate::seen::show(&mut p.pixels, side, side, dark);
                    assert!(!crate::seen::hidden(&p.pixels, side, side, dark), "{name} at {size}, dark: {dark}");
                }
            }
        }
    }
}
