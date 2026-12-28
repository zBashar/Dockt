//! The mouse cursors of each style, drawn here as shapes: which form, which colours, and how they move. Only text goes
//! out of this file (SVG); `cursor.rs` makes cursors of it and gives them to Windows.

/// What a set is made of.
#[derive(Clone, Copy, PartialEq)]
pub struct Set {
    pub form: Form,
    pub body: u32,
    pub edge: u32,
    pub accent: u32,
    /// How round the corners are, how wide the edge is, and how clear the body is.
    pub soft: f32,
    pub rim: f32,
    pub clear: f32,
    /// How deep the shadow under it is (0: none).
    pub shade: f32,
    pub skin: Skin,
}

/// What a set is painted with, and what shape its arrow has when it is not an arrow.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Skin {
    /// One colour.
    Plain,
    /// From one colour at the top to another at the foot.
    Fade(u32, u32),
    /// Polished metal.
    Chrome,
    /// Only a line that shines.
    Neon,
    Droplet,
    Pen,
    Paper,
    Dot,
    Comet,
    Ice,
    Clay,
    Sketch,
    Hollow,
    Large,
}

/// The cursors one can choose, in their groups: the name in the settings and the words for it. The calm ones come first.
pub const LIBRARY: [(&str, &[(&str, &str)]); 3] = [
    ("Calm", &[("mac-black", "Slender, black"), ("mac-white", "Slender, white"), ("mac-graphite", "Slender, graphite"), ("mac-colour", "Slender, your colour"), ("win-white", "Soft, white"), ("win-black", "Soft, black"), ("win-graphite", "Soft, graphite"), ("win-colour", "Soft, your colour")]),
    ("Of the styles", &[("Windows", "Windows"), ("Mac", "Mac"), ("Liquid Glass", "Liquid Glass"), ("Aero", "Aero"), ("Clear", "Clear"), ("Linux", "Linux"), ("Kashkool", "Kashkool"), ("Frosted", "Frosted")]),
    ("Playful", &[("droplet", "Droplet"), ("pen", "Ink pen"), ("neon", "Neon"), ("pixel", "Pixel"), ("chrome", "Chrome"), ("paper", "Paper"), ("dot", "Glowing dot"), ("comet", "Comet"), ("ice", "Ice"), ("clay", "Clay"), ("sketch", "Hand-drawn"), ("contrast", "High contrast"), ("outline", "Outline"), ("large", "Large")]),
];

#[derive(Clone, Copy, PartialEq)]
pub enum Form {
    /// The two calm ones, slender and full, each with a hand, a beam and arrows of the same hand; then an arrow with a
    /// tail, one like a kite, and one of blocks.
    Slender,
    Full,
    Tail,
    Kite,
    Blocks,
}

/// The cursors there are, by the numbers Windows has for them, and the point of each that points.
pub const KINDS: [(u32, Kind, (f32, f32)); 14] = [
    (32512, Kind::Arrow, (4., 3.)),
    (32649, Kind::Hand, (13.3, 3.4)),
    (32513, Kind::Text, (16., 16.)),
    (32514, Kind::Wait, (16., 16.)),
    (32650, Kind::Busy, (4., 3.)),
    (32515, Kind::Cross, (16., 16.)),
    (32516, Kind::Up, (16., 3.)),
    (32642, Kind::Size(45), (16., 16.)),
    (32643, Kind::Size(-45), (16., 16.)),
    (32644, Kind::Size(0), (16., 16.)),
    (32645, Kind::Size(90), (16., 16.)),
    (32646, Kind::Move, (16., 16.)),
    (32648, Kind::No, (16., 16.)),
    (32651, Kind::Help, (4., 3.)),
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Arrow,
    Hand,
    Text,
    Wait,
    Busy,
    Cross,
    Up,
    Size(i32),
    Move,
    No,
    Help,
}

/// How many pictures one round of the waiting has.
pub const FRAMES: usize = 40;

