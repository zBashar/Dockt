//! The notifications of other programs as they arrive, as cards beside the bar in the style of the day: who speaks, what
//! is said, its picture, its buttons and a line to answer in. Up to three at a time, the newest first. They leave by
//! themselves and wait in the list; the mouse on them keeps them.
use crate::base::*;
use crate::look::*;
use crate::pour::{self, Way};
use crate::notes::{By, Note};
use crate::rules;
use crate::settings::Settings;
use std::cell::RefCell;
use std::collections::HashMap;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

pub const CLASS: PCWSTR = w!("DocktToast");
const WM_SIGN: u32 = WM_APP + 64;
/// Writes what shows into `toast.txt`, for the tests.
const WM_STATE: u32 = WM_APP + 66;
/// A panel has opened where the cards were.
const WM_ASIDE: u32 = WM_APP + 67;
/// Something else hangs under the notch now, or no longer does.
const WM_ROOM: u32 = WM_APP + 68;

const WIDE: f32 = 372.;
const PAD: f32 = rules::PAD;
const GAP: f32 = rules::GAP;
const KEY: f32 = 34.;
const FACE: f32 = 44.;
const MOST: usize = 3;
/// How far from its place a card starts.
const FROM: f32 = 36.;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit {
    Card,
    Away,
    Act(usize),
    Code,
    Field,
}

struct Card {
    note: Note,
    /// How tall it is, where it lies and where it goes.
    tall: f32,
    y: f32,
    born: u64,
    gone: u64,
    /// How far it is out of the notch.
    way: Way,
    until: u64,
    copied: bool,
    typed: String,
}

struct Toast {
    hwnd: HWND,
    canvas: Canvas,
    look: Look,
    square: bool,
    cards: Vec<Card>,
    signs: HashMap<String, Option<ID2D1Bitmap>>,
    pictures: HashMap<String, Picture>,
    place: RECT,
    /// They hang under the notch and pour out of it: the small notch as this window counts.
    spout: Option<Rect>,
    /// Where a panel has just opened over the cards: they come again beside it.
    avoid: Option<RECT>,
    zones: Vec<(Rect, u32, Hit)>,
    hot: Option<(u32, Hit)>,
    /// What the mouse went down on. Let go on something else, nothing was meant.
    down: Option<(u32, Hit)>,
    over: bool,
    /// The card whose line is written in, and that line.
    writes: Option<u32>,
    field: crate::field::Field,
    stepped: u64,
}

thread_local! {
    static THE: RefCell<Option<Toast>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Toast) -> R) -> Option<R> {
    THE.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(f)))
}

/// A panel opens here: cards that are in its way go before it takes its picture of the screen, and come again beside it.
pub fn aside(panel: RECT) {
    with(|t| unsafe {
        if IsWindowVisible(t.hwnd).as_bool() && meet(&t.place, &panel) {
            t.avoid = Some(panel);
            _ = ShowWindow(t.hwnd, SW_HIDE);
            _ = windows::Win32::Graphics::Dwm::DwmFlush();
            _ = PostMessageW(Some(t.hwnd), WM_ASIDE, WPARAM(0), LPARAM(0));
        }
    });
}

/// What hangs under the notch has changed its size: the cards go below it.
pub fn room() {
    unsafe {
        if let Ok(window) = FindWindowW(CLASS, None) {
            _ = PostMessageW(Some(window), WM_ROOM, WPARAM(0), LPARAM(0));
        }
    }
}

fn meet(a: &RECT, b: &RECT) -> bool {
    a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom
}

/// Until when it is quiet, in `ticks`; 0 it is not, the largest number until somebody ends it.
static QUIET: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Quiet: what arrives makes no show. It waits in the list, where nothing is lost.
pub fn quiet(on: bool) {
    QUIET.store(if on { u64::MAX } else { 0 }, std::sync::atomic::Ordering::Relaxed);
}
pub fn quiet_until(at: u64) {
    QUIET.store(at, std::sync::atomic::Ordering::Relaxed);
}
pub fn quiet_for() -> u64 {
    QUIET.load(std::sync::atomic::Ordering::Relaxed)
}
pub fn is_quiet() -> bool {
    ticks() < quiet_for()
}

/// One that Windows' own calm does not hold back: an alarm, and the made-up ones for the pictures of the tests.
pub fn made(note: Note) {
    with(|t| t.come(note));
}

/// A notification came. False: this program does not show it, Windows does.
pub fn show(note: Note) -> bool {
    // What rings, a call or an alarm, comes through.
    if is_quiet() && !note.calls {
        // Windows' own card for it stays away too.
        crate::away::shown(note.long);
        return true;
    }
    if crate::notes::undisturbed() {
        return true;
    }
    if !note.answerable() {
        crate::away::leave();
        return false;
    }
    crate::away::shown(note.long);
    with(|t| t.come(note));
    true
}

