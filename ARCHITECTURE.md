# Arsitektur — Roblox Multi Instance

Dokumen ini menjelaskan bagaimana aplikasi bekerja dari dalam: modul Rust, IPC, kedua metode multi-instance, dan alur frontend.

## Gambaran Umum

```
┌─────────────────────────── WebView2 ───────────────────────────┐
│  ui/index.html + app.js + style.css  (statis, tanpa bundler)   │
│  ui/tooltip.html + tooltip.js  → jendela `afk-tooltip`         │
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
│  mod afk   → Anti AFK: thread latar + SendInput ke jendela      │
│  Settings  → %APPDATA%\Roblox-Multi\tauri-settings.json         │
│  AppState  → handle mutex + monitor + cache verifikasi tanda   │
└─────────────────────────────────────────────────────────────────┘
```

Prinsip desain:

- **Satu file backend.** Semua logika Rust ada di `src-tauri/src/lib.rs` (dipicu `src/main.rs`).
- **Tanpa bundler frontend.** `tauri.conf.json` menunjuk `frontendDist: ../ui`; akses Tauri lewat global `window.__TAURI__` (`withGlobalTauri: true`).
- **Konvensi IPC.** Struct Rust memakai `#[serde(rename_all = "camelCase")]` sehingga `snake_case` Rust = `camelCase` JavaScript.
- **Keamanan berlapis.** CSP ketat di `tauri.conf.json`, allowlist URL ketat (`tauri::Url`), pembukaan URL/installer lewat `ShellExecuteW` (bukan `cmd /C start`), validasi header `MZ` untuk payload update, dan verifikasi tanda tangan Authenticode untuk `handle64.exe`.
- **Portabilitas kompilasi.** Semua kode Windows-specific dibungkus `#[cfg(windows)]` dengan stub `#[cfg(not(windows))]` agar tetap terkompilasi (fungsinya hanya aktif di Windows).
- **Data aplikasi** berada di `%APPDATA%\Roblox-Multi\` (`app_data_dir()`): `tauri-settings.json`, `handle64.exe`, dan `app.log`.
- **Logging diagnostik.** `log_event()` menulis ke `app.log` (dirotasi ke `app.log.old` pada 512 KiB): start aplikasi, aktif/nonaktif multi-instance, gagal unduh handle64, gagal unduh/instal update, URL ditolak, gagal mulai Anti AFK. Kegagalan menulis log diabaikan.

## Backend Rust

### `mod win` — Win32 (via `windows-sys 0.59`)

| Fungsi | Win32 API | Kegunaan |
|---|---|---|
| `list_roblox_processes()` | `CreateToolhelp32Snapshot` + `Process32FirstW/NextW` | Mencari proses `RobloxPlayerBeta.exe`, `RobloxCrashHandler.exe`, `RobloxPlayerLauncher.exe` |
| `force_close_roblox(timeout)` / `terminate_pid()` | `OpenProcess(PROCESS_TERMINATE)` + `TerminateProcess`, diulang sampai tidak ada proses tersisa | Menutup paksa semua proses Roblox dan menunggu sampai benar-benar berhenti |
| `create_named_mutex()` / `close_handle()` | `CreateMutexW` / `CloseHandle` | Metode Default |
| `is_admin()` | `CheckTokenMembership` (SID Admin 32+544) | Gerbang metode Handle64 |

### `mod h64` — Metode Handle64

- `find_handle64()` — mencari `handle64.exe` di `%APPDATA%\Roblox-Multi\`, lalu di folder exe aplikasi.
- `verify_signature()` — menjalankan PowerShell `Get-AuthenticodeSignature`; hanya diterima bila **Valid** dan penerbitnya `O=Microsoft Corporation`.
- `download()` — skrip PowerShell sementara mengunduh `Handle.zip` dari Sysinternals, memverifikasi tanda tangan, lalu menyalin `handle64.exe`.
- `Monitor` — thread latar yang tiap ~100 ms:
  1. Daftarkan semua `RobloxPlayerBeta.exe`.
  2. Untuk tiap PID: `handle64 -accepteula -p <pid> -a` (daftar handle).
  3. `parse_singleton_handles()` memfilter output baris yang berisi `ROBLOX_singletonEvent` / `ROBLOX_singletonMutex`, lalu `handle64 -c <handle> -y` menutup handle tersebut.
- `Monitor` punya flag `stop: AtomicBool` dan `current_pid: AtomicU32`; `stop()`/`Drop` selalu mematikan child process handle64 yang sedang berjalan.

### `mod afk` — Anti AFK

Terinspirasi dari panel Anti-AFK milik [RobloxAccountManager](https://github.com/evanovar/RobloxAccountManager), diimplementasikan native dengan `windows-sys 0.59`.

- Tombol aksi yang didukung (`normalize_afk_key` + `parse_action`): huruf/angka/simbol tunggal ASCII (via `VkKeyScanW`), `F1`–`F12`, tombol khusus (`space`, `enter`, `numpadenter`, `tab`, `backspace`, `shift`, `ctrl`, `alt`, `capslock`, `esc`, `pgup`, `pgdown`, `end`, `home`, `left/up/right/down`, `insert`, `delete`, `win`, `numlock`, `scrolllock`, `pause`, `printscreen`), dan aksi mouse (`lmb`, `rmb`, `mmb`, `mback`, `mfwd`, `scroll_up`, `scroll_down`).
- `Monitor` — thread latar dengan flag `stop`, `Condvar` untuk trigger manual, dan `last_run` (Unix detik). Setiap `interval` menit (atau 15 detik bila ada yang gagal / tidak ada Roblox):
  1. Cari proses `RobloxPlayerBeta.exe` (`win::list_roblox_processes`).
  2. Pilih jendela utama tiap PID lewat `EnumWindows` (visible, tanpa owner, punya judul, area terbesar).
  3. Simpan `WINDOWPLACEMENT`, tampilkan/pulihkan jendela, fokuskan (`AttachThreadInput` + `BringWindowToTop`/`SetForegroundWindow`/`SetActiveWindow`/`SetFocus`, retry 5×).
  4. Khusus aksi mouse (`lmb`, `rmb`, `mmb`, `mback`, `mfwd`, `scroll_up`, `scroll_down`): simpan posisi pointer awal (`GetCursorPos`), pindahkan pointer ke tengah area klien jendela Roblox (`GetClientRect` + `ClientToScreen` → `SetCursorPos`) sebelum mengirim input agar klik/scroll tidak jatuh ke luar jendela game.
  5. Kirim input lewat `SendInput` (`KEYEVENTF_SCANCODE` dari `MapVirtualKeyW`, atau event mouse) sebanyak `pressCount` kali (jeda ~200 ms turun/naik tombol).
  6. Kembalikan posisi pointer ke tempat semula (`SetCursorPos`), `WINDOWPLACEMENT` semua jendela, dan fokus jendela sebelumnya.
- **Tooltip hitung mundur 10 detik** (`AFK_COUNTDOWN_SECS`): tepat sebelum aksi (10 detik terakhir interval, atau 10 detik sebelum retry 15 detik), monitor menampilkan jendela `afk-tooltip` (`place_afk_tooltip`) di dekat kursor — posisi diperbarui tiap 100 ms lewat `AppHandle::cursor_position()` + `monitor_from_point()`/`primary_monitor()` dan dibatasi ke area kerja monitor (`work_area`). Jendela ini transparan, frameless, always-on-top, `skipTaskbar`, `focus: false`, `focusable: false`, dan `set_ignore_cursor_events(true)` sehingga tidak mengambil fokus/klik. Teks `"Anti-AFK Maintenance in {n}s"` / `"Perawatan Anti-AFK dalam {n} detik"` dikirim lewat event `afk-tooltip` (`emit_to`) dan disediakan juga via polling `poll_afk_tooltip`. Tooltip dibatalkan/dihitung ulang bila trigger manual ditekan, dan disembunyikan saat hitung mundur selesai atau monitor dihentikan.
- Aksi tombol dengan modifier: hasil `VkKeyScanW` untuk simbol tunggal kini menyimpan byte shift state (`MOD_SHIFT`/`MOD_CTRL`/`MOD_ALT`), sehingga `!`, `@`, dan sejenisnya dikirim dengan modifier yang benar (turunkan modifier → tombol → naikkan tombol → lepaskan modifier).
- `AfkConfig { key, press_count, interval_minutes }`; nilai diklem: `press_count` 1–10, `interval_minutes` 1–120.

### `mod updater` — Update dalam aplikasi

- `run_ps(script, timeout)` — PowerShell `-NoProfile -NonInteractive -ExecutionPolicy Bypass -Command`; stdout/stderr dikuras di thread terpisah, proses dipantau dengan `try_wait` dan dibunuh bila melewati batas waktu (45 detik untuk cek, 300 detik untuk unduh).
- `fetch_latest()` — PowerShell `Invoke-RestMethod` ke `https://api.github.com/repos/valency-studio/Roblox-Instance/releases/latest`; memilih aset **`Roblox Multi Instance.exe`** atau **`Roblox.Multi.Instance.exe`** (GitHub mengganti spasi pada nama aset rilis menjadi titik, jadi kedua ejaan dicocokkan case-insensitive), fallback `*-setup.exe`, lalu `*.exe` lain, dan mengembalikan `(versi, changelog, urlUnduh)` sebagai JSON.
- `is_portable_exe_name()` / `url_file_name()` / `asset_kind()` — klasifikasi aset tidak bergantung pada spasi mentah: query/fragment dibuang, percent-encoding didekode, dan kedua ejaan nama exe portabel dikenali.
- `download(url, dest)` — `Invoke-WebRequest` ke file temp: `%TEMP%\roblox-multi-instance-update.exe` (exe) atau `%TEMP%\roblox-multi-instance-update-setup.exe` (installer). Jenis aset disimpan di `AppState.update_kind`. Setelah unduh, `ensure_pe_file()` memastikan file diawali `MZ`; jika tidak, file dihapus dan update ditolak.
- `run_installer(path)` — membuka installer lewat `win::shell_open` (`ShellExecuteW`) dengan flag **`/S`** (NSIS silent install — tanpa dialog, otomatis). Hanya fallback.
- `replace_and_restart(src, target)` — update single-exe: rename exe berjalan → `<nama>.exe.old` (rename diizinkan saat proses hidup; delete tidak), pindahkan file temp ke lokasi exe (fallback copy+delete jika lintas drive), lalu spawn exe baru. Bila spawn gagal, exe baru dihapus dan `.old` dikembalikan ke tempatnya. File `.old` dibersihkan saat startup berikutnya (`cleanup_old_exe()` di `run()`).
- Perbandingan versi: `parse_version_parts()` + `is_newer()` membandingkan 3 komponen numerik (`x.y.z`) setelah membuang prefix `v`.
- `download_update` hanya menerima URL HTTPS dari host `github.com` dengan path `/valency-studio/roblox-instance/...` atau `objects.githubusercontent.com` (tanpa userinfo/port) — `is_allowed_update_url`.
- Semua perintah yang memanggil PowerShell (`get_handle64_info`, `download_handle64`, `enable_multi` metode handle64, `check_update`, `download_update`, `start_anti_afk`, `stop_anti_afk`) berjalan `async` lewat `tauri::async_runtime::spawn_blocking` sehingga UI tidak membeku.

