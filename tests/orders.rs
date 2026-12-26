//! Orders where a scenario cannot reach: requests at the same time and changes
//! made while the payment is created. A stand-in for the payment provider; needs
//! the stand's Postgres, migrated and seeded, and Vault.

mod common;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::extract::Path;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::post;
use axum::{Json, Router};
use common::{
    Scratch, Session, confirm, database_url, login, register, request, spawn, stand_config,
    webhook_secret,
};
use sea_orm::{ConnectionTrait, Database, DatabaseConnection, DbBackend, Statement};
use serde_json::{Value, json};
use shop::config::ServeConfig;
use uuid::Uuid;

const ADDRESS: &str = r#"{"address":{"recipient":"Ada","line1":"1 Street","city":"Riga","postcode":"LV-1010","country":"LV"}}"#;

/// What the stand-in was asked, and what happens while it creates a payment.
#[derive(Default)]
struct Provider {
    created: Mutex<Vec<String>>,
    cancelled: Mutex<Vec<String>>,
    meanwhile: Mutex<Option<String>>,
    /// The bodies of the requests for a payment.
    asked: Mutex<Vec<Value>>,
    /// The answer to a cancel, 200 when unset.
    closing: Mutex<Option<StatusCode>>,
}

/// A shop over the stand whose payment provider is the stand-in.
async fn shop() -> (String, Arc<Provider>) {
    let (shop, provider, _) = shop_with_config().await;
    (shop, provider)
}

async fn shop_with_config() -> (String, Arc<Provider>, ServeConfig) {
    let provider = Arc::new(Provider::default());
    let (creates, cancels) = (Arc::clone(&provider), Arc::clone(&provider));
    let router = Router::new()
        .route(
            "/v1/payments",
            post(async move |headers: HeaderMap, Json(body): Json<Value>| {
                if headers["authorization"] != "Bearer payment-dev-api-secret" {
                    return Err(StatusCode::UNAUTHORIZED);
                }
                let sql = creates.meanwhile.lock().unwrap().clone();
                if let Some(sql) = sql {
                    execute(&sql).await;
                }
                // Long enough for requests sent at once to pass the first check.
                tokio::time::sleep(Duration::from_millis(200)).await;
                creates.asked.lock().unwrap().push(body);
                let id = Uuid::now_v7().to_string();
                creates.created.lock().unwrap().push(id.clone());
                Ok(Json(json!({"id": id, "url": format!("http://pay/{id}")})))
            }),
        )
        .route(
            "/v1/payments/{id}/cancel",
            post(async move |Path(id): Path<String>| {
                // Long enough for a cancel and an expiry to both get here.
                tokio::time::sleep(Duration::from_millis(100)).await;
                cancels.cancelled.lock().unwrap().push(id);
                cancels.closing.lock().unwrap().unwrap_or(StatusCode::OK)
            }),
        );
    let mut config = stand_config().await;
    config.payment_url = format!("http://{}", spawn(router).await);
    let shop = spawn(shop::app(&config).await.unwrap()).await;
    (shop, provider, config)
}

async fn db() -> DatabaseConnection {
    Database::connect(database_url()).await.unwrap()
}

async fn execute(sql: &str) {
    db().await.execute_unprepared(sql).await.unwrap();
}

async fn number(sql: String) -> i64 {
    let statement = Statement::from_string(DbBackend::Postgres, sql);
    let row = db().await.query_one_raw(statement).await.unwrap().unwrap();
    row.try_get("", "n").unwrap()
}

/// A variant of a test's own, with this stock.
async fn variant(stock: i32) -> String {
    let sku = format!("T-{}", Uuid::now_v7().simple());
    execute(&format!(
        "INSERT INTO product_variants (sku, product, attributes, stock)
         VALUES ('{sku}', 'zephyr-handbook', '{{}}', {stock})"
    ))
    .await;
    sku
}

async fn stock(sku: &str) -> i64 {
    number(format!(
        "SELECT stock::bigint AS n FROM product_variants WHERE sku = '{sku}'"
    ))
    .await
}

