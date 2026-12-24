//! The provider against local listeners that stand for Vault and for the shop.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use axum::Router;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use payment_provider::{Config, app, signature};
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

async fn spawn(router: Router) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    address
}

/// A Vault that stops answering once `silent` is set.
async fn vault(silent: Arc<AtomicBool>) -> String {
    let login = post(async || axum::Json(json!({"auth": {"client_token": "t"}})));
    let read = get(async move || {
        if silent.load(Ordering::SeqCst) {
            std::future::pending::<()>().await;
        }
        let secrets = json!({"api_secret": "api", "webhook_secret": "hook"});
        axum::Json(json!({"data": {"data": secrets}}))
    });
    spawn(
        Router::new()
            .route("/v1/auth/approle/login", login)
            .route("/v1/secret/data/shop/payment", read),
    )
    .await
}

/// A shop that answers 503 to the first `refusals` webhooks, then 200.
async fn shop(refusals: usize) -> (String, UnboundedReceiver<(String, String)>) {
    let (sent, received) = unbounded_channel();
    let seen = Arc::new(AtomicUsize::new(0));
    let router = Router::new().route(
        "/webhooks/payment",
        post(async move |headers: HeaderMap, body: String| {
            let signature = headers["Payment-Signature"].to_str().unwrap().to_owned();
            sent.send((signature, body)).unwrap();
            if seen.fetch_add(1, Ordering::SeqCst) < refusals {
                StatusCode::SERVICE_UNAVAILABLE
            } else {
                StatusCode::OK
            }
        }),
    );
    (
        format!("{}/webhooks/payment", spawn(router).await),
        received,
    )
}

async fn provider(vault: String, webhook_url: String, delay: Duration) -> String {
    let config = Config {
        public_url: "http://pay.test/".to_owned(),
        webhook_url,
        result_delay: delay,
        vault_addr: vault,
        vault_role_id: "role".to_owned(),
        vault_secret_id: "secret".to_owned(),
    };
    spawn(app(config).unwrap()).await
}

/// A request with the API secret `secret`; the status and the body.
async fn call(method: reqwest::Method, url: String, secret: &str, body: &Value) -> (u16, Value) {
    let response = reqwest::Client::new()
        .request(method, url)
        .header("Authorization", format!("Bearer {secret}"))
        .header("Content-Type", "application/json")
        .body(body.to_string())
        .send()
        .await
        .unwrap();
    let status = response.status().as_u16();
    (status, response.json().await.unwrap_or_default())
}

async fn create(provider: &str, reference: &str) -> Value {
    let body = json!({"reference": reference, "amount_cents": 1000, "currency": "EUR"});
    let url = format!("{provider}/v1/payments");
    let (status, payment) = call(reqwest::Method::POST, url, "api", &body).await;
    assert_eq!(status, 201, "{payment}");
    payment
}

async fn pay(provider: &str, payment: &Value, card: &str) -> (u16, Value) {
    let url = format!("{provider}/pay/{}", payment["id"].as_str().unwrap());
    call(reqwest::Method::POST, url, "", &json!({"card": card})).await
}

async fn cancel(provider: &str, payment: &Value) -> u16 {
    let id = payment["id"].as_str().unwrap();
    let url = format!("{provider}/v1/payments/{id}/cancel");
    call(reqwest::Method::POST, url, "api", &Value::Null)
        .await
        .0
}

async fn next(received: &mut UnboundedReceiver<(String, String)>) -> (String, String) {
    tokio::time::timeout(Duration::from_secs(10), received.recv())
        .await
        .expect("no delivery")
        .unwrap()
}

/// The `t` of a header that signs `body` with `hook`.
fn signed_at((header, body): &(String, String)) -> u64 {
    let t = header
        .strip_prefix("t=")
        .unwrap()
        .split(',')
        .next()
        .unwrap();
    let t = t.parse().unwrap();
    assert_eq!(*header, signature("hook", t, body));
    t
}

#[tokio::test]
async fn a_503_is_retried_with_a_new_timestamp() {
    let (webhook, mut received) = shop(1).await;
    let silent = Arc::default();
    let provider = provider(vault(silent).await, webhook, Duration::ZERO).await;
    let payment = create(&provider, "order-1").await;
    assert_eq!(pay(&provider, &payment, "4242424242424242").await.0, 202);

    let first = next(&mut received).await;
    let second = next(&mut received).await;
    assert!(signed_at(&second) > signed_at(&first));
    assert_eq!(first.1, second.1, "the same event, the same id");
    let event: Value = serde_json::from_str(&first.1).unwrap();
    assert_eq!(
        event,
        json!({
            "id": event["id"], "type": "payment.paid", "payment_id": payment["id"],
            "reference": "order-1", "amount_cents": 1000, "currency": "EUR",
        })
    );
}