/// The set of a style. Every one has a light and a dark part, so that it is seen on any ground.
pub fn set(name: &str, dark: bool, accent: u32) -> Set {
    let one = |form, body, edge, soft, rim, clear| Set { form, body, edge, accent, soft, rim, clear, shade: 0., skin: Skin::Plain };
    const INK: u32 = 0x111214;
    const SNOW: u32 = 0xFFFFFF;
    // The calm sets: a kind and a colour. The edge is always the other of light and dark.
    if let Some((kind, colour)) = name.split_once('-') {
        let body = match colour {
            "black" => 0x0B0B0D,
            "graphite" => 0x4A4C52,
            "colour" => accent,
            _ => SNOW,
        };
        let edge = if light(body) { 0x1B1C20 } else { SNOW };
        match kind {
            "mac" => return Set { shade: 1., ..one(Form::Slender, body, edge, 0.5, if light(body) { 0.95 } else { 1.25 }, 1.) },
            "win" => return Set { shade: 0.8, ..one(Form::Full, body, edge, 1.5, if light(body) { 0.8 } else { 1.05 }, 1.) },
            _ => {}
        }
    }
    let calm = |set: Set| Set { shade: 0.9, ..set };
    let tint = |part: f32| blend(accent, SNOW, part);
    match name {
        "Windows" => return set("win-white", dark, accent),
        "Mac" => return set("mac-black", dark, accent),
        "Liquid Glass" => Set { skin: Skin::Fade(SNOW, 0xBFD0EA), ..calm(one(Form::Full, 0xF4F8FF, 0x1C2436, 2.6, 0.75, 0.72)) },
        "Aero" => Set { skin: Skin::Fade(0xFFFFFF, 0x7FC4F2), ..calm(one(Form::Slender, 0xDDF1FF, 0x0B3A66, 0.6, 1.0, 1.)) },
        "Clear" => one(Form::Full, SNOW, SNOW, 1.6, 1.15, 0.22),
        "Linux" => one(Form::Kite, 0x1A1B26, accent, 0.2, 1.4, 1.),
        "Kashkool" => one(Form::Blocks, if dark { 0xE9E9E2 } else { 0x141414 }, if dark { 0x141414 } else { 0xF4F4F0 }, 0., 1., 1.),
        "Frosted" => calm(one(Form::Full, 0xEDEFF4, 0x4A5160, 3.0, 0.9, 0.92)),
        "droplet" => Set { skin: Skin::Droplet, ..calm(one(Form::Full, accent, SNOW, 1., 1.0, 1.)) },
        "pen" => Set { skin: Skin::Pen, ..calm(one(Form::Slender, 0x16181D, SNOW, 0.6, 1.0, 1.)) },
        "neon" => Set { skin: Skin::Neon, ..one(Form::Slender, 0x0A0B10, accent, 0.8, 1.1, 1.) },
        "pixel" => one(Form::Blocks, SNOW, INK, 0., 1.1, 1.),
        "chrome" => Set { skin: Skin::Chrome, ..calm(one(Form::Slender, 0xDADDE3, 0x2A2C31, 0.7, 0.8, 1.)) },
        "paper" => Set { skin: Skin::Paper, ..calm(one(Form::Kite, 0xFFFFFF, 0xD6D9DF, 0.3, 0.25, 1.)) },
        "dot" => Set { skin: Skin::Dot, ..one(Form::Full, accent, SNOW, 1.2, 1.1, 1.) },
        "comet" => Set { skin: Skin::Comet, ..one(Form::Slender, accent, SNOW, 0.8, 1.0, 1.) },
        "ice" => Set { skin: Skin::Ice, ..calm(one(Form::Kite, 0xDFF4FF, 0x2B6C99, 0.6, 0.8, 1.)) },
        "clay" => Set { skin: Skin::Clay, ..calm(one(Form::Full, tint(0.12), tint(0.12), 5.0, 0., 1.)) },
        "sketch" => Set { skin: Skin::Sketch, ..one(Form::Slender, SNOW, 0x1C1D22, 1.0, 0.5, 1.) },
        "contrast" => one(Form::Slender, 0xFFE600, 0x000000, 0.4, 2.1, 1.),
        "outline" => Set { skin: Skin::Hollow, ..one(Form::Full, SNOW, INK, 1.2, 0.9, 1.) },
        "large" => Set { skin: Skin::Large, ..calm(one(Form::Slender, 0x0B0B0D, SNOW, 0.6, 1.1, 1.)) },
        _ => return set("mac-black", dark, accent),
    }
}

fn light(c: u32) -> bool {
    (c >> 16 & 255) * 3 + (c >> 8 & 255) * 6 + (c & 255) > 1500
}

