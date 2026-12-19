#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"

APP=AzanCard.app
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS"

swiftc -O -target arm64-apple-macos14.0 -o "$APP/Contents/MacOS/AzanCard" AzanCard.swift

cat > "$APP/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key><string>com.adi.azan.card</string>
  <key>CFBundleName</key><string>Jadwal Sholat</string>
  <key>CFBundleExecutable</key><string>AzanCard</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>1.0</string>
  <key>LSUIElement</key><true/>
  <key>LSMinimumSystemVersion</key><string>14.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST

codesign -f -s - "$APP" >/dev/null 2>&1
"$APP/Contents/MacOS/AzanCard" --check
echo "built: $PWD/$APP"
echo "buka:  open $PWD/$APP"
