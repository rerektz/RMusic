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
use crate::{resolve_app_data_dir, AudioDeviceInfo, PlayerPhase, PlayerStateUpdate, ResolvedStream, TrackInfo, YtMusicExtractor};

pub trait SeekableRead: std::io::Read + std::io::Seek + Send + Sync {}
impl<T: std::io::Read + std::io::Seek + Send + Sync> SeekableRead for T {}

pub type BoxedAudioReader = Box<dyn SeekableRead>;

/// Sanitized startup-latency log (4A). Enabled only with RMUSIC_LATENCY_LOG=1;
/// logs video_id + phase + elapsed ms, never URLs/tokens.
fn latency_log(video_id: &str, phase: &str, started: std::time::Instant) {
    if std::env::var_os("RMUSIC_LATENCY_LOG").is_some() {
        eprintln!("[latency] {video_id} {phase}={}ms", started.elapsed().as_millis());
    }
}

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

pub fn prune_dir_lru(dir: &std::path::Path, max_bytes: u64) {
    if max_bytes == 0 {
        return;
    }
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
    claimed: Vec<bool>,
    wanted_idx: usize,
    finished: bool,
    failed: Option<String>,
}

/// Thread-safe seekable progressive stream buffer: lets Symphonia start decoding Chunk 0 (64 KB)
/// while 4 demand-first range workers stream remaining chunks centered on the reader's position.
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
            claimed: vec![false; count],
            wanted_idx: 0,
            finished: false,
            failed: None,
        };
        Self {
            inner: Arc::new((Mutex::new(state), Condvar::new())),
        }
    }

    pub fn push_chunk(&self, idx: usize, data: Bytes) {
        let (lock, cvar) = &*self.inner;
        let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
        if idx < g.chunks.len() {
            g.chunks[idx] = Some(data);
            g.claimed[idx] = true;
        }
        cvar.notify_all();
    }

    /// Demand-first claim: picks the first unclaimed missing chunk at or after `wanted_idx`,
    /// wrapping to earlier chunks only when everything ahead of the reader is already claimed/loaded.
    pub fn claim_next_chunk(&self) -> Option<(usize, u64, u64)> {
        let mut g = self.inner.0.lock().unwrap_or_else(|e| e.into_inner());
        if g.failed.is_some() || g.finished {
            return None;
        }
        let len = g.chunks.len();
        if len == 0 {
            return None;
        }
        let start = g.wanted_idx.min(len - 1);
        for offset in 0..len {
            let idx = (start + offset) % len;
            if g.chunks[idx].is_none() && !g.claimed[idx] {
                g.claimed[idx] = true;
                return Some((idx, g.chunk_offsets[idx], g.chunk_ends[idx]));
            }
        }
        None
    }

    pub fn mark_finished(&self) {
        let (lock, cvar) = &*self.inner;
        let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
        g.finished = true;
        cvar.notify_all();
    }

    pub fn mark_failed(&self, err: String) {
        let (lock, cvar) = &*self.inner;
        let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
        if g.failed.is_none() {
            g.failed = Some(err);
        }
        cvar.notify_all();
    }

    pub fn is_failed(&self) -> bool {
        self.inner.0.lock().unwrap_or_else(|e| e.into_inner()).failed.is_some()
    }

    pub fn failed_error(&self) -> Option<String> {
        self.inner.0.lock().unwrap_or_else(|e| e.into_inner()).failed.clone()
    }

    pub fn is_finished(&self) -> bool {
        self.inner.0.lock().unwrap_or_else(|e| e.into_inner()).finished
    }

    pub fn total_size(&self) -> u64 {
        self.inner.0.lock().unwrap_or_else(|e| e.into_inner()).total_size
    }

    pub fn assemble_if_complete(&self) -> Option<Bytes> {
        let g = self.inner.0.lock().unwrap_or_else(|e| e.into_inner());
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
        let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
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
            // Tell demand-first workers to prioritize this chunk (and forward) on start/seek.
            g.wanted_idx = idx;
            let (next_g, wait_res) = cvar.wait_timeout(g, Duration::from_secs(30)).unwrap_or_else(|e| e.into_inner());
            g = next_g;
            if wait_res.timed_out() && g.chunks[idx].is_none() && g.failed.is_none() && !g.finished {
                // Propagate the stall to the buffer state so QueryStatus reports Error,
                // not an endless "Buffering" lie (C04/C05).
                drop(g);
                self.buf.mark_failed("Progressive stream chunk timeout".to_string());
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
                    .and_then(parse_content_range_total)
                    .or_else(|| {
                        if start == 0 && r.status() == reqwest::StatusCode::OK {
                            r.content_length()
                        } else {
                            None
                        }
                    });
                // Validate the actual byte range we got, so a misranged / truncated
                // body is rejected instead of stitched into the decoder (C05).
                let expected = end.saturating_sub(start) + 1;
                match r.bytes().await {
                    Ok(b) if !b.is_empty() && b.len() as u64 == expected => return Ok((b, total_from_hdr)),
                    Ok(b) if !b.is_empty() => {
                        last_err = Some(format!(
                            "Chunk length mismatch: got {}, expected {}",
                            b.len(),
                            expected
                        ));
                    }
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

/// Parse the whole-size field from a `Content-Range: bytes X-Y/Z` header.
fn parse_content_range_total(cr: &str) -> Option<u64> {
    cr.rfind('/')
        .and_then(|i| cr[i + 1..].trim().parse().ok())
}

/// 2. `Preloader`: Pre-resolves the stream URL and pre-buffers the next song in queue.
const MAX_PREFETCHED_PROGRESSIVE: usize = 3;

fn push_prefetched_progressive(
    queue: &mut std::collections::VecDeque<(String, ProgressiveStreamBuffer, ResolvedStream)>,
    video_id: String,
    buf: ProgressiveStreamBuffer,
    meta: ResolvedStream,
) {
    queue.retain(|(id, old_buf, _)| {
        if id == &video_id {
            old_buf.mark_failed("Prefetch replaced".to_string());
            false
        } else {
            true
        }
    });
    while queue.len() >= MAX_PREFETCHED_PROGRESSIVE {
        if let Some((_, evicted_buf, _)) = queue.pop_front() {
            evicted_buf.mark_failed("Prefetch evicted".to_string());
        }
    }
    queue.push_back((video_id, buf, meta));
}

#[derive(Clone)]
pub struct Preloader {
    extractor: YtMusicExtractor,
    prefetched_readers: Arc<Mutex<HashMap<String, (Bytes, ResolvedStream)>>>,
    prefetched_progressive: Arc<Mutex<std::collections::VecDeque<(String, ProgressiveStreamBuffer, ResolvedStream)>>>,
    queue: Arc<RwLock<Vec<String>>>,
    refresh_locks: Arc<Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>>,
}

impl Preloader {
    pub fn new(extractor: YtMusicExtractor) -> Self {
        Self {
            extractor,
            prefetched_readers: Arc::new(Mutex::new(HashMap::new())),
            prefetched_progressive: Arc::new(Mutex::new(std::collections::VecDeque::new())),
            queue: Arc::new(RwLock::new(Vec::new())),
            refresh_locks: Arc::new(Mutex::new(HashMap::new())),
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

    /// Single-flight forced URL refresh: only one task per video_id re-extracts;
    /// concurrent callers wait on the same lock and reuse the fresh URL (C06).
    pub async fn refresh_stream_url(&self, video_id: &str) -> Result<ResolvedStream> {
        let lock = {
            let mut map = self.refresh_locks.lock().unwrap_or_else(|e| e.into_inner());
            map.entry(video_id.to_string())
                .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(())))
                .clone()
        };
        let _guard = lock.lock().await;
        // Another caller may have already refreshed and cached while we waited.
        if let Some(cached) = self.extractor.get_cached_stream_url(video_id).await {
            if !cached.is_expired() {
                return Ok(cached);
            }
        }
        self.extractor.extract_stream_url(video_id, true, None).await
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
        let cache_file = cache_dir.join(format!("{}.bin", crate::downloader::sanitize_video_id(video_id)));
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
        let default_ua = crate::extractor::DESKTOP_BROWSER_UA;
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

            // Cap initial burst at 30 MB (aligned with MAX_PROGRESSIVE_SIZE)
            const MAX_BURST_STREAM: u64 = 30 * 1024 * 1024;
            if total_size > 0 && (start_byte >= total_size || start_byte >= MAX_BURST_STREAM) {
                success = true;
                break;
            }
            if chunk_len < chunk_size && total_size == 0 {
                success = true;
                break;
            }
        }

        let is_complete = total_size == 0 || start_byte >= total_size;
        if !full_buf.is_empty() && success && is_complete {
            let bytes = Bytes::from(full_buf);
            if total_size > 0 {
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

    /// Pre-buffers the next song's head chunk (64 KB + background demand-first workers)
    /// so manual or automatic skips start immediately without waiting for a full download.
    pub async fn prefetch_next_chunk(&self, next_video_id: &str) -> Result<ResolvedStream> {
        let cache_dir = resolve_app_data_dir().join("stream_cache");
        let cache_file = cache_dir.join(format!("{}.bin", crate::downloader::sanitize_video_id(next_video_id)));
        if cache_file.exists() && std::fs::metadata(&cache_file).map(|m| m.len() > 32 * 1024).unwrap_or(false) {
            if let Some(cached) = self.extractor.get_cached_stream_url(next_video_id).await {
                if !cached.is_expired() {
                    return Ok(cached);
                }
            }
            return self.extractor.extract_stream_url(next_video_id, false, None).await;
        }
        {
            let mut q = self.prefetched_progressive.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(pos) = q.iter().position(|(id, _, _)| id == next_video_id) {
                let (_, buf, meta) = &q[pos];
                if !buf.is_failed() && !meta.is_expired() {
                    return Ok(meta.clone());
                }
                if let Some((_, stale_buf, _)) = q.remove(pos) {
                    stale_buf.mark_failed("Prefetch expired".to_string());
                }
            }
        }
        if let Ok((prog, meta)) = self.open_progressive_stream(next_video_id).await {
            let mut q = self.prefetched_progressive.lock().unwrap_or_else(|e| e.into_inner());
            push_prefetched_progressive(&mut q, next_video_id.to_string(), prog, meta.clone());
            return Ok(meta);
        }
        // Fallback: full download only if progressive open isn't supported for this track.
        let (bytes, meta) = self.open_stream(next_video_id).await?;
        if bytes.len() <= 16 * 1024 * 1024 {
            let mut map = self.prefetched_readers.lock().unwrap_or_else(|e| e.into_inner());
            map.clear();
            map.insert(next_video_id.to_string(), (bytes, meta.clone()));
        }
        Ok(meta)
    }

    /// Progressive opener: waits ONLY for Chunk 0 (64 KB, falling back to 192 KB if an MP4 moov
    /// atom extends past 64 KB) while 4 demand-first workers fill remaining chunks from reader pos.
    pub async fn open_progressive_stream(
        &self,
        video_id: &str,
    ) -> Result<(ProgressiveStreamBuffer, ResolvedStream)> {
        const FIRST_CHUNK_BYTES: u64 = 64 * 1024;
        const FALLBACK_HEAD_BYTES: u64 = 192 * 1024;
        const SECOND_CHUNK_BYTES: u64 = 256 * 1024;
        const TAIL_CHUNK_BYTES: u64 = 512 * 1024;
        const MAX_PROGRESSIVE_SIZE: u64 = 30 * 1024 * 1024;

        let latency_t0 = std::time::Instant::now();
        let mut meta = self.extractor.extract_stream_url(video_id, false, None).await?;
        latency_log(video_id, "resolve", latency_t0);
        let ios_ua = "com.google.ios.youtube/20.10.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X)";
        let default_ua = crate::extractor::DESKTOP_BROWSER_UA;
        let client = self.extractor.http_client().clone();
        let url = meta.url.clone();

        let (mut chunk0, detected_total) = match fetch_range_chunk_with_len(
            &client,
            &url,
            default_ua,
            ios_ua,
            0,
            FIRST_CHUNK_BYTES - 1,
        )
        .await
        {
            Ok(v) => v,
            Err(_) => {
                self.extractor.invalidate_stream_cache(video_id).await;
                meta = self.extractor.extract_stream_url(video_id, true, None).await?;
                fetch_range_chunk_with_len(
                    &client,
                    &meta.url,
                    default_ua,
                    ios_ua,
                    0,
                    FIRST_CHUNK_BYTES - 1,
                )
                .await?
            }
        };
        latency_log(video_id, "chunk0", latency_t0);
        let url = meta.url.clone();

        let mut total_size = meta.content_length.or(detected_total).unwrap_or(0);
        if total_size == 0 || total_size > MAX_PROGRESSIVE_SIZE {
            return Err(anyhow!("Progressive unavailable for unknown/oversized stream"));
        }

        // If MP4/M4A moov atom wasn't inside the first 64 KB, extend once to 192 KB before falling back.
        let mut has_header = chunk0.windows(4).any(|w| w == b"moov")
            || chunk0.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]);
        if !has_header && (chunk0.len() as u64) < total_size && (chunk0.len() as u64) < FALLBACK_HEAD_BYTES {
            let ext_end = (FALLBACK_HEAD_BYTES - 1).min(total_size - 1);
            if let Ok((ext, ext_total)) = fetch_range_chunk_with_len(
                &client,
                &url,
                default_ua,
                ios_ua,
                chunk0.len() as u64,
                ext_end,
            )
            .await
            {
                let next_total = meta.content_length.or(ext_total).or(detected_total).unwrap_or(total_size);
                // Guard against Range-ignoring servers returning a full body instead of the slice.
                if !ext.is_empty() && (chunk0.len() as u64).saturating_add(ext.len() as u64) <= next_total {
                    let mut combined = Vec::with_capacity(chunk0.len() + ext.len());
                    combined.extend_from_slice(&chunk0);
                    combined.extend_from_slice(&ext);
                    chunk0 = Bytes::from(combined);
                    total_size = next_total;
                    has_header = chunk0.windows(4).any(|w| w == b"moov")
                        || chunk0.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]);
                }
            }
        }
        meta.content_length = Some(total_size);

        // If entire file fit in Chunk 0 (or server ignored Range and returned whole body), finalize immediately
        if chunk0.len() as u64 >= total_size {
            let buf = ProgressiveStreamBuffer::new(&[(0, total_size - 1)], total_size);
            buf.push_chunk(0, chunk0.clone());
            buf.mark_finished();
            let cache_dir = resolve_app_data_dir().join("stream_cache");
            let cache_file = cache_dir.join(format!("{}.bin", crate::downloader::sanitize_video_id(video_id)));
            tokio::task::spawn_blocking(move || {
                write_and_enforce_stream_cache(&cache_dir, &cache_file, &chunk0);
            });
            return Ok((buf, meta));
        }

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
        let preloader = self.clone();
        let active_url = Arc::new(Mutex::new(url));
        let expected_itag = meta.itag;
        let expected_len = total_size;
        let client = client.clone();
        // Demand-first worker pool (inspired by ytm-rs): 4 concurrent workers always grab
        // the first missing chunk at or after the reader's current/seeked position.
        const WORKERS: usize = 4;
        tokio::spawn(async move {
            let mut handles = Vec::with_capacity(WORKERS);
            let mut failed: Option<String> = None;
            for _ in 0..WORKERS {
                let client = client.clone();
                let preloader = preloader.clone();
                let active_url = active_url.clone();
                let bg_buf = bg_buf.clone();
                let bg_vid = bg_vid.clone();
                let extractor = extractor.clone();
                handles.push(tokio::spawn(async move {
                    while let Some((idx, s, e)) = bg_buf.claim_next_chunk() {
                        if bg_buf.is_failed() {
                            return;
                        }
                        let current_url = { active_url.lock().unwrap_or_else(|e| e.into_inner()).clone() };
                        let mut res = fetch_range_chunk_with_len(&client, &current_url, default_ua, ios_ua, s, e).await;
                        if res.is_err() && !bg_buf.is_failed() {
                            extractor.invalidate_stream_cache(&bg_vid).await;
                            if let Ok(refreshed) = preloader.refresh_stream_url(&bg_vid).await {
                                if !same_representation(expected_itag, expected_len, &refreshed) {
                                    bg_buf.mark_failed("Stream representation changed after URL refresh; reopening required".to_string());
                                    return;
                                }
                                if bg_buf.is_failed() {
                                    return;
                                }
                                let new_url = refreshed.url.clone();
                                *active_url.lock().unwrap_or_else(|e| e.into_inner()) = new_url.clone();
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
                                return;
                            }
                        }
                    }
                }));
            }
            for h in handles {
                if let Err(e) = h.await {
                    failed.get_or_insert_with(|| e.to_string());
                }
            }
            // Only claim finished when every chunk was delivered and nothing failed.
            let (finished, err) = tail_final_state(bg_buf.failed_error(), failed);
            if let Some(err) = err {
                bg_buf.mark_failed(err);
            } else if finished {
                bg_buf.mark_finished();
            }
            if let Some(full) = bg_buf.assemble_if_complete() {
                if full.len() as u64 >= total_size && total_size > 32 * 1024 {
                    let cache_dir = resolve_app_data_dir().join("stream_cache");
                    let cache_file = cache_dir.join(format!("{}.bin", crate::downloader::sanitize_video_id(&bg_vid)));
                    tokio::task::spawn_blocking(move || {
                        write_and_enforce_stream_cache(&cache_dir, &cache_file, &full);
                    });
                }
            }
        });

        Ok((buf, meta))
    }

    pub fn take_prefetched_progressive(
        &self,
        video_id: &str,
    ) -> Option<(ProgressiveStreamBuffer, ResolvedStream)> {
        let mut q = self.prefetched_progressive.lock().unwrap_or_else(|e| e.into_inner());
        let pos = q.iter().position(|(id, _, _)| id == video_id)?;
        let (_, buf, meta) = q.remove(pos)?;
        if buf.is_failed() || meta.is_expired() {
            buf.mark_failed("Prefetch expired".to_string());
            return None;
        }
        Some((buf, meta))
    }

    pub fn take_prefetched(
        &self,
        video_id: &str,
    ) -> Option<(Bytes, ResolvedStream)> {
        let mut map = self.prefetched_readers.lock().unwrap_or_else(|e| e.into_inner());
        let (bytes, meta) = map.remove(video_id)?;
        Some((bytes, meta))
    }
}

fn resolve_empty_sink_phase(
    prog: Option<(bool, bool, Option<String>)>,
    last_phase_error: Option<String>,
) -> (PlayerPhase, Option<String>) {
    match prog {
        Some((true, _, failed_err)) => (PlayerPhase::Error, failed_err.or(last_phase_error)),
        Some((_, false, _)) => (
            PlayerPhase::Error,
            last_phase_error.or_else(|| Some("Stream terputus sebelum selesai".to_string())),
        ),
        Some((_, true, _)) | None if last_phase_error.is_some() => (PlayerPhase::Error, last_phase_error),
        _ => (PlayerPhase::Ended, None),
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
        reply: oneshot::Sender<(f32, bool, bool, Option<String>, u32, PlayerPhase, Option<String>)>,
    },
    SetDevice {
        device_name: String,
        reply: oneshot::Sender<Result<()>>,
    },
}

/// Final settlement of a tail fetch: claim finished ONLY when no task failed and
/// the buffer never failed. Any failure must surface as Error, never as a clean
/// end (C02: join results were discarded and mark_finished always ran).
/// A refreshed URL may only continue an in-flight partial buffer when it is the
/// same representation (etag/itag + total size when both known). Mixing bytes
/// from a different encoding corrupts the stream, so callers must reopen instead.
fn same_representation(expected_itag: u32, expected_len: u64, refreshed: &ResolvedStream) -> bool {
    if expected_itag != 0 && refreshed.itag != 0 && refreshed.itag != expected_itag {
        return false;
    }
    if expected_len > 0 {
        if let Some(len) = refreshed.content_length {
            if len != expected_len {
                return false;
            }
        }
    }
    true
}

fn tail_final_state(buf_failed: Option<String>, task_failed: Option<String>) -> (bool, Option<String>) {
    let err = task_failed.or(buf_failed);
    if let Some(e) = err {
        (false, Some(e))
    } else {
        (true, None)
    }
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
    recovery_active: Arc<AtomicBool>,
    recovery_budget: Arc<Mutex<std::collections::HashMap<String, u32>>>,
    /// Owned transition queue (Paket E). Frontend asks us what plays next; it
    /// no longer decides. `Preloader.queue` stays a plain Vec for prefetch only.
    play_queue: Arc<RwLock<crate::queue::PlayQueue>>,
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
        // Enforce cache cap at startup so a lowered max_cache_mb takes effect even if
        // no streaming happens this session. Only cache dirs are touched — never the
        // user's download/offline folder.
        let storage = StorageManager::new(app_dir);
        let max_mb = storage.get_settings_sync().map(|s| s.max_cache_mb.max(50)).unwrap_or(250);
        let _ = std::fs::create_dir_all(&stream_cache_dir);
        prune_dir_lru(&stream_cache_dir, max_mb * 1024 * 1024);
        let temp_cache = std::env::temp_dir().join("rmusic_stream_cache");
        if temp_cache != stream_cache_dir {
            let _ = std::fs::create_dir_all(&temp_cache);
            prune_dir_lru(&temp_cache, max_mb * 1024 * 1024);
        }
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
                let mut last_phase_error: Option<String> = None;
                let mut last_good_pos: f32 = 0.0;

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
                            if let Some(p) = active_player.take() {
                                p.clear();
                            }
                            active_fade_handle = None;
                            last_progressive_data = None;
                            last_stream_data = None;
                            last_local_path = None;
                            active_track_id = None;
                            active_duration_secs = 0;
                            last_phase_error = None;
                            last_good_pos = 0.0;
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
                                        last_phase_error = None;
                                        last_good_pos = 0.0;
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
                                    last_phase_error = Some(e.to_string());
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
                                        last_phase_error = None;
                                        last_good_pos = 0.0;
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
                                    last_phase_error = Some(e.to_string());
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
                                        last_phase_error = None;
                                        last_good_pos = 0.0;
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
                                    last_phase_error = Some(e.to_string());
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
                                let pos = if is_empty { last_good_pos } else { p.get_pos().as_secs_f32() };
                                let (phase, error) = if is_empty {
                                    // Sink drained: a real clean end, or a mid-track failure that
                                    // ended decode. The buffer (when present) is the source of truth.
                                    let prog_state = last_progressive_data
                                        .as_ref()
                                        .map(|(b, _)| (b.is_failed(), b.is_finished(), b.failed_error()));
                                    resolve_empty_sink_phase(prog_state, last_phase_error.clone())
                                } else if p.is_paused() {
                                    (PlayerPhase::Paused, None)
                                } else {
                                    last_good_pos = pos;
                                    (PlayerPhase::Playing, None)
                                };
                                (pos, !p.is_paused() && !is_empty, is_empty, active_track_id.clone(), active_duration_secs, phase, error)
                            } else {
                                // No active player: resolving (chunk0 still filling), failed, or idle.
                                let (phase, error) = match last_progressive_data.as_ref() {
                                    Some((b, _)) if b.is_failed() => {
                                        (PlayerPhase::Error, b.failed_error().or(last_phase_error.clone()))
                                    }
                                    Some(_) if last_phase_error.is_none() => {
                                        (PlayerPhase::Buffering, None)
                                    }
                                    _ if last_phase_error.is_some() => {
                                        (PlayerPhase::Error, last_phase_error.clone())
                                    }
                                    _ => (PlayerPhase::Idle, None),
                                };
                                let pos = if phase == PlayerPhase::Error { last_good_pos } else { 0.0 };
                                (pos, false, true, active_track_id.clone(), active_duration_secs, phase, error)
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
            recovery_active: Arc::new(AtomicBool::new(false)),
            recovery_budget: Arc::new(Mutex::new(std::collections::HashMap::new())),
            play_queue: Arc::new(RwLock::new(crate::queue::PlayQueue::from_ids(Vec::new()))),
        })
    }

    pub fn get_dsp_settings(&self) -> DspSettings {
        *self.dsp_settings.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn set_equalizer(&self, bass_db: f32, mid_db: f32, treble_db: f32) {
        let b = bass_db.clamp(-12.0, 12.0);
        let m = mid_db.clamp(-12.0, 12.0);
        let t = treble_db.clamp(-12.0, 12.0);
        {
            let mut s = self.dsp_settings.lock().unwrap_or_else(|e| e.into_inner());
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
        let mut s = self.dsp_settings.lock().unwrap_or_else(|e| e.into_inner());
        for (dst, value) in s.eq_bands.iter_mut().zip(bands.into_iter()) {
            *dst = value.clamp(-12.0, 12.0);
        }
        s.preamp_db = preamp_db.clamp(-12.0, 12.0);
    }

    pub fn set_dsp_options(&self, eq_enabled: bool, auto_headroom: bool, crossfeed: f32, balance: f32) {
        let mut s = self.dsp_settings.lock().unwrap_or_else(|e| e.into_inner());
        s.eq_enabled = eq_enabled;
        s.auto_headroom = auto_headroom;
        s.crossfeed = crossfeed.clamp(0.0, 1.0);
        s.balance = balance.clamp(-1.0, 1.0);
    }

    pub fn set_audio_normalization(&self, enabled: bool) {
        {
            let mut s = self.dsp_settings.lock().unwrap_or_else(|e| e.into_inner());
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
            let mut s = self.dsp_settings.lock().unwrap_or_else(|e| e.into_inner());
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
        if let Some(prev) = self.active_progressive.lock().unwrap_or_else(|e| e.into_inner()).take() {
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
        let play_started = std::time::Instant::now();
        let generation = self.play_generation.fetch_add(1, Ordering::SeqCst) + 1;
        if !self.recovery_active.load(Ordering::SeqCst) {
            self.recovery_budget
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(video_id);
        }
        if let Some(prev) = self.active_progressive.lock().unwrap_or_else(|e| e.into_inner()).take() {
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
                        // Fall back to streaming, but NEVER delete the user's download:
                        // a decode/device error here can be transient (e.g. no output
                        // device), which must not destroy a valid offline file.
                        eprintln!("[core-player] Failed to play offline file {:?}, falling back to streaming (file kept)...", offline_path);
                    }
                }
            }
        }

        if self.is_stale(generation) {
            return Err(anyhow!("Playback request superseded"));
        }

        // 0. Zero-Copy Disk Stream Cache Hit: if already cached in stream_cache, play directly from disk!
        let cache_file = resolve_app_data_dir().join("stream_cache").join(format!("{}.bin", crate::downloader::sanitize_video_id(video_id)));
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

        let source_res = if let Some((prefetched, meta)) = self.preloader.take_prefetched_progressive(video_id) {
            Ok(StreamSource::Progressive(prefetched, meta))
        } else if let Some((prefetched, meta)) = self.preloader.take_prefetched(video_id) {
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
                *self.active_progressive.lock().unwrap_or_else(|e| e.into_inner()) = Some(buffer.clone());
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
            if let Some(prev) = self.active_progressive.lock().unwrap_or_else(|e| e.into_inner()).take() {
                prev.mark_failed("Retrying full stream".to_string());
            }
            // Corrupted cache or expired stream: purge cache, force fresh URL extraction, and retry once
            let cache_file = resolve_app_data_dir().join("stream_cache").join(format!("{}.bin", crate::downloader::sanitize_video_id(video_id)));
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
        latency_log(video_id, "decoder_ready", play_started);
        Ok(final_meta)
    }

    pub async fn play_local(&self, path: std::path::PathBuf, mut meta: ResolvedStream) -> Result<ResolvedStream> {
        let generation = self.play_generation.fetch_add(1, Ordering::SeqCst) + 1;
        if let Some(prev) = self.active_progressive.lock().unwrap_or_else(|e| e.into_inner()).take() {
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

    /// Recover a stalled/failed progressive track on the SAME video_id: reopen the
    /// stream and resume from the last good position. Budgeted (MAX attempts per
    /// track) and single-flight so the tail tasks don't each spawn their own retry.
    /// Returns the new stream meta on success. Budget is reset on clean success.
    pub async fn recover_current(&self, video_id: &str, resume_secs: f32) -> Result<ResolvedStream> {
        // single-flight: only one recovery in flight at a time
        if self.recovery_active.swap(true, Ordering::SeqCst) {
            return Err(anyhow!("Recovery already in progress"));
        }
        // budget: max 3 reopens per track before giving up
        let attempts_left = {
            let mut m = self.recovery_budget.lock().unwrap_or_else(|e| e.into_inner());
            let e = m.entry(video_id.to_string()).or_insert(0);
            if *e >= 3 {
                self.recovery_active.store(false, Ordering::SeqCst);
                return Err(anyhow!("Recovery budget exhausted for {video_id}"));
            }
            *e += 1;
            *e
        };
        let _ = eprintln!("recover_current: reopening {video_id} attempt {attempts_left} from {resume_secs:.1}s");
        // Clear the stale progressive buffer so the audio thread stops decoding a dead reader.
        if let Some(prev) = self.active_progressive.lock().unwrap_or_else(|e| e.into_inner()).take() {
            prev.mark_failed("Recovery: reopening stream".to_string());
        }
        self.is_buffering.store(true, Ordering::SeqCst);
        let result = self.play_track(video_id).await;
        self.recovery_active.store(false, Ordering::SeqCst);
        match result {
            Ok(meta) => {
                if resume_secs > 1.0 {
                    let _ = self.seek_to(resume_secs).await;
                }
                self.recovery_budget.lock().unwrap_or_else(|e| e.into_inner()).remove(video_id);
                self.is_buffering.store(false, Ordering::SeqCst);
                Ok(meta)
            }
            Err(e) => {
                self.is_buffering.store(false, Ordering::SeqCst);
                Err(e)
            }
        }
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
        self.preloader.set_queue(video_ids.clone()).await;
        *self.play_queue.write().await = crate::queue::PlayQueue::from_ids(video_ids);
        if let Some(current) = self.current_stream.read().await.as_ref() {
            if let Some(next_id) = self.preloader.next_after(&current.video_id).await {
                let preloader = self.preloader.clone();
                tokio::spawn(async move {
                    let _ = preloader.preresolve_url(&next_id).await;
                });
            }
        }
    }

    pub async fn queue_next(&self, current_video_id: &str) -> Option<String> {
        let mut q = self.play_queue.write().await;
        // Honour the stored occurrence first so duplicates keep advancing past
        // their own slot instead of rewinding to the first copy each call.
        let current_entry = q.current().or_else(|| q.entry_for_video(current_video_id))?;
        let target = q.peek_next(current_entry)?;
        q.set_current(target);
        q.video_id(target).map(String::from)
    }

    pub async fn queue_prev(&self, current_video_id: &str) -> Option<String> {
        let mut q = self.play_queue.write().await;
        let current_entry = q.current().or_else(|| q.entry_for_video(current_video_id))?;
        let target = q.peek_prev(current_entry)?;
        q.set_current(target);
        q.video_id(target).map(String::from)
    }

    /// Called when the user manually picks a track, so the next auto-advance
    /// starts from that slot (first occurrence of the id).
    pub async fn queue_mark_current(&self, video_id: &str) {
        let mut q = self.play_queue.write().await;
        if let Some(e) = q.entry_for_video(video_id) {
            q.set_current(e);
        }
    }

    pub async fn set_repeat(&self, mode: crate::queue::RepeatMode) {
        self.play_queue.write().await.set_repeat(mode);
    }


    /// Called by the throttled Tauri ticker (5-10Hz) to emit `player://state-update` and trigger 15s gapless prefetch.
    pub async fn poll_state(&self) -> Option<PlayerStateUpdate> {
        let (tx, rx) = oneshot::channel();
        self.cmd_tx
            .send(AudioCommand::QueryStatus { reply: tx })
            .ok()?;
        let (position_secs, is_playing, _is_empty, active_track_id, active_duration_secs, player_phase, last_error) = rx.await.ok()?;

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

        // Single source of truth now comes from the audio thread's phase. A clean
        // end is ONLY PlayerPhase::Ended; a failure (phase=Error) must NOT be
        // treated as "ended" — otherwise every network hiccup becomes an auto-skip
        // (C01/C02). Error details ride on player_state/last_error instead.
        let is_ended = player_phase == PlayerPhase::Ended;
        let remaining = duration_secs - position_secs;

        if is_playing && duration_secs > 0.0 && (position_secs >= 2.0 || remaining <= 15.0) {
            // Prefetch next track right after playback settles (0ms manual/auto Next),
            // and expand to 3 upcoming tracks in the last 15 seconds.
            let lookahead = if remaining <= 15.0 && remaining > 0.0 { 3 } else { 1 };
            for next_id in self.preloader.next_n_after(&track_id, lookahead).await {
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
            player_state: player_phase,
            last_error,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_content_range_total, prune_dir_lru, same_representation, ProgressiveStreamBuffer, tail_final_state};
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
        *player.active_progressive.lock().unwrap_or_else(|e| e.into_inner()) = Some(prog.clone());
        player.is_buffering.store(true, std::sync::atomic::Ordering::SeqCst);

        player.stop().await;

        assert!(player.play_generation.load(std::sync::atomic::Ordering::SeqCst) > gen_before);
        assert!(prog.is_failed());
        assert!(!player.is_buffering.load(std::sync::atomic::Ordering::SeqCst));
        assert!(player.current_stream().await.is_none());
    }

    #[test]
    fn refreshed_url_must_match_representation() {
        let base = crate::ResolvedStream {
            video_id: "v".into(), url: "https://x".into(), itag: 140, mime_hint: "m4a".into(),
            bitrate: 128000, content_length: Some(1000), expires_at: u64::MAX, duration_secs: 60,
            title: String::new(), artist: String::new(), thumbnail_url: String::new(),
            is_local: false, canvas_url: None,
        };
        assert!(same_representation(140, 1000, &base));
        let mut other_itag = base.clone();
        other_itag.itag = 251;
        assert!(!same_representation(140, 1000, &other_itag), "different itag must not continue partial buffer");
        let mut other_len = base.clone();
        other_len.content_length = Some(2000);
        assert!(!same_representation(140, 1000, &other_len), "different total size must not continue partial buffer");
        let mut unknown = base.clone();
        unknown.itag = 0;
        unknown.content_length = None;
        assert!(same_representation(140, 1000, &unknown), "unknown fields fall back to existing behavior");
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

    #[test]
    fn tail_final_state_never_reports_clean_end_on_failure() {
        // C02 regression: a failed tail (task or buffer) must surface as Error,
        // never as finished. Finished only when both are clean.
        let (finished, err) = tail_final_state(None, Some("403 forbidden".to_string()));
        assert!(!finished);
        assert_eq!(err.as_deref(), Some("403 forbidden"));

        let (finished, err) = tail_final_state(Some("decode err".to_string()), None);
        assert!(!finished);
        assert_eq!(err.as_deref(), Some("decode err"));

        let (finished, err) = tail_final_state(None, None);
        assert!(finished);
        assert!(err.is_none());
    }

    #[test]
    fn parse_content_range_total_extracts_whole_size() {
        // C05: whole-size field drives total_size (and thus chunk planning);
        // a header here is the source of truth, not the guessed Content-Length.
        assert_eq!(parse_content_range_total("bytes 0-9/12345"), Some(12345));
        assert_eq!(parse_content_range_total("bytes 1024-2047/*"), None);
        assert_eq!(parse_content_range_total("bytes 0-99/100"), Some(100));
        assert_eq!(parse_content_range_total("garbage"), None);
        assert_eq!(parse_content_range_total(""), None);
    }

    #[test]
    fn empty_sink_unfinished_progressive_never_reports_ended() {
        let (phase, err) = super::resolve_empty_sink_phase(Some((false, false, None)), None);
        assert_eq!(phase, crate::PlayerPhase::Error);
        assert!(err.is_some());

        let (phase, err) = super::resolve_empty_sink_phase(Some((false, true, None)), None);
        assert_eq!(phase, crate::PlayerPhase::Ended);
        assert!(err.is_none());
    }

    #[tokio::test]
    async fn stop_clears_active_state_and_poll_returns_none() {
        let player = super::StreamPlayer::new().expect("StreamPlayer::new");
        player.stop().await;
        assert!(player.poll_state().await.is_none());
    }

    #[test]
    fn progressive_buffer_claims_wanted_chunk_first() {
        let buf = ProgressiveStreamBuffer::new(&[(0, 9), (10, 19), (20, 29), (30, 39)], 40);
        buf.push_chunk(0, bytes::Bytes::from_static(b"0123456789"));
        {
            let mut g = buf.inner.0.lock().unwrap();
            g.wanted_idx = 2;
        }
        assert_eq!(buf.claim_next_chunk(), Some((2, 20, 29)));
        assert_eq!(buf.claim_next_chunk(), Some((3, 30, 39)));
        assert_eq!(buf.claim_next_chunk(), Some((1, 10, 19)));
        assert_eq!(buf.claim_next_chunk(), None);
    }

    #[test]
    fn prefetched_progressive_fifo_evicts_oldest_and_cancels_workers() {
        let meta = |id: &str| crate::ResolvedStream {
            video_id: id.into(),
            url: "https://x".into(),
            itag: 251,
            mime_hint: "webm".into(),
            bitrate: 128000,
            content_length: Some(100),
            expires_at: u64::MAX,
            duration_secs: 10,
            title: String::new(),
            artist: String::new(),
            thumbnail_url: String::new(),
            is_local: false,
            canvas_url: None,
        };
        let mut q = std::collections::VecDeque::new();
        let b1 = ProgressiveStreamBuffer::new(&[(0, 9)], 10);
        let b2 = ProgressiveStreamBuffer::new(&[(0, 9)], 10);
        let b3 = ProgressiveStreamBuffer::new(&[(0, 9)], 10);
        let b4 = ProgressiveStreamBuffer::new(&[(0, 9)], 10);
        super::push_prefetched_progressive(&mut q, "v1".into(), b1.clone(), meta("v1"));
        super::push_prefetched_progressive(&mut q, "v2".into(), b2.clone(), meta("v2"));
        super::push_prefetched_progressive(&mut q, "v3".into(), b3.clone(), meta("v3"));
        assert_eq!(q.len(), 3);
        assert!(!b1.is_failed());
        super::push_prefetched_progressive(&mut q, "v4".into(), b4.clone(), meta("v4"));
        assert_eq!(q.len(), 3);
        assert!(b1.is_failed(), "evicted oldest entry must cancel its background workers");
        assert!(!b2.is_failed() && !b3.is_failed() && !b4.is_failed());
        assert_eq!(q.iter().map(|(id, _, _)| id.as_str()).collect::<Vec<_>>(), vec!["v2", "v3", "v4"]);
        // Replacing an existing entry cancels the old buffer without shrinking other slots.
        let b2_new = ProgressiveStreamBuffer::new(&[(0, 9)], 10);
        super::push_prefetched_progressive(&mut q, "v2".into(), b2_new.clone(), meta("v2"));
        assert!(b2.is_failed());
        assert!(!b2_new.is_failed());
        assert_eq!(q.len(), 3);
    }

    #[test]
    fn stress_demand_first_workers_seeks_and_fifo_cancel() {
        use std::sync::{
            atomic::{AtomicUsize, Ordering},
            Arc, Mutex,
        };

        // 1. 4 concurrent demand-first workers + reader doing forward/backward seeks over 24 chunks.
        let chunk_size: u64 = 128;
        let num_chunks: u64 = 24;
        let total = chunk_size * num_chunks;
        let truth: Vec<u8> = (0..total).map(|i| (i % 251) as u8).collect();
        let ranges: Vec<(u64, u64)> = (0..num_chunks)
            .map(|i| (i * chunk_size, (i + 1) * chunk_size - 1))
            .collect();
        let buf = ProgressiveStreamBuffer::new(&ranges, total);
        buf.push_chunk(0, Bytes::copy_from_slice(&truth[0..chunk_size as usize]));

        let claimed_counts = Arc::new((0..num_chunks as usize).map(|_| AtomicUsize::new(0)).collect::<Vec<_>>());
        let mut workers = Vec::new();
        for w in 0..4usize {
            let b = buf.clone();
            let data = truth.clone();
            let counts = claimed_counts.clone();
            workers.push(std::thread::spawn(move || {
                while let Some((idx, s, e)) = b.claim_next_chunk() {
                    counts[idx].fetch_add(1, Ordering::SeqCst);
                    std::thread::sleep(std::time::Duration::from_millis((idx as u64 + w as u64) % 4));
                    b.push_chunk(idx, Bytes::copy_from_slice(&data[s as usize..=e as usize]));
                }
            }));
        }

        let mut reader = buf.open_reader();
        let mut scratch = [0u8; 64];
        for &target in &[total - 128, chunk_size * 5 + 17, 0u64, chunk_size * 19 + 3, chunk_size * 11] {
            let got_pos = reader.seek(SeekFrom::Start(target)).unwrap();
            assert_eq!(got_pos, target);
            reader.read_exact(&mut scratch).unwrap();
            assert_eq!(&scratch[..], &truth[target as usize..target as usize + 64]);
        }
        // Read to EOF from start.
        reader.seek(SeekFrom::Start(0)).unwrap();
        let mut full = Vec::new();
        reader.read_to_end(&mut full).unwrap();
        assert_eq!(full, truth);

        for h in workers {
            h.join().unwrap();
        }
        buf.mark_finished();
        // Chunk 0 pushed pre-worker; every tail chunk must be claimed exactly once.
        assert_eq!(claimed_counts[0].load(Ordering::SeqCst), 0);
        for idx in 1..num_chunks as usize {
            assert_eq!(claimed_counts[idx].load(Ordering::SeqCst), 1, "chunk {idx} claimed != 1");
        }

        // 2. Rapid FIFO rotation (50 entries) under active workers must never deadlock or leak.
        let meta = |id: &str| crate::ResolvedStream {
            video_id: id.into(),
            url: "https://x".into(),
            itag: 251,
            mime_hint: "webm".into(),
            bitrate: 128000,
            content_length: Some(total),
            expires_at: u64::MAX,
            duration_secs: 10,
            title: String::new(),
            artist: String::new(),
            thumbnail_url: String::new(),
            is_local: false,
            canvas_url: None,
        };
        let q = Arc::new(Mutex::new(std::collections::VecDeque::new()));
        let mut all_bufs = Vec::new();
        for i in 0..50usize {
            let id = format!("stress-{i}");
            let b = ProgressiveStreamBuffer::new(&ranges, total);
            all_bufs.push(b.clone());
            super::push_prefetched_progressive(&mut q.lock().unwrap(), id, b, meta(&format!("stress-{i}")));
        }
        let guard = q.lock().unwrap();
        assert_eq!(guard.len(), 3);
        assert_eq!(
            guard.iter().map(|(id, _, _)| id.as_str()).collect::<Vec<_>>(),
            vec!["stress-47", "stress-48", "stress-49"]
        );
        drop(guard);
        for (i, b) in all_bufs.iter().enumerate() {
            if i < 47 {
                assert!(b.is_failed(), "stress-{i} must be cancelled");
                assert_eq!(b.claim_next_chunk(), None);
            } else {
                assert!(!b.is_failed(), "stress-{i} must stay active");
            }
        }
    }
}

