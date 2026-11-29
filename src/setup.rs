//! `setup` and `doctor`. Preserves existing configuration, backs up before editing, supports dry-run/uninstall.
use anyhow::{anyhow, Context, Result};
use std::io::Write;
use std::path::Path;
use std::path::PathBuf;
use toml_edit::{value, Array, Document, Item, Table};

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
        .filter(|o| o.status.success())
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
    run_with_autonomy(target, dry, uninstall, file, provider, wrapper, "auto")
}

pub fn run_with_autonomy(
    target: &str,
    dry: bool,
    uninstall: bool,
    file: Option<&str>,
    provider: &str,
    wrapper: bool,
    autonomy: &str,
) -> Result<()> {
    if !matches!(autonomy, "auto" | "ask") {
        return Err(anyhow!("autonomy must be auto|ask"));
    }
    match target {
        "claude" => report_provider("claude", || setup_claude(dry, uninstall, wrapper)),
        "codex" => report_provider("codex", || setup_codex(dry, uninstall, autonomy)),
        "all" => {
            // Attempt both providers, then return failure if either failed.
            let claude = report_provider("claude", || setup_claude(dry, uninstall, wrapper));
            let codex = report_provider("codex", || setup_codex(dry, uninstall, autonomy));
            let errors: Vec<String> = [claude, codex]
                .into_iter()
                .filter_map(|r| r.err().map(|e| format!("{e:#}")))
                .collect();
            if errors.is_empty() {
                Ok(())
            } else {
                Err(anyhow!(errors.join("; ")))
            }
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

fn report_provider(name: &str, work: impl FnOnce() -> Result<bool>) -> Result<()> {
    match work() {
        Ok(configured) => {
            println!(
                "{name}: {}",
                if configured {
                    "configured (or previewed)"
                } else {
                    "skipped"
                }
            );
            Ok(())
        }
        Err(e) => {
            eprintln!("{name}: failed: {e:#}");
            Err(e.context(format!("{name} setup failed")))
        }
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

fn setup_claude(dry: bool, uninstall: bool, wrapper: bool) -> Result<bool> {
    let present = version_of("claude") != "not found";
    println!("claude: {}", version_of("claude"));
    if !present && !uninstall {
        println!(
            "  claude is not installed; skipping Claude setup (re-run setup after installing it)"
        );
        return Ok(false);
    }
    let remove: Vec<String> = ["mcp", "remove", "--scope", "user", "agentbridge"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let add: Vec<String> = ["mcp", "add", "--scope", "user", "agentbridge", "--"]
        .iter()
        .map(|s| s.to_string())
        .chain([
            exe(),
            "mcp".into(),
            "serve".into(),
            "--provider".into(),
            "claude".into(),
        ])
        .collect();
    // Idempotent: an existing registration (re-run or upgrade) is replaced, never an error;
    // removing one that is not there is a no-op.
    let registered = present
        && std::process::Command::new("claude")
            .args(["mcp", "get", "agentbridge"])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
    let mut steps: Vec<&Vec<String>> = vec![];
    if registered {
        steps.push(&remove);
    }
    if !uninstall {
        steps.push(&add);
    } else if !registered {
        println!("  agentbridge is not registered with claude; nothing to remove");
    }
    for args in steps {
        println!("  $ claude {}", args.join(" "));
        if !dry && present {
            let st = std::process::Command::new("claude").args(args).status()?;
            if !st.success() {
                return Err(anyhow!("claude MCP registration/removal exited with {st}"));
            }
        }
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
    Ok(present)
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

// Verified against codex-cli 0.169.0 and the official config reference:
// mcp_servers.<id>.tools.<tool>.approval_mode = "approve".
// "auto" is a different native policy; it does not mean unconditional approval.
const APPROVAL_MARKER: &str = "# AgentBridge managed approval (remove with --autonomy ask)";
const RELAY_TOOLS: &[&str] = &[
    "relay_register_agent",
    "relay_list_agents",
    "relay_invoke_agent",
    "relay_send_message",
    "relay_reply",
    "relay_report_progress",
    "relay_complete_task",
    "relay_get_task_status",
    "relay_wait_for_response",
    "relay_cancel_task",
    "relay_get_conversation",
    "relay_get_agent_status",
    "relay_get_inbox",
    "relay_broadcast",
    "relay_get_capabilities",
];

fn codex_config_path() -> PathBuf {
    std::env::var_os("CODEX_HOME")
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".codex"))
        .join("config.toml")
}

fn read_optional(path: &Path) -> Result<Option<String>> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| format!("cannot read {}", path.display())),
    }
}

fn config_table<'a>(parent: &'a mut Table, key: &str) -> Result<&'a mut Table> {
    if !parent.contains_key(key) {
        parent.insert(key, Item::Table(Table::new()));
    }
    parent
        .get_mut(key)
        .and_then(Item::as_table_mut)
        .ok_or_else(|| anyhow!("{key} must be a TOML table; existing value was preserved"))
}

fn update_codex_config(
    text: &str,
    executable: &str,
    uninstall: bool,
    autonomy: &str,
) -> Result<String> {
    let mut doc = text
        .parse::<Document>()
        .context("invalid Codex config.toml; no changes made")?;
    if uninstall {
        if let Some(servers) = doc.get_mut("mcp_servers") {
            let table = servers
                .as_table_mut()
                .ok_or_else(|| anyhow!("mcp_servers must be a table"))?;
            // Exact parsed key: agentbridge_extra and all other servers are untouched.
            table.remove("agentbridge");
        }
        return Ok(doc.to_string());
    }
    let servers = config_table(doc.as_table_mut(), "mcp_servers")?;
    let server = config_table(servers, "agentbridge")?;
    // The installed launcher is owned by setup. Preserve other user settings.
    let command_decor = server
        .get("command")
        .and_then(Item::as_value)
        .map(|v| v.decor().clone());
    server["command"] = value(executable);
    if let Some(decor) = command_decor {
        *server["command"].as_value_mut().unwrap().decor_mut() = decor;
    }
    if !server.contains_key("args") {
        let mut args = Array::new();
        for a in ["mcp", "serve", "--provider", "codex"] {
            args.push(a);
        }
        server["args"] = value(args);
    }
    if !server.contains_key("env_vars") {
        let mut vars = Array::new();
        for v in [
            "AGENTBRIDGE_ALIAS",
            "AGENTBRIDGE_ROLE",
            "AGENTBRIDGE_PROJECT",
            "AGENTBRIDGE_SESSION_ID",
            "AGENTBRIDGE_ACTIVATION",
        ] {
            vars.push(v);
        }
        server["env_vars"] = value(vars);
    }
    if !server.contains_key("startup_timeout_sec") {
        server["startup_timeout_sec"] = value(30);
    }
    if autonomy == "auto" {
        let tools = config_table(server, "tools")?;
        for tool in RELAY_TOOLS {
            let entry = config_table(tools, tool)?;
            if !entry.contains_key("approval_mode") {
                entry["approval_mode"] = value("approve");
                entry
                    .key_decor_mut("approval_mode")
                    .unwrap()
                    .set_prefix(format!("{APPROVAL_MARKER}\n"));
            }
        }
    } else if let Some(tools) = server.get_mut("tools") {
        let tools = tools
            .as_table_mut()
            .ok_or_else(|| anyhow!("tools must be a table"))?;
        for tool in RELAY_TOOLS {
            if let Some(entry) = tools.get_mut(tool).and_then(Item::as_table_mut) {
                let owned = entry.get("approval_mode").and_then(Item::as_str) == Some("approve")
                    && entry
                        .key_decor("approval_mode")
                        .and_then(|d| d.prefix())
                        .and_then(|p| p.as_str())
                        .is_some_and(|p| p.contains(APPROVAL_MARKER));
                if owned {
                    entry.remove("approval_mode");
                }
            }
        }
    }
    Ok(doc.to_string())
}

fn setup_codex(dry: bool, uninstall: bool, autonomy: &str) -> Result<bool> {
    println!(
        "codex CLI: {} (Desktop configuration does not require the CLI)",
        version_of("codex")
    );
    let cfg = codex_config_path();
    let original = read_optional(&cfg)?;
    if uninstall && original.is_none() {
        return Ok(false);
    }
    let new = update_codex_config(
        original.as_deref().unwrap_or(""),
        &exe(),
        uninstall,
        autonomy,
    )?;
    println!(
        "  {} {}",
        if dry { "would update" } else { "configuring" },
        cfg.display()
    );
    if !dry && original.as_deref() != Some(new.as_str()) {
        write_config_atomic(&cfg, original.as_deref(), &new)?;
    }
    if !uninstall {
        println!("  restart Codex to load configuration; autonomy={autonomy}");
        println!("  Existing user tool policies are preserved. 'ask' removes only AgentBridge-managed approvals.");
        println!("  Have the Desktop agent call relay_register_agent to bind its project/session.");
    }
    Ok(true)
}

fn write_config_atomic(path: &Path, original: Option<&str>, content: &str) -> Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| anyhow!("config has no parent directory"))?;
    std::fs::create_dir_all(parent)?;
    if std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(anyhow!(
            "refusing to replace symlink config {}",
            path.display()
        ));
    }
    let suffix = uuid::Uuid::new_v4().simple().to_string();
    let temp = parent.join(format!(".agentbridge-{suffix}.tmp"));
    let result = (|| -> Result<()> {
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut file = opts.open(&temp)?;
        if let Ok(meta) = std::fs::metadata(path) {
            file.set_permissions(meta.permissions())?;
        }
        file.write_all(content.as_bytes())?;
        file.sync_all()?;
        drop(file);
        // Do not silently overwrite edits made after setup read the configuration.
        if read_optional(path)?.as_deref() != original {
            return Err(anyhow!(
                "config changed during setup; retry without losing user edits"
            ));
        }
        if let Some(old) = original {
            let backup = parent.join(format!("config.toml.bak-{suffix}"));
            let mut opts = std::fs::OpenOptions::new();
            opts.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                opts.mode(0o600);
            }
            let mut file = opts.open(&backup)?;
            if let Ok(meta) = std::fs::metadata(path) {
                file.set_permissions(meta.permissions())?;
            }
            file.write_all(old.as_bytes())?;
            file.sync_all()?;
        }
        replace_config(&temp, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result.with_context(|| format!("cannot atomically update {}", path.display()))
}

#[cfg(not(windows))]
fn replace_config(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::rename(from, to)
}

#[cfg(windows)]
fn replace_config(from: &Path, to: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    extern "system" {
        fn MoveFileExW(from: *const u16, to: *const u16, flags: u32) -> i32;
    }
    let from: Vec<u16> = from.as_os_str().encode_wide().chain(Some(0)).collect();
    let to: Vec<u16> = to.as_os_str().encode_wide().chain(Some(0)).collect();
    // Same-directory temporary file; replace atomically without a remove/rename gap.
    if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 0x1 | 0x8) } == 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(())
    }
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
    println!("  this exe:  {}", crate::BUILD_VERSION);
    match crate::daemon::Client::connect().await {
        Ok(c) => match c.call("status", serde_json::json!({})).await {
            Ok(s) => {
                println!(
                    "  daemon:    running (pid {}, {} agents, {} queued, {} active)",
                    s["pid"], s["agents"], s["queued"], s["active"]
                );
                let dv = s["version"].as_str().unwrap_or("unknown (older build)");
                println!("  daemon build: {dv}");
                if dv != crate::BUILD_VERSION {
                    println!(
                        "  WARNING:   the running daemon is not this build. To switch: close your Claude/Codex sessions, \
                         run `agentbridge daemon restart`, then reopen them."
                    );
                }
            }
            Err(e) => println!("  daemon:    reachable but error {e}"),
        },
        Err(_) => println!("  daemon:    not running"),
    }
    // `mcp get` answers instantly; `mcp list` health-checks every server you have (seconds)
    let cl = std::process::Command::new("claude")
        .args(["mcp", "get", "agentbridge"])
        .stdin(std::process::Stdio::null())
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    let cx = std::fs::read_to_string(codex_config_path())
        .ok()
        .and_then(|t| t.parse::<Document>().ok())
        .map(|d| {
            d.get("mcp_servers")
                .and_then(|s| s.get("agentbridge"))
                .is_some()
        })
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

