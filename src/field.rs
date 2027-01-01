//! A line of text one types into, as every window of this program has it: a caret that can stand anywhere, a
//! selection made with the mouse or with Shift, Ctrl+A, and cut, copy and paste. The text itself stays with the
//! window; this keeps only where the caret is and where the selection began, counted in letters.
use crate::base::Between;
use crate::look::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

#[derive(Default)]
pub struct Field {
    /// Where the caret is, and where the selection began. Past the end means at the end.
    caret: usize,
    anchor: usize,
    /// The first half of a letter that Windows sends in two, as it does with every emoji.
    half: u32,
    /// The mouse is held down in the line.
    pub held: bool,
    /// When the mouse last went down in it, to tell a second press that comes at once.
    pressed: u64,
    /// Without a caret: the keyboard is somewhere else.
    pub quiet: bool,
    /// Where the left end of the writing is on the screen, how far it was moved to keep the caret in sight, and with
    /// which letters it was drawn last.
    left: f32,
    moved: f32,
    font: Option<Font>,
    /// A text of several lines: what is pasted keeps its own.
    several: bool,
    /// What the text was before each change, with the caret, and what was taken back again. Only good while the text is
    /// still the one that was written here last.
    past: Vec<Was>,
    ahead: Vec<Was>,
    last: String,
    /// What the last change was, and when: letters typed in one go are one step.
    step: (Step, u64),
}

type Was = (String, usize, usize);

#[derive(Clone, Copy, PartialEq, Default)]
enum Step {
    #[default]
    Whole,
    Letter,
    Gone,
}

/// So many steps are kept, and never more than so much text in all.
const STEPS: usize = 200;
const KEPT: usize = 2_000_000;

/// What a key did to the line.
#[derive(PartialEq)]
pub enum Did {
    Nothing,
    Moved,
    Changed,
}

fn held(key: VIRTUAL_KEY) -> bool {
    unsafe { GetKeyState(key.0 as i32) < 0 }
}

