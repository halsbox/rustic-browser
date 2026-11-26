pub mod hosts;
pub mod ls;
pub mod repoinfo;
pub mod snapshots;

use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};

/// Unified error type for all API handlers.
/// Any `Into<anyhow::Error>` can be converted automatically,
/// which lets handlers use `?` freely.
pub struct ApiError(anyhow::Error, StatusCode);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let body = serde_json::json!({ "error": self.0.to_string() });
        (self.1, Json(body)).into_response()
    }
}

impl<E: Into<anyhow::Error>> From<E> for ApiError {
    fn from(e: E) -> Self {
        Self(e.into(), StatusCode::INTERNAL_SERVER_ERROR)
    }
}

impl ApiError {
    pub fn new(error: anyhow::Error) -> Self {
        Self(error, StatusCode::BAD_REQUEST)
    }
}

/// Convenience alias used by every handler.
pub type ApiResult<T> = Result<Json<T>, ApiError>;
