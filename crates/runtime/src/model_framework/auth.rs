//! Provider credential lifecycle, OAuth PKCE / Device Code, macOS Keychain, and AWS SigV4.

use super::{Error, endpoint::Endpoint, invalid};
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
    sync::{Arc, Mutex, OnceLock, RwLock, Weak},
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

type RefreshLock = tokio::sync::Mutex<()>;
type RefreshLocks = HashMap<(usize, String), Weak<RefreshLock>>;
static REFRESH_LOCKS: OnceLock<Mutex<RefreshLocks>> = OnceLock::new();

pub(crate) fn credential_refresh_lock(
    store: &Arc<dyn CredentialStore>,
    connection: &str,
) -> Result<Arc<RefreshLock>, Error> {
    let store_id = Arc::as_ptr(store) as *const () as usize;
    let mut locks = REFRESH_LOCKS
        .get_or_init(Mutex::default)
        .lock()
        .map_err(|_| Error::Unavailable("credential coordination unavailable".into()))?;
    locks.retain(|_, lock| lock.strong_count() > 0);
    let key = (store_id, connection.to_owned());
    if let Some(lock) = locks.get(&key).and_then(Weak::upgrade) {
        return Ok(lock);
    }
    let lock = Arc::new(RefreshLock::new(()));
    locks.insert(key, Arc::downgrade(&lock));
    Ok(lock)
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

/// Secure macOS Keychain storage backed directly by Security.framework FFI.
/// No secrets are ever passed through command-line arguments or subprocesses.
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

impl MacOsKeychainStore {
    pub fn with_service(service: impl Into<String>) -> Self {
        Self {
            service: service.into(),
        }
    }
}

#[cfg(target_os = "macos")]
mod macos_keychain {
    use super::*;
    use libc::{c_char, c_void};

    type CFTypeRef = *const c_void;
    type CFAllocatorRef = *const c_void;
    type CFStringRef = *const c_void;
    type CFDataRef = *const c_void;
    type CFDictionaryRef = *const c_void;
    type OSStatus = i32;
    type CFIndex = isize;
    type CFStringEncoding = u32;

    const K_CF_STRING_ENCODING_UTF8: CFStringEncoding = 0x0800_0100;
    const ERR_SEC_SUCCESS: OSStatus = 0;
    const ERR_SEC_AUTH_FAILED: OSStatus = -25293;
    const ERR_SEC_DUPLICATE_ITEM: OSStatus = -25299;
    const ERR_SEC_ITEM_NOT_FOUND: OSStatus = -25300;
    const ERR_SEC_INTERACTION_NOT_ALLOWED: OSStatus = -25308;

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        static kCFAllocatorDefault: CFAllocatorRef;
        static kCFBooleanTrue: CFTypeRef;
        static kCFTypeDictionaryKeyCallBacks: c_void;
        static kCFTypeDictionaryValueCallBacks: c_void;

        fn CFStringCreateWithBytes(
            alloc: CFAllocatorRef,
            bytes: *const u8,
            num_bytes: CFIndex,
            encoding: CFStringEncoding,
            is_external_representation: u8,
        ) -> CFStringRef;
        fn CFDataCreate(allocator: CFAllocatorRef, bytes: *const u8, length: CFIndex) -> CFDataRef;
        fn CFDataGetLength(the_data: CFDataRef) -> CFIndex;
        fn CFDataGetBytePtr(the_data: CFDataRef) -> *const u8;
        fn CFDictionaryCreate(
            allocator: CFAllocatorRef,
            keys: *const CFTypeRef,
            values: *const CFTypeRef,
            num_values: CFIndex,
            key_callbacks: *const c_void,
            value_callbacks: *const c_void,
        ) -> CFDictionaryRef;
        fn CFRelease(cf: CFTypeRef);
    }

    #[link(name = "Security", kind = "framework")]
    unsafe extern "C" {
        static kSecClass: CFTypeRef;
        static kSecClassGenericPassword: CFTypeRef;
        static kSecAttrService: CFTypeRef;
        static kSecAttrAccount: CFTypeRef;
        static kSecAttrAccessible: CFTypeRef;
        static kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly: CFTypeRef;
        static kSecValueData: CFTypeRef;
        static kSecReturnData: CFTypeRef;
        static kSecMatchLimit: CFTypeRef;
        static kSecMatchLimitOne: CFTypeRef;

        fn SecItemAdd(attributes: CFDictionaryRef, result: *mut CFTypeRef) -> OSStatus;
        fn SecItemUpdate(query: CFDictionaryRef, attributes_to_update: CFDictionaryRef)
        -> OSStatus;
        fn SecItemCopyMatching(query: CFDictionaryRef, result: *mut CFTypeRef) -> OSStatus;
        fn SecItemDelete(query: CFDictionaryRef) -> OSStatus;
    }

    struct CfOwned(CFTypeRef);
    impl Drop for CfOwned {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { CFRelease(self.0) };
            }
        }
    }

    fn cf_str(s: &str) -> Result<CfOwned, Error> {
        let ptr = unsafe {
            CFStringCreateWithBytes(
                kCFAllocatorDefault,
                s.as_ptr(),
                s.len() as CFIndex,
                K_CF_STRING_ENCODING_UTF8,
                0,
            )
        };
        if ptr.is_null() {
            return Err(Error::Unavailable(
                "CoreFoundation string allocation failed".into(),
            ));
        }
        Ok(CfOwned(ptr))
    }

    fn cf_data(bytes: &[u8]) -> Result<CfOwned, Error> {
        let ptr =
            unsafe { CFDataCreate(kCFAllocatorDefault, bytes.as_ptr(), bytes.len() as CFIndex) };
        if ptr.is_null() {
            return Err(Error::Unavailable(
                "CoreFoundation data allocation failed".into(),
            ));
        }
        Ok(CfOwned(ptr))
    }

    fn cf_dict(pairs: &[(CFTypeRef, CFTypeRef)]) -> Result<CfOwned, Error> {
        let keys: Vec<CFTypeRef> = pairs.iter().map(|(k, _)| *k).collect();
        let vals: Vec<CFTypeRef> = pairs.iter().map(|(_, v)| *v).collect();
        let ptr = unsafe {
            CFDictionaryCreate(
                kCFAllocatorDefault,
                keys.as_ptr(),
                vals.as_ptr(),
                pairs.len() as CFIndex,
                &raw const kCFTypeDictionaryKeyCallBacks,
                &raw const kCFTypeDictionaryValueCallBacks,
            )
        };
        if ptr.is_null() {
            return Err(Error::Unavailable(
                "CoreFoundation dict allocation failed".into(),
            ));
        }
        Ok(CfOwned(ptr))
    }

    pub fn save_item(service: &str, account: &str, secret_bytes: &[u8]) -> Result<(), Error> {
        let svc = cf_str(service)?;
        let acct = cf_str(account)?;
        let data = cf_data(secret_bytes)?;
        let add_attrs = unsafe {
            cf_dict(&[
                (kSecClass, kSecClassGenericPassword),
                (kSecAttrService, svc.0),
                (kSecAttrAccount, acct.0),
                (
                    kSecAttrAccessible,
                    kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly,
                ),
                (kSecValueData, data.0),
            ])?
        };
        let status = unsafe { SecItemAdd(add_attrs.0, std::ptr::null_mut()) };
        if status == ERR_SEC_SUCCESS {
            return Ok(());
        }
        if status == ERR_SEC_DUPLICATE_ITEM {
            let query = unsafe {
                cf_dict(&[
                    (kSecClass, kSecClassGenericPassword),
                    (kSecAttrService, svc.0),
                    (kSecAttrAccount, acct.0),
                ])?
            };
            let update = unsafe { cf_dict(&[(kSecValueData, data.0)])? };
            let upd = unsafe { SecItemUpdate(query.0, update.0) };
            if upd == ERR_SEC_SUCCESS {
                return Ok(());
            }
            return Err(Error::Unavailable(format!(
                "macOS keychain update failed (OSStatus {upd})"
            )));
        }
        let _ = std::mem::size_of::<c_char>();
        Err(Error::Unavailable(format!(
            "macOS keychain write failed (OSStatus {status})"
        )))
    }

    pub fn load_item(service: &str, account: &str) -> Result<Option<Vec<u8>>, Error> {
        let svc = cf_str(service)?;
        let acct = cf_str(account)?;
        let query = unsafe {
            cf_dict(&[
                (kSecClass, kSecClassGenericPassword),
                (kSecAttrService, svc.0),
                (kSecAttrAccount, acct.0),
                (kSecReturnData, kCFBooleanTrue),
                (kSecMatchLimit, kSecMatchLimitOne),
            ])?
        };
        let mut result: CFTypeRef = std::ptr::null();
        let status = unsafe { SecItemCopyMatching(query.0, &raw mut result) };
        if status == ERR_SEC_ITEM_NOT_FOUND {
            return Ok(None);
        }
        if status == ERR_SEC_INTERACTION_NOT_ALLOWED || status == ERR_SEC_AUTH_FAILED {
            return Err(Error::AuthenticationRequired);
        }
        if status != ERR_SEC_SUCCESS {
            return Err(Error::Unavailable(format!(
                "macOS keychain read failed (OSStatus {status})"
            )));
        }
        let owned = CfOwned(result);
        let len = unsafe { CFDataGetLength(owned.0) };
        if !(0..=64 * 1024).contains(&len) {
            return Err(Error::InvalidResponse("invalid keychain item size".into()));
        }
        let ptr = unsafe { CFDataGetBytePtr(owned.0) };
        if ptr.is_null() && len > 0 {
            return Err(Error::InvalidResponse("null keychain data pointer".into()));
        }
        let bytes = if len == 0 {
            Vec::new()
        } else {
            unsafe { std::slice::from_raw_parts(ptr, len as usize) }.to_vec()
        };
        Ok(Some(bytes))
    }

    pub fn delete_item(service: &str, account: &str) -> Result<(), Error> {
        let svc = cf_str(service)?;
        let acct = cf_str(account)?;
        let query = unsafe {
            cf_dict(&[
                (kSecClass, kSecClassGenericPassword),
                (kSecAttrService, svc.0),
                (kSecAttrAccount, acct.0),
            ])?
        };
        let status = unsafe { SecItemDelete(query.0) };
        if status == ERR_SEC_SUCCESS || status == ERR_SEC_ITEM_NOT_FOUND {
            Ok(())
        } else {
            Err(Error::Unavailable(format!(
                "macOS keychain delete failed (OSStatus {status})"
            )))
        }
    }
}