impl Toast {
    fn sign_name(note: &Note) -> String {
        if note.from.is_empty() { own_path().into() } else { format!("shell:AppsFolder\\{}", note.from) }
    }

    /// The buttons that have a line of their own; the one that sends what is written stands beside it.
    fn keys(note: &Note) -> Vec<usize> {
        let field = note.reply.as_ref().map(|r| r.name.as_str());
        (0..note.acts.len()).filter(|&i| field.is_none_or(|f| note.acts[i].field != f)).take(4).collect()
    }

    fn face(&self, note: &Note) -> bool {
        self.pictures.get(&note.picture).is_some_and(|p| !p.pixels.is_empty())
    }

    fn measure(&self, note: &Note) -> f32 {
        let w = WIDE - 2. * PAD - if note.picture.is_empty() { 0. } else { FACE + 12. };
        let mut h = PAD + 20. + 6. + self.canvas.tall(&note.title, Font::Strong, w).clamp(20., 42.);
        if !note.body.is_empty() {
            h += 2. + self.canvas.tall(&note.body, Font::Body, w).clamp(20., 80.);
        }
        if !note.picture.is_empty() {
            h = h.max(PAD + 20. + 8. + FACE);
        }
        let rows = (!note.code.is_empty()) as usize + note.reply.is_some() as usize + Self::keys(note).len().div_ceil(2);
        if rows > 0 {
            h += 6. + rows as f32 * (KEY + 6.);
        }
        (h + PAD - 2.).ceil()
    }

    fn come(&mut self, note: Note) {
        let now = ticks();
        if self.cards.is_empty() {
            let settings = Settings::load();
            let theme = settings.theme_of(crate::settings::NOTCH);
            self.look = Look::read(&theme);
            self.canvas.floats.set(settings.notched());
            if settings.notched() {
                self.look = self.look.floating();
            }
            self.square = theme.square();
            _ = self.canvas.set_fonts(&theme);
            self.signs.clear();
            self.stepped = now;
            // The faces of earlier ones are not kept: in a month there would be thousands.
            self.pictures.retain(|name, _| name.contains("AppsFolder") || name.to_lowercase().ends_with(".exe"));
        }
        // The same one again, or a newer word of it: it takes the place of the old one.
        let was = self.cards.iter().position(|c| c.note.id == note.id || (!note.tag.is_empty() && c.note.tag == note.tag && c.note.from == note.from && c.note.group == note.group));
        let mut one = Card { tall: self.measure(&note), y: 0., born: now, gone: 0, way: Way::default(), until: now + Self::stays(&note), copied: false, typed: String::new(), note };
        let sign = Self::sign_name(&one.note);
        if !self.pictures.contains_key(&sign) {
            self.pictures.insert(sign.clone(), Picture::default());
            crate::tasks::want_icons(Win::of(self.hwnd), WM_SIGN, vec![sign], (20. * self.canvas.scale()).round() as i32);
        }
        let face = one.note.picture.clone();
        if !face.is_empty() && !self.pictures.contains_key(&face) {
            self.pictures.insert(face.clone(), Picture::default());
            let (window, side) = (Win::of(self.hwnd), (FACE * self.canvas.scale()) as u32);
            std::thread::spawn(move || {
                let _com = Com::start();
                let made = std::fs::read(&face).ok().filter(|b| b.len() < 20_000_000).and_then(|b| crate::media::decode(&b, side));
                window.send(WM_SIGN, 0, Picture { key: face, ..made.unwrap_or_default() });
            });
        }
        match was {
            Some(i) => {
                (one.y, one.born, one.way, one.typed) = (self.cards[i].y, self.cards[i].born, self.cards[i].way, std::mem::take(&mut self.cards[i].typed));
                if self.writes == Some(self.cards[i].note.id) {
                    self.writes = Some(one.note.id);
                }
                self.cards[i] = one;
            }
            None => {
                if self.cards.is_empty() {
                    // While Start hangs there they come at the side.
                    self.spout = crate::notch::spout().filter(|_| !crate::find::shown()).map(|_| Rect::default());
                }
                one.y = self.first();
                self.cards.insert(0, one)
            }
        }
        let mut there = 0;
        for card in self.cards.iter_mut().filter(|c| c.gone == 0) {
            there += 1;
            if there > MOST && self.writes != Some(card.note.id) {
                card.gone = now;
            }
        }
        self.put();
        crate::beat::on(self.hwnd, 1);
    }

