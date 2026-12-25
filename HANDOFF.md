# RMusic — Engineering & Handoff Notes

Catatan status terkini untuk agent/developer berikutnya yang mengerjakan **RMusic** (`v0.6.0`).

---

## 1. Ringkasan Arsitektur
- **Frontend**: Svelte 5 + TypeScript + Tailwind CSS v4 + Vite (`src/`)
- **Backend / Bridge**: Tauri v2 + Rust (`src-tauri/src/lib.rs`, `src-tauri/src/media_controls.rs`)
- **Core Audio Engine**: Rust workspace crate (`crates/core-player/src/`) — `extractor.rs`, `player.rs`, `dsp.rs`, `downloader.rs`, `storage.rs`
- **Cloud Auth, Sync & Realtime**: Supabase (`@supabase/supabase-js`)
  - Project: `Rmusic` (`emflmyepccgjvbwcgdyj`, region `ap-southeast-1`)
  - CSP WebSocket & HTTPS diizinkan di `src-tauri/tauri.conf.json` (`connect-src` mencakup `https:` dan `wss://emflmyepccgjvbwcgdyj.supabase.co`).

---

## 2. Pekerjaan yang Sudah Selesai

### A. Supabase Account & Cloud Sync (Menggantikan YouTube Account Sync)
- **Autentikasi Tanpa Email (Username + Password)**:
  - `src/lib/supabaseClient.ts`: memetakan `username` (`[a-z0-9._-]`, 3–30 karakter) ↔ `<username>@rmusic.app`. Di Supabase Auth Dashboard, **Confirm email = OFF** agar daftar/masuk langsung aktif tanpa verifikasi email.
  - `src/components/CloudAccountModal.svelte`: UI Masuk/Daftar bergaya Spotify + ringkasan sync akun.
  - `src/components/OnboardingModal.svelte`: onboarding diarahkan ke RMusic Cloud (bukan Google/YouTube login).
  - `src/lib/freshReset.ts` (diimpor pertama di `src/main.ts`): membersihkan `localStorage` lama satu kali (`rmusic_supabase_fresh_v1`) saat build baru pertama kali dibuka agar data lama/nyangkut tidak terbawa.
- **Database Schema & RLS (`create_rmusic_cloud_sync`)**:
  - `public.liked_tracks`, `public.playlists`, `public.play_history`, `public.user_state` (menyimpan `settings`, `saved_albums`, `saved_artists`, `taste_profile`, `last_session`).
  - Semua tabel menggunakan RLS (`(select auth.uid()) = user_id` untuk role `authenticated`; akses `anon` dicabut).
- **Bidirectional Offline-First Sync**:
  - `src/lib/cloudSync.ts` + `library.mergeCloudSync()` di `src/library.ts`: sinkronisasi dua arah untuk Liked Songs, Custom Playlists, Play History, Saved Albums/Artists, Settings, dan sesi putar terakhir (`last_session` di-throttle minimal tiap 30 detik atau saat aksi `force`).
- **Yang Sudah Dibuang di Frontend**:
  - `YouTubeAccountModal.svelte` dan `src/lib/youtubeSync.ts` sudah dihapus. *(Catatan: command `yt_*` di `src-tauri/src/lib.rs` masih ada di Rust jika suatu saat ingin dibersihkan).*

### B. RMusic Connect (Kontrol & Pindah Putar Antar Perangkat)
- **Realtime Engine (`src/lib/rmusicConnect.ts`)**:
  - Menggunakan channel privat `rmusic-connect:<user_id>` (Presence + Broadcast).
  - **Rate-limit guard**: `channel.track()` dibatasi cooldown 5 detik dan **hanya** dipanggil ketika `trackId` atau `isPlaying` berubah (tidak pernah dipanggil untuk `positionSecs` tick agar tidak memicu `ClientPresenceRateLimitReached`).
  - **Discovery `ping`/`pong`**: `requestDeviceDiscovery()` + `reconnectRealtime()` otomatis dipanggil saat modal dibuka, jaringan kembali (`online`), atau layar HP kembali aktif (`visibilitychange -> visible`).
  - **Remote Progress Sync**: perangkat pemutar mem-broadcast event `state` tiap 4 detik (dan langsung saat Play/Pause/Seek/Volume/Ganti Lagu), sementara perangkat pengontrol melakukan interpolasi lokal `positionSecs` tiap 500ms dan mengabaikan event `player://state-update` lokal selama `remoteTargetDeviceId` aktif.
- **Modal Perangkat (`src/components/ConnectedDevicesModal.svelte`)**:
  - Menampilkan bagian **Perangkat Akun Ini** (RMusic Connect: pilih perangkat remote atau tarik putar kembali ke "Perangkat Ini") dan **Speaker / Output Lokal**.

### C. Core Audio Engine & Bug Fixes (`crates/core-player/src/`)
- **Anti Double-Click Loop & Frozen Progress Bar (`player.rs`, `src-tauri/src/lib.rs`, `src/App.svelte`)**:
  - Token `generation` dibawa sampai ke `AudioCommand::{Play, PlayProgressive, PlayLocal}` dan dicek sebelum & sesudah decode di audio thread; `if play_res.is_err()` di `play_track` dilewati jika request sudah digantikan (`!self.is_stale(generation)`).
  - `QueryStatus` mengembalikan `(pos, is_playing, is_empty, active_track_id, active_duration_secs)` sehingga `poll_state()` tetap memajukan progress bar meski `current_stream` sempat kosong; command Tauri `stop` ditambahkan; idle ticker dipercepat dari `1000ms` → `250ms`.
  - `App.svelte` memakai `playAbortController`, `isTogglingPlay`, guard double-click pada `selectTrack()`, dan filter event `player://state-update` lagu lama saat buffering.
- **Audio Normalization & Kualitas Stream (`dsp.rs`, `extractor.rs`)**:
  - Normalisasi diganti menjadi **stereo-linked RMS loudness leveler** (`TARGET_RMS = 0.28`, rentang gain `0.50x`–`2.4x`, attack `120ms` / release `800ms`, peak limiter di `0.92`, reset di `try_seek()`) agar suara tidak mendem/pumping.
  - Kualitas `high` di `extractor.rs` memprioritaskan `itag 141` (256 kbps AAC) → `itag 140` (128 kbps AAC).

### D. Pembaruan UI/UX Terbaru (Oleh Agent Lain, `12/3/2026 06:24–07:21`)
- File yang diperbarui: `src/App.svelte`, `src/views/LibraryView.svelte`, `src/components/PlayerBar.svelte`, `src/components/MobileNowPlayingSheet.svelte`, `src/components/SettingsModal.svelte`.
- Perubahan utama yang terlihat di kode:
  - Tombol **Equalizer & DSP** dipindahkan ke dalam menu `More Options (...)` di `PlayerBar.svelte`.
  - Tombol **Speaker & Output / Connect** dihapus dari bar utama `PlayerBar.svelte` & dock bawah `MobileNowPlayingSheet.svelte`, dan dipusatkan di `SettingsModal.svelte` (**Speaker & Output** → `onOpenConnectedDevices`) serta dari dalam `AudioFxModal`.
  - Banner pill mengambang `"Memutar di <deviceName>"` di `App.svelte` tetap aktif di desktop & mobile saat mengontrol perangkat lain.

### E. Kembalikan Tombol Perangkat (Cast) di PlayerBar + Fix SMTC Taskbar (Oleh Ade, `12/3/2026`)
- **Tombol perangkat online (cast) dikembalikan ke PlayerBar** — user minta tombol connect ke perangkat online, tapi **speaker/output audio tetap hanya di Settings**.
- **Iterasi v2 (popup kompak ala Spotify)**: user minta tombol tidak lagi buka modal besar yang menutup layar — diganti **popup dropdown kecil ter-anchor di tombol perangkat** (pola sama seperti menu `More Options`).
  - `src/components/PlayerBar.svelte`: tombol `devices` kini membuka popup kecil (lebar `w-72`) berisi: header status Realtime, galur "Perangkat Ini" (tarik putar kembali ke lokal), daftar perangkat online lain dengan status lagu, dan gerbang login RMusic Cloud jika belum masuk. Popup **cast-only** — tidak ada daftar speaker.
  - Prop baru di `PlayerBar`: `isCloudLoggedIn`, `connectStatus`, `myDevice`, `connectDevices`, `remoteTargetDeviceId`, `onSelectRemoteDevice`, `onSelectLocalDevice`, `onOpenCloudLogin`.
  - `src/App.svelte`: pemanggilan `PlayerBar` kini meneruskan data & handler RMusic Connect langsung; `showConnectedDevicesModal` TIDAK lagi dipicu dari PlayerBar.
  - `src/components/ConnectedDevicesModal.svelte`: prop `showAudioOutput` (dan semua conditional-nya) **dihapus** — modal tidak pernah lagi dipakai "cast-only" karena PlayerBar punya popup sendiri. Modal kini hanya muncul dari Settings/AudioFX/pill dan selalu full (perangkat online + speaker/output lokal). State `connectedDevicesCastOnly` di `src/App.svelte` dihapus.
- **Fix SMTC (media controls taskbar/lock-screen Windows)**:
  - Akar masalah: log lama membuktikan session aktif (`set_metadata OK`, `set_playback is_playing=true`), tapi flyout volume tetap kosong karena `RMusic.exe` dijalankan dari folder tanpa installer → **proses tidak punya AppUserModelID**, dan Windows menolak menampilkan session SMTC dari app "tidak dikenal".
  - Fix: `SetCurrentProcessExplicitAppUserModelID("com.rmusic.stream")` dipanggil di awal `rmusic_lib::run()` (`src-tauri/src/lib.rs`). Ini tanpa installer/shortcut.
  - `src-tauri/Cargo.toml`: tambah `[target.'cfg(windows)'.dependencies] windows = { version = "0.44", features = ["Win32_UI_Shell"] }` (versi sama dengan souvlaki supaya reuse binary windows-0.44).
  - Logging `[aumid] registered ...` / `[aumid] FAILED ...` di stderr — diverifikasi `registered com.rmusic.stream` saat proses jalan.
  - Implementasi `media_controls.rs` sendiri sudah benar (souvlaki 0.8.3, `GetForWindow(hwnd)` top-level window). Logging debug di `media_controls.rs` (`set_metadata OK`, `set_playback ...`) dibiarkan sebagai diagnosa; bila bersih boleh dihapus.

