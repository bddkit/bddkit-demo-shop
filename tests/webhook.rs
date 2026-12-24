//! The payment webhook and the reconciliation where a scenario cannot reach: the
//! same payment at the same time, and orders written straight into the database.
//! Needs the stand's Postgres, migrated, and Vault. A stand-in takes the
//! letters.

mod common;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::extract::Path;
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use common::{Scratch, register, spawn, stand_config, webhook_secret};
use sea_orm::{
    ConnectionTrait, Database, DatabaseConnection, DbBackend, Statement, TransactionTrait,
};
use serde_json::{Value, json};
use shop::config::ServeConfig;
use shop::vault::Vault;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use uuid::Uuid;

/// The letters an SMTP stand-in was given.
type Letters = Arc<Mutex<Vec<String>>>;

async fn talk(stream: TcpStream, letters: Letters) -> std::io::Result<()> {
    let (read, mut write) = stream.into_split();
    let mut lines = BufReader::new(read).lines();
    write.write_all(b"220 stand-in\r\n").await?;
    while let Some(line) = lines.next_line().await? {
        match line.split(' ').next().unwrap_or_default() {
            "DATA" => {
                write.write_all(b"354 go on\r\n").await?;
                let mut letter = String::new();
                while let Some(line) = lines.next_line().await?.filter(|line| line != ".") {
                    letter.push_str(&line);
                    letter.push('\n');
                }
                letters.lock().unwrap().push(letter);
                write.write_all(b"250 taken\r\n").await?;
            }
            "QUIT" => return write.write_all(b"221 bye\r\n").await,
            _ => write.write_all(b"250 ok\r\n").await?,
        }
    }
    Ok(())
}

async fn mail() -> (String, Letters) {
    let letters = Letters::default();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("smtp://{}", listener.local_addr().unwrap());
    let taken = Arc::clone(&letters);
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            tokio::spawn(talk(stream, Arc::clone(&taken)));
        }
    });
    (url, letters)
}

struct Stand {
    shop: String,
    db: DatabaseConnection,
    vault: Vault,
    secret: String,
    letters: Letters,
}

/// An order of 5490 cents that waits for its payment.
struct Order {
    id: String,
    payment_id: String,
}

impl Stand {
    async fn new() -> Self {
        Self::over(stand_config().await).await.0
    }

    /// A shop of `config`, and the configuration it got.
    async fn over(mut config: ServeConfig) -> (Self, ServeConfig) {
        let (smtp_url, letters) = mail().await;
        config.smtp_url = smtp_url;
        let limit = Duration::from_secs(5);
        let vault = Vault::new(
            &config.vault_addr,
            &config.vault_role_id,
            &config.vault_secret_id,
            limit,
        )
        .unwrap();
        let stand = Self {
            shop: spawn(shop::app(&config).await.unwrap()).await,
            db: Database::connect(config.database_url.clone())
                .await
                .unwrap(),
            vault,
            secret: webhook_secret(&config.vault_addr).await,
            letters,
        };
        (stand, config)
    }

