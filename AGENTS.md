# AGENTS.md

Guidance for coding agents working in this repository.

## Project overview

**Roblox Multi Instance** — a Windows desktop app (Tauri 2) that lets the user run multiple Roblox Player instances simultaneously. Version 2.7.1.

Related docs: `README.md` (user-facing overview, Indonesian) and `ARCHITECTURE.md` (detailed backend/frontend architecture, Indonesian). This file is the agent-oriented quick reference.

Two multi-instance methods:

- **`default`** — the app holds named Windows mutexes (`ROBLOX_singletonMutex`, `ROBLOX_singletonEvent`) so Roblox's singleton check fails and new launches open additional windows. No admin rights needed.
- **`handle64`** — a background monitor thread runs Sysinternals `handle64.exe -p <pid> -a` against each `RobloxPlayerBeta.exe` process and force-closes (`-c <handle> -y`) any singleton handle it finds. Requires admin privileges and a Microsoft-signed `handle64.exe` (downloaded on demand from Sysinternals into `%APPDATA%\Roblox-Multi\`).

## Repository layout

```
.github/workflows/
  release.yml         GitHub Action: build NSIS installer + release with auto changelog
package.json          npm wrapper only; scripts: `npm run dev` (tauri dev), `npm run build` (tauri build)
src-tauri/            Rust backend (crate `robolox-tauri`)
  src/lib.rs          ~entire backend: Win32 modules, settings, updater, all Tauri commands
  src/main.rs         thin entry point calling robolox_tauri_lib::run()
  tauri.conf.json     window (frameless, 1060x720), frontendDist = ../ui, bundling disabled
ui/                   Frontend — plain static files, NO bundler/framework
  index.html          single page; SVG sprite of icons + all views + update modal (#updateModal)
  app.js              ~1100 lines vanilla JS: i18n, settings state, update checker, all invoke() calls
  style.css           ~1700 lines, theme via CSS variables
```

The backend has a small unit test suite (`#[cfg(test)] mod tests` at the bottom of `src-tauri/src/lib.rs`, 13 tests) covering AFK key normalization/validation, settings defaults/sanitize/JSON compatibility, version comparison, URL filename parsing, strict URL allowlists, portable exe name matching, update asset classification, PE magic validation and the handle64 output parser. Run with `cargo test` inside `src-tauri/`. There is no frontend test runner or linter; syntax-check JS with `node --check ui/app.js ui/tooltip.js`. `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` are clean and should stay clean.

CI: `.github/workflows/release.yml` builds the NSIS installer and publishes a GitHub release with an auto-generated changelog. It triggers on pushes to `main` (releases automatically when the app version changes and `v<version>` doesn't exist yet), on `v*` tag pushes, and via workflow_dispatch. Dispatch/tag builds delete any existing release+tag for the resolved tag and recreate it. `.github/workflows/codeql.yml` runs CodeQL for Rust on pushes/PRs to `main` and weekly.

## Backend (src-tauri/src/lib.rs)

- `mod win` — Windows-only Win32 helpers via `windows-sys 0.59`: process listing/killing (`CreateToolhelp32Snapshot`, `TerminateProcess`), named mutex creation, admin check. Tracked targets: `RobloxPlayerBeta.exe`, `RobloxCrashHandler.exe`, `RobloxPlayerLauncher.exe`. A `#[cfg(not(windows))]` stub keeps it compiling elsewhere.
- `mod h64` — handle64 discovery, Authenticode verification (via PowerShell `Get-AuthenticodeSignature`, checks signer is Microsoft), download, and the `Monitor` type with stop-flag + current-PID tracking so child processes are killed on shutdown. Also has a non-Windows stub.
- `mod afk` — Anti AFK monitor (inspired by evanovar/RobloxAccountManager): background thread waits `interval` minutes (or 15 s retry when no Roblox processes/windows or partial failure), finds the main visible window of each `RobloxPlayerBeta.exe` via `EnumWindows`, saves/restores `WINDOWPLACEMENT`, focuses it (`AttachThreadInput` + `BringWindowToTop`/`SetForegroundWindow`/`SetActiveWindow`/`SetFocus`), and sends synthetic input via `SendInput` (scan codes from `MapVirtualKeyW`, extended keys, `F1`–`F12`, single chars via `VkKeyScanW`, mouse buttons/scroll). For mouse actions it saves the cursor position, moves it to the center of the Roblox client area (`GetClientRect` + `ClientToScreen` + `SetCursorPos`, needs `Win32_Graphics_Gdi`) before sending input, and restores the cursor afterward. Ten seconds before each run (the last 10 s of the interval) it shows the `afk-tooltip` window near the cursor via `place_afk_tooltip` (transparent, frameless, always-on-top, skip-taskbar, non-focusable, `set_ignore_cursor_events(true)`, positioned with `AppHandle::cursor_position()` + `monitor_from_point()`/`primary_monitor()` clamped to `work_area()`, updated every 100 ms during the countdown). The countdown text is emitted to that window with the `afk-tooltip` event and exposed via `poll_afk_tooltip`; `hide_afk_tooltip` hides it when done/stopped. `Monitor` exposes `trigger()` (manual run via `Condvar`, skipping the countdown), `last_run()`, `countdown()`, and `stop()`/`Drop`. Has a non-Windows stub. `normalize_afk_key()` is shared with `Settings::sanitize()`.
- `mod updater` — in-app updates: PowerShell `Invoke-RestMethod` against the GitHub `releases/latest` API. Asset preference: **`Roblox Multi Instance.exe`** or **`Roblox.Multi.Instance.exe`** (GitHub stores asset names with dots — single exe, matches `mainBinaryName` in `tauri.conf.json`), fallback `-setup.exe`. Single-exe updates download to `%TEMP%`, then `replace_and_restart()` renames the running exe to `.old`, moves the new file into place, and relaunches (rolling back to `.old` if relaunch fails; `.old` is cleaned up on next startup). Installer fallback runs with `/S` (NSIS silent). `is_newer()` compares 3 numeric version parts. `run_ps` drains pipes on threads and enforces timeouts (45 s check, 300 s download); all PowerShell commands are `async` and run via `tauri::async_runtime::spawn_blocking`.
- `Settings` — serde struct with camelCase JSON (`#[serde(default)]` so older files still load), persisted to `%APPDATA%\Roblox-Multi\tauri-settings.json` atomically (temp file + rename); `sanitize()` clamps all values (`mode` dark/light, `lang` id/en, `method` default/handle64, accent must be `#rrggbb`, anti-AFK: `antiAfk`, `antiAfkKey` default `"w"`, `antiAfkPressCount` 1–10, `antiAfkInterval` 1–120 minutes). `killOnEnable` was retired (old files still load, key ignored).
- `enable_multi` (`enable_multi_blocking`) always force-closes every running Roblox process and waits until they are fully gone before holding the singleton markers (`win::force_close_roblox(ROBLOX_CLOSE_TIMEOUT)`, 8 s; returns `roblox_close_failed:<remaining>` on timeout). Method prerequisites are validated before killing anything; default-method mutex creation is retried (`MUTEX_CREATE_ATTEMPTS`) if Roblox was released late. `kill_all` is async and uses the same force-close helper.
- `AppState` — owns held mutex handles, the h64 monitor, the AFK monitor, cached signature verification keyed by file path+size+mtime, and the update asset kind. `cleanup_multi()` stops only the h64 monitor + mutexes (used by `disable_multi`, so Anti AFK keeps running); `cleanup()` also stops Anti AFK and runs on app exit (`RunEvent::ExitRequested`/`Exit`) and `Drop`.
- App data lives in `%APPDATA%\Roblox-Multi\` (`app_data_dir()`): `tauri-settings.json`, `handle64.exe`, `app.log` (rotated to `app.log.old` at 512 KiB via `log_event()`).
- Startup CLI args parsed once: `--page=`, `--lang=`, `--mode=`, `--accent=`, `--popover=`.
- All commands registered in `generate_handler!`: `get_startup`, `get_app_version`, `get_runtime_info`, `window_action`, `get_settings`, `save_settings`, `get_status`, `get_handle64_info`, `download_handle64`, `enable_multi`, `disable_multi`, `list_processes`, `kill_all`, `get_anti_afk_status`, `start_anti_afk`, `stop_anti_afk`, `trigger_anti_afk`, `poll_afk_tooltip`, `set_always_on_top`, `open_url`, `check_update`, `download_update`, `install_update`. `get_status` includes the process list (`processes`) so the UI polls with one process snapshot.
- `open_url` intentionally allows only `https://www.roblox.com`, `https://wearedevs.net`, and `https://trakteer.id` (exact host, HTTPS, no userinfo/port, validated with `tauri::Url` and opened via `ShellExecuteW`). `download_update` allows only `https://github.com/valency-studio/roblox-instance/...` and `https://objects.githubusercontent.com/...`, and downloaded payloads must pass `ensure_pe_file` (MZ header) before installation. Keep all restrictions.
- `src-tauri/tauri.conf.json` sets a strict CSP under `app.security.csp`; never set it back to `null`.
- Commands return `Result<_, String>`; errors surface to the UI as machine-readable codes (`admin_required`, `handle64_missing`, `handle64_untrusted`, `invalid_key`) or free-form messages.

## Frontend (ui/)

- No build step: edit `ui/app.js` / `ui/style.css` directly and run `npm run dev`.
- Tauri access is via `window.__TAURI__.core.invoke` (global Tauri enabled in `tauri.conf.json` with `withGlobalTauri: true`); there is no npm frontend dependency.
- Bilingual UI: all strings live in the `I18N` object in `app.js` under `id` (Indonesian, default) and `en` keys, referenced by `data-i18n` attributes. **When adding user-facing text, add both languages.** Comments in the source are a mix of Indonesian and English.
- Settings are loaded at boot (`get_settings` + `get_startup` startup-arg overrides) and saved via `save_settings`.
- Anti AFK card (`#afkCard` on its own view `#page-afk`, sidebar nav `data-page="afk"`): switch toggles `toggleAntiAfk()`, key capture (`afkTokenFromKeyEvent`, keyboard incl. Esc/Num Enter, mouse buttons incl. back/forward, wheel anywhere) updates `antiAfkKey`, stepper buttons and number inputs update press count/interval (1–10 / 1–120 via `commitAfkNumber`/`adjustAfkNumber`), trigger button calls `trigger_anti_afk`. Changes while running restart the backend monitor; `init()` auto-starts it when `antiAfk` is saved as on and resets the setting if the backend rejects it. All new strings exist in both `id` and `en`. Polling in `refresh()` is skipped while the window is hidden, runs on focus/visibilitychange, and `renderProcesses()` skips DOM rebuilds when data is unchanged.
- Accessibility/i18n: `applyLanguage()` translates `data-i18n`, `data-i18n-title` and `data-i18n-aria`; icon buttons, switches, dialogs and popovers carry `aria-label`/`aria-expanded`/`aria-checked`/`aria-current`/`aria-pressed`. The update modal traps Tab focus, closes on Escape/backdrop/`#updateClose`, and restores focus.
- `ui/tooltip.html` + `ui/tooltip.js` render the second window `afk-tooltip` (configured in `tauri.conf.json`; permission `core:event:default` in `src-tauri/capabilities/default.json`): it listens to the `afk-tooltip` event and falls back to polling `poll_afk_tooltip`, using the saved `lang` for the countdown text. `parse_startup()` accepts `--page=home|afk|settings|about`.

## Conventions

- Rust edition 2021; keep new Windows-specific code behind `#[cfg(windows)]` with a `#[cfg(not(windows))]` stub, matching the existing pattern.
- serde structs use `#[serde(rename_all = "camelCase")]` so Rust snake_case matches JS camelCase across the IPC boundary.
- Prefer editing `src-tauri/src/lib.rs` and the `ui/` files in place; the backend is deliberately one file.
- Don't enable `bundle.active` or add a frontend bundler unless asked — the app is intentionally bundler-free. CI passes `--bundles nsis` explicitly, so keep `bundle.active: false` in `tauri.conf.json`.
- Releases: bump `version` in `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, and `package.json` together and push to `main` — the action then releases `v<version>` automatically (skips when that tag already exists). The in-app updater compares its build version against GitHub release tags, so they must match.
- Verify changes with `npm run dev` (requires Rust toolchain + WebView2 on Windows), `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, and `node --check ui/app.js ui/tooltip.js`.