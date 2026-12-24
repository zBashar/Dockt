//! The notifications of other programs, as Windows hands them to a program that the person has allowed to read them.
//! For now this only finds out whether Windows lets a plain program such as this one ask at all.
use crate::base::*;
use windows::UI::Notifications::Management::*;
use windows::UI::Notifications::NotificationKinds;

/// Writes into `notes.txt` how far the asking got.
pub fn try_out() {
    let _com = Com::start();
    let mut out = String::new();
    match UserNotificationListener::Current() {
        Err(e) => out += &format!("listener: {e}\r\n"),
        Ok(listener) => {
            out += &format!("status before: {:?}\r\n", listener.GetAccessStatus().map(|s| s.0));
            match listener.RequestAccessAsync().and_then(|a| a.join()) {
                Ok(status) => out += &format!("asked: {}\r\n", status.0),
                Err(e) => out += &format!("asking: {e}\r\n"),
            }
            match listener.GetNotificationsAsync(NotificationKinds::Toast).and_then(|a| a.join()) {
                Ok(list) => out += &format!("read: {:?}\r\n", list.Size()),
                Err(e) => out += &format!("reading: {e}\r\n"),
            }
        }
    }
    _ = std::fs::write(join(&crate::settings::folder(), "notes.txt"), out);
}
