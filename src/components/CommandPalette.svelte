<script lang="ts">
  import type { ComponentProps } from 'svelte';
  import Icon from './Icon.svelte';
  import type { Playlist } from '../library';

  type IconName = ComponentProps<typeof Icon>['name'];

  interface CommandItem {
    id: string;
    label: string;
    hint?: string;
    icon: IconName;
    run: () => void;
  }

  interface Props {
    open: boolean;
    playlists: Playlist[];
    onSelectPlaylist: (pl: Playlist) => void;
    onSearchCatalog: (query: string) => void;
    onNavigate: (nav: string) => void;
    onToggleLyrics: () => void;
    onToggleQueue: () => void;
    onOpenZen: () => void;
    onOpenAudioFx: () => void;
    onOpenSettings: () => void;
    onOpenListenTogether: () => void;
    onOpenCreatePlaylist: () => void;
    onClose: () => void;
  }

  let {
    open,
    playlists,
    onSelectPlaylist,
    onSearchCatalog,
    onNavigate,
    onToggleLyrics,
    onToggleQueue,
    onOpenZen,
    onOpenAudioFx,
    onOpenSettings,
    onOpenListenTogether,
    onOpenCreatePlaylist,
    onClose
  }: Props = $props();

  let query = $state('');
  let selectedIndex = $state(0);
  let inputEl = $state<HTMLInputElement | null>(null);

  $effect(() => {
    if (open) {
      query = '';
      selectedIndex = 0;
      queueMicrotask(() => inputEl?.focus());
    }
  });

  let items = $derived.by<CommandItem[]>(() => {
    const q = query.trim().toLowerCase();
    const baseActions: CommandItem[] = [
      { id: 'nav_home', label: 'Go to Home', hint: 'View', icon: 'home', run: () => onNavigate('home') },
      { id: 'nav_explore', label: 'Go to Explore', hint: 'View', icon: 'grid', run: () => onNavigate('explore') },
      { id: 'nav_library', label: 'Go to Library', hint: 'View', icon: 'library', run: () => onNavigate('library') },
      { id: 'nav_downloads', label: 'Go to Downloads', hint: 'View', icon: 'download', run: () => onNavigate('downloads') },
      { id: 'act_zen', label: 'Open Full Screen Player', hint: 'F', icon: 'maximize-2', run: onOpenZen },
      { id: 'act_lyrics', label: 'Toggle Lyrics Panel', hint: 'Panel', icon: 'lyrics', run: onToggleLyrics },
      { id: 'act_queue', label: 'Toggle Up Next Queue', hint: 'Panel', icon: 'queue', run: onToggleQueue },
      { id: 'act_eq', label: 'Audio FX & Equalizer', hint: 'Sound', icon: 'sliders', run: onOpenAudioFx },
      { id: 'act_together', label: 'Listen Together', hint: 'Social', icon: 'users', run: onOpenListenTogether },
      { id: 'act_playlist', label: 'New Playlist', hint: 'Library', icon: 'plus', run: onOpenCreatePlaylist },
      { id: 'act_settings', label: 'Settings', hint: 'Prefs', icon: 'settings', run: onOpenSettings }
    ];

    const playlistItems: CommandItem[] = playlists.map((pl) => ({
      id: `pl_${pl.id}`,
      label: pl.name,
      hint: `${pl.tracks?.length || 0} songs`,
      icon: 'music',
      run: () => onSelectPlaylist(pl)
    }));

    const combined = [...baseActions, ...playlistItems].filter(
      (item) => !q || item.label.toLowerCase().includes(q)
    );

    if (query.trim()) {
      const trimmed = query.trim();
      combined.push({
        id: 'search_catalog',
        label: `Search "${trimmed}" in catalog`,
        hint: 'Enter',
        icon: 'search',
        run: () => onSearchCatalog(trimmed)
      });
    }

    return combined.slice(0, 12);
  });

  $effect(() => {
    if (selectedIndex >= items.length) {
      selectedIndex = Math.max(0, items.length - 1);
    }
  });

  function runItem(item: CommandItem) {
    onClose();
    item.run();
  }

  function handleKey(e: KeyboardEvent) {
    if (!open) return;
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      selectedIndex = items.length > 0 ? (selectedIndex + 1) % items.length : 0;
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      selectedIndex = items.length > 0 ? (selectedIndex - 1 + items.length) % items.length : 0;
    } else if (e.key === 'Enter' && items[selectedIndex]) {
      e.preventDefault();
      runItem(items[selectedIndex]);
    } else if (e.key === 'Escape') {
      e.preventDefault();
      onClose();
    }
  }
</script>

{#if open}
  <div
    class="fixed inset-0 z-[75] flex items-start justify-center bg-black/60 backdrop-blur-sm pt-[14vh] px-4 animate-backdrop-fade"
    role="dialog"
    aria-modal="true"
    aria-label="Command palette"
    onclick={(e) => { if (e.target === e.currentTarget) onClose(); }}
    onkeydown={handleKey}
    tabindex="-1"
  >
    <div class="w-full max-w-lg rounded-2xl bg-[#101012]/96 backdrop-blur-3xl ring-1 ring-white/[0.12] shadow-[0_24px_70px_rgba(0,0,0,0.75)] overflow-hidden animate-menu-open">
      <div class="flex items-center gap-3 px-4 py-3 border-b border-white/[0.06]">
        <Icon name="search" size={16} class="text-zinc-400 shrink-0" />
        <input
          bind:this={inputEl}
          type="text"
          bind:value={query}
          placeholder="Type a command, playlist, or search..."
          class="flex-1 bg-transparent text-sm text-white placeholder-zinc-500 outline-none"
        />
        <kbd class="px-1.5 py-0.5 rounded bg-white/[0.07] text-[10px] font-mono text-zinc-400">Esc</kbd>
      </div>

      <div class="max-h-80 overflow-y-auto thin-scrollbar p-1.5 space-y-0.5">
        {#each items as item, idx (item.id)}
          <button
            type="button"
            onclick={() => runItem(item)}
            onmouseenter={() => (selectedIndex = idx)}
            class="w-full flex items-center justify-between gap-3 px-3 py-2 rounded-xl text-xs transition-colors {selectedIndex === idx ? 'bg-white/[0.12] text-white font-semibold' : 'text-zinc-300 hover:bg-white/[0.06]'}"
          >
            <span class="flex items-center gap-2.5 min-w-0">
              <Icon name={item.icon} size={15} class={selectedIndex === idx ? 'text-white' : 'text-zinc-400'} />
              <span class="truncate">{item.label}</span>
            </span>
            {#if item.hint}
              <span class="text-[10px] font-mono text-zinc-500 shrink-0">{item.hint}</span>
            {/if}
          </button>
        {/each}
      </div>
    </div>
  </div>
{/if}
