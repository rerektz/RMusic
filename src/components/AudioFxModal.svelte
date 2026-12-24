<script lang="ts">
  import Icon from './Icon.svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { onMount } from 'svelte';
  import type { TrackInfo, ResolvedStream } from '../types';
  import { getTrackAudioInfo } from '../utils/audioInfo';

  interface Props {
    onClose: () => void;
    onShowToast: (msg: string) => void;
    onOpenDevices?: () => void;
    onOpenSleepTimer?: () => void;
    sleepTimerMinutes?: number | null;
    crossfadeSeconds?: number;
    onCrossfadeChange?: (secs: number) => void;
    normalizeEnabled?: boolean;
    onNormalizeChange?: (enabled: boolean) => void;
    currentTrack?: TrackInfo | null;
    currentStream?: ResolvedStream | null;
    onEqActiveChange?: (active: boolean) => void;
  }

  let {
    onClose,
    onShowToast,
    onOpenDevices,
    onOpenSleepTimer,
    sleepTimerMinutes = null,
    crossfadeSeconds = 0,
    onCrossfadeChange,
    normalizeEnabled = false,
    onNormalizeChange,
    currentTrack = null,
    currentStream = null,
    onEqActiveChange
  }: Props = $props();

  const eqFrequencies = [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];
  const presets = [
    { id: 'flat', name: 'Flat', desc: 'Reference bit-accurate response', bands: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0] },
    { id: 'instrument_clarity', name: 'Instrument Clarity', desc: 'Cuts 250Hz mud & lifts 2–16kHz string pluck, attack & micro-detail', bands: [0.5, 1, -0.5, -1.5, 0.5, 1, 2.5, 4, 3.5, 3] },
    { id: 'vocal', name: 'Vocal Clarity', desc: 'Focused midrange & crisp presence', bands: [-1, -0.5, 0, 0.5, 1.5, 2.5, 3, 2, 1, 0.5] },
    { id: 'harman_iem', name: 'Harman IEM', desc: 'Clean sub-bass & clear upper-mid target', bands: [3.5, 2.5, 0.5, -1, 0, 0.5, 2, 3, 1.5, 0.5] },
    { id: 'harman_oe', name: 'Harman Over-Ear', desc: 'Balanced studio headphone curve', bands: [4, 3, 1, -0.5, 0, 0.5, 1.5, 2.5, 1, 0] },
    { id: 'sub_bass', name: 'Sub-Bass Tight', desc: 'Deep 31-62Hz punch with zero mud', bands: [5.5, 4, 1.5, -0.5, 0, 0, 0.5, 1, 1.5, 1] },
    { id: 'warm', name: 'Warm Analog', desc: 'Full low-mids & relaxed top end', bands: [2.5, 2, 1.5, 1, 0.5, 0, -0.5, -1, -1.5, -2] },
    { id: 'acoustic', name: 'Acoustic', desc: 'Natural timbre & airy detail', bands: [1.5, 1, 0.5, 0, 0.5, 1, 1.5, 2.5, 2, 1.5] },
    { id: 'night', name: 'Night', desc: 'Reduced sub rumble & soft peaks', bands: [-3, -2, -0.5, 0.5, 1, 1, 0.5, -1, -2, -3] }
  ] as const;

  let activePreset = $state<string>('flat');
  let graphicBands = $state<number[]>(Array(10).fill(0));
  let preampDb = $state(0);
  let eqEnabled = $state(true);
  let autoHeadroom = $state(true);
  let crossfeed = $state(0);
  let balance = $state(0);
  let normalize = $state(false);
  let crossfade = $state(0);
  let playbackSpeed = $state(1.0);
  let customPresets = $state<{ name: string; bands: number[]; preamp: number }[]>([]);
  let newPresetName = $state('');
  let showAdvanced = $state(false);

  let audioInfo = $derived(getTrackAudioInfo(currentTrack, currentStream));
  let activePresetDesc = $derived(presets.find((p) => p.id === activePreset)?.desc);
  let hasActiveShaping = $derived(
    graphicBands.some((v) => Math.abs(v) > 0.05) || Math.abs(preampDb) > 0.05
  );
  let isDspActive = $derived(
    (eqEnabled && hasActiveShaping) || crossfeed >= 0.01 || Math.abs(balance) >= 0.01 || normalize
  );

  // Smooth quadratic Bezier SVG curve for 10-band response visualization
  let curveGeometry = $derived.by(() => {
    const pts = graphicBands.map((db, i) => ({
      x: 12 + (i * 276) / 9,
      y: 34 - (Math.max(-12, Math.min(12, db)) / 12) * 24
    }));
    let line = `M ${pts[0].x.toFixed(1)} ${pts[0].y.toFixed(1)}`;
    for (let i = 0; i < pts.length - 1; i++) {
      const mx = ((pts[i].x + pts[i + 1].x) / 2).toFixed(1);
      const my = ((pts[i].y + pts[i + 1].y) / 2).toFixed(1);
      line += ` Q ${pts[i].x.toFixed(1)} ${pts[i].y.toFixed(1)} ${mx} ${my}`;
    }
    const last = pts[pts.length - 1];
    line += ` T ${last.x.toFixed(1)} ${last.y.toFixed(1)}`;
    const area = `${line} L ${last.x.toFixed(1)} 34 L ${pts[0].x.toFixed(1)} 34 Z`;
    return { pts, line, area };
  });

  function loadCustomPresets() {
    try {
      const raw = localStorage.getItem('rmusic_eq_custom_presets');
      if (raw) {
        const parsed = JSON.parse(raw);
        if (Array.isArray(parsed)) {
          customPresets = parsed.filter((p) => p && typeof p.name === 'string' && Array.isArray(p.bands));
        }
      }
    } catch {}
  }
  loadCustomPresets();

  function persistEqState() {
    localStorage.setItem('rmusic_eq_preset', activePreset);
    localStorage.setItem('rmusic_eq_bass', '0');
    localStorage.setItem('rmusic_eq_mid', '0');
    localStorage.setItem('rmusic_eq_treble', '0');
    localStorage.setItem('rmusic_eq_bands', JSON.stringify(graphicBands));
    localStorage.setItem('rmusic_eq_preamp', String(preampDb));
    localStorage.setItem('rmusic_eq_enabled', String(eqEnabled));
    localStorage.setItem('rmusic_eq_auto_headroom', String(autoHeadroom));
    localStorage.setItem('rmusic_eq_crossfeed', String(crossfeed));
    localStorage.setItem('rmusic_eq_balance', String(balance));
  }

  function applyEqDsp() {
    onEqActiveChange?.(
      (eqEnabled && hasActiveShaping) || crossfeed >= 0.01 || Math.abs(balance) >= 0.01
    );
    invoke('set_equalizer', {
      bass: 0,
      mid: 0,
      treble: 0,
      bands: graphicBands,
      preamp: preampDb,
      eqEnabled,
      autoHeadroom,
      crossfeed,
      balance
    }).catch(() => {});
  }

  function saveCustomPreset() {
    const name = newPresetName.trim().slice(0, 24);
    if (!name) {
      onShowToast('Preset name cannot be empty');
      return;
    }
    if (customPresets.some((p) => p.name.toLowerCase() === name.toLowerCase())) {
      onShowToast(`Preset "${name}" already exists`);
      return;
    }
    customPresets = [...customPresets, { name, bands: [...graphicBands], preamp: preampDb }];
    localStorage.setItem('rmusic_eq_custom_presets', JSON.stringify(customPresets));
    newPresetName = '';
    activePreset = 'custom';
    persistEqState();
    onShowToast(`Preset "${name}" saved`);
  }

  function applyCustomPreset(idx: number) {
    const p = customPresets[idx];
    if (!p) return;
    graphicBands = Array.isArray(p.bands) && p.bands.length === 10 ? p.bands.map(Number) : Array(10).fill(0);
    preampDb = Number.isFinite(p.preamp) ? p.preamp : 0;
    eqEnabled = true;
    activePreset = 'custom';
    persistEqState();
    applyEqDsp();
    onShowToast(`Preset applied: ${p.name}`);
  }

  function deleteCustomPreset(idx: number) {
    const p = customPresets[idx];
    if (!p) return;
    customPresets = customPresets.filter((_, i) => i !== idx);
    localStorage.setItem('rmusic_eq_custom_presets', JSON.stringify(customPresets));
    onShowToast(`Preset "${p.name}" deleted`);
  }

  onMount(() => {
    const savedSpeed = localStorage.getItem('rmusic_speed');
    if (savedSpeed) playbackSpeed = Number(savedSpeed);

    const legacyMap: Record<string, string> = {
      normal: 'flat',
      bass: 'sub_bass',
      electronic: 'harman_iem',
      rock: 'harman_oe',
      instrumental: 'acoustic'
    };
    const savedPreset = localStorage.getItem('rmusic_eq_preset');
    if (savedPreset) {
      const mapped = legacyMap[savedPreset] || savedPreset;
      const found = presets.find((x) => x.id === mapped);
      activePreset = found ? found.id : savedPreset === 'custom' ? 'custom' : 'flat';
    }

    const savedBands = localStorage.getItem('rmusic_eq_bands');
    if (savedBands) {
      try {
        const parsed = JSON.parse(savedBands);
        if (Array.isArray(parsed) && parsed.length === 10) graphicBands = parsed.map(Number);
      } catch {}
    }
    const savedPreamp = localStorage.getItem('rmusic_eq_preamp');
    if (savedPreamp !== null) preampDb = Number(savedPreamp);

    const savedEqEn = localStorage.getItem('rmusic_eq_enabled');
    if (savedEqEn !== null) eqEnabled = savedEqEn !== 'false';

    const savedHeadroom = localStorage.getItem('rmusic_eq_auto_headroom');
    if (savedHeadroom !== null) autoHeadroom = savedHeadroom !== 'false';

    const savedCf = localStorage.getItem('rmusic_eq_crossfeed');
    if (savedCf !== null && Number.isFinite(Number(savedCf))) crossfeed = Number(savedCf);

    const savedBal = localStorage.getItem('rmusic_eq_balance');
    if (savedBal !== null && Number.isFinite(Number(savedBal))) balance = Number(savedBal);

    const savedNorm = localStorage.getItem('rmusic_eq_norm');
    if (savedNorm !== null) {
      normalize = savedNorm === 'true';
    } else if (normalizeEnabled !== undefined) {
      normalize = normalizeEnabled;
    }

    const savedCrossfade = localStorage.getItem('rmusic_crossfade');
    if (savedCrossfade !== null) {
      crossfade = Number(savedCrossfade);
    } else if (crossfadeSeconds !== undefined) {
      crossfade = crossfadeSeconds;
    }

    applyEqDsp();
    applyNormDsp();
  });

  function applyPreset(id: string) {
    activePreset = id;
    const found = presets.find((x) => x.id === id);
    if (found) {
      graphicBands = [...found.bands];
      eqEnabled = true;
      persistEqState();
      applyEqDsp();
      onShowToast(`Preset: ${found.name}`);
    }
  }

  function onGraphicChange(index: number, value: number) {
    graphicBands[index] = value;
    graphicBands = [...graphicBands];
    eqEnabled = true;
    activePreset = 'custom';
    persistEqState();
    applyEqDsp();
  }

  function onPreampChange(value: number) {
    preampDb = value;
    eqEnabled = true;
    activePreset = 'custom';
    persistEqState();
    applyEqDsp();
  }

  function toggleEqBypass() {
    eqEnabled = !eqEnabled;
    persistEqState();
    applyEqDsp();
    onShowToast(eqEnabled ? 'Equalizer active' : 'Bit-Perfect EQ Bypass');
  }

  function toggleAutoHeadroom() {
    autoHeadroom = !autoHeadroom;
    persistEqState();
    applyEqDsp();
  }

  function setCrossfeed(val: number) {
    crossfeed = val;
    persistEqState();
    applyEqDsp();
  }

  function onBalanceChange(val: number) {
    balance = Math.abs(val) < 0.04 ? 0 : val;
    persistEqState();
    applyEqDsp();
  }

  function resetEq() {
    activePreset = 'flat';
    graphicBands = Array(10).fill(0);
    preampDb = 0;
    eqEnabled = true;
    persistEqState();
    applyEqDsp();
    onShowToast('Equalizer reset to Flat');
  }

  function toggleNormalize() {
    normalize = !normalize;
    localStorage.setItem('rmusic_eq_norm', String(normalize));
    applyNormDsp();
    onNormalizeChange?.(normalize);
    onShowToast(normalize ? 'Audio Normalization Enabled' : 'Audio Normalization Disabled');
  }

  function applyNormDsp() {
    invoke('set_audio_normalization', { enabled: normalize }).catch(() => {});
  }

  function setCrossfade(sec: number) {
    crossfade = sec;
    localStorage.setItem('rmusic_crossfade', String(sec));
    onCrossfadeChange?.(sec);
    onShowToast(sec === 0 ? 'Crossfade disabled' : `Crossfade set to ${sec}s`);
  }

  async function changeSpeed(spd: number) {
    playbackSpeed = spd;
    localStorage.setItem('rmusic_speed', String(spd));
    try {
      await invoke('set_playback_speed', { speed: spd });
    } catch {}
    onShowToast(`Playback speed: ${spd}x`);
  }
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && onClose()} />

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="fixed inset-0 z-[60] bg-black/80 p-0 sm:p-4 flex items-end sm:items-center justify-center select-none animate-backdrop-fade"
  onclick={onClose}
