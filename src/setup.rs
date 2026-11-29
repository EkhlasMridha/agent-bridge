//! `setup` and `doctor`. Preserves existing configuration, backs up before editing, supports dry-run/uninstall.
use anyhow::{anyhow, Result};
use std::path::PathBuf;

const BEGIN: &str = "<!-- BEGIN AGENTBRIDGE INTEGRATION -->";
const END: &str = "<!-- END AGENTBRIDGE INTEGRATION -->";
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
    wrapper: bool,
) -> Result<()> {
    match target {
        "claude" => setup_claude(dry, uninstall, wrapper),
        "codex" => setup_codex(dry, uninstall),
        "all" => {
            setup_claude(dry, uninstall, wrapper)?;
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
    if let Ok(p) = std::env::var("AGENTBRIDGE_INSTALL_EXE") {
        return p; // lets the installer preview the final path
    }
    std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "agentbridge".into())
}

fn setup_claude(dry: bool, uninstall: bool, wrapper: bool) -> Result<()> {
    let present = version_of("claude") != "not found";
    println!("claude: {}", version_of("claude"));
    if !present && !uninstall {
        println!(
            "  claude is not installed; skipping Claude setup (re-run setup after installing it)"
        );
        return Ok(());
    }
    let args: Vec<String> = if uninstall {
        vec![
            "mcp".into(),
            "remove".into(),
            "--scope".into(),
            "user".into(),
            "agentbridge".into(),
        ]
    } else {
        ["mcp", "add", "--scope", "user", "agentbridge", "--"]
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
    if !dry && present {
        let st = std::process::Command::new("claude").args(&args).status()?;
        println!("  exit: {st}");
    }
    if wrapper {
        shell_wrapper(dry, uninstall)?;
    }
    if !uninstall {
        println!(
            "\nNothing else to do per session: open a NEW terminal and run `claude` as usual."
        );
        println!("Sessions name themselves <provider>:<repo-folder> (-2, -3 for extra sessions in one repo).");
        println!("Accept Claude's development-channel dialog when shown (research preview; your org must allow channels).");
        println!("Optional: agentbridge setup instructions --provider claude --file CLAUDE.md");
        println!("Automatic activation is UNTESTED until the acceptance test passes (docs/SETUP_GUIDE.md).");
    }
    Ok(())
}

const WRAP_BEGIN: &str = "# BEGIN AGENTBRIDGE";
const WRAP_END: &str = "# END AGENTBRIDGE";
#[cfg(windows)]
const WRAP_BODY: &str = r#"function claude {
    $skip = "mcp","plugin","agents","doctor","update","install","auth","attach","logs","respawn","rm","stop","kill","setup-token","config","completion"
    $a = $args
    if ($a -contains "-p" -or $a -contains "--print" -or $a -contains "-v" -or $a -contains "--version" -or $a -contains "-h" -or $a -contains "--help" -or ($a.Count -gt 0 -and $skip -contains $a[0])) {
        & claude.exe @a
    } else {
        & claude.exe --dangerously-load-development-channels server:agentbridge @a
    }
}"#;

#[cfg(windows)]
fn profile_paths() -> Vec<PathBuf> {
    let mut v = vec![];
    for sh in ["powershell", "pwsh"] {
        if let Ok(o) = std::process::Command::new(sh)
            .args(["-NoProfile", "-Command", "$PROFILE.CurrentUserCurrentHost"])
            .output()
        {
            let p = String::from_utf8_lossy(&o.stdout).trim().to_string();
            if o.status.success() && !p.is_empty() {
                v.push(PathBuf::from(p));
            }
        }
    }
    v
}

#[cfg(windows)]
fn shell_wrapper(dry: bool, uninstall: bool) -> Result<()> {
    let paths = profile_paths();
    if paths.is_empty() {
        println!("  no PowerShell profile found; skipping launch wrapper");
        return Ok(());
    }
    for path in paths {
        let existing = std::fs::read_to_string(&path).unwrap_or_default();
        let block = format!("{WRAP_BEGIN}\n{WRAP_BODY}\n{WRAP_END}\n");
        let new = match (existing.find(WRAP_BEGIN), existing.find(WRAP_END)) {
            (Some(a), Some(b)) if b > a => {
                let tail = existing[b + WRAP_END.len()..].trim_start_matches(['\r', '\n']);
                if uninstall {
                    format!("{}{}", &existing[..a], tail)
                } else {
                    format!("{}{}{}", &existing[..a], block, tail)
                }
            }
            _ if uninstall => continue,
            _ if existing.is_empty() => block,
            _ => format!("{}\n\n{}", existing.trim_end(), block),
        };
        println!(
            "  {} launch wrapper in {}",
            if dry { "would update" } else { "updating" },
            path.display()
        );
        if !dry {
            if let Some(d) = path.parent() {
                std::fs::create_dir_all(d)?;
            }
            backup(&path)?;
            std::fs::write(&path, new)?;
        }
    }
    Ok(())
}

fn setup_codex(dry: bool, uninstall: bool) -> Result<()> {
    println!("codex: {}", version_of("codex"));
    if version_of("codex") == "not found" && !uninstall {
        println!(
            "  codex is not installed; skipping Codex setup (re-run setup after installing it)"
        );
        return Ok(());
    }
    let cfg = home().join(".codex").join("config.toml");
    let text = std::fs::read_to_string(&cfg).unwrap_or_default();
    let has = text.contains("[mcp_servers.agentbridge]");
    let block = format!(
        "\n[mcp_servers.agentbridge]\ncommand = '{}'\nargs = [\"mcp\", \"serve\", \"--provider\", \"codex\"]\nenv_vars = [\"AGENTBRIDGE_ALIAS\", \"AGENTBRIDGE_ROLE\", \"AGENTBRIDGE_PROJECT\", \"AGENTBRIDGE_SESSION_ID\", \"AGENTBRIDGE_ACTIVATION\"]\nstartup_timeout_sec = 30\n",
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
                skipping = t.starts_with("[mcp_servers.agentbridge");
            }
            if !skipping {
                out.push_str(l);
                out.push('\n');
            }
        }
        println!(
            "  would remove [mcp_servers.agentbridge] from {}",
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
        "Merge instructions:  agentbridge setup instructions --provider codex --file AGENTS.md"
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
            println!("no AgentBridge section in {}", path.display());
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
    println!("AgentBridge doctor");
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
        .map(|o| String::from_utf8_lossy(&o.stdout).contains("agentbridge"))
        .unwrap_or(false);
    let cx = std::fs::read_to_string(home().join(".codex").join("config.toml"))
        .map(|t| t.contains("[mcp_servers.agentbridge]"))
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

// ---- POSIX (Linux/macOS) shell wrapper for bash and zsh ----
#[cfg(not(windows))]
const POSIX_BODY: &str = r#"claude() {
    case "$1" in
        mcp|plugin|agents|doctor|update|install|auth|attach|logs|respawn|rm|stop|kill|setup-token|config|completion)
            command claude "$@"; return ;;
    esac
    for a in "$@"; do
        case "$a" in -p|--print|-v|--version|-h|--help) command claude "$@"; return ;; esac
    done
    command claude --dangerously-load-development-channels server:agentbridge "$@"
}"#;

