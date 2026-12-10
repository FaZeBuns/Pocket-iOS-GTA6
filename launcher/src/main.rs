//! Pocket-iOS.exe — Single-EXE Drag-and-Drop Launcher & Auto-Preloader for GTA VI.
//!
//! Usage:
//! - Drag your GTA VI folder (game_scarlett_master.exe), your iOS 27 VM folder (Disk.img),
//!   or any decrypted .ipa file(s) directly onto Pocket-iOS.exe.
//! - Or simply double-click Pocket-iOS.exe: a clean Windows folder picker asks once for any
//!   missing folder, saves pocket-ios.config.ini, preloads all working IPAs in ipas/,
//!   pre-boots & unlocks headless iOS 27 (zero desktop windows) while GTA VI loads,
//!   and cleanly shuts down iOS 27 on exit so all saves flush to Disk.img.

use std::collections::HashMap;
use std::env;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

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

fn pick_folder_dialog(title: &str) -> Option<String> {
    let ps = format!(
        "Add-Type -AssemblyName System.Windows.Forms; \
         $d = New-Object System.Windows.Forms.FolderBrowserDialog; \
         $d.Description = '{}'; \
         $d.UseDescriptionForTitle = $true; \
         if ($d.ShowDialog() -eq 'OK') {{ Write-Output $d.SelectedPath }}",
        title.replace('\'', "''")
    );
    let out = Command::new("powershell")
        .args(["-NoProfile", "-STA", "-Command", &ps])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    let s = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    if s.is_empty() { None } else { Some(s) }
}

fn auto_find(candidates: &[PathBuf], check_file: &str) -> Option<String> {
    for c in candidates {
        if c.join(check_file).is_file() {
            return Some(c.to_string_lossy().into_owned());
        }
    }
    None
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
        println!("\n[Pocket-iOS] Saving virtual iOS 27 state and shutting down cleanly...");
        let _ = Command::new("cmd")
            .args([
                "/C",
                &cmd.to_string_lossy(),
                "-VM",
                vphone_vm,
                "-Stop",
            ])
            .status();
    }
}

