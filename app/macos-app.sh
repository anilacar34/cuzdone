#!/usr/bin/env bash
# Wraps a built binary into Cuzdone.app: macos-app.sh BINARY OUTPUT_FOLDER (macOS only)
set -eu
cd "$(dirname "$0")"
A=$2/Cuzdone.app; I=$(mktemp -d)/cuzdone.iconset
rm -rf "$A"; mkdir -p "$A/Contents/MacOS" "$A/Contents/Resources" "$I"
cp "$1" "$A/Contents/MacOS/cuzdone"
for s in 16 32 128 256 512; do
  sips -z $s $s cuzdone.png --out "$I/icon_${s}x$s.png" >/dev/null
  sips -z $((s * 2)) $((s * 2)) cuzdone.png --out "$I/icon_${s}x$s@2x.png" >/dev/null
done
iconutil -c icns "$I" -o "$A/Contents/Resources/cuzdone.icns"
V=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
cat > "$A/Contents/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>Cuzdone</string>
  <key>CFBundleIdentifier</key><string>org.onlinecs.cuzdone</string>
  <key>CFBundleExecutable</key><string>cuzdone</string>
  <key>CFBundleIconFile</key><string>cuzdone</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$V</string>
  <key>CFBundleVersion</key><string>$V</string>
  <key>CFBundleLocalizations</key><array><string>en</string><string>tr</string></array>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
P
codesign --force --sign - "$A"   # ad-hoc signature, Apple silicon does not start unsigned programs
