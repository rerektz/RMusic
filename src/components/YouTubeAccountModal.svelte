<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import type { YtAccountSyncResult } from '../types';
  import { library } from '../library';
  import { clearSyncOutbox, syncYouTubeAccount } from '../lib/youtubeSync';
  import Icon from './Icon.svelte';
  import { errorMessage } from '../lib/errors';

  interface Props {
    onClose?: () => void;
    onShowToast: (msg: string) => void;
    onSyncComplete?: () => void;
    inline?: boolean;
  }

  // Module-level session cache: instant tab switching in Settings without infinite spinner
  let cachedStatus: YtAccountSyncResult | null = null;

  let { onClose = () => {}, onShowToast, onSyncComplete, inline = false }: Props = $props();

  let status = $state<YtAccountSyncResult | null>(cachedStatus);
  let isLoadingStatus = $state(cachedStatus === null);
  let isSyncing = $state(false);
  let hasOpenedLogin = $state(false);
  let showCookieFallback = $state(false);
  let manualCookie = $state('');

  async function connectWithCookie() {
    const trimmed = manualCookie.trim();
    if (!trimmed) {
      onShowToast('Paste your YouTube Music Cookie header first.');
      return;
    }
    isSyncing = true;
    try {
      await invoke<boolean>('yt_set_cookie', { cookie: trimmed });
      manualCookie = '';
      showCookieFallback = false;
      onShowToast('Cookie saved! Syncing account...');
      await triggerSync();
    } catch (e) {
      onShowToast(errorMessage(e, 'connecting cookie'));
      isSyncing = false;
    }
  }

  onMount(async () => {
    await checkStatus();

  });

  onDestroy(() => {
  });

  async function checkStatus() {
    if (!cachedStatus) {
      isLoadingStatus = true;
    }
    try {
      const res = await Promise.race([
        invoke<YtAccountSyncResult>('yt_get_status'),
        new Promise<never>((_, rej) => setTimeout(() => rej(new Error('Status timeout')), 35000))
      ]);
      cachedStatus = res;
      status = res;
    } catch (e) {
      if (!cachedStatus) {
        status = null;
        onShowToast(errorMessage(e, 'checking account status'));
      }
    } finally {
      isLoadingStatus = false;
    }
  }

  // --- STANDARD GOOGLE LOGIN (Direct Webview / Browser Window) ---
  async function startGoogleLogin() {
    hasOpenedLogin = true;
    if (window.AndroidMediaBridge) {
      window.AndroidMediaBridge.openYouTubeLogin();
      onShowToast('Opening Google sign-in...');
    } else {
      try {
        await invoke('open_yt_login_window');
        onShowToast('Google login window opened. Sign in to your account...');
      } catch (e) {
        onShowToast(errorMessage(e, 'opening sign-in window'));
      }
    }
  }

  async function confirmLogin() {
    isSyncing = true;
    onShowToast('Verifying Google sign-in session...');
    try {
      const ok = await invoke<boolean>('yt_confirm_login_window');
      if (!ok) {
        onShowToast('Sign-in incomplete: no active session found. Finish signing in, then try again.');
        isSyncing = false;
        return;
      }
      onShowToast('Session verified! Fetching playlists...');
      await triggerSync();
    } catch (e: any) {
      onShowToast(errorMessage(e, 'connecting account'));
      isSyncing = false;
    }
  }

  async function triggerSync() {
    isSyncing = true;
    try {
      const res = await Promise.race([
        syncYouTubeAccount(),
        new Promise<never>((_, rej) => setTimeout(() => rej(new Error('Sync timeout (35s)')), 35000))
      ]);
      status = res;
      if (res.logged_in) {
        const counts = library.mergeYouTubeSync({
          history: res.history,
          liked_tracks: res.liked_tracks,
          playlists: res.playlists
        });
        onShowToast(`Synced ${counts.playlistCount} playlists & ${counts.likedCount} liked songs.`);
        onSyncComplete?.();
      } else {
        onShowToast(
          res.auth_status === 'Expired'
            ? 'YouTube session expired. Please sign in again.'
            : 'Session not detected yet. Please try again.'
        );
      }
    } catch (e) {
      onShowToast(errorMessage(e, 'syncing data'));
    } finally {
      isSyncing = false;
    }
  }

  async function handleLogout() {
    try {
      await invoke('yt_logout');
      clearSyncOutbox();
      cachedStatus = null;
      status = null;
      hasOpenedLogin = false;
      onShowToast('Signed out of YouTube Music');
      await checkStatus();
    } catch (e) {
      onShowToast(errorMessage(e, 'signing out'));
    }
  }
