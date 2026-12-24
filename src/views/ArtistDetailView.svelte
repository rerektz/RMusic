<script lang="ts">
  import type { ArtistDetail, TrackInfo } from '../types';
  import TrackRow from '../components/TrackRow.svelte';
  import Icon from '../components/Icon.svelte';

  interface Props {
    artistDetail: ArtistDetail | null;
    currentTrack: TrackInfo | null;
    isPlaying: boolean;
    downloadedTracks: Array<{ video_id: string }>;
    isArtistSaved: boolean;
    onSelectTrack: (index: number, tracks: TrackInfo[]) => void;
    onToggleSaveArtist: () => void;
    onStartRadio: (track: TrackInfo) => void;
    onTrackMenu: (track: TrackInfo, e: MouseEvent) => void;
    onArtistClick: (artist: string, artistId?: string) => void;
    onSelectAlbum: (albumId: string) => void;
  }

  let {
    artistDetail,
    currentTrack,
    isPlaying,
    downloadedTracks,
    isArtistSaved,
    onSelectTrack,
    onToggleSaveArtist,
    onStartRadio,
    onTrackMenu,
    onArtistClick,
    onSelectAlbum
  }: Props = $props();
</script>

{#if !artistDetail}
  <div class="space-y-6" role="status" aria-live="polite" aria-label="Loading artist">
    <div class="-mx-5 sm:-mx-7 lg:-mx-10 -mt-4 sm:-mt-6 h-[220px] sm:h-[280px] md:h-[320px] bg-panel animate-pulse flex items-end p-6 sm:px-10">
      <div class="space-y-3 w-full max-w-md">
        <div class="h-3 w-20 rounded bg-white/[0.08]"></div>
        <div class="h-8 w-56 rounded bg-white/[0.1]"></div>
        <div class="flex gap-2.5 pt-1">
          <div class="h-9 w-24 rounded-full bg-white/[0.12]"></div>
          <div class="h-9 w-24 rounded-full bg-white/[0.06]"></div>
        </div>
      </div>
    </div>
    <div class="space-y-2.5">
      {#each [0, 1, 2, 3, 4, 5] as _i}
        <div class="flex items-center gap-3 px-2 py-2 animate-pulse">
          <div class="h-11 w-11 rounded-lg bg-panel shrink-0"></div>
          <div class="flex-1 space-y-2">
            <div class="h-3.5 w-3/5 max-w-[240px] rounded bg-panel"></div>
            <div class="h-3 w-2/5 max-w-[140px] rounded bg-panel"></div>
          </div>
          <div class="h-3 w-9 rounded bg-panel shrink-0"></div>
        </div>
      {/each}
    </div>
  </div>
{:else}
  <div class="space-y-8">
    <!-- Full-Bleed Cinematic Hero -->
    <div class="relative overflow-hidden -mx-5 sm:-mx-7 lg:-mx-10 -mt-4 sm:-mt-6 px-4 sm:px-6 lg:px-10 pt-8 pb-6 min-h-[196px] sm:min-h-[260px] md:min-h-[320px] flex items-end">
      {#if artistDetail.header_image_url}
        <div
          class="absolute inset-0 bg-cover bg-center opacity-65 pointer-events-none"
          style="background-image: url('{artistDetail.header_image_url}');"
        ></div>
      {/if}
      <div class="absolute inset-0 bg-gradient-to-t from-black md:from-[#08080a]/92 via-black/55 md:via-[#08080a]/45 to-transparent pointer-events-none"></div>
      <div class="absolute inset-0 bg-gradient-to-r from-black/85 md:from-[#08080a]/80 via-transparent to-transparent pointer-events-none"></div>

      <!-- Left Hero Typography & Actions -->
      <div class="relative z-10 max-w-2xl space-y-2.5 sm:space-y-4">
        <h1 class="text-3xl sm:text-5xl md:text-6xl font-bold text-white tracking-tight leading-none drop-shadow-lg">
          {artistDetail.name}
        </h1>
        {#if artistDetail.subscriber_count}
          <p class="text-xs sm:text-sm text-white/75 font-medium tracking-wide tabular-nums">
            {(artistDetail.subscriber_count).toLocaleString()} monthly listeners
          </p>
        {:else}
          <p class="text-xs sm:text-sm text-white/75 font-medium tracking-wide">
            Verified Artist
          </p>
        {/if}

        <div class="flex items-center gap-2.5 sm:gap-3 pt-1">
          {#if artistDetail.tracks.length > 0}
            <button
              type="button"
              onclick={() => onSelectTrack(0, artistDetail!.tracks)}
              class="rm-btn-primary h-10 sm:h-11 px-6 rounded-full text-sm font-semibold flex items-center gap-2 shrink-0 cursor-pointer"
              title="Play Popular"
            >
              <Icon name="play" size={15} filled={true} class="text-current" />
              <span>Play</span>
            </button>
          {/if}
          <button
            type="button"
            onclick={onToggleSaveArtist}
            class="rm-btn-ghost h-10 sm:h-11 rounded-full px-5 text-xs sm:text-sm font-semibold inline-flex items-center gap-1.5 cursor-pointer"
            style={isArtistSaved ? 'color: var(--accent-primary, #2dd4bf); box-shadow: inset 0 1px 0 rgba(255,255,255,0.12), inset 0 0 0 1px color-mix(in oklab, var(--accent-primary, #2dd4bf) 38%, transparent); background-color: color-mix(in oklab, var(--accent-primary, #2dd4bf) 10%, transparent);' : ''}
          >
            {#if isArtistSaved}
              <Icon name="check" size={14} class="shrink-0" />
              <span>Following</span>
            {:else}
              <span>Follow</span>
            {/if}
          </button>
          {#if artistDetail.tracks.length > 0}
            <button
              type="button"
              onclick={() => onStartRadio(artistDetail!.tracks[0])}
              class="rm-btn-ghost h-10 sm:h-11 rounded-full px-4 text-xs sm:text-sm font-semibold inline-flex items-center gap-1.5 cursor-pointer"
            >
              <Icon name="infinity" size={15} class="shrink-0" />
              <span>Radio</span>
            </button>
          {/if}
        </div>
      </div>
    </div>

    <!-- 2-COLUMN DESKTOP SPLIT: Popular (Left) & Discography (Right) (Ref 5) -->
    <div class="grid grid-cols-1 lg:grid-cols-12 gap-8 items-start">
      <!-- LEFT COLUMN: Popular Top Tracks (Ref 5) -->
      <div class="lg:col-span-6 space-y-4">
        <h3 class="text-xl font-bold text-white tracking-tight">Popular</h3>
        {#if artistDetail.tracks.length > 0}
          <div class="space-y-1">
            {#each artistDetail.tracks.slice(0, 8) as t, idx}
              <TrackRow
                track={t}
                index={idx}
                isCurrent={currentTrack?.id === t.id}
                {isPlaying}
                isDownloaded={downloadedTracks.some(d => d.video_id === t.id)}
                onPlay={() => onSelectTrack(idx, artistDetail!.tracks)}
                onMenu={(e) => onTrackMenu(t, e)}
                onArtistClick={() => onArtistClick(t.artist, t.artist_id || undefined)}
              />
            {/each}
          </div>
        {:else}
          <p class="text-sm text-muted-fg py-6">No tracks listed.</p>
        {/if}
      </div>

      <!-- RIGHT COLUMN: Discography Grid (Ref 5) -->
      <div class="lg:col-span-6 space-y-4">
        <h3 class="text-xl font-bold text-white tracking-tight">Discography</h3>
        {#if artistDetail.albums.length > 0}
          <div class="grid grid-cols-2 sm:grid-cols-3 gap-4 sm:gap-5">
            {#each artistDetail.albums.slice(0, 6) as alb}
              <div
                role="button"
                tabindex="0"
                onclick={() => onSelectAlbum(alb.id)}
                onkeydown={(e) => e.key === 'Enter' && onSelectAlbum(alb.id)}
                class="group cursor-pointer active:scale-[0.98] transition-transform"
              >
                <div class="aspect-square w-full rounded-2xl overflow-hidden bg-neutral-900 ring-1 ring-inset ring-white/[0.08]">
                  <img src={alb.cover_url} alt="" class="h-full w-full object-cover transition-transform duration-300" />
                </div>
                <h4 class="mt-2 truncate text-sm font-semibold text-white group-hover:text-white/85 transition-colors">{alb.name}</h4>
                {#if alb.year}
                  <p class="truncate text-xs text-muted-fg mt-0.5">{alb.year}</p>
                {/if}
              </div>
            {/each}
          </div>
        {:else}
          <p class="text-sm text-muted-fg py-6">No albums found.</p>
        {/if}
      </div>
    </div>
  </div>
{/if}
