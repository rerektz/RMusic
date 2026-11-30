<script lang="ts">
  interface Props {
    open: boolean;
    title: string;
    message: string;
    confirmLabel?: string;
    onCancel: () => void;
    onConfirm: () => void;
  }

  let { open, title, message, confirmLabel = 'Delete', onCancel, onConfirm }: Props = $props();

  $effect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onCancel();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  });
</script>

{#if open}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4" onclick={onCancel}>
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <div
      role="dialog"
      aria-modal="true"
      aria-label={title}
      tabindex="-1"
      class="w-full max-w-sm rounded-3xl border border-white/10 bg-[#101012] p-5 shadow-2xl"
      onclick={(e) => e.stopPropagation()}
    >
      <h3 class="text-sm font-bold text-white">{title}</h3>
      <p class="mt-2 text-xs leading-relaxed text-white/70">{message}</p>
      <div class="mt-4 flex justify-end gap-2">
        <button
          type="button"
          onclick={onCancel}
          class="rounded-full border border-white/10 px-4 py-1.5 text-xs font-semibold text-white/80 hover:bg-white/5"
        >
          Cancel
        </button>
        <button
          type="button"
          onclick={onConfirm}
          class="rounded-full bg-rose-500 px-4 py-1.5 text-xs font-semibold text-white hover:bg-rose-600"
        >
          {confirmLabel}
        </button>
      </div>
    </div>
  </div>
{/if}
