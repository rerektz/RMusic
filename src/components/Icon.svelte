<script lang="ts">
  interface Props {
    name:
      | 'home'
      | 'search'
      | 'library'
      | 'download'
      | 'download-check'
      | 'download-badge'
      | 'heart'
      | 'play'
      | 'pause'
      | 'skip-back'
      | 'skip-forward'
      | 'next'
      | 'shuffle'
      | 'repeat'
      | 'refresh'
      | 'refresh-cw'
      | 'history'
      | 'edit'
      | 'compass'
      | 'info'
      | 'log-out'
      | 'sparkles'
      | 'users'
      | 'more-vertical'
      | 'more-horizontal'
      | 'more'
      | 'equalizer'
      | 'settings'
      | 'sliders'
      | 'clock'
      | 'barchart'
      | 'chevron-left'
      | 'chevron-right'
      | 'chevron-down'
      | 'x'
      | 'plus'
      | 'share'
      | 'radio'
      | 'queue'
      | 'music'
      | 'lyrics'
      | 'trash'
      | 'folder'
      | 'moon'
      | 'check'
      | 'panel-left'
      | 'panel-right'
      | 'sidebar-right'
      | 'pip'
      | 'maximize-2'
      | 'minimize-2'
      | 'devices'
      | 'volume-2'
      | 'volume-x'
      | 'brand-wave'
      | 'grid'
      | 'user'
      | 'cast'
      | 'spotify'
      | 'playlist'
      | 'list-music'
      | 'album'
      | 'disc'
      | 'log'
      | 'activity'
      | 'key'
      | 'copy'
      | 'external-link'
      | 'chat'
      | 'globe'
      | 'palette'
      | 'hard-drive'
      | 'archive'
      | 'smartphone'
      | 'mic'
      | 'window-min'
      | 'window-max'
      | 'window-close'
      | 'handoff'
      | 'link'
      | 'speaker'
      | 'infinity';
    size?: number | string;
    class?: string;
    filled?: boolean;
    downloadState?: 'idle' | 'downloading' | 'downloaded';
    downloadPercent?: number;
    repeatMode?: 'off' | 'all' | 'one';
    isPop?: boolean;
  }

  let {
    name,
    size = 20,
    class: className = '',
    filled = false,
    downloadState = 'idle',
    downloadPercent = 0,
    repeatMode = 'off',
    isPop = false
  }: Props = $props();

  const px = $derived(typeof size === 'number' ? `${size}px` : size);
</script>

