use crate::domain::{
    DEMO_CAPABILITY, DEMO_TOOL_ID, LOCAL_OWNER_ID, demo_target, validate_objective,
};
use crate::error::{Result, RuntimeError};
use crate::model_framework::{
    auth::CredentialStore,
    roles::{CredentialChange, ModelRegistryManager},
};
use crate::model_provider::ModelProvider;
use crate::paths::{RuntimeOwnership, RuntimePaths, ensure_private_dir, load_or_create_secret};
use crate::policy::{
    ActionAuthorizationRequest, PermitClaims, PermitDraft, PermitSigner, PolicyBroker,
    PolicyDecision, SignedPermit, canonical_demo_args, demo_preview,
};
use crate::provider::{
    AuthorizedExecution, DemoArtifactProvider, ExecutionProvider, Reconciliation,
};
use crate::store::{AuthorizationScope, NewDispatchIntent, NewObjective, PermitReplacement, Store};
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use subtle::ConstantTimeEq;
use tasselbot_protocol::{
    DispatchIntentRecord, DispatchResultRecord, DispatchStatus, PROTOCOL_VERSION, Request,
    RequestEnvelope, Response, ResponseEnvelope, RunStatus, WireError,
};
use uuid::Uuid;

pub(crate) mod agent;
mod conversations;

pub struct Runtime {
    model: Arc<dyn ModelProvider>,
    active_model_override: RwLock<Option<Arc<dyn ModelProvider>>>,
    model_registry: Mutex<ModelRegistryManager>,
    store: Arc<Store>,
    generations: Arc<conversations::Generations>,
    paths: RuntimePaths,
    _ownership: RuntimeOwnership,
    instance_id: String,
    auth_token: String,
    policy: PolicyBroker,
    provider: Arc<dyn ExecutionProvider>,
    started_at: Instant,
    stopping: AtomicBool,
    activated: AtomicBool,
}

impl Runtime {
    pub fn open(paths: RuntimePaths) -> Result<Self> {
        let store = crate::model_framework::default_credential_store();
        Self::open_with_credential_store(paths, store)
    }

    pub fn open_with_credential_store(
        paths: RuntimePaths,
        credential_store: Arc<dyn CredentialStore>,
    ) -> Result<Self> {
        let ownership = paths.acquire_ownership()?;
        ensure_private_dir(&paths.artifacts_dir)?;
        let auth = load_or_create_secret(&paths.auth_token_path, 32)?;
        let permit_key = load_or_create_secret(&paths.permit_key_path, 32)?;
        let store = Arc::new(Store::open(&paths.database_path)?);
        let signer = PermitSigner::new(permit_key)?;
        let provider = Arc::new(DemoArtifactProvider::new(
            paths.artifacts_dir.clone(),
            signer.clone(),
        ));
        let registry_path = paths.data_dir.join("models.json");
        let registry = ModelRegistryManager::open(&registry_path, credential_store)
            .map_err(|e| RuntimeError::InvalidRequest(e.to_string()))?;
        let active_override = if registry.has_active_route() {
            Some(Arc::new(
                registry
                    .build_framework()
                    .map_err(|e| RuntimeError::InvalidRequest(e.to_string()))?,
            ) as Arc<dyn ModelProvider>)
        } else {
            None
        };
        Ok(Self {
            model: Arc::new(agent::ScriptedModel),
            active_model_override: RwLock::new(active_override),
            model_registry: Mutex::new(registry),
            store: store.clone(),
            generations: Arc::default(),
            paths,
            _ownership: ownership,
            instance_id: Uuid::new_v4().to_string(),
            auth_token: hex::encode(auth),
            policy: PolicyBroker::new(store.clone(), signer),
            provider,
            started_at: Instant::now(),
            stopping: AtomicBool::new(false),
            activated: AtomicBool::new(false),
        })
    }

