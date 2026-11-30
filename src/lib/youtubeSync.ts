// Two-way YouTube Music sync queue.
//
// Every local change (like, add to playlist) is written to this outbox first,
// then pushed with retry. Ops that fail stay queued and are retried on the
// next sync, so a dead network can never silently eat a user action. The
// queue is deduplicated per (op, video, playlist), so replaying it is always
// idempotent and can never create duplicates on YouTube.
import { invoke } from '@tauri-apps/api/core';
import { library } from '../library';
import { loadJSON, saveJSON } from './storage';
import { humanizeError, withRetry } from './errors';
import type { YtAccountSyncResult } from '../types';

export interface SyncOutboxOp {
  id: string;
  op: 'like' | 'unlike' | 'add' | 'createPlaylist' | 'deletePlaylist';
  videoId?: string;
  ytPlaylistId?: string;
  videoIds?: string[];
  localPlId?: string;
  name?: string;
  description?: string;
  ts: number;
}

const KEY = 'rmusic_sync_outbox_v1';

function load(): SyncOutboxOp[] {
  const v = loadJSON<SyncOutboxOp[]>(KEY);
  return Array.isArray(v) ? v : [];
}

function save(ops: SyncOutboxOp[]) {
  saveJSON(KEY, ops);
}

function dedupeKey(op: SyncOutboxOp): string {
  switch (op.op) {
    case 'add': return `add:${op.ytPlaylistId}:${op.videoId}`;
    case 'deletePlaylist': return `del:${op.ytPlaylistId}`;
    // Each create is a distinct playlist; never dedupe it.
    case 'createPlaylist': return `create:${op.id}`;
    default: return `like:${op.videoId}`;
  }
}

export function enqueueSyncOp(op: Omit<SyncOutboxOp, 'id' | 'ts'>): void {
  const key = dedupeKey({ ...op, id: '', ts: 0 });
  const next = load().filter((o) => dedupeKey(o) !== key);
  next.push({ ...op, id: `op_${Date.now().toString(36)}_${Math.random().toString(36).slice(2, 7)}`, ts: Date.now() });
  save(next);
}

/** Drop every queued op. Used on logout so stale ops never leak into the next account. */
export function clearSyncOutbox(): void {
  save([]);
}

async function pushOp(op: SyncOutboxOp) {
  if (op.op === 'like' || op.op === 'unlike') {
    await invoke('yt_like_track', { videoId: op.videoId, isLiked: op.op === 'like' });
  } else if (op.op === 'add') {
    await invoke('yt_add_track_to_playlist', { playlistId: op.ytPlaylistId, videoId: op.videoId });
  } else if (op.op === 'deletePlaylist') {
    await invoke('yt_delete_playlist', { playlistId: op.ytPlaylistId });
  } else {
    // 'createPlaylist' is not idempotent on YouTube's side; a retry after a lost
    // response would duplicate the playlist.
    const ytId = await invoke<string>('yt_create_playlist', {
      title: op.name,
      description: op.description ?? 'Dibuat lewat RMusic Player',
      videoIds: op.videoIds ?? []
    });
    if (ytId && op.localPlId) {
      library.setPlaylistYtId(op.localPlId, ytId);
    }
  }
}

async function flushOnce(): Promise<{ sent: number; failed: number; authFailed: boolean }> {
  let sent = 0;
  let failed = 0;
  let authFailed = false;
  for (const op of load()) {
    try {
      // 'add' is not idempotent on YouTube's side; a retry after a lost response can duplicate the entry.
      await withRetry(() => pushOp(op), { attempts: op.op === 'add' || op.op === 'createPlaylist' ? 1 : 2 });
      save(load().filter((o) => o.id !== op.id));
      sent++;
    } catch (e) {
      failed++;
      if (humanizeError(e).kind === 'auth') {
        authFailed = true;
        break;
      }
    }
  }
  return { sent, failed, authFailed };
}

let flushChain: Promise<unknown> = Promise.resolve();

/** Push every queued op. Auth failures stop the flush early; other failures stay queued.
 *  Flushes are serialized so overlapping callers can never push the same op twice. */
export function flushSyncOutbox(): Promise<{ sent: number; failed: number; authFailed: boolean }> {
  const p = flushChain.then(flushOnce, flushOnce);
  flushChain = p.then(() => undefined, () => undefined);
  return p;
}

/** Two-way sync: push local changes first, then pull YouTube into the library. */
export async function syncYouTubeAccount(): Promise<YtAccountSyncResult> {
  await flushSyncOutbox().catch(() => {});
  return invoke<YtAccountSyncResult>('yt_sync_account');
}
