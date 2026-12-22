use super::{Store, now_string};
use crate::error::{Result, RuntimeError};
use rusqlite::{Connection, OptionalExtension, Row, params, types::Type};
use serde::de::DeserializeOwned;
use tasselbot_protocol::{
    ConversationCursor, ConversationObjectiveLink, ConversationRecord, MessageAttribution,
    MessagePart, MessageRecord, MessageStatus, RepeatMode, TeammateProfile, TeammateRecord,
};
use uuid::Uuid;

const TEAMMATE_SELECT: &str = "SELECT t.id, t.name, t.description, t.avatar, t.role,
    t.instructions, t.marker_enabled, t.archived,
    EXISTS(SELECT 1 FROM conversations c JOIN conversation_messages m ON m.conversation_id = c.id
           WHERE c.teammate_id = t.id AND m.status = 'streaming'),
    (SELECT count(*) FROM objectives o WHERE o.agent_id = t.id AND o.status = 'active')
    FROM teammates t";
const MESSAGE_COLUMNS: &str = "id, conversation_id, position, role, parts_json, status,
    input_id, replaces_id, revision, attribution_json, error, created_at";
const CONVERSATION_COLUMNS: &str = "id, teammate_id, title, archived, updated_at";
const PAGE_ROWS: usize = 32;

fn read_teammate(row: &Row<'_>) -> rusqlite::Result<TeammateRecord> {
    Ok(TeammateRecord {
        id: row.get(0)?,
        profile: TeammateProfile {
            name: row.get(1)?,
            description: row.get(2)?,
            avatar: row.get(3)?,
            role: row.get(4)?,
            instructions: row.get(5)?,
            marker_enabled: row.get(6)?,
        },
        archived: row.get(7)?,
        generating: row.get(8)?,
        active_objectives: row.get(9)?,
    })
}

fn read_conversation(row: &Row<'_>) -> rusqlite::Result<ConversationRecord> {
    Ok(ConversationRecord {
        id: row.get(0)?,
        teammate_id: row.get(1)?,
        title: row.get(2)?,
        archived: row.get(3)?,
        updated_at: row.get(4)?,
    })
}

fn decode<T: DeserializeOwned>(index: usize, json: &str) -> rusqlite::Result<T> {
    serde_json::from_str(json).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(index, Type::Text, Box::new(error))
    })
}

fn read_message(row: &Row<'_>) -> rusqlite::Result<MessageRecord> {
    let role: String = row.get(3)?;
    let status: String = row.get(5)?;
    let parts: String = row.get(4)?;
    let attribution: Option<String> = row.get(9)?;
    Ok(MessageRecord {
        id: row.get(0)?,
        conversation_id: row.get(1)?,
        position: row.get::<_, i64>(2)? as u64,
        role: decode(3, &format!("\"{role}\""))?,
        parts: decode(4, &parts)?,
        status: decode(5, &format!("\"{status}\""))?,
        input_id: row.get(6)?,
        replaces_id: row.get(7)?,
        revision: row.get::<_, i64>(8)? as u64,
        attribution: attribution
            .as_deref()
            .map(|json| decode(9, json))
            .transpose()?,
        error: row.get(10)?,
        created_at: row.get(11)?,
    })
}

pub(super) fn conversation_on(db: &Connection, id: &str) -> Result<ConversationRecord> {
    db.query_row(
        &format!("SELECT {CONVERSATION_COLUMNS} FROM conversations WHERE id = ?1"),
        [id],
        read_conversation,
    )
    .optional()?
    .ok_or_else(|| RuntimeError::NotFound("conversation".into()))
}

pub(super) fn teammate_on(db: &Connection, id: &str) -> Result<TeammateRecord> {
    db.query_row(
        &format!("{TEAMMATE_SELECT} WHERE t.id = ?1"),
        [id],
        read_teammate,
    )
    .optional()?
    .ok_or_else(|| RuntimeError::NotFound("teammate".into()))
}

fn message_on(db: &Connection, id: &str) -> Result<Option<MessageRecord>> {
    Ok(db
        .query_row(
            &format!("SELECT {MESSAGE_COLUMNS} FROM conversation_messages WHERE id = ?1"),
            [id],
            read_message,
        )
        .optional()?)
}

fn ensure_idle(db: &Connection, conversation: &str) -> Result<()> {
    let active: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM conversation_messages WHERE conversation_id = ?1 AND status = 'streaming')",
        [conversation],
        |row| row.get(0),
    )?;
    if active {
        return Err(RuntimeError::Conflict(
            "Stop the active response first.".into(),
        ));
    }
    Ok(())
}

