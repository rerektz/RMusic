<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import type { AppSettings, DownloadStats } from '../types';
  import { resolveStreamingQuality, isCellularNetwork } from '../lib/networkQuality';
  import { pickFolderUniversal } from '../utils/audioInfo';
  import { errorMessage } from '../lib/errors';
  import ConfirmDialog from './ConfirmDialog.svelte';
  import Icon from './Icon.svelte';
  
  interface Props {
    settings: AppSettings;
    onUpdateSettings: (s: AppSettings) => void;
    onClose: () => void;
    onOpenDownloadsManager: () => void;
    onShowToast: (msg: string) => void;
    onOpenYtSync?: () => void;
    onOpenListenTogether?: () => void;
    onOpenLocalScanner?: () => void;
    onOpenAudioFx?: () => void;
    onOpenConnectedDevices?: () => void;
    isYtLoggedIn?: boolean;
    ytAccountInfo?: { name?: string | null; email?: string | null; avatar?: string | null };
    userDisplayName?: string;
    onUpdateDisplayName?: (name: string) => void;
    mobileSubPage?: string | null;
  }

  let {
    settings,
    onUpdateSettings,
    onClose,
    onOpenDownloadsManager,
    onShowToast,
    onOpenYtSync,
    onOpenListenTogether,
    onOpenLocalScanner,
    onOpenAudioFx,
    onOpenConnectedDevices,
    isYtLoggedIn = false,
    ytAccountInfo,
    userDisplayName = '',
    onUpdateDisplayName,
    mobileSubPage = $bindable(null)
  }: Props = $props();

  let searchQuery = $state('');
  let editingName = $state(false);
  // svelte-ignore state_referenced_locally
  let draftName = $state(userDisplayName);

  function saveDisplayName() {
    const clean = draftName.trim().slice(0, 32);
    onUpdateDisplayName?.(clean);
    editingName = false;
    onShowToast(clean ? 'Profile name updated' : 'Profile name cleared');
  }

  const KW = {
    account: 'account profile display name integrations google youtube login akun sinkronisasi',
    listen: 'listen together party bareng dengar',
    sources: 'sources sumber audio youtube local scanner',
    wifi: 'on wi-fi wifi streaming quality kualitas high standard data saver',
    mobile: 'on mobile data seluler kuota streaming quality kualitas',
    eq: 'equalizer dsp audio fx eq 10-band preamp preset bass mid treble output speaker perangkat speaker device output audio',
    downloads: 'downloads unduhan offline folder penyimpanan kualitas',
    playback: 'playback crossfade gapless normalisasi audio',
    content: 'region konten musik wilayah negara id jp kr us gb',
    appearance: 'appearance tampilan tema oled fluid vibrant skala ui teks',
    performance: 'performance lru cache disk high performance mode animasi',
    storage: 'storage penyimpanan stream cache memori hapus offline',
    backup: 'your data backup restore ekspor impor json',
    about: 'miscellaneous tentang versi about lisensi rmusic 0.6.0'
  };

  function matches(keywords: string): boolean {
    const q = searchQuery.trim().toLowerCase();
    return !q || keywords.toLowerCase().includes(q);
  }

  let confirmDeleteOffline = $state(false);
  
  // svelte-ignore state_referenced_locally
  let currentSettings = $state<AppSettings>({ ...settings });
  // svelte-ignore state_referenced_locally
  let customDirInput = $state(settings.custom_download_dir || '');

  let downloadStats = $state<DownloadStats>({
    total_bytes: 0,
    count: 0,
    download_dir: ''
  });

  interface StorageLocation {
    label: string;
    path: string;
    is_removable: boolean;
    is_writable: boolean;
  }
  let detectedLocations = $state<StorageLocation[]>([]);
  let showManualPath = $state(false);
  let isScanningStorage = $state(false);

  let cacheSizeMb = $state<number | null>(null);
  let eqPreset = $state((typeof localStorage !== 'undefined' && localStorage.getItem('rmusic_eq_preset')) || 'Flat');
  let bodyScrollEl = $state<HTMLElement | null>(null);
  let savedOverviewScroll = 0;
  // svelte-ignore state_referenced_locally
  let lastSubPage: string | null = mobileSubPage ?? null;

  $effect(() => {
    const current = mobileSubPage ?? null;
    if (current === lastSubPage) return;
    const prev = lastSubPage;
    lastSubPage = current;
    if (prev !== null && current === null) {
      const target = savedOverviewScroll;
      tick().then(() => {
        requestAnimationFrame(() => {
          if (bodyScrollEl) bodyScrollEl.scrollTop = target;
        });
      });
    } else if (current !== null) {
      requestAnimationFrame(() => {
        if (bodyScrollEl) bodyScrollEl.scrollTop = 0;
      });
    }
  });

  onMount(() => {
    // Zero disk I/O on modal open unless opened directly to downloads/storage
    if (mobileSubPage === 'downloads' || mobileSubPage === 'storage') {
      loadStorageInfo();
    }
  });

  function isLocationSelected(loc: StorageLocation): boolean {
    const normLoc = loc.path.replace(/\\/g, '/');
    const normCustom = (currentSettings.custom_download_dir || '').replace(/\\/g, '/');
    const normEffective = (downloadStats.download_dir || normCustom || '').replace(/\\/g, '/');
    if (normCustom) {
      return normCustom === normLoc || normEffective === normLoc;
    }
    return normEffective === normLoc || (!normEffective.startsWith('/storage/') && !loc.is_removable);
  }

  async function loadStorageInfo() {
    isScanningStorage = true;
    try {
      let bridgeDirs: string[] = [];
      try {
        const raw = window.AndroidMediaBridge?.getAvailableStorageDirs?.();
        if (raw) {
          const parsed = JSON.parse(raw);
          if (Array.isArray(parsed)) {
            bridgeDirs = parsed.filter((d): d is string => typeof d === 'string' && d.trim().length > 0);
          }
        }
      } catch {}

      const stats = await invoke<DownloadStats>('get_download_stats');
      downloadStats = stats;
      if (stats.download_dir && !customDirInput) {
        customDirInput = currentSettings.custom_download_dir || '';
      }

      const locs = (await invoke<StorageLocation[]>('detect_storage_volumes')) || [];
      const merged: StorageLocation[] = [...locs];

      // Merge any Android storage paths reported by AndroidMediaBridge (ensures newly mounted SD cards appear reliably)
      for (const rawDir of bridgeDirs) {
        const dir = rawDir.trim().replace(/\\/g, '/');
        if (!dir || merged.some((l) => l.path.replace(/\\/g, '/') === dir)) continue;
        const isRemovable = !dir.startsWith('/storage/emulated') && !dir.startsWith('/sdcard');
        if (isRemovable) {
          const volId = dir.startsWith('/storage/') ? (dir.slice('/storage/'.length).split('/')[0] || 'SD') : 'SD';
          const existingIdx = merged.findIndex((l) => l.is_removable && l.path.replace(/\\/g, '/').startsWith(`/storage/${volId}/`));
          if (existingIdx >= 0) {
            if (!merged[existingIdx].path.includes('/Android/media/') && dir.includes('/Android/media/')) {
              merged[existingIdx] = { label: `SD Card (${volId})`, path: dir, is_removable: true, is_writable: true };
            }
          } else {
            merged.push({ label: `SD Card (${volId})`, path: dir, is_removable: true, is_writable: true });
          }
        } else if (!merged.some((l) => !l.is_removable)) {
          merged.push({ label: 'Internal Storage', path: dir, is_removable: false, is_writable: true });
        }
      }

      detectedLocations = merged;
      try {
        const health = await invoke<{ cache_size_mb: number }>('check_system_health');
        cacheSizeMb = Number((health?.cache_size_mb || 0).toFixed(1));
      } catch {
        cacheSizeMb = 0;
      }
    } catch {
      // fallback
    } finally {
      isScanningStorage = false;
    }
  }

  async function setCustomDownloadDir(dir: string) {
    let targetDir = dir.trim();
    try {
      const effective = await invoke<string>('set_download_dir', { path: targetDir });
      currentSettings.custom_download_dir = targetDir ? targetDir : null;
      customDirInput = effective;
      downloadStats.download_dir = effective;
      onShowToast(targetDir ? `Download location set: ${effective}` : 'Download location reset to default');
      await loadStorageInfo();
    } catch (err: any) {
      onShowToast(`Folder warning: ${errorMessage(err, 'setting folder')}`);
    }
  }

  async function handlePickFolder() {
    try {
      const chosen = await pickFolderUniversal();
      if (chosen) {
        await setCustomDownloadDir(chosen);
      }
    } catch (err: any) {
      onShowToast(errorMessage(err, 'selecting folder'));
    }
  }

  async function save() {
    currentSettings.crossfade_seconds = Number(currentSettings.crossfade_seconds) || 0;
    currentSettings.prefetch_seconds = Number(currentSettings.prefetch_seconds) || 15;
    currentSettings.max_cache_mb = Number(currentSettings.max_cache_mb) || 1024;
    currentSettings.ui_scale = Number(currentSettings.ui_scale) || 100;
    onUpdateSettings(currentSettings);
    try {
      await invoke('update_app_settings', { settings: currentSettings });
      await invoke('sync_player_settings', {
        audioQuality: resolveStreamingQuality(currentSettings.streaming_quality, currentSettings.mobile_streaming_quality || 'medium'),
        autoPrefetch: currentSettings.prefetch_next
      });
    } catch (e) {
      console.error(e);
    }
  }

  async function handleClearStreamCache() {
    try {
      await invoke('clear_cache');
      cacheSizeMb = 0;
      onShowToast('Stream cache cleared (0 MB)');
    } catch (e) {
      onShowToast(errorMessage(e, 'clearing cache'));
    }
  }

  async function handleDeleteAllOffline() {
    confirmDeleteOffline = true;
  }

  async function deleteAllOfflineConfirmed() {
    confirmDeleteOffline = false;
    try {
      await invoke('delete_all_offline');
      await loadStorageInfo();
      onShowToast('All offline downloads deleted');
    } catch (e) {
      onShowToast(errorMessage(e, 'deleting downloads'));
    }
  }

  async function handleOpenDownloadFolder() {
    const targetPath = downloadStats.download_dir || currentSettings.custom_download_dir || (detectedLocations[0]?.path || '/storage/emulated/0/Android/media/com.rmusic.stream/RMusic');
    if (typeof window !== 'undefined' && window.AndroidMediaBridge?.openFolderInFileManager) {
      window.AndroidMediaBridge.openFolderInFileManager(targetPath);
      onShowToast('Opening device File Manager...');
      return;
    }
    try {
      await invoke('open_download_dir');
    } catch (e) {
      onShowToast(errorMessage(e, 'opening folder'));
    }
  }

  async function handleExportBackup() {
    try {
      const json = await invoke<string>('export_backup_json');
      const blob = new Blob([json], { type: 'application/json' });
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url;
      a.download = `RMusic_Library_Backup_${new Date().toISOString().slice(0, 10)}.json`;
      a.click();
      URL.revokeObjectURL(url);
      onShowToast('Library backup exported');
    } catch (e) {
      onShowToast(errorMessage(e, 'exporting backup'));
    }
  }

  function handleImportBackupPrompt() {
    const input = document.createElement('input');
    input.type = 'file';
    input.accept = '.json';
    input.onchange = async (e: any) => {
      const file = e.target?.files?.[0];
      if (!file) return;
      const text = await file.text();
      try {
        await invoke('import_backup_json', { jsonStr: text });
        onShowToast('Library imported! Reloading...');
        setTimeout(() => window.location.reload(), 1200);
      } catch (err) {
        onShowToast(errorMessage(err, 'importing backup'));
      }
    };
    input.click();
  }
