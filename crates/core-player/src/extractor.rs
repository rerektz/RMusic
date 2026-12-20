use std::collections::{HashMap, HashSet};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, anyhow};
use rustypipe::client::RustyPipe;
use reqwest::Client;
use tokio::sync::RwLock;

use crate::{
    resolve_app_data_dir, AlbumInfo, ArtistDetail, ArtistInfo, CollectionDetail, HomeFeedData,
    HomeShelf, LyricLine, PlaylistInfo, SearchAllResult, TrackInfo, TrackLyrics, ResolvedStream,
    YtAccountSyncResult, YtSyncedPlaylist, SpotifyPlaylistInfo, SpotifyTrackItem,
};

pub fn compute_sapisid_hash(cookie_str: &str, origin: &str) -> Option<String> {
    use sha1::{Digest, Sha1};

    let sapisid = cookie_str
        .split(';')
        .filter_map(|part| {
            let part = part.trim();
            if let Some(val) = part.strip_prefix("SAPISID=") {
                Some(val.trim())
            } else if let Some(val) = part.strip_prefix("__Secure-3PAPISID=") {
                Some(val.trim())
            } else if let Some(val) = part.strip_prefix("__Secure-1PAPISID=") {
                Some(val.trim())
            } else {
                None
            }
        })
        .next()?;

    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs();

    let input = format!("{timestamp} {sapisid} {origin}");
    let mut hasher = Sha1::new();
    hasher.update(input.as_bytes());
    let hash = format!("{:x}", hasher.finalize());

    Some(format!("SAPISIDHASH {timestamp}_{hash}"))
}


#[cfg(target_os = "windows")]
const BOTGUARD_WRAPPER_BYTES: &[u8] = include_bytes!("../../../bin/rustypipe-botguard.exe");
#[cfg(target_os = "windows")]
const BOTGUARD_REAL_BYTES: &[u8] = include_bytes!("../../../bin/rustypipe-botguard-real.exe");

#[cfg(target_os = "windows")]
fn write_embedded_if_needed(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Ok(meta) = std::fs::metadata(path) {
        if meta.is_file() && meta.len() == bytes.len() as u64 {
            return Ok(());
        }
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("exe.tmp");
    std::fs::write(&tmp, bytes)?;
    if path.exists() {
        let _ = std::fs::remove_file(path);
    }
    std::fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(target_os = "windows")]
fn ensure_embedded_botguard_in_dir(bin_dir: &std::path::Path) -> Option<std::path::PathBuf> {
    let real_path = bin_dir.join("rustypipe-botguard-real.exe");
    let wrapper_path = bin_dir.join("rustypipe-botguard.exe");
    write_embedded_if_needed(&real_path, BOTGUARD_REAL_BYTES).ok()?;
    write_embedded_if_needed(&wrapper_path, BOTGUARD_WRAPPER_BYTES).ok()?;
    Some(wrapper_path)
}

#[cfg(target_os = "macos")]
pub(crate) const DESKTOP_BROWSER_UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/133.0.0.0 Safari/537.36";
#[cfg(target_os = "android")]
pub(crate) const DESKTOP_BROWSER_UA: &str = "Mozilla/5.0 (Linux; Android 14; Mobile) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/133.0.0.0 Mobile Safari/537.36";
#[cfg(target_os = "ios")]
pub(crate) const DESKTOP_BROWSER_UA: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_3 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.3 Mobile/15E148 Safari/604.1";
#[cfg(not(any(target_os = "macos", target_os = "android", target_os = "ios")))]
pub(crate) const DESKTOP_BROWSER_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/133.0.0.0 Safari/537.36";

pub fn find_botguard_bin() -> std::path::PathBuf {
    let bin_name = if cfg!(target_os = "windows") {
        "rustypipe-botguard.exe"
    } else {
        "rustypipe-botguard"
    };
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(parent) = exe.parent() {
                let in_bin = parent.join("bin").join(bin_name);
                if in_bin.exists() {
                    return in_bin;
                }
                let p = parent.join(bin_name);
                if p.exists() {
                    return p;
                }
            }
        }
        if let Ok(cwd) = std::env::current_dir() {
            let in_bin = cwd.join("bin").join(bin_name);
            if in_bin.exists() {
                return in_bin;
            }
            let p = cwd.join(bin_name);
            if p.exists() {
                return p;
            }
        }
        #[cfg(target_os = "windows")]
        {
            if let Some(embedded) = ensure_embedded_botguard_in_dir(&crate::resolve_app_data_dir().join("bin")) {
                return embedded;
            }
        }
        if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
            let p = std::path::PathBuf::from(home)
                .join(".cargo")
                .join("bin")
                .join(bin_name);
            if p.exists() {
                return p;
            }
        }
    }
    std::path::PathBuf::from(bin_name)
}

/// 1. `YtMusicExtractor`: Handles YouTube Music search, metadata, synchronized lyrics,
/// and direct stream URL extraction (strictly prioritizing AAC `itag 140` then Opus `itag 251`).
#[derive(Clone)]
pub struct YtMusicExtractor {
    pub(crate) rp: Arc<RwLock<RustyPipe>>,
    http: Client,
    url_cache: Arc<RwLock<HashMap<String, ResolvedStream>>>,
    quality_preference: Arc<RwLock<String>>,
    cached_visitor_data: Arc<RwLock<Option<String>>>,
}


#[derive(Debug, Clone, Copy)]
pub struct RegionConfig {
    pub code: &'static str,
    pub name: &'static str,
    pub gl: &'static str,
    pub hl: &'static str,
    pub trending_queries: &'static [&'static str],
    pub hits_queries: &'static [&'static str],
    pub hits_shelf_title: &'static str,
    pub hits_shelf_sub: &'static str,
    pub playlist_shelf_title: &'static str,
    pub default_artists: &'static [&'static str],
    pub discover_queries: &'static [&'static str],
}

pub fn get_region_config(code: &str) -> RegionConfig {
    match code.to_uppercase().as_str() {
        "JP" => RegionConfig {
            code: "JP",
            name: "Jepang",
            gl: "JP",
            hl: "ja",
            trending_queries: &[
                "J-Pop 邦楽 最新 ヒット曲",
                "Billboard JAPAN Hot 100 邦楽",
                "J-Pop 最新 人気曲 ランキング",
                "アニメ主題歌 最新 ヒット曲 J-Pop",
                "Official髭男dism YOASOBI Vaundy Ado 米津玄師",
            ],
            hits_queries: &[
                "J-Pop ヒットチャート 邦楽 人気曲",
                "最新 J-Pop ベスト 邦楽",
                "Anime OST J-Pop 最新 ヒット",
                "Mrs. GREEN APPLE King Gnu Vaundy 優里 Aimer",
            ],
            hits_shelf_title: "Top Hits Japan (J-Pop 邦楽)",
            hits_shelf_sub: "Lagu dan rilisan terpopuler di Jepang saat ini",
            playlist_shelf_title: "Daftar Putar Populer Jepang",
            default_artists: &[
                "YOASOBI",
                "米津玄師",
                "Ado",
                "Official髭男dism",
                "Vaundy",
                "Mrs. GREEN APPLE",
                "King Gnu",
                "Fujii Kaze",
                "back number",
                "LiSA",
                "Aimer",
                "優里",
                "Aimyon"
            ],
            discover_queries: &[
                "J-Pop 最新 人気曲 邦楽",
                "Anime Opening & Ending Hits 邦楽",
                "Japanese City Pop Chill Lofi",
                "Rock Japan Best J-Rock Hits",
            ],
        },
        "KR" => RegionConfig {
            code: "KR",
            name: "Korea",
            gl: "KR",
            hl: "ko",
            trending_queries: &[
                "K-Pop Viral Hits Trending",
                "Melon Top 100 K-Pop",
                "New K-Pop Songs Trending",
                "Viral K-Pop TikTok",
            ],
            hits_queries: &[
                "Top Hits K-Pop",
                "Best K-Pop Hits",
                "K-Indie K-R&B Hits",
                "Popular K-Pop Playlists",
            ],
            hits_shelf_title: "Top Hits K-Pop & K-Indie",
            hits_shelf_sub: "Tangga lagu K-Pop terpopuler saat ini",
            playlist_shelf_title: "Daftar Putar Pilihan K-Pop",
            default_artists: &["NewJeans", "IVE", "BTS", "BLACKPINK", "aespa", "IU", "LE SSERAFIM", "SEVENTEEN"],
            discover_queries: &[
                "Fresh K-Indie Chill",
                "K-R&B New Releases",
                "Hidden K-Pop Gems",
            ],
        },
        "US" => RegionConfig {
            code: "US",
            name: "Global / US",
            gl: "US",
            hl: "en",
            trending_queries: &[
                "Billboard Hot 100 Trending",
                "Viral Songs Global TikTok",
                "Today's Top Hits Global",
                "Trending Pop Music USA",
            ],
            hits_queries: &[
                "Today's Top Hits",
                "Billboard Hot 100 Hits",
                "Global Pop Hits",
                "Top 50 Global Songs",
            ],
            hits_shelf_title: "Today's Top Hits (US & Global)",
            hits_shelf_sub: "Lagu-lagu terpopuler tangga musik global",
            playlist_shelf_title: "Global Featured Playlists",
            default_artists: &["Taylor Swift", "The Weeknd", "Bruno Mars", "Billie Eilish", "Post Malone", "Ariana Grande", "Kendrick Lamar"],
            discover_queries: &[
                "Fresh Indie Pop Releases",
                "New Alt Rock Releases",
                "Discover Weekly Global",
            ],
        },
        "GB" => RegionConfig {
            code: "GB",
            name: "United Kingdom",
            gl: "GB",
            hl: "en-GB",
            trending_queries: &[
                "Official UK Top 40 Singles",
                "UK Trending Music Hits",
                "British Pop & Rock Hits",
                "UK Viral Songs",
            ],
            hits_queries: &[
                "UK Top Hits",
                "Best British Rock & Pop",
                "UK Indie Hits",
                "British Chart Hits",
            ],
            hits_shelf_title: "UK Top 40 & British Hits",
            hits_shelf_sub: "Tangga musik terpopuler Britania Raya",
            playlist_shelf_title: "Daftar Putar Pilihan UK",
            default_artists: &["Coldplay", "Ed Sheeran", "Dua Lipa", "Adele", "Arctic Monkeys", "Sam Fender", "Oasis"],
            discover_queries: &[
                "Fresh British Indie Rock",
                "UK Acoustic Chill",
                "New UK Alternative",
            ],
        },
        _ => RegionConfig {
            code: "ID",
            name: "Indonesia",
            gl: "ID",
            hl: "id",
            trending_queries: &[
                "Lagu Viral Trending Indonesia",
                "Chart Lagu Viral Indonesia Terbaru",
                "Musik Hits Populer Indonesia Minggu Ini",
                "Lagu FYP Viral Hits Indonesia",
            ],
            hits_queries: &[
                "Top Hits Indonesia",
                "Lagu Pop Indonesia Terpopuler",
                "Chart Musik Indonesia Terbaik",
                "Indonesian Pop Hits Terbaik",
            ],
            hits_shelf_title: "Top Hits Indonesia",
            hits_shelf_sub: "Lagu terpopuler dan paling sering diputar saat ini",
            playlist_shelf_title: "Playlist Pilihan Indonesia",
            default_artists: &["Tulus", "Hindia", "Sal Priadi", "Sheila On 7", "Nadin Amizah", "Bernadya"],
            discover_queries: &[
                "Fresh Indie Pop Indonesia Discover",
                "Lagu Baru Rilis Pop Indie Indonesia",
                "Hidden Gems Musik Indonesia Terbaik",
            ],
        },
    }
}

/// Atomic file write: crash mid-write leaves the old file intact instead of truncated JSON.
fn write_atomic(path: &std::path::Path, contents: impl AsRef<[u8]>) {
    let Some(parent) = path.parent() else { return };
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else { return };
    let tmp = parent.join(format!(".{name}.tmp"));
    if std::fs::write(&tmp, contents).is_ok() {
        let _ = std::fs::rename(&tmp, path);
    } else {
        let _ = std::fs::remove_file(&tmp);
    }
}

impl YtMusicExtractor {
    pub fn new() -> Result<Self> {
        let bg_bin = find_botguard_bin();
        let app_dir = resolve_app_data_dir();
        let mut builder = RustyPipe::builder()
            .storage_dir(app_dir)
            .user_agent(DESKTOP_BROWSER_UA)
            .po_token_cache();
        if bg_bin.exists() {
            builder = builder.botguard_bin(bg_bin.as_os_str());
        }
        let rp = builder
            .build()
            .map_err(|e| anyhow!("Failed to initialize RustyPipe: {e}"))?;
        let http = Client::builder()
            .user_agent(DESKTOP_BROWSER_UA)
            .pool_max_idle_per_host(16)
            .tcp_nodelay(true)
            .connect_timeout(std::time::Duration::from_secs(8))
            .timeout(std::time::Duration::from_secs(60))
            .build()?;
        Ok(Self {
            rp: Arc::new(RwLock::new(rp)),
            http,
            url_cache: Arc::new(RwLock::new(HashMap::new())),
            quality_preference: Arc::new(RwLock::new("high".to_string())),
            cached_visitor_data: Arc::new(RwLock::new(None)),
        })
    }

    pub async fn reload_rp(&self) -> Result<()> {
        let bg_bin = find_botguard_bin();
        let app_dir = resolve_app_data_dir();
        let mut builder = RustyPipe::builder()
            .storage_dir(app_dir)
            .user_agent(DESKTOP_BROWSER_UA)
            .po_token_cache();
        if bg_bin.exists() {
            builder = builder.botguard_bin(bg_bin.as_os_str());
        }
        let new_rp = builder
            .build()
            .map_err(|e| anyhow!("Failed to re-initialize RustyPipe: {e}"))?;
        *self.rp.write().await = new_rp;
        Ok(())
    }

    pub async fn set_quality_preference(&self, quality: String) {
        let normalized = normalize_quality(&quality).to_string();
        let changed = *self.quality_preference.read().await != normalized;
        *self.quality_preference.write().await = normalized;
        if changed {
            // URLs cached under the old ceiling would ignore the new preference.
            self.url_cache.write().await.clear();
        }
    }

    pub async fn get_cached_stream_url(&self, video_id: &str) -> Option<ResolvedStream> {
        self.url_cache.read().await.get(video_id).cloned()
    }

    /// Bounded cache write: expired entries are dropped first, then a hard ceiling
    /// keeps a long listening session from growing this map without limit.
    async fn put_cached_stream_url(&self, video_id: &str, resolved: ResolvedStream) {
        let mut cache = self.url_cache.write().await;
        // Drop expired URLs eagerly: playing one later would fail with a dead CDN link.
        cache.retain(|_, v| !v.is_expired());
        if cache.len() >= 500 {
            cache.retain(|_, v| !v.is_expired());
            if cache.len() >= 500 {
                cache.clear();
            }
        }
        cache.insert(video_id.to_string(), resolved);
    }

