"""Silent background pre-warmer for Pocket-iOS (headless iOS 27 VM).

Runs in parallel while GTA VI loads: waits for vphoned to come up, syncs the
guest clock, unlocks the iOS 27 Lock Screen onto the Home Screen, and ensures
AssistiveTouch is enabled so Pocket-iOS is 100% live with zero black boot
screen the first time the player opens it in GTA VI.
"""
import argparse
import json
import subprocess
import sys
import time


def run_cli(vphoned: str, *args):
    return subprocess.run(
        [sys.executable, vphoned, *args],
        capture_output=True,
        text=True,
    )


def rpc(vphoned: str, method: str, params=None):
    return run_cli(vphoned, "rpc", method, json.dumps(params or {}))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--vphoned", required=True, help="Path to vphoned.py")
    args = ap.parse_args()
    vphoned = args.vphoned

    for _ in range(60):
        if run_cli(vphoned, "health").returncode == 0:
            break
        time.sleep(2)
    else:
        return

    run_cli(vphoned, "clock")
    rpc(vphoned, "settings.set", {
        "domain": "com.apple.Accessibility",
        "key": "AssistiveTouchEnabled",
        "value": True,
    })
    rpc(vphoned, "settings.set", {
        "domain": "com.apple.Accessibility",
        "key": "AssistiveTouchEnabledByiTunes",
        "value": True,
    })
    rpc(vphoned, "notify.post", {"name": "com.apple.accessibility.assistivetouch.status"})

    for _ in range(12):
        rpc(vphoned, "input.button", {"button": "wake"})
        if run_cli(vphoned, "unlock").returncode == 0:
            break
        time.sleep(2)


if __name__ == "__main__":
    main()
