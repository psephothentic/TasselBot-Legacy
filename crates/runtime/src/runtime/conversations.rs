use super::Runtime;
use crate::{
    domain::{LOCAL_OWNER_ID, validate_objective},
    error::{Result, RuntimeError},
    model_framework::{ModelFramework, roles::ModelRoleKind},
    model_provider::{
        ModelControl, ModelMessage, ModelProvider, ModelPurpose, ModelRequest, ModelRole,
        ModelStreamEvent,
    },
    store::{NewObjective, Store, conversations::GenerationInput},
};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};
use tasselbot_protocol::{
    MessageAttribution, MessagePart, MessageRecord, MessageRole, MessageStatus, Request, Response,
    TeammateProfile,
};
use tokio::sync::{Semaphore, mpsc, watch};
use uuid::Uuid;

pub(super) const MARKER_CALL: &str = "conversation-marker";
const MAX_RESPONSE_BYTES: usize = 64 * 1024;
const MAX_GENERATIONS: usize = 8;
const MAX_PROMPT_BYTES: usize = 12 * 1024;
const AVATARS: &[&str] = &[
    "person.crop.circle",
    "sparkle",
    "leaf",
    "book",
    "terminal",
    "compass.drawing",
    "lightbulb",
];

pub(super) struct Generations {
    active: Mutex<HashMap<String, Running>>,
    updates: watch::Sender<u64>,
    subscribers: Semaphore,
}

struct Running {
    cancel: watch::Sender<bool>,
    connections: Vec<String>,
}

impl Default for Generations {
    fn default() -> Self {
        Self {
            active: Mutex::default(),
            updates: watch::channel(0).0,
            subscribers: Semaphore::new(24),
        }
    }
}

impl Generations {
    fn active(&self) -> Result<MutexGuard<'_, HashMap<String, Running>>> {
        self.active
            .lock()
            .map_err(|_| RuntimeError::Internal("generation state unavailable".into()))
    }

    fn changed(&self) {
        self.updates
            .send_modify(|revision| *revision = revision.wrapping_add(1));
    }
}

