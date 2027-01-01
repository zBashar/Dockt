//! The settings pages for how the dock behaves (`ways`), for its single icons and commands (`items`), for the alarms, and
//! for keeping, bringing back and resetting everything (`backup`).
use super::*;
use crate::backup::{self, Reset};
use crate::ways::{self, Kind, WAYS};
use crate::docks;
use crate::{alarms, items};

/// The two further pages of the dock are reached from its own, and stand under it on the left.
pub(super) const BEHAVES: usize = 13;
pub(super) const APPS: usize = 14;
pub(super) const ALARMS: usize = 15;
pub(super) const BACKUP: usize = 16;
pub(super) const DOCKS: usize = 17;
const DOCK: usize = 2;
const TABS: [(usize, &str); 4] = [(DOCK, "Appearance"), (BEHAVES, "Behaviour"), (APPS, "Apps and commands"), (DOCKS, "More docks")];
/// Which of the lines one types into belong to these pages.
const NAME: usize = 5;
const WORDS: usize = 6;
const SAYS: usize = 7;
const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const RESETS: [(Reset, &str); 3] = [(Reset::Dock, "Reset the dock"), (Reset::Settings, "Reset settings"), (Reset::All, "Reset everything")];

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Tap {
    /// Another page of the dock.
    Tab(usize),
    /// A slider or a switch of the dock's ways, one choice of several, and all of them back to the usual.
    Way(usize),
    To(usize, i32),
    Usual,
    /// One of the icons, and what can be done with the chosen one.
    Icon(usize),
    Picture,
    Bare,
    Admin,
    Hide,
    Still,
    /// A command, on the dock or not; an app that was hidden, shown again.
    Command(usize),
    Show(usize),
    /// The further docks: another one, one of them, and of the chosen one its edge, the next screen, its size, its
    /// switches, an app, a command, and off with it.
    DockNew,
    DockOf(usize),
    DockSide(usize),
    DockNext,
    DockSize,
    DockTurn(usize),
    DockApp(usize),
    DockCommand(usize),
    DockGone,
    /// An alarm: chosen, on or off, another one; and of the chosen one its hour (0), its minute (1), a day, what it opens.
    Alarm(usize),
    Ring(usize),
    Another,
    Time(usize),
    Day(usize),
    Opens,
    OpensNot,
    Delete,
    /// Backups: a new one, one from a file, one Dockt made by itself, and the ways back to the beginning.
    Save,
    Bring,
    Own(usize),
    Reset(usize),
}

#[derive(Default)]
pub(super) struct Ways {
    /// The icon that is worked on, by its path; and the pictures of all of them as they were made for this window.
    path: String,
    signs: std::collections::HashMap<String, windows::Win32::Graphics::Direct2D::ID2D1Bitmap>,
    alarm: usize,
    /// The further dock that is worked on.
    dock: usize,
    /// What was pressed once and is done when it is pressed again.
    pub(super) sure: Option<Tap>,
    said: Option<&'static str>,
}

pub(super) fn parent(page: usize) -> usize {
    if matches!(page, BEHAVES | APPS | DOCKS) { DOCK } else { page }
}

impl Edit {
    /// The pages of the dock, beside their name.
    pub(super) fn tabs(&mut self) {
        if parent(self.page) != DOCK {
            return;
        }
        let each: Vec<f32> = TABS.iter().map(|t| self.canvas.measure(&crate::words::said(t.1), Font::Small) + 24. + 8.).collect();
        let mut x = WIDE - 56. - each.iter().sum::<f32>();
        for (page, words) in TABS {
            x = self.chip(x, 18., words, Hit::Way(Tap::Tab(page)), self.page == page, false);
        }
    }

    /// Rounded words one after the other, on as many lines as they need. Gives back where the next thing goes.
    fn chips(&mut self, all: &[(&str, Hit, bool)], y: f32) -> f32 {
        let (mut x, mut y) = (LEFT, y);
        for (words, hit, on) in all {
            let w = self.canvas.measure(&crate::words::said(words), Font::Small) + 24.;
            if x > LEFT && x + w > RIGHT {
                (x, y) = (LEFT, y + 36.);
            }
            x = self.chip(x, y, words, *hit, *on, false);
        }
        y + 36.
    }

