"""Read the notifications that iOS 27 delivered on the phone (Pocket-iOS).

iOS keeps one folder per app section under:

    /var/mobile/Library/UserNotifications/<section>/DeliveredNotifications.plist

The plist is an NSKeyedArchiver blob. This script reads it over vphoned and turns
it into text:

    python ios_notifications.py --vphone-app "<...>\\vphone-runtime\\app" --list
    python ios_notifications.py --vphone-app ... --watch --out notify.txt

`--watch` writes one line per new notification, in the form the game reads:

    com.discord.Discord|Ada: are you on

The game shows that as an in-game popup while the phone is away.
"""
import argparse
import base64
import json
import re
import socket
import struct
import os
import sys
import time

SECTION_DIR = "/var/mobile/Library/UserNotifications"
PLIST = "DeliveredNotifications.plist"

# One call inside the phone reads every section mtime. The fallback path needs
# 133 RPC calls and took 4 seconds, so a banner could be gone before the
# watcher knew it had arrived.
SCAN_JS = """
var fm = ObjC.classes.NSFileManager.defaultManager();
var d = "%s";
var subs = fm.contentsOfDirectoryAtPath_error_(d, null);
var out = {};
for (var i = 0; i < subs.count(); i++) {
  var s = subs.objectAtIndex_(i).toString();
  var a = fm.attributesOfItemAtPath_error_(d + "/" + s + "/%s", null);
  var t = a ? a.objectForKey_("NSFileModificationDate") : null;
  out[s] = t ? (t.getTime ? t.getTime() / 1000 : (t.timeIntervalSince1970 ? t.timeIntervalSince1970() : 0)) : 0;
}
JSON.stringify(out);
""" % (SECTION_DIR, PLIST)
UGLY = ("NSKeyedArchiver", "NSDictionary", "NSObject", "NSMutable", "UNNotification",
        "NSString", "$null", "BBSectionInfo", "SBSection", "NSNumber")


class Phone:
    def __init__(self, vphone_app):
        sys.path.insert(0, vphone_app)
        import vphoned  # the runtime's client: one module, many RPC calls
        self.vphoned = vphoned

    def rpc(self, method, params, timeout=15):
        try:
            return self.vphoned.rpc(method, params, timeout)
        except Exception:
            return None

    def scan(self):
        """{section: plist mtime} in one call, or None if the call fails."""
        res = self.rpc("script.eval", {"source": SCAN_JS}, timeout=20)
        text = res.get("result") if isinstance(res, dict) else None
        if not text:
            return None
        try:
            data = json.loads(text)
        except ValueError:
            return None
        if not isinstance(data, dict) or not data:
            return None
        return {name: float(mtime or 0.0) for name, mtime in data.items()}

    def sections(self):
        """{section: plist mtime} for every app section on the phone."""
        data = self.rpc("files.list", {"path": SECTION_DIR})
        found = {}
        if not isinstance(data, dict):
            return found
        for entry in data.get("entries") or []:
            if not entry.get("is_directory"):
                continue
            name = entry.get("name", "")
            found[name] = 0
        return found

    def plist_mtime(self, section):
        data = self.rpc("files.list", {"path": SECTION_DIR + "/" + section})
        if not isinstance(data, dict):
            return None
        for entry in data.get("entries") or []:
            if entry.get("name") == PLIST:
                return entry.get("mtime", 0)
        return None

    def texts(self, section):
        data = self.rpc("files.plist", {"path": SECTION_DIR + "/" + section + "/" + PLIST})
        if not isinstance(data, dict):
            return []
        return text_of(data.get("plist"))


UID = re.compile(r"value = (\d+)")
TEXT_KEYS = ("AppNotificationTitle", "title", "subtitle", "AppNotificationMessage", "body")


def resolve(objects, item):
    """Follow one NSKeyedArchiver object reference."""
    if isinstance(item, str):
        match = UID.search(item)
        if match:
            index = int(match.group(1))
            if 0 <= index < len(objects):
                return resolve(objects, objects[index])
        return item
    if isinstance(item, list):
        return [resolve(objects, each) for each in item]
    if isinstance(item, dict):
        if "NS.string" in item:
            return item["NS.string"]
        if "NS.keys" in item and "NS.objects" in item:
            keys = [resolve(objects, each) for each in item["NS.keys"]]
            values = [resolve(objects, each) for each in item["NS.objects"]]
            return dict(zip(keys, values))
        if "NS.objects" in item:
            return [resolve(objects, each) for each in item["NS.objects"]]
    return item


