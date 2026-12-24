<script lang="ts">
  import Icon from '../components/Icon.svelte';
  import TrackRow from '../components/TrackRow.svelte';
  import type { TrackInfo, SearchAllResult, DownloadedTrackInfo } from '../types';

  type SearchFilterType = 'all' | 'songs' | 'albums' | 'artists' | 'playlists';

  interface BrowseCategory {
    title: string;
    color: string;
    image?: string;
    query?: string;
  }

  interface Props {
    searchFilter: SearchFilterType;
    isSearching: boolean;
    searchResult: SearchAllResult;
    recentSearches: string[];
    browseCategories: BrowseCategory[];
    currentTrack: TrackInfo | null;
    isPlaying: boolean;
    downloadedTracks: DownloadedTrackInfo[];
    isLiked: (trackId: string) => boolean;
    onSetSearchFilter: (filter: SearchFilterType) => void;
    onClearRecentSearches: () => void;
    onExecuteSearch: (query: string) => void;
    onRemoveRecentSearch: (query: string) => void;
    onSelectBrowseCategory: (cat: BrowseCategory) => void;
    onPlaySingle: (track: TrackInfo, list: TrackInfo[]) => void;
    onTrackMenu: (track: TrackInfo, e: MouseEvent) => void;
    onNavigateToArtist: (artist: string, artistId?: string | null) => void;
    onNavigateToCollection: (collectionId: string) => void;
    onToggleLike: (track: TrackInfo, e: MouseEvent) => void;
  }

  let {
    searchFilter,
    isSearching,
    searchResult,
    recentSearches,
    browseCategories,
    currentTrack,
    isPlaying,
    downloadedTracks,
    isLiked,
    onSetSearchFilter,
    onClearRecentSearches,
    onExecuteSearch,
    onRemoveRecentSearch,
    onSelectBrowseCategory,
    onPlaySingle,
    onTrackMenu,
    onNavigateToArtist,
    onNavigateToCollection,
    onToggleLike
  }: Props = $props();

  const POPULAR_GENRES = [
    { title: 'Pop', accent: 'bg-rose-500/85', query: 'Pop hits' },
    { title: 'Rock', accent: 'bg-red-500/85', query: 'Rock hits' },
    { title: 'Hip Hop', accent: 'bg-sky-500/85', query: 'Hip Hop' },
    { title: 'Top Hits', accent: 'bg-teal-500/85', query: 'Top hits' },
    { title: 'Jazz', accent: 'bg-amber-500/85', query: 'Jazz' },
    { title: 'Electronic', accent: 'bg-purple-500/85', query: 'Electronic dance' }
  ] as const;
</script>

