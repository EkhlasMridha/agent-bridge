#!/usr/bin/env bash
# AgentBridge installer (Linux, per-user, no root).
# Usage: ./install.sh [--dry-run] [--no-wrapper] [--skip-path] [--install-dir DIR]
set -euo pipefail
DIR="$HOME/.local/share/agentbridge/bin"; DRY=0; ARGS=(); SKIP_PATH=0
while [ $# -gt 0 ]; do case "$1" in
  --dry-run) DRY=1;; --no-wrapper) ARGS+=(--no-wrapper);; --skip-path) SKIP_PATH=1;;
  --install-dir) DIR="$2"; shift;; -h|--help) sed -n 2,4p "$0"; exit 0;;
  *) echo "unknown option $1" >&2; exit 2;; esac; shift; done
HERE="$(cd "$(dirname "$0")" && pwd)"; SRC="$HERE/agentbridge"; EXE="$DIR/agentbridge"
[ -f "$SRC" ] || { echo "agentbridge binary not found next to install.sh" >&2; exit 1; }
chmod +x "$SRC" 2>/dev/null || true
echo "AgentBridge installer"
for t in claude codex; do command -v $t >/dev/null && echo "  found $t: $(command -v $t)" || echo "  warning: $t not on PATH (that provider will be limited)"; done
echo "  install dir: $DIR"; [ $DRY = 1 ] && echo "[dry run] nothing will be changed"
if [ $DRY = 0 ]; then
  [ -x "$EXE" ] && "$EXE" daemon stop >/dev/null 2>&1 && sleep 1 || true
  mkdir -p "$DIR"; install -m 755 "$SRC" "$EXE.new" && mv -f "$EXE.new" "$EXE"
fi
echo "  copy binary: $EXE"
if [ $SKIP_PATH = 0 ]; then
  case ":$PATH:" in *":$DIR:"*) ;; *)
    LINE="export PATH=\"$DIR:\$PATH\"  # agentbridge"
    echo "  add to PATH via ~/.profile: $DIR"
    if [ $DRY = 0 ] && ! grep -qs "# agentbridge" "$HOME/.profile" 2>/dev/null; then echo "$LINE" >> "$HOME/.profile"; fi;;
  esac
fi
if [ $DRY = 1 ]; then export AGENTBRIDGE_INSTALL_EXE="$EXE"; "$SRC" setup all --dry-run "${ARGS[@]}"
else "$EXE" setup all "${ARGS[@]}"; fi
cat <<MSG

Done. Next: restart Codex, open a NEW terminal (so the wrapper and PATH load), then run 'claude'
(use 'claude --resume' to reopen an existing conversation). Check with: agentbridge doctor
Note: automatic activation of idle sessions is unverified until you run the acceptance test in README.txt.
MSG
