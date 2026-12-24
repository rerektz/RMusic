<script lang="ts">
  import type { DownloadedTrackInfo, DownloadProgress, TrackInfo } from '../types';
  import Icon from '../components/Icon.svelte';

  interface Props {
    downloadedTracks: DownloadedTrackInfo[];
    activeDownloads: DownloadProgress[];
    currentTrack: TrackInfo | null;
    isPlaying: boolean;
    offlineModeOnly: boolean;
    downloadError: string | null;
    cacheSizeMb?: number | null;
    onRetryDownloads: () => void;
    onToggleOfflineMode: () => void;
    onPlayOffline: (shuffle: boolean) => void;
    onPlayDownloadedTrack: (track: DownloadedTrackInfo) => void;
    onDeleteDownloadedTrack?: (videoId: string) => void;
    onRetryDownload: (download: DownloadProgress) => void;
    onClearCache: () => void;
    onExplore?: () => void;
  }

  let {
    downloadedTracks,
    activeDownloads,
    currentTrack,
    isPlaying,
    offlineModeOnly,
    downloadError,
    cacheSizeMb = null,
    onRetryDownloads,
    onToggleOfflineMode,
    onPlayOffline,
    onPlayDownloadedTrack,
    onDeleteDownloadedTrack,
    onRetryDownload,
    onClearCache,
    onExplore
  }: Props = $props();

  let searchQuery = $state('');
  let downloadFilter = $state<'all' | 'active' | 'saved'>('all');
</script>

