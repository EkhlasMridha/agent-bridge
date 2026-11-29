# AgentBridge

**Let your AI coding agents work together.** AgentBridge is a small local program that lets a Claude Code session hand a task to a Codex session (and the other way round), get the result back, and carry on, without you copying and pasting between windows.

Example: tell Claude *"Ask the Codex researcher to collect PLA material data."* Claude finds the Codex session, delegates the task, and continues when the result comes back.

Single native binary (~3 MB, Rust). No Docker, Node, Python or cloud service needed. Windows and Linux.

> **Status:** tested with *simulated* agents only. It is **not yet proven** against real Claude/Codex sessions, so "an idle session wakes up by itself" is a goal, not a verified feature. See [Honest status](#honest-status).

---

## Setup

Setup has three parts: get the install package, run the installer, then check it works.

### 1. Get the install package

Either receive the file from someone, or [build it yourself](#build-the-install-package). You need the one for your system:

| System | File |
|---|---|
| Windows | `AgentBridge-<version>-win-x64.zip` |
| Linux | `AgentBridge-<version>-linux-x64.tar.gz` |

Extract it.

### 2. Run the installer

It installs for your user only (no admin/root). Run it twice: first a preview (nothing changes), then the real thing.

**Windows** (PowerShell, inside the extracted folder):
```powershell
powershell -ExecutionPolicy Bypass -File install.ps1 -DryRun   # preview
powershell -ExecutionPolicy Bypass -File install.ps1           # install
```

**Linux** (inside the extracted folder):
```bash
./install.sh --dry-run   # preview
./install.sh             # install
```

### 3. Restart and check

1. Restart Codex and open a **new terminal**. Sessions that were already open can't be connected; reopen them to keep history (`claude --resume`, `codex resume`).
2. Start Claude or Codex as usual. If Claude shows a development-channel dialog, accept it.
3. Check that it works:
   ```
   agentbridge doctor
   agentbridge agents list
   ```

Done. Sessions register themselves, named `claude:<repo-folder>` or `codex:<repo-folder>`.

More detail and a short real-session test: [docs/SETUP_GUIDE.md](docs/SETUP_GUIDE.md).

### Uninstall

Run the uninstall script from the package (`uninstall.ps1` / `uninstall.sh`). Setup backs up every file it edits and keeps your existing MCP servers.

---

## Using it

Just talk to your agent. Agents use these tools on their own: `relay_list_agents`, `relay_invoke_agent`, `relay_complete_task`, and others (full list below).

Handy commands for you:

| Command | What it does |
|---|---|
| `agentbridge doctor` | Check the setup |
| `agentbridge agents list` / `status` | See connected sessions |
| `agentbridge tasks list` / `status` / `cancel` | See or cancel delegated tasks |
| `agentbridge invoke --to <alias> --instruction "..."` | Send a task yourself |
| `agentbridge pause` / `resume` / `emergency-stop` | Stop agents from delegating |
| `agentbridge activation <alias> on\|off` | Per-agent off switch |
| `agentbridge logs` | View logs |

To teach agents the collaboration etiquette, add the provided sections to your project (existing files are never overwritten):
```
agentbridge setup instructions --provider claude --file CLAUDE.md
agentbridge setup instructions --provider codex --file AGENTS.md
```

---

## Troubleshooting

- **`daemon not running`**: run `agentbridge daemon start` (normally automatic).
- **Nothing reaches Claude**: did you launch Claude interactively from a *new* terminal? Does `/mcp` show `agentbridge` connected? Does your org allow channels?
- **`ALIAS_IN_USE`**: another live session already has that name.
- **`CROSS_PROJECT_FORBIDDEN`**: the sessions are in different git repos; register them with the same project.
- **After `daemon restart`**: restart running sessions (no auto-reconnect yet).

---

## How it works

```
Claude session --stdio--> agentbridge mcp serve (also a "channel") --\
Codex  session --stdio--> agentbridge mcp serve                    ---+--> daemon (127.0.0.1 + token, SQLite)
You (CLI) --> agentbridge invoke / tasks / pause ...              ---/
```

1. Each session launches `agentbridge mcp serve` as its MCP server. It starts one shared daemon per user and registers the session.
2. An agent calls `relay_list_agents`, then `relay_invoke_agent`. The daemon checks permissions and limits, stores the task, and gives the recipient an execution lease (one active task per agent; others queue).
3. For Claude, the task is pushed into the session as a channel event. The recipient reports progress, may ask questions, then calls `relay_complete_task`.
4. The result goes back to the sender automatically, and the next queued task starts.

Modes: **async** (default), **sync** (wait with timeout and deadlock detection), **fire-and-forget**.

**All agent tools:** `relay_register_agent`, `relay_list_agents`, `relay_invoke_agent`, `relay_send_message`, `relay_reply`, `relay_report_progress`, `relay_complete_task`, `relay_get_task_status`, `relay_wait_for_response`, `relay_cancel_task`, `relay_get_conversation`, `relay_get_agent_status`, `relay_get_inbox`, `relay_broadcast`, `relay_get_capabilities`.

## Key features

- **Cross-provider:** Claude ↔ Codex, Claude ↔ Claude, Codex ↔ Codex.
- **Open interfaces only:** standard MCP server plus Anthropic's documented channels. No keystroke simulation, screen scraping or permission-bypass flags.
- **Honest:** never reports success it hasn't observed; documented vs. locally verified capabilities are tracked separately (`agentbridge capabilities list`).
- **Safe by default:** loopback-only, token-authenticated, sender identity can't be spoofed, native permission prompts untouched.
- **Guard rails:** depth limit, loop and deadlock detection, rate and size limits, emergency stop.
- **Crash-aware:** SQLite storage; after a crash, possibly-running work is flagged `needs_reconcile` and never blindly re-run.
- **Light:** about 8 MB memory idle, no CPU use.

## Honest status

| Area | Status |
|---|---|
| Daemon, routing, tasks, persistence, CLI, MCP gateway, safety limits, setup/doctor | Implemented. Tested with simulated agents (`cargo test`). Not provider evidence. |
| Claude: push into a live session via `claude/channel` | Implemented from the docs, **not verified** against a real session (research preview; needs a development flag and org permission). |
| Codex: waking an idle session | **Not verified.** Default is inbox-only; an experimental `codex queue` path is untested. |
| Real-provider acceptance tests | Not run. See [docs/SETUP_GUIDE.md](docs/SETUP_GUIDE.md). |
| Linux | Simulated tests pass (static musl build in Docker). Installer scripts not yet run. macOS untested. |
| Not built | HTTP transport, terminal dashboard, UI Automation / ConPTY fallbacks, worktree and file leases, auto-reconnect after daemon restart, `attach`/`launch` commands. |

Cancelling a task only updates the relay's record; it doesn't interrupt the other agent's current turn. Provider traffic still goes to Anthropic/OpenAI; AgentBridge itself is local and sends no telemetry.

Details: [docs/provider-capabilities.md](docs/provider-capabilities.md), [docs/STAGE_0_FEASIBILITY_REPORT.md](docs/STAGE_0_FEASIBILITY_REPORT.md).

## Security

Loopback only; random token in a per-user file; no shell strings built from message text; no permission-skipping flags. Relayed text is labelled as agent-originated, but that label is advisory: **native permission prompts remain the real control**. The channel development flag skips Anthropic's allowlist, so use it only for this local server. A process running as the same user can read the token file.

---

## For developers

### Build from source
```
cargo build --release          # target/release/agentbridge[.exe]
cargo test                     # simulated end-to-end tests
```
On Windows, if the build fails removing `.rcgu.o` files, set `CARGO_INCREMENTAL=0` and a `CARGO_TARGET_DIR` outside the synced folder.

### Build the install package

Output lands in `dist/` (not committed to git).

**Windows `.zip`** (build on Windows):
1. Install [Rust](https://rustup.rs) (default MSVC toolchain; it will prompt for the Visual Studio C++ Build Tools if missing).
2. In PowerShell, from the project folder:
   ```powershell
   powershell -ExecutionPolicy Bypass -File scripts\package.ps1
   ```
3. Result: `dist\AgentBridge-<version>-win-x64.zip` plus a `.SHA256SUMS.txt`.

**Linux `.tar.gz`** (static binary, runs on any x86-64 distro):

- *Option A, Docker (easiest, works from any OS).* Start Docker, then run from the project folder (on Windows use **Git Bash**, not PowerShell):
  ```bash
  bash scripts/package-linux.sh
  ```
- *Option B, native Linux.* Install Rust and musl tools (`sudo apt install musl-tools`), then:
  ```bash
  rustup target add x86_64-unknown-linux-musl
  bash scripts/package-linux.sh
  ```

Result: `dist/AgentBridge-<version>-linux-x64.tar.gz` plus a `.SHA256SUMS.txt`.

**Notes**
- Packages contain the program, install/uninstall scripts, a short `README.txt`, the setup guide, and the `CLAUDE.md` / `AGENTS.md` sections.
- Packages are **unsigned**; share the SHA256 so people can verify the download.
- Other CPUs (e.g. Linux arm64): build with the matching Rust `--target`.
- To change installer behaviour, edit `scripts/templates/windows/` or `scripts/templates/linux/`, then rebuild.
- The installer adds a `claude` function to your PowerShell profile (Windows) or `~/.bashrc` / `~/.zshrc` (Linux). Fish users must add `--dangerously-load-development-channels server:agentbridge` themselves.
- Data lives in `%LOCALAPPDATA%\AgentBridge` (Windows) or `~/.local/share/AgentBridge` (Linux; token file mode `0600`).

### Repository map
`src/` Rust source · `tests/` simulated end-to-end tests · `integrations/` CLAUDE.md / AGENTS.md sections · `docs/` setup guide, capability matrix, feasibility report · `scripts/` packaging scripts and installer templates · `requirements.md` original spec (working title "AgentRelay"; now AgentBridge).
