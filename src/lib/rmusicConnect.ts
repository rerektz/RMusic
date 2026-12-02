import type { RealtimeChannel } from '@supabase/supabase-js';
import type { TrackInfo } from '../types';
import { loadString, saveString } from './storage';
import { supabase } from './supabaseClient';

export type ConnectStatus = 'disconnected' | 'connecting' | 'connected' | 'error';

export interface RemotePlaybackState {
  deviceId: string;
  isPlaying: boolean;
  track?: TrackInfo | null;
  positionSecs: number;
  durationSecs: number;
  volume: number;
  sentAt: number;
}

export interface ConnectDevice {
  deviceId: string;
  deviceName: string;
  deviceType: 'desktop' | 'mobile';
  isPlaying: boolean;
  trackId?: string;
  trackTitle?: string;
  trackArtist?: string;
  trackThumb?: string;
  positionSecs?: number;
  durationSecs?: number;
  volume?: number;
  updatedAt: number;
}

export type ConnectCommand =
  | {
      type: 'transfer';
      targetDeviceId: string;
      track: TrackInfo;
      queue?: TrackInfo[];
      queueIndex?: number;
      positionSecs?: number;
      isPlaying?: boolean;
    }
  | {
      type: 'play_track';
      targetDeviceId: string;
      track: TrackInfo;
      queue?: TrackInfo[];
      queueIndex?: number;
    }
  | { type: 'toggle_play'; targetDeviceId: string }
  | { type: 'pause'; targetDeviceId: string }
  | { type: 'next'; targetDeviceId: string }
  | { type: 'prev'; targetDeviceId: string }
  | { type: 'seek'; targetDeviceId: string; seconds: number }
  | { type: 'volume'; targetDeviceId: string; volume: number };

type DiscoveryPayload = {
  type: 'ping' | 'pong';
  from: ConnectDevice;
};

const DEVICE_ID_KEY = 'rmusic_connect_device_id';
const PRESENCE_COOLDOWN_MS = 5000;
const PEER_TTL_MS = 90_000;

let cachedDeviceId: string | null = null;

export function getMyDeviceInfo(): {
  deviceId: string;
  deviceName: string;
  deviceType: 'desktop' | 'mobile';
} {
  let deviceId = cachedDeviceId || loadString(DEVICE_ID_KEY);
  if (!deviceId) {
    deviceId = `dev_${Date.now().toString(36)}_${Math.random().toString(36).slice(2, 7)}`;
    saveString(DEVICE_ID_KEY, deviceId);
  }
  cachedDeviceId = deviceId;

  const ua = typeof navigator !== 'undefined' ? navigator.userAgent : '';
  const isAndroid = /android/i.test(ua);
  const isMobile = isAndroid || /iphone|ipad|mobile/i.test(ua);
  const deviceType: 'desktop' | 'mobile' = isMobile ? 'mobile' : 'desktop';
  const deviceName = isAndroid
    ? 'Android Phone'
    : isMobile
      ? 'Mobile Device'
      : /mac/i.test(ua)
        ? 'Mac Desktop'
        : 'Windows PC';

  return { deviceId, deviceName, deviceType };
}

export function extractDevicesFromPresence(
  state: Record<string, unknown[]>
): ConnectDevice[] {
  const byId = new Map<string, ConnectDevice>();
  for (const entries of Object.values(state || {})) {
    if (!Array.isArray(entries)) continue;
    for (const raw of entries) {
      const d = raw as Partial<ConnectDevice> | null;
      if (!d || typeof d.deviceId !== 'string' || !d.deviceId) continue;
      const existing = byId.get(d.deviceId);
      const updatedAt = typeof d.updatedAt === 'number' ? d.updatedAt : 0;
      if (!existing || updatedAt >= existing.updatedAt) {
        byId.set(d.deviceId, {
          deviceId: d.deviceId,
          deviceName: d.deviceName || 'RMusic Device',
          deviceType: d.deviceType === 'mobile' ? 'mobile' : 'desktop',
          isPlaying: !!d.isPlaying,
          trackId: d.trackId,
          trackTitle: d.trackTitle,
          trackArtist: d.trackArtist,
          trackThumb: d.trackThumb,
          positionSecs: d.positionSecs,
          durationSecs: d.durationSecs,
          volume: d.volume,
          updatedAt,
        });
      }
    }
  }
  return Array.from(byId.values()).sort((a, b) => b.updatedAt - a.updatedAt);
}

