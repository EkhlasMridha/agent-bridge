//! `setup` and `doctor`. Preserves existing configuration, backs up before editing, supports dry-run/uninstall.
use anyhow::{anyhow, Result};
use std::path::PathBuf;

const BEGIN: &str = "<!-- BEGIN AGENTRELAY INTEGRATION -->";
const END: &str = "<!-- END AGENTRELAY INTEGRATION -->";
const CLAUDE_MD: &str = include_str!("../integrations/claude/CLAUDE.md");
const AGENTS_MD: &str = include_str!("../integrations/codex/AGENTS.md");

fn home() -> PathBuf {
    PathBuf::from(
        std::env::var("USERPROFILE")
            .or_else(|_| std::env::var("HOME"))
            .unwrap_or_default(),
    )
}

fn version_of(bin: &str) -> String {
    std::process::Command::new(bin)
        .arg("--version")
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "not found".into())
}

pub fn run(
    target: &str,
    dry: bool,
    uninstall: bool,
    file: Option<&str>,
    provider: &str,
) -> Result<()> {
    match target {
        "claude" => setup_claude(dry, uninstall),
        "codex" => setup_codex(dry, uninstall),
        "all" => {
            setup_claude(dry, uninstall)?;
            setup_codex(dry, uninstall)
        }
        "instructions" => {
            let f = file.ok_or_else(|| anyhow!("--file <CLAUDE.md|AGENTS.md> required"))?;
            merge_section(
                &PathBuf::from(f),
                if provider == "codex" {
                    AGENTS_MD
                } else {
                    CLAUDE_MD
                },
                dry,
                uninstall,
            )
        }
        _ => Err(anyhow!("unknown target")),
    }
}

fn exe() -> String {
    std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "agentrelay".into())
}

fn setup_claude(dry: bool, uninstall: bool) -> Result<()> {
    println!("claude: {}", version_of("claude"));
    let args: Vec<String> = if uninstall {
        vec![
            "mcp".into(),
            "remove".into(),
            "--scope".into(),
            "user".into(),
            "agentrelay".into(),
        ]
    } else {
        ["mcp", "add", "--scope", "user", "agentrelay", "--"]
            .iter()
            .map(|s| s.to_string())
            .chain([
                exe(),
                "mcp".into(),
                "serve".into(),
                "--provider".into(),
                "claude".into(),
            ])
            .collect()
    };
    println!("  $ claude {}", args.join(" "));
    if !dry {
        let st = std::process::Command::new("claude").args(&args).status()?;
        println!("  exit: {st}");
    }
    if !uninstall {
        println!("\nNext steps (research-preview channel, custom channels are not allowlisted):");
        println!("  1. Per session, choose an alias, then launch INTERACTIVELY (the flag is ignored with -p):");
        println!(
            "       $env:AGENTRELAY_ALIAS='claude:engineer'; $env:AGENTRELAY_PROJECT='myproj'"
        );
        println!("       claude --dangerously-load-development-channels server:agentrelay");
        println!("  2. Accept the development-channel confirmation. Team/Enterprise orgs must enable channels.");
        println!("  3. Merge instructions:  agentrelay setup instructions --provider claude --file CLAUDE.md");
        println!("  4. Automatic activation is UNTESTED until you run the acceptance procedure in docs/ and `agentrelay capabilities record`.");
    }
    Ok(())
}

