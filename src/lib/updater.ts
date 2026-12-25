// Auto-update check, Mihon-style: poll the GitHub release's latest.json on
// startup (throttled to once/day). Desktop installs in-place via the Tauri
// updater plugin; Android has no updater plugin, so it opens the APK asset
// in the browser and Android's own installer takes it from there.
import { check } from '@tauri-apps/plugin-updater';
import { relaunch } from '@tauri-apps/plugin-process';
import { getVersion } from '@tauri-apps/api/app';
import { invoke } from '@tauri-apps/api/core';

const LATEST_URL = 'https://github.com/rerektz/player/releases/latest/download/latest.json';
const CHECK_KEY = 'rmusic_update_check_at';
const CHECK_INTERVAL_MS = 24 * 60 * 60 * 1000;

export interface UpdateInfo {
  version: string;
  notes: string;
  /** True when installation already started automatically (desktop). */
  auto: boolean;
  apply: () => Promise<void>;
  close: () => Promise<void>;
}

function isNewer(remote: string, current: string): boolean {
  const a = remote.split('.').map((n) => parseInt(n, 10) || 0);
  const b = current.split('.').map((n) => parseInt(n, 10) || 0);
  for (let i = 0; i < Math.max(a.length, b.length); i++) {
    if ((a[i] ?? 0) > (b[i] ?? 0)) return true;
    if ((a[i] ?? 0) < (b[i] ?? 0)) return false;
  }
  return false;
}

export async function checkForUpdates(manual = false): Promise<UpdateInfo | null> {
  try {
    const last = Number(localStorage.getItem(CHECK_KEY) || 0);
    if (!manual && Date.now() - last < CHECK_INTERVAL_MS) return null;
    localStorage.setItem(CHECK_KEY, String(Date.now()));
  } catch { /* storage unavailable: still check */ }

  try {
    if (/Android/i.test(navigator.userAgent)) {
      const res = await fetch(LATEST_URL, { signal: AbortSignal.timeout(15000) });
      if (!res.ok) return null;
      const data = await res.json();
      const version = String(data.version || '');
      const androidUrl = data.android?.url as string | undefined;
      if (!version || !androidUrl) return null;
      if (!isNewer(version, await getVersion())) return null;
      return {
        version,
        notes: String(data.notes || ''),
        auto: false,
        apply: async () => { await invoke('open_external_url', { url: androidUrl }); },
        close: async () => {},
      };
    }

    const update = await check({ timeout: 15000 });
    if (!update) return null;
    const info: UpdateInfo = {
      version: update.version,
      notes: update.body || '',
      auto: true,
      apply: async () => {
        await update.downloadAndInstall();
        await relaunch();
      },
      close: async () => { await update.close(); },
    };
    // Desktop: install immediately (quiet NSIS + auto-restart in the plugin);
    // fall back to the manual button if the download/install fails.
    update.downloadAndInstall()
      .then(() => relaunch().catch(() => {}))
      .catch(() => { info.auto = false; });
    return info;
  } catch {
    return null;
  }
}
