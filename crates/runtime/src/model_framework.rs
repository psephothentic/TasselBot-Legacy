//! Operator-configured model connections. Providers cannot invoke runtime tools.
use crate::model_provider::{
    ModelCapabilities, ModelControl, ModelFinishReason, ModelFuture, ModelMetadata, ModelProvider,
    ModelProviderError as Error, ModelRequest, ModelResponse, ModelStreamEvent, ToolDefinition,
};
use endpoint::Endpoint;
use reqwest::{
    Method, Response,
    header::{AUTHORIZATION, HeaderValue},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    path::Path,
    sync::Arc,
    time::Duration,
};
use tokio::{
    sync::mpsc,
    time::{Instant, sleep, timeout, timeout_at},
};

pub mod auth;
pub mod catalog;
mod endpoint;
pub mod media;
pub mod protocols;
pub mod roles;
mod sse;
mod wire;

pub use catalog::{Protocol, SupportStatus};

const MAX_CONFIG: u64 = 256 * 1024;
const MAX_DISCOVERY: usize = 8 * 1024 * 1024;
const MAX_DISCOVERY_PARSE_IDS: usize = 2048;
const MAX_DISCOVERY_RESULTS: usize = 512;
const IDLE: Duration = Duration::from_secs(15);
const FREE_CATALOG_TTL: Duration = Duration::from_secs(300);
const DEFAULT_ENDPOINT_OPENAI: &str = "https://api.openai.com/v1";
const DEFAULT_ENDPOINT_ANTHROPIC: &str = "https://api.anthropic.com/v1";

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Effort {
    Minimal,
    Low,
    Medium,
    High,
    Xhigh,
    Max,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Price {
    pub input_usd_micros_per_million: u64,
    pub output_usd_micros_per_million: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ModelCard {
    pub id: String,
    pub context_tokens: u32,
    pub output_tokens: u32,
    #[serde(default)]
    pub max_completion_tokens: bool,
    #[serde(default)]
    pub stream_usage: bool,
    #[serde(default)]
    pub json_mode: bool,
    #[serde(default)]
    pub structured_outputs: bool,
    #[serde(default)]
    pub require_parameters: bool,
    pub reasoning_effort: Option<Effort>,
    pub price: Option<Price>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ConnectionConfig {
    pub id: String,
    #[serde(default)]
    pub provider: Option<String>,
    pub protocol: Protocol,
    pub base_url: Option<String>,
    #[serde(default)]
    pub loopback: bool,
    #[serde(default)]
    pub free_only: bool,
    pub credential_env: Option<String>,
    #[serde(default)]
    pub use_credential_store: bool,
    #[serde(default)]
    pub region: Option<String>,
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub account_id: Option<String>,
    #[serde(default)]
    pub gateway_id: Option<String>,
    #[serde(default)]
    pub upstream_provider: Option<String>,
    #[serde(default)]
    pub resource_name: Option<String>,
    #[serde(default)]
    pub deployment_name: Option<String>,
    #[serde(default)]
    pub api_version: Option<String>,
    #[serde(default)]
    pub cli_binary: Option<String>,
    #[serde(default)]
    pub zero_data_retention: bool,
    pub models: Vec<ModelCard>,
}

#[derive(Clone, Debug, serde::Serialize, PartialEq, Eq)]
pub struct DiscoveredModel {
    pub id: String,
    pub context_tokens: Option<u32>,
    pub max_output_tokens: Option<u32>,
    pub free: bool,
    pub supported_parameters: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Target {
    pub connection: String,
    pub model: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub connections: Vec<ConnectionConfig>,
    pub route: Vec<Target>,
    #[serde(default)]
    pub retries_per_target: u8,
}

struct Connection {
    config: ConnectionConfig,
    endpoint: Endpoint,
    refresh_lock: Arc<tokio::sync::Mutex<()>>,
}

impl Connection {
    async fn resolve_secret(
        &self,
        store: &dyn auth::CredentialStore,
    ) -> Result<Option<auth::StoredCredential>, Error> {
        if let Some(cred) = store.load(&self.config.id)? {
            let now_ms = chrono::Utc::now().timestamp_millis();
            if cred.is_expired(now_ms) {
                let _guard = self.refresh_lock.lock().await;
                let latest = store
                    .load(&self.config.id)?
                    .ok_or(Error::AuthenticationRequired)?;
                if !latest.is_expired(chrono::Utc::now().timestamp_millis()) {
                    return Ok(Some(latest));
                }
                if let auth::StoredCredential::OAuthToken {
                    refresh_token: Some(_),
                    ..
                } = &latest
                {
                    let refreshed =
                        auth::refresh_oauth_token(&self.endpoint.client, &latest).await?;
                    store.save(&self.config.id, &refreshed)?;
                    return Ok(Some(refreshed));
                }
                return Err(Error::AuthenticationRequired);
            }
            return Ok(Some(cred));
        }
        if let Some(key) = &self.config.credential_env {
            let secret = std::env::var(key).map_err(|_| Error::AuthenticationRequired)?;
            if secret.trim().is_empty() || secret.len() > 8192 {
                return Err(Error::AuthenticationRequired);
            }
            if self.config.protocol == Protocol::AmazonBedrock
                && let Some((ak, rest)) = secret.split_once(':')
            {
                let (sk, token) = match rest.split_once(':') {
                    Some((s, t)) => (s, Some(t.to_owned())),
                    None => (rest, None),
                };
                return Ok(Some(auth::StoredCredential::AwsIam {
                    access_key_id: ak.to_owned(),
                    secret_access_key: sk.to_owned(),
                    session_token: token,
                    region: self
                        .config
                        .region
                        .clone()
                        .unwrap_or_else(|| "us-east-1".to_owned()),
                }));
            }
            return Ok(Some(auth::StoredCredential::ApiKey { key: secret }));
        }
        if self.config.loopback {
            return Ok(None);
        }
        Err(Error::AuthenticationRequired)
    }

    async fn request(
        &self,
        method: Method,
        route: &str,
        store: &dyn auth::CredentialStore,
    ) -> Result<reqwest::RequestBuilder, Error> {
        let mut url = self.endpoint.url(route);
        if self.config.protocol == Protocol::AzureOpenai {
            let version = self.config.api_version.as_deref().unwrap_or("2024-10-21");
            url.query_pairs_mut().append_pair("api-version", version);
        }
        let mut request = self.endpoint.client.request(method, url);
        if self.config.protocol == Protocol::Anthropic {
            request = request.header("anthropic-version", "2023-06-01");
        }
        if let Some(cred) = self.resolve_secret(store).await? {
            let secret = match cred {
                auth::StoredCredential::ApiKey { key } => key,
                auth::StoredCredential::OAuthToken { access_token, .. }
                | auth::StoredCredential::GoogleAdc { access_token, .. } => access_token,
                auth::StoredCredential::Keyless => return Ok(request),
                auth::StoredCredential::AwsIam { .. } | auth::StoredCredential::CliSession => {
                    return Err(Error::AuthenticationRequired);
                }
            };
            if secret.trim().is_empty() || secret.len() > 8192 {
                return Err(Error::AuthenticationRequired);
            }
            let (name, value) = match self.config.protocol {
                Protocol::Anthropic => ("x-api-key", secret),
                Protocol::GoogleGemini => ("x-goog-api-key", secret),
                Protocol::AzureOpenai => ("api-key", secret),
                _ => (AUTHORIZATION.as_str(), format!("Bearer {secret}")),
            };
            let mut header =
                HeaderValue::try_from(value).map_err(|_| Error::AuthenticationRequired)?;
            header.set_sensitive(true);
            request = request.header(name, header);
        }
        Ok(request)
    }

    async fn bedrock_request(
        &self,
        route: &str,
        body: &[u8],
        store: &dyn auth::CredentialStore,
    ) -> Result<reqwest::RequestBuilder, Error> {
        let url = self.endpoint.url(route);
        let mut req = self.endpoint.client.request(Method::POST, url.clone());
        if let Some(cred) = self.resolve_secret(store).await? {
            match cred {
                auth::StoredCredential::AwsIam {
                    access_key_id,
                    secret_access_key,
                    session_token,
                    region,
                } => {
                    let headers = auth::sign_bedrock_request(
                        &Method::POST,
                        &url,
                        body,
                        &access_key_id,
                        &secret_access_key,
                        session_token.as_deref(),
                        &region,
                    )?;
                    req = req.headers(headers);
                }
                auth::StoredCredential::ApiKey { key } => {
                    let mut header = HeaderValue::try_from(format!("Bearer {key}"))
                        .map_err(|_| Error::AuthenticationRequired)?;
                    header.set_sensitive(true);
                    req = req.header(AUTHORIZATION, header);
                }
                _ => return Err(Error::AuthenticationRequired),
            }
        }
        Ok(req.body(body.to_vec()))
    }
}

/// A registry of operator-configured connections and an ordered inference route.
/// Discovering an ID does not automatically add it to an inference route.
pub struct ModelFramework {
    connections: HashMap<String, Connection>,
    route: Vec<Target>,
    retries: u8,
    caps: ModelCapabilities,
    credentials: Arc<dyn auth::CredentialStore>,
    verified_free_cache: tokio::sync::Mutex<HashMap<String, (Instant, Vec<String>)>>,
}

impl ModelFramework {
    pub fn from_file(path: &Path) -> Result<Self, Error> {
        Self::from_file_with_store(path, default_credential_store())
    }

    pub fn from_file_with_store(
        path: &Path,
        credentials: Arc<dyn auth::CredentialStore>,
    ) -> Result<Self, Error> {
        use std::io::Read;
        let file =
            std::fs::File::open(path).map_err(|_| invalid("could not open model configuration"))?;
        let mut bytes = Vec::new();
        file.take(MAX_CONFIG + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| invalid("could not read model configuration"))?;
        Self::from_json_with_store(&bytes, credentials)
    }

    pub fn from_json(bytes: &[u8]) -> Result<Self, Error> {
        Self::from_json_with_store(bytes, default_credential_store())
    }

    pub fn from_json_with_store(
        bytes: &[u8],
        credential_store: Arc<dyn auth::CredentialStore>,
    ) -> Result<Self, Error> {
        Self::from_json_for_operation(bytes, credential_store, true)
    }

    fn from_json_for_operation(
        bytes: &[u8],
        credential_store: Arc<dyn auth::CredentialStore>,
        require_route: bool,
    ) -> Result<Self, Error> {
        if bytes.len() as u64 > MAX_CONFIG {
            return Err(invalid("model configuration exceeds size limit"));
        }
        let config: Config =
            serde_json::from_slice(bytes).map_err(|_| invalid("invalid model configuration"))?;
        if (require_route && config.route.is_empty())
            || config.route.len() > 4
            || config.connections.len() > 32
            || config.retries_per_target > 1
        {
            return Err(invalid(
                "configure one to four route targets and at most one retry per target",
            ));
        }
        let mut connections = HashMap::new();
        let mut credentials = HashMap::new();
        for config in config.connections {
            if !valid_id(&config.id)
                || connections.contains_key(&config.id)
                || config.models.len() > 128
            {
                return Err(invalid("invalid or duplicate model connection"));
            }
            if config.protocol == Protocol::LocalCli {
                return Err(invalid(
                    "local CLI agent execution is disabled until it satisfies runtime isolation, cancellation, and policy-broker contracts",
                ));
            }
            if config.free_only
                && let Some(provider_id) = &config.provider
                && !catalog::lookup_provider(provider_id).is_some_and(|d| d.supports_free_only)
            {
                return Err(invalid(
                    "provider does not support verified free_only routing",
                ));
            }
            let resolved_base = resolve_connection_base(&config)?;
            let endpoint = Endpoint::new(&resolved_base, config.loopback)?;
            if let Some(key) = &config.credential_env {
                let name = key.strip_prefix("TASSELBOT_MODEL_KEY_");
                if !name.is_some_and(|name| {
                    !name.is_empty()
                        && name.len() <= 64
                        && name
                            .bytes()
                            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'_')
                }) || !endpoint.tls()
                {
                    return Err(invalid(
                        "credential references require a dedicated model key and HTTPS",
                    ));
                }
                let origin = endpoint.origin();
                if credentials
                    .insert(key.clone(), origin.clone())
                    .is_some_and(|previous| previous != origin)
                {
                    return Err(invalid(
                        "credential reference cannot be shared across origins",
                    ));
                }
            } else if !config.loopback && !config.use_credential_store {
                return Err(invalid("remote connections require a credential reference"));
            }
            let mut ids = HashSet::new();
            for card in &config.models {
                if !valid_id(&card.id)
                    || !ids.insert(&card.id)
                    || card.output_tokens == 0
                    || card.context_tokens <= card.output_tokens
                    || (config.protocol == Protocol::Anthropic
                        && (card.structured_outputs
                            || card.require_parameters
                            || matches!(
                                card.reasoning_effort,
                                Some(Effort::Minimal | Effort::Xhigh)
                            )))
                    || (config.free_only
                        && (!card.id.ends_with(":free")
                            || !card.price.as_ref().is_some_and(|p| {
                                p.input_usd_micros_per_million == 0
                                    && p.output_usd_micros_per_million == 0
                            })))
                {
                    return Err(invalid("invalid model card or reasoning effort"));
                }
            }
            let refresh_lock = auth::credential_refresh_lock(&credential_store, &config.id)?;
            connections.insert(
                config.id.clone(),
                Connection {
                    config,
                    endpoint,
                    refresh_lock,
                },
            );
        }
        let mut model_ids = Vec::new();
        let mut context = u32::MAX;
        let mut output = u32::MAX;
        let mut targets = HashSet::new();
        let any_free_only = config.route.iter().any(|t| {
            connections
                .get(&t.connection)
                .is_some_and(|c| c.config.free_only)
        });
        for target in &config.route {
            let connection = connections
                .get(&target.connection)
                .ok_or_else(|| invalid("route target has no configured model card"))?;
            if any_free_only && !connection.config.free_only {
                return Err(invalid(
                    "free_only route cannot fall back to paid connections",
                ));
            }
            let card = connection
                .config
                .models
                .iter()
                .find(|m| m.id == target.model)
                .ok_or_else(|| invalid("route target has no configured model card"))?;
            if !targets.insert((&target.connection, &target.model)) {
                return Err(invalid("duplicate route target"));
            }
            if !model_ids.contains(&card.id) {
                model_ids.push(card.id.clone());
            }
            context = context.min(card.context_tokens);
            output = output.min(card.output_tokens);
        }
        Ok(Self {
            connections,
            route: config.route,
            retries: config.retries_per_target,
            caps: ModelCapabilities {
                provider_id: "rust-model-framework".into(),
                provider_version: "1".into(),
                model_ids,
                max_context_tokens: Some(context),
                max_output_tokens: Some(output),
                structured_output: true,
                tool_call_output: true,
                streaming_output: true,
            },
            credentials: credential_store,
            verified_free_cache: tokio::sync::Mutex::new(HashMap::new()),
        })
    }

    /// List the first page of IDs. Operators explicitly add limits and select
    /// targets in the local catalog before generation can use discovered models.
    pub async fn discover(&self, connection: &str) -> Result<Vec<String>, Error> {
        let catalog = self.discover_catalog(connection).await?;
        Ok(catalog.into_iter().map(|entry| entry.id).collect())
    }

    /// Bounded catalog discovery that parses provider metadata (context length,
    /// output ceiling, zero-cost pricing, and supported parameters) without
    /// expanding configured inference routes.
    pub async fn discover_catalog(&self, connection: &str) -> Result<Vec<DiscoveredModel>, Error> {
        let connection = self
            .connections
            .get(connection)
            .ok_or_else(|| invalid("unknown model connection"))?;
        timeout(Duration::from_secs(15), async {
            let mut response = connection
                .request(Method::GET, "models", self.credentials.as_ref())
                .await?
                .send()
                .await
                .map_err(network)?;
            check_status(&response)?;
            let mut data = Vec::new();
            while let Some(chunk) = response.chunk().await.map_err(network)? {
                if data.len() + chunk.len() > MAX_DISCOVERY {
                    return Err(bad_response("model discovery response too large"));
                }
                data.extend_from_slice(&chunk);
            }
            let document: Value =
                serde_json::from_slice(&data).map_err(|_| bad_response("invalid model catalog"))?;
            let entries = document["data"]
                .as_array()
                .ok_or_else(|| bad_response("missing model catalog"))?;
            let mut seen = HashSet::new();
            let mut models = Vec::new();
            for entry in entries.iter().take(MAX_DISCOVERY_PARSE_IDS) {
                let Some(id) = entry["id"].as_str().filter(|id| valid_id(id)) else {
                    continue;
                };
                if !seen.insert(id.to_owned()) {
                    continue;
                }
                let context_tokens = entry["context_length"]
                    .as_u64()
                    .and_then(|n| u32::try_from(n).ok());
                let max_output_tokens = entry["top_provider"]["max_completion_tokens"]
                    .as_u64()
                    .and_then(|n| u32::try_from(n).ok());
                let free = is_zero_cost_pricing(&entry["pricing"]);
                let supported_parameters = entry["supported_parameters"]
                    .as_array()
                    .map(|items| {
                        items
                            .iter()
                            .filter_map(|item| item.as_str())
                            .filter(|item| valid_id(item))
                            .take(64)
                            .map(ToOwned::to_owned)
                            .collect()
                    })
                    .unwrap_or_default();
                models.push(DiscoveredModel {
                    id: id.to_owned(),
                    context_tokens,
                    max_output_tokens,
                    free,
                    supported_parameters,
                });
            }
            models.sort_unstable_by(|a, b| a.id.cmp(&b.id));
            models.truncate(MAX_DISCOVERY_RESULTS);
            Ok(models)
        })
        .await
        .map_err(|_| Error::Timeout)?
    }

    /// Cross-check configured `:free` models against the provider's live catalog pricing.
    /// Fails closed if any configured model is missing or non-zero-cost in the catalog.
    pub async fn verify_free_models(&self, connection_id: &str) -> Result<Vec<String>, Error> {
        let conn = self
            .connections
            .get(connection_id)
            .ok_or_else(|| invalid("unknown model connection"))?;
        let catalog = self.discover_catalog(connection_id).await?;
        let mut verified = Vec::new();
        for card in &conn.config.models {
            let entry = catalog
                .iter()
                .find(|m| m.id == card.id)
                .ok_or_else(|| invalid("configured free model absent from provider catalog"))?;
            if !entry.free || !card.id.ends_with(":free") {
                return Err(invalid(
                    "provider catalog reports non-free pricing for model",
                ));
            }
            verified.push(card.id.clone());
        }
        Ok(verified)
    }

    /// Enforce bounded-freshness live catalog verification for `free_only` connections.
    /// Refuses inference if trusted zero-cost pricing is missing, stale, or contradictory.
    async fn ensure_free_model_verified(
        &self,
        connection_id: &str,
        model_id: &str,
    ) -> Result<(), Error> {
        {
            let cache = self.verified_free_cache.lock().await;
            if let Some((verified_at, models)) = cache.get(connection_id)
                && verified_at.elapsed() < FREE_CATALOG_TTL
                && models.iter().any(|m| m == model_id)
            {
                return Ok(());
            }
        }
        let verified = self.verify_free_models(connection_id).await?;
        let contains = verified.iter().any(|m| m == model_id);
        self.verified_free_cache
            .lock()
            .await
            .insert(connection_id.to_owned(), (Instant::now(), verified));
        if !contains {
            return Err(invalid(
                "free_only model is not present in verified zero-cost catalog",
            ));
        }
        Ok(())
    }

    #[cfg(test)]
    pub(crate) async fn expire_free_cache_for_test(&self, connection_id: &str) {
        self.verified_free_cache.lock().await.remove(connection_id);
    }

    /// Low-level inference entry point for callers with typed tool definitions.
    /// Every call returned here is a proposal, never an executed action.
    pub async fn generate(
        &self,
        request: ModelRequest,
        tools: &[ToolDefinition],
        control: Option<ModelControl>,
    ) -> Result<ModelResponse, Error> {
        request.validate()?;
        let wall_budget = if let Some(timestamp) = request.deadline_unix_ms {
            let now = chrono::Utc::now().timestamp_millis().max(0) as u64;
            timestamp.saturating_sub(now).min(120_000)
        } else {
            120_000
        };
        if wall_budget == 0 {
            return Err(Error::Timeout);
        }
        let deadline = Instant::now() + Duration::from_millis(wall_budget);
        if let Some(mut control) = control {
            let request = self.run(&request, tools, Some(&control.events));
            tokio::select! {
                biased;
                _ = control.cancelled.wait_for(|cancelled| *cancelled) => Err(Error::Cancelled),
                response = timeout_at(deadline, request) => response.map_err(|_| Error::Timeout)?,
            }
        } else {
            timeout_at(deadline, self.run(&request, tools, None))
                .await
                .map_err(|_| Error::Timeout)?
        }
    }

    async fn run(
        &self,
        request: &ModelRequest,
        tools: &[ToolDefinition],
        events: Option<&mpsc::Sender<ModelStreamEvent>>,
    ) -> Result<ModelResponse, Error> {
        let input_bytes = serde_json::to_vec(&request.messages)
            .map_err(|_| invalid("invalid model messages"))?
            .len();
        if input_bytes > 512 * 1024
            || tools.len() > 32
            || (request.response_schema.is_some() && !tools.is_empty())
        {
            return Err(invalid(
                "request exceeds limits or combines tool calls with a response schema",
            ));
        }
        let schema = request
            .response_schema
            .as_ref()
            .map(wire::validator)
            .transpose()?;
        let mut names = HashSet::new();
        for tool in tools {
            if !valid_id(&tool.name) || !names.insert(&tool.name) || tool.description.len() > 4096 {
                return Err(invalid("invalid or duplicate tool definition"));
            }
            wire::validator(&tool.arguments)?;
        }
        let mut last = invalid("no route target fits the configured model and context");
        let mut tries = 0;
        for target in &self.route {
            if request
                .model_hint
                .as_ref()
                .is_some_and(|hint| hint != &target.model)
            {
                continue;
            }
            let connection = &self.connections[&target.connection];
            let card = connection
                .config
                .models
                .iter()
                .find(|model| model.id == target.model)
                .expect("validated route");
            let protocol = connection.config.protocol;
            if connection.config.free_only {
                let zero_price = card.price.as_ref().is_some_and(|p| {
                    p.input_usd_micros_per_million == 0 && p.output_usd_micros_per_million == 0
                });
                if !card.id.ends_with(":free") || !zero_price {
                    return Err(invalid(
                        "free_only connection requires :free model and verified zero-cost pricing",
                    ));
                }
                self.ensure_free_model_verified(&target.connection, &card.id)
                    .await?;
            }
            let output = request.max_output_tokens.min(card.output_tokens);
            let payload = wire::payload(
                protocol,
                card,
                connection.config.free_only,
                &request.messages,
                output,
                request.response_schema.as_ref(),
                tools,
            );
            if payload.to_string().len() + output as usize > card.context_tokens as usize {
                continue;
            }
            if protocol == Protocol::LocalCli {
                let binary = connection.config.cli_binary.as_deref().unwrap_or("claude");
                return protocols::run_local_cli(
                    binary,
                    &card.id,
                    &target.connection,
                    &request.request_id,
                    &request.messages,
                    request.response_schema.as_ref(),
                    tools,
                )
                .await;
            }
            let route = protocols::route_suffix(protocol, &card.id);
            for retry in 0..=self.retries {
                if tries >= 4 {
                    return Err(last);
                }
                tries += 1;
                let req_builder = if protocol == Protocol::AmazonBedrock {
                    let body = serde_json::to_vec(&payload)
                        .map_err(|_| invalid("invalid bedrock payload"))?;
                    connection
                        .bedrock_request(&route, &body, self.credentials.as_ref())
                        .await?
                } else {
                    connection
                        .request(Method::POST, &route, self.credentials.as_ref())
                        .await?
                        .header("accept", "text/event-stream")
                        .json(&payload)
                };
                let result = req_builder
                    .send()
                    .await
                    .map_err(network)
                    .and_then(|response| {
                        check_status(&response)?;
                        Ok(response)
                    });
                match result {
                    Ok(response) => {
                        // No replay after accepted headers. An already billed or
                        // partially displayed stream cannot be safely replaced.
                        publish(
                            events,
                            ModelStreamEvent::RouteAccepted {
                                connection_id: target.connection.clone(),
                                model_id: card.id.clone(),
                            },
                        )
                        .await;
                        let mut reply = read_stream(response, protocol, events).await?;
                        let finish = reply
                            .finish
                            .take()
                            .ok_or_else(|| bad_response("missing finish reason"))?;
                        let calls = if finish == ModelFinishReason::ToolCalls {
                            let calls = reply.calls(tools)?;
                            if calls.is_empty() {
                                return Err(bad_response("tool finish without calls"));
                            }
                            calls
                        } else {
                            Vec::new()
                        };
                        let usage = wire::counts(reply.input, reply.output);
                        if finish == ModelFinishReason::Completed
                            && let Some(schema) = &schema
                        {
                            let valid = serde_json::from_str::<Value>(&reply.text)
                                .is_ok_and(|value| schema.is_valid(&value));
                            if !valid {
                                return Err(Error::InvalidStructuredOutput { usage });
                            }
                        }
                        let estimate = card.price.as_ref().zip(reply.input.zip(reply.output)).map(
                            |(price, (input, output))| {
                                let cost = (u128::from(input)
                                    * u128::from(price.input_usd_micros_per_million))
                                .saturating_add(
                                    u128::from(output)
                                        * u128::from(price.output_usd_micros_per_million),
                                );
                                (cost / 1_000_000).min(u128::from(u64::MAX)) as u64
                            },
                        );
                        for call in &calls {
                            publish(events, ModelStreamEvent::ToolCall(call.clone())).await;
                        }
                        publish(events, ModelStreamEvent::Usage(usage.clone())).await;
                        publish(events, ModelStreamEvent::Finished(finish.clone())).await;
                        return Ok(ModelResponse {
                            request_id: request.request_id.clone(),
                            provider_id: self.caps.provider_id.clone(),
                            model_id: card.id.clone(),
                            provider_request_id: reply.request_id,
                            content: reply.text,
                            tool_calls: calls,
                            metadata: Some(ModelMetadata {
                                connection_id: target.connection.clone(),
                                estimated_cost_usd_micros: estimate,
                            }),
                            finish_reason: finish,
                            usage,
                        });
                    }
                    Err(error)
                        if matches!(
                            error,
                            Error::Unavailable(_) | Error::RateLimited | Error::Timeout
                        ) =>
                    {
                        last = error;
                        if retry < self.retries {
                            sleep(Duration::from_millis(250)).await;
                        }
                    }
                    Err(error) => return Err(error),
                }
            }
        }
        Err(last)
    }
}

impl ModelProvider for ModelFramework {
    fn capabilities(&self) -> ModelCapabilities {
        self.caps.clone()
    }

    fn complete(&self, request: ModelRequest) -> ModelFuture<'_> {
        Box::pin(self.generate(request, &[], None))
    }

    fn invoke(&self, request: ModelRequest, control: ModelControl) -> ModelFuture<'_> {
        Box::pin(self.generate(request, &[], Some(control)))
    }
}

async fn read_stream(
    mut response: Response,
    protocol: Protocol,
    events: Option<&mpsc::Sender<ModelStreamEvent>>,
) -> Result<wire::Reply, Error> {
    if protocol == Protocol::AmazonBedrock {
        let mut reply = wire::Reply::default();
        let mut decoder = protocols::BedrockEventStream::default();
        while !reply.done {
            let chunk = timeout(IDLE, response.chunk())
                .await
                .map_err(|_| bad_response("stream idle timeout"))?
                .map_err(|_| bad_response("stream interrupted"))?
                .ok_or_else(|| bad_response("stream ended before its terminal event"))?;
            let offset = reply.text.len();
            let result = decoder.push(&chunk, &mut reply, None);
            publish_text(events, &reply.text[offset..]).await;
            result?;
        }
        return Ok(reply);
    }
    let media = response
        .headers()
        .get("content-type")
        .and_then(|header| header.to_str().ok())
        .unwrap_or_default();
    if !media
        .split(';')
        .next()
        .is_some_and(|value| value.trim().eq_ignore_ascii_case("text/event-stream"))
    {
        return Err(bad_response("expected an event stream"));
    }
    let mut reply = wire::Reply::default();
    let mut parser = sse::Sse::default();
    while !reply.done {
        let chunk = timeout(IDLE, response.chunk())
            .await
            .map_err(|_| bad_response("stream idle timeout"))?
            .map_err(|_| bad_response("stream interrupted"))?
            .ok_or_else(|| bad_response("stream ended before its terminal event"))?;
        let offset = reply.text.len();
        let result = parser.push(&chunk, |event| reply.accept(protocol, event, None));
        publish_text(events, &reply.text[offset..]).await;
        result?;
    }
    Ok(reply)
}

async fn publish_text(events: Option<&mpsc::Sender<ModelStreamEvent>>, text: &str) {
    if events.is_some() && !text.is_empty() {
        publish(events, ModelStreamEvent::OutputDelta(text.to_owned())).await;
    }
}

async fn publish(events: Option<&mpsc::Sender<ModelStreamEvent>>, event: ModelStreamEvent) {
    if let Some(events) = events {
        // A closed receiver means the caller has stopped observing the stream.
        // A full receiver applies backpressure so accepted text cannot be lost.
        let _ = events.send(event).await;
    }
}

fn check_status(response: &Response) -> Result<(), Error> {
    match response.status().as_u16() {
        200..=299 => Ok(()),
        401 | 403 => Err(Error::AuthenticationRequired),
        429 => Err(Error::RateLimited),
        408 | 500..=599 => Err(Error::Unavailable(format!(
            "HTTP {}",
            response.status().as_u16()
        ))),
        status => Err(Error::Rejected(format!("HTTP {status}"))),
    }
}

fn network(error: reqwest::Error) -> Error {
    // reqwest errors can include the URL. The caller receives a fixed category.
    if error.is_timeout() {
        Error::Timeout
    } else {
        Error::Unavailable("HTTP transport failed".into())
    }
}

pub fn default_credential_store() -> Arc<dyn auth::CredentialStore> {
    #[cfg(target_os = "macos")]
    {
        Arc::new(auth::MacOsKeychainStore::default())
    }
    #[cfg(not(target_os = "macos"))]
    {
        Arc::new(auth::InMemoryCredentialStore::default())
    }
}

fn resolve_connection_base(config: &ConnectionConfig) -> Result<String, Error> {
    if let Some(base) = config.base_url.as_deref() {
        return Ok(base.to_owned());
    }
    if config.protocol == Protocol::LocalCli {
        return Ok("http://127.0.0.1:11434/v1".to_owned());
    }
    if let Some(provider_id) = config.provider.as_deref() {
        let desc = catalog::lookup_provider(provider_id)
            .ok_or_else(|| invalid("unknown provider in inventory"))?;
        if desc.status == SupportStatus::UnsupportedOrBlocked {
            return Err(invalid(desc.status_note));
        }
        return match provider_id {
            "google-vertex" => {
                let project = config
                    .project_id
                    .as_deref()
                    .filter(|s| valid_id(s))
                    .ok_or_else(|| invalid("google-vertex requires project_id"))?;
                let region = config
                    .region
                    .as_deref()
                    .filter(|s| valid_id(s))
                    .ok_or_else(|| invalid("google-vertex requires region"))?;
                let host = if region == "global" {
                    "https://aiplatform.googleapis.com/v1".to_owned()
                } else {
                    format!("https://{region}-aiplatform.googleapis.com/v1")
                };
                Ok(format!(
                    "{host}/projects/{project}/locations/{region}/publishers/google"
                ))
            }
            "amazon-bedrock" => {
                let region = config
                    .region
                    .as_deref()
                    .filter(|s| valid_id(s))
                    .unwrap_or("us-east-1");
                Ok(format!("https://bedrock-runtime.{region}.amazonaws.com"))
            }
            "azure" => {
                let resource = config
                    .resource_name
                    .as_deref()
                    .filter(|s| valid_id(s))
                    .ok_or_else(|| invalid("azure requires resource_name"))?;
                if config.protocol == Protocol::OpenaiResponses {
                    Ok(format!("https://{resource}.openai.azure.com/openai/v1"))
                } else {
                    let deployment = config
                        .deployment_name
                        .as_deref()
                        .filter(|s| valid_id(s))
                        .ok_or_else(|| invalid("azure requires deployment_name"))?;
                    Ok(format!(
                        "https://{resource}.openai.azure.com/openai/deployments/{deployment}"
                    ))
                }
            }
            "cloudflare-ai-gateway" => {
                let account = config
                    .account_id
                    .as_deref()
                    .filter(|s| valid_id(s))
                    .ok_or_else(|| invalid("cloudflare-ai-gateway requires account_id"))?;
                let gateway = config
                    .gateway_id
                    .as_deref()
                    .filter(|s| valid_id(s))
                    .ok_or_else(|| invalid("cloudflare-ai-gateway requires gateway_id"))?;
                let upstream = config
                    .upstream_provider
                    .as_deref()
                    .filter(|s| valid_id(s))
                    .unwrap_or("compat");
                Ok(format!(
                    "https://gateway.ai.cloudflare.com/v1/{account}/{gateway}/{upstream}"
                ))
            }
            "cloudflare-workers-ai" => {
                let account = config
                    .account_id
                    .as_deref()
                    .filter(|s| valid_id(s))
                    .ok_or_else(|| invalid("cloudflare-workers-ai requires account_id"))?;
                Ok(format!(
                    "https://api.cloudflare.com/client/v4/accounts/{account}/ai/v1"
                ))
            }
            "openrouter" if config.region.as_deref() == Some("us") => {
                Ok("https://us.openrouter.ai/api/v1".to_owned())
            }
            _ => desc
                .default_base_url
                .map(ToOwned::to_owned)
                .ok_or_else(|| invalid("provider requires an explicit base_url")),
        };
    }
    match (config.protocol, config.loopback) {
        (Protocol::Openai | Protocol::OpenaiResponses, false) => {
            Ok(DEFAULT_ENDPOINT_OPENAI.to_owned())
        }
        (Protocol::Anthropic, false) => Ok(DEFAULT_ENDPOINT_ANTHROPIC.to_owned()),
        _ => Err(invalid(
            "use a compatible connection for custom remote URLs",
        )),
    }
}

fn is_zero_cost_pricing(pricing: &Value) -> bool {
    let Some(map) = pricing.as_object() else {
        return false;
    };
    let is_zero = |value: &Value| match value {
        Value::String(s) => s.trim().parse::<f64>().is_ok_and(|n| n == 0.0),
        Value::Number(n) => n.as_f64().is_some_and(|v| v == 0.0),
        _ => false,
    };
    let Some(prompt) = map.get("prompt") else {
        return false;
    };
    let Some(completion) = map.get("completion") else {
        return false;
    };
    if !is_zero(prompt) || !is_zero(completion) {
        return false;
    }
    ["request", "image"]
        .into_iter()
        .filter_map(|key| map.get(key))
        .all(is_zero)
}

fn valid_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_./:@".contains(&byte))
}

fn invalid(message: &str) -> Error {
    Error::InvalidRequest(message.into())
}
fn bad_response(message: &str) -> Error {
    Error::InvalidResponse(message.into())
}

#[cfg(test)]
mod tests;
