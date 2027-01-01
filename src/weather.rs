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
    /// The times were worked out here, because the place that knows them gave no answer.
    pub worked: bool,
    /// How damp the air is, in hundredths, and the wind in kilometres an hour.
    pub humidity: f32,
    pub wind: f32,
    /// The days from today on: warmest, coldest, kind of sky.
    pub days: Vec<(f32, f32, u32)>,
    /// How likely it rains on each of these days, in hundredths.
    pub rains: Vec<f32>,
    /// How warm it feels.
    pub feels: f32,
    /// The hours from the one it was read in: which hour of the day there, degrees, kind of sky, how likely it rains.
    pub hours: Vec<(u32, f32, u32, f32)>,
    /// When it was read, in seconds of the world's clock.
    pub at: u64,
    /// How far the clock there is ahead of the world's, in seconds.
    pub ahead: Option<i32>,
    /// It could not be read again since.
    pub offline: bool,
}

pub fn unix() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The last weather that was read is kept on this PC, so that there is something to show without the internet too.
fn file() -> String {
    join(&crate::settings::folder(), "weather.txt")
}

impl Weather {
    /// Whether it is dark there now, by its own sunrise and sunset.
    pub fn night(&self) -> bool {
        let clock = |at: &str| at.split_once(':').and_then(|(h, m)| Some(h.parse::<u16>().ok()? * 60 + m.parse::<u16>().ok()?));
        let now = match self.ahead {
            Some(ahead) => ((unix() as i64 + ahead as i64).rem_euclid(86400) / 60) as u16,
            None => {
                let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
                now.wHour * 60 + now.wMinute
            }
        };
        now < clock(&self.sunrise).unwrap_or(360) || now >= clock(&self.sunset).unwrap_or(1080)
    }

    /// How many of the hours are over since it was read.
    pub fn gone(&self) -> usize {
        // By the clock there: in some places the hour begins at the half of ours.
        let since = |at: u64| at.saturating_add_signed(self.ahead.unwrap_or(0) as i64) / 3600;
        (since(unix()).saturating_sub(since(self.at)) as usize).min(self.hours.len().saturating_sub(1))
    }

    /// How many of its days are over there since it was read: yesterday's answer begins with yesterday.
    pub fn days_gone(&self) -> usize {
        let day = |at: u64| at.saturating_add_signed(self.ahead.unwrap_or(0) as i64) / 86400;
        day(unix()).saturating_sub(day(self.at)) as usize
    }

    /// The days from today on, each with how likely it rains.
    pub fn coming(&self) -> impl Iterator<Item = ((f32, f32, u32), f32)> + '_ {
        self.days.iter().enumerate().skip(self.days_gone()).map(|(n, d)| (*d, self.rains.get(n).copied().unwrap_or(0.)))
    }

    fn written(&self) -> String {
        let mut out = format!("town\t{}\nat\t{}\nnow\t{}\t{}\t{}\t{}\t{}\nsun\t{}\t{}\n", self.town, self.at, self.degrees, self.code, self.humidity, self.wind, self.feels, self.sunrise, self.sunset);
        for (i, d) in self.days.iter().enumerate() {
            out += &format!("day\t{}\t{}\t{}\t{}\n", d.0, d.1, d.2, self.rains.get(i).unwrap_or(&0.));
        }
        self.ahead.iter().for_each(|a| out += &format!("ahead\t{a}\n"));
        self.hours.iter().for_each(|h| out += &format!("hour\t{}\t{}\t{}\t{}\n", h.0, h.1, h.2, h.3));
        self.prayers.iter().for_each(|p| out += &format!("prayer\t{}\t{}\n", p.0, p.1));
        out
    }

    fn from(text: &str) -> Option<Weather> {
        let mut w = Weather::default();
        for line in text.lines() {
            let p: Vec<&str> = line.split('\t').collect();
            let n = |i: usize| p.get(i).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.);
            match p[0] {
                "town" => w.town = p.get(1)?.to_string(),
                "at" => w.at = p.get(1)?.parse().ok()?,
                "now" => (w.degrees, w.code, w.humidity, w.wind, w.feels) = (n(1), n(2) as u32, n(3), n(4), n(5)),
                "sun" => (w.sunrise, w.sunset) = (p.get(1)?.to_string(), p.get(2)?.to_string()),
                "day" => {
                    w.days.push((n(1), n(2), n(3) as u32));
                    w.rains.push(n(4));
                }
                "ahead" => w.ahead = p.get(1)?.parse().ok(),
                "hour" => w.hours.push((n(1) as u32, n(2), n(3) as u32, n(4))),
                "prayer" => w.prayers.push((p.get(1)?.to_string(), p.get(2)?.to_string())),
                _ => {}
            }
        }
        // Older than two days it says nothing about today any more.
        (!w.town.is_empty() && w.at <= unix() && unix() - w.at < 2 * 86400).then_some(w)
    }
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

