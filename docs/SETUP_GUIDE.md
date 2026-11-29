# AgentRelay setup guide (Windows 11, PowerShell)

> **Status:** automatic activation of Claude/Codex sessions is **not yet verified** against real sessions. Follow this guide to install it and to run the test that tells you whether it works on your machine.

## 0. Requirements
- Claude Code 2.1.x and/or Codex CLI/Desktop installed and logged in.
- Claude channels are a research preview: they need a claude.ai or Console login (not Bedrock/Vertex/Foundry). On Team/Enterprise, an admin must enable channels.
- Rust only if you build from source.

## 1. Build and install the executable
```powershell
cd D:\mcp-message-broker
$env:CARGO_INCREMENTAL = "0"
$env:CARGO_TARGET_DIR  = "$env:LOCALAPPDATA\agentrelay-target"   # avoids locked .o files
cargo build --release

New-Item -ItemType Directory -Force C:\Tools | Out-Null
Copy-Item "$env:CARGO_TARGET_DIR\release\agentrelay.exe" C:\Tools\agentrelay.exe
```
Add `C:\Tools` to your PATH (optional but convenient):
```powershell
[Environment]::SetEnvironmentVariable("Path", $env:Path + ";C:\Tools", "User")
```
Open a new terminal, then check: `agentrelay --version`

> Run every later command from `C:\Tools\agentrelay.exe` (not from the build folder). Setup records the exe path.

## 2. Preview, then apply the configuration
```powershell
agentrelay setup all --dry-run     # shows what would change, writes nothing
agentrelay setup all               # runs `claude mcp add` and appends to ~/.codex/config.toml (backup made)
```
- Claude: registers an `agentrelay` MCP server at user scope.
- Codex: appends `[mcp_servers.agentrelay]` to `%USERPROFILE%\.codex\config.toml` and saves a `config.bak-<timestamp>` copy next to it.
- Existing MCP servers are left untouched. Undo any time with `agentrelay setup all --uninstall`.

## 3. Add agent instructions (never overwrites your files)
```powershell
cd <your project>
agentrelay setup instructions --provider claude --file CLAUDE.md
agentrelay setup instructions --provider codex  --file AGENTS.md
```
This adds a marked `AGENTRELAY INTEGRATION` section (re-running updates it in place; `--uninstall` removes it). Use `--dry-run` first if you like.

## 4. Check the install
```powershell
agentrelay doctor
```
Expect: both tools' versions, `claude MCP configured: true`, `codex MCP configured: true`. The daemon may say "not running" — it starts automatically in the next step.

## 5. Start a Claude session (each time)
Each Claude session needs its own alias. Use an **interactive** session; the channel flag is ignored with `-p`.
```powershell
$env:AGENTRELAY_ALIAS   = "claude:engineer"
$env:AGENTRELAY_PROJECT = "myproject"        # sessions only talk within the same project
claude --dangerously-load-development-channels server:agentrelay
```
- Accept the "development channel" warning dialog and, on first use, the "new MCP server" prompt.
- Inside Claude, run `/mcp` and confirm `agentrelay` is connected.
- Open a second terminal for another Claude session with a different alias (e.g. `claude:reviewer`, same project).

Tip: wrap it in a PowerShell function in `$PROFILE`:
```powershell
function claude-relay($alias, $project) {
  $env:AGENTRELAY_ALIAS = $alias; $env:AGENTRELAY_PROJECT = $project
  claude --dangerously-load-development-channels server:agentrelay
}
```

## 6. Start a Codex session (each time)
1. Restart Codex (Desktop or CLI) once after setup so it loads the new MCP server.
2. In the conversation, tell the agent: *"Register with AgentRelay as codex:researcher, project myproject, role researcher"* (it will call `relay_register_agent`). Putting this in `AGENTS.md` makes it automatic.
3. Codex currently receives work through its **inbox** (`relay_get_inbox`) — no automatic wake-up has been verified. Optional experimental path using the undocumented `codex queue` command: launch with
   `AGENTRELAY_ACTIVATION=codex-queue` and `AGENTRELAY_SESSION_ID=<thread id or name>` set in the environment.

## 7. Confirm the agents see each other
```powershell
agentrelay agents list
```
Both sessions should appear with `"connected": true`. Note `activation_verified: false` — expected until step 8.

## 8. The acceptance test (decides whether auto-activation really works)
With two idle Claude sessions running (engineer, reviewer):
```powershell
agentrelay invoke --to claude:reviewer --instruction "Call relay_report_progress, then relay_complete_task with summary PONG."
agentrelay tasks list
```
Watch the **reviewer** terminal **without touching it**:
- Does the task appear (`← agentrelay: ...`)?
- Does Claude start working on its own and call the relay tools?
- Does `agentrelay tasks list` move from `delivered` → `running` → `completed`?
- Does the **engineer** session receive the result when you delegate from it (ask it: "Ask claude:reviewer to say PONG")?

If it all works with no keystrokes, record it:
```powershell
agentrelay capabilities record claude idle_live_session_activation VERIFIED_NATIVE --evidence "transcript saved at <path>" --version 2.1.332
```
If it doesn't, record the failure instead (`FAILED` or `UNSUPPORTED`) with what you saw. Only after `VERIFIED_NATIVE` will `require_live_session` invocations be accepted.

## 9. Everyday use
Just talk to the agents: *"Ask the Codex researcher to collect PLA material data."* The agent finds the alias with `relay_list_agents` and delegates via `relay_invoke_agent`.

Useful commands: `agentrelay tasks list`, `agentrelay conversations show <id>`, `agentrelay logs`, `agentrelay pause` / `resume`, `agentrelay emergency-stop`, `agentrelay activation <alias> off`.

## Troubleshooting
| Symptom | Fix |
|---|---|
| `daemon not running` | `agentrelay daemon start` |
| Nothing arrives in Claude | Launched interactively with the dev flag? `/mcp` shows connected? Org allows channels? Try `claude --debug ...` |
| `ALIAS_IN_USE` | Another live session holds that alias; pick another |
| `CROSS_PROJECT_FORBIDDEN` | Sessions must share the same `AGENTRELAY_PROJECT` |
| Sessions stop responding after `daemon restart` | Restart the Claude/Codex sessions (no auto-reconnect yet) |
| Build fails removing `.rcgu.o` | Use the `CARGO_INCREMENTAL`/`CARGO_TARGET_DIR` settings from step 1 |
| `claude --help` doesn't list the dev flag | Version 2.1.332's help omits it; if launch rejects the flag, update Claude Code and record the result |

## Uninstall
```powershell
agentrelay daemon stop
agentrelay setup all --uninstall
agentrelay setup instructions --provider claude --file CLAUDE.md --uninstall
agentrelay setup instructions --provider codex  --file AGENTS.md --uninstall
```
Data lives in `%LOCALAPPDATA%\AgentRelay` (delete to remove history).
