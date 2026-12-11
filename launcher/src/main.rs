#![windows_subsystem = "windows"]
//! Pocket-iOS.exe — 1-click setup, installer and updater for Pocket-iOS on GTA VI.
//!
//! v1.1.01: adds a status panel, drag & drop install, guide links, a launcher
//! update check and one-click self-update.

use std::collections::HashMap;
use std::env;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const VERSION: &str = "1.1.01";
const RELEASES_PAGE: &str = "https://github.com/FaZeBuns/Pocket-iOS-GTA6/releases/latest";
const RELEASE_API: &str = "https://api.github.com/repos/FaZeBuns/Pocket-iOS-GTA6/releases/latest";
const LAUNCHER_ASSET: &str = "https://github.com/FaZeBuns/Pocket-iOS-GTA6/releases/latest/download/Pocket-iOS-Launcher.exe";
const BUNDLE_ASSET: &str = "https://github.com/FaZeBuns/Pocket-iOS-GTA6/releases/latest/download/Pocket-iOS.exe.zip";
const SETUP_DOC: &str = "https://github.com/FaZeBuns/Pocket-iOS-GTA6/blob/main/docs/SETUP.md";
const VPHONE_RELEASES: &str = "https://github.com/atomsprout/vphone-windows/releases";

// Fallback copies of the helper scripts, so a launcher-only download still works.
const INSTALL_PY: &str = include_str!("../../scripts/install_ipa.py");
const PREWARM_PY: &str = include_str!("../../scripts/prewarm_pocket_ios.py");

fn exe_dir() -> PathBuf {
    env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn load_config(path: &Path) -> HashMap<String, String> {
    let mut map = HashMap::new();
    if let Ok(txt) = fs::read_to_string(path) {
        for line in txt.lines() {
            if let Some((k, v)) = line.split_once('=') {
                let k = k.trim().to_ascii_uppercase();
                let v = v.trim().trim_matches('"').to_owned();
                if !k.is_empty() && !v.is_empty() {
                    map.insert(k, v);
                }
            }
        }
    }
    map
}

fn save_config(path: &Path, map: &HashMap<String, String>) {
    let mut out = String::new();
    for key in ["GAME_DIR", "LARP_DIR", "VPHONE_APP", "VPHONE_VM"] {
        if let Some(v) = map.get(key) {
            out.push_str(&format!("{key}={v}\n"));
        }
    }
    let _ = fs::write(path, out);
}

fn auto_find(candidates: &[PathBuf], check_file: &str) -> Option<String> {
    for c in candidates {
        if c.join(check_file).is_file() {
            return Some(c.to_string_lossy().into_owned());
        }
    }
    None
}

/// Instant (<10ms) check of known common locations — never blocks startup!
fn quick_detect(root: &Path, cfg: &mut HashMap<String, String>) {
    let parent = root.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| root.to_path_buf());
    let up = env::var("USERPROFILE").map(PathBuf::from).ok();
    let la = env::var("LOCALAPPDATA").map(PathBuf::from).ok();

    if !cfg.get("LARP_DIR").is_some_and(|d| Path::new(d).join("larp.exe").is_file()) {
        if let Some(d) = auto_find(
            &[
                root.join("bin"),
                root.join("larp-phone-arcade").join("bin"),
                parent.join("larp-phone-arcade").join("bin"),
            ],
            "larp.exe",
        ) {
            cfg.insert("LARP_DIR".into(), d);
        }
    }
    if !cfg.get("VPHONE_APP").is_some_and(|d| Path::new(d).join("vphone.ps1").is_file()) {
        if let Some(d) = auto_find(
            &[
                root.join("vphone-runtime").join("app"),
                parent.join("vphone-runtime").join("app"),
                root.join("app"),
            ],
            "vphone.ps1",
        ) {
            cfg.insert("VPHONE_APP".into(), d);
        }
    }
    if !cfg.get("GAME_DIR").is_some_and(|d| Path::new(d).join("game_scarlett_master.exe").is_file()) {
        let mut game_cands = Vec::new();
        for letter in [b'E', b'C', b'D', b'F', b'G'] {
            let drv = PathBuf::from(format!("{}:\\", letter as char));
            game_cands.push(drv.join("Gamefiles").join("MyAssets"));
            game_cands.push(drv.join("Gamefiles"));
            game_cands.push(drv.join("GTA6").join("MyAssets"));
            game_cands.push(drv.join("Games").join("GTA6").join("MyAssets"));
        }
        if let Some(d) = auto_find(&game_cands, "game_scarlett_master.exe") {
            cfg.insert("GAME_DIR".into(), d);
        }
    }
    if !cfg.get("VPHONE_VM").is_some_and(|d| Path::new(d).join("Disk.img").is_file()) {
        let mut vm_cands = vec![root.join("vphone-ios27"), parent.join("vphone-ios27")];
        if let Some(ref u) = up {
            vm_cands.push(u.join("vphone-ios27"));
            vm_cands.push(u.join("Desktop").join("vphone-ios27"));
        }
        if let Some(ref l) = la {
            vm_cands.push(l.join("vphone-windows").join("vm-ios27"));
        }
        if let Some(d) = auto_find(&vm_cands, "Disk.img") {
            cfg.insert("VPHONE_VM".into(), d);
        }
    }
}

fn python_cmd() -> Option<&'static str> {
    for name in ["python", "py"] {
        if let Ok(o) = Command::new(name)
            .arg("--version")
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        {
            let txt = String::from_utf8_lossy(&o.stdout).to_ascii_lowercase()
                + &String::from_utf8_lossy(&o.stderr).to_ascii_lowercase();
            if o.status.success() && txt.contains("python") {
                return Some(if name == "py" { "py" } else { "python" });
            }
        }
    }
    None
}

fn curl_bin() -> String {
    let native = PathBuf::from(r"C:\Windows\System32\curl.exe");
    if native.is_file() {
        native.to_string_lossy().into_owned()
    } else {
        "curl.exe".to_owned()
    }
}

