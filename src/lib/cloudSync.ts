import type { AlbumInfo, ArtistInfo, TrackInfo } from '../types';
import { library, type LocalPlaylist } from '../library';
import { loadString, removeKey, saveString } from './storage';
import { emailToUsername, normalizeUsername, supabase, usernameToEmail } from './supabaseClient';

export interface CloudAccountInfo {
  loggedIn: boolean;
  userId: string | null;
  username: string | null;
  lastSyncedAt?: number | null;
}

export interface CloudSyncSummary {
  likedCount: number;
  playlistCount: number;
  historyCount: number;
  userState?: CloudUserStatePayload | null;
}

export interface CloudUserStatePayload {
  settings?: unknown;
  saved_albums?: AlbumInfo[];
  saved_artists?: ArtistInfo[];
  taste_profile?: unknown;
  last_session?: unknown;
}

const DIRTY_KEY = 'rmusic_cloud_dirty';
const LAST_SYNC_KEY = 'rmusic_cloud_last_sync';

let activeSyncPromise: Promise<CloudSyncSummary | null> | null = null;
let userStateTimer: ReturnType<typeof setTimeout> | null = null;
let pendingUserState: CloudUserStatePayload = {};

function markDirty() {
  saveString(DIRTY_KEY, '1');
}

function clearDirty() {
  removeKey(DIRTY_KEY);
  saveString(LAST_SYNC_KEY, String(Date.now()));
}

export function getLastCloudSyncAt(): number | null {
  const raw = loadString(LAST_SYNC_KEY);
  if (!raw) return null;
  const n = Number(raw);
  return Number.isFinite(n) && n > 0 ? n : null;
}

export function translateAuthError(err: unknown): string {
  const msg = err instanceof Error ? err.message : String(err || '');
  const lower = msg.toLowerCase();
  if (lower.includes('invalid login credentials')) {
    return 'Username atau password salah.';
  }
  if (lower.includes('user already registered') || lower.includes('already been registered')) {
    return 'Username sudah terdaftar. Silakan masuk atau pilih username lain.';
  }
  if (lower.includes('email not confirmed')) {
    return 'Akun butuh konfirmasi email. Matikan "Confirm email" di Supabase Dashboard -> Authentication -> Providers -> Email.';
  }
  if (lower.includes('signups not allowed')) {
    return 'Pendaftaran baru dinonaktifkan oleh pemilik server. Hubungi admin untuk dibuatkan akun.';
  }
  if (lower.includes('password should be at least')) {
    return 'Password minimal 6 karakter.';
  }
  if (lower.includes('network') || lower.includes('fetch')) {
    return 'Tidak bisa terhubung ke Supabase. Periksa koneksi internet.';
  }
  return msg || 'Terjadi kesalahan autentikasi.';
}

export async function getCloudAccount(): Promise<CloudAccountInfo> {
  try {
    const { data, error } = await supabase.auth.getSession();
    if (error || !data.session?.user) {
      return { loggedIn: false, userId: null, username: null, lastSyncedAt: getLastCloudSyncAt() };
    }
    const user = data.session.user;
    const username =
      (user.user_metadata?.username as string | undefined) || emailToUsername(user.email);
    return {
      loggedIn: true,
      userId: user.id,
      username: username || 'user',
      lastSyncedAt: getLastCloudSyncAt(),
    };
  } catch {
    return { loggedIn: false, userId: null, username: null, lastSyncedAt: getLastCloudSyncAt() };
  }
}

export async function signInWithUsername(
  username: string,
  password: string
): Promise<CloudAccountInfo> {
  const cleanUser = normalizeUsername(username);
  if (!password || password.length < 6) {
    throw new Error('Password minimal 6 karakter.');
  }
  const { data, error } = await supabase.auth.signInWithPassword({
    email: usernameToEmail(cleanUser),
    password,
  });
  if (error) {
    throw new Error(translateAuthError(error));
  }
  const user = data.user;
  return {
    loggedIn: true,
    userId: user.id,
    username: (user.user_metadata?.username as string | undefined) || cleanUser,
    lastSyncedAt: getLastCloudSyncAt(),
  };
}

export async function signUpWithUsername(
  username: string,
  password: string
): Promise<CloudAccountInfo> {
  const cleanUser = normalizeUsername(username);
  if (!password || password.length < 6) {
    throw new Error('Password minimal 6 karakter.');
  }
  const { data, error } = await supabase.auth.signUp({
    email: usernameToEmail(cleanUser),
    password,
    options: {
      data: { username: cleanUser },
    },
  });
  if (error) {
    throw new Error(translateAuthError(error));
  }
  if (!data.session || !data.user) {
    throw new Error(
      'Akun dibuat tetapi belum aktif. Matikan "Confirm email" di Supabase Dashboard -> Authentication -> Providers -> Email.'
    );
  }
  return {
    loggedIn: true,
    userId: data.user.id,
    username: cleanUser,
    lastSyncedAt: getLastCloudSyncAt(),
  };
}

