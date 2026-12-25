# player

Cross-platform application for **Windows desktop** and **Android**, built with
Tauri v2 (Rust bridge + audio engine) and Svelte 5 / TypeScript (frontend).

## Project structure

```text
player/
├── crates/
│   └── core-player/              # Rust engine: extraction, playback, storage
├── src/                          # Frontend (Svelte 5 + TypeScript + Tailwind CSS v4)
│   ├── components/               # UI components
│   ├── views/                    # Full-page views
│   ├── lib/                      # Services & utilities
│   ├── App.svelte                # Application shell
│   └── main.ts                   # Frontend entry point
└── src-tauri/                    # Tauri v2 bridge & platform projects
    ├── src/                      # IPC commands and desktop entry point
    ├── gen/android/              # Android Studio / Gradle project
    ├── tauri.conf.json           # App configuration
    └── Cargo.toml
```

## Commands

### Desktop (development)

```bash
npm run tauri dev
```

### Android APK (debug)

```bash
npx @tauri-apps/cli android build --debug --target aarch64 --apk
```

Output: `src-tauri/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk`

### Rust engine CLI

```bash
cargo run --package core-player --bin cli -- "query"
```

## Tech stack

- **Frontend**: Svelte 5, TypeScript, Tailwind CSS v4, Vite
- **Desktop & mobile shell**: Tauri v2
- **Backend/engine**: Rust (workspace crate `core-player`)
- **Auth/sync (optional)**: Supabase
