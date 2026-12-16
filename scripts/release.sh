#!/bin/sh
# Publish only committed changes and an unused version from main.
set -eu
cd "$(dirname "$0")/.."
if [ "$(git branch --show-current)" != main ] || [ -n "$(git status --porcelain)" ]; then
    echo "Commit your changes on main before publishing." >&2
    exit 1
fi
tag="v$(python3 scripts/version.py)"
if git show-ref --verify --quiet "refs/tags/$tag"; then
    echo "Tag $tag already exists." >&2
    exit 1
fi
sh scripts/notes.sh >/dev/null
cargo fmt --check
cargo test --locked --release
git tag -a "$tag" -m "이어록 $tag"
git push --atomic origin main "refs/tags/$tag"
