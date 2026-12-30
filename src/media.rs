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
    /// The program it comes from, by the name Windows knows it under.
    pub source: String,
}

pub enum Key {
    PlayPause,
    Next,
    Previous,
    /// To this place in the song, in thousandths of a second.
    Seek(u64),
}

/// The cover as pixels, at most `side` wide and high.
pub fn decode(bytes: &[u8], side: u32) -> Option<Picture> {
    unsafe {
        let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let stream = factory.CreateStream().ok()?;
        stream.InitializeFromMemory(bytes).ok()?;
        let decoder = factory.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?;
        // A file of signs holds the same one in several sizes: the largest is taken.
        let count = decoder.GetFrameCount().unwrap_or(1).clamp(1, 16);
        let size = |n: u32| decoder.GetFrame(n).ok().map_or(0, |f| {
            let (mut w, mut h) = (0, 0);
            _ = f.GetSize(&mut w, &mut h);
            w * h
        });
        let best = (0..count).max_by_key(|&n| size(n)).unwrap_or(0);
        let frame = decoder.GetFrame(best).ok()?;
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

/// A picture as pixels, made as large as needed to cover `wide` by `tall` (or, with `whole`, to fit inside it).
pub fn decode_fit(bytes: &[u8], wide: u32, tall: u32, whole: bool) -> Option<Picture> {
    unsafe {
        let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let stream = factory.CreateStream().ok()?;
        stream.InitializeFromMemory(bytes).ok()?;
        let frame = factory.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?.GetFrame(0).ok()?;
        let (mut w, mut h) = (0, 0);
        frame.GetSize(&mut w, &mut h).ok()?;
        if w == 0 || h == 0 || w > 30000 || h > 30000 {
            return None;
        }
        let (a, b) = (wide as f64 / w as f64, tall as f64 / h as f64);
        let part = if whole { a.min(b) } else { a.max(b) };
        let (w, h) = (((w as f64 * part).round() as u32).max(1), ((h as f64 * part).round() as u32).max(1));
        let scaler = factory.CreateBitmapScaler().ok()?;
        scaler.Initialize(&frame, w, h, WICBitmapInterpolationModeFant).ok()?;
        let converter = factory.CreateFormatConverter().ok()?;
        converter.Initialize(&scaler, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0., WICBitmapPaletteTypeCustom).ok()?;
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        converter.CopyPixels(std::ptr::null(), w * 4, &mut pixels).ok()?;
        Some(Picture { key: String::new(), width: w as i32, height: h as i32, pixels })
    }
}

/// How wide and high a picture is, without reading its pixels.
pub fn size_of_picture(bytes: &[u8]) -> Option<(u32, u32)> {
    unsafe {
        let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let stream = factory.CreateStream().ok()?;
        stream.InitializeFromMemory(bytes).ok()?;
        let frame = factory.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?.GetFrame(0).ok()?;
        let (mut w, mut h) = (0, 0);
        frame.GetSize(&mut w, &mut h).ok()?;
        Some((w, h))
    }
}

/// Writes a picture as a JPEG file.
pub fn save_jpeg(path: &str, p: &Picture) -> bool {
    let done = || -> windows::core::Result<()> {
        unsafe {
            let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let stream = factory.CreateStream()?;
            stream.InitializeFromFilename(&windows::core::HSTRING::from(path), 0x4000_0000)?; // to write
            let encoder = factory.CreateEncoder(&GUID_ContainerFormatJpeg, std::ptr::null())?;
            encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
            let mut frame = None;
            encoder.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
            let frame = frame.ok_or_else(windows::core::Error::empty)?;
            frame.Initialize(None)?;
            frame.SetSize(p.width as u32, p.height as u32)?;
            let mut format = GUID_WICPixelFormat24bppBGR;
            frame.SetPixelFormat(&mut format)?;
            let mut rows = Vec::with_capacity((p.width * p.height * 3) as usize);
            for pixel in p.pixels.chunks_exact(4) {
                rows.extend_from_slice(&pixel[..3]);
            }
            frame.WritePixels(p.height as u32, p.width as u32 * 3, &rows)?;
            frame.Commit()?;
            encoder.Commit()?;
            Ok(())
        }
    };
    done().is_ok()
}

/// Where in the song the player was (thousandths of a second), when that was (`ticks`), and whether it plays.
static PLACE: std::sync::Mutex<(u64, u64, bool)> = std::sync::Mutex::new((0, 0, false));

/// How long the song is, in thousandths of a second. 0: the player does not say.
static LENGTH: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub fn length() -> u64 {
    LENGTH.load(std::sync::atomic::Ordering::Relaxed)
}

/// Where in the song the player is now, in thousandths of a second.
pub fn place() -> u64 {
    let Ok(place) = PLACE.lock() else { return 0 };
    place.0 + if place.2 { ticks().saturating_sub(place.1) } else { 0 }
}

/// Waits for an answer of Windows, but never for ever: a player that does not answer must not stop the song for
/// all the others. Gives nothing when the time is up or the answer is an error.
macro_rules! wait {
    ($asked:expr, $most:expr) => {{
        match $asked {
            Ok(asked) => {
                let from = ticks();
                while asked.Status().is_ok_and(|s| s == windows::Foundation::AsyncStatus::Started) && ticks() - from < $most {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                if asked.Status().is_ok_and(|s| s == windows::Foundation::AsyncStatus::Completed) { asked.GetResults().ok() } else { None }
            }
            Err(_) => None,
        }
    }};
}

/// Why the last cover could not be read, for the report; empty when it was.
static WHY: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

fn cover(of: &GlobalSystemMediaTransportControlsSessionMediaProperties) -> Option<Picture> {
    let found = cover_of(of);
    if let Ok(mut why) = WHY.lock() {
        *why = match &found {
            Ok(_) => String::new(),
            Err(e) => e.to_string(),
        };
    }
    found.ok()
}

/// The first page of a PDF as a small picture, drawn by Windows itself. Nothing when the file cannot be read as one,
/// asks for a password, or takes too long.
pub fn page(path: &str, side: u32) -> Option<Picture> {
    use windows::Storage::Streams::InMemoryRandomAccessStream;
    let file = wait!(windows::Storage::StorageFile::GetFileFromPathAsync(&windows::core::HSTRING::from(path)), 2000)?;
    let whole = wait!(windows::Data::Pdf::PdfDocument::LoadFromFileAsync(&file), 4000)?;
    let first = whole.GetPage(0).ok()?;
    let stream = InMemoryRandomAccessStream::new().ok()?;
    wait!(first.RenderToStreamAsync(&stream), 4000)?;
    let size = stream.Size().ok()? as u32;
    if size == 0 || size > 32 << 20 {
        return None;
    }
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0).ok()?).ok()?;
    let got = wait!(reader.LoadAsync(size), 3000)?;
    let mut bytes = vec![0u8; got as usize];
    reader.ReadBytes(&mut bytes).ok()?;
    let mut picture = decode_fit(&bytes, side, side, true)?;
    picture.key = path.into();
    Some(picture)
}

/// Whether this player plays. While it says it is changing (between two songs, or seeking) or does not say, what
/// held before goes on holding.
fn plays(s: &GlobalSystemMediaTransportControlsSession, was: bool) -> bool {
    use GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status;
    match s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()) {
        Ok(Status::Playing) => true,
        Ok(Status::Changing) | Err(_) => was,
        Ok(_) => false,
    }
}

