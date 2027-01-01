//! Structured error types for OmenDeck Linux.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum OmenDeckError {
    #[error("path rejected by safety policy: {0}")]
    UnsafePath(String),

    #[error("permission denied reading or accessing: {0}")]
    PermissionDenied(String),

    #[error("interface unavailable: {0}")]
    Unavailable(String),

    #[error("read size limit exceeded for: {0}")]
    SizeLimitExceeded(String),

    #[error("parse error for {source_name}: {message}")]
    Parse {
        source_name: String,
        message: String,
    },

    #[error("invalid helper request: {0}")]
    InvalidRequest(String),

    #[error("operation disabled by safety policy: {0}")]
    DisabledBySafety(String),

    #[error("hardware control is restricted to HP OMEN 8C78: {0}")]
    UnsupportedBoard(String),

    #[error("conflicting external controller detected: {0}")]
    ControllerConflict(String),

    #[error("explicit user acknowledgement required: {0}")]
    AcknowledgementRequired(String),

    #[error("concurrent hardware state change detected: {0}")]
    ConcurrentChange(String),

    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),
}
