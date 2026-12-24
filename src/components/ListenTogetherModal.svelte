<script lang="ts">
  import { listenTogether, type PartySyncPayload } from '../lib/listenTogether';
  import Icon from './Icon.svelte';
  import type { TrackInfo } from '../types';

  interface Props {
    isOpen: boolean;
    currentTrack?: TrackInfo | null;
    isPlaying: boolean;
    currentTime: number;
    userDisplayName?: string;
    onClose: () => void;
    onSyncTrack: (track: TrackInfo, isPlaying: boolean, seekPosition: number) => void;
    onShowToast: (msg: string) => void;
  }

  let {
    isOpen,
    currentTrack,
    isPlaying,
    currentTime,
    userDisplayName = '',
    onClose,
    onSyncTrack,
    onShowToast,
  }: Props = $props();

  let activeTab = $state<'status' | 'host' | 'join'>('status');
  let inputRoomCode = $state('');
  let userName = $state(
    (typeof localStorage !== 'undefined' &&
      (localStorage.getItem('rmusic_party_username') || localStorage.getItem('rmusic_display_name'))) ||
    `User_${Math.floor(100 + Math.random() * 900)}`
  );
  let isConnecting = $state(false);
  let liveRoomCode = $state(listenTogether.roomCode);
  let isHost = $state(listenTogether.hostStatus);
  let memberCount = $state(listenTogether.memberCount);

  $effect(() => {
    const clean = userDisplayName?.trim();
    if (clean && !liveRoomCode) {
      userName = clean;
    }
  });

  $effect(() => {
    liveRoomCode = listenTogether.roomCode;
    isHost = listenTogether.hostStatus;
    memberCount = listenTogether.memberCount;
    if (liveRoomCode) {
      activeTab = 'status';
    } else if (activeTab === 'status') {
      activeTab = 'host';
    }
  });

  // Host sends sync when playback changes — throttled: the position ticker fires
  // ~10x/s and MQTT would get spammed. Push on track/play change or every 3s.
  let lastSyncSentAt = 0;
  let lastSyncTrackId: string | null = null;
  let lastSyncPlaying: boolean | null = null;
  $effect(() => {
    if (!isOpen || !liveRoomCode || !isHost) return;
    const now = Date.now();
    const trackId = currentTrack?.id ?? null;
    const trackChanged = trackId !== lastSyncTrackId;
    const playChanged = isPlaying !== lastSyncPlaying;
    if (trackChanged || playChanged || now - lastSyncSentAt >= 3000) {
      lastSyncSentAt = now;
      lastSyncTrackId = trackId;
      lastSyncPlaying = isPlaying;
      listenTogether.publishSync(currentTrack ?? undefined, isPlaying, currentTime);
    }
  });

  // Listen to remote sync
  $effect(() => {
    const unsub = listenTogether.subscribe((payload: PartySyncPayload) => {
      liveRoomCode = listenTogether.roomCode;
      isHost = listenTogether.hostStatus;
      memberCount = listenTogether.memberCount;

      if (!isHost && payload.type === 'sync' && payload.track) {
        const transitDelay = Math.max(0, (Date.now() - payload.timestamp) / 1000);
        const targetPos = (payload.positionSecs || 0) + transitDelay;
        onSyncTrack(payload.track, !!payload.isPlaying, targetPos);
      }
    });
    return unsub;
  });

  async function handleHostParty() {
    isConnecting = true;
    try {
      if (typeof localStorage !== 'undefined') localStorage.setItem('rmusic_party_username', userName);
      const code = await listenTogether.hostRoom(userName);
      liveRoomCode = code;
      isHost = true;
      activeTab = 'status';
      onShowToast(`Party room created: ${code}`);
      if (currentTrack) {
        listenTogether.publishSync(currentTrack ?? undefined, isPlaying, currentTime);
      }
    } catch (err: any) {
      onShowToast(`Failed to create room: ${err?.message || err}`);
    } finally {
      isConnecting = false;
    }
  }

  async function handleJoinParty() {
    if (!inputRoomCode.trim()) {
      onShowToast('Enter a room code');
      return;
    }
    isConnecting = true;
    try {
      if (typeof localStorage !== 'undefined') localStorage.setItem('rmusic_party_username', userName);
      await listenTogether.joinRoom(inputRoomCode, userName);
      liveRoomCode = listenTogether.roomCode;
      isHost = false;
      activeTab = 'status';
      onShowToast(`Connected to room ${liveRoomCode}`);
    } catch (err: any) {
      onShowToast(`Failed to join: ${err?.message || err}`);
    } finally {
      isConnecting = false;
    }
  }

  function handleLeave() {
    listenTogether.leaveRoom();
    liveRoomCode = null;
    isHost = false;
    activeTab = 'host';
    onShowToast('Left party room');
  }

  function copyCode() {
    if (liveRoomCode) {
      navigator.clipboard.writeText(liveRoomCode);
      onShowToast(`Code copied: ${liveRoomCode}`);
    }
  }
