use crate::error::{Result, RuntimeError};
use crate::runtime::{Runtime, agent::Supervisor};
use serde_json::Value;
use std::fs;
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::sync::Arc;
use std::time::Duration;
use tasselbot_protocol::{ErrorCode, MAX_FRAME_BYTES, ResponseEnvelope, WireError};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;
use tracing::{error, info, warn};

const MAX_CONNECTIONS: usize = 64;
const FRAME_READ_DEADLINE: Duration = Duration::from_secs(5);
const REQUEST_DEADLINE: Duration = Duration::from_secs(30);
const RESPONSE_WRITE_DEADLINE: Duration = Duration::from_secs(5);
const SHUTDOWN_DEADLINE: Duration = Duration::from_secs(2);

pub async fn serve(runtime: Arc<Runtime>) -> Result<()> {
    let socket_path = runtime.socket_path().to_path_buf();
    crate::paths::ensure_private_dir(
        socket_path
            .parent()
            .ok_or_else(|| RuntimeError::InvalidRequest("socket path has no parent".into()))?,
    )?;
    remove_stale_socket(&socket_path)?;
    let listener = UnixListener::bind(&socket_path)?;
    fs::set_permissions(&socket_path, fs::Permissions::from_mode(0o600))?;
    if let Err(error) = runtime.activate().await {
        drop(listener);
        let _ = fs::remove_file(&socket_path);
        return Err(error);
    }
    info!(path = %socket_path.display(), "runtime IPC listener ready");

    let connection_slots = Arc::new(Semaphore::new(MAX_CONNECTIONS));
    let mut handlers = JoinSet::new();
    let mut agents = Supervisor::default();
    let mut stop_poll = tokio::time::interval(Duration::from_millis(100));
    #[cfg(unix)]
    let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    loop {
        tokio::select! {
            _ = stop_poll.tick() => {
                if runtime.is_stopping() { break; }
                if let Err(error) = agents.poll(&runtime) {
                    warn!(%error, "agent supervision interrupted");
                }
            }
            _ = tokio::signal::ctrl_c() => {
                info!("shutdown signal received");
                runtime.graceful_shutdown().await?;
                break;
            }
            #[cfg(unix)]
            _ = terminate.recv() => {
                info!("termination signal received");
                runtime.graceful_shutdown().await?;
                break;
            }
            accepted = listener.accept() => {
                match accepted {
                    Ok((stream, _address)) => {
                        match connection_slots.clone().try_acquire_owned() {
                            Ok(slot) => {
                                let runtime = runtime.clone();
                                handlers.spawn(async move {
                                    let _slot = slot;
                                    if let Err(error) = handle_connection(stream, runtime).await {
                                        warn!(error = %error, "IPC connection ended with an error");
                                    }
                                });
                            }
                            Err(_) => {
                                warn!("IPC connection limit reached; rejecting connection");
                                drop(stream);
                            }
                        }
                    }
                    Err(error) => error!(error = %error, "IPC accept failed"),
                }
            }
            Some(joined) = handlers.join_next(), if !handlers.is_empty() => {
                if let Err(error) = joined { warn!(error = %error, "IPC handler task failed"); }
            }
        }
    }

    drop(listener);
    agents.shutdown().await;
    let drain = async { while handlers.join_next().await.is_some() {} };
    if tokio::time::timeout(SHUTDOWN_DEADLINE, drain)
        .await
        .is_err()
    {
        warn!("IPC handlers exceeded shutdown deadline; aborting outstanding connections");
        handlers.abort_all();
        while handlers.join_next().await.is_some() {}
    }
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
    let read = tokio::time::timeout(
        FRAME_READ_DEADLINE,
        BufReader::new(read_half)
            .take((MAX_FRAME_BYTES + 1) as u64)
            .read_until(b'\n', &mut frame),
    )
    .await;

    let response = match read {
        Err(_) => failure(
            String::new(),
            ErrorCode::InvalidRequest,
            "IPC request frame deadline elapsed",
            false,
        ),
        Ok(Err(error)) => return Err(error.into()),
        Ok(Ok(0)) => return Ok(()),
        Ok(Ok(_)) if frame.len() > MAX_FRAME_BYTES => failure(
            String::new(),
            ErrorCode::InvalidRequest,
            "IPC frame exceeds the 1 MiB limit",
            false,
        ),
        Ok(Ok(_)) if frame.last() != Some(&b'\n') => failure(
            request_id_from_frame(&frame),
            ErrorCode::InvalidRequest,
            "incomplete IPC frame: newline terminator is required",
            false,
        ),
        Ok(Ok(_)) => match serde_json::from_slice::<tasselbot_protocol::RequestEnvelope>(&frame) {
            Ok(request) => {
                let request_id = request.request_id.clone();
                match tokio::time::timeout(REQUEST_DEADLINE, runtime.handle(request)).await {
                    Ok(response) => response,
                    Err(_) => failure(
                        request_id,
                        ErrorCode::RuntimeUnavailable,
                        "request execution deadline elapsed; the runtime will reconcile any persisted dispatch",
                        true,
                    ),
                }
            }
            Err(error) => failure(
                request_id_from_frame(&frame),
                ErrorCode::InvalidRequest,
                &format!("malformed request envelope: {error}"),
                false,
            ),
        },
    };

    let mut response_frame = serde_json::to_vec(&response)?;
    response_frame.push(b'\n');
    if response_frame.len() > MAX_FRAME_BYTES {
        response_frame = serde_json::to_vec(&failure(
            response.request_id,
            ErrorCode::Internal,
            "runtime response exceeds the 1 MiB limit",
            false,
        ))?;
        response_frame.push(b'\n');
    }
    tokio::time::timeout(RESPONSE_WRITE_DEADLINE, async {
        write_half.write_all(&response_frame).await?;
        write_half.shutdown().await
    })
    .await
    .map_err(|_| RuntimeError::Protocol("IPC response write deadline elapsed".into()))??;
    Ok(())
}