impl CredentialStore for MacOsKeychainStore {
    fn save(&self, connection_id: &str, credential: &StoredCredential) -> Result<(), Error> {
        #[cfg(target_os = "macos")]
        {
            let bytes = serde_json::to_vec(credential)
                .map_err(|_| invalid("failed to serialize credential"))?;
            macos_keychain::save_item(&self.service, connection_id, &bytes)
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = (connection_id, credential);
            Err(Error::Unavailable(
                "macOS keychain is only available on macOS".into(),
            ))
        }
    }

    fn load(&self, connection_id: &str) -> Result<Option<StoredCredential>, Error> {
        #[cfg(target_os = "macos")]
        {
            let Some(bytes) = macos_keychain::load_item(&self.service, connection_id)? else {
                return Ok(None);
            };
            let cred = serde_json::from_slice(&bytes)
                .map_err(|_| Error::InvalidResponse("invalid keychain credential".into()))?;
            Ok(Some(cred))
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = connection_id;
            Err(Error::Unavailable(
                "macOS keychain is only available on macOS".into(),
            ))
        }
    }

    fn delete(&self, connection_id: &str) -> Result<(), Error> {
        #[cfg(target_os = "macos")]
        {
            macos_keychain::delete_item(&self.service, connection_id)
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = connection_id;
            Ok(())
        }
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

fn oauth_client_for(raw_url: &str) -> Result<Client, Error> {
    let parsed = reqwest::Url::parse(raw_url).map_err(|_| invalid("invalid OAuth URL"))?;
    let loopback = parsed
        .host_str()
        .and_then(|h| h.trim_matches(['[', ']']).parse::<std::net::IpAddr>().ok())
        .is_some_and(|ip| ip.is_loopback());
    Ok(Endpoint::new(raw_url, loopback)?.client)
}

pub async fn revoke_oauth_token(
    client: &Client,
    revoke_url: &str,
    token: &str,
) -> Result<(), Error> {
    let _ = client;
    let safe_client = oauth_client_for(revoke_url)?;
    let response = timeout(
        OAUTH_TIMEOUT,
        safe_client
            .post(revoke_url)
            .form(&[("token", token)])
            .send(),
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
    let _ = client;
    let safe_client = oauth_client_for(device_url)?;
    let response = timeout(
        OAUTH_TIMEOUT,
        safe_client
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
    let _ = client;
    let safe_client = oauth_client_for(token_url)?;
    let response = timeout(
        OAUTH_TIMEOUT,
        safe_client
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
    let _ = client;
    let safe_client = oauth_client_for(token_url)?;
    let response = timeout(
        OAUTH_TIMEOUT,
        safe_client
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
