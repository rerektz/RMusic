<script lang="ts">
  import type { TrackInfo, CustomPlaylist } from '../types';
  import Icon from './Icon.svelte';
  import { deviceSync as deviceSyncMgr } from '../lib/deviceSync';

  interface Props {
    track: TrackInfo;
    isLiked: boolean;
    isDownloaded: boolean;
    playlists: CustomPlaylist[];
    inPlaylistId?: string | null;
    onPlayNext: (t: TrackInfo) => void;
    onAddToQueue: (t: TrackInfo) => void;
    onStartRadio: (t: TrackInfo) => void;
    onToggleLike: (t: TrackInfo) => void;
    onDownload: (t: TrackInfo) => void;
    onDeleteDownload: (t: TrackInfo) => void;
    onAddToPlaylist: (playlistId: string, t: TrackInfo) => void;
    onCreatePlaylistWithTrack: (t: TrackInfo) => void;
    onRemoveFromPlaylist?: (t: TrackInfo) => void;
    onGoToArtist: (artist: string, artistId?: string | null) => void;
    onGoToAlbum: (album: string, albumId?: string | null) => void;
    onCopyLink: (t: TrackInfo) => void;
    onSetSleepTimer?: (minutes: number) => void;
    positionSecs?: number;
    showToast?: (msg: string) => void;
    onClose: () => void;
  }

  let {
    track,
    isLiked,
    isDownloaded,
    playlists,
    inPlaylistId = null,
    onPlayNext,
    onAddToQueue,
    onStartRadio,
    onToggleLike,
    onDownload,
    onDeleteDownload,
    onAddToPlaylist,
    onCreatePlaylistWithTrack,
    onRemoveFromPlaylist,
    onGoToArtist,
    onGoToAlbum,
    onCopyLink,
    onSetSleepTimer,
    positionSecs = 0,
    showToast,
    onClose
  }: Props = $props();

  // Handoff: send current track + position to another device (same as ContextMenu).
  async function sendHandoff() {
    onClose();
    try {
      await deviceSyncMgr.sendHandoff({ video_id: track.id, position_secs: positionSecs, title: track.title, sent_at: Date.now() });
      showToast?.('Handoff sent to other devices');
    } catch (e) {
      showToast?.(e instanceof Error ? e.message : 'Failed to send handoff');
    }
  }

  let showPlaylistsPicker = $state(false);
  let showSleepTimerPicker = $state(false);
  let touchStartY = 0;
  let currentTranslateY = $state(0);

  function handleTouchStart(e: TouchEvent) {
    touchStartY = e.touches[0].clientY;
  }

  function handleTouchMove(e: TouchEvent) {
    const diff = e.touches[0].clientY - touchStartY;
    if (diff > 0) {
      currentTranslateY = diff;
    }
  }

  function handleTouchEnd() {
    if (currentTranslateY > 100) {
      onClose();
    }
    currentTranslateY = 0;
  }
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && onClose()} />

<!-- Backdrop with fade -->
<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="fixed inset-0 z-[60] bg-black/60 backdrop-blur-sm animate-backdrop-fade cursor-pointer"
  onclick={onClose}
></div>

<!-- Bottom Sheet Container -->
<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="fixed bottom-0 left-0 right-0 z-[60] rounded-t-3xl bc-glass ring-1 ring-inset ring-white/[0.12] p-5 pb-[max(1.5rem,env(safe-area-inset-bottom))] shadow-2xl transition-transform duration-200 select-none flex flex-col max-h-[85vh] overflow-hidden animate-sheet-up"
  style="transform: translateY({currentTranslateY}px);"
  ontouchstart={handleTouchStart}
  ontouchmove={handleTouchMove}
  ontouchend={handleTouchEnd}
  onclick={(e) => e.stopPropagation()}
