"""Build small PNG icons for the apps on the phone, from the .ipa files on the PC.

iOS stores its app icons as "crushed" PNG (a CgBI chunk with BGRA bytes). Windows
cannot open those, so this script decodes them and writes a normal PNG here:

    <root>\\cache\\icons\\<bundle_id>.png

The launcher's app list draws these next to each app name. Run it again after you
add or update an .ipa file; unchanged files are skipped.

    python app_icons.py --ipa "C:\\Pocket-iOS\\IPA" --out "C:\\Pocket-iOS\\cache\\icons"
"""
import argparse
import json
import os
import plistlib
import struct
import sys
import zipfile
import zlib

SIGNATURE = b"\x89PNG\r\n\x1a\n"


def png_decode(data):
    """Return (width, height, RGBA bytes) for a normal or iOS CgBI PNG."""
    if data[:8] != SIGNATURE:
        return None
    pos = 8
    width = height = color = 0
    cgbi = False
    idat = []
    palette = b""
    while pos + 8 <= len(data):
        length, ctype = struct.unpack_from(">I4s", data, pos)
        chunk = data[pos + 8:pos + 8 + length]
        pos += 12 + length
        if ctype == b"CgBI":
            cgbi = True
        elif ctype == b"IHDR":
            width, height, depth, color, _, _, interlace = struct.unpack_from(">IIBBBBB", chunk)
            if depth != 8 or interlace != 0 or color not in (2, 3, 6):
                return None
        elif ctype == b"PLTE":
            palette = chunk
        elif ctype == b"IDAT":
            idat.append(chunk)
        elif ctype == b"IEND":
            break
    if not width or not height or not idat:
        return None
    bpp = 4 if color == 6 else 3 if color == 2 else 1
    raw = b"".join(idat)
    try:
        raw = zlib.decompress(raw)
    except zlib.error:
        try:
            raw = zlib.decompress(raw, -15)
        except zlib.error:
            return None
    stride = width * bpp
    out = bytearray(stride * height)
    prev = bytearray(stride)
    p = 0
    for y in range(height):
        if p >= len(raw):
            return None
        f = raw[p]
        p += 1
        line = bytearray(raw[p:p + stride])
        p += stride
        if len(line) < stride:
            return None
        if f == 1:
            for i in range(bpp, stride):
                line[i] = (line[i] + line[i - bpp]) & 0xFF
        elif f == 2:
            for i in range(stride):
                line[i] = (line[i] + prev[i]) & 0xFF
        elif f == 3:
            for i in range(stride):
                left = line[i - bpp] if i >= bpp else 0
                line[i] = (line[i] + ((left + prev[i]) >> 1)) & 0xFF
        elif f == 4:
            for i in range(stride):
                left = line[i - bpp] if i >= bpp else 0
                up = prev[i]
                upleft = prev[i - bpp] if i >= bpp else 0
                est = left + up - upleft
                dl, du, dul = abs(est - left), abs(est - up), abs(est - upleft)
                pred = left if (dl <= du and dl <= dul) else (up if du <= dul else upleft)
                line[i] = (line[i] + pred) & 0xFF
        out[y * stride:(y + 1) * stride] = line
        prev = line
    if color == 3:
        if not palette:
            return None
        rgba = bytearray(width * height * 4)
        for i, index in enumerate(out):
            o = i * 4
            p3 = index * 3
            if p3 + 2 < len(palette):
                rgba[o:o + 3] = palette[p3:p3 + 3]
            rgba[o + 3] = 255
        out = rgba
    elif color == 2:
        rgba = bytearray(width * height * 4)
        for i in range(width * height):
            rgba[i * 4:i * 4 + 3] = out[i * 3:i * 3 + 3]
            rgba[i * 4 + 3] = 255
        out = rgba
    if cgbi:
        # CgBI stores BGRA with premultiplied alpha.
        for i in range(0, len(out), 4):
            a = out[i + 3]
            b, g, r = out[i], out[i + 1], out[i + 2]
            if 0 < a < 255:
                b = min(255, (b * 255) // a)
                g = min(255, (g * 255) // a)
                r = min(255, (r * 255) // a)
            out[i] = r
            out[i + 1] = g
            out[i + 2] = b
    return width, height, bytes(out)


def png_encode(width, height, rgba):
    def chunk(tag, body):
        return (struct.pack(">I", len(body)) + tag + body
                + struct.pack(">I", zlib.crc32(tag + body) & 0xFFFFFFFF))

    stride = width * 4
    raw = bytearray()
    for y in range(height):
        raw.append(0)
        raw += rgba[y * stride:(y + 1) * stride]
    ihdr = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    return SIGNATURE + chunk(b"IHDR", ihdr) + chunk(b"IDAT", zlib.compress(bytes(raw), 6)) + chunk(b"IEND", b"")


def best_icon(names):
    found = []
    for name in names:
        parts = name.split("/")
        if len(parts) != 3 or parts[0] != "Payload" or not parts[1].endswith(".app"):
            continue
        base = parts[2].lower()
        if base.endswith(".png") and base.startswith("appicon"):
            found.append(name)
    if not found:
        return None
    found.sort(key=lambda n: (0 if "60x60@2x" in n else 1 if "60x60" in n else 2, len(n)))
    return found[0]


def info_plist(names):
    for name in names:
        parts = name.split("/")
        if len(parts) == 3 and parts[0] == "Payload" and parts[1].endswith(".app") and parts[2] == "Info.plist":
            return name
    return None


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--ipa", required=True, help="folder with the .ipa files")
    ap.add_argument("--out", required=True, help="folder for the PNG icons")
    args = ap.parse_args()

    ipa_dir = args.ipa
    out_dir = args.out
    if not os.path.isdir(ipa_dir):
        print("No IPA folder:", ipa_dir)
        return 1
    os.makedirs(out_dir, exist_ok=True)

    cache_path = os.path.join(out_dir, "icons.json")
    cache = {}
    try:
        with open(cache_path, "r", encoding="utf-8") as f:
            cache = json.load(f)
    except (OSError, ValueError):
        cache = {}

    made = skipped = failed = 0
    seen = {}
    for entry in sorted(os.listdir(ipa_dir)):
        if not entry.lower().endswith(".ipa"):
            continue
        path = os.path.join(ipa_dir, entry)
        try:
            stat = os.stat(path)
        except OSError:
            continue
        stamp = {"size": stat.st_size, "mtime": int(stat.st_mtime)}
        old = cache.get(entry) or {}
        if (old.get("size") == stamp["size"] and old.get("mtime") == stamp["mtime"]
                and old.get("bundle") and os.path.isfile(os.path.join(out_dir, old["bundle"] + ".png"))):
            # Same file as last time: keep what we already made.
            seen.setdefault(old["bundle"], entry)
            skipped += 1
            continue
        try:
            with zipfile.ZipFile(path) as z:
                names = z.namelist()
                info = info_plist(names)
                icon = best_icon(names)
                if not info or not icon:
                    failed += 1
                    continue
                bundle = plistlib.loads(z.read(info)).get("CFBundleIdentifier", "")
                if not bundle or bundle in seen:
                    failed += 1
                    continue
                decoded = png_decode(z.read(icon))
                if not decoded:
                    failed += 1
                    continue
                width, height, rgba = decoded
                with open(os.path.join(out_dir, bundle + ".png"), "wb") as f:
                    f.write(png_encode(width, height, rgba))
        except (OSError, ValueError, zipfile.BadZipFile, plistlib.InvalidFileException) as e:
            print("skip %s: %s" % (entry, e))
            failed += 1
            continue
        cache[entry] = dict(stamp, bundle=bundle)
        seen[bundle] = entry
        made += 1

    with open(cache_path, "w", encoding="utf-8") as f:
        json.dump(cache, f)
    print("icons: %d made, %d already done, %d skipped" % (made, skipped, failed))
    return 0


if __name__ == "__main__":
    sys.exit(main())