const TAIL: &str = "M4 3 L4 22.5 L8.6 18.4 L11.8 25.6 L15 24.2 L11.9 17.2 L18 17 Z";
const SLENDER: &str = "M4.6 3.5 V21 L8.75 17.1 L11.6 23.7 L14.45 22.45 L11.7 16 H17.3 Z";
const FULL: &str = "M4.8 3.6 V22 L9.6 17.9 L12.75 24.9 L15.7 23.55 L12.6 16.75 L18.6 16.3 Z";
const POINTING: &str = "M11.3 5.3 A1.95 1.95 0 0 1 15.2 5.3 V12.3 C15.6 10.9 18.4 11 18.7 12.9 C19.2 11.8 21.7 12 21.9 13.9 C22.5 13.1 24.6 13.4 24.6 15.5 V19.4 C24.6 21.5 23.6 22.6 23.2 24 L22.9 26.6 H13.5 L13.3 25.2 C12.6 23.3 10.7 21.9 9.5 20 L7 16.6 C6 15 7.9 13.4 9.4 14.7 L11.3 16.6 Z";
/// The same for the slender arrow: a slimmer finger and wrist, and more room between the fingers.
const SLIM: &str = "M11.75 5 A1.6 1.6 0 0 1 14.95 5 V12.1 C15.5 11 17.9 11.1 18.1 12.8 C18.7 11.9 20.9 12.1 21.1 13.8 C21.7 13.1 23.5 13.4 23.5 15.3 V19.2 C23.5 21.2 22.5 22.4 22 23.9 L21.8 26.2 H13.9 L13.7 24.9 C13 23.1 11.3 21.6 10.1 19.8 L7.9 16.7 C7 15.3 8.6 13.9 9.9 15 L11.75 16.9 Z";
const KITE: &str = "M4 3 L9.6 23.6 L13.2 14.6 L22.4 11.4 Z";

impl Set {
    fn hex(c: u32) -> String {
        format!("#{c:06x}")
    }

    /// A closed shape: a faint line around everything for grounds of the edge's own colour, the edge, the body.
    fn solid(&self, shape: &str, body: u32) -> String {
        let (join, soft) = (if self.soft > 0.3 { "round" } else { "miter" }, self.soft);
        let halo = if light(self.edge) { "#000000" } else { "#ffffff" };
        let (edge, ink) = (Self::hex(self.edge), Self::hex(body));
        let wide = soft + self.rim * 2.;
        let line = |colour: &str, wide: f32, clear: f32| format!("<g fill='none' stroke='{colour}' stroke-opacity='{clear}' stroke-width='{wide}' stroke-linejoin='round'>{shape}</g>");
        match self.skin {
            // Light around a line, and the line itself nearly white.
            Skin::Neon => {
                let core = Self::hex(blend(self.accent, 0xFFFFFF, 0.7));
                return format!("<g fill='{ink}' fill-opacity='.82' stroke='#000' stroke-opacity='.35' stroke-width='3' stroke-linejoin='round'>{shape}</g>") + &line(&edge, 5.2, 0.16) + &line(&edge, 3.4, 0.3) + &line(&edge, 2., 1.) + &line(&core, 0.8, 1.);
            }
            Skin::Hollow => return line(&edge, 3.4, 0.9) + &line(&ink, 1.7, 1.),
            // The line drawn twice, neither time quite right.
            Skin::Sketch => {
                return format!("<g fill='{ink}' stroke='#fff' stroke-width='2.6' stroke-linejoin='round'>{shape}</g><g transform='rotate(1.6 12 14)'>{}</g><g transform='rotate(-1.4 12 14) translate(.25 -.2)'>{}</g>", line(&edge, 0.95, 1.), line(&edge, 0.7, 0.75));
            }
            _ => {}
        }
        let (more, ink) = self.painted(body, ink);
        // The body is see-through only where the edge behind it does not show: a mask leaves its middle out.
        if self.clear < 1. {
            return more + &format!(
                "<mask id='m' maskUnits='userSpaceOnUse' x='-8' y='-8' width='48' height='48'><rect x='-8' y='-8' width='48' height='48' fill='#fff'/><g fill='#000' stroke='#000' stroke-width='{soft}' stroke-linejoin='{join}'>{shape}</g></mask>\
                <g mask='url(#m)'><g fill='{halo}' stroke='{halo}' stroke-opacity='.6' stroke-width='{}' stroke-linejoin='{join}'>{shape}</g><g fill='{edge}' stroke='{edge}' stroke-width='{wide}' stroke-linejoin='{join}'>{shape}</g></g>\
                <g opacity='{}'><g fill='{ink}' stroke='{ink}' stroke-width='{soft}' stroke-linejoin='{join}'>{shape}</g></g>",
                wide + 1.2,
                self.clear
            );
        }
        more + &self.shadow(shape, wide, join, true) + &format!(
            "<g fill='{halo}' stroke='{halo}' opacity='.38' stroke-width='{}' stroke-linejoin='{join}'>{shape}</g><g fill='{edge}' stroke='{edge}' stroke-width='{wide}' stroke-linejoin='{join}'>{shape}</g><g fill='{ink}' stroke='{ink}' stroke-width='{soft}' stroke-linejoin='{join}'>{shape}</g>",
            wide + if self.calm() { 0.5 } else { 1.2 }
        )
    }