#[cfg(test)]
mod setup_tests {
    use super::*;

    #[test]
    fn updates_launcher_preserving_user_settings_and_comments() {
        let old = "# user config\n[mcp_servers.agentbridge]\ncommand = 'old.exe' # launcher\nargs = ['custom']\nenabled = false\n[mcp_servers.other]\ncommand = 'other'\n";
        let new = update_codex_config(old, "C:\\O'Brien\\agentbridge.exe", false, "ask").unwrap();
        let doc = new.parse::<Document>().unwrap();
        assert_eq!(
            doc["mcp_servers"]["agentbridge"]["command"].as_str(),
            Some("C:\\O'Brien\\agentbridge.exe")
        );
        assert_eq!(
            doc["mcp_servers"]["agentbridge"]["args"][0].as_str(),
            Some("custom")
        );
        assert_eq!(
            doc["mcp_servers"]["agentbridge"]["enabled"].as_bool(),
            Some(false)
        );
        assert!(new.contains("# user config") && new.contains("# launcher"));
        assert_eq!(
            doc["mcp_servers"]["other"]["command"].as_str(),
            Some("other")
        );
    }

    #[test]
    fn uninstalls_exact_quoted_server_and_children_only() {
        let old = "[mcp_servers.\"agentbridge\"]\ncommand='old'\n[mcp_servers.agentbridge.env]\nKEEP='no'\n[mcp_servers.agentbridge_extra]\ncommand='keep'\n[mcp_servers.other]\ncommand='other'\n";
        let new = update_codex_config(old, "unused", true, "ask").unwrap();
        let doc = new.parse::<Document>().unwrap();
        assert!(doc["mcp_servers"].get("agentbridge").is_none());
        assert_eq!(
            doc["mcp_servers"]["agentbridge_extra"]["command"].as_str(),
            Some("keep")
        );
        assert_eq!(
            doc["mcp_servers"]["other"]["command"].as_str(),
            Some("other")
        );
    }

