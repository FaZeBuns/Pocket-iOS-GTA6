"""Privacy and asset check for the Pocket-iOS repository.

Run this before you commit or publish a release:

    python scripts/check_privacy.py

It looks at every file Git tracks and reports:
  * absolute Windows paths with a user name (C:\\Users\\someone)
  * e-mail addresses other than the project owner
  * API tokens, keys and passwords
  * tracked binaries or data that must never be published
    (.ipa, .img, .ipsw, .rpf, .exe, .dll, .dmp, .log, save files, Disk.img)
  * tracked files larger than 2 MB

Exit code 0 = clean, 1 = findings.
"""

import os
import re
import subprocess
import sys

MAX_BYTES = 2_000_000

TEXT_EXT = {
    ".rs", ".py", ".md", ".txt", ".toml", ".json", ".yml", ".yaml", ".bat", ".cmd",
    ".ps1", ".html", ".css", ".js", ".svg", ".gitignore", ".gitattributes", ".ini",
}

BANNED_EXT = {
    ".ipa", ".img", ".ipsw", ".rpf", ".exe", ".dll", ".pdb", ".dmp", ".bin",
    ".qcow2", ".dmg", ".iso", ".log", ".sav", ".plist", ".p12", ".pfx", ".key",
}

PATTERNS = [
    ("windows user path", re.compile(r"(?:[A-Za-z]:[/\\]{1,2}Users[/\\]{1,2}|/c/Users/)[A-Za-z0-9._-]+", re.I)),
    ("email address", re.compile(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}")),
    ("github token", re.compile(r"\bgh[pousr]_[A-Za-z0-9]{20,}")),
    ("openai/other secret key", re.compile(r"\bsk-[A-Za-z0-9]{20,}")),
    ("aws access key", re.compile(r"\bAKIA[0-9A-Z]{16}\b")),
    ("private key block", re.compile(r"-----BEGIN [A-Z ]*PRIVATE KEY-----")),
    ("bearer/basic header", re.compile(r"Authorization\s*[:=]\s*['\"]?(Bearer|Basic)\s", re.I)),
    ("password assignment", re.compile(r"(?i)\b(password|passwd|secret|api[_-]?key|token)\s*[:=]\s*['\"][^'\"]{6,}")),
]

ALLOWED_EMAILS = {"fazebunss@gmail.com", "noreply@codebuff.com", "noreply@github.com"}
ALLOWED_PATH_NAMES = {"Public", "Default", "All Users", "user", "you", "yourname", "someone", "me", "name", "sample"}


def tracked_files():
    # Tracked files plus new files that are not ignored, so a check before
    # `git add` still sees the files this change adds.
    out = subprocess.run(
        ["git", "ls-files", "--cached", "--others", "--exclude-standard"],
        capture_output=True,
        text=True,
    )
    if out.returncode != 0:
        print("Not a git repository.")
        sys.exit(1)
    return sorted({line.strip() for line in out.stdout.splitlines() if line.strip()})


def main():
    findings = []
    for rel in tracked_files():
        if not os.path.isfile(rel):
            continue
        ext = os.path.splitext(rel)[1].lower()
        size = os.path.getsize(rel)
        if ext in BANNED_EXT:
            findings.append(f"[asset]  {rel}  (do not publish .{ext.lstrip('.')} files)")
            continue
        if size > MAX_BYTES:
            findings.append(f"[size]   {rel}  ({size / 1_000_000:.1f} MB, over 2 MB)")
        if ext not in TEXT_EXT and os.path.basename(rel) not in TEXT_EXT:
            continue
        try:
            with open(rel, "r", encoding="utf-8", errors="replace") as fh:
                lines = fh.read().splitlines()
        except OSError:
            continue
        for number, line in enumerate(lines, 1):
            for label, pattern in PATTERNS:
                for match in pattern.finditer(line):
                    text = match.group(0)
                    if label == "email address" and text.lower() in ALLOWED_EMAILS:
                        continue
                    if label == "windows user path":
                        name = re.split(r"[/\\]", text)[-1]
                        if name in ALLOWED_PATH_NAMES:
                            continue
                    findings.append(f"[{label}]  {rel}:{number}  {text}")

    if findings:
        print(f"{len(findings)} finding(s):\n")
        for item in findings:
            print("  " + item)
        print("\nFix these before you commit or publish.")
        sys.exit(1)
    print("Clean: no personal paths, secrets or forbidden assets in tracked files.")


if __name__ == "__main__":
    main()