async fn forget(sku: &str) {
    execute(&format!("DELETE FROM product_variants WHERE sku = '{sku}'")).await;
}

async fn customer(shop: &str) -> (String, Session) {
    let (id, email) = register(shop).await;
    confirm(&id).await;
    (id, login(shop, &email).await)
}

/// A signed request. The helpers take `'static` texts, hence the leaks.
async fn signed(session: &Session, method: &'static str, path: &str, body: &str) -> (u16, Value) {
    let mut signed = request(&session.shop, method, format!("/api/v1/{path}").leak());
    signed.body = body.to_owned().leak();
    session.call(&signed).await
}

async fn put(session: &Session, sku: &str, quantity: i64) {
    let body = json!({"quantity": quantity}).to_string();
    let (status, answer) = signed(session, "PUT", &format!("cart/items/{sku}"), &body).await;
    assert_eq!(status, 200, "{answer}");
}

async fn order(session: &Session) -> (u16, Value) {
    signed(session, "POST", "orders", ADDRESS).await
}

fn code(answer: &(u16, Value)) -> (u16, &str) {
    (
        answer.0,
        answer.1["error"]["code"].as_str().unwrap_or_default(),
    )
}

async fn orders_of(customer: &str) -> i64 {
    number(format!(
        "SELECT count(*) AS n FROM orders WHERE customer_id = '{customer}'"
    ))
    .await
}

#[tokio::test]
async fn what_changes_while_the_payment_is_made_is_refused_and_the_payment_closed() {
    let (shop, provider) = shop().await;
    let (id, session) = customer(&shop).await;
    let sku = variant(5).await;
    put(&session, &sku, 2).await;

    for (change, expected) in [
        (
            format!("UPDATE cart_items SET quantity = 1 WHERE sku = '{sku}'"),
            "cart_changed",
        ),
        (
            format!("UPDATE product_variants SET stock = 0 WHERE sku = '{sku}'"),
            "out_of_stock",
        ),
    ] {
        *provider.meanwhile.lock().unwrap() = Some(change);
        let answer = order(&session).await;
        assert_eq!(code(&answer), (409, expected), "{}", answer.1);
        assert_eq!(
            *provider.cancelled.lock().unwrap(),
            *provider.created.lock().unwrap()
        );
    }
    assert_eq!(orders_of(&id).await, 0);
    assert_eq!(stock(&sku).await, 0, "only the change of the test");
    let (_, cart) = signed(&session, "GET", "cart", "").await;
    assert_eq!(cart["items"][0]["quantity"], 1, "{cart}");
    forget(&sku).await;
}

#[tokio::test]
async fn the_provider_is_told_to_send_the_customer_back_to_the_order() {
    let (shop, provider) = shop().await;
    let (_, session) = customer(&shop).await;
    let sku = variant(1).await;
    put(&session, &sku, 1).await;
    let (status, placed) = order(&session).await;
    assert_eq!(status, 201, "{placed}");
    // Built from the public address of the settings.
    let back = format!(
        "http://127.0.0.1:8080/orders/{}",
        placed["id"].as_str().unwrap()
    );
    assert_eq!(provider.asked.lock().unwrap()[0]["return_url"], back);
    forget(&sku).await;
}

#[tokio::test]
async fn of_ten_orders_at_once_for_the_last_item_one_is_placed() {
    let (shop, provider) = shop().await;
    let sku = variant(1).await;
    let mut sessions = Vec::new();
    for _ in 0..10 {
        let (_, session) = customer(&shop).await;
        put(&session, &sku, 1).await;
        sessions.push(Arc::new(session));
    }
    let tasks: Vec<_> = sessions
        .into_iter()
        .map(|session| tokio::spawn(async move { order(&session).await }))
        .collect();
    let mut placed = 0;
    for task in tasks {
        let answer = task.await.unwrap();
        if answer.0 == 201 {
            placed += 1;
        } else {
            assert_eq!(code(&answer), (409, "out_of_stock"), "{}", answer.1);
        }
    }
    assert_eq!(placed, 1);
    assert_eq!(stock(&sku).await, 0);
    let created = provider.created.lock().unwrap().len();
    assert_eq!(created - provider.cancelled.lock().unwrap().len(), 1);
    forget(&sku).await;
}