<div class="space-y-5 max-w-4xl mx-auto pb-4">
  <!-- Top Header & Master Control Card -->
  <div class="p-4 sm:p-5 rounded-2xl bg-panel sm:bg-white/[0.045] ring-1 ring-inset ring-white/[0.07] space-y-3.5">
    <div class="flex items-center justify-between gap-3">
      <div class="flex items-center gap-3 min-w-0">
        <div class="w-10 h-10 rounded-xl bg-white/[0.08] text-white flex items-center justify-center shrink-0">
          <Icon name="download" size={18} downloadState="downloaded" />
        </div>
        <div class="min-w-0">
          <h2 class="text-lg sm:text-2xl font-bold text-white tracking-tight truncate">Downloads</h2>
          <p class="text-[11px] sm:text-xs text-muted-fg truncate">Play your saved tracks offline</p>
        </div>
      </div>

      <!-- Offline Mode Only Toggle -->
      <div class="flex items-center gap-2.5 bg-white/[0.06] px-3 py-1.5 rounded-full shrink-0">
        <span class="text-xs font-semibold text-white/75 hidden sm:inline">Offline Only</span>
        <button
          type="button"
          onclick={onToggleOfflineMode}
          class="relative inline-flex h-6 w-11 items-center rounded-full transition-colors {offlineModeOnly ? 'bg-white' : 'bg-[#39393d]'}"
          aria-label="Toggle offline only mode"
          aria-pressed={offlineModeOnly}
        >
          <span class="inline-block h-5 w-5 transform rounded-full bg-white shadow transition-transform {offlineModeOnly ? 'translate-x-5.5' : 'translate-x-0.5'}"></span>
        </button>
      </div>
    </div>

    <div class="flex flex-wrap items-center justify-between gap-2 pt-3 border-t border-white/[0.06] text-xs font-semibold">
      <div class="flex items-center gap-4">
        <span class="text-white/75 tabular-nums">Saved: {((downloadedTracks.reduce((acc, dt) => acc + (dt.size_bytes || 0), 0)) / (1024 * 1024)).toFixed(1)} MB</span>
        <span class="text-muted-fg tabular-nums">Cache: {cacheSizeMb !== null && cacheSizeMb !== undefined ? `${cacheSizeMb.toFixed(1)} MB` : '—'}</span>
      </div>
      <button
        type="button"
        onclick={onClearCache}
        class="text-[11px] font-semibold text-white/75 hover:text-white bg-white/[0.08] hover:bg-white/[0.14] px-3 py-1 rounded-full transition-colors cursor-pointer"
      >
        Clear Cache
      </button>
    </div>
  </div>

  {#if downloadError}
    <div class="flex items-center justify-between gap-3 rounded-2xl border border-rose-400/20 bg-rose-500/10 px-4 py-3 text-sm text-rose-100" role="alert">
      <span>{downloadError}</span>
      <button type="button" class="shrink-0 rounded-lg bg-white/10 px-3 py-1.5 text-xs font-semibold hover:bg-white/15" onclick={onRetryDownloads}>Retry</button>
    </div>
  {/if}

  <!-- Active Download Queue -->
  {#if activeDownloads.length > 0}
    <div class="p-4 rounded-2xl bg-panel border border-white/[0.12] space-y-3">
      <div class="flex items-center justify-between">
        <span class="text-xs font-bold uppercase tracking-wider text-white flex items-center gap-2">
          <span class="h-2 w-2 rounded-full bg-white animate-pulse"></span>
          Downloading ({activeDownloads.length})
        </span>
      </div>
      <div class="space-y-2">
        {#each activeDownloads as ad}
           <div class="p-3 rounded-xl bg-black/40 border border-white/5 space-y-1.5" role="status" aria-live="polite">
            <div class="flex items-center justify-between text-xs">
              <span class="font-semibold text-white truncate max-w-xs">{ad.title || ad.video_id}</span>
               <span class="text-muted-fg font-mono text-[11px]">{ad.progress_percent.toFixed(0)}% • {ad.speed_kbps.toFixed(0)} KB/s</span>
               {#if ad.status === 'Failed'}
                 <button type="button" class="ml-2 rounded-lg bg-rose-500/15 px-2 py-1 text-[11px] font-semibold text-rose-300 hover:bg-rose-500/25" onclick={() => onRetryDownload(ad)}>Retry</button>
               {/if}
            </div>
            <div class="h-1.5 w-full rounded-full bg-white/10 overflow-hidden">
              <div class="h-full bg-white transition-[width] duration-300 ease-out rounded-full" style="width: {ad.progress_percent}%"></div>
            </div>
          </div>
        {/each}
      </div>
    </div>
  {/if}

  <!-- Offline Controls & Search -->
  <div class="space-y-3">
    <!-- Search Offline Songs -->
    <div class="relative w-full sm:max-w-sm">
        <input
          type="search"
          bind:value={searchQuery}
          placeholder="Search saved tracks..."
          class="w-full h-10 rounded-full bg-white/[0.07] ring-1 ring-inset ring-white/[0.1] pl-9 pr-8 text-xs sm:text-sm text-white placeholder-muted-fg outline-none focus:ring-white/25"
        />
        <div class="absolute left-3 top-1/2 -translate-y-1/2 text-muted-fg pointer-events-none">
          <Icon name="search" size={16} />
        </div>
        {#if searchQuery}
          <button
            type="button"
            onclick={() => (searchQuery = '')}
            class="absolute right-2.5 top-1/2 -translate-y-1/2 text-muted-fg hover:text-white text-xs p-1"
            aria-label="Clear search"
          >
            <Icon name="x" size={14} />
          </button>
        {/if}
    </div>

    <div class="flex flex-wrap items-center justify-between gap-2.5">
      <div class="flex gap-2 overflow-x-auto no-scrollbar" role="tablist" aria-label="Download filter">
        {#each [
          { id: 'all', label: `All (${downloadedTracks.length + activeDownloads.length})` },
          { id: 'active', label: `Downloading (${activeDownloads.length})` },
          { id: 'saved', label: `Saved (${downloadedTracks.length})` }
        ] as filter}
          <button type="button" role="tab" aria-selected={downloadFilter === filter.id} onclick={() => (downloadFilter = filter.id as typeof downloadFilter)} class="shrink-0 rounded-full px-3 py-1.5 text-[11px] font-semibold {downloadFilter === filter.id ? 'bg-white text-black' : 'bg-panel ring-1 ring-white/[0.07] text-white/75 hover:text-white'}">{filter.label}</button>
        {/each}
      </div>

      <!-- Instant Offline Playback Buttons -->
      {#if downloadedTracks.length > 0}
        <div class="flex items-center gap-2 shrink-0">
          <button
            type="button"
            onclick={() => onPlayOffline(false)}
            class="flex items-center justify-center gap-1.5 rounded-full bg-white px-3.5 py-1.5 text-xs font-semibold text-black hover:bg-white/85 active:scale-95 transition-[background-color,color,transform,opacity,width,height] shadow-lg"
          >
            <Icon name="play" size={14} class="fill-black" />
            <span>Play Offline</span>
          </button>
          <button
            type="button"
            onclick={() => onPlayOffline(true)}
            class="flex items-center justify-center gap-1.5 rounded-full bg-panel2 hover:bg-panel2 ring-1 ring-white/[0.08] px-3 py-1.5 text-xs font-semibold text-white transition-[background-color,color,transform,opacity,width,height] active:scale-95"
          >
            <Icon name="shuffle" size={14} />
            <span>Shuffle</span>
          </button>
        </div>
      {/if}
    </div>

    <!-- Offline Songs List -->
    {#if downloadFilter === 'active'}
      {#if activeDownloads.length === 0}
        <div class="py-14 text-center text-sm text-muted-fg">No active downloads.</div>
      {/if}
    {:else if downloadedTracks.length === 0}
      <div class="py-16 text-center space-y-3">
        <div class="w-12 h-12 mx-auto rounded-2xl bg-panel border border-white/[0.08] flex items-center justify-center text-muted-fg">
          <Icon name="download" size={22} />
        </div>
        <div class="space-y-1">
          <p class="text-sm font-bold text-white">No downloaded tracks yet</p>
          <p class="text-xs text-muted-fg max-w-xs mx-auto">
            Tap the menu (⋮) on any track and choose Download to listen offline anytime.
          </p>
        </div>
        {#if onExplore}
          <button
            type="button"
            onclick={onExplore}
            class="mt-1 px-5 py-2 rounded-full bg-white text-black text-xs font-semibold hover:bg-white/85 transition-transform active:scale-95 cursor-pointer"
          >
            Explore Music
          </button>
        {/if}
      </div>
    {:else}
      {@const filtered = searchQuery.trim()
        ? downloadedTracks.filter(t => t.title.toLowerCase().includes(searchQuery.toLowerCase()) || t.artist.toLowerCase().includes(searchQuery.toLowerCase()))
        : downloadedTracks}
       {#if filtered.length === 0}
         <div class="py-14 text-center space-y-2.5">
           <p class="text-sm font-bold text-white">No matching tracks</p>
           <p class="text-xs text-muted-fg">Try a different keyword or clear your search.</p>
           <button
             type="button"
             onclick={() => (searchQuery = '')}
             class="mt-1 px-4 py-1.5 rounded-full bg-white/[0.1] hover:bg-white/[0.16] text-white text-xs font-semibold transition-colors cursor-pointer"
           >
             Clear search
           </button>
         </div>
       {:else}
        <div class="divide-y divide-white/[0.06]">
        {#each filtered as dt (dt.video_id)}
          {@const coverSrc = dt.cover_data_url || (dt.video_id ? `https://i.ytimg.com/vi/${dt.video_id}/mqdefault.jpg` : '')}
          <div class="flex items-center justify-between py-2.5 px-1.5 rounded-xl hover:bg-white/[0.05] active:bg-white/10 transition-[background-color,color,transform,opacity,width,height] group">
            <div
              role="button"
              tabindex="0"
              onclick={() => onPlayDownloadedTrack(dt)}
              onkeydown={(e) => e.key === 'Enter' && onPlayDownloadedTrack(dt)}
              class="flex items-center gap-3 min-w-0 flex-1 cursor-pointer mr-2"
            >
              <div class="relative flex h-11 w-11 items-center justify-center rounded-xl overflow-hidden bg-white/[0.08] text-white font-bold shrink-0 ring-1 ring-inset ring-white/[0.08]">
                {#if coverSrc}
                  <img
                    src={coverSrc}
                    alt=""
                    loading="lazy"
                    decoding="async"
                    onerror={(e) => { (e.currentTarget as HTMLImageElement).style.display = 'none'; }}
                    class="h-full w-full object-cover"
                  />
                {:else}
                  <Icon name="music" size={17} class="text-muted-fg" />
                {/if}
                {#if currentTrack?.id === dt.video_id && isPlaying}
                  <div class="absolute inset-0 bg-black/55 flex items-center justify-center">
                    <Icon name="equalizer" size={16} class="text-white" />
                  </div>
                {:else}
                  <div class="absolute inset-0 bg-black/45 opacity-0 group-hover:opacity-100 transition-opacity flex items-center justify-center">
                    <Icon name="play" size={16} class="fill-current text-white" />
                  </div>
                {/if}
              </div>
              <div class="min-w-0 flex-1">
                <h4 class="truncate text-xs sm:text-sm text-white {currentTrack?.id === dt.video_id ? 'font-bold' : 'font-semibold'}">
                  {dt.title}
                </h4>
                <div class="flex items-center gap-1.5 text-[11px] text-muted-fg truncate mt-0.5">
                  <span class="truncate">{dt.artist}</span>
                  <span>•</span>
                  <span class="text-muted-fg tabular-nums shrink-0">{(dt.size_bytes / (1024 * 1024)).toFixed(1)} MB</span>
                </div>
              </div>
            </div>

            <div class="flex items-center gap-1.5 shrink-0">
              {#if onDeleteDownloadedTrack}
                <button
                  type="button"
                  onclick={() => onDeleteDownloadedTrack(dt.video_id)}
                  aria-label={`Remove download ${dt.title}`}
                  title="Remove download"
                  class="w-8 h-8 rounded-full bg-white/[0.06] hover:bg-rose-500/15 text-muted-fg hover:text-rose-400 flex items-center justify-center transition-[background-color,color,transform,opacity,width,height] active:scale-95"
                >
                  <Icon name="trash" size={14} />
                </button>
              {/if}
              <button
                type="button"
                onclick={() => onPlayDownloadedTrack(dt)}
                aria-label={`Play ${dt.title}`}
                class="rounded-full bg-white/[0.1] hover:bg-white text-white hover:text-black px-3.5 py-1.5 text-xs font-semibold transition-[background-color,color,transform,opacity,width,height] active:scale-95"
              >
                Play
              </button>
            </div>
          </div>
         {/each}
       </div>
       {/if}
     {/if}
  </div>
</div>
