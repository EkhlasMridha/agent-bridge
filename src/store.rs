//! SQLite persistence. Records are stored as JSON documents with a few indexed columns.
use anyhow::Result;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub fn data_dir() -> PathBuf {
    if let Ok(p) = std::env::var("AGENTBRIDGE_HOME") {
        return PathBuf::from(p);
    }
    #[cfg(windows)]
    let base = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into());
    #[cfg(not(windows))]
    let base = std::env::var("XDG_DATA_HOME")
        .unwrap_or_else(|_| format!("{}/.local/share", std::env::var("HOME").unwrap_or_default()));
    PathBuf::from(base).join("AgentBridge")
}

pub fn now() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

pub fn new_id(prefix: &str) -> String {
    format!(
        "{}-{}",
        prefix,
        &uuid::Uuid::new_v4().simple().to_string()[..12]
    )
}

pub struct Store {
    pub conn: Connection,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(p) = path.parent() {
            std::fs::create_dir_all(p)?;
        }
        let conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS agents(alias TEXT PRIMARY KEY, data TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS invocations(
                id TEXT PRIMARY KEY, sender TEXT, recipient TEXT, status TEXT, conv TEXT,
                idem TEXT, created TEXT, data TEXT NOT NULL);
             CREATE UNIQUE INDEX IF NOT EXISTS inv_idem ON invocations(sender, idem) WHERE idem IS NOT NULL;
             CREATE INDEX IF NOT EXISTS inv_recipient ON invocations(recipient, status);
             CREATE TABLE IF NOT EXISTS messages(
                id TEXT PRIMARY KEY, conv TEXT, inv TEXT, sender TEXT, recipient TEXT,
                delivered INTEGER DEFAULT 0, created TEXT, data TEXT NOT NULL);
             CREATE INDEX IF NOT EXISTS msg_conv ON messages(conv, created);
             CREATE INDEX IF NOT EXISTS msg_rcpt ON messages(recipient, delivered);
             CREATE TABLE IF NOT EXISTS events(
                seq INTEGER PRIMARY KEY AUTOINCREMENT, ts TEXT, kind TEXT, data TEXT);
             CREATE TABLE IF NOT EXISTS kv(k TEXT PRIMARY KEY, v TEXT);",
        )?;
        Ok(Self { conn })
    }

    // ---- agents ----
    pub fn get_agent(&self, alias: &str) -> Option<Value> {
        self.one("SELECT data FROM agents WHERE alias=?1", alias)
    }
    pub fn put_agent(&self, a: &Value) -> Result<()> {
        self.conn.execute(
            "INSERT INTO agents(alias,data) VALUES(?1,?2) ON CONFLICT(alias) DO UPDATE SET data=?2",
            params![a["alias"].as_str().unwrap_or(""), a.to_string()],
        )?;
        Ok(())
    }
    pub fn all_agents(&self) -> Vec<Value> {
        self.many("SELECT data FROM agents ORDER BY alias", [])
    }

    // ---- invocations ----
    pub fn get_inv(&self, id: &str) -> Option<Value> {
        self.one("SELECT data FROM invocations WHERE id=?1", id)
    }
    pub fn put_inv(&self, v: &Value) -> Result<()> {
        self.conn.execute(
            "INSERT INTO invocations(id,sender,recipient,status,conv,idem,created,data)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8)
             ON CONFLICT(id) DO UPDATE SET status=?4, data=?8",
            params![
                v["invocation_id"].as_str().unwrap_or(""),
                v["sender"].as_str().unwrap_or(""),
                v["recipient"].as_str().unwrap_or(""),
                v["status"].as_str().unwrap_or(""),
                v["conversation_id"].as_str().unwrap_or(""),
                v["idempotency_key"].as_str(),
                v["created_at"].as_str().unwrap_or(""),
                v.to_string()
            ],
        )?;
        Ok(())
    }
    pub fn find_inv_by_idem(&self, sender: &str, key: &str) -> Option<Value> {
        self.conn
            .query_row(
                "SELECT data FROM invocations WHERE sender=?1 AND idem=?2",
                params![sender, key],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str(&s).ok())
    }
    pub fn invs_where(&self, sql_tail: &str, p: &[&dyn rusqlite::ToSql]) -> Vec<Value> {
        self.many(&format!("SELECT data FROM invocations WHERE {sql_tail}"), p)
    }

    // ---- messages ----
    pub fn put_msg(&self, m: &Value) -> Result<()> {
        self.conn.execute(
            "INSERT INTO messages(id,conv,inv,sender,recipient,delivered,created,data)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8)
             ON CONFLICT(id) DO UPDATE SET delivered=?6, data=?8",
            params![
                m["message_id"].as_str().unwrap_or(""),
                m["conversation_id"].as_str().unwrap_or(""),
                m["invocation_id"].as_str().unwrap_or(""),
                m["sender"].as_str().unwrap_or(""),
                m["recipient"].as_str().unwrap_or(""),
                m["delivered"].as_bool().unwrap_or(false) as i32,
                m["created_at"].as_str().unwrap_or(""),
                m.to_string()
            ],
        )?;
        Ok(())
    }
    pub fn get_msg(&self, id: &str) -> Option<Value> {
        self.one("SELECT data FROM messages WHERE id=?1", id)
    }
    pub fn conv_messages(&self, conv: &str, limit: i64, offset: i64) -> Vec<Value> {
        self.many(
            "SELECT data FROM messages WHERE conv=?1 ORDER BY created, rowid LIMIT ?2 OFFSET ?3",
            params![conv, limit, offset],
        )
    }
    pub fn conv_count(&self, conv: &str) -> i64 {
        self.conn
            .query_row(
                "SELECT COUNT(*) FROM messages WHERE conv=?1",
                params![conv],
                |r| r.get(0),
            )
            .unwrap_or(0)
    }
    pub fn inbox(&self, alias: &str, only_undelivered: bool) -> Vec<Value> {
        let sql = if only_undelivered {
            "SELECT data FROM messages WHERE recipient=?1 AND delivered=0 ORDER BY created, rowid LIMIT 200"
        } else {
            "SELECT data FROM messages WHERE recipient=?1 ORDER BY created DESC, rowid DESC LIMIT 200"
        };
        self.many(sql, params![alias])
    }

    // ---- events / kv ----
    pub fn event(&self, kind: &str, data: Value) {
        let _ = self.conn.execute(
            "INSERT INTO events(ts,kind,data) VALUES(?1,?2,?3)",
            params![now(), kind, data.to_string()],
        );
    }
    pub fn recent_events(&self, limit: i64) -> Vec<Value> {
        let mut st = match self
            .conn
            .prepare("SELECT seq,ts,kind,data FROM events ORDER BY seq DESC LIMIT ?1")
        {
            Ok(s) => s,
            Err(_) => return vec![],
        };
        st.query_map(params![limit], |r| {
            Ok(json!({"seq": r.get::<_, i64>(0)?, "ts": r.get::<_, String>(1)?, "kind": r.get::<_, String>(2)?,
                      "data": serde_json::from_str::<Value>(&r.get::<_, String>(3)?).unwrap_or(Value::Null)}))
        })
        .map(|it| it.flatten().collect())
        .unwrap_or_default()
    }
    pub fn kv_get(&self, k: &str) -> Option<String> {
        self.conn
            .query_row("SELECT v FROM kv WHERE k=?1", params![k], |r| r.get(0))
            .optional()
            .ok()
            .flatten()
    }
    pub fn kv_set(&self, k: &str, v: &str) {
        let _ = self.conn.execute(
            "INSERT INTO kv(k,v) VALUES(?1,?2) ON CONFLICT(k) DO UPDATE SET v=?2",
            params![k, v],
        );
    }

    /// Delete finished records older than `days`. Returns rows removed.
    pub fn prune(&self, days: i64) -> usize {
        let cutoff = (chrono::Utc::now() - chrono::Duration::days(days)).to_rfc3339();
        let a = self
            .conn
            .execute(
                "DELETE FROM invocations WHERE created<?1 AND status IN ('completed','failed','cancelled','expired')",
                params![cutoff],
            )
            .unwrap_or(0);
        let b = self
            .conn
            .execute("DELETE FROM events WHERE ts<?1", params![cutoff])
            .unwrap_or(0);
        a + b
    }

    fn one(&self, sql: &str, key: &str) -> Option<Value> {
        self.conn
            .query_row(sql, params![key], |r| r.get::<_, String>(0))
            .optional()
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str(&s).ok())
    }
    fn many<P: rusqlite::Params>(&self, sql: &str, p: P) -> Vec<Value> {
        let mut st = match self.conn.prepare(sql) {
            Ok(s) => s,
            Err(_) => return vec![],
        };
        st.query_map(p, |r| r.get::<_, String>(0))
            .map(|it| {
                it.flatten()
                    .filter_map(|s| serde_json::from_str(&s).ok())
                    .collect()
            })
            .unwrap_or_default()
    }
}