let activeChannel: RealtimeChannel | null = null;
let activeUserId: string | null = null;
let activeHandlers: ConnectRealtimeHandlers | null = null;
let currentStatus: ConnectStatus = 'disconnected';
let lastPresenceState: ConnectDevice = {
  ...getMyDeviceInfo(),
  isPlaying: false,
  updatedAt: Date.now(),
};
let presenceTimer: ReturnType<typeof setTimeout> | null = null;
let lastTrackSentAt = 0;
let lastTrackedKey = '';
let lastStateBroadcastAt = 0;

// Merged peers from Presence + Broadcast ping/pong
let presencePeers = new Map<string, ConnectDevice>();
let broadcastPeers = new Map<string, ConnectDevice>();

export interface ConnectRealtimeHandlers {
  onDevicesChange: (devices: ConnectDevice[]) => void;
  onCommand: (cmd: ConnectCommand) => void;
  onRemoteState?: (state: RemotePlaybackState) => void;
  onStatusChange?: (status: ConnectStatus) => void;
}

function setStatus(next: ConnectStatus) {
  if (currentStatus === next) return;
  currentStatus = next;
  activeHandlers?.onStatusChange?.(next);
}

function emitMergedDevices() {
  if (!activeHandlers) return;
  const now = Date.now();
  const merged = new Map<string, ConnectDevice>();

  for (const [id, dev] of broadcastPeers.entries()) {
    if (now - dev.updatedAt <= PEER_TTL_MS) {
      merged.set(id, dev);
    } else {
      broadcastPeers.delete(id);
    }
  }
  for (const [id, dev] of presencePeers.entries()) {
    const prev = merged.get(id);
    if (!prev || dev.updatedAt >= prev.updatedAt) {
      merged.set(id, dev);
    }
  }
  activeHandlers.onDevicesChange(
    Array.from(merged.values()).sort((a, b) => b.updatedAt - a.updatedAt)
  );
}

function sendPresenceNow() {
  if (!activeChannel || currentStatus !== 'connected') return;
  lastTrackSentAt = Date.now();
  lastTrackedKey = `${lastPresenceState.trackId || ''}|${lastPresenceState.isPlaying ? '1' : '0'}`;
  lastPresenceState.updatedAt = lastTrackSentAt;
  void activeChannel.track(lastPresenceState).catch(() => {});
}

export function requestDeviceDiscovery(): void {
  if (!activeChannel || currentStatus !== 'connected') return;
  lastPresenceState = {
    ...lastPresenceState,
    ...getMyDeviceInfo(),
    updatedAt: Date.now(),
  };
  void activeChannel
    .send({
      type: 'broadcast',
      event: 'discovery',
      payload: { type: 'ping', from: lastPresenceState } satisfies DiscoveryPayload,
    })
    .catch(() => {});
}

export function connectRealtime(
  userId: string,
  handlers: ConnectRealtimeHandlers
): void {
  if (!userId) return;
  activeHandlers = handlers;
  if (activeChannel && activeUserId === userId) {
    handlers.onStatusChange?.(currentStatus);
    emitMergedDevices();
    requestDeviceDiscovery();
    return;
  }

  disconnectRealtime();
  activeHandlers = handlers;
  activeUserId = userId;
  const me = getMyDeviceInfo();
  lastPresenceState = {
    ...lastPresenceState,
    ...me,
    updatedAt: Date.now(),
  };
  setStatus('connecting');

  const ch = supabase.channel(`rmusic-connect:${userId}`, {
    config: {
      presence: { key: me.deviceId },
      broadcast: { self: false },
    },
  });

  ch.on('presence', { event: 'sync' }, () => {
    const raw = ch.presenceState() as Record<string, unknown[]>;
    const list = extractDevicesFromPresence(raw);
    presencePeers = new Map(list.map((d) => [d.deviceId, d]));
    emitMergedDevices();
  });

  ch.on('broadcast', { event: 'discovery' }, ({ payload }) => {
    const msg = payload as DiscoveryPayload | undefined;
    if (!msg?.from?.deviceId || msg.from.deviceId === me.deviceId) return;
    broadcastPeers.set(msg.from.deviceId, { ...msg.from, updatedAt: Date.now() });
    emitMergedDevices();
    if (msg.type === 'ping') {
      lastPresenceState = {
        ...lastPresenceState,
        ...me,
        updatedAt: Date.now(),
      };
      void ch
        .send({
          type: 'broadcast',
          event: 'discovery',
          payload: { type: 'pong', from: lastPresenceState } satisfies DiscoveryPayload,
        })
        .catch(() => {});
    }
  });

  ch.on('broadcast', { event: 'cmd' }, ({ payload }) => {
    const cmd = payload as ConnectCommand | undefined;
    if (!cmd || cmd.targetDeviceId !== me.deviceId) return;
    activeHandlers?.onCommand(cmd);
  });

  ch.on('broadcast', { event: 'state' }, ({ payload }) => {
    const st = payload as RemotePlaybackState | undefined;
    if (!st || !st.deviceId || st.deviceId === me.deviceId) return;
    const prev = broadcastPeers.get(st.deviceId);
    if (prev) {
      broadcastPeers.set(st.deviceId, {
        ...prev,
        isPlaying: st.isPlaying,
        trackId: st.track?.id ?? prev.trackId,
        trackTitle: st.track?.title ?? prev.trackTitle,
        trackArtist: st.track?.artist ?? prev.trackArtist,
        trackThumb: st.track?.thumbnail_url ?? prev.trackThumb,
        positionSecs: st.positionSecs,
        durationSecs: st.durationSecs,
        volume: st.volume,
        updatedAt: Date.now(),
      });
      emitMergedDevices();
    }
    activeHandlers?.onRemoteState?.(st);
  });

  ch.subscribe((status) => {
    if (status === 'SUBSCRIBED') {
      setStatus('connected');
      sendPresenceNow();
      requestDeviceDiscovery();
    } else if (status === 'CHANNEL_ERROR' || status === 'TIMED_OUT') {
      setStatus('error');
    } else if (status === 'CLOSED') {
      setStatus('disconnected');
    }
  });

  activeChannel = ch;
}