#[tokio::test]
async fn orders_over_the_same_items_in_opposite_order_do_not_deadlock() {
    let (shop, _) = shop().await;
    let (first, second) = (variant(100).await, variant(100).await);
    let (_, one) = customer(&shop).await;
    let (_, other) = customer(&shop).await;
    for _ in 0..10 {
        put(&one, &first, 1).await;
        put(&one, &second, 1).await;
        put(&other, &second, 1).await;
        put(&other, &first, 1).await;
        let (a, b) = tokio::join!(order(&one), order(&other));
        assert_eq!((a.0, b.0), (201, 201), "{} {}", a.1, b.1);
    }
    assert_eq!((stock(&first).await, stock(&second).await), (80, 80));
    forget(&first).await;
    forget(&second).await;
}

#[tokio::test]
async fn of_two_orders_of_one_cart_at_once_one_is_placed() {
    let (shop, provider) = shop().await;
    let (id, session) = customer(&shop).await;
    let sku = variant(5).await;
    put(&session, &sku, 2).await;

    let (first, second) = tokio::join!(order(&session), order(&session));
    let (placed, refused) = if first.0 == 201 {
        (first, second)
    } else {
        (second, first)
    };
    assert_eq!(placed.0, 201, "{}", placed.1);
    assert_eq!(code(&refused), (409, "cart_changed"), "{}", refused.1);
    assert_eq!((orders_of(&id).await, stock(&sku).await), (1, 3));
    assert_eq!(provider.created.lock().unwrap().len(), 2);
    assert_eq!(provider.cancelled.lock().unwrap().len(), 1);
    // The order waits `order_ttl` for its payment.
    let lifetime = number(format!(
        "SELECT extract(epoch FROM expires_at - created_at)::bigint AS n
         FROM orders WHERE customer_id = '{id}'"
    ))
    .await;
    assert_eq!(lifetime, 900);
    forget(&sku).await;
}

#[tokio::test]
async fn what_an_order_refuses() {
    let (shop, provider) = shop().await;
    let (_, session) = customer(&shop).await;
    put(&session, "BK-035", 1).await;

    for body in [
        String::new(),
        "{}".to_owned(),
        ADDRESS.replace("\"LV\"", "\"LVA\""),
        ADDRESS.replace("\"LV\"", "\"1V\""),
        ADDRESS.replace("\"Riga\"", "\" \""),
        ADDRESS.replace("\"city\"", "\"extra\":1,\"city\""),
    ] {
        let answer = signed(&session, "POST", "orders", &body).await;
        assert_eq!(code(&answer), (422, "invalid_request"), "{body}");
    }
    assert!(provider.created.lock().unwrap().is_empty());
    for id in ["x", "00000000-0000-7000-8000-000000000000"] {
        let answer = signed(&session, "GET", &format!("orders/{id}"), "").await;
        assert_eq!(code(&answer), (404, "order_not_found"), "{id}");
    }
    let unsigned = reqwest::get(format!("http://{shop}/api/v1/orders"))
        .await
        .unwrap();
    assert_eq!(unsigned.status(), 401);
}

async fn text(sql: String) -> String {
    let statement = Statement::from_string(DbBackend::Postgres, sql);
    let row = db().await.query_one_raw(statement).await.unwrap().unwrap();
    row.try_get("", "t").unwrap()
}

async fn status_of(order: &str) -> String {
    text(format!(
        "SELECT status AS t FROM orders WHERE id = '{order}'"
    ))
    .await
}

