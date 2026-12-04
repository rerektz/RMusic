# RMusic 🎵

Ultra-lightweight cross-platform music streaming application for **PC (Windows)** and **Mobile (Android)** powered by YouTube Music, Tauri v2, Svelte 5, and Rust.

---

## 📁 Struktur Folder & Panduan File

Untuk memudahkan navigasi kode, struktur proyek diorganisir sebagai berikut:

```text
RMusic/
├── build-output/                 # File hasil build siap pakai (EXE & APK)
│   ├── RMusic.exe                # Aplikasi Desktop Windows
│   └── RMusic.apk                # Installer APK Android
│
├── bin/                          # Binary tools pendukung (Botguard runtime)
│   ├── rustypipe-botguard.exe    # Wrapper GUI (mencegah flash CMD saat spawn)
│   └── rustypipe-botguard-real.exe  # Binary botguard asli (dipanggil wrapper)
│
├── crates/                       # Cargo Workspace Crates (Pure Rust Logic)
│   └── core-player/              # Audio streaming engine
│       ├── Cargo.toml
│       └── src/
│           ├── lib.rs            # Extractor, StreamPlayer, Ring-buffer & Lyrics
│           └── bin/
│               └── cli.rs        # CLI runner untuk testing audio via terminal
│
├── src/                          # Frontend UI (Svelte 5 + TypeScript + Tailwind)
│   ├── components/               # Komponen UI modular
│   │   ├── AmbientBackground.svelte  # Apple Music 64x64 GPU mesh background
│   │   └── LyricsView.svelte         # Time-synced lyrics viewer & scrubber
│   ├── app.css                   # Tailwind styles & hardware-acceleration rules
│   ├── App.svelte                # Shell utama: Sidebar (PC) + Mini-player & Drawer (Android)
│   ├── main.ts                   # Entry point frontend
│   └── types.ts                  # Data interface TypeScript (TrackInfo, State, Lyrics)
│
├── src-tauri/                    # Tauri v2 Bridge & Target Platform
│   ├── src/
│   │   ├── lib.rs                # Tauri IPC Commands (`search_tracks`, `play_track`, dll)
│   │   └── main.rs               # Desktop entry point
│   ├── gen/android/              # Project Android Studio & Gradle
│   │   └── app/build/outputs/apk # Lokasi output APK hasil build
│   ├── tauri.conf.json           # Konfigurasi aplikasi & window Tauri
│   └── Cargo.toml
│
├── index.html                    # Root HTML template
├── package.json                  # Dependensi Node & script Vite
├── tsconfig.json                 # Konfigurasi TypeScript
└── vite.config.ts                # Konfigurasi Vite & Svelte
```

---

## 🚀 Perintah Cepat

### 1. Jalankan Mode Desktop (PC)
```bash
npm run tauri dev
```

### 2. Build APK Android
```bash
npx @tauri-apps/cli android build --debug --target aarch64 --apk
```
*Output file APK tersimpan di:*  
`src-tauri/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk`

### 3. Test Audio Engine via CLI (Terminal)
```bash
cargo run --package core-player --bin cli -- "Daft Punk"
```
