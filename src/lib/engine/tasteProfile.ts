import type { TrackInfo } from '../../types';
import { loadJSON, saveJSON } from '../storage';

export type TimeOfDayBucket = 'morning' | 'afternoon' | 'evening' | 'lateNight';

export interface TrackAffinity {
  videoId: string;
  title: string;
  artist: string;
  thumbnail_url?: string;
  duration_secs?: number;
  normalizedTitle: string;
  normalizedArtist: string;
  score: number;
  lastPlayed: number;
  playCount: number;
  skipCount: number;
  consecutiveSkips: number;
  completionCount: number;
  buriedUntil?: number;
  liked: boolean;
  downloaded: boolean;
  timeBuckets: Record<TimeOfDayBucket, number>;
}

export interface ArtistAffinity {
  artistName: string;
  normalizedName: string;
  score: number;
  lastPlayed: number;
  playCount: number;
  skipCount: number;
  completionCount: number;
}

export interface TasteProfileStore {
  tracks: Record<string, TrackAffinity>;
  artists: Record<string, ArtistAffinity>;
  version: number;
}

const STORAGE_KEY = 'rmusic_taste_profile';
const CURRENT_VERSION = 1;

export function normalizeArtist(name?: string | null): string {
  if (!name) return 'Unknown Artist';
  return name
    .replace(/\s*-\s*Topic$/i, '')
    .replace(/\s*(Official\s*Artist\s*Channel|Official|VEVO|Records|Music)$/i, '')
    .trim() || 'Unknown Artist';
}