    /// A line to type into.
    fn typing(&mut self, n: usize, words: &str, hint: &str, r: Rect) {
        let look = self.look;
        let round = if self.square { 0. } else { rules::ROW };
        let on = self.focus == n + 1;
        self.canvas.text(words, rect(r.l, r.t, r.l + 150., r.b), Font::Body, look.text);
        let field = rect(r.l + 158., r.t, r.r, r.b);
        self.canvas.fill(field, alpha(look.text, if on { 0.12 } else { 0.07 }), round);
        if on {
            self.canvas.stroke(field, look.accent_edge, round, 1.5);
        }
        let typed = self.other[n].clone();
        let room = rect(field.l + 12., field.t, field.r - 12., field.b);
        if on {
            self.other_line[n].draw(&self.canvas, &typed, hint, room, Font::Body, &look);
        } else {
            self.canvas.text(if typed.is_empty() { hint } else { &typed }, room, Font::Body, if typed.is_empty() { look.faint } else { look.text });
        }
        self.zones.push((field, Hit::Other(n)));
        self.walk.about.push((Hit::Other(n), crate::speak::Kind::Line, words.into(), String::new(), on));
    }

    /// Everything about these groups of ways, one under the other.
    pub(super) fn ways_of(&mut self, groups: &[&str], mut y: f32) -> f32 {
        for group in groups {
            if self.page == 5 {
                // Among the groups of that page it has the same heading as they have.
                self.label(group, y);
                y += 24.;
            } else {
                self.canvas.text(group, rect(LEFT + 2., y, RIGHT, y + 24.), Font::Strong, self.look.text);
                y += 32.;
            }
            if *group == "Auto-hide" {
                y = self.switches(&[(10, 0)], y);
            }
            let all: Vec<usize> = (0..ways::ALL).filter(|&n| WAYS[n].group == *group).collect();
            let mut at = 0;
            while at < all.len() {
                let alike = |n: usize| std::mem::discriminant(&WAYS[n].kind) == std::mem::discriminant(&WAYS[all[at]].kind);
                let run: Vec<usize> = all[at..].iter().copied().take_while(|&n| alike(n)).collect();
                match WAYS[all[at]].kind {
                    Kind::Switch => {
                        let rows: Vec<(u16, &str, bool, Hit)> = run.iter().map(|&n| (0, WAYS[n].words, ways::on(n), Hit::Way(Tap::Way(n)))).collect();
                        y = self.group(&rows, y);
                        at += run.len();
                    }
                    Kind::Slide(..) => {
                        let rows: Vec<(Hit, &str, f32, String)> = run
                            .iter()
                            .filter_map(|&n| {
                                let Kind::Slide(unit, least, most, _) = WAYS[n].kind else { return None };
                                let now = ways::get(n);
                                let says = crate::words::measured(now, unit);
                                Some((Hit::Way(Tap::Way(n)), WAYS[n].words, (now - least) as f32 / (most - least) as f32, says))
                            })
                            .collect();
                        y = self.sliders(&rows, y);
                        at += run.len();
                    }
                    _ => {
                        let n = all[at];
                        self.label(WAYS[n].words, y);
                        let rows: Vec<(&str, Hit, bool)> = WAYS[n].choices().into_iter().enumerate().map(|(k, words)| (words, Hit::Way(Tap::To(n, k as i32)), ways::get(n) == k as i32)).collect();
                        y = self.chips(&rows, y + 24.) + 4.;
                        if n == ways::KEY && crate::dock::TAKEN.load(std::sync::atomic::Ordering::Relaxed) {
                            self.canvas.text("Another app uses these keys", rect(LEFT + 2., y, RIGHT, y + 20.), Font::Small, self.look.dim);
                            y += 28.;
                        }
                        at += 1;
                    }
                }
            }
            y += 12.;
        }
        y
    }

    pub(super) fn behaves_page(&mut self) {
        let y = self.ways_of(&["Clicks", "Apps", "Names", "Window previews", "Icons", "Position", "Auto-hide", "Motion", "Menus"], HEAD);
        self.chip(LEFT, y, "Reset behaviour", Hit::Way(Tap::Usual), false, ways::is_usual());
        self.zones.push((rect(LEFT, y + 28., LEFT + 1., y + 36.), Hit::Find));
    }

    // ------------------------------------------------------------ icons and commands

    fn signs(&mut self) -> Vec<(String, String, bool)> {
        let all: Vec<_> = crate::dock::all().into_iter().filter(|a| !items::of(&a.0).is_some_and(|o| o.hide)).collect();
        if !all.iter().any(|a| a.0 == self.ways.path) {
            self.work_on(all.first().map(|a| a.0.clone()).unwrap_or_default());
        }
        all
    }

