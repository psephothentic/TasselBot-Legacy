//! Provider-neutral model request and response contracts for future runtime orchestration.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::future::Future;
use std::pin::Pin;
use thiserror::Error;

pub type ModelFuture<'a> =
    Pin<Box<dyn Future<Output = Result<ModelResponse, ModelProviderError>> + Send + 'a>>;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ModelRole {
    System,
    User,
    Assistant,
    Tool,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct ModelMessage {
    pub role: ModelRole,
    pub content: String,
    pub name: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ModelPurpose {
    Conversation,
    Plan,
    Act,
    Verify,
    Summarize,
    MemoryConsolidation,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct ModelRequest {
    pub request_id: String,
    pub purpose: ModelPurpose,
    pub messages: Vec<ModelMessage>,
    pub model_hint: Option<String>,
    pub max_output_tokens: u32,
    pub deadline_unix_ms: Option<u64>,
    pub response_schema: Option<Value>,
}

impl ModelRequest {
    pub fn validate(&self) -> Result<(), ModelProviderError> {
        if self.request_id.trim().is_empty() || self.request_id.len() > 128 {
            return Err(ModelProviderError::InvalidRequest(
                "model request ID must be non-empty and at most 128 bytes".into(),
            ));
        }
        if self.messages.is_empty() || self.messages.len() > 256 {
            return Err(ModelProviderError::InvalidRequest(
                "model request must contain between 1 and 256 messages".into(),
            ));
        }
        if self.max_output_tokens == 0 {
            return Err(ModelProviderError::InvalidRequest(
                "model output token budget must be positive".into(),
            ));
        }
        if self
            .messages
            .iter()
            .any(|message| message.content.trim().is_empty())
        {
            return Err(ModelProviderError::InvalidRequest(
                "model message content cannot be empty".into(),
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct ModelCapabilities {
    pub provider_id: String,
    pub provider_version: String,
    pub model_ids: Vec<String>,
    pub max_context_tokens: Option<u32>,
    pub max_output_tokens: Option<u32>,
    pub structured_output: bool,
    pub tool_call_output: bool,
    pub streaming_output: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct ModelUsage {
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub total_tokens: Option<u64>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct ModelResponse {
    pub request_id: String,
    pub provider_id: String,
    pub model_id: String,
    pub provider_request_id: Option<String>,
    pub content: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tool_calls: Vec<ModelToolCall>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<ModelMetadata>,
    pub finish_reason: ModelFinishReason,
    pub usage: ModelUsage,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ModelFinishReason {
    Completed,
    TokenLimit,
    Refused,
    ToolCalls,
    ProviderStopped,
}

#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum ModelProviderError {
    #[error("invalid model request: {0}")]
    InvalidRequest(String),
    #[error("provider credentials are unavailable")]
    AuthenticationRequired,
    #[error("model provider is temporarily unavailable: {0}")]
    Unavailable(String),
    #[error("model request cancelled")]
    Cancelled,
    #[error("model provider request timed out")]
    Timeout,
    #[error("model provider rate limit was reached")]
    RateLimited,
    #[error("model provider rejected the request: {0}")]
    Rejected(String),
    #[error("model provider returned an invalid response: {0}")]
    InvalidResponse(String),
    #[error("structured model output failed validation")]
    InvalidStructuredOutput { usage: ModelUsage },
}

/// Implementations own provider transport and must not expose credential material in errors.
/// Model providers receive only model request data. They do not receive a runtime
/// client, local IPC token, Store, policy broker, or approval operation.
pub trait ModelProvider: Send + Sync {
    fn capabilities(&self) -> ModelCapabilities;
    fn complete(&self, request: ModelRequest) -> ModelFuture<'_>;
    fn invoke(&self, request: ModelRequest, _control: ModelControl) -> ModelFuture<'_> {
        self.complete(request)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_request_validation_requires_budget_and_context() {
        let request = ModelRequest {
            request_id: "task-1".into(),
            purpose: ModelPurpose::Plan,
            messages: vec![ModelMessage {
                role: ModelRole::User,
                content: "Make a plan".into(),
                name: None,
            }],
            model_hint: None,
            max_output_tokens: 256,
            deadline_unix_ms: None,
            response_schema: None,
        };
        assert!(request.validate().is_ok());
        let mut invalid = request;
        invalid.max_output_tokens = 0;
        assert!(matches!(
            invalid.validate(),
            Err(ModelProviderError::InvalidRequest(_))
        ));
    }
}

/// Only public progress and structured output fragments belong on this channel.
/// The loop validates the final response, never an individual fragment.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum ModelStreamEvent {
    RouteAccepted {
        connection_id: String,
        model_id: String,
    },
    OutputDelta(String),
    ToolCall(ModelToolCall),
    Usage(ModelUsage),
    Finished(ModelFinishReason),
}

pub struct ModelControl {
    pub cancelled: tokio::sync::watch::Receiver<bool>,
    pub events: tokio::sync::mpsc::Sender<ModelStreamEvent>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ToolDefinition {
    pub name: String,
    pub capability: String,
    pub description: String,
    pub arguments: Value,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolCall {
    pub tool: String,
    pub criterion: usize,
    pub message: String,
}

/// A provider proposal. Only the runtime interprets proposals or grants authority.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct ModelToolCall {
    pub id: String,
    pub name: String,
    pub arguments: Value,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct ModelMetadata {
    pub connection_id: String,
    pub estimated_cost_usd_micros: Option<u64>,
}