fn main() {
    let root = exe_dir();
    let cfg_path = root.join("pocket-ios.config.ini");
    let mut cfg = load_config(&cfg_path);

    let mut dropped_ipas: Vec<PathBuf> = Vec::new();
    for arg in env::args_os().skip(1) {
        let p = PathBuf::from(&arg);
        if p.extension()
            .map(|e| e.eq_ignore_ascii_case("ipa"))
            .unwrap_or(false)
            && p.is_file()
        {
            dropped_ipas.push(p);
            continue;
        }
        if p.join("game_scarlett_master.exe").is_file() {
            cfg.insert("GAME_DIR".into(), p.to_string_lossy().into_owned());
        } else if p
            .file_name()
            .map(|n| n.eq_ignore_ascii_case("game_scarlett_master.exe"))
            .unwrap_or(false)
        {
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
            cfg.insert(
                "LARP_DIR".into(),
                p.join("bin").to_string_lossy().into_owned(),
            );
        }
    }

    // Auto-detect bundled folders next to Pocket-iOS.exe
    let parent = root.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| root.clone());
    if !cfg.contains_key("LARP_DIR") {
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
    if !cfg.contains_key("VPHONE_APP") {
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
    if !cfg.contains_key("VPHONE_VM") {
        if let Some(d) = auto_find(
            &[root.join("vphone-ios27"), parent.join("vphone-ios27")],
            "Disk.img",
        ) {
            cfg.insert("VPHONE_VM".into(), d);
        }
    }

    // Native Windows folder picker for any missing required folder (first-time setup)
    if !cfg.get("GAME_DIR").is_some_and(|d| Path::new(d).join("game_scarlett_master.exe").is_file()) {
        println!("[Pocket-iOS] Select your GTA VI folder (containing game_scarlett_master.exe)...");
        if let Some(d) = pick_folder_dialog("Select your GTA VI folder (containing game_scarlett_master.exe)") {
            cfg.insert("GAME_DIR".into(), d);
        }
    }
    if !cfg.get("VPHONE_APP").is_some_and(|d| Path::new(d).join("vphone.ps1").is_file()) {
        println!("[Pocket-iOS] Select your vphone-windows 'app' folder (containing vphone.ps1)...");
        if let Some(d) = pick_folder_dialog("Select your vphone-windows app folder (containing vphone.ps1)") {
            cfg.insert("VPHONE_APP".into(), d);
        }
    }
    if !cfg.get("VPHONE_VM").is_some_and(|d| Path::new(d).join("Disk.img").is_file()) {
        println!("[Pocket-iOS] Select your virtual iOS 27 VM folder (containing Disk.img)...");
        if let Some(d) = pick_folder_dialog("Select your virtual iOS 27 VM folder (containing Disk.img)") {
            cfg.insert("VPHONE_VM".into(), d);
        }
    }
    if !cfg.get("LARP_DIR").is_some_and(|d| Path::new(d).join("larp.exe").is_file()) {
        println!("[Pocket-iOS] Select your Pocket-iOS Larp 'bin' folder (containing larp.exe)...");
        if let Some(d) = pick_folder_dialog("Select your Pocket-iOS Larp bin folder (containing larp.exe)") {
            cfg.insert("LARP_DIR".into(), d);
        }
    }
    save_config(&cfg_path, &cfg);

    let (Some(game_dir), Some(larp_dir), Some(vphone_app), Some(vphone_vm)) = (
        cfg.get("GAME_DIR").cloned(),
        cfg.get("LARP_DIR").cloned(),
        cfg.get("VPHONE_APP").cloned(),
        cfg.get("VPHONE_VM").cloned(),
    ) else {
        eprintln!("[Pocket-iOS] Setup cancelled — missing one or more required folders.");
        let _ = Command::new("cmd").args(["/C", "pause"]).status();
        std::process::exit(1);
    };

    let install_py = root.join("scripts").join("install_ipa.py");
    let prewarm_py = root.join("scripts").join("prewarm_pocket_ios.py");

    // 1. If user dragged .ipa files onto Pocket-iOS.exe, install them immediately!
    if !dropped_ipas.is_empty() && install_py.is_file() {
        println!("[Pocket-iOS] Installing {} dropped IPA(s)...", dropped_ipas.len());
        let mut cmd = Command::new("python");
        cmd.arg(&install_py)
            .args(["--vphone-app", &vphone_app, "--vm", &vphone_vm]);
        for ipa in &dropped_ipas {
            cmd.arg(ipa);
        }
        let _ = cmd.status();
        let _ = Command::new("cmd").args(["/C", "pause"]).status();
        return;
    }

    // 2. First-run auto-preload of bundled working IPAs in ipas/ (excluding GD & Jetpack!)
    let preload_marker = Path::new(&vphone_vm).join(".pocket_ios_preloaded");
    let ipas_dir = root.join("ipas");
    if !preload_marker.is_file() && ipas_dir.is_dir() && install_py.is_file() {
        let mut bundled_ipas: Vec<PathBuf> = fs::read_dir(&ipas_dir)
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                let name = p
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                name.ends_with(".ipa")
                    && !name.contains("gd_")
                    && !name.contains("geometry")
                    && !name.contains("jetpack")
                    && !name.contains("ktb_")
            })
            .collect();
        bundled_ipas.sort();
        if !bundled_ipas.is_empty() {
            println!("================================================================");
            println!("  POCKET-iOS FIRST-TIME SETUP: Preloading {} iOS Games...", bundled_ipas.len());
            println!("  (This only runs once — all games stay saved on Disk.img!)");
            println!("================================================================");
            let mut cmd = Command::new("python");
            cmd.arg(&install_py)
                .args(["--vphone-app", &vphone_app, "--vm", &vphone_vm, "--keep-running"]);
            for ipa in &bundled_ipas {
                cmd.arg(ipa);
            }
            if cmd.status().map(|s| s.success()).unwrap_or(false) {
                let _ = fs::write(&preload_marker, "preloaded=1\n");
            }
        }
    }

    println!("================================================================");
    println!("  POCKET-iOS FOR GTA VI  (Zero-Window Headless iOS 27)");
    println!("================================================================");
    println!("  GTA VI  : {game_dir}");
    println!("  iOS VM  : {vphone_vm} (persistent Disk.img)");
    println!();
    println!("  Controls:");
    println!("    Up Arrow / B / D-Pad Up     Pull out GTA VI's 3D Phone");
    println!("    Row 4 Col 3 (POCKET-iOS)    Open live iOS 27 directly");
    println!("    Mouse Click / Drag          Tap & swipe on the 3D iPhone");
    println!("    Keyboard (A-Z / 0-9 / etc)  Type in Safari, Settings, apps");
    println!("    Arrow Keys                  Quick game swipes");
    println!("    Right-Click / Home Key      iOS Home button");
    println!("    Esc / Controller B          Back to GTA VI phone home");
    println!("================================================================");

    // 3. Pre-boot & auto-unlock headless iOS 27 in parallel while GTA VI loads!
    start_headless_ios(&vphone_app, &vphone_vm);
    if prewarm_py.is_file() {
        let vphoned = Path::new(&vphone_app).join("vphoned.py");
        let _ = Command::new("pythonw")
            .args([
                &prewarm_py.to_string_lossy(),
                "--vphoned",
                &vphoned.to_string_lossy(),
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }

    // 4. Launch GTA VI on Larp v1.2.5 (auto-retry intermittent Frame-0 assertion)
    let larp_exe = Path::new(&larp_dir).join("larp.exe");
    let game_exe = Path::new(&game_dir).join("game_scarlett_master.exe");
    let mut exit_code = 0i32;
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
            .status();
        exit_code = status.ok().and_then(|s| s.code()).unwrap_or(1);
        if exit_code == -2147483645 && attempt < 3 {
            println!("[Pocket-iOS] Retrying GTA VI startup ({attempt}/3)...");
            thread::sleep(Duration::from_secs(2));
            continue;
        }
        break;
    }

    // 5. Cleanly shut down headless iOS 27 so APFS flushes all saves to Disk.img
    stop_headless_ios(&vphone_app, &vphone_vm);

    if exit_code != 0 {
        eprintln!("[Pocket-iOS] GTA VI exited with code {exit_code}.");
        let _ = Command::new("cmd").args(["/C", "pause"]).status();
    }
    std::process::exit(exit_code);
}
