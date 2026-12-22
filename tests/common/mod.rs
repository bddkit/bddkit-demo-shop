//! A shop over stand-ins and closed ports.

use std::time::Duration;

use axum::Router;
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
    };
    spawn(shop::app(&config).await.unwrap()).await
}
