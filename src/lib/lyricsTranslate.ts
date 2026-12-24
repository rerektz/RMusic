// Dual-line Indonesian lyrics translation service with smart context refinement,
// tagged 1:1 line alignment preservation, and persistent storage caching.

import { invoke } from '@tauri-apps/api/core';
import { loadJSON, saveJSON, loadString, saveString } from './storage';

export type TranslationLang = 'id' | 'en';

const MEMORY_CACHE = new Map<string, string[]>();
const IN_FLIGHT = new Map<string, Promise<string[]>>();
const STORAGE_PREFIX = 'rmusic_lyrics_trans_v4_';
const PREF_KEY = 'rmusic_lyrics_translate_enabled';
const LANG_KEY = 'rmusic_lyrics_translate_lang';
const ROMAN_STORAGE_PREFIX = 'rmusic_lyrics_roman_v1_';
const ROMAN_PREF_KEY = 'rmusic_lyrics_romanize_enabled';
const OFFSET_KEY = 'rmusic_lyrics_offset_v1';

// One-time cleanup of legacy unrefined translations
if (typeof window !== 'undefined') {
  try {
    const stale: string[] = [];
    for (let i = 0; i < localStorage.length; i++) {
      const key = localStorage.key(i);
      if (key && key.startsWith('rmusic_lyrics_trans_') && !key.startsWith(STORAGE_PREFIX)) {
        stale.push(key);
      }
    }
    for (const k of stale) localStorage.removeItem(k);
  } catch {}
}

type Listener = (enabled: boolean) => void;
const listeners = new Set<Listener>();
type LangListener = (lang: TranslationLang) => void;
const langListeners = new Set<LangListener>();

export function isTranslationEnabled(): boolean {
  return loadString(PREF_KEY) === 'true';
}

export function setTranslationEnabled(enabled: boolean): void {
  saveString(PREF_KEY, String(enabled));
  listeners.forEach((fn) => fn(enabled));
}

export function toggleTranslation(): boolean {
  const next = !isTranslationEnabled();
  setTranslationEnabled(next);
  return next;
}

export function subscribeTranslation(fn: Listener): () => void {
  listeners.add(fn);
  fn(isTranslationEnabled());
  return () => {
    listeners.delete(fn);
  };
}

export function getTranslationLang(): TranslationLang {
  return loadString(LANG_KEY) === 'en' ? 'en' : 'id';
}

export function setTranslationLang(lang: TranslationLang): void {
  const normalized: TranslationLang = lang === 'en' ? 'en' : 'id';
  saveString(LANG_KEY, normalized);
  langListeners.forEach((fn) => fn(normalized));
}

export function subscribeTranslationLang(fn: LangListener): () => void {
  langListeners.add(fn);
  fn(getTranslationLang());
  return () => {
    langListeners.delete(fn);
  };
}

export function isRomanizeEnabled(): boolean {
  return loadString(ROMAN_PREF_KEY) === 'true';
}

export function setRomanizeEnabled(on: boolean): void {
  saveString(ROMAN_PREF_KEY, String(on));
}

export function toggleRomanize(): boolean {
  const next = !isRomanizeEnabled();
  setRomanizeEnabled(next);
  return next;
}

/**
 * Fetches romanized (Latin-script) lines for CJK/Korean lyrics via the native
 * `romanize_lyrics` command. Mirrors getOrFetchTranslation: 1:1 line alignment,
 * memory + persistent cache, in-flight dedup. Empty results fall back to raw text.
 */
