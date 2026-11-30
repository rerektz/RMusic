// Shared localStorage helpers. JSON read/write with quota+corruption guard,
// plus SSR/extension-safe no-op when localStorage is unavailable.

function safeStorage(): Storage | null {
  try {
    if (typeof localStorage === 'undefined') return null;
    return localStorage;
  } catch {
    return null;
  }
}

export function loadJSON<T>(key: string): T | null {
  const store = safeStorage();
  if (!store) return null;
  try {
    const raw = store.getItem(key);
    if (!raw) return null;
    return JSON.parse(raw) as T;
  } catch (e) {
    // Corrupted payload: treat as miss rather than crash the caller.
    console.warn('storage read failed', key, e);
    return null;
  }
}

export function saveJSON(key: string, value: unknown): void {
  const store = safeStorage();
  if (!store) return;
  try {
    store.setItem(key, JSON.stringify(value));
  } catch (e) {
    // Quota exceeded or serialization failed: keep running, but leave a trace.
    console.warn('storage write failed', key, e);
  }
}

export function loadString(key: string): string | null {
  const store = safeStorage();
  if (!store) return null;
  try {
    return store.getItem(key);
  } catch {
    return null;
  }
}

export function saveString(key: string, value: string): void {
  const store = safeStorage();
  if (!store) return;
  try {
    store.setItem(key, value);
  } catch {
    // Quota exceeded: fail silently.
  }
}

export function removeKey(key: string): void {
  const store = safeStorage();
  if (!store) return;
  try {
    store.removeItem(key);
  } catch {
    // ignore
  }
}
