import type { TrackInfo, AlbumInfo, ArtistInfo } from './types';
import { loadJSON, saveJSON } from './lib/storage';

export interface LocalPlaylist {
  id: string;
  name: string;
  description?: string;
  created_at: number;
  tracks: TrackInfo[];
  yt_playlist_id?: string;
}

export type Playlist = LocalPlaylist;
export type CustomPlaylist = LocalPlaylist;
export type SavedAlbum = AlbumInfo;
export type SavedArtist = ArtistInfo;

export interface OfflineTrackInfo extends TrackInfo {
  video_id?: string;
  path?: string;
  size?: number;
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
  duration_secs: number;
  cover_url: string;
}

export interface AppSettings {
  audioQuality: 'high' | 'normal' | 'saver'; // 256k | 128k | 64k
  autoPrefetch: boolean;
  downloadQuality: 'high' | 'normal';
  autoUpdate: boolean;
  ambientGlow: boolean;
  syncedLyrics: boolean;
  autoRadio: boolean;
  uiScale: number; // 85, 95, 100, 110, 120
}

export interface LibraryStore {
  liked_tracks: TrackInfo[];
  recently_played: TrackInfo[];
  playlists: LocalPlaylist[];
  saved_albums: AlbumInfo[];
  saved_artists: ArtistInfo[];
  offline_tracks: Record<string, { path: string; size: number; saved_at: number }>;
  settings: AppSettings;
}

const STORAGE_KEY = 'rmusic_local_library';

const DEFAULT_SETTINGS: AppSettings = {
  audioQuality: 'high',
  autoPrefetch: true,
  downloadQuality: 'high',
  autoUpdate: true,
  ambientGlow: true,
  syncedLyrics: true,
  autoRadio: true,
  uiScale: 100
};

function loadLibrary(): LibraryStore {
  const parsed = loadJSON<LibraryStore>(STORAGE_KEY);
  if (parsed) {
    if (!Array.isArray(parsed.playlists)) {
      parsed.playlists = [];
    }
    if (parsed.playlists.length === 0) {
      parsed.playlists.push({
        id: 'favs',
        name: 'Favorit Saya',
        created_at: Date.now(),
        tracks: []
      });
    }
    if (!Array.isArray(parsed.liked_tracks)) {
      parsed.liked_tracks = [];
    }
    if (!Array.isArray(parsed.recently_played)) {
      parsed.recently_played = [];
    }
    if (!Array.isArray(parsed.saved_albums)) {
      parsed.saved_albums = [];
    }
    if (!Array.isArray(parsed.saved_artists)) {
      parsed.saved_artists = [];
    }
    if (!parsed.settings) {
      parsed.settings = { ...DEFAULT_SETTINGS };
    }
    return parsed;
  }
  return {
    liked_tracks: [],
    recently_played: [],
    playlists: [
      { id: 'favs', name: 'Favorit Saya', created_at: Date.now(), tracks: [] }
    ],
    saved_albums: [],
    saved_artists: [],
    offline_tracks: {},
    settings: { ...DEFAULT_SETTINGS }
  };
}

function saveLibrary(data: LibraryStore) {
  saveJSON(STORAGE_KEY, data);
}

