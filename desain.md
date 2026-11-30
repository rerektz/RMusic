# Blueprint Desain & Arsitektur UI/UX Android RMusic 2.0 (Edisi Lengkap 10 Referensi)
**Target Framework:** Svelte 5 (Runes) + Tailwind CSS + Tauri v2 Android  
**Inspirasi Desain Acuan:** BitChord / RiMusic / Apple Music Android Flagship Design System  
**Dokumen Referensi Visual:** 10 Tangkapan Layar Lengkap Pengguna:
1. Home View (Quick Picks, Find Your Mood, Shelves)
2. Library View (Downloads, Local Music, Playlist Cards, Sign In)
3. Now Playing Screen (Full-bleed living canvas, active lyric teaser, integrated volume)
4. Queue & AutoPlay Screen (Drag handles, infinity AutoPlay, 5-button bottom dock)
5. Settings Screen (Grouped cards, search bar, audio quality toggles)
6. Settings Sub-Menu (Downloads, Playback, Appearance, Storage, Wear OS)
7. Search Screen (Search input, filter pills, song results, floating miniplayer)
8. Home Screen Top (Gradient Sign-in hero banner, Heartbreak Mood Card)
9. Onboarding Step 1 (Welcome display typography, name input pill)
10. Onboarding Step 2 (Connect YouTube account, Google OAuth pill, skip button)

---

## 1. Filosofi & Design Invariants (Prinsip Utama)

1. **Floating Island Architecture (Navigasi & MiniPlayer Melayang):**
   - **Floating Bottom Nav Bar:** Kapsul rounded-full gelap melayang di atas dasar layar (`bottom-3 left-4 right-4 z-40`) dengan efek glassmorphism (`bg-[#18181c]/85 backdrop-blur-2xl border border-white/[0.08] shadow-[0_12px_40px_rgba(0,0,0,0.7)]`).
   - **Floating MiniPlayer:** Kapsul rounded-2xl melayang tepat di atas Bottom Nav (`bottom-[76px] left-3 right-3 z-30 h-14 bg-[#1c1c22]/90 backdrop-blur-xl border border-white/10 shadow-xl`) dengan scrubber hairline dan kontrol Play/Next instan.
2. **One-Handed Ergonomics (Mudah Dijangkau 1 Tangan):**
   - Seluruh kontrol kritis ditempatkan di 45% area bawah layar. Target sentuh minimal **48x48 dp** agar tidak ada salah tekan.
3. **True Native Gesture (Bebas Lag & Anti-Macet):**
   - Menghapus aturan CSS `touch-action: pan-x` dan `overscroll-behavior: contain` yang sebelumnya mengunci scroll vertikal di Android WebView.
   - Gestur intuitif:
     - **Swipe down** pada Now Playing -> Menutup sheet ke MiniPlayer.
     - **Swipe up** pada Now Playing / Lyric teaser -> Membuka lirik karaoke layar penuh.
     - **Swipe kiri/kanan** pada MiniPlayer -> Next / Previous track instan dengan getaran taktil (*haptic feedback*).
4. **Ultra High-Definition Cover Art (Anti-Pecah):**
   - Semua thumbnail YouTube Music otomatis ditingkatkan ke master resolusi tinggi (`=w800-h800-l90-rj` atau `maxresdefault.jpg`) melalui helper global `getHighResCoverUrl`.
5. **Grouped Card & Glassmorphic Elevation:**
   - Menggunakan kartu rounded-2xl gelap (`bg-[#1c1c20] border border-white/5 divide-y divide-white/5`) ala iOS / OneUI modern.

---

## 2. Peta Arsitektur Navigasi & Shell (Floating Island Nav)

```
┌────────────────────────────────────────────────────────┐
│ [02:41] Android Status Bar (Transparent, Safe Area)   │
├────────────────────────────────────────────────────────┤
│ [Top Bar]: Brand Logo Wave / Avatar Akun / Search      │
├────────────────────────────────────────────────────────┤
│                                                        │
│                  DYNAMIC VIEW ROUTER                   │
│                                                        │
│  [Tab 1: Home]     [Tab 2: Explore]                    │
│  - Hero Banner     - Mood & Genre Cards                │
│  - Mood Card Big   - Charts & Radio                    │
│  - Quick Picks     - New Releases                      │
│                                                        │
│  [Tab 3: Library]  [Tab 4: Search]                     │
│  - Downloads       - Instant Search Bar                │
│  - Local Music     - Filter Chips (All, Songs, ...)    │
│  - Playlists (2x)  - Song Results with Duration        │
│                                                        │
├────────────────────────────────────────────────────────┤
│ [FLOATING MINI PLAYER]: Hairline Scrubber, Play, Next  │
├────────────────────────────────────────────────────────┤
│ [FLOATING ISLAND NAV]: [ Home ] [ Explore ] [ Library ] [ Search ] │
└────────────────────────────────────────────────────────┘
```