</script>

<div
  class="fixed inset-0 z-[60] flex items-center justify-center bg-black sm:bg-black/80 sm:backdrop-blur-sm sm:p-4"
  role="dialog"
  aria-modal="true"
  aria-label="Settings"
  tabindex="-1"
  onclick={(e) => { if (e.target === e.currentTarget) onClose(); }}
  onkeydown={(e) => {
    if (e.key === 'Escape') {
      if (mobileSubPage) {
        mobileSubPage = null;
      } else {
        onClose();
      }
    }
  }}
>
  <div class="flex flex-col w-full sm:max-w-2xl md:max-w-4xl h-full sm:h-[88vh] md:h-[82vh] rounded-none sm:rounded-3xl bg-black sm:bg-modal/96 sm:backdrop-blur-3xl border-none sm:ring-1 sm:ring-white/[0.1] shadow-2xl overflow-hidden text-white">
    <!-- BITCHORD HEADER -->
    <div class="flex flex-col px-4 sm:px-6 pt-[calc(var(--safe-top,0px)+0.75rem)] pb-3 border-b border-white/[0.06] shrink-0 bg-black sm:bg-transparent gap-2">
      {#if mobileSubPage}
        <div class="flex items-center justify-between gap-2">
          <div class="flex items-center gap-2.5 min-w-0">
            <button
              type="button"
              onclick={() => (mobileSubPage = null)}
              class="md:hidden h-9 w-9 rounded-full bg-[#18181a] ring-1 ring-white/[0.08] flex items-center justify-center text-white active:scale-95 transition-[background-color,color,transform,opacity,width,height] shrink-0"
              title="Back"
            >
              <Icon name="chevron-left" size={18} />
            </button>
            <h2 class="font-bold text-lg sm:text-xl text-white tracking-tight truncate">
              {mobileSubPage === 'sources' ? 'Sources' : mobileSubPage === 'wifi_quality' ? 'Wi-Fi Quality' : mobileSubPage === 'mobile_quality' ? 'Mobile Data Quality' : mobileSubPage === 'equalizer' ? 'Equalizer & DSP' : mobileSubPage === 'downloads' ? 'Downloads' : mobileSubPage === 'playback' ? 'Playback' : mobileSubPage === 'content' ? 'Region & Content' : mobileSubPage === 'appearance' ? 'Appearance' : mobileSubPage === 'performance' ? 'Performance' : mobileSubPage === 'local_music' ? 'Local Music' : mobileSubPage === 'storage' ? 'Storage' : mobileSubPage === 'backup' ? 'Your Data' : mobileSubPage === 'language' ? 'Language' : 'About'}
            </h2>
          </div>
          <button
            type="button"
            onclick={onClose}
            class="h-8 w-8 rounded-full bg-white/[0.08] hover:bg-white/[0.14] flex items-center justify-center text-white/75 hover:text-white transition-[background-color,color,transform,opacity,width,height] active:scale-95 shrink-0"
            title="Close"
          >
            <Icon name="x" size={15} />
          </button>
        </div>
      {:else}
        <div class="flex items-center justify-between">
          <button
            type="button"
            onclick={onClose}
            class="md:hidden h-9 w-9 rounded-full bg-[#18181a] ring-1 ring-white/[0.08] flex items-center justify-center text-white active:scale-95 transition-[background-color,color,transform,opacity,width,height] shrink-0"
            title="Back"
          >
            <Icon name="chevron-left" size={18} />
          </button>
          <h2 class="hidden md:block font-bold text-xl sm:text-2xl text-white tracking-tight">Settings</h2>
          <button
            type="button"
            onclick={onClose}
            class="hidden md:flex h-8 w-8 rounded-full bg-white/[0.08] hover:bg-white/[0.14] items-center justify-center text-white/75 hover:text-white transition-[background-color,color,transform,opacity,width,height] active:scale-95 shrink-0"
            title="Close"
          >
            <Icon name="x" size={15} />
          </button>
        </div>
        <h2 class="md:hidden font-bold text-2xl text-white tracking-tight pt-0.5">Settings</h2>
      {/if}
    </div>

    <!-- 2-COLUMN DESKTOP BODY + MOBILE DRILL-DOWN -->
    <div class="flex-1 flex min-h-0 overflow-hidden">
      <aside class="hidden md:flex w-56 shrink-0 border-r border-white/[0.06] flex-col p-3 gap-0.5 overflow-y-auto no-scrollbar select-none">
        {#each ([
          { id: null, label: 'Overview', icon: 'settings' },
          { id: 'sources', label: 'Sources', icon: 'music' },
          { id: 'wifi_quality', label: 'Wi-Fi Quality', icon: 'radio' },
          { id: 'mobile_quality', label: 'Mobile Quality', icon: 'smartphone' },
          { id: 'downloads', label: 'Downloads', icon: 'download' },
          { id: 'playback', label: 'Playback', icon: 'play' },
          { id: 'content', label: 'Region & Content', icon: 'globe' },
          { id: 'appearance', label: 'Appearance', icon: 'palette' },
          { id: 'performance', label: 'Performance', icon: 'clock' },
          { id: 'storage', label: 'Storage', icon: 'hard-drive' },
          { id: 'backup', label: 'Your Data', icon: 'archive' },
          { id: 'about', label: 'About', icon: 'info' }
        ] as const) as item}
          <button
            type="button"
            onclick={() => {
              mobileSubPage = item.id;
              if (item.id === 'downloads' || item.id === 'storage') loadStorageInfo();
            }}
            class="w-full flex items-center gap-2.5 px-3 py-2 rounded-xl text-xs font-medium transition-colors {(mobileSubPage ?? null) === item.id ? 'bg-white/[0.12] text-white font-semibold' : 'text-muted-fg hover:text-white hover:bg-white/[0.05]'}"
          >
            <Icon name={item.icon} size={15} class={(mobileSubPage ?? null) === item.id ? 'text-white' : 'text-muted-fg'} />
            <span class="truncate">{item.label}</span>
          </button>
        {/each}

        <div class="h-px bg-white/[0.06] my-1.5 mx-2"></div>

        {#if onOpenYtSync}
          <button
            type="button"
            onclick={() => onOpenYtSync?.()}
            class="w-full flex items-center gap-2.5 px-3 py-2 rounded-xl text-xs font-medium text-muted-fg hover:text-white hover:bg-white/[0.05] transition-colors"
          >
            <Icon name="user" size={15} class="text-muted-fg" />
            <span class="truncate">Account</span>
          </button>
        {/if}
        {#if onOpenListenTogether}
          <button
            type="button"
            onclick={() => onOpenListenTogether?.()}
            class="w-full flex items-center gap-2.5 px-3 py-2 rounded-xl text-xs font-medium text-muted-fg hover:text-white hover:bg-white/[0.05] transition-colors"
          >
            <Icon name="users" size={15} class="text-muted-fg" />
            <span class="truncate">Listen Together</span>
          </button>
        {/if}
        {#if onOpenAudioFx}
          <button
            type="button"
            onclick={() => onOpenAudioFx?.()}
            class="w-full flex items-center gap-2.5 px-3 py-2 rounded-xl text-xs font-medium text-muted-fg hover:text-white hover:bg-white/[0.05] transition-colors"
          >
            <Icon name="sliders" size={15} class="text-muted-fg" />
            <span class="truncate">Equalizer &amp; DSP</span>
          </button>
        {/if}
      </aside>

      <!-- SCROLLABLE BODY (BITCHORD MATTE MONOCHROME GROUPS) -->
      <div
        bind:this={bodyScrollEl}
        onscroll={() => { if ((mobileSubPage ?? null) === null && bodyScrollEl) savedOverviewScroll = bodyScrollEl.scrollTop; }}
        class="flex-1 overflow-y-auto px-4 py-4 sm:px-6 space-y-5 text-sm no-scrollbar pb-20"
      >
          {#if mobileSubPage === null}
            <div class="space-y-5">
            <!-- SEARCH BAR -->
            <div class="relative">
              <input
                type="text"
                bind:value={searchQuery}
                placeholder="Search settings"
                class="w-full h-11 pl-10 pr-9 rounded-2xl bg-[#18181a] border border-white/[0.06] text-sm text-white placeholder-muted-fg/80 focus:outline-none focus:border-white/25 transition-colors"
              />
              <span class="absolute left-3.5 top-1/2 -translate-y-1/2 text-muted-fg"><Icon name="search" size={16} /></span>
              {#if searchQuery}
                <button
                  type="button"
                  onclick={() => (searchQuery = '')}
                  class="absolute right-2.5 top-1/2 -translate-y-1/2 text-muted-fg hover:text-white p-1"
                  aria-label="Clear search"
                >
                  <Icon name="x" size={14} />
                </button>
              {/if}
            </div>

            <!-- GROUPED CARD 1 (Profile, Account & Listen Together) -->
            {#if matches(KW.account) || matches(KW.listen)}
            <div class="rounded-2xl bg-panel sm:bg-white/[0.045] divide-y divide-white/[0.06] overflow-hidden">
              {#if matches(KW.account)}
              <div class="p-4 space-y-2.5">
                <div class="flex items-center justify-between gap-3">
                  <div class="flex items-center gap-3.5 min-w-0">
                    <div class="w-8 h-8 rounded-full bg-white/[0.1] ring-1 ring-white/[0.12] flex items-center justify-center text-white text-xs font-bold shrink-0">
                      {userDisplayName.trim() ? userDisplayName.trim()[0].toUpperCase() : '?'}
                    </div>
                    <div class="min-w-0">
                      <h4 class="text-sm font-semibold text-white truncate">
                        {userDisplayName || 'Display Name'}
                      </h4>
                      <p class="text-xs text-muted-fg truncate mt-0.5">
                        Shown in greeting, avatar &amp; Listen Together
                      </p>
                    </div>
                  </div>
                  {#if !editingName}
                    <button
                      type="button"
                      onclick={() => {
                        draftName = userDisplayName;
                        editingName = true;
                      }}
                      class="px-3 py-1 rounded-full bg-white/[0.08] hover:bg-white/[0.14] text-xs font-semibold text-white transition-colors shrink-0 cursor-pointer"
                    >
                      {userDisplayName ? 'Edit' : 'Set'}
                    </button>
                  {/if}
                </div>
                {#if editingName}
                  <div class="flex items-center gap-2 pt-0.5">
                    <input
                      type="text"
                      bind:value={draftName}
                      maxlength={32}
                      placeholder="Enter your name..."
                      onkeydown={(e) => {
                        if (e.key === 'Enter') saveDisplayName();
                        else if (e.key === 'Escape') { e.stopPropagation(); editingName = false; }
                      }}
                      class="flex-1 px-3 py-1.5 rounded-xl bg-black/50 border border-white/15 text-xs text-white placeholder-muted-fg/80 focus:outline-none focus:border-white/35"
                    />
                    <button
                      type="button"
                      onclick={saveDisplayName}
                      class="px-3 py-1.5 rounded-xl bg-white text-black font-semibold text-xs hover:bg-white/85 transition-colors cursor-pointer shrink-0"
                    >
                      Save
                    </button>
                    <button
                      type="button"
                      onclick={() => (editingName = false)}
                      class="px-2.5 py-1.5 rounded-xl bg-white/[0.07] text-white/75 hover:text-white text-xs font-medium transition-colors cursor-pointer shrink-0"
                    >
                      Cancel
                    </button>
                  </div>
                {/if}
              </div>

              <button
                type="button"
                onclick={() => onOpenYtSync?.()}
                class="w-full p-4 flex items-center justify-between text-left hover:bg-white/[0.04] active:bg-white/[0.06] transition-colors"
              >
                <div class="flex items-center gap-3.5 min-w-0">
                  <div class="w-8 h-8 rounded-full flex items-center justify-center shrink-0 overflow-hidden text-white {isYtLoggedIn ? 'bg-white/10 ring-1 ring-white/25' : ''}">
                    {#if isYtLoggedIn && ytAccountInfo?.avatar}
                      <img src={ytAccountInfo.avatar} alt="" class="w-full h-full object-cover" />
                    {:else if isYtLoggedIn}
                      <span class="text-white font-semibold text-sm">{(ytAccountInfo?.name || 'Y')[0]}</span>
                    {:else}
                      <Icon name="user" size={19} class="text-white" />
                    {/if}
                  </div>
                  <div class="min-w-0 flex-1">
                    <h4 class="text-sm font-semibold text-white truncate">Akun RMusic Cloud</h4>
                    <p class="text-xs text-muted-fg truncate mt-0.5">
                      {isYtLoggedIn ? (ytAccountInfo?.name ? `@${ytAccountInfo.name} • Cloud Sync Aktif` : 'Cloud Sync Aktif') : 'Belum masuk • Sinkronkan PC & HP'}
                    </p>
                  </div>
                </div>
                <Icon name="chevron-right" size={15} class="text-muted-fg/80 shrink-0 ml-2" />
              </button>
              {/if}

              {#if matches(KW.listen)}
              <button
                type="button"
                onclick={() => { onClose(); onOpenListenTogether?.(); }}
                class="w-full p-4 flex items-center justify-between text-left hover:bg-white/[0.04] active:bg-white/[0.06] transition-colors"
              >
                <div class="flex items-center gap-3.5 min-w-0">
                  <div class="w-8 h-8 rounded-full flex items-center justify-center shrink-0 text-white">
                    <Icon name="users" size={19} class="text-white" />
                  </div>
                  <div class="min-w-0 flex-1">
                    <h4 class="text-sm font-semibold text-white truncate">Listen together</h4>
                    <p class="text-xs text-muted-fg truncate mt-0.5">Share a code and play the same music in real-time</p>
                  </div>
                </div>
                <Icon name="chevron-right" size={15} class="text-muted-fg/80 shrink-0 ml-2" />
              </button>
              {/if}
            </div>
            {/if}

            <!-- AUDIO QUALITY HEADER -->
            {#if matches(KW.sources) || matches(KW.wifi) || matches(KW.mobile) || matches(KW.eq)}
            <div class="text-[11px] font-semibold uppercase tracking-wider text-muted-fg/80 px-1 pt-1">
              AUDIO QUALITY
            </div>

            <!-- GROUPED CARD 2 (Audio Quality) -->
            <div class="rounded-2xl bg-panel sm:bg-white/[0.045] divide-y divide-white/[0.06] overflow-hidden">
              {#if matches(KW.sources)}
              <button
                type="button"
                onclick={() => (mobileSubPage = 'sources')}
                class="w-full p-4 flex items-center justify-between text-left hover:bg-white/[0.04] active:bg-white/[0.06] transition-colors"
              >
                <div class="min-w-0 flex-1">
                  <h4 class="text-sm font-semibold text-white truncate">Sources</h4>
                  <p class="text-xs text-muted-fg truncate mt-0.5">Where audio comes from (YouTube Music Master)</p>
                </div>
                <Icon name="chevron-right" size={15} class="text-muted-fg/80 shrink-0 ml-2" />
              </button>
              {/if}

              {#if matches(KW.wifi)}
              <button
                type="button"
                onclick={() => (mobileSubPage = 'wifi_quality')}
                class="w-full p-4 flex items-center justify-between text-left hover:bg-white/[0.04] active:bg-white/[0.06] transition-colors"
              >
                <div class="min-w-0 flex-1">
                  <div class="flex items-center gap-2">
                    <h4 class="text-sm font-semibold text-white">On Wi-Fi</h4>
                    {#if !isCellularNetwork()}
                      <span class="text-[10px] font-semibold tracking-wider px-2 py-0.5 rounded-full bg-white/[0.12] text-white/85">IN USE</span>
                    {/if}
                  </div>
                  <p class="text-xs text-muted-fg mt-0.5">
                    {currentSettings.streaming_quality === 'high' ? 'High Quality (256 kbps AAC/Opus)' : currentSettings.streaming_quality === 'medium' ? 'Standard (128 kbps)' : 'Data Saver (64 kbps)'}
                  </p>
                </div>
                <Icon name="chevron-right" size={15} class="text-muted-fg/80 shrink-0 ml-2" />
              </button>
              {/if}

              {#if matches(KW.mobile)}
              <button
                type="button"
                onclick={() => (mobileSubPage = 'mobile_quality')}
                class="w-full p-4 flex items-center justify-between text-left hover:bg-white/[0.04] active:bg-white/[0.06] transition-colors"
              >
                <div class="min-w-0 flex-1">
                  <div class="flex items-center gap-2">
                    <h4 class="text-sm font-semibold text-white">On mobile data</h4>
                    {#if isCellularNetwork()}
                      <span class="text-[10px] font-semibold tracking-wider px-2 py-0.5 rounded-full bg-white/[0.12] text-white/85">IN USE</span>
                    {/if}
                  </div>
                  <p class="text-xs text-muted-fg mt-0.5">
                    {(currentSettings.mobile_streaming_quality || 'medium') === 'high' ? 'High Quality (256 kbps AAC/Opus)' : (currentSettings.mobile_streaming_quality || 'medium') === 'medium' ? 'Standard (128 kbps)' : 'Data Saver (64 kbps)'}
                  </p>
                </div>
                <Icon name="chevron-right" size={15} class="text-muted-fg/80 shrink-0 ml-2" />
              </button>
              {/if}

              {#if matches(KW.eq)}
              <button
                type="button"
                onclick={() => onOpenAudioFx?.()}
                class="w-full p-4 flex items-center justify-between text-left hover:bg-white/[0.04] active:bg-white/[0.06] transition-colors"
              >
                <div class="min-w-0 flex-1">
                  <div class="flex items-center gap-2">
                    <h4 class="text-sm font-semibold text-white">Equalizer &amp; DSP</h4>
                    <span class="w-1.5 h-1.5 rounded-full bg-white/75"></span>
                  </div>
                  <p class="text-xs text-muted-fg mt-0.5">10-Band Graphic EQ, Preamp &amp; Presets (Preset: {eqPreset})</p>
                </div>
                <Icon name="chevron-right" size={15} class="text-muted-fg/80 shrink-0 ml-2" />
              </button>
              {/if}

              {#if matches(KW.eq) && onOpenConnectedDevices}
              <button
                type="button"
                onclick={() => { onClose(); onOpenConnectedDevices?.(); }}
                class="w-full p-4 flex items-center justify-between text-left hover:bg-white/[0.04] active:bg-white/[0.06] transition-colors"
              >
                <div class="min-w-0 flex-1">
                  <div class="flex items-center gap-2">
                    <h4 class="text-sm font-semibold text-white">Speaker &amp; Output</h4>
                    <Icon name="devices" size={14} class="text-white/70" />
                  </div>
                  <p class="text-xs text-muted-fg mt-0.5">Pilih output speaker &amp; kontrol antar perangkat</p>
                </div>
                <Icon name="chevron-right" size={15} class="text-muted-fg/80 shrink-0 ml-2" />
              </button>
              {/if}
            </div>
            {/if}

            <!-- PREFERENCES & SYSTEM HEADER -->
            {#if matches(KW.downloads) || matches(KW.playback) || matches(KW.content) || matches(KW.appearance) || matches(KW.performance) || matches(KW.storage) || matches(KW.backup) || matches(KW.about)}
            <div class="text-[11px] font-semibold uppercase tracking-wider text-muted-fg/80 px-1 pt-1">
              PREFERENCES &amp; SYSTEM
            </div>

            <!-- GROUPED CARD 3 -->
            <div class="rounded-2xl bg-panel sm:bg-white/[0.045] divide-y divide-white/[0.06] overflow-hidden">
              {#if matches(KW.downloads)}
              <button
                type="button"
                onclick={() => { mobileSubPage = 'downloads'; loadStorageInfo(); }}
                class="w-full p-3.5 sm:p-4 flex items-center justify-between text-left hover:bg-white/[0.04] active:bg-white/[0.06] transition-colors"
              >
                <div class="flex items-center gap-3.5 min-w-0">
                  <div class="w-7 h-7 flex items-center justify-center text-white shrink-0">
                    <Icon name="download" size={18} />
                  </div>
                  <div class="min-w-0 flex-1">
                    <h4 class="text-sm font-semibold text-white">Downloads</h4>
                    <p class="text-xs text-muted-fg mt-0.5">Download quality &amp; storage location</p>
                  </div>
                </div>
                <Icon name="chevron-right" size={15} class="text-muted-fg/80 shrink-0 ml-2" />
              </button>
              {/if}

              {#if matches(KW.playback)}
              <button
                type="button"
                onclick={() => (mobileSubPage = 'playback')}
                class="w-full p-3.5 sm:p-4 flex items-center justify-between text-left hover:bg-white/[0.04] active:bg-white/[0.06] transition-colors"
              >
                <div class="flex items-center gap-3.5 min-w-0">
                  <div class="w-7 h-7 flex items-center justify-center text-white shrink-0">
                    <Icon name="play" size={17} />
                  </div>
                  <div class="min-w-0 flex-1">
                    <h4 class="text-sm font-semibold text-white">Playback</h4>
                    <p class="text-xs text-muted-fg mt-0.5">Crossfade ({currentSettings.crossfade_seconds || 0}s), gapless, normalization</p>
                  </div>
                </div>
                <Icon name="chevron-right" size={15} class="text-muted-fg/80 shrink-0 ml-2" />
              </button>
              {/if}

              {#if matches(KW.content)}
              <button
                type="button"
                onclick={() => (mobileSubPage = 'content')}
                class="w-full p-3.5 sm:p-4 flex items-center justify-between text-left hover:bg-white/[0.04] active:bg-white/[0.06] transition-colors"
              >
                <div class="flex items-center gap-3.5 min-w-0">
                  <div class="w-7 h-7 flex items-center justify-center text-white shrink-0">
                    <Icon name="globe" size={18} />
                  </div>
                  <div class="min-w-0 flex-1">
                    <h4 class="text-sm font-semibold text-white">Content Preferences</h4>
                    <p class="text-xs text-muted-fg mt-0.5">Region ({currentSettings.music_region || 'ID'}), charts &amp; recommendations</p>
                  </div>
                </div>
                <Icon name="chevron-right" size={15} class="text-muted-fg/80 shrink-0 ml-2" />
              </button>
              {/if}

              {#if matches(KW.appearance)}
              <button
                type="button"
                onclick={() => (mobileSubPage = 'appearance')}
                class="w-full p-3.5 sm:p-4 flex items-center justify-between text-left hover:bg-white/[0.04] active:bg-white/[0.06] transition-colors"
              >
                <div class="flex items-center gap-3.5 min-w-0">
                  <div class="w-7 h-7 flex items-center justify-center text-white shrink-0">
                    <Icon name="palette" size={18} />
                  </div>
                  <div class="min-w-0 flex-1">
                    <h4 class="text-sm font-semibold text-white">Appearance</h4>
                    <p class="text-xs text-muted-fg mt-0.5">OLED black theme, background glow, UI scale</p>
                  </div>
                </div>
                <Icon name="chevron-right" size={15} class="text-muted-fg/80 shrink-0 ml-2" />
              </button>
              {/if}

              {#if matches(KW.performance)}
              <button
                type="button"
                onclick={() => (mobileSubPage = 'performance')}
                class="w-full p-3.5 sm:p-4 flex items-center justify-between text-left hover:bg-white/[0.04] active:bg-white/[0.06] transition-colors"
              >
                <div class="flex items-center gap-3.5 min-w-0">
                  <div class="w-7 h-7 flex items-center justify-center text-white shrink-0">
                    <Icon name="clock" size={18} />
                  </div>
                  <div class="min-w-0 flex-1">
                    <h4 class="text-sm font-semibold text-white">Performance</h4>
                    <p class="text-xs text-muted-fg mt-0.5">LRU cache ({currentSettings.max_cache_mb || 1024} MB), high performance mode</p>
                  </div>
                </div>
                <Icon name="chevron-right" size={15} class="text-muted-fg/80 shrink-0 ml-2" />
              </button>
              {/if}

              {#if matches(KW.storage)}
              <button
                type="button"
                onclick={() => { mobileSubPage = 'storage'; loadStorageInfo(); }}
                class="w-full p-3.5 sm:p-4 flex items-center justify-between text-left hover:bg-white/[0.04] active:bg-white/[0.06] transition-colors"
              >
                <div class="flex items-center gap-3.5 min-w-0">
                  <div class="w-7 h-7 flex items-center justify-center text-white shrink-0">
                    <Icon name="hard-drive" size={18} />
                  </div>
                  <div class="min-w-0 flex-1">
                    <h4 class="text-sm font-semibold text-white">Storage</h4>
                    <p class="text-xs text-muted-fg mt-0.5">Stream cache &amp; offline storage management</p>
                  </div>
                </div>
                <Icon name="chevron-right" size={15} class="text-muted-fg/80 shrink-0 ml-2" />
              </button>
              {/if}

              {#if matches(KW.backup)}
              <button
                type="button"
                onclick={() => (mobileSubPage = 'backup')}
                class="w-full p-3.5 sm:p-4 flex items-center justify-between text-left hover:bg-white/[0.04] active:bg-white/[0.06] transition-colors"
              >
                <div class="flex items-center gap-3.5 min-w-0">
                  <div class="w-7 h-7 flex items-center justify-center text-white shrink-0">
                    <Icon name="archive" size={18} />
                  </div>
                  <div class="min-w-0 flex-1">
                    <h4 class="text-sm font-semibold text-white">Your data</h4>
                    <p class="text-xs text-muted-fg mt-0.5">Backup &amp; restore playlists (JSON)</p>
                  </div>
                </div>
                <Icon name="chevron-right" size={15} class="text-muted-fg/80 shrink-0 ml-2" />
              </button>
              {/if}

              {#if matches(KW.about)}
              <button
                type="button"
                onclick={() => (mobileSubPage = 'about')}
                class="w-full p-3.5 sm:p-4 flex items-center justify-between text-left hover:bg-white/[0.04] active:bg-white/[0.06] transition-colors"
              >
                <div class="flex items-center gap-3.5 min-w-0">
                  <div class="w-7 h-7 flex items-center justify-center text-white shrink-0">
                    <Icon name="info" size={18} />
                  </div>
                  <div class="min-w-0 flex-1">
                    <h4 class="text-sm font-semibold text-white">Miscellaneous</h4>
                    <p class="text-xs text-muted-fg mt-0.5">RMusic v0.6.0, licenses, open source</p>
                  </div>
                </div>
                <Icon name="chevron-right" size={15} class="text-muted-fg/80 shrink-0 ml-2" />
              </button>
              {/if}
            </div>
            {/if}

            {#if searchQuery.trim() && !Object.values(KW).some((k) => matches(k))}
              <div class="rounded-2xl bg-panel sm:bg-white/[0.045] p-6 text-center text-xs text-muted-fg">
                No settings match "{searchQuery.trim()}"
              </div>
            {/if}
            </div>
          {:else}
            {#snippet storageLocationSection()}
              <div class="p-4 space-y-3.5">
                <div class="flex items-start justify-between gap-3">
                  <div>
                    <h4 class="text-sm font-semibold text-white">Offline Storage Location</h4>
                    <p class="text-xs text-muted-fg mt-0.5">Save downloaded music to Internal Storage, SD Card, or a custom folder</p>
                  </div>
                  <button
                    type="button"
                    onclick={() => loadStorageInfo()}
                    disabled={isScanningStorage}
                    class="px-2.5 py-1 rounded-full bg-white/[0.07] hover:bg-white/[0.12] text-white/85 text-[11px] font-medium transition-[background-color,color,transform,opacity,width,height] active:scale-95 shrink-0 flex items-center gap-1.5 disabled:opacity-50"
                  >
                    <Icon name="refresh" size={12} class={isScanningStorage ? 'animate-spin' : ''} />
                    <span>{isScanningStorage ? 'Scanning...' : 'Rescan'}</span>
                  </button>
                </div>

                <!-- Detected Storage Volumes (Internal + SD Card 1-Tap Cards) -->
                {#if detectedLocations.length > 0}
                  <div class="space-y-2">
                    <div class="text-[11px] font-semibold uppercase tracking-wider text-muted-fg/80">Storage Volumes</div>
                    {#each detectedLocations as loc}
                      {@const selected = isLocationSelected(loc)}
                      <button
                        type="button"
                        onclick={() => setCustomDownloadDir(loc.path)}
                        class="w-full flex items-center justify-between p-3 rounded-xl text-left transition-[background-color,color,transform,opacity,width,height] {selected ? 'bg-white/[0.1] ring-1 ring-inset ring-white/30 text-white' : 'bg-white/[0.04] text-white/80 hover:bg-white/[0.07]'}"
                      >
                        <div class="flex items-center gap-3 min-w-0">
                          <div class="w-9 h-9 rounded-lg bg-white/[0.07] text-white flex items-center justify-center shrink-0">
                            <Icon name={loc.is_removable ? 'hard-drive' : 'smartphone'} size={17} />
                          </div>
                          <div class="min-w-0 flex-1">
                            <div class="text-xs font-semibold text-white flex items-center gap-1.5">
                              <span>{loc.label}</span>
                              {#if selected}
                                <span class="text-[10px] bg-white/[0.14] text-white px-2 py-0.5 rounded-full font-semibold">Active</span>
                              {/if}
                            </div>
                            <p class="text-[11px] text-muted-fg truncate mt-0.5">{loc.path}</p>
                          </div>
                        </div>
                        <div class="h-4 w-4 rounded-full border flex items-center justify-center shrink-0 ml-2 {selected ? 'border-white bg-white text-black' : 'border-white/30'}">
                          {#if selected}
                            <Icon name="check" size={10} />
                          {/if}
                        </div>
                      </button>
                    {/each}
                  </div>
                {/if}

                <!-- Active Folder Summary -->
                <div class="p-3 rounded-xl bg-white/[0.035] space-y-1">
                  <div class="text-[11px] font-semibold text-muted-fg flex items-center justify-between">
                    <span>Active Folder</span>
                    <span class="text-white/85 font-mono text-[10px] bg-white/[0.1] px-2 py-0.5 rounded-full">Writable</span>
                  </div>
                  <div class="text-xs font-mono text-white break-all select-all">
                    {downloadStats.download_dir || currentSettings.custom_download_dir || 'Default App Storage'}
                  </div>
                </div>

                <!-- Folder Actions -->
                <div class="flex flex-wrap gap-2">
                  <button
                    type="button"
                    onclick={handlePickFolder}
                    class="flex-1 min-w-[140px] py-2.5 px-3 rounded-xl bg-white/[0.09] hover:bg-white/[0.14] text-white font-semibold text-xs flex items-center justify-center gap-2 transition-[background-color,color,transform,opacity,width,height] active:scale-95"
                  >
                    <Icon name="folder" size={14} />
                    <span>Choose Folder...</span>
                  </button>
                  <button
                    type="button"
                    onclick={() => setCustomDownloadDir('')}
                    class="py-2.5 px-3 rounded-xl bg-white/[0.05] hover:bg-white/[0.1] text-white/75 font-semibold text-xs transition-[background-color,color,transform,opacity,width,height] active:scale-95"
                  >
                    Reset Default
                  </button>
                  <button
                    type="button"
                    onclick={() => handleOpenDownloadFolder()}
                    class="py-2.5 px-3 rounded-xl bg-white/[0.05] hover:bg-white/[0.1] text-white/75 font-semibold text-xs flex items-center gap-1.5 transition-[background-color,color,transform,opacity,width,height] active:scale-95"
                    title="Open Folder in File Manager"
                  >
                    <Icon name="external-link" size={13} />
                    <span>Open</span>
                  </button>
                </div>

                <!-- Optional Manual Path Entry (Collapsed by Default for Clean UI) -->
                <div>
                  <button
                    type="button"
                    onclick={() => (showManualPath = !showManualPath)}
                    class="text-[11px] font-medium text-muted-fg hover:text-white transition-colors"
                  >
                    {showManualPath ? 'Hide manual folder path' : 'Enter custom folder path manually...'}
                  </button>
                  {#if showManualPath}
                    <div class="flex gap-2 mt-2">
                      <input
                        type="text"
                        bind:value={customDirInput}
                        placeholder="e.g. D:\Music or /storage/XXXX-XXXX/Music"
                        class="flex-1 px-3 py-2 rounded-xl bg-white/[0.05] border border-white/[0.08] text-white text-xs placeholder-muted-fg/80 focus:outline-none focus:border-white/30"
                      />
                      <button
                        type="button"
                        onclick={() => setCustomDownloadDir(customDirInput)}
                        class="px-3.5 py-2 rounded-xl bg-white text-abyss font-semibold text-xs hover:bg-white/85 transition-[background-color,color,transform,opacity,width,height] shrink-0 active:scale-95"
                      >
                        Apply
                      </button>
                    </div>
                  {/if}
                </div>
              </div>
            {/snippet}

            <!-- ============================================== -->
            <!-- SUB-PAGE DETAILS (Deep Menus)                   -->
            <!-- ============================================== -->
            {#if mobileSubPage === 'sources'}
              <div class="rounded-2xl bg-panel sm:bg-white/[0.045] divide-y divide-white/[0.06] overflow-hidden">
                <div class="p-4 flex items-center justify-between">
                  <div>
                    <h4 class="font-semibold text-white text-sm">YouTube Music Master</h4>
                    <p class="text-xs text-muted-fg mt-0.5">Direct 256k AAC / Opus Master Audio Stream</p>
                  </div>
                  <span class="text-xs font-semibold text-white/85 bg-white/[0.12] px-2.5 py-1 rounded-full">Active</span>
                </div>
                <button
                  type="button"
                  onclick={() => { onClose(); onOpenLocalScanner?.(); }}
                  class="w-full p-4 flex items-center justify-between text-left hover:bg-white/[0.04] transition-colors"
                >
                  <div>
                    <h4 class="font-semibold text-white text-sm">Local Storage File Scanner</h4>
                    <p class="text-xs text-muted-fg mt-0.5">Scan &amp; play local FLAC/MP3 files on your device</p>
                  </div>
                  <span class="text-xs font-semibold text-white bg-white/10 hover:bg-white/20 px-3 py-1 rounded-full transition-colors flex items-center gap-1.5">
                    <span>Open Scanner</span>
                    <Icon name="external-link" size={12} />
                  </span>
                </button>
              </div>

            {:else if mobileSubPage === 'wifi_quality' || mobileSubPage === 'mobile_quality'}
              <div class="rounded-2xl bg-panel sm:bg-white/[0.045] divide-y divide-white/[0.06] overflow-hidden">
                {#each [
                  { id: 'high', label: 'High Quality (256 kbps AAC/Opus)', desc: 'Highest YouTube Music streaming fidelity' },
                  { id: 'medium', label: 'Standard (128 kbps)', desc: 'Balanced bandwidth and clarity' },
                  { id: 'low', label: 'Data Saver (64 kbps Opus)', desc: 'Minimum mobile data usage' }
                ] as opt}
                  <button
                    type="button"
                    onclick={async () => {
                      if (mobileSubPage === 'wifi_quality') {
                        currentSettings.streaming_quality = opt.id;
                      } else {
                        currentSettings.mobile_streaming_quality = opt.id;
                      }
                      await save();
                      onShowToast(`Quality set to: ${opt.label}`);
                    }}
                    class="w-full p-4 flex items-center justify-between text-left hover:bg-white/[0.04] active:bg-white/[0.06] transition-colors"
                  >
                    <div>
                      <h4 class="font-semibold text-sm text-white">{opt.label}</h4>
                      <p class="text-xs text-muted-fg mt-0.5">{opt.desc}</p>
                    </div>
                    {#if (mobileSubPage === 'wifi_quality' ? currentSettings.streaming_quality : currentSettings.mobile_streaming_quality) === opt.id}
                      <span class="text-white"><Icon name="check" size={16} /></span>
                    {/if}
                  </button>
                {/each}
              </div>

            {:else if mobileSubPage === 'downloads'}
              <div class="rounded-2xl bg-panel sm:bg-white/[0.045] divide-y divide-white/[0.06] overflow-hidden">
                <div class="p-4 space-y-2">
                  <div class="text-[11px] font-semibold text-muted-fg">Download Quality</div>
                  <div class="grid grid-cols-3 gap-2">
                    {#each [
                      { id: 'high', label: 'High' },
                      { id: 'medium', label: 'Medium' },
                      { id: 'low', label: 'Saver' }
                    ] as opt}
                      <button
                        type="button"
                        onclick={async () => {
                          currentSettings.download_quality = opt.id;
                          await save();
                          onShowToast(`Download quality: ${opt.label}`);
                        }}
                        class="py-2 rounded-xl text-xs font-semibold transition-[background-color,color,transform,opacity,width,height] active:scale-95 {currentSettings.download_quality === opt.id ? 'bg-white text-black shadow' : 'bg-white/[0.07] text-white/75 hover:bg-white/[0.12]'}"
                      >
                        {opt.label}
                      </button>
                    {/each}
                  </div>
                </div>

                {@render storageLocationSection()}

                <div class="p-4 flex items-center justify-between">
                  <div>
                    <h4 class="text-sm font-semibold text-white">Download Manager</h4>
                    <p class="text-xs text-muted-fg mt-0.5">{downloadStats.count} saved tracks ({((downloadStats.total_bytes || 0) / 1024 / 1024).toFixed(1)} MB)</p>
                  </div>
                  <button
                    type="button"
                    onclick={() => { onClose(); onOpenDownloadsManager(); }}
                    class="px-3.5 py-1.5 rounded-full bg-white text-black font-semibold text-xs hover:bg-white/85 transition-colors cursor-pointer"
                  >
                    Open
                  </button>
                </div>
              </div>

            {:else if mobileSubPage === 'playback'}
              <div class="rounded-2xl bg-panel sm:bg-white/[0.045] divide-y divide-white/[0.06] overflow-hidden">
                <div class="p-4 space-y-2.5">
                  <div class="flex items-center justify-between">
                    <h4 class="text-sm font-semibold text-white">Crossfade</h4>
                    <span class="text-xs font-mono tabular-nums text-muted-fg">{currentSettings.crossfade_seconds || 0}s</span>
                  </div>
                  <input
                    type="range"
                    min="0"
                    max="12"
                    step="1"
                    bind:value={currentSettings.crossfade_seconds}
                    onchange={save}
                    class="am-range w-full"
                  />
                  <p class="text-xs text-muted-fg">Smooth gapless transitions between tracks</p>
                </div>

                <div class="p-4 flex items-center justify-between gap-3">
                  <div>
                    <h4 class="text-sm font-semibold text-white">Gapless Audio Prefetch</h4>
                    <p class="text-xs text-muted-fg mt-0.5">Preloads 15 seconds of the next track for instant playback</p>
                  </div>
                  <input
                    type="checkbox"
                    bind:checked={currentSettings.prefetch_next}
                    onchange={save}
                    class="am-toggle shrink-0"
                  />
                </div>

                <div class="p-4 flex items-center justify-between gap-3">
                  <div>
                    <h4 class="text-sm font-semibold text-white">Audio Normalization</h4>
                    <p class="text-xs text-muted-fg mt-0.5">Balances volume levels across all tracks</p>
                  </div>
                  <input
                    type="checkbox"
                    bind:checked={currentSettings.audio_normalization}
                    onchange={save}
                    class="am-toggle shrink-0"
                  />
                </div>
              </div>

            {:else if mobileSubPage === 'content'}
              <div class="rounded-2xl bg-panel sm:bg-white/[0.045] divide-y divide-white/[0.06] overflow-hidden">
                <div class="px-4 py-3 bg-white/[0.02]">
                  <p class="text-xs text-muted-fg">Choose your music region for home recommendations:</p>
                </div>
                {#each [
                  { id: 'ID', name: 'Indonesia', desc: 'Top Indo Hits, Local Pop, Viral Charts' },
                  { id: 'JP', name: 'Japan', desc: 'J-Pop, Anime OST, J-Rock, City Pop' },
                  { id: 'KR', name: 'South Korea', desc: 'K-Pop Chart, Melon Top 100, K-Drama OST' },
                  { id: 'US', name: 'Global / US', desc: 'Billboard Hot 100, Today\'s Top Hits' },
                  { id: 'GB', name: 'United Kingdom', desc: 'Official UK Top 40, British Indie' }
                ] as reg}
                  <button
                    type="button"
                    onclick={async () => {
                      currentSettings.music_region = reg.id;
                      await save();
                      onShowToast(`Region switched to ${reg.name} (${reg.id})`);
                    }}
                    class="w-full p-4 flex items-center justify-between text-left hover:bg-white/[0.04] active:bg-white/[0.06] transition-colors cursor-pointer"
                  >
                    <div class="flex items-center gap-3.5">
                      <span class="w-9 h-9 rounded-xl bg-white/[0.07] text-xs font-mono font-bold tracking-wide text-white/85 flex items-center justify-center shrink-0">{reg.id}</span>
                      <div>
                        <h4 class="text-sm font-semibold text-white">{reg.name}</h4>
                        <p class="text-xs text-muted-fg mt-0.5">{reg.desc}</p>
                      </div>
                    </div>
                    {#if (currentSettings.music_region || 'ID') === reg.id}
                      <span class="text-white"><Icon name="check" size={16} /></span>
                    {/if}
                  </button>
                {/each}
              </div>

            {:else if mobileSubPage === 'appearance'}
              <div class="rounded-2xl bg-panel sm:bg-white/[0.045] divide-y divide-white/[0.06] overflow-hidden">
                <div class="p-4 flex items-center justify-between gap-3">
                  <div>
                    <h4 class="text-sm font-semibold text-white">Adaptive Artwork Tint</h4>
                    <p class="text-xs text-muted-fg mt-0.5">Match player ambient glow to active track artwork</p>
                  </div>
                  <input
                    type="checkbox"
                    bind:checked={currentSettings.dynamic_theme}
                    onchange={save}
                    class="am-toggle shrink-0"
                  />
                </div>

                <div class="p-4 space-y-2.5">
                  <h4 class="text-sm font-semibold text-white">Background Mode</h4>
                  <div class="grid grid-cols-3 gap-2">
                    <button
                      type="button"
                      onclick={() => { currentSettings.ambient_mesh_mode = 'oled'; save(); }}
                      class="p-2.5 rounded-xl text-xs text-center transition-[background-color,color,transform,opacity,width,height] cursor-pointer {currentSettings.ambient_mesh_mode === 'oled' ? 'bg-white/[0.12] ring-1 ring-inset ring-white/40 text-white font-semibold' : 'bg-white/[0.04] text-muted-fg hover:text-white'}"
                    >
                      OLED Black
                    </button>
                    <button
                      type="button"
                      onclick={() => { currentSettings.ambient_mesh_mode = 'fluid'; save(); }}
                      class="p-2.5 rounded-xl text-xs text-center transition-[background-color,color,transform,opacity,width,height] cursor-pointer {currentSettings.ambient_mesh_mode === 'fluid' ? 'bg-white/[0.12] ring-1 ring-inset ring-white/40 text-white font-semibold' : 'bg-white/[0.04] text-muted-fg hover:text-white'}"
                    >
                      Fluid Mesh
                    </button>
                    <button
                      type="button"
                      onclick={() => { currentSettings.ambient_mesh_mode = 'vibrant'; save(); }}
                      class="p-2.5 rounded-xl text-xs text-center transition-[background-color,color,transform,opacity,width,height] cursor-pointer {currentSettings.ambient_mesh_mode === 'vibrant' ? 'bg-white/[0.12] ring-1 ring-inset ring-white/40 text-white font-semibold' : 'bg-white/[0.04] text-muted-fg hover:text-white'}"
                    >
                      Vibrant Glow
                    </button>
                  </div>
                </div>

                <div class="p-4 space-y-2.5">
                  <div class="flex items-center justify-between">
                    <h4 class="text-sm font-semibold text-white">Text UI Scale</h4>
                    <span class="text-xs font-mono tabular-nums text-muted-fg">{currentSettings.ui_scale || 100}%</span>
                  </div>
                  <input
                    type="range"
                    min="80"
                    max="125"
                    step="5"
                    bind:value={currentSettings.ui_scale}
                    onchange={() => {
                      save();
                      document.documentElement.style.fontSize = `${(currentSettings.ui_scale / 100) * 16}px`;
                    }}
                    class="am-range w-full"
                  />
                </div>
              </div>

            {:else if mobileSubPage === 'storage'}
              <div class="rounded-2xl bg-panel sm:bg-white/[0.045] divide-y divide-white/[0.06] overflow-hidden">
                {@render storageLocationSection()}

                <div class="p-4 flex items-center justify-between">
                  <div>
                    <h4 class="text-sm font-semibold text-white">Stream Cache</h4>
                    <p class="text-xs text-muted-fg mt-0.5">Current audio cache: {cacheSizeMb !== null ? `${cacheSizeMb.toFixed(1)} MB` : 'Calculating...'}</p>
                  </div>
                  <button
                    type="button"
                    onclick={handleClearStreamCache}
                    class="px-3.5 py-1.5 rounded-full bg-white/10 hover:bg-white/20 text-xs font-semibold text-white transition-colors cursor-pointer"
                  >
                    Clear
                  </button>
                </div>
                <div class="p-4 flex items-center justify-between">
                  <div>
                    <h4 class="text-sm font-semibold text-rose-400">Delete All Offline Songs</h4>
                    <p class="text-xs text-muted-fg mt-0.5">Removes all downloaded MP3/FLAC files</p>
                  </div>
                  <button
                    type="button"
                    onclick={handleDeleteAllOffline}
                    class="px-3.5 py-1.5 rounded-full bg-rose-500/15 text-rose-400 hover:bg-rose-500 hover:text-white text-xs font-semibold transition-colors cursor-pointer"
                  >
                    Delete
                  </button>
                </div>
              </div>

            {:else if mobileSubPage === 'backup'}
              <div class="rounded-2xl bg-panel sm:bg-white/[0.045] divide-y divide-white/[0.06] overflow-hidden">
                <div class="p-4 flex items-center justify-between">
                  <div>
                    <h4 class="text-sm font-semibold text-white">Export Library Backup</h4>
                    <p class="text-xs text-muted-fg mt-0.5">Save playlists &amp; liked songs to JSON</p>
                  </div>
                  <button
                    type="button"
                    onclick={handleExportBackup}
                    class="px-3.5 py-1.5 rounded-full bg-white text-black font-semibold text-xs hover:bg-white/85 transition-colors cursor-pointer"
                  >
                    Export
                  </button>
                </div>
                <div class="p-4 flex items-center justify-between">
                  <div>
                    <h4 class="text-sm font-semibold text-white">Import Library Backup</h4>
                    <p class="text-xs text-muted-fg mt-0.5">Restore playlists from a JSON backup file</p>
                  </div>
                  <button
                    type="button"
                    onclick={handleImportBackupPrompt}
                    class="px-3.5 py-1.5 rounded-full bg-white/10 hover:bg-white/20 text-white font-semibold text-xs transition-colors cursor-pointer"
                  >
                    Choose File
                  </button>
                </div>
              </div>

            {:else if mobileSubPage === 'performance'}
              <div class="rounded-2xl bg-panel sm:bg-white/[0.045] divide-y divide-white/[0.06] overflow-hidden">
                <div class="p-4 space-y-2.5">
                  <div class="flex items-center justify-between">
                    <h4 class="text-sm font-semibold text-white">Max Disk Cache Limit (LRU)</h4>
                    <span class="text-xs font-mono tabular-nums text-white">{currentSettings.max_cache_mb || 512} MB</span>
                  </div>
                  <input
                    type="range"
                    min="128"
                    max="2048"
                    step="128"
                    bind:value={currentSettings.max_cache_mb}
                    onchange={save}
                    class="am-range w-full"
                  />
                  <p class="text-xs text-muted-fg">Caches recently streamed tracks for instant offline replay.</p>
                </div>
                <div class="p-4 flex items-center justify-between gap-3">
                  <div class="min-w-0 pr-3">
                    <h4 class="text-sm font-semibold text-white">High Performance Mode</h4>
                    <p class="text-xs text-muted-fg mt-0.5">Disable heavy blur &amp; UI transitions for smoother frame rates</p>
                  </div>
                  <input
                    type="checkbox"
                    bind:checked={currentSettings.high_performance_mode}
                    onchange={save}
                    class="am-toggle shrink-0"
                  />
                </div>
              </div>

            {:else}
              <!-- DEFAULT ABOUT / MISC -->
              <div class="rounded-2xl bg-panel sm:bg-white/[0.045] p-6 space-y-3 text-center">
                <div class="h-14 w-14 rounded-2xl bg-black/60 ring-1 ring-inset ring-white/[0.1] flex items-center justify-center p-2 mx-auto shadow-md">
                  <img src="/logo.png" alt="RMusic" class="h-full w-full object-contain" />
                </div>
                <h3 class="text-base font-bold text-white">RMusic v0.6.0</h3>
                <p class="text-xs text-muted-fg">Zero-Copy Rust Audio Engine • Zero Ads</p>
                <div class="pt-1 text-xs text-muted-fg">
                  High-Performance Music Streaming Client
                </div>
              </div>
            {/if}
          {/if}
      </div>
    </div>
  </div>

  <ConfirmDialog
    open={confirmDeleteOffline}
    title="Delete Offline Downloads"
    message="Delete all downloaded offline tracks? This action cannot be undone."
    confirmLabel="Delete All"
    onCancel={() => (confirmDeleteOffline = false)}
    onConfirm={deleteAllOfflineConfirmed}
  />
</div>
