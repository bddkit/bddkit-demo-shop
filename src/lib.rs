mod cart;
mod catalog;
pub mod config;
mod customers;
mod entity;
mod error;
mod health;
mod login;
mod orders;
mod pages;
mod payment;
pub mod pii;
pub mod seed;
mod sessions;
pub mod vault;
mod webhook;

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::http::StatusCode;
use axum::routing::{delete, get, post, put};
use lettre::{AsyncSmtpTransport, Tokio1Executor};
use reqwest::Url;
use sea_orm::{
    ConnectOptions, ConnectionTrait, Database, DatabaseConnection, DbBackend, DbErr, QueryResult,
    Statement, Value as SqlValue,
};
use tokio::net::TcpListener;

use crate::config::ServeConfig;
use crate::error::ApiError;
use crate::login::Logins;
use crate::payment::Payments;
use crate::sessions::Sessions;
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
    sessions: Arc<Sessions>,
    payments: Arc<Payments>,
    /// Where customers reach the shop.
    public_url: Arc<str>,
    order_ttl: Duration,
    webhook_tolerance: Duration,
}

type Error = Box<dyn std::error::Error>;

/// Builds the router, without the expiry of orders.
pub async fn app(config: &ServeConfig) -> Result<Router, Error> {
    with_pages(router(state(config).await?), config)
}

/// The storefront answers what no route of the API does.
fn with_pages(api: Router, config: &ServeConfig) -> Result<Router, Error> {
    Ok(match &config.web_dir {
        Some(dir) => api.fallback_service(pages::router(dir)?),
        None => api,
    })
}

fn no_route() -> ApiError {
    ApiError::new(StatusCode::NOT_FOUND, "not_found", "no such route")
}

/// Serves the shop and ends the orders that are past their deadline.
pub async fn serve(config: &ServeConfig, listener: TcpListener) -> Result<(), Error> {
    let state = state(config).await?;
    let (expiring, interval) = (state.clone(), config.expiry_interval);
    let app = with_pages(router(state.clone()), config)?;
    tokio::spawn(async move {
        loop {
            expiring.expire().await;
            tokio::time::sleep(interval).await;
        }
    });
    axum::serve(listener, app).await?;
    Ok(())
}

/// One pass of the expiry, for the tests.
pub async fn expire(config: &ServeConfig) -> Result<(), Error> {
    state(config).await?.expire().await;
    Ok(())
}

/// The database pool connects on first use, so the shop starts while Postgres
/// is down and `/healthz` reports it.
async fn state(config: &ServeConfig) -> Result<AppState, Error> {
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
        sessions: Arc::default(),
        payments: Arc::new(Payments::new(
            &config.payment_url,
            config.secret_ttl,
            config.upstream_timeout,
        )?),
        public_url: config.public_url.as_str().into(),
        order_ttl: config.order_ttl,
        webhook_tolerance: config.webhook_tolerance,
    };
    Ok(state)
}

fn router(state: AppState) -> Router {
    Router::new()
        .route("/healthz", get(health::healthz))
        .route("/api/v1/categories", get(catalog::categories))
        .route("/api/v1/products", get(catalog::products))
        .route("/api/v1/products/{slug}", get(catalog::product))
        .route("/api/v1/customers", post(customers::register))
        .route("/api/v1/customers/confirm", post(customers::confirm))
        .route("/api/v1/customers/resend-code", post(customers::resend))
        .route("/api/v1/auth/srp/start", post(login::start))
        .route("/api/v1/auth/srp/finish", post(login::finish))
        .route("/api/v1/me", get(sessions::me))
        .route("/api/v1/sessions/current", delete(sessions::logout))
        .route("/api/v1/cart", get(cart::show))
        .route(
            "/api/v1/cart/items/{sku}",
            put(cart::put).delete(cart::delete),
        )
        .route("/api/v1/cart/merge", post(cart::merge))
        .route("/api/v1/orders", get(orders::list).post(orders::place))
        .route("/api/v1/orders/{id}", get(orders::show))
        .route("/api/v1/orders/{id}/cancel", post(orders::cancel))
        // Outside the API: only the payment provider calls it.
        .route("/webhooks/payment", post(webhook::payment))
        .fallback(async || no_route())
        .method_not_allowed_fallback(async || {
            ApiError::new(
                StatusCode::METHOD_NOT_ALLOWED,
                "method_not_allowed",
                "the route does not take this method",
            )
        })
        // The largest body, a registration, is far under this.
        .layer(DefaultBodyLimit::max(16 * 1024))
        .with_state(state)
}

fn mailer(url: &str, limit: Duration) -> Result<AsyncSmtpTransport<Tokio1Executor>, Error> {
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
        let (up, cause) = match tokio::time::timeout(self.upstream_timeout, call).await {
            Ok(Ok(value)) => return Ok(value),
            Ok(Err(error @ (DbErr::Conn(_) | DbErr::ConnectionAcquire(_)))) => {
                (false, error.to_string())
            }
            Ok(Err(error)) => (true, error.to_string()),
            Err(_) => (false, "timed out".to_owned()),
        };
        eprintln!("postgres: {cause}");
        Err(if up {
            ApiError::internal()
        } else {
            ApiError::new(
                StatusCode::SERVICE_UNAVAILABLE,
                "unavailable",
                "the database is unavailable",
            )
        })
    }

    pub(crate) async fn one(
        &self,
        sql: &str,
        values: Vec<SqlValue>,
    ) -> Result<Option<QueryResult>, ApiError> {
        self.query(self.db.query_one_raw(statement(sql, values)))
            .await
    }
}

fn statement(sql: &str, values: Vec<SqlValue>) -> Statement {
    Statement::from_sql_and_values(DbBackend::Postgres, sql, values)
}

pub(crate) fn column<T: sea_orm::TryGetable>(row: &QueryResult, name: &str) -> Result<T, ApiError> {
    row.try_get("", name).map_err(|error| {
        eprintln!("postgres: column {name}: {error}");
        ApiError::internal()
    })
}

/// Bytes as lowercase hex, two digits each.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
