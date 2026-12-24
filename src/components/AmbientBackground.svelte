<script lang="ts">
  interface Props {
    coverUrl?: string;
    mode?: string;
  }

  let { coverUrl = '', mode = 'fluid' }: Props = $props();
</script>

<!-- Pure Obsidian Base with Dynamic Chameleon Glow -->
<div class="pointer-events-none fixed inset-0 overflow-hidden z-0 bg-[#08080A]" aria-hidden="true">
  {#if mode !== 'oled'}
    <!-- Mobile: zero-blur lightweight top ambient aura -->
    <div
      class="md:hidden absolute -top-24 inset-x-0 h-[340px] opacity-60 pointer-events-none"
      style="background: radial-gradient(ellipse 85% 60% at 50% 10%, var(--ambient-glow, rgba(250,45,72,0.22)) 0%, transparent 78%);"
    ></div>
    <div class="hidden md:block">
      {#key coverUrl}
        <div
          class="absolute -top-36 left-1/2 -translate-x-1/2 w-full max-w-[1040px] h-[580px] transition-[background-color,color,transform,opacity,width,height] duration-1000 ease-out pointer-events-none will-change-transform animate-ambient-breathe {mode === 'vibrant' ? 'opacity-55' : 'opacity-35'}"
          style="background: radial-gradient(ellipse 70% 58% at 50% 20%, var(--ambient-glow, rgba(250,45,72,0.28)) 0%, rgba(12,12,16,0.35) 55%, transparent 82%);"
        ></div>
      {/key}
      <div
        class="absolute -bottom-48 -right-24 w-[62vw] max-w-[760px] h-[480px] rounded-full transition-[background-color,color,transform,opacity,width,height] duration-1000 ease-out pointer-events-none will-change-transform {mode === 'vibrant' ? 'opacity-30' : 'opacity-18'}"
        style="background: radial-gradient(circle at 50% 50%, var(--ambient-glow, rgba(250,45,72,0.24)) 0%, transparent 72%);"
      ></div>
    </div>
  {/if}
</div>
