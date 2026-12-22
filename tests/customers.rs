//! Registration. What is refused before Vault or Postgres is asked, and the
//! answer while Vault is down, need no service. The last test needs the stand's
//! Postgres, migrated, and Vault, at `DATABASE_URL` and `VAULT_ADDR` or the
//! stand's addresses. The rest is covered by the acceptance run.

mod common;

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use common::{closed, shop, spawn};
use serde_json::{Value, json};
use shop::config::ServeConfig;

async fn post(shop: &str, path: &str, body: &str) -> (u16, Value) {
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

fn customer(field: &str, value: Value) -> String {
    let mut body = json!({
        "email": "ada@example.com",
        "name": "Ada Lovelace",
        "phone": "+371 20000000",
        "salt": "00ff",
        "verifier": "1234abc",
    });
    body[field] = value;
    body.to_string()
}

#[tokio::test]
async fn a_malformed_request_is_422() {
    let shop = shop(&closed().await, &closed().await).await;
    let long = "a".repeat(2000);
    let bodies = [
        "not json".to_owned(),
        "{}".to_owned(),
        customer("email", json!("ada")),
        customer("email", json!("ada@example.com\r\nBcc: eve@example.com")),
        customer("email", json!(format!("{long}@example.com"))),
        customer("name", json!("  ")),
        customer("name", json!(long)),
        customer("phone", json!("")),
        customer("phone", json!("1\n2")),
        customer("salt", json!("0f0")),
        customer("salt", json!("zz")),
        customer("salt", json!("")),
        customer("verifier", json!("xyz")),
        customer("verifier", json!(long)),
        customer("verifier", json!(null)),
        customer("extra", json!(1)),
        // Past the limit of a body.
        customer("name", json!("a".repeat(20_000))),
    ];
    for body in bodies {
        let (status, answer) = post(&shop, "customers", &body).await;
        assert_eq!(status, 422, "{body}: {answer}");
        assert_eq!(answer["error"]["code"], "invalid_request", "{body}");
    }
    for path in ["customers/confirm", "customers/resend-code"] {
        let (status, answer) = post(&shop, path, "{}").await;
        assert_eq!(
            (status, &answer["error"]["code"]),
            (422, &json!("invalid_request"))
        );
    }
}

#[tokio::test]
async fn while_vault_is_down_every_route_answers_503() {
    let shop = shop(&closed().await, &closed().await).await;
    for (path, body) in [
        ("customers", customer("name", json!("Ada"))),
        (
            "customers/confirm",
            json!({"email": "ada@example.com", "code": "123456"}).to_string(),
        ),
        (
            "customers/resend-code",
            json!({"email": "ada@example.com"}).to_string(),
        ),
    ] {
        let (status, answer) = post(&shop, path, &body).await;
        assert_eq!(
            (status, &answer["error"]["code"]),
            (503, &json!("vault_unavailable")),
            "{path}"
        );
    }
}

/// A shop over the stand, with its own `AppRole`. No letter leaves it.
async fn stand_shop() -> String {
    let env = |name, default: &str| std::env::var(name).unwrap_or_else(|_| default.to_owned());
    let config = ServeConfig {
        listen: "127.0.0.1:0".parse().unwrap(),
        database_url: env("DATABASE_URL", "postgres://shop:shop@127.0.0.1:5432/shop"),
        vault_addr: env("VAULT_ADDR", "http://127.0.0.1:8200"),
        vault_role_id: "shop-dev-role-id".to_owned(),
        vault_secret_id: "shop-dev-secret-id".to_owned(),
        upstream_timeout: Duration::from_secs(5),
        smtp_url: format!("smtp://{}", closed().await),
        code_ttl: Duration::from_secs(900),
        code_attempts: 5,
    };
    spawn(shop::app(&config).await.unwrap()).await
}

#[tokio::test]
async fn codes_tried_at_the_same_time_share_the_attempts() {
    let shop = stand_shop().await;
    // The database outlives the run.
    let run = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    let email = format!("parallel-{}@example.com", run.as_nanos());
    let confirm = json!({"email": email, "code": "wrong!"}).to_string();

    // An address nobody registered.
    let (status, answer) = post(&shop, "customers/confirm", &confirm).await;
    assert_eq!(
        (status, &answer["error"]["code"]),
        (422, &json!("code_invalid"))
    );
    let resend = json!({"email": email}).to_string();
    assert_eq!(post(&shop, "customers/resend-code", &resend).await.0, 202);

    let body = customer("email", json!(email));
    assert_eq!(post(&shop, "customers", &body).await.0, 201);
    let mut tries = tokio::task::JoinSet::new();
    for _ in 0..20 {
        let (shop, confirm) = (shop.clone(), confirm.clone());
        tries.spawn(async move { post(&shop, "customers/confirm", &confirm).await });
    }
    let answers = tries.join_all().await;
    let count = |code: &str| {
        answers
            .iter()
            .filter(|(_, answer)| answer["error"]["code"] == code)
            .count()
    };
    assert_eq!(
        (count("code_invalid"), count("attempts_exceeded")),
        (5, 15),
        "{answers:?}"
    );
}
