//! Dockt, a bar for Windows in place of the taskbar. The README says what each file does.
#![allow(clippy::too_many_arguments, clippy::type_complexity)]

pub mod kit;
pub mod lens;
pub mod liquid;
pub mod arrows;
pub mod away;
pub mod cursor;
pub mod bar;
pub mod beat;
pub mod desk;
pub mod dock;
pub mod drops;
pub mod base;
pub mod bring;
pub mod menu;
pub mod whole;
pub mod edit;
pub mod field;
pub mod find;
pub mod glass;
pub mod json;
pub mod drawn;
pub mod live;
pub mod lists;
pub mod logos;
pub mod look;
pub mod lyrics;
pub mod media;
pub mod notes;
pub mod packs;
pub mod panel;
pub mod peek;
pub mod pop;
pub mod procs;
pub mod rate;
pub mod rules;
pub mod second;
pub mod seen;
pub mod settings;
pub mod stack;
pub mod sheet;
pub mod switch;
pub mod system;
pub mod taskbar;
pub mod tasks;
pub mod tile;
pub mod toast;
pub mod update;
pub mod usage;
pub mod walls;
pub mod weather;
pub mod words;

/// The name is not decided yet. It is written here and in res/app.rc, Cargo.toml and the build files, nowhere else.
pub const NAME: &str = "Dockt";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
