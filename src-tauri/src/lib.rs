use std::path::PathBuf;
use std::sync::Mutex as StdMutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::{Manager, State, WebviewWindow};

// ---------------------------------------------------------------------------
// App data directory, logging, and shared constants
// ---------------------------------------------------------------------------

const APP_DIR_NAME: &str = "Roblox-Multi";
const LOG_FILE_NAME: &str = "app.log";
const LOG_MAX_BYTES: u64 = 512 * 1024;
const APP_EXE_NAME: &str = "Roblox Multi Instance.exe";
/// How long we wait for Roblox processes to fully exit after termination.
const ROBLOX_CLOSE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(8);
/// How many times we retry creating the singleton mutexes while Roblox may
/// still be finishing its shutdown.
const MUTEX_CREATE_ATTEMPTS: u32 = 4;

fn app_data_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    base.join(APP_DIR_NAME)
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Append a line to `%APPDATA%\Roblox-Multi\app.log`, rotating at 512 KiB.
/// Logging must never affect app behavior, so every failure is ignored.
fn log_event(message: &str) {
    let dir = app_data_dir();
    let path = dir.join(LOG_FILE_NAME);
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    if std::fs::metadata(&path)
        .map(|m| m.len() > LOG_MAX_BYTES)
        .unwrap_or(false)
    {
        let old = dir.join(format!("{LOG_FILE_NAME}.old"));
        let _ = std::fs::remove_file(&old);
        let _ = std::fs::rename(&path, &old);
    }
    let clean = message.replace(['\r', '\n'], " ");
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        use std::io::Write;
        let _ = writeln!(file, "[{}] {}", unix_now(), clean);
    }
}

/// GitHub replaces spaces in release asset names with dots, so the portable
/// executable may arrive as either spelling.
fn is_portable_exe_name(name: &str) -> bool {
    let n = name.trim().to_ascii_lowercase();
    let spaced = APP_EXE_NAME.to_ascii_lowercase();
    n == spaced || n == spaced.replace(' ', ".")
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok();
            if let Some(v) = hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// File name of a URL path, ignoring query/fragment and percent-encoding.
fn url_file_name(url: &str) -> String {
    let trimmed = url.split(['?', '#']).next().unwrap_or(url);
    let last = trimmed.rsplit(['/', '\\']).next().unwrap_or("");
    percent_decode(last)
}

fn asset_kind(url: &str) -> &'static str {
    if is_portable_exe_name(&url_file_name(url)) {
        "exe"
    } else {
        "installer"
    }
}

fn is_allowed_open_url(raw: &str) -> bool {
    let Ok(url) = tauri::Url::parse(raw) else {
        return false;
    };
    if url.scheme() != "https" {
        return false;
    }
    if !url.username().is_empty() || url.password().is_some() || url.port().is_some() {
        return false;
    }
    matches!(
        url.host_str(),
        Some("www.roblox.com") | Some("wearedevs.net") | Some("trakteer.id")
    )
}

fn is_allowed_update_url(raw: &str) -> bool {
    let Ok(url) = tauri::Url::parse(raw) else {
        return false;
    };
    if url.scheme() != "https" {
        return false;
    }
    if !url.username().is_empty() || url.password().is_some() || url.port().is_some() {
        return false;
    }
    match url.host_str() {
        Some("github.com") => url
            .path()
            .to_ascii_lowercase()
            .starts_with("/valency-studio/roblox-instance/"),
        Some("objects.githubusercontent.com") => true,
        _ => false,
    }
}

