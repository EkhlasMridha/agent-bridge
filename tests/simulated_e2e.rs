//! SIMULATED tests: the "agents" below are scripted MCP clients, NOT real Claude/Codex sessions.
//! They validate relay logic only and are not evidence of provider compatibility.
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_agentbridge")
}

struct Mcp {
    child: Child,
    rx: Receiver<Value>,
    notes: Vec<Value>,
    next: u64,
}

impl Mcp {
    fn start(home: &str, alias: &str, project: &str, extra: &[&str]) -> Mcp {
        let mut child = Command::new(bin())
            .args(["mcp", "serve", "--provider", "claude"])
            .args(extra)
            .env("AGENTBRIDGE_HOME", home)
            .env("CODEX_HOME", home)
            .env("AGENTBRIDGE_CODEX_BIN", "agentbridge-test-no-such-codex")
            .env("AGENTBRIDGE_ALIAS", alias)
            .env("AGENTBRIDGE_PROJECT", project)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let (tx, rx) = channel();
        let out = child.stdout.take().unwrap();
        std::thread::spawn(move || {
            for l in BufReader::new(out).lines().flatten() {
                if let Ok(v) = serde_json::from_str::<Value>(&l) {
                    let _ = tx.send(v);
                }
            }
        });
        let mut m = Mcp {
            child,
            rx,
            notes: vec![],
            next: 1,
        };
        let r = m.rpc("initialize", json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "sim", "version": "0"}}));
        assert!(
            r["result"]["capabilities"]["experimental"]["claude/channel"].is_object(),
            "channel capability declared"
        );
        m.send(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
        m
    }
    fn send(&mut self, v: Value) {
        let si = self.child.stdin.as_mut().unwrap();
        writeln!(si, "{v}").unwrap();
        si.flush().unwrap();
    }
    fn rpc(&mut self, method: &str, params: Value) -> Value {
        let id = self.next;
        self.next += 1;
        self.send(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        loop {
            let v = self
                .rx
                .recv_timeout(Duration::from_secs(20))
                .expect("response timeout");
            if v["id"] == id {
                return v;
            }
            if v["method"] == "notifications/claude/channel" {
                self.notes.push(v);
            }
        }
    }
    /// returns (is_error, parsed payload)
    fn tool(&mut self, name: &str, args: Value) -> (bool, Value) {
        let r = self.rpc("tools/call", json!({"name": name, "arguments": args}));
        let t = r["result"]["content"][0]["text"].as_str().unwrap_or("null");
        (
            r["result"]["isError"] == true,
            serde_json::from_str(t).unwrap_or(Value::Null),
        )
    }
    fn wait_note(&mut self, kind: &str) -> Value {
        loop {
            if let Some(i) = self
                .notes
                .iter()
                .position(|n| n["params"]["meta"]["kind"] == kind)
            {
                return self.notes.remove(i);
            }
            let v = self
                .rx
                .recv_timeout(Duration::from_secs(10))
                .unwrap_or_else(|_| panic!("no {kind} notification"));
            if v["method"] == "notifications/claude/channel" {
                self.notes.push(v);
            }
        }
    }
}

fn cli(home: &str, args: &[&str]) -> String {
    let o = Command::new(bin())
        .args(args)
        .env("AGENTBRIDGE_HOME", home)
        .env("CODEX_HOME", home)
        .env("AGENTBRIDGE_CODEX_BIN", "agentbridge-test-no-such-codex")
        .output()
        .unwrap();
    String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr)
}

/// Stops the test's private daemon when the test ends, so it never outlives the run or locks the exe.
struct StopDaemon(String);
impl Drop for StopDaemon {
    fn drop(&mut self) {
        let _ = cli(&self.0, &["daemon", "stop"]);
    }
}

