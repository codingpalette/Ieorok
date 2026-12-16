#!/bin/sh
set -eu
cd "$(dirname "$0")"
cargo build --release --locked
bundle="이어록.app/Contents"
mkdir -p "$bundle/MacOS" "$bundle/Resources"
cp target/release/ieorok "$bundle/MacOS/ieorok"
cat > "$bundle/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>ieorok</string>
<key>CFBundleName</key><string>이어록</string>
<key>CFBundleDisplayName</key><string>이어록</string>
<key>CFBundleIdentifier</key><string>app.ieorok.script</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>0.1.0</string>
<key>CFBundleVersion</key><string>1</string>
<key>CFBundleIconFile</key><string>Ieorok</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
swift src/icon.swift target/Ieorok.iconset
iconutil -c icns target/Ieorok.iconset -o "$bundle/Resources/Ieorok.icns"
codesign --force --sign - "이어록.app"
