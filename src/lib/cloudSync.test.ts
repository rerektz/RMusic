import { describe, expect, it } from 'vitest';
import { emailToUsername, normalizeUsername, usernameToEmail } from './supabaseClient';

describe('supabaseClient username mapping', () => {
  it('normalizes valid usernames and maps to virtual email', () => {
    expect(normalizeUsername('  Budi_01 ')).toBe('budi_01');
    expect(usernameToEmail('Budi.Test-1')).toBe('budi.test-1@rmusic.app');
    expect(emailToUsername('budi.test-1@rmusic.app')).toBe('budi.test-1');
  });

  it('rejects too-short or invalid usernames', () => {
    expect(() => normalizeUsername('ab')).toThrow();
    expect(() => normalizeUsername('user@name')).toThrow();
    expect(() => normalizeUsername('bad/name')).toThrow();
  });

  it('returns empty or fallback for non-virtual emails', () => {
    expect(emailToUsername(null)).toBe('');
    expect(emailToUsername('other@gmail.com')).toBe('other@gmail.com');
  });
});
