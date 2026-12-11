"""Remove installed .ipa apps from Pocket-iOS (headless iOS 27 VM).

    python uninstall_ipa.py --vphone-app "C:\\Pocket-iOS\\vphone-runtime\\app" --list
    python uninstall_ipa.py --vphone-app ... com.mojang.minecraftpe
    python uninstall_ipa.py --vphone-app ... --name minecraft --yes

Start the app list with no app argument and the script asks which app to
remove. The app and its data (worlds, saves, logins) are deleted from Disk.img.

After a removal, the app no longer counts as installed, so the launcher can
install it again from the IPA folder on the next PLAY.
"""
import argparse
import atexit
import json
import os
import subprocess
import sys
import time

RECORD = ".pocket_ios_installed_ipas.txt"


def vphoned_ok(vphoned):
    return subprocess.run([sys.executable, vphoned, "health"], capture_output=True).returncode == 0


def boot_phone(vphone_ps1, vphoned, vm, minutes=15):
    """Start the headless iPhone and wait until it answers. A cold boot is slow."""
    print("Starting iOS 27 so the app list can load...", flush=True)
    env = os.environ.copy()
    env["REIMS_VGPU_SHM"] = "1"
    subprocess.Popen(
        ["powershell", "-NoProfile", "-WindowStyle", "Hidden", "-ExecutionPolicy", "Bypass",
         "-File", vphone_ps1, "-VM", vm, "-NoBar"],
        env=env,
    )
    waited = 0
    while waited < minutes * 60:
        if vphoned_ok(vphoned):
            print("The phone is up. Reading the app list...", flush=True)
            return True
        if waited % 30 == 0:
            print("Waiting for the phone to boot... %d s" % waited, flush=True)
        time.sleep(3)
        waited += 3
    print("The phone did not start in %d minutes. Close other iOS windows and try again." % minutes)
    return False


def stop_phone(vphone_cmd, vm):
    print("Saving Disk.img and stopping iOS 27...", flush=True)
    subprocess.run([vphone_cmd, "-VM", vm, "-Stop"])


def call(vphoned, method, params):
    r = subprocess.run(
        [sys.executable, vphoned, "rpc", method, json.dumps(params)],
        capture_output=True,
        text=True,
    )
    try:
        return json.loads(r.stdout), None
    except ValueError:
        return None, (r.stdout + r.stderr).strip() or "no answer from vphoned"


def user_apps(vphoned):
    apps = []
    cursor = ""
    for _ in range(25):
        params = {"cursor": cursor} if cursor else {}
        data, err = call(vphoned, "apps.list", params)
        if data is None:
            print("ERROR: could not read the app list:", err)
            sys.exit(1)
        for app in data.get("apps", []):
            # vphoned says "system" or "user"; skip the Apple system apps.
            if (app.get("type") or "user").lower() != "system":
                apps.append(app)
        cursor = data.get("next_cursor") or ""
        if not cursor:
            break
    apps.sort(key=lambda a: (a.get("name") or "").lower())
    return apps


def print_apps(apps):
    print()
    for i, app in enumerate(apps, 1):
        print("  %3d. %-32s %-28s %s" % (i, app.get("name", "?"), app.get("bundle_id", "?"), app.get("version", "")))
    print()


def forget_ipa_record(vm, name):
    """Drop the IPA from the installed list, so PLAY can install it again."""
    if not vm or not name:
        return
    path = os.path.join(vm, RECORD)
    if not os.path.isfile(path):
        return
    with open(path, "r", encoding="utf-8", errors="replace") as f:
        lines = f.read().splitlines()
    keep = [l for l in lines if name.lower() not in l.lower()]
    if len(keep) != len(lines):
        with open(path, "w", encoding="utf-8") as f:
            f.write("\n".join(keep) + "\n")
        print("  Removed %s from the installed list, so the launcher can install it again." % name)


def match_apps(apps, wanted):
    wanted = wanted.lower()
    return [a for a in apps if wanted in (a.get("bundle_id") or "").lower() or wanted in (a.get("name") or "").lower()]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--vphone-app", required=True)
    ap.add_argument("--vm", default="")
    ap.add_argument("--list", action="store_true", help="show installed apps and exit")
    ap.add_argument("--json", action="store_true", help="with --list: print JSON for the launcher")
    ap.add_argument("--name", default="", help="match the app name or bundle id")
    ap.add_argument("--forget", default="", help="also drop this text from .pocket_ios_installed_ipas.txt")
    ap.add_argument("--yes", action="store_true", help="do not ask first")
    ap.add_argument("--keep-running", action="store_true", help="leave iOS 27 running")
    ap.add_argument("bundles", nargs="*")
    args = ap.parse_args()

    vphoned = os.path.join(args.vphone_app, "vphoned.py")
    vphone_ps1 = os.path.join(args.vphone_app, "vphone.ps1")
    vphone_cmd = os.path.join(args.vphone_app, "vphone.cmd")
    if not os.path.isfile(vphoned):
        print("ERROR: vphoned.py not found in", args.vphone_app)
        sys.exit(1)
    started_vm = False
    if not vphoned_ok(vphoned):
        if not args.vm:
            print("ERROR: iOS 27 is not running. Start Pocket-iOS first, or pass --vm with the phone folder.")
            sys.exit(1)
        started_vm = True
        if not boot_phone(vphone_ps1, vphoned, args.vm):
            sys.exit(1)
        if not args.keep_running:
            atexit.register(stop_phone, vphone_cmd, args.vm)

    apps = user_apps(vphoned)
    if args.list:
        if args.json:
            print(json.dumps({
                "started_phone": started_vm,
                "apps": [
                    {"name": a.get("name", ""), "bundle_id": a.get("bundle_id", ""),
                     "version": a.get("version", "")}
                    for a in apps
                ],
            }))
        else:
            print_apps(apps)
        return

    targets = []
    if args.bundles:
        for bundle in args.bundles:
            found = match_apps(apps, bundle)
            if not found:
                print("Not installed:", bundle)
            targets.extend(found)
    elif args.name:
        targets = match_apps(apps, args.name)
        if not targets:
            print("No app matches", args.name)
            sys.exit(1)
    else:
        print_apps(apps)
        try:
            answer = input("Number or bundle id to remove (blank = quit): ").strip()
        except EOFError:
            return
        if not answer:
            return
        if answer.isdigit() and 1 <= int(answer) <= len(apps):
            targets = [apps[int(answer) - 1]]
        else:
            targets = match_apps(apps, answer)
        if not targets:
            print("No app matches", answer)
            sys.exit(1)

    seen = set()
    targets = [a for a in targets if not (a.get("bundle_id") in seen or seen.add(a.get("bundle_id")))]

    for app in targets:
        name = app.get("name", app.get("bundle_id"))
        print("  Remove %s (%s)? Its data, worlds and saves go too." % (name, app.get("bundle_id")))
        if not args.yes:
            try:
                if input("  Type y to remove: ").strip().lower() != "y":
                    print("  Skipped.")
                    continue
            except EOFError:
                print("  Skipped.")
                continue
        data, err = call(vphoned, "apps.uninstall", {"bundle_id": app.get("bundle_id"), "force": True})
        if data is None and "force" in (err or "") and "confirm" in (err or "").lower():
            data, err = call(vphoned, "apps.uninstall", {"bundle_id": app.get("bundle_id"), "force": True, "confirm": True})
        if err and data is None:
            print("  FAILED:", err)
            continue
        print("  Removed", name)
        forget_ipa_record(args.vm, app.get("name", "") if not args.forget else args.forget)
    print()


if __name__ == "__main__":
    main()
