use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::RwLock;

use crate::TrackInfo;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub streaming_quality: String,
    pub download_quality: String,
    #[serde(default = "default_mobile_streaming_quality")]
    pub mobile_streaming_quality: String,
    #[serde(default)]
    pub high_performance_mode: bool,
    pub prefetch_next: bool,
    pub prefetch_seconds: u32,
    pub crossfade_seconds: u32,
    pub audio_normalization: bool,
    pub dynamic_theme: bool,
    pub accent_preset: String,
    pub ambient_mesh_mode: String,
    pub sidebar_default_expanded: bool,
    pub lyrics_font_size: String,
    pub lyrics_blur_inactive: bool,
    pub max_cache_mb: u64,
    pub custom_download_dir: Option<String>,
    pub close_to_tray: bool,
    pub global_media_keys: bool,
    pub ui_scale: u32,
    #[serde(default = "default_music_region")]
    pub music_region: String,
    #[serde(default)]
    pub eq_bass_db: f32,
    #[serde(default)]
    pub eq_mid_db: f32,
    #[serde(default)]
    pub eq_treble_db: f32,
}

fn default_music_region() -> String {
    "ID".to_string()
}

fn default_mobile_streaming_quality() -> String {
    "medium".to_string()
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            streaming_quality: "high".to_string(),
            download_quality: "high".to_string(),
            mobile_streaming_quality: "medium".to_string(),
            high_performance_mode: false,
            prefetch_next: true,
            prefetch_seconds: 15,
            crossfade_seconds: 0,
            audio_normalization: false,
            dynamic_theme: true,
            accent_preset: "crimson".to_string(),
            ambient_mesh_mode: "fluid".to_string(),
            sidebar_default_expanded: true,
            lyrics_font_size: "medium".to_string(),
            lyrics_blur_inactive: true,
            max_cache_mb: 1024,
            custom_download_dir: None,
            close_to_tray: false,
            global_media_keys: true,
            ui_scale: 100,
            music_region: "ID".to_string(),
            eq_bass_db: 0.0,
            eq_mid_db: 0.0,
            eq_treble_db: 0.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomPlaylist {
    pub id: String,
    pub name: String,
    pub description: String,
    pub cover_url: Option<String>,
    pub created_at: u64,
    pub tracks: Vec<TrackInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub track: TrackInfo,
    pub played_at: u64,
    pub play_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OfflineTrackInfo {
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration_secs: u64,
    pub local_audio_path: String,
    pub local_cover_path: Option<String>,
    pub file_size_bytes: u64,
    pub downloaded_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LibraryDatabase {
    pub liked_tracks: Vec<TrackInfo>,
    pub playlists: Vec<CustomPlaylist>,
    pub play_history: Vec<HistoryEntry>,
    pub offline_tracks: HashMap<String, OfflineTrackInfo>,
    pub settings: AppSettings,
}

#[derive(Clone)]
pub struct StorageManager {
    base_dir: PathBuf,
    db_path: PathBuf,
    db: Arc<RwLock<LibraryDatabase>>,
    // Debounced save: burst mutations (like + history + playlist in one click)
    // share one disk write instead of serializing the whole library each time.
    save_lock: Arc<tokio::sync::Mutex<()>>,
    dirty: Arc<std::sync::atomic::AtomicBool>,
    save_failed: Arc<std::sync::atomic::AtomicBool>,
    worker_started: Arc<std::sync::atomic::AtomicBool>,
}

impl StorageManager {
    pub fn new(base_dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&base_dir);
        let db_path = base_dir.join("library.json");
        let initial_db = Self::read_from_disk(&db_path)
            .or_else(|_| Self::read_from_disk(&base_dir.join("library.json.bak")))            .unwrap_or_default();

        Self {
            base_dir,
            db_path,
            db: Arc::new(RwLock::new(initial_db)),
            save_lock: Arc::new(tokio::sync::Mutex::new(())),
            dirty: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            save_failed: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            worker_started: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        }
    }

    fn read_from_disk(path: &Path) -> Result<LibraryDatabase> {
        let data = std::fs::read_to_string(path)?;
        let parsed = serde_json::from_str(&data)?;
        Ok(parsed)
    }

    /// Write-once worker: while callers keep marking dirty, coalesce into one write,
    /// then stop. Guarantees the last mutation is flushed within ~2s of the burst.
    async fn save_worker(
        db: Arc<RwLock<LibraryDatabase>>,
        db_path: PathBuf,
        save_lock: Arc<tokio::sync::Mutex<()>>,
        dirty: Arc<std::sync::atomic::AtomicBool>,
        save_failed: Arc<std::sync::atomic::AtomicBool>,
    ) {
        loop {
            tokio::time::sleep(Duration::from_millis(2000)).await;
            if !dirty.swap(false, std::sync::atomic::Ordering::SeqCst) {
                continue;
            }
            let _guard = save_lock.lock().await;
            // Dirty was consumed above; a concurrent flush() may have written under
            // this lock already — the snapshot below still captures the latest state,
            // so writing unconditionally is safe (worst case: one redundant write).
            let snapshot = db.read().await.clone();
            match Self::write_snapshot_blocking(&db_path, snapshot) {
                Ok(()) => save_failed.store(false, std::sync::atomic::Ordering::SeqCst),
                Err(e) => {
                    eprintln!("[storage] Library save FAILED: {e:#}");
                    dirty.store(true, std::sync::atomic::Ordering::SeqCst);
                    if !save_failed.swap(true, std::sync::atomic::Ordering::SeqCst) {
                        eprintln!("[storage] Disk may be full or read-only — subsequent failures are silent until it recovers.");
                    }
                }
            }
        }
    }

    fn write_snapshot_blocking(db_path: &Path, snapshot: LibraryDatabase) -> Result<()> {
        let json = serde_json::to_string_pretty(&snapshot)?;
        let tmp_path = db_path.with_extension("tmp");
        std::fs::write(&tmp_path, json).context("Failed to write temporary library file")?;
        // Keep the last known-good copy: if this rename leaves a corrupt main file,
        // startup can recover from library.json.bak.
        let _ = std::fs::rename(db_path, db_path.with_extension("json.bak"));
        std::fs::rename(&tmp_path, db_path).context("Failed to rename temporary library file")?;
        Ok(())
    }

    async fn write_snapshot(&self) -> Result<()> {
        let snapshot = {
            let guard = self.db.read().await;
            guard.clone()
        };

        let db_path = self.db_path.clone();
        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            handle
                .spawn_blocking(move || Self::write_snapshot_blocking(&db_path, snapshot))
                .await
                .map_err(|e| anyhow::anyhow!("save_to_disk failed: {e}"))?
        } else {
            Self::write_snapshot_blocking(&self.db_path, snapshot)
        }
    }

    /// Force an immediate flush (backup export, shutdown path).
    pub async fn save_to_disk(&self) -> Result<()> {
        self.dirty.store(false, std::sync::atomic::Ordering::SeqCst);
        let result = self.write_snapshot().await;
        if let Err(e) = &result {
            eprintln!("[storage] Library save FAILED: {e:#}");
        }
        result
    }

    /// Mark the in-memory DB dirty; the save worker coalesces and flushes within ~2s.
    fn schedule_save(&self) {
        self.dirty.store(true, std::sync::atomic::Ordering::SeqCst);
        // Lazy worker start: first mutation spawns it; later calls are no-ops.
        if !self.worker_started.swap(true, std::sync::atomic::Ordering::SeqCst) {
            tokio::spawn(Self::save_worker(
                self.db.clone(),
                self.db_path.clone(),
                self.save_lock.clone(),
                self.dirty.clone(),
                self.save_failed.clone(),
            ));
        }
    }

    /// Block until all pending mutations are on disk (call before app exit).
    pub async fn flush(&self) -> Result<()> {
        let _guard = self.save_lock.lock().await;
        self.dirty.store(false, std::sync::atomic::Ordering::SeqCst);
        self.write_snapshot().await
    }

    pub fn base_dir(&self) -> &Path {
        &self.base_dir
    }

    pub async fn get_db(&self) -> LibraryDatabase {
        self.db.read().await.clone()
    }

    pub async fn get_liked_tracks(&self) -> Vec<TrackInfo> {
        self.db.read().await.liked_tracks.clone()
    }

    pub async fn toggle_like_track(&self, track: TrackInfo) -> bool {
        let mut guard = self.db.write().await;
        let mut liked = false;
        if let Some(pos) = guard.liked_tracks.iter().position(|t| t.id == track.id) {
            guard.liked_tracks.remove(pos);
        } else {
            guard.liked_tracks.insert(0, track);
            liked = true;
        }
        drop(guard);
        self.schedule_save();
        liked
    }

    pub async fn is_track_liked(&self, video_id: &str) -> bool {
        self.db.read().await.liked_tracks.iter().any(|t| t.id == video_id)
    }

    pub async fn get_playlists(&self) -> Vec<CustomPlaylist> {
        self.db.read().await.playlists.clone()
    }

    pub async fn create_playlist(&self, name: String, description: String, cover_url: Option<String>) -> CustomPlaylist {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let playlist = CustomPlaylist {
            id: format!("pl_{}", now),
            name,
            description,
            cover_url,
            created_at: now,
            tracks: Vec::new(),
        };

        {
            let mut guard = self.db.write().await;
            guard.playlists.insert(0, playlist.clone());
        }
        self.schedule_save();
        playlist
    }

    pub async fn rename_playlist(&self, id: &str, name: String, description: Option<String>) -> bool {
        let mut guard = self.db.write().await;
        if let Some(pl) = guard.playlists.iter_mut().find(|p| p.id == id) {
            pl.name = name;
            if let Some(desc) = description {
                pl.description = desc;
            }
            drop(guard);
            self.schedule_save();
            return true;
        }
        false
    }

    pub async fn delete_playlist(&self, id: &str) -> bool {
        let mut guard = self.db.write().await;
        let prev_len = guard.playlists.len();
        guard.playlists.retain(|p| p.id != id);
        let deleted = guard.playlists.len() < prev_len;
        drop(guard);
        if deleted {
            self.schedule_save();
        }
        deleted
    }

    pub async fn add_track_to_playlist(&self, playlist_id: &str, track: TrackInfo) -> bool {
        let mut guard = self.db.write().await;
        if let Some(pl) = guard.playlists.iter_mut().find(|p| p.id == playlist_id) {
            if !pl.tracks.iter().any(|t| t.id == track.id) {
                pl.tracks.push(track);
                drop(guard);
                self.schedule_save();
                return true;
            }
        }
        false
    }

    pub async fn remove_track_from_playlist(&self, playlist_id: &str, video_id: &str) -> bool {
        let mut guard = self.db.write().await;
        if let Some(pl) = guard.playlists.iter_mut().find(|p| p.id == playlist_id) {
            let prev_len = pl.tracks.len();
            pl.tracks.retain(|t| t.id != video_id);
            let removed = pl.tracks.len() < prev_len;
            drop(guard);
            if removed {
                self.schedule_save();
            }
            return removed;
        }
        false
    }

    pub async fn record_play_history(&self, track: TrackInfo) {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let mut guard = self.db.write().await;

        if let Some(pos) = guard.play_history.iter().position(|h| h.track.id == track.id) {
            let mut entry = guard.play_history.remove(pos);
            entry.played_at = now;
            entry.play_count += 1;
            entry.track = track;
            guard.play_history.insert(0, entry);
        } else {
            guard.play_history.insert(0, HistoryEntry {
                track,
                played_at: now,
                play_count: 1,
            });
        }

        // Keep maximum 200 items in play history
        if guard.play_history.len() > 200 {
            guard.play_history.truncate(200);
        }
        drop(guard);
        self.schedule_save();
    }

    pub async fn get_play_history(&self) -> Vec<HistoryEntry> {
        self.db.read().await.play_history.clone()
    }

    pub async fn get_offline_tracks(&self) -> Vec<OfflineTrackInfo> {
        let guard = self.db.read().await;
        let mut list: Vec<OfflineTrackInfo> = guard.offline_tracks.values().cloned().collect();
        list.sort_by(|a, b| b.downloaded_at.cmp(&a.downloaded_at));
        list
    }

    pub async fn get_offline_track(&self, video_id: &str) -> Option<OfflineTrackInfo> {
        self.db.read().await.offline_tracks.get(video_id).cloned()
    }

    pub fn get_offline_track_sync(&self, video_id: &str) -> Option<OfflineTrackInfo> {
        self.db.try_read().ok().and_then(|g| g.offline_tracks.get(video_id).cloned())
    }

    pub async fn add_offline_track(&self, info: OfflineTrackInfo) {
        let mut guard = self.db.write().await;
        guard.offline_tracks.insert(info.video_id.clone(), info);
        drop(guard);
        self.schedule_save();
    }

    pub async fn remove_offline_track(&self, video_id: &str) -> Option<OfflineTrackInfo> {
        let mut guard = self.db.write().await;
        let removed = guard.offline_tracks.remove(video_id);
        drop(guard);
        if removed.is_some() {
            self.schedule_save();
        }
        removed
    }

    pub async fn clear_all_offline_tracks(&self) {
        let mut guard = self.db.write().await;
        guard.offline_tracks.clear();
        drop(guard);
        self.schedule_save();
    }

    pub fn get_settings_sync(&self) -> Option<AppSettings> {
        self.db.try_read().ok().map(|g| g.settings.clone())
    }

    pub async fn get_settings(&self) -> AppSettings {
        self.db.read().await.settings.clone()
    }

    pub async fn update_settings(&self, settings: AppSettings) {
        let mut guard = self.db.write().await;
        guard.settings = settings;
        drop(guard);
        self.schedule_save();
    }

    pub async fn export_backup_json(&self) -> Result<String> {
        let guard = self.db.read().await;
        serde_json::to_string_pretty(&*guard).context("Failed to serialize library backup")
    }

    pub async fn import_backup_json(&self, json_str: &str) -> Result<()> {
        // serde can allocate many times the input while parsing; cap the blast radius.
        if json_str.len() > 25_000_000 {
            return Err(anyhow!("Backup terlalu besar: maksimal 25 MB."));
        }
        let imported: LibraryDatabase = serde_json::from_str(json_str).context("Invalid JSON backup format")?;
        let mut guard = self.db.write().await;
        *guard = imported;
        drop(guard);
        // Import harus langsung tahan di disk — debounce bisa hilang saat crash sebelum flush.
        self.save_to_disk().await
    }
}

#[cfg(test)]
mod tests {
    use super::StorageManager;

    #[tokio::test]
    async fn debounced_save_flushes_within_window() {
        let dir = std::env::temp_dir().join(format!("rmusic_storage_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let storage = StorageManager::new(dir.clone());

        // First mutation spawns the worker; burst two mutations with no direct write.
        storage.create_playlist("Debounced".into(), String::new(), None).await;
        storage.create_playlist("Second".into(), String::new(), None).await;

        // Worker flushes within ~2s.
        tokio::time::sleep(std::time::Duration::from_millis(3000)).await;
        assert!(dir.join("library.json").exists());

        // Reload from disk: both playlists survived the debounce window.
        let reloaded = StorageManager::new(dir.clone());
        let db = reloaded.db.read().await;
        assert_eq!(db.playlists.len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn startup_recovers_from_bak_when_main_file_corrupt() {
        let dir = std::env::temp_dir().join(format!("rmusic_bak_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);

        let storage = StorageManager::new(dir.clone());
        storage.create_playlist("Precious".into(), String::new(), None).await;
        storage.flush().await.expect("flush should write");
        // Second write: the previous library.json becomes the .bak copy.
        storage.create_playlist("Second".into(), String::new(), None).await;
        storage.flush().await.expect("flush should write");
        assert!(dir.join("library.json.bak").exists());

        // Corrupt the main file; startup must fall back to the .bak copy.
        std::fs::write(dir.join("library.json"), "{not valid json").unwrap();
        let recovered = StorageManager::new(dir.clone());
        let db = recovered.db.read().await;
        assert!(db.playlists.len() >= 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
