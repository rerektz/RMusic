<script lang="ts">
  import Icon from './Icon.svelte';

  interface Props {
    isDetailView: boolean;
    isScrolled?: boolean;
    ambientMeshMode?: string;
    navHistoryLength: number;
    navForwardHistoryLength: number;
    hasViewingLocalPlaylist: boolean;
    activeNav: string;
    greeting: string;
    userDisplayName?: string;
    offlineModeOnly: boolean;
    isOnline?: boolean;
    searchQuery: string;
    suggestions: string[];
    downloadedCount: number;
    isYtLoggedIn?: boolean;
    ytAccountInfo?: { name?: string | null; email?: string | null; avatar?: string | null };
    onOpenSettings: () => void;
    onGoBack: () => void;
    onGoForward: () => void;
    onOpenStats: () => void;
    onSearchInput: (e: Event) => void;
    onExecuteSearch: (query?: string) => void;
    onClearSearch: () => void;
    onNavigateTo: (nav: string) => void;
    onOpenYtSync: () => void;
    onOpenImport: () => void;
    onOpenListenTogether?: () => void;
    onOpenCreatePlaylist: () => void;
    onToggleMiniPiP: () => void;
    onWindowMinimize: () => void;
    onWindowMaximize: () => void;
    onWindowClose: () => void;
  }

  let {
    isDetailView,
    isScrolled = false,
    ambientMeshMode,
    navHistoryLength,
    navForwardHistoryLength,
    hasViewingLocalPlaylist,
    activeNav,
    greeting,
    userDisplayName = '',
    offlineModeOnly,
    isOnline = true,
    searchQuery = $bindable(''),
    suggestions,
    downloadedCount,
    isYtLoggedIn = false,
    ytAccountInfo = {},
    onOpenSettings,
    onGoBack,
    onGoForward,
    onOpenStats,
    onSearchInput,
    onExecuteSearch,
    onClearSearch,
    onNavigateTo,
    onOpenYtSync,
    onOpenImport,
    onOpenListenTogether,
    onOpenCreatePlaylist,
    onToggleMiniPiP,
    onWindowMinimize,
    onWindowMaximize,
    onWindowClose
  }: Props = $props();

  let showProfileMenu = $state(false);
  let displayInitial = $derived(
    (userDisplayName?.trim() || ytAccountInfo?.name?.trim() || '')[0]?.toUpperCase() || ''
  );
</script>

