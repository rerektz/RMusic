# RMusic — Rencana Implementasi Fondasi Pemutar Musik

Tanggal: 8 Desember 2026. Status: rencana, belum diimplementasikan.
Metode desain: antislop DURING, pilihan pengguna.

## 1. Sasaran dan batas bukti

RMusic harus memutar rekaman yang dipilih, mulai dalam waktu terukur, bertahan terhadap gangguan jaringan, menjaga antrean, dan menjelaskan kegagalan tanpa berpindah lagu diam-diam.

Dokumen ini berdasarkan inspeksi terarah player, extractor, downloader, storage, kontrak data, komponen player, direktori engine, dan integrasi Android. Ini bukan hasil audit visual langsung atau pengujian perangkat. Angka performa di bawah adalah target awal untuk divalidasi, bukan hasil pengukuran.

Koreksi terhadap laporan sebelumnya:
- `is_finished()` menandai download selesai, bukan bukti decoder selesai memutar.
- `is_failed()` tidak boleh dijadikan akhir lagu normal.
- Enam download paralel tidak menjamin buffer selalu cukup.
- Cache URL tidak membuat lagu benar-benar baru start 0 ms; koneksi CDN, pengambilan header, dan decode masih diperlukan.
- Lulus unit test lama tidak membuktikan skenario jaringan, lifecycle, dan race condition telah tercakup.

## 2. Fondasi yang sudah tersedia

- Rust core dengan rodio, progressive reader, cache, downloader, dan DSP.
- Extractor YouTube dengan beberapa jalur client/fallback, serta import metadata Spotify.
- Penyimpanan library dengan temporary file dan backup; jangan menggantinya tanpa kebutuhan.
- UI desktop/mobile, queue, lyrics, download, dan pengaturan audio.
- Android sudah memiliki foreground service, MediaSession, audio focus, wake lock, serta headphone-unplug handling. Yang perlu diperiksa adalah ownership dan keandalan integrasinya, bukan menambah fitur yang sama.
- Test Rust dan frontend tersedia. Hasil 38/25 pada percakapan sebelumnya merupakan baseline historis, bukan verifikasi ulang dokumen ini.

## 3. Prioritas temuan

| ID | Prioritas | Bukti / status | Dampak |
|---|---|---|---|
| C01 | P0 | QueryStatus menggunakan `is_finished() || is_failed()` | Error dapat memicu auto-next |
| C02 | P0 | Tail downloader mengabaikan hasil join lalu memanggil mark_finished | Download gagal dapat diberi status selesai |
| C03 | P0 | App.svelte memakai isNearEnd selain is_ended | Pause dekat akhir atau durasi perkiraan bisa memicu next |
| C04 | P0 | Reader timeout 15 detik, request 20 detik dengan retry | Decoder bisa mati sebelum retry selesai |
| C05 | P0 | fetch_range_chunk_with_len menerima body nonkosong tanpa validasi range lengkap | EOF prematur atau data salah diteruskan |
| C06 | P1 | Tiap task dapat force-refresh URL sendiri | Refresh serentak, latensi dan beban tambahan |
| C07 | P1 | Task dibuat untuk semua tail; semaphore hanya membatasi yang aktif | Pembatalan dan penggunaan resource perlu dibatasi |
| C08 | P1 | Disk URL cache beralamat berdasarkan video ID | Perlu verifikasi kesesuaian quality/account/format dan invalidasi |
| C09 | P1 | Service Android membaca MainActivity.instance | Risiko lifecycle; perlu reproduksi saat Activity hilang |
| C10 | P1 | Props player terutama boolean playing/buffering | Tidak cukup membedakan resolving, recovery, dan error |
| C11 | P1 | Downloader membersihkan .part saat startup | Download terputus belum dapat diasumsikan bisa resume |
| C12 | P1 | Jalur crossfade frontend memanggil handleNext berdasar waktu | Perlu verifikasi transisi ganda dan perilaku ketika next belum siap |

P0 = ketepatan playback dan integritas data. P1 = reliability, sumber, UX utama. P2 = penyempurnaan setelah fondasi lulus.

## 4. Kontrak playback yang dituju

### State dan event

Gunakan satu snapshot otoritatif dari core, bukan kombinasi boolean yang bisa saling bertentangan:

`Idle → Resolving → Buffering → Playing ↔ Paused`

Cabang: `Seeking`, `Recovering`, `Ended`, `Error`, `Stopped`.

Snapshot minimal: playback_id/generation, track_id, state, position, duration opsional, dan error terstruktur jika ada. Tambahkan buffered position hanya jika dapat dihitung dengan benar. Pertahankan kompatibilitas field lama sementara seluruh caller dimigrasikan.

Aturan:
1. Download selesai, decoder EOF, output drained, cancellation, dan failure adalah kejadian berbeda.
2. Ended hanya terbit sekali per playback_id setelah akhir audio yang valid dan output selesai.
3. Durasi metadata hanya untuk tampilan/prefetch; tidak boleh menjadi bukti tunggal EOF.
4. Error tidak otomatis menggeser queue. Setelah recovery terbatas gagal, tampilkan Retry dan Next.
5. Event dari generation lama tidak dapat mengganti track, posisi, atau queue aktif.
6. Pause dan stop saat resolving/recovery tetap dihormati saat pekerjaan async selesai.
7. Crossfade adalah transisi terencana tersendiri, bukan EOF palsu.

Lokasi utama: player.rs, lib.rs, src/types.ts, src-tauri/src/lib.rs, App.svelte, serta caller native/remote. Cari semua producer dan consumer sebelum mengubah kontrak.

## 5. Paket implementasi

### A. Diagnosis dan reproduksi — P0

Implementasi:
- Tambahkan log lokal terbatas berdasarkan playback_id: request, resolve, first byte, decoder ready, playback start, stall, refresh, retry, error, dan end reason.
- Ukur start audio dari core sejauh API memungkinkan; labeli decoder-ready sebagai proxy jika belum mengukur output perangkat.
- Jangan log signed URL, cookie, token, atau kredensial. Sediakan ekspor log yang sudah disanitasi.
- Buat server HTTP fixture lokal dengan respons delay, 403, 429, truncated body, range salah, timeout, dan disconnect.
- Tambahkan fixture audio kecil deterministik untuk EOF, seek, dan decode failure.

Lulus: setiap kegagalan fixture dapat direproduksi; log menjelaskan fase yang gagal dan tidak membocorkan rahasia.

### B. EOF, state, dan race condition — P0

Implementasi:
- Ganti flag clean-end semu dengan status akhir reader/decoder/output yang terpisah.
- Periksa kemampuan rodio/Symphonia untuk melaporkan decoder error. Jika adapter rodio menelan error, instrumentasikan boundary yang relevan atau gunakan decoding Symphonia langsung pada boundary itu; jangan menyimpulkan keberhasilan dari sink kosong.
- Hilangkan auto-next berbasis isNearEnd. Gunakan event akhir idempoten.
- Tangani join error dan larang mark_finished bila chunk tidak lengkap atau gagal.
- Pertahankan posisi terakhir yang valid pada error; jangan reset menjadi 0 hanya karena sink kosong.
- Tambahkan regression test untuk pause dekat akhir, metadata durasi salah, event stale, stop saat resolve, dan dua event end identik.

Lulus: tidak ada next akibat timeout/error/pause; akhir normal maju tepat sekali; repeat-one tetap benar.

### C. Streaming, retry, dan recovery — P0/P1

Implementasi:
- Validasi status, Content-Range, offset, panjang aktual, dan total objek bila tersedia. Respons 200 untuk request range ditangani sebagai full-body secara eksplisit atau ditolak; jangan dianggap potongan yang benar.
- Bedakan retryable timeout/5xx, rate-limit, expired URL, unavailable, cancellation, dan decode corruption.
- Selaraskan budget retry dengan reader. Tentukan perilaku ketika buffer habis: recovery terkendali dan reopen pada posisi terakhir, bukan berharap decoder yang sudah EOF hidup kembali.
- Single-flight refresh per identitas stream. Task lain menunggu hasil yang sama.
- URL baru hanya boleh menyambung byte lama jika representasinya terbukti sama: track, itag/codec, ukuran dan validator bila tersedia. Jika berubah, buka stream baru dan seek; jangan mencampur byte.
- Scheduler dengan worker terbatas dan prioritas chunk terdekat posisi baca. Batalkan request generasi lama saat stop/next/seek.
- Playback aktif mendapat prioritas bandwidth di atas next-track prefetch dan offline download.
- Periksa startup header/container dan fallback terukur saat header awal tidak cukup; hindari default unduh seluruh lagu untuk semua kasus.
- Batasi recovery awal, misalnya satu refresh URL dan satu reopen per insiden; kalibrasikan dari fixture. Reset budget setelah periode playback stabil, bukan loop tanpa batas.