    /// What the body is filled with: a colour, or a run of colours that has to be told first.
    fn painted(&self, body: u32, plain: String) -> (String, String) {
        let run = |stops: &[(f32, u32)], to: (f32, f32)| {
            let stops: String = stops.iter().map(|(at, c)| format!("<stop offset='{at}' stop-color='{}'/>", Self::hex(*c))).collect();
            (format!("<defs><linearGradient id='g' gradientUnits='userSpaceOnUse' x1='6' y1='3' x2='{}' y2='{}'>{stops}</linearGradient></defs>", to.0, to.1), "url(#g)".to_string())
        };
        // Pressed, or in a colour of its own (the red of "no"), it is that colour.
        if body != self.body {
            return (String::new(), plain);
        }
        match self.skin {
            Skin::Fade(a, b) => run(&[(0., a), (0.35, blend(a, b, 0.25)), (1., b)], (14., 25.)),
            Skin::Chrome => run(&[(0., 0xFFFFFF), (0.3, 0xB9BEC8), (0.48, 0xF8F9FB), (0.52, 0x757B88), (0.75, 0xC9CDD5), (1., 0xFFFFFF)], (15., 25.)),
            Skin::Clay => run(&[(0., blend(body, 0xFFFFFF, 0.45)), (0.4, body), (1., blend(body, 0x000000, 0.28))], (15., 26.)),
            Skin::Ice => run(&[(0., 0xFFFFFF), (0.5, 0xCDEBFB), (1., 0x8CCBEE)], (16., 22.)),
            _ => (String::new(), plain),
        }
    }

    /// Where the point is that points, for a set whose arrow is something else.
    pub fn hot(&self, kind: Kind, usual: (f32, f32)) -> (f32, f32) {
        if self.skin == Skin::Dot && matches!(kind, Kind::Arrow | Kind::Busy | Kind::Help) { (10., 10.) } else { usual }
    }