#[tokio::test]
async fn a_delivery_goes_on_while_vault_does_not_answer() {
    let (webhook, mut received) = shop(0).await;
    let silent = Arc::new(AtomicBool::new(false));
    let vault = vault(silent.clone()).await;
    let provider = provider(vault, webhook, Duration::from_millis(200)).await;
    let payment = create(&provider, "order-1").await;
    assert_eq!(pay(&provider, &payment, "4000000000000002").await.0, 202);
    silent.store(true, Ordering::SeqCst);

    let delivery = next(&mut received).await;
    signed_at(&delivery);
    assert!(delivery.1.contains("payment.declined"), "{}", delivery.1);
    // The API secret is the last one read, too.
    create(&provider, "order-2").await;
}

#[tokio::test]
async fn without_any_secret_the_api_is_unavailable() {
    let silent = Arc::new(AtomicBool::new(true));
    let nowhere = "http://127.0.0.1:1".to_owned();
    let provider = provider(vault(silent).await, nowhere, Duration::ZERO).await;
    let url = format!("{provider}/v1/payments/x");
    let (status, _) = call(reqwest::Method::GET, url, "api", &Value::Null).await;
    assert_eq!(status, 503);
}

#[tokio::test]
async fn a_payment_takes_only_what_its_status_allows() {
    let (webhook, mut received) = shop(0).await;
    let silent = Arc::default();
    let delay = Duration::from_millis(500);
    let provider = provider(vault(silent).await, webhook, delay).await;
    let payment = create(&provider, "order-1").await;
    assert_eq!(payment["status"], "open");
    let id = payment["id"].as_str().unwrap();
    assert_eq!(payment["url"], format!("http://pay.test/pay/{id}"));
    assert_eq!(create(&provider, "order-1").await["id"], id);

    let (status, answer) = pay(&provider, &payment, "1111").await;
    assert_eq!(
        (status, &answer["error"]["code"]),
        (422, &json!("unknown_card"))
    );
    assert_eq!(pay(&provider, &payment, "4242424242424242").await.0, 202);
    // While the card is processed.
    assert_eq!(pay(&provider, &payment, "4242424242424242").await.0, 409);
    assert_eq!(cancel(&provider, &payment).await, 409);
    next(&mut received).await;
    // After it was paid.
    assert_eq!(cancel(&provider, &payment).await, 409);

    let other = create(&provider, "order-2").await;
    assert_eq!(cancel(&provider, &other).await, 200);
    assert_eq!(cancel(&provider, &other).await, 200);
    assert_eq!(pay(&provider, &other, "4242424242424242").await.0, 409);
    let unknown = json!({"id": "none"});
    assert_eq!(pay(&provider, &unknown, "4242424242424242").await.0, 404);
    let url = format!("{provider}/v1/payments/{id}");
    let (status, _) = call(reqwest::Method::GET, url, "wrong", &Value::Null).await;
    assert_eq!(status, 401);
}

/// The token expires after 20 minutes and nothing renews it.
#[tokio::test]
async fn a_refused_token_is_replaced_and_the_secrets_are_read_anew() {
    let logins = Arc::new(AtomicUsize::new(0));
    let changed = Arc::new(AtomicBool::new(false));
    let counter = Arc::clone(&logins);
    let login = post(async move || {
        let token = format!("t{}", counter.fetch_add(1, Ordering::SeqCst));
        axum::Json(json!({"auth": {"client_token": token}}))
    });
    let switch = Arc::clone(&changed);
    // Once the secret is changed, the first token is refused.
    let read = get(async move |headers: HeaderMap| {
        let changed = switch.load(Ordering::SeqCst);
        if changed && headers["X-Vault-Token"] == "t0" {
            return Err(StatusCode::FORBIDDEN);
        }
        let api = if changed { "new" } else { "api" };
        let secrets = json!({"api_secret": api, "webhook_secret": "hook"});
        Ok(axum::Json(json!({"data": {"data": secrets}})))
    });
    let vault = spawn(
        Router::new()
            .route("/v1/auth/approle/login", login)
            .route("/v1/secret/data/shop/payment", read),
    )
    .await;
    let nowhere = "http://127.0.0.1:1".to_owned();
    let provider = provider(vault, nowhere, Duration::ZERO).await;
    create(&provider, "order-1").await;

    changed.store(true, Ordering::SeqCst);
    let url = format!("{provider}/v1/payments/x");
    let (status, _) = call(reqwest::Method::GET, url.clone(), "new", &Value::Null).await;
    assert_eq!(status, 404);
    let (status, _) = call(reqwest::Method::GET, url, "api", &Value::Null).await;
    assert_eq!(status, 401);
    assert_eq!(logins.load(Ordering::SeqCst), 2);
}
