import { invoke } from '@tauri-apps/api/core';
import type { TrackInfo, ResolvedStream } from '../types';

export interface AudioFormatInfo {
  isFlac: boolean;
  badgeLabel: string;
  pillSubtext: string;
  codecLabel: string;
  sampleRate: string;
  bitrate: string;
  dotColorClass: string;
  codecColorClass: string;
}

export function getTrackAudioInfo(
  track: TrackInfo | null | undefined,
  stream?: ResolvedStream | null
): AudioFormatInfo {
  // Only genuine local lossless files or streams explicitly tagged as FLAC/WAV are lossless.
  // YouTube Music streams are AAC or Opus and are NEVER lossless.
  const isLocalTrack = Boolean(
    track?.id?.startsWith('local_') ||
    stream?.is_local ||
    track?.id?.toLowerCase().endsWith('.flac') ||
    track?.id?.toLowerCase().endsWith('.wav')
  );

  const isFlac = isLocalTrack && Boolean(
    track?.id?.toLowerCase().endsWith('.flac') ||
    track?.id?.toLowerCase().endsWith('.wav') ||
    stream?.mime_hint === 'flac' ||
    stream?.mime_hint === 'wav'
  );

  if (isFlac) {
    return {
      isFlac: true,
      badgeLabel: 'HI-RES LOSSLESS',
      pillSubtext: '24-bit / 48kHz FLAC',
      codecLabel: 'FLAC (Free Lossless Audio Codec)',
      sampleRate: '48,000 Hz / 24-bit Lossless',
      bitrate: '~920 kbps (Lossless Master)',
      dotColorClass: 'bg-emerald-400',
      codecColorClass: 'text-emerald-400'
    };
  }

  // Accurate YouTube Music stream formatting
  const kbps = stream?.bitrate && stream.bitrate > 0
    ? Math.round(stream.bitrate / 1000)
    : 128;
  const isHigh = kbps >= 192;
  const mime = stream?.mime_hint?.toLowerCase() || 'm4a';
  const isOpus = mime.includes('webm') || mime.includes('opus') || stream?.itag === 251;
  const codecName = isOpus ? 'Opus' : 'AAC-LC';

  return {
    isFlac: false,
    badgeLabel: isHigh ? `${codecName} HIGH QUALITY` : `${codecName} STANDARD`,
    pillSubtext: `${kbps} kbps • ${isOpus ? '48kHz' : '44.1kHz'}`,
    codecLabel: isOpus ? 'Opus (YouTube Audio)' : 'AAC-LC (YouTube Audio)',
    sampleRate: isOpus ? '48,000 Hz / 16-bit' : '44,100 Hz / 16-bit',
    bitrate: `${kbps} kbps (YouTube HQ Stream)`,
    dotColorClass: isHigh ? 'bg-amber-400' : 'bg-cyan-400',
    codecColorClass: isHigh ? 'text-amber-400' : 'text-cyan-400'
  };
}

export function getHighResCoverUrl(
  url: string | null | undefined,
  variant: 'thumb' | 'card' | 'full' = 'full'
): string {
  if (!url) return '';
  const px = variant === 'thumb' ? 160 : variant === 'card' ? 360 : 800;
  if (url.includes('googleusercontent.com') || url.includes('ggpht.com')) {
    return url
      .replace(/=w\d+-h\d+[^?]*/, `=w${px}-h${px}-l90-rj`)
      .replace(/=s\d+[^?]*/, `=s${px}-c-k-c0x00ffffff-no-rj`);
  }
  if (url.includes('ytimg.com')) {
    if (variant === 'thumb') {
      return url.replace(/\/(maxresdefault|hqdefault|default)\.jpg/, '/mqdefault.jpg');
    }
    if (variant === 'card') {
      return url.replace(/\/(maxresdefault|mqdefault|default)\.jpg/, '/hqdefault.jpg');
    }
    if (url.includes('/hqdefault.jpg') || url.includes('/mqdefault.jpg') || url.includes('/default.jpg')) {
      return url.replace(/\/(hqdefault|mqdefault|default)\.jpg/, '/maxresdefault.jpg');
    }
  }
  return url;
}

export function requestAndroidAudioPermission(): Promise<boolean> {
  if (typeof window === 'undefined') return Promise.resolve(true);
  const bridge = window.AndroidMediaBridge;
  if (!bridge?.requestAudioPermission) return Promise.resolve(true);
  if (bridge.hasAudioPermission?.()) return Promise.resolve(true);

  return new Promise((resolve) => {
    const win = window;
    if (win.__onAndroidAudioPermissionResult) {
      try { win.__onAndroidAudioPermissionResult(false); } catch {}
    }
    const timer = setTimeout(() => {
      delete win.__onAndroidAudioPermissionResult;
      resolve(Boolean(bridge.hasAudioPermission?.()));
    }, 60000);
    win.__onAndroidAudioPermissionResult = (granted: boolean) => {
      clearTimeout(timer);
      delete win.__onAndroidAudioPermissionResult;
      resolve(Boolean(granted));
    };
    bridge.requestAudioPermission();
  });
}

export function openAndroidPermissionSettings() {
  if (typeof window === 'undefined') return;
  window.AndroidMediaBridge?.openAppSettings?.();
}

export async function pickFolderUniversal(): Promise<string | null> {
  if (typeof window !== 'undefined') {
    const bridge = window.AndroidMediaBridge;
    if (bridge?.pickAudioFolder) {
      return new Promise((resolve) => {
        const win = window;
        if (win.__onAndroidFolderPicked) {
          try { win.__onAndroidFolderPicked(null); } catch {}
        }
        const timer = setTimeout(() => {
          delete win.__onAndroidFolderPicked;
          resolve(null);
        }, 120000);
        win.__onAndroidFolderPicked = (path: string | null) => {
          clearTimeout(timer);
          delete win.__onAndroidFolderPicked;
          resolve(path && path.trim() ? path : null);
        };
        bridge.pickAudioFolder();
      });
    }
  }
  return invoke<string | null>('pick_folder');
}
