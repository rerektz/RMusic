// Region curation logic tests: dynamic chart year, query enrichment and region filtering.
import { describe, it, expect } from 'vitest';
import {
  REGION_CONFIG,
  DEFAULT_REGION_CONFIG,
  enrichQuery,
  getRegionQueries,
  getRegionConfig,
  matchesRegionFilter,
  HomeCurator,
  type RegionCuratorConfig
} from './homeCurator';
import type { TrackInfo } from '../../types';

const track = (over: Partial<TrackInfo> = {}): TrackInfo => ({
  id: 'v1',
  title: 'Test Song',
  artist: 'Test Artist',
  duration_secs: 180,
  thumbnail_url: '',
  ...over
});

describe('region query enrichment', () => {
  it('substitutes %Y% with the chart year in every query', () => {
    const qs = getRegionQueries('ID', 2027);
    expect(qs.length).toBe(REGION_CONFIG.ID.queries.length);
    for (const q of qs) expect(q).not.toContain('%Y%');
    expect(qs[0]).toBe('Top Hits Indonesia 2027');
  });

  it('defaults to the current wall-clock year', () => {
    const y = new Date().getFullYear();
    expect(enrichQuery('Top Hits %Y%')).toBe(`Top Hits ${y}`);
  });

  it('every region config carries the %Y% token', () => {
    const all: RegionCuratorConfig[] = [...Object.values(REGION_CONFIG), DEFAULT_REGION_CONFIG];
    for (const cfg of all) {
      expect(cfg.queries.length).toBeGreaterThan(0);
      for (const q of cfg.queries) expect(q).toContain('%Y%');
    }
  });

  it('unknown region falls back to global config', () => {
    expect(getRegionConfig('XX')).toBe(DEFAULT_REGION_CONFIG);
  });

  it('each region has at least 3 queries for rotation variety', () => {
    for (const cfg of Object.values(REGION_CONFIG)) {
      expect(cfg.queries.length).toBeGreaterThanOrEqual(3);
    }
  });
});

describe('matchesRegionFilter', () => {
  it('JP region accepts Japanese titles and rejects Indonesian local hits', () => {
    expect(matchesRegionFilter(track({ title: '夜に駆ける', artist: 'YOASABI' }), 'JP')).toBe(true);
    expect(matchesRegionFilter(track({ title: 'Lagu Terbaik', artist: 'Tulus' }), 'JP')).toBe(false);
    expect(matchesRegionFilter(track({ title: 'New Track', artist: 'Random Band' }), 'JP')).toBe(false);
  });

  it('ID region rejects anime/OST clutter', () => {
    expect(matchesRegionFilter(track({ title: 'Hati-Hati di Jalan', artist: 'Tulus' }), 'ID')).toBe(true);
    expect(matchesRegionFilter(track({ title: 'Anime Opening 1 Full', artist: 'Lisa' }), 'ID')).toBe(false);
  });

  it('US/GB/KR regions reject dangdut and anime clutter', () => {
    expect(matchesRegionFilter(track({ title: 'Dangdut Koplo Terbaru', artist: 'X' }), 'US')).toBe(false);
    expect(matchesRegionFilter(track({ title: 'Anime OST Mix', artist: 'Y' }), 'GB')).toBe(false);
    expect(matchesRegionFilter(track({ title: 'Pop Song', artist: 'Z' }), 'KR')).toBe(true);
  });

  it('null track never matches', () => {
    expect(matchesRegionFilter(null, 'ID')).toBe(false);
  });
});

describe('curation dedup', () => {
  it('generateTopPicks collapses same song across uploads (Official Video vs Audio)', async () => {
    const invokeFn = async <T>(cmd: string): Promise<T> => {
      if (cmd === 'search_tracks') {
        return [
          track({ id: 'a', title: 'Yellow (Official Video)', artist: 'Coldplay' }),
          track({ id: 'b', title: 'Yellow', artist: 'Coldplay' }),
          track({ id: 'c', title: 'Fix You', artist: 'Coldplay' })
        ] as unknown as T;
      }
      return [] as unknown as T;
    };
    const curator = new HomeCurator();
    const picks = await curator.generateTopPicks(invokeFn, [], [], true, 'US');
    const ids = picks.map(p => p.id);
    expect(ids).toHaveLength(2);
    expect(ids).toContain('c');
    expect(ids.includes('a') !== ids.includes('b')).toBe(true);
  });
});