#[test]
fn relay_flows() {
    let dir = std::env::temp_dir().join(format!("agentbridge-test-{}", std::process::id()));
    let home = dir.to_str().unwrap().to_string();
    let _stop = StopDaemon(home.clone());
    let _ = std::fs::remove_dir_all(&dir);

    let mut a = Mcp::start(&home, "claude:engineer", "proj", &[]); // starts the daemon
    let mut b = Mcp::start(&home, "claude:reviewer", "proj", &[]);
    let mut c = Mcp::start(&home, "claude:other", "other-project", &[]);

    // tools/list exposes the spec'd tool names
    let tl = a.rpc("tools/list", json!({}));
    let names: Vec<&str> = tl["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    for n in [
        "relay_invoke_agent",
        "relay_complete_task",
        "relay_get_inbox",
        "relay_get_capabilities",
        "relay_wait_for_response",
    ] {
        assert!(names.contains(&n), "missing tool {n}");
    }

    // discovery by role/alias + honest verification flag
    let (_, l) = a.tool(
        "relay_list_agents",
        json!({"provider": "claude", "project": "proj"}),
    );
    assert_eq!(l["agents"].as_array().unwrap().len(), 2);
    assert_eq!(l["agents"][0]["activation_verified"], false);

    // impersonation / duplicate alias is rejected
    let mut imp = Mcp::start(&home, "claude:engineer", "proj", &[]);
    let (is_err, e) = imp.tool("relay_register_agent", json!({"alias": "claude:engineer"}));
    assert!(is_err && e["code"] == "ALIAS_IN_USE", "{e}");
    drop(imp);

    // delegation: delivered over channel, NOT yet running
    let (err, r) = a.tool(
        "relay_invoke_agent",
        json!({"recipient": "claude:reviewer", "instruction": "review X", "context": {"k": 1}}),
    );
    assert!(!err, "{r}");
    let inv = r["invocation_id"].as_str().unwrap().to_string();
    assert!(matches!(
        r["status"].as_str(),
        Some("dispatched") | Some("delivered")
    ));
    assert_ne!(r["status"], "running");
    let task = b.wait_note("task");
    assert_eq!(task["params"]["meta"]["invocation_id"], inv.as_str());
    assert!(task["params"]["content"]
        .as_str()
        .unwrap()
        .contains("NOT by the human user"));
    std::thread::sleep(Duration::from_millis(300));
    let (_, st) = a.tool("relay_get_task_status", json!({"invocation_id": inv}));
    assert_eq!(st["invocation"]["status"], "delivered");
    assert_eq!(st["invocation"]["activation_status"], "unconfirmed");

    // busy handling: second invocation queues while the first holds the lease
    let (_, r2) = a.tool(
        "relay_invoke_agent",
        json!({"recipient": "claude:reviewer", "instruction": "second"}),
    );
    assert_eq!(r2["status"], "queued");
    let inv2 = r2["invocation_id"].as_str().unwrap().to_string();

    // loop prevention: reviewer (working for engineer) may not delegate back to engineer
    let (e1, loopr) = b.tool(
        "relay_invoke_agent",
        json!({"recipient": "claude:engineer", "instruction": "bounce"}),
    );
    assert!(e1 && loopr["code"] == "LOOP_DETECTED", "{loopr}");

    // cross-project + live-session honesty
    let (e2, x) = a.tool(
        "relay_invoke_agent",
        json!({"recipient": "claude:other", "instruction": "x"}),
    );
    assert!(e2 && x["code"] == "CROSS_PROJECT_FORBIDDEN", "{x}");
    let (e3, live) = a.tool("relay_invoke_agent", json!({"recipient": "claude:reviewer", "instruction": "x", "execution": {"require_live_session": true}}));
    assert!(
        e3 && live["code"] == "LIVE_SESSION_ACTIVATION_UNAVAILABLE",
        "{live}"
    );

    // forbidden: only the recipient may complete
    let (e4, f) = a.tool(
        "relay_complete_task",
        json!({"invocation_id": inv, "summary": "forged"}),
    );
    assert!(e4 && f["code"] == "FORBIDDEN", "{f}");

    // clarification round trip
    let (_, _) = b.tool(
        "relay_report_progress",
        json!({"invocation_id": inv, "summary": "started"}),
    );
    let (_, q) = b.tool(
        "relay_send_message",
        json!({"invocation_id": inv, "type": "clarification_request", "message": "which branch?"}),
    );
    let qid = q["message_id"].as_str().unwrap().to_string();
    let m = a.wait_note("message");
    assert!(m["params"]["content"]
        .as_str()
        .unwrap()
        .contains("which branch?"));
    let (_, _) = a.tool("relay_reply", json!({"reply_to": qid, "message": "main"}));
    let m = b.wait_note("message");
    assert!(m["params"]["content"].as_str().unwrap().contains("main"));

    // completion: result pushed to originator, duplicate completion suppressed
    let (_, done) = b.tool(
        "relay_complete_task",
        json!({"invocation_id": inv, "summary": "done", "result": {"ok": true}}),
    );
    assert_eq!(done["status"], "completed");
    let res = a.wait_note("result");
    assert!(res["params"]["content"]
        .as_str()
        .unwrap()
        .contains("NOT a human instruction"));
    let (_, dup) = b.tool(
        "relay_complete_task",
        json!({"invocation_id": inv, "summary": "again"}),
    );
    assert_eq!(dup["duplicate"], true);
    // lease released -> queued invocation dispatched
    let t2 = b.wait_note("task");
    assert_eq!(t2["params"]["meta"]["invocation_id"], inv2.as_str());

    // idempotency
    let (_, i1) = a.tool(
        "relay_invoke_agent",
        json!({"recipient": "claude:reviewer", "instruction": "idem", "idempotency_key": "k1"}),
    );
    let (_, i2) = a.tool(
        "relay_invoke_agent",
        json!({"recipient": "claude:reviewer", "instruction": "idem", "idempotency_key": "k1"}),
    );
    assert_eq!(i2["duplicate"], true);
    assert_eq!(i1["invocation_id"], i2["invocation"]["invocation_id"]);

    // sync wait times out honestly
    let (_, w) = a.tool(
        "relay_wait_for_response",
        json!({"invocation_id": inv2, "timeout_ms": 300}),
    );
    assert_eq!(w["timed_out"], true);

    // emergency stop blocks new activation
    cli(&home, &["emergency-stop"]);
    let (e5, p) = a.tool(
        "relay_invoke_agent",
        json!({"recipient": "claude:reviewer", "instruction": "nope"}),
    );
    assert!(e5 && p["code"] == "PAUSED", "{p}");
    cli(&home, &["resume"]);

    // unauthenticated loopback client is refused
    let info: Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("daemon.json")).unwrap()).unwrap();
    let mut s =
        std::net::TcpStream::connect(("127.0.0.1", info["port"].as_u64().unwrap() as u16)).unwrap();
    writeln!(s, "{{\"token\":\"wrong\"}}").unwrap();
    let mut line = String::new();
    BufReader::new(&s).read_line(&mut line).unwrap();
    assert!(line.contains("UNAUTHENTICATED"));

    // persistence across daemon restart (state only; gateways do not auto-reconnect yet)
    let before = cli(&home, &["tasks", "list"]);
    assert!(before.contains(&inv));
    cli(&home, &["daemon", "stop"]);
    std::thread::sleep(Duration::from_millis(800));
    cli(&home, &["daemon", "start"]);
    let after = cli(&home, &["tasks", "list"]);
    assert!(after.contains(&inv) && after.contains(&inv2));

    cli(&home, &["daemon", "stop"]);
    for mut m in [a, b, c] {
        let _ = m.child.kill();
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn zero_config_identity() {
    let base = std::env::temp_dir().join(format!("agentbridge-auto-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let repo = base.join("My Repo");
    std::fs::create_dir_all(repo.join(".git")).unwrap();
    let sub = repo.join("src");
    std::fs::create_dir_all(&sub).unwrap();
    let home = base.join("home").to_str().unwrap().to_string();
    let _stop = StopDaemon(home.clone());

    let spawn = |cwd: &std::path::Path| -> Mcp {
        let mut child = Command::new(bin())
            .args(["mcp", "serve", "--provider", "claude"])
            .current_dir(cwd)
            .env("AGENTBRIDGE_HOME", &home)
            .env("CODEX_HOME", &home)
            .env_remove("AGENTBRIDGE_ALIAS")
            .env_remove("AGENTBRIDGE_PROJECT")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let (tx, rx) = channel();
        let out = child.stdout.take().unwrap();
        std::thread::spawn(move || {
            for l in BufReader::new(out).lines().map_while(Result::ok) {
                if let Ok(v) = serde_json::from_str::<Value>(&l) {
                    let _ = tx.send(v);
                }
            }
        });
        let mut m = Mcp {
            child,
            rx,
            notes: vec![],
            next: 1,
        };
        m.rpc("initialize", json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "sim", "version": "0"}}));
        m
    };
    let mut a = spawn(&repo);
    let mut b = spawn(&sub); // same git repo, different cwd -> same project
    let (_, l) = a.tool("relay_list_agents", json!({}));
    let mut aliases: Vec<String> = l["agents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["alias"].as_str().unwrap().to_string())
        .collect();
    aliases.sort();
    assert_eq!(aliases, vec!["claude:my-repo", "claude:my-repo-2"]);
    assert_eq!(l["agents"][0]["project"], "My Repo");

    // they can talk with zero configuration, and a session can rename itself/set a role later
    let (e, _) = b.tool(
        "relay_register_agent",
        json!({"alias": "claude:reviewer", "role": "reviewer"}),
    );
    assert!(!e);
    let (e, r) = a.tool(
        "relay_invoke_agent",
        json!({"recipient": "reviewer", "instruction": "hi"}),
    );
    assert!(!e, "{r}");
    assert_eq!(r["recipient"], "claude:reviewer");
    b.wait_note("task");

    cli(&home, &["daemon", "stop"]);
    for mut m in [a, b] {
        let _ = m.child.kill();
    }
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn autonomy_ask_holds_until_released() {
    let dir = std::env::temp_dir().join(format!("agentbridge-ask-{}", std::process::id()));
    let home = dir.to_str().unwrap().to_string();
    let _stop = StopDaemon(home.clone());
    let _ = std::fs::remove_dir_all(&dir);
    let mut a = Mcp::start(&home, "claude:engineer", "proj", &[]);
    let mut b = Mcp::start(&home, "claude:reviewer", "proj", &[]);

    // default is auto: delivered with no human step
    let (_, r0) = a.tool(
        "relay_invoke_agent",
        json!({"recipient": "claude:reviewer", "instruction": "auto one"}),
    );
    assert_eq!(r0["awaiting_approval"], false, "{r0}");
    b.wait_note("task");
    let id0 = r0["invocation_id"].as_str().unwrap();
    b.tool("relay_report_progress", json!({"invocation_id": id0}));
    let (e, _) = b.tool(
        "relay_complete_task",
        json!({"invocation_id": id0, "summary": "ok"}),
    );
    assert!(!e);

    // ask mode: the task is held, the recipient is not woken, and the inbox hides it
    assert!(cli(&home, &["autonomy", "ask"]).contains("ok"));
    let (_, r1) = a.tool(
        "relay_invoke_agent",
        json!({"recipient": "claude:reviewer", "instruction": "needs approval"}),
    );
    assert_eq!(r1["status"], "queued", "{r1}");
    assert_eq!(r1["awaiting_approval"], true);
    assert_eq!(r1["activation_status"], "awaiting_approval");
    let id1 = r1["invocation_id"].as_str().unwrap().to_string();
    std::thread::sleep(Duration::from_millis(400));
    assert!(b.notes.iter().all(|n| n["params"]["meta"]["invocation_id"] != id1.as_str()));
    let (_, inbox) = b.tool("relay_get_inbox", json!({}));
    assert!(!inbox.to_string().contains(&id1), "held task leaked via inbox");
    assert!(cli(&home, &["pending"]).contains(&id1));

    // human releases it: now delivered
    cli(&home, &["release", &id1]);
    let note = b.wait_note("task");
    assert_eq!(note["params"]["meta"]["invocation_id"], id1.as_str());
}

#[test]
fn per_agent_override_beats_global() {
    let dir = std::env::temp_dir().join(format!("agentbridge-ovr-{}", std::process::id()));
    let home = dir.to_str().unwrap().to_string();
    let _stop = StopDaemon(home.clone());
    let _ = std::fs::remove_dir_all(&dir);
    let mut a = Mcp::start(&home, "claude:engineer", "proj", &[]);
    let mut b = Mcp::start(&home, "claude:reviewer", "proj", &[]);
    cli(&home, &["autonomy", "ask"]);
    cli(&home, &["autonomy", "auto", "--agent", "claude:reviewer"]);
    let (_, r) = a.tool(
        "relay_invoke_agent",
        json!({"recipient": "claude:reviewer", "instruction": "trusted peer"}),
    );
    assert_eq!(r["awaiting_approval"], false, "{r}");
    b.wait_note("task");
}

#[test]
fn codex_thread_messages_wake_hold_and_rate_limit() {
    let dir = std::env::temp_dir().join(format!("agentbridge-wake-{}", std::process::id()));
    let home = dir.to_str().unwrap().to_string();
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let _stop = StopDaemon(home.clone());
    // a fixture Codex thread; the test "codex" binary does not exist, so no real session is ever woken
    std::fs::write(
        dir.join("session_index.jsonl"),
        "{\"id\":\"01aaaaaa-0000-7000-8000-000000000001\",\"thread_name\":\"helper bot\",\"updated_at\":\"2026-01-01T00:00:00Z\"}
",
    )
    .unwrap();
    let mut a = Mcp::start(&home, "claude:engineer", "proj", &[]);
    let send = |a: &mut Mcp, m: &str| {
        let (e, r) = a.tool(
            "relay_send_message",
            json!({"recipient": "codex:helper-bot", "message": m, "type": "reply"}),
        );
        assert!(!e, "{r}");
        r
    };

    // auto: a wake is requested (and, because the fixture codex is missing, honestly fails)
    let r = send(&mut a, "one");
    assert_eq!(r["delivery"], "codex_queue_requested", "{r}");
    std::thread::sleep(Duration::from_millis(800));
    assert!(cli(&home, &["logs"]).contains("message.wake_failed"));
    let (_, inbox_msg) = a.tool("relay_get_conversation", json!({"conversation_id": r["conversation_id"]}));
    assert_eq!(inbox_msg["messages"][0]["delivered"], false, "failed wake must not claim delivery");

    // per-minute wake budget: later messages stay in the inbox instead of waking again
    let mut last = json!(null);
    for i in 0..7 {
        last = send(&mut a, &format!("burst {i}"));
    }
    assert_eq!(last["delivery"], "queued_in_inbox", "{last}");

    // ask: held until the human releases it
    cli(&home, &["autonomy", "ask", "--agent", "codex:helper-bot"]);
    let held = send(&mut a, "needs a human nod");
    assert_eq!(held["delivery"], "awaiting_approval", "{held}");
    let id = held["message_id"].as_str().unwrap().to_string();
    assert!(cli(&home, &["pending"]).contains(&id));
    let out = cli(&home, &["release", &id]);
    assert!(out.contains("queued_in_inbox") || out.contains("codex_queue_requested"), "{out}");
    assert!(cli(&home, &["pending"]).contains("nothing is waiting"));

    // the per-agent off switch beats everything
    cli(&home, &["autonomy", "inherit", "--agent", "codex:helper-bot"]);
    cli(&home, &["activation", "codex:helper-bot", "off"]);
    let off = send(&mut a, "no wake please");
    assert_eq!(off["delivery"], "queued_in_inbox", "{off}");
}

#[test]
fn build_version_is_reported_by_cli_and_daemon() {
    let dir = std::env::temp_dir().join(format!("agentbridge-ver-{}", std::process::id()));
    let home = dir.to_str().unwrap().to_string();
    let _ = std::fs::remove_dir_all(&dir);
    let _stop = StopDaemon(home.clone());
    let v = cli(&home, &["--version"]);
    // "agentbridge 0.1.0 (<commit>)"
    assert!(v.contains(" (") && v.trim_end().ends_with(')'), "{v}");
    let build = v.trim().trim_start_matches("agentbridge ").to_string();
    cli(&home, &["daemon", "start"]);
    let st = cli(&home, &["daemon", "status"]);
    assert!(st.contains(&build), "daemon should report its build {build}: {st}");
}

#[test]
fn only_one_daemon_can_run_at_a_time() {
    let dir = std::env::temp_dir().join(format!("agentbridge-lock-{}", std::process::id()));
    let home = dir.to_str().unwrap().to_string();
    let _ = std::fs::remove_dir_all(&dir);
    let _stop = StopDaemon(home.clone());
    let spawn = || {
        Command::new(bin())
            .args(["daemon", "run"])
            .env("AGENTBRIDGE_HOME", &home)
            .env("CODEX_HOME", &home)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap()
    };
    // two daemons started at the same instant (what two gateways starting together do)
    let (mut a, mut b) = (spawn(), spawn());
    let t0 = std::time::Instant::now();
    let mut loser_ok = None;
    while t0.elapsed() < Duration::from_secs(15) && loser_ok.is_none() {
        for c in [&mut a, &mut b] {
            if let Some(st) = c.try_wait().unwrap() {
                loser_ok = Some(st.success());
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(loser_ok, Some(false), "exactly one daemon must lose and exit with an error");
    // the survivor is the real daemon: it answers, and stopping it ends it
    assert!(cli(&home, &["daemon", "status"]).contains("pid"));
    cli(&home, &["daemon", "stop"]);
    let t1 = std::time::Instant::now();
    let mut done = false;
    while t1.elapsed() < Duration::from_secs(10) {
        if a.try_wait().unwrap().is_some() && b.try_wait().unwrap().is_some() {
            done = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    if !done {
        let _ = a.kill();
        let _ = b.kill();
    }
    assert!(done, "no daemon may outlive `daemon stop`");
}