>
  <!-- Sleek Drag Handle -->
  <div class="w-10 h-1 rounded-full bg-white/30 mx-auto mb-4 shrink-0"></div>

  <!-- Header: Thumbnail + Track Title + Artist + Offline/Quality Badge -->
  <div class="flex items-center gap-3.5 pb-4 border-b border-white/[0.08] shrink-0">
    <div class="relative h-14 w-14 rounded-xl overflow-hidden bg-neutral-900 shrink-0 shadow-lg">
      {#if track.thumbnail_url}
        <img src={track.thumbnail_url} alt="" class="h-full w-full object-cover" />
      {:else}
        <div class="h-full w-full flex items-center justify-center text-white/30">
          <Icon name="music" size={24} />
        </div>
      {/if}
    </div>
    <div class="min-w-0 flex-1">
      <div class="font-bold text-white text-base truncate">{track.title}</div>
      <div class="flex items-center gap-2 mt-1 text-xs text-muted-fg truncate">
        {#if isDownloaded}
          <span class="inline-flex items-center gap-1 text-white font-semibold shrink-0">
            <Icon name="download-badge" downloadState="downloaded" size={16} />
            <span>Offline</span>
          </span>
          <span>•</span>
        {/if}
        <span class="truncate">{track.artist}</span>
        {#if track.duration_secs}
          <span>•</span>
          <span class="shrink-0 font-mono text-[11px] text-muted-fg/80">
            {Math.floor(track.duration_secs / 60)}:{(track.duration_secs % 60).toString().padStart(2, '0')}
          </span>
        {/if}
      </div>
    </div>
  </div>

  <!-- Quick 4-Button Grid at top -->
  <div class="grid grid-cols-4 gap-2.5 py-3.5 border-b border-white/[0.08] shrink-0">
    <!-- 1. Like / Unlike -->
    <button
      type="button"
      onclick={() => onToggleLike(track)}
      class="flex flex-col items-center justify-center gap-1.5 p-2.5 rounded-2xl active:scale-95 transition-[background-color,transform] {isLiked ? 'rm-surface' : 'bg-white/[0.045] hover:bg-white/[0.08]'}"
      style={isLiked ? 'box-shadow: inset 0 1px 0 rgba(255,255,255,0.12), inset 0 0 0 1px color-mix(in oklab, var(--accent-primary, #2dd4bf) 35%, transparent); background-color: color-mix(in oklab, var(--accent-primary, #2dd4bf) 12%, transparent);' : ''}
    >
      <span style={isLiked ? 'color: var(--accent-primary, #2dd4bf);' : ''} class={isLiked ? '' : 'text-muted-fg'}>
        <Icon name="heart" size={20} filled={isLiked} isPop={isLiked} />
      </span>
      <span class="text-[11px] {isLiked ? 'text-white font-semibold' : 'text-muted-fg font-medium'}">
        {isLiked ? 'Liked' : 'Like'}
      </span>
    </button>

    <!-- 2. Download / Remove Offline -->
    <button
      type="button"
      onclick={() => {
        if (isDownloaded) onDeleteDownload(track);
        else onDownload(track);
      }}
      class="flex flex-col items-center justify-center gap-1.5 p-2.5 rounded-2xl active:scale-95 transition-[background-color,transform] {isDownloaded ? 'rm-surface' : 'bg-white/[0.045] hover:bg-white/[0.08]'}"
      style={isDownloaded ? 'box-shadow: inset 0 1px 0 rgba(255,255,255,0.12), inset 0 0 0 1px color-mix(in oklab, var(--accent-primary, #2dd4bf) 35%, transparent); background-color: color-mix(in oklab, var(--accent-primary, #2dd4bf) 12%, transparent);' : ''}
    >
      {#if isDownloaded}
        <Icon name="download-badge" downloadState="downloaded" size={20} />
        <span class="text-[11px] text-white font-semibold">Saved</span>
      {:else}
        <Icon name="download" size={20} class="text-muted-fg" />
        <span class="text-[11px] text-muted-fg font-medium">Download</span>
      {/if}
    </button>

    <!-- 3. Play Next -->
    <button
      type="button"
      onclick={() => { onPlayNext(track); onClose(); }}
      class="flex flex-col items-center justify-center gap-1.5 p-2.5 rounded-2xl bg-white/[0.045] hover:bg-white/[0.08] active:bg-white/[0.12] active:scale-95 transition-[background-color,transform]"
    >
      <Icon name="skip-forward" size={20} class="text-white/85" />
      <span class="text-[11px] text-muted-fg font-medium">Play Next</span>
    </button>

    <!-- 4. Add to Playlist -->
    <button
      type="button"
      onclick={() => (showPlaylistsPicker = !showPlaylistsPicker)}
      class="flex flex-col items-center justify-center gap-1.5 p-2.5 rounded-2xl bg-white/[0.045] hover:bg-white/[0.08] active:bg-white/[0.12] active:scale-95 transition-[background-color,transform]"
    >
      <Icon name="plus" size={20} class="text-white/85" />
      <span class="text-[11px] text-muted-fg font-medium">Playlist</span>
    </button>
  </div>

  <!-- Scrollable Action List -->
  <div class="overflow-y-auto no-scrollbar py-2 space-y-1 flex-1 min-h-0">
    <!-- Nested Playlist Picker -->
    {#if showPlaylistsPicker}
      <div class="p-3 bg-panel border border-white/10 rounded-2xl mb-2 space-y-1.5 animate-in fade-in duration-150">
        <div class="text-xs font-bold text-white/70 px-2 py-1">Choose Playlist:</div>
        <button
          type="button"
          onclick={() => { onCreatePlaylistWithTrack(track); onClose(); }}
          class="flex w-full items-center gap-2.5 rounded-xl px-3 py-2 text-xs font-bold text-white hover:bg-white/10 transition-colors text-left"
        >
          <Icon name="plus" size={16} />
          <span>Create New Playlist</span>
        </button>
        {#each playlists.filter(p => p.id !== 'favs') as p (p.id)}
          <button
            type="button"
            onclick={() => { onAddToPlaylist(p.id, track); onClose(); }}
            class="flex w-full items-center justify-between rounded-xl px-3 py-2 text-xs text-white/90 hover:bg-white/10 transition-colors text-left truncate"
          >
            <span class="truncate font-medium">{p.name}</span>
            <span class="text-[11px] text-muted-fg/80 shrink-0">{p.tracks.length} songs</span>
          </button>
        {/each}
      </div>
    {/if}

    <!-- Add to Queue -->
    <button
      type="button"
      onclick={() => { onAddToQueue(track); onClose(); }}
      class="flex w-full items-center gap-3.5 rounded-2xl px-3.5 py-3 text-sm text-white/90 hover:bg-white/10 active:bg-white/15 transition-colors text-left"
    >
      <Icon name="queue" size={20} class="text-white/75 shrink-0" />
      <span>Add to Queue</span>
    </button>

    <!-- Start Track Radio (Infinite Mix) -->
    <button
      type="button"
      onclick={() => { onStartRadio(track); onClose(); }}
      class="flex w-full items-center gap-3.5 rounded-2xl px-3.5 py-3 text-sm text-white/90 hover:bg-white/10 active:bg-white/15 transition-colors text-left"
    >
      <Icon name="radio" size={20} class="text-white/75 shrink-0" />
      <span>Start Track Radio (Infinite Mix)</span>
    </button>

    <!-- Handoff: Continue on Another Device -->
    <button
      type="button"
      onclick={sendHandoff}
      class="flex w-full items-center gap-3.5 rounded-2xl px-3.5 py-3 text-sm text-white/90 hover:bg-white/10 active:bg-white/15 transition-colors text-left"
    >
      <Icon name="handoff" size={19} class="text-white/70 shrink-0" />
      <span>Continue on Another Device</span>
    </button>

    <!-- View Artist -->
    {#if track.artist}
      <button
        type="button"
        onclick={() => { onGoToArtist(track.artist, track.artist_id); onClose(); }}
        class="flex w-full items-center gap-3.5 rounded-2xl px-3.5 py-3 text-sm text-white/90 hover:bg-white/10 active:bg-white/15 transition-colors text-left"
      >
        <Icon name="user" size={19} class="text-white/70 shrink-0" />
        <span class="truncate">Go to Artist ({track.artist})</span>
      </button>
    {/if}

    <!-- View Album -->
    {#if track.album || track.album_id}
      <button
        type="button"
        onclick={() => { onGoToAlbum(track.album || '', track.album_id); onClose(); }}
        class="flex w-full items-center gap-3.5 rounded-2xl px-3.5 py-3 text-sm text-white/90 hover:bg-white/10 active:bg-white/15 transition-colors text-left"
      >
        <Icon name="disc" size={19} class="text-white/70 shrink-0" />
        <span class="truncate">Go to Album</span>
      </button>
    {/if}

    <!-- Sleep Timer Toggle -->
    <button
      type="button"
      onclick={() => (showSleepTimerPicker = !showSleepTimerPicker)}
      class="flex w-full items-center justify-between rounded-2xl px-3.5 py-3 text-sm text-white/90 hover:bg-white/10 active:bg-white/15 transition-colors text-left"
    >
      <div class="flex items-center gap-3.5">
        <Icon name="moon" size={20} class="text-white/75 shrink-0" />
        <span>Sleep Timer</span>
      </div>
      <Icon name={showSleepTimerPicker ? 'chevron-down' : 'chevron-left'} size={16} class="text-muted-fg/80" />
    </button>

    {#if showSleepTimerPicker && onSetSleepTimer}
      <div class="grid grid-cols-4 gap-2 px-3 py-2 bg-panel border border-white/10 rounded-2xl mb-1">
        {#each [15, 30, 45, 60] as min}
          <button
            type="button"
            onclick={() => { onSetSleepTimer?.(min); onClose(); }}
            class="py-2 text-xs font-bold rounded-xl bg-white/5 hover:bg-white hover:text-black transition-colors"
          >
            {min} min
          </button>
        {/each}
      </div>
    {/if}

    <!-- Share / Copy Link -->
    <button
      type="button"
      onclick={() => { onCopyLink(track); onClose(); }}
      class="flex w-full items-center gap-3.5 rounded-2xl px-3.5 py-3 text-sm text-white/90 hover:bg-white/10 active:bg-white/15 transition-colors text-left"
    >
      <Icon name="share" size={20} class="text-muted-fg shrink-0" />
      <span>Share Song Link</span>
    </button>

    <!-- Remove from Playlist (Only if inside a custom playlist) -->
    {#if inPlaylistId && inPlaylistId !== 'favs' && onRemoveFromPlaylist}
      <button
        type="button"
        onclick={() => { onRemoveFromPlaylist(track); onClose(); }}
        class="flex w-full items-center gap-3.5 rounded-2xl px-3.5 py-3 text-sm text-rose-400 hover:bg-rose-500/10 active:bg-rose-500/20 transition-colors text-left font-medium"
      >
        <Icon name="trash" size={20} class="text-rose-400 shrink-0" />
        <span>Remove from this Playlist</span>
      </button>
    {/if}
  </div>

  <!-- Close Button -->
  <button
    type="button"
    onclick={onClose}
    class="rm-btn-ghost w-full mt-2 py-3 rounded-2xl font-semibold text-sm text-center shrink-0 cursor-pointer"
  >
    Close
  </button>
</div>