    /// Listener startup calls activation only after the socket is bound. The
    /// directory ownership locks are already held from construction onward.
    pub async fn activate(&self) -> Result<()> {
        if self
            .activated
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return Ok(());
        }
        if let Err(error) = self.recover_after_restart().await {
            self.activated.store(false, Ordering::Release);
            return Err(error);
        }
        Ok(())
    }

    pub fn with_model(mut self, model: Arc<dyn ModelProvider>) -> Self {
        self.model = model;
        if let Ok(mut guard) = self.active_model_override.write() {
            *guard = None;
        }
        self
    }

    pub fn model_registry(&self) -> &Mutex<ModelRegistryManager> {
        &self.model_registry
    }

    pub(crate) fn swap_active_model(
        &self,
        next: Option<Arc<dyn ModelProvider>>,
    ) -> std::result::Result<(), crate::model_provider::ModelProviderError> {
        let mut guard = self.active_model_override.write().map_err(|_| {
            crate::model_provider::ModelProviderError::Unavailable("model lock poisoned".into())
        })?;
        *guard = next;
        Ok(())
    }

    pub fn reload_model_framework(
        &self,
    ) -> std::result::Result<(), crate::model_provider::ModelProviderError> {
        let registry = self.model_registry.lock().map_err(|_| {
            crate::model_provider::ModelProviderError::Unavailable("registry lock poisoned".into())
        })?;
        let next = if registry.has_active_route() {
            Some(Arc::new(registry.build_framework()?) as Arc<dyn ModelProvider>)
        } else {
            None
        };
        self.swap_active_model(next)
    }

    fn provider_registry(&self) -> Result<std::sync::MutexGuard<'_, ModelRegistryManager>> {
        let mut current = self
            .model_registry
            .lock()
            .map_err(|_| RuntimeError::Internal("provider registry unavailable".into()))?;
        if current.ready().is_err() {
            let next = ModelRegistryManager::open(
                &self.paths.data_dir.join("models.json"),
                current.credential_store(),
            )
            .map_err(|error| {
                RuntimeError::Internal(format!("provider recovery is pending: {error}"))
            })?;
            let route = if next.has_active_route() {
                Some(Arc::new(
                    next.build_framework()
                        .map_err(|error| RuntimeError::Internal(error.to_string()))?,
                ) as Arc<dyn ModelProvider>)
            } else {
                None
            };
            self.swap_active_model(route)
                .map_err(|error| RuntimeError::Internal(error.to_string()))?;
            *current = next;
        }
        Ok(current)
    }

    fn roles_value(&self) -> Result<serde_json::Value> {
        let registry = self.provider_registry()?;
        Ok(serde_json::to_value(registry.role_routing())?)
    }

    async fn lock_model_credentials(
        &self,
        connection: &str,
    ) -> Result<tokio::sync::OwnedMutexGuard<()>> {
        if connection.is_empty() || connection.len() > 128 {
            return Err(RuntimeError::InvalidRequest(
                "Invalid model connection ID.".into(),
            ));
        }
        let credentials = self.provider_registry()?.credential_store();
        let lock = crate::model_framework::auth::credential_refresh_lock(&credentials, connection)
            .map_err(|error| RuntimeError::Internal(error.to_string()))?;
        Ok(lock.lock_owned().await)
    }

    fn update_model_registry(
        &self,
        change: CredentialChange<'_>,
        apply: impl FnOnce(
            &mut ModelRegistryManager,
        )
            -> std::result::Result<(), crate::model_provider::ModelProviderError>,
    ) -> Result<bool> {
        let model_error = |error: crate::model_provider::ModelProviderError| {
            RuntimeError::InvalidRequest(error.to_string())
        };
        let mut manager = self.provider_registry()?;
        let mut active = self
            .active_model_override
            .write()
            .map_err(|_| RuntimeError::Internal("active model state unavailable".into()))?;
        let previous = manager.snapshot();
        let candidate = apply(&mut manager).and_then(|()| {
            if manager.has_active_route() {
                Ok(Some(
                    Arc::new(manager.build_framework()?) as Arc<dyn ModelProvider>
                ))
            } else {
                Ok(None)
            }
        });
        let candidate = match candidate {
            Ok(candidate) => candidate,
            Err(error) => {
                manager.restore(previous);
                return Err(model_error(error));
            }
        };
        manager.commit(previous, change).map_err(model_error)?;
        let reloaded = candidate.is_some();
        *active = candidate;
        Ok(reloaded)
    }

    pub(crate) fn current_model(&self) -> Result<Arc<dyn ModelProvider>> {
        let _registry = self.provider_registry()?;
        Ok(self
            .active_model_override
            .read()
            .map_err(|_| RuntimeError::Internal("active model state unavailable".into()))?
            .clone()
            .unwrap_or_else(|| self.model.clone()))
    }

    pub fn instance_id(&self) -> &str {
        &self.instance_id
    }

    pub(crate) fn socket_path(&self) -> &std::path::Path {
        &self.paths.socket_path
    }

    pub fn is_stopping(&self) -> bool {
        self.stopping.load(Ordering::Acquire)
    }

    pub(crate) async fn handle(&self, envelope: RequestEnvelope) -> ResponseEnvelope {
        let request_id = envelope.request_id.clone();
        if request_id.trim().is_empty() || request_id.len() > 128 {
            return ResponseEnvelope::failure(
                request_id,
                WireError {
                    code: tasselbot_protocol::ErrorCode::InvalidRequest,
                    message: "request ID must be non-empty and at most 128 bytes".into(),
                    retryable: false,
                },
            );
        }
        if envelope.protocol_version != PROTOCOL_VERSION {
            return ResponseEnvelope::failure(
                request_id,
                WireError {
                    code: tasselbot_protocol::ErrorCode::UnsupportedProtocol,
                    message: format!(
                        "protocol version {} is unsupported; this runtime supports {}",
                        envelope.protocol_version, PROTOCOL_VERSION
                    ),
                    retryable: false,
                },
            );
        }
        if !self.auth_matches(&envelope.auth_token) {
            return ResponseEnvelope::failure(
                request_id,
                WireError {
                    code: tasselbot_protocol::ErrorCode::Unauthorized,
                    message: "local IPC authentication failed".into(),
                    retryable: false,
                },
            );
        }
        if self.is_stopping()
            && !matches!(
                &envelope.request,
                Request::Health
                    | Request::ProtocolVersion
                    | Request::RuntimeStatus
                    | Request::ListObjectives { .. }
                    | Request::GetObjective { .. }
                    | Request::GetRun { .. }
                    | Request::ListRuns { .. }
                    | Request::ListEvents { .. }
                    | Request::ListProviderInventory
                    | Request::ListModelConnections
                    | Request::GetModelRoleRouting
                    | Request::Shutdown
            )
        {
            return ResponseEnvelope::failure(
                request_id,
                WireError {
                    code: tasselbot_protocol::ErrorCode::RuntimeUnavailable,
                    message: "runtime is shutting down and will not accept new work".into(),
                    retryable: true,
                },
            );
        }
        match self.dispatch_request(&envelope.request, &request_id).await {
            Ok(response) => ResponseEnvelope::success(request_id, response),
            Err(error) => ResponseEnvelope::failure(request_id, error.to_wire()),
        }
    }

    fn auth_matches(&self, actual: &str) -> bool {
        self.auth_token.as_bytes().ct_eq(actual.as_bytes()).into()
    }

    async fn dispatch_request(&self, request: &Request, request_id: &str) -> Result<Response> {
        match request {
            Request::EnableAgent { run_id, limits } => self.enable_agent(run_id, limits),
            Request::Health => Ok(Response::Health {
                runtime_version: env!("CARGO_PKG_VERSION").into(),
                protocol_version: PROTOCOL_VERSION,
                database_schema_version: self.store.schema_version()?,
                runtime_instance_id: self.instance_id.clone(),
            }),
            Request::ProtocolVersion => Ok(Response::ProtocolVersion {
                current: PROTOCOL_VERSION,
                supported: vec![PROTOCOL_VERSION],
            }),
            Request::RuntimeStatus => Ok(Response::RuntimeStatus {
                runtime_instance_id: self.instance_id.clone(),
                background_execution_enabled: self.store.background_execution_enabled()?,
                active_run_count: self.store.count_active_runs()?,
                database_schema_version: self.store.schema_version()?,
                socket_path: self.paths.socket_path.to_string_lossy().into_owned(),
            }),
            Request::CreateObjective {
                agent_id,
                request,
                success_conditions,
                background_authorized,
            } => {
                validate_objective(request, success_conditions)?;
                if agent_id.trim().is_empty() || agent_id.len() > 128 {
                    return Err(RuntimeError::InvalidRequest(
                        "agent ID must be non-empty and at most 128 bytes".into(),
                    ));
                }
                let (objective, run) = self.store.create_objective(NewObjective {
                    client_request_id: request_id.to_string(),
                    owner_id: LOCAL_OWNER_ID.into(),
                    agent_id: agent_id.clone(),
                    request: request.trim().to_string(),
                    success_conditions: success_conditions
                        .iter()
                        .map(|condition| condition.trim().to_string())
                        .collect(),
                    background_authorized: *background_authorized,
                })?;
                Ok(Response::ObjectiveCreated { objective, run })
            }
            Request::ListObjectives { limit } => Ok(Response::Objectives {
                objectives: self.store.list_objectives(*limit)?,
            }),
            Request::GetObjective { objective_id } => Ok(Response::Objective {
                objective: self.store.get_objective(objective_id)?,
            }),
            Request::GetRun { run_id } => Ok(Response::Run {
                run: self.store.get_run(run_id)?,
            }),
            Request::ListRuns {
                objective_id,
                limit,
            } => Ok(Response::Runs {
                runs: self.store.list_runs(objective_id, *limit)?,
            }),
            Request::ListEvents {
                run_id,
                after_sequence,
                limit,
            } => {
                let (events, next_sequence) =
                    self.store.list_events(run_id, *after_sequence, *limit)?;
                Ok(Response::Events {
                    events,
                    next_sequence,
                })
            }
            Request::StartRun { run_id } => Ok(Response::CommandAccepted {
                run: self.store.start_run(run_id, &self.instance_id)?,
            }),
            Request::PauseRun { run_id } => {
                let (run, dispatch_ids) = self.store.pause_run_with_interrupts(run_id)?;
                self.interrupt_dispatches(dispatch_ids).await;
                Ok(Response::CommandAccepted { run })
            }
            Request::ResumeRun { run_id } => Ok(Response::CommandAccepted {
                run: self.resume_run(run_id).await?,
            }),
            Request::CancelRun { run_id } => {
                let (run, dispatch_ids) = self.store.cancel_run_with_interrupts(run_id)?;
                self.interrupt_dispatches(dispatch_ids).await;
                Ok(Response::CommandAccepted { run })
            }
            Request::GrantCapability {
                run_id,
                capability,
                resource_scope,
                ttl_seconds,
            } => {
                if self.store.linked_marker(run_id)?.is_some() {
                    return Err(RuntimeError::PermissionRequired(
                        "Linked marker writes require explicit approval.".into(),
                    ));
                }
                let expected_target = demo_target(run_id);
                if capability != DEMO_CAPABILITY || resource_scope != &expected_target {
                    return Err(RuntimeError::PermissionRequired(
                        "the foundation only supports a run-scoped demo artifact grant".into(),
                    ));
                }
                let (grant_id, expires_at) = self.store.grant_capability(
                    run_id,
                    capability,
                    resource_scope,
                    *ttl_seconds,
                )?;
                Ok(Response::CapabilityGranted {
                    grant_id,
                    run_id: run_id.clone(),
                    capability: capability.clone(),
                    resource_scope: resource_scope.clone(),
                    expires_at,
                })
            }
            Request::RevokeCapability { grant_id } => {
                self.store.revoke_capability(grant_id)?;
                Ok(Response::CapabilityRevoked {
                    grant_id: grant_id.clone(),
                })
            }
            Request::Approve { approval_id, allow } => {
                let status = self.store.decide_approval(approval_id, *allow)?;
                Ok(Response::ApprovalDecision {
                    approval_id: approval_id.clone(),
                    status,
                })
            }
            Request::ExecuteDemoAction {
                run_id,
                step_id,
                call_id,
                message,
            } => {
                if self.store.agent_managed(run_id)? {
                    return Err(RuntimeError::Conflict("agent owns tool selection".into()));
                }
                self.execute_demo_action(run_id, step_id, call_id, message, None)
                    .await
            }
            Request::CompleteRun { run_id } => {
                self.verify_linked_marker(run_id).await?;
                Ok(Response::CommandAccepted {
                    run: self.store.complete_run(run_id)?,
                })
            }
            Request::SetBackgroundExecution { enabled } => {
                let dispatch_ids = self.store.set_background_execution(*enabled)?;
                self.interrupt_dispatches(dispatch_ids).await;
                Ok(Response::BackgroundExecution { enabled: *enabled })
            }
            Request::ListProviderInventory => {
                let providers =
                    serde_json::to_value(crate::model_framework::catalog::capability_matrix())
                        .map_err(|e| RuntimeError::InvalidRequest(e.to_string()))?;
                Ok(Response::ProviderInventory { providers })
            }
            Request::ListModelConnections => {
                let (connections, roles) = {
                    let mgr = self.provider_registry()?;
                    let conns = mgr
                        .list_connections()
                        .map_err(|e| RuntimeError::InvalidRequest(e.to_string()))?;
                    (
                        serde_json::to_value(conns)
                            .map_err(|e| RuntimeError::InvalidRequest(e.to_string()))?,
                        serde_json::to_value(mgr.role_routing())
                            .map_err(|e| RuntimeError::InvalidRequest(e.to_string()))?,
                    )
                };
                Ok(Response::ModelConnections { connections, roles })
            }
            Request::UpsertModelConnection {
                connection,
                api_key,
            } => {
                let conn: crate::model_framework::ConnectionConfig =
                    serde_json::from_value(connection.clone()).map_err(|e| {
                        RuntimeError::InvalidRequest(format!("invalid connection config: {e}"))
                    })?;
                if let Some(secret) = api_key
                    && (secret.trim().is_empty() || secret.len() > 8192)
                {
                    return Err(RuntimeError::InvalidRequest(
                        "API key must be non-empty and at most 8192 bytes".into(),
                    ));
                }
                let conn_id = conn.id.clone();
                let _credential_guard = if api_key.is_some() {
                    Some(self.lock_model_credentials(&conn_id).await?)
                } else {
                    None
                };
                let secret = api_key.as_ref().map(|key| {
                    crate::model_framework::auth::StoredCredential::ApiKey { key: key.clone() }
                });
                let change = secret.as_ref().map_or(CredentialChange::Keep, |secret| {
                    CredentialChange::Replace(&conn_id, secret)
                });
                let reloaded = self.update_model_registry(change, |manager| {
                    manager.apply_upsert_in_memory(conn)
                })?;
                Ok(Response::ModelConnectionUpdated {
                    connection_id: conn_id,
                    reloaded,
                })
            }
            Request::DisconnectModelConnection { connection_id } => {
                let _credential_guard = self.lock_model_credentials(connection_id).await?;
                self.update_model_registry(CredentialChange::Delete(connection_id), |manager| {
                    manager.apply_disconnect_in_memory(connection_id)
                })?;
                self.interrupt_connection_generations(connection_id)?;
                Ok(Response::ModelConnectionDisconnected {
                    connection_id: connection_id.clone(),
                })
            }
            Request::SetModelRoleRouting { roles } => {
                let parsed: crate::model_framework::roles::RoleRoutingConfig =
                    serde_json::from_value(roles.clone()).map_err(|e| {
                        RuntimeError::InvalidRequest(format!("invalid role routing: {e}"))
                    })?;
                self.update_model_registry(CredentialChange::Keep, |manager| {
                    manager.apply_roles_in_memory(parsed)
                })?;
                Ok(Response::ModelRoleRouting {
                    roles: roles.clone(),
                })
            }
            Request::UpdateModelCredential {
                connection_id,
                api_key,
            } => {
                if api_key.trim().is_empty() || api_key.len() > 8192 {
                    return Err(RuntimeError::InvalidRequest(
                        "Enter an API key of up to 8192 bytes.".into(),
                    ));
                }
                let _credential_guard = self.lock_model_credentials(connection_id).await?;
                let secret = crate::model_framework::auth::StoredCredential::ApiKey {
                    key: api_key.clone(),
                };
                let reloaded = self.update_model_registry(
                    CredentialChange::Replace(connection_id, &secret),
                    |manager| manager.validate_credential_update(connection_id),
                )?;
                self.interrupt_connection_generations(connection_id)?;
                Ok(Response::ModelConnectionUpdated {
                    connection_id: connection_id.clone(),
                    reloaded,
                })
            }
            Request::SetTeammateModel {
                teammate_id,
                target,
            } => {
                let teammate = self.store.teammate(teammate_id)?;
                if teammate.archived {
                    return Err(RuntimeError::Conflict("This teammate is archived.".into()));
                }
                let target = target
                    .clone()
                    .map(serde_json::from_value)
                    .transpose()
                    .map_err(|_| RuntimeError::InvalidRequest("Invalid teammate model.".into()))?;
                self.update_model_registry(CredentialChange::Keep, |manager| {
                    let mut roles = manager.role_routing().clone();
                    if let Some(target) = target {
                        manager.validate_role_target(&target)?;
                        roles.agent_overrides.insert(teammate.id, target);
                    } else {
                        roles.agent_overrides.remove(&teammate.id);
                    }
                    manager.apply_roles_in_memory(roles)
                })?;
                Ok(Response::ModelRoleRouting {
                    roles: self.roles_value()?,
                })
            }
            Request::CompareAndSetModelRoleRouting { expected, roles } => {
                let decode = |value: &serde_json::Value| {
                    serde_json::from_value::<crate::model_framework::roles::RoleRoutingConfig>(
                        value.clone(),
                    )
                    .map_err(|_| RuntimeError::InvalidRequest("Invalid model routing.".into()))
                };
                let expected = decode(expected)?;
                let mut next = decode(roles)?;
                self.update_model_registry(CredentialChange::Keep, |manager| {
                    let current = manager.role_routing();
                    let mut global = current.clone();
                    global.agent_overrides.clear();
                    let mut expected = expected;
                    expected.agent_overrides.clear();
                    if expected != global {
                        return Err(crate::model_provider::ModelProviderError::InvalidRequest(
                            "Model routing changed. Refresh settings before saving again.".into(),
                        ));
                    }
                    next.agent_overrides = current.agent_overrides.clone();
                    manager.apply_roles_in_memory(next)
                })?;
                Ok(Response::ModelRoleRouting {
                    roles: self.roles_value()?,
                })
            }
            Request::SaveModelCard {
                connection_id,
                card,
            } => {
                let card = serde_json::from_value(card.clone())
                    .map_err(|_| RuntimeError::InvalidRequest("Invalid model card.".into()))?;
                let reloaded = self.update_model_registry(CredentialChange::Keep, |manager| {
                    manager.apply_model_card(connection_id, card)
                })?;
                Ok(Response::ModelConnectionUpdated {
                    connection_id: connection_id.clone(),
                    reloaded,
                })
            }
            Request::GetRunActivity { run_id } => {
                let (approvals, artifacts) = self.store.run_activity(run_id)?;
                Ok(Response::RunActivity {
                    approvals,
                    artifacts,
                })
            }
            Request::GetModelRoleRouting => Ok(Response::ModelRoleRouting {
                roles: self.roles_value()?,
            }),
            Request::EvaluateApprovalAdvisory {
                run_id,
                tool_id,
                summary,
            } => {
                let _ = self
                    .store
                    .get_run(run_id)?
                    .ok_or_else(|| RuntimeError::NotFound(format!("run {run_id}")))?;
                let route = {
                    let mgr = self.provider_registry()?;
                    mgr.resolve_role_route(
                        crate::model_framework::roles::ModelRoleKind::Approval,
                        None,
                    )
                    .map_err(|e| RuntimeError::InvalidRequest(e.to_string()))?
                };
                let rec = if tool_id == DEMO_TOOL_ID && summary.len() <= 256 {
                    crate::model_framework::roles::ApprovalRecommendation::LowRisk
                } else {
                    crate::model_framework::roles::ApprovalRecommendation::NeedsReview
                };
                let note = if route.is_empty() {
                    format!("Advisory only (no approval model configured): {summary}")
                } else {
                    format!(
                        "Advisory only (configured model {}:{}; this check uses local rules): {summary}",
                        route[0].connection, route[0].model
                    )
                };
                let assessment =
                    crate::model_framework::roles::ApprovalAssessment::advisory(rec, note);
                Ok(Response::ApprovalAdvisory {
                    assessment: serde_json::to_value(assessment)
                        .map_err(|e| RuntimeError::InvalidRequest(e.to_string()))?,
                })
            }
            Request::ListTeammates { .. }
            | Request::SaveTeammate { .. }
            | Request::ArchiveTeammate { .. }
            | Request::ListConversations { .. }
            | Request::GetConversation { .. }
            | Request::CreateConversation { .. }
            | Request::RenameConversation { .. }
            | Request::ArchiveConversation { .. }
            | Request::ReadConversation { .. }
            | Request::ListMessages { .. }
            | Request::SendMessage { .. }
            | Request::RepeatMessage { .. }
            | Request::StopMessage { .. }
            | Request::WatchMessage { .. }
            | Request::CreateConversationObjective { .. }
            | Request::ListConversationObjectiveLinks { .. }
            | Request::DiscoverModels { .. } => {
                self.conversation_request(request, request_id).await
            }
            Request::Shutdown => {
                self.graceful_shutdown().await?;
                Ok(Response::ShutdownAccepted)
            }
        }
    }

    async fn execute_demo_action(
        &self,
        run_id: &str,
        step_id: &str,
        call_id: &str,
        message: &str,
        expected_fence: Option<u64>,
    ) -> Result<Response> {
        if step_id.trim().is_empty()
            || step_id.len() > 128
            || call_id.trim().is_empty()
            || call_id.len() > 128
        {
            return Err(RuntimeError::InvalidRequest(
                "step and call IDs must be non-empty and at most 128 bytes".into(),
            ));
        }
        if let Some(marker) = self.store.linked_marker(run_id)?
            && (marker != message
                || step_id != conversations::MARKER_CALL
                || call_id != conversations::MARKER_CALL)
        {
            return Err(RuntimeError::PermissionRequired(
                "The requested write must match the linked objective’s exact marker.".into(),
            ));
        }
        let target_resource = demo_target(run_id);
        let (args_json, args_digest) = canonical_demo_args(message, &target_resource)?;

        let existing = self.store.get_dispatch_by_key(run_id, step_id, call_id)?;
        if let Some(existing) = existing {
            if existing.record.args_digest != args_digest {
                return Err(RuntimeError::Conflict(
                    "call ID was already used with different arguments; create a new call ID"
                        .into(),
                ));
            }
            match existing.record.status {
                DispatchStatus::Completed | DispatchStatus::Failed | DispatchStatus::NotStarted => {
                    let result = self
                        .store
                        .get_dispatch_result(&existing.record.dispatch_id)?;
                    return Ok(Response::Dispatch {
                        intent: existing.record,
                        result,
                    });
                }
                DispatchStatus::Dispatching | DispatchStatus::Unknown => {
                    let result = self.reconcile_dispatch(&existing.record).await?;
                    let refreshed = self
                        .store
                        .get_dispatch_by_key(run_id, step_id, call_id)?
                        .ok_or_else(|| {
                            RuntimeError::Internal("reconciled dispatch disappeared".into())
                        })?;
                    return Ok(Response::Dispatch {
                        intent: refreshed.record,
                        result: Some(result),
                    });
                }
                DispatchStatus::Authorized => {
                    // Continue below. An unclaimed intent is revalidated and claimed once.
                }
            }
        }

        let mut run = self
            .store
            .get_run(run_id)?
            .ok_or_else(|| RuntimeError::NotFound(format!("run {run_id}")))?;
        if expected_fence
            .is_some_and(|fence| fence != run.fencing_token || run.status != RunStatus::Running)
        {
            return Err(RuntimeError::Conflict("stale agent worker".into()));
        }
        let preview = demo_preview(message);
        let decision = self
            .policy
            .evaluate_demo_action(ActionAuthorizationRequest {
                scope: AuthorizationScope {
                    run_id,
                    step_id,
                    call_id,
                    tool_id: DEMO_TOOL_ID,
                    capability: DEMO_CAPABILITY,
                    target_resource: &target_resource,
                    args_digest: &args_digest,
                },
                args_json: &args_json,
                preview: &preview,
            })?;
        let authorization_id = match decision {
            PolicyDecision::Ask {
                approval_id,
                expires_at,
            } => {
                return Ok(Response::ApprovalRequired {
                    approval_id,
                    run_id: run_id.into(),
                    tool_id: DEMO_TOOL_ID.into(),
                    target_resource,
                    args_digest,
                    expires_at,
                    preview: demo_preview(message),
                });
            }
            PolicyDecision::Allow(authorization_id) => authorization_id,
        };

        if run.status == RunStatus::WaitingForApproval {
            run = self
                .store
                .activate_approved_run(run_id, &self.instance_id)?;
        }
        if run.status != RunStatus::Running
            || run.worker_id.as_deref() != Some(self.instance_id.as_str())
        {
            return Err(RuntimeError::InvalidTransition(format!(
                "demo action requires an explicitly started/resumed run, current state is {}",
                run.status.as_str()
            )));
        }

        let stored =
            if let Some(existing) = self.store.get_dispatch_by_key(run_id, step_id, call_id)? {
                if existing.record.status != DispatchStatus::Authorized {
                    return Err(RuntimeError::Conflict(format!(
                        "dispatch is already {}",
                        existing.record.status.as_str()
                    )));
                }
                let permit = self.policy.make_permit(PermitDraft {
                    dispatch_id: existing.record.dispatch_id.clone(),
                    run_id: run_id.into(),
                    step_id: step_id.into(),
                    call_id: call_id.into(),
                    tool_id: DEMO_TOOL_ID.into(),
                    capability: DEMO_CAPABILITY.into(),
                    target_resource: target_resource.clone(),
                    args_digest: args_digest.clone(),
                    authorization_id: authorization_id.clone(),
                    fencing_token: run.fencing_token,
                    idempotency_key: existing.record.idempotency_key.clone(),
                })?;
                self.store.replace_authorized_permit(PermitReplacement {
                    dispatch_id: &existing.record.dispatch_id,
                    authorization_id: &authorization_id,
                    permit_id: &permit.claims.permit_id,
                    permit_signature: &permit.signature,
                    permit_expires_at: &permit.claims.expires_at,
                    runtime_instance_id: &self.instance_id,
                    fencing_token: run.fencing_token,
                })?
            } else {
                let dispatch_id = Uuid::new_v4().to_string();
                let idempotency_key = dispatch_id.clone();
                let permit = self.policy.make_permit(PermitDraft {
                    dispatch_id: dispatch_id.clone(),
                    run_id: run_id.into(),
                    step_id: step_id.into(),
                    call_id: call_id.into(),
                    tool_id: DEMO_TOOL_ID.into(),
                    capability: DEMO_CAPABILITY.into(),
                    target_resource: target_resource.clone(),
                    args_digest: args_digest.clone(),
                    authorization_id: authorization_id.clone(),
                    fencing_token: run.fencing_token,
                    idempotency_key: dispatch_id.clone(),
                })?;
                self.store.create_dispatch_intent(
                    NewDispatchIntent {
                        dispatch_id,
                        run_id: run_id.into(),
                        step_id: step_id.into(),
                        call_id: call_id.into(),
                        tool_id: DEMO_TOOL_ID.into(),
                        capability: DEMO_CAPABILITY.into(),
                        args_json: args_json.clone(),
                        args_digest: args_digest.clone(),
                        target_resource: target_resource.clone(),
                        authorization_id,
                        permit_id: permit.claims.permit_id,
                        permit_signature: permit.signature,
                        permit_expires_at: permit.claims.expires_at,
                        fencing_token: run.fencing_token,
                        idempotency_key,
                    },
                    &self.instance_id,
                )?
            };
        let claimed = self.store.claim_dispatch(
            &stored.record.dispatch_id,
            &self.instance_id,
            run.fencing_token,
        )?;
        let current_run = self.store.get_run(run_id)?;
        if self.is_stopping()
            || current_run.as_ref().is_none_or(|run| {
                run.status != RunStatus::Running
                    || run.worker_id.as_deref() != Some(self.instance_id.as_str())
                    || run.fencing_token != claimed.record.fencing_token
            })
        {
            let result = self.store.persist_dispatch_result(
                &claimed.record.dispatch_id,
                DispatchStatus::NotStarted,
                "not_started",
                json!({"reason": "run was paused, cancelled, or stopping before provider start"}),
            )?;
            let refreshed = self
                .store
                .get_dispatch_by_key(run_id, step_id, call_id)?
                .ok_or_else(|| RuntimeError::Internal("interrupted dispatch disappeared".into()))?;
            return Ok(Response::Dispatch {
                intent: refreshed.record,
                result: Some(result),
            });
        }
        let permit = permit_from_stored(&claimed);
        let execution = self.provider.execute(AuthorizedExecution {
            intent: claimed.record.clone(),
            permit,
            message: message.to_string(),
            args_json,
        });
        let result = match execution.await {
            Ok(result) => self.store.persist_dispatch_result(
                &claimed.record.dispatch_id,
                result.outcome,
                &result.effect_state,
                result.output,
            )?,
            Err(error) => self.store.persist_dispatch_result(
                &claimed.record.dispatch_id,
                DispatchStatus::Unknown,
                "unknown",
                json!({"reason": error.to_string()}),
            )?,
        };
        let refreshed = self
            .store
            .get_dispatch_by_key(run_id, step_id, call_id)?
            .ok_or_else(|| RuntimeError::Internal("completed dispatch disappeared".into()))?;
        Ok(Response::Dispatch {
            intent: refreshed.record,
            result: Some(result),
        })
    }

    async fn reconcile_dispatch(
        &self,
        intent: &DispatchIntentRecord,
    ) -> Result<DispatchResultRecord> {
        let reconciliation =
            tokio::time::timeout(Duration::from_secs(2), self.provider.reconcile(intent))
                .await
                .unwrap_or_else(|_| {
                    Reconciliation::Unknown(json!({"reason": "provider reconciliation timed out"}))
                });
        let (outcome, effect_state, output) = match reconciliation {
            Reconciliation::Confirmed(output) => (DispatchStatus::Completed, "confirmed", output),
            Reconciliation::NotStarted(output) => {
                (DispatchStatus::NotStarted, "not_started", output)
            }
            Reconciliation::Unknown(output) => (DispatchStatus::Unknown, "unknown", output),
        };
        self.store
            .persist_dispatch_result(&intent.dispatch_id, outcome, effect_state, output)
    }

    async fn resume_run(&self, run_id: &str) -> Result<tasselbot_protocol::RunRecord> {
        for intent in self.store.list_reconcilable()? {
            if intent.record.run_id == run_id {
                self.reconcile_dispatch(&intent.record).await?;
            }
        }
        self.store.resume_run(run_id, &self.instance_id)
    }

    async fn interrupt_dispatches(&self, dispatch_ids: Vec<String>) {
        let mut tasks = tokio::task::JoinSet::new();
        for dispatch_id in dispatch_ids {
            let provider = self.provider.clone();
            tasks.spawn(async move {
                let _ = provider.interrupt(&dispatch_id).await;
            });
        }
        let drain = async { while tasks.join_next().await.is_some() {} };
        if tokio::time::timeout(Duration::from_millis(500), drain)
            .await
            .is_err()
        {
            tasks.abort_all();
            while tasks.join_next().await.is_some() {}
        }
    }

    async fn recover_after_restart(&self) -> Result<()> {
        self.store.interrupt_generations()?;
        for intent in self.store.list_reconcilable()? {
            self.reconcile_dispatch(&intent.record).await?;
        }
        let background_enabled = self.store.background_execution_enabled()?;
        self.store
            .recover_after_restart(&self.instance_id, background_enabled)
    }

    pub async fn graceful_shutdown(&self) -> Result<()> {
        if self.stopping.swap(true, Ordering::AcqRel) {
            return Ok(());
        }
        if let Err(error) = self.interrupt_chat() {
            self.stopping.store(false, Ordering::Release);
            return Err(error);
        }
        let dispatch_ids = match self.store.shutdown() {
            Ok(dispatch_ids) => dispatch_ids,
            Err(error) => {
                self.stopping.store(false, Ordering::Release);
                return Err(error);
            }
        };
        self.interrupt_dispatches(dispatch_ids).await;
        Ok(())
    }

    pub fn uptime_seconds(&self) -> u64 {
        self.started_at.elapsed().as_secs()
    }
}

