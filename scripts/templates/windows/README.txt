AgentBridge - local relay so Claude Code and Codex sessions can delegate tasks to each other.

INSTALL (per user, no admin):
  1. Unzip this folder anywhere.
  2. Preview:  powershell -ExecutionPolicy Bypass -File install.ps1 -DryRun
  3. Install:  powershell -ExecutionPolicy Bypass -File install.ps1
  4. Restart Codex. Open a NEW PowerShell. Start Claude with `claude`
     (existing conversation: `claude --resume`; Codex: `codex resume`).
  Sessions that were already open before installing must be restarted; they cannot be hooked in live.

WHAT IT CHANGES (all reversible with uninstall.ps1):
  - copies agentbridge.exe to %LOCALAPPDATA%\Programs\AgentBridge and adds it to your user PATH
  - registers an "agentbridge" MCP server in Claude (user scope) and ~\.codex\config.toml (backup kept)
  - adds a marked `claude` function to your PowerShell profile (backup kept) that adds the
    --dangerously-load-development-channels server:agentbridge flag to interactive launches (use -NoWrapper to skip)

NOTES:
  - agentbridge.exe is unsigned: Windows SmartScreen may warn. Verify SHA256SUMS.txt if you received it from someone.
  - Claude channels are a research preview; you must accept a confirmation dialog each time Claude starts,
    and Team/Enterprise orgs must allow channels.
  - STATUS: automatic activation of idle sessions is NOT verified. After installing, run the test:
      agentbridge invoke --to claude:<other-session-alias> --instruction "Call relay_report_progress then relay_complete_task with summary PONG."
      agentbridge tasks list
    then record the result with `agentbridge capabilities record ...`. Codex currently receives work via inbox only.
  - Local only: loopback + token file; no telemetry. Provider traffic still goes to their cloud services.
  - Setup defaults to automatic approval for the listed AgentBridge relay tools only. Use
    install.ps1 -Autonomy ask to keep native prompts. Existing user tool policies are preserved.
  - Upgrading checks for active MCP gateways before stopping the daemon. If prompted,
    close the Claude/Codex sessions using AgentBridge and retry the installer.

COMMANDS: agentbridge doctor | agents list | tasks list | pause | resume | emergency-stop | capabilities list
