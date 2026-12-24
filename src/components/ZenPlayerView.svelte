<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import type { TrackInfo, TrackLyrics, ResolvedStream } from '../types';
  import Icon from './Icon.svelte';
  import CoverArt from './CoverArt.svelte';
  import { getTrackAudioInfo } from '../utils/audioInfo';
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
    subscribeLyricsOffset,
    findActiveLyricIndex,
    type TranslationLang
  } from '../lib/lyricsTranslate';

  interface Props {
    currentTrack: TrackInfo;
    currentStream?: ResolvedStream | null;
    isPlaying: boolean;
    isBuffering: boolean;
    positionSecs: number;
    lyricPos?: number;
    durationSecs: number;
    isLiked: boolean;
    isShuffled: boolean;
    repeatMode: 'off' | 'all' | 'one';
    lyrics: TrackLyrics | null;
    volume?: number;
    onTogglePlay: () => void;
    onPrev: () => void;
    onNext: () => void;
    onSeek: (seconds: number) => void;
    onToggleLike: () => void;
    onToggleShuffle: () => void;
    onCycleRepeat: () => void;
    onVolumeChange?: (e: Event) => void;
    onOpenAudioFx?: () => void;
    onOpenStats?: () => void;
    onClose: () => void;
  }

  let {
    currentTrack,
    currentStream = null,
    isPlaying,
    isBuffering,
    positionSecs,
    lyricPos = positionSecs,
    durationSecs,
    isLiked,
    isShuffled,
    repeatMode,
    lyrics,
    volume = 0.8,
    onTogglePlay,
    onPrev,
    onNext,
    onSeek,
    onToggleLike,
    onToggleShuffle,
    onCycleRepeat,
    onVolumeChange,
    onOpenAudioFx,
    onOpenStats,
    onClose
  }: Props = $props();

  let audioInfo = $derived(getTrackAudioInfo(currentTrack, currentStream));
  let showControls = $state(true);
  let hideTimer: any = null;
  let isDraggingScrubber = $state(false);
  let dragSeekValue = $state(0);
  let lyricsContainerEl = $state<HTMLElement | null>(null);
  let userScrollingLyrics = $state(false);
  let userScrollTimeout: any = null;
  let lyricsOffset = $state(0);
  let showTranslation = $state(isTranslationEnabled());
  let translationLang = $state<TranslationLang>(getTranslationLang());
  let isTranslating = $state(false);
  let zenTranslations = $state<string[]>([]);
  let romanizeOn = $state(isRomanizeEnabled());
  let romanLines = $state<string[]>([]);

  let hasLyricsContent = $derived(
    Boolean((lyrics?.lines && lyrics.lines.length > 0) || lyrics?.plain_lyrics)
  );
  let isCjkLyrics = $derived(
    hasCjkOrKana(lyrics?.lines || (lyrics?.plain_lyrics ? lyrics.plain_lyrics.split('\n') : []))
  );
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
    if (!showTranslation || !trackId) {
      isTranslating = false;
      return;
    }
    if (lyrics?.lines && lyrics.lines.length > 0) {
      isTranslating = true;
      getOrFetchTranslation(trackId, lyrics.lines, lang)
        .then((res) => {
          if (currentTrack?.id === trackId && effectiveLang === lang) {
            zenTranslations = res;
          }
        })
        .finally(() => {
          if (currentTrack?.id === trackId) isTranslating = false;
        });
    } else if (lyrics?.plain_lyrics) {
      const plainLines = lyrics.plain_lyrics.split('\n');
      isTranslating = true;
      getOrFetchTranslation(trackId, plainLines, lang)
        .then((res) => {
          if (currentTrack?.id === trackId && effectiveLang === lang) {
            zenTranslations = res;
          }
        })
        .finally(() => {
          if (currentTrack?.id === trackId) isTranslating = false;
        });
    } else {
      isTranslating = false;
      zenTranslations = [];
    }
  });

  $effect(() => {
    const trackId = currentTrack?.id;
    const lines = lyrics?.lines && lyrics.lines.length > 0
      ? lyrics.lines
      : lyrics?.plain_lyrics
        ? lyrics.plain_lyrics.split('\n')
        : [];
    if (!romanizeOn || !isCjkLyrics || !trackId || lines.length === 0) {
      romanLines = [];
      return;
    }
    getOrFetchRomanization(trackId, lines)
      .then((res) => {
        if (currentTrack?.id === trackId) romanLines = res;
      })
      .catch(() => {
        if (currentTrack?.id === trackId) romanLines = [];
      });
  });

  type ZenScale = 'compact' | 'normal' | 'large';
  let zenScale = $state<ZenScale>(
    (typeof localStorage !== 'undefined' && (localStorage.getItem('rmusic_zen_scale') as ZenScale)) || 'normal'
  );
  let isFocusMode = $state(false);
  let showZenMenu = $state(false);

  function setZenScale(scale: ZenScale) {
    zenScale = scale;
    try {
      localStorage.setItem('rmusic_zen_scale', scale);
    } catch {}
  }

  function cycleScale(direction: 1 | -1) {
    const scales: ZenScale[] = ['compact', 'normal', 'large'];
    const curIdx = scales.indexOf(zenScale);
    const nextIdx = Math.max(0, Math.min(scales.length - 1, curIdx + direction));
    setZenScale(scales[nextIdx]);
  }

  function resetHideTimer() {
    showControls = true;
    clearTimeout(hideTimer);
    hideTimer = setTimeout(() => {
      if (!isDraggingScrubber) {
        showControls = false;
      }
    }, 4000);
  }

  function handleMouseMove() {
    resetHideTimer();
  }

  function handleLyricsUserScroll() {
    userScrollingLyrics = true;
    clearTimeout(userScrollTimeout);
    userScrollTimeout = setTimeout(() => {
      userScrollingLyrics = false;
    }, 4500);
  }

  function formatTime(seconds: number): string {
    if (!seconds || isNaN(seconds) || seconds < 0) return '0:00';
    const m = Math.floor(seconds / 60);
    const s = Math.floor(seconds % 60);
    return `${m}:${s < 10 ? '0' : ''}${s}`;
  }

  // Active lyric index (binary search; position is frame-interpolated)
  let activeLyricIndex = $derived(findActiveLyricIndex(lyrics?.lines || [], lyricPos, lyricsOffset));

  // Auto scroll lyrics with Apple Music centered focal point.
  // Guard per-index: only scroll when the active line actually changes.
  let lastScrolledLyricIndex = -1;
  $effect(() => {
    const idx = activeLyricIndex;
    if (idx >= 0 && lyricsContainerEl && !userScrollingLyrics && idx !== lastScrolledLyricIndex) {
      lastScrolledLyricIndex = idx;
      const activeEl = lyricsContainerEl.children[idx] as HTMLElement;
      activeEl?.scrollIntoView({ behavior: 'auto', block: 'center' });
    }
  });

  // Reset scroll guard when the track changes (new lyric set).
  $effect(() => {
    void lyrics;
    lastScrolledLyricIndex = -1;
  });

  onMount(() => {
    resetHideTimer();
  });

  onDestroy(() => {
    clearTimeout(hideTimer);
    clearTimeout(userScrollTimeout);
  });

  let isClosing = $state(false);
  function requestClose() {
    if (isClosing) return;
    isClosing = true;
    setTimeout(() => onClose(), 230);
  }

  let displayProgress = $derived(
    isDraggingScrubber ? dragSeekValue : positionSecs
  );

  let progressPercent = $derived(
    durationSecs > 0 ? Math.min(100, Math.max(0, (displayProgress / durationSecs) * 100)) : 0
  );
