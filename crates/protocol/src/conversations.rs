use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct TeammateProfile {
    pub name: String,
    pub description: String,
    pub avatar: String,
    pub role: String,
    pub instructions: String,
    pub marker_enabled: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct TeammateRecord {
    pub id: String,
    pub profile: TeammateProfile,
    pub archived: bool,
    pub generating: bool,
    pub active_objectives: u32,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct ConversationCursor {
    pub id: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct ConversationRecord {
    pub id: String,
    pub teammate_id: String,
    pub title: String,
    pub archived: bool,
    pub updated_at: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(tag = "type", content = "text", rename_all = "snake_case")]
pub enum MessagePart {
    Text(String),
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MessageStatus {
    Streaming,
    Completed,
    Failed,
    Cancelled,
    Interrupted,
}

impl MessageStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Streaming => "streaming",
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
            Self::Interrupted => "interrupted",
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MessageRole {
    User,
    Assistant,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RepeatMode {
    Retry,
    Regenerate,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct MessageAttribution {
    pub connection_id: String,
    pub model_id: String,
    pub provider_request_id: Option<String>,
    pub finish_reason: String,
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub total_tokens: Option<u64>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct MessageRecord {
    pub id: String,
    pub conversation_id: String,
    pub position: u64,
    pub role: MessageRole,
    pub parts: Vec<MessagePart>,
    pub status: MessageStatus,
    pub input_id: Option<String>,
    pub replaces_id: Option<String>,
    pub revision: u64,
    pub attribution: Option<MessageAttribution>,
    pub error: Option<String>,
    pub created_at: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct ConversationObjectiveLink {
    pub objective_id: String,
    pub conversation_id: String,
}