impl Runtime {
    pub(super) async fn conversation_request(
        &self,
        request: &Request,
        request_id: &str,
    ) -> Result<Response> {
        match request {
            Request::ListTeammates { after } => {
                if let Some(id) = after {
                    validate_id(id)?;
                }
                Ok(Response::Teammates {
                    teammates: self.store.teammates(after.as_deref())?,
                })
            }
            Request::SaveTeammate {
                teammate_id,
                profile,
            } => {
                if let Some(id) = teammate_id {
                    validate_id(id)?;
                }
                validate_profile(profile)?;
                Ok(Response::Teammate {
                    teammate: self.store.save_teammate(teammate_id.as_deref(), profile)?,
                })
            }
            Request::ArchiveTeammate { teammate_id } => {
                validate_id(teammate_id)?;
                Ok(Response::Teammate {
                    teammate: self.store.archive_teammate(teammate_id)?,
                })
            }
            Request::ListConversations {
                teammate_id,
                before,
            } => {
                validate_id(teammate_id)?;
                if let Some(cursor) = before {
                    validate_id(&cursor.id)?;
                    bounded(&cursor.updated_at, 40, "Conversation cursor", true)?;
                }
                Ok(Response::Conversations {
                    conversations: self.store.conversations(teammate_id, before.as_ref())?,
                })
            }
            Request::GetConversation { conversation_id } => {
                validate_id(conversation_id)?;
                Ok(Response::Conversation {
                    conversation: self.store.conversation(conversation_id)?,
                })
            }
            Request::CreateConversation { teammate_id, title } => {
                validate_id(teammate_id)?;
                bounded(title, 200, "Conversation title", true)?;
                Ok(Response::Conversation {
                    conversation: self.store.create_conversation(teammate_id, title.trim())?,
                })
            }
            Request::RenameConversation {
                conversation_id,
                title,
            } => {
                validate_id(conversation_id)?;
                bounded(title, 200, "Conversation title", true)?;
                Ok(Response::Conversation {
                    conversation: self
                        .store
                        .update_conversation(conversation_id, Some(title.trim()))?,
                })
            }
            Request::ArchiveConversation { conversation_id } => {
                validate_id(conversation_id)?;
                Ok(Response::Conversation {
                    conversation: self.store.update_conversation(conversation_id, None)?,
                })
            }
            Request::ReadConversation {
                conversation_id,
                before_position,
            } => {
                validate_id(conversation_id)?;
                let (conversation, messages, has_older) = self
                    .store
                    .conversation_page(conversation_id, *before_position)?;
                Ok(Response::ConversationPage {
                    runtime_instance_id: self.instance_id().to_string(),
                    conversation,
                    messages,
                    has_older,
                })
            }
            Request::ListMessages {
                conversation_id,
                before_position,
            } => {
                validate_id(conversation_id)?;
                let (messages, has_older) =
                    self.store.messages(conversation_id, *before_position)?;
                Ok(Response::Messages {
                    messages,
                    has_older,
                })
            }
            Request::SendMessage {
                conversation_id,
                message_id,
                parts,
            } => {
                validate_id(conversation_id)?;
                validate_id(message_id)?;
                if parts.is_empty()
                    || parts.len() > 16
                    || message_text(parts).len() > MAX_PROMPT_BYTES
                    || message_text(parts).trim().is_empty()
                {
                    return Err(RuntimeError::InvalidRequest(
                        "Enter a message of up to 12 KiB.".into(),
                    ));
                }
                self.start_generation(
                    conversation_id,
                    &Uuid::new_v4().to_string(),
                    GenerationInput::Send {
                        id: message_id,
                        parts,
                    },
                )
            }
            Request::RepeatMessage {
                message_id,
                attempt_id,
                mode,
            } => {
                validate_id(message_id)?;
                validate_id(attempt_id)?;
                let previous = self.store.message(message_id)?;
                self.start_generation(
                    &previous.conversation_id,
                    attempt_id,
                    GenerationInput::Repeat {
                        attempt: &previous,
                        mode: *mode,
                    },
                )
            }
            Request::StopMessage { message_id } => {
                validate_id(message_id)?;
                let message = self.store.message(message_id)?;
                if message.role != MessageRole::Assistant {
                    return Err(RuntimeError::InvalidRequest(
                        "Select an assistant response.".into(),
                    ));
                }
                self.store.stop_generation(message_id)?;
                if let Some(running) = self.generations.active()?.get(message_id) {
                    running.cancel.send_replace(true);
                }
                self.generations.changed();
                Ok(Response::Message {
                    message: self.store.message(message_id)?,
                })
            }
            Request::WatchMessage {
                message_id,
                after_revision,
            } => {
                validate_id(message_id)?;
                let _slot = self.generations.subscribers.try_acquire().map_err(|_| {
                    RuntimeError::Conflict("Too many activity subscriptions.".into())
                })?;
                let mut updates = self.generations.updates.subscribe();
                let wait = async {
                    loop {
                        let message = self.store.message(message_id)?;
                        if message.revision != *after_revision
                            || message.status != MessageStatus::Streaming
                        {
                            return Ok(Response::Message { message });
                        }
                        updates
                            .changed()
                            .await
                            .map_err(|_| RuntimeError::Internal("subscription closed".into()))?;
                    }
                };
                match tokio::time::timeout(Duration::from_secs(12), wait).await {
                    Ok(result) => result,
                    Err(_) => Ok(Response::Message {
                        message: self.store.message(message_id)?,
                    }),
                }
            }
            Request::CreateConversationObjective {
                conversation_id,
                request,
                success_conditions,
            } => {
                validate_id(conversation_id)?;
                validate_objective(request, success_conditions)?;
                let Some(marker) = success_conditions
                    .first()
                    .and_then(|condition| condition.trim().strip_prefix("marker:"))
                    .map(str::trim)
                else {
                    return Err(RuntimeError::InvalidRequest(
                        "Enter an exact marker criterion.".into(),
                    ));
                };
                if success_conditions.len() != 1 || marker.is_empty() {
                    return Err(RuntimeError::InvalidRequest(
                        "Linked objectives support one exact marker criterion.".into(),
                    ));
                }
                crate::policy::canonical_demo_args(marker, "artifact:validation")?;
                let conversation = self.store.conversation(conversation_id)?;
                let (objective, run) = self.store.create_objective_linked(
                    NewObjective {
                        client_request_id: request_id.into(),
                        owner_id: LOCAL_OWNER_ID.into(),
                        agent_id: conversation.teammate_id,
                        request: request.trim().into(),
                        success_conditions: success_conditions
                            .iter()
                            .map(|condition| condition.trim().to_string())
                            .collect(),
                        background_authorized: false,
                    },
                    Some(conversation_id),
                )?;
                Ok(Response::ObjectiveCreated { objective, run })
            }
            Request::ListConversationObjectiveLinks { objective_ids } => {
                if objective_ids.len() > 100 {
                    return Err(RuntimeError::InvalidRequest(
                        "At most 100 objectives per request.".into(),
                    ));
                }
                for id in objective_ids {
                    validate_id(id)?;
                }
                Ok(Response::ConversationObjectiveLinks {
                    links: self.store.conversation_objective_links(objective_ids)?,
                })
            }
            Request::DiscoverModels { connection_id } => {
                bounded(connection_id, 128, "Connection ID", true)?;
                let framework = self
                    .provider_registry()?
                    .discovery_framework(connection_id)
                    .map_err(model_error)?;
                let models = framework
                    .discover_catalog(connection_id)
                    .await
                    .map_err(model_error)?;
                Ok(Response::DiscoveredModels {
                    models: serde_json::to_value(models)?,
                })
            }
            _ => Err(RuntimeError::Internal(
                "unexpected conversation request".into(),
            )),
        }
    }