</script>

<svelte:window onkeydown={(e) => !inline && e.key === 'Escape' && onClose()} />

<div class={inline ? "w-full" : "fixed inset-0 z-[60] flex items-center justify-center bg-black/80 backdrop-blur-md p-2 sm:p-4 animate-in fade-in select-none"}>
  <div class={inline ? "relative w-full rounded-2xl border border-white/[0.08] bg-[#101012]/80 p-3 sm:p-5 md:p-6 shadow-xl flex flex-col text-white" : "relative w-full max-w-lg rounded-3xl border border-white/[0.08] bg-[#101012] p-4 sm:p-6 shadow-2xl flex flex-col max-h-[90vh] overflow-hidden text-white animate-menu-open"}>
    <!-- HEADER -->
    <div class="flex items-center justify-between pb-3 sm:pb-4 border-b border-white/[0.08] shrink-0">
      <div class="flex items-center gap-2.5 sm:gap-3">
        <div class="w-8 h-8 sm:w-10 sm:h-10 rounded-xl sm:rounded-2xl bg-white/[0.08] border border-white/[0.08] flex items-center justify-center text-white shrink-0">
          <svg class="h-5 w-5 sm:h-6 sm:w-6" fill="currentColor" viewBox="0 0 24 24">
            <path d="M19.615 3.184c-3.604-.246-11.631-.245-15.23 0-3.897.266-4.356 2.62-4.385 8.816.029 6.185.484 8.549 4.385 8.816 3.6.245 11.626.246 15.23 0 3.897-.266 4.356-2.62 4.385-8.816zm-10.615 12.816v-8l8 3.993-8 4.007z"/>
          </svg>
        </div>
        <div class="min-w-0">
          <h2 class="text-sm sm:text-lg font-bold text-white tracking-tight truncate">YouTube Music Account</h2>
          <p class="text-[11px] sm:text-xs text-zinc-400 truncate">Sync personal playlists &amp; liked songs</p>
        </div>
      </div>
      {#if !inline}
        <button
          type="button"
          onclick={onClose}
          class="h-7 w-7 sm:h-8 sm:w-8 rounded-full bg-white/[0.06] hover:bg-white/[0.12] flex items-center justify-center text-zinc-400 hover:text-white transition-all shrink-0 cursor-pointer"
          aria-label="Close"
        >
          <Icon name="x" size={16} />
        </button>
      {/if}
    </div>

    <!-- BODY -->
    <div class="flex-1 overflow-y-auto py-3 sm:py-5 space-y-3.5 sm:space-y-4 text-xs no-scrollbar">
      {#if isLoadingStatus}
        <div class="py-12 flex flex-col items-center justify-center text-zinc-400 gap-3">
          <div class="h-6 w-6 animate-spin rounded-full border-2 border-white border-t-transparent"></div>
          <span>Checking account status...</span>
        </div>
      {:else if status?.logged_in}
        <!-- ALREADY LOGGED IN CARD -->
        <div class="p-3.5 sm:p-5 rounded-2xl bg-[#141416] border border-white/[0.08] space-y-3.5 sm:space-y-4">
          <div class="flex items-center justify-between">
            <div class="flex items-center gap-2">
              <span class="w-2.5 h-2.5 rounded-full bg-[#30d158] animate-pulse"></span>
              <span class="font-bold text-xs sm:text-sm text-white">Account Connected</span>
            </div>
            <span class="px-2.5 py-0.5 rounded-full bg-white/[0.08] text-zinc-200 font-mono text-[9px] sm:text-[10px]">
              {status.auth_method || 'Connected'}
            </span>
          </div>

          <div class="grid grid-cols-3 gap-2 sm:gap-2.5 pt-1 text-center">
            <div class="p-2 sm:p-3 rounded-xl bg-black/40 border border-white/[0.06]">
              <div class="text-base sm:text-xl font-black text-white">{status.playlists.length}</div>
              <div class="text-[10px] sm:text-[11px] text-zinc-400 mt-0.5">Playlists</div>
            </div>
            <div class="p-2 sm:p-3 rounded-xl bg-black/40 border border-white/[0.06]">
              <div class="text-base sm:text-xl font-black text-white">{status.liked_tracks.length}</div>
              <div class="text-[10px] sm:text-[11px] text-zinc-400 mt-0.5">Liked</div>
            </div>
            <div class="p-2 sm:p-3 rounded-xl bg-black/40 border border-white/[0.06]">
              <div class="text-base sm:text-xl font-black text-white">{status.history.length}</div>
              <div class="text-[10px] sm:text-[11px] text-zinc-400 mt-0.5">History</div>
            </div>
          </div>

          <div class="flex items-center gap-2 pt-1 sm:pt-2">
            <button
              type="button"
              disabled={isSyncing}
              onclick={triggerSync}
              class="flex-1 py-2.5 sm:py-3 px-3 sm:px-4 rounded-full bg-white hover:bg-zinc-200 text-black font-semibold text-xs flex items-center justify-center gap-1.5 sm:gap-2 transition-all active:scale-[0.98] disabled:opacity-50 cursor-pointer"
            >
              {#if isSyncing}
                <div class="h-3.5 w-3.5 animate-spin rounded-full border-2 border-black border-t-transparent"></div>
                <span>Syncing...</span>
              {:else}
                <Icon name="refresh" size={14} />
                <span>Sync Now</span>
              {/if}
            </button>
            <button
              type="button"
              onclick={handleLogout}
              class="py-2.5 sm:py-3 px-4 rounded-full bg-white/[0.06] hover:bg-rose-500/20 hover:text-rose-300 text-zinc-400 font-semibold text-xs transition-all active:scale-[0.98] cursor-pointer"
            >
              Sign Out
            </button>
          </div>
        </div>
      {:else}
        <!-- STANDARD GOOGLE LOGIN -->
        <div class="space-y-3 sm:space-y-4">
          <div class="p-4 sm:p-5 rounded-2xl bg-[#141416] border border-white/[0.08] space-y-4">
            <div class="flex items-start gap-3.5">
              <div class="w-10 h-10 rounded-2xl bg-white/[0.08] border border-white/[0.08] flex items-center justify-center shrink-0">
                <svg class="h-5 w-5" viewBox="0 0 24 24">
                  <path fill="#4285F4" d="M22.56 12.25c0-.78-.07-1.53-.2-2.25H12v4.26h5.92c-.26 1.37-1.04 2.53-2.21 3.31v2.77h3.57c2.08-1.92 3.28-4.74 3.28-8.09z"/>
                  <path fill="#34A853" d="M12 23c2.97 0 5.46-.98 7.28-2.66l-3.57-2.77c-.98.66-2.23 1.06-3.71 1.06-2.86 0-5.29-1.93-6.16-4.53H2.18v2.84C3.99 20.53 7.7 23 12 23z"/>
                  <path fill="#FBBC05" d="M5.84 14.09c-.22-.66-.35-1.36-.35-2.09s.13-1.43.35-2.09V7.06H2.18C1.43 8.55 1 10.22 1 12s.43 3.45 1.18 4.94l2.85-2.22.81-.63z"/>
                  <path fill="#EA4335" d="M12 5.38c1.62 0 3.06.56 4.21 1.64l3.15-3.15C17.45 2.09 14.97 1 12 1 7.7 1 3.99 3.47 2.18 7.06l3.66 2.84c.87-2.6 3.3-4.52 6.16-4.52z"/>
                </svg>
              </div>
              <div class="flex-1 min-w-0">
                <h3 class="text-sm sm:text-base font-bold text-white">Sign in with Google</h3>
                <p class="text-xs text-zinc-400 mt-1 leading-relaxed">
                  Connect your YouTube Music account to automatically sync playlists, liked songs, and recommendations.
                </p>
                {#if status?.auth_status === 'Expired'}
                  <p class="text-zinc-300 text-[11px] leading-relaxed mt-1">
                    Your previous session expired. Sign in again to reconnect your library.
                  </p>
                {/if}
              </div>
            </div>

            <!-- GOOGLE SIGN IN BUTTON -->
            <button
              type="button"
              disabled={isSyncing}
              onclick={startGoogleLogin}
              class="w-full py-3 px-4 rounded-full bg-white hover:bg-zinc-200 active:scale-[0.98] text-black font-semibold text-xs sm:text-sm flex items-center justify-center gap-2.5 transition-all cursor-pointer"
            >
              <svg class="h-4 w-4 shrink-0" viewBox="0 0 24 24">
                <path fill="#4285F4" d="M22.56 12.25c0-.78-.07-1.53-.2-2.25H12v4.26h5.92c-.26 1.37-1.04 2.53-2.21 3.31v2.77h3.57c2.08-1.92 3.28-4.74 3.28-8.09z"/>
                <path fill="#34A853" d="M12 23c2.97 0 5.46-.98 7.28-2.66l-3.57-2.77c-.98.66-2.23 1.06-3.71 1.06-2.86 0-5.29-1.93-6.16-4.53H2.18v2.84C3.99 20.53 7.7 23 12 23z"/>
                <path fill="#FBBC05" d="M5.84 14.09c-.22-.66-.35-1.36-.35-2.09s.13-1.43.35-2.09V7.06H2.18C1.43 8.55 1 10.22 1 12s.43 3.45 1.18 4.94l2.85-2.22.81-.63z"/>
                <path fill="#EA4335" d="M12 5.38c1.62 0 3.06.56 4.21 1.64l3.15-3.15C17.45 2.09 14.97 1 12 1 7.7 1 3.99 3.47 2.18 7.06l3.66 2.84c.87-2.6 3.3-4.52 6.16-4.52z"/>
              </svg>
              <span>Sign in with Google</span>
            </button>

            {#if hasOpenedLogin}
              <div class="pt-2 border-t border-white/[0.06] space-y-2">
                <div class="flex items-center gap-2 text-zinc-400 text-xs">
                  <div class="h-3.5 w-3.5 animate-spin rounded-full border-2 border-white border-t-transparent shrink-0"></div>
                  <span>Login page opened. Enter your Google credentials in the browser window.</span>
                </div>
                <button
                  type="button"
                  disabled={isSyncing}
                  onclick={confirmLogin}
                  class="w-full py-2.5 px-4 rounded-full bg-white/[0.1] hover:bg-white/[0.16] text-white border border-white/[0.12] font-semibold text-xs flex items-center justify-center gap-2 transition-all active:scale-[0.98] cursor-pointer"
                >
                  {#if isSyncing}
                    <div class="h-3.5 w-3.5 animate-spin rounded-full border-2 border-white border-t-transparent"></div>
                    <span>Syncing Account...</span>
                  {:else}
                    <Icon name="check" size={14} />
                    <span>Finished Signing In? Tap to Sync</span>
                  {/if}
                </button>
              </div>
            {/if}

            <div class="pt-1 text-center">
              <button
                type="button"
                onclick={() => (showCookieFallback = !showCookieFallback)}
                class="text-[11px] font-medium text-zinc-400 hover:text-white transition-colors cursor-pointer"
              >
                {showCookieFallback ? 'Hide manual cookie sign-in' : 'Browser blocked? Sign in with Cookie'}
              </button>
            </div>

            {#if showCookieFallback}
              <div class="pt-2 border-t border-white/[0.06] space-y-2">
                <p class="text-[11px] text-zinc-400 leading-relaxed">
                  Paste the <code class="text-zinc-200">Cookie</code> header from <code class="text-zinc-200">music.youtube.com</code> (must include <code class="text-zinc-200">SAPISID</code> / <code class="text-zinc-200">__Secure-3PAPISID</code>).
                </p>
                <textarea
                  rows="3"
                  bind:value={manualCookie}
                  placeholder="SAPISID=...; __Secure-3PSID=...; ..."
                  class="w-full rounded-xl bg-black/50 border border-white/[0.1] px-3 py-2 text-[11px] font-mono text-white placeholder-zinc-600 outline-none focus:border-white/25 resize-none"
                ></textarea>
                <button
                  type="button"
                  disabled={isSyncing || !manualCookie.trim()}
                  onclick={connectWithCookie}
                  class="w-full py-2.5 px-4 rounded-full bg-white/[0.1] hover:bg-white/[0.16] disabled:opacity-40 text-white border border-white/[0.12] font-semibold text-xs transition-all active:scale-[0.98] cursor-pointer"
                >
                  Connect with Cookie
                </button>
              </div>
            {/if}
          </div>
        </div>
      {/if}
    </div>
  </div>
</div>
