use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

pub mod queue;
pub mod storage;
pub mod downloader;
pub mod dsp;
pub mod player;
pub mod extractor;

pub use storage::{AppSettings, CustomPlaylist, HistoryEntry, LibraryDatabase, OfflineTrackInfo, StorageManager};
pub use downloader::{DownloadManager, DownloadProgress};
pub use dsp::{DspSettings, DspFilterSource, FadeHandle};
pub use player::{Preloader, StreamPlayer, SeekableRead, BoxedAudioReader};
pub use queue::{PlayQueue, QueueEntry, RepeatMode};
pub use extractor::*;

pub fn resolve_app_data_dir() -> PathBuf {
    #[cfg(target_os = "android")]
    {
        if let Ok(env_dir) = std::env::var("RMUSIC_INTERNAL_DATA_DIR") {
            let p = PathBuf::from(env_dir).join("RMusic");
            if std::fs::create_dir_all(&p).is_ok() {
                return p;
            }
        }
        let candidates = [
            PathBuf::from("/data/user/0/com.rmusic.stream/files"),
            PathBuf::from("/data/data/com.rmusic.stream/files"),
            PathBuf::from("/storage/emulated/0/Android/data/com.rmusic.stream/files"),
            PathBuf::from("/sdcard/Android/data/com.rmusic.stream/files"),
        ];
        for base in candidates {
            if std::fs::create_dir_all(&base).is_ok() {
                let app_dir = base.join("RMusic");
                let probe = app_dir.join(".probe");
                if std::fs::create_dir_all(&app_dir).is_ok() && std::fs::write(&probe, b"1").is_ok() {
                    let _ = std::fs::remove_file(&probe);
                    return app_dir;
                }
            }
        }
        std::env::temp_dir().join("RMusic")
    }
    #[cfg(target_os = "ios")]
    {
        let base = std::env::var_os("HOME")
            .map(|h| PathBuf::from(h).join("Library").join("Application Support"))
            .unwrap_or_else(std::env::temp_dir);
        let app_dir = base.join("RMusic");
        let _ = std::fs::create_dir_all(&app_dir);
        app_dir
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        // 1. True Portable Mode: if a folder named "data" or file "portable" exists next to the executable
        if let Ok(exe_path) = std::env::current_exe() {
            if let Some(exe_dir) = exe_path.parent() {
                let portable_dir = exe_dir.join("data");
                let portable_flag = exe_dir.join("portable");
                if portable_dir.is_dir() || portable_flag.exists() {
                    let _ = std::fs::create_dir_all(&portable_dir);
                    return portable_dir;
                }
            }
        }

        if let Some(appdata) = std::env::var_os("APPDATA") {
            return PathBuf::from(appdata).join("RMusic");
        }
        if let Some(home) = std::env::var_os("HOME") {
            #[cfg(target_os = "macos")]
            return PathBuf::from(home).join("Library").join("Application Support").join("RMusic");
            #[cfg(not(target_os = "macos"))]
            return PathBuf::from(home).join(".local").join("share").join("RMusic");
        }
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|parent| parent.to_path_buf()))
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_default())
            .join("RMusic_Data")
    }
}