#[cfg(not(windows))]
fn shell_wrapper(dry: bool, uninstall: bool) -> Result<()> {
    let mut rcs: Vec<PathBuf> = [".bashrc", ".zshrc"]
        .iter()
        .map(|f| home().join(f))
        .filter(|p| p.exists())
        .collect();
    if rcs.is_empty() && !uninstall {
        rcs.push(home().join(".bashrc"));
    }
    for path in rcs {
        let existing = std::fs::read_to_string(&path).unwrap_or_default();
        let block = format!("{WRAP_BEGIN}\n{POSIX_BODY}\n{WRAP_END}\n");
        let new = match (existing.find(WRAP_BEGIN), existing.find(WRAP_END)) {
            (Some(a), Some(b)) if b > a => {
                let tail = existing[b + WRAP_END.len()..].trim_start_matches(['\r', '\n']);
                if uninstall {
                    format!("{}{}", &existing[..a], tail)
                } else {
                    format!("{}{}{}", &existing[..a], block, tail)
                }
            }
            _ if uninstall => continue,
            _ if existing.is_empty() => block,
            _ => format!("{}\n\n{}", existing.trim_end(), block),
        };
        println!(
            "  {} launch wrapper in {}",
            if dry { "would update" } else { "updating" },
            path.display()
        );
        if !dry {
            backup(&path)?;
            std::fs::write(&path, new)?;
        }
    }
    println!("  (fish/other shells: add `--dangerously-load-development-channels server:agentbridge` to your claude launch yourself)");
    Ok(())
}