    /// Written to the database: placing it is the matter of `tests/orders.rs`.
    async fn order(&self) -> Order {
        let (customer, _) = register(&self.shop).await;
        let address = r#"{"recipient":"Ada","line1":"1 Street","city":"Riga","postcode":"LV-1010","country":"LV"}"#;
        let address = self.vault.encrypt(&customer, address).await.unwrap();
        let order = Order {
            id: Uuid::now_v7().to_string(),
            payment_id: Uuid::now_v7().to_string(),
        };
        let Order { id, payment_id } = &order;
        let sql = format!(
            "INSERT INTO orders (id, customer_id, status, address_enc, items_cents,
                 delivery_cents, total_cents, vat_cents, currency, payment_id, payment_url,
                 expires_at)
             VALUES ('{id}', '{customer}', 'awaiting_payment', '{address}', 5000, 490, 5490, 953,
                 'EUR', '{payment_id}', 'http://pay', now() + interval '900 seconds');
             INSERT INTO order_items (order_id, sku, name, price_cents, quantity)
             VALUES ('{id}', 'BK-035', 'Zephyr Handbook', 5000, 1)"
        );
        self.db.execute_unprepared(&sql).await.unwrap();
        order
    }

    /// The status, the time of payment and of the last decline.
    async fn state(&self, order: &Order) -> (String, Option<String>, Option<String>) {
        let sql = format!(
            "SELECT status, paid_at::text, last_decline_at::text FROM orders WHERE id = '{}'",
            order.id
        );
        let statement = Statement::from_string(DbBackend::Postgres, sql);
        let row = self.db.query_one_raw(statement).await.unwrap().unwrap();
        (
            row.try_get("", "status").unwrap(),
            row.try_get("", "paid_at").unwrap(),
            row.try_get("", "last_decline_at").unwrap(),
        )
    }

    /// The status and the error code of the answer to `body`, signed now.
    async fn send(&self, body: &str) -> (u16, String) {
        let signature = payment_provider::signature(&self.secret, common::now(), body);
        send(&self.shop, Some(&signature), body).await
    }

    /// The letters once those of the background have had time to arrive.
    async fn letters(&self) -> Vec<String> {
        tokio::time::sleep(Duration::from_secs(1)).await;
        let mut letters = self.letters.lock().unwrap().clone();
        // Registration writes to the same stand-in.
        letters.retain(|letter| letter.contains("Subject: Your order is paid"));
        letters
    }
}

async fn send(shop: &str, signature: Option<&str>, body: &str) -> (u16, String) {
    let mut request = reqwest::Client::new()
        .post(format!("http://{shop}/webhooks/payment"))
        .body(body.to_owned());
    if let Some(signature) = signature {
        request = request.header("Payment-Signature", signature);
    }
    let response = request.send().await.unwrap();
    let status = response.status().as_u16();
    let answer: Value = response.json().await.unwrap_or_default();
    let code = answer["error"]["code"].as_str().unwrap_or_default();
    (status, code.to_owned())
}

fn event(kind: &str, order: &Order, amount_cents: i64) -> Value {
    json!({
        "id": "evt-1",
        "type": kind,
        "payment_id": order.payment_id,
        "reference": order.id,
        "amount_cents": amount_cents,
        "currency": "EUR",
    })
}

fn ok() -> (u16, String) {
    (200, String::new())
}

#[tokio::test]
async fn the_same_event_many_times_at_once_gives_one_letter() {
    let stand = Arc::new(Stand::new().await);
    let order = stand.order().await;
    let body = event("payment.paid", &order, 5490).to_string();
    let tasks: Vec<_> = (0..20)
        .map(|_| {
            let (stand, body) = (Arc::clone(&stand), body.clone());
            tokio::spawn(async move { stand.send(&body).await })
        })
        .collect();
    for task in tasks {
        assert_eq!(task.await.unwrap(), ok());
    }
    let letters = stand.letters().await;
    assert_eq!(letters.len(), 1, "{letters:?}");
    for line in [
        order.id.as_str(),
        "1 x BK-035 Zephyr Handbook, 50.00 EUR each",
        "Delivery: 4.90 EUR",
        "Total: 54.90 EUR",
        "VAT included: 9.53 EUR",
        "LV-1010 Riga",
    ] {
        assert!(letters[0].contains(line), "{line}: {}", letters[0]);
    }
    let (status, paid_at, _) = stand.state(&order).await;
    assert_eq!(status, "paid");
    assert!(paid_at.is_some());
}

