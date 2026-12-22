//! Media generation interfaces and transports for image and video models.

use super::{Error, bad_response, check_status, endpoint::Endpoint, invalid, network};
use reqwest::{
    Method,
    header::{AUTHORIZATION, HeaderValue},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs::OpenOptions,
    future::Future,
    io::Write,
    path::{Path, PathBuf},
    pin::Pin,
    time::Duration,
};
use tokio::{sync::watch, time::timeout};

const MEDIA_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_MEDIA_BYTES: usize = 25 * 1024 * 1024;

pub type MediaFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, Error>> + Send + 'a>>;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct ImageGenerationRequest {
    pub model: String,
    pub prompt: String,
    pub size: Option<String>,
    pub quality: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct GeneratedImage {
    pub model: String,
    pub mime_type: String,
    pub bytes: Vec<u8>,
    pub estimated_cost_usd_micros: Option<u64>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct VideoGenerationRequest {
    pub model: String,
    pub prompt: String,
    pub seconds: Option<u8>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum VideoJobState {
    Pending,
    InProgress,
    Completed,
    Failed,
    Cancelled,
    Expired,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct VideoJobStatus {
    pub id: String,
    pub state: VideoJobState,
    pub progress: Option<u8>,
    pub mime_type: Option<String>,
    pub bytes: Option<Vec<u8>>,
    pub estimated_cost_usd_micros: Option<u64>,
}

pub trait MediaGenerationProvider: Send + Sync {
    fn provider_id(&self) -> &'static str;
    fn supports_images(&self) -> bool;
    fn supports_video(&self) -> bool;
    fn generate_image(&self, request: ImageGenerationRequest) -> MediaFuture<'_, GeneratedImage>;
    fn generate_video(&self, request: VideoGenerationRequest) -> MediaFuture<'_, VideoJobStatus>;
    fn poll_video(&self, job_id: &str) -> MediaFuture<'_, VideoJobStatus>;
}

pub struct OpenAiImagesProvider {
    endpoint: Endpoint,
    api_key_env: String,
}

impl OpenAiImagesProvider {
    pub fn new(
        base_url: &str,
        loopback: bool,
        api_key_env: impl Into<String>,
    ) -> Result<Self, Error> {
        Ok(Self {
            endpoint: Endpoint::new(base_url, loopback)?,
            api_key_env: api_key_env.into(),
        })
    }

    fn auth_header(&self) -> Result<HeaderValue, Error> {
        let secret = std::env::var(&self.api_key_env).map_err(|_| Error::AuthenticationRequired)?;
        if secret.trim().is_empty() {
            return Err(Error::AuthenticationRequired);
        }
        let mut header = HeaderValue::try_from(format!("Bearer {secret}"))
            .map_err(|_| Error::AuthenticationRequired)?;
        header.set_sensitive(true);
        Ok(header)
    }
}

impl MediaGenerationProvider for OpenAiImagesProvider {
    fn provider_id(&self) -> &'static str {
        "openai"
    }

    fn supports_images(&self) -> bool {
        true
    }

    fn supports_video(&self) -> bool {
        false
    }

    fn generate_image(&self, request: ImageGenerationRequest) -> MediaFuture<'_, GeneratedImage> {
        Box::pin(async move {
            if request.prompt.trim().is_empty() || request.model.trim().is_empty() {
                return Err(invalid("image request requires model and prompt"));
            }
            let auth = self.auth_header()?;
            let mut body = json!({
                "model": request.model,
                "prompt": request.prompt,
                "response_format": "b64_json"
            });
            if let Some(size) = &request.size {
                body["size"] = json!(size);
            }
            if let Some(quality) = &request.quality {
                body["quality"] = json!(quality);
            }
            let response = timeout(
                MEDIA_TIMEOUT,
                self.endpoint
                    .client
                    .request(Method::POST, self.endpoint.url("images/generations"))
                    .header(AUTHORIZATION, auth)
                    .json(&body)
                    .send(),
            )
            .await
            .map_err(|_| Error::Timeout)?
            .map_err(network)?;
            check_status(&response)?;
            let doc: Value = response
                .json()
                .await
                .map_err(|_| bad_response("invalid image response JSON"))?;
            let b64 = doc["data"][0]["b64_json"]
                .as_str()
                .ok_or_else(|| bad_response("missing b64_json image payload"))?;
            let bytes = decode_base64(b64)?;
            let mime_type = validate_image_bytes(&bytes)?.to_owned();
            Ok(GeneratedImage {
                model: request.model,
                mime_type,
                bytes,
                estimated_cost_usd_micros: None,
            })
        })
    }

    fn generate_video(&self, _request: VideoGenerationRequest) -> MediaFuture<'_, VideoJobStatus> {
        Box::pin(async {
            Err(invalid(
                "OpenAI Images API does not support video generation",
            ))
        })
    }

    fn poll_video(&self, _job_id: &str) -> MediaFuture<'_, VideoJobStatus> {
        Box::pin(async { Err(invalid("OpenAI Images API does not support video polling")) })
    }
}