export const library = {
  get: loadLibrary,
  getStore: loadLibrary,
  mergeSyncedData(incoming: { favorite_tracks?: TrackInfo[]; local_playlists?: LocalPlaylist[] }) {
    const data = loadLibrary();
    if (Array.isArray(incoming.favorite_tracks)) {
      const existingIds = new Set(data.liked_tracks.map(t => t.id));
      for (const t of incoming.favorite_tracks) {
        if (!existingIds.has(t.id)) {
          data.liked_tracks.push(t);
          existingIds.add(t.id);
        }
      }
      const favPl = data.playlists.find(p => p.id === 'favs');
      if (favPl) {
        favPl.tracks = [...data.liked_tracks];
      }
    }
    if (Array.isArray(incoming.local_playlists)) {
      for (const incPl of incoming.local_playlists) {
        if (incPl.id === 'favs') continue;
        const existing = data.playlists.find(p => p.id === incPl.id || p.name.toLowerCase() === incPl.name.toLowerCase());
        if (existing) {
          const exTrackIds = new Set(existing.tracks.map(t => t.id));
          for (const tr of incPl.tracks || []) {
            if (!exTrackIds.has(tr.id)) {
              existing.tracks.push(tr);
              exTrackIds.add(tr.id);
            }
          }
        } else {
          data.playlists.push(incPl);
        }
      }
    }
    saveLibrary(data);
    return data;
  },
  getSettings(): AppSettings {
    return { ...DEFAULT_SETTINGS, ...(loadLibrary().settings || {}) };
  },
  saveSettings(settings: Partial<AppSettings>): AppSettings {
    const data = loadLibrary();
    data.settings = { ...(data.settings || DEFAULT_SETTINGS), ...settings };
    saveLibrary(data);
    return data.settings;
  },
  isLiked(id: string): boolean {
    return loadLibrary().liked_tracks.some(t => t.id === id);
  },
  toggleLike(track: TrackInfo): boolean {
    const data = loadLibrary();
    const idx = data.liked_tracks.findIndex(t => t.id === track.id);
    let liked = false;
    if (idx >= 0) {
      data.liked_tracks.splice(idx, 1);
    } else {
      data.liked_tracks.unshift(track);
      liked = true;
    }
    const favPl = data.playlists.find(p => p.id === 'favs');
    if (favPl) {
      favPl.tracks = [...data.liked_tracks];
    }
    saveLibrary(data);
    return liked;
  },
  recordRecentlyPlayed(track: TrackInfo) {
    const data = loadLibrary();
    if (!Array.isArray(data.recently_played)) {
      data.recently_played = [];
    }
    data.recently_played = data.recently_played.filter(t => t.id !== track.id);
    data.recently_played.unshift(track);
    if (data.recently_played.length > 30) {
      data.recently_played = data.recently_played.slice(0, 30);
    }
    saveLibrary(data);
  },
  getRecentlyPlayed(): TrackInfo[] {
    return loadLibrary().recently_played || [];
  },
  // Single-read refresh for play handlers: recents + like state only, so a play
  // does not JSON-parse the whole library three times (BitChord v1.9 pattern).
  getRecentsAndLiked(currentId: string | null): { recents: TrackInfo[]; liked: boolean } {
    const data = loadLibrary();
    return {
      recents: data.recently_played || [],
      liked: currentId ? data.liked_tracks.some(t => t.id === currentId) : false
    };
  },
  isAlbumSaved(id: string): boolean {
    return (loadLibrary().saved_albums || []).some(a => a.id === id);
  },
  toggleSaveAlbum(album: AlbumInfo): boolean {
    const data = loadLibrary();
    if (!Array.isArray(data.saved_albums)) data.saved_albums = [];
    const idx = data.saved_albums.findIndex(a => a.id === album.id);
    let saved = false;
    if (idx >= 0) {
      data.saved_albums.splice(idx, 1);
    } else {
      data.saved_albums.unshift(album);
      saved = true;
    }
    saveLibrary(data);
    return saved;
  },
  isArtistSaved(id: string): boolean {
    return (loadLibrary().saved_artists || []).some(a => a.id === id);
  },
  toggleSaveArtist(artist: ArtistInfo): boolean {
    const data = loadLibrary();
    if (!Array.isArray(data.saved_artists)) data.saved_artists = [];
    const idx = data.saved_artists.findIndex(a => a.id === artist.id);
    let saved = false;
    if (idx >= 0) {
      data.saved_artists.splice(idx, 1);
    } else {
      data.saved_artists.unshift(artist);
      saved = true;
    }
    saveLibrary(data);
    return saved;
  },
  createPlaylist(name: string, yt_playlist_id?: string): LocalPlaylist {
    const data = loadLibrary();
    if (!Array.isArray(data.playlists)) {
      data.playlists = [];
    }
    const cleanName = name.trim() || `Playlist #${data.playlists.length + 1}`;
    const newPl: LocalPlaylist = {
      id: 'pl_' + Date.now().toString(36) + Math.random().toString(36).slice(2, 5),
      name: cleanName,
      created_at: Date.now(),
      tracks: [],
      yt_playlist_id
    };
    data.playlists.push(newPl);
    saveLibrary(data);
    return newPl;
  },
  setPlaylistYtId(id: string, ytId: string) {
    const data = loadLibrary();
    const pl = data.playlists.find(p => p.id === id);
    if (pl) {
      pl.yt_playlist_id = ytId;
      saveLibrary(data);
    }
  },
  deletePlaylist(id: string) {
    const data = loadLibrary();
    data.playlists = data.playlists.filter(p => p.id !== id);
    saveLibrary(data);
  },
  reorderPlaylistTrack(playlistId: string, fromIdx: number, toIdx: number) {
    if (fromIdx === toIdx) return;
    const data = loadLibrary();
    const pl = data.playlists.find(p => p.id === playlistId);
    if (!pl || fromIdx < 0 || toIdx < 0 || fromIdx >= pl.tracks.length || toIdx >= pl.tracks.length) return;
    const [moved] = pl.tracks.splice(fromIdx, 1);
    pl.tracks.splice(toIdx, 0, moved);
    saveLibrary(data);
  },
  renamePlaylist(id: string, newName: string) {
    const data = loadLibrary();
    const pl = data.playlists.find(p => p.id === id);
    if (pl && newName.trim()) {
      pl.name = newName.trim();
      saveLibrary(data);
    }
  },
  addToPlaylist(playlistId: string, track: TrackInfo) {
    const data = loadLibrary();
    const pl = data.playlists.find(p => p.id === playlistId);
    if (pl && !pl.tracks.some(t => t.id === track.id)) {
      pl.tracks.push(track);
      saveLibrary(data);
    }
  },
  removeFromPlaylist(playlistId: string, trackId: string) {
    const data = loadLibrary();
    const pl = data.playlists.find(p => p.id === playlistId);
    if (pl) {
      pl.tracks = pl.tracks.filter(t => t.id !== trackId);
      saveLibrary(data);
    }
  },
  importExternalPlaylist(name: string, tracks: TrackInfo[], externalId?: string): LocalPlaylist {
    const data = loadLibrary();
    const plId = externalId ? `yt_${externalId}` : 'pl_' + Date.now().toString(36);
    let existing = data.playlists.find(p => p.id === plId || p.name === name);
    if (existing) {
      for (const t of tracks) {
        if (!existing.tracks.some(et => et.id === t.id)) {
          existing.tracks.push(t);
        }
      }
      saveLibrary(data);
      return existing;
    }
    const newPl: LocalPlaylist = {
      id: plId,
      name: name.trim() || 'Imported Playlist',
      created_at: Date.now(),
      tracks
    };
    data.playlists.push(newPl);
    saveLibrary(data);
    return newPl;
  },
  mergeCloudSync(payload: {
    history?: TrackInfo[];
    liked_tracks?: TrackInfo[];
    playlists?: LocalPlaylist[];
    saved_albums?: AlbumInfo[];
    saved_artists?: ArtistInfo[];
  }) {
    const data = loadLibrary();
    if (payload.history && payload.history.length > 0) {
      const existingIds = new Set(data.recently_played.map(t => t.id));
      for (const t of payload.history) {
        if (t?.id && !existingIds.has(t.id)) {
          data.recently_played.push(t);
          existingIds.add(t.id);
        }
      }
      data.recently_played = data.recently_played.slice(0, 50);
    }
    if (payload.liked_tracks && payload.liked_tracks.length > 0) {
      const existingLiked = new Set(data.liked_tracks.map(t => t.id));
      for (const t of payload.liked_tracks) {
        if (t?.id && !existingLiked.has(t.id)) {
          data.liked_tracks.push(t);
          existingLiked.add(t.id);
        }
      }
      const favPl = data.playlists.find(p => p.id === 'favs');
      if (favPl) {
        favPl.tracks = [...data.liked_tracks];
      }
    }
    if (payload.playlists && payload.playlists.length > 0) {
      for (const cloudPl of payload.playlists) {
        if (!cloudPl?.id || cloudPl.id === 'favs') continue;
        const existing = data.playlists.find(p => p.id === cloudPl.id || p.name === cloudPl.name);
        if (existing) {
          for (const t of cloudPl.tracks || []) {
            if (t?.id && !existing.tracks.some(et => et.id === t.id)) {
              existing.tracks.push(t);
            }
          }
        } else {
          data.playlists.push({
            id: cloudPl.id,
            name: cloudPl.name,
            description: cloudPl.description,
            created_at: cloudPl.created_at || Date.now(),
            tracks: cloudPl.tracks || []
          });
        }
      }
    }
    if (payload.saved_albums && payload.saved_albums.length > 0) {
      if (!Array.isArray(data.saved_albums)) data.saved_albums = [];
      const existingAlbumIds = new Set(data.saved_albums.map(a => a.id));
      for (const a of payload.saved_albums) {
        if (a?.id && !existingAlbumIds.has(a.id)) {
          data.saved_albums.push(a);
          existingAlbumIds.add(a.id);
        }
      }
    }
    if (payload.saved_artists && payload.saved_artists.length > 0) {
      if (!Array.isArray(data.saved_artists)) data.saved_artists = [];
      const existingArtistIds = new Set(data.saved_artists.map(a => a.id));
      for (const a of payload.saved_artists) {
        if (a?.id && !existingArtistIds.has(a.id)) {
          data.saved_artists.push(a);
          existingArtistIds.add(a.id);
        }
      }
    }
    saveLibrary(data);
    return data;
  }
};
