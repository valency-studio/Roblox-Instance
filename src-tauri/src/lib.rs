use std::path::PathBuf;
use std::sync::Mutex as StdMutex;

use serde::{Deserialize, Serialize};
use tauri::{State, WebviewWindow};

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
        base.join("rOBLOX-Multi")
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
  $r = Invoke-RestMethod -Uri 'https://api.github.com/repos/{repo}/releases/latest' -Headers @{{ 'User-Agent' = 'rOBLOX-Multi' }} -UseBasicParsing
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
    base.join("rOBLOX-Multi").join("tauri-settings.json")
}

// ---------------------------------------------------------------------------
// App state
// ---------------------------------------------------------------------------

#[derive(Default)]
struct AppState {
    handles: StdMutex<Vec<isize>>,
    h64_monitor: StdMutex<Option<h64::Monitor>>,
    h64_verified: StdMutex<Option<(String, bool)>>,
    update_kind: StdMutex<Option<String>>,
}

fn stop_h64(state: &AppState) {
    let mon = state.h64_monitor.lock().ok().and_then(|mut g| g.take());
    if let Some(m) = mon {
        m.stop();
    }
}

fn cleanup(state: &AppState) {
    stop_h64(state);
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
    Report {
        killed,
        failed,
        held,
        instances,
        active,
        method: method.to_string(),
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
            if ["home", "settings", "about"].contains(&v) {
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