#[tokio::test]
async fn a_refused_event_changes_nothing() {
    let stand = Stand::new().await;
    let order = stand.order().await;
    let paid = event("payment.paid", &order, 5490);
    let body = paid.to_string();
    let refused = (401, "invalid_signature".to_owned());
    for t in [common::now() - 360, common::now() + 360] {
        let signature = payment_provider::signature(&stand.secret, t, &body);
        assert_eq!(send(&stand.shop, Some(&signature), &body).await, refused);
    }
    assert_eq!(send(&stand.shop, None, &body).await, refused);
    let other = payment_provider::signature(&stand.secret, common::now(), "{}");
    assert_eq!(send(&stand.shop, Some(&other), &body).await, refused);

    let mismatch = (422, "payment_mismatch".to_owned());
    for (field, value) in [
        ("payment_id", json!("another")),
        ("amount_cents", json!(5489)),
        ("currency", json!("USD")),
    ] {
        let mut wrong = paid.clone();
        wrong[field] = value;
        assert_eq!(stand.send(&wrong.to_string()).await, mismatch, "{field}");
    }
    for reference in ["order-1", "00000000-0000-7000-8000-000000000000"] {
        let mut unknown = paid.clone();
        unknown["reference"] = json!(reference);
        let answer = stand.send(&unknown.to_string()).await;
        assert_eq!(answer, (404, "order_not_found".to_owned()), "{reference}");
    }
    assert_eq!(
        stand.send("not json").await,
        (422, "invalid_request".to_owned())
    );
    let other_kind = event("payment.refunded", &order, 5490).to_string();
    assert_eq!(stand.send(&other_kind).await, ok());

    let (status, paid_at, declined) = stand.state(&order).await;
    assert_eq!(status, "awaiting_payment");
    assert_eq!((paid_at, declined), (None, None));
    assert!(stand.letters().await.is_empty());
}

#[tokio::test]
async fn a_closed_order_stays_closed() {
    let stand = Stand::new().await;
    for status in ["paid", "cancelled", "expired"] {
        let order = stand.order().await;
        let sql = format!(
            "UPDATE orders SET status = '{status}' WHERE id = '{}'",
            order.id
        );
        stand.db.execute_unprepared(&sql).await.unwrap();
        for kind in ["payment.paid", "payment.declined"] {
            let body = event(kind, &order, 5490).to_string();
            assert_eq!(stand.send(&body).await, ok(), "{status} {kind}");
        }
        assert_eq!(stand.state(&order).await, (status.to_owned(), None, None));
    }
    assert!(stand.letters().await.is_empty());
}

#[tokio::test]
async fn a_decline_is_recorded_and_the_order_stays_open() {
    let stand = Stand::new().await;
    let order = stand.order().await;
    let body = event("payment.declined", &order, 5490).to_string();
    assert_eq!(stand.send(&body).await, ok());
    let (status, paid_at, declined) = stand.state(&order).await;
    assert_eq!((status.as_str(), paid_at), ("awaiting_payment", None));
    assert!(declined.is_some());
    assert!(stand.letters().await.is_empty());
}

#[tokio::test]
async fn a_repeated_decline_changes_nothing() {
    let stand = Stand::new().await;
    let order = stand.order().await;
    let first = event("payment.declined", &order, 5490);
    let mut second = first.clone();
    second["id"] = json!("evt-2");
    let (first, second) = (first.to_string(), second.to_string());
    let mut times = Vec::new();
    // The first again after the second: a late retry of an older decline.
    for body in [&first, &first, &second, &first] {
        assert_eq!(stand.send(body).await, ok());
        times.push(stand.state(&order).await.2);
    }
    assert!(times[0].is_some());
    assert_eq!(times[1], times[0]);
    assert_ne!(times[2], times[1]);
    assert_eq!(times[3], times[2]);
}

/// What the stand-in provider holds, by payment id. A payment it does not know
/// is one it has not yet been told about here.
type Reports = Arc<Mutex<HashMap<String, Value>>>;

/// A shop whose provider refuses every close and reports what `Reports` holds.
/// On a database of its own: the stand's shop would end an overdue order of the
/// stand-in, whose payment its provider does not know.
async fn overdue_stand() -> (Arc<Stand>, ServeConfig, Reports, Scratch) {
    let reports = Reports::default();
    let known = Arc::clone(&reports);
    let router = Router::new()
        .route(
            "/v1/payments/{id}/cancel",
            post(async || StatusCode::CONFLICT),
        )
        .route(
            "/v1/payments/{id}",
            get(async move |Path(id): Path<String>| {
                let report = known.lock().unwrap().get(&id).cloned();
                report.map(Json).ok_or(StatusCode::INTERNAL_SERVER_ERROR)
            }),
        );
    let scratch = Scratch::new("reconcile").await;
    let mut config = stand_config().await;
    config.payment_url = format!("http://{}", spawn(router).await);
    config.database_url.clone_from(&scratch.url);
    let (stand, config) = Stand::over(config).await;
    (Arc::new(stand), config, reports, scratch)
}

