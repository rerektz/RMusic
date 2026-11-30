<script lang="ts">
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
      class="w-full max-w-sm rounded-3xl border border-white/10 bg-[#101012] p-5 sm:p-6 shadow-2xl space-y-4 animate-menu-open"
      onclick={(e) => e.stopPropagation()}
    >
      <div class="flex items-center justify-between">
        <h3 class="text-base font-bold text-white flex items-center gap-2">
          <svg class="h-4 w-4 text-white" fill="currentColor" viewBox="0 0 24 24">
            <path d="M12 0C5.4 0 0 5.4 0 12s5.4 12 12 12 12-5.4 12-12S18.66 0 12 0zm5.521 17.34c-.24.359-.66.48-1.021.24-2.82-1.74-6.36-2.101-10.561-1.141-.418.122-.779-.179-.899-.539-.12-.421.18-.78.54-.9 4.56-1.021 8.52-.6 11.64 1.32.42.18.479.659.301 1.02zm1.44-3.3c-.301.42-.841.6-1.262.3-3.239-1.98-8.159-2.58-11.939-1.38-.479.12-1.02-.12-1.14-.6-.12-.48.12-1.021.6-1.141C9.6 9.9 15 10.561 18.72 12.84c.361.181.54.78.241 1.2zm.12-3.36C15.24 8.4 8.82 8.16 5.16 9.301c-.6.179-1.2-.181-1.38-.721-.18-.601.18-1.2.72-1.381 4.26-1.26 11.28-1.02 15.721 1.621.539.3.719 1.02.419 1.56-.299.421-1.02.599-1.559.3z"/>
          </svg>
          Import Playlist
        </h3>
        <button type="button" onclick={handleClose} aria-label="Close" class="text-white/40 hover:text-white text-xs">✕</button>
      </div>

      <p class="text-xs text-zinc-400 leading-relaxed">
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
          class="rounded-xl bg-white/5 px-4 py-2 text-xs font-semibold text-white/70 hover:bg-white/10 hover:text-white"
        >
          Cancel
        </button>
        <button
          type="button"
          onclick={handleImport}
          class="rounded-full bg-white hover:bg-zinc-200 px-4 py-2 text-xs font-semibold text-black shadow-md transition-colors"
        >
          Import
        </button>
      </div>
    </div>
  </div>
{/if}