    /// This icon is worked on from now.
    pub(super) fn work_on(&mut self, path: String) {
        let own = items::of(&path).unwrap_or_default();
        (self.other[NAME], self.other[WORDS]) = (own.name, own.words);
        self.other_line[NAME].end();
        self.other_line[WORDS].end();
        self.ways.path = path;
    }

    fn sign_of(&mut self, path: &str) -> Option<windows::Win32::Graphics::Direct2D::ID2D1Bitmap> {
        if !self.ways.signs.contains_key(path)
            && let Some(made) = crate::dock::picture_of(path).and_then(|p| self.canvas.bitmap(&p))
        {
            self.ways.signs.insert(path.into(), made);
        }
        self.ways.signs.get(path).cloned()
    }

    pub(super) fn apps_page(&mut self) {
        if self.canvas.lost.replace(false) {
            self.ways.signs.clear();
        }
        let look = self.look;
        let round = if self.square { 0. } else { rules::CARD };
        let all = self.signs();
        const EACH: f32 = 56.;
        self.label("Choose an icon", HEAD);
        let (mut x, mut y) = (LEFT, HEAD + 24.);
        for (n, (path, _, _)) in all.iter().enumerate() {
            if x + EACH > RIGHT {
                (x, y) = (LEFT, y + EACH + 8.);
            }
            let r = rect(x, y, x + EACH, y + EACH);
            let (on, hit) = (*path == self.ways.path, Hit::Way(Tap::Icon(n)));
            self.canvas.fill(r, alpha(look.text, if on { 0.14 } else if self.hot == Some(hit) { 0.10 } else { 0.05 }), round);
            if on {
                self.canvas.stroke(r, look.accent_edge, round, 2.);
            }
            if let Some(bitmap) = self.sign_of(path) {
                self.canvas.image(&bitmap, r.inset(10., 10.), 1.);
            }
            self.zones.push((r, hit));
            self.walk.about.push((hit, crate::speak::Kind::Button, crate::base::stem(path).into(), String::new(), on));
            x += EACH + 8.;
        }
        y += EACH + 16.;
        if let Some((path, usual, _)) = all.iter().find(|a| a.0 == self.ways.path).cloned() {
            let own = items::of(&path).unwrap_or_default();
            let command = items::command(&path).is_some();
            self.typing(NAME, "Name", &crate::words::said(&usual), rect(LEFT, y, RIGHT, y + 32.));
            y += 40.;
            if !command {
                self.typing(WORDS, "Launch options", "--example", rect(LEFT, y, RIGHT, y + 32.));
                y += 40.;
            }
            self.canvas.text("Icon", rect(LEFT, y, LEFT + 150., y + 28.), Font::Body, look.text);
            let x = self.chip(LEFT + 158., y, "Choose a picture", Hit::Way(Tap::Picture), false, false);
            let x = self.chip(x, y, "Use original icon", Hit::Way(Tap::Bare), false, own.picture.is_empty());
            self.canvas.text("Or drop a picture on the app", rect(x + 4., y, RIGHT, y + 28.), Font::Small, look.dim);
            y += 40.;
            if !command {
                y = self.group(&[(0, "Always run as administrator", own.admin, Hit::Way(Tap::Admin)), (0, "Hide window previews", own.still, Hit::Way(Tap::Still)), (0, "Hide from the dock", own.hide, Hit::Way(Tap::Hide))], y);
            }
            y += 4.;
        }
        let hidden = items::hidden();
        if !hidden.is_empty() {
            self.label("Hidden apps", y);
            let names: Vec<String> = hidden.iter().map(|p| self.name_of(p)).collect();
            let rows: Vec<(&str, Hit, bool)> = names.iter().enumerate().map(|(n, words)| (words.as_str(), Hit::Way(Tap::Show(n)), false)).collect();
            y = self.chips(&rows, y + 24.) + 4.;
        }
        self.canvas.text("Commands on the dock", rect(LEFT + 2., y + 4., RIGHT, y + 28.), Font::Strong, look.text);
        y += 36.;
        let there = crate::dock::all();
        for group in ["Desktop", "Media", "System", "Settings"] {
            self.label(group, y);
            let rows: Vec<(&str, Hit, bool)> = items::COMMANDS.iter().enumerate().filter(|(_, c)| c.group == group).map(|(n, c)| (c.name, Hit::Way(Tap::Command(n)), there.iter().any(|t| t.0 == format!("cmd:{}", c.id)))).collect();
            y = self.chips(&rows, y + 24.) + 4.;
        }
    }

