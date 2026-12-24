<script lang="ts">
  interface Props {
    onComplete: (openCloudLogin: boolean, displayName: string) => void;
  }

  let { onComplete }: Props = $props();

  let step = $state<1 | 2>(1);
  let displayName = $state(
    (typeof localStorage !== 'undefined' && localStorage.getItem('rmusic_display_name')) || ''
  );

  function goNext() {
    const clean = displayName.trim();
    if (clean && typeof localStorage !== 'undefined') {
      localStorage.setItem('rmusic_display_name', clean);
      if (!localStorage.getItem('rmusic_party_username')) {
        localStorage.setItem('rmusic_party_username', clean);
      }
    }
    step = 2;
  }

  function finish(openCloudLogin: boolean) {
    if (typeof localStorage !== 'undefined') {
      localStorage.setItem('rmusic_onboarded', '1');
    }
    onComplete(openCloudLogin, displayName.trim());
  }
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && finish(false)} />

<div
  class="fixed inset-0 z-[80] flex items-center justify-center bg-black px-6 py-8 overflow-hidden select-none animate-fade-in"
  role="dialog"
  aria-modal="true"
  aria-label="Welcome to RMusic"
>
  <div
    class="pointer-events-none absolute -top-28 left-1/2 -translate-x-1/2 w-[520px] h-[520px] rounded-full bg-white/[0.06] blur-3xl"
    aria-hidden="true"
  ></div>

  <div class="relative z-10 w-full max-w-sm space-y-7">
    <div class="flex flex-col items-center text-center space-y-4">
      <div class="w-12 h-12 rounded-2xl bg-panel border border-white/[0.1] p-2.5 flex items-center justify-center shadow-2xl">
        <img src="/logo.png" alt="RMusic" class="w-full h-full object-contain" />
      </div>

      <div class="flex items-center gap-1.5" aria-hidden="true">
        <span
          class="h-1.5 rounded-full transition-[background-color,width] duration-300 {step === 1 ? 'w-6' : 'w-1.5 bg-white/25'}"
          style={step === 1 ? 'background-color: var(--accent-primary, #2dd4bf);' : ''}
        ></span>
        <span
          class="h-1.5 rounded-full transition-[background-color,width] duration-300 {step === 2 ? 'w-6' : 'w-1.5 bg-white/25'}"
          style={step === 2 ? 'background-color: var(--accent-primary, #2dd4bf);' : ''}
        ></span>
      </div>

      {#if step === 1}
        <div class="space-y-2">
          <h1 class="text-3xl font-bold tracking-tight text-white leading-tight">
            Millions of songs,<br />stream on RMusic
          </h1>
          <p class="text-xs text-muted-fg">
            Zero ads. Clean audio on PC &amp; mobile.
          </p>
        </div>
      {:else}
        <div class="space-y-2">
          <h1 class="text-2xl sm:text-3xl font-bold tracking-tight text-white leading-tight">
            Masuk ke RMusic Cloud
          </h1>
          <p class="text-xs text-muted-fg max-w-xs mx-auto leading-relaxed">
            Sinkronkan playlist, lagu disukai, dan riwayat putar antar PC &amp; HP dengan username &amp; password.
          </p>
        </div>
      {/if}
    </div>

    {#if step === 1}
      <div class="rounded-3xl bg-modal border border-white/[0.08] p-5 space-y-4 shadow-2xl">
        <div class="space-y-2">
          <label for="onboarding-name" class="block text-xs font-medium text-muted-fg">
            What should we call you?
          </label>
          <input
            id="onboarding-name"
            type="text"
            bind:value={displayName}
            maxlength={32}
            placeholder="Your name (optional)"
            onkeydown={(e) => e.key === 'Enter' && goNext()}
            class="w-full h-11 px-4 rounded-2xl bg-panel border border-white/[0.08] text-sm text-white placeholder-muted-fg/80 focus:outline-none focus:border-white/30 transition-colors"
          />
        </div>

        <button
          type="button"
          onclick={goNext}
          class="rm-btn-primary w-full py-3 rounded-full font-semibold text-sm cursor-pointer"
        >
          Next
        </button>
      </div>
    {:else}
      <div class="rounded-3xl bg-modal border border-white/[0.08] p-5 space-y-3 shadow-2xl">
        <button
          type="button"
          onclick={() => finish(true)}
          class="rm-btn-accent w-full py-3 px-4 rounded-full font-bold text-sm cursor-pointer"
        >
          Masuk atau Daftar Akun
        </button>

        <button
          type="button"
          onclick={() => finish(false)}
          class="rm-btn-ghost w-full py-3 px-4 rounded-full font-semibold text-xs cursor-pointer"
        >
          Lewati dulu
        </button>
      </div>
    {/if}
  </div>
</div>
