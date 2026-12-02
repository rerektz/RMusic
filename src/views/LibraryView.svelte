<script lang="ts">
  import Icon from '../components/Icon.svelte';
  import ConfirmDialog from '../components/ConfirmDialog.svelte';
  import TrackRow from '../components/TrackRow.svelte';
  import { getHighResCoverUrl } from '../utils/audioInfo';
import { shuffleFisherYates } from '../utils/shuffle';
import type { TrackInfo, DownloadedTrackInfo, ScannedAudioTrack } from '../types';
  import type { Playlist, SavedAlbum, SavedArtist } from '../library';

  type SubTab = 'all' | 'playlists' | 'songs' | 'albums' | 'artists' | 'downloads' | 'local_music';

  let confirmDeletePlaylist = $state(false);

  interface ActiveDownload {
    video_id: string;
    title?: string;
    progress_percent: number;
    speed_kbps: number;
  }

  interface Props {
    librarySubTab: SubTab;
    viewingLocalPlaylist: Playlist | null;
    localPlaylists: Playlist[];
    favoriteTracks: TrackInfo[];
    savedAlbums: SavedAlbum[];
    savedArtists: SavedArtist[];
    downloadedTracks: DownloadedTrackInfo[];
    activeDownloads: ActiveDownload[];
    currentTrack: TrackInfo | null;
    isPlaying: boolean;
    shuffleMode: string;
    visibleTrackLimit?: number;
    isYtLoggedIn?: boolean;
    onOpenImport?: () => void;
    onOpenYtSync?: () => void;
    onSetLibrarySubTab: (tab: SubTab) => void;
    onSelectLocalPlaylist: (pl: Playlist | null) => void;
    onOpenCreatePlaylist: () => void;
    onDeletePlaylist: (id: string) => void;
    onSelectTrack: (idx: number, list: TrackInfo[]) => void;
    onTrackMenu: (track: TrackInfo, e: MouseEvent, inPlaylistId?: string) => void;
    onCycleShuffleMode: () => void;
    onTriggerDownload: (track: TrackInfo) => void;
    onSyncYtPlaylist: (pl: Playlist) => void;
    onNavigateToSearch: () => void;
    onNavigateToArtist: (artist: string, artistId?: string | null) => void;
    onNavigateToCollection: (collectionId: string) => void;
    onToggleLikeTrack: (track: TrackInfo, e: MouseEvent) => void;
    onRefreshDownloads: () => void;
    onOpenDownloadFolder: () => void;
    onPlayDownloadedTrack: (dt: DownloadedTrackInfo) => void;
    onRetryDownload?: (download: any) => void;
    onOpenHistory?: () => void;
    onRenamePlaylist?: (id: string, newName: string) => void;
    onReorderPlaylistTrack?: (playlistId: string, fromIdx: number, toIdx: number) => void;
    scannedLocalTracks?: ScannedAudioTrack[];
    isScanningLocal?: boolean;
    selectedScanFolder?: string | null;
    audioPermDenied?: boolean;
    onScanLocalMusic?: (customDir?: string) => void;
    onPlayLocalTrack?: (track: ScannedAudioTrack) => void;
    onPickScanFolder?: () => void;
    onClearScanFolder?: () => void;
    onOpenPermissionSettings?: () => void;
    onOpenDeviceSync?: () => void;
    onTogglePlay?: () => void;
  }

  let {
    librarySubTab,
    viewingLocalPlaylist,
    localPlaylists,
    favoriteTracks,
    savedAlbums,
    savedArtists,
    downloadedTracks,
    activeDownloads,
    currentTrack,
    isPlaying,
    shuffleMode,
    visibleTrackLimit = 60,
    isYtLoggedIn = false,
    onOpenImport,
    onOpenYtSync,
    onSetLibrarySubTab,
    onSelectLocalPlaylist,
    onOpenCreatePlaylist,
    onDeletePlaylist,
    onSelectTrack,
    onTrackMenu,
    onCycleShuffleMode,
    onTriggerDownload,
    onSyncYtPlaylist,
    onNavigateToSearch,
    onNavigateToArtist,
    onNavigateToCollection,
    onToggleLikeTrack,
    onRefreshDownloads,
    onOpenDownloadFolder,
    onPlayDownloadedTrack,
    onRetryDownload,
    onOpenHistory,
    onRenamePlaylist,
    scannedLocalTracks = [],
    isScanningLocal = false,
    selectedScanFolder = null,
    audioPermDenied = false,
    onScanLocalMusic,
    onPlayLocalTrack,
    onPickScanFolder,
    onClearScanFolder,
    onOpenPermissionSettings,
    onOpenDeviceSync,
    onTogglePlay,
    onReorderPlaylistTrack
  }: Props = $props();

  const userPlaylists = $derived(localPlaylists.filter(p => p.id !== 'favs'));
  let draggedPlaylistIdx = $state<number | null>(null);
  let dragOverPlaylistIdx = $state<number | null>(null);

  let isEditingPlaylistName = $state(false);
  let editPlaylistNameInput = $state('');
  let playlistSearchQuery = $state('');
  let localSearchQuery = $state('');
  let playlistSortMode = $state<'default' | 'title' | 'artist' | 'duration'>('default');
  const canReorderPlaylist = $derived(
    !!viewingLocalPlaylist &&
      playlistSortMode === 'default' &&
      !playlistSearchQuery.trim() &&
      viewingLocalPlaylist.id !== 'favs' &&
      !viewingLocalPlaylist.id.startsWith('daily-mix') &&
      !!onReorderPlaylistTrack
  );

  let filteredLocalTracks = $derived.by(() => {
    const q = localSearchQuery.trim().toLowerCase();
    if (!q) return scannedLocalTracks;
    return scannedLocalTracks.filter(
      (t) => t.title.toLowerCase().includes(q) || t.artist.toLowerCase().includes(q) || t.format.toLowerCase().includes(q)
    );
  });

  function filterAndSort(list: TrackInfo[], query: string, sort: 'default' | 'title' | 'artist' | 'duration'): TrackInfo[] {
    let res = list;
    const q = query.trim().toLowerCase();
    if (q) {
      res = res.filter(t => t.title.toLowerCase().includes(q) || t.artist.toLowerCase().includes(q) || (t.album && t.album.toLowerCase().includes(q)));
    }
    if (sort === 'title') {
      return [...res].sort((a, b) => a.title.localeCompare(b.title));
    } else if (sort === 'artist') {
      return [...res].sort((a, b) => a.artist.localeCompare(b.artist));
    } else if (sort === 'duration') {
      return [...res].sort((a, b) => (b.duration_secs || 0) - (a.duration_secs || 0));
    }
    return res;
  }