Lulus: gangguan sementara pulih pada track sama; posisi pemulihan mendekati posisi terakhir dengan toleransi awal ±1 detik untuk format yang mendukung seek; failure final tampil jelas; tidak ada task lama menulis ke sesi baru.

### D. Sumber dan ketepatan rekaman — P1

Implementasi:
- Pertahankan extractor yang ada; pisahkan keputusan resolve, pemilihan format, dan diagnosis provider tanpa membangun framework plugin spekulatif.
- Tetapkan klasifikasi unavailable: private/deleted, regional, authentication, throttling, network, dan unsupported format sesuai bukti respons.
- Jangan fallback diam-diam ke video berbeda saat ID pilihan user gagal.
- Import Spotify diperlakukan sebagai pencocokan metadata, bukan sumber audio Spotify. Gunakan judul, artis, durasi, versi live/remix/cover, dan confidence. Kandidat ambigu perlu dikonfirmasi.
- Tampilkan kualitas aktual codec/bitrate bila diketahui, berbeda dari preferensi kualitas. Jangan mengklaim lossless dari sumber lossy.
- Audit key/invalidation cache untuk quality, format, session, expiry, dan kegagalan CDN. Logout tidak boleh menyisakan cache sensitif yang bisa digunakan akun lain.
- Pisahkan cache metadata/URL dari cache audio; tulis atomik dan bersihkan entri kedaluwarsa.
- Tambahkan pemeriksaan provider manual yang terdokumentasi; unit fixture tetap harus bisa berjalan tanpa jaringan/provider aktif.

Lulus: kumpulan acuan import dan resolve tidak mengganti versi rekaman diam-diam; unavailable berbeda dari gangguan jaringan; penggantian quality tidak memakai cache yang salah.

### E. Queue, repeat, shuffle, dan transisi — P1

Implementasi:
- Pilih satu pemilik queue; untuk background/native yang andal, targetkan core sebagai pemilik transisi playback. Migrasikan controller frontend bertahap, bukan membuat dua sumber kebenaran.
- Entry queue memakai ID occurrence terpisah dari track ID agar lagu duplikat tetap valid.
- Definisikan play-next, add-to-end, remove-current, reorder, repeat-one/all/off, previous, dan shuffle dengan kontrak tetap.
- Simpan urutan asli dan shuffle aktual; restore tidak mengacak ulang tanpa permintaan.
- Pisahkan rekomendasi otomatis dari queue yang sengaja dibuat user.
- Prefetch mengikuti queue generation; membatalkan kandidat lama setelah reorder.
- Selesaikan transisi dasar dahulu. Gapless dan crossfade diuji terpisah; ketika next belum siap, jangan memotong lagu aktif lebih awal.

Lulus: test tabel seluruh operasi queue; next dari UI/notification/headset menghasilkan satu transisi; gapless tidak diklaim sebelum pengukuran output.

### F. Android dan desktop lifecycle — P1

Implementasi:
- Telusuri ownership MediaSession, audio focus, wake lock, receiver, dan callback yang saat ini berada di MainActivity.
- Pindahkan state/control yang harus bertahan dari Activity ke service/bridge native yang sesuai; jangan menggandakan objek session.
- Pastikan perintah notification/headset bekerja tanpa frontend aktif; metadata, posisi, dan tombol mengikuti snapshot core.
- Uji transient focus loss, duck, permanent loss, headphone unplug, Bluetooth connect/disconnect, layar mati, Activity recreation, dan process death.
- Pemulihan setelah process death memuat queue/posisi terakhir; jangan autoplay mengejutkan tanpa intent pengguna atau kebijakan yang jelas.
- Desktop: ganti output device, perangkat hilang, suspend/resume, dan tray controls. Tampilkan output unavailable jika reopen gagal.