### Pengaturan (`Settings`)

- Field: `mode` (dark/light), `accent` (`#rrggbb`), `lang` (id/en), `method` (default/handle64), `autoEnable`, `confirmKill`, `alwaysOnTop`, `antiAfk`, `antiAfkKey` (default `w`), `antiAfkPressCount` (1–10, default 1), `antiAfkInterval` (1–120 menit, default 10). Kunci lama `killOnEnable` sudah dihapus (diabaikan saat memuat file lama) karena Roblox selalu ditutup dulu saat mengaktifkan.
- `sanitize()` memaksa nilai legal sebelum load/save — file settings yang rusak/korup selalu jatuh ke default.
- Lokasi: `%APPDATA%\Roblox-Multi\tauri-settings.json`. Disimpan secara atomik (tulis `tauri-settings.json.tmp` lalu rename) agar penulisan yang terputus tidak merusak file.

### `AppState` & siklus hidup

- Memegang: `handles` (handle mutex metode Default), `h64_monitor`, `afk_monitor`, `h64_verified` (cache verifikasi tanda tangan, di-key path+ukuran+mtime file), `update_kind`.
- `cleanup_multi()` — hentikan monitor Handle64 dan tutup handle mutex saja; dipakai oleh `disable_multi` sehingga Anti AFK tetap berjalan saat multi-instance dimatikan.
- `cleanup()` — `cleanup_multi()` + hentikan monitor Anti AFK; dipanggil saat `RunEvent::ExitRequested`/`Exit` dan `AppState::drop`.

