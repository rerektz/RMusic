<script lang="ts">
  import type { CollectionDetail, TrackInfo } from '../types';
  import TrackRow from '../components/TrackRow.svelte';
  import Icon from '../components/Icon.svelte';
  import { getHighResCoverUrl } from '../utils/audioInfo';
import { shuffleFisherYates } from '../utils/shuffle';

  interface Props {
    collectionDetail: CollectionDetail | null;
    currentTrack: TrackInfo | null;
    isPlaying: boolean;
    downloadedTracks: Array<{ video_id: string }>;
    isAlbumSaved: boolean;
    onSelectTrack: (index: number, tracks: TrackInfo[]) => void;
    onToggleSaveAlbum: () => void;
    onTrackMenu: (track: TrackInfo, e: MouseEvent) => void;
    onArtistClick: (artist: string) => void;
    onTriggerDownload?: (track: TrackInfo) => void;
    onDownloadAll?: (tracks: TrackInfo[]) => void;
    onTogglePlay?: () => void;
  }

  let {
    collectionDetail,
    currentTrack,
    isPlaying,
    downloadedTracks,
    isAlbumSaved,
    onSelectTrack,
    onToggleSaveAlbum,
    onTrackMenu,
    onArtistClick,
    onTriggerDownload,
    onDownloadAll,
    onTogglePlay
  }: Props = $props();

  let filterQuery = $state('');
  let sortMode = $state<'default' | 'title' | 'artist' | 'duration'>('default');

  let filteredTracks = $derived.by(() => {
    const list = collectionDetail?.tracks || [];
    const q = filterQuery.trim().toLowerCase();
    const res = q
      ? list.filter(t => t.title.toLowerCase().includes(q) || t.artist.toLowerCase().includes(q))
      : list;
    if (sortMode === 'title') return [...res].sort((a, b) => a.title.localeCompare(b.title));
    if (sortMode === 'artist') return [...res].sort((a, b) => a.artist.localeCompare(b.artist));
    if (sortMode === 'duration') return [...res].sort((a, b) => (b.duration_secs || 0) - (a.duration_secs || 0));
    return res;
  });

  let heroSentinelEl = $state<HTMLDivElement | null>(null);
  let isHeroScrolled = $state(false);

  $effect(() => {
    const el = heroSentinelEl;
    if (!el || !collectionDetail) {
      isHeroScrolled = false;
      return;
    }
    const scrollRoot = el.closest('main');
    const obs = new IntersectionObserver(
      (entries) => {
        const entry = entries[0];
        if (!entry) return;
        const rootTop = entry.rootBounds?.top ?? 80;
        isHeroScrolled = !entry.isIntersecting && entry.boundingClientRect.top < rootTop;
      },
      { root: scrollRoot, threshold: 0 }
    );
    obs.observe(el);
    return () => obs.disconnect();
  });
</script>

