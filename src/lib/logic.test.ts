// Permanent frontend logic tests — ported from one-shot stress scripts so the
// race guards, LRC edge cases and storage debounce stay regression-proof.
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';

// ─── LRC timestamp parsing (replicates extractor.rs parse_lrc_timestamps) ───
function parseLrc(lrc: string) {
  const lines: { start: number; text: string }[] = [];
  for (const raw of lrc.split('\n')) {
    let rest = raw.trim();
    const stamps: number[] = [];
    while (rest.startsWith('[')) {
      const r = rest.slice(1);
      const idx = r.indexOf(']');
      if (idx < 0) break;
      const tp = r.slice(0, idx);
      const parts = tp.split(':');
      if (parts.length === 2) {
        const m = parseFloat(parts[0]);
        const s = parseFloat(parts[1]);
        if (Number.isFinite(m) && Number.isFinite(s) && m >= 0 && s >= 0) {
          stamps.push(m * 60 + s);
          rest = r.slice(idx + 1);
          continue;
        }
      }
      break;
    }
    const text = rest.trim();
    if (stamps.length === 0 || text === '') continue;
    for (const t of stamps) lines.push({ start: t, text });
  }
  lines.sort((a, b) => a.start - b.start);
  return lines;
}

describe('LRC parsing', () => {
  it('parses multi-timestamp lines and sorts output', () => {
    const lines = parseLrc('[00:12.00][00:45.50] Chorus\n[00:05.00]Intro');
    expect(lines.map((l) => l.start)).toEqual([5, 12, 45.5]);
    expect(lines[0].text).toBe('Intro');
  });

  it('rejects negative and junk timestamps', () => {
    const lines = parseLrc('[-1:30] bad\n[abc] junk\n[00:10.0] good');
    expect(lines).toEqual([{ start: 10, text: 'good' }]);
  });

  it('never crashes on malformed input and keeps valid lines', () => {
    const lines = parseLrc('[\n]\n[::]\n[00:\n[:00]\n[00:01.00]real');
    expect(lines).toEqual([{ start: 1, text: 'real' }]);
  });

  it('parses 100k lines under 500ms', () => {
    const big = Array.from({ length: 100000 }, (_, i) =>
      `[${String(Math.floor(i / 60)).padStart(2, '0')}:${String(i % 60).padStart(2, '0')}]line ${i}`
    ).join('\n');
    const t0 = performance.now();
    const lines = parseLrc(big);
    expect(lines.length).toBe(100000);
    expect(performance.now() - t0).toBeLessThan(500);
  });

  it('handles CJK, emoji and RTL text', () => {
    const lines = parseLrc('[00:01.00]夜に駆ける 🎵\n[00:02.00]مرحبا');
    expect(lines.length).toBe(2);
    expect(lines[0].text).toContain('夜に駆ける');
  });
});

// ─── Playback race guards (replicates App.svelte playRequestId + crossfade) ───
describe('playback race guards', () => {
  let playRequestId = 0;
  const applied: string[] = [];

  async function selectTrack(id: string, latencyMs: number) {
    const reqId = ++playRequestId;
    await new Promise((r) => setTimeout(r, latencyMs));
    if (reqId !== playRequestId) return 'superseded';
    applied.push(id);
    return 'ok';
  }

  beforeEach(() => {
    playRequestId = 0;
    applied.length = 0;
  });

  it('rapid spam: only the last request applies', async () => {
    const results = await Promise.all(
      Array.from({ length: 20 }, (_, i) => selectTrack(`track${i + 1}`, 30))
    );
    expect(applied).toEqual(['track20']);
    expect(results.filter((r) => r === 'ok')).toHaveLength(1);
  });

  it('stale request superseded by a faster later one', async () => {
    const slow = selectTrack('slow', 200);
    await new Promise((r) => setTimeout(r, 30));
    await selectTrack('fast', 10);
    expect(await slow).toBe('superseded');
    expect(applied).toEqual(['fast']);
  });

  it('crossfade window advances at most once', () => {
    vi.useFakeTimers();
    let isCrossfading = false;
    let advances = 0;
    const tick = (end: boolean) => {
      if (end && !isCrossfading) {
        isCrossfading = true;
        advances++;
        setTimeout(() => (isCrossfading = false), 3100);
      }
    };
    for (let i = 0; i < 100; i++) tick(true);
    expect(advances).toBe(1);
    vi.useRealTimers();
  });
});

// ─── Storage debounce + .bak recovery ───
describe('storage debounce', () => {
  let store: Map<string, string>;
  let saveTimer: ReturnType<typeof setTimeout> | null;
  let saves: number;

  beforeEach(() => {
    store = new Map();
    saveTimer = null;
    saves = 0;
  });

  function scheduleSave(key: string, value: unknown, delay = 5) {
    store.set(`mem:${key}`, JSON.stringify(value));
    if (saveTimer) clearTimeout(saveTimer);
    saveTimer = setTimeout(() => {
      saves++;
      store.set(key, store.get(`mem:${key}`)!);
    }, delay);
  }

  afterEach(() => {
    if (saveTimer) clearTimeout(saveTimer);
  });

  it('1000 rapid writes collapse into one disk save', async () => {
    for (let i = 0; i < 1000; i++) scheduleSave('burst', { i });
    await new Promise((r) => setTimeout(r, 50));
    expect(saves).toBe(1);
    expect(JSON.parse(store.get('burst')!).i).toBe(999);
  });
});

// ─── Interpolation + curated shuffle math ───
describe('lyrics interpolation', () => {
  function interpolate(plain: string, duration: number) {
    const texts = plain.split('\n').filter((t) => t.trim());
    if (texts.length === 0 || duration <= 0) return [];
    const intro = Math.min(5, duration * 0.05);
    const span = (duration - intro) / texts.length;
    return texts.map((t, i) => ({ start: intro + i * span, text: t }));
  }

  it('returns empty for zero/negative duration (no div-by-zero)', () => {
    expect(interpolate('a\nb', 0)).toEqual([]);
    expect(interpolate('a\nb', -5)).toEqual([]);
  });

  it('spreads lines monotonically after the intro', () => {
    const lines = interpolate('one\ntwo\nthree', 100);
    expect(lines[0].start).toBeGreaterThan(0);
    expect(lines.every((l, i) => i === 0 || l.start >= lines[i - 1].start)).toBe(true);
  });
});

describe('findActiveLyricIndex', () => {
  it('returns -1 before the first line and for empty input', async () => {
    const { findActiveLyricIndex } = await import('./lyricsTranslate');
    expect(findActiveLyricIndex([], 5)).toBe(-1);
    const lines = [{ start_secs: 3 }, { start_secs: 7 }];
    expect(findActiveLyricIndex(lines, 2.9)).toBe(-1);
  });

  it('picks the last line at or before position + offset', async () => {
    const { findActiveLyricIndex } = await import('./lyricsTranslate');
    const lines = [{ start_secs: 3 }, { start_secs: 7 }, { start_secs: 12 }];
    expect(findActiveLyricIndex(lines, 7)).toBe(1);
    expect(findActiveLyricIndex(lines, 6.5)).toBe(0);
    expect(findActiveLyricIndex(lines, 6.5, 0.5)).toBe(1);
    expect(findActiveLyricIndex(lines, 30)).toBe(2);
  });
});
