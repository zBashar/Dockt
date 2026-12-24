//! What one kind of money is worth in another, from the free currency list by Fawaz Ahmed (no account, no key),
//! which also knows the big coins. Only the two short names go out, such as "usd" and "sar".
use crate::base::*;
use std::sync::mpsc::Receiver;

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Rate {
    /// As it was asked for: "usd sar". Empty: none could be read.
    pub pair: String,
    pub worth: f64,
}

/// The number after `"name":`, which may be written like 1.5e-05.
fn number(text: &str, name: &str) -> Option<f64> {
    let key = format!("\"{name}\":");
    let rest = text[text.find(&key)? + key.len()..].trim_start();
    let end = rest.find(|c: char| !c.is_ascii_digit() && !matches!(c, '.' | '-' | '+' | 'e' | 'E')).unwrap_or(rest.len());
    rest[..end].parse().ok()
}

/// Two short names of letters only, or nothing.
pub fn pair(typed: &str) -> Option<(String, String)> {
    let mut words = typed.split_whitespace().filter(|w| *w != "to" && *w != "in");
    let (from, to) = (words.next()?.to_lowercase(), words.next()?.to_lowercase());
    let fits = |w: &str| (2..=5).contains(&w.len()) && w.bytes().all(|b| b.is_ascii_alphanumeric());
    (words.next().is_none() && fits(&from) && fits(&to) && from != to).then_some((from, to))
}

pub fn read(asked: &str) -> Option<Rate> {
    let (from, to) = pair(asked)?;
    let places = [format!("https://cdn.jsdelivr.net/npm/@fawazahmed0/currency-api@latest/v1/currencies/{from}.min.json"), format!("https://latest.currency-api.pages.dev/v1/currencies/{from}.min.json")];
    let list = places.iter().find_map(|p| crate::update::fetch(p, 1 << 18))?;
    let list = String::from_utf8_lossy(&list);
    // The list of one kind of money sits under its own name.
    let inside = &list[list.find(&format!("\"{from}\":"))?..];
    Some(Rate { pair: asked.into(), worth: number(inside, &to).filter(|w| *w > 0.)? })
}

/// As people write money: no decimals for large sums, more of them for small ones.
pub fn written(worth: f64) -> String {
    if worth >= 1000. {
        let whole = format!("{worth:.0}");
        let mut out = String::new();
        for (i, c) in whole.chars().enumerate() {
            if i > 0 && (whole.len() - i) % 3 == 0 {
                out.push(',');
            }
            out.push(c);
        }
        out
    } else if worth >= 1. {
        format!("{worth:.2}")
    } else if worth >= 0.01 {
        format!("{worth:.4}")
    } else {
        format!("{worth:.3e}")
    }
}

/// Runs for as long as the program does. A pair comes in whenever it was changed; the answer goes out with `message`
/// and a `Rate` (an empty pair: none could be read), then again every hour.
pub fn watch(window: Win, message: u32, pairs: Receiver<String>) {
    std::thread::spawn(move || {
        let mut asked = String::new();
        loop {
            match pairs.recv_timeout(std::time::Duration::from_secs(if asked.is_empty() { 86400 } else { 3600 })) {
                Ok(new) => asked = new,
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
                Err(_) => {}
            }
            if !asked.is_empty() {
                window.send(message, 0, read(&asked).unwrap_or_default());
            }
        }
    });
}
