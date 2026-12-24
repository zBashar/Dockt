//! What is playing, from any program that tells Windows: its name, who it is by, its cover, and the keys to steer it.
use crate::base::*;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use windows::Media::Control::*;
use windows::Storage::Streams::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Song {
    pub title: String,
    pub artist: String,
    pub playing: bool,
}

pub enum Key {
    PlayPause,
    Next,
    Previous,
}

/// The cover as pixels, at most `side` wide and high.
fn decode(bytes: &[u8], side: u32) -> Option<Picture> {
    unsafe {
        let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let stream = factory.CreateStream().ok()?;
        stream.InitializeFromMemory(bytes).ok()?;
        let frame = factory.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?.GetFrame(0).ok()?;
        let (mut w, mut h) = (0, 0);
        frame.GetSize(&mut w, &mut h).ok()?;
        if w == 0 || h == 0 {
            return None;
        }
        let part = (side as f32 / w.max(h) as f32).min(1.);
        let (w, h) = (((w as f32 * part) as u32).max(1), ((h as f32 * part) as u32).max(1));
        let scaler = factory.CreateBitmapScaler().ok()?;
        scaler.Initialize(&frame, w, h, WICBitmapInterpolationModeFant).ok()?;
        let converter = factory.CreateFormatConverter().ok()?;
        converter.Initialize(&scaler, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0., WICBitmapPaletteTypeCustom).ok()?;
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        converter.CopyPixels(std::ptr::null(), w * 4, &mut pixels).ok()?;
        Some(Picture { key: String::new(), width: w as i32, height: h as i32, pixels })
    }
}

fn cover(of: &GlobalSystemMediaTransportControlsSessionMediaProperties) -> Option<Picture> {
    let stream = of.Thumbnail().ok()?.OpenReadAsync().ok()?.join().ok()?;
    let size = stream.Size().ok()? as u32;
    if size == 0 || size > 16 << 20 {
        return None;
    }
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0).ok()?).ok()?;
    reader.LoadAsync(size).ok()?.join().ok()?;
    let mut bytes = vec![0u8; size as usize];
    reader.ReadBytes(&mut bytes).ok()?;
    decode(&bytes, 192)
}

/// Runs for as long as the program does. Answers with `song` and an `Option<Song>` whenever something changed, and
/// with `picture` and a `Picture` (empty: none) for each new song.
pub fn watch(window: Win, song: u32, picture: u32, keys: Receiver<Key>) {
    std::thread::spawn(move || {
        let _com = Com::start();
        let Ok(manager) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync().and_then(|m| m.join()) else { return };
        let mut before: Option<Song> = None;
        let mut covered = String::new();
        let mut first = true;
        loop {
            let session = manager.GetCurrentSession().ok();
            match keys.recv_timeout(std::time::Duration::from_millis(700)) {
                Ok(key) => {
                    if let Some(s) = &session {
                        _ = match key {
                            Key::PlayPause => s.TryTogglePlayPauseAsync(),
                            Key::Next => s.TrySkipNextAsync(),
                            Key::Previous => s.TrySkipPreviousAsync(),
                        };
                    }
                    std::thread::sleep(std::time::Duration::from_millis(150));
                }
                Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) => {}
            }
            let about = session.as_ref().and_then(|s| s.TryGetMediaPropertiesAsync().ok()?.join().ok());
            let now = session.as_ref().zip(about.as_ref()).and_then(|(s, a)| {
                let title = a.Title().ok()?.to_string_lossy();
                let playing = s.GetPlaybackInfo().ok()?.PlaybackStatus().ok()? == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
                (!title.is_empty()).then(|| Song { title, artist: a.Artist().map_or(String::new(), |t| t.to_string_lossy()), playing })
            });
            if now != before || first {
                first = false;
                let name = now.as_ref().map_or(String::new(), |s| format!("{}\n{}", s.title, s.artist));
                if name != covered {
                    // Some programs give the cover a moment after the name.
                    let mut found = about.as_ref().and_then(cover);
                    if found.is_none() && now.is_some() {
                        std::thread::sleep(std::time::Duration::from_millis(400));
                        found = session.as_ref().and_then(|s| s.TryGetMediaPropertiesAsync().ok()?.join().ok()).as_ref().and_then(cover);
                    }
                    window.send(picture, 0, found.unwrap_or_default());
                    covered = name;
                }
                window.send(song, 0, now.clone());
                before = now;
            }
        }
    });
}
