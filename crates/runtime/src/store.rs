use crate::error::{Result, RuntimeError};
use chrono::{SecondsFormat, Utc};
use rusqlite::{Connection, OpenFlags, OptionalExtension, Transaction, params};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use tasselbot_protocol::{
    DispatchIntentRecord, DispatchResultRecord, DispatchStatus, ObjectiveRecord, ObjectiveStatus,
    RunEvent, RunRecord, RunStatus,
};
use uuid::Uuid;

mod agent;
pub(crate) mod conversations;
pub const DATABASE_SCHEMA_VERSION: u32 = 3;
const DEFAULT_TOOL_BUDGET: i64 = 8;

pub struct Store {
    connection: Mutex<Connection>,
    database_path: PathBuf,
}

#[derive(Clone, Debug)]
pub struct NewObjective {
    pub client_request_id: String,
    pub owner_id: String,
    pub agent_id: String,
    pub request: String,
    pub success_conditions: Vec<String>,
    pub background_authorized: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct AuthorizationRef {
    pub id: String,
}

#[derive(Clone, Debug)]
pub(crate) struct StoredDispatch {
    pub record: DispatchIntentRecord,
    pub permit_id: String,
    pub permit_signature: String,
    pub permit_expires_at: String,
    pub permit_revoked_at: Option<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct NewDispatchIntent {
    pub dispatch_id: String,
    pub run_id: String,
    pub step_id: String,
    pub call_id: String,
    pub tool_id: String,
    pub capability: String,
    pub args_json: String,
    pub args_digest: String,
    pub target_resource: String,
    pub authorization_id: String,
    pub permit_id: String,
    pub permit_signature: String,
    pub permit_expires_at: String,
    pub fencing_token: u64,
    pub idempotency_key: String,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct AuthorizationScope<'a> {
    pub run_id: &'a str,
    pub step_id: &'a str,
    pub call_id: &'a str,
    pub tool_id: &'a str,
    pub capability: &'a str,
    pub target_resource: &'a str,
    pub args_digest: &'a str,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ApprovalRequest<'a> {
    pub scope: AuthorizationScope<'a>,
    pub args_json: &'a str,
    pub preview: &'a str,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PermitReplacement<'a> {
    pub dispatch_id: &'a str,
    pub authorization_id: &'a str,
    pub permit_id: &'a str,
    pub permit_signature: &'a str,
    pub permit_expires_at: &'a str,
    pub runtime_instance_id: &'a str,
    pub fencing_token: u64,
}

type ObjectiveRow = (
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    String,
);
type RunRow = (
    String,
    String,
    Option<String>,
    String,
    String,
    String,
    Option<String>,
    Option<String>,
    i64,
    i64,
    Option<String>,
    Option<String>,
    Option<String>,
);
type DispatchRow = (
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    Option<String>,
    i64,
    String,
    String,
);

#[derive(Clone, Debug)]
pub(crate) struct ApprovalPrompt {
    pub approval_id: String,
    pub expires_at: String,
}

impl Store {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let database_path = path.as_ref().to_path_buf();
        if let Some(parent) = database_path.parent() {
            crate::paths::ensure_private_dir(parent)?;
        }
        let connection = open_database_connection(&database_path)?;
        connection.busy_timeout(std::time::Duration::from_secs(5))?;
        connection.pragma_update(None, "foreign_keys", "ON")?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        connection.pragma_update(None, "synchronous", "FULL")?;
        let store = Self {
            connection: Mutex::new(connection),
            database_path,
        };
        store.migrate()?;
        Ok(store)
    }

    pub fn database_path(&self) -> &Path {
        &self.database_path
    }

    pub fn schema_version(&self) -> Result<u32> {
        let connection = self.lock()?;
        let version: u32 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
        Ok(version)
    }

    fn lock(&self) -> Result<MutexGuard<'_, Connection>> {
        self.connection
            .lock()
            .map_err(|_| RuntimeError::Internal("SQLite connection mutex was poisoned".into()))
    }

    fn migrate(&self) -> Result<()> {
        let mut connection = self.lock()?;
        let current: u32 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if current > DATABASE_SCHEMA_VERSION {
            return Err(RuntimeError::InvalidRequest(format!(
                "database schema {current} is newer than runtime schema {DATABASE_SCHEMA_VERSION}"
            )));
        }
        if current < DATABASE_SCHEMA_VERSION {
            let transaction = connection.transaction()?;
            if current == 0 {
                transaction.execute_batch(include_str!("../migrations/0001_initial.sql"))?;
            }
            if current < 2 {
                transaction.execute_batch(include_str!("../migrations/0002_agent.sql"))?;
            }
            transaction.execute_batch(include_str!("../migrations/0003_teammates.sql"))?;
            transaction.pragma_update(None, "user_version", DATABASE_SCHEMA_VERSION)?;
            transaction.commit()?;
        }
        Ok(())
    }

    pub fn create_objective(
        &self,
        objective: NewObjective,
    ) -> Result<(ObjectiveRecord, RunRecord)> {
        self.create_objective_linked(objective, None)
    }

    pub(crate) fn create_objective_linked(
        &self,
        objective: NewObjective,
        conversation_id: Option<&str>,
    ) -> Result<(ObjectiveRecord, RunRecord)> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        if let Some(existing) =
            fetch_objective_by_request_id(&transaction, &objective.client_request_id)?
        {
            let existing_link: Option<String> = transaction
                .query_row(
                    "SELECT conversation_id FROM conversation_objectives WHERE objective_id = ?1",
                    [&existing.id],
                    |row| row.get(0),
                )
                .optional()?;
            if existing_link.as_deref() != conversation_id
                || existing.request != objective.request
                || existing.agent_id != objective.agent_id
                || existing.success_conditions != objective.success_conditions
            {
                return Err(RuntimeError::Conflict(
                    "request id was already used with different objective content".into(),
                ));
            }
            let run = fetch_run(&transaction, &existing.current_run_id)?
                .ok_or_else(|| RuntimeError::Internal("objective has no current run".into()))?;
            transaction.commit()?;
            return Ok((existing, run));
        }

        if let Some(id) = conversation_id {
            let conversation = conversations::conversation_on(&transaction, id)?;
            let teammate = conversations::teammate_on(&transaction, &conversation.teammate_id)?;
            if conversation.archived
                || teammate.archived
                || !teammate.profile.marker_enabled
                || conversation.teammate_id != objective.agent_id
            {
                return Err(RuntimeError::PermissionRequired(
                    "An active conversation with a marker-enabled teammate is required.".into(),
                ));
            }
        }

        if conversation_id.is_none()
            && transaction.query_row(
                "SELECT EXISTS(SELECT 1 FROM teammates WHERE id = ?1)",
                [&objective.agent_id],
                |row| row.get::<_, bool>(0),
            )?
        {
            return Err(RuntimeError::PermissionRequired(
                "Teammate objectives must be created from a conversation.".into(),
            ));
        }

        let now = now_string();
        let objective_id = Uuid::new_v4().to_string();
        let run_id = Uuid::new_v4().to_string();
        let conditions = serde_json::to_string(&objective.success_conditions)?;
        transaction.execute(
            "INSERT INTO objectives
             (id, client_request_id, owner_id, agent_id, request, success_conditions_json, status, current_run_id, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'active', ?7, ?8, ?8)",
            params![
                objective_id,
                objective.client_request_id,
                objective.owner_id,
                objective.agent_id,
                objective.request,
                conditions,
                run_id,
                now
            ],
        )?;
        transaction.execute(
            "INSERT INTO runs
             (id, objective_id, status, created_at, updated_at, background_authorized, tool_budget_remaining)
             VALUES (?1, ?2, 'queued', ?3, ?3, ?4, ?5)",
            params![
                run_id,
                objective_id,
                now,
                i64::from(objective.background_authorized),
                DEFAULT_TOOL_BUDGET
            ],
        )?;
        append_event(
            &transaction,
            &run_id,
            "objective.created",
            json!({"objective_id": objective_id, "agent_id": objective.agent_id}),
            None,
            None,
        )?;
        let queued_sequence = append_event(
            &transaction,
            &run_id,
            "run.queued",
            json!({"objective_id": objective_id}),
            None,
            None,
        )?;
        let checkpoint_id = create_checkpoint(
            &transaction,
            &run_id,
            queued_sequence,
            json!({"status": "queued", "tool_budget_remaining": DEFAULT_TOOL_BUDGET}),
            json!({"tool_calls_remaining": DEFAULT_TOOL_BUDGET}),
            json!([]),
        )?;
        transaction.execute(
            "UPDATE runs SET checkpoint_id = ?2 WHERE id = ?1",
            params![run_id, checkpoint_id],
        )?;
        if let Some(id) = conversation_id {
            transaction.execute(
                "INSERT INTO conversation_objectives(objective_id, conversation_id) VALUES (?1, ?2)",
                params![objective_id, id],
            )?;
        }
        let created_objective = fetch_objective(&transaction, &objective_id)?
            .ok_or_else(|| RuntimeError::Internal("created objective could not be read".into()))?;
        let created_run = fetch_run(&transaction, &run_id)?
            .ok_or_else(|| RuntimeError::Internal("created run could not be read".into()))?;
        transaction.commit()?;
        Ok((created_objective, created_run))
    }

    pub fn get_objective(&self, id: &str) -> Result<Option<ObjectiveRecord>> {
        let connection = self.lock()?;
        fetch_objective(&connection, id)
    }

    pub fn list_objectives(&self, limit: u32) -> Result<Vec<ObjectiveRecord>> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare("SELECT id FROM objectives ORDER BY updated_at DESC, id DESC LIMIT ?1")?;
        let ids = statement
            .query_map([i64::from(limit.clamp(1, 100))], |row| {
                row.get::<_, String>(0)
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        ids.iter()
            .map(|id| {
                fetch_objective(&connection, id)?.ok_or_else(|| {
                    RuntimeError::Internal("objective disappeared during list".into())
                })
            })
            .collect()
    }

    pub fn get_run(&self, id: &str) -> Result<Option<RunRecord>> {
        let connection = self.lock()?;
        fetch_run(&connection, id)
    }

    pub fn list_runs(&self, objective_id: &str, limit: u32) -> Result<Vec<RunRecord>> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id FROM runs WHERE objective_id = ?1 ORDER BY created_at DESC, id DESC LIMIT ?2",
        )?;
        let ids = statement
            .query_map(
                params![objective_id, i64::from(limit.clamp(1, 100))],
                |row| row.get::<_, String>(0),
            )?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        ids.iter()
            .map(|id| {
                fetch_run(&connection, id)?
                    .ok_or_else(|| RuntimeError::Internal("run disappeared during list".into()))
            })
            .collect()
    }