/// An order of 2 of a variant of its own, of which 3 are left: the variant and
/// the order's id.
async fn placed(session: &Session) -> (String, String) {
    let sku = variant(5).await;
    put(session, &sku, 2).await;
    let (status, answer) = order(session).await;
    assert_eq!(status, 201, "{answer}");
    (sku, answer["id"].as_str().unwrap().to_owned())
}

async fn cancel(session: &Session, order: &str) -> (u16, Value) {
    signed(session, "POST", &format!("orders/{order}/cancel"), "").await
}

/// The stand's own shop expires too and may win; the stock comes back once
/// whoever does.
#[tokio::test]
async fn a_cancel_and_an_expiry_at_once_return_the_stock_once() {
    let (shop, _, config) = shop_with_config().await;
    let (_, session) = customer(&shop).await;
    for _ in 0..5 {
        let (sku, id) = placed(&session).await;
        execute(&format!(
            "UPDATE orders SET expires_at = now() - interval '1 second' WHERE id = '{id}'"
        ))
        .await;
        let (answer, expired) = tokio::join!(cancel(&session, &id), shop::expire(&config));
        expired.unwrap();
        match status_of(&id).await.as_str() {
            "cancelled" => assert_eq!(answer.0, 200, "{}", answer.1),
            "expired" => assert_eq!(code(&answer), (409, "order_not_open")),
            status => panic!("{status}"),
        }
        assert_eq!(stock(&sku).await, 5);
        forget(&sku).await;
    }
}

#[tokio::test]
async fn a_cancel_of_a_paid_payment_leaves_the_order_to_the_webhook() {
    let (shop, provider, config) = shop_with_config().await;
    let (_, session) = customer(&shop).await;
    let (sku, id) = placed(&session).await;

    for (closing, expected) in [
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            (503, "payment_unavailable"),
        ),
        (StatusCode::CONFLICT, (409, "order_not_open")),
    ] {
        *provider.closing.lock().unwrap() = Some(closing);
        let answer = cancel(&session, &id).await;
        assert_eq!(code(&answer), expected, "{}", answer.1);
        assert_eq!(status_of(&id).await, "awaiting_payment");
        assert_eq!(stock(&sku).await, 3);
    }

    let payment = text(format!(
        "SELECT payment_id AS t FROM orders WHERE id = '{id}'"
    ))
    .await;
    let body = json!({
        "id": "evt-1",
        "type": "payment.paid",
        "payment_id": payment,
        "reference": id,
        "amount_cents": 10000,
        "currency": "EUR",
    })
    .to_string();
    let secret = webhook_secret(&config.vault_addr).await;
    let signature = payment_provider::signature(&secret, common::now(), &body);
    let webhook = reqwest::Client::new()
        .post(format!("http://{shop}/webhooks/payment"))
        .header("Payment-Signature", signature)
        .body(body)
        .send()
        .await
        .unwrap();
    assert_eq!(webhook.status(), 200);
    assert_eq!(status_of(&id).await, "paid");
    assert_eq!(stock(&sku).await, 3);
    forget(&sku).await;
}