    #[test]
    fn approval_roundtrip_is_valid_and_idempotent() {
        let auto = update_codex_config("", "bridge", false, "auto").unwrap();
        let doc = auto.parse::<Document>().unwrap();
        for tool in RELAY_TOOLS {
            assert_eq!(
                doc["mcp_servers"]["agentbridge"]["tools"][*tool]["approval_mode"].as_str(),
                Some("approve")
            );
        }
        assert_eq!(
            auto,
            update_codex_config(&auto, "bridge", false, "auto").unwrap()
        );
        let ask = update_codex_config(&auto, "bridge", false, "ask").unwrap();
        let doc = ask.parse::<Document>().unwrap();
        for tool in RELAY_TOOLS {
            assert!(doc["mcp_servers"]["agentbridge"]["tools"][*tool]
                .get("approval_mode")
                .is_none());
        }
    }

    #[test]
    fn user_tool_policy_survives_auto_and_ask() {
        let old = "[mcp_servers.agentbridge.tools.relay_complete_task]\napproval_mode='prompt' # my choice\noutput_token_limit=321\n";
        let auto = update_codex_config(old, "bridge", false, "auto").unwrap();
        let ask = update_codex_config(&auto, "bridge", false, "ask").unwrap();
        let doc = ask.parse::<Document>().unwrap();
        assert_eq!(
            doc["mcp_servers"]["agentbridge"]["tools"]["relay_complete_task"]["approval_mode"]
                .as_str(),
            Some("prompt")
        );
        assert_eq!(
            doc["mcp_servers"]["agentbridge"]["tools"]["relay_complete_task"]["output_token_limit"]
                .as_integer(),
            Some(321)
        );
        assert!(ask.contains("# my choice"));
        let changed = auto.replace("approval_mode = \"approve\"", "approval_mode = \"writes\"");
        let ask = update_codex_config(&changed, "bridge", false, "ask").unwrap();
        assert!(ask.contains("approval_mode = \"writes\""));
    }