<div class="space-y-4 md:space-y-6">
  <!-- BitChord Unified Dark Segmented Pill Track -->
  {#if isSearching || searchResult.tracks.length > 0 || searchResult.albums.length > 0 || searchResult.artists.length > 0 || searchResult.playlists.length > 0}
    <div class="inline-flex max-w-full items-center overflow-x-auto no-scrollbar flex-nowrap rounded-full bg-panel p-1 ring-1 ring-white/[0.06]">
      {#each (['all', 'songs', 'albums', 'artists', 'playlists'] as const) as f}
        <button
          type="button"
          onclick={() => onSetSearchFilter(f)}
          aria-pressed={searchFilter === f}
          class="shrink-0 rounded-full px-4 py-1.5 text-xs font-semibold capitalize transition-[background-color,color,transform,opacity,width,height] {searchFilter === f ? 'bg-white/[0.22] text-white shadow-sm' : 'text-muted-fg hover:text-white'}"
        >
          {f === 'all' ? 'All' : f === 'songs' ? 'Songs' : f === 'albums' ? 'Albums' : f === 'artists' ? 'Artists' : 'Playlists'}
        </button>
      {/each}
    </div>
  {/if}

  {#if isSearching}
    <div class="space-y-6 py-2" role="status" aria-live="polite" aria-label="Searching catalog">
      <div class="h-3 w-28 rounded bg-panel animate-pulse"></div>
      <div class="flex items-center gap-4 p-4 rounded-2xl bg-panel animate-pulse">
        <div class="h-16 w-16 rounded-xl bg-white/[0.06] shrink-0"></div>
        <div class="flex-1 space-y-2.5">
          <div class="h-4 w-44 rounded bg-white/[0.08]"></div>
          <div class="h-3 w-28 rounded bg-white/[0.05]"></div>
        </div>
      </div>
      <div class="space-y-2.5">
        {#each [0, 1, 2, 3, 4] as _i}
          <div class="flex items-center gap-3 px-2 py-2 animate-pulse">
            <div class="h-11 w-11 rounded-lg bg-panel shrink-0"></div>
            <div class="flex-1 space-y-2">
              <div class="h-3.5 w-3/5 max-w-[220px] rounded bg-panel"></div>
              <div class="h-3 w-2/5 max-w-[140px] rounded bg-panel"></div>
            </div>
            <div class="h-3 w-9 rounded bg-panel shrink-0"></div>
          </div>
        {/each}
      </div>
    </div>
  {:else if searchResult.tracks.length === 0 && searchResult.albums.length === 0 && searchResult.artists.length === 0 && searchResult.playlists.length === 0}
    <div class="space-y-6 pt-2">
      <!-- Recent Searches Chips (Spotify mobile style) -->
      {#if recentSearches.length > 0}
        <div>
          <div class="flex items-center justify-between mb-2.5">
            <h3 class="text-xs font-bold uppercase tracking-wider text-muted-fg">Recent Searches</h3>
            <button
              type="button"
              onclick={onClearRecentSearches}
              class="text-xs font-semibold text-muted-fg hover:text-white transition-colors"
            >
              Clear All
            </button>
          </div>
          <div class="flex flex-wrap gap-2">
            {#each recentSearches as rs}
              <div class="flex items-center gap-1.5 px-3 py-1.5 rounded-full bg-white/[0.08] hover:bg-white/[0.14] text-xs font-medium text-white transition-[background-color,color,transform,opacity,width,height]">
                <button
                  type="button"
                  onclick={() => onExecuteSearch(rs)}
                  class="hover:underline"
                >
                  {rs}
                </button>
                <button
                  type="button"
                  onclick={() => onRemoveRecentSearch(rs)}
                  aria-label={`Remove ${rs}`}
                  class="text-muted-fg hover:text-white ml-0.5 flex items-center justify-center"
                  title="Remove"
                >
                  <Icon name="x" size={12} />
                </button>
              </div>
            {/each}
          </div>
        </div>
      {/if}

      <!-- 6-Column "Popular Genres" Grid -->
      <div>
        <h3 class="text-base sm:text-lg font-bold text-white tracking-tight mb-3">Popular Genres</h3>
        <div class="grid grid-cols-2 @[520px]:grid-cols-[repeat(auto-fill,minmax(130px,1fr))] gap-2.5 sm:gap-3">
          {#each POPULAR_GENRES as g}
            <button
              type="button"
              onclick={() => onExecuteSearch(g.query)}
              class="h-20 sm:h-24 rounded-2xl px-4 py-3 bg-panel hover:bg-panel2 ring-1 ring-inset ring-white/[0.07] hover:ring-white/[0.14] text-left flex flex-col justify-between active:scale-[0.98] transition-[background-color,color,transform,opacity,width,height] cursor-pointer select-none group"
            >
              <span class="w-6 h-1 rounded-full {g.accent} opacity-80 group-hover:w-9 transition-[background-color,color,transform,opacity,width,height]"></span>
              <span class="font-semibold text-white text-sm sm:text-base tracking-tight">{g.title}</span>
            </button>
          {/each}
        </div>
      </div>
    </div>
  {:else}
    <!-- TAB: ALL -->
    {#if searchFilter === 'all'}
      <div class="space-y-8">
        {#if searchResult.tracks.length > 0}
          <div class="grid grid-cols-1 @[760px]:grid-cols-12 gap-6">
            <!-- Top Result Card -->
            <div class="@[760px]:col-span-5 flex flex-col">
              <h3 class="text-xs font-bold uppercase tracking-wider text-muted-fg mb-2.5">Top Result</h3>
              {#if searchResult.artists.length > 0}
                {@const topArtist = searchResult.artists[0]}
                <div
                  role="button"
                  tabindex="0"
                  onclick={() => onNavigateToArtist(topArtist.name, topArtist.id)}
                  onkeydown={(e) => e.key === 'Enter' && onNavigateToArtist(topArtist.name, topArtist.id)}
                  class="group relative flex-1 bg-white/[0.045] hover:bg-white/[0.08] ring-1 ring-inset ring-white/[0.07] p-5 rounded-2xl transition-[background-color,color,transform,opacity,width,height] duration-200 cursor-pointer flex items-center justify-between "
                >
                  <div class="flex items-center gap-4 min-w-0">
                    {#if topArtist.avatar_url}
                      <img
                        src={topArtist.avatar_url}
                        alt=""
                        class="h-20 w-20 sm:h-24 sm:w-24 rounded-full object-cover bg-neutral-900 shrink-0 ring-1 ring-inset ring-white/[0.08]"
                      />
                    {:else}
                      <div class="h-20 w-20 sm:h-24 sm:w-24 rounded-full bg-white/5 ring-1 ring-inset ring-white/[0.08] flex items-center justify-center shrink-0 text-white/50">
                        <Icon name="user" size={32} />
                      </div>
                    {/if}
                    <div class="min-w-0">
                      <h4 class="text-xl sm:text-2xl font-bold text-white tracking-tight truncate">
                        {topArtist.name}
                      </h4>
                      <p class="text-xs sm:text-sm text-muted-fg font-medium mt-0.5">
                        Artist
                      </p>
                    </div>
                  </div>

                  <button
                    type="button"
                    onclick={(e) => { e.stopPropagation(); onNavigateToArtist(topArtist.name, topArtist.id); }}
                    class="h-11 w-11 sm:h-12 sm:w-12 rounded-full bg-white text-black hover:bg-white/85 flex items-center justify-center hover:scale-105 active:scale-95 transition-[background-color,color,transform,opacity,width,height] shrink-0 ml-3"
                    aria-label="Play Artist"
                  >
                    <Icon name="play" size={20} class="fill-current text-black" />
                  </button>
                </div>
              {:else}
                <div
                  role="button"
                  tabindex="0"
                  onclick={() => onPlaySingle(searchResult.tracks[0], searchResult.tracks)}
                  onkeydown={(e) => e.key === 'Enter' && onPlaySingle(searchResult.tracks[0], searchResult.tracks)}
                  class="group relative flex-1 bg-white/[0.045] hover:bg-white/[0.08] ring-1 ring-inset ring-white/[0.07] p-5 rounded-2xl transition-[background-color,color,transform,opacity,width,height] duration-200 cursor-pointer flex flex-col justify-between "
                >
                  <div class="flex items-center sm:block gap-4">
                    <img
                      src={searchResult.tracks[0].thumbnail_url}
                      alt=""
                      class="h-16 w-16 sm:h-28 sm:w-28 rounded-xl sm:rounded-2xl object-cover ring-1 ring-inset ring-white/[0.08] bg-neutral-900 shrink-0"
                    />
                    <div class="min-w-0 flex-1 sm:mt-4">
                      <h4 class="text-base sm:text-2xl font-bold text-white tracking-tight truncate sm:line-clamp-2">
                        {searchResult.tracks[0].title}
                      </h4>
                      <div class="flex items-center gap-2 mt-1 sm:mt-2">
                        <span class="text-xs sm:text-sm text-muted-fg truncate font-medium">
                          {searchResult.tracks[0].artist}
                        </span>
                        <span class="rounded-full bg-white/10 px-2 py-0.5 text-[10px] font-semibold uppercase tracking-wider text-white/75 shrink-0">
                          Song
                        </span>
                      </div>
                    </div>
                  </div>

                  <button
                    type="button"
                    onclick={(e) => { e.stopPropagation(); onPlaySingle(searchResult.tracks[0], searchResult.tracks); }}
                    class="mt-3 sm:mt-0 sm:absolute sm:bottom-5 sm:right-5 flex h-11 w-11 sm:h-12 sm:w-12 items-center justify-center rounded-full bg-white text-black hover:bg-white/85 hover:scale-105 active:scale-95 transition-[background-color,color,transform,opacity,width,height] self-end"
                    aria-label="Play"
                  >
                    {#if currentTrack?.id === searchResult.tracks[0].id && isPlaying}
                      <Icon name="pause" size={20} class="fill-current text-black" />
                    {:else}
                      <Icon name="play" size={20} class="fill-current text-black" />
                    {/if}
                  </button>
                </div>
              {/if}
            </div>

            <!-- Top 4 Songs -->
            <div class="@[760px]:col-span-7 flex flex-col">
              <div class="flex items-center justify-between mb-2">
                <h3 class="text-xs font-bold uppercase tracking-wider text-muted-fg">Songs</h3>
                {#if searchResult.tracks.length > 4}
                  <button
                    type="button"
                    onclick={() => onSetSearchFilter('songs')}
                    class="text-xs font-semibold text-muted-fg hover:text-white transition-colors"
                  >
                    See all ({searchResult.tracks.length})
                  </button>
                {/if}
              </div>
              <div class="divide-y divide-white/[0.06]">
                {#each searchResult.tracks.slice(0, 4) as t (t.id)}
                  <TrackRow
                    track={t}
                    isCurrent={currentTrack?.id === t.id}
                    {isPlaying}
                    isDownloaded={downloadedTracks.some(d => d.video_id === t.id)}
                    isLiked={isLiked(t.id)}
                    onPlay={() => onPlaySingle(t, searchResult.tracks)}
                    onMenu={(e) => onTrackMenu(t, e)}
                    onArtistClick={() => onNavigateToArtist(t.artist)}
                    onToggleLike={(e) => onToggleLike(t, e)}
                  />
                {/each}
              </div>
            </div>
          </div>
        {/if}

        <!-- Additional Songs in All Tab (5 to 14) -->
        {#if searchResult.tracks.length > 4}
          <section class="space-y-1">
            <div class="divide-y divide-white/[0.04]">
              {#each searchResult.tracks.slice(4, 14) as t, idx (t.id + '_' + (idx + 4))}
                <TrackRow
                  track={t}
                  index={idx + 4}
                  isCurrent={currentTrack?.id === t.id}
                  {isPlaying}
                  isDownloaded={downloadedTracks.some(d => d.video_id === t.id)}
                  isLiked={isLiked(t.id)}
                  onPlay={() => onPlaySingle(t, searchResult.tracks)}
                  onMenu={(e) => onTrackMenu(t, e)}
                  onArtistClick={() => onNavigateToArtist(t.artist)}
                  onToggleLike={(e) => onToggleLike(t, e)}
                />
              {/each}
            </div>
          </section>
        {/if}

        <!-- Artists Section -->
        {#if searchResult.artists.length > 0}
          <section class="space-y-4 pt-2">
            <div class="flex items-center justify-between">
              <h3 class="text-lg md:text-xl font-bold text-white tracking-tight">Artists</h3>
              {#if searchResult.artists.length > 6}
                <button
                  type="button"
                  onclick={() => onSetSearchFilter('artists')}
                  class="text-xs font-semibold text-white/50 hover:text-white transition-colors"
                >
                  See all
                </button>
              {/if}
            </div>
            <div class="grid grid-cols-[repeat(auto-fill,minmax(145px,1fr))] gap-4 sm:gap-5">
              {#each searchResult.artists.slice(0, 6) as art}
                <div
                  role="button"
                  tabindex="0"
                  onclick={() => onNavigateToArtist(art.name, art.id)}
                  onkeydown={(e) => e.key === 'Enter' && onNavigateToArtist(art.name, art.id)}
                  class="group cursor-pointer text-center"
                >
                  <div class="h-24 w-24 md:h-28 md:w-28 rounded-full overflow-hidden mx-auto bg-neutral-900 ring-1 ring-inset ring-white/[0.08] relative">
                    {#if art.avatar_url}
                      <img
                        src={art.avatar_url}
                        alt=""
                        onerror={(e) => { (e.currentTarget as HTMLElement).style.display = 'none'; }}
                        class="h-full w-full object-cover transition-transform duration-300"
                      />
                    {/if}
                    <div class="absolute inset-0 bg-neutral-900 flex items-center justify-center text-muted-fg/60 -z-10">
                      <Icon name="music" size={24} />
                    </div>
                  </div>
                  <h4 class="mt-2.5 truncate text-sm font-semibold text-white">{art.name}</h4>
                  <p class="text-xs text-muted-fg mt-0.5">Artist</p>
                </div>
              {/each}
            </div>
          </section>
        {/if}

        <!-- Albums Section -->
        {#if searchResult.albums.length > 0}
          <section class="space-y-4 pt-2">
            <div class="flex items-center justify-between">
              <h3 class="text-lg md:text-xl font-bold text-white tracking-tight">Albums</h3>
              {#if searchResult.albums.length > 6}
                <button
                  type="button"
                  onclick={() => onSetSearchFilter('albums')}
                  class="text-xs font-semibold text-white/50 hover:text-white transition-colors"
                >
                  See all
                </button>
              {/if}
            </div>
            <div class="grid grid-cols-[repeat(auto-fill,minmax(145px,1fr))] gap-4 sm:gap-5">
              {#each searchResult.albums.slice(0, 6) as alb}
                <div
                  role="button"
                  tabindex="0"
                  onclick={() => onNavigateToCollection(alb.id)}
                  onkeydown={(e) => e.key === 'Enter' && onNavigateToCollection(alb.id)}
                  class="group cursor-pointer text-left"
                >
                  <img src={alb.cover_url} alt="" loading="lazy" decoding="async" class="aspect-square w-full rounded-2xl object-cover bg-neutral-900 ring-1 ring-inset ring-white/[0.08] group-hover:brightness-110 transition-[background-color,color,transform,opacity,width,height] duration-300" />
                  <h4 class="mt-2.5 truncate text-sm font-semibold text-white">{alb.name}</h4>
                  <p class="truncate text-xs text-muted-fg mt-0.5">{alb.artist}{#if alb.year} • {alb.year}{/if}</p>
                </div>
              {/each}
            </div>
          </section>
        {/if}

        <!-- Playlists Section -->
        {#if searchResult.playlists.length > 0}
          <section class="space-y-4 pt-2">
            <div class="flex items-center justify-between">
              <h3 class="text-lg md:text-xl font-bold text-white tracking-tight">Playlists</h3>
              {#if searchResult.playlists.length > 6}
                <button
                  type="button"
                  onclick={() => onSetSearchFilter('playlists')}
                  class="text-xs font-semibold text-white/50 hover:text-white transition-colors"
                >
                  See all
                </button>
              {/if}
            </div>
            <div class="grid grid-cols-[repeat(auto-fill,minmax(145px,1fr))] gap-4 sm:gap-5">
              {#each searchResult.playlists.slice(0, 6) as pl}
                <div
                  role="button"
                  tabindex="0"
                  onclick={() => onNavigateToCollection(pl.id)}
                  onkeydown={(e) => e.key === 'Enter' && onNavigateToCollection(pl.id)}
                  class="group cursor-pointer text-left"
                >
                  <img src={pl.thumbnail_url} alt="" loading="lazy" decoding="async" class="aspect-square w-full rounded-2xl object-cover bg-neutral-900 ring-1 ring-inset ring-white/[0.08] group-hover:brightness-110 transition-[background-color,color,transform,opacity,width,height] duration-300" />
                  <h4 class="mt-2.5 truncate text-sm font-semibold text-white">{pl.name}</h4>
                  <p class="truncate text-xs text-muted-fg mt-0.5">{pl.author || 'Playlist'}</p>
                </div>
              {/each}
            </div>
          </section>
        {/if}

        <!-- 6-Column "Popular Genres" Bento Grid -->
        <section class="space-y-3 pt-4">
          <h3 class="text-xs font-bold uppercase tracking-wider text-muted-fg">Popular Genres</h3>
          <div class="grid grid-cols-[repeat(auto-fill,minmax(130px,1fr))] gap-3">
            {#each POPULAR_GENRES as g}
              <button
                type="button"
                onclick={() => onExecuteSearch(g.query)}
                class="h-20 sm:h-24 rounded-2xl px-4 py-3 bg-panel hover:bg-panel2 ring-1 ring-inset ring-white/[0.07] hover:ring-white/[0.14] text-left flex flex-col justify-between active:scale-[0.98] transition-[background-color,color,transform,opacity,width,height] cursor-pointer select-none group"
              >
                <span class="w-6 h-1 rounded-full {g.accent} opacity-80 group-hover:w-9 transition-[background-color,color,transform,opacity,width,height]"></span>
                <span class="font-semibold text-white text-sm sm:text-base tracking-tight">{g.title}</span>
              </button>
            {/each}
          </div>
        </section>
      </div>

    <!-- TAB: SONGS (FULL SPOTIFY TRACK TABLE) -->
    {:else if searchFilter === 'songs'}
      <section class="space-y-3">
        <div class="flex items-center justify-between">
          <h3 class="text-xs font-bold uppercase tracking-wider text-muted-fg">All Songs ({searchResult.tracks.length})</h3>
        </div>
        <!-- Table Header on desktop -->
        <div class="hidden md:grid grid-cols-12 gap-4 px-3 py-2 text-xs font-semibold text-muted-fg uppercase tracking-wider border-b border-white/[0.06]">
          <div class="col-span-1 text-center">#</div>
          <div class="col-span-6">Title</div>
          <div class="col-span-3">Album</div>
          <div class="col-span-2 text-right pr-2">Duration</div>
        </div>
        <div class="divide-y divide-white/[0.04]">
          {#each searchResult.tracks as t, idx (t.id + '_' + idx)}
            <TrackRow
              track={t}
              index={idx}
              isCurrent={currentTrack?.id === t.id}
              {isPlaying}
              isDownloaded={downloadedTracks.some(d => d.video_id === t.id)}
              isLiked={isLiked(t.id)}
              onPlay={() => onPlaySingle(t, searchResult.tracks)}
              onMenu={(e) => onTrackMenu(t, e)}
              onArtistClick={() => onNavigateToArtist(t.artist)}
              onToggleLike={(e) => onToggleLike(t, e)}
            />
          {/each}
        </div>
      </section>

    <!-- TAB: ALBUMS -->
    {:else if searchFilter === 'albums'}
      <section class="space-y-4">
        <h3 class="text-xs font-bold uppercase tracking-wider text-muted-fg">Albums ({searchResult.albums.length})</h3>
        {#if searchResult.albums.length === 0}
          <p class="text-sm text-muted-fg py-12 text-center">No albums found for this query.</p>
        {:else}
          <div class="grid grid-cols-[repeat(auto-fill,minmax(145px,1fr))] gap-4 sm:gap-5">
            {#each searchResult.albums as alb (alb.id)}
              <div
                role="button"
                tabindex="0"
                onclick={() => onNavigateToCollection(alb.id)}
                onkeydown={(e) => e.key === 'Enter' && onNavigateToCollection(alb.id)}
                class="group cursor-pointer text-left"
              >
                <img src={alb.cover_url} alt="" class="aspect-square w-full rounded-2xl object-cover bg-neutral-900 ring-1 ring-inset ring-white/[0.08] group-hover:brightness-110 transition-[background-color,color,transform,opacity,width,height] duration-300" />
                <h4 class="mt-2.5 truncate text-sm font-semibold text-white">{alb.name}</h4>
                <p class="truncate text-xs text-muted-fg mt-0.5">{alb.artist}{#if alb.year} • {alb.year}{/if}</p>
              </div>
            {/each}
          </div>
        {/if}
      </section>

    <!-- TAB: ARTISTS -->
    {:else if searchFilter === 'artists'}
      <section class="space-y-4">
        <h3 class="text-xs font-bold uppercase tracking-wider text-muted-fg">Artists ({searchResult.artists.length})</h3>
        {#if searchResult.artists.length === 0}
          <p class="text-sm text-muted-fg py-12 text-center">No artists found for this query.</p>
        {:else}
          <div class="grid grid-cols-[repeat(auto-fill,minmax(145px,1fr))] gap-4 sm:gap-5">
            {#each searchResult.artists as art (art.id)}
              <div
                role="button"
                tabindex="0"
                onclick={() => onNavigateToArtist(art.name, art.id)}
                onkeydown={(e) => e.key === 'Enter' && onNavigateToArtist(art.name, art.id)}
                class="group cursor-pointer text-center"
              >
                <img src={art.avatar_url} alt="" class="h-24 w-24 md:h-28 md:w-28 rounded-full object-cover mx-auto bg-neutral-900 ring-1 ring-inset ring-white/[0.08] transition-transform duration-300" />
                <h4 class="mt-2.5 truncate text-sm font-semibold text-white">{art.name}</h4>
                <p class="text-xs text-muted-fg mt-0.5">Artist</p>
              </div>
            {/each}
          </div>
        {/if}
      </section>

    <!-- TAB: PLAYLISTS -->
    {:else if searchFilter === 'playlists'}
      <section class="space-y-4">
        <h3 class="text-xs font-bold uppercase tracking-wider text-muted-fg">Playlists ({searchResult.playlists.length})</h3>
        {#if searchResult.playlists.length === 0}
          <p class="text-sm text-muted-fg py-12 text-center">No playlists found for this query.</p>
        {:else}
          <div class="grid grid-cols-[repeat(auto-fill,minmax(145px,1fr))] gap-4 sm:gap-5">
            {#each searchResult.playlists as pl (pl.id)}
              <div
                role="button"
                tabindex="0"
                onclick={() => onNavigateToCollection(pl.id)}
                onkeydown={(e) => e.key === 'Enter' && onNavigateToCollection(pl.id)}
                class="group cursor-pointer text-left"
              >
                <img src={pl.thumbnail_url} alt="" class="aspect-square w-full rounded-2xl object-cover bg-neutral-900 ring-1 ring-inset ring-white/[0.08] group-hover:brightness-110 transition-[background-color,color,transform,opacity,width,height] duration-300" />
                <h4 class="mt-2.5 truncate text-sm font-semibold text-white">{pl.name}</h4>
                <p class="truncate text-xs text-muted-fg mt-0.5">{pl.author || 'Playlist'}</p>
              </div>
            {/each}
          </div>
        {/if}
      </section>
    {/if}
  {/if}
</div>
