import mqtt, { type MqttClient } from 'mqtt';
import type { TrackInfo } from '../types';
import type { Playlist } from '../library';

export interface LibraryExportData {
  version: number;
  exported_at: number;
  favorite_tracks: TrackInfo[];
  local_playlists: Playlist[];
}

// Reject MQTT payloads larger than 512KB to prevent memory exhaustion.
const MAX_PAYLOAD_BYTES = 512 * 1024;

function validatePayload(raw: unknown): LibraryExportData {
  if (!raw || typeof raw !== 'object') throw new Error('Payload bukan objek');
  const p = raw as Record<string, unknown>;
  if (Array.isArray(p.favorite_tracks) === false) throw new Error('favorite_tracks harus array');
  if (Array.isArray(p.local_playlists) === false) throw new Error('local_playlists harus array');
  // Reasonable cap: 10 000 tracks and 1 000 playlists per sync payload.
  if (p.favorite_tracks.length > 10_000) throw new Error('favorite_tracks melebihi batas (10 000)');
  if (p.local_playlists.length > 1_000) throw new Error('local_playlists melebihi batas (1 000)');
  // Validate version and timestamp are numbers when present (not required but helpful).
  if (p.version !== undefined && typeof p.version !== 'number') throw new Error('version harus number');
  if (p.exported_at !== undefined && typeof p.exported_at !== 'number') throw new Error('exported_at harus number');
  // mergeSyncedData calls name.toLowerCase() and iterates tracks — reject entries that would throw.
  for (const pl of p.local_playlists) {
    if (!pl || typeof pl !== 'object') throw new Error('playlist tidak valid');
    const q = pl as Record<string, unknown>;
    if (typeof q.id !== 'string' || typeof q.name !== 'string') throw new Error('playlist id/name harus string');
    if (q.tracks !== undefined && Array.isArray(q.tracks) === false) throw new Error('playlist tracks harus array');
  }
  return p as unknown as LibraryExportData;
}

// shortcut: MQTT codes are a convenience feature, not a security boundary.
const CODE_CHARS = '23456789ABCDEFGHJKLMNPQRSTUVWXYZ';

function generateCode(): string {
  // 6 chars from 32-char CSPRNG alphabet for library sync convenience codes.
  const buf = new Uint8Array(6);
  crypto.getRandomValues(buf);
  let code = '';
  for (let i = 0; i < 6; i++) {
    code += CODE_CHARS[buf[i] % CODE_CHARS.length];
  }
  return code;
}

export interface HandoffPayload {
  video_id: string;
  position_secs: number;
  title: string;
  sent_at: number;
  sender_id?: string;
}

function validateHandoff(raw: unknown): HandoffPayload | null {
  if (!raw || typeof raw !== 'object') return null;
  const p = raw as Record<string, unknown>;
  if (typeof p.video_id !== 'string' || !p.video_id || p.video_id.length > 64) return null;
  if (typeof p.position_secs !== 'number' || !Number.isFinite(p.position_secs)) return null;
  return {
    video_id: p.video_id,
    position_secs: Math.max(0, Math.min(86400, p.position_secs)),
    title: typeof p.title === 'string' ? p.title.slice(0, 200) : '',
    sent_at: typeof p.sent_at === 'number' && Number.isFinite(p.sent_at) ? p.sent_at : 0,
    sender_id: typeof p.sender_id === 'string' ? p.sender_id.slice(0, 64) : undefined,
  };
}

class DeviceSyncManager {
  private client: MqttClient | null = null;
  private handoffScopeId: string | null = null;
  private readonly selfSenderId: string = (() => {
    const b = new Uint8Array(8);
    if (typeof crypto !== 'undefined' && crypto.getRandomValues) crypto.getRandomValues(b);
    return Array.from(b, (x) => x.toString(16).padStart(2, '0')).join('');
  })();
  private activeHandoffCb: ((payload: HandoffPayload) => void) | null = null;

  public setHandoffScope(userId: string | null): void {
    const next = userId && /^[a-zA-Z0-9-]{8,64}$/.test(userId) ? userId : null;
    if (this.handoffScopeId === next) return;
    this.handoffScopeId = next;
    this.handoffCleanup?.();
    this.handoffCleanup = null;
    if (next && this.activeHandoffCb) {
      this.startHandoffSubscription(next, this.activeHandoffCb);
    }
  }

  private async getClient(): Promise<MqttClient> {
    if (this.client && this.client.connected) return this.client;
    return new Promise((resolve, reject) => {
      let settled = false;
      const c = mqtt.connect('wss://broker.hivemq.com:8884/mqtt', {
        clientId: 'rm_sync_' + generateCode().toLowerCase() + Date.now().toString(36),
        clean: true,
        connectTimeout: 7000,
      });
      const timer = setTimeout(() => {
        if (!settled && !c.connected) {
          settled = true;
          try { c.end(true); } catch {}
          reject(new Error('Koneksi sync broker timeout'));
        }
      }, 8000);
      c.on('connect', () => {
        if (settled) return;
        settled = true;
        clearTimeout(timer);
        this.client = c;
        resolve(c);
      });
      c.on('error', (err) => {
        console.warn('MQTT sync err:', err);
        if (!settled) {
          settled = true;
          clearTimeout(timer);
          try { c.end(true); } catch {}
          reject(new Error('Gagal terhubung ke sync broker'));
        }
      });
    });
  }

