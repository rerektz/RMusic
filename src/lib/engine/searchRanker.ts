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

    // 2. Score tracks by token-level relevance. Whole-string comparison against
    // "artist title" queries scored ~0 for the CORRECT track (title "Yellow" never
    // equals query "coldplay yellow"), letting taste affinity pick wrong songs.
    const tokenize = (s: string): string[] =>
      s.toLowerCase().split(/[^a-z0-9]+/).filter(tok =>
        tok.length >= 2 && tok !== 'feat' && tok !== 'ft' && tok !== 'featuring'
      );
    const qTokens = tokenize(cleanQuery);
    const qTokenSet = new Set(qTokens);
    // Variants the user did not ask for sink; asked-for variants stay neutral.
    const UNWANTED = ['remix', 'live', 'karaoke', 'instrumental', 'cover', 'sped up', 'slowed', 'nightcore', 'backing track', '8d'];
    const wantedVariants = UNWANTED.filter(v => cleanQuery.includes(v));

    const scoredTracks = cleanTracks.map((t, index) => {
      let score = 0;
      const tNormTitle = normalizeTitle(t.title);
      const tNormArtist = normalizeArtist(t.artist).toLowerCase();
      const haystackRaw = `${t.title} ${t.artist}`.toLowerCase();

      // Per-token coverage: title hits beat artist hits; typo prefix earns a little.
      let covered = 0;
      for (const tok of qTokens) {
        if (tNormTitle.includes(tok)) { score += 14; covered++; }
        else if (tNormArtist.includes(tok)) { score += 12; covered++; }
        else if (wantedVariants.includes(tok) && haystackRaw.includes(tok)) { score += 14; covered++; }
        else if (tok.length >= 3 && tNormTitle.split(/\s+/).some(w => fuzzyPrefixMatch(tok, w))) { score += 4; covered++; }
      }
      if (qTokens.length > 0 && covered === qTokens.length) score += 30; // every query token found

      // Exact / phrase bonuses (kept bounded below full coverage)
      if (tNormTitle === cleanQuery || tNormTitle === normalizeTitle(cleanQuery)) score += 30;
      else if (cleanQuery.length >= 2 && tNormTitle.startsWith(cleanQuery)) score += 18;
      else if (cleanQuery.length >= 2 && tNormTitle.includes(cleanQuery)) score += 10;

      // The whole artist name appears inside the query (e.g. "coldplay yellow").
      const artistTokens = tokenize(tNormArtist);
      if (artistTokens.length > 0 && artistTokens.every(tok => qTokenSet.has(tok))) score += 25;
      else if (tNormArtist === cleanQuery) score += 25;

      // Unrequested variants (remix/live/karaoke/...) sink below the plain original.
      let penalty = 0;
      for (const v of UNWANTED) {
        if (!wantedVariants.includes(v) && haystackRaw.includes(v)) penalty += 18;
      }
      score -= Math.min(36, penalty);

      // Affinity is a tiebreak nudge only; it must never outrank text relevance.
      const affinity = tasteProfile.getAffinityScoreForTrack(t);
      score += Math.min(6, affinity * 0.3);

      if (tasteProfile.isBuried(t.id)) score -= 100;

      // Stable, source-order tiebreak: YouTube's own ranking wins ties.
      return { track: t, score: score - index * 0.01 };
    });

    scoredTracks.sort((a, b) => b.score - a.score);

    // 3. Clean artists
    const cleanArtists = (rawResult.artists || []).map(a => ({
      ...a,
      name: normalizeArtist(a.name)
    }));

    // Same token-coverage sort for the other result sections (stable on ties).
    const byCoverage = <T,>(items: T[], text: (item: T) => string): T[] => {
      if (qTokens.length === 0) return items;
      return items
        .map((item, index) => {
          const hay = text(item).toLowerCase();
          const hits = qTokens.filter(tok => hay.includes(tok)).length;
          return { item, score: hits * 10 - index * 0.01 };
        })
        .sort((a, b) => b.score - a.score)
        .map(s => s.item);
    };

    return {
      tracks: scoredTracks.map(s => s.track),
      albums: byCoverage(rawResult.albums || [], a => `${a.name} ${a.artist}`),
      artists: byCoverage(cleanArtists, a => a.name),
      playlists: byCoverage(rawResult.playlists || [], p => `${p.name} ${p.author ?? ''}`)
    };
  }
}

export const searchRanker = new SearchRanker();
