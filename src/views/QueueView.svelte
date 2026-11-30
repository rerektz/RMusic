<script lang="ts">
  import type { TrackInfo } from '../types';
  import Icon from '../components/Icon.svelte';

  interface Props {
    tracks: TrackInfo[];
    queueIndex: number;
    currentTrack: TrackInfo | null;
    isPlaying: boolean;
    isInfinity: boolean;
    isShuffled: boolean;
    repeatMode: 'off' | 'all' | 'one';
    onClearQueue: () => void;
    onSelectTrack: (index: number) => void;
    onRemoveQueueTrack: (index: number) => void;
    onMoveQueueTrack: (from: number, to: number) => void;
    onTrackMenu: (track: TrackInfo, e: MouseEvent) => void;
    onToggleInfinity: () => void;
    onToggleShuffle: () => void;
    onCycleRepeat: () => void;
    onOpenLyrics: () => void;
    onShowQueue: () => void;
  }

  let {
    tracks,
    queueIndex,
    currentTrack,
    isPlaying,
    isInfinity,
    isShuffled,
    repeatMode,
    onClearQueue,
    onSelectTrack,
    onRemoveQueueTrack,
    onMoveQueueTrack,
    onTrackMenu,
    onToggleInfinity,
    onToggleShuffle,
    onCycleRepeat,
    onOpenLyrics,
    onShowQueue
  }: Props = $props();

  function formatTime(seconds: number): string {
    if (!seconds || isNaN(seconds) || seconds < 0) return '0:00';
    const m = Math.floor(seconds / 60);
    const s = Math.floor(seconds % 60);
    return `${m}:${s < 10 ? '0' : ''}${s}`;
  }

  let draggedIndex = -1;
</script>

