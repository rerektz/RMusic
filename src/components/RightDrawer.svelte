<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import Icon from './Icon.svelte';
  import LyricsView from './LyricsView.svelte';
  import { getHighResCoverUrl } from '../utils/audioInfo';
  import { library } from '../library';
  import type { TrackInfo, LyricLine } from '../types';
  import {
    isTranslationEnabled,
    setTranslationEnabled,
    subscribeTranslation,
    toggleTranslation,
    getTranslationLang,
    setTranslationLang,
    subscribeTranslationLang,
    hasCjkOrKana,
    getOrFetchTranslation,
    getOrFetchRomanization,
    isRomanizeEnabled,
    toggleRomanize,
    getLyricsOffset,
    adjustLyricsOffset,
    subscribeLyricsOffset,
    type TranslationLang
  } from '../lib/lyricsTranslate';

  interface Props {
    showLyricsPanel: boolean;
    rightDrawerTab: 'now_playing' | 'lyrics' | 'queue' | 'history';
    lyricsLines: LyricLine[];
    lyricsSynced: boolean;
    positionSecs: number;
    lyricPos?: number;
    lyricsFooter: string;
    lyricsLoading: boolean;
    realRecentlyPlayed: TrackInfo[];
    currentTrack: TrackInfo | null;
    tracks: TrackInfo[];
    queueIndex: number;
    isLiked?: boolean;
    onToggleLike?: () => void;
    onAddToPlaylist?: (track: TrackInfo) => void;
    onSetTab: (tab: 'now_playing' | 'lyrics' | 'queue' | 'history') => void;
    onClose: () => void;
    onSeek: (secs: number) => void;
    onPlaySingle: (track: TrackInfo, list: TrackInfo[]) => void;
    onTrackMenu: (track: TrackInfo, e: MouseEvent) => void;
    onPlayNext: (track: TrackInfo) => void;
    onNavigateToArtist: (artist: string, artistId?: string | null) => void;
    onStartRadio: (track: TrackInfo, e: MouseEvent) => void;
    onClearQueue: () => void;
    onSelectTrack: (idx: number) => void;
    onMoveQueueTrack: (from: number, to: number) => void;
    onRemoveQueueTrack: (idx: number) => void;
  }

  let {
    showLyricsPanel,
    rightDrawerTab,
    lyricsLines,
    lyricsSynced,
    positionSecs,
    lyricPos = positionSecs,
    lyricsFooter,
    lyricsLoading,
    realRecentlyPlayed,
    currentTrack,
    tracks,
    queueIndex,
    isLiked = false,
    onToggleLike,
    onAddToPlaylist,
    onSetTab,
    onClose,
    onSeek,
    onPlaySingle,
    onTrackMenu,
    onPlayNext,
    onNavigateToArtist,
    onStartRadio,
    onClearQueue,
    onSelectTrack,
    onMoveQueueTrack,
    onRemoveQueueTrack
  }: Props = $props();

  let artistInfo = $state<{
    id: string;
    name: string;
    header_image_url: string;
    subscriber_count: string;
    description: string;
  } | null>(null);

  // Fetch or cache artist details only when the drawer is visible
  $effect(() => {
    if (showLyricsPanel && currentTrack?.artist) {
      const artistName = currentTrack.artist;
      if (typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window) {
        invoke<any>('get_artist_details', { artistIdOrName: currentTrack.artist_id || artistName })
          .then((res) => {
            if (res) {
              artistInfo = {
                id: res.id || artistName,
                name: res.name || artistName,
                header_image_url: res.header_image_url || currentTrack?.thumbnail_url || '',
                subscriber_count: res.subscriber_count || 'Verified Artist',
                description: res.description || ''
              };
            }
          })
          .catch(() => {
            artistInfo = {
              id: currentTrack?.artist_id || artistName,
              name: artistName,
              header_image_url: currentTrack?.thumbnail_url || '',
              subscriber_count: 'Verified Artist',
              description: ''
            };
          });
      } else {
        artistInfo = {
          id: currentTrack?.artist_id || artistName,
          name: artistName,
          header_image_url: currentTrack?.thumbnail_url || '',
          subscriber_count: 'Verified Artist',
          description: ''
        };
      }
    } else {
      artistInfo = null;
    }
  });

  let isArtistFollowed = $derived(
    artistInfo ? library.isArtistSaved(artistInfo.id) : (currentTrack ? library.isArtistSaved(currentTrack.artist) : false)
  );

  function handleToggleFollowArtist() {
    if (!currentTrack) return;
    const aId = artistInfo?.id || currentTrack.artist_id || currentTrack.artist;
    const aName = artistInfo?.name || currentTrack.artist;
    const aAvatar = artistInfo?.header_image_url || currentTrack.thumbnail_url;
    const aSubs = typeof artistInfo?.subscriber_count === 'number' ? artistInfo.subscriber_count : null;
    library.toggleSaveArtist({
      id: aId,
      name: aName,
      avatar_url: aAvatar,
      subscriber_count: aSubs
    });
  }

  let showTranslation = $state(isTranslationEnabled());
  let translationLang = $state<TranslationLang>(getTranslationLang());
  let isTranslating = $state(false);
  let currentTranslations = $state<string[]>([]);
  let romanizeOn = $state(isRomanizeEnabled());
  let romanLines = $state<string[]>([]);
  let lyricsOffset = $state(0);

  let isCjkLyrics = $derived(hasCjkOrKana(lyricsLines));
  let effectiveLang = $derived<TranslationLang>(isCjkLyrics ? translationLang : 'id');

  function selectTranslationLang(lang: TranslationLang) {
    if (showTranslation && effectiveLang === lang) {
      setTranslationEnabled(false);
      return;
    }
    setTranslationLang(lang);
    setTranslationEnabled(true);
  }

  $effect(() => {
    const id = currentTrack?.id;
    lyricsOffset = getLyricsOffset(id);
    return subscribeLyricsOffset((updatedId, off) => {
      if (updatedId === currentTrack?.id) lyricsOffset = off;
    });
  });

  function adjustOffset(delta: number) {
    if (currentTrack?.id) lyricsOffset = adjustLyricsOffset(currentTrack.id, delta);
  }

  $effect(() => {
    return subscribeTranslation((val) => {
      showTranslation = val;
    });
  });

  $effect(() => {
    return subscribeTranslationLang((lang) => {
      translationLang = lang;
    });
  });

  $effect(() => {
    const trackId = currentTrack?.id;
    const lang = effectiveLang;
    if (!showTranslation || !trackId || !lyricsLines || lyricsLines.length === 0) {
      isTranslating = false;
      if (!trackId || !lyricsLines || lyricsLines.length === 0) currentTranslations = [];
      return;
    }
    isTranslating = true;
    getOrFetchTranslation(trackId, lyricsLines, lang)
      .then((res) => {
        if (currentTrack?.id === trackId && effectiveLang === lang) {
          currentTranslations = res;
        }
      })
      .finally(() => {
        if (currentTrack?.id === trackId) isTranslating = false;
      });
  });

  $effect(() => {
    const trackId = currentTrack?.id;
    if (!romanizeOn || !isCjkLyrics || !trackId || lyricsLines.length === 0) {
      romanLines = [];
      return;
    }
    getOrFetchRomanization(trackId, lyricsLines)
      .then((res) => {
        if (currentTrack?.id === trackId) romanLines = res;
      })
      .catch(() => {
        if (currentTrack?.id === trackId) romanLines = [];
      });
  });

  let dragQueueIdx = $state<number | null>(null);
  let dragOverQueueIdx = $state<number | null>(null);
