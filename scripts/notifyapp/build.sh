#!/bin/sh
# Build Notify.ipa on the jailbroken iPhone. Run it from the folder with main.m.
# Needs the iOS SDK that Theos installs, and ldid.
set -e
cd "$(dirname "$0")"

SDK=$(ls -d /var/mobile/theos/sdks/iPhoneOS*.sdk 2>/dev/null | tail -1)
if [ -z "$SDK" ]; then
  SDK=$(ls -d /opt/theos/sdks/iPhoneOS*.sdk /var/jb/opt/theos/sdks/iPhoneOS*.sdk 2>/dev/null | tail -1)
fi
if [ -z "$SDK" ]; then
  echo "No iPhoneOS SDK found. Set the Theos SDK folder." >&2
  exit 1
fi
echo "sdk: $SDK"

rm -rf Payload Notify.ipa
mkdir -p Payload/Notify.app
clang -arch arm64 -isysroot "$SDK" -miphoneos-version-min=15.0 -fobjc-arc \
  -framework UIKit -framework UserNotifications \
  main.m -o Payload/Notify.app/Notify
cp Info.plist.tmpl Payload/Notify.app/Info.plist
ldid -S Payload/Notify.app/Notify
command -v zip >/dev/null 2>&1 && zip -qr Notify.ipa Payload || \
  python3 -c "import shutil; shutil.make_archive('Notify','zip','.','Payload')"
[ -f Notify.ipa ] || mv Notify.zip Notify.ipa
ls -l Notify.ipa
