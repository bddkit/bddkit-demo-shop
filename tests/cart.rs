//! The cart where a scenario cannot reach: requests at the same time, the
//! limit of different items and the access rules. Needs the stand's Postgres,
//! migrated and seeded, and Vault.

mod common;

use common::hawk_client;
use common::{Session, logged_in, request, send, stand_config};
use sea_orm::{ConnectionTrait, Database, DbBackend, Statement};
use serde_json::{Value, json};

/// A request of a guest, with the cart's token if there is one: the status,
/// the token of a new cart and the body.
async fn guest(
    shop: &str,
    method: reqwest::Method,
    path: &str,
    token: Option<&str>,
    body: &str,
) -> (u16, Option<String>, Value) {
    let mut request = reqwest::Client::new()
        .request(method, format!("http://{shop}/api/v1/{path}"))
        .body(body.to_owned());
    if let Some(token) = token {
        request = request.header("x-cart-token", token);
    }
    let response = request.send().await.unwrap();
    let status = response.status().as_u16();
    let token = response
        .headers()
        .get("x-cart-token")
        .map(|token| token.to_str().unwrap().to_owned());
    let body = response.text().await.unwrap();
    (status, token, serde_json::from_str(&body).unwrap())
}

/// Sets a quantity as a guest.
async fn put(
    shop: &str,
    token: Option<&str>,
    sku: &str,
    quantity: i64,
) -> (u16, Option<String>, Value) {
    let body = json!({"quantity": quantity}).to_string();
    let path = format!("cart/items/{sku}");
    guest(shop, reqwest::Method::PUT, &path, token, &body).await
}

/// A guest's new cart with these items.
async fn guest_cart(shop: &str, items: &[(&str, i64)]) -> String {
    let mut token: Option<String> = None;
    for (sku, quantity) in items {
        let (status, new, answer) = put(shop, token.as_deref(), sku, *quantity).await;
        assert_eq!(status, 200, "{answer}");
        token = token.or(new);
    }
    token.unwrap()
}

/// A signed request. The helpers take `'static` texts, hence the leaks.
async fn signed(session: &Session, method: &'static str, path: &str, body: String) -> (u16, Value) {
    let mut signed = request(&session.shop, method, format!("/api/v1/{path}").leak());
    signed.body = body.leak();
    session.call(&signed).await
}

async fn merge(session: &Session, token: &str) -> (u16, Value) {
    let body = json!({"token": token}).to_string();
    signed(session, "POST", "cart/merge", body).await
}

async fn own_put(session: &Session, sku: &str, quantity: i64) -> (u16, Value) {
    let body = json!({"quantity": quantity}).to_string();
    signed(session, "PUT", &format!("cart/items/{sku}"), body).await
}

/// `sku` and quantity of every item.
fn items(cart: &Value) -> Vec<(&str, i64)> {
    cart["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| {
            (
                item["sku"].as_str().unwrap(),
                item["quantity"].as_i64().unwrap(),
            )
        })
        .collect()
}

/// SKUs of the seed.
async fn skus(count: i64) -> Vec<String> {
    let db = Database::connect(common::database_url()).await.unwrap();
    let statement = Statement::from_sql_and_values(
        DbBackend::Postgres,
        "SELECT sku FROM product_variants WHERE sku ~ '^(BK|EL)-' ORDER BY sku LIMIT $1",
        [count.into()],
    );
    let rows = db.query_all_raw(statement).await.unwrap();
    assert_eq!(rows.len(), usize::try_from(count).unwrap());
    rows.iter()
        .map(|row| row.try_get("", "sku").unwrap())
        .collect()
}

#[tokio::test]
async fn of_two_merges_at_once_one_moves_the_cart() {
    let (_, _, session) = logged_in(&stand_config().await).await;
    let token = guest_cart(&session.shop, &[("BK-035", 2), ("CL-006-XS", 1)]).await;
    assert_eq!(own_put(&session, "BK-035", 1).await.0, 200);

    let (first, second) = tokio::join!(merge(&session, &token), merge(&session, &token));
    let mut statuses = [first.0, second.0];
    statuses.sort_unstable();
    assert_eq!(statuses, [200, 404], "{first:?} {second:?}");

    let (status, cart) = signed(&session, "GET", "cart", String::new()).await;
    assert_eq!(status, 200);
    assert_eq!(items(&cart), [("BK-035", 2), ("CL-006-XS", 1)]);
}

#[tokio::test]
async fn two_first_writes_of_a_customer_share_one_cart() {
    let (_, _, session) = logged_in(&stand_config().await).await;
    let (first, second) = tokio::join!(
        own_put(&session, "BK-035", 1),
        own_put(&session, "CL-006-XS", 1)
    );
    assert_eq!((first.0, second.0), (200, 200), "{first:?} {second:?}");
    let (_, cart) = signed(&session, "GET", "cart", String::new()).await;
    assert_eq!(items(&cart), [("BK-035", 1), ("CL-006-XS", 1)]);

    let (status, _) = signed(&session, "DELETE", "cart/items/BK-035", String::new()).await;
    assert_eq!(status, 200);
    let (_, cart) = signed(&session, "GET", "cart", String::new()).await;
    assert_eq!(items(&cart), [("CL-006-XS", 1)]);
}

