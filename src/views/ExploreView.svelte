<script lang="ts">
  import Icon from '../components/Icon.svelte';
  import { getHighResCoverUrl } from '../utils/audioInfo';
  import type { TrackInfo, HomeFeedData, HomeShelf } from '../types';

  interface Props {
    currentRegion?: string;
    homeFeed: HomeFeedData;
    dailyMixes?: any[];
    personalizedShelves?: HomeShelf[];
    currentTrack: TrackInfo | null;
    isPlaying: boolean;
    activeMood?: string | null;
    loadingMood?: string | null;
    onPlayMoodStation?: (moodKey: string, moodTitle: string) => void;
    onOpenMoodStation?: (moodKey: string, moodTitle: string) => void;
    onPlayCollection?: (collectionId: string) => void;
    onNavigateToCollection: (collectionId: string) => void;
    onSelectBrowseCategory: (category: { title: string; query: string }) => void;
    onPlaySingle?: (track: TrackInfo, list: TrackInfo[]) => void;
    onOpenLocalPlaylist?: (pl: any) => void;
    onNavigateToArtist?: (artist: string, artistId?: string | null) => void;
    onTrackMenu?: (track: TrackInfo, e: MouseEvent) => void;
  }

  let {
    currentRegion = 'ID',
    homeFeed,
    dailyMixes = [],
    personalizedShelves = [],
    currentTrack,
    isPlaying,
    activeMood = null,
    loadingMood = null,
    onPlayMoodStation,
    onOpenMoodStation,
    onPlayCollection,
    onNavigateToCollection,
    onSelectBrowseCategory,
    onPlaySingle,
    onOpenLocalPlaylist,
    onNavigateToArtist,
    onTrackMenu
  }: Props = $props();

  const moods = [
    { key: 'energy', title: 'Energy', subtitle: 'Workout & hype', bg: 'bg-panel bg-gradient-to-br from-emerald-500/[0.16] via-panel to-modal', icon: 'lightning' },
    { key: 'relax', title: 'Relax', subtitle: 'Chill acoustic & lo-fi', bg: 'bg-panel bg-gradient-to-br from-sky-500/[0.16] via-panel to-modal', icon: 'zen' },
    { key: 'feel_good', title: 'Feel Good', subtitle: 'Happy upbeat pop', bg: 'bg-panel bg-gradient-to-br from-amber-500/[0.16] via-panel to-modal', icon: 'smile' },
    { key: 'focus', title: 'Focus', subtitle: 'Study & deep beats', bg: 'bg-panel bg-gradient-to-br from-violet-500/[0.16] via-panel to-modal', icon: 'headphones' },
    { key: 'romance', title: 'Romance', subtitle: 'Love songs & acoustic', bg: 'bg-panel bg-gradient-to-br from-rose-500/[0.16] via-panel to-modal', icon: 'heart' },
    { key: 'party', title: 'Party', subtitle: 'Club anthems & dance', bg: 'bg-panel bg-gradient-to-br from-indigo-500/[0.16] via-panel to-modal', icon: 'party' },
    { key: 'melancholy', title: 'Melancholy', subtitle: 'Moody & slow anthems', bg: 'bg-panel bg-gradient-to-br from-teal-500/[0.16] via-panel to-modal', icon: 'rain' },
    { key: 'sleep', title: 'Sleep', subtitle: 'Ambient & night lo-fi', bg: 'bg-panel bg-gradient-to-br from-blue-500/[0.16] via-panel to-modal', icon: 'moon' }
  ];

  let featuredCharts = $derived([
    { title: 'Top 50 Global', subtitle: 'Most played songs worldwide', query: 'Top 50 Global' },
    { title: currentRegion === 'JP' ? 'Billboard JAPAN Hot 100' : 'Billboard Hot 100', subtitle: 'Official chart hits', query: currentRegion === 'JP' ? 'Billboard JAPAN Hot 100 邦楽' : 'Billboard Hot 100' },
    { title: currentRegion === 'JP' ? 'Oricon Weekly Singles' : 'Top Hits Indonesia', subtitle: currentRegion === 'JP' ? 'Top trending songs in Japan' : 'Top trending hits', query: currentRegion === 'JP' ? 'Oricon Weekly Singles J-Pop' : 'Top Hits Indonesia' },
    { title: 'Viral Hits 2026', subtitle: 'Viral songs and sounds', query: 'Viral Hits 2026' }
  ]);

  const genres = [
    { title: 'Pop Hits', query: 'Pop Hits' },
    { title: 'J-Pop & Anime', query: 'J-Pop Anime OST' },
    { title: 'Hip-Hop & R&B', query: 'Top Hip-Hop' },
    { title: 'Rock & Indie', query: 'Rock Hits' },
    { title: 'Lo-Fi Chill', query: 'Lofi Chill Beats' },
    { title: 'K-Pop', query: 'K-Pop Top Hits' },
    { title: 'Acoustic & Ballad', query: 'Acoustic Hits' },
    { title: 'EDM & Dance', query: 'EDM Dance Hits' }
  ];

  let discoveryShelves = $derived(
    homeFeed.shelves.filter((s) => s.shelf_type === 'tracks' && s.tracks?.length > 0).slice(0, 2)
  );
