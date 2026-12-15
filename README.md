# Roblox Multi Instance

Aplikasi desktop Windows untuk membuka **beberapa jendela Roblox Player sekaligus** di satu komputer. Dibangun dengan [Tauri 2](https://tauri.app) (Rust + WebView2), tanpa framework frontend — cukup HTML, CSS, dan JavaScript murni.

> Tidak ada file game yang diubah. Aplikasi ini hanya mengurus mekanisme *singleton* milik Roblox Player.

## Fitur

- **Dua metode multi-instance:**
  - **Default** — memegang mutex Windows `ROBLOX_singletonMutex` / `ROBLOX_singletonEvent` sehingga Roblox tidak bisa mendeteksi instance yang sudah berjalan. **Tanpa izin Administrator.**
  - **Handle64** — monitor latar menutup handle singleton di setiap proses Roblox memakai `handle64.exe` dari Sysinternals. **Perlu izin Administrator** dan file `handle64.exe` bertanda tangan Microsoft (bisa diunduh langsung dari aplikasi).
- Menutup semua proses Roblox dengan satu klik (dengan konfirmasi opsional).
- Daftar proses Roblox yang sedang berjalan, disegarkan otomatis tiap 2 detik.
- Tema gelap/terang, warna aksen kustom, dan **dua bahasa: Indonesia (bawaan) dan Inggris**.
- **Update dalam aplikasi** — aplikasi mengecek versi terbaru dari GitHub Releases saat dibuka (auto) atau lewat tombol **Cek pembaruan** di halaman Tentang (manual). Jika ada versi baru, muncul popup berisi **changelog**, lalu installer diunduh dan **diinstal secara otomatis/silent** dari aplikasi — tanpa membuka situs unduh dan tanpa dialog instalasi.
- opsi perilaku: aktif otomatis saat aplikasi dibuka, tutup proses saat mengaktifkan, konfirmasi sebelum menutup proses, selalu di atas jendela lain.

## Cara Pakai

1. Jalankan aplikasi ini.
2. Klik **Aktifkan Multi-Instance** (pilih metode bila perlu).
3. Buka Roblox seperti biasa, lalu buka lagi untuk jendela kedua dan seterusnya.
4. **Biarkan aplikasi ini tetap terbuka** selama bermain — jika ditutup, Roblox kembali ke satu jendela.

## Persyaratan & Menjalankan dari Sumber

- **Windows 10/11** (x64) — metode lain di luar Windows tidak berfungsi.
- [Rust toolchain](https://rustup.rs) (edition 2021)
- [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/) (bawaan Windows 11)
- Node.js + npm (hanya untuk menjalankan `@tauri-apps/cli`)

```bash
npm install        # sekali saja, mengunduh @tauri-apps/cli
npm run dev        # mode pengembangan
npm run build      # build rilis (tauri build)
```

> Mode Handle64 memerlukan aplikasi dijalankan sebagai Administrator. `handle64.exe` diunduh ke `%APPDATA%\Roblox-Multi\` dan diverifikasi tanda tangan Microsoft sebelum dipakai.

## Struktur Proyek

```
.github/workflows/release.yml  GitHub Action: build NSIS installer + release dengan changelog otomatis
├── ui/                 Frontend statis (tanpa bundler)
│   ├── index.html      Satu halaman: ikon SVG + tampilan home/settings/about + popup update
│   ├── app.js          Logika UI, i18n (id/en), update checker, semua panggilan invoke()
│   └── style.css       Tema & gaya (CSS variables)
├── src-tauri/          Backend Rust
│   ├── src/lib.rs      Seluruh backend: Win32, pengaturan, update, perintah Tauri
│   ├── src/main.rs     Titik masuk
│   └── tauri.conf.json Konfigurasi jendela & build
├── AGENTS.md           Panduan untuk agen coding (AI)
└── ARCHITECTURE.md     Detail arsitektur & alur kerja
```

## Rilis (GitHub Actions)

Rilis dibuat otomatis oleh workflow `.github/workflows/release.yml`. Changelog diisi otomatis dari `git log` antar tag.

| Cara | Perilaku |
|---|---|
| **Push ke `main`** dengan versi aplikasi berubah | Rilis otomatis: tag `v<versi>` dibuat bila belum pernah dirilis. Versi sama = workflow jalan tapi skip (hemis CI). |
| **Push tag** `v*` | Rilis (ulang) tag tersebut. |
| **Manual** (Actions → *Release* → *Run workflow*), input `tag` diisi | Rilis (ulang) tag yang diisi. |
| **Manual**, input `tag` dikosongkan | Pakai versi aplikasi: jika tag/release-nya sudah ada, **release + tag lama dihapus lalu dibuat ulang**. |

Setiap rilis berisi dua aset Windows x64:

- **`Roblox Multi Instance.exe`** — single/portable exe, tanpa instal. Ini juga yang dipakai updater in-app.
- **`...-setup.exe`** — installer NSIS (fallback updater jika exe tidak tersedia; dipasang silent `/S`).

Cara memicu rilis: naikkan `version` di `Cargo.toml` + `tauri.conf.json` + `package.json` (bersamaan), commit, push ke `main` — release muncul sendiri. Versi aplikasi harus sama dengan tag (tanpa prefix `v`), karena pembaruan dalam aplikasi membandingkannya dengan tag rilis GitHub.

## Situs Web

Landing page resmi: **https://valency-studio.github.io/Roblox-Instance/** — sumbernya di branch `pages` (branch terpisah, hanya berisi `index.html` + `icon.png`, tanpa build step).

## Dokumentasi

- **[ARCHITECTURE.md](ARCHITECTURE.md)** — arsitektur lengkap: modul Rust, IPC, alur kedua metode, penyimpanan pengaturan.
- **[AGENTS.md](AGENTS.md)** — panduan kontribusi untuk agen coding / developer yang ingin memodifikasi kode.

## Lisensi

Lihat [LICENSE](LICENSE). Gratis digunakan, tanpa akun, tanpa telemetri.