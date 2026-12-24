<script lang="ts">
  import { getHighResCoverUrl } from '../utils/audioInfo';
  import Icon from './Icon.svelte';
  import type { TrackInfo } from '../types';

  interface Props {
    currentTrack: TrackInfo | null;
    positionSecs: number;
    durationSecs: number;
    isPlaying: boolean;
    isBuffering: boolean;
    isLiked: boolean;
    isDownloaded: boolean;
    isKeyboardOpen: boolean;
    onOpenMobileNowPlaying: () => void;
    onPrev: () => void;
    onNext: () => void;
    onTogglePlay: () => void;
    onToggleLike: () => void;
  }

  let {
    currentTrack,
    positionSecs,
    durationSecs,
    isPlaying,
    isBuffering,
    isLiked,
    isDownloaded,
    isKeyboardOpen,
    onOpenMobileNowPlaying,
    onPrev,
    onNext,
    onTogglePlay,
    onToggleLike
  }: Props = $props();

  let touchStartX = 0;
  let touchStartY = 0;
  let swipeAxis: 'none' | 'x' | 'y' = $state('none');
  let swipeOffsetX = $state(0);
  let didSwipe = false;

  function handleTouchStart(e: TouchEvent) {
    if ((e.target as HTMLElement | null)?.closest('button')) return;
    touchStartX = e.touches[0].clientX;
    touchStartY = e.touches[0].clientY;
    swipeAxis = 'none';
    swipeOffsetX = 0;
    didSwipe = false;
  }

  function handleTouchMove(e: TouchEvent) {
    if (!touchStartX && !touchStartY) return;
    const dx = e.touches[0].clientX - touchStartX;
    const dy = e.touches[0].clientY - touchStartY;
    if (swipeAxis === 'none') {
      if (Math.abs(dy) > 10) {
        swipeAxis = 'y';
        return;
      }
      if (Math.abs(dx) > 14 && Math.abs(dx) > Math.abs(dy) * 1.8) {
        swipeAxis = 'x';
      }
    }
    if (swipeAxis === 'x') {
      swipeOffsetX = Math.max(-56, Math.min(56, dx * 0.72));
    }
  }

  function handleTouchEnd(e: TouchEvent) {
    if (swipeAxis === 'x') {
      const dx = e.changedTouches[0].clientX - touchStartX;
      if (Math.abs(dx) >= 52) {
        didSwipe = true;
        if (typeof navigator !== 'undefined' && 'vibrate' in navigator) {
          try { navigator.vibrate(12); } catch {}
        }
        if (dx > 0) onPrev();
        else onNext();
      }
    }
    swipeAxis = 'none';
    swipeOffsetX = 0;
    touchStartX = 0;
    touchStartY = 0;
  }
</script>

