//! Provider credential lifecycle, OAuth PKCE / Device Code, macOS Keychain, and AWS SigV4.

use super::{Error, invalid};
use chrono::Utc;
use hmac::{Hmac, Mac};
use reqwest::{
    Client, Method,
    header::{AUTHORIZATION, CONTENT_TYPE, HeaderMap, HeaderName, HeaderValue},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    process::Command,
    sync::{Arc, RwLock},
    time::Duration,
};
use tokio::time::timeout;

type HmacSha256 = Hmac<Sha256>;

const KEYCHAIN_SERVICE: &str = "com.tasselbot.model-credentials";
const OAUTH_TIMEOUT: Duration = Duration::from_secs(15);
const EXPIRY_SKEW_MS: i64 = 5 * 60 * 1000;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum StoredCredential {
    ApiKey {
        key: String,
    },
    OAuthToken {
        access_token: String,
        refresh_token: Option<String>,
        expires_at_unix_ms: Option<i64>,
        token_url: String,
        client_id: Option<String>,
    },
    AwsIam {
        access_key_id: String,
        secret_access_key: String,
        session_token: Option<String>,
        region: String,
    },
    GoogleAdc {
        access_token: String,
        project_id: String,
        expires_at_unix_ms: Option<i64>,
    },
    CliSession,
    Keyless,
}

impl StoredCredential {
    pub fn is_expired(&self, now_unix_ms: i64) -> bool {
        match self {
            Self::OAuthToken {
                expires_at_unix_ms: Some(exp),
                ..
            }
            | Self::GoogleAdc {
                expires_at_unix_ms: Some(exp),
                ..
            } => now_unix_ms.saturating_add(EXPIRY_SKEW_MS) >= *exp,
            _ => false,
        }
    }
}

pub trait CredentialStore: Send + Sync {
    fn save(&self, connection_id: &str, credential: &StoredCredential) -> Result<(), Error>;
    fn load(&self, connection_id: &str) -> Result<Option<StoredCredential>, Error>;
    fn delete(&self, connection_id: &str) -> Result<(), Error>;
}

#[derive(Default)]
pub struct InMemoryCredentialStore {
    entries: Arc<RwLock<HashMap<String, StoredCredential>>>,
}

impl CredentialStore for InMemoryCredentialStore {
    fn save(&self, connection_id: &str, credential: &StoredCredential) -> Result<(), Error> {
        self.entries
            .write()
            .map_err(|_| Error::Unavailable("credential store lock poisoned".into()))?
            .insert(connection_id.to_owned(), credential.clone());
        Ok(())
    }

    fn load(&self, connection_id: &str) -> Result<Option<StoredCredential>, Error> {
        Ok(self
            .entries
            .read()
            .map_err(|_| Error::Unavailable("credential store lock poisoned".into()))?
            .get(connection_id)
            .cloned())
    }

    fn delete(&self, connection_id: &str) -> Result<(), Error> {
        self.entries
            .write()
            .map_err(|_| Error::Unavailable("credential store lock poisoned".into()))?
            .remove(connection_id);
        Ok(())
    }
}

/// Secure macOS Keychain storage backed by `/usr/bin/security`.
/// Secrets are passed via `-w` or hex-encoded JSON and never logged.
pub struct MacOsKeychainStore {
    service: String,
}

impl Default for MacOsKeychainStore {
    fn default() -> Self {
        Self {
            service: KEYCHAIN_SERVICE.to_owned(),
        }
    }
}

impl CredentialStore for MacOsKeychainStore {
    fn save(&self, connection_id: &str, credential: &StoredCredential) -> Result<(), Error> {
        let encoded = hex::encode(
            serde_json::to_vec(credential)
                .map_err(|_| invalid("failed to serialize credential"))?,
        );
        let output = Command::new("/usr/bin/security")
            .args([
                "add-generic-password",
                "-U",
                "-a",
                connection_id,
                "-s",
                &self.service,
                "-w",
                &encoded,
            ])
            .output()
            .map_err(|_| Error::Unavailable("macOS keychain unavailable".into()))?;
        if !output.status.success() {
            return Err(Error::Unavailable("macOS keychain write failed".into()));
        }
        Ok(())
    }