// ---------------------------------------------------------------------------
// Windows API
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod win {
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::Threading::{
        CreateMutexW, OpenProcess, TerminateProcess, PROCESS_TERMINATE,
    };
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// Open a file/URL through the Win32 shell instead of `cmd /C start`,
    /// avoiding shell metacharacter parsing and console flashes.
    pub fn shell_open(file: &str, params: Option<&str>) -> Result<(), String> {
        let operation = wide("open");
        let file_w = wide(file);
        let params_w = params.map(wide);
        let params_ptr = params_w
            .as_ref()
            .map(|p| p.as_ptr())
            .unwrap_or(std::ptr::null());
        let result = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                operation.as_ptr(),
                file_w.as_ptr(),
                params_ptr,
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        } as isize;
        if result > 32 {
            Ok(())
        } else {
            Err(format!("ShellExecuteW failed ({result})"))
        }
    }

    pub fn create_named_mutex(name: &str) -> Result<isize, String> {
        let w = wide(name);
        unsafe {
            let h = CreateMutexW(std::ptr::null(), 1, w.as_ptr());
            if h.is_null() {
                Err(format!(
                    "CreateMutexW({name}): {}",
                    std::io::Error::last_os_error()
                ))
            } else {
                Ok(h as isize)
            }
        }
    }

    pub fn close_handle(h: isize) {
        unsafe {
            CloseHandle(h as HANDLE);
        }
    }

    pub fn is_admin() -> bool {
        use windows_sys::Win32::Foundation::BOOL;
        use windows_sys::Win32::Security::{
            AllocateAndInitializeSid, CheckTokenMembership, FreeSid, SECURITY_NT_AUTHORITY,
        };
        unsafe {
            let mut sid = std::ptr::null_mut();
            // SECURITY_BUILTIN_DOMAIN_RID (32) + DOMAIN_ALIAS_RID_ADMINS (544)
            if AllocateAndInitializeSid(
                &SECURITY_NT_AUTHORITY,
                2,
                32,
                544,
                0,
                0,
                0,
                0,
                0,
                0,
                &mut sid,
            ) == 0
            {
                return false;
            }
            let mut member: BOOL = 0;
            let ok = CheckTokenMembership(std::ptr::null_mut(), sid, &mut member);
            FreeSid(sid);
            ok != 0 && member != 0
        }
    }

    pub struct ProcInfo {
        pub pid: u32,
        pub name: String,
    }

    pub const TARGETS: [&str; 3] = [
        "RobloxPlayerBeta.exe",
        "RobloxCrashHandler.exe",
        "RobloxPlayerLauncher.exe",
    ];

    pub fn list_roblox_processes() -> Vec<ProcInfo> {
        let mut out = Vec::new();
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap == INVALID_HANDLE_VALUE || snap.is_null() {
                return out;
            }
            let mut pe: PROCESSENTRY32W = std::mem::zeroed();
            pe.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            if Process32FirstW(snap, &mut pe) != 0 {
                loop {
                    let end = pe
                        .szExeFile
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(pe.szExeFile.len());
                    let name = String::from_utf16_lossy(&pe.szExeFile[..end]);
                    if TARGETS
                        .iter()
                        .any(|t| t.eq_ignore_ascii_case(name.as_str()))
                    {
                        out.push(ProcInfo {
                            pid: pe.th32ProcessID,
                            name,
                        });
                    }
                    if Process32NextW(snap, &mut pe) == 0 {
                        break;
                    }
                }
            }
            CloseHandle(snap);
        }
        out
    }

    /// Force-close every tracked Roblox process and wait until none remain.
    ///
    /// `TerminateProcess` is asynchronous: the target's handles (including the
    /// `ROBLOX_singletonEvent` event and `ROBLOX_singletonMutex` mutex) stay
    /// alive until the process has fully exited. Creating our own singleton
    /// objects while Roblox is still tearing down fails with
    /// `ERROR_INVALID_HANDLE` ("The handle is invalid") because the name is
    /// already taken by Roblox's event object. So we keep terminating and
    /// re-listing until the snapshot is empty or `timeout` expires.
    ///
    /// Returns `(unique processes terminated, processes still running)`.
    pub fn force_close_roblox(timeout: std::time::Duration) -> (u32, u32) {
        use std::collections::HashSet;
        use std::time::Instant;

        let deadline = Instant::now() + timeout;
        let mut terminated: HashSet<u32> = HashSet::new();
        loop {
            let procs = list_roblox_processes();
            if procs.is_empty() {
                return (terminated.len() as u32, 0);
            }
            for p in &procs {
                if terminate_pid(p.pid) {
                    terminated.insert(p.pid);
                }
            }
            if Instant::now() >= deadline {
                let remaining = list_roblox_processes().len() as u32;
                return (terminated.len() as u32, remaining);
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }

    pub fn terminate_pid(pid: u32) -> bool {
        if pid == 0 {
            return false;
        }
        unsafe {
            let h = OpenProcess(PROCESS_TERMINATE, 0, pid);
            if h.is_null() {
                return false;
            }
            let ok = TerminateProcess(h, 1);
            CloseHandle(h);
            ok != 0
        }
    }
}

#[cfg(not(windows))]
mod win {
    pub struct ProcInfo {
        pub pid: u32,
        pub name: String,
    }
    pub fn list_roblox_processes() -> Vec<ProcInfo> {
        Vec::new()
    }
    pub fn force_close_roblox(_timeout: std::time::Duration) -> (u32, u32) {
        (0, 0)
    }
    pub fn terminate_pid(_pid: u32) -> bool {
        false
    }
    pub fn create_named_mutex(_name: &str) -> Result<isize, String> {
        Err("Windows only".into())
    }
    pub fn close_handle(_h: isize) {}
    pub fn is_admin() -> bool {
        false
    }
    pub fn shell_open(_file: &str, _params: Option<&str>) -> Result<(), String> {
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Handle64 (Sysinternals) untuk metode multi-instance kedua
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod h64 {
    use std::os::windows::process::CommandExt;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
    use std::sync::Arc;
    use std::thread::JoinHandle;
    use std::time::Duration;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    pub fn find_handle64() -> Option<PathBuf> {
        let mut candidates = vec![super::app_data_dir().join("handle64.exe")];
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                candidates.push(dir.join("handle64.exe"));
                candidates.push(dir.join("handle").join("handle64.exe"));
            }
        }
        candidates.into_iter().find(|p| p.is_file())
    }

    pub fn verify_signature(path: &Path) -> bool {
        let escaped = path.to_string_lossy().replace('\'', "''");
        let ps = format!(
            "$s = Get-AuthenticodeSignature -FilePath '{escaped}'; if ($s.Status -eq 'Valid' -and $s.SignerCertificate -and $s.SignerCertificate.Subject -match 'O=Microsoft Corporation') {{ exit 0 }} else {{ exit 1 }}"
        );
        let mut cmd = Command::new("powershell");
        cmd.args(["-NoProfile", "-NonInteractive", "-Command", &ps]);
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }

    const DOWNLOAD_SCRIPT: &str = r#"$ErrorActionPreference = 'Stop'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$dest = $env:ROBOLOX_H64_DEST
$tmp = Join-Path $env:TEMP ('robolox_h64_' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $tmp | Out-Null
try {
  $zip = Join-Path $tmp 'Handle.zip'
  Invoke-WebRequest -Uri 'https://download.sysinternals.com/files/Handle.zip' -OutFile $zip -UseBasicParsing
  Expand-Archive -Path $zip -DestinationPath $tmp -Force
  $exe = Join-Path $tmp 'handle64.exe'
  if (-not (Test-Path -LiteralPath $exe)) { throw 'handle64.exe not found in archive' }
  $sig = Get-AuthenticodeSignature -FilePath $exe
  if ($sig.Status -ne 'Valid' -or -not $sig.SignerCertificate -or $sig.SignerCertificate.Subject -notmatch 'O=Microsoft Corporation') { throw 'handle64.exe is not signed by Microsoft' }
  $dir = Split-Path -Parent $dest
  New-Item -ItemType Directory -Force -Path $dir | Out-Null
  Copy-Item -LiteralPath $exe -Destination $dest -Force
} finally {
  Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue
}
"#;

    pub fn download() -> Result<PathBuf, String> {
        let dest = super::app_data_dir().join("handle64.exe");
        if let Some(dir) = dest.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let script = std::env::temp_dir().join(format!(
            "robolox-h64-{}-{}.ps1",
            std::process::id(),
            super::unix_now()
        ));
        std::fs::write(&script, DOWNLOAD_SCRIPT).map_err(|e| e.to_string())?;
        let mut cmd = Command::new("powershell");
        cmd.args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(&script)
        .env("ROBOLOX_H64_DEST", &dest);
        let status = cmd
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .status();
        let _ = std::fs::remove_file(&script);
        match status {
            Ok(s) if s.success() => Ok(dest),
            Ok(s) => Err(format!("exit code {}", s.code().unwrap_or(-1))),
            Err(e) => Err(e.to_string()),
        }
    }

    fn run_controlled(
        exe: &Path,
        args: &[&str],
        stop: &AtomicBool,
        current_pid: &AtomicU32,
    ) -> String {
        if stop.load(Ordering::SeqCst) {
            return String::new();
        }
        let mut cmd = Command::new(exe);
        cmd.args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .creation_flags(CREATE_NO_WINDOW);
        let child = match cmd.spawn() {
            Ok(c) => c,
            Err(_) => return String::new(),
        };
        let pid = child.id();
        current_pid.store(pid, Ordering::SeqCst);
        if stop.load(Ordering::SeqCst) {
            super::win::terminate_pid(pid);
        }
        let output = child.wait_with_output();
        let _ = current_pid.compare_exchange(pid, 0, Ordering::SeqCst, Ordering::SeqCst);
        match output {
            Ok(o) => format!(
                "{}\n{}",
                String::from_utf8_lossy(&o.stdout),
                String::from_utf8_lossy(&o.stderr)
            ),
            Err(_) => String::new(),
        }
    }

    pub fn parse_singleton_handles(output: &str) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        for line in output.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() < 2 {
                continue;
            }
            let object = parts[parts.len() - 1].rsplit('\\').next().unwrap_or("");
            let is_singleton = object.eq_ignore_ascii_case("ROBLOX_singletonEvent")
                || object.eq_ignore_ascii_case("ROBLOX_singletonMutex");
            if !is_singleton {
                continue;
            }
            for tok in &parts[..parts.len() - 1] {
                if let Some(hex) = tok.strip_suffix(':') {
                    let hex = hex.trim_start_matches("0x").trim_start_matches("0X");
                    if !hex.is_empty() && hex.chars().all(|c| c.is_ascii_hexdigit()) {
                        let key = hex.to_uppercase();
                        if !found.contains(&key) {
                            found.push(key);
                        }
                        break;
                    }
                }
            }
        }
        found
    }

    fn clear_process(exe: &Path, pid: u32, stop: &AtomicBool, current_pid: &AtomicU32) {
        let pid_text = pid.to_string();
        let output = run_controlled(
            exe,
            &["-accepteula", "-p", &pid_text, "-a"],
            stop,
            current_pid,
        );
        for handle in parse_singleton_handles(&output) {
            if stop.load(Ordering::SeqCst) {
                break;
            }
            let _ = run_controlled(
                exe,
                &["-accepteula", "-p", &pid_text, "-c", &handle, "-y"],
                stop,
                current_pid,
            );
            for _ in 0..4 {
                if stop.load(Ordering::SeqCst) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    }

    pub struct Monitor {
        stop: Arc<AtomicBool>,
        current_pid: Arc<AtomicU32>,
        join: Option<JoinHandle<()>>,
    }

    impl Monitor {
        pub fn stop(mut self) {
            self.shutdown();
        }

        fn shutdown(&mut self) {
            self.stop.store(true, Ordering::SeqCst);
            let pid = self.current_pid.swap(0, Ordering::SeqCst);
            if pid != 0 {
                super::win::terminate_pid(pid);
            }
            if let Some(join) = self.join.take() {
                let _ = join.join();
            }
        }
    }

    impl Drop for Monitor {
        fn drop(&mut self) {
            self.shutdown();
        }
    }

    pub fn start_monitor(exe: PathBuf) -> Monitor {
        let stop = Arc::new(AtomicBool::new(false));
        let current_pid = Arc::new(AtomicU32::new(0));
        let flag = stop.clone();
        let pid_slot = current_pid.clone();
        let join = std::thread::spawn(move || {
            while !flag.load(Ordering::SeqCst) {
                for p in super::win::list_roblox_processes() {
                    if flag.load(Ordering::SeqCst) {
                        break;
                    }
                    if p.name.eq_ignore_ascii_case("RobloxPlayerBeta.exe") {
                        clear_process(&exe, p.pid, &flag, &pid_slot);
                    }
                }
                for _ in 0..4 {
                    if flag.load(Ordering::SeqCst) {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
        });
        Monitor {
            stop,
            current_pid,
            join: Some(join),
        }
    }
}

#[cfg(not(windows))]
mod h64 {
    use std::path::{Path, PathBuf};
    pub fn find_handle64() -> Option<PathBuf> {
        None
    }
    pub fn verify_signature(_p: &Path) -> bool {
        false
    }
    pub fn download() -> Result<PathBuf, String> {
        Err("Windows only".into())
    }
    pub struct Monitor;
    impl Monitor {
        pub fn stop(self) {}
    }
    pub fn start_monitor(_exe: PathBuf) -> Monitor {
        Monitor
    }
}

// ---------------------------------------------------------------------------
// Anti AFK: kirim input berkala ke jendela Roblox supaya tidak di-kick AFK
// ---------------------------------------------------------------------------

const AFK_NAMED_KEYS: [&str; 25] = [
    "backspace",
    "tab",
    "enter",
    "numpadenter",
    "shift",
    "ctrl",
    "alt",
    "capslock",
    "space",
    "pgup",
    "pgdown",
    "end",
    "home",
    "left",
    "up",
    "right",
    "down",
    "insert",
    "delete",
    "win",
    "numlock",
    "scrolllock",
    "esc",
    "pause",
    "printscreen",
];

const AFK_MOUSE_KEYS: [&str; 7] = [
    "lmb",
    "rmb",
    "mmb",
    "mback",
    "mfwd",
    "scroll_up",
    "scroll_down",
];

// Normalisasi nama tombol aksi Anti AFK: huruf/angka/simbol tunggal ASCII,
// F1-F12, tombol khusus, atau tombol mouse.
fn normalize_afk_key(raw: &str) -> Option<String> {
    let key = raw.trim().to_lowercase();
    if key.is_empty() {
        return None;
    }
    if AFK_NAMED_KEYS.contains(&key.as_str()) || AFK_MOUSE_KEYS.contains(&key.as_str()) {
        return Some(key);
    }
    if let Some(rest) = key.strip_prefix('f') {
        if let Ok(num) = rest.parse::<u32>() {
            if (1..=12).contains(&num) && rest == num.to_string() {
                return Some(key);
            }
        }
    }
    if key.chars().count() == 1 {
        let c = key.chars().next().unwrap();
        if c.is_ascii_graphic() {
            return Some(key);
        }
    }
    None
}

#[derive(Clone)]
struct AfkConfig {
    key: String,
    press_count: u32,
    interval_minutes: u32,
}

const MAIN_WINDOW_LABEL: &str = "main";
const AFK_TOOLTIP_LABEL: &str = "afk-tooltip";
const AFK_TOOLTIP_EVENT: &str = "afk-tooltip";
const AFK_COUNTDOWN_SECS: u64 = 10;

// Posisikan tooltip hitung mundur di dekat kursor, tetap di area kerja monitor.
fn place_afk_tooltip(app: &tauri::AppHandle) {
    let Some(win) = app.get_webview_window(AFK_TOOLTIP_LABEL) else {
        return;
    };
    let cursor = match app.cursor_position() {
        Ok(p) => p,
        Err(_) => return,
    };
    let size = win
        .outer_size()
        .unwrap_or(tauri::PhysicalSize::new(280, 36));
    let monitor = app
        .monitor_from_point(cursor.x, cursor.y)
        .ok()
        .flatten()
        .or_else(|| app.primary_monitor().ok().flatten());

    let w = size.width as f64;
    let h = size.height as f64;
    let mut x = cursor.x + 8.0;
    let mut y = cursor.y + 16.0;

    if let Some(monitor) = monitor {
        let area = monitor.work_area();
        let left = area.position.x as f64;
        let top = area.position.y as f64;
        let right = left + area.size.width as f64;
        let bottom = top + area.size.height as f64;
        if x + w > right {
            x = cursor.x - w - 8.0;
        }
        if y + h > bottom {
            y = cursor.y - h - 8.0;
        }
        x = x.clamp(left, (right - w).max(left));
        y = y.clamp(top, (bottom - h).max(top));
    }

    let _ = win.set_position(tauri::PhysicalPosition::new(
        x.round() as i32,
        y.round() as i32,
    ));
    if !win.is_visible().unwrap_or(false) {
        let _ = win.show();
    }
}

fn hide_afk_tooltip(app: &tauri::AppHandle) {
    if let Some(win) = app.get_webview_window(AFK_TOOLTIP_LABEL) {
        let _ = win.hide();
    }
}

#[cfg(windows)]
mod afk {
    use super::{AfkConfig, AFK_COUNTDOWN_SECS, AFK_TOOLTIP_EVENT, AFK_TOOLTIP_LABEL};
    use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
    use std::sync::{Arc, Condvar, Mutex};
    use std::thread::JoinHandle;
    use std::time::{Duration, Instant};

    use tauri::{AppHandle, Emitter};

    use windows_sys::Win32::Foundation::{HWND, LPARAM, POINT, RECT, TRUE};
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    use windows_sys::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        MapVirtualKeyW, SendInput, SetActiveWindow, SetFocus, VkKeyScanW, INPUT, INPUT_0,
        INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_EXTENDEDKEY,
        KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
        MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
        MOUSEEVENTF_WHEEL, MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, MOUSEINPUT, MOUSE_EVENT_FLAGS,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        BringWindowToTop, EnumWindows, GetClientRect, GetCursorPos, GetForegroundWindow, GetWindow,
        GetWindowPlacement, GetWindowRect, GetWindowTextLengthW, GetWindowTextW,
        GetWindowThreadProcessId, IsWindow, IsWindowVisible, SetCursorPos, SetForegroundWindow,
        SetWindowPlacement, ShowWindow, GW_OWNER, SW_RESTORE, SW_SHOW, SW_SHOWMAXIMIZED,
        WINDOWPLACEMENT,
    };

    const RETRY: Duration = Duration::from_secs(15);
    const WHEEL_DELTA: i32 = 120;
    const XBUTTON1: u32 = 0x0001;
    const XBUTTON2: u32 = 0x0002;

    #[derive(Clone, Copy)]
    enum Action {
        Key {
            vk: u16,
            extended: bool,
            modifiers: u8,
        },
        MouseButton {
            down: u32,
            up: u32,
            data: u32,
        },
        Wheel(i32),
    }

    // VkKeyScanW mengembalikan bit shift state di byte tinggi.
    const MOD_SHIFT: u8 = 1;
    const MOD_CTRL: u8 = 2;
    const MOD_ALT: u8 = 4;

    impl Action {
        fn is_mouse(self) -> bool {
            matches!(self, Action::MouseButton { .. } | Action::Wheel(_))
        }
    }

    fn named_key(key: &str) -> Option<(u16, bool)> {
        let (vk, extended) = match key {
            "backspace" => (0x08, false),
            "tab" => (0x09, false),
            "enter" => (0x0D, false),
            "numpadenter" => (0x0D, true),
            "shift" => (0x10, false),
            "ctrl" => (0x11, false),
            "alt" => (0x12, false),
            "pause" => (0x13, false),
            "capslock" => (0x14, false),
            "esc" => (0x1B, false),
            "space" => (0x20, false),
            "pgup" => (0x21, true),
            "pgdown" => (0x22, true),
            "end" => (0x23, true),
            "home" => (0x24, true),
            "left" => (0x25, true),
            "up" => (0x26, true),
            "right" => (0x27, true),
            "down" => (0x28, true),
            "insert" => (0x2D, true),
            "delete" => (0x2E, true),
            "printscreen" => (0x2C, true),
            "win" => (0x5B, true),
            "numlock" => (0x90, false),
            "scrolllock" => (0x91, false),
            _ => return None,
        };
        Some((vk, extended))
    }

    fn parse_action(key: &str) -> Option<Action> {
        let key = super::normalize_afk_key(key)?;
        let mouse = match key.as_str() {
            "lmb" => Some((MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, 0)),
            "rmb" => Some((MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, 0)),
            "mmb" => Some((MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, 0)),
            "mback" => Some((MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, XBUTTON1)),
            "mfwd" => Some((MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, XBUTTON2)),
            _ => None,
        };
        if let Some((down, up, data)) = mouse {
            return Some(Action::MouseButton { down, up, data });
        }
        if key == "scroll_up" {
            return Some(Action::Wheel(WHEEL_DELTA));
        }
        if key == "scroll_down" {
            return Some(Action::Wheel(-WHEEL_DELTA));
        }
        if let Some((vk, extended)) = named_key(&key) {
            return Some(Action::Key {
                vk,
                extended,
                modifiers: 0,
            });
        }
        if let Some(rest) = key.strip_prefix('f') {
            if let Ok(num) = rest.parse::<u32>() {
                if (1..=12).contains(&num) {
                    return Some(Action::Key {
                        vk: 0x70 + (num as u16) - 1,
                        extended: false,
                        modifiers: 0,
                    });
                }
            }
        }
        if key.chars().count() == 1 {
            let ch = key.chars().next().unwrap();
            let translated = unsafe { VkKeyScanW(ch as u16) };
            if translated != -1 {
                return Some(Action::Key {
                    vk: (translated & 0xFF) as u16,
                    extended: false,
                    modifiers: (translated >> 8) as u8,
                });
            }
        }
        None
    }

    pub fn is_valid_key(key: &str) -> bool {
        parse_action(key).is_some()
    }

    fn send_keyboard(vk: u16, key_up: bool, extended: bool) -> bool {
        unsafe {
            let scan = MapVirtualKeyW(vk as u32, 0) as u16;
            let mut flags: KEYBD_EVENT_FLAGS = 0;
            if key_up {
                flags |= KEYEVENTF_KEYUP;
            }
            if extended {
                flags |= KEYEVENTF_EXTENDEDKEY;
            }
            let w_vk = if scan != 0 {
                flags |= KEYEVENTF_SCANCODE;
                0
            } else {
                vk
            };
            let input = INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: w_vk,
                        wScan: scan,
                        dwFlags: flags,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            };
            SendInput(1, &input, std::mem::size_of::<INPUT>() as i32) == 1
        }
    }

    fn send_mouse(flags: MOUSE_EVENT_FLAGS, data: u32) -> bool {
        unsafe {
            let input = INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 {
                    mi: MOUSEINPUT {
                        dx: 0,
                        dy: 0,
                        mouseData: data,
                        dwFlags: flags,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            };
            SendInput(1, &input, std::mem::size_of::<INPUT>() as i32) == 1
        }
    }

    fn cursor_position() -> Option<POINT> {
        unsafe {
            let mut pt = POINT { x: 0, y: 0 };
            if GetCursorPos(&mut pt) != 0 {
                Some(pt)
            } else {
                None
            }
        }
    }

    fn move_cursor(pt: POINT) -> bool {
        unsafe { SetCursorPos(pt.x, pt.y) != 0 }
    }

    // Titik tengah area klien (viewport game) sebuah jendela, dalam koordinat layar.
    fn window_client_center(hwnd: HWND) -> Option<POINT> {
        unsafe {
            let mut rect: RECT = std::mem::zeroed();
            if GetClientRect(hwnd, &mut rect) == 0 {
                return None;
            }
            let width = rect.right - rect.left;
            let height = rect.bottom - rect.top;
            if width <= 0 || height <= 0 {
                return None;
            }
            let mut pt = POINT {
                x: width / 2,
                y: height / 2,
            };
            if ClientToScreen(hwnd, &mut pt) == 0 {
                return None;
            }
            Some(pt)
        }
    }

    fn modifier_vks(modifiers: u8) -> Vec<u16> {
        let mut vks = Vec::new();
        if modifiers & MOD_CTRL != 0 {
            vks.push(0x11);
        }
        if modifiers & MOD_ALT != 0 {
            vks.push(0x12);
        }
        if modifiers & MOD_SHIFT != 0 {
            vks.push(0x10);
        }
        vks
    }

    fn send_key_action(vk: u16, extended: bool, modifiers: u8) -> bool {
        let mods = modifier_vks(modifiers);
        for m in &mods {
            if !send_keyboard(*m, false, false) {
                for m in mods.iter().rev() {
                    send_keyboard(*m, true, false);
                }
                return false;
            }
        }
        if !mods.is_empty() {
            std::thread::sleep(Duration::from_millis(30));
        }
        let down = send_keyboard(vk, false, extended);
        std::thread::sleep(Duration::from_millis(200));
        let up = send_keyboard(vk, true, extended);
        if !mods.is_empty() {
            std::thread::sleep(Duration::from_millis(30));
        }
        for m in mods.iter().rev() {
            send_keyboard(*m, true, false);
        }
        down && up
    }

    fn perform_action(action: Action, press_count: u32, stop: &AtomicBool) -> bool {
        let total = press_count.max(1);
        let mut completed = 0;
        for _ in 0..total {
            if stop.load(Ordering::SeqCst) {
                break;
            }
            let sent = match action {
                Action::Key {
                    vk,
                    extended,
                    modifiers,
                } => send_key_action(vk, extended, modifiers),
                Action::MouseButton { down, up, data } => {
                    let d = send_mouse(down, data);
                    std::thread::sleep(Duration::from_millis(150));
                    let u = send_mouse(up, data);
                    d && u
                }
                Action::Wheel(delta) => send_mouse(MOUSEEVENTF_WHEEL, delta as u32),
            };
            if !sent {
                return false;
            }
            completed += 1;
            std::thread::sleep(Duration::from_millis(100));
        }
        completed == total
    }

    fn window_title(hwnd: HWND) -> String {
        unsafe {
            let len = GetWindowTextLengthW(hwnd);
            if len <= 0 {
                return String::new();
            }
            let mut buf: Vec<u16> = vec![0; len as usize + 1];
            let got = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
            String::from_utf16_lossy(&buf[..got.max(0) as usize])
        }
    }

    fn main_window(pid: u32) -> Option<HWND> {
        unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> i32 {
            let out = &mut *(lparam as *mut Vec<HWND>);
            out.push(hwnd);
            TRUE
        }

        let mut all: Vec<HWND> = Vec::new();
        unsafe {
            EnumWindows(Some(enum_proc), &mut all as *mut Vec<HWND> as LPARAM);
        }

        let mut best: Option<(i64, HWND)> = None;
        for hwnd in all {
            let mut wpid: u32 = 0;
            unsafe {
                GetWindowThreadProcessId(hwnd, &mut wpid);
            }
            if wpid != pid {
                continue;
            }
            unsafe {
                if IsWindowVisible(hwnd) == 0 {
                    continue;
                }
                if !GetWindow(hwnd, GW_OWNER).is_null() {
                    continue;
                }
            }
            if window_title(hwnd).trim().is_empty() {
                continue;
            }
            let mut rect: RECT = unsafe { std::mem::zeroed() };
            if unsafe { GetWindowRect(hwnd, &mut rect) } == 0 {
                continue;
            }
            let width = (rect.right - rect.left).max(0) as i64;
            let height = (rect.bottom - rect.top).max(0) as i64;
            let area = width * height;
            if area <= 0 {
                continue;
            }
            if best.map(|(a, _)| area > a).unwrap_or(true) {
                best = Some((area, hwnd));
            }
        }
        best.map(|(_, hwnd)| hwnd)
    }

    fn focus_window(hwnd: HWND) -> bool {
        unsafe {
            for _ in 0..5 {
                if IsWindow(hwnd) == 0 {
                    return false;
                }
                let foreground = GetForegroundWindow();
                if foreground == hwnd {
                    return true;
                }
                let current_thread = GetCurrentThreadId();
                let target_thread = GetWindowThreadProcessId(hwnd, std::ptr::null_mut());
                let foreground_thread = if !foreground.is_null() {
                    GetWindowThreadProcessId(foreground, std::ptr::null_mut())
                } else {
                    0
                };
                let mut attached: Vec<u32> = Vec::new();
                for tid in [target_thread, foreground_thread] {
                    if tid == 0 || tid == current_thread || attached.contains(&tid) {
                        continue;
                    }
                    if AttachThreadInput(current_thread, tid, TRUE) != 0 {
                        attached.push(tid);
                    }
                }
                BringWindowToTop(hwnd);
                SetForegroundWindow(hwnd);
                SetActiveWindow(hwnd);
                SetFocus(hwnd);
                for tid in attached {
                    AttachThreadInput(current_thread, tid, 0);
                }
                if GetForegroundWindow() == hwnd {
                    return true;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
        false
    }

    struct WindowState {
        hwnd: HWND,
        placement: Option<WINDOWPLACEMENT>,
    }

    fn window_placement(hwnd: HWND) -> Option<WINDOWPLACEMENT> {
        unsafe {
            let mut placement: WINDOWPLACEMENT = std::mem::zeroed();
            placement.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32;
            if GetWindowPlacement(hwnd, &mut placement) != 0 {
                Some(placement)
            } else {
                None
            }
        }
    }

    fn run_pass(action: Action, press_count: u32, stop: &AtomicBool) -> (usize, usize) {
        let pids: Vec<u32> = super::win::list_roblox_processes()
            .into_iter()
            .filter(|p| p.name.eq_ignore_ascii_case("RobloxPlayerBeta.exe"))
            .map(|p| p.pid)
            .collect();
        if pids.is_empty() {
            return (0, 0);
        }

        let mut states: Vec<WindowState> = Vec::new();
        for pid in pids {
            if let Some(hwnd) = main_window(pid) {
                let placement = window_placement(hwnd);
                states.push(WindowState { hwnd, placement });
            }
        }
        if states.is_empty() {
            return (0, 0);
        }

        let original = unsafe { GetForegroundWindow() };
        // Simpan posisi pointer awal bila aksi berupa mouse; pointer akan
        // dipindah ke tengah jendela Roblox agar klik/scroll kena game.
        let cursor_before = if action.is_mouse() {
            cursor_position()
        } else {
            None
        };
        let total = states.len();
        let mut ok = 0;
        for st in &states {
            if stop.load(Ordering::SeqCst) {
                break;
            }
            unsafe {
                // Bawa jendela ke depan dulu (pulihkan bila sedang minimize).
                let show_cmd = match st.placement.as_ref().map(|p| p.showCmd) {
                    Some(2) => SW_RESTORE,
                    Some(3) => SW_SHOWMAXIMIZED,
                    _ => SW_SHOW,
                };
                ShowWindow(st.hwnd, show_cmd);
            }
            std::thread::sleep(Duration::from_millis(250));
            if !focus_window(st.hwnd) {
                continue;
            }
            if action.is_mouse() {
                if let Some(center) = window_client_center(st.hwnd) {
                    move_cursor(center);
                    std::thread::sleep(Duration::from_millis(80));
                }
            }
            if perform_action(action, press_count, stop) {
                ok += 1;
            }
        }

        // Kembalikan posisi pointer ke tempat semula.
        if let Some(pt) = cursor_before {
            move_cursor(pt);
        }

        // Kembalikan posisi/keadaan jendela seperti semula.
        for st in &states {
            unsafe {
                if IsWindow(st.hwnd) != 0 {
                    if let Some(placement) = st.placement {
                        SetWindowPlacement(st.hwnd, &placement);
                    }
                }
            }
        }
        // Kembalikan fokus ke jendela yang aktif sebelum aksi.
        if !original.is_null() && unsafe { IsWindow(original) } != 0 {
            focus_window(original);
        }

        (total, ok)
    }

    enum WaitOutcome {
        Elapsed,
        Triggered,
        Stopped,
    }

    // Tunggu `duration` sambil memantau permintaan trigger manual dan stop.
    fn wait_next(
        trigger: &(Mutex<bool>, Condvar),
        stop: &AtomicBool,
        duration: Duration,
    ) -> WaitOutcome {
        let deadline = Instant::now() + duration;
        let (lock, cvar) = trigger;
        let mut pending = match lock.lock() {
            Ok(g) => g,
            Err(_) => return WaitOutcome::Stopped,
        };
        loop {
            if stop.load(Ordering::SeqCst) {
                return WaitOutcome::Stopped;
            }
            if *pending {
                *pending = false;
                return WaitOutcome::Triggered;
            }
            let now = Instant::now();
            if now >= deadline {
                return WaitOutcome::Elapsed;
            }
            let (guard, _) = match cvar.wait_timeout(pending, deadline - now) {
                Ok(r) => r,
                Err(_) => return WaitOutcome::Stopped,
            };
            pending = guard;
        }
    }

    fn set_tooltip(app: &AppHandle, countdown: &AtomicU32, remaining: u32) {
        countdown.store(remaining, Ordering::SeqCst);
        let _ = app.emit_to(AFK_TOOLTIP_LABEL, AFK_TOOLTIP_EVENT, remaining);
    }

    pub struct Monitor {
        stop: Arc<AtomicBool>,
        trigger: Arc<(Mutex<bool>, Condvar)>,
        last_run: Arc<AtomicU64>,
        countdown: Arc<AtomicU32>,
        join: Option<JoinHandle<()>>,
    }

    impl Monitor {
        pub fn trigger(&self) {
            let (lock, cvar) = &*self.trigger;
            if let Ok(mut pending) = lock.lock() {
                *pending = true;
                cvar.notify_all();
            }
        }

        pub fn last_run(&self) -> u64 {
            self.last_run.load(Ordering::SeqCst)
        }

        pub fn countdown(&self) -> u32 {
            self.countdown.load(Ordering::SeqCst)
        }

        pub fn stop(mut self) {
            self.shutdown();
        }

        fn shutdown(&mut self) {
            self.stop.store(true, Ordering::SeqCst);
            self.trigger();
            if let Some(join) = self.join.take() {
                let _ = join.join();
            }
        }
    }

    impl Drop for Monitor {
        fn drop(&mut self) {
            self.shutdown();
        }
    }

    pub fn start(config: AfkConfig, app: tauri::AppHandle) -> Result<Monitor, String> {
        let action = parse_action(&config.key).ok_or_else(|| "invalid_key".to_string())?;
        let stop = Arc::new(AtomicBool::new(false));
        let trigger = Arc::new((Mutex::new(false), Condvar::new()));
        let last_run = Arc::new(AtomicU64::new(0));
        let countdown = Arc::new(AtomicU32::new(0));

        let stop_flag = stop.clone();
        let trigger_flag = trigger.clone();
        let last_run_flag = last_run.clone();
        let countdown_flag = countdown.clone();
        let app_handle = app;
        let press_count = config.press_count.clamp(1, 10);
        let interval = Duration::from_secs(config.interval_minutes.clamp(1, 120) as u64 * 60);

        let join = std::thread::spawn(move || {
            let mut wait = interval;
            while !stop_flag.load(Ordering::SeqCst) {
                let countdown_dur = wait.min(Duration::from_secs(AFK_COUNTDOWN_SECS));
                let lead = wait.saturating_sub(countdown_dur);
                let mut triggered = false;
                let mut stopped = false;

                if !lead.is_zero() {
                    match wait_next(&trigger_flag, &stop_flag, lead) {
                        WaitOutcome::Stopped => stopped = true,
                        WaitOutcome::Triggered => triggered = true,
                        WaitOutcome::Elapsed => {}
                    }
                }

                let countdown_secs = countdown_dur.as_secs();
                if !stopped && !triggered && countdown_secs > 0 {
                    let mut ticks = countdown_secs * 10;
                    let mut shown = 0u32;
                    while ticks > 0 {
                        if stop_flag.load(Ordering::SeqCst) {
                            stopped = true;
                            break;
                        }
                        // Ikuti kursor setiap 100 ms, perbarui teks tiap detik.
                        let remaining = ticks.div_ceil(10) as u32;
                        if remaining != shown {
                            set_tooltip(&app_handle, &countdown_flag, remaining);
                            shown = remaining;
                        }
                        super::place_afk_tooltip(&app_handle);
                        match wait_next(&trigger_flag, &stop_flag, Duration::from_millis(100)) {
                            WaitOutcome::Stopped => {
                                stopped = true;
                                break;
                            }
                            WaitOutcome::Triggered => break,
                            WaitOutcome::Elapsed => {}
                        }
                        ticks -= 1;
                    }
                }

                set_tooltip(&app_handle, &countdown_flag, 0);
                super::hide_afk_tooltip(&app_handle);
                if stopped || stop_flag.load(Ordering::SeqCst) {
                    break;
                }

                let (total, ok) = run_pass(action, press_count, &stop_flag);
                if total > 0 {
                    last_run_flag.store(super::unix_now(), Ordering::SeqCst);
                }
                wait = if total > 0 && ok == total {
                    interval
                } else {
                    RETRY
                };
            }
            countdown_flag.store(0, Ordering::SeqCst);
        });

        Ok(Monitor {
            stop,
            trigger,
            last_run,
            countdown,
            join: Some(join),
        })
    }
}

#[cfg(not(windows))]
mod afk {
    use super::AfkConfig;
    pub struct Monitor;
    impl Monitor {
        pub fn trigger(&self) {}
        pub fn last_run(&self) -> u64 {
            0
        }
        pub fn countdown(&self) -> u32 {
            0
        }
        pub fn stop(self) {}
    }
    pub fn is_valid_key(_key: &str) -> bool {
        false
    }
    pub fn start(_config: AfkConfig, _app: tauri::AppHandle) -> Result<Monitor, String> {
        Err("Windows only".into())
    }
}

// ---------------------------------------------------------------------------
// Update: cek GitHub Releases, unduh & jalankan installer
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod updater {
    use std::io::Read;
    use std::os::windows::process::CommandExt;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const CHECK_TIMEOUT: Duration = Duration::from_secs(45);
    const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(300);

    pub const REPO: &str = "valency-studio/Roblox-Instance";

    fn run_ps(script: &str, timeout: Duration) -> Result<String, String> {
        let mut cmd = Command::new("powershell");
        cmd.args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW);
        let mut child = cmd.spawn().map_err(|e| e.to_string())?;
        let mut stdout = child.stdout.take().ok_or_else(|| "stdout".to_string())?;
        let mut stderr = child.stderr.take().ok_or_else(|| "stderr".to_string())?;
        // Drain pipes on separate threads so large output cannot deadlock the
        // process while we wait for exit.
        let out_reader = std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = stdout.read_to_end(&mut buf);
            buf
        });
        let err_reader = std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = stderr.read_to_end(&mut buf);
            buf
        });

        let started = Instant::now();
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) => {
                    if started.elapsed() >= timeout {
                        let _ = child.kill();
                        let _ = child.wait();
                        let _ = out_reader.join();
                        let _ = err_reader.join();
                        return Err("timeout".into());
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
                Err(e) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = out_reader.join();
                    let _ = err_reader.join();
                    return Err(e.to_string());
                }
            }
        };

        let stdout = out_reader.join().unwrap_or_default();
        let stderr = err_reader.join().unwrap_or_default();
        if !status.success() {
            let msg = String::from_utf8_lossy(&stderr).trim().to_string();
            return Err(if msg.is_empty() {
                format!("powershell exit {}", status.code().unwrap_or(-1))
            } else {
                msg
            });
        }
        Ok(String::from_utf8_lossy(&stdout).to_string())
    }

    pub fn fetch_latest() -> Result<(String, String, String), String> {
        // GitHub replaces spaces in release asset names with dots
        // ("Roblox.Multi.Instance.exe"), so accept both spellings.
        let script = format!(
            "$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
try {{
  $r = Invoke-RestMethod -Uri 'https://api.github.com/repos/{repo}/releases/latest' -Headers @{{ 'User-Agent' = 'Roblox-Multi' }} -UseBasicParsing -TimeoutSec 30
  $asset = @($r.assets | Where-Object {{ $_.name -ieq 'Roblox Multi Instance.exe' -or $_.name -ieq 'Roblox.Multi.Instance.exe' }})[0]
  if (-not $asset) {{ $asset = @($r.assets | Where-Object {{ $_.name -like '*-setup.exe' }})[0] }}
  if (-not $asset) {{ $asset = @($r.assets | Where-Object {{ $_.name -like '*.exe' -and $_.name -notlike '*-setup.exe' }})[0] }}
  $url = if ($asset) {{ $asset.browser_download_url }} else {{ '' }}
  $body = if ($r.body) {{ $r.body }} else {{ '' }}
  ConvertTo-Json -Compress -Depth 3 @{{ version = ($r.tag_name -replace '^v', ''); changelog = $body; url = $url }}
}} catch {{ exit 1 }}
",
            repo = REPO,
        );
        let raw = run_ps(&script, CHECK_TIMEOUT)?;
        let v: serde_json::Value = serde_json::from_str(raw.trim()).map_err(|e| e.to_string())?;
        let version = v["version"].as_str().unwrap_or("").trim().to_string();
        let changelog = v["changelog"].as_str().unwrap_or("").to_string();
        let url = v["url"].as_str().unwrap_or("").to_string();
        if version.is_empty() {
            return Err("invalid release payload".into());
        }
        Ok((version, changelog, url))
    }

    pub fn download(url: &str, dest: &Path) -> Result<PathBuf, String> {
        if let Some(dir) = dest.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let script = format!(
            "$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
Invoke-WebRequest -Uri '{url}' -OutFile '{dest}' -UseBasicParsing -TimeoutSec 280
",
            url = url.replace('\'', "''"),
            dest = dest.to_string_lossy().replace('\'', "''")
        );
        run_ps(&script, DOWNLOAD_TIMEOUT)?;
        Ok(dest.to_path_buf())
    }

    pub fn run_installer(path: &Path) -> Result<(), String> {
        // NSIS: /S = silent install (tanpa dialog, otomatis).
        super::win::shell_open(&path.to_string_lossy(), Some("/S"))
    }

    pub fn old_exe_path(target: &Path) -> PathBuf {
        let mut p = target.as_os_str().to_os_string();
        p.push(".old");
        PathBuf::from(p)
    }

    // Hapus exe versi lama (.old) yang tersisa dari update sebelumnya.
    pub fn cleanup_old_exe() {
        if let Ok(exe) = std::env::current_exe() {
            let old = old_exe_path(&exe);
            if old.is_file() {
                let _ = std::fs::remove_file(old);
            }
        }
    }

    // Update single-exe: tukar file exe yang sedang berjalan dengan yang baru
    // di temp, lalu jalankan ulang aplikasi. Rename exe yang sedang berjalan
    // diizinkan di Windows (delete tidak), jadi yang lama di-rename ke .old
    // dan dibersihkan saat startup berikutnya.
    pub fn replace_and_restart(src: &Path, target: &Path) -> Result<(), String> {
        let old = old_exe_path(target);
        if old.is_file() {
            let _ = std::fs::remove_file(&old);
        }
        std::fs::rename(target, &old).map_err(|e| format!("gagal menyiapkan update: {e}"))?;
        match std::fs::rename(src, target) {
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::CrossesDevices => {
                if let Err(e2) = copy_file(src, target) {
                    let _ = std::fs::rename(&old, target);
                    return Err(format!("gagal memasang update: {e2}"));
                }
                let _ = std::fs::remove_file(src);
            }
            Err(e) => {
                let _ = std::fs::rename(&old, target);
                return Err(format!("gagal memasang update: {e}"));
            }
        }
        if let Err(e) = Command::new(target).spawn() {
            let _ = std::fs::remove_file(target);
            let _ = std::fs::rename(&old, target);
            return Err(format!("gagal menjalankan ulang aplikasi: {e}"));
        }
        Ok(())
    }

    fn copy_file(src: &Path, dest: &Path) -> std::io::Result<()> {
        use std::io::{Read, Write};
        let mut input = std::fs::File::open(src)?;
        let mut output = std::fs::File::create(dest)?;
        let mut buf = vec![0u8; 256 * 1024];
        loop {
            let n = input.read(&mut buf)?;
            if n == 0 {
                break;
            }
            output.write_all(&buf[..n])?;
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod updater {
    use std::path::{Path, PathBuf};
    pub fn fetch_latest() -> Result<(String, String, String), String> {
        Err("Windows only".into())
    }
    pub fn download(_url: &str, _dest: &Path) -> Result<PathBuf, String> {
        Err("Windows only".into())
    }
    pub fn run_installer(_path: &Path) -> Result<(), String> {
        Err("Windows only".into())
    }
    pub fn replace_and_restart(_src: &Path, _target: &Path) -> Result<(), String> {
        Err("Windows only".into())
    }
    pub fn cleanup_old_exe() {}
}

// ---------------------------------------------------------------------------
// Settings
// ---------------------------------------------------------------------------

fn is_hex_color(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub mode: String,
    pub accent: String,
    pub lang: String,
    pub method: String,
    pub auto_enable: bool,
    pub confirm_kill: bool,
    pub always_on_top: bool,
    pub anti_afk: bool,
    pub anti_afk_key: String,
    pub anti_afk_press_count: u32,
    pub anti_afk_interval: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            mode: "dark".into(),
            accent: "#10b981".into(),
            lang: "id".into(),
            method: "default".into(),
            auto_enable: false,
            confirm_kill: true,
            always_on_top: false,
            anti_afk: false,
            anti_afk_key: "w".into(),
            anti_afk_press_count: 1,
            anti_afk_interval: 10,
        }
    }
}

impl Settings {
    fn sanitize(mut self) -> Self {
        if self.mode != "dark" && self.mode != "light" {
            self.mode = "dark".into();
        }
        if !is_hex_color(&self.accent) {
            self.accent = "#10b981".into();
        }
        self.accent = self.accent.to_lowercase();
        if self.lang != "id" && self.lang != "en" {
            self.lang = "id".into();
        }
        if self.method != "default" && self.method != "handle64" {
            self.method = "default".into();
        }
        self.anti_afk_key = normalize_afk_key(&self.anti_afk_key).unwrap_or_else(|| "w".into());
        self.anti_afk_press_count = self.anti_afk_press_count.clamp(1, 10);
        self.anti_afk_interval = self.anti_afk_interval.clamp(1, 120);
        self
    }

    fn load() -> Self {
        let path = settings_path();
        std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
            .map(Settings::sanitize)
            .unwrap_or_default()
    }

    fn save(&self) -> Result<(), String> {
        let path = settings_path();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let data = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        // Write to a sibling temp file first so an interrupted write cannot
        // corrupt the user's settings.
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, &data).map_err(|e| e.to_string())?;
        match std::fs::rename(&tmp, &path) {
            Ok(()) => Ok(()),
            Err(e) => {
                let _ = std::fs::remove_file(&tmp);
                Err(e.to_string())
            }
        }
    }
}