export async function getOrFetchRomanization(
  trackId: string,
  lines: Array<{ text: string }> | string[]
): Promise<string[]> {
  if (!trackId || !lines || lines.length === 0) return [];

  const rawTexts = lines.map((l) => (typeof l === 'string' ? l : l.text || ''));
  const cacheKey = `roman_${trackId}`;

  const cached = loadJSON<string[]>(ROMAN_STORAGE_PREFIX + cacheKey);
  if (Array.isArray(cached) && cached.length === rawTexts.length) {
    MEMORY_CACHE.set(cacheKey, cached);
    return cached;
  }
  if (MEMORY_CACHE.has(cacheKey)) {
    const mem = MEMORY_CACHE.get(cacheKey)!;
    if (mem.length === rawTexts.length) return mem;
  }

  if (IN_FLIGHT.has(cacheKey)) {
    return IN_FLIGHT.get(cacheKey)!;
  }

  const fetchPromise = (async () => {
    try {
      let result: string[] = rawTexts;
      if (typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window) {
        try {
          const romanized = await invoke<string[]>('romanize_lyrics', { lines: rawTexts });
          if (Array.isArray(romanized) && romanized.length === rawTexts.length) {
            result = romanized.map((r, i) => (r && r.trim() ? r : rawTexts[i]));
            MEMORY_CACHE.set(cacheKey, result);
            saveJSON(ROMAN_STORAGE_PREFIX + cacheKey, result);
          }
        } catch (err) {
          console.warn('[lyricsTranslate] Romanize failed, keeping raw lines:', err);
        }
      }
      return result;
    } finally {
      IN_FLIGHT.delete(cacheKey);
    }
  })();

  IN_FLIGHT.set(cacheKey, fetchPromise);
  return fetchPromise;
}

/** Returns true when lines contain Japanese Kana, CJK Ideographs, or Korean Hangul. */
export function hasCjkOrKana(lines: Array<{ text: string }> | string[]): boolean {
  if (!lines || lines.length === 0) return false;
  const cjkRe = /[\u3040-\u30FF\u4E00-\u9FFF\uAC00-\uD7AF]/;
  for (const item of lines) {
    const t = typeof item === 'string' ? item : item?.text || '';
    if (cjkRe.test(t)) return true;
  }
  return false;
}

function buildCacheKey(trackId: string, targetLang: TranslationLang = 'id'): string {
  return `${targetLang}_${trackId}`;
}

export function getCachedTranslation(trackId: string, targetLang: TranslationLang = 'id'): string[] | null {
  if (!trackId) return null;
  const key = buildCacheKey(trackId, targetLang);
  if (MEMORY_CACHE.has(key)) {
    return MEMORY_CACHE.get(key)!;
  }
  const parsed = loadJSON<string[]>(STORAGE_PREFIX + key);
  if (Array.isArray(parsed)) {
    MEMORY_CACHE.set(key, parsed);
    return parsed;
  }
  return null;
}

export function saveCachedTranslation(
  trackId: string,
  translations: string[],
  targetLang: TranslationLang = 'id'
): void {
  if (!trackId || !translations) return;
  const key = buildCacheKey(trackId, targetLang);
  MEMORY_CACHE.set(key, translations);
  saveJSON(STORAGE_PREFIX + key, translations);
}

/**
 * Cleans sung vocal artifacts (e.g., "no-o-o-te", "ye-e-eah", "ba-a-aby") and musical symbols
 * so the translation engine receives actual coherent English/source words.
 */
export function cleanLyricForTranslation(text: string): string {
  if (!text) return '';
  let s = text.trim();
  // Strip musical note symbols
  s = s.replace(/^[♪♫♬\s]+|[♪♫♬\s]+$/g, '').trim();
  if (!s) return '';

  // Collapse vocal stretch hyphenations (e.g. "no-o-o-te" -> "note", "ye-e-eah" -> "yeah")
  s = s
    .split(/\s+/)
    .map((w) => {
      if (w.includes('-') && /[a-zA-Z]-[a-zA-Z]/.test(w)) {
        const stripped = w.replace(/-/g, '');
        return stripped.replace(/([a-zA-Z])\1+/gi, (_m, c) => c);
      }
      return w;
    })
    .join(' ');

  // Collapse excessive repeated letters ("loooove" -> "love")
  s = s.replace(/([a-zA-Z])\1{2,}/g, '$1$1');
  return s;
}

/**
 * Fixes stiff, literal, or nonsensical machine translations for song lyrics,
 * preserving emotional nuance, poetic metaphors, and natural Indonesian phrasing.
 */