### F. Polish Visual "Kelihatan Murahan" — Design Token Ramp + Elevasi Konsisten (Oleh Ade, `12/3/2026`)
- Satu kosakata warna gelap di `src/app.css` (`@theme`), ganti **16 hex acak** di 30 file `.svelte` dengan token:
  - `--color-abyss #08080a` (app bg), `--color-obsidian #0c0c10` (sheet/pill), `--color-modal #101012` (modal solid), `--color-panel #141416` (card/skeleton/chip), `--color-panel2 #1a1a1d` (card hover), `--color-raise #1c1c20` (popup/dropdown), `--color-dock #18181d` (sidebar tile/zen), `--color-muted-fg #94a3b8` (teks sekunder, kontras ≥4.5:1 di semua surface), `--color-cast #22c55e` (active cast/device).
- **Kelas `.popup-shell`** (baru, `app.css`): satu sumber elevasi untuk SEMUA popup — `background: var(--color-raise)` + backdrop-blur + `border 1px white/0.09` + soft drop shadow 2 lapis + top highlight. Dipakai di popup PlayerBar (cast & More), AppHeader (search suggestion & profile dropdown), ContextMenu.
- **Popup cast PlayerBar**: header + divider hairline, `max-h-[min(420px,70vh)] overflow-y-auto no-scrollbar` (daftar perangkat panjang bisa scroll), status "Realtime Aktif" & check ikon pakai token `text-cast`/`bg-cast` (green), hapus teks redundan "(Perangkat Ini)", `cursor-pointer` konsisten.
- **Perbaikan kontras**: `#86868B` (sekunder, ≤4.2:1) → `#94A3B8` lewat token `muted-fg`; `placeholder-muted-fg` → `placeholder:text-muted-fg` (variant benar di Tailwind v4).
- `bg-obsidian/90` → `bg-obsidian` (CloudAccountModal) — surface modal solid.
- **Verifikasi**: svelte-check 0 error, vitest 16/16, `npm run build` ok, `cargo build` + `testing\RMusic.exe` jalan (PID 25468). Tidak ada hex ramp tersisa (0 match regex bracket-hex di seluruh `src/**/*.svelte`).
- **Batas:** popup pakai `absolute` ter-anchor di floating dock; `text-zinc-400` (slate, bukan ramp) sengaja dibiarkan karena sudah konsisten di player core & = abu-abu slate default. Eksplorasi Playlist/mood masih `bg-gradient ... to-[#101012]` berubah jadi `to-modal`.

### G. Optimasi Startup & Runtime JS — Code-Split Overlay + Buang Dead Import (Oleh Ade, `12/3/2026`)
- **Dead import dibuang** dari `src/App.svelte`: `MiniPipWidget.svelte` (4.9KB) dan `LyricsView.svelte` (6.3KB) diimpor tapi **tidak pernah dirender** di App (LyricsView hanya dipakai `RightDrawer` sendiri). Hemat ~11KB dari bundle awal (parse).
- **3 overlay berat kini code-split** via `memoizeLoader` (pola sama seperti ZenPlayer/Settings/Onboarding):
  - `RightDrawer.svelte` (23.2KB → chunk 18.3KB/gzip 5.8)
  - `MobileNowPlayingSheet.svelte` (43.5KB → chunk 30.2KB/gzip 8.9)
  - `MobileBottomSheet.svelte` (13.1KB → chunk 11.0KB/gzip 3.5)
  - Render memakai `{#await loadX() then { default: XComp }}` — komponen hanya di-load saat pertama dibuka.
- **JANGAN tambah idle-preload atas komponen lazy di `onMount`.** Pernah dicoba (`requestIdleCallback`/`setTimeout` 1200ms memuat keempat chunk saat startup) dan **membuat play lagu pertama molor** — parse ±80KB JS di main thread WebView menggigit saat user mulai interaksi. Di-rollback di `65e7c52`. Lazy murni (load saat dibuka) cukup; first-open hanya sekali dan ringan. `index.js` tetap 990KB/gzip 272KB (komponen tsb tidak lagi di dalamnya).
- **Views tetap eager** (Home/Explore/Search/Library/Downloads/Artist/Collection): ganti tab harus instan, `{#await}` di router menciptakan flicker — keputusan sengaja.
- **Verifikasi**: svelte-check 0 error/0 warning, vitest 16/16, `cargo test` core-player 37/37, `vite build` sukses (2.37s), binary release `target\release\src-tauri.exe` 25.3MB + `testing\RMusic.exe` jalan (PID 45736).

### H. Audit Cacat — Leak Timer/Listener + Preload Tersembunyi + Dead Dep (Oleh Ade, `12/4/2026`)
- **Fix `fadeInTimer` (App.svelte)**: di-clear pakai `clearTimeout` padahal di-assign `setInterval` → interval volume-fade tidak pernah berhenti saat unmount. Kini `clearInterval`.
- **Fix tray listener leak (App.svelte)**: `listen('tray://next'/'prev')` janjinya dibuang → handler duplikat tiap hot-reload. Kini disimpan & di-unsubscribe di cleanup (`unlistenTrayNext/Prev.then(f => f())`).
- **Fix online/offline/netConn listener leak (App.svelte)**: `window.addEventListener('online'|'offline')` dan `navigator.connection.addEventListener('change')` tidak punya `removeEventListener` → listener menumpuk tiap mount. Kini semua disimpan sebagai named function dan di-cleanup.
- **Buang preload 1200ms "tersembunyi" (App.svelte)**: `setTimeout` di onMount yang memuat SettingsModal 46KB + AudioFxModal 22KB + ListeningStats 8.8KB ≈77KB — sumber sisa "loading" saat interaksi pertama, sejenis dengan idle-preload yang di-rollback `65e7c52`. Kini lazy-murni; `sync_player_settings` & cloud sync tetap berjalan tanpa preload modal.
- **Hapus dead dependency `symphonia 0.6.1`** (core-player/Cargo.toml): cuma disebut di komentar; rodio memuat `0.5.5` sendiri. `Cargo.lock` ikut bersih (3 crate turunan: num-complex, primal-check — lepas). Warning compiler hilang.
- **Diperiksa & aman (tidak diubah)**: `generation` guard player.rs, Tauri commands/CSP/tray, `AmbientBackground` (CSS-only), observer/objectURL (semua di-clean), tidak ada `unwrap/expect` berbahaya di jalur runtime.
- **Verifikasi**: svelte-check 0/0, vitest 16/16, cargo test 37/37, release build `target\release\src-tauri.exe` + `testing\RMusic.exe` jalan tanpa CMD (0.6.0).

### I. Algoritma Home Sadar Tahun & Region Lebih Tajam (Oleh Ade, `12/4/2026`)
- **Tahun chart dinamis**: semua query REGION_CONFIG kini pakai token `%Y%` yang disubstitusi tahun berjalan via `enrichQuery()`/`getRegionQueries()` — tidak lagi stale "2026" saat tahun berganti. Helper baru diekspor: `enrichQuery`, `getRegionQueries`, `DEFAULT_REGION_CONFIG`.
- **Query per region diperkaya** (3–5 per negara, macam genre): ID +Indie/Galau, JP +City Pop, KR +K-Drama OST/K-Hip Hop, US +Hip-Hop/New Music Friday/Country, GB +Indie Rock/Grime → Daily Mix cold-start & Top Picks lebih beragam.
- **Rotasi chart saat refresh**: `generateTopPicks(forceRefresh)` kini memilih query acak (bukan selalu index 1) → tombol refresh benar-benar menghasilkan picks berbeda.
- **Time-of-Day shelf sadar region**: `generateContextualTimeShelf(invoke, fallbackArtists, region)` memfilter artis non-region (mis. artis Indonesia tak muncul di shelf JP) dengan fallback aman bila pool kosong; hasil radio juga difilter region. Pemanggil App.svelte dikirim `currentReg`.
- **Tes baru** `src/lib/engine/homeCurator.test.ts` (9 tes): substitusi tahun, token %Y% di semua config, fallback region, min 3 query per region, `matchesRegionFilter` JP/ID/US/GB/KR + null.
- **Verifikasi**: svelte-check 0/0, vitest **25/25** (4 files), cargo test 37/37. Cache daily-mix/top-picks lama otomatis tak masalah: kunci cache belum berubah, isi lama lolos filter region yang sama.

### J. Fix Flash CMD 0.1 Detik Saat Startup — Wrapper bg-hide (Oleh Ade, `12/4/2026`)
- **Biang kerok**: `rustypipe-botguard.exe` (CLI console exe yang di-spawn RustyPipe untuk generate PO token YouTube). Subsystem exe-nya `console` → Windows mengalokasikan `conhost.exe` (jendela CMD hitam) yang kelihatan 0.1–2 detik lalu hilang begitu botguard selesai. Muncul "kadang-kadang" karena botguard hanya di-spawn saat **PO token cache cold/expired** — kalau cache panas, tidak ada spawn sama sekali.
- **Fix**: crate baru `crates/bg-hide` — wrapper GUI (`windows_subsystem = "windows"`, 0x08000000 `CREATE_NO_WINDOW`) yang meneruskan args/stdin/stdout byte-for-byte ke botguard asli. Terbukti: exe asli → conhost CONFIRMED; wrapper → NO conhost. Token PO tetap valid (`valid_until=...`), snapshot tetap ter-regenerate.
- **Distribusi**: `bin/` & `testing/` kini punya `rustypipe-botguard.exe` (wrapper, 23KB) + `rustypipe-botguard-real.exe` (asli, 42MB, di-rename). Wrapper mencari real exe di sebelahnya; fallback PATH hanya di dev. `find_botguard_bin()` tidak berubah — wrapper dipasang sebagai nama yang dicari.
- **Catatan**: build `bg-hide` lewat workspace member baru (`crates/bg-hide`). Jika update botguard asli: ganti `rustypipe-botguard-real.exe` saja, wrapper tidak perlu diubah.