    /// The arrow of the sets that have something else in its place.
    fn other(&self, body: u32) -> Option<String> {
        let (a, deep, pale) = (Self::hex(body), Self::hex(blend(body, 0x000000, 0.35)), Self::hex(blend(body, 0xFFFFFF, 0.55)));
        let plain = Set { skin: Skin::Plain, ..*self };
        Some(match self.skin {
            Skin::Droplet => {
                let shape = "<path d='M4.4 3.4 C9.5 4.4 21.8 8.6 22 17.2 A7.9 7.9 0 0 1 6.4 18.6 C5 13.4 3.9 8 4.4 3.4 Z'/>";
                format!("<defs><radialGradient id='d' gradientUnits='userSpaceOnUse' cx='12' cy='12' r='13'><stop offset='0' stop-color='{pale}'/><stop offset='.55' stop-color='{a}'/><stop offset='1' stop-color='{deep}'/></radialGradient></defs>")
                    + &plain.solid(shape, body)
                    + &format!("<g fill='url(#d)'>{shape}</g><path d='M8.6 10.6 C8.6 14.2 9.2 16.8 11 18.8' fill='none' stroke='#fff' stroke-opacity='.85' stroke-width='1.7' stroke-linecap='round'/><circle cx='17.4' cy='19.6' r='1.5' fill='#fff' fill-opacity='.5'/>")
            }
            Skin::Pen => {
                let ink = Self::hex(self.accent);
                plain.solid("<path d='M4.2 3.2 L13.4 7.2 L15.8 12.6 L26.4 23.2 A2.3 2.3 0 0 1 23.2 26.4 L12.6 15.8 L7.2 13.4 Z'/>", body)
                    + &format!("<path d='M4.4 3.4 L13 7.4 L15.2 12.4 L12.4 15.2 L7.4 13 Z' fill='#E9C46A' stroke='#8A6A1F' stroke-width='.5' stroke-linejoin='round'/><path d='M4.4 3.4 L10.2 9.2' stroke='#5E4711' stroke-width='.8'/><circle cx='10.8' cy='9.8' r='1.15' fill='#5E4711'/><path d='M16.2 12.6 L12.6 16.2' stroke='{ink}' stroke-width='1.6'/><path d='M18.4 14 L25.4 21' stroke='#fff' stroke-opacity='.35' stroke-width='1.1' stroke-linecap='round'/>")
            }
            Skin::Paper => {
                plain.solid("<path d='M4 3 L24.4 11.6 L15 15 L11.2 24.4 Z'/>", body)
                    + "<path d='M4 3 L24.4 11.6 L15 15 Z' fill='#fff'/><path d='M4 3 L15 15 L11.2 24.4 Z' fill='#C3C9D4'/><path d='M4 3 L15 15 L12.4 17.2 L11.2 24.4 Z' fill='#A7AFBD'/><path d='M4 3 L24.4 11.6 L15 15 L11.2 24.4 Z' fill='none' stroke='#5C6575' stroke-width='.55' stroke-linejoin='round'/>"
            }
            Skin::Dot => format!(
                "<defs><radialGradient id='d'><stop offset='0' stop-color='{a}' stop-opacity='.75'/><stop offset='.45' stop-color='{a}' stop-opacity='.28'/><stop offset='1' stop-color='{a}' stop-opacity='0'/></radialGradient></defs><circle cx='10' cy='10' r='10' fill='url(#d)'/><circle cx='10' cy='10' r='4.9' fill='#fff'/><circle cx='10' cy='10' r='4.9' fill='none' stroke='#000' stroke-opacity='.28' stroke-width='.6'/><circle cx='10' cy='10' r='3.3' fill='{a}'/>"
            ),
            Skin::Comet => format!(
                "<defs><linearGradient id='d' gradientUnits='userSpaceOnUse' x1='6' y1='5' x2='28' y2='27'><stop offset='0' stop-color='{a}'/><stop offset='.45' stop-color='{a}' stop-opacity='.6'/><stop offset='1' stop-color='{a}' stop-opacity='0'/></linearGradient></defs>\
                <path d='M4 3 L15.6 6.6 Q22 14 29 28 Q14 22 7 15.4 Z' fill='url(#d)'/><path d='M8 8 Q16 14 24 24' fill='none' stroke='#fff' stroke-opacity='.55' stroke-width='1.1' stroke-linecap='round'/>"
            ) + &plain.solid("<path d='M4.4 3.4 L14.8 7.4 L10.4 10.4 L7.4 14.8 Z'/>", body),
            Skin::Ice => {
                self.solid(&format!("<path d='{KITE}'/>"), body)
                    + "<path d='M4 3 L13.2 14.6 L9.6 23.6 Z' fill='#5FB2E0' fill-opacity='.42'/><path d='M4 3 L11 8.6 L22.4 11.4 Z' fill='#fff' fill-opacity='.8'/><path d='M4 3 L8.4 13.6 L13.2 14.6' fill='none' stroke='#fff' stroke-width='.7' stroke-opacity='.95' stroke-linejoin='round'/>"
            }
            Skin::Large => format!("<g transform='translate(4 3) scale(1.28) translate(-4 -3)'>{}</g>", plain.arrow(body)),
            _ => return None,
        })
    }

    /// A soft shadow a little under the shape: a few faint ones on top of each other, each wider than the one before.
    fn shadow(&self, shape: &str, wide: f32, join: &str, filled: bool) -> String {
        if self.shade == 0. {
            return String::new();
        }
        let fill = if filled { "#000" } else { "none" };
        (0..5).map(|n| format!("<g transform='translate(0 {:.2})' fill='{fill}' stroke='#000' opacity='{:.3}' stroke-width='{:.2}' stroke-linejoin='{join}' stroke-linecap='round'>{shape}</g>", 0.5 + 0.22 * n as f32, 0.075 * self.shade, wide + 0.3 + 0.62 * n as f32)).collect()
    }