    // ------------------------------------------------------------ further docks

    pub(super) fn look_at_dock(&mut self, n: usize) {
        self.ways.dock = n;
    }

    pub(super) fn docks_page(&mut self) {
        if self.canvas.lost.replace(false) {
            self.ways.signs.clear();
        }
        let look = self.look;
        let round = if self.square { 0. } else { rules::CARD };
        let there = docks::there();
        if !there.contains(&self.ways.dock) {
            self.ways.dock = there.first().copied().unwrap_or(0);
        }
        let mut y = HEAD;
        if there.is_empty() {
            let r = rect(LEFT, y, RIGHT, y + 96.);
            self.canvas.fill(r, alpha(look.text, 0.06), round);
            self.canvas.text_in("Another dock holds the apps, commands and folders you choose", r, Font::Body, look.dim, Align::Center, false);
            y = r.b + 12.;
        }
        let mut rows: Vec<(&str, Hit, bool)> = there.iter().map(|&n| (["", "Dock 2", "Dock 3", "Dock 4"][n], Hit::Way(Tap::DockOf(n)), n == self.ways.dock)).collect();
        if there.len() + 1 < docks::MOST {
            rows.push(("Add another dock", Hit::Way(Tap::DockNew), false));
        }
        y = self.chips(&rows, y) + 4.;
        let n = self.ways.dock;
        if n == 0 {
            return;
        }
        let own = docks::of(n);
        self.label("Position on screen", y);
        let mut rows: Vec<(&str, Hit, bool)> = ["Bottom", "Left", "Right"].into_iter().enumerate().map(|(k, words)| (words, Hit::Way(Tap::DockSide(k)), own.side == k && own.away <= 0.)).collect();
        if crate::tile::screens().len() > 1 {
            rows.push(("Move to the next screen", Hit::Way(Tap::DockNext), false));
        }
        y = self.chips(&rows, y + 24.);
        self.canvas.text("Or drag the dock anywhere on the screen", rect(LEFT + 2., y, RIGHT, y + 20.), Font::Small, look.dim);
        y += 32.;
        y = self.sliders(&[(Hit::Way(Tap::DockSize), "Icon size", (own.size - 28) as f32 / 68., crate::words::measured(own.size, "px"))], y);
        let rows: Vec<(u16, &str, bool, Hit)> = [("Show the background", !own.bare), ("Auto-hide", own.hide), ("Keep windows clear of the dock", own.room), ("Lock position", own.pin)].into_iter().enumerate().map(|(k, (words, on))| (0, words, on, Hit::Way(Tap::DockTurn(k)))).collect();
        y = self.group(&rows, y) + 4.;

        const EACH: f32 = 56.;
        self.label("Apps on this dock", y);
        y += 24.;
        let mut x = LEFT;
        for (k, (path, _)) in self.dock_apps().into_iter().enumerate() {
            if x + EACH > RIGHT {
                (x, y) = (LEFT, y + EACH + 8.);
            }
            let r = rect(x, y, x + EACH, y + EACH);
            let (on, hit) = (docks::holds(n, &path), Hit::Way(Tap::DockApp(k)));
            self.canvas.fill(r, alpha(look.text, if on { 0.14 } else if self.hot == Some(hit) { 0.10 } else { 0.05 }), round);
            if on {
                self.canvas.stroke(r, look.accent_edge, round, 2.);
            }
            if let Some(bitmap) = self.sign_of(&path) {
                self.canvas.image(&bitmap, r.inset(10., 10.), 1.);
            }
            self.zones.push((r, hit));
            self.walk.about.push((hit, crate::speak::Kind::Button, crate::base::stem(&path).into(), String::new(), on));
            x += EACH + 8.;
        }
        y += EACH + 8.;
        self.canvas.text("Or drop apps, files and folders on the dock", rect(LEFT + 2., y, RIGHT, y + 20.), Font::Small, look.dim);
        y += 32.;
        for group in ["Desktop", "Media", "System", "Settings"] {
            self.label(group, y);
            let rows: Vec<(&str, Hit, bool)> = items::COMMANDS.iter().enumerate().filter(|(_, c)| c.group == group).map(|(k, c)| (c.name, Hit::Way(Tap::DockCommand(k)), docks::holds(n, &format!("cmd:{}", c.id)))).collect();
            y = self.chips(&rows, y + 24.) + 4.;
        }
        self.chip(LEFT, y + 8., "Remove this dock", Hit::Way(Tap::DockGone), false, false);
    }

