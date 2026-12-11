// Compile pocket.rc with the Windows resource compiler so Pocket-iOS.exe has
// the app icon and version info in Explorer. If rc.exe is not found, the build
// continues without the icon instead of failing.

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn find_rc() -> Option<PathBuf> {
    if Command::new("rc.exe").arg("/?").output().is_ok() {
        return Some(PathBuf::from("rc.exe"));
    }
    let base = PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let mut versions: Vec<PathBuf> = fs::read_dir(&base)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    versions.sort();
    for version in versions.iter().rev() {
        let rc = version.join("x64").join("rc.exe");
        if rc.is_file() {
            return Some(rc);
        }
    }
    None
}

fn main() {
    println!("cargo:rerun-if-changed=pocket.rc");
    println!("cargo:rerun-if-changed=assets/pocket.ico");

    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let out = PathBuf::from(env::var("OUT_DIR").unwrap()).join("pocket.res");

    let Some(rc) = find_rc() else {
        println!("cargo:warning=rc.exe not found - building without the app icon");
        return;
    };

    let status = Command::new(rc)
        .current_dir(&manifest)
        .arg("/nologo")
        .arg("/fo")
        .arg(&out)
        .arg("pocket.rc")
        .status();

    match status {
        Ok(s) if s.success() => println!("cargo:rustc-link-arg={}", out.display()),
        _ => println!("cargo:warning=resource compile failed - building without the app icon"),
    }
}
