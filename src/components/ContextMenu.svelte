<script lang="ts">
  import type { TrackInfo, CustomPlaylist } from '../types';
  import { deviceSync as deviceSyncMgr } from '../lib/deviceSync';
  import Icon from './Icon.svelte';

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
    } catch (e) {
      showToast(e instanceof Error ? e.message : 'Failed to send handoff');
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
  class="fixed z-[70] min-w-[224px] rounded-2xl popup-shell p-1.5 text-xs text-white/90 select-none animate-menu-open"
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
    class="flex w-full items-center gap-3 rounded-xl px-3 py-2.5 hover:bg-white/[0.08] text-white/90 transition-colors text-left"
  >
    <Icon name="skip-forward" size={15} class="text-white/85 shrink-0" />
    <span>Play Next</span>
  </button>

  <button
    type="button"
    onclick={() => { onAddToQueue(track); onClose(); }}
    class="flex w-full items-center gap-3 rounded-xl px-3 py-2.5 hover:bg-white/[0.08] text-white/90 transition-colors text-left"
  >
    <Icon name="queue" size={15} class="text-white/60 shrink-0" />
    <span>Add to Queue</span>
  </button>

  <button
    type="button"
    onclick={() => { onStartRadio(track); onClose(); }}
    class="flex w-full items-center gap-3 rounded-xl px-3 py-2.5 hover:bg-white/[0.08] text-white/90 transition-colors text-left"
  >
    <Icon name="infinity" size={15} class="text-white/60 shrink-0" />
    <span>Start Track Radio</span>
  </button>

  <button type="button" onclick={sendHandoff}
    class="flex w-full items-center gap-3 rounded-xl px-3 py-2.5 hover:bg-white/[0.08] text-white/90 transition-colors text-left">
    <Icon name="handoff" size={15} class="text-white/60 shrink-0" />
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
      class="flex w-full items-center justify-between rounded-xl px-3 py-2.5 hover:bg-white/[0.08] text-white/90 transition-colors text-left"
    >
      <div class="flex items-center gap-3">
        <Icon name="playlist" size={15} class="text-white/60 shrink-0" />
        <span>Add to Playlist</span>
      </div>
      <Icon name="chevron-right" size={14} class="text-white/40 shrink-0" />
    </button>

    {#if showPlaylistsSubmenu}
      <div
        class="absolute {submenuOnLeft ? 'right-full mr-1.5' : 'left-full ml-1.5'} top-0 min-w-[200px] max-h-56 overflow-y-auto no-scrollbar rounded-2xl bg-modal/96 backdrop-blur-2xl border border-white/10 p-1.5 shadow-2xl z-50 animate-in fade-in"
      >
        <button
          type="button"
          onclick={() => { onCreatePlaylistWithTrack(track); onClose(); }}
          class="flex w-full items-center gap-2.5 rounded-xl px-3 py-2 text-white hover:bg-white/[0.08] font-semibold transition-colors text-left"
        >
          <Icon name="plus" size={14} class="shrink-0" />
          <span>New Playlist...</span>
        </button>

        {#if playlists.length > 0}
          <div class="my-1 border-t border-white/[0.08]"></div>
          {#each playlists as pl (pl.id)}
            <button
              type="button"
              onclick={() => { onAddToPlaylist(pl.id, track); onClose(); }}
              class="flex w-full items-center gap-2.5 rounded-xl px-3 py-1.5 hover:bg-white/[0.08] text-white/80 transition-colors text-left truncate"
            >
              <Icon name="playlist" size={13} class="text-white/40 shrink-0" />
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
    class="flex w-full items-center gap-3 rounded-xl px-3 py-2.5 hover:bg-white/[0.08] text-white/90 transition-colors text-left"
  >
    <span style={isLiked ? 'color: var(--accent-primary, #2dd4bf);' : ''} class={isLiked ? '' : 'text-white/60'}>
      <Icon name="heart" size={15} filled={isLiked} class="shrink-0" />
    </span>
    <span>{isLiked ? 'Remove from Liked Songs' : 'Save to Liked Songs'}</span>
  </button>

  <!-- Download Offline / Remove Offline -->
  {#if isDownloaded}
    <button
      type="button"
      onclick={() => { onDeleteDownload(track); onClose(); }}
      class="flex w-full items-center gap-3 rounded-xl px-3 py-2.5 hover:bg-rose-500/15 text-rose-400 transition-colors text-left"
    >
      <Icon name="trash" size={15} class="shrink-0" />
      <span>Remove Offline Download</span>
    </button>
  {:else}
    <button
      type="button"
      onclick={() => { onDownload(track); onClose(); }}
      class="flex w-full items-center gap-3 rounded-xl px-3 py-2.5 hover:bg-white/[0.08] text-white/90 transition-colors text-left"
    >
      <Icon name="download" size={15} class="text-white/75 shrink-0" />
      <span>Download for Offline</span>
    </button>
  {/if}

  {#if isCustomPlaylist && onRemoveFromPlaylist}
    <button
      type="button"
      onclick={() => { onRemoveFromPlaylist?.(track); onClose(); }}
      class="flex w-full items-center gap-3 rounded-xl px-3 py-2.5 hover:bg-rose-500/15 text-rose-400 transition-colors text-left"
    >
      <Icon name="trash" size={15} class="shrink-0" />
      <span>Remove from this Playlist</span>
    </button>
  {/if}

  <div class="my-1 border-t border-white/[0.08]"></div>

  <!-- Go to Artist / Album -->
  {#if track.artist}
    <button
      type="button"
      onclick={() => { onGoToArtist(track.artist, track.artist_id); onClose(); }}
      class="flex w-full items-center gap-3 rounded-xl px-3 py-2.5 hover:bg-white/[0.08] text-white/90 transition-colors text-left"
    >
      <Icon name="user" size={15} class="text-white/60 shrink-0" />
      <span class="truncate">Go to Artist ({track.artist})</span>
    </button>
  {/if}

  {#if track.album || track.album_id}
    <button
      type="button"
      onclick={() => { onGoToAlbum(track.album || '', track.album_id); onClose(); }}
      class="flex w-full items-center gap-3 rounded-xl px-3 py-2.5 hover:bg-white/[0.08] text-white/90 transition-colors text-left"
    >
      <Icon name="disc" size={15} class="text-white/60 shrink-0" />
      <span class="truncate">Go to Album</span>
    </button>
  {/if}

  <!-- Copy Link -->
  <button
    type="button"
    onclick={() => { onCopyLink(track); onClose(); }}
    class="flex w-full items-center gap-3 rounded-xl px-3 py-2.5 hover:bg-white/[0.08] text-white/90 transition-colors text-left"
  >
    <Icon name="link" size={15} class="text-white/60 shrink-0" />
    <span>Copy YouTube Music Link</span>
  </button>
</div>
