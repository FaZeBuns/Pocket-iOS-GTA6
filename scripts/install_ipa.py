"""Drag-and-drop IPA installer for Pocket-iOS (headless iOS 27 VM).

- Automatically boots headless iOS 27 if it is not already running, installs all
  dropped .ipa files, and gracefully shuts down to flush Disk.img (if it started
  the VM itself).
- Automatically fixes LC_CODE_SIGNATURE trailing-padding mismatches on a temp
  copy without touching the original .ipa file.
"""
import argparse
import os
import struct
import subprocess
import sys
import tempfile
import time
import zipfile


def fix_macho_slice(buf: bytearray, offset: int, size: int) -> bool:
    if size < 32:
        return False
    if struct.unpack_from("<I", buf, offset)[0] != 0xFEEDFACF:
        return False
    ncmds = struct.unpack_from("<I", buf, offset + 16)[0]
    pos = offset + 32
    changed = False
    for _ in range(ncmds):
        if pos + 8 > offset + size:
            break
        cmd, cmdsize = struct.unpack_from("<II", buf, pos)
        if cmdsize < 8 or pos + cmdsize > offset + size:
            break
        if cmd == 0x1D and cmdsize >= 16:  # LC_CODE_SIGNATURE
            dataoff, datasize = struct.unpack_from("<II", buf, pos + 8)
            end = dataoff + datasize
            if 0 < dataoff < size and end < size and (size - end) <= 64:
                struct.pack_into("<I", buf, pos + 12, size - dataoff)
                changed = True
        pos += cmdsize
    return changed


def fix_macho_bytes(data: bytes) -> tuple[bytes, int]:
    if len(data) < 32:
        return data, 0
    magic_le = struct.unpack_from("<I", data, 0)[0]
    magic_be = struct.unpack_from(">I", data, 0)[0]
    if magic_le == 0xFEEDFACF:
        buf = bytearray(data)
        return (bytes(buf), 1) if fix_macho_slice(buf, 0, len(buf)) else (data, 0)
    if magic_be == 0xCAFEBABE:
        nfat = struct.unpack_from(">I", data, 4)[0]
        if nfat > 16:
            return data, 0
        buf = bytearray(data)
        fixed = 0
        for i in range(nfat):
            off = 8 + i * 20
            if off + 20 > len(buf):
                break
            _, _, slice_off, slice_size, _ = struct.unpack_from(">IIIII", buf, off)
            if slice_off + slice_size <= len(buf) and fix_macho_slice(buf, slice_off, slice_size):
                fixed += 1
        return (bytes(buf), fixed) if fixed else (data, 0)
    return data, 0


def align_ipa(src_path: str, dst_path: str) -> int:
    total_fixed = 0
    with zipfile.ZipFile(src_path, "r") as zin, zipfile.ZipFile(
        dst_path, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=1
    ) as zout:
        for info in zin.infolist():
            data = zin.read(info.filename)
            if not info.is_dir() and len(data) >= 32:
                new_data, n = fix_macho_bytes(data)
                if n:
                    total_fixed += n
                    data = new_data
            zi = zipfile.ZipInfo(info.filename, date_time=info.date_time)
            zi.external_attr = info.external_attr
            zi.compress_type = info.compress_type
            zout.writestr(zi, data)
    return total_fixed


def vphoned_ok(vphoned: str) -> bool:
    return subprocess.run(
        [sys.executable, vphoned, "health"],
        capture_output=True,
    ).returncode == 0


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--vphone-app", required=True)
    ap.add_argument("--vm", required=True)
    ap.add_argument("ipas", nargs="+")
    args = ap.parse_args()

    vphoned = os.path.join(args.vphone_app, "vphoned.py")
    vphone_ps1 = os.path.join(args.vphone_app, "vphone.ps1")
    vphone_cmd = os.path.join(args.vphone_app, "vphone.cmd")

    started_vm = False
    if not vphoned_ok(vphoned):
        print("Booting headless iOS 27 VM to install IPA(s)...")
        env = os.environ.copy()
        env["REIMS_VGPU_SHM"] = "1"
        subprocess.Popen(
            ["powershell", "-NoProfile", "-WindowStyle", "Hidden", "-ExecutionPolicy", "Bypass",
             "-File", vphone_ps1, "-VM", args.vm, "-NoBar"],
            env=env,
        )
        started_vm = True
        for _ in range(45):
            if vphoned_ok(vphoned):
                break
            time.sleep(3)
        else:
            print("ERROR: iOS 27 VM did not respond to vphoned.")
            sys.exit(1)

    try:
        for ipa in args.ipas:
            if not os.path.isfile(ipa):
                print(f"Skipping missing file: {ipa}")
                continue
            print(f"\nInstalling {os.path.basename(ipa)}...")
            r = subprocess.run([sys.executable, vphoned, "install", ipa], capture_output=True, text=True)
            out = (r.stdout + "\n" + r.stderr).strip()
            if r.returncode == 0:
                print(f"OK: {out}")
                continue
            if "existing signature does not end the slice" in out or "malformed Mach-O" in out:
                tmp = os.path.join(tempfile.gettempdir(), "pocket_ios_aligned_" + os.path.basename(ipa))
                n = align_ipa(ipa, tmp)
                print(f"Aligned {n} Mach-O slices -> reinstalling...")
                r2 = subprocess.run([sys.executable, vphoned, "install", tmp], capture_output=True, text=True)
                try:
                    os.remove(tmp)
                except OSError:
                    pass
                print((r2.stdout + "\n" + r2.stderr).strip())
            else:
                print(f"FAILED: {out}")
    finally:
        if started_vm:
            print("\nFlushing Disk.img and shutting down headless iOS 27...")
            subprocess.run([vphone_cmd, "-VM", args.vm, "-Stop"])


if __name__ == "__main__":
    main()