    fn load(&self, connection_id: &str) -> Result<Option<StoredCredential>, Error> {
        let output = Command::new("/usr/bin/security")
            .args([
                "find-generic-password",
                "-a",
                connection_id,
                "-s",
                &self.service,
                "-w",
            ])
            .output()
            .map_err(|_| Error::Unavailable("macOS keychain unavailable".into()))?;
        if !output.status.success() {
            return Ok(None);
        }
        let raw = String::from_utf8(output.stdout)
            .map_err(|_| Error::InvalidResponse("invalid keychain encoding".into()))?;
        let trimmed = raw.trim();
        let bytes = hex::decode(trimmed)
            .map_err(|_| Error::InvalidResponse("invalid keychain payload".into()))?;
        let cred = serde_json::from_slice(&bytes)
            .map_err(|_| Error::InvalidResponse("invalid keychain credential".into()))?;
        Ok(Some(cred))
    }

    fn delete(&self, connection_id: &str) -> Result<(), Error> {
        let _ = Command::new("/usr/bin/security")
            .args([
                "delete-generic-password",
                "-a",
                connection_id,
                "-s",
                &self.service,
            ])
            .output();
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PkceChallenge {
    pub verifier: String,
    pub challenge: String,
    pub authorize_url: String,
}

pub fn start_pkce(
    authorize_base: &str,
    client_id: Option<&str>,
    redirect_uri: &str,
    scope: &str,
    state: &str,
    verifier_bytes: &[u8],
) -> Result<PkceChallenge, Error> {
    let verifier = base64url(verifier_bytes);
    let challenge = base64url(&Sha256::digest(verifier.as_bytes()));
    let mut url =
        reqwest::Url::parse(authorize_base).map_err(|_| invalid("invalid OAuth authorize URL"))?;
    {
        let mut query = url.query_pairs_mut();
        if let Some(cid) = client_id {
            query.append_pair("client_id", cid);
        }
        query
            .append_pair("response_type", "code")
            .append_pair("redirect_uri", redirect_uri)
            .append_pair("callback_url", redirect_uri)
            .append_pair("code_challenge", &challenge)
            .append_pair("code_challenge_method", "S256")
            .append_pair("state", state);
        if !scope.is_empty() {
            query.append_pair("scope", scope);
        }
    }
    Ok(PkceChallenge {
        verifier,
        challenge,
        authorize_url: url.to_string(),
    })
}

pub async fn exchange_pkce_code(
    client: &Client,
    token_url: &str,
    client_id: Option<&str>,
    code: &str,
    verifier: &str,
    redirect_uri: &str,
) -> Result<StoredCredential, Error> {
    let mut body = serde_json::Map::new();
    body.insert("grant_type".into(), "authorization_code".into());
    body.insert("code".into(), code.into());
    body.insert("code_verifier".into(), verifier.into());
    body.insert("code_challenge_method".into(), "S256".into());
    body.insert("redirect_uri".into(), redirect_uri.into());
    if let Some(cid) = client_id {
        body.insert("client_id".into(), cid.into());
    }
    oauth_token_request(
        client,
        token_url,
        client_id,
        serde_json::Value::Object(body),
    )
    .await
}

pub async fn refresh_oauth_token(
    client: &Client,
    credential: &StoredCredential,
) -> Result<StoredCredential, Error> {
    let StoredCredential::OAuthToken {
        refresh_token: Some(refresh),
        token_url,
        client_id,
        ..
    } = credential
    else {
        return Err(Error::AuthenticationRequired);
    };
    let mut body = serde_json::Map::new();
    body.insert("grant_type".into(), "refresh_token".into());
    body.insert("refresh_token".into(), refresh.clone().into());
    if let Some(cid) = client_id {
        body.insert("client_id".into(), cid.clone().into());
    }
    oauth_token_request(
        client,
        token_url,
        client_id.as_deref(),
        serde_json::Value::Object(body),
    )
    .await
}

pub async fn revoke_oauth_token(
    client: &Client,
    revoke_url: &str,
    token: &str,
) -> Result<(), Error> {
    let response = timeout(
        OAUTH_TIMEOUT,
        client.post(revoke_url).form(&[("token", token)]).send(),
    )
    .await
    .map_err(|_| Error::Timeout)?
    .map_err(|_| Error::Unavailable("OAuth revocation transport failed".into()))?;
    if response.status().is_success() || response.status().as_u16() == 400 {
        Ok(())
    } else {
        Err(Error::Rejected(format!(
            "HTTP {}",
            response.status().as_u16()
        )))
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct DeviceCodePrompt {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub interval_seconds: u64,
    pub expires_in_seconds: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DevicePollStatus {
    Pending,
    SlowDown,
    Authorized(StoredCredential),
}

pub async fn start_device_code(
    client: &Client,
    device_url: &str,
    client_id: &str,
    scope: &str,
) -> Result<DeviceCodePrompt, Error> {
    let response = timeout(
        OAUTH_TIMEOUT,
        client
            .post(device_url)
            .header("accept", "application/json")
            .form(&[("client_id", client_id), ("scope", scope)])
            .send(),
    )
    .await
    .map_err(|_| Error::Timeout)?
    .map_err(|_| Error::Unavailable("OAuth device flow failed".into()))?;
    if !response.status().is_success() {
        return Err(Error::Rejected(format!(
            "HTTP {}",
            response.status().as_u16()
        )));
    }
    let json: serde_json::Value = response
        .json()
        .await
        .map_err(|_| Error::InvalidResponse("invalid device code response".into()))?;
    let device_code = json["device_code"]
        .as_str()
        .ok_or_else(|| Error::InvalidResponse("missing device_code".into()))?
        .to_owned();
    let user_code = json["user_code"]
        .as_str()
        .ok_or_else(|| Error::InvalidResponse("missing user_code".into()))?
        .to_owned();
    let verification_uri = json["verification_uri"]
        .as_str()
        .ok_or_else(|| Error::InvalidResponse("missing verification_uri".into()))?
        .to_owned();
    Ok(DeviceCodePrompt {
        device_code,
        user_code,
        verification_uri,
        interval_seconds: json["interval"].as_u64().unwrap_or(5).max(1),
        expires_in_seconds: json["expires_in"].as_u64().unwrap_or(900),
    })
}

pub async fn poll_device_token(
    client: &Client,
    token_url: &str,
    client_id: &str,
    device_code: &str,
) -> Result<DevicePollStatus, Error> {
    let response = timeout(
        OAUTH_TIMEOUT,
        client
            .post(token_url)
            .header("accept", "application/json")
            .form(&[
                ("client_id", client_id),
                ("device_code", device_code),
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
            ])
            .send(),
    )
    .await
    .map_err(|_| Error::Timeout)?
    .map_err(|_| Error::Unavailable("OAuth token poll failed".into()))?;
    let status = response.status().as_u16();
    let json: serde_json::Value = response
        .json()
        .await
        .map_err(|_| Error::InvalidResponse("invalid OAuth token response".into()))?;
    if (200..300).contains(&status)
        && let Some(access) = json["access_token"].as_str()
    {
        return Ok(DevicePollStatus::Authorized(parse_token_json(
            access,
            &json,
            token_url,
            Some(client_id),
        )));
    }
    match json["error"].as_str() {
        Some("authorization_pending") => Ok(DevicePollStatus::Pending),
        Some("slow_down") => Ok(DevicePollStatus::SlowDown),
        Some("access_denied") | Some("expired_token") => Err(Error::AuthenticationRequired),
        _ => Err(Error::Rejected(format!("HTTP {status}"))),
    }
}

async fn oauth_token_request(
    client: &Client,
    token_url: &str,
    client_id: Option<&str>,
    body: serde_json::Value,
) -> Result<StoredCredential, Error> {
    let response = timeout(
        OAUTH_TIMEOUT,
        client
            .post(token_url)
            .header("accept", "application/json")
            .json(&body)
            .send(),
    )
    .await
    .map_err(|_| Error::Timeout)?
    .map_err(|_| Error::Unavailable("OAuth token request failed".into()))?;
    if !response.status().is_success() {
        return Err(Error::AuthenticationRequired);
    }
    let json: serde_json::Value = response
        .json()
        .await
        .map_err(|_| Error::InvalidResponse("invalid OAuth token JSON".into()))?;
    let access = json["access_token"]
        .as_str()
        .or_else(|| json["key"].as_str())
        .ok_or(Error::AuthenticationRequired)?;
    Ok(parse_token_json(access, &json, token_url, client_id))
}

fn parse_token_json(
    access: &str,
    json: &serde_json::Value,
    token_url: &str,
    client_id: Option<&str>,
) -> StoredCredential {
    let expires_at_unix_ms = json["expires_in"]
        .as_i64()
        .filter(|secs| *secs > 0)
        .map(|secs| Utc::now().timestamp_millis().saturating_add(secs * 1000));
    StoredCredential::OAuthToken {
        access_token: access.to_owned(),
        refresh_token: json["refresh_token"].as_str().map(ToOwned::to_owned),
        expires_at_unix_ms,
        token_url: token_url.to_owned(),
        client_id: client_id.map(ToOwned::to_owned),
    }
}

/// Sign an Amazon Bedrock Runtime HTTP request using AWS SigV4.
pub fn sign_bedrock_request(
    method: &Method,
    url: &reqwest::Url,
    body: &[u8],
    access_key_id: &str,
    secret_access_key: &str,
    session_token: Option<&str>,
    region: &str,
) -> Result<HeaderMap, Error> {
    sign_bedrock_request_at(
        method,
        url,
        body,
        access_key_id,
        secret_access_key,
        session_token,
        region,
        Utc::now(),
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn sign_bedrock_request_at(
    method: &Method,
    url: &reqwest::Url,
    body: &[u8],
    access_key_id: &str,
    secret_access_key: &str,
    session_token: Option<&str>,
    region: &str,
    now: chrono::DateTime<Utc>,
) -> Result<HeaderMap, Error> {
    let host = url
        .host_str()
        .ok_or_else(|| invalid("Bedrock URL missing host"))?;
    let amz_date = now.format("%Y%m%dT%H%M%SZ").to_string();
    let date_stamp = now.format("%Y%m%d").to_string();
    let payload_hash = hex::encode(Sha256::digest(body));

    let mut headers = HeaderMap::new();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    headers.insert(
        HeaderName::from_static("host"),
        HeaderValue::from_str(host).map_err(|_| invalid("invalid Bedrock host"))?,
    );
    headers.insert(
        HeaderName::from_static("x-amz-date"),
        HeaderValue::from_str(&amz_date).map_err(|_| invalid("invalid date"))?,
    );
    headers.insert(
        HeaderName::from_static("x-amz-content-sha256"),
        HeaderValue::from_str(&payload_hash).map_err(|_| invalid("invalid hash"))?,
    );
    if let Some(token) = session_token {
        let mut val = HeaderValue::from_str(token).map_err(|_| Error::AuthenticationRequired)?;
        val.set_sensitive(true);
        headers.insert(HeaderName::from_static("x-amz-security-token"), val);
    }

    let mut signed_names = vec!["content-type", "host", "x-amz-content-sha256", "x-amz-date"];
    if session_token.is_some() {
        signed_names.push("x-amz-security-token");
    }
    signed_names.sort_unstable();
    let canonical_headers: String = signed_names
        .iter()
        .map(|name| {
            let val = headers
                .get(*name)
                .and_then(|v| v.to_str().ok())
                .unwrap_or_default()
                .trim();
            format!("{name}:{val}\n")
        })
        .collect();
    let signed_headers = signed_names.join(";");
    let canonical_uri = url.path();
    let canonical_query = url.query().unwrap_or_default();
    let canonical_request = format!(
        "{}\n{canonical_uri}\n{canonical_query}\n{canonical_headers}\n{signed_headers}\n{payload_hash}",
        method.as_str()
    );
    let scope = format!("{date_stamp}/{region}/bedrock/aws4_request");
    let string_to_sign = format!(
        "AWS4-HMAC-SHA256\n{amz_date}\n{scope}\n{}",
        hex::encode(Sha256::digest(canonical_request.as_bytes()))
    );

    let k_date = hmac_sha256(
        format!("AWS4{secret_access_key}").as_bytes(),
        date_stamp.as_bytes(),
    )?;
    let k_region = hmac_sha256(&k_date, region.as_bytes())?;
    let k_service = hmac_sha256(&k_region, b"bedrock")?;
    let k_signing = hmac_sha256(&k_service, b"aws4_request")?;
    let signature = hex::encode(hmac_sha256(&k_signing, string_to_sign.as_bytes())?);

    let auth_header = format!(
        "AWS4-HMAC-SHA256 Credential={access_key_id}/{scope}, SignedHeaders={signed_headers}, Signature={signature}"
    );
    let mut auth_value =
        HeaderValue::from_str(&auth_header).map_err(|_| Error::AuthenticationRequired)?;
    auth_value.set_sensitive(true);
    headers.insert(AUTHORIZATION, auth_value);
    Ok(headers)
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> Result<Vec<u8>, Error> {
    let mut mac = HmacSha256::new_from_slice(key).map_err(|_| invalid("invalid HMAC key"))?;
    mac.update(data);
    Ok(mac.finalize().into_bytes().to_vec())
}

fn base64url(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 63) as usize] as char);
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 63) as usize] as char);
        }
    }
    out
}