    /// Drop a media URL after the CDN rejects it; the next resolve must use a fresh URL.
    pub async fn invalidate_stream_cache(&self, video_id: &str) {
        self.url_cache.write().await.remove(video_id);
        // Also purge the on-disk copy: the resolved URL is dead or replaced.
        let cache_dir = resolve_app_data_dir().join("stream_url_cache");
        let safe_id = crate::downloader::sanitize_video_id(video_id);
        let _ = tokio::task::spawn_blocking(move || {
            // Remove every quality variant plus the legacy unkeyed file.
            if let Ok(entries) = std::fs::read_dir(&cache_dir) {
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().to_string();
                    if name == format!("{safe_id}.json") || name.starts_with(&format!("{safe_id}.")) {
                        let _ = std::fs::remove_file(entry.path());
                    }
                }
            }
        })
        .await;
    }

    /// Persistent URL metadata cache (video_id → resolved stream). Lets any previously
    /// resolved song start instantly on the next run, even before the in-memory map warms.
    async fn disk_url_file(&self, video_id: &str) -> std::path::PathBuf {
        // Keyed by quality too: a preference change must not resurrect the old
        // quality's URL from disk after restart (memory cache is cleared, disk wasn't).
        let pref = self.quality_preference.read().await;
        let q = normalize_quality(&pref);
        resolve_app_data_dir().join("stream_url_cache").join(format!("{}.{q}.json", crate::downloader::sanitize_video_id(video_id)))
    }

    async fn store_disk_url(&self, video_id: &str, resolved: ResolvedStream) {
        let path = self.disk_url_file(video_id).await;
        tokio::task::spawn_blocking(move || {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if let Ok(bytes) = serde_json::to_vec(&resolved) {
                let tmp = path.with_extension("json.tmp");
                if std::fs::write(&tmp, bytes).is_ok() {
                    let _ = std::fs::rename(&tmp, path);
                }
            }
        });
    }

    async fn load_disk_url(&self, video_id: &str) -> Option<ResolvedStream> {
        let path = self.disk_url_file(video_id).await;
        tokio::task::spawn_blocking(move || {
            let data = std::fs::read(&path).ok()?;
            let resolved: ResolvedStream = serde_json::from_slice(&data).ok()?;
            if resolved.is_expired() {
                let _ = std::fs::remove_file(&path);
                return None;
            }
            Some(resolved)
        })
        .await
        .ok()
        .flatten()
    }

    pub fn http_client(&self) -> &Client {
        &self.http
    }

    /// Reuse the warm HTTP/2 connection pool for instant media chunk fetching.
    pub fn stream_http_client(&self, _stream_url: &str) -> Result<Client> {
        Ok(self.http.clone())
    }

    /// Downloads entire audio stream using chunked Range requests to prevent YouTube throttling.
    pub async fn download_stream_bytes(
        &self,
        url: &str,
        total_len_hint: Option<u64>,
    ) -> Result<Vec<u8>> {
        let chunk_size: u64 = 512 * 1024;
        let mut data = Vec::new();
        let mut start: u64 = 0;
        let mut total_len = total_len_hint.unwrap_or(0);

        while total_len == 0 || start < total_len {
            let end = if total_len > 0 {
                (start + chunk_size - 1).min(total_len - 1)
            } else {
                start + chunk_size - 1
            };

            let resp = self
                .http
                .get(url)
                .header("Range", format!("bytes={}-{}", start, end))
                .send()
                .await?;

            if total_len == 0 {
                if let Some(cr) = resp.headers().get("content-range").and_then(|v| v.to_str().ok()) {
                    if let Some(pos) = cr.rfind('/') {
                        if let Ok(parsed) = cr[pos + 1..].trim().parse::<u64>() {
                            total_len = parsed;
                        }
                    }
                }
            }

            let bytes = resp.bytes().await?;
            if bytes.is_empty() {
                break;
            }
            let len = bytes.len() as u64;
            data.extend_from_slice(&bytes);
            start += len;
        }

        if data.is_empty() {
            return Err(anyhow!("Downloaded 0 bytes from audio stream"));
        }
        Ok(data)
    }

    /// Background warm-up of stream URLs (limited to 1 track on desktop and 0 on Android to avoid network/CPU storms).
    pub fn warmup_tracks(&self, _video_ids: Vec<String>) {
        // Warm-up on search/feed disabled so search & home feed stay 100% lightweight on Android and Desktop
    }

    /// Set YouTube Music authentication cookie for full web session sync.
    pub async fn yt_set_cookie(&self, cookie: String) -> Result<()> {
        let trimmed = cookie.trim().to_string();
        if trimmed.is_empty() {
            return Err(anyhow!("Cookie string is empty"));
        }

        let app_dir = resolve_app_data_dir();
        let _ = std::fs::create_dir_all(&app_dir);

        // 1. Save to dedicated youtube_session.json (isolated from RustyPipe's cache)
        let session_path = app_dir.join("youtube_session.json");
        let val = serde_json::json!({
            "cookie": trimmed,
            "updated_at": SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
        });
        write_atomic(&session_path, serde_json::to_string(&val).unwrap_or_default());

        // 2. Remove auth_cookie from rustypipe_cache.json so RustyPipe doesn't panic on 302 visitor_data
        let cache_path = app_dir.join("rustypipe_cache.json");
        if cache_path.exists() {
            if let Ok(text) = std::fs::read_to_string(&cache_path) {
                if let Ok(mut c_val) = serde_json::from_str::<serde_json::Value>(&text) {
                    if let Some(obj) = c_val.as_object_mut() {
                        obj.remove("auth_cookie");
                        write_atomic(&cache_path, serde_json::to_string(&c_val).unwrap_or_default());
                    }
                }
            }
        }

        self.reload_rp().await?;
        Ok(())
    }

    /// Log out from YouTube OAuth and/or Cookie session.
    pub async fn yt_logout(&self) -> Result<()> {
        let app_dir = resolve_app_data_dir();
        let session_path = app_dir.join("youtube_session.json");
        let _ = std::fs::remove_file(&session_path);
        let cache_path = app_dir.join("rustypipe_cache.json");
        if cache_path.exists() {
            if let Ok(text) = std::fs::read_to_string(&cache_path) {
                if let Ok(mut val) = serde_json::from_str::<serde_json::Value>(&text) {
                    if let Some(obj) = val.as_object_mut() {
                        obj.remove("auth_cookie");
                        obj.remove("oauth_token");
                        write_atomic(&cache_path, serde_json::to_string(&val).unwrap_or_default());
                    }
                }
            }
        }
        let _ = self.rp.read().await.user_auth_logout().await;
        let _ = self.rp.read().await.user_auth_remove_cookie().await;
        let _ = self.reload_rp().await;
        Ok(())
    }

    pub fn get_auth_cookie(&self) -> Option<String> {
        let app_dir = resolve_app_data_dir();
        let session_path = app_dir.join("youtube_session.json");
        if session_path.exists() {
            if let Ok(text) = std::fs::read_to_string(&session_path) {
                if let Ok(val) = serde_json::from_str::<serde_json::Value>(&text) {
                    if let Some(c) = val.get("cookie").and_then(|c| c.as_str()) {
                        let trimmed = c.trim();
                        if !trimmed.is_empty() {
                            return Some(trimmed.to_string());
                        }
                    }
                }
            }
        }

        // Migration fallback: check old rustypipe_cache.json
        let cache_path = app_dir.join("rustypipe_cache.json");
        if cache_path.exists() {
            if let Ok(text) = std::fs::read_to_string(&cache_path) {
                if let Ok(mut val) = serde_json::from_str::<serde_json::Value>(&text) {
                    if let Some(c) = val.get("auth_cookie").and_then(|ac| ac.get("cookie")).and_then(|c| c.as_str()) {
                        let trimmed = c.trim().to_string();
                        if !trimmed.is_empty() {
                            let s_val = serde_json::json!({ "cookie": &trimmed });
                            write_atomic(&session_path, serde_json::to_string(&s_val).unwrap_or_default());
                            if let Some(obj) = val.as_object_mut() {
                                obj.remove("auth_cookie");
                                write_atomic(&cache_path, serde_json::to_string(&val).unwrap_or_default());
                            }
                            return Some(trimmed);
                        }
                    }
                }
            }
        }
        None
    }

    /// Background Session Auto-Renewal: touches music.youtube.com and updates session cookies before expiry.
    pub async fn renew_session(&self) -> Result<()> {
        let Some(cookie_str) = self.get_auth_cookie() else { return Ok(()); };
        let origin = "https://music.youtube.com";
        let auth_header = compute_sapisid_hash(&cookie_str, origin);

        let mut req = self.http.get("https://music.youtube.com/")
            .header("User-Agent", DESKTOP_BROWSER_UA)
            .header("Cookie", &cookie_str);
        if let Some(ref ah) = auth_header {
            req = req.header("Authorization", ah);
        }

        if let Ok(resp) = req.send().await {
            let mut new_cookies = HashMap::new();
            for val in resp.headers().get_all(reqwest::header::SET_COOKIE) {
                if let Ok(s) = val.to_str() {
                    if let Some(first) = s.split(';').next() {
                        if let Some((k, v)) = first.split_once('=') {
                            new_cookies.insert(k.trim().to_string(), v.trim().to_string());
                        }
                    }
                }
            }
            if !new_cookies.is_empty() {
                let mut current_map = HashMap::new();
                for part in cookie_str.split(';') {
                    if let Some((k, v)) = part.trim().split_once('=') {
                        current_map.insert(k.trim().to_string(), v.trim().to_string());
                    }
                }
                for (k, v) in new_cookies {
                    current_map.insert(k, v);
                }
                let merged: String = current_map.into_iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ");
                let _ = self.yt_set_cookie(merged).await;
            }
        }
        Ok(())
    }

    pub async fn yt_create_playlist(
        &self,
        title: &str,
        description: Option<&str>,
        video_ids: Vec<String>,
    ) -> Result<String> {
        let Some(cookie_str) = self.get_auth_cookie() else {
            return Err(anyhow!("Belum login ke YouTube Music (sesi cookie tidak ditemukan)"));
        };

        let origin = "https://music.youtube.com";
        let auth_header = compute_sapisid_hash(&cookie_str, origin)
            .ok_or_else(|| anyhow!("SAPISID cookie tidak ditemukan dalam sesi login"))?;

        let payload = serde_json::json!({
            "context": {
                "client": {
                    "clientName": "WEB_REMIX",
                    "clientVersion": "1.20241028.01.00",
                    "hl": "id",
                    "gl": "ID"
                }
            },
            "title": title,
            "description": description.unwrap_or(""),
            "privacyStatus": "PRIVATE",
            "videoIds": video_ids
        });

        let resp = self.http
            .post("https://music.youtube.com/youtubei/v1/playlist/create")
            .header("Content-Type", "application/json")
            .header("User-Agent", DESKTOP_BROWSER_UA)
            .header("Origin", origin)
            .header("Referer", "https://music.youtube.com/")
            .header("Cookie", &cookie_str)
            .header("Authorization", &auth_header)
            .header("X-Origin", origin)
            .header("X-YouTube-Client-Name", "67")
            .header("X-YouTube-Client-Version", "1.20241028.01.00")
            .header("X-Goog-AuthUser", "0")
            .json(&payload)
            .send()
            .await
            .map_err(|e| anyhow!("Gagal menghubungi YouTube Music: {e}"))?;

        let status = resp.status();
        let resp_text = resp.text().await.unwrap_or_default();

        if !status.is_success() {
            return Err(anyhow!("Gagal membuat playlist di YouTube ({status}): {resp_text}"));
        }

        let json: serde_json::Value = serde_json::from_str(&resp_text)
            .map_err(|e| anyhow!("Format response playlist tidak valid: {e}"))?;

        if let Some(id) = json.get("playlistId").and_then(|v| v.as_str()) {
            let pl_id = id.to_string();
            if !video_ids.is_empty() {
                if let Err(e) = self.yt_add_tracks_to_playlist(&pl_id, &video_ids).await {
                    return Err(anyhow!("Playlist dibuat ({pl_id}) tapi lagu gagal ditambahkan: {e}"));
                }
            }
            Ok(pl_id)
        } else if let Some(err) = json.get("error").and_then(|v| v.get("message")).and_then(|m| m.as_str()) {
            Err(anyhow!("YouTube Music error: {err}"))
        } else if let Some(browse_id) = json.pointer("/command/browseEndpoint/browseId").and_then(|v| v.as_str()) {
            let pl_id = browse_id.trim_start_matches("VL").to_string();
            if !video_ids.is_empty() {
                if let Err(e) = self.yt_add_tracks_to_playlist(&pl_id, &video_ids).await {
                    return Err(anyhow!("Playlist dibuat ({pl_id}) tapi lagu gagal ditambahkan: {e}"));
                }
            }
            Ok(pl_id)
        } else {
            Err(anyhow!("ID playlist tidak ditemukan dalam response: {resp_text}"))
        }
    }

    pub async fn yt_add_tracks_to_playlist(
        &self,
        playlist_id: &str,
        video_ids: &[String],
    ) -> Result<()> {
        if video_ids.is_empty() {
            return Ok(());
        }
        let Some(cookie_str) = self.get_auth_cookie() else {
            return Err(anyhow!("Belum login ke YouTube Music (sesi cookie tidak ditemukan)"));
        };

        let clean_pid = if playlist_id.starts_with("VL") {
            &playlist_id[2..]
        } else {
            playlist_id
        };

        let origin = "https://www.youtube.com";
        let auth_header = compute_sapisid_hash(&cookie_str, origin)
            .ok_or_else(|| anyhow!("SAPISID cookie tidak ditemukan"))?;

        let actions: Vec<serde_json::Value> = video_ids
            .iter()
            .map(|vid| serde_json::json!({
                "action": "ACTION_ADD_VIDEO",
                "addedVideoId": vid
            }))
            .collect();

        let payload = serde_json::json!({
            "context": {
                "client": {
                    "clientName": "WEB",
                    "clientVersion": "2.20241028.01.00",
                    "hl": "en",
                    "gl": "US"
                }
            },
            "playlistId": clean_pid,
            "actions": actions
        });

        let resp = self.http
            .post("https://www.youtube.com/youtubei/v1/browse/edit_playlist")
            .header("Content-Type", "application/json")
            .header("User-Agent", DESKTOP_BROWSER_UA)
            .header("Origin", origin)
            .header("Referer", "https://www.youtube.com/")
            .header("Cookie", &cookie_str)
            .header("Authorization", &auth_header)
            .header("X-YouTube-Client-Name", "1")
            .header("X-YouTube-Client-Version", "2.20241028.01.00")
            .header("X-Goog-AuthUser", "0")
            .json(&payload)
            .send()
            .await
            .map_err(|e| anyhow!("Gagal menambahkan tracks ke playlist YouTube: {e}"))?;

        let status = resp.status();
        let resp_text = resp.text().await.unwrap_or_default();

        if !status.is_success() {
            return Err(anyhow!("Gagal update playlist YouTube ({status}): {resp_text}"));
        }

        Ok(())
    }

    /// Delete a playlist owned by the signed-in account (InnerTube playlist/delete).
    pub async fn yt_delete_playlist(&self, playlist_id: &str) -> Result<()> {
        let Some(cookie_str) = self.get_auth_cookie() else {
            return Err(anyhow!("Belum login ke YouTube Music (sesi cookie tidak ditemukan)"));
        };

        let clean_pid = if playlist_id.starts_with("VL") {
            &playlist_id[2..]
        } else {
            playlist_id
        };

        let origin = "https://music.youtube.com";
        let auth_header = compute_sapisid_hash(&cookie_str, origin)
            .ok_or_else(|| anyhow!("SAPISID cookie tidak ditemukan"))?;

        let payload = serde_json::json!({ "playlistId": clean_pid });

        let resp = self.http
            .post("https://music.youtube.com/youtubei/v1/playlist/delete")
            .header("Content-Type", "application/json")
            .header("User-Agent", DESKTOP_BROWSER_UA)
            .header("Origin", origin)
            .header("Referer", "https://music.youtube.com/")
            .header("Cookie", &cookie_str)
            .header("Authorization", &auth_header)
            .header("X-YouTube-Client-Name", "1")
            .header("X-YouTube-Client-Version", "2.20241028.01.00")
            .header("X-Goog-AuthUser", "0")
            .json(&payload)
            .send()
            .await
            .map_err(|e| anyhow!("Gagal menghapus playlist di YouTube Music: {e}"))?;

        let status = resp.status();
        if !status.is_success() {
            let resp_text = resp.text().await.unwrap_or_default();
            return Err(anyhow!("Gagal menghapus playlist di YouTube ({status}): {resp_text}"));
        }

        Ok(())
    }

    pub async fn yt_like_track(&self, video_id: &str, is_liked: bool) -> Result<()> {
        let Some(cookie_str) = self.get_auth_cookie() else {
            return Err(anyhow!("Belum login ke YouTube Music (sesi cookie tidak ditemukan)"));
        };
        let origin = "https://music.youtube.com";
        let auth_header = compute_sapisid_hash(&cookie_str, origin)
            .ok_or_else(|| anyhow!("Token autentikasi YouTube SAPISID tidak valid"))?;

        let endpoint = if is_liked {
            "https://music.youtube.com/youtubei/v1/like/like"
        } else {
            "https://music.youtube.com/youtubei/v1/like/removelike"
        };

        let payload = serde_json::json!({
            "context": {
                "client": {
                    "clientName": "WEB_REMIX",
                    "clientVersion": "1.20241028.01.00",
                    "hl": "en",
                    "gl": "US"
                }
            },
            "target": {
                "videoId": video_id
            }
        });

        let resp = self.http
            .post(endpoint)
            .header("Content-Type", "application/json")
            .header("User-Agent", DESKTOP_BROWSER_UA)
            .header("Origin", origin)
            .header("Referer", "https://music.youtube.com/")
            .header("Cookie", &cookie_str)
            .header("Authorization", &auth_header)
            .header("X-YouTube-Client-Name", "67")
            .header("X-YouTube-Client-Version", "1.20241028.01.00")
            .header("X-Goog-AuthUser", "0")
            .json(&payload)
            .send()
            .await
            .map_err(|e| anyhow!("Gagal mengirim like ke YouTube Music: {e}"))?;

        let status = resp.status();
        if !status.is_success() {
            let resp_text = resp.text().await.unwrap_or_default();
            return Err(anyhow!("Gagal memperbarui like di YouTube ({status}): {resp_text}"));
        }

        Ok(())
    }

    pub async fn yt_add_track_to_playlist(
        &self,
        playlist_id: &str,
        video_id: &str,
    ) -> Result<()> {
        self.yt_add_tracks_to_playlist(playlist_id, &[video_id.to_string()]).await
    }

    /// Check whether the current YouTube Music session cookie is authenticated and not expired.
    pub async fn yt_is_authenticated(&self) -> bool {
        let Some(cookie_str) = self.get_auth_cookie() else {
            return false;
        };
        // Quick verification: auth cookie must contain SAPISID or __Secure-3PAPISID
        if !cookie_str.contains("SAPISID") && !cookie_str.contains("__Secure-3PAPISID") {
            return false;
        }

        let origin = "https://music.youtube.com";
        let Some(auth_header) = compute_sapisid_hash(&cookie_str, origin) else {
            return false;
        };

        let payload = serde_json::json!({
            "context": {
                "client": {
                    "clientName": "WEB_REMIX",
                    "clientVersion": "1.20241028.01.00",
                    "hl": "id",
                    "gl": "ID"
                }
            },
            "browseId": "FEmusic_liked_playlists"
        });

        if let Ok(resp) = self.http
            .post("https://music.youtube.com/youtubei/v1/browse")
            .header("Content-Type", "application/json")
            .header("User-Agent", DESKTOP_BROWSER_UA)
            .header("Origin", origin)
            .header("Referer", "https://music.youtube.com/")
            .header("Cookie", &cookie_str)
            .header("Authorization", &auth_header)
            .header("X-Origin", origin)
            .header("X-YouTube-Client-Name", "67")
            .header("X-YouTube-Client-Version", "1.20241028.01.00")
            .header("X-Goog-AuthUser", "0")
            .json(&payload)
            .send()
            .await
        {
            if let Ok(text) = resp.text().await {
                if text.contains("\"key\": \"logged_in\",\n          \"value\": \"1\"")
                    || text.contains("\"key\": \"logged_in\",\r\n          \"value\": \"1\"")
                    || text.contains("\"key\":\"logged_in\",\"value\":\"1\"")
                    || text.contains("musicTwoRowItemRenderer")
                    || text.contains("musicResponsiveListItemRenderer") {
                    return true;
                }
            }
        }

        false
    }

    pub async fn innertube_browse(&self, browse_id: &str) -> Option<serde_json::Value> {
        let cookie_str = self.get_auth_cookie()?;
        let origin = "https://music.youtube.com";
        let auth_header = compute_sapisid_hash(&cookie_str, origin)?;

        let payload = serde_json::json!({
            "context": {
                "client": {
                    "clientName": "WEB_REMIX",
                    "clientVersion": "1.20241028.01.00",
                    "hl": "id",
                    "gl": "ID"
                }
            },
            "browseId": browse_id
        });

        let resp = self.http
            .post("https://music.youtube.com/youtubei/v1/browse")
            .header("Content-Type", "application/json")
            .header("User-Agent", DESKTOP_BROWSER_UA)
            .header("Origin", origin)
            .header("Referer", "https://music.youtube.com/")
            .header("Cookie", &cookie_str)
            .header("Authorization", &auth_header)
            .header("X-Origin", origin)
            .header("X-YouTube-Client-Name", "67")
            .header("X-YouTube-Client-Version", "1.20241028.01.00")
            .header("X-Goog-AuthUser", "0")
            .json(&payload)
            .timeout(Duration::from_secs(12))
            .send()
            .await
            .ok()?;

        if resp.status().is_success() {
            resp.json::<serde_json::Value>().await.ok()
        } else {
            None
        }
    }

    /// Fetch logged in YouTube account display name, email/handle, and avatar.
    pub async fn fetch_yt_account_info(&self) -> (Option<String>, Option<String>, Option<String>) {
        let cookie_str = match self.get_auth_cookie() {
            Some(c) => c,
            None => return (None, None, None),
        };
        let origin = "https://music.youtube.com";
        let auth_header = match compute_sapisid_hash(&cookie_str, origin) {
            Some(a) => a,
            None => return (None, None, None),
        };
        let payload = serde_json::json!({
            "context": {
                "client": {
                    "clientName": "WEB_REMIX",
                    "clientVersion": "1.20241028.01.00",
                    "hl": "id",
                    "gl": "ID"
                }
            }
        });
        let resp = match self.http
            .post("https://music.youtube.com/youtubei/v1/account/account_menu")
            .header("Content-Type", "application/json")
            .header("User-Agent", DESKTOP_BROWSER_UA)
            .header("Origin", origin)
            .header("Referer", "https://music.youtube.com/")
            .header("Cookie", &cookie_str)
            .header("Authorization", &auth_header)
            .header("X-Origin", origin)
            .header("X-YouTube-Client-Name", "67")
            .header("X-YouTube-Client-Version", "1.20241028.01.00")
            .json(&payload)
            .send()
            .await {
                Ok(r) => r,
                Err(_) => return (None, None, None),
            };
        if let Ok(data) = resp.json::<serde_json::Value>().await {
            let header = data.pointer("/actions/0/openPopupAction/popup/multiPageMenuRenderer/header/activeAccountHeaderRenderer");
            if let Some(h) = header {
                let name = h.pointer("/accountName/runs/0/text").and_then(|v| v.as_str()).map(ToString::to_string);
                let email = h.pointer("/email/runs/0/text")
                    .or_else(|| h.pointer("/channelHandle/runs/0/text"))
                    .and_then(|v| v.as_str())
                    .map(ToString::to_string);
                let avatar = h.pointer("/accountPhoto/thumbnails/0/url")
                    .or_else(|| h.pointer("/accountPhoto/thumbnails/1/url"))
                    .and_then(|v| v.as_str())
                    .map(|s| {
                        if s.starts_with("//") {
                            format!("https:{}", s)
                        } else {
                            s.to_string()
                        }
                    });
                return (name, email, avatar);
            }
        }
        (None, None, None)
    }

    /// Instant local status check (reads cached session and cookie from disk, 0ms latency).
    pub async fn yt_get_status(&self) -> YtAccountSyncResult {
        let cookie_opt = self.get_auth_cookie();
        if cookie_opt.is_none() {
            return YtAccountSyncResult {
                logged_in: false,
                auth_method: "None".to_string(),
                auth_status: "LoggedOut".to_string(),
                history: Vec::new(),
                liked_tracks: Vec::new(),
                playlists: Vec::new(),
                account_name: None,
                account_email: None,
                account_avatar: None,
            };
        }

        let app_dir = resolve_app_data_dir();
        let session_path = app_dir.join("youtube_session.json");
        if let Ok(text) = std::fs::read_to_string(&session_path) {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&text) {
                let playlists: Vec<YtSyncedPlaylist> = val.get("playlists")
                    .and_then(|p| serde_json::from_value(p.clone()).ok())
                    .unwrap_or_default();
                let liked_tracks: Vec<TrackInfo> = val.get("liked_tracks")
                    .and_then(|l| serde_json::from_value(l.clone()).ok())
                    .unwrap_or_default();
                let history: Vec<TrackInfo> = val.get("history")
                    .and_then(|h| serde_json::from_value(h.clone()).ok())
                    .unwrap_or_default();
                let mut account_name = val.get("account_name").and_then(|v| v.as_str()).map(ToString::to_string);
                let mut account_email = val.get("account_email").and_then(|v| v.as_str()).map(ToString::to_string);
                let mut account_avatar = val.get("account_avatar").and_then(|v| v.as_str()).map(ToString::to_string);

                if account_name.is_none() && account_avatar.is_none() {
                    let (n, e, a) = self.fetch_yt_account_info().await;
                    if n.is_some() || a.is_some() {
                        account_name = n;
                        account_email = e;
                        account_avatar = a;
                        if let Ok(mut map) = serde_json::from_value::<serde_json::Map<String, serde_json::Value>>(val) {
                            if let Some(ref n) = account_name { map.insert("account_name".into(), serde_json::Value::String(n.clone())); }
                            if let Some(ref e) = account_email { map.insert("account_email".into(), serde_json::Value::String(e.clone())); }
                            if let Some(ref a) = account_avatar { map.insert("account_avatar".into(), serde_json::Value::String(a.clone())); }
                            write_atomic(&session_path, serde_json::to_string(&map).unwrap_or_default());
                        }
                    }
                }

                return YtAccountSyncResult {
                    logged_in: true,
                    auth_method: "Cookie Session".to_string(),
                    auth_status: "Authenticated".to_string(),
                    history,
                    liked_tracks,
                    playlists,
                    account_name,
                    account_email,
                    account_avatar,
                };
            }
        }

        let (account_name, account_email, account_avatar) = self.fetch_yt_account_info().await;
        YtAccountSyncResult {
            logged_in: true,
            auth_method: "Cookie Session".to_string(),
            auth_status: "Authenticated".to_string(),
            history: Vec::new(),
            liked_tracks: Vec::new(),
            playlists: Vec::new(),
            account_name,
            account_email,
            account_avatar,
        }
    }

    /// Synchronize history, liked tracks, and saved playlists from the logged-in YouTube account.
    pub async fn yt_sync_account(&self) -> Result<YtAccountSyncResult> {
        let has_cookie = self.get_auth_cookie().is_some();

        if !has_cookie {
            return Ok(YtAccountSyncResult {
                logged_in: false,
                auth_method: "None".to_string(),
                auth_status: "LoggedOut".to_string(),
                history: Vec::new(),
                liked_tracks: Vec::new(),
                playlists: Vec::new(),
                account_name: None,
                account_email: None,
                account_avatar: None,
            });
        }

        let auth_method = "Cookie Session".to_string();

        let (liked_pl_json, library_pl_json, corpus_pl_json, liked_json, hist_json) = tokio::join!(
            self.innertube_browse("FEmusic_liked_playlists"),
            self.innertube_browse("FEmusic_library_landing"),
            self.innertube_browse("FEmusic_library_corpus_track_types_playlists"),
            self.innertube_browse("VLLM"),
            self.innertube_browse("FEmusic_history")
        );

        let mut liked_tracks = liked_json.as_ref().map(parse_tracks_from_json).unwrap_or_default();
        if liked_tracks.is_empty() {
            if let Some(se_val) = self.innertube_browse("VLSE").await {
                liked_tracks = parse_tracks_from_json(&se_val);
            }
        }
        let history = hist_json.as_ref().map(parse_tracks_from_json).unwrap_or_default();

        let mut playlist_metas = Vec::new();
        if let Some(ref pl_val) = liked_pl_json {
            find_playlists_in_json(pl_val, &mut playlist_metas);
        }
        if let Some(ref pl_val) = library_pl_json {
            find_playlists_in_json(pl_val, &mut playlist_metas);
        }
        if let Some(ref pl_val) = corpus_pl_json {
            find_playlists_in_json(pl_val, &mut playlist_metas);
        }

        let playlist_futures = playlist_metas.into_iter().take(30).map(|(pid, name)| {
            let pid_clone = pid.clone();
            async move {
                let tracks = if let Some(pl_data) = self.innertube_browse(&pid_clone).await {
                    parse_tracks_from_json(&pl_data)
                } else {
                    Vec::new()
                };
                YtSyncedPlaylist {
                    id: pid_clone.trim_start_matches("VL").to_string(),
                    name,
                    tracks,
                }
            }
        });

        let playlists = futures_util::future::join_all(playlist_futures).await;

        let found_items = !playlists.is_empty() || !liked_tracks.is_empty() || !history.is_empty();
        let is_authed = found_items || self.yt_is_authenticated().await;

        let (account_name, account_email, account_avatar) = self.fetch_yt_account_info().await;
        let res = YtAccountSyncResult {
            logged_in: is_authed,
            auth_method: if is_authed { auth_method } else { "None".to_string() },
            auth_status: if is_authed { "Authenticated".to_string() } else { "Expired".to_string() },
            history,
            liked_tracks,
            playlists,
            account_name,
            account_email,
            account_avatar,
        };

        if is_authed {
            if let Some(cookie) = self.get_auth_cookie() {
                let app_dir = resolve_app_data_dir();
                let session_path = app_dir.join("youtube_session.json");
                let mut prev_playlists = Vec::new();
                let mut prev_liked = Vec::new();
                let mut prev_hist = Vec::new();
                if let Ok(prev_text) = std::fs::read_to_string(&session_path) {
                    if let Ok(prev_val) = serde_json::from_str::<serde_json::Value>(&prev_text) {
                        if let Some(p) = prev_val.get("playlists").and_then(|v| serde_json::from_value(v.clone()).ok()) {
                            prev_playlists = p;
                        }
                        if let Some(l) = prev_val.get("liked_tracks").and_then(|v| serde_json::from_value(v.clone()).ok()) {
                            prev_liked = l;
                        }
                        if let Some(h) = prev_val.get("history").and_then(|v| serde_json::from_value(v.clone()).ok()) {
                            prev_hist = h;
                        }
                    }
                }

                let final_playlists = if !res.playlists.is_empty() { res.playlists.clone() } else { prev_playlists };
                let final_liked = if !res.liked_tracks.is_empty() { res.liked_tracks.clone() } else { prev_liked };
                let final_hist = if !res.history.is_empty() { res.history.clone() } else { prev_hist };

                let cache_val = serde_json::json!({
                    "cookie": cookie,
                    "playlists": &final_playlists,
                    "liked_tracks": &final_liked,
                    "history": &final_hist,
                    "account_name": &res.account_name,
                    "account_email": &res.account_email,
                    "account_avatar": &res.account_avatar,
                    "updated_at": SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
                });
                write_atomic(&session_path, serde_json::to_string(&cache_val).unwrap_or_default());
                let mut res = res;
                res.playlists = final_playlists;
                res.liked_tracks = final_liked;
                res.history = final_hist;
                return Ok(res);
            }
        }

        Ok(res)
    }

    /// Fetch Spotify playlist tracks and metadata using public embed endpoint without user credentials.
    pub async fn fetch_spotify_playlist(&self, url_or_id: &str) -> Result<SpotifyPlaylistInfo> {
        let clean = url_or_id.trim();
        let (kind, id) = if clean.contains("/album/") || clean.contains("album:") {
            let extracted = clean.split("/album/").nth(1)
                .or_else(|| clean.split("album:").nth(1))
                .and_then(|s| s.split('?').next())
                .and_then(|s| s.split('&').next())
                .unwrap_or(clean)
                .trim();
            ("album", extracted)
        } else if clean.contains("spotify.com") || clean.contains("spotify:") {
            let extracted = clean.split("/playlist/").nth(1)
                .or_else(|| clean.split("playlist:").nth(1))
                .and_then(|s| s.split('?').next())
                .and_then(|s| s.split('&').next())
                .unwrap_or(clean)
                .trim();
            ("playlist", extracted)
        } else {
            ("playlist", clean)
        };

        if id.is_empty() {
            return Err(anyhow!("ID / URL playlist Spotify tidak valid"));
        }

        let embed_url = format!("https://open.spotify.com/embed/{}/{}", kind, id);
        let resp = self.http
            .get(&embed_url)
            .header("User-Agent", DESKTOP_BROWSER_UA)
            .send()
            .await
            .map_err(|e| anyhow!("Gagal mengakses Spotify embed: {e}"))?;

        if !resp.status().is_success() {
            return Err(anyhow!("Spotify embed merespons status {}", resp.status()));
        }

        let html = resp.text().await.unwrap_or_default();
        let start_tag = "<script id=\"__NEXT_DATA__\"";
        let start_pos = html.find(start_tag).ok_or_else(|| anyhow!("Data playlist Spotify tidak ditemukan pada halaman"))?;
        let content_start = html[start_pos..].find('>').map(|i| start_pos + i + 1).ok_or_else(|| anyhow!("Format tag Spotify tidak sesuai"))?;
        let json_end = html[content_start..].find("</script>").ok_or_else(|| anyhow!("Format halaman Spotify tidak sesuai"))?;
        let json_str = &html[content_start..content_start + json_end];

        let root: serde_json::Value = serde_json::from_str(json_str)
            .map_err(|e| anyhow!("Gagal mem-parse metadata Spotify: {e}"))?;

        let entity = root.pointer("/props/pageProps/state/data/entity")
            .ok_or_else(|| anyhow!("Entitas playlist Spotify tidak ditemukan"))?;

        let title = entity.get("name")
            .or_else(|| entity.get("title"))
            .and_then(|v| v.as_str())
            .unwrap_or("Spotify Playlist")
            .to_string();

        let cover_url = entity.pointer("/visualIdentity/image/1/url")
            .or_else(|| entity.pointer("/visualIdentity/image/0/url"))
            .or_else(|| entity.pointer("/coverArt/sources/0/url"))
            .or_else(|| entity.pointer("/images/0/url"))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());

        let mut tracks = Vec::new();
        if let Some(track_list) = entity.get("trackList").and_then(|v| v.as_array()) {
            for t in track_list {
                let track_title = t.get("title").and_then(|v| v.as_str()).unwrap_or("").trim();
                let track_artist = t.get("subtitle")
                    .or_else(|| t.get("artist"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim();
                let duration_ms = t.get("duration").and_then(|v| v.as_u64());

                if !track_title.is_empty() {
                    tracks.push(SpotifyTrackItem {
                        title: track_title.to_string(),
                        artist: if track_artist.is_empty() { "Unknown Artist".to_string() } else { track_artist.to_string() },
                        duration_ms,
                    });
                }
            }
        }

        if tracks.is_empty() {
            return Err(anyhow!("Tidak ada lagu yang ditemukan di playlist Spotify ini (mungkin playlist kosong atau privat)."));
        }

        Ok(SpotifyPlaylistInfo {
            id: id.to_string(),
            title,
            cover_url,
            tracks,
        })
    }

    pub fn clean_video_track_title(raw_title: &str, channel_name: &str) -> (String, String) {
    static NOISE_REGEXES: LazyLock<Vec<regex::Regex>> = LazyLock::new(|| {
        [
            r"(?i)\s*[\(\[]\s*(official\s*)?(music\s*)?video\s*[\)\]]",
            r"(?i)\s*[\(\[]\s*official\s*audio\s*[\)\]]",
            r"(?i)\s*[\(\[]\s*(official\s*)?lyric(s)?\s*(video)?\s*[\)\]]",
            r"(?i)\s*[\(\[]\s*video\s*klip\s*[\)\]]",
            r"(?i)\s*[\(\[]\s*clip\s*officiel\s*[\)\]]",
            r"(?i)\s*[\(\[]\s*visualizer\s*[\)\]]",
            r"(?i)\s*[\(\[]\s*audio\s*[\)\]]",
            r"(?i)\s*[\(\[]\s*mv\s*[\)\]]",
            r"(?i)\s*[\(\[]\s*hd\s*[\)\]]",
            r"(?i)\s*[\(\[]\s*4k\s*[\)\]]",
            r"(?i)\s*[\(\[]\s*hq\s*[\)\]]",
        ]
        .iter()
        .filter_map(|p| regex::Regex::new(p).ok())
        .collect()
    });
    let mut title = raw_title.to_string();
    for re in NOISE_REGEXES.iter() {
        title = re.replace_all(&title, "").to_string();
    }
    let title = title.trim().to_string();

    if let Some((artist_part, song_part)) = title.split_once(" - ") {
        let a = artist_part.trim();
        let s = song_part.trim();
        if !a.is_empty() && !s.is_empty() {
            return (s.to_string(), a.to_string());
        }
    }

    let artist = if !channel_name.is_empty() && !channel_name.eq_ignore_ascii_case("youtube") {
        channel_name.trim().trim_end_matches(" - Topic").trim().to_string()
    } else {
        "Unknown Artist".to_string()
    };
    (title, artist)
}

    pub fn is_music_track_candidate(title: &str, duration: u32) -> bool {
        // Standard songs are between 40 seconds and 600 seconds (10 minutes)
        if duration > 0 && (duration < 40 || duration > 600) {
            return false;
        }
        let lower = title.to_lowercase();
        const BANNED: &[&str] = &[
            "1 hour", "2 hour", "3 hour", "4 hour", "5 hour", "8 hour", "10 hour",
            "hours of", "hour of", "full album", "compilation", "nonstop", "non-stop",
            "megamix", "podcast", "live stream", "deep work", "background music",
            "study music", "sleep music", "rain sounds", "white noise", "nature sounds",
            "relaxing music", "lofi hip hop radio", "beats to relax", "increase brain power",
            "kumpulan lagu", "lagu terbaru viral",
        ];
        if BANNED.iter().any(|term| lower.contains(term)) {
            return false;
        }
        true
    }

    /// Search YouTube Music catalog for tracks (`search_music`).
    pub async fn search_music(&self, query: &str) -> Result<Vec<TrackInfo>> {
        let rp = self.rp.read().await;
        let q1 = rp.query();
        let tracks_res = q1.music_search_tracks(query).await;

        let mut seen = HashSet::new();
        let mut tracks = Vec::new();

        if let Ok(res) = tracks_res {
            for t in res.items.items {
                let duration = t.duration.unwrap_or(0);
                if !Self::is_music_track_candidate(&t.name, duration) {
                    continue;
                }
                if seen.insert(t.id.clone()) {
                    let raw_artist = t
                        .artists
                        .iter()
                        .map(|a| a.name.trim())
                        .find(|n| !n.is_empty() && !n.eq_ignore_ascii_case("song") && !n.eq_ignore_ascii_case("lagu"))
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| "Unknown Artist".into());
                    let (title, artist) = Self::clean_video_track_title(&t.name, &raw_artist);
                    let artist_id = t
                        .artists
                        .iter()
                        .find(|a| {
                            let n = a.name.trim();
                            !n.is_empty() && !n.eq_ignore_ascii_case("song") && !n.eq_ignore_ascii_case("lagu")
                        })
                        .and_then(|a| a.id.clone())
                        .or(t.artist_id);

                    tracks.push(TrackInfo {
                        id: t.id,
                        title,
                        artist,
                        artist_id,
                        album: t.album.as_ref().map(|a| a.name.clone()),
                        album_id: t.album.as_ref().map(|a| a.id.clone()),
                        duration_secs: duration,
                        thumbnail_url: t
                            .cover
                            .into_iter()
                            .max_by_key(|c| c.width)
                            .map(|c| c.url)
                            .unwrap_or_default(),
                    });
                }
            }
        }

        // Only if YT Music tracks returned few results (< 8), supplement with cleaned music videos
        if tracks.len() < 8 {
            let q2 = rp.query();
            if let Ok(res) = q2.music_search_videos(query).await {
                for t in res.items.items {
                    let duration = t.duration.unwrap_or(0);
                    if !Self::is_music_track_candidate(&t.name, duration) {
                        continue;
                    }
                    if seen.insert(t.id.clone()) {
                        let raw_artist = t
                            .artists
                            .first()
                            .map(|a| a.name.clone())
                            .unwrap_or_default();
                        let (title, artist) = Self::clean_video_track_title(&t.name, &raw_artist);

                        tracks.push(TrackInfo {
                            id: t.id,
                            title,
                            artist,
                            artist_id: t.artist_id,
                            album: t.album.as_ref().map(|a| a.name.clone()),
                            album_id: t.album.as_ref().map(|a| a.id.clone()),
                            duration_secs: duration,
                            thumbnail_url: t
                                .cover
                                .into_iter()
                                .max_by_key(|c| c.width)
                                .map(|c| c.url)
                                .unwrap_or_default(),
                        });
                    }
                }
            }
        }

        self.warmup_tracks(tracks.iter().take(8).map(|t| t.id.clone()).collect());
        Ok(tracks)
    }

    /// Search across tracks, albums, artists, and playlists.
    pub async fn search_all(&self, query: &str) -> Result<SearchAllResult> {
        let main_fut = async { self.rp.read().await.query().music_search_main(query).await };
        let (tracks_res, main_res) = tokio::join!(
            self.search_music(query),
            main_fut
        );

        let mut tracks = tracks_res.unwrap_or_default();
        let mut albums = Vec::new();
        let mut artists = Vec::new();
        let mut playlists = Vec::new();

        if let Ok(res) = main_res {
            for item in res.items.items {
                match item {
                    rustypipe::model::MusicItem::Album(a) => {
                        albums.push(AlbumInfo {
                            id: a.id,
                            name: a.name,
                            artist: a.artists.first().map(|ar| ar.name.clone()).unwrap_or_else(|| "Various Artists".into()),
                            artist_id: a.artists.first().and_then(|ar| ar.id.clone()).or(a.artist_id),
                            cover_url: a.cover.into_iter().max_by_key(|c| c.width).map(|c| c.url).unwrap_or_default(),
                            year: a.year,
                        });
                    }
                    rustypipe::model::MusicItem::Artist(ar) => {
                        artists.push(ArtistInfo {
                            id: ar.id,
                            name: ar.name,
                            avatar_url: ar.avatar.into_iter().max_by_key(|c| c.width).map(|c| c.url).unwrap_or_default(),
                            subscriber_count: ar.subscriber_count,
                        });
                    }
                    rustypipe::model::MusicItem::Playlist(p) => {
                        playlists.push(PlaylistInfo {
                            id: p.id,
                            name: p.name,
                            author: p.channel.map(|c| c.name),
                            thumbnail_url: p.thumbnail.into_iter().max_by_key(|c| c.width).map(|c| c.url).unwrap_or_default(),
                            track_count: p.track_count,
                        });
                    }
                    rustypipe::model::MusicItem::Track(t) => {
                        let duration = t.duration.unwrap_or(0);
                        if Self::is_music_track_candidate(&t.name, duration) && !tracks.iter().any(|tr| tr.id == t.id) {
                            let raw_artist = t
                                .artists
                                .iter()
                                .map(|a| a.name.trim())
                                .find(|n| !n.is_empty() && !n.eq_ignore_ascii_case("song") && !n.eq_ignore_ascii_case("lagu"))
                                .map(|s| s.to_string())
                                .unwrap_or_else(|| "Unknown Artist".into());
                            let (title, artist) = Self::clean_video_track_title(&t.name, &raw_artist);
                            let artist_id = t
                                .artists
                                .iter()
                                .find(|a| {
                                    let n = a.name.trim();
                                    !n.is_empty() && !n.eq_ignore_ascii_case("song") && !n.eq_ignore_ascii_case("lagu")
                                })
                                .and_then(|a| a.id.clone())
                                .or(t.artist_id);

                            tracks.push(TrackInfo {
                                id: t.id,
                                title,
                                artist,
                                artist_id,
                                album: t.album.as_ref().map(|a| a.name.clone()),
                                album_id: t.album.as_ref().map(|a| a.id.clone()),
                                duration_secs: duration,
                                thumbnail_url: t.cover.into_iter().max_by_key(|c| c.width).map(|c| c.url).unwrap_or_default(),
                            });
                        }
                    }
                    _ => {}
                }
            }
        }

        self.warmup_tracks(tracks.iter().take(8).map(|t| t.id.clone()).collect());
        Ok(SearchAllResult {
            tracks,
            albums,
            artists,
            playlists,
        })
    }

    /// Search suggestions for autocomplete.
    pub async fn search_suggestions(&self, query: &str) -> Result<Vec<String>> {
        let res = self.rp.read().await.query().music_search_suggestion(query).await?;
        Ok(res.terms)
    }

    /// Fetch artist details including popular tracks, albums, playlists, and similar artists.
    pub async fn fetch_artist(&self, artist_id: &str) -> Result<ArtistDetail> {
        let artist = self.rp.read().await.query().music_artist(artist_id, true).await?;
        let tracks = artist
            .tracks
            .into_iter()
            .filter(|t| Self::is_music_track_candidate(&t.name, t.duration.unwrap_or(0)))
            .map(|t| {
                let raw_artist = t.artists.first().map(|a| a.name.clone()).unwrap_or_else(|| artist.name.clone());
                let (title, clean_artist) = Self::clean_video_track_title(&t.name, &raw_artist);
                TrackInfo {
                    id: t.id,
                    title,
                    artist: clean_artist,
                    artist_id: t.artists.first().and_then(|a| a.id.clone()).or_else(|| Some(artist.id.clone())),
                    album: t.album.as_ref().map(|a| a.name.clone()),
                    album_id: t.album.as_ref().map(|a| a.id.clone()),
                    duration_secs: t.duration.unwrap_or(0),
                    thumbnail_url: t.cover.into_iter().max_by_key(|c| c.width).map(|c| c.url).unwrap_or_default(),
                }
            })
            .collect();

        let albums = artist.albums.into_iter().map(|a| AlbumInfo {
            id: a.id,
            name: a.name,
            artist: a.artists.first().map(|ar| ar.name.clone()).unwrap_or_else(|| artist.name.clone()),
            artist_id: a.artists.first().and_then(|ar| ar.id.clone()).or_else(|| Some(artist.id.clone())),
            cover_url: a.cover.into_iter().max_by_key(|c| c.width).map(|c| c.url).unwrap_or_default(),
            year: a.year,
        }).collect();

        let playlists = artist.playlists.into_iter().map(|p| PlaylistInfo {
            id: p.id,
            name: p.name,
            author: p.channel.map(|c| c.name),
            thumbnail_url: p.thumbnail.into_iter().max_by_key(|c| c.width).map(|c| c.url).unwrap_or_default(),
            track_count: p.track_count,
        }).collect();

        let similar_artists = artist.similar_artists.into_iter().map(|s| ArtistInfo {
            id: s.id,
            name: s.name,
            avatar_url: s.avatar.into_iter().max_by_key(|c| c.width).map(|c| c.url).unwrap_or_default(),
            subscriber_count: s.subscriber_count,
        }).collect();

        Ok(ArtistDetail {
            id: artist.id,
            name: artist.name,
            header_image_url: artist.header_image.into_iter().max_by_key(|c| c.width).map(|c| c.url).unwrap_or_default(),
            description: artist.description,
            subscriber_count: artist.subscriber_count,
            tracks,
            albums,
            playlists,
            similar_artists,
        })
    }

    /// Fetch album tracks and metadata.
    pub async fn fetch_album(&self, album_id: &str) -> Result<CollectionDetail> {
        let album = self.rp.read().await.query().music_album(album_id).await?;
        let author_name = album.artists.first().map(|a| a.name.clone()).unwrap_or_else(|| "Various Artists".into());
        let author_id = album.artists.first().and_then(|a| a.id.clone()).or(album.artist_id.clone());
        let cover = album.cover.iter().max_by_key(|c| c.width).map(|c| c.url.clone()).unwrap_or_default();

        let tracks = album.tracks.into_iter().map(|t| TrackInfo {
            id: t.id,
            title: t.name,
            artist: t.artists.first().map(|a| a.name.clone()).unwrap_or_else(|| author_name.clone()),
            artist_id: t.artists.first().and_then(|a| a.id.clone()).or_else(|| author_id.clone()),
            album: Some(album.name.clone()),
            album_id: Some(album.id.clone()),
            duration_secs: t.duration.unwrap_or(0),
            thumbnail_url: t.cover.into_iter().max_by_key(|c| c.width).map(|c| c.url).unwrap_or_else(|| cover.clone()),
        }).collect();

        Ok(CollectionDetail {
            id: album.id,
            title: album.name,
            description: album.description.map(|d| {
                d.0.iter().map(|c| c.get_text()).collect::<Vec<_>>().join("")
            }),
            thumbnail_url: cover,
            author: Some(author_name),
            year: album.year,
            tracks,
        })
    }

    /// Fetch playlist tracks and metadata.
    pub async fn fetch_playlist(&self, playlist_id: &str) -> Result<CollectionDetail> {
        let clean_pid = if playlist_id.starts_with("VL") {
            &playlist_id[2..]
        } else {
            playlist_id
        };

        let music_res = {
            let rp = self.rp.read().await;
            match rp.query().authenticated().music_playlist(clean_pid).await {
                Ok(p) => Ok(p),
                Err(_) => match rp.query().music_playlist(clean_pid).await {
                    Ok(p) => Ok(p),
                    Err(_) => match rp.query().authenticated().music_playlist(playlist_id).await {
                        Ok(p) => Ok(p),
                        Err(_) => rp.query().music_playlist(playlist_id).await,
                    },
                },
            }
        };

        if let Ok(playlist) = music_res {
            let author = playlist.channel.map(|c| c.name);
            let thumb = playlist.thumbnail.iter().max_by_key(|c| c.width).map(|c| c.url.clone()).unwrap_or_default();

            let tracks = playlist
                .tracks
                .items
                .into_iter()
                .filter(|t| Self::is_music_track_candidate(&t.name, t.duration.unwrap_or(0)))
                .map(|t| {
                    let raw_artist = t.artists.first().map(|a| a.name.clone()).unwrap_or_default();
                    let (title, artist) = Self::clean_video_track_title(&t.name, &raw_artist);
                    TrackInfo {
                        id: t.id,
                        title,
                        artist,
                        artist_id: t.artists.first().and_then(|a| a.id.clone()).or(t.artist_id),
                        album: t.album.as_ref().map(|a| a.name.clone()),
                        album_id: t.album.as_ref().map(|a| a.id.clone()),
                        duration_secs: t.duration.unwrap_or(0),
                        thumbnail_url: t.cover.into_iter().max_by_key(|c| c.width).map(|c| c.url).unwrap_or_else(|| thumb.clone()),
                    }
                })
                .collect();

            return Ok(CollectionDetail {
                id: playlist.id,
                title: playlist.name,
                description: playlist.description.map(|d| {
                    d.0.iter().map(|c| c.get_text()).collect::<Vec<_>>().join("")
                }),
                thumbnail_url: thumb,
                author,
                year: None,
                tracks,
            });
        }

        // Fallback for standard YouTube video playlist
        let rp = self.rp.read().await;
        let yt_pl = match rp.query().playlist(clean_pid).await {
            Ok(p) => p,
            Err(_) => rp.query().playlist(playlist_id).await?,
        };
        let author = yt_pl.channel.map(|c| c.name);
        let thumb = yt_pl.thumbnail.iter().max_by_key(|c| c.width).map(|c| c.url.clone()).unwrap_or_default();
        let tracks = yt_pl
            .videos
            .items
            .into_iter()
            .filter(|v| Self::is_music_track_candidate(&v.name, v.duration.unwrap_or(0)))
            .map(|v| {
                let channel = v.channel.map(|c| c.name).unwrap_or_default();
                let (title, artist) = Self::clean_video_track_title(&v.name, &channel);
                TrackInfo {
                    id: v.id,
                    title,
                    artist,
                    artist_id: None,
                    album: None,
                    album_id: None,
                    duration_secs: v.duration.unwrap_or(0),
                    thumbnail_url: v
                        .thumbnail
                        .into_iter()
                        .max_by_key(|c| c.width)
                        .map(|c| c.url)
                        .unwrap_or_else(|| thumb.clone()),
                }
            })
            .collect();

        Ok(CollectionDetail {
            id: yt_pl.id,
            title: yt_pl.name,
            description: yt_pl.description.map(|d| d.0.iter().map(|c| c.get_text()).collect::<Vec<_>>().join("")),
            thumbnail_url: thumb,
            author,
            year: None,
            tracks,
        })
    }

    /// Fetch home recommendations (popular albums + Indonesian hits + trending tracks).
    pub async fn fetch_home_feed(&self) -> Result<SearchAllResult> {
        let mut albums: Vec<AlbumInfo> = Vec::new();
        let mut tracks: Vec<TrackInfo> = Vec::new();
        let mut playlists: Vec<PlaylistInfo> = Vec::new();
        let mut artists: Vec<ArtistInfo> = Vec::new();

        // 1. Fetch Top Global & Trending Albums (Spotify / Billboard charts)
        if let Ok(top_alb) = self.search_all("Popular Albums").await {
            for a in top_alb.albums {
                if !albums.iter().any(|ex| ex.id == a.id) {
                    albums.push(a);
                }
            }
        }

        // 2. Fetch Top Hits Indonesia albums & playlists
        if let Ok(id_res) = self.search_all("Top Hits Indonesia").await {
            for a in id_res.albums {
                if !albums.iter().any(|ex| ex.id == a.id) {
                    albums.push(a);
                }
            }
            for t in id_res.tracks {
                if !tracks.iter().any(|ex| ex.id == t.id) {
                    tracks.push(t);
                }
            }
            for p in id_res.playlists {
                if !playlists.iter().any(|ex| ex.id == p.id) {
                    playlists.push(p);
                }
            }
            for ar in id_res.artists {
                if !artists.iter().any(|ex| ex.id == ar.id) {
                    artists.push(ar);
                }
            }
        }

        // 3. Enrich with trending new music videos
        let new_videos = self.rp.read().await.query().music_new_videos().await.unwrap_or_default();
        for t in new_videos {
            if tracks.len() >= 30 { break; }
            let duration = t.duration.unwrap_or(0);
            if !Self::is_music_track_candidate(&t.name, duration) {
                continue;
            }
            if !tracks.iter().any(|ex| ex.id == t.id) {
                let raw_artist = t.artists.first().map(|a| a.name.clone()).unwrap_or_else(|| "Unknown Artist".into());
                let (title, artist) = Self::clean_video_track_title(&t.name, &raw_artist);
                tracks.push(TrackInfo {
                    id: t.id,
                    title,
                    artist,
                    artist_id: t.artists.first().and_then(|a| a.id.clone()).or(t.artist_id),
                    album: t.album.as_ref().map(|a| a.name.clone()),
                    album_id: t.album.as_ref().map(|a| a.id.clone()),
                    duration_secs: duration,
                    thumbnail_url: t.cover.into_iter().max_by_key(|c| c.width).map(|c| c.url).unwrap_or_default(),
                });
            }
        }

        // 4. Append fresh new album releases if space permits
        let new_albums = self.rp.read().await.query().music_new_albums().await.unwrap_or_default();
        for a in new_albums {
            if albums.len() >= 24 { break; }
            if !albums.iter().any(|ex| ex.id == a.id) {
                albums.push(AlbumInfo {
                    id: a.id,
                    name: a.name,
                    artist: a.artists.first().map(|ar| ar.name.clone()).unwrap_or_else(|| "Various Artists".into()),
                    artist_id: a.artists.first().and_then(|ar| ar.id.clone()).or(a.artist_id),
                    cover_url: a.cover.into_iter().max_by_key(|c| c.width).map(|c| c.url).unwrap_or_default(),
                    year: a.year,
                });
            }
        }

        self.warmup_tracks(tracks.iter().take(8).map(|t| t.id.clone()).collect());
        Ok(SearchAllResult {
            tracks,
            albums,
            artists,
            playlists,
        })
    }

    fn shuffle_slice<T>(items: &mut [T], seed_offset: u64) {
        let len = items.len();
        if len <= 1 {
            return;
        }
        let mut state = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E3779B97F4A7C15)
            .wrapping_add(seed_offset.wrapping_mul(0x517CC1B727220A95))
            | 1;
        for i in (1..len).rev() {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let j = (state as usize) % (i + 1);
            items.swap(i, j);
        }
    }

    /// Fetch rich multi-shelf home feed with smart personalized carousels.
    /// Helper to detect and filter out Indonesian songs leaking into international feeds
