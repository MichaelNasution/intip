use crate::platform::gfx::{decode_image_bytes_bgra, extract_dominant_color};
use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use windows::Foundation::TypedEventHandler;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession,
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use windows::Storage::Streams::DataReader;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    keybd_event, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, VK_MEDIA_NEXT_TRACK,
    VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK, VK_MEDIA_STOP,
};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

#[derive(Debug, Clone, Default)]
pub struct MediaSession {
    pub title: String,
    pub artist: String,
    pub source: String,
    pub is_playing: bool,
    pub position_sec: f64,
    pub duration_sec: f64,
    pub found: bool,
    pub thumbnail_bgra: Option<(u32, u32, Arc<Vec<u8>>)>,
    pub dominant_rgb: Option<(u8, u8, u8)>,
}

impl PartialEq for MediaSession {
    fn eq(&self, other: &Self) -> bool {
        self.title == other.title
            && self.artist == other.artist
            && self.source == other.source
            && self.is_playing == other.is_playing
            && (self.position_sec - other.position_sec).abs() < 0.8
            && (self.duration_sec - other.duration_sec).abs() < 0.8
            && self.found == other.found
            && self.dominant_rgb == other.dominant_rgb
    }
}

static MEDIA_CACHE: OnceLock<Mutex<MediaSession>> = OnceLock::new();
type ArtEntry = (Option<(u32, u32, Arc<Vec<u8>>)>, Option<(u8, u8, u8)>);
static ART_CACHE: OnceLock<Mutex<HashMap<String, ArtEntry>>> = OnceLock::new();

pub fn cached_media_session() -> MediaSession {
    MEDIA_CACHE
        .get_or_init(|| Mutex::new(MediaSession::default()))
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default()
}

pub fn refresh_media_session_bg<F: FnOnce(MediaSession) + Send + 'static>(on_done: F) {
    std::thread::spawn(move || {
        let sess = detect_active_media_session();
        if let Ok(mut guard) = MEDIA_CACHE.get_or_init(|| Mutex::new(MediaSession::default())).lock() {
            *guard = sess.clone();
        }
        on_done(sess);
    });
}

/// Starts a single WinRT SMTC event-driven watcher thread (`CurrentSessionChanged` +
/// per-session property/playback/timeline events) with 1s playback timeline updates.
/// Posts `msg_id` to `hwnd_raw` whenever media state changes.
pub fn start_media_watcher(hwnd_raw: isize, msg_id: u32) {
    std::thread::spawn(move || {
        unsafe {
            let _ = RoInitialize(RO_INIT_MULTITHREADED);
        }
        let wake = Arc::new((Mutex::new(true), Condvar::new()));
        let wake_cb = wake.clone();

        let mgr = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
            .ok()
            .and_then(|op| op.get().ok());

        if let Some(ref mgr) = mgr {
            let w = wake_cb.clone();
            let _ = mgr.CurrentSessionChanged(&TypedEventHandler::<
                GlobalSystemMediaTransportControlsSessionManager,
                windows::Media::Control::CurrentSessionChangedEventArgs,
            >::new(move |_, _| {
                if let Ok(mut dirty) = w.0.lock() {
                    *dirty = true;
                    w.1.notify_all();
                }
                Ok(())
            }));
        }

        let mut last_posted: Option<MediaSession> = None;
        let mut attached_id: String = String::new();

        loop {
            let sess = if let Some(ref mgr) = mgr {
                if let Ok(cur) = mgr.GetCurrentSession() {
                    let aumid = cur
                        .SourceAppUserModelId()
                        .map(|s| s.to_string())
                        .unwrap_or_default();
                    if aumid != attached_id {
                        attached_id = aumid;
                        attach_session_handlers(&cur, wake.clone());
                    }
                    read_session_snapshot(&cur)
                } else {
                    attached_id.clear();
                    None
                }
            } else {
                detect_active_media_session_inner()
            }
            .unwrap_or_default();

            if let Ok(mut guard) = MEDIA_CACHE.get_or_init(|| Mutex::new(MediaSession::default())).lock() {
                *guard = sess.clone();
            }

            if last_posted.as_ref() != Some(&sess) {
                last_posted = Some(sess.clone());
                unsafe {
                    let _ = PostMessageW(
                        HWND(hwnd_raw as *mut _),
                        msg_id,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
            }

            let wait_ms = if sess.is_playing {
                1000
            } else if sess.found {
                4000
            } else {
                15000
            };
            if let Ok(mut dirty) = wake.0.lock() {
                *dirty = false;
                let (guard, _) = wake
                    .1
                    .wait_timeout_while(
                        dirty,
                        std::time::Duration::from_millis(wait_ms),
                        |d| !*d,
                    )
                    .unwrap_or_else(|e| e.into_inner());
                drop(guard);
            }
        }
        #[allow(unreachable_code)]
        unsafe {
            RoUninitialize();
        }
    });
}

fn attach_session_handlers(
    cur: &GlobalSystemMediaTransportControlsSession,
    wake: Arc<(Mutex<bool>, Condvar)>,
) {
    let w1 = wake.clone();
    let _ = cur.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| {
        if let Ok(mut d) = w1.0.lock() {
            *d = true;
            w1.1.notify_all();
        }
        Ok(())
    }));
    let w2 = wake.clone();
    let _ = cur.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| {
        if let Ok(mut d) = w2.0.lock() {
            *d = true;
            w2.1.notify_all();
        }
        Ok(())
    }));
    let w3 = wake;
    let _ = cur.TimelinePropertiesChanged(&TypedEventHandler::new(move |_, _| {
        if let Ok(mut d) = w3.0.lock() {
            *d = true;
            w3.1.notify_all();
        }
        Ok(())
    }));
}

