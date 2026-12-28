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
}

#[derive(Clone, Copy, PartialEq)]
pub enum Form {
    /// An arrow with a tail, one like a kite, and one of blocks.
    Tail,
    Kite,
    Blocks,
}

/// The cursors there are, by the numbers Windows has for them, and the point of each that points.
pub const KINDS: [(u32, Kind, (f32, f32)); 14] = [
    (32512, Kind::Arrow, (4., 3.)),
    (32649, Kind::Hand, (13.4, 3.4)),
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
    let one = |form, body, edge, soft, rim, clear| Set { form, body, edge, accent, soft, rim, clear };
    const INK: u32 = 0x111214;
    const SNOW: u32 = 0xFFFFFF;
    match name {
        "Windows" => one(Form::Tail, SNOW, INK, 0.2, 1.0, 1.),
        "Mac" => one(Form::Tail, INK, SNOW, 1.0, 1.3, 1.),
        "Liquid" => one(Form::Kite, 0xF4F8FF, 0x24304A, 2.6, 0.9, 0.62),
        "Frosted" => one(Form::Kite, SNOW, 0x3C4454, 2.4, 1.0, 0.9),
        "Aero" => one(Form::Tail, 0xDDF1FF, 0x0B3A66, 0.6, 1.1, 0.92),
        "Midnight" => one(Form::Kite, 0x141A33, 0xB9C6FF, 2.0, 1.2, 1.),
        "Pure black" => one(Form::Kite, 0x000000, SNOW, 0.3, 1.3, 1.),
        "Pure white" => one(Form::Kite, SNOW, 0x000000, 0.3, 1.3, 1.),
        "Wallpaper" => one(Form::Kite, accent, if light(accent) { INK } else { SNOW }, 2.2, 1.4, 1.),
        "Terminal" => one(Form::Blocks, 0x0A0F0A, accent, 0., 1., 1.),
        "Kashkool" => one(Form::Blocks, if dark { 0xE9E9E2 } else { 0x141414 }, if dark { 0x141414 } else { 0xF4F4F0 }, 0., 1., 1.),
        "GNOME" => one(Form::Tail, 0x1D1D20, SNOW, 1.6, 1.2, 1.),
        "Plasma" => one(Form::Kite, 0x2A2E32, 0xFCFCFC, 0.6, 1.1, 1.),
        "Tiling" => one(Form::Kite, 0x1A1B26, accent, 0.2, 1.4, 1.),
        _ => one(Form::Kite, 0x0C0C0F, SNOW, 2.4, 1.4, 1.),
    }
}

fn light(c: u32) -> bool {
    (c >> 16 & 255) * 3 + (c >> 8 & 255) * 6 + (c & 255) > 1500
}