</script>

<svelte:window
  onmousemove={handleMouseMove}
  onkeydown={(e) => {
    if (e.key === 'Escape' || e.key === 'f' || e.key === 'F') {
      requestClose();
    } else if (e.code === 'Space') {
      e.preventDefault();
      onTogglePlay();
    } else if (e.code === 'ArrowLeft') {
      e.preventDefault();
      onSeek(Math.max(0, positionSecs - 5));
    } else if (e.code === 'ArrowRight') {
      e.preventDefault();
      onSeek(Math.min(durationSecs, positionSecs + 5));
    } else if (e.code === 'ArrowUp' && onVolumeChange) {
      e.preventDefault();
      onVolumeChange({ target: { value: Math.min(1, volume + 0.05) } } as any);
    } else if (e.code === 'ArrowDown' && onVolumeChange) {
      e.preventDefault();
      onVolumeChange({ target: { value: Math.max(0, volume - 0.05) } } as any);
    } else if (e.key === '[' || e.key === '-') {
      cycleScale(-1);
    } else if (e.key === ']' || e.key === '=' || e.key === '+') {
      cycleScale(1);
    } else if (e.key === 'l' || e.key === 'L') {
      onToggleLike();
    }
  }}
/>

<!-- RMUSIC FULLSCREEN IMMERSION CONTAINER -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="fixed inset-0 z-[55] flex flex-col bg-black text-white select-none overflow-hidden transition-[transform,opacity,border-radius] duration-[240ms] ease-[cubic-bezier(0.32,0.72,0,1)] {isClosing ? 'opacity-0 translate-y-[36vh] scale-[0.86] rounded-[24px] pointer-events-none' : 'animate-zen-open'}"
  style="transform-origin: 50% calc(100% - 46px);"
  onmousemove={handleMouseMove}