fn failure(
    request_id: String,
    code: ErrorCode,
    message: &str,
    retryable: bool,
) -> ResponseEnvelope {
    ResponseEnvelope::failure(
        request_id,
        WireError {
            code,
            message: message.to_string(),
            retryable,
        },
    )
}

fn request_id_from_frame(frame: &[u8]) -> String {
    serde_json::from_slice::<Value>(frame)
        .ok()
        .and_then(|value| {
            value
                .get("request_id")
                .and_then(Value::as_str)
                .map(str::to_string)
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::IpcClient;
    use crate::paths::RuntimePaths;
    use std::time::Instant;
    use tempfile::tempdir;
    use tokio::io::{AsyncBufReadExt, AsyncReadExt};

    #[test]
    fn stale_socket_path_is_removed_but_regular_file_is_preserved() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("runtime.sock");
        fs::write(&path, "do not replace").unwrap();
        assert!(remove_stale_socket(&path).is_err());
        assert_eq!(fs::read_to_string(path).unwrap(), "do not replace");
    }

    #[tokio::test]
    async fn incomplete_frame_is_rejected_without_waiting_for_another_client() {
        let directory = tempdir().unwrap();
        let paths = RuntimePaths::resolve(
            Some(directory.path().join("data")),
            Some(directory.path().join("run/runtime.sock")),
        )
        .unwrap();
        let runtime = Arc::new(Runtime::open(paths).unwrap());
        let (server, client) = UnixStream::pair().unwrap();
        let handler = tokio::spawn(handle_connection(server, runtime));
        let mut client = client;
        client.write_all(b"{\"protocol_version\":1").await.unwrap();
        client.shutdown().await.unwrap();
        let mut response = Vec::new();
        client.read_to_end(&mut response).await.unwrap();
        let parsed: ResponseEnvelope = serde_json::from_slice(&response).unwrap();
        assert_eq!(parsed.error.unwrap().code, ErrorCode::InvalidRequest);
        handler.await.unwrap().unwrap();
    }

    #[tokio::test]
    async fn idle_connection_does_not_prevent_shutdown() {
        let directory = tempdir().unwrap();
        let paths = RuntimePaths::resolve(
            Some(directory.path().join("data")),
            Some(directory.path().join("run/runtime.sock")),
        )
        .unwrap();
        let runtime = Arc::new(Runtime::open(paths.clone()).unwrap());
        let socket = paths.socket_path.clone();
        let server = tokio::spawn(serve(runtime));
        let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
        while !socket.exists() {
            assert!(tokio::time::Instant::now() < deadline);
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let idle = UnixStream::connect(&socket).await.unwrap();
        let client = crate::client::IpcClient::new(&paths);
        let shutdown_started = Instant::now();
        client
            .request(tasselbot_protocol::Request::Shutdown)
            .await
            .unwrap();
        tokio::time::timeout(Duration::from_secs(3), server)
            .await
            .expect("server shutdown has a deadline")
            .unwrap()
            .unwrap();
        assert!(shutdown_started.elapsed() < Duration::from_secs(3));
        drop(idle);
    }

    #[tokio::test]
    async fn connection_limit_rejects_excess_idle_clients() {
        let directory = tempdir().unwrap();
        let paths = RuntimePaths::resolve(
            Some(directory.path().join("data")),
            Some(directory.path().join("run/runtime.sock")),
        )
        .unwrap();
        let runtime = Arc::new(Runtime::open(paths.clone()).unwrap());
        let socket = paths.socket_path.clone();
        let server = tokio::spawn(serve(runtime));
        let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
        while !socket.exists() {
            assert!(tokio::time::Instant::now() < deadline);
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let token = fs::read_to_string(&paths.auth_token_path)
            .unwrap()
            .trim()
            .to_string();
        let mut streams = Vec::new();
        for _ in 0..MAX_CONNECTIONS + 8 {
            streams.push(UnixStream::connect(&socket).await.unwrap());
        }

        let mut requests = JoinSet::new();
        for (index, mut stream) in streams.into_iter().enumerate() {
            let token = token.clone();
            requests.spawn(async move {
                let envelope = tasselbot_protocol::RequestEnvelope {
                    protocol_version: tasselbot_protocol::PROTOCOL_VERSION,
                    request_id: format!("bounded-{index}"),
                    auth_token: token,
                    request: tasselbot_protocol::Request::Health,
                };
                let mut frame = serde_json::to_vec(&envelope).unwrap();
                frame.push(b'\n');
                if stream.write_all(&frame).await.is_err() {
                    return false;
                }
                let _ = stream.shutdown().await;
                let mut response = Vec::new();
                if tokio::time::timeout(
                    Duration::from_secs(1),
                    BufReader::new(stream).read_until(b'\n', &mut response),
                )
                .await
                .is_err()
                {
                    return false;
                }
                serde_json::from_slice::<ResponseEnvelope>(&response)
                    .is_ok_and(|value| value.response.is_some())
            });
        }
        let mut successful = 0;
        while let Some(result) = requests.join_next().await {
            if result.unwrap() {
                successful += 1;
            }
        }
        assert_eq!(successful, MAX_CONNECTIONS);

        IpcClient::new(&paths)
            .request(tasselbot_protocol::Request::Shutdown)
            .await
            .unwrap();
        server.await.unwrap().unwrap();
    }

    #[tokio::test]
    async fn client_deadline_drops_timed_out_socket_and_reconnects_on_next_request() {
        let directory = tempdir().unwrap();
        let paths = RuntimePaths::resolve(
            Some(directory.path().join("data")),
            Some(directory.path().join("run/runtime.sock")),
        )
        .unwrap();
        paths.prepare().unwrap();
        let token = crate::paths::load_or_create_secret(&paths.auth_token_path, 32).unwrap();
        let token = hex::encode(token);
        let listener = UnixListener::bind(&paths.socket_path).unwrap();
        let server = tokio::spawn(async move {
            let (mut first, _) = listener.accept().await.unwrap();
            let mut ignored = Vec::new();
            BufReader::new(&mut first)
                .read_until(b'\n', &mut ignored)
                .await
                .unwrap();
            tokio::time::sleep(Duration::from_millis(100)).await;
            drop(first);

            let (mut second, _) = listener.accept().await.unwrap();
            let mut request_frame = Vec::new();
            BufReader::new(&mut second)
                .read_until(b'\n', &mut request_frame)
                .await
                .unwrap();
            let request: tasselbot_protocol::RequestEnvelope =
                serde_json::from_slice(&request_frame).unwrap();
            let response = ResponseEnvelope::success(
                request.request_id,
                tasselbot_protocol::Response::ProtocolVersion {
                    current: tasselbot_protocol::PROTOCOL_VERSION,
                    supported: vec![tasselbot_protocol::PROTOCOL_VERSION],
                },
            );
            let mut response_frame = serde_json::to_vec(&response).unwrap();
            response_frame.push(b'\n');
            second.write_all(&response_frame).await.unwrap();
        });
        fs::write(&paths.auth_token_path, format!("{token}\n")).unwrap();
        let client = IpcClient::new(&paths).with_request_deadline(Duration::from_millis(30));
        assert!(matches!(
            client.request(tasselbot_protocol::Request::Health).await,
            Err(RuntimeError::Timeout)
        ));
        let client = client.with_request_deadline(Duration::from_secs(1));
        assert!(matches!(
            client
                .request(tasselbot_protocol::Request::Health)
                .await
                .unwrap(),
            tasselbot_protocol::Response::ProtocolVersion { .. }
        ));
        server.await.unwrap();
    }
}
