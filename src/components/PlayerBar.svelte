<script lang="ts">
  import Icon from './Icon.svelte';
  import type { TrackInfo, DownloadedTrackInfo } from '../types';
  import type { ConnectDevice, ConnectStatus } from '../lib/rmusicConnect';

  interface ActiveDownload {
    video_id: string;
    title?: string;
    progress_percent: number;
    speed_kbps: number;
  }

  interface Props {
    currentTrack: TrackInfo | null;
    isPlaying: boolean;
    isBuffering: boolean;
    positionSecs: number;
    isScrubbing?: boolean;
    durationSecs: number;
    volume: number;
    isLiked: boolean;
    downloadedTracks: DownloadedTrackInfo[];
    activeDownloads: ActiveDownload[];
    shuffleMode: string;
    repeatMode: string;
    showLyricsPanel: boolean;
    rightDrawerTab: 'now_playing' | 'lyrics' | 'queue' | 'history';
    sleepTimerMinutes: number | null;
    onOpenZenPlayer: () => void;
    onNavigateToArtist: (artist: string, artistId?: string | null) => void;
    onToggleLike: () => void;
    onTriggerDownload: (track: TrackInfo, e: MouseEvent) => void;
    onCycleShuffleMode: () => void;
    onPrev: () => void;
    onTogglePlay: () => void;
    onNext: () => void;
    onCycleRepeat: () => void;
    onSeek: (secs: number) => void;
    onVolumeChange: (newVol: number) => void;
    onToggleNowPlayingDrawer?: () => void;
    onToggleLyricsDrawer: () => void;
    onToggleQueueDrawer: () => void;
    onOpenAudioFx?: () => void;
    onOpenSleepTimer?: () => void;
    isDspActive?: boolean;
    isCloudLoggedIn?: boolean;
    connectStatus?: ConnectStatus;
    myDevice?: { deviceId: string; deviceName: string; deviceType: 'desktop' | 'mobile' };
    connectDevices?: ConnectDevice[];
    remoteTargetDeviceId?: string | null;
    onSelectRemoteDevice?: (device: ConnectDevice) => void;
    onSelectLocalDevice?: () => void;
    onOpenCloudLogin?: () => void;
  }

  let {
    currentTrack,
    isPlaying,
    isBuffering,
    positionSecs = $bindable(0),
    isScrubbing = $bindable(false),
    durationSecs,
    volume,
    isLiked,
    downloadedTracks,
    activeDownloads,
    shuffleMode,
    repeatMode,
    showLyricsPanel,
    rightDrawerTab,
    onOpenZenPlayer,
    onNavigateToArtist,
    onToggleLike,
    onTriggerDownload,
    onCycleShuffleMode,
    onPrev,
    onTogglePlay,
    onNext,
    onCycleRepeat,
    onSeek,
    onVolumeChange,
    onToggleNowPlayingDrawer,
    onToggleLyricsDrawer,
    onToggleQueueDrawer,
    onOpenAudioFx,
    onOpenSleepTimer,
    isDspActive = false,
    sleepTimerMinutes = null,
    isCloudLoggedIn = false,
    connectStatus = 'disconnected',
    myDevice,
    connectDevices = [],
    remoteTargetDeviceId = null,
    onSelectRemoteDevice,
    onSelectLocalDevice,
    onOpenCloudLogin,
  }: Props = $props();

  let scrubPos = $state(0);
  let isHoveringSeek = $state(false);
  let seekHoverPct = $state(0);
  let showMoreMenu = $state(false);
  let showDevicesMenu = $state(false);

  let seekPct = $derived(
    durationSecs > 0
      ? Math.min(100, Math.max(0, ((isScrubbing ? scrubPos : positionSecs) / durationSecs) * 100))
      : 0
  );

  function formatTime(s: number): string {
    if (!s || isNaN(s) || s < 0) return '0:00';
    const m = Math.floor(s / 60);
    const sec = Math.floor(s % 60);
    return `${m}:${sec.toString().padStart(2, '0')}`;
  }

  function formatTimeRemaining(pos: number, dur: number): string {
    if (!dur || isNaN(dur) || dur <= 0) return '0:00';
    const rem = Math.max(0, dur - pos);
    const m = Math.floor(rem / 60);
    const sec = Math.floor(rem % 60);
    return `-${m}:${sec.toString().padStart(2, '0')}`;
  }
