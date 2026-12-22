//! Hawk sessions, the profile and logout. What a request is refused for before
//! any service is asked needs none. The other tests need the stand's Postgres,
//! migrated, and Vault.

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::Router;
use axum::body::Bytes;
use axum::http::{HeaderMap, Method, StatusCode, Uri};
use common::hawk_client::{self, Request};
use common::{PASSWORD, closed, confirm, hex, post, register, shop, spawn, stand_config, start};
use serde_json::{Value, json};
use shop::config::ServeConfig;

const ME: &str = "/api/v1/me";
const CURRENT: &str = "/api/v1/sessions/current";

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// A request of `shop`, signed now with a nonce of its own.
fn request(shop: &str, method: &'static str, path: &'static str) -> Request {
    static NONCE: AtomicU32 = AtomicU32::new(0);
    let (host, port) = shop.rsplit_once(':').unwrap();
    Request {
        method,
        path,
        host: host.to_owned(),
        port: port.parse().unwrap(),
        body: "",
        ts: now(),
        nonce: format!("nonce-{}", NONCE.fetch_add(1, Ordering::Relaxed)),
    }
}

/// The status and the body of `signed` sent with this `Authorization`.
async fn send(shop: &str, signed: &Request, authorization: Option<&str>) -> (u16, Value) {
    let method = signed.method.parse().unwrap();
    let mut request = reqwest::Client::new()
        .request(method, format!("http://{shop}{}", signed.path))
        .header("content-type", "application/json; charset=utf-8")
        .body(signed.body);
    if let Some(authorization) = authorization {
        request = request.header("authorization", authorization);
    }
    let response = request.send().await.unwrap();
    let status = response.status().as_u16();
    let body = response.text().await.unwrap();
    (status, serde_json::from_str(&body).unwrap_or_default())
}

struct Session {
    shop: String,
    id: String,
    key: String,
}

impl Session {
    async fn call(&self, signed: &Request) -> (u16, Value) {
        let header = hawk_client::header(&self.id, &self.key, signed);
        send(&self.shop, signed, Some(&header)).await
    }

    async fn get_me(&self) -> u16 {
        self.call(&request(&self.shop, "GET", ME)).await.0
    }
}

/// Logs a confirmed customer in.
async fn login(shop: &str, email: &str) -> Session {
    let (finish, proof) = start(shop, email, PASSWORD).await;
    let (status, answer) = post(shop, "auth/srp/finish", &finish.to_string()).await;
    assert_eq!(status, 200, "{answer}");
    Session {
        shop: shop.to_owned(),
        id: answer["session_id"].as_str().unwrap().to_owned(),
        key: hex(&proof.key),
    }
}

/// A shop over the stand with one confirmed customer logged in.
async fn logged_in(config: &ServeConfig) -> (String, String, Session) {
    let shop = spawn(shop::app(config).await.unwrap()).await;
    let (id, email) = register(&shop).await;
    confirm(&id).await;
    let session = login(&shop, &email).await;
    (id, email, session)
}

fn unauthorized(answer: &(u16, Value)) {
    assert_eq!(
        (answer.0, &answer.1["error"]["code"]),
        (401, &json!("unauthorized")),
        "{answer:?}"
    );
}

#[tokio::test]
async fn a_request_without_a_readable_signature_is_401() {
    let shop = shop(&closed().await, &closed().await).await;
    let hostile = [
        "",
        "Bearer token",
        "Hawk",
        "Hawk id=",
        r#"Hawk id="none", ts="1", nonce="n", mac="AAAA""#,
        // Past what a time holds, also without the commas.
        r#"Hawk id="none", ts="18446744073709551615", nonce="n", mac="AAAA""#,
        r#"Hawk id="none"ts="18446744073709551615"nonce="n"mac="AAAA""#,
        r#"Hawk ts ="+18446744073709551615""#,
    ];
    for (method, path) in [("GET", ME), ("DELETE", CURRENT)] {
        let signed = request(&shop, method, path);
        unauthorized(&send(&shop, &signed, None).await);
        for header in hostile {
            unauthorized(&send(&shop, &signed, Some(header)).await);
        }
        let header = hawk_client::header("none", &"0".repeat(64), &signed);
        unauthorized(&send(&shop, &signed, Some(&header)).await);
    }
}

#[tokio::test]
async fn the_profile_is_decrypted_for_a_signed_request() {
    let (id, email, session) = logged_in(&stand_config().await).await;
    let (status, answer) = session.call(&request(&session.shop, "GET", ME)).await;
    assert_eq!(
        (status, answer),
        (
            200,
            json!({"id": id, "email": email, "name": "Ada Lovelace", "phone": "+371 20000000"})
        )
    );
}