>
  <!-- FULL-BLEED BLURRED ARTWORK ATMOSPHERE (No Fake Color Blobs) -->
  {#if currentTrack?.thumbnail_url}
    {#key currentTrack.id}
      <div
        class="absolute inset-0 bg-cover bg-center filter blur-[64px] scale-125 opacity-30 saturate-150 pointer-events-none animate-backdrop-fade"
        style="background-image: url('{currentTrack.thumbnail_url}'); animation-duration: 500ms;"
      ></div>
    {/key}
  {/if}
  <div class="absolute inset-0 bg-gradient-to-t from-black/92 via-black/68 to-black/80 pointer-events-none"></div>

  <!-- TOP BAR: MINIMAL GLASS CONTROLS (Auto-hides on idle) -->
  <div class="relative z-30 flex items-center justify-between px-6 lg:px-12 pt-6 transition-opacity duration-300 {showControls || showZenMenu ? 'opacity-100' : 'opacity-0 pointer-events-none'}">
    <span class="inst-label select-none">Now Playing</span>

    <div class="flex items-center gap-2 relative">
      {#if hasLyricsContent}
        {#if isCjkLyrics}
          <div class="flex items-center rounded-full bg-white/[0.08] p-0.5 ring-1 ring-white/[0.1]">
            <button
              type="button"
              onclick={() => selectTranslationLang('id')}
              class="px-2.5 py-1 rounded-full text-[11px] font-semibold transition-[background-color,color,transform,opacity,width,height] cursor-pointer {showTranslation && effectiveLang === 'id' ? 'bg-white text-black shadow-sm' : 'text-white/75 hover:text-white'}"
              title="Translate lyrics to Indonesian"
            >
              {isTranslating && showTranslation && effectiveLang === 'id' ? '...' : 'ID'}
            </button>
            <button
              type="button"
              onclick={() => selectTranslationLang('en')}
              class="px-2.5 py-1 rounded-full text-[11px] font-semibold transition-[background-color,color,transform,opacity,width,height] cursor-pointer {showTranslation && effectiveLang === 'en' ? 'bg-white text-black shadow-sm' : 'text-white/75 hover:text-white'}"
              title="Translate lyrics to English"
            >
              {isTranslating && showTranslation && effectiveLang === 'en' ? '...' : 'EN'}
            </button>
            <button
              type="button"
              onclick={() => {
                romanizeOn = toggleRomanize();
                if (!romanizeOn) romanLines = [];
              }}
              class="px-2.5 py-1 rounded-full text-[11px] font-semibold transition-[background-color,color,transform,opacity,width,height] cursor-pointer {romanizeOn ? 'bg-white text-black shadow-sm' : 'text-white/75 hover:text-white'}"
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
            class="px-3 py-1 rounded-full text-[11px] font-semibold transition-[background-color,color,transform,opacity,width,height] ring-1 ring-white/[0.1] cursor-pointer {showTranslation ? 'bg-white text-black shadow-sm' : 'bg-white/[0.08] text-white/80 hover:text-white'}"
            title="Indonesian Lyrics Translation"
          >
            {isTranslating && showTranslation ? '...' : 'ID'}
          </button>
        {/if}
      {/if}

      <button
        type="button"
        onclick={(e) => { e.stopPropagation(); showZenMenu = !showZenMenu; }}
        class="rm-icon-btn h-9 w-9 rounded-full flex items-center justify-center"
        title="Options"
        aria-label="Options"
      >
        <Icon name="more-horizontal" size={16} />
      </button>

      {#if showZenMenu}
        <button
          type="button"
          class="fixed inset-0 z-40 bg-transparent border-none outline-none cursor-default"
          onclick={() => (showZenMenu = false)}
          aria-label="Close menu"
        ></button>

        <div
          role="menu"
          tabindex="-1"
          class="absolute right-11 top-11 w-64 rounded-2xl bg-[#1c1c21]/92 backdrop-blur-2xl ring-1 ring-white/[0.1] p-2.5 shadow-2xl z-50 space-y-2.5 text-xs text-white animate-menu-open"
          onclick={(e) => e.stopPropagation()}
          onkeydown={(e) => { if (e.key === 'Escape') { e.stopPropagation(); showZenMenu = false; } }}
        >
          <!-- Size S / M / L -->
          <div class="flex items-center justify-between px-1.5">
            <span class="text-[11px] font-medium text-muted-fg">Size</span>
            <div class="flex items-center gap-1 rounded-full bg-white/[0.06] p-0.5">
              {#each ([['compact', 'S'], ['normal', 'M'], ['large', 'L']] as const) as [scaleKey, label]}
                <button
                  type="button"
                  onclick={() => setZenScale(scaleKey)}
                  class="px-2.5 py-0.5 rounded-full text-[11px] font-semibold transition-[background-color,color,transform,opacity,width,height] {zenScale === scaleKey ? 'bg-white text-abyss' : 'text-muted-fg hover:text-white'}"
                >
                  {label}
                </button>
              {/each}
            </div>
          </div>

          <div class="h-px bg-white/[0.06]"></div>

          <button
            type="button"
            onclick={() => { isFocusMode = !isFocusMode; showZenMenu = false; }}
            class="w-full flex items-center justify-between px-2.5 py-1.5 rounded-xl hover:bg-white/[0.08] transition-colors"
          >
            <span class="flex items-center gap-2 font-medium">
              <Icon name="mic" size={14} class={isFocusMode ? 'text-white' : 'text-muted-fg'} />
              <span>Focus Mode</span>
            </span>
            <span class="text-[11px] font-semibold {isFocusMode ? 'text-white' : 'text-muted-fg/80'}">{isFocusMode ? 'On' : 'Off'}</span>
          </button>

          {#if onOpenStats}
            <button
              type="button"
              onclick={() => { showZenMenu = false; onOpenStats(); }}
              class="w-full flex items-center gap-2 px-2.5 py-1.5 rounded-xl hover:bg-white/[0.08] font-medium transition-colors"
            >
              <Icon name="info" size={14} class="text-muted-fg" />
              <span>Audio Stats</span>
            </button>
          {/if}
        </div>
      {/if}

      <button
        type="button"
        onclick={requestClose}
        class="h-9 w-9 rounded-full bg-white/[0.08] hover:bg-white/[0.16] ring-1 ring-white/[0.1] flex items-center justify-center text-white/80 hover:text-white transition-[background-color,color,transform,opacity,width,height] active:scale-95"
        title="Exit Full Screen (Esc / F)"
      >
        <Icon name="x" size={16} />
      </button>
    </div>
  </div>

  <!-- 2-COLUMN WIDESCREEN CINEMA BODY -->
  <div class="relative z-10 flex-1 grid grid-cols-1 lg:grid-cols-12 gap-8 lg:gap-14 px-8 lg:px-16 py-4 min-h-0 items-center">
    <!-- LEFT COLUMN: ARTWORK & NOW PLAYING DETAILS (5 cols) -->
    <div class="lg:col-span-5 flex flex-col items-center lg:items-start justify-center space-y-5 max-w-lg mx-auto lg:mx-0 w-full">
      <!-- Breathing Cover Art -->
      <div class="relative group">
        <div class="relative aspect-square rounded-3xl overflow-hidden transition-[background-color,color,transform,opacity,width,height] duration-700 ease-out shrink-0 {
          isPlaying
            ? 'scale-[1.02] ring-1 ring-white/20'
            : 'scale-95 ring-1 ring-white/10'
        } {
          zenScale === 'compact'
            ? 'w-36 sm:w-44 lg:w-52 max-h-[26vh]'
            : zenScale === 'normal'
              ? 'w-48 sm:w-56 lg:w-64 max-h-[32vh]'
              : 'w-56 sm:w-64 lg:w-72 max-h-[36vh]'
        }">
          {#key currentTrack.id}
            <div class="w-full h-full animate-cover-swap">
              <CoverArt src={currentTrack.thumbnail_url} alt={currentTrack.title} className="w-full h-full object-cover" />
            </div>
          {/key}
        </div>
      </div>

      <!-- Identity Metadata & Audio Badges -->
      <div class="w-full text-center lg:text-left space-y-1.5 min-w-0">
        <h1 class="font-black text-white tracking-tight leading-snug drop-shadow-md line-clamp-2 {
          zenScale === 'compact'
            ? 'text-lg sm:text-xl xl:text-2xl'
            : zenScale === 'normal'
              ? 'text-xl sm:text-2xl xl:text-3xl'
              : 'text-2xl sm:text-3xl xl:text-4xl'
        }">
          {currentTrack.title}
        </h1>
        <p class="text-white/75 truncate font-semibold {zenScale === 'compact' ? 'text-sm sm:text-base' : 'text-base sm:text-lg'}">
          {currentTrack.artist}
        </p>
        {#if currentTrack.album}
          <p class="text-xs text-white/45 truncate font-medium">
            {currentTrack.album}
          </p>
        {/if}

        <!-- Audio Quality Badges & Live Spectrum Bars -->
        <div class="pt-2 flex items-center justify-center lg:justify-start gap-3">
          <div class="inline-flex items-center gap-1.5 px-3 py-1 rounded-full bg-white/[0.08] backdrop-blur-md border border-white/10 shadow-sm">
            <span class="w-1.5 h-1.5 rounded-full {audioInfo.dotColorClass}"></span>
            <span class="text-[9px] font-black uppercase tracking-wider text-white/90">
              {audioInfo.badgeLabel}
            </span>
            <span class="text-[9px] font-mono text-white/50">
              {audioInfo.pillSubtext}
            </span>
          </div>

          <!-- 12-Bar Audio Spectrum Visualizer (CSS-only, paused when not playing) -->
          <div class="flex items-end gap-1 h-5 px-2.5 py-1 bg-white/[0.06] backdrop-blur-md rounded-full border border-white/[0.08]">
            {#each [35, 70, 50, 95, 65, 80, 45, 90, 55, 75, 40, 85] as defaultH, i}
              <span
                class="eq-bar w-1 rounded-full bg-gradient-to-t from-white/90 to-white/40 {isPlaying ? 'eq-running' : ''}"
                style="--h:{defaultH}%; animation-delay:{(i % 4) * 0.13}s;"
              ></span>
            {/each}
          </div>
        </div>
      </div>
    </div>

    <!-- RIGHT COLUMN: SCALE FLUID SYNCED LYRICS (7 cols) -->
    <div class="lg:col-span-7 flex flex-col h-full justify-center min-h-0 relative">
      {#if lyrics && lyrics.lines && lyrics.lines.length > 0}
        <div
          bind:this={lyricsContainerEl}
          onwheel={handleLyricsUserScroll}
          ontouchstart={handleLyricsUserScroll}
          class="flex-1 overflow-y-auto no-scrollbar py-20 px-4 text-center lg:text-left mask-fade {
            zenScale === 'compact'
              ? 'space-y-3 sm:space-y-4'
              : zenScale === 'normal'
                ? 'space-y-4 sm:space-y-5'
                : 'space-y-6 sm:space-y-7'
          }"
        >
          {#each lyrics.lines as line, idx}
            {@const isActive = idx === activeLyricIndex}
            {@const distance = Math.abs(idx - activeLyricIndex)}
            <button
              type="button"
              onclick={() => onSeek(line.start_secs ?? line.start_time ?? 0)}
              class="w-full text-left transition-[color,opacity] duration-150 block focus:outline-none rounded-xl px-2 py-0.5 -mx-2 hover:bg-white/[0.04] {
                isActive
                  ? isFocusMode
                    ? 'text-white text-3xl sm:text-4xl xl:text-5xl font-black scale-105 origin-left'
                    : zenScale === 'compact'
                      ? 'text-white text-xl sm:text-2xl xl:text-3xl font-extrabold scale-100 origin-left'
                      : zenScale === 'normal'
                        ? 'text-white text-2xl sm:text-3xl xl:text-4xl font-extrabold scale-100 origin-left'
                        : 'text-white text-3xl sm:text-4xl xl:text-5xl font-black scale-100 origin-left'
                  : isFocusMode
                    ? 'text-white/20 text-base sm:text-lg xl:text-xl font-medium pointer-events-none'
                    : distance === 1
                      ? zenScale === 'compact'
                        ? 'text-white/55 text-sm sm:text-base xl:text-lg font-semibold hover:text-white/85'
                        : zenScale === 'normal'
                          ? 'text-white/55 text-base sm:text-lg xl:text-xl font-bold hover:text-white/85'
                          : 'text-white/55 text-xl sm:text-2xl xl:text-3xl font-bold hover:text-white/85'
                      : zenScale === 'compact'
                        ? 'text-white/30 text-xs sm:text-sm xl:text-base font-medium hover:text-white/65'
                        : zenScale === 'normal'
                          ? 'text-white/30 text-sm sm:text-base xl:text-lg font-semibold hover:text-white/65'
                          : 'text-white/30 text-lg sm:text-xl xl:text-2xl font-semibold hover:text-white/65'
              }"
            >
              <div>{line.text}</div>
              {#if showTranslation && zenTranslations[idx] && zenTranslations[idx].trim().toLowerCase() !== line.text.trim().toLowerCase()}
                <div class="mt-1 text-sm sm:text-base font-medium leading-snug {isActive ? 'text-white/75' : 'text-white/45'}">
                  {zenTranslations[idx]}
                </div>
              {/if}
              {#if romanLines[idx] && romanLines[idx] !== line.text}
                <div class="mt-0.5 text-xs sm:text-sm font-medium leading-snug {isActive ? 'text-white/60' : 'text-white/35'}">
                  {romanLines[idx]}
                </div>
              {/if}
            </button>
          {/each}
        </div>
      {:else if lyrics && lyrics.plain_lyrics}
        <div
          class="flex-1 overflow-y-auto no-scrollbar py-20 px-6 text-center lg:text-left mask-fade space-y-3"
        >
          <p class="inst-label mb-2">Lyrics</p>
          {#each lyrics.plain_lyrics.split('\n') as pLine, idx}
            {#if pLine.trim()}
              <div>
                <p class="text-white/80 text-base sm:text-lg leading-relaxed font-medium">
                  {pLine}
                </p>
                {#if showTranslation && zenTranslations[idx] && zenTranslations[idx].trim().toLowerCase() !== pLine.trim().toLowerCase()}
                  <p class="text-white/50 text-xs sm:text-sm font-normal mt-0.5">
                    {zenTranslations[idx]}
                  </p>
                {/if}
                {#if romanLines[idx] && romanLines[idx] !== pLine}
                  <p class="text-white/40 text-xs font-normal mt-0.5">
                    {romanLines[idx]}
                  </p>
                {/if}
              </div>
            {:else}
              <div class="h-3"></div>
            {/if}
          {/each}
        </div>
      {:else}
        <div class="flex-1 flex flex-col items-center justify-center text-white/30 space-y-3 pb-20">
          <Icon name="music" size={40} />
          <p class="text-sm font-semibold tracking-wide">Lyrics Not Available for This Track</p>
        </div>
      {/if}

      <!-- Re-sync indicator if user scrolled -->
      {#if userScrollingLyrics && activeLyricIndex >= 0}
        <button
          type="button"
          onclick={() => {
            userScrollingLyrics = false;
            const activeEl = lyricsContainerEl?.children[activeLyricIndex] as HTMLElement;
            activeEl?.scrollIntoView({ behavior: 'auto', block: 'center' });
          }}
          class="absolute bottom-4 right-4 z-20 px-3.5 py-1.5 rounded-full bg-white/20 hover:bg-white/30 border border-white/20 backdrop-blur-xl text-xs font-semibold text-white flex items-center gap-1.5 shadow-xl transition-[background-color,color,transform,opacity,width,height]"
        >
          <Icon name="chevron-down" size={14} />
          <span>Sync Lyrics</span>
        </button>
      {/if}
    </div>
  </div>

  <!-- BOTTOM FLOATING GLASS CONTROLS (AUTO-HIDES ON IDLE) -->
  <div class="relative z-10 px-8 pb-8 transition-opacity duration-300 {showControls ? 'opacity-100' : 'opacity-0 pointer-events-none'}">
    <div class="max-w-2xl mx-auto rounded-3xl bg-black/60 backdrop-blur-2xl border border-white/10 p-4 shadow-2xl space-y-3">
      <!-- Scrubbing Bar -->
      <div class="flex items-center gap-3">
        <span class="text-xs font-mono text-white/60 w-10 text-right">{formatTime(displayProgress)}</span>
        <div class="relative flex-1 h-2 bg-white/10 rounded-full cursor-pointer flex items-center group">
          <input
            type="range"
            min="0"
            max={durationSecs || 100}
            step="0.5"
            value={displayProgress}
            onpointerdown={() => { isDraggingScrubber = true; dragSeekValue = positionSecs; }}
            onpointerup={() => { isDraggingScrubber = false; onSeek(dragSeekValue); }}
            oninput={(e) => { dragSeekValue = parseFloat((e.target as HTMLInputElement).value); }}
            onchange={(e) => { isDraggingScrubber = false; onSeek(parseFloat((e.target as HTMLInputElement).value)); }}
            class="absolute inset-0 w-full h-full opacity-0 cursor-pointer z-20"
          />
          <div
            class="h-full rounded-full relative pointer-events-none"
            style="width: {progressPercent}%; background-color: var(--accent-primary, #ffffff);"
          >
            <div class="absolute right-0 top-1/2 -translate-y-1/2 w-3.5 h-3.5 rounded-full shadow-md transform scale-0 transition-transform" style="background-color: var(--accent-primary, #ffffff);"></div>
          </div>
        </div>
        <span class="text-xs font-mono text-white/60 w-10">{formatTime(durationSecs)}</span>
      </div>

      <!-- Hero Transport Controls Row -->
      <div class="flex items-center justify-between px-4">
        <!-- Shuffle -->
        <button
          type="button"
          onclick={onToggleShuffle}
          class="h-9 w-9 rounded-full flex items-center justify-center transition-[background-color,color,transform] active:scale-90 {isShuffled ? 'bg-white/[0.1]' : 'text-white/55 hover:text-white hover:bg-white/[0.07]'}"
          style={isShuffled ? 'color: var(--accent-primary, #2dd4bf);' : ''}
          title="Shuffle"
          aria-label="Shuffle"
        >
          <Icon name="shuffle" size={17} />
        </button>

        <div class="flex items-center gap-5">
          <!-- Previous -->
          <button
            type="button"
            onclick={onPrev}
            class="h-10 w-10 rounded-full flex items-center justify-center text-white/85 hover:text-white hover:bg-white/[0.08] transition-[background-color,color,transform] active:scale-92"
            title="Previous (P)"
            aria-label="Previous"
          >
            <Icon name="skip-back" size={22} />
          </button>

          <!-- Sculpted Play / Pause Disc -->
          <button
            type="button"
            onclick={onTogglePlay}
            class="rm-btn-play h-13 w-13 rounded-full flex items-center justify-center cursor-pointer"
            title="Play / Pause (Space)"
            aria-label={isPlaying ? 'Pause' : 'Play'}
          >
            {#if isBuffering}
              <div class="h-5 w-5 rounded-full border-2 border-black/25 border-t-black animate-spin"></div>
            {:else if isPlaying}
              <Icon name="pause" size={22} class="text-current" />
            {:else}
              <Icon name="play" size={22} class="text-current" />
            {/if}
          </button>

          <!-- Next -->
          <button
            type="button"
            onclick={onNext}
            class="h-10 w-10 rounded-full flex items-center justify-center text-white/85 hover:text-white hover:bg-white/[0.08] transition-[background-color,color,transform] active:scale-92"
            title="Next (N)"
            aria-label="Next"
          >
            <Icon name="skip-forward" size={22} />
          </button>
        </div>

        <div class="flex items-center gap-2">
          {#if onOpenAudioFx}
            <button
              type="button"
              onclick={onOpenAudioFx}
              class="h-9 w-9 rounded-full flex items-center justify-center text-white/60 hover:text-white hover:bg-white/[0.08] active:scale-92 transition-[background-color,color,transform]"
              title="Audio FX & Equalizer"
              aria-label="Audio FX and Equalizer"
            >
              <Icon name="sliders" size={17} />
            </button>
          {/if}

          <!-- Like -->
          <button
            type="button"
            onclick={onToggleLike}
            class="h-9 w-9 rounded-full flex items-center justify-center hover:bg-white/[0.08] active:scale-90 transition-[background-color,color,transform] {isLiked ? '' : 'text-white/55 hover:text-white'}"
            style={isLiked ? 'color: var(--accent-primary, #2dd4bf)' : ''}
            title="Like (2-way YouTube Sync)"
            aria-label={isLiked ? 'Unlike' : 'Like'}
          >
            <Icon name="heart" size={17} filled={isLiked} />
          </button>

          <!-- Repeat -->
          <button
            type="button"
            onclick={onCycleRepeat}
            class="h-9 w-9 rounded-full flex items-center justify-center transition-[background-color,color,transform] active:scale-90 {repeatMode !== 'off' ? 'bg-white/[0.1]' : 'text-white/55 hover:text-white hover:bg-white/[0.07]'}"
            style={repeatMode !== 'off' ? 'color: var(--accent-primary, #2dd4bf);' : ''}
            title="Repeat"
            aria-label="Repeat"
          >
            <Icon name="repeat" size={17} {repeatMode} />
          </button>

          <!-- Volume slider in Zen mode -->
          {#if onVolumeChange}
            <div
              class="hidden sm:flex items-center gap-1.5 ml-2 group"
              onwheel={(e) => {
                e.preventDefault();
                const delta = e.deltaY < 0 ? 0.05 : -0.05;
                const newVol = Math.max(0, Math.min(1, volume + delta));
                onVolumeChange({ target: { value: newVol } } as any);
              }}
            >
              <button
                type="button"
                onclick={() => onVolumeChange!({ target: { value: volume === 0 ? 0.8 : 0 } } as any)}
                class="text-white/50 hover:text-white transition-colors p-1"
                title="Mute / Unmute"
              >
                <Icon name={volume === 0 ? "volume-x" : "volume-2"} size={16} />
              </button>
              <div class="relative w-16 h-2 flex items-center group cursor-pointer">
                <div class="absolute inset-x-0 h-1 rounded-full bg-white/20 transition-[background-color,color,transform,opacity,width,height] overflow-hidden pointer-events-none">
                  <div
                    class="h-full bg-white rounded-full"
                    style="width: {Math.round(volume * 100)}%;"
                  ></div>
                </div>
                <input
                  type="range"
                  min="0"
                  max="1"
                  step="0.01"
                  value={volume}
                  oninput={onVolumeChange}
                  class="absolute inset-0 w-full h-full opacity-0 cursor-pointer z-10"
                />
              </div>
            </div>
          {/if}
        </div>
      </div>
    </div>
  </div>
</div>

<style>
  .mask-fade {
    mask-image: linear-gradient(to bottom, transparent 0%, black 15%, black 85%, transparent 100%);
    -webkit-mask-image: linear-gradient(to bottom, transparent 0%, black 15%, black 85%, transparent 100%);
  }
  /* JS-free visualizer: CSS keyframes instead of per-tick inline style writes. */
  .eq-bar {
    height: 20%;
  }
  .eq-running {
    animation: eq-dance 0.7s ease-in-out infinite alternate;
  }
  @keyframes eq-dance {
    from {
      height: calc(var(--h) * 0.55);
    }
    to {
      height: var(--h);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .eq-running {
      animation: none;
    }
  }
</style>