pub struct OpenRouterMediaProvider {
    endpoint: Endpoint,
    api_key_env: String,
    zero_data_retention: bool,
    free_only: bool,
}

impl OpenRouterMediaProvider {
    pub fn new(
        base_url: &str,
        loopback: bool,
        api_key_env: impl Into<String>,
        zero_data_retention: bool,
        free_only: bool,
    ) -> Result<Self, Error> {
        Ok(Self {
            endpoint: Endpoint::new(base_url, loopback)?,
            api_key_env: api_key_env.into(),
            zero_data_retention,
            free_only,
        })
    }

    fn auth_header(&self) -> Result<HeaderValue, Error> {
        let secret = std::env::var(&self.api_key_env).map_err(|_| Error::AuthenticationRequired)?;
        if secret.trim().is_empty() {
            return Err(Error::AuthenticationRequired);
        }
        let mut header = HeaderValue::try_from(format!("Bearer {secret}"))
            .map_err(|_| Error::AuthenticationRequired)?;
        header.set_sensitive(true);
        Ok(header)
    }

    fn check_model(&self, model: &str) -> Result<(), Error> {
        if model.trim().is_empty() {
            return Err(invalid("media model ID cannot be empty"));
        }
        if self.free_only && !model.ends_with(":free") {
            return Err(invalid("free_only media provider rejects non-free models"));
        }
        Ok(())
    }
}

