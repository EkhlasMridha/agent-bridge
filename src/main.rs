mod adapters;
mod caps;
mod daemon;
mod discover;
mod hub;
mod mcp;
mod setup;
mod store;

use clap::{Parser, Subcommand};
use serde_json::{json, Value};

/// "0.1.0 (a1b2c3d)": package version plus the git commit it was built from (`-dirty` if uncommitted edits).
pub const BUILD_VERSION: &str = concat!(
    env!("CARGO_PKG_VERSION"),
    " (",
    env!("AGENTBRIDGE_BUILD"),
    ")"
);

#[derive(Parser)]
#[command(
    name = "agentbridge",
    version = BUILD_VERSION,
    about = "Local MCP relay for autonomous Claude Code <-> Codex task delegation"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Daemon management
    Daemon {
        #[command(subcommand)]
        action: DaemonCmd,
    },
    /// MCP gateway
    Mcp {
        #[command(subcommand)]
        action: McpCmd,
    },
    /// Configure providers / integration instructions
    Setup(SetupArgs),
    /// Agent registry
    Agents {
        #[command(subcommand)]
        action: AgentsCmd,
    },
    /// Documented vs locally verified provider capabilities
    Capabilities {
        #[command(subcommand)]
        action: CapsCmd,
    },
    /// Invoke an agent as the human (sender `human:cli`)
    Invoke {
        #[arg(long)]
        to: String,
        #[arg(long)]
        instruction: String,
        #[arg(long, default_value = "async")]
        mode: String,
    },
    /// Send a direct message as the human
    Send {
        #[arg(long)]
        to: String,
        #[arg(long)]
        message: String,
    },
    Tasks {
        #[command(subcommand)]
        action: TasksCmd,
    },
    Conversations {
        #[command(subcommand)]
        action: ConvCmd,
    },
    /// Pause automatic delivery/activation
    Pause,
    /// Resume after pause or emergency stop
    Resume,
    /// Stop all automatic activation immediately
    EmergencyStop,
    /// Per-agent automatic activation switch
    Activation {
        alias: String,
        #[arg(value_parser = ["on", "off"])]
        state: String,
    },
    /// Autonomy: `auto` = agents hand work over with no human step (default); `ask` = tasks wait for `release`
    Autonomy {
        /// `inherit` (with --agent) removes that agent's override
        #[arg(value_parser = ["auto", "ask", "inherit"])]
        mode: String,
        /// Apply to one agent only (default: all agents)
        #[arg(long)]
        agent: Option<String>,
    },
    /// List tasks and messages waiting for your approval (autonomy = ask)
    Pending,
    /// Approve a waiting task or message (id from `pending`) so it is delivered
    Release { id: String },
    /// Reject (cancel) a waiting task
    Reject { id: String },
    /// Diagnostics
    Doctor,
    /// Show recent daemon events
    Logs,
    /// Delete finished records older than N days
    Prune {
        #[arg(default_value_t = 30)]
        days: i64,
    },
}

#[derive(Subcommand)]
enum DaemonCmd {
    Run,
    Start,
    Stop,
    Restart,
    Status,
}

#[derive(Subcommand)]
enum McpCmd {
    /// Run as an MCP stdio server bound to the shared daemon
    Serve {
        #[arg(long, env = "AGENTBRIDGE_ALIAS")]
        alias: Option<String>,
        #[arg(long, env = "AGENTBRIDGE_PROVIDER", default_value = "claude", value_parser = ["claude", "codex"])]
        provider: String,
        #[arg(long, env = "AGENTBRIDGE_ROLE", default_value = "")]
        role: String,
        #[arg(long, env = "AGENTBRIDGE_PROJECT", default_value = "")]
        project: String,
        #[arg(long, env = "AGENTBRIDGE_SESSION_ID", default_value = "")]
        session_id: String,
        #[arg(long, value_delimiter = ',')]
        capabilities: Vec<String>,
        /// claude: channel (default). codex: none | codex-queue (EXPERIMENTAL, unverified)
        #[arg(long, env = "AGENTBRIDGE_ACTIVATION")]
        activation: Option<String>,
        /// Do not declare the claude/channel capability
        #[arg(long)]
        no_channel: bool,
    },
}