---

## 3. Checklist Verifikasi Terakhir
- `npm run test` (Vitest): **4 files, 25 tests passed** (`logic.test.ts`, `cloudSync.test.ts`, `rmusicConnect.test.ts`, `homeCurator.test.ts`).
- `npm run check` (`svelte-check`): **0 errors, 0 warnings**.
- `npm run build` (`vite build`): **✓ built** (menghasilkan `dist/`); overlay berat kini chunk terpisah (RightDrawer, MobileNowPlayingSheet, MobileBottomSheet) + `index.js` 990KB/gzip 272KB.
- Design token ramp: 0 sisa hex bracket di `src/**/*.svelte` (`bg-[#...]`/`text-[#...]` dll → token).
- Perf startup: 2 dead import dibuang, 3 overlay lazy `memoizeLoader` (tanpa preload — lihat section G).
- `cargo test --manifest-path crates\core-player\Cargo.toml`: **38 passed, 0 failed**.
- `cargo check --manifest-path src-tauri/Cargo.toml`: **0 errors, 0 warnings**.
- Windows SMTC: `testing\RMusic.exe` → stderr `[aumid] registered com.rmusic.stream`. Dibutuhkan cek visual: putar lagu, buka volume flyout (Win + Ctrl + V) → tile RMusic harus muncul.
- Android `versionCode` saat ini: `6021` (`versionName = "0.6.0"`) di `src-tauri/gen/android/app/build.gradle.kts`. Desktop `tauri.conf.json` juga `"version": "0.6.0"` — sinkron.
- **Output Rilis Tunggal di `testing/`** (seluruh versi ganda & sidecar tampak sudah dihapus):
  - Windows: `testing\RMusic.exe` (`68,499,968` bytes, build `12/8/2026 1:45:03 AM`) — BotGuard (`rustypipe-botguard.exe` & `rustypipe-botguard-real.exe`) sudah ditanam (`include_bytes!`) dan diekstrak otomatis secara tersembunyi ke `%APPDATA%\RMusic\bin` (atau `data\bin` jika mode portable aktif).
  - Android: `testing\RMusic.apk` (`24,405,222` bytes, `versionCode = 6021`, build `12/8/2026 1:50:22 AM`) — tidak terdampak ukuran karena embed BotGuard dibatasi `#[cfg(target_os = "windows")]`.
- **Testing desktop tanpa CMD**: selalu gunakan `cargo build --release` (bukan `cargo build`), copy `target\release\src-tauri.exe` → `testing\RMusic.exe`. Release build punya `windows_subsystem = "windows"` (console tidak muncul). Debug build (`cargo build`) selalu buka CMD.

---

### K. Fix Lagu Baru Loading Lama — Pre-Resolve Stream URL (Oleh Ade, `12/4/2026`)

**Root cause**: Saat pilih lagu baru, `play_track` → `open_progressive_stream` → `extract_stream_url` dipanggil untuk resolve URL streaming. Jika PO token cache cold/expired, `rustypipe` perlu generate PO token via botguard (~1-2 detik) + network round-trip YouTube (~0.5-1 detik) = total 1.5-3 detik per lagu baru yang belum pernah diputar. `preresolve_url` existed tapi baru dipanggil 600ms sebelum lagu selesai (untuk NEXT track), bukan saat user memilih lagu.

**Fix**: 3 perubahan kecil:
1. **`open_stream`** (`player.rs` line 327): cek in-memory URL cache (via `get_cached_stream_url`) SEBELUM call `extract_stream_url`. Jika URL sudah di-pre-resolve, skip extraction = ~0ms.
2. **`pre_resolve_stream`** Tauri command (`lib.rs` line 1015): memanggil `player.preresolve_url(video_id)` untuk warm-up cache.
3. **`playSingle`** (`App.svelte`): fire `pre_resolve_stream` saat track dipilih, SEBELUM `selectTrack` (fire-and-forget via `void invoke`). Cache ter-warm sebelum playback mulai → `open_stream` instant.

**Verification**: `open_progressive_stream` → `extract_stream_url` → cache hit → ~0ms. Cargo test 37/37, svelte-check 0/0, vitest 25/25.

---

### L. Audit Build, Fix Handler `pre_resolve_stream` & Konsolidasi Folder `testing/` (`12/5/2026`)

- **Fix command `pre_resolve_stream` tidak terdaftar (`src-tauri/src/lib.rs`)**: Commit `a40577c` mendefinisikan `#[tauri::command] async fn pre_resolve_stream(...)` tetapi belum mendaftarkannya di `tauri::generate_handler![...]` (memicu compiler warning `dead_code` di `src-tauri` dan membuat pemanggilan `invoke('pre_resolve_stream')` dari `App.svelte` gagal diam-diam). Sudah didaftarkan di `generate_handler![]`; `cargo check --manifest-path src-tauri/Cargo.toml` kini **0 errors, 0 warnings**.
- **Konsolidasi Folder `testing/` Menjadi 1 Versi Tunggal**:
  - Menghapus seluruh build ganda/usang (`RMusic-6015.apk`, `RMusic-v0.6.0.apk`, `RMusic-v0.6.0.exe`, `RMusic_prev.exe`, serta binary `RMusic.exe`/`RMusic.apk` versi sebelumnya).
  - Mempertahankan `rustypipe-botguard.exe` & `rustypipe-botguard-real.exe` karena wajib berada di folder yang sama dengan `testing\RMusic.exe` agar PO token YouTube berjalan tanpa flash jendela CMD.
  - Membangun ulang dari kode terbaru yang terverifikasi: **`testing\RMusic.exe`** (Windows release, `25,389,056` bytes) dan **`testing\RMusic.apk`** (Android universal/aarch64 release, `versionCode = 6016`, `24,368,422` bytes).
- **Aturan Baru `testing/` untuk Agent Berikutnya**: Selalu timpa langsung ke `testing\RMusic.exe` dan `testing\RMusic.apk` — jangan membuat file duplikat bertanda versi baru (`RMusic-v0.6.0.*`, `RMusic-6016.*`, `RMusic_prev.*`), dan jangan menaruh sidecar `rustypipe-botguard*.exe` secara terpisah di `testing/`.

---

### M. Single-File Portable Windows EXE — Embed BotGuard Tersembunyi (`12/5/2026`)

- **Mengapa tidak 1 source pure tanpa binary luar?** `rustypipe` mewajibkan eksekusi binary eksternal lewat `.botguard_bin(...)` (`rustypipe-botguard-real.exe` + wrapper GUI `crates/bg-hide` agar tidak muncul flash CMD saat generate PO token). Untuk membuat folder distribusi bersih 1 file `RMusic.exe`, kedua binary ditanam di dalam `core-player` saat compile Windows saja.
- **Perubahan (`crates/core-player/src/extractor.rs` & `src-tauri/src/lib.rs`)**:
  - Menanam `crates/core-player/bin/rustypipe-botguard.exe` (`236,032` bytes) dan `crates/core-player/bin/rustypipe-botguard-real.exe` (`42,800,128` bytes) dengan `include_bytes!` di balik `#[cfg(target_os = "windows")]` (Android APK tidak ikut membengkak, 0 byte tambahan).
  - `ensure_embedded_botguard_in_dir()` mengekstrak kedua binary secara atomik & idempoten (skip bila ukuran file sudah cocok) ke `resolve_app_data_dir().join("bin")` (`%APPDATA%\RMusic\bin`, atau `<exe_dir>\data\bin` / `<exe_dir>\portable\bin` jika mode portable dipakai) saat inisialisasi `YtMusicExtractor` / `find_botguard_bin()`.
  - `pub fn find_botguard_bin()` diekspor agar `check_system_health` di `src-tauri/src/lib.rs` mengecek `core_player::find_botguard_bin().is_file()` menggantikan path lama di samping EXE.
  - Sidecar tampak `testing\rustypipe-botguard.exe` dan `testing\rustypipe-botguard-real.exe` dihapus dari `testing/`.
- **Verifikasi**: `cargo test -p core-player` **38 passed, 0 failed** (termasuk `extractor::tests::embedded_botguard_extracts_idempotently`), `cargo check --manifest-path src-tauri/Cargo.toml` **0 errors, 0 warnings**, dan `testing\RMusic.exe` (`68,426,752` bytes) dibangun ulang mode release.

---

### N. Android: Tombol Perangkat (RMusic Connect) di Now-Playing Mobile (`12/5/2026`)

- **Masalah**: Di mobile now-playing, ikon/tombol untuk atur playing device hilang. Dock bawah hanya 3 ikon (Lyrics | Audio & EQ | Queue) dan tidak ada pintu masuk RMusic Connect picker.
- **Fix**:
  - `src/components/MobileNowPlayingSheet.svelte`: dock artwork kini **4 ikon** — Lyrics | **Devices** | Audio & EQ | Queue. Tombol `devices` (pakai `<Icon name="devices" />`) membuka `onOpenDevices?.()`; diberi indikator dot accent ketika `remoteTargetDeviceId` aktif (pemutaran dialihkan).
  - Prop baru: `remoteTargetDeviceId?: string | null` & `onOpenDevices?: () => void` (opsional, fallback aman bila pemanggil tidak mengirimnya).
  - `src/App.svelte`: meneruskan `{remoteTargetDeviceId}` + `onOpenDevices={() => (showConnectedDevicesModal = true)}` ke `MobileNowPlayingSheetComp` → kembali ke `ConnectedDevicesModal` (RMusic Connect picker yang sudah ada, tanpa fitur baru).
- **Verifikasi**: `svelte-check` **0 errors, 0 warnings**, `vitest` **25 passed, 0 failed**.

### O. Desktop: Popup Perangkat (Cast) Dirapikan Ala Spotify - Kompak & Minimalis (`12/5/2026`)

