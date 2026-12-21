use tasselbot_protocol::{ErrorCode, WireError};
use thiserror::Error;

pub type Result<T> = std::result::Result<T, RuntimeError>;

#[derive(Debug, Error)]
pub enum RuntimeError {
    #[error("invalid request: {0}")]
    InvalidRequest(String),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("conflict: {0}")]
    Conflict(String),
    #[error("invalid state transition: {0}")]
    InvalidTransition(String),
    #[error("permission required: {0}")]
    PermissionRequired(String),
    #[error("dispatch permit is invalid or expired")]
    PermitInvalid,
    #[error("run tool budget is exhausted")]
    BudgetExhausted,
    #[error("external effect outcome is unknown and must be reconciled")]
    UnknownEffect,
    #[error("protocol error: {0}")]
    Protocol(String),
    #[error("runtime request deadline elapsed; a dispatched effect may require reconciliation")]
    Timeout,
    #[error("storage error: {0}")]
    Storage(#[from] rusqlite::Error),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("serialization error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("internal error: {0}")]
    Internal(String),
}

impl RuntimeError {
    pub fn to_wire(&self) -> WireError {
        let (code, retryable) = match self {
            Self::InvalidRequest(_) => (ErrorCode::InvalidRequest, false),
            Self::NotFound(_) => (ErrorCode::NotFound, false),
            Self::Conflict(_) => (ErrorCode::Conflict, false),
            Self::InvalidTransition(_) => (ErrorCode::InvalidTransition, false),
            Self::PermissionRequired(_) => (ErrorCode::PermissionRequired, false),
            Self::PermitInvalid => (ErrorCode::PermitInvalid, false),
            Self::BudgetExhausted => (ErrorCode::BudgetExhausted, false),
            Self::UnknownEffect => (ErrorCode::UnknownEffect, false),
            Self::Protocol(_) => (ErrorCode::InvalidRequest, false),
            Self::Timeout => (ErrorCode::RuntimeUnavailable, true),
            Self::Storage(_) => (ErrorCode::StorageFailure, true),
            Self::Io(_) => (ErrorCode::RuntimeUnavailable, true),
            Self::Json(_) | Self::Internal(_) => (ErrorCode::Internal, false),
        };
        WireError {
            code,
            message: self.to_string(),
            retryable,
        }
    }
}