{#if name === 'home'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill={filled ? 'currentColor' : 'none'}
    stroke="currentColor"
    stroke-width={filled ? '0' : '1.6'}
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    {#if filled}
      <path d="M12.71 2.29a1 1 0 0 0-1.42 0l-9 9a1 1 0 0 0 0 1.42A1 1 0 0 0 3 13h1v7a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-7h1a1 1 0 0 0 .71-1.71z" />
    {:else}
      <path d="m3 9 9-7 9 7v11a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" />
      <polyline points="9 22 9 12 15 12 15 22" />
    {/if}
  </svg>

{:else if name === 'search'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width={filled ? '0' : '1.6'}
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <circle cx="11" cy="11" r="8" />
    <path d="m21 21-4.3-4.3" />
  </svg>

{:else if name === 'library'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <rect x="4" y="4.5" width="3" height="15" rx="1" />
    <rect x="10.5" y="4.5" width="3" height="15" rx="1" />
    <rect x="17" y="4.5" width="3" height="15" rx="1" />
  </svg>

{:else if name === 'download' || name === 'download-badge' || name === 'download-check'}
  {#if downloadState === 'downloaded' || name === 'download-check'}
    <!-- Downloaded Offline: Crisp accent-tinted checkmark badge -->
    <div
      class="inline-flex items-center justify-center rounded-full shrink-0 {className}"
      style="width: {px}; height: {px}; background-color: color-mix(in oklab, var(--accent-primary, #2dd4bf) 18%, transparent); color: var(--accent-primary, #2dd4bf); box-shadow: inset 0 0 0 1px color-mix(in oklab, var(--accent-primary, #2dd4bf) 35%, transparent);"
      title="Downloaded Offline"
    >
      <svg class="w-3/5 h-3/5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round">
        <polyline points="20 6 9 17 4 12" />
      </svg>
    </div>
  {:else if downloadState === 'downloading'}
    <!-- Downloading: Animated SVG circular progress ring with accent stroke -->
    <div
      class="relative inline-flex items-center justify-center shrink-0 {className}"
      style="width: {px}; height: {px};"
      title="Downloading {downloadPercent}%"
    >
      <svg class="w-full h-full -rotate-90" viewBox="0 0 24 24">
        <circle cx="12" cy="12" r="9" fill="none" stroke="rgba(255,255,255,0.14)" stroke-width="2" />
        <circle
          cx="12"
          cy="12"
          r="9"
          fill="none"
          stroke="var(--accent-primary, #2dd4bf)"
          stroke-width="2"
          stroke-linecap="round"
          stroke-dasharray="56.54"
          stroke-dashoffset={56.54 - (56.54 * Math.min(100, Math.max(0, downloadPercent))) / 100}
          class="transition-[stroke-dashoffset] duration-200"
        />
      </svg>
      <svg class="w-1/2 h-1/2 absolute inset-0 m-auto text-white animate-pulse" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
        <path d="M12 5v14m0 0-4-4m4 4 4-4" />
      </svg>
    </div>
  {:else}
    <!-- Not Downloaded: Crisp download tray + arrow -->
    <svg
      width={px}
      height={px}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width="1.6"
      stroke-linecap="round"
      stroke-linejoin="round"
      class={className}
    >
      <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" />
      <polyline points="7 10 12 15 17 10" />
      <line x1="12" y1="3" x2="12" y2="15" />
    </svg>
  {/if}

{:else if name === 'heart'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill={filled ? 'currentColor' : 'none'}
    stroke="currentColor"
    stroke-width={filled ? '0' : '1.6'}
    stroke-linecap="round"
    stroke-linejoin="round"
    class="{className} {isPop ? 'animate-heart-pop' : ''}"
  >
    <path d="M19 14c1.49-1.46 3-3.21 3-5.5A5.5 5.5 0 0 0 16.5 3c-1.76 0-3 .5-4.5 2-1.5-1.5-2.74-2-4.5-2A5.5 5.5 0 0 0 2 8.5c0 2.3 1.5 4.05 3 5.5l7 7Z" />
  </svg>

{:else if name === 'play'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="currentColor"
    stroke="none"
    class={className}
  >
    <path d="M7.2 5.45c0-1.08 1.18-1.74 2.1-1.18l10.2 6.23a1.6 1.6 0 0 1 0 3l-10.2 6.23c-.92.56-2.1-.1-2.1-1.18V5.45Z" />
  </svg>

{:else if name === 'pause'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="currentColor"
    stroke="none"
    class={className}
  >
    <rect x="6.5" y="4.5" width="3.8" height="15" rx="1.9" />
    <rect x="13.7" y="4.5" width="3.8" height="15" rx="1.9" />
  </svg>

{:else if name === 'skip-back'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="currentColor"
    stroke="none"
    class={className}
  >
    <path d="M19 6.2c0-.96-1.06-1.54-1.88-1.02l-8.2 5.8a1.25 1.25 0 0 0 0 2.04l8.2 5.8c.82.52 1.88-.06 1.88-1.02V6.2Z" />
    <rect x="4.8" y="5.5" width="2.2" height="13" rx="1.1" />
  </svg>

{:else if name === 'skip-forward' || name === 'next'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="currentColor"
    stroke="none"
    class={className}
  >
    <path d="M5 6.2c0-.96 1.06-1.54 1.88-1.02l8.2 5.8a1.25 1.25 0 0 1 0 2.04l-8.2 5.8C6.06 19.34 5 18.76 5 17.8V6.2Z" />
    <rect x="17" y="5.5" width="2.2" height="13" rx="1.1" />
  </svg>

{:else if name === 'shuffle'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <path d="M2 18h1.4c1.3 0 2.5-.6 3.3-1.7l6.1-8.6c.8-1.1 2-1.7 3.3-1.7H22" />
    <path d="m18 2 4 4-4 4" />
    <path d="M2 6h1.4c1.3 0 2.5.6 3.3 1.7l6.1 8.6c.8 1.1 2 1.7 3.3 1.7H22" />
    <path d="m18 14 4 4-4 4" />
  </svg>

{:else if name === 'repeat' || name === 'refresh'}
  <div class="relative inline-flex items-center justify-center {className}" style="width: {px}; height: {px};">
    <svg
      width={px}
      height={px}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width="1.6"
      stroke-linecap="round"
      stroke-linejoin="round"
    >
      <path d="m17 2 4 4-4 4" />
      <path d="M3 11v-1a4 4 0 0 1 4-4h14" />
      <path d="m7 22-4-4 4-4" />
      <path d="M21 13v1a4 4 0 0 1-4 4H3" />
    </svg>
    {#if repeatMode === 'one'}
      <span
        class="absolute text-[8.5px] font-black leading-none w-3.5 h-3.5 flex items-center justify-center rounded-full -top-1 -right-1 shadow-sm"
        style="background-color: var(--accent-primary, #2dd4bf); color: var(--accent-on, #04211d);"
      >1</span>
    {/if}
  </div>

{:else if name === 'more-vertical' || name === 'more'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="currentColor"
    stroke="none"
    class={className}
  >
    <circle cx="12" cy="12" r="1.8" />
    <circle cx="12" cy="5" r="1.8" />
    <circle cx="12" cy="19" r="1.8" />
  </svg>

{:else if name === 'more-horizontal'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="currentColor"
    stroke="none"
    class={className}
  >
    <circle cx="5" cy="12" r="2" />
    <circle cx="12" cy="12" r="2" />
    <circle cx="19" cy="12" r="2" />
  </svg>

{:else if name === 'equalizer'}
  <!-- 3-bar animated CSS equalizer -->
  <div class="inline-flex items-end gap-0.5 h-3.5 w-3.5 shrink-0 {className}">
    <span class="w-1 bg-current rounded-full h-full origin-bottom animate-eq-1"></span>
    <span class="w-1 bg-current rounded-full h-full origin-bottom animate-eq-2"></span>
    <span class="w-1 bg-current rounded-full h-full origin-bottom animate-eq-3"></span>
  </div>

{:else if name === 'settings'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z" />
    <circle cx="12" cy="12" r="3" />
  </svg>

{:else if name === 'sliders'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <line x1="4" x2="4" y1="21" y2="14" />
    <line x1="4" x2="4" y1="10" y2="3" />
    <line x1="12" x2="12" y1="21" y2="12" />
    <line x1="12" x2="12" y1="8" y2="3" />
    <line x1="20" x2="20" y1="21" y2="16" />
    <line x1="20" x2="20" y1="12" y2="3" />
    <line x1="1" x2="7" y1="14" y2="14" />
    <line x1="9" x2="15" y1="8" y2="8" />
    <line x1="17" x2="23" y1="16" y2="16" />
  </svg>

{:else if name === 'clock'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <circle cx="12" cy="12" r="10" />
    <polyline points="12 6 12 12 16 14" />
  </svg>

{:else if name === 'barchart'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <line x1="18" x2="18" y1="20" y2="10" />
    <line x1="12" x2="12" y1="20" y2="4" />
    <line x1="6" x2="6" y1="20" y2="14" />
  </svg>

{:else if name === 'chevron-left'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <path d="m15 18-6-6 6-6" />
  </svg>

{:else if name === 'chevron-right'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <path d="m9 18 6-6-6-6" />
  </svg>

{:else if name === 'chevron-down'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <path d="m6 9 6 6 6-6" />
  </svg>

{:else if name === 'x'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <path d="M18 6 6 18" />
    <path d="m6 6 12 12" />
  </svg>

{:else if name === 'plus'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <path d="M5 12h14" />
    <path d="M12 5v14" />
  </svg>

{:else if name === 'share'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <circle cx="18" cy="5" r="3" />
    <circle cx="6" cy="12" r="3" />
    <circle cx="18" cy="19" r="3" />
    <line x1="8.59" x2="15.42" y1="13.51" y2="17.49" />
    <line x1="15.41" x2="8.59" y1="6.51" y2="10.49" />
  </svg>

{:else if name === 'radio'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <path d="M18.178 8c5.096 0 5.096 8 0 8-2.695 0-4.757-3.007-6.178-5-1.421 1.993-3.483 5-6.178 5-5.096 0-5.096-8 0-8 2.695 0 4.757 3.007 6.178 5 1.421-1.993 3.483-5 6.178-5z" />
  </svg>

{:else if name === 'queue'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <line x1="8.5" x2="20.5" y1="6.5" y2="6.5" />
    <line x1="8.5" x2="20.5" y1="12" y2="12" />
    <line x1="8.5" x2="16.5" y1="17.5" y2="17.5" />
    <circle cx="4.25" cy="6.5" r="1.2" fill="currentColor" stroke="none" />
    <circle cx="4.25" cy="12" r="1.2" fill="currentColor" stroke="none" />
    <circle cx="4.25" cy="17.5" r="1.2" fill="currentColor" stroke="none" />
  </svg>

{:else if name === 'music'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <path d="M9 18V5l12-2v13" />
    <circle cx="6" cy="18" r="3" />
    <circle cx="18" cy="16" r="3" />
  </svg>

{:else if name === 'lyrics'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z" />
    <line x1="9" x2="15" y1="9" y2="9" />
    <line x1="9" x2="13" y1="13" y2="13" />
  </svg>

{:else if name === 'trash'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <path d="M3 6h18" />
    <path d="M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6" />
    <path d="M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2" />
    <line x1="10" x2="10" y1="11" y2="17" />
    <line x1="14" x2="14" y1="11" y2="17" />
  </svg>

{:else if name === 'folder'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z" />
  </svg>

{:else if name === 'moon'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z" />
  </svg>

{:else if name === 'check'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <polyline points="20 6 9 17 4 12" />
  </svg>

{:else if name === 'panel-left'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <rect width="18" height="18" x="3" y="3" rx="2" />
    <path d="M9 3v18" />
  </svg>

{:else if name === 'panel-right' || name === 'sidebar-right'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <rect width="18" height="18" x="3" y="3" rx="2" />
    <path d="M15 3v18" />
  </svg>

{:else if name === 'pip'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <rect x="2" y="4" width="20" height="16" rx="2" />
    <rect x="12" y="11" width="8" height="6" rx="1" fill="currentColor" fill-opacity="0.25" />
  </svg>

{:else if name === 'maximize-2'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <polyline points="15 3 21 3 21 9" />
    <polyline points="9 21 3 21 3 15" />
    <line x1="21" x2="14" y1="3" y2="10" />
    <line x1="3" x2="10" y1="21" y2="14" />
  </svg>

{:else if name === 'volume-2'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5" />
    <path d="M15.54 8.46a5 5 0 0 1 0 7.07" />
    <path d="M19.07 4.93a10 10 0 0 1 0 14.14" />
  </svg>

{:else if name === 'devices'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <path d="M2 16.1A5 5 0 0 1 5.9 20" />
    <path d="M2 12.05A9 9 0 0 1 9.95 20" />
    <path d="M2 8V6a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2h-6" />
    <line x1="2" y1="20" x2="2.01" y2="20" />
  </svg>

{:else if name === 'volume-x'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5" />
    <line x1="22" x2="16" y1="9" y2="15" />
    <line x1="16" x2="22" y1="9" y2="15" />
  </svg>

{:else if name === 'brand-wave'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 36 28"
    fill="none"
    stroke="currentColor"
    stroke-width="3.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <path d="M4 6 C 11 10, 23 2, 32 6" />
    <path d="M4 14 C 11 18, 23 10, 32 14" />
    <path d="M4 22 C 11 26, 23 18, 32 22" />
  </svg>

{:else if name === 'grid'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill={filled ? 'currentColor' : 'none'}
    stroke="currentColor"
    stroke-width={filled ? '0' : '1.6'}
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <rect x="3.5" y="3.5" width="6.5" height="6.5" rx="1.5" />
    <rect x="14" y="3.5" width="6.5" height="6.5" rx="1.5" />
    <rect x="14" y="14" width="6.5" height="6.5" rx="1.5" />
    <rect x="3.5" y="14" width="6.5" height="6.5" rx="1.5" />
  </svg>

{:else if name === 'user'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill={filled ? 'currentColor' : 'none'}
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <path d="M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2" />
    <circle cx="12" cy="7" r="4" />
  </svg>

{:else if name === 'cast'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <path d="M2 16.1A5 5 0 0 1 5.9 20" />
    <path d="M2 12.05A9 9 0 0 1 9.95 20" />
    <path d="M2 8V6a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2h-6" />
    <line x1="2" y1="20" x2="2.01" y2="20" />
  </svg>

{:else if name === 'spotify'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="currentColor"
    class={className}
  >
    <path d="M12 0C5.373 0 0 5.373 0 12s5.373 12 12 12 12-5.373 12-12S18.627 0 12 0zm5.498 17.302c-.218.358-.684.474-1.042.256-2.855-1.745-6.449-2.14-10.683-1.173-.41.094-.817-.16-.91-.57-.094-.41.16-.818.57-.911 4.636-1.059 8.604-.614 11.809 1.345.358.218.474.684.256 1.053zm1.468-3.264c-.274.446-.86.588-1.306.314-3.268-2.008-8.25-2.59-12.115-1.417-.5.152-1.03-.133-1.182-.633-.151-.5.134-1.03.633-1.182 4.414-1.34 9.914-.694 13.656 1.61.446.275.588.86.314 1.308zm.126-3.41c-3.92-2.327-10.38-2.542-14.127-1.404-.6.182-1.237-.16-1.42-.76-.182-.6.16-1.237.76-1.42 4.298-1.305 11.433-1.053 15.94 1.624.538.319.715 1.018.396 1.556-.319.539-1.018.716-1.549.404z"/>
  </svg>

{:else if name === 'playlist' || name === 'list-music'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <path d="M21 15V6" />
    <path d="M18.5 18a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5Z" />
    <path d="M12 12H3" />
    <path d="M16 6H3" />
    <path d="M12 18H3" />
  </svg>

{:else if name === 'album' || name === 'disc'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <circle cx="12" cy="12" r="9.5" />
    <circle cx="12" cy="12" r="3" />
    <path d="M6.8 6.8a7.3 7.3 0 0 1 3.4-1.9" opacity="0.6" />
  </svg>

{:else if name === 'log' || name === 'activity'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <path d="M22 12h-4l-3 8.5L9 3.5 6 12H2" />
  </svg>

{:else if name === 'key'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <circle cx="7.5" cy="15.5" r="5.5" />
    <path d="m21 2-9.6 9.6" />
    <path d="m15.5 7.5 3 3L22 7l-3-3" />
  </svg>

{:else if name === 'copy'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <rect width="14" height="14" x="8" y="8" rx="2" ry="2" />
    <path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2" />
  </svg>

{:else if name === 'refresh-cw'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <path d="M21 12a9 9 0 0 0-9-9 9.75 9.75 0 0 0-6.74 2.74L3 8" />
    <path d="M3 3v5h5" />
    <path d="M3 12a9 9 0 0 0 9 9 9.75 9.75 0 0 0 6.74-2.74L21 16" />
    <path d="M16 16h5v5" />
  </svg>

{:else if name === 'history'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8" />
    <path d="M3 3v5h5" />
    <path d="M12 7v5l4 2" />
  </svg>

{:else if name === 'edit'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <path d="M17 3a2.85 2.83 0 1 1 4 4L7.5 20.5 2 22l1.5-5.5Z" />
    <path d="m15 5 4 4" />
  </svg>

{:else if name === 'compass'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <circle cx="12" cy="12" r="10" />
    <polygon points="16.24 7.76 14.12 14.12 7.76 16.24 9.88 9.88 16.24 7.76" />
  </svg>

{:else if name === 'info'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <circle cx="12" cy="12" r="10" />
    <path d="M12 16v-4" />
    <path d="M12 8h.01" />
  </svg>

{:else if name === 'log-out'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4" />
    <polyline points="16 17 21 12 16 7" />
    <line x1="21" y1="12" x2="9" y2="12" />
  </svg>

{:else if name === 'sparkles'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <path d="m12 3-1.9 5.8a2 2 0 0 1-1.3 1.3L3 12l5.8 1.9a2 2 0 0 1 1.3 1.3L12 21l1.9-5.8a2 2 0 0 1 1.3-1.3L21 12l-5.8-1.9a2 2 0 0 1-1.3-1.3Z" />
  </svg>

{:else if name === 'chat'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z" />
  </svg>

{:else if name === 'users'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2" />
    <circle cx="9" cy="7" r="4" />
    <path d="M22 21v-2a4 4 0 0 0-3-3.87" />
    <path d="M16 3.13a4 4 0 0 1 0 7.75" />
  </svg>

{:else if name === 'external-link'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <path d="M15 3h6v6" />
    <path d="M10 14 21 3" />
    <path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6" />
  </svg>

{:else if name === 'globe'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <circle cx="12" cy="12" r="10" />
    <path d="M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20" />
    <path d="M2 12h20" />
  </svg>

{:else if name === 'palette'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <circle cx="13.5" cy="6.5" r=".5" fill="currentColor" />
    <circle cx="17.5" cy="10.5" r=".5" fill="currentColor" />
    <circle cx="8.5" cy="7.5" r=".5" fill="currentColor" />
    <circle cx="6.5" cy="12.5" r=".5" fill="currentColor" />
    <path d="M12 2C6.5 2 2 6.5 2 12s4.5 10 10 10c.926 0 1.648-.746 1.648-1.688 0-.437-.18-.835-.437-1.125-.29-.289-.438-.652-.438-1.125a1.64 1.64 0 0 1 1.668-1.668h1.996c3.051 0 5.555-2.503 5.555-5.554C21.965 6.012 17.461 2 12 2z" />
  </svg>

{:else if name === 'hard-drive'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <line x1="22" x2="2" y1="12" y2="12" />
    <path d="M5.45 5.11 2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z" />
    <line x1="6" x2="6.01" y1="16" y2="16" />
    <line x1="10" x2="10.01" y1="16" y2="16" />
  </svg>

{:else if name === 'archive'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <rect width="20" height="5" x="2" y="3" rx="1" />
    <path d="M4 8v11a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8" />
    <path d="M10 12h4" />
  </svg>

{:else if name === 'smartphone'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <rect width="14" height="20" x="5" y="2" rx="2" ry="2" />
    <path d="M12 18h.01" />
  </svg>

{:else if name === 'mic'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <path d="M12 2a3 3 0 0 0-3 3v7a3 3 0 0 0 6 0V5a3 3 0 0 0-3-3Z" />
    <path d="M19 10v2a7 7 0 0 1-14 0v-2" />
    <line x1="12" x2="12" y1="19" y2="22" />
  </svg>

{:else if name === 'window-min'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.8"
    stroke-linecap="round"
    class={className}
  >
    <line x1="6.5" y1="12" x2="17.5" y2="12" />
  </svg>

{:else if name === 'window-max'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.75"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <rect x="6" y="6" width="12" height="12" rx="2.5" />
  </svg>

{:else if name === 'window-close'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.8"
    stroke-linecap="round"
    class={className}
  >
    <path d="M7 7 17 17M17 7 7 17" />
  </svg>

{:else if name === 'minimize-2'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.65"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <polyline points="4 14 10 14 10 20" />
    <polyline points="20 10 14 10 14 4" />
    <line x1="14" x2="21" y1="10" y2="3" />
    <line x1="3" x2="10" y1="21" y2="14" />
  </svg>

{:else if name === 'handoff'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <path d="M7 7h12m0 0-3.5-3.5M19 7l-3.5 3.5" />
    <path d="M17 17H5m0 0 3.5 3.5M5 17l3.5-3.5" />
  </svg>

{:else if name === 'link'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <path d="M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71" />
    <path d="M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71" />
  </svg>

{:else if name === 'speaker'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <rect width="14" height="18" x="5" y="3" rx="3" />
    <circle cx="12" cy="14" r="3.5" />
    <circle cx="12" cy="7.5" r="0.75" fill="currentColor" stroke="none" />
  </svg>

{:else if name === 'infinity'}
  <svg
    width={px}
    height={px}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={className}
  >
    <path d="M12 12c-2-2.67-4-4-6-4a4 4 0 1 0 0 8c2 0 4-1.33 6-4Zm0 0c2 2.67 4 4 6 4a4 4 0 0 0 0-8c-2 0-4 1.33-6 4Z" />
  </svg>
{/if}
