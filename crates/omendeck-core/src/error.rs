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

    #[error("operation disabled by v0.1 safety policy: {0}")]
    DisabledBySafety(String),

    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),
}
