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
const VERSION: &str = "1.1.12";
// The vphone app files this launcher ships. A folder with another version updates itself.
const RUNTIME_VERSION: &str = "0.5.40";
const RELEASES_PAGE: &str = "https://github.com/FaZeBuns/Pocket-iOS-GTA6/releases/latest";
const RELEASE_API: &str = "https://api.github.com/repos/FaZeBuns/Pocket-iOS-GTA6/releases/latest";
const LAUNCHER_ASSET: &str = "https://github.com/FaZeBuns/Pocket-iOS-GTA6/releases/latest/download/Pocket-iOS-Launcher.exe";
const BUNDLE_ASSET: &str = "https://github.com/FaZeBuns/Pocket-iOS-GTA6/releases/latest/download/Pocket-iOS.exe.zip";
const SETUP_DOC: &str = "https://github.com/FaZeBuns/Pocket-iOS-GTA6/blob/main/docs/SETUP.md";
const VPHONE_RELEASES: &str = "https://github.com/atomsprout/vphone-windows/releases";
const VC_REDIST_URL: &str = "https://aka.ms/vs/17/release/vc_redist.x64.exe";
const PYTHON_URL: &str = "https://www.python.org/ftp/python/3.13.9/python-3.13.9-amd64.exe";

// Fallback copies of the helper scripts, so a launcher-only download still works.
const INSTALL_PY: &str = include_str!("../../scripts/install_ipa.py");
const PREWARM_PY: &str = include_str!("../../scripts/prewarm_pocket_ios.py");
const UNINSTALL_PY: &str = include_str!("../../scripts/uninstall_ipa.py");
const APP_ICONS_PY: &str = include_str!("../../scripts/app_icons.py");
const IOS_NOTIFY_PY: &str = include_str!("../../scripts/ios_notifications.py");
const UNINSTALL_BAT: &str = include_str!("../../IPA/Uninstall-IPA.bat");
const BANNER_GIF: &[u8] = include_bytes!("../assets/banner.gif");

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
    for key in ["GAME_DIR", "LARP_DIR", "VPHONE_APP", "VPHONE_VM", "PHONE_SAVE", "BUILD"] {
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

fn clean_path_line(line: &str) -> String {
    line.trim_start_matches('\u{feff}')
        .trim()
        .trim_matches('"')
        .to_owned()
}

/// A phone folder holds Disk.img. Match the name without case, like Windows does.
fn disk_image(dir: &Path) -> Option<PathBuf> {
    fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).find(|p| {
        p.is_file()
            && p.file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.eq_ignore_ascii_case("Disk.img"))
                .unwrap_or(false)
    })
}

fn is_vm_dir(dir: &Path) -> bool {
    disk_image(dir).is_some()
}

/// vphone-windows keeps the last used phone and every known phone in these files.
fn vphone_known_dirs() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    let Some(base) = env::var("APPDATA").ok().map(|a| PathBuf::from(a).join("vphone-windows")) else {
        return out;
    };
    for name in ["vm-folder.txt", "phones.txt"] {
        let Ok(text) = fs::read_to_string(base.join(name)) else {
            continue;
        };
        for line in text.lines() {
            let path = clean_path_line(line);
            if path.is_empty() {
                continue;
            }
            let candidate = PathBuf::from(path);
            if !out.contains(&candidate) {
                out.push(candidate);
            }
        }
    }
    out
}

/// Find the phone folder from a qemu command line: -drive file=...\Disk.img,...
fn vm_dir_from_cmdline(text: &str) -> Option<PathBuf> {
    let index = text.find("Disk.img")?;
    let head = &text[..index];
    let start = head.rfind("file=")? + "file=".len();
    let path = head[start..].replace('/', "\\");
    let (parent, _) = path.rsplit_once('\\')?;
    Some(PathBuf::from(parent))
}

/// The phone that is open right now tells us its own folder.
fn running_vm_dir() -> Option<PathBuf> {
    let out = Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "Get-CimInstance Win32_Process -Filter \"Name like '%qemu%'\" | Select-Object -ExpandProperty CommandLine",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let dir = vm_dir_from_cmdline(&text)?;
    is_vm_dir(&dir).then_some(dir)
}

fn find_vm_dir(root: &Path, parent: &Path) -> Option<String> {
    for dir in vphone_known_dirs() {
        if is_vm_dir(&dir) {
            return Some(dir.to_string_lossy().into_owned());
        }
    }
    if let Some(dir) = running_vm_dir() {
        return Some(dir.to_string_lossy().into_owned());
    }
    let mut bases = vec![
        root.join("vphone-ios27"),
        parent.join("vphone-ios27"),
        root.to_path_buf(),
        parent.to_path_buf(),
    ];
    if let Some(up) = env::var("USERPROFILE").ok().map(PathBuf::from) {
        bases.push(up.join("vphone-ios27"));
        bases.push(up.join("Desktop"));
    }
    if let Some(la) = env::var("LOCALAPPDATA").ok().map(PathBuf::from) {
        bases.push(la.join("vphone-windows"));
    }
    for base in bases {
        if is_vm_dir(&base) {
            return Some(base.to_string_lossy().into_owned());
        }
        if let Ok(entries) = fs::read_dir(&base) {
            let mut children: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
            children.sort();
            for child in children {
                if child.is_dir() && is_vm_dir(&child) {
                    return Some(child.to_string_lossy().into_owned());
                }
            }
        }
    }
    None
}

/// Sum the numbers in a save file. A save with more progress has a higher sum,
/// so a new empty save never wins over the player's real one.
fn save_score(path: &Path) -> u64 {
    let Ok(text) = fs::read_to_string(path) else {
        return 0;
    };
    let mut total = 0u64;
    let mut run = String::new();
    for ch in text.chars() {
        if ch.is_ascii_digit() {
            run.push(ch);
            continue;
        }
        if !run.is_empty() {
            if let Ok(n) = run.parse::<u64>() {
                total = total.saturating_add(n.min(1_000_000));
            }
            run.clear();
        }
    }
    total
}