Lulus: sesi background minimal 60 menit pada perangkat fisik; satu aksi headset menghasilkan satu aksi playback; tidak ada wake lock tertahan setelah stop. Force-stop OS bukan skenario yang dijanjikan tetap memutar.

### G. Audio DSP dan seek — P1/P2

Implementasi:
- Audit urutan decode, gain, EQ, normalisasi, fade, dan output; pertahankan test finite/bounded yang ada.
- Normalisasi diuji terhadap pumping, clipping, dan lonjakan saat seek/track berubah, bukan hanya batas angka.
- Seek memakai target pending dan hasil posisi aktual. Coalesce drag agar tidak mengirim puluhan reopen.
- Reset state DSP yang perlu direset pada discontinuity; pastikan fade tidak membuat retry kembali senyap.
- Ukur crossfade/gapless dengan fixture audio dan rekaman output/loopback bila tersedia.

Lulus: tidak ada NaN/clipping tak terkendali, volume jump saat recovery, atau seek menghidupkan kembali track lama. Label kemampuan audio mengikuti hasil ukur.

### H. Offline, cache, dan library — P1

Implementasi:
- Bedakan temporary streaming cache dan unduhan eksplisit; cache eviction tidak boleh menghapus unduhan pengguna.
- File .part baru dipromosikan setelah validasi ukuran dan kemampuan baca; kegagalan tulis/disk penuh tidak menjadi sukses.
- Resume download memakai offset dan identitas representasi. Jika tidak cocok setelah refresh, restart dengan penjelasan; jangan menyambung data berbeda.
- Pemulihan startup memeriksa manifest/file, bukan menghapus semua partial bila resume sudah didukung.
- Pertahankan pola backup storage; tambahkan schema version/migration hanya untuk perubahan data yang diperlukan. Uji pemulihan main corrupt dan backup valid.
- Pastikan library offline tetap dapat dicari dan diputar tanpa resolve jaringan.
- Restore queue dan posisi terakhir tanpa menghidupkan audio otomatis.

Lulus: offline cold-start bisa memainkan unduhan valid; interrupted download tidak tampil selesai; migrasi tidak menghilangkan playlist/history.

### I. UI/UX utama — P1

Prinsip DURING: hierarki visual jelas, kontrol nyata, status dapat dibaca, fokus keyboard terlihat, kontras diuji, dan semua state dirancang bersamaan dengan state normal. Pertahankan bahasa visual proyek; audit screenshot sebelum memutuskan perubahan warna/layout.

Player:
- Play/pause, previous/next, judul/artis, seek, dan queue adalah kontrol primer.
- Status berbeda: “Menyiapkan sumber”, “Menunggu audio”, “Menyambungkan ulang”, “Dijeda”, dan kegagalan dengan Retry/Next.
- Spinner tidak berjalan tanpa batas tanpa penjelasan. Track tidak menghilang ketika recovery.
- Retry tidak menambah entry queue baru; Next selalu tindakan eksplisit kecuali natural end.
- Durasi belum diketahui ditampilkan sebagai belum diketahui, bukan angka palsu. Seek dinonaktifkan bila belum dapat dilakukan.
- Buffer bar hanya ditampilkan jika metrik dapat dipercaya; byte ratio bukan selalu rasio waktu pada VBR.

Library/search/queue:
- Loading, empty, offline, partial-results, dan error punya tampilan berbeda.
- Hasil pencarian menampilkan informasi pembeda rekaman dan status unavailable/downloaded.
- Queue memperjelas lagu aktif, berikutnya, dan rekomendasi; tersedia alternatif tombol untuk reorder yang tidak bergantung drag.
- Offline/download diberi status yang konsisten di TrackRow, library, dan now-playing.

Responsif dan aksesibilitas:
- Uji layar mobile kecil, safe area, keyboard terbuka, desktop sempit, zoom 200%, teks panjang, dan text scaling.
- Target sentuh sekitar 44–48 px untuk kontrol utama; label aksesibel untuk ikon, slider keyboard, focus trap dan return focus pada dialog.
- Kontras teks normal minimal 4.5:1; informasi tidak bergantung warna saja; reduced motion dihormati.
- Hindari menyiarkan perubahan waktu playback setiap detik ke screen reader; announce perubahan state penting saja.
- Persist bahasa UI yang konsisten. Fitur sosial, statistik, dan dekorasi tidak mendesak kontrol playback keluar area utama.

