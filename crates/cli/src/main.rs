use clap::{Parser, Subcommand};
use std::path::PathBuf;
use tasselbot_protocol::{PROTOCOL_VERSION, Request, Response};
use tasselbot_runtime::{RuntimePaths, client::IpcClient};

#[derive(Debug, Parser)]
#[command(
    name = "tasselbotctl",
    about = "Exercise the local TasselBot runtime protocol"
)]
struct Args {
    #[arg(long, global = true)]
    data_dir: Option<PathBuf>,
    #[arg(long, global = true)]
    runtime_dir: Option<PathBuf>,
    #[arg(long, global = true)]
    socket_path: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    Agent {
        run_id: String,
    },
    Health,
    ProtocolVersion,
    Status,
    Create {
        request: String,
        #[arg(long = "success", required = true)]
        success_conditions: Vec<String>,
        #[arg(long, default_value = "agent-default")]
        agent_id: String,
        #[arg(long)]
        background_authorized: bool,
    },
    Objectives {
        #[arg(long, default_value_t = 100)]
        limit: u32,
    },
    Objective {
        id: String,
    },
    Runs {
        objective_id: String,
        #[arg(long, default_value_t = 100)]
        limit: u32,
    },
    Run {
        id: String,
    },
    Events {
        run_id: String,
        #[arg(long, default_value_t = 0)]
        after: u64,
        #[arg(long, default_value_t = 100)]
        limit: u32,
    },
    Start {
        run_id: String,
    },
    Pause {
        run_id: String,
    },
    Resume {
        run_id: String,
    },
    Cancel {
        run_id: String,
    },
    Complete {
        run_id: String,
    },
    GrantDemo {
        run_id: String,
        #[arg(long, default_value_t = 3600)]
        ttl_seconds: u64,
    },
    Revoke {
        grant_id: String,
    },
    Approve {
        approval_id: String,
        #[arg(long, conflicts_with = "deny")]
        allow: bool,
        #[arg(long, conflicts_with = "allow")]
        deny: bool,
    },
    DemoWrite {
        run_id: String,
        message: String,
        #[arg(long, default_value = "step-demo")]
        step_id: String,
        #[arg(long, default_value = "call-demo")]
        call_id: String,
    },
    Background {
        #[arg(long, conflicts_with = "disable")]
        enable: bool,
        #[arg(long, conflicts_with = "enable")]
        disable: bool,
    },
    Shutdown,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();
    let paths =
        RuntimePaths::resolve_with_runtime_dir(args.data_dir, args.runtime_dir, args.socket_path)?;
    let client = IpcClient::new(&paths);
    let request = match args.command {
        Command::Agent { run_id } => Request::EnableAgent {
            run_id,
            limits: Default::default(),
        },
        Command::Health => Request::Health,
        Command::ProtocolVersion => Request::ProtocolVersion,
        Command::Status => Request::RuntimeStatus,
        Command::Create {
            request,
            success_conditions,
            agent_id,
            background_authorized,
        } => Request::CreateObjective {
            agent_id,
            request,
            success_conditions,
            background_authorized,
        },
        Command::Objectives { limit } => Request::ListObjectives { limit },
        Command::Objective { id } => Request::GetObjective { objective_id: id },
        Command::Runs {
            objective_id,
            limit,
        } => Request::ListRuns {
            objective_id,
            limit,
        },
        Command::Run { id } => Request::GetRun { run_id: id },
        Command::Events {
            run_id,
            after,
            limit,
        } => Request::ListEvents {
            run_id,
            after_sequence: after,
            limit,
        },
        Command::Start { run_id } => Request::StartRun { run_id },
        Command::Pause { run_id } => Request::PauseRun { run_id },
        Command::Resume { run_id } => Request::ResumeRun { run_id },
        Command::Cancel { run_id } => Request::CancelRun { run_id },
        Command::Complete { run_id } => Request::CompleteRun { run_id },
        Command::GrantDemo {
            run_id,
            ttl_seconds,
        } => Request::GrantCapability {
            resource_scope: format!("artifact:{run_id}"),
            run_id,
            capability: "demo.artifact.write".into(),
            ttl_seconds,
        },
        Command::Revoke { grant_id } => Request::RevokeCapability { grant_id },
        Command::Approve {
            approval_id,
            allow,
            deny,
        } => Request::Approve {
            approval_id,
            allow: allow && !deny,
        },
        Command::DemoWrite {
            run_id,
            message,
            step_id,
            call_id,
        } => Request::ExecuteDemoAction {
            run_id,
            step_id,
            call_id,
            message,
        },
        Command::Background { enable, disable } => Request::SetBackgroundExecution {
            enabled: enable && !disable,
        },
        Command::Shutdown => Request::Shutdown,
    };
    let response = client
        .request_with_version(request, PROTOCOL_VERSION, uuid::Uuid::new_v4().to_string())
        .await?;
    println!("{}", serde_json::to_string_pretty(&response)?);
    if matches!(response, Response::ShutdownAccepted) {
        eprintln!("runtime shutdown requested");
    }
    Ok(())
}
