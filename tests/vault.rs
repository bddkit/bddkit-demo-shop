//! The Vault client against a real Vault set up by `vault/init.sh`, at
//! `VAULT_ADDR` or the stand's address. Timeouts use a stand-in that hangs.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use axum::Router;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::post;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use shop::vault::{Vault, VaultError};
use tokio::net::TcpListener;

const LIMIT: Duration = Duration::from_secs(2);

fn address() -> String {
    std::env::var("VAULT_ADDR").unwrap_or_else(|_| "http://127.0.0.1:8200".to_owned())
}

fn client(role_id: &str, secret_id: &str) -> Vault {
    Vault::new(&address(), role_id, secret_id, LIMIT).unwrap()
}

/// The shop's own AppRole.
fn shop() -> Vault {
    client("shop-dev-role-id", "shop-dev-secret-id")
}

/// A call the shop's policy does not cover, made with the dev root token.
async fn root(method: reqwest::Method, path: &str, body: Value) -> Value {
    let response = reqwest::Client::new()
        .request(method, format!("{}/v1/{path}", address()))
        .header("X-Vault-Token", "dev-only-token")
        .body(body.to_string())
        .send()
        .await
        .expect("these tests need a Vault set up by vault/init.sh");
    let status = response.status();
    let text = response.text().await.unwrap();
    assert!(status.is_success(), "{path}: {status}: {text}");
    serde_json::from_str(&text).unwrap_or_default()
}