    fn calm(&self) -> bool {
        matches!(self.form, Form::Slender | Form::Full)
    }

    /// Lines instead of a shape: the same three on top of each other.
    fn lines(&self, lines: &str, thick: f32) -> String {
        let (cap, halo) = (if self.soft > 0.3 { "round" } else { "butt" }, if light(self.edge) { "#000000" } else { "#ffffff" });
        let ends = if self.soft > 0.3 { "round" } else { "square" };
        if self.skin == Skin::Neon {
            let one = |colour: u32, wide: f32, clear: f32| format!("<g fill='none' stroke='{}' stroke-width='{wide}' stroke-opacity='{clear}' stroke-linecap='round' stroke-linejoin='round'>{lines}</g>", Self::hex(colour));
            return one(0x000000, thick + 3.4, 0.4) + &one(self.accent, thick + 3., 0.25) + &one(self.accent, thick + 1., 1.) + &one(blend(self.accent, 0xFFFFFF, 0.75), thick * 0.5, 1.);
        }
        let one = |colour: &str, wide: f32, more: &str| format!("<g fill='none' stroke='{colour}' stroke-width='{wide}' stroke-linecap='{ends}' stroke-linejoin='{}' {more}>{lines}</g>", if cap == "round" { "round" } else { "miter" });
        self.shadow(lines, thick + self.rim * 2., "round", false) + &one(halo, thick + self.rim * 2. + if self.calm() { 0.5 } else { 1.2 }, "opacity='.38'") + &one(&Self::hex(self.edge), thick + self.rim * 2., "") + &one(&Self::hex(self.body), thick, "")
    }

    fn arrow(&self, body: u32) -> String {
        if let Some(other) = self.other(body) {
            return other;
        }
        match self.form {
            Form::Slender => self.solid(&format!("<path d='{SLENDER}'/>"), body),
            Form::Full => self.solid(&format!("<path d='{FULL}'/>"), body),
            Form::Tail => self.solid(&format!("<path d='{TAIL}'/>"), body),
            Form::Kite => self.solid(&format!("<path d='{KITE}'/>"), body),
            // Built of squares of one and a half.
            Form::Blocks => {
                const ROWS: [&str; 13] = ["#", "##", "###", "####", "#####", "######", "#######", "########", "#########", "#####", "## ##", "#   ##", "    ##"];
                self.blocks(&ROWS, 4., 3., 1.6, body)
            }
        }
    }

    /// Squares set in rows; a `#` is one.
    fn blocks(&self, rows: &[&str], x: f32, y: f32, each: f32, body: u32) -> String {
        let mut path = String::new();
        for (n, row) in rows.iter().enumerate() {
            for (m, _) in row.bytes().enumerate().filter(|c| c.1 == b'#') {
                path += &format!("M{:.2} {:.2}h{each}v{each}h-{each}z", x + m as f32 * each, y + n as f32 * each);
            }
        }
        let sharp = Set { soft: 0.12, ..*self };
        sharp.solid(&format!("<path d='{path}'/>"), body)
    }