impl MediaGenerationProvider for OpenRouterMediaProvider {
    fn provider_id(&self) -> &'static str {
        "openrouter"
    }

    fn supports_images(&self) -> bool {
        true
    }

    fn supports_video(&self) -> bool {
        true
    }

    fn generate_image(&self, request: ImageGenerationRequest) -> MediaFuture<'_, GeneratedImage> {
        Box::pin(async move {
            self.check_model(&request.model)?;
            if request.prompt.trim().is_empty() {
                return Err(invalid("image prompt cannot be empty"));
            }
            let auth = self.auth_header()?;
            let mut body = json!({
                "model": request.model,
                "prompt": request.prompt,
                "response_format": "b64_json"
            });
            if self.zero_data_retention {
                body["provider"] = json!({"zdr": true, "allow_fallbacks": !self.free_only});
            } else if self.free_only {
                body["provider"] = json!({"allow_fallbacks": false});
            }
            let response = timeout(
                MEDIA_TIMEOUT,
                self.endpoint
                    .client
                    .request(Method::POST, self.endpoint.url("images"))
                    .header(AUTHORIZATION, auth)
                    .json(&body)
                    .send(),
            )
            .await
            .map_err(|_| Error::Timeout)?
            .map_err(network)?;
            check_status(&response)?;
            let doc: Value = response
                .json()
                .await
                .map_err(|_| bad_response("invalid OpenRouter image response"))?;
            let b64 = doc["data"][0]["b64_json"]
                .as_str()
                .ok_or_else(|| bad_response("missing b64_json image payload"))?;
            let bytes = decode_base64(b64)?;
            let mime_type = validate_image_bytes(&bytes)?.to_owned();
            let cost_micros = doc["usage"]["cost"]
                .as_f64()
                .filter(|c| *c >= 0.0 && c.is_finite())
                .map(|c| (c * 1_000_000.0).round() as u64);
            Ok(GeneratedImage {
                model: request.model,
                mime_type,
                bytes,
                estimated_cost_usd_micros: cost_micros,
            })
        })
    }

    fn generate_video(&self, request: VideoGenerationRequest) -> MediaFuture<'_, VideoJobStatus> {
        Box::pin(async move {
            self.check_model(&request.model)?;
            if request.prompt.trim().is_empty() {
                return Err(invalid("video prompt cannot be empty"));
            }
            let auth = self.auth_header()?;
            let mut body = json!({
                "model": request.model,
                "prompt": request.prompt,
                "seconds": request.seconds.unwrap_or(4)
            });
            if self.zero_data_retention {
                body["provider"] = json!({"zdr": true, "allow_fallbacks": !self.free_only});
            }
            let response = timeout(
                MEDIA_TIMEOUT,
                self.endpoint
                    .client
                    .request(Method::POST, self.endpoint.url("videos"))
                    .header(AUTHORIZATION, auth)
                    .json(&body)
                    .send(),
            )
            .await
            .map_err(|_| Error::Timeout)?
            .map_err(network)?;
            check_status(&response)?;
            let doc: Value = response
                .json()
                .await
                .map_err(|_| bad_response("invalid OpenRouter video job response"))?;
            parse_video_job(&doc)
        })
    }

    fn poll_video(&self, job_id: &str) -> MediaFuture<'_, VideoJobStatus> {
        let job_id = job_id.to_owned();
        Box::pin(async move {
            if job_id.is_empty()
                || job_id.len() > 200
                || !job_id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            {
                return Err(invalid("invalid video job ID"));
            }
            let auth = self.auth_header()?;
            let response = timeout(
                MEDIA_TIMEOUT,
                self.endpoint
                    .client
                    .request(Method::GET, self.endpoint.url(&format!("videos/{job_id}")))
                    .header(AUTHORIZATION, auth.clone())
                    .send(),
            )
            .await
            .map_err(|_| Error::Timeout)?
            .map_err(network)?;
            check_status(&response)?;
            let doc: Value = response
                .json()
                .await
                .map_err(|_| bad_response("invalid video poll response"))?;
            let mut job = parse_video_job(&doc)?;
            if job.state == VideoJobState::Completed {
                let mut dl = timeout(
                    MEDIA_TIMEOUT,
                    self.endpoint
                        .client
                        .request(
                            Method::GET,
                            self.endpoint.url(&format!("videos/{job_id}/content")),
                        )
                        .header(AUTHORIZATION, auth)
                        .send(),
                )
                .await
                .map_err(|_| Error::Timeout)?
                .map_err(network)?;
                check_status(&dl)?;
                let mut bytes = Vec::new();
                while let Some(chunk) = dl.chunk().await.map_err(network)? {
                    if bytes.len() + chunk.len() > MAX_MEDIA_BYTES {
                        return Err(bad_response("video payload exceeds limit"));
                    }
                    bytes.extend_from_slice(&chunk);
                }
                let mime = validate_video_bytes(&bytes)?;
                job.mime_type = Some(mime.to_owned());
                job.bytes = Some(bytes);
            }
            Ok(job)
        })
    }
}

fn parse_video_job(doc: &Value) -> Result<VideoJobStatus, Error> {
    let id = doc["id"]
        .as_str()
        .ok_or_else(|| bad_response("missing video job ID"))?
        .to_owned();
    let state = match doc["status"].as_str() {
        Some("pending") => VideoJobState::Pending,
        Some("in_progress") => VideoJobState::InProgress,
        Some("completed") => VideoJobState::Completed,
        Some("failed") => VideoJobState::Failed,
        Some("cancelled") => VideoJobState::Cancelled,
        Some("expired") => VideoJobState::Expired,
        _ => return Err(bad_response("unknown video job status")),
    };
    let progress = doc["progress"]
        .as_u64()
        .and_then(|n| u8::try_from(n).ok())
        .filter(|n| *n <= 100);
    let cost = doc["usage"]["cost"]
        .as_f64()
        .filter(|c| *c >= 0.0 && c.is_finite())
        .map(|c| (c * 1_000_000.0).round() as u64);
    Ok(VideoJobStatus {
        id,
        state,
        progress,
        mime_type: None,
        bytes: None,
        estimated_cost_usd_micros: cost,
    })
}

