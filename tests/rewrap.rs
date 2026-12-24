//! `shop pii rewrap`, run as the binary over a database of each test's own, so
//! that no row of the stand is touched. They need the stand's Postgres, and the
//! first one its Vault, at `DATABASE_URL` and `VAULT_ADDR` or the stand's
//! addresses. The others use a stand-in for Vault.

mod common;

use std::process::{Command, Output};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use axum::routing::{get, post};
use axum::{Json, Router, http::StatusCode};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use common::{database_url, spawn, stand_config};
use migration::{Migrator, MigratorTrait};
use sea_orm::{ConnectionTrait, Database, DatabaseConnection};
use serde_json::{Value, json};
use shop::vault::Vault;

const COLUMNS: [&str; 4] = ["email_enc", "name_enc", "phone_enc", "srp_verifier_enc"];

/// A migrated database that only one test uses.
struct Scratch {
    name: String,
    url: String,
    db: DatabaseConnection,
}

impl Scratch {
    async fn new() -> Self {
        // Unique among the tests that run in parallel.
        let name = format!("rewrap_{}", uuid::Uuid::now_v7().simple());
        let admin = Database::connect(database_url()).await.unwrap();
        admin
            .execute_unprepared(&format!("CREATE DATABASE {name}"))
            .await
            .unwrap();
        let mut url = reqwest::Url::parse(&database_url()).unwrap();
        url.set_path(&name);
        let url = url.to_string();
        let db = Database::connect(url.clone()).await.unwrap();
        Migrator::up(&db, None).await.unwrap();
        Self { name, url, db }
    }

    async fn drop(self) {
        self.db.close().await.unwrap();
        let admin = Database::connect(database_url()).await.unwrap();
        admin
            .execute_unprepared(&format!("DROP DATABASE {} WITH (FORCE)", self.name))
            .await
            .unwrap();
    }

    /// Stores a customer with these four ciphertexts.
    async fn insert(&self, id: &str, values: &[String; 4]) {
        let [email, name, phone, verifier] = values;
        self.db
            .execute_unprepared(&format!(
                "INSERT INTO customers (id, email_hmac, email_enc, name_enc, phone_enc, srp_salt, srp_verifier_enc, status)
                 VALUES ('{id}', '{id}', '{email}', '{name}', '{phone}', '00', '{verifier}', 'confirmed')"
            ))
            .await
            .unwrap();
    }

    async fn stored(&self, id: &str) -> [String; 4] {
        let row = self
            .db
            .query_one_raw(sea_orm::Statement::from_string(
                sea_orm::DbBackend::Postgres,
                format!(
                    "SELECT {} FROM customers WHERE id = '{id}'",
                    COLUMNS.join(", ")
                ),
            ))
            .await
            .unwrap()
            .unwrap();
        COLUMNS.map(|column| row.try_get("", column).unwrap())
    }

    /// Runs `shop pii rewrap` against this database and the Vault at `vault`.
    async fn rewrap(&self, vault: &str) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_shop"));
        command
            .args(["pii", "rewrap"])
            .env_clear()
            .env("DATABASE_URL", &self.url)
            .env("VAULT_ADDR", vault)
            .env("VAULT_ROLE_ID", "shop-dev-role-id")
            .env("VAULT_SECRET_ID", "shop-dev-secret-id")
            .env("SHOP_UPSTREAM_TIMEOUT_MS", "5000");
        // Off the runtime: a stand-in Vault of this test answers the command.
        tokio::task::spawn_blocking(move || command.output().unwrap())
            .await
            .unwrap()
    }
}

fn updated(output: &Output) -> &str {
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stderr}");
    std::str::from_utf8(&output.stdout).unwrap().trim_end()
}

fn id(n: u32) -> String {
    format!("00000000-0000-7000-8000-{n:012}")
}

/// The only test of this binary that rotates the key.
#[tokio::test]
async fn every_older_row_is_rewrapped_and_a_repeat_finds_nothing() {
    // More rows than the command reads at once.
    const OLD: u32 = 101;
    let scratch = Scratch::new().await;
    let address = stand_config().await.vault_addr;
    let limit = std::time::Duration::from_secs(5);
    let vault = Vault::new(&address, "shop-dev-role-id", "shop-dev-secret-id", limit).unwrap();
    let encrypt = async |id: &str| {
        let mut values = <[String; 4]>::default();
        for (value, column) in values.iter_mut().zip(COLUMNS) {
            *value = vault.encrypt(id, column).await.unwrap();
        }
        values
    };
    for n in 0..OLD {
        scratch.insert(&id(n), &encrypt(&id(n)).await).await;
    }
    let address_enc = vault.encrypt(&id(0), "address").await.unwrap();
    reqwest::Client::new()
        .post(format!("{address}/v1/transit/keys/shop-pii/rotate"))
        .header("X-Vault-Token", "dev-only-token")
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap();
    let latest = vault.key_version().await.unwrap();
    // Already under the latest version.
    let current = encrypt(&id(OLD)).await;
    scratch.insert(&id(OLD), &current).await;

    // An address of the first customer, under the old version: the context is the
    // customer's id, not the order's.
    let order = id(OLD + 1);
    scratch
        .db
        .execute_unprepared(&format!(
            "INSERT INTO orders (id, customer_id, status, address_enc, items_cents, delivery_cents,
                 total_cents, vat_cents, currency, payment_id, payment_url, expires_at)
             VALUES ('{order}', '{}', 'awaiting_payment', '{address_enc}', 1, 0, 1, 0, 'EUR',
                 'p', 'http://pay/p', now())",
            id(0)
        ))
        .await
        .unwrap();

    let first = scratch.rewrap(&address).await;
    // The rows of both tables.
    assert_eq!(updated(&first), format!("rewrapped rows: {}", OLD + 1));
    let row = scratch
        .db
        .query_one_raw(sea_orm::Statement::from_string(
            sea_orm::DbBackend::Postgres,
            format!("SELECT address_enc FROM orders WHERE id = '{order}'"),
        ))
        .await
        .unwrap()
        .unwrap();
    let stored: String = row.try_get("", "address_enc").unwrap();
    assert!(stored.starts_with(&format!("vault:v{latest}:")), "{stored}");
    assert_eq!(vault.decrypt(&id(0), &stored).await.unwrap(), "address");
    for n in [0, OLD - 1] {
        let stored = scratch.stored(&id(n)).await;
        for (value, column) in stored.iter().zip(COLUMNS) {
            assert!(value.starts_with(&format!("vault:v{latest}:")), "{value}");
            assert_eq!(vault.decrypt(&id(n), value).await.unwrap(), column);
        }
    }
    assert_eq!(scratch.stored(&id(OLD)).await, current);
    assert_eq!(
        updated(&scratch.rewrap(&address).await),
        "rewrapped rows: 0"
    );
    scratch.drop().await;
}

