#![windows_subsystem = "windows"]
//! Pocket-iOS.exe — Zero-Console Dark-Mode 1-Click Setup & Play Launcher for GTA VI.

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
            vm_cands.push(u.join("Desktop").join("gta6phone").join("vphone-ios27"));
            vm_cands.push(u.join("vphone-ios27"));
        }
        if let Some(ref l) = la {
            vm_cands.push(l.join("vphone-windows").join("vm-ios27"));
        }
        if let Some(d) = auto_find(&vm_cands, "Disk.img") {
            cfg.insert("VPHONE_VM".into(), d);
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

/// Clean dark-mode native WinForms GUI — opens immediately (<0.3s) with zero console window!
fn show_launcher_gui(cfg: &mut HashMap<String, String>, ipa_count: usize) -> String {
    let game = cfg.get("GAME_DIR").cloned().unwrap_or_default();
    let vm = cfg.get("VPHONE_VM").cloned().unwrap_or_default();
    let esc = |s: &str| s.replace('\'', "''");

    let ps = format!(
        r#"
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
[System.Windows.Forms.Application]::EnableVisualStyles()

$f = New-Object System.Windows.Forms.Form
$f.Text = 'Pocket-iOS for GTA VI'
$f.Size = New-Object System.Drawing.Size(600, 445)
$f.StartPosition = 'CenterScreen'
$f.FormBorderStyle = 'FixedDialog'
$f.MaximizeBox = $false
$f.BackColor = [System.Drawing.Color]::FromArgb(16, 18, 26)
$f.ForeColor = [System.Drawing.Color]::White
$f.TopMost = $true
$f.Add_Shown({{ $f.TopMost = $false; $f.Activate() }})

$title = New-Object System.Windows.Forms.Label
$title.Text = 'POCKET-iOS  FOR  GTA VI'
$title.Font = New-Object System.Drawing.Font('Segoe UI', 17, [System.Drawing.FontStyle]::Bold)
$title.ForeColor = [System.Drawing.Color]::FromArgb(84, 198, 255)
$title.Location = New-Object System.Drawing.Point(24, 18)
$title.AutoSize = $true
$f.Controls.Add($title)

$sub = New-Object System.Windows.Forms.Label
$sub.Text = 'Real headless iOS 27 on GTA VI''s 3D phone  •  Zero second windows'
$sub.Font = New-Object System.Drawing.Font('Segoe UI', 9.5)
$sub.ForeColor = [System.Drawing.Color]::FromArgb(160, 175, 200)
$sub.Location = New-Object System.Drawing.Point(26, 52)
$sub.AutoSize = $true
$f.Controls.Add($sub)

function MakeRow($y, $label, $val) {{
    $l = New-Object System.Windows.Forms.Label
    $l.Text = $label
    $l.Font = New-Object System.Drawing.Font('Segoe UI', 9, [System.Drawing.FontStyle]::Bold)
    $l.ForeColor = [System.Drawing.Color]::FromArgb(205, 218, 238)
    $l.Location = New-Object System.Drawing.Point(26, $y)
    $l.AutoSize = $true
    $f.Controls.Add($l)

    $tb = New-Object System.Windows.Forms.TextBox
    $tb.Text = $val
    $tb.Location = New-Object System.Drawing.Point(26, ($y + 21))
    $tb.Size = New-Object System.Drawing.Size(442, 24)
    $tb.BackColor = [System.Drawing.Color]::FromArgb(28, 32, 44)
    $tb.ForeColor = [System.Drawing.Color]::White
    $tb.BorderStyle = 'FixedSingle'
    $f.Controls.Add($tb)

    $btn = New-Object System.Windows.Forms.Button
    $btn.Text = 'Browse...'
    $btn.Location = New-Object System.Drawing.Point(476, ($y + 20))
    $btn.Size = New-Object System.Drawing.Size(84, 26)
    $btn.FlatStyle = 'Flat'
    $btn.FlatAppearance.BorderColor = [System.Drawing.Color]::FromArgb(72, 82, 108)
    $btn.BackColor = [System.Drawing.Color]::FromArgb(42, 48, 66)
    $btn.ForeColor = [System.Drawing.Color]::White
    $btn.Add_Click({{
        $d = New-Object System.Windows.Forms.FolderBrowserDialog
        $d.Description = $label
        if ($d.ShowDialog() -eq 'OK') {{ $tb.Text = $d.SelectedPath }}
    }}.GetNewClosure())
    $f.Controls.Add($btn)
    return $tb
}}

$tbGame = MakeRow 90  'GTA VI Folder (contains game_scarlett_master.exe)' '{game}'
$tbVm   = MakeRow 150 'Virtual iOS 27 VM Folder (contains Disk.img)' '{vm}'

$status = New-Object System.Windows.Forms.Label
$status.Font = New-Object System.Drawing.Font('Segoe UI', 9)
$status.Location = New-Object System.Drawing.Point(26, 212)
$status.AutoSize = $true
$f.Controls.Add($status)

function RefreshStatus() {{
    $gOk = ($tbGame.Text -ne '') -and (Test-Path (Join-Path $tbGame.Text 'game_scarlett_master.exe'))
    $vOk = ($tbVm.Text -ne '') -and (Test-Path (Join-Path $tbVm.Text 'Disk.img'))
    if ($gOk -and $vOk) {{
        $status.Text = 'Ready to play!   |   IPAs in IPA\ folder: {ipa_count}'
        $status.ForeColor = [System.Drawing.Color]::FromArgb(100, 232, 152)
    }} elseif (-not $gOk) {{
        $status.Text = 'Select your GTA VI folder (or click Play to pick it automatically)'
        $status.ForeColor = [System.Drawing.Color]::FromArgb(255, 200, 96)
    }} else {{
        $status.Text = 'No iOS 27 VM selected — click "Set Up / Create iOS 27 VM" or Browse'
        $status.ForeColor = [System.Drawing.Color]::FromArgb(255, 200, 96)
    }}
}}
$tbGame.Add_TextChanged({{ RefreshStatus }})
$tbVm.Add_TextChanged({{ RefreshStatus }})
RefreshStatus

$script:action = 'CANCEL'

$btnPlay = New-Object System.Windows.Forms.Button
$btnPlay.Text = 'SETUP && PLAY POCKET-iOS'
$btnPlay.Font = New-Object System.Drawing.Font('Segoe UI', 13, [System.Drawing.FontStyle]::Bold)
$btnPlay.Location = New-Object System.Drawing.Point(26, 246)
$btnPlay.Size = New-Object System.Drawing.Size(534, 54)
$btnPlay.FlatStyle = 'Flat'
$btnPlay.FlatAppearance.BorderSize = 0
$btnPlay.BackColor = [System.Drawing.Color]::FromArgb(46, 164, 79)
$btnPlay.ForeColor = [System.Drawing.Color]::White
$btnPlay.Add_Click({{
    if (-not (($tbGame.Text -ne '') -and (Test-Path (Join-Path $tbGame.Text 'game_scarlett_master.exe')))) {{
        $d = New-Object System.Windows.Forms.FolderBrowserDialog
        $d.Description = 'Select your GTA VI folder (containing game_scarlett_master.exe)'
        if ($d.ShowDialog() -ne 'OK') {{ return }}
        $tbGame.Text = $d.SelectedPath
        if (-not (Test-Path (Join-Path $tbGame.Text 'game_scarlett_master.exe'))) {{
            [System.Windows.Forms.MessageBox]::Show('Could not find game_scarlett_master.exe in that folder.', 'Pocket-iOS')
            return
        }}
    }}
    if (-not (($tbVm.Text -ne '') -and (Test-Path (Join-Path $tbVm.Text 'Disk.img')))) {{
        $ans = [System.Windows.Forms.MessageBox]::Show(
            'No virtual iOS 27 VM (Disk.img) is selected yet.' + [Environment]::NewLine + [Environment]::NewLine +
            'Click YES to launch the guided iOS 27 VM Creator now, or NO to browse for an existing VM folder.',
            'Pocket-iOS Setup',
            [System.Windows.Forms.MessageBoxButtons]::YesNoCancel,
            [System.Windows.Forms.MessageBoxIcon]::Question
        )
        if ($ans -eq 'Yes') {{ $script:action = 'CREATE_VM'; $f.Close(); return }}
        if ($ans -eq 'No') {{
            $d = New-Object System.Windows.Forms.FolderBrowserDialog
            $d.Description = 'Select your virtual iOS 27 VM folder (containing Disk.img)'
            if ($d.ShowDialog() -ne 'OK') {{ return }}
            $tbVm.Text = $d.SelectedPath
            if (-not (Test-Path (Join-Path $tbVm.Text 'Disk.img'))) {{
                [System.Windows.Forms.MessageBox]::Show('Could not find Disk.img in that folder.', 'Pocket-iOS')
                return
            }}
        }} else {{ return }}
    }}
    $script:action = 'PLAY'
    $f.Close()
}})
$f.Controls.Add($btnPlay)

$btnVm = New-Object System.Windows.Forms.Button
$btnVm.Text = 'Set Up / Create iOS 27 VM'
$btnVm.Font = New-Object System.Drawing.Font('Segoe UI', 9.5, [System.Drawing.FontStyle]::Bold)
$btnVm.Location = New-Object System.Drawing.Point(26, 314)
$btnVm.Size = New-Object System.Drawing.Size(260, 38)
$btnVm.FlatStyle = 'Flat'
$btnVm.FlatAppearance.BorderSize = 0
$btnVm.BackColor = [System.Drawing.Color]::FromArgb(30, 108, 210)
$btnVm.ForeColor = [System.Drawing.Color]::White
$btnVm.Add_Click({{ $script:action = 'CREATE_VM'; $f.Close() }})
$f.Controls.Add($btnVm)

$btnIpa = New-Object System.Windows.Forms.Button
$btnIpa.Text = 'Install Custom .IPA...'
$btnIpa.Font = New-Object System.Drawing.Font('Segoe UI', 9.5, [System.Drawing.FontStyle]::Bold)
$btnIpa.Location = New-Object System.Drawing.Point(300, 314)
$btnIpa.Size = New-Object System.Drawing.Size(260, 38)
$btnIpa.FlatStyle = 'Flat'
$btnIpa.FlatAppearance.BorderSize = 0
$btnIpa.BackColor = [System.Drawing.Color]::FromArgb(94, 66, 202)
$btnIpa.ForeColor = [System.Drawing.Color]::White
$btnIpa.Add_Click({{ $script:action = 'INSTALL_IPA'; $f.Close() }})
$f.Controls.Add($btnIpa)

$tip = New-Object System.Windows.Forms.Label
$tip.Text = 'Tip: Drop .ipa files into IPA\ to auto-install on launch, or drag them onto Pocket-iOS.exe'
$tip.Font = New-Object System.Drawing.Font('Segoe UI', 8.5)
$tip.ForeColor = [System.Drawing.Color]::FromArgb(135, 148, 170)
$tip.Location = New-Object System.Drawing.Point(26, 368)
$tip.AutoSize = $true
$f.Controls.Add($tip)

[void]$f.ShowDialog()
Write-Output ("ACTION=" + $script:action)
Write-Output ("GAME_DIR=" + $tbGame.Text)
Write-Output ("VPHONE_VM=" + $tbVm.Text)
"#,
        game = esc(&game),
        vm = esc(&vm),
        ipa_count = ipa_count
    );

    let out = Command::new("powershell")
        .args(["-NoProfile", "-STA", "-Command", &ps])
        .creation_flags(CREATE_NO_WINDOW)
        .output();

    let mut action = "CANCEL".to_owned();
    if let Ok(o) = out {
        for line in String::from_utf8_lossy(&o.stdout).lines() {
            if let Some((k, v)) = line.split_once('=') {
                let v = v.trim().to_owned();
                if k == "ACTION" {
                    action = v;
                } else if !v.is_empty() {
                    cfg.insert(k.to_owned(), v);
                }
            }
        }
    }
    action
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

fn main() {
    let root = exe_dir();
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

    // Instant (<10ms) detection of bundled runtime & common paths
    quick_detect(&root, &mut cfg);

    let ipas_dir = if root.join("IPA").is_dir() { root.join("IPA") } else { root.join("ipas") };
    let ipa_count = fs::read_dir(&ipas_dir)
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().map(|x| x.eq_ignore_ascii_case("ipa")).unwrap_or(false))
        .count();

    let install_py = root.join("scripts").join("install_ipa.py");
    let prewarm_py = root.join("scripts").join("prewarm_pocket_ios.py");

    if !had_args {
        loop {
            let action = show_launcher_gui(&mut cfg, ipa_count);
            save_config(&cfg_path, &cfg);
            match action.as_str() {
                "PLAY" => break,
                "CREATE_VM" => {
                    if let Some(vapp) = cfg.get("VPHONE_APP") {
                        let ps1 = Path::new(vapp).join("vphone.ps1");
                        let _ = Command::new("powershell")
                            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", &ps1.to_string_lossy(), "-Gui"])
                            .status();
                        quick_detect(&root, &mut cfg);
                        save_config(&cfg_path, &cfg);
                    }
                }
                "INSTALL_IPA" => {
                    let chosen = pick_ipa_files();
                    if !chosen.is_empty() {
                        if let (Some(vapp), Some(vvm)) = (cfg.get("VPHONE_APP"), cfg.get("VPHONE_VM")) {
                            let mut cmd = Command::new("cmd");
                            cmd.args(["/C", "python"])
                                .arg(&install_py)
                                .args(["--vphone-app", vapp, "--vm", vvm]);
                            for ipa in &chosen {
                                cmd.arg(ipa);
                            }
                            let _ = cmd.status();
                        }
                    }
                }
                _ => return,
            }
        }
    } else {
        save_config(&cfg_path, &cfg);
    }

    let (Some(game_dir), Some(larp_dir), Some(vphone_app), Some(vphone_vm)) = (
        cfg.get("GAME_DIR").cloned(),
        cfg.get("LARP_DIR").cloned(),
        cfg.get("VPHONE_APP").cloned(),
        cfg.get("VPHONE_VM").cloned(),
    ) else {
        return;
    };

    // 1. Dropped .ipa files -> install immediately
    if !dropped_ipas.is_empty() && install_py.is_file() {
        let mut cmd = Command::new("cmd");
        cmd.args(["/K", "python"])
            .arg(&install_py)
            .args(["--vphone-app", &vphone_app, "--vm", &vphone_vm]);
        for ipa in &dropped_ipas {
            cmd.arg(ipa);
        }
        let _ = cmd.status();
        return;
    }

    // 2. Auto-install any NEW .ipa files dropped into IPA/ on every launch!
    //    Tracks already-installed files by `filename|size` in `.pocket_ios_installed_ipas.txt`
    //    inside the user's VM folder so each new .ipa installs once automatically.
    let installed_log = Path::new(&vphone_vm).join(".pocket_ios_installed_ipas.txt");
    if ipas_dir.is_dir() && install_py.is_file() {
        let already: std::collections::HashSet<String> = fs::read_to_string(&installed_log)
            .unwrap_or_default()
            .lines()
            .map(|l| l.trim().to_owned())
            .filter(|l| !l.is_empty())
            .collect();
        let mut pending_ipas: Vec<(PathBuf, String)> = fs::read_dir(&ipas_dir)
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter_map(|p| {
                let fname = p.file_name()?.to_str()?.to_owned();
                let lower = fname.to_ascii_lowercase();
                if !lower.ends_with(".ipa")
                    || lower.contains("gd_")
                    || lower.contains("geometry")
                    || lower.contains("jetpack")
                    || lower.contains("ktb_")
                {
                    return None;
                }
                let size = fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
                let key = format!("{lower}|{size}");
                if already.contains(&key) {
                    None
                } else {
                    Some((p, key))
                }
            })
            .collect();
        pending_ipas.sort_by(|a, b| a.1.cmp(&b.1));
        if !pending_ipas.is_empty() {
            let mut cmd = Command::new("cmd");
            cmd.args(["/C", "python"])
                .arg(&install_py)
                .args(["--vphone-app", &vphone_app, "--vm", &vphone_vm, "--keep-running"]);
            for (ipa, _) in &pending_ipas {
                cmd.arg(ipa);
            }
            if cmd.status().map(|s| s.success()).unwrap_or(false) {
                let mut updated: Vec<String> = already.into_iter().collect();
                for (_, key) in &pending_ipas {
                    updated.push(key.clone());
                }
                updated.sort();
                let _ = fs::write(&installed_log, updated.join("\n") + "\n");
            }
        }
    }

    // 3. Pre-boot & auto-unlock headless iOS 27 in parallel while GTA VI loads!
    start_headless_ios(&vphone_app, &vphone_vm);
    if prewarm_py.is_file() {
        let vphoned = Path::new(&vphone_app).join("vphoned.py");
        let _ = Command::new("pythonw")
            .args([&prewarm_py.to_string_lossy(), "--vphoned", &vphoned.to_string_lossy()])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }

    // 4. Launch GTA VI on Larp v1.2.5 (auto-retry intermittent Frame-0 assertion)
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

    // 5. Cleanly shut down headless iOS 27 so APFS flushes all saves to Disk.img
    stop_headless_ios(&vphone_app, &vphone_vm);
}
