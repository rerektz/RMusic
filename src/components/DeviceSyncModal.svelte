<script lang="ts">
  import Icon from './Icon.svelte';
  import { deviceSync, type LibraryExportData } from '../lib/deviceSync';
  import type { TrackInfo } from '../types';
  import type { Playlist } from '../library';

  interface Props {
    isOpen: boolean;
    favoriteTracks: TrackInfo[];
    localPlaylists: Playlist[];
    onClose: () => void;
    onApplySyncedData: (data: LibraryExportData) => void;
    onShowToast: (msg: string) => void;
  }

  let {
    isOpen,
    favoriteTracks,
    localPlaylists,
    onClose,
    onApplySyncedData,
    onShowToast
  }: Props = $props();

  let mode = $state<'send' | 'receive' | 'backup'>('send');
  let broadcastCode = $state<string | null>(null);
  let broadcastStatus = $state('');
  let isBroadcasting = $state(false);
  let cancelBroadcast: (() => void) | null = null;

  let inputCode = $state('');
  let isReceiving = $state(false);
  let receiveStatus = $state('');

  async function startSend() {
    if (isBroadcasting) return;
    isBroadcasting = true;
    broadcastStatus = 'Connecting to sync server...';

    const payload: LibraryExportData = {
      version: 1,
      exported_at: Date.now(),
      favorite_tracks: favoriteTracks,
      local_playlists: localPlaylists
    };

    try {
      const res = await deviceSync.startBroadcastingLibrary(payload, (status) => {
        broadcastStatus = status;
      });
      broadcastCode = res.code;
      cancelBroadcast = res.cancel;
    } catch (err: any) {
      broadcastStatus = 'Failed to start: ' + String(err);
      isBroadcasting = false;
    }
  }

  function stopSend() {
    if (cancelBroadcast) {
      cancelBroadcast();
      cancelBroadcast = null;
    }
    broadcastCode = null;
    isBroadcasting = false;
    broadcastStatus = '';
  }

  async function handleReceive() {
    if (!inputCode.trim() || isReceiving) return;
    isReceiving = true;
    receiveStatus = 'Connecting...';

    try {
      const data = await deviceSync.fetchRemoteLibrary(inputCode.trim(), (status) => {
        receiveStatus = status;
      });

      onApplySyncedData(data);
      onShowToast(`Synced ${data.favorite_tracks?.length || 0} liked songs & ${data.local_playlists?.length || 0} playlists.`);
      inputCode = '';
      receiveStatus = '';
      isReceiving = false;
      onClose();
    } catch (err: any) {
      receiveStatus = String(err.message || err);
      isReceiving = false;
    }
  }

  function exportToJsonFile() {
    const payload: LibraryExportData = {
      version: 1,
      exported_at: Date.now(),
      favorite_tracks: favoriteTracks,
      local_playlists: localPlaylists
    };
    const blob = new Blob([JSON.stringify(payload, null, 2)], { type: 'application/json' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `rmusic_library_backup_${new Date().toISOString().slice(0, 10)}.json`;
    a.click();
    URL.revokeObjectURL(url);
    onShowToast('Library backup file downloaded.');
  }

  function handleFileImport(e: Event) {
    const input = e.target as HTMLInputElement;
    if (!input.files || !input.files[0]) return;
    const file = input.files[0];
    const reader = new FileReader();
    reader.onload = (event) => {
      try {
        const parsed: LibraryExportData = JSON.parse(event.target?.result as string);
        if (parsed.favorite_tracks || parsed.local_playlists) {
          onApplySyncedData(parsed);
          onShowToast('Backup file imported into library.');
          onClose();
        } else {
          onShowToast('Invalid backup file format.');
        }
      } catch (err) {
        onShowToast('Failed to read JSON file.');
      }
    };
    reader.readAsText(file);
  }

  function handleClose() {
    stopSend();
    onClose();
  }
</script>

{#if isOpen}
  <div class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/80 backdrop-blur-md animate-fade-in select-none">
    <div class="w-full max-w-md rounded-3xl bg-modal border border-white/[0.08] shadow-2xl overflow-hidden flex flex-col">
      <!-- Header -->
      <div class="p-5 pb-3 flex items-center justify-between border-b border-white/[0.08]">
        <div class="flex items-center gap-2.5">
          <div class="w-8 h-8 rounded-xl bg-white/[0.08] text-white flex items-center justify-center border border-white/[0.08]">
            <Icon name="refresh-cw" size={16} />
          </div>
          <div>
            <h3 class="text-base font-bold text-white">Library Sync</h3>
            <p class="text-[11px] text-muted-fg">Transfer liked songs &amp; playlists between PC and mobile</p>
          </div>
        </div>
        <button
          type="button"
          onclick={handleClose}
          class="rm-icon-btn h-8 w-8 rounded-full flex items-center justify-center cursor-pointer"
          aria-label="Close"
        >
          <Icon name="x" size={15} />
        </button>
      </div>

      <!-- Mode Selector Tabs -->
      <div class="flex p-2 gap-1.5 bg-[#0a0a0c] border-b border-white/[0.06] text-xs font-semibold">
        <button
          type="button"
          onclick={() => { mode = 'send'; }}
          class="flex-1 py-2 rounded-full transition-[background-color,color,transform,opacity,width,height] flex items-center justify-center gap-1.5 cursor-pointer {mode === 'send' ? 'bg-white text-black font-semibold' : 'text-muted-fg hover:text-white'}"
        >
          <span>Send</span>
        </button>
        <button
          type="button"
          onclick={() => { mode = 'receive'; stopSend(); }}
          class="flex-1 py-2 rounded-full transition-[background-color,color,transform,opacity,width,height] flex items-center justify-center gap-1.5 cursor-pointer {mode === 'receive' ? 'bg-white text-black font-semibold' : 'text-muted-fg hover:text-white'}"
        >
          <span>Receive</span>
        </button>
        <button
          type="button"
          onclick={() => { mode = 'backup'; stopSend(); }}
          class="flex-1 py-2 rounded-full transition-[background-color,color,transform,opacity,width,height] flex items-center justify-center gap-1.5 cursor-pointer {mode === 'backup' ? 'bg-white text-black font-semibold' : 'text-muted-fg hover:text-white'}"
        >
          <span>JSON Backup</span>
        </button>
      </div>

      <!-- Body Content -->
      <div class="p-5 space-y-4">
        {#if mode === 'send'}
          <div class="space-y-4 text-center">
            <p class="text-xs text-muted-fg leading-relaxed">
              Send all your liked songs (<strong class="text-white">{favoriteTracks.length} songs</strong>) and <strong class="text-white">{localPlaylists.length} playlists</strong> to another device over the network.
            </p>

            {#if !broadcastCode}
              <button
                type="button"
                onclick={startSend}
                disabled={isBroadcasting}
                class="rm-btn-primary w-full py-3 rounded-full text-xs sm:text-sm font-semibold flex items-center justify-center gap-2 disabled:opacity-50 cursor-pointer"
              >
                {#if isBroadcasting}
                  <div class="w-4 h-4 border-2 border-black border-t-transparent rounded-full animate-spin"></div>
                  <span>Generating Code...</span>
                {:else}
                  <Icon name="share" size={16} />
                  <span>Get Sync Code</span>
                {/if}
              </button>
            {:else}
              <div class="p-6 rounded-2xl bg-panel border border-white/[0.1] space-y-2">
                <span class="text-xs uppercase tracking-wider text-muted-fg font-bold">Enter This Code on Receiver:</span>
                <div class="text-4xl font-mono font-black text-white tracking-widest">{broadcastCode}</div>
                <p class="text-[11px] text-muted-fg mt-2">{broadcastStatus}</p>
              </div>

              <button
                type="button"
                onclick={stopSend}
                class="px-4 py-2 rounded-full bg-white/[0.06] hover:bg-white/[0.12] text-muted-fg hover:text-white text-xs font-semibold transition-[background-color,color,transform,opacity,width,height] cursor-pointer"
              >
                Stop Sharing
              </button>
            {/if}
          </div>

        {:else if mode === 'receive'}
          <div class="space-y-4 text-center">
            <p class="text-xs text-muted-fg leading-relaxed">
              Enter the 6-digit code shown on the sender device:
            </p>

            <div class="space-y-2">
              <input
                type="text"
                bind:value={inputCode}
                maxlength="6"
                placeholder="e.g. R7K2M9"
                class="w-full text-center text-2xl font-mono font-bold tracking-widest py-3 px-4 rounded-2xl bg-panel border border-white/[0.1] text-white placeholder-muted-fg/60 focus:outline-none focus:border-white/30"
              />
              {#if receiveStatus}
                <p class="text-xs text-rose-400 font-medium">{receiveStatus}</p>
              {/if}
            </div>

            <button
              type="button"
              onclick={handleReceive}
              disabled={isReceiving || !inputCode.trim()}
              class="rm-btn-primary w-full py-3 rounded-full text-xs sm:text-sm font-semibold flex items-center justify-center gap-2 disabled:opacity-50 cursor-pointer"
            >
              {#if isReceiving}
                <div class="w-4 h-4 border-2 border-black border-t-transparent rounded-full animate-spin"></div>
                <span>Downloading Data...</span>
              {:else}
                <Icon name="download" size={16} />
                <span>Sync Now</span>
              {/if}
            </button>
          </div>

        {:else if mode === 'backup'}
          <div class="space-y-3">
            <p class="text-xs text-muted-fg leading-relaxed text-center">
              Export your library to a JSON file for manual backup or transfer between devices.
            </p>

            <button
              type="button"
              onclick={exportToJsonFile}
              class="w-full py-3 rounded-2xl bg-panel hover:bg-white/[0.08] border border-white/[0.08] text-white text-xs sm:text-sm font-semibold flex items-center justify-center gap-2 transition-[background-color,color,transform,opacity,width,height] active:scale-[0.98] cursor-pointer"
            >
              <Icon name="download" size={16} />
              <span>Export Backup (.json)</span>
            </button>

            <label class="w-full py-3 rounded-2xl bg-panel hover:bg-white/[0.08] border border-dashed border-white/20 text-white text-xs sm:text-sm font-semibold flex items-center justify-center gap-2 transition-[background-color,color,transform,opacity,width,height] active:scale-[0.98] cursor-pointer">
              <Icon name="folder" size={16} class="text-white/75" />
              <span>Import Backup File</span>
              <input type="file" accept=".json" onchange={handleFileImport} class="hidden" />
            </label>
          </div>
        {/if}
      </div>
    </div>
  </div>
{/if}
