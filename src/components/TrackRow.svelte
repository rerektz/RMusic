<script lang="ts">
  import { getHighResCoverUrl } from '../utils/audioInfo';
  import type { TrackInfo } from '../types';
  import Icon from './Icon.svelte';

  interface Props {
    track: TrackInfo;
    index?: number;
    isCurrent?: boolean;
    isPlaying?: boolean;
    isDownloaded?: boolean;
    isLiked?: boolean;
    onPlay: () => void;
    onMenu?: (e: MouseEvent) => void;
    onArtistClick?: () => void;
    onToggleLike?: (e: MouseEvent) => void;
    onQueueNext?: (track: TrackInfo) => void;
  }

  let {
    track,
    index,
    isCurrent = false,
    isPlaying = false,
    isDownloaded = false,
    isLiked = false,
    onPlay,
    onMenu,
    onArtistClick,
    onToggleLike,
    onQueueNext
  }: Props = $props();

  let touchStartX = $state(0);
  let touchStartY = $state(0);
  let touchDeltaX = $state(0);
  let isSwiping = $state(false);
  let isVerticalScroll = $state(false);
  let longPressTriggered = false;
  let longPressTimer: ReturnType<typeof setTimeout> | null = null;

  function clearLongPressTimer() {
    if (longPressTimer) {
      clearTimeout(longPressTimer);
      longPressTimer = null;
    }
  }

  function formatTime(seconds: number): string {
    if (!seconds || isNaN(seconds) || seconds < 0) return '0:00';
    const m = Math.floor(seconds / 60);
    const s = Math.floor(seconds % 60);
    return `${m}:${s < 10 ? '0' : ''}${s}`;
  }

  function handleTouchStart(e: TouchEvent) {
    if ((e.target as HTMLElement | null)?.closest('button, a, input')) return;
    clearLongPressTimer();
    longPressTriggered = false;
    touchStartX = e.touches[0].clientX;
    touchStartY = e.touches[0].clientY;
    touchDeltaX = 0;
    isSwiping = true;
    isVerticalScroll = false;

    if (onMenu) {
      longPressTimer = setTimeout(() => {
        longPressTimer = null;
        if (!isVerticalScroll && touchDeltaX <= 8) {
          longPressTriggered = true;
          isSwiping = false;
          if (typeof navigator !== 'undefined' && 'vibrate' in navigator) {
            try { navigator.vibrate(14); } catch {}
          }
          onMenu(new MouseEvent('contextmenu', {
            bubbles: true,
            cancelable: true,
            clientX: touchStartX,
            clientY: touchStartY
          }));
        }
      }, 420);
    }
  }

  function handleTouchMove(e: TouchEvent) {
    if (!isSwiping || isVerticalScroll) return;
    const currentX = e.touches[0].clientX;
    const currentY = e.touches[0].clientY;
    const diffX = currentX - touchStartX;
    const diffY = Math.abs(currentY - touchStartY);

    if (Math.abs(diffX) > 8 || diffY > 8) {
      clearLongPressTimer();
    }

    if (diffY > 8 && diffY > Math.abs(diffX)) {
      isVerticalScroll = true;
      touchDeltaX = 0;
      return;
    }

    if (diffX > 8) {
      touchDeltaX = Math.min(80, diffX);
    } else {
      touchDeltaX = 0;
    }
  }

  function handleTouchEnd(e?: TouchEvent) {
    clearLongPressTimer();
    if (longPressTriggered) {
      if (e?.cancelable) e.preventDefault();
      touchDeltaX = 0;
      isSwiping = false;
      isVerticalScroll = false;
      setTimeout(() => { longPressTriggered = false; }, 120);
      return;
    }
    if (!isSwiping) return;
    if (!isVerticalScroll && touchDeltaX >= 55 && onQueueNext) {
      if (typeof navigator !== 'undefined' && 'vibrate' in navigator) {
        try { navigator.vibrate(12); } catch {}
      }
      onQueueNext(track);
    }
    touchDeltaX = 0;
    isSwiping = false;
    isVerticalScroll = false;
  }
