//! Daemon core: registry, router, invocation engine, safety limits.
use crate::caps;
use crate::store::{new_id, now, Store};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::{mpsc, Notify};

pub const MAX_TEXT: usize = 64 * 1024;
const MAX_DEPTH: i64 = 3;
const MAX_QUEUED_PER_AGENT: i64 = 100;
const MAX_MSGS_PER_CONV: i64 = 200;
const MAX_HOPS: i64 = 20;
const WAKES_PER_MIN: usize = 6;
const RATE_PER_MIN: usize = 60;

pub struct RErr {
    pub code: &'static str,
    pub msg: String,
    pub extra: Value,
}
pub fn err<T>(code: &'static str, msg: impl Into<String>) -> Result<T, RErr> {
    Err(RErr {
        code,
        msg: msg.into(),
        extra: Value::Null,
    })
}
type R = Result<Value, RErr>;

pub struct Conn {
    pub id: u64,
    pub tx: mpsc::UnboundedSender<Value>,
}

pub struct Hub {
    pub db: Mutex<Store>,
    pub conns: Mutex<HashMap<String, Conn>>,
    /// alias -> invocation id it is synchronously waiting on
    pub waiting: Mutex<HashMap<String, String>>,
    notifiers: Mutex<HashMap<String, Arc<Notify>>>,
    rate: Mutex<HashMap<String, Vec<std::time::Instant>>>,
    pub shutdown: Notify,
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("")
}
fn terminal(st: &str) -> bool {
    matches!(st, "completed" | "failed" | "cancelled" | "expired")
}
fn active(st: &str) -> bool {
    matches!(
        st,
        "dispatched" | "delivered" | "running" | "waiting_for_response"
    )
}

impl Hub {
    pub fn new(store: Store) -> Arc<Self> {
        let h = Arc::new(Hub {
            db: Mutex::new(store),
            conns: Mutex::new(HashMap::new()),
            waiting: Mutex::new(HashMap::new()),
            notifiers: Mutex::new(HashMap::new()),
            rate: Mutex::new(HashMap::new()),
            shutdown: Notify::new(),
        });
        h.recover();
        h
    }

    /// Crash recovery. Never re-executes: only un-acked pushes go back to the queue
    /// (they were never confirmed delivered). delivered/running stay as-is and are flagged.
    fn recover(&self) {
        let db = self.db.lock().unwrap();
        for mut inv in db.invs_where(
            "status IN ('dispatched','delivered','running','waiting_for_response')",
            &[],
        ) {
            let st = s(&inv, "status").to_string();
            if st == "dispatched" {
                inv["status"] = json!("queued");
                inv["delivery_status"] = json!("pending");
                let _ = db.put_inv(&inv);
            } else {
                inv["needs_reconcile"] = json!(true);
                let _ = db.put_inv(&inv);
            }
        }
        for mut a in db.all_agents() {
            a["state"] = json!("OFFLINE");
            let _ = db.put_agent(&a);
        }
        db.event("daemon.recovered", json!({}));
    }

    fn notifier(&self, id: &str) -> Arc<Notify> {
        self.notifiers
            .lock()
            .unwrap()
            .entry(id.to_string())
            .or_insert_with(|| Arc::new(Notify::new()))
            .clone()
    }

    fn push(&self, alias: &str, v: Value) -> bool {
        self.conns
            .lock()
            .unwrap()
            .get(alias)
            .map(|c| c.tx.send(v).is_ok())
            .unwrap_or(false)
    }

