<script lang="ts">
  import type { TrackInfo, CustomPlaylist, ResolvedStream } from '../types';
  import Icon from './Icon.svelte';

  interface Props {
    recentTracks: TrackInfo[];
    likedTracks: TrackInfo[];
    playlists: CustomPlaylist[];
    downloadedCount: number;
    allTimeTopTracks?: (TrackInfo & { playCount: number })[];
    totalLifetimePlays?: number;
    userDisplayName?: string;
    stream?: ResolvedStream | null;
    onClose: () => void;
    onPlayTrack: (t: TrackInfo) => void;
  }

  let {
    recentTracks,
    likedTracks,
    playlists,
    downloadedCount,
    allTimeTopTracks = [],
    totalLifetimePlays = 0,
    userDisplayName = '',
    stream,
    onClose,
    onPlayTrack
  }: Props = $props();

  // Top artists frequency
  const topArtists = $derived.by(() => {
    const counts: Record<string, number> = {};
    for (const t of [...recentTracks, ...likedTracks]) {
      if (t.artist) {
        counts[t.artist] = (counts[t.artist] || 0) + 1;
      }
    }
    return Object.entries(counts)
      .sort((a, b) => b[1] - a[1])
      .slice(0, 5)
      .map(([name, count]) => ({ name, count }));
  });

  // Estimated listening minutes
  const totalMinutes = $derived.by(() => {
    let secs = 0;
    for (const t of recentTracks) {
      secs += t.duration_secs || 180;
    }
  return Math.round(secs / 60);
});

  // Stats for nerds: what actually reaches the speaker right now.
  const codecLabel = $derived.by(() => {
    if (!stream?.mime_hint) return 'unknown';
    const m = stream.mime_hint.match(/codecs="([^"]+)"/);
    return m ? m[1] : stream.mime_hint.split(';')[0];
  });
  const containerLabel = $derived(stream?.mime_hint ? stream.mime_hint.split(';')[0] : '-');
  const streamBitrateKbps = $derived(stream ? Math.round(stream.bitrate / 1000) : 0);
  const streamSizeMb = $derived(stream?.content_length ? (stream.content_length / 1024 / 1024).toFixed(1) : null);
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && onClose()} />

<!-- Backdrop -->
<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="fixed inset-0 z-[60] bg-black/80 backdrop-blur-md transition-opacity animate-in fade-in p-4 flex items-center justify-center select-none"
  onclick={onClose}
