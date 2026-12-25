# AGENTS.md

Guidance for coding agents working in this repository.

## Project overview

**Roblox Multi Instance** — a Windows desktop app (Tauri 2) that lets the user run multiple Roblox Player instances simultaneously. Version 2.6.0.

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

There are no tests and no linters. CI is a single GitHub Action (`.github/workflows/release.yml`) that builds the NSIS installer and publishes a GitHub release with an auto-generated changelog. It triggers on pushes to `main` (releases automatically when the app version changes and `v<version>` doesn't exist yet), on `v*` tag pushes, and via workflow_dispatch. Dispatch/tag builds delete any existing release+tag for the resolved tag and recreate it.

## Backend (src-tauri/src/lib.rs)

- `mod win` — Windows-only Win32 helpers via `windows-sys 0.59`: process listing/killing (`CreateToolhelp32Snapshot`, `TerminateProcess`), named mutex creation, admin check. Tracked targets: `RobloxPlayerBeta.exe`, `RobloxCrashHandler.exe`, `RobloxPlayerLauncher.exe`. A `#[cfg(not(windows))]` stub keeps it compiling elsewhere.
- `mod h64` — handle64 discovery, Authenticode verification (via PowerShell `Get-AuthenticodeSignature`, checks signer is Microsoft), download, and the `Monitor` type with stop-flag + current-PID tracking so child processes are killed on shutdown. Also has a non-Windows stub.
- `mod afk` — Anti AFK monitor (inspired by evanovar/RobloxAccountManager): background thread waits `interval` minutes (or 15 s retry when no Roblox processes/windows or partial failure), finds the main visible window of each `RobloxPlayerBeta.exe` via `EnumWindows`, saves/restores `WINDOWPLACEMENT`, focuses it (`AttachThreadInput` + `BringWindowToTop`/`SetForegroundWindow`/`SetActiveWindow`/`SetFocus`), and sends synthetic input via `SendInput` (scan codes from `MapVirtualKeyW`, extended keys, `F1`–`F12`, single chars via `VkKeyScanW`, mouse buttons/scroll). For mouse actions it saves the cursor position, moves it to the center of the Roblox client area (`GetClientRect` + `ClientToScreen` + `SetCursorPos`, needs `Win32_Graphics_Gdi`) before sending input, and restores the cursor afterward. Ten seconds before each run (the last 10 s of the interval) it shows the `afk-tooltip` window near the cursor via `place_afk_tooltip` (transparent, frameless, always-on-top, skip-taskbar, non-focusable, `set_ignore_cursor_events(true)`, positioned with `AppHandle::cursor_position()` + `monitor_from_point()`/`primary_monitor()` clamped to `work_area()`, updated every 100 ms during the countdown). The countdown text is emitted to that window with the `afk-tooltip` event and exposed via `poll_afk_tooltip`; `hide_afk_tooltip` hides it when done/stopped. `Monitor` exposes `trigger()` (manual run via `Condvar`, skipping the countdown), `last_run()`, `countdown()`, and `stop()`/`Drop`. Has a non-Windows stub. `normalize_afk_key()` is shared with `Settings::sanitize()`.
- `mod updater` — in-app updates: PowerShell `Invoke-RestMethod` against the GitHub `releases/latest` API. Asset preference: **`Roblox Multi Instance.exe`** (single exe — matches `mainBinaryName` in `tauri.conf.json`), fallback `-setup.exe`. Single-exe updates download to `%TEMP%`, then `replace_and_restart()` renames the running exe to `.old`, moves the new file into place, and relaunches (`.old` is cleaned up on next startup). Installer fallback runs with `/S` (NSIS silent). `is_newer()` compares 3 numeric version parts. `download_update` allowlists only GitHub URLs.
- `Settings` — serde struct with camelCase JSON (`#[serde(default)]` so older files still load), persisted to `%APPDATA%\Roblox-Multi\tauri-settings.json`; `sanitize()` clamps all values (`mode` dark/light, `lang` id/en, `method` default/handle64, accent must be `#rrggbb`, anti-AFK: `antiAfk`, `antiAfkKey` default `"w"`, `antiAfkPressCount` 1–10, `antiAfkInterval` 1–120 minutes).
- `AppState` — owns held mutex handles, the h64 monitor, the AFK monitor, and a cached signature-verification keyed by file path+size+mtime. Cleaned up on app exit (`RunEvent::ExitRequested`/`Exit`).
- Startup CLI args parsed once: `--page=`, `--lang=`, `--mode=`, `--accent=`, `--popover=`.
- All commands registered in `generate_handler!`: `get_startup`, `get_app_version`, `get_runtime_info`, `window_action`, `get_settings`, `save_settings`, `get_status`, `get_handle64_info`, `download_handle64`, `enable_multi`, `disable_multi`, `list_processes`, `kill_all`, `get_anti_afk_status`, `start_anti_afk`, `stop_anti_afk`, `trigger_anti_afk`, `poll_afk_tooltip`, `set_always_on_top`, `open_url`, `check_update`, `download_update`, `install_update`.
- `open_url` intentionally allowlists only `https://www.roblox.com`, `https://wearedevs.net`, and `https://trakteer.id`; `download_update` only GitHub URLs — keep all restrictions.
- Commands return `Result<_, String>`; errors surface to the UI as machine-readable codes (`admin_required`, `handle64_missing`, `handle64_untrusted`, `invalid_key`) or free-form messages.

## Frontend (ui/)

- No build step: edit `ui/app.js` / `ui/style.css` directly and run `npm run dev`.
- Tauri access is via `window.__TAURI__.core.invoke` (global Tauri enabled in `tauri.conf.json` with `withGlobalTauri: true`); there is no npm frontend dependency.
- Bilingual UI: all strings live in the `I18N` object in `app.js` under `id` (Indonesian, default) and `en` keys, referenced by `data-i18n` attributes. **When adding user-facing text, add both languages.** Comments in the source are a mix of Indonesian and English.
- Settings are loaded at boot (`get_settings` + `get_startup` startup-arg overrides) and saved via `save_settings`.
- Anti AFK card (`#afkCard` on its own view `#page-afk`, sidebar nav `data-page="afk"`): switch toggles `toggleAntiAfk()`, key capture (`afkTokenFromKeyEvent`, click/mouse/wheel) updates `antiAfkKey`, number inputs update press count/interval (1–10 / 1–120), trigger button calls `trigger_anti_afk`. Changes while running restart the backend monitor; `init()` auto-starts it when `antiAfk` is saved as on. All new strings exist in both `id` and `en`.
- `ui/tooltip.html` + `ui/tooltip.js` render the second window `afk-tooltip` (configured in `tauri.conf.json`; permission `core:event:default` in `src-tauri/capabilities/default.json`): it listens to the `afk-tooltip` event and falls back to polling `poll_afk_tooltip`, using the saved `lang` for the countdown text. `parse_startup()` accepts `--page=home|afk|settings|about`.

## Conventions

- Rust edition 2021; keep new Windows-specific code behind `#[cfg(windows)]` with a `#[cfg(not(windows))]` stub, matching the existing pattern.
- serde structs use `#[serde(rename_all = "camelCase")]` so Rust snake_case matches JS camelCase across the IPC boundary.
- Prefer editing `src-tauri/src/lib.rs` and the `ui/` files in place; the backend is deliberately one file.
- Don't enable `bundle.active` or add a frontend bundler unless asked — the app is intentionally bundler-free. CI passes `--bundles nsis` explicitly, so keep `bundle.active: false` in `tauri.conf.json`.
- Releases: bump `version` in `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, and `package.json` together and push to `main` — the action then releases `v<version>` automatically (skips when that tag already exists). The in-app updater compares its build version against GitHub release tags, so they must match.
- Verify changes with `npm run dev` (requires Rust toolchain + WebView2 on Windows); there is no automated test suite.