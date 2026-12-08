use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::io::{Read, Seek, SeekFrom};
use std::time::Duration;

use anyhow::{Context, Result, anyhow};
use bytes::Bytes;
use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, Player};
use tokio::sync::{RwLock, mpsc, oneshot};

use crate::dsp::{DspFilterSource, DspSettings, FadeHandle};
use crate::downloader::DownloadManager;
use crate::storage::StorageManager;
use crate::{resolve_app_data_dir, AudioDeviceInfo, PlayerStateUpdate, ResolvedStream, TrackInfo, YtMusicExtractor};

pub trait SeekableRead: std::io::Read + std::io::Seek + Send + Sync {}
impl<T: std::io::Read + std::io::Seek + Send + Sync> SeekableRead for T {}

pub type BoxedAudioReader = Box<dyn SeekableRead>;

/// Writes stream cache to disk and prunes oldest files if total exceeds `max_cache_mb`.
fn write_and_enforce_stream_cache(
    cache_dir: &std::path::Path,
    cache_file: &std::path::Path,
    bytes: &[u8],
) {
    let _ = std::fs::create_dir_all(cache_dir);
    // Write beside the final file so an interrupted download cannot poison the cache.
    let temp_file = cache_file.with_extension("part");
    if std::fs::write(&temp_file, bytes).is_ok() {
        let _ = std::fs::rename(&temp_file, cache_file);
    }
    let max_mb = StorageManager::new(resolve_app_data_dir())
        .get_settings_sync()
        .map(|s| s.max_cache_mb.max(50))
        .unwrap_or(250);
    prune_dir_lru(cache_dir, max_mb * 1024 * 1024);
}

fn prune_dir_lru(dir: &std::path::Path, max_bytes: u64) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<(std::path::PathBuf, u64, std::time::SystemTime)> = Vec::new();
    let mut total: u64 = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            if let Ok(m) = path.metadata() {
                let sz = m.len();
                total += sz;
                let modified = m.modified().unwrap_or(std::time::SystemTime::UNIX_EPOCH);
                files.push((path, sz, modified));
            }
        }
    }
    if total > max_bytes {
        files.sort_by_key(|f| f.2);
        for (p, sz, _) in files {
            if total <= max_bytes {
                break;
            }
            if std::fs::remove_file(&p).is_ok() {
                total = total.saturating_sub(sz);
            }
        }
    }
}

struct ProgressiveState {
    total_size: u64,
    chunk_offsets: Vec<u64>,
    chunk_ends: Vec<u64>,
    chunks: Vec<Option<Bytes>>,
    finished: bool,
    failed: Option<String>,
}

/// Thread-safe seekable progressive stream buffer: lets Symphonia start decoding Chunk 0 (~256 KB)
/// while parallel range tasks stream remaining chunks in background.
#[derive(Clone)]
pub struct ProgressiveStreamBuffer {
    inner: Arc<(Mutex<ProgressiveState>, Condvar)>,
}

impl ProgressiveStreamBuffer {
    pub fn new(chunk_ranges: &[(u64, u64)], total_size: u64) -> Self {
        let count = chunk_ranges.len();
        let state = ProgressiveState {
            total_size,
            chunk_offsets: chunk_ranges.iter().map(|(s, _)| *s).collect(),
            chunk_ends: chunk_ranges.iter().map(|(_, e)| *e).collect(),
            chunks: vec![None; count],
            finished: false,
            failed: None,
        };
        Self {
            inner: Arc::new((Mutex::new(state), Condvar::new())),
        }
    }

    pub fn push_chunk(&self, idx: usize, data: Bytes) {
        let (lock, cvar) = &*self.inner;
        let mut g = lock.lock().unwrap();
        if idx < g.chunks.len() {
            g.chunks[idx] = Some(data);
        }
        cvar.notify_all();
    }

    pub fn mark_finished(&self) {
        let (lock, cvar) = &*self.inner;
        let mut g = lock.lock().unwrap();
        g.finished = true;
        cvar.notify_all();
    }

    pub fn mark_failed(&self, err: String) {
        let (lock, cvar) = &*self.inner;
        let mut g = lock.lock().unwrap();
        if g.failed.is_none() {
            g.failed = Some(err);
        }
        cvar.notify_all();
    }

    pub fn is_failed(&self) -> bool {
        self.inner.0.lock().unwrap().failed.is_some()
    }

    pub fn is_finished(&self) -> bool {
        self.inner.0.lock().unwrap().finished
    }

    pub fn total_size(&self) -> u64 {
        self.inner.0.lock().unwrap().total_size
    }

    pub fn assemble_if_complete(&self) -> Option<Bytes> {
        let g = self.inner.0.lock().unwrap();
        if g.chunks.is_empty() || g.chunks.iter().any(|c| c.is_none()) {
            return None;
        }
        let mut out = Vec::with_capacity(g.total_size as usize);
        for chunk in &g.chunks {
            if let Some(b) = chunk {
                out.extend_from_slice(b);
            }
        }
        Some(Bytes::from(out))
    }

    pub fn open_reader(&self) -> ProgressiveReader {
        ProgressiveReader {
            buf: self.clone(),
            pos: 0,
        }
    }
}

#[derive(Clone)]
pub struct ProgressiveReader {
    buf: ProgressiveStreamBuffer,
    pos: u64,
}

impl Read for ProgressiveReader {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        if out.is_empty() {
            return Ok(0);
        }
        let (lock, cvar) = &*self.buf.inner;
        let mut g = lock.lock().unwrap();
        loop {
            if self.pos >= g.total_size {
                return Ok(0);
            }
            let Some(idx) = (0..g.chunk_offsets.len()).find(|&i| self.pos >= g.chunk_offsets[i] && self.pos <= g.chunk_ends[i]) else {
                return Ok(0);
            };
            if let Some(ref chunk) = g.chunks[idx] {
                let local_off = (self.pos - g.chunk_offsets[idx]) as usize;
                if local_off >= chunk.len() {
                    return Ok(0);
                }
                let avail = chunk.len() - local_off;
                let n = out.len().min(avail);
                out[..n].copy_from_slice(&chunk[local_off..local_off + n]);
                self.pos += n as u64;
                return Ok(n);
            }
            if let Some(ref err) = g.failed {
                return Err(std::io::Error::other(err.clone()));
            }
            if g.finished {
                return Ok(0);
            }
            let (next_g, wait_res) = cvar.wait_timeout(g, Duration::from_secs(15)).unwrap();
            g = next_g;
            if wait_res.timed_out() && g.chunks[idx].is_none() && g.failed.is_none() && !g.finished {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    "Progressive stream chunk timeout",
                ));
            }
        }
    }
}

impl Seek for ProgressiveReader {
    fn seek(&mut self, style: SeekFrom) -> std::io::Result<u64> {
        let total = self.buf.total_size();
        let next_pos = match style {
            SeekFrom::Start(p) => Some(p),
            SeekFrom::Current(d) => self.pos.checked_add_signed(d),
            SeekFrom::End(d) => total.checked_add_signed(d),
        };
        let Some(p) = next_pos else {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "Invalid seek offset"));
        };
        self.pos = p.min(total);
        Ok(self.pos)
    }
}

