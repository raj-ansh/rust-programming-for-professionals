//! The API's error type and its mapping to HTTP responses.

use crate::db::RepoError;
use axum::Json;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde_json::json;

#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("missing or invalid API token")]
    Unauthorized,
    #[error("{0}")]
    NotFound(String),
    #[error("{0}")]
    Conflict(String),
    #[error("{0}")]
    Validation(String),
    #[error("server is busy, try again shortly")]
    Overloaded(#[source] sqlx::Error),
    #[error("internal server error")]
    Internal(#[source] sqlx::Error),
}

/// True if the request gave up waiting for the database: no pooled
/// connection became free, or SQLite's write lock stayed taken.
fn is_overload(e: &sqlx::Error) -> bool {
    match e {
        sqlx::Error::PoolTimedOut => true,
        sqlx::Error::Database(db) => db.code().as_deref() == Some("5"), // BUSY
        _ => false,
    }
}

impl From<RepoError> for ApiError {
    fn from(e: RepoError) -> Self {
        match e {
            RepoError::NotFound(_) => ApiError::NotFound(e.to_string()),
            RepoError::Duplicate(_) | RepoError::InsufficientStock { .. } => {
                ApiError::Conflict(e.to_string())
            }
            RepoError::Db(source) if is_overload(&source) => {
                ApiError::Overloaded(source)
            }
            RepoError::Db(source) => ApiError::Internal(source),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = match &self {
            ApiError::Unauthorized => StatusCode::UNAUTHORIZED,
            ApiError::NotFound(_) => StatusCode::NOT_FOUND,
            ApiError::Conflict(_) => StatusCode::CONFLICT,
            ApiError::Validation(_) => StatusCode::UNPROCESSABLE_ENTITY,
            ApiError::Overloaded(_) => StatusCode::SERVICE_UNAVAILABLE,
            ApiError::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        // Full detail in the logs; a generic message for the client.
        match &self {
            ApiError::Overloaded(source) => {
                tracing::warn!(error = %source, "database overloaded");
            }
            ApiError::Internal(source) => {
                tracing::error!(error = %source, "request failed");
            }
            _ => {}
        }
        let mut response = (status, Json(json!({ "error": self.to_string() })))
            .into_response();
        if matches!(self, ApiError::Unauthorized) {
            response.headers_mut().insert(
                header::WWW_AUTHENTICATE,
                HeaderValue::from_static("Bearer"),
            );
        }
        if matches!(self, ApiError::Overloaded(_)) {
            response
                .headers_mut()
                .insert(header::RETRY_AFTER, HeaderValue::from_static("1"));
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overload_is_503_but_other_database_errors_are_500() {
        let status = |e: sqlx::Error| {
            ApiError::from(RepoError::Db(e)).into_response().status()
        };
        assert_eq!(status(sqlx::Error::PoolTimedOut), 503);
        assert_eq!(status(sqlx::Error::RowNotFound), 500);
    }
}
