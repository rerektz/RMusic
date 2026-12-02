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
      <div class="w-12 h-12 rounded-2xl bg-[#141416] border border-white/[0.1] p-2.5 flex items-center justify-center shadow-2xl">
        <img src="/logo.png" alt="RMusic" class="w-full h-full object-contain" />
      </div>

      <div class="flex items-center gap-1.5" aria-hidden="true">
        <span class="h-1.5 rounded-full transition-all duration-300 {step === 1 ? 'w-6 bg-white' : 'w-1.5 bg-white/25'}"></span>
        <span class="h-1.5 rounded-full transition-all duration-300 {step === 2 ? 'w-6 bg-white' : 'w-1.5 bg-white/25'}"></span>
      </div>

      {#if step === 1}
        <div class="space-y-2">
          <h1 class="text-3xl font-bold tracking-tight text-white leading-tight">
            Millions of songs,<br />stream on RMusic
          </h1>
          <p class="text-xs text-zinc-400">
            Zero ads. Clean audio on PC &amp; mobile.
          </p>
        </div>
      {:else}
        <div class="space-y-2">
          <h1 class="text-2xl sm:text-3xl font-bold tracking-tight text-white leading-tight">
            Masuk ke RMusic Cloud
          </h1>
          <p class="text-xs text-zinc-400 max-w-xs mx-auto leading-relaxed">
            Sinkronkan playlist, lagu disukai, dan riwayat putar antar PC &amp; HP dengan username &amp; password.
          </p>
        </div>
      {/if}
    </div>

    {#if step === 1}
      <div class="rounded-3xl bg-[#101012] border border-white/[0.08] p-5 space-y-4 shadow-2xl">
        <div class="space-y-2">
          <label for="onboarding-name" class="block text-xs font-medium text-zinc-400">
            What should we call you?
          </label>
          <input
            id="onboarding-name"
            type="text"
            bind:value={displayName}
            maxlength={32}
            placeholder="Your name (optional)"
            onkeydown={(e) => e.key === 'Enter' && goNext()}
            class="w-full h-11 px-4 rounded-2xl bg-[#141416] border border-white/[0.08] text-sm text-white placeholder-zinc-500 focus:outline-none focus:border-white/30 transition-colors"
          />
        </div>

        <button
          type="button"
          onclick={goNext}
          class="w-full py-3 rounded-full bg-white hover:bg-zinc-200 active:scale-[0.98] text-black font-semibold text-sm transition-all cursor-pointer"
        >
          Next
        </button>
      </div>
    {:else}
      <div class="rounded-3xl bg-[#101012] border border-white/[0.08] p-5 space-y-3 shadow-2xl">
        <button
          type="button"
          onclick={() => finish(true)}
          class="w-full py-3 px-4 rounded-full bg-[#FA2D48] hover:bg-[#ff3b56] active:scale-[0.98] text-white font-bold text-sm transition-all cursor-pointer shadow-lg shadow-[#FA2D48]/20"
        >
          Masuk atau Daftar Akun
        </button>

        <button
          type="button"
          onclick={() => finish(false)}
          class="w-full py-3 px-4 rounded-full bg-[#141416] hover:bg-white/[0.08] border border-white/[0.08] text-zinc-300 hover:text-white font-semibold text-xs transition-all cursor-pointer"
        >
          Lewati dulu
        </button>
      </div>
    {/if}
  </div>
</div>