fn cover_of(of: &GlobalSystemMediaTransportControlsSessionMediaProperties) -> Result<Picture, &'static str> {
    let stream = wait!(of.Thumbnail().map_err(|_| "the player gives none")?.OpenReadAsync(), 3000).ok_or("it could not be opened in time")?;
    let size = stream.Size().map_err(|_| "its size is not told")? as u32;
    if size > 16 << 20 {
        return Err("it is too large");
    }
    // Some players do not tell the size before the reading began: then as much as comes is read.
    let most = if size == 0 { 4 << 20 } else { size };
    let from: windows::Storage::Streams::IInputStream = stream.GetInputStreamAt(0).or_else(|_| windows::core::Interface::cast(&stream)).map_err(|_| "it cannot be read from the start")?;
    let reader = DataReader::CreateDataReader(&from).map_err(|_| "no reader for it")?;
    if size == 0 {
        _ = reader.SetInputStreamOptions(windows::Storage::Streams::InputStreamOptions::Partial);
    }
    let got = wait!(reader.LoadAsync(most), 3000).ok_or("it was not read in time")?;
    if got == 0 {
        return Err("it is empty");
    }
    let mut bytes = vec![0u8; got as usize];
    reader.ReadBytes(&mut bytes).map_err(|_| "its bytes could not be taken")?;
    decode(&bytes, 192).ok_or("it is not a picture Windows can read")
}

