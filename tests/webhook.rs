//! The payment webhook where a scenario cannot reach: the same event at the same
//! time, and orders in states no request leads to yet. Needs the stand's
//! Postgres, migrated, and Vault. A stand-in takes the letters.

mod common;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::{database_url, register, spawn, stand_config};
use sea_orm::{ConnectionTrait, Database, DatabaseConnection, DbBackend, Statement};
use serde_json::{Value, json};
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

/// The secret as Vault holds it now: the maintenance run changes it.
async fn webhook_secret(vault_addr: &str) -> String {
    let answer: Value = reqwest::Client::new()
        .get(format!("{vault_addr}/v1/secret/data/shop/payment"))
        .header("X-Vault-Token", "dev-only-token")
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    answer["data"]["data"]["webhook_secret"]
        .as_str()
        .unwrap()
        .to_owned()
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
        let (smtp_url, letters) = mail().await;
        let mut config = stand_config().await;
        config.smtp_url = smtp_url;
        let limit = Duration::from_secs(5);
        let vault = Vault::new(
            &config.vault_addr,
            &config.vault_role_id,
            &config.vault_secret_id,
            limit,
        )
        .unwrap();
        Self {
            shop: spawn(shop::app(&config).await.unwrap()).await,
            db: Database::connect(database_url()).await.unwrap(),
            vault,
            secret: webhook_secret(&config.vault_addr).await,
            letters,
        }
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
