//! `GET /healthz`: 200 when Postgres and Vault both answer, else 503 naming
//! the ones that do not.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::AppState;
use crate::error::ApiError;

pub async fn healthz(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let (postgres, vault) = tokio::join!(postgres(&state), state.vault.healthy());
    let down: Vec<&str> = [("postgres", postgres), ("vault", vault)]
        .into_iter()
        .filter_map(|(name, up)| (!up).then_some(name))
        .collect();
    if down.is_empty() {
        return Ok(Json(json!({"status": "ok"})));
    }
    Err(ApiError::new(
        StatusCode::SERVICE_UNAVAILABLE,
        "unavailable",
        format!("not answering: {}", down.join(", ")),
    ))
}

async fn postgres(state: &AppState) -> bool {
    let cause = match tokio::time::timeout(state.upstream_timeout, state.db.ping()).await {
        Ok(Ok(())) => return true,
        Ok(Err(error)) => error.to_string(),
        Err(_) => "timed out".to_owned(),
    };
    eprintln!("healthz: postgres: {cause}");
    false
}
