//! On-demand discovery of agent sessions that never registered with AgentBridge themselves
//! (e.g. Codex Desktop / CLI threads). Codex keeps a thread index at `$CODEX_HOME/session_index.jsonl`
//! (`{"id","thread_name","updated_at"}` per line); `codex queue --thread <id|name>` accepts either.
//! A discovered thread becomes an offline agent `codex:<slug-of-name>` with activation `codex-queue`.
use crate::mcp::slug;
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Thread {
    pub id: String,
    pub name: String,
    pub updated_at: String,
}

/// Internal Codex helper threads that are never useful delegation targets.
const IGNORED: &[&str] = &["guardian review"];

fn codex_home() -> Option<PathBuf> {
    if let Ok(h) = std::env::var("CODEX_HOME") {
        if !h.is_empty() {
            return Some(PathBuf::from(h));
        }
    }
    std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .ok()
        .map(|h| PathBuf::from(h).join(".codex"))
}

/// Pure parser (unit-tested): one JSON object per line, later lines win, helper threads dropped.
pub fn parse_index(text: &str) -> Vec<Thread> {
    let mut by_id: HashMap<String, Thread> = HashMap::new();
    for l in text.lines() {
        let Ok(v) = serde_json::from_str::<Value>(l) else {
            continue;
        };
        let (id, name) = (
            v["id"].as_str().unwrap_or(""),
            v["thread_name"].as_str().unwrap_or("").trim(),
        );
        if id.is_empty() || name.is_empty() || IGNORED.contains(&name.to_lowercase().as_str()) {
            continue;
        }
        by_id.insert(
            id.to_string(),
            Thread {
                id: id.into(),
                name: name.into(),
                updated_at: v["updated_at"].as_str().unwrap_or("").into(),
            },
        );
    }
    let mut out: Vec<Thread> = by_id.into_values().collect();
    out.sort_by(|a, b| b.updated_at.cmp(&a.updated_at)); // newest first
    out
}

pub fn codex_threads() -> Vec<Thread> {
    codex_home()
        .and_then(|h| std::fs::read_to_string(h.join("session_index.jsonl")).ok())
        .map(|t| parse_index(&t))
        .unwrap_or_default()
}

fn norm(name: &str) -> String {
    let n = name.trim();
    let n = n.strip_prefix("codex:").unwrap_or(n);
    slug(n)
}

/// Find the thread a user-supplied name refers to. Exact id, exact name (slug-insensitive), then a
/// unique substring match. When several threads share a name the most recently updated wins.
pub fn match_thread<'a>(threads: &'a [Thread], name: &str) -> Result<&'a Thread, Vec<String>> {
    let want = norm(name);
    if let Some(t) = threads.iter().find(|t| t.id == name.trim()) {
        return Ok(t);
    }
    if let Some(t) = threads.iter().find(|t| slug(&t.name) == want) {
        return Ok(t); // threads are newest-first
    }
    let mut names: Vec<&Thread> = vec![];
    for t in threads.iter().filter(|t| slug(&t.name).contains(&want)) {
        if !names.iter().any(|x| slug(&x.name) == slug(&t.name)) {
            names.push(t);
        }
    }
    match names.len() {
        1 => Ok(names[0]),
        _ => Err(names.iter().map(|t| t.name.clone()).collect()),
    }
}

/// Alias for a discovered thread: `codex:<slug(name)>`, disambiguated with the id prefix on clash.
pub fn alias_for(t: &Thread, taken_by_other: bool) -> String {
    let base = format!("codex:{}", slug(&t.name));
    if taken_by_other {
        format!("{base}-{}", t.id.chars().take(8).collect::<String>())
    } else {
        base
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const IDX: &str = r#"{"id":"a1","thread_name":"Character Designer","updated_at":"2026-11-01T00:00:00Z"}
{"id":"a2","thread_name":"Guardian review","updated_at":"2026-11-02T00:00:00Z"}
{"id":"a3","thread_name":"Character Designer","updated_at":"2026-11-03T00:00:00Z"}
{"id":"a4","thread_name":"Fix drawer","updated_at":"2026-11-04T00:00:00Z"}
not json"#;

    #[test]
    fn parses_and_filters() {
        let t = parse_index(IDX);
        assert_eq!(t.len(), 3);
        assert_eq!(t[0].id, "a4");
    }
    #[test]
    fn matches_name_variants_newest_wins() {
        let t = parse_index(IDX);
        for q in ["character-designer", "codex:character-designer", "Character Designer"] {
            assert_eq!(match_thread(&t, q).unwrap().id, "a3", "{q}");
        }
        assert_eq!(match_thread(&t, "drawer").unwrap().id, "a4");
        assert!(match_thread(&t, "nope").is_err());
    }
}