const TAIL: &str = "M4 3 L4 22.5 L8.6 18.4 L11.8 25.6 L15 24.2 L11.9 17.2 L18 17 Z";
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
        // The body is see-through only where the edge behind it does not show: a mask leaves its middle out.
        if self.clear < 1. {
            return format!(
                "<mask id='m'><rect x='-8' y='-8' width='48' height='48' fill='#fff'/><g fill='#000' stroke='#000' stroke-width='{soft}' stroke-linejoin='{join}'>{shape}</g></mask>\
                <g mask='url(#m)'><g fill='{halo}' stroke='{halo}' stroke-opacity='.45' stroke-width='{}' stroke-linejoin='{join}'>{shape}</g><g fill='{edge}' stroke='{edge}' stroke-width='{wide}' stroke-linejoin='{join}'>{shape}</g></g>\
                <g opacity='{}'><g fill='{ink}' stroke='{ink}' stroke-width='{soft}' stroke-linejoin='{join}'>{shape}</g></g>",
                wide + 1.2,
                self.clear
            );
        }
        format!(
            "<g fill='{halo}' stroke='{halo}' opacity='.38' stroke-width='{}' stroke-linejoin='{join}'>{shape}</g><g fill='{edge}' stroke='{edge}' stroke-width='{wide}' stroke-linejoin='{join}'>{shape}</g><g fill='{ink}' stroke='{ink}' stroke-width='{soft}' stroke-linejoin='{join}'>{shape}</g>",
            wide + 1.2
        )
    }

    /// Lines instead of a shape: the same three on top of each other.
    fn lines(&self, lines: &str, thick: f32) -> String {
        let (cap, halo) = (if self.soft > 0.3 { "round" } else { "butt" }, if light(self.edge) { "#000000" } else { "#ffffff" });
        let ends = if self.soft > 0.3 { "round" } else { "square" };
        let one = |colour: &str, wide: f32, more: &str| format!("<g fill='none' stroke='{colour}' stroke-width='{wide}' stroke-linecap='{ends}' stroke-linejoin='{}' {more}>{lines}</g>", if cap == "round" { "round" } else { "miter" });
        one(halo, thick + self.rim * 2. + 1.2, "opacity='.38'") + &one(&Self::hex(self.edge), thick + self.rim * 2., "") + &one(&Self::hex(self.body), thick, "")
    }

    fn arrow(&self, body: u32) -> String {
        match self.form {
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

    /// One cursor as SVG on a field of 32. `at` is the place in the round for those that move; `press` how far it is
    /// pressed in (0 not, 1 wholly, below 0 a little out again).
    pub fn draw(&self, kind: Kind, at: f32, press: f32, hot: (f32, f32)) -> String {
        let shape = match kind {
            Kind::Arrow => self.arrow(blend(self.body, self.accent, press.clamp(0., 1.) * 0.85)),
            Kind::Hand => self.hand(),
            Kind::Text => self.lines("<path d='M12.4 6.2 Q16 6.2 16 9 V23 Q16 25.8 12.4 25.8 M19.6 6.2 Q16 6.2 16 9 M19.6 25.8 Q16 25.8 16 23'/>", 1.5),
            Kind::Wait => self.wait(16., 16., 9., at),
            Kind::Busy => self.arrow(self.body) + &self.wait(23.6, 23.6, 5., at),
            Kind::Cross => self.lines("<path d='M16 5V27M5 16H27'/>", 1.3),
            Kind::Up => self.solid("<path d='M16 3 L23 11 H18 V27 H14 V11 H9 Z'/>", self.body),
            Kind::Size(turn) => self.solid(&Self::both(turn), self.body),
            Kind::Move => self.solid("<path d='M16 2.6 L20.4 7.6 H17.5 V14.5 H24.4 V11.6 L29.4 16 L24.4 20.4 V17.5 H17.5 V24.4 H20.4 L16 29.4 L11.6 24.4 H14.5 V17.5 H7.6 V20.4 L2.6 16 L7.6 11.6 V14.5 H14.5 V7.6 H11.6 Z'/>", self.body),
            Kind::No => Set { body: 0xE5484D, edge: 0xFFFFFF, clear: 1., ..*self }.lines("<circle cx='16' cy='16' r='9'/><path d='M9.8 9.8 L22.2 22.2'/>", 3.),
            Kind::Help => self.arrow(self.body) + &Set { body: self.accent, edge: if light(self.accent) { 0x101114 } else { 0xFFFFFF }, clear: 1., ..*self }.lines("<path d='M20.6 19.4 a3.1 3.1 0 1 1 4.6 2.7 c-1 .6 -1.5 1.1 -1.5 2.3 M23.7 28.1 v.1'/>", 1.9),
        };
        let (k, (x, y)) = (1. - press * 0.14, hot);
        format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 32 32'><g transform='translate({x} {y}) scale({k}) translate(-{x} -{y})'>{shape}</g></svg>")
    }
}

fn blend(a: u32, b: u32, part: f32) -> u32 {
    let one = |s: u32| ((a >> s & 255) as f32 + ((b >> s & 255) as f32 - (a >> s & 255) as f32) * part).round() as u32;
    one(16) << 16 | one(8) << 8 | one(0)
}
