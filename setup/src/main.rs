//! The installer and the uninstaller of one program, in one small file that is the same for all our programs.
//!
//!   Name-Setup.exe             shows a window with one button and installs
//!   Name-Setup.exe /quiet      installs without a window. /nostart: does not open the program afterwards
//!   Uninstall.exe              asks, then removes. /quiet: without asking. /all: the settings go too
//!
//! Everything is put where the signed-in person may write, so Windows never asks for an administrator and the program
//! can go on updating itself: the files in %LOCALAPPDATA%\Programs\Name, a shortcut in the Start menu, a line in
//! Settings > Apps, and the value that starts it with Windows. Removal takes all of that back and leaves the settings,
//! unless asked otherwise. What differs between programs is in app.txt.
#![windows_subsystem = "windows"]

mod steps;
mod window;

/// One line of app.txt, or nothing.
pub fn about(name: &str) -> &'static str {
    let start = format!("{name} = ");
    include_str!("../app.txt").lines().find_map(|l| l.strip_prefix(start.as_str())).unwrap_or("").trim()
}

pub fn name() -> &'static str {
    about("name")
}

pub const VERSION: &str = env!("SETUP_VERSION");

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).map(|a| a.to_lowercase().replace('-', "/")).collect();
    let has = |a: &str| arguments.iter().any(|b| b == a);
    let files = steps::payload();
    let own = std::env::current_exe().unwrap_or_default();
    let removing = files.is_empty() && (has("/remove") || own.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase().starts_with("uninstall")));
    if has("/quiet") {
        let done = if removing {
            let gone = steps::remove(has("/all"));
            steps::leave();
            gone
        } else if files.is_empty() {
            Err("nothing to install".into())
        } else {
            steps::install(&files, None).map(|_| if !has("/nostart") { steps::open_program() })
        };
        std::process::exit(if done.is_ok() { 0 } else { 1 });
    }
    window::run(if removing { window::Job::Remove } else { window::Job::Install(files) });
}
