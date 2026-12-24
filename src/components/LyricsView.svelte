<script lang="ts">
  import type { LyricLine } from '../types';
  import { findActiveLyricIndex } from '../lib/lyricsTranslate';

  interface Props {
    lines: LyricLine[];
    synced: boolean;
    positionSecs: number;
    lyricsOffset?: number;
    footer?: string;
    loading?: boolean;
    onSeek?: (seconds: number) => void;
    onAdjustOffset?: (delta: number) => void;
    translations?: string[];
    showTranslation?: boolean;
    romanizations?: string[];
  }

  let {
    lines,
    synced,
    positionSecs,
    lyricsOffset = 0,
    footer = '',
    loading = false,
    onSeek,
    onAdjustOffset,
    translations = [],
    showTranslation = false,
    romanizations = []
  }: Props = $props();

  let containerEl: HTMLDivElement | undefined = $state();
  let userScrolled = $state(false);
  let resumeAutoScrollTimer: ReturnType<typeof setTimeout> | null = null;

  function pauseAutoScroll() {
    userScrolled = true;
    if (resumeAutoScrollTimer) clearTimeout(resumeAutoScrollTimer);
    resumeAutoScrollTimer = setTimeout(() => {
      userScrolled = false;
    }, 4000);
  }

  function resumeAutoScrollNow() {
    if (resumeAutoScrollTimer) clearTimeout(resumeAutoScrollTimer);
    userScrolled = false;
    const activeNode = containerEl?.querySelector<HTMLElement>(`[data-lyric-idx="${activeIndex}"]`);
    activeNode?.scrollIntoView({ behavior: 'auto', block: 'center' });
  }

  let activeIndex = $derived.by(() => {
    if (!lines.length || !synced) return -1;
    return findActiveLyricIndex(lines, positionSecs, lyricsOffset);
  });

  let lastScrolledIndex = -1;
  $effect(() => {
    // Only scroll when the active line actually changes.
    const idx = activeIndex;
    if (idx < 0 || idx === lastScrolledIndex || !containerEl || userScrolled) return;
    lastScrolledIndex = idx;
    const activeNode = containerEl.querySelector<HTMLElement>(`[data-lyric-idx="${idx}"]`);
    activeNode?.scrollIntoView({ behavior: 'auto', block: 'center' });
  });

  // Reset auto-scroll guard when the lyric set changes (new array on track change).
  $effect(() => {
    void lines;
    lastScrolledIndex = -1;
    userScrolled = false;
  });

  $effect(() => {
    return () => {
      if (resumeAutoScrollTimer) clearTimeout(resumeAutoScrollTimer);
    };
  });
</script>