    pub fn list_events(
        &self,
        run_id: &str,
        after: u64,
        limit: u32,
    ) -> Result<(Vec<RunEvent>, u64)> {
        let connection = self.lock()?;
        if fetch_run(&connection, run_id)?.is_none() {
            return Err(RuntimeError::NotFound(format!("run {run_id}")));
        }
        let mut statement = connection.prepare(
            "SELECT sequence, run_id, event_type, occurred_at, payload_json, worker_id, fencing_token
             FROM run_events WHERE run_id = ?1 AND sequence > ?2 ORDER BY sequence ASC LIMIT ?3",
        )?;
        let events = statement
            .query_map(
                params![run_id, after as i64, i64::from(limit.clamp(1, 500))],
                |row| {
                    let payload: String = row.get(4)?;
                    Ok((
                        row.get::<_, i64>(0)? as u64,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                        payload,
                        row.get::<_, Option<String>>(5)?,
                        row.get::<_, Option<i64>>(6)?.map(|v| v as u64),
                    ))
                },
            )?
            .collect::<std::result::Result<Vec<_>, _>>()?
            .into_iter()
            .map(
                |(sequence, run_id, event_type, occurred_at, payload, worker_id, fencing_token)| {
                    Ok(RunEvent {
                        sequence,
                        run_id,
                        event_type,
                        occurred_at,
                        payload: serde_json::from_str(&payload)?,
                        worker_id,
                        fencing_token,
                    })
                },
            )
            .collect::<Result<Vec<_>>>()?;
        let next = events.last().map_or(after, |event| event.sequence);
        Ok((events, next))
    }

    pub fn background_execution_enabled(&self) -> Result<bool> {
        let connection = self.lock()?;
        let value: Option<String> = connection
            .query_row(
                "SELECT value FROM runtime_settings WHERE key = 'background_execution_enabled'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        Ok(value.as_deref() == Some("true"))
    }

    pub fn set_background_execution(&self, enabled: bool) -> Result<Vec<String>> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        let dispatches = if enabled {
            Vec::new()
        } else {
            active_background_dispatch_ids(&transaction)?
        };
        let now = now_string();
        transaction.execute(
            "INSERT INTO runtime_settings(key, value, updated_at) VALUES ('background_execution_enabled', ?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
            params![if enabled { "true" } else { "false" }, now],
        )?;
        if !enabled {
            let ids = active_background_run_ids(&transaction)?;
            for run_id in ids {
                pause_run_transaction(
                    &transaction,
                    &run_id,
                    "background.execution_disabled",
                    json!({}),
                )?;
            }
        }
        transaction.commit()?;
        Ok(dispatches)
    }

    pub fn count_active_runs(&self) -> Result<u32> {
        let connection = self.lock()?;
        let count: i64 = connection.query_row(
            "SELECT COUNT(*) FROM runs WHERE status IN ('queued','planning','ready','running','waiting_for_approval','retry_wait','verifying','needs_review','blocked','pausing','cancelling')",
            [],
            |row| row.get(0),
        )?;
        Ok(count as u32)
    }

    pub fn recover_after_restart(
        &self,
        runtime_instance_id: &str,
        background_enabled: bool,
    ) -> Result<()> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        // The socket lock guarantees a single service owner. Old leases are fenced on takeover.
        let active_ids = active_run_ids(&transaction)?;
        transaction.execute("DELETE FROM worker_leases", [])?;
        for run_id in active_ids {
            let run = fetch_run(&transaction, &run_id)?
                .ok_or_else(|| RuntimeError::Internal("active run disappeared".into()))?;
            if run.status == RunStatus::WaitingForApproval {
                continue;
            }
            if background_enabled && run.background_authorized {
                let fencing = run.fencing_token.saturating_add(1);
                let now = now_string();
                let expires = future_time(60);
                transaction.execute(
                    "UPDATE runs SET worker_id = ?2, fencing_token = ?3, updated_at = ?4 WHERE id = ?1",
                    params![run_id, runtime_instance_id, fencing as i64, now],
                )?;
                transaction.execute(
                    "INSERT INTO worker_leases(run_id, owner_id, expires_at, fencing_token, acquired_at)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![run_id, runtime_instance_id, expires, fencing as i64, now],
                )?;
                append_event(
                    &transaction,
                    &run_id,
                    "run.recovered_active",
                    json!({"previous_status": run.status.as_str(), "fencing_token": fencing}),
                    Some(runtime_instance_id),
                    Some(fencing),
                )?;
            } else {
                pause_run_transaction(
                    &transaction,
                    &run_id,
                    "run.recovered_paused",
                    json!({"previous_status": run.status.as_str()}),
                )?;
            }
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn shutdown(&self) -> Result<Vec<String>> {
        let background_enabled = self.background_execution_enabled()?;
        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        let dispatches = dispatching_ids(&transaction, None)?;
        let ids = active_run_ids(&transaction)?;
        for run_id in ids {
            let run = fetch_run(&transaction, &run_id)?
                .ok_or_else(|| RuntimeError::Internal("active run disappeared".into()))?;
            if !(background_enabled && run.background_authorized) {
                pause_run_transaction(
                    &transaction,
                    &run_id,
                    "runtime.shutdown_paused",
                    json!({"reason": "background execution is not authorized"}),
                )?;
            }
        }
        transaction.commit()?;
        Ok(dispatches)
    }

    pub fn start_run(&self, run_id: &str, runtime_instance_id: &str) -> Result<RunRecord> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        let run = fetch_run(&transaction, run_id)?
            .ok_or_else(|| RuntimeError::NotFound(format!("run {run_id}")))?;
        if run.status == RunStatus::Running && run.worker_id.as_deref() == Some(runtime_instance_id)
        {
            transaction.commit()?;
            return Ok(run);
        }
        if run.status != RunStatus::Queued {
            return Err(RuntimeError::InvalidTransition(format!(
                "cannot start run from {}",
                run.status.as_str()
            )));
        }
        let fencing = acquire_lease(&transaction, &run, runtime_instance_id)?;
        let now = now_string();
        transaction.execute(
            "UPDATE runs SET status = 'planning', worker_id = ?2, fencing_token = ?3, updated_at = ?4 WHERE id = ?1",
            params![run_id, runtime_instance_id, fencing as i64, now],
        )?;
        append_event(
            &transaction,
            run_id,
            "run.planning",
            json!({"source": "foundation workflow"}),
            Some(runtime_instance_id),
            Some(fencing),
        )?;
        transaction.execute(
            "UPDATE runs SET status = 'ready', updated_at = ?2 WHERE id = ?1",
            params![run_id, now_string()],
        )?;
        append_event(
            &transaction,
            run_id,
            "run.ready",
            json!({"step_id": "demo-marker"}),
            Some(runtime_instance_id),
            Some(fencing),
        )?;
        transaction.execute(
            "UPDATE runs SET status = 'running', updated_at = ?2 WHERE id = ?1",
            params![run_id, now_string()],
        )?;
        append_event(
            &transaction,
            run_id,
            "run.started",
            json!({"fencing_token": fencing}),
            Some(runtime_instance_id),
            Some(fencing),
        )?;
        checkpoint_current(&transaction, run_id)?;
        let started = fetch_run(&transaction, run_id)?
            .ok_or_else(|| RuntimeError::Internal("started run disappeared".into()))?;
        transaction.commit()?;
        Ok(started)
    }

    pub fn pause_run(&self, run_id: &str) -> Result<RunRecord> {
        self.pause_run_with_interrupts(run_id).map(|(run, _)| run)
    }

