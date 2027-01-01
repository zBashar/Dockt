# Dockt

<img src="docs/banner.png" alt="Dockt's notch opened over a desktop, with the song, quick controls, calendar, weather and the PC">

**A notch, a dock, a Start menu and window tiling for Windows 11, written in Rust.** One small notch at the top shows the time and the
song, and opens into everything you reach for. The dock holds your programs and folders, the Windows key opens a search, and windows
can arrange themselves. It comes in eight styles, light or dark, in any colour.

[Get it](#get-it) · [What it does](#what-it-does) · [Your taskbar is safe](#your-taskbar-is-safe) · [The whole desktop](#dockt-as-the-whole-desktop) · [Good to know](#good-to-know) · [Build it](#build-it) · [More tools](#more-tools)

## Get it

1. Download **Dockt-Setup.exe** from the [newest version](https://github.com/zBashar/Dockt/releases/latest) and open it.
2. Windows may ask first, because the file is not signed: choose **More info**, then **Run anyway**.
3. Dockt takes the place of the taskbar. Its settings and **Quit** are in the notch, behind the gear.

For Windows 11, 64-bit and ARM. Dockt updates itself and keeps your settings.

## What it does

| | |
| --- | --- |
| <img src="docs/start.png" alt="Start with pinned programs, folders and small tiles"><br>**Start grows out of the notch.** Programs, files and settings, sums, and commands such as "timer 10 min". | <img src="docs/tiling.png" alt="Four windows arranged side by side by Dockt, above the dock"><br>**Windows arrange themselves.** Pick a layout, drag a window and the others move aside. For one screen or all of them; off until you turn it on. |
| <img src="docs/bin.png" alt="Deleted files in the Recycle Bin of the dock, one chosen, with a Restore button"><br>**A dock with folders in it.** Drag files in and out, put them in order, and bring back what was deleted. | <img src="docs/styles.png" alt="The opened notch in each of the eight styles"><br>**Eight styles.** Windows, Mac, Liquid Glass, Aero, Clear, Linux, Kashkool and Frosted, with one colour wheel. |

**More**
- Volume, brightness and notifications in Dockt's own look, in place of Windows' popups
- Alt+Tab with live cards of your windows
- Widgets on the desktop: clock, calendar, weather, music, PC, to-do list, timer, world clock, notes, prayer times, sun and moon
- Your own style: start from one of the eight and change it, for each part of Dockt or for all of it
- Hot corners, and Win+D that moves the windows aside
- Wallpapers, among them five moving ones made from real NASA and Webb pictures, and a library of cursors, only if you want them
- Everything in the settings can be reached with the keyboard, and screen readers can read Dockt's windows
- Anything in full screen hides Dockt on that screen
- English and Arabic, laid out from right to left where it should be

## Your taskbar is safe

Windows' own taskbar is only put away while Dockt runs. It comes back when Dockt quits, crashes, is killed or is removed, and
`Dockt.exe --restore` brings it back by hand. Every change to Dockt is checked for exactly this on real Windows machines before it goes out.

## Dockt as the whole desktop

Dockt can stand in for all of Windows' desktop, not only its taskbar: tick "Use Dockt in place of the Windows desktop" in
the setup, or switch on "Replace the Windows desktop at sign-in" in the settings. From the next sign-in Windows starts Dockt
where it would start its own desktop, so Dockt is there in half a second and nothing of Windows' desktop runs behind it.
Dockt then keeps the icons by the clock, starts the programs that start with Windows and leaves room for the bar and the dock.

Settings and apps from the Store need Windows' own desktop to be shown. When you open one, Dockt starts it underneath, out
of sight, and keeps it until you sign out. Icons on the desktop come with it.

Windows' own desktop comes back by itself when Dockt quits, is ended, does not stay up twice in a row, or is removed. Holding
Shift while signing in starts it for that one time. The sign-in screen, Ctrl+Alt+Del and the questions about administrator
rights are Windows' own, always.

## Good to know

- On more than one screen the notch and the dock are on the main one; the others show the clock. Tiling works on all of them.
- The weather comes from Open-Meteo, prayer times from Aladhan, currencies from currency-api, the words of songs from lrclib.net and
  wallpapers from Wikimedia Commons, so those ask the internet. Updates come from GitHub.
- The setup file is not code-signed, so SmartScreen may ask before the first run.

## Build it

`./build.sh` on Linux, with Rust's `x86_64-pc-windows-gnu` target and `g++-mingw-w64-x86-64-posix`. Every push is built
and tried on real Windows by `.github/workflows/build.yml` and `tools/try.ps1`.

## Where things are

- `src/notch.rs` the notch and what opens out of it; `src/bar.rs` the bar, for those who choose it
- `src/dock.rs` the dock, `src/stack.rs` its folders and the Recycle Bin
- `src/tile.rs` window tiling
- `src/taskbar.rs` putting Windows' taskbar away and always bringing it back
- `src/shell.rs` Dockt in place of Windows' whole desktop, and the ways back
- `src/tasks.rs` pinned programs and open windows, and their icons
- `src/switch.rs` Alt+Tab with live cards, and the watcher of the Alt and Windows keys
- `src/find.rs` the search on the Windows key: programs, settings, files, sums, timers
- `src/weather.rs` the weather of one town, from Open-Meteo
- `src/media.rs` what is playing
- `src/system.rs` processor, memory, battery, sound, online
- `src/look.rs` colours, shapes and drawing, shared with Kept
- `src/settings.rs` the settings file and the list of looks
- `src/update.rs` updates from the releases page
- `src/began.rs` how each start went, step by step, in `%LOCALAPPDATA%\Dockt\start.txt`
- `src/base.rs` small things the rest uses

## More tools

- **[Kept](https://github.com/zBashar/Kept)**: a fast file explorer for Windows.
- **[Snipt](https://github.com/zBashar/Snipt)**: screenshots and screen video for Windows.
- **[Typt](https://github.com/zBashar/Typt)**: a launcher for Windows. One bar for apps, files, icons and logos.
- **[Kashkool](https://astonishing-rugelach-2c60c1.netlify.app)**: free tools for pictures, video, PDFs, text and more, in your browser. In Arabic and English.

## Rights

All rights reserved for now. A short rule for using and sharing Dockt will follow here.

Dockt is built with the `windows` crates for Rust by Microsoft (MIT or Apache 2.0) and reads the weather from
Open-Meteo.

The sharp logos of well-known programs on the dock come from [theSVG](https://github.com/glincker/thesvg). Logos and
trademarks belong to their owners; the licence of each is listed in [NOTICE.txt](src/logos/NOTICE.txt), which Dockt
also keeps as `Logos-NOTICE.txt` in its settings folder.

The moon is drawn from NASA's map of the whole moon (CGI Moon Kit, NASA's Scientific Visualization Studio, public
domain). The wallpapers that Dockt opens on are pictures from Wikimedia Commons, each shown with its maker and its
licence; the "Mac style" ones are drawn by Dockt itself.

🍵 [Buy me a cup of tea](https://github.com/sponsors/zBashar)