    /// The apps that can stand on a further dock: those the first one knows, and what was put there by hand.
    fn dock_apps(&self) -> Vec<(String, String)> {
        let mut all: Vec<(String, String)> = crate::dock::all().into_iter().map(|a| (a.0, a.1)).collect();
        all.extend(docks::of(self.ways.dock).apps);
        let mut out: Vec<(String, String)> = Vec::new();
        for a in all {
            if !a.0.starts_with("cmd:") && !out.iter().any(|o| o.0.eq_ignore_ascii_case(&a.0)) {
                out.push(a);
            }
        }
        out
    }

    fn name_of(&self, path: &str) -> String {
        let usual = crate::dock::all().into_iter().find(|a| a.0.eq_ignore_ascii_case(path)).map(|a| a.1).unwrap_or_else(|| leaf(path).trim_end_matches(".exe").to_string());
        items::name(path, &usual)
    }

    // ------------------------------------------------------------ alarms

    pub(super) fn alarms_page(&mut self) {
        let look = self.look;
        let round = if self.square { 0. } else { rules::CARD };
        let (all, now) = (alarms::list(), alarms::now());
        self.ways.alarm = self.ways.alarm.min(all.len().saturating_sub(1));
        let mut y = HEAD;
        if all.is_empty() {
            let r = rect(LEFT, y, RIGHT, y + 96.);
            self.canvas.fill(r, alpha(look.text, 0.06), round);
            self.canvas.text_in("No alarms", r, Font::Body, look.dim, Align::Center, false);
            y = r.b + 12.;
        }
        for (n, a) in all.iter().enumerate() {
            let r = rect(LEFT, y, RIGHT, y + 64.);
            let (on, hit) = (n == self.ways.alarm, Hit::Way(Tap::Alarm(n)));
            self.canvas.fill(r, alpha(look.text, if on { 0.12 } else if self.hot == Some(hit) { 0.10 } else { 0.06 }), round);
            if on {
                self.canvas.stroke(r, look.accent_edge, round, 2.);
            }
            let ink = if a.on { look.text } else { look.dim };
            self.canvas.text(&crate::bar::time_said(a.at), rect(r.l + 16., r.t, r.l + 150., r.b), Font::Title, ink);
            let title = if a.words.is_empty() { crate::words::said("Alarm").into_owned() } else { a.words.clone() };
            self.canvas.text(&title, rect(r.l + 158., r.t + 10., r.r - 76., r.t + 32.), Font::Body, ink);
            let days = match a.days {
                0 => crate::words::said("Once").into_owned(),
                0x7F => crate::words::said("Every day").into_owned(),
                d => (0..7).filter(|k| d >> k & 1 == 1).map(|k| crate::words::said(DAYS[k])).collect::<Vec<_>>().join(crate::words::said(", ").as_ref()),
            };
            let rings = alarms::next(a, now).map(|m| if m >= 60 { crate::words::with("in {} h {} min", &[&(m / 60).to_string(), &(m % 60).to_string()]) } else { crate::words::with("in {} min", &[&m.to_string()]) });
            self.canvas.text(&rings.map_or(days.clone(), |r| format!("{days}  ·  {r}")), rect(r.l + 158., r.t + 32., r.r - 76., r.b - 10.), Font::Small, look.dim);
            let knob = rect(r.r - 64., r.t + 10., r.r - 4., r.b - 10.);
            self.grouped = true;
            self.switch(knob, 0, "", a.on, Hit::Way(Tap::Ring(n)));
            self.grouped = false;
            self.zones.push((r, hit));
            y = r.b + 8.;
        }
        if all.len() < alarms::MOST {
            self.chip(LEFT, y + 4., "Add an alarm", Hit::Way(Tap::Another), all.is_empty(), false);
            y += 48.;
        }
        let Some(a) = all.get(self.ways.alarm) else { return };
        if self.focus != SAYS + 1 {
            self.other[SAYS] = a.words.clone();
        }
        y = self.sliders(&[(Hit::Way(Tap::Time(0)), "Hour", (a.at / 60) as f32 / 23., crate::bar::whole_hour(a.at as u32 / 60)), (Hit::Way(Tap::Time(1)), "Minute", (a.at % 60) as f32 / 59., format!("{:02}", a.at % 60))], y);
        self.label("Repeat", y + 4.);
        let rows: Vec<(&str, Hit, bool)> = DAYS.iter().enumerate().map(|(k, d)| (*d, Hit::Way(Tap::Day(k)), a.days >> k & 1 == 1)).collect();
        y = self.chips(&rows, y + 28.) + 8.;
        self.typing(SAYS, "Name", &crate::words::said("Alarm"), rect(LEFT, y, RIGHT, y + 32.));
        y += 40.;
        self.canvas.text("Open", rect(LEFT, y, LEFT + 150., y + 28.), Font::Body, look.text);
        let x = self.chip(LEFT + 158., y, "Choose an app or file", Hit::Way(Tap::Opens), false, false);
        let opens = (!a.opens.is_empty()).then(|| leaf(&a.opens).to_string());
        if let Some(name) = opens {
            let x = self.chip(x, y, "None", Hit::Way(Tap::OpensNot), false, false);
            self.canvas.text(&name, rect(x + 4., y, RIGHT, y + 28.), Font::Small, look.dim);
        }
        y += 44.;
        self.chip(LEFT, y, "Delete this alarm", Hit::Way(Tap::Delete), false, false);
    }

