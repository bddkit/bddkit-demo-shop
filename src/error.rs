//! The one error shape of the API: `{"error": {"code": "…", "message": "…"}}`.
//! `out_of_stock` also lists its `skus`.

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::json;

pub struct ApiError {
    pub status: StatusCode,
    pub code: &'static str,
    pub message: String,
    /// The items the refusal is about; left out of the body when empty.
    pub skus: Vec<String>,
}

impl ApiError {
    pub fn new(status: StatusCode, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            status,
            code,
            message: message.into(),
            skus: Vec::new(),
        }
    }

    /// The 500 of a fault of the shop; the caller logs the cause.
    pub fn internal() -> Self {
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal",
            "the request failed",
        )
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let mut body = json!({"error": {"code": self.code, "message": self.message}});
        if !self.skus.is_empty() {
            body["error"]["skus"] = json!(self.skus);
        }
        (self.status, Json(body)).into_response()
    }
}
