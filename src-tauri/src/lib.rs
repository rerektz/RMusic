use std::sync::Arc;
use std::time::Duration;
use core_player::{
    AppSettings, ArtistDetail, CollectionDetail, CustomPlaylist, DownloadProgress,
    HistoryEntry, LibraryDatabase, OfflineTrackInfo, PlayerPhase, ResolvedStream,
    SearchAllResult, StreamPlayer, TrackInfo, TrackLyrics, YtAccountSyncResult,
    HomeFeedData, SpotifyPlaylistInfo, AudioDeviceInfo, DspSettings,
};
use serde::{Deserialize, Serialize};
use tauri::{Emitter, State};

mod media_controls;

pub struct AppState {
    pub player: Arc<StreamPlayer>,
    pub media_controls: Arc<media_controls::OsMediaControls>,
}

// Cap jaringan YouTube: koneksi mati atau hang tidak boleh menggantung UI selamanya.
async fn cap<T, E: std::fmt::Display, F: std::future::Future<Output = Result<T, E>>>(secs: u64, fut: F) -> Result<T, String> {
    match tokio::time::timeout(Duration::from_secs(secs), fut).await {
        Ok(Ok(v)) => Ok(v),
        Ok(Err(e)) => Err(e.to_string()),
        Err(_) => Err(format!("Operasi timeout: batas {secs} detik terlampaui. Periksa koneksi internet lalu coba lagi.")),
    }
}

#[tauri::command]
async fn search_tracks(
    query: String,
    state: State<'_, AppState>,
) -> Result<Vec<TrackInfo>, String> {
    cap(30, state.player.extractor().search_music(&query)).await
}

#[tauri::command]
async fn search_all(
    query: String,
    state: State<'_, AppState>,
) -> Result<SearchAllResult, String> {
    cap(30, state.player.extractor().search_all(&query)).await
}

#[tauri::command]
async fn search_suggestions(
    query: String,
    state: State<'_, AppState>,
) -> Result<Vec<String>, String> {
    cap(15, state.player.extractor().search_suggestions(&query)).await
}

#[tauri::command]
async fn get_home_feed(
    recent_artists: Option<Vec<String>>,
    region: Option<String>,
    state: State<'_, AppState>,
) -> Result<HomeFeedData, String> {
    let reg = match region {
        Some(r) => Some(r),
        None => Some(state.player.storage().get_settings().await.music_region),
    };
    cap(30, state.player.extractor().get_home_feed(recent_artists.unwrap_or_default(), reg)).await
}

#[tauri::command]
async fn get_category_feed(
    category: String,
    recent_artists: Option<Vec<String>>,
    region: Option<String>,
    state: State<'_, AppState>,
) -> Result<HomeFeedData, String> {
    let reg = match region {
        Some(r) => Some(r),
        None => Some(state.player.storage().get_settings().await.music_region),
    };
    cap(30, state.player.extractor().get_category_feed(&category, recent_artists.unwrap_or_default(), reg)).await
}

#[tauri::command]
async fn get_artist_details(
    artist_id_or_name: String,
    state: State<'_, AppState>,
) -> Result<ArtistDetail, String> {
    cap(30, state.player.extractor().get_artist_details(&artist_id_or_name)).await
}

#[tauri::command]
async fn get_album_or_playlist(
    id: String,
    collection_type: String,
    state: State<'_, AppState>,
) -> Result<CollectionDetail, String> {
    cap(30, state.player.extractor().get_album_or_playlist(&id, &collection_type)).await
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadedTrackInfo {
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub filename: String,
    pub path: String,
    pub size_bytes: u64,
    pub album: Option<String>,
    pub duration_secs: u64,
    pub local_cover_path: Option<String>,
    pub cover_data_url: Option<String>,
}

fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(((input.len() + 2) / 3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3F) as usize] as char);
        out.push(if chunk.len() > 1 { TABLE[((n >> 6) & 0x3F) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[(n & 0x3F) as usize] as char } else { '=' });
    }
    out
}

fn read_cover_data_url(path: &std::path::Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if meta.len() == 0 || meta.len() > 512 * 1024 {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    let mime = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        "image/png"
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        "image/webp"
    } else {
        "image/jpeg"
    };
    Some(format!("data:{mime};base64,{}", encode_base64(&bytes)))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemHealthInfo {
    pub latency_ms: u64,
    pub cache_size_mb: f32,
    pub downloads_count: usize,
    pub downloads_size_mb: f32,
    pub botguard_ok: bool,
}

fn resolve_download_dir() -> std::path::PathBuf {
    #[cfg(target_os = "android")]
    {
        let media_path = std::path::PathBuf::from("/storage/emulated/0/Android/media/com.rmusic.stream/RMusic");
        if std::fs::create_dir_all(&media_path).is_ok() {
            return media_path;
        }
        let base = std::path::PathBuf::from("/data/data/com.rmusic.stream/files");
        if std::fs::create_dir_all(&base).is_ok() {
            return base.join("RMusic_Downloads");
        }
        std::env::temp_dir().join("RMusic_Downloads")
    }
    #[cfg(target_os = "ios")]
    {
        return std::env::var_os("HOME")
            .map(|h| std::path::PathBuf::from(h).join("Documents").join("RMusic_Downloads"))
            .unwrap_or_else(|| std::env::temp_dir().join("RMusic_Downloads"));
    }
    #[cfg(target_os = "macos")]
    {
        return std::env::var_os("HOME")
            .map(|h| std::path::PathBuf::from(h).join("Music").join("RMusic"))
            .unwrap_or_else(|| std::env::temp_dir().join("RMusic_Downloads"));
    }
    #[cfg(not(any(target_os = "android", target_os = "ios", target_os = "macos")))]
    {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|parent| parent.to_path_buf()))
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_default())
            .join("RMusic_Downloads")
    }
}

fn calc_dir_size(path: &std::path::Path) -> u64 {
    let mut total = 0;
    if let Ok(entries) = std::fs::read_dir(path) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file() {
                total += std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
            } else if p.is_dir() {
                total += calc_dir_size(&p);
            }
        }
    }
    total
}

#[tauri::command]
async fn get_download_dir(state: State<'_, AppState>) -> Result<String, String> {
    let dir = state.player.downloader().get_effective_audio_dir().await;
    let _ = std::fs::create_dir_all(&dir);
    Ok(dir.to_string_lossy().to_string())
}

#[tauri::command]
async fn open_download_dir(state: State<'_, AppState>) -> Result<(), String> {
    let dir = state.player.downloader().get_effective_audio_dir().await;
    let _ = std::fs::create_dir_all(&dir);
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("explorer").arg(&dir).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(&dir).spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let _ = std::process::Command::new("xdg-open").arg(&dir).spawn();
    }
    Ok(())
}

