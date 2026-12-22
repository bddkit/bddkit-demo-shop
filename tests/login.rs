//! SRP login. What is answered before Vault or Postgres is asked, and while
//! Vault is down, needs no service. The other tests need the stand's Postgres,
//! migrated, and Vault. The arithmetic is tested next to it, in `src/login.rs`.

mod common;

use std::time::Duration;

use common::{PASSWORD, closed, confirm, hex, post, register, shop, spawn, stand_config, start};
use serde_json::{Value, json};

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

    let (finish, proof) = start(&shop, &email, PASSWORD).await;
    let m2 = hex(&proof.m2);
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
