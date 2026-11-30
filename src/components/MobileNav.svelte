<script lang="ts">
  import Icon from './Icon.svelte';

  interface Props {
    activeNav: string;
    isKeyboardOpen: boolean;
    onNavigate: (nav: string) => void;
  }

  let {
    activeNav,
    isKeyboardOpen,
    onNavigate
  }: Props = $props();

  function handleNav(nav: string) {
    if (typeof navigator !== 'undefined' && 'vibrate' in navigator) {
      try { navigator.vibrate(12); } catch {}
    }
    onNavigate(nav);
  }
</script>

<nav
  class="md:hidden fixed left-3 right-3 z-40 rounded-full bc-glass-dock ring-1 ring-white/[0.12] shadow-[0_12px_38px_rgba(0,0,0,0.85),inset_0_1px_0_rgba(255,255,255,0.12)] px-1.5 py-1 select-none {isKeyboardOpen ? 'translate-y-full opacity-0 pointer-events-none' : 'translate-y-0 opacity-100'} transition-transform duration-200"
  style="bottom: max(8px, var(--safe-bottom, env(safe-area-inset-bottom, 0px)));"
>
  <div class="flex items-center justify-around h-[50px] gap-1">
    {#each ([
      { id: 'home', label: 'Home', icon: 'home', filled: activeNav === 'home', active: activeNav === 'home' },
      { id: 'explore', label: 'Explore', icon: 'grid', filled: activeNav === 'explore', active: activeNav === 'explore' },
      { id: 'library', label: 'Library', icon: 'library', filled: activeNav === 'library' || activeNav === 'downloads', active: activeNav === 'library' || activeNav === 'downloads' },
      { id: 'search', label: 'Search', icon: 'search', filled: false, active: activeNav === 'search' }
    ] as const) as tab (tab.id)}
      <button
        type="button"
        onclick={() => handleNav(tab.id)}
        class="flex-1 h-full flex flex-col items-center justify-center gap-0.5 rounded-full active:scale-95 transition-all duration-200 ease-[cubic-bezier(0.22,1,0.36,1)] {tab.active ? 'bg-white/[0.16] text-white' : 'text-zinc-400 hover:text-zinc-200'}"
      >
        <Icon name={tab.icon} filled={tab.filled} size={20} class="transition-transform duration-200 {tab.active ? 'scale-105' : ''}" />
        <span class="text-[10px] leading-tight tracking-tight {tab.active ? 'font-semibold' : 'font-medium'}">{tab.label}</span>
      </button>
    {/each}
  </div>
</nav>
