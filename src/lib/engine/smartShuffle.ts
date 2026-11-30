import type { TrackInfo } from '../../types';
import { normalizeArtist } from './tasteProfile';
import { shuffleFisherYates } from '../../utils/shuffle';

/**
 * Spotify-grade anti-clumping shuffle algorithm.
 * Guarantees that tracks by the same artist are distributed evenly across the queue
 * with controlled random jitter, avoiding back-to-back duplicate artist playback.
 */
export function smartSpotifyShuffle(
  tracks: TrackInfo[],
  playedIdsInSession: Set<string> = new Set()
): TrackInfo[] {
  if (tracks.length <= 2) {
    return [...tracks];
  }

  // 1. Group tracks by normalized artist name
  const artistMap = new Map<string, TrackInfo[]>();
  for (const t of tracks) {
    const key = normalizeArtist(t.artist).toLowerCase();
    if (!artistMap.has(key)) {
      artistMap.set(key, []);
    }
    artistMap.get(key)!.push(t);
  }

  // If entire playlist is from single artist, perform fresh-biased random shuffle
  if (artistMap.size <= 1) {
    const unplayed = tracks.filter(t => !playedIdsInSession.has(t.id));
    const played = tracks.filter(t => playedIdsInSession.has(t.id));
    return [...shuffleFisherYates(unplayed), ...shuffleFisherYates(played)];
  }

  // 2. Assign normalized position targets [0.0, 1.0] for each track
  interface ScheduledTrack {
    track: TrackInfo;
    targetPos: number;
    played: boolean;
  }

  const scheduled: ScheduledTrack[] = [];

  for (const [, artistTracks] of artistMap.entries()) {
    // Shuffle tracks within this artist group first
    const shuffledArtistTracks = shuffleFisherYates(artistTracks);
    const count = shuffledArtistTracks.length;

    for (let i = 0; i < count; i++) {
      const t = shuffledArtistTracks[i];
      // Target position spread evenly across [0.0, 1.0]
      const basePos = (i + 0.5) / count;
      // Controlled jitter of up to +/- 10%
      const jitter = (Math.random() - 0.5) * 0.2;
      let targetPos = Math.max(0.0, Math.min(1.0, basePos + jitter));

      const isPlayed = playedIdsInSession.has(t.id);
      // Freshness bias: unplayed tracks get a slight forward nudge
      if (isPlayed) {
        targetPos = Math.min(1.0, targetPos + 0.12);
      } else {
        targetPos = Math.max(0.0, targetPos - 0.05);
      }

      scheduled.push({
        track: t,
        targetPos,
        played: isPlayed
      });
    }
  }

  // 3. Sort by target position
  scheduled.sort((a, b) => a.targetPos - b.targetPos);

  // 4. Post-processing Anti-Clumping Pass:
  // Ensure no two consecutive tracks have the exact same normalized artist
  const result: TrackInfo[] = [];
  const remaining = [...scheduled];

  while (remaining.length > 0) {
    const lastArtist = result.length > 0 ? normalizeArtist(result[result.length - 1].artist).toLowerCase() : null;

    // Find the first candidate whose artist differs from lastArtist
    let candidateIdx = -1;
    for (let i = 0; i < remaining.length; i++) {
      const candArtist = normalizeArtist(remaining[i].track.artist).toLowerCase();
      if (candArtist !== lastArtist) {
        candidateIdx = i;
        break;
      }
    }

    if (candidateIdx === -1) {
      // All remaining tracks belong to lastArtist, append what's left
      candidateIdx = 0;
    }

    const [chosen] = remaining.splice(candidateIdx, 1);
    result.push(chosen.track);
  }

  return result;
}
