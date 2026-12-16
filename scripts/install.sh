#!/bin/sh
# This file is also the double-click installer inside the release DMG.
set -eu
umask 077
fail() { printf '%s\n' "$*" >&2; exit 1; }
base=$(cd "$(dirname "$0")" && pwd -P)
src="$base/이어록.app"
if [ ! -d "$src" ] && [ "$(basename "$base")" = scripts ]; then
    src="$base/../이어록.app"
fi
dest=/Applications
userdir="$HOME/Applications"
if [ -e "$userdir/이어록.app" ] || { [ ! -e "$dest/이어록.app" ] && [ ! -w "$dest" ]; }; then
    dest="$userdir"
fi
launch=yes
register=no
for arg in "$@"; do
    case "$arg" in
        --user) dest="$userdir" ;;
        --with-codex) register=yes ;;
        --no-open) launch=no ;;
        *) fail "사용법  $0 [--user] [--with-codex] [--no-open]" ;;
    esac
done

verify_app() {
    test -d "$1" && test ! -L "$1" &&
    test "$(plutil -extract CFBundleIdentifier raw "$1/Contents/Info.plist" 2>/dev/null)" = app.ieorok.script &&
    test -x "$1/Contents/MacOS/ieorok" &&
    test -x "$1/Contents/MacOS/IeorokAI" &&
    lipo "$1/Contents/MacOS/ieorok" -verify_arch arm64 &&
    codesign --verify --deep --strict "$1"
}
verify_app "$src" || fail "설치 원본을 확인하세요. DMG를 다시 받거나 소스에서 sh bundle.sh를 실행하세요."
[ ! -L "$dest" ] || fail "설치 대상 폴더가 링크입니다. 폴더를 확인하세요."
mkdir -p "$dest"
app="$dest/이어록.app"
[ ! -L "$app" ] || fail "같은 이름의 링크가 있어 중지했어요."
if [ -e "$app" ]; then
    verify_app "$app" || fail "기존 앱을 확인할 수 없어 그대로 두었어요."
    [ ! "$src" -ef "$app" ] || fail "이미 설치된 위치입니다."
    if /usr/sbin/lsof -t "$app/Contents/MacOS/ieorok" >/dev/null 2>&1; then
        fail "실행 중인 이어록과 관련 MCP 세션을 닫고 다시 실행하세요."
    fi
fi
stage=$(mktemp -d "$dest/.ieorok.XXXXXXXX") || fail "설치 폴더의 쓰기 권한을 확인하세요."
backup=""
cleanup() {
    if [ -n "$backup" ] && [ ! -e "$app" ] && [ -d "$backup/이어록.app" ]; then
        mv "$backup/이어록.app" "$app"
    fi
    rm -rf "$stage"
}
trap cleanup EXIT
trap 'exit 1' INT HUP TERM
ditto "$src" "$stage/이어록.app"
verify_app "$stage/이어록.app" || fail "복사한 앱의 서명을 확인할 수 없어요."
if [ -e "$app" ]; then
    backup="$dest/이어록 이전 버전"
    if ! mkdir "$backup" 2>/dev/null; then
        backup=$(mktemp -d "$dest/이어록 이전 버전.XXXXXXXX")
    fi
    mv "$app" "$backup/이어록.app"
    echo "이전 버전 보관 위치  $backup"
fi
mv "$stage/이어록.app" "$app"
echo "설치 완료  $app"
if [ "$register" = yes ]; then
    "$app/Contents/MacOS/ieorok" --connect-codex || fail "설치는 완료했어요. 앱의 MCP 연결에서 Codex 설정을 확인하세요."
fi
if [ "$launch" = yes ]; then
    open "$app"
fi
