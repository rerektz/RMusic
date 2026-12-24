import mqtt, { type MqttClient } from 'mqtt';
import type { TrackInfo } from '../types';

export interface PartySyncPayload {
  type: 'sync' | 'ping' | 'leave' | 'chat';
  roomCode: string;
  senderName: string;
  isHost: boolean;
  track?: TrackInfo;
  isPlaying?: boolean;
  positionSecs?: number;
  timestamp: number;
  message?: string;
}

export type SyncCallback = (payload: PartySyncPayload) => void;

// Reject huge/malformed MQTT frames we do not expect (guard against memory abuse).
const MAX_MSG_BYTES = 64 * 1024;
const VALID_TYPES = new Set(['sync', 'ping', 'leave', 'chat']);

function parsePartyPayload(raw: string): PartySyncPayload | null {
  if (raw.length > MAX_MSG_BYTES) return null;
  let p: unknown;
  try {
    p = JSON.parse(raw);
  } catch {
    return null;
  }
  if (!p || typeof p !== 'object') return null;
  const o = p as Record<string, unknown>;
  if (typeof o.roomCode !== 'string' || typeof o.type !== 'string') return null;
  if (!VALID_TYPES.has(o.type)) return null;
  if (typeof o.senderName !== 'string' || o.senderName.length > 64) return null;
  if (typeof o.timestamp !== 'number' || !Number.isFinite(o.timestamp)) return null;
  if (o.message !== undefined && (typeof o.message !== 'string' || o.message.length > 500)) return null;
  return o as unknown as PartySyncPayload;
}

class ListenTogetherManager {
  private client: MqttClient | null = null;
  private currentRoomCode: string | null = null;
  private isHost: boolean = false;
  private displayName: string = 'User_' + Math.floor(1000 + Math.random() * 9000);
  private listeners: Set<string> = new Set();
  private callbacks: Set<SyncCallback> = new Set();
  private pingInterval: any = null;
  private lastSeen: Map<string, number> = new Map();

  public get roomCode(): string | null {
    return this.currentRoomCode;
  }

  public get isConnected(): boolean {
    return !!this.client?.connected && !!this.currentRoomCode;
  }

  public get hostStatus(): boolean {
    return this.isHost;
  }

  public get memberCount(): number {
    return Math.max(1, this.listeners.size + (this.isHost ? 1 : 0));
  }

  public subscribe(cb: SyncCallback) {
    this.callbacks.add(cb);
    return () => this.callbacks.delete(cb);
  }

  private emit(payload: PartySyncPayload) {
    this.callbacks.forEach((cb) => {
      try {
        cb(payload);
      } catch (e) {
        console.error('ListenTogether callback error:', e);
      }
    });
  }

  public async connect(): Promise<MqttClient> {
    if (this.client && this.client.connected) return this.client;

    return new Promise((resolve, reject) => {
      let settled = false;
      const client = mqtt.connect('wss://broker.hivemq.com:8884/mqtt', {
        clientId: 'rmusic_' + Math.random().toString(36).substring(2, 10) + Date.now().toString(36),
        clean: true,
        connectTimeout: 7000,
      });
      const timer = setTimeout(() => {
        if (!settled && !client.connected) {
          settled = true;
          try { client.end(true); } catch {}
          reject(new Error('Connection timed out'));
        }
      }, 8000);

      client.on('connect', () => {
        if (settled) return;
        settled = true;
        clearTimeout(timer);
        this.client = client;
        resolve(client);
      });

      client.on('error', (err) => {
        console.warn('MQTT connection warning:', err);
        if (!settled) {
          settled = true;
          clearTimeout(timer);
          try { client.end(true); } catch {}
          reject(new Error('Connection failed'));
        }
      });

      client.on('message', (topic, message) => {
        try {
          const payload = parsePartyPayload(message.toString());
          if (!payload || payload.roomCode !== this.currentRoomCode) return;
          // Drop spoofed non-host sync frames and never let remote frames override the host.
          if (payload.type === 'sync' && (!payload.isHost || this.isHost)) return;

          if (payload.type === 'ping' && payload.senderName) {
            // Reap members whose ping stopped (app closed without `leave`).
            const now = Date.now();
            this.lastSeen.set(payload.senderName, now);
            this.listeners.add(payload.senderName);
            for (const name of [...this.listeners]) {
              if (now - (this.lastSeen.get(name) ?? 0) > 35000) {
                this.listeners.delete(name);
                this.lastSeen.delete(name);
              }
            }
          } else if (payload.type === 'leave' && payload.senderName) {
            this.listeners.delete(payload.senderName);
          }

          this.emit(payload);
        } catch {}
      });
    });
  }

