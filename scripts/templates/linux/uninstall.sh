#!/usr/bin/env bash
# Usage: ./uninstall.sh [--install-dir DIR] [--remove-data]
set -euo pipefail
DIR=''; REMOVE_DATA=0; REGISTRY="$HOME/.local/share/agentbridge/install-manifest"
MARKER='AgentBridge install manifest v1'
while [ $# -gt 0 ]; do
  case "$1" in
    --install-dir) [ $# -ge 2 ] && [ -n "$2" ] || { echo 'missing --install-dir DIR' >&2; exit 2; }; DIR="$2"; shift;;
    --remove-data) REMOVE_DATA=1;;
    -h|--help) sed -n '2p' "$0"; exit 0;;
    *) echo "unknown option $1" >&2; exit 2;;
  esac
  shift
done
read_manifest() {
  local manifest="$1" header location
  [ -f "$manifest" ] && [ ! -L "$manifest" ] || return 1
  { IFS= read -r header && IFS= read -r location; } < "$manifest" || return 1
  [ "$header" = "$MARKER" ] && [ -n "$location" ] || return 1
  [ "$(wc -l < "$manifest")" -eq 2 ] || return 1
  printf '%s' "$location"
}
if [ -z "$DIR" ]; then
  HERE="$(cd "$(dirname "$0")" && pwd -P)"
  if [ -f "$HERE/.agentbridge-install" ]; then
    DIR="$(read_manifest "$HERE/.agentbridge-install")" || { echo 'invalid local install manifest' >&2; exit 1; }
  elif [ -f "$REGISTRY" ]; then
    DIR="$(read_manifest "$REGISTRY")" || { echo 'invalid installation registry' >&2; exit 1; }
  else
    echo 'No install manifest found. Specify --install-dir for a managed installation.' >&2; exit 1
  fi
fi
DIR="$(realpath -m -- "$DIR")"
[ "$DIR" != / ] && [ "$DIR" != "$HOME" ] || { echo 'refusing unsafe install directory' >&2; exit 1; }
MANIFEST="$DIR/.agentbridge-install"
RECORDED="$(read_manifest "$MANIFEST")" || { echo "Missing/invalid install manifest: $MANIFEST; no files removed." >&2; exit 1; }
[ "$RECORDED" = "$DIR" ] || { echo 'manifest location mismatch; no files removed' >&2; exit 1; }
EXE="$DIR/agentbridge"
if [ -x "$EXE" ]; then
  # A config failure leaves the executable and manifest available to retry.
  "$EXE" setup all --uninstall
  "$EXE" daemon stop
fi
# Never recursively delete custom directories containing unrelated files.
rm -f -- "$EXE" "$DIR/uninstall.sh" "$MANIFEST"
if [ -f "$REGISTRY" ] && [ "$(read_manifest "$REGISTRY" || true)" = "$DIR" ]; then
  rm -f -- "$REGISTRY"
  if [ -f "$HOME/.profile" ]; then sed -i '/# agentbridge$/d' "$HOME/.profile"; fi
fi
rmdir -- "$DIR" 2>/dev/null || true
if [ "$REMOVE_DATA" = 1 ]; then
  DATA="$HOME/.local/share/AgentBridge"
  [ ! -L "$DATA" ] || { echo 'refusing symlink data directory' >&2; exit 1; }
  rm -rf -- "$DATA"
fi
echo 'AgentBridge removed. Restart Claude/Codex and your terminal.'
