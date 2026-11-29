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

/// Queue `text` onto a Codex thread. `Ok` only means "queued", never "running".
async fn run_queue(thread: &str, text: &str) -> Result<(), String> {
    if text.len() > MAX_ARG {
        Err(format!(
            "message is {} bytes; codex queue argument limit is {MAX_ARG}",
            text.len()
        ))
    } else if thread.starts_with('-') {
        Err("refusing thread id that looks like a flag".into())
    } else {
        // argument vector, never a shell string: message content cannot inject commands
        // override for non-standard installs (and so tests never touch a real Codex)
        let bin = std::env::var("AGENTBRIDGE_CODEX_BIN").unwrap_or_else(|_| "codex".into());
        let mut cmd = tokio::process::Command::new(bin);
        cmd.args(["queue", "--thread", thread, "--message", text, "--resume"])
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
    }
}

pub async fn codex_queue(
    hub: Arc<Hub>,
    alias: String,
    inv_id: String,
    thread: String,
    text: String,
) {
    match run_queue(&thread, &text).await {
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

/// Wake a Codex thread for a reply / clarification. On failure the message simply stays in the
/// recipient's inbox (`delivered=false`), so nothing is lost and nothing is claimed as delivered.
pub async fn codex_wake_message(
    hub: Arc<Hub>,
    alias: String,
    msg_id: String,
    thread: String,
    text: String,
) {
    let outcome = run_queue(&thread, &text).await;
    let db = hub.db.lock().unwrap();
    match outcome {
        Ok(()) => {
            if let Some(mut m) = db.get_msg(&msg_id) {
                m["delivered"] = json!(true);
                m["delivery_via"] = json!("codex_queue");
                let _ = db.put_msg(&m);
            }
            db.event(
                "message.delivered",
                json!({"id": msg_id, "to": alias, "how": "codex_queue"}),
            );
        }
        Err(e) => {
            tracing::warn!(%alias, %e, "codex message wake failed");
            db.event(
                "message.wake_failed",
                json!({"id": msg_id, "to": alias, "error": e}),
            );
        }
    }
}