    /// How long one stays: as long as the person told Windows, longer where there is a code to type or much to do.
    fn stays(note: &Note) -> u64 {
        let mut seconds = 5u32;
        unsafe { _ = SystemParametersInfoW(SPI_GETMESSAGEDURATION, 0, Some(&mut seconds as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) }
        let asks = note.reply.is_some() || !note.acts.is_empty();
        (seconds.clamp(5, 300) as u64 * 1000 + 1500 + if asks { 2000 } else { 0 }).max(if !note.code.is_empty() { 20_000 } else if note.long { 25_000 } else { 0 })
    }

    /// Where the first card lies: under the notch a little below it, or below what else hangs there.
    fn first(&self) -> f32 {
        if self.spout.is_none() {
            return 0.;
        }
        let hangs = crate::pop::hangs();
        if hangs > 0. { hangs + GAP } else { crate::pop::UNDER }
    }

    /// Whether this card has nothing between itself and the notch, so that it comes out of it and flows back into it.
    fn clear(&self, i: usize) -> bool {
        self.spout.is_some() && crate::pop::hangs() == 0. && self.cards[..i].iter().all(|c| c.gone > 0)
    }

    fn aims(&self) -> Vec<f32> {
        let mut y = self.first();
        self.cards
            .iter()
            .map(|c| {
                let at = y;
                if c.gone == 0 {
                    y += c.tall + GAP;
                }
                at
            })
            .collect()
    }

    /// The window has room for every card where it is and where it goes, at the end of the bar.
    fn put(&mut self) {
        let aims = self.aims();
        let tall = self.cards.iter().zip(&aims).map(|(c, aim)| c.y.max(*aim) + c.tall).fold(1., f32::max);
        unsafe {
            let mut about = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let screen = FindWindowW(crate::bar::CLASS, None).map_or_else(|_| MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY), |b| MonitorFromWindow(b, MONITOR_DEFAULTTOPRIMARY));
            _ = GetMonitorInfoW(screen, &mut about);
            self.canvas.settle(about.rcWork.left + 8, about.rcWork.top + 8);
            let scale = self.canvas.scale();
            let (w, h, gap) = ((WIDE * scale).ceil() as i32, (tall * scale).ceil() as i32, (GAP * scale) as i32);
            let area = about.rcWork;
            let there = IsWindowVisible(self.hwnd).as_bool();
            if !there && self.avoid.is_some() {
                self.spout = None;
            }
            let under = self.spout.and_then(|_| crate::notch::home());
            if let Some(n) = under {
                let lead = (crate::pop::LEAD * scale) as i32;
                let (nw, nh, edge) = ((n.right - n.left) as f32 / scale, (n.bottom - n.top) as f32 / scale, lead as f32 / scale);
                self.canvas.own_rows.set(lead as usize);
                self.spout = Some(rect((WIDE - nw) / 2., edge - nh, (WIDE + nw) / 2., edge));
            }
            let on = |x: i32, y: i32| RECT { left: x, top: y, right: x + w, bottom: y + h };
            let at = |x: i32| on(x, area.top + gap);
            let r = if let Some(n) = under {
                let x = (n.left + n.right - w) / 2;
                let y = n.bottom - (crate::pop::LEAD * scale) as i32;
                RECT { left: x, top: y, right: x + w, bottom: y + h }
            } else if there && self.place.right - self.place.left == w {
                // Where they came they stay, also when the panel beside them has closed.
                on(self.place.left, self.place.top)
            } else {
                let arabic = crate::words::arabic();
                let usual = at(if arabic { area.left + gap } else { area.right - gap - w });
                let open = self.avoid.take().or_else(|| {
                    let mut own = RECT::default();
                    crate::sheet::shown().or_else(crate::panel::shown).filter(|p| GetWindowRect(*p, &mut own).is_ok()).map(|_| own).or_else(crate::notch::open_on)
                });
                match open.filter(|o| meet(o, &usual)) {
                    Some(o) => {
                        // Beside it, on whichever side there is room, else below it.
                        let (before, after) = (o.left - gap - w, o.right + gap);
                        let (fits, also) = (before >= area.left + gap, after + w <= area.right - gap);
                        if arabic && also || also && !fits {
                            at(after)
                        } else if fits {
                            at(before)
                        } else if o.bottom + 2 * gap + h <= area.bottom {
                            on(usual.left, o.bottom + gap)
                        } else {
                            at(if arabic { area.right - gap - w } else { area.left + gap })
                        }
                    }
                    None => usual,
                }
            };
            if r == self.place && there {
                return;
            }
            self.place = r;
            _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), r.left, r.top, w, h, SWP_NOACTIVATE);
            self.canvas.resize();
            if self.look.sees() {
                // What lies behind is taken once for the whole height, while nothing of this covers it.
                if !there {
                    self.canvas.snap_of(RECT { bottom: area.bottom, ..r });
                }
            } else {
                self.canvas.unsnap();
            }
            self.paint();
            if !there {
                _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                SetTimer(Some(self.hwnd), 2, 100, None);
            }
        }
    }

    fn step(&mut self) -> bool {
        let now = ticks();
        let passed = ((now - self.stepped) as f32).min(60.);
        self.stepped = now;
        let had = self.cards.len();
        let (hung, hangs) = (self.spout.is_some(), crate::pop::hangs() > 0.);
        self.cards.retain(|c| c.gone == 0 || if hung && c.way.at < 0.999 && !hangs { c.way.at > 0.02 } else { rules::left(now - c.gone) > 0. });
        let mut moves = self.cards.len() != had;
        if hung {
            for i in 0..self.cards.len() {
                let on = self.cards[i].gone == 0;
                // One that leaves from below the others only fades.
                if on || self.clear(i) {
                    let card = &mut self.cards[i];
                    if rules::still() {
                        card.way = Way::rest(on as u8 as f32);
                    }
                    moves |= card.way.step(now, on as u8 as f32, if on { pour::OPEN } else { pour::SHUT });
                }
            }
        }
        for (aim, card) in self.aims().into_iter().zip(self.cards.iter_mut()) {
            // One that leaves stays where it is while the others close up.
            if card.gone == 0 && card.y != aim {
                card.y = if (card.y - aim).abs() < 0.4 || rules::still() { aim } else { rules::follow(card.y, aim, passed) };
                moves = true;
            }
            moves |= card.gone > 0 || ((now - card.born) as f32) < rules::SETTLE + rules::GROW;
        }
        if self.cards.is_empty() {
            unsafe {
                _ = ShowWindow(self.hwnd, SW_HIDE);
                _ = KillTimer(Some(self.hwnd), 2);
            }
            (self.writes, self.hot, self.over) = (None, None, false);
            return false;
        }
        if !moves || self.cards.len() != had {
            self.put();
        }
        unsafe { _ = InvalidateRect(Some(self.hwnd), None, false) };
        moves
    }

    fn sign(&mut self, name: &str) -> Option<ID2D1Bitmap> {
        if !self.signs.contains_key(name) {
            let made = self.pictures.get(name).filter(|p| !p.pixels.is_empty()).and_then(|p| self.canvas.bitmap(&if name.contains("AppsFolder") || name.to_lowercase().ends_with(".exe") { crate::tasks::adapted(p, self.look.dark) } else { p.clone() }));
            made.as_ref()?;
            self.signs.insert(name.into(), made);
        }
        self.signs.get(name).cloned().flatten()
    }

    fn paint(&mut self) {
        if !self.canvas.begin(rgb(0, 0.)) {
            return;
        }
        self.canvas.touched(self.hot.and_then(|h| self.zones.iter().rev().find(|z| (z.1, z.2) == h).map(|z| z.0)));
        if self.canvas.lost.replace(false) {
            self.signs.clear();
        }
        self.canvas.mirror(crate::words::arabic(), WIDE);
        self.zones.clear();
        // From the oldest to the newest, so that the new one slides in over the others.
        for i in (0..self.cards.len()).rev() {
            let (born, gone, y, tall) = (self.cards[i].born, self.cards[i].gone, self.cards[i].y, self.cards[i].tall);
            let now = ticks();
            let there = if gone > 0 { rules::left(now - gone) } else { rules::ease((now - born) as f32 / rules::SETTLE) };
            // The one next to the notch pours out of it and flows back into it.
            let way = self.cards[i].way.at;
            if let Some(from) = self.spout.filter(|_| self.clear(i) && way < 0.9995) {
                let round = if self.square { 0. } else { rules::PANEL };
                let look = self.look;
                let body = self.canvas.poured(from, rect(0., y, WIDE, y + tall), round, way, &look);
                let within = self.canvas.within(body, round.min(body.h() / 2.));
                let begun = self.canvas.faint(pour::soft(way, 0.5, 0.85));
                // What stands on it goes along with its middle.
                let y = y + (body.t + body.b - 2. * y - tall) / 2.;
                self.canvas.squeeze((body.w() / WIDE).min(body.h() / tall).min(1.), dot((body.l + body.r) / 2., (body.t + body.b) / 2.));
                self.card(i, rect(0., y, WIDE, y + tall), false);
                self.canvas.squeeze(1., dot(0., 0.));
                self.canvas.whole_again(begun);
                self.canvas.whole_again(within);
                continue;
            }
            let there = if self.spout.is_some() && gone == 0 { 1. } else { there };
            if there <= 0. {
                continue;
            }
            let begun = self.canvas.faint(rules::shown(there));
            let x = if self.spout.is_some() { 0. } else { (1. - there) * FROM };
            self.card(i, rect(x, y, WIDE + x, y + tall), true);
            self.canvas.whole_again(begun);
        }
        if crate::speak::asked() {
            let parts = crate::speak::parts(&self.canvas, self.zones.iter().rev().map(|z| (z.0, z.2)), |hit, p| match hit {
                Hit::Away => p.name = "Close".into(),
                Hit::Field => p.kind = crate::speak::Kind::Line,
                _ => {}
            });
            crate::speak::note(self.hwnd, "Notifications", parts);
        }
        self.canvas.end();
    }

    fn card(&mut self, i: usize, r: Rect, ground: bool) {
        let look = self.look;
        let note = self.cards[i].note.clone();
        let id = note.id;
        let round = if self.square { 0. } else { rules::PANEL };
        let small = if self.square { 0. } else { rules::ROW };
        let hot = |hit| self.hot == Some((id, hit));
        let on = self.hot.is_some_and(|h| h.0 == id);
        let (away, code_on) = (hot(Hit::Away), hot(Hit::Code));
        let acts_on: Vec<bool> = (0..note.acts.len()).map(|n| hot(Hit::Act(n))).collect();
        if ground {
            self.canvas.surface(r, round, &look);
        }
        self.zones.push((r, id, Hit::Card));
        let (l, e) = (r.l + PAD, r.r - PAD);
        // ---- who speaks, and when
        let mut y = r.t + PAD - 2.;
        let spot = rect(l, y + 1., l + 18., y + 19.);
        match self.sign(&Self::sign_name(&note)) {
            Some(b) => self.canvas.image(&b, spot, 1.),
            None => self.canvas.icon(0xEA8F, spot, 13., look.dim),
        }
        self.canvas.text(&note.app, rect(l + 26., y, e - 64., y + 20.), Font::Small, look.dim);
        if on {
            let cross = rect(e - 22., y - 3., e + 4., y + 23.);
            if away {
                self.canvas.fill(cross, look.hover, if self.square { 0. } else { 13. });
            }
            self.canvas.icon(0xE711, cross, 10., look.text);
            self.zones.push((cross, id, Hit::Away));
        } else {
            self.canvas.text_in(&crate::notes::ago(note.when), rect(e - 64., y, e, y + 20.), Font::Small, look.dim, Align::Right, false);
        }
        y += 26.;
        // ---- what is said
        let mut words = l;
        if !note.picture.is_empty() {
            let face = rect(l, y + 2., l + FACE, y + 2. + FACE);
            let bend = if self.square { 0. } else if note.round { FACE / 2. } else { rules::ROW };
            match self.face(&note).then(|| self.sign(&note.picture)).flatten() {
                Some(b) => self.canvas.picture(&b, face, bend, 1.),
                None => self.canvas.fill(face, alpha(look.text, 0.08), bend),
            }
            words = face.r + 12.;
        }
        let tall = self.canvas.tall(&note.title, Font::Strong, e - words).clamp(20., 42.);
        self.canvas.text_in(&note.title, rect(words, y, e, y + tall), Font::Strong, look.text, Align::Left, true);
        let mut low = y + tall;
        if !note.body.is_empty() {
            let tall = self.canvas.tall(&note.body, Font::Body, e - words).clamp(20., 80.);
            self.canvas.text_in(&note.body, rect(words, low + 2., e, low + 2. + tall), Font::Body, look.dim, Align::Left, true);
            low += 2. + tall;
        }
        if !note.picture.is_empty() {
            low = low.max(y + 2. + FACE);
        }
        y = low + 12.;
        // ---- what can be done with it
        let quiet = alpha(look.text, 0.07);
        if !note.code.is_empty() {
            let key = rect(l, y, e, y + KEY);
            self.canvas.fill(key, look.accent, small);
            if code_on {
                self.canvas.fill(key, look.hover, small);
            }
            let says = if self.cards[i].copied { crate::words::said("Copied").to_string() } else { crate::words::with("Copy {}", &[&note.code]) };
            self.canvas.text_in(&says, key, Font::Strong, look.on_accent, Align::Center, false);
            self.zones.push((key, id, Hit::Code));
            y += KEY + 6.;
        }
        if let Some(reply) = &note.reply {
            let send = note.acts.iter().position(|a| a.field == reply.name);
            let line = rect(l, y, e, y + KEY);
            self.canvas.fill(line, quiet, small);
            if self.writes == Some(id) {
                self.canvas.stroke(line.inset(0.5, 0.5), look.accent_edge, small, 1.5);
            }
            let said = crate::words::said("Reply");
            let hint = if reply.hint.is_empty() { &*said } else { &reply.hint };
            let room = rect(line.l + 12., line.t, line.r - 42., line.b);
            if self.writes == Some(id) {
                let typed = self.cards[i].typed.clone();
                self.field.draw(&self.canvas, &typed, hint, room, Font::Body, &look);
            } else {
                let typed = &self.cards[i].typed;
                self.canvas.text(if typed.is_empty() { hint } else { typed }, room, Font::Body, if typed.is_empty() { look.dim } else { look.text });
            }
            self.zones.push((line, id, Hit::Field));
            if let Some(n) = send {
                let key = rect(line.r - 32., line.t + 3., line.r - 4., line.b - 3.);
                let ready = !self.cards[i].typed.trim().is_empty();
                if ready {
                    self.canvas.fill(key, look.accent, if self.square { 0. } else { 6. });
                } else if acts_on[n] {
                    self.canvas.fill(key, look.hover, if self.square { 0. } else { 6. });
                }
                self.canvas.icon(0xE724, key, 13., if ready { look.on_accent } else { look.dim });
                self.zones.push((key, id, Hit::Act(n)));
            }
            y += KEY + 6.;
        }
        let keys = Self::keys(&note);
        for pair in keys.chunks(2) {
            let w = (e - l - 6. * (pair.len() - 1) as f32) / pair.len() as f32;
            for (n, &act) in pair.iter().enumerate() {
                let key = rect(l + n as f32 * (w + 6.), y, l + n as f32 * (w + 6.) + w, y + KEY);
                self.canvas.fill(key, quiet, small);
                if acts_on[act] {
                    self.canvas.fill(key, look.hover, small);
                }
                self.canvas.text_in(&note.acts[act].words, rect(key.l + 8., key.t, key.r - 8., key.b), Font::Body, look.text, Align::Center, false);
                self.zones.push((key, id, Hit::Act(act)));
            }
            y += KEY + 6.;
        }
    }

    fn at(&self, l: LPARAM) -> (f32, Option<(u32, Hit)>) {
        let scale = self.canvas.scale();
        let p = dot(self.canvas.flip_x((l.0 & 0xFFFF) as i16 as f32 / scale), (l.0 >> 16 & 0xFFFF) as i16 as f32 / scale);
        (p.x, self.zones.iter().rev().find(|z| z.0.has(p)).map(|z| (z.1, z.2)))
    }

    /// The card leaves. `done`: it was answered or put away, so it need not wait in the list any more.
    fn leave(&mut self, id: u32, done: bool) {
        if let Some(card) = self.cards.iter_mut().find(|c| c.note.id == id && c.gone == 0) {
            card.gone = ticks();
        }
        if self.writes == Some(id) {
            self.stop();
        }
        if done && id != 0 {
            crate::notes::remove(id);
        }
        crate::beat::on(self.hwnd, 1);
    }

    /// The keyboard goes back to the program it came from.
    fn stop(&mut self) {
        self.writes = None;
        unsafe {
            if GetForegroundWindow() == self.hwnd && !BEFORE.with(|b| b.get()).is_invalid() {
                _ = SetForegroundWindow(BEFORE.with(|b| b.get()));
            }
            _ = KillTimer(Some(self.hwnd), 3);
        }
    }

    fn act(&mut self, id: u32, n: usize) {
        let Some(card) = self.cards.iter().find(|c| c.note.id == id) else { return };
        let Some(act) = card.note.acts.get(n).cloned() else { return };
        let reply = card.note.reply.as_ref().filter(|r| act.by == By::Program || act.field == r.name).map(|r| (r.name.clone(), card.typed.trim().to_string()));
        if act.field == reply.as_ref().map_or("", |r| &r.0) && !act.field.is_empty() && reply.as_ref().is_some_and(|r| r.1.is_empty()) {
            // Nothing is written yet: the line waits for it.
            return self.write(id, None);
        }
        card.note.answer(act.by, act.says, reply);
        self.leave(id, true);
    }

    fn write(&mut self, id: u32, x: Option<f32>) {
        unsafe {
            if self.writes != Some(id) {
                let front = GetForegroundWindow();
                if front != self.hwnd {
                    BEFORE.with(|b| b.set(front));
                }
                self.writes = Some(id);
                self.field = Default::default();
                self.field.end();
                crate::tasks::show(self.hwnd.0 as isize);
                _ = SetFocus(Some(self.hwnd));
                SetTimer(Some(self.hwnd), 3, 500, None);
            } else if let (Some(x), Some(card)) = (x, self.cards.iter().find(|c| c.note.id == id)) {
                self.field.press(&self.canvas, &card.typed, x);
            }
            _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    fn click(&mut self, id: u32, hit: Hit) {
        let Some(card) = self.cards.iter_mut().find(|c| c.note.id == id && c.gone == 0) else { return };
        match hit {
            Hit::Card => {
                if !card.note.from.is_empty() {
                    card.note.answer(card.note.by, card.note.launch.clone(), None);
                }
                self.leave(id, true);
            }
            Hit::Away => self.leave(id, true),
            Hit::Code => {
                crate::find::copy(&card.note.code);
                (card.copied, card.until) = (true, ticks() + 1500);
                unsafe { _ = InvalidateRect(Some(self.hwnd), None, false) }
            }
            Hit::Act(n) => self.act(id, n),
            Hit::Field => {}
        }
    }

    fn key(&mut self, key: VIRTUAL_KEY) {
        let Some(id) = self.writes else { return };
        match key {
            VK_ESCAPE => self.stop(),
            VK_RETURN => {
                let send = self.cards.iter().find(|c| c.note.id == id).and_then(|c| c.note.reply.as_ref().and_then(|r| c.note.acts.iter().position(|a| a.field == r.name).or(c.note.acts.iter().position(|a| a.by == By::Program))));
                if let Some(n) = send {
                    self.act(id, n);
                }
            }
            key => {
                if let Some(card) = self.cards.iter_mut().find(|c| c.note.id == id) {
                    self.field.key(&mut card.typed, key);
                }
            }
        }
        unsafe { _ = InvalidateRect(Some(self.hwnd), None, false) }
    }

    fn told(&self) -> String {
        let scale = self.canvas.scale();
        let mut out = format!("cards {}\r\nwrites {}\r\n", self.cards.iter().filter(|c| c.gone == 0).count(), self.writes.unwrap_or(0));
        for c in self.cards.iter().filter(|c| c.gone == 0) {
            out += &format!("card {} {} | {} | {} | typed {}\r\n", c.note.id, c.note.app, c.note.title, c.note.body, c.typed);
        }
        for (r, id, hit) in &self.zones {
            let r = self.canvas.flip(*r);
            out += &format!("zone {} {} {id} {hit:?}\r\n", self.place.left + ((r.l + r.r) / 2. * scale) as i32, self.place.top + ((r.t + r.b) / 2. * scale) as i32);
        }
        out
    }
}

thread_local! {
    /// The window that had the keyboard before a line was written in.
    static BEFORE: std::cell::Cell<HWND> = const { std::cell::Cell::new(HWND(std::ptr::null_mut())) };
}

unsafe extern "system" fn handle(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let redraw = || _ = InvalidateRect(Some(hwnd), None, false);
        match message {
            // The foot of the notch is the notch's.
            WM_NCHITTEST if with(|t| t.spout.is_some() && crate::pop::above(l, t.place.top, t.canvas.scale())) == Some(true) => return LRESULT(HTTRANSPARENT as isize),
            WM_TIMER if w.0 == crate::look::WARM => {
                _ = InvalidateRect(Some(hwnd), None, false);
                _ = UpdateWindow(hwnd);
            }
            WM_PAINT => {
                if with(|t| t.paint()).is_none() {
                    crate::look::later(hwnd);
                }
                _ = ValidateRect(Some(hwnd), None);
            }
            WM_SIGN => {
                let picture = take::<Picture>(l);
                with(|t| {
                    t.signs.remove(&picture.key);
                    t.pictures.insert(picture.key.clone(), *picture);
                });
                redraw();
            }
            WM_ROOM => {
                if with(|t| t.spout.is_some() && !t.cards.is_empty()) == Some(true) {
                    with(|t| t.put());
                    crate::beat::on(hwnd, 1);
                }
            }
            WM_ASIDE => {
                with(|t| {
                    if t.cards.is_empty() || IsWindowVisible(hwnd).as_bool() {
                        return;
                    }
                    let now = ticks();
                    t.cards.iter_mut().filter(|c| c.gone == 0).for_each(|c| c.born = now);
                    t.stepped = now;
                    t.put();
                    crate::beat::on(hwnd, 1);
                });
            }
            // Only for the tests: what is said in a notification is written nowhere else.
            WM_STATE if std::env::var("DOCKT_FOLDER").is_ok() => {
                if let Some(told) = with(|t| t.told()) {
                    _ = std::fs::write(join(&crate::settings::folder(), "toast.txt"), told);
                }
            }
            WM_TIMER if w.0 == 1 => {
                if with(|t| t.step()) == Some(false) {
                    crate::beat::off(hwnd, 1);
                }
            }
            WM_TIMER if w.0 == 3 => redraw(), // the caret
            WM_TIMER => {
                with(|t| {
                    let mut mouse = POINT::default();
                    _ = GetCursorPos(&mut mouse);
                    let (over, now) = (PtInRect(&t.place, mouse).as_bool(), ticks());
                    if !over && t.hot.take().is_some() {
                        redraw();
                    }
                    t.over = over;
                    let writes = t.writes;
                    for card in t.cards.iter_mut().filter(|c| c.gone == 0) {
                        if over || writes == Some(card.note.id) {
                            card.until = card.until.max(now + 2000);
                        }
                    }
                    let late: Vec<u32> = t.cards.iter().filter(|c| c.gone == 0 && now >= c.until).map(|c| c.note.id).collect();
                    late.into_iter().for_each(|id| t.leave(id, false));
                });
            }
            WM_ACTIVATE => {
                if w.0 & 0xFFFF == 0 {
                    with(|t| t.writes = None);
                    _ = KillTimer(Some(hwnd), 3);
                    redraw();
                } else {
                    _ = SetFocus(Some(hwnd));
                }
            }
            WM_CHAR => {
                with(|t| {
                    if let Some(card) = t.writes.and_then(|id| t.cards.iter_mut().find(|c| c.note.id == id)) {
                        t.field.letter(&mut card.typed, w.0 as u32);
                    }
                });
                redraw();
            }
            WM_KEYDOWN => _ = with(|t| t.key(VIRTUAL_KEY(w.0 as u16))),
            WM_MOUSEMOVE => {
                with(|t| {
                    let (x, hot) = t.at(l);
                    if t.field.held
                        && let Some(card) = t.writes.and_then(|id| t.cards.iter().find(|c| c.note.id == id))
                    {
                        t.field.pull(&t.canvas, &card.typed, x);
                        redraw();
                    }
                    if hot != t.hot {
                        t.hot = hot;
                        leaves(hwnd);
                        redraw();
                    }
                });
            }
            WM_MOUSELEAVE => {
                with(|t| {
                    if t.hot.take().is_some() {
                        redraw();
                    }
                });
            }
            WM_LBUTTONDOWN => {
                with(|t| {
                    t.down = t.at(l).1;
                    if let (_, Some((id, hit))) = t.at(l) {
                        let on = t.zones.iter().rev().find(|z| z.1 == id && z.2 == hit).map(|z| z.0);
                        t.canvas.touch(l, on.filter(|_| hit != Hit::Field), if hit == Hit::Card { rules::PANEL } else { rules::ROW });
                    }
                    if let (x, Some((id, Hit::Field))) = t.at(l) {
                        t.write(id, Some(x));
                    }
                });
            }
            WM_LBUTTONUP => {
                with(|t| {
                    t.field.held = false;
                    t.canvas.let_go();
                    let down = t.down.take();
                    if let Some((id, hit)) = t.at(l).1.filter(|h| down == Some(*h)) {
                        t.click(id, hit);
                    }
                });
            }
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            _ => return crate::speak::other(hwnd, message, w, l),
        }
        LRESULT(0)
    }
}

/// Makes the hidden window. On the thread that handles the messages.
pub fn start() {
    // For the tests: as if Focus had been pressed.
    if std::env::var("DOCKT_FOCUS").is_ok() {
        quiet(true);
    }
    unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let class = WNDCLASSW { lpfnWndProc: Some(handle), hInstance: instance.into(), lpszClassName: CLASS, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() };
        RegisterClassW(&class);
        let style = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP;
        let Ok(hwnd) = CreateWindowExW(style, CLASS, &h(crate::NAME), WS_POPUP, 0, 0, WIDE as i32, 100, None, None, Some(instance.into()), None) else { return };
        let theme = Settings::load().theme_of(crate::settings::NOTCH);
        let Ok(canvas) = Canvas::new(hwnd, &theme) else { return };
        let toast = Toast { hwnd, canvas, look: Look::read(&theme), square: false, cards: Vec::new(), signs: HashMap::new(), pictures: HashMap::new(), place: RECT::default(), spout: None, avoid: None, zones: Vec::new(), hot: None, down: None, over: false, writes: None, field: Default::default(), stepped: 0 };
        THE.with(|s| *s.borrow_mut() = Some(toast));
    }
}