async fn fetch_range_chunk_with_len(
    client: &reqwest::Client,
    url: &str,
    default_ua: &str,
    ios_ua: &str,
    start: u64,
    end: u64,
) -> Result<(Bytes, Option<u64>)> {
    let range_hdr = format!("bytes={start}-{end}");
    let mut last_err = None;
    for retry in 0..3 {
        let mut resp = client
            .get(url)
            .header("Range", &range_hdr)
            .header("User-Agent", ios_ua)
            .timeout(Duration::from_secs(20))
            .send()
            .await;

        if resp.as_ref().map_or(true, |r| r.status() == reqwest::StatusCode::FORBIDDEN) {
            resp = client
                .get(url)
                .header("Range", &range_hdr)
                .header("User-Agent", default_ua)
                .timeout(Duration::from_secs(20))
                .send()
                .await;
        }

        match resp {
            Ok(r) if r.status() == reqwest::StatusCode::PARTIAL_CONTENT || (start == 0 && r.status().is_success()) => {
                let total_from_hdr = r
                    .headers()
                    .get("content-range")
                    .and_then(|h| h.to_str().ok())
                    .and_then(|cr| cr.rfind('/').map(|idx| &cr[idx + 1..]))
                    .and_then(|s| s.trim().parse::<u64>().ok())
                    .or_else(|| {
                        if start == 0 && r.status() == reqwest::StatusCode::OK {
                            r.content_length()
                        } else {
                            None
                        }
                    });
                match r.bytes().await {
                    Ok(b) if !b.is_empty() => return Ok((b, total_from_hdr)),
                    Ok(_) => last_err = Some("Empty chunk body".to_string()),
                    Err(e) => last_err = Some(e.to_string()),
                }
            }
            Ok(r) => last_err = Some(format!("HTTP {}", r.status())),
            Err(e) => last_err = Some(e.to_string()),
        }
        if retry < 2 {
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
    }
    Err(anyhow!("Chunk {start}-{end} failed: {:?}", last_err))
}

/// 2. `Preloader`: Pre-resolves the stream URL and pre-buffers the next song in queue.
#[derive(Clone)]
pub struct Preloader {
    extractor: YtMusicExtractor,
    prefetched_readers: Arc<Mutex<HashMap<String, (Bytes, ResolvedStream)>>>,
    queue: Arc<RwLock<Vec<String>>>,
}

impl Preloader {
    pub fn new(extractor: YtMusicExtractor) -> Self {
        Self {
            extractor,
            prefetched_readers: Arc::new(Mutex::new(HashMap::new())),
            queue: Arc::new(RwLock::new(Vec::new())),
        }
    }

    pub async fn set_queue(&self, video_ids: Vec<String>) {
        *self.queue.write().await = video_ids;
    }

    pub async fn next_after(&self, current_video_id: &str) -> Option<String> {
        self.next_n_after(current_video_id, 1).await.pop()
    }

    /// Up to `n` upcoming track ids after `current_video_id` (in queue order).
    pub async fn next_n_after(&self, current_video_id: &str, n: usize) -> Vec<String> {
        let q = self.queue.read().await;
        match q.iter().position(|id| id == current_video_id) {
            Some(pos) => q[pos + 1..(pos + 1 + n).min(q.len())].to_vec(),
            None => Vec::new(),
        }
    }

    /// Pre-resolve URL immediately when queue updates or track starts so URL lookup is 0ms.
    pub async fn preresolve_url(&self, video_id: &str) -> Result<ResolvedStream> {
        self.extractor.extract_stream_url(video_id, false, None).await
    }

    /// Open stream reader. Downloads unthrottled in memory (<150ms) via Range request with fallback strategies.
    pub async fn open_stream(
        &self,
        video_id: &str,
    ) -> Result<(Bytes, ResolvedStream)> {
        // Fast path: if URL was pre-resolved (preresolve_url called earlier), use cached URL instantly.
        // This skips the 1-3s RustyPipe URL resolution for new songs.
        let mut meta = match self.extractor.get_cached_stream_url(video_id).await {
            Some(cached) if !cached.is_expired() => cached,
            _ => self.extractor.extract_stream_url(video_id, false, None).await?,
        };

        // 0. Persistent Disk Stream Cache: instant <5ms startup for replayed tracks
        let cache_dir = resolve_app_data_dir().join("stream_cache");
        let cache_file = cache_dir.join(format!("{video_id}.bin"));
        if let Ok(cached_bytes) = std::fs::read(&cache_file) {
            // Discard legacy/unsupported WebM files (EBML header 1A 45 DF A3) or files smaller than 32KB
            if cached_bytes.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]) || cached_bytes.len() <= 32 * 1024 {
                let _ = std::fs::remove_file(&cache_file);
            } else {
                let bytes = Bytes::from(cached_bytes);
                return Ok((bytes, meta));
            }
        }

        let ios_ua = "com.google.ios.youtube/20.10.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X)";
        let default_ua = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/133.0.0.0 Safari/537.36";
        let client = self.extractor.http_client();

        // 1. Resolve stream size to calculate fast unthrottled range chunks
        let mut total_size = meta.content_length.unwrap_or(0);
        let mut current_stream_url = meta.url.clone();

        // 2. High-speed 4-stream concurrent downloader: boosts download speed by 500-600% (3-8s instead of 40s)
        if total_size == 0 {
            if let Ok(resp) = client.get(&current_stream_url)
                .header("Range", "bytes=0-65535")
                .header("User-Agent", default_ua)
                .timeout(std::time::Duration::from_secs(6))
                .send()
                .await
            {
                if let Some(cr) = resp.headers().get("content-range").and_then(|h| h.to_str().ok()) {
                    if let Some(slash_idx) = cr.rfind('/') {
                        if let Ok(len) = cr[slash_idx + 1..].trim().parse::<u64>() {
                            total_size = len;
                        }
                    }
                }
            }
        }

        if total_size > 0 && total_size <= 30 * 1024 * 1024 {
            let num_chunks: u64 = 4;
            let chunk_size = (total_size + num_chunks - 1) / num_chunks;
            let url = current_stream_url.clone();
            let client = client.clone();

            let tasks: Vec<_> = (0..num_chunks).map(|i| {
                let client = client.clone();
                let url = url.clone();
                let start = i * chunk_size;
                let end = (start + chunk_size - 1).min(total_size - 1);
                tokio::spawn(async move {
                    let mut last_err = None;
                    for retry in 0..3 {
                        let resp = client.get(&url)
                            .header("Range", format!("bytes={start}-{end}"))
                            .header("User-Agent", default_ua)
                            .timeout(std::time::Duration::from_secs(20))
                            .send()
                            .await;
                        match resp {
                            Ok(r) if r.status().is_success() || r.status() == reqwest::StatusCode::PARTIAL_CONTENT => {
                                match r.bytes().await {
                                    Ok(b) => return Ok((i, b)),
                                    Err(e) => last_err = Some(e.to_string()),
                                }
                            }
                            Ok(r) if r.status() == reqwest::StatusCode::FORBIDDEN => {
                                if let Ok(r2) = client.get(&url)
                                    .header("Range", format!("bytes={start}-{end}"))
                                    .header("User-Agent", ios_ua)
                                    .timeout(std::time::Duration::from_secs(20))
                                    .send()
                                    .await
                                {
                                    if let Ok(b) = r2.bytes().await {
                                        return Ok((i, b));
                                    }
                                }
                                last_err = Some("403 Forbidden".into());
                            }
                            Ok(r) => last_err = Some(format!("HTTP {}", r.status())),
                            Err(e) => last_err = Some(e.to_string()),
                        }
                        if retry < 2 {
                            tokio::time::sleep(std::time::Duration::from_millis(300)).await;
                        }
                    }
                    Err(anyhow!("Chunk {} failed: {:?}", i, last_err))
                })
            }).collect();

            let mut parallel_ok = true;
            let mut results = Vec::new();
            for task in tasks {
                match task.await {
                    Ok(Ok(pair)) => results.push(pair),
                    _ => {
                        parallel_ok = false;
                        break;
                    }
                }
            }

            if parallel_ok && results.len() == num_chunks as usize {
                results.sort_by_key(|(i, _)| *i);
                let mut parallel_buf = Vec::with_capacity(total_size as usize);
                for (_, bytes) in results {
                    parallel_buf.extend_from_slice(&bytes);
                }
                if parallel_buf.len() as u64 >= total_size {
                    let bytes = Bytes::from(parallel_buf);
                    let bytes_for_cache = bytes.clone();
                    let cache_dir_bg = cache_dir.clone();
                    let cache_file_bg = cache_file.clone();
                    tokio::task::spawn_blocking(move || {
                        write_and_enforce_stream_cache(&cache_dir_bg, &cache_file_bg, &bytes_for_cache);
                    });
                    return Ok((bytes, meta));
                }
            }
        }

        // Fallback: Resilient sequential chunk downloader
        let chunk_size: u64 = 512 * 1024;
        let mut start_byte: u64 = 0;
        let mut full_buf = Vec::with_capacity(if total_size > 0 { (total_size as usize).min(12 * 1024 * 1024) } else { 4 * 1024 * 1024 });

        let mut success = false;
        let mut loop_err = None;

        while total_size == 0 || start_byte < total_size {
            let end_byte = if total_size > 0 {
                (start_byte + chunk_size - 1).min(total_size - 1)
            } else {
                start_byte + chunk_size - 1
            };
            let range_header = format!("bytes={start_byte}-{end_byte}");

            let mut chunk_bytes = None;
            let mut last_err = None;

            for retry in 0..3 {
                let mut resp = client.get(&current_stream_url)
                    .header("Range", &range_header)
                    .header("User-Agent", ios_ua)
                    .timeout(std::time::Duration::from_secs(20))
                    .send()
                    .await;

                if resp.as_ref().map_or(true, |r| r.status() == reqwest::StatusCode::FORBIDDEN) {
                    resp = client.get(&current_stream_url)
                        .header("Range", &range_header)
                        .header("User-Agent", default_ua)
                        .timeout(std::time::Duration::from_secs(20))
                        .send()
                        .await;
                }

                if resp.as_ref().map_or(true, |r| matches!(r.status(), reqwest::StatusCode::FORBIDDEN | reqwest::StatusCode::GONE)) {
                    self.extractor.invalidate_stream_cache(video_id).await;
                    if let Ok(refreshed) = self.extractor.extract_stream_url(video_id, true, None).await {
                        meta = refreshed;
                        current_stream_url = meta.url.clone();
                        resp = client.get(&current_stream_url)
                            .header("Range", &range_header)
                            .header("User-Agent", ios_ua)
                            .timeout(std::time::Duration::from_secs(20))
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
                        if status == reqwest::StatusCode::OK && start_byte == 0 {
                            if let Ok(b) = r.bytes().await {
                                if !b.is_empty() {
                                    full_buf = b.to_vec();
                                    success = true;
                                    break;
                                }
                            }
                        } else if status.is_success() || status == reqwest::StatusCode::PARTIAL_CONTENT {
                            if total_size == 0 {
                                if let Some(cr) = r.headers().get("content-range").and_then(|h| h.to_str().ok()) {
                                    if let Some(slash_idx) = cr.rfind('/') {
                                        if let Ok(len) = cr[slash_idx + 1..].trim().parse::<u64>() {
                                            total_size = len;
                                        }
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

            if success {
                break;
            }

            let Some(bytes) = chunk_bytes else {
                loop_err = last_err;
                break;
            };

            if bytes.is_empty() {
                success = true;
                break;
            }

            let chunk_len = bytes.len() as u64;
            full_buf.extend_from_slice(&bytes);
            start_byte += chunk_len;

            // Cap initial burst at 12 MB (sufficient for <=11m tracks)
            const MAX_BURST_STREAM: u64 = 12 * 1024 * 1024;
            if total_size > 0 && (start_byte >= total_size || start_byte >= MAX_BURST_STREAM) {
                success = true;
                break;
            }
            if chunk_len < chunk_size && total_size == 0 {
                success = true;
                break;
            }
        }

        if !full_buf.is_empty() && (success || full_buf.len() > 256 * 1024) {
            let bytes = Bytes::from(full_buf);
            let is_complete = total_size > 0 && start_byte >= total_size;
            if is_complete {
                let bytes_for_cache = bytes.clone();
                let cache_dir_bg = cache_dir.clone();
                let cache_file_bg = cache_file.clone();
                tokio::task::spawn_blocking(move || {
                    write_and_enforce_stream_cache(&cache_dir_bg, &cache_file_bg, &bytes_for_cache);
                });
            }
            return Ok((bytes, meta));
        }

        let err_detail = loop_err.unwrap_or_else(|| "download aborted or no data".into());
        Err(anyhow!("Failed to download audio stream for video_id={video_id}: {err_detail}"))
    }

    /// Pre-buffers the next song directly into disk cache so transition is 0ms with zero RAM overhead.
    pub async fn prefetch_next_chunk(&self, next_video_id: &str) -> Result<ResolvedStream> {
        let cache_dir = resolve_app_data_dir().join("stream_cache");
        let cache_file = cache_dir.join(format!("{next_video_id}.bin"));
        if cache_file.exists() && std::fs::metadata(&cache_file).map(|m| m.len() > 32 * 1024).unwrap_or(false) {
            // Disk cache exists: use in-memory URL cache if warm, otherwise resolve without downloading bytes.
            if let Some(cached) = self.extractor.get_cached_stream_url(next_video_id).await {
                if !cached.is_expired() {
                    return Ok(cached);
                }
            }
            // URL cache cold but disk warm: resolve URL without opening stream.
            return self.extractor.extract_stream_url(next_video_id, false, None).await;
        }
        let (bytes, meta) = self.open_stream(next_video_id).await?;
        if bytes.len() <= 16 * 1024 * 1024 {
            let mut map = self.prefetched_readers.lock().unwrap();
            map.clear();
            map.insert(next_video_id.to_string(), (bytes, meta.clone()));
        }
        Ok(meta)
    }

    /// Progressive opener: waits ONLY for Chunk 0 (192 KB) before starting audio decode,
    /// while ordered non-starving tail chunks stream sequentially into buffer and disk cache.
    pub async fn open_progressive_stream(
        &self,
        video_id: &str,
    ) -> Result<(ProgressiveStreamBuffer, ResolvedStream)> {
        const FIRST_CHUNK_BYTES: u64 = 192 * 1024;
        const SECOND_CHUNK_BYTES: u64 = 256 * 1024;
        const TAIL_CHUNK_BYTES: u64 = 512 * 1024;
        const MAX_PROGRESSIVE_SIZE: u64 = 30 * 1024 * 1024;

        let mut meta = self.extractor.extract_stream_url(video_id, false, None).await?;
        let ios_ua = "com.google.ios.youtube/20.10.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X)";
        let default_ua = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/133.0.0.0 Safari/537.36";
        let client = self.extractor.http_client().clone();
        let url = meta.url.clone();

        let (chunk0, detected_total) = fetch_range_chunk_with_len(
            &client,
            &url,
            default_ua,
            ios_ua,
            0,
            FIRST_CHUNK_BYTES - 1,
        )
        .await?;

        let total_size = meta.content_length.or(detected_total).unwrap_or(0);
        if total_size == 0 || total_size > MAX_PROGRESSIVE_SIZE {
            return Err(anyhow!("Progressive unavailable for unknown/oversized stream"));
        }
        meta.content_length = Some(total_size);

        // If entire file fit in Chunk 0 (or server ignored Range and returned whole body), finalize immediately
        if chunk0.len() as u64 >= total_size {
            let buf = ProgressiveStreamBuffer::new(&[(0, total_size - 1)], total_size);
            buf.push_chunk(0, chunk0.clone());
            buf.mark_finished();
            let cache_dir = resolve_app_data_dir().join("stream_cache");
            let cache_file = cache_dir.join(format!("{video_id}.bin"));
            tokio::task::spawn_blocking(move || {
                write_and_enforce_stream_cache(&cache_dir, &cache_file, &chunk0);
            });
            return Ok((buf, meta));
        }

        let has_header = chunk0.windows(4).any(|w| w == b"moov")
            || chunk0.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]);
        if !has_header {
            return Err(anyhow!("Progressive skipped: header not in initial chunk"));
        }

        let mut ranges: Vec<(u64, u64)> = vec![(0, chunk0.len() as u64 - 1)];
        let mut cursor = chunk0.len() as u64;
        let mut first_tail = true;
        while cursor < total_size {
            let step = if first_tail {
                first_tail = false;
                SECOND_CHUNK_BYTES
            } else {
                TAIL_CHUNK_BYTES
            };
            let end = (cursor + step - 1).min(total_size - 1);
            ranges.push((cursor, end));
            cursor = end + 1;
        }

        let buf = ProgressiveStreamBuffer::new(&ranges, total_size);
        buf.push_chunk(0, chunk0);

        let bg_buf = buf.clone();
        let bg_vid = video_id.to_string();
        let extractor = self.extractor.clone();
        let active_url = Arc::new(Mutex::new(url));
        let client = client.clone();
        // Parallel tail fetch so the decoder is never starved: sequential 512KB pulls
        // with 20s timeouts let one slow chunk trip the reader's 15s wait and kill the
        // track on cdns that throttle per connection.
        const TAIL_PARALLELISM: usize = 6;
        let sem = Arc::new(tokio::sync::Semaphore::new(TAIL_PARALLELISM));
        tokio::spawn(async move {
            let mut handles = Vec::new();
            for (idx, (s, e)) in ranges.into_iter().enumerate().skip(1) {
                let sem = sem.clone();
                let client = client.clone();
                let extractor = extractor.clone();
                let active_url = active_url.clone();
                let bg_buf = bg_buf.clone();
                let bg_vid = bg_vid.clone();
                handles.push(tokio::spawn(async move {
                    let _permit = sem.acquire_owned().await.ok();
                    if bg_buf.is_failed() {
                        return;
                    }
                    let current_url = active_url.lock().unwrap().clone();
                    let mut res = fetch_range_chunk_with_len(&client, &current_url, default_ua, ios_ua, s, e).await;
                    if res.is_err() && !bg_buf.is_failed() {
                        extractor.invalidate_stream_cache(&bg_vid).await;
                        if let Ok(refreshed) = extractor.extract_stream_url(&bg_vid, true, None).await {
                            let new_url = refreshed.url.clone();
                            *active_url.lock().unwrap() = new_url.clone();
                            res = fetch_range_chunk_with_len(&client, &new_url, default_ua, ios_ua, s, e).await;
                        }
                    }
                    match res {
                        Ok((bytes, _)) => {
                            if !bg_buf.is_failed() {
                                bg_buf.push_chunk(idx, bytes);
                            }
                        }
                        Err(err) => {
                            bg_buf.mark_failed(err.to_string());
                        }
                    }
                }));
            }
            for h in handles {
                let _ = h.await;
            }
            bg_buf.mark_finished();
            if let Some(full) = bg_buf.assemble_if_complete() {
                if full.len() as u64 >= total_size && total_size > 32 * 1024 {
                    let cache_dir = resolve_app_data_dir().join("stream_cache");
                    let cache_file = cache_dir.join(format!("{bg_vid}.bin"));
                    tokio::task::spawn_blocking(move || {
                        write_and_enforce_stream_cache(&cache_dir, &cache_file, &full);
                    });
                }
            }
        });

        Ok((buf, meta))
    }

    pub fn take_prefetched(
        &self,
        video_id: &str,
    ) -> Option<(Bytes, ResolvedStream)> {
        let mut map = self.prefetched_readers.lock().unwrap();
        let (bytes, meta) = map.remove(video_id)?;
        Some((bytes, meta))
    }
}

enum AudioCommand {
    Stop,
    Play {
        bytes: Bytes,
        mime_hint: String,
        generation: u64,
        track_id: String,
        fallback_duration_secs: u32,
        reply: oneshot::Sender<Result<Option<u64>>>,
    },
    PlayProgressive {
        buffer: ProgressiveStreamBuffer,
        mime_hint: String,
        generation: u64,
        track_id: String,
        fallback_duration_secs: u32,
        reply: oneshot::Sender<Result<Option<u64>>>,
    },
    PlayLocal {
        path: std::path::PathBuf,
        generation: u64,
        track_id: String,
        fallback_duration_secs: u32,
        reply: oneshot::Sender<Result<Option<u64>>>,
    },
    ReplayCurrent {
        reply: oneshot::Sender<Result<Option<u64>>>,
    },
    TogglePause {
        reply: oneshot::Sender<bool>,
    },
    Seek {
        seconds: f32,
        reply: oneshot::Sender<Result<()>>,
    },
    SetVolume {
        volume: f32,
    },
    GetVolume {
        reply: oneshot::Sender<f32>,
    },
    SetSpeed {
        speed: f32,
    },
    QueryStatus {
        reply: oneshot::Sender<(f32, bool, bool, Option<String>, u32, bool)>,
    },
    SetDevice {
        device_name: String,
        reply: oneshot::Sender<Result<()>>,
    },
}

/// 3. `StreamPlayer`: Dedicated non-blocking audio thread managed via `tokio::sync::mpsc` channels.
pub struct StreamPlayer {
    extractor: YtMusicExtractor,
    preloader: Preloader,
    storage: StorageManager,
    downloader: DownloadManager,
    cmd_tx: mpsc::UnboundedSender<AudioCommand>,
    current_stream: Arc<RwLock<Option<ResolvedStream>>>,
    is_buffering: Arc<AtomicBool>,
    play_generation: Arc<AtomicU64>,
    prefetch_triggered_for: Arc<RwLock<std::collections::HashSet<String>>>,
    active_progressive: Arc<Mutex<Option<ProgressiveStreamBuffer>>>,
    dsp_settings: Arc<Mutex<DspSettings>>,
}

impl StreamPlayer {
    pub fn new() -> Result<Self> {
        let extractor = YtMusicExtractor::new()?;
        let preloader = Preloader::new(extractor.clone());
        let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel::<AudioCommand>();
        let app_dir = resolve_app_data_dir();
        let stream_cache_dir = app_dir.join("stream_cache");
        if let Ok(entries) = std::fs::read_dir(&stream_cache_dir) {
            for entry in entries.flatten() {
                if entry.path().extension().and_then(|ext| ext.to_str()) == Some("part") {
                    let _ = std::fs::remove_file(entry.path());
                }
            }
        }
        let storage = StorageManager::new(app_dir);
        let downloader = DownloadManager::new(extractor.clone(), storage.clone());
        let initial_settings = storage.get_settings_sync().unwrap_or_default();
        let dsp_settings = Arc::new(Mutex::new(DspSettings {
            bass_db: initial_settings.eq_bass_db,
            mid_db: initial_settings.eq_mid_db,
            treble_db: initial_settings.eq_treble_db,
            normalize: initial_settings.audio_normalization,
            crossfade_seconds: initial_settings.crossfade_seconds as f32,
            ..DspSettings::default()
        }));
        let dsp_for_thread = dsp_settings.clone();
        let play_generation = Arc::new(AtomicU64::new(0));
        let gen_for_thread = play_generation.clone();

        std::thread::Builder::new()
            .name("rmusic-stream-player".into())
            .spawn(move || {
                let open_sink_robust = || -> Option<MixerDeviceSink> {
                    if let Ok(mut h) = DeviceSinkBuilder::open_default_sink() {
                        h.log_on_drop(false);
                        return Some(h);
                    }
                    use rodio::cpal::traits::HostTrait;
                    let host = rodio::cpal::default_host();
                    if let Ok(mut devices) = host.output_devices() {
                        while let Some(dev) = devices.next() {
                            if let Ok(builder) = DeviceSinkBuilder::from_device(dev) {
                                if let Ok(mut h) = builder.open_stream() {
                                    h.log_on_drop(false);
                                    return Some(h);
                                }
                            }
                        }
                    }
                    None
                };

                let mut _sink_handle = open_sink_robust();
                let mut active_player: Option<Player> = _sink_handle
                    .as_ref()
                    .map(|h| Player::connect_new(&h.mixer()));
                let mut active_fade_handle: Option<FadeHandle> = None;
                let mut fading_players: Vec<(Player, FadeHandle)> = Vec::new();
                let mut current_speed: f32 = 1.0;
                let mut current_volume: f32 = 1.0;
                let mut active_track_id: Option<String> = None;
                let mut active_duration_secs: u32 = 0;
                let mut last_stream_data: Option<(Bytes, String, Option<u64>)> = None;
                let mut last_progressive_data: Option<(ProgressiveStreamBuffer, String)> = None;
                let mut last_local_path: Option<std::path::PathBuf> = None;

                fn run_reader_playback<R: SeekableRead + Clone + 'static>(
                    active_player: &mut Option<Player>,
                    active_fade_handle: &mut Option<FadeHandle>,
                    fading_players: &mut Vec<(Player, FadeHandle)>,
                    sink_handle: &mut Option<MixerDeviceSink>,
                    open_sink_robust: &dyn Fn() -> Option<MixerDeviceSink>,
                    dsp_ref: Arc<Mutex<DspSettings>>,
                    reader_src: R,
                    mime_hint: &str,
                    actual_len: u64,
                    speed: f32,
                    volume: f32,
                ) -> Result<Option<u64>> {
                    if sink_handle.is_none() {
                        *sink_handle = open_sink_robust();
                    }
                    let Some(sink) = sink_handle.as_ref() else {
                        return Err(anyhow!("No audio output device available"));
                    };

                    let hint = mime_hint.to_string();
                    let decode_res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        let build_decoder = |seekable: bool, use_hint: bool| {
                            let mut builder = Decoder::builder()
                                .with_data(reader_src.clone())
                                .with_gapless(true)
                                .with_seekable(seekable);
                            if actual_len > 0 {
                                builder = builder.with_byte_len(actual_len);
                            }
                            if use_hint {
                                if hint == "m4a" || hint == "mp4" || hint.contains("mp4") || hint.contains("aac") {
                                    builder = builder.with_hint("m4a").with_mime_type("audio/mp4");
                                } else if hint == "webm" || hint.contains("webm") {
                                    builder = builder.with_hint("webm").with_mime_type("audio/webm");
                                }
                            }
                            builder.build().or_else(|_| Decoder::new(reader_src.clone()))
                        };

                        let source = build_decoder(true, true)
                            .or_else(|_| build_decoder(true, false))
                            .or_else(|_| build_decoder(false, true))
                            .or_else(|_| build_decoder(false, false))?;
                        let probed_dur = rodio::Source::total_duration(&source)
                            .map(|d| d.as_secs())
                            .filter(|&s| s > 0);

                        // Smooth crossfade: trigger fade-out on previous active player and retain in mixer
                        if let Some(old_p) = active_player.take() {
                            if !old_p.empty() && !old_p.is_paused() {
                                if let Some(h) = active_fade_handle.take() {
                                    h.trigger_fade_out();
                                    fading_players.push((old_p, h));
                                } else {
                                    old_p.clear();
                                }
                            } else {
                                old_p.clear();
                            }
                        }

                        let new_p = Player::connect_new(&sink.mixer());
                        let filtered = DspFilterSource::new(source, dsp_ref);
                        let fade_h = filtered.fade_handle();
                        new_p.append(filtered);
                        new_p.set_volume(volume);
                        new_p.set_speed(speed);
                        new_p.play();

                        *active_player = Some(new_p);
                        *active_fade_handle = Some(fade_h);

                        Ok::<Option<u64>, anyhow::Error>(probed_dur)
                    }));

                    match decode_res {
                        Ok(Ok(dur)) => Ok(dur),
                        Ok(Err(e)) => {
                            *active_player = None;
                            *active_fade_handle = None;
                            *sink_handle = None;
                            Err(anyhow!("Decode error: {e}"))
                        }
                        Err(payload) => {
                            *active_player = None;
                            *active_fade_handle = None;
                            *sink_handle = None;
                            let msg = payload.downcast_ref::<&str>().map(|s| s.to_string())
                                .or_else(|| payload.downcast_ref::<String>().cloned())
                                .unwrap_or_else(|| "Decoder panicked internally".to_string());
                            Err(anyhow!("Decoder panic: {msg}"))
                        }
                    }
                }

                let run_file_playback = |active_player: &mut Option<Player>,
                                         active_fade_handle: &mut Option<FadeHandle>,
                                         fading_players: &mut Vec<(Player, FadeHandle)>,
                                         sink_handle: &mut Option<MixerDeviceSink>,
                                         path: &std::path::Path,
                                         speed: f32,
                                         volume: f32| -> Result<Option<u64>> {
                    if sink_handle.is_none() {
                        *sink_handle = open_sink_robust();
                    }
                    let Some(sink) = sink_handle.as_ref() else {
                        return Err(anyhow!("No audio output device available"));
                    };

                    let dsp_ref = dsp_for_thread.clone();
                    let path_buf = path.to_path_buf();
                    let decode_res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        let file = std::fs::File::open(&path_buf)?;
                        let len = file.metadata().map(|m| m.len()).unwrap_or(0);
                        let ext = path_buf.extension().and_then(|e| e.to_str()).unwrap_or("m4a").to_lowercase();
                        let hint = if ext == "bin" {
                            let mut header = [0u8; 12];
                            if let Ok(mut f) = std::fs::File::open(&path_buf) {
                                use std::io::Read;
                                let _ = f.read_exact(&mut header);
                            }
                            if header.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]) {
                                "webm"
                            } else {
                                "m4a"
                            }
                        } else {
                            ext.as_str()
                        };
                        let reader = std::io::BufReader::with_capacity(64 * 1024, file);
                        let source = match Decoder::builder()
                            .with_data(reader)
                            .with_hint(hint)
                            .with_seekable(true)
                            .with_byte_len(len)
                            .build()
                        {
                            Ok(s) => s,
                            Err(_) => {
                                let f2 = std::fs::File::open(&path_buf)?;
                                Decoder::new(std::io::BufReader::with_capacity(64 * 1024, f2))?
                            }
                        };
                        let probed_dur = rodio::Source::total_duration(&source)
                            .map(|d| d.as_secs())
                            .filter(|&s| s > 0);

                        // Smooth crossfade: trigger fade-out on previous active player and retain in mixer
                        if let Some(old_p) = active_player.take() {
                            if !old_p.empty() && !old_p.is_paused() {
                                if let Some(h) = active_fade_handle.take() {
                                    h.trigger_fade_out();
                                    fading_players.push((old_p, h));
                                } else {
                                    old_p.clear();
                                }
                            } else {
                                old_p.clear();
                            }
                        }

                        let new_p = Player::connect_new(&sink.mixer());
                        let filtered = DspFilterSource::new(source, dsp_ref);
                        let fade_h = filtered.fade_handle();
                        new_p.append(filtered);
                        new_p.set_volume(volume);
                        new_p.set_speed(speed);
                        new_p.play();

                        *active_player = Some(new_p);
                        *active_fade_handle = Some(fade_h);

                        Ok::<Option<u64>, anyhow::Error>(probed_dur)
                    }));

                    match decode_res {
                        Ok(Ok(dur)) => Ok(dur),
                        Ok(Err(e)) => {
                            *active_player = None;
                            *active_fade_handle = None;
                            *sink_handle = None;
                            Err(anyhow!("File decode error: {e}"))
                        }
                        Err(_) => {
                            *active_player = None;
                            *active_fade_handle = None;
                            *sink_handle = None;
                            Err(anyhow!("File decoder panic"))
                        }
                    }
                };

                while let Some(cmd) = cmd_rx.blocking_recv() {
                    fading_players.retain(|(p, _)| !p.empty());
                    match cmd {
                        AudioCommand::Stop => {
                            for (p, _) in fading_players.drain(..) {
                                p.clear();
                            }
                            if let Some(ref p) = active_player {
                                p.clear();
                                let _ = p.try_seek(Duration::ZERO);
                            }
                            active_fade_handle = None;
                            active_track_id = None;
                            active_duration_secs = 0;
                        }
                        AudioCommand::Play {
                            bytes,
                            mime_hint,
                            generation,
                            track_id,
                            fallback_duration_secs,
                            reply,
                        } => {
                            if gen_for_thread.load(Ordering::SeqCst) != generation {
                                let _ = reply.send(Err(anyhow!("Playback request superseded")));
                                continue;
                            }
                            let len = bytes.len() as u64;
                            let res = run_reader_playback(
                                &mut active_player,
                                &mut active_fade_handle,
                                &mut fading_players,
                                &mut _sink_handle,
                                &open_sink_robust,
                                dsp_for_thread.clone(),
                                std::io::Cursor::new(bytes.clone()),
                                &mime_hint,
                                len,
                                current_speed,
                                current_volume,
                            );
                            let res = match res {
                                Ok(probed_dur) => {
                                    if gen_for_thread.load(Ordering::SeqCst) != generation {
                                        if let Some(p) = active_player.take() {
                                            p.clear();
                                        }
                                        active_fade_handle = None;
                                        active_track_id = None;
                                        active_duration_secs = 0;
                                        Err(anyhow!("Playback request superseded"))
                                    } else {
                                        last_stream_data = Some((bytes, mime_hint, Some(len)));
                                        last_progressive_data = None;
                                        last_local_path = None;
                                        active_track_id = Some(track_id);
                                        active_duration_secs = probed_dur
                                            .map(|d| d as u32)
                                            .filter(|&d| d > 0)
                                            .unwrap_or(fallback_duration_secs);
                                        Ok(probed_dur)
                                    }
                                }
                                Err(e) => {
                                    active_track_id = None;
                                    active_duration_secs = 0;
                                    Err(e)
                                }
                            };
                            let _ = reply.send(res);
                        }
                        AudioCommand::PlayProgressive {
                            buffer,
                            mime_hint,
                            generation,
                            track_id,
                            fallback_duration_secs,
                            reply,
                        } => {
                            if gen_for_thread.load(Ordering::SeqCst) != generation {
                                let _ = reply.send(Err(anyhow!("Playback request superseded")));
                                continue;
                            }
                            let len = buffer.total_size();
                            let res = run_reader_playback(
                                &mut active_player,
                                &mut active_fade_handle,
                                &mut fading_players,
                                &mut _sink_handle,
                                &open_sink_robust,
                                dsp_for_thread.clone(),
                                buffer.open_reader(),
                                &mime_hint,
                                len,
                                current_speed,
                                current_volume,
                            );
                            let res = match res {
                                Ok(probed_dur) => {
                                    if gen_for_thread.load(Ordering::SeqCst) != generation {
                                        if let Some(p) = active_player.take() {
                                            p.clear();
                                        }
                                        active_fade_handle = None;
                                        active_track_id = None;
                                        active_duration_secs = 0;
                                        Err(anyhow!("Playback request superseded"))
                                    } else {
                                        last_progressive_data = Some((buffer, mime_hint));
                                        last_stream_data = None;
                                        last_local_path = None;
                                        active_track_id = Some(track_id);
                                        active_duration_secs = probed_dur
                                            .map(|d| d as u32)
                                            .filter(|&d| d > 0)
                                            .unwrap_or(fallback_duration_secs);
                                        Ok(probed_dur)
                                    }
                                }
                                Err(e) => {
                                    active_track_id = None;
                                    active_duration_secs = 0;
                                    Err(e)
                                }
                            };
                            let _ = reply.send(res);
                        }
                        AudioCommand::PlayLocal {
                            path,
                            generation,
                            track_id,
                            fallback_duration_secs,
                            reply,
                        } => {
                            if gen_for_thread.load(Ordering::SeqCst) != generation {
                                let _ = reply.send(Err(anyhow!("Playback request superseded")));
                                continue;
                            }
                            let res = run_file_playback(&mut active_player, &mut active_fade_handle, &mut fading_players, &mut _sink_handle, &path, current_speed, current_volume);
                            let res = match res {
                                Ok(probed_dur) => {
                                    if gen_for_thread.load(Ordering::SeqCst) != generation {
                                        if let Some(p) = active_player.take() {
                                            p.clear();
                                        }
                                        active_fade_handle = None;
                                        active_track_id = None;
                                        active_duration_secs = 0;
                                        Err(anyhow!("Playback request superseded"))
                                    } else {
                                        last_local_path = Some(path);
                                        last_stream_data = None;
                                        last_progressive_data = None;
                                        active_track_id = Some(track_id);
                                        active_duration_secs = probed_dur
                                            .map(|d| d as u32)
                                            .filter(|&d| d > 0)
                                            .unwrap_or(fallback_duration_secs);
                                        Ok(probed_dur)
                                    }
                                }
                                Err(e) => {
                                    active_track_id = None;
                                    active_duration_secs = 0;
                                    Err(e)
                                }
                            };
                            let _ = reply.send(res);
                        }
                        AudioCommand::ReplayCurrent { reply } => {
                            if let Some(ref path) = last_local_path {
                                let res = run_file_playback(&mut active_player, &mut active_fade_handle, &mut fading_players, &mut _sink_handle, path, current_speed, current_volume);
                                let _ = reply.send(res);
                            } else if let Some((ref buffer, ref hint)) = last_progressive_data {
                                let len = buffer.total_size();
                                let res = run_reader_playback(
                                    &mut active_player,
                                    &mut active_fade_handle,
                                    &mut fading_players,
                                    &mut _sink_handle,
                                    &open_sink_robust,
                                    dsp_for_thread.clone(),
                                    buffer.open_reader(),
                                    hint,
                                    len,
                                    current_speed,
                                    current_volume,
                                );
                                let _ = reply.send(res);
                            } else if let Some((ref bytes, ref hint, len)) = last_stream_data {
                                let actual_len = len.unwrap_or(bytes.len() as u64);
                                let res = run_reader_playback(
                                    &mut active_player,
                                    &mut active_fade_handle,
                                    &mut fading_players,
                                    &mut _sink_handle,
                                    &open_sink_robust,
                                    dsp_for_thread.clone(),
                                    std::io::Cursor::new(bytes.clone()),
                                    hint,
                                    actual_len,
                                    current_speed,
                                    current_volume,
                                );
                                let _ = reply.send(res);
                            } else {
                                let _ = reply.send(Err(anyhow!("No active track to replay")));
                            }
                        }
                        AudioCommand::TogglePause { reply } => {
                            let playing = if let Some(ref p) = active_player {
                                if p.is_paused() {
                                    p.play();
                                    true
                                } else {
                                    p.pause();
                                    false
                                }
                            } else {
                                false
                            };
                            let _ = reply.send(playing);
                        }
                        AudioCommand::Seek { seconds, reply } => {
                            if let Some(ref p) = active_player {
                                let res = p
                                    .try_seek(Duration::from_secs_f32(seconds.max(0.0)))
                                    .map_err(|e| anyhow!("Seek failed: {e}"));
                                let _ = reply.send(res);
                            } else {
                                let _ = reply.send(Err(anyhow!("No audio player active")));
                            }
                        }
                        AudioCommand::SetVolume { volume } => {
                            current_volume = volume.clamp(0.0, 1.0);
                            if let Some(ref p) = active_player {
                                p.set_volume(current_volume);
                            }
                            for (p, _) in &fading_players {
                                p.set_volume(current_volume);
                            }
                        }
                        AudioCommand::GetVolume { reply } => {
                            let _ = reply.send(current_volume);
                        }
                        AudioCommand::SetSpeed { speed } => {
                            let s = speed.clamp(0.25, 3.0);
                            current_speed = s;
                            if let Some(ref p) = active_player {
                                p.set_speed(s);
                            }
                        }
                        AudioCommand::SetDevice { device_name, reply } => {
                            use rodio::cpal::traits::HostTrait;
                            use rodio::DeviceTrait;
                            let host = rodio::cpal::default_host();
                            let mut found = false;
                            if let Ok(devices) = host.output_devices() {
                                for d in devices {
                                    if let Ok(desc) = d.description() {
                                        if desc.name() == device_name {
                                            if let Ok(builder) = DeviceSinkBuilder::from_device(d) {
                                                if let Ok(mut h) = builder.open_stream() {
                                                    h.log_on_drop(false);
                                                    active_player = Some(Player::connect_new(&h.mixer()));
                                                    active_fade_handle = None;
                                                    fading_players.clear();
                                                    _sink_handle = Some(h);
                                                    found = true;
                                                    break;
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            if found {
                                let _ = reply.send(Ok(()));
                            } else {
                                let _ = reply.send(Err(anyhow!("Device not found: {device_name}")));
                            }
                        }
                        AudioCommand::QueryStatus { reply } => {
                            let status = if let Some(ref p) = active_player {
                                let is_empty = p.empty();
                                let pos = if is_empty { 0.0 } else { p.get_pos().as_secs_f32() };
                                let ended_cleanly = !is_empty
                                    || last_progressive_data
                                        .as_ref()
                                        .map(|(b, _)| b.is_finished() || b.is_failed())
                                        .unwrap_or(true);
                                (pos, !p.is_paused() && !is_empty, is_empty, active_track_id.clone(), active_duration_secs, ended_cleanly)
                            } else {
                                (0.0, false, true, None, 0, true)
                            };
                            let _ = reply.send(status);
                        }
                    }
                }
            })?;

        // Background session auto-renewal: keeps Google YouTube Music cookies warm
        let ext_renew = extractor.clone();
        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            handle.spawn(async move {
                let mut interval = tokio::time::interval(Duration::from_secs(20 * 60));
                loop {
                    interval.tick().await;
                    if ext_renew.get_auth_cookie().is_some() {
                        let _ = tokio::time::timeout(Duration::from_secs(30), ext_renew.renew_session()).await;
                    }
                }
            });
        } else {
            std::thread::Builder::new()
                .name("rmusic-session-renew".into())
                .spawn(move || {
                    if let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() {
                        rt.block_on(async move {
                            let mut interval = tokio::time::interval(Duration::from_secs(20 * 60));
                            loop {
                            interval.tick().await;
                            if ext_renew.get_auth_cookie().is_some() {
                                let _ = tokio::time::timeout(Duration::from_secs(30), ext_renew.renew_session()).await;
                            }
                            }
                        });
                    }
                })
                .ok();
        }

        Ok(Self {
            extractor,
            preloader,
            storage,
            downloader,
            cmd_tx,
            current_stream: Arc::new(RwLock::new(None)),
            is_buffering: Arc::new(AtomicBool::new(false)),
            play_generation,
            prefetch_triggered_for: Arc::new(RwLock::new(std::collections::HashSet::new())),
            active_progressive: Arc::new(Mutex::new(None)),
            dsp_settings,
        })
    }

    pub fn get_dsp_settings(&self) -> DspSettings {
        *self.dsp_settings.lock().unwrap()
    }

    pub fn set_equalizer(&self, bass_db: f32, mid_db: f32, treble_db: f32) {
        let b = bass_db.clamp(-12.0, 12.0);
        let m = mid_db.clamp(-12.0, 12.0);
        let t = treble_db.clamp(-12.0, 12.0);
        {
            let mut s = self.dsp_settings.lock().unwrap();
            s.bass_db = b;
            s.mid_db = m;
            s.treble_db = t;
        }
        let storage = self.storage.clone();
        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            handle.spawn(async move {
                let mut s = storage.get_settings().await;
                s.eq_bass_db = b;
                s.eq_mid_db = m;
                s.eq_treble_db = t;
                let _ = storage.update_settings(s).await;
            });
        } else {
            std::thread::spawn(move || {
                if let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() {
                    rt.block_on(async move {
                        let mut s = storage.get_settings().await;
                        s.eq_bass_db = b;
                        s.eq_mid_db = m;
                        s.eq_treble_db = t;
                        let _ = storage.update_settings(s).await;
                    });
                }
            });
        }
    }

    pub fn set_graphic_equalizer(&self, bands: Vec<f32>, preamp_db: f32) {
        let mut s = self.dsp_settings.lock().unwrap();
        for (dst, value) in s.eq_bands.iter_mut().zip(bands.into_iter()) {
            *dst = value.clamp(-12.0, 12.0);
        }
        s.preamp_db = preamp_db.clamp(-12.0, 12.0);
    }

    pub fn set_dsp_options(&self, eq_enabled: bool, auto_headroom: bool, crossfeed: f32, balance: f32) {
        let mut s = self.dsp_settings.lock().unwrap();
        s.eq_enabled = eq_enabled;
        s.auto_headroom = auto_headroom;
        s.crossfeed = crossfeed.clamp(0.0, 1.0);
        s.balance = balance.clamp(-1.0, 1.0);
    }

    pub fn set_audio_normalization(&self, enabled: bool) {
        {
            let mut s = self.dsp_settings.lock().unwrap();
            s.normalize = enabled;
        }
        let storage = self.storage.clone();
        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            handle.spawn(async move {
                let mut s = storage.get_settings().await;
                s.audio_normalization = enabled;
                let _ = storage.update_settings(s).await;
            });
        } else {
            std::thread::spawn(move || {
                if let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() {
                    rt.block_on(async move {
                        let mut s = storage.get_settings().await;
                        s.audio_normalization = enabled;
                        let _ = storage.update_settings(s).await;
                    });
                }
            });
        }
    }

    pub fn set_crossfade(&self, seconds: f32) {
        let s_clamped = seconds.clamp(0.0, 15.0);
        {
            let mut s = self.dsp_settings.lock().unwrap();
            s.crossfade_seconds = s_clamped;
        }
        let storage = self.storage.clone();
        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            handle.spawn(async move {
                let mut s = storage.get_settings().await;
                s.crossfade_seconds = s_clamped.round() as u32;
                let _ = storage.update_settings(s).await;
            });
        } else {
            std::thread::spawn(move || {
                if let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() {
                    rt.block_on(async move {
                        let mut s = storage.get_settings().await;
                        s.crossfade_seconds = s_clamped.round() as u32;
                        let _ = storage.update_settings(s).await;
                    });
                }
            });
        }
    }

    pub fn get_audio_devices(&self) -> Vec<AudioDeviceInfo> {
        use rodio::cpal::traits::HostTrait;
        use rodio::DeviceTrait;
        let host = rodio::cpal::default_host();
        let default_name = host.default_output_device().and_then(|d| d.description().ok()).map(|desc| desc.name().to_string());
        let mut result = Vec::new();
        if let Ok(devices) = host.output_devices() {
            for d in devices {
                if let Ok(desc) = d.description() {
                    let d_name = desc.name().to_string();
                    let is_default = default_name.as_ref().map(|n| n == &d_name).unwrap_or(false);
                    if !result.iter().any(|existing: &AudioDeviceInfo| existing.name == d_name) {
                        result.push(AudioDeviceInfo {
                            name: d_name,
                            is_default,
                        });
                    }
                }
            }
        }
        result
    }

    pub async fn set_audio_device(&self, device_name: &str) -> Result<()> {
        let (tx, rx) = oneshot::channel();
        self.cmd_tx.send(AudioCommand::SetDevice {
            device_name: device_name.to_string(),
            reply: tx,
        }).map_err(|_| anyhow!("Audio thread terminated"))?;
        rx.await.context("Audio thread dropped reply")?
    }

    pub fn extractor(&self) -> &YtMusicExtractor {
        &self.extractor
    }

    pub fn preloader(&self) -> &Preloader {
        &self.preloader
    }

    pub fn storage(&self) -> &StorageManager {
        &self.storage
    }

    pub fn downloader(&self) -> &DownloadManager {
        &self.downloader
    }

    pub async fn current_stream(&self) -> Option<ResolvedStream> {
        self.current_stream.read().await.clone()
    }

    pub async fn fade_out_and_pause(&self, duration_secs: f32) {
        // Restore volume after stopping, otherwise the next play is silent
        // (audio thread keeps current_volume = 0 from the fade).
        let (tx, rx) = oneshot::channel();
        let _ = self.cmd_tx.send(AudioCommand::GetVolume { reply: tx });
        let restore = rx.await.unwrap_or(1.0).max(0.01);
        let steps = 20;
        let sleep_step = Duration::from_secs_f32(duration_secs.max(0.5) / steps as f32);
        for i in (0..=steps).rev() {
            let vol = i as f32 / steps as f32;
            let _ = self.cmd_tx.send(AudioCommand::SetVolume { volume: vol });
            tokio::time::sleep(sleep_step).await;
        }
        let _ = self.cmd_tx.send(AudioCommand::Stop);
        self.cmd_tx.send(AudioCommand::SetVolume { volume: restore }).ok();
    }

    #[inline]
    fn is_stale(&self, generation: u64) -> bool {
        self.play_generation.load(Ordering::SeqCst) != generation
    }

    pub async fn stop(&self) {
        self.play_generation.fetch_add(1, Ordering::SeqCst);
        if let Some(prev) = self.active_progressive.lock().unwrap().take() {
            prev.mark_failed("Playback stopped".to_string());
        }
        self.is_buffering.store(false, Ordering::SeqCst);
        *self.current_stream.write().await = None;
        let _ = self.cmd_tx.send(AudioCommand::Stop);
    }

    /// Pre-resolve stream URL for `video_id` into the in-memory cache so subsequent open_stream is instant.
    /// Delegates to Preloader since that's where the extractor cache lives.
    pub async fn preresolve_url(&self, video_id: &str) -> Result<ResolvedStream> {
        self.preloader.preresolve_url(video_id).await
    }

    /// Play a track by `video_id`. Checks for offline downloaded file first for 0ms start, otherwise streams.
    pub async fn play_track(&self, video_id: &str) -> Result<ResolvedStream> {
        let generation = self.play_generation.fetch_add(1, Ordering::SeqCst) + 1;
        if let Some(prev) = self.active_progressive.lock().unwrap().take() {
            prev.mark_failed("Playback request superseded".to_string());
        }

        // Smart Offline Playback Routing
        if let Some(offline_path) = self.downloader.find_offline_file(video_id) {
            if self.is_stale(generation) {
                return Err(anyhow!("Playback request superseded"));
            }
            self.is_buffering.store(false, Ordering::SeqCst);
            self.prefetch_triggered_for.write().await.clear();

            let offline_info = self.storage.get_offline_track(video_id).await;
            let fallback_duration = offline_info.as_ref().map(|i| i.duration_secs as u32).unwrap_or(0);
            if self.is_stale(generation) {
                return Err(anyhow!("Playback request superseded"));
            }

            let (tx, rx) = oneshot::channel();
            if self.cmd_tx
                .send(AudioCommand::PlayLocal {
                    path: offline_path.clone(),
                    generation,
                    track_id: video_id.to_string(),
                    fallback_duration_secs: fallback_duration,
                    reply: tx,
                })
                .is_ok()
            {
                match rx.await {
                    Ok(Ok(probed_dur)) => {
                        if self.is_stale(generation) {
                            return Err(anyhow!("Playback request superseded"));
                        }
                        let size = std::fs::metadata(&offline_path).ok().map(|m| m.len());
                        let (title, artist, mut duration_secs, thumbnail_url) = if let Some(info) = offline_info {
                            (info.title, info.artist, info.duration_secs as u32, info.local_cover_path.unwrap_or_default())
                        } else {
                            (String::new(), String::new(), 0, String::new())
                        };
                        if duration_secs == 0 {
                            if let Some(d) = probed_dur {
                                duration_secs = d as u32;
                            }
                        }
                        let meta = ResolvedStream {
                            video_id: video_id.to_string(),
                            url: offline_path.to_string_lossy().to_string(),
                            itag: 0,
                            mime_hint: offline_path.extension().and_then(|e| e.to_str()).unwrap_or("m4a").to_string(),
                            bitrate: 256000,
                            content_length: size,
                            expires_at: u64::MAX,
                            duration_secs,
                            title,
                            artist,
                            thumbnail_url,
                            is_local: true,
                            canvas_url: None,
                        };

                        *self.current_stream.write().await = Some(meta.clone());
                        if let Some(next_id) = self.preloader.next_after(video_id).await {
                            if next_id != video_id {
                                self.prefetch_triggered_for.write().await.insert(next_id.clone());
                                let preloader = self.preloader.clone();
                                tokio::spawn(async move {
                                    tokio::time::sleep(Duration::from_millis(600)).await;
                                    let _ = preloader.prefetch_next_chunk(&next_id).await;
                                });
                            }
                        }
                        return Ok(meta);
                    }
                    Ok(Err(e)) if self.is_stale(generation) || e.to_string().contains("superseded") => {
                        return Err(anyhow!("Playback request superseded"));
                    }
                    _ => {
                        // Corrupted or truncated local file! Delete it and seamlessly fall back to stream!
                        eprintln!("[core-player] Failed to play offline file {:?}, deleting broken file and falling back to streaming...", offline_path);
                        let _ = std::fs::remove_file(&offline_path);
                        let _ = self.storage.remove_offline_track(video_id).await;
                    }
                }
            }
        }

        if self.is_stale(generation) {
            return Err(anyhow!("Playback request superseded"));
        }

        // 0. Zero-Copy Disk Stream Cache Hit: if already cached in stream_cache, play directly from disk!
        let cache_file = resolve_app_data_dir().join("stream_cache").join(format!("{video_id}.bin"));
        if let Ok(m) = std::fs::metadata(&cache_file) {
            if m.len() > 32 * 1024 {
                self.is_buffering.store(false, Ordering::SeqCst);
                self.prefetch_triggered_for.write().await.clear();
                let cached_meta = self.extractor.get_cached_stream_url(video_id).await;
                let fallback_duration = cached_meta
                    .as_ref()
                    .map(|c| c.duration_secs)
                    .filter(|&d| d > 0)
                    .unwrap_or_else(|| ((m.len() * 8) / 128000) as u32);
                if self.is_stale(generation) {
                    return Err(anyhow!("Playback request superseded"));
                }
                let (tx, rx) = oneshot::channel();
                if self.cmd_tx.send(AudioCommand::PlayLocal {
                    path: cache_file.clone(),
                    generation,
                    track_id: video_id.to_string(),
                    fallback_duration_secs: fallback_duration,
                    reply: tx,
                }).is_ok() {
                    match rx.await {
                        Ok(Ok(probed_dur)) => {
                            if self.is_stale(generation) {
                                return Err(anyhow!("Playback request superseded"));
                            }
                            // Instant 0ms cache return: avoid blocking audio playback thread on network call
                            let mut meta = cached_meta.unwrap_or(ResolvedStream {
                                video_id: video_id.to_string(),
                                url: cache_file.to_string_lossy().to_string(),
                                itag: 140,
                                mime_hint: "m4a".to_string(),
                                bitrate: 128000,
                                content_length: Some(m.len()),
                                expires_at: u64::MAX,
                                duration_secs: 0,
                                title: String::new(),
                                artist: String::new(),
                                thumbnail_url: String::new(),
                                is_local: false,
                                canvas_url: None,
                            });
                            if meta.duration_secs == 0 {
                                meta.duration_secs = probed_dur
                                    .unwrap_or_else(|| (m.len() * 8) / (meta.bitrate.max(128000) as u64)) as u32;
                            }
                            *self.current_stream.write().await = Some(meta.clone());
                            if let Some(next_id) = self.preloader.next_after(video_id).await {
                                if next_id != video_id {
                                    self.prefetch_triggered_for.write().await.insert(next_id.clone());
                                    let preloader = self.preloader.clone();
                                    tokio::spawn(async move {
                                        tokio::time::sleep(Duration::from_millis(600)).await;
                                        let _ = preloader.prefetch_next_chunk(&next_id).await;
                                    });
                                }
                            }
                            return Ok(meta);
                        }
                        Ok(Err(e)) if self.is_stale(generation) || e.to_string().contains("superseded") => {
                            return Err(anyhow!("Playback request superseded"));
                        }
                        _ => {
                            let _ = std::fs::remove_file(&cache_file);
                        }
                    }
                }
            }
        }

        if self.is_stale(generation) {
            return Err(anyhow!("Playback request superseded"));
        }

        self.is_buffering.store(true, Ordering::SeqCst);
        self.prefetch_triggered_for.write().await.clear();

        enum StreamSource {
            Full(Bytes, ResolvedStream),
            Progressive(ProgressiveStreamBuffer, ResolvedStream),
        }

        let source_res = if let Some((prefetched, meta)) = self.preloader.take_prefetched(video_id) {
            Ok(StreamSource::Full(prefetched, meta))
        } else {
            match self.preloader.open_progressive_stream(video_id).await {
                Ok((prog, meta)) => Ok(StreamSource::Progressive(prog, meta)),
                Err(_) => {
                    if self.is_stale(generation) {
                        Err(anyhow!("Playback request superseded"))
                    } else {
                        self.preloader.open_stream(video_id).await.map(|(b, m)| StreamSource::Full(b, m))
                    }
                }
            }
        };

        let stream_source = match source_res {
            Ok(s) => s,
            Err(e) => {
                if !self.is_stale(generation) {
                    self.is_buffering.store(false, Ordering::SeqCst);
                }
                return Err(e);
            }
        };

        if self.is_stale(generation) {
            if let StreamSource::Progressive(buffer, _) = stream_source {
                buffer.mark_failed("Playback request superseded".to_string());
            }
            return Err(anyhow!("Playback request superseded"));
        }

        // Pre-resolve only URL metadata for next track so active stream tail bandwidth stays uncontended
        if let Some(next_id) = self.preloader.next_after(video_id).await {
            if next_id != video_id {
                let preloader = self.preloader.clone();
                tokio::spawn(async move {
                    let _ = preloader.preresolve_url(&next_id).await;
                });
            }
        }

        let meta = match &stream_source {
            StreamSource::Full(_, m) | StreamSource::Progressive(_, m) => m.clone(),
        };
        let fallback_duration = if meta.duration_secs > 0 {
            meta.duration_secs
        } else {
            meta.content_length
                .map(|len| ((len * 8) / (meta.bitrate.max(128000) as u64)) as u32)
                .unwrap_or(0)
        };
        let (tx, rx) = oneshot::channel();
        let sent_ok = match stream_source {
            StreamSource::Progressive(buffer, _) => {
                *self.active_progressive.lock().unwrap() = Some(buffer.clone());
                self.cmd_tx.send(AudioCommand::PlayProgressive {
                    buffer,
                    mime_hint: meta.mime_hint.clone(),
                    generation,
                    track_id: video_id.to_string(),
                    fallback_duration_secs: fallback_duration,
                    reply: tx,
                }).is_ok()
            },
            StreamSource::Full(bytes, _) => self.cmd_tx.send(AudioCommand::Play {
                bytes,
                mime_hint: meta.mime_hint.clone(),
                generation,
                track_id: video_id.to_string(),
                fallback_duration_secs: fallback_duration,
                reply: tx,
            }).is_ok(),
        };
        if !sent_ok {
            if !self.is_stale(generation) {
                self.is_buffering.store(false, Ordering::SeqCst);
            }
            return Err(anyhow!("Audio thread terminated"));
        }

        let mut play_res = rx.await.context("Audio thread dropped reply")?;
        if self.is_stale(generation) {
            return Err(anyhow!("Playback request superseded"));
        }

        let mut final_meta = meta;
        if play_res.is_err() && !self.is_stale(generation) {
            if let Some(prev) = self.active_progressive.lock().unwrap().take() {
                prev.mark_failed("Retrying full stream".to_string());
            }
            // Corrupted cache or expired stream: purge cache, force fresh URL extraction, and retry once
            let cache_file = resolve_app_data_dir().join("stream_cache").join(format!("{video_id}.bin"));
            let _ = std::fs::remove_file(&cache_file);
            let _ = self.extractor.extract_stream_url(video_id, true, None).await;
            if self.is_stale(generation) {
                return Err(anyhow!("Playback request superseded"));
            }
            if let Ok((fresh_bytes, fresh_meta)) = self.preloader.open_stream(video_id).await {
                if self.is_stale(generation) {
                    return Err(anyhow!("Playback request superseded"));
                }
                let retry_fallback_dur = if fresh_meta.duration_secs > 0 {
                    fresh_meta.duration_secs
                } else {
                    fresh_meta.content_length
                        .map(|len| ((len * 8) / (fresh_meta.bitrate.max(128000) as u64)) as u32)
                        .unwrap_or(0)
                };
                let (tx2, rx2) = oneshot::channel();
                if self
                    .cmd_tx
                    .send(AudioCommand::Play {
                        bytes: fresh_bytes,
                        mime_hint: fresh_meta.mime_hint.clone(),
                        generation,
                        track_id: video_id.to_string(),
                        fallback_duration_secs: retry_fallback_dur,
                        reply: tx2,
                    })
                    .is_ok()
                {
                    if let Ok(res2) = rx2.await {
                        play_res = res2;
                        final_meta = fresh_meta;
                    }
                }
            }
        }
        if self.is_stale(generation) {
            return Err(anyhow!("Playback request superseded"));
        }
        self.is_buffering.store(false, Ordering::SeqCst);
        let mut probed_dur = match play_res {
            Ok(d) => d,
            Err(e) => return Err(e),
        };

        if final_meta.duration_secs == 0 {
            if let Some(d) = probed_dur.take() {
                final_meta.duration_secs = d as u32;
            } else if let Some(len) = final_meta.content_length {
                final_meta.duration_secs = ((len * 8) / (final_meta.bitrate.max(128000) as u64)) as u32;
            }
        }
        *self.current_stream.write().await = Some(final_meta.clone());
        Ok(final_meta)
    }

    pub async fn play_local(&self, path: std::path::PathBuf, mut meta: ResolvedStream) -> Result<ResolvedStream> {
        let generation = self.play_generation.fetch_add(1, Ordering::SeqCst) + 1;
        if let Some(prev) = self.active_progressive.lock().unwrap().take() {
            prev.mark_failed("Playback request superseded".to_string());
        }
        self.is_buffering.store(false, Ordering::SeqCst);
        self.prefetch_triggered_for.write().await.clear();

        let (tx, rx) = oneshot::channel();
        self.cmd_tx
            .send(AudioCommand::PlayLocal {
                path,
                generation,
                track_id: meta.video_id.clone(),
                fallback_duration_secs: meta.duration_secs,
                reply: tx,
            })
            .map_err(|_| anyhow!("Audio thread terminated"))?;

        let probed_dur = rx.await.context("Audio thread dropped reply")??;
        if self.is_stale(generation) {
            return Err(anyhow!("Playback request superseded"));
        }
        if meta.duration_secs == 0 {
            if let Some(d) = probed_dur {
                meta.duration_secs = d as u32;
            }
        }

        *self.current_stream.write().await = Some(meta.clone());
        Ok(meta)
    }

    pub async fn replay_current(&self) -> Result<()> {
        let (tx, rx) = oneshot::channel();
        self.cmd_tx
            .send(AudioCommand::ReplayCurrent { reply: tx })
            .map_err(|_| anyhow!("Audio thread terminated"))?;
        rx.await.context("Audio thread dropped reply")??;
        Ok(())
    }

    pub async fn fetch_radio_tracks(&self, video_id: &str) -> Result<Vec<TrackInfo>> {
        let res = self.extractor.rp.read().await.query().music_radio_track(video_id).await?;
        let tracks = res
            .items
            .into_iter()
            .filter(|t| YtMusicExtractor::is_music_track_candidate(&t.name, t.duration.unwrap_or(0)))
            .take(20)
            .map(|t| {
                let raw_artist = t
                    .artists
                    .first()
                    .map(|a| a.name.clone())
                    .unwrap_or_else(|| "Unknown Artist".into());
                let (title, artist) = YtMusicExtractor::clean_video_track_title(&t.name, &raw_artist);
                TrackInfo {
                    id: t.id,
                    title,
                    artist,
                    artist_id: t.artists.first().and_then(|a| a.id.clone()).or(t.artist_id),
                    album: t.album.as_ref().map(|a| a.name.clone()),
                    album_id: t.album.as_ref().map(|a| a.id.clone()),
                    duration_secs: t.duration.unwrap_or(0),
                    thumbnail_url: t
                        .cover
                        .into_iter()
                        .max_by_key(|c| c.width)
                        .map(|c| c.url)
                        .unwrap_or_default(),
                }
            })
            .collect();
        Ok(tracks)
    }

    pub async fn set_quality_preference(&self, quality: String) {
        self.extractor.set_quality_preference(quality).await;
    }

    pub async fn toggle_play_pause(&self) -> Result<bool> {
        let (tx, rx) = oneshot::channel();
        self.cmd_tx
            .send(AudioCommand::TogglePause { reply: tx })
            .map_err(|_| anyhow!("Audio thread terminated"))?;
        Ok(rx.await?)
    }

    pub async fn seek_to(&self, seconds: f32) -> Result<()> {
        let (tx, rx) = oneshot::channel();
        self.cmd_tx
            .send(AudioCommand::Seek { seconds, reply: tx })
            .map_err(|_| anyhow!("Audio thread terminated"))?;
        rx.await?
    }

    pub fn set_volume(&self, volume: f32) {
        let _ = self.cmd_tx.send(AudioCommand::SetVolume { volume });
    }

    pub fn set_speed(&self, speed: f32) {
        let _ = self.cmd_tx.send(AudioCommand::SetSpeed { speed });
    }

    pub async fn set_queue(&self, video_ids: Vec<String>) {
        self.preloader.set_queue(video_ids).await;
        if let Some(current) = self.current_stream.read().await.as_ref() {
            if let Some(next_id) = self.preloader.next_after(&current.video_id).await {
                let preloader = self.preloader.clone();
                tokio::spawn(async move {
                    let _ = preloader.preresolve_url(&next_id).await;
                });
            }
        }
    }

    /// Called by the throttled Tauri ticker (5-10Hz) to emit `player://state-update` and trigger 15s gapless prefetch.
    pub async fn poll_state(&self) -> Option<PlayerStateUpdate> {
        let (tx, rx) = oneshot::channel();
        self.cmd_tx
            .send(AudioCommand::QueryStatus { reply: tx })
            .ok()?;
        let (position_secs, is_playing, is_empty, active_track_id, active_duration_secs, ended_cleanly) = rx.await.ok()?;
        let had_active_track = active_track_id.is_some();

        let current = self.current_stream.read().await.clone();
        let (track_id, duration_secs, stream_itag) = match current {
            Some(c) => {
                let dur = if c.duration_secs > 0 {
                    c.duration_secs as f32
                } else {
                    active_duration_secs as f32
                };
                (c.video_id, dur, c.itag)
            }
            None => (active_track_id?, active_duration_secs as f32, 0),
        };

        // Distinguish a genuinely-finished source from a dead one. A clean end only
        // happens when the decoder read the last byte (buffer marked finished); a
        // mid-track failure (chunk timeout / decode error / CDN 403) leaves the
        // buffer unfilled — forcing the frontend to advance there turns every
        // network hiccup into an auto-skip. QueryStatus is empty in both cases, so
        // this must be told apart in the audio thread (it owns the buffer state).
        let is_ended = if is_empty && had_active_track {
            ended_cleanly
        } else {
            (!is_playing && duration_secs > 5.0 && position_secs >= (duration_secs - 3.0).max(duration_secs * 0.95))
                || (duration_secs > 5.0 && position_secs >= duration_secs - 0.75)
        };
        let remaining = duration_secs - position_secs;

        if is_playing && duration_secs > 0.0 && remaining <= 15.0 && remaining > 0.0 {
            // Prefetch up to 3 upcoming tracks: skipping ahead fast should never
            // land on an un-resolved URL.
            for next_id in self.preloader.next_n_after(&track_id, 3).await {
                if next_id == track_id {
                    continue;
                }
                let already_prefetched = self.prefetch_triggered_for.read().await.contains(&next_id);
                if !already_prefetched {
                    self.prefetch_triggered_for.write().await.insert(next_id.clone());
                    let preloader = self.preloader.clone();
                    tokio::spawn(async move {
                        let _ = preloader.prefetch_next_chunk(&next_id).await;
                    });
                }
            }
        }

        Some(PlayerStateUpdate {
            track_id,
            position_secs,
            duration_secs,
            is_playing,
            is_buffering: self.is_buffering.load(Ordering::SeqCst),
            stream_itag,
            prefetched_next_id: self.prefetch_triggered_for.read().await.iter().next().cloned(),
            is_ended,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{prune_dir_lru, ProgressiveStreamBuffer};
    use bytes::Bytes;
    use std::io::{Read, Seek, SeekFrom};

    #[test]
    fn prune_dir_lru_evicts_oldest_until_under_limit() {
        let dir = std::env::temp_dir().join(format!("rmusic_lru_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("old.bin"), vec![1u8; 60]).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(30));
        std::fs::write(dir.join("new.bin"), vec![2u8; 60]).unwrap();
        prune_dir_lru(&dir, 80);
        assert!(!dir.join("old.bin").exists());
        assert!(dir.join("new.bin").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn progressive_reader_streams_seeks_and_waits_for_chunks() {
        let buf = ProgressiveStreamBuffer::new(&[(0, 4), (5, 9)], 10);
        buf.push_chunk(0, Bytes::from_static(b"hello"));

        let writer = buf.clone();
        let t = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(25));
            writer.push_chunk(1, Bytes::from_static(b"world"));
            writer.mark_finished();
        });

        let mut reader = buf.open_reader();
        let mut all = [0u8; 10];
        reader.read_exact(&mut all).unwrap();
        assert_eq!(&all, b"helloworld");

        assert_eq!(reader.seek(SeekFrom::End(-3)).unwrap(), 7);
        let mut tail = [0u8; 3];
        reader.read_exact(&mut tail).unwrap();
        assert_eq!(&tail, b"rld");

        assert_eq!(reader.seek(SeekFrom::Start(2)).unwrap(), 2);
        let mut mid = [0u8; 4];
        reader.read_exact(&mut mid).unwrap();
        assert_eq!(&mid, b"llow");

        assert_eq!(reader.seek(SeekFrom::End(0)).unwrap(), 10);
        let mut eof = [0u8; 2];
        assert_eq!(reader.read(&mut eof).unwrap(), 0);
        assert!(buf.assemble_if_complete().is_some());
        t.join().unwrap();
    }

    #[test]
    fn progressive_reader_propagates_failure() {
        let buf = ProgressiveStreamBuffer::new(&[(0, 3), (4, 7)], 8);
        buf.push_chunk(0, Bytes::from_static(b"abcd"));
        buf.mark_failed("network lost".to_string());
        let mut reader = buf.open_reader();
        let mut head = [0u8; 4];
        reader.read_exact(&mut head).unwrap();
        let mut rest = [0u8; 4];
        let err = reader.read(&mut rest).unwrap_err();
        assert!(err.to_string().contains("network lost"));
    }

    #[test]
    fn progressive_reader_unblocks_immediately_when_superseded() {
        let buf = ProgressiveStreamBuffer::new(&[(0, 3), (4, 7)], 8);
        buf.push_chunk(0, Bytes::from_static(b"abcd"));
        let canceller = buf.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(20));
            canceller.mark_failed("Playback request superseded".to_string());
        });
        let start = std::time::Instant::now();
        let mut reader = buf.open_reader();
        let mut head = [0u8; 4];
        reader.read_exact(&mut head).unwrap();
        let mut rest = [0u8; 4];
        let err = reader.read(&mut rest).unwrap_err();
        assert!(err.to_string().contains("superseded"));
        assert!(start.elapsed() < std::time::Duration::from_millis(500));
    }

    #[test]
    fn progressive_buffer_streams_ordered_multi_chunks_and_respects_is_failed() {
        let buf = ProgressiveStreamBuffer::new(&[(0, 2), (3, 5), (6, 8)], 9);
        assert!(!buf.is_failed());
        buf.push_chunk(0, Bytes::from_static(b"aaa"));
        let writer = buf.clone();
        let t = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(15));
            writer.push_chunk(1, Bytes::from_static(b"bbb"));
            std::thread::sleep(std::time::Duration::from_millis(15));
            writer.push_chunk(2, Bytes::from_static(b"ccc"));
            writer.mark_finished();
        });
        let mut reader = buf.open_reader();
        let mut out = [0u8; 9];
        reader.read_exact(&mut out).unwrap();
        assert_eq!(&out, b"aaabbbccc");
        t.join().unwrap();

        buf.mark_failed("stop".to_string());
        assert!(buf.is_failed());
    }

    #[tokio::test]
    async fn stop_bumps_generation_and_clears_state() {
        let player = super::StreamPlayer::new().expect("StreamPlayer::new");
        let gen_before = player.play_generation.load(std::sync::atomic::Ordering::SeqCst);
        let prog = ProgressiveStreamBuffer::new(&[(0, 3)], 4);
        *player.active_progressive.lock().unwrap() = Some(prog.clone());
        player.is_buffering.store(true, std::sync::atomic::Ordering::SeqCst);

        player.stop().await;

        assert!(player.play_generation.load(std::sync::atomic::Ordering::SeqCst) > gen_before);
        assert!(prog.is_failed());
        assert!(!player.is_buffering.load(std::sync::atomic::Ordering::SeqCst));
        assert!(player.current_stream().await.is_none());
    }

    #[tokio::test]
    async fn stale_play_command_rejected_by_audio_thread() {
        let player = super::StreamPlayer::new().expect("StreamPlayer::new");
        let stale_gen = player.play_generation.load(std::sync::atomic::Ordering::SeqCst);
        player.play_generation.fetch_add(1, std::sync::atomic::Ordering::SeqCst);

        let (tx, rx) = tokio::sync::oneshot::channel();
        player
            .cmd_tx
            .send(super::AudioCommand::Play {
                bytes: Bytes::from_static(b"not-audio"),
                mime_hint: "m4a".to_string(),
                generation: stale_gen,
                track_id: "stale_vid".to_string(),
                fallback_duration_secs: 120,
                reply: tx,
            })
            .unwrap();

        let err = rx.await.unwrap().unwrap_err();
        assert!(err.to_string().contains("superseded"));
    }
}