/// The times of prayer worked out from the sun's place alone, for when nobody answers: the town's own clock,
/// morning and night by the angles of the Muslim World League (18 and 17 degrees), in Saudi Arabia by Umm al-Qura
/// (18.5 degrees, night an hour and a half after sunset, two hours in Ramadan), afternoon when a shadow is as long as its thing.
fn own(lat: f64, lon: f64, ahead: f64, year: i32, month: u32, day: u32, saudi: bool, ramadan: bool) -> Vec<(String, String)> {
    let (y, m) = if month <= 2 { (year - 1, month + 12) } else { (year, month) };
    let century = (y as f64 / 100.).floor();
    let days = (365.25 * (y as f64 + 4716.)).floor() + (30.6001 * (m as f64 + 1.)).floor() + day as f64 + 2. - century + (century / 4.).floor() - 1524.5 - 2451545. - lon / 360.;
    let turn = |a: f64| a.rem_euclid(360.);
    let (g, q) = (turn(357.529 + 0.98560028 * days).to_radians(), turn(280.459 + 0.98564736 * days));
    let l = turn(q + 1.915 * g.sin() + 0.020 * (2. * g).sin()).to_radians();
    let e = (23.439 - 0.00000036 * days).to_radians();
    let lean = (e.sin() * l.sin()).asin();
    let right = turn((e.cos() * l.sin()).atan2(l.cos()).to_degrees()) / 15.;
    let gap = (q / 15. - right + 12.).rem_euclid(24.) - 12.;
    let noon = 12. + ahead - lon / 15. - gap;
    let lat = lat.to_radians();
    // How many hours from noon the sun stands that many degrees under the edge of the sky (None where it never does).
    let under = |angle: f64| { let c = (-angle.to_radians().sin() - lat.sin() * lean.sin()) / (lat.cos() * lean.cos()); (c.abs() <= 1.).then(|| c.acos().to_degrees() / 15.) };
    let shadow = { let high = (1. / (1. + (lat - lean).abs().tan())).atan(); let c = (high.sin() - lat.sin() * lean.sin()) / (lat.cos() * lean.cos()); (c.abs() <= 1.).then(|| c.acos().to_degrees() / 15.) };
    let (Some(dawn), Some(set), Some(shadow)) = (under(if saudi { 18.5 } else { 18. }), under(0.833), shadow) else { return Vec::new() };
    let night = if saudi { set + if ramadan { 2. } else { 1.5 } } else { match under(17.) { Some(n) => n, None => return Vec::new() } };
    [("Fajr", noon - dawn), ("Dhuhr", noon + 1. / 60.), ("Asr", noon + shadow), ("Maghrib", noon + set), ("Isha", noon + night)].iter().map(|(name, at)| {
        let minutes = ((at.rem_euclid(24.)) * 60.).round() as u32 % 1440;
        (name.to_string(), format!("{:02}:{:02}", minutes / 60, minutes % 60))
    }).collect()
}

/// The numbers of the list after `"name":[` in a text.
fn numbers(text: &str, name: &str) -> Vec<f32> {
    let key = format!("\"{name}\":[");
    let Some(at) = text.find(&key) else { return Vec::new() };
    let rest = &text[at + key.len()..];
    // A place that isn't known ("null") keeps its place, or every later day would move up by one.
    rest[..rest.find(']').unwrap_or(0)].split(',').filter(|n| !n.trim().is_empty()).map(|n| n.trim().parse().unwrap_or(0.)).collect()
}

/// The number after `"name":` in a text, from `from` on.
fn number(text: &str, name: &str) -> Option<f32> {
    let key = format!("\"{name}\":");
    let rest = &text[text.find(&key)? + key.len()..];
    let end = rest.find(|c: char| !c.is_ascii_digit() && c != '.' && c != '-').unwrap_or(rest.len());
    rest[..end].parse().ok()
}

