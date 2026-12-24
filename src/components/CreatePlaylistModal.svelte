<script lang="ts">
  import Icon from './Icon.svelte';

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
      class="w-full max-w-sm rounded-3xl border border-white/10 bg-modal p-6 shadow-2xl space-y-4 animate-menu-open"
      onclick={(e) => e.stopPropagation()}
    >
      <div class="flex items-center justify-between">
        <h3 class="text-base font-bold text-white flex items-center gap-2">
          <Icon name="plus" size={17} class="text-white" />
          Create Playlist
        </h3>
        <button type="button" onclick={handleClose} aria-label="Close" class="rm-icon-btn h-8 w-8 rounded-full flex items-center justify-center cursor-pointer">
          <Icon name="x" size={15} />
        </button>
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
        <div class="flex items-center gap-2 px-3 py-2 rounded-xl bg-panel border border-white/[0.08] text-xs text-white/75">
          <span style="color: var(--accent-primary, #2dd4bf);" class="shrink-0 flex items-center">
            <Icon name="user" size={14} />
          </span>
          <span>Otomatis tersinkron ke RMusic Cloud</span>
        </div>
      {/if}

      <div class="pt-1 text-center">
        <button
          type="button"
          onclick={() => { handleClose(); onOpenImport(); }}
          class="text-[11px] text-muted-fg hover:text-white transition-colors"
        >
          Or <span class="text-white font-semibold underline">Import Playlist from Spotify</span> / <span class="text-white font-semibold underline">YouTube</span>
        </button>
      </div>

      <div class="flex justify-end gap-2.5 pt-2">
        <button
          type="button"
          onclick={handleClose}
          class="rm-btn-ghost rounded-full px-4 py-2 text-xs font-semibold cursor-pointer"
        >
          Cancel
        </button>
        <button
          type="button"
          onclick={handleConfirm}
          class="rm-btn-primary rounded-full px-4 py-2 text-xs font-semibold cursor-pointer"
        >
          Create Playlist
        </button>
      </div>
    </div>
  </div>
{/if}