### Argumen startup (CLI)

Diparse sekali saat boot (`parse_startup`), diutamakan di atas settings tersimpan:

```
--page=home|afk|settings|about   --lang=id|en   --mode=dark|light
--accent=#rrggbb             --popover=accent|lang
```

## IPC — Perintah Tauri

| Perintah | Peran |
|---|---|
| `get_startup` | Argumen CLI yang sudah diparse |
| `get_app_version`, `get_runtime_info` | Info untuk halaman Tentang |
| `window_action` | `minimize` / `close` / `drag` (jendela frameless) |
| `get_settings`, `save_settings` | Muat/simpan pengaturan (dengan `sanitize`) |
| `get_status` | Laporan status: `active`, `held`, `instances`, `method`, `killed/failed`, `antiAfkRunning`, dan `processes` (`[{pid, name}]` — satu snapshot proses per polling) |
| `enable_multi(method)` | Tutup paksa semua Roblox lalu mulai metode terpilih (async, lihat alur di bawah) |
| `disable_multi` | Bersihkan mutex + hentikan monitor Handle64 saja (Anti AFK tetap berjalan) |
| `list_processes`, `kill_all` | Manajemen proses Roblox (proses ditutup paksa sampai benar-benar berhenti) |
| `get_anti_afk_status` | Status Anti AFK: `running`, `lastRun` (Unix detik) |
| `start_anti_afk(key, pressCount, interval)` | Mulai/ulang monitor Anti AFK (async; validasi tombol, klem nilai); error `invalid_key` bila tombol tidak didukung |
| `stop_anti_afk` | Hentikan monitor Anti AFK (async) |
| `trigger_anti_afk` | Kirim aksi Anti AFK sekarang tanpa menunggu interval |
| `poll_afk_tooltip` | Sisa detik hitung mundur Anti AFK (0 bila tidak ada hitung mundur), dipakai jendela tooltip |
| `get_handle64_info`, `download_handle64` | Status & unduhan handle64.exe (async; verifikasi tanda tangan PowerShell tidak memblokir UI) |
| `set_always_on_top` | Pin jendela |
| `check_update` | Ambil rilis terbaru GitHub, bandingkan versi, kembalikan `UpdateInfo` (`current`, `latest`, `available`, `changelog`, `downloadUrl`) — async |
| `download_update(url)` | Unduh aset update ke `%TEMP%` (allowlist URL GitHub ketat, async, validasi `MZ`); jenis aset (exe/installer) dicatat di `AppState.update_kind` |
| `install_update` | Validasi ulang payload, baru `cleanup`; exe: tukar file lalu jalankan ulang aplikasi; installer: silent `/S`. Lalu keluar |
| `open_url` | **Allowlist ketat (parsing URL, bukan prefix):** HTTPS, tanpa userinfo/port, host tepat `www.roblox.com`, `wearedevs.net`, atau `trakteer.id`; dibuka lewat `ShellExecuteW` |