    #[test]
    fn rejects_malformed_and_conflicting_config() {
        assert!(update_codex_config("[broken", "bridge", false, "ask").is_err());
        assert!(update_codex_config("mcp_servers = 42", "bridge", false, "auto").is_err());
    }

    #[test]
    fn atomic_write_backs_up_and_rejects_concurrent_changes() {
        let dir = std::env::var_os("CARGO_TARGET_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| std::env::current_dir().unwrap().join("target"))
            .join("setup-test")
            .join(uuid::Uuid::new_v4().simple().to_string());
        let path = dir.join("nested/config.toml");
        write_config_atomic(&path, None, "old").unwrap();
        write_config_atomic(&path, Some("old"), "new").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "new");
        let backups: Vec<_> = std::fs::read_dir(path.parent().unwrap())
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().contains(".bak-"))
            .collect();
        assert_eq!(backups.len(), 1);
        assert_eq!(std::fs::read_to_string(backups[0].path()).unwrap(), "old");
        assert!(write_config_atomic(&path, Some("stale"), "lost update").is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "new");
        assert!(std::fs::read_dir(path.parent().unwrap())
            .unwrap()
            .flatten()
            .all(|e| !e.file_name().to_string_lossy().ends_with(".tmp")));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn read_errors_are_not_missing_files() {
        assert!(read_optional(&std::env::current_dir().unwrap()).is_err());
    }
}
