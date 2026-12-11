"""Turn a square PNG into the Pocket-iOS icon files.

Use this after you make a logo in Gemini (or any image editor):

    python tools/import_icon.py my-icon.png

It writes:
    assets/branding/icon.png       1024x1024 source
    assets/branding/pocket-256.png 256x256 preview
    launcher/assets/pocket.ico     Windows icon, 16 to 256 px

Then rebuild the launcher:  cd launcher && cargo build --release
"""

import sys
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
BRAND = ROOT / "assets" / "branding"
LAUNCHER = ROOT / "launcher" / "assets"
SIZES = [(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)]


def main():
    if len(sys.argv) != 2:
        print(__doc__)
        sys.exit(1)
    source = Path(sys.argv[1])
    if not source.is_file():
        print(f"no file: {source}")
        sys.exit(1)

    img = Image.open(source).convert("RGBA")
    if img.width != img.height:
        side = min(img.size)
        left = (img.width - side) // 2
        top = (img.height - side) // 2
        img = img.crop((left, top, left + side, top + side))
        print(f"cropped to square {side}x{side}")

    img = img.resize((1024, 1024), Image.LANCZOS)
    BRAND.mkdir(parents=True, exist_ok=True)
    LAUNCHER.mkdir(parents=True, exist_ok=True)
    img.save(BRAND / "icon.png")
    img.resize((256, 256), Image.LANCZOS).save(BRAND / "pocket-256.png")
    img.save(LAUNCHER / "pocket.ico", sizes=SIZES)
    print("wrote", BRAND / "icon.png")
    print("wrote", LAUNCHER / "pocket.ico")
    print("rebuild: cd launcher && cargo build --release")


if __name__ == "__main__":
    main()