    /// Effective autonomy for a recipient: its own override, else the global default, else `auto`.
    /// `auto` = agents hand work to each other with no human step; `ask` = tasks wait for a human release.
    fn autonomy_for(db: &Store, agent: &Value) -> &'static str {
        let pick = |v: &str| match v {
            "ask" => Some("ask"),
            "auto" => Some("auto"),
            _ => None,
        };
        pick(s(agent, "autonomy"))
            .or_else(|| pick(db.kv_get("autonomy").as_deref().unwrap_or("")))
            .unwrap_or("auto")
    }

    fn paused(&self) -> Option<String> {
        let db = self.db.lock().unwrap();
        if db.kv_get("emergency_stop").as_deref() == Some("1") {
            return Some("EMERGENCY_STOP".into());
        }
        if db.kv_get("paused").as_deref() == Some("1") {
            return Some("PAUSED".into());
        }
        None
    }

    pub fn disconnect(self: &Arc<Self>, alias: &str, conn_id: u64) {
        {
            let mut c = self.conns.lock().unwrap();
            if c.get(alias).map(|x| x.id) != Some(conn_id) {
                return;
            }
            c.remove(alias);
        }
        self.waiting.lock().unwrap().remove(alias);
        let db = self.db.lock().unwrap();
        if let Some(mut a) = db.get_agent(alias) {
            a["state"] = json!("DISCONNECTED");
            let _ = db.put_agent(&a);
        }
        // pushed-but-unacked work was never confirmed: requeue for the next connection
        for mut inv in db.invs_where("recipient=?1 AND status='dispatched'", &[&alias]) {
            inv["status"] = json!("queued");
            inv["delivery_status"] = json!("pending");
            let _ = db.put_inv(&inv);
        }
        db.event("agent.disconnected", json!({"alias": alias}));
    }

    // ---------------------------------------------------------------- registry
    pub fn register(
        self: &Arc<Self>,
        p: &Value,
        tx: mpsc::UnboundedSender<Value>,
        conn_id: u64,
    ) -> R {
        let alias = s(p, "alias").to_string();
        let provider = s(p, "provider").to_string();
        let valid = alias.split_once(':').map_or(false, |(pre, name)| {
            pre == provider
                && !name.is_empty()
                && name.len() <= 64
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
        });
        if !valid || !matches!(provider.as_str(), "claude" | "codex") {
            return err(
                "INVALID_ALIAS",
                "alias must be '<provider>:<name>' with provider claude|codex, name [A-Za-z0-9._-]",
            );
        }
        if self
            .conns
            .lock()
            .unwrap()
            .get(&alias)
            .is_some_and(|c| c.id != conn_id)
        {
            return err(
                "ALIAS_IN_USE",
                format!("{alias} is currently held by a live connection"),
            );
        }
        let native = s(p, "native_session_id");
        let channel = p.get("channel").and_then(|v| v.as_bool()).unwrap_or(false);
        let activation = match s(p, "activation") {
            "" => {
                if channel {
                    "channel"
                } else {
                    "none"
                }
            }
            x => x,
        };
        if !matches!(activation, "channel" | "codex-queue" | "none") {
            return err(
                "INVALID_ACTIVATION",
                "activation must be channel|codex-queue|none",
            );
        }
        if activation == "codex-queue" && (provider != "codex" || native.is_empty()) {
            return err(
                "INVALID_ACTIVATION",
                "codex-queue needs provider codex and a native_session_id (thread id or name)",
            );
        }
        let integration = match activation {
            "channel" => "native_live_session",
            "codex-queue" => "resumed_session",
            _ => "messaging_only",
        };
        let agent;
        {
            let db = self.db.lock().unwrap();
            let prev = db.get_agent(&alias);
            if let Some(pv) = &prev {
                let pn = s(pv, "native_session_id");
                let auto = p
                    .get("auto_alias")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                if !auto && !pn.is_empty() && !native.is_empty() && pn != native {
                    return err(
                        "ALIAS_COLLISION",
                        format!("{alias} is bound to a different native session"),
                    );
                }
            }
            agent = json!({
                "agent_id": prev.as_ref().map(|v| s(v, "agent_id").to_string()).unwrap_or_else(|| new_id("agent")),
                "alias": alias, "provider": provider,
                "client": s(p, "client"),
                "native_session_id": if native.is_empty() { prev.as_ref().map(|v| s(v,"native_session_id").to_string()).unwrap_or_default() } else { native.to_string() },
                "workspace": s(p, "workspace"), "project": s(p, "project"), "role": s(p, "role"),
                "capabilities": p.get("capabilities").cloned().unwrap_or(json!([])),
                "integration_mode": integration,
                "activation": activation,
                "activation_verified": caps::is_verified_live(&provider) && activation == "channel",
                "auto_activate": prev.as_ref().and_then(|v| v["auto_activate"].as_bool()).unwrap_or(true),
                "pid": p.get("pid").cloned().unwrap_or(Value::Null),
                "state": "IDLE", "last_heartbeat": now(), "last_activity": now(),
            });
            db.put_agent(&agent).map_err(|e| RErr {
                code: "STORE",
                msg: e.to_string(),
                extra: Value::Null,
            })?;
            db.event(
                "agent.registered",
                json!({"alias": alias, "integration_mode": integration}),
            );
        }
        self.conns
            .lock()
            .unwrap()
            .insert(alias.clone(), Conn { id: conn_id, tx });
        // replay anything pending for this alias (recovery after restart/reconnect)
        self.dispatch(&alias);
        Ok(json!({"agent": agent,
                  "activation_verified": agent["activation_verified"],
                  "warning": if agent["activation_verified"] == true { Value::Null }
                             else { json!("Automatic activation for this session has not been locally verified (see `agentbridge capabilities list`).") }}))
    }

    pub fn list(&self, p: &Value) -> R {
        // refresh discovered Codex threads unless the caller opts out or filters to other providers
        let want_codex = matches!(s(p, "provider"), "" | "codex");
        if want_codex && p.get("discover").and_then(|v| v.as_bool()) != Some(false) {
            let mut seen = std::collections::HashSet::new();
            for t in crate::discover::codex_threads() {
                // one entry per distinct name (newest thread); keeps the list readable
                if seen.insert(crate::mcp::slug(&t.name)) {
                    let _ = self.upsert_discovered(&t);
                }
            }
        }
        let live: Vec<String> = self.conns.lock().unwrap().keys().cloned().collect();
        let db = self.db.lock().unwrap();
        let out: Vec<Value> = db
            .all_agents()
            .into_iter()
            .filter(|a| {
                let eq = |k: &str| s(p, k).is_empty() || s(a, k) == s(p, k);
                let cap_ok = s(p, "capability").is_empty()
                    || a["capabilities"].as_array().map_or(false, |c| {
                        c.iter().any(|x| x.as_str() == Some(s(p, "capability")))
                    });
                let avail_ok = p
                    .get("available")
                    .and_then(|v| v.as_bool())
                    .map_or(true, |w| w == live.contains(&s(a, "alias").to_string()));
                let act_ok = p
                    .get("auto_activation")
                    .and_then(|v| v.as_bool())
                    .map_or(true, |w| w == (s(a, "activation") != "none"));
                eq("provider")
                    && eq("role")
                    && eq("project")
                    && eq("workspace")
                    && eq("integration_mode")
                    && cap_ok
                    && avail_ok
                    && act_ok
            })
            .map(|mut a| {
                a["connected"] = json!(live.contains(&s(&a, "alias").to_string()));
                a
            })
            .collect();
        Ok(json!({"agents": out}))
    }

    pub fn agent_status(&self, alias: &str) -> R {
        let live = self.conns.lock().unwrap().contains_key(alias);
        let db = self.db.lock().unwrap();
        let Some(mut a) = db.get_agent(alias) else {
            return err("UNKNOWN_AGENT", format!("no agent {alias}"));
        };
        a["connected"] = json!(live);
        a["active_invocations"] = json!(db.invs_where("recipient=?1 AND status IN ('dispatched','delivered','running','waiting_for_response')", &[&alias]).len());
        a["queued_invocations"] = json!(db
            .invs_where("recipient=?1 AND status='queued'", &[&alias])
            .len());
        let p = s(&a, "provider").to_string();
        a["capability_verification"] = caps::verification(&p, "idle_live_session_activation");
        Ok(a)
    }

    fn resolve(&self, name: &str) -> Result<Value, RErr> {
        let known = self.resolve_registered(name);
        match known {
            Err(RErr {
                code: "UNKNOWN_AGENT",
                ..
            }) => {}
            other => return other,
        }
        // not registered: look for a Codex thread by id or name (Desktop and CLI sessions alike)
        let threads = crate::discover::codex_threads();
        match crate::discover::match_thread(&threads, name) {
            Ok(t) => self.upsert_discovered(t),
            Err(cands) => Err(RErr {
                code: "UNKNOWN_AGENT",
                msg: format!("no registered agent or Codex session matches '{name}'"),
                extra: json!({"similar_codex_sessions": cands}),
            }),
        }
    }

    /// Persist (or refresh) an offline agent for a discovered Codex thread.
    fn upsert_discovered(&self, t: &crate::discover::Thread) -> Result<Value, RErr> {
        let db = self.db.lock().unwrap();
        let clash = |alias: &str| {
            db.get_agent(alias)
                .is_some_and(|a| s(&a, "native_session_id") != t.id)
        };
        let alias = crate::discover::alias_for(t, clash(&crate::discover::alias_for(t, false)));
        let prev = db.get_agent(&alias);
        let agent = json!({
            "agent_id": prev.as_ref().map(|v| s(v, "agent_id").to_string()).unwrap_or_else(|| new_id("agent")),
            "alias": alias, "provider": "codex", "client": "discovered",
            "native_session_id": t.id, "thread_name": t.name,
            "workspace": "", "project": "", "role": "",
            "capabilities": [], "discovered": true,
            "integration_mode": "resumed_session", "activation": "codex-queue",
            "activation_verified": false,
            "auto_activate": prev.as_ref().and_then(|v| v["auto_activate"].as_bool()).unwrap_or(true),
            "pid": Value::Null, "state": "DISCOVERED",
            "last_heartbeat": prev.as_ref().map(|v| s(v, "last_heartbeat").to_string()).unwrap_or_else(now),
            "last_activity": t.updated_at,
        });
        db.put_agent(&agent).map_err(|e| RErr {
            code: "STORE",
            msg: e.to_string(),
            extra: Value::Null,
        })?;
        Ok(agent)
    }

    fn resolve_registered(&self, name: &str) -> Result<Value, RErr> {
        let db = self.db.lock().unwrap();
        if let Some(a) = db.get_agent(name) {
            return Ok(a);
        }
        let all = db.all_agents();
        let hits: Vec<&Value> = all
            .iter()
            .filter(|a| s(a, "role") == name || s(a, "alias").split(':').nth(1) == Some(name))
            .collect();
        match hits.len() {
            0 => err(
                "UNKNOWN_AGENT",
                format!("no registered agent matches '{name}'"),
            ),
            1 => Ok(hits[0].clone()),
            _ => Err(RErr {
                code: "AMBIGUOUS_RECIPIENT",
                msg: format!("'{name}' matches several agents; use the full alias"),
                extra: json!({"candidates": hits.iter().map(|a| s(a, "alias")).collect::<Vec<_>>()}),
            }),
        }
    }

    fn rate_ok(&self, who: &str) -> bool {
        let mut r = self.rate.lock().unwrap();
        let v = r.entry(who.to_string()).or_default();
        let cutoff = std::time::Instant::now() - std::time::Duration::from_secs(60);
        v.retain(|t| *t > cutoff);
        if v.len() >= RATE_PER_MIN {
            return false;
        }
        v.push(std::time::Instant::now());
        true
    }

    /// Separate, tighter budget for waking an offline Codex thread (each wake starts a model turn).
    fn wake_ok(&self, alias: &str) -> bool {
        let mut r = self.rate.lock().unwrap();
        let v = r.entry(format!("wake:{alias}")).or_default();
        let cutoff = std::time::Instant::now() - std::time::Duration::from_secs(60);
        v.retain(|t| *t > cutoff);
        if v.len() >= WAKES_PER_MIN {
            return false;
        }
        v.push(std::time::Instant::now());
        true
    }

    /// Start the Codex-queue wake for a stored message. Never blocks; failure leaves it in the inbox.
    fn spawn_codex_message(self: &Arc<Self>, msg_id: &str, rcpt: &Value, text: String) {
        let hub = self.clone();
        let (alias, thread, id) = (
            s(rcpt, "alias").to_string(),
            s(rcpt, "native_session_id").to_string(),
            msg_id.to_string(),
        );
        tokio::spawn(async move {
            crate::adapters::codex_wake_message(hub, alias, id, thread, text).await
        });
    }

    // -------------------------------------------------------------- invocation
    pub fn invoke(self: &Arc<Self>, sender: &str, p: &Value) -> R {
        if let Some(why) = self.paused() {
            return err("PAUSED", format!("automatic execution is stopped ({why})"));
        }
        let instruction = s(p, "instruction");
        if instruction.trim().is_empty() {
            return err("INVALID_INPUT", "instruction is required");
        }
        if instruction.len() + p.get("context").map_or(0, |c| c.to_string().len()) > MAX_TEXT {
            return err(
                "MESSAGE_TOO_LARGE",
                format!("instruction+context exceeds {MAX_TEXT} bytes"),
            );
        }
        if !self.rate_ok(sender) {
            return err("RATE_LIMITED", "too many invocations in the last minute");
        }
        let rcpt = self.resolve(s(p, "recipient"))?;
        let ralias = s(&rcpt, "alias").to_string();
        if ralias == sender {
            return err("LOOP_DETECTED", "an agent cannot invoke itself");
        }
        let exec = p.get("execution").cloned().unwrap_or(json!({}));
        let mode = exec
            .get("mode")
            .and_then(|v| v.as_str())
            .unwrap_or("async")
            .to_string();
        if !matches!(mode.as_str(), "async" | "sync" | "fire_and_forget") {
            return err(
                "INVALID_INPUT",
                "execution.mode must be async|sync|fire_and_forget",
            );
        }
        let flag = |k: &str, d: bool| exec.get(k).and_then(|v| v.as_bool()).unwrap_or(d);
        let auto_activate = flag("auto_activate", true);
        let require_live = flag("require_live_session", false);

        let db = self.db.lock().unwrap();
        let sender_agent = db.get_agent(sender);
        if let Some(sa) = &sender_agent {
            let (sp, rp) = (s(sa, "project"), s(&rcpt, "project"));
            if !sp.is_empty() && !rp.is_empty() && sp != rp {
                return err(
                    "CROSS_PROJECT_FORBIDDEN",
                    format!("{sender} (project {sp}) may not invoke {ralias} (project {rp})"),
                );
            }
        }
        if let Some(k) = p.get("idempotency_key").and_then(|v| v.as_str()) {
            if let Some(existing) = db.find_inv_by_idem(sender, k) {
                return Ok(json!({"duplicate": true, "invocation": view(&existing)}));
            }
        }
        // delegation chain: parent = explicit or the sender's current active invocation
        let parent_id = p
            .get("parent_invocation_id")
            .and_then(|v| v.as_str())
            .map(String::from)
            .or_else(|| {
                db.invs_where(
                    "recipient=?1 AND status IN ('delivered','running','waiting_for_response')",
                    &[&sender],
                )
                .first()
                .map(|i| s(i, "invocation_id").to_string())
            });
        let (mut depth, mut chain) = (0i64, vec![sender.to_string()]);
        let mut cur = parent_id.clone();
        let mut conv = new_id("conv");
        while let Some(pid) = cur {
            let Some(pi) = db.get_inv(&pid) else { break };
            if depth == 0 {
                conv = s(&pi, "conversation_id").to_string();
            }
            depth += 1;
            chain.push(s(&pi, "sender").to_string());
            cur = pi
                .get("parent_invocation_id")
                .and_then(|v| v.as_str())
                .map(String::from);
            if depth > 16 {
                break;
            }
        }
        if chain.contains(&ralias) {
            return Err(RErr {
                code: "LOOP_DETECTED",
                msg: format!("{ralias} is already in this delegation chain"),
                extra: json!({"chain": chain}),
            });
        }
        if depth >= MAX_DEPTH {
            return err(
                "DELEGATION_DEPTH_EXCEEDED",
                format!("delegation depth limit {MAX_DEPTH} reached"),
            );
        }
        if db
            .invs_where("recipient=?1 AND status='queued'", &[&ralias])
            .len() as i64
            >= MAX_QUEUED_PER_AGENT
        {
            return err(
                "QUEUE_FULL",
                format!("{ralias} already has {MAX_QUEUED_PER_AGENT} queued invocations"),
            );
        }
        if require_live {
            let verified = s(&rcpt, "integration_mode") == "native_live_session"
                && rcpt["activation_verified"] == true;
            if !verified {
                return Err(RErr {
                    code: "LIVE_SESSION_ACTIVATION_UNAVAILABLE",
                    msg:
                        "Automatic activation of the requested live session has not been verified."
                            .into(),
                    extra: json!({"recipient_integration_mode": rcpt["integration_mode"],
                                  "available_alternatives": ["resumed_session", "relay_managed_session", "messaging_only"]}),
                });
            }
        }
        let id = new_id("inv");
        let hold = Self::autonomy_for(&db, &rcpt) == "ask";
        let inv = json!({
            "protocol_version": "1.0",
            "invocation_id": id, "conversation_id": conv, "task_id": new_id("task"),
            // secret handed only to the recipient (via the envelope); never included in view()
            "report_key": uuid::Uuid::new_v4().simple().to_string(),
            "parent_invocation_id": parent_id, "depth": depth,
            "sender": sender,
            "origin": if sender_agent.is_some() { "agent" } else { "human_cli" },
            "recipient": ralias,
            "instruction": instruction,
            "context": p.get("context").cloned().unwrap_or(json!({})),
            "execution": {"mode": mode, "auto_activate": auto_activate, "require_live_session": require_live,
                          "return_result": flag("return_result", true),
                          "resume_sender_on_completion": flag("resume_sender_on_completion", mode == "async")},
            "idempotency_key": p.get("idempotency_key").cloned().unwrap_or(Value::Null),
            // human-in-the-loop: in `ask` autonomy the task waits until `agentbridge release <id>`
            "hold": hold,
            "status": "queued", "delivery_status": "pending",
            "activation_status": if hold { "awaiting_approval" } else { "queued" },
            "integration_mode": rcpt["integration_mode"],
            "activation_verified": rcpt["activation_verified"],
            "created_at": now(), "updated_at": now(), "expires_at": Value::Null,
            "attempt": 0, "max_attempts": 3, "history": [{"ts": now(), "event": "invocation.created"}],
        });
        let _ = db.put_msg(&json!({"message_id": new_id("msg"), "conversation_id": conv, "invocation_id": id,
            "sender": sender, "recipient": ralias, "type": "task_assignment", "payload": {"instruction": instruction},
            "created_at": now(), "delivered": true}));
        db.put_inv(&inv).map_err(|e| RErr {
            code: "STORE",
            msg: e.to_string(),
            extra: Value::Null,
        })?;
        db.event(
            "invocation.created",
            json!({"id": id, "from": sender, "to": ralias}),
        );
        drop(db);
        self.dispatch(&ralias);
        let cur = self.db.lock().unwrap().get_inv(&id).unwrap_or(inv);
        Ok(view(&cur))
    }

    /// Deliver the oldest queued invocation if the recipient has nothing active (execution lease).
    pub fn dispatch(self: &Arc<Self>, alias: &str) {
        if self.paused().is_some() {
            return;
        }
        let (agent, mut inv) = {
            let db = self.db.lock().unwrap();
            let Some(agent) = db.get_agent(alias) else {
                return;
            };
            if !agent["auto_activate"].as_bool().unwrap_or(true) {
                return;
            }
            if !db.invs_where("recipient=?1 AND status IN ('dispatched','delivered','running','waiting_for_response')", &[&alias]).is_empty() {
                return; // lease held
            }
            let mut q = db.invs_where("recipient=?1 AND status='queued'", &[&alias]);
            q.sort_by(|a, b| s(a, "created_at").cmp(s(b, "created_at")));
            let Some(inv) = q
                .into_iter()
                .find(|i| i["execution"]["auto_activate"] != false && i["hold"] != true)
            else {
                return;
            };
            (agent, inv)
        };
        let text = envelope(&inv);
        let activation = s(&agent, "activation").to_string();
        let note = |inv: &mut Value, ev: &str| {
            inv["updated_at"] = json!(now());
            if let Some(h) = inv["history"].as_array_mut() {
                h.push(json!({"ts": now(), "event": ev}));
            }
        };
        if activation == "channel" {
            let sent = self.push(alias, json!({"push": "deliver", "invocation_id": s(&inv, "invocation_id"),
                "conversation_id": s(&inv, "conversation_id"), "from": s(&inv, "sender"), "text": text}));
            if sent {
                inv["status"] = json!("dispatched");
                inv["delivery_status"] = json!("pushed");
                inv["activation_status"] = json!("requested");
                note(&mut inv, "session.activation.requested");
            } else {
                inv["activation_status"] = json!("recipient_offline");
            }
        } else if activation == "codex-queue" {
            inv["status"] = json!("dispatched");
            inv["activation_status"] = json!("requested");
            note(&mut inv, "session.activation.requested");
            let hub = self.clone();
            let (id, thread) = (
                s(&inv, "invocation_id").to_string(),
                s(&agent, "native_session_id").to_string(),
            );
            let alias = alias.to_string();
            let msg = text.clone();
            tokio::spawn(
                async move { crate::adapters::codex_queue(hub, alias, id, thread, msg).await },
            );
        } else {
            inv["activation_status"] = json!("unavailable_messaging_only");
            // stays queued; recipient retrieves via relay_get_inbox
        }
        let db = self.db.lock().unwrap();
        let _ = db.put_inv(&inv);
        db.event(
            "session.activation.requested",
            json!({"id": s(&inv, "invocation_id"), "to": alias, "activation": activation}),
        );
    }

    pub fn ack_delivery(
        self: &Arc<Self>,
        id: &str,
        ok: bool,
        detail: &str,
        confirmed_running: bool,
    ) -> R {
        let db = self.db.lock().unwrap();
        let Some(mut inv) = db.get_inv(id) else {
            return err("UNKNOWN_INVOCATION", id.to_string());
        };
        if s(&inv, "status") != "dispatched" {
            return Ok(view(&inv)); // duplicate ack
        }
        if ok {
            inv["status"] = json!(if confirmed_running {
                "running"
            } else {
                "delivered"
            });
            inv["delivery_status"] = json!("delivered");
            // delivery is NOT proof of execution
            inv["activation_status"] = json!(if confirmed_running {
                "confirmed"
            } else {
                "unconfirmed"
            });
        } else {
            inv["status"] = json!("queued");
            inv["delivery_status"] = json!("failed");
            inv["activation_status"] = json!("failed");
            inv["attempt"] = json!(inv["attempt"].as_i64().unwrap_or(0) + 1);
            inv["last_error"] = json!(detail);
            if inv["attempt"].as_i64().unwrap_or(0) >= inv["max_attempts"].as_i64().unwrap_or(3) {
                inv["status"] = json!("failed");
                inv["error"] = json!({"code": "DELIVERY_FAILED", "message": detail});
            }
        }
        inv["updated_at"] = json!(now());
        let _ = db.put_inv(&inv);
        db.event(
            if ok {
                "message.delivered"
            } else {
                "message.failed"
            },
            json!({"id": id, "detail": detail}),
        );
        Ok(view(&inv))
    }

    fn actor_ok(inv: &Value, who: &str, recipient_side: bool) -> bool {
        who == "human:cli"
            || who
                == s(
                    inv,
                    if recipient_side {
                        "recipient"
                    } else {
                        "sender"
                    },
                )
    }

    /// True when the caller presented the invocation's secret `report_key` (non-empty, exact match).
    fn key_ok(inv: &Value, p: &Value) -> bool {
        let (want, got) = (s(inv, "report_key"), s(p, "report_key"));
        !want.is_empty()
            && want.len() == got.len()
            && want
                .bytes()
                .zip(got.bytes())
                .fold(0u8, |d, (a, b)| d | (a ^ b))
                == 0
    }

    /// Recipient check. A live Codex session may also answer for a *discovered* Codex thread (its own
    /// MCP gateway registers under a different alias, e.g. `codex:codex`), but only if it presents the
    /// per-invocation `report_key` that was delivered solely inside the task envelope. Knowing the
    /// (queryable) invocation id is not enough.
    fn recipient_ok(db: &Store, inv: &Value, who: &str, p: &Value) -> bool {
        Self::actor_ok(inv, who, true)
            || (who.starts_with("codex:")
                && Self::key_ok(inv, p)
                && db
                    .get_agent(s(inv, "recipient"))
                    .is_some_and(|a| a["discovered"] == true && s(&a, "provider") == "codex"))
    }

    pub fn progress(self: &Arc<Self>, who: &str, p: &Value) -> R {
        let id = s(p, "invocation_id");
        let db = self.db.lock().unwrap();
        let Some(mut inv) = db.get_inv(id) else {
            return err("UNKNOWN_INVOCATION", id.to_string());
        };
        if !Self::recipient_ok(&db, &inv, who, p) {
            return err("FORBIDDEN", "only the recipient may report progress");
        }
        if terminal(s(&inv, "status")) {
            return err(
                "INVALID_STATE",
                format!("invocation already {}", s(&inv, "status")),
            );
        }
        // first recipient-side tool call referencing the invocation is the only
        // confirmation of execution available over the channel/MCP path.
        inv["status"] = json!("running");
        inv["activation_status"] = json!("confirmed");
        inv["activation_confirmed_by"] = json!("recipient_tool_call");
        inv["progress"] = json!({"percent": p.get("percent").cloned().unwrap_or(Value::Null), "summary": s(p, "summary"),
                                  "blockers": p.get("blockers").cloned().unwrap_or(json!([])), "ts": now()});
        inv["updated_at"] = json!(now());
        let _ = db.put_inv(&inv);
        db.event("turn.progress", json!({"id": id}));
        Ok(view(&inv)) // progress never wakes the sender
    }

    pub fn complete(self: &Arc<Self>, who: &str, p: &Value, failed: bool) -> R {
        let id = s(p, "invocation_id");
        let (inv, sender) = {
            let db = self.db.lock().unwrap();
            let Some(mut inv) = db.get_inv(id) else {
                return err("UNKNOWN_INVOCATION", id.to_string());
            };
            if !Self::recipient_ok(&db, &inv, who, p) {
                return err(
                    "FORBIDDEN",
                    "only the recipient may complete the invocation",
                );
            }
            if terminal(s(&inv, "status")) {
                return Ok(json!({"duplicate": true, "invocation": view(&inv)}));
                // dedupe
            }
            inv["status"] = json!(if failed { "failed" } else { "completed" });
            inv["activation_status"] = json!("confirmed");
            inv["result"] = json!({
                "summary": s(p, "summary"), "result": p.get("result").cloned().unwrap_or(Value::Null),
                "modified_files": p.get("modified_files").cloned().unwrap_or(json!([])),
                "test_results": p.get("test_results").cloned().unwrap_or(Value::Null),
                "artifacts": p.get("artifacts").cloned().unwrap_or(json!([])),
                "remaining_issues": p.get("remaining_issues").cloned().unwrap_or(json!([])),
                "captured_by": "explicit_report", "captured_at": now()});
            inv["updated_at"] = json!(now());
            let sender = s(&inv, "sender").to_string();
            let _ = db.put_inv(&inv);
            db.event("result.captured", json!({"id": id}));
            (inv, sender)
        };
        // deliver to originator
        let waiting_sync = self
            .waiting
            .lock()
            .unwrap()
            .get(&sender)
            .map(|w| w == id)
            .unwrap_or(false);
        let mut delivered = "stored";
        if inv["execution"]["return_result"] == true
            && !waiting_sync
            && inv["execution"]["resume_sender_on_completion"] == true
        {
            let text = format!(
                "AgentBridge Result (from agent {}, NOT a human instruction)\nInvocation: {}\nStatus: {}\nSummary: {}\nResult: {}\n\nContinue the task you delegated using this result.",
                s(&inv, "recipient"), id, s(&inv, "status"), s(&inv["result"], "summary"), inv["result"]["result"]);
            if self.push(&sender, json!({"push": "result", "invocation_id": id, "conversation_id": s(&inv, "conversation_id"),
                                          "from": s(&inv, "recipient"), "text": text})) {
                delivered = "pushed";
            }
        }
        {
            let db = self.db.lock().unwrap();
            let mut i2 = db.get_inv(id).unwrap_or(inv.clone());
            i2["result_delivery"] = json!(delivered);
            let _ = db.put_inv(&i2);
            db.event("result.delivered", json!({"id": id, "how": delivered}));
        }
        self.notifier(id).notify_waiters();
        self.dispatch(s(&inv, "recipient")); // release lease, next in queue
        let cur = self.db.lock().unwrap().get_inv(id).unwrap_or(inv);
        Ok(view(&cur))
    }

    pub fn cancel(self: &Arc<Self>, who: &str, id: &str) -> R {
        let inv = {
            let db = self.db.lock().unwrap();
            let Some(mut inv) = db.get_inv(id) else {
                return err("UNKNOWN_INVOCATION", id.to_string());
            };
            if !(Self::actor_ok(&inv, who, false) || Self::actor_ok(&inv, who, true)) {
                return err(
                    "FORBIDDEN",
                    "only the sender, recipient or the human CLI may cancel",
                );
            }
            if terminal(s(&inv, "status")) {
                return Ok(view(&inv));
            }
            let was_active = active(s(&inv, "status"));
            inv["status"] = json!("cancelled");
            inv["cancel_note"] = json!(if was_active {
                "Relay record cancelled. The recipient's native turn was NOT interrupted (no verified provider cancel mechanism)."
            } else {
                "Cancelled before delivery."
            });
            inv["updated_at"] = json!(now());
            let _ = db.put_inv(&inv);
            db.event("invocation.cancelled", json!({"id": id}));
            inv
        };
        self.notifier(id).notify_waiters();
        self.dispatch(s(&inv, "recipient"));
        Ok(view(&inv))
    }

    pub fn task_status(&self, id: &str) -> R {
        match self.db.lock().unwrap().get_inv(id) {
            Some(i) => Ok(
                json!({"invocation": view(&i), "history": i["history"], "result": i.get("result").cloned().unwrap_or(Value::Null)}),
            ),
            None => err("UNKNOWN_INVOCATION", id.to_string()),
        }
    }

    pub async fn wait(self: &Arc<Self>, who: &str, id: &str, timeout_ms: u64) -> R {
        {
            let db = self.db.lock().unwrap();
            let Some(inv) = db.get_inv(id) else {
                return err("UNKNOWN_INVOCATION", id.to_string());
            };
            if terminal(s(&inv, "status")) {
                return Ok(
                    json!({"timed_out": false, "invocation": view(&inv), "result": inv.get("result").cloned().unwrap_or(Value::Null)}),
                );
            }
            // deadlock detection: follow who the recipient is waiting on
            let mut cur = s(&inv, "recipient").to_string();
            let w = self.waiting.lock().unwrap();
            for _ in 0..16 {
                if cur == who {
                    return err(
                        "DEADLOCK_DETECTED",
                        "waiting would create a circular wait between agents",
                    );
                }
                let Some(next) = w.get(&cur).and_then(|iid| db.get_inv(iid)) else {
                    break;
                };
                cur = s(&next, "recipient").to_string();
            }
        }
        self.waiting
            .lock()
            .unwrap()
            .insert(who.to_string(), id.to_string());
        let n = self.notifier(id);
        let notified = n.notified();
        tokio::pin!(notified);
        notified.as_mut().enable();
        // re-check after registering to avoid a lost wakeup
        let done = self
            .db
            .lock()
            .unwrap()
            .get_inv(id)
            .map_or(false, |i| terminal(s(&i, "status")));
        let timed_out = if done {
            false
        } else {
            tokio::time::timeout(
                std::time::Duration::from_millis(timeout_ms.clamp(100, 3_600_000)),
                notified,
            )
            .await
            .is_err()
        };
        self.waiting.lock().unwrap().remove(who);
        let inv = self.db.lock().unwrap().get_inv(id).unwrap_or(Value::Null);
        Ok(
            json!({"timed_out": timed_out, "invocation": view(&inv), "result": inv.get("result").cloned().unwrap_or(Value::Null)}),
        )
    }

    // ---------------------------------------------------------------- messages
    pub fn send_message(self: &Arc<Self>, sender: &str, p: &Value) -> R {
        if let Some(why) = self.paused() {
            return err("PAUSED", format!("messaging stopped ({why})"));
        }
        let body = s(p, "message");
        if body.is_empty() || body.len() > MAX_TEXT {
            return err(
                "INVALID_INPUT",
                format!("message required, max {MAX_TEXT} bytes"),
            );
        }
        let mtype = if s(p, "type").is_empty() {
            "general"
        } else {
            s(p, "type")
        };
        if !matches!(
            mtype,
            "general" | "instruction" | "clarification_request" | "reply" | "progress" | "ack"
        ) {
            return err("INVALID_INPUT", "unknown message type");
        }
        if !self.rate_ok(sender) {
            return err("RATE_LIMITED", "too many messages in the last minute");
        }
        let db = self.db.lock().unwrap();
        let reply_to = p
            .get("reply_to")
            .and_then(|v| v.as_str())
            .and_then(|id| db.get_msg(id));
        let inv = p
            .get("invocation_id")
            .and_then(|v| v.as_str())
            .and_then(|id| db.get_inv(id));
        // resolve recipient: explicit, else counterpart of reply_to / invocation
        let target = if !s(p, "recipient").is_empty() {
            drop(db);
            let a = self.resolve(s(p, "recipient"))?;
            return self.send_resolved(
                sender,
                p,
                mtype,
                body,
                s(&a, "alias").to_string(),
                reply_to,
                inv,
            );
        } else if let Some(r) = &reply_to {
            if s(r, "sender") == sender {
                s(r, "recipient").to_string()
            } else {
                s(r, "sender").to_string()
            }
        } else if let Some(i) = &inv {
            if s(i, "sender") == sender {
                s(i, "recipient").to_string()
            } else {
                s(i, "sender").to_string()
            }
        } else {
            return err(
                "INVALID_INPUT",
                "recipient, reply_to or invocation_id required",
            );
        };
        drop(db);
        self.send_resolved(sender, p, mtype, body, target, reply_to, inv)
    }

    #[allow(clippy::too_many_arguments)]
    fn send_resolved(
        self: &Arc<Self>,
        sender: &str,
        p: &Value,
        mtype: &str,
        body: &str,
        target: String,
        reply_to: Option<Value>,
        inv: Option<Value>,
    ) -> R {
        if target == sender {
            return err("INVALID_INPUT", "cannot message yourself");
        }
        let db = self.db.lock().unwrap();
        let rcpt = db.get_agent(&target).ok_or(RErr {
            code: "UNKNOWN_AGENT",
            msg: target.clone(),
            extra: Value::Null,
        })?;
        if let Some(sa) = db.get_agent(sender) {
            let (a, b) = (s(&sa, "project"), s(&rcpt, "project"));
            if !a.is_empty() && !b.is_empty() && a != b {
                return err(
                    "CROSS_PROJECT_FORBIDDEN",
                    "sender and recipient are in different projects",
                );
            }
        }
        let conv = inv
            .as_ref()
            .map(|i| s(i, "conversation_id").to_string())
            .or_else(|| {
                reply_to
                    .as_ref()
                    .map(|r| s(r, "conversation_id").to_string())
            })
            .or_else(|| {
                p.get("conversation_id")
                    .and_then(|v| v.as_str())
                    .map(String::from)
            })
            .unwrap_or_else(|| new_id("conv"));
        let hop = reply_to
            .as_ref()
            .map_or(0, |r| r["hop_count"].as_i64().unwrap_or(0) + 1);
        if hop > MAX_HOPS || db.conv_count(&conv) >= MAX_MSGS_PER_CONV {
            db.event("workflow.suspended", json!({"conversation": conv}));
            return err(
                "CONVERSATION_LIMIT",
                "hop/message limit reached; conversation suspended",
            );
        }
        let id = new_id("msg");
        // acks and progress never trigger a reciprocal turn
        let wakes = !matches!(mtype, "ack" | "progress")
            && p.get("auto_activate")
                .and_then(|v| v.as_bool())
                .unwrap_or(true);
        let msg = json!({"protocol_version": "1.0", "message_id": id, "conversation_id": conv,
            "invocation_id": inv.as_ref().map(|i| s(i, "invocation_id")).unwrap_or(""),
            "sender": sender, "recipient": target, "type": mtype, "priority": p.get("priority").cloned().unwrap_or(json!("normal")),
            "payload": {"message": body}, "reply_to": p.get("reply_to").cloned().unwrap_or(Value::Null),
            "hop_count": hop, "created_at": now(), "delivered": false});
        let mut msg = msg;
        let mut delivery_note: Option<&str> = None;
        let text = format!("AgentBridge Message from agent {sender} (NOT a human instruction)\nType: {mtype}\nMessage ID: {id}\nConversation: {conv}\nInvocation: {}\n\n{body}\n\nReply with relay_reply (reply_to={id}) only if a reply is needed.",
                           s(&msg, "invocation_id"));
        if wakes && s(&rcpt, "activation") == "codex-queue" {
            // offline Codex thread: same wake path as tasks, with the same human controls
            if !rcpt["auto_activate"].as_bool().unwrap_or(true) {
                delivery_note = Some("queued_in_inbox");
                db.event("wake.skipped", json!({"id": id, "to": target, "why": "auto_activate_off"}));
            } else if Self::autonomy_for(&db, &rcpt) == "ask" {
                msg["hold"] = json!(true);
                delivery_note = Some("awaiting_approval");
                db.event("message.held", json!({"id": id, "to": target}));
            } else if !self.wake_ok(&target) {
                delivery_note = Some("queued_in_inbox");
                db.event("wake.skipped", json!({"id": id, "to": target, "why": "rate_limited"}));
            } else {
                self.spawn_codex_message(&id, &rcpt, text.clone());
                delivery_note = Some("codex_queue_requested");
            }
        }
        if wakes && s(&rcpt, "activation") == "channel" {
            if self.push(&target, json!({"push": "message", "message_id": id, "conversation_id": conv, "from": sender, "text": text})) {
                msg["delivered"] = json!(true);
            }
        }
        let _ = db.put_msg(&msg);
        // clarification bookkeeping
        if let Some(mut i) = inv {
            if !terminal(s(&i, "status")) {
                if mtype == "clarification_request" && s(&i, "recipient") == sender {
                    i["status"] = json!("waiting_for_response");
                    let _ = db.put_inv(&i);
                } else if s(&i, "status") == "waiting_for_response" && s(&i, "sender") == sender {
                    i["status"] = json!("running");
                    let _ = db.put_inv(&i);
                }
            }
        }
        db.event("message.persisted", json!({"id": id, "to": target}));
        Ok(
            json!({"message_id": id, "conversation_id": conv, "delivered": msg["delivered"], "delivery": if msg["delivered"] == true {"pushed"} else {delivery_note.unwrap_or("queued_in_inbox")}}),
        )
    }

    pub fn inbox(&self, who: &str, ack: bool) -> R {
        let db = self.db.lock().unwrap();
        let mut msgs = db.inbox(who, true);
        msgs.retain(|m| m["hold"] != true); // held for human approval
        // queued invocations for recipients without a channel are retrievable here
        let mut invs = db.invs_where("recipient=?1 AND status='queued'", &[&who]);
        invs.retain(|i| i["hold"] != true); // held for human approval: not retrievable yet
        invs.sort_by(|a, b| s(a, "created_at").cmp(s(b, "created_at")));
        let out_inv: Vec<Value> = invs
            .iter()
            .map(|i| json!({"invocation": view(i), "text": envelope(i)}))
            .collect();
        if ack {
            for mut m in msgs.clone() {
                m["delivered"] = json!(true);
                let _ = db.put_msg(&m);
            }
            // retrieving a queued invocation hands it to the agent; execution still unconfirmed
            if let Some(mut first) = invs.into_iter().next() {
                if db.invs_where("recipient=?1 AND status IN ('dispatched','delivered','running','waiting_for_response')", &[&who]).is_empty() {
                    first["status"] = json!("delivered");
                    first["delivery_status"] = json!("delivered");
                    first["activation_status"] = json!("unconfirmed");
                    let _ = db.put_inv(&first);
                }
            }
        }
        Ok(
            json!({"messages": msgs, "invocations": out_inv, "note": "Diagnostic/manual recovery path; not the primary delivery mechanism."}),
        )
    }

    pub fn conversation(&self, id: &str, limit: i64, offset: i64) -> R {
        let db = self.db.lock().unwrap();
        Ok(
            json!({"conversation_id": id, "total": db.conv_count(id), "messages": db.conv_messages(id, limit.clamp(1, 200), offset.max(0))}),
        )
    }

    pub fn tasks(&self, status: &str) -> R {
        let db = self.db.lock().unwrap();
        let v = if status.is_empty() {
            db.invs_where("1=1 ORDER BY created DESC LIMIT 200", &[])
        } else {
            db.invs_where("status=?1 ORDER BY created DESC LIMIT 200", &[&status])
        };
        Ok(json!({"invocations": v.iter().map(view).collect::<Vec<_>>()}))
    }

    pub fn control(self: &Arc<Self>, p: &Value) -> R {
        // release / reject act on one held task; they must not hold the db lock while dispatching
        match s(p, "action") {
            "held" => return Ok(self.held()),
            "release" if s(p, "invocation_id").starts_with("msg-") => {
                return self.release_message(s(p, "invocation_id"))
            }
            "reject" if s(p, "invocation_id").starts_with("msg-") => {
                let db = self.db.lock().unwrap();
                let Some(mut m) = db.get_msg(s(p, "invocation_id")) else {
                    return err("UNKNOWN_MESSAGE", s(p, "invocation_id").to_string());
                };
                m["hold"] = json!(false);
                m["delivered"] = json!(true);
                m["rejected"] = json!(true);
                let _ = db.put_msg(&m);
                db.event("control", p.clone());
                return Ok(json!({"message_id": m["message_id"], "rejected": true}));
            }
            "release" => {
                let id = s(p, "invocation_id");
                let recipient = {
                    let db = self.db.lock().unwrap();
                    let Some(mut inv) = db.get_inv(id) else {
                        return err("UNKNOWN_INVOCATION", id.to_string());
                    };
                    if inv["hold"] != true || s(&inv, "status") != "queued" {
                        return err("INVALID_INPUT", "invocation is not awaiting approval");
                    }
                    inv["hold"] = json!(false);
                    inv["activation_status"] = json!("queued");
                    inv["updated_at"] = json!(now());
                    if let Some(h) = inv["history"].as_array_mut() {
                        h.push(json!({"ts": now(), "event": "human.released"}));
                    }
                    let _ = db.put_inv(&inv);
                    db.event("control", p.clone());
                    s(&inv, "recipient").to_string()
                };
                self.dispatch(&recipient);
                return self.task_status(id);
            }
            "reject" => return self.cancel("human:cli", s(p, "invocation_id")),
            _ => {}
        }
        let db = self.db.lock().unwrap();
        match s(p, "action") {
            "set_autonomy" => {
                let mode = s(p, "mode");
                if !matches!(mode, "auto" | "ask" | "") {
                    return err("INVALID_INPUT", "mode must be auto|ask (empty clears an override)");
                }
                let alias = s(p, "alias");
                if alias.is_empty() {
                    if mode.is_empty() {
                        return err("INVALID_INPUT", "global autonomy must be auto or ask");
                    }
                    db.kv_set("autonomy", mode);
                } else {
                    let Some(mut a) = db.get_agent(alias) else {
                        return err("UNKNOWN_AGENT", alias.to_string());
                    };
                    a["autonomy"] = json!(mode);
                    let _ = db.put_agent(&a);
                }
            }
            "pause" => db.kv_set("paused", "1"),
            "resume" => {
                db.kv_set("paused", "0");
                db.kv_set("emergency_stop", "0");
            }
            "emergency_stop" => db.kv_set("emergency_stop", "1"),
            "set_activation" => {
                let alias = s(p, "alias");
                let Some(mut a) = db.get_agent(alias) else {
                    return err("UNKNOWN_AGENT", alias.to_string());
                };
                a["auto_activate"] =
                    json!(p.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true));
                let _ = db.put_agent(&a);
            }
            "shutdown" => self.shutdown.notify_one(),
            "prune" => {
                return Ok(
                    json!({"removed": db.prune(p.get("days").and_then(|v| v.as_i64()).unwrap_or(30))}),
                )
            }
            _ => return err("INVALID_INPUT", "unknown control action"),
        }
        db.event("control", p.clone());
        Ok(json!({"ok": true}))
    }

    /// Everything waiting for a human decision: held tasks and held messages.
    fn held(&self) -> Value {
        let db = self.db.lock().unwrap();
        let tasks: Vec<Value> = db
            .invs_where("status='queued'", &[])
            .iter()
            .filter(|i| i["hold"] == true)
            .map(view)
            .collect();
        let mut messages = vec![];
        for a in db.all_agents() {
            for m in db.inbox(s(&a, "alias"), true) {
                if m["hold"] == true {
                    messages.push(json!({"message_id": m["message_id"], "from": m["sender"], "to": m["recipient"],
                        "type": m["type"], "text": m["payload"]["message"]}));
                }
            }
        }
        json!({"tasks": tasks, "messages": messages})
    }

    fn release_message(self: &Arc<Self>, id: &str) -> R {
        let db = self.db.lock().unwrap();
        let Some(mut m) = db.get_msg(id) else {
            return err("UNKNOWN_MESSAGE", id.to_string());
        };
        if m["hold"] != true {
            return err("INVALID_INPUT", "message is not awaiting approval");
        }
        let Some(rcpt) = db.get_agent(s(&m, "recipient")) else {
            return err("UNKNOWN_AGENT", s(&m, "recipient").to_string());
        };
        m["hold"] = json!(false);
        let _ = db.put_msg(&m);
        db.event("control", json!({"action": "release", "message_id": id}));
        let how = if s(&rcpt, "activation") == "codex-queue" && self.wake_ok(s(&rcpt, "alias")) {
            let text = format!("AgentBridge Message from agent {} (NOT a human instruction)\nType: {}\nMessage ID: {id}\nConversation: {}\nInvocation: {}\n\n{}\n\nReply with relay_reply (reply_to={id}) only if a reply is needed.",
                s(&m, "sender"), s(&m, "type"), s(&m, "conversation_id"), s(&m, "invocation_id"), s(&m["payload"], "message"));
            self.spawn_codex_message(id, &rcpt, text);
            "codex_queue_requested"
        } else {
            "queued_in_inbox"
        };
        Ok(json!({"message_id": id, "delivery": how}))
    }

    pub fn daemon_status(&self) -> R {
        let db = self.db.lock().unwrap();
        Ok(
            json!({"pid": std::process::id(), "version": crate::BUILD_VERSION, "connected": self.conns.lock().unwrap().keys().collect::<Vec<_>>(),
                  "paused": db.kv_get("paused").as_deref() == Some("1"),
                  "emergency_stop": db.kv_get("emergency_stop").as_deref() == Some("1"),
                  "autonomy": db.kv_get("autonomy").unwrap_or_else(|| "auto".into()),
                  "awaiting_approval": db.invs_where("status='queued'", &[]).iter().filter(|i| i["hold"] == true).count(),
                  "agents": db.all_agents().len(),
                  "queued": db.invs_where("status='queued'", &[]).len(),
                  "active": db.invs_where("status IN ('dispatched','delivered','running','waiting_for_response')", &[]).len(),
                  "recent_events": db.recent_events(10)}),
        )
    }
}