/// One shared save file for the launcher and the .bat files on this PC.
fn universal_save_path() -> PathBuf {
    match env::var("LOCALAPPDATA").ok().map(PathBuf::from) {
        Some(la) => la.join("Pocket-iOS").join("phone_arcade_save.toml"),
        None => PathBuf::from("phone_arcade_save.toml"),
    }
}

fn push_save(out: &mut Vec<PathBuf>, path: PathBuf) {
    if !out.contains(&path) {
        out.push(path);
    }
}

/// Every place a phone save can be: this folder, the old .bat folders, Desktop
/// installs one and two levels down, and the shared LocalAppData folder.
fn save_candidates(root: &Path) -> Vec<PathBuf> {
    const NAME: &str = "phone_arcade_save.toml";
    let mut out: Vec<PathBuf> = Vec::new();
    if let Ok(p) = env::var("VICTORY_PHONE_SAVE") {
        if !p.trim().is_empty() {
            push_save(&mut out, PathBuf::from(p));
        }
    }
    push_save(&mut out, root.join(NAME));
    push_save(&mut out, root.join("bin").join(NAME));
    push_save(&mut out, universal_save_path());
    let mut bases: Vec<PathBuf> = Vec::new();
    if let Some(parent) = root.parent() {
        bases.push(parent.to_path_buf());
    }
    if let Some(home) = env::var("USERPROFILE").ok().map(PathBuf::from) {
        bases.push(home.join("Desktop"));
        bases.push(home.join("Downloads"));
        bases.push(home.join("Documents"));
    }
    if let Some(la) = env::var("LOCALAPPDATA").ok().map(PathBuf::from) {
        bases.push(la);
    }
    if let Some(ad) = env::var("APPDATA").ok().map(PathBuf::from) {
        bases.push(ad);
    }
    for base in bases {
        push_save(&mut out, base.join(NAME));
        push_save(&mut out, base.join("bin").join(NAME));
        let Ok(entries) = fs::read_dir(&base) else {
            continue;
        };
        let mut children: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        children.sort();
        for child in children {
            push_save(&mut out, child.join(NAME));
            push_save(&mut out, child.join("bin").join(NAME));
        }
    }
    out.retain(|p| p.is_file());
    out
}

/// Pick the save with the most progress. A new empty save can never win.
fn find_phone_save(root: &Path) -> Option<PathBuf> {
    let mut best: Option<(u64, std::time::SystemTime, PathBuf)> = None;
    for path in save_candidates(root) {
        let score = save_score(&path);
        let seen = fs::metadata(&path)
            .and_then(|m| m.modified())
            .unwrap_or(std::time::UNIX_EPOCH);
        let better = match &best {
            None => true,
            Some((best_score, best_seen, _)) => score > *best_score || (score == *best_score && seen > *best_seen),
        };
        if better {
            best = Some((score, seen, path));
        }
    }
    best.map(|(_, _, path)| path)
}

/// BunsMod keeps the shared GTA VI story save here. The old .bat copied it in.
fn shared_story_save() -> Option<PathBuf> {
    let la = env::var("LOCALAPPDATA").ok().map(PathBuf::from)?;
    let dir = la.join("darner").join("data").join("7952987A");
    dir.join("storage").is_dir().then_some(dir)
}

fn copy_tree(from: &Path, to: &Path) {
    if !from.is_dir() {
        return;
    }
    let _ = fs::create_dir_all(to);
    let Ok(entries) = fs::read_dir(from) else {
        return;
    };
    for entry in entries.flatten() {
        let src = entry.path();
        let dst = to.join(entry.file_name());
        if src.is_dir() {
            copy_tree(&src, &dst);
        } else {
            let _ = fs::copy(&src, &dst);
        }
    }
}

/// The data folder for larp.exe. On the first run it takes a copy of the
/// shared BunsMod story save, so GTA VI continues a real save, not a new game.
fn story_data_dir(root: &Path) -> PathBuf {
    let target = root.join("data");
    let slot = target.join("7952987A");
    if !slot.join("storage").is_dir() {
        if let Some(shared) = shared_story_save() {
            let _ = fs::create_dir_all(&slot);
            copy_tree(&shared.join("saves"), &slot.join("saves"));
            copy_tree(&shared.join("storage"), &slot.join("storage"));
        }
    }
    let _ = fs::create_dir_all(&target);
    target
}