pub fn is_indonesian_leak(title: &str, artist: &str) -> bool {
    let lower_t = title.to_lowercase();
    let lower_a = artist.to_lowercase();
    const ID_TERMS: &[&str] = &[
        "indonesia", "dangdut", "koplo", "campursari", "lagu santai", "viral tiktok",
        "samsons", "virgoun", "enau", "lesmana", "starhits", "nada pulang",
        "tulus", "mahalini", "tiara andini", "judika", "fiersa besari",
        "sheila on 7", "dewa 19", "noah", "peterpan", "nadin amizah",
        "hindia", ".feast", "pamungkas", "yura yunita", "slank",
        "armada", "wali", "kangen band", "last child", "d'masiv",
        "kenangan terindah", "tak setara", "surat cinta untuk starla",
        "menghapus jejakmu", "hampa", "risalah hati", "laskar pelangi"
    ];
    ID_TERMS.iter().any(|term| lower_t.contains(term) || lower_a.contains(term))
}

pub async fn get_home_feed(&self, recent_artists: Vec<String>, region: Option<String>) -> Result<HomeFeedData> {
        let reg = get_region_config(region.as_deref().unwrap_or("ID"));
        let cache_file = resolve_app_data_dir().join(format!("home_feed_v5_{}.json", reg.code.to_lowercase()));
        if recent_artists.is_empty() {
            if let Ok(meta) = std::fs::metadata(&cache_file) {
                if let Ok(elapsed) = meta.modified().map(|m| m.elapsed().unwrap_or_default()) {
                    if elapsed.as_secs() < 1800 {
                        if let Ok(content) = std::fs::read_to_string(&cache_file) {
                            if let Ok(cached) = serde_json::from_str::<HomeFeedData>(&content) {
                                if !cached.shelves.is_empty() {
                                    return Ok(cached);
                                }
                            }
                        }
                    }
                }
            }
        }
        let mut shelves = Vec::new();
        let mut all_tracks = Vec::new();
        let mut all_albums = Vec::new();
        let mut all_playlists = Vec::new();
        let mut all_artists = Vec::new();

        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos() as usize)
            .unwrap_or(0);

        let is_jp = reg.code == "JP";
        let is_kr = reg.code == "KR";
        let is_non_id = reg.code != "ID";

        let trending_queries = reg.trending_queries;
        let hits_queries = reg.hits_queries;
        let comm_queries: &[&str] = if is_jp {
            &[
                "Anime OST Top Hits J-Pop Playlists",
                "Best Anime Opening J-Pop Gaming Mix",
                "Japanese Lofi Chill Beats Playlists",
                "Epic Anime & Japanese Gaming Soundtrack",
            ]
        } else if is_kr {
            &[
                "K-Pop Top Hits Playlists",
                "K-Drama OST Best Songs",
                "K-Indie Chill Cafe Relax",
                "Best K-Pop Dance Playlists",
            ]
        } else {
            &[
                "Anime OST Gaming Chill Playlists",
                "Best Anime Opening J-Pop Gaming Mix",
                "Lofi Hip Hop Gaming Chill Study Playlists",
                "Epic Anime & Gaming Soundtrack Playlists",
            ]
        };

        let q_trending = trending_queries[seed % trending_queries.len()];
        let q_hits = hits_queries[(seed / 3) % hits_queries.len()];
        let _q_comm = comm_queries[(seed / 7) % comm_queries.len()];

        // 1. Concurrent fetch for Regional Top Hits and Trending
        let (trending_res, id_hits_res) = tokio::join!(
            self.search_all(q_trending),
            self.search_all(q_hits)
        );

        // Top Hits Shelf (Localized to selected region)
        let mut new_albums = Vec::new();
        if let Ok(mut id_hits) = id_hits_res {
            new_albums.extend(id_hits.albums.clone());
            if !id_hits.tracks.is_empty() {
                Self::shuffle_slice(&mut id_hits.tracks, 101);
                all_tracks.extend(id_hits.tracks.clone());
                shelves.push(HomeShelf {
                    id: format!("top_hits_{}", reg.code.to_lowercase()),
                    title: reg.hits_shelf_title.into(),
                    subtitle: Some(reg.hits_shelf_sub.into()),
                    shelf_type: "tracks".into(),
                    tracks: id_hits.tracks.into_iter().take(12).collect(),
                    albums: Vec::new(),
                    playlists: Vec::new(),
                    artists: Vec::new(),
                });
            }
            if !id_hits.playlists.is_empty() {
                Self::shuffle_slice(&mut id_hits.playlists, 102);
                all_playlists.extend(id_hits.playlists.clone());
                shelves.push(HomeShelf {
                    id: format!("featured_playlists_{}", reg.code.to_lowercase()),
                    title: reg.playlist_shelf_title.into(),
                    subtitle: Some(format!("Daftar putar terkurasi {}", reg.name)),
                    shelf_type: "playlists".into(),
                    tracks: Vec::new(),
                    albums: Vec::new(),
                    playlists: id_hits.playlists.into_iter().take(8).collect(),
                    artists: Vec::new(),
                });
            }
            if !id_hits.artists.is_empty() {
                all_artists.extend(id_hits.artists.clone());
            }
        }

        // 2. Personalized Smart Shelf (Region-Aware Seed, 1 lightweight query)
        let mut unique_artists = Vec::new();
        if is_non_id {
            unique_artists = reg.default_artists.iter().map(|s| s.to_string()).collect();
        } else {
            for a in recent_artists {
                let trimmed = a.trim();
                if !trimmed.is_empty()
                    && trimmed != "Unknown Artist"
                    && trimmed != "Various Artists"
                    && !unique_artists.iter().any(|ex: &String| ex.eq_ignore_ascii_case(trimmed))
                {
                    unique_artists.push(trimmed.to_string());
                    if unique_artists.len() >= 10 {
                        break;
                    }
                }
            }
            if unique_artists.is_empty() {
                unique_artists = reg.default_artists.iter().map(|s| s.to_string()).collect();
            }
        }

        Self::shuffle_slice(&mut unique_artists, 203);
        let targets: Vec<String> = unique_artists.into_iter().take(1).collect();
        let mix_suffixes: &[&str] = if is_jp {
            &["mix", "top hits", "popular songs", "best tracks"]
        } else if is_kr {
            &["mix", "kpop hits", "popular songs"]
        } else if is_non_id {
            &["mix", "greatest hits", "popular"]
        } else {
            &["mix", "radio hits", "lagu populer"]
        };

        for (idx, artist_name) in targets.iter().enumerate() {
            let suffix = mix_suffixes[(seed + idx) % mix_suffixes.len()];
            let query = format!("{artist_name} {suffix}");
            if let Ok(mut rec) = self.search_music(&query).await {
                if !rec.is_empty() {
                    Self::shuffle_slice(&mut rec, 300 + idx as u64);
                    all_tracks.extend(rec.clone());
                    shelves.push(HomeShelf {
                        id: format!("rec_{}", artist_name.to_lowercase().replace(' ', "_")),
                        title: format!("Rekomendasi {}", artist_name),
                        subtitle: Some(format!("Karya dan lagu populer dari {}", artist_name)),
                        shelf_type: "tracks".into(),
                        tracks: rec.into_iter().take(10).collect(),
                        albums: Vec::new(),
                        playlists: Vec::new(),
                        artists: Vec::new(),
                    });
                }
            }
        }

        // 3. Trending & Albums from trending_res
        if let Ok(mut trend) = trending_res {
            for a in trend.albums {
                if !new_albums.iter().any(|ex: &AlbumInfo| ex.id == a.id) {
                    new_albums.push(a);
                }
            }
            if !new_albums.is_empty() {
                Self::shuffle_slice(&mut new_albums, 404);
                all_albums.extend(new_albums.clone());
                shelves.push(HomeShelf {
                    id: format!("new_releases_{}", reg.code.to_lowercase()),
                    title: format!("Rilis Album Baru & Populer ({})", reg.name),
                    subtitle: Some(format!("Album dan single terkini di {}", reg.name)),
                    shelf_type: "albums".into(),
                    tracks: Vec::new(),
                    albums: new_albums.into_iter().take(10).collect(),
                    playlists: Vec::new(),
                    artists: Vec::new(),
                });
            }
            if !trend.tracks.is_empty() {
                Self::shuffle_slice(&mut trend.tracks, 505);
                all_tracks.extend(trend.tracks.clone());
                shelves.push(HomeShelf {
                    id: format!("trending_{}", reg.code.to_lowercase()),
                    title: format!("Trending Sekarang di {}", reg.name),
                    subtitle: Some(format!("Musik yang sedang viral dan banyak diputar di {}", reg.name)),
                    shelf_type: "tracks".into(),
                    tracks: trend.tracks.into_iter().take(10).collect(),
                    albums: Vec::new(),
                    playlists: Vec::new(),
                    artists: Vec::new(),
                });
            }
            if !trend.playlists.is_empty() {
                Self::shuffle_slice(&mut trend.playlists, 606);
                all_playlists.extend(trend.playlists.clone());
                shelves.push(HomeShelf {
                    id: format!("community_{}", reg.code.to_lowercase()),
                    title: if is_jp { "Playlist Pilihan J-Pop & Anime".into() } else { "Playlist Komunitas & Pilihan".into() },
                    subtitle: Some(format!("Soundtrack dan playlist pilihan {}", reg.name)),
                    shelf_type: "playlists".into(),
                    tracks: Vec::new(),
                    albums: Vec::new(),
                    playlists: trend.playlists.into_iter().take(8).collect(),
                    artists: Vec::new(),
                });
            }
        }

        if is_jp {
            let is_id_term = |s: &str| {
                let lower = s.to_lowercase();
                lower.contains("lagu") || lower.contains("indonesia") || lower.contains("dangdut") || lower.contains("koplo")
                    || lower.contains("santai viral") || lower.contains("samsons") || lower.contains("virgoun")
                    || lower.contains("enau") || lower.contains("ari lesmana") || lower.contains("starhits")
                    || lower.contains("nada pulang") || lower.contains("tulus") || lower.contains("mahalini")
                    || lower.contains("tiara andini") || lower.contains("judika") || lower.contains("fiersa")
                    || lower.contains("sheila on 7") || lower.contains("dewa 19") || lower.contains("noah")
                    || lower.contains("peterpan") || lower.contains("nadin amizah") || lower.contains("hindia")
                    || lower.contains("feast") || lower.contains("pamungkas") || lower.contains("yura yunita")
                    || lower.contains("slank") || lower.contains("armada") || lower.contains("wali")
                    || lower.contains("kangen band") || lower.contains("last child") || lower.contains("d'masiv")
                    || lower.contains("kenangan terindah") || lower.contains("tak setara") || lower.contains("sesi potret")
            };
            all_tracks.retain(|t| !is_id_term(&t.title) && !is_id_term(&t.artist));
            for s in &mut shelves {
                s.tracks.retain(|t| !is_id_term(&t.title) && !is_id_term(&t.artist));
                s.albums.retain(|a| !is_id_term(&a.name) && !is_id_term(&a.artist));
                s.playlists.retain(|p| !is_id_term(&p.name));
            }
        }

        self.warmup_tracks(all_tracks.iter().take(8).map(|t| t.id.clone()).collect());
        let feed = HomeFeedData {
            shelves,
            tracks: all_tracks,
            albums: all_albums,
            playlists: all_playlists,
            artists: all_artists,
        };
        if let Ok(json) = serde_json::to_string(&feed) {
            write_atomic(&cache_file, json);
        }
        Ok(feed)
    }

    /// Fetch genre/category feed for filter pills with dynamic shelves.
    pub async fn get_category_feed(&self, category: &str, recent_artists: Vec<String>, region: Option<String>) -> Result<HomeFeedData> {
        let reg = get_region_config(region.as_deref().unwrap_or("ID"));
        if category == "all" {
            return self.get_home_feed(recent_artists, region).await;
        }

        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos() as usize)
            .unwrap_or(0);

        let mut shelves = Vec::new();

        if category == "for_you" {
            // "Dibuat Untuk Kamu": 4 Daily Mixes + Discover Weekly
            let mut artist_list: Vec<String> = Vec::new();
            for a in recent_artists {
                let trimmed = a.trim();
                if !trimmed.is_empty()
                    && trimmed != "Unknown Artist"
                    && trimmed != "Various Artists"
                    && !artist_list.iter().any(|ex: &String| ex.eq_ignore_ascii_case(trimmed))
                {
                    artist_list.push(trimmed.to_string());
                }
            }
            if artist_list.is_empty() {
                artist_list = reg.default_artists.iter().map(|s| s.to_string()).collect();
            }
            Self::shuffle_slice(&mut artist_list, 701);

            let mut mix_futs = Vec::new();
            for (i, artist) in artist_list.iter().take(4).enumerate() {
                let query = format!("{artist} mix");
                let a_clone = artist.clone();
                mix_futs.push(async move {
                    let res = self.search_all(&query).await;
                    (a_clone, res, i)
                });
            }
            let mix_results = futures_util::future::join_all(mix_futs).await;
            for (artist, res, i) in mix_results {
                if let Ok(mut r) = res {
                    if !r.tracks.is_empty() {
                        Self::shuffle_slice(&mut r.tracks, 710 + i as u64);
                        shelves.push(HomeShelf {
                            id: format!("daily_mix_{}", i + 1),
                            title: format!("Daily Mix {}", i + 1),
                            subtitle: Some(format!("Kombinasi karya {} dan musisi senada", artist)),
                            shelf_type: "tracks".into(),
                            tracks: r.tracks.into_iter().take(10).collect(),
                            albums: Vec::new(),
                            playlists: Vec::new(),
                            artists: Vec::new(),
                        });
                    }
                }
            }

            let discover_queries = reg.discover_queries;
            if let Ok(mut disc) = self.search_all(discover_queries[seed % discover_queries.len()]).await {
                if !disc.tracks.is_empty() {
                    Self::shuffle_slice(&mut disc.tracks, 750);
                    shelves.push(HomeShelf {
                        id: "discover_weekly".into(),
                        title: "Discover Weekly".into(),
                        subtitle: Some("Lagu-lagu baru yang mungkin kamu sukai minggu ini".into()),
                        shelf_type: "tracks".into(),
                        tracks: disc.tracks.into_iter().take(12).collect(),
                        albums: Vec::new(),
                        playlists: Vec::new(),
                        artists: Vec::new(),
                    });
                }
            }
        } else {
            let q_pl_hits = format!("Top Playlist {} Hits", reg.name);
            let q_pl_trend = format!("Trending Music Playlists {}", reg.name);
            let (query_tracks, query_playlists, category_title) = match category {
                "id_hits" => (
                    reg.hits_queries[seed % reg.hits_queries.len()],
                    q_pl_hits.as_str(),
                    reg.hits_shelf_title,
                ),
                "trending" => (
                    reg.trending_queries[seed % reg.trending_queries.len()],
                    q_pl_trend.as_str(),
                    "Trending",
                ),
                "anime" => (
                    if seed % 2 == 0 { "Anime OST J-Pop Gaming Hits" } else { "Best Anime Opening Ending J-Pop" },
                    "Anime Gaming Soundtracks Playlist",
                    "Anime & Gaming",
                ),
                "chill" => (
                    match reg.code {
                        "JP" => "Japanese Lofi City Pop Chill Beats",
                        "KR" => "K-Indie Chill Cafe Relax",
                        _ => if seed % 2 == 0 { "Lofi Chill Beats Study Relax" } else { "Acoustic Chill Coffee Shop Vibes" },
                    },
                    match reg.code {
                        "JP" => "Chill Japanese Study Playlists",
                        "KR" => "Chill K-Indie Playlists",
                        _ => "Chill Lo-Fi Study Playlists",
                    },
                    "Chill & Lo-Fi",
                ),
                "rock" => (
                    match reg.code {
                        "JP" => "J-Rock Japanese Rock Band Hits",
                        "KR" => "K-Rock Korean Rock Band Hits",
                        "US" => "Rock Hits USA Billboard",
                        "GB" => "British Rock & Indie Hits",
                        _ => if seed % 2 == 0 { "Rock Pop Indo Hits Alternative" } else { "Best Indonesian Rock & Alternative Bands" },
                    },
                    match reg.code {
                        "JP" => "Best J-Rock Music Playlists",
                        "KR" => "Best K-Rock Playlists",
                        "GB" => "Best British Rock Playlists",
                        _ => "Best Rock Music Playlists",
                    },
                    "Rock & Pop",
                ),
                _ => ("Pop Hits", "Popular Playlists", "Musik Populer"),
            };

            let (tracks_res, main_res) = tokio::join!(
                self.search_all(query_tracks),
                self.search_all(query_playlists)
            );

            let cat_tracks = match tracks_res.as_ref() {
                Ok(r) if !r.tracks.is_empty() => {
                    let mut t = r.tracks.clone();
                    Self::shuffle_slice(&mut t, 801);
                    t
                }
                _ => self.search_music(query_tracks).await.unwrap_or_default(),
            };

            if !cat_tracks.is_empty() {
                shelves.push(HomeShelf {
                    id: format!("{category}_tracks"),
                    title: format!("{category_title} — Lagu Terpopuler"),
                    subtitle: Some(format!("Koleksi lagu terbaik dalam kategori {}", category_title)),
                    shelf_type: "tracks".into(),
                    tracks: cat_tracks,
                    albums: Vec::new(),
                    playlists: Vec::new(),
                    artists: Vec::new(),
                });
            }

            if let Ok(t_res) = &tracks_res {
                if !t_res.albums.is_empty() {
                    let mut alb = t_res.albums.clone();
                    Self::shuffle_slice(&mut alb, 802);
                    shelves.push(HomeShelf {
                        id: format!("{category}_albums"),
                        title: format!("Album {}", category_title),
                        subtitle: Some(format!("Koleksi album dan EP {}", category_title)),
                        shelf_type: "albums".into(),
                        tracks: Vec::new(),
                        albums: alb,
                        playlists: Vec::new(),
                        artists: Vec::new(),
                    });
                }
            }

            let cat_playlists = match main_res.as_ref() {
                Ok(r) if !r.playlists.is_empty() => {
                    let mut p = r.playlists.clone();
                    Self::shuffle_slice(&mut p, 803);
                    p
                }
                _ => Vec::new(),
            };

            if !cat_playlists.is_empty() {
                shelves.push(HomeShelf {
                    id: format!("{category}_playlists"),
                    title: format!("Playlist {}", category_title),
                    subtitle: Some(format!("Daftar putar terkurasi {}", category_title)),
                    shelf_type: "playlists".into(),
                    tracks: Vec::new(),
                    albums: Vec::new(),
                    playlists: cat_playlists,
                    artists: Vec::new(),
                });
            }

            if let Ok(p_res) = &main_res {
                if !p_res.artists.is_empty() {
                    let mut art = p_res.artists.clone();
                    Self::shuffle_slice(&mut art, 804);
                    shelves.push(HomeShelf {
                        id: format!("{category}_artists"),
                        title: format!("Artis Populer {}", category_title),
                        subtitle: Some(format!("Musisi dan kreator terkemuka {}", category_title)),
                        shelf_type: "artists".into(),
                        tracks: Vec::new(),
                        albums: Vec::new(),
                        playlists: Vec::new(),
                        artists: art,
                    });
                }
            }

            if shelves.is_empty() {
                let fallback_tracks = self.search_music(&format!("{category_title} hits")).await.unwrap_or_default();
                if !fallback_tracks.is_empty() {
                    shelves.push(HomeShelf {
                        id: format!("{category}_fallback"),
                        title: category_title.to_string(),
                        subtitle: Some(format!("Koleksi lagu {}", category_title)),
                        shelf_type: "tracks".into(),
                        tracks: fallback_tracks,
                        albums: Vec::new(),
                        playlists: Vec::new(),
                        artists: Vec::new(),
                    });
                }
            }
        }

        let is_jp = reg.code == "JP";
        if is_jp {
            let is_id_term = |s: &str| {
                let lower = s.to_lowercase();
                lower.contains("lagu") || lower.contains("indonesia") || lower.contains("dangdut") || lower.contains("koplo")
                    || lower.contains("santai viral") || lower.contains("samsons") || lower.contains("virgoun")
                    || lower.contains("enau") || lower.contains("ari lesmana") || lower.contains("starhits")
                    || lower.contains("nada pulang") || lower.contains("tulus") || lower.contains("mahalini")
                    || lower.contains("tiara andini") || lower.contains("judika") || lower.contains("fiersa")
                    || lower.contains("sheila on 7") || lower.contains("dewa 19") || lower.contains("noah")
                    || lower.contains("peterpan") || lower.contains("nadin amizah") || lower.contains("hindia")
                    || lower.contains("feast") || lower.contains("pamungkas") || lower.contains("yura yunita")
                    || lower.contains("slank") || lower.contains("armada") || lower.contains("wali")
                    || lower.contains("kangen band") || lower.contains("last child") || lower.contains("d'masiv")
                    || lower.contains("kenangan terindah") || lower.contains("tak setara") || lower.contains("sesi potret")
            };
            for s in &mut shelves {
                s.tracks.retain(|t| !is_id_term(&t.title) && !is_id_term(&t.artist));
                s.albums.retain(|a| !is_id_term(&a.name) && !is_id_term(&a.artist));
                s.playlists.retain(|p| !is_id_term(&p.name));
            }
        }

        let mut flat_tracks = Vec::new();
        let mut flat_albums = Vec::new();
        let mut flat_playlists = Vec::new();
        let mut flat_artists = Vec::new();

        for s in &shelves {
            flat_tracks.extend(s.tracks.clone());
            flat_albums.extend(s.albums.clone());
            flat_playlists.extend(s.playlists.clone());
            flat_artists.extend(s.artists.clone());
        }

        Ok(HomeFeedData {
            shelves,
            tracks: flat_tracks,
            albums: flat_albums,
            playlists: flat_playlists,
            artists: flat_artists,
        })
    }

    /// Resilient artist details fetcher by channel ID or artist name.
    pub async fn get_artist_details(&self, artist_id_or_name: &str) -> Result<ArtistDetail> {
        let trimmed = artist_id_or_name.trim();
        if trimmed.starts_with("UC") || trimmed.starts_with("MPLA") {
            if let Ok(d) = self.fetch_artist(trimmed).await {
                return Ok(d);
            }
        }
        let search = self.search_all(trimmed).await?;
        if let Some(first_artist) = search.artists.first() {
            if let Ok(d) = self.fetch_artist(&first_artist.id).await {
                return Ok(d);
            }
        }
        Ok(ArtistDetail {
            id: trimmed.to_string(),
            name: trimmed.to_string(),
            header_image_url: search.tracks.first().map(|t| t.thumbnail_url.clone()).unwrap_or_default(),
            description: None,
            subscriber_count: None,
            tracks: search.tracks,
            albums: search.albums,
            playlists: search.playlists,
            similar_artists: search.artists,
        })
    }

    /// Generic collection fetcher (album or playlist).
    pub async fn get_album_or_playlist(&self, id: &str, col_type: &str) -> Result<CollectionDetail> {
        let is_pl = col_type == "playlist" || id.starts_with("VL") || id.starts_with("PL") || id.starts_with("RD");
        if is_pl {
            match self.fetch_playlist(id).await {
                Ok(p) => Ok(p),
                Err(_) => self.fetch_album(id).await,
            }
        } else {
            match self.fetch_album(id).await {
                Ok(a) => Ok(a),
                Err(_) => self.fetch_playlist(id).await,
            }
        }
    }

    async fn invalidate_visitor_data(&self) {
        *self.cached_visitor_data.write().await = None;
        let cache_file = resolve_app_data_dir().join("visitor_id.txt");
        let _ = tokio::task::spawn_blocking(move || {
            let _ = std::fs::remove_file(&cache_file);
        })
        .await;
    }

    async fn get_visitor_data(&self) -> String {
        static SW_VISITOR_RE: LazyLock<Option<regex::Regex>> =
            LazyLock::new(|| regex::Regex::new(r#"Cg[A-Za-z0-9_%-]{40,}"#).ok());
        static HTML_VISITOR_RE: LazyLock<Option<regex::Regex>> =
            LazyLock::new(|| regex::Regex::new(r#""visitorData"\s*:\s*"([^"]+)""#).ok());
        {
            let guard = self.cached_visitor_data.read().await;
            if let Some(ref v) = *guard {
                if !v.is_empty() {
                    return v.clone();
                }
            }
        }

        // Check cached visitor data on disk first (valid for max 2 hours so stale tokens never block playback)
        let cache_file = resolve_app_data_dir().join("visitor_id.txt");
        let read_path = cache_file.clone();
        let disk_cached = tokio::task::spawn_blocking(move || {
            let is_fresh = std::fs::metadata(&read_path)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.elapsed().ok())
                .map(|age| age.as_secs() < 7200)
                .unwrap_or(false);
            if !is_fresh {
                return None;
            }
            std::fs::read_to_string(&read_path)
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        })
        .await
        .ok()
        .flatten();
        if let Some(s) = disk_cached {
            *self.cached_visitor_data.write().await = Some(s.clone());
            return s;
        }

        // Fetch fresh visitorData from YouTube sw.js_data or desktop HTML
        if let Ok(resp) = self.http.get("https://www.youtube.com/sw.js_data").send().await {
            if let Ok(text) = resp.text().await {
                if let Some(mat) = SW_VISITOR_RE.as_ref().and_then(|re| re.find(&text)) {
                    let v = mat.as_str().to_string();
                    let v_disk = v.clone();
                    let cf = cache_file.clone();
                    let _ = tokio::task::spawn_blocking(move || write_atomic(&cf, &v_disk)).await;
                    *self.cached_visitor_data.write().await = Some(v.clone());
                    return v;
                }
            }
        }

        if let Ok(resp) = self.http.get("https://www.youtube.com/").send().await {
            if let Ok(text) = resp.text().await {
                if let Some(cap) = HTML_VISITOR_RE.as_ref().and_then(|re| re.captures(&text)) {
                    let v = cap[1].to_string();
                    let v_disk = v.clone();
                    let cf = cache_file;
                    let _ = tokio::task::spawn_blocking(move || write_atomic(&cf, &v_disk)).await;
                    *self.cached_visitor_data.write().await = Some(v.clone());
                    return v;
                }
            }
        }
        String::new()
    }

    /// Primary stream extractor via VisionOS Innertube client: delivers clean, uncapped,
    /// unthrottled streaming URLs without Google Video CDN 1MB 403 Forbidden limits.
    pub async fn extract_visionos_stream(&self, video_id: &str, quality_override: Option<&str>) -> Result<ResolvedStream> {
        let visitor_data = self.get_visitor_data().await;

        let body = serde_json::json!({
            "context": {
                "client": {
                    "clientName": "VISIONOS",
                    "clientVersion": "1.02",
                    "deviceMake": "Apple",
                    "deviceModel": "RealityDevice17,1",
                    "hl": "en",
                    "osName": "visionOS",
                    "osVersion": "26.5.23O471",
                    "timeZone": "UTC",
                    "userAgent": "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15",
                    "utcOffsetMinutes": 0,
                    "visitorData": visitor_data
                }
            },
            "videoId": video_id,
            "contentCheckOk": true,
            "racyCheckOk": true,
            "playbackContext": {
                "contentPlaybackContext": {
                    "html5Preference": "HTML5_PREF_WANTS",
                    "signatureTimestamp": 20753
                }
            }
        });

        let mut req = self.http.post("https://www.youtube.com/youtubei/v1/player?prettyPrint=false")
            .header("Origin", "https://www.youtube.com")
            .header("X-YouTube-Client-Name", "101")
            .header("X-YouTube-Client-Version", "1.02")
            .header("Content-Type", "application/json")
            .json(&body);

        if !visitor_data.is_empty() {
            req = req.header("X-Goog-Visitor-Id", &visitor_data);
        }

        let resp = req.send().await?;
        if !resp.status().is_success() {
            return Err(anyhow!("VisionOS API returned HTTP status {}", resp.status()));
        }

        let json: serde_json::Value = resp.json().await?;
        self.parse_innertube_player_response(video_id, &json, "VisionOS", quality_override).await
    }

    /// Secondary fallback stream extractor via Android VR (Oculus Quest 3) Innertube client:
    /// requires no BotGuard/PO-Token and delivers direct unthrottled AAC/MP4 audio streams.
    pub async fn extract_android_vr_stream(&self, video_id: &str, quality_override: Option<&str>) -> Result<ResolvedStream> {
        let visitor_data = self.get_visitor_data().await;
        let vr_ua = "com.google.android.apps.youtube.vr.oculus/1.61.48 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip";

        let body = serde_json::json!({
            "context": {
                "client": {
                    "clientName": "ANDROID_VR",
                    "clientVersion": "1.61.48",
                    "deviceMake": "Oculus",
                    "deviceModel": "Quest 3",
                    "androidSdkVersion": 32,
                    "hl": "en",
                    "osName": "Android",
                    "osVersion": "12L",
                    "timeZone": "UTC",
                    "userAgent": vr_ua,
                    "utcOffsetMinutes": 0,
                    "visitorData": visitor_data
                }
            },
            "videoId": video_id,
            "contentCheckOk": true,
            "racyCheckOk": true,
        });

        let mut req = self.http.post("https://www.youtube.com/youtubei/v1/player?prettyPrint=false")
            .header("Origin", "https://www.youtube.com")
            .header("User-Agent", vr_ua)
            .header("X-YouTube-Client-Name", "28")
            .header("X-YouTube-Client-Version", "1.61.48")
            .header("Content-Type", "application/json")
            .json(&body);

        if !visitor_data.is_empty() {
            req = req.header("X-Goog-Visitor-Id", &visitor_data);
        }

        let resp = req.send().await?;
        if !resp.status().is_success() {
            return Err(anyhow!("AndroidVR API returned HTTP status {}", resp.status()));
        }

        let json: serde_json::Value = resp.json().await?;
        self.parse_innertube_player_response(video_id, &json, "AndroidVR", quality_override).await
    }

    /// Tertiary fallback stream extractor via iOS Innertube client (updated 20.10.4):
    pub async fn extract_ios_stream(&self, video_id: &str, quality_override: Option<&str>) -> Result<ResolvedStream> {
        let visitor_data = self.get_visitor_data().await;
        let ios_ua = "com.google.ios.youtube/20.10.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X)";

        let body = serde_json::json!({
            "context": {
                "client": {
                    "clientName": "IOS",
                    "clientVersion": "20.10.4",
                    "deviceMake": "Apple",
                    "deviceModel": "iPhone16,2",
                    "hl": "en",
                    "osName": "iOS",
                    "osVersion": "18.3.2.22D82",
                    "timeZone": "UTC",
                    "userAgent": ios_ua,
                    "utcOffsetMinutes": 0,
                    "visitorData": visitor_data
                }
            },
            "videoId": video_id,
            "contentCheckOk": true,
            "racyCheckOk": true,
        });

        let mut req = self.http.post("https://www.youtube.com/youtubei/v1/player?prettyPrint=false")
            .header("Origin", "https://www.youtube.com")
            .header("User-Agent", ios_ua)
            .header("X-YouTube-Client-Name", "5")
            .header("X-YouTube-Client-Version", "20.10.4")
            .header("Content-Type", "application/json")
            .json(&body);

        if !visitor_data.is_empty() {
            req = req.header("X-Goog-Visitor-Id", &visitor_data);
        }

        let resp = req.send().await?;
        if !resp.status().is_success() {
            return Err(anyhow!("iOS Innertube API returned HTTP status {}", resp.status()));
        }

        let json: serde_json::Value = resp.json().await?;
        self.parse_innertube_player_response(video_id, &json, "iOS", quality_override).await
    }

    // A cipher containing `s` is not playable until YouTube's signature function
    // is decoded. Never cache or hand that URL to the player as if it were valid.
    fn stream_url_of(f: &serde_json::Value) -> Option<String> {
        if let Some(u) = f["url"].as_str() {
            if !u.is_empty() {
                return Some(u.to_string());
            }
        }
        let cipher = f["signatureCipher"].as_str().or_else(|| f["cipher"].as_str())?;
        let mut url = None;
        let mut requires_signature = false;
        for pair in cipher.split('&') {
            let mut it = pair.splitn(2, '=');
            let key = it.next().unwrap_or("");
            let val = it.next().unwrap_or("");
            if key == "s" && !val.is_empty() {
                requires_signature = true;
            }
            if key == "url" {
                url = Some(percent_decode(val));
            }
        }
        if requires_signature { None } else { url.filter(|u| !u.is_empty()) }
    }

    async fn parse_innertube_player_response(
        &self,
        video_id: &str,
        json: &serde_json::Value,
        client_label: &str,
        quality_override: Option<&str>,
    ) -> Result<ResolvedStream> {
        let playability = json["playabilityStatus"]["status"].as_str().unwrap_or("");
        if playability != "OK" {
            let reason = json["playabilityStatus"]["reason"].as_str().unwrap_or("Unplayable");
            return Err(anyhow!("{client_label} playabilityStatus={playability}: {reason}"));
        }

        let empty_vec = Vec::new();
        let adaptive = json["streamingData"]["adaptiveFormats"].as_array().unwrap_or(&empty_vec);
        let multiplexed = json["streamingData"]["formats"].as_array().unwrap_or(&empty_vec);

        let quality = match quality_override {
            Some(q) => normalize_quality(q),
            None => normalize_quality(&self.quality_preference.read().await),
        };

        let mut audio_streams: Vec<&serde_json::Value> = adaptive
            .iter()
            .filter(|f| {
                let mime = f["mimeType"].as_str().unwrap_or("");
                let url = Self::stream_url_of(f).unwrap_or_default();
                mime.starts_with("audio") && !url.is_empty()
            })
            .collect();

        if audio_streams.is_empty() {
            audio_streams = multiplexed
                .iter()
                .filter(|f| Self::stream_url_of(f).is_some())
                .collect();
        }

        if audio_streams.is_empty() {
            return Err(anyhow!("No valid direct audio streams in {client_label} response"));
        }

        let chosen = if quality == "saver" {
            audio_streams.iter().find(|f| f["itag"].as_i64() == Some(139))
                .or_else(|| audio_streams.iter().find(|f| f["itag"].as_i64() == Some(140)))
                .or_else(|| audio_streams.iter().find(|f| f["mimeType"].as_str().unwrap_or("").contains("mp4")))
                .or_else(|| audio_streams.iter().min_by_key(|f| f["bitrate"].as_i64().unwrap_or(0)))
        } else if quality == "high" {
            // High quality (Spotify Very High equivalent): prefer 256kbps AAC (itag 141) -> 128kbps AAC (itag 140)
            audio_streams.iter().find(|f| f["itag"].as_i64() == Some(141))
                .or_else(|| audio_streams.iter().find(|f| f["itag"].as_i64() == Some(140)))
                .or_else(|| {
                    audio_streams.iter()
                        .filter(|f| f["mimeType"].as_str().unwrap_or("").contains("mp4"))
                        .max_by_key(|f| f["bitrate"].as_i64().unwrap_or(0))
                })
                .or_else(|| audio_streams.iter().find(|f| f["itag"].as_i64() == Some(139)))
                .or_else(|| audio_streams.iter().max_by_key(|f| f["bitrate"].as_i64().unwrap_or(0)))
        } else {
            // Normal/Medium: prefer 128kbps AAC m4a (itag 140) for fast startup and balanced bandwidth
            audio_streams.iter().find(|f| f["itag"].as_i64() == Some(140))
                .or_else(|| audio_streams.iter().find(|f| f["itag"].as_i64() == Some(141)))
                .or_else(|| audio_streams.iter().find(|f| f["itag"].as_i64() == Some(139)))
                .or_else(|| audio_streams.iter().find(|f| f["mimeType"].as_str().unwrap_or("").contains("mp4")))
                .or_else(|| audio_streams.iter().find(|f| f["mimeType"].as_str().unwrap_or("").starts_with("audio")))
                .or_else(|| audio_streams.iter().max_by_key(|f| f["bitrate"].as_i64().unwrap_or(0)))
        }.copied().unwrap_or(audio_streams[0]);

        let itag = chosen["itag"].as_i64().unwrap_or(140) as u32;
        let bitrate = chosen["bitrate"].as_i64().unwrap_or(128000) as u32;
        let mime = chosen["mimeType"].as_str().unwrap_or("");
        let mime_hint = if mime.contains("webm") || itag == 251 {
            "webm".to_string()
        } else if mime.contains("mp4") || mime.starts_with("video") {
            "mp4".to_string()
        } else {
            "m4a".to_string()
        };
        let direct_url = Self::stream_url_of(chosen)
            .ok_or_else(|| anyhow!("{client_label}: stream entry has neither url nor signatureCipher"))?;
        let content_length = chosen["contentLength"].as_str().and_then(|s| s.parse::<u64>().ok());
        let duration_secs = json["videoDetails"]["lengthSeconds"].as_str().and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
        let title = json["videoDetails"]["title"].as_str().unwrap_or("").to_string();
        let artist = json["videoDetails"]["author"].as_str().unwrap_or("Unknown Artist").to_string();
        let thumbnail_url = json["videoDetails"]["thumbnail"]["thumbnails"].as_array()
            .and_then(|t| t.last())
            .and_then(|t| t["url"].as_str())
            .unwrap_or("")
            .to_string();

        let expires_at = parse_expire_timestamp(&direct_url).unwrap_or_else(|| {
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() + 5 * 3600
        });

        // Spotify-style Canvas: extract lightweight MP4 video stream (prefer 360p itag 18 or 134)
        let canvas_url = multiplexed
            .iter()
            .find(|f| {
                let mime = f["mimeType"].as_str().unwrap_or("");
                Self::stream_url_of(f).is_some() && (f["itag"].as_i64() == Some(18) || (mime.contains("video/mp4") && f["qualityLabel"].as_str().unwrap_or("").contains("360")))
            })
            .or_else(|| {
                multiplexed.iter().find(|f| {
                    let mime = f["mimeType"].as_str().unwrap_or("");
                    Self::stream_url_of(f).is_some() && mime.contains("video/mp4")
                })
            })
            .or_else(|| {
                adaptive.iter().find(|f| {
                    let mime = f["mimeType"].as_str().unwrap_or("");
                    Self::stream_url_of(f).is_some() && mime.contains("video/mp4") && (f["itag"].as_i64() == Some(134) || f["itag"].as_i64() == Some(160) || f["qualityLabel"].as_str().unwrap_or("").contains("360"))
                })
            })
            .or_else(|| {
                adaptive.iter().find(|f| {
                    let mime = f["mimeType"].as_str().unwrap_or("");
                    Self::stream_url_of(f).is_some() && mime.contains("video/mp4")
                })
            })
            .and_then(|f| Self::stream_url_of(f));

        Ok(ResolvedStream {
            video_id: video_id.to_string(),
            url: direct_url,
            itag,
            mime_hint,
            bitrate,
            content_length,
            expires_at,
            duration_secs,
            title,
            artist,
            thumbnail_url,
            is_local: false,
            canvas_url,
        })
    }

    /// Extract direct audio stream URL with fast concurrent racing (VisionOS + iOS).
    pub async fn extract_stream_url(
        &self,
        video_id: &str,
        force_refresh: bool,
        quality_override: Option<&str>,
    ) -> Result<ResolvedStream> {
        if !force_refresh && quality_override.is_none() {
            if let Some(cached) = self.url_cache.read().await.get(video_id) {
                if !cached.is_expired() {
                    return Ok(cached.clone());
                }
            }
            // Disk-backed URL metadata: instantly replay any previously-resolved song (across restarts).
            if let Some(disk) = self.load_disk_url(video_id).await {
                self.put_cached_stream_url(video_id, disk.clone()).await;
                return Ok(disk);
            }
        } else {
            self.invalidate_visitor_data().await;
        }

        // 1. Race VisionOS, iOS, and AndroidVR concurrently: return the first Ok immediately
        let mut set = tokio::task::JoinSet::new();
        {
            let ext = self.clone();
            let vid = video_id.to_string();
            let q = quality_override.map(|s| s.to_string());
            set.spawn(async move { ext.extract_visionos_stream(&vid, q.as_deref()).await });
        }
        {
            let ext = self.clone();
            let vid = video_id.to_string();
            let q = quality_override.map(|s| s.to_string());
            set.spawn(async move { ext.extract_ios_stream(&vid, q.as_deref()).await });
        }
        {
            let ext = self.clone();
            let vid = video_id.to_string();
            let q = quality_override.map(|s| s.to_string());
            set.spawn(async move { ext.extract_android_vr_stream(&vid, q.as_deref()).await });
        }

        while let Some(res) = set.join_next().await {
            if let Ok(Ok(resolved)) = res {
                set.abort_all();
                if quality_override.is_none() {
                    self.put_cached_stream_url(video_id, resolved.clone()).await;
                    self.store_disk_url(video_id, resolved.clone()).await;
                }
                return Ok(resolved);
            }
        }

        // 3. Fallback to standard player
        let player_res = self
            .rp
            .read()
            .await
            .query()
            .player(video_id)
            .await
            .context(format!("Failed to query YouTube player for video_id={video_id}"))?;

        let quality = match quality_override {
            Some(q) => normalize_quality(q),
            None => normalize_quality(&self.quality_preference.read().await),
        };
        let (itag, bitrate, mime, direct_url, content_size) = if let Some(s) = if quality == "saver" {
            player_res
                .audio_streams
                .iter()
                .find(|s| s.itag == 139)
                .or_else(|| player_res.audio_streams.iter().min_by_key(|s| s.bitrate))
                .or_else(|| player_res.audio_streams.iter().find(|s| s.itag == 140))
        } else if quality == "normal" {
            player_res
                .audio_streams
                .iter()
                .find(|s| s.itag == 140)
                .or_else(|| player_res.audio_streams.iter().find(|s| s.itag == 139))
        } else {
            // High: prefer itag 140 or 141 (AAC), fallback to highest bitrate
            player_res
                .audio_streams
                .iter()
                .find(|s| s.itag == 141)
                .or_else(|| player_res.audio_streams.iter().find(|s| s.itag == 140))
                .or_else(|| player_res.audio_streams.iter().find(|s| s.itag == 139))
                .or_else(|| player_res.audio_streams.iter().max_by_key(|s| s.bitrate))
        }
        .or_else(|| player_res.audio_streams.first()) {
            (s.itag, s.bitrate, s.mime.clone(), s.url.to_string(), Some(s.size))
        } else if let Some(v) = player_res.video_streams.iter().find(|s| s.mime.contains("mp4") || s.itag == 18) {
            (v.itag, v.bitrate, v.mime.clone(), v.url.to_string(), v.size)
        } else {
            return Err(anyhow!("No audio or video streams returned for video_id={video_id}"));
        };

        let mime_hint = if mime.contains("webm") || itag == 251 {
            "webm".to_string()
        } else if mime.contains("mp4") || mime.starts_with("video") {
            "mp4".to_string()
        } else {
            "m4a".to_string()
        };

        let expires_at = parse_expire_timestamp(&direct_url).unwrap_or_else(|| {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs()
                + 5 * 3600
        });

        let title = player_res.details.name.unwrap_or_default();
        let artist = player_res.details.channel_name.unwrap_or_else(|| "Unknown Artist".into());
        let duration_secs = player_res.details.duration;
        let thumbnail_url = player_res
            .details
            .thumbnail
            .into_iter()
            .max_by_key(|t| t.width)
            .map(|t| t.url)
            .unwrap_or_default();

        let canvas_url = player_res
            .video_streams
            .iter()
            .find(|s| s.mime.contains("mp4") || s.itag == 18)
            .map(|s| s.url.to_string());

        let resolved = ResolvedStream {
            video_id: video_id.to_string(),
            url: direct_url,
            itag,
            mime_hint,
            bitrate,
            content_length: content_size,
            expires_at,
            duration_secs,
            title,
            artist,
            thumbnail_url,
            is_local: false,
            canvas_url,
        };

        if quality_override.is_none() {
            self.put_cached_stream_url(video_id, resolved.clone()).await;
            self.store_disk_url(video_id, resolved.clone()).await;
        }
        Ok(resolved)
    }

    /// Fetch track metadata + time-synced lyrics (LRCLIB LRC timestamps with Innertube `music_lyrics` fallback).
    /// All parsing and timestamp sorting executes in Rust off the UI main thread.
    pub async fn fetch_lyrics(
        &self,
        video_id: &str,
        title: &str,
        artist: &str,
        duration_secs: u32,
    ) -> Result<TrackLyrics> {
        // v2: old cache may hold badly-interpolated (never-synced) results; ignore it.
        let cache_dir = resolve_app_data_dir().join("lyrics_cache_v2");
        let cache_file = cache_dir.join(format!("{}.json", crate::downloader::sanitize_video_id(video_id)));
        if let Ok(content) = std::fs::read_to_string(&cache_file) {
            if let Ok(cached) = serde_json::from_str::<TrackLyrics>(&content) {
                if !cached.lines.is_empty() {
                    return Ok(cached);
                }
            }
        }

        let mut res = None;

        // 1. Attempt LRCLIB synced lyrics first for high-precision time-synced timestamps
        if !title.is_empty() {
            let clean_t = clean_song_title(title);
            if let Ok(lines) = self.fetch_lrclib_synced(&clean_t, artist, duration_secs).await {
                if !lines.is_empty() {
                    res = Some(TrackLyrics {
                        video_id: video_id.to_string(),
                        synced: true,
                        lines,
                        source_footer: "LRCLIB Synced Lyrics".to_string(),
                    });
                }
            }
        }

        // 2. YouTube Music official lyrics via Innertube fallback
        if res.is_none() {
            if let Ok(details) = self.rp.read().await.query().music_details(video_id).await {
                if let Some(lyrics_id) = details.lyrics_id {
                    if let Ok(lyrics) = self.rp.read().await.query().music_lyrics(&lyrics_id).await {
                        let lines = parse_or_interpolate_lyrics(&lyrics.body, duration_secs);
                        if !lines.is_empty() {
                            res = Some(TrackLyrics {
                                video_id: video_id.to_string(),
                                synced: false,
                                lines,
                                source_footer: lyrics.footer,
                            });
                        }
                    }
                }
            }
        }

        let result = res.unwrap_or_else(|| TrackLyrics {
            video_id: video_id.to_string(),
            synced: false,
            lines: Vec::new(),
            source_footer: String::new(),
        });

        if !result.lines.is_empty() {
            let cache_file_bg = cache_file.clone();
            let json_to_cache = serde_json::to_string(&result).unwrap_or_default();
            let save_fn = move || {
                let _ = std::fs::create_dir_all(&cache_dir);
                write_atomic(&cache_file_bg, json_to_cache);
            };
            if let Ok(handle) = tokio::runtime::Handle::try_current() {
                handle.spawn_blocking(save_fn);
            } else {
                save_fn();
            }
        }

        Ok(result)
    }

    /// Fetches raw synced LRC string directly from LRCLIB.
    pub async fn fetch_lrclib_raw_synced(&self, title: &str, artist: &str) -> Option<String> {
        let mut url = url::Url::parse("https://lrclib.net/api/get").ok()?;
        url.query_pairs_mut()
            .append_pair("track_name", title)
            .append_pair("artist_name", artist);
        let resp = self
            .http
            .get(url)
            .header("User-Agent", "RMusic/1.0 (https://github.com/rmusic)")
            .timeout(Duration::from_millis(2500))
            .send()
            .await
            .ok()?;

        if resp.status().is_success() {
            if let Ok(body) = resp.text().await {
                if let Ok(json) = serde_json::from_str::<serde_json::Value>(&body) {
                    if let Some(lrc) = json.get("syncedLyrics").and_then(|v| v.as_str()) {
                        if !lrc.trim().is_empty() {
                            return Some(lrc.to_string());
                        }
                    }
                }
            }
        }

        let mut search_url = url::Url::parse("https://lrclib.net/api/search").ok()?;
        search_url.query_pairs_mut().append_pair("q", &format!("{title} {artist}"));
        let search_resp = self
            .http
            .get(search_url)
            .header("User-Agent", "RMusic/1.0 (https://github.com/rmusic)")
            .timeout(Duration::from_millis(2500))
            .send()
            .await
            .ok()?;

        if search_resp.status().is_success() {
            if let Ok(body) = search_resp.text().await {
                if let Ok(arr) = serde_json::from_str::<Vec<serde_json::Value>>(&body) {
                    for item in arr.iter().take(3) {
                        if let Some(lrc) = item.get("syncedLyrics").and_then(|v| v.as_str()) {
                            if !lrc.trim().is_empty() {
                                return Some(lrc.to_string());
                            }
                        }
                    }
                }
            }
        }

        None
    }

    /// Fetches LRC formatted string for offline saving: prefers LRCLIB synced lyrics,
    /// falls back to parsed/interpolated lyrics converted to standard LRC format.
    pub async fn fetch_lrc_content(
        &self,
        video_id: &str,
        title: &str,
        artist: &str,
        duration_secs: u32,
    ) -> Option<String> {
        let clean_t = clean_song_title(title);
        if !clean_t.is_empty() {
            if let Some(raw) = self.fetch_lrclib_raw_synced(&clean_t, artist).await {
                return Some(raw);
            }
        }
        if let Ok(lyrics) = self.fetch_lyrics(video_id, title, artist, duration_secs).await {
            if !lyrics.lines.is_empty() {
                return Some(lyric_lines_to_lrc(&lyrics.lines));
            }
        }
        None
    }

    async fn fetch_lrclib_synced(&self, title: &str, artist: &str, duration_secs: u32) -> Result<Vec<LyricLine>> {
        if let Some(raw) = self.fetch_lrclib_raw_synced(title, artist).await {
            let parsed = parse_lrc_timestamps(&raw);
            if !parsed.is_empty() {
                return Ok(parsed);
            }
        }

        // Try exact match first for plain lyrics
        let mut url = url::Url::parse("https://lrclib.net/api/get")?;
        url.query_pairs_mut()
            .append_pair("track_name", title)
            .append_pair("artist_name", artist);

        let resp = self
            .http
            .get(url)
            .header("User-Agent", "RMusic/1.0 (https://github.com/rmusic)")
            .timeout(Duration::from_millis(2500))
            .send()
            .await;

        if let Ok(r) = resp {
            if r.status().is_success() {
                if let Ok(body) = r.text().await {
                    if let Ok(json) = serde_json::from_str::<serde_json::Value>(&body) {
                        if let Some(plain) = json.get("plainLyrics").and_then(|v| v.as_str()) {
                            return Ok(parse_or_interpolate_lyrics(plain, duration_secs));
                        }
                    }
                }
            }
        }

        // Search fallback on LRCLIB for plain lyrics
        let mut search_url = url::Url::parse("https://lrclib.net/api/search")?;
        search_url.query_pairs_mut().append_pair("q", &format!("{title} {artist}"));
        let search_resp = self
            .http
            .get(search_url)
            .header("User-Agent", "RMusic/1.0 (https://github.com/rmusic)")
            .timeout(Duration::from_millis(2500))
            .send()
            .await;

        if let Ok(r) = search_resp {
            if r.status().is_success() {
                if let Ok(body) = r.text().await {
                    if let Ok(arr) = serde_json::from_str::<Vec<serde_json::Value>>(&body) {
                        for item in arr.iter().take(3) {
                            if let Some(plain) = item.get("plainLyrics").and_then(|v| v.as_str()) {
                                return Ok(parse_or_interpolate_lyrics(plain, duration_secs));
                            }
                        }
                    }
                }
            }
        }

        Ok(Vec::new())
    }
}


pub fn parse_query_param(stream_url: &str, key: &str) -> Option<String> {
    let parsed = url::Url::parse(stream_url).ok()?;
    parsed
        .query_pairs()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.into_owned())
}

/// Decode a percent-encoded component ("-" and "_" are safe; "+" stays literal
/// because it is not a space in query-value encoding).
fn percent_decode(encoded: &str) -> String {
    let bytes = encoded.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Maps the JS quality vocabulary (high/medium/low) onto the picker's
/// saver/normal/high vocabulary, tolerating legacy stored values like "highest".
fn normalize_quality(quality: &str) -> &'static str {
    match quality {
        "low" | "saver" => "saver",
        "medium" | "normal" => "normal",
        _ => "high",
    }
}

pub fn parse_expire_timestamp(stream_url: &str) -> Option<u64> {
    parse_query_param(stream_url, "expire")?.parse::<u64>().ok()
}

pub fn parse_clen_param(stream_url: &str) -> Option<u64> {
    parse_query_param(stream_url, "clen")?
        .parse::<u64>()
        .ok()
        .filter(|&n| n > 0)
}

pub async fn probe_content_length(client: &Client, url: &str) -> Option<u64> {
    let resp = client.get(url).header("Range", "bytes=0-0").send().await.ok()?;
    let cr = resp.headers().get(reqwest::header::CONTENT_RANGE)?;
    let val = cr.to_str().ok()?;
    let (_, total) = val.split_once('/')?;
    total.trim().parse::<u64>().ok().filter(|&l| l > 0)
}

/// Cleans video/track titles for accurate lyrics and metadata queries.
pub fn clean_song_title(raw: &str) -> String {
    let mut s = raw.to_string();
    if let Some(pos) = s.find('【') {
        if let Some(end) = s.find('】') {
            if end > pos {
                s = format!("{}{}", &s[..pos], &s[end + '】'.len_utf8()..]);
            }
        }
    }
    if let Some(pos) = s.find('[') {
        if let Some(end) = s.find(']') {
            if end > pos {
                s = format!("{}{}", &s[..pos], &s[end + 1..]);
            }
        }
    }
    if let Some(pos) = s.find('(') {
        if let Some(end) = s.find(')') {
            if end > pos {
                s = format!("{}{}", &s[..pos], &s[end + 1..]);
            }
        }
    }
    let trimmed = s.trim();
    if let Some(stripped) = trimmed.split_once(". ") {
        if stripped.0.chars().all(|c| c.is_ascii_digit()) {
            return stripped.1.trim().to_string();
        }
    }
    trimmed.to_string()
}

/// Parses standard LRC `[mm:ss.xx] lyric text` into sorted `LyricLine` items in Rust.
pub fn parse_lrc_timestamps(lrc: &str) -> Vec<LyricLine> {
    let mut lines = Vec::new();
    for raw_line in lrc.lines() {
        let mut rest = raw_line.trim();
        // A line may carry several timestamps: [00:12.00][00:45.00] text
        let mut stamps: Vec<f32> = Vec::new();
        while let Some(r) = rest.strip_prefix('[') {
            if let Some((time_part, tail)) = r.split_once(']') {
                if let Some((m_str, s_str)) = time_part.split_once(':') {
                    if let (Ok(mins), Ok(secs)) = (m_str.trim().parse::<f32>(), s_str.trim().parse::<f32>()) {
                        // Reject negative/NaN timestamps: f32 accepts "-1" and would
                        // make the line active before playback even starts.
                        if mins >= 0.0 && secs >= 0.0 && mins.is_finite() && secs.is_finite() {
                            stamps.push(mins * 60.0 + secs);
                            rest = tail;
                            continue;
                        }
                    }
                }
            }
            break;
        }
        let text = rest.trim().to_string();
        if stamps.is_empty() || text.is_empty() {
            continue;
        }
        for t in stamps {
            lines.push(LyricLine {
                start_secs: t,
                text: text.clone(),
            });
        }
    }
    lines.sort_by(|a, b| a.start_secs.partial_cmp(&b.start_secs).unwrap_or(std::cmp::Ordering::Equal));
    lines
}

/// Parses LRC if present, or evenly distributes plain-text Innertube lyrics across the track duration.
pub fn parse_or_interpolate_lyrics(body: &str, duration_secs: u32) -> Vec<LyricLine> {
    let lrc = parse_lrc_timestamps(body);
    if !lrc.is_empty() {
        return lrc;
    }
    let raw_lines: Vec<&str> = body
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    if raw_lines.is_empty() {
        return Vec::new();
    }
    let total = (duration_secs.max(30) as f32) * 0.88;
    // Intro usually has no vocals; start interpolation ~5s in so line 0 does
    // not highlight during silence.
    let step = total / (raw_lines.len() as f32);
    let start = step.min(5.0);
    raw_lines
        .into_iter()
        .enumerate()
        .map(|(i, text)| LyricLine {
            start_secs: start + (i as f32) * step,
            text: text.to_string(),
        })
        .collect()
}

/// Serializes `LyricLine` vector into standard LRC `[mm:ss.xx] lyric text` format.
pub fn lyric_lines_to_lrc(lines: &[LyricLine]) -> String {
    let mut out = String::new();
    for line in lines {
        let total_secs = line.start_secs.max(0.0);
        let mins = (total_secs / 60.0).floor() as u32;
        let rem_secs = total_secs % 60.0;
        let secs = rem_secs.floor() as u32;
        let centis = ((rem_secs - (secs as f32)) * 100.0).round().min(99.0) as u32;
        out.push_str(&format!("[{:02}:{:02}.{:02}] {}\n", mins, secs, centis, line.text));
    }
    out
}

pub fn parse_tracks_from_json(val: &serde_json::Value) -> Vec<TrackInfo> {
    let mut tracks = Vec::new();
    find_tracks_in_json(val, &mut tracks);
    tracks
}

fn find_tracks_in_json(val: &serde_json::Value, tracks: &mut Vec<TrackInfo>) {
    match val {
        serde_json::Value::Object(map) => {
            if let Some(r) = map.get("musicResponsiveListItemRenderer") {
                if let Some(t) = parse_single_track_renderer(r) {
                    if !tracks.iter().any(|existing| existing.id == t.id) {
                        tracks.push(t);
                    }
                }
            }
            for v in map.values() {
                find_tracks_in_json(v, tracks);
            }
        }
        serde_json::Value::Array(arr) => {
            for item in arr {
                find_tracks_in_json(item, tracks);
            }
        }
        _ => {}
    }
}

fn parse_single_track_renderer(r: &serde_json::Value) -> Option<TrackInfo> {
    let video_id = r
        .pointer("/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/videoId")
        .and_then(|v| v.as_str())
        .or_else(|| {
            r.pointer("/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text/runs/0/navigationEndpoint/watchEndpoint/videoId")
                .and_then(|v| v.as_str())
        })
        .or_else(|| {
            r.pointer("/playlistItemData/videoId")
                .and_then(|v| v.as_str())
        })?;

    if video_id.is_empty() {
        return None;
    }

    let title = r
        .pointer("/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text/runs/0/text")
        .and_then(|v| v.as_str())
        .unwrap_or("Unknown Title")
        .to_string();

    let mut artist = "Unknown Artist".to_string();
    let mut artist_id = None;
    let mut album = None;
    let mut album_id = None;
    let mut duration_secs = 0u32;

    if let Some(cols) = r.get("flexColumns").and_then(|v| v.as_array()) {
        if cols.len() > 1 {
            if let Some(runs) = cols[1].pointer("/musicResponsiveListItemFlexColumnRenderer/text/runs").and_then(|v| v.as_array()) {
                for run in runs {
                    let text = run.get("text").and_then(|t| t.as_str()).unwrap_or_default().trim();
                    if text.is_empty() || text == "•" || text == "&" {
                        continue;
                    }

                    if let Some(nav) = run.get("navigationEndpoint").and_then(|n| n.get("browseEndpoint")) {
                        let bid = nav.get("browseId").and_then(|b| b.as_str()).unwrap_or_default();
                        if bid.starts_with("UC") {
                            artist = text.to_string();
                            artist_id = Some(bid.to_string());
                            continue;
                        } else if bid.starts_with("MPREb") {
                            album = Some(text.to_string());
                            album_id = Some(bid.to_string());
                            continue;
                        }
                    }

                    if text.contains(':') && text.chars().all(|c| c.is_ascii_digit() || c == ':') {
                        let parts: Vec<&str> = text.split(':').collect();
                        if parts.len() == 2 {
                            if let (Ok(m), Ok(s)) = (parts[0].parse::<u32>(), parts[1].parse::<u32>()) {
                                duration_secs = m * 60 + s;
                            }
                        } else if parts.len() == 3 {
                            if let (Ok(h), Ok(m), Ok(s)) = (parts[0].parse::<u32>(), parts[1].parse::<u32>(), parts[2].parse::<u32>()) {
                                duration_secs = h * 3600 + m * 60 + s;
                            }
                        }
                        continue;
                    }

                    if artist == "Unknown Artist" {
                        artist = text.to_string();
                    }
                }
            }
        }
    }

    let thumbnail_url = r
        .pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.last())
        .and_then(|t| t.get("url"))
        .and_then(|u| u.as_str())
        .unwrap_or_default()
        .to_string();

    Some(TrackInfo {
        id: video_id.to_string(),
        title,
        artist,
        artist_id,
        album,
        album_id,
        duration_secs,
        thumbnail_url,
    }).filter(|t| YtMusicExtractor::is_music_track_candidate(&t.title, t.duration_secs))
}