{#if !collectionDetail}
  <div class="space-y-6 pt-2" role="status" aria-live="polite" aria-label="Loading album">
    <div class="flex flex-col sm:flex-row items-center sm:items-end gap-5 pb-2 animate-pulse">
      <div class="w-40 h-40 sm:w-48 sm:h-48 rounded-2xl bg-panel shrink-0"></div>
      <div class="flex-1 flex flex-col items-center sm:items-start space-y-3 w-full">
        <div class="h-6 w-52 rounded bg-panel"></div>
        <div class="h-4 w-36 rounded bg-panel"></div>
        <div class="flex gap-2.5 pt-2">
          <div class="h-10 w-28 rounded-full bg-panel"></div>
          <div class="h-10 w-10 rounded-full bg-panel"></div>
        </div>
      </div>
    </div>
    <div class="space-y-2.5">
      {#each [0, 1, 2, 3, 4, 5] as _i}
        <div class="flex items-center gap-3 px-2 py-2 animate-pulse">
          <div class="h-4 w-5 rounded bg-panel shrink-0"></div>
          <div class="h-11 w-11 rounded-lg bg-panel shrink-0"></div>
          <div class="flex-1 space-y-2">
            <div class="h-3.5 w-3/5 max-w-[230px] rounded bg-panel"></div>
            <div class="h-3 w-2/5 max-w-[140px] rounded bg-panel"></div>
          </div>
          <div class="h-3 w-9 rounded bg-panel shrink-0"></div>
        </div>
      {/each}
    </div>
  </div>
{:else}
  <div class="relative">
    <div class="sticky top-2 z-20 h-0 overflow-visible pointer-events-none">
      {#if isHeroScrolled}
        <div class="pointer-events-auto flex items-center justify-between gap-3 px-3.5 py-2 rounded-2xl bc-glass-dock ring-1 ring-white/[0.12] animate-menu-open">
          <div class="flex items-center gap-2.5 min-w-0">
            <img src={getHighResCoverUrl(collectionDetail.thumbnail_url, 'thumb')} alt="" class="h-8 w-8 rounded-lg object-cover bg-neutral-900 shrink-0" />
            <div class="min-w-0">
              <p class="text-xs sm:text-sm font-bold text-white truncate leading-tight">{collectionDetail.title}</p>
              {#if collectionDetail.author}
                <p class="text-[11px] text-muted-fg truncate leading-tight">{collectionDetail.author}</p>
              {/if}
            </div>
          </div>
          {#if collectionDetail.tracks.length > 0}
            <div class="flex items-center gap-1.5 shrink-0">
              <button
                type="button"
                onclick={() => {
                  if (isPlaying && collectionDetail!.tracks.some(t => t.id === currentTrack?.id)) {
                    onTogglePlay ? onTogglePlay() : onSelectTrack(0, filteredTracks.length > 0 ? filteredTracks : collectionDetail!.tracks);
                  } else {
                    onSelectTrack(0, filteredTracks.length > 0 ? filteredTracks : collectionDetail!.tracks);
                  }
                }}
                class="h-8 px-3.5 rounded-full bg-white text-black text-xs font-semibold flex items-center gap-1.5 hover:bg-white/85 active:scale-95 transition-[background-color,color,transform,opacity,width,height]"
              >
                {#if isPlaying && collectionDetail.tracks.some(t => t.id === currentTrack?.id)}
                  <Icon name="pause" size={13} class="fill-current" />
                  <span>Pause</span>
                {:else}
                  <Icon name="play" size={13} class="fill-current" />
                  <span>Play</span>
                {/if}
              </button>
              {#if collectionDetail.tracks.length > 1}
                <button
                  type="button"
                  aria-label="Shuffle"
                  onclick={() => onSelectTrack(0, shuffleFisherYates(collectionDetail!.tracks))}
                  class="h-8 w-8 rounded-full bg-white/[0.1] hover:bg-white/[0.18] text-white flex items-center justify-center active:scale-95 transition-[background-color,color,transform,opacity,width,height]"
                  title="Shuffle"
                >
                  <Icon name="shuffle" size={14} />
                </button>
              {/if}
            </div>
          {/if}
        </div>
      {/if}
    </div>
  <div class="space-y-6 relative">
    <!-- Subtle Blurred Artwork Aura -->
    {#if collectionDetail.thumbnail_url}
      <div
        class="pointer-events-none absolute -top-12 -inset-x-8 h-64 opacity-25 blur-3xl -z-10 bg-cover bg-center"
        style="background-image: url('{getHighResCoverUrl(collectionDetail.thumbnail_url, 'card')}');"
      ></div>
    {/if}

    <!-- Frameless BitChord Editorial Album Header -->
    <div class="flex flex-col sm:flex-row items-center sm:items-end gap-5 sm:gap-7 pb-2">
      <img src={getHighResCoverUrl(collectionDetail.thumbnail_url, 'card')} alt="" class="h-40 w-40 sm:h-48 sm:w-48 rounded-2xl object-cover ring-1 ring-inset ring-white/[0.1] bg-neutral-900 shrink-0" />
      <div class="space-y-1.5 sm:space-y-2 text-center sm:text-left flex-1 min-w-0">
        <span class="text-[11px] uppercase font-semibold text-muted-fg tracking-[0.14em]">
          {collectionDetail.id.startsWith('mood_') ? 'Station' : 'Album'}
        </span>
        <h2 class="text-2xl sm:text-3xl font-bold text-white tracking-tight truncate">{collectionDetail.title}</h2>
        <p class="text-xs sm:text-sm text-muted-fg tabular-nums">
          {#if collectionDetail.id.startsWith('mood_')}
            <span class="text-white/75 font-medium">{collectionDetail.author}</span>
          {:else}
            By <button type="button" onclick={() => onArtistClick(collectionDetail?.author || '')} class="font-semibold text-white hover:underline">{collectionDetail.author || 'Various Artists'}</button>
            {#if collectionDetail.year} • {collectionDetail.year}{/if}
          {/if}
          • {collectionDetail.tracks.length} songs
        </p>
      </div>
    </div>

    <!-- ACTION BAR -->
    <div class="flex flex-col sm:flex-row sm:items-center justify-between gap-3 py-1">
      <div class="grid grid-cols-2 sm:flex sm:items-center gap-2.5">
        {#if collectionDetail.tracks.length > 0}
          <button
            type="button"
            onclick={() => {
              if (isPlaying && collectionDetail.tracks.some(t => t.id === currentTrack?.id)) {
                onTogglePlay ? onTogglePlay() : onSelectTrack(0, filteredTracks.length > 0 ? filteredTracks : collectionDetail!.tracks);
              } else {
                onSelectTrack(0, filteredTracks.length > 0 ? filteredTracks : collectionDetail!.tracks);
              }
            }}
            class="rm-btn-primary h-10 px-6 rounded-full flex items-center justify-center gap-2 text-sm font-semibold shrink-0 cursor-pointer"
            title="Play"
          >
            {#if isPlaying && collectionDetail.tracks.some(t => t.id === currentTrack?.id)}
              <Icon name="pause" size={16} class="fill-current" />
              <span>Pause</span>
            {:else}
              <Icon name="play" size={16} class="fill-current" />
              <span>Play</span>
            {/if}
          </button>
        {/if}

        {#if collectionDetail.tracks.length > 1}
          <button
            type="button"
            onclick={() => {
              const shuffled = shuffleFisherYates(collectionDetail!.tracks);
              onSelectTrack(0, shuffled);
            }}
            class="rm-btn-ghost h-10 px-6 rounded-full flex items-center justify-center gap-2 text-sm font-semibold shrink-0 cursor-pointer"
            title="Shuffle"
          >
            <Icon name="shuffle" size={16} />
            <span>Shuffle</span>
          </button>
        {/if}
      </div>

      <div class="flex items-center justify-center sm:justify-end gap-2">
        <!-- ADD / SAVE BUTTON -->
        <button
          type="button"
          onclick={onToggleSaveAlbum}
          class="h-9 w-9 sm:h-10 sm:w-10 rounded-full flex items-center justify-center active:scale-90 transition-[background-color,color,transform,opacity,width,height] shrink-0 {isAlbumSaved ? 'text-white bg-white/[0.16]' : 'bg-white/[0.07] text-white/75 hover:text-white hover:bg-white/12'}"
          title={isAlbumSaved ? 'Saved in Library' : 'Add to Library'}
        >
          {#if isAlbumSaved}
            <Icon name="check" size={16} />
          {:else}
            <Icon name="plus" size={16} />
          {/if}
        </button>

        <!-- DOWNLOAD BUTTON -->
        {#if onDownloadAll || onTriggerDownload}
          {@const allColDownloaded = collectionDetail.tracks.length > 0 && collectionDetail.tracks.every(t => downloadedTracks.some(d => d.video_id === t.id))}
          <button
            type="button"
            onclick={() => {
              if (!collectionDetail) return;
              const pending = collectionDetail.tracks.filter(t => !downloadedTracks.some(d => d.video_id === t.id));
              if (pending.length === 0) return;
              if (onDownloadAll) onDownloadAll(pending);
              else for (const tr of pending) onTriggerDownload!(tr);
            }}
            class="h-9 w-9 sm:h-10 sm:w-10 rounded-full flex items-center justify-center active:scale-90 transition-[background-color,color,transform,opacity,width,height] shrink-0 {allColDownloaded ? 'text-white bg-white/[0.16]' : 'bg-white/[0.07] text-white/75 hover:text-white hover:bg-white/12'}"
            title={allColDownloaded ? 'Downloaded' : 'Download all tracks'}
          >
            <Icon name="download" size={16} downloadState={allColDownloaded ? 'downloaded' : 'idle'} />
          </button>
        {/if}

        <!-- MORE OPTIONS -->
        <button
          type="button"
          onclick={(e) => {
            if (collectionDetail.tracks.length > 0) {
              onTrackMenu(collectionDetail.tracks[0], e);
            }
          }}
          class="h-9 w-9 sm:h-10 sm:w-10 rounded-full bg-white/[0.06] flex items-center justify-center text-white/75 hover:text-white hover:bg-white/10 active:scale-90 transition-[background-color,color,transform,opacity,width,height] shrink-0"
          title="More Options"
        >
          <Icon name="more-horizontal" size={16} />
        </button>
      </div>
    </div>

    <div bind:this={heroSentinelEl} class="h-px w-full pointer-events-none" aria-hidden="true"></div>

    {#if collectionDetail.tracks.length > 3}
      <div class="flex items-center justify-between gap-2 px-0.5">
        <div class="relative flex-1 min-w-0 sm:max-w-xs">
          <Icon name="search" size={16} class="absolute left-3 top-1/2 -translate-y-1/2 text-muted-fg pointer-events-none" />
          <input
            type="text"
            bind:value={filterQuery}
            placeholder="Search tracks..."
            class="w-full h-9 rounded-xl bg-white/[0.06] border border-white/10 focus:border-white/30 pl-8 pr-7 text-xs text-white placeholder-muted-fg outline-none transition-[background-color,color,transform,opacity,width,height]"
          />
          {#if filterQuery}
            <button
              type="button"
              onclick={() => (filterQuery = '')}
              class="absolute right-2.5 top-1/2 -translate-y-1/2 text-xs text-muted-fg hover:text-white"
            >
              <Icon name="x" size={13} />
            </button>
          {/if}
        </div>
        <div class="flex items-center gap-1.5 shrink-0">
          <span class="hidden sm:inline text-[11px] text-muted-fg">Sort:</span>
          <select
            bind:value={sortMode}
            class="h-9 rounded-xl bg-white/[0.06] border border-white/10 px-2.5 text-xs font-semibold text-white outline-none cursor-pointer max-w-[130px]"
          >
            <option value="default" class="bg-panel">Default</option>
            <option value="title" class="bg-panel">Title (A-Z)</option>
            <option value="artist" class="bg-panel">Artist (A-Z)</option>
            <option value="duration" class="bg-panel">Duration</option>
          </select>
        </div>
      </div>
    {/if}

    <!-- Tracks List -->
    <div class="hidden sm:flex items-center gap-3 px-3 pb-1.5 mb-1 border-b border-white/[0.06] text-[10px] font-semibold uppercase tracking-[0.12em] text-muted-fg/80 select-none">
      <span class="w-7 text-center shrink-0">#</span>
      <span class="flex-1 min-w-0">Title</span>
      <span class="w-16 text-right pr-2 shrink-0">Duration</span>
    </div>
    <div class="divide-y divide-white/[0.04]">
      {#each filteredTracks as t, idx (t.id + '_' + idx)}
        <TrackRow
          track={t}
          index={idx}
          isCurrent={currentTrack?.id === t.id}
          {isPlaying}
          isDownloaded={downloadedTracks.some(d => d.video_id === t.id)}
          onPlay={() => onSelectTrack(idx, filteredTracks)}
          onMenu={(e) => onTrackMenu(t, e)}
          onArtistClick={() => onArtistClick(t.artist)}
        />
      {/each}
    </div>
  </div>
  </div>
{/if}
