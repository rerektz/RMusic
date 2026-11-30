import type { SearchAllResult, TrackInfo } from '../../types';
import { tasteProfile, normalizeArtist, normalizeTitle } from './tasteProfile';

// Damerau-Levenshtein distance (add/remove/substitute + one adjacent transposition).
function damerauLevenshtein(a: string, b: string): number {
  const m = a.length;
  const n = b.length;
  const d: number[][] = Array.from({ length: m + 1 }, (_, i) => {
    const row = new Array(n + 1).fill(0);
    row[0] = i;
    return row;
  });
  for (let j = 0; j <= n; j++) d[0][j] = j;
  for (let i = 1; i <= m; i++) {
    for (let j = 1; j <= n; j++) {
      const cost = a[i - 1] === b[j - 1] ? 0 : 1;
      d[i][j] = Math.min(
        d[i - 1][j] + 1,
        d[i][j - 1] + 1,
        d[i - 1][j - 1] + cost
      );
      if (i > 1 && j > 1 && a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1]) {
        d[i][j] = Math.min(d[i][j], d[i - 2][j - 2] + 1);
      }
    }
  }
  return d[m][n];
}

// Bounded single-typo prefix check: only runs once per candidate (skipped when the
// query's first char is nowhere near the candidate's), so long query lists stay cheap.
function fuzzyPrefixMatch(query: string, candidate: string): boolean {
  if (query.length < 2 || candidate.length < query.length) return false;
  if (Math.abs(candidate.charCodeAt(0) - query.charCodeAt(0)) > 1) return false;
  return damerauLevenshtein(query, candidate.slice(0, query.length)) <= 1;
}

export class SearchRanker {
  /**
   * Cleans YouTube channel noise and re-ranks search results using user's affinity profile.
   */
  public reRankSearchResults(
    rawResult: SearchAllResult,
    query: string
  ): SearchAllResult {
    const cleanQuery = query.trim().toLowerCase();

    // 1. Clean track metadata
    const cleanTracks: TrackInfo[] = (rawResult.tracks || []).map(t => ({
      ...t,
      artist: normalizeArtist(t.artist),
      title: t.title.replace(/\s*[\(\[](Official\s*(Music\s*Video|Video|Audio|MV))\s*[\)\]]/gi, '').trim()
    }));

    // 2. Score tracks based on text match + personal affinity
    const scoredTracks = cleanTracks.map(t => {
      let score = 0;
      const tNormTitle = normalizeTitle(t.title);
      const tNormArtist = normalizeArtist(t.artist).toLowerCase();

      // Exact title match bonus
      if (tNormTitle === cleanQuery) {
        score += 50;
      } else if (tNormTitle.startsWith(cleanQuery)) {
        score += 30;
      } else if (tNormTitle.includes(cleanQuery)) {
        score += 15;
      }

      // Typo-tolerant match: only fires on an otherwise non-matching candidate,
      // bounded (+8) so it can never outrank a real exact/prefix/includes hit.
      if (
        cleanQuery.length >= 2 &&
        !tNormTitle.startsWith(cleanQuery) &&
        !tNormTitle.includes(cleanQuery) &&
        fuzzyPrefixMatch(cleanQuery, tNormTitle)
      ) {
        score += 8;
      }

      // Exact artist match bonus
      if (tNormArtist === cleanQuery) {
        score += 40;
      } else if (tNormArtist.includes(cleanQuery)) {
        score += 20;
      }

      // Affinity bonus from local taste profiler
      const affinity = tasteProfile.getAffinityScoreForTrack(t);
      score += Math.min(40, affinity * 2);

      // Deprioritize buried tracks
      if (tasteProfile.isBuried(t.id)) {
        score -= 100;
      }

      return { track: t, score };
    });

    scoredTracks.sort((a, b) => b.score - a.score);

    // 3. Clean artists
    const cleanArtists = (rawResult.artists || []).map(a => ({
      ...a,
      name: normalizeArtist(a.name)
    }));

    return {
      tracks: scoredTracks.map(s => s.track),
      albums: rawResult.albums || [],
      artists: cleanArtists,
      playlists: rawResult.playlists || []
    };
  }
}

export const searchRanker = new SearchRanker();