    pub(crate) fn pause_run_with_interrupts(
        &self,
        run_id: &str,
    ) -> Result<(RunRecord, Vec<String>)> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        let dispatches = dispatching_ids(&transaction, Some(run_id))?;
        pause_run_transaction(
            &transaction,
            run_id,
            "run.paused",
            json!({"requested_by": "local-user"}),
        )?;
        let result = fetch_run(&transaction, run_id)?
            .ok_or_else(|| RuntimeError::NotFound(format!("run {run_id}")))?;
        transaction.commit()?;
        Ok((result, dispatches))
    }

    pub fn cancel_run(&self, run_id: &str) -> Result<RunRecord> {
        self.cancel_run_with_interrupts(run_id).map(|(run, _)| run)
    }

    pub(crate) fn cancel_run_with_interrupts(
        &self,
        run_id: &str,
    ) -> Result<(RunRecord, Vec<String>)> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        let dispatches = dispatching_ids(&transaction, Some(run_id))?;
        let run = fetch_run(&transaction, run_id)?
            .ok_or_else(|| RuntimeError::NotFound(format!("run {run_id}")))?;
        if run.status == RunStatus::Cancelled {
            transaction.commit()?;
            return Ok((run, dispatches));
        }
        if run.status.is_terminal() {
            return Err(RuntimeError::InvalidTransition(format!(
                "terminal run {} cannot be cancelled",
                run.status.as_str()
            )));
        }
        if run.status != RunStatus::Cancelling {
            if !run.status.can_transition_to(&RunStatus::Cancelling) {
                return Err(RuntimeError::InvalidTransition(format!(
                    "{} cannot enter cancelling",
                    run.status.as_str()
                )));
            }
            let now = now_string();
            transaction.execute(
                "UPDATE runs SET status = 'cancelling', updated_at = ?2, fencing_token = fencing_token + 1 WHERE id = ?1",
                params![run_id, now],
            )?;
            transaction.execute(
                "UPDATE dispatch_intents SET permit_revoked_at = ?2, updated_at = ?2 WHERE run_id = ?1 AND status = 'authorized'",
                params![run_id, now],
            )?;
            append_event(
                &transaction,
                run_id,
                "run.cancellation_requested",
                json!({"previous_status": run.status.as_str()}),
                None,
                None,
            )?;
        }
        mark_dispatching_unknown(&transaction, run_id, "cancelled during dispatch")?;
        transaction.execute("DELETE FROM worker_leases WHERE run_id = ?1", [run_id])?;
        transaction.execute(
            "UPDATE runs SET status = 'cancelled', worker_id = NULL, updated_at = ?2, outcome = 'cancelled' WHERE id = ?1",
            params![run_id, now_string()],
        )?;
        append_event(
            &transaction,
            run_id,
            "run.cancelled",
            json!({"late_effects_recorded": true}),
            None,
            None,
        )?;
        checkpoint_current(&transaction, run_id)?;
        update_objective_status(&transaction, run_id, "cancelled")?;
        let result = fetch_run(&transaction, run_id)?
            .ok_or_else(|| RuntimeError::NotFound(format!("run {run_id}")))?;
        transaction.commit()?;
        Ok((result, dispatches))
    }

    pub fn complete_run(&self, run_id: &str) -> Result<RunRecord> {
        self.finish_run(run_id, None)
    }

    pub(crate) fn finish_run(
        &self,
        run_id: &str,
        verified: Option<(&RunRecord, &crate::runtime::agent::State)>,
    ) -> Result<RunRecord> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        let run = fetch_run(&transaction, run_id)?
            .ok_or_else(|| RuntimeError::NotFound(format!("run {run_id}")))?;
        if run.status == RunStatus::Completed {
            transaction.commit()?;
            return Ok(run);
        }
        if run.status != RunStatus::Running {
            return Err(RuntimeError::InvalidTransition(format!(
                "cannot verify run from {}",
                run.status.as_str()
            )));
        }
        if let Some((worker, state)) = verified {
            agent::checkpoint(
                &transaction,
                worker,
                state,
                "agent.completed",
                json!({"summary":state.summary,"evidence":state.results}),
                true,
            )?;
        } else if agent::managed(&transaction, run_id)? {
            return Err(RuntimeError::Conflict("agent verification required".into()));
        }
        let counts: (i64, i64) = transaction.query_row(
            "SELECT SUM(CASE WHEN status = 'completed' THEN 1 ELSE 0 END),
                    SUM(CASE WHEN status = 'unknown' OR status = 'dispatching' THEN 1 ELSE 0 END)
             FROM dispatch_intents WHERE run_id = ?1",
            [run_id],
            |row| {
                Ok((
                    row.get::<_, Option<i64>>(0)?.unwrap_or(0),
                    row.get::<_, Option<i64>>(1)?.unwrap_or(0),
                ))
            },
        )?;
        if counts.0 == 0 || counts.1 != 0 {
            return Err(RuntimeError::Conflict(
                "completion requires a completed controlled action and no unknown effects".into(),
            ));
        }
        transaction.execute(
            "UPDATE runs SET status = 'verifying', updated_at = ?2 WHERE id = ?1",
            params![run_id, now_string()],
        )?;
        append_event(
            &transaction,
            run_id,
            "run.verifying",
            json!({"verified_dispatch_count": counts.0}),
            None,
            None,
        )?;
        transaction.execute(
            "UPDATE runs SET status = 'completed', outcome = 'verified', updated_at = ?2 WHERE id = ?1",
            params![run_id, now_string()],
        )?;
        append_event(
            &transaction,
            run_id,
            "run.completed",
            json!({"evidence": "controlled local artifact exists"}),
            None,
            None,
        )?;
        transaction.execute("DELETE FROM worker_leases WHERE run_id = ?1", [run_id])?;
        update_objective_status(&transaction, run_id, "completed")?;
        checkpoint_current(&transaction, run_id)?;
        let result = fetch_run(&transaction, run_id)?
            .ok_or_else(|| RuntimeError::Internal("completed run disappeared".into()))?;
        transaction.commit()?;
        Ok(result)
    }

    pub fn resume_run(&self, run_id: &str, runtime_instance_id: &str) -> Result<RunRecord> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        let run = fetch_run(&transaction, run_id)?
            .ok_or_else(|| RuntimeError::NotFound(format!("run {run_id}")))?;
        if run.status != RunStatus::Paused {
            return Err(RuntimeError::InvalidTransition(format!(
                "cannot resume run from {}",
                run.status.as_str()
            )));
        }
        let budget: i64 = transaction.query_row(
            "SELECT tool_budget_remaining FROM runs WHERE id = ?1",
            [run_id],
            |row| row.get(0),
        )?;
        if budget == 0 {
            transition_to_blocked(&transaction, run_id, "tool budget is exhausted")?;
            let result = fetch_run(&transaction, run_id)?
                .ok_or_else(|| RuntimeError::Internal("blocked run disappeared".into()))?;
            transaction.commit()?;
            return Ok(result);
        }
        let unknown_count: i64 = transaction.query_row(
            "SELECT COUNT(*) FROM dispatch_intents WHERE run_id = ?1 AND status = 'unknown'",
            [run_id],
            |row| row.get(0),
        )?;
        if unknown_count > 0 {
            transition_to_review(&transaction, run_id, "an external effect remains unknown")?;
            let result = fetch_run(&transaction, run_id)?
                .ok_or_else(|| RuntimeError::Internal("review run disappeared".into()))?;
            transaction.commit()?;
            return Ok(result);
        }
        if !authorized_intents_remain_valid(&transaction, run_id)? {
            transition_to_blocked(
                &transaction,
                run_id,
                "an existing dispatch authorization expired or was revoked",
            )?;
            let result = fetch_run(&transaction, run_id)?
                .ok_or_else(|| RuntimeError::Internal("blocked run disappeared".into()))?;
            transaction.commit()?;
            return Ok(result);
        }
        let restore = run.paused_from.clone().unwrap_or(RunStatus::Queued);
        if !RunStatus::Paused.can_transition_to(&restore) {
            return Err(RuntimeError::InvalidTransition(format!(
                "checkpoint state {} cannot be resumed",
                restore.as_str()
            )));
        }
        let fencing = if matches!(
            restore,
            RunStatus::Running | RunStatus::Planning | RunStatus::Ready
        ) {
            Some(acquire_lease(&transaction, &run, runtime_instance_id)?)
        } else {
            None
        };
        transaction.execute(
            "UPDATE runs SET status = ?2, paused_from = NULL, worker_id = ?3,
             fencing_token = COALESCE(?4, fencing_token), updated_at = ?5 WHERE id = ?1",
            params![
                run_id,
                restore.as_str(),
                fencing.map(|_| runtime_instance_id),
                fencing.map(|v| v as i64),
                now_string()
            ],
        )?;
        append_event(
            &transaction,
            run_id,
            "run.resumed",
            json!({"restored_state": restore.as_str(), "permissions_revalidated": true, "budget_remaining": budget}),
            fencing.map(|_| runtime_instance_id),
            fencing,
        )?;
        checkpoint_current(&transaction, run_id)?;
        let result = fetch_run(&transaction, run_id)?
            .ok_or_else(|| RuntimeError::Internal("resumed run disappeared".into()))?;
        transaction.commit()?;
        Ok(result)
    }

    pub fn grant_capability(
        &self,
        run_id: &str,
        capability: &str,
        resource_scope: &str,
        ttl_seconds: u64,
    ) -> Result<(String, String)> {
        if ttl_seconds == 0 || ttl_seconds > 31_536_000 {
            return Err(RuntimeError::InvalidRequest(
                "capability grant TTL must be between 1 second and 1 year".into(),
            ));
        }
        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        let run = fetch_run(&transaction, run_id)?
            .ok_or_else(|| RuntimeError::NotFound(format!("run {run_id}")))?;
        if run.status.is_terminal() {
            return Err(RuntimeError::InvalidTransition(
                "cannot grant a capability to a terminal run".into(),
            ));
        }
        let id = Uuid::new_v4().to_string();
        let created_at = now_string();
        let expires_at = future_time(ttl_seconds);
        transaction.execute(
            "INSERT INTO capability_grants(id, run_id, capability, resource_scope, created_at, expires_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![id, run_id, capability, resource_scope, created_at, expires_at],
        )?;
        append_event(
            &transaction,
            run_id,
            "policy.grant_created",
            json!({"grant_id": id, "capability": capability, "resource_scope": resource_scope, "expires_at": expires_at}),
            None,
            None,
        )?;
        transaction.commit()?;
        Ok((id, expires_at))
    }

    pub fn revoke_capability(&self, grant_id: &str) -> Result<()> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        let row: Option<(String, Option<String>)> = transaction
            .query_row(
                "SELECT run_id, revoked_at FROM capability_grants WHERE id = ?1",
                [grant_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        let (run_id, revoked_at) =
            row.ok_or_else(|| RuntimeError::NotFound(format!("capability grant {grant_id}")))?;
        if revoked_at.is_none() {
            transaction.execute(
                "UPDATE capability_grants SET revoked_at = ?2 WHERE id = ?1",
                params![grant_id, now_string()],
            )?;
            append_event(
                &transaction,
                &run_id,
                "policy.grant_revoked",
                json!({"grant_id": grant_id}),
                None,
                None,
            )?;
        }
        transaction.commit()?;
        Ok(())
    }

    pub(crate) fn find_authorization(
        &self,
        scope: AuthorizationScope<'_>,
    ) -> Result<Option<AuthorizationRef>> {
        let connection = self.lock()?;
        let now = now_string();
        let grant: Option<String> = connection
            .query_row(
                "SELECT id FROM capability_grants
                 WHERE run_id = ?1 AND capability = ?2 AND resource_scope = ?3
                   AND revoked_at IS NULL AND expires_at > ?4
                 ORDER BY created_at DESC LIMIT 1",
                params![scope.run_id, scope.capability, scope.target_resource, now],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(id) = grant {
            return Ok(Some(AuthorizationRef { id }));
        }
        let approval: Option<String> = connection
            .query_row(
                "SELECT id FROM approvals
                 WHERE run_id = ?1 AND step_id = ?2 AND call_id = ?3 AND tool_id = ?4
                   AND target_resource = ?5 AND args_digest = ?6 AND status = 'allowed' AND expires_at > ?7
                 ORDER BY created_at DESC LIMIT 1",
                params![
                    scope.run_id,
                    scope.step_id,
                    scope.call_id,
                    scope.tool_id,
                    scope.target_resource,
                    scope.args_digest,
                    now
                ],
                |row| row.get(0),
            )
            .optional()?;
        Ok(approval.map(|id| AuthorizationRef { id }))
    }

    pub(crate) fn request_approval(&self, request: ApprovalRequest<'_>) -> Result<ApprovalPrompt> {
        let scope = request.scope;
        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        agent::validate_call(&transaction, scope.run_id, scope.call_id)?;
        let run = fetch_run(&transaction, scope.run_id)?
            .ok_or_else(|| RuntimeError::NotFound(format!("run {}", scope.run_id)))?;
        if run.status != RunStatus::Running && run.status != RunStatus::WaitingForApproval {
            return Err(RuntimeError::InvalidTransition(format!(
                "approval can be requested only while running, not {}",
                run.status.as_str()
            )));
        }
        let now = now_string();
        let existing: Option<(String, String)> = transaction
            .query_row(
                "SELECT id, expires_at FROM approvals
                 WHERE run_id = ?1 AND step_id = ?2 AND call_id = ?3 AND args_digest = ?4
                   AND status = 'requested' AND expires_at > ?5",
                params![
                    scope.run_id,
                    scope.step_id,
                    scope.call_id,
                    scope.args_digest,
                    now
                ],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        if let Some((approval_id, expires_at)) = existing {
            transaction.commit()?;
            return Ok(ApprovalPrompt {
                approval_id,
                expires_at,
            });
        }
        let resolved: Option<String> = transaction
            .query_row(
                "SELECT status FROM approvals WHERE run_id = ?1 AND step_id = ?2 AND call_id = ?3 AND args_digest = ?4",
                params![scope.run_id, scope.step_id, scope.call_id, scope.args_digest],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(status) = resolved {
            return Err(RuntimeError::Conflict(format!(
                "this exact call already has a {status} approval; use a new call ID for a new decision"
            )));
        }
        let approval_id = Uuid::new_v4().to_string();
        let expires_at = future_time(120);
        transaction.execute(
            "INSERT INTO approvals(id, run_id, step_id, call_id, tool_id, capability, target_resource,
             args_json, args_digest, status, created_at, expires_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'requested', ?10, ?11)",
            params![approval_id, scope.run_id, scope.step_id, scope.call_id, scope.tool_id, scope.capability, scope.target_resource, request.args_json, scope.args_digest, now, expires_at],
        )?;
        if run.status == RunStatus::Running {
            transaction.execute(
                "UPDATE runs SET status = 'waiting_for_approval', worker_id = NULL, updated_at = ?2 WHERE id = ?1",
                params![scope.run_id, now_string()],
            )?;
            transaction.execute(
                "DELETE FROM worker_leases WHERE run_id = ?1",
                [scope.run_id],
            )?;
        }
        append_event(
            &transaction,
            scope.run_id,
            "approval.requested",
            json!({"approval_id": approval_id, "tool_id": scope.tool_id, "target_resource": scope.target_resource, "args_digest": scope.args_digest, "preview": request.preview, "expires_at": expires_at}),
            None,
            None,
        )?;
        checkpoint_current(&transaction, scope.run_id)?;
        transaction.commit()?;
        Ok(ApprovalPrompt {
            approval_id,
            expires_at,
        })
    }

    pub fn decide_approval(&self, approval_id: &str, allow: bool) -> Result<String> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        let approval: Option<(String, String, String)> = transaction
            .query_row(
                "SELECT run_id, status, expires_at FROM approvals WHERE id = ?1",
                [approval_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;
        let (run_id, status, expires_at) =
            approval.ok_or_else(|| RuntimeError::NotFound(format!("approval {approval_id}")))?;
        if status == "allowed" && allow {
            transaction.commit()?;
            return Ok(status);
        }
        if status == "denied" && !allow {
            transaction.commit()?;
            return Ok(status);
        }
        if status != "requested" {
            return Err(RuntimeError::Conflict(format!(
                "approval is already {status}"
            )));
        }
        let now = now_string();
        let next = if expires_at <= now {
            "expired"
        } else if allow {
            "allowed"
        } else {
            "denied"
        };
        transaction.execute(
            "UPDATE approvals SET status = ?2, decided_at = ?3 WHERE id = ?1",
            params![approval_id, next, now],
        )?;
        append_event(
            &transaction,
            &run_id,
            "approval.decided",
            json!({"approval_id": approval_id, "decision": next}),
            None,
            None,
        )?;
        if next == "denied" {
            let run = fetch_run(&transaction, &run_id)?
                .ok_or_else(|| RuntimeError::Internal("approval run disappeared".into()))?;
            if run.status == RunStatus::WaitingForApproval {
                transaction.execute(
                    "UPDATE runs SET status = 'blocked', error = 'approval denied', updated_at = ?2 WHERE id = ?1",
                    params![run_id, now_string()],
                )?;
                append_event(
                    &transaction,
                    &run_id,
                    "run.blocked",
                    json!({"reason": "approval denied"}),
                    None,
                    None,
                )?;
                checkpoint_current(&transaction, &run_id)?;
            }
        }
        transaction.commit()?;
        Ok(next.to_string())
    }

    pub fn activate_approved_run(
        &self,
        run_id: &str,
        runtime_instance_id: &str,
    ) -> Result<RunRecord> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        let run = fetch_run(&transaction, run_id)?
            .ok_or_else(|| RuntimeError::NotFound(format!("run {run_id}")))?;
        if run.status == RunStatus::Running {
            transaction.commit()?;
            return Ok(run);
        }
        if run.status != RunStatus::WaitingForApproval {
            return Err(RuntimeError::InvalidTransition(format!(
                "cannot continue approval from {}",
                run.status.as_str()
            )));
        }
        let now = now_string();
        let approval_count: i64 = transaction.query_row(
            "SELECT COUNT(*) FROM approvals WHERE run_id = ?1 AND status = 'allowed' AND expires_at > ?2",
            params![run_id, now],
            |row| row.get(0),
        )?;
        if approval_count == 0 {
            return Err(RuntimeError::PermissionRequired(
                "no valid approval exists for this run".into(),
            ));
        }
        let fencing = acquire_lease(&transaction, &run, runtime_instance_id)?;
        transaction.execute(
            "UPDATE runs SET status = 'running', worker_id = ?2, fencing_token = ?3, updated_at = ?4 WHERE id = ?1",
            params![run_id, runtime_instance_id, fencing as i64, now],
        )?;
        append_event(
            &transaction,
            run_id,
            "run.approval_revalidated",
            json!({"fencing_token": fencing}),
            Some(runtime_instance_id),
            Some(fencing),
        )?;
        checkpoint_current(&transaction, run_id)?;
        let result = fetch_run(&transaction, run_id)?
            .ok_or_else(|| RuntimeError::Internal("approval run disappeared".into()))?;
        transaction.commit()?;
        Ok(result)
    }

    pub(crate) fn get_dispatch_by_key(
        &self,
        run_id: &str,
        step_id: &str,
        call_id: &str,
    ) -> Result<Option<StoredDispatch>> {
        let connection = self.lock()?;
        fetch_dispatch_by_key(&connection, run_id, step_id, call_id)
    }

    pub(crate) fn create_dispatch_intent(
        &self,
        input: NewDispatchIntent,
        runtime_instance_id: &str,
    ) -> Result<StoredDispatch> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        agent::validate_call(&transaction, &input.run_id, &input.call_id)?;
        let run = fetch_run(&transaction, &input.run_id)?
            .ok_or_else(|| RuntimeError::NotFound(format!("run {}", input.run_id)))?;
        if run.status != RunStatus::Running
            || run.worker_id.as_deref() != Some(runtime_instance_id)
            || run.fencing_token != input.fencing_token
        {
            return Err(RuntimeError::Conflict(
                "run is not owned by the current worker fence".into(),
            ));
        }
        if !authorization_is_valid(
            &transaction,
            &input.authorization_id,
            AuthorizationScope {
                run_id: &input.run_id,
                step_id: &input.step_id,
                call_id: &input.call_id,
                tool_id: &input.tool_id,
                capability: &input.capability,
                target_resource: &input.target_resource,
                args_digest: &input.args_digest,
            },
        )? {
            return Err(RuntimeError::PermissionRequired(
                "grant or approval changed before dispatch intent commit".into(),
            ));
        }
        let existing =
            fetch_dispatch_by_key(&transaction, &input.run_id, &input.step_id, &input.call_id)?;
        if let Some(existing) = existing {
            if existing.record.args_digest != input.args_digest
                || existing.record.tool_id != input.tool_id
                || existing.record.capability != input.capability
                || existing.record.target_resource != input.target_resource
            {
                return Err(RuntimeError::Conflict(
                    "call ID was reused with different action content".into(),
                ));
            }
            transaction.commit()?;
            return Ok(existing);
        }
        transaction.execute(
            "INSERT INTO dispatch_intents(dispatch_id, run_id, step_id, call_id, tool_id, capability, args_json, args_digest,
             target_resource, grant_or_approval_id, status, permit_id, permit_signature, permit_expires_at,
             fencing_token, idempotency_key, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 'authorized', ?11, ?12, ?13, ?14, ?15, ?16, ?16)",
            params![input.dispatch_id, input.run_id, input.step_id, input.call_id, input.tool_id, input.capability, input.args_json, input.args_digest, input.target_resource, input.authorization_id, input.permit_id, input.permit_signature, input.permit_expires_at, input.fencing_token as i64, input.idempotency_key, now_string()],
        )?;
        append_event(
            &transaction,
            &input.run_id,
            "dispatch.intent_committed",
            json!({"dispatch_id": input.dispatch_id, "step_id": input.step_id, "call_id": input.call_id, "tool_id": input.tool_id, "args_digest": input.args_digest, "target_resource": input.target_resource}),
            Some(runtime_instance_id),
            Some(input.fencing_token),
        )?;
        checkpoint_current(&transaction, &input.run_id)?;
        let stored =
            fetch_dispatch_by_key(&transaction, &input.run_id, &input.step_id, &input.call_id)?
                .ok_or_else(|| {
                    RuntimeError::Internal("committed dispatch intent could not be read".into())
                })?;
        transaction.commit()?;
        Ok(stored)
    }

    pub(crate) fn replace_authorized_permit(
        &self,
        replacement: PermitReplacement<'_>,
    ) -> Result<StoredDispatch> {
        let PermitReplacement {
            dispatch_id,
            authorization_id,
            permit_id,
            permit_signature,
            permit_expires_at,
            runtime_instance_id,
            fencing_token,
        } = replacement;
        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        let old = fetch_dispatch(&transaction, dispatch_id)?
            .ok_or_else(|| RuntimeError::NotFound(format!("dispatch {dispatch_id}")))?;
        if old.record.status != DispatchStatus::Authorized {
            return Err(RuntimeError::Conflict(
                "only an unclaimed intent can receive a replacement permit".into(),
            ));
        }
        let run = fetch_run(&transaction, &old.record.run_id)?
            .ok_or_else(|| RuntimeError::NotFound(format!("run {}", old.record.run_id)))?;
        if run.status != RunStatus::Running
            || run.worker_id.as_deref() != Some(runtime_instance_id)
            || run.fencing_token != fencing_token
        {
            return Err(RuntimeError::Conflict(
                "replacement permit requires a current active run fence".into(),
            ));
        }
        transaction.execute(
            "UPDATE dispatch_intents SET grant_or_approval_id = ?2, permit_id = ?3, permit_signature = ?4, permit_expires_at = ?5,
             permit_revoked_at = NULL, fencing_token = ?6, updated_at = ?7 WHERE dispatch_id = ?1 AND status = 'authorized'",
            params![dispatch_id, authorization_id, permit_id, permit_signature, permit_expires_at, fencing_token as i64, now_string()],
        )?;
        append_event(
            &transaction,
            &old.record.run_id,
            "dispatch.permit_reissued",
            json!({"dispatch_id": dispatch_id, "permit_id": permit_id, "fencing_token": fencing_token}),
            Some(runtime_instance_id),
            Some(fencing_token),
        )?;
        let updated = fetch_dispatch(&transaction, dispatch_id)?
            .ok_or_else(|| RuntimeError::Internal("reissued dispatch disappeared".into()))?;
        transaction.commit()?;
        Ok(updated)
    }

    pub(crate) fn claim_dispatch(
        &self,
        dispatch_id: &str,
        runtime_instance_id: &str,
        fencing_token: u64,
    ) -> Result<StoredDispatch> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        let intent = fetch_dispatch(&transaction, dispatch_id)?
            .ok_or_else(|| RuntimeError::NotFound(format!("dispatch {dispatch_id}")))?;
        if intent.record.status != DispatchStatus::Authorized {
            return Err(RuntimeError::Conflict(format!(
                "dispatch is already {}",
                intent.record.status.as_str()
            )));
        }
        let run = fetch_run(&transaction, &intent.record.run_id)?
            .ok_or_else(|| RuntimeError::NotFound(format!("run {}", intent.record.run_id)))?;
        if run.status != RunStatus::Running
            || run.worker_id.as_deref() != Some(runtime_instance_id)
            || run.fencing_token != fencing_token
            || intent.record.fencing_token != fencing_token
        {
            return Err(RuntimeError::Conflict(
                "dispatch claim failed worker state or fencing validation".into(),
            ));
        }
        if !authorization_is_valid(
            &transaction,
            &intent.record.grant_id,
            AuthorizationScope {
                run_id: &intent.record.run_id,
                step_id: &intent.record.step_id,
                call_id: &intent.record.call_id,
                tool_id: &intent.record.tool_id,
                capability: &intent.record.capability,
                target_resource: &intent.record.target_resource,
                args_digest: &intent.record.args_digest,
            },
        )? {
            return Err(RuntimeError::PermissionRequired(
                "grant or approval was revoked or expired before permit consumption".into(),
            ));
        }
        let lease: Option<(String, String, i64)> = transaction
            .query_row(
                "SELECT owner_id, expires_at, fencing_token FROM worker_leases WHERE run_id = ?1",
                [&intent.record.run_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;
        let Some((owner, expires_at, lease_fence)) = lease else {
            return Err(RuntimeError::Conflict("worker lease is missing".into()));
        };
        if owner != runtime_instance_id
            || expires_at <= now_string()
            || lease_fence as u64 != fencing_token
        {
            return Err(RuntimeError::Conflict("worker lease is stale".into()));
        }
        if intent.permit_revoked_at.is_some() || intent.permit_expires_at <= now_string() {
            return Err(RuntimeError::PermitInvalid);
        }
        let changed = transaction.execute(
            "UPDATE dispatch_intents SET status = 'dispatching', permit_consumed_at = ?2, updated_at = ?2
             WHERE dispatch_id = ?1 AND status = 'authorized' AND permit_consumed_at IS NULL AND permit_revoked_at IS NULL",
            params![dispatch_id, now_string()],
        )?;
        if changed != 1 {
            return Err(RuntimeError::Conflict(
                "single-use permit was already consumed".into(),
            ));
        }
        let budget_changed = transaction.execute(
            "UPDATE runs SET tool_budget_remaining = tool_budget_remaining - 1, updated_at = ?2
             WHERE id = ?1 AND tool_budget_remaining > 0",
            params![intent.record.run_id, now_string()],
        )?;
        if budget_changed != 1 {
            return Err(RuntimeError::BudgetExhausted);
        }
        append_event(
            &transaction,
            &intent.record.run_id,
            "dispatch.claimed",
            json!({"dispatch_id": dispatch_id}),
            Some(runtime_instance_id),
            Some(fencing_token),
        )?;
        append_event(
            &transaction,
            &intent.record.run_id,
            "permit.consumed",
            json!({"permit_id": intent.permit_id, "dispatch_id": dispatch_id}),
            Some(runtime_instance_id),
            Some(fencing_token),
        )?;
        let claimed = fetch_dispatch(&transaction, dispatch_id)?
            .ok_or_else(|| RuntimeError::Internal("claimed dispatch disappeared".into()))?;
        transaction.commit()?;
        Ok(claimed)
    }

    pub fn persist_dispatch_result(
        &self,
        dispatch_id: &str,
        outcome: DispatchStatus,
        effect_state: &str,
        output: Value,
    ) -> Result<DispatchResultRecord> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        let intent = fetch_dispatch(&transaction, dispatch_id)?
            .ok_or_else(|| RuntimeError::NotFound(format!("dispatch {dispatch_id}")))?;
        if !matches!(
            outcome,
            DispatchStatus::Completed
                | DispatchStatus::Failed
                | DispatchStatus::NotStarted
                | DispatchStatus::Unknown
        ) {
            return Err(RuntimeError::InvalidRequest(
                "invalid terminal dispatch outcome".into(),
            ));
        }
        if intent.record.status == DispatchStatus::Unknown {
            let existing = fetch_dispatch_result(&transaction, dispatch_id)?.ok_or_else(|| {
                RuntimeError::Internal("unknown dispatch is missing its result record".into())
            })?;
            if outcome == DispatchStatus::Unknown {
                transaction.commit()?;
                return Ok(existing);
            }
            let now = now_string();
            transaction.execute(
                "UPDATE dispatch_intents SET status = ?2, updated_at = ?3 WHERE dispatch_id = ?1 AND status = 'unknown'",
                params![dispatch_id, outcome.as_str(), now],
            )?;
            transaction.execute(
                "UPDATE dispatch_results SET outcome = ?2, effect_state = ?3, output_json = ?4, created_at = ?5 WHERE dispatch_id = ?1 AND outcome = 'unknown'",
                params![dispatch_id, outcome.as_str(), effect_state, serde_json::to_string(&output)?, now],
            )?;
            append_event(
                &transaction,
                &intent.record.run_id,
                "dispatch.unknown_reconciled",
                json!({"dispatch_id": dispatch_id, "outcome": outcome.as_str(), "effect_state": effect_state}),
                None,
                Some(intent.record.fencing_token),
            )?;
            checkpoint_current(&transaction, &intent.record.run_id)?;
            let result = fetch_dispatch_result(&transaction, dispatch_id)?
                .ok_or_else(|| RuntimeError::Internal("reconciled result disappeared".into()))?;
            transaction.commit()?;
            return Ok(result);
        }
        if intent.record.status != DispatchStatus::Dispatching {
            if let Some(existing) = fetch_dispatch_result(&transaction, dispatch_id)?
                && existing.outcome == outcome
            {
                transaction.commit()?;
                return Ok(existing);
            }
            return Err(RuntimeError::Conflict(
                "dispatch result arrived for an intent that is not dispatching".into(),
            ));
        }
        let now = now_string();
        transaction.execute(
            "UPDATE dispatch_intents SET status = ?2, updated_at = ?3 WHERE dispatch_id = ?1 AND status = 'dispatching'",
            params![dispatch_id, outcome.as_str(), now],
        )?;
        transaction.execute(
            "INSERT INTO dispatch_results(dispatch_id, outcome, effect_state, output_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![dispatch_id, outcome.as_str(), effect_state, serde_json::to_string(&output)?, now],
        )?;
        append_event(
            &transaction,
            &intent.record.run_id,
            "dispatch.result_persisted",
            json!({"dispatch_id": dispatch_id, "outcome": outcome.as_str(), "effect_state": effect_state}),
            None,
            Some(intent.record.fencing_token),
        )?;
        checkpoint_current(&transaction, &intent.record.run_id)?;
        let result = fetch_dispatch_result(&transaction, dispatch_id)?
            .ok_or_else(|| RuntimeError::Internal("persisted result disappeared".into()))?;
        transaction.commit()?;
        Ok(result)
    }

    pub(crate) fn list_reconcilable(&self) -> Result<Vec<StoredDispatch>> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT dispatch_id FROM dispatch_intents WHERE status IN ('dispatching','unknown') ORDER BY created_at",
        )?;
        let ids = statement
            .query_map([], |row| row.get::<_, String>(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        ids.iter()
            .map(|id| {
                fetch_dispatch(&connection, id)?.ok_or_else(|| {
                    RuntimeError::Internal("reconcilable dispatch disappeared".into())
                })
            })
            .collect()
    }

    pub fn get_dispatch_result(&self, dispatch_id: &str) -> Result<Option<DispatchResultRecord>> {
        let connection = self.lock()?;
        fetch_dispatch_result(&connection, dispatch_id)
    }
}