<div class="space-y-6 max-w-4xl mx-auto pb-10">
  <div class="flex items-center justify-between pb-3 border-b border-white/[0.08]">
    <div>
      <h2 class="text-2xl font-bold text-white tracking-tight">Queue</h2>
      <p class="text-xs text-white/50 mt-0.5">Manage what is playing now and coming up next</p>
    </div>
    {#if tracks.length > 1}
      <button
        type="button"
         onclick={onClearQueue}
         aria-label="Clear all tracks from queue"
        class="rounded-full bg-white/10 hover:bg-white/20 px-4 py-1.5 text-xs font-semibold text-white transition-all active:scale-95 border border-white/10"
      >
        Clear Queue
      </button>
    {/if}
  </div>

  <!-- NOW PLAYING SECTION -->
  <section class="space-y-3">
    <h3 class="text-xs font-bold uppercase tracking-wider text-zinc-400">Now Playing</h3>
    {#if currentTrack}
      <div class="flex items-center justify-between p-4 rounded-2xl bg-[#141416] border border-white/[0.08] shadow-lg">
        <div class="flex items-center gap-4 min-w-0 flex-1 mr-4">
          <div class="relative shrink-0">
            <img src={currentTrack.thumbnail_url} alt="" class="h-12 w-12 rounded-xl object-cover bg-neutral-900 shadow-md" />
            {#if isPlaying}
              <div class="absolute inset-0 bg-black/45 rounded-xl flex items-center justify-center gap-0.5">
                <span class="w-1 h-3 bg-white animate-pulse rounded-full"></span>
                <span class="w-1 h-4 bg-white animate-pulse rounded-full delay-75"></span>
                <span class="w-1 h-2 bg-white animate-pulse rounded-full delay-150"></span>
              </div>
            {/if}
          </div>
          <div class="min-w-0">
            <h4 class="truncate text-sm font-bold text-white">{currentTrack.title}</h4>
            <p class="truncate text-xs text-white/60 mt-0.5">{currentTrack.artist}</p>
          </div>
        </div>
        <div class="flex items-center gap-3">
          <span class="text-xs text-zinc-400 font-mono">{formatTime(currentTrack.duration_secs)}</span>
        </div>
      </div>
    {:else}
      <div class="p-6 rounded-2xl bg-[#141416] border border-white/[0.06] text-center text-sm text-zinc-400">
        No track currently playing
      </div>
    {/if}
  </section>

  <!-- AUTOPLAY SECTION -->
  <section class="space-y-3">
    <div class="flex items-center justify-between p-4 rounded-2xl bg-[#141416] border border-white/[0.08] shadow-lg">
      <div class="flex items-center gap-4 min-w-0 flex-1">
        <button
          type="button"
          onclick={onToggleInfinity}
          class="h-11 w-11 rounded-2xl flex items-center justify-center shrink-0 transition-all {isInfinity ? 'bg-white text-black shadow-md' : 'bg-white/10 text-zinc-400 hover:text-white'}"
          title={isInfinity ? 'AutoPlay Enabled (Click to disable)' : 'AutoPlay Disabled (Click to enable)'}
          aria-label="Toggle AutoPlay"
        >
          <span class="text-lg font-black">∞</span>
        </button>
        <div class="min-w-0">
          <div class="flex items-center gap-2">
            <h4 class="text-sm font-bold text-white truncate">AutoPlay</h4>
            {#if isInfinity}
              <span class="px-2 py-0.5 rounded-full bg-white/[0.14] text-white text-[9px] font-bold uppercase tracking-wider shrink-0">Active</span>
            {/if}
          </div>
          <p class="truncate text-xs text-zinc-400 mt-0.5">Similar music, selected to play next</p>
        </div>
      </div>
      <button
        type="button"
        onclick={onToggleInfinity}
        class="h-7 w-12 rounded-full relative transition-colors {isInfinity ? 'bg-[#30d158]' : 'bg-[#39393d]'}"
        role="switch"
        aria-checked={isInfinity}
        aria-label="Toggle AutoPlay"
        title="Toggle AutoPlay"
      >
        <span class="absolute top-0.5 h-6 w-6 rounded-full bg-white shadow transition-all {isInfinity ? 'left-[22px]' : 'left-0.5'}"></span>
      </button>
    </div>
  </section>

  <!-- UP NEXT SECTION -->
  <section class="space-y-3">
    <div class="flex items-center justify-between">
      <h3 class="text-xs font-bold uppercase tracking-wider text-zinc-400">
        Up Next ({Math.max(0, tracks.length - queueIndex - 1)})
      </h3>
    </div>

    {#if tracks.length <= queueIndex + 1}
      <div class="py-12 px-6 rounded-2xl bg-white/[0.02] border border-dashed border-white/10 text-center space-y-2">
        <div class="h-10 w-10 mx-auto rounded-full bg-white/5 flex items-center justify-center text-white/30">
          <svg class="h-5 w-5" fill="none" stroke="currentColor" stroke-width="2" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" d="M9 19V6l12-3v13M9 19c0 1.105-1.343 2-3 2s-3-.895-3-2 1.343-2 3-2 3 .895 3 2zm12-3c0 1.105-1.343 2-3 2s-3-.895-3-2 1.343-2 3-2 3 .895 3 2zM9 10l12-3"/></svg>
        </div>
        <p class="text-sm font-semibold text-white/60">Queue is empty</p>
        <p class="text-xs text-zinc-400 max-w-sm mx-auto">
          Tap the menu (⋮) on any track and choose "Play Next" or "Add to Queue" to build your lineup.
        </p>
      </div>
    {:else}
      <div class="divide-y divide-white/[0.04]">
        {#each tracks.slice(queueIndex + 1) as t, offset}
          {@const actualIdx = queueIndex + 1 + offset}
          <div
            role="button"
            tabindex="0"
            onclick={() => onSelectTrack(actualIdx)}
            oncontextmenu={(e) => onTrackMenu(t, e)}
            draggable="true"
            ondragstart={() => (draggedIndex = actualIdx)}
            ondragover={(e) => e.preventDefault()}
            ondrop={(e) => { e.preventDefault(); onMoveQueueTrack(draggedIndex, actualIdx); draggedIndex = -1; }}
            onkeydown={(e) => {
              if (e.key === 'Enter') { onSelectTrack(actualIdx); return; }
              if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
                e.preventDefault();
                const container = e.currentTarget.parentElement as HTMLElement | null;
                if (!container) return;
                const rows = Array.from(container.children) as HTMLElement[];
                const i = rows.indexOf(e.currentTarget as HTMLElement);
                const next = e.key === 'ArrowDown' ? Math.min(i + 1, rows.length - 1) : Math.max(i - 1, 0);
                rows[next]?.focus();
              }
            }}
            class="group flex items-center justify-between p-3 rounded-2xl hover:bg-white/[0.06] transition-all cursor-pointer"
          >
            <div class="flex items-center gap-3.5 min-w-0 flex-1 mr-3">
              <span class="w-5 text-center text-zinc-500 shrink-0 select-none cursor-grab active:cursor-grabbing" title="Drag to reorder" aria-label="Drag handle">
                <svg class="w-4 h-4 mx-auto" fill="currentColor" viewBox="0 0 24 24"><circle cx="9" cy="6" r="1.5"/><circle cx="15" cy="6" r="1.5"/><circle cx="9" cy="12" r="1.5"/><circle cx="15" cy="12" r="1.5"/><circle cx="9" cy="18" r="1.5"/><circle cx="15" cy="18" r="1.5"/></svg>
              </span>
              <span class="w-5 text-xs text-zinc-500 text-center font-mono shrink-0 select-none">{offset + 1}</span>
              <img src={t.thumbnail_url} alt="" loading="lazy" decoding="async" class="h-10 w-10 rounded-xl object-cover bg-neutral-900 shrink-0" />
              <div class="min-w-0 flex-1">
                <h4 class="truncate text-sm font-semibold text-white group-hover:text-zinc-200 transition-colors">{t.title}</h4>
                <p class="truncate text-xs text-white/50 mt-0.5">{t.artist}</p>
              </div>
            </div>
            <div class="flex items-center gap-3 shrink-0">
              <span class="text-xs text-zinc-400 font-mono">{formatTime(t.duration_secs)}</span>
              <button
                type="button"
                onclick={(e) => { e.stopPropagation(); onRemoveQueueTrack(actualIdx); }}
                 class="p-1.5 rounded-lg text-zinc-400 hover:text-red-400 hover:bg-red-500/10 transition-colors opacity-100 md:opacity-0 md:group-hover:opacity-100"
                 title="Remove from queue"
                 aria-label={`Remove ${t.title} from queue`}
              >
                <svg class="h-4 w-4" fill="none" stroke="currentColor" stroke-width="2" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" d="M6 18L18 6M6 6l12 12"/></svg>
              </button>
            </div>
          </div>
        {/each}
      </div>
    {/if}
  </section>

  <!-- 5-BOTTOM MODE DOCK -->
  <section class="sticky bottom-4 pt-2">
    <div class="flex items-center justify-around max-w-sm mx-auto px-4 py-2.5 rounded-3xl bg-black/60 backdrop-blur-2xl border border-white/10 shadow-2xl">
      <button
        type="button"
        onclick={onOpenLyrics}
        class="flex flex-col items-center gap-0.5 p-2 rounded-xl active:scale-90 transition-transform text-zinc-400 hover:text-white"
        title="Lyrics"
        aria-label="Lyrics"
      >
        <Icon name="lyrics" class="h-5 w-5" />
        <span class="text-[9px] font-semibold">Lyrics</span>
      </button>

      <button
        type="button"
        onclick={onToggleShuffle}
        class="flex flex-col items-center gap-0.5 p-2 rounded-xl active:scale-90 transition-transform {isShuffled ? 'text-white bg-white/[0.14]' : 'text-zinc-400 hover:text-white'}"
        title="Shuffle"
        aria-label="Shuffle"
      >
        <Icon name="shuffle" class="h-5 w-5" />
        <span class="text-[9px] font-semibold">Shuffle</span>
      </button>

      <button
        type="button"
        onclick={onCycleRepeat}
        class="flex flex-col items-center gap-0.5 p-2 rounded-xl active:scale-90 transition-transform {repeatMode !== 'off' ? 'text-white bg-white/[0.14]' : 'text-zinc-400 hover:text-white'}"
        title="Repeat"
        aria-label="Repeat"
      >
        <Icon name="repeat" class="h-5 w-5" />
        <span class="text-[9px] font-semibold">Repeat</span>
      </button>

      <button
        type="button"
        onclick={onToggleInfinity}
        class="flex flex-col items-center gap-0.5 p-2 rounded-xl active:scale-90 transition-transform {isInfinity ? 'text-white' : 'text-zinc-400 hover:text-white'}"
        title="AutoPlay"
        aria-label="AutoPlay"
      >
        <span class="text-lg font-black leading-none">∞</span>
        <span class="text-[9px] font-semibold">AutoPlay</span>
      </button>

      <button
        type="button"
        onclick={onShowQueue}
        class="flex flex-col items-center gap-0.5 p-2 rounded-xl active:scale-90 transition-transform text-white"
        title="Queue"
        aria-label="Queue"
      >
        <Icon name="queue" class="h-5 w-5" />
        <span class="text-[9px] font-semibold">Queue</span>
      </button>
    </div>
  </section>
</div>
