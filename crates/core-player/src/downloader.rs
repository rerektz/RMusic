use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::{broadcast, RwLock, Semaphore};

use crate::storage::{OfflineTrackInfo, StorageManager};
use crate::YtMusicExtractor;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadProgress {
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub status: String, // "Queued" | "Downloading" | "Completed" | "Failed"
    pub progress_percent: f32,
    pub speed_kbps: f32,
    pub album: Option<String>,
    pub duration_secs: u64,
    pub cover_url: String,
}

pub fn sanitize_video_id(id: &str) -> String {
    let s: String = id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-').collect();
    if s.is_empty() { "unknown_track".to_string() } else { s }
}

#[derive(Clone)]
pub struct DownloadManager {
    extractor: YtMusicExtractor,
    storage: StorageManager,
    active_downloads: Arc<RwLock<HashMap<String, DownloadProgress>>>,
    semaphore: Arc<Semaphore>,
    audio_dir: PathBuf,
    covers_dir: PathBuf,
    custom_audio_dir: Arc<RwLock<Option<PathBuf>>>,
    progress_tx: broadcast::Sender<DownloadProgress>,
}

impl DownloadManager {
    pub fn new(extractor: YtMusicExtractor, storage: StorageManager) -> Self {
        let base = storage.base_dir();
        let audio_dir = base.join("offline_audio");
        let covers_dir = base.join("covers");
        let _ = std::fs::create_dir_all(&audio_dir);
        let _ = std::fs::create_dir_all(&covers_dir);

        // Startup: leftover .part files are OPPORTUNITY to resume, not garbage.
        // They stay; process_download resumes them by offset. Orphaned parts older
        // than 48h get swept so disk isn't filled by abandoned downloads.
        if let Ok(entries) = std::fs::read_dir(&audio_dir) {
            let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
            for entry in entries.flatten() {
                if entry.path().extension().and_then(|e| e.to_str()) == Some("part") {
                    let stale = entry.metadata()
                        .and_then(|m| m.modified())
                        .ok()
                        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                        .map(|d| d.as_secs())
                        .map(|mtime| now.saturating_sub(mtime) > 48 * 3600)
                        .unwrap_or(false);
                    if stale {
                        let _ = std::fs::remove_file(entry.path());
                    }
                }
            }
        }

        let custom_dir = storage.get_settings_sync()
            .and_then(|s| s.custom_download_dir)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .map(PathBuf::from);
        if let Some(ref d) = custom_dir {
            let _ = std::fs::create_dir_all(d);
        }

        let (progress_tx, _) = broadcast::channel(128);

        Self {
            extractor,
            storage,
            active_downloads: Arc::new(RwLock::new(HashMap::new())),
            semaphore: Arc::new(Semaphore::new(2)),
            audio_dir,
            covers_dir,
            custom_audio_dir: Arc::new(RwLock::new(custom_dir)),
            progress_tx,
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<DownloadProgress> {
        self.progress_tx.subscribe()
    }

    pub async fn get_active_downloads(&self) -> Vec<DownloadProgress> {
        self.active_downloads.read().await.values().cloned().collect()
    }

    pub fn audio_dir(&self) -> &PathBuf {
        &self.audio_dir
    }

    pub fn covers_dir(&self) -> &PathBuf {
        &self.covers_dir
    }

    pub async fn set_custom_audio_dir(&self, dir: Option<PathBuf>) {
        if let Some(ref d) = dir {
            let _ = std::fs::create_dir_all(d);
        }
        *self.custom_audio_dir.write().await = dir;
    }

    pub async fn get_effective_audio_dir(&self) -> PathBuf {
        if let Some(ref custom) = *self.custom_audio_dir.read().await {
            let test_file = custom.join(".rmusic_probe");
            if std::fs::create_dir_all(custom).is_ok() && std::fs::write(&test_file, b"1").is_ok() {
                let _ = std::fs::remove_file(&test_file);
                return custom.clone();
            }
        }
        let settings = self.storage.get_settings().await;
        if let Some(ref custom_str) = settings.custom_download_dir {
            let trimmed = custom_str.trim();
            if !trimmed.is_empty() {
                let p = PathBuf::from(trimmed);
                let test_file = p.join(".rmusic_probe");
                if std::fs::create_dir_all(&p).is_ok() && std::fs::write(&test_file, b"1").is_ok() {
                    let _ = std::fs::remove_file(&test_file);
                    let mut guard = self.custom_audio_dir.write().await;
                    *guard = Some(p.clone());
                    return p;
                }
            }
        }
        self.audio_dir.clone()
    }

    pub fn find_offline_file(&self, video_id: &str) -> Option<PathBuf> {
        const MIN_BYTES: u64 = 32 * 1024;
        // 0. Check exact path recorded in offline tracks database (handles SD card & folder switches)
        if let Some(info) = self.storage.get_offline_track_sync(video_id) {
            let p = PathBuf::from(&info.local_audio_path);
            if p.exists() && std::fs::metadata(&p).map(|m| m.len() > MIN_BYTES).unwrap_or(false) {
                return Some(p);
            }
        }
        let safe_id = sanitize_video_id(video_id);
        // 1. Check custom audio dir if set
        if let Ok(guard) = self.custom_audio_dir.try_read() {
            if let Some(ref custom) = *guard {
                for ext in ["opus", "m4a"] {
                    let p = custom.join(format!("{safe_id}.{ext}"));
                    if p.exists() && std::fs::metadata(&p).map(|m| m.len() > MIN_BYTES).unwrap_or(false) {
                        return Some(p);
                    }
                }
            }
        }
        // Fallback: check storage settings in case lock was unset
        if let Some(custom) = self.storage.get_settings_sync().and_then(|s| s.custom_download_dir).map(PathBuf::from) {
            for ext in ["opus", "m4a"] {
                let p = custom.join(format!("{safe_id}.{ext}"));
                if p.exists() && std::fs::metadata(&p).map(|m| m.len() > MIN_BYTES).unwrap_or(false) {
                    return Some(p);
                }
            }
        }
        // 2. Check default audio dir
        for ext in ["opus", "m4a"] {
            let p = self.audio_dir.join(format!("{safe_id}.{ext}"));
            if p.exists() && std::fs::metadata(&p).map(|m| m.len() > MIN_BYTES).unwrap_or(false) {
                return Some(p);
            }
        }
        None
    }

    /// Locates an offline .lrc file for a video_id across offline storage path, custom download dir, and default audio dir.
    pub fn find_offline_lrc(&self, video_id: &str) -> Option<PathBuf> {
        let safe_id = sanitize_video_id(video_id);

        // 0. Check alongside the audio file in offline storage
        if let Some(info) = self.storage.get_offline_track_sync(video_id) {
            let p = PathBuf::from(&info.local_audio_path);
            let lrc = p.with_extension("lrc");
            if lrc.is_file() {
                return Some(lrc);
            }
            if let Some(parent) = p.parent() {
                let candidate1 = parent.join(format!("{video_id}.lrc"));
                if candidate1.is_file() {
                    return Some(candidate1);
                }
                let candidate2 = parent.join(format!("{safe_id}.lrc"));
                if candidate2.is_file() {
                    return Some(candidate2);
                }
            }
        }

        // 1. Check custom audio dir if set
        if let Ok(guard) = self.custom_audio_dir.try_read() {
            if let Some(ref custom) = *guard {
                let candidate1 = custom.join(format!("{video_id}.lrc"));
                if candidate1.is_file() {
                    return Some(candidate1);
                }
                let candidate2 = custom.join(format!("{safe_id}.lrc"));
                if candidate2.is_file() {
                    return Some(candidate2);
                }
            }
        }

        // Fallback: check storage settings
        if let Some(custom) = self.storage.get_settings_sync().and_then(|s| s.custom_download_dir).map(PathBuf::from) {
            let candidate1 = custom.join(format!("{video_id}.lrc"));
            if candidate1.is_file() {
                return Some(candidate1);
            }
            let candidate2 = custom.join(format!("{safe_id}.lrc"));
            if candidate2.is_file() {
                return Some(candidate2);
            }
        }

        // 2. Check default audio dir
        let candidate1 = self.audio_dir.join(format!("{video_id}.lrc"));
        if candidate1.is_file() {
            return Some(candidate1);
        }
        let candidate2 = self.audio_dir.join(format!("{safe_id}.lrc"));
        if candidate2.is_file() {
            return Some(candidate2);
        }

        None
    }

    /// Loads and parses an offline .lrc file into TrackLyrics directly without internet.
    pub async fn load_offline_lrc(&self, video_id: &str, duration_secs: u32) -> Option<crate::TrackLyrics> {
        let lrc_path = self.find_offline_lrc(video_id)?;
        let content = tokio::fs::read_to_string(&lrc_path).await.ok()?;
        let lines = crate::extractor::parse_lrc_timestamps(&content);
        let (synced, lines) = if !lines.is_empty() {
            (true, lines)
        } else {
            (false, crate::extractor::parse_or_interpolate_lyrics(&content, duration_secs))
        };
        if lines.is_empty() {
            return None;
        }
        Some(crate::TrackLyrics {
            video_id: video_id.to_string(),
            synced,
            lines,
            source_footer: "Offline LRC (Downloaded)".to_string(),
        })
    }

    pub async fn start_download(
        &self,
        video_id: String,
        title: String,
        artist: String,
        album: Option<String>,
        duration_secs: u64,
        cover_url: String,
        download_quality: String,
    ) -> Result<()> {
        let initial = DownloadProgress {
            video_id: video_id.clone(),
            title: title.clone(),
            artist: artist.clone(),
            downloaded_bytes: 0,
            total_bytes: 0,
            status: "Queued".to_string(),
            progress_percent: 0.0,
            speed_kbps: 0.0,
            album: album.clone(),
            duration_secs,
            cover_url: cover_url.clone(),
        };

        {
            let mut guard = self.active_downloads.write().await;
            guard.insert(video_id.clone(), initial.clone());
        }
        let _ = self.progress_tx.send(initial);

        let mgr = self.clone();
        tokio::spawn(async move {
            let failed_title = title.clone();
            let failed_artist = artist.clone();
            if let Err(e) = mgr.process_download(video_id.clone(), title, artist, album, duration_secs, cover_url, download_quality).await {
                eprintln!("[Downloader] Download error for {video_id}: {e}");
                // .part is KEPT so the next attempt resumes from its offset instead of byte 0.
                // Old/abandoned .part files are swept by the 48h startup cleanup.
                let failed = DownloadProgress {
                    video_id: video_id.clone(),
                    title: failed_title,
                    artist: failed_artist,
                    downloaded_bytes: 0,
                    total_bytes: 0,
                    status: "Failed".to_string(),
                    progress_percent: 0.0,
                    speed_kbps: 0.0,
                    album: None,
                    duration_secs: 0,
                    cover_url: String::new(),
                };
                {
                    let mut guard = mgr.active_downloads.write().await;
                    guard.remove(&video_id);
                }
                let _ = mgr.progress_tx.send(failed);
            }
        });

        Ok(())
    }

    async fn process_download(
        &self,
        video_id: String,
        title: String,
        artist: String,
        album: Option<String>,
        duration_secs: u64,
        cover_url: String,
        download_quality: String,
    ) -> Result<()> {
        let _permit = self.semaphore.acquire().await.map_err(|e| anyhow!("{e}"))?;

        // 1. Resolve Stream URL
        let resolved = self.extractor.extract_stream_url(&video_id, false, Some(&download_quality)).await?;

        // 2. Setup output path (supports SD Card and custom directory)
        let safe_id = sanitize_video_id(&video_id);
        let ext = if resolved.mime_hint.contains("mp4") || resolved.mime_hint.contains("m4a") {
            "m4a"
        } else {
            "opus"
        };
        let effective_audio_dir = self.get_effective_audio_dir().await;
        let mut target_audio = effective_audio_dir.join(format!("{safe_id}.{ext}"));
        let mut part_audio = effective_audio_dir.join(format!("{safe_id}.{ext}.part"));

        // 3. Download Cover Art cleanly with fallback & size validation
        let _ = std::fs::create_dir_all(&self.covers_dir);
        let target_cover = self.covers_dir.join(format!("{safe_id}.jpg"));
        let mut local_cover_path = None;
        let mut cover_candidates = Vec::new();
        let trimmed_cover = cover_url.trim();
        if trimmed_cover.starts_with("http://") || trimmed_cover.starts_with("https://") {
            cover_candidates.push(trimmed_cover.to_string());
        }
        cover_candidates.push(format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg"));
        cover_candidates.push(format!("https://i.ytimg.com/vi/{video_id}/mqdefault.jpg"));

        for cand_url in cover_candidates {
            if let Ok(resp) = self
                .extractor
                .http_client()
                .get(&cand_url)
                .header("User-Agent", crate::extractor::DESKTOP_BROWSER_UA)
                .timeout(std::time::Duration::from_secs(10))
                .send()
                .await
            {
                if resp.status().is_success() {
                    if let Ok(bytes) = resp.bytes().await {
                        if bytes.len() > 512 && tokio::fs::write(&target_cover, &bytes).await.is_ok() {
                            // shortcut: cover ikut ke folder kustom, tapi sebaiknya disimpan sebagai
                            // file non-gambar (mis. ".cover") agar MediaStore Android tidak memunculkannya di galeri.
                            let side_cover = effective_audio_dir.join(format!("{safe_id}.cover"));
                            let _ = tokio::fs::write(&side_cover, &bytes).await;
                            local_cover_path = Some(target_cover.to_string_lossy().to_string());
                            break;
                        }
                    }
                }
            }
        }

        // 4. Download Stream (Fast Unthrottled Range Chunks with multi-tier fallback)
        // Resume: keep accumulating into an existing .part from a previous interrupted
        // attempt (startup no longer deletes .part), instead of restarting at byte 0.
        // Resume only when the .part belongs to the SAME representation (itag:size).
        // A quality/format change otherwise appends incompatible bytes and would
        // promote a corrupt file. Legacy .part files without a sidecar restart.
        let identity = format!("{}:{}", resolved.itag, resolved.content_length.unwrap_or(0));
        let mut sidecar = PathBuf::from(format!("{}.meta", part_audio.to_string_lossy()));
        let mut downloaded: u64 = 0;
        if let Ok(meta) = tokio::fs::metadata(&part_audio).await {
            if meta.len() >= 32 * 1024 {
                let saved = tokio::fs::read_to_string(&sidecar).await.unwrap_or_default();
                if saved.trim() == identity {
                    downloaded = meta.len();
                }
            }
        }
        let file_res = if downloaded > 0 {
            tokio::fs::OpenOptions::new().append(true).open(&part_audio).await
        } else {
            tokio::fs::File::create(&part_audio).await
        };
        let mut file = match file_res {
            Ok(f) => f,
            Err(_) => {
                // If custom path/SD card failed (e.g. read-only or full), gracefully fall back to internal audio_dir!
                target_audio = self.audio_dir.join(format!("{safe_id}.{ext}"));
                part_audio = self.audio_dir.join(format!("{safe_id}.{ext}.part"));
                sidecar = PathBuf::from(format!("{}.meta", part_audio.to_string_lossy()));
                downloaded = 0;
                tokio::fs::File::create(&part_audio).await?
            }
        };
        let _ = tokio::fs::write(&sidecar, &identity).await;
        use tokio::io::AsyncWriteExt;

        let start_time = SystemTime::now();
        let ios_ua = if resolved.url.contains("c=ANDROID_VR") {
            "com.google.android.apps.youtube.vr.oculus/1.61.48 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip"
        } else {
            "com.google.ios.youtube/20.10.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X)"
        };

        // Resolve stream total size from metadata or duration estimate
        let mut total_size = resolved.content_length.unwrap_or(0);
        if total_size == 0 {
            let dur = resolved.duration_secs.max(180) as u64;
            let br = (resolved.bitrate as u64 / 8).max(16000);
            total_size = (dur * br).max(4 * 1024 * 1024);
        }

        // Download via fast 1 MiB unthrottled range bursts with retry resiliency
        let chunk_size: u64 = 1024 * 1024;
        let mut start_byte: u64 = downloaded;
        let mut current_stream_url = resolved.url.clone();

        loop {
            let end_byte = start_byte + chunk_size - 1;
            let range_header = format!("bytes={start_byte}-{end_byte}");

            let mut chunk_bytes = None;
            let mut last_err = None;

            for retry in 0..3 {
                let mut resp = self.extractor.http_client()
                    .get(&current_stream_url)
                    .header("Range", &range_header)
                    .timeout(std::time::Duration::from_secs(15))
                    .send()
                    .await;

                if resp.as_ref().map_or(true, |r| r.status() == reqwest::StatusCode::FORBIDDEN) {
                    resp = self.extractor.http_client()
                        .get(&current_stream_url)
                        .header("Range", &range_header)
                        .header("User-Agent", ios_ua)
                        .timeout(std::time::Duration::from_secs(15))
                        .send()
                        .await;
                }

                if resp.as_ref().map_or(true, |r| r.status() == reqwest::StatusCode::FORBIDDEN) {
                    if let Ok(refreshed) = self.extractor.extract_stream_url(&video_id, true, Some(&download_quality)).await {
                        current_stream_url = refreshed.url;
                        resp = self.extractor.http_client()
                            .get(&current_stream_url)
                            .header("Range", &range_header)
                            .header("User-Agent", ios_ua)
                            .timeout(std::time::Duration::from_secs(15))
                            .send()
                            .await;
                    }
                }

                match resp {
                    Ok(r) => {
                        let status = r.status();
                        if status == reqwest::StatusCode::RANGE_NOT_SATISFIABLE {
                            chunk_bytes = Some(bytes::Bytes::new());
                            break;
                        }
                        if status.is_success() || status == reqwest::StatusCode::PARTIAL_CONTENT {
                            if let Some(cr) = r.headers().get("content-range").and_then(|h| h.to_str().ok()) {
                                if let Some(slash_idx) = cr.rfind('/') {
                                    if let Ok(len) = cr[slash_idx + 1..].trim().parse::<u64>() {
                                        total_size = len;
                                    }
                                }
                            }
                            match r.bytes().await {
                                Ok(b) => {
                                    chunk_bytes = Some(b);
                                    break;
                                }
                                Err(e) => last_err = Some(e.to_string()),
                            }
                        } else {
                            last_err = Some(format!("HTTP status {status}"));
                        }
                    }
                    Err(e) => last_err = Some(e.to_string()),
                }

                if retry < 2 {
                    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
                }
            }

            let bytes = match chunk_bytes {
                Some(b) => b,
                None => {
                    let err_msg = last_err.unwrap_or_else(|| "Unknown network error".into());
                    return Err(anyhow!("Stream chunk request failed: {err_msg}"));
                }
            };

            if bytes.is_empty() {
                break;
            }

            let chunk_len = bytes.len() as u64;
            file.write_all(&bytes).await?;
            downloaded += chunk_len;
            start_byte += chunk_len;

            let now = SystemTime::now();
            let elapsed_secs = now.duration_since(start_time).map(|d| d.as_secs_f32()).unwrap_or(0.1).max(0.1);
            let speed_kbps = (downloaded as f32 / 1024.0) / elapsed_secs;
            let progress_percent = if total_size > 0 {
                ((downloaded as f32 / total_size as f32) * 100.0).clamp(0.0, 99.0)
            } else {
                50.0
            };

            let prog = DownloadProgress {
                video_id: video_id.clone(),
                title: title.clone(),
                artist: artist.clone(),
                downloaded_bytes: downloaded,
                total_bytes: total_size.max(downloaded),
                status: "Downloading".to_string(),
                progress_percent,
                speed_kbps,
                album: album.clone(),
                duration_secs,
                cover_url: cover_url.clone(),
            };
            {
                let mut guard = self.active_downloads.write().await;
                guard.insert(video_id.clone(), prog.clone());
            }
            let _ = self.progress_tx.send(prog);

            if chunk_len < chunk_size {
                // Last partial chunk received
                break;
            }
        }

        if downloaded < 32 * 1024 {
            let _ = tokio::fs::remove_file(&part_audio).await;
            let _ = tokio::fs::remove_file(&sidecar).await;
            return Err(anyhow!("Download incomplete: received only {} bytes", downloaded));
        }

        file.flush().await?;
        drop(file);
        // Atomic rename from .part to final audio file
        tokio::fs::rename(&part_audio, &target_audio).await?;
        let _ = tokio::fs::remove_file(&sidecar).await;

        // Auto-save synced lyrics (.lrc) alongside the audio file
        let download_dir = target_audio.parent().unwrap_or(&effective_audio_dir);
        let target_lrc = download_dir.join(format!("{safe_id}.lrc"));
        if let Some(lrc_text) = self.extractor.fetch_lrc_content(&video_id, &title, &artist, duration_secs as u32).await {
            let _ = tokio::fs::write(&target_lrc, lrc_text.as_bytes()).await;
        }

        // 5. Complete and save to offline storage
        let now_epoch = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let offline_info = OfflineTrackInfo {
            video_id: video_id.clone(),
            title: title.clone(),
            artist: artist.clone(),
            album,
            duration_secs,
            local_audio_path: target_audio.to_string_lossy().to_string(),
            local_cover_path,
            file_size_bytes: downloaded,
            downloaded_at: now_epoch,
        };
        self.storage.add_offline_track(offline_info).await;

        let completed = DownloadProgress {
            video_id: video_id.clone(),
            title,
            artist,
            downloaded_bytes: downloaded,
            total_bytes: downloaded,
            status: "Completed".to_string(),
            progress_percent: 100.0,
            speed_kbps: 0.0,
            album: None,
            duration_secs: 0,
            cover_url: String::new(),
        };

        {
            let mut guard = self.active_downloads.write().await;
            guard.remove(&video_id);
        }
        let _ = self.progress_tx.send(completed);

        Ok(())
    }

    pub async fn delete_offline_track(&self, video_id: &str) -> Result<()> {
        let safe_id = sanitize_video_id(video_id);
        let effective_dir = self.get_effective_audio_dir().await;
        let audio_dir = self.audio_dir.clone();
        let covers_dir = self.covers_dir.clone();
        let removed_info = self.storage.remove_offline_track(video_id).await;
        let _ = tokio::task::spawn_blocking(move || {
            let allowed_roots: Vec<std::path::PathBuf> = [&audio_dir, &effective_dir, &covers_dir]
                .into_iter()
                .filter_map(|d| std::fs::canonicalize(d).ok())
                .collect();
            let is_safe_path = |p: &std::path::Path| -> bool {
                std::fs::canonicalize(p)
                    .ok()
                    .is_some_and(|cp| allowed_roots.iter().any(|root| cp.starts_with(root)))
            };
            if let Some(info) = removed_info {
                let audio_p = std::path::Path::new(&info.local_audio_path);
                if is_safe_path(audio_p) {
                    let _ = std::fs::remove_file(audio_p);
                    let lrc_p = audio_p.with_extension("lrc");
                    if is_safe_path(&lrc_p) {
                        let _ = std::fs::remove_file(lrc_p);
                    }
                    if let Some(parent) = audio_p.parent() {
                        let _ = std::fs::remove_file(parent.join(format!("{safe_id}.lrc")));
                    }
                }
                if let Some(cp) = info.local_cover_path {
                    let cover_p = std::path::Path::new(&cp);
                    if is_safe_path(cover_p) {
                        let _ = std::fs::remove_file(cover_p);
                    }
                }
            }
            for dir in [&audio_dir, &effective_dir] {
                let _ = std::fs::remove_file(dir.join(format!("{safe_id}.lrc")));
                let _ = std::fs::remove_file(dir.join(format!("{safe_id}.opus")));
                let _ = std::fs::remove_file(dir.join(format!("{safe_id}.m4a")));
                // Legacy: cover lama ditulis sebagai .jpg di folder audio (terlihat di galeri Android).
                let _ = std::fs::remove_file(dir.join(format!("{safe_id}.jpg")));
                let _ = std::fs::remove_file(dir.join(format!("{safe_id}.cover")));
            }
            let _ = std::fs::remove_file(covers_dir.join(format!("{safe_id}.jpg")));
        })
        .await;
        Ok(())
    }

    pub async fn delete_all_offline(&self) -> Result<()> {
        let tracks = self.storage.get_offline_tracks().await;
        let effective_dir = self.get_effective_audio_dir().await;
        let audio_dir = self.audio_dir.clone();
        let covers_dir = self.covers_dir.clone();
        self.storage.clear_all_offline_tracks().await;
        let _ = tokio::task::spawn_blocking(move || {
            let allowed_roots: Vec<std::path::PathBuf> = [&audio_dir, &effective_dir, &covers_dir]
                .into_iter()
                .filter_map(|d| std::fs::canonicalize(d).ok())
                .collect();
            let is_safe_path = |p: &std::path::Path| -> bool {
                std::fs::canonicalize(p)
                    .ok()
                    .is_some_and(|cp| allowed_roots.iter().any(|root| cp.starts_with(root)))
            };
            for info in tracks {
                let safe_id = sanitize_video_id(&info.video_id);
                let audio_p = std::path::Path::new(&info.local_audio_path);
                if is_safe_path(audio_p) {
                    let _ = std::fs::remove_file(audio_p);
                    let lrc_p = audio_p.with_extension("lrc");
                    if is_safe_path(&lrc_p) {
                        let _ = std::fs::remove_file(lrc_p);
                    }
                    if let Some(parent) = audio_p.parent() {
                        let _ = std::fs::remove_file(parent.join(format!("{safe_id}.lrc")));
                        let _ = std::fs::remove_file(parent.join(format!("{safe_id}.jpg")));
                        let _ = std::fs::remove_file(parent.join(format!("{safe_id}.cover")));
                    }
                }
                if let Some(cp) = info.local_cover_path {
                    let cover_p = std::path::Path::new(&cp);
                    if is_safe_path(cover_p) {
                        let _ = std::fs::remove_file(cover_p);
                    }
                }
            }
            let _ = std::fs::remove_dir_all(&audio_dir);
            let _ = std::fs::remove_dir_all(&covers_dir);
            let _ = std::fs::create_dir_all(&audio_dir);
            let _ = std::fs::create_dir_all(&covers_dir);
        })
        .await;
        Ok(())
    }

    pub async fn get_storage_stats(&self) -> (u64, u32) {
        let tracks = self.storage.get_offline_tracks().await;
        let count = tracks.len() as u32;
        let total_bytes: u64 = tracks.iter().map(|t| t.file_size_bytes).sum();
        (total_bytes, count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn find_and_load_offline_lrc() {
        let temp_dir = std::env::temp_dir().join(format!("rmusic_test_lrc_{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let _ = std::fs::create_dir_all(&temp_dir);

        let video_id = "test_vid_12345";
        let lrc_file = temp_dir.join(format!("{video_id}.lrc"));
        let sample_lrc = "[00:05.00] Offline line 1\n[00:10.50] Offline line 2\n";
        std::fs::write(&lrc_file, sample_lrc).unwrap();

        let storage = StorageManager::new(temp_dir.clone());
        let extractor = YtMusicExtractor::new().unwrap();
        let mgr = DownloadManager::new(extractor, storage.clone());
        *mgr.custom_audio_dir.write().await = Some(temp_dir.clone());

        let found = mgr.find_offline_lrc(video_id);
        assert!(found.is_some(), "Offline .lrc should be located in download dir");
        assert_eq!(found.unwrap(), lrc_file);

        let lyrics = mgr.load_offline_lrc(video_id, 180).await;
        assert!(lyrics.is_some(), "Offline .lrc should load into TrackLyrics");
        let l = lyrics.unwrap();
        assert_eq!(l.video_id, video_id);
        assert!(l.synced);
        assert_eq!(l.lines.len(), 2);
        assert_eq!(l.lines[0].text, "Offline line 1");
        assert_eq!(l.lines[0].start_secs, 5.0);
        assert_eq!(l.lines[1].text, "Offline line 2");
        assert_eq!(l.lines[1].start_secs, 10.5);

        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
