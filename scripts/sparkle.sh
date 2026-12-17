#!/bin/sh
# Fetch the exact upstream distribution, including signing utilities.
set -eu
cd "$(dirname "$0")/.."
version=2.11.0
digest=34940e60a4f8a0b1c3bcbb8a6ecc15a0708b55d0b667e9a3bfc732df354bb89e
mkdir -p target
file="target/Sparkle-$version.tar.xz"
verify() { echo "$digest  $file" | shasum -a 256 -c - >/dev/null; }
if ! verify 2>/dev/null; then
    curl -q -fsSL --retry 3 --proto '=https' --proto-redir '=https' \
      "https://github.com/sparkle-project/Sparkle/releases/download/$version/Sparkle-$version.tar.xz" -o "$file"
    verify
fi
tmp=$(mktemp -d target/sparkle.XXXXXXXX)
trap 'rm -rf "$tmp"' EXIT
tar -xf "$file" -C "$tmp" Sparkle.framework bin LICENSE
codesign --verify --deep --strict "$tmp/Sparkle.framework"
rm -rf target/sparkle
mv "$tmp" target/sparkle
trap - EXIT
