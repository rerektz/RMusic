<script lang="ts">
  interface Props {
    isOpen: boolean;
    isYtLoggedIn?: boolean;
    onConfirm: (name: string) => void;
    onOpenImport: () => void;
    onClose: () => void;
  }

  let {
    isOpen,
    isYtLoggedIn = false,
    onConfirm,
    onOpenImport,
    onClose
  }: Props = $props();

  let playlistName = $state('');

  function handleConfirm() {
    if (playlistName.trim()) {
      onConfirm(playlistName.trim());
      playlistName = '';
    }
  }

  function handleClose() {
    playlistName = '';
    onClose();
  }
</script>

{#if isOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="fixed inset-0 z-[70] flex items-center justify-center bg-black/75 backdrop-blur-md p-4 animate-fade-in"
    onclick={handleClose}
    role="dialog"
    aria-modal="true"
    tabindex="-1"
  >
    <div
      class="w-full max-w-sm rounded-3xl border border-white/10 bg-[#101012] p-6 shadow-2xl space-y-4 animate-menu-open"
      onclick={(e) => e.stopPropagation()}
    >
      <div class="flex items-center justify-between">
        <h3 class="text-base font-bold text-white flex items-center gap-2">
          <svg class="h-4 w-4 text-white" fill="none" stroke="currentColor" stroke-width="2" viewBox="0 0 24 24">
            <path stroke-linecap="round" stroke-linejoin="round" d="M12 4v16m8-8H4" />
          </svg>
          Create Playlist
        </h3>
        <button type="button" onclick={handleClose} aria-label="Close" class="text-white/40 hover:text-white text-xs">✕</button>
      </div>

      <p class="text-xs text-white/50">Enter a name for your new playlist:</p>

      <input
        type="text"
        bind:value={playlistName}
        onkeydown={(e) => e.key === 'Enter' && handleConfirm()}
        placeholder="Playlist name..."
        class="w-full rounded-xl border border-white/10 bg-white/5 px-3.5 py-2 text-sm text-white placeholder-white/30 outline-none focus:border-white/30"
      />

      {#if isYtLoggedIn}
        <div class="flex items-center gap-2 px-3 py-2 rounded-xl bg-[#141416] border border-white/[0.08] text-xs text-zinc-300">
          <svg class="h-4 w-4 fill-current shrink-0 text-white" viewBox="0 0 24 24">
            <path d="M19.615 3.184c-3.604-.246-11.631-.245-15.23 0-3.897.266-4.356 2.62-4.385 8.816.029 6.185.484 8.549 4.385 8.816 3.6.245 11.626.246 15.23 0 3.897-.266 4.356-2.62 4.385-8.816zm-10.615 12.816v-8l8 3.993-8 4.007z"/>
          </svg>
          <span>Synced with your YouTube Music account</span>
        </div>
      {/if}

      <div class="pt-1 text-center">
        <button
          type="button"
          onclick={() => { handleClose(); onOpenImport(); }}
          class="text-[11px] text-zinc-400 hover:text-white transition-colors"
        >
          Or <span class="text-white font-semibold underline">Import Playlist from Spotify</span> / <span class="text-white font-semibold underline">YouTube</span>
        </button>
      </div>

      <div class="flex justify-end gap-2.5 pt-2">
        <button
          type="button"
          onclick={handleClose}
          class="rounded-xl bg-white/5 px-4 py-2 text-xs font-semibold text-white/70 hover:bg-white/10 hover:text-white"
        >
          Cancel
        </button>
        <button
          type="button"
          onclick={handleConfirm}
          class="rounded-full bg-white hover:bg-zinc-200 px-4 py-2 text-xs font-semibold text-black shadow-md transition-all active:scale-95"
        >
          Create Playlist
        </button>
      </div>
    </div>
  </div>
{/if}