---

## 3. Spesifikasi Detail 10 Layar Berdasarkan Gambar Acuan

### 1. Home View: Bagian Atas (Hero Banner & Large Mood Card)
*(Acuan: Tangkapan Layar 8)*
* **Brand Header:**
  - Kiri: Ikon 3 gelombang audio khas RMusic / BitChord (`w-8 h-8 text-white`).
  - Kanan: Avatar Akun profil lingkaran (`w-9 h-9 rounded-full bg-white/10`).
* **YouTube Music Sign-in Banner:**
  - Banner gradasi ungu ke merah tua (`bg-gradient-to-r from-purple-900/90 via-fuchsia-900/80 to-rose-900/90 rounded-3xl p-5`).
  - Teks judul: `Sign in to YouTube Music` (font tebal 20px).
  - Tombol aksi: Kapsul putih solid dengan logo Google G: `G Sign in with Google`.
* **Top Picks for You - Kartu Mood Raksasa:**
  - Kartu rounded-3xl vertikal tinggi berwarna merah darah / crimson (`bg-gradient-to-b from-[#e11d48] to-[#9f1239] p-6 text-white relative`):
    - Ikon garis putus-putus berbentuk hati besar (`♡`).
    - Pojok kanan atas: Brand mark 3-wave mini.
    - Bawah: Label `Mood for You`, judul tebal **Heartbreak**, dan deskripsi *"Breakup anthems, one tear at a time."*

---

### 2. Home View: Bagian Bawah (Quick Picks, Mood Carousel, Shelves)
*(Acuan: Tangkapan Layar 1)*
* **Section "Quick picks":**
  - Daftar 4 lagu kompak vertikal dengan thumbnail rounded-xl, judul tebal, nama artis abu-abu, dan menu `⋮` di ujung kanan.
* **Section "Find Your Mood":**
  - Header dengan tautan `Show all` di kanan.
  - Kartu kotak rounded-2xl cerah:
    - **Energy:** Hijau neon dengan ikon petir tajam & garis gelombang.
    - **Relax:** Biru langit dengan ilustrasi Zen pebble stones bertumpuk.
* **Section Tematik (misal: "Rain + Feels 🌧️🎶"):**
  - Subjudul uppercase: `YOUR COZY COMPANION FOR THE RAINS`.
  - Carousel horizontal kartu lagu dengan cover HD berujung rounded-2xl dan teks yang tidak berdesakan.

---

### 3. Search View (Pencarian Instan & Filter Kategori)
*(Acuan: Tangkapan Layar 7)*
* **Top Search Bar:**
  - Kapsul abu-abu gelap dengan ikon kaca pembesar `🔍`, input teks dengan tombol hapus `✕`, dan avatar akun di kanan.
* **Horizontal Filter Chips:**
  - Baris chip horizontal: `All` (aktif), `Songs`, `Videos`, `Albums`, `Artists`.
* **Song Results List:**
  - Baris hasil lagu rapi: Cover art rounded-xl, Judul lagu tebal (truncate bersih), Nama artis, Durasi lagu di kanan (`3:05`), dan tombol menu `⋮`.
* **Floating MiniPlayer di atas Nav Bar:**
  - Terlihat melayang anggun di atas Search View tanpa menutupi navigasi utama.

---

### 4. Library View (Koleksi & Playlist)
*(Acuan: Tangkapan Layar 2)*
* **Header:**
  - Judul display besar `Library` (32px tebal).
  - Kanan atas: Tombol History (jam panah putar) & Profil Pengguna.
* **Grouped Action Card:**
  - `📥 Downloads` (chevron `>`)
  - `📁 Local Music` (chevron `>`)