- **Masalah**: Popup device/cast di `PlayerBar.svelte` terlihat "murahan" — header uppercase tracking + chip hijau berdenyut "Realtime Aktif", baris aktif pakai background `emerald-500/10` besar, tombol login full-width berbuntut.
- **Fix** (`src/components/PlayerBar.svelte`):
  - Shell popup diperkecil `w-72 → w-64`, padding `p-1.5 → py-1.5`, rounded `2xl → xl`.
  - Header satu-baris minimalis: label "Perangkat" (font-medium, ukuran 11px) + status "Online"/"Offline" halus; chip hijau berdenyut + uppercase tracking dihapus.
  - Baris "Perangkat Ini": aksen hijau emerald diganti netral; checkbox tetap pakai `text-cast` (hijau halus, bukan blok highlight).
  - Baris perangkat lain: background emerald penuh diganti `bg-white/[0.07]` netral + ikon netral; sub-bar "Memutar · <judul>" ala Spotify (format `·`, bukan `:`). Tagline "Online • Siap diputar" samakan ke format `·`.
  - Aksesibilitas: `role="menuitemradio"` + `aria-checked` untuk baris yang bisa dipilih (fix warning svelte-check `aria-pressed` tidak valid di `menuitem`); `aria-expanded` di tombol pembuka.
- **Verifikasi**: `svelte-check` **0 errors, 0 warnings**, `vitest` **25 passed, 0 failed**.

### P. Fix Lagu Baru Loading Lama — Persist URL Metadata ke Disk (`12/5/2026`)

- **Masalah**: Fix lama (section K/L) hanya memanaskan cache URL di memori via `preresolve_url`. Saat user memilih lagu yang **belum pernah diputar** (cold path), pre-resolve beradu dengan play, dan `extract_stream_url` tetap jalan penuh: PO token (botguard) cold 1-2s + network round-trip Innertube 0.5-1s = total 1.5-3s.
- **Fix** (`crates/core-player/src/extractor.rs`):
  - Tambah **persistent URL metadata cache di disk**: setiap `extract_stream_url` tanpa `quality_override` menyimpan `ResolvedStream` (URL+itag+metadata) ke `%APPDATA%\RMusic\stream_url_cache\<video_id>.json`; `extract_stream_url` membaca disk jika in-memory cache miss dan URL belum expired (`expires_at` protected +60s, same rule as in-memory).
  - `invalidate_stream_cache` kini juga menghapus file disk (URL mati/CDN reject → kandidat `force_refresh`).
  - Efek: lagu yang **pernah di-resolve sekali** (di sesi/restart mana pun) langsung start ~0ms tanpa botguard/network karena hanya butuh baca JSON + hit CDN. Lagu benar-benar baru tetap butuh raw extract (tidak bisa dihindari).
- **Verifikasi**: `cargo test -p core-player` **38 passed, 0 failed**, `svelte-check` **0 errors, 0 warnings**, `vitest` **25 passed, 0 failed**. versionCode → `6019`.

### Q. Fix Auto-Skip Palsu + Starvation Decode — `ended_cleanly` & Parallel Tail (`12/5/2026`)

- **Masalah (3 gejala sekaligus, akar di core-player)**:
  1. **"kadang ke next otomatis"** — `QueryStatus` melaporkan `is_empty=true` untuk DUA kondisi: sumber lagu benar-benar selesai ATAU mati di tengah jalan (chunk timeout / decode error). `poll_state` lama memakai `is_ended = is_empty && had_active_track` → each network hiccup = auto-skip.
  2. **"kadang ga keplay"** — `open_progressive_stream` tail-loop **sekuensial** (512KB per chunk, timeout 20s + retry, 250ms) membuat decode kelaparan: satu chunk lambat → reader Symphonia menunggu 15s → "Progressive stream chunk timeout" → track gagal.
  3. **"kadang lama playnya"** — akar cold-path sudah ditangani di section P (disk cache), tapi tail sekuensial tetap bisa menahan progres pas decode sudah sampai depan buffer.
- **Fix (`crates/core-player/src/player.rs`)**:
  - **`ProgressiveStreamBuffer::is_finished()`** (baru): flag clean-end dimiliki audio thread.
  - **`QueryStatus` → 6-tuple `(pos, is_playing, is_empty, active_track_id, active_duration_secs, ended_cleanly)`**: saat buffer kosong, `ended_cleanly = buffer.is_finished()` (atau `true` bila tidak ada track aktif). Hanya decoder yang berhasil baca byte terakhir (buffer di-`mark_finished`) yang dianggap selesai bersih.
  - **`poll_state`**: `is_ended = is_empty && had_active_track ? ended_cleanly : (position-based checks)`. `remaining` tetap dipakai untuk blok prefetch 15s.
  - **Tail-loop paralel**: `open_progressive_stream` men-download 6 tail chunks **paralel** (Semaphore `TAIL_PARALLELISM=6`), mirroring pola `open_stream` 4-chunk. `active_url` dishare via `Arc<Mutex>`, refresh `extract_stream_url(force=true)` tetap jalan per-chunk saat 403/error, `mark_failed` hanya untuk error terminal. Decoder tidak lagi menunggu chunk sekuensial → tidak kelaparan.
- **Audit lanjutan (v6021) — fix "mati tengah jalan = beku"**: audit ulang menemukan kasus yang sebelumnya ke-telan: chunk mati final `mark_failed` → `ProgressiveReader` balikin `Err`, rodio hening (sink kosong tanpa sinyal). Hasil lama: `is_empty=true, is_finished=false` → `is_ended=false` → **lagu beku**. Fixed: `ended_cleanly` kini `b.is_finished() || b.is_failed()` di `QueryStatus` — `failed` = konfirmasi mati → lanjut; keduanya false (masih streaming) → tunggu. Bedanya dengan bug lama: dulu SEMUA empty skip; sekarang hanya konfirmasi mati yang skip.
- **Verifikasi**: `cargo test -p core-player` **38 passed, 0 failed**, `svelte-check` **0 errors, 0 warnings**, `vitest` **25 passed, 0 failed**. versionCode → `6021`. Artifak: `testing\RMusic.exe` + `testing\RMusic.apk` (multi-chunk release).

### R. Kesiapan Target Apple (macOS & iOS) & GitHub Actions (`12/8/2026`)
- **Pemisahan `desktop` vs `mobile` (iOS tidak lagi dianggap desktop)**:
  - `src-tauri/Cargo.toml`: `rfd` & `souvlaki` diganti ke `[target.'cfg(not(any(target_os = "android", target_os = "ios")))'.dependencies]`.
  - `crates/core-player/src/lib.rs`: `resolve_app_data_dir()` kini mengarahkan `ios` dan `macos` ke `$HOME/Library/Application Support/RMusic` (portable mode tetap diutamakan di desktop jika ada folder `data` / file `portable`).
  - `crates/core-player/src/extractor.rs`: `find_botguard_bin()` dibatasi `not(any(target_os = "android", target_os = "ios"))` dan memakai nama binary `rustypipe-botguard` (tanpa `.exe`) di non-Windows.
  - `src-tauri/src/lib.rs`: `resolve_download_dir()` memakai `~/Documents/RMusic_Downloads` (iOS) dan `~/Music/RMusic` (macOS, supaya tidak menulis ke dalam bundle read-only `/Applications/RMusic.app`); `pick_folder()` memakai `#[cfg(desktop)]`/`#[cfg(mobile)]`; `open_download_dir()` menambah `open` (macOS) & `xdg-open` (Linux); `scan_local_music_files()` menambah folder default macOS & iOS.
- **Workflow GitHub Actions**:
  - `.github/workflows/build-macos.yml`: ditambah upload artifact `.dmg` untuk `aarch64-apple-darwin` & `x86_64-apple-darwin`.
  - `.github/workflows/build-ios.yml`: baru — `tauri ios init --ci --skip-targets-install`, menyuntikkan `UIBackgroundModes: audio` ke `Info.plist`, build `xcodebuild archive` unsigned (`CODE_SIGNING_ALLOWED=NO`), lalu mengemas `RMusic-unsigned-ios.ipa` (siap sideload AltStore/Sideloadly) sebagai artifact.
- **Catatan Push GitHub**: `crates/core-player/bin/*.exe` di-gitignore (`bin/*.exe`) — tidak menghalangi macOS/iOS CI (karena embed hanya `#[cfg(target_os = "windows")]`), namun clone/CI Windows butuh mengisi `crates/core-player/bin/rustypipe-botguard*.exe`. Untuk push `.github/workflows/*.yml` lewat `gh`, token `gh` butuh scope `workflow` (`gh auth refresh -s workflow`).


### S. Tahap 2 — Recovery Track Sama, Single-Flight Refresh, Validasi Content-Range, Scheduler Prioritas Chunk (`12/9/2026`)

**Lingkup (Paket C dari `IMPLEMENTATION_PLAN.md`)**: pemulihan otomatis di track yang sama + resume posisi, bukan cuma "berhenti tapi jujur" seperti Tahap 1.

Perubahan di `crates/core-player/src/player.rs`:

- **C05 — validasi Content-Range/length** (`fetch_range_chunk_with_len`): body kini wajib `b.len() as u64 == expected` (dihitung dari range yang diminta). Body pendek/panjang salah ditolak (`Chunk length mismatch`), tidak lagi diteruskan ke decoder. `total_from_hdr` diambil dari `Content-Range: bytes X-Y/Z` (atau `Content-Length` hanya saat `start==0` + `200 OK`).
- **C06 — single-flight refresh URL** (`Preloader::refresh_stream_url`): `refresh_locks: Arc<Mutex<HashMap<String, Arc<Mutex<()>>>>>` keyed by `video_id` — banyak chunk yang gagal berbagi SATU freshly-refreshed URL, bukan tiap task hit `extract_stream_url(force=true)`. Memakai `self.clone()` di `open_progressive_stream` (metode `Preloader`), bukan `self.preloader` (itu di `StreamPlayer`).
- **Tail task per-chunk**: `extractor` (YtMusicExtractor, `!Copy`) di-clone per iterasi loop sebelum `tokio::spawn`; `current_url = { active_url.lock().unwrap().clone() }` — MutexGuard di-scope agar future `Send`.
- **Recovery di track sama** (`StreamPlayer::recover_current(video_id, resume_secs)`):
  - Budget `recovery_budget: HashMap<video_id, u32>` — **3 attempt per track**, di-reset saat sukses (buang entry). Habis → error tampil ke UI (bukan loop tanpa batas).
  - Single-flight `recovery_active: AtomicBool` — hanya 1 recovery in-flight.
  - On recover: `active_progressive.take()` di-`mark_failed("Recovery: reopening stream")` agar audio thread berhenti decode reader mati, lalu `play_track` ulang di track sama, lalu `seek_to(resume_secs)` bila `> 1.0s`.
