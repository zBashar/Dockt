//! Reads JSON, as far as the answers of the web need it.

#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Number(f64),
    Text(String),
    List(Vec<Json>),
    Map(Vec<(String, Json)>),
}

static NOTHING: Json = Json::Null;

impl Json {
    pub fn read(text: &str) -> Option<Json> {
        let bytes = text.as_bytes();
        let mut at = 0;
        let value = value(bytes, &mut at, 0)?;
        Some(value)
    }

    /// What is under this name. `Null` when there is no such thing, so that steps can follow each other.
    pub fn get(&self, name: &str) -> &Json {
        match self {
            Json::Map(m) => m.iter().find(|(n, _)| n == name).map_or(&NOTHING, |(_, v)| v),
            _ => &NOTHING,
        }
    }

    pub fn list(&self) -> &[Json] {
        match self {
            Json::List(l) => l,
            _ => &[],
        }
    }

    /// The values of a map, in their order.
    pub fn values(&self) -> Vec<&Json> {
        match self {
            Json::Map(m) => m.iter().map(|(_, v)| v).collect(),
            _ => Vec::new(),
        }
    }

    pub fn text(&self) -> &str {
        match self {
            Json::Text(t) => t,
            _ => "",
        }
    }

    pub fn number(&self) -> f64 {
        match self {
            Json::Number(n) => *n,
            Json::Text(t) => t.parse().unwrap_or(0.),
            _ => 0.,
        }
    }
}

fn space(b: &[u8], at: &mut usize) {
    while *at < b.len() && b[*at].is_ascii_whitespace() {
        *at += 1;
    }
}

fn value(b: &[u8], at: &mut usize, deep: usize) -> Option<Json> {
    if deep > 64 {
        return None;
    }
    space(b, at);
    match *b.get(*at)? {
        b'{' => {
            *at += 1;
            let mut map = Vec::new();
            loop {
                space(b, at);
                if *b.get(*at)? == b'}' {
                    *at += 1;
                    return Some(Json::Map(map));
                }
                let name = string(b, at)?;
                space(b, at);
                if *b.get(*at)? != b':' {
                    return None;
                }
                *at += 1;
                map.push((name, value(b, at, deep + 1)?));
                space(b, at);
                if *b.get(*at)? == b',' {
                    *at += 1;
                }
            }
        }
        b'[' => {
            *at += 1;
            let mut list = Vec::new();
            loop {
                space(b, at);
                if *b.get(*at)? == b']' {
                    *at += 1;
                    return Some(Json::List(list));
                }
                list.push(value(b, at, deep + 1)?);
                space(b, at);
                if *b.get(*at)? == b',' {
                    *at += 1;
                }
            }
        }
        b'"' => string(b, at).map(Json::Text),
        b't' if b[*at..].starts_with(b"true") => {
            *at += 4;
            Some(Json::Bool(true))
        }
        b'f' if b[*at..].starts_with(b"false") => {
            *at += 5;
            Some(Json::Bool(false))
        }
        b'n' if b[*at..].starts_with(b"null") => {
            *at += 4;
            Some(Json::Null)
        }
        _ => {
            let start = *at;
            while *at < b.len() && matches!(b[*at], b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E') {
                *at += 1;
            }
            std::str::from_utf8(&b[start..*at]).ok()?.parse().ok().map(Json::Number)
        }
    }
}

fn four(b: &[u8], at: usize) -> Option<u32> {
    u32::from_str_radix(std::str::from_utf8(b.get(at..at + 4)?).ok()?, 16).ok()
}

fn string(b: &[u8], at: &mut usize) -> Option<String> {
    if *b.get(*at)? != b'"' {
        return None;
    }
    *at += 1;
    let mut out = Vec::new();
    loop {
        let c = *b.get(*at)?;
        *at += 1;
        match c {
            b'"' => return String::from_utf8(out).ok(),
            b'\\' => {
                let e = *b.get(*at)?;
                *at += 1;
                let plain = match e {
                    b'n' => Some('\n'),
                    b't' => Some('\t'),
                    b'r' => Some('\r'),
                    b'b' => Some('\u{8}'),
                    b'f' => Some('\u{c}'),
                    b'u' => {
                        let mut code = four(b, *at)?;
                        *at += 4;
                        // Two halves make one sign beyond the first 65536.
                        if (0xD800..0xDC00).contains(&code) && b.get(*at..*at + 2) == Some(b"\\u") {
                            let low = four(b, *at + 2)?;
                            if (0xDC00..0xE000).contains(&low) {
                                code = 0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00);
                                *at += 6;
                            }
                        }
                        Some(char::from_u32(code).unwrap_or('\u{FFFD}'))
                    }
                    other => Some(other as char),
                };
                if let Some(ch) = plain {
                    out.extend_from_slice(ch.encode_utf8(&mut [0; 4]).as_bytes());
                }
            }
            _ => out.push(c),
        }
    }
}