Kode error yang dikenali UI: `admin_required`, `handle64_missing`, `handle64_untrusted`, `invalid_key`, `roblox_close_failed` (diikuti `:jumlah` proses yang tersisa).

## Alur Metode

Kedua metode selalu diawali dengan **force close semua proses Roblox**. `TerminateProcess` bersifat asinkron: objek `ROBLOX_singletonEvent` milik Roblox tetap ada sampai proses benar-benar berhenti, dan membuat mutex `ROBLOX_singletonEvent` saat objek Event itu masih ada gagal dengan `ERROR_INVALID_HANDLE` ("The handle is invalid"). Karena itu `win::force_close_roblox(timeout 8 detik)` terus menutup ulang dan memeriksa daftar proses sampai kosong sebelum objek singleton dibuat.

### Default (mutex)

```
enable_multi("default")
  → validasi metode
  → force_close_roblox()      → semua Roblox ditutup & ditunggu sampai hilang
                                  (error "roblox_close_failed:<n>" bila masih ada)
  → create_named_mutex("ROBLOX_singletonMutex")
  → create_named_mutex("ROBLOX_singletonEvent")   ← jika gagal, handle yang sudah dibuat ditutup lagi,
                                                     Roblox ditutup ulang & ditunggu, coba lagi (maks 4×)
  → handle disimpan di AppState.handles; selama aplikasi hidup, Roblox mengira sudah ada instance
```

