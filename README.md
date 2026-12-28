# Dockt

<img src="docs/banner.png" alt="Dockt: seven looks of the same bar, with programs, widgets and the clock">

**A new taskbar for Windows, written in Rust.** Your programs on one side, the clock and quick controls on the other, and a pill in the
middle for what is happening now: the song that plays, a timer, a login code that just arrived. The Windows key opens a search that also does
sums, and Alt+Tab shows live cards of your windows. It comes in 22 looks and follows the colours of Windows until you choose another.

**It is an early test version, and a big redesign is on the way.** What you see here is what the test version does today.

[Get it](#get-it) · [What it does](#what-it-does) · [Your taskbar is safe](#your-taskbar-is-safe) · [Good to know](#good-to-know) · [Build it](#build-it) · [More tools](#more-tools)

## Get it

1. Download **Dockt.exe** from the [test version](https://github.com/zBashar/Dockt/releases/tag/test) and put it in a folder you will keep.
2. Open it. Windows may ask first, because the file is not signed: choose **More info**, then **Run anyway**.
3. The bar takes the place of the taskbar. Right-click it for **Make it yours** and for quitting.

For Windows 11, 64-bit. Dockt updates itself.

## What it does

| | |
| --- | --- |
| <img src="docs/search.png" alt="The search with a list of programs, a sum and a timer"><br>**The Windows key opens a search.** Programs, settings and files, sums, and commands such as "timer 10 min" or "todo buy milk". | <img src="docs/alt-tab.png" alt="Three live cards of open windows"><br>**Alt+Tab with live cards.** See every window as it is right now, and type a few letters to narrow them down. |
| <img src="docs/pill.png" alt="The pill opened, with a timer and a to-do"><br>**A pill for what is happening now.** The song with its cover and keys, timers, to-dos, a shelf for files, notifications and login codes. | <img src="docs/yours.png" alt="The Make it yours panel with looks, widgets and switches"><br>**Make it yours.** 22 looks, light or dark, widgets you add and pull into place, and a switch for every part. |

**On the bar**
- Pinned and open programs with their icons. Click to bring one up or put it down, middle click for a new window
- Top or bottom of the screen
- The clock, sound, network and battery, with the wheel for the volume

**Widgets**
- Weather, a second clock, sunrise and sunset, the moon, the next prayer, the Hijri date
- Processor and memory, free room on the disk, speed of the network, how long the battery lasts
- The day and month, the number of the week, how much of the day and of the year has passed
- What a currency is worth, time at the screen today

**Looks**
- Windows, Mac, Liquid, Aero, Vista, Sand, Rose, Forest, Ocean, Lavender, Graphite, Midnight, Black, Sunset, Mint, Coffee, Neon, Glass, Terminal, Kashkool, Wallpaper and Wall glass
- English and Arabic, laid out from right to left where it should be

## Your taskbar is safe

Windows' own taskbar is only put away while Dockt runs. It comes back when Dockt quits, crashes or is killed, and
`Dockt.exe --restore` brings it back by hand. Every change to Dockt is checked for exactly this on a real Windows machine before it goes out.

## Good to know

- Icons that live beside the clock (the tray) are not on the bar itself yet. The small arrow shows Windows' own taskbar for a moment to reach them.
- Not tried yet: screens zoomed above 100%, two screens, a laptop on battery.
- The weather comes from Open-Meteo and the words of songs from lrclib.net, so those two ask the internet. Updates come from GitHub.
- The exe is not code-signed, so SmartScreen may ask before the first run.

## Build it

`./build.sh` on Linux, with Rust's `x86_64-pc-windows-gnu` target and `g++-mingw-w64-x86-64-posix`. Every push is built
and tried on real Windows by `.github/workflows/build.yml` and `tools/try.ps1`.

## Where things are

- `src/bar.rs` the bar: its window, what is drawn, the mouse, the menus
- `src/taskbar.rs` putting Windows' taskbar away and always bringing it back
- `src/tasks.rs` pinned programs and open windows, and their icons
- `src/switch.rs` Alt+Tab with live cards, and the watcher of the Alt and Windows keys
- `src/find.rs` the search on the Windows key: programs, settings, files, sums, timers
- `src/panel.rs` what opens when the mouse rests on the pill
- `src/weather.rs` the weather of one town, from Open-Meteo
- `src/media.rs` what is playing
- `src/system.rs` processor, memory, battery, sound, online
- `src/look.rs` colours, shapes and drawing, shared with Kept
- `src/settings.rs` the settings file and the list of looks
- `src/update.rs` updates from the releases page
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
