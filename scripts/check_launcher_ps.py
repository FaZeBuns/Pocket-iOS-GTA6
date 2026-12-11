"""Syntax-check the launcher's PowerShell GUI template.

The launcher builds its window from the PS_TEMPLATE string in
launcher/src/main.rs. This test fills the placeholders with sample paths and
asks PowerShell to parse the result, so a typo fails here and not in front of
a user.

    python scripts/check_launcher_ps.py
"""

import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MAIN_RS = ROOT / "launcher" / "src" / "main.rs"

SAMPLES = {
    "__VER__": "1.1.01",
    "__GAME__": r"E:\Gamefiles\MyAssets",
    "__VM__": r"C:\Users\sample\vphone-ios27",
    "__ROOT__": r"C:\Pocket-iOS",
    "__STATE__": r"C:\Users\sample\AppData\Local\Temp\pocket_ios_update_state.txt",
    "__IPA_COUNT__": "0",
    "__DROPPED__": "0",
    "__URL_SETUP__": "https://github.com/FaZeBuns/Pocket-iOS-GTA6/blob/main/docs/SETUP.md",
    "__URL_IPA__": "https://github.com/FaZeBuns/Pocket-iOS-GTA6/blob/main/IPA/README.md",
    "__URL_LARP__": "https://github.com/larpcity/larp/releases",
}


def template() -> str:
    text = MAIN_RS.read_text(encoding="utf-8")
    match = re.search(r'const PS_TEMPLATE: &str = r#"(.*?)"#;', text, re.S)
    if not match:
        print("FAIL: PS_TEMPLATE not found in launcher/src/main.rs")
        sys.exit(1)
    body = match.group(1)
    for key, value in SAMPLES.items():
        body = body.replace(key, value)
    return body


def main():
    ps = template()
    tmp = Path(__import__("tempfile").gettempdir()) / "pocket_ios_gui_check.ps1"
    tmp.write_text(ps, encoding="utf-8")
    cmd = [
        "powershell",
        "-NoProfile",
        "-Command",
        f"$e=$null; [void][System.Management.Automation.Language.Parser]::ParseFile('{tmp}', [ref]$null, [ref]$e); "
        "if ($e) { $e | ForEach-Object { Write-Output $_.Message }; exit 1 } else { Write-Output 'PS syntax OK' }",
    ]
    result = subprocess.run(cmd, capture_output=True, text=True)
    print((result.stdout + result.stderr).strip())
    tmp.unlink(missing_ok=True)
    sys.exit(result.returncode)


if __name__ == "__main__":
    main()