pub fn validate_image_bytes(bytes: &[u8]) -> Result<&'static str, Error> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Ok("image/png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Ok("image/jpeg")
    } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Ok("image/webp")
    } else {
        Err(bad_response("unrecognized or unsafe image content"))
    }
}

pub fn validate_video_bytes(bytes: &[u8]) -> Result<&'static str, Error> {
    if bytes.len() >= 12 && &bytes[4..8] == b"ftyp" {
        Ok("video/mp4")
    } else if bytes.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) {
        Ok("video/webm")
    } else {
        Err(bad_response("unrecognized or unsafe video content"))
    }
}

pub async fn generate_image_cancellable(
    provider: &dyn MediaGenerationProvider,
    request: ImageGenerationRequest,
    mut cancelled: watch::Receiver<bool>,
) -> Result<GeneratedImage, Error> {
    if *cancelled.borrow() {
        return Err(Error::Cancelled);
    }
    tokio::select! {
        biased;
        _ = cancelled.wait_for(|c| *c) => Err(Error::Cancelled),
        res = provider.generate_image(request) => res,
    }
}

pub fn persist_media_artifact(
    dir: &Path,
    filename: &str,
    bytes: &[u8],
) -> Result<(PathBuf, String), Error> {
    if filename.is_empty()
        || filename.contains('/')
        || filename.contains('\\')
        || filename == "."
        || filename == ".."
    {
        return Err(invalid("invalid media artifact filename"));
    }
    if let Ok(meta) = std::fs::symlink_metadata(dir)
        && meta.file_type().is_symlink()
    {
        return Err(invalid("refusing symlink media artifact directory"));
    }
    let target = dir.join(filename);
    let temp = dir.join(format!(".media-{}.tmp", uuid::Uuid::new_v4()));
    #[cfg(unix)]
    let mut file = {
        use std::os::unix::fs::OpenOptionsExt;
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temp)
            .map_err(|_| Error::Unavailable("failed to create media temp file".into()))?
    };
    #[cfg(not(unix))]
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .map_err(|_| Error::Unavailable("failed to create media temp file".into()))?;
    file.write_all(bytes)
        .and_then(|_| file.sync_all())
        .map_err(|_| Error::Unavailable("failed to write media artifact".into()))?;
    std::fs::rename(&temp, &target)
        .map_err(|_| Error::Unavailable("failed to commit media artifact".into()))?;
    let digest = hex::encode(Sha256::digest(bytes));
    Ok((target, digest))
}

fn decode_base64(input: &str) -> Result<Vec<u8>, Error> {
    let clean: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if !clean.len().is_multiple_of(4) {
        return Err(bad_response("invalid base64 length"));
    }
    let val = |b: u8| -> Result<u8, Error> {
        match b {
            b'A'..=b'Z' => Ok(b - b'A'),
            b'a'..=b'z' => Ok(b - b'a' + 26),
            b'0'..=b'9' => Ok(b - b'0' + 52),
            b'+' => Ok(62),
            b'/' => Ok(63),
            _ => Err(bad_response("invalid base64 character")),
        }
    };
    let mut out = Vec::with_capacity(clean.len() / 4 * 3);
    for chunk in clean.as_chunks::<4>().0 {
        let a = val(chunk[0])?;
        let b = val(chunk[1])?;
        let c = if chunk[2] == b'=' { 0 } else { val(chunk[2])? };
        let d = if chunk[3] == b'=' { 0 } else { val(chunk[3])? };
        out.push((a << 2) | (b >> 4));
        if chunk[2] != b'=' {
            out.push((b << 4) | (c >> 2));
        }
        if chunk[3] != b'=' {
            out.push((c << 6) | d);
        }
    }
    Ok(out)
}
