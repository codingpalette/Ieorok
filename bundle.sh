#!/bin/sh
set -eu
cd "$(dirname "$0")"
version=$(python3 scripts/version.py)
cargo build --release --locked
app="${1:-.}/이어록.app"
bundle="$app/Contents"
mkdir -p "$bundle/MacOS" "$bundle/Resources"
cp target/release/ieorok "$bundle/MacOS/ieorok.new"
mv "$bundle/MacOS/ieorok.new" "$bundle/MacOS/ieorok"
swiftc -parse-as-library -O -target arm64-apple-macos26.0 src/LocalAI.swift -o "$bundle/MacOS/IeorokAI.new"
mv "$bundle/MacOS/IeorokAI.new" "$bundle/MacOS/IeorokAI"
codesign --force --sign - "$bundle/MacOS/IeorokAI"
cat > "$bundle/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>ieorok</string>
<key>CFBundleName</key><string>이어록</string>
<key>CFBundleDisplayName</key><string>이어록</string>
<key>CFBundleIdentifier</key><string>app.ieorok.script</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>CFBundleVersion</key><string>$version</string>
<key>CFBundleIconFile</key><string>Ieorok</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
swift src/icon.swift target/Ieorok.iconset
iconutil -c icns target/Ieorok.iconset -o "$bundle/Resources/Ieorok.icns"
codesign --force --sign - "$app"
codesign --verify --deep --strict "$app"
