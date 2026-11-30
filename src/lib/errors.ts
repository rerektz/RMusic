// Centralized user-facing error translation & retry utilities.
//
// Backend (Rust) errors arrive as raw strings such as:
//   "extraction error: deobfuscation error: could not extract sig fn name"
// Showing those verbatim to a listener is useless and looks broken. This module
// maps known failure classes to short, actionable messages while preserving the
// raw text for the console / diagnostics panel.

export type ErrorKind =
  | 'network'
  | 'youtube-degraded'
  | 'unavailable'
  | 'auth'
  | 'rate-limit'
  | 'storage'
  | 'audio-device'
  | 'format'
  | 'cancelled'
  | 'unknown';

export interface FriendlyError {
  kind: ErrorKind;
  title: string;
  /** Short message safe to show in a toast. */
  message: string;
  /** Longer explanation for the error card / diagnostics. */
  detail: string;
  /** Whether retrying the same operation has a reasonable chance of success. */
  recoverable: boolean;
  /** Suggested next action, if any. */
  action?: { label: string; kind: 'retry' | 'settings' | 'login' | 'downloads' | 'offline' };
  raw: string;
}

interface Rule {
  kind: ErrorKind;
  /** Case-insensitive substrings that identify this failure class. */
  match: string[];
  title: string;
  message: string;
  detail: string;
  recoverable: boolean;
  action?: FriendlyError['action'];
}

