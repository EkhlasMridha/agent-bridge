#!/usr/bin/env bash
# AgentBridge installer (Linux, per-user, no root).
# Usage: ./install.sh [--dry-run] [--no-wrapper] [--skip-path] [--install-dir DIR] [--autonomy auto|ask]
set -euo pipefail
DIR="$HOME/.local/share/agentbridge/bin"; DRY=0; ARGS=(); SKIP_PATH=0; AUTONOMY=auto
while [ $# -gt 0 ]; do
  case "$1" in
    --dry-run) DRY=1;;
    --no-wrapper) ARGS+=(--no-wrapper);;
    --skip-path) SKIP_PATH=1;;
    --autonomy) [ $# -ge 2 ] && { [ "$2" = auto ] || [ "$2" = ask ]; } || { echo 'autonomy must be auto|ask' >&2; exit 2; }; AUTONOMY="$2"; shift;;
    --install-dir) [ $# -ge 2 ] && [ -n "$2" ] || { echo 'missing --install-dir DIR' >&2; exit 2; }; DIR="$2"; shift;;
    -h|--help) sed -n '2,3p' "$0"; exit 0;;
    *) echo "unknown option $1" >&2; exit 2;;
  esac
  shift
done
ARGS+=(--autonomy "$AUTONOMY")
case "$DIR" in *$'\n'*|*$'\r'*) echo 'install directory may not contain line breaks' >&2; exit 2;; esac
HERE="$(cd "$(dirname "$0")" && pwd -P)"; SRC="$HERE/agentbridge"
[ -x "$SRC" ] || { echo 'executable agentbridge binary not found next to install.sh' >&2; exit 1; }
DIR="$(realpath -m -- "$DIR")"; EXE="$DIR/agentbridge"
REGISTRY="$HOME/.local/share/agentbridge/install-manifest"
MARKER='AgentBridge install manifest v1'
MANIFEST="$DIR/.agentbridge-install"
[ "$DIR" != / ] && [ "$DIR" != "$HOME" ] || { echo 'refusing unsafe install directory' >&2; exit 2; }
echo "AgentBridge installer; install dir: $DIR"
for t in claude codex; do
  if command -v "$t" >/dev/null; then echo "  found $t: $(command -v "$t")"
  elif [ "$t" = codex ]; then echo '  Codex CLI absent; Desktop configuration will still be installed'
  else echo '  Claude CLI absent; Claude setup will be skipped'; fi
done
if [ "$DRY" = 1 ]; then
  echo '[dry run] nothing will be changed'
  AGENTBRIDGE_INSTALL_EXE="$EXE" "$SRC" setup all --dry-run "${ARGS[@]}"
else
  mkdir -p -- "$DIR"
  # Running Linux gateways retain the old inode until their host restarts.
  # Avoid unnecessarily stopping the shared daemon during binary replacement.
  install -m 755 -- "$SRC" "$EXE.new"
  mv -f -- "$EXE.new" "$EXE"
  install -m 755 -- "$HERE/uninstall.sh" "$DIR/uninstall.sh.new"
  mv -f -- "$DIR/uninstall.sh.new" "$DIR/uninstall.sh"
  # Plain data, never sourced. Record ownership before setup so failures remain removable.
  printf '%s\n%s\n' "$MARKER" "$DIR" > "$MANIFEST.new"
  mv -f -- "$MANIFEST.new" "$MANIFEST"
  mkdir -p -- "$(dirname "$REGISTRY")"
  printf '%s\n%s\n' "$MARKER" "$DIR" > "$REGISTRY.new"
  mv -f -- "$REGISTRY.new" "$REGISTRY"
  "$EXE" setup all "${ARGS[@]}"
  if [ "$SKIP_PATH" = 0 ]; then
    printf -v QUOTED_DIR '%q' "$DIR"
    LINE="export PATH=$QUOTED_DIR:\"\$PATH\"  # agentbridge"
    PROFILE="$HOME/.profile"
    TMP="$(mktemp "$HOME/.agentbridge-profile.XXXXXX")"
    if [ -f "$PROFILE" ]; then
      cp -p -- "$PROFILE" "$TMP"
      sed '/# agentbridge$/d' "$PROFILE" > "$TMP"
    fi
    printf '\n%s\n' "$LINE" >> "$TMP"
    mv -f -- "$TMP" "$PROFILE"
  fi
fi
cat <<MSG

Done. Restart Codex and open a new terminal to load the wrapper and PATH.
Check: agentbridge doctor
Uninstall: "$DIR/uninstall.sh" (or the package's uninstall.sh --install-dir "$DIR").
Automatic activation remains unverified until the acceptance test passes.
MSG