pub fn find_playlists_in_json(val: &serde_json::Value, list: &mut Vec<(String, String)>) {
    match val {
        serde_json::Value::Object(map) => {
            if let Some(r) = map.get("musicTwoRowItemRenderer") {
                let browse_id = r
                    .pointer("/navigationEndpoint/browseEndpoint/browseId")
                    .or_else(|| r.pointer("/title/runs/0/navigationEndpoint/browseEndpoint/browseId"))
                    .or_else(|| r.pointer("/thumbnailRenderer/musicThumbnailRenderer/navigationEndpoint/browseEndpoint/browseId"))
                    .and_then(|v| v.as_str())
                    .unwrap_or_default();
                let title = r
                    .pointer("/title/runs/0/text")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default();

                if !browse_id.is_empty()
                    && browse_id != "VLLM"
                    && browse_id != "VLSE"
                    && browse_id != "VLSS"
                    && !title.is_empty()
                    && title != "Playlist baru"
                {
                    if !list.iter().any(|(id, _)| id == browse_id) {
                        list.push((browse_id.to_string(), title.to_string()));
                    }
                }
            }
            if let Some(r) = map.get("musicResponsiveListItemRenderer") {
                let browse_id = r
                    .pointer("/navigationEndpoint/browseEndpoint/browseId")
                    .or_else(|| r.pointer("/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text/runs/0/navigationEndpoint/browseEndpoint/browseId"))
                    .and_then(|v| v.as_str())
                    .unwrap_or_default();
                let title = r
                    .pointer("/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text/runs/0/text")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default();

                if (browse_id.starts_with("VL") || browse_id.starts_with("PL") || browse_id.starts_with("MPREb"))
                    && browse_id != "VLLM"
                    && browse_id != "VLSE"
                    && browse_id != "VLSS"
                    && !title.is_empty()
                {
                    if !list.iter().any(|(id, _)| id == browse_id) {
                        list.push((browse_id.to_string(), title.to_string()));
                    }
                }
            }
            for v in map.values() {
                find_playlists_in_json(v, list);
            }
        }
        serde_json::Value::Array(arr) => {
            for item in arr {
                find_playlists_in_json(item, list);
            }
        }
        _ => {}
    }
}