pub fn detect_active_media_session() -> MediaSession {
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }
    let res = detect_active_media_session_inner();
    unsafe {
        RoUninitialize();
    }
    res.unwrap_or_default()
}

fn detect_active_media_session_inner() -> Option<MediaSession> {
    let mgr = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .ok()?
        .get()
        .ok()?;
    let session = mgr.GetCurrentSession().ok()?;
    read_session_snapshot(&session)
}

fn read_session_snapshot(session: &GlobalSystemMediaTransportControlsSession) -> Option<MediaSession> {
    let props = session.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
    let title = props.Title().ok()?.to_string();
    let title = title.trim().to_string();
    if title.is_empty() {
        return None;
    }
    let artist = props
        .Artist()
        .ok()
        .map(|a| a.to_string())
        .filter(|a| !a.trim().is_empty())
        .unwrap_or_else(|| "Unknown Artist".into())
        .trim()
        .to_string();
    let playing = session
        .GetPlaybackInfo()
        .ok()
        .and_then(|info| info.PlaybackStatus().ok())
        .map(|st| st == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
        .unwrap_or(false);
    let (pos_sec, dur_sec) = session
        .GetTimelineProperties()
        .ok()
        .map(|tl| {
            let p = tl.Position().map(|t| t.Duration as f64 / 10_000_000.0).unwrap_or(0.0);
            let d = tl.EndTime().map(|t| t.Duration as f64 / 10_000_000.0).unwrap_or(0.0);
            (p.max(0.0), d.max(0.0))
        })
        .unwrap_or((0.0, 0.0));
    let raw_src = session
        .SourceAppUserModelId()
        .ok()
        .map(|s| s.to_string())
        .unwrap_or_default();
    let source = friendly_source_name(&raw_src);

    let cache_key = format!("{}|{}", artist.to_lowercase(), title.to_lowercase());
    let art_cache = ART_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let (thumbnail_bgra, dominant_rgb) = if let Some(cached) = art_cache.lock().ok().and_then(|g| g.get(&cache_key).cloned()) {
        cached
    } else {
        let decoded = read_thumbnail_bgra(&props);
        let entry: ArtEntry = match decoded {
            Some((w, h, pixels)) => {
                let dom = extract_dominant_color(&pixels);
                (Some((w, h, Arc::new(pixels))), Some(dom))
            }
            None => (None, None),
        };
        if let Ok(mut g) = art_cache.lock() {
            if g.len() > 24 {
                g.clear();
            }
            g.insert(cache_key, entry.clone());
        }
        entry
    };

    Some(MediaSession {
        title,
        artist,
        source,
        is_playing: playing,
        position_sec: pos_sec,
        duration_sec: dur_sec,
        found: true,
        thumbnail_bgra,
        dominant_rgb,
    })
}

fn read_thumbnail_bgra(
    props: &windows::Media::Control::GlobalSystemMediaTransportControlsSessionMediaProperties,
) -> Option<(u32, u32, Vec<u8>)> {
    let thumb_ref = props.Thumbnail().ok()?;
    let stream = thumb_ref.OpenReadAsync().ok()?.get().ok()?;
    let size = stream.Size().ok()? as u32;
    if size == 0 || size > 6 * 1024 * 1024 {
        return None;
    }
    let input = stream.GetInputStreamAt(0).ok()?;
    let reader = DataReader::CreateDataReader(&input).ok()?;
    let loaded = reader.LoadAsync(size).ok()?.get().ok()?;
    if loaded == 0 {
        return None;
    }
    let mut encoded = vec![0u8; loaded as usize];
    reader.ReadBytes(&mut encoded).ok()?;
    decode_image_bytes_bgra(&encoded).ok()
}

pub fn send_media_play_pause() {
    std::thread::spawn(|| {
        if !smtc_command(|s| s.TryTogglePlayPauseAsync().map(|op| op.get().is_ok()).unwrap_or(false)) {
            send_vk(VK_MEDIA_PLAY_PAUSE.0 as u8);
        }
    });
}

pub fn send_media_pause() {
    std::thread::spawn(|| {
        if !smtc_command(|s| s.TryPauseAsync().map(|op| op.get().is_ok()).unwrap_or(false)) {
            send_vk(VK_MEDIA_STOP.0 as u8);
        }
    });
}

pub fn send_media_next() {
    std::thread::spawn(|| {
        if !smtc_command(|s| s.TrySkipNextAsync().map(|op| op.get().is_ok()).unwrap_or(false)) {
            send_vk(VK_MEDIA_NEXT_TRACK.0 as u8);
        }
    });
}

pub fn send_media_prev() {
    std::thread::spawn(|| {
        if !smtc_command(|s| s.TrySkipPreviousAsync().map(|op| op.get().is_ok()).unwrap_or(false)) {
            send_vk(VK_MEDIA_PREV_TRACK.0 as u8);
        }
    });
}

pub fn media_seek(pos_sec: f64) {
    let ticks = (pos_sec.max(0.0) * 10_000_000.0).round() as i64;
    std::thread::spawn(move || {
        let _ = smtc_command(|s| {
            s.TryChangePlaybackPositionAsync(ticks)
                .map(|op| op.get().is_ok())
                .unwrap_or(false)
        });
    });
}

fn smtc_command<F>(f: F) -> bool
where
    F: FnOnce(&GlobalSystemMediaTransportControlsSession) -> bool,
{
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }
    let ok = (|| -> Option<bool> {
        let mgr = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
            .ok()?
            .get()
            .ok()?;
        let session = mgr.GetCurrentSession().ok()?;
        Some(f(&session))
    })()
    .unwrap_or(false);
    unsafe {
        RoUninitialize();
    }
    ok
}

fn send_vk(vk: u8) {
    unsafe {
        keybd_event(vk, 0, KEYEVENTF_EXTENDEDKEY, 0);
        keybd_event(vk, 0, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP, 0);
    }
}

fn friendly_source_name(aumid: &str) -> String {
    let low = aumid.to_lowercase();
    if low.contains("spotify") {
        "Spotify".into()
    } else if low.contains("chrome") {
        "Chrome".into()
    } else if low.contains("msedge") || low.contains("edge") {
        "Edge".into()
    } else if low.contains("firefox") {
        "Firefox".into()
    } else if low.contains("applemusic") || low.contains("itunes") {
        "Apple Music".into()
    } else if low.contains("vlc") {
        "VLC".into()
    } else if low.contains("zune") || low.contains("mediaplayer") {
        "Media Player".into()
    } else if low.is_empty() {
        "Media".into()
    } else {
        aumid
            .rsplit(['\\', '/', '.', '!'])
            .find(|s| !s.is_empty() && !s.eq_ignore_ascii_case("exe") && !s.eq_ignore_ascii_case("app"))
            .unwrap_or("Media")
            .to_string()
    }
}
