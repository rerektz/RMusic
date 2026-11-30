<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { onMount } from 'svelte';
  import type { AudioDeviceInfo } from '../types';
  import Icon from './Icon.svelte';

  interface Props {
    onClose: () => void;
    onShowToast: (msg: string) => void;
  }

  let { onClose, onShowToast }: Props = $props();

  let devices = $state<AudioDeviceInfo[]>([]);
  let currentDeviceName = $state<string>('');
  let isLoading = $state(true);

  onMount(async () => {
    currentDeviceName = localStorage.getItem('rmusic_selected_device') || '';
    await loadDevices();
  });

  async function loadDevices() {
    isLoading = true;
    try {
      const list = await invoke<AudioDeviceInfo[]>('get_audio_devices');
      devices = list;
      if (!currentDeviceName && list.length > 0) {
        const def = list.find(d => d.is_default) || list[0];
        currentDeviceName = def.name;
      }
    } catch (e) {
      console.error('Failed to load audio devices:', e);
    } finally {
      isLoading = false;
    }
  }

  async function selectDevice(device: AudioDeviceInfo) {
    try {
      await invoke('set_audio_device', { deviceName: device.name });
      currentDeviceName = device.name;
      localStorage.setItem('rmusic_selected_device', device.name);
      onShowToast(`Output audio dialihkan ke: ${device.name}`);
    } catch (e: any) {
      onShowToast(`Failed to switch device: ${String(e)}`);
    }
  }
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && onClose()} />

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="fixed inset-0 z-[65] bg-black/80 p-0 sm:p-4 flex items-end sm:items-center justify-center select-none animate-backdrop-fade"
  onclick={onClose}
>
  <div
    class="flex flex-col w-full max-w-sm max-h-[85dvh] rounded-t-3xl sm:rounded-3xl bg-[#101012] border border-white/10 shadow-2xl overflow-hidden text-white pb-[env(safe-area-inset-bottom,0px)] sm:pb-0 animate-sheet-up sm:animate-menu-open"
    onclick={(e) => e.stopPropagation()}
  >
    <!-- Header -->
    <div class="flex items-center justify-between px-5 py-3.5 border-b border-white/[0.08] shrink-0 bg-white/[0.02]">
      <div class="flex items-center gap-2.5">
        <div class="h-8 w-8 rounded-xl bg-white/[0.08] text-white flex items-center justify-center">
          <svg class="h-4 w-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
            <path stroke-linecap="round" stroke-linejoin="round" d="M9.75 17L9 20l-1 1h8l-1-1-.75-3M3 13h18M5 17h14a2 2 0 002-2V5a2 2 0 00-2-2H5a2 2 0 00-2 2v10a2 2 0 002 2z" />
          </svg>
        </div>
        <div>
          <h2 class="font-bold text-sm text-white">Connect to a Device</h2>
          <p class="text-[10px] text-zinc-400">Choose active speaker or headset</p>
        </div>
      </div>
      <button
        type="button"
        onclick={onClose}
        class="h-7 w-7 rounded-full bg-white/10 flex items-center justify-center text-zinc-300 hover:text-white transition-colors"
        title="Close"
      >
        <Icon name="x" size={16} />
      </button>
    </div>

    <!-- Body -->
    <div class="flex-1 overflow-y-auto p-3.5 space-y-2 no-scrollbar">
      {#if isLoading}
        <div class="py-8 flex flex-col items-center justify-center gap-2 text-zinc-400 text-xs">
          <div class="h-5 w-5 animate-spin rounded-full border-2 border-white border-t-transparent"></div>
          <span>Detecting audio devices...</span>
        </div>
      {:else if devices.length === 0}
        <div class="py-8 text-center text-xs text-zinc-400">
          No audio output devices detected.
        </div>
      {:else}
        {#each devices as dev}
          {@const isActive = dev.name === currentDeviceName}
          <button
            type="button"
            onclick={() => selectDevice(dev)}
            class="w-full p-3 rounded-2xl flex items-center justify-between text-left transition-all border {isActive ? 'bg-white/[0.12] border-white/25 text-white' : 'bg-[#141416] border-white/[0.06] text-zinc-300 hover:bg-white/[0.08] hover:text-white'}"
          >
            <div class="flex items-center gap-3 min-w-0 pr-2">
              <div class="h-8 w-8 rounded-xl flex items-center justify-center shrink-0 {isActive ? 'bg-white text-black shadow-lg' : 'bg-white/10 text-zinc-300'}">
                <svg class="h-4 w-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
                  <path stroke-linecap="round" stroke-linejoin="round" d="M15.536 8.464a5 5 0 010 7.072m2.828-9.9a9 9 0 010 12.728M5.586 15H4a1 1 0 01-1-1v-4a1 1 0 011-1h1.586l4.707-4.707C10.923 3.663 12 4.109 12 5v14c0 .891-1.077 1.337-1.707.707L5.586 15z" />
                </svg>
              </div>
              <div class="min-w-0">
                <div class="font-bold text-xs truncate text-white">{dev.name}</div>
                <div class="text-[10px] text-zinc-400 flex items-center gap-1.5 mt-0.5">
                  {#if isActive}
                    <span class="w-1.5 h-1.5 rounded-full bg-white animate-pulse"></span>
                    <span class="text-white/85 font-medium">Playing on this device</span>
                  {:else if dev.is_default}
                    <span>Default System Device</span>
                  {:else}
                    <span>Audio Output</span>
                  {/if}
                </div>
              </div>
            </div>
            {#if isActive}
              <div class="text-white shrink-0 pr-1 flex items-center">
                <Icon name="check" size={14} />
              </div>
            {/if}
          </button>
        {/each}
      {/if}
    </div>

    <!-- Footer -->
    <div class="p-3 border-t border-white/[0.08] bg-black/40 text-center">
      <button
        type="button"
        onclick={loadDevices}
        class="w-full py-2.5 rounded-full bg-white hover:bg-zinc-200 text-black text-xs font-semibold transition-colors cursor-pointer"
      >
        Rescan Devices
      </button>
    </div>
  </div>
</div>
