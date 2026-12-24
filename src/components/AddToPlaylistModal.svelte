<script lang="ts">
  import type { TrackInfo } from '../types';
  import type { CustomPlaylist } from '../library';
  import Icon from './Icon.svelte';

  interface Props {
    isOpen: boolean;
    track: TrackInfo | null;
    playlists: CustomPlaylist[];
    onAddToPlaylist: (playlistId: string) => void;
    onCreateAndAdd: (newPlaylistName: string) => void;
    onClose: () => void;
  }

  let {
    isOpen,
    track,
    playlists,
    onAddToPlaylist,
    onCreateAndAdd,
    onClose
  }: Props = $props();

  let newPlaylistName = $state('');

  function handleCreate() {
    if (newPlaylistName.trim()) {
      onCreateAndAdd(newPlaylistName.trim());
      newPlaylistName = '';
      onClose();
    }
  }

  function handleClose() {
    newPlaylistName = '';
    onClose();
  }
</script>

{#if isOpen && track}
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
        <h3 class="text-base font-bold text-white">Add to Playlist</h3>
        <button type="button" onclick={handleClose} aria-label="Close" class="rm-icon-btn h-8 w-8 rounded-full flex items-center justify-center cursor-pointer">
          <Icon name="x" size={15} />
        </button>
      </div>
      <p class="text-xs text-white/50 truncate">Choose playlist for "{track.title}":</p>

      <!-- Inline New Playlist Creator inside Modal -->
      <div class="flex gap-2 pt-1">
        <input
          type="text"
          bind:value={newPlaylistName}
          onkeydown={(e) => e.key === 'Enter' && handleCreate()}
          placeholder="New playlist name..."
          class="flex-1 rounded-xl border border-white/10 bg-white/5 px-3.5 py-2 text-xs text-white placeholder-white/30 outline-none focus:border-white/30"
        />
        <button
          type="button"
          onclick={handleCreate}
          class="rm-btn-primary rounded-full px-4 py-2 text-xs font-semibold inline-flex items-center gap-1.5 cursor-pointer shrink-0"
        >
          <Icon name="plus" size={13} />
          <span>Create</span>
        </button>
      </div>

      <div class="space-y-1.5 max-h-56 overflow-y-auto no-scrollbar pt-2 border-t border-white/[0.06]">
        {#each playlists as pl (pl.id)}
          <button
            type="button"
            onclick={() => { onAddToPlaylist(pl.id); onClose(); }}
            class="flex w-full items-center justify-between rounded-xl bg-white/5 px-4 py-2.5 text-left text-xs font-medium text-white hover:bg-white/10 transition-[background-color,color,transform,opacity,width,height]"
          >
            <span class="truncate">{pl.name}</span>
            <span class="text-xs text-white/40 font-mono">{pl.tracks.length} tracks</span>
          </button>
        {/each}
      </div>
    </div>
  </div>
{/if}
