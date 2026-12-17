#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
version=$(python3 scripts/version.py)
name="Ieorok-$version-macOS-arm64.dmg"
mkdir -p target/dist
tmp=$(mktemp -d)
cleanup() {
    if [ -n "${mounted:-}" ]; then
        hdiutil detach "$tmp/mount" -quiet || return 1
    fi
    rm -rf "$tmp"
}
trap cleanup EXIT
mkdir "$tmp/stage" "$tmp/mount"
sh bundle.sh "$tmp/stage"
cp scripts/install.sh "$tmp/stage/이어록 설치.command"
chmod 755 "$tmp/stage/이어록 설치.command"
ln -s /Applications "$tmp/stage/Applications"
hdiutil create -volname "이어록 $version" -fs HFS+ -format UDZO \
    -srcfolder "$tmp/stage" "$tmp/$name"
hdiutil verify "$tmp/$name"
hdiutil attach -readonly -nobrowse -mountpoint "$tmp/mount" "$tmp/$name"
mounted=yes
app="$tmp/mount/이어록.app"
codesign --verify --deep --strict "$app"
lipo "$app/Contents/MacOS/ieorok" -verify_arch arm64
plist="$app/Contents/Info.plist"
test "$(plutil -extract SUPublicEDKey raw "$plist")" = "$(cat scripts/sparkle.pub)"
test "$(plutil -extract SUFeedURL raw "$plist")" = "https://github.com/codingpalette/Ieorok/releases/latest/download/appcast.xml"
for flag in SUEnableAutomaticChecks SURequireSignedFeed SURequireFeedBundleIdentifier SUVerifyUpdateBeforeExtraction; do
    test "$(plutil -extract "$flag" raw "$plist")" = true
done
test -x "$app/Contents/Frameworks/Sparkle.framework/Autoupdate"
test -f "$app/Contents/Resources/Sparkle-LICENSE.txt"
otool -L "$app/Contents/MacOS/ieorok" | grep -q '@rpath/Sparkle.framework/'
otool -l "$app/Contents/MacOS/ieorok" | grep -q '@executable_path/../Frameworks'
codesign --verify --deep --strict "$app/Contents/Frameworks/Sparkle.framework"
if [ -f src/LocalAI.swift ]; then
    test -x "$app/Contents/MacOS/IeorokAI"
    lipo "$app/Contents/MacOS/IeorokAI" -verify_arch arm64
    codesign --verify --strict "$app/Contents/MacOS/IeorokAI"
fi
test "$(plutil -extract CFBundleShortVersionString raw "$app/Contents/Info.plist")" = "$version"
sh tests/install.sh "$tmp/mount"
test "$(readlink "$tmp/mount/Applications")" = /Applications
hdiutil detach "$tmp/mount"
mounted=
mv "$tmp/$name" target/dist/
(
    cd target/dist
    shasum -a 256 "$name" > "$name.sha256"
    shasum -a 256 -c "$name.sha256"
)
