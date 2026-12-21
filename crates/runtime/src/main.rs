use std::path::PathBuf;
use std::sync::Arc;
use tasselbot_runtime::{Runtime, RuntimePaths, ipc};

#[derive(Debug)]
struct Args {
    data_dir: Option<PathBuf>,
    runtime_dir: Option<PathBuf>,
    socket_path: Option<PathBuf>,
}

fn parse_args() -> Result<Args, String> {
    let mut data_dir = None;
    let mut runtime_dir = None;
    let mut socket_path = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--data-dir" => {
                data_dir = Some(PathBuf::from(args.next().ok_or("--data-dir needs a path")?));
            }
            "--runtime-dir" => {
                runtime_dir = Some(PathBuf::from(
                    args.next().ok_or("--runtime-dir needs a path")?,
                ));
            }
            "--socket-path" => {
                socket_path = Some(PathBuf::from(
                    args.next().ok_or("--socket-path needs a path")?,
                ));
            }
            "--help" | "-h" => {
                println!(
                    "tasselbot-runtime [--data-dir PATH] [--runtime-dir PATH] [--socket-path PATH]\n\nStarts the local TasselBot runtime and private Unix-domain IPC service."
                );
                std::process::exit(0);
            }
            unknown => return Err(format!("unknown argument: {unknown}")),
        }
    }
    Ok(Args {
        data_dir,
        runtime_dir,
        socket_path,
    })
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "tasselbot_runtime=info".into()),
        )
        .with_target(false)
        .init();

    let args = parse_args().map_err(std::io::Error::other)?;
    let paths =
        RuntimePaths::resolve_with_runtime_dir(args.data_dir, args.runtime_dir, args.socket_path)?;
    let runtime = Arc::new(Runtime::open(paths)?);
    ipc::serve(runtime).await?;
    Ok(())
}
