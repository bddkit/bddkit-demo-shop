//! The API without its services: closed ports and a stand-in for Vault. The
//! healthy path needs a real Postgres and is covered by the acceptance run.

mod common;

use std::time::Instant;

use axum::Router;
use axum::http::StatusCode;
use axum::routing::get;
use serde_json::{Value, json};
use tokio::net::TcpListener;

use common::{TIMEOUT, closed, shop, shop_with_pages, spawn};

async fn vault(status: StatusCode) -> String {
    spawn(Router::new().route("/v1/sys/health", get(async move || status))).await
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
async fn ten_attribute_filters_are_the_most() {
    let shop = shop(&closed().await, &closed().await).await;
    // Ten pass the check and fail at Postgres, which is closed.
    for (count, status, code) in [(10, 503, "unavailable"), (11, 422, "invalid_filter")] {
        let query: Vec<String> = (0..count).map(|i| format!("attr.a{i}=x")).collect();
        let path = format!("/api/v1/products?{}", query.join("&"));
        let (got, body) = call(reqwest::Method::GET, &shop, &path).await;
        assert_eq!((got, &body["error"]["code"]), (status, &json!(code)));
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

/// A built storefront as the shop sees it: a page and one asset.
fn pages(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("shop-pages-{}-{name}", std::process::id()));
    std::fs::create_dir_all(dir.join("assets")).unwrap();
    std::fs::write(dir.join("index.html"), "<title>the page</title>").unwrap();
    std::fs::write(dir.join("assets/app.js"), "let a;").unwrap();
    dir
}

#[tokio::test]
async fn any_path_of_the_storefront_returns_the_page() {
    let dir = pages("page");
    let shop = shop_with_pages(&closed().await, &closed().await, Some(dir.clone())).await;
    // `/apiary` is a page: only whole segments are the API's.
    // A redirect would be followed to the page and pass unseen.
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();
    for path in [
        "/",
        "/cart",
        "/products/amber-lamp",
        "/apiary",
        "/assets",
        "//assets",
    ] {
        let response = client
            .get(format!("http://{shop}{path}"))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 200, "{path}");
        assert_eq!(
            response.headers()["content-security-policy"],
            "default-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'self'",
        );
        assert_eq!(response.headers()["cache-control"], "no-cache");
        assert_eq!(response.headers()["x-content-type-options"], "nosniff");
        assert_eq!(response.text().await.unwrap(), "<title>the page</title>");
    }
    let response = reqwest::get(format!("http://{shop}/assets/app.js"))
        .await
        .unwrap();
    assert_eq!(response.headers()["content-type"], "text/javascript");
    assert_eq!(response.text().await.unwrap(), "let a;");
    std::fs::remove_dir_all(dir).unwrap();
}

#[tokio::test]
async fn the_api_stays_json_beside_the_storefront() {
    let dir = pages("api");
    let shop = shop_with_pages(&closed().await, &closed().await, Some(dir.clone())).await;
    for (method, path) in [
        (reqwest::Method::GET, "/api"),
        (reqwest::Method::GET, "/api/"),
        (reqwest::Method::GET, "/api/v1/nowhere"),
        (reqwest::Method::GET, "/webhooks"),
        (reqwest::Method::GET, "/webhooks/nowhere"),
        (reqwest::Method::GET, "/healthz/nowhere"),
        (reqwest::Method::POST, "/cart"),
    ] {
        let (status, body) = call(method, &shop, path).await;
        assert_eq!(
            (status, &body["error"]["code"]),
            (404, &json!("not_found")),
            "{path}"
        );
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[tokio::test]
async fn pages_are_compressed_and_the_api_is_not() {
    let dir = pages("gzip");
    let long = "let a;".repeat(100);
    std::fs::write(dir.join("assets/long.js"), &long).unwrap();
    std::fs::write(dir.join("assets/font.woff2"), &long).unwrap();
    std::fs::write(dir.join("index.html"), &long).unwrap();
    let shop = shop_with_pages(&closed().await, &closed().await, Some(dir.clone())).await;
    // The API is outside the compression layer. The unknown route is refused by
    // the pages' router, so it also checks that the refusal is outside it.
    for (path, encoding) in [
        ("/assets/long.js", Some("gzip")),
        ("/cart", Some("gzip")),
        ("/assets/font.woff2", None),
        ("/api/v1/nowhere", None),
        ("/api/v1/products", None),
    ] {
        let response = get_gzip(&shop, path).await;
        let got = response.headers().get("content-encoding");
        assert_eq!(got.map(|v| v.to_str().unwrap()), encoding, "{path}");
        if encoding.is_some() {
            assert_eq!(response.headers()["vary"], "accept-encoding", "{path}");
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[tokio::test]
async fn only_an_asset_that_is_there_is_kept_for_long() {
    let dir = pages("kept");
    std::fs::write(dir.join("favicon.svg"), "<svg/>").unwrap();
    let shop = shop_with_pages(&closed().await, &closed().await, Some(dir.clone())).await;
    let kept = "public, max-age=31536000, immutable";
    for (path, status, cache) in [
        ("/assets/app.js", 200, kept),
        ("/assets/no-such.js", 404, "no-cache"),
        ("/assets/%2e%2e%2findex.html", 404, "no-cache"),
        ("/assets/", 200, "no-cache"),
        ("/favicon.svg", 200, "no-cache"),
        ("/", 200, "no-cache"),
    ] {
        // Then as a browser that has a copy: the answer is 304.
        for since in [None, Some("Fri, 01 Jan 2100 00:00:00 GMT")] {
            let mut request = reqwest::Client::new().get(format!("http://{shop}{path}"));
            if let Some(date) = since {
                request = request.header("if-modified-since", date);
            }
            let response = request.send().await.unwrap();
            let expected = match (since, status) {
                (Some(_), 200) => 304,
                _ => status,
            };
            assert_eq!(response.status(), expected, "{path} {since:?}");
            assert_eq!(
                response.headers()["cache-control"],
                cache,
                "{path} {since:?}"
            );
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

async fn get_gzip(shop: &str, path: &str) -> reqwest::Response {
    reqwest::Client::new()
        .get(format!("http://{shop}{path}"))
        .header("accept-encoding", "gzip")
        .send()
        .await
        .unwrap()
}

#[tokio::test]
async fn a_folder_without_the_page_stops_the_start() {
    let mut config = common::stand_config().await;
    config.web_dir = Some(std::env::temp_dir().join("shop-no-pages"));
    let error = shop::app(&config).await.unwrap_err().to_string();
    assert!(error.starts_with("SHOP_WEB_DIR "), "{error}");
}