</script>

<div
  role="presentation"
  class="relative overflow-hidden rounded-2xl select-none track-row-contain animate-stagger-in"
  style="--stagger-i: {typeof index === 'number' ? index : 0};"
  ontouchstart={handleTouchStart}
  ontouchmove={handleTouchMove}
  ontouchend={handleTouchEnd}
  ontouchcancel={handleTouchEnd}
>
  <!-- Mobile Swipe-to-Queue Background Pill -->
  {#if touchDeltaX > 10}
    <div
      class="absolute inset-y-0 left-0 {touchDeltaX >= 55 ? 'bg-white/[0.22]' : 'bg-white/[0.12]'} rounded-xl flex items-center gap-1.5 px-3 transition-colors"
      style="width: {touchDeltaX}px;"
    >
      <Icon name="queue" size={16} class="text-white shrink-0" />
      {#if touchDeltaX >= 45}
        <span class="text-[11px] font-semibold text-white truncate">Up Next</span>
      {/if}
    </div>
  {/if}

  <div
    role="button"
    tabindex="0"
    draggable={true}
    ondragstart={(e) => {
      if (e.dataTransfer) {
        e.dataTransfer.setData('application/rmusic-track', JSON.stringify(track));
        e.dataTransfer.effectAllowed = 'copy';
      }
    }}
    onclick={() => { if (!longPressTriggered) onPlay(); }}
    onkeydown={(e) => e.key === 'Enter' && onPlay()}
    oncontextmenu={(e) => {
      e.preventDefault();
      if (!longPressTriggered) onMenu?.(e);
    }}
    style="transform: translateX({touchDeltaX}px); transition: {isSwiping ? 'none' : 'transform 0.2s cubic-bezier(0.2, 0, 0, 1)'};"
    class="relative group flex items-center justify-between gap-3 px-2 sm:px-3 py-2.5 rounded-xl {isCurrent ? 'bg-white/[0.07] shadow-[inset_0_1px_0_rgba(255,255,255,0.06)]' : 'hover:bg-white/[0.045]'} active:bg-white/10 active:scale-[0.99] transition-[background-color,transform] duration-200 ease-[cubic-bezier(0.22,1,0.36,1)] cursor-pointer"
  >
    {#if isCurrent}
      <span class="absolute left-0 top-2.5 bottom-2.5 w-[2.5px] rounded-full" style="background-color: var(--accent-primary, #2dd4bf);"></span>
    {/if}
    <div class="flex items-center gap-3 min-w-0 flex-1 mr-1 sm:mr-2">
      {#if typeof index === 'number'}
        <div class="w-5 text-center shrink-0 hidden sm:flex items-center justify-center font-mono tabular-nums">
          {#if isCurrent}
            <!-- Animated Accent 3-Bar Equalizer (bounces when playing, settles when paused) -->
            <span class="inline-flex items-end gap-[1.5px] h-3 shrink-0" title={isPlaying ? 'Now Playing' : 'Paused'}>
              <span class="w-[2px] h-full rounded-full origin-bottom transition-transform duration-300 {isPlaying ? 'animate-eq-1' : 'scale-y-[0.25]'}" style="background-color: var(--accent-primary, #f5f5f5);"></span>
              <span class="w-[2px] h-2/3 rounded-full origin-bottom transition-transform duration-300 {isPlaying ? 'animate-eq-2' : 'scale-y-[0.25]'}" style="background-color: var(--accent-primary, #f5f5f5);"></span>
              <span class="w-[2px] h-4/5 rounded-full origin-bottom transition-transform duration-300 {isPlaying ? 'animate-eq-3' : 'scale-y-[0.25]'}" style="background-color: var(--accent-primary, #f5f5f5);"></span>
            </span>
          {:else}
            <!-- Regular Track Number (Transforms to Play icon on desktop hover) -->
            <span class="text-xs text-muted-fg/70 group-hover:hidden">{index + 1}</span>
            <span class="hidden group-hover:inline-block text-white">
              <Icon name="play" size={13} class="fill-current text-white" />
            </span>
          {/if}
        </div>
      {/if}

      <div class="relative h-10 w-10 sm:h-12 sm:w-12 rounded-lg overflow-hidden bg-neutral-900 shrink-0 shadow-sm ring-1 ring-inset ring-white/[0.07]">
        <img
          src={getHighResCoverUrl(track.thumbnail_url, 'thumb')}
          alt=""
          loading="lazy"
          decoding="async"
          class="h-full w-full object-cover transition-transform"
        />
        {#if isCurrent && isPlaying}
          <div class="{typeof index === 'number' ? 'sm:hidden ' : ''}absolute inset-0 bg-black/55 flex items-center justify-center">
            <Icon name="equalizer" size={14} class="text-white" />
          </div>
        {/if}
      </div>

      <div class="min-w-0 flex-1">
        <h4 class="truncate text-[13px] sm:text-sm text-[#F5F5F7] {isCurrent ? 'font-bold' : 'font-semibold'}">
          {track.title}
        </h4>
        <div class="flex items-center gap-1.5 text-[11px] sm:text-xs text-muted-fg mt-0.5 font-medium min-w-0">
          {#if isDownloaded}
            <Icon name="download" downloadState="downloaded" size={11} class="shrink-0" />
          {/if}
          {#if onArtistClick}
            <button
              type="button"
              onclick={(e) => { e.stopPropagation(); onArtistClick(); }}
              class="truncate min-w-0 hover:text-white hover:underline transition-colors text-left"
            >
              {track.artist}
            </button>
          {:else}
            <span class="truncate min-w-0">{track.artist}</span>
          {/if}
        </div>
      </div>
    </div>

    <!-- Right side: Duration + Hover-reveal Like & Options -->
    <div class="flex items-center gap-0.5 sm:gap-1.5 shrink-0">
      {#if track.duration_secs}
        <span class="text-[11px] sm:text-xs text-muted-fg/80 font-mono tabular-nums tracking-tight mr-1 shrink-0">{formatTime(track.duration_secs)}</span>
      {/if}
      {#if onToggleLike}
        <button
          type="button"
          aria-label="Like"
          onclick={(e) => {
            e.stopPropagation();
            if (typeof navigator !== 'undefined' && 'vibrate' in navigator) { try { navigator.vibrate(10); } catch {} }
            onToggleLike(e);
          }}
          class="w-9 h-9 sm:w-8 sm:h-8 flex items-center justify-center rounded-full text-muted-fg hover:text-white active:scale-90 active:bg-white/10 transition-[background-color,color,transform,opacity,width,height] shrink-0 {isLiked ? '' : 'md:opacity-0 md:group-hover:opacity-100 focus-visible:opacity-100'}"
          style={isLiked ? 'color: var(--accent-primary, #f5f5f5)' : ''}
        >
          <Icon name="heart" filled={isLiked} size={14} class={isLiked ? 'animate-heart-pop' : ''} />
        </button>
      {/if}
      {#if onMenu}
        <button
          type="button"
          aria-label="Track options"
          onclick={(e) => {
            e.stopPropagation();
            if (typeof navigator !== 'undefined' && 'vibrate' in navigator) { try { navigator.vibrate(10); } catch {} }
            onMenu(e);
          }}
          class="w-9 h-9 sm:w-8 sm:h-8 flex items-center justify-center rounded-full text-muted-fg hover:text-white active:scale-90 active:bg-white/10 transition-[background-color,color,transform,opacity,width,height] shrink-0 md:opacity-0 md:group-hover:opacity-100 focus-visible:opacity-100"
        >
          <Icon name="more-vertical" size={15} />
        </button>
      {/if}
    </div>
  </div>
</div>