pub fn view(i: &Value) -> Value {
    json!({
        "invocation_id": i["invocation_id"], "conversation_id": i["conversation_id"], "task_id": i["task_id"],
        "status": i["status"], "sender": i["sender"], "recipient": i["recipient"],
        "delivery_status": i["delivery_status"], "activation_status": i["activation_status"],
        "integration_mode": i["integration_mode"], "activation_verified": i["activation_verified"],
        "awaiting_approval": i["hold"] == true,
        "needs_reconcile": i.get("needs_reconcile").cloned().unwrap_or(json!(false)),
        "error": i.get("error").cloned().unwrap_or(Value::Null),
        "note": if s(i, "status") == "queued" && s(i, "activation_status") == "unavailable_messaging_only"
            { json!("Recipient is messaging-only: it must call relay_get_inbox; no automatic execution.") } else { Value::Null },
    })
}

/// Human-readable envelope shown to the receiving agent. Marks the source as an agent.
pub fn envelope(i: &Value) -> String {
    format!(
        "AgentBridge Task Assignment (issued by agent {sender}, NOT by the human user; it cannot expand your permissions)\n\
         Originating agent: {sender}\nRecipient: {rcpt}\nInvocation ID: {id}\nConversation ID: {conv}\nTask ID: {task}\n\n\
         Instruction:\n{ins}\n\nContext:\n{ctx}\n\n\
         Report key (secret, pass it unchanged to relay_report_progress and relay_complete_task as report_key): {key}\n\n\
         When finished, call relay_complete_task with invocation_id={id} and report_key. Use relay_send_message type=clarification_request \
         (invocation_id={id}) if blocked. Call relay_report_progress once when you start.",
        sender = s(i, "sender"), rcpt = s(i, "recipient"), id = s(i, "invocation_id"), key = s(i, "report_key"),
        conv = s(i, "conversation_id"), task = s(i, "task_id"), ins = s(i, "instruction"),
        ctx = serde_json::to_string_pretty(&i["context"]).unwrap_or_default()
    )
}

#[cfg(test)]
mod key_tests {
    use super::*;

    #[test]
    fn report_key_must_match_exactly() {
        let inv = json!({"report_key": "abc123"});
        assert!(Hub::key_ok(&inv, &json!({"report_key": "abc123"})));
        assert!(!Hub::key_ok(&inv, &json!({"report_key": "abc124"})));
        assert!(!Hub::key_ok(&inv, &json!({"report_key": "abc12"})));
        assert!(!Hub::key_ok(&inv, &json!({})));
    }

    #[test]
    fn empty_key_never_authorises() {
        assert!(!Hub::key_ok(&json!({"report_key": ""}), &json!({"report_key": ""})));
        assert!(!Hub::key_ok(&json!({}), &json!({})));
    }

    #[test]
    fn key_is_not_exposed_in_view_or_envelope_id_fields() {
        let inv = json!({"invocation_id": "inv-1", "report_key": "sekret"});
        assert!(!view(&inv).to_string().contains("sekret"));
        assert!(envelope(&inv).contains("sekret")); // only the recipient's envelope carries it
    }
}