>
  <div
    class="flex flex-col w-full max-w-lg max-h-[85vh] rounded-3xl bg-[#101012] border border-white/10 shadow-2xl overflow-hidden text-white animate-menu-open"
    onclick={(e) => e.stopPropagation()}
  >
    <!-- Header -->
    <div class="flex items-center justify-between px-6 py-4 border-b border-white/[0.08] shrink-0 bg-white/[0.02]">
      <div class="flex items-center gap-3">
        <div class="h-10 w-10 rounded-2xl bg-white/[0.08] border border-white/[0.08] flex items-center justify-center text-white">
          <Icon name="barchart" size={20} />
        </div>
        <div>
          <h2 class="font-bold text-lg text-white">
            {userDisplayName ? `${userDisplayName}'s Listening Stats` : 'Listening Stats & Activity'}
          </h2>
          <p class="text-xs text-zinc-400">Your listening summary &amp; stream info</p>
        </div>
      </div>
      <button
        type="button"
        onclick={onClose}
        class="h-8 w-8 rounded-full bg-white/10 flex items-center justify-center text-zinc-400 hover:text-white"
      >
        <Icon name="x" size={16} />
      </button>
    </div>

    <!-- Content -->
    <div class="flex-1 overflow-y-auto p-5 space-y-5 no-scrollbar">
      <!-- 4 Quick Stats Cards -->
      <div class="grid grid-cols-2 gap-3">
        <div class="p-4 rounded-2xl bg-[#141416] border border-white/[0.06] space-y-1">
          <div class="text-xs text-zinc-400">Total Plays</div>
          <div class="text-2xl font-black text-white tabular-nums">{totalLifetimePlays.toLocaleString()} <span class="text-xs text-zinc-400 font-normal">• {totalMinutes}m</span></div>
        </div>

        <div class="p-4 rounded-2xl bg-[#141416] border border-white/[0.06] space-y-1">
          <div class="text-xs text-zinc-400">Liked Songs</div>
          <div class="text-2xl font-black text-white">{likedTracks.length}</div>
        </div>

        <div class="p-4 rounded-2xl bg-[#141416] border border-white/[0.06] space-y-1">
          <div class="text-xs text-zinc-400">Playlists</div>
          <div class="text-2xl font-black text-white">{playlists.length}</div>
        </div>

        <div class="p-4 rounded-2xl bg-[#141416] border border-white/[0.06] space-y-1">
          <div class="text-xs text-zinc-400">Offline Downloads</div>
          <div class="text-2xl font-bold tabular-nums text-white">{downloadedCount}</div>
        </div>
      </div>

      <!-- Stream Stats: codec / bitrate / size of the active stream -->
      {#if stream}
        <div class="space-y-3">
          <h3 class="text-sm font-bold text-white">Stream Stats</h3>
          <div class="grid grid-cols-2 gap-3">
            <div class="p-3 rounded-2xl bg-[#141416] border border-white/[0.06] space-y-0.5">
              <div class="text-[10px] uppercase tracking-wide text-zinc-500">Codec</div>
              <div class="text-xs font-mono font-bold text-white break-all">{codecLabel}</div>
            </div>
            <div class="p-3 rounded-2xl bg-[#141416] border border-white/[0.06] space-y-0.5">
              <div class="text-[10px] uppercase tracking-wide text-zinc-500">Bitrate</div>
              <div class="text-xs font-mono font-bold text-white">{streamBitrateKbps} kbps</div>
            </div>
            <div class="p-3 rounded-2xl bg-[#141416] border border-white/[0.06] space-y-0.5">
              <div class="text-[10px] uppercase tracking-wide text-zinc-500">Container</div>
              <div class="text-xs font-mono font-bold text-white">{containerLabel}</div>
            </div>
            <div class="p-3 rounded-2xl bg-[#141416] border border-white/[0.06] space-y-0.5">
              <div class="text-[10px] uppercase tracking-wide text-zinc-500">Itag</div>
              <div class="text-xs font-mono font-bold text-white">{stream.itag}</div>
            </div>
            {#if streamSizeMb}
            <div class="p-3 rounded-2xl bg-[#141416] border border-white/[0.06] space-y-0.5">
              <div class="text-[10px] uppercase tracking-wide text-zinc-500">Size</div>
              <div class="text-xs font-mono font-bold text-white">{streamSizeMb} MB</div>
            </div>
            {/if}
          </div>
        </div>
      {/if}

      <!-- All-Time Top Songs -->
      {#if allTimeTopTracks.length > 0}
        <div class="space-y-3">
          <div class="flex items-center justify-between">
            <h3 class="text-sm font-bold text-white">Your All-Time Top Songs</h3>
            <span class="text-[11px] font-mono tabular-nums text-zinc-400">{totalLifetimePlays.toLocaleString()} plays</span>
          </div>
          <div class="space-y-1.5">
            {#each allTimeTopTracks.slice(0, 8) as t, i (t.id)}
              <button
                type="button"
                onclick={() => { onPlayTrack(t); onClose(); }}
                class="flex w-full items-center gap-3 p-2 rounded-xl bg-[#141416] border border-white/[0.05] hover:bg-white/[0.08] transition-colors text-left"
              >
                <span class="w-5 text-center font-mono font-bold text-xs text-zinc-500 shrink-0 tabular-nums">#{i + 1}</span>
                <img src={t.thumbnail_url || ''} alt="" class="h-9 w-9 rounded-lg object-cover bg-neutral-900 shrink-0" />
                <div class="min-w-0 flex-1">
                  <div class="text-xs font-bold text-white truncate">{t.title}</div>
                  <div class="text-[11px] text-zinc-400 truncate">{t.artist}</div>
                </div>
                <span class="text-[11px] font-mono tabular-nums text-zinc-300 bg-white/[0.06] px-2 py-0.5 rounded-full shrink-0">{t.playCount}×</span>
              </button>
            {/each}
          </div>
        </div>
      {/if}

      <!-- Top Artists -->
      {#if topArtists.length > 0}
        <div class="space-y-3">
          <h3 class="text-sm font-bold text-white flex items-center gap-2">
            <span>Top Artists</span>
          </h3>
          <div class="space-y-2">
            {#each topArtists as a, i}
              <div class="flex items-center justify-between p-3 rounded-xl bg-[#141416] border border-white/[0.06]">
                <div class="flex items-center gap-3">
                  <span class="w-5 text-center font-mono font-bold text-xs text-zinc-500">#{i + 1}</span>
                  <span class="text-sm font-semibold text-white">{a.name}</span>
                </div>
                <span class="text-xs font-mono text-zinc-400">{a.count} plays</span>
              </div>
            {/each}
          </div>
        </div>
      {/if}

      <!-- Top Recent Tracks -->
      {#if recentTracks.length > 0}
        <div class="space-y-3">
          <h3 class="text-sm font-bold text-white">Recently Played</h3>
          <div class="space-y-1.5">
            {#each recentTracks.slice(0, 5) as t}
              <button
                type="button"
                onclick={() => { onPlayTrack(t); onClose(); }}
                class="flex w-full items-center gap-3 p-2 rounded-xl bg-[#141416] hover:bg-white/[0.08] transition-colors text-left"
              >
                <img src={t.thumbnail_url || ''} alt="" class="h-10 w-10 rounded-lg object-cover bg-neutral-900 shrink-0" />
                <div class="min-w-0 flex-1">
                  <div class="text-xs font-bold text-white truncate">{t.title}</div>
                  <div class="text-[11px] text-zinc-400 truncate">{t.artist}</div>
                </div>
                <Icon name="play" size={16} class="text-zinc-400 shrink-0 mr-1" />
              </button>
            {/each}
          </div>
        </div>
      {/if}
    </div>

    <!-- Footer -->
    <div class="p-4 border-t border-white/[0.08] bg-black/40 text-center">
      <button
        type="button"
        onclick={onClose}
        class="w-full py-2.5 rounded-full bg-white hover:bg-zinc-200 text-black font-semibold text-xs shadow-lg transition-colors"
      >
        Done
      </button>
    </div>
  </div>
</div>
