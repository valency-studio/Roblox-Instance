# Arsitektur — rOBLOX Multi Instance

Dokumen ini menjelaskan bagaimana aplikasi bekerja dari dalam: modul Rust, IPC, kedua metode multi-instance, dan alur frontend.

## Gambaran Umum

```
┌─────────────────────────── WebView2 ───────────────────────────┐
│  ui/index.html + app.js + style.css  (statis, tanpa bundler)   │
│                                                                 │
│  invoke("enable_multi") ──┐                                     │
│  invoke("list_processes") │  window.__TAURI__.core              │
│  invoke("save_settings") ─┘                                     │
└───────────────────────────│─────────────────────────────────────┘
                            ▼
┌─────────────────────────── Rust (Tauri 2) ─────────────────────┐
│  src-tauri/src/lib.rs                                           │
│                                                                 │
│  mod win   → Win32: snapshot proses, terminate, mutex, admin    │
│  mod h64   → handle64.exe: verifikasi, unduh, monitor thread    │
│  Settings  → %APPDATA%\rOBLOX-Multi\tauri-settings.json         │
│  AppState  → handle mutex + monitor + cache verifikasi tanda   │
└─────────────────────────────────────────────────────────────────┘
```

Prinsip desain:

- **Satu file backend.** Semua logika Rust ada di `src-tauri/src/lib.rs` (dipicu `src/main.rs`).
- **Tanpa bundler frontend.** `tauri.conf.json` menunjuk `frontendDist: ../ui`; akses Tauri lewat global `window.__TAURI__` (`withGlobalTauri: true`).
- **Konvensi IPC.** Struct Rust memakai `#[serde(rename_all = "camelCase")]` sehingga `snake_case` Rust = `camelCase` JavaScript.
- **Portabilitas kompilasi.** Semua kode Windows-specific dibungkus `#[cfg(windows)]` dengan stub `#[cfg(not(windows))]` agar tetap terkompilasi (fungsinya hanya aktif di Windows).

## Backend Rust

### `mod win` — Win32 (via `windows-sys 0.59`)

| Fungsi | Win32 API | Kegunaan |
|---|---|---|
| `list_roblox_processes()` | `CreateToolhelp32Snapshot` + `Process32FirstW/NextW` | Mencari proses `RobloxPlayerBeta.exe`, `RobloxCrashHandler.exe`, `RobloxPlayerLauncher.exe` |
| `kill_all_roblox()` / `terminate_pid()` | `OpenProcess(PROCESS_TERMINATE)` + `TerminateProcess` | Menutup proses Roblox |
| `create_named_mutex()` / `close_handle()` | `CreateMutexW` / `CloseHandle` | Metode Default |
| `is_admin()` | `CheckTokenMembership` (SID Admin 32+544) | Gerbang metode Handle64 |

### `mod h64` — Metode Handle64

- `find_handle64()` — mencari `handle64.exe` di `%APPDATA%\rOBLOX-Multi\`, lalu di folder exe aplikasi.
- `verify_signature()` — menjalankan PowerShell `Get-AuthenticodeSignature`; hanya diterima bila **Valid** dan penerbitnya `O=Microsoft Corporation`.
- `download()` — skrip PowerShell sementara mengunduh `Handle.zip` dari Sysinternals, memverifikasi tanda tangan, lalu menyalin `handle64.exe`.
- `Monitor` — thread latar yang tiap ~100 ms:
  1. Daftarkan semua `RobloxPlayerBeta.exe`.
  2. Untuk tiap PID: `handle64 -accepteula -p <pid> -a` (daftar handle).
  3. `parse_singleton_handles()` memfilter output baris yang berisi `ROBLOX_singletonEvent` / `ROBLOX_singletonMutex`, lalu `handle64 -c <handle> -y` menutup handle tersebut.
- `Monitor` punya flag `stop: AtomicBool` dan `current_pid: AtomicU32`; `stop()`/`Drop` selalu mematikan child process handle64 yang sedang berjalan.

### Pengaturan (`Settings`)

- Field: `mode` (dark/light), `accent` (`#rrggbb`), `lang` (id/en), `method` (default/handle64), `autoEnable`, `killOnEnable`, `confirmKill`, `alwaysOnTop`.
- `sanitize()` memaksa nilai legal sebelum load/save — file settings yang rusak/korup selalu jatuh ke default.
- Lokasi: `%APPDATA%\rOBLOX-Multi\tauri-settings.json`.

