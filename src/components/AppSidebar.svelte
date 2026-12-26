<script lang="ts">
  import Icon from './Icon.svelte';
  import { getHighResCoverUrl } from '../utils/audioInfo';
  import type { TrackInfo, DownloadedTrackInfo } from '../types';
  import type { Playlist } from '../library';

  interface Props {
    activeNav: string;
    librarySubTab?: string;
    viewingLocalPlaylist?: Playlist | null;
    downloadedTracks?: DownloadedTrackInfo[];
    favoriteTracks?: TrackInfo[];
    localPlaylists?: Playlist[];
    savedAlbums?: any[];
    savedArtists?: any[];
    isYtLoggedIn?: boolean;
    ytAccountInfo?: any;
    onNavigate: (nav: string, subTab?: string) => void;
    onOpenCreatePlaylist?: () => void;
    onOpenImportModal?: () => void;
    onOpenLikedSongs?: () => void;
    onOpenDownloads?: () => void;
    onOpenLocalPlaylist?: (pl: Playlist) => void;
    onOpenYtSyncModal?: () => void;
    onOpenSettings?: () => void;
    onOpenListenTogether?: () => void;
    onDropTrackToPlaylist?: (playlistId: string, track: TrackInfo) => void;
  }

  let {
    activeNav,
    librarySubTab = 'all',
    viewingLocalPlaylist = null,
    downloadedTracks = [],
    favoriteTracks = [],
    localPlaylists = [],
    savedAlbums = [],
    savedArtists = [],
    isYtLoggedIn = false,
    ytAccountInfo,
    onNavigate,
    onOpenLikedSongs,
    onOpenDownloads,
    onOpenLocalPlaylist,
    onOpenCreatePlaylist,
    onOpenImportModal,
    onOpenYtSyncModal,
    onOpenSettings,
    onOpenListenTogether,
    onDropTrackToPlaylist
  }: Props = $props();

  function readInitialCollapsed(): boolean {
    try {
      return localStorage.getItem('rmusic_sidebar_collapsed') === 'true';
    } catch {
      return false;
    }
  }

  let isCollapsed = $state(readInitialCollapsed());
  let playlistQuery = $state('');
  let showPlaylistSearch = $state(false);
  let dragOverPlaylistId = $state<string | null>(null);

  function toggleCollapsed() {
    isCollapsed = !isCollapsed;
    try {
      localStorage.setItem('rmusic_sidebar_collapsed', String(isCollapsed));
    } catch {}
  }

  let filteredPlaylists = $derived.by(() => {
    const userCreated = localPlaylists.filter(p => p.id !== 'favs');
    if (!playlistQuery.trim()) return userCreated;
    const q = playlistQuery.trim().toLowerCase();
    return userCreated.filter(p => p.name.toLowerCase().includes(q));
  });
</script>

