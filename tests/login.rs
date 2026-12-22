//! SRP login. What is answered before Vault or Postgres is asked, and while
//! Vault is down, needs no service. The other tests need the stand's Postgres,
//! migrated, and Vault. The arithmetic is tested next to it, in `src/login.rs`.

mod common;

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use common::{closed, database_url, post, shop, spawn, srp_client, stand_config};
use num_bigint::BigUint;
use sea_orm::{ConnectionTrait, Database};
use serde_json::{Value, json};

const PASSWORD: &str = "correct horse";
/// A zero byte in front: the salt is bytes, not a number.
const SALT: [u8; 3] = [0x00, 0xff, 0x10];

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn refusal(status: u16, code: &str) -> (u16, Value) {
    (status, json!(code))
}

async fn outcome(shop: &str, path: &str, body: &Value) -> (u16, Value) {
    let (status, answer) = post(shop, path, &body.to_string()).await;
    (status, answer["error"]["code"].clone())
}

#[tokio::test]
async fn a_malformed_request_is_422_and_an_unknown_login_is_401() {
    let shop = shop(&closed().await, &closed().await).await;
    let finish = |a: &str, m1: &str| json!({"login_id": "none", "a": a, "m1": m1});
    for (path, body) in [
        ("auth/srp/start", json!({})),
        ("auth/srp/start", json!({"email": "a@b.c", "password": "x"})),
        ("auth/srp/finish", json!({"login_id": "none"})),
        ("auth/srp/finish", finish("xy", "1")),
        ("auth/srp/finish", finish("1", "")),
        ("auth/srp/finish", finish(&"1".repeat(1025), "1")),
        ("auth/srp/finish", finish("1", &"1".repeat(65))),
    ] {
        assert_eq!(
            outcome(&shop, path, &body).await,
            refusal(422, "invalid_request"),
            "{body}"
        );
    }
    assert_eq!(
        outcome(&shop, "auth/srp/finish", &finish("1", "1")).await,
        refusal(401, "invalid_credentials")
    );
    assert_eq!(
        outcome(&shop, "auth/srp/start", &json!({"email": "a@b.c"})).await,
        refusal(503, "vault_unavailable")
    );
}

/// A new pending customer: the id, and the address as registered, in mixed case.
async fn register(shop: &str) -> (String, String) {
    // The database outlives the run.
    let run = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    let email = format!("Login-{}@Example.com", run.as_nanos());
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

/// Starts a login and returns the body that finishes it, with the expected M2.
async fn start(shop: &str, email: &str, password: &str) -> (Value, String) {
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
    (finish, hex(&proof.m2))
}

/// The letter goes nowhere here: the state is set in the database.
async fn confirm(id: &str) {
    let db = Database::connect(database_url()).await.unwrap();
    let done = db
        .execute_unprepared(&format!(
            "UPDATE customers SET status = 'confirmed', confirmed_at = now() WHERE id = '{id}'"
        ))
        .await
        .unwrap();
    assert_eq!(done.rows_affected(), 1);
}

#[tokio::test]
async fn a_login_checks_the_password_then_the_address_and_works_once() {
    let shop = spawn(shop::app(&stand_config().await).await.unwrap()).await;
    let (id, email) = register(&shop).await;
    let path = "auth/srp/finish";
    let invalid = refusal(401, "invalid_credentials");

    let unknown = json!({"email": format!("no-{email}")});
    assert_eq!(outcome(&shop, "auth/srp/start", &unknown).await, invalid);

    // Before the confirmation: 403 only for who knows the password.
    let (wrong, _) = start(&shop, &email, "wrong").await;
    assert_eq!(outcome(&shop, path, &wrong).await, invalid);
    let (right, _) = start(&shop, &email, PASSWORD).await;
    assert_eq!(
        outcome(&shop, path, &right).await,
        refusal(403, "email_not_confirmed")
    );
    assert_eq!(outcome(&shop, path, &right).await, invalid);

    confirm(&id).await;

    let (finish, m2) = start(&shop, &email, PASSWORD).await;
    let (status, answer) = post(&shop, path, &finish.to_string()).await;
    assert_eq!((status, &answer["m2"]), (200, &json!(m2)), "{answer}");
    assert_eq!(answer["session_id"].as_str().map(str::len), Some(32));
    let expires = answer["expires_at"].as_str().unwrap();
    assert!(expires.ends_with('Z') && expires.len() == 20, "{expires}");
    assert_eq!(outcome(&shop, path, &finish).await, invalid);

    // A failed proof spends the login too.
    let (finish, _) = start(&shop, &email, PASSWORD).await;
    let mut spoiled = finish.clone();
    spoiled["m1"] = json!("1");
    assert_eq!(outcome(&shop, path, &spoiled).await, invalid);
    assert_eq!(outcome(&shop, path, &finish).await, invalid);

    // Requests sent at the same time get one session.
    let (finish, _) = start(&shop, &email, PASSWORD).await;
    let mut tries = tokio::task::JoinSet::new();
    for _ in 0..10 {
        let (shop, finish) = (shop.clone(), finish.to_string());
        tries.spawn(async move { post(&shop, path, &finish).await.0 });
    }
    let mut statuses = tries.join_all().await;
    statuses.sort_unstable();
    assert_eq!(statuses, [vec![200], vec![401; 9]].concat());
}

#[tokio::test]
async fn a_login_does_not_outlive_its_lifetime() {
    let mut config = stand_config().await;
    config.login_ttl = Duration::from_millis(200);
    let shop = spawn(shop::app(&config).await.unwrap()).await;
    let (_, email) = register(&shop).await;
    let (finish, _) = start(&shop, &email, PASSWORD).await;
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(
        outcome(&shop, "auth/srp/finish", &finish).await,
        refusal(401, "invalid_credentials")
    );
}
