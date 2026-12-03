<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { onMount } from 'svelte';
  import type { AudioDeviceInfo } from '../types';
  import type { ConnectDevice, ConnectStatus } from '../lib/rmusicConnect';
  import Icon from './Icon.svelte';

  interface Props {
    onClose: () => void;
    onShowToast: (msg: string) => void;
    isCloudLoggedIn?: boolean;
    connectStatus?: ConnectStatus;
    myDevice?: { deviceId: string; deviceName: string; deviceType: 'desktop' | 'mobile' };
    connectDevices?: ConnectDevice[];
    remoteTargetDeviceId?: string | null;
    onSelectRemoteDevice?: (device: ConnectDevice) => void;
    onSelectLocalDevice?: () => void;
    onRefreshConnect?: () => void;
    onOpenCloudLogin?: () => void;
    showAudioOutput?: boolean;
  }

  let {
    onClose,
    onShowToast,
    isCloudLoggedIn = false,
    connectStatus = 'disconnected',
    myDevice,
    connectDevices = [],
    remoteTargetDeviceId = null,
    onSelectRemoteDevice,
    onSelectLocalDevice,
    onRefreshConnect,
    onOpenCloudLogin,
    showAudioOutput = true,
  }: Props = $props();

  let devices = $state<AudioDeviceInfo[]>([]);
  let currentDeviceName = $state<string>('');
  let isLoading = $state(true);

  let otherDevices = $derived(
    connectDevices.filter((d) => !myDevice || d.deviceId !== myDevice.deviceId)
  );

  onMount(async () => {
    currentDeviceName = localStorage.getItem('rmusic_selected_device') || '';
    onRefreshConnect?.();
    await loadDevices();
  });

  async function loadDevices() {
    isLoading = true;
    try {
      const list = await invoke<AudioDeviceInfo[]>('get_audio_devices');
      devices = list;
      if (!currentDeviceName && list.length > 0) {
        const def = list.find((d) => d.is_default) || list[0];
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
  class="fixed inset-0 z-[65] bg-black/80 backdrop-blur-sm p-0 sm:p-4 flex items-end sm:items-center justify-center select-none animate-backdrop-fade"
  onclick={onClose}
>
  <div
    class="flex flex-col w-full max-w-sm max-h-[85dvh] rounded-t-3xl sm:rounded-3xl bg-[#0C0C10] border border-white/10 shadow-2xl overflow-hidden text-white pb-[env(safe-area-inset-bottom,0px)] sm:pb-0 animate-sheet-up sm:animate-menu-open"
    onclick={(e) => e.stopPropagation()}
  >
    <!-- Header -->
    <div class="flex items-center justify-between px-5 py-3.5 border-b border-white/[0.08] shrink-0 bg-white/[0.02]">
      <div class="flex items-center gap-2.5">
        <div class="h-8 w-8 rounded-xl bg-[#FA2D48]/15 border border-[#FA2D48]/25 text-[#FA2D48] flex items-center justify-center">
          <svg class="h-4 w-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
            <path stroke-linecap="round" stroke-linejoin="round" d="M9.75 17L9 20l-1 1h8l-1-1-.75-3M3 13h18M5 17h14a2 2 0 002-2V5a2 2 0 00-2-2H5a2 2 0 00-2 2v10a2 2 0 002 2z" />
          </svg>
        </div>
        <div>
          <h2 class="font-bold text-sm text-[#F5F5F7]">RMusic Connect</h2>
          <p class="text-[10px] text-[#86868B]">Pindah &amp; kontrol putar antar perangkat</p>
        </div>
      </div>
      <button
        type="button"
        onclick={onClose}
        class="h-9 w-9 rounded-full bg-white/10 flex items-center justify-center text-zinc-300 hover:text-white transition-colors cursor-pointer"
        title="Tutup"
        aria-label="Tutup"
      >
        <Icon name="x" size={16} />
      </button>
    </div>

    <!-- Body -->
    <div class="flex-1 overflow-y-auto p-3.5 space-y-4 no-scrollbar">
      <!-- SECTION 1: RMusic Connect (Supabase Realtime) -->
      <div class="space-y-2">
        <div class="px-1 flex items-center justify-between">
          <span class="text-[10px] font-bold uppercase tracking-wider text-[#86868B]">Perangkat Akun Ini</span>
          {#if isCloudLoggedIn}
            {#if connectStatus === 'connected'}
              <span class="text-[10px] text-emerald-400 font-medium flex items-center gap-1">
                <span class="w-1.5 h-1.5 rounded-full bg-emerald-400 animate-pulse"></span>
                Realtime Aktif
              </span>
            {:else if connectStatus === 'connecting'}
              <span class="text-[10px] text-amber-400 font-medium flex items-center gap-1">
                <span class="w-1.5 h-1.5 rounded-full bg-amber-400 animate-pulse"></span>
                Menghubungkan...
              </span>
            {:else}
              <span class="text-[10px] text-rose-400 font-medium flex items-center gap-1">
                <span class="w-1.5 h-1.5 rounded-full bg-rose-400"></span>
                {connectStatus === 'error' ? 'Koneksi Error' : 'Terputus'}
              </span>
            {/if}
          {/if}
        </div>

        <!-- This Device -->
        <button
          type="button"
          onclick={() => { onSelectLocalDevice?.(); onClose(); }}
          class="w-full p-3 rounded-2xl flex items-center justify-between text-left transition-all border cursor-pointer {!remoteTargetDeviceId ? 'bg-emerald-500/10 border-emerald-400/35 text-white' : 'bg-[#141416] border-white/[0.06] text-zinc-300 hover:bg-white/[0.08]'}"
        >
          <div class="flex items-center gap-3 min-w-0 pr-2">
            <div class="h-9 w-9 rounded-xl flex items-center justify-center shrink-0 {!remoteTargetDeviceId ? 'bg-emerald-500 text-black' : 'bg-white/10 text-zinc-300'}">
              {#if myDevice?.deviceType === 'mobile'}
                <Icon name="smartphone" size={16} />
              {:else}
                <Icon name="devices" size={16} />
              {/if}
            </div>
            <div class="min-w-0 flex-1">
              <div class="font-bold text-xs truncate text-[#F5F5F7]">
                {myDevice?.deviceName || 'Perangkat Ini'} (Perangkat Ini)
              </div>
              <div class="text-[10px] mt-0.5 {!remoteTargetDeviceId ? 'text-emerald-300 font-medium' : 'text-[#86868B]'}">
                {!remoteTargetDeviceId ? 'Aktif memutar di sini' : 'Klik untuk pindah putar ke sini'}
              </div>
            </div>
          </div>
          {#if !remoteTargetDeviceId}
            <Icon name="check" size={14} class="text-emerald-400 shrink-0" />
          {/if}
        </button>

        {#if !isCloudLoggedIn}
          <div class="p-3.5 rounded-2xl bg-white/[0.03] border border-white/[0.07] space-y-2.5">
            <p class="text-xs text-zinc-300 leading-relaxed">
              Masuk ke akun RMusic Cloud di PC &amp; HP dengan username yang sama untuk menyalakan dan mengontrol musik antar perangkat.
            </p>
            {#if onOpenCloudLogin}
              <button
                type="button"
                onclick={() => { onClose(); onOpenCloudLogin?.(); }}
                class="w-full py-2 rounded-full bg-[#FA2D48] hover:bg-[#ff3b56] text-white text-xs font-bold transition cursor-pointer"
              >
                Masuk RMusic Cloud
              </button>
            {/if}
          </div>
        {:else if otherDevices.length === 0}
          <div class="p-3 rounded-2xl bg-white/[0.02] border border-white/[0.05] text-[11px] text-[#86868B] text-center">
            Belum ada perangkat lain yang online di akun ini. Buka RMusic di HP atau PC lain dengan akun yang sama.
          </div>
        {:else}
          {#each otherDevices as dev}
            {@const isTarget = remoteTargetDeviceId === dev.deviceId}
            <button
              type="button"
              onclick={() => { onSelectRemoteDevice?.(dev); onClose(); }}
              class="w-full p-3 rounded-2xl flex items-center justify-between text-left transition-all border cursor-pointer {isTarget ? 'bg-emerald-500/10 border-emerald-400/35 text-white' : 'bg-[#141416] border-white/[0.06] text-zinc-300 hover:bg-white/[0.08] hover:text-white'}"
            >
              <div class="flex items-center gap-3 min-w-0 pr-2">
                <div class="h-9 w-9 rounded-xl flex items-center justify-center shrink-0 {isTarget ? 'bg-emerald-500 text-black' : 'bg-white/10 text-zinc-300'}">
                  {#if dev.deviceType === 'mobile'}
                    <Icon name="smartphone" size={16} />
                  {:else}
                    <Icon name="devices" size={16} />
                  {/if}
                </div>
                <div class="min-w-0 flex-1">
                  <div class="font-bold text-xs truncate text-[#F5F5F7]">{dev.deviceName}</div>
                  <div class="text-[10px] truncate mt-0.5 {isTarget ? 'text-emerald-300 font-medium' : 'text-[#86868B]'}">
                    {#if dev.trackTitle}
                      {dev.isPlaying ? 'Memutar' : 'Dijeda'}: {dev.trackTitle}
                    {:else}
                      Online • Siap diputar
                    {/if}
                  </div>
                </div>
              </div>
              {#if isTarget}
                <Icon name="check" size={14} class="text-emerald-400 shrink-0" />
              {/if}
            </button>
          {/each}
        {/if}
      </div>

      <!-- SECTION 2: Local Audio Output -->
      {#if showAudioOutput}
      <div class="space-y-2 pt-2 border-t border-white/[0.06]">
        <div class="px-1">
          <span class="text-[10px] font-bold uppercase tracking-wider text-[#86868B]">Speaker / Output Lokal</span>
        </div>

        {#if isLoading}
          <div class="py-5 flex flex-col items-center justify-center gap-2 text-zinc-400 text-xs">
            <div class="h-5 w-5 animate-spin rounded-full border-2 border-white border-t-transparent"></div>
            <span>Mendeteksi perangkat audio...</span>
          </div>
        {:else if devices.length === 0}
          <div class="py-4 text-center text-xs text-zinc-400">
            Tidak ada perangkat audio terdeteksi.
          </div>
        {:else}
          {#each devices as dev}
            {@const isActive = dev.name === currentDeviceName}
            <button
              type="button"
              onclick={() => selectDevice(dev)}
              class="w-full p-3 rounded-2xl flex items-center justify-between text-left transition-all border cursor-pointer {isActive ? 'bg-white/[0.12] border-white/25 text-white' : 'bg-[#141416] border-white/[0.06] text-zinc-300 hover:bg-white/[0.08] hover:text-white'}"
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
                      <span class="text-white/85 font-medium">Output aktif</span>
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
      {/if}
    </div>

    <!-- Footer -->
    <div class="p-3 pb-[max(0.75rem,env(safe-area-inset-bottom))] sm:pb-3 border-t border-white/[0.08] bg-black/40 text-center">
      <button
        type="button"
        onclick={() => { onRefreshConnect?.(); loadDevices(); }}
        class="w-full py-2.5 rounded-full bg-white hover:bg-zinc-200 text-black text-xs font-semibold transition-colors cursor-pointer"
      >
        Rescan Perangkat &amp; Speaker
      </button>
    </div>
  </div>
</div>