def find_text(node, out):
    """Collect the title, then the message, from the decoded record."""
    if isinstance(node, dict):
        for key in TEXT_KEYS:
            value = node.get(key)
            if isinstance(value, str) and value.strip() and value.strip() not in out:
                out.append(value.strip())
        for key, value in node.items():
            if key not in TEXT_KEYS:
                find_text(value, out)
    elif isinstance(node, list):
        for each in node:
            find_text(each, out)
    return out


def text_of(plist):
    """Pull the human text out of an NSKeyedArchiver plist."""
    if not isinstance(plist, dict):
        return []
    objects = plist.get("$objects") or []
    top = plist.get("$top") or {}
    for value in top.values() if isinstance(top, dict) else []:
        found = find_text(resolve(objects, value), [])
        if found:
            return found
    # Older records are plain strings in $objects.
    out = []
    for item in objects:
        if not isinstance(item, str):
            continue
        line = item.strip()
        if len(line) < 2 or len(line) > 300:
            continue
        if line.startswith("$") or any(bad in line for bad in UGLY):
            continue
        if UID.search(line) or re.search(r"[a-z][A-Z]", line) or "_" in line:
            continue
        if line.count("-") == 4 and len(line) == 36:  # a UUID
            continue
        if line not in out:
            out.append(line)
    return out


def app_label(lines):
    """Use the bundle id in the record as the app name, else the first text."""
    for line in lines:
        if line.count(".") >= 2 and " " not in line and len(line) < 80:
            return line
    return lines[0][:40] if lines else "iOS"


def is_dark(shot):
    """True when the picture is black, which means the screen was asleep."""
    try:
        from PIL import Image
        import io
        data = shot.get("data") if isinstance(shot, dict) else None
        if not data:
            return True
        image = Image.open(io.BytesIO(base64.b64decode(data))).convert("L")
        image.thumbnail((64, 64))
        pixels = list(image.getdata())
        return sum(pixels) / max(1, len(pixels)) < 12
    except Exception:
        return False


# A banner hangs below the status bar and across almost the full width.
# iOS cuts it to two lines of text, so one band holds every banner.
BANNER_TOP = 0.048
BANNER_BOTTOM = 0.152
BANNER_SIDE = 0.015


def crop_picture(jpg_path, raw_path):
    """Write the banner from the screenshot as a raw RGBA file for the game.

    The file starts with the width and height, then the pixels.
    """
    try:
        from PIL import Image
        image = Image.open(jpg_path).convert("RGB")
        w, h = image.size
        side = int(w * BANNER_SIDE)
        box = (side, int(h * BANNER_TOP), w - side, int(h * BANNER_BOTTOM))
        picture = image.crop(box).convert("RGBA")
        with open(raw_path, "wb") as f:
            f.write(struct.pack("<II", picture.size[0], picture.size[1]))
            f.write(picture.tobytes())
        return True
    except Exception:
        return False