// Order matters: the first matching rule wins, so put the most specific
// patterns at the top. Generic "error" patterns must stay at the bottom.
const RULES: Rule[] = [
  {
    kind: 'youtube-degraded',
    match: [
      'could not extract sig fn name',
      'deobfuscation error',
      'extract_deobf',
      'could not deobfuscate',
      'no deobfuscator',
      'sig fn',
      'nsig'
    ],
    title: 'Sumber YouTube sedang bermasalah',
    message: 'YouTube baru mengubah sistem internalnya. Coba lagi beberapa saat lagi.',
    detail:
      'Aplikasi gagal membuka kunci tautan audio YouTube karena format player YouTube berubah. ' +
      'Ini masalah di sisi YouTube, bukan pada perangkat atau playlist kamu. ' +
      'Lagu yang sudah kamu unduh ke perangkat tetap bisa diputar lewat menu Offline.',
    recoverable: true,
    action: { label: 'Buka Offline', kind: 'offline' }
  },
  {
    kind: 'rate-limit',
    match: ['429', 'too many requests', 'rate limit', 'rate-limit', 'quota exceeded'],
    title: 'Terlalu banyak permintaan',
    message: 'YouTube membatasi permintaan sementara. Tunggu sebentar lalu coba lagi.',
    detail:
      'Terlalu banyak permintaan ke YouTube dalam waktu singkat. Biasanya pulih sendiri dalam 1–5 menit.',
    recoverable: true
  },
  {
    kind: 'auth',
    match: [
      'unauthorized',
      '401',
      'not logged in',
      'login required',
      'cookie string is empty',
      'belum login',
      'sesi login',
      'sesi cookie',
      'kedaluwarsa',
      'sapisid',
      'oauth',
      'sign in to confirm'
    ],
    title: 'Sesi YouTube bermasalah',
    message: 'Sesi akun YouTube kamu perlu diperbarui. Coba masuk ulang.',
    detail:
      'Akun YouTube belum tersambung atau sesinya sudah kedaluwarsa. ' +
      'Masuk ulang lewat Settings → Akun YouTube untuk menyegarkan sesi.',
    recoverable: false,
    action: { label: 'Masuk ulang', kind: 'login' }
  },
  {
    kind: 'unavailable',
    match: [
      'video unavailable',
      'not available',
      'unavailable',
      'removed',
      'private video',
      'copyright',
      'has been blocked',
      'age-restricted',
      'age restricted',
      'sign in to confirm your age',
      'region'
    ],
    title: 'Lagu tidak bisa diputar',
    message: 'Lagu ini tidak tersedia di YouTube (dihapus, privat, atau dibatasi wilayah).',
    detail:
      'YouTube menolak menyediakan audio untuk lagu ini. Kemungkinan penyebabnya: video sudah dihapus, ' +
      'disetel privat, diblokir hak cipta, atau dibatasi untuk wilayah kamu.',
    recoverable: false
  },
  {
    kind: 'network',
    match: [
      'network',
      'dns',
      'connection refused',
      'connection reset',
      'timed out',
      'timeout',
      'failed to fetch',
      'could not connect',
      'no internet',
      'offline',
      'temporarily unavailable',
      'unreachable',
      'broken pipe',
      'econnreset',
      'enotfound',
      'socket'
    ],
    title: 'Koneksi internet bermasalah',
    message: 'Tidak bisa menghubungi server. Periksa koneksi internet kamu.',
    detail:
      'Permintaan ke server gagal karena jaringan tidak tersedia atau terputus di tengah jalan. ' +
      'Periksa Wi-Fi/data seluler, lalu coba lagi.',
    recoverable: true
  },
  {
    kind: 'storage',
    match: [
      'no space',
      'disk full',
      'storage',
      'permission denied',
      'access denied',
      'os error 13',
      'os error 28',
      'read-only',
      'save_to_disk failed',
      'failed to create',
      'fileprovider',
      'eacces'
    ],
    title: 'Penyimpanan bermasalah',
    message: 'Tidak bisa menyimpan ke penyimpanan. Cek ruang kosong dan izin akses.',
    detail:
      'Operasi tulis ke penyimpanan gagal. Kemungkinan penyebabnya: ruang penyimpanan habis, ' +
      'izin akses file belum diberikan, atau folder tujuan tidak bisa ditulis.',
    recoverable: true,
    action: { label: 'Pengaturan', kind: 'settings' }
  },
  {
    kind: 'audio-device',
    match: [
      'audio thread terminated',
      'no output device',
      'device not found',
      'alsa',
      'audio device',
      'aaudio',
      'wasapi',
      'output stream',
      'sink'
    ],
    title: 'Perangkat audio bermasalah',
    message: 'Perangkat audio tidak merespons. Coba cabut-pasang headset atau restart app.',
    detail:
      'App tidak bisa membuka jalur keluar audio. Ini biasa terjadi setelah headset/Bluetooth ' +
      'dicabut saat musik diputar, atau setelah berpindah antar perangkat audio.',
    recoverable: true
  },
  {
    kind: 'format',
    match: [
      'invalid mime',
      'invalid audio format',
      'invalid video format',
      'unsupported codec',
      'decode',
      'symphonia',
      'no audio content length',
      'invalid data',
      'could not parse url',
      'neither url or cipher'
    ],
    title: 'Format audio tidak didukung',
    message: 'Format audio lagu ini tidak bisa dimainkan di perangkat ini.',
    detail:
      'Stream yang diberikan YouTube memakai format atau codec yang tidak didukung. ' +
      'Coba putar lewat jalur lain, atau unduh lagu tersebut untuk pemutaran offline.',
    recoverable: false
  },
  {
    kind: 'cancelled',
    match: ['superseded', 'aborted', 'cancelled', 'canceled', 'interrupted by user'],
    title: 'Dibatalkan',
    message: 'Permintaan sebelumnya dibatalkan.',
    detail: 'Operasi dibatalkan karena ada permintaan yang lebih baru. Ini bukan kesalahan.',
    recoverable: false
  }
];

/** Turn any thrown value into a stable string for matching. */
export function rawErrorString(err: unknown): string {
  if (err == null) return '';
  if (typeof err === 'string') return err;
  if (err instanceof Error) return err.message || String(err);
  if (typeof err === 'object') {
    const anyErr = err as Record<string, unknown>;
    if (typeof anyErr.message === 'string') return anyErr.message;
    try {
      return JSON.stringify(err);
    } catch {
      return String(err);
    }
  }
  return String(err);
}

