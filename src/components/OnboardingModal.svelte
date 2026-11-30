<script lang="ts">
  interface Props {
    onComplete: (openYoutubeLogin: boolean, displayName: string) => void;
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

  function finish(openYoutubeLogin: boolean) {
    if (typeof localStorage !== 'undefined') {
      localStorage.setItem('rmusic_onboarded', '1');
    }
    onComplete(openYoutubeLogin, displayName.trim());
  }
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && finish(false)} />

<div
  class="fixed inset-0 z-[80] flex items-center justify-center bg-black px-6 py-8 overflow-hidden select-none animate-fade-in"
  role="dialog"
  aria-modal="true"
  aria-label="Welcome to RMusic"
>
  <!-- Subtle BitChord monochrome ambient halo -->
  <div
    class="pointer-events-none absolute -top-28 left-1/2 -translate-x-1/2 w-[520px] h-[520px] rounded-full bg-white/[0.06] blur-3xl"
    aria-hidden="true"
  ></div>

  <div class="relative z-10 w-full max-w-sm space-y-7">
    <div class="flex flex-col items-center text-center space-y-4">
      <div class="w-12 h-12 rounded-2xl bg-[#141416] border border-white/[0.1] p-2.5 flex items-center justify-center shadow-2xl">
        <img src="/logo.png" alt="RMusic" class="w-full h-full object-contain" />
      </div>

      <!-- Step dots -->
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
            Zero ads. Clean monochrome audio on PC &amp; mobile.
          </p>
        </div>
      {:else}
        <div class="space-y-2">
          <h1 class="text-2xl sm:text-3xl font-bold tracking-tight text-white leading-tight">
            Connect your YouTube account
          </h1>
          <p class="text-xs text-zinc-400 max-w-xs mx-auto leading-relaxed">
            Sync personal playlists, liked songs, and recommendations seamlessly.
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
          class="w-full py-3 px-4 rounded-full bg-white hover:bg-zinc-200 active:scale-[0.98] text-black font-semibold text-sm flex items-center justify-center gap-2.5 transition-all cursor-pointer"
        >
          <svg class="h-4 w-4 shrink-0" viewBox="0 0 24 24" aria-hidden="true">
            <path fill="#4285F4" d="M22.56 12.25c0-.78-.07-1.53-.2-2.25H12v4.26h5.92c-.26 1.37-1.04 2.53-2.21 3.31v2.77h3.57c2.08-1.92 3.28-4.74 3.28-8.09z"/>
            <path fill="#34A853" d="M12 23c2.97 0 5.46-.98 7.28-2.66l-3.57-2.77c-.98.66-2.23 1.06-3.71 1.06-2.86 0-5.29-1.93-6.16-4.53H2.18v2.84C3.99 20.53 7.7 23 12 23z"/>
            <path fill="#FBBC05" d="M5.84 14.09c-.22-.66-.35-1.36-.35-2.09s.13-1.43.35-2.09V7.06H2.18C1.43 8.55 1 10.22 1 12s.43 3.45 1.18 4.94l2.85-2.22.81-.63z"/>
            <path fill="#EA4335" d="M12 5.38c1.62 0 3.06.56 4.21 1.64l3.15-3.15C17.45 2.09 14.97 1 12 1 7.7 1 3.99 3.47 2.18 7.06l3.66 2.84c.87-2.6 3.3-4.52 6.16-4.52z"/>
          </svg>
          <span>Sign in with Google</span>
        </button>

        <button
          type="button"
          onclick={() => finish(false)}
          class="w-full py-3 px-4 rounded-full bg-[#141416] hover:bg-white/[0.08] border border-white/[0.08] text-zinc-300 hover:text-white font-semibold text-xs transition-all cursor-pointer"
        >
          Skip sign in
        </button>
      </div>
    {/if}
  </div>
</div>