</script>

{#if isOpen}
  <div class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/80 backdrop-blur-md animate-fadeIn select-none">
    <div
      class="w-full max-w-md bg-modal border border-white/[0.08] rounded-3xl shadow-2xl overflow-hidden flex flex-col max-h-[90vh]"
    >
      <!-- Header -->
      <div class="p-4 sm:p-5 border-b border-white/[0.08] flex items-center justify-between">
        <div class="flex items-center gap-3">
          <div class="w-9 h-9 rounded-xl bg-white/[0.08] border border-white/[0.08] flex items-center justify-center text-white">
            <Icon name="users" size={18} />
          </div>
          <div>
            <h3 class="font-bold text-white text-base">Listen Together</h3>
            <p class="text-xs text-muted-fg">Listen to music with friends in real time</p>
          </div>
        </div>
        <button
          type="button"
          onclick={onClose}
          class="w-8 h-8 rounded-full bg-white/[0.06] hover:bg-white/[0.12] text-muted-fg hover:text-white flex items-center justify-center transition-[background-color,color,transform,opacity,width,height] cursor-pointer"
          aria-label="Close"
        >
          <Icon name="x" size={16} />
        </button>
      </div>

      <!-- Content -->
      <div class="p-5 overflow-y-auto space-y-4 flex-1">
        {#if liveRoomCode}
          <!-- In-Room Active View -->
          <div class="bg-panel border border-white/[0.08] rounded-2xl p-5 text-center space-y-3">
            <div class="inline-flex items-center gap-2 px-3 py-1 rounded-full bg-white/[0.08] border border-white/[0.1] text-white text-xs font-medium">
              <span class="w-2 h-2 rounded-full bg-[#30d158] animate-pulse"></span>
              Active Room {isHost ? '(Host)' : '(Synced)'}
            </div>

            <div>
              <div class="text-xs text-muted-fg uppercase tracking-widest font-semibold mb-1">Room Code</div>
              <div class="text-3xl font-mono font-black text-white tracking-widest select-all">
                {liveRoomCode}
              </div>
            </div>

            <button
              type="button"
              onclick={copyCode}
              class="inline-flex items-center gap-2 px-4 py-2 rounded-full bg-white/[0.08] hover:bg-white/[0.14] text-white text-xs font-semibold transition-[background-color,color,transform,opacity,width,height] border border-white/[0.08] active:scale-95 cursor-pointer"
            >
              <Icon name="copy" size={16} />
              Copy Room Code
            </button>
          </div>

          <!-- Room Status Card -->
          <div class="bg-panel border border-white/[0.06] rounded-2xl p-4 space-y-3">
            <div class="flex items-center justify-between text-xs text-muted-fg">
              <span>Playback Status</span>
              <span class="text-white font-medium flex items-center gap-1.5">
                <span class="w-1.5 h-1.5 rounded-full {isPlaying ? 'bg-[#30d158]' : 'bg-muted-fg/80'}"></span>
                {isPlaying ? 'Playing' : 'Paused'}
              </span>
            </div>

            {#if currentTrack}
              <div class="flex items-center gap-3 bg-black/40 p-2.5 rounded-xl border border-white/[0.06]">
                <img
                  src={currentTrack.thumbnail_url || '/logo.png'}
                  alt=""
                  class="w-10 h-10 rounded-lg object-cover bg-panel"
                />
                <div class="min-w-0 flex-1">
                  <div class="text-xs font-bold text-white truncate">{currentTrack.title}</div>
                  <div class="text-[11px] text-muted-fg truncate">{currentTrack.artist}</div>
                </div>
              </div>
            {/if}

            <div class="text-[11px] text-muted-fg flex items-center gap-1.5 pt-1">
              <Icon name="info" size={16} class="text-muted-fg/80 shrink-0" />
              {#if isHost}
                <span>Every track you play automatically syncs to friends in this room.</span>
              {:else}
                <span>Playback automatically follows the Host's controls.</span>
              {/if}
            </div>
          </div>

          <!-- Leave Button -->
          <button
            type="button"
            onclick={handleLeave}
            class="w-full py-2.5 rounded-full bg-rose-500/10 hover:bg-rose-500/20 text-rose-400 border border-rose-500/20 font-semibold text-xs transition-[background-color,color,transform,opacity,width,height] flex items-center justify-center gap-2 cursor-pointer"
          >
            <Icon name="log-out" size={16} />
            Leave Room
          </button>
        {:else}
          <!-- Tabs: Host or Join -->
          <div class="flex rounded-full bg-panel p-1 border border-white/[0.06]">
            <button
              type="button"
              onclick={() => (activeTab = 'host')}
              class="flex-1 py-2 text-xs font-semibold rounded-full transition-[background-color,color,transform,opacity,width,height] cursor-pointer {activeTab === 'host' ? 'bg-white text-black' : 'text-muted-fg hover:text-white'}"
            >
              Host Room
            </button>
            <button
              type="button"
              onclick={() => (activeTab = 'join')}
              class="flex-1 py-2 text-xs font-semibold rounded-full transition-[background-color,color,transform,opacity,width,height] cursor-pointer {activeTab === 'join' ? 'bg-white text-black' : 'text-muted-fg hover:text-white'}"
            >
              Join Room
            </button>
          </div>

          <!-- User Name Input -->
          <div class="space-y-1.5">
            <label for="party-name" class="text-xs font-semibold text-white/75">Display Name</label>
            <input
              id="party-name"
              type="text"
              bind:value={userName}
              placeholder="e.g. Alex"
              class="w-full px-3.5 py-2.5 rounded-xl bg-panel border border-white/[0.08] text-white text-xs placeholder-muted-fg/80 focus:outline-none focus:border-white/30 transition-colors"
            />
          </div>

          {#if activeTab === 'host'}
            <div class="bg-panel border border-white/[0.06] rounded-2xl p-4 text-xs text-muted-fg space-y-2">
              <div class="font-semibold text-white flex items-center gap-1.5">
                <Icon name="sparkles" size={16} class="text-white" />
                How Host Mode Works
              </div>
              <p>1. Tap "Create Room" to generate a unique room code.</p>
              <p>2. Share the code with friends on Android or PC.</p>
              <p>3. Your friends hear the exact same track in sync with you.</p>
            </div>

            <button
              type="button"
              onclick={handleHostParty}
              disabled={isConnecting}
              class="rm-btn-primary w-full py-3 rounded-full font-semibold text-xs flex items-center justify-center gap-2 disabled:opacity-50 cursor-pointer"
            >
              {#if isConnecting}
                <div class="w-4 h-4 border-2 border-black border-t-transparent rounded-full animate-spin"></div>
                Connecting...
              {:else}
                <Icon name="plus" size={16} />
                Create Room
              {/if}
            </button>
          {:else}
            <div class="space-y-1.5">
              <label for="room-code-input" class="text-xs font-semibold text-white/75">Room Code</label>
              <input
                id="room-code-input"
                type="text"
                bind:value={inputRoomCode}
                placeholder="e.g. RM-K7Q2M9"
                class="w-full px-3.5 py-2.5 rounded-xl bg-panel border border-white/[0.08] text-white text-sm font-mono tracking-wider uppercase placeholder-muted-fg/80 focus:outline-none focus:border-white/30 transition-colors"
                onkeydown={(e) => e.key === 'Enter' && handleJoinParty()}
              />
            </div>

            <button
              type="button"
              onclick={handleJoinParty}
              disabled={isConnecting}
              class="rm-btn-primary w-full py-3 rounded-full font-semibold text-xs flex items-center justify-center gap-2 disabled:opacity-50 cursor-pointer"
            >
              {#if isConnecting}
                <div class="w-4 h-4 border-2 border-black border-t-transparent rounded-full animate-spin"></div>
                Joining...
              {:else}
                <Icon name="users" size={16} />
                Join Room
              {/if}
            </button>
          {/if}
        {/if}
      </div>
    </div>
  </div>
{/if}