### Handle64 (butuh Administrator)

```
enable_multi("handle64")
  → cek is_admin()            → error "admin_required"
  → cek find_handle64()       → error "handle64_missing"
  → verify_fresh() tanda tangan Microsoft → error "handle64_untrusted"
  → force_close_roblox()      → semua Roblox ditutup & ditunggu sampai hilang
  → h64::start_monitor(exe)   ← thread latar menutup singleton handle setiap proses
```

## Frontend (`ui/`)

- **`index.html`** — satu dokumen: sprite ikon SVG (`.sprite`, disembunyikan lewat CSS), sidebar navigasi, dan empat `<section class="view">`: `#page-home`, `#page-afk`, `#page-settings`, `#page-about`. Jendela frameless dengan tombol sendiri (minimize/pin/close) lewat `window_action`. Elemen interaktif memiliki atribut `aria-*` dan atribut `data-i18n-aria` yang diterjemahkan oleh `applyLanguage()`.
- **`tooltip.html` + `tooltip.js`** — isi jendela kedua `afk-tooltip` (`src-tauri/tauri.conf.json`): kotak teks hitung mundur transparan dengan bilah progres (`--progress`), mendengarkan event `afk-tooltip` dan fallback polling `poll_afk_tooltip`; bahasa dan tema mengikuti settings `lang`/`mode`. Izin event ada di `src-tauri/capabilities/default.json` (`core:event:default` untuk `main` dan `afk-tooltip`).
- **`app.js`** — vanilla JS, tanpa dependensi:
  - `I18N` — kamus string `id` (bawaan) dan `en`; elemen ditandai `data-i18n` / `data-i18n-title` / `data-i18n-aria`. **String baru wajib ditambahkan ke kedua bahasa.**
  - `state` tunggal (settings, enabled, instances, page, update, …) + fungsi render (`renderStatus`, `renderMethod`, `renderProcesses`, `renderAfk`, dst.).
  - Anti AFK: kartu `#afkCard` di tab khusus `#page-afk` (nav `data-page="afk"`) — switch on/off (`toggleAntiAfk`), perekam tombol/aksi mouse (`startAfkRecording`/`afkTokenFromKeyEvent`: keyboard termasuk `Esc`/Num Enter, tombol mouse 0–4 termasuk back/forward, scroll di mana saja), tombol stepper `+`/`−` dan input `pressCount` (1–10) & `interval` (1–120 menit) lewat `commitAfkNumber`/`adjustAfkNumber`, tombol *Trigger Sekarang*, dan status berjalan + waktu terakhir aksi. Saat settings `antiAfk` aktif, `init()` otomatis memanggil `start_anti_afk` dan mereset setting bila gagal. Perubahan tombol/jumlah/interval saat berjalan langsung me-restart monitor (`state.afkBusy` mencegah klik ganda).
  - Update: `checkUpdate(manual)` → `showUpdateModal(info)` (popup `#updateModal` + changelog markdown-ringan via `renderChangelogLight`, focus trap, tutup via Escape/backdrop/tombol `#updateClose`) → `doUpdate()` unduh lalu `install_update`. Auto-check diam-diam ~2,5 detik setelah boot; tombol manual di halaman Tentang. Saat cek/unduh berjalan tombol menampilkan status sibuk.
  - `init()` pada `DOMContentLoaded`: muat settings → timpa argumen startup → render → `refresh()` tiap **2 detik** (`get_status` + `get_anti_afk_status`; dilewati saat jendela tersembunyi, langsung segar saat fokus/`visibilitychange`) → auto-check update → aktifkan otomatis bila `autoEnable` → mulai Anti AFK bila `antiAfk`.
  - `renderProcesses()` menyimpan signature data untuk melewati rebuild DOM yang tidak perlu, dan daftar proses bisa diperluas melebihi 5 item (`state.processesExpanded`).
  - `saveSettings()` melakukan debounce lalu memanggil `flushSettings()`; `flushSettings()` ditunggu sebelum jendela ditutup agar perubahan terakhir tidak hilang.
  - Semua komunikasi backend lewat `invoke()`.
