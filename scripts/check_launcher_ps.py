"""Syntax-check the launcher's PowerShell GUI.

The launcher loads its window from launcher/src/gui.ps1 with include_str!, then
fills in the __PLACEHOLDER__ tokens. This test fills them with sample values and
asks PowerShell to parse the result, so a typo fails here and not in front of a
user.

    python scripts/check_launcher_ps.py
"""

import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
GUI_PS1 = ROOT / "launcher" / "src" / "gui.ps1"

SAMPLES = {
    "__VER__": "1.1.02",
    "__GAME__": r"E:\Gamefiles\MyAssets",
    "__VM__": r"C:\sample\vphone-ios27",
    "__ROOT__": r"C:\Pocket-iOS",
    "__STATE__": r"C:\sample\AppData\Local\Temp\pocket_ios_update_state.txt",
    "__PYOK__": "TRUE",
    "__PYVER__": "3.12.10",
    "__BANNER__": r"C:\sample\AppData\Local\Temp\pocket_ios_banner.gif",
    "__EXE__": r"C:\Pocket-iOS\Pocket-iOS.exe",
    "__IPA_COUNT__": "0",
    "__DROPPED__": "0",
    "__QUEUE__": r"C:\sample\AppData\Local\Temp\pocket_ios_queue.txt",
    "__QUEUE_COUNT__": "0",
    "__VPHONE_APP__": r"C:\Pocket-iOS\vphone-runtime\app",
    "__PY__": "python",
    "__BUILD__": "larp",
}


def main():
    body = GUI_PS1.read_text(encoding="utf-8")
    for key, value in SAMPLES.items():
        body = body.replace(key, value)

    unused = [token for token in set(__import__("re").findall(r"__[A-Z]+__", body))]
    if unused:
        print("FAIL: tokens were not filled:", ", ".join(sorted(unused)))
        sys.exit(1)

    tmp = Path(tempfile.gettempdir()) / "pocket_ios_gui_check.ps1"
    tmp.write_text(body, encoding="utf-8")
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
