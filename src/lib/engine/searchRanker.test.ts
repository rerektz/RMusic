// Search relevance: "artist title" queries must rank the matching track first,
// and unrequested variants (remix/live/karaoke/cover) must sink below the original.
import { describe, it, expect } from 'vitest';
import { SearchRanker } from './searchRanker';
import type { SearchAllResult, TrackInfo } from '../../types';

const track = (over: Partial<TrackInfo> = {}): TrackInfo => ({
  id: 'v1', title: 'Song', artist: 'Artist', duration_secs: 180, thumbnail_url: '', ...over
});
const result = (tracks: TrackInfo[]): SearchAllResult => ({ tracks, albums: [], artists: [], playlists: [] });
const ranker = new SearchRanker();
const ids = (r: SearchAllResult) => r.tracks.map(t => t.id);

describe('search relevance ranking', () => {
  it('ranks the exact artist+title match first for "artist title" queries', () => {
    const r = ranker.reRankSearchResults(result([
      track({ id: 'other', title: 'Yellow Submarine', artist: 'The Beatles' }),
      track({ id: 'karaoke', title: 'Yellow (Karaoke Version)', artist: 'Coldplay Karaoke' }),
      track({ id: 'exact', title: 'Yellow', artist: 'Coldplay' }),
    ]), 'coldplay yellow');
    expect(ids(r)[0]).toBe('exact');
  });

  it('sinks unrequested remix/live variants below the plain original', () => {
    const r = ranker.reRankSearchResults(result([
      track({ id: 'remix', title: 'Midnight City (Remix)', artist: 'M83' }),
      track({ id: 'live', title: 'Midnight City (Live)', artist: 'M83' }),
      track({ id: 'orig', title: 'Midnight City', artist: 'M83' }),
    ]), 'm83 midnight city');
    expect(ids(r)[0]).toBe('orig');
  });

  it('keeps an explicitly requested variant on top', () => {
    const r = ranker.reRankSearchResults(result([
      track({ id: 'orig', title: 'Midnight City', artist: 'M83' }),
      track({ id: 'live', title: 'Midnight City (Live)', artist: 'M83' }),
    ]), 'm83 midnight city live');
    expect(ids(r)[0]).toBe('live');
  });

  it('title-only queries still match by title tokens', () => {
    const r = ranker.reRankSearchResults(result([
      track({ id: 'unrelated', title: 'Something Else', artist: 'Anyone' }),
      track({ id: 'match', title: 'Bohemian Rhapsody', artist: 'Queen' }),
    ]), 'bohemian rhapsody');
    expect(ids(r)[0]).toBe('match');
  });
});