fn settings_path() -> PathBuf {
    app_data_dir().join("tauri-settings.json")
}

// ---------------------------------------------------------------------------
// App state
// ---------------------------------------------------------------------------

#[derive(Default)]
struct AppState {
    handles: StdMutex<Vec<isize>>,
    h64_monitor: StdMutex<Option<h64::Monitor>>,
    afk_monitor: StdMutex<Option<afk::Monitor>>,
    h64_verified: StdMutex<Option<(String, bool)>>,
    update_kind: StdMutex<Option<String>>,
}

fn stop_h64(state: &AppState) {
    let mon = state.h64_monitor.lock().ok().and_then(|mut g| g.take());
    if let Some(m) = mon {
        m.stop();
    }
}

fn stop_afk(state: &AppState) {
    let mon = state.afk_monitor.lock().ok().and_then(|mut g| g.take());
    if let Some(m) = mon {
        m.stop();
    }
}

/// Stop only the multi-instance resources (Handle64 monitor + held mutexes).
/// Anti AFK is independent and must keep running when multi-instance is
/// disabled.
fn cleanup_multi(state: &AppState) {
    stop_h64(state);
    if let Ok(mut h) = state.handles.lock() {
        for x in h.drain(..) {
            win::close_handle(x);
        }
    }
}