    fn hand(&self) -> String {
        if self.form == Form::Blocks {
            const ROWS: [&str; 14] = ["   ##", "   ##", "   ##", "   ##", "   #####", "   ########", "   #########", "## #########", "############", " ###########", "  ##########", "  #########", "   ########", "   ########"];
            return self.blocks(&ROWS, 7.8, 3., 1.6, self.body);
        }
        if self.calm() {
            let line = if matches!(self.skin, Skin::Clay) { Self::hex(blend(self.body, 0x000000, 0.35)) } else { Self::hex(self.edge) };
            let slim = self.form == Form::Slender;
            let (shape, between, thick) = if slim { (SLIM, "M14.95 12.4V16.6M18.1 13V16.9M21.1 14V17.2", 0.95) } else { (POINTING, "M15.2 12.6V16.2M18.75 13.2V16.6M22 14.2V17", 0.85) };
            let lines = format!("<path d='{between}' fill='none' stroke='{line}' stroke-opacity='.9' stroke-width='{thick}' stroke-linecap='round'/>");
            return Set { soft: if self.skin == Skin::Clay { 1.6 } else { 0.5 }, ..*self }.solid(&format!("<path d='{shape}'/>"), self.body) + &lines;
        }
        let shape = "<path d='M11.4 5.2 a2 2 0 0 1 4 0 V12.6 L21.6 13.9 a3.2 3.2 0 0 1 2.5 3.6 L23.2 23 a4.6 4.6 0 0 1 -4.5 3.8 H14.6 a4.6 4.6 0 0 1 -3.7 -1.9 L6.7 19.2 a1.75 1.75 0 0 1 2.6 -2.3 L11.4 18.6 Z'/>";
        let line = Self::hex(self.edge);
        Set { soft: self.soft.min(0.8), ..*self }.solid(shape, self.body) + &format!("<path d='M15.6 13.4V16.4M18.6 14.2V16.8M21.4 15V17.2' fill='none' stroke='{line}' stroke-opacity='.7' stroke-width='.9' stroke-linecap='round'/>")
    }

    /// An arrow with two heads, lying; turned for the other ways.
    fn both(turn: i32) -> String {
        format!("<path transform='rotate({turn} 16 16)' d='M3.6 16 L9.4 10.4 V14.4 H22.6 V10.4 L28.4 16 L22.6 21.6 V17.6 H9.4 V21.6 Z'/>")
    }

    /// The waiting, at this place of its round (0 to 1), around a point.
    fn wait(&self, x: f32, y: f32, r: f32, at: f32) -> String {
        use std::f32::consts::TAU;
        let accent = Set { body: self.accent, edge: if light(self.accent) { 0x101114 } else { 0xFFFFFF }, clear: 1., ..*self };
        if self.form == Form::Blocks {
            // Eight squares in a ring; a bright one runs around and the ones behind it fade.
            let mut out = String::new();
            for n in 0..8 {
                let (cx, cy) = [(-1., -1.), (0., -1.), (1., -1.), (1., 0.), (1., 1.), (0., 1.), (-1., 1.), (-1., 0.)][n];
                let behind = ((at * 8.).floor() as i32 - n as i32).rem_euclid(8) as f32;
                let s = r * 0.52;
                out += &format!("<rect x='{:.2}' y='{:.2}' width='{s}' height='{s}' fill='{}' fill-opacity='{:.2}' stroke='{}' stroke-width='.9'/>", x + cx * r * 0.72 - s / 2., y + cy * r * 0.72 - s / 2., Self::hex(self.accent), (1. - behind / 7.).max(0.12), Self::hex(accent.edge));
            }
            return out;
        }
        // An arc that breathes as it turns, chased by a drop that swells when they meet.
        let turn = at * TAU * 2.;
        let long = TAU * (0.42 + 0.22 * (at * TAU).sin());
        let point = |a: f32| (x + r * a.cos(), y + r * a.sin());
        let (a, b) = (point(turn), point(turn + long));
        let arc = format!("<path d='M{:.2} {:.2} A{r} {r} 0 {} 1 {:.2} {:.2}'/>", a.0, a.1, (long > TAU / 2.) as u8, b.0, b.1);
        let d = point(turn - 0.62);
        let drop = r * (0.19 + 0.07 * (at * TAU).sin().max(0.));
        accent.lines(&arc, r * 0.32) + &format!("<circle cx='{:.2}' cy='{:.2}' r='{drop:.2}' fill='{}' stroke='{}' stroke-width='{}'/>", d.0, d.1, Self::hex(self.accent), Self::hex(accent.edge), self.rim * 0.9)
    }