/// Minimum bytes buffered before playback starts (32KB for sub-80ms instant start).
pub const INITIAL_PREFETCH_BYTES: u64 = 32 * 1024;
/// Bytes pre-buffered for the next track in queue during the 15s end window (512KB).
pub const NEXT_TRACK_PREFETCH_BYTES: u64 = 512 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct YtSyncedPlaylist {
    pub id: String,
    pub name: String,
    pub tracks: Vec<TrackInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct YtAccountSyncResult {
    pub logged_in: bool,
    pub auth_method: String,
    #[serde(default)]
    pub auth_status: String,
    pub history: Vec<TrackInfo>,
    pub liked_tracks: Vec<TrackInfo>,
    pub playlists: Vec<YtSyncedPlaylist>,
    pub account_name: Option<String>,
    pub account_email: Option<String>,
    pub account_avatar: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpotifyTrackItem {
    pub title: String,
    pub artist: String,
    pub duration_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpotifyPlaylistInfo {
    pub id: String,
    pub title: String,
    pub cover_url: Option<String>,
    pub tracks: Vec<SpotifyTrackItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrackInfo {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub artist_id: Option<String>,
    pub album: Option<String>,
    pub album_id: Option<String>,
    pub duration_secs: u32,
    pub thumbnail_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtistInfo {
    pub id: String,
    pub name: String,
    pub avatar_url: String,
    pub subscriber_count: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlbumInfo {
    pub id: String,
    pub name: String,
    pub artist: String,
    pub artist_id: Option<String>,
    pub cover_url: String,
    pub year: Option<u16>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaylistInfo {
    pub id: String,
    pub name: String,
    pub author: Option<String>,
    pub thumbnail_url: String,
    pub track_count: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchAllResult {
    pub tracks: Vec<TrackInfo>,
    pub albums: Vec<AlbumInfo>,
    pub artists: Vec<ArtistInfo>,
    pub playlists: Vec<PlaylistInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HomeShelf {
    pub id: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub shelf_type: String, // "tracks" | "albums" | "playlists" | "artists"
    pub tracks: Vec<TrackInfo>,
    pub albums: Vec<AlbumInfo>,
    pub playlists: Vec<PlaylistInfo>,
    pub artists: Vec<ArtistInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HomeFeedData {
    pub shelves: Vec<HomeShelf>,
    pub tracks: Vec<TrackInfo>,
    pub albums: Vec<AlbumInfo>,
    pub playlists: Vec<PlaylistInfo>,
    pub artists: Vec<ArtistInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtistDetail {
    pub id: String,
    pub name: String,
    pub header_image_url: String,
    pub description: Option<String>,
    pub subscriber_count: Option<u64>,
    pub tracks: Vec<TrackInfo>,
    pub albums: Vec<AlbumInfo>,
    pub playlists: Vec<PlaylistInfo>,
    pub similar_artists: Vec<ArtistInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CollectionDetail {
    pub id: String,
    pub title: String,
    pub description: Option<String>,
    pub thumbnail_url: String,
    pub author: Option<String>,
    pub year: Option<u16>,
    pub tracks: Vec<TrackInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LyricLine {
    pub start_secs: f32,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrackLyrics {
    pub video_id: String,
    pub synced: bool,
    pub lines: Vec<LyricLine>,
    pub source_footer: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerStateUpdate {
    pub track_id: String,
    pub position_secs: f32,
    pub duration_secs: f32,
    pub is_playing: bool,
    pub is_buffering: bool,
    pub stream_itag: u32,
    pub prefetched_next_id: Option<String>,
    pub is_ended: bool,
    /// Machine-readable playback state so the UI stops guessing from booleans.
    #[serde(default)]
    pub player_state: PlayerPhase,
    /// Set only when playback hit a terminal or recoverable error this tick.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_error: Option<String>,
}

/// Honest, single source-of-truth playback phase. UI should render from this,
/// not infer from `is_playing`+`is_buffering`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PlayerPhase {
    #[default]
    Idle,
    Resolving,
    Buffering,
    Playing,
    Paused,
    Seeking,
    Recovering,
    Ended,
    #[allow(dead_code)]
    Error,
    Stopped,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResolvedStream {
    pub video_id: String,
    pub url: String,
    pub itag: u32,
    pub mime_hint: String,
    pub bitrate: u32,
    pub content_length: Option<u64>,
    pub expires_at: u64,
    pub duration_secs: u32,
    pub title: String,
    pub artist: String,
    pub thumbnail_url: String,
    #[serde(default)]
    pub is_local: bool,
    #[serde(default)]
    pub canvas_url: Option<String>,
}

impl ResolvedStream {
    pub fn is_expired(&self) -> bool {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        now + 60 >= self.expires_at
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioDeviceInfo {
    pub name: String,
    pub is_default: bool,
}
