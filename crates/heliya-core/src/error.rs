use thiserror::Error;

/// Errors returned by the Heliya core domain layer.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CoreError {
    #[error("invalid amount: {0}")]
    InvalidAmount(String),
    #[error("invalid argument: {0}")]
    InvalidArgument(String),
    #[error("invalid currency: {0}")]
    InvalidCurrency(String),
    #[error("invalid posting: {0}")]
    InvalidPosting(String),
    #[error("postings are not balanced: {0}")]
    UnbalancedPostings(String),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("permission denied: {0}")]
    PermissionDenied(String),
}

pub type CoreResult<T> = Result<T, CoreError>;