Lulus: pengguna dapat menemukan lagu, memutar, seek, mengatur queue, retry, dan memainkan unduhan dengan keyboard maupun sentuhan. Audit screenshot serta pembaca layar wajib sebelum menyebut UX tervalidasi.

### J. Kinerja dan struktur kode — P2 setelah P0

Implementasi:
- Ukur CPU/RAM/network dan render ketika playback aktif, layar mati, daftar besar, serta cepat berganti lagu.
- Hindari seluruh UI rerender pada tiap tick posisi. Pisahkan state posisi dari library bila profiling membuktikan perlu.
- Pecah controller playback dari App.svelte saat migrasi state; hindari refactor komponen lain yang tidak diperlukan.
- Batasi retensi log, buffer audio, prefetch, dan cache. Memory budget ditentukan dari perangkat acuan, bukan angka asumsi.
- Uji daftar library besar; virtualisasi hanya jika bottleneck terbukti.

Lulus: tidak ada pertumbuhan resource terus-menerus setelah 100 pergantian track; background download tidak mengorbankan playback aktif.

## 6. Urutan, dependensi, dan estimasi

Estimasi awal untuk satu engineer fokus, termasuk test dan review; dikalibrasi setelah reproduksi. Hari kerja bukan janji tanggal rilis.

| Tahap | Paket | Estimasi | Syarat keluar |
|---|---|---|---|
| 0 | A: baseline dan fixture | 2–3 hari | Gejala utama dapat direproduksi |
| 1 | B + validasi inti C | 4–7 hari | EOF benar, error tidak skip, tidak macet diam-diam |
| 2 | Recovery/scheduler C + D | 5–8 hari | Pulih di track sama; sumber dan cache konsisten |
| 3 | E + G dasar + H | 5–8 hari | Queue/offline/seek deterministik |
| 4 | F + I | 5–8 hari | Background dan UI sesuai kontrak core |
| 5 | J + soak/regresi/release | 3–5 hari | Seluruh gate rilis lulus |

### Progres status (diperbarui 9 Desember 2026)

| Tahap | Status | Bukti |
|---|---|---|
| 1 (P0 B+C) | Lulus | `is_ended` hanya `PlayerPhase::Ended`; error disalurkan via `player_state` + `last_error`; `mark_failed` pada failure; test 39/39 |
| 2 (Paket C) | Lulus | C05 validasi body/Content-Range; C06 single-flight refresh; recovery track sama + seek posisi; C07 scheduler prioritas chunk; cargo 40/40, svelte 0/0, vitest 25/25 |
| 3 (Paket E inti) | Lulus | Modul `PlayQueue` murni (occurrence ID, repeat one/all/off, prev wrap, shuffle deterministik + restore, remove-current, reorder); transisi natural-end/repeat/all/path via `queue_next`/`queue_prev` di core + Tauri `queue_next`/`queue_prev`/`queue_mark_current`/`set_queue_repeat`; frontend `handleTrackEnded`/`handleNext`/`handlePrev` minta keputusan dari core saat shuffle off; cargo 51/51, svelte 0/0, vitest 25/25 |
| 3 (Paket G dasar) | Lulus | Reset DSP terbukti oleh test `dsp_seek_resets_smoothing_state` (biquad, crossfeed LP, `loudness_env`→0.04, `current_gain`→1.0, `peak_env`→0, fade-in de-click 30ms re-arm); track change sudah fresh `DspFilterSource::new` per track |
| 3 (Paket H) | Lulus | Resume download: `.part` tidak dihapus di startup (sweep hanya >48h) dan tidak dihapus saat error; `process_download` resume offset via append. Eviction `max_cache_mb` kini ditegakkan di startup `StreamPlayer::new` melalui `prune_dir_lru` pada kedua cache dir (appdata `stream_cache` + temp `rmusic_stream_cache`); folder download/offline user tidak tersentuh. Restore posisi/queue tanpa autoplay sudah ada di frontend (App.svelte) — tidak ada kerja tambahan |

