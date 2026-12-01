<script lang="ts">
  import type { TrackInfo, CustomPlaylist } from '../types';
  import { deviceSync as deviceSyncMgr } from '../lib/deviceSync';

  interface Props {
    track: TrackInfo;
    x: number;
    y: number;
    positionSecs: number;
    isLiked: boolean;
    isDownloaded: boolean;
    playlists: CustomPlaylist[];
    isCustomPlaylist?: boolean;
    onPlayNext: (t: TrackInfo) => void;
    onAddToQueue: (t: TrackInfo) => void;
    onStartRadio: (t: TrackInfo) => void;
    onToggleLike: (t: TrackInfo) => void;
    onDownload: (t: TrackInfo) => void;
    onDeleteDownload: (t: TrackInfo) => void;
    onAddToPlaylist: (playlistId: string, t: TrackInfo) => void;
    onCreatePlaylistWithTrack: (t: TrackInfo) => void;
    onGoToArtist: (artist: string, artistId?: string | null) => void;
    onGoToAlbum: (album: string, albumId?: string | null) => void;
    onCopyLink: (t: TrackInfo) => void;
    onRemoveFromPlaylist?: (t: TrackInfo) => void;
    onClose: () => void;
    showToast: (msg: string) => void;
  }

  let {
    track,
    x,
    y,
    positionSecs,
    isLiked,
    isDownloaded,
    playlists,
    isCustomPlaylist = false,
    onPlayNext,
    onAddToQueue,
    onStartRadio,
    onToggleLike,
    onDownload,
    onDeleteDownload,
    onAddToPlaylist,
    onCreatePlaylistWithTrack,
    onGoToArtist,
    onGoToAlbum,
    onCopyLink,
    onRemoveFromPlaylist,
    onClose,
    showToast
  }: Props = $props();

  let showPlaylistsSubmenu = $state(false);

  async function sendHandoff() {
    onClose();
    try {
      await deviceSyncMgr.sendHandoff({ video_id: track.id, position_secs: positionSecs, title: track.title, sent_at: Date.now() });
      showToast('Handoff sent to other devices');
    } catch {
      showToast('Failed to send handoff');
    }
  }

  // Keep menu within screen boundaries
  let clampedX = $derived(
    typeof window !== 'undefined'
      ? Math.max(12, Math.min(x, window.innerWidth - 240))
      : x
  );
  let clampedY = $derived(
    typeof window !== 'undefined'
      ? Math.max(12, Math.min(y, window.innerHeight - 440))
      : y
  );
  let submenuOnLeft = $derived(
    typeof window !== 'undefined' && clampedX + 450 > window.innerWidth
  );
</script>

<svelte:window onclick={onClose} onkeydown={(e) => e.key === 'Escape' && onClose()} />

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="fixed z-[70] min-w-[224px] rounded-2xl bg-[#101012]/96 backdrop-blur-2xl ring-1 ring-white/[0.12] p-1.5 shadow-2xl text-xs text-white/90 select-none animate-menu-open"
  style="left: {clampedX}px; top: {clampedY}px;"
  onclick={(e) => e.stopPropagation()}
