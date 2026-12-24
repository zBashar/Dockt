# Dockt

A bar for Windows 11 in place of the taskbar, written in Rust. Programs on one side, a pill in the middle for what is
happening now (the song that plays, a timer), small meters, quick controls and the clock on the other. It comes in
several looks and follows the colours of Windows by default.

Windows' own taskbar is only put away while Dockt runs. It comes back when Dockt quits, crashes or is killed, and
`Dockt.exe --restore` brings it back by hand.

## Building

`./build.sh` on Linux, with Rust's `x86_64-pc-windows-gnu` target and `g++-mingw-w64-x86-64-posix`. Every push is built
and tried on real Windows by `.github/workflows/build.yml` and `tools/try.ps1`.

## The files

- `src/bar.rs` the bar: its window, what is drawn, the mouse, the menus
- `src/taskbar.rs` putting Windows' taskbar away and always bringing it back
- `src/tasks.rs` pinned programs and open windows, and their icons
- `src/media.rs` what is playing
- `src/system.rs` processor, memory, battery, sound, online
- `src/look.rs` colours, shapes and drawing, shared with Kept
- `src/settings.rs` the settings file and the list of looks
- `src/update.rs` updates from the releases page
- `src/base.rs` small things the rest uses
