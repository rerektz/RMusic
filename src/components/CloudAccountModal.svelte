<script lang="ts">
  import { onMount } from 'svelte';
  import Icon from './Icon.svelte';
  import { library } from '../library';
  import {
    getCloudAccount,
    signInWithUsername,
    signUpWithUsername,
    signOutCloud,
    syncCloudLibrary,
    type CloudAccountInfo,
    type CloudUserStatePayload,
  } from '../lib/cloudSync';

  interface Props {
    onClose?: () => void;
    onShowToast: (msg: string) => void;
    onSyncComplete?: (cloudState?: CloudUserStatePayload | null) => void;
    inline?: boolean;
  }

  let { onClose = () => {}, onShowToast, onSyncComplete, inline = false }: Props = $props();

  let account = $state<CloudAccountInfo>({ loggedIn: false, userId: null, username: null });
  let isLoading = $state(true);
  let isSubmitting = $state(false);
  let isSyncing = $state(false);
  let authMode = $state<'login' | 'register'>('login');
  let username = $state('');
  let password = $state('');
  let showPassword = $state(false);
  let formError = $state<string | null>(null);

  let likedCount = $state(0);
  let playlistCount = $state(0);
  let historyCount = $state(0);

  function refreshLocalCounts() {
    const store = library.get();
    likedCount = store.liked_tracks.length;
    playlistCount = store.playlists.filter((p) => p.id !== 'favs').length;
    historyCount = store.recently_played.length;
  }

  onMount(async () => {
    refreshLocalCounts();
    account = await getCloudAccount();
    isLoading = false;
  });

  async function handleSubmit(e: SubmitEvent) {
    e.preventDefault();
    formError = null;
    if (!username.trim()) {
      formError = 'Masukkan username terlebih dahulu.';
      return;
    }
    if (password.length < 6) {
      formError = 'Password minimal 6 karakter.';
      return;
    }
    isSubmitting = true;
    try {
      const next =
        authMode === 'login'
          ? await signInWithUsername(username, password)
          : await signUpWithUsername(username, password);
      account = next;
      password = '';
      onShowToast(
        authMode === 'login'
          ? `Masuk sebagai @${next.username}`
          : `Akun @${next.username} berhasil dibuat`
      );
      await triggerSync();
    } catch (err) {
      formError = err instanceof Error ? err.message : 'Gagal memproses akun.';
    } finally {
      isSubmitting = false;
    }
  }

  async function triggerSync() {
    if (!account.loggedIn || isSyncing) return;
    isSyncing = true;
    try {
      const summary = await syncCloudLibrary();
      refreshLocalCounts();
      account = await getCloudAccount();
      onSyncComplete?.(summary?.userState);
      if (summary) {
        onShowToast(
          `Sinkronisasi selesai (${summary.likedCount} suka, ${summary.playlistCount} playlist, ${summary.historyCount} riwayat)`
        );
      }
    } catch (err) {
      onShowToast(err instanceof Error ? err.message : 'Gagal sinkronisasi ke cloud.');
    } finally {
      isSyncing = false;
    }
  }

  async function handleLogout() {
    await signOutCloud();
    account = { loggedIn: false, userId: null, username: null };
    onSyncComplete?.(null);
    onShowToast('Keluar dari akun RMusic Cloud.');
  }

  function switchMode(next: 'login' | 'register') {
    authMode = next;
    formError = null;
  }

  function formatSyncTime(ts?: number | null): string {
    if (!ts) return 'Belum disinkronkan';
    try {
      return new Date(ts).toLocaleString('id-ID', {
        day: '2-digit',
        month: 'short',
        hour: '2-digit',
        minute: '2-digit',
      });
    } catch {
      return 'Baru saja';
    }
  }
</script>