    // ------------------------------------------------------------ backup

    pub(super) fn backup_page(&mut self) {
        let look = self.look;
        let round = if self.square { 0. } else { rules::CARD };
        let mut y = HEAD;
        for (sign, words, about, hit) in [
            (0xE74E, "Save a backup", "Settings, pinned apps, icons, widgets, alarms and your own styles in one file", Tap::Save),
            (0xE777, "Restore from a backup", "Dockt restarts. Your current settings are saved first.", Tap::Bring),
        ] {
            let r = rect(LEFT, y, RIGHT, y + 56.);
            let sure = self.ways.sure == Some(hit);
            self.canvas.fill(r, alpha(look.text, if self.hot == Some(Hit::Way(hit)) { 0.10 } else { 0.06 }), round);
            self.canvas.icon(sign, rect(r.l + 8., r.t, r.l + 44., r.b), 15., look.dim);
            self.canvas.text(words, rect(r.l + 48., r.t + 8., r.r - 12., r.t + 30.), Font::Body, look.text);
            let about = if sure { self.ways.said.unwrap_or(about) } else { about };
            self.canvas.text(about, rect(r.l + 48., r.t + 28., r.r - 12., r.b - 6.), Font::Small, if sure { look.accent_text } else { look.dim });
            self.zones.push((r, Hit::Way(hit)));
            y = r.b + 12.;
        }
        let made = backup::made();
        if !made.is_empty() {
            self.label("Automatic backups", y + 4.);
            let rows: Vec<(&str, Hit, bool)> = made.iter().enumerate().map(|(n, m)| (if self.ways.sure == Some(Tap::Own(n)) { "Press again to restore" } else { m.1.as_str() }, Hit::Way(Tap::Own(n)), self.ways.sure == Some(Tap::Own(n)))).collect();
            y = self.chips(&rows, y + 28.) + 4.;
        }
        self.label("Reset", y + 4.);
        let rows: Vec<(&str, Hit, bool)> = RESETS.iter().enumerate().map(|(n, r)| (if self.ways.sure == Some(Tap::Reset(n)) { "Press again to reset" } else { r.1 }, Hit::Way(Tap::Reset(n)), self.ways.sure == Some(Tap::Reset(n)))).collect();
        y = self.chips(&rows, y + 28.);
        self.canvas.text("Dockt saves a backup before every reset.", rect(LEFT + 2., y, RIGHT, y + 20.), Font::Small, look.dim);
    }

    // ------------------------------------------------------------ what a press does

