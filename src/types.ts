export interface LyricLine {
  start_secs: number;
  start_time?: number;
  text: string;
}

export interface TrackInfo {
  id: string;
  title: string;
  artist: string;
  artist_id?: string | null;
  album?: string | null;
  album_id?: string | null;
  duration_secs: number;
  thumbnail_url: string;
}

export interface ArtistInfo {
  id: string;
  name: string;
  avatar_url: string;
  thumbnail?: string;
  subscriber_count?: number | null;
}

export interface AlbumInfo {
  id: string;
  name: string;
  title?: string;
  artist: string;
  artist_id?: string | null;
  cover_url: string;
  thumbnail?: string;
  year?: number | null;
}

export interface PlaylistInfo {
  id: string;
  name: string;
  author?: string | null;
  thumbnail_url: string;
  track_count?: number | null;
}

export interface SearchAllResult {
  tracks: TrackInfo[];
  albums: AlbumInfo[];
  artists: ArtistInfo[];
  playlists: PlaylistInfo[];
}

export interface HomeShelf {
  id: string;
  title: string;
  subtitle?: string | null;
  shelf_type: 'tracks' | 'albums' | 'playlists' | 'artists';
  tracks: TrackInfo[];
  albums: AlbumInfo[];
  playlists: PlaylistInfo[];
  artists: ArtistInfo[];
}

export interface HomeFeedData {
  shelves: HomeShelf[];
  tracks: TrackInfo[];
  albums: AlbumInfo[];
  playlists: PlaylistInfo[];
  artists: ArtistInfo[];
}

export interface ArtistDetail {
  id: string;
  name: string;
  header_image_url: string;
  description?: string | null;
  subscriber_count?: number | null;
  tracks: TrackInfo[];
  albums: AlbumInfo[];
  playlists: PlaylistInfo[];
  similar_artists: ArtistInfo[];
}

export interface CollectionDetail {
  id: string;
  title: string;
  description?: string | null;
  thumbnail_url: string;
  author?: string | null;
  year?: number | null;
  tracks: TrackInfo[];
}

export interface ResolvedStream {
  video_id: string;
  url: string;
  itag: number;
  mime_hint: string;
  bitrate: number;
  content_length?: number | null;
  expires_at: number;
  duration_secs: number;
  title: string;
  artist: string;
  thumbnail_url: string;
  is_local?: boolean;
  canvas_url?: string | null;
}

export interface DownloadedTrackInfo {
  video_id: string;
  title: string;
  artist: string;
  filename: string;
  path: string;
  size_bytes: number;
  album?: string | null;
  duration_secs?: number;
  local_cover_path?: string | null;
  cover_data_url?: string | null;
}

export interface SystemHealthInfo {
  latency_ms: number;
  cache_size_mb: number;
  downloads_count: number;
  downloads_size_mb: number;
  botguard_ok: boolean;
}

export interface TrackLyrics {
  video_id: string;
  synced: boolean;
  lines: LyricLine[];
  source_footer: string;
  plain_lyrics?: string;
  sync_type?: 'synced' | 'plain';
}

export interface PlayerStateUpdate {
  track_id: string;
  position_secs: number;
  duration_secs: number;
  is_playing: boolean;
  is_buffering: boolean;
  stream_itag: number;
  prefetched_next_id: string | null;
  is_ended?: boolean;
  /** Honest playback phase from the audio thread; UI should render from this. */
  player_state?: 'idle' | 'resolving' | 'buffering' | 'playing' | 'paused' | 'seeking' | 'recovering' | 'ended' | 'error' | 'stopped';
  /** Human-readable terminal error, present only when player_state is 'error'. */
  last_error?: string | null;
}

export interface YtSyncedPlaylist {
  id: string;
  name: string;
  tracks: TrackInfo[];
}

export interface YtAccountSyncResult {
  logged_in: boolean;
  auth_method: string;
  auth_status?: string;
  history: TrackInfo[];
  liked_tracks: TrackInfo[];
  playlists: YtSyncedPlaylist[];
  account_name?: string | null;
  account_email?: string | null;
  account_avatar?: string | null;
}

export interface AppSettings {
  streaming_quality: string;
  download_quality: string;
  mobile_streaming_quality: string;
  high_performance_mode: boolean;
  prefetch_next: boolean;
  prefetch_seconds: number;
  crossfade_seconds: number;
  audio_normalization: boolean;
  dynamic_theme: boolean;
  accent_preset: string;
  ambient_mesh_mode: string;
  sidebar_default_expanded: boolean;
  lyrics_font_size: string;
  lyrics_blur_inactive: boolean;
  max_cache_mb: number;
  custom_download_dir: string | null;
  close_to_tray: boolean;
  global_media_keys: boolean;
  ui_scale: number;
  music_region?: string;
}

export interface CustomPlaylist {
  id: string;
  name: string;
  description?: string;
  cover_url?: string | null;
  created_at: number;
  tracks: TrackInfo[];
}

export interface HistoryEntry {
  track: TrackInfo;
  played_at: number;
  play_count: number;
}

export interface OfflineTrackInfo {
  video_id: string;
  title: string;
  artist: string;
  album?: string | null;
  duration_secs: number;
  local_audio_path: string;
  local_cover_path?: string | null;
  file_size_bytes: number;
  downloaded_at: number;
}

export interface DownloadProgress {
  video_id: string;
  title: string;
  artist: string;
  downloaded_bytes: number;
  total_bytes: number;
  status: 'Queued' | 'Downloading' | 'Completed' | 'Failed';
  progress_percent: number;
  speed_kbps: number;
  album?: string | null;
  duration_secs?: number | null;
  cover_url?: string | null;
}

export interface DownloadStats {
  total_bytes: number;
  count: number;
  download_dir: string;
}

export interface AudioDeviceInfo {
  name: string;
  is_default: boolean;
}

export interface DspSettings {
  bass_db: number;
  mid_db: number;
  treble_db: number;
  normalize: boolean;
}

export interface ScannedAudioTrack {
  file_path: string;
  title: string;
  artist: string;
  album?: string | null;
  duration_secs: number;
  file_size_bytes: number;
  format: string;
}