#[cfg(unix)]
fn open_database_connection(path: &Path) -> Result<Connection> {
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt};

    // Reserve new databases without following a path component. SQLite then
    // opens the same path with SQLITE_OPEN_NOFOLLOW as a second line of defense.
    let mut options = std::fs::OpenOptions::new();
    options
        .write(true)
        .create_new(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC);
    match options.open(path) {
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error.into()),
    }

    let metadata = std::fs::symlink_metadata(path)?;
    // SAFETY: geteuid has no preconditions and returns the current process UID.
    let current_uid = unsafe { libc::geteuid() };
    if !metadata.is_file() || metadata.file_type().is_symlink() || metadata.uid() != current_uid {
        return Err(RuntimeError::PermissionRequired(format!(
            "database {} has an unsafe owner or type",
            path.display()
        )));
    }
    Ok(Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_CREATE
            | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )?)
}

#[cfg(not(unix))]
fn open_database_connection(path: &Path) -> Result<Connection> {
    Ok(Connection::open(path)?)
}

fn now_string() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true)
}

fn future_time(seconds: u64) -> String {
    (Utc::now() + chrono::Duration::seconds(seconds as i64))
        .to_rfc3339_opts(SecondsFormat::Millis, true)
}

fn fetch_objective_by_request_id(
    connection: &Connection,
    request_id: &str,
) -> Result<Option<ObjectiveRecord>> {
    let id: Option<String> = connection
        .query_row(
            "SELECT id FROM objectives WHERE client_request_id = ?1",
            [request_id],
            |row| row.get(0),
        )
        .optional()?;
    match id {
        Some(id) => fetch_objective(connection, &id),
        None => Ok(None),
    }
}