def capture(phone, folder):
    """Screenshot the phone now, so the popup can show the real notification.

    Writes the full picture (for people to look at) and the banner as raw RGBA
    for the game.
    """
    try:
        # Take the picture at once. A banner is on screen for about five
        # seconds, and the watcher has already spent up to one poll interval
        # plus one scan before it knows the record is new.
        shot = phone.rpc("screen.screenshot", {}, timeout=20)
        # A sleeping screen gives a black picture: wake it and look again.
        if is_dark(shot):
            phone.rpc("input.button", {"name": "wake"})
            phone.rpc("screen.unlock", {})
            time.sleep(0.6)
            shot = phone.rpc("screen.screenshot", {}, timeout=20)
        # The banner slides in. One more look after 0.45 s shows it settled,
        # with no time to spare before iOS takes it away.
        time.sleep(0.45)
        later = phone.rpc("screen.screenshot", {}, timeout=20)
        if is_dark(shot) and not is_dark(later):
            shot = later
        elif isinstance(later, dict) and later.get("data") and not is_dark(later):
            shot = later
        data = shot.get("data") if isinstance(shot, dict) else None
        if not data:
            return ""
        stamp = int(time.time() * 1000)
        path = os.path.join(folder, "%d.jpg" % stamp)
        with open(path, "wb") as f:
            f.write(base64.b64decode(data))
        raw = os.path.join(folder, "%d.rgba" % stamp)
        return raw if crop_picture(path, raw) else path
    except Exception:
        return ""


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--vphone-app", required=True)
    ap.add_argument("--list", action="store_true", help="print what is on the phone now")
    ap.add_argument("--watch", action="store_true", help="write new notifications for the game")
    ap.add_argument("--out", default="", help="file for --watch (append)")
    ap.add_argument("--seconds", type=float, default=1.0, help="poll interval for --watch")
    ap.add_argument("--shots", default="", help="folder for a screenshot of each new notification")
    ap.add_argument("--probe", default="", help="dump the raw plist of one section")
    args = ap.parse_args()

    phone = Phone(args.vphone_app)

    if args.probe:
        data = phone.rpc("files.plist", {"path": SECTION_DIR + "/" + args.probe + "/" + PLIST})
        print(json.dumps(data, indent=1)[:4000])
        return 0

    if args.list:
        sections = phone.sections()
        found = 0
        for section in sections:
            mtime = phone.plist_mtime(section)
            if mtime is None:
                continue
            lines = phone.texts(section)
            if not lines:
                continue
            found += 1
            print(section)
            for line in lines:
                print("   ", line)
        if not found:
            print("No delivered notifications on the phone (%d sections are empty)." % len(sections))
        return 0

    if args.watch:
        # One watcher only: two of them write every notification twice.
        try:
            lock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
            lock.bind(("127.0.0.1", 51478))
            lock.listen(1)
        except OSError:
            print("Another watcher is running. Stop it first.", flush=True)
            return 1
        if args.shots:
            os.makedirs(args.shots, exist_ok=True)
        known = phone.scan()
        if known is None:
            known = {}
            for section in phone.sections():
                known[section] = phone.plist_mtime(section)
        out_path = args.out
        if not out_path:
            local = os.environ.get("LOCALAPPDATA", "")
            if local:
                out_path = os.path.join(local, "VIctory", "ios_notifications.txt")
                os.makedirs(os.path.dirname(out_path), exist_ok=True)
        print("Watching %d app sections. Ctrl+C to stop." % len(known), flush=True)
        out = open(out_path, "a", encoding="utf-8") if out_path else None
        # iOS rewrites a record as it is read, so one notification can change the
        # file two or three times. The same words in 20 s are the same popup.
        recent = {}
        while True:
            time.sleep(max(1.0, args.seconds))
            # Keep the phone unlocked, so a notification shows as a top banner.
            phone.rpc("screen.unlock", {})
            current = phone.scan()
            if current is None:
                current = {}
                for name in phone.sections():
                    current[name] = phone.plist_mtime(name)
            for section, mtime in current.items():
                if mtime is None or known.get(section) == mtime:
                    continue
                is_new = section not in known
                known[section] = mtime
                lines = phone.texts(section)
                if not lines:
                    continue
                # A section seen for the first time can hold an old record that
                # sat there before the game started. Deliver only a fresh one.
                if is_new and mtime and time.time() - mtime > 20:
                    continue
                label = app_label(lines).replace("|", "/")
                body = [line for line in lines[:4] if line != label]
                line = label + "|" + " ".join(body).replace("|", "/")
                now = time.time()
                if now - recent.get(line, 0.0) < 20.0:
                    continue
                recent[line] = now
                if len(recent) > 64:
                    recent = {k: v for k, v in recent.items() if now - v < 20.0}
                record = {"time": int(now), "section": section, "lines": lines}
                print(json.dumps(record), flush=True)
                # Take the picture at once: a banner is only on screen for a moment.
                shot = capture(phone, args.shots) if args.shots else ""
                if out:
                    if shot:
                        line += "|" + shot
                    out.write(line + "\n")
                    out.flush()

    ap.print_help()
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except KeyboardInterrupt:
        sys.exit(0)
