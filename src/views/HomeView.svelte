<script lang="ts">
  import Icon from '../components/Icon.svelte';
  import { getHighResCoverUrl } from '../utils/audioInfo';
  import { matchesRegionFilter } from '../lib/engine/homeCurator';
  import type { TrackInfo, HomeFeedData } from '../types';

  interface Props {
    currentRegion?: string;
    greeting?: string;
    userDisplayName?: string;
    currentHomeFilter: string;
    isLoadingHome: boolean;
    realRecentlyPlayed: TrackInfo[];
    homeFeed: HomeFeedData;
    currentTrack: TrackInfo | null;
    isPlaying: boolean;
    onRepeatShelfTracks: (TrackInfo & { playCount?: number })[];
    allTimeTopTracks?: (TrackInfo & { playCount: number })[];
    totalLifetimePlays?: number;
    topPicksCurated?: TrackInfo[];
    dailyMixes: any[];
    personalizedShelves: any[];
    isYtLoggedIn?: boolean;
    onOpenYtSync?: () => void;
    onSelectHomeFilter: (filterId: string) => void;
    onPlaySingle: (track: TrackInfo, list: TrackInfo[]) => void;
    onTrackMenu: (track: TrackInfo, e: MouseEvent) => void;
    onOpenLocalPlaylist: (pl: any) => void;
    onPlayDailyMix: (mix: any) => void;
    onNavigateToArtist: (artist: string, artistId?: string | null) => void;
    onNavigateToCollection: (collectionId: string) => void;
    onRefreshHome?: () => void;
    activeMood?: string | null;
    loadingMood?: string | null;
    onPlayMoodStation?: (moodKey: string, moodTitle: string) => void;
    onOpenMoodStation?: (moodKey: string, moodTitle: string) => void;
    onPlayCollection?: (collectionId: string) => void;
  }

  let {
    currentRegion = 'ID',
    greeting = '',
    userDisplayName = '',
    currentHomeFilter,
    isLoadingHome,
    realRecentlyPlayed,
    homeFeed,
    currentTrack,
    isPlaying,
    onRepeatShelfTracks,
    allTimeTopTracks = [],
    totalLifetimePlays = 0,
    topPicksCurated = [],
    dailyMixes,
    personalizedShelves,
    isYtLoggedIn = false,
    activeMood = null,
    loadingMood = null,
    onOpenYtSync,
    onSelectHomeFilter,
    onPlayMoodStation,
    onOpenMoodStation,
    onPlayCollection,
    onPlaySingle,
    onTrackMenu,
    onOpenLocalPlaylist,
    onPlayDailyMix,
    onNavigateToArtist,
    onNavigateToCollection,
    onRefreshHome
  }: Props = $props();

  let isJpRegion = $derived(currentRegion === 'JP');

  let topPickTracks = $derived.by(() => {
    const curated = topPicksCurated || [];
    const base = homeFeed.tracks.length > 0 ? homeFeed.tracks : (isJpRegion ? [] : realRecentlyPlayed);
    const seen = new Set<string>();
    let list: TrackInfo[] = [];
    for (const t of [...curated, ...base]) {
      if (t?.id && !seen.has(t.id)) {
        seen.add(t.id);
        list.push(t);
      }
    }
    const filtered = list.filter(t => matchesRegionFilter(t, currentRegion));
    return filtered.length > 0 ? filtered : list;
  });

  let showAllMoods = $state(false);

  const allMoods = [
    {
      key: 'energy',
      title: 'Energy',
      subtitle: 'Workout & hype',
      bg: 'bg-[#141416] bg-gradient-to-br from-emerald-500/[0.16] via-[#141416] to-[#101012]',
      icon: 'lightning'
    },
    {
      key: 'relax',
      title: 'Relax',
      subtitle: 'Chill acoustic & lo-fi',
      bg: 'bg-[#141416] bg-gradient-to-br from-sky-500/[0.16] via-[#141416] to-[#101012]',
      icon: 'zen'
    },
    {
      key: 'feel_good',
      title: 'Feel Good',
      subtitle: 'Happy upbeat pop',
      bg: 'bg-[#141416] bg-gradient-to-br from-amber-500/[0.16] via-[#141416] to-[#101012]',
      icon: 'smile'
    },
    {
      key: 'focus',
      title: 'Focus',
      subtitle: 'Study & deep beats',
      bg: 'bg-[#141416] bg-gradient-to-br from-violet-500/[0.16] via-[#141416] to-[#101012]',
      icon: 'headphones'
    },
    {
      key: 'romance',
      title: 'Romance',
      subtitle: 'Love songs & acoustic',
      bg: 'bg-[#141416] bg-gradient-to-br from-rose-500/[0.16] via-[#141416] to-[#101012]',
      icon: 'heart'
    },
    {
      key: 'party',
      title: 'Party',
      subtitle: 'Club anthems & dance',
      bg: 'bg-[#141416] bg-gradient-to-br from-indigo-500/[0.16] via-[#141416] to-[#101012]',
      icon: 'party'
    },
    {
      key: 'melancholy',
      title: 'Melancholy',
      subtitle: 'Moody & slow anthems',
      bg: 'bg-[#141416] bg-gradient-to-br from-teal-500/[0.16] via-[#141416] to-[#101012]',
      icon: 'rain'
    },
    {
      key: 'sleep',
      title: 'Sleep',
      subtitle: 'Ambient & night lo-fi',
      bg: 'bg-[#141416] bg-gradient-to-br from-blue-500/[0.16] via-[#141416] to-[#101012]',
      icon: 'moon'
    }
  ];
</script>