fn fetch_objective(connection: &Connection, id: &str) -> Result<Option<ObjectiveRecord>> {
    let row: Option<ObjectiveRow> = connection
        .query_row(
            "SELECT id, owner_id, agent_id, request, success_conditions_json, status, current_run_id, created_at, updated_at
             FROM objectives WHERE id = ?1",
            [id],
            |row| {
                Ok((
                    row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?,
                    row.get(5)?, row.get(6)?, row.get(7)?, row.get(8)?,
                ))
            },
        )
        .optional()?;
    row.map(
        |(
            id,
            owner_id,
            agent_id,
            request,
            conditions,
            status,
            current_run_id,
            created_at,
            updated_at,
        )| {
            let status = match status.as_str() {
                "active" => ObjectiveStatus::Active,
                "completed" => ObjectiveStatus::Completed,
                "failed" => ObjectiveStatus::Failed,
                "cancelled" => ObjectiveStatus::Cancelled,
                other => {
                    return Err(RuntimeError::Internal(format!(
                        "invalid objective status {other}"
                    )));
                }
            };
            Ok(ObjectiveRecord {
                id,
                owner_id,
                agent_id,
                request,
                success_conditions: serde_json::from_str(&conditions)?,
                status,
                current_run_id,
                created_at,
                updated_at,
            })
        },
    )
    .transpose()
}