  public async hostRoom(name?: string): Promise<string> {
    await this.connect();
    if (name) this.displayName = name;

    // Room codes are a convenience, not a security boundary — 6 chars from a 32-char
    // alphabet makes casual guessing impractical without adding backend infrastructure.
    const chars = '23456789ABCDEFGHJKLMNPQRSTUVWXYZ';
    const buf = new Uint8Array(6);
    crypto.getRandomValues(buf);
    let code = 'RM-';
    for (let i = 0; i < 6; i++) {
      code += chars.charAt(buf[i] % chars.length);
    }

    this.currentRoomCode = code;
    this.isHost = true;
    this.listeners.clear();

    const topic = `rmusic/party/${code}`;
    await new Promise<void>((resolve, reject) => {
      this.client?.subscribe(topic, { qos: 0 }, (err) => {
        if (err) reject(err);
        else resolve();
      });
    });

    // Start periodic heartbeat
    clearInterval(this.pingInterval);
    this.pingInterval = setInterval(() => {
      this.publish({
        type: 'ping',
        roomCode: code,
        senderName: this.displayName,
        isHost: true,
        timestamp: Date.now(),
      });
    }, 10000);

    return code;
  }

  public async joinRoom(code: string, name?: string): Promise<void> {
    const cleanCode = code.trim().toUpperCase();
    if (!cleanCode) throw new Error('Kode room tidak valid');

    await this.connect();
    if (name) this.displayName = name;

    this.currentRoomCode = cleanCode;
    this.isHost = false;
    this.listeners.clear();

    const topic = `rmusic/party/${cleanCode}`;
    await new Promise<void>((resolve, reject) => {
      this.client?.subscribe(topic, { qos: 0 }, (err) => {
        if (err) reject(err);
        else resolve();
      });
    });

    // Announce join
    this.publish({
      type: 'ping',
      roomCode: cleanCode,
      senderName: this.displayName,
      isHost: false,
      timestamp: Date.now(),
    });
  }

  public publishSync(track: TrackInfo | undefined, isPlaying: boolean, positionSecs: number) {
    if (!this.currentRoomCode || !this.client?.connected || !this.isHost) return;

    this.publish({
      type: 'sync',
      roomCode: this.currentRoomCode,
      senderName: this.displayName,
      isHost: true,
      track,
      isPlaying,
      positionSecs,
      timestamp: Date.now(),
    });
  }

  public leaveRoom() {
    if (this.currentRoomCode && this.client?.connected) {
      this.publish({
        type: 'leave',
        roomCode: this.currentRoomCode,
        senderName: this.displayName,
        isHost: this.isHost,
        timestamp: Date.now(),
      });
      const topic = `rmusic/party/${this.currentRoomCode}`;
      try {
        this.client.unsubscribe(topic);
      } catch {}
    }
    clearInterval(this.pingInterval);
    this.currentRoomCode = null;
    this.isHost = false;
    this.listeners.clear();
    this.lastSeen.clear();
  }

  private publish(payload: PartySyncPayload) {
    if (!this.client?.connected || !this.currentRoomCode) return;
    const topic = `rmusic/party/${this.currentRoomCode}`;
    this.client.publish(topic, JSON.stringify(payload), { qos: 0 });
  }
}

export const listenTogether = new ListenTogetherManager();
