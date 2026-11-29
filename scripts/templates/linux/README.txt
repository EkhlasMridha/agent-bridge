AgentBridge - local relay so Claude Code and Codex sessions can delegate tasks to each other.

INSTALL (per user, no root):
  1. Extract this archive anywhere (tar xzf).
  2. Preview:  ./install.sh --dry-run
  3. Install:  ./install.sh
  4. Restart Codex. Open a NEW terminal. Start Claude with `claude`
     (existing conversation: `claude --resume`; Codex: `codex resume`).
  Sessions that were already open before installing must be restarted; they cannot be hooked in live.

WHAT IT CHANGES (all reversible with uninstall.sh):
  - copies agentbridge to ~/.local/share/agentbridge/bin (or --install-dir DIR) and adds it to your PATH
  - registers an "agentbridge" MCP server in Claude (user scope) and ~\.codex\config.toml (backup kept)
  - adds a marked `claude` shell function to ~/.bashrc and ~/.zshrc (bash/zsh only) (backup kept) that adds the
    --dangerously-load-development-channels server:agentbridge flag to interactive launches (use --no-wrapper to skip)

NOTES:
  - agentbridge is unsigned: the binary is unsigned. Verify SHA256SUMS.txt if you received it from someone.
  - Claude channels are a research preview; you must accept a confirmation dialog each time Claude starts,
    and Team/Enterprise orgs must allow channels.
  - STATUS: automatic activation of idle sessions is NOT verified. After installing, run the test:
      agentbridge invoke --to claude:<other-session-alias> --instruction "Call relay_report_progress then relay_complete_task with summary PONG."
      agentbridge tasks list
    then record the result with `agentbridge capabilities record ...`. Codex currently receives work via inbox only.
  - Local only: loopback + token file; no telemetry. Provider traffic still goes to their cloud services.
  - Setup defaults to automatic approval for the listed AgentBridge relay tools only. Use
    ./install.sh --autonomy ask to keep native prompts. Existing user tool policies are preserved.
  - Uninstall using the installed uninstall.sh, or ./uninstall.sh --install-dir DIR.
    A location manifest ensures custom installs are removed without deleting unrelated files.

COMMANDS: agentbridge doctor | agents list | tasks list | pause | resume | emergency-stop | capabilities list
