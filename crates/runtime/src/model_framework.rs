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
use serde::Deserialize;
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    path::Path,
    time::Duration,
};
use tokio::{
    sync::mpsc,
    time::{Instant, sleep, timeout, timeout_at},
};

mod endpoint;
mod sse;
mod wire;

const MAX_CONFIG: u64 = 256 * 1024;
const MAX_DISCOVERY: usize = 8 * 1024 * 1024;
const MAX_DISCOVERY_PARSE_IDS: usize = 2048;
const MAX_DISCOVERY_RESULTS: usize = 512;
const IDLE: Duration = Duration::from_secs(15);
const DEFAULT_ENDPOINT_OPENAI: &str = "https://api.openai.com/v1";
const DEFAULT_ENDPOINT_ANTHROPIC: &str = "https://api.anthropic.com/v1";

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Protocol {
    Openai,
    Anthropic,
    Compatible,
}

#[derive(Clone, Copy, Debug, Deserialize, serde::Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Effort {
    Minimal,
    Low,
    Medium,
    High,
    Xhigh,
    Max,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Price {
    input_usd_micros_per_million: u64,
    output_usd_micros_per_million: u64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ModelCard {
    id: String,
    context_tokens: u32,
    output_tokens: u32,
    #[serde(default)]
    max_completion_tokens: bool,
    #[serde(default)]
    stream_usage: bool,
    #[serde(default)]
    json_mode: bool,
    #[serde(default)]
    structured_outputs: bool,
    #[serde(default)]
    require_parameters: bool,
    reasoning_effort: Option<Effort>,
    price: Option<Price>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ConnectionConfig {
    id: String,
    protocol: Protocol,
    base_url: Option<String>,
    #[serde(default)]
    loopback: bool,
    #[serde(default)]
    free_only: bool,
    credential_env: Option<String>,
    models: Vec<ModelCard>,
}

#[derive(Clone, Debug, serde::Serialize, PartialEq, Eq)]
pub struct DiscoveredModel {
    pub id: String,
    pub context_tokens: Option<u32>,
    pub max_output_tokens: Option<u32>,
    pub free: bool,
    pub supported_parameters: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Target {
    connection: String,
    model: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    connections: Vec<ConnectionConfig>,
    route: Vec<Target>,
    #[serde(default)]
    retries_per_target: u8,
}

struct Connection {
    config: ConnectionConfig,
    endpoint: Endpoint,
}

impl Connection {
    fn request(&self, method: Method, route: &str) -> Result<reqwest::RequestBuilder, Error> {
        let mut request = self
            .endpoint
            .client
            .request(method, self.endpoint.url(route));
        if self.config.protocol == Protocol::Anthropic {
            request = request.header("anthropic-version", "2023-06-01");
        }
        if let Some(key) = &self.config.credential_env {
            let secret = std::env::var(key).map_err(|_| Error::AuthenticationRequired)?;
            if secret.trim().is_empty() || secret.len() > 8192 {
                return Err(Error::AuthenticationRequired);
            }
            let (name, value) = if self.config.protocol == Protocol::Anthropic {
                ("x-api-key", secret)
            } else {
                (AUTHORIZATION.as_str(), format!("Bearer {secret}"))
            };
            let mut header =
                HeaderValue::try_from(value).map_err(|_| Error::AuthenticationRequired)?;
            header.set_sensitive(true);
            request = request.header(name, header);
        }
        Ok(request)
    }
}

/// A registry of operator-configured connections and an ordered inference route.
/// Discovering an ID does not automatically add it to an inference route.
pub struct ModelFramework {
    connections: HashMap<String, Connection>,
    route: Vec<Target>,
    retries: u8,
    caps: ModelCapabilities,
}

impl ModelFramework {
    pub fn from_file(path: &Path) -> Result<Self, Error> {
        use std::io::Read;
        let file =
            std::fs::File::open(path).map_err(|_| invalid("could not open model configuration"))?;
        let mut bytes = Vec::new();
        file.take(MAX_CONFIG + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| invalid("could not read model configuration"))?;
        Self::from_json(&bytes)
    }

    pub fn from_json(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.len() as u64 > MAX_CONFIG {
            return Err(invalid("model configuration exceeds size limit"));
        }
        let config: Config =
            serde_json::from_slice(bytes).map_err(|_| invalid("invalid model configuration"))?;
        if config.route.is_empty()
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
            let base = match (config.protocol, config.base_url.as_deref(), config.loopback) {
                (Protocol::Openai, None, false) => DEFAULT_ENDPOINT_OPENAI,
                (Protocol::Anthropic, None, false) => DEFAULT_ENDPOINT_ANTHROPIC,
                (Protocol::Compatible, Some(base), _) | (Protocol::Anthropic, Some(base), true) => {
                    base
                }
                _ => {
                    return Err(invalid(
                        "use a compatible connection for custom remote URLs",
                    ));
                }
            };
            let endpoint = Endpoint::new(base, config.loopback)?;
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
            } else if !config.loopback {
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
                            || card.price.as_ref().is_some_and(|p| {
                                p.input_usd_micros_per_million > 0
                                    || p.output_usd_micros_per_million > 0
                            })))
                {
                    return Err(invalid("invalid model card or reasoning effort"));
                }
            }
            connections.insert(config.id.clone(), Connection { config, endpoint });
        }
        let mut model_ids = Vec::new();
        let mut context = u32::MAX;
        let mut output = u32::MAX;
        let mut targets = HashSet::new();
        for target in &config.route {
            let card = connections
                .get(&target.connection)
                .and_then(|connection| {
                    connection
                        .config
                        .models
                        .iter()
                        .find(|m| m.id == target.model)
                })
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
                .request(Method::GET, "models")?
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
            let route = if protocol == Protocol::Anthropic {
                "messages"
            } else {
                "chat/completions"
            };
            for retry in 0..=self.retries {
                if tries >= 4 {
                    return Err(last);
                }
                tries += 1;
                let result = connection
                    .request(Method::POST, route)?
                    .header("accept", "text/event-stream")
                    .json(&payload)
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
                            wire::emit(events, ModelStreamEvent::ToolCall(call.clone()));
                        }
                        wire::emit(events, ModelStreamEvent::Usage(usage.clone()));
                        wire::emit(events, ModelStreamEvent::Finished(finish.clone()));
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
        parser.push(&chunk, |event| reply.accept(protocol, event, events))?;
    }
    Ok(reply)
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
