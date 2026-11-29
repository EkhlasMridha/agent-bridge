# AgentBridge setup guide (Windows 11) — install once

> **Status:** relay logic is tested with simulated clients. Whether Claude/Codex actually *start working* on a relayed task is **not yet verified** on real sessions; step 4 is the test that tells you.

## 1. Install (once)
```powershell
cd D:\mcp-message-broker
$env:CARGO_INCREMENTAL = "0"; $env:CARGO_TARGET_DIR = "$env:LOCALAPPDATA\agentbridge-target"
cargo build --release
New-Item -ItemType Directory -Force C:\Tools | Out-Null
Copy-Item "$env:CARGO_TARGET_DIR\release\agentbridge.exe" C:\Tools\agentbridge.exe
C:\Tools\agentbridge.exe setup all --dry-run     # preview, writes nothing
C:\Tools\agentbridge.exe setup all               # apply
```
`setup all` does four things, all reversible with `--uninstall`:
- registers the `agentbridge` MCP server with Claude (user scope);
- appends `[mcp_servers.agentbridge]` to `~\.codex\config.toml` (backup made, other servers untouched);
- adds a small marked `claude` function to your PowerShell profile (backup made) so a plain `claude` starts with the development-channel flag AgentBridge needs (skip with `--no-wrapper`; it does nothing for `-p`, `mcp`, `--version`, etc.);
- nothing else. No services, no startup tasks.

Then **restart Codex** and **open a new PowerShell**. Optional, per project: `agentbridge setup instructions --provider claude --file CLAUDE.md` and `--provider codex --file AGENTS.md` (merges a marked section, never overwrites).

## 2. Daily use — nothing to run
Open Claude and Codex however you normally do (`claude` in a terminal, Codex Desktop/CLI).
- The relay daemon starts itself the first time a session needs it.
- Each session names itself `<provider>:<repo-folder>` (e.g. `claude:my-repo`; a second session in the same repo becomes `claude:my-repo-2`). Sessions in the same git repo share a project; different repos cannot message each other by default.
- Agents can give themselves a role/name with `relay_register_agent` (e.g. "register as codex:researcher, role researcher"); put that in your `AGENTS.md`/`CLAUDE.md` if you want it every time.
- Claude shows a development-channel confirmation dialog at startup; accept it (research preview, unavoidable for custom channels; Team/Enterprise orgs must enable channels).

Then just talk: *"Ask the Codex researcher to collect PLA material data."*

## 3. Check it
```powershell
agentbridge doctor          # versions, MCP configured, daemon state
agentbridge agents list     # live sessions, aliases, projects
```
Note: if Codex Desktop launches the MCP server outside your project folder, its auto name/project will reflect that folder, not your repo. Have the Codex agent call `relay_register_agent` with the right project, or set `AGENTBRIDGE_PROJECT`.

## 4. The test that decides if it really works (once)
Open two Claude sessions in the same repo (a, b). From any terminal:
```powershell
agentbridge agents list
agentbridge invoke --to claude:<b-alias> --instruction "Call relay_report_progress, then relay_complete_task with summary PONG."
agentbridge tasks list
```
Without touching session b: does it show the event, start working, and does the task move `delivered → running → completed`? If yes:
```powershell
agentbridge capabilities record claude idle_live_session_activation VERIFIED_NATIVE --evidence "<transcript path>" --version 2.1.332
```
If not, record `FAILED`/`UNSUPPORTED` with what you saw. Codex incoming work is **inbox-only** until a Codex activation path is verified (experimental: `AGENTBRIDGE_ACTIVATION=codex-queue` + `AGENTBRIDGE_SESSION_ID=<thread>`).

## Controls
`agentbridge pause|resume|emergency-stop`, `agentbridge activation <alias> off`, `agentbridge tasks list|cancel`, `agentbridge logs`.

## Troubleshooting
| Symptom | Fix |
|---|---|
| Nothing arrives in Claude | Started via the wrapper (new PowerShell)? `/mcp` shows `agentbridge` connected? Org allows channels? |
| `daemon not running` | `agentbridge daemon start` (normally automatic) |
| `CROSS_PROJECT_FORBIDDEN` | Different repos; set the same `AGENTBRIDGE_PROJECT` or register with the same project |
| Sessions dead after `daemon restart` | Restart them (no auto-reconnect yet) |
| Build fails removing `.rcgu.o` | Use the `CARGO_INCREMENTAL`/`CARGO_TARGET_DIR` settings above |

## Uninstall
```powershell
agentbridge daemon stop
agentbridge setup all --uninstall
```
Data: `%LOCALAPPDATA%\AgentBridge`.