  public async startBroadcastingLibrary(
    data: LibraryExportData,
    onProgress: (status: string) => void
  ): Promise<{ code: string; cancel: () => void }> {
    const client = await this.getClient();
    const code = generateCode();
    const topicReq = `rmusic/sync/${code}/req`;
    const topicData = `rmusic/sync/${code}/data`;

    onProgress(`Kode: ${code}. Menunggu perangkat penerima...`);

    const handleMessage = (topic: string) => {
      if (topic === topicReq) {
        onProgress('Perangkat penerima terdeteksi. Mengirim data...');
        client.publish(topicData, JSON.stringify(data), { qos: 1 }, (err) => {
          onProgress(err ? 'Gagal mengirim data ke perangkat.' : 'Data berhasil terkirim ke perangkat!');
        });
      }
    };

    client.on('message', handleMessage);
    await new Promise<void>((res, rej) => {
      client.subscribe(topicReq, { qos: 1 }, (err) => (err ? rej(err) : res()));
    });

    const cancel = () => {
      try {
        client.unsubscribe(topicReq);
        client.removeListener('message', handleMessage);
      } catch {}
    };

    return { code, cancel };
  }

  public async fetchRemoteLibrary(
    code: string,
    onProgress: (status: string) => void
  ): Promise<LibraryExportData> {
    const cleanCode = code.trim();
    if (!cleanCode) throw new Error('Kode sinkronisasi kosong');

    const client = await this.getClient();
    const topicReq = `rmusic/sync/${cleanCode}/req`;
    const topicData = `rmusic/sync/${cleanCode}/data`;

    onProgress('Menghubungkan ke perangkat pengirim...');

    return new Promise((resolve, reject) => {
      let timeout: any;

      const handleData = (topic: string, message: Buffer) => {
        if (topic === topicData) {
          clearTimeout(timeout);
          try {
            if (message.length > MAX_PAYLOAD_BYTES) {
              throw new Error('Payload melebihi batas ukuran');
            }
            const parsed = validatePayload(JSON.parse(message.toString()));
            client.unsubscribe(topicData);
            client.removeListener('message', handleData);
            resolve(parsed);
          } catch (e) {
            client.unsubscribe(topicData);
            client.removeListener('message', handleData);
            reject(e instanceof Error ? e : new Error('Format data tidak valid'));
          }
        }
      };

      client.on('message', handleData);
      client.subscribe(topicData, { qos: 1 }, (err) => {
        if (err) {
          clearTimeout(timeout);
          client.removeListener('message', handleData);
          reject(err);
          return;
        }
        // Send request trigger
        client.publish(topicReq, JSON.stringify({ ping: true, time: Date.now() }), { qos: 1 });
        onProgress(`Meminta data dari pengirim (Kode: ${cleanCode})...`);
      });

      timeout = setTimeout(() => {
        client.unsubscribe(topicData);
        client.removeListener('message', handleData);
        reject(new Error('Tidak ada respon dari perangkat pengirim. Pastikan kode benar dan kedua perangkat online.'));
      }, 15000);
    });
  }
  // Publish a handoff prompt scoped to the signed-in account (no public global broadcast).
  public async sendHandoff(payload: HandoffPayload): Promise<void> {
    if (!this.handoffScopeId) {
      throw new Error('Masuk ke akun RMusic Cloud untuk Handoff antar perangkat.');
    }
    const client = await this.getClient();
    const topic = `${HANDOFF_TOPIC_PREFIX}/${this.handoffScopeId}`;
    const body = JSON.stringify({ ...payload, sender_id: this.selfSenderId });
    await new Promise<void>((res, rej) => {
      client.publish(topic, body, { qos: 1 }, (err) => (err ? rej(err) : res()));
    });
  }

  private startHandoffSubscription(
    scopeId: string,
    onHandoff: (payload: HandoffPayload) => void
  ): void {
    const topic = `${HANDOFF_TOPIC_PREFIX}/${scopeId}`;
    (async () => {
      try {
        const client = await this.getClient();
        if (this.handoffScopeId !== scopeId) return;
        client.subscribe(topic, { qos: 1 });
        const handler = (t: string, message: Buffer) => {
          if (t !== topic) return;
          try {
            if (message.length > 8192) return;
            const payload = validateHandoff(JSON.parse(message.toString()));
            if (!payload || payload.sender_id === this.selfSenderId) return;
            onHandoff(payload);
          } catch {}
        };
        client.on('message', handler);
        this.handoffCleanup = () => {
          try {
            client.unsubscribe(topic);
            client.removeListener('message', handler);
          } catch {}
        };
      } catch {}
    })();
  }

  // Persistent listener for account-scoped incoming handoff prompts (idempotent).
  public listenForHandoff(
    onHandoff: (payload: HandoffPayload) => void
  ): () => void {
    this.activeHandoffCb = onHandoff;
    if (this.handoffScopeId) {
      this.startHandoffSubscription(this.handoffScopeId, onHandoff);
    }
    return () => {
      this.activeHandoffCb = null;
      this.handoffCleanup?.();
      this.handoffCleanup = null;
    };
  }

  private handoffCleanup: (() => void) | null = null;
}

export const HANDOFF_TOPIC_PREFIX = 'rmusic/handoff/v2';

export const deviceSync = new DeviceSyncManager();