    fn start_generation(
        &self,
        conversation: &str,
        id: &str,
        input: GenerationInput<'_>,
    ) -> Result<Response> {
        let mut active = self.generations.active()?;
        let existing = match input {
            GenerationInput::Send { id, .. } => self.store.initial_reply(id)?,
            GenerationInput::Repeat { .. } => self.store.started_generation(id)?,
        };
        if let Some(message) = existing {
            let same_input = match input {
                GenerationInput::Send { id, parts } => {
                    message.input_id.as_deref() == Some(id)
                        && message.replaces_id.is_none()
                        && self.store.message(id)?.parts == parts
                }
                GenerationInput::Repeat { attempt, .. } => {
                    message.replaces_id.as_deref() == Some(&attempt.id)
                }
            };
            if message.conversation_id != conversation || !same_input {
                return Err(RuntimeError::Conflict(
                    "Message ID has already been used.".into(),
                ));
            }
            return Ok(Response::Message { message });
        }
        if let GenerationInput::Send { id, .. } = input
            && self.store.started_generation(id)?.is_some()
        {
            return Err(RuntimeError::Conflict(
                "Message ID has already been used.".into(),
            ));
        }
        if self.is_stopping() || active.len() >= MAX_GENERATIONS {
            return Err(RuntimeError::Conflict(
                "The runtime cannot start another reply right now.".into(),
            ));
        }
        let teammate = self
            .store
            .teammate(&self.store.conversation(conversation)?.teammate_id)?;
        let (framework, connections) = {
            let registry = self.provider_registry()?;
            let mut route = registry
                .resolve_role_route(ModelRoleKind::Main, Some(&teammate.id))
                .map_err(model_error)?;
            if registry
                .role_routing()
                .agent_overrides
                .contains_key(&teammate.id)
            {
                // A teammate override is an explicit selection. It may not silently become the global route.
                route.truncate(1);
            }
            if route.is_empty()
                || (!registry.has_active_route()
                    && !registry
                        .role_routing()
                        .agent_overrides
                        .contains_key(&teammate.id))
            {
                return Err(RuntimeError::InvalidRequest(
                    "Select a main model in Settings or a model for this teammate.".into(),
                ));
            }
            let framework = registry.framework_for_route(&route).map_err(model_error)?;
            let connections = route
                .into_iter()
                .take(4)
                .map(|target| target.connection)
                .collect();
            (framework, connections)
        };
        let message = self.store.begin_generation(conversation, id, input)?;
        let (cancel, cancelled) = watch::channel(false);
        active.insert(
            message.id.clone(),
            Running {
                cancel,
                connections,
            },
        );
        let task = ChatGeneration {
            store: Arc::clone(&self.store),
            state: Arc::clone(&self.generations),
            message: message.clone(),
            profile: teammate.profile,
            framework,
        };
        tokio::spawn(task.run(cancelled));
        Ok(Response::Message { message })
    }

    pub(super) fn interrupt_connection_generations(&self, connection: &str) -> Result<()> {
        let active = self.generations.active()?;
        for running in active
            .values()
            .filter(|item| item.connections.iter().any(|id| id == connection))
        {
            running.cancel.send_replace(true);
        }
        Ok(())
    }

