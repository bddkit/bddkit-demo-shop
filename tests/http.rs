//! The API without its services: closed ports and a stand-in for Vault. The
//! healthy path needs a real Postgres and is covered by the acceptance run.

use std::time::{Duration, Instant};

use axum::Router;
use axum::http::StatusCode;
use axum::routing::get;
use serde_json::{Value, json};
use shop::config::ServeConfig;
use tokio::net::TcpListener;

const TIMEOUT: Duration = Duration::from_millis(500);

/// An address that refuses connections.
async fn closed() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    listener.local_addr().unwrap().to_string()
}

async fn spawn(app: Router) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap().to_string();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    address
}

async fn vault(status: StatusCode) -> String {
    spawn(Router::new().route("/v1/sys/health", get(async move || status))).await
}

async fn shop(postgres: &str, vault: &str) -> String {
    let config = ServeConfig {
        listen: "127.0.0.1:0".parse().unwrap(),
        database_url: format!("postgres://shop:shop@{postgres}/shop"),
        vault_addr: format!("http://{vault}"),
        vault_role_id: "role".to_owned(),
        vault_secret_id: "secret".to_owned(),
        upstream_timeout: TIMEOUT,
    };
    spawn(shop::app(&config).await.unwrap()).await
}

async fn call(method: reqwest::Method, shop: &str, path: &str) -> (u16, Value) {
    let response = reqwest::Client::new()
        .request(method, format!("http://{shop}{path}"))
        .send()
        .await
        .unwrap();
    let status = response.status().as_u16();
    let body = response.text().await.unwrap();
    (status, serde_json::from_str(&body).unwrap())
}

async fn health(postgres: &str, vault: &str) -> (u16, Value) {
    let shop = shop(postgres, vault).await;
    call(reqwest::Method::GET, &shop, "/healthz").await
}

fn down(names: &str) -> (u16, Value) {
    let message = format!("not answering: {names}");
    (
        503,
        json!({"error": {"code": "unavailable", "message": message}}),
    )
}

#[tokio::test]
async fn healthz_names_both_when_both_are_down() {
    let answer = health(&closed().await, &closed().await).await;
    assert_eq!(answer, down("postgres, vault"));
}

#[tokio::test]
async fn healthz_names_only_what_is_down() {
    let answer = health(&closed().await, &vault(StatusCode::OK).await).await;
    assert_eq!(answer, down("postgres"));
}

#[tokio::test]
async fn a_sealed_vault_is_down() {
    let sealed = vault(StatusCode::SERVICE_UNAVAILABLE).await;
    let answer = health(&closed().await, &sealed).await;
    assert_eq!(answer, down("postgres, vault"));
}

#[tokio::test]
async fn a_dependency_that_hangs_is_down_after_the_timeout() {
    // Bound and never accepted: the connection opens and nothing answers.
    let silent = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = silent.local_addr().unwrap().to_string();
    let started = Instant::now();
    let answer = health(&address, &address).await;
    assert_eq!(answer, down("postgres, vault"));
    assert!(started.elapsed() < TIMEOUT * 4, "{:?}", started.elapsed());
}

#[tokio::test]
async fn router_refusals_have_the_error_shape() {
    let shop = shop(&closed().await, &closed().await).await;
    for (method, path, status, code) in [
        (reqwest::Method::GET, "/nowhere", 404, "not_found"),
        (reqwest::Method::POST, "/healthz", 405, "method_not_allowed"),
        (
            reqwest::Method::POST,
            "/api/v1/products",
            405,
            "method_not_allowed",
        ),
    ] {
        let (got, body) = call(method, &shop, path).await;
        assert_eq!(got, status);
        assert_eq!(body["error"]["code"], code);
        assert!(body["error"]["message"].is_string(), "{body}");
    }
}

#[tokio::test]
async fn a_malformed_catalog_filter_is_422() {
    // Refused before the database is asked: nothing listens on it.
    let shop = shop(&closed().await, &closed().await).await;
    for query in [
        "price_min=cheap",
        "price_max=-1",
        "price_min=",
        "price_max=1.5",
        "sort=rating",
        "page=0",
        "page=one",
        "per_page=0",
        "per_page=101",
        "attr.=red",
        "colour=red",
        "category=books&category=home",
        "q=%00",
        "category=%00",
        "attr.size=%00",
        "attr.%00=XS",
    ] {
        let path = format!("/api/v1/products?{query}");
        let (status, body) = call(reqwest::Method::GET, &shop, &path).await;
        assert_eq!(status, 422, "{query}: {body}");
        assert_eq!(body["error"]["code"], "invalid_filter", "{query}");
        assert!(body["error"]["message"].is_string(), "{body}");
    }
}

#[tokio::test]
async fn a_slug_no_product_can_have_is_404() {
    let shop = shop(&closed().await, &closed().await).await;
    for path in ["/api/v1/products/%00", "/api/v1/products/%FF"] {
        let (status, body) = call(reqwest::Method::GET, &shop, path).await;
        assert_eq!((status, &body["error"]["code"]), (404, &json!("not_found")));
    }
}

#[tokio::test]
async fn the_catalog_answers_503_while_postgres_is_down() {
    let shop = shop(&closed().await, &closed().await).await;
    for path in [
        "/api/v1/categories",
        "/api/v1/products",
        "/api/v1/products/amber-lamp",
    ] {
        let (status, body) = call(reqwest::Method::GET, &shop, path).await;
        assert_eq!(
            (status, &body["error"]["code"]),
            (503, &json!("unavailable"))
        );
    }
}