#[tokio::test]
async fn a_signature_covers_the_key_the_request_and_the_time() {
    let (_, _, session) = logged_in(&stand_config().await).await;
    let shop = session.shop.clone();
    let good = || request(&shop, "GET", ME);

    let another = Session {
        shop: shop.clone(),
        id: session.id.clone(),
        key: "0".repeat(64),
    };
    unauthorized(&another.call(&good()).await);

    // Signed as one request, sent as another.
    let changed: [fn(&mut Request); 5] = [
        |signed| signed.method = "DELETE",
        |signed| signed.path = "/api/v1/me?x=1",
        |signed| signed.host = "shop.example".to_owned(),
        |signed| signed.port += 1,
        |signed| signed.body = "{}",
    ];
    for (number, change) in changed.into_iter().enumerate() {
        let sent = good();
        let mut signed = sent.clone();
        change(&mut signed);
        let header = hawk_client::header(&session.id, &session.key, &signed);
        let answer = send(&shop, &sent, Some(&header)).await;
        assert_eq!(answer.0, 401, "change {number}: {answer:?}");
    }

    // The payload hash is required.
    let signed = good();
    let header = hawk_client::header(&session.id, &session.key, &signed);
    let (before, rest) = header.split_once("hash=\"").unwrap();
    let (_, after) = rest.split_once("\", ").unwrap();
    unauthorized(&send(&shop, &signed, Some(&format!("{before}{after}"))).await);

    for (offset, expected) in [(-90_i64, 401), (-30, 200), (30, 200), (90, 401)] {
        let mut signed = good();
        signed.ts = signed.ts.checked_add_signed(offset).unwrap();
        assert_eq!(session.call(&signed).await.0, expected, "{offset} s");
    }
}

#[tokio::test]
async fn a_nonce_works_once() {
    let (_, _, session) = logged_in(&stand_config().await).await;
    let signed = request(&session.shop, "GET", ME);
    // A refused request does not spend the nonce.
    let header = hawk_client::header(&session.id, &"0".repeat(64), &signed);
    unauthorized(&send(&session.shop, &signed, Some(&header)).await);

    let header = hawk_client::header(&session.id, &session.key, &signed);
    let mut tries = tokio::task::JoinSet::new();
    for _ in 0..10 {
        let (shop, signed, header) = (session.shop.clone(), signed.clone(), header.clone());
        tries.spawn(async move { send(&shop, &signed, Some(&header)).await.0 });
    }
    let mut statuses = tries.join_all().await;
    statuses.sort_unstable();
    assert_eq!(statuses, [vec![200], vec![401; 9]].concat());
}

#[tokio::test]
async fn a_nonce_is_any_text_of_up_to_64_bytes() {
    let (_, _, session) = logged_in(&stand_config().await).await;
    // A number as large as a `ts` must not be.
    for (nonce, expected) in [
        ("18446744073709551615".to_owned(), 200),
        ("n".repeat(64), 200),
        ("n".repeat(65), 401),
    ] {
        let mut signed = request(&session.shop, "GET", ME);
        signed.nonce = nonce.clone();
        assert_eq!(session.call(&signed).await.0, expected, "{nonce}");
    }
}

#[tokio::test]
async fn the_scheme_is_read_in_any_case() {
    let (_, _, session) = logged_in(&stand_config().await).await;
    let signed = request(&session.shop, "GET", ME);
    let header = hawk_client::header(&session.id, &session.key, &signed);
    let header = header.replacen("Hawk", "hawk", 1);
    assert_eq!(send(&session.shop, &signed, Some(&header)).await.0, 200);
}

#[tokio::test]
async fn a_logout_ends_its_session_only() {
    let (_, email, first) = logged_in(&stand_config().await).await;
    let second = login(&first.shop, &email).await;
    let signed = request(&first.shop, "DELETE", CURRENT);
    assert_eq!(first.call(&signed).await, (204, Value::Null));
    assert_eq!(first.get_me().await, 401);
    assert_eq!(second.get_me().await, 200);
}

#[tokio::test]
async fn a_session_does_not_outlive_its_lifetime() {
    let mut config = stand_config().await;
    config.session_ttl = Duration::from_secs(1);
    let (_, _, session) = logged_in(&config).await;
    assert_eq!(session.get_me().await, 200);
    tokio::time::sleep(Duration::from_millis(1200)).await;
    assert_eq!(session.get_me().await, 401);
}

#[tokio::test]
async fn the_profile_is_503_while_vault_cannot_decrypt() {
    let mut config = stand_config().await;
    let down = Arc::new(AtomicBool::new(false));
    let vault = proxy(config.vault_addr.clone(), down.clone());
    config.vault_addr = format!("http://{}", spawn(vault).await);
    let (_, _, session) = logged_in(&config).await;

    down.store(true, Ordering::Relaxed);
    let (status, answer) = session.call(&request(&session.shop, "GET", ME)).await;
    assert_eq!(
        (status, &answer["error"]["code"]),
        (503, &json!("vault_unavailable"))
    );
}

/// Passes requests on to Vault, until `down`.
fn proxy(vault: String, down: Arc<AtomicBool>) -> Router {
    Router::new().fallback(
        async move |method: Method, uri: Uri, headers: HeaderMap, body: Bytes| {
            if down.load(Ordering::Relaxed) {
                return (StatusCode::SERVICE_UNAVAILABLE, String::new());
            }
            let response = reqwest::Client::new()
                .request(method, format!("{vault}{uri}"))
                .headers(headers)
                .body(body)
                .send()
                .await
                .unwrap();
            (response.status(), response.text().await.unwrap())
        },
    )
}
