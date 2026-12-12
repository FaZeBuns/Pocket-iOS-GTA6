"""Build the release zip from the Pocket-iOS folder.

The zip must not carry saves, caches, IPAs, logs or the update copies of the
launcher. Run it from anywhere:

    python scripts/make_release_zip.py "C:\\Users\\you\\Desktop\\Pocket-iOS"

The output is <folder>.exe.zip next to the folder, with a Pocket-iOS/ top
folder, as the Runtime button in the launcher expects.
"""

import os
import sys
import zipfile

SKIP_TOP_FILES = {
    "pocket-ios.config.ini",
    "pocket-ios.log",
    "pocket-ios.old.exe",
    "controls.ini",
}
SKIP_TOP_DIRS = {"cache", "data", "__pycache__"}


def keep(name, depth):
    low = name.lower()
    if depth == 0 and low in SKIP_TOP_FILES:
        return False
    if low.endswith(".ipa") or low.endswith(".log"):
        return False
    if low.endswith(".old.exe"):
        return False
    # larp-1.1.07.exe and similar old builds next to the live one.
    if low.startswith("larp-") and low.endswith(".exe"):
        return False
    return True


def main():
    root = sys.argv[1] if len(sys.argv) > 1 else "Pocket-iOS"
    root = os.path.abspath(root)
    if not os.path.isdir(root):
        print("Folder not found:", root)
        return 1
    out = root.rstrip("\\/") + ".exe.zip"
    if os.path.exists(out):
        os.remove(out)
    count = 0
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED, compresslevel=6) as z:
        for folder, dirs, files in os.walk(root):
            rel = os.path.relpath(folder, root)
            rel = "" if rel == "." else rel
            depth = 0 if not rel else rel.count(os.sep) + 1
            dirs[:] = sorted(d for d in dirs if d != "__pycache__")
            if depth == 0:
                dirs[:] = [d for d in dirs if d not in SKIP_TOP_DIRS]
            for name in sorted(files):
                if not keep(name, depth):
                    continue
                full = os.path.join(folder, name)
                inside = os.path.join(rel, name) if rel else name
                z.write(full, "Pocket-iOS/" + inside.replace("\\", "/"))
                count += 1
    print("entries", count)
    print("zip MB", round(os.path.getsize(out) / 1048576, 1))
    print("out", out)
    return 0


if __name__ == "__main__":
    sys.exit(main())