pub fn parse_tagged_translation_lines(translated_text: &str, total: usize) -> Vec<Option<String>> {
    let mut out = vec![None; total];
    if total == 0 || translated_text.trim().is_empty() {
        return out;
    }
    static TAG_RE: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"(?:^|\s)\[(\d+)\]\s*").expect("valid tag regex"));
    let re = &*TAG_RE;
    let matches: Vec<(usize, usize, usize)> = re
        .captures_iter(translated_text)
        .filter_map(|cap| {
            let full = cap.get(0)?;
            let idx = cap.get(1)?.as_str().parse::<usize>().ok()?;
            if idx < total {
                Some((idx, full.end(), full.start()))
            } else {
                None
            }
        })
        .collect();
    for (pos, &(idx, content_start, _)) in matches.iter().enumerate() {
        let content_end = matches
            .get(pos + 1)
            .map(|&(_, _, next_start)| next_start)
            .unwrap_or(translated_text.len());
        if content_start <= content_end {
            let slice = translated_text[content_start..content_end].trim();
            if !slice.is_empty() {
                out[idx] = Some(slice.to_string());
            }
        }
    }
    out
}

pub fn extract_clients5_text(val: &serde_json::Value) -> Option<String> {
    let arr = val.as_array()?;
    if arr.is_empty() {
        return None;
    }
    if arr.first().and_then(|v| v.as_array()).is_some() {
        let mut combined = String::new();
        for item in arr {
            if let Some(seg) = item.as_array().and_then(|a| a.first()).and_then(|v| v.as_str()) {
                combined.push_str(seg);
            }
        }
        return if combined.trim().is_empty() { None } else { Some(combined) };
    }
    arr.first().and_then(|v| v.as_str()).map(|s| s.to_string()).filter(|s| !s.trim().is_empty())
}