fn fetch_run(connection: &Connection, id: &str) -> Result<Option<RunRecord>> {
    let row: Option<RunRow> = connection
        .query_row(
            "SELECT id, objective_id, parent_run_id, status, created_at, updated_at, checkpoint_id, worker_id, fencing_token, background_authorized, paused_from, outcome, error
             FROM runs WHERE id = ?1",
            [id],
            |row| {
                Ok((
                    row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?,
                    row.get(6)?, row.get(7)?, row.get(8)?, row.get(9)?, row.get(10)?, row.get(11)?, row.get(12)?,
                ))
            },
        )
        .optional()?;
    row.map(
        |(
            id,
            objective_id,
            parent_run_id,
            status,
            created_at,
            updated_at,
            checkpoint_id,
            worker_id,
            fencing_token,
            background_authorized,
            paused_from,
            outcome,
            error,
        )| {
            let status = status
                .parse::<RunStatus>()
                .map_err(RuntimeError::Internal)?;
            let paused_from = paused_from
                .map(|value| value.parse::<RunStatus>().map_err(RuntimeError::Internal))
                .transpose()?;
            Ok(RunRecord {
                id,
                objective_id,
                parent_run_id,
                status,
                created_at,
                updated_at,
                checkpoint_id,
                worker_id,
                fencing_token: fencing_token as u64,
                background_authorized: background_authorized != 0,
                paused_from,
                outcome,
                error,
            })
        },
    )
    .transpose()
}

fn append_event(
    transaction: &Transaction<'_>,
    run_id: &str,
    event_type: &str,
    payload: Value,
    worker_id: Option<&str>,
    fencing_token: Option<u64>,
) -> Result<u64> {
    transaction.execute(
        "INSERT INTO run_events(run_id, event_type, occurred_at, payload_json, worker_id, fencing_token)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![run_id, event_type, now_string(), serde_json::to_string(&payload)?, worker_id, fencing_token.map(|v| v as i64)],
    )?;
    Ok(transaction.last_insert_rowid() as u64)
}

fn create_checkpoint(
    transaction: &Transaction<'_>,
    run_id: &str,
    last_event_sequence: u64,
    state: Value,
    budget: Value,
    unresolved: Value,
) -> Result<String> {
    let id = Uuid::new_v4().to_string();
    transaction.execute(
        "INSERT INTO checkpoints(id, run_id, schema_version, state_json, last_event_sequence, budget_json, unresolved_effects_json, created_at)
         VALUES (?1, ?2, 1, ?3, ?4, ?5, ?6, ?7)",
        params![id, run_id, serde_json::to_string(&state)?, last_event_sequence as i64, serde_json::to_string(&budget)?, serde_json::to_string(&unresolved)?, now_string()],
    )?;
    Ok(id)
}

fn checkpoint_current(transaction: &Transaction<'_>, run_id: &str) -> Result<()> {
    let run = fetch_run(transaction, run_id)?
        .ok_or_else(|| RuntimeError::NotFound(format!("run {run_id}")))?;
    let last_sequence: i64 = transaction.query_row(
        "SELECT COALESCE(MAX(sequence), 0) FROM run_events WHERE run_id = ?1",
        [run_id],
        |row| row.get(0),
    )?;
    let budget: i64 = transaction.query_row(
        "SELECT tool_budget_remaining FROM runs WHERE id = ?1",
        [run_id],
        |row| row.get(0),
    )?;
    let mut unresolved_statement = transaction.prepare(
        "SELECT dispatch_id FROM dispatch_intents WHERE run_id = ?1 AND status IN ('dispatching','unknown') ORDER BY created_at",
    )?;
    let unresolved: Vec<String> = unresolved_statement
        .query_map([run_id], |row| row.get(0))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    drop(unresolved_statement);
    let state = serde_json::to_value(&run)?;
    let checkpoint_id = create_checkpoint(
        transaction,
        run_id,
        last_sequence as u64,
        state,
        json!({"tool_calls_remaining": budget}),
        json!(unresolved),
    )?;
    transaction.execute(
        "UPDATE runs SET checkpoint_id = ?2 WHERE id = ?1",
        params![run_id, checkpoint_id],
    )?;
    Ok(())
}

