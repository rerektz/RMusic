<script lang="ts">
  import Icon from './Icon.svelte';

  interface Props {
    isOpen: boolean;
    sleepTimerMinutes: number | null;
    sleepTimerRemainingSecs: number | null;
    onSetTimer: (minutes: number | null) => void;
    onClose: () => void;
  }

  let {
    isOpen,
    sleepTimerMinutes,
    sleepTimerRemainingSecs,
    onSetTimer,
    onClose
  }: Props = $props();
</script>

{#if isOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="fixed inset-0 z-[70] bg-black/80 flex items-end sm:items-center justify-center p-0 sm:p-4 animate-backdrop-fade select-none"
    onclick={onClose}
    role="dialog"
    aria-modal="true"
    tabindex="-1"
  >
    <div
      class="w-full max-w-sm rounded-t-3xl sm:rounded-3xl bg-modal border border-white/10 p-5 pb-[max(1.25rem,env(safe-area-inset-bottom))] sm:pb-5 shadow-2xl text-white space-y-4 animate-sheet-up sm:animate-menu-open"
      onclick={(e) => e.stopPropagation()}
    >
      <div class="flex items-center justify-between pb-3 border-b border-white/[0.08]">
        <div class="flex items-center gap-2.5">
          <div class="w-9 h-9 rounded-xl bg-white/[0.08] text-white flex items-center justify-center">
            <Icon name="clock" size={18} />
          </div>
          <div>
            <h3 class="font-bold text-sm text-white">Sleep Timer</h3>
            <p class="text-[11px] text-muted-fg">
              {sleepTimerMinutes === -1 ? 'Stops at end of track' : sleepTimerRemainingSecs ? `Stops in ${Math.ceil(sleepTimerRemainingSecs / 60)} min` : 'Auto-stop music while you sleep'}
            </p>
          </div>
        </div>
        <button
          type="button"
          onclick={onClose}
          aria-label="Close"
          class="h-7 w-7 rounded-full bg-white/10 flex items-center justify-center text-muted-fg hover:text-white"
        >
          <Icon name="x" size={16} />
        </button>
      </div>

      <div class="grid grid-cols-2 gap-2">
        {#each [15, 30, 45, 60] as m}
          <button
            type="button"
            onclick={() => { onSetTimer(m); onClose(); }}
            class="py-3 px-4 rounded-2xl text-xs font-bold transition-[background-color,color,transform,opacity,width,height] border {sleepTimerMinutes === m ? 'bg-white text-black border-transparent shadow' : 'bg-panel border-white/[0.06] text-white/75 hover:bg-white/10'}"
          >
            {m} Min
          </button>
        {/each}
        <button
          type="button"
          onclick={() => { onSetTimer(-1); onClose(); }}
          class="col-span-2 py-3 px-4 rounded-2xl text-xs font-bold transition-[background-color,color,transform,opacity,width,height] border {sleepTimerMinutes === -1 ? 'bg-white text-black border-transparent shadow' : 'bg-panel border-white/[0.06] text-white/75 hover:bg-white/10'}"
        >
          End of Track
        </button>
      </div>

      {#if sleepTimerMinutes}
        <button
          type="button"
          onclick={() => { onSetTimer(null); onClose(); }}
          class="w-full py-2.5 rounded-2xl bg-rose-500/20 text-rose-300 font-bold text-xs hover:bg-rose-500/30 transition-[background-color,color,transform,opacity,width,height]"
        >
          Turn Off Sleep Timer
        </button>
      {/if}
    </div>
  </div>
{/if}