* **Section "Playlists" (Kartu Kotak 2-Kolom):**
  - Grid 2 kolom kartu kotak rounded-2xl hitam (`bg-[#1c1c20]`):
    - `+ New playlist` (Tanda tambah besar di tengah).
    - `Import Spotify` (Logo Spotify putih di tengah).
* **Banner Hubungkan Akun Google:**
  - Teks ajakan ramah dengan tombol kapsul putih solid `Sign in` di tengah.

---

### 5. Now Playing View (Pemutar Layar Penuh Imersif)
*(Acuan: Tangkapan Layar 3)*
* **Top Grab Bar:** Kapsul abu-abu halus untuk gestur swipe-down dismiss.
* **Full-Bleed Ambient Living Mesh:**
  - Cover art lagu memancar lembut di separuh atas dan menyatu dengan gradasi blur gelap ke separuh bawah layar.
* **Metadata Lagu:**
  - Judul lagu besar rata kiri + tombol lingkaran `...` di kanan.
  - Nama artis & kolaborator di bawah judul.
* **Inline Real-Time Lyric Teaser:**
  - Baris lirik aktif yang sedang berputar: `🎵 The hook is on the way >` (dapat diketuk untuk membuka lirik penuh).
* **Scrubber Durasi:**
  - Garis progress putih bersih dengan dot bulat, waktu berjalan `0:04` di kiri, sisa waktu `-3:40` di kanan.
* **Kontrol Putar Utama:**
  - Tombol Previous, tombol Play/Pause pil besar (`h-16 w-20 rounded-3xl bg-white text-black`), tombol Next.
* **Slider Volume Terintegrasi:**
  - Slider volume tipis dengan ikon speaker senyap dan kencang.
* **Bottom Toolset:**
  - Ikon `💬 Lirik` | `📺 Cast / Perangkat` | `☰ Antrean`.
  - Label status keluaran: *"This phone"*.

---

### 6. Queue & AutoPlay View (Antrean Lagu)
*(Acuan: Tangkapan Layar 4)*
* **Header:** Grab handle + mini cover & judul + tombol `...` + judul tebal `Queue`.
* **Section "Now playing":**
  - Lagu yang sedang berputar dengan animasi equalizer gelombang mini hijau/putih dan tombol `x` hapus di kanan.
* **Section "AutoPlay":**
  - Ikon tak terhingga `∞ AutoPlay` dengan keterangan: *"Similar music, selected to play next"*.
* **Daftar Antrean Berikutnya:**
  - Gagang geser urutan (`=`) di sebelah kiri untuk reorder lagu.
  - Cover art kotak rounded-xl + Judul + Artis + tombol `x`.
* **Bottom Floating Dock Mode Switcher (5 Tombol):**
  - Bilah kapsul di bawah dengan 5 tombol fungsi lengkap:
    1. `💬` (Lirik)
    2. `🔀` (Shuffle)
    3. `🔁` (Repeat)
    4. `∞` (AutoPlay Aktif - Highlighted)
    5. `☰` (Queue Aktif - Highlighted)

---

### 7. Settings View: Halaman Utama
*(Acuan: Tangkapan Layar 5)*
* **Header:** Tombol kembali lingkaran `<` di kiri atas + Judul besar `Settings`.
* **Search Settings Input:** Kapsul pencarian `🔍 Search settings`.
* **Grouped Card 1 (Akun & Kolaborasi):**
  - `👤 Account & integrations` (Status: *Not signed in*, chevron `>`).
  - `👥 Listen together` (*Share a code and play the same music, in time*, chevron `>`).
* **Grouped Card 2 (Kualitas Audio - "AUDIO QUALITY"):**
  - `🔌 Sources` (*Where audio comes from...*, chevron `>`).
  - `Direct Source Stream` (Toggle switch).
  - `📶 On Wi-Fi` (Badge `IN USE`, teks nilai `Lossless >`).
  - `📶 On mobile data` (Teks nilai `Lossless >`).
  - `Dolby Atmos / DSP Equalizer` (Toggle switch hijau menyala).

---