export function refineLyricTranslation(original: string, translated: string): string {
  if (!translated || !original) return translated || original;
  let t = translated.trim();
  const o = original.toLowerCase();

  // Strip accidental leftover tags like "[0]"
  t = t.replace(/^\[\d+\]\s*/, '');

  // 1. Music / Heartbeat Metaphors
  if (o.includes('beats for you') || o.includes('beat for you')) {
    t = t.replace(/ini cocok untuk (anda|kamu)/gi, 'berdetak untukmu');
    t = t.replace(/cocok untuk (anda|kamu)/gi, 'berdetak untukmu');
    t = t.replace(/mengalahkanmu/gi, 'berdetak untukmu');
  }

  if (o.includes('turn me up')) {
    t = t.replace(/bangkitkan aku/gi, 'keraskan suaraku');
    t = t.replace(/nyalakan aku/gi, 'keraskan suaraku');
  }

  if (o.includes('feel low') || o.includes('feeling low')) {
    t = t.replace(/merasa rendah/gi, 'merasa sedih');
    t = t.replace(/merasa murung/gi, 'merasa terpuruk');
  }

  if (o.includes('feel high') || o.includes('feeling high')) {
    t = t.replace(/merasa tinggi/gi, 'merasa melayang bahagia');
  }

  if (o.includes("heart's a stereo") || o.includes('heart is a stereo')) {
    t = t.replace(/hatiku stereo/gi, 'hatiku bagai stereo');
  }

  if (o.includes('every note') && t.includes('larangan')) {
    t = t.replace(/larangan/gi, 'nada');
  }

  // 2. Party & Dance Slang
  if (o.includes('hit the floor')) {
    t = t.replace(/memukul lantai/gi, 'ke lantai dansa');
    t = t.replace(/menabrak lantai/gi, 'ke lantai dansa');
  }

  if (o.includes('take a shot')) {
    t = t.replace(/mengambil tembakan/gi, 'minum segelas');
  }

  if (o.includes('drop it low')) {
    t = t.replace(/jatuhkan rendah/gi, 'bergoyanglah');
  }

  if (o.includes('put your hands up')) {
    t = t.replace(/letakkan tanganmu di atas/gi, 'angkat tanganmu');
  }

  // 3. Romantic / Emotional Phrasing
  if (o.includes('for all we know')) {
    t = t.replace(/sejauh yang kita tahu,?\s*/gi, 'siapa tahu, ');
    t = t.replace(/kita mungkin tidak akan mendapatkannya besok/gi, 'mungkin kita tak punya hari esok');
  }

  if (o.includes('all of you') && (o.includes('want') || o.includes('love') || o.includes('need'))) {
    t = t.replace(/kalian semua/gi, 'dirimu seutuhnya');
    t = t.replace(/semua dari kalian/gi, 'dirimu seutuhnya');
  }

  if (o.includes('take you home')) {
    t = t.replace(/membawamu pulang/gi, 'mengajakmu pulang');
  }

  if (o.includes('hold you down')) {
    t = t.replace(/menahanmu/gi, 'selalu ada untukmu');
  }

  if (o.includes('fall for you')) {
    t = t.replace(/jatuh untukmu/gi, 'jatuh cinta padamu');
  }

  // 4. Soften overly robotic/bureaucratic pronouns to natural song lyrics
  t = t.replace(/\bAnda\b/g, 'kamu');
  t = t.replace(/\banda\b/g, 'kamu');
  t = t.replace(/\bSaya\b/g, 'Aku');
  t = t.replace(/\bsaya\b/g, 'aku');

  // Capitalize first letter cleanly
  if (t.length > 0) {
    t = t.charAt(0).toUpperCase() + t.slice(1);
  }

  return t;
}

/**
 * Fallback to MyMemory translation memory (human crowdsourced) for individual lines
 */
async function fetchMyMemoryLine(text: string, targetLang: TranslationLang = 'id'): Promise<string | null> {
  try {
    const url = `https://api.mymemory.translated.net/get?q=${encodeURIComponent(text)}&langpair=en|${encodeURIComponent(targetLang)}`;
    const resp = await fetch(url, { signal: AbortSignal.timeout(3000) });
    if (!resp.ok) return null;
    const data = await resp.json();
    const result = data.responseData?.translatedText;
    return typeof result === 'string' && result.trim() ? result.trim() : null;
  } catch {
    return null;
  }
}

/**
 * Fetches or generates contextual translations for lyrics lines (`id` or `en`).
 * Strictly maintains 1:1 indexed line alignment so lines never shift or desync.
 */