{#snippet modalBody()}
  {#if isLoading}
    <div class="flex flex-col items-center justify-center py-12 gap-3">
      <div class="w-7 h-7 border-2 border-[#FA2D48] border-t-transparent rounded-full animate-spin"></div>
      <p class="text-xs text-[#86868B]">Memeriksa sesi RMusic Cloud...</p>
    </div>
  {:else if account.loggedIn}
    <div class="space-y-5">
      <div class="flex items-center justify-between gap-3 p-4 rounded-2xl bg-white/[0.04] border border-white/[0.08]">
        <div class="flex items-center gap-3.5 min-w-0">
          <div class="w-12 h-12 rounded-full bg-gradient-to-br from-[#FA2D48] to-rose-600 flex items-center justify-center text-white font-bold text-lg shrink-0 shadow-lg shadow-[#FA2D48]/25">
            {(account.username || 'U')[0].toUpperCase()}
          </div>
          <div class="min-w-0">
            <p class="text-base font-bold text-[#F5F5F7] tracking-tight truncate">@{account.username}</p>
            <p class="text-xs text-emerald-400 flex items-center gap-1.5 mt-0.5">
              <span class="w-1.5 h-1.5 rounded-full bg-emerald-400 inline-block"></span>
              Cloud Sync Aktif • {formatSyncTime(account.lastSyncedAt)}
            </p>
          </div>
        </div>
      </div>

      <div class="grid grid-cols-3 gap-2.5">
        <div class="p-3.5 rounded-2xl bg-white/[0.03] border border-white/[0.06] text-center">
          <p class="text-lg font-bold text-[#F5F5F7] tabular-nums">{likedCount}</p>
          <p class="text-[11px] text-[#86868B] mt-0.5">Disukai</p>
        </div>
        <div class="p-3.5 rounded-2xl bg-white/[0.03] border border-white/[0.06] text-center">
          <p class="text-lg font-bold text-[#F5F5F7] tabular-nums">{playlistCount}</p>
          <p class="text-[11px] text-[#86868B] mt-0.5">Playlist</p>
        </div>
        <div class="p-3.5 rounded-2xl bg-white/[0.03] border border-white/[0.06] text-center">
          <p class="text-lg font-bold text-[#F5F5F7] tabular-nums">{historyCount}</p>
          <p class="text-[11px] text-[#86868B] mt-0.5">Riwayat</p>
        </div>
      </div>

      <div class="space-y-2.5">
        <button
          type="button"
          onclick={triggerSync}
          disabled={isSyncing}
          class="w-full h-11 px-5 rounded-full text-sm font-bold bg-[#FA2D48] hover:bg-[#ff3b56] disabled:opacity-60 text-white transition flex items-center justify-center gap-2 cursor-pointer active:scale-[0.98] shadow-lg shadow-[#FA2D48]/20"
        >
          <Icon name="refresh" size={16} class={isSyncing ? 'animate-spin' : ''} />
          {isSyncing ? 'Menyinkronkan...' : 'Sinkronkan Sekarang'}
        </button>

        <button
          type="button"
          onclick={handleLogout}
          class="w-full h-11 px-5 rounded-full text-sm font-semibold text-[#F5F5F7] bg-transparent hover:bg-white/[0.06] border border-white/[0.14] hover:border-white/30 transition cursor-pointer active:scale-[0.98]"
        >
          Keluar dari Akun
        </button>
      </div>

      <p class="text-[11px] text-[#86868B] text-center leading-relaxed">
        Lagu disukai, playlist, riwayat putar, preset EQ, dan sesi terakhir otomatis tersinkron ke semua perangkat dengan akun ini.
      </p>
    </div>
  {:else}
    <!-- Spotify-inspired Auth Card -->
    <div class="space-y-6">
      <div class="flex flex-col items-center text-center space-y-2.5 pt-3">
        <div class="w-12 h-12 rounded-2xl bg-white/[0.05] border border-white/[0.1] p-2.5 flex items-center justify-center shadow-xl">
          <img src="/logo.png" alt="RMusic" class="w-full h-full object-contain" />
        </div>
        <h2 class="text-2xl font-bold tracking-tight text-[#F5F5F7]">
          {authMode === 'login' ? 'Masuk ke RMusic' : 'Daftar ke RMusic'}
        </h2>
        <p class="text-xs text-[#86868B] max-w-xs leading-relaxed">
          {authMode === 'login'
            ? 'Sinkronkan favorit, playlist, dan riwayat di semua perangkat.'
            : 'Buat akun cepat tanpa email untuk simpan musikmu di cloud.'}
        </p>
      </div>

      <form onsubmit={handleSubmit} class="space-y-4">
        <div class="space-y-3.5">
          <div>
            <label for="cloud-username" class="block text-xs font-semibold text-[#F5F5F7] mb-1.5">
              Username
            </label>
            <input
              id="cloud-username"
              type="text"
              autocomplete="username"
              autocapitalize="none"
              autocorrect="off"
              spellcheck={false}
              bind:value={username}
              placeholder="mis. budi atau keluarga"
              class="w-full h-12 px-4 rounded-xl bg-[#121216] border border-white/[0.14] text-sm text-[#F5F5F7] placeholder-[#86868B]/60 focus:outline-none focus:border-white focus:ring-2 focus:ring-white/15 transition"
            />
          </div>

          <div>
            <label for="cloud-password" class="block text-xs font-semibold text-[#F5F5F7] mb-1.5">
              Password
            </label>
            <div class="relative">
              <input
                id="cloud-password"
                type={showPassword ? 'text' : 'password'}
                autocomplete={authMode === 'login' ? 'current-password' : 'new-password'}
                bind:value={password}
                placeholder="Minimal 6 karakter"
                class="w-full h-12 px-4 pr-14 rounded-xl bg-[#121216] border border-white/[0.14] text-sm text-[#F5F5F7] placeholder-[#86868B]/60 focus:outline-none focus:border-white focus:ring-2 focus:ring-white/15 transition"
              />
              <button
                type="button"
                onclick={() => (showPassword = !showPassword)}
                class="absolute right-2 top-1/2 -translate-y-1/2 min-h-[36px] min-w-[44px] flex items-center justify-center text-xs font-medium text-[#86868B] hover:text-[#F5F5F7] px-2 py-1 cursor-pointer transition"
                aria-label={showPassword ? 'Sembunyikan password' : 'Tampilkan password'}
                aria-pressed={showPassword}
              >
                {showPassword ? 'Hide' : 'Show'}
              </button>
            </div>
          </div>
        </div>

        {#if formError}
          <div class="p-3 rounded-xl bg-rose-500/10 border border-rose-500/30 text-xs text-rose-300 leading-relaxed">
            {formError}
          </div>
        {/if}

        <button
          type="submit"
          disabled={isSubmitting}
          class="w-full h-12 px-5 rounded-full text-sm font-bold bg-[#FA2D48] hover:bg-[#ff3b56] disabled:opacity-60 text-white transition flex items-center justify-center gap-2 cursor-pointer active:scale-[0.98] shadow-lg shadow-[#FA2D48]/25 mt-2"
        >
          {#if isSubmitting}
            <span class="w-4 h-4 border-2 border-white border-t-transparent rounded-full animate-spin"></span>
            Memproses...
          {:else}
            {authMode === 'login' ? 'Masuk' : 'Buat Akun'}
          {/if}
        </button>
      </form>

      <div class="border-t border-white/[0.08] pt-4 text-center">
        {#if authMode === 'login'}
          <p class="text-xs text-[#86868B]">
            Belum punya akun?
            <button
              type="button"
              onclick={() => switchMode('register')}
              class="text-[#F5F5F7] font-semibold underline underline-offset-4 hover:text-white ml-1 cursor-pointer"
            >
              Daftar ke RMusic
            </button>
          </p>
        {:else}
          <p class="text-xs text-[#86868B]">
            Sudah punya akun?
            <button
              type="button"
              onclick={() => switchMode('login')}
              class="text-[#F5F5F7] font-semibold underline underline-offset-4 hover:text-white ml-1 cursor-pointer"
            >
              Masuk di sini
            </button>
          </p>
        {/if}
      </div>
    </div>
  {/if}
{/snippet}

{#if inline}
  <div class="rounded-3xl bg-[#0C0C10]/90 border border-white/[0.08] p-5 sm:p-6">
    {@render modalBody()}
  </div>
{:else}
  <div
    class="fixed inset-0 z-[120] bg-black/80 backdrop-blur-xl flex items-center justify-center px-4 pt-[max(1rem,env(safe-area-inset-top))] pb-[max(1rem,env(safe-area-inset-bottom))]"
    role="dialog"
    aria-modal="true"
    aria-label="Akun RMusic Cloud"
    onclick={(e) => { if (e.target === e.currentTarget) onClose(); }}
    onkeydown={(e) => { if (e.key === 'Escape') onClose(); }}
    tabindex="-1"
  >
    <div class="relative w-full max-w-[420px] max-h-[92dvh] overflow-y-auto rounded-3xl bg-[#08080A] border border-white/[0.1] shadow-2xl p-6 sm:p-8">
      <button
        type="button"
        onclick={onClose}
        class="absolute right-4 top-4 w-10 h-10 rounded-full flex items-center justify-center text-[#86868B] hover:text-white hover:bg-white/[0.08] transition cursor-pointer"
        aria-label="Tutup"
      >
        <Icon name="x" size={16} />
      </button>

      {@render modalBody()}
    </div>
  </div>
{/if}