export async function signOutCloud(): Promise<void> {
  if (userStateTimer) {
    clearTimeout(userStateTimer);
    userStateTimer = null;
  }
  pendingUserState = {};
  removeKey(DIRTY_KEY);
  await supabase.auth.signOut().catch(() => {});
}

export function onCloudAuthChange(cb: (account: CloudAccountInfo) => void): () => void {
  const { data } = supabase.auth.onAuthStateChange((_event, session) => {
    if (!session?.user) {
      cb({ loggedIn: false, userId: null, username: null, lastSyncedAt: getLastCloudSyncAt() });
      return;
    }
    const username =
      (session.user.user_metadata?.username as string | undefined) ||
      emailToUsername(session.user.email);
    cb({
      loggedIn: true,
      userId: session.user.id,
      username: username || 'user',
      lastSyncedAt: getLastCloudSyncAt(),
    });
  });
  return () => data.subscription.unsubscribe();
}

async function getActiveUserId(): Promise<{ userId: string; username: string } | null> {
  const { data } = await supabase.auth.getSession();
  const user = data.session?.user;
  if (!user) return null;
  const username =
    (user.user_metadata?.username as string | undefined) || emailToUsername(user.email);
  return { userId: user.id, username: username || 'user' };
}

/**
 * Full bidirectional merge between local `library` and Supabase tables.
 * Safe to call concurrently — deduplicates via `activeSyncPromise`.
 */
export async function syncCloudLibrary(
  onUserStatePulled?: (state: CloudUserStatePayload) => void
): Promise<CloudSyncSummary | null> {
  if (activeSyncPromise) return activeSyncPromise;

  activeSyncPromise = (async () => {
    const auth = await getActiveUserId();
    if (!auth) return null;

    const [likesRes, playlistsRes, historyRes, stateRes] = await Promise.all([
      supabase
        .from('liked_tracks')
        .select('video_id, track_data, liked_at')
        .eq('user_id', auth.userId)
        .order('liked_at', { ascending: false }),
      supabase
        .from('playlists')
        .select('id, name, description, tracks_data, created_at')
        .eq('user_id', auth.userId)
        .order('updated_at', { ascending: false }),
      supabase
        .from('play_history')
        .select('video_id, track_data, played_at')
        .eq('user_id', auth.userId)
        .order('played_at', { ascending: false })
        .limit(50),
      supabase
        .from('user_state')
        .select('settings, saved_albums, saved_artists, taste_profile, last_session')
        .eq('user_id', auth.userId)
        .maybeSingle(),
    ]);

    if (likesRes.error || playlistsRes.error || historyRes.error || stateRes.error) {
      markDirty();
      throw new Error(
        likesRes.error?.message ||
          playlistsRes.error?.message ||
          historyRes.error?.message ||
          stateRes.error?.message ||
          'Gagal sinkronisasi ke Supabase'
      );
    }

    const cloudLikes = (likesRes.data || [])
      .map((r) => r.track_data as TrackInfo)
      .filter((t) => t && t.id);

    const cloudPlaylists: LocalPlaylist[] = (playlistsRes.data || []).map((p) => ({
      id: p.id,
      name: p.name,
      description: p.description ?? undefined,
      created_at: Number(p.created_at) || Date.now(),
      tracks: Array.isArray(p.tracks_data) ? (p.tracks_data as TrackInfo[]) : [],
    }));

    const cloudHistory = (historyRes.data || [])
      .map((r) => r.track_data as TrackInfo)
      .filter((t) => t && t.id);

    const cloudState = (stateRes.data || null) as CloudUserStatePayload | null;

    const merged = library.mergeCloudSync({
      liked_tracks: cloudLikes,
      playlists: cloudPlaylists,
      history: cloudHistory,
      saved_albums: Array.isArray(cloudState?.saved_albums) ? cloudState.saved_albums : undefined,
      saved_artists: Array.isArray(cloudState?.saved_artists) ? cloudState.saved_artists : undefined,
    });

    if (cloudState && onUserStatePulled) {
      onUserStatePulled(cloudState);
    }

    // Push any local-only records up to Supabase so all devices converge.
    const cloudLikeIds = new Set(cloudLikes.map((t) => t.id));
    const missingLikes = merged.liked_tracks.filter((t) => t.id && !cloudLikeIds.has(t.id));
    if (missingLikes.length > 0) {
      const now = Date.now();
      await supabase.from('liked_tracks').upsert(
        missingLikes.map((t, i) => ({
          user_id: auth.userId,
          video_id: t.id,
          track_data: t,
          liked_at: new Date(now - i * 1000).toISOString(),
        })),
        { onConflict: 'user_id,video_id' }
      );
    }

    const localCustomPlaylists = merged.playlists.filter((p) => p.id !== 'favs');
    const cloudPlMap = new Map(cloudPlaylists.map((p) => [p.id, p]));
    const playlistsToPush = localCustomPlaylists.filter((lp) => {
      const cp = cloudPlMap.get(lp.id);
      if (!cp) return true;
      return lp.tracks.length !== cp.tracks.length || lp.name !== cp.name;
    });
    if (playlistsToPush.length > 0) {
      await supabase.from('playlists').upsert(
        playlistsToPush.map((p) => ({
          user_id: auth.userId,
          id: p.id,
          name: p.name,
          description: p.description ?? null,
          tracks_data: p.tracks,
          created_at: p.created_at || Date.now(),
          updated_at: new Date().toISOString(),
        })),
        { onConflict: 'user_id,id' }
      );
    }

    const cloudHistoryIds = new Set(cloudHistory.map((t) => t.id));
    const missingHistory = merged.recently_played
      .filter((t) => t.id && !cloudHistoryIds.has(t.id))
      .slice(0, 30);
    if (missingHistory.length > 0) {
      const now = Date.now();
      await supabase.from('play_history').upsert(
        missingHistory.map((t, i) => ({
          user_id: auth.userId,
          video_id: t.id,
          track_data: t,
          played_at: new Date(now - i * 1000).toISOString(),
        })),
        { onConflict: 'user_id,video_id' }
      );
    }

    if (!cloudState) {
      await supabase.from('user_state').upsert(
        {
          user_id: auth.userId,
          username: auth.username,
          saved_albums: merged.saved_albums,
          saved_artists: merged.saved_artists,
          updated_at: new Date().toISOString(),
        },
        { onConflict: 'user_id' }
      );
    }

    clearDirty();
    return {
      likedCount: merged.liked_tracks.length,
      playlistCount: localCustomPlaylists.length,
      historyCount: merged.recently_played.length,
      userState: cloudState,
    };
  })().finally(() => {
    activeSyncPromise = null;
  });

  return activeSyncPromise;
}