/// Full teardown used on application exit.
fn cleanup(state: &AppState) {
    cleanup_multi(state);
    stop_afk(state);
}

impl Drop for AppState {
    fn drop(&mut self) {
        cleanup(self);
    }
}

fn held_count(state: &AppState) -> usize {
    state.handles.lock().map(|h| h.len()).unwrap_or(0)
}

fn h64_running(state: &AppState) -> bool {
    state
        .h64_monitor
        .lock()
        .map(|m| m.is_some())
        .unwrap_or(false)
}

fn file_key(exe: &std::path::Path) -> Option<String> {
    let meta = std::fs::metadata(exe).ok()?;
    let modified = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    Some(format!(
        "{}|{}|{}",
        exe.to_string_lossy(),
        meta.len(),
        modified
    ))
}

fn verify_cached(state: &AppState, exe: &std::path::Path) -> bool {
    let key = match file_key(exe) {
        Some(k) => k,
        None => return false,
    };
    if let Ok(g) = state.h64_verified.lock() {
        if let Some((p, ok)) = g.as_ref() {
            if p == &key {
                return *ok;
            }
        }
    }
    let ok = h64::verify_signature(exe);
    if let Ok(mut g) = state.h64_verified.lock() {
        *g = Some((key, ok));
    }
    ok
}

