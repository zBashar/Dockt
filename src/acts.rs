//! What a click on an app of the dock does. Each kind of click has its own choice.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    Nothing,
    /// Opens it, brings its window forward, or puts it away when it is in front.
    Switch,
    New,
    Admin,
    Forward,
    Minimize,
    /// The small pictures of its windows.
    Previews,
    Close,
    CloseAll,
    Menu,
}

/// The word in the settings file, and what people read.
pub const ACTS: [(Act, &str, &str); 10] = [
    (Act::Switch, "switch", "Open or minimize"),
    (Act::Forward, "forward", "Bring to front"),
    (Act::New, "new", "New window"),
    (Act::Admin, "admin", "Run as administrator"),
    (Act::Previews, "previews", "Show its windows"),
    (Act::Minimize, "minimize", "Minimize"),
    (Act::Close, "close", "Close window"),
    (Act::CloseAll, "close-all", "Close all windows"),
    (Act::Menu, "menu", "Open menu"),
    (Act::Nothing, "nothing", "Do nothing"),
];

/// What a click really does for an app with this many windows: one that is not open has nothing to bring forward, so
/// it is opened; closing and putting away do nothing then.
pub fn now(act: Act, windows: usize) -> Act {
    match act {
        Act::Switch | Act::Forward | Act::Previews if windows == 0 => Act::New,
        Act::Minimize | Act::Close | Act::CloseAll if windows == 0 => Act::Nothing,
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_has_its_word_and_its_arabic() {
        for (n, a) in ACTS.iter().enumerate() {
            assert!(!ACTS[..n].iter().any(|o| o.0 == a.0 || o.1 == a.1));
            assert!(crate::words::knows(a.2), "no Arabic: {}", a.2);
        }
    }

    #[test]
    fn an_app_without_windows_opens() {
        assert_eq!(now(Act::Switch, 0), Act::New);
        assert_eq!(now(Act::Close, 0), Act::Nothing);
        assert_eq!(now(Act::Switch, 2), Act::Switch);
    }
}