<header data-tauri-drag-region class="flex min-h-12 md:h-12 shrink-0 items-center justify-between px-4 md:px-5 border-b transition-colors duration-200 {isScrolled ? 'bc-glass md:bg-abyss/70 md:backdrop-blur-2xl border-white/[0.06]' : 'bg-abyss border-transparent md:bg-transparent md:backdrop-blur-none'} relative z-50 gap-3 select-none pt-[calc(var(--safe-top,0px)+0.5rem)] pb-2 md:pt-0 md:pb-0" aria-label="App header">
  {#snippet avatarContent(iconSize: number)}
    {#if isYtLoggedIn && ytAccountInfo?.avatar}
      <img src={ytAccountInfo.avatar} alt="" class="w-full h-full object-cover" />
    {:else if displayInitial}
      <span class="text-xs font-bold text-white leading-none">{displayInitial}</span>
    {:else}
      <Icon name="user" size={iconSize} class="text-white/85" />
    {/if}
  {/snippet}
  <!-- DESKTOP LEFT: Nav History (< and >) — calm bare arrows like Aeri -->
  <div class="hidden md:flex items-center gap-0.5 shrink-0" data-tauri-drag-region="false">
    <button
      type="button"
      onclick={onGoBack}
      disabled={navHistoryLength === 0 && !hasViewingLocalPlaylist}
      class="flex h-7 w-7 items-center justify-center rounded-full text-white/75 hover:text-white hover:bg-white/[0.08] disabled:opacity-25 disabled:pointer-events-none active:scale-92 transition-[background-color,color,transform] cursor-pointer"
      title="Back"
      aria-label="Back"
    >
      <Icon name="chevron-left" size={17} />
    </button>
    <button
      type="button"
      onclick={onGoForward}
      disabled={navForwardHistoryLength === 0}
      class="flex h-7 w-7 items-center justify-center rounded-full text-white/75 hover:text-white hover:bg-white/[0.08] disabled:opacity-25 disabled:pointer-events-none active:scale-92 transition-[background-color,color,transform] cursor-pointer"
      title="Forward"
      aria-label="Forward"
    >
      <Icon name="chevron-right" size={17} />
    </button>
  </div>

  <!-- MOBILE CONTEXTUAL HEADER -->
  <div class="flex md:hidden items-center justify-between w-full min-w-0 relative" data-tauri-drag-region="false">
    {#if activeNav === 'home'}
      <div class="flex items-center gap-2.5 min-w-0">
        <img src="/logo.png" alt="RMusic" class="w-7 h-7 rounded-lg object-cover ring-1 ring-white/[0.1] shrink-0" />
        <span class="text-[17px] font-bold tracking-tight text-white">RMusic</span>
        {#if offlineModeOnly}
          <span class="text-[11px] font-medium text-white/75 bg-white/[0.08] px-2 py-0.5 rounded-full leading-none">Offline</span>
        {:else if !isOnline}
          <span class="text-[11px] font-medium text-red-400 bg-red-500/10 px-2 py-0.5 rounded-full leading-none">No Connection</span>
        {/if}
      </div>

      <!-- Sleek Single-Ring Glass Avatar -->
      <button
        type="button"
        onclick={onOpenSettings}
        class="h-9 w-9 rounded-full overflow-hidden bg-panel ring-1 ring-white/[0.12] flex items-center justify-center text-white/85 active:scale-95 transition-transform shrink-0"
        title={userDisplayName ? `${userDisplayName} • Settings` : 'Settings'}
      >
        {@render avatarContent(16)}
      </button>

    {:else if activeNav === 'explore'}
      <h1 class="{isScrolled ? 'text-[17px]' : 'text-[24px]'} leading-none font-bold text-white tracking-tight transition-[background-color,color,transform,opacity,width,height] duration-200">Explore</h1>
      <button
        type="button"
        onclick={onOpenSettings}
        class="h-9 w-9 rounded-full overflow-hidden bg-panel ring-1 ring-white/[0.12] flex items-center justify-center text-white/85 active:scale-95 transition-transform shrink-0"
        title={userDisplayName ? `${userDisplayName} • Settings` : 'Settings'}
      >
        {@render avatarContent(16)}
      </button>

    {:else if activeNav === 'search'}
      <!-- Mobile Pill Search Bar with Live Autocomplete Suggestions -->
      <div class="w-full flex items-center gap-2.5 relative">
        <div class="relative flex-1 min-w-0">
          <input
            type="search"
            data-mobile-search
            bind:value={searchQuery}
            oninput={onSearchInput}
            onkeydown={(e) => e.key === 'Enter' && onExecuteSearch()}
            placeholder="Search songs, artists, or albums..."
            class="w-full h-10 rounded-full bg-white/[0.07] ring-1 ring-inset ring-white/[0.1] pl-10 pr-9 text-sm text-white placeholder-muted-fg outline-none focus:ring-white/25"
          />
          <Icon name="search" size={16} class="absolute left-3.5 top-1/2 -translate-y-1/2 text-muted-fg pointer-events-none" />
          {#if searchQuery}
            <button
              type="button"
              onclick={onClearSearch}
              class="absolute right-2.5 top-1/2 -translate-y-1/2 text-muted-fg active:text-white p-1"
            >
              <Icon name="x" size={16} />
            </button>
          {/if}
        </div>
        <button
          type="button"
          onclick={onOpenSettings}
          class="h-9 w-9 shrink-0 rounded-full overflow-hidden bg-panel ring-1 ring-white/[0.12] flex items-center justify-center text-white/85 active:scale-95 transition-transform"
          title={userDisplayName ? `${userDisplayName} • Settings` : 'Settings'}
        >
          {@render avatarContent(16)}
        </button>

        {#if suggestions.length > 0}
          <div class="absolute left-0 right-0 top-full mt-2 z-50 rounded-2xl border border-white/10 bg-panel p-1.5 shadow-2xl max-h-64 overflow-y-auto">
            {#each suggestions as s}
              <button
                type="button"
                onclick={() => onExecuteSearch(s)}
                class="flex w-full items-center gap-3 rounded-xl px-3.5 py-2.5 text-left text-sm text-white/90 active:bg-white/10 truncate"
              >
                <Icon name="search" size={15} class="text-muted-fg shrink-0" />
                <span class="truncate">{s}</span>
              </button>
            {/each}
          </div>
        {/if}
      </div>

    {:else if activeNav === 'library'}
      <h1 class="{isScrolled ? 'text-[17px]' : 'text-[24px]'} leading-none font-bold text-white tracking-tight transition-[background-color,color,transform,opacity,width,height] duration-200">Library</h1>
      <!-- BitChord Unified History + Avatar Capsule -->
      <div class="rounded-full bg-panel ring-1 ring-white/[0.12] p-1 flex items-center gap-1 shrink-0">
        <button
          type="button"
          onclick={onOpenStats}
          class="h-8 w-8 rounded-full flex items-center justify-center text-white/85 active:bg-white/10 transition-colors"
          title="Activity & History"
        >
          <Icon name="history" size={16} />
        </button>
        <button
          type="button"
          onclick={onOpenSettings}
          class="h-8 w-8 rounded-full overflow-hidden bg-[#222226] ring-1 ring-white/[0.08] flex items-center justify-center text-white/85 active:scale-95 transition-transform"
          title={userDisplayName ? `${userDisplayName} • Settings` : 'Settings'}
        >
          {@render avatarContent(15)}
        </button>
      </div>
    {:else if activeNav === 'downloads'}
      <div class="flex items-center justify-between w-full">
        <div class="flex items-center gap-2">
          <button
            type="button"
            onclick={onGoBack}
            class="h-9 w-9 rounded-full bg-panel ring-1 ring-white/[0.1] flex items-center justify-center text-white active:scale-95 transition-transform"
            title="Back"
          >
            <Icon name="chevron-left" size={18} />
          </button>
          <h1 class="text-lg font-bold text-white tracking-tight">Downloads</h1>
        </div>
        <span class="text-[11px] font-semibold tabular-nums text-white/85 bg-white/[0.1] px-2.5 py-0.5 rounded-full">
          {downloadedCount} Songs
        </span>
      </div>
    {:else}
      <div class="flex items-center justify-between w-full">
        <button
          type="button"
          onclick={onGoBack}
          class="h-9 w-9 rounded-full bg-panel ring-1 ring-white/[0.1] flex items-center justify-center text-white active:scale-95 transition-transform"
          title="Back"
        >
          <Icon name="chevron-left" size={18} />
        </button>
        <span class="text-[13px] font-semibold text-white truncate max-w-[200px]">
          {activeNav === 'collection' ? 'Collection' : activeNav === 'artist' ? 'Artist' : hasViewingLocalPlaylist ? 'Playlist' : 'RMusic'}
        </span>
        <button
          type="button"
          onclick={onOpenSettings}
          class="h-9 w-9 rounded-full overflow-hidden bg-panel ring-1 ring-white/[0.12] flex items-center justify-center text-white/85 active:scale-95 transition-transform shrink-0"
          title={userDisplayName ? `${userDisplayName} • Settings` : 'Settings'}
        >
          {@render avatarContent(16)}
        </button>
      </div>
    {/if}
  </div>

  <!-- DESKTOP CENTER: Sleek Pill Search Bar -->
  <div class="hidden md:flex items-center justify-center flex-1 max-w-xl mx-auto min-w-0" data-tauri-drag-region="false">
    <div class="relative w-full max-w-[480px] h-9 rounded-full bg-white/[0.06] hover:bg-white/[0.09] focus-within:bg-panel/95 focus-within:ring-1 focus-within:ring-white/25 border border-white/[0.08] px-3.5 flex items-center gap-2 text-sm backdrop-blur-xl transition-[background-color,color,transform,opacity,width,height]">
      <button
        type="button"
        onclick={(e) => { e.stopPropagation(); onExecuteSearch(); }}
        class="text-muted-fg hover:text-white shrink-0 p-0.5 transition-colors"
        title="Search"
      >
        <Icon name="search" size={15} />
      </button>
      <input
        type="text"
        bind:value={searchQuery}
        oninput={onSearchInput}
        onclick={(e) => e.stopPropagation()}
        onfocus={() => { if (activeNav !== 'search') onNavigateTo('search'); }}
        onkeydown={(e) => e.key === 'Enter' && onExecuteSearch()}
        placeholder="Search artists, songs, albums..."
        class="w-full bg-transparent text-[13px] text-white placeholder-muted-fg outline-none font-normal"
      />
      {#if !searchQuery}
        <span class="hidden lg:inline-flex items-center text-[10px] font-mono text-muted-fg/80 bg-white/[0.06] px-1.5 py-0.5 rounded-md border border-white/[0.07] shrink-0 pointer-events-none">Ctrl K</span>
      {/if}
      {#if searchQuery}
        <button
          type="button"
          onclick={(e) => { e.stopPropagation(); onClearSearch(); }}
          class="text-white/70 hover:text-white shrink-0 p-1 transition-colors"
          title="Clear"
        >
          <Icon name="x" size={14} />
        </button>
      {/if}

      <!-- Suggestions Popup -->
      {#if suggestions.length > 0}
        <div class="absolute left-0 right-0 top-full mt-2 z-50 rounded-2xl popup-shell p-1.5">
          {#each suggestions as s}
            <button
              type="button"
              onclick={(e) => { e.stopPropagation(); onExecuteSearch(s); }}
              class="flex w-full items-center gap-3 rounded-xl px-3 py-2 text-left text-xs text-white/85 hover:bg-white/10 hover:text-white transition-colors truncate"
            >
              <Icon name="search" size={14} class="text-muted-fg shrink-0" />
              {s}
            </button>
          {/each}
        </div>
      {/if}
    </div>
  </div>

  <!-- DESKTOP RIGHT: History + Profile Avatar + Offline Mode Badge + Window Controls -->
  <div class="hidden md:flex items-center gap-2.5 shrink-0" data-tauri-drag-region="false">
    <!-- Desktop Profile / Account Button & Dropdown Menu -->
    <div class="relative">
      <button
        type="button"
        onclick={(e) => { e.stopPropagation(); showProfileMenu = !showProfileMenu; }}
        class="h-8 w-8 rounded-full overflow-hidden {isYtLoggedIn || displayInitial ? 'ring-1 ring-white/25 bg-white/[0.08]' : 'bg-white/[0.07] hover:bg-white/[0.12] text-white/75 hover:text-white'} flex items-center justify-center active:scale-95 transition-[background-color,color,transform,opacity,width,height]"
        title={isYtLoggedIn ? (ytAccountInfo?.name ? `@${ytAccountInfo.name} (Cloud Sync)` : 'Akun RMusic Cloud') : (userDisplayName || 'Masuk ke RMusic Cloud')}
      >
        {@render avatarContent(16)}
      </button>

      {#if showProfileMenu}
        <!-- Backdrop to close on click outside -->
        <button
          type="button"
          class="fixed inset-0 z-40 bg-transparent cursor-default border-none outline-none"
          onclick={() => (showProfileMenu = false)}
          aria-label="Close profile menu"
        ></button>

        <div class="absolute right-0 top-full mt-2 w-64 rounded-2xl popup-shell p-2.5 z-50 animate-fade-in select-none">
          <!-- User / Cloud Status Card -->
          <div class="p-3 rounded-xl bg-white/[0.04] mb-2">
            <div class="flex items-center gap-3">
              <div class="w-10 h-10 rounded-full overflow-hidden {isYtLoggedIn || displayInitial ? 'ring-1 ring-white/20 bg-white/[0.1]' : 'bg-white/10 text-muted-fg'} flex items-center justify-center font-bold shrink-0">
                {@render avatarContent(18)}
              </div>
              <div class="min-w-0 flex-1">
                <div class="text-xs font-semibold text-white truncate">
                  {isYtLoggedIn ? (ytAccountInfo?.name ? `@${ytAccountInfo.name}` : userDisplayName || 'RMusic Cloud') : (userDisplayName || 'Guest Account')}
                </div>
                <div class="text-[11px] text-muted-fg truncate">
                  {isYtLoggedIn ? (ytAccountInfo?.email || 'Cloud Sync Aktif') : (userDisplayName ? 'Profil Lokal • Masuk untuk sync' : 'Masuk untuk sinkronisasi library')}
                </div>
              </div>
            </div>

            <button
              type="button"
              onclick={() => { showProfileMenu = false; onOpenYtSync(); }}
              class="w-full mt-2.5 py-2 px-3 rounded-full text-xs font-semibold text-center cursor-pointer {isYtLoggedIn ? 'rm-btn-ghost' : 'rm-btn-primary'}"
            >
              {isYtLoggedIn ? 'Kelola Akun Cloud' : 'Masuk Akun RMusic'}
            </button>
          </div>

          <!-- Quick Navigation Actions -->
          <div class="space-y-1">
            {#if onOpenListenTogether}
              <button
                type="button"
                onclick={() => { showProfileMenu = false; onOpenListenTogether(); }}
                class="w-full flex items-center gap-3 px-3 py-2 rounded-xl text-xs font-medium text-white/75 hover:text-white hover:bg-white/[0.06] transition-colors"
              >
                <Icon name="users" size={15} class="text-muted-fg" />
                <span>Listen Together</span>
              </button>
            {/if}

            <button
              type="button"
              onclick={() => { showProfileMenu = false; onOpenImport(); }}
              class="w-full flex items-center gap-3 px-3 py-2 rounded-xl text-xs font-medium text-white/75 hover:text-white hover:bg-white/[0.06] transition-colors"
            >
              <Icon name="spotify" size={15} class="text-muted-fg" />
              <span>Import Playlist</span>
            </button>

            <button
              type="button"
              onclick={() => { showProfileMenu = false; onOpenStats(); }}
              class="w-full flex items-center gap-3 px-3 py-2 rounded-xl text-xs font-medium text-white/75 hover:text-white hover:bg-white/[0.06] transition-colors"
            >
              <Icon name="log" size={15} class="text-muted-fg" />
              <span>Activity &amp; Stats</span>
            </button>

            <button
              type="button"
              onclick={() => { showProfileMenu = false; onOpenSettings(); }}
              class="w-full flex items-center gap-3 px-3 py-2 rounded-xl text-xs font-medium text-white/75 hover:text-white hover:bg-white/[0.06] transition-colors"
            >
              <Icon name="settings" size={15} class="text-muted-fg" />
              <span>Settings</span>
            </button>
          </div>
        </div>
      {/if}
    </div>

    {#if offlineModeOnly}
      <div class="flex items-center gap-1.5 px-2.5 py-1 rounded-full bg-white/[0.1] text-white/85 text-xs font-semibold">
        <span class="w-1.5 h-1.5 rounded-full bg-white"></span>
        <span>Offline</span>
      </div>
    {:else if !isOnline}
      <div class="flex items-center gap-1.5 px-2.5 py-1 rounded-full bg-red-500/15 text-red-400 text-xs font-semibold">
        <span class="w-1.5 h-1.5 rounded-full bg-red-400 animate-pulse"></span>
        <span>No Connection</span>
      </div>
    {/if}

    <!-- Native Window Controls -->
    <div class="flex items-center gap-1.5 pl-2 border-l border-white/[0.08]" data-tauri-drag-region="false">
      <button
        type="button"
        onclick={(e) => { e.stopPropagation(); onToggleMiniPiP(); }}
        class="rm-icon-btn flex h-7 w-7 items-center justify-center rounded-full cursor-pointer"
        title="Mini-PiP Mode"
        aria-label="Mini-PiP Mode"
      >
        <Icon name="pip" size={14} />
      </button>

      <div class="flex items-center gap-0.5 rounded-full bg-white/[0.05] ring-1 ring-inset ring-white/[0.08] shadow-[inset_0_1px_0_rgba(255,255,255,0.08)] p-0.5">
        <button
          type="button"
          onclick={(e) => { e.stopPropagation(); onWindowMinimize(); }}
          class="flex h-6 w-7 rounded-full hover:bg-white/[0.12] active:scale-92 items-center justify-center text-white/75 hover:text-white transition-[background-color,color,transform] cursor-pointer"
          title="Minimize"
          aria-label="Minimize"
        >
          <Icon name="window-min" size={13} />
        </button>
        <button
          type="button"
          onclick={(e) => { e.stopPropagation(); onWindowMaximize(); }}
          class="flex h-6 w-7 rounded-full hover:bg-white/[0.12] active:scale-92 items-center justify-center text-white/75 hover:text-white transition-[background-color,color,transform] cursor-pointer"
          title="Maximize / Restore"
          aria-label="Maximize or Restore"
        >
          <Icon name="window-max" size={12} />
        </button>
        <button
          type="button"
          onclick={(e) => { e.stopPropagation(); onWindowClose(); }}
          class="flex h-6 w-7 rounded-full hover:bg-rose-500/90 hover:shadow-[0_0_12px_rgba(244,63,94,0.45)] active:scale-92 hover:text-white items-center justify-center text-white/75 transition-[background-color,color,transform,box-shadow] cursor-pointer"
          title="Close Window"
          aria-label="Close Window"
        >
          <Icon name="window-close" size={13} />
        </button>
      </div>
    </div>
  </div>
</header>
