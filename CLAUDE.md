# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project overview

**Roblox Multi Instance** (v2.7.1) is a Windows desktop app built with Tauri 2 (Rust backend + WebView2 frontend) that lets the user run multiple Roblox Player instances at once. It is a single-crate project, and the backend is deliberately one file. Related docs: `README.md` (user overview, Indonesian), `ARCHITECTURE.md` (detailed backend/frontend architecture, Indonesian), `AGENTS.md` (agent-oriented conventions; keep it consistent with this file), `CHANGELOG.md`.

## Commands

```bash
npm install        # once; installs only the @tauri-apps/cli devDependency
npm run dev        # tauri dev — run the app (needs Rust toolchain + WebView2 on Windows)
npm run build      # tauri build
npx tauri build --bundles nsis   # what CI runs to produce the NSIS installer
cd src-tauri
cargo check                       # type-check the Rust backend
cargo test                        # unit tests (13 tests in src-tauri/src/lib.rs)
cargo clippy --all-targets -- -D warnings
cargo fmt --check
node --check ../ui/app.js ../ui/tooltip.js   # JS syntax check
```

There is no frontend test runner or linter (the frontend is intentionally bundler-free with no npm dependencies). Verify behavior by running the app with `npm run dev`, running `cargo test`, and checking `cargo clippy` / `cargo fmt --check` pass.

The frontend has **no build step**: `ui/` is plain static files (`index.html`, `app.js`, `style.css`, `tooltip.html`, `tooltip.js`) served directly by Tauri (`frontendDist: ../ui`), so edits are picked up without rebuilding JS. Edit `ui/app.js` / `ui/style.css` directly and run `npm run dev`.