    pub(super) fn way_press(&mut self, tap: Tap) {
        let sure = self.ways.sure.take() == Some(tap);
        self.ways.said = None;
        let path = self.ways.path.clone();
        let icon = |with: &dyn Fn(&mut items::Own)| {
            items::change(&path, |o| with(o));
            crate::dock::anew(&path);
        };
        match tap {
            Tap::Tab(page) => {
                (self.page, self.turned) = (page, ticks());
                crate::beat::on(self.hwnd, 5);
            }
            Tap::Way(n) => self.set_way(n, 1 - ways::get(n)),
            Tap::To(n, value) => self.set_way(n, value),
            Tap::Usual => {
                ways::usual();
                crate::dock::follow();
            }
            Tap::Icon(n) => {
                if let Some(path) = self.signs().get(n).map(|a| a.0.clone()) {
                    self.work_on(path);
                }
            }
            Tap::Picture => {
                if let Some(file) = pick_file(self.hwnd, w!("Pictures"), w!("*.png;*.ico;*.svg;*.jpg;*.jpeg;*.webp;*.bmp;*.gif")) {
                    items::wear(&path, &file);
                    self.fresh(&path);
                }
            }
            Tap::Bare => {
                items::unwear(&path);
                self.fresh(&path);
            }
            Tap::Admin => icon(&|o| o.admin = !o.admin),
            Tap::Still => icon(&|o| o.still = !o.still),
            Tap::Hide => icon(&|o| o.hide = !o.hide),
            Tap::Show(n) => {
                if let Some(path) = items::hidden().get(n) {
                    items::change(path, |o| o.hide = false);
                    crate::dock::anew(path);
                }
            }
            Tap::Command(n) => {
                let command = &items::COMMANDS[n];
                let path = format!("cmd:{}", command.id);
                if crate::tasks::kept(&path) {
                    crate::tasks::let_go(&path);
                } else {
                    _ = crate::tasks::place(&crate::tasks::Task { key: path.clone(), name: command.name.into(), path: path.clone(), pin: path, windows: Vec::new() }, usize::MAX);
                }
                crate::bar::apps_anew();
            }
            Tap::DockNew => {
                if let Some(n) = docks::another(self.settings.dock_side) {
                    self.ways.dock = n;
                }
                crate::dock::stand_up();
            }
            Tap::DockOf(n) => self.ways.dock = n,
            Tap::DockSide(side) => crate::dock::stand_dock(self.ways.dock, side, 0),
            Tap::DockNext => crate::dock::stand_dock(self.ways.dock, docks::of(self.ways.dock).side, 1),
            Tap::DockSize => {}
            Tap::DockTurn(k) => {
                docks::change(self.ways.dock, |o| match k {
                    0 => o.bare = !o.bare,
                    1 => o.hide = !o.hide,
                    2 => o.room = !o.room,
                    _ => o.pin = !o.pin,
                });
                crate::dock::stand_up();
            }
            Tap::DockApp(k) => {
                if let Some((path, name)) = self.dock_apps().get(k) {
                    docks::turn(self.ways.dock, path, name);
                    crate::dock::stand_up();
                }
            }
            Tap::DockCommand(k) => {
                let command = &items::COMMANDS[k];
                docks::turn(self.ways.dock, &format!("cmd:{}", command.id), command.name);
                crate::dock::stand_up();
            }
            Tap::DockGone => {
                docks::change(self.ways.dock, |o| o.on = false);
                crate::dock::stand_up();
            }
            Tap::Alarm(n) => self.wake(n),
            Tap::Ring(n) => {
                alarms::change(|all| if let Some(a) = all.get_mut(n) { a.on = !a.on });
            }
            Tap::Another => {
                let n = alarms::change(|all| {
                    all.push(alarms::Alarm { on: true, at: 420, ..Default::default() });
                    all.len() - 1
                });
                self.wake(n);
            }
            Tap::Time(_) => {}
            Tap::Day(k) => self.alarm(|a| (a.days, a.on) = (a.days ^ 1 << k, true)),
            Tap::Opens => {
                if let Some(file) = pick_file(self.hwnd, w!("Apps and files"), w!("*.*")) {
                    self.alarm(|a| a.opens = file.clone());
                }
            }
            Tap::OpensNot => self.alarm(|a| a.opens.clear()),
            Tap::Delete => {
                let n = self.ways.alarm;
                alarms::change(|all| if n < all.len() { _ = all.remove(n) });
                self.wake(n.saturating_sub(1));
            }
            Tap::Save => {
                if let Some(to) = save_as(self.hwnd, &backup::name()) {
                    self.ways.said = Some(if backup::save(&to) { "Backup saved" } else { "The backup could not be saved" });
                    self.ways.sure = Some(Tap::Save);
                }
            }
            Tap::Bring => {
                if let Some(from) = pick_file(self.hwnd, w!("Backups"), w!("*.zip")) {
                    if backup::bring(&from) {
                        return crate::bar::ask(crate::bar::RESTART);
                    }
                    (self.ways.sure, self.ways.said) = (Some(Tap::Bring), Some("This file is not a Dockt backup"));
                }
            }
            Tap::Own(n) if sure => {
                if backup::made().get(n).is_some_and(|m| backup::bring(&m.0)) {
                    return crate::bar::ask(crate::bar::RESTART);
                }
            }
            Tap::Reset(n) if sure => {
                if backup::reset(RESETS[n].0) {
                    return crate::bar::ask(crate::bar::RESTART);
                }
            }
            Tap::Own(_) | Tap::Reset(_) => self.ways.sure = Some(tap),
        }
        self.redraw();
    }