- **Posisi resume akurat**: audio thread kini menyimpan `last_good_pos` (ter-update saat Playing); saat sink drain (empty) posisi yang dilaporkan = `last_good_pos` (bukan 0), dan branch `else` (no active player) saat `PlayerPhase::Error` juga mengembalikan `last_good_pos` — recovery tahu harus lanjut dari mana.
- **C07 — scheduler prioritas chunk**: dua semaphore — `sem_early` (2 permit) untuk chunk `idx <= 2` (tepat setelah chunk0) dan `sem` (TAIL_PARALLELISM=6) untuk chunk jauh. Early chunk tidak pernah antre di belakang chunk tail jauh → playback awal tetap ter-isi duluan.

Perubahan di `src-tauri/src/lib.rs`:

- Ticker state-update (ticker ~100ms) memicu **auto-recovery** saat `player_state == PlayerPhase::Error`: di-coalesce 1x per 2 detik (avoid spawn-storm) lalu `recover_current(track_id, position_secs)` di spawn async. Import `PlayerPhase` di `use core_player::{...}`.

**Verifikasi**: `cargo test -p core-player` **40 passed, 0 failed** (termasuk test baru `parse_content_range_total_extracts_whole_size` — regresi C05 via helper murni, bukan mock HTTP yang flaky di Windows), `cargo check --manifest-path src-tauri/Cargo.toml` **0 errors, 0 warnings**, `svelte-check` **0 errors, 0 warnings**, `vitest` **25 passed, 0 failed**.

**Belum dikerjakan (Tahap 3+)**: phase `Resolving`/`Recovering`/`Buffering` dari sisi `play_track` didorong penuh ke taksonomi `PlayerPhase` (sebagian sudah via `last_progressive_data`), uji fixture jaringan Content-Range (mock HTTP belum dibuat), queue/offline deterministik, versionCode belum naik.

---

### T. Tahap 3 (mulai) — Transisi Queue di Core + Modul `PlayQueue` (`12/9/2026`)

**Lingkup (Paket E inti dari `IMPLEMENTATION_PLAN.md`)**: satu pemilik keputusan transisi queue. Frontend menahan daftar + metadata, tetapi natural-end/repeat/next/prev deterministik kini ditanyakan ke core, bukan dihitung sendiri di JS.

Perubahan di `crates/core-player/src/queue.rs` (baru):

- `PlayQueue` — logic transisi murni, tanpa I/O/tokio, unit-testable tabel.
  - **Occurrence ID terpisah dari track ID** (`QueueEntry { id: u64, video_id }`): lagu duplikat = dua entry valid, tidak collapse.
  - `repeat` one/all/off, `peek_next`/`peek_prev` (prev wrap ke tail), `add_to_end`, `remove_entry` (adopsi entry berikut/tail), `reorder` (positional), `set_shuffle(on, seed)` — xorshift64 deterministik, simpan `order` asli, `shuffle off` = restore tanpa re-shuffle.
  - 10 test baru (total jadi **50**): duplikat, natural-end tanpa repeat=stop, repeat-all wrap, repeat-one loop, prev wrap, shuffle deterministik + restore, remove current/tail, reorder.

Perubahan di `crates/core-player/src/player.rs`:

- `StreamPlayer` kini punya `play_queue: Arc<RwLock<PlayQueue>>`. `set_queue` juga membangun/men-reset `PlayQueue` (frontend tetap memanggil `set_queue` tiap urutan berubah).
- API transisi: `queue_next` / `queue_prev` (pakai **stored current occurrence** → duplikat maju melewati slot-nya sendiri, tidak mundur ke salinan pertama), `queue_mark_current`, `set_repeat`.

Perubahan di `src-tauri/src/lib.rs`:

- Command baru: `queue_next`, `queue_prev`, `queue_mark_current`, `set_queue_repeat` (semua di register `invoke_handler`).

Perubahan di `src/App.svelte`:

- `handleTrackEnded` (natural end): minta `queue_next` ke core → `selectTrack` hasil; hanya bila core mengembalikan `null` (ulang off, queue habis) baru ekstensi radio/stop.
- `handleNext`/`handlePrev` user button: saat `shuffleMode === 'off'` minta keputusan ke core (`queue_next`/`queue_prev`); saat smart/enhanced shuffle (AI regeneration, bukan permutasi user) tetap frontend.
- `coreNextIndex()` helper: `invoke('queue_next')` → findIndex di `tracks`, fallback posisi sequential bila core unreachable.
- `selectTrack` sukses → `queue_mark_current`; `cycleRepeat` → `set_queue_repeat` (sinkronisasi mode ke core).
- `PlayerStateUpdate` tetap tak berubah kontrak; shuffle smart/enhanced tidak diubah (rekomendasi otomatis, bukan queue user).

**Verifikasi**: `cargo test -p core-player` **51 passed, 0 failed**, `cargo check --manifest-path src-tauri/Cargo.toml` **0 errors**, `svelte-check` **0 errors, 0 warnings**, `vitest` **25 passed, 0 failed**.

**Belum dikerjakan dalam Tahap 3 (kini tertutup di U)**: G dasar dan H — lihat section U.

---

### U. Tahap 3 — G dasar (reset DSP) + H (offline/resume/eviction) (`12/9/2026`)

**Lingkup**: menutup dua paket yang tersisa dari Tahap 3 sesuai `IMPLEMENTATION_PLAN.md`.

**Paket G dasar — DSP reset saat discontinuity**:
- Audit: reset state DSP saat seek **sudah terpasang** di `DspFilterSource::try_seek` (biquad basses/mids/trebles + graphic 10 band → `BiquadState::default()`, `cf_lp_l/r = 0`, `loudness_env = 0.04`, `current_gain = 1.0`, `peak_env = 0`, fade-in de-click 30ms re-arm, fade-out flag clear). Track change sudah aman karena `DspFilterSource::new` dibuat fresh per track — tidak ada state bocor antar track.
- Yang ditambahkan: **test** `dsp_seek_resets_smoothing_state` membuktikan seek menormalkan limiter + loudness + fade flags (sebelumnya hanya dijamin oleh konstruksi, tanpa jaminan regresi). `SineSource` diberi `try_seek` agar jalur nyata teruji.
- Coalesce seek di core **tidak dikerjakan**: slider frontend sudah mengirim 1 seek per drag (pointerup/change), koalesce di core hanya menambah kompleksitas tanpa kebutuhan terukur (sesuai temuan audit).

**Paket H — offline/download/eviction**:
- **Resume download**: `DownloadManager::new` dulu menghapus semua `.part` di startup (membunuh resume) — sekarang hanya menyapu `.part` yang **stale >48 jam**; error handler tidak lagi menghapus `.part` (dibiarkan untuk attempt berikutnya). `process_download` membaca offset `.part` existing (≥32 KB) dan **append** dari situ (`OpenOptions::append`), `start_byte` mulai dari `downloaded`, bukan 0.
- **Eviction `max_cache_mb`**: `write_and_enforce_stream_cache` + `prune_dir_lru` sudah ada (per-write). Gap: cap tidak ditegakkan saat **startup** bila tidak ada streaming setelahnya. Kini `StreamPlayer::new` memanggil `prune_dir_lru` (di-public) pada kedua cache dir — appdata `stream_cache` **dan** temp `rmusic_stream_cache` — dengan cap dari `max_cache_mb`. Folder download/offline user **tidak pernah** disentuh oleh `prune_dir_lru` (hanya cache dir yang dilewatkan eksplisit).
- **Restore queue/posisi tanpa autoplay**: sudah ada di frontend (`restoreQueue`/`restorePlaybackSession`, App.svelte) — audit memastikan tidak ada kerja tambahan; `currentStream` tetap `null` sehingga tidak auto-play.

**Verifikasi**: `cargo test -p core-player` **51 passed, 0 failed**, `cargo check -p src-tauri` **0 errors**, `svelte-check` **0 errors, 0 warnings**, `vitest` **25 passed, 0 failed**.

---

## 4. Catatan Penting Untuk Agent Berikutnya
1. **Jangan hapus CSP `wss://emflmyepccgjvbwcgdyj.supabase.co`** di `src-tauri/tauri.conf.json` — diperlukan oleh Supabase Realtime di Tauri WebView.
2. **Jangan kirim `positionSecs` ke `updateConnectPresence()`** (Presence `channel.track()`); gunakan `broadcastPlaybackState()` yang ter-throttle minimal 4 detik untuk sinkronisasi detik pemutaran.
3. **Jika mengembalikan tombol cepat RMusic Connect ke PlayerBar / MobileNowPlayingSheet**, gunakan `<Icon name="devices" />` (bukan `"laptop"`, karena `Icon.svelte` hanya mendukung `'devices'` dan `'smartphone'`).
4. **Build Rilis**: Setiap mengubah UI/Rust sebelum rilis baru, naikkan `versionCode` di `src-tauri/gen/android/app/build.gradle.kts`, dan jalankan build Windows (`cargo build --release`) secara berurutan (tidak paralel) dengan Android (`npx tauri android build --apk --target aarch64`) karena Android menjalankan `npm run build` yang menimpa `dist/`.
5. **Jika SMTC tetap kosong** setelah AUMID terpasang (sudah terverifikasi callback OK), langkah berikutnya: (a) pastikan window bukan minimize saat dicek, (b) uji dengan `cargo build --release` (package-ready), (c) pakai `ISystemMediaTransportControlsInterop` manual + `hwnd` window utama, bukan `GetForWindow` webview — setidaknya probe satu jalur itu sebelum menyalahkan souvlaki.
6. **Event listener di `onMount` harus di-cleanup** di `return()` fungsi cleanup. Rawan lek: `online`, `offline`, `focusin`, `focusout`, `visualViewport resize`, `navigator.connection change`. Semua harus ada `removeEventListener` terkait. Lihat `src/App.svelte` pola yang sudah diperbaiki (commit `dae8617`).


