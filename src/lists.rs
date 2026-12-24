//! Two short lists kept as text files, one line each: things to do, and the files put on the shelf.
use crate::base::*;
use crate::settings::folder;

pub const TODO: &str = "todo.txt";
pub const SHELF: &str = "shelf.txt";

pub fn read(list: &str) -> Vec<String> {
    let Ok(bytes) = std::fs::read(join(&folder(), list)) else { return Vec::new() };
    String::from_utf8_lossy(&bytes).lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect()
}

fn write(list: &str, lines: &[String]) {
    _ = std::fs::write(join(&folder(), list), lines.join("\r\n"));
}

/// Adds a line at the end, once.
pub fn add(list: &str, line: &str) {
    let line = line.trim().replace(['\r', '\n'], " ");
    let mut lines = read(list);
    if !line.is_empty() && !lines.contains(&line) {
        lines.push(line);
        write(list, &lines);
    }
}

pub fn remove(list: &str, index: usize) {
    let mut lines = read(list);
    if index < lines.len() {
        lines.remove(index);
        write(list, &lines);
    }
}