### `AppState` & siklus hidup

- Memegang: `handles` (handle mutex metode Default), `h64_monitor`, `h64_verified` (cache verifikasi tanda tangan, di-key path+ukuran+mtime file).
- `cleanup()` dipanggil saat `RunEvent::ExitRequested`/`Exit` dan saat `disable_multi`: hentikan monitor, tutup semua handle mutex.

### Argumen startup (CLI)

Diparse sekali saat boot (`parse_startup`), diutamakan di atas settings tersimpan:

```
--page=home|settings|about   --lang=id|en   --mode=dark|light
--accent=#rrggbb             --popover=accent|lang
```

## IPC — Perintah Tauri

| Perintah | Peran |
|---|---|
| `get_startup` | Argumen CLI yang sudah diparse |
| `get_app_version`, `get_runtime_info` | Info untuk halaman Tentang |
| `window_action` | `minimize` / `close` / `drag` (jendela frameless) |
| `get_settings`, `save_settings` | Muat/simpan pengaturan (dengan `sanitize`) |
| `get_status` | Laporan status: `active`, `held`, `instances`, `method`, `killed/failed` |
| `enable_multi(method, kill)` | Mulai metode terpilih (lihat alur di bawah) |
| `disable_multi` | Bersihkan mutex + hentikan monitor |
| `list_processes`, `kill_all` | Manajemen proses Roblox |
| `get_handle64_info`, `download_handle64` | Status & unduhan handle64.exe |
| `set_always_on_top` | Pin jendela |
| `open_url` | **Allowlist ketat:** hanya `https://www.roblox.com` dan `https://wearedevs.net` |

Kode error yang dikenali UI: `admin_required`, `handle64_missing`, `handle64_untrusted`.

## Alur Metode

### Default (mutex)

```
enable_multi("default")
  → (opsional) kill_all_roblox()
  → create_named_mutex("ROBLOX_singletonMutex")
  → create_named_mutex("ROBLOX_singletonEvent")   ← jika gagal, handle yang sudah dibuat ditutup lagi
  → handle disimpan di AppState.handles; selama aplikasi hidup, Roblox mengira sudah ada instance
```

### Handle64 (butuh Administrator)

```
enable_multi("handle64")
  → cek is_admin()            → error "admin_required"
  → cek find_handle64()       → error "handle64_missing"
  → verify_fresh() tanda tangan Microsoft → error "handle64_untrusted"
  → (opsional) kill_all_roblox()
  → h64::start_monitor(exe)   ← thread latar menutup singleton handle setiap proses
```

## Frontend (`ui/`)

- **`index.html`** — satu dokumen: sprite ikon SVG (`<symbol>`), sidebar navigasi, dan tiga `<section class="view">`: `#page-home`, `#page-settings`, `#page-about`. Jendela frameless dengan tombol sendiri (minimize/pin/close) lewat `window_action`.
- **`app.js`** — vanilla JS, tanpa dependensi:
  - `I18N` — kamus string `id` (bawaan) dan `en`; elemen ditandai `data-i18n` / `data-i18n-title`. **String baru wajib ditambahkan ke kedua bahasa.**
  - `state` tunggal (settings, enabled, instances, page, …) + fungsi render (`renderStatus`, `renderMethod`, `renderProcesses`, dst.).
  - `init()` pada `DOMContentLoaded`: muat settings → timpa argumen startup → render → `refresh()` tiap **2 detik** (proses + status) → aktifkan otomatis bila `autoEnable`.
  - Semua komunikasi backend lewat `invoke()`.
- **`style.css`** — tema lewat CSS variables; `applyMode()`/`applyAccent()` menyuntikkan mode dan warna aksen; kontras teks aksen dihitung dengan `luminance()`.

## File Data di `%APPDATA%\rOBLOX-Multi\`

| File | Isi |
|---|---|
| `tauri-settings.json` | Pengaturan pengguna (camelCase) |
| `handle64.exe` | Binari Sysinternals, diverifikasi tanda tangan Microsoft |