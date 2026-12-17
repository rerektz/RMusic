import type { TrackInfo, HomeShelf, HomeFeedData } from '../../types';
import { tasteProfile, normalizeArtist, isSameSong, type ArtistAffinity } from './tasteProfile';
import { loadJSON, saveJSON, removeKey } from '../storage';

export interface DailyMix {
  id: string;
  mixNumber: number;
  title: string;
  subtitle: string;
  reasonTag: string;
  primaryArtists: string[];
  tracks: TrackInfo[];
  coverUrl?: string;
  lastUpdated: number;
}

const DAILY_MIX_CACHE_PREFIX = 'rmusic_daily_mixes_cache_v3_';
const TOP_PICKS_CACHE_PREFIX = 'rmusic_top_picks_cache_v4_';
const TOP_PICKS_TTL_MS = 15 * 60 * 1000;
const CACHE_TTL_MS = 30 * 60 * 1000; // 30 Minutes

export interface RegionCuratorConfig {
  queries: string[];
  mixDesc: string[];
}

// Chart years must follow the wall clock; hardcoded years go stale (e.g. "2026" lists in 2027).
function chartYear(): number {
  return new Date().getFullYear();
}

// IMPORTANT: keep every %Y% token so enrichQueries() can substitute the live year.
export const REGION_CONFIG: Record<string, RegionCuratorConfig> = {
  ID: {
    queries: ['Top Hits Indonesia %Y%', 'Pop Indonesia Terbaru %Y%', 'Lagu Indonesia Viral %Y%', 'Indie Indonesia %Y%', 'Lagu Galau Populer %Y%'],
    mixDesc: ['Pop Indonesia & Rilisan Terbaru', 'Vibe Santai Nusantara', 'Favorit Pilihan Untukmu', 'Eksplorasi Musik Terbaru']
  },
  JP: {
    queries: ['Billboard Japan Hot 100 %Y%', 'Anime Opening %Y%', 'J-Pop Hits %Y%', 'New Anime OST %Y%', 'City Pop Classics %Y%'],
    mixDesc: ['J-Pop & Anime OST Pilihan', 'City Pop & Melodi Jepang', 'Rilisan Terbaru Tokyo', 'Koleksi Favorit Harimu']
  },
  KR: {
    queries: ['K-Pop Hits %Y%', 'Top Korea Hits %Y%', 'Korean R&B Indie %Y%', 'K-Drama OST %Y%', 'K-Hip Hop %Y%'],
    mixDesc: ['K-Pop Charts & Hits Terbaru', 'K-R&B & Chill Seoul', 'Favorit Pilihanmu', 'Trek Pop Korea Terkini']
  },
  US: {
    queries: ['Billboard Hot 100 %Y%', 'Top Pop Hits US %Y%', 'Top Hip-Hop Hits %Y%', 'New Music Friday %Y%', 'Country Crossover Hits %Y%'],
    mixDesc: ['US Charts & Global Pop', 'Chill & R&B Selection', 'Energy & Fresh Finds', 'Your Daily Rotation']
  },
  GB: {
    queries: ['UK Top 40 Hits %Y%', 'Top UK Pop Indie %Y%', 'UK Indie Rock %Y%', 'UK Rap & Grime %Y%'],
    mixDesc: ['UK Top 40 & Pop', 'British Indie & Chill', 'Fresh Studio Cuts', 'Your Daily Rotation']
  }
};

export const DEFAULT_REGION_CONFIG: RegionCuratorConfig = {
  queries: ['Global Top Hits %Y%', 'New Pop Music %Y%'],
  mixDesc: ['Top Picks & Fresh Releases', 'Chill Melodies', 'Upbeat & Energy', 'Daily Collection']
};

/** Replaces the %Y% placeholder with the current chart year. */
export function enrichQuery(query: string, year: number = chartYear()): string {
  return query.replace(/%Y%/g, String(year));
}

/** Region queries with the live chart year substituted. */
export function getRegionQueries(region: string = 'ID', year: number = chartYear()): string[] {
  return getRegionConfig(region).queries.map((q) => enrichQuery(q, year));
}

