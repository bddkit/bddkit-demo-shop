mod catalog;
pub mod config;
mod entity;
mod error;
mod health;
pub mod seed;
pub mod vault;

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::http::StatusCode;
use axum::routing::get;
use sea_orm::{ConnectOptions, Database, DatabaseConnection};

use crate::config::ServeConfig;
use crate::error::ApiError;
use crate::vault::Vault;

#[derive(Clone)]
struct AppState {
    db: DatabaseConnection,
    vault: Arc<Vault>,
    upstream_timeout: Duration,
}

/// Builds the router. The database pool connects on first use, so the shop
/// starts while Postgres is down and `/healthz` reports it.
pub async fn app(config: &ServeConfig) -> Result<Router, Box<dyn std::error::Error>> {
    let mut options = ConnectOptions::new(config.database_url.clone());
    options
        .connect_lazy(true)
        .acquire_timeout(config.upstream_timeout);
    let state = AppState {
        db: Database::connect(options).await?,
        vault: Arc::new(Vault::new(
            &config.vault_addr,
            &config.vault_role_id,
            &config.vault_secret_id,
            config.upstream_timeout,
        )?),
        upstream_timeout: config.upstream_timeout,
    };
    Ok(Router::new()
        .route("/healthz", get(health::healthz))
        .route("/api/v1/categories", get(catalog::categories))
        .route("/api/v1/products", get(catalog::products))
        .route("/api/v1/products/{slug}", get(catalog::product))
        .fallback(async || ApiError::new(StatusCode::NOT_FOUND, "not_found", "no such route"))
        .method_not_allowed_fallback(async || {
            ApiError::new(
                StatusCode::METHOD_NOT_ALLOWED,
                "method_not_allowed",
                "the route does not take this method",
            )
        })
        .with_state(state))
}