### 8. Settings View: Sub-Kategori Menu Lengkap
*(Acuan: Tangkapan Layar 6)*
* **Daftar Menu Pengaturan Mendalam (Grouped Card):**
  - `⬇ Downloads` (Kualitas download, lokasi penyimpanan)
  - `▶ Playback` (Crossfade, gapless, normalisasi audio)
  - `📹 Content Preferences` (Wilayah musik, filter eksplisit)
  - `🖌 Appearance` (Tema OLED, warna aksen dinamis)
  - `⏱ Performance` (Cache LRU, akselerasi GPU)
  - `🏠 Local Music` (Folder pemindaian file audio)
  - `💾 Storage` (Pembersihan cache, riwayat)
  - `📦 Your data` (Backup & restore playlist)
  - `💬 Miscellaneous` (Info versi, lisensi)
  - `🌐 Language` (Pilihan bahasa aplikasi)
* **Bottom Card Terpisah:**
  - `⌚ BitChord for Wear OS` (Status: *No watch >*).

---

### 9. Onboarding: Step 1 (Personalisasi Nama Pengguna)
*(Acuan: Tangkapan Layar 9)*
* **Latar Belakang:** Gradasi vertikal mewah (violet gelap ke magenta/rose).
* **Brand Mark:** Ikon 3 gelombang audio di kiri atas.
* **Display Headline:**
  - **Millions of songs, stream on BitChord** (tipografi display grotesque tebal 36px).
* **Formulir Sederhana:**
  - Label: `What should we call you?`
  - Input field: Kapsul rounded-full besar `Your name`.
  - Teks panduan: `Friends see this when you Listen Together. You can change it later in Settings.`
  - Tombol: Kapsul besar rounded-full `Next`.

---

### 10. Onboarding: Step 2 (Koneksi Akun YouTube / Google)
*(Acuan: Tangkapan Layar 10)*
* **Latar Belakang:** Gradasi hangat (amber/oranye ke indigo/ungu gelap).
* **Header:** Tombol kembali lingkaran `<` di kiri atas.
* **Display Headline:**
  - **Connect your YouTube account** (tebal 36px).
  - Subjudul: `Bring your library, playlists and mixes with you, and start a Listen Together party with friends.`
* **Tombol Aksi Bawah:**
  - Tombol Utama: Kapsul putih solid dengan logo Google: `G Sign in with Google`.
  - Tombol Sekunder: Kapsul transparan elegan: `Skip sign in`.

---

## 4. Rencana Kerja Implementasi Komponen Svelte 5

| Komponen Proyek | Peran dalam Perombakan |
|---|---|
| `src/components/MobileNav.svelte` | Diubah menjadi Floating Island Nav Bar 4-tab (`Home`, `Explore`, `Library`, `Search`) dengan glassmorphism melayang. |
| `src/components/MobileMiniPlayer.svelte` | Floating pill di atas bottom nav, hairline scrubber, gesture swipe horizontal untuk skip. |
| `src/views/HomeView.svelte` | Dirombak total: Top 3-wave brand mark, Hero Sign-in banner, Big Mood card, 4-row Quick picks, dan Mood grid. |
| `src/views/LibraryView.svelte` | Dirombak total: Grouped card Downloads/Local Music, 2-kolom New Playlist & Spotify Import, Google sign-in. |
| `src/components/MobileNowPlayingSheet.svelte` | Dirombak total: Full-bleed living canvas, inline real-time lyric teaser, volume slider, dan bottom dock. |
| `src/components/QueueView.svelte` | Antrean drag-handle, AutoPlay `∞` section, dan 5-button mode switcher dock. |
| `src/views/SearchView.svelte` | Input bar kapsul, horizontal filter chips, daftar hasil lagu dengan durasi, dan floating miniplayer integration. |
| `src/components/SettingsModal.svelte` | Layar pengaturan full page dengan grouped card style, live search bar, dan navigasi sub-menu bertingkat. |
| `src/components/OnboardingModal.svelte` | Komponen baru untuk alur onboarding 2 langkah (Name + Connect YouTube) dengan gradasi layar penuh. |
| `src/utils/audioInfo.ts` | Filter global `getHighResCoverUrl` untuk upgrade otomatis seluruh thumbnail YouTube Music ke 800x800. |

---

## 5. Kriteria Sukses (Definition of Done)
1. Seluruh 10 layar pada aplikasi Android identik secara visual, proporsi, dan interaksi dengan 10 gambar acuan pengguna.
2. Tidak ada lag sentuh atau macet saat scroll di halaman beranda maupun antrean (120 FPS native gesture).
3. Cover art tampil tajam di layar ponsel resolusi tinggi tanpa pikselasi.
4. Kompilasi frontend dan Android APK berhasil 100% dengan 0 error dan 0 warning.