/// A temperature that is written as a whole number: a little under nothing is 0, never "-0".
fn whole(degrees: f32) -> f32 {
    if degrees.abs() <= 0.5 { 0. } else { degrees }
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
    let sky = crate::update::fetch(&format!("https://api.open-meteo.com/v1/forecast?latitude={lat}&longitude={lon}&current=temperature_2m,weather_code,relative_humidity_2m,wind_speed_10m,apparent_temperature&hourly=temperature_2m,weather_code,precipitation_probability&forecast_hours=24&daily=sunrise,sunset,temperature_2m_max,temperature_2m_min,weather_code,precipitation_probability_max&timezone=auto"), 1 << 16)?;
    let sky = String::from_utf8_lossy(&sky);
    // The units come first under the same names, so only what follows "current" counts.
    let now = &sky[sky.find("\"current\":")?..];
    // The days stand after the last "daily": the units under the same names come before it.
    let daily = &sky[sky.rfind("\"daily\":").unwrap_or(0)..];
    let (most, least, kinds) = (numbers(daily, "temperature_2m_max"), numbers(daily, "temperature_2m_min"), numbers(daily, "weather_code"));
    let days = most.iter().zip(&least).zip(&kinds).map(|((a, b), c)| (whole(*a), whole(*b), *c as u32)).collect();
    let rains = numbers(daily, "precipitation_probability_max");
    let hourly = &sky[sky.find("\"hourly\":").unwrap_or(0)..];
    let first = hour(hourly, "time").get(..2).and_then(|h| h.parse::<u32>().ok()).unwrap_or(0);
    let (warm, looks, wet) = (numbers(hourly, "temperature_2m"), numbers(hourly, "weather_code"), numbers(hourly, "precipitation_probability"));
    let hours = warm.iter().zip(&looks).enumerate().map(|(i, (t, c))| ((first + i as u32) % 24, whole(*t), *c as u32, wet.get(i).copied().unwrap_or(0.))).collect();
    let mut worked = false;
    let prayers = if PRAYERS.load(std::sync::atomic::Ordering::Relaxed) {
        let mut found = prayers(town);
        if found.len() < 5 {
            worked = true;
            // Nobody answered: the times are worked out here, so the widget never stays away for that.
            let day = now.find("\"time\":\"").and_then(|at| now.get(at + 8..at + 18)).unwrap_or("");
            let part = |from: usize, to: usize| day.get(from..to).and_then(|n| n.parse::<u32>().ok());
            if let (Some(year), Some(month), Some(date)) = (part(0, 4), part(5, 7), part(8, 10)) {
                found = own(lat as f64, lon as f64, number(&sky, "utc_offset_seconds").unwrap_or(0.) as f64 / 3600., year as i32, month, date, place.contains("\"country_code\":\"SA\""), crate::bar::ramadan());
            }
        }
        found
    } else { Vec::new() };
    Some(Weather { ahead: number(&sky, "utc_offset_seconds").map(|a| a as i32), rains, hours, feels: whole(number(now, "apparent_temperature").unwrap_or(0.)), at: unix(), offline: false, humidity: number(now, "relative_humidity_2m").unwrap_or(0.), wind: number(now, "wind_speed_10m").unwrap_or(0.), days, town: town.into(), degrees: whole(number(now, "temperature_2m")?), code: number(now, "weather_code")? as u32, sunrise: hour(&sky, "sunrise"), sunset: hour(&sky, "sunset"), prayers, worked })
}

/// A word and a sign from the icon font for each kind of sky.
pub fn sky(code: u32) -> (&'static str, u16) {
    // Only signs that every Windows 11 has in its icon font.
    match code {
        0 => ("Clear sky", 0xE706),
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
        // How long until it is read again: half an hour, and sooner while there is no answer.
        let mut rest = 1800;
        loop {
            match towns.recv_timeout(std::time::Duration::from_secs(if town.is_empty() { 86400 } else { rest })) {
                Ok(new) => {
                    // What was read last is there at once.
                    if new != town
                        && let Some(kept) = std::fs::read_to_string(file()).ok().and_then(|t| Weather::from(&t)).filter(|w| w.town == new)
                    {
                        window.send(message, 0, kept);
                    }
                    town = new;
                }
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
                Err(_) => {}
            }
            if !town.is_empty() {
                let new = read(&town);
                rest = if new.is_some() { 1800 } else if rest >= 1800 { 60 } else { (rest * 2).min(900) };
                if let Some(new) = &new {
                    _ = crate::base::keep(file(), new.written());
                }
                window.send(message, 0, new.unwrap_or_default());
            }
        }
    });
}

