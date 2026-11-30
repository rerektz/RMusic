# RMusic Desktop UI/UX Redesign Specification (`desain-desktop.md`)

> **Dokumen Spesifikasi Desain Khusus Desktop (Windows / macOS / Linux)**  
> Memisahkan antarmuka Desktop secara penuh dari arsitektur Mobile Android agar sesuai dengan ergonomi keyboard + mouse widescreen.

---

## 1. Perbedaan Mendasar Desktop vs Android

| Aspek | Desktop (PC / Widescreen) | Android (Mobile) |
|---|---|---|
| **Navigasi Utama** | **Permanent Left Sidebar** (Slim 220px/Collapsible) + Top Omnibar | **Floating Bottom Capsule Island** (`MobileNav`) + Top Bar |
| **Pencarian** | Omnibar Tengah Lebar + Search History Pills + Split Top Result & Songs | Full-screen Search View + Filter Chips Horizontal |
| **Player Bar** | **Floating Capsule Dock** di tengah bawah (`w-[880px]`) | Bottom MiniPlayer Strip + Fullscreen Drag-to-expand Sheet |
| **Now Playing & Lirik**| **Split Two-Column Mode**: Cover & Waveform (Kiri) + Live Sync Lyrics (Kanan) | Vertical Stacking (Cover di atas, Lirik di bawah / Sheet) |
| **Mini Player** | **Picture-in-Picture (PiP) Window Widget** kompak mandiri (`420x140px`) | System Media Notification / Android Picture-in-Picture |
| **Settings** | **Bento Grid (2x2)**: Audio Quality, Graphic EQ, Cache & Storage, Themes | Vertical Section List & Sub-page Navigation |
| **Artist View** | **Cinematic Hero Widescreen** + 2 Kolom (Popular Kiri, Discography Kanan) | Hero Header Vertikal + Tabbed Layout |

---

## 2. Layout & Windows Chrome

```
+---------------------------------------------------------------------------------------------------+
| [=] RMusic (Wave Logo)                  [ Search music, artists, albums... ] [X] [Q]       [-] [[]] [X] |
+-----------------+---------------------------------------------------------------------------------+
|                 |                                                                                 |
| (•) Home        |                                                                                 |
| [Q] Search      |                             MAIN CONTENT CANVAS                                 |
| [♪] Playlist    |                     (Home / Search / Artist / Settings)                         |
| [≡] Library     |                                                                                 |
| [O] Album       |                                                                                 |
| [~] Log         |                                                                                 |
|                 |                                                                                 |
|                 |                                                                                 |
| [⚙] Settings    |               +---------------------------------------------------+             |
|                 |               |  [Cover] Title - Artist  | |<  ( > )  >|  [======] | [=] [x]  [Vol] |             |
+-----------------+---------------+---------------------------------------------------+-------------+
```

---

## 3. Detail Tampilan Berdasarkan 5 Referensi

### Referensi 1: Search & Explore (Desktop)
- **Top Omnibar**: Input pencarian berada di header atas dengan tombol clear `X` dan ikon submit search.
- **Recent Search Queries**: Barisan tag pill (`Recent: [Salan Sineten] [After Hours] [Synthwave] [Jazz]`).
- **2-Kolom Hasil Utama**:
  - **Kiri (Top Result Card)**: Kartu kontras gelap dengan avatar artis bulat besar, nama artis, label "Artist", dan tombol play bundar putih.
  - **Kanan (Top Songs)**: List 3-5 lagu teratas dengan thumbnail kotak, judul, nama artis, dan durasi (`02:05`).
- **Browse All / Popular Genres**: Bento grid kartu genre warna-warni glossy dengan sudut lengkung halus (`rounded-2xl`):
  - Pop (Pink `#ec4899`)
  - Rock (Merah `#ef4444`)
  - Hip Hop (Biru `#3b82f6`)
  - Music (Cyan `#06b6d4`)
  - Jazz (Kuning Amber `#f59e0b`)
  - Electronic (Ungu `#8b5cf6`)

---

### Referensi 2: Full Player & Synchronized Lyrics (Split View)
- Menggantikan tampilan player penuh di desktop menjadi format split dua panel:
  - **Panel Kiri (Artwork & Controls)**:
    - Background ambient glow lembut sesuai warna album cover.
    - Floating square cover art resolusi tinggi dengan rounded corners dan drop shadow.
    - Judul lagu & artis di bawah cover.
    - **Waveform Timeline Seekbar** dengan indikator jarum posisi waktu (`1:24 / 3:45`).
    - Kontrol tombol: Shuffle, Previous, Play/Pause, Next, Repeat.
    - Status audio: Hi-Res Lossless badge & volume slider.
  - **Panel Kanan (Live Synchronized Lyrics)**:
    - Teks lirik berukuran besar (`text-2xl`) dengan font modern bersih.
    - Baris belum/sudah dinyanyikan: semi-transparan (`opacity-40`).
    - Baris aktif: warna putih terang (`opacity-100 font-bold scale-[1.02]`).
    - Fitur klik pada baris lirik untuk langsung lompat ke waktu tersebut (seek-to-line).

