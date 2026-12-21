use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use heliya_core::CoreError;
use serde_json::json;

#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("{message}")]
    Http {
        status: StatusCode,
        code: &'static str,
        message: String,
    },
    #[error("database error: {0}")]
    Database(sqlx::Error),
    #[error("core error: {0}")]
    Core(CoreError),
}

impl ApiError {
    pub fn new(status: StatusCode, code: &'static str, message: impl Into<String>) -> Self {
        Self::Http {
            status,
            code,
            message: message.into(),
        }
    }
    pub fn bad_request(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, "bad_request", message)
    }
    pub fn invalid_argument(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, "invalid_argument", message)
    }
    pub fn unauthorized(message: impl Into<String>) -> Self {
        Self::new(StatusCode::UNAUTHORIZED, "unauthorized", message)
    }
    pub fn forbidden(message: impl Into<String>) -> Self {
        Self::new(StatusCode::FORBIDDEN, "forbidden", message)
    }
    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(StatusCode::NOT_FOUND, "not_found", message)
    }
    pub fn conflict(message: impl Into<String>) -> Self {
        Self::new(StatusCode::CONFLICT, "conflict", message)
    }
    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, "internal_error", message)
    }
}

impl From<CoreError> for ApiError {
    fn from(value: CoreError) -> Self {
        match &value {
            CoreError::NotFound(msg) => ApiError::not_found(msg.clone()),
            CoreError::PermissionDenied(msg) => ApiError::forbidden(msg.clone()),
            CoreError::InvalidArgument(msg)
            | CoreError::InvalidAmount(msg)
            | CoreError::InvalidCurrency(msg)
            | CoreError::InvalidPosting(msg) => ApiError::invalid_argument(msg.clone()),
            CoreError::UnbalancedPostings(msg) => {
                ApiError::new(StatusCode::BAD_REQUEST, "unbalanced_postings", msg.clone())
            }
        }
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(value: sqlx::Error) -> Self {
        match &value {
            sqlx::Error::RowNotFound => ApiError::not_found("资源不存在"),
            sqlx::Error::Database(db_err) if db_err.is_unique_violation() => {
                ApiError::conflict("资源已存在")
            }
            _ => {
                tracing::error!(error = %value, "database error");
                ApiError::Database(value)
            }
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, code, message) = match &self {
            ApiError::Http {
                status,
                code,
                message,
            } => (*status, *code, message.clone()),
            ApiError::Database(_) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                "数据库操作失败，请查看服务器日志".to_string(),
            ),
            ApiError::Core(err) => {
                let mapped: ApiError = err.clone().into();
                match mapped {
                    ApiError::Http {
                        status,
                        code,
                        message,
                    } => (status, code, message),
                    _ => (StatusCode::BAD_REQUEST, "bad_request", self.to_string()),
                }
            }
        };
        (
            status,
            Json(json!({ "error": { "code": code, "message": message } })),
        )
            .into_response()
    }
}