impl Stand {
    /// An order past its deadline, `seconds` ago.
    async fn overdue(&self, seconds: u32) -> Order {
        let order = self.order().await;
        let sql = format!(
            "UPDATE orders SET expires_at = now() - interval '{seconds} seconds' WHERE id = '{}'",
            order.id
        );
        self.db.execute_unprepared(&sql).await.unwrap();
        order
    }
}

fn report(order: &Order, status: &str, amount_cents: i64, currency: &str) -> Value {
    json!({
        "id": order.payment_id,
        "reference": order.id,
        "amount_cents": amount_cents,
        "currency": currency,
        "status": status,
    })
}

#[tokio::test]
async fn a_reported_payment_pays_the_order_only_when_it_is_paid_and_matches() {
    let (stand, config, reports, scratch) = overdue_stand().await;
    // The earlier deadline: what is wrong with it does not hold up the next.
    let wrong = stand.overdue(20).await;
    let order = stand.overdue(10).await;
    let tell = |of: &Order, report: Value| {
        let payment = of.payment_id.clone();
        reports.lock().unwrap().insert(payment, report);
    };
    let waiting = ("awaiting_payment".to_owned(), None, None);

    // The provider cannot be read, then it is still processing.
    shop::expire(&config).await.unwrap();
    tell(&order, report(&order, "processing", 5490, "EUR"));
    for (amount, currency) in [(5489, "EUR"), (5490, "USD")] {
        tell(&wrong, report(&wrong, "paid", amount, currency));
        shop::expire(&config).await.unwrap();
        assert_eq!(stand.state(&wrong).await, waiting);
        assert_eq!(stand.state(&order).await, waiting);
    }
    assert!(stand.letters().await.is_empty());

    tell(&order, report(&order, "paid", 5490, "EUR"));
    for _ in 0..2 {
        shop::expire(&config).await.unwrap();
    }
    let (status, paid_at, _) = stand.state(&order).await;
    assert_eq!(status, "paid");
    assert!(paid_at.is_some());
    assert_eq!(stand.state(&wrong).await, waiting);
    let letters = stand.letters().await;
    assert_eq!(letters.len(), 1, "{letters:?}");
    assert!(letters[0].contains(&order.id), "{}", letters[0]);
    scratch.drop().await;
}

/// How many connections to the database of `db` wait for a lock.
async fn blocked(db: &DatabaseConnection) -> i64 {
    let sql = "SELECT count(*) AS n FROM pg_stat_activity
         WHERE datname = current_database() AND wait_event_type = 'Lock'";
    let statement = Statement::from_string(DbBackend::Postgres, sql);
    let row = db.query_one_raw(statement).await.unwrap().unwrap();
    row.try_get("", "n").unwrap()
}

/// The order is locked until both have read it as waiting and want to pay it.
#[tokio::test]
async fn the_webhook_and_the_reconciliation_at_once_give_one_letter() {
    let (stand, config, reports, scratch) = overdue_stand().await;
    let order = stand.overdue(10).await;
    let paid = report(&order, "paid", 5490, "EUR");
    reports
        .lock()
        .unwrap()
        .insert(order.payment_id.clone(), paid);
    let body = event("payment.paid", &order, 5490).to_string();

    let lock = stand.db.begin().await.unwrap();
    let sql = format!("SELECT 1 FROM orders WHERE id = '{}' FOR UPDATE", order.id);
    lock.execute_unprepared(&sql).await.unwrap();
    let release = async {
        // Well within the shop's time limit of a statement.
        tokio::time::timeout(Duration::from_secs(3), async {
            while blocked(&stand.db).await < 2 {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("the webhook and the reconciliation both wait for the order");
        lock.commit().await.unwrap();
    };
    let (expired, webhook, ()) = tokio::join!(shop::expire(&config), stand.send(&body), release);
    expired.unwrap();
    assert_eq!(webhook, ok());
    assert_eq!(stand.state(&order).await.0, "paid");
    let letters = stand.letters().await;
    assert_eq!(letters.len(), 1, "{letters:?}");
    scratch.drop().await;
}