fn acquire_lease(transaction: &Transaction<'_>, run: &RunRecord, owner: &str) -> Result<u64> {
    let now = now_string();
    let existing: Option<(String, String, i64)> = transaction
        .query_row(
            "SELECT owner_id, expires_at, fencing_token FROM worker_leases WHERE run_id = ?1",
            [&run.id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?;
    let fencing = match existing {
        Some((current_owner, expires_at, current_fence)) => {
            if current_owner != owner && expires_at > now {
                return Err(RuntimeError::Conflict("run has a live worker lease".into()));
            }
            (current_fence as u64)
                .max(run.fencing_token)
                .saturating_add(1)
        }
        None => run.fencing_token.saturating_add(1),
    };
    transaction.execute(
        "INSERT INTO worker_leases(run_id, owner_id, expires_at, fencing_token, acquired_at)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(run_id) DO UPDATE SET owner_id = excluded.owner_id, expires_at = excluded.expires_at,
             fencing_token = excluded.fencing_token, acquired_at = excluded.acquired_at",
        params![run.id, owner, future_time(60), fencing as i64, now],
    )?;
    Ok(fencing)
}

fn active_run_ids(connection: &Connection) -> Result<Vec<String>> {
    let mut statement = connection.prepare(
        "SELECT id FROM runs WHERE status IN ('queued','planning','ready','running','waiting_for_approval','retry_wait','verifying','needs_review','blocked','pausing','cancelling')",
    )?;
    Ok(statement
        .query_map([], |row| row.get(0))?
        .collect::<std::result::Result<Vec<_>, _>>()?)
}

fn active_background_run_ids(connection: &Connection) -> Result<Vec<String>> {
    let mut statement = connection.prepare(
        "SELECT id FROM runs WHERE background_authorized = 1 AND status IN ('queued','planning','ready','running','retry_wait','verifying','needs_review','blocked')",
    )?;
    Ok(statement
        .query_map([], |row| row.get(0))?
        .collect::<std::result::Result<Vec<_>, _>>()?)
}

fn active_background_dispatch_ids(connection: &Connection) -> Result<Vec<String>> {
    let mut statement = connection.prepare(
        "SELECT d.dispatch_id FROM dispatch_intents d JOIN runs r ON r.id = d.run_id
         WHERE r.background_authorized = 1 AND d.status = 'dispatching'
           AND r.status IN ('queued','planning','ready','running','retry_wait','verifying','needs_review','blocked')
         ORDER BY d.created_at",
    )?;
    Ok(statement
        .query_map([], |row| row.get(0))?
        .collect::<std::result::Result<Vec<_>, _>>()?)
}

fn dispatching_ids(connection: &Connection, run_id: Option<&str>) -> Result<Vec<String>> {
    let mut statement = connection.prepare(
        "SELECT dispatch_id FROM dispatch_intents
         WHERE status = 'dispatching' AND (?1 IS NULL OR run_id = ?1)
         ORDER BY created_at",
    )?;
    Ok(statement
        .query_map([run_id], |row| row.get(0))?
        .collect::<std::result::Result<Vec<_>, _>>()?)
}

fn pause_run_transaction(
    transaction: &Transaction<'_>,
    run_id: &str,
    final_event: &str,
    payload: Value,
) -> Result<()> {
    let run = fetch_run(transaction, run_id)?
        .ok_or_else(|| RuntimeError::NotFound(format!("run {run_id}")))?;
    if run.status == RunStatus::Paused {
        return Ok(());
    }
    let previous_status = if run.status == RunStatus::Pausing {
        run.paused_from.clone().unwrap_or(RunStatus::Running)
    } else {
        run.status.clone()
    };
    if run.status != RunStatus::Pausing && !run.status.can_pause() {
        return Err(RuntimeError::InvalidTransition(format!(
            "{} cannot be paused",
            run.status.as_str()
        )));
    }
    let now = now_string();
    if run.status != RunStatus::Pausing {
        transaction.execute(
            "UPDATE runs SET status = 'pausing', paused_from = ?2, fencing_token = fencing_token + 1,
             worker_id = NULL, updated_at = ?3 WHERE id = ?1",
            params![run_id, previous_status.as_str(), now],
        )?;
    }
    transaction.execute(
        "UPDATE dispatch_intents SET permit_revoked_at = ?2, updated_at = ?2 WHERE run_id = ?1 AND status = 'authorized'",
        params![run_id, now],
    )?;
    append_event(
        transaction,
        run_id,
        "run.pausing",
        json!({"previous_status": previous_status.as_str()}),
        None,
        Some(run.fencing_token.saturating_add(1)),
    )?;
    mark_dispatching_unknown(transaction, run_id, "interrupted while pausing")?;
    transaction.execute("DELETE FROM worker_leases WHERE run_id = ?1", [run_id])?;
    transaction.execute(
        "UPDATE runs SET status = 'paused', updated_at = ?2 WHERE id = ?1",
        params![run_id, now_string()],
    )?;
    append_event(transaction, run_id, final_event, payload, None, None)?;
    checkpoint_current(transaction, run_id)?;
    Ok(())
}

fn transition_to_blocked(transaction: &Transaction<'_>, run_id: &str, reason: &str) -> Result<()> {
    let run = fetch_run(transaction, run_id)?
        .ok_or_else(|| RuntimeError::NotFound(format!("run {run_id}")))?;
    if run.status == RunStatus::Blocked {
        return Ok(());
    }
    if !run.status.can_transition_to(&RunStatus::Blocked) {
        return Err(RuntimeError::InvalidTransition(format!(
            "{} cannot transition to blocked",
            run.status.as_str()
        )));
    }
    transaction.execute(
        "UPDATE runs SET status = 'blocked', error = ?2, worker_id = NULL, updated_at = ?3 WHERE id = ?1",
        params![run_id, reason, now_string()],
    )?;
    transaction.execute("DELETE FROM worker_leases WHERE run_id = ?1", [run_id])?;
    append_event(
        transaction,
        run_id,
        "run.blocked",
        json!({"reason": reason}),
        None,
        None,
    )?;
    checkpoint_current(transaction, run_id)?;
    Ok(())
}

fn transition_to_review(transaction: &Transaction<'_>, run_id: &str, reason: &str) -> Result<()> {
    let run = fetch_run(transaction, run_id)?
        .ok_or_else(|| RuntimeError::NotFound(format!("run {run_id}")))?;
    if run.status == RunStatus::NeedsReview {
        return Ok(());
    }
    if !run.status.can_transition_to(&RunStatus::NeedsReview) {
        return Err(RuntimeError::InvalidTransition(format!(
            "{} cannot transition to needs_review",
            run.status.as_str()
        )));
    }
    transaction.execute(
        "UPDATE runs SET status = 'needs_review', error = ?2, worker_id = NULL, updated_at = ?3 WHERE id = ?1",
        params![run_id, reason, now_string()],
    )?;
    transaction.execute("DELETE FROM worker_leases WHERE run_id = ?1", [run_id])?;
    append_event(
        transaction,
        run_id,
        "run.needs_review",
        json!({"reason": reason}),
        None,
        None,
    )?;
    checkpoint_current(transaction, run_id)?;
    Ok(())
}

fn authorized_intents_remain_valid(transaction: &Transaction<'_>, run_id: &str) -> Result<bool> {
    let mut statement = transaction.prepare(
        "SELECT grant_or_approval_id, step_id, call_id, tool_id, capability, target_resource, args_digest
         FROM dispatch_intents WHERE run_id = ?1 AND status = 'authorized'",
    )?;
    let authorizations = statement
        .query_map([run_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, String>(6)?,
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    drop(statement);
    for (authorization_id, step_id, call_id, tool_id, capability, target, digest) in authorizations
    {
        if !authorization_is_valid(
            transaction,
            &authorization_id,
            AuthorizationScope {
                run_id,
                step_id: &step_id,
                call_id: &call_id,
                tool_id: &tool_id,
                capability: &capability,
                target_resource: &target,
                args_digest: &digest,
            },
        )? {
            return Ok(false);
        }
    }
    Ok(true)
}

fn authorization_is_valid(
    connection: &Connection,
    authorization_id: &str,
    scope: AuthorizationScope<'_>,
) -> Result<bool> {
    let now = now_string();
    let grant: bool = connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM capability_grants WHERE id = ?1 AND run_id = ?2
          AND capability = ?3 AND resource_scope = ?4 AND revoked_at IS NULL AND expires_at > ?5)",
        params![
            authorization_id,
            scope.run_id,
            scope.capability,
            scope.target_resource,
            now
        ],
        |row| row.get(0),
    )?;
    if grant {
        return Ok(true);
    }
    let approval: bool = connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM approvals WHERE id = ?1 AND run_id = ?2 AND step_id = ?3
          AND call_id = ?4 AND tool_id = ?5 AND capability = ?6 AND target_resource = ?7
          AND args_digest = ?8 AND status = 'allowed' AND expires_at > ?9)",
        params![
            authorization_id,
            scope.run_id,
            scope.step_id,
            scope.call_id,
            scope.tool_id,
            scope.capability,
            scope.target_resource,
            scope.args_digest,
            now
        ],
        |row| row.get(0),
    )?;
    Ok(approval)
}

fn fetch_dispatch_by_key(
    connection: &Connection,
    run_id: &str,
    step_id: &str,
    call_id: &str,
) -> Result<Option<StoredDispatch>> {
    let id: Option<String> = connection
        .query_row(
            "SELECT dispatch_id FROM dispatch_intents WHERE run_id = ?1 AND step_id = ?2 AND call_id = ?3",
            params![run_id, step_id, call_id],
            |row| row.get(0),
        )
        .optional()?;
    match id {
        Some(id) => fetch_dispatch(connection, &id),
        None => Ok(None),
    }
}

fn fetch_dispatch(connection: &Connection, id: &str) -> Result<Option<StoredDispatch>> {
    let row: Option<DispatchRow> = connection
        .query_row(
            "SELECT dispatch_id, run_id, step_id, call_id, tool_id, capability, args_digest,
                    target_resource, grant_or_approval_id, status, permit_id, permit_signature,
                    permit_expires_at, permit_revoked_at, fencing_token, idempotency_key, created_at
             FROM dispatch_intents WHERE dispatch_id = ?1",
            [id],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                    row.get(6)?,
                    row.get(7)?,
                    row.get(8)?,
                    row.get(9)?,
                    row.get(10)?,
                    row.get(11)?,
                    row.get(12)?,
                    row.get(13)?,
                    row.get(14)?,
                    row.get(15)?,
                    row.get(16)?,
                ))
            },
        )
        .optional()?;
    row.map(
        |(
            dispatch_id,
            run_id,
            step_id,
            call_id,
            tool_id,
            capability,
            args_digest,
            target_resource,
            grant_id,
            status,
            permit_id,
            permit_signature,
            permit_expires_at,
            permit_revoked_at,
            fencing_token,
            idempotency_key,
            created_at,
        )| {
            let status = status
                .parse::<DispatchStatus>()
                .map_err(RuntimeError::Internal)?;
            let updated_at: String = connection.query_row(
                "SELECT updated_at FROM dispatch_intents WHERE dispatch_id = ?1",
                [&dispatch_id],
                |row| row.get(0),
            )?;
            Ok(StoredDispatch {
                record: DispatchIntentRecord {
                    dispatch_id,
                    run_id,
                    step_id,
                    call_id,
                    tool_id,
                    capability,
                    args_digest,
                    target_resource,
                    grant_id,
                    status,
                    fencing_token: fencing_token as u64,
                    idempotency_key,
                    created_at,
                    updated_at,
                },
                permit_id,
                permit_signature,
                permit_expires_at,
                permit_revoked_at,
            })
        },
    )
    .transpose()
}

fn fetch_dispatch_result(
    connection: &Connection,
    id: &str,
) -> Result<Option<DispatchResultRecord>> {
    let row: Option<(String, String, String, String, String)> = connection
        .query_row(
            "SELECT dispatch_id, outcome, effect_state, output_json, created_at
             FROM dispatch_results WHERE dispatch_id = ?1",
            [id],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            },
        )
        .optional()?;
    row.map(|(dispatch_id, outcome, effect_state, output, created_at)| {
        Ok(DispatchResultRecord {
            dispatch_id,
            outcome: outcome
                .parse::<DispatchStatus>()
                .map_err(RuntimeError::Internal)?,
            effect_state,
            output: serde_json::from_str(&output)?,
            created_at,
        })
    })
    .transpose()
}

fn mark_dispatching_unknown(
    transaction: &Transaction<'_>,
    run_id: &str,
    reason: &str,
) -> Result<()> {
    let mut statement = transaction.prepare(
        "SELECT dispatch_id FROM dispatch_intents WHERE run_id = ?1 AND status = 'dispatching'",
    )?;
    let dispatches: Vec<String> = statement
        .query_map([run_id], |row| row.get(0))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    drop(statement);
    for dispatch_id in dispatches {
        let output = json!({"reason": reason});
        let now = now_string();
        transaction.execute(
            "UPDATE dispatch_intents SET status = 'unknown', updated_at = ?2 WHERE dispatch_id = ?1 AND status = 'dispatching'",
            params![dispatch_id, now],
        )?;
        transaction.execute(
            "INSERT OR IGNORE INTO dispatch_results(dispatch_id, outcome, effect_state, output_json, created_at)
             VALUES (?1, 'unknown', 'unknown', ?2, ?3)",
            params![dispatch_id, serde_json::to_string(&output)?, now],
        )?;
        append_event(
            transaction,
            run_id,
            "dispatch.effect_unknown",
            json!({"dispatch_id": dispatch_id, "reason": reason}),
            None,
            None,
        )?;
    }
    Ok(())
}

