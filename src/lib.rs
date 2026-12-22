mod catalog;
pub mod config;
mod customers;
mod entity;
mod error;
mod health;
mod login;
pub mod seed;
pub mod vault;

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::http::StatusCode;
use axum::routing::{get, post};
use lettre::{AsyncSmtpTransport, Tokio1Executor};
use reqwest::Url;
use sea_orm::{ConnectOptions, Database, DatabaseConnection, DbErr};

use crate::config::ServeConfig;
use crate::error::ApiError;
use crate::login::Logins;
use crate::vault::Vault;

#[derive(Clone)]
struct AppState {
    db: DatabaseConnection,
    vault: Arc<Vault>,
    upstream_timeout: Duration,
    mailer: AsyncSmtpTransport<Tokio1Executor>,
    code_ttl: Duration,
    code_attempts: i32,
    logins: Arc<Logins>,
    login_ttl: Duration,
    session_ttl: Duration,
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
        mailer: mailer(&config.smtp_url, config.upstream_timeout)?,
        code_ttl: config.code_ttl,
        code_attempts: config.code_attempts,
        logins: Arc::default(),
        login_ttl: config.login_ttl,
        session_ttl: config.session_ttl,
    };
    Ok(Router::new()
        .route("/healthz", get(health::healthz))
        .route("/api/v1/categories", get(catalog::categories))
        .route("/api/v1/products", get(catalog::products))
        .route("/api/v1/products/{slug}", get(catalog::product))
        .route("/api/v1/customers", post(customers::register))
        .route("/api/v1/customers/confirm", post(customers::confirm))
        .route("/api/v1/customers/resend-code", post(customers::resend))
        .route("/api/v1/auth/srp/start", post(login::start))
        .route("/api/v1/auth/srp/finish", post(login::finish))
        .fallback(async || ApiError::new(StatusCode::NOT_FOUND, "not_found", "no such route"))
        .method_not_allowed_fallback(async || {
            ApiError::new(
                StatusCode::METHOD_NOT_ALLOWED,
                "method_not_allowed",
                "the route does not take this method",
            )
        })
        // The largest body, a registration, is far under this.
        .layer(DefaultBodyLimit::max(16 * 1024))
        .with_state(state))
}

fn mailer(
    url: &str,
    limit: Duration,
) -> Result<AsyncSmtpTransport<Tokio1Executor>, Box<dyn std::error::Error>> {
    let url = Url::parse(url)?;
    // An IPv6 address is bracketed in a URL and bare in a socket address.
    let host = url.host_str().unwrap_or_default().trim_matches(['[', ']']);
    Ok(
        AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(host)
            .port(url.port().unwrap_or(25))
            .timeout(Some(limit))
            .build(),
    )
}

impl AppState {
    /// One call to Postgres, within the upstream timeout. The cause of a
    /// failure goes to the log, not to the caller.
    async fn query<T>(&self, call: impl Future<Output = Result<T, DbErr>>) -> Result<T, ApiError> {
        let (status, cause) = match tokio::time::timeout(self.upstream_timeout, call).await {
            Ok(Ok(value)) => return Ok(value),
            Ok(Err(error @ (DbErr::Conn(_) | DbErr::ConnectionAcquire(_)))) => {
                (StatusCode::SERVICE_UNAVAILABLE, error.to_string())
            }
            Ok(Err(error)) => (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()),
            Err(_) => (StatusCode::SERVICE_UNAVAILABLE, "timed out".to_owned()),
        };
        eprintln!("postgres: {cause}");
        Err(if status == StatusCode::SERVICE_UNAVAILABLE {
            ApiError::new(status, "unavailable", "the database is unavailable")
        } else {
            ApiError::new(status, "internal", "the request failed")
        })
    }
}
