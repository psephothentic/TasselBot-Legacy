use crate::error::{Result, RuntimeError};
use crate::runtime::Runtime;
use serde_json::Value;
use std::fs;
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::sync::Arc;
use tasselbot_protocol::{ErrorCode, MAX_FRAME_BYTES, ResponseEnvelope, WireError};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::task::JoinSet;
use tracing::{error, info, warn};

pub async fn serve(runtime: Arc<Runtime>) -> Result<()> {
    let socket_path = runtime.paths().socket_path.clone();
    if let Some(parent) = socket_path.parent() {
        crate::paths::ensure_private_dir(parent)?;
    }
    remove_stale_socket(&socket_path)?;
    let listener = UnixListener::bind(&socket_path)?;
    fs::set_permissions(&socket_path, fs::Permissions::from_mode(0o600))?;
    info!(path = %socket_path.display(), "runtime IPC listener ready");

    let mut handlers = JoinSet::new();
    let mut stop_poll = tokio::time::interval(std::time::Duration::from_millis(100));
    #[cfg(unix)]
    let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    loop {
        tokio::select! {
            _ = stop_poll.tick() => {
                if runtime.is_stopping() { break; }
            }
            _ = tokio::signal::ctrl_c() => {
                info!("shutdown signal received");
                runtime.graceful_shutdown()?;
                break;
            }
            #[cfg(unix)]
            _ = terminate.recv() => {
                info!("termination signal received");
                runtime.graceful_shutdown()?;
                break;
            }
            accepted = listener.accept() => {
                match accepted {
                    Ok((stream, _address)) => {
                        let runtime = runtime.clone();
                        handlers.spawn(async move {
                            if let Err(error) = handle_connection(stream, runtime).await {
                                warn!(error = %error, "IPC connection ended with an error");
                            }
                        });
                    }
                    Err(error) => error!(error = %error, "IPC accept failed"),
                }
            }
            Some(joined) = handlers.join_next(), if !handlers.is_empty() => {
                if let Err(error) = joined { warn!(error = %error, "IPC handler task failed"); }
            }
        }
    }
    while handlers.join_next().await.is_some() {}
    drop(listener);
    match fs::remove_file(&socket_path) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => warn!(error = %error, "could not remove IPC socket"),
    }
    Ok(())
}

fn remove_stale_socket(path: &std::path::Path) -> Result<()> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error.into()),
    };
    if !metadata.file_type().is_socket() {
        return Err(RuntimeError::PermissionRequired(format!(
            "refusing to replace non-socket IPC path {}",
            path.display()
        )));
    }
    match std::os::unix::net::UnixStream::connect(path) {
        Ok(_) => Err(RuntimeError::Conflict(
            "another runtime service already owns the IPC socket".into(),
        )),
        Err(error)
            if matches!(
                error.kind(),
                std::io::ErrorKind::ConnectionRefused | std::io::ErrorKind::NotFound
            ) =>
        {
            fs::remove_file(path)?;
            Ok(())
        }
        Err(error) => Err(error.into()),
    }
}

async fn handle_connection(stream: UnixStream, runtime: Arc<Runtime>) -> Result<()> {
    let (read_half, mut write_half) = stream.into_split();
    let mut frame = Vec::new();
    let read = BufReader::new(read_half)
        .take((MAX_FRAME_BYTES + 1) as u64)
        .read_until(b'\n', &mut frame)
        .await?;
    if read == 0 {
        return Ok(());
    }
    let response = if frame.len() > MAX_FRAME_BYTES {
        ResponseEnvelope::failure(
            String::new(),
            WireError {
                code: ErrorCode::InvalidRequest,
                message: "IPC frame exceeds the 1 MiB limit".into(),
                retryable: false,
            },
        )
    } else {
        match serde_json::from_slice::<tasselbot_protocol::RequestEnvelope>(&frame) {
            Ok(request) => runtime.handle(request).await,
            Err(error) => {
                let request_id = serde_json::from_slice::<Value>(&frame)
                    .ok()
                    .and_then(|value| {
                        value
                            .get("request_id")
                            .and_then(Value::as_str)
                            .map(str::to_string)
                    })
                    .unwrap_or_default();
                ResponseEnvelope::failure(
                    request_id,
                    WireError {
                        code: ErrorCode::InvalidRequest,
                        message: format!("malformed request envelope: {error}"),
                        retryable: false,
                    },
                )
            }
        }
    };
    let mut response_frame = serde_json::to_vec(&response)?;
    response_frame.push(b'\n');
    write_half.write_all(&response_frame).await?;
    write_half.shutdown().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn stale_socket_path_is_removed_but_regular_file_is_preserved() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("runtime.sock");
        fs::write(&path, "do not replace").unwrap();
        assert!(remove_stale_socket(&path).is_err());
        assert_eq!(fs::read_to_string(path).unwrap(), "do not replace");
    }
}
