# Changelog

## v2.7.1

### Fixed

- **Turning on Multi-Instance while Roblox is already running no longer fails with
  "The handle is invalid" (`CreateMutexW(ROBLOX_singletonEvent)`).** The old code called
  `TerminateProcess` and immediately tried to create the singleton mutexes. Because
  `TerminateProcess` is asynchronous, Roblox's `ROBLOX_singletonEvent` event object was
  still alive at that moment, and creating a mutex with the same name fails with
  `ERROR_INVALID_HANDLE`.
  - `win::force_close_roblox(timeout)` now terminates every tracked Roblox process and
    keeps re-checking until none remain (up to 8 seconds) before anything else happens.
  - `enable_multi` always force-closes all running Roblox processes before enabling, for
    both the Default and Handle64 methods. If processes still remain after the timeout, the
    UI reports `Gagal menutup N proses Roblox…` / `Could not close N Roblox process(es)…`
    instead of a generic error.
  - Method prerequisites (admin rights, handle64 file, Microsoft signature) are checked
    **before** closing Roblox, so a method that cannot start does not kill a running game.
  - Default-method mutex creation is retried up to 4 times, re-closing Roblox and waiting
    between attempts if a Roblox process reappears late.
  - `kill_all` uses the same force-close-and-wait routine and runs off the IPC thread.
- **The "Close Roblox processes when turning on" setting was removed** because the behavior
  is now mandatory (existing `killOnEnable` values in saved settings are ignored). The
  Settings page shows an informational row explaining that Roblox is always closed when
  Multi-Instance is turned on.

## v2.7.0

### Fixed

- **In-app updater now picks the portable `Roblox Multi Instance.exe`.** GitHub stores
  release asset names with dots (`Roblox.Multi.Instance.exe`), so the old exact-name match
  never succeeded and every update fell back to the NSIS installer. Asset matching now
  accepts both spellings, and asset classification ignores query strings and
  percent-encoding.
- **Security: `open_url` and `download_update` use strict URL parsing** instead of string
  prefixes. `https://www.roblox.com.evil.example`, `https://github.com.evil.example/...`,
  ports, userinfo and `https://www.roblox.com&calc.exe` are rejected. Update downloads are
  limited to `github.com/valency-studio/roblox-instance/...` and
  `objects.githubusercontent.com`.
- **Security: URLs and installers are opened through Win32 `ShellExecuteW`** instead of
  `cmd /C start`, removing shell-metacharacter parsing.
- **Security: downloaded update payloads are validated as Windows executables (MZ header)**
  before installation, and validation happens before monitors are torn down.
- **Security: Content Security Policy enabled** in `tauri.conf.json` (was `null`).
- **Disabling multi-instance no longer stops Anti AFK.** They are independent features.
- **Settings are saved atomically** (temp file + rename), so an interrupted write cannot
  corrupt `tauri-settings.json`.
- **Update rollback:** if relaunching the newly installed portable exe fails, the previous
  exe is restored instead of leaving a broken install.
- **UI no longer freezes during update checks, downloads or handle64 signature verification.**
  These commands now run off the IPC thread; PowerShell calls time out (45 s check, 300 s
  download).
- **Anti AFK key capture** now supports `Esc`, Num Enter, mouse back/forward buttons and
  wheel capture anywhere while recording. Escape no longer cancels recording (it is a valid
  bindable key); clicking outside cancels.
- **Shifted symbols** (e.g. `!`) now send the correct modifier state via `SendInput`.
- **Anti AFK startup failure** now resets the saved switch instead of showing "on" while the
  backend is stopped.
- **Processing list** can be expanded to show all processes instead of hiding entries
  beyond the first five.
- `cargo fmt` and `cargo clippy --all-targets -- -D warnings` are clean; the clippy
  `manual_pattern_char_comparison` warning is resolved.

### Added

- **Diagnostic log** at `%APPDATA%\Roblox-Multi\app.log` (rotated to `app.log.old` at
  512 KiB) recording startup, multi-instance enable/disable, handle64 download,
  update download/install and URL rejections.
- **13 Rust unit tests** covering AFK key normalization/validation, settings defaults and
  sanitization, camelCase JSON compatibility, version comparison, URL filename parsing,
  strict URL allowlists, portable exe name matching, update asset classification, PE magic
  validation and the handle64 output parser.
- **`get_status` now includes the process list**, so each UI poll uses a single process
  enumeration and two IPC calls instead of three.
- **UI improvements:** accessible labels for icon buttons, switches, dialogs and popovers
  (`aria-label`, `aria-expanded`, `aria-checked`, `aria-current`, `aria-pressed`);
  update dialog focus trap, Escape/backdrop close and close button; keyboard-accessible
  stepper controls for Anti AFK press count and interval; busy states for multi-instance
  toggle, Anti AFK switch, update check and update install; process list empty state with
  icon; tooltip countdown progress bar that follows the app theme and language.
- **Design system refresh** across all views (new tokens, layered surfaces, active power-card
  styling, refined buttons/inputs/pills/popovers/toast/modal), automatic icon-sidebar
  layout below 900 px, and `prefers-reduced-motion` support.
- Project guidance document `CLAUDE.md` (agent quick reference).

### Changed

- `window_action` (minimize/close/drag) is restricted to the `main` window; the hidden
  `afk-tooltip` window can no longer control the main window.

- Settings changes are flushed before the window closes, so a quick close right after a
  toggle no longer loses the setting.
- Polling pauses while the window is hidden and refreshes immediately on focus.
- Stale `v2.1.0` placeholder in the sidebar replaced with `v—` until the real version loads;
  the About blurb now follows the selected language; Default method description mentions both
  mutexes (`ROBLOX_singletonMutex` and `ROBLOX_singletonEvent`).
- Update modal copy now refers to "updates" rather than "installer" only.