/// Opens the clipboard. A program that has just copied, or one that watches what is copied, holds it for a moment:
/// it is asked again for as long as nobody notices.
pub fn clipboard() -> bool {
    (0..30).any(|n| {
        if n > 0 {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        unsafe { OpenClipboard(None) }.is_ok()
    })
}

/// The text on the clipboard, on one line.
pub fn pasted() -> String {
    on_clipboard(4096).chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>().trim().to_string()
}

/// The same with the lines it has.
pub fn pasted_lines() -> String {
    on_clipboard(200_000).replace("\r\n", "\n").chars().map(|c| match c { '\r' | '\u{2028}' | '\u{2029}' => '\n', '\t' => ' ', c => c }).filter(|c| *c == '\n' || !c.is_control()).collect()
}

fn on_clipboard(most: usize) -> String {
    unsafe {
        if !clipboard() {
            return String::new();
        }
        let mut text = String::new();
        if let Ok(handle) = GetClipboardData(13) {
            let memory = HGLOBAL(handle.0);
            let from = GlobalLock(memory) as *const u16;
            if !from.is_null() {
                let mut len = 0;
                while *from.add(len) != 0 && len < most {
                    len += 1;
                }
                text = String::from_utf16_lossy(std::slice::from_raw_parts(from, len));
                _ = GlobalUnlock(memory);
            }
        }
        _ = CloseClipboard();
        text
    }
}

impl Field {
    /// `several`: a text of several lines.
    pub fn of(several: bool) -> Field {
        Field { several, ..Default::default() }
    }

    fn ends(&self, text: &str) -> (usize, usize) {
        let len = text.chars().count();
        let (a, b) = (self.caret.min(len), self.anchor.min(len));
        (a.min(b), a.max(b))
    }

    /// What is selected, from one letter to another, and where the caret stands.
    pub fn span(&self, text: &str) -> (usize, usize) {
        self.ends(text)
    }
    pub fn caret(&self, text: &str) -> usize {
        self.caret.min(text.chars().count())
    }

    /// The caret goes to this letter. `keep`: the selection reaches there.
    pub fn go(&mut self, to: usize, keep: bool) {
        self.caret = to;
        if !keep {
            self.anchor = to;
        }
    }

    fn byte(text: &str, at: usize) -> usize {
        text.char_indices().nth(at).map_or(text.len(), |c| c.0)
    }

    /// The caret goes to the end and nothing is selected: after the text was set from outside.
    pub fn end(&mut self) {
        (self.caret, self.anchor) = (usize::MAX, usize::MAX);
    }

    pub fn all(&mut self) {
        (self.anchor, self.caret) = (0, usize::MAX);
    }

    pub fn selected(&self, text: &str) -> String {
        let (from, to) = self.ends(text);
        text.chars().skip(from).take(to - from).collect()
    }

    /// Puts this in place of what is selected, or at the caret.
    pub fn put(&mut self, text: &mut String, what: &str) {
        let (from, to) = self.ends(text);
        if from == to && what.is_empty() {
            return;
        }
        let one = what.chars().count() == 1 && !what.chars().all(char::is_whitespace);
        self.keep(text, if from == to && one { Step::Letter } else if what.is_empty() && to - from == 1 { Step::Gone } else { Step::Whole });
        text.replace_range(Self::byte(text, from)..Self::byte(text, to), what);
        self.caret = from + what.chars().count();
        self.anchor = self.caret;
        self.last.clone_from(text);
    }

    /// Notes what the text is before it changes.
    fn keep(&mut self, text: &str, step: Step) {
        let now = crate::base::ticks();
        if self.last != text {
            self.past.clear();
        }
        self.ahead.clear();
        if step == Step::Whole || self.past.is_empty() || self.step.0 != step || now.saturating_sub(self.step.1) > 1500 {
            self.past.push((text.to_string(), self.caret, self.anchor));
            while self.past.len() > STEPS || self.past.len() > 1 && self.past.iter().map(|p| p.0.len()).sum::<usize>() > KEPT {
                self.past.remove(0);
            }
        }
        self.step = (step, now);
    }

    /// One step back, or forward again. False: there is none.
    fn step_back(&mut self, text: &mut String, forward: bool) -> bool {
        if self.last != *text {
            return false;
        }
        let was = (text.clone(), self.caret, self.anchor);
        let Some(to) = (if forward { self.ahead.pop() } else { self.past.pop() }) else { return false };
        if forward { self.past.push(was) } else { self.ahead.push(was) }
        (*text, self.caret, self.anchor) = to;
        self.last.clone_from(text);
        self.step = (Step::Whole, 0);
        true
    }

    /// Nothing of what was written stays: for a password.
    pub fn forget(&mut self) {
        self.past.clear();
        self.ahead.clear();
        self.last.clear();
    }

    /// A letter was typed. False: it was not a letter.
    pub fn letter(&mut self, text: &mut String, code: u32) -> bool {
        let half = std::mem::take(&mut self.half);
        if (0xD800..0xDC00).contains(&code) {
            self.half = code;
            return false;
        }
        let code = if half > 0 && (0xDC00..0xE000).contains(&code) { 0x10000 + ((half - 0xD800) << 10) + (code - 0xDC00) } else { code };
        match char::from_u32(code).filter(|c| !c.is_control()) {
            Some(c) => {
                self.put(text, c.encode_utf8(&mut [0; 4]));
                true
            }
            None => false,
        }
    }

    /// The start of the word before this place, or the end of the one after it.
    fn word(text: &str, at: usize, forward: bool) -> usize {
        let letters: Vec<char> = text.chars().collect();
        let mut at = at.min(letters.len());
        if forward {
            while at < letters.len() && letters[at].is_whitespace() { at += 1 }
            while at < letters.len() && !letters[at].is_whitespace() { at += 1 }
        } else {
            while at > 0 && letters[at - 1].is_whitespace() { at -= 1 }
            while at > 0 && !letters[at - 1].is_whitespace() { at -= 1 }
        }
        at
    }

    /// The place one sign further back or on. A flag, a family or a hand with its colour is one sign, however many
    /// letters it is made of.
    fn sign(text: &str, at: usize, forward: bool) -> usize {
        let all: Vec<char> = text.chars().collect();
        let flag = |c: char| ('\u{1F1E6}'..='\u{1F1FF}').contains(&c);
        let within = |n: usize| {
            let (a, b) = (all[n - 1], all[n]);
            matches!(b, '\u{200D}' | '\u{FE0E}' | '\u{FE0F}' | '\u{20E3}' | '\u{1F3FB}'..='\u{1F3FF}' | '\u{E0020}'..='\u{E007F}')
                || a == '\u{200D}' && b >= '\u{2000}'
                || flag(a) && flag(b) && all[..n].iter().rev().take_while(|c| flag(**c)).count() % 2 == 1
        };
        let mut at = if forward { (at + 1).min(all.len()) } else { at.min(all.len()).saturating_sub(1) };
        while at > 0 && at < all.len() && within(at) {
            at = if forward { at + 1 } else { at - 1 };
        }
        at
    }

    /// A key that is not a letter: the arrows, Home and End, Backspace and Delete, Ctrl with A, C, X, V.
    pub fn key(&mut self, text: &mut String, key: VIRTUAL_KEY) -> Did {
        let (ctrl, shift) = (held(VK_CONTROL), held(VK_SHIFT));
        let len = text.chars().count();
        let (from, to) = self.ends(text);
        let caret = self.caret.min(len);
        let go = |field: &mut Field, to: usize| {
            field.caret = to;
            if !shift {
                field.anchor = to;
            } else {
                field.anchor = field.anchor.min(len);
            }
            Did::Moved
        };
        // The line the caret is in, of a text with several.
        let begins = text.chars().take(caret).collect::<Vec<_>>().iter().rposition(|c| *c == '\n').map_or(0, |n| n + 1);
        let ends = begins + text.chars().skip(begins).take_while(|c| *c != '\n').count();
        let first = text.chars().skip(begins).take(ends - begins).find(|c| c.is_alphabetic()).or_else(|| text.chars().take(begins).collect::<Vec<_>>().into_iter().rfind(|c| c.is_alphabetic()));
        // A line that begins in Arabic runs to the left: there the arrow to the left goes on in it.
        let arabic = |c: &char| matches!(c, '\u{0590}'..='\u{08FF}' | '\u{FB1D}'..='\u{FEFC}');
        let key = match key {
            VK_LEFT | VK_RIGHT if first.is_some_and(|c| arabic(&c)) => if key == VK_LEFT { VK_RIGHT } else { VK_LEFT },
            other => other,
        };
        match key {
            VK_LEFT if !shift && from != to => go(self, from),
            VK_RIGHT if !shift && from != to => go(self, to),
            VK_LEFT => go(self, if ctrl { Self::word(text, caret, false) } else { Self::sign(text, caret, false) }),
            VK_RIGHT => go(self, if ctrl { Self::word(text, caret, true) } else { Self::sign(text, caret, true) }),
            VK_HOME => go(self, if ctrl { 0 } else { begins }),
            VK_END => go(self, if ctrl { len } else { ends }),
            VK_A if ctrl => {
                self.all();
                Did::Moved
            }
            VK_C | VK_X if ctrl => {
                if from == to {
                    return Did::Nothing;
                }
                crate::find::copy(&self.selected(text));
                if key == VK_X {
                    self.put(text, "");
                    return Did::Changed;
                }
                Did::Moved
            }
            VK_V if ctrl => {
                let what = if self.several { pasted_lines() } else { pasted() };
                if what.is_empty() {
                    return Did::Nothing;
                }
                self.put(text, &what);
                Did::Changed
            }
            // Ctrl+Shift+Z goes forward too, as Ctrl+Y does.
            VK_Z | VK_Y if ctrl => if self.step_back(text, key == VK_Y || shift) { Did::Changed } else { Did::Nothing },
            VK_BACK | VK_DELETE if len == 0 => Did::Nothing,
            VK_BACK | VK_DELETE if from != to => {
                self.put(text, "");
                Did::Changed
            }
            VK_BACK => {
                (self.anchor, self.caret) = (if ctrl { Self::word(text, caret, false) } else { Self::sign(text, caret, false) }, caret);
                self.put(text, "");
                Did::Changed
            }
            VK_DELETE => {
                (self.anchor, self.caret) = (caret, if ctrl { Self::word(text, caret, true) } else { Self::sign(text, caret, true) });
                self.put(text, "");
                Did::Changed
            }
            _ => Did::Nothing,
        }
    }

    /// Which letter stands at this place across the canvas, by where the line was drawn last.
    fn at(&self, canvas: &Canvas, text: &str, x: f32) -> usize {
        let Some((layout, _)) = self.font.and_then(|f| canvas.typed(text, f, 40.)) else { return usize::MAX };
        let (mut after, mut inside, mut m) = (false.into(), false.into(), DWRITE_HIT_TEST_METRICS::default());
        if unsafe { layout.HitTestPoint(canvas.flip_x(x) - self.left, 20., &mut after, &mut inside, &mut m) }.is_err() {
            return usize::MAX;
        }
        let unit = (m.textPosition + if after.as_bool() { m.length } else { 0 }) as usize;
        let mut units = 0;
        text.chars().take_while(|c| { units += c.len_utf16(); units <= unit }).count()
    }

    /// The mouse went down in the line: the caret goes there. With Shift the selection reaches there; a second press
    /// at once takes all.
    pub fn press(&mut self, canvas: &Canvas, text: &str, x: f32) {
        let now = crate::base::ticks();
        let twice = now.saturating_sub(self.pressed) < 400;
        self.pressed = now;
        if twice {
            return self.all();
        }
        self.caret = self.at(canvas, text, x);
        if !held(VK_SHIFT) {
            self.anchor = self.caret;
        }
        self.held = true;
    }

    /// The mouse moves while it is held: the selection follows it.
    pub fn pull(&mut self, canvas: &Canvas, text: &str, x: f32) {
        if self.held {
            self.caret = self.at(canvas, text, x);
        }
    }

    /// Draws the line into this room: the text or, while there is none, the hint; the selection behind it; the caret.
    /// A text longer than the room is moved so far that the caret is always seen.
    pub fn draw(&mut self, canvas: &Canvas, text: &str, hint: &str, r: Rect, font: Font, look: &Look) {
        self.font = Some(font);
        let middle = (r.t + r.b) / 2.;
        let Some((layout, whole)) = Some(text).filter(|t| !t.is_empty()).and_then(|t| canvas.typed(t, font, r.h())) else {
            self.moved = 0.;
            // The caret stands before the hint, not on its first letter.
            canvas.text(hint, rect(r.l + 4., r.t, r.r, r.b), font, look.faint);
            if !self.quiet {
                canvas.fill(rect(r.l - 1., middle - 9., r.l + 0.5, middle + 9.), look.accent, 0.);
            }
            return;
        };
        let units = |upto: usize| text.chars().take(upto).map(char::len_utf16).sum::<usize>() as u32;
        let (len, caret) = (text.chars().count(), self.caret(text));
        // Where the caret stands from the left end of the writing: before its letter, or behind the last one.
        let (mut x, mut y, mut m) = (0., 0., DWRITE_HIT_TEST_METRICS::default());
        _ = unsafe { layout.HitTestTextPosition(units(if caret == len { len - 1 } else { caret }), caret == len, &mut x, &mut y, &mut m) };
        // On the screen, where a mirrored window begins at the right.
        let room = canvas.flip(r);
        let over = (whole + 3. - room.w()).max(0.);
        let (home, least, most) = if canvas.mirrored() { (room.r - whole, 0., over) } else { (room.l, -over, 0.) };
        let mut left = home + self.moved.between(least, most);
        left -= (left + x - (room.r - 2.)).max(0.);
        left += (room.l - (left + x)).max(0.);
        self.moved = (left - home).between(least, most);
        self.left = home + self.moved;
        // A hair of room, for a caret at the very end.
        canvas.push(rect(r.l - 3., r.t, r.r + 3., r.b));
        let (from, to) = self.ends(text);
        if from != to {
            let mut parts = [DWRITE_HIT_TEST_METRICS::default(); 32];
            let mut count = 0;
            _ = unsafe { layout.HitTestTextRange(units(from), units(to) - units(from), 0., 0., Some(&mut parts), &mut count) };
            for p in parts.iter().take(count as usize) {
                canvas.fill(canvas.flip(rect(self.left + p.left, middle - 10., self.left + p.left + p.width, middle + 10.)), alpha(look.accent, 0.38), 3.);
            }
        }
        canvas.draw(&layout, dot(self.left, r.t), look.text);
        if !self.quiet {
            // Beside the writing at its ends, between two letters otherwise.
            let at = self.left + if x < 0.5 { -2. } else if x > whole - 0.5 { whole + 0.5 } else { x - 0.5 };
            canvas.fill(canvas.flip(rect(at, middle - 9., at + 1.5, middle + 9.)), look.accent, 0.);
        }
        canvas.pop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_sign_is_one_step() {
        // A note of two flags, a family, a hand with its colour and a letter.
        let t = "a🇸🇦🇦🇪👨‍👩‍👧👍🏽b";
        let mut stops = vec![t.chars().count()];
        while *stops.last().unwrap() > 0 {
            stops.push(Field::sign(t, *stops.last().unwrap(), false));
        }
        assert_eq!(stops, [13, 12, 10, 5, 3, 1, 0]);
        let mut on = vec![0];
        while *on.last().unwrap() < 13 {
            on.push(Field::sign(t, *on.last().unwrap(), true));
        }
        stops.reverse();
        assert_eq!(on, stops);
    }

    #[test]
    fn what_was_typed_can_be_taken_back() {
        let (mut f, mut t) = (Field::default(), String::from("a note"));
        f.end();
        for c in " ab".chars() {
            f.letter(&mut t, c as u32);
        }
        f.all();
        f.letter(&mut t, 'x' as u32);
        assert_eq!(t, "x");
        assert!(f.step_back(&mut t, false) && t == "a note ab");
        assert!(f.step_back(&mut t, false) && t == "a note ");
        assert!(f.step_back(&mut t, false) && t == "a note");
        assert!(!f.step_back(&mut t, false));
        assert!(f.step_back(&mut t, true) && f.step_back(&mut t, true) && t == "a note ab");
        f.end();
        f.letter(&mut t, 'c' as u32);
        assert!(!f.step_back(&mut t, true), "a new letter ends the way forward");
        // Set from outside: what was before belongs to another text.
        t = "other".into();
        assert!(!f.step_back(&mut t, false) && t == "other");
    }
}
