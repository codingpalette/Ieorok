#!/bin/sh
set -eu
cd "$(dirname "$0")"
version=$(python3 scripts/version.py)
sh scripts/sparkle.sh
public_key=$(cat scripts/sparkle.pub)
test "$(printf %s "$public_key" | base64 -D | wc -c)" -eq 32
IEOROK_SPARKLE_DIR="$PWD/target/sparkle" cargo build --release --locked
app="${1:-.}/이어록.app"
bundle="$app/Contents"
mkdir -p "$bundle/MacOS" "$bundle/Resources"
mkdir -p "$bundle/Frameworks"
framework="$bundle/Frameworks/Sparkle.framework"
rm -rf "$framework"
ditto target/sparkle/Sparkle.framework "$framework"
cp target/sparkle/LICENSE "$bundle/Resources/Sparkle-LICENSE.txt"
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
<key>CFBundleDevelopmentRegion</key><string>ko</string>
<key>CFBundleLocalizations</key><array><string>ko</string></array>
<key>LSMinimumSystemVersion</key><string>12.0</string>
<key>SUFeedURL</key><string>https://github.com/codingpalette/Ieorok/releases/latest/download/appcast.xml</string>
<key>SUPublicEDKey</key><string>$public_key</string>
<key>SUEnableAutomaticChecks</key><true/>
<key>SUScheduledCheckInterval</key><integer>86400</integer>
<key>SUAutomaticallyUpdate</key><false/>
<key>SUVerifyUpdateBeforeExtraction</key><true/>
<key>SURequireSignedFeed</key><true/>
<key>SURequireFeedBundleIdentifier</key><true/>
<key>SUSignedFeedFailureExpirationInterval</key><integer>0</integer>
<key>SUAllowsPackageUpdates</key><false/>
<key>SUAllowsKeyRotationBeforeExtraction</key><false/>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
swift src/icon.swift target/Ieorok.iconset
iconutil -c icns target/Ieorok.iconset -o "$bundle/Resources/Ieorok.icns"
codesign --force --sign - "$app"
codesign --verify --deep --strict "$app"