</script>

<div class="space-y-7 pb-4 select-none">
  <!-- DISPLAY TITLE HEADER (desktop only; mobile uses AppHeader) -->
  <div class="hidden md:block space-y-1">
    <h2 class="text-2xl sm:text-3xl font-bold text-white tracking-tight">Explore</h2>
    <p class="text-xs sm:text-sm text-muted-fg">Algorithmic picks, seasonal anime, charts &amp; new releases</p>
  </div>

  <!-- SECTION 1: ALGORITHMIC PICKS FOR YOU (Daily Mixes + Because You Listened + Seasonal Anime) -->
  {#if dailyMixes.length > 0 || personalizedShelves.length > 0 || discoveryShelves.length > 0}
    <section class="space-y-6 md:border-t md:border-white/[0.06] md:pt-5">
      {#if dailyMixes.length > 0}
        <div class="space-y-3">
          <div>
            <h3 class="text-[17px] sm:text-[19px] md:text-[21px] leading-snug font-bold text-white tracking-tight">Picked For You</h3>
          </div>
          <div class="flex gap-4 overflow-x-auto no-scrollbar snap-x snap-mandatory sm:grid sm:grid-cols-[repeat(auto-fill,minmax(160px,1fr))] sm:gap-4 pb-1">
            {#each dailyMixes as mix (mix.id)}
              <div
                role="button"
                tabindex="0"
                onclick={() => onOpenLocalPlaylist?.({ id: mix.id, name: mix.title, tracks: mix.tracks, created_at: Date.now() })}
                onkeydown={(e) => e.key === 'Enter' && onOpenLocalPlaylist?.({ id: mix.id, name: mix.title, tracks: mix.tracks, created_at: Date.now() })}
                class="w-[152px] sm:w-auto shrink-0 snap-start group flex flex-col cursor-pointer active:scale-[0.98] transition-transform"
              >
                <div class="relative aspect-square w-full rounded-2xl overflow-hidden bg-neutral-900 ring-1 ring-inset ring-white/[0.08] flex items-end justify-start p-3.5">
                  {#if mix.tracks?.[0]?.thumbnail_url}
                    <img src={getHighResCoverUrl(mix.tracks[0].thumbnail_url, 'card')} alt="" loading="lazy" decoding="async" class="absolute inset-0 h-full w-full object-cover opacity-100 transition-transform duration-300" />
                  {/if}
                  <div class="absolute inset-0 bg-gradient-to-t from-black/85 via-black/25 to-transparent pointer-events-none"></div>
                  <div class="relative z-10 text-left space-y-1">
                    <span class="text-[10px] font-semibold uppercase tracking-[0.14em] text-white/90 bg-black/55 px-2.5 py-0.5 rounded-full">
                      Mix {mix.mixNumber}
                    </span>
                    <div class="text-base sm:text-lg font-bold text-white leading-tight">Daily Mix</div>
                  </div>
                  {#if mix.tracks?.length > 0 && onPlaySingle}
                    <button
                      type="button"
                      aria-label={`Play ${mix.title}`}
                      onclick={(e) => {
                        e.stopPropagation();
                        onPlaySingle(mix.tracks[0], mix.tracks);
                      }}
                      class="hidden sm:flex absolute bottom-2.5 right-2.5 w-9 h-9 rounded-full bg-white text-black items-center justify-center shadow-lg opacity-0 group-hover:opacity-100 transition-[background-color,color,transform,opacity,width,height] translate-y-1 group-hover:translate-y-0 hover:scale-105 active:scale-95 z-10"
                    >
                      <Icon name="play" size={14} filled={true} />
                    </button>
                  {/if}
                </div>
                <h4 class="mt-2 font-semibold text-white text-xs sm:text-[13px] truncate">{mix.title}</h4>
                <p class="text-[11px] text-muted-fg truncate mt-0.5">{mix.subtitle}</p>
              </div>
            {/each}
          </div>
        </div>
      {/if}

      {#each [...personalizedShelves, ...discoveryShelves] as shelf (shelf.id)}
        {#if shelf.tracks && shelf.tracks.length > 0}
          <div class="space-y-3">
            <div>
              {#if shelf.subtitle}
                <p class="text-xs font-medium text-muted-fg">{shelf.subtitle}</p>
              {/if}
              <h3 class="text-[17px] sm:text-[19px] md:text-[21px] leading-snug font-bold text-white tracking-tight mt-0.5">{shelf.title}</h3>
            </div>
            <div class="flex gap-4 overflow-x-auto no-scrollbar snap-x snap-mandatory sm:grid sm:grid-cols-[repeat(auto-fill,minmax(156px,1fr))] sm:gap-4 pb-1">
              {#each shelf.tracks as t (t.id)}
                <div
                  role="button"
                  tabindex="0"
                  onclick={() => onPlaySingle?.(t, shelf.tracks)}
                  oncontextmenu={(e) => onTrackMenu?.(t, e)}
                  onkeydown={(e) => e.key === 'Enter' && onPlaySingle?.(t, shelf.tracks)}
                  class="w-[152px] sm:w-auto shrink-0 snap-start group flex flex-col cursor-pointer active:scale-[0.98] transition-transform"
                >
                  <div class="relative aspect-square w-full rounded-2xl overflow-hidden bg-neutral-900 {currentTrack?.id === t.id && isPlaying ? 'ring-2 ring-white/80' : 'ring-1 ring-inset ring-white/[0.08]'} transition-[background-color,color,transform,opacity,width,height]">
                    <img src={getHighResCoverUrl(t.thumbnail_url, 'card')} alt="" loading="lazy" decoding="async" class="h-full w-full object-cover transition-transform duration-300" />
                    {#if currentTrack?.id === t.id && isPlaying}
                      <div class="absolute inset-0 bg-black/50 flex items-center justify-center">
                        <Icon name="equalizer" size={20} class="text-white" />
                      </div>
                    {/if}
                  </div>
                  <h4 class="mt-2 truncate text-xs sm:text-[13px] font-semibold text-white">{t.title}</h4>
                  <button
                    type="button"
                    onclick={(e) => { e.stopPropagation(); onNavigateToArtist?.(t.artist, t.artist_id); }}
                    class="truncate text-[11px] sm:text-xs text-muted-fg hover:text-white transition-colors block text-left w-full mt-0.5"
                  >
                    {t.artist}
                  </button>
                </div>
              {/each}
            </div>
          </div>
        {/if}
      {/each}
    </section>
  {/if}

  <!-- SECTION 2: CHARTS & NEW RELEASES -->
  <section class="space-y-3 border-t border-white/[0.06] pt-5">
    <div class="flex items-center justify-between">
      <div>
        <h3 class="text-[17px] sm:text-[19px] md:text-[21px] leading-snug font-bold text-white tracking-tight">Charts</h3>
        <p class="text-xs text-muted-fg mt-0.5">Top global &amp; regional music charts</p>
      </div>
    </div>

    <div class="grid grid-cols-1 @[420px]:grid-cols-2 @[740px]:grid-cols-4 gap-3">
      {#each featuredCharts as chart}
        <button
          type="button"
          onclick={() => onSelectBrowseCategory(chart)}
          class="relative overflow-hidden rounded-2xl bg-panel hover:bg-[#1c1c1f] p-4 text-left ring-1 ring-inset ring-white/[0.08] active:scale-[0.98] transition-[background-color,color,transform,opacity,width,height] flex flex-col justify-between h-24 sm:h-28 group"
        >
          <div class="flex items-center justify-between">
            <span class="text-[10px] font-semibold uppercase tracking-[0.12em] text-muted-fg">Chart</span>
            <Icon name="brand-wave" size={15} class="text-white/40 group-hover:text-white transition-colors" />
          </div>
          <div>
            <h4 class="text-sm sm:text-base font-bold text-white leading-tight">{chart.title}</h4>
            <p class="text-[11px] sm:text-xs text-muted-fg mt-0.5 truncate">{chart.subtitle}</p>
          </div>
        </button>
      {/each}
    </div>
  </section>

  {#if homeFeed.albums && homeFeed.albums.length > 0}
    <section class="space-y-3 border-t border-white/[0.06] pt-5">
      <div class="flex items-center justify-between">
        <div>
          <h3 class="text-[17px] sm:text-[19px] md:text-[21px] leading-snug font-bold text-white tracking-tight">New Releases &amp; Albums</h3>
          <p class="text-xs text-muted-fg mt-0.5">Latest albums and singles</p>
        </div>
      </div>

      <div class="flex gap-4 overflow-x-auto no-scrollbar pb-2 snap-x snap-mandatory sm:grid sm:grid-cols-[repeat(auto-fill,minmax(156px,1fr))] sm:gap-4">
        {#each homeFeed.albums.slice(0, 10) as alb}
          <div
            role="button"
            tabindex="0"
            onclick={() => onNavigateToCollection(alb.id)}
            onkeydown={(e) => (e.key === 'Enter' || e.key === ' ') && onNavigateToCollection(alb.id)}
            class="w-[152px] sm:w-auto shrink-0 snap-start flex flex-col justify-between transition-transform cursor-pointer group active:scale-[0.98]"
          >
            <div class="relative w-full aspect-square rounded-2xl overflow-hidden bg-neutral-900 ring-1 ring-inset ring-white/[0.08]">
              <img
                src={getHighResCoverUrl(alb.cover_url, 'card')}
                alt=""
                loading="lazy"
                decoding="async"
                class="w-full h-full object-cover transition-transform duration-300"
              />
              <button
                type="button"
                aria-label="Play album"
                onclick={(e) => {
                  e.stopPropagation();
                  onPlayCollection?.(alb.id);
                }}
                class="hidden sm:flex absolute bottom-2.5 right-2.5 w-9 h-9 rounded-full bg-white text-black items-center justify-center shadow-lg opacity-0 group-hover:opacity-100 transition-[background-color,color,transform,opacity,width,height] hover:scale-105 active:scale-95 z-10"
              >
                <Icon name="play" size={14} filled={true} />
              </button>
            </div>
            <div class="min-w-0 pt-2">
              <div class="text-xs sm:text-[13px] font-semibold text-white truncate">{alb.name}</div>
              <div class="text-[11px] sm:text-xs text-muted-fg truncate mt-0.5">{alb.artist}</div>
            </div>
          </div>
        {/each}
      </div>
    </section>
  {/if}

  <!-- SECTION 3: MOODS & GENRES (Secondary Browse) -->
  <section class="space-y-3.5 border-t border-white/[0.06] pt-5">
    <div class="flex items-center justify-between">
      <div>
        <h3 class="text-[17px] sm:text-[19px] md:text-[21px] leading-snug font-bold text-white tracking-tight">Moods &amp; Stations</h3>
        <p class="text-xs text-muted-fg mt-0.5">Music stations tailored to your mood</p>
      </div>
    </div>

    <div class="grid grid-cols-2 @[580px]:grid-cols-4 gap-3.5">
      {#each moods as mood}
        <div
          role="button"
          tabindex="0"
          onclick={() => onOpenMoodStation ? onOpenMoodStation(mood.key, mood.title) : onPlayMoodStation?.(mood.key, mood.title)}
          onkeydown={(e) => (e.key === 'Enter' || e.key === ' ') && (onOpenMoodStation ? onOpenMoodStation(mood.key, mood.title) : onPlayMoodStation?.(mood.key, mood.title))}
          class="group cursor-pointer active:scale-[0.98] transition-transform flex flex-col select-none"
        >
          <div class="aspect-[1.2/1] w-full rounded-2xl {mood.bg} p-3 flex items-center justify-center relative overflow-hidden ring-1 ring-inset ring-white/[0.08] group-hover:ring-white/[0.16] transition-[background-color,color,transform,opacity,width,height]">
            {#if activeMood === mood.key && isPlaying}
              <span class="absolute left-2.5 top-2.5 inline-flex items-center gap-1 px-2 py-0.5 rounded-full bg-black/45 text-[10px] font-semibold text-white">
                <span class="w-1.5 h-1.5 rounded-full bg-white animate-pulse"></span>
                Playing
              </span>
            {/if}

            <div class="text-white/75 group-hover:text-white transition-[background-color,color,transform,opacity,width,height] duration-300 pointer-events-none">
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
              class="hidden sm:flex absolute bottom-2.5 right-2.5 w-8 h-8 rounded-full bg-white text-black shadow-lg items-center justify-center opacity-0 group-hover:opacity-100 hover:scale-105 active:scale-95 transition-[background-color,color,transform,opacity,width,height] z-10"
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
          <p class="text-[11px] text-muted-fg truncate">{mood.subtitle}</p>
        </div>
      {/each}
    </div>
  </section>

  <section class="space-y-3 border-t border-white/[0.06] pt-5">
    <div class="flex items-center justify-between">
      <div>
        <h3 class="text-[17px] sm:text-[19px] md:text-[21px] leading-snug font-bold text-white tracking-tight">Genres &amp; Categories</h3>
        <p class="text-xs text-muted-fg mt-0.5">Browse tracks by your favorite music genre</p>
      </div>
    </div>

    <div class="grid grid-cols-2 @[460px]:grid-cols-3 @[720px]:grid-cols-4 gap-3">
      {#each genres as g}
        <button
          type="button"
          onclick={() => onSelectBrowseCategory(g)}
          class="h-20 rounded-2xl bg-panel hover:bg-[#1c1c1f] p-4 flex items-center justify-between ring-1 ring-inset ring-white/[0.08] active:scale-[0.98] transition-[background-color,color,transform,opacity,width,height] text-left group"
        >
          <span class="text-sm sm:text-base font-bold text-white tracking-tight">{g.title}</span>
          <Icon name="compass" size={18} class="text-muted-fg/80 group-hover:text-white group-hover:rotate-45 transition-[background-color,color,transform,opacity,width,height] shrink-0" />
        </button>
      {/each}
    </div>
  </section>
</div>