>
  <!-- Track Header Info -->
  <div class="px-3 py-2 border-b border-white/[0.08] mb-1 flex items-center gap-2.5">
    {#if track.thumbnail_url}
      <img src={track.thumbnail_url} alt="" class="h-8 w-8 rounded-lg object-cover shrink-0" />
    {/if}
    <div class="min-w-0 flex-1">
      <div class="font-bold text-white truncate text-xs">{track.title}</div>
      <div class="text-[11px] text-white/50 truncate mt-0.5">{track.artist}</div>
    </div>
  </div>

  <!-- Primary Playback Actions -->
  <button
    type="button"
    onclick={() => { onPlayNext(track); onClose(); }}
    class="flex w-full items-center gap-3 rounded-xl px-3 py-2.5 hover:bg-white/10 text-white/90 transition-colors text-left"
  >
    <svg class="h-4 w-4 text-white shrink-0" fill="none" stroke="currentColor" stroke-width="2" viewBox="0 0 24 24">
      <path stroke-linecap="round" stroke-linejoin="round" d="M13 5l7 7-7 7M5 5l7 7-7 7" />
    </svg>
    <span>Play Next</span>
  </button>

  <button
    type="button"
    onclick={() => { onAddToQueue(track); onClose(); }}
    class="flex w-full items-center gap-3 rounded-xl px-3 py-2.5 hover:bg-white/10 text-white/90 transition-colors text-left"
  >
    <svg class="h-4 w-4 text-white/60 shrink-0" fill="none" stroke="currentColor" stroke-width="2" viewBox="0 0 24 24">
      <path stroke-linecap="round" stroke-linejoin="round" d="M12 4v16m8-8H4" />
    </svg>
    <span>Add to Queue</span>
  </button>

  <button
    type="button"
    onclick={() => { onStartRadio(track); onClose(); }}
    class="flex w-full items-center gap-3 rounded-xl px-3 py-2.5 hover:bg-white/10 text-white/90 transition-colors text-left"
  >
    <svg class="h-4 w-4 text-white/60 shrink-0" fill="none" stroke="currentColor" stroke-width="2" viewBox="0 0 24 24">
      <path stroke-linecap="round" stroke-linejoin="round" d="M5.636 18.364a9 9 0 010-12.728m12.728 0a9 9 0 010 12.728m-9.9-2.828a5 5 0 010-7.072m7.072 0a5 5 0 010 7.072M12 12h.01" />
    </svg>
    <span>Start Track Radio (∞)</span>
  </button>

  <button type="button" onclick={sendHandoff}
    class="flex w-full items-center gap-3 rounded-xl px-3 py-2.5 hover:bg-white/10 text-white/90 transition-colors text-left">
    <svg class="h-4 w-4 text-white/60 shrink-0" fill="none" stroke="currentColor" stroke-width="2" viewBox="0 0 24 24">
      <path stroke-linecap="round" stroke-linejoin="round" d="M8 7h12m0 0l-4-4m4 4l-4 4m0 6H4m0 0l4 4m-4-4l4-4" />
    </svg>
    <span>Continue on Another Device</span>
  </button>

  <div class="my-1 border-t border-white/[0.08]"></div>

  <!-- Add to Playlist with Submenu -->
  <div
    class="relative"
    onmouseenter={() => (showPlaylistsSubmenu = true)}
    onmouseleave={() => (showPlaylistsSubmenu = false)}
  >
    <button
      type="button"
      class="flex w-full items-center justify-between rounded-xl px-3 py-2 hover:bg-white/10 text-white/90 transition-colors text-left"
    >
      <div class="flex items-center gap-2.5">
        <svg class="h-4 w-4 text-white/60 shrink-0" fill="none" stroke="currentColor" stroke-width="2" viewBox="0 0 24 24">
          <path stroke-linecap="round" stroke-linejoin="round" d="M19 11H5m14 0a2 2 0 012 2v6a2 2 0 01-2 2H5a2 2 0 01-2-2v-6a2 2 0 012-2m14 0V9a2 2 0 00-2-2M5 11V9a2 2 0 012-2m0 0V5a2 2 0 012-2h6a2 2 0 012 2v2M7 7h10" />
        </svg>
        <span>Add to Playlist</span>
      </div>
      <span class="text-white/40 text-xs">›</span>
    </button>

    {#if showPlaylistsSubmenu}
      <div
        class="absolute {submenuOnLeft ? 'right-full mr-1.5' : 'left-full ml-1.5'} top-0 min-w-[200px] max-h-56 overflow-y-auto no-scrollbar rounded-2xl bg-[#101012]/96 backdrop-blur-2xl border border-white/10 p-1.5 shadow-2xl z-50 animate-in fade-in"
      >
        <button
          type="button"
          onclick={() => { onCreatePlaylistWithTrack(track); onClose(); }}
          class="flex w-full items-center gap-2 rounded-xl px-3 py-2 text-white hover:bg-white/10 font-semibold transition-colors text-left"
        >
          <span>+</span>
          <span>New Playlist...</span>
        </button>

        {#if playlists.length > 0}
          <div class="my-1 border-t border-white/[0.08]"></div>
          {#each playlists as pl (pl.id)}
            <button
              type="button"
              onclick={() => { onAddToPlaylist(pl.id, track); onClose(); }}
              class="flex w-full items-center gap-2 rounded-xl px-3 py-1.5 hover:bg-white/10 text-white/80 transition-colors text-left truncate"
            >
              <span class="text-white/40">≡</span>
              <span class="truncate">{pl.name}</span>
            </button>
          {/each}
        {/if}
      </div>
    {/if}
  </div>

  <!-- Like / Unlike -->
  <button
    type="button"
    onclick={() => { onToggleLike(track); onClose(); }}
    class="flex w-full items-center gap-3 rounded-xl px-3 py-2.5 hover:bg-white/10 text-white/90 transition-colors text-left"
  >
    <svg class="h-4 w-4 {isLiked ? 'fill-white text-white' : 'fill-none text-white/60'}" stroke="currentColor" stroke-width="2" viewBox="0 0 24 24">
      <path stroke-linecap="round" stroke-linejoin="round" d="M4.318 6.318a4.5 4.5 0 000 6.364L12 20.364l7.682-7.682a4.5 4.5 0 00-6.364-6.364L12 7.636l-1.318-1.318a4.5 4.5 0 00-6.364 0z" />
    </svg>
    <span>{isLiked ? 'Remove from Liked Songs' : 'Save to Liked Songs'}</span>
  </button>

  <!-- Download Offline / Remove Offline -->
  {#if isDownloaded}
    <button
      type="button"
      onclick={() => { onDeleteDownload(track); onClose(); }}
      class="flex w-full items-center gap-3 rounded-xl px-3 py-2.5 hover:bg-rose-500/20 text-rose-400 transition-colors text-left"
    >
      <svg class="h-4 w-4 shrink-0" fill="none" stroke="currentColor" stroke-width="2" viewBox="0 0 24 24">
        <path stroke-linecap="round" stroke-linejoin="round" d="M19 7l-.867 12.142A2 2 0 0116.138 21H7.862a2 2 0 01-1.995-1.858L5 7m5 4v6m4-6v6m1-10V4a1 1 0 00-1-1h-4a1 1 0 00-1 1v3M4 7h16" />
      </svg>
      <span>Remove Offline Download</span>
    </button>
  {:else}
    <button
      type="button"
      onclick={() => { onDownload(track); onClose(); }}
      class="flex w-full items-center gap-3 rounded-xl px-3 py-2.5 hover:bg-white/10 text-white/90 transition-colors text-left"
    >
      <svg class="h-4 w-4 text-white/80 shrink-0" fill="none" stroke="currentColor" stroke-width="2" viewBox="0 0 24 24">
        <path stroke-linecap="round" stroke-linejoin="round" d="M4 16v1a3 3 0 003 3h10a3 3 0 003-3v-1m-4-4l-4 4m0 0l-4-4m4 4V4" />
      </svg>
      <span>Download for Offline</span>
    </button>
  {/if}

  {#if isCustomPlaylist && onRemoveFromPlaylist}
    <button
      type="button"
      onclick={() => { onRemoveFromPlaylist?.(track); onClose(); }}
      class="flex w-full items-center gap-3 rounded-xl px-3 py-2.5 hover:bg-rose-500/20 text-rose-400 transition-colors text-left"
    >
      <svg class="h-4 w-4 shrink-0" fill="none" stroke="currentColor" stroke-width="2" viewBox="0 0 24 24">
        <path stroke-linecap="round" stroke-linejoin="round" d="M19 7l-.867 12.142A2 2 0 0116.138 21H7.862a2 2 0 01-1.995-1.858L5 7m5 4v6m4-6v6m1-10V4a1 1 0 00-1-1h-4a1 1 0 00-1 1v3M4 7h16" />
      </svg>
      <span>Remove from this Playlist</span>
    </button>
  {/if}

  <div class="my-1 border-t border-white/[0.08]"></div>

  <!-- Go to Artist / Album -->
  {#if track.artist}
    <button
      type="button"
      onclick={() => { onGoToArtist(track.artist, track.artist_id); onClose(); }}
      class="flex w-full items-center gap-3 rounded-xl px-3 py-2.5 hover:bg-white/10 text-white/90 transition-colors text-left"
    >
      <svg class="h-4 w-4 text-white/60 shrink-0" fill="none" stroke="currentColor" stroke-width="2" viewBox="0 0 24 24">
        <path stroke-linecap="round" stroke-linejoin="round" d="M16 7a4 4 0 11-8 0 4 4 0 018 0zM12 14a7 7 0 00-7 7h14a7 7 0 00-7-7z" />
      </svg>
      <span class="truncate">Go to Artist ({track.artist})</span>
    </button>
  {/if}

  {#if track.album || track.album_id}
    <button
      type="button"
      onclick={() => { onGoToAlbum(track.album || '', track.album_id); onClose(); }}
      class="flex w-full items-center gap-3 rounded-xl px-3 py-2.5 hover:bg-white/10 text-white/90 transition-colors text-left"
    >
      <svg class="h-4 w-4 text-white/60 shrink-0" fill="none" stroke="currentColor" stroke-width="2" viewBox="0 0 24 24">
        <path stroke-linecap="round" stroke-linejoin="round" d="M9 19V6l12-3v13M9 19c0 1.105-1.343 2-3 2s-3-.895-3-2 1.343-2 3-2 3 .895 3 2zm12-3c0 1.105-1.343 2-3 2s-3-.895-3-2 1.343-2 3-2 3 .895 3 2zM9 10l12-3" />
      </svg>
      <span class="truncate">Go to Album</span>
    </button>
  {/if}

  <!-- Copy Link -->
  <button
    type="button"
    onclick={() => { onCopyLink(track); onClose(); }}
    class="flex w-full items-center gap-3 rounded-xl px-3 py-2.5 hover:bg-white/10 text-white/90 transition-colors text-left"
  >
    <svg class="h-4 w-4 text-white/60 shrink-0" fill="none" stroke="currentColor" stroke-width="2" viewBox="0 0 24 24">
      <path stroke-linecap="round" stroke-linejoin="round" d="M13.828 10.172a4 4 0 00-5.656 0l-4 4a4 4 0 105.656 5.656l1.102-1.101m-.758-4.899a4 4 0 005.656 0l4-4a4 4 0 00-5.656-5.656l-1.1 1.1" />
    </svg>
    <span>Copy YouTube Music Link</span>
  </button>
</div>
