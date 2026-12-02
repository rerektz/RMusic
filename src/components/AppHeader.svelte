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

<header data-tauri-drag-region class="flex min-h-12 md:h-14 shrink-0 items-center justify-between px-4 md:px-6 border-b transition-colors duration-200 {isScrolled ? 'bc-glass md:bg-zinc-950/60 md:backdrop-blur-2xl border-white/[0.05]' : 'bg-[#08080A] border-transparent md:bg-transparent md:backdrop-blur-none'} relative z-50 gap-3 select-none pt-[calc(var(--safe-top,0px)+0.5rem)] pb-2 md:pt-0 md:pb-0" aria-label="App header">
  {#snippet avatarContent(iconSize: number)}
    {#if isYtLoggedIn && ytAccountInfo?.avatar}
      <img src={ytAccountInfo.avatar} alt="" class="w-full h-full object-cover" />
    {:else if displayInitial}
      <span class="text-xs font-bold text-white leading-none">{displayInitial}</span>
    {:else}
      <Icon name="user" size={iconSize} class="text-zinc-200" />
    {/if}
  {/snippet}
  <!-- DESKTOP LEFT: Nav History (< and >) -->
  <div class="hidden md:flex items-center gap-1.5 shrink-0" data-tauri-drag-region="false">
    <button
      type="button"
      onclick={onGoBack}
      disabled={navHistoryLength === 0 && !hasViewingLocalPlaylist}
      class="flex h-8 w-8 items-center justify-center rounded-full bg-white/[0.06] hover:bg-white/[0.14] text-white transition-all disabled:opacity-30 disabled:hover:bg-white/[0.06] active:scale-95"
      title="Back"
    >
      <Icon name="chevron-left" size={16} />
    </button>
    <button
      type="button"
      onclick={onGoForward}
      disabled={navForwardHistoryLength === 0}
      class="flex h-8 w-8 items-center justify-center rounded-full bg-white/[0.06] hover:bg-white/[0.14] text-white transition-all disabled:opacity-30 disabled:hover:bg-white/[0.06] active:scale-95"
      title="Forward"
    >
      <Icon name="chevron-left" size={16} class="rotate-180" />
    </button>
  </div>

  <!-- MOBILE CONTEXTUAL HEADER -->
  <div class="flex md:hidden items-center justify-between w-full min-w-0 relative" data-tauri-drag-region="false">
    {#if activeNav === 'home'}
      <div class="flex items-center gap-2.5 min-w-0">
        <img src="/logo.png" alt="RMusic" class="w-7 h-7 rounded-lg object-cover ring-1 ring-white/[0.1] shrink-0" />
        <span class="text-[17px] font-bold tracking-tight text-white">RMusic</span>
        {#if offlineModeOnly}
          <span class="text-[11px] font-medium text-zinc-300 bg-white/[0.08] px-2 py-0.5 rounded-full leading-none">Offline</span>
        {:else if !isOnline}
          <span class="text-[11px] font-medium text-red-400 bg-red-500/10 px-2 py-0.5 rounded-full leading-none">No Connection</span>
        {/if}
      </div>

      <!-- Sleek Single-Ring Glass Avatar -->
      <button
        type="button"
        onclick={onOpenSettings}
        class="h-9 w-9 rounded-full overflow-hidden bg-[#161618] ring-1 ring-white/[0.12] flex items-center justify-center text-zinc-200 active:scale-95 transition-transform shrink-0"
        title={userDisplayName ? `${userDisplayName} • Settings` : 'Settings'}
      >
        {@render avatarContent(16)}
      </button>

    {:else if activeNav === 'explore'}
      <h1 class="{isScrolled ? 'text-[17px]' : 'text-[24px]'} leading-none font-bold text-white tracking-tight transition-all duration-200">Explore</h1>
      <button
        type="button"
        onclick={onOpenSettings}
        class="h-9 w-9 rounded-full overflow-hidden bg-[#161618] ring-1 ring-white/[0.12] flex items-center justify-center text-zinc-200 active:scale-95 transition-transform shrink-0"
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
            class="w-full h-10 rounded-full bg-white/[0.07] ring-1 ring-inset ring-white/[0.1] pl-10 pr-9 text-sm text-white placeholder-zinc-400 outline-none focus:ring-white/25"
          />
          <Icon name="search" size={16} class="absolute left-3.5 top-1/2 -translate-y-1/2 text-zinc-400 pointer-events-none" />
          {#if searchQuery}
            <button
              type="button"
              onclick={onClearSearch}
              class="absolute right-2.5 top-1/2 -translate-y-1/2 text-zinc-400 active:text-white p-1"
            >
              <Icon name="x" size={16} />
            </button>
          {/if}
        </div>
        <button
          type="button"
          onclick={onOpenSettings}
          class="h-9 w-9 shrink-0 rounded-full overflow-hidden bg-[#161618] ring-1 ring-white/[0.12] flex items-center justify-center text-zinc-200 active:scale-95 transition-transform"
          title={userDisplayName ? `${userDisplayName} • Settings` : 'Settings'}
        >
          {@render avatarContent(16)}
        </button>

        {#if suggestions.length > 0}
          <div class="absolute left-0 right-0 top-full mt-2 z-50 rounded-2xl border border-white/10 bg-[#141416] p-1.5 shadow-2xl max-h-64 overflow-y-auto">
            {#each suggestions as s}
              <button
                type="button"
                onclick={() => onExecuteSearch(s)}
                class="flex w-full items-center gap-3 rounded-xl px-3.5 py-2.5 text-left text-sm text-white/90 active:bg-white/10 truncate"
              >
                <Icon name="search" size={15} class="text-zinc-400 shrink-0" />
                <span class="truncate">{s}</span>
              </button>
            {/each}
          </div>
        {/if}
      </div>

    {:else if activeNav === 'library'}
      <h1 class="{isScrolled ? 'text-[17px]' : 'text-[24px]'} leading-none font-bold text-white tracking-tight transition-all duration-200">Library</h1>
      <!-- BitChord Unified History + Avatar Capsule -->
      <div class="rounded-full bg-[#161618] ring-1 ring-white/[0.12] p-1 flex items-center gap-1 shrink-0">
        <button
          type="button"
          onclick={onOpenStats}
          class="h-8 w-8 rounded-full flex items-center justify-center text-zinc-200 active:bg-white/10 transition-colors"
          title="Activity & History"
        >
          <Icon name="history" size={16} />
        </button>
        <button
          type="button"
          onclick={onOpenSettings}
          class="h-8 w-8 rounded-full overflow-hidden bg-[#222226] ring-1 ring-white/[0.08] flex items-center justify-center text-zinc-200 active:scale-95 transition-transform"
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
            class="h-9 w-9 rounded-full bg-[#161618] ring-1 ring-white/[0.1] flex items-center justify-center text-white active:scale-95 transition-transform"
            title="Back"
          >
            <Icon name="chevron-left" size={18} />
          </button>
          <h1 class="text-lg font-bold text-white tracking-tight">Downloads</h1>
        </div>
        <span class="text-[11px] font-semibold tabular-nums text-zinc-200 bg-white/[0.1] px-2.5 py-0.5 rounded-full">
          {downloadedCount} Songs
        </span>
      </div>
    {:else}
      <div class="flex items-center justify-between w-full">
        <button
          type="button"
          onclick={onGoBack}
          class="h-9 w-9 rounded-full bg-[#161618] ring-1 ring-white/[0.1] flex items-center justify-center text-white active:scale-95 transition-transform"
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
          class="h-9 w-9 rounded-full overflow-hidden bg-[#161618] ring-1 ring-white/[0.12] flex items-center justify-center text-zinc-200 active:scale-95 transition-transform shrink-0"
          title={userDisplayName ? `${userDisplayName} • Settings` : 'Settings'}
        >
          {@render avatarContent(16)}
        </button>
      </div>
    {/if}
  </div>

  <!-- DESKTOP CENTER: Sleek Pill Search Bar -->
  <div class="hidden md:flex items-center justify-center flex-1 max-w-xl mx-auto min-w-0" data-tauri-drag-region="false">
    <div class="relative w-full max-w-[480px] h-9 rounded-full bg-white/[0.06] hover:bg-white/[0.09] focus-within:bg-[#16161a]/95 focus-within:ring-1 focus-within:ring-white/25 border border-white/[0.08] px-3.5 flex items-center gap-2 text-sm backdrop-blur-xl transition-all">
      <button
        type="button"
        onclick={(e) => { e.stopPropagation(); onExecuteSearch(); }}
        class="text-zinc-400 hover:text-white shrink-0 p-0.5 transition-colors"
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
        class="w-full bg-transparent text-[13px] text-white placeholder-zinc-400 outline-none font-normal"
      />
      {#if !searchQuery}
        <span class="hidden lg:inline-flex items-center text-[10px] font-mono text-zinc-500 bg-white/[0.06] px-1.5 py-0.5 rounded-md border border-white/[0.07] shrink-0 pointer-events-none">Ctrl K</span>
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
        <div class="absolute left-0 right-0 top-full mt-2 z-50 rounded-2xl border border-white/10 bg-[#1c1c20]/95 p-1.5 shadow-2xl backdrop-blur-2xl">
          {#each suggestions as s}
            <button
              type="button"
              onclick={(e) => { e.stopPropagation(); onExecuteSearch(s); }}
              class="flex w-full items-center gap-3 rounded-xl px-3 py-2 text-left text-xs text-white/85 hover:bg-white/10 hover:text-white transition-colors truncate"
            >
              <Icon name="search" size={14} class="text-zinc-400 shrink-0" />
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
        class="h-8 w-8 rounded-full overflow-hidden {isYtLoggedIn || displayInitial ? 'ring-1 ring-white/25 bg-white/[0.08]' : 'bg-white/[0.07] hover:bg-white/[0.12] text-zinc-300 hover:text-white'} flex items-center justify-center active:scale-95 transition-all"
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

        <div class="absolute right-0 top-full mt-2 w-64 rounded-2xl border border-white/10 bg-[#1c1c20]/95 backdrop-blur-2xl p-2.5 shadow-2xl z-50 animate-fade-in select-none">
          <!-- User / Cloud Status Card -->
          <div class="p-3 rounded-xl bg-white/[0.04] mb-2">
            <div class="flex items-center gap-3">
              <div class="w-10 h-10 rounded-full overflow-hidden {isYtLoggedIn || displayInitial ? 'ring-1 ring-white/20 bg-white/[0.1]' : 'bg-white/10 text-zinc-400'} flex items-center justify-center font-bold shrink-0">
                {@render avatarContent(18)}
              </div>
              <div class="min-w-0 flex-1">
                <div class="text-xs font-semibold text-white truncate">
                  {isYtLoggedIn ? (ytAccountInfo?.name ? `@${ytAccountInfo.name}` : userDisplayName || 'RMusic Cloud') : (userDisplayName || 'Guest Account')}
                </div>
                <div class="text-[11px] text-zinc-400 truncate">
                  {isYtLoggedIn ? (ytAccountInfo?.email || 'Cloud Sync Aktif') : (userDisplayName ? 'Profil Lokal • Masuk untuk sync' : 'Masuk untuk sinkronisasi library')}
                </div>
              </div>
            </div>

            <button
              type="button"
              onclick={() => { showProfileMenu = false; onOpenYtSync(); }}
              class="w-full mt-2.5 py-1.5 px-3 rounded-full text-xs font-semibold text-center transition-all {isYtLoggedIn ? 'bg-white/10 hover:bg-white/15 text-zinc-200' : 'bg-white text-black hover:bg-zinc-200 shadow'}"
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
                class="w-full flex items-center gap-3 px-3 py-2 rounded-xl text-xs font-medium text-zinc-300 hover:text-white hover:bg-white/[0.06] transition-colors"
              >
                <Icon name="users" size={15} class="text-zinc-400" />
                <span>Listen Together</span>
              </button>
            {/if}

            <button
              type="button"
              onclick={() => { showProfileMenu = false; onOpenImport(); }}
              class="w-full flex items-center gap-3 px-3 py-2 rounded-xl text-xs font-medium text-zinc-300 hover:text-white hover:bg-white/[0.06] transition-colors"
            >
              <Icon name="spotify" size={15} class="text-zinc-400" />
              <span>Import Playlist</span>
            </button>

            <button
              type="button"
              onclick={() => { showProfileMenu = false; onOpenStats(); }}
              class="w-full flex items-center gap-3 px-3 py-2 rounded-xl text-xs font-medium text-zinc-300 hover:text-white hover:bg-white/[0.06] transition-colors"
            >
              <Icon name="log" size={15} class="text-zinc-400" />
              <span>Activity &amp; Stats</span>
            </button>

            <button
              type="button"
              onclick={() => { showProfileMenu = false; onOpenSettings(); }}
              class="w-full flex items-center gap-3 px-3 py-2 rounded-xl text-xs font-medium text-zinc-300 hover:text-white hover:bg-white/[0.06] transition-colors"
            >
              <Icon name="settings" size={15} class="text-zinc-400" />
              <span>Settings</span>
            </button>
          </div>
        </div>
      {/if}
    </div>

    {#if offlineModeOnly}
      <div class="flex items-center gap-1.5 px-2.5 py-1 rounded-full bg-white/[0.1] text-zinc-200 text-xs font-semibold">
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
    <div class="flex items-center gap-1 pl-2 border-l border-white/10" data-tauri-drag-region="false">
      <button
        type="button"
        onclick={(e) => { e.stopPropagation(); onToggleMiniPiP(); }}
        class="flex h-7 w-7 items-center justify-center rounded-md hover:bg-white/10 text-white/60 hover:text-white transition-all"
        title="Mini-PiP Mode (⧉)"
      >
        <svg class="h-3.5 w-3.5" fill="none" stroke="currentColor" stroke-width="2" viewBox="0 0 24 24">
          <path stroke-linecap="round" stroke-linejoin="round" d="M15 3h6v6m0 0l-7 7m7-7v6M9 21H3v-6m0 0l7-7m-7 7h6" />
        </svg>
      </button>
      <button
        type="button"
        onclick={(e) => { e.stopPropagation(); onWindowMinimize(); }}
        class="flex h-7 w-7 rounded-md hover:bg-white/10 flex items-center justify-center text-white/60 hover:text-white transition-colors"
        title="Minimize"
      >
        <svg class="h-3.5 w-3.5" fill="none" stroke="currentColor" stroke-width="2" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" d="M20 12H4"/></svg>
      </button>
      <button
        type="button"
        onclick={(e) => { e.stopPropagation(); onWindowMaximize(); }}
        class="flex h-7 w-7 rounded-md hover:bg-white/10 flex items-center justify-center text-white/60 hover:text-white transition-colors"
        title="Maximize"
      >
        <svg class="h-3.5 w-3.5" fill="none" stroke="currentColor" stroke-width="2" viewBox="0 0 24 24"><rect x="4" y="4" width="16" height="16" rx="2"/></svg>
      </button>
      <button
        type="button"
        onclick={(e) => { e.stopPropagation(); onWindowClose(); }}
        class="flex h-7 w-7 rounded-md hover:bg-red-500/80 hover:text-white flex items-center justify-center text-white/60 transition-colors"
        title="Close"
      >
        <svg class="h-3.5 w-3.5" fill="none" stroke="currentColor" stroke-width="2" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" d="M6 18L18 6M6 6l12 12"/></svg>
      </button>
    </div>
  </div>
</header>
