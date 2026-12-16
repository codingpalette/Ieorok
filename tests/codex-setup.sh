#!/bin/sh
# Opt-in smoke test with an installed Codex CLI. Does not send a model request.
set -eu
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
export CODEX_HOME="$root/codex" HOME="$root"
mkdir -p "$CODEX_HOME"
cmd="$1/Contents/MacOS/ieorok"
"$cmd" --connect-codex
codex mcp get ieorok --json | grep -F "$cmd" >/dev/null
cp "$CODEX_HOME/config.toml" "$root/first"
"$cmd" --connect-codex
cmp "$CODEX_HOME/config.toml" "$root/first"
codex mcp add ieorok -- /usr/bin/false
cp "$CODEX_HOME/config.toml" "$root/foreign"
if "$cmd" --connect-codex; then echo "Overwrote foreign server"; exit 1; fi
cmp "$CODEX_HOME/config.toml" "$root/foreign"
codex mcp add ieorok -- "/Applications/이어록.app/Contents/MacOS/ieorok" --mcp
"$cmd" --connect-codex
codex mcp get ieorok --json | grep -F "$cmd" >/dev/null
echo "Codex registration, idempotence, conflict and relocation checks passed"
