use crate::domain::{
    DEMO_CAPABILITY, DEMO_TOOL_ID, LOCAL_OWNER_ID, demo_target, validate_objective,
};
use crate::error::{Result, RuntimeError};
use crate::paths::{RuntimePaths, load_or_create_secret};
use crate::policy::{
    ActionAuthorizationRequest, PermitClaims, PermitDraft, PermitSigner, PolicyBroker,
    PolicyDecision, SignedPermit, canonical_demo_args, demo_preview,
};
use crate::provider::{
    AuthorizedExecution, DemoArtifactProvider, ExecutionProvider, Reconciliation,
};
use crate::store::{AuthorizationScope, NewDispatchIntent, NewObjective, PermitReplacement, Store};
use serde_json::json;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;
use subtle::ConstantTimeEq;
use tasselbot_protocol::{
    DispatchIntentRecord, DispatchResultRecord, DispatchStatus, PROTOCOL_VERSION, Request,
    RequestEnvelope, Response, ResponseEnvelope, RunStatus, WireError,
};
use uuid::Uuid;

pub struct Runtime {
    store: Arc<Store>,
    paths: RuntimePaths,
    instance_id: String,
    auth_token: String,
    policy: PolicyBroker,
    provider: Arc<dyn ExecutionProvider>,
    started_at: Instant,
    stopping: AtomicBool,
    operation_lock: tokio::sync::Mutex<()>,
}

impl Runtime {
    pub fn open(paths: RuntimePaths) -> Result<Self> {
        paths.prepare()?;
        let auth = load_or_create_secret(&paths.auth_token_path, 32)?;
        let permit_key = load_or_create_secret(&paths.permit_key_path, 32)?;
        let store = Arc::new(Store::open(&paths.database_path)?);
        let signer = PermitSigner::new(permit_key)?;
        let provider = Arc::new(DemoArtifactProvider::new(
            paths.artifacts_dir.clone(),
            signer.clone(),
        ));
        let runtime = Self {
            store: store.clone(),
            paths,
            instance_id: Uuid::new_v4().to_string(),
            auth_token: hex::encode(auth),
            policy: PolicyBroker::new(store.clone(), signer),
            provider,
            started_at: Instant::now(),
            stopping: AtomicBool::new(false),
            operation_lock: tokio::sync::Mutex::new(()),
        };
        runtime.recover_after_restart()?;
        Ok(runtime)
    }

    pub fn instance_id(&self) -> &str {
        &self.instance_id
    }

    pub fn auth_token(&self) -> &str {
        &self.auth_token
    }

    pub fn paths(&self) -> &RuntimePaths {
        &self.paths
    }

    pub fn is_stopping(&self) -> bool {
        self.stopping.load(Ordering::Acquire)
    }

    pub async fn handle(&self, envelope: RequestEnvelope) -> ResponseEnvelope {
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
        let _guard = self.operation_lock.lock().await;
        match self.dispatch_request(&envelope.request, &request_id) {
            Ok(response) => ResponseEnvelope::success(request_id, response),
            Err(error) => ResponseEnvelope::failure(request_id, error.to_wire()),
        }
    }

    fn auth_matches(&self, actual: &str) -> bool {
        self.auth_token.as_bytes().ct_eq(actual.as_bytes()).into()
    }

    fn dispatch_request(&self, request: &Request, request_id: &str) -> Result<Response> {
        match request {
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
                for intent in self.store.list_dispatching()? {
                    if intent.record.run_id == *run_id {
                        let _ = self.provider.interrupt(&intent.record.dispatch_id);
                    }
                }
                Ok(Response::CommandAccepted {
                    run: self.store.pause_run(run_id)?,
                })
            }
            Request::ResumeRun { run_id } => Ok(Response::CommandAccepted {
                run: self.store.resume_run(run_id, &self.instance_id)?,
            }),
            Request::CancelRun { run_id } => {
                for intent in self.store.list_dispatching()? {
                    if intent.record.run_id == *run_id {
                        let _ = self.provider.interrupt(&intent.record.dispatch_id);
                    }
                }
                Ok(Response::CommandAccepted {
                    run: self.store.cancel_run(run_id)?,
                })
            }
            Request::GrantCapability {
                run_id,
                capability,
                resource_scope,
                ttl_seconds,
            } => {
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
            } => self.execute_demo_action(run_id, step_id, call_id, message),
            Request::CompleteRun { run_id } => Ok(Response::CommandAccepted {
                run: self.store.complete_run(run_id)?,
            }),
            Request::SetBackgroundExecution { enabled } => {
                self.store.set_background_execution(*enabled)?;
                Ok(Response::BackgroundExecution { enabled: *enabled })
            }
            Request::Shutdown => {
                self.store.shutdown()?;
                self.stopping.store(true, Ordering::Release);
                Ok(Response::ShutdownAccepted)
            }
        }
    }

    fn execute_demo_action(
        &self,
        run_id: &str,
        step_id: &str,
        call_id: &str,
        message: &str,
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
                DispatchStatus::Completed
                | DispatchStatus::Failed
                | DispatchStatus::NotStarted
                | DispatchStatus::Unknown => {
                    let result = self
                        .store
                        .get_dispatch_result(&existing.record.dispatch_id)?;
                    return Ok(Response::Dispatch {
                        intent: existing.record,
                        result,
                    });
                }
                DispatchStatus::Dispatching => {
                    let result = self.reconcile_dispatch(&existing.record)?;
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
        let permit = permit_from_stored(&claimed);
        let result = match self.provider.execute(AuthorizedExecution {
            intent: claimed.record.clone(),
            permit,
            message: message.to_string(),
            args_json,
        }) {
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

    fn reconcile_dispatch(&self, intent: &DispatchIntentRecord) -> Result<DispatchResultRecord> {
        let (outcome, effect_state, output) = match self.provider.reconcile(intent) {
            Reconciliation::Confirmed(output) => (DispatchStatus::Completed, "confirmed", output),
            Reconciliation::NotStarted(output) => {
                (DispatchStatus::NotStarted, "not_started", output)
            }
            Reconciliation::Unknown(output) => (DispatchStatus::Unknown, "unknown", output),
        };
        self.store
            .persist_dispatch_result(&intent.dispatch_id, outcome, effect_state, output)
    }

    fn recover_after_restart(&self) -> Result<()> {
        for intent in self.store.list_dispatching()? {
            self.reconcile_dispatch(&intent.record)?;
        }
        let background_enabled = self.store.background_execution_enabled()?;
        self.store
            .recover_after_restart(&self.instance_id, background_enabled)
    }

    pub fn graceful_shutdown(&self) -> Result<()> {
        self.store.shutdown()?;
        self.stopping.store(true, Ordering::Release);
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
