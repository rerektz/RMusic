// Dynamic Chameleon Theme Engine: Extracts vibrant dominant colors from album cover art
// using a 32x32 offscreen <canvas> and injects them into :root as --accent-primary & --ambient-glow.

const DEFAULT_ACCENT = '#2dd4bf'; // RMusic Jade Signal default (bukan Apple crimson)
const DEFAULT_GLOW = 'rgba(45, 212, 191, 0.35)';

const colorCache = new Map<string, { accent: string; glow: string }>();

let currentAccent = DEFAULT_ACCENT;
let currentGlow = DEFAULT_GLOW;

export function getAccentPrimary(): string {
  return currentAccent;
}

export function getAmbientGlow(): string {
  return currentGlow;
}

export function setCustomAccent(hex: string) {
  currentAccent = hex;
  currentGlow = `${hex}66`;
  applyThemeColors(currentAccent, currentGlow);
}

function rgbToHex(r: number, g: number, b: number): string {
  return '#' + [r, g, b].map(x => x.toString(16).padStart(2, '0')).join('');
}

function getVibrancyScore(r: number, g: number, b: number): number {
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const delta = max - min;
  const luma = 0.299 * r + 0.587 * g + 0.114 * b;

  // Penalize near black, near white, or completely desaturated grays
  if (luma < 30 || luma > 235 || delta < 25) {
    return 0;
  }

  // Favor vibrant, rich midtones
  const saturation = delta / max;
  const lightnessScore = 1 - Math.abs(luma - 128) / 128;
  return saturation * 1.5 + lightnessScore;
}

function accentTextOn(hex: string): string {
  const clean = hex.replace('#', '');
  if (clean.length !== 6) return '#04211d';
  const r = parseInt(clean.slice(0, 2), 16);
  const g = parseInt(clean.slice(2, 4), 16);
  const b = parseInt(clean.slice(4, 6), 16);
  const luma = 0.299 * r + 0.587 * g + 0.114 * b;
  return luma >= 145 ? '#061110' : '#ffffff';
}

function applyThemeColors(accent: string, glow: string) {
  if (typeof document === 'undefined') return;
  const root = document.documentElement;
  root.style.setProperty('--accent-primary', accent);
  root.style.setProperty('--accent-on', accentTextOn(accent));
  root.style.setProperty('--ambient-glow', glow);
}

function hashStringToColor(str: string): { accent: string; glow: string } {
  let hash = 0;
  for (let i = 0; i < str.length; i++) {
    hash = str.charCodeAt(i) + ((hash << 5) - hash);
  }
  const palettes = ['#2dd4bf', '#38bdf8', '#a78bfa', '#f472b6', '#fbbf24', '#34d399', '#f97316'];
  const hex = palettes[Math.abs(hash) % palettes.length];
  return { accent: hex, glow: `${hex}66` };
}

export async function extractColorsFromCover(imageUrl?: string | null): Promise<{ accent: string; glow: string }> {
  if (!imageUrl || typeof window === 'undefined') {
    applyThemeColors(DEFAULT_ACCENT, DEFAULT_GLOW);
    return { accent: DEFAULT_ACCENT, glow: DEFAULT_GLOW };
  }

  const cached = colorCache.get(imageUrl);
  if (cached) {
    applyThemeColors(cached.accent, cached.glow);
    return cached;
  }

  // On Android / mobile WebView, skip offscreen <canvas> + fetch(blob) to eliminate GC & main-thread lag
  if (window.AndroidMediaBridge || window.innerWidth < 768) {
    const fast = hashStringToColor(imageUrl);
    colorCache.set(imageUrl, fast);
    applyThemeColors(fast.accent, fast.glow);
    return fast;
  }

  try {
    let src = imageUrl;
    let blobUrl: string | null = null;

    // In modern WebViews, fetching as a blob prevents canvas CORS taint SecurityError
    try {
      const resp = await fetch(imageUrl);
      if (resp.ok) {
        const blob = await resp.blob();
        blobUrl = URL.createObjectURL(blob);
        src = blobUrl;
      }
    } catch {
      // Direct src fallback if network fetch is blocked
    }

    return await new Promise<{ accent: string; glow: string }>((resolve) => {
      let isSettled = false;
      const finish = (res: { accent: string; glow: string }) => {
        if (isSettled) return;
        isSettled = true;
        clearTimeout(timer);
        if (blobUrl) URL.revokeObjectURL(blobUrl);
        if (colorCache.size > 150) {
          const firstKey = colorCache.keys().next().value;
          if (firstKey) colorCache.delete(firstKey);
        }
        colorCache.set(imageUrl, res);
        applyThemeColors(res.accent, res.glow);
        resolve(res);
      };

      const timer = setTimeout(() => {
        finish(hashStringToColor(imageUrl));
      }, 2500);

      const img = new Image();
      if (!blobUrl) {
        img.crossOrigin = 'anonymous';
      }

      img.onload = () => {
        try {
          const canvas = document.createElement('canvas');
          canvas.width = 32;
          canvas.height = 32;
          const ctx = canvas.getContext('2d', { willReadFrequently: true });
          if (!ctx) {
            return finish(hashStringToColor(imageUrl));
          }

          ctx.drawImage(img, 0, 0, 32, 32);
          const data = ctx.getImageData(0, 0, 32, 32).data;

          let bestR = 45, bestG = 212, bestB = 191;
          let maxScore = -1;

          for (let i = 0; i < data.length; i += 16) {
            const r = data[i];
            const g = data[i + 1];
            const b = data[i + 2];
            const score = getVibrancyScore(r, g, b);

            if (score > maxScore) {
              maxScore = score;
              bestR = r;
              bestG = g;
              bestB = b;
            }
          }

          const accent = rgbToHex(bestR, bestG, bestB);
          const glow = `rgba(${bestR}, ${bestG}, ${bestB}, 0.45)`;

          currentAccent = accent;
          currentGlow = glow;
          finish({ accent, glow });
        } catch {
          finish(hashStringToColor(imageUrl));
        }
      };

      img.onerror = () => {
        finish(hashStringToColor(imageUrl));
      };

      img.src = src;
    });
  } catch {
    const fallback = hashStringToColor(imageUrl);
    applyThemeColors(fallback.accent, fallback.glow);
    return fallback;
  }
}