#[derive(clap::Args)]
struct SetupArgs {
    #[arg(value_parser = ["claude", "codex", "all", "instructions"])]
    target: String,
    #[arg(long)]
    dry_run: bool,
    #[arg(long)]
    uninstall: bool,
    /// Do not install the PowerShell `claude` launch wrapper
    #[arg(long)]
    no_wrapper: bool,
    /// For `instructions`: file to merge the marked section into (never overwritten)
    #[arg(long)]
    file: Option<String>,
    #[arg(long, default_value = "claude")]
    provider: String,
    /// auto: agents hand work over with no prompts (writes Codex tool auto-approve); ask: native prompts stay
    #[arg(long, default_value = "auto", value_parser = ["auto", "ask"])]
    autonomy: String,
}

#[derive(Subcommand)]
enum AgentsCmd {
    List {
        #[arg(long)]
        provider: Option<String>,
        #[arg(long)]
        role: Option<String>,
        #[arg(long)]
        project: Option<String>,
    },
    Status {
        alias: String,
    },
}

#[derive(Subcommand)]
enum CapsCmd {
    List {
        provider: Option<String>,
    },
    /// Record local verification evidence (only call after a real test)
    Record {
        provider: String,
        capability: String,
        #[arg(value_parser = ["VERIFIED_NATIVE", "VERIFIED_RESUMED", "VERIFIED_MANAGED", "VERIFIED_FALLBACK", "PARTIALLY_SUPPORTED", "UNSUPPORTED", "FAILED"])]
        status: String,
        #[arg(long)]
        evidence: String,
        #[arg(long, default_value = "")]
        version: String,
    },
}

#[derive(Subcommand)]
enum TasksCmd {
    List {
        #[arg(long, default_value = "")]
        status: String,
    },
    Status {
        id: String,
    },
    Cancel {
        id: String,
    },
}
#[derive(Subcommand)]
enum ConvCmd {
    Show { id: String },
}

fn out(v: &Value) {
    println!("{}", serde_json::to_string_pretty(v).unwrap_or_default());
}

