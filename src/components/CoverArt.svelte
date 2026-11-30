<script lang="ts">
  import Icon from './Icon.svelte';
  import { getHighResCoverUrl } from '../utils/audioInfo';

  interface Props {
    src?: string | null;
    alt?: string;
    class?: string;
    className?: string;
    iconSize?: number;
    rounded?: string;
  }

  let {
    src = '',
    alt = '',
    class: klass = '',
    className = '',
    iconSize = 20,
    rounded = 'rounded-xl'
  }: Props = $props();

  let finalClass = $derived(klass || className || '');
  let highResSrc = $derived(getHighResCoverUrl(src));

  let failed = $state(false);
  $effect(() => {
    // Reset failed state if src changes
    if (src) failed = false;
  });
</script>

{#if highResSrc && !failed}
  <img
    src={highResSrc}
    {alt}
    onerror={() => (failed = true)}
    class="{rounded} object-cover {finalClass}"
    loading="lazy"
    decoding="async"
  />
{:else}
  <div class="{rounded} bg-gradient-to-br from-zinc-800 to-zinc-900 border border-white/5 flex items-center justify-center text-zinc-500 shadow-inner {finalClass}">
    <Icon name="music" size={iconSize} />
  </div>
{/if}