<div class="relative h-full">
  {#if synced && lines.length > 0 && onAdjustOffset}
    <div class="absolute bottom-4 left-4 z-20 flex items-center gap-1 rounded-full bg-obsidian/90 ring-1 ring-white/[0.12] px-1 py-0.5 text-[11px] font-semibold text-white">
      <button type="button" onclick={() => onAdjustOffset(-0.5)} class="h-6 w-6 rounded-full hover:bg-white/10" title="Lyrics later">−</button>
      <span class="w-11 text-center tabular-nums">{lyricsOffset > 0 ? '+' : ''}{lyricsOffset.toFixed(1)}s</span>
      <button type="button" onclick={() => onAdjustOffset(0.5)} class="h-6 w-6 rounded-full hover:bg-white/10" title="Lyrics earlier">+</button>
    </div>
  {/if}

  {#if userScrolled && synced && lines.length > 0}
    <button
      type="button"
      onclick={resumeAutoScrollNow}
      class="absolute bottom-4 right-4 z-20 rounded-full bg-obsidian/90 ring-1 ring-white/[0.12] px-3 py-1.5 text-xs font-semibold text-white hover:bg-white/15 active:scale-95 transition-colors"
    >
      Sync
    </button>
  {/if}

  <div
    bind:this={containerEl}
    role="region"
    aria-label="Lyrics"
    onwheel={pauseAutoScroll}
    ontouchmove={pauseAutoScroll}
    class="flex h-full flex-col overflow-y-auto px-6 py-10 no-scrollbar [mask-image:linear-gradient(to_bottom,transparent_0%,black_12%,black_88%,transparent_100%)]"
  >
    {#if loading}
      <div class="flex flex-1 flex-col justify-center gap-5 py-16">
        <div class="h-8 w-3/4 animate-pulse rounded-xl bg-white/10"></div>
        <div class="h-8 w-1/2 animate-pulse rounded-xl bg-white/10"></div>
        <div class="h-8 w-5/6 animate-pulse rounded-xl bg-white/10"></div>
      </div>
    {:else if lines.length === 0}
      <div class="flex flex-1 flex-col items-center justify-center text-center py-20">
        <div class="flex h-14 w-14 items-center justify-center rounded-2xl bg-white/5 text-white/40 mb-3">
          <svg class="h-7 w-7" fill="none" stroke="currentColor" stroke-width="1.8" viewBox="0 0 24 24">
            <path stroke-linecap="round" stroke-linejoin="round" d="M9 19V6l12-3v13M9 19c0 1.105-1.343 2-3 2s-3-.895-3-2 1.343-2 3-2 3 .895 3 2zm12-3c0 1.105-1.343 2-3 2s-3-.895-3-2 1.343-2 3-2 3 .895 3 2zM9 10l12-3" />
          </svg>
        </div>
        <p class="text-base font-bold text-white/80">No Lyrics Available</p>
        <p class="mt-1.5 text-xs text-white/40 max-w-xs">Instrumental or unindexed track on YouTube Music</p>
      </div>
    {:else if !synced}
      <div class="space-y-4 py-24 px-2">
        {#each lines as line, idx (idx)}
          <p class="text-base md:text-lg font-medium leading-relaxed text-white/85">{line.text}</p>
        {/each}
        {#if footer}
          <p class="pt-6 text-sm text-white/40 font-medium">{footer}</p>
        {/if}
      </div>
    {:else}
      <div class="space-y-6 py-24 px-2">
        {#each lines as line, idx (idx)}
          {@const distance = Math.abs(idx - activeIndex)}
          {@const isCurrent = idx === activeIndex}
          <button
            type="button"
            data-lyric-idx={idx}
            onclick={() => onSeek?.(line.start_secs)}
            class="lyric-line block w-full text-left text-2xl md:text-3xl font-bold tracking-tight ease-out origin-left {isCurrent
              ? 'lyric-active text-white'
              : distance === 1
                ? 'lyric-near text-white'
                : 'lyric-far text-white'}"
          >
            <div class="leading-snug">{line.text}</div>
            {#if showTranslation && translations[idx]}
              <div class="text-xs sm:text-sm font-medium mt-0.5 tracking-normal transition-colors duration-300 {isCurrent ? 'text-white/70' : 'text-white/35'}">
                {translations[idx]}
              </div>
            {/if}
            {#if romanizations[idx] && romanizations[idx] !== line.text}
              <div class="text-xs sm:text-sm font-medium mt-0.5 tracking-normal transition-colors duration-300 {isCurrent ? 'text-white/55' : 'text-white/25'}">
                {romanizations[idx]}
              </div>
            {/if}
          </button>
        {/each}

        {#if footer}
          <p class="pt-10 text-sm text-white/40 font-medium">
            {footer} {synced ? '• Time-Synced' : ''}
          </p>
        {/if}
      </div>
    {/if}
  </div>
</div>

<style>
  /* Opacity-only transitions: blur + will-change on hundreds of lyric rows
     caused microlag on Android, so keep the GPU work minimal. */
  .lyric-line {
    opacity: 0.2;
    transition: opacity 450ms cubic-bezier(0.22, 1, 0.36, 1);
  }
  .lyric-near {
    opacity: 0.45;
  }
  .lyric-line:hover {
    opacity: 0.75;
  }
  .lyric-active {
    opacity: 1;
  }
  @media (prefers-reduced-motion: reduce) {
    .lyric-line {
      transition: opacity 150ms ease-out;
      transform: none;
    }
  }
</style>