#[tokio::test]
async fn a_cart_holds_fifty_different_items() {
    let (_, _, session) = logged_in(&stand_config().await).await;
    let shop = &session.shop;
    let skus = skus(51).await;
    let fifty: Vec<(&str, i64)> = skus[..50].iter().map(|sku| (sku.as_str(), 1)).collect();
    let token = guest_cart(shop, &fifty).await;

    let (status, _, answer) = put(shop, Some(&token), &skus[50], 1).await;
    assert_eq!(
        (status, &answer["error"]["code"]),
        (422, &json!("cart_full"))
    );
    // An item that is there can still change.
    assert_eq!(put(shop, Some(&token), &skus[0], 2).await.0, 200);
}

#[tokio::test]
async fn a_merge_over_the_limit_keeps_what_fits() {
    let (_, _, session) = logged_in(&stand_config().await).await;
    let shop = &session.shop;
    let skus = skus(51).await;
    // `skus[49]` is in both carts, `skus[50]` only in the customer's.
    assert_eq!(own_put(&session, &skus[49], 1).await.0, 200);
    assert_eq!(own_put(&session, &skus[50], 1).await.0, 200);
    let mut fifty: Vec<(&str, i64)> = skus[..50].iter().map(|sku| (sku.as_str(), 1)).collect();
    fifty[49].1 = 2;
    // Put in backwards, so the order they came in is not SKU order.
    fifty.reverse();
    let token = guest_cart(shop, &fifty).await;

    // One place short: the last new item in SKU order is dropped.
    let (status, cart) = merge(&session, &token).await;
    assert_eq!(status, 200, "{cart}");
    let mut kept: Vec<(&str, i64)> = skus[..48].iter().map(|sku| (sku.as_str(), 1)).collect();
    kept.extend([(skus[49].as_str(), 2), (skus[50].as_str(), 1)]);
    assert_eq!(items(&cart), kept);
    let dropped = &cart["dropped"];
    assert_eq!(dropped.as_array().map(Vec::len), Some(1), "{cart}");
    assert_eq!(dropped[0]["sku"], skus[48].as_str(), "{cart}");
    let (status, _, _) = guest(shop, reqwest::Method::GET, "cart", Some(&token), "").await;
    assert_eq!(status, 404);

    // A full cart still takes a larger quantity, and nothing new.
    let token = guest_cart(shop, &[(&skus[0], 5), (&skus[48], 1)]).await;
    let (status, cart) = merge(&session, &token).await;
    assert_eq!(status, 200, "{cart}");
    kept[0].1 = 5;
    assert_eq!(items(&cart), kept);
    // The item in both carts is not dropped, though the cart is full.
    let dropped: Vec<&Value> = cart["dropped"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| &item["sku"])
        .collect();
    assert_eq!(dropped, [&json!(skus[48])]);
}

#[tokio::test]
async fn what_the_cart_refuses() {
    let (_, _, session) = logged_in(&stand_config().await).await;
    let shop = &session.shop;
    let token = guest_cart(shop, &[("BK-035", 1)]).await;

    // A bad signature is refused.
    let forged = request(shop, "GET", "/api/v1/cart");
    let header = hawk_client::header(&session.id, &"0".repeat(64), &forged);
    assert_eq!(send(shop, &forged, Some(&header)).await.0, 401);
    let body = json!({"token": token}).to_string();
    let (status, _, _) = guest(shop, reqwest::Method::POST, "cart/merge", None, &body).await;
    assert_eq!(status, 401);

    for quantity in [0, 11] {
        let (status, new, answer) = put(shop, None, "BK-035", quantity).await;
        assert_eq!((status, new), (422, None), "{quantity}");
        assert_eq!(answer["error"]["code"], "invalid_quantity");
    }
    for body in ["", "{}", r#"{"quantity":1.5}"#, r#"{"quantity":1,"x":1}"#] {
        let (status, _, answer) =
            guest(shop, reqwest::Method::PUT, "cart/items/BK-035", None, body).await;
        assert_eq!(status, 422, "{body}");
        assert_eq!(answer["error"]["code"], "invalid_request", "{body}");
    }
    // No cart is made for a refused first write.
    for sku in ["XX-000", "%00"] {
        let (status, new, answer) = put(shop, None, sku, 1).await;
        assert_eq!((status, new), (404, None), "{sku}");
        assert_eq!(answer["error"]["code"], "product_not_found", "{sku}");
    }
    for method in [reqwest::Method::GET, reqwest::Method::DELETE] {
        let path = match method {
            reqwest::Method::GET => "cart",
            _ => "cart/items/BK-035",
        };
        let (status, _, answer) = guest(shop, method.clone(), path, Some("nothing"), "").await;
        assert_eq!(
            (status, &answer["error"]["code"]),
            (404, &json!("cart_not_found"))
        );
        // Without a token there is nothing to remove, and no error.
        let (status, _, answer) = guest(shop, method, path, None, "").await;
        assert_eq!((status, items(&answer).len()), (200, 0));
    }
    let (status, _, _) = put(shop, Some("nothing"), "BK-035", 1).await;
    assert_eq!(status, 404);
}

#[tokio::test]
async fn an_item_says_what_its_drawing_needs() {
    let shop = logged_in(&stand_config().await).await.2.shop;
    // An author, a material and a screen size; the other attributes of a
    // product are not the cart's.
    let token = guest_cart(&shop, &[("BK-035", 1), ("EL-002", 1), ("HM-005", 1)]).await;
    let (status, _, cart) = guest(&shop, reqwest::Method::GET, "cart", Some(&token), "").await;
    assert_eq!(status, 200, "{cart}");
    let attributes: Vec<&Value> = cart["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| &item["attributes"])
        .collect();
    assert_eq!(
        attributes,
        [
            &json!({"author": "Celia Marrow"}),
            &json!({"screen_size": 11}),
            &json!({"material": "glass"}),
        ]
    );
}