>
  <div
    class="flex flex-col w-full max-w-lg max-h-[90dvh] rounded-t-3xl sm:rounded-3xl bg-abyss/75 backdrop-blur-2xl border border-white/[0.08] shadow-2xl overflow-hidden text-white pb-[env(safe-area-inset-bottom,0px)] sm:pb-0 animate-sheet-up sm:animate-menu-open"
    onclick={(e) => e.stopPropagation()}
  >
    <!-- Header -->
    <div class="flex items-center justify-between px-5 py-3.5 border-b border-white/[0.08] shrink-0 bg-white/[0.02]">
      <div class="flex items-center gap-3 min-w-0">
        <div class="h-9 w-9 rounded-2xl bg-white/[0.08] border border-white/[0.08] flex items-center justify-center text-white shrink-0">
          <Icon name="sliders" size={18} />
        </div>
        <div class="min-w-0">
          <h2 class="font-bold text-base text-white truncate">Audio &amp; DSP</h2>
          <p class="text-[11px] text-muted-fg truncate">64-bit equalizer &amp; signal path</p>
        </div>
      </div>
      <div class="flex items-center gap-1.5 shrink-0">
        <button
          type="button"
          onclick={toggleEqBypass}
          class="px-3 py-1 rounded-full text-[11px] font-semibold transition-[background-color,color,transform,opacity,width,height] cursor-pointer {eqEnabled ? 'bg-white text-black' : 'bg-white/[0.08] text-muted-fg hover:text-white'}"
          title="Toggle instant A/B EQ bypass"
        >
          {eqEnabled ? 'EQ On' : 'Bypass'}
        </button>
        <button
          type="button"
          onclick={onClose}
          class="h-8 w-8 rounded-full bg-white/[0.08] flex items-center justify-center text-white/75 hover:text-white transition-colors cursor-pointer"
          title="Close"
        >
          <Icon name="x" size={16} />
        </button>
      </div>
    </div>

    <!-- Content: Most-Used Curve + Presets First -> Sliders -> Bottom Collapsible Advanced -->
    <div class="flex-1 overflow-y-auto p-4 space-y-3.5 no-scrollbar">
      <!-- Slim Signal Path Bar -->
      <div class="px-3.5 py-2 rounded-2xl bg-panel border border-white/[0.06] flex items-center justify-between gap-2">
        <div class="flex items-center gap-2 min-w-0">
          <span class="w-1.5 h-1.5 rounded-full shrink-0 {isDspActive ? 'bg-white' : 'bg-[#F5F5F7]/70'}"></span>
          <span class="text-[11px] font-mono text-white/75 truncate">
            {currentTrack ? `${audioInfo.codecLabel.split(' ')[0]} · ${audioInfo.sampleRate}` : 'Pipeline idle'}
          </span>
        </div>
        <span class="px-2 py-0.5 rounded-full bg-white/[0.08] text-[10px] font-mono text-white/85 shrink-0">
          {isDspActive ? '64-bit DSP' : 'Bit-Perfect'}
        </span>
      </div>

      <!-- SECTION 1: Curve & Quick Presets (Top Priority) -->
      <div class="p-3.5 rounded-2xl bg-panel border border-white/[0.06] space-y-3">
        <div class="flex items-center justify-between">
          <span class="text-xs font-bold text-white uppercase tracking-wider">Sound Profile</span>
          <button
            type="button"
            onclick={resetEq}
            class="text-[10px] font-semibold text-muted-fg hover:text-white border border-white/10 hover:border-white/20 rounded-full px-2.5 py-0.5 cursor-pointer"
          >Reset</button>
        </div>

        <!-- Live Monochrome Studio EQ Graph -->
        <div class="rounded-xl bg-[#09090b] border border-white/[0.06] px-3 pt-2.5 pb-2 transition-opacity {eqEnabled ? 'opacity-100' : 'opacity-35'}">
          <div class="flex items-stretch gap-2">
            <div class="flex flex-col justify-between py-1 text-[8px] font-mono text-muted-fg/80 tabular-nums select-none shrink-0 text-right w-5">
              <span>+12</span>
              <span>0</span>
              <span>-12</span>
            </div>
            <svg viewBox="0 0 300 68" class="flex-1 h-16 overflow-visible" aria-hidden="true">
              <defs>
                <linearGradient id="eqCurveFill" x1="0" y1="0" x2="0" y2="1">
                  <stop offset="0%" stop-color="rgba(255,255,255,0.22)" />
                  <stop offset="100%" stop-color="rgba(255,255,255,0.0)" />
                </linearGradient>
              </defs>
              <line x1="12" y1="22" x2="288" y2="22" stroke="rgba(255,255,255,0.06)" stroke-width="1" />
              <line x1="12" y1="34" x2="288" y2="34" stroke="rgba(255,255,255,0.16)" stroke-width="1" stroke-dasharray="3 3" />
              <line x1="12" y1="46" x2="288" y2="46" stroke="rgba(255,255,255,0.06)" stroke-width="1" />
              <path d={curveGeometry.area} fill="url(#eqCurveFill)" />
              <path d={curveGeometry.line} fill="none" stroke="#ffffff" stroke-width="1.75" stroke-linecap="round" />
              {#each curveGeometry.pts as pt}
                <circle cx={pt.x} cy={pt.y} r="2.25" fill="#ffffff" />
              {/each}
            </svg>
          </div>
          <div class="flex justify-between pl-7 pr-1 mt-0.5 text-[9px] font-mono text-muted-fg/80 select-none">
            <span>31Hz</span>
            <span>125Hz</span>
            <span>500Hz</span>
            <span>2kHz</span>
            <span>16kHz</span>
          </div>
        </div>

        <!-- Symmetrical 3x3 Presets Grid -->
        <div class="grid grid-cols-3 gap-1.5">
          {#each presets as pr}
            <button
              type="button"
              onclick={() => applyPreset(pr.id)}
              title={pr.desc}
              class="py-2 px-1.5 rounded-xl text-[11px] font-semibold text-center truncate transition-[background-color,color,transform,opacity,width,height] border cursor-pointer {activePreset === pr.id && eqEnabled ? 'bg-white text-black border-transparent shadow-sm' : 'bg-white/[0.05] border-white/[0.06] text-white/75 hover:text-white hover:bg-white/[0.1]'}"
            >
              {pr.name}
            </button>
          {/each}
        </div>
        {#if activePresetDesc}
          <p class="text-[11px] text-muted-fg text-center leading-snug">{activePresetDesc}</p>
        {/if}
        {#if customPresets.length > 0}
          <div class="flex flex-wrap gap-1.5 pt-2 border-t border-white/[0.06]">
            {#each customPresets as cp, i (cp.name + i)}
              <div class="inline-flex items-center rounded-xl bg-white/[0.06] border border-white/[0.08] pl-2.5 pr-1.5 py-1 gap-1">
                <button
                  type="button"
                  onclick={() => applyCustomPreset(i)}
                  class="text-[11px] font-semibold text-white hover:text-white/85 cursor-pointer"
                >
                  {cp.name}
                </button>
                <button
                  type="button"
                  aria-label={`Delete preset ${cp.name}`}
                  onclick={() => deleteCustomPreset(i)}
                  class="w-4 h-4 rounded-full flex items-center justify-center text-[11px] text-muted-fg hover:text-white hover:bg-white/10 cursor-pointer"
                >×</button>
              </div>
            {/each}
          </div>
        {/if}
      </div>

      <!-- SECTION 2: 10-Band Precision Sliders -->
      <div class="p-3.5 rounded-2xl bg-panel border border-white/[0.06] space-y-2.5 transition-opacity {eqEnabled ? 'opacity-100' : 'opacity-45'}">
        <div class="flex items-center justify-between">
          <span class="text-[11px] font-bold text-white/75 uppercase tracking-wider">10-Band Equalizer</span>
          <span class="text-[10px] font-mono text-muted-fg/80">-12 to +12 dB</span>
        </div>

        <div class="grid grid-cols-5 sm:grid-cols-10 gap-2 sm:gap-1.5 pt-1">
          {#each eqFrequencies as frequency, i}
            <label class="flex flex-col items-center gap-1 text-[10px] text-muted-fg">
              <span class="font-mono text-[9px]">{frequency >= 1000 ? `${frequency / 1000}k` : frequency}Hz</span>
              <input
                aria-label={`EQ ${frequency} Hz`}
                type="range"
                min="-12"
                max="12"
                step="0.5"
                value={graphicBands[i]}
                oninput={(e) => onGraphicChange(i, Number((e.target as HTMLInputElement).value))}
                class="h-24 [writing-mode:vertical-lr] rotate-180 accent-white cursor-pointer"
              />
              <span class="font-mono text-[9px] tabular-nums text-muted-fg">
                {graphicBands[i] > 0 ? `+${graphicBands[i]}` : graphicBands[i]}
              </span>
            </label>
          {/each}
        </div>
      </div>

      <!-- Quick Output Device & Sleep Timer Bar -->
      {#if onOpenDevices || onOpenSleepTimer}
        <div class="grid grid-cols-2 gap-2">
          {#if onOpenDevices}
            <button
              type="button"
              onclick={onOpenDevices}
              class="p-2.5 rounded-2xl bg-panel hover:bg-white/[0.08] border border-white/[0.06] flex items-center gap-2.5 text-left transition-colors cursor-pointer"
            >
              <div class="w-8 h-8 rounded-xl bg-white/[0.08] text-white flex items-center justify-center shrink-0">
                <Icon name="volume-2" size={16} />
              </div>
              <div class="min-w-0">
                <div class="text-xs font-bold text-white truncate">Output Device</div>
                <div class="text-[10px] text-muted-fg truncate">Speaker / IEM</div>
              </div>
            </button>
          {/if}
          {#if onOpenSleepTimer}
            <button
              type="button"
              onclick={onOpenSleepTimer}
              class="p-2.5 rounded-2xl bg-panel hover:bg-white/[0.08] border border-white/[0.06] flex items-center gap-2.5 text-left transition-colors cursor-pointer"
            >
              <div class="w-8 h-8 rounded-xl bg-white/[0.08] text-white flex items-center justify-center shrink-0">
                <Icon name="clock" size={16} />
              </div>
              <div class="min-w-0">
                <div class="text-xs font-bold text-white truncate">Sleep Timer</div>
                <div class="text-[10px] text-muted-fg truncate">{sleepTimerMinutes ? `${sleepTimerMinutes} min active` : 'Set timer'}</div>
              </div>
            </button>
          {/if}
        </div>
      {/if}

      <!-- SECTION 3: Bottom Collapsible Advanced Tuning & Output -->
      <div class="rounded-2xl bg-panel border border-white/[0.06] overflow-hidden">
        <button
          type="button"
          onclick={() => (showAdvanced = !showAdvanced)}
          aria-expanded={showAdvanced}
          class="w-full px-4 py-3 flex items-center justify-between text-left hover:bg-white/[0.04] transition-colors cursor-pointer"
        >
          <div>
            <div class="text-xs font-bold text-white">Advanced Tuning &amp; Output</div>
            <div class="text-[10px] text-muted-fg/80">Preamp, crossfeed, balance, crossfade &amp; speed</div>
          </div>
          <Icon
            name="chevron-down"
            size={16}
            class="text-muted-fg transition-transform duration-200 {showAdvanced ? 'rotate-180 text-white' : ''}"
          />
        </button>

        {#if showAdvanced}
          <div class="px-4 pb-4 pt-2 border-t border-white/[0.06] space-y-4">
            <!-- Save Custom Preset -->
            <div class="flex items-center gap-2">
              <input
                type="text"
                bind:value={newPresetName}
                placeholder="Save current curve as..."
                maxlength={24}
                class="flex-1 min-w-0 h-9 px-3 rounded-xl bg-black/40 border border-white/10 text-xs text-white placeholder-muted-fg/80 focus:outline-none focus:border-white/30 transition-colors"
                onkeydown={(e) => { if (e.key === 'Enter') saveCustomPreset(); }}
              />
              <button
                type="button"
                onclick={saveCustomPreset}
                class="shrink-0 h-9 px-3.5 rounded-xl bg-white/[0.12] border border-white/[0.1] text-white hover:bg-white/[0.2] text-xs font-bold transition-colors cursor-pointer"
              >Save</button>
            </div>

            <!-- Preamp + Auto-Headroom -->
            <div class="space-y-2.5">
              <label class="block space-y-1">
                <span class="flex justify-between text-xs text-white/75">
                  <span>Preamp Gain</span>
                  <span class="font-mono tabular-nums">{preampDb > 0 ? '+' : ''}{preampDb} dB</span>
                </span>
                <input
                  aria-label="Preamp"
                  type="range"
                  min="-12"
                  max="12"
                  step="0.5"
                  value={preampDb}
                  oninput={(e) => onPreampChange(Number((e.target as HTMLInputElement).value))}
                  class="w-full accent-white cursor-pointer"
                />
              </label>

              <div class="flex items-center justify-between text-xs">
                <div>
                  <span class="font-semibold text-white/85">Auto-Headroom Guard</span>
                  <span class="block text-[10px] text-muted-fg/80">Prevents clipping on heavy EQ boosts</span>
                </div>
                <button
                  type="button"
                  role="switch"
                  aria-checked={autoHeadroom}
                  aria-label="Auto-Headroom Guard"
                  onclick={toggleAutoHeadroom}
                  class="w-10 h-5 rounded-full transition-colors p-0.5 flex items-center cursor-pointer {autoHeadroom ? 'bg-white justify-end' : 'bg-[#39393d] justify-start'}"
                >
                  <div class="w-4 h-4 rounded-full bg-white shadow"></div>
                </button>
              </div>
            </div>

            <!-- Headphone Crossfeed -->
            <div class="pt-3 border-t border-white/[0.06] space-y-2">
              <div class="flex items-center justify-between">
                <div>
                  <div class="text-xs font-semibold text-white">Headphone Crossfeed</div>
                  <div class="text-[10px] text-muted-fg/80">Natural stereo stage (700 Hz LPF)</div>
                </div>
                <span class="text-xs font-mono font-bold text-white">{crossfeed === 0 ? 'Off' : `${Math.round(crossfeed * 100)}%`}</span>
              </div>
              <div class="grid grid-cols-4 gap-1.5">
                {#each [{ val: 0, label: 'Off' }, { val: 0.25, label: 'Light' }, { val: 0.5, label: 'Studio' }, { val: 0.75, label: 'Warm' }] as opt}
                  <button
                    type="button"
                    onclick={() => setCrossfeed(opt.val)}
                    class="py-1.5 rounded-xl text-xs font-bold transition-[background-color,color,transform,opacity,width,height] border cursor-pointer {Math.abs(crossfeed - opt.val) < 0.02 ? 'bg-white text-black border-transparent shadow-sm' : 'bg-white/[0.05] border-white/[0.06] text-white/75 hover:bg-white/10 hover:text-white'}"
                  >
                    {opt.label}
                  </button>
                {/each}
              </div>
            </div>

            <!-- Stereo Balance -->
            <div class="pt-3 border-t border-white/[0.06] space-y-1.5">
              <div class="flex items-center justify-between text-xs">
                <span class="font-semibold text-white">Stereo Balance (L / R)</span>
                <div class="flex items-center gap-2">
                  <span class="font-mono text-[11px] text-white/75">
                    {balance === 0 ? 'Center' : balance < 0 ? `L ${Math.round(Math.abs(balance) * 100)}%` : `R ${Math.round(balance * 100)}%`}
                  </span>
                  {#if balance !== 0}
                    <button
                      type="button"
                      onclick={() => onBalanceChange(0)}
                      class="text-[10px] text-muted-fg hover:text-white underline cursor-pointer"
                    >Center</button>
                  {/if}
                </div>
              </div>
              <input
                aria-label="Stereo Balance"
                type="range"
                min="-1"
                max="1"
                step="0.05"
                value={balance}
                oninput={(e) => onBalanceChange(Number((e.target as HTMLInputElement).value))}
                class="w-full accent-white cursor-pointer"
              />
            </div>

            <!-- Audio Normalization -->
            <div class="pt-3 border-t border-white/[0.06] flex items-center justify-between gap-4">
              <div>
                <div class="text-xs font-semibold text-white">Audio Normalization</div>
                <div class="text-[10px] text-muted-fg/80">Dynamic volume &amp; peak limiter</div>
              </div>
              <button
                type="button"
                aria-label="Volume Normalization"
                onclick={toggleNormalize}
                class="w-11 h-6 rounded-full transition-colors p-0.5 flex items-center cursor-pointer {normalize ? 'bg-white justify-end' : 'bg-[#39393d] justify-start'}"
              >
                <div class="w-5 h-5 rounded-full bg-white shadow-md"></div>
              </button>
            </div>

            <!-- Crossfade -->
            <div class="pt-3 border-t border-white/[0.06] space-y-2">
              <div class="flex items-center justify-between">
                <span class="text-xs font-semibold text-white">Crossfade</span>
                <span class="text-xs font-mono font-bold text-white">{crossfade === 0 ? 'Off' : `${crossfade}s`}</span>
              </div>
              <div class="grid grid-cols-3 gap-2">
                {#each [{ val: 0, label: 'Off' }, { val: 2, label: '2s' }, { val: 4, label: '4s' }] as opt}
                  <button
                    type="button"
                    onclick={() => setCrossfade(opt.val)}
                    class="py-1.5 rounded-xl text-xs font-bold transition-[background-color,color,transform,opacity,width,height] border cursor-pointer {crossfade === opt.val ? 'bg-white text-black border-transparent shadow-sm' : 'bg-white/[0.05] border-white/[0.06] text-white/75 hover:bg-white/10 hover:text-white'}"
                  >
                    {opt.label}
                  </button>
                {/each}
              </div>
            </div>

            <!-- Playback Speed -->
            <div class="pt-3 border-t border-white/[0.06] space-y-2">
              <div class="flex items-center justify-between">
                <span class="text-xs font-semibold text-white">Playback Speed</span>
                <span class="text-xs font-mono font-bold text-white">{playbackSpeed.toFixed(2)}x</span>
              </div>
              <div class="flex items-center gap-2">
                {#each [0.8, 1.0, 1.25, 1.5] as spd}
                  <button
                    type="button"
                    onclick={() => changeSpeed(spd)}
                    class="flex-1 py-1.5 rounded-xl text-xs font-bold transition-[background-color,color,transform,opacity,width,height] cursor-pointer {playbackSpeed === spd ? 'bg-white text-black shadow-sm' : 'bg-white/[0.05] border border-white/[0.06] text-white hover:bg-white/10'}"
                  >
                    {spd}x
                  </button>
                {/each}
              </div>
            </div>
          </div>
        {/if}
      </div>
    </div>

    <!-- Footer -->
    <div class="p-3.5 border-t border-white/[0.08] bg-black/40 text-center">
      <button
        type="button"
        onclick={onClose}
        class="rm-btn-primary w-full py-2.5 rounded-full font-semibold text-xs cursor-pointer"
      >
        Done
      </button>
    </div>
  </div>
</div>
