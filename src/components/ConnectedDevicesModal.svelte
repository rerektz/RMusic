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
    class="flex flex-col w-full max-w-sm max-h-[85dvh] rounded-t-3xl sm:rounded-3xl bg-obsidian border border-white/10 shadow-2xl overflow-hidden text-white pb-[env(safe-area-inset-bottom,0px)] sm:pb-0 animate-sheet-up sm:animate-menu-open"
    onclick={(e) => e.stopPropagation()}
  >
    <!-- Header -->
    <div class="flex items-center justify-between px-5 py-3.5 border-b border-white/[0.08] shrink-0 bg-white/[0.02]">
      <div class="flex items-center gap-2.5">
        <div
          class="h-8 w-8 rounded-xl flex items-center justify-center shrink-0"
          style="background-color: color-mix(in oklab, var(--accent-primary, #2dd4bf) 15%, transparent); box-shadow: inset 0 0 0 1px color-mix(in oklab, var(--accent-primary, #2dd4bf) 30%, transparent); color: var(--accent-primary, #2dd4bf);"
        >
          <Icon name="devices" size={16} />
        </div>
        <div>
          <h2 class="font-bold text-sm text-[#F5F5F7]">RMusic Connect</h2>
          <p class="text-[10px] text-muted-fg">Pindah &amp; kontrol putar antar perangkat</p>
        </div>
      </div>
      <button
        type="button"
        onclick={onClose}
        class="rm-icon-btn h-8 w-8 rounded-full flex items-center justify-center cursor-pointer"
        title="Tutup"
        aria-label="Tutup"
      >
        <Icon name="x" size={15} />
      </button>
    </div>

    <!-- Body -->
    <div class="flex-1 overflow-y-auto p-3.5 space-y-4 no-scrollbar">
      <!-- SECTION 1: RMusic Connect (Supabase Realtime) -->
      <div class="space-y-2">
        <div class="px-1 flex items-center justify-between">
          <span class="text-[10px] font-bold uppercase tracking-wider text-muted-fg">Perangkat Akun Ini</span>
          {#if isCloudLoggedIn}
            {#if connectStatus === 'connected'}
              <span class="text-[10px] font-medium flex items-center gap-1" style="color: var(--accent-primary, #2dd4bf);">
                <span class="w-1.5 h-1.5 rounded-full animate-pulse" style="background-color: var(--accent-primary, #2dd4bf);"></span>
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
          class="w-full p-3 rounded-2xl flex items-center justify-between text-left transition-[background-color,box-shadow,transform] active:scale-[0.985] cursor-pointer {!remoteTargetDeviceId ? 'text-white' : 'rm-surface text-white/75 hover:text-white'}"
          style={!remoteTargetDeviceId ? 'background-color: color-mix(in oklab, var(--accent-primary, #2dd4bf) 11%, transparent); box-shadow: inset 0 1px 0 rgba(255,255,255,0.12), inset 0 0 0 1px color-mix(in oklab, var(--accent-primary, #2dd4bf) 38%, transparent);' : ''}
        >
          <div class="flex items-center gap-3 min-w-0 pr-2">
            <div
              class="h-9 w-9 rounded-xl flex items-center justify-center shrink-0 {!remoteTargetDeviceId ? '' : 'bg-white/[0.08] text-white/75'}"
              style={!remoteTargetDeviceId ? 'background-color: var(--accent-primary, #2dd4bf); color: var(--accent-on, #04211d);' : ''}
            >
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
              <div
                class="text-[10px] mt-0.5 {!remoteTargetDeviceId ? 'font-medium' : 'text-muted-fg'}"
                style={!remoteTargetDeviceId ? 'color: var(--accent-primary, #2dd4bf);' : ''}
              >
                {!remoteTargetDeviceId ? 'Aktif memutar di sini' : 'Klik untuk pindah putar ke sini'}
              </div>
            </div>
          </div>
          {#if !remoteTargetDeviceId}
            <span style="color: var(--accent-primary, #2dd4bf);" class="shrink-0 flex items-center">
              <Icon name="check" size={14} />
            </span>
          {/if}
        </button>

        {#if !isCloudLoggedIn}
          <div class="p-3.5 rounded-2xl bg-white/[0.03] border border-white/[0.07] space-y-2.5">
            <p class="text-xs text-white/75 leading-relaxed">
              Masuk ke akun RMusic Cloud di PC &amp; HP dengan username yang sama untuk menyalakan dan mengontrol musik antar perangkat.
            </p>
            {#if onOpenCloudLogin}
              <button
                type="button"
                onclick={() => { onClose(); onOpenCloudLogin?.(); }}
                class="rm-btn-accent w-full py-2.5 rounded-full text-xs font-semibold cursor-pointer"
              >
                Masuk RMusic Cloud
              </button>
            {/if}
          </div>
        {:else if otherDevices.length === 0}
          <div class="p-3 rounded-2xl bg-white/[0.02] border border-white/[0.05] text-[11px] text-muted-fg text-center">
            Belum ada perangkat lain yang online di akun ini. Buka RMusic di HP atau PC lain dengan akun yang sama.
          </div>
        {:else}
          {#each otherDevices as dev}
            {@const isTarget = remoteTargetDeviceId === dev.deviceId}
            <button
              type="button"
              onclick={() => { onSelectRemoteDevice?.(dev); onClose(); }}
              class="w-full p-3 rounded-2xl flex items-center justify-between text-left transition-[background-color,box-shadow,transform] active:scale-[0.985] cursor-pointer {isTarget ? 'text-white' : 'rm-surface text-white/75 hover:text-white'}"
              style={isTarget ? 'background-color: color-mix(in oklab, var(--accent-primary, #2dd4bf) 11%, transparent); box-shadow: inset 0 1px 0 rgba(255,255,255,0.12), inset 0 0 0 1px color-mix(in oklab, var(--accent-primary, #2dd4bf) 38%, transparent);' : ''}
            >
              <div class="flex items-center gap-3 min-w-0 pr-2">
                <div
                  class="h-9 w-9 rounded-xl flex items-center justify-center shrink-0 {isTarget ? '' : 'bg-white/[0.08] text-white/75'}"
                  style={isTarget ? 'background-color: var(--accent-primary, #2dd4bf); color: var(--accent-on, #04211d);' : ''}
                >
                  {#if dev.deviceType === 'mobile'}
                    <Icon name="smartphone" size={16} />
                  {:else}
                    <Icon name="devices" size={16} />
                  {/if}
                </div>
                <div class="min-w-0 flex-1">
                  <div class="font-bold text-xs truncate text-[#F5F5F7]">{dev.deviceName}</div>
                  <div
                    class="text-[10px] truncate mt-0.5 {isTarget ? 'font-medium' : 'text-muted-fg'}"
                    style={isTarget ? 'color: var(--accent-primary, #2dd4bf);' : ''}
                  >
                    {#if dev.trackTitle}
                      {dev.isPlaying ? 'Memutar' : 'Dijeda'}: {dev.trackTitle}
                    {:else}
                      Online • Siap diputar
                    {/if}
                  </div>
                </div>
              </div>
              {#if isTarget}
                <span style="color: var(--accent-primary, #2dd4bf);" class="shrink-0 flex items-center">
                  <Icon name="check" size={14} />
                </span>
              {/if}
            </button>
          {/each}
        {/if}
      </div>

      <!-- SECTION 2: Local Audio Output -->
      <div class="space-y-2 pt-2 border-t border-white/[0.06]">
        <div class="px-1">
          <span class="text-[10px] font-bold uppercase tracking-wider text-muted-fg">Speaker / Output Lokal</span>
        </div>

        {#if isLoading}
          <div class="py-5 flex flex-col items-center justify-center gap-2 text-muted-fg text-xs">
            <div class="h-5 w-5 animate-spin rounded-full border-2 border-white border-t-transparent"></div>
            <span>Mendeteksi perangkat audio...</span>
          </div>
        {:else if devices.length === 0}
          <div class="py-4 text-center text-xs text-muted-fg">
            Tidak ada perangkat audio terdeteksi.
          </div>
        {:else}
          {#each devices as dev}
            {@const isActive = dev.name === currentDeviceName}
            <button
              type="button"
              onclick={() => selectDevice(dev)}
              class="w-full p-3 rounded-2xl flex items-center justify-between text-left transition-[background-color,box-shadow,transform] active:scale-[0.985] cursor-pointer rm-surface {isActive ? 'text-white' : 'text-white/75 hover:text-white'}"
              style={isActive ? 'box-shadow: inset 0 1px 0 rgba(255,255,255,0.16), inset 0 0 0 1px rgba(255,255,255,0.22); background-color: rgba(255,255,255,0.09);' : ''}
            >
              <div class="flex items-center gap-3 min-w-0 pr-2">
                <div class="h-8 w-8 rounded-xl flex items-center justify-center shrink-0 {isActive ? 'rm-btn-primary' : 'bg-white/[0.08] text-white/70'}">
                  <Icon name="speaker" size={16} />
                </div>
                <div class="min-w-0">
                  <div class="font-bold text-xs truncate text-white">{dev.name}</div>
                  <div class="text-[10px] text-muted-fg flex items-center gap-1.5 mt-0.5">
                    {#if isActive}
                      <span class="w-1.5 h-1.5 rounded-full animate-pulse" style="background-color: var(--accent-primary, #2dd4bf);"></span>
                      <span class="text-white/90 font-medium">Output aktif</span>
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
    </div>

    <!-- Footer -->
    <div class="p-3 pb-[max(0.75rem,env(safe-area-inset-bottom))] sm:pb-3 border-t border-white/[0.08] bg-black/40 text-center">
      <button
        type="button"
        onclick={() => { onRefreshConnect?.(); loadDevices(); }}
        class="rm-btn-primary w-full py-2.5 rounded-full text-xs font-semibold cursor-pointer inline-flex items-center justify-center gap-2"
      >
        <Icon name="refresh-cw" size={13} />
        <span>Rescan Perangkat &amp; Speaker</span>
      </button>
    </div>
  </div>
</div>