    pub(super) async fn verify_linked_marker(&self, run: &str) -> Result<()> {
        let Some(marker) = self.store.linked_marker(run)? else {
            return Ok(());
        };
        let existing = self
            .store
            .get_dispatch_by_key(run, MARKER_CALL, MARKER_CALL)?
            .ok_or_else(|| {
                RuntimeError::Conflict("The approved marker has not been written.".into())
            })?;
        let intent = existing.record;
        let (_, digest) =
            crate::policy::canonical_demo_args(&marker, &crate::domain::demo_target(run))?;
        if intent.args_digest != digest
            || intent.status != tasselbot_protocol::DispatchStatus::Completed
        {
            return Err(RuntimeError::Conflict(
                "No completed write matches this objective.".into(),
            ));
        }
        if !matches!(
            tokio::time::timeout(Duration::from_secs(2), self.provider.reconcile(&intent)).await,
            Ok(crate::provider::Reconciliation::Confirmed(_))
        ) {
            return Err(RuntimeError::Conflict(
                "The marker artifact could not be verified.".into(),
            ));
        }
        Ok(())
    }

    pub(super) fn interrupt_chat(&self) -> Result<()> {
        let active = self.generations.active()?;
        self.store.interrupt_generations()?;
        for running in active.values() {
            running.cancel.send_replace(true);
        }
        self.generations.changed();
        Ok(())
    }
}

struct ChatGeneration {
    store: Arc<Store>,
    state: Arc<Generations>,
    message: MessageRecord,
    profile: TeammateProfile,
    framework: ModelFramework,
}

impl ChatGeneration {
    async fn run(self, cancelled: watch::Receiver<bool>) {
        if let Err(error) = self.generate(cancelled).await {
            tracing::error!(%error, message_id = %self.message.id, "could not persist chat response");
            let mut message = self.message.clone();
            if let Ok(saved) = self.store.message(&self.message.id) {
                message = saved;
            }
            if let Err(persist_error) = self.store.record_generation(
                &message.id,
                &message.parts,
                MessageStatus::Failed,
                message.attribution.as_ref(),
                Some("Response storage failed. Check runtime storage and try again."),
            ) {
                tracing::error!(%persist_error, message_id = %message.id, "chat recovery requires runtime restart");
            }
        }
        if let Ok(mut active) = self.state.active() {
            active.remove(&self.message.id);
        }
        self.state.changed();
    }

    async fn generate(&self, cancelled: watch::Receiver<bool>) -> Result<()> {
        let limits = self.framework.capabilities();
        let output = limits.max_output_tokens.unwrap_or(1024).min(2048);
        let context = limits.max_context_tokens.unwrap_or(48 * 1024);
        let mut messages = self
            .store
            .context(&self.message)?
            .into_iter()
            .filter_map(|record| {
                let content = message_text(&record.parts);
                let role = match record.role {
                    MessageRole::User => ModelRole::User,
                    MessageRole::Assistant => ModelRole::Assistant,
                };
                (!content.trim().is_empty()).then_some(ModelMessage {
                    role,
                    content,
                    name: None,
                })
            })
            .collect::<Vec<_>>();
        let system = ModelMessage {
            role: ModelRole::System,
            content: format!(
                "You are {}.\nRole: {}\n{}",
                self.profile.name, self.profile.role, self.profile.instructions
            ),
            name: None,
        };
        let budget = (context.saturating_sub(output).saturating_sub(512) as usize).min(48 * 1024);
        let system_size = serde_json::to_vec(&system)?.len();
        while messages.len() > 1 && serde_json::to_vec(&messages)?.len() + system_size > budget {
            messages.remove(0);
            if messages
                .first()
                .is_some_and(|message| message.role == ModelRole::Assistant)
            {
                messages.remove(0);
            }
        }
        messages.insert(0, system);
        let request = ModelRequest {
            request_id: self.message.id.clone(),
            purpose: ModelPurpose::Conversation,
            messages,
            model_hint: None,
            max_output_tokens: output,
            deadline_unix_ms: None,
            response_schema: None,
        };
        let (events, mut incoming) = mpsc::channel(16);
        let mut provider = self
            .framework
            .invoke(request, ModelControl { cancelled, events });
        let mut text = String::new();
        let mut attribution = None;
        let mut dirty = false;
        let mut flushing = tokio::time::interval(Duration::from_millis(40));
        flushing.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let outcome = loop {
            tokio::select! {
                event = incoming.recv() => {
                    if let Some(event) = event {
                        if !reduce(event, &mut text, &mut attribution) {
                            break Err(crate::model_provider::ModelProviderError::InvalidResponse("Response reached the conversation size limit.".into()));
                        }
                        dirty = true;
                    } else {
                        break provider.await;
                    }
                }
                result = &mut provider => {
                    while let Ok(event) = incoming.try_recv() {
                        reduce(event, &mut text, &mut attribution);
                    }
                    break result;
                }
                _ = flushing.tick() => {
                    if dirty {
                        if !self.persist(&text, MessageStatus::Streaming, attribution.as_ref(), None)? {
                            return Ok(());
                        }
                        dirty = false;
                    }
                }
            }
        };
        let (status, error) = match outcome {
            Ok(response) if response.content.len() <= MAX_RESPONSE_BYTES => {
                text = response.content;
                let finish_reason = serde_json::to_value(&response.finish_reason)?
                    .as_str()
                    .unwrap_or("unknown")
                    .to_string();
                if let Some(info) = attribution.as_mut() {
                    info.provider_request_id = response.provider_request_id;
                    info.finish_reason = finish_reason;
                    info.input_tokens = response.usage.input_tokens;
                    info.output_tokens = response.usage.output_tokens;
                    info.total_tokens = response.usage.total_tokens;
                }
                if text.trim().is_empty() {
                    (
                        MessageStatus::Failed,
                        Some("The model returned no reply.".to_string()),
                    )
                } else {
                    (MessageStatus::Completed, None)
                }
            }
            Ok(_) => (
                MessageStatus::Failed,
                Some("Response reached the conversation size limit.".into()),
            ),
            Err(crate::model_provider::ModelProviderError::Cancelled) => (
                MessageStatus::Interrupted,
                Some("The provider connection changed or the runtime stopped.".into()),
            ),
            Err(error) => (MessageStatus::Failed, Some(error.to_string())),
        };
        self.persist(&text, status, attribution.as_ref(), error.as_deref())?;
        Ok(())
    }