Total kisaran 24–39 hari kerja. Migrasi ownership Android atau keterbatasan observabilitas decoder dapat memperluas estimasi. Tidak menambah provider audio baru dalam baseline ini.

Urutan dependensi: fixture → state/EOF → recovery → queue/native/UI → profiling dan rilis. Pekerjaan visual boleh dirancang lebih awal tetapi implementasi status menunggu kontrak core stabil.

## 7. Matriks pengujian dan target awal

| Kelompok | Skenario wajib |
|---|---|
| Playback | EOF normal, early decode error, durasi salah, pause dekat akhir, repeat, duplicate end |
| Race | Play A→B cepat, stop saat resolve, seek saat retry, stale response, next dari dua kontrol |
| HTTP | 200 vs 206, range salah, body pendek, 403, 429, 5xx, timeout, disconnect, representasi berubah |
| Queue | Duplikat lagu, shuffle restore, reorder saat prefetch, remove current, repeat-all akhir queue |
| Offline | Airplane mode, corrupt file, disk penuh, interrupted download, metadata/file tidak cocok |
| Android | Screen off, focus loss, headset, Bluetooth, Activity recreate, process death, battery saver |
| Desktop | Device removed, output switch, suspend/resume, tray action |
| UI | Keyboard, screen reader, zoom, teks panjang, error/retry, offline, layar kecil |

Target kandidat, ukur pada perangkat dan profil jaringan yang dicatat:
- Unexpected auto-next: 0 pada suite deterministik dan sesi uji 100 transisi.
- Error final selalu menghasilkan state yang terlihat; tidak ada loading tanpa batas setelah budget habis.
- Local downloaded play-to-output p95 ≤500 ms; warm network start p95 ≤1.5 s; cold network start p95 ≤4 s pada profil acuan yang disepakati. Ukur minimal 30 sampel per kategori; laporkan kegagalan terpisah agar tidak hilang dari statistik.
- UI merespons intent dalam 100 ms meskipun source masih resolve.
- Uji jaringan 256 kbps/1 Mbps/10 Mbps, RTT tinggi, disconnect 5–15 detik; jangan menjanjikan tanpa buffering bila bandwidth di bawah bitrate.
- Playback 60 menit screen-off dan soak 2 jam untuk release candidate.

## 8. Gate rilis dan pekerjaan pertama

Gate:
1. Regression fixture baru lulus bersama seluruh test lama; jumlah test harus bertambah sesuai skenario, bukan mempertahankan angka 38/25 sebagai sasaran.
2. Svelte-check tidak memiliki error/warning baru; build Rust dan Android sukses.
3. Uji perangkat Windows dan Android fisik dengan log serta hasil yang disimpan.
4. Tidak ada P0 terbuka. P1 yang ditunda harus jelas dampak dan cara pemulihannya.
5. Bump versionCode setelah kandidat siap. Urutan release: npm run build → cargo build --release → salin EXE → tauri android build --apk --target aarch64 → salin APK.
6. Verifikasi hash artefak hasil copy, metadata versi APK, dan update HANDOFF.md dengan hasil aktual serta batas yang belum diuji.

Batch pertama yang disarankan:
- Fixture failed chunk dan pause near-end.
- Pisahkan failed/download-complete dari ended.
- Hapus near-end heuristic sebagai pemicu next.
- Tangani join failure dan validasi chunk.
- Tampilkan error dengan Retry/Next dan posisi terakhir.
- Uji kasus yang tadinya gagal sebelum membuat release baru.

## 9. Hal yang sengaja tidak masuk prioritas

Animasi baru, gamifikasi, visualizer, fitur AI, perluasan sosial, rewrite framework, dan framework multi-provider generik. Perbaikan fitur yang sudah ada tetap masuk bila mengganggu playback, lifecycle, atau penggunaan utama.

Pertanyaan terbuka: perangkat Android acuan, versi OS minimum yang benar-benar didukung, bitrate/format yang paling sering dipilih, toleransi start yang diharapkan, dan contoh track gagal. Pertanyaan ini membantu kalibrasi; tidak menghalangi tahap reproduksi dan koreksi P0.