export function syncLikeToCloud(track: TrackInfo, liked: boolean): void {
  if (!track?.id) return;
  void (async () => {
    const auth = await getActiveUserId();
    if (!auth) return;
    const res = liked
      ? await supabase.from('liked_tracks').upsert(
          {
            user_id: auth.userId,
            video_id: track.id,
            track_data: track,
            liked_at: new Date().toISOString(),
          },
          { onConflict: 'user_id,video_id' }
        )
      : await supabase
          .from('liked_tracks')
          .delete()
          .eq('user_id', auth.userId)
          .eq('video_id', track.id);
    if (res.error) markDirty();
  })().catch(() => markDirty());
}

export function syncPlaylistToCloud(playlist: LocalPlaylist): void {
  if (!playlist?.id || playlist.id === 'favs') return;
  void (async () => {
    const auth = await getActiveUserId();
    if (!auth) return;
    const res = await supabase.from('playlists').upsert(
      {
        user_id: auth.userId,
        id: playlist.id,
        name: playlist.name,
        description: playlist.description ?? null,
        tracks_data: playlist.tracks || [],
        created_at: playlist.created_at || Date.now(),
        updated_at: new Date().toISOString(),
      },
      { onConflict: 'user_id,id' }
    );
    if (res.error) markDirty();
  })().catch(() => markDirty());
}

export function deletePlaylistFromCloud(playlistId: string): void {
  if (!playlistId || playlistId === 'favs') return;
  void (async () => {
    const auth = await getActiveUserId();
    if (!auth) return;
    const res = await supabase
      .from('playlists')
      .delete()
      .eq('user_id', auth.userId)
      .eq('id', playlistId);
    if (res.error) markDirty();
  })().catch(() => markDirty());
}

export function syncHistoryToCloud(track: TrackInfo): void {
  if (!track?.id || track.id.startsWith('local_')) return;
  void (async () => {
    const auth = await getActiveUserId();
    if (!auth) return;
    const res = await supabase.from('play_history').upsert(
      {
        user_id: auth.userId,
        video_id: track.id,
        track_data: track,
        played_at: new Date().toISOString(),
      },
      { onConflict: 'user_id,video_id' }
    );
    if (res.error) markDirty();
  })().catch(() => markDirty());
}

export function syncUserStateToCloud(partial: CloudUserStatePayload): void {
  pendingUserState = { ...pendingUserState, ...partial };
  if (userStateTimer) clearTimeout(userStateTimer);
  userStateTimer = setTimeout(() => {
    const payload = pendingUserState;
    pendingUserState = {};
    userStateTimer = null;
    void (async () => {
      const auth = await getActiveUserId();
      if (!auth) return;
      const res = await supabase.from('user_state').upsert(
        {
          user_id: auth.userId,
          username: auth.username,
          ...payload,
          updated_at: new Date().toISOString(),
        },
        { onConflict: 'user_id' }
      );
      if (res.error) markDirty();
    })().catch(() => markDirty());
  }, 2000);
}

export async function flushCloudSyncIfDirty(): Promise<void> {
  if (loadString(DIRTY_KEY) !== '1') return;
  try {
    await syncCloudLibrary();
  } catch {
    // Keep dirty flag for next online/sync cycle.
  }
}
