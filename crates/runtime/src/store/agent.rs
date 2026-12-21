use super::*;
use crate::runtime::agent::State;

pub(super) fn managed(db: &Connection, id: &str) -> Result<bool> {
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM agent_runs WHERE run_id=?1)",
        [id],
        |r| r.get(0),
    )?)
}

// Serialize enrollment against concurrent manual approval/dispatch requests.
pub(super) fn validate_call(db: &Connection, run_id: &str, call_id: &str) -> Result<()> {
    let allowed: bool = db.query_row(
        "SELECT NOT EXISTS(SELECT 1 FROM agent_runs WHERE run_id=?1
         AND (finished=1 OR json_extract(state_json,'$.pending.id') IS NOT ?2))",
        params![run_id, call_id],
        |row| row.get(0),
    )?;
    if !allowed {
        return Err(RuntimeError::Conflict(
            "call is outside the pending agent decision".into(),
        ));
    }
    Ok(())
}

pub(super) fn checkpoint(
    tx: &Transaction,
    worker: &RunRecord,
    state: &State,
    event: &str,
    payload: Value,
    finished: bool,
) -> Result<()> {
    let changed = tx.execute(
        "UPDATE agent_runs SET state_json=?1,finished=?2 WHERE run_id=?3 AND finished=0
         AND EXISTS(SELECT 1 FROM runs WHERE id=?3 AND status='running'
                    AND worker_id=?4 AND fencing_token=?5)",
        params![
            serde_json::to_string(state)?,
            finished,
            worker.id,
            worker.worker_id,
            worker.fencing_token as i64
        ],
    )?;
    if changed != 1 {
        return Err(RuntimeError::Conflict("agent lease lost".into()));
    }
    append_event(
        tx,
        &worker.id,
        event,
        payload,
        worker.worker_id.as_deref(),
        Some(worker.fencing_token),
    )?;
    Ok(())
}

impl Store {
    pub(crate) fn agent_managed(&self, id: &str) -> Result<bool> {
        let db = self.lock()?;
        managed(&db, id)
    }

    pub(crate) fn register_agent(&self, worker: &RunRecord, state: &State) -> Result<()> {
        let mut db = self.lock()?;
        let tx = db.transaction()?;
        if managed(&tx, &worker.id)? {
            return Err(RuntimeError::Conflict("agent already enabled".into()));
        }
        let started: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM dispatch_intents WHERE run_id=?1)
             OR EXISTS(SELECT 1 FROM approvals WHERE run_id=?1)",
            [&worker.id],
            |row| row.get(0),
        )?;
        if started {
            return Err(RuntimeError::Conflict(
                "enable intelligence before manual dispatch".into(),
            ));
        }
        tx.execute(
            "INSERT INTO agent_runs(run_id,state_json) VALUES(?1,?2)",
            params![worker.id, serde_json::to_string(state)?],
        )?;
        checkpoint(
            &tx,
            worker,
            state,
            "agent.enabled",
            json!({"limits":state.limits}),
            false,
        )?;
        tx.commit()?;
        Ok(())
    }

    pub(crate) fn ready_agents(&self) -> Result<Vec<String>> {
        let mut db = self.lock()?;
        let mut query = db.prepare(
            "SELECT a.run_id FROM agent_runs a JOIN runs r ON r.id=a.run_id
             JOIN approvals p ON p.run_id=r.id AND p.call_id=json_extract(a.state_json,'$.pending.id')
             WHERE r.status='waiting_for_approval' AND a.finished=0
             AND (json_extract(a.state_json,'$.deadline')<=?1 OR p.expires_at<=?2)",
        )?;
        let expired = query
            .query_map(
                params![Utc::now().timestamp_millis(), now_string()],
                |row| row.get::<_, String>(0),
            )?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        drop(query);
        for id in expired {
            let tx = db.transaction()?;
            transition_to_blocked(&tx, &id, "agent approval or execution deadline expired")?;
            tx.execute("UPDATE agent_runs SET finished=1 WHERE run_id=?1", [&id])?;
            tx.commit()?;
        }
        let mut query = db.prepare(
            "SELECT a.run_id FROM agent_runs a JOIN runs r ON r.id=a.run_id
            WHERE a.finished=0 AND (r.status='running' OR (r.status='waiting_for_approval'
            AND EXISTS(SELECT 1 FROM approvals p WHERE p.run_id=a.run_id AND p.status='allowed'
            AND p.call_id=json_extract(a.state_json,'$.pending.id') AND p.expires_at>?1)))
            ORDER BY r.updated_at LIMIT 16",
        )?;
        Ok(query
            .query_map([now_string()], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn agent_state(&self, id: &str) -> Result<State> {
        let db = self.lock()?;
        let raw: String = db.query_row(
            "SELECT state_json FROM agent_runs WHERE run_id=?1",
            [id],
            |r| r.get(0),
        )?;
        Ok(serde_json::from_str(&raw)?)
    }

    pub(crate) fn record_agent(
        &self,
        worker: &RunRecord,
        state: &State,
        event: &str,
        payload: Value,
    ) -> Result<()> {
        let mut db = self.lock()?;
        let tx = db.transaction()?;
        let blocked = state.summary.is_some();
        checkpoint(&tx, worker, state, event, payload, blocked)?;
        if let Some(reason) = &state.summary {
            transition_to_blocked(&tx, &worker.id, reason)?;
        }
        tx.commit()?;
        Ok(())
    }
}