{#if currentTrack}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    role="button"
    tabindex="0"
    onclick={() => {
      if (didSwipe) { didSwipe = false; return; }
      onOpenMobileNowPlaying();
    }}
    ontouchstart={handleTouchStart}
    ontouchmove={handleTouchMove}
    ontouchend={handleTouchEnd}
    ontouchcancel={handleTouchEnd}
    class="fixed left-3 right-3 z-30 h-[56px] rounded-2xl bc-glass-dock ring-1 ring-white/[0.12] px-2.5 pr-3 flex items-center justify-between gap-2.5 select-none overflow-hidden md:hidden cursor-pointer active:scale-[0.99] transition-[transform,opacity] duration-200 ease-[cubic-bezier(0.32,0.72,0,1)] {isKeyboardOpen ? 'translate-y-36 opacity-0 pointer-events-none' : 'translate-y-0 opacity-100'}"
    style="bottom: calc(64px + max(8px, var(--safe-bottom, env(safe-area-inset-bottom, 0px))));"
  >
    <!-- Ambient glow on its own layer so it never overrides .bc-glass-dock's dark base -->
    <div
      class="pointer-events-none absolute inset-0 rounded-[inherit] -z-10"
      style="background: radial-gradient(circle at 12% 50%, var(--ambient-glow, rgba(45, 212, 191, 0.22)) 0%, transparent 62%); opacity: 0.78;"
      aria-hidden="true"
    ></div>
    <!-- Subtle Bottom Progress Track -->
    {#if durationSecs > 0}
      <div class="pointer-events-none absolute inset-x-2.5 bottom-0 h-[2px] bg-white/[0.08] overflow-hidden rounded-full">
        <div
          class="h-full transition-[width] duration-300 ease-linear"
          style="width: {Math.min(100, Math.max(0, (positionSecs / durationSecs) * 100))}%; background-color: var(--accent-primary, #2dd4bf);"
        ></div>
      </div>
    {/if}

    <!-- Swipe Direction Hints -->
    {#if swipeOffsetX > 12}
      <div class="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 text-white/70">
        <Icon name="skip-back" size={16} />
      </div>
    {:else if swipeOffsetX < -12}
      <div class="pointer-events-none absolute right-24 top-1/2 -translate-y-1/2 text-white/70">
        <Icon name="skip-forward" size={16} />
      </div>
    {/if}

    <!-- Thumbnail + Track Info -->
    <div
      class="flex items-center gap-2.5 min-w-0 flex-1"
      style="transform: translateX({swipeOffsetX}px); transition: {swipeAxis === 'x' ? 'none' : 'transform 220ms cubic-bezier(0.22, 1, 0.36, 1)'};"
    >
      <div class="relative h-[42px] w-[42px] rounded-lg overflow-hidden bg-neutral-900 shrink-0 ring-1 ring-inset ring-white/[0.1] shadow-sm">
        {#key currentTrack.id}
          {#if currentTrack.thumbnail_url}
            <img src={getHighResCoverUrl(currentTrack.thumbnail_url, 'thumb')} alt="" loading="lazy" decoding="async" class="h-full w-full object-cover animate-cover-swap" />
          {:else}
            <div class="h-full w-full flex items-center justify-center text-white/30 animate-cover-swap">
              <Icon name="music" size={18} />
            </div>
          {/if}
        {/key}
      </div>
      <div class="min-w-0 flex-1">
        <div class="truncate text-sm font-semibold text-white tracking-tight">
          {currentTrack.title}
        </div>
        <div class="truncate text-xs text-muted-fg mt-0.5 font-medium">{currentTrack.artist}</div>
      </div>
    </div>

    <!-- Controls: Bare crisp white Play/Pause + Next (Swipe card left/right for Prev/Next, tap for Now Playing) -->
    <div
      class="flex items-center gap-1.5 shrink-0"
      onclick={(e) => e.stopPropagation()}
      ontouchstart={(e) => e.stopPropagation()}
      ontouchend={(e) => e.stopPropagation()}
    >
      <button
        type="button"
        onclick={(e) => { e.stopPropagation(); onTogglePlay(); }}
        class="h-10 w-10 rounded-full text-white hover:bg-white/[0.08] active:bg-white/[0.14] flex items-center justify-center active:scale-90 transition-[background-color,transform]"
        aria-label={isPlaying ? 'Pause' : 'Play'}
        title={isPlaying ? 'Pause' : 'Play'}
      >
        {#if isBuffering}
          <div class="h-4 w-4 animate-spin rounded-full border-2 border-white/30 border-t-white"></div>
        {:else if isPlaying}
          <Icon name="pause" size={20} class="text-white" />
        {:else}
          <Icon name="play" size={20} class="text-white" />
        {/if}
      </button>
      <button
        type="button"
        onclick={(e) => { e.stopPropagation(); onNext(); }}
        class="h-10 w-10 rounded-full text-white/90 hover:bg-white/[0.08] active:bg-white/[0.14] flex items-center justify-center active:scale-90 transition-[background-color,transform]"
        aria-label="Next"
        title="Next"
      >
        <Icon name="skip-forward" size={19} class="text-current" />
      </button>
    </div>
  </div>
{/if}
