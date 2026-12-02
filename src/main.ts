import './lib/freshReset';
import { mount } from 'svelte';
import './app.css';
import App from './App.svelte';
import { errorMessage } from './lib/errors';

const isDev = import.meta.env.DEV;

// Only show the raw red overlay in dev. In production, a full-screen stack
// trace looks broken and leaks internals; show a short, recoverable card instead.
function showStartupError(title: string, raw: unknown) {
  const box = document.createElement('div');
  box.setAttribute('role', 'alert');
  if (isDev) {
    box.style.cssText = 'position:fixed;inset:0;background:#1a0505;color:#ff6b6b;padding:24px;z-index:999999;font-family:monospace;white-space:pre-wrap;overflow:auto;';
    const h = document.createElement('h2');
    h.textContent = title;
    const pre = document.createElement('pre');
    pre.textContent = raw instanceof Error ? `${raw.message}\n${raw.stack || ''}` : String(raw);
    box.append(h, pre);
  } else {
    box.style.cssText = 'position:fixed;inset:0;display:flex;align-items:center;justify-content:center;background:#14141a;color:#f4f4f6;padding:24px;z-index:999999;font-family:system-ui,sans-serif;';
    const card = document.createElement('div');
    card.style.cssText = 'max-width:420px;background:#1a1a22;border:1px solid rgba(244,63,94,.35);border-radius:14px;padding:20px 22px;';
    const h = document.createElement('h2');
    h.style.cssText = 'font-size:15px;margin:0 0 6px;';
    h.textContent = title;
    const p = document.createElement('p');
    p.style.cssText = 'font-size:13px;color:rgba(244,244,246,.75);margin:0 0 14px;line-height:1.5;';
    p.textContent = errorMessage(raw, 'memulai aplikasi');
    const btn = document.createElement('button');
    btn.type = 'button';
    btn.style.cssText = 'font-size:12px;font-weight:600;padding:8px 16px;border-radius:8px;border:none;cursor:pointer;background:#f43f5e;color:#fff;';
    btn.textContent = 'Muat ulang';
    btn.onclick = () => location.reload();
    card.append(h, p, btn);
    box.append(card);
  }
  document.body.appendChild(box);
}

let appMounted = false;

window.addEventListener('error', (event) => {
  console.error('GLOBAL ERROR:', event.error);
  // Runtime errors after mount must not replace the whole app with a misleading startup screen.
  if (!appMounted) showStartupError('Startup Error', event.error || event.message);
});

window.addEventListener('unhandledrejection', (event) => {
  console.error('UNHANDLED REJECTION:', event.reason);
});

let app: any;
try {
  const target = document.getElementById('app');
  if (!target) {
    throw new Error('Element #app not found in DOM');
  }
  app = mount(App, { target });
  appMounted = true;
} catch (err: any) {
  console.error('Mount failed:', err);
  showStartupError('Gagal memulai aplikasi', err);
}

export default app;