---

### Referensi 3: Mini Player (PiP Window Mode)
- Mode jendela minimalis melayang untuk multitasking di PC:
  - Ukuran ringkas `w-[420px] h-[140px]`.
  - Header mini dengan logo RMusic, tombol minimize, dan close.
  - Layout horizontal:
    - Cover art kotak di sisi kiri.
    - Judul & artis di tengah beserta visualizer waveform interaktif + cap waktu `01:15 / 02:36`.
    - Tombol navigasi playback di sisi kanan: Previous, Play/Pause, Next.

---

### Referensi 4: Desktop Settings (Bento Grid 2x2)
- Sidebar navigasi pengaturan vertikal di sebelah kiri:
  - `General`, `Playback & Quality`, `Equalizer`, `Downloads & Storage`, `Appearance` (dengan titik glowing aktif).
- Canvas utama berisi 4 kartu bento modern:
  1. **Audio Quality**:
     - Toggle Hi-Res Lossless.
     - Pilihan Standard Streaming.
     - Dropdown Sample Rate (`Standard 44.1kHz`, `96kHz`, `192kHz`).
  2. **Graphic Equalizer**:
     - Presets: `Flat`, `Bass Boost`, `Acoustic`, `Renotive`, `Pure`.
     - 8-Band visualizer slider dengan vertical gradient bar (cyan ke purple) dan kurva interpolasi halus.
  3. **Playback & Cache**:
     - Status kapasitas cache (misal: `430 GB`) dengan progress visual.
     - Tombol aksi: `[Clear Cache]`, `[Limit Cache]`.
     - Sakelar Gapless Playback & Crossfade.
  4. **Theme & Appearance**:
     - Preview swatch kartu tema: `Dark Obsidian`, `Deep Space`, `System Default`.
     - Sakelar aksen warna dan blur intensitas tinggi.

---

### Referensi 5: Cinematic Artist Detail View
- **Hero Banner Widescreen**:
  - Tipografi nama artis berukuran raksasa (`text-5xl font-serif font-bold`).
  - Stat pendengar bulanan (`14,520,314 monthly listeners`).
  - Tombol aksi Play melingkar besar (`bg-white text-black`) dan tombol pill `[Follow]`.
  - Foto artist portrait memudar halus ke warna hitam obsidian di background.
- **Dua Kolom Konten**:
  - **Kolom Kiri (Popular Tracks)**: List nomor urut 1, 2, 3.. dengan playcount, durasi, dan animasi gelombang audio aktif saat lagu diputar.
  - **Kolom Kanan (Discography Grid)**: Grid cover album/single (`Album In Hase • 2024`, `Starlight • 2023`, dll).

---

## 4. Struktur Komponen Svelte Desktop

Pemisahan modular file komponen untuk menjaga kerapian kode:

1. `src/components/desktop/DesktopHeader.svelte`  
   Header jendela khusus desktop, omnibar pencarian, window controls.
2. `src/components/desktop/DesktopSidebar.svelte`  
   Sidebar navigasi kiri permanen dengan status aktif dan shortcut settings.
3. `src/components/desktop/DesktopPlayerDock.svelte`  
   Floating capsule dock di bagian tengah bawah.
4. `src/components/desktop/DesktopSplitLyrics.svelte`  
   Split view player cover + live karaoke lyrics.
5. `src/components/desktop/DesktopMiniPlayer.svelte`  
   Tampilan floating mini player (PiP).
6. `src/views/desktop/DesktopHomeView.svelte`  
   Tampilan dashboard beranda lebar.
7. `src/views/desktop/DesktopSearchView.svelte`  
   Explore & search dengan 2-kolom top result & bento genre tiles.
8. `src/views/desktop/DesktopArtistView.svelte`  
   Cinematic widescreen hero banner + popular songs + discography grid.
9. `src/views/desktop/DesktopSettingsView.svelte`  
   2x2 Bento box layout dengan graphic equalizer & cache manager.

---

## 5. Strategi Deteksi Platform (Desktop vs Mobile)

Di `src/App.svelte` atau state store:
```svelte
<script>
  import { isMobile } from './lib/platform';
</script>

{#if $isMobile}
  <!-- Arsitektur Mobile Android (BitChord UI) -->
  <MobileHeader />
  <main class="mobile-canvas">...</main>
  <MobileMiniPlayer />
  <MobileNav />
{:else}
  <!-- Arsitektur Desktop PC Widescreen -->
  <div class="desktop-layout flex h-screen w-screen overflow-hidden bg-[#0c0c0e] text-white">
    <DesktopSidebar />
    <div class="flex-1 flex flex-col min-w-0">
      <DesktopHeader />
      <main class="flex-1 overflow-y-auto px-8 pb-28">
        <!-- Desktop Views -->
      </main>
      <DesktopPlayerDock />
    </div>
  </div>
{/if}
```

Hal ini memastikan antarmuka desktop mendapatkan ruang lebar penuh, navigasi mouse yang nyaman, serta split player & bento settings tanpa mengganggu layout Android yang sudah optimal.