### S. Audit Cacat & Rilis `v0.6.1` (`12/12/2026`, `versionCode 6023`)

- **P0 (Playback & Recovery)**:
  - `extractor.rs`: `extract_stream_url()` me-race 3 client sekaligus (`VisionOS` + `iOS` + `AndroidVR`) via `JoinSet` dan menyimpan hasil fast-path ke disk cache (`store_disk_url`).
  - `player.rs`: `open_progressive_stream()` me-retry Chunk 0 sekali dengan URL fresh jika URL cache basi agar tetap di jalur progressive 192 KB; `resolve_empty_sink_phase()` memastikan sink kosong pada stream progressive yang belum `is_finished()` dipetakan ke `PlayerPhase::Error` (bukan `Ended`, unit test `empty_sink_unfinished_progressive_never_reports_ended`).
  - `src-tauri/src/lib.rs` & `src/App.svelte`: ketika `recover_current()` kehabisan budget (3 percobaan), backend mengirim `player://recovery-exhausted` dan frontend menampilkan toast lalu lanjut `handleNext()` agar playback tidak diam selamanya.
- **P1 (Stabilitas)**:
  - `extractor.rs`: `store_disk_url`, `load_disk_url`, dan `invalidate_stream_cache` dipindah ke `tokio::task::spawn_blocking`.
  - `player.rs`: `.lock().unwrap()` diganti `.lock().unwrap_or_else(|e| e.into_inner())` (29 titik) dan timeout `ProgressiveReader::read` dinaikkan dari 15s ke 30s.
  - `src-tauri/src/main.rs`: panic hook ganda dihapus (menyisakan hook rotasi 10 file di `src-tauri/src/lib.rs`).
- **P2 (Kebersihan & CI)**:
  - `extractor.rs`: `DESKTOP_BROWSER_UA` disatukan per `target_os`.
  - `.github/workflows/build-macos.yml` & `build-ios.yml`: `node-version` dinaikkan ke `22`.
- **Verifikasi & Rilis**: `cargo test -p core-player` **52 passed, 0 failed**, `cargo check` **0 errors, 0 warnings**, `svelte-check` **0 errors, 0 warnings**, `vitest` **25 passed, 0 failed**. Build terbaru di `testing/`: `RMusic.exe` (`68,801,536` bytes), `RMusic.apk` (`24,543,098` bytes, `versionCode 6023`).

### V. Tahap 4 — Latensi terinstrumentasi, guard representasi, rilis `0.6.1` (`12/18/2026`, `versionCode 6025`)

- **Warm-up URL global** (`0717ad2`): `pre_resolve_stream` dipanggil dari `selectTrack()` untuk semua jalur play, bukan hanya `playSingle()`.
- **4A Instrumentasi** (`cc825b4`): `latency_log()` di `crates/core-player/src/player.rs`, aktif hanya dengan env `RMUSIC_LATENCY_LOG=1`. Fase `resolve`, `chunk0`, `decoder_ready`; hanya video_id + ms, tanpa URL/token.
- **4C Guard representasi**: `same_representation(expected_itag, expected_len, refreshed)` — refresh URL yang itag/ukurannya berbeda tidak boleh melanjutkan buffer parsial; buffer ditandai failed untuk reopen. Unit test `refreshed_url_must_match_representation`.
- **4F UI error**: banner error kini punya Coba lagi (`selectTrack(queueIndex, forceRestart)`) dan Lewati (`handleNext`), tombol tutup ber-`aria-label`.
- **4D/4E audit**: `RMusicPlaybackService.kt` sudah punya fallback notification saat `MainActivity.instance` null, jadi tidak dirombak tanpa perangkat uji. Manifest checksum + filter entri offline yatim belum dikerjakan.
- **Verifikasi**: `cargo test -p core-player` **54/54**, `svelte-check` **0/0**, `vitest` **25/25**, `cargo check src-tauri` sukses, `npm run build` sukses.
- **Artefak rilis** (urutan Windows → Android, versionCode `6024 → 6025` commit `0886248`):
  - `testing/RMusic-0.6.1-6025.exe` — 68,841,984 bytes, SHA-256 `4777BB2900D2DF397CB3972A6D7DF2E9028E6823E5E6D971E3B26BC4E03DC679`. Catatan: `testing/RMusic.exe` lama sedang dipakai proses berjalan sehingga tidak ditimpa.
  - `testing/RMusic-0.6.1-6025.apk` dan `testing/RMusic.apk` — 24,563,650 bytes, SHA-256 `F81FBB1A4E7125F0C60C4D1D4A291A3738E886E5C2D20AB76947BFADCAEDC08D`. Metadata terverifikasi via `aapt dump badging`: `com.rmusic.stream`, versionCode `6025`, versionName `0.6.1`.
- **Belum teruji (jangan diklaim)**: sampel latency p95, soak 60 menit screen-off, lifecycle Android (focus/Bluetooth/process death), keyboard/screen reader, dan instalasi APK di perangkat fisik. Status per tahap ada di `IMPLEMENTATION_PLAN.md` section 10.

### W. Audit menyeluruh + perbaikan cacat (`12/18/2026`, sekitar 30 titik cek)

Diperbaiki dan terverifikasi (`4e7fbba`, `b150776`):

- **Data loss**: gagal decode file offline tidak lagi menghapus file unduhan user + entri DB; hanya fallback streaming. Sebelumnya error device sesaat ikut menghapus.
- **Korupsi resume**: resume download kini wajib cocok identitas representasi (`itag:size` di sidecar `.meta`); beda kualitas/format restart dari 0, bukan append byte tak cocok. `.part` lama tanpa sidecar juga restart.
- **Cache kualitas**: file cache URL disk kini dikunci kualitas (`{id}.{quality}.json`); invalidasi menghapus semua varian. Sebelumnya ganti kualitas resurrect URL lama setelah restart.
- **Path traversal**: semua path cache (`stream_cache`, `stream_url_cache`, `lyrics_cache_v2`) memakai `sanitize_video_id`.
- **Panic paths**: `lock().unwrap()` DSP dan dua `Regex::new().unwrap()` extractor diganti handler aman.
- **Dibuang**: `MiniPipWidget.svelte` (dead, tidak pernah diimpor), `percent_decode` duplikat mati di `src-tauri/src/lib.rs`, branch mati di `queue.rs::remove_entry`, dependensi tak terpakai `thiserror`, `tracing`, `stream-download` (diganti `reqwest::header::CONTENT_RANGE`). Total -524/+58 baris pada 2 commit.
- **Android**: `android:allowBackup="false"` (data library tidak ikut backup lintas perangkat).
- **Bersih terkonfirmasi**: `npm audit` 0 vulnerabilities, permission Android semua terpakai, 4 interval frontend punya `clearInterval`, log error tidak membocorkan URL/token, `cargo check` 0 warning.
- **Verifikasi**: `cargo test` **54/54**, `cargo check --workspace --all-targets` sukses, `svelte-check` **0/0**, `vitest` **25/25**, `npm run build` sukses. Clippy masih 166 warning gaya (bukan bug); bundle JS utama 992 kB belum dipecah.

Belum disentuh (residual jujur): monolit `App.svelte`/`extractor.rs` belum dipecah (berisiko tanpa manfaat terukur), `rquickjs` direct dependency tidak terpakai di src desktop (dibiarkan untuk jalur iOS), uji perangkat fisik tetap belum dilakukan. Artefak rilis perlu dibangun ulang dengan versionCode baru sebelum distribusi karena perubahan di atas belum masuk EXE/APK 6025.

### X. Perbaikan algoritma rekomendasi (`12/18/2026`, commit `cc34800`)

- **Search ranker** (`searchRanker.ts`): skor berbasis cakupan token judul/artis/raw (sebelumnya perbandingan seluruh string membuat query `"coldplay yellow"` skor ~0 dan affinity +40 memilih lagu salah); varian tak diminta (remix/live/karaoke/cover/sped up/slowed/nightcore/8d) kena penalti, varian yang diminta eksplisit tetap dapat poin; affinity diturunkan jadi tiebreak (`min(6, affinity*0.3)`); urutan sumber jadi tiebreak stabil. Album/artis/playlist diurutkan dengan cakupan token yang sama.
- **Taste profile** (`tasteProfile.ts`): skor track/artis dibatasi `[-20, 120]` setelah tiap event (sebelumnya loop +6 tanpa batas); bury 7 hari kini benar-benar lepas saat `buriedUntil` kedaluwarsa (sebelumnya `consecutiveSkips >= 3` membekukan bury selamanya); time-of-day hanya dihitung dari play valid/complete/loop, bukan skip, dan tanpa `Unknown Artist`.
- **Smart queue** (`smartQueueManager.ts`): `isSameSong` tidak lagi mencocokkan placeholder `Unknown Artist`; logika dedup dipusatkan di `isSameSong`/`sameNormalizedArtist` di `tasteProfile.ts`; `getNextMultiSeedRadio` mencampur urutan relevansi radio + affinity terbatas (bukan affinity mentah).
- **Home curator** (`homeCurator.ts`): dedup lintas upload (Official Video vs Audio) memakai `isSameSong` di Daily Mix, Top Picks, Because You Listened/Liked, dan Seasonal Anime; shelf "Because You Liked" tidak lagi kosong total di region JP saat liked track tidak match region; judul/tahun Seasonal Anime tidak lagi hardcode 2026.
- **Test**: `searchRanker.test.ts` (4), `smartQueueManager.test.ts` (7), `homeCurator.test.ts` (+1). Total `vitest` **37/37**, `svelte-check` **0/0**, `npm run build` sukses. Belum ada perubahan Rust; `cargo test` tetap 54/54 dari commit sebelumnya.