/// Romanize CJK/Korean lyrics lines to Latin script via Google translate_a/single
/// with dt=rm (transliteration). Lines already in Latin script pass through unchanged.
/// shortcut: relies on an undocumented Google endpoint, same as translate_lyrics_lines.
pub async fn romanize_lyrics_lines(lines: Vec<String>) -> Result<Vec<String>, String> {
    if lines.is_empty() {
        return Ok(Vec::new());
    }
    let client = Client::builder()
        .timeout(Duration::from_secs(6))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.0.0 Safari/537.36")
        .build()
        .map_err(|e| e.to_string())?;

    let mut result = lines.clone();
    let total = lines.len();
    const CHUNK_SIZE: usize = 18;

    // Only lines containing non-Latin CJK/Hangul/Kana scripts need romanization.
    let needs_rm = |s: &str| {
        s.chars().any(|c|
            ('\u{3040}'..='\u{30FF}').contains(&c)   // Hiragana/Katakana
            || ('\u{AC00}'..='\u{D7AF}').contains(&c) // Hangul
            || ('\u{4E00}'..='\u{9FFF}').contains(&c) // CJK Unified
        )
    };

    let mut join_set = tokio::task::JoinSet::new();

    for chunk_start in (0..total).step_by(CHUNK_SIZE) {
        let chunk_end = (chunk_start + CHUNK_SIZE).min(total);
        let tagged_pairs: Vec<(usize, String)> = (chunk_start..chunk_end)
            .filter_map(|idx| {
                let trimmed = lines[idx].trim();
                if trimmed.is_empty() || !needs_rm(trimmed) {
                    None
                } else {
                    Some((idx, trimmed.to_string()))
                }
            })
            .collect();
        if tagged_pairs.is_empty() {
            continue;
        }

        let client = client.clone();

        join_set.spawn(async move {
            let mut parsed_chunk: Vec<Option<String>> = vec![None; total];

            // Batch transliteration: tag each line, request dt=rm only.
            let query_body = tagged_pairs
                .iter()
                .map(|(idx, text)| format!("[{}] {}", idx, text))
                .collect::<Vec<_>>()
                .join("\n");
            let form_body = url::form_urlencoded::Serializer::new(String::new())
                .append_pair("q", &query_body)
                .finish();
            let rm_url = "https://translate.googleapis.com/translate_a/single?client=gtx&sl=auto&tl=en&dt=rm";
            if let Ok(resp) = client
                .post(rm_url)
                .header("Content-Type", "application/x-www-form-urlencoded; charset=UTF-8")
                .body(form_body)
                .send()
                .await
            {
                if resp.status().is_success() {
                    // Response: [null, null, [ [romanized, source, ...], ... ], ...]
                    if let Ok(json_val) = resp.json::<serde_json::Value>().await {
                        if let Some(sents) = json_val.get(0).and_then(|v| v.as_array()) {
                            let mut combined = String::new();
                            for seg in sents {
                                if let Some(rm) = seg.get(3).and_then(|v| v.as_str()) {
                                    combined.push_str(rm);
                                }
                            }
                            parsed_chunk = parse_tagged_translation_lines(&combined, total);
                        }
                    }
                }
            }

            // Per-line fallback for lines the batch missed.
            for (idx, text) in &tagged_pairs {
                if parsed_chunk.get(*idx).and_then(|v| v.as_ref()).is_some() {
                    continue;
                }
                let form = url::form_urlencoded::Serializer::new(String::new())
                    .append_pair("q", text)
                    .finish();
                if let Ok(resp) = client
                    .post(rm_url)
                    .header("Content-Type", "application/x-www-form-urlencoded; charset=UTF-8")
                    .body(form)
                    .send()
                    .await
                {
                    if resp.status().is_success() {
                        if let Ok(json_val) = resp.json::<serde_json::Value>().await {
                            if let Some(sents) = json_val.get(0).and_then(|v| v.as_array()) {
                                if let Some(rm) = sents.first().and_then(|s| s.get(3)).and_then(|v| v.as_str()) {
                                    let rm = rm.trim();
                                    if !rm.is_empty() {
                                        parsed_chunk[*idx] = Some(rm.to_string());
                                    }
                                }
                            }
                        }
                    }
                }
            }

            let mut out = Vec::with_capacity(tagged_pairs.len());
            for (idx, _) in tagged_pairs {
                if let Some(rm) = parsed_chunk.get(idx).and_then(|v| v.as_ref()) {
                    out.push((idx, rm.clone()));
                }
            }
            out
        });
    }

    while let Some(res) = join_set.join_next().await {
        if let Ok(chunk_items) = res {
            for (idx, rm) in chunk_items {
                if idx < result.len() {
                    result[idx] = rm;
                }
            }
        }
    }

    Ok(result)
}