/**
 * Classify an error and produce a user-facing description.
 * Never throws: unknown errors degrade to a generic message.
 */
export function humanizeError(err: unknown, context?: string): FriendlyError {
  const raw = rawErrorString(err);
  const lower = raw.toLowerCase();

  for (const rule of RULES) {
    if (rule.match.some((needle) => lower.includes(needle))) {
      return {
        kind: rule.kind,
        title: rule.title,
        message: rule.message,
        detail: rule.detail,
        recoverable: rule.recoverable,
        action: rule.action,
        raw
      };
    }
  }

  const suffix = context ? ` saat ${context}` : '';
  return {
    kind: 'unknown',
    title: 'Terjadi kesalahan',
    message: `Something went wrong${suffix}. Try again.`,
    detail: raw
      ? `Detail teknis:\n${raw}`
      : 'Tidak ada detail teknis yang tersedia untuk kesalahan ini.',
    recoverable: true,
    raw
  };
}

/** Convenience: just the toast-safe message. */
export function errorMessage(err: unknown, context?: string): string {
  return humanizeError(err, context).message;
}

// ---------------------------------------------------------------------------
// Retry with exponential backoff
// ---------------------------------------------------------------------------

export interface RetryOptions {
  /** Total attempts including the first one. */
  attempts?: number;
  /** Initial delay in ms, doubled after each failure. */
  baseDelayMs?: number;
  /** Upper bound for a single wait. */
  maxDelayMs?: number;
  /** Return false to stop immediately (e.g. non-recoverable error classes). */
  shouldRetry?: (err: unknown, attempt: number) => boolean;
  /** Called before each wait, useful for progress UI. */
  onRetry?: (err: unknown, attempt: number, delayMs: number) => void;
  /** Abort signal to cancel pending waits. */
  signal?: AbortSignal;
}

function sleep(ms: number, signal?: AbortSignal): Promise<void> {
  return new Promise((resolve, reject) => {
    if (signal?.aborted) {
      reject(new DOMException('aborted', 'AbortError'));
      return;
    }
    const timer = setTimeout(() => {
      signal?.removeEventListener('abort', onAbort);
      resolve();
    }, ms);
    const onAbort = () => {
      clearTimeout(timer);
      reject(new DOMException('aborted', 'AbortError'));
    };
    signal?.addEventListener('abort', onAbort, { once: true });
  });
}

/**
 * Run an async operation, retrying transient failures with exponential backoff.
 *
 * Non-recoverable error classes (auth, unavailable, format) abort after the
 * first attempt unless `shouldRetry` overrides it, so we never spam YouTube
 * with requests that are guaranteed to fail again.
 */
export async function withRetry<T>(
  fn: (attempt: number) => Promise<T>,
  options: RetryOptions = {}
): Promise<T> {
  const {
    attempts = 3,
    baseDelayMs = 600,
    maxDelayMs = 8000,
    shouldRetry,
    onRetry,
    signal
  } = options;

  let lastErr: unknown;
  for (let attempt = 1; attempt <= attempts; attempt++) {
    try {
      return await fn(attempt);
    } catch (err) {
      lastErr = err;
      if (signal?.aborted) throw err;

      const retryable = shouldRetry
        ? shouldRetry(err, attempt)
        : humanizeError(err).recoverable;

      // Backend caps already spent the full wait budget; retrying a timeout only doubles the hang.
      const alreadyTimedOut = rawErrorString(err).toLowerCase().includes('timeout');

      if (!retryable || alreadyTimedOut || attempt === attempts) break;

      // Jitter avoids synchronized retries when several tracks fail together.
      const backoff = Math.min(baseDelayMs * 2 ** (attempt - 1), maxDelayMs);
      const delay = Math.round(backoff * (0.75 + Math.random() * 0.5));
      onRetry?.(err, attempt, delay);
      await sleep(delay, signal);
    }
  }
  throw lastErr;
}