</script>

<div class="space-y-4 sm:space-y-5 pb-4 select-none">
  <!-- 1. ROOT VIEW -->
  {#if !viewingLocalPlaylist && librarySubTab === 'all'}
    <!-- TOP HEADER (Desktop only — mobile uses AppHeader) -->
    <div class="hidden md:flex items-center justify-between">
      <h1 class="text-[28px] leading-tight font-bold text-white tracking-tight">Library</h1>
      <div class="flex items-center gap-1.5 sm:gap-2">
        {#if onOpenDeviceSync}
          <button
            type="button"
            onclick={onOpenDeviceSync}
            class="h-8 w-8 sm:h-9 sm:w-9 rounded-full bg-white/[0.08] hover:bg-white/[0.14] flex items-center justify-center text-zinc-200 hover:text-white transition-all active:scale-95"
            title="Sync Devices"
          >
            <Icon name="refresh-cw" size={16} />
          </button>
        {/if}
        {#if onOpenHistory}
          <button
            type="button"
            onclick={onOpenHistory}
            class="h-8 w-8 sm:h-9 sm:w-9 rounded-full bg-white/[0.08] hover:bg-white/[0.14] flex items-center justify-center text-zinc-200 hover:text-white transition-all active:scale-95"
            title="Play History"
          >
            <Icon name="history" size={16} />
          </button>
        {/if}
        {#if onOpenYtSync}
          <button
            type="button"
            onclick={onOpenYtSync}
            class="h-8 w-8 sm:h-9 sm:w-9 rounded-full bg-white/[0.08] hover:bg-white/[0.14] flex items-center justify-center text-zinc-200 hover:text-white transition-all active:scale-95"
            title="YouTube Music Account"
          >
            <Icon name="user" size={16} />
          </button>
        {/if}
      </div>
    </div>

    <!-- BITCHORD FRAMELESS HAIRLINE ROWS: DOWNLOADS, LOCAL MUSIC, FAVORITES -->
    <div class="divide-y divide-white/[0.08] border-b border-white/[0.08]">
      <!-- Row 1: Downloads -->
      <button
        type="button"
        onclick={() => { onSetLibrarySubTab('downloads'); onRefreshDownloads(); }}
        class="w-full py-3.5 px-1 flex items-center justify-between text-left hover:bg-white/[0.04] active:bg-white/[0.06] transition-colors"
      >
        <div class="flex items-center gap-3.5 min-w-0">
          <Icon name="download" size={20} class="text-white shrink-0" />
          <div class="min-w-0">
            <h4 class="text-sm sm:text-base font-semibold text-white">Downloads</h4>
          </div>
        </div>
        <div class="flex items-center gap-2 text-zinc-500 shrink-0">
          <span class="text-xs font-mono tabular-nums text-zinc-400">{downloadedTracks.length}</span>
          <Icon name="chevron-right" size={16} class="text-zinc-500" />
        </div>
      </button>

      <!-- Row 2: Local Music -->
      <button
        type="button"
        onclick={() => { onSetLibrarySubTab('local_music'); if (!scannedLocalTracks.length) onScanLocalMusic?.(); }}
        class="w-full py-3.5 px-1 flex items-center justify-between text-left hover:bg-white/[0.04] active:bg-white/[0.06] transition-colors"
      >
        <div class="flex items-center gap-3.5 min-w-0">
          <Icon name="music" size={20} class="text-white shrink-0" />
          <div class="min-w-0">
            <h4 class="text-sm sm:text-base font-semibold text-white">Local Music</h4>
          </div>
        </div>
        <div class="flex items-center gap-2 text-zinc-500 shrink-0">
          <span class="text-xs font-mono tabular-nums text-zinc-400">{scannedLocalTracks.length}</span>
          <Icon name="chevron-right" size={16} class="text-zinc-500" />
        </div>
      </button>

      <!-- Row 3: Favorites -->
      <button
        type="button"
        onclick={() => onSetLibrarySubTab('songs')}
        class="w-full py-3.5 px-1 flex items-center justify-between text-left hover:bg-white/[0.04] active:bg-white/[0.06] transition-colors"
      >
        <div class="flex items-center gap-3.5 min-w-0">
          <Icon name="heart" size={20} class="text-white shrink-0" />
          <div class="min-w-0">
            <h4 class="text-sm sm:text-base font-semibold text-white">Favorites</h4>
          </div>
        </div>
        <div class="flex items-center gap-2 text-zinc-500 shrink-0">
          <span class="text-xs font-mono tabular-nums text-zinc-400">{favoriteTracks.length}</span>
          <Icon name="chevron-right" size={16} class="text-zinc-500" />
        </div>
      </button>
    </div>

    <!-- SECTION PLAYLISTS: BITCHORD MATTE SQUARE CARDS WITH LABELS BELOW -->
    <section class="space-y-3 pt-2">
      <div class="flex items-center justify-between">
        <h3 class="text-lg sm:text-xl font-bold text-white tracking-tight">Playlists</h3>
        <span class="text-xs font-mono tabular-nums text-zinc-500">{userPlaylists.length}</span>
      </div>

      <div class="grid grid-cols-2 sm:grid-cols-[repeat(auto-fill,minmax(156px,1fr))] gap-4">
        <!-- Card 1: + New playlist -->
        <button
          type="button"
          onclick={onOpenCreatePlaylist}
          class="flex flex-col text-left group active:scale-[0.98] transition-transform"
        >
          <div class="aspect-square w-full rounded-2xl bg-[#1a1a1c] hover:bg-[#232326] flex items-center justify-center text-white ring-1 ring-inset ring-white/[0.06] transition-colors">
            <Icon name="plus" size={32} />
          </div>
          <span class="mt-2 text-[13px] font-semibold text-white truncate max-w-full">New playlist</span>
          <span class="text-[11px] text-zinc-400 mt-0.5 truncate max-w-full">Custom collection</span>
        </button>

        <!-- Card 2: Import Spotify -->
        <button
          type="button"
          onclick={() => onOpenImport?.()}
          class="flex flex-col text-left group active:scale-[0.98] transition-transform"
        >
          <div class="aspect-square w-full rounded-2xl bg-[#1a1a1c] hover:bg-[#232326] flex items-center justify-center text-white ring-1 ring-inset ring-white/[0.06] transition-colors">
            <Icon name="spotify" size={32} class="text-white" />
          </div>
          <span class="mt-2 text-[13px] font-semibold text-white truncate max-w-full">Import Spotify</span>
          <span class="text-[11px] text-zinc-400 mt-0.5 truncate max-w-full">From a playlist link</span>
        </button>

        <!-- User Saved Playlists (Frameless Mosaic Covers) -->
        {#each userPlaylists as pl}
          <div
            role="button"
            tabindex="0"
            onclick={() => onSelectLocalPlaylist(pl)}
            onkeydown={(e) => (e.key === 'Enter' || e.key === ' ') && onSelectLocalPlaylist(pl)}
            class="group flex flex-col cursor-pointer active:scale-[0.98] transition-transform select-none"
          >
            <div class="aspect-square w-full rounded-2xl overflow-hidden bg-[#1a1a1c] shadow-[0_8px_24px_rgba(0,0,0,0.45)] ring-1 ring-inset ring-white/[0.08] relative">
              {#if pl.tracks && pl.tracks.length >= 4}
                <div class="grid grid-cols-2 grid-rows-2 w-full h-full">
                  {#each pl.tracks.slice(0, 4) as pt}
                    <img src={getHighResCoverUrl(pt.thumbnail_url, 'thumb')} alt="" loading="lazy" decoding="async" class="w-full h-full object-cover" />
                  {/each}
                </div>
              {:else if pl.tracks && pl.tracks.length > 0}
                <img src={getHighResCoverUrl(pl.tracks[0].thumbnail_url, 'card')} alt="" loading="lazy" decoding="async" class="w-full h-full object-cover group-hover:scale-[1.03] transition-transform duration-300" />
              {:else}
                <div class="w-full h-full flex items-center justify-center text-zinc-600">
                  <Icon name="library" size={26} />
                </div>
              {/if}
            </div>
            <h4 class="mt-2 text-[13px] font-semibold text-white truncate">{pl.name}</h4>
            <p class="text-[11px] text-zinc-400 mt-0.5">{pl.tracks?.length || 0} songs</p>
          </div>
        {/each}
      </div>
    </section>

    <!-- CLOUD ACCOUNT SIGN-IN SECTION (Compact Single-Row Card) -->
    {#if !isYtLoggedIn}
      <div class="flex flex-wrap items-center justify-between gap-3 rounded-2xl bg-[#141416] ring-1 ring-inset ring-white/[0.07] px-4 py-3">
        <p class="text-xs text-zinc-400 leading-relaxed min-w-0">
          Masuk akun RMusic Cloud untuk menyinkronkan favorit, playlist, dan riwayat antara PC &amp; HP.
        </p>
        <div class="flex items-center gap-2 shrink-0">
          <button
            type="button"
            onclick={() => onOpenYtSync?.()}
            class="inline-flex items-center gap-1.5 rounded-full bg-white hover:bg-zinc-200 px-4 py-2 text-xs font-semibold text-black active:scale-95 transition-all cursor-pointer"
          >
            Masuk
          </button>
          {#if onOpenDeviceSync}
            <button
              type="button"
              onclick={onOpenDeviceSync}
              class="inline-flex items-center gap-1.5 rounded-full bg-white/[0.08] hover:bg-white/[0.14] ring-1 ring-inset ring-white/[0.08] px-3.5 py-2 text-xs font-semibold text-white active:scale-95 transition-all cursor-pointer"
            >
              <Icon name="refresh-cw" size={13} class="text-white" />
              <span>Sync</span>
            </button>
          {/if}
        </div>
      </div>
    {/if}

  <!-- 2. SUB-VIEW: DOWNLOADS -->
  {:else if librarySubTab === 'downloads'}
    <div class="space-y-4">
      <div class="flex items-center justify-between">
        <button
          type="button"
          onclick={() => onSetLibrarySubTab('all')}
          class="flex items-center gap-2 text-xs sm:text-sm font-semibold text-white/80 hover:text-white transition-all active:scale-95"
        >
          <Icon name="chevron-left" size={16} />
          <span>Back to Library</span>
        </button>
        {#if onOpenDownloadFolder}
          <button
            type="button"
            onclick={onOpenDownloadFolder}
            class="text-xs text-zinc-400 hover:text-white"
          >
            Open Folder
          </button>
        {/if}
      </div>

      <div class="flex items-center justify-between pt-2">
        <h3 class="text-2xl font-bold text-white tracking-tight">Downloads</h3>
        <span class="text-xs font-mono tabular-nums text-zinc-400">{downloadedTracks.length} saved tracks</span>
      </div>

      {#if downloadedTracks.length === 0}
        <div class="flex flex-col items-center justify-center py-16 text-center space-y-3">
          <div class="w-12 h-12 rounded-2xl bg-[#141416] border border-white/[0.08] flex items-center justify-center text-zinc-400">
            <Icon name="download" size={22} />
          </div>
          <div class="space-y-1">
            <h4 class="text-sm sm:text-base font-bold text-white">No Downloaded Tracks</h4>
            <p class="text-xs text-zinc-400 max-w-xs">Tap the download button on any track to listen offline anytime.</p>
          </div>
          <button
            type="button"
            onclick={onNavigateToSearch}
            class="mt-1 px-5 py-2 rounded-full bg-white text-black text-xs font-semibold hover:bg-zinc-200 transition-transform active:scale-95 cursor-pointer"
          >
            Explore Music
          </button>
        </div>
      {:else}
        <div class="space-y-1">
          {#each downloadedTracks as dt, idx (dt.video_id + '_' + idx)}
            {@const trackObj: TrackInfo = {
              id: dt.video_id,
              title: dt.title,
              artist: dt.artist,
              album: dt.album,
              duration_secs: dt.duration_secs ?? 0,
              thumbnail_url: dt.cover_data_url || (dt.video_id ? `https://i.ytimg.com/vi/${dt.video_id}/mqdefault.jpg` : '')
            }}
            <TrackRow
              track={trackObj}
              index={idx}
              isCurrent={currentTrack?.id === dt.video_id}
              {isPlaying}
              isDownloaded={true}
              isLiked={favoriteTracks.some(f => f.id === dt.video_id)}
              onPlay={() => onPlayDownloadedTrack(dt)}
              onMenu={(e) => onTrackMenu(trackObj, e)}
              onArtistClick={() => onNavigateToArtist(dt.artist)}
              onToggleLike={(e) => onToggleLikeTrack(trackObj, e)}
            />
          {/each}
        </div>
      {/if}
    </div>

  <!-- 2B. SUB-VIEW: LOCAL MUSIC SCANNER (FLAC / LOSSLESS) -->
  {:else if librarySubTab === 'local_music'}
    <div class="space-y-4">
      <div class="flex items-center justify-between">
        <button
          type="button"
          onclick={() => onSetLibrarySubTab('all')}
          class="inline-flex items-center gap-1.5 text-xs sm:text-sm font-semibold text-white/80 hover:text-white transition-transform active:scale-95 whitespace-nowrap"
        >
          <Icon name="chevron-left" size={16} />
          <span>Back to Library</span>
        </button>
        <span class="text-xs font-mono text-zinc-400 shrink-0">{filteredLocalTracks.length} tracks</span>
      </div>

      <div class="space-y-1">
        <div class="flex flex-wrap items-center gap-2">
          <h3 class="text-xl sm:text-2xl font-bold text-white tracking-tight">Local Music</h3>
          <span class="text-[10px] bg-white/[0.1] text-zinc-200 px-2 py-0.5 rounded-full font-mono font-semibold">
            FLAC &amp; AUDIO
          </span>
        </div>
        <p class="text-xs text-zinc-400">Play audio files directly from your device storage offline</p>
      </div>

      <div class="grid grid-cols-2 sm:flex sm:items-center gap-2">
        {#if onPickScanFolder}
          <button
            type="button"
            onclick={onPickScanFolder}
            class="h-9 sm:h-10 px-3.5 sm:px-4 rounded-xl bg-white/[0.07] hover:bg-white/[0.12] border border-white/10 text-white text-xs sm:text-sm font-semibold flex items-center justify-center gap-1.5 sm:gap-2 transition-transform active:scale-95 whitespace-nowrap"
          >
            <Icon name="folder" size={16} class="text-zinc-300 shrink-0" />
            <span>Choose Folder</span>
          </button>
        {/if}
        <button
          type="button"
          onclick={() => onScanLocalMusic?.(selectedScanFolder || undefined)}
          disabled={isScanningLocal}
          class="{onPickScanFolder ? '' : 'col-span-2'} h-9 sm:h-10 px-3.5 sm:px-5 rounded-xl bg-white hover:bg-zinc-200 text-black text-xs sm:text-sm font-bold flex items-center justify-center gap-1.5 sm:gap-2 shadow-md transition-transform active:scale-95 disabled:opacity-50 whitespace-nowrap"
        >
          {#if isScanningLocal}
            <div class="w-3.5 h-3.5 border-2 border-black border-t-transparent rounded-full animate-spin shrink-0"></div>
            <span>Scanning...</span>
          {:else}
            <Icon name="refresh-cw" size={16} class="shrink-0" />
            <span>Scan Music</span>
          {/if}
        </button>
      </div>

      {#if selectedScanFolder}
        <div class="flex items-center justify-between gap-2 px-3 py-2 rounded-xl bg-[#141416] border border-white/[0.1] text-xs">
          <div class="flex items-center gap-2 min-w-0 text-zinc-200">
            <Icon name="folder" size={16} class="text-zinc-300 shrink-0" />
            <span class="truncate font-mono">{selectedScanFolder}</span>
          </div>
          {#if onClearScanFolder}
            <button
              type="button"
              onclick={onClearScanFolder}
              class="px-2 py-0.5 rounded-lg bg-white/10 text-[11px] font-semibold text-white hover:bg-white/20 shrink-0"
            >
              All
            </button>
          {/if}
        </div>
      {/if}

      {#if audioPermDenied}
        <div class="flex flex-col sm:flex-row sm:items-center justify-between gap-3 p-3.5 rounded-2xl bg-rose-500/10 border border-rose-500/30 text-xs">
          <span class="text-rose-200 leading-relaxed">Music &amp; Audio permission denied. Enable permission in Settings to access local files.</span>
          {#if onOpenPermissionSettings}
            <button
              type="button"
              onclick={onOpenPermissionSettings}
              class="px-3.5 py-2 rounded-xl bg-white text-black font-bold text-xs whitespace-nowrap active:scale-95 transition-transform shrink-0 w-fit"
            >
              Open Permission Settings
            </button>
          {/if}
        </div>
      {/if}

      <!-- Search Local Tracks -->
      {#if scannedLocalTracks.length > 5}
        <div class="relative">
          <input
            type="text"
            bind:value={localSearchQuery}
            placeholder="Search local tracks by title or format..."
            class="w-full h-10 px-3.5 pl-9 rounded-xl bg-white/[0.05] border border-white/10 text-white text-xs placeholder-zinc-500 focus:outline-none focus:border-white/30"
          />
          <div class="absolute left-3 top-1/2 -translate-y-1/2 text-zinc-400">
            <Icon name="search" size={16} />
          </div>
        </div>
      {/if}

      {#if scannedLocalTracks.length === 0}
        <div class="flex flex-col items-center justify-center py-14 text-center space-y-3">
          <div class="w-12 h-12 rounded-2xl bg-[#141416] border border-white/[0.08] flex items-center justify-center text-zinc-400">
            <Icon name="music" size={22} />
          </div>
          <div class="space-y-1">
            <h4 class="text-sm sm:text-base font-bold text-white">No Local Tracks Scanned</h4>
            <p class="text-xs text-zinc-400 max-w-sm leading-relaxed">
              Tap <strong>Scan Music</strong> to detect audio files (FLAC, MP3, WAV, M4A, OGG) or pick a folder.
            </p>
          </div>
          <button
            type="button"
            onclick={() => onScanLocalMusic?.(selectedScanFolder || undefined)}
            disabled={isScanningLocal}
            class="mt-1 px-5 py-2 rounded-full bg-white text-black font-semibold text-xs hover:bg-zinc-200 transition-transform active:scale-95 disabled:opacity-50 cursor-pointer"
          >
            {isScanningLocal ? 'Scanning...' : 'Scan Now'}
          </button>
        </div>
      {:else}
        <div class="space-y-1">
          {#each filteredLocalTracks as track, idx (track.file_path + '_' + idx)}
            <div
              class="group flex items-center justify-between p-2.5 sm:p-3 rounded-xl hover:bg-white/[0.04] transition-all border border-transparent hover:border-white/5"
            >
              <button
                type="button"
                onclick={() => onPlayLocalTrack?.(track)}
                class="flex items-center gap-3 min-w-0 flex-1 text-left"
              >
                <div class="w-9 h-9 sm:w-10 sm:h-10 rounded-lg bg-zinc-800 flex items-center justify-center text-white shrink-0 group-hover:bg-white group-hover:text-black transition-colors shadow-sm">
                  <Icon name="play" size={16} filled={true} />
                </div>
                <div class="min-w-0 flex-1">
                  <div class="text-xs sm:text-sm font-bold text-white truncate flex items-center gap-2">
                    {track.title}
                    <span class="text-[9px] font-mono font-semibold px-1.5 py-0.5 rounded {track.format === 'FLAC' ? 'bg-white/[0.16] text-white' : 'bg-white/10 text-zinc-300'}">
                      {track.format}
                    </span>
                  </div>
                  <div class="text-[11px] text-zinc-400 truncate mt-0.5 flex items-center gap-2">
                    <span>{track.artist}</span>
                    <span>•</span>
                    <span class="font-mono">{(track.file_size_bytes / 1024 / 1024).toFixed(1)} MB</span>
                  </div>
                </div>
              </button>
            </div>
          {/each}
        </div>
      {/if}
    </div>

  <!-- 3. SUB-VIEW: FAVORITE SONGS -->
  {:else if librarySubTab === 'songs'}
    <div class="space-y-4">
      <div class="flex items-center justify-between">
        <button
          type="button"
          onclick={() => onSetLibrarySubTab('all')}
          class="flex items-center gap-2 text-xs sm:text-sm font-semibold text-white/80 hover:text-white transition-all active:scale-95"
        >
          <Icon name="chevron-left" size={16} />
          <span>Back to Library</span>
        </button>
      </div>

      <div class="flex items-center justify-between pt-2">
        <h3 class="text-2xl font-bold text-white tracking-tight">Liked Songs</h3>
        <span class="text-xs font-mono tabular-nums text-zinc-400">{favoriteTracks.length} songs</span>
      </div>

      {#if favoriteTracks.length === 0}
        <div class="flex flex-col items-center justify-center py-16 text-center space-y-3">
          <div class="w-12 h-12 rounded-2xl bg-[#141416] border border-white/[0.08] flex items-center justify-center text-zinc-400">
            <Icon name="heart" size={22} />
          </div>
          <div class="space-y-1">
            <h4 class="text-base font-bold text-white">No Liked Songs Yet</h4>
            <p class="text-xs text-zinc-400 max-w-xs">Tap the heart icon on any track you love to save it here.</p>
          </div>
          <button
            type="button"
            onclick={onNavigateToSearch}
            class="mt-1 px-5 py-2 rounded-full bg-white text-black text-xs font-semibold hover:bg-zinc-200 transition-transform active:scale-95 cursor-pointer"
          >
            Explore Music
          </button>
        </div>
      {:else}
        <div class="space-y-1">
          {#each favoriteTracks as t, idx (t.id + '_' + idx)}
            <TrackRow
              track={t}
              index={idx}
              isCurrent={currentTrack?.id === t.id}
              {isPlaying}
              isDownloaded={downloadedTracks.some(d => d.video_id === t.id)}
              isLiked={true}
              onPlay={() => onSelectTrack(idx, favoriteTracks)}
              onMenu={(e) => onTrackMenu(t, e)}
              onArtistClick={() => onNavigateToArtist(t.artist)}
              onToggleLike={(e) => onToggleLikeTrack(t, e)}
            />
          {/each}
        </div>
      {/if}
    </div>

  <!-- 4. SUB-VIEW: PLAYLIST DETAIL -->
  {:else if viewingLocalPlaylist}
    {@const allPlaylistDownloaded = viewingLocalPlaylist.tracks.length > 0 && viewingLocalPlaylist.tracks.every(t => downloadedTracks.some(d => d.video_id === t.id))}
    <div class="space-y-5">
      <div class="flex items-center justify-between gap-2">
        <button
          type="button"
          onclick={() => onSelectLocalPlaylist(null)}
          class="inline-flex items-center gap-1.5 text-xs sm:text-sm font-semibold text-white/80 hover:text-white transition-transform active:scale-95 whitespace-nowrap"
        >
          <Icon name="chevron-left" size={16} />
          <span>Back to Library</span>
        </button>
        <button
          type="button"
          onclick={() => {
            confirmDeletePlaylist = true;
          }}
          class="px-3 py-1 rounded-full bg-rose-500/10 border border-rose-500/20 text-xs font-semibold text-rose-400 hover:bg-rose-500/20 active:scale-95 transition-all whitespace-nowrap shrink-0"
        >
          Delete Playlist
        </button>
      </div>

      <!-- Playlist Hero (Horizontal on Desktop, Centered on Mobile) -->
      <div class="flex flex-col sm:flex-row items-center sm:items-end text-center sm:text-left gap-5 sm:gap-7 pb-2 pt-0.5">
        <div class="relative w-40 h-40 sm:w-48 sm:h-48 rounded-2xl overflow-hidden shadow-[0_24px_60px_rgba(0,0,0,0.65)] bg-neutral-900 ring-1 ring-inset ring-white/[0.1] shrink-0">
          {#if viewingLocalPlaylist.tracks.length >= 4}
            <div class="grid grid-cols-2 grid-rows-2 w-full h-full">
              {#each viewingLocalPlaylist.tracks.slice(0, 4) as mt}
                <img src={getHighResCoverUrl(mt.thumbnail_url, 'thumb')} alt="" class="w-full h-full object-cover" />
              {/each}
            </div>
          {:else if viewingLocalPlaylist.tracks.length > 0}
            <img src={getHighResCoverUrl(viewingLocalPlaylist.tracks[0].thumbnail_url, 'card')} alt="" class="w-full h-full object-cover" />
          {:else}
            <div class="w-full h-full flex items-center justify-center bg-zinc-900 text-zinc-600">
              <Icon name="library" size={42} />
            </div>
          {/if}
        </div>

        <div class="flex-1 min-w-0 space-y-2">
          <span class="text-[11px] uppercase font-semibold text-[#86868B] tracking-[0.14em]">Playlist</span>
          {#if isEditingPlaylistName}
            <div class="flex items-center justify-center sm:justify-start gap-2 max-w-sm">
              <input
                type="text"
                bind:value={editPlaylistNameInput}
                onkeydown={(e) => {
                  if (e.key === 'Enter') {
                    const val = editPlaylistNameInput.trim();
                    if (val) {
                      onRenamePlaylist?.(viewingLocalPlaylist!.id, val);
                      viewingLocalPlaylist!.name = val;
                    }
                    isEditingPlaylistName = false;
                  } else if (e.key === 'Escape') {
                    isEditingPlaylistName = false;
                  }
                }}
                class="rounded-xl bg-white/10 border border-white/20 px-3 py-1.5 text-sm font-bold text-white outline-none focus:border-white/40"
              />
              <button
                type="button"
                onclick={() => {
                  const val = editPlaylistNameInput.trim();
                  if (val) {
                    onRenamePlaylist?.(viewingLocalPlaylist!.id, val);
                    viewingLocalPlaylist!.name = val;
                  }
                  isEditingPlaylistName = false;
                }}
                class="px-3.5 py-1.5 rounded-xl bg-white text-black text-xs font-semibold hover:bg-zinc-200 transition-all"
              >
                Save
              </button>
            </div>
          {:else}
            <div class="flex items-center justify-center sm:justify-start gap-2 group">
              <h2 class="text-2xl sm:text-3xl font-bold text-[#F5F5F7] tracking-tight line-clamp-2">
                {viewingLocalPlaylist.name}
              </h2>
              {#if viewingLocalPlaylist.id !== 'favs'}
                <button
                  type="button"
                  onclick={() => {
                    editPlaylistNameInput = viewingLocalPlaylist!.name;
                    isEditingPlaylistName = true;
                  }}
                  class="w-7 h-7 rounded-lg hover:bg-white/10 flex items-center justify-center text-zinc-400 hover:text-white transition-all text-xs shrink-0"
                  title="Rename Playlist"
                >
                  <Icon name="edit" size={16} />
                </button>
              {/if}
            </div>
          {/if}
          <div class="flex items-center justify-center sm:justify-start gap-2 text-xs text-[#86868B] font-medium tabular-nums">
            <span class="text-[#F5F5F7] font-semibold">Custom Playlist</span>
            <span>•</span>
            <span>{viewingLocalPlaylist.tracks.length} tracks</span>
          </div>

          {#if viewingLocalPlaylist.tracks.length > 0}
            <!-- ACTION BAR -->
            <div class="pt-2 flex flex-wrap items-center justify-center sm:justify-start gap-2.5">
              <!-- 1. PLAY PILL BUTTON -->
              <button
                type="button"
                onclick={() => {
                  if (isPlaying && viewingLocalPlaylist.tracks.some(t => t.id === currentTrack?.id)) {
                    onTogglePlay ? onTogglePlay() : onSelectTrack(0, viewingLocalPlaylist!.tracks);
                  } else {
                    onSelectTrack(0, viewingLocalPlaylist!.tracks);
                  }
                }}
                class="h-10 px-6 rounded-full bg-white hover:bg-zinc-200 hover:scale-105 active:scale-95 shadow-xl flex items-center justify-center gap-2 text-black text-sm font-semibold transition-transform shrink-0"
                title="Play All"
              >
                {#if isPlaying && viewingLocalPlaylist.tracks.some(t => t.id === currentTrack?.id)}
                  <Icon name="pause" size={16} />
                  <span>Pause</span>
                {:else}
                  <Icon name="play" size={16} filled={true} />
                  <span>Play</span>
                {/if}
              </button>

              <!-- 2. SHUFFLE BUTTON -->
              {#if viewingLocalPlaylist.tracks.length > 1}
                <button
                  type="button"
                  onclick={() => {
                    const shuffled = shuffleFisherYates(viewingLocalPlaylist!.tracks);
                    onSelectTrack(0, shuffled);
                  }}
                  class="h-10 px-5 rounded-full bg-white/[0.08] hover:bg-white/[0.14] ring-1 ring-inset ring-white/[0.08] flex items-center justify-center gap-2 text-white text-sm font-semibold active:scale-95 transition-all shrink-0"
                  title="Shuffle"
                >
                  <Icon name="shuffle" size={15} />
                  <span>Shuffle</span>
                </button>
              {/if}

              <!-- 3. DOWNLOAD PLAYLIST BUTTON -->
              <button
                type="button"
                onclick={() => {
                  if (viewingLocalPlaylist) {
                    for (const tr of viewingLocalPlaylist.tracks) {
                      if (!downloadedTracks.some(d => d.video_id === tr.id)) {
                        onTriggerDownload(tr);
                      }
                    }
                  }
                }}
                class="h-10 w-10 rounded-full flex items-center justify-center active:scale-90 transition-all shrink-0 {allPlaylistDownloaded ? 'text-white bg-white/[0.16]' : 'bg-white/[0.07] text-zinc-300 hover:text-white hover:bg-white/12'}"
                title={allPlaylistDownloaded ? 'All tracks downloaded' : 'Download playlist'}
              >
                <Icon name="download" size={16} downloadState={allPlaylistDownloaded ? 'downloaded' : 'idle'} />
              </button>

              <!-- 4. MORE / RENAME OPTIONS -->
              {#if viewingLocalPlaylist.id !== 'favs'}
                <button
                  type="button"
                  onclick={() => {
                    editPlaylistNameInput = viewingLocalPlaylist!.name;
                    isEditingPlaylistName = true;
                  }}
                  class="h-10 w-10 rounded-full bg-white/[0.06] flex items-center justify-center text-zinc-300 hover:text-white hover:bg-white/12 active:scale-90 transition-all shrink-0"
                  title="Rename Playlist"
                >
                  <Icon name="edit" size={16} />
                </button>
              {/if}
            </div>
          {/if}
        </div>
      </div>

      {#if viewingLocalPlaylist.tracks.length > 3}
        <div class="flex items-center justify-between gap-2 pb-1">
          <div class="relative flex-1 min-w-0 sm:max-w-xs">
            <Icon name="search" size={16} class="absolute left-3 top-1/2 -translate-y-1/2 text-zinc-400 pointer-events-none" />
            <input
              type="text"
              bind:value={playlistSearchQuery}
              placeholder="Filter tracks..."
              class="w-full h-9 rounded-xl bg-white/[0.06] border border-white/10 focus:border-white/30 pl-8 pr-7 text-xs text-white placeholder-zinc-400 outline-none transition-all"
            />
            {#if playlistSearchQuery}
              <button
                type="button"
                onclick={() => (playlistSearchQuery = '')}
                class="absolute right-2.5 top-1/2 -translate-y-1/2 text-xs text-zinc-400 hover:text-white"
              >
                ✕
              </button>
            {/if}
          </div>
          <div class="flex items-center gap-1.5 shrink-0">
            <span class="hidden sm:inline text-[11px] text-zinc-400">Sort:</span>
            <select
              bind:value={playlistSortMode}
              class="h-9 rounded-xl bg-white/[0.06] border border-white/10 px-2.5 text-xs font-semibold text-white outline-none cursor-pointer max-w-[130px]"
            >
              <option value="default" class="bg-zinc-900">Default Order</option>
              <option value="title" class="bg-zinc-900">Title (A-Z)</option>
              <option value="artist" class="bg-zinc-900">Artist (A-Z)</option>
              <option value="duration" class="bg-zinc-900">Duration</option>
            </select>
          </div>
        </div>
      {/if}

      <!-- Tracks List -->
      {#if viewingLocalPlaylist.tracks.length === 0}
        <div class="flex flex-col items-center justify-center py-14 text-center space-y-3 rounded-2xl bg-white/[0.02] ring-1 ring-inset ring-white/[0.05]">
          <div class="w-11 h-11 rounded-2xl bg-[#141416] border border-white/[0.08] flex items-center justify-center text-zinc-400">
            <Icon name="music" size={20} />
          </div>
          <div class="space-y-1">
            <h4 class="text-sm font-bold text-white">Playlist is Empty</h4>
            <p class="text-xs text-zinc-400 max-w-xs">Add tracks from search, home, or the three-dot menu on any song.</p>
          </div>
          <button
            type="button"
            onclick={onNavigateToSearch}
            class="mt-1 px-4 py-1.5 rounded-full bg-white text-black text-xs font-semibold hover:bg-zinc-200 transition-transform active:scale-95 cursor-pointer"
          >
            Find Songs
          </button>
        </div>
      {:else}
        <div class="hidden sm:flex items-center gap-3 px-3 pb-1.5 mb-1 border-b border-white/[0.06] text-[10px] font-semibold uppercase tracking-[0.12em] text-zinc-500 select-none">
          <span class="w-7 text-center shrink-0">#</span>
          <span class="flex-1 min-w-0">Title</span>
          <span class="w-16 text-right pr-2 shrink-0">Duration</span>
        </div>
        <div class="space-y-1" role="list">
          {#each filterAndSort(viewingLocalPlaylist.tracks, playlistSearchQuery, playlistSortMode) as t, idx (t.id + '_' + idx)}
            <div
              role="listitem"
              draggable={canReorderPlaylist}
              ondragstart={() => {
                if (canReorderPlaylist) draggedPlaylistIdx = idx;
              }}
              ondragover={(e) => {
                if (!canReorderPlaylist || draggedPlaylistIdx === null) return;
                e.preventDefault();
                dragOverPlaylistIdx = idx;
              }}
              ondragleave={() => {
                if (dragOverPlaylistIdx === idx) dragOverPlaylistIdx = null;
              }}
              ondrop={(e) => {
                if (!canReorderPlaylist || draggedPlaylistIdx === null || !viewingLocalPlaylist) return;
                e.preventDefault();
                if (draggedPlaylistIdx !== idx) {
                  onReorderPlaylistTrack?.(viewingLocalPlaylist.id, draggedPlaylistIdx, idx);
                }
                draggedPlaylistIdx = null;
                dragOverPlaylistIdx = null;
              }}
              ondragend={() => {
                draggedPlaylistIdx = null;
                dragOverPlaylistIdx = null;
              }}
              class="rounded-xl transition-all {canReorderPlaylist ? 'cursor-grab active:cursor-grabbing' : ''} {dragOverPlaylistIdx === idx && draggedPlaylistIdx !== idx ? 'ring-1 ring-[var(--accent-primary,#fff)]/60 bg-white/[0.04]' : ''}"
            >
              <TrackRow
                track={t}
                index={idx}
                isCurrent={currentTrack?.id === t.id}
                {isPlaying}
                isDownloaded={downloadedTracks.some(d => d.video_id === t.id)}
                isLiked={favoriteTracks.some(f => f.id === t.id)}
                onPlay={() => onSelectTrack(idx, filterAndSort(viewingLocalPlaylist!.tracks, playlistSearchQuery, playlistSortMode))}
                onMenu={(e) => onTrackMenu(t, e, viewingLocalPlaylist!.id)}
                onArtistClick={() => onNavigateToArtist(t.artist)}
                onToggleLike={(e) => onToggleLikeTrack(t, e)}
              />
            </div>
          {/each}
        </div>
      {/if}
    </div>

  <!-- 5. SUB-VIEW: SAVED ALBUMS -->
  {:else if librarySubTab === 'albums'}
    <div class="space-y-4">
      <div class="flex items-center justify-between">
        <button
          type="button"
          onclick={() => onSetLibrarySubTab('all')}
          class="flex items-center gap-2 text-xs sm:text-sm font-semibold text-white/80 hover:text-white transition-all active:scale-95"
        >
          <Icon name="chevron-left" size={16} />
          <span>Back to Library</span>
        </button>
      </div>
      <div class="flex items-center justify-between pt-2">
        <h3 class="text-2xl font-bold text-white tracking-tight">Saved Albums</h3>
        <span class="text-xs font-mono tabular-nums text-zinc-400">{savedAlbums.length} albums</span>
      </div>
      <div class="grid grid-cols-2 sm:grid-cols-[repeat(auto-fill,minmax(156px,1fr))] gap-3.5 sm:gap-4">
        {#each savedAlbums as alb (alb.id)}
          <button
            type="button"
            onclick={() => onNavigateToCollection(alb.id)}
            class="group flex flex-col text-left cursor-pointer active:scale-[0.98] transition-transform"
          >
            <div class="aspect-square w-full rounded-xl overflow-hidden bg-neutral-900 shadow-[0_8px_24px_rgba(0,0,0,0.4)] ring-1 ring-inset ring-white/[0.08] relative">
              <img src={getHighResCoverUrl(alb.cover_url, 'card')} alt="" loading="lazy" decoding="async" class="w-full h-full object-cover group-hover:scale-[1.03] transition-transform duration-300" />
            </div>
            <h4 class="mt-2 text-xs sm:text-[13px] font-semibold text-white truncate">{alb.name}</h4>
            <p class="text-[11px] text-zinc-400 truncate mt-0.5">{alb.artist}</p>
          </button>
        {/each}
      </div>
    </div>

  <!-- 6. SUB-VIEW: SAVED ARTISTS -->
  {:else if librarySubTab === 'artists'}
    <div class="space-y-4">
      <div class="flex items-center justify-between">
        <button
          type="button"
          onclick={() => onSetLibrarySubTab('all')}
          class="flex items-center gap-2 text-xs sm:text-sm font-semibold text-white/80 hover:text-white transition-all active:scale-95"
        >
          <Icon name="chevron-left" size={16} />
          <span>Back to Library</span>
        </button>
      </div>
      <div class="flex items-center justify-between pt-2">
        <h3 class="text-2xl font-bold text-white tracking-tight">Favorite Artists</h3>
        <span class="text-xs font-mono tabular-nums text-zinc-400">{savedArtists.length} artists</span>
      </div>
      <div class="grid grid-cols-2 sm:grid-cols-[repeat(auto-fill,minmax(145px,1fr))] gap-4">
        {#each savedArtists as art (art.id)}
          <button
            type="button"
            onclick={() => onNavigateToArtist(art.name, art.id)}
            class="group flex flex-col items-center text-center cursor-pointer active:scale-[0.98] transition-transform"
          >
            <div class="w-24 h-24 sm:w-28 sm:h-28 rounded-full overflow-hidden bg-neutral-900 shadow-[0_8px_24px_rgba(0,0,0,0.4)] ring-1 ring-inset ring-white/[0.1]">
              {#if art.avatar_url}
                <img src={getHighResCoverUrl(art.avatar_url, 'card')} alt="" loading="lazy" decoding="async" class="w-full h-full object-cover group-hover:scale-105 transition-transform duration-300" />
              {:else}
                <div class="w-full h-full flex items-center justify-center text-zinc-500">
                  <Icon name="user" size={32} />
                </div>
              {/if}
            </div>
            <h4 class="mt-2.5 text-xs sm:text-[13px] font-semibold text-white truncate w-full">{art.name}</h4>
            <p class="text-[11px] text-zinc-400 mt-0.5">Artist</p>
          </button>
        {/each}
      </div>
    </div>

  <!-- FALLBACK -->
  {:else}
    <div class="space-y-4">
      <button
        type="button"
        onclick={() => onSetLibrarySubTab('all')}
        class="flex items-center gap-2 text-xs sm:text-sm font-semibold text-white/80 hover:text-white transition-all active:scale-95"
      >
        <Icon name="chevron-left" size={16} />
        <span>Back to Library</span>
      </button>
    </div>
  {/if}

  <ConfirmDialog
    open={confirmDeletePlaylist}
    title="Delete Playlist"
    message={`Delete playlist "${viewingLocalPlaylist?.name ?? ''}"? This action cannot be undone.`}
    confirmLabel="Delete"
    onCancel={() => (confirmDeletePlaylist = false)}
    onConfirm={() => {
      confirmDeletePlaylist = false;
      if (!viewingLocalPlaylist) return;
      onDeletePlaylist(viewingLocalPlaylist.id);
      onSelectLocalPlaylist(null);
    }}
  />
</div>
