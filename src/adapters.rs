//! Provider activation adapters.
//!
//! * Claude: activation happens inside the per-session MCP gateway (see mcp.rs), which emits
//!   `notifications/claude/channel`. Nothing to do here.
//! * Codex: EXPERIMENTAL `codex queue --thread <id> --message <text> --resume`. The subcommand is in the
//!   installed CLI help but is not covered by the official docs reviewed, and its effect on a visible
//!   Desktop conversation is UNTESTED. A zero exit status therefore only means "queued", never "running".
use crate::hub::Hub;
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;

const MAX_ARG: usize = 12_000;

pub async fn codex_queue(
    hub: Arc<Hub>,
    alias: String,
    inv_id: String,
    thread: String,
    text: String,
) {
    let outcome: Result<(), String> = if text.len() > MAX_ARG {
        Err(format!(
            "instruction envelope is {} bytes; codex queue argument limit is {MAX_ARG}",
            text.len()
        ))
    } else if thread.starts_with('-') {
        Err("refusing thread id that looks like a flag".into())
    } else {
        // argument vector, never a shell string: message content cannot inject commands
        let mut cmd = tokio::process::Command::new("codex");
        cmd.args(["queue", "--thread", &thread, "--message", &text, "--resume"])
            .stdin(std::process::Stdio::null())
            .kill_on_drop(true);
        match tokio::time::timeout(Duration::from_secs(60), cmd.output()).await {
            Err(_) => Err("codex queue timed out".into()),
            Ok(Err(e)) => Err(format!("could not run codex: {e}")),
            Ok(Ok(o)) if o.status.success() => Ok(()),
            Ok(Ok(o)) => Err(format!(
                "codex queue exit {:?}: {}",
                o.status.code(),
                String::from_utf8_lossy(&o.stderr)
                    .chars()
                    .take(300)
                    .collect::<String>()
            )),
        }
    };
    match outcome {
        Ok(()) => {
            let _ = hub.ack_delivery(&inv_id, true, "queued via codex queue", false);
        }
        Err(e) => {
            tracing::warn!(%alias, %e, "codex queue failed");
            let _ = hub.ack_delivery(&inv_id, false, &e, false);
            hub.db.lock().unwrap().event(
                "session.activation.failed",
                json!({"id": inv_id, "error": e}),
            );
        }
    }
}
