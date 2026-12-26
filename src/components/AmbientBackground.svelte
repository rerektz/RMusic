<script lang="ts">
  interface Props {
    coverUrl?: string;
    mode?: string;
  }

  let { coverUrl = '', mode = 'fluid' }: Props = $props();
</script>

<!-- Unified Atmospheric Charcoal Canvas with Dynamic Cover Wash -->
<div class="pointer-events-none fixed inset-0 overflow-hidden z-0 bg-[#0d0d11]" aria-hidden="true">
  {#if mode !== 'oled'}
    <!-- Mobile: zero-blur lightweight top ambient aura -->
    <div
      class="md:hidden absolute -top-24 inset-x-0 h-[340px] opacity-55 pointer-events-none"
      style="background: radial-gradient(ellipse 85% 60% at 50% 10%, var(--ambient-glow, rgba(45, 212, 191, 0.18)) 0%, transparent 78%);"
    ></div>
    <!-- Desktop: calm full-surface atmospheric tint flowing behind sidebar + content (Aeri-inspired) -->
    <div class="hidden md:block">
      <div
        class="absolute -top-40 -left-24 w-[78vw] h-[720px] pointer-events-none animate-ambient-breathe {mode === 'vibrant' ? 'opacity-50' : 'opacity-32'}"
        style="background: radial-gradient(ellipse 68% 62% at 32% 28%, var(--ambient-glow, rgba(45, 212, 191, 0.22)) 0%, rgba(16, 18, 24, 0.28) 54%, transparent 82%);"
      ></div>
      <div
        class="absolute -bottom-48 -right-24 w-[65vw] max-w-[820px] h-[520px] rounded-full transition-[opacity] duration-1000 ease-out pointer-events-none {mode === 'vibrant' ? 'opacity-34' : 'opacity-20'}"
        style="background: radial-gradient(circle at 55% 55%, var(--ambient-glow, rgba(45, 212, 191, 0.18)) 0%, transparent 72%);"
      ></div>
    </div>
  {/if}
</div>
