# AgentBridge

**Let your AI coding agents work together.** AgentBridge is a small local program that lets a Claude Code session hand a task to a Codex session (and the other way round), get the result back, and carry on, without you copying and pasting between windows.

You say, in Claude: *"Ask the Codex researcher to collect PLA material data."* Claude finds the Codex session through AgentBridge, delegates the task, and, when the result comes back, continues its own work.

Single native binary (~3 MB), written in Rust. No Docker, Node, Python or cloud service needed to run it. Windows and Linux.

> **Read this first: current status.** The relay itself is built and tested with *simulated* agents. It has **not** yet been proven against real Claude/Codex sessions, so "idle session wakes up by itself" is a goal, not a verified feature. See [Honest status](#honest-status).

---

## What makes it different

- **Cross-provider.** Claude ↔ Codex, Claude ↔ Claude, Codex ↔ Codex through one shared local daemon.
- **Built on open interfaces, not hacks.** It is a standard MCP server. For Claude it also acts as a *channel* (Anthropic's documented way to push events into a running session). For Codex it uses MCP tools plus an experimental, clearly labelled activation path. No keystroke simulation, no screen scraping, no permission-bypass flags.
- **Honest by design.** It never reports success it hasn't observed. *Documented* and *locally verified* are tracked separately per capability (`agentbridge capabilities list`). A task is `running` only when the recipient actually confirms it; delivery alone shows `delivered` / `activation unconfirmed`. If you demand a live session and activation isn't verified, you get a clear error, never a silent fallback to some other session.
- **Install once, forget it.** Sessions register themselves with no configuration. Names default to `claude:<repo-folder>` / `codex:<repo-folder>` (`-2`, `-3` for extra sessions). The daemon starts on demand.
- **Safe by default.** Loopback-only, token-authenticated; sender identity comes from the authenticated connection (can't be spoofed through tool arguments); relayed messages are labelled as coming from an agent, not the human; native permission prompts are untouched.
- **Guard-railed autonomy.** Agents can't run away: delegation depth limit, loop detection (A→B→A), circular-wait (deadlock) detection, rate limits, message size limits, per-conversation caps, project isolation, a global emergency stop, and a per-agent off switch.
- **Persistent and crash-aware.** SQLite (WAL). Pending work survives restarts. After a crash, work that may already be running is flagged `needs_reconcile` and **never blindly re-executed**.
- **Lightweight.** Measured on this PC (release build, idle, no agents): 8.4 MB working set, no CPU use over 10 s.
- **Reversible.** Setup supports dry-run, backs up every file it edits, preserves your existing MCP servers, and fully uninstalls.

## How it works

```
Claude session --stdio--> agentbridge mcp serve (also a "channel") --\
Codex  session --stdio--> agentbridge mcp serve                    ---+--> daemon (127.0.0.1 + token, SQLite)
You (CLI) --> agentbridge invoke / tasks / pause ...              ---/
```

1. Each session launches `agentbridge mcp serve` as its MCP server. It auto-starts one shared daemon per user and registers the session.
2. An agent calls `relay_list_agents` → `relay_invoke_agent`. The daemon checks permissions and limits, stores the task, and gives the recipient an *execution lease* (one active task per agent; others queue, so a busy agent is never interrupted).
3. For Claude, the gateway pushes the task into the session as a channel event. The recipient reports progress, may ask clarifying questions, then calls `relay_complete_task`.
4. The result is delivered back to the sender automatically (duplicate completions are ignored), and the lease is released for the next queued task.

Modes: **async** (default: delegate and move on, result is pushed back), **sync** (wait with a timeout and deadlock detection), **fire-and-forget**.

### Tools exposed to agents
`relay_register_agent`, `relay_list_agents`, `relay_invoke_agent`, `relay_send_message`, `relay_reply`, `relay_report_progress`, `relay_complete_task`, `relay_get_task_status`, `relay_wait_for_response`, `relay_cancel_task`, `relay_get_conversation`, `relay_get_agent_status`, `relay_get_inbox`, `relay_broadcast`, `relay_get_capabilities`.

## Honest status

| Area | Status |
|---|---|
| Daemon, registry, routing, task engine, persistence, CLI, MCP gateway, safety limits, setup/doctor | **Implemented. Tested with simulated agents** (`cargo test`, Windows). Not provider evidence. |
| Claude: push into a live session via the `claude/channel` capability | **Implemented from the documentation. NOT verified** against a real session (research preview; needs an interactive launch with a development flag, and your org must allow channels). |
| Codex: waking an idle session | **NOT verified.** Default is inbox-only. An experimental `codex queue` path exists but is untested. |
| Real-provider acceptance tests | **Not run.** Run the short test in [docs/SETUP_GUIDE.md](docs/SETUP_GUIDE.md). |
| Linux | The same 2 simulated tests **pass on Linux** (static musl build in a Docker container). The Linux installer scripts and package have **not been run yet**; no real Claude/Codex test on Linux. macOS untested. |
| Not built | Streamable-HTTP transport, terminal dashboard, UI Automation / ConPTY fallbacks, git-worktree & file leases, gateway auto-reconnect after a daemon restart, capture of results from native provider events, `attach`/`launch` commands. |

Benchmarks are limited to the single idle measurement above; latency, 20-session and 1,000-message targets are not measured. Cancelling a task only updates the relay's record; it does not interrupt the other agent's current turn. Provider traffic still goes to Anthropic/OpenAI cloud services; AgentBridge itself is local and sends no telemetry.

Details: [docs/provider-capabilities.md](docs/provider-capabilities.md), [docs/STAGE_0_FEASIBILITY_REPORT.md](docs/STAGE_0_FEASIBILITY_REPORT.md).

## Quick start

1. Get the installation file for your OS (receive one, or [build it yourself](#building-the-installation-file-windows-or-linux)) and extract it.
2. Preview, then install (per user, no admin/root):
   - Windows: `powershell -ExecutionPolicy Bypass -File install.ps1 -DryRun` then without `-DryRun`
   - Linux: `./install.sh --dry-run` then `./install.sh`
3. **Restart Codex and open a new terminal.** Sessions already open can't be hooked in; reopen them (`claude --resume`, `codex resume`) to keep history.
4. Use Claude/Codex as normal. Accept Claude's development-channel dialog when it appears.
5. Check: `agentbridge doctor`, `agentbridge agents list`.

Full walkthrough and the verification test: [docs/SETUP_GUIDE.md](docs/SETUP_GUIDE.md).

## Everyday commands
`agentbridge doctor` · `agents list|status` · `tasks list|status|cancel` · `invoke --to <alias> --instruction ...` · `send` · `conversations show` · `pause` / `resume` / `emergency-stop` · `activation <alias> on|off` · `capabilities list|record` · `logs` · `setup all|claude|codex|instructions [--dry-run|--uninstall]`

To teach agents the collaboration etiquette, merge the provided sections into your project: `agentbridge setup instructions --provider claude --file CLAUDE.md` (and `--provider codex --file AGENTS.md`). Existing files are never overwritten.

## Build from source
```
cargo build --release          # target/release/agentbridge[.exe]
cargo test                     # simulated end-to-end tests (not provider evidence)
```
On Windows, if the build fails removing `.rcgu.o` files, set `CARGO_INCREMENTAL=0` and a `CARGO_TARGET_DIR` outside the synced folder.

## Building the installation file (Windows or Linux)

An "installation file" is a zip (Windows) or tar.gz (Linux) containing the program plus an installer script. You build it from this repository; the output lands in `dist/` (not committed to git).

### Windows package (`.zip`)
Build on a Windows PC.

1. Install [Rust](https://rustup.rs) (the default MSVC toolchain; it will ask you to install the Visual Studio C++ Build Tools if missing).
2. Open PowerShell in the project folder and run:
   ```powershell
   powershell -ExecutionPolicy Bypass -File scripts\package.ps1
   ```
3. Result: `dist\AgentBridge-<version>-win-x64.zip` and a `.SHA256SUMS.txt` next to it.
4. Share the zip. The recipient extracts it and runs `install.ps1` (see [Quick start](#quick-start)).

### Linux package (`.tar.gz`)
Build on Linux, or on Windows/macOS with Docker. The result is a static binary that runs on any x86-64 Linux distribution.

**Option A: with Docker (works from Windows, macOS or Linux; easiest)**
1. Install and start Docker (Docker Desktop on Windows/macOS).
2. Run from the project folder (on Windows use **Git Bash**, not PowerShell, because PowerShell's `bash` is WSL):
   ```bash
   bash scripts/package-linux.sh
   ```
   The first run downloads the `rust` image and takes a few minutes.

**Option B: natively on Linux (no Docker)**
1. Install Rust (`curl https://sh.rustup.rs -sSf | sh`) and the musl tools: `sudo apt install musl-tools` (Debian/Ubuntu) or your distro's equivalent.
2. Add the target and build the package:
   ```bash
   rustup target add x86_64-unknown-linux-musl
   bash scripts/package-linux.sh
   ```

Result for both options: `dist/AgentBridge-<version>-linux-x64.tar.gz` plus `.SHA256SUMS.txt`. The recipient runs `tar xzf <file>`, then `./install.sh` (see [Quick start](#quick-start)).

### Good to know
- Both packages contain: the program, `install` and `uninstall` scripts, a short `README.txt`, the setup guide, and the `CLAUDE.md` / `AGENTS.md` sections.
- The packages are **unsigned**; share the SHA256 so people can verify the download.
- Other CPU types (for example Linux arm64): build with the matching Rust `--target` and reuse the Linux templates.
- To change what the installers do, edit the templates in `scripts/templates/windows/` and `scripts/templates/linux/`, then rebuild.
- Windows installs add a `claude` function to your PowerShell profile; Linux installs add it to `~/.bashrc` / `~/.zshrc` (fish users add `--dangerously-load-development-channels server:agentbridge` themselves). Data lives in `%LOCALAPPDATA%\AgentBridge` or `~/.local/share/AgentBridge`; on Linux the token file is mode `0600`.

## Security
Loopback only; random token in a per-user file; no shell strings are built from message text; no permission-skipping flags are used. Relayed text is labelled as agent-originated, but that label is advisory to the model: **native permission prompts remain the real control**. The channel development flag skips Anthropic's allowlist, so use it only for this local server. A process running as the same user can read the token file.

## Troubleshooting
- `daemon not running`: `agentbridge daemon start` (normally automatic).
- Nothing reaches Claude: launched interactively through the wrapper (new terminal)? `/mcp` shows `agentbridge` connected? Org allows channels?
- `ALIAS_IN_USE`: another live session has that name. `CROSS_PROJECT_FORBIDDEN`: sessions are in different git repos; register with the same project.
- After `daemon restart`, restart running sessions (no auto-reconnect yet).

## Repository map
`src/` Rust source · `tests/` simulated end-to-end tests · `integrations/` CLAUDE.md / AGENTS.md sections · `docs/` setup guide, capability matrix, feasibility report · `scripts/` packaging scripts and installer templates · `requirements.md` the original specification (it uses the working title "AgentRelay"; the project is now called AgentBridge).
