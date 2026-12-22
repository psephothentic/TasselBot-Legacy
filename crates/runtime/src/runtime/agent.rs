//! Supervised decisions for a leased runtime run. Only Runtime may dispatch.
use super::*;
use crate::model_provider::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tasselbot_protocol::{AgentLimits, ObjectiveRecord, RunRecord};
use tokio::sync::{mpsc, watch};

mod context;
mod scripted;
pub use scripted::ScriptedModel;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Approach {
    Direct,
    Ordered,
    Independent,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Step {
    criterion: usize,
    requires: Vec<usize>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum Decision {
    Interpret { approach: Approach },
    Plan { steps: Vec<Step> },
    Call { call: ToolCall },
    Verify { satisfied: bool },
    Replan,
    Blocked,
}

enum ModelFailure {
    Retry(&'static str),
    Stop(&'static str),
}

#[derive(Serialize, Deserialize)]
struct Pending {
    id: String,
    call: ToolCall,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct ToolResult {
    criterion: usize,
    dispatch: String,
    call: String,
    step: String,
    outcome: DispatchStatus,
    matches: bool,
    content_sha256: Option<String>,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct State {
    pub limits: AgentLimits,
    deadline: u64,
    markers: Vec<String>,
    approach: Option<Approach>,
    provider: String,
    phase: ModelPurpose,
    plan: Vec<Step>,
    verified: Vec<usize>,
    pending: Option<Pending>,
    pub results: Vec<ToolResult>,
    models: u32,
    calls: u32,
    retries: u32,
    replans: u32,
    tokens: u64,
    pub summary: Option<String>,
}

/// One task per leased run. Interrupted tasks release their slots on the
/// next poll. Recovery uses the durable call key and consumed budgets.
#[derive(Default)]
pub(crate) struct Supervisor {
    tasks: tokio::task::JoinSet<()>,
    active: std::collections::HashMap<tokio::task::Id, String>,
}

impl Supervisor {
    pub(crate) fn poll(&mut self, runtime: &Arc<Runtime>) -> Result<()> {
        const MAX_ACTIVE: usize = 8;
        while let Some(joined) = self.tasks.try_join_next_with_id() {
            let task = match joined {
                Ok((id, ())) => id,
                Err(error) => {
                    tracing::warn!(task = %error.id(), "agent task interrupted");
                    error.id()
                }
            };
            self.active.remove(&task);
        }
        for id in runtime.ready_agents()? {
            if self.active.len() >= MAX_ACTIVE {
                break;
            }
            if self.active.values().any(|active| active == &id) {
                continue;
            }
            let runtime = runtime.clone();
            let key = id.clone();
            let task = self.tasks.spawn(async move {
                if let Err(error) = runtime.drive_agent(&key).await {
                    tracing::warn!(run_id = %key, %error, "agent interrupted");
                }
            });
            self.active.insert(task.id(), id);
        }
        Ok(())
    }

    pub(crate) async fn shutdown(&mut self) {
        self.tasks.shutdown().await;
    }
}

fn now() -> u64 {
    chrono::Utc::now().timestamp_millis() as u64
}

impl State {
    fn charge_usage(&mut self, usage: &ModelUsage) {
        let tokens = usage.total_tokens.unwrap_or(0).max(
            usage
                .input_tokens
                .unwrap_or(0)
                .saturating_add(usage.output_tokens.unwrap_or(0)),
        );
        self.tokens = self.tokens.saturating_add(tokens);
    }

    fn ready(&self) -> Vec<usize> {
        if self.plan.is_empty() {
            return (0..self.markers.len())
                .filter(|i| !self.verified.contains(i))
                .collect();
        }
        self.plan
            .iter()
            .filter(|s| {
                !self.verified.contains(&s.criterion)
                    && s.requires.iter().all(|i| self.verified.contains(i))
            })
            .map(|s| s.criterion)
            .collect()
    }

    fn valid_plan(&self, steps: &[Step]) -> bool {
        if steps.len() != self.markers.len() {
            return false;
        }
        let mut seen = Vec::new();
        for step in steps {
            if step.criterion >= steps.len()
                || seen.contains(&step.criterion)
                || step.requires.len() > steps.len()
                || !step.requires.iter().all(|i| seen.contains(i))
            {
                return false;
            }
            if self.approach == Some(Approach::Ordered)
                && step.criterion > 0
                && !step.requires.contains(&(step.criterion - 1))
            {
                return false;
            }
            seen.push(step.criterion);
        }
        true
    }

    fn replan(&mut self) -> bool {
        if self.replans >= self.limits.replans {
            return false;
        }
        self.replans += 1;
        if self.approach == Some(Approach::Direct) {
            self.approach = None;
        }
        self.phase = ModelPurpose::Plan;
        true
    }
}

impl Runtime {
    pub(crate) fn ready_agents(&self) -> Result<Vec<String>> {
        self.store.ready_agents()
    }

    fn agent_run(&self, id: &str) -> Result<RunRecord> {
        self.store
            .get_run(id)?
            .ok_or_else(|| RuntimeError::NotFound("run".into()))
    }

    pub(super) fn enable_agent(&self, id: &str, limits: &AgentLimits) -> Result<Response> {
        let run = self.agent_run(id)?;
        if run.status != RunStatus::Running || run.worker_id.as_deref() != Some(self.instance_id())
        {
            return Err(RuntimeError::InvalidTransition(
                "start the run first".into(),
            ));
        }
        if limits.models > 128
            || limits.tools > 8
            || limits.replans > 16
            || limits.retries > 16
            || limits.duration_ms > 86_400_000
            || limits.context_tokens > 131072
        {
            return Err(RuntimeError::InvalidRequest(
                "agent limits exceed runtime caps".into(),
            ));
        }
        let objective = self
            .store
            .get_objective(&run.objective_id)?
            .ok_or_else(|| RuntimeError::NotFound("objective".into()))?;
        let markers = objective
            .success_conditions
            .iter()
            .map(|condition| {
                condition
                    .strip_prefix("marker:")
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
                    .ok_or_else(|| {
                        RuntimeError::InvalidRequest(
                            "each condition must be marker:<exact text>".into(),
                        )
                    })
            })
            .collect::<Result<Vec<_>>>()?;
        let state = State {
            limits: limits.clone(),
            deadline: now() + limits.duration_ms,
            markers,
            approach: None,
            provider: self.current_model()?.capabilities().provider_id,
            phase: ModelPurpose::Plan,
            plan: vec![],
            verified: vec![],
            pending: None,
            results: vec![],
            models: 0,
            calls: 0,
            retries: 0,
            replans: 0,
            tokens: 0,
            summary: None,
        };
        self.store.register_agent(&run, &state)?;
        Ok(Response::CommandAccepted { run })
    }

    fn stop_agent(&self, run: &RunRecord, state: &mut State, reason: &str) -> Result<()> {
        state.summary = Some(format!(
            "Incomplete: {reason}. Verified {} of {} markers.",
            state.verified.len(),
            state.markers.len()
        ));
        self.store.record_agent(
            run,
            state,
            "agent.blocked",
            json!({"summary":state.summary}),
        )
    }

    fn current(&self, run: &RunRecord) -> Result<bool> {
        let latest = self.agent_run(&run.id)?;
        Ok(!self.is_stopping()
            && latest.status == RunStatus::Running
            && latest.worker_id.as_deref() == Some(self.instance_id())
            && latest.fencing_token == run.fencing_token)
    }

    async fn decide(
        &self,
        run: &RunRecord,
        state: &mut State,
        objective: &ObjectiveRecord,
    ) -> Result<std::result::Result<Decision, ModelFailure>> {
        let active_model = self.current_model()?;
        let caps = active_model.capabilities();
        if caps.provider_id != state.provider {
            return Ok(Err(ModelFailure::Stop("configured provider changed")));
        }
        if !caps.structured_output {
            return Ok(Err(ModelFailure::Stop("structured decisions unsupported")));
        }
        let Some(request) = context::request(state, objective, &caps) else {
            return Ok(Err(ModelFailure::Stop("context budget exhausted")));
        };
        let id = request.request_id.clone();
        let max_output = request.max_output_tokens;
        state.models += 1;
        self.store.record_agent(
            run,
            state,
            "agent.model_started",
            json!({"request_id": id, "provider": caps.provider_id,
                "purpose": state.phase, "invocation": state.models}),
        )?;
        let (cancel, cancelled) = watch::channel(false);
        let (events, mut stream) = mpsc::channel(16);
        let mut response = active_model.invoke(request, ModelControl { cancelled, events });
        let mut poll = tokio::time::interval(Duration::from_millis(20));
        let answer = loop {
            tokio::select! {
                _=poll.tick()=>{
                    if !self.current(run)? || now() >= state.deadline {
                        let _=cancel.send(true);
                        return Ok(Err(ModelFailure::Stop("execution interrupted")))
                    }
                }
                Some(_)=stream.recv()=>{}, // Never persist text deltas or reasoning.
                answer=&mut response=>break answer,
            }
        };
        let answer = match answer {
            Ok(a) => a,
            Err(
                ModelProviderError::Timeout
                | ModelProviderError::RateLimited
                | ModelProviderError::Unavailable(_),
            ) => return Ok(Err(ModelFailure::Retry("transient provider failure"))),
            Err(ModelProviderError::InvalidStructuredOutput { usage }) => {
                state.charge_usage(&usage);
                self.store.record_agent(
                    run,
                    state,
                    "agent.model_finished",
                    json!({"request_id": id, "finish": "invalid_structured_output",
                        "usage": usage, "total": state.tokens}),
                )?;
                return Ok(Err(
                    if state.tokens >= state.limits.tokens
                        || usage.output_tokens.is_some_and(|n| n > max_output as u64)
                    {
                        ModelFailure::Stop("token budget exhausted")
                    } else {
                        ModelFailure::Retry("invalid model output")
                    },
                ));
            }
            Err(ModelProviderError::InvalidResponse(_)) => {
                return Ok(Err(ModelFailure::Retry("invalid model output")));
            }
            Err(_) => return Ok(Err(ModelFailure::Stop("provider rejected request"))),
        };
        let usage = &answer.usage;
        state.charge_usage(usage);
        let model = caps
            .model_ids
            .iter()
            .find(|model| **model == answer.model_id);
        self.store.record_agent(
            run,
            state,
            "agent.model_finished",
            json!({"request_id": id, "model": model, "finish": answer.finish_reason,
                "usage": usage, "total": state.tokens, "metadata": answer.metadata}),
        )?;
        if answer.finish_reason == ModelFinishReason::TokenLimit {
            return Ok(Err(ModelFailure::Stop("provider output limit reached")));
        }
        if answer.finish_reason == ModelFinishReason::Refused {
            return Ok(Err(ModelFailure::Stop("provider refused the task")));
        }
        if state.tokens > state.limits.tokens
            || usage.output_tokens.is_some_and(|n| n > max_output as u64)
        {
            return Ok(Err(ModelFailure::Stop("token budget exhausted")));
        }
        if answer.request_id != id
            || answer.provider_id != caps.provider_id
            || model.is_none()
            || answer.finish_reason != ModelFinishReason::Completed
            || answer.content.len() > 16384
        {
            return Ok(Err(ModelFailure::Retry("invalid model output")));
        }
        Ok(serde_json::from_str(&answer.content)
            .map_err(|_| ModelFailure::Retry("invalid model output")))
    }

    async fn verify_markers(&self, run: &RunRecord, state: &mut State) -> Result<bool> {
        state.verified.clear();
        for result in &state.results {
            if result.outcome != DispatchStatus::Completed {
                continue;
            }
            let stored = self
                .store
                .get_dispatch_by_key(&run.id, &result.step, &result.call)?
                .ok_or(RuntimeError::UnknownEffect)?;
            let intent = stored.record;
            let (_, digest) =
                canonical_demo_args(&state.markers[result.criterion], &demo_target(&run.id))?;
            if intent.dispatch_id != result.dispatch || intent.status != DispatchStatus::Completed {
                return Err(RuntimeError::UnknownEffect);
            }
            let remaining = Duration::from_millis(state.deadline.saturating_sub(now()));
            match tokio::time::timeout(
                remaining.min(Duration::from_secs(2)),
                self.provider.reconcile(&intent),
            )
            .await
            {
                Ok(Reconciliation::Confirmed(_)) if intent.args_digest == digest => {
                    if !state.verified.contains(&result.criterion) {
                        state.verified.push(result.criterion)
                    }
                }
                Ok(Reconciliation::NotStarted(_) | Reconciliation::Confirmed(_)) => {}
                _ => return Err(RuntimeError::UnknownEffect),
            }
        }
        Ok(state.verified.len() == state.markers.len())
    }

    async fn perform_pending(&self, run: &RunRecord, state: &mut State) -> Result<bool> {
        let pending = state.pending.as_ref().expect("pending call");
        let criterion = pending.call.criterion;
        let step = format!("marker-{criterion}");
        let id = &pending.id;
        let execution = self.execute_demo_action(
            &run.id,
            &step,
            id,
            &pending.call.message,
            Some(run.fencing_token),
        );
        let remaining = Duration::from_millis(state.deadline.saturating_sub(now()));
        let response = match tokio::time::timeout(remaining, execution).await {
            Ok(result) => result?,
            Err(_) => {
                if let Some(stored) = self.store.get_dispatch_by_key(&run.id, &step, id)?
                    && stored.record.status == DispatchStatus::Dispatching
                {
                    self.interrupt_dispatches(vec![stored.record.dispatch_id.clone()])
                        .await;
                    self.store.persist_dispatch_result(
                        &stored.record.dispatch_id,
                        DispatchStatus::Unknown,
                        "unknown",
                        json!({"reason":"agent deadline"}),
                    )?;
                }
                return Err(RuntimeError::Timeout);
            }
        };
        let Response::Dispatch {
            intent,
            result: Some(result),
        } = response
        else {
            return Ok(false);
        };
        if !self.current(run)? {
            return Ok(false);
        }
        let (_, digest) = canonical_demo_args(&state.markers[criterion], &demo_target(&run.id))?;
        // Only validated evidence fields cross from tool output into model context.
        let content_sha256 = result.output["content_sha256"]
            .as_str()
            .filter(|value| value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit()))
            .map(str::to_owned);
        use sha2::Digest;
        let expected = hex::encode(sha2::Sha256::digest(state.markers[criterion].as_bytes()));
        let matches = result.outcome == DispatchStatus::Completed
            && intent.args_digest == digest
            && content_sha256.as_ref() == Some(&expected);
        let outcome = result.outcome.clone();
        state.results.push(ToolResult {
            criterion,
            dispatch: intent.dispatch_id,
            call: id.clone(),
            step,
            outcome: outcome.clone(),
            matches,
            content_sha256,
        });
        // Consume the pending key only alongside a definitive outcome.
        if matches {
            state.verified.push(criterion)
        }
        state.phase = if matches && !state.ready().is_empty() {
            ModelPurpose::Act
        } else {
            ModelPurpose::Verify
        };
        let retry = outcome == DispatchStatus::NotStarted && state.retries < state.limits.retries;
        if retry {
            state.retries += 1;
            state.phase = ModelPurpose::Act;
        }
        if outcome == DispatchStatus::Completed || retry {
            state.pending = None;
            self.store.record_agent(
                run,
                state,
                "agent.result_evaluated",
                json!({"result":state.results.last(),"remaining":state.ready(),"retry":retry}),
            )?;
            return Ok(true);
        }
        match outcome {
            DispatchStatus::NotStarted => Err(RuntimeError::BudgetExhausted),
            DispatchStatus::Failed => Err(RuntimeError::Conflict("tool failure".into())),
            _ => Err(RuntimeError::UnknownEffect),
        }
    }

    pub(crate) async fn drive_agent(&self, id: &str) -> Result<()> {
        let mut run = self.agent_run(id)?;
        let mut state = self.store.agent_state(id)?;
        if run.status == RunStatus::WaitingForApproval {
            run = self.store.activate_approved_run(id, self.instance_id())?;
        }
        let objective = self
            .store
            .get_objective(&run.objective_id)?
            .ok_or_else(|| RuntimeError::NotFound("objective".into()))?;
        while self.current(&run)? {
            if now() >= state.deadline {
                return self.stop_agent(&run, &mut state, "duration budget exhausted");
            }
            if state.pending.is_some() {
                match self.perform_pending(&run, &mut state).await {
                    Ok(true) => continue,
                    Ok(false) => return Ok(()),
                    Err(error) => {
                        if !self.current(&run)? {
                            return Ok(());
                        }
                        let reason = match error {
                            RuntimeError::UnknownEffect => "uncertain effect requires review",
                            RuntimeError::BudgetExhausted => "tool or retry budget exhausted",
                            RuntimeError::PermissionRequired(_) | RuntimeError::PermitInvalid => {
                                "authorization rejected"
                            }
                            RuntimeError::Timeout => "execution deadline reached; review dispatch",
                            _ => "dispatch failed; review required",
                        };
                        return self.stop_agent(&run, &mut state, reason);
                    }
                }
            }
            if state.models >= state.limits.models || state.tokens >= state.limits.tokens {
                return self.stop_agent(&run, &mut state, "model or token budget exhausted");
            }
            let decision = self.decide(&run, &mut state, &objective).await?;
            if !self.current(&run)? {
                return Ok(());
            }
            if now() >= state.deadline {
                return self.stop_agent(&run, &mut state, "duration budget exhausted");
            }
            let (event, payload) = match decision {
                Ok(Decision::Interpret { approach })
                    if state.phase == ModelPurpose::Plan
                        && state.approach.is_none()
                        && (approach != Approach::Direct || state.markers.len() == 1) =>
                {
                    state.approach = Some(approach);
                    if approach == Approach::Direct {
                        state.phase = ModelPurpose::Act;
                    }
                    (
                        "agent.interpreted",
                        json!({"approach":approach, "predicate":"exact marker",
                        "criteria":state.markers.len()}),
                    )
                }
                Ok(Decision::Plan { steps })
                    if state.phase == ModelPurpose::Plan
                        && state.approach.is_some()
                        && state.valid_plan(&steps) =>
                {
                    state.plan = steps;
                    state.phase = ModelPurpose::Act;
                    (
                        "agent.planned",
                        json!({"steps":state.plan,"revision":state.replans,"predicate":"exact markers"}),
                    )
                }
                Ok(Decision::Call { call })
                    if state.phase == ModelPurpose::Act
                        && call.tool == DEMO_TOOL_ID
                        && state.ready().contains(&call.criterion)
                        && state.markers.get(call.criterion) == Some(&call.message) =>
                {
                    if state.calls >= state.limits.tools {
                        return self.stop_agent(&run, &mut state, "tool budget exhausted");
                    }
                    state.calls += 1;
                    state.pending = Some(Pending {
                        id: Uuid::new_v4().to_string(),
                        call,
                    });
                    (
                        "agent.tool_selected",
                        json!({"tool":DEMO_TOOL_ID,"call":state.pending.as_ref().map(|p|&p.id),"attempt":state.calls}),
                    )
                }
                Ok(Decision::Verify { satisfied }) if state.phase == ModelPurpose::Verify => {
                    let Ok(verified) = self.verify_markers(&run, &mut state).await else {
                        return self.stop_agent(&run, &mut state, "artifact integrity uncertain");
                    };
                    self.store.record_agent(
                        &run,
                        &state,
                        "agent.verification",
                        json!({"verified":state.verified,"model_agrees":satisfied==verified}),
                    )?;
                    if verified && satisfied && now() < state.deadline {
                        state.summary = Some(format!(
                            "Verified all {} requested markers across {} dispatches.",
                            state.markers.len(),
                            state.results.len()
                        ));
                        self.store.finish_run(id, Some((&run, &state)))?;
                        return Ok(());
                    }
                    if verified || !state.replan() {
                        return self.stop_agent(&run, &mut state, "verification incomplete");
                    }
                    (
                        "agent.replanning",
                        json!({"remaining":state.ready(),"revision":state.replans}),
                    )
                }
                Ok(Decision::Replan) if state.phase != ModelPurpose::Plan => {
                    if !state.replan() {
                        return self.stop_agent(&run, &mut state, "replan budget exhausted");
                    }
                    ("agent.replanning", json!({"revision":state.replans}))
                }
                Ok(Decision::Blocked) => {
                    return self.stop_agent(&run, &mut state, "model reported blocked");
                }
                Err(ModelFailure::Stop(reason)) => {
                    return self.stop_agent(&run, &mut state, reason);
                }
                other => {
                    let reason = match other {
                        Err(ModelFailure::Retry(reason)) => reason,
                        _ => "invalid model decision",
                    };
                    if state.retries >= state.limits.retries {
                        return self.stop_agent(&run, &mut state, reason);
                    }
                    state.retries += 1;
                    (
                        "agent.retry",
                        json!({"reason":reason,"retry":state.retries}),
                    )
                }
            };
            self.store.record_agent(&run, &state, event, payload)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