#[test]
fn what_was_read_last_is_read_back() {
    let w = Weather { town: "Kuwait City".into(), degrees: 21.5, code: 61, sunrise: "06:39".into(), sunset: "17:00".into(), days: vec![(22., 11., 3), (20., 9.5, 61)], rains: vec![0., 70.], feels: 20., hours: vec![(23, 14., 0, 5.), (0, 13., 2, 0.)], humidity: 40., wind: 12., ahead: Some(-18000), at: unix() - 60, ..Default::default() };
    assert_eq!(Weather::from(&w.written()), Some(w));
}

#[test]
fn yesterdays_answer_begins_with_today() {
    let w = |ago: u64| Weather { at: unix() - ago, ahead: Some(0), days: vec![(1., 0., 0), (2., 0., 0), (3., 0., 0)], rains: vec![10., 20.], ..Default::default() };
    assert_eq!(w(0).coming().next(), Some(((1., 0., 0), 10.)));
    assert_eq!(w(86400).coming().collect::<Vec<_>>(), [((2., 0., 0), 20.), ((3., 0., 0), 0.)]);
    assert_eq!(w(5 * 86400).coming().count(), 0);
}

#[test]
fn a_little_under_nothing_is_nothing() {
    assert_eq!(format!("{:.0}", whole(-0.3)), "0");
    assert_eq!(format!("{:.0}", whole(-0.5)), "0");
    assert_eq!(format!("{:.0}", whole(-0.6)), "-1");
    assert_eq!(whole(21.5), 21.5);
}

