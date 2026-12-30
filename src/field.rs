//! A line of text one types into, as every window of this program has it: a caret that can stand anywhere, a
//! selection made with the mouse or with Shift, Ctrl+A, and cut, copy and paste. The text itself stays with the
//! window; this keeps only where the caret is and where the selection began, counted in letters.
use crate::look::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

#[derive(Default)]
pub struct Field {
    /// Where the caret is, and where the selection began. Past the end means at the end.
    caret: usize,
    anchor: usize,
    /// The mouse is held down in the line.
    pub held: bool,
    /// When the mouse last went down in it, to tell a second press that comes at once.
    pressed: u64,
    /// Where the text begins on the canvas, and with which letters, as it was drawn last.
    left: f32,
    font: Option<Font>,
}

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

/// The text on the clipboard, on one line.
pub fn pasted() -> String {
    unsafe {
        if OpenClipboard(None).is_err() {
            return String::new();
        }
        let mut text = String::new();
        if let Ok(handle) = GetClipboardData(13) {
            let memory = HGLOBAL(handle.0);
            let from = GlobalLock(memory) as *const u16;
            if !from.is_null() {
                let mut len = 0;
                while *from.add(len) != 0 && len < 4096 {
                    len += 1;
                }
                text = String::from_utf16_lossy(std::slice::from_raw_parts(from, len));
                _ = GlobalUnlock(memory);
            }
        }
        _ = CloseClipboard();
        text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>().trim().to_string()
    }
}

impl Field {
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
        text.replace_range(Self::byte(text, from)..Self::byte(text, to), what);
        self.caret = from + what.chars().count();
        self.anchor = self.caret;
    }

    /// A letter was typed. False: it was not a letter.
    pub fn letter(&mut self, text: &mut String, code: u32) -> bool {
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
            while at < letters.len() && letters[at] == ' ' { at += 1 }
            while at < letters.len() && letters[at] != ' ' { at += 1 }
        } else {
            while at > 0 && letters[at - 1] == ' ' { at -= 1 }
            while at > 0 && letters[at - 1] != ' ' { at -= 1 }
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
        match key {
            VK_LEFT if !shift && from != to => go(self, from),
            VK_RIGHT if !shift && from != to => go(self, to),
            VK_LEFT => go(self, if ctrl { Self::word(text, caret, false) } else { caret.saturating_sub(1) }),
            VK_RIGHT => go(self, if ctrl { Self::word(text, caret, true) } else { (caret + 1).min(len) }),
            VK_HOME => go(self, 0),
            VK_END => go(self, len),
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
                let what = pasted();
                if what.is_empty() {
                    return Did::Nothing;
                }
                self.put(text, &what);
                Did::Changed
            }
            VK_BACK | VK_DELETE if len == 0 => Did::Nothing,
            VK_BACK | VK_DELETE if from != to => {
                self.put(text, "");
                Did::Changed
            }
            VK_BACK => {
                (self.anchor, self.caret) = (if ctrl { Self::word(text, caret, false) } else { caret.saturating_sub(1) }, caret);
                self.put(text, "");
                Did::Changed
            }
            VK_DELETE => {
                (self.anchor, self.caret) = (caret, if ctrl { Self::word(text, caret, true) } else { (caret + 1).min(len) });
                self.put(text, "");
                Did::Changed
            }
            _ => Did::Nothing,
        }
    }

    /// In a mirrored window a text without Arabic letters is still written from left to right, against the window's
    /// own direction: its letters are then counted from its other end.
    fn turned(canvas: &Canvas, text: &str) -> bool {
        canvas.mirrored() && !text.chars().any(|c| matches!(c, '\u{0590}'..='\u{08FF}' | '\u{FB1D}'..='\u{FEFC}'))
    }

    /// Which letter stands at this place across the canvas, by where the line was drawn last.
    fn at(&self, canvas: &Canvas, text: &str, x: f32) -> usize {
        let Some(font) = self.font else { return usize::MAX };
        let x = if Self::turned(canvas, text) { self.left + canvas.measure(text, font) - (x - self.left) } else { x };
        let mut before = 0.;
        for (n, (byte, c)) in text.char_indices().enumerate() {
            let upto = canvas.measure(&text[..byte + c.len_utf8()], font);
            if x - self.left < (before + upto) / 2. {
                return n;
            }
            before = upto;
        }
        usize::MAX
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
    pub fn draw(&mut self, canvas: &Canvas, text: &str, hint: &str, r: Rect, font: Font, look: &Look) {
        (self.left, self.font) = (r.l, Some(font));
        let (from, to) = self.ends(text);
        let len = text.chars().count();
        let (turned, whole) = (Self::turned(canvas, text), canvas.measure(text, font));
        let wide = |upto: usize| {
            let w = if upto == 0 { 0. } else { canvas.measure(&text[..Self::byte(text, upto)], font) };
            (if turned { whole - w } else { w }).min(r.w())
        };
        let middle = (r.t + r.b) / 2.;
        if from != to {
            canvas.fill(rect(r.l + wide(from).min(wide(to)), middle - 10., r.l + wide(from).max(wide(to)) + 1., middle + 10.), alpha(look.accent, 0.38), 3.);
        }
        if text.is_empty() {
            // The caret stands before the hint, not on its first letter.
            canvas.text(hint, rect(r.l + 4., r.t, r.r, r.b), font, look.faint);
        } else {
            canvas.text(text, r, font, look.text);
        }
        let caret = r.l + wide(self.caret.min(len)) + if self.caret.min(len) == 0 && !turned { -1. } else { 1. };
        canvas.fill(rect(caret, middle - 9., caret + 1.5, middle + 9.), look.accent, 0.);
    }
}