const NON_JP_REGIONAL_NOISE = /\b(indonesia|dangdut|koplo|lagu\s+indonesia|samsons|virgoun|tulus|mahalini|tiara\s+andini|judika|fiersa|sheila\s+on\s+7|dewa\s*19|noah|peterpan|nadin\s+amizah|hindia|feast|pamungkas|yura\s+yunita|slank|armada|wali|kangen\s+band|last\s+child|d'masiv|kenangan\s+terindah|starhits)\b/i;
const JP_MUSIC_RE = /[\u3040-\u309F\u30A0-\u30FF\u4E00-\u9FFF]|\b(anime|j-pop|jpop|anison|vocaloid|opening|ending|ost|yoasobi|ado|kenshi\s+yonezu|vaundy|mrs\.?\s*green\s+apple|king\s+gnu|official\s+hige\s+dandism|higedan|lisa|aimer|eve|fujii\s+kaze|yorushika|zutomayo|radwimps|back\s+number|creepy\s+nuts|kessoku\s+band|tatsuya\s+kitani|hikaru\s+utada|aimyon|imase|milet|yama|reona|sawano|yuuri|sekai\s+no\s+owari|one\s+ok\s+rock|bump\s+of\s+chicken|sakanaction|perfume|babymetal|hololive|suisei|natori|tuki\.?|kanaria|deco\*27|ayase|kikuo|spitz|mr\.children|arashi|nogizaka|atarashii\s+gakko|chanmina|lilas\s+ikuta|kocchi\s+no\s+kento|hatsune\s+miku|flow|asian\s+kung-fu|spyair|uverworld|man\s+with\s+a\s+mission|unison\s+square|frederic|kana-boon|scandal|super\s+beaver|sumika|novelbright|gen\s+hoshino|masaki\s+suda|ryokuoushoku|sheena\s+ringo|tokyo\s+jihen|ikimonogakari|aiko|misia|namie\s+amuro|ayumi\s+hamasaki|l'arc-en-ciel|x\s+japan|tatsuro\s+yamashita|mariya\s+takeuchi|miki\s+matsubara|anri|nujabes|joe\s+hisaishi|yuki\s+kajiura|yoko\s+kanno|evan\s+call|tokyo|shibuya|japanese)\b/i;
const ANIME_OST_RE = /\b(anime|opening\s*\d*|ending\s*\d*|ost\b|anison|j-pop|vocaloid|kamen\s+rider|crunchyroll)\b/i;
const NON_WESTERN_LOCAL_NOISE = /\b(dangdut|koplo|lagu\s+jawa|campursari)\b/i;

export function getRegionConfig(region: string = 'ID'): RegionCuratorConfig {
  const code = (region || 'ID').toUpperCase();
  return REGION_CONFIG[code] || DEFAULT_REGION_CONFIG;
}

export function matchesRegionFilter(t: TrackInfo | null | undefined, region: string = 'ID'): boolean {
  if (!t) return false;
  const reg = (region || 'ID').toUpperCase();
  const text = `${t.title || ''} ${t.artist || ''} ${t.album || ''}`;
  if (reg === 'JP') return !NON_JP_REGIONAL_NOISE.test(text) && JP_MUSIC_RE.test(text);
  if (reg === 'ID') return !ANIME_OST_RE.test(text);
  if (reg === 'KR' || reg === 'US' || reg === 'GB') {
    return !NON_JP_REGIONAL_NOISE.test(text) && !ANIME_OST_RE.test(text) && !NON_WESTERN_LOCAL_NOISE.test(text);
  }
  return true;
}

const CLUTTER_RE = /\b(1\s*hour|10\s*hours?|playlist|compilation|mixtape|full\s*album|reaction|podcast|interview|slowed\s*[\+&]\s*reverb|nightcore|sped\s*up|karaoke|teaser|trailer)\b/i;

function isCleanMusicTrack(t: TrackInfo | null | undefined): t is TrackInfo {
  if (!t || !t.id || tasteProfile.isBuried(t.id)) return false;
  if (t.duration_secs && t.duration_secs > 600) return false;
  return !CLUTTER_RE.test(`${t.title || ''} ${t.artist || ''}`);
}

function shuffleArray<T>(arr: T[]): T[] {
  const copy = [...arr];
  for (let i = copy.length - 1; i > 0; i--) {
    const j = Math.floor(Math.random() * (i + 1));
    [copy[i], copy[j]] = [copy[j], copy[i]];
  }
  return copy;
}

export class HomeCurator {
  private cachedMixes: DailyMix[] = [];
  private cachedMixRegion: string = '';

  constructor() {
    this.loadCache('ID');
  }

  private loadCache(region: string): void {
    const reg = (region || 'ID').toUpperCase();
    const key = `${DAILY_MIX_CACHE_PREFIX}${reg}`;
    const parsed = loadJSON<DailyMix[]>(key);
    if (Array.isArray(parsed) && parsed.length > 0) {
      const now = Date.now();
      if (now - (parsed[0].lastUpdated || 0) < CACHE_TTL_MS) {
        const isValid = parsed.every((m) => m.tracks && m.tracks.length > 0 && m.coverUrl);
        if (isValid) {
          this.cachedMixes = parsed;
          this.cachedMixRegion = reg;
          return;
        }
        removeKey(key);
      }
    }
    this.cachedMixes = [];
    this.cachedMixRegion = '';
  }

  private saveCache(region: string, mixes: DailyMix[]): void {
    const reg = (region || 'ID').toUpperCase();
    saveJSON(`${DAILY_MIX_CACHE_PREFIX}${reg}`, mixes);
    this.cachedMixes = mixes;
    this.cachedMixRegion = reg;
  }

  public clearRegionCaches(): void {
    this.cachedMixes = [];
    this.cachedMixRegion = '';
    removeKey('rmusic_daily_mixes_cache');
    removeKey('rmusic_top_picks_cache_v2');
    removeKey('rmusic_seasonal_anime_shelf_v2');
    for (const code of ['ID', 'JP', 'KR', 'US', 'GB', 'GLOBAL']) {
      removeKey(`rmusic_daily_mixes_cache_v2_${code}`);
      removeKey(`rmusic_top_picks_cache_v3_${code}`);
      removeKey(`${DAILY_MIX_CACHE_PREFIX}${code}`);
      removeKey(`${TOP_PICKS_CACHE_PREFIX}${code}`);
    }
  }

  public getCachedMixes(): DailyMix[] {
    return this.cachedMixes;
  }

  /**
   * Generates up to 4 personalized Daily Mixes tuned to active country region & taste profile.
   */
  public async generateDailyMixes(
    invokeFn: <T>(cmd: string, args?: any) => Promise<T>,
    knownHistoryTracks: TrackInfo[] = [],
    forceRefresh: boolean = false,
    region: string = 'ID'
  ): Promise<DailyMix[]> {
    const reg = (region || 'ID').toUpperCase();
    if (!forceRefresh) {
      if (this.cachedMixRegion !== reg) this.loadCache(reg);
      if (this.cachedMixes.length > 0 && this.cachedMixRegion === reg) {
        return this.cachedMixes;
      }
    }

    const regCfg = getRegionConfig(reg);
    const regionHistory = knownHistoryTracks.filter((t) => matchesRegionFilter(t, reg));

    let topTracks = tasteProfile.getTopTracks(30).filter((t) => matchesRegionFilter({
      id: t.videoId,
      title: t.title,
      artist: t.artist,
      duration_secs: t.duration_secs || 0,
      thumbnail_url: t.thumbnail_url || ''
    }, reg));

    if (topTracks.length === 0 && regionHistory.length > 0) {
      topTracks = regionHistory.slice(0, 30).map(t => ({
        videoId: t.id,
        title: t.title,
        artist: t.artist,
        thumbnail_url: t.thumbnail_url,
        duration_secs: t.duration_secs,
        normalizedTitle: '',
        normalizedArtist: normalizeArtist(t.artist).toLowerCase(),
        score: 5,
        lastPlayed: Date.now(),
        playCount: 0,
        skipCount: 0,
        consecutiveSkips: 0,
        completionCount: 0,
        liked: false,
        downloaded: false,
        timeBuckets: { morning: 0, afternoon: 0, evening: 0, lateNight: 0 }
      }));
    }

    const artistScoreMap = new Map<string, ArtistAffinity>();
    for (const t of topTracks) {
      const name = normalizeArtist(t.artist);
      if (!name || name === 'Unknown Artist' || name === 'Various Artists') continue;
      const key = name.toLowerCase();
      if (!artistScoreMap.has(key)) {
        const aff = tasteProfile.getArtistAffinity(name);
        artistScoreMap.set(key, {
          artistName: name,
          normalizedName: key,
          score: aff ? aff.score : t.score,
          lastPlayed: t.lastPlayed,
          playCount: t.playCount,
          skipCount: t.skipCount,
          completionCount: t.completionCount
        });
      }
    }
    let topArtists = Array.from(artistScoreMap.values()).sort((a, b) => b.score - a.score).slice(0, 12);

    // Cold-start for this country region (e.g. user switched ID -> JP/KR): seed from region chart queries
    if (topArtists.length === 0 && topTracks.length === 0) {
      const mixes: DailyMix[] = [];
      const queries = getRegionQueries(reg);
      for (let i = 0; i < Math.min(3, queries.length); i++) {
        try {
          const res = await invokeFn<TrackInfo[] | { tracks: TrackInfo[] }>('search_tracks', { query: queries[i] });
          const raw = Array.isArray(res) ? res : res?.tracks || [];
          const unique: TrackInfo[] = [];
          for (const t of raw) {
            if (!isCleanMusicTrack(t) || !matchesRegionFilter(t, reg)) continue;
            if (unique.some(u => isSameSong(u, t))) continue;
            unique.push(t);
          }
          const clean = shuffleArray(unique).slice(0, 16);
          if (clean.length > 0) {
            const names = Array.from(new Set(clean.slice(0, 3).map((t) => t.artist))).join(', ');
            mixes.push({
              id: `daily-mix-${i + 1}`,
              mixNumber: i + 1,
              title: `Daily Mix ${i + 1}`,
              subtitle: names || regCfg.mixDesc[i] || 'Daily Mix',
              reasonTag: `Daily Mix • ${reg}`,
              primaryArtists: clean.slice(0, 3).map((t) => t.artist),
              tracks: clean,
              coverUrl: clean.find((t) => t.thumbnail_url)?.thumbnail_url || `https://i.ytimg.com/vi/${clean[0].id}/hqdefault.jpg`,
              lastUpdated: Date.now()
            });
          }
        } catch {}
      }
      if (mixes.length > 0) this.saveCache(reg, mixes);
      return mixes;
    }

    if (forceRefresh && topArtists.length > 3) {
      topArtists = [topArtists[0], ...shuffleArray(topArtists.slice(1))];
    }

    const historyMap = new Map<string, TrackInfo>(knownHistoryTracks.map(t => [t.id, t]));
    const mixes: DailyMix[] = [];

    const chunkSize = Math.max(1, Math.ceil(topArtists.length / 4));
    const artistPockets: string[][] = [];
    for (let i = 0; i < topArtists.length; i += chunkSize) {
      artistPockets.push(topArtists.slice(i, i + chunkSize).map(a => a.artistName));
      if (artistPockets.length >= 4) break;
    }

    if (artistPockets.length === 0 && topTracks.length > 0) {
      artistPockets.push(Array.from(new Set(topTracks.slice(0, 5).map(t => t.artist))));
    }

    for (let i = 0; i < artistPockets.length; i++) {
      const pocketArtists = artistPockets[i];
      const desc = regCfg.mixDesc[i] || regCfg.mixDesc[0] || 'Daily Mix';

      const familiarRaw: TrackInfo[] = topTracks
        .filter(t => pocketArtists.some(a => normalizeArtist(t.artist).toLowerCase() === normalizeArtist(a).toLowerCase()))
        .map(t => {
          const hit = historyMap.get(t.videoId);
          return {
            id: t.videoId,
            title: t.title,
            artist: t.artist,
            duration_secs: t.duration_secs || hit?.duration_secs || 180,
            thumbnail_url: t.thumbnail_url || hit?.thumbnail_url || `https://i.ytimg.com/vi/${t.videoId}/hqdefault.jpg`,
            album: hit?.album
          };
        });
      const familiar = shuffleArray(familiarRaw);

      let fresh: TrackInfo[] = [];
      const seedTrack = familiar[0] || topTracks[Math.floor(Math.random() * topTracks.length)];
      if (seedTrack && !seedTrack.id?.startsWith('local_')) {
        try {
          const seedVideoId = (seedTrack as { id?: string; videoId?: string }).videoId ?? seedTrack.id;
          const radio = await invokeFn<TrackInfo[]>('fetch_radio', { videoId: seedVideoId });
          if (Array.isArray(radio)) {
            fresh = shuffleArray(radio.filter(r => isCleanMusicTrack(r) && matchesRegionFilter(r, reg)));
          }
        } catch {}
      }

      if (fresh.length < 5 && pocketArtists.length > 0) {
        const pickArtist = pocketArtists[Math.floor(Math.random() * pocketArtists.length)];
        try {
          const searchTracks = await invokeFn<TrackInfo[]>('search_tracks', { query: `${pickArtist} mix` });
          if (Array.isArray(searchTracks)) {
            fresh.push(...shuffleArray(searchTracks.filter(r => isCleanMusicTrack(r) && matchesRegionFilter(r, reg) && !familiar.some(f => isSameSong(f, r)))));
          }
        } catch {}
      }

      const combined: TrackInfo[] = [];
      let fIdx = 0;
      let dIdx = 0;

      while (combined.length < 20 && (fIdx < familiar.length || dIdx < fresh.length)) {
        for (let k = 0; k < 3 && fIdx < familiar.length && combined.length < 20; k++) {
          if (!combined.some(c => isSameSong(c, familiar[fIdx]))) {
            combined.push(familiar[fIdx]);
          }
          fIdx++;
        }
        for (let k = 0; k < 2 && dIdx < fresh.length && combined.length < 20; k++) {
          if (!combined.some(c => isSameSong(c, fresh[dIdx]))) {
            combined.push(fresh[dIdx]);
          }
          dIdx++;
        }
      }

      if (combined.length < 10) {
        for (const t of familiar) {
          if (combined.length >= 20) break;
          if (!combined.some(c => isSameSong(c, t))) combined.push(t);
        }
        for (const t of fresh) {
          if (combined.length >= 20) break;
          if (!combined.some(c => isSameSong(c, t))) combined.push(t);
        }
      }

      if (combined.length > 0) {
        const primaryNames = pocketArtists.slice(0, 3).join(', ');
        const firstCover = combined.find(t => t.thumbnail_url)?.thumbnail_url || `https://i.ytimg.com/vi/${combined[0].id}/hqdefault.jpg`;
        mixes.push({
          id: `daily-mix-${i + 1}`,
          mixNumber: i + 1,
          title: `Daily Mix ${i + 1}`,
          subtitle: primaryNames ? `${primaryNames}, dan lainnya` : desc,
          reasonTag: `Daily Mix • ${reg}`,
          primaryArtists: pocketArtists,
          tracks: combined,
          coverUrl: firstCover,
          lastUpdated: Date.now()
        });
      }
    }

    if (mixes.length > 0) {
      this.saveCache(reg, mixes);
    }

    return mixes;
  }

  /**
   * Generates "Because You Listened to [Artist/Song]" shelves matching the active region.
   */
  public async generateBecauseYouListenedShelves(
    invokeFn: <T>(cmd: string, args?: any) => Promise<T>,
    currentSessionIds: Set<string> = new Set(),
    fallbackTracks: TrackInfo[] = [],
    region: string = 'ID'
  ): Promise<HomeShelf[]> {
    const reg = (region || 'ID').toUpperCase();
    const completedRaw = tasteProfile.getCompletedTracksInLast24h().map(c => ({
      videoId: c.videoId,
      title: c.title,
      artist: c.artist
    }));
    const pool = [...completedRaw];
    for (const ft of fallbackTracks.slice(0, 10)) {
      if (ft.id && !ft.id.startsWith('local_') && !pool.some(p => p.videoId === ft.id)) {
        pool.push({ videoId: ft.id, title: ft.title, artist: ft.artist });
      }
    }
    const regionPool = pool.filter(p => matchesRegionFilter({
      id: p.videoId,
      title: p.title,
      artist: p.artist,
      duration_secs: 0,
      thumbnail_url: ''
    }, reg));
    const candidates = shuffleArray(regionPool).slice(0, 2);
    if (candidates.length === 0) return [];

    const shelves: HomeShelf[] = [];

    for (const item of candidates) {
      try {
        const radio = await invokeFn<TrackInfo[]>('fetch_radio', { videoId: item.videoId });
        if (Array.isArray(radio) && radio.length > 0) {
          const seed = { id: item.videoId, title: item.title, artist: item.artist };
          const filtered = shuffleArray(radio.filter(r =>
            !isSameSong(r, seed) &&
            !currentSessionIds.has(r.id) &&
            isCleanMusicTrack(r) &&
            matchesRegionFilter(r, reg)
          )).slice(0, 10);

          if (filtered.length >= 4) {
            shelves.push({
              id: `because-${item.videoId}`,
              title: `Because You Listened to ${item.title}`,
              subtitle: `Similar vibe to ${item.artist}`,
              shelf_type: 'tracks',
              tracks: filtered,
              albums: [],
              playlists: [],
              artists: []
            });
          }
        }
      } catch {}
    }

    return shelves;
  }

  /**
   * Generates clean region-specific Top Picks seeded from region-matching liked tracks + regional hits.
   */
  public async generateTopPicks(
    invokeFn: <T>(cmd: string, args?: any) => Promise<T>,
    likedTracks: TrackInfo[] = [],
    recentTracks: TrackInfo[] = [],
    forceRefresh: boolean = false,
    region: string = 'ID'
  ): Promise<TrackInfo[]> {
    const reg = (region || 'ID').toUpperCase();
    const cacheKey = `${TOP_PICKS_CACHE_PREFIX}${reg}`;
    if (!forceRefresh) {
      const cached = loadJSON<{ ts: number; tracks: TrackInfo[] }>(cacheKey);
      if (cached?.tracks?.length && Date.now() - (cached.ts || 0) < TOP_PICKS_TTL_MS) {
        const cleanCached = cached.tracks.filter(t => isCleanMusicTrack(t) && matchesRegionFilter(t, reg));
        if (cleanCached.length > 0) return cleanCached;
      }
    }

    const seedPool: TrackInfo[] = [];
    const seenSeedIds = new Set<string>();
    for (const candidate of [
      ...likedTracks,
      ...tasteProfile.getTopTracks(8).map(a => ({ id: a.videoId, title: a.title, artist: a.artist, duration_secs: a.duration_secs || 0, thumbnail_url: a.thumbnail_url || '' })),
      ...recentTracks
    ]) {
      if (
        candidate?.id &&
        !candidate.id.startsWith('local_') &&
        !tasteProfile.isBuried(candidate.id) &&
        !seenSeedIds.has(candidate.id) &&
        matchesRegionFilter(candidate, reg)
      ) {
        seenSeedIds.add(candidate.id);
        seedPool.push(candidate);
        if (seedPool.length >= 2) break;
      }
    }

    const queries = getRegionQueries(reg);
    const primaryQuery = forceRefresh && queries.length > 1
      // rotate the chart query on manual refresh so picks actually change
      ? queries[1 + Math.floor(Math.random() * (queries.length - 1))]
      : queries[0];
    const searchPromises = [
      invokeFn<TrackInfo[] | { tracks: TrackInfo[] }>('search_tracks', { query: primaryQuery })
        .then(res => (Array.isArray(res) ? res : res?.tracks || []))
        .catch(() => [] as TrackInfo[])
    ];
    if (seedPool.length === 0 && queries.length > 1) {
      searchPromises.push(
        invokeFn<TrackInfo[] | { tracks: TrackInfo[] }>('search_tracks', { query: queries[1] })
          .then(res => (Array.isArray(res) ? res : res?.tracks || []))
          .catch(() => [] as TrackInfo[])
      );
    }

    const radioPromises = seedPool.map(s =>
      invokeFn<TrackInfo[]>('fetch_radio', { videoId: s.id }).catch(() => [] as TrackInfo[])
    );

    const [searchBatches, radioBatches] = await Promise.all([
      Promise.all(searchPromises),
      Promise.all(radioPromises)
    ]);

    const regionalClean = shuffleArray(
      searchBatches.flat().filter((t) => isCleanMusicTrack(t) && matchesRegionFilter(t, reg))
    );
    const radioClean = shuffleArray(
      radioBatches
        .flat()
        .filter((t) => isCleanMusicTrack(t) && matchesRegionFilter(t, reg) && !seedPool.some(s => isSameSong(s, t)))
    );

    const picks: TrackInfo[] = [];
    const pushUnique = (t?: TrackInfo) => {
      if (!t || picks.some(p => isSameSong(p, t))) return false;
      picks.push(t);
      return true;
    };

    let rIdx = 0;
    let gIdx = 0;
    while (picks.length < 12 && (gIdx < regionalClean.length || rIdx < radioClean.length)) {
      if (rIdx < radioClean.length) pushUnique(radioClean[rIdx++]);
      if (picks.length < 12 && gIdx < regionalClean.length) pushUnique(regionalClean[gIdx++]);
    }

    if (picks.length > 0) {
      saveJSON(cacheKey, { ts: Date.now(), tracks: picks });
    }
    return picks;
  }

  /**
   * Generates a "Because You Liked [Song]" shelf inspired by recently liked songs in the active region.
   */
  public async generateBecauseYouLikedShelf(
    invokeFn: <T>(cmd: string, args?: any) => Promise<T>,
    likedTracks: TrackInfo[] = [],
    currentSessionIds: Set<string> = new Set(),
    region: string = 'ID'
  ): Promise<HomeShelf | null> {
    const reg = (region || 'ID').toUpperCase();
    const baseEligible = likedTracks.filter(t => t?.id && !t.id.startsWith('local_') && !tasteProfile.isBuried(t.id));
    if (baseEligible.length === 0) return null;
    const regionEligible = baseEligible.filter(t => matchesRegionFilter(t, reg));
    // Keep the radio region-consistent whenever a region-matching seed exists;
    // fall back to any liked seed rather than hiding the shelf outside JP.
    const pool = regionEligible.length > 0 ? regionEligible : baseEligible;
    const seed = pool[Math.floor(Math.random() * Math.min(3, pool.length))];
    const enforceRegionOnRadio = regionEligible.length > 0;
    try {
      const radio = await invokeFn<TrackInfo[]>('fetch_radio', { videoId: seed.id });
      if (!Array.isArray(radio)) return null;
      const seen: TrackInfo[] = [seed];
      const filtered: TrackInfo[] = [];
      for (const r of shuffleArray(radio)) {
        if (
          isCleanMusicTrack(r) &&
          !seen.some(s => isSameSong(s, r)) &&
          !currentSessionIds.has(r.id) &&
          (!enforceRegionOnRadio || matchesRegionFilter(r, reg))
        ) {
          seen.push(r);
          filtered.push(r);
          if (filtered.length >= 10) break;
        }
      }
      if (filtered.length < 4) return null;
      return {
        id: `because-liked-${seed.id}`,
        title: `Because You Liked ${seed.title}`,
        subtitle: `Inspired by ${seed.artist}`,
        shelf_type: 'tracks',
        tracks: filtered,
        albums: [],
        playlists: [],
        artists: []
      };
    } catch {
      return null;
    }
  }

  /**
   * Generates a curated Seasonal Anime & OST shelf cached for 6 hours.
   */
  public async generateSeasonalAnimeShelf(
    invokeFn: <T>(cmd: string, args?: any) => Promise<T>,
    forceRefresh: boolean = false
  ): Promise<HomeShelf | null> {
    const CACHE_KEY = 'rmusic_seasonal_anime_shelf_v2';
    const TTL_MS = 6 * 60 * 60 * 1000;
    if (!forceRefresh) {
      const cached = loadJSON<{ ts: number; shelf: HomeShelf }>(CACHE_KEY);
      if (cached?.shelf?.tracks?.length && Date.now() - (cached.ts || 0) < TTL_MS) {
        return cached.shelf;
      }
    }

    const queries = getRegionQueries('JP');
    const tracks: TrackInfo[] = [];
    const seen: TrackInfo[] = [];

    for (const q of queries) {
      try {
        const res = await invokeFn<TrackInfo[] | { tracks: TrackInfo[] }>('search_tracks', { query: q });
        const list = Array.isArray(res) ? res : res?.tracks || [];
        for (const t of list) {
          if (isCleanMusicTrack(t) && !seen.some(s => isSameSong(s, t))) {
            seen.push(t);
            tracks.push(t);
            if (tracks.length >= 12) break;
          }
        }
        if (tracks.length >= 12) break;
      } catch {
        // ignore single query error
      }
    }

    if (tracks.length === 0) return null;
    const year = chartYear();
    const shelf: HomeShelf = {
      id: `seasonal_anime_${year}`,
      title: 'Seasonal Anime & OST',
      subtitle: `ANIME PICKS • ${year}`,
      shelf_type: 'tracks',
      tracks,
      albums: [],
      playlists: [],
      artists: []
    };
    saveJSON(CACHE_KEY, { ts: Date.now(), shelf });
    return shelf;
  }

  /**
   * Generates a contextual Time-of-Day shelf (e.g. Late Night Vibes vs Morning Energy).
   */
  public async generateContextualTimeShelf(
    invokeFn: <T>(cmd: string, args?: any) => Promise<T>,
    fallbackArtists: string[] = [],
    region: string = 'ID'
  ): Promise<HomeShelf | null> {
    const reg = (region || 'ID').toUpperCase();
    const { topArtists, bucket } = tasteProfile.getTimeOfDayPreferences();
    const rawPool = topArtists.length > 0 ? topArtists : fallbackArtists.filter(Boolean).slice(0, 5);
    // Keep the time-of-day shelf region-consistent; fall back to unfiltered rather than empty.
    const artistPool = rawPool.length > 1
      ? rawPool.filter((a) => matchesRegionFilter({ id: 'seed', title: a, artist: a, duration_secs: 0, thumbnail_url: '' }, reg))
      : rawPool;
    const pool = artistPool.length > 0 ? artistPool : rawPool;
    if (pool.length === 0) return null;

    const titles: Record<string, { title: string; subtitle: string }> = {
      morning: { title: 'Morning Energy', subtitle: 'Fresh picks to start your day' },
      afternoon: { title: 'Afternoon Focus', subtitle: 'Steady tracks for your workflow' },
      evening: { title: 'Evening Unwind', subtitle: 'Smooth vibes to wind down' },
      lateNight: { title: 'Late Night Vibes', subtitle: 'Familiar favorites after hours' }
    };

    const cfg = titles[bucket] || titles.lateNight;

    // Pick a random artist from top time-of-day artists so refresh rotates it
    const seedArtist = pool[Math.floor(Math.random() * pool.length)];
    try {
      const searchRes = await invokeFn<TrackInfo[] | { tracks: TrackInfo[] }>('search_tracks', { query: `${seedArtist} mix` });
      const rawTracks = Array.isArray(searchRes) ? searchRes : searchRes?.tracks || [];
      if (rawTracks.length > 0) {
        const filtered = rawTracks.filter(t => isCleanMusicTrack(t) && matchesRegionFilter(t, reg) && !tasteProfile.isBuried(t.id));
        const tracks = shuffleArray(filtered.length > 0 ? filtered : rawTracks.filter(t => !tasteProfile.isBuried(t.id))).slice(0, 10);
        return {
          id: `time-of-day-${bucket}`,
          title: cfg.title,
          subtitle: `${cfg.subtitle} • ${seedArtist}`,
          shelf_type: 'tracks',
          tracks,
          albums: [],
          playlists: [],
          artists: []
        };
      }
    } catch {
      // ignore
    }

    return null;
  }
}

export const homeCurator = new HomeCurator();
