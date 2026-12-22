//! A shop over stand-ins, closed ports or the stand.

// Each test binary uses its own part of this.
#![allow(dead_code)]

use std::time::Duration;

pub mod srp_client;

use axum::Router;
use serde_json::Value;
use shop::config::ServeConfig;
use tokio::net::TcpListener;

pub const TIMEOUT: Duration = Duration::from_millis(500);

/// An address that refuses connections.
pub async fn closed() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    listener.local_addr().unwrap().to_string()
}

pub async fn spawn(app: Router) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap().to_string();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    address
}

pub async fn shop(postgres: &str, vault: &str) -> String {
    let config = ServeConfig {
        listen: "127.0.0.1:0".parse().unwrap(),
        database_url: format!("postgres://shop:shop@{postgres}/shop"),
        vault_addr: format!("http://{vault}"),
        vault_role_id: "role".to_owned(),
        vault_secret_id: "secret".to_owned(),
        upstream_timeout: TIMEOUT,
        // Nothing listens there: no test here gets as far as a letter.
        smtp_url: "smtp://127.0.0.1:1".to_owned(),
        code_ttl: Duration::from_secs(900),
        code_attempts: 5,
        login_ttl: Duration::from_secs(60),
        session_ttl: Duration::from_secs(1800),
    };
    spawn(shop::app(&config).await.unwrap()).await
}

/// The stand's Postgres, at `DATABASE_URL` or the stand's address.
pub fn database_url() -> String {
    std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://shop:shop@127.0.0.1:5432/shop".to_owned())
}

/// The configuration of a shop over the stand, Postgres migrated and Vault at
/// `VAULT_ADDR`, with its own `AppRole`. No letter leaves it.
pub async fn stand_config() -> ServeConfig {
    ServeConfig {
        listen: "127.0.0.1:0".parse().unwrap(),
        database_url: database_url(),
        vault_addr: std::env::var("VAULT_ADDR")
            .unwrap_or_else(|_| "http://127.0.0.1:8200".to_owned()),
        vault_role_id: "shop-dev-role-id".to_owned(),
        vault_secret_id: "shop-dev-secret-id".to_owned(),
        upstream_timeout: Duration::from_secs(5),
        smtp_url: format!("smtp://{}", closed().await),
        code_ttl: Duration::from_secs(900),
        code_attempts: 5,
        login_ttl: Duration::from_secs(60),
        session_ttl: Duration::from_secs(1800),
    }
}

/// The status and the body of a `POST` under `/api/v1`.
pub async fn post(shop: &str, path: &str, body: &str) -> (u16, Value) {
    let response = reqwest::Client::new()
        .post(format!("http://{shop}/api/v1/{path}"))
        .header("content-type", "application/json")
        .body(body.to_owned())
        .send()
        .await
        .unwrap();
    let status = response.status().as_u16();
    let body = response.text().await.unwrap();
    // 202 and 204 carry no body.
    (status, serde_json::from_str(&body).unwrap_or_default())
}