/// Runs for as long as the program does. Answers with `song` and an `Option<Song>` whenever something changed, and
/// with `picture` and a `Picture` (empty: none) for each new song.
pub fn watch(window: Win, song: u32, picture: u32, keys: Receiver<Key>) {
    std::thread::spawn(move || {
        // Many threads may answer here: Windows' answers then never wait for this thread to look for messages.
        unsafe { _ = CoInitializeEx(None, COINIT_MULTITHREADED) };
        // Windows may not be ready for the question in the first moments, or not answer: asked again until it does.
        let manager = loop {
            match wait!(GlobalSystemMediaTransportControlsSessionManager::RequestAsync(), 5000) {
                Some(manager) => break manager,
                None => {
                    _ = std::fs::write(join(&crate::settings::folder(), "media.txt"), "players: Windows did not answer the question\r\n");
                    std::thread::sleep(std::time::Duration::from_secs(5));
                }
            }
        };
        let mut before: Option<Song> = None;
        let mut covered = String::new();
        let mut first = true;
        let (mut gap, mut bare) = (0, 0);
        let mut told = String::new();
        loop {
            // Which player is listened to: one that plays, else the one listened to before, else the one Windows names.
            // Windows' own choice jumps to any program that only opens a player, and the song would go away.
            let session = {
                let playing = |s: &GlobalSystemMediaTransportControlsSession| {
                    s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).is_ok_and(|p| p == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
                };
                let from = |s: &GlobalSystemMediaTransportControlsSession| s.SourceAppUserModelId().map_or(String::new(), |t| t.to_string_lossy());
                let all: Vec<GlobalSystemMediaTransportControlsSession> = manager.GetSessions().map(|l| l.into_iter().collect()).unwrap_or_default();
                let current = manager.GetCurrentSession().ok();
                let kept = before.as_ref().map(|b| b.source.clone()).unwrap_or_default();
                current.clone().filter(|s| playing(s))
                    .or_else(|| all.iter().find(|s| playing(s) && from(s) == kept).cloned())
                    .or_else(|| all.iter().find(|s| playing(s)).cloned())
                    .or_else(|| all.iter().find(|s| !kept.is_empty() && from(s) == kept).cloned())
                    .or(current)
            };
            match keys.recv_timeout(std::time::Duration::from_millis(700)) {
                Ok(key) => {
                    if let Some(s) = &session {
                        _ = match key {
                            Key::PlayPause => s.TryTogglePlayPauseAsync(),
                            Key::Next => s.TrySkipNextAsync(),
                            Key::Previous => s.TrySkipPreviousAsync(),
                            Key::Seek(at) => {
                                if let Ok(mut place) = PLACE.lock() {
                                    (place.0, place.1) = (at, ticks());
                                }
                                s.TryChangePlaybackPositionAsync(at as i64 * 10_000)
                            }
                        };
                    }
                    std::thread::sleep(std::time::Duration::from_millis(150));
                }
                Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) => {}
            }
            let about = session.as_ref().and_then(|s| wait!(s.TryGetMediaPropertiesAsync(), 1500));
            let now = session.as_ref().zip(about.as_ref()).and_then(|(s, a)| {
                let title = a.Title().map_or(String::new(), |t| t.to_string_lossy());
                let artist = a.Artist().map_or(String::new(), |t| t.to_string_lossy());
                let playing = plays(s, before.as_ref().is_none_or(|b| b.playing));
                let source = s.SourceAppUserModelId().map_or(String::new(), |t| t.to_string_lossy());
                // A song without a name goes by who it is by, or by its album.
                let title = if !title.is_empty() { title } else if !artist.is_empty() { artist.clone() } else { a.AlbumTitle().map_or(String::new(), |t| t.to_string_lossy()) };
                (!title.is_empty()).then(|| Song { artist: if artist == title { String::new() } else { artist }, title, playing, source })
            });
            // What Windows says about its players, for finding out why a song does not show: no names of songs.
            {
                let all: Vec<GlobalSystemMediaTransportControlsSession> = manager.GetSessions().map(|l| l.into_iter().collect()).unwrap_or_default();
                let mut said = format!("players {}\r\n", all.len());
                for s in &all {
                    let status = s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).map_or_else(|e| format!("error {:08X}", e.code().0), |p| p.0.to_string());
                    said += &format!("player {} status {}\r\n", s.SourceAppUserModelId().map_or(String::new(), |t| t.to_string_lossy()), status);
                }
                said += &format!("followed {}\r\n", session.as_ref().map_or("none".to_string(), |s| s.SourceAppUserModelId().map_or(String::new(), |t| t.to_string_lossy())));
                said += &match (&session, &about) {
                    (Some(_), None) => "its song: could not be read\r\n".into(),
                    (Some(_), Some(a)) => format!("its song: name of {} letters, by {} letters, cover {}\r\n", a.Title().map_or(0, |t| t.len()), a.Artist().map_or(0, |t| t.len()), if a.Thumbnail().is_ok() { "yes" } else { "no" }),
                    _ => "its song: none\r\n".into(),
                };
                said += &format!("shown {} as playing {}\r\n", now.is_some() as u8, now.as_ref().is_some_and(|s| s.playing) as u8);
                if let Ok(why) = WHY.lock()
                    && !why.is_empty()
                {
                    said += &format!("cover not shown: {why}\r\n");
                }
                if said != told {
                    _ = std::fs::write(join(&crate::settings::folder(), "media.txt"), &said);
                    told = said;
                }
            }
            // The player is there, but its song could not be read this time: what was shown stays. Whether it plays
            // is still followed, so that the sign never says paused over a song that is heard.
            if let (Some(s), None, Some(was)) = (&session, &about, &mut before) {
                let playing = plays(s, was.playing);
                if playing != was.playing {
                    was.playing = playing;
                    window.send(song, 0, Some(was.clone()));
                }
                continue;
            }
            // Where the player is in the song: what it said last, and the time that has passed since it said so.
            if let Some(line) = session.as_ref().and_then(|s| s.GetTimelineProperties().ok()) {
                LENGTH.store(line.EndTime().map_or(0, |p| p.duration).max(0) as u64 / 10_000, std::sync::atomic::Ordering::Relaxed);
                let said = line.Position().map_or(0, |p| p.duration).max(0) as u64 / 10_000;
                let when = line.LastUpdatedTime().map_or(0, |t| t.universal_time);
                let clock = unsafe { windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime() };
                let clock = (clock.dwHighDateTime as i64) << 32 | clock.dwLowDateTime as i64;
                let playing = now.as_ref().is_some_and(|s| s.playing);
                let since = if playing && when > 0 { ((clock - when).max(0) / 10_000) as u64 } else { 0 };
                if let Ok(mut place) = PLACE.lock() {
                    *place = (said + since.min(3_600_000), ticks(), playing);
                }
            }
            if let Some(s) = &now {
                crate::lyrics::song(&s.artist, &s.title);
            }
            // Between two songs many players say nothing for a moment, or close and open again: the song stays that long.
            if now.is_none() && before.is_some() && !first {
                gap += 1;
                if gap < 6 {
                    continue;
                }
            }
            gap = 0;
            // A cover that comes late is asked for again, for about ten seconds.
            if now.is_some() && now.as_ref().map(|s| (&s.title, &s.artist)) == before.as_ref().map(|s| (&s.title, &s.artist)) && bare > 0 {
                bare -= 1;
                if let Some(found) = about.as_ref().and_then(cover) {
                    bare = 0;
                    window.send(picture, 0, found);
                }
            }
            if now != before || first {
                first = false;
                // The song first: its cover may take a moment, and must never hold the name back.
                window.send(song, 0, now.clone());
                let name = now.as_ref().map_or(String::new(), |s| format!("{}\n{}", s.title, s.artist));
                if name != covered {
                    // Some programs give the cover a moment after the name.
                    let mut found = about.as_ref().and_then(cover);
                    if found.is_none() && now.is_some() {
                        std::thread::sleep(std::time::Duration::from_millis(400));
                        found = session.as_ref().and_then(|s| wait!(s.TryGetMediaPropertiesAsync(), 1500)).as_ref().and_then(cover);
                    }
                    bare = if found.is_none() && now.is_some() { 14 } else { 0 };
                    window.send(picture, 0, found.unwrap_or_default());
                    covered = name;
                }
                before = now;
            }
        }
    });
}