fn old(n: u32) -> [String; 4] {
    COLUMNS.map(|column| format!("vault:v1:{column}-{n}"))
}

/// A Vault whose latest key version is 2, and whose rewrap first asks `meet`
/// about the customer: it may change the row, or refuse.
async fn stand_in<F>(meet: F) -> String
where
    F: Fn(String) -> std::pin::Pin<Box<dyn Future<Output = StatusCode> + Send>>
        + Clone
        + Send
        + Sync
        + 'static,
{
    let router = Router::new()
        .route(
            "/v1/auth/approle/login",
            post(async || Json(json!({"auth": {"client_token": "t", "lease_duration": 60}}))),
        )
        .route(
            "/v1/transit/keys/shop-pii",
            get(async || Json(json!({"data": {"latest_version": 2}}))),
        )
        .route(
            "/v1/transit/rewrap/shop-pii",
            post(move |Json(body): Json<Value>| async move {
                let context = STANDARD.decode(body["context"].as_str().unwrap()).unwrap();
                let status = meet(String::from_utf8(context).unwrap()).await;
                if status != StatusCode::OK {
                    return Err(status);
                }
                let new = body["ciphertext"].as_str().unwrap().replace(":v1:", ":v2:");
                Ok(Json(json!({"data": {"ciphertext": new}})))
            }),
        );
    format!("http://{}", spawn(router).await)
}

#[tokio::test]
async fn a_row_changed_since_it_was_read_is_not_overwritten() {
    let scratch = Scratch::new().await;
    for n in [1, 2] {
        scratch.insert(&id(n), &old(n)).await;
    }
    let db = scratch.db.clone();
    let vault = stand_in(move |customer| {
        let db = db.clone();
        Box::pin(async move {
            if customer == id(1) {
                db.execute_unprepared(&format!(
                    "UPDATE customers SET name_enc = 'vault:v2:newer' WHERE id = '{customer}'"
                ))
                .await
                .unwrap();
            }
            StatusCode::OK
        })
    })
    .await;

    let output = scratch.rewrap(&vault).await;
    assert_eq!(updated(&output), "rewrapped rows: 1");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        stderr.trim_end(),
        format!("customer {}: changed since it was read; run again", id(1))
    );
    let mut changed = old(1);
    changed[1] = "vault:v2:newer".to_owned();
    assert_eq!(scratch.stored(&id(1)).await, changed);
    let rewrapped = old(2).map(|value| value.replace(":v1:", ":v2:"));
    assert_eq!(scratch.stored(&id(2)).await, rewrapped);
    scratch.drop().await;
}

#[tokio::test]
async fn a_failure_exits_non_zero_and_a_repeat_finishes_the_work() {
    let scratch = Scratch::new().await;
    for n in [1, 2] {
        scratch.insert(&id(n), &old(n)).await;
    }
    let failing = Arc::new(AtomicBool::new(true));
    let switch = Arc::clone(&failing);
    let vault = stand_in(move |customer| {
        let refuse = customer == id(2) && switch.load(Ordering::SeqCst);
        Box::pin(async move {
            if refuse {
                StatusCode::INTERNAL_SERVER_ERROR
            } else {
                StatusCode::OK
            }
        })
    })
    .await;

    let output = scratch.rewrap(&vault).await;
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(
        stderr.contains(&format!(
            "customer {}: transit/rewrap/shop-pii: answered 500",
            id(2)
        )),
        "{stderr}"
    );
    assert!(!stderr.contains("vault:v"), "{stderr}");
    assert!(output.stdout.is_empty());
    assert_eq!(scratch.stored(&id(2)).await, old(2));

    failing.store(false, Ordering::SeqCst);
    assert_eq!(updated(&scratch.rewrap(&vault).await), "rewrapped rows: 1");
    // A value that is no ciphertext stops the command too.
    scratch.insert(&id(3), &COLUMNS.map(str::to_owned)).await;
    let output = scratch.rewrap(&vault).await;
    assert_eq!(output.status.code(), Some(1));
    scratch.drop().await;
}