/// Instant (<10ms) check of known common locations — never blocks startup!
fn quick_detect(root: &Path, cfg: &mut HashMap<String, String>) {
    let parent = root.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| root.to_path_buf());

    let has_build = |d: &Path| {
        ["larp.exe", "larp-neo.exe", "vodka.exe"]
            .iter()
            .any(|n| d.join(n).is_file())
    };
    if !cfg.get("LARP_DIR").is_some_and(|d| has_build(Path::new(d))) {
        let mut found = None;
        for name in ["larp.exe", "larp-neo.exe", "vodka.exe"] {
            if let Some(d) = auto_find(
                &[
                    root.join("bin"),
                    root.join("larp-phone-arcade").join("bin"),
                    parent.join("larp-phone-arcade").join("bin"),
                ],
                name,
            ) {
                found = Some(d);
                break;
            }
        }
        if let Some(d) = found {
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
    if !cfg.get("VPHONE_VM").is_some_and(|d| is_vm_dir(Path::new(d))) {
        if let Some(d) = find_vm_dir(root, &parent) {
            cfg.insert("VPHONE_VM".into(), d);
        }
    }
    // Keep the phone game save that this PC already has. Without this, larp.exe
    // wrote a new empty save next to larp.exe and every score was gone.
    let current = cfg.get("PHONE_SAVE").map(PathBuf::from).filter(|p| p.is_file());
    let keep = current.as_ref().map(|p| save_score(p)).unwrap_or(0);
    if let Some(found) = find_phone_save(root) {
        if save_score(&found) > keep {
            cfg.insert("PHONE_SAVE".into(), found.to_string_lossy().into_owned());
        }
    } else if current.is_none() {
        cfg.insert(
            "PHONE_SAVE".into(),
            universal_save_path().to_string_lossy().into_owned(),
        );
    }
}

fn python_cmd() -> Option<String> {
    for name in ["python", "py"] {
        if let Ok(o) = Command::new(name)
            .arg("--version")
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        {
            let txt = String::from_utf8_lossy(&o.stdout).to_ascii_lowercase()
                + &String::from_utf8_lossy(&o.stderr).to_ascii_lowercase();
            if o.status.success() && txt.contains("python") {
                return Some(name.to_owned());
            }
        }
    }
    // A Python that this launcher installed is not on our PATH until a restart.
    if let Some(local) = env::var("LOCALAPPDATA").ok().map(PathBuf::from) {
        for version in ["Python313", "Python312", "Python314"] {
            let exe = local
                .join("Programs")
                .join("Python")
                .join(version)
                .join("python.exe");
            if exe.is_file() {
                return Some(exe.to_string_lossy().into_owned());
            }
        }
    }
    None
}

fn write_queue(queue: &[(PathBuf, String)]) -> PathBuf {
    let path = env::temp_dir().join("pocket_ios_queue.txt");
    let body: String = queue
        .iter()
        .map(|(p, _)| format!("{}\r\n", p.display()))
        .collect();
    let _ = fs::write(&path, body);
    path
}

fn python_version() -> Option<String> {
    let out = Command::new(python_cmd()?)
        .arg("--version")
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    let mut text = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    if text.is_empty() {
        text = String::from_utf8_lossy(&out.stderr).trim().to_owned();
    }
    let version = text.trim_start_matches("Python ").trim().to_owned();
    (!version.is_empty()).then_some(version)
}

/// The animated banner is embedded, so a launcher-only download still has art.
fn ensure_banner() -> PathBuf {
    let path = env::temp_dir().join("pocket_ios_banner.gif");
    if fs::read(&path).map(|b| b != BANNER_GIF).unwrap_or(true) {
        let _ = fs::write(&path, BANNER_GIF);
    }
    path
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
            "4",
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

fn latest_tag() -> Option<String> {
    let json = http_get(RELEASE_API)?;
    json_string_field(&json, "tag_name")
}

/// True when the installed phone scripts are not the ones this launcher ships.
fn runtime_is_old(root: &Path) -> bool {
    let path = root.join("vphone-runtime").join("app").join("VERSION");
    match fs::read_to_string(path) {
        Ok(text) => !text.trim().starts_with(RUNTIME_VERSION),
        Err(_) => true,
    }
}

/// A newer release, or an old phone runtime, means the whole bundle must be replaced.
fn auto_update_reason(root: &Path) -> Option<String> {
    // A copy that did not finish (the phone held its exe open) tries again now.
    if root.join("pocket-ios-update-pending.txt").is_file() {
        return Some("unfinished update".to_owned());
    }
    let tag = latest_tag();
    if let Some(ref t) = tag {
        if is_newer(t, VERSION) {
            return Some(t.clone());
        }
    }
    if runtime_is_old(root) {
        return Some(tag.unwrap_or_else(|| "runtime".to_owned()));
    }
    None
}

/// Download the full bundle and copy it over this folder, then start the new exe.
/// The launcher exits first: Windows locks a running exe, so the copy needs it gone.
fn spawn_auto_update(root: &Path) -> bool {
    let bat = root.join("pocket-ios-auto-update.cmd");
    // Left behind until the emulator exe in the bundle matches the installed one.
    // A phone that was still running can lock its exe; the next start tries again.
    let marker = root.join("pocket-ios-update-pending.txt");
    let _ = fs::write(&marker, "update started\r\n");
    let body = format!(
        "@echo off\r\n\
         title Pocket-iOS - updating to the newest release\r\n\
         echo.\r\n\
         echo  Downloading the newest Pocket-iOS files from GitHub.\r\n\
         echo  The launcher starts again when it is done. Your game files and phone stay.\r\n\
         echo.\r\n\
         ping -n 4 127.0.0.1 >nul\r\n\
         taskkill /f /im Pocket-iOS.exe >nul 2>&1\r\n\
         set \"ZIP=%TEMP%\\Pocket-iOS.exe.zip\"\r\n\
         set \"UNPACK=%TEMP%\\pios-bundle\"\r\n\
         curl.exe -fL --progress-bar -o \"%ZIP%\" \"{url}\"\r\n\
         if errorlevel 1 goto failed\r\n\
         if exist \"%UNPACK%\" rmdir /s /q \"%UNPACK%\"\r\n\
         echo Unpacking...\r\n\
         powershell -NoProfile -ExecutionPolicy Bypass -Command \"Expand-Archive -Force -LiteralPath '%ZIP%' -DestinationPath '%UNPACK%'\"\r\n\
         if errorlevel 1 goto failed\r\n\
         set \"SRC=%UNPACK%\\Pocket-iOS\"\r\n\
         if not exist \"%SRC%\\Pocket-iOS.exe\" set \"SRC=%UNPACK%\"\r\n\
         echo Copying files...\r\n\
         robocopy \"%SRC%\" \"%~dp0.\" /E /NFL /NDL /NJH /NJS /NP /R:0 /W:0\r\n\
         rem Check the emulator exe: a running phone can lock it, and then it stays old.\r\n\
         set \"MARK=%~dp0pocket-ios-update-pending.txt\"\r\n\
         set \"NEWQ=%SRC%\\vphone-runtime\\app\\bin\\qemu-system-aarch64.exe\"\r\n\
         set \"OLDQ=%~dp0vphone-runtime\\app\\bin\\qemu-system-aarch64.exe\"\r\n\
         if not exist \"%NEWQ%\" goto nocmp\r\n\
         if not exist \"%OLDQ%\" goto partial\r\n\
         powershell -NoProfile -ExecutionPolicy Bypass -Command \"if ((Get-FileHash -Algorithm MD5 -LiteralPath '%NEWQ%').Hash -eq (Get-FileHash -Algorithm MD5 -LiteralPath '%OLDQ%').Hash) {{ exit 0 }} else {{ exit 1 }}\"\r\n\
         if errorlevel 1 goto partial\r\n\
         :nocmp\r\n\
         del \"%MARK%\" >nul 2>&1\r\n\
         rmdir /s /q \"%UNPACK%\"\r\n\
         del /q \"%ZIP%\"\r\n\
         echo Done. Starting Pocket-iOS.exe...\r\n\
         start \"\" \"%~dp0Pocket-iOS.exe\"\r\n\
         del \"%~f0\"\r\n\
         exit /b 0\r\n\
         :partial\r\n\
         echo.\r\n\
         echo  The phone is still running, so its emulator file stayed old.\r\n\
         echo  Stop the phone, then start Pocket-iOS again to finish the update.\r\n\
         pause\r\n\
         rmdir /s /q \"%UNPACK%\"\r\n\
         del /q \"%ZIP%\"\r\n\
         start \"\" \"%~dp0Pocket-iOS.exe\"\r\n\
         del \"%~f0\"\r\n\
         exit /b 1\r\n\
         :failed\r\n\
         echo.\r\n\
         echo  The update did not finish. Starting Pocket-iOS again.\r\n\
         pause\r\n\
         rmdir /s /q \"%UNPACK%\"\r\n\
         del /q \"%ZIP%\"\r\n\
         start \"\" \"%~dp0Pocket-iOS.exe\"\r\n\
         del \"%~f0\"\r\n\
         exit /b 1\r\n",
        url = BUNDLE_ASSET
    );
    if fs::write(&bat, body).is_err() {
        return false;
    }
    Command::new("cmd")
        .args(["/C", &bat.to_string_lossy()])
        .spawn()
        .is_ok()
}

#[allow(dead_code)]
fn latest_tag_cached() -> Option<String> {
    let text = fs::read_to_string(update_state_path()).ok()?;
    let first = text.lines().next()?.trim().to_owned();
    if first.starts_with("AVAILABLE ") {
        Some(first["AVAILABLE ".len()..].trim().to_owned())
    } else {
        None
    }
}

/// Small text log next to the exe, so a silent failure leaves a trace.
fn log_line(root: &Path, message: &str) {
    use std::io::Write;
    let path = root.join("pocket-ios.log");
    if fs::metadata(&path).map(|m| m.len() > 512_000).unwrap_or(false) {
        let _ = fs::remove_file(&path);
    }
    if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(&path) {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let _ = writeln!(file, "{stamp} {message}");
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

/// A message box with Yes and No. True only when the user picks Yes.
fn ask_yes_no(title: &str, text: &str) -> bool {
    let ps = format!(
        "Add-Type -AssemblyName System.Windows.Forms; \
         if ([System.Windows.Forms.MessageBox]::Show('{}','{}', \
         [System.Windows.Forms.MessageBoxButtons]::YesNo, \
         [System.Windows.Forms.MessageBoxIcon]::Warning) -eq 'Yes') {{ Write-Output 'YES' }}",
        text.replace('\'', "''"),
        title.replace('\'', "''")
    );
    match Command::new("powershell")
        .args(["-NoProfile", "-STA", "-Command", &ps])
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .output()
    {
        Ok(o) => String::from_utf8_lossy(&o.stdout).contains("YES"),
        Err(_) => false,
    }
}

/// larp.exe is built with Visual C++, so it needs the Microsoft Visual C++
/// runtime. A clean Windows PC does not have it: the game stops at once with
/// "VCRUNTIME140.dll was not found". Install Microsoft's redistributable once.
fn ensure_vc_runtime(root: &Path, larp_dir: &str) -> bool {
    let system32 = env::var("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(r"C:\Windows"))
        .join("System32");
    // Some runtime bundles carry the runtime DLLs next to larp.exe. Windows
    // loads those first, so the PC needs no redistributable then.
    let beside_larp = ["vcruntime140.dll", "msvcp140.dll"]
        .iter()
        .all(|name| Path::new(larp_dir).join(name).is_file());
    let vc_runtime_present = || beside_larp || system32.join("vcruntime140.dll").is_file();
    if vc_runtime_present() {
        return true;
    }
    log_line(root, "play: Visual C++ runtime missing");
    if !ask_yes_no(
        "One more part is needed",
        "GTA VI needs the Microsoft Visual C++ runtime, and this PC does not have it yet.\n\n\
         Install it now? It downloads about 25 MB from Microsoft and takes a minute.",
    ) {
        message_box(
            "GTA VI cannot start without the Visual C++ runtime",
            "Download vc_redist.x64.exe from Microsoft and run it. Then start Pocket-iOS again.\n\n\
             https://aka.ms/vs/17/release/vc_redist.x64.exe",
        );
        open_url(VC_REDIST_URL);
        return false;
    }
    let exe = env::temp_dir().join("vc_redist.x64.exe");
    let _ = fs::remove_file(&exe);
    let downloaded = Command::new(curl_bin())
        .args([
            "-fL",
            "--max-time",
            "300",
            "-o",
            &exe.to_string_lossy(),
            VC_REDIST_URL,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    let valid = fs::read(&exe)
        .map(|b| b.len() > 5_000_000 && b.starts_with(b"MZ"))
        .unwrap_or(false);
    if !downloaded || !valid {
        let _ = fs::remove_file(&exe);
        message_box(
            "The download failed",
            "Pocket-iOS could not download the Visual C++ runtime.\n\n\
             Download vc_redist.x64.exe from Microsoft and run it, then start Pocket-iOS again.",
        );
        open_url(VC_REDIST_URL);
        return false;
    }
    // CreateProcess cannot raise the UAC prompt, so start the installer through
    // PowerShell's RunAs verb: Windows asks for administrator rights and waits.
    // Exit code 3010 means it worked and a restart is wanted, not needed.
    let ps = format!(
        "$p = Start-Process -FilePath '{}' -ArgumentList '/install','/passive','/norestart' \
         -Verb RunAs -Wait -PassThru; Write-Output ('CODE=' + $p.ExitCode)",
        exe.to_string_lossy().replace('\'', "''")
    );
    let ran = Command::new("powershell")
        .args(["-NoProfile", "-STA", "-Command", &ps])
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .output()
        .map(|o| {
            let text = String::from_utf8_lossy(&o.stdout);
            text.contains("CODE=0") || text.contains("CODE=3010")
        })
        .unwrap_or(false);
    let _ = fs::remove_file(&exe);
    let present = vc_runtime_present();
    log_line(root, &format!("play: Visual C++ runtime install ran={ran} present={present}"));
    if !present {
        message_box(
            "The Visual C++ runtime did not install",
            "Run vc_redist.x64.exe as administrator, then start Pocket-iOS again.\n\n\
             https://aka.ms/vs/17/release/vc_redist.x64.exe",
        );
        open_url(VC_REDIST_URL);
    }
    present
}

/// Python 3 installs .ipa files. A new Windows PC has none, so install it here:
/// one click, no web page, and no PATH checkbox for the user to find.
fn ensure_python(root: &Path) -> bool {
    if python_cmd().is_some() {
        return true;
    }
    log_line(root, "python missing");
    if !ask_yes_no(
        "Python 3 is needed for apps",
        "Pocket-iOS uses Python 3 to install .ipa apps.\n\n\
         Install it now? It downloads about 28 MB from python.org and takes a minute.",
    ) {
        message_box(
            "Python 3 is not installed",
            "Install Python 3 from python.org and tick 'Add python.exe to PATH'. Then start Pocket-iOS again.\n\n\
             https://www.python.org/downloads/windows/",
        );
        open_url("https://www.python.org/downloads/windows/");
        return false;
    }
    let exe = env::temp_dir().join("python-3.13.9-amd64.exe");
    let _ = fs::remove_file(&exe);
    let downloaded = Command::new(curl_bin())
        .args([
            "-fL",
            "--max-time",
            "300",
            "-o",
            &exe.to_string_lossy(),
            PYTHON_URL,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    let valid = fs::read(&exe)
        .map(|b| b.len() > 10_000_000 && b.starts_with(b"MZ"))
        .unwrap_or(false);
    if !downloaded || !valid {
        let _ = fs::remove_file(&exe);
        message_box(
            "The download failed",
            "Pocket-iOS could not download Python 3.\n\n\
             Install it from python.org and tick 'Add python.exe to PATH', then start Pocket-iOS again.",
        );
        open_url("https://www.python.org/downloads/windows/");
        return false;
    }
    // A per-user install needs no administrator prompt. PrependPath sets PATH
    // for new programs; python_cmd() also looks in the default folder.
    let ran = Command::new(&exe)
        .args([
            "/passive",
            "InstallAllUsers=0",
            "PrependPath=1",
            "Include_test=0",
            "Include_launcher=1",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    let _ = fs::remove_file(&exe);
    let present = python_cmd().is_some();
    log_line(root, &format!("python install ran={ran} present={present}"));
    if !present {
        message_box(
            "Python 3 did not install",
            "Install Python 3 from python.org and tick 'Add python.exe to PATH', then start Pocket-iOS again.",
        );
        open_url("https://www.python.org/downloads/windows/");
    }
    present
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
        ("uninstall_ipa.py", UNINSTALL_PY),
        ("app_icons.py", APP_ICONS_PY),
        ("ios_notifications.py", IOS_NOTIFY_PY),
    ] {
        let path = scripts.join(name);
        let current = fs::read_to_string(&path).unwrap_or_default();
        if current != body {
            let _ = fs::write(&path, body);
        }
    }
    // The remove-app button lives in the IPA folder next to Install-IPA.bat.
    let uninstall_bat = ipa_dir.join("Uninstall-IPA.bat");
    let current = fs::read_to_string(&uninstall_bat).unwrap_or_default();
    if current != UNINSTALL_BAT {
        let _ = fs::write(&uninstall_bat, UNINSTALL_BAT);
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
            let mut args = vec![
                "-NoProfile".to_string(),
                "-ExecutionPolicy".to_string(),
                "Bypass".to_string(),
                "-File".to_string(),
                ps1.to_string_lossy().into_owned(),
                "-Gui".to_string(),
            ];
            // Older runtimes have no -MakePhone. Pass it only when the script knows it.
            if fs::read_to_string(&ps1).is_ok_and(|text| text.contains("MakePhone")) {
                args.push("-MakePhone".to_string());
            }
            let ok = Command::new("powershell")
                .args(&args)
                .env("POCKET_IOS_VM_NEW", cfg.get("VM_NEW").map(String::as_str).unwrap_or(""))
                .status()
                .is_ok_and(|status| status.success());
            if ok {
                return;
            }
            message_box(
                "The phone maker did not start",
                "Windows PowerShell could not open the phone maker. Install the full Pocket-iOS zip again, then press step 2 again.",
            );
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

/// Where the phone notifications go for the game to show.
fn notify_file_path() -> PathBuf {
    match env::var("LOCALAPPDATA") {
        Ok(local) => Path::new(&local).join("VIctory").join("ios_notifications.txt"),
        Err(_) => env::temp_dir().join("ios_notifications.txt"),
    }
}

/// Stop a watcher left behind by a game that closed badly. Two watchers write
/// every notification twice, and the game then shows two popups for one message.
fn stop_stale_notify_watchers() {
    let script = "Get-CimInstance Win32_Process -Filter \"Name like 'python%'\" | \
        Where-Object { $_.CommandLine -like '*ios_notifications.py*' } | \
        ForEach-Object { Stop-Process -Id $_.ProcessId -Force }";
    let _ = Command::new("powershell")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW)
        .status();
}

/// Follow the phone's notifications and write new ones for the in-game popup.
fn start_notify_watch(root: &Path, vphone_app: &str) -> Option<std::process::Child> {
    let py = python_cmd()?;
    let script = root.join("scripts").join("ios_notifications.py");
    if !script.is_file() {
        return None;
    }
    stop_stale_notify_watchers();
    let out = notify_file_path();
    let shots = out
        .parent()
        .map(|dir| dir.join("notifications"))
        .unwrap_or_else(|| std::env::temp_dir().join("notifications"));
    if let Some(dir) = out.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let _ = fs::create_dir_all(&shots);
    // Python itself is the child, so killing it at the end of the game really
    // stops it. Through `cmd /C` the python process outlived the game.
    Command::new(py)
        .arg(&script)
        .args(["--vphone-app", vphone_app, "--watch", "--out"])
        .arg(&out)
        .arg("--shots")
        .arg(&shots)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .ok()
}

/// Copy a dropped or picked .ipa into the IPA folder, so it can install again later.
fn import_ipa(root: &Path, path: &Path) -> Option<PathBuf> {
    let ipa_dir = root.join("IPA");
    let _ = fs::create_dir_all(&ipa_dir);
    if path.parent() == Some(ipa_dir.as_path()) {
        return Some(path.to_path_buf());
    }
    let name = path.file_name()?.to_os_string();
    let dest = ipa_dir.join(&name);
    if dest.is_file() {
        let old = fs::metadata(&dest).map(|m| m.len()).ok();
        let new = fs::metadata(path).map(|m| m.len()).ok();
        if old.is_some() && old == new {
            return Some(dest);
        }
    }
    fs::copy(path, &dest).ok().map(|_| dest)
}

/// Install .ipa files onto Disk.img. `quiet` hides the console (auto-install).
fn install_ipas(root: &Path, app: &str, vm: &str, ipas: &[PathBuf], keep_running: bool, quiet: bool) -> bool {
    // A dropped .ipa must work on a fresh PC too, so offer the same install.
    if !ensure_python(root) {
        return false;
    }
    let Some(py) = python_cmd() else {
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

/// Open a console window that lists the apps on the phone and removes the one you pick.
/// The script starts the headless phone by itself when iOS 27 is not running.
fn remove_app(root: &Path, app: &str, vm: &str) {
    if !ensure_python(root) {
        return;
    }
    let Some(py) = python_cmd() else {
        return;
    };
    let script = root.join("scripts").join("uninstall_ipa.py");
    let bat = root.join("pocket-ios-remove-app.cmd");
    let body = format!(
        "@echo off\r\ntitle Pocket-iOS - remove an app\r\n\
         \"{py}\" \"{script}\" --vphone-app \"{app}\" --vm \"{vm}\"\r\n\
         echo.\r\necho Close this window when you are done.\r\n\
         pause\r\ndel \"%~f0\"\r\n",
        py = py,
        script = script.display(),
        app = app,
        vm = vm
    );
    if fs::write(&bat, body).is_ok() {
        let path = bat.to_string_lossy().into_owned();
        let _ = Command::new("cmd").args(["/C", &path]).spawn();
    }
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

#[allow(dead_code)]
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

    let banner = ensure_banner();
    let exe = env::current_exe().unwrap_or_default();
    let queue = if is_vm_dir(Path::new(&vm)) {
        pending_ipas(root, &vm).0
    } else {
        Vec::new()
    };
    let queue_file = write_queue(&queue);
    let ps = PS_TEMPLATE
        .replace("__VER__", VERSION)
        .replace("__GAME__", &esc(&game))
        .replace("__VM__", &esc(&vm))
        .replace("__ROOT__", &esc(&root.to_string_lossy()))
        .replace("__STATE__", &esc(&update_state_path().to_string_lossy()))
        .replace("__PYOK__", if python_cmd().is_some() { "TRUE" } else { "FALSE" })
        .replace("__QUEUE__", &esc(&queue_file.to_string_lossy()))
        .replace("__QUEUE_COUNT__", &queue.len().to_string())
        .replace("__VPHONE_APP__", &esc(cfg.get("VPHONE_APP").map(String::as_str).unwrap_or("")))
        .replace("__PY__", &python_cmd().unwrap_or_else(|| "python".to_owned()))
        .replace("__PYVER__", &python_version().unwrap_or_else(|| "3".to_owned()))
        .replace("__BANNER__", &esc(&banner.to_string_lossy()))
        .replace("__EXE__", &esc(&exe.to_string_lossy()))
        .replace("__IPA_COUNT__", &ipa_count.to_string())
        .replace("__DROPPED__", &dropped.to_string())
        .replace("__BUILD__", cfg.get("BUILD").map(String::as_str).unwrap_or("larp"));

    // The window script is longer than a Windows command line allows (~32k), so
    // write it to a temp file and run it with -File. The BOM makes PowerShell 5.1
    // read it as UTF-8.
    let gui_ps = env::temp_dir().join("pocket_ios_gui.ps1");
    if fs::write(&gui_ps, format!("\u{feff}{ps}")).is_err() {
        return "CANCEL".to_owned();
    }
    let out = Command::new("powershell")
        .args(["-NoProfile", "-STA", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&gui_ps)
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    let _ = fs::remove_file(&gui_ps);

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

const PS_TEMPLATE: &str = include_str!("gui.ps1");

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
        } else if is_vm_dir(&p) {
            cfg.insert("VPHONE_VM".into(), p.to_string_lossy().into_owned());
        } else if p.join("vphone.ps1").is_file() {
            cfg.insert("VPHONE_APP".into(), p.to_string_lossy().into_owned());
        } else if ["larp.exe", "larp-neo.exe", "vodka.exe"]
            .iter()
            .any(|n| p.join(n).is_file())
        {
            cfg.insert("LARP_DIR".into(), p.to_string_lossy().into_owned());
        } else if ["larp.exe", "larp-neo.exe", "vodka.exe"]
            .iter()
            .any(|n| p.join("bin").join(n).is_file())
        {
            cfg.insert("LARP_DIR".into(), p.join("bin").to_string_lossy().into_owned());
        }
    }

    quick_detect(&root, &mut cfg);

    let _ = fs::remove_file(update_state_path());

    // Old files, or a new release, replace themselves before the window opens.
    if !had_args {
        if let Some(reason) = auto_update_reason(&root) {
            log_line(&root, &format!("auto update for {reason}"));
            if spawn_auto_update(&root) {
                return;
            }
            log_line(&root, "auto update did not start");
        }
    }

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
            log_line(&root, &format!("window action: {action}"));
            save_config(&cfg_path, &cfg);
            let mut more = take_dropped(&mut cfg);
            dropped_ipas.append(&mut more);

            match action.as_str() {
                "PLAY" => break,
                "CREATE_VM" => {
                    create_vm(&cfg);
                    if let Some(dest) = cfg.remove("VM_NEW") {
                        if is_vm_dir(Path::new(&dest)) {
                            cfg.insert("VPHONE_VM".into(), dest);
                        }
                    }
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
                    // Keep a copy in IPA\ so the app installs again after a removal.
                    let chosen: Vec<PathBuf> = chosen
                        .iter()
                        .map(|p| import_ipa(&root, p).unwrap_or_else(|| p.clone()))
                        .collect();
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
                "UNINSTALL" => match (cfg.get("VPHONE_APP").cloned(), cfg.get("VPHONE_VM").cloned()) {
                    (Some(app), Some(vm)) => remove_app(&root, &app, &vm),
                    _ => message_box(
                        "Set up the iOS 27 VM first",
                        "Pocket-iOS needs the vphone runtime and a phone folder (Disk.img) before it can remove apps.\n\nPress 'Set Up iOS 27 VM'.",
                    ),
                },
                "OPEN_IPA" => {
                    let _ = Command::new("explorer")
                        .arg(root.join("IPA"))
                        .creation_flags(CREATE_NO_WINDOW)
                        .spawn();
                }
                "INSTALL_PYTHON" => {
                    ensure_python(&root);
                }
                "GUIDE" => open_url(SETUP_DOC),
                "RELEASES" => open_url(RELEASES_PAGE),
                "RUNTIME" => download_runtime(&root),
                "CHECK" => {
                    let _ = fs::remove_file(update_state_path());
                    run_update_check();
                }
                "UPDATE" => {
                    // The button now installs the launcher and the runtime together.
                    if !spawn_auto_update(&root) {
                        open_url(RELEASES_PAGE);
                    }
                    return;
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
            // Keep a copy in IPA\ so the app installs again after a removal.
            let local: Vec<PathBuf> = dropped_ipas
                .iter()
                .map(|p| import_ipa(&root, p).unwrap_or_else(|| p.clone()))
                .collect();
            install_ipas(&root, &app, &vm, &local, true, false);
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
        if !cfg.get("LARP_DIR").is_some_and(|d| {
            ["larp.exe", "larp-neo.exe", "vodka.exe"]
                .iter()
                .any(|n| Path::new(&d).join(n).is_file())
        }) {
            missing.push("- GTA VI runtime (bin\\larp.exe, bin\\larp-neo.exe or bin\\vodka.exe)");
        }
        if !cfg.get("VPHONE_APP").is_some_and(|d| Path::new(&d).join("vphone.ps1").is_file()) {
            missing.push("- iOS runtime (vphone-runtime)");
        }
        if !cfg.get("VPHONE_VM").is_some_and(|d| is_vm_dir(Path::new(&d))) {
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

    // The window installs waiting apps itself, with a progress bar. This only reports skips.
    if is_vm_dir(Path::new(&vphone_vm)) {
        let (_, skipped) = pending_ipas(&root, &vphone_vm);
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

    // Use the save this PC already has, so high scores and settings continue.
    let phone_save = cfg
        .get("PHONE_SAVE")
        .cloned()
        .filter(|p| !p.trim().is_empty())
        .unwrap_or_else(|| universal_save_path().to_string_lossy().into_owned());
    let story_data = story_data_dir(&root);
    log_line(&root, &format!("play: phone save={phone_save}"));
    log_line(&root, &format!("play: story data={}", story_data.display()));

    // larp.exe stops on a clean PC without the Visual C++ runtime. Get it first,
    // so the user reads one clear prompt and not a DLL error.
    if !ensure_vc_runtime(&root, &larp_dir) {
        return;
    }

    // Pre-boot & auto-unlock headless iOS 27 in parallel while GTA VI loads!
    start_headless_ios(&vphone_app, &vphone_vm);
    log_line(&root, &format!("play: ios started vm={vphone_vm}"));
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

    // Let the game show the phone's notifications as popups while the phone is away.
    let notify_out = notify_file_path();
    let mut notify_watch = start_notify_watch(&root, &vphone_app);
    if notify_watch.is_some() {
        log_line(&root, &format!("play: phone notifications -> {}", notify_out.display()));
    }

    // Launch GTA VI on the build the user picked (auto-retry the intermittent frame-0 assertion).
    let build = cfg.get("BUILD").map(String::as_str).unwrap_or("larp");
    let exe_name = match build {
        "neo" => "larp-neo.exe",
        "vodka" => "vodka.exe",
        _ => "larp.exe",
    };
    let larp_exe = Path::new(&larp_dir).join(exe_name);
    let shader_replace = if build == "neo" && Path::new(&larp_dir).join("larp-neo-shader-replace").is_dir() {
        Path::new(&larp_dir).join("larp-neo-shader-replace")
    } else if build == "vodka" && Path::new(&larp_dir).join("vodka-shader-replace").is_dir() {
        Path::new(&larp_dir).join("vodka-shader-replace")
    } else {
        Path::new(&larp_dir).join("shader-replace")
    };
    let game_exe = Path::new(&game_dir).join("game_scarlett_master.exe");
    log_line(&root, &format!("play: {build} {} run {}", larp_exe.display(), game_exe.display()));
    let started = std::time::Instant::now();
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
            .env("LARP_SHADER_REPLACE", &shader_replace)
            .env("LARP_DLSS_PATH", Path::new(&larp_dir).join("dlss"))
            .env("LARP_FSR_PATH", Path::new(&larp_dir).join("fsr"))
            .env("LARP_FRAME_RATE", "60")
            .env("LARP_DS_TRIGGERS", "1")
            .env("LARP_PROMPTS", "auto")
            .env("LARP_TRAINER", "0")
            .env("LARP_D3D12_DRED", "1")
            // The phone game save and the shared GTA VI story save.
            .env("VICTORY_PHONE_SAVE", &phone_save)
            .env("LARP_DATA_DIR", &story_data)
            // larp.exe reads these two names to find the phone. Absolute paths,
            // so the Disk.img is the one this launcher found.
            .env("POCKET_IOS_RUNTIME_DIR", &vphone_app)
            .env("POCKET_IOS_VM_DIR", &vphone_vm)
            .env("POCKET_IOS_VPHONE_APP", &vphone_app)
            .env("POCKET_IOS_VPHONE_VM", &vphone_vm)
            // The watched notification file, read by the game for its popups.
            .env("POCKET_IOS_NOTIFY", &notify_out)
            .creation_flags(CREATE_NO_WINDOW)
            .status();
        match status {
            Ok(s) => {
                let exit_code = s.code().unwrap_or(-1);
                log_line(&root, &format!("larp exit {exit_code} after {}s", started.elapsed().as_secs()));
                if exit_code == -2147483645 && attempt < 3 {
                    thread::sleep(Duration::from_secs(2));
                    continue;
                }
                if exit_code != 0 && started.elapsed().as_secs() < 90 {
                    message_box(
                        "GTA VI closed early",
                        &format!(
                            "larp.exe stopped with exit code {exit_code}.\n\nDetails: {}",
                            root.join("pocket-ios.log").display()
                        ),
                    );
                }
                break;
            }
            Err(err) => {
                log_line(&root, &format!("larp did not start: {err}"));
                message_box(
                    "Could not start GTA VI",
                    &format!(
                        "Windows could not start:\n{}\n\n{}\n\nDetails: {}",
                        larp_exe.display(),
                        err,
                        root.join("pocket-ios.log").display()
                    ),
                );
                break;
            }
        }
    }

    if let Some(mut watcher) = notify_watch.take() {
        let _ = watcher.kill();
        let _ = watcher.wait();
    }

    // Cleanly shut down headless iOS 27 so APFS flushes all saves to Disk.img
    stop_headless_ios(&vphone_app, &vphone_vm);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_a_dropped_ipa_into_the_ipa_folder() {
        let base = std::env::temp_dir().join(format!("pios_import_{}", std::process::id()));
        let root = base.join("root");
        let downloads = base.join("downloads");
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(&downloads).unwrap();
        let src = downloads.join("Game.ipa");
        fs::write(&src, b"zipdata").unwrap();

        let dest = import_ipa(&root, &src).unwrap();
        assert_eq!(dest, root.join("IPA").join("Game.ipa"));
        assert_eq!(fs::read(&dest).unwrap(), b"zipdata");
        // A second drop of the same file reuses the copy.
        assert_eq!(import_ipa(&root, &src).unwrap(), dest);
        // A file that already sits in IPA\ is not copied onto itself.
        assert_eq!(import_ipa(&root, &dest).unwrap(), dest);
        let _ = fs::remove_dir_all(&base);
    }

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
    fn finds_the_phone_folder_in_a_qemu_command_line() {
        let line = "\"qemu-system-aarch64.exe\" \"-drive\" \"file=C:/Phones/vphone-ios27/Disk.img,if=pflash,format=raw,file.locking=off\" \"-drive\" \"file=C:/Phones/vphone-ios27/nvram.bin,if=none\"";
        assert_eq!(
            vm_dir_from_cmdline(line),
            Some(PathBuf::from(r"C:\Phones\vphone-ios27"))
        );
        assert_eq!(vm_dir_from_cmdline("no phone running"), None);
    }

    #[test]
    fn reads_saved_phone_paths_with_bom_and_quotes() {
        assert_eq!(clean_path_line("\u{feff}\"C:\\phones\\ios27\"\r"), "C:\\phones\\ios27");
    }

    #[test]
    fn a_save_with_more_progress_scores_higher() {
        let dir = env::temp_dir().join("pocket_ios_save_score_test");
        let _ = fs::create_dir_all(&dir);
        let fresh = dir.join("fresh.toml");
        let played = dir.join("played.toml");
        let _ = fs::write(&fresh, "volume_pct = 65\ngd_total_attempts = 0\nflappy_theme = 1\n");
        let _ = fs::write(
            &played,
            "volume_pct = 100\ngd_total_attempts = 79\nflappy_best = 16\nss_coins = 242\n",
        );
        assert!(save_score(&played) > save_score(&fresh));
        assert_eq!(save_score(&dir.join("missing.toml")), 0);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn picks_the_save_with_the_most_progress() {
        let dir = env::temp_dir().join("pocket_ios_save_pick_test");
        let _ = fs::remove_dir_all(&dir);
        let root = dir.join("Pocket-iOS");
        let old_bat = dir.join("gta6phone-iphone-duo").join("bin");
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(&old_bat).unwrap();
        fs::write(root.join("phone_arcade_save.toml"), "gd_total_attempts = 500000\n").unwrap();
        fs::write(
            old_bat.join("phone_arcade_save.toml"),
            "gd_total_attempts = 999999\nss_coins = 900000\n",
        )
        .unwrap();
        assert_eq!(
            find_phone_save(&root),
            Some(old_bat.join("phone_arcade_save.toml"))
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn reads_tag_name_from_github_json() {
        let json = r#"{"url":"https://api.github.com/x","tag_name":"v1.1.01","name":"Pocket-iOS v1.1.01"}"#;
        assert_eq!(json_string_field(json, "tag_name").as_deref(), Some("v1.1.01"));
        assert_eq!(json_string_field(json, "missing"), None);
    }
}