</script>

<footer
  class="hidden md:flex absolute bottom-3 left-1/2 -translate-x-1/2 w-[calc(100%-2.5rem)] max-w-[1000px] h-[66px] rounded-[18px] bc-glass-dock px-4 py-1.5 items-center justify-between gap-3.5 z-50 select-none"
  onwheel={(e) => {
    if ((e.target as HTMLElement).tagName !== 'INPUT') {
      e.preventDefault();
      const delta = e.deltaY < 0 ? 0.04 : -0.04;
      const newVol = Math.max(0, Math.min(1, volume + delta));
      onVolumeChange(newVol);
    }
  }}
>
  <!-- Ambient glow lives on its own layer so it never overrides .bc-glass-dock's dark base -->
  <div
    class="pointer-events-none absolute inset-0 rounded-[inherit] overflow-hidden -z-10"
    style="background: radial-gradient(ellipse 42% 150% at 6% 50%, var(--ambient-glow, rgba(45, 212, 191, 0.16)) 0%, transparent 70%); opacity: 0.75;"
    aria-hidden="true"
  ></div>

  <!-- COLUMN 1: NOW PLAYING TRACK INFO -->
  <div class="w-[30%] min-w-[180px] max-w-[300px] flex items-center gap-3 shrink">
    {#if currentTrack}
      <div
        role="button"
        tabindex="0"
        class="relative group w-11 h-11 rounded-lg overflow-hidden bg-neutral-900 shrink-0 shadow cursor-pointer hover:opacity-90 transition-opacity ring-1 ring-inset ring-white/[0.08]"
        onclick={onOpenZenPlayer}
        onkeydown={(e) => e.key === 'Enter' && onOpenZenPlayer()}
        title="Open Full Screen (F)"
      >
        {#key currentTrack.id}
          {#if currentTrack.thumbnail_url}
            <img
              src={currentTrack.thumbnail_url}
              alt=""
              onerror={(e) => { (e.currentTarget as HTMLElement).style.display = 'none'; }}
              class="h-full w-full object-cover transition-transform animate-cover-swap"
            />
          {/if}
        {/key}
        <div class="absolute inset-0 bg-neutral-900 flex items-center justify-center text-muted-fg/80 -z-10">
          <Icon name="music" size={16} />
        </div>
        <div class="absolute inset-0 bg-black/40 opacity-0 group-hover:opacity-100 flex items-center justify-center transition-opacity text-white">
          <Icon name="maximize-2" size={12} />
        </div>
      </div>
      <div class="min-w-0 flex-1">
        <button
          type="button"
          class="truncate text-left text-sm font-semibold text-white hover:underline block leading-tight w-full"
          onclick={onOpenZenPlayer}
          title={currentTrack.title}
        >
          {currentTrack.title}
        </button>
        <button
          type="button"
          onclick={() => onNavigateToArtist(currentTrack!.artist, currentTrack!.artist_id)}
          class="truncate text-xs text-white/75 hover:text-white hover:underline transition-colors block text-left leading-tight mt-0.5 w-full"
          title="View Artist"
        >
          {currentTrack.artist}
        </button>
      </div>
      <button
        type="button"
        onclick={onToggleLike}
        class="w-7 h-7 rounded-full hover:bg-white/[0.1] active:scale-90 flex items-center justify-center transition-[background-color,color,transform] shrink-0 {isLiked ? 'bg-white/[0.08]' : 'text-white/70 hover:text-white'}"
        style={isLiked ? 'color: var(--accent-primary, #2dd4bf)' : ''}
        title={isLiked ? 'Remove from Favorites' : 'Save to Favorites'}
        aria-label={isLiked ? 'Remove from Favorites' : 'Save to Favorites'}
      >
        <Icon name="heart" size={15} filled={isLiked} class="text-current" />
      </button>
    {:else}
      <div class="flex items-center gap-2.5">
        <div class="w-11 h-11 rounded-lg bg-white/5 flex items-center justify-center text-white/20">
          <Icon name="music" size={16} />
        </div>
        <span class="text-xs text-muted-fg">Not Playing</span>
      </div>
    {/if}
  </div>

  <!-- COLUMN 2: CENTER CONTROLS & TIMELINE SCRUBBER -->
  <div class="flex-1 max-w-[440px] flex flex-col items-center justify-center gap-1 min-w-0 px-2">
    <!-- Control Buttons Row -->
    <div class="flex items-center gap-4">
      <!-- Shuffle -->
      <button
        type="button"
        onclick={onCycleShuffleMode}
        class="transition-[background-color,color,transform] active:scale-90 relative p-1.5 rounded-full {shuffleMode !== 'off' ? 'bg-white/[0.1]' : 'text-white/70 hover:text-white hover:bg-white/[0.08]'}"
        style={shuffleMode !== 'off' ? 'color: var(--accent-primary, #2dd4bf);' : ''}
        title={shuffleMode === 'enhanced' ? 'Enhanced AI Shuffle' : shuffleMode === 'smart' ? 'Smart Shuffle' : 'Shuffle Off'}
        aria-label={shuffleMode === 'enhanced' ? 'Enhanced AI Shuffle' : shuffleMode === 'smart' ? 'Smart Shuffle' : 'Shuffle Off'}
      >
        <Icon name="shuffle" size={14} />
        {#if shuffleMode === 'enhanced'}
          <span class="absolute -top-1 -right-1 h-3 w-3" style="color: var(--accent-primary, #2dd4bf);"><Icon name="sparkles" size={10} /></span>
        {:else if shuffleMode === 'smart'}
          <span class="absolute bottom-0.5 right-0.5 w-1 h-1 rounded-full" style="background-color: var(--accent-primary, #2dd4bf);"></span>
        {/if}
      </button>

      <!-- Previous -->
      <button
        type="button"
        onclick={onPrev}
        class="h-8 w-8 rounded-full flex items-center justify-center text-white/75 hover:text-white hover:bg-white/[0.07] active:scale-90 transition-[background-color,color,transform]"
        title="Previous"
        aria-label="Previous"
      >
        <Icon name="skip-back" size={16} />
      </button>

      <!-- RMusic Sculpted Play/Pause Disc -->
      <button
        type="button"
        onclick={onTogglePlay}
        class="rm-btn-play w-9 h-9 rounded-full flex items-center justify-center shrink-0 cursor-pointer"
        title={isPlaying ? 'Pause' : 'Play'}
        aria-label={isPlaying ? 'Pause' : 'Play'}
      >
        {#if isBuffering}
          <div class="h-3.5 w-3.5 animate-spin rounded-full border-2 border-black/25 border-t-black"></div>
        {:else if isPlaying}
          <Icon name="pause" size={16} class="text-current" />
        {:else}
          <Icon name="play" size={16} class="text-current" />
        {/if}
      </button>

      <!-- Next -->
      <button
        type="button"
        onclick={onNext}
        class="h-8 w-8 rounded-full flex items-center justify-center text-white/75 hover:text-white hover:bg-white/[0.07] active:scale-90 transition-[background-color,color,transform]"
        title="Next"
        aria-label="Next"
      >
        <Icon name="skip-forward" size={16} />
      </button>

      <!-- Repeat -->
      <button
        type="button"
        onclick={onCycleRepeat}
        class="transition-[background-color,color,transform] active:scale-90 relative p-1.5 rounded-full {repeatMode !== 'off' ? 'bg-white/[0.1]' : 'text-white/70 hover:text-white hover:bg-white/[0.08]'}"
        style={repeatMode !== 'off' ? 'color: var(--accent-primary, #2dd4bf);' : ''}
        title={repeatMode === 'one' ? 'Repeat One' : repeatMode === 'all' ? 'Repeat All' : 'Repeat Off'}
        aria-label={repeatMode === 'one' ? 'Repeat One' : repeatMode === 'all' ? 'Repeat All' : 'Repeat Off'}
      >
        <Icon name="repeat" size={14} />
        {#if repeatMode === 'one'}
          <span class="absolute -top-0.5 -right-0.5 text-[9px] font-black rounded-full w-3.5 h-3.5 flex items-center justify-center" style="background-color: var(--accent-primary, #2dd4bf); color: var(--accent-on, #04211d);">1</span>
        {/if}
      </button>
    </div>

    <!-- RMusic Hairline Seekbar Row with Negative Remaining Time (-3:40) -->
    <div class="w-full flex items-center gap-2">
      <span class="text-[10.5px] font-mono tabular-nums text-white/75 w-8 text-right shrink-0 select-none">{formatTime(isScrubbing ? scrubPos : positionSecs)}</span>
      <div
        class="relative flex-1 h-3 flex items-center group cursor-pointer"
        onmousemove={(e) => {
          const rect = e.currentTarget.getBoundingClientRect();
          seekHoverPct = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
          isHoveringSeek = true;
        }}
        onmouseleave={() => { isHoveringSeek = false; }}
        role="slider"
        aria-label="Seek track position"
        aria-valuenow={isScrubbing ? scrubPos : positionSecs}
        aria-valuemin={0}
        aria-valuemax={durationSecs}
        tabindex={0}
        onkeydown={(e) => {
          if (e.key === 'ArrowRight') onSeek(Math.min(durationSecs, positionSecs + 5));
          else if (e.key === 'ArrowLeft') onSeek(Math.max(0, positionSecs - 5));
        }}
      >
        <!-- Floating Timestamp Tooltip Pill -->
        {#if isHoveringSeek && durationSecs > 0}
          <div
            class="absolute -top-7 -translate-x-1/2 px-2 py-0.5 rounded-md bg-dock border border-white/20 text-[10px] font-mono text-white shadow-xl pointer-events-none z-30"
            style="left: {seekHoverPct * 100}%;"
          >
            {formatTime(seekHoverPct * durationSecs)}
          </div>
        {/if}
        <div class="w-full h-[3.5px] group-hover:h-1.5 rounded-full bg-white/25 relative transition-[height] duration-150 overflow-hidden">
          <div
            class="absolute left-0 top-0 bottom-0 rounded-full"
            style="width: {seekPct}%; background-color: var(--accent-primary, #2dd4bf);"
          ></div>
        </div>
        <div
          class="pointer-events-none absolute top-1/2 -translate-y-1/2 -translate-x-1/2 w-2.5 h-2.5 rounded-full shadow opacity-75 group-hover:opacity-100 group-hover:scale-110 transition-[opacity,transform] duration-150 ring-2 ring-black/40"
          style="left: {seekPct}%; background-color: var(--accent-primary, #2dd4bf);"
        ></div>
        <input
          type="range"
          min="0"
          max={durationSecs || 100}
          step="0.5"
          value={isScrubbing ? scrubPos : positionSecs}
          onpointerdown={(e) => {
            isScrubbing = true;
            scrubPos = parseFloat((e.target as HTMLInputElement).value);
          }}
          onpointerup={(e) => {
            isScrubbing = false;
            onSeek(parseFloat((e.target as HTMLInputElement).value));
          }}
          oninput={(e) => {
            isScrubbing = true;
            scrubPos = parseFloat((e.target as HTMLInputElement).value);
          }}
          onchange={(e) => {
            isScrubbing = false;
            onSeek(parseFloat((e.target as HTMLInputElement).value));
          }}
          class="absolute inset-0 w-full h-full opacity-0 cursor-pointer z-10"
        />
      </div>
      <span class="text-[10.5px] font-mono tabular-nums text-white/75 w-8 text-left shrink-0 select-none">{formatTimeRemaining(isScrubbing ? scrubPos : positionSecs, durationSecs)}</span>
    </div>
  </div>

  <!-- COLUMN 3: STREAMLINED UTILITY CONTROLS (RIGHT) -->
  <div class="w-[26%] min-w-[200px] flex items-center justify-end gap-1.5 shrink-0 relative">
    <!-- Lyrics Drawer Toggle -->
    <button
      type="button"
      onclick={onToggleLyricsDrawer}
      class="p-1.5 rounded-lg transition-[background-color,color,transform] active:scale-90 {showLyricsPanel && rightDrawerTab === 'lyrics' ? 'text-white bg-white/[0.16]' : 'text-white/75 hover:text-white hover:bg-white/[0.08]'}"
      title="Lyrics"
      aria-label="Lyrics"
    >
      <Icon name="lyrics" size={15} />
    </button>

    <!-- Up Next Queue Drawer Toggle -->
    <button
      type="button"
      onclick={onToggleQueueDrawer}
      class="p-1.5 rounded-lg transition-[background-color,color,transform] active:scale-90 {showLyricsPanel && rightDrawerTab === 'queue' ? 'text-white bg-white/[0.16]' : 'text-white/75 hover:text-white hover:bg-white/[0.08]'}"
      title="Up Next Queue"
      aria-label="Up Next Queue"
    >
      <Icon name="queue" size={15} />
    </button>

    <!-- Device/Cast popup → perangkat online (RMusic Connect), kompak ala Spotify -->
    <div class="relative">
      <button
        type="button"
        onclick={(e) => { e.stopPropagation(); showDevicesMenu = !showDevicesMenu; showMoreMenu = false; }}
        class="p-1.5 rounded-lg transition-[background-color,color,transform] active:scale-90 {showDevicesMenu ? 'text-white bg-white/[0.16]' : 'text-white/75 hover:text-white hover:bg-white/[0.08]'}"
        title="Perangkat / Connect"
        aria-label="Perangkat"
        aria-expanded={showDevicesMenu}
      >
        <Icon name="devices" size={15} />
      </button>

      {#if showDevicesMenu}
        <button
          type="button"
          class="fixed inset-0 z-40 bg-transparent border-none outline-none cursor-default"
          onclick={() => (showDevicesMenu = false)}
          aria-label="Close devices popup"
          tabindex="-1"
        ></button>

        <div
          class="absolute right-0 bottom-full mb-2 w-64 py-1.5 rounded-xl popup-shell z-50 animate-menu-open"
          role="menu"
        >
          <!-- Muted single-row header: nama + status, tanpa chip -->
          <div class="flex items-center justify-between px-3.5 pb-1.5">
            <span class="text-[11px] font-medium text-muted-fg">Perangkat</span>
            {#if isCloudLoggedIn}
              <span class="text-[10px] font-normal text-cast/90">Online</span>
            {:else}
              <span class="text-[10px] font-normal text-muted-fg/70">Offline</span>
            {/if}
          </div>
          <div class="h-px bg-white/[0.06] mb-1"></div>

          <!-- Perangkat ini -->
          <button
            type="button"
            role="menuitemradio"
            aria-checked={!remoteTargetDeviceId}
            onclick={() => { showDevicesMenu = false; onSelectLocalDevice?.(); }}
            class="w-full flex items-center gap-2.5 px-3.5 py-[7px] text-xs font-medium transition-colors {!remoteTargetDeviceId ? 'text-white' : 'text-white/75 hover:text-white hover:bg-white/[0.06]'}"
          >
            <Icon name={myDevice?.deviceType === 'mobile' ? 'smartphone' : 'devices'} size={14} class={!remoteTargetDeviceId ? 'text-white' : 'text-muted-fg/80'} />
            <span class="flex-1 truncate">{myDevice?.deviceName || 'Perangkat Ini'}</span>
            {#if !remoteTargetDeviceId}
              <Icon name="check" size={13} class="text-cast shrink-0" />
            {/if}
          </button>

          {#if !isCloudLoggedIn}
            <div class="flex items-center gap-2 px-3.5 pt-1 pb-0.5">
              <span class="text-[11px] text-muted-fg leading-snug">Masuk RMusic Cloud untuk cast ke perangkat lain.</span>
              {#if onOpenCloudLogin}
                <button
                  type="button"
                  role="menuitem"
                  onclick={() => { showDevicesMenu = false; onOpenCloudLogin?.(); }}
                  class="shrink-0 text-[11px] font-semibold text-white hover:underline underline-offset-2 cursor-pointer"
                >
                  Masuk
                </button>
              {/if}
            </div>
          {:else if connectDevices.filter((d) => !myDevice || d.deviceId !== myDevice.deviceId).length === 0}
            <div class="px-3.5 pt-1 text-[11px] text-muted-fg">Belum ada perangkat lain yang online.</div>
          {:else}
            <div class="pt-0.5">
              {#each connectDevices.filter((d) => !myDevice || d.deviceId !== myDevice.deviceId) as dev}
                {@const isTarget = remoteTargetDeviceId === dev.deviceId}
                <button
                  type="button"
                  role="menuitemradio"
                  aria-checked={isTarget}
                  onclick={() => { showDevicesMenu = false; onSelectRemoteDevice?.(dev); }}
                  class="w-full flex items-center gap-2.5 px-3.5 py-[7px] rounded-lg text-xs transition-colors {isTarget ? 'text-white bg-white/[0.07]' : 'text-white/75 hover:text-white hover:bg-white/[0.05]'}"
                >
                  <Icon name={dev.deviceType === 'mobile' ? 'smartphone' : 'devices'} size={14} class={isTarget ? 'text-white' : 'text-muted-fg/80'} />
                  <span class="flex-1 min-w-0">
                    <span class="block truncate font-medium">{dev.deviceName}</span>
                    <span class="block text-[10px] text-muted-fg/80 truncate">{dev.trackTitle ? `${dev.isPlaying ? 'Memutar' : 'Dijeda'} · ${dev.trackTitle}` : 'Online · Siap diputar'}</span>
                  </span>
                  {#if isTarget}
                    <Icon name="check" size={13} class="text-cast shrink-0" />
                  {/if}
                </button>
              {/each}
            </div>
          {/if}
        </div>
      {/if}
    </div>

    <!-- More Options Menu (Audio FX, Sleep Timer, Download, Full Screen) -->
    <div class="relative">
      <button
        type="button"
        onclick={(e) => { e.stopPropagation(); showMoreMenu = !showMoreMenu; }}
        class="p-1.5 rounded-lg transition-[background-color,color,transform] active:scale-90 relative {showMoreMenu ? 'text-white bg-white/[0.16]' : 'text-white/75 hover:text-white hover:bg-white/[0.08]'}"
        title="More Options (EQ, Sleep Timer, Download)"
        aria-label="More Options"
      >
        <Icon name="more-horizontal" size={15} />
        {#if sleepTimerMinutes}
          <span class="absolute top-1 right-1 w-1.5 h-1.5 rounded-full bg-amber-400 animate-pulse"></span>
        {/if}
      </button>

      {#if showMoreMenu}
        <button
          type="button"
          class="fixed inset-0 z-40 bg-transparent border-none outline-none cursor-default"
          onclick={() => (showMoreMenu = false)}
          aria-label="Close options menu"
        ></button>

        <div class="absolute right-0 bottom-full mb-3 w-56 rounded-2xl popup-shell p-1.5 z-50 animate-menu-open">
          {#if onOpenAudioFx}
            <button
              type="button"
              onclick={() => { showMoreMenu = false; onOpenAudioFx?.(); }}
              class="w-full flex items-center justify-between gap-2.5 px-3 py-2 rounded-xl text-xs font-medium text-white/85 hover:text-white hover:bg-white/[0.08] transition-colors"
            >
              <div class="flex items-center gap-2.5">
                <Icon name="sliders" size={14} class={isDspActive ? 'text-white' : 'text-muted-fg'} />
                <span>Equalizer &amp; DSP</span>
              </div>
              {#if isDspActive}
                <span class="h-1.5 w-1.5 rounded-full" style="background-color: var(--accent-primary, #ffffff);"></span>
              {/if}
            </button>
          {/if}

          {#if onOpenSleepTimer}
            <button
              type="button"
              onclick={() => { showMoreMenu = false; onOpenSleepTimer?.(); }}
              class="w-full flex items-center justify-between gap-2.5 px-3 py-2 rounded-xl text-xs font-medium text-white/85 hover:text-white hover:bg-white/[0.08] transition-colors"
            >
              <div class="flex items-center gap-2.5">
                <Icon name="moon" size={14} class={sleepTimerMinutes ? 'text-amber-400' : 'text-muted-fg'} />
                <span>Sleep Timer</span>
              </div>
              {#if sleepTimerMinutes}
                <span class="text-[10px] font-mono tabular-nums px-1.5 py-0.5 rounded-full bg-amber-400/15 text-amber-300">
                  {sleepTimerMinutes === -1 ? 'End' : `${sleepTimerMinutes}m`}
                </span>
              {/if}
            </button>
          {/if}

          {#if currentTrack}
            {@const isTrackDownloaded = downloadedTracks.some(d => d.video_id === currentTrack.id)}
            {@const isTrackDownloading = activeDownloads.some(d => d.video_id === currentTrack.id)}
            <button
              type="button"
              onclick={(e) => { showMoreMenu = false; onTriggerDownload(currentTrack, e); }}
              class="w-full flex items-center gap-2.5 px-3 py-2 rounded-xl text-xs font-medium text-white/85 hover:text-white hover:bg-white/[0.08] transition-colors"
            >
              <Icon
                name={isTrackDownloaded ? 'download-check' : 'download'}
                size={14}
                class={isTrackDownloaded ? 'text-white' : isTrackDownloading ? 'text-amber-400 animate-pulse' : 'text-muted-fg'}
              />
              <span>{isTrackDownloaded ? 'Downloaded Offline' : isTrackDownloading ? 'Downloading...' : 'Download Offline'}</span>
            </button>
          {/if}

          <div class="h-px bg-white/[0.06] my-1 mx-2"></div>

          <button
            type="button"
            onclick={() => { showMoreMenu = false; onOpenZenPlayer(); }}
            class="w-full flex items-center gap-2.5 px-3 py-2 rounded-xl text-xs font-medium text-white/85 hover:text-white hover:bg-white/[0.08] transition-colors"
          >
            <Icon name="maximize-2" size={14} class="text-muted-fg" />
            <span>Full Screen</span>
          </button>
        </div>
      {/if}
    </div>

    <!-- Volume Icon + Wider Slider (w-20) -->
    <div
      class="flex items-center gap-1.5 group ml-1"
      onwheel={(e) => {
        e.preventDefault();
        const delta = e.deltaY < 0 ? 0.05 : -0.05;
        const newVol = Math.max(0, Math.min(1, volume + delta));
        onVolumeChange(newVol);
      }}
    >
      <button
        type="button"
        onclick={() => onVolumeChange(volume === 0 ? 0.8 : 0)}
        class="text-white/75 hover:text-white p-1 transition-colors"
        title={volume === 0 ? 'Unmute' : 'Mute'}
        aria-label={volume === 0 ? 'Unmute' : 'Mute'}
      >
        {#if volume === 0}
          <Icon name="volume-x" size={15} />
        {:else}
          <Icon name="volume-2" size={15} />
        {/if}
      </button>
      <div class="relative w-20 h-3 flex items-center group cursor-pointer">
        <div class="absolute inset-x-0 h-[3.5px] group-hover:h-1.5 rounded-full bg-white/25 transition-[height] duration-150 overflow-hidden pointer-events-none">
          <div
            class="h-full rounded-full relative"
            style="width: {Math.round(volume * 100)}%; background-color: var(--accent-primary, #2dd4bf);"
          ></div>
        </div>
        <div
          class="pointer-events-none absolute top-1/2 -translate-y-1/2 -translate-x-1/2 w-2.5 h-2.5 rounded-full shadow opacity-0 group-hover:opacity-100 transition-opacity duration-150 ring-2 ring-black/40"
          style="left: {Math.round(volume * 100)}%; background-color: var(--accent-primary, #2dd4bf);"
        ></div>
        <input
          type="range"
          min="0"
          max="1"
          step="0.01"
          aria-label="Volume"
          value={volume}
          oninput={(e) => onVolumeChange(parseFloat((e.target as HTMLInputElement).value))}
          class="absolute inset-0 w-full h-full opacity-0 cursor-pointer z-10"
        />
      </div>
    </div>
  </div>
</footer>
