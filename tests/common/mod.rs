//! A shop over stand-ins, closed ports or the stand.

// Each test binary uses its own part of this.
#![allow(dead_code)]

use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

pub mod hawk_client;
pub mod srp_client;

use std::time::{SystemTime, UNIX_EPOCH};

use num_bigint::BigUint;
use sea_orm::{ConnectionTrait, Database};

use axum::Router;
use serde_json::{Value, json};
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

pub const PASSWORD: &str = "correct horse";
/// A zero byte in front: the salt is bytes, not a number.
pub const SALT: [u8; 3] = [0x00, 0xff, 0x10];

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// A new pending customer: the id, and the address as registered, in mixed case.
pub async fn register(shop: &str) -> (String, String) {
    // The database outlives the run. Tests in parallel can read the same
    // nanosecond, hence the counter.
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let run = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    let next = NEXT.fetch_add(1, Ordering::Relaxed);
    let email = format!("Login-{}-{next}@Example.com", run.as_nanos());
    let verifier = srp_client::verifier(&email.to_lowercase(), PASSWORD, &SALT);
    let body = json!({
        "email": email,
        "name": "Ada Lovelace",
        "phone": "+371 20000000",
        "salt": hex(&SALT),
        "verifier": format!("{verifier:x}"),
    });
    let (status, answer) = post(shop, "customers", &body.to_string()).await;
    assert_eq!(status, 201, "{answer}");
    (answer["id"].as_str().unwrap().to_owned(), email)
}

/// Starts a login and returns the body that finishes it, with what the client
/// expects of the shop: M2 and the session key.
pub async fn start(shop: &str, email: &str, password: &str) -> (Value, srp_client::Proof) {
    let body = json!({"email": email}).to_string();
    let (status, answer) = post(shop, "auth/srp/start", &body).await;
    assert_eq!(
        (status, &answer["salt"]),
        (200, &json!(hex(&SALT))),
        "{answer}"
    );
    let b = BigUint::parse_bytes(answer["b"].as_str().unwrap().as_bytes(), 16).unwrap();
    // The client lowers the address.
    let identity = email.to_lowercase();
    let proof = srp_client::prove(&identity, password, &SALT, &[7; 32], &b.to_bytes_be());
    let finish = json!({
        "login_id": answer["login_id"],
        "a": format!("{:x}", proof.a_pub),
        "m1": hex(&proof.m1),
    });
    (finish, proof)
}

/// The letter goes nowhere here: the state is set in the database.
pub async fn confirm(id: &str) {
    let db = Database::connect(database_url()).await.unwrap();
    let done = db
        .execute_unprepared(&format!(
            "UPDATE customers SET status = 'confirmed', confirmed_at = now() WHERE id = '{id}'"
        ))
        .await
        .unwrap();
    assert_eq!(done.rows_affected(), 1);
}
