use std::path::PathBuf;
use std::sync::Mutex as StdMutex;

use serde::{Deserialize, Serialize};
use tauri::{Manager, State, WebviewWindow};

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

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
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

    pub fn kill_all_roblox() -> (u32, u32) {
        let mut killed = 0;
        let mut failed = 0;
        for p in list_roblox_processes() {
            unsafe {
                let h = OpenProcess(PROCESS_TERMINATE, 0, p.pid);
                if h.is_null() {
                    failed += 1;
                    continue;
                }
                let ok = TerminateProcess(h, 1);
                CloseHandle(h);
                if ok != 0 {
                    killed += 1;
                } else {
                    failed += 1;
                }
            }
        }
        (killed, failed)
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
    pub fn kill_all_roblox() -> (u32, u32) {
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

    pub fn data_dir() -> PathBuf {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
        base.join("Roblox-Multi")
    }

    pub fn find_handle64() -> Option<PathBuf> {
        let mut candidates = vec![data_dir().join("handle64.exe")];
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
        let dest = data_dir().join("handle64.exe");
        if let Some(dir) = dest.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let script = std::env::temp_dir().join(format!("robolox-h64-{}.ps1", std::process::id()));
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
    use super::{
        AfkConfig, AFK_COUNTDOWN_SECS, AFK_TOOLTIP_EVENT, AFK_TOOLTIP_LABEL,
    };
    use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
    use std::sync::{Arc, Condvar, Mutex};
    use std::thread::JoinHandle;
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    use tauri::{AppHandle, Emitter};

    use windows_sys::Win32::Foundation::{HWND, LPARAM, POINT, RECT, TRUE};
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    use windows_sys::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        MapVirtualKeyW, SendInput, SetActiveWindow, SetFocus, VkKeyScanW, INPUT, INPUT_0,
        INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_EXTENDEDKEY,
        KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
        MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_RIGHTDOWN,
        MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_WHEEL, MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, MOUSEINPUT,
        MOUSE_EVENT_FLAGS,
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
        Key { vk: u16, extended: bool },
        MouseButton { down: u32, up: u32, data: u32 },
        Wheel(i32),
    }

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
            return Some(Action::Key { vk, extended });
        }
        if let Some(rest) = key.strip_prefix('f') {
            if let Ok(num) = rest.parse::<u32>() {
                if (1..=12).contains(&num) {
                    return Some(Action::Key {
                        vk: 0x70 + (num as u16) - 1,
                        extended: false,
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

    fn perform_action(action: Action, press_count: u32, stop: &AtomicBool) -> bool {
        let total = press_count.max(1);
        let mut completed = 0;
        for _ in 0..total {
            if stop.load(Ordering::SeqCst) {
                break;
            }
            let sent = match action {
                Action::Key { vk, extended } => {
                    let down = send_keyboard(vk, false, extended);
                    std::thread::sleep(Duration::from_millis(200));
                    let up = send_keyboard(vk, true, extended);
                    down && up
                }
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
            EnumWindows(
                Some(enum_proc),
                &mut all as *mut Vec<HWND> as LPARAM,
            );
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

    fn unix_now() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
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
                    last_run_flag.store(unix_now(), Ordering::SeqCst);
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
    use std::os::windows::process::CommandExt;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    pub const REPO: &str = "valency-studio/Roblox-Instance";
    pub const APP_EXE_NAME: &str = "Roblox Multi Instance.exe";

    fn run_ps(script: &str) -> Result<String, String> {
        let mut cmd = Command::new("powershell");
        cmd.args(["-NoProfile", "-NonInteractive", "-Command", script])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .creation_flags(CREATE_NO_WINDOW);
        let out = cmd.output().map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
        }
        Ok(String::from_utf8_lossy(&out.stdout).to_string())
    }

    pub fn fetch_latest() -> Result<(String, String, String), String> {
        let script = format!(
            "$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
try {{
  $r = Invoke-RestMethod -Uri 'https://api.github.com/repos/{repo}/releases/latest' -Headers @{{ 'User-Agent' = 'Roblox-Multi' }} -UseBasicParsing
  $asset = @($r.assets | Where-Object {{ $_.name -eq '{exe_name}' }})[0]
  if (-not $asset) {{ $asset = @($r.assets | Where-Object {{ $_.name -like '*-setup.exe' }})[0] }}
  if (-not $asset) {{ $asset = @($r.assets | Where-Object {{ $_.name -like '*.exe' }})[0] }}
  $url = if ($asset) {{ $asset.browser_download_url }} else {{ '' }}
  $body = if ($r.body) {{ $r.body }} else {{ '' }}
  ConvertTo-Json -Compress -Depth 3 @{{ version = ($r.tag_name -replace '^v', ''); changelog = $body; url = $url }}
}} catch {{ exit 1 }}
",
            repo = REPO,
            exe_name = APP_EXE_NAME
        );
        let raw = run_ps(&script)?;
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
Invoke-WebRequest -Uri '{url}' -OutFile '{dest}' -UseBasicParsing
",
            url = url.replace('\'', "''"),
            dest = dest.to_string_lossy().replace('\'', "''")
        );
        run_ps(&script)?;
        Ok(dest.to_path_buf())
    }

    pub fn run_installer(path: &Path) -> Result<(), String> {
        // NSIS: /S = silent install (tanpa dialog, otomatis).
        Command::new("cmd")
            .args(["/C", "start", "", path.to_string_lossy().as_ref(), "/S"])
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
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
        std::fs::rename(target, &old)
            .map_err(|e| format!("gagal menyiapkan update: {e}"))?;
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
        Command::new(target)
            .spawn()
            .map_err(|e| format!("gagal menjalankan ulang aplikasi: {e}"))?;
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
    pub const APP_EXE_NAME: &str = "Roblox Multi Instance.exe";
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
    s.len() == 7
        && s.starts_with('#')
        && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub mode: String,
    pub accent: String,
    pub lang: String,
    pub method: String,
    pub auto_enable: bool,
    pub kill_on_enable: bool,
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
            kill_on_enable: true,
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
        std::fs::write(&path, data).map_err(|e| e.to_string())
    }
}

fn settings_path() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    base.join("Roblox-Multi").join("tauri-settings.json")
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

fn cleanup(state: &AppState) {
    stop_h64(state);
    stop_afk(state);
    if let Ok(mut h) = state.handles.lock() {
        for x in h.drain(..) {
            win::close_handle(x);
        }
    }
}

impl Drop for AppState {
    fn drop(&mut self) {
        if let Ok(mut g) = self.h64_monitor.lock() {
            if let Some(m) = g.take() {
                m.stop();
            }
        }
        if let Ok(mut g) = self.afk_monitor.lock() {
            if let Some(m) = g.take() {
                m.stop();
            }
        }
        if let Ok(mut h) = self.handles.lock() {
            for x in h.drain(..) {
                win::close_handle(x);
            }
        }
    }
}

fn held_count(state: &AppState) -> usize {
    state.handles.lock().map(|h| h.len()).unwrap_or(0)
}

fn h64_running(state: &AppState) -> bool {
    state.h64_monitor.lock().map(|m| m.is_some()).unwrap_or(false)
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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ProcInfoOut {
    pid: u32,
    name: String,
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
    let instances = win::list_roblox_processes()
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
fn save_settings(state: State<'_, AppState>, settings: Settings) -> Result<(), String> {
    let clean = settings.sanitize();
    let _ = held_count(&state);
    clean.save()
}

#[tauri::command]
fn get_status(state: State<'_, AppState>) -> Report {
    make_report(&state, 0, 0)
}

#[tauri::command]
fn get_handle64_info(state: State<'_, AppState>) -> Handle64Info {
    handle64_info(&state)
}

#[tauri::command]
fn download_handle64(state: State<'_, AppState>) -> Result<Handle64Info, String> {
    h64::download()?;
    if let Ok(mut g) = state.h64_verified.lock() {
        *g = None;
    }
    Ok(handle64_info(&state))
}

#[tauri::command]
fn enable_multi(
    state: State<'_, AppState>,
    method: Option<String>,
    kill: bool,
) -> Result<Report, String> {
    let method = method.unwrap_or_else(|| "default".into());
    if h64_running(&state) || held_count(&state) == MUTEXES.len() {
        return Ok(make_report(&state, 0, 0));
    }

    if method == "handle64" {
        if !win::is_admin() {
            return Err("admin_required".into());
        }
        let exe = h64::find_handle64().ok_or_else(|| "handle64_missing".to_string())?;
        if !verify_fresh(&state, &exe) {
            return Err("handle64_untrusted".into());
        }
        let (killed, failed) = if kill {
            win::kill_all_roblox()
        } else {
            (0, 0)
        };
        let monitor = h64::start_monitor(exe);
        stop_h64(&state);
        if let Ok(mut m) = state.h64_monitor.lock() {
            *m = Some(monitor);
        }
        return Ok(make_report(&state, killed, failed));
    }

    let mut handles = state.handles.lock().map_err(|e| e.to_string())?;
    if handles.len() == MUTEXES.len() {
        return Ok(make_report(&state, 0, 0));
    }
    let (killed, failed) = if kill {
        win::kill_all_roblox()
    } else {
        (0, 0)
    };
    let mut created = Vec::new();
    for name in MUTEXES {
        match win::create_named_mutex(name) {
            Ok(h) => created.push(h),
            Err(e) => {
                for h in created {
                    win::close_handle(h);
                }
                return Err(e);
            }
        }
    }
    *handles = created;
    drop(handles);
    Ok(make_report(&state, killed, failed))
}

#[tauri::command]
fn disable_multi(state: State<'_, AppState>) -> Result<Report, String> {
    cleanup(&state);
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
fn start_anti_afk(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    key: String,
    press_count: u32,
    interval: u32,
) -> Result<AfkStatus, String> {
    if !afk::is_valid_key(&key) {
        return Err("invalid_key".into());
    }
    let config = AfkConfig {
        key: key.trim().to_lowercase(),
        press_count: press_count.clamp(1, 10),
        interval_minutes: interval.clamp(1, 120),
    };
    stop_afk(&state);
    let monitor = afk::start(config, app)?;
    if let Ok(mut g) = state.afk_monitor.lock() {
        *g = Some(monitor);
    }
    Ok(afk_status(&state))
}

#[tauri::command]
fn poll_afk_tooltip(state: State<'_, AppState>) -> u32 {
    match state.afk_monitor.lock() {
        Ok(g) => g.as_ref().map(|m| m.countdown()).unwrap_or(0),
        Err(_) => 0,
    }
}

#[tauri::command]
fn stop_anti_afk(state: State<'_, AppState>) -> AfkStatus {
    stop_afk(&state);
    afk_status(&state)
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
    win::list_roblox_processes()
        .into_iter()
        .map(|p| ProcInfoOut {
            pid: p.pid,
            name: p.name,
        })
        .collect()
}

#[tauri::command]
fn kill_all(state: State<'_, AppState>) -> Report {
    let (killed, failed) = win::kill_all_roblox();
    make_report(&state, killed, failed)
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
        .split(|c| c == '.' || c == '-' || c == '+')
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

fn asset_kind(url: &str) -> &'static str {
    let name = url.rsplit('/').next().unwrap_or("");
    if name.eq_ignore_ascii_case(updater::APP_EXE_NAME) {
        "exe"
    } else {
        "installer"
    }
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

#[tauri::command]
fn check_update() -> Result<UpdateInfo, String> {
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
fn download_update(state: State<'_, AppState>, url: String) -> Result<String, String> {
    let allowed = url.starts_with("https://github.com/")
        || url.starts_with("https://objects.githubusercontent.com/");
    if !allowed {
        return Err("URL not allowed".into());
    }
    let kind = asset_kind(&url);
    let dest = update_file(kind);
    updater::download(&url, &dest)?;
    if let Ok(mut g) = state.update_kind.lock() {
        *g = Some(kind.to_string());
    }
    Ok(dest.to_string_lossy().to_string())
}

#[tauri::command]
fn install_update(state: State<'_, AppState>) -> Result<(), String> {
    let kind = state
        .update_kind
        .lock()
        .ok()
        .and_then(|mut g| g.take())
        .unwrap_or_else(|| "installer".to_string());
    cleanup(&state);
    if kind == "exe" {
        let src = update_file("exe");
        if !src.is_file() {
            return Err("update_missing".into());
        }
        let target = std::env::current_exe().map_err(|e| e.to_string())?;
        updater::replace_and_restart(&src, &target)?;
    } else {
        let path = update_file("installer");
        if !path.is_file() {
            return Err("update_missing".into());
        }
        updater::run_installer(&path)?;
    }
    std::process::exit(0);
}

#[tauri::command]
fn open_url(url: String) -> Result<(), String> {
    let allowed = url.starts_with("https://www.roblox.com")
        || url.starts_with("https://wearedevs.net")
        || url.starts_with("https://trakteer.id");
    if !allowed {
        return Err("URL not allowed".into());
    }
    #[cfg(windows)]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", &url])
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(not(windows))]
    {
        let _ = url;
    }
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    updater::cleanup_old_exe();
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
            if window.label() == "main"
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