async fn rpc(method: &str, params: Value) -> anyhow::Result<Value> {
    let c = daemon::Client::connect()
        .await
        .map_err(|_| anyhow::anyhow!("daemon not running (try `agentbridge daemon start`)"))?;
    c.call(method, params).await.map_err(|e| {
        anyhow::anyhow!(
            "{} {}",
            e["code"].as_str().unwrap_or("ERROR"),
            e["message"].as_str().unwrap_or("")
        )
    })
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    // never log to stdout: it carries the MCP protocol for `mcp serve`
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_env("AGENTBRIDGE_LOG")
                .unwrap_or_else(|_| "info".into()),
        )
        .init();

    match cli.cmd {
        Cmd::Daemon { action } => match action {
            DaemonCmd::Run => daemon::run_daemon().await?,
            DaemonCmd::Start => {
                if daemon::Client::connect().await.is_ok() {
                    println!("daemon already running");
                } else {
                    let _ = daemon::connect_or_start().await?;
                    println!("daemon started");
                }
            }
            DaemonCmd::Stop => match rpc("control", json!({"action": "shutdown"})).await {
                Ok(_) => println!("daemon stopping"),
                Err(e) => println!("{e}"),
            },
            DaemonCmd::Restart => {
                let _ = rpc("control", json!({"action": "shutdown"})).await;
                for _ in 0..30 {
                    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                    if daemon::Client::connect().await.is_err() {
                        break;
                    }
                }
                let _ = daemon::connect_or_start().await?;
                println!("daemon restarted");
            }
            DaemonCmd::Status => match rpc("status", json!({})).await {
                Ok(v) => out(&v),
                Err(e) => println!("{{\"running\": false, \"detail\": \"{e}\"}}"),
            },
        },
        Cmd::Mcp {
            action:
                McpCmd::Serve {
                    alias,
                    provider,
                    role,
                    project,
                    session_id,
                    capabilities,
                    activation,
                    no_channel,
                },
        } => {
            let activation = activation.unwrap_or_else(|| {
                if provider == "claude" && !no_channel {
                    "channel".into()
                } else {
                    "none".into()
                }
            });
            let channel = provider == "claude" && !no_channel && activation == "channel";
            mcp::serve(mcp::GatewayOpts {
                alias,
                provider,
                role,
                project,
                workspace: std::env::current_dir()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default(),
                native_session_id: session_id,
                capabilities,
                channel,
                activation,
            })
            .await?;
        }
        Cmd::Setup(a) => setup::run_with_autonomy(
            &a.target,
            a.dry_run,
            a.uninstall,
            a.file.as_deref(),
            &a.provider,
            !a.no_wrapper,
            &a.autonomy,
        )?,
        Cmd::Agents { action } => match action {
            AgentsCmd::List {
                provider,
                role,
                project,
            } => out(&rpc(
                "list",
                json!({"provider": provider, "role": role, "project": project}),
            )
            .await?),
            AgentsCmd::Status { alias } => {
                out(&rpc("agent_status", json!({"alias": alias})).await?)
            }
        },
        Cmd::Capabilities { action } => match action {
            CapsCmd::List { provider } => out(&caps::list(provider.as_deref())),
            CapsCmd::Record {
                provider,
                capability,
                status,
                evidence,
                version,
            } => {
                caps::record(&provider, &capability, &status, &evidence, &version)?;
                println!("recorded {provider}.{capability} = {status}");
            }
        },
        Cmd::Invoke {
            to,
            instruction,
            mode,
        } => out(&rpc(
            "invoke",
            json!({"recipient": to, "instruction": instruction, "execution": {"mode": mode}}),
        )
        .await?),
        Cmd::Send { to, message } => out(&rpc(
            "send_message",
            json!({"recipient": to, "message": message, "type": "instruction"}),
        )
        .await?),
        Cmd::Tasks { action } => match action {
            TasksCmd::List { status } => out(&rpc("tasks", json!({"status": status})).await?),
            TasksCmd::Status { id } => {
                out(&rpc("task_status", json!({"invocation_id": id})).await?)
            }
            TasksCmd::Cancel { id } => out(&rpc("cancel", json!({"invocation_id": id})).await?),
        },
        Cmd::Conversations {
            action: ConvCmd::Show { id },
        } => out(&rpc("conversation", json!({"conversation_id": id})).await?),
        Cmd::Pause => {
            rpc("control", json!({"action": "pause"})).await?;
            println!("paused");
        }
        Cmd::Resume => {
            rpc("control", json!({"action": "resume"})).await?;
            println!("resumed");
        }
        Cmd::EmergencyStop => {
            rpc("control", json!({"action": "emergency_stop"})).await?;
            println!("emergency stop engaged; `agentbridge resume` to clear");
        }
        Cmd::Activation { alias, state } => {
            rpc(
                "control",
                json!({"action": "set_activation", "alias": alias, "enabled": state == "on"}),
            )
            .await?;
            println!("ok");
        }
        Cmd::Autonomy { mode, agent } => {
            if mode == "inherit" && agent.is_none() {
                anyhow::bail!("`inherit` needs --agent <alias>");
            }
            let mode = if mode == "inherit" { String::new() } else { mode };
            rpc(
                "control",
                json!({"action": "set_autonomy", "mode": mode, "alias": agent.unwrap_or_default()}),
            )
            .await?;
            println!("ok");
        }
        Cmd::Pending => {
            let h = rpc("control", json!({"action": "held"})).await?;
            let none = |k: &str| h[k].as_array().map_or(true, |a| a.is_empty());
            if none("tasks") && none("messages") {
                println!("nothing is waiting for approval");
            } else {
                out(&h);
            }
        }
        Cmd::Release { id } => out(&rpc("control", json!({"action": "release", "invocation_id": id})).await?),
        Cmd::Reject { id } => out(&rpc("control", json!({"action": "reject", "invocation_id": id})).await?),
        Cmd::Doctor => setup::doctor().await,
        Cmd::Logs => out(&rpc("status", json!({})).await?["recent_events"]),
        Cmd::Prune { days } => {
            out(&rpc("control", json!({"action": "prune", "days": days})).await?)
        }
    }
    Ok(())
}