fn verify_fresh(state: &AppState, exe: &std::path::Path) -> bool {
    if file_key(exe).is_none() {
        if let Ok(mut g) = state.h64_verified.lock() {
            *g = None;
        }
        return false;
    }
    let ok = h64::verify_signature(exe);
    if let Ok(mut g) = state.h64_verified.lock() {
        *g = file_key(exe).map(|k| (k, ok));
    }
    ok
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProcInfoOut {
    pid: u32,
    name: String,
}

fn list_processes_inner() -> Vec<ProcInfoOut> {
    win::list_roblox_processes()
        .into_iter()
        .map(|p| ProcInfoOut {
            pid: p.pid,
            name: p.name,
        })
        .collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    killed: u32,
    failed: u32,
    held: usize,
    instances: usize,
    active: bool,
    method: String,
    anti_afk_running: bool,
    processes: Vec<ProcInfoOut>,
}

fn make_report(state: &AppState, killed: u32, failed: u32) -> Report {
    let held = held_count(state);
    let h64_on = h64_running(state);
    let active = held == MUTEXES.len() || h64_on;
    let method = if h64_on {
        "handle64"
    } else if held == MUTEXES.len() {
        "default"
    } else {
        ""
    };
    let processes = list_processes_inner();
    let instances = processes
        .iter()
        .filter(|p| p.name.eq_ignore_ascii_case("RobloxPlayerBeta.exe"))
        .count();
    let anti_afk_running = state
        .afk_monitor
        .lock()
        .map(|m| m.is_some())
        .unwrap_or(false);
    Report {
        killed,
        failed,
        held,
        instances,
        active,
        method: method.to_string(),
        anti_afk_running,
        processes,
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Handle64Info {
    found: bool,
    path: String,
    trusted: bool,
    admin: bool,
}

fn handle64_info(state: &AppState) -> Handle64Info {
    let admin = win::is_admin();
    match h64::find_handle64() {
        Some(path) => {
            let trusted = verify_cached(state, &path);
            Handle64Info {
                found: true,
                path: path.to_string_lossy().to_string(),
                trusted,
                admin,
            }
        }
        None => Handle64Info {
            found: false,
            path: String::new(),
            trusted: false,
            admin,
        },
    }
}

const MUTEXES: [&str; 2] = ["ROBLOX_singletonMutex", "ROBLOX_singletonEvent"];

#[derive(Clone, Default, Serialize)]
struct Startup {
    page: Option<String>,
    lang: Option<String>,
    mode: Option<String>,
    accent: Option<String>,
    popover: Option<String>,
}

fn parse_startup() -> Startup {
    let mut s = Startup::default();
    for arg in std::env::args().skip(1) {
        if let Some(v) = arg.strip_prefix("--page=") {
            if ["home", "afk", "settings", "about"].contains(&v) {
                s.page = Some(v.to_string());
            }
        } else if let Some(v) = arg.strip_prefix("--lang=") {
            if ["id", "en"].contains(&v) {
                s.lang = Some(v.to_string());
            }
        } else if let Some(v) = arg.strip_prefix("--mode=") {
            if ["dark", "light"].contains(&v) {
                s.mode = Some(v.to_string());
            }
        } else if let Some(v) = arg.strip_prefix("--accent=") {
            if is_hex_color(v) {
                s.accent = Some(v.to_lowercase());
            }
        } else if let Some(v) = arg.strip_prefix("--popover=") {
            if ["accent", "lang"].contains(&v) {
                s.popover = Some(v.to_string());
            }
        }
    }
    s
}

#[tauri::command]
fn get_startup(startup: State<'_, Startup>) -> Startup {
    startup.inner().clone()
}

#[tauri::command]
fn get_app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[derive(Serialize)]
struct RuntimeInfo {
    platform: String,
    arch: String,
    runtime: String,
}

#[tauri::command]
fn get_runtime_info() -> RuntimeInfo {
    let platform = match std::env::consts::OS {
        "windows" => "Windows",
        "macos" => "macOS",
        "linux" => "Linux",
        other => other,
    };
    RuntimeInfo {
        platform: platform.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        runtime: "Tauri 2 · WebView2".to_string(),
    }
}

#[tauri::command]
fn window_action(window: WebviewWindow, action: String) -> Result<(), String> {
    // Only the main window is allowed to control itself; the hidden tooltip
    // window must never be able to minimize, drag, or close the main window.
    if window.label() != MAIN_WINDOW_LABEL {
        return Err("not_allowed".into());
    }
    match action.as_str() {
        "minimize" => window.minimize().map_err(|e| e.to_string()),
        "close" => window.close().map_err(|e| e.to_string()),
        "drag" => window.start_dragging().map_err(|e| e.to_string()),
        _ => Err("unknown action".into()),
    }
}

#[tauri::command]
fn get_settings() -> Settings {
    Settings::load()
}

#[tauri::command]
fn save_settings(settings: Settings) -> Result<(), String> {
    settings.sanitize().save()
}

#[tauri::command]
fn get_status(state: State<'_, AppState>) -> Report {
    make_report(&state, 0, 0)
}

// Signature verification and download spawn PowerShell; run them off the IPC
// thread so the webview stays responsive.
#[tauri::command]
async fn get_handle64_info(app: tauri::AppHandle) -> Handle64Info {
    let fallback_admin = win::is_admin();
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        handle64_info(&state)
    })
    .await
    .unwrap_or_else(|_| Handle64Info {
        found: false,
        path: String::new(),
        trusted: false,
        admin: fallback_admin,
    })
}

#[tauri::command]
async fn download_handle64(app: tauri::AppHandle) -> Result<Handle64Info, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        if let Err(e) = h64::download() {
            log_event(&format!("handle64 download failed: {e}"));
            return Err(e);
        }
        if let Ok(mut g) = state.h64_verified.lock() {
            *g = None;
        }
        Ok::<Handle64Info, String>(handle64_info(&state))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Force-close every running Roblox process and wait until they are gone.
/// Returns the number of closed processes, or an error code
/// `roblox_close_failed:<remaining>` when some processes could not be closed.
fn close_roblox_before_enable() -> Result<u32, String> {
    let (killed, remaining) = win::force_close_roblox(ROBLOX_CLOSE_TIMEOUT);
    if remaining > 0 {
        log_event(&format!(
            "force close Roblox incomplete: {killed} closed, {remaining} remaining"
        ));
        return Err(format!("roblox_close_failed:{remaining}"));
    }
    if killed > 0 {
        log_event(&format!("force closed {killed} Roblox process(es)"));
    }
    Ok(killed)
}

fn enable_multi_blocking(state: &AppState, method: String) -> Result<Report, String> {
    if h64_running(state) || held_count(state) == MUTEXES.len() {
        return Ok(make_report(state, 0, 0));
    }

    // Validate the chosen method *before* closing Roblox so a method that
    // cannot start does not needlessly kill the user's running game.
    let h64_exe = if method == "handle64" {
        if !win::is_admin() {
            log_event("enable_multi(handle64) rejected: admin_required");
            return Err("admin_required".into());
        }
        let exe = match h64::find_handle64() {
            Some(p) => p,
            None => {
                log_event("enable_multi(handle64) rejected: handle64_missing");
                return Err("handle64_missing".into());
            }
        };
        if !verify_fresh(state, &exe) {
            log_event("enable_multi(handle64) rejected: handle64_untrusted");
            return Err("handle64_untrusted".into());
        }
        Some(exe)
    } else {
        None
    };

    // Always force close every running Roblox process first and wait until it
    // is fully gone, so its singleton objects no longer conflict with ours.
    let killed = close_roblox_before_enable()?;

    if let Some(exe) = h64_exe {
        let monitor = h64::start_monitor(exe);
        stop_h64(state);
        if let Ok(mut m) = state.h64_monitor.lock() {
            *m = Some(monitor);
        }
        log_event(&format!(
            "multi-instance enabled (handle64), closed {killed} Roblox process(es)"
        ));
        return Ok(make_report(state, killed, 0));
    }

    if held_count(state) == MUTEXES.len() {
        return Ok(make_report(state, killed, 0));
    }
    let mut killed_total = killed;
    let mut failed_err = String::new();
    let mut created: Option<Vec<isize>> = None;
    for attempt in 0..MUTEX_CREATE_ATTEMPTS {
        let mut held = Vec::new();
        let mut failed = None;
        for name in MUTEXES {
            match win::create_named_mutex(name) {
                Ok(h) => held.push(h),
                Err(e) => {
                    failed = Some(e);
                    break;
                }
            }
        }
        match failed {
            None => {
                created = Some(held);
                break;
            }
            Some(e) => {
                for h in held {
                    win::close_handle(h);
                }
                failed_err = e;
                if attempt + 1 < MUTEX_CREATE_ATTEMPTS {
                    // A Roblox process may still be releasing (or re-creating)
                    // the singleton objects; close again and wait a moment.
                    let (k, _) = win::force_close_roblox(ROBLOX_CLOSE_TIMEOUT);
                    killed_total += k;
                    std::thread::sleep(std::time::Duration::from_millis(250));
                }
            }
        }
    }
    let Some(created) = created else {
        log_event(&format!("enable_multi(default) failed: {failed_err}"));
        return Err(failed_err);
    };
    let mut handles = state.handles.lock().map_err(|e| e.to_string())?;
    if handles.len() == MUTEXES.len() {
        drop(handles);
        for h in created {
            win::close_handle(h);
        }
        return Ok(make_report(state, killed_total, 0));
    }
    *handles = created;
    drop(handles);
    log_event(&format!(
        "multi-instance enabled (default), closed {killed_total} Roblox process(es)"
    ));
    Ok(make_report(state, killed_total, 0))
}

#[tauri::command]
async fn enable_multi(app: tauri::AppHandle, method: Option<String>) -> Result<Report, String> {
    let method = method.unwrap_or_else(|| "default".into());
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        enable_multi_blocking(&state, method)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn disable_multi(state: State<'_, AppState>) -> Result<Report, String> {
    // Only stop multi-instance resources; Anti AFK is independent.
    cleanup_multi(&state);
    log_event("multi-instance disabled");
    Ok(make_report(&state, 0, 0))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AfkStatus {
    running: bool,
    last_run: u64,
}

fn afk_status(state: &AppState) -> AfkStatus {
    match state.afk_monitor.lock() {
        Ok(g) => match g.as_ref() {
            Some(monitor) => AfkStatus {
                running: true,
                last_run: monitor.last_run(),
            },
            None => AfkStatus {
                running: false,
                last_run: 0,
            },
        },
        Err(_) => AfkStatus {
            running: false,
            last_run: 0,
        },
    }
}

#[tauri::command]
fn get_anti_afk_status(state: State<'_, AppState>) -> AfkStatus {
    afk_status(&state)
}

#[tauri::command]
async fn start_anti_afk(
    app: tauri::AppHandle,
    key: String,
    press_count: u32,
    interval: u32,
) -> Result<AfkStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if !afk::is_valid_key(&key) {
            return Err("invalid_key".into());
        }
        let config = AfkConfig {
            key: key.trim().to_lowercase(),
            press_count: press_count.clamp(1, 10),
            interval_minutes: interval.clamp(1, 120),
        };
        let state = app.state::<AppState>();
        stop_afk(&state);
        let monitor = match afk::start(config, app.clone()) {
            Ok(m) => m,
            Err(e) => {
                log_event(&format!("anti-afk start failed: {e}"));
                return Err(e);
            }
        };
        if let Ok(mut g) = state.afk_monitor.lock() {
            *g = Some(monitor);
        }
        Ok(afk_status(&state))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn poll_afk_tooltip(state: State<'_, AppState>) -> u32 {
    match state.afk_monitor.lock() {
        Ok(g) => g.as_ref().map(|m| m.countdown()).unwrap_or(0),
        Err(_) => 0,
    }
}

#[tauri::command]
async fn stop_anti_afk(app: tauri::AppHandle) -> AfkStatus {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        stop_afk(&state);
        afk_status(&state)
    })
    .await
    .unwrap_or(AfkStatus {
        running: false,
        last_run: 0,
    })
}

#[tauri::command]
fn trigger_anti_afk(state: State<'_, AppState>) -> bool {
    match state.afk_monitor.lock() {
        Ok(g) => match g.as_ref() {
            Some(monitor) => {
                monitor.trigger();
                true
            }
            None => false,
        },
        Err(_) => false,
    }
}

#[tauri::command]
fn list_processes() -> Vec<ProcInfoOut> {
    list_processes_inner()
}

#[tauri::command]
async fn kill_all(app: tauri::AppHandle) -> Result<Report, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let (killed, failed) = win::force_close_roblox(ROBLOX_CLOSE_TIMEOUT);
        let state = app.state::<AppState>();
        make_report(&state, killed, failed)
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn set_always_on_top(window: WebviewWindow, on: bool) -> Result<(), String> {
    window.set_always_on_top(on).map_err(|e| e.to_string())
}

fn current_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

fn parse_version_parts(s: &str) -> Vec<u64> {
    s.trim()
        .trim_start_matches(['v', 'V'])
        .split(['.', '-', '+'])
        .map(|part| {
            part.chars()
                .take_while(|c| c.is_ascii_digit())
                .collect::<String>()
        })
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse().ok())
        .take(3)
        .collect()
}

