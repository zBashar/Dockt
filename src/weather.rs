//! The weather of one town, from Open-Meteo, which asks for no account and no key. The name of the town is the only
//! thing that goes out, first to find where it is and then to ask for its sky.
use crate::base::*;
use std::sync::mpsc::Receiver;

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Weather {
    pub town: String,
    /// Degrees Celsius.
    pub degrees: f32,
    /// The number the World Meteorological Organization gives each kind of sky.
    pub code: u32,
    /// When the sun rises and sets there today, as "06:31".
    pub sunrise: String,
    pub sunset: String,
    /// The five prayers of the day there, each with its time as "05:10". Empty: they could not be read.
    pub prayers: Vec<(String, String)>,
    /// How damp the air is, in hundredths, and the wind in kilometres an hour.
    pub humidity: f32,
    pub wind: f32,
    /// The days from today on: warmest, coldest, kind of sky.
    pub days: Vec<(f32, f32, u32)>,
}

/// The hour and minute out of `"name":["2026-12-24T06:31"`.
fn hour(text: &str, name: &str) -> String {
    let key = format!("\"{name}\":[\"");
    text.find(&key).and_then(|at| text.get(at + key.len() + 11..at + key.len() + 16)).unwrap_or("").to_string()
}

/// The times of prayer for a town, from Aladhan (aladhan.com), which asks for no account and no key.
fn prayers(town: &str) -> Vec<(String, String)> {
    let Some(answer) = crate::update::fetch(&format!("https://api.aladhan.com/v1/timingsByAddress?address={}", escaped(town)), 1 << 16) else { return Vec::new() };
    let answer = String::from_utf8_lossy(&answer);
    let mut found = Vec::new();
    for name in ["Fajr", "Dhuhr", "Asr", "Maghrib", "Isha"] {
        let key = format!("\"{name}\":\"");
        if let Some(time) = answer.find(&key).and_then(|at| answer.get(at + key.len()..at + key.len() + 5)) {
            found.push((name.to_string(), time.to_string()));
        }
    }
    found
}

/// The numbers of the list after `"name":[` in a text.
fn numbers(text: &str, name: &str) -> Vec<f32> {
    let key = format!("\"{name}\":[");
    let Some(at) = text.find(&key) else { return Vec::new() };
    let rest = &text[at + key.len()..];
    rest[..rest.find(']').unwrap_or(0)].split(',').filter_map(|n| n.trim().parse().ok()).collect()
}

/// The number after `"name":` in a text, from `from` on.
fn number(text: &str, name: &str) -> Option<f32> {
    let key = format!("\"{name}\":");
    let rest = &text[text.find(&key)? + key.len()..];
    let end = rest.find(|c: char| !c.is_ascii_digit() && c != '.' && c != '-').unwrap_or(rest.len());
    rest[..end].parse().ok()
}

fn escaped(town: &str) -> String {
    town.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// The times of prayer are asked for only while their widget is on the bar.
pub static PRAYERS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn read(town: &str) -> Option<Weather> {
    let place = crate::update::fetch(&format!("https://geocoding-api.open-meteo.com/v1/search?count=1&name={}", escaped(town)), 1 << 16)?;
    let place = String::from_utf8_lossy(&place);
    let (lat, lon) = (number(&place, "latitude")?, number(&place, "longitude")?);
    let sky = crate::update::fetch(&format!("https://api.open-meteo.com/v1/forecast?latitude={lat}&longitude={lon}&current=temperature_2m,weather_code,relative_humidity_2m,wind_speed_10m&daily=sunrise,sunset,temperature_2m_max,temperature_2m_min,weather_code&timezone=auto"), 1 << 16)?;
    let sky = String::from_utf8_lossy(&sky);
    // The units come first under the same names, so only what follows "current" counts.
    let now = &sky[sky.find("\"current\":")?..];
    // The days stand after the last "daily": the units under the same names come before it.
    let daily = &sky[sky.rfind("\"daily\":").unwrap_or(0)..];
    let (most, least, kinds) = (numbers(daily, "temperature_2m_max"), numbers(daily, "temperature_2m_min"), numbers(daily, "weather_code"));
    let days = most.iter().zip(&least).zip(&kinds).map(|((a, b), c)| (*a, *b, *c as u32)).collect();
    Some(Weather { humidity: number(now, "relative_humidity_2m").unwrap_or(0.), wind: number(now, "wind_speed_10m").unwrap_or(0.), days, town: town.into(), degrees: number(now, "temperature_2m")?, code: number(now, "weather_code")? as u32, sunrise: hour(&sky, "sunrise"), sunset: hour(&sky, "sunset"), prayers: if PRAYERS.load(std::sync::atomic::Ordering::Relaxed) { prayers(town) } else { Vec::new() } })
}

/// A word and a sign from the icon font for each kind of sky.
pub fn sky(code: u32) -> (&'static str, u16) {
    // Only signs that every Windows 11 has in its icon font.
    match code {
        0 => ("Clear", 0xE706),
        1 | 2 => ("Partly cloudy", 0xE753),
        3 => ("Cloudy", 0xE753),
        45 | 48 => ("Fog", 0xE753),
        51..=67 | 80..=82 => ("Rain", 0xE753),
        71..=77 | 85 | 86 => ("Snow", 0xE753),
        95..=99 => ("Thunder", 0xE753),
        _ => ("", 0xE753),
    }
}

/// Runs for as long as the program does. A town's name comes in whenever it was changed; the answer goes out with
/// `message` and a `Weather` (an empty town: none could be read), then again every half hour.
pub fn watch(window: Win, message: u32, towns: Receiver<String>) {
    std::thread::spawn(move || {
        let mut town = String::new();
        loop {
            match towns.recv_timeout(std::time::Duration::from_secs(if town.is_empty() { 86400 } else { 1800 })) {
                Ok(new) => town = new,
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
                Err(_) => {}
            }
            if !town.is_empty() {
                window.send(message, 0, read(&town).unwrap_or_default());
            }
        }
    });
}
