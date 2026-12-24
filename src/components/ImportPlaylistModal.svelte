<script lang="ts">
  import Icon from './Icon.svelte';

  interface Props {
    isOpen: boolean;
    onImport: (url: string) => void;
    onClose: () => void;
  }

  let {
    isOpen,
    onImport,
    onClose
  }: Props = $props();

  let importUrl = $state('');

  function handleImport() {
    if (importUrl.trim()) {
      onImport(importUrl.trim());
      importUrl = '';
      onClose();
    }
  }

  function handleClose() {
    importUrl = '';
    onClose();
  }
</script>

{#if isOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="fixed inset-0 z-[70] flex items-center justify-center bg-black/75 backdrop-blur-md p-4 animate-in fade-in"
    onclick={handleClose}
    role="dialog"
    aria-modal="true"
    tabindex="-1"
  >
    <div
      class="w-full max-w-sm rounded-3xl border border-white/10 bg-modal p-5 sm:p-6 shadow-2xl space-y-4 animate-menu-open"
      onclick={(e) => e.stopPropagation()}
    >
      <div class="flex items-center justify-between">
        <h3 class="text-base font-bold text-white flex items-center gap-2">
          <Icon name="spotify" size={16} class="text-white" />
          Import Playlist
        </h3>
        <button type="button" onclick={handleClose} aria-label="Close" class="rm-icon-btn h-8 w-8 rounded-full flex items-center justify-center cursor-pointer">
          <Icon name="x" size={15} />
        </button>
      </div>

      <p class="text-xs text-muted-fg leading-relaxed">
        Paste a <span class="text-white font-semibold">Spotify</span> or <span class="text-white font-semibold">YouTube</span> playlist link to import it into your library:
      </p>

      <input
        type="text"
        bind:value={importUrl}
        onkeydown={(e) => e.key === 'Enter' && handleImport()}
        placeholder="https://open.spotify.com/playlist/... or PL..."
        class="w-full rounded-xl border border-white/10 bg-white/5 px-3.5 py-2.5 text-xs sm:text-sm text-white placeholder-white/30 outline-none focus:border-white/30"
      />

      <div class="flex justify-end gap-2.5 pt-1">
        <button
          type="button"
          onclick={handleClose}
          class="rm-btn-ghost rounded-full px-4 py-2 text-xs font-semibold cursor-pointer"
        >
          Cancel
        </button>
        <button
          type="button"
          onclick={handleImport}
          class="rm-btn-primary rounded-full px-4 py-2 text-xs font-semibold cursor-pointer"
        >
          Import
        </button>
      </div>
    </div>
  </div>
{/if}
