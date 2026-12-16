#!/bin/sh
# Run against a read-only mounted release. All writes use a disposable user home.
set -eu
source_dir=$1
test -x "$source_dir/이어록 설치.command"
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
export HOME="$root" CODEX_HOME="$root/codex"
mkdir -p "$CODEX_HOME"
dest="$root/Applications"
app="$dest/이어록.app"
install_app() {
    sh "$source_dir/이어록 설치.command" --user --no-open "$@"
}
install_app
codesign --verify --deep --strict "$app"
test ! -f "$CODEX_HOME/config.toml"
install_app
test -d "$dest/이어록 이전 버전/이어록.app"
mv "$app" "$root/original"
mkdir -p "$app"
touch "$app/other"
if install_app; then echo "Replaced unrelated app" >&2; exit 1; fi
test -f "$app/other"
mv "$app" "$root/foreign"
ln -s "$root/original" "$app"
if install_app; then echo "Replaced symlink" >&2; exit 1; fi
test -L "$app"
test -x "$root/original/Contents/MacOS/ieorok"
echo "Install, backup and conflict checks passed"
