#!/usr/bin/env bash
# Removes AgentBridge config, wrapper, PATH line and files. Add --remove-data to delete history too.
DIR="$HOME/.local/share/agentbridge/bin"; EXE="$DIR/agentbridge"
if [ -x "$EXE" ]; then "$EXE" daemon stop >/dev/null 2>&1; "$EXE" setup all --uninstall; sleep 1; fi
[ -f "$HOME/.profile" ] && sed -i '/# agentbridge$/d' "$HOME/.profile"
rm -rf "$HOME/.local/share/agentbridge/bin"; rmdir "$HOME/.local/share/agentbridge" 2>/dev/null || true
[ "${1:-}" = "--remove-data" ] && rm -rf "$HOME/.local/share/AgentBridge"
echo "AgentBridge removed. Restart Claude/Codex and your terminal."
