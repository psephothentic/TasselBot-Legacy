//! Versioned wire types shared by the Rust service, test client and native app.

use serde::{Deserialize, Serialize};
use serde_json::Value;

mod conversations;
pub use conversations::*;

pub const PROTOCOL_VERSION: u16 = 1;
pub const MAX_FRAME_BYTES: usize = 1_048_576;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct RequestEnvelope {
    pub protocol_version: u16,
    pub request_id: String,
    pub auth_token: String,
    pub request: Request,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum Request {
    EnableAgent {
        run_id: String,
        #[serde(default)]
        limits: AgentLimits,
    },
    Health,
    ProtocolVersion,
    RuntimeStatus,
    CreateObjective {
        agent_id: String,
        request: String,
        success_conditions: Vec<String>,
        background_authorized: bool,
    },
    ListObjectives {
        limit: u32,
    },
    GetObjective {
        objective_id: String,
    },
    GetRun {
        run_id: String,
    },
    ListRuns {
        objective_id: String,
        limit: u32,
    },
    ListEvents {
        run_id: String,
        after_sequence: u64,
        limit: u32,
    },
    StartRun {
        run_id: String,
    },
    PauseRun {
        run_id: String,
    },
    ResumeRun {
        run_id: String,
    },
    CancelRun {
        run_id: String,
    },
    GrantCapability {
        run_id: String,
        capability: String,
        resource_scope: String,
        ttl_seconds: u64,
    },
    RevokeCapability {
        grant_id: String,
    },
    Approve {
        approval_id: String,
        allow: bool,
    },
    ExecuteDemoAction {
        run_id: String,
        step_id: String,
        call_id: String,
        message: String,
    },
    CompleteRun {
        run_id: String,
    },
    SetBackgroundExecution {
        enabled: bool,
    },
    ListProviderInventory,
    ListModelConnections,
    UpsertModelConnection {
        connection: Value,
        api_key: Option<String>,
    },
    DisconnectModelConnection {
        connection_id: String,
    },
    SetModelRoleRouting {
        roles: Value,
    },
    GetModelRoleRouting,
    EvaluateApprovalAdvisory {
        run_id: String,
        tool_id: String,
        summary: String,
    },
    ListTeammates {
        after: Option<String>,
    },
    SaveTeammate {
        teammate_id: Option<String>,
        profile: TeammateProfile,
    },
    ArchiveTeammate {
        teammate_id: String,
    },
    ListConversations {
        teammate_id: String,
        before: Option<ConversationCursor>,
    },
    CreateConversation {
        teammate_id: String,
        title: String,
    },
    RenameConversation {
        conversation_id: String,
        title: String,
    },
    ArchiveConversation {
        conversation_id: String,
    },
    ReadConversation {
        conversation_id: String,
        before_position: Option<u64>,
    },
    ListMessages {
        conversation_id: String,
        before_position: Option<u64>,
    },
    SendMessage {
        conversation_id: String,
        message_id: String,
        parts: Vec<MessagePart>,
    },
    RepeatMessage {
        message_id: String,
        attempt_id: String,
        mode: RepeatMode,
    },
    StopMessage {
        message_id: String,
    },
    WatchMessage {
        message_id: String,
        after_revision: u64,
    },
    CreateConversationObjective {
        conversation_id: String,
        request: String,
        success_conditions: Vec<String>,
    },
    ListConversationObjectiveLinks {
        objective_ids: Vec<String>,
    },
    UpdateModelCredential {
        connection_id: String,
        api_key: String,
    },
    SetTeammateModel {
        teammate_id: String,
        target: Option<Value>,
    },
    CompareAndSetModelRoleRouting {
        expected: Value,
        roles: Value,
    },
    GetConversation {
        conversation_id: String,
    },
    SaveModelCard {
        connection_id: String,
        card: Value,
    },
    GetRunActivity {
        run_id: String,
    },
    DiscoverModels {
        connection_id: String,
    },
    Shutdown,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct ResponseEnvelope {
    pub protocol_version: u16,
    pub request_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub response: Option<Response>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<WireError>,
}

impl ResponseEnvelope {
    pub fn success(request_id: impl Into<String>, response: Response) -> Self {
        Self {
            protocol_version: PROTOCOL_VERSION,
            request_id: request_id.into(),
            response: Some(response),
            error: None,
        }
    }

    pub fn failure(request_id: impl Into<String>, error: WireError) -> Self {
        Self {
            protocol_version: PROTOCOL_VERSION,
            request_id: request_id.into(),
            response: None,
            error: Some(error),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum Response {
    Health {
        runtime_version: String,
        protocol_version: u16,
        database_schema_version: u32,
        runtime_instance_id: String,
    },
    ProtocolVersion {
        current: u16,
        supported: Vec<u16>,
    },
    RuntimeStatus {
        runtime_instance_id: String,
        background_execution_enabled: bool,
        active_run_count: u32,
        database_schema_version: u32,
        socket_path: String,
    },
    ObjectiveCreated {
        objective: ObjectiveRecord,
        run: RunRecord,
    },
    Objectives {
        objectives: Vec<ObjectiveRecord>,
    },
    Objective {
        objective: Option<ObjectiveRecord>,
    },
    Run {
        run: Option<RunRecord>,
    },
    Runs {
        runs: Vec<RunRecord>,
    },
    Events {
        events: Vec<RunEvent>,
        next_sequence: u64,
    },
    CommandAccepted {
        run: RunRecord,
    },
    CapabilityGranted {
        grant_id: String,
        run_id: String,
        capability: String,
        resource_scope: String,
        expires_at: String,
    },
    CapabilityRevoked {
        grant_id: String,
    },
    ApprovalRequired {
        approval_id: String,
        run_id: String,
        tool_id: String,
        target_resource: String,
        args_digest: String,
        expires_at: String,
        preview: String,
    },
    ApprovalDecision {
        approval_id: String,
        status: String,
    },
    Dispatch {
        intent: DispatchIntentRecord,
        result: Option<DispatchResultRecord>,
    },
    BackgroundExecution {
        enabled: bool,
    },
    ProviderInventory {
        providers: Value,
    },
    ModelConnections {
        connections: Value,
        roles: Value,
    },
    ModelConnectionUpdated {
        connection_id: String,
        reloaded: bool,
    },
    ModelConnectionDisconnected {
        connection_id: String,
    },
    ModelRoleRouting {
        roles: Value,
    },
    ApprovalAdvisory {
        assessment: Value,
    },
    Teammates {
        teammates: Vec<TeammateRecord>,
    },
    Teammate {
        teammate: TeammateRecord,
    },
    Conversations {
        conversations: Vec<ConversationRecord>,
    },
    Conversation {
        conversation: ConversationRecord,
    },
    ConversationPage {
        runtime_instance_id: String,
        conversation: ConversationRecord,
        messages: Vec<MessageRecord>,
        has_older: bool,
    },
    Messages {
        messages: Vec<MessageRecord>,
        has_older: bool,
    },
    Message {
        message: MessageRecord,
    },
    ConversationObjectiveLinks {
        links: Vec<ConversationObjectiveLink>,
    },
    RunActivity {
        approvals: Value,
        artifacts: Value,
    },
    DiscoveredModels {
        models: Value,
    },
    ShutdownAccepted,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    Unauthorized,
    UnsupportedProtocol,
    InvalidRequest,
    NotFound,
    Conflict,
    InvalidTransition,
    PermissionRequired,
    PermitInvalid,
    BudgetExhausted,
    DuplicateDispatch,
    IdempotencyConflict,
    UnknownEffect,
    StorageFailure,
    RuntimeUnavailable,
    Internal,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct WireError {
    pub code: ErrorCode,
    pub message: String,
    pub retryable: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum ObjectiveStatus {
    Active,
    Completed,
    Failed,
    Cancelled,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RunStatus {
    Draft,
    Queued,
    Planning,
    Ready,
    Running,
    WaitingForApproval,
    RetryWait,
    Verifying,
    NeedsReview,
    Blocked,
    Pausing,
    Paused,
    Cancelling,
    Completed,
    Failed,
    Cancelled,
}

impl RunStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Queued => "queued",
            Self::Planning => "planning",
            Self::Ready => "ready",
            Self::Running => "running",
            Self::WaitingForApproval => "waiting_for_approval",
            Self::RetryWait => "retry_wait",
            Self::Verifying => "verifying",
            Self::NeedsReview => "needs_review",
            Self::Blocked => "blocked",
            Self::Pausing => "pausing",
            Self::Paused => "paused",
            Self::Cancelling => "cancelling",
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
        }
    }

    pub fn is_terminal(&self) -> bool {
        matches!(self, Self::Completed | Self::Failed | Self::Cancelled)
    }

    pub fn can_pause(&self) -> bool {
        matches!(
            self,
            Self::Queued
                | Self::Planning
                | Self::Ready
                | Self::Running
                | Self::WaitingForApproval
                | Self::RetryWait
                | Self::Verifying
                | Self::NeedsReview
                | Self::Blocked
        )
    }

    pub fn can_transition_to(&self, next: &Self) -> bool {
        if self == next {
            return true;
        }
        match self {
            Self::Draft => matches!(next, Self::Queued | Self::Cancelled),
            Self::Queued => matches!(next, Self::Planning | Self::Pausing | Self::Cancelling),
            Self::Planning => matches!(
                next,
                Self::Ready | Self::Blocked | Self::Pausing | Self::Cancelling | Self::Failed
            ),
            Self::Ready => matches!(
                next,
                Self::Running | Self::WaitingForApproval | Self::Pausing | Self::Cancelling
            ),
            Self::Running => matches!(
                next,
                Self::Verifying
                    | Self::RetryWait
                    | Self::WaitingForApproval
                    | Self::Blocked
                    | Self::Pausing
                    | Self::Cancelling
                    | Self::Failed
            ),
            Self::WaitingForApproval => matches!(
                next,
                Self::Running | Self::Blocked | Self::Pausing | Self::Cancelling
            ),
            Self::RetryWait => matches!(
                next,
                Self::Running | Self::Blocked | Self::Pausing | Self::Cancelling
            ),
            Self::Verifying => matches!(
                next,
                Self::Completed
                    | Self::Running
                    | Self::NeedsReview
                    | Self::Pausing
                    | Self::Cancelling
                    | Self::Failed
            ),
            Self::NeedsReview => matches!(
                next,
                Self::Planning | Self::Running | Self::Completed | Self::Pausing | Self::Cancelling
            ),
            Self::Blocked => matches!(
                next,
                Self::Planning | Self::Running | Self::Pausing | Self::Cancelling
            ),
            Self::Pausing => matches!(next, Self::Paused | Self::Cancelling | Self::Failed),
            Self::Paused => matches!(
                next,
                Self::Planning
                    | Self::Ready
                    | Self::Running
                    | Self::WaitingForApproval
                    | Self::RetryWait
                    | Self::Verifying
                    | Self::Blocked
                    | Self::NeedsReview
                    | Self::Cancelling
            ),
            Self::Cancelling => matches!(next, Self::Cancelled | Self::Failed),
            Self::Completed | Self::Failed | Self::Cancelled => false,
        }
    }
}

impl std::str::FromStr for RunStatus {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "draft" => Ok(Self::Draft),
            "queued" => Ok(Self::Queued),
            "planning" => Ok(Self::Planning),
            "ready" => Ok(Self::Ready),
            "running" => Ok(Self::Running),
            "waiting_for_approval" => Ok(Self::WaitingForApproval),
            "retry_wait" => Ok(Self::RetryWait),
            "verifying" => Ok(Self::Verifying),
            "needs_review" => Ok(Self::NeedsReview),
            "blocked" => Ok(Self::Blocked),
            "pausing" => Ok(Self::Pausing),
            "paused" => Ok(Self::Paused),
            "cancelling" => Ok(Self::Cancelling),
            "completed" => Ok(Self::Completed),
            "failed" => Ok(Self::Failed),
            "cancelled" => Ok(Self::Cancelled),
            other => Err(format!("unknown run status: {other}")),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct ObjectiveRecord {
    pub id: String,
    pub owner_id: String,
    pub agent_id: String,
    pub request: String,
    pub success_conditions: Vec<String>,
    pub status: ObjectiveStatus,
    pub current_run_id: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct RunRecord {
    pub id: String,
    pub objective_id: String,
    pub parent_run_id: Option<String>,
    pub status: RunStatus,
    pub created_at: String,
    pub updated_at: String,
    pub checkpoint_id: Option<String>,
    pub worker_id: Option<String>,
    pub fencing_token: u64,
    pub background_authorized: bool,
    pub paused_from: Option<RunStatus>,
    pub outcome: Option<String>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct RunEvent {
    pub sequence: u64,
    pub run_id: String,
    pub event_type: String,
    pub occurred_at: String,
    pub payload: Value,
    pub worker_id: Option<String>,
    pub fencing_token: Option<u64>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum DispatchStatus {
    Authorized,
    Dispatching,
    Completed,
    Failed,
    NotStarted,
    Unknown,
}

impl DispatchStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Authorized => "authorized",
            Self::Dispatching => "dispatching",
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::NotStarted => "not_started",
            Self::Unknown => "unknown",
        }
    }
}

impl std::str::FromStr for DispatchStatus {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "authorized" => Ok(Self::Authorized),
            "dispatching" => Ok(Self::Dispatching),
            "completed" => Ok(Self::Completed),
            "failed" => Ok(Self::Failed),
            "not_started" => Ok(Self::NotStarted),
            "unknown" => Ok(Self::Unknown),
            other => Err(format!("unknown dispatch status: {other}")),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct DispatchIntentRecord {
    pub dispatch_id: String,
    pub run_id: String,
    pub step_id: String,
    pub call_id: String,
    pub tool_id: String,
    pub capability: String,
    pub args_digest: String,
    pub target_resource: String,
    pub grant_id: String,
    pub status: DispatchStatus,
    pub fencing_token: u64,
    pub idempotency_key: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct DispatchResultRecord {
    pub dispatch_id: String,
    pub outcome: DispatchStatus,
    pub effect_state: String,
    pub output: Value,
    pub created_at: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_round_trips_with_stable_tagged_shape() {
        let request = Request::CreateObjective {
            agent_id: "agent-local".into(),
            request: "Write a marker".into(),
            success_conditions: vec!["Marker exists".into()],
            background_authorized: false,
        };
        let value = serde_json::to_value(&request).expect("serialize request");
        assert_eq!(value["type"], "create_objective");
        assert_eq!(serde_json::from_value::<Request>(value).unwrap(), request);
    }

    #[test]
    fn run_state_machine_distinguishes_pause_and_cancellation() {
        assert!(RunStatus::Running.can_transition_to(&RunStatus::Pausing));
        assert!(RunStatus::Pausing.can_transition_to(&RunStatus::Paused));
        assert!(RunStatus::Paused.can_transition_to(&RunStatus::Running));
        assert!(!RunStatus::Cancelled.can_transition_to(&RunStatus::Running));
        assert!(RunStatus::Cancelled.is_terminal());
        assert!(!RunStatus::Paused.is_terminal());
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct AgentLimits {
    pub models: u32,
    pub tools: u32,
    pub retries: u32,
    pub replans: u32,
    pub duration_ms: u64,
    pub context_tokens: u32,
    pub tokens: u64,
}
impl Default for AgentLimits {
    fn default() -> Self {
        Self {
            models: 24,
            tools: 8,
            retries: 2,
            replans: 2,
            duration_ms: 300_000,
            context_tokens: 16384,
            tokens: 128_000,
        }
    }
}