fn permit_from_stored(stored: &crate::store::StoredDispatch) -> SignedPermit {
    SignedPermit {
        claims: PermitClaims {
            permit_id: stored.permit_id.clone(),
            dispatch_id: stored.record.dispatch_id.clone(),
            run_id: stored.record.run_id.clone(),
            step_id: stored.record.step_id.clone(),
            call_id: stored.record.call_id.clone(),
            tool_id: stored.record.tool_id.clone(),
            capability: stored.record.capability.clone(),
            target_resource: stored.record.target_resource.clone(),
            args_digest: stored.record.args_digest.clone(),
            authorization_id: stored.record.grant_id.clone(),
            fencing_token: stored.record.fencing_token,
            idempotency_key: stored.record.idempotency_key.clone(),
            expires_at: stored.permit_expires_at.clone(),
        },
        signature: stored.permit_signature.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::{InterruptResult, ProviderCapabilities, ProviderFuture, ProviderResult};
    use std::sync::atomic::AtomicUsize;
    use tasselbot_protocol::{DispatchStatus, Request};
    use tokio::sync::Notify;

    async fn call(runtime: &Runtime, request: Request) -> Response {
        let response = runtime
            .handle(RequestEnvelope {
                protocol_version: PROTOCOL_VERSION,
                request_id: Uuid::new_v4().to_string(),
                auth_token: runtime.auth_token.clone(),
                request,
            })
            .await;
        response.response.expect("request should succeed")
    }

    #[tokio::test]
    async fn opening_runtime_does_not_recover_until_listener_activation() {
        let directory = tempfile::tempdir().unwrap();
        let data_dir = directory.path().join("data");
        crate::paths::ensure_private_dir(&data_dir).unwrap();
        let database = data_dir.join("state.sqlite3");
        let store = Store::open(&database).unwrap();
        let (_, run) = store
            .create_objective(NewObjective {
                client_request_id: "pre-listener-recovery".into(),
                owner_id: LOCAL_OWNER_ID.into(),
                agent_id: "agent-default".into(),
                request: "Recover only after listener setup".into(),
                success_conditions: vec!["The lease is fenced".into()],
                background_authorized: false,
            })
            .unwrap();
        let previous_worker = "previous-runtime";
        store.start_run(&run.id, previous_worker).unwrap();
        drop(store);

        let paths = RuntimePaths::resolve(
            Some(data_dir.clone()),
            Some(directory.path().join("run/runtime.sock")),
        )
        .unwrap();
        let runtime = Runtime::open(paths).unwrap();
        let before = runtime.store.get_run(&run.id).unwrap().unwrap();
        assert_eq!(before.status, RunStatus::Running);
        assert_eq!(before.worker_id.as_deref(), Some(previous_worker));
        let lease_count: i64 = rusqlite::Connection::open(&database)
            .unwrap()
            .query_row(
                "SELECT COUNT(*) FROM worker_leases WHERE run_id = ?1",
                [&run.id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(lease_count, 1);

        runtime.activate().await.unwrap();
        let after = runtime.store.get_run(&run.id).unwrap().unwrap();
        assert_eq!(after.status, RunStatus::Paused);
        assert!(after.worker_id.is_none());
        let lease_count: i64 = rusqlite::Connection::open(&database)
            .unwrap()
            .query_row(
                "SELECT COUNT(*) FROM worker_leases WHERE run_id = ?1",
                [&run.id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(lease_count, 0);
    }

    #[tokio::test]
    async fn competing_runtime_cannot_modify_active_durable_state() {
        let directory = tempfile::tempdir().unwrap();
        let data_dir = directory.path().join("data");
        let paths = RuntimePaths::resolve(
            Some(data_dir.clone()),
            Some(directory.path().join("active/runtime.sock")),
        )
        .unwrap();
        let runtime = Runtime::open(paths).unwrap();
        runtime.activate().await.unwrap();
        let (objective, run) = match call(
            &runtime,
            Request::CreateObjective {
                agent_id: "agent-default".into(),
                request: "Protect the active runtime state".into(),
                success_conditions: vec!["The dispatch remains stable".into()],
                background_authorized: false,
            },
        )
        .await
        {
            Response::ObjectiveCreated { objective, run } => (objective, run),
            other => panic!("unexpected response: {other:?}"),
        };
        call(
            &runtime,
            Request::StartRun {
                run_id: run.id.clone(),
            },
        )
        .await;
        call(
            &runtime,
            Request::GrantCapability {
                run_id: run.id.clone(),
                capability: DEMO_CAPABILITY.into(),
                resource_scope: demo_target(&run.id),
                ttl_seconds: 600,
            },
        )
        .await;
        let action = Request::ExecuteDemoAction {
            run_id: run.id.clone(),
            step_id: "ownership-step".into(),
            call_id: "ownership-call".into(),
            message: "one controlled effect".into(),
        };
        assert!(
            matches!(call(&runtime, action).await, Response::Dispatch { intent, .. } if intent.status == DispatchStatus::Completed)
        );

        let database = data_dir.join("state.sqlite3");
        let snapshot = durable_snapshot(&database);
        let competing_paths = RuntimePaths::resolve(
            Some(data_dir.clone()),
            Some(directory.path().join("competitor/runtime.sock")),
        )
        .unwrap();
        assert!(matches!(
            Runtime::open(competing_paths),
            Err(RuntimeError::Conflict(_))
        ));
        assert_eq!(durable_snapshot(&database), snapshot);
        assert_eq!(
            runtime
                .store
                .get_objective(&objective.id)
                .unwrap()
                .unwrap()
                .request,
            "Protect the active runtime state"
        );
    }

    fn durable_snapshot(database: &std::path::Path) -> Vec<String> {
        let connection = rusqlite::Connection::open_with_flags(
            database,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )
        .unwrap();
        let mut snapshot = Vec::new();
        for query in [
            "SELECT id || ':' || status FROM objectives ORDER BY id",
            "SELECT id || ':' || status || ':' || COALESCE(worker_id,'') || ':' || fencing_token FROM runs ORDER BY id",
            "SELECT run_id || ':' || owner_id || ':' || fencing_token FROM worker_leases ORDER BY run_id",
            "SELECT dispatch_id || ':' || status || ':' || COALESCE(permit_consumed_at,'') FROM dispatch_intents ORDER BY dispatch_id",
            "SELECT dispatch_id || ':' || outcome || ':' || effect_state || ':' || output_json FROM dispatch_results ORDER BY dispatch_id",
        ] {
            let mut statement = connection.prepare(query).unwrap();
            snapshot.extend(
                statement
                    .query_map([], |row| row.get::<_, String>(0))
                    .unwrap()
                    .collect::<std::result::Result<Vec<_>, _>>()
                    .unwrap(),
            );
        }
        snapshot
    }

    #[tokio::test]
    async fn agent_interrupts_pending_permitted_tool_on_pause_and_cancel() {
        for cancel in [false, true] {
            let directory = tempfile::tempdir().unwrap();
            let paths = RuntimePaths::resolve(
                Some(directory.path().join("data")),
                Some(directory.path().join("run/s")),
            )
            .unwrap();
            let mut runtime = Runtime::open(paths).unwrap();
            let started = Arc::new(Notify::new());
            let provider = Arc::new(InterruptibleProvider {
                started: started.clone(),
                released: Arc::new(Notify::new()),
                calls: AtomicUsize::new(0),
            });
            runtime.provider = provider.clone();
            runtime.activate().await.unwrap();
            let Response::ObjectiveCreated { run, .. } = call(
                &runtime,
                Request::CreateObjective {
                    agent_id: "fixture".into(),
                    request: "Write a marker".into(),
                    success_conditions: vec!["marker:one".into()],
                    background_authorized: false,
                },
            )
            .await
            else {
                panic!("objective missing")
            };
            let id = run.id;
            runtime.store.start_run(&id, runtime.instance_id()).unwrap();
            runtime
                .store
                .grant_capability(&id, DEMO_CAPABILITY, &demo_target(&id), 300)
                .unwrap();
            call(
                &runtime,
                Request::EnableAgent {
                    run_id: id.clone(),
                    limits: Default::default(),
                },
            )
            .await;
            let runtime = Arc::new(runtime);
            let worker = runtime.clone();
            let key = id.clone();
            let task = tokio::spawn(async move { worker.drive_agent(&key).await });
            tokio::time::timeout(Duration::from_secs(2), started.notified())
                .await
                .unwrap();
            let action = if cancel {
                Request::CancelRun { run_id: id.clone() }
            } else {
                Request::PauseRun { run_id: id.clone() }
            };
            call(&runtime, action).await;
            tokio::time::timeout(Duration::from_secs(1), task)
                .await
                .unwrap()
                .unwrap()
                .unwrap();
            assert_eq!(provider.calls.load(Ordering::SeqCst), 1);
            assert!(runtime.ready_agents().unwrap().is_empty());
            assert_eq!(
                runtime.store.get_run(&id).unwrap().unwrap().status,
                if cancel {
                    RunStatus::Cancelled
                } else {
                    RunStatus::Paused
                }
            );
        }
    }

    struct InterruptibleProvider {
        started: Arc<Notify>,
        released: Arc<Notify>,
        calls: AtomicUsize,
    }

    impl ExecutionProvider for InterruptibleProvider {
        fn capabilities(&self) -> ProviderCapabilities {
            ProviderCapabilities {
                protocol_version: 1,
                provider_id: "test.interruptible".into(),
                persistent: false,
                host_mount_access: false,
                network_access: false,
                user_visible: true,
                isolation_facts: vec!["deterministic unit-test adapter".into()],
            }
        }

        fn execute<'a>(
            &'a self,
            request: AuthorizedExecution,
        ) -> ProviderFuture<'a, Result<ProviderResult>> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            Box::pin(async move {
                assert_eq!(
                    request.permit.claims.dispatch_id,
                    request.intent.dispatch_id
                );
                assert_eq!(
                    request.permit.claims.args_digest,
                    request.intent.args_digest
                );
                self.started.notify_one();
                self.released.notified().await;
                Ok(ProviderResult {
                    outcome: DispatchStatus::NotStarted,
                    effect_state: "not_started".into(),
                    output: json!({"interrupted": true}),
                })
            })
        }

        fn interrupt<'a>(&'a self, _dispatch_id: &'a str) -> ProviderFuture<'a, InterruptResult> {
            Box::pin(async move {
                self.released.notify_one();
                InterruptResult::Quiescent
            })
        }

        fn reconcile<'a>(
            &'a self,
            _intent: &'a DispatchIntentRecord,
        ) -> ProviderFuture<'a, Reconciliation> {
            Box::pin(async {
                Reconciliation::Unknown(json!({"reason": "test outcome unavailable"}))
            })
        }
    }

    async fn setup_interruptible_run(
        directory: &tempfile::TempDir,
        runtime: &Runtime,
        background_authorized: bool,
    ) -> String {
        runtime.activate().await.unwrap();
        let run_id = match call(
            runtime,
            Request::CreateObjective {
                agent_id: "agent-default".into(),
                request: "Interrupt a controlled test action".into(),
                success_conditions: vec!["Interruption is persisted".into()],
                background_authorized,
            },
        )
        .await
        {
            Response::ObjectiveCreated { run, .. } => run.id,
            other => panic!("unexpected response: {other:?}"),
        };
        if background_authorized {
            call(runtime, Request::SetBackgroundExecution { enabled: true }).await;
        }
        call(
            runtime,
            Request::StartRun {
                run_id: run_id.clone(),
            },
        )
        .await;
        call(
            runtime,
            Request::GrantCapability {
                run_id: run_id.clone(),
                capability: DEMO_CAPABILITY.into(),
                resource_scope: demo_target(&run_id),
                ttl_seconds: 600,
            },
        )
        .await;
        let _ = directory;
        run_id
    }

    #[tokio::test]
    async fn pause_and_cancel_interrupt_in_flight_async_provider_work() {
        let directory = tempfile::tempdir().unwrap();
        let paths = RuntimePaths::resolve(
            Some(directory.path().join("data")),
            Some(directory.path().join("run/runtime.sock")),
        )
        .unwrap();
        let started = Arc::new(Notify::new());
        let released = Arc::new(Notify::new());
        let mut runtime = Runtime::open(paths).unwrap();
        runtime.provider = Arc::new(InterruptibleProvider {
            started: started.clone(),
            released,
            calls: AtomicUsize::new(0),
        });
        let run_id = setup_interruptible_run(&directory, &runtime, false).await;
        let action = Request::ExecuteDemoAction {
            run_id: run_id.clone(),
            step_id: "interrupt-step".into(),
            call_id: "interrupt-pause".into(),
            message: "interruptible marker".into(),
        };
        let action_runtime = Arc::new(runtime);
        let action_runtime_for_task = action_runtime.clone();
        let task = tokio::spawn(async move { call(&action_runtime_for_task, action).await });
        started.notified().await;
        let pause = tokio::time::timeout(
            Duration::from_secs(1),
            call(
                &action_runtime,
                Request::PauseRun {
                    run_id: run_id.clone(),
                },
            ),
        )
        .await
        .expect("pause must not wait behind provider execution");
        assert!(
            matches!(pause, Response::CommandAccepted { run } if run.status == RunStatus::Paused)
        );
        let _ = task.await.unwrap();
        let stored = action_runtime
            .store
            .get_dispatch_by_key(&run_id, "interrupt-step", "interrupt-pause")
            .unwrap()
            .unwrap();
        assert_eq!(stored.record.status, DispatchStatus::NotStarted);

        let background_run = setup_interruptible_run(&directory, &action_runtime, true).await;
        let action_runtime_for_task = action_runtime.clone();
        let background_for_task = background_run.clone();
        let task = tokio::spawn(async move {
            call(
                &action_runtime_for_task,
                Request::ExecuteDemoAction {
                    run_id: background_for_task,
                    step_id: "interrupt-step".into(),
                    call_id: "interrupt-background".into(),
                    message: "interruptible background marker".into(),
                },
            )
            .await
        });
        started.notified().await;
        assert!(matches!(
            call(
                &action_runtime,
                Request::SetBackgroundExecution { enabled: false }
            )
            .await,
            Response::BackgroundExecution { enabled: false }
        ));
        let _ = task.await.unwrap();
        let background_state = action_runtime
            .store
            .get_run(&background_run)
            .unwrap()
            .unwrap();
        assert_eq!(background_state.status, RunStatus::Paused);
        let background_dispatch = action_runtime
            .store
            .get_dispatch_by_key(&background_run, "interrupt-step", "interrupt-background")
            .unwrap()
            .unwrap();
        assert_eq!(
            background_dispatch.record.status,
            DispatchStatus::NotStarted
        );

        let second_run = match call(
            &action_runtime,
            Request::CreateObjective {
                agent_id: "agent-default".into(),
                request: "Cancel a controlled test action".into(),
                success_conditions: vec!["Cancellation is persisted".into()],
                background_authorized: false,
            },
        )
        .await
        {
            Response::ObjectiveCreated { run, .. } => run.id,
            other => panic!("unexpected response: {other:?}"),
        };
        call(
            &action_runtime,
            Request::StartRun {
                run_id: second_run.clone(),
            },
        )
        .await;
        call(
            &action_runtime,
            Request::GrantCapability {
                run_id: second_run.clone(),
                capability: DEMO_CAPABILITY.into(),
                resource_scope: demo_target(&second_run),
                ttl_seconds: 600,
            },
        )
        .await;
        let action = Request::ExecuteDemoAction {
            run_id: second_run.clone(),
            step_id: "interrupt-step".into(),
            call_id: "interrupt-cancel".into(),
            message: "interruptible marker two".into(),
        };
        let action_runtime_for_task = action_runtime.clone();
        let task = tokio::spawn(async move { call(&action_runtime_for_task, action).await });
        started.notified().await;
        let cancelled = tokio::time::timeout(
            Duration::from_secs(1),
            call(
                &action_runtime,
                Request::CancelRun {
                    run_id: second_run.clone(),
                },
            ),
        )
        .await
        .expect("cancel must not wait behind provider execution");
        assert!(
            matches!(cancelled, Response::CommandAccepted { run } if run.status == RunStatus::Cancelled)
        );
        let _ = task.await.unwrap();
        let stored = action_runtime
            .store
            .get_dispatch_by_key(&second_run, "interrupt-step", "interrupt-cancel")
            .unwrap()
            .unwrap();
        assert_eq!(stored.record.status, DispatchStatus::NotStarted);
    }
}
