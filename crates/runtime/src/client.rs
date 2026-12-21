use crate::error::{Result, RuntimeError};
use crate::paths::RuntimePaths;
use serde_json::from_slice;
use std::path::PathBuf;
use std::time::Duration;
use tasselbot_protocol::{
    MAX_FRAME_BYTES, PROTOCOL_VERSION, Request, RequestEnvelope, Response, ResponseEnvelope,
};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;
use uuid::Uuid;

const CLIENT_REQUEST_DEADLINE: Duration = Duration::from_secs(35);

#[derive(Clone, Debug)]
pub struct IpcClient {
    socket_path: PathBuf,
    token_path: PathBuf,
    request_deadline: Duration,
}

impl IpcClient {
    pub fn new(paths: &RuntimePaths) -> Self {
        Self {
            socket_path: paths.socket_path.clone(),
            token_path: paths.auth_token_path.clone(),
            request_deadline: CLIENT_REQUEST_DEADLINE,
        }
    }

    pub fn from_paths(socket_path: PathBuf, token_path: PathBuf) -> Self {
        Self {
            socket_path,
            token_path,
            request_deadline: CLIENT_REQUEST_DEADLINE,
        }
    }

    pub fn with_request_deadline(mut self, deadline: Duration) -> Self {
        self.request_deadline = deadline;
        self
    }

    pub async fn request(&self, request: Request) -> Result<Response> {
        self.request_with_version(request, PROTOCOL_VERSION, Uuid::new_v4().to_string())
            .await
    }

    pub async fn request_with_version(
        &self,
        request: Request,
        protocol_version: u16,
        request_id: String,
    ) -> Result<Response> {
        tokio::time::timeout(
            self.request_deadline,
            self.request_inner(request, protocol_version, request_id),
        )
        .await
        .map_err(|_| RuntimeError::Timeout)?
    }

    async fn request_inner(
        &self,
        request: Request,
        protocol_version: u16,
        request_id: String,
    ) -> Result<Response> {
        let token = tokio::fs::read_to_string(&self.token_path).await?;
        let token = token.trim().to_string();
        if token.len() != 64 || !token.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(RuntimeError::InvalidRequest(
                "local IPC authentication token is malformed".into(),
            ));
        }
        let mut stream = UnixStream::connect(&self.socket_path).await?;
        let envelope = RequestEnvelope {
            protocol_version,
            request_id: request_id.clone(),
            auth_token: token,
            request,
        };
        let mut frame = serde_json::to_vec(&envelope)?;
        frame.push(b'\n');
        if frame.len() > MAX_FRAME_BYTES {
            return Err(RuntimeError::InvalidRequest(
                "IPC request exceeds the frame limit".into(),
            ));
        }
        stream.write_all(&frame).await?;
        stream.shutdown().await?;
        let reader = BufReader::new(stream);
        let mut response_frame = Vec::new();
        let read = reader
            .take((MAX_FRAME_BYTES + 1) as u64)
            .read_until(b'\n', &mut response_frame)
            .await?;
        if read == 0
            || response_frame.len() > MAX_FRAME_BYTES
            || response_frame.last() != Some(&b'\n')
        {
            return Err(RuntimeError::Protocol(
                "runtime returned an empty or oversized response".into(),
            ));
        }
        let response: ResponseEnvelope = from_slice(&response_frame)?;
        if response.protocol_version != PROTOCOL_VERSION {
            return Err(RuntimeError::Protocol(format!(
                "runtime response version {} is not supported by client version {}",
                response.protocol_version, PROTOCOL_VERSION
            )));
        }
        if response.request_id != request_id {
            return Err(RuntimeError::Protocol(
                "runtime response request ID did not match".into(),
            ));
        }
        match (response.response, response.error) {
            (Some(value), None) => Ok(value),
            (None, Some(error)) => Err(RuntimeError::Protocol(format!(
                "{:?}: {}{}",
                error.code,
                error.message,
                if error.retryable { " (retryable)" } else { "" }
            ))),
            _ => Err(RuntimeError::Protocol(
                "runtime response must contain exactly one of response or error".into(),
            )),
        }
    }
}