    fn persist(
        &self,
        text: &str,
        status: MessageStatus,
        attribution: Option<&MessageAttribution>,
        error: Option<&str>,
    ) -> Result<bool> {
        let parts = if text.is_empty() {
            Vec::new()
        } else {
            vec![MessagePart::Text(text.to_string())]
        };
        let updated =
            self.store
                .record_generation(&self.message.id, &parts, status, attribution, error)?;
        if updated {
            self.state.changed();
        }
        Ok(updated)
    }
}

fn reduce(
    event: ModelStreamEvent,
    text: &mut String,
    attribution: &mut Option<MessageAttribution>,
) -> bool {
    match event {
        ModelStreamEvent::OutputDelta(delta) => {
            if text.len().saturating_add(delta.len()) > MAX_RESPONSE_BYTES {
                return false;
            }
            text.push_str(&delta);
        }
        ModelStreamEvent::RouteAccepted {
            connection_id,
            model_id,
        } => {
            *attribution = Some(MessageAttribution {
                connection_id,
                model_id,
                provider_request_id: None,
                finish_reason: "in_progress".into(),
                input_tokens: None,
                output_tokens: None,
                total_tokens: None,
            });
        }
        _ => {}
    }
    true
}

fn message_text(parts: &[MessagePart]) -> String {
    parts
        .iter()
        .map(|part| match part {
            MessagePart::Text(text) => text.as_str(),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn model_error(error: crate::model_provider::ModelProviderError) -> RuntimeError {
    RuntimeError::InvalidRequest(error.to_string())
}

fn validate_id(id: &str) -> Result<Uuid> {
    Uuid::parse_str(id)
        .ok()
        .filter(|uuid| uuid.to_string() == id)
        .ok_or_else(|| RuntimeError::InvalidRequest("A canonical UUID is required.".into()))
}

fn bounded(value: &str, maximum: usize, label: &str, required: bool) -> Result<()> {
    if value.len() > maximum || (required && value.trim().is_empty()) || value.contains('\0') {
        return Err(RuntimeError::InvalidRequest(format!(
            "{label} must be valid text of at most {maximum} bytes."
        )));
    }
    Ok(())
}

fn validate_profile(profile: &TeammateProfile) -> Result<()> {
    bounded(&profile.name, 96, "Name", true)?;
    bounded(&profile.description, 512, "Description", false)?;
    bounded(&profile.role, 160, "Role", false)?;
    bounded(&profile.instructions, 4096, "Instructions", false)?;
    if !AVATARS.contains(&profile.avatar.as_str()) {
        return Err(RuntimeError::InvalidRequest(
            "Choose a supported avatar symbol.".into(),
        ));
    }
    Ok(())
}