    /// The shape of a cursor by itself, at rest.
    fn draw_shape(&self, kind: Kind, at: f32) -> String {
        // Thin lines of white on white would be lost on a light page.
        if matches!(kind, Kind::Text | Kind::Cross) && light(self.body) && light(self.edge) {
            return Set { edge: 0x1B1C20, ..*self }.draw_shape(kind, at);
        }
        match kind {
            Kind::Arrow => self.arrow(self.body),
            Kind::Hand => self.hand(),
            Kind::Text if self.calm() => self.lines("<path d='M12.9 7.4 C14.9 7.4 16 8.1 16 9.6 V22.4 C16 23.9 14.9 24.6 12.9 24.6 M19.1 7.4 C17.1 7.4 16 8.1 16 9.6 M19.1 24.6 C17.1 24.6 16 23.9 16 22.4 M14.2 17.4 H17.8'/>", 1.75),
            Kind::Up | Kind::Size(_) | Kind::Move if self.soft > 2. => Set { soft: 1.6, ..*self }.draw_shape(kind, at),
            Kind::Up if self.calm() => self.solid("<path d='M16 3.6 L21.6 10 H17.3 V25.4 H14.7 V10 H10.4 Z'/>", self.body),
            Kind::Size(turn) if self.calm() => self.solid(&format!("<path transform='rotate({turn} 16 16)' d='M4.8 16 L10 11.2 V14.8 H22 V11.2 L27.2 16 L22 20.8 V17.2 H10 V20.8 Z'/>"), self.body),
            Kind::Move if self.calm() => self.solid("<path d='M16 3.6 L20.2 8.2 H17.2 V14.8 H23.8 V11.8 L28.4 16 L23.8 20.2 V17.2 H17.2 V23.8 H20.2 L16 28.4 L11.8 23.8 H14.8 V17.2 H8.2 V20.2 L3.6 16 L8.2 11.8 V14.8 H14.8 V8.2 H11.8 Z'/>", self.body),
            Kind::Cross if self.calm() => self.lines("<path d='M16 6.5V13.4M16 18.6V25.5M6.5 16H13.4M18.6 16H25.5'/>", 1.3),
            Kind::Text => self.lines("<path d='M12.4 6.2 Q16 6.2 16 9 V23 Q16 25.8 12.4 25.8 M19.6 6.2 Q16 6.2 16 9 M19.6 25.8 Q16 25.8 16 23'/>", 1.5),
            Kind::Wait => self.wait(16., 16., 9., at),
            Kind::Busy => self.arrow(self.body) + &self.wait(25.4, 24.6, 4.5, at),
            Kind::Cross => self.lines("<path d='M16 5V27M5 16H27'/>", 1.3),
            Kind::Up => self.solid("<path d='M16 3 L23 11 H18 V27 H14 V11 H9 Z'/>", self.body),
            Kind::Size(turn) => self.solid(&Self::both(turn), self.body),
            Kind::Move => self.solid("<path d='M16 2.6 L20.4 7.6 H17.5 V14.5 H24.4 V11.6 L29.4 16 L24.4 20.4 V17.5 H17.5 V24.4 H20.4 L16 29.4 L11.6 24.4 H14.5 V17.5 H7.6 V20.4 L2.6 16 L7.6 11.6 V14.5 H14.5 V7.6 H11.6 Z'/>", self.body),
            Kind::No => Set { body: 0xE5484D, edge: 0xFFFFFF, clear: 1., ..*self }.lines("<circle cx='16' cy='16' r='9'/><path d='M9.8 9.8 L22.2 22.2'/>", 3.),
            Kind::Help => self.arrow(self.body) + &Set { body: self.accent, edge: if light(self.accent) { 0x101114 } else { 0xFFFFFF }, clear: 1., ..*self }.lines("<path d='M22.4 19.6 a3.1 3.1 0 1 1 4.6 2.7 c-1 .6 -1.5 1.1 -1.5 2.3 M25.5 28.3 v.1'/>", 1.9),
        }
    }

    /// One cursor as SVG on a field of 32. `at` is the place in the round for those that move; `press` how far it is
    /// pressed in (0 not, 1 wholly, below 0 a little out again).
    pub fn draw(&self, kind: Kind, at: f32, press: f32, hot: (f32, f32)) -> String {
        let shape = if kind == Kind::Arrow { self.arrow(blend(self.body, self.accent, press.clamp(0., 1.) * 0.85)) } else { self.draw_shape(kind, at) };
        let (k, (x, y)) = (1. - press * 0.14, hot);
        format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 32 32'><g transform='translate({x} {y}) scale({k}) translate(-{x} -{y})'>{shape}</g></svg>")
    }
}

fn blend(a: u32, b: u32, part: f32) -> u32 {
    let one = |s: u32| ((a >> s & 255) as f32 + ((b >> s & 255) as f32 - (a >> s & 255) as f32) * part).round() as u32;
    one(16) << 16 | one(8) << 8 | one(0)
}