<aside class="hidden md:flex shrink-0 {isCollapsed ? 'w-[64px]' : 'w-[216px] lg:w-[232px]'} bg-black/22 backdrop-blur-xl border-r border-white/[0.06] flex-col h-full overflow-hidden select-none transition-[background-color,color,transform,opacity,width,height] duration-300">
  <!-- DESKTOP BRAND HEADER WITH COLLAPSE TOGGLE -->
  {#if isCollapsed}
    <div data-tauri-drag-region class="h-12 px-2 flex items-center justify-center shrink-0">
      <button
        type="button"
        data-tauri-drag-region="false"
        onclick={toggleCollapsed}
        class="w-10 h-10 rounded-xl bg-white/[0.05] hover:bg-white/[0.1] flex items-center justify-center transition-[background-color,color,transform,opacity,width,height] cursor-pointer hover:scale-105 active:scale-95 group"
        title="Expand sidebar"
      >
        <div class="relative w-6 h-6 flex items-center justify-center text-white">
          <img src="/logo.png" alt="RMusic" class="w-6 h-6 rounded-md object-cover ring-1 ring-white/[0.1] group-hover:opacity-20 transition-opacity" />
          <div class="absolute inset-0 flex items-center justify-center text-white opacity-0 group-hover:opacity-100 transition-opacity">
            <Icon name="chevron-right" size={16} />
          </div>
        </div>
      </button>
    </div>
  {:else}
    <div data-tauri-drag-region class="h-12 px-4 flex items-center justify-between shrink-0">
      <div class="flex items-center gap-2.5 overflow-hidden pointer-events-none">
        <img src="/logo.png" alt="RMusic" class="w-7 h-7 rounded-lg object-cover ring-1 ring-white/[0.1] shrink-0" />
        <span class="text-base font-bold tracking-tight text-white truncate">RMusic<span style="color: var(--accent-primary, #2dd4bf);">.</span></span>
      </div>
      <button
        type="button"
        data-tauri-drag-region="false"
        onclick={toggleCollapsed}
        class="w-7 h-7 flex items-center justify-center rounded-lg bg-white/[0.05] hover:bg-white/[0.1] text-muted-fg hover:text-white transition-[background-color,color,transform,opacity,width,height] text-xs shrink-0"
        title="Collapse sidebar"
      >
        <Icon name="chevron-left" size={13} />
      </button>
    </div>
  {/if}

  <!-- PRIMARY NAVIGATION: Home, Explore, Library -->
  <div class="py-2 space-y-1 shrink-0 px-2.5">
    <button
      type="button"
      onclick={() => onNavigate('home')}
      title="Home"
      class="relative w-full flex items-center {isCollapsed ? 'justify-center px-0' : 'gap-3.5 px-3'} py-2.5 rounded-xl text-[14px] font-medium transition-colors {activeNav === 'home' && !viewingLocalPlaylist ? 'bg-white/[0.07] text-white font-semibold' : 'text-muted-fg hover:text-white hover:bg-white/[0.04]'}"
    >
      {#if activeNav === 'home' && !viewingLocalPlaylist}
        <span class="absolute left-0 top-2.5 bottom-2.5 w-[2.5px] rounded-full" style="background-color: var(--accent-primary, #2dd4bf);"></span>
      {/if}
      <Icon name="home" size={19} filled={activeNav === 'home' && !viewingLocalPlaylist} class={activeNav === 'home' && !viewingLocalPlaylist ? 'text-white' : 'text-muted-fg'} />
      {#if !isCollapsed}<span>Home</span>{/if}
    </button>

    <button
      type="button"
      onclick={() => onNavigate('explore')}
      title="Explore"
      class="relative w-full flex items-center {isCollapsed ? 'justify-center px-0' : 'gap-3.5 px-3'} py-2.5 rounded-xl text-[14px] font-medium transition-colors {activeNav === 'explore' ? 'bg-white/[0.07] text-white font-semibold' : 'text-muted-fg hover:text-white hover:bg-white/[0.04]'}"
    >
      {#if activeNav === 'explore'}
        <span class="absolute left-0 top-2.5 bottom-2.5 w-[2.5px] rounded-full" style="background-color: var(--accent-primary, #2dd4bf);"></span>
      {/if}
      <Icon name="grid" size={19} filled={activeNav === 'explore'} class={activeNav === 'explore' ? 'text-white' : 'text-muted-fg'} />
      {#if !isCollapsed}<span>Explore</span>{/if}
    </button>

    <button
      type="button"
      onclick={() => onNavigate('library')}
      title="Library"
      class="relative w-full flex items-center {isCollapsed ? 'justify-center px-0' : 'gap-3.5 px-3'} py-2.5 rounded-xl text-[14px] font-medium transition-colors {activeNav === 'library' && !viewingLocalPlaylist && librarySubTab !== 'songs' && librarySubTab !== 'downloads' ? 'bg-white/[0.07] text-white font-semibold' : 'text-muted-fg hover:text-white hover:bg-white/[0.04]'}"
    >
      {#if activeNav === 'library' && !viewingLocalPlaylist && librarySubTab !== 'songs' && librarySubTab !== 'downloads'}
        <span class="absolute left-0 top-2.5 bottom-2.5 w-[2.5px] rounded-full" style="background-color: var(--accent-primary, #2dd4bf);"></span>
      {/if}
      <Icon name="library" size={19} class={activeNav === 'library' && !viewingLocalPlaylist && librarySubTab !== 'songs' && librarySubTab !== 'downloads' ? 'text-white' : 'text-muted-fg'} />
      {#if !isCollapsed}<span>Library</span>{/if}
    </button>
  </div>

  <!-- SEPARATOR -->
  <div class="h-px bg-white/[0.05] mx-4 my-1.5"></div>

  <!-- UNIFIED YOUR LIBRARY SECTION (Liked Songs, Downloads & Playlists) -->
  {#if !isCollapsed}
    <div class="px-4 pt-1.5 pb-1.5 flex items-center justify-between">
      <span class="inst-label">Your Library</span>
      <div class="flex items-center gap-1">
        {#if localPlaylists.length >= 4}
          <button
            type="button"
            onclick={() => {
              showPlaylistSearch = !showPlaylistSearch;
              if (!showPlaylistSearch) playlistQuery = '';
            }}
            title="Search library"
            class="w-6 h-6 flex items-center justify-center rounded-md hover:bg-white/[0.08] transition-[background-color,color,transform,opacity,width,height] {showPlaylistSearch ? 'text-white bg-white/[0.08]' : 'text-muted-fg hover:text-white'}"
          >
            <Icon name="search" size={13} />
          </button>
        {/if}
        {#if onOpenCreatePlaylist}
          <button
            type="button"
            onclick={onOpenCreatePlaylist}
            title="New Playlist"
            class="w-6 h-6 flex items-center justify-center rounded-md hover:bg-white/[0.08] text-muted-fg hover:text-white active:scale-90 transition-[background-color,color,transform,opacity,width,height]"
          >
            <Icon name="plus" size={14} />
          </button>
        {/if}
      </div>
    </div>
    {#if showPlaylistSearch && localPlaylists.length >= 4}
      <div class="px-3 pb-2">
        <input
          type="text"
          bind:value={playlistQuery}
          placeholder="Search playlists..."
          class="w-full rounded-lg bg-white/[0.05] focus:bg-white/[0.08] px-3 py-1.5 text-xs text-white placeholder-muted-fg outline-none transition-colors"
        />
      </div>
    {/if}
  {/if}

  <div class="flex-1 overflow-y-auto no-scrollbar px-2.5 py-1 pb-28 space-y-1 min-h-0">
    <!-- 1. Liked Songs Row -->
    <button
      type="button"
      onclick={onOpenLikedSongs ? onOpenLikedSongs : () => onNavigate('library', 'songs')}
      title="Liked Songs • {favoriteTracks.length} songs"
      class="group w-full flex items-center {isCollapsed ? 'justify-center p-1.5' : 'gap-3 px-2 py-2'} rounded-xl transition-[background-color,color,transform,opacity,width,height] {activeNav === 'library' && librarySubTab === 'songs' && !viewingLocalPlaylist ? 'bg-white/[0.09] text-white' : 'text-muted-fg hover:text-white hover:bg-white/[0.05]'}"
    >
      <div class="w-11 h-11 rounded-lg bg-white flex items-center justify-center text-black shrink-0">
        <Icon name="heart" size={18} filled={true} />
      </div>
      {#if !isCollapsed}
        <div class="min-w-0 flex-1 text-left">
          <div class="truncate text-[13.5px] leading-snug {activeNav === 'library' && librarySubTab === 'songs' && !viewingLocalPlaylist ? 'text-white font-semibold' : 'text-white/85 group-hover:text-white font-medium'}">Liked Songs</div>
          <div class="truncate text-[11.5px] text-muted-fg">Playlist • {favoriteTracks.length} songs</div>
        </div>
      {/if}
    </button>

    <!-- 2. Downloads Row -->
    <button
      type="button"
      onclick={onOpenDownloads ? onOpenDownloads : () => onNavigate('library', 'downloads')}
      title="Downloads • {downloadedTracks.length} songs"
      class="group w-full flex items-center {isCollapsed ? 'justify-center p-1.5' : 'gap-3 px-2 py-2'} rounded-xl transition-[background-color,color,transform,opacity,width,height] {(activeNav === 'downloads' || (activeNav === 'library' && librarySubTab === 'downloads')) && !viewingLocalPlaylist ? 'bg-white/[0.09] text-white' : 'text-muted-fg hover:text-white hover:bg-white/[0.05]'}"
    >
      <div class="w-11 h-11 rounded-lg bg-white/[0.07] ring-1 ring-inset ring-white/[0.08] flex items-center justify-center text-white shrink-0 transition-transform ">
        <Icon name="download" size={18} />
      </div>
      {#if !isCollapsed}
        <div class="min-w-0 flex-1 text-left">
          <div class="truncate text-[13.5px] leading-snug {(activeNav === 'downloads' || (activeNav === 'library' && librarySubTab === 'downloads')) && !viewingLocalPlaylist ? 'text-white font-semibold' : 'text-white/85 group-hover:text-white font-medium'}">Downloads</div>
          <div class="truncate text-[11.5px] text-muted-fg">Offline • {downloadedTracks.length} songs</div>
        </div>
      {/if}
    </button>

    <!-- 3. User Playlists -->
    {#if filteredPlaylists.length > 0}
      {#each filteredPlaylists as pl (pl.id)}
        {@const isActive = viewingLocalPlaylist?.id === pl.id}
        {@const coverThumb = pl.tracks?.[0]?.thumbnail_url}
        <button
          type="button"
          onclick={() => onOpenLocalPlaylist ? onOpenLocalPlaylist(pl) : onNavigate('library', 'playlists')}
          ondragover={(e) => {
            if (e.dataTransfer?.types.includes('application/rmusic-track')) {
              e.preventDefault();
              e.dataTransfer.dropEffect = 'copy';
              dragOverPlaylistId = pl.id;
            }
          }}
          ondragleave={() => {
            if (dragOverPlaylistId === pl.id) dragOverPlaylistId = null;
          }}
          ondrop={(e) => {
            dragOverPlaylistId = null;
            const raw = e.dataTransfer?.getData('application/rmusic-track');
            if (raw && onDropTrackToPlaylist) {
              e.preventDefault();
              try {
                const track = JSON.parse(raw) as TrackInfo;
                if (track?.id) onDropTrackToPlaylist(pl.id, track);
              } catch {}
            }
          }}
          class="group w-full flex items-center {isCollapsed ? 'justify-center p-1.5' : 'justify-between gap-3 px-2 py-2'} rounded-xl transition-[background-color,color,transform,opacity,width,height] {dragOverPlaylistId === pl.id ? 'ring-1 ring-white/60 bg-white/[0.12] text-white' : isActive ? 'bg-white/[0.09] text-white' : 'text-muted-fg hover:text-white hover:bg-white/[0.05]'}"
          title="{pl.name} • {pl.tracks?.length || 0} songs"
        >
          <div class="flex items-center {isCollapsed ? 'justify-center' : 'gap-3 min-w-0 flex-1'}">
            <div class="w-9 h-9 rounded-md overflow-hidden shrink-0 ring-1 ring-inset ring-white/[0.08] flex items-center justify-center bg-dock transition-transform">
              {#if pl.tracks && pl.tracks.length >= 4}
                <div class="grid grid-cols-2 grid-rows-2 w-full h-full">
                  {#each pl.tracks.slice(0, 4) as pt}
                    <img src={getHighResCoverUrl(pt.thumbnail_url)} alt="" loading="lazy" decoding="async" class="w-full h-full object-cover" />
                  {/each}
                </div>
              {:else if coverThumb}
                <img src={getHighResCoverUrl(coverThumb)} alt="" loading="lazy" decoding="async" class="w-full h-full object-cover" />
              {:else if pl.id === 'favs'}
                <div class="w-full h-full bg-white/[0.12] flex items-center justify-center text-white">
                  <Icon name="heart" size={16} filled={true} />
                </div>
              {:else}
                <Icon name="music" size={16} class="text-muted-fg/80 group-hover:text-white transition-colors" />
              {/if}
            </div>
            {#if !isCollapsed}
              <div class="min-w-0 flex-1 text-left">
                <div class="truncate text-[13.5px] leading-snug {isActive ? 'text-white font-semibold' : 'text-white/85 group-hover:text-white font-medium'}">{pl.name}</div>
                <div class="truncate text-[11.5px] text-muted-fg">Playlist • {pl.tracks?.length || 0} songs</div>
              </div>
            {/if}
          </div>
          {#if !isCollapsed && isActive}
            <span class="w-1.5 h-1.5 rounded-full shrink-0 mr-1" style="background-color: var(--accent-primary, #2dd4bf);"></span>
          {/if}
        </button>
      {/each}
    {:else if !isCollapsed}
      <div class="px-3 py-4 text-center">
        <p class="text-xs text-muted-fg/80">No playlists yet</p>
        {#if onOpenCreatePlaylist}
          <button
            type="button"
            onclick={onOpenCreatePlaylist}
            class="mt-1.5 text-xs font-medium text-white hover:underline"
          >
            + New Playlist
          </button>
        {/if}
      </div>
    {/if}
  </div>

  <!-- BOTTOM SETTINGS ANCHOR (Aeri-inspired quiet utility footer) -->
  {#if onOpenSettings}
    <div class="shrink-0 px-2.5 py-2.5 border-t border-white/[0.06]">
      <button
        type="button"
        onclick={onOpenSettings}
        title="Settings"
        class="w-full flex items-center {isCollapsed ? 'justify-center px-0' : 'gap-3 px-3'} py-2 rounded-xl text-[13.5px] font-medium text-white/70 hover:text-white hover:bg-white/[0.06] transition-colors cursor-pointer"
      >
        <Icon name="settings" size={18} class="shrink-0" />
        {#if !isCollapsed}<span>Settings</span>{/if}
      </button>
    </div>
  {/if}
</aside>