export function reconnectRealtime(): void {
  const uid = activeUserId;
  const handlers = activeHandlers;
  if (!uid || !handlers) return;
  disconnectRealtime();
  connectRealtime(uid, handlers);
}

export function updateConnectPresence(
  partial: Partial<Omit<ConnectDevice, 'deviceId' | 'deviceName' | 'deviceType'>>
): void {
  const me = getMyDeviceInfo();
  lastPresenceState = {
    ...lastPresenceState,
    ...me,
    ...partial,
    updatedAt: Date.now(),
  };
  if (!activeChannel || currentStatus !== 'connected') return;

  const nextKey = `${lastPresenceState.trackId || ''}|${lastPresenceState.isPlaying ? '1' : '0'}`;
  if (nextKey === lastTrackedKey) {
    // Do NOT call ch.track() for positionSecs ticks — prevents ClientPresenceRateLimitReached.
    return;
  }

  const elapsed = Date.now() - lastTrackSentAt;
  if (elapsed >= PRESENCE_COOLDOWN_MS) {
    if (presenceTimer) {
      clearTimeout(presenceTimer);
      presenceTimer = null;
    }
    sendPresenceNow();
    return;
  }

  if (presenceTimer) return;
  presenceTimer = setTimeout(() => {
    presenceTimer = null;
    sendPresenceNow();
  }, PRESENCE_COOLDOWN_MS - elapsed);
}

export async function sendConnectCommand(cmd: ConnectCommand): Promise<boolean> {
  if (!activeChannel) return false;
  try {
    const res = await activeChannel.send({
      type: 'broadcast',
      event: 'cmd',
      payload: cmd,
    });
    return res === 'ok';
  } catch {
    return false;
  }
}

export function broadcastPlaybackState(
  state: Omit<RemotePlaybackState, 'deviceId' | 'sentAt'>,
  force = false
): void {
  if (!activeChannel || currentStatus !== 'connected') return;
  const now = Date.now();
  if (!force && now - lastStateBroadcastAt < 4000) return;
  lastStateBroadcastAt = now;
  const me = getMyDeviceInfo();
  void activeChannel
    .send({
      type: 'broadcast',
      event: 'state',
      payload: {
        ...state,
        deviceId: me.deviceId,
        sentAt: now,
      } satisfies RemotePlaybackState,
    })
    .catch(() => {});
}

export function disconnectRealtime(): void {
  if (presenceTimer) {
    clearTimeout(presenceTimer);
    presenceTimer = null;
  }
  if (activeChannel) {
    try {
      void supabase.removeChannel(activeChannel);
    } catch {
      // ignore
    }
    activeChannel = null;
  }
  activeUserId = null;
  lastTrackSentAt = 0;
  lastTrackedKey = '';
  lastStateBroadcastAt = 0;
  presencePeers.clear();
  broadcastPeers.clear();
  setStatus('disconnected');
}