    fn set_way(&mut self, n: usize, value: i32) {
        ways::put(n, value);
        ways::keep();
        crate::dock::follow();
    }

    /// Its picture is another one: here, on the dock and wherever else it shows.
    fn fresh(&mut self, path: &str) {
        self.ways.signs.remove(path);
        crate::dock::anew(path);
        crate::bar::apps_anew();
        // It is made on another thread and is there in a moment.
        unsafe { SetTimer(Some(self.hwnd), 6, 400, None) };
    }

    fn wake(&mut self, n: usize) {
        self.ways.alarm = n;
        self.other[SAYS] = alarms::list().get(n).map(|a| a.words.clone()).unwrap_or_default();
        self.other_line[SAYS].end();
    }

    fn alarm(&mut self, with: impl FnOnce(&mut alarms::Alarm)) {
        let n = self.ways.alarm;
        alarms::change(|all| if let Some(a) = all.get_mut(n) { with(a) });
    }

    /// A knob of these pages is moved. `part`: how far along it is.
    pub(super) fn way_slid(&mut self, tap: Tap, part: f32) {
        match tap {
            Tap::Way(n) => {
                let Kind::Slide(_, least, most, _) = WAYS[n].kind else { return };
                let before = ways::get(n);
                ways::put(n, least + (part * (most - least) as f32).round() as i32);
                if ways::get(n) != before {
                    crate::dock::refit();
                }
            }
            Tap::DockSize => {
                docks::change(self.ways.dock, |o| o.size = 28 + (part * 68.).round() as i32);
                crate::dock::refit();
            }
            Tap::Time(which) => self.alarm(|a| {
                let (hour, minute) = (a.at / 60, a.at % 60);
                a.at = if which == 0 { (part * 23.).round() as u32 * 60 + minute } else { hour * 60 + (part * 59.).round() as u32 };
                a.on = true;
            }),
            _ => {}
        }
    }

    pub(super) fn way_slid_out(&mut self, tap: Tap) {
        if let Tap::Way(_) | Tap::DockSize = tap {
            ways::keep();
            crate::dock::follow();
        }
    }

    /// Something was typed into a line of these pages: kept with every letter.
    pub(super) fn typed_way(&mut self) {
        // A style's name has room for 40 letters: the rest would be gone when it is kept.
        const STYLE_NAME: usize = 4;
        if self.focus == STYLE_NAME + 1
            && let Some((at, _)) = self.other[STYLE_NAME].char_indices().nth(40)
        {
            self.other[STYLE_NAME].truncate(at);
        }
        let Some(n) = self.focus.checked_sub(1).filter(|n| matches!(*n, NAME | WORDS | SAYS)) else { return };
        let typed = self.other[n].clone();
        match n {
            SAYS => self.alarm(|a| a.words = typed),
            _ => {
                items::change(&self.ways.path, |o| if n == NAME { o.name = typed.trim().into() } else { o.words = typed.trim().into() });
                crate::dock::renamed();
            }
        }
    }

    /// The pages that show pictures of the dock's icons look again.
    pub(super) fn forget_signs(&mut self) {
        self.ways.signs.clear();
    }
}

fn save_as(owner: HWND, name: &str) -> Option<String> {
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::{FileSaveDialog, IFileSaveDialog, SIGDN_FILESYSPATH};
    unsafe {
        let ask: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        _ = ask.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: w!("Backups"), pszSpec: w!("*.zip") }]);
        _ = ask.SetDefaultExtension(w!("zip"));
        _ = ask.SetFileName(&h(name));
        ask.Show(Some(owner)).ok()?;
        let name = ask.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path = name.to_string().ok();
        CoTaskMemFree(Some(name.0 as *const _));
        path
    }
}

/// How many steps a knob of these pages has.
pub(super) fn steps(tap: Tap) -> f32 {
    match tap {
        Tap::Way(n) => match WAYS[n].kind {
            Kind::Slide(_, least, most, step) => ((most - least) / step.max(1)) as f32,
            _ => 1.,
        },
        Tap::DockSize => 68.,
        Tap::Time(0) => 23.,
        Tap::Time(_) => 59.,
        _ => 20.,
    }
}
