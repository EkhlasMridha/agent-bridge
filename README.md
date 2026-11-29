# AgentRelay

Local MCP relay that lets Claude Code and Codex sessions delegate tasks to each other. Rust, SQLite, no Docker/Node/Python. See `requirements.md` for the full spec.

## Honest status (2026-11-29)

| Area | Status |
|---|---|
| Daemon, registry, router, invocation engine, SQLite, CLI, MCP stdio gateway (15 tools), safety limits, setup/doctor | **Implemented; tested with simulated agents only** (`cargo test`) |
| Claude live-session activation via `claude/channel` | **Implemented per docs; NOT verified against a real Claude session** |
| Codex activation | **Experimental** (`codex queue`), **NOT verified**; default is messaging-only |
| Real-provider acceptance tests A–M | **NOT_TESTED** |
| Streamable HTTP transport, Ratatui dashboard, UI Automation, ConPTY, git worktrees/file leases, gateway auto-reconnect after daemon restart, native-event result capture, multi-OS IPC | **Not implemented** |
| Benchmarks | Only: idle daemon 8.4 MB working set, 0 CPU-s over 10 s, 0 agents, release build, this PC. Latency/20-session/1000-queue targets **not measured**. |

A passing build is not evidence that Claude or Codex will act on a relayed task. `agentrelay capabilities list` shows what is documented vs. locally verified (currently nothing is verified). A task is reported `running` only after the recipient calls `relay_report_progress`/`relay_complete_task`; channel delivery alone yields `delivered` + `activation_status: unconfirmed`.

## Build
```
cargo build --release          # target\release\agentrelay.exe (~3 MB)
cargo test                     # simulated e2e (not provider evidence)
```
(If the build fails removing `.rcgu.o` files on Windows, set `CARGO_INCREMENTAL=0` and/or a `CARGO_TARGET_DIR` outside the synced/scanned folder.)

## Use
```
agentrelay setup all --dry-run      # then without --dry-run; --uninstall to revert
agentrelay setup instructions --provider claude --file CLAUDE.md   # merges a marked section, never overwrites
agentrelay doctor
```
Claude session (interactive; channel flag is ignored with `-p`):
```
$env:AGENTRELAY_ALIAS='claude:engineer'; $env:AGENTRELAY_PROJECT='myproj'
claude --dangerously-load-development-channels server:agentrelay
```
Codex: after `setup codex`, restart Codex; have the agent call `relay_register_agent` (alias `codex:researcher`) — Desktop can't take a per-thread alias from env. Optional experimental activation: `AGENTRELAY_ACTIVATION=codex-queue AGENTRELAY_SESSION_ID=<thread id|name>`.

CLI: `daemon start|stop|restart|status`, `agents list|status`, `invoke`, `send`, `tasks list|status|cancel`, `conversations show`, `pause|resume|emergency-stop`, `activation <alias> on|off`, `capabilities list|record`, `logs`, `prune`. (`attach`, `launch`, `dashboard`, `capabilities verify` from the spec are not implemented.)

## Architecture
```
Claude session --stdio--> agentrelay mcp serve (channel) --\
Codex  session --stdio--> agentrelay mcp serve           ---+--> 127.0.0.1 token-auth JSON-lines --> daemon (SQLite WAL)
human --> agentrelay CLI -------------------------------/            codex adapter: `codex queue` (experimental)
```
One daemon per user (`%LOCALAPPDATA%\AgentRelay`, `daemon.json` holds port+token). Gateways auto-start it. Sender identity = the authenticated connection's registered alias; tool arguments can't spoof it. Per-recipient execution lease: one active invocation, others queue. Limits: delegation depth 3, loop (chain) detection, 64 KB messages, 60 msgs/min/sender, 100 queued/agent, 20 reply hops, 200 msgs/conversation, circular-wait detection on sync waits, global pause/emergency-stop, per-agent activation switch. Delivery is at-least-once with idempotency keys and duplicate-completion suppression; after a crash, un-acked pushes are re-queued, delivered/running work is **flagged `needs_reconcile` and never re-executed**.

Cancellation only updates the relay record; it does not interrupt a recipient's native turn (no verified mechanism).

## Security notes
Loopback only; random token file in the user profile (same-user processes can read it); no shell strings built from message content; no permission-bypass flags; relayed text is labelled as agent-originated and cannot expand permissions (advisory to the model — native prompts are the real control). The channel dev flag bypasses Anthropic's allowlist — use only for this local server. Provider traffic still goes to cloud model services; the system is not "offline".

## Acceptance procedure (to be run by a human; results go in `docs/`)
1. `agentrelay daemon start`; launch Claude A with the dev-channel flag and alias `claude:engineer`; register a second Claude as `claude:reviewer`.
2. From the CLI: `agentrelay invoke --to claude:reviewer --instruction "Reply with the word PONG via relay_complete_task"`.
3. Observe: does the idle reviewer session show the event *and start a turn* with no keystrokes? Does it call `relay_complete_task`? Does the engineer session continue on the pushed result?
4. If yes: `agentrelay capabilities record claude idle_live_session_activation VERIFIED_NATIVE --evidence <transcript> --version 2.1.332`. If no, record FAILED/UNSUPPORTED with the observed error.
5. Repeat for Codex (`codex queue`, App Server) and record honestly.

## Troubleshooting
- `daemon not running`: `agentrelay daemon start`; stale `daemon.json` is overwritten on start.
- `ALIAS_IN_USE`: another live gateway holds that alias. `ALIAS_COLLISION`: alias bound to a different native session id.
- Nothing arrives in Claude: confirm interactive launch with the dev flag, `/mcp` shows `agentrelay` connected, org allows channels, `claude --debug`.
- After `daemon restart`, running gateways must be restarted (no auto-reconnect yet).