<div class="space-y-9 sm:space-y-11 pb-4">
  <div class="space-y-2.5 md:space-y-4">
    <!-- DESKTOP PAGE TITLE -->
    <h1 class="hidden md:block text-[28px] leading-tight font-bold tracking-tight text-white">
      {userDisplayName && greeting ? greeting : 'Home'}
    </h1>
    {#if userDisplayName && greeting}
      <p class="md:hidden text-[13px] font-medium text-zinc-400 truncate">{greeting}</p>
    {/if}

    <!-- TOP CATEGORY CHIPS IN HORIZONTAL SCROLL BAR -->
    <div class="flex items-center gap-2 overflow-x-auto no-scrollbar py-0.5">
      {#each [
        { id: 'all', label: 'All' },
        { id: 'id_hits', label: currentRegion === 'JP' ? 'Top Hits Japan' : currentRegion === 'KR' ? 'Top Hits Korea' : currentRegion === 'US' ? 'Top Hits US' : 'Top Hits Indonesia' },
        { id: 'for_you', label: 'For You' },
        { id: 'trending', label: 'Trending' },
        { id: 'chill', label: 'Chill & Relax' },
        { id: 'rock', label: 'Energy & Rock' },
        { id: 'anime', label: 'Anime & Gaming' }
      ] as cat}
        <button
          type="button"
          onclick={() => onSelectHomeFilter(cat.id)}
          class="shrink-0 rounded-full px-3.5 sm:px-4 py-1.5 text-xs font-medium tracking-wide transition-colors active:scale-95 {currentHomeFilter === cat.id ? 'bg-white text-black font-semibold shadow-sm' : 'bg-white/[0.07] ring-1 ring-inset ring-white/[0.1] shadow-[inset_0_1px_0_rgba(255,255,255,0.08)] text-zinc-200 hover:bg-white/[0.13] hover:text-white'}"
        >
          {cat.label}
        </button>
      {/each}
    </div>
  </div>

  {#if isLoadingHome}
    {#if !homeFeed.shelves || homeFeed.shelves.length === 0}
      <!-- SKELETON SHIMMER CARDS (Zero perceived spinner lag) -->
      <div class="space-y-6 animate-pulse select-none py-2">
        <!-- Bento Grid Skeleton -->
        <div class="hidden md:grid grid-cols-3 gap-3">
          {#each Array(6) as _}
            <div class="h-14 rounded-xl bg-white/[0.04] border border-white/5 flex items-center gap-3 p-2">
              <div class="w-10 h-10 rounded-lg bg-white/10 shrink-0"></div>
              <div class="space-y-1.5 flex-1 min-w-0">
                <div class="h-3 w-3/4 rounded bg-white/10"></div>
                <div class="h-2 w-1/2 rounded bg-white/5"></div>
              </div>
            </div>
          {/each}
        </div>
        <!-- Shelves Skeleton -->
        <div class="space-y-3">
          <div class="h-4 w-36 rounded bg-white/10"></div>
          <div class="flex gap-3 overflow-hidden">
            {#each Array(5) as _}
              <div class="w-[152px] sm:w-[168px] shrink-0 space-y-2">
                <div class="aspect-square w-full rounded-2xl bg-white/[0.04] border border-white/5"></div>
                <div class="h-3 w-4/5 rounded bg-white/10"></div>
                <div class="h-2 w-1/2 rounded bg-white/5"></div>
              </div>
            {/each}
          </div>
        </div>
      </div>
    {:else}
      <div class="h-0.5 w-full bg-white/5 overflow-hidden -mt-1 mb-2 rounded-full">
        <div class="h-full w-1/3 bg-white/70 animate-pulse rounded-full"></div>
      </div>
    {/if}
  {/if}

  {#if currentHomeFilter === 'all'}
    <!-- DESKTOP QUICK-PLAY BENTO GRID (Hidden on Mobile for clean editorial flow) -->
    {#if topPickTracks.length > 0}
      <div class="hidden md:grid grid-cols-3 gap-3.5 select-none pt-0.5">
        {#each topPickTracks.slice(0, 6) as track}
          {@const isThisPlaying = currentTrack?.id === track.id && isPlaying}
          <div
            role="button"
            tabindex="0"
            onclick={() => onPlaySingle(track, topPickTracks)}
            onkeydown={(e) => (e.key === 'Enter' || e.key === ' ') && onPlaySingle(track, topPickTracks)}
            class="group h-[60px] rounded-xl {isThisPlaying ? 'bg-white/[0.13]' : 'bg-[#141416] hover:bg-[#1c1c1f]'} flex items-center justify-between p-1.5 pr-3 transition-[background-color,transform] duration-150 cursor-pointer active:scale-[0.98] overflow-hidden"
            title="{track.title} • {track.artist}"
          >
            <div class="flex items-center gap-2.5 min-w-0 flex-1">
              <div class="w-11 h-11 rounded-lg overflow-hidden bg-neutral-900 shrink-0 shadow-sm ring-1 ring-inset ring-white/[0.08]">
                <img
                  src={getHighResCoverUrl(track.thumbnail_url, 'thumb')}
                  alt=""
                  loading="lazy"
                  decoding="async"
                  class="w-full h-full object-cover group-hover:scale-105 transition-transform duration-300"
                />
              </div>
              <div class="min-w-0 flex-1 text-left">
                <h4 class="text-[13px] truncate text-white leading-tight transition-colors {isThisPlaying ? 'font-bold' : 'font-semibold'}">
                  {track.title}
                </h4>
                <p class="text-[11px] text-zinc-400 truncate mt-0.5">{track.artist}</p>
              </div>
            </div>
            <!-- Hover Play Button / Active Pause -->
            {#if isThisPlaying}
              <div class="ml-2 shrink-0 w-7 h-7 rounded-full bg-white text-black flex items-center justify-center shadow-md">
                <Icon name="pause" size={12} class="fill-current" />
              </div>
            {:else}
              <div class="flex ml-2 shrink-0 w-7 h-7 rounded-full bg-white/15 hover:bg-white text-white hover:text-black backdrop-blur-md items-center justify-center shadow-md opacity-0 group-hover:opacity-100 group-hover:scale-105 transition-all">
                <Icon name="play" size={12} class="fill-current" />
              </div>
            {/if}
          </div>
        {/each}
      </div>
    {/if}

    <!-- COMPACT TOP PICKS FOR YOU: CLEAN FRAMELESS ARTWORK CARDS -->
    <section class="space-y-3.5 pt-1">
      <div class="flex items-center justify-between">
        <div>
          <h3 class="text-[17px] sm:text-[19px] md:text-[21px] leading-snug font-bold text-white tracking-tight">Top Picks for You</h3>
        </div>
      </div>

      <div class="relative flex gap-3.5 sm:gap-4 overflow-x-auto no-scrollbar pb-2 snap-x snap-mandatory">
        <!-- Skeletons while loading initial recommendations -->
        {#if topPickTracks.length === 0}
          {#each [1, 2, 3, 4] as _}
            <div class="w-[152px] sm:w-[168px] md:w-[176px] shrink-0 flex flex-col animate-pulse select-none">
              <div class="w-full aspect-square rounded-2xl bg-white/[0.06]"></div>
              <div class="space-y-1.5 pt-2.5">
                <div class="h-3 w-3/4 rounded bg-white/10"></div>
                <div class="h-2.5 w-1/2 rounded bg-white/5"></div>
              </div>
            </div>
          {/each}
        {/if}

        <!-- Frameless Track Cards -->
        {#each topPickTracks.slice(0, 10) as t, idx}
          {@const pickList = topPickTracks.slice(0, 10)}
          <div
            role="button"
            tabindex="0"
            onclick={() => onPlaySingle(t, pickList)}
            onkeydown={(e) => (e.key === 'Enter' || e.key === ' ') && onPlaySingle(t, pickList)}
            oncontextmenu={(e) => onTrackMenu(t, e)}
            style="--stagger-i: {idx};"
            class="w-[152px] sm:w-[168px] md:w-[176px] shrink-0 snap-start flex flex-col transition-transform active:scale-[0.98] cursor-pointer group select-none animate-stagger-in"
          >
            <!-- Frameless Artwork with Inner Ring & Hover Play -->
            <div class="relative w-full aspect-square rounded-2xl overflow-hidden bg-neutral-900 shadow-[0_10px_28px_rgba(0,0,0,0.45)] ring-1 ring-inset ring-white/[0.08]">
              <img
                src={getHighResCoverUrl(t.thumbnail_url, 'card')}
                alt=""
                loading="lazy"
                decoding="async"
                class="w-full h-full object-cover group-hover:scale-[1.03] transition-transform duration-300"
              />
              {#if currentTrack?.id === t.id && isPlaying}
                <div class="absolute inset-0 bg-black/50 flex items-center justify-center">
                  <Icon name="equalizer" size={18} class="text-white" />
                </div>
              {:else}
                <button
                  type="button"
                  aria-label="Play {t.title}"
                  onclick={(e) => {
                    e.stopPropagation();
                    onPlaySingle(t, pickList);
                  }}
                  class="hidden sm:flex absolute bottom-2.5 right-2.5 w-9 h-9 rounded-full bg-white text-black items-center justify-center shadow-lg opacity-0 group-hover:opacity-100 transition-all translate-y-1 group-hover:translate-y-0 hover:scale-105 active:scale-95 z-10"
                >
                  <Icon name="play" size={14} filled={true} />
                </button>
              {/if}
            </div>

            <!-- Track Info Directly Beneath Artwork -->
            <div class="min-w-0 pt-2">
              <div class="text-xs sm:text-[13px] truncate text-white {currentTrack?.id === t.id ? 'font-bold' : 'font-semibold'}">
                {t.title}
              </div>
              <button
                type="button"
                onclick={(e) => {
                  e.stopPropagation();
                  onNavigateToArtist(t.artist, t.artist_id);
                }}
                class="text-[11px] sm:text-xs text-zinc-400 hover:text-white hover:underline truncate mt-0.5 block text-left w-full"
              >
                {t.artist}
              </button>
            </div>
          </div>
        {/each}
      </div>
    </section>

    <!-- BITCHORD QUICK PICKS: PAGED 4-ROW COLUMNS ON MOBILE + 2-COLUMN DESKTOP LIST -->
    {@const quickList = (isJpRegion ? topPickTracks : (realRecentlyPlayed.length >= 8 ? realRecentlyPlayed : [...realRecentlyPlayed, ...topPickTracks.filter(pt => !realRecentlyPlayed.some(rp => rp.id === pt.id))])).slice(0, 8)}
    <section class="space-y-3 pt-2">
      <div class="flex items-center justify-between">
        <h3 class="text-[17px] sm:text-[19px] md:text-[21px] leading-snug font-bold text-white tracking-tight">Quick picks</h3>
      </div>

      {#if quickList.length === 0 && homeFeed.tracks.length === 0}
        <div class="grid grid-cols-1 md:grid-cols-2 gap-x-6 gap-y-1">
          {#each [1, 2, 3, 4] as _}
            <div class="flex items-center gap-3 p-2 rounded-xl bg-white/[0.02] animate-pulse">
              <div class="h-[52px] w-[52px] rounded-lg bg-white/5 shrink-0"></div>
              <div class="min-w-0 flex-1 space-y-2">
                <div class="h-3.5 w-1/3 rounded bg-white/10"></div>
                <div class="h-2.5 w-1/4 rounded bg-white/5"></div>
              </div>
            </div>
          {/each}
        </div>
      {:else if quickList.length === 0 && homeFeed.tracks.length > 0}
        <div class="rounded-2xl border border-dashed border-white/10 px-4 py-8 text-center">
          <p class="text-sm font-semibold text-zinc-300">No quick picks yet</p>
          <p class="mt-1 text-xs text-zinc-400">Play a few songs to populate recommendations here.</p>
        </div>
      {:else}
        <!-- Mobile: Horizontal Paged 4-Row Columns (Next column peeks on right) -->
        <div class="flex md:hidden gap-4 overflow-x-auto no-scrollbar snap-x snap-mandatory">
          {#each (quickList.length > 4 ? [quickList.slice(0, 4), quickList.slice(4, 8)] : [quickList]) as colTracks}
            <div class="w-[86vw] shrink-0 snap-start space-y-0.5">
              {#each colTracks as t}
                <div
                  role="button"
                  tabindex="0"
                  onclick={() => onPlaySingle(t, quickList)}
                  onkeydown={(e) => (e.key === 'Enter' || e.key === ' ') && onPlaySingle(t, quickList)}
                  oncontextmenu={(e) => onTrackMenu(t, e)}
                  class="flex items-center gap-3 py-2 px-1.5 rounded-xl active:bg-white/10 cursor-pointer transition-colors group select-none"
                >
                  <div class="relative h-[50px] w-[50px] rounded-lg overflow-hidden bg-neutral-900 shrink-0 shadow-sm ring-1 ring-inset ring-white/[0.08]">
                    <img
                      src={getHighResCoverUrl(t.thumbnail_url, 'thumb')}
                      alt=""
                      loading="lazy"
                      decoding="async"
                      class="h-full w-full object-cover"
                    />
                    {#if currentTrack?.id === t.id && isPlaying}
                      <div class="absolute inset-0 bg-black/55 flex items-center justify-center">
                        <Icon name="equalizer" size={16} class="text-white" />
                      </div>
                    {/if}
                  </div>

                  <div class="min-w-0 flex-1">
                    <div class="truncate text-sm text-white {currentTrack?.id === t.id ? 'font-bold' : 'font-semibold'}">
                      {t.title}
                    </div>
                    <div class="truncate text-xs text-zinc-400 mt-0.5">{t.artist}</div>
                  </div>

                  <button
                    type="button"
                    onclick={(e) => { e.stopPropagation(); onTrackMenu(t, e); }}
                    class="h-10 w-10 rounded-full flex items-center justify-center text-zinc-400 hover:text-white active:scale-90 transition-transform"
                    aria-label="More options"
                    title="More options"
                  >
                    <Icon name="more-vertical" size={16} />
                  </button>
                </div>
              {/each}
            </div>
          {/each}
        </div>

        <!-- Desktop: Clean 2-Column Frameless Grid -->
        <div class="hidden md:grid md:grid-cols-2 gap-x-6 gap-y-0.5">
          {#each quickList as t}
            <div
              role="button"
              tabindex="0"
              onclick={() => onPlaySingle(t, quickList)}
              onkeydown={(e) => (e.key === 'Enter' || e.key === ' ') && onPlaySingle(t, quickList)}
              oncontextmenu={(e) => onTrackMenu(t, e)}
              class="flex items-center gap-3 p-2 rounded-xl hover:bg-white/[0.05] active:bg-white/10 cursor-pointer transition-colors group select-none"
            >
              <div class="relative h-[50px] w-[50px] rounded-lg overflow-hidden bg-neutral-900 shrink-0 shadow-sm ring-1 ring-inset ring-white/[0.08]">
                <img
                  src={getHighResCoverUrl(t.thumbnail_url, 'thumb')}
                  alt=""
                  loading="lazy"
                  decoding="async"
                  class="h-full w-full object-cover"
                />
                {#if currentTrack?.id === t.id && isPlaying}
                  <div class="absolute inset-0 bg-black/55 flex items-center justify-center">
                    <Icon name="equalizer" size={16} class="text-white" />
                  </div>
                {/if}
              </div>

              <div class="min-w-0 flex-1">
                <div class="truncate text-sm text-white {currentTrack?.id === t.id ? 'font-bold' : 'font-semibold'}">
                  {t.title}
                </div>
                <div class="truncate text-xs text-zinc-400 mt-0.5">{t.artist}</div>
              </div>

              <button
                type="button"
                onclick={(e) => { e.stopPropagation(); onTrackMenu(t, e); }}
                class="h-10 w-10 rounded-full flex items-center justify-center text-zinc-400 hover:text-white active:scale-90 transition-transform"
                aria-label="More options"
                title="More options"
              >
                <Icon name="more-vertical" size={16} />
              </button>
            </div>
          {/each}
        </div>
      {/if}
    </section>
  {/if}

  <!-- ON REPEAT SHELF -->
  {#if (currentHomeFilter === 'all' || currentHomeFilter === 'for_you') && onRepeatShelfTracks.length > 0}
    <section class="space-y-3 pt-2">
      <div class="flex items-center justify-between">
        <div>
          <h3 class="text-[17px] sm:text-[19px] md:text-[21px] leading-snug font-bold text-white tracking-tight">On Repeat</h3>
        </div>
      </div>
      <div class="flex gap-4 overflow-x-auto no-scrollbar snap-x snap-mandatory sm:grid sm:grid-cols-[repeat(auto-fill,minmax(156px,1fr))] sm:gap-4">
        {#each onRepeatShelfTracks as t (t.id)}
          <div
            role="button"
            tabindex="0"
            onclick={() => onPlaySingle(t, onRepeatShelfTracks)}
            oncontextmenu={(e) => onTrackMenu(t, e)}
            onkeydown={(e) => e.key === 'Enter' && onPlaySingle(t, onRepeatShelfTracks)}
            class="w-[152px] sm:w-auto shrink-0 snap-start group flex flex-col cursor-pointer active:scale-[0.98] transition-transform select-none"
          >
            <div class="relative aspect-square w-full rounded-2xl overflow-hidden bg-neutral-900 shadow-[0_8px_24px_rgba(0,0,0,0.4)] ring-1 ring-inset ring-white/[0.08]">
              <img src={getHighResCoverUrl(t.thumbnail_url, 'card')} alt="" loading="lazy" decoding="async" class="h-full w-full object-cover group-hover:scale-[1.03] transition-transform duration-300" />
              <span class="absolute top-2 left-2 text-[10px] font-mono tabular-nums font-semibold px-2 py-0.5 rounded-full bg-black/65 backdrop-blur-md text-white z-10">
                {t.playCount}×
              </span>
              {#if currentTrack?.id === t.id && isPlaying}
                <div class="absolute inset-0 bg-black/50 flex items-center justify-center">
                  <Icon name="equalizer" size={20} class="text-white" />
                </div>
              {/if}
            </div>
            <h4 class="mt-2 truncate text-xs sm:text-[13px] font-semibold text-white transition-colors">{t.title}</h4>
            <p class="truncate text-[11px] sm:text-xs text-zinc-400 block text-left w-full mt-0.5">{t.artist}</p>
          </div>
        {/each}
      </div>
    </section>
  {/if}

  <!-- SPOTIFY-STYLE ALL-TIME TOP SONGS & TOTAL PLAYS -->
  {#if (currentHomeFilter === 'all' || currentHomeFilter === 'for_you') && allTimeTopTracks.length > 0}
    <section class="space-y-3 pt-2">
      <div class="flex items-center justify-between gap-2">
        <div>
          <h3 class="text-[17px] sm:text-[19px] md:text-[21px] leading-snug font-bold text-white tracking-tight">Your Most Played</h3>
        </div>
        <div class="flex items-center gap-2 shrink-0">
          {#if totalLifetimePlays > 0}
            <span class="hidden sm:inline-flex items-center px-2.5 py-1 rounded-full bg-white/[0.06] ring-1 ring-inset ring-white/[0.08] text-[11px] font-mono tabular-nums text-zinc-300">
              {totalLifetimePlays.toLocaleString()} plays
            </span>
          {/if}
          <button
            type="button"
            onclick={() => onPlaySingle(allTimeTopTracks[0], allTimeTopTracks)}
            class="px-3.5 py-1 rounded-full bg-white text-black hover:bg-zinc-200 text-xs font-semibold active:scale-95 transition-all"
          >
            Play All
          </button>
        </div>
      </div>

      <div class="grid grid-cols-1 md:grid-cols-2 gap-2">
        {#each allTimeTopTracks.slice(0, 8) as t, idx (t.id)}
          <button
            type="button"
            onclick={() => onPlaySingle(t, allTimeTopTracks)}
            oncontextmenu={(e) => onTrackMenu(t, e)}
            class="flex items-center gap-3 px-2.5 py-2 rounded-xl hover:bg-white/[0.06] {currentTrack?.id === t.id ? 'bg-white/[0.07]' : ''} transition-all text-left group active:scale-[0.99]"
          >
            <span class="w-6 text-center font-mono tabular-nums text-xs font-bold {idx < 3 ? 'text-white' : 'text-zinc-500'} shrink-0">
              #{idx + 1}
            </span>
            <div class="relative h-11 w-11 rounded-lg overflow-hidden bg-neutral-900 shrink-0 ring-1 ring-inset ring-white/[0.08]">
              <img src={getHighResCoverUrl(t.thumbnail_url, 'thumb')} alt="" loading="lazy" decoding="async" class="h-full w-full object-cover" />
              {#if currentTrack?.id === t.id && isPlaying}
                <div class="absolute inset-0 bg-black/55 flex items-center justify-center">
                  <Icon name="equalizer" size={14} class="text-white" />
                </div>
              {/if}
            </div>
            <div class="min-w-0 flex-1">
              <div class="text-xs sm:text-[13px] font-semibold text-white truncate">{t.title}</div>
              <div class="text-[11px] text-zinc-400 truncate mt-0.5">{t.artist}</div>
            </div>
            <span class="px-2 py-0.5 rounded-full bg-white/[0.06] text-[10.5px] font-mono tabular-nums text-zinc-300 shrink-0">
              {t.playCount}×
            </span>
          </button>
        {/each}
      </div>
    </section>
  {/if}

  <!-- PERSONALIZED DAILY MIXES -->
  {#if (currentHomeFilter === 'all' || currentHomeFilter === 'for_you') && dailyMixes.length > 0}
    <section class="space-y-3 pt-2">
      <div class="flex items-center justify-between">
        <div>
          <h3 class="text-[17px] sm:text-[19px] md:text-[21px] leading-snug font-bold text-white tracking-tight">Made for You</h3>
        </div>
      </div>
      <div class="flex gap-4 overflow-x-auto no-scrollbar snap-x snap-mandatory sm:grid sm:grid-cols-[repeat(auto-fill,minmax(160px,1fr))] sm:gap-4">
        {#each dailyMixes as mix (mix.id)}
          <div
            role="button"
            tabindex="0"
            onclick={() => onOpenLocalPlaylist({ id: mix.id, name: mix.title, tracks: mix.tracks, created_at: Date.now() })}
            onkeydown={(e) => e.key === 'Enter' && onOpenLocalPlaylist({ id: mix.id, name: mix.title, tracks: mix.tracks, created_at: Date.now() })}
            class="w-[152px] sm:w-auto shrink-0 snap-start group flex flex-col cursor-pointer active:scale-[0.98] transition-transform select-none"
          >
            <div class="relative aspect-square w-full rounded-2xl overflow-hidden bg-neutral-900 shadow-[0_8px_24px_rgba(0,0,0,0.4)] ring-1 ring-inset ring-white/[0.08] flex items-end justify-start p-3.5">
              {#if mix.tracks[0]?.thumbnail_url}
                <img src={getHighResCoverUrl(mix.tracks[0].thumbnail_url, 'card')} alt="" loading="lazy" decoding="async" class="absolute inset-0 h-full w-full object-cover opacity-100 group-hover:scale-[1.03] transition-transform duration-300" />
              {/if}
              <div class="absolute inset-0 bg-gradient-to-t from-black/85 via-black/25 to-transparent pointer-events-none"></div>
              <div class="relative z-10 text-left space-y-1">
                <span class="text-[10px] font-semibold uppercase tracking-[0.14em] text-white/90 bg-black/55 px-2.5 py-0.5 rounded-full">
                  Mix {mix.mixNumber}
                </span>
                <div class="text-base sm:text-lg font-bold text-white leading-tight">Daily Mix</div>
              </div>
            </div>
            <h4 class="mt-2 font-semibold text-white text-xs sm:text-[13px] truncate">{mix.title}</h4>
            <p class="text-[11px] text-zinc-400 truncate mt-0.5">{mix.subtitle}</p>
          </div>
        {/each}
      </div>
    </section>
  {/if}

  <!-- ALGORITHMIC PERSONALIZED SHELVES (Time of Day, Because You Listened, Seasonal Anime & OST) -->
  {#if (currentHomeFilter === 'all' || currentHomeFilter === 'for_you') && personalizedShelves.length > 0}
    {#each personalizedShelves as shelf (shelf.id)}
      {#if shelf.tracks && shelf.tracks.length > 0}
        <section class="space-y-3 pt-2">
          <div class="flex items-center justify-between">
            <div>
              {#if shelf.subtitle}
                <p class="text-xs font-medium text-zinc-400">{shelf.subtitle}</p>
              {/if}
              <h3 class="text-[17px] sm:text-[19px] md:text-[21px] leading-snug font-bold text-white tracking-tight mt-0.5">{shelf.title}</h3>
            </div>
          </div>
          <div class="flex gap-4 overflow-x-auto no-scrollbar snap-x snap-mandatory sm:grid sm:grid-cols-[repeat(auto-fill,minmax(156px,1fr))] sm:gap-4">
            {#each shelf.tracks as t (t.id)}
              <div
                role="button"
                tabindex="0"
                onclick={() => onPlaySingle(t, shelf.tracks)}
                oncontextmenu={(e) => onTrackMenu(t, e)}
                onkeydown={(e) => e.key === 'Enter' && onPlaySingle(t, shelf.tracks)}
                class="w-[152px] sm:w-auto shrink-0 snap-start group flex flex-col cursor-pointer active:scale-[0.98] transition-transform select-none"
              >
                <div class="relative aspect-square w-full rounded-2xl overflow-hidden bg-neutral-900 shadow-[0_8px_24px_rgba(0,0,0,0.4)] {currentTrack?.id === t.id && isPlaying ? 'ring-2 ring-white/80' : 'ring-1 ring-inset ring-white/[0.08]'} transition-all">
                  <img src={getHighResCoverUrl(t.thumbnail_url, 'card')} alt="" loading="lazy" decoding="async" class="h-full w-full object-cover group-hover:scale-[1.03] transition-transform duration-300" />
                  {#if currentTrack?.id === t.id && isPlaying}
                    <div class="absolute inset-0 bg-black/50 flex items-center justify-center">
                      <Icon name="equalizer" size={20} class="text-white" />
                    </div>
                  {/if}
                </div>
                <h4 class="mt-2 truncate text-xs sm:text-[13px] text-white {currentTrack?.id === t.id ? 'font-bold' : 'font-semibold'} transition-colors">{t.title}</h4>
                <button
                  type="button"
                  onclick={(e) => { e.stopPropagation(); onNavigateToArtist(t.artist, t.artist_id); }}
                  class="truncate text-[11px] sm:text-xs text-zinc-400 hover:text-white hover:underline transition-colors block text-left w-full mt-0.5"
                >
                  {t.artist}
                </button>
              </div>
            {/each}
          </div>
        </section>
      {/if}
    {/each}
  {/if}

  <!-- REAL YOUTUBE MUSIC LIVE SHELVES (Trending, Smart Recs, New Releases, Playlists) -->
  {#each homeFeed.shelves as shelf}
    <section class="space-y-3 pt-2">
      <div class="flex items-center justify-between">
        <div>
          {#if shelf.subtitle}
            <p class="text-xs font-medium text-zinc-400">{shelf.subtitle}</p>
          {/if}
          <h3 class="text-[17px] sm:text-[19px] md:text-[21px] leading-snug font-bold text-white tracking-tight mt-0.5">{shelf.title}</h3>
        </div>
      </div>

      {#if shelf.shelf_type === 'tracks'}
        <div class="flex gap-4 overflow-x-auto no-scrollbar snap-x snap-mandatory sm:grid sm:grid-cols-[repeat(auto-fill,minmax(156px,1fr))] sm:gap-4">
          {#each shelf.tracks as t (t.id)}
            <div
              role="button"
              tabindex="0"
              onclick={() => onPlaySingle(t, shelf.tracks)}
              oncontextmenu={(e) => onTrackMenu(t, e)}
              onkeydown={(e) => e.key === 'Enter' && onPlaySingle(t, shelf.tracks)}
              class="w-[152px] sm:w-auto shrink-0 snap-start group flex flex-col cursor-pointer active:scale-[0.98] transition-transform select-none"
            >
              <div class="relative aspect-square w-full rounded-2xl overflow-hidden bg-neutral-900 shadow-[0_8px_24px_rgba(0,0,0,0.4)] {currentTrack?.id === t.id && isPlaying ? 'ring-2 ring-white/80' : 'ring-1 ring-inset ring-white/[0.08]'} transition-all">
                <img src={getHighResCoverUrl(t.thumbnail_url, 'card')} alt="" loading="lazy" decoding="async" class="h-full w-full object-cover group-hover:scale-[1.03] transition-transform duration-300" />
                {#if currentTrack?.id === t.id && isPlaying}
                  <div class="absolute inset-0 bg-black/50 flex items-center justify-center">
                    <Icon name="equalizer" size={20} class="text-white" />
                  </div>
                {/if}
              </div>
              <h4 class="mt-2 truncate text-xs sm:text-[13px] text-white {currentTrack?.id === t.id ? 'font-bold' : 'font-semibold'} transition-colors">{t.title}</h4>
              <button
                type="button"
                onclick={(e) => { e.stopPropagation(); onNavigateToArtist(t.artist, t.artist_id); }}
                class="truncate text-[11px] sm:text-xs text-zinc-400 hover:text-white hover:underline transition-colors block text-left w-full mt-0.5"
              >
                {t.artist}
              </button>
            </div>
          {/each}
        </div>
      {:else if shelf.shelf_type === 'albums'}
        <div class="flex gap-4 overflow-x-auto no-scrollbar snap-x snap-mandatory sm:grid sm:grid-cols-[repeat(auto-fill,minmax(156px,1fr))] sm:gap-4">
          {#each shelf.albums as alb (alb.id)}
            <div
              role="button"
              tabindex="0"
              onclick={() => onNavigateToCollection(alb.id)}
              onkeydown={(e) => e.key === 'Enter' && onNavigateToCollection(alb.id)}
              class="w-[152px] sm:w-auto shrink-0 snap-start group flex flex-col cursor-pointer active:scale-[0.98] transition-transform select-none"
            >
              <div class="relative aspect-square w-full rounded-2xl overflow-hidden bg-neutral-900 shadow-[0_8px_24px_rgba(0,0,0,0.4)] ring-1 ring-inset ring-white/[0.08]">
                <img src={getHighResCoverUrl(alb.cover_url, 'card')} alt="" loading="lazy" decoding="async" class="h-full w-full object-cover group-hover:scale-[1.03] transition-transform duration-300" />
                <button
                  type="button"
                  aria-label="Play {alb.name}"
                  onclick={(e) => {
                    e.stopPropagation();
                    if (onPlayCollection) onPlayCollection(alb.id);
                    else onNavigateToCollection(alb.id);
                  }}
                  class="hidden sm:flex absolute bottom-2.5 right-2.5 w-9 h-9 rounded-full bg-white text-black items-center justify-center shadow-lg opacity-0 group-hover:opacity-100 transition-all translate-y-1 group-hover:translate-y-0 hover:scale-105 active:scale-95 z-10"
                >
                  <Icon name="play" size={14} filled={true} />
                </button>
              </div>
              <h4 class="mt-2 truncate text-xs sm:text-[13px] font-semibold text-white transition-colors">{alb.name}</h4>
              <button
                type="button"
                onclick={(e) => { e.stopPropagation(); onNavigateToArtist(alb.artist, alb.artist_id); }}
                class="truncate text-[11px] sm:text-xs text-zinc-400 hover:text-white hover:underline transition-colors block text-left w-full mt-0.5"
              >
                {alb.artist}
              </button>
            </div>
          {/each}
        </div>
      {:else if shelf.shelf_type === 'playlists'}
        <div class="flex gap-4 overflow-x-auto no-scrollbar snap-x snap-mandatory sm:grid sm:grid-cols-[repeat(auto-fill,minmax(156px,1fr))] sm:gap-4">
          {#each shelf.playlists as pl (pl.id)}
            <div
              role="button"
              tabindex="0"
              onclick={() => onNavigateToCollection(pl.id)}
              onkeydown={(e) => e.key === 'Enter' && onNavigateToCollection(pl.id)}
              class="w-[152px] sm:w-auto shrink-0 snap-start group flex flex-col cursor-pointer active:scale-[0.98] transition-transform select-none"
            >
              <div class="relative aspect-square w-full rounded-2xl overflow-hidden bg-neutral-900 shadow-[0_8px_24px_rgba(0,0,0,0.4)] ring-1 ring-inset ring-white/[0.08]">
                <img src={getHighResCoverUrl(pl.thumbnail_url, 'card')} alt="" loading="lazy" decoding="async" class="h-full w-full object-cover group-hover:scale-[1.03] transition-transform duration-300" />
                <button
                  type="button"
                  aria-label="Play {pl.name}"
                  onclick={(e) => {
                    e.stopPropagation();
                    if (onPlayCollection) onPlayCollection(pl.id);
                    else onNavigateToCollection(pl.id);
                  }}
                  class="hidden sm:flex absolute bottom-2.5 right-2.5 w-9 h-9 rounded-full bg-white text-black items-center justify-center shadow-lg opacity-0 group-hover:opacity-100 transition-all translate-y-1 group-hover:translate-y-0 hover:scale-105 active:scale-95 z-10"
                >
                  <Icon name="play" size={14} filled={true} />
                </button>
              </div>
              <h4 class="mt-2 truncate text-xs sm:text-[13px] font-semibold text-white transition-colors">{pl.name}</h4>
              <p class="truncate text-[11px] text-zinc-400 mt-0.5">{pl.author || 'Playlist'}</p>
            </div>
          {/each}
        </div>
      {:else if shelf.shelf_type === 'artists'}
        <div class="flex gap-4 overflow-x-auto no-scrollbar snap-x snap-mandatory sm:grid sm:grid-cols-[repeat(auto-fill,minmax(130px,1fr))] sm:gap-4">
          {#each shelf.artists as art (art.id)}
            <div
              role="button"
              tabindex="0"
              onclick={() => onNavigateToArtist(art.name, art.id)}
              onkeydown={(e) => e.key === 'Enter' && onNavigateToArtist(art.name, art.id)}
              class="w-28 sm:w-auto shrink-0 snap-start group flex flex-col items-center cursor-pointer active:scale-[0.98] transition-transform select-none text-center"
            >
              <img src={getHighResCoverUrl(art.avatar_url, 'card')} alt="" loading="lazy" decoding="async" class="h-24 w-24 sm:h-28 sm:w-28 rounded-full object-cover mx-auto bg-neutral-900 shadow-[0_8px_24px_rgba(0,0,0,0.4)] ring-1 ring-inset ring-white/[0.1] group-hover:scale-105 transition-transform duration-300" />
              <h4 class="mt-2.5 text-xs sm:text-[13px] font-semibold text-white truncate w-full">{art.name}</h4>
              <p class="text-[11px] text-zinc-400 mt-0.5">Artist</p>
            </div>
          {/each}
        </div>
      {/if}
    </section>
  {/each}

  <!-- FIND YOUR MOOD (Placed after Algorithmic Recommendations) -->
  {#if currentHomeFilter === 'all'}
    <section class="space-y-3.5 pt-3">
      <div class="flex items-center justify-between">
        <h3 class="text-[17px] sm:text-[19px] md:text-[21px] leading-snug font-bold text-white tracking-tight">Find Your Mood</h3>
        <button
          type="button"
          onclick={() => (showAllMoods = !showAllMoods)}
          class="text-xs font-medium text-zinc-400 hover:text-white transition-colors"
        >
          {showAllMoods ? 'Show less' : 'Show all'}
        </button>
      </div>

      <div class="grid grid-cols-2 @[580px]:grid-cols-4 gap-3.5">
        {#each (showAllMoods ? allMoods : allMoods.slice(0, 4)) as mood}
          <div
            role="button"
            tabindex="0"
            onclick={() => onOpenMoodStation ? onOpenMoodStation(mood.key, mood.title) : onPlayMoodStation?.(mood.key, mood.title)}
            onkeydown={(e) => (e.key === 'Enter' || e.key === ' ') && (onOpenMoodStation ? onOpenMoodStation(mood.key, mood.title) : onPlayMoodStation?.(mood.key, mood.title))}
            class="group cursor-pointer active:scale-[0.98] transition-transform flex flex-col select-none"
          >
            <div class="aspect-[1.2/1] w-full rounded-2xl {mood.bg} p-3 flex items-center justify-center relative overflow-hidden ring-1 ring-inset ring-white/[0.08] group-hover:ring-white/[0.16] transition-all">
              {#if activeMood === mood.key && isPlaying}
                <span class="absolute left-2.5 top-2.5 inline-flex items-center gap-1 px-2 py-0.5 rounded-full bg-black/45 text-[10px] font-semibold text-white">
                  <span class="w-1.5 h-1.5 rounded-full bg-white animate-pulse"></span>
                  Playing
                </span>
              {/if}

              <div class="text-white/75 group-hover:text-white group-hover:scale-105 transition-all duration-300 pointer-events-none">
                {#if mood.icon === 'lightning'}
                  <svg class="w-11 h-11 sm:w-12 sm:h-12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round">
                    <polygon points="13 2 3 14 12 14 11 22 21 10 12 10 13 2"/>
                  </svg>
                {:else if mood.icon === 'zen'}
                  <svg class="w-11 h-11 sm:w-12 sm:h-12" viewBox="0 0 100 100" fill="none" stroke="currentColor" stroke-width="3.2">
                    <ellipse cx="50" cy="30" rx="16" ry="10" />
                    <ellipse cx="50" cy="52" rx="26" ry="14" />
                    <ellipse cx="50" cy="78" rx="36" ry="16" />
                  </svg>
                {:else if mood.icon === 'smile'}
                  <svg class="w-11 h-11 sm:w-12 sm:h-12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round">
                    <circle cx="12" cy="12" r="10"/>
                    <path d="M8 14s1.5 2 4 2 4-2 4-2"/>
                    <line x1="9" y1="9" x2="9.01" y2="9"/>
                    <line x1="15" y1="9" x2="15.01" y2="9"/>
                  </svg>
                {:else if mood.icon === 'headphones'}
                  <svg class="w-11 h-11 sm:w-12 sm:h-12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round">
                    <path d="M3 18v-6a9 9 0 0 1 18 0v6"/>
                    <path d="M21 19a2 2 0 0 1-2 2h-1a2 2 0 0 1-2-2v-3a2 2 0 0 1 2-2h3zM3 19a2 2 0 0 0 2 2h1a2 2 0 0 0 2-2v-3a2 2 0 0 0-2-2H3z"/>
                  </svg>
                {:else if mood.icon === 'heart'}
                  <svg class="w-11 h-11 sm:w-12 sm:h-12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round">
                    <path d="M20.84 4.61a5.5 5.5 0 0 0-7.78 0L12 5.67l-1.06-1.06a5.5 5.5 0 0 0-7.78 7.78l1.06 1.06L12 21.23l7.78-7.78 1.06-1.06a5.5 5.5 0 0 0 0-7.78z"/>
                  </svg>
                {:else if mood.icon === 'party'}
                  <svg class="w-11 h-11 sm:w-12 sm:h-12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round">
                    <path d="M5.8 11.3 2 22l10.7-3.79"/>
                    <circle cx="18" cy="6" r="3"/>
                    <path d="m14 10 3 3"/>
                  </svg>
                {:else if mood.icon === 'rain'}
                  <svg class="w-11 h-11 sm:w-12 sm:h-12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round">
                    <path d="M20 16.58A5 5 0 0 0 18 7h-1.26A8 8 0 1 0 4 15.25"/>
                    <path d="M8 19v2M16 19v2M12 21v2"/>
                  </svg>
                {:else if mood.icon === 'moon'}
                  <svg class="w-11 h-11 sm:w-12 sm:h-12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round">
                    <path d="M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79z"/>
                  </svg>
                {/if}
              </div>

              <button
                type="button"
                aria-label={`Play ${mood.title} Station`}
                onclick={(e) => {
                  e.stopPropagation();
                  onPlayMoodStation?.(mood.key, mood.title);
                }}
                class="hidden sm:flex absolute bottom-2.5 right-2.5 w-8 h-8 rounded-full bg-white text-black shadow-lg items-center justify-center opacity-0 group-hover:opacity-100 hover:scale-105 active:scale-95 transition-all z-10"
              >
                {#if loadingMood === mood.key}
                  <div class="w-3.5 h-3.5 border-2 border-black border-t-transparent rounded-full animate-spin"></div>
                {:else if activeMood === mood.key && isPlaying}
                  <Icon name="pause" size={12} />
                {:else}
                  <Icon name="play" size={12} />
                {/if}
              </button>
            </div>

            <h4 class="mt-2 text-sm font-semibold text-white truncate">{mood.title}</h4>
          </div>
        {/each}
      </div>
    </section>
  {/if}
</div>
