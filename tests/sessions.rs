//! Hawk sessions, the profile and logout. What a request is refused for before
//! any service is asked needs none. The other tests need the stand's Postgres,
//! migrated, and Vault.

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use axum::Router;
use axum::body::Bytes;
use axum::http::{HeaderMap, Method, StatusCode, Uri};
use common::hawk_client::{self, Request};
use common::{Session, logged_in, login, request, send};
use common::{closed, shop, spawn, stand_config};
use serde_json::{Value, json};

const ME: &str = "/api/v1/me";
const CURRENT: &str = "/api/v1/sessions/current";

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
        // Over the limit of a body: still 401, signed or not.
        let mut large = signed.clone();
        large.body = "x".repeat(17 * 1024).leak();
        unauthorized(&send(&shop, &large, None).await);
        unauthorized(&send(&shop, &large, Some(&header)).await);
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

/// The status of `GET /me` sent for `Host: shop.test`, without a port, and
/// signed for `port`.
async fn me_of_shop_test(session: &Session, port: u16, proto: Option<&str>) -> u16 {
    let mut signed = request(&session.shop, "GET", ME);
    signed.host = "shop.test".to_owned();
    signed.port = port;
    let header = hawk_client::header(&session.id, &session.key, &signed);
    let mut request = reqwest::Client::new()
        .get(format!("http://{}{ME}", session.shop))
        .header("host", "shop.test")
        .header("content-type", "application/json; charset=utf-8")
        .header("authorization", header);
    if let Some(proto) = proto {
        request = request.header("x-forwarded-proto", proto);
    }
    request.send().await.unwrap().status().as_u16()
}

#[tokio::test]
async fn a_host_without_a_port_means_443_behind_an_https_proxy() {
    let (_, _, session) = logged_in(&stand_config().await).await;
    assert_eq!(me_of_shop_test(&session, 443, Some("https")).await, 200);
    assert_eq!(me_of_shop_test(&session, 80, Some("https")).await, 401);
    assert_eq!(me_of_shop_test(&session, 80, Some("http")).await, 200);
    assert_eq!(me_of_shop_test(&session, 80, None).await, 200);
    assert_eq!(me_of_shop_test(&session, 443, None).await, 401);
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
