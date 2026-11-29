//! Capability registry. Documentation status and local verification status are separate fields.
//! Nothing is hardcoded as VERIFIED: verification evidence is read from `capabilities.json`
//! in the data directory, which is only written by `agentbridge capabilities record`.
use crate::store::{data_dir, now};
use serde_json::{json, Value};

/// (provider, capability, documentation_status, note)
const TABLE: &[(&str, &str, &str, &str)] = &[
    ("claude", "mcp_tool_invocation", "DOCUMENTED", "MCP servers configured via .mcp.json / `claude mcp add`."),
    ("claude", "session_resumption", "DOCUMENTED", "`claude --resume <id>`; `-p --resume` for programmatic use."),
    ("claude", "structured_cli_execution", "DOCUMENTED", "`-p --input-format stream-json --output-format stream-json`."),
    ("claude", "channel_event_delivery", "DOCUMENTED", "Research preview. MCP server declaring `experimental['claude/channel']` pushes `notifications/claude/channel`. Needs claude.ai/Console auth; Team/Enterprise orgs must enable."),
    ("claude", "custom_channel_registration", "DOCUMENTED", "Custom channels are not on the allowlist; requires interactive `--dangerously-load-development-channels server:<name>`. Ignored with -p."),
    ("claude", "idle_live_session_activation", "UNKNOWN", "Docs say events arrive in the open session and Claude 'starts responding'; idle-turn start not locally demonstrated."),
    ("claude", "visible_conversation_update", "DOCUMENTED", "Docs: inbound channel event is shown in the terminal as a one-line summary."),
    ("claude", "native_approval_preservation", "UNKNOWN", "Channel permission relay is opt-in; AgentBridge does not declare it."),
    ("claude", "busy_session_handling", "UNKNOWN", ""),
    ("claude", "automatic_result_extraction", "UNKNOWN", "Not provided by channels; AgentBridge relies on explicit relay_complete_task."),
    ("codex", "mcp_tool_invocation", "DOCUMENTED", "`[mcp_servers.*]` in ~/.codex/config.toml / `codex mcp add`."),
    ("codex", "session_discovery", "DOCUMENTED", "App Server `thread/list`, `thread/loaded/list` (present in installed schema)."),
    ("codex", "session_resumption", "DOCUMENTED", "App Server `thread/resume`; `codex resume`."),
    ("codex", "programmatic_turn_start", "DOCUMENTED", "App Server `turn/start`, `turn/steer`, `turn/interrupt` (present in installed schema)."),
    ("codex", "existing_desktop_thread_attachment", "UNKNOWN", "Not established by docs."),
    ("codex", "queue_message_to_session", "UNKNOWN", "`codex queue --thread --message [--resume]` exists in installed CLI --help; not found in the docs reviewed."),
    ("codex", "idle_live_session_activation", "UNKNOWN", ""),
    ("codex", "visible_conversation_update", "UNKNOWN", ""),
    ("codex", "native_approval_preservation", "UNKNOWN", ""),
    ("codex", "busy_session_handling", "UNKNOWN", ""),
    ("codex", "automatic_result_extraction", "UNKNOWN", "App Server emits turn lifecycle notifications; no relay adapter consumes them yet."),
];

fn evidence() -> Value {
    std::fs::read_to_string(data_dir().join("capabilities.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| json!({}))
}

/// Verification status for `provider.capability` (UNTESTED unless evidence recorded).
pub fn verification(provider: &str, cap: &str) -> Value {
    let ev = evidence();
    ev.get(format!("{provider}.{cap}"))
        .cloned()
        .unwrap_or_else(|| json!({"verification_status": "UNTESTED", "evidence": []}))
}

pub fn is_verified_live(provider: &str) -> bool {
    let v = verification(provider, "idle_live_session_activation");
    v["verification_status"] == "VERIFIED_NATIVE"
}

pub fn record(
    provider: &str,
    cap: &str,
    status: &str,
    evidence_note: &str,
    version: &str,
) -> anyhow::Result<()> {
    let mut ev = evidence();
    ev[format!("{provider}.{cap}")] = json!({
        "verification_status": status,
        "evidence": [evidence_note],
        "app_version": version,
        "verified_at": now(),
    });
    std::fs::create_dir_all(data_dir())?;
    std::fs::write(
        data_dir().join("capabilities.json"),
        serde_json::to_string_pretty(&ev)?,
    )?;
    Ok(())
}

pub fn list(provider: Option<&str>) -> Value {
    let rows: Vec<Value> = TABLE
        .iter()
        .filter(|(p, ..)| provider.map_or(true, |f| f == *p))
        .map(|(p, c, d, n)| {
            let v = verification(p, c);
            json!({
                "provider": p, "capability": c,
                "documentation_status": d,
                "verification_status": v["verification_status"],
                "evidence": v["evidence"],
                "verified_at": v.get("verified_at").cloned().unwrap_or(Value::Null),
                "notes": n,
            })
        })
        .collect();
    json!({
        "note": "Documentation status is not local verification. UNTESTED means no recorded evidence.",
        "capabilities": rows
    })
}
