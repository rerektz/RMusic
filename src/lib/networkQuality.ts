// Per-network streaming quality ceiling (Wi-Fi vs cellular), resolved in the
// WebView so Android's Network Information API drives the switch automatically.
import { invoke } from '@tauri-apps/api/core';

export function isCellularNetwork(): boolean {
  const c = (navigator as any).connection;
  if (!c) return false;
  return c.type === 'cellular' || ['slow-2g', '2g', '3g'].includes(c.effectiveType);
}

export function resolveStreamingQuality(wifi: string, mobile: string): string {
  return isCellularNetwork() ? mobile : wifi;
}

// Applies the currently active quality ceiling to the Rust player.
export async function applyNetworkQuality(wifi: string, mobile: string) {
  await invoke('sync_player_settings', {
    audioQuality: resolveStreamingQuality(wifi, mobile),
    autoPrefetch: true
  });
}