fn http_get(url: &str) -> Option<String> {
    let out = Command::new(curl_bin())
        .args([
            "-fsSL",
            "--max-time",
            "8",
            "-H",
            "User-Agent: Pocket-iOS-Launcher",
            "-H",
            "Accept: application/vnd.github+json",
            url,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn json_string_field(json: &str, field: &str) -> Option<String> {
    let key = format!("\"{field}\"");
    let after = &json[json.find(&key)? + key.len()..];
    let rest = after[after.find(':')? + 1..].trim_start();
    let rest = rest.strip_prefix('"')?;
    Some(rest[..rest.find('"')?].to_owned())
}

fn version_parts(v: &str) -> Vec<u64> {
    v.trim_start_matches(['v', 'V'])
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<u64>().ok())
        .collect()
}

fn is_newer(remote: &str, local: &str) -> bool {
    let mut a = version_parts(remote);
    let mut b = version_parts(local);
    if a.is_empty() {
        return false;
    }
    let n = a.len().max(b.len());
    a.resize(n, 0);
    b.resize(n, 0);
    a > b
}

fn update_state_path() -> PathBuf {
    env::temp_dir().join("pocket_ios_update_state.txt")
}

fn write_update_state(text: &str) {
    let _ = fs::write(update_state_path(), text);
}

/// Ask GitHub for the newest tag. Writes AVAILABLE / CURRENT / OFFLINE for the GUI.
fn run_update_check() {
    let state = match http_get(RELEASE_API) {
        Some(json) => match json_string_field(&json, "tag_name") {
            Some(tag) => {
                if is_newer(&tag, VERSION) {
                    format!("AVAILABLE {tag}")
                } else {
                    format!("CURRENT {tag}")
                }
            }
            None => "OFFLINE no tag".to_owned(),
        },
        None => "OFFLINE".to_owned(),
    };
    write_update_state(&state);
}

fn latest_tag_cached() -> Option<String> {
    let text = fs::read_to_string(update_state_path()).ok()?;
    let first = text.lines().next()?.trim().to_owned();
    if first.starts_with("AVAILABLE ") {
        Some(first["AVAILABLE ".len()..].trim().to_owned())
    } else {
        None
    }
}

fn message_box(title: &str, text: &str) {
    let ps = format!(
        "Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.MessageBox]::Show('{}','{}') | Out-Null",
        text.replace('\'', "''"),
        title.replace('\'', "''")
    );
    let _ = Command::new("powershell")
        .args(["-NoProfile", "-STA", "-Command", &ps])
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .output();
}

fn open_url(url: &str) {
    let _ = Command::new("cmd")
        .args(["/C", "start", "", url])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}

/// Make sure the helper scripts and the IPA folder exist next to the launcher.
fn ensure_layout(root: &Path) {
    let ipa_dir = root.join("IPA");
    let _ = fs::create_dir_all(&ipa_dir);
    let readme = ipa_dir.join("README.txt");
    if !readme.is_file() {
        let _ = fs::write(
            &readme,
            "Drop decrypted .ipa files in this folder.\n\
             Pocket-iOS.exe installs every new .ipa here on the next launch.\n\
             You can also drag .ipa files onto Pocket-iOS.exe.\n\n\
             Use only decrypted .ipa files that you own.\n",
        );
    }
    let scripts = root.join("scripts");
    let _ = fs::create_dir_all(&scripts);
    for (name, body) in [
        ("install_ipa.py", INSTALL_PY),
        ("prewarm_pocket_ios.py", PREWARM_PY),
    ] {
        let path = scripts.join(name);
        let current = fs::read_to_string(&path).unwrap_or_default();
        if current != body {
            let _ = fs::write(&path, body);
        }
    }
}

fn qemu_running() -> bool {
    Command::new("tasklist")
        .args(["/FI", "IMAGENAME eq qemu-system-aarch64.exe"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .to_ascii_lowercase()
                .contains("qemu-system-aarch64.exe")
        })
        .unwrap_or(false)
}

fn start_headless_ios(vphone_app: &str, vphone_vm: &str) {
    if qemu_running() {
        return;
    }
    let ps1 = Path::new(vphone_app).join("vphone.ps1");
    let _ = Command::new("powershell")
        .args([
            "-NoProfile",
            "-WindowStyle",
            "Hidden",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
            &ps1.to_string_lossy(),
            "-VM",
            vphone_vm,
            "-NoBar",
        ])
        .env("REIMS_VGPU_SHM", "1")
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

fn stop_headless_ios(vphone_app: &str, vphone_vm: &str) {
    let cmd = Path::new(vphone_app).join("vphone.cmd");
    if cmd.is_file() {
        let _ = Command::new("cmd")
            .args(["/C", &cmd.to_string_lossy(), "-VM", vphone_vm, "-Stop"])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
    }
}

fn create_vm(cfg: &HashMap<String, String>) {
    if let Some(app) = cfg.get("VPHONE_APP") {
        let ps1 = Path::new(app).join("vphone.ps1");
        if ps1.is_file() {
            let _ = Command::new("powershell")
                .args([
                    "-NoProfile",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-File",
                    &ps1.to_string_lossy(),
                    "-Gui",
                ])
                .status();
            return;
        }
    }
    message_box(
        "iOS 27 VM creator not found",
        "The vphone runtime is not in this folder. Download the full Pocket-iOS zip (260 MB) from the Releases page, then open the Setup Guide.",
    );
    open_url(VPHONE_RELEASES);
}

fn pick_ipa_files() -> Vec<PathBuf> {
    let ps = "Add-Type -AssemblyName System.Windows.Forms; \
              $d = New-Object System.Windows.Forms.OpenFileDialog; \
              $d.Title = 'Select decrypted .ipa file(s) to install onto Pocket-iOS'; \
              $d.Filter = 'iOS App Packages (*.ipa)|*.ipa|All Files (*.*)|*.*'; \
              $d.Multiselect = $true; \
              if ($d.ShowDialog() -eq 'OK') { $d.FileNames | ForEach-Object { Write-Output $_ } }";
    let out = Command::new("powershell")
        .args(["-NoProfile", "-STA", "-Command", ps])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    match out {
        Ok(o) => String::from_utf8_lossy(&o.stdout)
            .lines()
            .map(|l| PathBuf::from(l.trim()))
            .filter(|p| p.is_file())
            .collect(),
        Err(_) => Vec::new(),
    }
}

/// Install .ipa files onto Disk.img. `quiet` hides the console (auto-install).
fn install_ipas(root: &Path, app: &str, vm: &str, ipas: &[PathBuf], keep_running: bool, quiet: bool) -> bool {
    let Some(py) = python_cmd() else {
        message_box(
            "Python 3 is required",
            "Pocket-iOS needs Python 3 to install .ipa apps.\n\nInstall it from python.org (tick 'Add python.exe to PATH'), then try again.",
        );
        open_url("https://www.python.org/downloads/windows/");
        return false;
    };
    let script = root.join("scripts").join("install_ipa.py");
    let mut cmd = Command::new("cmd");
    cmd.arg("/C")
        .arg(py)
        .arg(&script)
        .args(["--vphone-app", app, "--vm", vm]);
    if keep_running {
        cmd.arg("--keep-running");
    }
    for ipa in ipas {
        cmd.arg(ipa);
    }
    if quiet {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.status().map(|s| s.success()).unwrap_or(false)
}

/// Returns (files to install, names skipped because virtual iOS cannot run them).
fn pending_ipas(root: &Path, vm: &str) -> (Vec<(PathBuf, String)>, Vec<String>) {
    let ipas_dir = root.join("IPA");
    let log = Path::new(vm).join(".pocket_ios_installed_ipas.txt");
    let already: std::collections::HashSet<String> = fs::read_to_string(&log)
        .unwrap_or_default()
        .lines()
        .map(|l| l.trim().to_owned())
        .filter(|l| !l.is_empty())
        .collect();
    let mut pending: Vec<(PathBuf, String)> = Vec::new();
    let mut skipped: Vec<String> = Vec::new();
    for path in fs::read_dir(&ipas_dir)
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
    {
        let Some(fname) = path.file_name().and_then(|n| n.to_str()).map(str::to_owned) else {
            continue;
        };
        let lower = fname.to_ascii_lowercase();
        if !lower.ends_with(".ipa") {
            continue;
        }
        if lower.contains("gd_")
            || lower.contains("geometry")
            || lower.contains("jetpack")
            || lower.contains("ktb_")
        {
            skipped.push(fname);
            continue;
        }
        let size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        let key = format!("{lower}|{size}");
        if !already.contains(&key) {
            pending.push((path, key));
        }
    }
    pending.sort_by(|a, b| a.1.cmp(&b.1));
    (pending, skipped)
}

fn mark_ipas_installed(vm: &str, keys: &[String]) {
    let log = Path::new(vm).join(".pocket_ios_installed_ipas.txt");
    let mut all: std::collections::HashSet<String> = fs::read_to_string(&log)
        .unwrap_or_default()
        .lines()
        .map(|l| l.trim().to_owned())
        .filter(|l| !l.is_empty())
        .collect();
    for k in keys {
        all.insert(k.clone());
    }
    let mut list: Vec<String> = all.into_iter().collect();
    list.sort();
    let _ = fs::write(&log, list.join("\n") + "\n");
}

fn self_update(root: &Path) {
    let new_exe = root.join("Pocket-iOS.new.exe");
    let _ = fs::remove_file(&new_exe);
    let ok = Command::new(curl_bin())
        .args([
            "-fL",
            "--max-time",
            "180",
            "-o",
            &new_exe.to_string_lossy(),
            LAUNCHER_ASSET,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    let valid = fs::read(&new_exe)
        .map(|b| b.len() > 100_000 && b.starts_with(b"MZ"))
        .unwrap_or(false);
    if !ok || !valid {
        let _ = fs::remove_file(&new_exe);
        message_box(
            "Update failed",
            "Pocket-iOS could not download the new launcher.\n\nThe Releases page will open so you can download it by hand.",
        );
        open_url(RELEASES_PAGE);
        return;
    }
    let bat = root.join("pocket-ios-update.cmd");
    let body = format!(
        "@echo off\r\n\
         ping -n 3 127.0.0.1 >nul\r\n\
         taskkill /f /im Pocket-iOS.exe >nul 2>&1\r\n\
         ping -n 2 127.0.0.1 >nul\r\n\
         move /y \"{new}\" \"{exe}\" >nul\r\n\
         start \"\" \"{exe}\"\r\n\
         del \"%~f0\"\r\n",
        new = new_exe.display(),
        exe = root.join("Pocket-iOS.exe").display()
    );
    if fs::write(&bat, body).is_ok() {
        let _ = Command::new("cmd")
            .args(["/C", &bat.to_string_lossy()])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
        thread::sleep(Duration::from_millis(400));
        std::process::exit(0);
    }
    message_box("Update failed", "Could not replace Pocket-iOS.exe. Download it from the Releases page.");
    open_url(RELEASES_PAGE);
}

/// Download the full 260 MB runtime bundle in a visible window, then unpack it.
fn download_runtime(root: &Path) {
    let bat = root.join("pocket-ios-runtime-download.cmd");
    // The release zip has a Pocket-iOS/ wrapper. Unpack to TEMP, then copy the
    // inner folder into this one, so the existing bin/ and vphone-runtime/ update.
    let body = format!(
        "@echo off\r\n\
         title Pocket-iOS - downloading runtime files\r\n\
         set \"ZIP=%TEMP%\\Pocket-iOS.exe.zip\"\r\n\
         set \"UNPACK=%TEMP%\\pios-bundle\"\r\n\
         echo Downloading Pocket-iOS runtime (about 259 MB)...\r\n\
         curl.exe -fL --progress-bar -o \"%ZIP%\" \"{url}\"\r\n\
         if errorlevel 1 (echo Download failed. & pause & exit /b 1)\r\n\
         if exist \"%UNPACK%\" rmdir /s /q \"%UNPACK%\"\r\n\
         echo Unpacking...\r\n\
         powershell -NoProfile -ExecutionPolicy Bypass -Command \"Expand-Archive -Force -LiteralPath '%ZIP%' -DestinationPath '%UNPACK%'\"\r\n\
         if errorlevel 1 (echo Unpack failed. & pause & exit /b 1)\r\n\
         set \"SRC=%UNPACK%\\Pocket-iOS\"\r\n\
         if not exist \"%SRC%\\Pocket-iOS.exe\" set \"SRC=%UNPACK%\"\r\n\
         echo Copying runtime files into this folder...\r\n\
         robocopy \"%SRC%\" \"%~dp0.\" /E /NFL /NDL /NJH /NJS /NP\r\n\
         if errorlevel 8 (echo Copy failed. & pause & exit /b 1)\r\n\
         rmdir /s /q \"%UNPACK%\"\r\n\
         del /q \"%ZIP%\"\r\n\
         echo Done. Starting Pocket-iOS.exe...\r\n\
         start \"\" \"%~dp0Pocket-iOS.exe\"\r\n\
         del \"%~f0\"\r\n",
        url = BUNDLE_ASSET
    );
    if fs::write(&bat, body).is_ok() {
        let _ = Command::new("cmd").args(["/C", &bat.to_string_lossy()]).spawn();
    }
}

/// Dark-mode native WinForms window. Returns the action the user picked.
fn show_launcher_gui(
    cfg: &mut HashMap<String, String>,
    root: &Path,
    ipa_count: usize,
    dropped: usize,
) -> String {
    let game = cfg.get("GAME_DIR").cloned().unwrap_or_default();
    let vm = cfg.get("VPHONE_VM").cloned().unwrap_or_default();
    let esc = |s: &str| s.replace('\'', "''");

    let ps = PS_TEMPLATE
        .replace("__VER__", VERSION)
        .replace("__GAME__", &esc(&game))
        .replace("__VM__", &esc(&vm))
        .replace("__ROOT__", &esc(&root.to_string_lossy()))
        .replace("__STATE__", &esc(&update_state_path().to_string_lossy()))
        .replace("__PYOK__", if python_cmd().is_some() { "TRUE" } else { "FALSE" })
        .replace("__IPA_COUNT__", &ipa_count.to_string())
        .replace("__DROPPED__", &dropped.to_string());

    let out = Command::new("powershell")
        .args(["-NoProfile", "-STA", "-Command", &ps])
        .creation_flags(CREATE_NO_WINDOW)
        .output();

    let mut action = "CANCEL".to_owned();
    if let Ok(o) = out {
        for line in String::from_utf8_lossy(&o.stdout).lines() {
            if let Some((k, v)) = line.split_once('=') {
                let v = v.trim().to_owned();
                match k {
                    "ACTION" => action = v,
                    "DROP_IPA" if !v.is_empty() => {
                        // Queued for install in main(); stored with a counter suffix.
                        let n = cfg.keys().filter(|x| x.starts_with("DROP_IPA_")).count();
                        cfg.insert(format!("DROP_IPA_{n}"), v);
                    }
                    _ if !v.is_empty() => {
                        cfg.insert(k.to_owned(), v);
                    }
                    _ => {}
                }
            }
        }
    }
    action
}

fn take_dropped(cfg: &mut HashMap<String, String>) -> Vec<PathBuf> {
    let mut keys: Vec<String> = cfg
        .keys()
        .filter(|k| k.starts_with("DROP_IPA_"))
        .cloned()
        .collect();
    keys.sort();
    let mut out = Vec::new();
    for k in keys {
        if let Some(v) = cfg.remove(&k) {
            out.push(PathBuf::from(v));
        }
    }
    out
}

const PS_TEMPLATE: &str = r#"
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
[System.Windows.Forms.Application]::EnableVisualStyles()

$f = New-Object System.Windows.Forms.Form
$f.Text = 'Pocket-iOS v__VER__ for GTA VI'
$f.ClientSize = New-Object System.Drawing.Size(584, 610)
$f.StartPosition = 'CenterScreen'
$f.FormBorderStyle = 'FixedDialog'
$f.MaximizeBox = $false
$f.BackColor = [System.Drawing.Color]::FromArgb(16, 18, 26)
$f.ForeColor = [System.Drawing.Color]::White
$f.TopMost = $true
$f.Add_Shown({ $f.TopMost = $false; $f.Activate() })

$title = New-Object System.Windows.Forms.Label
$title.Text = 'POCKET-iOS  FOR  GTA VI'
$title.Font = New-Object System.Drawing.Font('Segoe UI', 17, [System.Drawing.FontStyle]::Bold)
$title.ForeColor = [System.Drawing.Color]::FromArgb(84, 198, 255)
$title.Location = New-Object System.Drawing.Point(22, 12)
$title.AutoSize = $true
$f.Controls.Add($title)

$sub = New-Object System.Windows.Forms.Label
$sub.Text = 'v__VER__  |  Real headless iOS 27 on GTA VI 3D phone  |  Zero second windows'
$sub.Font = New-Object System.Drawing.Font('Segoe UI', 9)
$sub.ForeColor = [System.Drawing.Color]::FromArgb(160, 175, 200)
$sub.Location = New-Object System.Drawing.Point(24, 44)
$sub.AutoSize = $true
$f.Controls.Add($sub)

$drop = New-Object System.Windows.Forms.Panel
$drop.Location = New-Object System.Drawing.Point(22, 68)
$drop.Size = New-Object System.Drawing.Size(540, 44)
$drop.BorderStyle = 'FixedSingle'
$drop.BackColor = [System.Drawing.Color]::FromArgb(24, 30, 44)
$f.Controls.Add($drop)

$dropLbl = New-Object System.Windows.Forms.Label
$dropLbl.Text = 'DROP .IPA FILES OR FOLDERS HERE   (or drag them onto Pocket-iOS.exe)'
$dropLbl.Font = New-Object System.Drawing.Font('Segoe UI', 9, [System.Drawing.FontStyle]::Bold)
$dropLbl.ForeColor = [System.Drawing.Color]::FromArgb(120, 200, 255)
$dropLbl.TextAlign = 'MiddleCenter'
$dropLbl.Dock = 'Fill'
$drop.Controls.Add($dropLbl)

function MakeRow($y, $label, $val) {
    $l = New-Object System.Windows.Forms.Label
    $l.Text = $label
    $l.Font = New-Object System.Drawing.Font('Segoe UI', 9, [System.Drawing.FontStyle]::Bold)
    $l.ForeColor = [System.Drawing.Color]::FromArgb(205, 218, 238)
    $l.Location = New-Object System.Drawing.Point(22, $y)
    $l.AutoSize = $true
    $f.Controls.Add($l)

    $tb = New-Object System.Windows.Forms.TextBox
    $tb.Text = $val
    $tb.Location = New-Object System.Drawing.Point(22, ($y + 20))
    $tb.Size = New-Object System.Drawing.Size(452, 24)
    $tb.BackColor = [System.Drawing.Color]::FromArgb(28, 32, 44)
    $tb.ForeColor = [System.Drawing.Color]::White
    $tb.BorderStyle = 'FixedSingle'
    $f.Controls.Add($tb)

    $btn = New-Object System.Windows.Forms.Button
    $btn.Text = 'Browse...'
    $btn.Location = New-Object System.Drawing.Point(480, ($y + 19))
    $btn.Size = New-Object System.Drawing.Size(82, 26)
    $btn.FlatStyle = 'Flat'
    $btn.FlatAppearance.BorderColor = [System.Drawing.Color]::FromArgb(72, 82, 108)
    $btn.BackColor = [System.Drawing.Color]::FromArgb(42, 48, 66)
    $btn.ForeColor = [System.Drawing.Color]::White
    $btn.Add_Click({
        $d = New-Object System.Windows.Forms.FolderBrowserDialog
        $d.Description = $label
        if ($d.ShowDialog() -eq 'OK') { $tb.Text = $d.SelectedPath }
    }.GetNewClosure())
    $f.Controls.Add($btn)
    return $tb
}

$tbGame = MakeRow 118 'GTA VI game folder (contains game_scarlett_master.exe)' '__GAME__'
$tbVm   = MakeRow 174 'Virtual iPhone folder (contains Disk.img)' '__VM__'

$status = New-Object System.Windows.Forms.Label
$status.Font = New-Object System.Drawing.Font('Consolas', 8.5)
$status.Location = New-Object System.Drawing.Point(22, 228)
$status.Size = New-Object System.Drawing.Size(540, 96)
$status.ForeColor = [System.Drawing.Color]::FromArgb(190, 205, 228)
$f.Controls.Add($status)

$script:pyOk = ('__PYOK__' -eq 'TRUE')
$script:droppedIpas = @()
$script:droppedCount = __DROPPED__

function Mark($ok, $text) {
    if ($ok) { return '[ READY ]  ' + $text } else { return '[ MISS ]  ' + $text }
}

function HasPath($p) {
    if ([string]::IsNullOrWhiteSpace($p)) { return $false }
    try { return Test-Path -LiteralPath $p } catch { return $false }
}

function HasFile($dir, $name) {
    if ([string]::IsNullOrWhiteSpace($dir)) { return $false }
    try { return Test-Path -LiteralPath (Join-Path $dir $name) } catch { return $false }
}

function RefreshStatus() {
    $gOk = HasFile $tbGame.Text 'game_scarlett_master.exe'
    $vOk = HasFile $tbVm.Text 'Disk.img'
    $lOk = HasFile '__ROOT__' 'bin\larp.exe'
    $rOk = HasFile '__ROOT__' 'vphone-runtime\app\vphone.ps1'

    $lines = @(
        (Mark $gOk 'GTA VI game folder'),
        (Mark $lOk 'GTA VI runtime (bin\larp.exe)'),
        (Mark $rOk 'iOS runtime (vphone-runtime)'),
        (Mark $vOk 'Virtual iPhone (Disk.img)'),
        (Mark $script:pyOk 'Python 3'),
        ('[ INFO  ]  Apps queued (IPA folder): __IPA_COUNT__')
    )
    if ($script:droppedIpas.Count -gt 0 -or $script:droppedCount -gt 0) {
        $lines += ('[ INFO  ]  Dropped to install: ' + ([Math]::Max($script:droppedIpas.Count, $script:droppedCount)))
    }
    $status.Text = ($lines -join "`r`n")
    if ($gOk -and $vOk -and $lOk -and $rOk) {
        $status.ForeColor = [System.Drawing.Color]::FromArgb(120, 230, 160)
    } else {
        $status.ForeColor = [System.Drawing.Color]::FromArgb(210, 200, 170)
    }
}
$tbGame.Add_TextChanged({ RefreshStatus })
$tbVm.Add_TextChanged({ RefreshStatus })
RefreshStatus

$enterHandler = {
    param($s, $e)
    if ($e.Data.GetDataPresent([System.Windows.Forms.DataFormats]::FileDrop)) { $e.Effect = 'Copy' }
}
$dropHandler = {
    param($s, $e)
    $items = $e.Data.GetData([System.Windows.Forms.DataFormats]::FileDrop)
    foreach ($p in $items) {
        if (HasFile $p 'game_scarlett_master.exe') { $tbGame.Text = $p }
        elseif (HasFile $p 'Disk.img') { $tbVm.Text = $p }
        elseif ($p -like '*.ipa') { $script:droppedIpas += $p }
    }
    if ($script:droppedIpas.Count -gt 0) {
        $dropLbl.Text = ('DROP .IPA FILES HERE   |   ' + $script:droppedIpas.Count + ' ready to install')
        $dropLbl.ForeColor = [System.Drawing.Color]::FromArgb(120, 255, 170)
    }
    RefreshStatus
}

# Accept a drop anywhere in the window, including the drop panel and the buttons.
function EnableDrop($c) {
    $c.AllowDrop = $true
    $c.Add_DragEnter($enterHandler)
    $c.Add_DragDrop($dropHandler)
    foreach ($child in $c.Controls) { EnableDrop $child }
}

$script:action = 'CANCEL'

$btnPlay = New-Object System.Windows.Forms.Button
$btnPlay.Text = 'SETUP  +  PLAY POCKET-iOS'
$btnPlay.Font = New-Object System.Drawing.Font('Segoe UI', 13, [System.Drawing.FontStyle]::Bold)
$btnPlay.Location = New-Object System.Drawing.Point(22, 330)
$btnPlay.Size = New-Object System.Drawing.Size(540, 50)
$btnPlay.FlatStyle = 'Flat'
$btnPlay.FlatAppearance.BorderSize = 0
$btnPlay.BackColor = [System.Drawing.Color]::FromArgb(46, 164, 79)
$btnPlay.ForeColor = [System.Drawing.Color]::White
$btnPlay.Add_Click({
    if (-not (HasFile $tbGame.Text 'game_scarlett_master.exe')) {
        $d = New-Object System.Windows.Forms.FolderBrowserDialog
        $d.Description = 'Select your GTA VI folder (containing game_scarlett_master.exe)'
        if ($d.ShowDialog() -ne 'OK') { return }
        $tbGame.Text = $d.SelectedPath
        if (-not (HasFile $tbGame.Text 'game_scarlett_master.exe')) {
            [System.Windows.Forms.MessageBox]::Show('Could not find game_scarlett_master.exe in that folder.', 'Pocket-iOS')
            return
        }
    }
    if (-not (HasFile $tbVm.Text 'Disk.img')) {
        $ans = [System.Windows.Forms.MessageBox]::Show(
            'No virtual iPhone (Disk.img) is selected yet.' + [Environment]::NewLine + [Environment]::NewLine +
            'Yes  = open the guided iOS 27 VM creator now.' + [Environment]::NewLine +
            'No   = browse for an existing VM folder.',
            'Pocket-iOS Setup',
            [System.Windows.Forms.MessageBoxButtons]::YesNoCancel,
            [System.Windows.Forms.MessageBoxIcon]::Question
        )
        if ($ans -eq 'Yes') { $script:action = 'CREATE_VM'; $f.Close(); return }
        if ($ans -eq 'No') {
            $d = New-Object System.Windows.Forms.FolderBrowserDialog
            $d.Description = 'Select your virtual iPhone folder (containing Disk.img)'
            if ($d.ShowDialog() -ne 'OK') { return }
            $tbVm.Text = $d.SelectedPath
            if (-not (HasFile $tbVm.Text 'Disk.img')) {
                [System.Windows.Forms.MessageBox]::Show('Could not find Disk.img in that folder.', 'Pocket-iOS')
                return
            }
        } else { return }
    }
    $script:action = 'PLAY'
    $f.Close()
})
$f.Controls.Add($btnPlay)

function MakeSmall($text, $x, $y, $w, $r, $g, $b, $action) {
    $btn = New-Object System.Windows.Forms.Button
    $btn.Text = $text
    $btn.Font = New-Object System.Drawing.Font('Segoe UI', 9, [System.Drawing.FontStyle]::Bold)
    $btn.Location = New-Object System.Drawing.Point($x, $y)
    $btn.Size = New-Object System.Drawing.Size($w, 32)
    $btn.FlatStyle = 'Flat'
    $btn.FlatAppearance.BorderSize = 0
    $btn.BackColor = [System.Drawing.Color]::FromArgb($r, $g, $b)
    $btn.ForeColor = [System.Drawing.Color]::White
    $btn.Add_Click({ $script:action = $action; $f.Close() }.GetNewClosure())
    $f.Controls.Add($btn)
}

MakeSmall 'Install .IPA...' 22 390 178 94 66 202 'INSTALL_IPA' | Out-Null
MakeSmall 'Open IPA Folder' 208 390 160 42 48 66 'OPEN_IPA' | Out-Null
MakeSmall 'Set Up iOS 27 VM' 376 390 186 30 108 210 'CREATE_VM' | Out-Null

MakeSmall 'Setup Guide' 22 428 118 42 48 66 'GUIDE' | Out-Null
MakeSmall 'Check Updates' 148 428 140 42 48 66 'CHECK' | Out-Null
MakeSmall 'Runtime Files' 296 428 130 42 48 66 'RUNTIME' | Out-Null
MakeSmall 'Releases Page' 434 428 128 42 48 66 'RELEASES' | Out-Null

$updLbl = New-Object System.Windows.Forms.Label
$updLbl.Text = 'Checking GitHub for updates...'
$updLbl.Font = New-Object System.Drawing.Font('Segoe UI', 9)
$updLbl.ForeColor = [System.Drawing.Color]::FromArgb(150, 165, 190)
$updLbl.Location = New-Object System.Drawing.Point(22, 470)
$updLbl.Size = New-Object System.Drawing.Size(540, 20)
$f.Controls.Add($updLbl)

$btnUpd = New-Object System.Windows.Forms.Button
$btnUpd.Text = 'UPDATE POCKET-iOS NOW'
$btnUpd.Font = New-Object System.Drawing.Font('Segoe UI', 10.5, [System.Drawing.FontStyle]::Bold)
$btnUpd.Location = New-Object System.Drawing.Point(22, 494)
$btnUpd.Size = New-Object System.Drawing.Size(540, 36)
$btnUpd.FlatStyle = 'Flat'
$btnUpd.FlatAppearance.BorderSize = 0
$btnUpd.BackColor = [System.Drawing.Color]::FromArgb(200, 140, 40)
$btnUpd.ForeColor = [System.Drawing.Color]::White
$btnUpd.Visible = $false
$btnUpd.Add_Click({ $script:action = 'UPDATE'; $f.Close() })
$f.Controls.Add($btnUpd)

$tip = New-Object System.Windows.Forms.Label
$tip.Text = 'First time? Press Setup Guide. It shows how to get the iOS 27 VM (Disk.img) and add apps.'
$tip.Font = New-Object System.Drawing.Font('Segoe UI', 8.5)
$tip.ForeColor = [System.Drawing.Color]::FromArgb(135, 148, 170)
$tip.Location = New-Object System.Drawing.Point(22, 540)
$tip.Size = New-Object System.Drawing.Size(540, 30)
$f.Controls.Add($tip)

$script:ticks = 0
$timer = New-Object System.Windows.Forms.Timer
$timer.Interval = 700
$timer.Add_Tick({
    $script:ticks++
    if (HasPath '__STATE__') {
        $line = ''
        try { $line = (Get-Content -LiteralPath '__STATE__' -TotalCount 1) } catch {}
        if ($line -like 'AVAILABLE *') {
            $updLbl.Text = 'Update available: ' + ($line -replace '^AVAILABLE ', '') + '  (you have v__VER__)'
            $updLbl.ForeColor = [System.Drawing.Color]::FromArgb(255, 200, 96)
            $btnUpd.Visible = $true
            $timer.Stop()
        } elseif ($line -like 'CURRENT *') {
            $updLbl.Text = 'You have the newest version (v__VER__).'
            $updLbl.ForeColor = [System.Drawing.Color]::FromArgb(130, 210, 150)
            $timer.Stop()
        } elseif ($line -like 'OFFLINE*') {
            $updLbl.Text = 'Update check skipped (offline or GitHub is busy).'
            $updLbl.ForeColor = [System.Drawing.Color]::FromArgb(150, 165, 190)
            $timer.Stop()
        }
    } elseif ($script:ticks -gt 25) {
        $updLbl.Text = 'Could not reach GitHub. You can still play.'
        $timer.Stop()
    }
})
$timer.Start()

EnableDrop $f

[void]$f.ShowDialog()
Write-Output ('ACTION=' + $script:action)
Write-Output ('GAME_DIR=' + $tbGame.Text)
Write-Output ('VPHONE_VM=' + $tbVm.Text)
foreach ($ipa in $script:droppedIpas) { Write-Output ('DROP_IPA=' + $ipa) }
"#;

fn main() {
    let root = exe_dir();
    ensure_layout(&root);

    let cfg_path = root.join("pocket-ios.config.ini");
    let mut cfg = load_config(&cfg_path);

    let mut dropped_ipas: Vec<PathBuf> = Vec::new();
    let mut had_args = false;
    for arg in env::args_os().skip(1) {
        had_args = true;
        let p = PathBuf::from(&arg);
        if p.extension().map(|e| e.eq_ignore_ascii_case("ipa")).unwrap_or(false) && p.is_file() {
            dropped_ipas.push(p);
            continue;
        }
        if p.join("game_scarlett_master.exe").is_file() {
            cfg.insert("GAME_DIR".into(), p.to_string_lossy().into_owned());
        } else if p.file_name().map(|n| n.eq_ignore_ascii_case("game_scarlett_master.exe")).unwrap_or(false) {
            if let Some(par) = p.parent() {
                cfg.insert("GAME_DIR".into(), par.to_string_lossy().into_owned());
            }
        } else if p.join("Disk.img").is_file() {
            cfg.insert("VPHONE_VM".into(), p.to_string_lossy().into_owned());
        } else if p.join("vphone.ps1").is_file() {
            cfg.insert("VPHONE_APP".into(), p.to_string_lossy().into_owned());
        } else if p.join("larp.exe").is_file() {
            cfg.insert("LARP_DIR".into(), p.to_string_lossy().into_owned());
        } else if p.join("bin").join("larp.exe").is_file() {
            cfg.insert("LARP_DIR".into(), p.join("bin").to_string_lossy().into_owned());
        }
    }

    quick_detect(&root, &mut cfg);

    let _ = fs::remove_file(update_state_path());
    thread::spawn(run_update_check);

    if !had_args {
        loop {
            let ipa_count = fs::read_dir(root.join("IPA"))
                .ok()
                .into_iter()
                .flatten()
                .flatten()
                .filter(|e| e.path().extension().map(|x| x.eq_ignore_ascii_case("ipa")).unwrap_or(false))
                .count();
            let action = show_launcher_gui(&mut cfg, &root, ipa_count, dropped_ipas.len());
            save_config(&cfg_path, &cfg);
            let mut more = take_dropped(&mut cfg);
            dropped_ipas.append(&mut more);

            match action.as_str() {
                "PLAY" => break,
                "CREATE_VM" => {
                    create_vm(&cfg);
                    quick_detect(&root, &mut cfg);
                    save_config(&cfg_path, &cfg);
                }
                "INSTALL_IPA" => {
                    let mut chosen = pick_ipa_files();
                    if chosen.is_empty() {
                        chosen = std::mem::take(&mut dropped_ipas);
                    }
                    if chosen.is_empty() {
                        continue;
                    }
                    match (cfg.get("VPHONE_APP").cloned(), cfg.get("VPHONE_VM").cloned()) {
                        (Some(app), Some(vm)) => {
                            install_ipas(&root, &app, &vm, &chosen, false, false);
                        }
                        _ => message_box(
                            "Set up the iOS 27 VM first",
                            "Pocket-iOS needs the vphone runtime and a VM folder (Disk.img) before it can install apps.\n\nPress 'Set Up iOS 27 VM'.",
                        ),
                    }
                }
                "OPEN_IPA" => {
                    let _ = Command::new("explorer")
                        .arg(root.join("IPA"))
                        .creation_flags(CREATE_NO_WINDOW)
                        .spawn();
                }
                "GUIDE" => open_url(SETUP_DOC),
                "RELEASES" => open_url(RELEASES_PAGE),
                "RUNTIME" => download_runtime(&root),
                "CHECK" => {
                    let _ = fs::remove_file(update_state_path());
                    run_update_check();
                }
                "UPDATE" => {
                    if latest_tag_cached().is_some() {
                        self_update(&root);
                        return;
                    }
                    open_url(RELEASES_PAGE);
                }
                _ => return,
            }
        }
    } else {
        save_config(&cfg_path, &cfg);
    }

    // Dropped .ipa files -> install now with a visible window, then keep going to the game.
    if !dropped_ipas.is_empty() {
        if let (Some(app), Some(vm)) = (cfg.get("VPHONE_APP").cloned(), cfg.get("VPHONE_VM").cloned()) {
            install_ipas(&root, &app, &vm, &dropped_ipas, true, false);
        }
    }

    let (Some(game_dir), Some(larp_dir), Some(vphone_app), Some(vphone_vm)) = (
        cfg.get("GAME_DIR").cloned(),
        cfg.get("LARP_DIR").cloned(),
        cfg.get("VPHONE_APP").cloned(),
        cfg.get("VPHONE_VM").cloned(),
    ) else {
        let mut missing: Vec<&str> = Vec::new();
        if !cfg.get("GAME_DIR").is_some_and(|d| Path::new(&d).join("game_scarlett_master.exe").is_file()) {
            missing.push("- GTA VI game folder (game_scarlett_master.exe)");
        }
        if !cfg.get("LARP_DIR").is_some_and(|d| Path::new(&d).join("larp.exe").is_file()) {
            missing.push("- GTA VI runtime (bin\\larp.exe)");
        }
        if !cfg.get("VPHONE_APP").is_some_and(|d| Path::new(&d).join("vphone.ps1").is_file()) {
            missing.push("- iOS runtime (vphone-runtime)");
        }
        if !cfg.get("VPHONE_VM").is_some_and(|d| Path::new(&d).join("Disk.img").is_file()) {
            missing.push("- Virtual iPhone folder (Disk.img)");
        }
        if missing.is_empty() {
            missing.push("- unknown");
        }
        message_box(
            "Pocket-iOS is not set up yet",
            &format!(
                "These items are still missing:\n\n{}\n\nOpen the Setup Guide from the launcher, or read docs/SETUP.md.",
                missing.join("\n")
            ),
        );
        return;
    };

    // Auto-install any NEW .ipa files dropped into IPA/ on every launch.
    if Path::new(&vphone_vm).join("Disk.img").is_file() {
        let (pending, skipped) = pending_ipas(&root, &vphone_vm);
        if !pending.is_empty() {
            let list: Vec<PathBuf> = pending.iter().map(|(p, _)| p.clone()).collect();
            if install_ipas(&root, &vphone_app, &vphone_vm, &list, true, true) {
                let keys: Vec<String> = pending.iter().map(|(_, k)| k.clone()).collect();
                mark_ipas_installed(&vphone_vm, &keys);
            }
        }
        if !skipped.is_empty() {
            message_box(
                "Some apps are not supported",
                &format!(
                    "Virtual iOS has no OpenGL ES 2.0, so these apps cannot run:\n\n{}\n\nMove them out of the IPA folder to hide this message.",
                    skipped.join("\n")
                ),
            );
        }
    }

    // Pre-boot & auto-unlock headless iOS 27 in parallel while GTA VI loads!
    start_headless_ios(&vphone_app, &vphone_vm);
    let prewarm_py = root.join("scripts").join("prewarm_pocket_ios.py");
    if prewarm_py.is_file() {
        let vphoned = Path::new(&vphone_app).join("vphoned.py");
        let spawned = Command::new("pythonw")
            .args([&prewarm_py.to_string_lossy(), "--vphoned", &vphoned.to_string_lossy()])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .is_ok();
        if !spawned {
            let _ = Command::new("python")
                .args([&prewarm_py.to_string_lossy(), "--vphoned", &vphoned.to_string_lossy()])
                .creation_flags(CREATE_NO_WINDOW)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
        }
    }

    // Launch GTA VI on Larp (auto-retry the intermittent frame-0 assertion).
    let larp_exe = Path::new(&larp_dir).join("larp.exe");
    let game_exe = Path::new(&game_dir).join("game_scarlett_master.exe");
    for attempt in 1..=3 {
        let status = Command::new(&larp_exe)
            .args([
                "run",
                &game_exe.to_string_lossy(),
                "--console",
                "series-x",
                "--execute",
                "--",
                "-skipToIIS",
            ])
            .env("LARP_GAME_DIR", &game_dir)
            .env("LARP_SHADER_REPLACE", Path::new(&larp_dir).join("shader-replace"))
            .env("LARP_DLSS_PATH", Path::new(&larp_dir).join("dlss"))
            .env("LARP_FSR_PATH", Path::new(&larp_dir).join("fsr"))
            .env("LARP_FRAME_RATE", "60")
            .env("LARP_DS_TRIGGERS", "1")
            .env("LARP_PROMPTS", "auto")
            .env("LARP_TRAINER", "0")
            .env("LARP_D3D12_DRED", "1")
            .env("POCKET_IOS_VPHONE_APP", &vphone_app)
            .env("POCKET_IOS_VPHONE_VM", &vphone_vm)
            .creation_flags(CREATE_NO_WINDOW)
            .status();
        let exit_code = status.ok().and_then(|s| s.code()).unwrap_or(1);
        if exit_code == -2147483645 && attempt < 3 {
            thread::sleep(Duration::from_secs(2));
            continue;
        }
        break;
    }

    // Cleanly shut down headless iOS 27 so APFS flushes all saves to Disk.img
    stop_headless_ios(&vphone_app, &vphone_vm);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_numerically() {
        assert!(!is_newer("v1.1.0", "1.1.01"));
        assert!(!is_newer("v1.1.01", "1.1.01"));
        assert!(!is_newer("v1.1.1", "1.1.01"));
        assert!(is_newer("v1.2.0", "1.1.01"));
        assert!(is_newer("v2.0.0", "1.1.01"));
        assert!(!is_newer("", "1.1.01"));
        assert_eq!(version_parts("v1.1.01"), vec![1, 1, 1]);
    }

    #[test]
    fn reads_tag_name_from_github_json() {
        let json = r#"{"url":"https://api.github.com/x","tag_name":"v1.1.01","name":"Pocket-iOS v1.1.01"}"#;
        assert_eq!(json_string_field(json, "tag_name").as_deref(), Some("v1.1.01"));
        assert_eq!(json_string_field(json, "missing"), None);
    }
}