pub(crate) enum GenerationInput<'a> {
    Send {
        id: &'a str,
        parts: &'a [MessagePart],
    },
    Repeat {
        attempt: &'a MessageRecord,
        mode: RepeatMode,
    },
}

impl Store {
    pub(crate) fn teammates(&self, after: Option<&str>) -> Result<Vec<TeammateRecord>> {
        let db = self.lock()?;
        let mut query = db.prepare(&format!(
            "{TEAMMATE_SELECT} WHERE t.id > ?1 ORDER BY t.id LIMIT 12"
        ))?;
        Ok(query
            .query_map([after.unwrap_or_default()], read_teammate)?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn teammate(&self, id: &str) -> Result<TeammateRecord> {
        let db = self.lock()?;
        teammate_on(&db, id)
    }

    pub(crate) fn save_teammate(
        &self,
        id: Option<&str>,
        profile: &TeammateProfile,
    ) -> Result<TeammateRecord> {
        let mut db = self.lock()?;
        let tx = db.transaction()?;
        let generated = Uuid::new_v4().to_string();
        let id = match id {
            Some(id) => {
                if teammate_on(&tx, id)?.archived {
                    return Err(RuntimeError::Conflict("This teammate is archived.".into()));
                }
                id
            }
            None => &generated,
        };
        tx.execute(
            "INSERT INTO teammates(id, name, description, avatar, role, instructions, marker_enabled)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(id) DO UPDATE SET name=excluded.name, description=excluded.description,
             avatar=excluded.avatar, role=excluded.role, instructions=excluded.instructions,
             marker_enabled=excluded.marker_enabled",
            params![id, profile.name, profile.description, profile.avatar, profile.role, profile.instructions, profile.marker_enabled],
        )?;
        let teammate = teammate_on(&tx, id)?;
        tx.commit()?;
        Ok(teammate)
    }

    pub(crate) fn archive_teammate(&self, id: &str) -> Result<TeammateRecord> {
        let mut db = self.lock()?;
        let tx = db.transaction()?;
        let teammate = teammate_on(&tx, id)?;
        if teammate.generating || teammate.active_objectives > 0 {
            return Err(RuntimeError::Conflict(
                "Finish or cancel this teammate’s active work before archiving.".into(),
            ));
        }
        tx.execute("UPDATE teammates SET archived = 1 WHERE id = ?1", [id])?;
        let teammate = teammate_on(&tx, id)?;
        tx.commit()?;
        Ok(teammate)
    }

    pub(crate) fn conversation(&self, id: &str) -> Result<ConversationRecord> {
        let db = self.lock()?;
        conversation_on(&db, id)
    }

    pub(crate) fn conversations(
        &self,
        teammate: &str,
        before: Option<&ConversationCursor>,
    ) -> Result<Vec<ConversationRecord>> {
        let db = self.lock()?;
        teammate_on(&db, teammate)?;
        let mut query = db.prepare(&format!(
            "SELECT {CONVERSATION_COLUMNS} FROM conversations
             WHERE teammate_id = ?1 AND (?2 IS NULL OR (updated_at, id) < (?2, ?3))
             ORDER BY updated_at DESC, id DESC LIMIT 50"
        ))?;
        let cursor = before.map(|cursor| (&cursor.updated_at, &cursor.id));
        Ok(query
            .query_map(
                params![
                    teammate,
                    cursor.map(|pair| pair.0),
                    cursor.map(|pair| pair.1)
                ],
                read_conversation,
            )?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn create_conversation(
        &self,
        teammate: &str,
        title: &str,
    ) -> Result<ConversationRecord> {
        let mut db = self.lock()?;
        let tx = db.transaction()?;
        if teammate_on(&tx, teammate)?.archived {
            return Err(RuntimeError::Conflict("This teammate is archived.".into()));
        }
        let id = Uuid::new_v4().to_string();
        tx.execute(
            "INSERT INTO conversations(id, teammate_id, title, updated_at) VALUES (?1, ?2, ?3, ?4)",
            params![id, teammate, title, now_string()],
        )?;
        let conversation = conversation_on(&tx, &id)?;
        tx.commit()?;
        Ok(conversation)
    }

    pub(crate) fn update_conversation(
        &self,
        id: &str,
        title: Option<&str>,
    ) -> Result<ConversationRecord> {
        let mut db = self.lock()?;
        let tx = db.transaction()?;
        let conversation = conversation_on(&tx, id)?;
        if teammate_on(&tx, &conversation.teammate_id)?.archived || conversation.archived {
            return Err(RuntimeError::Conflict(
                "This conversation is read-only.".into(),
            ));
        }
        if let Some(title) = title {
            tx.execute(
                "UPDATE conversations SET title = ?2, updated_at = ?3 WHERE id = ?1",
                params![id, title, now_string()],
            )?;
        } else {
            ensure_idle(&tx, id)?;
            tx.execute(
                "UPDATE conversations SET archived = 1, updated_at = ?2 WHERE id = ?1",
                params![id, now_string()],
            )?;
        }
        let conversation = conversation_on(&tx, id)?;
        tx.commit()?;
        Ok(conversation)
    }

    pub(crate) fn messages(
        &self,
        conversation: &str,
        before: Option<u64>,
    ) -> Result<(Vec<MessageRecord>, bool)> {
        let (_, messages, has_older) = self.conversation_page(conversation, before)?;
        Ok((messages, has_older))
    }

    pub(crate) fn conversation_page(
        &self,
        conversation_id: &str,
        before: Option<u64>,
    ) -> Result<(ConversationRecord, Vec<MessageRecord>, bool)> {
        let db = self.lock()?;
        let conversation = conversation_on(&db, conversation_id)?;
        let mut query = db.prepare(&format!(
            "SELECT {MESSAGE_COLUMNS} FROM conversation_messages
             WHERE conversation_id = ?1 AND position < ?2 ORDER BY position DESC LIMIT ?3"
        ))?;
        let before = before.unwrap_or(i64::MAX as u64).min(i64::MAX as u64);
        let mut bytes = 0;
        let mut records = Vec::new();
        for row in query.query_map(
            params![conversation_id, before as i64, (PAGE_ROWS + 1) as i64],
            read_message,
        )? {
            let message = row?;
            bytes += serde_json::to_vec(&message)?.len();
            if bytes > 800 * 1024 || records.len() == PAGE_ROWS {
                records.reverse();
                return Ok((conversation, records, true));
            }
            records.push(message);
        }
        records.reverse();
        Ok((conversation, records, false))
    }

    pub(crate) fn message(&self, id: &str) -> Result<MessageRecord> {
        let db = self.lock()?;
        message_on(&db, id)?.ok_or_else(|| RuntimeError::NotFound("message".into()))
    }

    pub(crate) fn initial_reply(&self, input_id: &str) -> Result<Option<MessageRecord>> {
        let db = self.lock()?;
        Ok(db.query_row(
            &format!("SELECT {MESSAGE_COLUMNS} FROM conversation_messages WHERE input_id = ?1 AND replaces_id IS NULL"),
            [input_id], read_message,
        ).optional()?)
    }

    pub(crate) fn started_generation(&self, id: &str) -> Result<Option<MessageRecord>> {
        let db = self.lock()?;
        message_on(&db, id)
    }

    pub(crate) fn begin_generation(
        &self,
        conversation: &str,
        generation: &str,
        input: GenerationInput<'_>,
    ) -> Result<MessageRecord> {
        let mut db = self.lock()?;
        let tx = db.transaction()?;
        let record = conversation_on(&tx, conversation)?;
        if record.archived || teammate_on(&tx, &record.teammate_id)?.archived {
            return Err(RuntimeError::Conflict(
                "This conversation is read-only.".into(),
            ));
        }
        ensure_idle(&tx, conversation)?;
        let timestamp = now_string();
        let (input_id, replaces_id) = match input {
            GenerationInput::Send { id, parts } => {
                tx.execute(
                    "INSERT INTO conversation_messages(id, conversation_id, role, parts_json, status, created_at)
                     VALUES (?1, ?2, 'user', ?3, 'completed', ?4)",
                    params![id, conversation, serde_json::to_string(parts)?, timestamp],
                )?;
                (id, None)
            }
            GenerationInput::Repeat { attempt, mode } => {
                let latest: String = tx.query_row(
                    "SELECT id FROM conversation_messages WHERE conversation_id = ?1 ORDER BY position DESC LIMIT 1",
                    [conversation], |row| row.get(0),
                )?;
                let matches_mode = match mode {
                    RepeatMode::Retry => matches!(
                        attempt.status,
                        MessageStatus::Failed
                            | MessageStatus::Cancelled
                            | MessageStatus::Interrupted
                    ),
                    RepeatMode::Regenerate => attempt.status == MessageStatus::Completed,
                };
                if latest != attempt.id || !matches_mode {
                    return Err(RuntimeError::Conflict(
                        "This reply is no longer eligible for another attempt.".into(),
                    ));
                }
                let input_id = attempt.input_id.as_deref().ok_or_else(|| {
                    RuntimeError::InvalidRequest("Select an assistant reply.".into())
                })?;
                (input_id, Some(attempt.id.as_str()))
            }
        };
        tx.execute(
            "INSERT INTO conversation_messages(id, conversation_id, role, parts_json, status, input_id, replaces_id, created_at)
             VALUES (?1, ?2, 'assistant', '[]', 'streaming', ?3, ?4, ?5)",
            params![generation, conversation, input_id, replaces_id, timestamp],
        )?;
        tx.execute(
            "UPDATE conversations SET updated_at = ?2 WHERE id = ?1",
            params![conversation, timestamp],
        )?;
        let message = message_on(&tx, generation)?
            .ok_or_else(|| RuntimeError::Internal("missing generation".into()))?;
        tx.commit()?;
        Ok(message)
    }

    pub(crate) fn context(&self, message: &MessageRecord) -> Result<Vec<MessageRecord>> {
        let db = self.lock()?;
        let input = message
            .input_id
            .as_deref()
            .ok_or_else(|| RuntimeError::Internal("missing input reference".into()))?;
        let mut query = db.prepare(&format!(
            "SELECT {MESSAGE_COLUMNS} FROM conversation_messages AS user
             WHERE conversation_id = ?1 AND role = 'user'
             AND position <= (SELECT position FROM conversation_messages WHERE id = ?2)
             ORDER BY position DESC LIMIT 32"
        ))?;
        let mut answer = db.prepare(&format!(
            "SELECT {MESSAGE_COLUMNS} FROM conversation_messages
             WHERE input_id = ?1 AND status = 'completed' AND position < ?2 ORDER BY position DESC LIMIT 1"
        ))?;
        let mut bytes = 0;
        let mut records = Vec::new();
        for row in query.query_map(params![message.conversation_id, input], read_message)? {
            let user = row?;
            let reply = if user.id == input {
                None
            } else {
                answer
                    .query_row(params![user.id, message.position as i64], read_message)
                    .optional()?
            };
            bytes += serde_json::to_vec(&user.parts)?.len();
            if let Some(reply) = &reply {
                bytes += serde_json::to_vec(&reply.parts)?.len();
            }
            if !records.is_empty() && bytes > 48 * 1024 {
                break;
            }
            if let Some(reply) = reply {
                records.push(reply);
            }
            records.push(user);
        }
        records.reverse();
        Ok(records)
    }

    pub(crate) fn record_generation(
        &self,
        id: &str,
        parts: &[MessagePart],
        status: MessageStatus,
        attribution: Option<&MessageAttribution>,
        error: Option<&str>,
    ) -> Result<bool> {
        Ok(self.lock()?.execute(
            "UPDATE conversation_messages SET parts_json = ?2, status = ?3, attribution_json = ?4,
             error = ?5, revision = revision + 1 WHERE id = ?1 AND status = 'streaming'",
            params![
                id,
                serde_json::to_string(parts)?,
                status.as_str(),
                attribution.map(serde_json::to_string).transpose()?,
                error
            ],
        )? > 0)
    }

    pub(crate) fn stop_generation(&self, id: &str) -> Result<()> {
        self.lock()?.execute(
            "UPDATE conversation_messages SET status = 'cancelled', revision = revision + 1
             WHERE id = ?1 AND status = 'streaming'",
            [id],
        )?;
        Ok(())
    }

    pub(crate) fn interrupt_generations(&self) -> Result<()> {
        self.lock()?.execute(
            "UPDATE conversation_messages SET status = 'interrupted', revision = revision + 1,
             error = 'The runtime stopped before the response finished.'
             WHERE status = 'streaming'",
            [],
        )?;
        Ok(())
    }

    pub(crate) fn conversation_objective_links(
        &self,
        ids: &[String],
    ) -> Result<Vec<ConversationObjectiveLink>> {
        let db = self.lock()?;
        let mut query = db.prepare(
            "SELECT conversation_id FROM conversation_objectives WHERE objective_id = ?1",
        )?;
        let mut links = Vec::new();
        for id in ids {
            if let Some(conversation_id) = query.query_row([id], |row| row.get(0)).optional()? {
                links.push(ConversationObjectiveLink {
                    objective_id: id.clone(),
                    conversation_id,
                });
            }
        }
        Ok(links)
    }
}

impl Store {
    pub(crate) fn linked_marker(&self, run: &str) -> Result<Option<String>> {
        let db = self.lock()?;
        let criteria: Option<String> = db.query_row(
            "SELECT o.success_conditions_json FROM runs r JOIN objectives o ON r.objective_id = o.id
             JOIN conversation_objectives l ON l.objective_id = o.id WHERE r.id = ?1",
            [run], |row| row.get(0),
        ).optional()?;
        criteria
            .map(|criteria| {
                let conditions: Vec<String> = serde_json::from_str(&criteria)?;
                conditions
                    .first()
                    .and_then(|condition| condition.strip_prefix("marker:"))
                    .map(|text| text.trim().to_string())
                    .ok_or_else(|| RuntimeError::Internal("invalid linked marker criterion".into()))
            })
            .transpose()
    }

    pub(crate) fn run_activity(
        &self,
        run_id: &str,
    ) -> Result<(serde_json::Value, serde_json::Value)> {
        let db = self.lock()?;
        super::fetch_run(&db, run_id)?.ok_or_else(|| RuntimeError::NotFound("run".into()))?;
        let mut approvals = db.prepare(
            "SELECT id, tool_id, target_resource, status, expires_at FROM approvals
             WHERE run_id = ?1 ORDER BY created_at DESC LIMIT 20",
        )?;
        let approvals = approvals
            .query_map([run_id], |row| {
                let status = row.get::<_, String>(3)?;
                let expires_at = row.get::<_, String>(4)?;
                let status = if status == "requested" && expires_at <= now_string() {
                    "expired".into()
                } else {
                    status
                };
                Ok(serde_json::json!({
                    "id": row.get::<_, String>(0)?,
                    "tool_id": row.get::<_, String>(1)?,
                    "target_resource": row.get::<_, String>(2)?,
                    "status": status,
                    "expires_at": expires_at,
                }))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let mut results = db.prepare(
            "SELECT r.dispatch_id, r.output_json FROM dispatch_results r
             JOIN dispatch_intents d USING(dispatch_id)
             WHERE d.run_id = ?1 AND r.effect_state = 'confirmed' ORDER BY r.created_at DESC LIMIT 20"
        )?;
        let artifacts = results
            .query_map([run_id], |row| {
                let output: serde_json::Value = decode(1, &row.get::<_, String>(1)?)?;
                Ok(serde_json::json!({
                    "id": row.get::<_, String>(0)?,
                    "path": output["artifact_path"],
                    "message": output["message"],
                }))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok((
            serde_json::Value::Array(approvals),
            serde_json::Value::Array(artifacts),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::PermissionsExt};

    #[test]
    fn schema_two_upgrade_is_non_destructive_and_failed_ddl_rolls_back() {
        let temporary = tempfile::tempdir().unwrap();
        fs::set_permissions(temporary.path(), fs::Permissions::from_mode(0o700)).unwrap();
        let path = temporary.path().join("database");
        let db = Connection::open(&path).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        db.execute_batch(include_str!("../../migrations/0001_initial.sql"))
            .unwrap();
        db.execute_batch(include_str!("../../migrations/0002_agent.sql"))
            .unwrap();
        db.execute_batch(
            "PRAGMA user_version=2;
             INSERT INTO runtime_settings VALUES ('fixture', 'kept', 'timestamp');
             CREATE TABLE conversations (collision TEXT);",
        )
        .unwrap();
        assert!(Store::open(&path).is_err());
        assert_eq!(
            db.pragma_query_value(None, "user_version", |row| row.get::<_, i64>(0))
                .unwrap(),
            2
        );
        assert!(
            !db.query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE name='teammates')",
                [],
                |row| row.get::<_, bool>(0),
            )
            .unwrap()
        );
        db.execute_batch("DROP TABLE conversations").unwrap();
        let upgraded = Store::open(&path).unwrap();
        assert_eq!(upgraded.schema_version().unwrap(), 3);
        assert_eq!(
            db.query_row(
                "SELECT value FROM runtime_settings WHERE key='fixture'",
                [],
                |row| row.get::<_, String>(0)
            )
            .unwrap(),
            "kept"
        );
        assert!(upgraded.teammates(None).unwrap().is_empty());
        drop(upgraded);
        db.execute_batch("PRAGMA user_version=4").unwrap();
        assert!(Store::open(&path).is_err());
    }
}