export async function getOrFetchTranslation(
  trackId: string,
  lines: Array<{ text: string }> | string[],
  targetLang: TranslationLang = 'id'
): Promise<string[]> {
  if (!trackId || !lines || lines.length === 0) return [];

  const lang: TranslationLang = targetLang === 'en' ? 'en' : 'id';
  const rawTexts = lines.map((l) => (typeof l === 'string' ? l : l.text || ''));

  // 1. Check memory / persistent cache
  const cached = getCachedTranslation(trackId, lang);
  if (cached && cached.length === rawTexts.length) {
    return cached;
  }

  // 2. Check deduplication for in-flight requests
  const flightKey = buildCacheKey(trackId, lang);
  if (IN_FLIGHT.has(flightKey)) {
    return IN_FLIGHT.get(flightKey)!;
  }

  const fetchPromise = (async () => {
    try {
      const cleanedTexts = rawTexts.map((raw) => cleanLyricForTranslation(raw));
      const nonEmptyCount = cleanedTexts.filter(Boolean).length;
      const translatedResult: string[] = new Array(rawTexts.length).fill('');
      let translatedCount = 0;
      let anyChunkFailed = false;

      // Prefer native Rust HTTP client inside Tauri to bypass Android/WebView CORS restrictions
      if (typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window) {
        try {
          const nativeLines = await invoke<string[]>('translate_lyrics', {
            lines: cleanedTexts,
            targetLang: lang
          });
          if (Array.isArray(nativeLines) && nativeLines.length === rawTexts.length) {
            for (let idx = 0; idx < rawTexts.length; idx++) {
              const raw = rawTexts[idx];
              const cleaned = cleanedTexts[idx];
              const tr = (nativeLines[idx] || '').trim();
              if (!cleaned) {
                translatedResult[idx] = raw;
              } else if (tr && tr.toLowerCase() !== cleaned.toLowerCase()) {
                translatedCount++;
                translatedResult[idx] = lang === 'id' ? refineLyricTranslation(raw, tr) : tr;
              } else {
                translatedResult[idx] = tr ? (lang === 'id' ? refineLyricTranslation(raw, tr) : tr) : raw;
              }
            }
            if (nonEmptyCount === 0 || translatedCount >= Math.max(1, Math.floor(nonEmptyCount * 0.5))) {
              saveCachedTranslation(trackId, translatedResult, lang);
            }
            return translatedResult;
          }
        } catch (nativeErr) {
          console.warn('[lyricsTranslate] Native Rust translate failed, falling back to fetch:', nativeErr);
        }
      }

      const CHUNK_SIZE = 20;

      for (let i = 0; i < rawTexts.length; i += CHUNK_SIZE) {
        const chunkIndices: number[] = [];
        const chunkLines: string[] = [];

        for (let j = i; j < Math.min(i + CHUNK_SIZE, rawTexts.length); j++) {
          const raw = rawTexts[j];
          const cleaned = cleanedTexts[j];
          if (cleaned) {
            chunkIndices.push(j);
            chunkLines.push(`[${j}] ${cleaned}`);
          } else {
            translatedResult[j] = raw;
          }
        }

        if (chunkLines.length === 0) continue;

        try {
          const query = chunkLines.join('\n');
          const resp = await fetch(
            `https://translate.googleapis.com/translate_a/single?client=gtx&sl=auto&tl=${encodeURIComponent(lang)}&dt=t`,
            {
              method: 'POST',
              headers: {
                'Content-Type': 'application/x-www-form-urlencoded; charset=UTF-8'
              },
              body: new URLSearchParams({ q: query }),
              signal: AbortSignal.timeout(6000)
            }
          );

          if (!resp.ok) {
            throw new Error(`Google Translate status ${resp.status}`);
          }

          const data = await resp.json();
          let translatedFullText = '';
          if (Array.isArray(data) && Array.isArray(data[0])) {
            for (const item of data[0]) {
              if (item && typeof item[0] === 'string') {
                translatedFullText += item[0];
              }
            }
          }

          const regex = /\[(\d+)\]\s*([^\n\[]+)/g;
          let match: RegExpExecArray | null;
          const foundIndices = new Set<number>();

          while ((match = regex.exec(translatedFullText)) !== null) {
            const idx = parseInt(match[1], 10);
            if (idx >= 0 && idx < rawTexts.length) {
              foundIndices.add(idx);
              translatedCount++;
              const rawTrans = match[2].trim();
              translatedResult[idx] = lang === 'id' ? refineLyricTranslation(rawTexts[idx], rawTrans) : rawTrans;
            }
          }

          for (const idx of chunkIndices) {
            if (!foundIndices.has(idx)) {
              const cleaned = cleanLyricForTranslation(rawTexts[idx]);
              const myMem = await fetchMyMemoryLine(cleaned, lang);
              if (myMem) {
                translatedCount++;
                translatedResult[idx] = lang === 'id' ? refineLyricTranslation(rawTexts[idx], myMem) : myMem;
              } else {
                anyChunkFailed = true;
                translatedResult[idx] = rawTexts[idx];
              }
            }
          }
        } catch (chunkErr) {
          console.warn('[lyricsTranslate] Chunk batch failed, falling back:', chunkErr);
          anyChunkFailed = true;
          for (const idx of chunkIndices) {
            if (!translatedResult[idx]) {
              translatedResult[idx] = rawTexts[idx];
            }
          }
        }
      }

      for (let k = 0; k < rawTexts.length; k++) {
        if (translatedResult[k] === undefined || translatedResult[k] === null) {
          translatedResult[k] = rawTexts[k];
        }
      }

      if (
        (nonEmptyCount === 0 || (translatedCount >= Math.max(1, Math.floor(nonEmptyCount * 0.5)) && !anyChunkFailed)) &&
        translatedResult.length === rawTexts.length
      ) {
        saveCachedTranslation(trackId, translatedResult, lang);
      }
      return translatedResult;
    } finally {
      IN_FLIGHT.delete(flightKey);
    }
  })();

  IN_FLIGHT.set(flightKey, fetchPromise);
  return fetchPromise;
}

type OffsetListener = (trackId: string, offset: number) => void;
const offsetListeners = new Set<OffsetListener>();

function clampOffset(seconds: number): number {
  if (!Number.isFinite(seconds)) return 0;
  const rounded = Math.round(seconds * 2) / 2;
  return Math.max(-10, Math.min(10, rounded));
}

/**
 * Returns the index of the active lyric line for a playback position.
 * Positive offset = lyrics earlier (audio leads), matching the existing UI semantics.
 */
export function findActiveLyricIndex(lines: { start_secs?: number; start_time?: number }[], positionSecs: number, offsetSecs = 0): number {
  if (!lines || lines.length === 0) return -1;
  const pos = positionSecs + offsetSecs;
  let lo = 0;
  let hi = lines.length - 1;
  let idx = -1;
  while (lo <= hi) {
    const mid = (lo + hi) >> 1;
    const t = lines[mid].start_secs ?? lines[mid].start_time ?? 0;
    if (pos >= t) {
      idx = mid;
      lo = mid + 1;
    } else {
      hi = mid - 1;
    }
  }
  return idx;
}

function loadOffsetMap(): Record<string, number> {
  const raw = loadJSON<Record<string, number>>(OFFSET_KEY);
  return raw && typeof raw === 'object' && !Array.isArray(raw) ? raw : {};
}

/** Return per-track lyrics sync offset in seconds (clamped [-10, 10], 0.5s step). */
export function getLyricsOffset(trackId?: string | null): number {
  if (!trackId) return 0;
  const val = loadOffsetMap()[trackId];
  return typeof val === 'number' ? clampOffset(val) : 0;
}

/** Persist per-track lyrics sync offset (rounded to 0.5s, clamped [-10, 10]) and notify listeners. */
export function setLyricsOffset(trackId: string, seconds: number): number {
  const next = clampOffset(seconds);
  if (!trackId) return next;
  const map = loadOffsetMap();
  delete map[trackId];
  if (next !== 0) {
    map[trackId] = next;
  }
  const keys = Object.keys(map);
  if (keys.length > 200) {
    for (const oldKey of keys.slice(0, keys.length - 200)) {
      delete map[oldKey];
    }
  }
  saveJSON(OFFSET_KEY, map);
  offsetListeners.forEach((fn) => fn(trackId, next));
  return next;
}

/** Adjust per-track lyrics sync offset by `delta` seconds. */
export function adjustLyricsOffset(trackId: string, delta: number): number {
  return setLyricsOffset(trackId, getLyricsOffset(trackId) + delta);
}

/** Subscribe to per-track lyrics sync offset updates. */
export function subscribeLyricsOffset(fn: OffsetListener): () => void {
  offsetListeners.add(fn);
  return () => {
    offsetListeners.delete(fn);
  };
}
