"""Drag-and-drop & first-run preloader IPA installer for Pocket-iOS (headless iOS 27 VM).

- Automatically boots headless iOS 27 if not running, installs all IPAs, and
  gracefully shuts down to flush Disk.img (unless --keep-running is passed).
- Automatically fixes LC_CODE_SIGNATURE trailing-padding mismatches on a temp copy.
- Automatically applies the verified iOS 27 compatibility fixes:
    * BattleCats_Hacked_By_Buns.ipa: patches _ts_bg_thr SIGBUS crash in RecaptchaInterop
    * PvZ2_Hacked_By_Buns.ipa: bumps CFBundleShortVersionString to 99.9.9 to bypass forced update popup
"""
import argparse
import json
import os
import struct
import subprocess
import sys
import tempfile
import time
import zipfile

RECORD = ".pocket_ios_installed_ipas.txt"


def mark_installed(vm, ipa):
    """Add the IPA to the phone's installed list, so the launcher stops queuing it."""
    if not vm or not os.path.isfile(ipa):
        return
    key = "%s|%d" % (os.path.basename(ipa).lower(), os.path.getsize(ipa))
    try:
        record = os.path.join(vm, RECORD)
        text = ""
        if os.path.isfile(record):
            with open(record, "r", encoding="utf-8", errors="replace") as f:
                text = f.read()
        if key in [x.strip() for x in text.splitlines()]:
            return
        with open(record, "a", encoding="utf-8") as f:
            if text and not text.endswith("\n"):
                f.write("\n")
            f.write(key + "\n")
    except OSError:
        pass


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


def patch_bc_recap(data: bytes) -> bytes:
    if len(data) > 0x9E3C and struct.unpack_from("<I", data, 0x9E34)[0] == 0xD10303FF:
        buf = bytearray(data)
        # Patch _ts_bg_thr -> mov x0, #0; ret (fixes iOS 27 SIGBUS while keeping Buns menu)
        struct.pack_into("<II", buf, 0x9E34, 0xD2800000, 0xD65F03C0)
        return bytes(buf)
    return data


def prepare_ipa(src_path: str, dst_path: str, patch_bc: bool = False) -> int:
    total_fixed = 0
    with zipfile.ZipFile(src_path, "r") as zin, zipfile.ZipFile(
        dst_path, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=1
    ) as zout:
        for info in zin.infolist():
            data = zin.read(info.filename)
            if not info.is_dir() and len(data) >= 32:
                if patch_bc and info.filename.endswith("RecaptchaInterop.framework/RecaptchaInterop"):
                    data = patch_bc_recap(data)
                    total_fixed += 1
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
    return subprocess.run([sys.executable, vphoned, "health"], capture_output=True).returncode == 0


def boot_phone(vphone_ps1: str, vphoned: str, vm: str, minutes: int = 15) -> bool:
    """Start the headless iPhone and wait until it answers. A cold boot is slow."""
    print("Starting iOS 27 to install the app...", flush=True)
    env = os.environ.copy()
    env["REIMS_VGPU_SHM"] = "1"
    subprocess.Popen(
        ["powershell", "-NoProfile", "-WindowStyle", "Hidden", "-ExecutionPolicy", "Bypass",
         "-File", vphone_ps1, "-VM", vm, "-NoBar"],
        env=env,
    )
    waited = 0
    limit = minutes * 60
    while waited < limit:
        if vphoned_ok(vphoned):
            print("The phone is up. Starting the install...", flush=True)
            return True
        if waited % 30 == 0:
            print("Waiting for the phone to boot... %d s" % waited, flush=True)
        time.sleep(3)
        waited += 3
    print("The phone did not start in %d minutes. Close other iOS windows and try again." % minutes)
    return False


def vphoned_rpc(vphoned: str, method: str, params: dict) -> str:
    r = subprocess.run(
        [sys.executable, vphoned, "rpc", method, json.dumps(params)],
        capture_output=True,
        text=True,
    )
    return r.stdout + r.stderr


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--vphone-app", required=True)
    ap.add_argument("--vm", required=True)
    ap.add_argument("--keep-running", action="store_true")
    ap.add_argument("ipas", nargs="+")
    args = ap.parse_args()

    vphoned = os.path.join(args.vphone_app, "vphoned.py")
    vphone_ps1 = os.path.join(args.vphone_app, "vphone.ps1")
    vphone_cmd = os.path.join(args.vphone_app, "vphone.cmd")

    started_vm = False
    if not vphoned_ok(vphoned):
        started_vm = True
        if not boot_phone(vphone_ps1, vphoned, args.vm):
            sys.exit(1)
    else:
        print("The phone is already running.", flush=True)

    try:
        for ipa in args.ipas:
            if not os.path.isfile(ipa):
                print(f"Skipping missing file: {ipa}")
                continue
            base = os.path.basename(ipa)
            is_bc = "battlecats" in base.lower()
            is_pvz = "pvz2" in base.lower()
            print(f"\nInstalling {base}...", flush=True)

            target = ipa
            tmp = None
            if is_bc:
                tmp = os.path.join(tempfile.gettempdir(), "pocket_ios_patched_" + base)
                prepare_ipa(ipa, tmp, patch_bc=True)
                target = tmp

            r = subprocess.run([sys.executable, vphoned, "install", target], capture_output=True, text=True)
            out = (r.stdout + "\n" + r.stderr).strip()
            if r.returncode != 0 and ("existing signature does not end the slice" in out or "malformed Mach-O" in out):
                tmp = os.path.join(tempfile.gettempdir(), "pocket_ios_aligned_" + base)
                n = prepare_ipa(ipa, tmp, patch_bc=is_bc)
                print(f"Aligned {n} Mach-O slices -> reinstalling...", flush=True)
                r = subprocess.run([sys.executable, vphoned, "install", tmp], capture_output=True, text=True)
                out = (r.stdout + "\n" + r.stderr).strip()
            if tmp:
                try:
                    os.remove(tmp)
                except OSError:
                    pass

            if r.returncode == 0:
                print(f"OK: {base}", flush=True)
                mark_installed(args.vm, ipa)
                if is_pvz:
                    try:
                        info = json.loads(vphoned_rpc(vphoned, "apps.info", {"bundle_id": "com.buns.pvz2.hacked"}))
                        bp = info.get("bundle_path", "")
                        if bp:
                            vphoned_rpc(vphoned, "files.plist_set", {
                                "path": bp + "/Info.plist",
                                "key": "CFBundleShortVersionString",
                                "value": "99.9.9",
                            })
                            print("  Applied PvZ2 offline update-popup bypass (99.9.9)", flush=True)
                    except Exception:
                        pass
            else:
                print(f"FAILED ({base}): {out}", flush=True)
    finally:
        if started_vm and not args.keep_running:
            print("\nFlushing Disk.img and shutting down headless iOS 27...", flush=True)
            subprocess.run([vphone_cmd, "-VM", args.vm, "-Stop"])


if __name__ == "__main__":
    main()