### Y. Rilis `0.6.1` build `6026` (`12/18/2026`, commit `cc34800` + `2626063`)

- **Version**: Android `versionCode = 6026` (`src-tauri/gen/android/app/build.gradle.kts`), `versionName = 0.6.1`.
- **Verifikasi**: `vitest` **37/37** (6 file), `svelte-check` **0/0**, `npm run build` sukses, `cargo build --release` sukses (14m09s).
- **Artefak Windows** (`testing/RMusic-0.6.1-6026.exe`): 68,338,176 bytes, SHA-256 `C8B9CE00F2B9633869B447E6A7E6F67A1A25E7F7CA9F9E538A2DE71FCEBAF8EE` (dari `target/release/src-tauri.exe`).
- **Artefak Android** (`testing/RMusic-0.6.1-6026.apk` dan `testing/RMusic.apk`): 23,803,538 bytes, SHA-256 `FA3AFA70BCEB96A22F28DCEE564930053D2065C346E6E11F91FAC68F3DFE0830`. `aapt dump badging`: `com.rmusic.stream`, versionCode `6026`, versionName `0.6.1`, label `RMusic`.
- **Catatan**: build Android menjalankan `npm run build` ulang sehingga `dist/` sesuai; EXE release tidak ditimpa ke `testing/RMusic.exe` karena proses lama masih berjalan (file baru disimpan sebagai `-6026.exe`).
- **Belum teruji**: instalasi + playback di perangkat fisik Windows/Android, latency p95, soak 60 menit, lifecycle Android.

- **Catatan build 6026 (dirapikan)**: `testing/` kini hanya berisi `RMusic.exe` (6026, SHA `C8B9CE00…EBAF8EE`) dan `RMusic.apk` (6026, SHA `FA3AFA70…DFE0830`); file duplikat `-6025`/`-6026` dihapus. Proses RMusic yang berjalan (PID 3616) masih memakai image lama yang sudah dihapus dari disk — restart aplikasi agar memakai 6026.

### Z. UI Monokrom Instrumen + Jade Signal & rilis `0.6.1` build `6027` (`12/18/2026`, commit `7633e41`, `66e122f`, `290f1c5`)

- **Arah final UI**: permukaan grayscale bersih (Monokrom Instrumen) + aksen default Jade Signal `#2dd4bf` milik sendiri menggantikan merah Apple `#fa233b` di `colorExtractor.ts` dan seluruh titik hardcoded `#FA2D48`. Bauhaus Cetak (`7633e41`) dan Deck Kaset (tidak ter-commit) ditinggalkan. Label mono `.inst-label`, angka tabular global, radius 4–24px.
- **Verifikasi sebelum build (semua jalur)**: grep token yatim nihil (`bau-*`, `accent-red/blue`, `deck-*`, `fa2d48`); vitest **37/37**; svelte-check **0/0**; `cargo test -p core-player` **54/54**; `npm run build` sukses; CSS bundle mengandung `.inst-label`, `--font-mono`, dan jade; smoke-test `vite preview` HTTP 200.
- **Rilis**: Android `versionCode = 6027`, `versionName = 0.6.1`.
  - `testing/RMusic.exe` — 68,338,176 bytes, SHA-256 `C7AF1F2FB973E24BEAF52849DC8827FF4E04A299168F7639CE686EEE3194E834`.
  - `testing/RMusic.apk` — 23,803,538 bytes, SHA-256 `0A5C3AC6D203270084500A05EA6A59E501634BEF9788A7E7F2748410A2A72B93`; aapt: `com.rmusic.stream`, versionCode `6027`, versionName `0.6.1`. Frontend tertanam di `librmusic_lib.so` (terbangun ulang sesi ini), jadi tidak ada file CSS terpisah di dalam APK.
- **Belum teruji**: instalasi + playback di perangkat fisik, screenshot visual UI baru (preview hanya HTTP-level), latency p95, soak, lifecycle Android. Risiko lama yang tidak berubah: ikon hitam tombol play mobile di atas warna artwork sangat gelap (perilaku dinamis lama, bukan regresi UI ini).

### AA. Sinkronisasi lirik + responsivitas highlight (`12/22/2026`, belum di-commit)

- **Feed posisi halus**: `src/App.svelte` menambah `lyricPos` + ekstrapolasi rAF saat `isPlaying && !isScrubbing`; tick 100 ms dari `player://state-update` hanya jadi anchor (`syncLyricPos`), jadi highlight tidak lagi melompat per 100 ms. `lyricPos` diteruskan ke `RightDrawer`, `ZenPlayerView`, `MobileNowPlayingSheet` (default = `positionSecs`).
- **Lead palsu dibuang**: `+0.25` di ketiga view dihapus; offset murni dari `lyricsOffset` (default 0, step 0.5 dtk, clamp ±10, persist). Pencarian baris aktif dipusatkan di `findActiveLyricIndex` (`src/lib/lyricsTranslate.ts`, binary search `pos = positionSecs + offsetSecs`).
- **Lirik non-sync jujur**: `crates/core-player/src/extractor.rs` → `fetch_lrclib_synced` hanya mengembalikan LRC bertimestamp asli (fallback plain exact/search dibuang); fallback Innertube `music_lyrics` menghasilkan `synced: false` dengan `start_secs: 0.0`; cache dinaikkan ke `lyrics_cache_v3`. `App.svelte` mengosongkan `lines` saat `!lyricsSynced`, dan `LyricsView` punya cabang render teks polos.
- **Scroll/CSS diringankan**: `scrollIntoView` jadi `behavior: 'auto'` di ketiga view (hanya saat indeks aktif berubah); `scroll-smooth`, `transition-all`, `scale(1.02)`/`text-shadow` baris lirik, `drop-shadow-md`, dan `blur-[100px]` dihapus/dikurangi; tombol Sync + widget offset (− / + 0.5 dtk via `adjustLyricsOffset`) memakai `bg-obsidian/90` tanpa blur/shadow.
- **Test**: `src/lib/logic.test.ts` + blok `findActiveLyricIndex`.
- **Verifikasi**: `npm run check` 0 error 0 warning; `npm run test` 39/39 (6 file); `npm run build` sukses (3.07 dtk); `cargo test -p core-player` 54/54; `cargo check --manifest-path src-tauri\Cargo.toml` sukses.
- **Belum disentuh**: sapuan kosmetik sisa `shadow-[...]`/`zinc-*` di `PlayerBar`, `MobileNav`, `HomeView` tidak dilakukan; uji di perangkat fisik (rasio sinkron lirik aktual) belum.
- **Rilis build 6028 (`12/22/2026`)**: `versionCode` 6027 → 6028 (`src-tauri/gen/android/app/build.gradle.kts`), `versionName` 0.6.1.
  - `testing/RMusic.exe` — 68,461,568 bytes, SHA-256 `C82732F44564616A4BE21880E1167315DE3B41AC9CF3CE63D95BF609B6858EF7` (dari `target/release/src-tauri.exe`, `cargo build --release` sukses).
  - `testing/RMusic.apk` — 23,864,722 bytes, SHA-256 `615AA64FEAB94F7E8CCF7571724307E4F5C988C1F15DDDF80DC0B0430CEBB779`; aapt2: `com.rmusic.stream`, versionCode `6028`, versionName `0.6.1`. Frontend tertanam di `librmusic_lib.so` (terbangun ulang sesi ini).
  - `npx tauri android build --apk --target aarch64` sukses (`Finished 1 APK` universal). Catatan build: `librmusic_lib.so` tidak ter-strip (packaged as-is), warning Gradle lama (`android.newDsl`, `libraryVariants`) tidak diubah.
- **Belum teruji**: install + playback di perangkat fisik, akurasi sinkron lirik aktual, latency p95, soak.
- **Sapuan premium UI/icon (`12/23/2026`)**: stroke ikon `Icon.svelte` diseragamkan 2 → 1.75 (download check 2.2, progress 2); sisa `zinc-*`/`bg-zinc-950`/`hover:bg-zinc-200` di `PlayerBar`, `MobileNav`, `MobileMiniPlayer`, `AppHeader`, `AppSidebar`, `HomeView`, `TrackRow` diganti token `muted-fg`/`abyss`/`panel2`; shadow arbitrer ganda di dock/PlayerBar/kartu HomeView dibuang (cukup bayangan `.bc-glass-dock` + ring inset), tombol play PlayerBar pakai `shadow shadow-black/40 ring-black/10`, nav aktif MobileNav/Sidebar ditambah ring inset tipis. Verifikasi: svelte-check 0/0, build sukses, vitest 39/39 saat diulang (homeCurator flaky 1x, lolos isolasi 10/10).
- **Audit anti-slop (`12/23/2026`)**: ubin mood HomeView yang tadinya gradient pelangi per mood (8 warna) kini `bg-panel` solid monokrom; `group-hover:scale-*` artwork di HomeView/TrackRow/PlayerBar dibuang (state hover tanpa layout jitter); `transition-all` tombol ikon PlayerBar diganti `transition-[background-color,color,transform]`. Hasil skill `ui-ux-pro-max` (dark minimal): hindari gradient/shadow tak perlu, satu aksen, hierarki jelas. Verifikasi: svelte-check 0/0, build 2.71 dtk, vitest homeCurator+logic 23/23 isolasi (suite penuh masih flaky 1 di homeCurator). Sisa tercatat: `transition-all`/`shadow`/`zinc-*` masih banyak di modal & view lain (belum disapu), tombol `✕` literal teks di beberapa modal belum diganti ikon SVG.
- **Sapuan anti-slop menyeluruh (`12/23/2026`)**: semua `src/**/*.svelte` (32 file) — `zinc-*` → token tema (`muted-fg`/`white/75-85`/`panel`/`abyss`, hasil akhir 0); `transition-all` (188) → `transition-[background-color,color,transform,opacity,width,height]` (0); `shadow-[...]` arbitrer dibuang (0); `group-hover:scale-*` dibuang (0); warna gradient data genre `browseCategories` di `App.svelte` → `bg-panel`; tombol `✕` literal di `App.svelte` → `<Icon name="x">`. Verifikasi: svelte-check 0/0, build 2.86 dtk, vitest isolasi 23/23 (suite penuh tetap flaky 1 di homeCurator, bukan regresi). Sisa jujur: `backdrop-blur`/`shadow` standar modal & glow artwork memang dipertahankan (fungsional, bukan dekorasi), hex arbitrer `[#1c1c1f]`/`[#18181a]` di sebagian modal belum diganti token, dan belum ada cek visual di device fisik.
- **Rilis build 6029 (`12/23/2026`)**: `versionCode` 6028 → 6029, `versionName` 0.6.1. Isi: sapuan anti-slop UI di atas + perbaikan sinkron lirik (section AA).
  - `testing/RMusic.exe` — 68,461,568 bytes, SHA-256 `D1AF1CE6DF49CFDB0B82BD0DDFE2E3BC9946C44A1256D22AD952FAABCAE2B5BF` (`cargo build --release` 10m25s).
  - `testing/RMusic.apk` — 23,864,722 bytes, SHA-256 `59FD379AA94CBD387B36FCFF9B35F6C3F1C84F0D0C5798184BBEF76031D5A693`; aapt2: `com.rmusic.stream`, versionCode `6029`, versionName `0.6.1`.
  - Catatan: `librmusic_lib.so` tetap tidak ter-strip (packaged as-is, sama seperti 6028).