- **`style.css`** — design system terdokumentasi: token warna/radius/bayangan (tema terang bawaan, `html.dark` untuk gelap), komponen per halaman, state aktif/sibuk/kosong/error. `applyMode()`/`applyAccent()` menyuntikkan mode dan warna aksen; kontras teks aksen dihitung dengan `luminance()`; modal update memakai overlay `.update-overlay` (z-index di atas popover). Bila lebar jendela < 900 px sidebar otomatis menjadi ikon saja; `prefers-reduced-motion` menonaktifkan animasi.

## CI — GitHub Actions (`.github/workflows/release.yml`)

- Trigger: push ke `main`, push tag `v*`, atau *workflow_dispatch* (input `tag` opsional).
- Logika tag: dispatch dengan input → pakai input (recreate); dispatch tanpa input → `v<versi Cargo.toml>` (recreate); push tag → tag itu (recreate); push `main` → `v<versi>` tapi **skip jika tag/release sudah ada** (auto).
- *Recreate* = `gh release delete --cleanup-tag` + hapus tag remote, lalu build & rilis ulang.
- Langkah saat rilis: generate `changelog.md` dari `git log` antar tag (fallback 20 commit terakhir) → setup Node/Rust + cache → `npx tauri build --bundles nsis` → upload artifact installer → GitHub Release via `softprops/action-gh-release` dengan `changelog.md` sebagai body dan `-setup.exe` sebagai lampiran.
- `bundle.active` tetap `false` di `tauri.conf.json`; bundling NSIS hanya aktif lewat flag `--bundles nsis` di CI.

## File Data di `%APPDATA%\Roblox-Multi\`

| File | Isi |
|---|---|
| `tauri-settings.json` | Pengaturan pengguna (camelCase; ditulis atomik via `.json.tmp`) |
| `handle64.exe` | Binari Sysinternals, diverifikasi tanda tangan Microsoft |
| `app.log` / `app.log.old` | Log diagnostik (rotasi 512 KiB) |

File update sementara (`roblox-multi-instance-update*.exe`) berada di `%TEMP%`, bukan folder data.

## Pengujian

Unit test Rust ada di bagian bawah `src-tauri/src/lib.rs` (`#[cfg(test)] mod tests`, 13 tes):
`hex_color_validation`, `afk_key_normalization`, `settings_defaults_and_sanitize`,
`settings_json_is_camel_case_and_backward_compatible`, `version_comparison`,
`url_file_name_and_percent_decoding`, `portable_exe_name_matches_spaces_and_dots`,
`update_asset_kind`, `open_url_allowlist_is_strict`, `update_url_allowlist_is_strict`,
`ensure_pe_file_checks_mz_magic`, `singleton_handle_parser_extracts_hex_handles`,
`afk_key_validation`.

Jalankan: `cargo test` di `src-tauri/`, `cargo clippy --all-targets -- -D warnings`,
`cargo fmt --check`, serta `node --check ui/app.js ui/tooltip.js`.