export function normalizeTitle(title?: string | null): string {
  if (!title) return '';
  return title
    .replace(/\s*[\(\[](Official\s*(Music\s*Video|Audio|Video|Lyric\s*Video|MV|HD|4K|Visualizer|Teaser))\s*[\)\]]/gi, '')
    .replace(/\s*[\(\[](Lyrics?|Audio|Remastered|Live|Full\s*Version)\s*[\)\]]/gi, '')
    .replace(/["'’]/g, '')
    .replace(/\s+/g, ' ')
    .trim()
    .toLowerCase();
}

// Shared by queue dedup and home curation: "Official Video" vs "Audio" uploads of
// the same song must collapse, but placeholder/unknown artists must never match.
export function sameNormalizedArtist(aNorm: string, bNorm: string): boolean {
  if (!aNorm || !bNorm) return false;
  if (aNorm === 'unknown artist' || bNorm === 'unknown artist') return false;
  return aNorm === bNorm || aNorm.includes(bNorm) || bNorm.includes(aNorm);
}

export function isSameSong(
  a: Pick<TrackInfo, 'id' | 'title' | 'artist'>,
  b: Pick<TrackInfo, 'id' | 'title' | 'artist'>
): boolean {
  if (a.id && a.id === b.id) return true;
  const aTitle = normalizeTitle(a.title);
  const bTitle = normalizeTitle(b.title);
  if (!aTitle || aTitle !== bTitle) return false;
  return sameNormalizedArtist(
    normalizeArtist(a.artist).toLowerCase(),
    normalizeArtist(b.artist).toLowerCase()
  );
}

export function getTimeOfDayBucket(date: Date = new Date()): TimeOfDayBucket {
  const hour = date.getHours();
  if (hour >= 5 && hour < 12) return 'morning';
  if (hour >= 12 && hour < 17) return 'afternoon';
  if (hour >= 17 && hour < 22) return 'evening';
  return 'lateNight';
}

export class TasteProfileManager {
  private data: TasteProfileStore;

  constructor() {
    this.data = this.load();
  }

  private load(): TasteProfileStore {
    const parsed = loadJSON<TasteProfileStore>(STORAGE_KEY);
    if (parsed && typeof parsed.tracks === 'object' && typeof parsed.artists === 'object') {
      // Drop stale entries (90 days) so the profile does not grow forever.
      const cutoff = Date.now() - 90 * 24 * 60 * 60 * 1000;
      for (const id of Object.keys(parsed.tracks)) {
        if ((parsed.tracks[id]?.lastPlayed ?? 0) < cutoff) delete parsed.tracks[id];
      }
      for (const id of Object.keys(parsed.artists)) {
        if ((parsed.artists[id]?.lastPlayed ?? 0) < cutoff) delete parsed.artists[id];
      }
      parsed.version = CURRENT_VERSION;
      return parsed;
    }
    return {
      tracks: {},
      artists: {},
      version: CURRENT_VERSION
    };
  }

  private save(): void {
    saveJSON(STORAGE_KEY, this.data);
  }

  public getDecayedScore(score: number, lastPlayedEpochMs: number): number {
    const daysSince = Math.max(0, (Date.now() - lastPlayedEpochMs) / (1000 * 60 * 60 * 24));
    return score * Math.pow(0.95, daysSince);
  }

  public recordPlayStart(track: TrackInfo): void {
    this.recordTrackEvent(track, 'play_start');
  }

  public recordTrackEvent(
    track: TrackInfo,
    eventType: 'play_start' | 'skip_fast' | 'partial' | 'valid_stream' | 'completion' | 'loop' | 'explicit_like' | 'explicit_download' | 'explicit_playlist',
    playedSeconds: number = 0,
    durationSeconds: number = 0
  ): void {
    if (!track || !track.id) return;
    const now = Date.now();
    const timeBucket = getTimeOfDayBucket();
    const cleanArt = normalizeArtist(track.artist);
    const cleanTit = normalizeTitle(track.title);

    let t = this.data.tracks[track.id];
    if (!t) {
      t = {
        videoId: track.id,
        title: track.title,
        artist: track.artist,
        thumbnail_url: track.thumbnail_url,
        duration_secs: track.duration_secs,
        normalizedTitle: cleanTit,
        normalizedArtist: cleanArt.toLowerCase(),
        score: 0,
        lastPlayed: now,
        playCount: 0,
        skipCount: 0,
        consecutiveSkips: 0,
        completionCount: 0,
        liked: false,
        downloaded: false,
        timeBuckets: { morning: 0, afternoon: 0, evening: 0, lateNight: 0 }
      };
      this.data.tracks[track.id] = t;
    } else {
      if (track.title && !t.title) t.title = track.title;
      if (track.artist && !t.artist) t.artist = track.artist;
      if (track.thumbnail_url) t.thumbnail_url = track.thumbnail_url;
      if (track.duration_secs && track.duration_secs > 0) t.duration_secs = track.duration_secs;
    }

    let a = this.data.artists[cleanArt.toLowerCase()];
    if (!a) {
      a = {
        artistName: cleanArt,
        normalizedName: cleanArt.toLowerCase(),
        score: 0,
        lastPlayed: now,
        playCount: 0,
        skipCount: 0,
        completionCount: 0
      };
      this.data.artists[cleanArt.toLowerCase()] = a;
    }

    t.lastPlayed = now;
    a.lastPlayed = now;
    let listened = false;

    switch (eventType) {
      case 'play_start':
        t.score += 1;
        a.score += 1;
        t.playCount++;
        a.playCount++;
        t.consecutiveSkips = 0;
        if (t.buriedUntil && t.buriedUntil > now) {
          t.buriedUntil = undefined;
        }
        break;

      case 'skip_fast':
        t.score = Math.max(-20, t.score - 3);
        a.score = Math.max(-20, a.score - 3);
        t.skipCount++;
        t.consecutiveSkips++;
        a.skipCount++;
        // 3 consecutive fast skips = bury for 7 days
        if (t.consecutiveSkips >= 3) {
          t.buriedUntil = now + 7 * 24 * 60 * 60 * 1000;
        }
        break;

      case 'partial':
        // 15s to 30s: neutral curiosity
        t.consecutiveSkips = 0;
        break;

      case 'valid_stream':
        listened = true;
        t.score += 2;
        a.score += 2;
        if (t.playCount === 0) {
          t.playCount++;
          a.playCount++;
        }
        t.consecutiveSkips = 0;
        if (t.buriedUntil && t.buriedUntil > now) {
          t.buriedUntil = undefined;
        }
        break;

      case 'completion':
        listened = true;
        t.score += 4;
        a.score += 4;
        t.completionCount++;
        a.completionCount++;
        if (t.playCount < t.completionCount) {
          t.playCount++;
          a.playCount++;
        }
        t.consecutiveSkips = 0;
        if (t.buriedUntil && t.buriedUntil > now) {
          t.buriedUntil = undefined;
        }
        break;

      case 'loop':
        listened = true;
        t.score += 6;
        a.score += 6;
        t.playCount++;
        a.playCount++;
        t.consecutiveSkips = 0;
        break;

      case 'explicit_like':
        t.score += 10;
        a.score += 10;
        t.liked = true;
        t.consecutiveSkips = 0;
        break;

      case 'explicit_download':
        t.score += 10;
        a.score += 10;
        t.downloaded = true;
        t.consecutiveSkips = 0;
        break;

      case 'explicit_playlist':
        t.score += 10;
        a.score += 10;
        t.consecutiveSkips = 0;
        break;
    }

    // Only engaged listening feeds the time-of-day profile; skips used to count too
    // and seeded the contextual shelf with artists the user rejected.
    if (listened) {
      t.timeBuckets = t.timeBuckets || { morning: 0, afternoon: 0, evening: 0, lateNight: 0 };
      t.timeBuckets[timeBucket] = (t.timeBuckets[timeBucket] || 0) + 1;
    }

    // Bound scores so endless repeat-loops cannot dominate affinity forever.
    t.score = Math.max(-20, Math.min(120, t.score));
    a.score = Math.max(-20, Math.min(120, a.score));

    this.save();
  }

  public isBuried(videoId: string): boolean {
    const t = this.data.tracks[videoId];
    if (!t) return false;
    // Once a bury window was set, its expiry must actually lift the bury;
    // consecutiveSkips alone kept the track buried forever.
    if (t.buriedUntil) return t.buriedUntil > Date.now();
    return t.consecutiveSkips >= 3;
  }

  public getTrackAffinity(videoId: string): TrackAffinity | undefined {
    return this.data.tracks[videoId];
  }

  public getArtistAffinity(artistName?: string | null): ArtistAffinity | undefined {
    if (!artistName) return undefined;
    const key = normalizeArtist(artistName).toLowerCase();
    return this.data.artists[key];
  }

  public getTopArtists(limit: number = 10): ArtistAffinity[] {
    const list = Object.values(this.data.artists);
    return list
      .map(a => ({
        ...a,
        score: this.getDecayedScore(a.score, a.lastPlayed)
      }))
      .filter(a => a.score > 0)
      .sort((a, b) => b.score - a.score)
      .slice(0, limit);
  }

  public getOnRepeatTracks(limit: number = 20): TrackAffinity[] {
    const list = Object.values(this.data.tracks);
    return list
      .filter(t => (t.playCount >= 2 || t.completionCount >= 2) && !this.isBuried(t.videoId))
      .sort((a, b) => (b.playCount + b.completionCount * 2) - (a.playCount + a.completionCount * 2))
      .slice(0, limit);
  }

  public getAllTimeTopTracks(limit: number = 20): TrackAffinity[] {
    return Object.values(this.data.tracks)
      .filter(t => t.playCount >= 1 && !this.isBuried(t.videoId))
      .sort((a, b) => (b.playCount - a.playCount) || (b.score - a.score))
      .slice(0, limit);
  }

  public getTotalPlayCount(): number {
    let total = 0;
    for (const t of Object.values(this.data.tracks)) {
      total += t.playCount || 0;
    }
    return total;
  }

  public getTopTracks(limit: number = 20): TrackAffinity[] {
    const list = Object.values(this.data.tracks);
    return list
      .filter(t => !this.isBuried(t.videoId))
      .map(t => ({
        ...t,
        score: this.getDecayedScore(t.score, t.lastPlayed)
      }))
      .sort((a, b) => b.score - a.score)
      .slice(0, limit);
  }

  public getCompletedTracksInLast24h(): TrackAffinity[] {
    const dayAgo = Date.now() - 24 * 60 * 60 * 1000;
    return Object.values(this.data.tracks)
      .filter(t => t.completionCount > 0 && t.lastPlayed >= dayAgo && !this.isBuried(t.videoId))
      .sort((a, b) => b.lastPlayed - a.lastPlayed);
  }

  public getTimeOfDayPreferences(): { topArtists: string[]; bucket: TimeOfDayBucket } {
    const bucket = getTimeOfDayBucket();
    const artistScores: Record<string, number> = {};

    for (const t of Object.values(this.data.tracks)) {
      if (this.isBuried(t.videoId)) continue;
      const bucketCount = t.timeBuckets?.[bucket] || 0;
      if (bucketCount > 0) {
        const name = normalizeArtist(t.artist);
        if (name === 'Unknown Artist') continue;
        artistScores[name] = (artistScores[name] || 0) + bucketCount;
      }
    }

    const sortedArtists = Object.entries(artistScores)
      .sort(([, a], [, b]) => b - a)
      .map(([art]) => art);

    return { topArtists: sortedArtists.slice(0, 5), bucket };
  }

  public getAffinityScoreForTrack(track: TrackInfo): number {
    if (!track) return 0;
    const t = this.getTrackAffinity(track.id);
    let score = t ? this.getDecayedScore(t.score, t.lastPlayed) : 0;
    const a = this.getArtistAffinity(track.artist);
    if (a) {
      score += this.getDecayedScore(a.score, a.lastPlayed) * 0.5;
    }
    return score;
  }
}

export const tasteProfile = new TasteProfileManager();