CI: `.github/workflows/release.yml` builds the NSIS installer and publishes a GitHub release with an auto-generated changelog. It triggers on pushes to `main` (releases automatically when the app version changes and `v<version>` doesn't exist yet; skips otherwise), on `v*` tag pushes, and via `workflow_dispatch`. Dispatch/tag builds delete any existing release+tag for the resolved tag and recreate it. `.github/workflows/codeql.yml` runs CodeQL for Rust on pushes/PRs to `main` and weekly.

## Architecture

### Backend — `src-tauri/src/lib.rs` (crate `robolox-tauri`, entry `src/main.rs` → `robolox_tauri_lib::run()`)

Two multi-instance methods:

- **`default`** — the app holds named Windows mutexes `ROBLOX_singletonMutex` and `ROBLOX_singletonEvent` (`CreateMutexW`), so Roblox's singleton check fails and launches open additional windows. No admin rights. If the second mutex fails, the first handle is closed again.
- **`handle64`** — requires admin (`admin_required`), a Microsoft-signed `handle64.exe` from Sysinternals (`handle64_missing` / `handle64_untrusted`). A background monitor thread runs `handle64.exe -p <pid> -a` against each `RobloxPlayerBeta.exe` and force-closes (`-c <handle> -y`) any handle whose object name matches `ROBLOX_singletonEvent` / `ROBLOX_singletonMutex`. `handle64.exe` is fetched on demand into `%APPDATA%\Roblox-Multi\` and verified via PowerShell `Get-AuthenticodeSignature` (signer must be Microsoft Corporation); verification is cached by path+size+mtime.

Modules inside `lib.rs`:

- `mod win` — Win32 helpers via `windows-sys 0.59`: process listing (`CreateToolhelp32Snapshot`/`Process32FirstW`/`NextW`) for `RobloxPlayerBeta.exe`, `RobloxCrashHandler.exe`, `RobloxPlayerLauncher.exe`; `TerminateProcess`; named mutex creation; `is_admin()` via `CheckTokenMembership`; non-Windows stub.
- `mod h64` — handle64 discovery (`%APPDATA%\Roblox-Multi\`, then next to the exe), signature verification, download, and `Monitor` with stop flag + current-PID tracking so child `handle64.exe` processes are killed on shutdown; non-Windows stub.
- `mod afk` — Anti AFK monitor. Background thread waits `interval` minutes (or retries every 15 s when no Roblox processes/windows or partial failure). Finds the main visible window of each `RobloxPlayerBeta.exe` via `EnumWindows`, saves/restores `WINDOWPLACEMENT`, focuses it (`AttachThreadInput` + `BringWindowToTop`/`SetForegroundWindow`/`SetActiveWindow`/`SetFocus`), and sends synthetic input via `SendInput` (scan codes via `MapVirtualKeyW`; `F1`–`F12`, single chars via `VkKeyScanW`, special keys, mouse buttons/scroll). For mouse actions it saves the cursor position, moves it to the center of the Roblox client area (`GetClientRect` + `ClientToScreen` + `SetCursorPos`) and restores it afterward. Ten seconds before each run it shows the `afk-tooltip` window near the cursor via `place_afk_tooltip` (transparent, frameless, always-on-top, skip-taskbar, non-focusable, `set_ignore_cursor_events(true)`, positioned with `AppHandle::cursor_position()` + `monitor_from_point()`/`primary_monitor()` clamped to `work_area()`, updated every 100 ms); countdown text is emitted as the `afk-tooltip` event and also exposed via `poll_afk_tooltip`. `hide_afk_tooltip` hides it. `Monitor` exposes `trigger()` (manual run via `Condvar`, skipping the countdown), `last_run()`, `countdown()`, `stop()`/`Drop`. `normalize_afk_key()` is shared with `Settings::sanitize()`. Non-Windows stub.
- `mod updater` — in-app updates via PowerShell `Invoke-RestMethod` against the GitHub `releases/latest` API (`valency-studio/Roblox-Instance`). Asset preference: **`Roblox Multi Instance.exe`** (single exe — matches `mainBinaryName` in `tauri.conf.json`), fallback `-setup.exe`. Single-exe updates download to `%TEMP%`, then `replace_and_restart()` renames the running exe to `.old`, moves the new file into place, and relaunches (`.old` is cleaned up on next startup by `cleanup_old_exe()`). Installer fallback runs with `/S` (NSIS silent). `is_newer()` compares 3 numeric version parts.

Also in `lib.rs`:

- `app_data_dir()` = `%APPDATA%\Roblox-Multi`; `log_event()` appends to `app.log` (rotated to `app.log.old` at 512 KiB; failures are ignored). Logged events: app start, multi-instance enable/disable, handle64 download failure, update download/install failure, rejected `open_url`/`download_update`, Anti AFK start failure.
- Strict URL gates: `is_allowed_open_url` (must parse as `https`, no userinfo/port, host exactly `www.roblox.com`, `wearedevs.net`, or `trakteer.id`) and `is_allowed_update_url` (`https`, no userinfo/port, `github.com/valency-studio/roblox-instance/...` or `objects.githubusercontent.com`). `win::shell_open` uses `ShellExecuteW` (never `cmd /C start`).
- Asset classification: `is_portable_exe_name` matches both `Roblox Multi Instance.exe` and `Roblox.Multi.Instance.exe` (GitHub converts spaces to dots on upload); `url_file_name` strips query/fragment and percent-decodes; `asset_kind` returns `"exe"` for the portable exe and `"installer"` otherwise. `updater::fetch_latest` selects the portable exe first (both spellings), then `*-setup.exe`, then any other exe.
- `ensure_pe_file` rejects downloaded update payloads that do not start with `MZ`; it runs before installing and before tearing down monitors.
- Blocking PowerShell work runs off the IPC thread via `tauri::async_runtime::spawn_blocking`; `updater::run_ps` drains pipes on threads, enforces timeouts (45 s check, 300 s download), and kills hung processes.

Data and state:

- `Settings` — serde struct with camelCase JSON (`#[serde(default)]` so older files still load), persisted to `%APPDATA%\Roblox-Multi\tauri-settings.json` atomically (temp file + rename). Defaults: mode `dark`, accent `#10b981`, lang `id`, method `default`, autoEnable false, confirmKill true, alwaysOnTop false, antiAfk false, antiAfkKey `w`, antiAfkPressCount 1, antiAfkInterval 10. `sanitize()` clamps all values: mode dark/light, lang id/en, method default/handle64, accent must be `#rrggbb`, antiAfkPressCount 1–10, antiAfkInterval 1–120. The old `killOnEnable` key was retired (ignored if present): `enable_multi` now always force-closes Roblox first.
- `enable_multi_blocking` — validates the chosen method (admin/handle64/exe/signature for handle64) **before** killing anything, then calls `close_roblox_before_enable()` → `win::force_close_roblox(ROBLOX_CLOSE_TIMEOUT)` (8 s): repeatedly terminates every tracked Roblox process and re-lists until none remain, because `TerminateProcess` is asynchronous and Roblox's `ROBLOX_singletonEvent` Event object stays alive until the process fully exits (creating a `ROBLOX_singletonEvent` mutex while it exists fails with `ERROR_INVALID_HANDLE`). Returns error code `roblox_close_failed:<remaining>` if processes survive the timeout. For the default method, mutex creation is retried up to `MUTEX_CREATE_ATTEMPTS` (4) times, re-closing Roblox between attempts if it reappears. `kill_all` uses the same `force_close_roblox` and is async. The frontend shows a "closing Roblox…" toast while the command runs and maps `roblox_close_failed:<n>` to `err.closeFailed`.
- `AppState` — owns held mutex handles, the h64 monitor, the AFK monitor, cached signature verification, and update asset kind. `cleanup_multi()` stops only the h64 monitor + mutexes (used by `disable_multi`); `cleanup()` also stops Anti AFK and runs on `RunEvent::ExitRequested`/`Exit` and `AppState::drop`.
- Startup CLI args are parsed once (`parse_startup`): `--page=home|afk|settings|about`, `--lang=`, `--mode=`, `--accent=`, `--popover=accent|lang`.
- Main window close exits the app even though the `afk-tooltip` window exists (`on_window_event` → `app_handle().exit(0)`).
- `get_status` returns a `Report` with `killed`, `failed`, `held`, `instances`, `active`, `method`, `antiAfkRunning`, and `processes` (one Win32 snapshot per poll). `enable_multi(method)` takes only `method` (no `kill` flag); `kill_all` is async and returns `Result<Report, String>`.

All Tauri commands registered in `generate_handler!`: `get_startup`, `get_app_version`, `get_runtime_info`, `window_action`, `get_settings`, `save_settings`, `get_status`, `get_handle64_info`, `download_handle64`, `enable_multi`, `disable_multi`, `list_processes`, `kill_all`, `get_anti_afk_status`, `start_anti_afk`, `stop_anti_afk`, `trigger_anti_afk`, `poll_afk_tooltip`, `set_always_on_top`, `open_url`, `check_update`, `download_update`, `install_update`.

Commands return `Result<_, String>`; errors surface to the UI as machine-readable codes (`admin_required`, `handle64_missing`, `handle64_untrusted`, `invalid_key`) or free-form messages.

`open_url` intentionally allowlists only `https://www.roblox.com`, `https://wearedevs.net`, and `https://trakteer.id`; `download_update` only allows GitHub URLs (`https://github.com/`, `https://objects.githubusercontent.com/`) — keep all restrictions.

### Frontend — `ui/`

- No framework and no npm frontend dependencies. Tauri access is via `window.__TAURI__.core.invoke` (global Tauri enabled with `withGlobalTauri: true` in `tauri.conf.json`).
- `ui/index.html` — one page: SVG icon sprite (`.sprite`, hidden via CSS, not inline style), sidebar nav, and four views: `#page-home`, `#page-afk`, `#page-settings`, `#page-about`. Frameless window with its own minimize/pin/close buttons (via `window_action`). Interactive elements carry `aria-*` attributes driven by `app.js` (`data-i18n-aria` is translated in `applyLanguage()` along with `data-i18n` and `data-i18n-title`).
- `ui/app.js` — the single `state` object, `I18N` dictionary, render functions, and all `invoke()` calls. `init()` on `DOMContentLoaded` loads `get_settings`, overrides with `get_startup`, binds events, renders, then polls `refresh()` every 2 seconds (`get_status` + `get_anti_afk_status`); polling is skipped while `document.hidden` and runs immediately on focus/visibilitychange. `refresh(force)` uses `status.processes` (no separate `list_processes` call). `renderProcesses()` caches a signature to skip identical DOM rebuilds and supports expanding beyond 5 processes (`state.processesExpanded`). Auto-checks for updates ~2.5 s after boot (silent unless newer); auto-enables multi-instance if `autoEnable`; auto-starts Anti AFK if `antiAfk` is on (resets the saved setting if the backend rejects it). `save_settings` is debounced via `saveSettings()`; `flushSettings()` is awaited before the window closes. Anti AFK UI: switch (`toggleAntiAfk`), key capture (`afkTokenFromKeyEvent`: keyboard incl. Esc/Num Enter, mouse buttons incl. back/forward, wheel anywhere), stepper + number inputs for press count/interval (`commitAfkNumber` / `adjustAfkNumber`), trigger button (`trigger_anti_afk`). Changes while running restart the backend monitor (`state.afkBusy` prevents re-entry). Update modal: `showUpdateModal()`/`closeUpdateModal()` with focus trap, Escape/backdrop/close-button handling and `state.updateBusy` locking.
- `ui/style.css` — documented design system (tokens, light + dark palettes, components per view). `applyMode()`/`applyAccent()` inject mode and accent color; `luminance()` computes readable foreground for accent; `.power-card.is-active` highlights the enabled state; sidebar auto-collapses below 900 px; `prefers-reduced-motion` disables animations.
- `ui/tooltip.html` + `ui/tooltip.js` — the second window `afk-tooltip` (configured in `tauri.conf.json`; `core:event:default` capability in `src-tauri/capabilities/default.json`). Listens to the `afk-tooltip` event and falls back to polling `poll_afk_tooltip`, uses saved `lang` for countdown text and `mode` for the theme, renders a countdown progress bar via the `--progress` CSS variable, and hides when countdown is 0.

Bilingual UI: all strings live in the `I18N` object in `app.js` under `id` (Indonesian, default) and `en`, referenced by `data-i18n` attributes (and `I18N` in `tooltip.js`). **When adding user-facing text, add both languages.** Comments in the source are a mix of Indonesian and English.

Security config: `src-tauri/tauri.conf.json` sets a strict `app.security.csp` (`default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self'; connect-src 'self' ipc: http://ipc.localhost; object-src 'none'; base-uri 'self'; frame-ancestors 'none'`). Don't set it back to `null`.

## Conventions

- Rust edition 2021. Keep new Windows-specific code behind `#[cfg(windows)]` with a `#[cfg(not(windows))]` stub, matching the existing pattern.
- serde structs use `#[serde(rename_all = "camelCase")]` so Rust snake_case matches JS camelCase across the IPC boundary.
- Prefer editing `src-tauri/src/lib.rs` and the `ui/` files in place; the backend is deliberately one file.
- Don't enable `bundle.active` or add a frontend bundler unless asked — the app is intentionally bundler-free. CI passes `--bundles nsis` explicitly, so keep `bundle.active: false` in `tauri.conf.json`.
- Releases: bump `version` in `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, and `package.json` together and push to `main` — the action then releases `v<version>` automatically (skips when that tag already exists). The in-app updater compares its build version against GitHub release tags, so they must match. Do not bump versions casually in a PR, since version = release trigger.
- Verify changes with `npm run dev`, `cargo check`, `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, and `node --check ui/app.js ui/tooltip.js`.
- Never weaken the URL allowlists, the CSP, the handle64 Authenticode verification, or the PE check on downloaded updates.
- Diagnostic log lives at `%APPDATA%\Roblox-Multi\app.log`; use `log_event()` for new lifecycle/error events (never log secrets or full URLs from untrusted input without reason).
