//! Shared daemon (loopback TCP + token) and the RPC client used by gateways and the CLI.
use crate::hub::{Hub, RErr, MAX_TEXT};
use crate::store::{data_dir, Store};
use anyhow::{anyhow, Result};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, oneshot};

static CONN_SEQ: AtomicU64 = AtomicU64::new(1);

pub fn info_path() -> std::path::PathBuf {
    data_dir().join("daemon.json")
}

/// Take the per-user single-daemon lock. The OS releases it when the process exits or crashes, so it
/// can never go stale. If another process holds it we wait briefly (it may be shutting down during a
/// restart) but give up at once when a live daemon answers.
async fn acquire_daemon_lock(dir: &std::path::Path) -> Result<std::fs::File> {
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(dir.join("daemon.lock"))?;
    for _ in 0..40 {
        match lock.try_lock() {
            Ok(()) => return Ok(lock),
            Err(std::fs::TryLockError::WouldBlock) => {
                if Client::connect().await.is_ok() {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            }
            Err(std::fs::TryLockError::Error(e)) => return Err(e.into()),
        }
    }
    Err(anyhow!(
        "an AgentBridge daemon is already running for this user"
    ))
}

pub async fn run_daemon() -> Result<()> {
    let dir = data_dir();
    std::fs::create_dir_all(&dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700))?;
    }
    // must come before opening the store (which runs crash recovery) so two daemons never share it
    let _single_daemon = acquire_daemon_lock(&dir).await?;
    let hub = Hub::new(Store::open(&dir.join("relay.db"))?);
    let listener = TcpListener::bind("127.0.0.1:0").await?; // loopback only
    let port = listener.local_addr()?.port();
    let token = format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    );
    write_private(
        &info_path(),
        &json!({"port": port, "token": token, "pid": std::process::id()}).to_string(),
    )?;
    tracing::info!(port, "agentbridge daemon listening on 127.0.0.1");
    loop {
        tokio::select! {
            r = listener.accept() => {
                let (sock, peer) = r?;
                if !peer.ip().is_loopback() { continue; }
                let (hub, token) = (hub.clone(), token.clone());
                tokio::spawn(async move { if let Err(e) = serve_conn(hub, sock, token).await { tracing::debug!(%e, "connection ended"); } });
            }
            _ = hub.shutdown.notified() => break,
            _ = tokio::signal::ctrl_c() => break,
        }
    }
    let _ = std::fs::remove_file(info_path());
    tracing::info!("daemon stopped");
    Ok(())
}

fn rerr(e: RErr) -> Value {
    json!({"code": e.code, "message": e.msg, "details": e.extra})
}

