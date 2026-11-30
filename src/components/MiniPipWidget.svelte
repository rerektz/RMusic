<script lang="ts">
  import Icon from './Icon.svelte';
  import type { TrackInfo } from '../types';

  interface Props {
    isMiniPiP: boolean;
    currentTrack: TrackInfo | null;
    positionSecs: number;
    durationSecs: number;
    isPlaying: boolean;
    onToggleMiniPiP: () => void;
    onClose: () => void;
    onPrev: () => void;
    onTogglePlay: () => void;
    onNext: () => void;
  }

  let {
    isMiniPiP,
    currentTrack,
    positionSecs,
    durationSecs,
    isPlaying,
    onToggleMiniPiP,
    onClose,
    onPrev,
    onTogglePlay,
    onNext
  }: Props = $props();

  function formatTime(s: number): string {
    if (!s || isNaN(s) || s < 0) return '0:00';
    const m = Math.floor(s / 60);
    const sec = Math.floor(s % 60);
    return `${m}:${sec.toString().padStart(2, '0')}`;
  }
</script>

{#if isMiniPiP}
  <div data-tauri-drag-region class="group fixed inset-0 bg-black select-none z-[99] rounded-2xl overflow-hidden shadow-2xl ring-1 ring-white/[0.12]">
    <!-- Edge-to-Edge Artwork Backdrop -->
    {#if currentTrack?.thumbnail_url}
      <img src={currentTrack.thumbnail_url} alt="" class="absolute inset-0 w-full h-full object-cover" />
    {:else}
      <div class="absolute inset-0 bg-[#141416] flex items-center justify-center text-white/20">
        <Icon name="music" size={32} />
      </div>
    {/if}

    <!-- Subtle Persistent Bottom Readability Gradient & Hover Frosted Scrim -->
    <div class="absolute inset-0 bg-gradient-to-t from-black/90 via-black/30 to-black/55 opacity-90 group-hover:opacity-100 transition-opacity"></div>

    <div class="relative z-10 h-full flex flex-col justify-between p-3">
      <!-- Top Bar: Brand Wave & Window Controls -->
      <div class="flex items-center justify-between" data-tauri-drag-region="false">
        <div class="flex items-center gap-1.5 text-white/90">
          <Icon name="brand-wave" size={16} />
          <span class="text-[11px] font-bold tracking-tight">RMusic</span>
        </div>
        <div class="flex items-center gap-1">
          <button
            type="button"
            onclick={onToggleMiniPiP}
            class="h-6 w-6 rounded-full bg-black/45 hover:bg-white/20 text-white/80 hover:text-white flex items-center justify-center transition-colors"
            title="Restore Full Window"
          >
            <Icon name="maximize-2" size={12} />
          </button>
          <button
            type="button"
            onclick={onClose}
            class="h-6 w-6 rounded-full bg-black/45 hover:bg-red-500/80 text-white/80 hover:text-white flex items-center justify-center transition-colors"
            title="Close"
          >
            <Icon name="x" size={12} />
          </button>
        </div>
      </div>

      <!-- Bottom Overlay: Metadata + Bare White Transport + Hairline White Bar -->
      <div class="space-y-2" data-tauri-drag-region="false">
        <div class="flex items-center justify-between gap-2">
          <div class="min-w-0 flex-1" style="mask-image: linear-gradient(to right, black 85%, transparent 100%); -webkit-mask-image: linear-gradient(to right, black 85%, transparent 100%);">
            <p class="text-xs font-bold text-white whitespace-nowrap overflow-hidden leading-tight">{currentTrack?.title || 'Not Playing'}</p>
            <p class="text-[11px] text-white/65 truncate leading-tight mt-0.5">{currentTrack?.artist || 'RMusic'}</p>
          </div>

          <div class="flex items-center gap-1.5 shrink-0">
            <button type="button" onclick={onPrev} class="h-7 w-7 rounded-full flex items-center justify-center text-white/85 hover:text-white active:scale-90 transition-all" title="Prev">
              <Icon name="skip-back" size={16} />
            </button>
            <button type="button" onclick={onTogglePlay} class="h-8 w-8 rounded-full flex items-center justify-center text-white hover:scale-110 active:scale-90 transition-all" title={isPlaying ? 'Pause' : 'Play'}>
              {#if isPlaying}
                <Icon name="pause" size={22} class="text-white" />
              {:else}
                <Icon name="play" size={22} class="text-white" />
              {/if}
            </button>
            <button type="button" onclick={onNext} class="h-7 w-7 rounded-full flex items-center justify-center text-white/85 hover:text-white active:scale-90 transition-all" title="Next">
              <Icon name="skip-forward" size={16} />
            </button>
          </div>
        </div>

        <div class="flex items-center gap-2">
          <span class="text-[9px] font-mono text-white/55 tabular-nums">{formatTime(positionSecs)}</span>
          <div class="flex-1 h-[2.5px] bg-white/25 rounded-full overflow-hidden">
            <div class="h-full bg-white rounded-full transition-all" style="width: {durationSecs > 0 ? Math.min(100, (positionSecs / durationSecs) * 100) : 0}%"></div>
          </div>
          <span class="text-[9px] font-mono text-white/55 tabular-nums">{formatTime(durationSecs)}</span>
        </div>
      </div>
    </div>
  </div>
{/if}
