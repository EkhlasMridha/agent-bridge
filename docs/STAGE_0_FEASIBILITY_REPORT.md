# Stage 0 — Feasibility report (partial)

Date: 2026-11-29. **Status: INCOMPLETE.** Steps 1–2 done; Steps 3–5 (real-provider proofs of concept) were **not executed** — they need interactive Claude/Codex Desktop sessions and a human to accept the development-channel dialog. No real-provider result is claimed anywhere in this repository.

## 1. Documented capabilities
- Claude Code Channels: an MCP server declaring `experimental['claude/channel']` emits `notifications/claude/channel {content, meta}`; Claude receives it as a `<channel source=… >` event in the open session; two-way via normal MCP tools (docs: channels, channels-reference).
- Custom channels are not allowlisted in the research preview → `--dangerously-load-development-channels server:<name>`, interactive only. Org policy `channelsEnabled` still applies.
- Codex App Server protocol (installed 0.169.0 schema): `thread/list|loaded/list|read|resume|inject_items`, `turn/start|steer|interrupt`.

## 2. Locally verified capabilities
Environment only (not behaviour): tool versions above; app-server schema methods exist; managed app-server socket refused connections; `codex queue` and `claude --bg/agents/attach/logs` exist in `--help`.
Relay logic verified with **simulated** clients (`cargo test`, 1 test, passing): routing by alias, delivery→confirmation distinction, lease/busy queue, clarification round-trip, result push + duplicate suppression, idempotency, loop/cross-project/forbidden guards, emergency stop, unauthenticated-client rejection, alias-impersonation rejection, state persistence across daemon restart. This is **not** provider evidence.

## 3. Desired but unverified
Everything in README §"Not verified": idle activation of Claude/Codex, visible-session update, approvals, auto result capture from native events, auth reuse.

## 4. Unsupported / unknown
No supported route to push into an *existing Codex Desktop* conversation is established. `codex queue` is undocumented in what I reviewed. Whether `claude` 2.1.332 accepts the channel flags is unconfirmed (absent from `--help`).

## 5/6. Successful / failed integration approaches
None demonstrated against real providers yet.

## 7. Recommended architecture (hypothesis to be tested)
- **Claude → live session:** AgentBridge's MCP gateway *is* the channel (`claude/channel` capability). Highest-priority candidate.
- **Codex:** (a) test whether Desktop honours `codex queue … --resume`; (b) test App Server `turn/start` against a *relay-managed* thread; (c) only then consider UI Automation. Until one is verified, Codex agents are **messaging-only/inbox** for incoming work (they can still *send* work and receive results via `relay_wait_for_response`).
Expected gate if tests fail on Codex: **Gate B (mixed)** — Claude live, Codex resumed/managed.

## 8. Blockers
1. Need interactive run of Claude with the dev-channel flag (user-driven dialog).
2. Need a Codex Desktop thread id and a safe way to observe visible-conversation updates.
3. Channel availability depends on account/org eligibility (unknown).

## 9. Required configuration
`agentbridge setup claude|codex` (dry-run available); per-session `AGENTBRIDGE_ALIAS`; Claude launched with `--dangerously-load-development-channels server:agentbridge`.

## 10. Security implications
Channel flag skips an Anthropic allowlist; use only with this local server. Daemon: loopback + random token in a user-profile file; sender identity bound to the connection, not arguments; relay messages are labelled as agent-originated. No native-approval bypass flags are used anywhere. Cooperative only: a local process running as the same user can read the token file.

## 11. Integration mode per provider (current)
Claude gateway: declared `native_live_session`, **activation_verified=false**. Codex: `messaging_only` (default) or `resumed_session` (experimental `codex-queue`), unverified.

## 12. Final feasibility assessment
**Undetermined.** The Claude path is plausible by documentation; the Codex path is open. Proceed to Steps 3–4 manually before investing in Stages 2+ (Gate D discipline).
