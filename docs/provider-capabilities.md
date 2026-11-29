# Provider capability matrix

Last updated: 2026-11-29. Machine: Windows 11 Home 10.0.26200.
Installed: **Claude Code 2.1.332**, **Codex CLI 0.169.0** (Codex Desktop present; its version was not read), Rust 1.100.0.

*Documentation status* and *local verification status* are separate. **No capability below has local verification evidence**; every "VERIFIED_*" cell is empty on purpose. Runtime view: `agentbridge capabilities list`. Evidence is recorded with `agentbridge capabilities record`.

| Provider | Capability | Documentation | Local verification | Reference / what was actually observed |
|---|---|---|---|---|
| Claude | MCP tool invocation | DOCUMENTED | UNTESTED (relay logic tested with a *simulated* MCP client only) | Claude Code MCP docs |
| Claude | Session resumption / structured CLI | DOCUMENTED | UNTESTED | `claude --help` (installed) shows `--resume`, `--session-id`, `--input-format`, `-p` |
| Claude | Channel event delivery | DOCUMENTED (research preview) | UNTESTED | code.claude.com/docs/en/channels, /channels-reference (fetched 2026-11-29). Needs claude.ai/Console auth; Team/Enterprise orgs must enable. |
| Claude | Custom channel registration | DOCUMENTED | UNTESTED | Not allowlisted; needs interactive `--dangerously-load-development-channels server:<name>`; flag ignored with `-p`. **`--channels` / the dev flag do not appear in `claude --help` of 2.1.332**: whether this build accepts them is unconfirmed. |
| Claude | Idle live-session activation | UNKNOWN | UNTESTED | Docs imply Claude "starts responding" to channel events; not demonstrated here. |
| Claude | Visible conversation update | DOCUMENTED | UNTESTED | Docs: inbound event rendered as a one-line summary. |
| Claude | Native approval preservation | UNKNOWN | UNTESTED | AgentBridge does *not* declare `claude/channel/permission`. |
| Claude | Background sessions (`claude --bg`, `agents`, `attach`, `logs`, `respawn`) | UNKNOWN (not read) | UNTESTED | Present in installed `--help`; not investigated. |
| Codex | MCP tool invocation | DOCUMENTED | UNTESTED | `[mcp_servers.*]` in `~/.codex/config.toml` (existing entries seen) |
| Codex | Thread discovery/resume/turn start (App Server) | DOCUMENTED | UNTESTED | `codex app-server generate-json-schema` on 0.169.0 lists `thread/list`, `thread/loaded/list`, `thread/read`, `thread/resume`, `thread/inject_items`, `turn/start`, `turn/steer`, `turn/interrupt`. Schema presence ≠ behaviour. |
| Codex | Managed app-server daemon reachable | n/a | **Observed: not running** | `codex app-server daemon version` → connection refused on `~/.codex/app-server-control/app-server-control.sock` while Codex processes were running. Whether Desktop shares an endpoint is unknown. |
| Codex | Attach to existing Desktop thread | UNKNOWN | UNTESTED | Not established. |
| Codex | `codex queue --thread --message [--resume]` | UNKNOWN (not found in docs reviewed) | UNTESTED | Exists in installed `--help` ("Queue a message for an existing session"). Used only by the *experimental* `codex-queue` activation. |
| Codex | Idle live-session activation / visible update / approvals / busy handling / result capture | UNKNOWN | UNTESTED | — |
| Both | Automatic sender continuation | Desired AgentBridge behaviour | UNTESTED against real providers | Relay-side logic passes the simulated test; the *providers'* reaction is unverified. |
| Both | Existing authentication reuse | UNKNOWN | UNTESTED | — |
| Both | Multi-session routing | Implemented in AgentBridge | Simulated test only | `tests/simulated_e2e.rs` |

## How to record real evidence
After running a real test (see README "Acceptance procedure"):
`agentbridge capabilities record claude idle_live_session_activation VERIFIED_NATIVE --evidence "<log path / transcript>" --version 2.1.332`
Only `VERIFIED_NATIVE` for `claude.idle_live_session_activation` changes relay behaviour (it flips `activation_verified`, allowing `require_live_session`).