async fn serve_conn(hub: Arc<Hub>, sock: TcpStream, token: String) -> Result<()> {
    let conn_id = CONN_SEQ.fetch_add(1, Ordering::Relaxed);
    let (rd, mut wr) = sock.into_split();
    let mut lines = BufReader::new(rd).lines();
    // first line must authenticate
    let first = tokio::time::timeout(std::time::Duration::from_secs(5), lines.next_line())
        .await??
        .unwrap_or_default();
    let ok = serde_json::from_str::<Value>(&first)
        .ok()
        .map_or(false, |v| v["token"] == token.as_str());
    if !ok {
        let _ = wr
            .write_all(b"{\"error\":{\"code\":\"UNAUTHENTICATED\"}}\n")
            .await;
        return Ok(());
    }
    wr.write_all(b"{\"ok\":true}\n").await?;
    let (tx, mut rx) = mpsc::unbounded_channel::<Value>();
    let writer = tokio::spawn(async move {
        while let Some(v) = rx.recv().await {
            let mut b = v.to_string().into_bytes();
            b.push(b'\n');
            if wr.write_all(&b).await.is_err() {
                break;
            }
        }
    });
    let mut alias: Option<String> = None;
    while let Some(line) = lines.next_line().await? {
        if line.len() > MAX_TEXT * 2 {
            let _ = tx.send(json!({"error": {"code": "MESSAGE_TOO_LARGE"}}));
            continue;
        }
        let Ok(req) = serde_json::from_str::<Value>(&line) else {
            let _ = tx.send(json!({"error": {"code": "MALFORMED"}}));
            continue;
        };
        let (id, method) = (
            req["id"].clone(),
            req["method"].as_str().unwrap_or("").to_string(),
        );
        let params = req.get("params").cloned().unwrap_or(json!({}));
        // `wait` must not block this connection's reader
        if method == "wait" {
            let (hub, tx, who) = (
                hub.clone(),
                tx.clone(),
                alias.clone().unwrap_or_else(|| "human:cli".into()),
            );
            tokio::spawn(async move {
                let r = hub
                    .wait(
                        &who,
                        params["invocation_id"].as_str().unwrap_or(""),
                        params["timeout_ms"].as_u64().unwrap_or(60_000),
                    )
                    .await;
                let _ = tx.send(match r {
                    Ok(v) => json!({"id": id, "result": v}),
                    Err(e) => json!({"id": id, "error": rerr(e)}),
                });
            });
            continue;
        }
        let who = alias.clone().unwrap_or_else(|| "human:cli".into());
        let res = handle(&hub, &who, &method, &params, &tx, conn_id, &mut alias);
        let _ = tx.send(match res {
            Ok(v) => json!({"id": id, "result": v}),
            Err(e) => json!({"id": id, "error": rerr(e)}),
        });
    }
    if let Some(a) = alias {
        hub.disconnect(&a, conn_id);
    }
    writer.abort();
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn handle(
    hub: &Arc<Hub>,
    who: &str,
    method: &str,
    p: &Value,
    tx: &mpsc::UnboundedSender<Value>,
    conn_id: u64,
    alias: &mut Option<String>,
) -> Result<Value, RErr> {
    let is_agent = alias.is_some();
    let need_agent = || -> Result<(), RErr> {
        if is_agent {
            Ok(())
        } else {
            Err(RErr {
                code: "NOT_REGISTERED",
                msg: "register this session first".into(),
                extra: Value::Null,
            })
        }
    };
    let sv = |k: &str| p.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    match method {
        "register" => {
            let r = hub.register(p, tx.clone(), conn_id)?;
            let new = r["agent"]["alias"].as_str().map(String::from);
            if let Some(old) = alias.as_ref() {
                if Some(old) != new.as_ref() {
                    hub.disconnect(old, conn_id);
                }
            }
            *alias = new;
            Ok(r)
        }
        "list" => hub.list(p),
        "agent_status" => hub.agent_status(&sv("alias")),
        "invoke" => hub.invoke(who, p), // sender identity comes from the connection, never from params
        "send_message" => hub.send_message(who, p),
        "progress" => {
            need_agent()?;
            hub.progress(who, p)
        }
        "complete" => {
            need_agent()?;
            hub.complete(who, p, false)
        }
        "fail" => {
            need_agent()?;
            hub.complete(who, p, true)
        }
        "ack_delivery" => {
            need_agent()?;
            // only the invocation's own recipient (its channel gateway) may acknowledge delivery
            let owner = hub
                .db
                .lock()
                .unwrap()
                .get_inv(&sv("invocation_id"))
                .map(|i| i["recipient"].as_str().unwrap_or("").to_string());
            if owner.as_deref().is_some_and(|r| r != who) {
                return Err(RErr {
                    code: "FORBIDDEN",
                    msg: "only the recipient may acknowledge delivery".into(),
                    extra: Value::Null,
                });
            }
            hub.ack_delivery(
                &sv("invocation_id"),
                p["ok"].as_bool().unwrap_or(true),
                &sv("detail"),
                false,
            )
        }
        "cancel" => hub.cancel(who, &sv("invocation_id")),
        "task_status" => hub.task_status(&sv("invocation_id")),
        "tasks" => hub.tasks(&sv("status")),
        "conversation" => hub.conversation(
            &sv("conversation_id"),
            p["limit"].as_i64().unwrap_or(50),
            p["offset"].as_i64().unwrap_or(0),
        ),
        "inbox" => {
            need_agent()?;
            hub.inbox(who, p["ack"].as_bool().unwrap_or(true))
        }
        "control" => {
            if is_agent {
                return Err(RErr {
                    code: "FORBIDDEN",
                    msg: "control is limited to the human CLI".into(),
                    extra: Value::Null,
                });
            }
            hub.control(p)
        }
        "status" => hub.daemon_status(),
        _ => Err(RErr {
            code: "UNKNOWN_METHOD",
            msg: method.to_string(),
            extra: Value::Null,
        }),
    }
}

// ------------------------------------------------------------------ client
pub struct Client {
    tx: mpsc::UnboundedSender<String>,
    pending: Arc<Mutex<HashMap<u64, oneshot::Sender<Value>>>>,
    seq: AtomicU64,
}

impl Client {
    /// Connect to the running daemon. Returns the client and a stream of daemon pushes.
    pub async fn connect() -> Result<Self> {
        Self::connect_with_pushes().await.map(|(c, _)| c)
    }

    pub async fn connect_with_pushes() -> Result<(Self, mpsc::UnboundedReceiver<Value>)> {
        let info: Value = serde_json::from_str(
            &std::fs::read_to_string(info_path()).map_err(|_| anyhow!("daemon not running"))?,
        )?;
        let port = info["port"]
            .as_u64()
            .ok_or_else(|| anyhow!("bad daemon.json"))? as u16;
        let sock = tokio::time::timeout(
            std::time::Duration::from_secs(2),
            TcpStream::connect(("127.0.0.1", port)),
        )
        .await??;
        let (rd, mut wr) = sock.into_split();
        wr.write_all(format!("{}\n", json!({"token": info["token"]})).as_bytes())
            .await?;
        let mut lines = BufReader::new(rd).lines();
        let ack = lines.next_line().await?.unwrap_or_default();
        if !ack.contains("\"ok\"") {
            return Err(anyhow!("daemon rejected authentication"));
        }
        let (tx, mut wrx) = mpsc::unbounded_channel::<String>();
        let (ptx, prx) = mpsc::unbounded_channel::<Value>();
        let pending: Arc<Mutex<HashMap<u64, oneshot::Sender<Value>>>> =
            Arc::new(Mutex::new(HashMap::new()));
        tokio::spawn(async move {
            while let Some(l) = wrx.recv().await {
                if wr.write_all(l.as_bytes()).await.is_err() || wr.write_all(b"\n").await.is_err() {
                    break;
                }
            }
        });
        let pend = pending.clone();
        tokio::spawn(async move {
            while let Ok(Some(l)) = lines.next_line().await {
                let Ok(v) = serde_json::from_str::<Value>(&l) else {
                    continue;
                };
                if let Some(id) = v["id"].as_u64() {
                    if let Some(s) = pend.lock().unwrap().remove(&id) {
                        let _ = s.send(v);
                    }
                } else if v.get("push").is_some() {
                    let _ = ptx.send(v);
                }
            }
            pend.lock().unwrap().clear(); // wakes callers: connection lost
            drop(ptx);
        });
        Ok((
            Client {
                tx,
                pending,
                seq: AtomicU64::new(1),
            },
            prx,
        ))
    }

    pub async fn call(&self, method: &str, params: Value) -> Result<Value, Value> {
        let id = self.seq.fetch_add(1, Ordering::Relaxed);
        let (s, r) = oneshot::channel();
        self.pending.lock().unwrap().insert(id, s);
        self.tx
            .send(json!({"id": id, "method": method, "params": params}).to_string())
            .map_err(|_| json!({"code": "DISCONNECTED", "message": "daemon connection lost"}))?;
        match r.await {
            Ok(v) if v.get("error").is_some() => Err(v["error"].clone()),
            Ok(v) => Ok(v["result"].clone()),
            Err(_) => Err(json!({"code": "DISCONNECTED", "message": "daemon connection lost"})),
        }
    }
}

/// The detached daemon must not inherit this process's stdio pipes (e.g. the MCP stdout pipe to Claude/Codex),
/// otherwise the host can wait forever for EOF on a pipe the daemon keeps open.
#[cfg(windows)]
fn no_inherit_std_handles() {
    extern "system" {
        fn GetStdHandle(n: u32) -> isize;
        fn SetHandleInformation(h: isize, mask: u32, flags: u32) -> i32;
    }
    const HANDLE_FLAG_INHERIT: u32 = 1;
    for n in [-10i32, -11, -12] {
        // SAFETY: plain Win32 calls on this process's own standard handles; failures are ignored.
        unsafe {
            let h = GetStdHandle(n as u32);
            if h != 0 && h != -1 {
                SetHandleInformation(h, HANDLE_FLAG_INHERIT, 0);
            }
        }
    }
}

/// Connect, starting the daemon (detached) if needed.
pub async fn connect_or_start() -> Result<(Client, mpsc::UnboundedReceiver<Value>)> {
    if let Ok(c) = Client::connect_with_pushes().await {
        return Ok(c);
    }
    let exe = std::env::current_exe()?;
    #[cfg(windows)]
    no_inherit_std_handles();
    let mut cmd = std::process::Command::new(exe);
    cmd.args(["daemon", "run"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0000_0008 | 0x0800_0000); // DETACHED_PROCESS | CREATE_NO_WINDOW
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0); // own process group: survives the terminal/host closing
    }
    cmd.spawn()?;
    for _ in 0..40 {
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
        if let Ok(c) = Client::connect_with_pushes().await {
            return Ok(c);
        }
    }
    Err(anyhow!("could not start or reach the AgentBridge daemon"))
}

/// Write a file readable only by the current user (0600 on unix, created that way to avoid a race).
fn write_private(path: &std::path::Path, content: &str) -> std::io::Result<()> {
    use std::io::Write;
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600);
    }
    let mut f = o.open(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        f.set_permissions(std::fs::Permissions::from_mode(0o600))?; // also fix a pre-existing file
    }
    f.write_all(content.as_bytes())
}
