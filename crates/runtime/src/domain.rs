use crate::error::{Result, RuntimeError};
use tasselbot_protocol::RunStatus;

pub const LOCAL_OWNER_ID: &str = "local-user";
pub const DEFAULT_AGENT_ID: &str = "agent-default";
pub const DEMO_TOOL_ID: &str = "demo.write_marker";
pub const DEMO_CAPABILITY: &str = "demo.artifact.write";

pub fn validate_objective(request: &str, success_conditions: &[String]) -> Result<()> {
    let trimmed = request.trim();
    if trimmed.is_empty() {
        return Err(RuntimeError::InvalidRequest(
            "objective request cannot be empty".into(),
        ));
    }
    if trimmed.len() > 8_192 {
        return Err(RuntimeError::InvalidRequest(
            "objective request exceeds 8192 bytes".into(),
        ));
    }
    if success_conditions.is_empty() || success_conditions.len() > 32 {
        return Err(RuntimeError::InvalidRequest(
            "provide between 1 and 32 success conditions".into(),
        ));
    }
    if success_conditions.iter().any(|condition| {
        let value = condition.trim();
        value.is_empty() || value.len() > 1_024
    }) {
        return Err(RuntimeError::InvalidRequest(
            "success conditions must be non-empty and at most 1024 bytes".into(),
        ));
    }
    Ok(())
}

pub fn transition(from: &RunStatus, to: &RunStatus) -> Result<()> {
    if from.can_transition_to(to) {
        Ok(())
    } else {
        Err(RuntimeError::InvalidTransition(format!(
            "{} cannot transition to {}",
            from.as_str(),
            to.as_str()
        )))
    }
}

pub fn demo_target(run_id: &str) -> String {
    format!("artifact:{run_id}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn objective_validation_rejects_ambiguous_empty_success_contract() {
        assert!(validate_objective("do work", &[]).is_err());
        assert!(validate_objective("do work", &["exists".into()]).is_ok());
    }

    #[test]
    fn terminal_run_cannot_resume() {
        assert!(transition(&RunStatus::Cancelled, &RunStatus::Running).is_err());
        assert!(transition(&RunStatus::Paused, &RunStatus::Running).is_ok());
    }
}