### AB. Upgrade UI/UX, Hardening Keamanan, & Rilis `v0.6.2` (`12/24–12/25/2026`, commits `f77cc31`, `32b5300`)

- **UI/UX Studio Glass & Icon/Button Overhaul (`f77cc31`)**:
  - Menambahkan helper `accentTextOn(hex)` (`--accent-on`), token tombol bersama (`.rm-btn-primary`, `.rm-btn-accent`, `.rm-btn-ghost`, `.rm-icon-btn`, `.rm-btn-play`), `.rm-surface`, `.rm-hero-scrim`, serta memperbaiki `:focus-visible`/`::selection` di `src/app.css`.
  - Merombak `Icon.svelte` (memperbaiki `disc`, `playlist`, `activity`, glyph transport rounded optis, menyeragamkan stroke ke `1.6`, menambah `window-min`/`window-max`/`window-close`/`minimize-2`/`handoff`/`link`/`speaker`/`infinity`).
  - Memoles `HomeView`, `AppSidebar` (bar aktif tetap tampil saat collapsed), `AppHeader`, `PlayerBar`, `TrackRow`, `MobileMiniPlayer`, `MobileNav` (pill indikator bawah bebas tabrakan descender), `MobileNowPlayingSheet`, `MobileBottomSheet`, `ContextMenu`, `ZenPlayerView`, modal (`ConnectedDevicesModal`, `CreatePlaylistModal`, `ImportPlaylistModal`, `AddToPlaylistModal`, `OnboardingModal`, `CloudAccountModal`, `DeviceSyncModal`, `AudioFxModal`, `ListeningStatsModal`, `ListenTogetherModal`), dan view (`ArtistDetailView`, `CollectionDetailView`, `LibraryView`).
- **Hardening Keamanan & Fix Glitch Dock (`32b5300`)**:
  - MQTT handoff dipindah ke topic per-akun (`rmusic/handoff/v2/<userId>`) dengan `sender_id` dedupe; kode sync/room pakai `crypto.getRandomValues()`; callback `publish` & timeout connect diperbaiki; validasi host `sync` di `listenTogether`.
  - `src/App.svelte`: cancel timer `transferSeekTimer`/`transferPauseTimer`, validasi payload command remote, dan ganti `innerHTML` fallback cover ke `createElementNS`.
  - `src-tauri/tauri.conf.json`: `connect-src` CSP dikunci ke origin yang dipakai aplikasi.
  - `src-tauri/src/lib.rs`: validasi `canonicalize` path di `get_local_lyrics`; menghapus 11 command dead `yt_*` / `open_yt_login_window` / `yt_confirm_login_window` + `extract_yt_cookies`.
  - `crates/core-player/`: `is_safe_path` untuk seluruh penghapusan sidecar di `downloader.rs`; byte-compare penuh di `write_embedded_if_needed` (`extractor.rs`).
  - Android: `file_paths.xml` dipersempit (hapus `<external-path path="." />`), custom widget action memakai token `SecureRandom` privat (`RMusicAppWidgetProvider.kt`) dan dihapus dari `<intent-filter>` publik, `MainActivity.kt` menghapus `renewHandler` bocor & dead `getYouTubeCookies()`/`openYouTubeLogin()`, memvalidasi `openBrowser`/`fetchArtwork`/`openFolderInFileManager`.
  - Memperbaiki glitch dock transparan/kedap-kedip akibat inline `background-image: radial-gradient(...)` yang menimpa `.bc-glass-dock` di `PlayerBar.svelte` & `MobileMiniPlayer.svelte` (dipindah ke layer anak `-z-10`, base gelap + `isolation: isolate; transform: translateZ(0)`).
  - Mengemas `Minimize`/`Maximize`/`Close` dalam kapsul frosted di `AppHeader.svelte` & mengganti `Exit Full Screen` ke ikon `minimize-2` + label `Exit` di `ZenPlayerView.svelte`.
  - Memperbaiki flaky test `src/lib/engine/homeCurator.test.ts`.
- **Polish `v0.6.2` (`versionCode 6033`)**:
  - Menyeragamkan copy Bahasa Indonesia di `OnboardingModal.svelte`.
  - Menempatkan `PlayerBar` (`absolute` di dalam kolom workspace `relative`) agar selalu tepat di tengah area konten kanan, tidak memotong sidebar.
  - Bump versi ke `0.6.2` (`package.json`, `tauri.conf.json`, `src-tauri/Cargo.toml`, `crates/core-player/Cargo.toml`, `build.gradle.kts` `versionCode = 6033`).
- **Auto-update GitHub Releases (`12/25/2026`)**: PC pakai `tauri-plugin-updater` + `tauri-plugin-process` (desktop-only di `Cargo.toml`/`lib.rs`, pola `let builder` + cfg); Android cek `latest.json` yang sama dari frontend (`src/lib/updater.ts`, throttle 24 jam, startup check di `App.svelte` + banner "RMusic vX tersedia"). Endpoint: `https://github.com/rerektz/RMusic/releases/latest/download/latest.json`, `bundle.createUpdaterArtifacts: true`, CSP `connect-src` + `https://github.com`. Kunci signing dibuat di `src-tauri/updater.key` (+ `.pub`, keduanya di-`.gitignore`) — **wajib dibackup**, hilang = update tidak bisa diterbitkan lagi. Rilis: `scripts/release-update.ps1` (build NSIS + APK, suntik field `android` ke latest.json, cetak perintah `gh release create`). Batas jujur: Android tidak bisa silent-install (NS Android) — tombol Update membuka APK di browser, user tap install manual (ala Mihon versi "detect + prompt"); `cargo check` sukses, svelte-check 0/0, tapi alur unduh/install belum pernah diuji end-to-end (belum ada rilis GitHub pertama, installer NSIS belum pernah dibangun dari config ini).
- **Auto-install PC + cleanup temp (`12/25/2026`)**: desktop sekarang auto-install tanpa klik (`downloadAndInstall` langsung jalan setelah check; `windows.installMode: "quiet"` = NSIS `/S` + `/R` restart). Banner hanya info saat `auto`. Plugin updater ternyata **tidak** menghapus installer %TEMP%-nya (ia `process::exit(0)` sebelum destructor TempPath jalan, folder `RMusic-<ver>-updater-*` dibuat dengan `.keep()`), jadi `lib.rs` menyapu folder sisa itu di `setup` Windows (prefix `RMusic-` + mengandung `-updater-`, aman karena belum ada install berjalan). Android tetap manual (OS tidak izinkan silent install). Repo GitHub direname `RMusic` → `player`, endpoint latest.json ikut baru, README/deskripsi/topics dibuat generik; commit `9d41baf` ter-push. Verifikasi: cargo check EXIT 0, svelte-check 0/0.
- **Rilis GitHub v0.6.2 terbit (`12/25/2026`)**: release `v0.6.2` di `rerektz/player` sudah ada dari sesi sebelumnya (aset lama `RMusic.exe` 67,8 MB + `RMusic.apk` 23,5 MB); ditambah `RMusic-Setup.exe` (18.927.941 B, sha256 `c73669d1...168`), `.sig`, dan `latest.json` dari build lokal ter-sign. Endpoint publik terverifikasi: `GET /releases/latest/download/latest.json` tanpa auth mengembalikan JSON v0.6.2. Catatan: APK di rilis itu build lama (sebelum `updater.ts`), jadi auto-detect Android baru berfungsi setelah APK dibangun ulang dari frontend terkini.
- **Rilis GitHub v0.6.3 (`12/26/2026`)**: bump versi 0.6.3 di package.json/tauri.conf/Cargo.toml (src-tauri + core-player) + versionCode 6034 (`d1f1f64`). Windows installer NSIS ter-sign dibangun lokal; Android gagal pertama karena permission updater di capability utama tidak dikenal di target Android — diperbaiki dengan capability desktop-only `src-tauri/capabilities/updater.json` (`platforms: windows/macOS/linux`, `484b746`), lalu APK hijau. Rilis `rerektz/player` tag `v0.6.3`: `RMusic-Setup.exe` 18.924.360 B sha256 `c7166d41...404`, `RMusic.apk` 23.563.006 B (aapt2 versionCode 6034/versionName 0.6.3), `latest.json` terverifikasi publik di endpoint `/releases/latest/download/latest.json` kini melayani 0.6.3 dengan signature cocok file lokal. `testing/RMusic.exe|apk` ikut diperbarui ke build ini.
