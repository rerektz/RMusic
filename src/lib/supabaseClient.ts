import { createClient } from '@supabase/supabase-js';

export const SUPABASE_URL = 'https://emflmyepccgjvbwcgdyj.supabase.co';
export const SUPABASE_PUBLISHABLE_KEY = 'sb_publishable_Ppeu9sh4Dk6hikGIASlPnA_VEf7xP-y';

export const supabase = createClient(SUPABASE_URL, SUPABASE_PUBLISHABLE_KEY, {
  auth: {
    persistSession: true,
    autoRefreshToken: true,
    detectSessionInUrl: false,
  },
});

const VIRTUAL_DOMAIN = 'rmusic.app';

/**
 * Normalize a user-provided username for virtual email mapping.
 * Allows lowercase ASCII letters, digits, `.`, `_`, and `-` (3..30 chars).
 */
export function normalizeUsername(raw: string): string {
  const cleaned = raw.trim().toLowerCase().replace(/\s+/g, '');
  if (!/^[a-z0-9._-]{3,30}$/.test(cleaned)) {
    throw new Error('Username harus 3–30 karakter (huruf, angka, titik, garis bawah, atau strip).');
  }
  return cleaned;
}

export function usernameToEmail(username: string): string {
  return `${normalizeUsername(username)}@${VIRTUAL_DOMAIN}`;
}

export function emailToUsername(email?: string | null): string {
  if (!email) return '';
  const suffix = `@${VIRTUAL_DOMAIN}`;
  return email.toLowerCase().endsWith(suffix) ? email.slice(0, -suffix.length) : email;
}
