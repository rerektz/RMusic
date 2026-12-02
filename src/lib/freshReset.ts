const FRESH_RESET_KEY = 'rmusic_supabase_fresh_v1';

try {
  if (typeof localStorage !== 'undefined' && localStorage.getItem(FRESH_RESET_KEY) !== '1') {
    localStorage.clear();
    localStorage.setItem(FRESH_RESET_KEY, '1');
  }
} catch {
  // Ignore storage restrictions
}