/// On a database of its own: the stand's shop would end an overdue order of the
/// stand-in, whose payment its provider does not know.
#[tokio::test]
async fn an_expiry_ends_an_order_only_when_its_payment_is_closed() {
    let scratch = Scratch::new("expiry").await;
    shop::seed::load(&scratch.db).await.unwrap();
    let (_, provider, mut config) = shop_with_config().await;
    config.database_url.clone_from(&scratch.url);
    let (customer, id) = (Uuid::now_v7(), Uuid::now_v7());
    scratch
        .db
        .execute_unprepared(&format!(
            "INSERT INTO customers (id, email_hmac, email_enc, name_enc, phone_enc, srp_salt,
                 srp_verifier_enc, status)
             VALUES ('{customer}', 'x', 'x', 'x', 'x', '00', 'x', 'confirmed');
             INSERT INTO orders (id, customer_id, status, address_enc, items_cents,
                 delivery_cents, total_cents, vat_cents, currency, payment_id, payment_url,
                 expires_at)
             VALUES ('{id}', '{customer}', 'awaiting_payment', 'x', 10000, 0, 10000, 1736,
                 'EUR', 'payment', 'http://pay', now() - interval '1 second');
             INSERT INTO order_items (order_id, sku, name, price_cents, quantity)
             VALUES ('{id}', 'BK-035', 'Zephyr Handbook', 5000, 2);
             UPDATE product_variants SET stock = 3 WHERE sku = 'BK-035'"
        ))
        .await
        .unwrap();
    let state = async || {
        let row = scratch
            .db
            .query_one_raw(Statement::from_string(
                DbBackend::Postgres,
                "SELECT o.status, v.stock FROM orders o, product_variants v
                 WHERE v.sku = 'BK-035'",
            ))
            .await
            .unwrap()
            .unwrap();
        (
            row.try_get::<String>("", "status").unwrap(),
            row.try_get::<i32>("", "stock").unwrap(),
        )
    };

    for (closing, status, stock) in [
        (StatusCode::CONFLICT, "awaiting_payment", 3),
        (StatusCode::INTERNAL_SERVER_ERROR, "awaiting_payment", 3),
        (StatusCode::OK, "expired", 5),
        // Once: an ended order is not looked at again.
        (StatusCode::OK, "expired", 5),
    ] {
        *provider.closing.lock().unwrap() = Some(closing);
        shop::expire(&config).await.unwrap();
        assert_eq!(state().await, (status.to_owned(), stock), "{closing}");
    }
    assert_eq!(provider.cancelled.lock().unwrap().len(), 3);
    scratch.drop().await;
}

#[tokio::test]
async fn an_amount_that_is_out_of_date_makes_no_payment() {
    let (shop, provider) = shop().await;
    let (id, session) = customer(&shop).await;
    let sku = variant(5).await;
    put(&session, &sku, 1).await;
    let (_, cart) = signed(&session, "GET", "cart", "").await;
    let body = |total: i64| {
        let mut body: Value = serde_json::from_str(ADDRESS).unwrap();
        body["total_cents"] = json!(total);
        body.to_string()
    };
    let total = cart["total_cents"].as_i64().unwrap();

    let answer = signed(&session, "POST", "orders", &body(total - 1)).await;
    assert_eq!(code(&answer), (409, "cart_changed"), "{}", answer.1);
    assert!(provider.created.lock().unwrap().is_empty());
    assert_eq!((orders_of(&id).await, stock(&sku).await), (0, 5));

    let answer = signed(&session, "POST", "orders", &body(total)).await;
    assert_eq!(answer.0, 201, "{}", answer.1);
    forget(&sku).await;
}

#[tokio::test]
async fn an_order_keeps_its_items_when_the_product_leaves_the_seed() {
    let (shop, _) = shop().await;
    let (_, session) = customer(&shop).await;
    let name = format!("T-{}", Uuid::now_v7().simple());
    execute(&format!(
        "INSERT INTO products (slug, category, name, description, price_cents, currency, attributes)
         VALUES ('{name}', 'clothing', 'Gone Shirt', '', 100, 'EUR',
                 '{{\"material\": \"wool\", \"brand\": \"Korvane\"}}')"
    ))
    .await;
    execute(&format!(
        "INSERT INTO product_variants (sku, product, attributes, stock)
         VALUES ('{name}', '{name}', '{{\"size\": \"M\"}}', 5)"
    ))
    .await;
    put(&session, &name, 1).await;
    let (status, placed) = order(&session).await;
    assert_eq!(status, 201, "{placed}");
    forget(&name).await;
    execute(&format!("DELETE FROM products WHERE slug = '{name}'")).await;

    let path = format!("orders/{}", placed["id"].as_str().unwrap());
    let (status, answer) = signed(&session, "GET", &path, "").await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(
        answer["items"],
        json!([{"sku": name, "slug": name, "name": "Gone Shirt", "price_cents": 100,
                "quantity": 1, "attributes": {"material": "wool", "size": "M"}}])
    );
}