/// Towns to choose from without typing: the big ones of the part of the world Windows' clock is set to.
pub fn towns() -> Vec<&'static str> {
    use windows::Win32::System::Time::*;
    let mut zone = DYNAMIC_TIME_ZONE_INFORMATION::default();
    unsafe { GetDynamicTimeZoneInformation(&mut zone) };
    let end = zone.TimeZoneKeyName.iter().position(|c| *c == 0).unwrap_or(zone.TimeZoneKeyName.len());
    let key = String::from_utf16_lossy(&zone.TimeZoneKeyName[..end]);
    const ZONES: &[(&str, &[&str])] = &[
        ("Arab Standard Time", &["Riyadh", "Jeddah", "Mecca", "Medina", "Dammam", "Hail", "Abha", "Tabuk", "Kuwait City", "Doha", "Manama"]),
        ("Arabian Standard Time", &["Dubai", "Abu Dhabi", "Sharjah", "Muscat", "Al Ain", "Salalah"]),
        ("Arabic Standard Time", &["Baghdad", "Basra", "Mosul", "Erbil"]),
        ("Egypt Standard Time", &["Cairo", "Alexandria", "Giza", "Luxor", "Aswan"]),
        ("Jordan Standard Time", &["Amman", "Irbid", "Zarqa", "Aqaba"]),
        ("Syria Standard Time", &["Damascus", "Aleppo", "Homs", "Latakia"]),
        ("Middle East Standard Time", &["Beirut", "Tripoli", "Sidon"]),
        ("West Bank Standard Time", &["Jerusalem", "Gaza", "Ramallah", "Nablus", "Hebron"]),
        ("Turkey Standard Time", &["Istanbul", "Ankara", "Izmir", "Bursa", "Antalya"]),
        ("Morocco Standard Time", &["Casablanca", "Rabat", "Marrakesh", "Fes", "Tangier"]),
        ("W. Central Africa Standard Time", &["Lagos", "Algiers", "Tunis", "Kinshasa", "Luanda"]),
        ("Libya Standard Time", &["Tripoli", "Benghazi", "Misrata"]),
        ("Sudan Standard Time", &["Khartoum", "Omdurman", "Port Sudan"]),
        ("E. Africa Standard Time", &["Nairobi", "Addis Ababa", "Dar es Salaam", "Mogadishu", "Kampala"]),
        ("South Africa Standard Time", &["Johannesburg", "Cape Town", "Durban", "Pretoria"]),
        ("Iran Standard Time", &["Tehran", "Mashhad", "Isfahan", "Shiraz", "Tabriz"]),
        ("Pakistan Standard Time", &["Karachi", "Lahore", "Islamabad", "Faisalabad", "Peshawar"]),
        ("India Standard Time", &["Mumbai", "Delhi", "Bengaluru", "Hyderabad", "Chennai", "Kolkata"]),
        ("Bangladesh Standard Time", &["Dhaka", "Chittagong", "Khulna"]),
        ("SE Asia Standard Time", &["Bangkok", "Jakarta", "Hanoi", "Ho Chi Minh City"]),
        ("Singapore Standard Time", &["Singapore", "Kuala Lumpur", "Johor Bahru", "Penang"]),
        ("China Standard Time", &["Beijing", "Shanghai", "Guangzhou", "Shenzhen", "Hong Kong", "Chengdu"]),
        ("Tokyo Standard Time", &["Tokyo", "Osaka", "Yokohama", "Nagoya", "Sapporo", "Fukuoka"]),
        ("Korea Standard Time", &["Seoul", "Busan", "Incheon", "Daegu"]),
        ("AUS Eastern Standard Time", &["Sydney", "Melbourne", "Canberra", "Newcastle"]),
        ("E. Australia Standard Time", &["Brisbane", "Gold Coast", "Cairns"]),
        ("W. Australia Standard Time", &["Perth"]),
        ("New Zealand Standard Time", &["Auckland", "Wellington", "Christchurch"]),
        ("Russian Standard Time", &["Moscow", "Saint Petersburg", "Kazan", "Nizhny Novgorod"]),
        ("GTB Standard Time", &["Athens", "Bucharest", "Thessaloniki"]),
        ("FLE Standard Time", &["Kyiv", "Helsinki", "Sofia", "Riga", "Vilnius", "Tallinn"]),
        ("E. Europe Standard Time", &["Chisinau"]),
        ("W. Europe Standard Time", &["Berlin", "Amsterdam", "Rome", "Vienna", "Zurich", "Stockholm", "Munich", "Hamburg", "Milan"]),
        ("Central Europe Standard Time", &["Prague", "Budapest", "Belgrade", "Bratislava", "Ljubljana"]),
        ("Central European Standard Time", &["Warsaw", "Zagreb", "Sarajevo", "Skopje", "Krakow"]),
        ("Romance Standard Time", &["Paris", "Madrid", "Brussels", "Copenhagen", "Barcelona", "Lyon", "Marseille"]),
        ("GMT Standard Time", &["London", "Manchester", "Birmingham", "Dublin", "Edinburgh", "Glasgow", "Lisbon"]),
        ("Greenwich Standard Time", &["Accra", "Dakar", "Abidjan", "Reykjavik"]),
        ("Eastern Standard Time", &["New York", "Toronto", "Washington", "Boston", "Miami", "Atlanta", "Philadelphia", "Montreal"]),
        ("Central Standard Time", &["Chicago", "Houston", "Dallas", "Austin", "Minneapolis", "Winnipeg"]),
        ("Mountain Standard Time", &["Denver", "Calgary", "Edmonton", "Salt Lake City"]),
        ("US Mountain Standard Time", &["Phoenix", "Tucson"]),
        ("Pacific Standard Time", &["Los Angeles", "San Francisco", "Seattle", "Vancouver", "San Diego", "Las Vegas", "Portland"]),
        ("Central Standard Time (Mexico)", &["Mexico City", "Guadalajara", "Monterrey"]),
        ("E. South America Standard Time", &["Sao Paulo", "Rio de Janeiro", "Brasilia"]),
        ("Argentina Standard Time", &["Buenos Aires", "Cordoba", "Rosario"]),
        ("SA Pacific Standard Time", &["Bogota", "Lima", "Quito", "Medellin"]),
        ("Pacific SA Standard Time", &["Santiago"]),
    ];
    ZONES.iter().find(|z| z.0 == key).map_or_else(|| vec!["London", "New York", "Riyadh", "Dubai", "Paris", "Berlin", "Istanbul", "Cairo", "Mumbai", "Singapore", "Tokyo", "Sydney"], |z| z.1.to_vec())
}
