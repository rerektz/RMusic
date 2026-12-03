use std::sync::Arc;
use core_player::StreamPlayer;
#[cfg(desktop)]
use std::sync::Mutex;
#[cfg(desktop)]
use std::time::Duration;
#[cfg(desktop)]
use souvlaki::{MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig};
#[cfg(desktop)]
use tauri::Emitter;

#[derive(Default)]
pub struct OsMediaControls {
    #[cfg(desktop)]
    inner: Mutex<Option<MediaControls>>,
}

impl OsMediaControls {
    pub fn init(
        &self,
        #[cfg_attr(not(target_os = "windows"), allow(unused_variables))]
        hwnd: Option<*mut std::ffi::c_void>,
        #[cfg_attr(mobile, allow(unused_variables))]
        app_handle: tauri::AppHandle,
        #[cfg_attr(mobile, allow(unused_variables))]
        player: Arc<StreamPlayer>,
    ) {
        #[cfg(desktop)]
        {
            let config = PlatformConfig {
                dbus_name: "rmusic",
                display_name: "RMusic",
                hwnd,
            };
            let Ok(mut controls) = MediaControls::new(config) else {
                return;
            };
            let res = controls.attach(move |event: MediaControlEvent| {
                let p = Arc::clone(&player);
                let ah = app_handle.clone();
                match event {
                    MediaControlEvent::Toggle => {
                        tauri::async_runtime::spawn(async move {
                            let _ = p.toggle_play_pause().await;
                        });
                    }
                    MediaControlEvent::Play => {
                        tauri::async_runtime::spawn(async move {
                            if p.poll_state().await.is_some_and(|s| !s.is_playing) {
                                let _ = p.toggle_play_pause().await;
                            }
                        });
                    }
                    MediaControlEvent::Pause => {
                        tauri::async_runtime::spawn(async move {
                            if p.poll_state().await.is_some_and(|s| s.is_playing) {
                                let _ = p.toggle_play_pause().await;
                            }
                        });
                    }
                    MediaControlEvent::Next => {
                        let _ = ah.emit("tray://next", ());
                    }
                    MediaControlEvent::Previous => {
                        let _ = ah.emit("tray://prev", ());
                    }
                    MediaControlEvent::SetPosition(pos) => {
                        let secs = pos.0.as_secs_f32();
                        tauri::async_runtime::spawn(async move {
                            let _ = p.seek_to(secs).await;
                        });
                    }
                    _ => {}
                }
            });
            if let Err(e) = res {
                eprintln!("[media_controls] attach failed: {e}");
            }
            if let Ok(mut guard) = self.inner.lock() {
                *guard = Some(controls);
            }
        }
    }

    pub fn set_metadata(
        &self,
        #[cfg_attr(mobile, allow(unused_variables))] title: &str,
        #[cfg_attr(mobile, allow(unused_variables))] artist: &str,
        #[cfg_attr(mobile, allow(unused_variables))] album: Option<&str>,
        #[cfg_attr(mobile, allow(unused_variables))] cover_url: Option<&str>,
        #[cfg_attr(mobile, allow(unused_variables))] duration_secs: Option<f64>,
    ) {
        #[cfg(desktop)]
        if let Ok(mut guard) = self.inner.lock() {
            if let Some(controls) = guard.as_mut() {
                if let Err(e) = controls.set_metadata(MediaMetadata {
                    title: Some(title),
                    artist: Some(artist),
                    album,
                    cover_url,
                    duration: duration_secs.filter(|&d| d > 0.0).map(Duration::from_secs_f64),
                }) {
                    eprintln!("[media_controls] set_metadata failed: {e}");
                } else {
                    eprintln!("[media_controls] set_metadata OK title=\"{title}\"");
                }
            }
        }
    }

    pub fn set_playback(
        &self,
        #[cfg_attr(mobile, allow(unused_variables))] is_playing: bool,
        #[cfg_attr(mobile, allow(unused_variables))] position_secs: f32,
    ) {
        #[cfg(desktop)]
        if let Ok(mut guard) = self.inner.lock() {
            if let Some(controls) = guard.as_mut() {
                let pos = Some(MediaPosition(Duration::from_secs_f32(position_secs.max(0.0))));
                let playback = if is_playing {
                    MediaPlayback::Playing { progress: pos }
                } else {
                    MediaPlayback::Paused { progress: pos }
                };
                if let Err(e) = controls.set_playback(playback) {
                    eprintln!("[media_controls] set_playback failed: {e}");
                } else {
                    eprintln!("[media_controls] set_playback is_playing={is_playing} pos={position_secs:.1}");
                }
            }
        }
    }
}