#[tauri::command]
async fn list_downloaded_tracks(state: State<'_, AppState>) -> Result<Vec<DownloadedTrackInfo>, String> {
    let covers_dir = state.player.downloader().covers_dir().clone();
    let offline = state.player.storage().get_offline_tracks().await;
    tokio::task::spawn_blocking(move || {
    let mut tracks = Vec::new();
    let stale_part_limit = std::time::SystemTime::now()
        .checked_sub(std::time::Duration::from_secs(24 * 60 * 60));
    let mut seen_ids = std::collections::HashSet::new();

    // 1. Retrieve all downloaded tracks recorded in storage
    for ot in offline {
        if !ot.video_id.is_empty() {
            seen_ids.insert(ot.video_id.clone());
        }
        let audio_path = std::path::Path::new(&ot.local_audio_path);
        if !audio_path.is_file() {
            continue;
        }
        let safe_id = core_player::downloader::sanitize_video_id(&ot.video_id);
        let cover_path = ot
            .local_cover_path
            .as_deref()
            .map(std::path::PathBuf::from)
            .filter(|p| p.is_file())
            .or_else(|| {
                let p = covers_dir.join(format!("{safe_id}.jpg"));
                p.is_file().then_some(p)
            })
            .or_else(|| {
                let p = audio_path.with_extension("jpg");
                p.is_file().then_some(p)
            })
            // Cover sidecar baru (bukan .jpg agar tidak terindeks galeri Android).
            .or_else(|| {
                let p = audio_path.with_extension("cover");
                p.is_file().then_some(p)
            });
        let cover_data_url = cover_path.as_deref().and_then(read_cover_data_url);
        tracks.push(DownloadedTrackInfo {
            video_id: ot.video_id,
            title: ot.title,
            artist: ot.artist,
            filename: audio_path
                .file_name()
                .and_then(|f| f.to_str())
                .unwrap_or_default()
                .to_string(),
            path: ot.local_audio_path,
            size_bytes: ot.file_size_bytes,
            album: ot.album,
            duration_secs: ot.duration_secs,
            local_cover_path: cover_path.map(|p| p.to_string_lossy().to_string()),
            cover_data_url,
        });
    }

    // 2. Also check resolve_download_dir() for any manual or legacy files
    let dir = resolve_download_dir();
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("part")) {
                let old = stale_part_limit.is_some_and(|limit| {
                    entry
                        .metadata()
                        .and_then(|metadata| metadata.modified())
                        .map(|modified| modified < limit)
                        .unwrap_or(false)
                });
                if old {
                    let _ = std::fs::remove_file(&path);
                }
                continue;
            }
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or_default().to_lowercase();
            if path.is_file() && (ext == "flac" || ext == "wav" || ext == "m4a" || ext == "opus" || ext == "mp3" || ext == "ogg") {
                let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
                let size_bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                let (video_id, title, artist) = if let (Some(start), Some(end)) = (stem.rfind('['), stem.rfind(']')) {
                    if start < end {
                        let id = stem[start + 1..end].to_string();
                        let rest = stem[..start].trim();
                        let (a, t) = rest.split_once(" - ").unwrap_or(("Unknown Artist", rest));
                        (id, t.trim().to_string(), a.trim().to_string())
                    } else {
                        (String::new(), stem.to_string(), "Unknown".to_string())
                    }
                } else {
                    let (a, t) = stem.split_once(" - ").unwrap_or(("Unknown Artist", stem));
                    (String::new(), t.trim().to_string(), a.trim().to_string())
                };

                if video_id.is_empty() || !seen_ids.contains(&video_id) {
                    let cover_path = {
                        let p = path.with_extension("cover");
                        if p.is_file() {
                            Some(p)
                        } else {
                            let p = path.with_extension("jpg");
                            if p.is_file() {
                                Some(p)
                            } else if !video_id.is_empty() {
                                let safe_id = core_player::downloader::sanitize_video_id(&video_id);
                                let p2 = covers_dir.join(format!("{safe_id}.jpg"));
                                p2.is_file().then_some(p2)
                            } else {
                                None
                            }
                        }
                    };
                    let cover_data_url = cover_path.as_deref().and_then(read_cover_data_url);
                    tracks.push(DownloadedTrackInfo {
                        video_id,
                        title,
                        artist,
                        filename: path.file_name().and_then(|f| f.to_str()).unwrap_or_default().to_string(),
                        path: path.to_string_lossy().to_string(),
                        size_bytes,
                        album: None,
                        duration_secs: 0,
                        local_cover_path: cover_path.map(|p| p.to_string_lossy().to_string()),
                        cover_data_url,
                    });
                }
            }
        }
    }
    tracks
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn clear_cache() -> Result<(), String> {
    tokio::task::spawn_blocking(|| {
        let temp_cache = std::env::temp_dir().join("rmusic_stream_cache");
        let _ = std::fs::remove_dir_all(&temp_cache);
        let _ = std::fs::create_dir_all(&temp_cache);
        let app_cache = core_player::resolve_app_data_dir().join("stream_cache");
        let _ = std::fs::remove_dir_all(&app_cache);
        let _ = std::fs::create_dir_all(&app_cache);
    })
    .await
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
async fn window_minimize(#[allow(unused_variables)] window: tauri::Window) -> Result<(), String> {
    #[cfg(desktop)]
    {
        window.minimize().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
async fn window_maximize(#[allow(unused_variables)] window: tauri::Window) -> Result<(), String> {
    #[cfg(desktop)]
    {
        if window.is_maximized().unwrap_or(false) {
            window.unmaximize().map_err(|e| e.to_string())?;
        } else {
            window.maximize().map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[tauri::command]
async fn window_close(#[allow(unused_variables)] window: tauri::Window) -> Result<(), String> {
    #[cfg(desktop)]
    {
        // On desktop, hide window to system tray so audio keeps playing in background
        if let Err(_) = window.hide() {
            let _ = window.close();
        }
    }
    Ok(())
}

#[tauri::command]
async fn get_library_data(state: State<'_, AppState>) -> Result<LibraryDatabase, String> {
    Ok(state.player.storage().get_db().await)
}

#[tauri::command]
async fn toggle_like_track(track: TrackInfo, state: State<'_, AppState>) -> Result<bool, String> {
    Ok(state.player.storage().toggle_like_track(track).await)
}

#[tauri::command]
async fn get_liked_tracks(state: State<'_, AppState>) -> Result<Vec<TrackInfo>, String> {
    Ok(state.player.storage().get_liked_tracks().await)
}

#[tauri::command]
async fn create_playlist(
    name: String,
    description: String,
    cover_url: Option<String>,
    state: State<'_, AppState>,
) -> Result<CustomPlaylist, String> {
    Ok(state.player.storage().create_playlist(name, description, cover_url).await)
}

#[tauri::command]
async fn rename_playlist(
    playlist_id: String,
    name: String,
    description: Option<String>,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    Ok(state.player.storage().rename_playlist(&playlist_id, name, description).await)
}

#[tauri::command]
async fn delete_playlist(playlist_id: String, state: State<'_, AppState>) -> Result<bool, String> {
    Ok(state.player.storage().delete_playlist(&playlist_id).await)
}

#[tauri::command]
async fn add_to_playlist(
    playlist_id: String,
    track: TrackInfo,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    Ok(state.player.storage().add_track_to_playlist(&playlist_id, track).await)
}

#[tauri::command]
async fn remove_from_playlist(
    playlist_id: String,
    video_id: String,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    Ok(state.player.storage().remove_track_from_playlist(&playlist_id, &video_id).await)
}

#[tauri::command]
async fn record_play_history(track: TrackInfo, state: State<'_, AppState>) -> Result<(), String> {
    state.player.storage().record_play_history(track).await;
    Ok(())
}

#[tauri::command]
async fn get_play_history(state: State<'_, AppState>) -> Result<Vec<HistoryEntry>, String> {
    Ok(state.player.storage().get_play_history().await)
}

#[tauri::command]
async fn get_app_settings(state: State<'_, AppState>) -> Result<AppSettings, String> {
    Ok(state.player.storage().get_settings().await)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageLocation {
    pub label: String,
    pub path: String,
    pub is_removable: bool,
    pub is_writable: bool,
}

fn check_dir_writable(dir: &std::path::Path) -> bool {
    if std::fs::create_dir_all(dir).is_err() {
        return false;
    }
    let test_file = dir.join(".rmusic_test");
    let ok = std::fs::write(&test_file, b"1").is_ok();
    let _ = std::fs::remove_file(&test_file);
    ok
}

fn resolve_writable_storage_path(raw: &str) -> Result<std::path::PathBuf, String> {
    let trimmed = raw.trim();
    let direct = std::path::PathBuf::from(trimmed);
    if check_dir_writable(&direct) {
        return Ok(direct);
    }

    #[cfg(target_os = "android")]
    {
        // On Android 10-15 (Scoped Storage), root SD card paths like /storage/1234-5678 or /storage/1234-5678/Music
        // are read-only outside app-specific Android/media or Android/data directories. Automatically map them!
        let normalized = trimmed.replace('\\', "/");
        if let Some(rest) = normalized.strip_prefix("/storage/") {
            let vol = rest.split('/').next().unwrap_or("");
            if !vol.is_empty() && vol != "self" {
                let candidates = if vol == "emulated" {
                    vec![
                        "/storage/emulated/0/Android/media/com.rmusic.stream/RMusic".to_string(),
                        "/storage/emulated/0/Android/data/com.rmusic.stream/files/Music".to_string(),
                    ]
                } else {
                    vec![
                        format!("/storage/{vol}/Android/media/com.rmusic.stream/RMusic"),
                        format!("/storage/{vol}/Android/data/com.rmusic.stream/files/Music"),
                    ]
                };
                for c in candidates {
                    let cp = std::path::PathBuf::from(&c);
                    if check_dir_writable(&cp) {
                        return Ok(cp);
                    }
                }
            }
        }
    }

    std::fs::create_dir_all(&direct).map_err(|e| format!("Gagal membuat folder: {e}"))?;
    let test_file = direct.join(".rmusic_write_test");
    std::fs::write(&test_file, b"ok").map_err(|e| format!("Tidak ada izin tulis di folder ini: {e}"))?;
    let _ = std::fs::remove_file(&test_file);
    Ok(direct)
}

#[tauri::command]
async fn detect_storage_volumes() -> Result<Vec<StorageLocation>, String> {
    let mut locations: Vec<StorageLocation> = Vec::new();
    #[cfg(target_os = "android")]
    {
        // 1. Clean Internal Storage volume (Media directory accessible by file managers)
        let internal_path = "/storage/emulated/0/Android/media/com.rmusic.stream/RMusic".to_string();
        let _ = std::fs::create_dir_all(&internal_path);
        locations.push(StorageLocation {
            label: "Internal Storage".to_string(),
            path: internal_path,
            is_removable: false,
            is_writable: true,
        });

        // 2. Discover ALL Removable SD Cards / External Volumes (Auto-detect, preferring Android/media)
        let mut removable_by_vol: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new();

        // Check RMUSIC_STORAGE_DIRS populated by Android Context (getExternalMediaDirs / getExternalFilesDirs)
        if let Ok(env_dirs) = std::env::var("RMUSIC_STORAGE_DIRS") {
            for d in env_dirs.split('|').map(|s| s.trim()).filter(|s| !s.is_empty()) {
                let is_rem = !d.starts_with("/storage/emulated") && !d.starts_with("/sdcard");
                if is_rem && check_dir_writable(std::path::Path::new(d)) {
                    let vol_id = d
                        .strip_prefix("/storage/")
                        .and_then(|r| r.split('/').next())
                        .filter(|v| !v.is_empty())
                        .unwrap_or("SD")
                        .to_string();
                    let replace = match removable_by_vol.get(&vol_id) {
                        None => true,
                        Some(existing) => !existing.contains("/Android/media/") && d.contains("/Android/media/"),
                    };
                    if replace {
                        removable_by_vol.insert(vol_id, d.to_string());
                    }
                }
            }
        }

        // Fallback: scan /storage entries for any removable volume not yet discovered
        if let Ok(entries) = std::fs::read_dir("/storage") {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name != "emulated" && name != "self" && !name.starts_with('.') && !removable_by_vol.contains_key(&name) {
                    let candidates = [
                        format!("/storage/{name}/Android/media/com.rmusic.stream/RMusic"),
                        format!("/storage/{name}/Android/data/com.rmusic.stream/files/Music"),
                    ];
                    for candidate in candidates {
                        if check_dir_writable(std::path::Path::new(&candidate)) {
                            removable_by_vol.insert(name.clone(), candidate);
                            break;
                        }
                    }
                }
            }
        }

        for (vol_id, path) in removable_by_vol {
            let _ = std::fs::create_dir_all(&path);
            locations.push(StorageLocation {
                label: format!("SD Card ({vol_id})"),
                path,
                is_removable: true,
                is_writable: true,
            });
        }
    }
    #[cfg(not(target_os = "android"))]
    {
        let default_dir = resolve_download_dir();
        let _ = std::fs::create_dir_all(&default_dir);
        locations.push(StorageLocation {
            label: "Default Downloads Folder".to_string(),
            path: default_dir.to_string_lossy().to_string(),
            is_removable: false,
            is_writable: true,
        });
    }
    Ok(locations)
}

#[tauri::command]
async fn test_download_dir(path: String) -> Result<String, String> {
    let trimmed = path.trim().to_string();
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    let resolved = tokio::task::spawn_blocking(move || resolve_writable_storage_path(&trimmed))
        .await
        .map_err(|e| e.to_string())??;
    Ok(resolved.to_string_lossy().to_string())
}

#[tauri::command]
async fn pick_folder() -> Result<Option<String>, String> {
    #[cfg(desktop)]
    {
        tokio::task::spawn_blocking(|| {
            let folder = rfd::FileDialog::new()
                .set_title("Pilih Folder Penyimpanan Musik / Unduhan RMusic")
                .pick_folder();
            Ok(folder.map(|p| p.to_string_lossy().to_string()))
        })
        .await
        .map_err(|e| e.to_string())?
    }
    #[cfg(mobile)]
    {
        Ok(None)
    }
}

#[tauri::command]
async fn set_download_dir(path: String, state: State<'_, AppState>) -> Result<String, String> {
    let trimmed = path.trim().to_string();
    let target = if trimmed.is_empty() {
        None
    } else {
        let p = tokio::task::spawn_blocking(move || resolve_writable_storage_path(&trimmed))
            .await
            .map_err(|e| e.to_string())??;
        Some(p)
    };

    let mut settings = state.player.storage().get_settings().await;
    settings.custom_download_dir = target.as_ref().map(|p| p.to_string_lossy().to_string());
    state.player.downloader().set_custom_audio_dir(target.clone()).await;
    state.player.storage().update_settings(settings).await;

    let effective = state.player.downloader().get_effective_audio_dir().await;
    Ok(effective.to_string_lossy().to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScannedAudioTrack {
    pub file_path: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration_secs: u64,
    pub file_size_bytes: u64,
    pub format: String,
}

fn scan_directory_recursive(
    dir: &std::path::Path,
    current_depth: usize,
    max_depth: usize,
    results: &mut Vec<ScannedAudioTrack>,
    seen: &mut std::collections::HashSet<String>,
) {
    if current_depth > max_depth || results.len() >= 10000 {
        return;
    }
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };

    for entry in entries.flatten() {
        if results.len() >= 10000 {
            break;
        }
        let path = entry.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        let name_lower = name.to_lowercase();
        if name.starts_with('.')
            || name == "node_modules"
            || name == "$RECYCLE.BIN"
            || name_lower == "windows"
            || name_lower == "system volume information"
            || name_lower == "appdata"
        {
            continue;
        }

        if let Ok(file_type) = entry.file_type() {
            if file_type.is_symlink() && path.is_dir() {
                continue; // Avoid symlink directory loops
            }
        }

        if path.is_dir() {
            scan_directory_recursive(&path, current_depth + 1, max_depth, results, seen);
        } else if path.is_file() {
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or_default().to_lowercase();
            let is_audio = matches!(ext.as_str(), "flac" | "wav" | "mp3" | "m4a" | "ogg" | "opus" | "aac");
            if is_audio {
                let size_bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                if size_bytes == 0 {
                    continue;
                }
                let path_str = path.to_string_lossy().to_string();
                if seen.insert(path_str.clone()) {
                    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or_default();

                    let (artist, title) = if let Some((a, t)) = stem.split_once(" - ") {
                        (a.trim().to_string(), t.trim().to_string())
                    } else {
                        ("Local Audio".to_string(), stem.trim().to_string())
                    };

                    let clean_title = if let Some(bracket_idx) = title.rfind('[') {
                        if title.ends_with(']') {
                            title[..bracket_idx].trim().to_string()
                        } else {
                            title
                        }
                    } else {
                        title
                    };

                    results.push(ScannedAudioTrack {
                        file_path: path_str,
                        title: clean_title,
                        artist,
                        album: None,
                        duration_secs: 0,
                        file_size_bytes: size_bytes,
                        format: ext.to_uppercase(),
                    });
                }
            }
        }
    }
}

#[tauri::command]
async fn scan_local_music_files(
    custom_dirs: Option<Vec<String>>,
    state: State<'_, AppState>,
) -> Result<Vec<ScannedAudioTrack>, String> {
    let effective_download_dir = state.player.downloader().get_effective_audio_dir().await;
    tokio::task::spawn_blocking(move || {
        let mut root_dirs: Vec<std::path::PathBuf> = Vec::new();

        if let Some(dirs) = custom_dirs {
            for d in dirs {
                let p = std::path::PathBuf::from(d.trim());
                if p.is_dir() && !root_dirs.contains(&p) {
                    root_dirs.push(p);
                }
            }
        }

        if effective_download_dir.is_dir() && !root_dirs.contains(&effective_download_dir) {
            root_dirs.push(effective_download_dir);
        }

        #[cfg(target_os = "windows")]
        {
            if let Ok(userprofile) = std::env::var("USERPROFILE") {
                let music = std::path::PathBuf::from(&userprofile).join("Music");
                if music.is_dir() && !root_dirs.contains(&music) {
                    root_dirs.push(music);
                }
                let downloads = std::path::PathBuf::from(&userprofile).join("Downloads");
                if downloads.is_dir() && !root_dirs.contains(&downloads) {
                    root_dirs.push(downloads);
                }
            }
        }
        #[cfg(target_os = "macos")]
        {
            if let Some(home) = std::env::var_os("HOME") {
                let home = std::path::PathBuf::from(home);
                for sub in ["Music", "Downloads"] {
                    let p = home.join(sub);
                    if p.is_dir() && !root_dirs.contains(&p) {
                        root_dirs.push(p);
                    }
                }
            }
        }
        #[cfg(target_os = "ios")]
        {
            if let Some(home) = std::env::var_os("HOME") {
                let docs = std::path::PathBuf::from(home).join("Documents");
                if docs.is_dir() && !root_dirs.contains(&docs) {
                    root_dirs.push(docs);
                }
            }
        }
        #[cfg(target_os = "android")]
        {
            let common_android = [
                "/storage/emulated/0/Music",
                "/storage/emulated/0/Download",
                "/storage/emulated/0/Android/media/com.rmusic.stream/RMusic",
            ];
            for d in common_android {
                let p = std::path::PathBuf::from(d);
                if p.is_dir() && !root_dirs.contains(&p) {
                    root_dirs.push(p);
                }
            }
            if let Ok(entries) = std::fs::read_dir("/storage") {
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().to_string();
                    if name != "emulated" && name != "self" && !name.starts_with('.') {
                        let sd_music = std::path::PathBuf::from(format!("/storage/{name}/Music"));
                        if sd_music.is_dir() && !root_dirs.contains(&sd_music) {
                            root_dirs.push(sd_music);
                        }
                        let sd_media = std::path::PathBuf::from(format!("/storage/{name}/Android/media/com.rmusic.stream/RMusic"));
                        if sd_media.is_dir() && !root_dirs.contains(&sd_media) {
                            root_dirs.push(sd_media);
                        }
                    }
                }
            }
        }

        let mut scanned = Vec::new();
        let mut seen_paths = std::collections::HashSet::new();

        for root in root_dirs {
            scan_directory_recursive(&root, 0, 4, &mut scanned, &mut seen_paths);
        }

        Ok(scanned)
    })
    .await
    .map_err(|e| e.to_string())?
}

fn fnv1a_hash(bytes: &[u8]) -> u32 {
    let mut h = 0x811c9dc5u32;
    for &b in bytes {
        h ^= b as u32;
        h = h.wrapping_mul(0x01000193);
    }
    h
}

#[tauri::command]
async fn play_local_file(
    file_path: String,
    title: String,
    artist: String,
    _album: Option<String>,
    duration_secs: Option<u64>,
    state: State<'_, AppState>,
) -> Result<ResolvedStream, String> {
    let p = std::path::PathBuf::from(&file_path);
    if !p.is_file() {
        return Err(format!("File audio lokal tidak ditemukan: {}", file_path));
    }
    let ext_lower = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    const ALLOWED_EXTS: &[&str] = &["mp3", "m4a", "flac", "wav", "ogg", "opus", "aac", "webm", "mp4"];
    if !ALLOWED_EXTS.contains(&ext_lower.as_str()) {
        return Err(format!("Format file audio tidak didukung: .{}", ext_lower));
    }
    let ext = ext_lower.to_uppercase();
    let meta = ResolvedStream {
        video_id: format!("local_{:x}", fnv1a_hash(file_path.as_bytes())),
        url: file_path.clone(),
        itag: 999,
        mime_hint: format!("audio/{}", ext.to_lowercase()),
        bitrate: 1411000,
        content_length: std::fs::metadata(&p).map(|m| m.len()).ok(),
        expires_at: 0,
        duration_secs: duration_secs.unwrap_or(0) as u32,
        title,
        artist,
        thumbnail_url: String::new(),
        is_local: true,
        canvas_url: None,
    };
    state.player.play_local(p, meta).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn update_app_settings(mut settings: AppSettings, state: State<'_, AppState>) -> Result<(), String> {
    let custom_path = settings.custom_download_dir.as_ref()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|s| resolve_writable_storage_path(s).unwrap_or_else(|_| std::path::PathBuf::from(s)));
    settings.custom_download_dir = custom_path.as_ref().map(|p| p.to_string_lossy().to_string());
    state.player.downloader().set_custom_audio_dir(custom_path).await;
    state.player.set_crossfade(settings.crossfade_seconds as f32);
    state.player.set_audio_normalization(settings.audio_normalization);
    state.player.storage().update_settings(settings).await;
    Ok(())
}

#[tauri::command]
async fn export_backup_json(state: State<'_, AppState>) -> Result<String, String> {
    state.player.storage().export_backup_json().await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn import_backup_json(json_str: String, state: State<'_, AppState>) -> Result<(), String> {
    state.player.storage().import_backup_json(&json_str).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn download_track(
    video_id: String,
    title: String,
    artist: String,
    album: Option<String>,
    duration_secs: Option<u64>,
    cover_url: Option<String>,
    download_quality: String,
    state: State<'_, AppState>,
) -> Result<(), String> {
    state
        .player
        .downloader()
        .start_download(
            video_id,
            title,
            artist,
            album,
            duration_secs.unwrap_or(0),
            cover_url.unwrap_or_default(),
            download_quality,
        )
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn retry_download(
    video_id: String,
    title: String,
    artist: String,
    album: Option<String>,
    duration_secs: Option<u64>,
    cover_url: Option<String>,
    download_quality: String,
    state: State<'_, AppState>,
) -> Result<(), String> {
    download_track(video_id, title, artist, album, duration_secs, cover_url, download_quality, state).await
}

#[tauri::command]
// Batch download for "Download all" on playlists/albums. Skips tracks already
// offline; the downloader's internal semaphore (2) throttles concurrency, and
// each download streams progress through the existing download://progress event.
async fn download_queue_batch(
    tracks: Vec<TrackInfo>,
    download_quality: String,
    state: State<'_, AppState>,
) -> Result<u32, String> {
    let mut queued = 0u32;
    for t in tracks {
        if state.player.downloader().find_offline_file(&t.id).is_some() {
            continue;
        }
        let _ = state
            .player
            .downloader()
            .start_download(
                t.id.clone(),
                t.title.clone(),
                t.artist.clone(),
                t.album.clone(),
                t.duration_secs.max(0) as u64,
                t.thumbnail_url.clone(),
                download_quality.clone(),
            )
            .await;
        queued += 1;
    }
    Ok(queued)
}

#[tauri::command]
async fn get_active_downloads(state: State<'_, AppState>) -> Result<Vec<DownloadProgress>, String> {
    Ok(state.player.downloader().get_active_downloads().await)
}

#[tauri::command]
async fn get_offline_tracks(state: State<'_, AppState>) -> Result<Vec<OfflineTrackInfo>, String> {
    Ok(state.player.storage().get_offline_tracks().await)
}

#[tauri::command]
async fn delete_offline_track(video_id: String, state: State<'_, AppState>) -> Result<(), String> {
    state.player.downloader().delete_offline_track(&video_id).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn delete_all_offline(state: State<'_, AppState>) -> Result<(), String> {
    state.player.downloader().delete_all_offline().await.map_err(|e| e.to_string())
}

#[derive(Serialize)]
pub struct DownloadStats {
    pub total_bytes: u64,
    pub count: u32,
    pub download_dir: String,
}

#[tauri::command]
async fn get_download_stats(state: State<'_, AppState>) -> Result<DownloadStats, String> {
    let (bytes, count) = state.player.downloader().get_storage_stats().await;
    let dir = state.player.downloader().get_effective_audio_dir().await.to_string_lossy().to_string();
    Ok(DownloadStats {
        total_bytes: bytes,
        count,
        download_dir: dir,
    })
}

#[tauri::command]
async fn fade_out_and_pause(duration_secs: f32, state: State<'_, AppState>) -> Result<(), String> {
    state.player.fade_out_and_pause(duration_secs).await;
    Ok(())
}

#[tauri::command]
async fn play_track(
    video_id: String,
    state: State<'_, AppState>,
) -> Result<ResolvedStream, String> {
    // Resolve bisa cold-start rustypipe (PoToken); cap 60s agar koneksi mati tidak menggantung UI.
    match tokio::time::timeout(Duration::from_secs(60), state.player.play_track(&video_id)).await {
        Ok(res) => res.map_err(|e| e.to_string()),
        Err(_) => Err("Pemuatan lagu timeout: batas 60 detik terlampaui. Periksa koneksi internet lalu coba lagi.".into()),
    }
}

#[tauri::command]
async fn pre_resolve_stream(video_id: String, state: State<'_, AppState>) -> Result<(), String> {
    // Warm the URL cache before user hits play so open_stream is instant.
    let _ = state.player.preresolve_url(&video_id).await.map_err(|e| e.to_string());
    Ok(())
}

#[tauri::command]
async fn get_canvas_url(
    video_id: String,
    state: State<'_, AppState>,
) -> Result<Option<String>, String> {
    if let Some(stream) = state.player.extractor().get_cached_stream_url(&video_id).await {
        if stream.canvas_url.is_some() {
            return Ok(stream.canvas_url);
        }
    }
    match cap(20, state.player.extractor().extract_stream_url(&video_id, false, None)).await {
        Ok(stream) => Ok(stream.canvas_url),
        Err(_) => Ok(None),
    }
}

#[tauri::command]
async fn replay_current_track(state: State<'_, AppState>) -> Result<(), String> {
    state.player.replay_current().await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn fetch_radio(
    video_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<TrackInfo>, String> {
    match tokio::time::timeout(Duration::from_secs(20), state.player.fetch_radio_tracks(&video_id)).await {
        Ok(res) => res.map_err(|e| e.to_string()),
        Err(_) => Err("Radio timeout: batas 20 detik terlampaui. Periksa koneksi internet lalu coba lagi.".into()),
    }
}

#[tauri::command]
async fn sync_player_settings(
    audio_quality: String,
    _auto_prefetch: Option<bool>,
    state: State<'_, AppState>,
) -> Result<(), String> {
    state.player.set_quality_preference(audio_quality).await;
    Ok(())
}

#[tauri::command]
async fn check_system_health(state: State<'_, AppState>) -> Result<SystemHealthInfo, String> {
    let start = std::time::Instant::now();
    let client = state.player.extractor().http_client();

    let latency_ms = match client.get("https://music.youtube.com/generate_204").send().await {
        Ok(_) => start.elapsed().as_millis() as u64,
        Err(_) => 999,
    };

    let cache_dir = std::env::temp_dir().join("rmusic_stream_cache");
    let app_cache = core_player::resolve_app_data_dir().join("stream_cache");
    let dl_dir_for_size = resolve_download_dir();
    // Rekursif folder download bisa ratusan ribu file — jangan jalankan di thread async utama.
    let (cache_size_mb, dl_count, downloads_size_mb) = tokio::task::spawn_blocking(move || {
        let cache_size_mb =
            ((calc_dir_size(&cache_dir) + calc_dir_size(&app_cache)) as f32) / (1024.0 * 1024.0);
        let mut dl_count = 0;
        if let Ok(entries) = std::fs::read_dir(&dl_dir_for_size) {
            dl_count = entries.flatten().filter(|e| e.path().is_file()).count();
        }
        let downloads_size_mb = (calc_dir_size(&dl_dir_for_size) as f32) / (1024.0 * 1024.0);
        (cache_size_mb, dl_count, downloads_size_mb)
    })
    .await
    .unwrap_or((0.0, 0, 0.0));

    let botguard_ok = core_player::find_botguard_bin().is_file();

    Ok(SystemHealthInfo {
        latency_ms,
        cache_size_mb,
        downloads_count: dl_count,
        downloads_size_mb,
        botguard_ok,
    })
}

#[tauri::command]
async fn toggle_play_pause(state: State<'_, AppState>) -> Result<bool, String> {
    state
        .player
        .toggle_play_pause()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn stop(state: State<'_, AppState>) -> Result<(), String> {
    state.player.stop().await;
    Ok(())
}

#[tauri::command]
async fn seek_to(seconds: f32, state: State<'_, AppState>) -> Result<(), String> {
    state
        .player
        .seek_to(seconds)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn set_queue(video_ids: Vec<String>, state: State<'_, AppState>) -> Result<(), String> {
    state.player.set_queue(video_ids).await;
    Ok(())
}

#[tauri::command]
async fn queue_next(current_video_id: String, state: State<'_, AppState>) -> Result<Option<String>, String> {
    Ok(state.player.queue_next(&current_video_id).await)
}

#[tauri::command]
async fn queue_prev(current_video_id: String, state: State<'_, AppState>) -> Result<Option<String>, String> {
    Ok(state.player.queue_prev(&current_video_id).await)
}

#[tauri::command]
async fn queue_mark_current(video_id: String, state: State<'_, AppState>) -> Result<(), String> {
    state.player.queue_mark_current(&video_id).await;
    Ok(())
}

#[tauri::command]
async fn set_queue_repeat(
    mode: String,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let core_mode = match mode.as_str() {
        "all" => core_player::RepeatMode::All,
        "one" => core_player::RepeatMode::One,
        _ => core_player::RepeatMode::Off,
    };
    state.player.set_repeat(core_mode).await;
    Ok(())
}

#[tauri::command]
async fn prefetch_track(video_id: String, state: State<'_, AppState>) -> Result<(), String> {
    if !video_id.starts_with("local_") {
        let preloader = state.player.preloader().clone();
        tokio::spawn(async move {
            let _ = tokio::time::timeout(Duration::from_secs(30), preloader.prefetch_next_chunk(&video_id)).await;
        });
    }
    Ok(())
}

#[tauri::command]
async fn fetch_track_lyrics(
    video_id: String,
    title: String,
    artist: String,
    duration_secs: u32,
    state: State<'_, AppState>,
) -> Result<TrackLyrics, String> {
    // 1. Check if offline .lrc exists locally first (downloads / offline storage)
    if let Some(lyrics) = state.player.downloader().load_offline_lrc(&video_id, duration_secs).await {
        return Ok(lyrics);
    }

    // 2. Check resolve_download_dir() for manual or legacy downloads
    let legacy_dir = resolve_download_dir();
    for name in [format!("{video_id}.lrc"), format!("{}.lrc", core_player::downloader::sanitize_video_id(&video_id))] {
        let lrc_candidate = legacy_dir.join(name);
        if lrc_candidate.is_file() {
            if let Ok(content) = tokio::fs::read_to_string(&lrc_candidate).await {
                let lines = core_player::parse_lrc_timestamps(&content);
                let (synced, lines) = if !lines.is_empty() {
                    (true, lines)
                } else {
                    (false, core_player::parse_or_interpolate_lyrics(&content, duration_secs))
                };
                if !lines.is_empty() {
                    return Ok(TrackLyrics {
                        video_id: video_id.clone(),
                        synced,
                        lines,
                        source_footer: "Offline LRC (Local)".to_string(),
                    });
                }
            }
        }
    }

    // 3. Check for local tracks (e.g. local_<hash>) currently playing
    if video_id.starts_with("local_") {
        if let Some(current) = state.player.current_stream().await {
            if current.video_id == video_id && current.is_local {
                let p = std::path::PathBuf::from(&current.url);
                let lrc_path = p.with_extension("lrc");
                if lrc_path.is_file() {
                    if let Ok(content) = tokio::fs::read_to_string(&lrc_path).await {
                        let lines = core_player::parse_lrc_timestamps(&content);
                        let (synced, lines) = if !lines.is_empty() {
                            (true, lines)
                        } else {
                            (false, core_player::parse_or_interpolate_lyrics(&content, duration_secs))
                        };
                        if !lines.is_empty() {
                            return Ok(TrackLyrics {
                                video_id: video_id.clone(),
                                synced,
                                lines,
                                source_footer: "Offline LRC (Local File)".to_string(),
                            });
                        }
                    }
                }
            }
        }
    }

    // 4. Online fetch via extractor (LRCLIB synced lyrics + Innertube fallback)
    let lyrics = cap(20, state.player.extractor().fetch_lyrics(&video_id, &title, &artist, duration_secs)).await?;

    // Auto-save .lrc if this track is in offline downloads storage
    if !lyrics.lines.is_empty() {
        if let Some(offline_info) = state.player.storage().get_offline_track(&video_id).await {
            let audio_p = std::path::PathBuf::from(&offline_info.local_audio_path);
            if let Some(parent) = audio_p.parent() {
                let target_lrc = parent.join(format!("{}.lrc", core_player::downloader::sanitize_video_id(&video_id)));
                let lrc_text = core_player::lyric_lines_to_lrc(&lyrics.lines);
                let _ = tokio::fs::write(&target_lrc, lrc_text.as_bytes()).await;
            }
        }
    }

    Ok(lyrics)
}

#[tauri::command]
async fn get_local_lyrics(
    video_id: Option<String>,
    file_path: Option<String>,
    duration_secs: Option<u32>,
    state: State<'_, AppState>,
) -> Result<TrackLyrics, String> {
    let dur = duration_secs.unwrap_or(180);

    // 1. Direct file_path lookup (e.g. /path/to/song.mp3 -> /path/to/song.lrc)
    if let Some(ref fp) = file_path {
        let p = std::path::PathBuf::from(fp);
        let lrc_path = p.with_extension("lrc");
        if lrc_path.is_file() {
            if let Ok(content) = tokio::fs::read_to_string(&lrc_path).await {
                let lines = core_player::parse_lrc_timestamps(&content);
                let (synced, lines) = if !lines.is_empty() {
                    (true, lines)
                } else {
                    (false, core_player::parse_or_interpolate_lyrics(&content, dur))
                };
                if !lines.is_empty() {
                    let id = video_id.clone().unwrap_or_else(|| {
                        p.file_stem().and_then(|s| s.to_str()).unwrap_or("local").to_string()
                    });
                    return Ok(TrackLyrics {
                        video_id: id,
                        synced,
                        lines,
                        source_footer: "Offline LRC (Local File)".to_string(),
                    });
                }
            }
        }
    }

    // 2. Lookup by video_id via downloader & storage
    if let Some(ref vid) = video_id {
        if let Some(lyrics) = state.player.downloader().load_offline_lrc(vid, dur).await {
            return Ok(lyrics);
        }

        let legacy_dir = resolve_download_dir();
        let safe_id = core_player::downloader::sanitize_video_id(vid);
        let lrc_candidate = legacy_dir.join(format!("{safe_id}.lrc"));
        if lrc_candidate.is_file() {
            if let Ok(content) = tokio::fs::read_to_string(&lrc_candidate).await {
                let lines = core_player::parse_lrc_timestamps(&content);
                let (synced, lines) = if !lines.is_empty() {
                    (true, lines)
                } else {
                    (false, core_player::parse_or_interpolate_lyrics(&content, dur))
                };
                if !lines.is_empty() {
                    return Ok(TrackLyrics {
                        video_id: vid.clone(),
                        synced,
                        lines,
                        source_footer: "Offline LRC (Local)".to_string(),
                    });
                }
            }
        }
    }

    Err("No local lyrics found".to_string())
}

#[tauri::command]
fn set_volume(volume: f32, state: State<'_, AppState>) {
    state.player.set_volume(volume);
}

#[tauri::command]
fn set_playback_speed(speed: f32, state: State<'_, AppState>) {
    state.player.set_speed(speed);
}

#[tauri::command]
fn set_media_metadata(
    title: String,
    artist: String,
    album: Option<String>,
    cover_url: Option<String>,
    duration_secs: Option<f64>,
    state: State<'_, AppState>,
) {
    state.media_controls.set_metadata(
        &title,
        &artist,
        album.as_deref(),
        cover_url.as_deref(),
        duration_secs,
    );
}

#[tauri::command]
async fn yt_set_cookie(cookie: String, state: State<'_, AppState>) -> Result<bool, String> {
    state
        .player
        .extractor()
        .yt_set_cookie(cookie)
        .await
        .map(|_| true)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn yt_logout(state: State<'_, AppState>) -> Result<(), String> {
    state
        .player
        .extractor()
        .yt_logout()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn yt_get_status(state: State<'_, AppState>) -> Result<YtAccountSyncResult, String> {
    // fetch_yt_account_info inside can stall on a dead connection; cap the whole check.
    match tokio::time::timeout(Duration::from_secs(30), state.player.extractor().yt_get_status()).await {
        Ok(res) => Ok(res),
        Err(_) => Err("Status akun YouTube timeout: batas 30 detik terlampaui. Periksa koneksi internet lalu coba lagi.".into()),
    }
}

#[tauri::command]
async fn yt_sync_account(state: State<'_, AppState>) -> Result<YtAccountSyncResult, String> {
    // 5 browse parallel + up to 30 playlist browses + account info fetch; a dead
    // connection would hang forever otherwise. 30s covers a full sync on a slow
    // network while still failing fast enough for the UI race to win.
    match tokio::time::timeout(Duration::from_secs(30), state.player.extractor().yt_sync_account()).await {
        Ok(res) => res.map_err(|e| e.to_string()),
        Err(_) => Err("Sinkronisasi akun YouTube timeout: batas 30 detik terlampaui. Periksa koneksi internet lalu coba lagi.".into()),
    }
}

#[tauri::command]
async fn yt_create_playlist(
    title: String,
    description: Option<String>,
    video_ids: Option<Vec<String>>,
    state: State<'_, AppState>,
) -> Result<String, String> {
    cap(30, state.player.extractor().yt_create_playlist(&title, description.as_deref(), video_ids.unwrap_or_default())).await
}

#[tauri::command]
async fn yt_delete_playlist(
    playlist_id: String,
    state: State<'_, AppState>,
) -> Result<(), String> {
    cap(20, state.player.extractor().yt_delete_playlist(&playlist_id)).await
}

#[tauri::command]
async fn yt_like_track(
    video_id: String,
    is_liked: bool,
    state: State<'_, AppState>,
) -> Result<(), String> {
    cap(20, state.player.extractor().yt_like_track(&video_id, is_liked)).await
}

#[tauri::command]
async fn yt_add_track_to_playlist(
    playlist_id: String,
    video_id: String,
    state: State<'_, AppState>,
) -> Result<(), String> {
    cap(20, state.player.extractor().yt_add_track_to_playlist(&playlist_id, &video_id)).await
}

#[tauri::command]
async fn yt_sync_playlist_tracks(
    playlist_id: String,
    video_ids: Vec<String>,
    state: State<'_, AppState>,
) -> Result<(), String> {
    cap(30, state.player.extractor().yt_add_tracks_to_playlist(&playlist_id, &video_ids)).await
}

#[tauri::command]
async fn fetch_spotify_playlist(
    url_or_id: String,
    state: State<'_, AppState>,
) -> Result<SpotifyPlaylistInfo, String> {
    cap(30, state.player.extractor().fetch_spotify_playlist(&url_or_id)).await
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BootstrapPayload {
    pub settings: AppSettings,
    pub downloaded_tracks: Vec<DownloadedTrackInfo>,
    pub yt_logged_in: bool,
}

#[tauri::command]
async fn bootstrap_app(state: State<'_, AppState>) -> Result<BootstrapPayload, String> {
    let settings = state.player.storage().get_settings().await;
    let downloaded_tracks = list_downloaded_tracks(state.clone()).await.unwrap_or_default();
    let yt_logged_in = state.player.extractor().get_auth_cookie().is_some();
    Ok(BootstrapPayload {
        settings,
        downloaded_tracks,
        yt_logged_in,
    })
}

#[tauri::command]
fn get_audio_devices(state: State<'_, AppState>) -> Result<Vec<AudioDeviceInfo>, String> {
    Ok(state.player.get_audio_devices())
}

#[tauri::command]
async fn set_audio_device(device_name: String, state: State<'_, AppState>) -> Result<(), String> {
    state.player.set_audio_device(&device_name).await.map_err(|e| e.to_string())
}

#[tauri::command]
fn get_dsp_settings(state: State<'_, AppState>) -> Result<DspSettings, String> {
    Ok(state.player.get_dsp_settings())
}

#[tauri::command]
async fn set_equalizer(
    bass: f32,
    mid: f32,
    treble: f32,
    bands: Option<Vec<f32>>,
    preamp: Option<f32>,
    eq_enabled: Option<bool>,
    auto_headroom: Option<bool>,
    crossfeed: Option<f32>,
    balance: Option<f32>,
    state: State<'_, AppState>,
) -> Result<(), String> {
    state.player.set_equalizer(bass, mid, treble);
    if let Some(values) = bands {
        state.player.set_graphic_equalizer(values, preamp.unwrap_or(0.0));
    }
    if eq_enabled.is_some() || auto_headroom.is_some() || crossfeed.is_some() || balance.is_some() {
        let cur = state.player.get_dsp_settings();
        state.player.set_dsp_options(
            eq_enabled.unwrap_or(cur.eq_enabled),
            auto_headroom.unwrap_or(cur.auto_headroom),
            crossfeed.unwrap_or(cur.crossfeed),
            balance.unwrap_or(cur.balance),
        );
    }
    Ok(())
}

#[tauri::command]
async fn set_audio_normalization(enabled: bool, state: State<'_, AppState>) -> Result<(), String> {
    state.player.set_audio_normalization(enabled);
    Ok(())
}

#[tauri::command]
async fn translate_lyrics(lines: Vec<String>, target_lang: Option<String>) -> Result<Vec<String>, String> {
    core_player::translate_lyrics_lines(lines, target_lang.as_deref().unwrap_or("id")).await
}

#[tauri::command]
async fn romanize_lyrics(lines: Vec<String>) -> Result<Vec<String>, String> {
    core_player::romanize_lyrics_lines(lines).await
}

#[tauri::command]
async fn open_external_url(url: String) -> Result<(), String> {
    if url.chars().any(|c| c.is_control()) {
        return Err("Disallowed control characters in URL".into());
    }
    let parsed = tauri::Url::parse(&url).map_err(|_| "Invalid URL".to_string())?;
    if !matches!(parsed.scheme(), "https" | "http") {
        return Err("Invalid URL scheme".into());
    }
    // Prevent shell metacharacter command injection on Windows rundll32
    let safe_url = parsed.as_str().to_string();
    if safe_url.contains('&') || safe_url.contains('|') || safe_url.contains('^') || safe_url.contains('"') || safe_url.contains('\'') {
        return Err("Disallowed characters in URL".into());
    }
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", &safe_url])
            .spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let _ = std::process::Command::new("xdg-open").arg(&safe_url).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(&safe_url).spawn();
    }
    Ok(())
}

fn extract_yt_cookies(w: &tauri::WebviewWindow) -> Option<String> {
    let mut yt_cookies: std::collections::HashMap<String, String> = std::collections::HashMap::new();

    // 1. Primary source: exact cookies for music.youtube.com (RFC 6265 filtered by WebView2)
    if let Ok(target) = tauri::Url::parse("https://music.youtube.com") {
        if let Ok(cookies) = w.cookies_for_url(target) {
            for c in cookies {
                let is_yt = c.domain().map_or(true, |d| d.ends_with("youtube.com"));
                if is_yt {
                    yt_cookies.insert(c.name().to_string(), c.value().to_string());
                }
            }
        }
    }

    // 2. Secondary fallback: native store, strictly filtering to .youtube.com domain only
    // NEVER query google.com or accounts.google.com as their SID/SAPISID corrupt YouTube authentication tokens
    if let Ok(cookies) = w.cookies() {
        for c in cookies {
            let is_yt = c.domain().map_or(false, |d| d.ends_with("youtube.com"));
            if is_yt {
                yt_cookies.entry(c.name().to_string()).or_insert_with(|| c.value().to_string());
            }
        }
    }

    // LOGIN_INFO is the definitive YouTube sign-in token created only upon successful login.
    let has_auth = (yt_cookies.contains_key("LOGIN_INFO") || yt_cookies.contains_key("__Secure-3PSID"))
        && (yt_cookies.contains_key("SAPISID") || yt_cookies.contains_key("__Secure-3PAPISID") || yt_cookies.contains_key("__Secure-1PAPISID"))
        && (yt_cookies.contains_key("SID") || yt_cookies.contains_key("__Secure-3PSID"));

    if has_auth {
        let cookie_header = yt_cookies
            .iter()
            .map(|(k, v)| format!("{}={}", k, v))
            .collect::<Vec<_>>()
            .join("; ");
        Some(cookie_header)
    } else {
        None
    }
}

#[tauri::command]
async fn open_yt_login_window(app: tauri::AppHandle) -> Result<(), String> {
    if let Some(w) = tauri::Manager::get_webview_window(&app, "yt_login") {
        let _ = w.show();
        let _ = w.set_focus();
        return Ok(());
    }

    let login_url = "https://accounts.google.com/ServiceLogin?ltmpl=music&service=youtube&prompt=select_account&continue=https%3A%2F%2Fmusic.youtube.com%2F";
    let parsed = tauri::Url::parse(login_url).map_err(|e| e.to_string())?;

    let _win = tauri::WebviewWindowBuilder::new(&app, "yt_login", tauri::WebviewUrl::External(parsed))
        .title("Masuk Akun Google / YouTube Music")
        .inner_size(520.0, 720.0)
        .build()
        .map_err(|e| e.to_string())?;

    let app_handle = app.clone();
    tauri::async_runtime::spawn(async move {
        // Watcher stops on login success, window close, or after 5 minutes of
        // inactivity — so a stale loop can never keep the app alive indefinitely.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(300);
        loop {
            if std::time::Instant::now() > deadline { break; }
            tokio::time::sleep(std::time::Duration::from_millis(600)).await;
            if let Some(w) = tauri::Manager::get_webview_window(&app_handle, "yt_login") {
                let is_on_yt = w.url().map_or(false, |u| u.as_str().contains("music.youtube.com"));
                if is_on_yt {
                    if let Some(cookie_header) = extract_yt_cookies(&w) {
                        let state = tauri::Manager::state::<AppState>(&app_handle);
                        if state.player.extractor().yt_set_cookie(cookie_header.clone()).await.is_ok() {
                            let _ = w.close();
                            break;
                        }
                    }
                }
            } else {
                // yt_login closed without success — do not silently harvest cookies
                // from the main window; the user abandoned the login flow.
                break;
            }
        }
    });

    Ok(())
}

#[tauri::command]
// Frontend error sink: appends JS errors to logs/js_errors.log (crash log companion).
async fn append_crash_log(message: String) -> Result<(), String> {
    const MAX_MSG_BYTES: usize = 4096;
    const MAX_LOG_BYTES: u64 = 1024 * 1024;
    let clipped = if message.len() > MAX_MSG_BYTES {
        let mut end = MAX_MSG_BYTES;
        while !message.is_char_boundary(end) {
            end -= 1;
        }
        message[..end].to_string()
    } else {
        message
    };
    tokio::task::spawn_blocking(move || {
        let dir = core_player::resolve_app_data_dir().join("logs");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let log_path = dir.join("js_errors.log");
        if std::fs::metadata(&log_path).is_ok_and(|m| m.len() > MAX_LOG_BYTES) {
            let _ = std::fs::rename(&log_path, dir.join("js_errors.log.old"));
        }
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(log_path)
            .map_err(|e| e.to_string())?;
        writeln!(f, "[{ts}] {clipped}").map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn yt_confirm_login_window(app: tauri::AppHandle) -> Result<bool, String> {    // Check yt_login first, fallback to main window (they share the WebView2 cookie store)
    let win = tauri::Manager::get_webview_window(&app, "yt_login")
        .or_else(|| tauri::Manager::get_webview_window(&app, "main"));

    if let Some(w) = win {
        if let Some(cookie_header) = extract_yt_cookies(&w) {
            let state = tauri::Manager::state::<AppState>(&app);
            state
                .player
                .extractor()
                .yt_set_cookie(cookie_header.clone())
                .await
                .map_err(|e| format!("Validasi sesi gagal: {e}"))?;
            if let Some(yt_w) = tauri::Manager::get_webview_window(&app, "yt_login") {
                let _ = yt_w.close();
            }
            return Ok(true);
        }
    }

    let state = tauri::Manager::state::<AppState>(&app);
    // Confirm only needs to know the session is valid; triggerSync() right after does the
    // full sync. yt_get_status can still hit the network once (fetch_yt_account_info), so
    // cap it here too — a stalled connection must never leave the modal spinner running.
    match tokio::time::timeout(Duration::from_secs(15), state.player.extractor().yt_get_status()).await {
        Ok(res) if res.logged_in => Ok(true),
        Ok(_) => Err("Sesi login belum ditemukan. Silakan klik 'Buka Formulir Login Google' lagi dan pastikan login akun Google berhasil.".into()),
        Err(_) => Err("Verifikasi login YouTube timeout: batas 15 detik terlampaui. Periksa koneksi internet lalu coba lagi.".into()),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Register AppUserModelID so Windows taskbar/lock-screen SMTC shows this app
    // even when launched from a raw exe (no MSI/shortcut). Without it Windows
    // refuses to surface the media session in the volume flyout.
    #[cfg(target_os = "windows")]
    unsafe {
        use windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;
        match SetCurrentProcessExplicitAppUserModelID(windows::w!("com.rmusic.stream")) {
            Ok(()) => eprintln!("[aumid] registered com.rmusic.stream"),
            Err(e) => eprintln!("[aumid] FAILED: {e}"),
        }
    }

    // Lightweight crash log: panic hook writes to app_data/logs, rotated to 10 files.
    // No dependency, privacy-safe; user exports via "Your Data" settings.
    std::panic::set_hook(Box::new(|info| {
        let dir = core_player::resolve_app_data_dir().join("logs");
        let _ = std::fs::create_dir_all(&dir);
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let file = dir.join(format!("crash_{ts}.log"));
        let msg = info.to_string();
        let loc = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_default();
        let _ = std::fs::write(&file, format!("RMusic panic at {loc}\n{msg}\n"));
        // Rotate: keep newest 10 crash logs.
        if let Ok(entries) = std::fs::read_dir(&dir) {
            let mut logs: Vec<_> = entries
                .flatten()
                .filter(|e| e.path().extension().is_some_and(|x| x == "log"))
                .collect();
            if logs.len() > 10 {
                logs.sort_by_key(|e| e.file_name());
                for old in &logs[..logs.len() - 10] {
                    let _ = std::fs::remove_file(old.path());
                }
            }
        }
        eprintln!("{msg}");
    }));

    let player = match StreamPlayer::new() {
        Ok(player) => Arc::new(player),
        Err(error) => {
            eprintln!("Failed to initialize StreamPlayer: {error}");
            return;
        }
    };
    let media_controls = Arc::new(media_controls::OsMediaControls::default());
    let player_for_ticker = player.clone();
    let media_for_ticker = media_controls.clone();
    let player_for_dl = player.clone();
    let player_for_warm = player.clone();

    tauri::Builder::default()
        .manage(AppState {
            player: player.clone(),
            media_controls: media_controls.clone(),
        })
        .setup(move |app| {
            // Pre-warm HTTP pool connection to reduce first stream TTFB
            let client = player_for_warm.extractor().http_client().clone();
            tauri::async_runtime::spawn(async move {
                let _ = client.head("https://music.youtube.com/generate_204").send().await;
            });

            let handle = app.handle().clone();
            // Adaptive battery-saver state-update loop (snappy 100ms ticker when playing for live synced lyrics)
            tauri::async_runtime::spawn(async move {
                let mut last_pos: f32 = -1.0;
                let mut last_playing: bool = false;
                let mut recovery_triggered_at: Option<std::time::Instant> = None;
                loop {
                    // Sleep adaptively: snappy 100ms ticker when playing, 250ms when paused/buffering
                    // shortcut: desktop-only heuristic; Android wake-lock detection needs a platform plugin — upgrade when battery drain is reported.
                    let sleep_ms = if last_playing {
                        100
                    } else {
                        250
                    };
                    tokio::time::sleep(Duration::from_millis(sleep_ms)).await;

                    if let Some(state_update) = player_for_ticker.poll_state().await {
                        // Auto-recover a failed/stalled stream on the SAME track: reopen and
                        // resume from last good position. Coalesced (once per ~2s) so the
                        // 100ms ticker can't spawn a storm; recover_current is single-flight inside.
                        if state_update.player_state == PlayerPhase::Error {
                            let too_soon = recovery_triggered_at
                                .map(|t| t.elapsed() < Duration::from_secs(2))
                                .unwrap_or(false);
                            if !too_soon {
                                recovery_triggered_at = Some(std::time::Instant::now());
                                let player_rec = player_for_ticker.clone();
                                let rec_track = state_update.track_id.clone();
                                let rec_pos = state_update.position_secs;
                                let rec_handle = handle.clone();
                                tauri::async_runtime::spawn(async move {
                                    if let Err(e) = player_rec.recover_current(&rec_track, rec_pos).await {
                                        eprintln!("recover_current failed for {rec_track}: {e}");
                                        if e.to_string().contains("Recovery budget exhausted") {
                                            let _ = rec_handle.emit("player://recovery-exhausted", &rec_track);
                                        }
                                    }
                                });
                            }
                        }
                        let state_changed = state_update.is_playing != last_playing
                            || state_update.is_ended
                            || state_update.is_buffering;
                        let min_delta = 0.08;
                        let pos_changed = (state_update.position_secs - last_pos).abs() >= min_delta;
                        if state_update.is_playing || state_changed || pos_changed {
                            last_pos = state_update.position_secs;
                            last_playing = state_update.is_playing;
                            if state_changed {
                                media_for_ticker.set_playback(state_update.is_playing, state_update.position_secs);
                            }
                            let _ = handle.emit("player://state-update", state_update);
                        }
                    } else if last_playing {
                        last_playing = false;
                    }
                }
            });

            // Stream real-time download progress events to UI
            let handle_for_dl = app.handle().clone();
            let mut dl_rx = player_for_dl.downloader().subscribe();
            tauri::async_runtime::spawn(async move {
                while let Ok(prog) = dl_rx.recv().await {
                    let _ = handle_for_dl.emit("download://progress", prog);
                }
            });

            #[cfg(desktop)]
            {
                use tauri::menu::{Menu, MenuItem};
                use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
                use tauri::Manager;

                #[cfg(target_os = "windows")]
                let hwnd = app
                    .get_webview_window("main")
                    .and_then(|w| w.hwnd().ok())
                    .map(|h| h.0 as *mut std::ffi::c_void);
                #[cfg(not(target_os = "windows"))]
                let hwnd = None;
                media_controls.init(hwnd, app.handle().clone(), Arc::clone(&player));

                let show_i = MenuItem::with_id(app, "show", "Buka RMusic", true, None::<&str>)?;
                let play_i = MenuItem::with_id(app, "play_pause", "Play / Pause", true, None::<&str>)?;
                let next_i = MenuItem::with_id(app, "next", "Lagu Berikutnya", true, None::<&str>)?;
                let prev_i = MenuItem::with_id(app, "prev", "Lagu Sebelumnya", true, None::<&str>)?;
                let quit_i = MenuItem::with_id(app, "quit", "Keluar RMusic", true, None::<&str>)?;
                let menu = Menu::with_items(app, &[&show_i, &play_i, &next_i, &prev_i, &quit_i])?;

                let tray_player = Arc::clone(&player);
                let mut builder = TrayIconBuilder::new()
                    .menu(&menu)
                    .show_menu_on_left_click(false);

                if let Some(icon) = app.default_window_icon() {
                    builder = builder.icon(icon.clone());
                }

                let _ = builder
                    .on_menu_event(move |app_handle, event| {
                        match event.id.as_ref() {
                            "show" => {
                                if let Some(win) = app_handle.get_webview_window("main") {
                                    let _ = win.show();
                                    let _ = win.unminimize();
                                    let _ = win.set_focus();
                                }
                            }
                            "play_pause" => {
                                let tp = Arc::clone(&tray_player);
                                tauri::async_runtime::spawn(async move {
                                    let _ = tp.toggle_play_pause().await;
                                });
                            }
                            "next" => {
                                let _ = app_handle.emit("tray://next", ());
                            }
                            "prev" => {
                                let _ = app_handle.emit("tray://prev", ());
                            }
                            "quit" => {
                                app_handle.exit(0);
                            }
                            _ => {}
                        }
                    })
                    .on_tray_icon_event(|tray, event| {
                        if let TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        } = event
                        {
                            let app = tray.app_handle();
                            if let Some(win) = app.get_webview_window("main") {
                                let _ = win.show();
                                let _ = win.unminimize();
                                let _ = win.set_focus();
                            }
                        }
                    })
                    .build(app);
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            search_tracks,
            search_all,
            search_suggestions,
            get_home_feed,
            get_category_feed,
            get_artist_details,
            get_album_or_playlist,
            download_track,
            retry_download,
            download_queue_batch,
            get_active_downloads,
            get_offline_tracks,
            delete_offline_track,
            delete_all_offline,
            get_download_stats,
            list_downloaded_tracks,
            get_download_dir,
            open_download_dir,
            clear_cache,
            play_track,
            pre_resolve_stream,
            get_canvas_url,
            replay_current_track,
            toggle_play_pause,
            stop,
            seek_to,
            set_queue,
            queue_next,
            queue_prev,
            queue_mark_current,
            set_queue_repeat,
            prefetch_track,
            fetch_track_lyrics,
            get_local_lyrics,
            set_volume,
            set_playback_speed,
            set_media_metadata,
            fetch_radio,
            fade_out_and_pause,
            sync_player_settings,
            check_system_health,
            append_crash_log,
            yt_set_cookie,
            yt_logout,
            yt_get_status,
            yt_sync_account,
            yt_like_track,
            yt_create_playlist,
            yt_delete_playlist,
            yt_add_track_to_playlist,
            yt_sync_playlist_tracks,
            fetch_spotify_playlist,
            open_external_url,
            open_yt_login_window,
            yt_confirm_login_window,
            window_minimize,
            window_maximize,
            window_close,
            get_library_data,
            toggle_like_track,
            get_liked_tracks,
            create_playlist,
            rename_playlist,
            delete_playlist,
            add_to_playlist,
            remove_from_playlist,
            record_play_history,
            get_play_history,
            detect_storage_volumes,
            test_download_dir,
            pick_folder,
            set_download_dir,
            scan_local_music_files,
            play_local_file,
            get_app_settings,
            update_app_settings,
            export_backup_json,
            import_backup_json,
            get_audio_devices,
            set_audio_device,
            get_dsp_settings,
            set_equalizer,
            set_audio_normalization,
            translate_lyrics,
            romanize_lyrics,
            bootstrap_app
        ])
        .run(tauri::generate_context!())
        .expect("error while running RMusic tauri application");
}