fn refused(result: Result<String, VaultError>) {
    match result {
        Err(VaultError::Status(status, _)) => assert_eq!(status.as_u16(), 400),
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[tokio::test]
async fn a_text_comes_back_from_its_ciphertext() {
    let vault = shop();
    let ciphertext = vault.encrypt("customer-1", "Ada Lovelace").await.unwrap();
    assert!(ciphertext.starts_with("vault:v"), "{ciphertext}");
    assert!(!ciphertext.contains("Lovelace"));
    let plaintext = vault.decrypt("customer-1", &ciphertext).await.unwrap();
    assert_eq!(plaintext, "Ada Lovelace");
}

#[tokio::test]
async fn a_ciphertext_is_refused_under_another_context() {
    let vault = shop();
    let ciphertext = vault.encrypt("customer-1", "Ada").await.unwrap();
    refused(vault.decrypt("customer-2", &ciphertext).await);
    refused(vault.rewrap("customer-2", &ciphertext).await);
}

#[tokio::test]
async fn an_hmac_is_stable_and_carries_its_purpose() {
    let vault = shop();
    let index = vault.email_index("Ada@Example.org").await.unwrap();
    assert_eq!(vault.email_index("ada@example.ORG").await.unwrap(), index);
    let code = vault.code_hmac("customer-1", "123456").await.unwrap();
    assert_eq!(vault.code_hmac("customer-1", "123456").await.unwrap(), code);
    assert_ne!(vault.code_hmac("customer-2", "123456").await.unwrap(), code);

    // The input Vault saw, pinned: stored indexes depend on it.
    for (input, expected) in [
        ("email:ada@example.org", &index),
        ("code:customer-1:123456", &code),
    ] {
        let body = json!({"input": STANDARD.encode(input)});
        let path = "transit/hmac/shop-email-index";
        let answer = root(reqwest::Method::POST, path, body).await;
        assert_eq!(answer["data"]["hmac"], **expected, "{input}");
    }
}

#[tokio::test]
async fn rewrap_moves_a_ciphertext_to_the_latest_key_version() {
    let vault = shop();
    let old = vault.encrypt("customer-1", "Ada").await.unwrap();
    let before = vault.key_version().await.unwrap();
    let path = "transit/keys/shop-pii/rotate";
    root(reqwest::Method::POST, path, json!({})).await;

    let version = vault.key_version().await.unwrap();
    assert!(version > before, "{version} after {before}");
    let new = vault.rewrap("customer-1", &old).await.unwrap();
    assert!(new.starts_with(&format!("vault:v{version}:")), "{new}");
    assert_eq!(vault.decrypt("customer-1", &new).await.unwrap(), "Ada");
}

/// A role whose tokens live seconds: the client has to renew its token and,
/// past the max TTL, log in again. The secret id is destroyed for the first
/// wait, so only a renewal gets through it.
#[tokio::test]
async fn the_token_is_renewed_and_replaced_before_it_dies() {
    use reqwest::Method;

    let role = "auth/approle/role/shop-short";
    let settings = json!({"token_policies": "shop", "token_ttl": "3s", "token_max_ttl": "6s"});
    root(Method::POST, role, settings).await;
    let id = root(Method::GET, &format!("{role}/role-id"), json!({})).await;
    let secret = root(Method::POST, &format!("{role}/secret-id"), json!({})).await;
    let secret = json!({"secret_id": secret["data"]["secret_id"]});
    let vault = client(
        id["data"]["role_id"].as_str().unwrap(),
        secret["secret_id"].as_str().unwrap(),
    );
    // Past two thirds of the TTL and short of its end.
    let late = Duration::from_millis(2300);

    vault.key_version().await.unwrap();
    let destroy = format!("{role}/secret-id/destroy");
    root(Method::POST, &destroy, secret.clone()).await;
    tokio::time::sleep(late).await;
    vault.key_version().await.unwrap();

    // Registered again: at the max TTL only a new login gets through.
    let register = format!("{role}/custom-secret-id");
    root(Method::POST, &register, secret).await;
    for _ in 0..2 {
        tokio::time::sleep(late).await;
        vault.key_version().await.unwrap();
    }
}

#[tokio::test]
async fn wrong_credentials_are_refused() {
    refused(
        client("shop-dev-role-id", "wrong")
            .encrypt("customer-1", "Ada")
            .await,
    );
}

/// Serves `router`, or nothing at all: a bound and never accepted socket.
async fn stand_in(router: Option<Router>) -> (String, Option<TcpListener>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    match router {
        Some(router) => {
            tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
            (address, None)
        }
        None => (address, Some(listener)),
    }
}

#[tokio::test]
async fn a_call_gives_up_after_the_limit_login_included() {
    let limit = Duration::from_millis(500);
    // Each answer alone is within the limit; login and encrypt together are not.
    let slow_login = Router::new().route(
        "/v1/auth/approle/login",
        post(async move || {
            tokio::time::sleep(limit * 4 / 5).await;
            axum::Json(json!({"auth": {"client_token": "t", "lease_duration": 60}}))
        }),
    );
    let slow = slow_login.route(
        "/v1/transit/encrypt/shop-pii",
        post(async move || {
            tokio::time::sleep(limit * 4 / 5).await;
            axum::Json(json!({"data": {"ciphertext": "vault:v1:late"}}))
        }),
    );
    for router in [None, Some(slow)] {
        let (address, _silent) = stand_in(router).await;
        let vault = Vault::new(&address, "role", "secret", limit).unwrap();
        let started = Instant::now();
        let result = vault.encrypt("customer-1", "Ada").await;
        assert!(
            matches!(result, Err(VaultError::Unavailable(_))),
            "{result:?}"
        );
        assert!(started.elapsed() < limit * 3 / 2, "{:?}", started.elapsed());
    }
}

#[tokio::test]
async fn a_failure_names_the_api_path_and_nothing_else() {
    let login = Router::new().route(
        "/v1/auth/approle/login",
        post(async || axum::Json(json!({"auth": {"client_token": "t", "lease_duration": 60}}))),
    );
    let empty = login.clone().route(
        "/v1/transit/encrypt/shop-pii",
        post(async || axum::Json(json!({}))),
    );
    for (router, expected) in [
        (Router::new(), "auth/approle/login: answered 404 Not Found"),
        (login, "transit/encrypt/shop-pii: answered 404 Not Found"),
        (
            empty,
            "transit/encrypt/shop-pii: unexpected answer: no /data/ciphertext",
        ),
    ] {
        let (address, _) = stand_in(Some(router)).await;
        let vault = Vault::new(&address, "role", "secret", LIMIT).unwrap();
        let error = vault.encrypt("customer-1", "Ada").await.unwrap_err();
        assert_eq!(error.to_string(), expected);
    }
}

#[tokio::test]
async fn a_refused_token_is_replaced_by_a_new_login() {
    let logins = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&logins);
    let router = Router::new()
        .route(
            "/v1/auth/approle/login",
            post(async move || {
                let token = format!("t{}", counter.fetch_add(1, Ordering::SeqCst));
                axum::Json(json!({"auth": {"client_token": token, "lease_duration": 60}}))
            }),
        )
        .route(
            "/v1/transit/encrypt/shop-pii",
            post(async |headers: HeaderMap| {
                // The first token is revoked.
                if headers["X-Vault-Token"] == "t0" {
                    return Err(StatusCode::FORBIDDEN);
                }
                Ok(axum::Json(json!({"data": {"ciphertext": "vault:v1:x"}})))
            }),
        );
    let (address, _) = stand_in(Some(router)).await;
    let vault = Vault::new(&address, "role", "secret", LIMIT).unwrap();

    let first = vault.encrypt("customer-1", "Ada").await;
    assert!(
        matches!(first, Err(VaultError::Status(StatusCode::FORBIDDEN, _))),
        "{first:?}"
    );
    vault.encrypt("customer-1", "Ada").await.unwrap();
    assert_eq!(logins.load(Ordering::SeqCst), 2);
}