</script>

{#if showLyricsPanel}
  <aside class="fixed inset-0 z-50 md:static md:z-10 md:w-[300px] lg:w-[340px] xl:w-[370px] md:border-l md:border-white/[0.08] bg-[#08080A] md:bg-abyss/60 md:backdrop-blur-2xl p-3.5 sm:p-4 flex flex-col shrink-0 overflow-hidden transition-[background-color,color,transform,opacity,width,height] duration-300 animate-drawer-slide-in">
    <div class="flex items-center justify-between gap-2 pb-3 border-b border-white/[0.06]">
      <!-- Segmented Control: Lyrics | Up Next -->
      <div class="grid grid-cols-2 flex-1 min-w-0 rounded-lg bg-white/[0.06] p-0.5 gap-0.5">
        <button
          type="button"
          onclick={() => onSetTab('lyrics')}
          class="min-w-0 truncate px-2 py-1.5 rounded-md text-xs font-semibold transition-colors {rightDrawerTab === 'lyrics' || rightDrawerTab === 'now_playing' ? 'bg-white/[0.14] text-white' : 'text-white/55 hover:text-white'}"
        >
          Lyrics
        </button>
        <button
          type="button"
          onclick={() => onSetTab('queue')}
          class="min-w-0 truncate px-2 py-1.5 rounded-md text-xs font-semibold transition-colors {rightDrawerTab === 'queue' || rightDrawerTab === 'history' ? 'bg-white/[0.14] text-white' : 'text-white/55 hover:text-white'}"
        >
          Up Next
        </button>
      </div>

      <button
        type="button"
        onclick={onClose}
        class="h-7 w-7 shrink-0 flex items-center justify-center rounded-lg text-white/45 hover:text-white hover:bg-white/10 transition-colors"
        title="Close"
      >
        <Icon name="x" size={14} />
      </button>
    </div>

    <div class="flex-1 overflow-hidden pt-3">
      <!-- TAB 1: LIVE SYNCED LYRICS -->
      {#if rightDrawerTab === 'lyrics' || rightDrawerTab === 'now_playing'}
        <div class="flex h-full flex-col overflow-hidden">
          <div class="flex items-center justify-between px-2 pb-2 mb-1 border-b border-white/[0.06] shrink-0">
            <span class="text-[11px] font-semibold text-white/55 uppercase tracking-wider">
              Lyrics
            </span>
            <div class="flex items-center gap-1.5">
              {#if isCjkLyrics}
                <div class="flex items-center rounded-full bg-white/[0.06] p-0.5 border border-white/10">
                  <button
                    type="button"
                    onclick={() => selectTranslationLang('id')}
                    class="px-2 py-0.5 rounded-full text-[11px] font-semibold transition-[background-color,color,transform,opacity,width,height] cursor-pointer {showTranslation && effectiveLang === 'id' ? 'bg-white text-black shadow-sm' : 'text-white/70 hover:text-white'}"
                    title="Translate to Indonesian"
                  >
                    {isTranslating && showTranslation && effectiveLang === 'id' ? '...' : 'ID'}
                  </button>
                  <button
                    type="button"
                    onclick={() => selectTranslationLang('en')}
                    class="px-2 py-0.5 rounded-full text-[11px] font-semibold transition-[background-color,color,transform,opacity,width,height] cursor-pointer {showTranslation && effectiveLang === 'en' ? 'bg-white text-black shadow-sm' : 'text-white/70 hover:text-white'}"
                    title="Translate to English"
                  >
                    {isTranslating && showTranslation && effectiveLang === 'en' ? '...' : 'EN'}
                  </button>
                  <button
                    type="button"
                    onclick={() => {
                      romanizeOn = toggleRomanize();
                      if (!romanizeOn) romanLines = [];
                    }}
                    class="px-2 py-0.5 rounded-full text-[11px] font-semibold transition-[background-color,color,transform,opacity,width,height] cursor-pointer {romanizeOn ? 'bg-white text-black shadow-sm' : 'text-white/70 hover:text-white'}"
                    title="Romanize (Latin)"
                  >
                    ROM
                  </button>
                </div>
              {:else}
                <button
                  type="button"
                  onclick={() => {
                    setTranslationLang('id');
                    toggleTranslation();
                  }}
                  class="px-2.5 py-0.5 rounded-full text-[11px] font-semibold transition-[background-color,color,transform,opacity,width,height] cursor-pointer {showTranslation ? 'bg-white text-black shadow-sm' : 'bg-white/[0.06] text-white/70 border border-white/10 hover:text-white hover:bg-white/10'}"
                  title="Indonesian Translation"
                >
                  {isTranslating && showTranslation ? '...' : 'ID'}
                </button>
              {/if}
            </div>
          </div>
          <div class="flex-1 min-h-0 overflow-hidden">
            <LyricsView
              lines={lyricsLines}
              synced={lyricsSynced}
              positionSecs={lyricPos}
              {lyricsOffset}
              footer={lyricsFooter}
              loading={lyricsLoading}
              {onSeek}
              onAdjustOffset={adjustOffset}
              translations={currentTranslations}
              {showTranslation}
              romanizations={romanLines}
            />
          </div>
        </div>

      <!-- TAB 2: UP NEXT QUEUE & HISTORY -->
      {:else}
        <div class="flex h-full flex-col overflow-hidden">
          <div class="flex items-center gap-1.5 pb-2.5 shrink-0">
            <button
              type="button"
              onclick={() => onSetTab('queue')}
              class="px-2.5 py-1 rounded-full text-[11px] font-semibold transition-colors {rightDrawerTab === 'queue' ? 'bg-white text-abyss' : 'bg-white/[0.06] text-muted-fg hover:text-white'}"
            >
              Up Next
            </button>
            <button
              type="button"
              onclick={() => onSetTab('history')}
              class="px-2.5 py-1 rounded-full text-[11px] font-semibold tabular-nums transition-colors {rightDrawerTab === 'history' ? 'bg-white text-abyss' : 'bg-white/[0.06] text-muted-fg hover:text-white'}"
            >
              History ({realRecentlyPlayed.length})
            </button>
          </div>

          {#if rightDrawerTab === 'history'}
            <div class="flex-1 overflow-y-auto no-scrollbar space-y-1 pr-1">
              {#if realRecentlyPlayed.length === 0}
                <div class="py-16 text-center text-xs text-white/40">
                  No recently played tracks.
                </div>
              {:else}
                {#each realRecentlyPlayed as rt}
                  <div
                    role="button"
                    tabindex="0"
                    onclick={() => onPlaySingle(rt, realRecentlyPlayed)}
                    oncontextmenu={(e) => onTrackMenu(rt, e)}
                    onkeydown={(e) => e.key === 'Enter' && onPlaySingle(rt, realRecentlyPlayed)}
                    class="group flex items-center justify-between p-2 rounded-xl hover:bg-white/[0.06] transition-[background-color,color,transform,opacity,width,height] cursor-pointer"
                  >
                    <div class="flex items-center gap-2.5 min-w-0 flex-1 mr-2">
                      <div class="relative h-8 w-8 rounded-lg overflow-hidden bg-neutral-900 shrink-0 shadow-inner">
                        {#if rt.thumbnail_url}
                          <img src={rt.thumbnail_url} alt="" loading="lazy" decoding="async" class="h-full w-full object-cover" />
                        {/if}
                      </div>
                      <div class="min-w-0 flex-1">
                        <div class="truncate text-xs font-semibold text-white">{rt.title}</div>
                        <div class="truncate text-[11px] text-white/50">{rt.artist}</div>
                      </div>
                    </div>
                    <button
                      type="button"
                      onclick={(e) => { e.stopPropagation(); onPlayNext(rt); }}
                      class="px-2 py-1 rounded-lg bg-white/5 hover:bg-white/15 text-[11px] font-semibold text-white/75 opacity-0 group-hover:opacity-100 transition-opacity"
                      title="Play Next"
                    >
                      + Next
                    </button>
                  </div>
                {/each}
              {/if}
            </div>
          {:else}
            <div class="flex-1 overflow-y-auto no-scrollbar space-y-4 pr-1">
              {#if currentTrack}
                <div class="p-3 rounded-xl bg-panel ring-1 ring-inset ring-white/[0.08] space-y-2.5">
                  <span class="text-[11px] font-bold uppercase tracking-wider text-muted-fg block">Now Playing</span>
                  <div class="flex items-center gap-3">
                    <div class="relative h-11 w-11 rounded-lg overflow-hidden bg-neutral-900 shrink-0 shadow-inner">
                      {#if currentTrack.thumbnail_url}
                        <img
                          src={currentTrack.thumbnail_url}
                          alt=""
                          onerror={(e) => { (e.currentTarget as HTMLElement).style.display = 'none'; }}
                          class="h-full w-full object-cover"
                        />
                      {/if}
                      <div class="absolute inset-0 bg-neutral-900 flex items-center justify-center text-muted-fg/60 -z-10">
                        <Icon name="music" size={16} />
                      </div>
                    </div>
                    <div class="min-w-0 flex-1">
                      <div class="truncate text-xs font-bold text-white">{currentTrack.title}</div>
                      <button
                        type="button"
                        onclick={() => onNavigateToArtist(currentTrack!.artist, currentTrack!.artist_id)}
                        class="truncate text-[11px] text-white/60 hover:text-white hover:underline block text-left w-full"
                      >
                        {currentTrack.artist}
                      </button>
                    </div>
                  </div>
                </div>
                <div class="flex items-center gap-1.5 pt-1 border-t border-white/[0.06]">
                  <button
                    type="button"
                    onclick={() => onNavigateToArtist(currentTrack!.artist, currentTrack!.artist_id)}
                    class="flex-1 py-1 px-2 rounded-lg bg-white/5 hover:bg-white/10 text-[11px] font-semibold text-white/75 hover:text-white text-center transition-colors"
                  >
                    Artist Profile
                  </button>
                  <button
                    type="button"
                    onclick={(e) => onStartRadio(currentTrack!, e)}
                    class="flex-1 py-1 px-2 rounded-lg bg-white/5 hover:bg-white/10 text-[11px] font-semibold text-white/75 hover:text-white text-center transition-colors"
                  >
                    Song Radio (∞)
                  </button>
                </div>
              {/if}
            </div>
          {/if}

          <div>
            <div class="flex items-center justify-between mb-2">
              <span class="text-[11px] font-bold uppercase tracking-wider text-white/40">Up Next ({Math.max(0, tracks.length - queueIndex - 1)})</span>
              {#if tracks.length > 1}
                <button
                  type="button"
                  onclick={onClearQueue}
                  class="text-[11px] font-semibold text-white/50 hover:text-white transition-colors"
                >
                  Clear
                </button>
              {/if}
            </div>

            {#if tracks.length <= queueIndex + 1}
              <div class="py-12 text-center text-xs text-white/40">
                Queue is empty. Play any song to load recommended Radio tracks.
              </div>
            {:else}
              <div class="space-y-1">
                {#each tracks.slice(queueIndex + 1) as t, offset (t.id + '_' + offset)}
                  {@const actualIdx = queueIndex + 1 + offset}
                  <div
                    role="button"
                    tabindex="0"
                    draggable="true"
                    ondragstart={(e) => {
                      dragQueueIdx = actualIdx;
                      if (e.dataTransfer) {
                        e.dataTransfer.effectAllowed = 'move';
                        e.dataTransfer.setData('text/plain', String(actualIdx));
                      }
                    }}
                    ondragover={(e) => {
                      if (dragQueueIdx !== null && dragQueueIdx !== actualIdx) {
                        e.preventDefault();
                        if (e.dataTransfer) e.dataTransfer.dropEffect = 'move';
                        dragOverQueueIdx = actualIdx;
                      }
                    }}
                    ondragleave={() => {
                      if (dragOverQueueIdx === actualIdx) dragOverQueueIdx = null;
                    }}
                    ondrop={(e) => {
                      e.preventDefault();
                      if (dragQueueIdx !== null && dragQueueIdx !== actualIdx) {
                        onMoveQueueTrack(dragQueueIdx, actualIdx);
                      }
                      dragQueueIdx = null;
                      dragOverQueueIdx = null;
                    }}
                    ondragend={() => {
                      dragQueueIdx = null;
                      dragOverQueueIdx = null;
                    }}
                    onclick={() => onSelectTrack(actualIdx)}
                    oncontextmenu={(e) => onTrackMenu(t, e)}
                    onkeydown={(e) => e.key === 'Enter' && onSelectTrack(actualIdx)}
                    class="group flex items-center justify-between p-2 rounded-xl transition-[background-color,color,transform,opacity,width,height] cursor-pointer {dragOverQueueIdx === actualIdx ? 'ring-1 ring-white/50 bg-white/[0.12]' : 'hover:bg-white/[0.06]'}"
                  >
                    <div class="flex items-center gap-2.5 min-w-0 flex-1 mr-2">
                      <span class="w-4 text-[11px] text-muted-fg/80 font-mono shrink-0 text-center">{offset + 1}</span>
                      <div class="relative h-8 w-8 rounded-lg overflow-hidden bg-neutral-900 shrink-0 shadow-inner">
                        {#if t.thumbnail_url}
                          <img
                            src={t.thumbnail_url}
                            alt=""
                            onerror={(e) => { (e.currentTarget as HTMLElement).style.display = 'none'; }}
                            class="h-full w-full object-cover"
                          />
                        {/if}
                        <div class="absolute inset-0 bg-neutral-900 flex items-center justify-center text-muted-fg/60 -z-10">
                          <Icon name="music" size={16} />
                        </div>
                      </div>
                      <div class="min-w-0 flex-1">
                        <div class="truncate text-xs font-semibold text-white">{t.title}</div>
                        <div class="truncate text-[11px] text-white/50">{t.artist}</div>
                      </div>
                    </div>
                    <div class="flex items-center gap-0.5 opacity-0 group-hover:opacity-100 transition-opacity shrink-0">
                      {#if offset > 0}
                        <button
                          type="button"
                          onclick={(e) => { e.stopPropagation(); onMoveQueueTrack(actualIdx, actualIdx - 1); }}
                          class="p-1 text-white/40 hover:text-white"
                          title="Move up"
                        >
                          ↑
                        </button>
                      {/if}
                      {#if actualIdx + 1 < tracks.length}
                        <button
                          type="button"
                          onclick={(e) => { e.stopPropagation(); onMoveQueueTrack(actualIdx, actualIdx + 1); }}
                          class="p-1 text-white/40 hover:text-white"
                          title="Move down"
                        >
                          ↓
                        </button>
                      {/if}
                      <button
                        type="button"
                        onclick={(e) => { e.stopPropagation(); onRemoveQueueTrack(actualIdx); }}
                        class="p-1 text-muted-fg hover:text-red-400"
                        title="Remove"
                      >
                        <svg class="h-3.5 w-3.5" fill="none" stroke="currentColor" stroke-width="2" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" d="M6 18L18 6M6 6l12 12"/></svg>
                      </button>
                    </div>
                  </div>
                {/each}
              </div>
            {/if}
          </div>
        </div>
      {/if}
    </div>
  </aside>
{/if}