fn update_objective_status(
    transaction: &Transaction<'_>,
    run_id: &str,
    status: &str,
) -> Result<()> {
    transaction.execute(
        "UPDATE objectives SET status = ?2, updated_at = ?3 WHERE id = (SELECT objective_id FROM runs WHERE id = ?1)",
        params![run_id, status, now_string()],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::policy::{PermitClaims, PermitSigner};

    fn private_store_dir() -> tempfile::TempDir {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;

            tempfile::Builder::new()
                .permissions(std::fs::Permissions::from_mode(0o700))
                .tempdir()
                .unwrap()
        }
        #[cfg(not(unix))]
        {
            tempfile::tempdir().unwrap()
        }
    }

    #[cfg(unix)]
    #[test]
    fn sqlite_database_symlink_is_rejected_without_modifying_its_target() {
        use std::os::unix::fs::symlink;

        let directory = private_store_dir();
        let target = directory.path().join("actual.sqlite3");
        drop(Store::open(&target).unwrap());
        let before = std::fs::read(&target).unwrap();
        let link = directory.path().join("state.sqlite3");
        symlink(&target, &link).unwrap();

        assert!(matches!(
            Store::open(&link),
            Err(RuntimeError::PermissionRequired(_))
        ));
        assert_eq!(std::fs::read(&target).unwrap(), before);
    }

    struct StartedRun {
        _directory: tempfile::TempDir,
        store: Store,
        run_id: String,
        owner: String,
        fencing_token: u64,
        grant_id: String,
    }

    fn started_run() -> StartedRun {
        let directory = private_store_dir();
        let store = Store::open(directory.path().join("state.sqlite3")).unwrap();
        let (_, run) = store
            .create_objective(NewObjective {
                client_request_id: "create-test".into(),
                owner_id: "local-user".into(),
                agent_id: "agent-default".into(),
                request: "Write a marker".into(),
                success_conditions: vec!["Marker exists".into()],
                background_authorized: false,
            })
            .unwrap();
        let owner = "worker-one".to_string();
        let running = store.start_run(&run.id, &owner).unwrap();
        let target = format!("artifact:{}", run.id);
        let (grant_id, _) = store
            .grant_capability(&run.id, "demo.artifact.write", &target, 600)
            .unwrap();
        StartedRun {
            _directory: directory,
            store,
            run_id: run.id,
            owner,
            fencing_token: running.fencing_token,
            grant_id,
        }
    }

    fn intent(
        run_id: &str,
        fencing_token: u64,
        authorization_id: &str,
        signer: &PermitSigner,
    ) -> NewDispatchIntent {
        let dispatch_id = Uuid::new_v4().to_string();
        let target_resource = format!("artifact:{run_id}");
        let args_json = r#"{"message":"controlled marker"}"#.to_string();
        let args_digest = "stable-digest".to_string();
        let claims = PermitClaims {
            permit_id: Uuid::new_v4().to_string(),
            dispatch_id: dispatch_id.clone(),
            run_id: run_id.into(),
            step_id: "step-1".into(),
            call_id: "call-1".into(),
            tool_id: "demo.write_marker".into(),
            capability: "demo.artifact.write".into(),
            target_resource: target_resource.clone(),
            args_digest: args_digest.clone(),
            authorization_id: authorization_id.into(),
            fencing_token,
            idempotency_key: dispatch_id.clone(),
            expires_at: future_time(60),
        };
        let permit = signer.issue(claims).unwrap();
        NewDispatchIntent {
            dispatch_id: dispatch_id.clone(),
            run_id: run_id.into(),
            step_id: "step-1".into(),
            call_id: "call-1".into(),
            tool_id: "demo.write_marker".into(),
            capability: "demo.artifact.write".into(),
            args_json,
            args_digest,
            target_resource,
            authorization_id: authorization_id.into(),
            permit_id: permit.claims.permit_id,
            permit_signature: permit.signature,
            permit_expires_at: permit.claims.expires_at,
            fencing_token,
            idempotency_key: dispatch_id,
        }
    }

    #[test]
    fn migrations_and_objective_state_survive_store_reopen() {
        let directory = private_store_dir();
        let database = directory.path().join("state.sqlite3");
        let objective_id;
        let run_id;
        {
            let store = Store::open(&database).unwrap();
            assert_eq!(store.schema_version().unwrap(), DATABASE_SCHEMA_VERSION);
            let (objective, run) = store
                .create_objective(NewObjective {
                    client_request_id: "durable-create".into(),
                    owner_id: "local-user".into(),
                    agent_id: "agent-default".into(),
                    request: "Persist a durable objective".into(),
                    success_conditions: vec!["It survives restart".into()],
                    background_authorized: false,
                })
                .unwrap();
            objective_id = objective.id;
            run_id = run.id;
        }
        let reopened = Store::open(&database).unwrap();
        assert_eq!(
            reopened
                .get_objective(&objective_id)
                .unwrap()
                .unwrap()
                .request,
            "Persist a durable objective"
        );
        assert_eq!(
            reopened.get_run(&run_id).unwrap().unwrap().status,
            RunStatus::Queued
        );
    }

    #[test]
    fn cancellation_is_terminal_and_cannot_be_resumed() {
        let setup = started_run();
        let paused = setup.store.pause_run(&setup.run_id).unwrap();
        assert_eq!(paused.status, RunStatus::Paused);
        let cancelled = setup.store.cancel_run(&setup.run_id).unwrap();
        assert_eq!(cancelled.status, RunStatus::Cancelled);
        assert!(setup.store.resume_run(&setup.run_id, "worker-two").is_err());
        assert_eq!(
            setup.store.cancel_run(&setup.run_id).unwrap().status,
            RunStatus::Cancelled
        );
    }

    #[test]
    fn dispatch_permit_is_single_use_and_stale_worker_is_fenced() {
        let setup = started_run();
        let signer = PermitSigner::new(vec![31; 32]).unwrap();
        let input = intent(&setup.run_id, setup.fencing_token, &setup.grant_id, &signer);
        let dispatch_id = input.dispatch_id.clone();
        let stored = setup
            .store
            .create_dispatch_intent(input, &setup.owner)
            .unwrap();
        assert_eq!(stored.record.status, DispatchStatus::Authorized);
        assert!(
            setup
                .store
                .claim_dispatch(&dispatch_id, "stale-worker", setup.fencing_token)
                .is_err()
        );
        assert_eq!(
            setup
                .store
                .get_dispatch_by_key(&setup.run_id, "step-1", "call-1")
                .unwrap()
                .unwrap()
                .record
                .status,
            DispatchStatus::Authorized
        );

        let claimed = setup
            .store
            .claim_dispatch(&dispatch_id, &setup.owner, setup.fencing_token)
            .unwrap();
        assert_eq!(claimed.record.status, DispatchStatus::Dispatching);
        assert!(
            setup
                .store
                .claim_dispatch(&dispatch_id, &setup.owner, setup.fencing_token)
                .is_err()
        );
        let result = setup
            .store
            .persist_dispatch_result(
                &dispatch_id,
                DispatchStatus::Unknown,
                "unknown",
                json!({"reason": "simulated interruption after dispatch claim"}),
            )
            .unwrap();
        assert_eq!(result.outcome, DispatchStatus::Unknown);
        setup.store.pause_run(&setup.run_id).unwrap();
        let resumed = setup.store.resume_run(&setup.run_id, "worker-two").unwrap();
        assert_eq!(resumed.status, RunStatus::NeedsReview);
        assert_eq!(
            setup
                .store
                .get_dispatch_result(&dispatch_id)
                .unwrap()
                .unwrap()
                .effect_state,
            "unknown"
        );
    }

    #[test]
    fn definitive_reconciliation_can_resolve_unknown_without_reissuing_permit() {
        let setup = started_run();
        let signer = PermitSigner::new(vec![53; 32]).unwrap();
        let input = intent(&setup.run_id, setup.fencing_token, &setup.grant_id, &signer);
        let dispatch_id = input.dispatch_id.clone();
        setup
            .store
            .create_dispatch_intent(input, &setup.owner)
            .unwrap();
        setup
            .store
            .claim_dispatch(&dispatch_id, &setup.owner, setup.fencing_token)
            .unwrap();
        setup
            .store
            .persist_dispatch_result(
                &dispatch_id,
                DispatchStatus::Unknown,
                "unknown",
                json!({"reason": "interrupt raced with result persistence"}),
            )
            .unwrap();
        assert!(
            setup
                .store
                .list_reconcilable()
                .unwrap()
                .iter()
                .any(|intent| intent.record.dispatch_id == dispatch_id)
        );

        let reconciled = setup
            .store
            .persist_dispatch_result(
                &dispatch_id,
                DispatchStatus::Completed,
                "confirmed",
                json!({"test_artifact": "persisted"}),
            )
            .unwrap();
        assert_eq!(reconciled.outcome, DispatchStatus::Completed);
        let stored = setup
            .store
            .get_dispatch_by_key(&setup.run_id, "step-1", "call-1")
            .unwrap()
            .unwrap();
        assert_eq!(stored.record.status, DispatchStatus::Completed);
        assert_eq!(
            setup
                .store
                .get_dispatch_result(&dispatch_id)
                .unwrap()
                .unwrap()
                .output["test_artifact"],
            "persisted"
        );
    }

    #[test]
    fn current_fence_reissues_authorized_intent_after_pause() {
        let setup = started_run();
        let signer = PermitSigner::new(vec![41; 32]).unwrap();
        let input = intent(&setup.run_id, setup.fencing_token, &setup.grant_id, &signer);
        let dispatch_id = input.dispatch_id.clone();
        setup
            .store
            .create_dispatch_intent(input, &setup.owner)
            .unwrap();
        setup.store.pause_run(&setup.run_id).unwrap();
        let resumed = setup.store.resume_run(&setup.run_id, "worker-two").unwrap();
        assert!(resumed.fencing_token > setup.fencing_token);
        assert!(
            setup
                .store
                .claim_dispatch(&dispatch_id, &setup.owner, setup.fencing_token)
                .is_err()
        );

        let refreshed = intent(
            &setup.run_id,
            resumed.fencing_token,
            &setup.grant_id,
            &signer,
        );
        let permit = signer
            .issue(PermitClaims {
                permit_id: refreshed.permit_id.clone(),
                dispatch_id: dispatch_id.clone(),
                run_id: setup.run_id.clone(),
                step_id: "step-1".into(),
                call_id: "call-1".into(),
                tool_id: "demo.write_marker".into(),
                capability: "demo.artifact.write".into(),
                target_resource: format!("artifact:{}", setup.run_id),
                args_digest: "stable-digest".into(),
                authorization_id: setup.grant_id.clone(),
                fencing_token: resumed.fencing_token,
                idempotency_key: dispatch_id.clone(),
                expires_at: future_time(60),
            })
            .unwrap();
        setup
            .store
            .replace_authorized_permit(PermitReplacement {
                dispatch_id: &dispatch_id,
                authorization_id: &setup.grant_id,
                permit_id: &permit.claims.permit_id,
                permit_signature: &permit.signature,
                permit_expires_at: &permit.claims.expires_at,
                runtime_instance_id: "worker-two",
                fencing_token: resumed.fencing_token,
            })
            .unwrap();
        let claimed = setup
            .store
            .claim_dispatch(&dispatch_id, "worker-two", resumed.fencing_token)
            .unwrap();
        assert_eq!(claimed.record.status, DispatchStatus::Dispatching);
    }
}
