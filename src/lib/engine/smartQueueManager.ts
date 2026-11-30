import type { TrackInfo } from '../../types';
import { tasteProfile, normalizeTitle, normalizeArtist } from './tasteProfile';

interface SessionTrackLog {
  id: string;
  normalizedTitle: string;
  normalizedArtist: string;
  playedAt: number;
}

export class SmartQueueManager {
  private sessionHistory: SessionTrackLog[] = [];
  private completedTracksSession: TrackInfo[] = [];

  public logTrackPlayed(track: TrackInfo): void {
    if (!track || !track.id) return;
    this.sessionHistory.push({
      id: track.id,
      normalizedTitle: normalizeTitle(track.title),
      normalizedArtist: normalizeArtist(track.artist).toLowerCase(),
      playedAt: Date.now()
    });
    // Keep last 100 entries
    if (this.sessionHistory.length > 100) {
      this.sessionHistory.shift();
    }
  }

  public logTrackCompleted(track: TrackInfo): void {
    if (!track || !track.id) return;
    this.completedTracksSession.push(track);
    if (this.completedTracksSession.length > 20) {
      this.completedTracksSession.shift();
    }
  }

  public getSessionPlayedIds(): Set<string> {
    return new Set(this.sessionHistory.map(s => s.id));
  }

  /**
   * Checks if two songs are essentially identical (e.g. Official Video vs Audio vs Lyric Video)
   */
  public isSameSong(a: TrackInfo, b: TrackInfo): boolean {
    if (a.id === b.id) return true;
    const aNormTitle = normalizeTitle(a.title);
    const bNormTitle = normalizeTitle(b.title);
    const aNormArtist = normalizeArtist(a.artist).toLowerCase();
    const bNormArtist = normalizeArtist(b.artist).toLowerCase();

    if (aNormTitle && aNormTitle === bNormTitle) {
      // If titles match and artists overlap or match
      if (aNormArtist === bNormArtist || aNormArtist.includes(bNormArtist) || bNormArtist.includes(aNormArtist)) {
        return true;
      }
    }
    return false;
  }

  /**
   * Filter and rank recommendation candidates according to Spotify-grade deduplication,
   * recency, skip penalties, and duration constraints.
   */
  public filterAndDeduplicate(
    candidates: TrackInfo[],
    existingQueue: TrackInfo[]
  ): TrackInfo[] {
    const twoHoursAgo = Date.now() - 2 * 60 * 60 * 1000;
    const recentPlayed = this.sessionHistory.filter(s => s.playedAt >= twoHoursAgo);

    const result: TrackInfo[] = [];

    for (const cand of candidates) {
      if (!cand || !cand.id) continue;

      // 1. Never queue buried or repeatedly skipped tracks
      if (tasteProfile.isBuried(cand.id)) continue;

      // 2. Reject 1-hour+ (3600s) full-album mixes or compilations unless requested
      if (cand.duration_secs && cand.duration_secs > 3600) continue;

      // 3. Reject if already present in upcoming existing queue
      if (existingQueue.some(q => this.isSameSong(q, cand))) continue;

      // 4. Reject if already in our current filtered results
      if (result.some(r => this.isSameSong(r, cand))) continue;

      // 5. Reject if played in the last 2 hours in this session
      const candNormTitle = normalizeTitle(cand.title);
      const candNormArtist = normalizeArtist(cand.artist).toLowerCase();
      const playedRecently = recentPlayed.some(p =>
        p.id === cand.id || (p.normalizedTitle === candNormTitle && p.normalizedArtist === candNormArtist)
      );
      if (playedRecently) continue;

      result.push(cand);
    }

    return result;
  }

  /**
   * Multi-Seed Blending: Fetches next radio queue using the last 2 completed songs
   * to keep autoplay fresh and representative of the user's ongoing listening journey.
   */
  public async getNextMultiSeedRadio(
    invokeFn: <T>(cmd: string, args?: any) => Promise<T>,
    currentTrack: TrackInfo,
    currentQueue: TrackInfo[]
  ): Promise<TrackInfo[]> {
    const seeds: TrackInfo[] = [];

    // Seed 1: Current track
    if (currentTrack) seeds.push(currentTrack);

    // Seed 2: Last completed track in session (different from current)
    for (let i = this.completedTracksSession.length - 1; i >= 0; i--) {
      const prev = this.completedTracksSession[i];
      if (prev.id !== currentTrack.id && !seeds.some(s => s.id === prev.id)) {
        seeds.push(prev);
        break;
      }
    }

    const fetchedPool: TrackInfo[] = [];

    for (const seed of seeds) {
      try {
        const radio = await invokeFn<TrackInfo[]>('fetch_radio', { videoId: seed.id });
        if (Array.isArray(radio)) {
          fetchedPool.push(...radio);
        }
      } catch {
        // continue
      }
    }

    // High-resilience fallback: if radio was empty, query artist tracks
    if (fetchedPool.length === 0 && currentTrack) {
      try {
        const searchFallback = await invokeFn<TrackInfo[]>('search_tracks', { query: currentTrack.artist || currentTrack.title });
        if (Array.isArray(searchFallback)) {
          fetchedPool.push(...searchFallback.filter(t => t.id !== currentTrack.id));
        }
      } catch {}
    }

    // Filter, deduplicate, and score
    let cleanList = this.filterAndDeduplicate(fetchedPool, currentQueue);
    if (cleanList.length === 0 && fetchedPool.length > 0) {
      cleanList = fetchedPool.filter(f => !currentQueue.some(q => q.id === f.id));
    }

    // Sort by affinity score + novelty
    cleanList.sort((a, b) => {
      const scoreA = tasteProfile.getAffinityScoreForTrack(a);
      const scoreB = tasteProfile.getAffinityScoreForTrack(b);
      return scoreB - scoreA;
    });

    return cleanList.slice(0, 15);
  }

  /**
   * Enhanced AI Shuffle: Injects 1 recommended similar song every 3 playlist tracks.
   */
  public async applyEnhancedAiShuffle(
    invokeFn: <T>(cmd: string, args?: any) => Promise<T>,
    baseShuffledTracks: TrackInfo[]
  ): Promise<TrackInfo[]> {
    if (baseShuffledTracks.length < 3) return baseShuffledTracks;

    // Pick top seed track from base tracks to get smart recommendations
    const seed = baseShuffledTracks[0];
    let recommendations: TrackInfo[] = [];

    try {
      const radio = await invokeFn<TrackInfo[]>('fetch_radio', { videoId: seed.id });
      if (Array.isArray(radio)) {
        recommendations = this.filterAndDeduplicate(radio, baseShuffledTracks);
      }
    } catch {
      return baseShuffledTracks;
    }

    if (recommendations.length === 0) {
      return baseShuffledTracks;
    }

    const result: TrackInfo[] = [];
    let recIdx = 0;

    for (let i = 0; i < baseShuffledTracks.length; i++) {
      result.push(baseShuffledTracks[i]);
      // Every 3 tracks, inject 1 recommendation
      if ((i + 1) % 3 === 0 && recIdx < recommendations.length) {
        result.push(recommendations[recIdx++]);
      }
    }

    return result;
  }
}

export const smartQueueManager = new SmartQueueManager();
