#!/usr/bin/env bash
# Build SubQ Flight and package it as a double-clickable macOS .app bundle.
set -euo pipefail
cd "$(dirname "$0")/.."

cargo build --release

APP="dist/SubQ Flight.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp target/release/flight-sim "$APP/Contents/MacOS/subq-flight"

cat > "$APP/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key>
    <string>SubQ Flight</string>
    <key>CFBundleDisplayName</key>
    <string>SubQ Flight</string>
    <key>CFBundleIdentifier</key>
    <string>dev.subq.flight</string>
    <key>CFBundleVersion</key>
    <string>0.1.0</string>
    <key>CFBundleShortVersionString</key>
    <string>0.1.0</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleExecutable</key>
    <string>subq-flight</string>
    <key>LSMinimumSystemVersion</key>
    <string>11.0</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSPrincipalClass</key>
    <string>NSApplication</string>
</dict>
</plist>
PLIST

# Ad-hoc signature so the bundle runs cleanly on Apple Silicon.
codesign --force --deep --sign - "$APP" 2>/dev/null || true

echo "Built: $APP"
echo "Open with: open \"$APP\"   (or double-click it in Finder)"
