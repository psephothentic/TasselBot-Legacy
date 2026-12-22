use std::path::PathBuf;
use std::sync::Arc;
use tasselbot_runtime::{Runtime, RuntimePaths, ipc};

#[derive(Debug)]
struct Args {
    data_dir: Option<PathBuf>,
    runtime_dir: Option<PathBuf>,
    socket_path: Option<PathBuf>,
    model_config: Option<PathBuf>,
    list_models: Option<String>,
    discover_models: Option<String>,
}

fn parse_args() -> Result<Args, String> {
    let mut data_dir = None;
    let mut runtime_dir = None;
    let mut socket_path = None;
    let mut model_config = None;
    let mut list_models = None;
    let mut discover_models = None;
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
            "--model-config" => {
                model_config = Some(PathBuf::from(
                    args.next().ok_or("--model-config needs a path")?,
                ));
            }
            "--list-models" => {
                list_models = Some(args.next().ok_or("--list-models needs a connection ID")?);
            }
            "--discover-models" => {
                discover_models = Some(
                    args.next()
                        .ok_or("--discover-models needs a connection ID")?,
                );
            }
            "--help" | "-h" => {
                println!(
                    "tasselbot-runtime [--data-dir PATH] [--runtime-dir PATH] [--socket-path PATH] [--model-config PATH] [--list-models CONNECTION] [--discover-models CONNECTION]\n\nStarts the local TasselBot runtime and private Unix-domain IPC service."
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
        model_config,
        list_models,
        discover_models,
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
    let model = args
        .model_config
        .as_deref()
        .map(tasselbot_runtime::model_framework::ModelFramework::from_file)
        .transpose()?;
    if let Some(connection) = args.list_models {
        let model = model.ok_or("--list-models requires --model-config")?;
        println!(
            "{}",
            serde_json::to_string_pretty(&model.discover(&connection).await?)?
        );
        return Ok(());
    }
    if let Some(connection) = args.discover_models {
        let model = model.ok_or("--discover-models requires --model-config")?;
        println!(
            "{}",
            serde_json::to_string_pretty(&model.discover_catalog(&connection).await?)?
        );
        return Ok(());
    }
    let paths =
        RuntimePaths::resolve_with_runtime_dir(args.data_dir, args.runtime_dir, args.socket_path)?;
    let mut runtime = Runtime::open(paths)?;
    if let Some(model) = model {
        runtime = runtime.with_model(Arc::new(model));
    }
    ipc::serve(Arc::new(runtime)).await?;
    Ok(())
}