fn setup_codex(dry: bool, uninstall: bool) -> Result<()> {
    println!("codex: {}", version_of("codex"));
    let cfg = home().join(".codex").join("config.toml");
    let text = std::fs::read_to_string(&cfg).unwrap_or_default();
    let has = text.contains("[mcp_servers.agentrelay]");
    let block = format!(
        "\n[mcp_servers.agentrelay]\ncommand = '{}'\nargs = [\"mcp\", \"serve\", \"--provider\", \"codex\"]\nenv_vars = [\"AGENTRELAY_ALIAS\", \"AGENTRELAY_ROLE\", \"AGENTRELAY_PROJECT\", \"AGENTRELAY_SESSION_ID\", \"AGENTRELAY_ACTIVATION\"]\nstartup_timeout_sec = 30\n",
        exe());
    if uninstall {
        if !has {
            println!("  not installed");
            return Ok(());
        }
        // remove only our table (up to the next table header)
        let mut out = String::new();
        let mut skipping = false;
        for l in text.lines() {
            let t = l.trim();
            if t.starts_with('[') {
                skipping = t.starts_with("[mcp_servers.agentrelay");
            }
            if !skipping {
                out.push_str(l);
                out.push('\n');
            }
        }
        println!(
            "  would remove [mcp_servers.agentrelay] from {}",
            cfg.display()
        );
        if !dry {
            backup(&cfg)?;
            std::fs::write(&cfg, out)?;
            println!("  removed (backup written)");
        }
        return Ok(());
    }
    if has {
        println!("  already configured in {}", cfg.display());
    } else {
        println!("  append to {}:\n{block}", cfg.display());
        if !dry {
            backup(&cfg)?;
            std::fs::write(&cfg, format!("{text}{block}"))?;
            println!("  written (backup alongside; restart Codex to load)");
        }
    }
    println!("\nNotes: Desktop cannot take a per-thread alias from the environment; have the agent call relay_register_agent.");
    println!("Codex activation: UNTESTED. `--activation codex-queue` uses the experimental `codex queue` subcommand.");
    println!(
        "Merge instructions:  agentrelay setup instructions --provider codex --file AGENTS.md"
    );
    Ok(())
}

fn backup(p: &PathBuf) -> Result<()> {
    if p.exists() {
        let b = p.with_extension(format!("bak-{}", chrono::Utc::now().format("%Y%m%d%H%M%S")));
        std::fs::copy(p, b)?;
    }
    Ok(())
}

fn merge_section(path: &PathBuf, body: &str, dry: bool, uninstall: bool) -> Result<()> {
    let existing = std::fs::read_to_string(path).unwrap_or_default();
    let section = format!("{BEGIN}\n{}\n{END}\n", body.trim());
    let new = match (existing.find(BEGIN), existing.find(END)) {
        (Some(a), Some(b)) if b > a => {
            let tail = &existing[b + END.len()..];
            if uninstall {
                format!("{}{}", &existing[..a], tail.trim_start_matches('\n'))
            } else {
                format!(
                    "{}{}{}",
                    &existing[..a],
                    section,
                    tail.trim_start_matches('\n')
                )
            }
        }
        _ if uninstall => {
            println!("no AgentRelay section in {}", path.display());
            return Ok(());
        }
        _ => {
            if existing.is_empty() {
                section
            } else {
                format!("{}\n\n{}", existing.trim_end(), section)
            }
        }
    };
    println!(
        "{} {}",
        if dry { "would update" } else { "updating" },
        path.display()
    );
    if !dry {
        backup(path)?;
        std::fs::write(path, new)?;
    }
    Ok(())
}

pub async fn doctor() {
    println!("AgentRelay doctor");
    println!("  os:        {}", std::env::consts::OS);
    println!("  claude:    {}", version_of("claude"));
    println!("  codex:     {}", version_of("codex"));
    println!("  data dir:  {}", crate::store::data_dir().display());
    match crate::daemon::Client::connect().await {
        Ok(c) => match c.call("status", serde_json::json!({})).await {
            Ok(s) => println!(
                "  daemon:    running (pid {}, {} agents, {} queued, {} active)",
                s["pid"], s["agents"], s["queued"], s["active"]
            ),
            Err(e) => println!("  daemon:    reachable but error {e}"),
        },
        Err(_) => println!("  daemon:    not running"),
    }
    let cl = std::process::Command::new("claude")
        .args(["mcp", "list"])
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains("agentrelay"))
        .unwrap_or(false);
    let cx = std::fs::read_to_string(home().join(".codex").join("config.toml"))
        .map(|t| t.contains("[mcp_servers.agentrelay]"))
        .unwrap_or(false);
    println!("  claude MCP configured: {cl}");
    println!("  codex MCP configured:  {cx}");
    let unverified = crate::caps::list(None)["capabilities"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|c| c["verification_status"] == "UNTESTED")
                .count()
        })
        .unwrap_or(0);
    println!("  capabilities with no local verification evidence: {unverified}");
}