fn is_newer(latest: &str, current: &str) -> bool {
    let l = parse_version_parts(latest);
    let c = parse_version_parts(current);
    if l.is_empty() || c.is_empty() {
        return false;
    }
    for i in 0..3 {
        let lv = l.get(i).copied().unwrap_or(0);
        let cv = c.get(i).copied().unwrap_or(0);
        if lv != cv {
            return lv > cv;
        }
    }
    false
}

fn update_file(kind: &str) -> PathBuf {
    let temp = std::env::temp_dir();
    if kind == "exe" {
        temp.join("roblox-multi-instance-update.exe")
    } else {
        temp.join("roblox-multi-instance-update-setup.exe")
    }
}

fn ensure_pe_file(path: &std::path::Path) -> Result<(), String> {
    use std::io::Read;
    let mut file = std::fs::File::open(path).map_err(|e| format!("update file: {e}"))?;
    let mut magic = [0u8; 2];
    file.read_exact(&mut magic)
        .map_err(|_| "update file is too small".to_string())?;
    if &magic != b"MZ" {
        return Err("update file is not a Windows executable".into());
    }
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UpdateInfo {
    current: String,
    latest: String,
    available: bool,
    changelog: String,
    download_url: String,
}

fn check_update_blocking() -> Result<UpdateInfo, String> {
    let (latest, changelog, download_url) = updater::fetch_latest()?;
    let current = current_version();
    Ok(UpdateInfo {
        available: is_newer(&latest, &current),
        current,
        latest,
        changelog,
        download_url,
    })
}

#[tauri::command]
async fn check_update() -> Result<UpdateInfo, String> {
    tauri::async_runtime::spawn_blocking(check_update_blocking)
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn download_update(app: tauri::AppHandle, url: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if !is_allowed_update_url(&url) {
            log_event(&format!("download_update rejected: {url}"));
            return Err("URL not allowed".into());
        }
        let kind = asset_kind(&url);
        let dest = update_file(kind);
        if let Err(e) = updater::download(&url, &dest) {
            log_event(&format!("update download failed: {e}"));
            return Err(e);
        }
        if let Err(e) = ensure_pe_file(&dest) {
            let _ = std::fs::remove_file(&dest);
            log_event(&format!("update download rejected: {e}"));
            return Err(e);
        }
        let state = app.state::<AppState>();
        if let Ok(mut g) = state.update_kind.lock() {
            *g = Some(kind.to_string());
        }
        Ok(dest.to_string_lossy().to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn install_update(state: State<'_, AppState>) -> Result<(), String> {
    let kind = state
        .update_kind
        .lock()
        .ok()
        .and_then(|mut g| g.take())
        .unwrap_or_else(|| "installer".to_string());
    let src = update_file(if kind == "exe" { "exe" } else { "installer" });
    // Validate the downloaded payload before tearing down running monitors.
    if !src.is_file() {
        return Err("update_missing".into());
    }
    ensure_pe_file(&src)?;

    cleanup(&state);
    if kind == "exe" {
        let target = std::env::current_exe().map_err(|e| e.to_string())?;
        if let Err(e) = updater::replace_and_restart(&src, &target) {
            log_event(&format!("update install failed: {e}"));
            return Err(e);
        }
        log_event("update installed (exe)");
    } else {
        if let Err(e) = updater::run_installer(&src) {
            log_event(&format!("update install failed: {e}"));
            return Err(e);
        }
        log_event("update installed (installer)");
    }
    std::process::exit(0);
}

#[tauri::command]
fn open_url(url: String) -> Result<(), String> {
    if !is_allowed_open_url(&url) {
        log_event(&format!("open_url rejected: {url}"));
        return Err("URL not allowed".into());
    }
    win::shell_open(&url, None)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    updater::cleanup_old_exe();
    log_event(&format!("app started v{}", current_version()));
    let app = tauri::Builder::default()
        .manage(AppState::default())
        .manage(parse_startup())
        .setup(|app| {
            if let Some(win) = app.get_webview_window(AFK_TOOLTIP_LABEL) {
                let _ = win.set_ignore_cursor_events(true);
                let _ = win.set_always_on_top(true);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // Jendela tooltip Anti AFK tersembunyi tetap terbuka; pastikan
            // menutup jendela utama mengakhiri aplikasi seperti sebelumnya.
            if window.label() == MAIN_WINDOW_LABEL
                && matches!(event, tauri::WindowEvent::CloseRequested { .. })
            {
                window.app_handle().exit(0);
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_startup,
            get_app_version,
            get_runtime_info,
            window_action,
            get_settings,
            save_settings,
            get_status,
            get_handle64_info,
            download_handle64,
            enable_multi,
            disable_multi,
            list_processes,
            kill_all,
            get_anti_afk_status,
            start_anti_afk,
            stop_anti_afk,
            trigger_anti_afk,
            poll_afk_tooltip,
            set_always_on_top,
            open_url,
            check_update,
            download_update,
            install_update
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application");
    app.run(|handle, event| {
        if matches!(
            event,
            tauri::RunEvent::ExitRequested { .. } | tauri::RunEvent::Exit
        ) {
            use tauri::Manager;
            cleanup(&handle.state::<AppState>());
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_color_validation() {
        assert!(is_hex_color("#10b981"));
        assert!(is_hex_color("#ABCDEF"));
        assert!(!is_hex_color("10b981"));
        assert!(!is_hex_color("#10b98"));
        assert!(!is_hex_color("#10b98g"));
        assert!(!is_hex_color(""));
    }

    #[test]
    fn afk_key_normalization() {
        assert_eq!(normalize_afk_key("W").as_deref(), Some("w"));
        assert_eq!(normalize_afk_key("  f12 ").as_deref(), Some("f12"));
        assert_eq!(normalize_afk_key("space").as_deref(), Some("space"));
        assert_eq!(normalize_afk_key("lmb").as_deref(), Some("lmb"));
        assert_eq!(
            normalize_afk_key("scroll_down").as_deref(),
            Some("scroll_down")
        );
        assert_eq!(normalize_afk_key("!").as_deref(), Some("!"));
        assert_eq!(normalize_afk_key(""), None);
        assert_eq!(normalize_afk_key("   "), None);
        assert_eq!(normalize_afk_key("ab"), None);
        assert_eq!(normalize_afk_key("f0"), None);
        assert_eq!(normalize_afk_key("f01"), None);
        assert_eq!(normalize_afk_key("f13"), None);
        assert_eq!(normalize_afk_key("é"), None);
    }

    #[test]
    fn settings_defaults_and_sanitize() {
        let d = Settings::default();
        assert_eq!(d.mode, "dark");
        assert_eq!(d.accent, "#10b981");
        assert_eq!(d.lang, "id");
        assert_eq!(d.method, "default");
        assert_eq!(d.anti_afk_key, "w");
        assert_eq!(d.anti_afk_press_count, 1);
        assert_eq!(d.anti_afk_interval, 10);

        let dirty = Settings {
            mode: "neon".into(),
            accent: "#ABCDEF".into(),
            lang: "fr".into(),
            method: "magic".into(),
            anti_afk: true,
            anti_afk_key: " F5 ".into(),
            anti_afk_press_count: 42,
            anti_afk_interval: 0,
            ..Settings::default()
        }
        .sanitize();
        assert_eq!(dirty.mode, "dark");
        assert_eq!(dirty.accent, "#abcdef");
        assert_eq!(dirty.lang, "id");
        assert_eq!(dirty.method, "default");
        assert!(dirty.anti_afk);
        assert_eq!(dirty.anti_afk_key, "f5");
        assert_eq!(dirty.anti_afk_press_count, 10);
        assert_eq!(dirty.anti_afk_interval, 1);

        let bad_accent = Settings {
            accent: "green".into(),
            anti_afk_press_count: 0,
            anti_afk_interval: 999,
            anti_afk_key: "nope".into(),
            ..Settings::default()
        }
        .sanitize();
        assert_eq!(bad_accent.accent, "#10b981");
        assert_eq!(bad_accent.anti_afk_press_count, 1);
        assert_eq!(bad_accent.anti_afk_interval, 120);
        assert_eq!(bad_accent.anti_afk_key, "w");
    }

    #[test]
    fn version_comparison() {
        assert_eq!(parse_version_parts("v2.6.0"), vec![2, 6, 0]);
        assert_eq!(parse_version_parts("2.6.0-beta.1"), vec![2, 6, 0]);
        assert!(is_newer("v2.7.0", "2.6.0"));
        assert!(is_newer("2.6.1", "2.6.0"));
        assert!(is_newer("2.6.10", "2.6.9"));
        assert!(is_newer("v3.0.0-beta.1", "2.6.0"));
        assert!(!is_newer("2.6.0", "2.6.0"));
        assert!(!is_newer("2.6", "2.6.0"));
        assert!(!is_newer("2.5.9", "2.6.0"));
        assert!(!is_newer("", "2.6.0"));
        assert!(!is_newer("not-a-version", "2.6.0"));
    }

    #[test]
    fn url_file_name_and_percent_decoding() {
        assert_eq!(
            url_file_name(
                "https://github.com/valency-studio/Roblox-Instance/releases/download/v2.6.0/Roblox.Multi.Instance.exe"
            ),
            "Roblox.Multi.Instance.exe"
        );
        assert_eq!(
            url_file_name("https://example.com/Roblox%20Multi%20Instance.exe?download=1"),
            "Roblox Multi Instance.exe"
        );
        assert_eq!(url_file_name("https://example.com/path/"), "");
        assert_eq!(percent_decode("a%20b%2fc"), "a b/c");
        assert_eq!(percent_decode("100%"), "100%");
    }

    #[test]
    fn portable_exe_name_matches_spaces_and_dots() {
        assert!(is_portable_exe_name("Roblox Multi Instance.exe"));
        assert!(is_portable_exe_name("Roblox.Multi.Instance.exe"));
        assert!(is_portable_exe_name("  roblox.multi.instance.EXE "));
        assert!(!is_portable_exe_name(
            "Roblox.Multi.Instance_2.6.0_x64-setup.exe"
        ));
        assert!(!is_portable_exe_name("Roblox Multi Instance"));
    }

    #[test]
    fn update_asset_kind() {
        assert_eq!(
            asset_kind("https://github.com/valency-studio/Roblox-Instance/releases/download/v2.6.0/Roblox.Multi.Instance.exe"),
            "exe"
        );
        assert_eq!(
            asset_kind("https://github.com/valency-studio/Roblox-Instance/releases/download/v2.6.0/Roblox%20Multi%20Instance.exe"),
            "exe"
        );
        assert_eq!(
            asset_kind("https://github.com/valency-studio/Roblox-Instance/releases/download/v2.6.0/Roblox.Multi.Instance.exe?x=1"),
            "exe"
        );
        assert_eq!(
            asset_kind("https://github.com/valency-studio/Roblox-Instance/releases/download/v2.6.0/Roblox.Multi.Instance_2.6.0_x64-setup.exe"),
            "installer"
        );
        assert_eq!(asset_kind("https://github.com/valency-studio/Roblox-Instance/releases/download/v2.6.0/other.exe"), "installer");
    }

    #[test]
    fn open_url_allowlist_is_strict() {
        assert!(is_allowed_open_url("https://www.roblox.com"));
        assert!(is_allowed_open_url("https://www.roblox.com/discover"));
        assert!(is_allowed_open_url("https://wearedevs.net"));
        assert!(is_allowed_open_url("https://trakteer.id/valencystudio/tip"));

        assert!(!is_allowed_open_url("http://www.roblox.com"));
        assert!(!is_allowed_open_url(
            "https://www.roblox.com.evil.example/x"
        ));
        assert!(!is_allowed_open_url("https://www.roblox.com@evil.example/"));
        assert!(!is_allowed_open_url("https://user@www.roblox.com/"));
        assert!(!is_allowed_open_url("https://www.roblox.com:8443/"));
        assert!(!is_allowed_open_url("https://wearedevs.net.evil.example"));
        assert!(!is_allowed_open_url(
            "https://evil.example/?u=https://www.roblox.com"
        ));
        assert!(!is_allowed_open_url("javascript:alert(1)"));
        assert!(!is_allowed_open_url("https://www.roblox.com&calc.exe"));
        assert!(!is_allowed_open_url(""));
    }

    #[test]
    fn update_url_allowlist_is_strict() {
        assert!(is_allowed_update_url(
            "https://github.com/valency-studio/Roblox-Instance/releases/download/v2.6.0/Roblox.Multi.Instance.exe"
        ));
        assert!(is_allowed_update_url(
            "https://objects.githubusercontent.com/github-production-release-asset/123/456"
        ));
        assert!(!is_allowed_update_url(
            "http://github.com/valency-studio/Roblox-Instance/releases/download/v2.6.0/a.exe"
        ));
        assert!(!is_allowed_update_url(
            "https://github.com.evil.example/valency-studio/Roblox-Instance/a.exe"
        ));
        assert!(!is_allowed_update_url(
            "https://github.com/evil/repo/releases/download/v1/a.exe"
        ));
        assert!(!is_allowed_update_url(
            "https://objects.githubusercontent.com.evil.example/a.exe"
        ));
        assert!(!is_allowed_update_url(
            "https://github.com:8443/valency-studio/Roblox-Instance/a.exe"
        ));
        assert!(!is_allowed_update_url(
            "https://user@github.com/valency-studio/Roblox-Instance/a.exe"
        ));
        assert!(!is_allowed_update_url(""));
    }

    #[test]
    fn ensure_pe_file_checks_mz_magic() {
        let dir = std::env::temp_dir().join(format!("roblox-multi-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let good = dir.join("good.exe");
        std::fs::write(&good, b"MZrest").unwrap();
        assert!(ensure_pe_file(&good).is_ok());
        let bad = dir.join("bad.exe");
        std::fs::write(&bad, b"XXrest").unwrap();
        assert!(ensure_pe_file(&bad).is_err());
        let tiny = dir.join("tiny.exe");
        std::fs::write(&tiny, b"M").unwrap();
        assert!(ensure_pe_file(&tiny).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn settings_json_is_camel_case_and_backward_compatible() {
        let json = serde_json::to_string(&Settings::default()).unwrap();
        assert!(json.contains("\"antiAfkKey\":\"w\""));
        assert!(json.contains("\"antiAfkInterval\":10"));

        // Older/partial files still load thanks to #[serde(default)].
        let partial: Settings =
            serde_json::from_str(r#"{"mode":"light","antiAfk":true,"antiAfkKey":"F5"}"#).unwrap();
        assert_eq!(partial.mode, "light");
        assert!(partial.anti_afk);
        assert_eq!(partial.anti_afk_key, "F5");
        assert_eq!(partial.accent, "#10b981");
        assert_eq!(partial.anti_afk_interval, 10);

        // The retired "killOnEnable" key in old settings files is ignored;
        // enabling multi-instance now always closes Roblox first.
        let legacy: Settings =
            serde_json::from_str(r#"{"killOnEnable":false,"mode":"dark"}"#).unwrap();
        assert_eq!(legacy.mode, "dark");
    }

    #[cfg(windows)]
    #[test]
    fn singleton_handle_parser_extracts_hex_handles() {
        let output = "  1A4: Event          \\BaseNamedObjects\\ROBLOX_singletonEvent\r\n  b2c: Mutant         \\Sessions\\1\\BaseNamedObjects\\ROBLOX_singletonMutex\r\n   40: File           C:\\Windows\r\n  1A4: Event          \\BaseNamedObjects\\ROBLOX_singletonEvent\r\n";
        assert_eq!(
            h64::parse_singleton_handles(output),
            vec!["1A4".to_string(), "B2C".to_string()]
        );
        assert!(h64::parse_singleton_handles("   40: File  C:\\Windows").is_empty());
    }

    #[cfg(windows)]
    #[test]
    fn afk_key_validation() {
        assert!(afk::is_valid_key("w"));
        assert!(afk::is_valid_key("F12"));
        assert!(afk::is_valid_key("space"));
        assert!(afk::is_valid_key("lmb"));
        assert!(afk::is_valid_key("scroll_down"));
        assert!(!afk::is_valid_key("f13"));
        assert!(!afk::is_valid_key("not-a-key"));
        assert!(!afk::is_valid_key(""));
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "terminates every process named RobloxPlayerBeta.exe on this machine"]
    fn enable_multi_force_closes_running_roblox_then_enables() {
        // Spin up a harmless stand-in process named RobloxPlayerBeta.exe
        // (a copy of ping.exe that sleeps for a while).
        let dir =
            std::env::temp_dir().join(format!("roblox-multi-kill-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let fake = dir.join("RobloxPlayerBeta.exe");
        std::fs::copy(r"C:\Windows\System32\ping.exe", &fake).unwrap();
        let mut child = std::process::Command::new(&fake)
            .args(["-n", "120", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let fake_pid = child.id();

        // Give the OS a moment to register the process, then confirm it is seen.
        let mut seen = false;
        for _ in 0..30 {
            if win::list_roblox_processes()
                .iter()
                .any(|p| p.pid == fake_pid)
            {
                seen = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert!(seen, "stand-in RobloxPlayerBeta.exe was not listed");

        // Enabling default method must force-close the running process first,
        // wait until it is gone, and then succeed in holding the mutexes.
        let state = AppState::default();
        let report = enable_multi_blocking(&state, "default".into()).unwrap();
        assert!(report.active);
        assert_eq!(report.method, "default");
        assert!(report.killed >= 1);
        assert_eq!(report.instances, 0);
        assert!(win::list_roblox_processes().is_empty());

        // The child has exited because it was terminated.
        let status = child.wait().unwrap();
        assert!(!status.success());

        cleanup_multi(&state);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
