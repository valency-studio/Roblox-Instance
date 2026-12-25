<div align="center">

<img src="ui/icon.png" alt="Roblox Multi Instance" width="96" />

# Roblox Multi Instance

**Buka beberapa jendela Roblox sekaligus — di satu komputer.**

Aplikasi desktop Windows yang mengurus mekanisme singleton Roblox Player.
Gratis, tanpa akun, tanpa telemetri — dan tidak ada file game yang diubah.

[![Versi](https://img.shields.io/github/v/release/valency-studio/Roblox-Instance?style=for-the-badge&label=versi)](https://github.com/valency-studio/Roblox-Instance/releases/latest)
[![Unduhan](https://img.shields.io/github/downloads/valency-studio/Roblox-Instance/total?style=for-the-badge&label=unduhan)](https://github.com/valency-studio/Roblox-Instance/releases)
[![Lisensi MIT](https://img.shields.io/badge/lisensi-MIT-blue?style=for-the-badge)](LICENSE)
[![Windows](https://img.shields.io/badge/platform-Windows%2010%2F11-0078D6?style=for-the-badge&logo=windows11&logoColor=white)](#unduh--instal)

[⬇️ **Unduh untuk Windows**](https://github.com/valency-studio/Roblox-Instance/releases/latest) ·
[🌐 Situs Web](https://valency-studio.github.io/Roblox-Instance/) ·
[💬 Discord](https://discord.gg/Sd7HgWJMvk) ·
[☕ Dukung di Trakteer](https://trakteer.id/valencystudio/tip)

| CI & Keamanan | Status |
|---|---|
| Rilis otomatis | [![Release](https://img.shields.io/github/actions/workflow/status/valency-studio/Roblox-Instance/release.yml?style=flat-square&label=release)](https://github.com/valency-studio/Roblox-Instance/actions/workflows/release.yml) |
| Analisis keamanan | [![CodeQL](https://img.shields.io/github/actions/workflow/status/valency-studio/Roblox-Instance/codeql.yml?style=flat-square&label=codeql)](https://github.com/valency-studio/Roblox-Instance/actions/workflows/codeql.yml) |
| Bintang GitHub | ![Stars](https://img.shields.io/github/stars/valency-studio/Roblox-Instance?style=flat-square) |

<img src="screenshots/screenshot-dark.png" alt="Roblox Multi Instance — tema gelap" width="720" />
<img src="screenshots/screenshot-light.png" alt="Roblox Multi Instance — tema terang" width="720" />

</div>

## Fitur

- ✅ **Dua metode multi-instance** — Default (mutex, tanpa admin) atau Handle64 (handle closer Sysinternals, butuh admin)
- ✅ **Update dalam aplikasi** — auto-check saat dibuka, popup changelog, instalasi single-exe tanpa dialog, tanpa buka browser
- ✅ **Tema gelap/terang** + warna aksen kustom, jendela frameless
- ✅ **Dua bahasa** — Indonesia (bawaan) & Inggris
- ✅ **Anti AFK** — kirim tekanan tombol/aksi mouse berkala ke semua jendela Roblox (tombol, jumlah tekan, dan interval bisa diatur) supaya tidak di-kick karena AFK; punya tab sendiri dan tooltip hitung mundur 10 detik yang mengikuti kursor sebelum aksi dijalankan
- ✅ **Manajemen proses** — daftar proses Roblox live, tutup semua dengan satu klik
- ✅ **Ringan & bersih** — Tauri 2 (Rust + WebView2), tanpa Electron, tanpa bundler, tanpa telemetri

## Unduh & Instal

| Paket | Untuk siapa | Cara |
|---|---|---|
| **`Roblox Multi Instance.exe`** | Kamu yang tidak mau instal | Unduh, klik dua kali, selesai |
| **`...-setup.exe`** | Kamu yang mau terinstal rapi | Jalankan installer (update in-app dipasang silent) |

Ambil dari [halaman Rilis](https://github.com/valency-studio/Roblox-Instance/releases/latest).

**Persyaratan:** Windows 10/11 x64 · WebView2 Runtime (bawaan Windows 11).
Mode **Handle64** butuh menjalankan aplikasi sebagai Administrator; `handle64.exe` diunduh langsung dari aplikasi ke `%APPDATA%\Roblox-Multi\` dan **hanya diterima bila bertanda tangan Microsoft** (verifikasi Authenticode).

### Dari sumber

```bash
npm install        # sekali saja (tauri CLI)
npm run dev        # mode pengembangan
npm run build      # build rilis
```

Butuh [Rust toolchain](https://rustup.rs). Lihat [ARCHITECTURE.md](ARCHITECTURE.md) untuk detail backend/frontend.

## Cara Kerja

| Metode | Cara | Admin? |
|---|---|---|
| **Default** | Aplikasi memegang mutex `ROBLOX_singletonMutex` / `ROBLOX_singletonEvent` sehingga cek singleton Roblox gagal | Tidak |
| **Handle64** | Monitor latar menutup handle singleton di tiap `RobloxPlayerBeta.exe` via `handle64.exe` | Ya |

**Cara pakai:** aktifkan multi-instance → buka Roblox seperti biasa → buka lagi untuk jendela kedua, ketiga, dan seterusnya. Biarkan aplikasi tetap terbuka selama bermain.

## Rilis & Otomasi

- 🚀 **Rilis otomatis** ([`release.yml`](.github/workflows/release.yml)): push ke `main` dengan versi aplikasi berubah → GitHub Action build installer NSIS + single exe, generate changelog dari commit, dan publikasikan GitHub Release (`v<versi>`). Tag manual / dispatch juga bisa — rilis lama dihapus lalu dibuat ulang.
- 🔒 **CodeQL** ([`codeql.yml`](.github/workflows/codeql.yml)): analisis keamanan Rust otomatis tiap push ke `main`, PR, dan jadwal mingguan.
- 🔄 **Updater in-app**: aplikasi membandingkan versinya dengan tag rilis GitHub; update single-exe diunduh ke `%TEMP%`, file ditukar, aplikasi jalan ulang — semua otomatis.

## Komunitas & Dukungan

- 💬 **[Discord](https://discord.gg/Sd7HgWJMvk)** — ngobrol, cari bantuan, ide fitur
- ☕ **[Trakteer](https://trakteer.id/valencystudio/tip)** — dukung pengembangan (dalam aplikasi juga ada tombol *Dukung Kami*)
- 🐛 **Lapor bug:** [buat Issue](https://github.com/valency-studio/Roblox-Instance/issues/new) — sertakan versi aplikasi (halaman Tentang), Windows versi berapa, dan langkah reproduksinya
- 💡 **Request fitur:** [buat Issue](https://github.com/valency-studio/Roblox-Instance/issues/new) dengan label `enhancement` — jelaskan masalahnya dulu, baru solusinya

## Berkontribusi

Semua kontribusi diterima — kode, dokumentasi, terjemahan, atau laporan bug.

1. **Fork** repo ini, lalu buat branch dari `main`:
   ```bash
   git checkout -b fitur/keren
   ```
2. **Ubah kode** — backend sengaja satu file ([`src-tauri/src/lib.rs`](src-tauri/src/lib.rs)); frontend tanpa bundler ([`ui/`](ui/)). Wajib baca [AGENTS.md](AGENTS.md) (konvensi) dan [ARCHITECTURE.md](ARCHITECTURE.md).
3. **Teks UI wajib dua bahasa** — tambahkan string ke `I18N` (`id` **dan** `en`) di [`ui/app.js`](ui/app.js).
4. **Tes** dengan `npm run dev`; pastikan `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, dan `cargo check` lolos.
5. **Commit** dengan pesan yang jelas (changelog rilis dibuat dari commit ini), lalu kirim **Pull Request** ke `main`.

> ⚠️ Jangan naikkan versi aplikasi sembarangan di PR — versi = pemicu rilis otomatis. Jangan longgarkan allowlist `open_url`/`download_update`.

## Dokumentasi

- [ARCHITECTURE.md](ARCHITECTURE.md) — arsitektur lengkap (modul Rust, IPC, alur metode & update, CI)
- [AGENTS.md](AGENTS.md) — panduan untuk developer & agen coding
- [CHANGELOG.md](CHANGELOG.md) — ringkasan perubahan
- [Situs Web](https://valency-studio.github.io/Roblox-Instance/) — landing page

## Lisensi

[MIT](LICENSE) © 2026 Valency Studio.

<sub>Proyek independen. Tidak berafiliasi dengan Roblox Corporation. Roblox adalah merek dagang Roblox Corporation.</sub>