fn detect_mymemory_source_lang(text: &str) -> &'static str {
    if text.chars().any(|c| ('\u{3040}'..='\u{30FF}').contains(&c)) {
        "ja"
    } else if text.chars().any(|c| ('\u{AC00}'..='\u{D7AF}').contains(&c)) {
        "ko"
    } else if text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)) {
        "zh-CN"
    } else {
        "en"
    }
}

pub async fn translate_lyrics_lines(lines: Vec<String>, target_lang: &str) -> Result<Vec<String>, String> {
    if lines.is_empty() {
        return Ok(Vec::new());
    }
    let tl = if target_lang.trim().is_empty() { "id" } else { target_lang.trim() }.to_string();
    let client = Client::builder()
        .timeout(Duration::from_secs(6))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.0.0 Safari/537.36")
        .build()
        .map_err(|e| e.to_string())?;

    let mut result = lines.clone();
    let total = lines.len();
    const CHUNK_SIZE: usize = 18;

    let mut join_set = tokio::task::JoinSet::new();

    for chunk_start in (0..total).step_by(CHUNK_SIZE) {
        let chunk_end = (chunk_start + CHUNK_SIZE).min(total);
        let tagged_pairs: Vec<(usize, String)> = (chunk_start..chunk_end)
            .filter_map(|idx| {
                let trimmed = lines[idx].trim();
                if trimmed.is_empty() {
                    None
                } else {
                    Some((idx, trimmed.to_string()))
                }
            })
            .collect();
        if tagged_pairs.is_empty() {
            continue;
        }

        let client = client.clone();
        let tl = tl.clone();

        join_set.spawn(async move {
            let query_body = tagged_pairs
                .iter()
                .map(|(idx, text)| format!("[{}] {}", idx, text))
                .collect::<Vec<_>>()
                .join("\n");

            let mut parsed_chunk = vec![None; total];

            // Tier 1: Fast Google Chrome Extension endpoint (rarely rate-limited, single batch GET)
            if let Ok(c5_url) = url::Url::parse_with_params(
                "https://clients5.google.com/translate_a/t",
                &[
                    ("client", "dict-chrome-ex"),
                    ("sl", "auto"),
                    ("tl", tl.as_str()),
                    ("q", query_body.as_str()),
                ],
            ) {
                if let Ok(resp) = client.get(c5_url).send().await {
                    if resp.status().is_success() {
                        if let Ok(json_val) = resp.json::<serde_json::Value>().await {
                            if let Some(combined) = extract_clients5_text(&json_val) {
                                parsed_chunk = parse_tagged_translation_lines(&combined, total);
                            }
                        }
                    }
                }
            }

            // Tier 2: Secondary Google GTX POST fallback if Tier 1 returned no parsed lines
            let resolved_tier1 = tagged_pairs
                .iter()
                .filter(|(idx, _)| parsed_chunk.get(*idx).and_then(|v| v.as_ref()).is_some())
                .count();
            if resolved_tier1 == 0 {
                let form_body = url::form_urlencoded::Serializer::new(String::new())
                    .append_pair("q", &query_body)
                    .finish();
                let gtx_url = format!(
                    "https://translate.googleapis.com/translate_a/single?client=gtx&sl=auto&tl={}&dt=t",
                    tl
                );
                if let Ok(resp) = client
                    .post(&gtx_url)
                    .header("Content-Type", "application/x-www-form-urlencoded; charset=UTF-8")
                    .body(form_body)
                    .send()
                    .await
                {
                    if resp.status().is_success() {
                        if let Ok(json_val) = resp.json::<serde_json::Value>().await {
                            let mut combined = String::new();
                            if let Some(arr) = json_val.get(0).and_then(|v| v.as_array()) {
                                for item in arr {
                                    if let Some(seg) = item.get(0).and_then(|s| s.as_str()) {
                                        combined.push_str(seg);
                                    }
                                }
                            }
                            parsed_chunk = parse_tagged_translation_lines(&combined, total);
                        }
                    }
                }
            }

            // Tier 3: Compact batched MyMemory fallback only for lines still missing (never 1-by-1 across full song)
            let missing: Vec<(usize, String)> = tagged_pairs
                .iter()
                .filter(|(idx, text)| {
                    parsed_chunk.get(*idx).and_then(|v| v.as_ref()).is_none()
                        && detect_mymemory_source_lang(text) != tl.as_str()
                })
                .cloned()
                .collect();

            if !missing.is_empty() {
                let mut pos = 0;
                while pos < missing.len() {
                    let mut batch = Vec::new();
                    let mut batch_len = 0usize;
                    let src_lang = detect_mymemory_source_lang(&missing[pos].1);
                    while pos < missing.len() {
                        let (idx, ref text) = missing[pos];
                        let tagged = format!("[{}] {}", idx, text);
                        if !batch.is_empty() && (batch_len + tagged.len() + 1 > 400 || detect_mymemory_source_lang(text) != src_lang) {
                            break;
                        }
                        batch_len += tagged.len() + 1;
                        batch.push((idx, tagged));
                        pos += 1;
                    }
                    let batch_query = batch.iter().map(|(_, s)| s.as_str()).collect::<Vec<_>>().join("\n");
                    let langpair = format!("{}|{}", src_lang, tl);
                    if let Ok(mm_url) = url::Url::parse_with_params(
                        "https://api.mymemory.translated.net/get",
                        &[("q", batch_query.as_str()), ("langpair", langpair.as_str())],
                    ) {
                        if let Ok(mm_resp) = client.get(mm_url).send().await {
                            if mm_resp.status().is_success() {
                                if let Ok(mm_json) = mm_resp.json::<serde_json::Value>().await {
                                    if let Some(tr) = mm_json
                                        .pointer("/responseData/translatedText")
                                        .and_then(|v| v.as_str())
                                    {
                                        let clean_tr = tr.trim();
                                        if !clean_tr.is_empty() && !clean_tr.starts_with("MYMEMORY WARNING") {
                                            let mapped = parse_tagged_translation_lines(clean_tr, total);
                                            let mut matched_any = false;
                                            for (idx, _) in &batch {
                                                if let Some(m) = mapped.get(*idx).and_then(|v| v.as_ref()) {
                                                    parsed_chunk[*idx] = Some(m.clone());
                                                    matched_any = true;
                                                }
                                            }
                                            if !matched_any && batch.len() == 1 {
                                                parsed_chunk[batch[0].0] = Some(clean_tr.to_string());
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            let mut out = Vec::with_capacity(tagged_pairs.len());
            for (idx, _) in tagged_pairs {
                if let Some(tr) = parsed_chunk.get(idx).and_then(|v| v.as_ref()) {
                    out.push((idx, tr.clone()));
                }
            }
            out
        });
    }

    while let Some(res) = join_set.join_next().await {
        if let Ok(chunk_items) = res {
            for (idx, tr) in chunk_items {
                if idx < result.len() {
                    result[idx] = tr;
                }
            }
        }
    }

    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_multi_timestamp_lrc_lines() {
        let lrc = "[00:12.00][00:45.50] Chorus line\n[00:20.5]Second\nnot a lyric line\n[00:05.00]Intro";
        let lines = parse_lrc_timestamps(lrc);
        assert_eq!(lines.len(), 4);
        assert_eq!(lines[0].start_secs, 5.0);
        assert_eq!(lines[0].text, "Intro");
        assert_eq!(lines[1].start_secs, 12.0);
        assert_eq!(lines[2].start_secs, 20.5);
        assert_eq!(lines[3].start_secs, 45.5);
        assert_eq!(lines[3].text, "Chorus line");
    }

    #[test]
    fn interpolates_plain_lyrics_after_intro() {
        let lines = parse_or_interpolate_lyrics("one\ntwo\nthree", 100);
        assert_eq!(lines.len(), 3);
        // Line 0 starts ~5s in, not at 0, so it doesn't highlight during the intro.
        assert!(lines[0].start_secs > 0.0);
        assert!(lines[2].start_secs < 88.0);
    }

    #[test]
    fn rejects_negative_and_junk_lrc_timestamps() {
        let lrc = "[-1:30] bad\n[abc] junk\n[00:10.0] good\n[] empty";
        let lines = parse_lrc_timestamps(lrc);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].start_secs, 10.0);
        assert_eq!(lines[0].text, "good");
    }

    #[test]
    fn filters_and_cleans_music_tracks() {        assert!(!YtMusicExtractor::is_music_track_candidate("3 Hours of Chill Lofi Music", 10800));
        assert!(YtMusicExtractor::is_music_track_candidate("YOASOBI - Idol (Official Music Video)", 213));
        let (title, artist) = YtMusicExtractor::clean_video_track_title("YOASOBI - Idol (Official Music Video)", "Ayase / YOASOBI");
        assert_eq!(title, "Idol");
        assert_eq!(artist, "YOASOBI");
    }

    #[test]
    fn parses_googlevideo_expire_and_clen_params() {
        let sample = "https://rr3---sn-abcd.googlevideo.com/videoplayback?expire=1893456000&clen=4128765&itag=251&mime=audio%2Fwebm";
        assert_eq!(parse_expire_timestamp(sample), Some(1893456000));
        assert_eq!(parse_clen_param(sample), Some(4128765));
    }

    #[test]
    fn recovers_url_from_signature_cipher() {
        // Plain url wins when present.
        let plain = serde_json::json!({ "url": "https://x/a.webm" });
        assert_eq!(
            YtMusicExtractor::stream_url_of(&plain),
            Some("https://x/a.webm".to_string())
        );

        // A signatureCipher with `s` requires deciphering and must be rejected.
        let cipher = serde_json::json!({
            "signatureCipher": "s=ABCDEF&sp=sig&url=https%3A%2F%2Frr1---sn-abc.googlevideo.com%2Fvideoplayback%3Fitag%3D251%26expire%3D1893456000"
        });
        assert_eq!(YtMusicExtractor::stream_url_of(&cipher), None);

        let unsigned = serde_json::json!({
            "signatureCipher": "sp=sig&url=https%3A%2F%2Frr1---sn-abc.googlevideo.com%2Fvideoplayback%3Fitag%3D251"
        });
        assert_eq!(YtMusicExtractor::stream_url_of(&unsigned), Some("https://rr1---sn-abc.googlevideo.com/videoplayback?itag=251".to_string()));

        // Entries without any source URL are still rejected.
        let none = serde_json::json!({ "itag": 251 });
        assert_eq!(YtMusicExtractor::stream_url_of(&none), None);
    }

    #[test]
    fn percent_decode_handles_escapes_and_literals() {
        assert_eq!(percent_decode("a%2Fb%3Fc%3Dd"), "a/b?c=d");
        assert_eq!(percent_decode("no-escapes_here"), "no-escapes_here");
        // Malformed escapes are passed through instead of panicking.
        assert_eq!(percent_decode("bad%zz"), "bad%zz");
        assert_eq!(percent_decode("trailing%"), "trailing%");
    }

    #[test]
    fn parses_lrc_synced_lines_in_order() {
        let sample = "[00:12.50] First line\n[00:04.00] Intro line\n[01:02.25] Chorus";
        let parsed = parse_lrc_timestamps(sample);
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0].start_secs, 4.0);
        assert_eq!(parsed[0].text, "Intro line");
        assert_eq!(parsed[2].start_secs, 62.25);
    }

    #[test]
    fn serializes_lyric_lines_to_lrc_and_roundtrips() {
        let lines = vec![
            LyricLine { start_secs: 0.0, text: "Intro".to_string() },
            LyricLine { start_secs: 15.5, text: "Verse 1".to_string() },
            LyricLine { start_secs: 72.45, text: "Chorus".to_string() },
        ];
        let lrc = lyric_lines_to_lrc(&lines);
        assert!(lrc.contains("[00:00.00] Intro"));
        assert!(lrc.contains("[00:15.50] Verse 1"));
        assert!(lrc.contains("[01:12.45] Chorus"));

        let parsed = parse_lrc_timestamps(&lrc);
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0].text, "Intro");
        assert_eq!(parsed[0].start_secs, 0.0);
        assert_eq!(parsed[1].text, "Verse 1");
        assert_eq!(parsed[1].start_secs, 15.5);
        assert_eq!(parsed[2].text, "Chorus");
        assert_eq!(parsed[2].start_secs, 72.45);
    }

    #[test]
    fn parses_tagged_translation_lines_preserving_indices() {
        let translated = "[0] Aku hanya ingin menyanyikan lagu\n[1] Untukmu malam ini [2] Selamanya bersama";
        let mapped = parse_tagged_translation_lines(translated, 3);
        assert_eq!(mapped[0].as_deref(), Some("Aku hanya ingin menyanyikan lagu"));
        assert_eq!(mapped[1].as_deref(), Some("Untukmu malam ini"));
        assert_eq!(mapped[2].as_deref(), Some("Selamanya bersama"));
    }

    #[test]
    fn extracts_clients5_translation_payload_variants() {
        let flat = serde_json::json!(["[0] Halo dunia", "en"]);
        assert_eq!(extract_clients5_text(&flat).as_deref(), Some("[0] Halo dunia"));

        let simple_nested = serde_json::json!([["[0] Halo", "en"], ["\n[1] Dunia", "en"]]);
        assert_eq!(extract_clients5_text(&simple_nested).as_deref(), Some("[0] Halo\n[1] Dunia"));

        let empty_payload = serde_json::json!([]);
        assert_eq!(extract_clients5_text(&empty_payload), None);
    }

    #[test]
    fn serializes_resolved_stream_with_canvas_url() {
        let stream = ResolvedStream {
            video_id: "test12345".to_string(),
            url: "https://example.com/audio.m4a".to_string(),
            itag: 140,
            mime_hint: "m4a".to_string(),
            bitrate: 128000,
            content_length: Some(1024),
            expires_at: 1893456000,
            duration_secs: 200,
            title: "Test Song".to_string(),
            artist: "Test Artist".to_string(),
            thumbnail_url: "https://example.com/cover.jpg".to_string(),
            is_local: false,
            canvas_url: Some("https://example.com/canvas_loop.mp4".to_string()),
        };
        let json = serde_json::to_string(&stream).expect("serialize stream");
        assert!(json.contains("canvas_loop.mp4"));
        let de: ResolvedStream = serde_json::from_str(&json).expect("deserialize stream");
        assert_eq!(de.canvas_url, Some("https://example.com/canvas_loop.mp4".to_string()));
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn embedded_botguard_extracts_idempotently() {
        let dir = std::env::temp_dir().join(format!("rmusic_bg_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let wrapper = ensure_embedded_botguard_in_dir(&dir).expect("extract embedded botguard");
        let real = dir.join("rustypipe-botguard-real.exe");
        assert!(wrapper.is_file());
        assert!(real.is_file());
        assert_eq!(std::fs::metadata(&wrapper).unwrap().len(), BOTGUARD_WRAPPER_BYTES.len() as u64);
        assert_eq!(std::fs::metadata(&real).unwrap().len(), BOTGUARD_REAL_BYTES.len() as u64);

        let wrapper2 = ensure_embedded_botguard_in_dir(&dir).expect("idempotent second call");
        assert_eq!(wrapper, wrapper2);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
