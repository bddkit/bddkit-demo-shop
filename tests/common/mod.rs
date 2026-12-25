//! A shop over stand-ins, closed ports or the stand.

// Each test binary uses its own part of this.
#![allow(dead_code)]

use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

pub mod hawk_client;
pub mod srp_client;

use hawk_client::Request;

use std::time::{SystemTime, UNIX_EPOCH};

use migration::{Migrator, MigratorTrait};
use num_bigint::BigUint;
use sea_orm::{ConnectionTrait, Database, DatabaseConnection};

use axum::Router;
use serde_json::{Value, json};
use shop::config::ServeConfig;
use tokio::net::TcpListener;

pub const TIMEOUT: Duration = Duration::from_millis(500);

/// An address that refuses connections.
pub async fn closed() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    listener.local_addr().unwrap().to_string()
}

pub async fn spawn(app: Router) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap().to_string();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    address
}

pub async fn shop(postgres: &str, vault: &str) -> String {
    shop_with_pages(postgres, vault, None).await
}

/// A shop that serves the pages of `web_dir`.
pub async fn shop_with_pages(postgres: &str, vault: &str, web_dir: Option<PathBuf>) -> String {
    let config = ServeConfig {
        listen: "127.0.0.1:0".parse().unwrap(),
        database_url: format!("postgres://shop:shop@{postgres}/shop"),
        vault_addr: format!("http://{vault}"),
        vault_role_id: "role".to_owned(),
        vault_secret_id: "secret".to_owned(),
        upstream_timeout: TIMEOUT,
        // Nothing listens there: no test here gets as far as a letter.
        smtp_url: "smtp://127.0.0.1:1".to_owned(),
        code_ttl: Duration::from_secs(900),
        code_attempts: 5,
        login_ttl: Duration::from_secs(60),
        session_ttl: Duration::from_secs(1800),
        // Nothing listens there: a test of orders puts its own provider here.
        payment_url: "http://127.0.0.1:1".to_owned(),
        public_url: "http://127.0.0.1:8080".to_owned(),
        secret_ttl: Duration::from_secs(5),
        order_ttl: Duration::from_secs(900),
        webhook_tolerance: Duration::from_secs(300),
        expiry_interval: Duration::from_secs(1),
        web_dir,
    };
    spawn(shop::app(&config).await.unwrap()).await
}

/// The stand's Postgres, at `DATABASE_URL` or the stand's address.
pub fn database_url() -> String {
    std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://shop:shop@127.0.0.1:5432/shop".to_owned())
}

/// The configuration of a shop over the stand, Postgres migrated and Vault at
/// `VAULT_ADDR`, with its own `AppRole`. No letter leaves it.
pub async fn stand_config() -> ServeConfig {
    ServeConfig {
        listen: "127.0.0.1:0".parse().unwrap(),
        database_url: database_url(),
        vault_addr: std::env::var("VAULT_ADDR")
            .unwrap_or_else(|_| "http://127.0.0.1:8200".to_owned()),
        vault_role_id: "shop-dev-role-id".to_owned(),
        vault_secret_id: "shop-dev-secret-id".to_owned(),
        upstream_timeout: Duration::from_secs(5),
        smtp_url: format!("smtp://{}", closed().await),
        code_ttl: Duration::from_secs(900),
        code_attempts: 5,
        login_ttl: Duration::from_secs(60),
        session_ttl: Duration::from_secs(1800),
        // Nothing listens there: a test of orders puts its own provider here.
        payment_url: "http://127.0.0.1:1".to_owned(),
        public_url: "http://127.0.0.1:8080".to_owned(),
        secret_ttl: Duration::from_secs(5),
        order_ttl: Duration::from_secs(900),
        webhook_tolerance: Duration::from_secs(300),
        expiry_interval: Duration::from_secs(1),
        web_dir: None,
    }
}

/// The status and the body of a `POST` under `/api/v1`.
pub async fn post(shop: &str, path: &str, body: &str) -> (u16, Value) {
    let response = reqwest::Client::new()
        .post(format!("http://{shop}/api/v1/{path}"))
        .header("content-type", "application/json")
        .body(body.to_owned())
        .send()
        .await
        .unwrap();
    let status = response.status().as_u16();
    let body = response.text().await.unwrap();
    // 202 and 204 carry no body.
    (status, serde_json::from_str(&body).unwrap_or_default())
}

pub const PASSWORD: &str = "correct horse";
/// A zero byte in front: the salt is bytes, not a number.
pub const SALT: [u8; 3] = [0x00, 0xff, 0x10];

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// A new pending customer: the id, and the address as registered, in mixed case.
pub async fn register(shop: &str) -> (String, String) {
    // The database outlives the run. Tests in parallel can read the same
    // nanosecond, hence the counter.
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let run = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    let next = NEXT.fetch_add(1, Ordering::Relaxed);
    let email = format!("Login-{}-{next}@Example.com", run.as_nanos());
    let verifier = srp_client::verifier(&email.to_lowercase(), PASSWORD, &SALT);
    let body = json!({
        "email": email,
        "name": "Ada Lovelace",
        "phone": "+371 20000000",
        "salt": hex(&SALT),
        "verifier": format!("{verifier:x}"),
    });
    let (status, answer) = post(shop, "customers", &body.to_string()).await;
    assert_eq!(status, 201, "{answer}");
    (answer["id"].as_str().unwrap().to_owned(), email)
}

/// Starts a login and returns the body that finishes it, with what the client
/// expects of the shop: M2 and the session key.
pub async fn start(shop: &str, email: &str, password: &str) -> (Value, srp_client::Proof) {
    let body = json!({"email": email}).to_string();
    let (status, answer) = post(shop, "auth/srp/start", &body).await;
    assert_eq!(
        (status, &answer["salt"]),
        (200, &json!(hex(&SALT))),
        "{answer}"
    );
    let b = BigUint::parse_bytes(answer["b"].as_str().unwrap().as_bytes(), 16).unwrap();
    // The client lowers the address.
    let identity = email.to_lowercase();
    let proof = srp_client::prove(&identity, password, &SALT, &[7; 32], &b.to_bytes_be());
    let finish = json!({
        "login_id": answer["login_id"],
        "a": format!("{:x}", proof.a_pub),
        "m1": hex(&proof.m1),
    });
    (finish, proof)
}

/// The letter goes nowhere here: the state is set in the database.
pub async fn confirm(id: &str) {
    let db = Database::connect(database_url()).await.unwrap();
    let done = db
        .execute_unprepared(&format!(
            "UPDATE customers SET status = 'confirmed', confirmed_at = now() WHERE id = '{id}'"
        ))
        .await
        .unwrap();
    assert_eq!(done.rows_affected(), 1);
}

/// A migrated database that only one test uses.
pub struct Scratch {
    pub name: String,
    pub url: String,
    pub db: DatabaseConnection,
}

impl Scratch {
    pub async fn new(prefix: &str) -> Self {
        // Unique among the tests that run in parallel.
        let name = format!("{prefix}_{}", uuid::Uuid::now_v7().simple());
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

    pub async fn drop(self) {
        self.db.close().await.unwrap();
        let admin = Database::connect(database_url()).await.unwrap();
        admin
            .execute_unprepared(&format!("DROP DATABASE {} WITH (FORCE)", self.name))
            .await
            .unwrap();
    }
}

/// The webhook secret as Vault holds it now: the maintenance run changes it.
pub async fn webhook_secret(vault_addr: &str) -> String {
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

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// A request of `shop`, signed now with a nonce of its own.
pub fn request(shop: &str, method: &'static str, path: &'static str) -> Request {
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
pub async fn send(shop: &str, signed: &Request, authorization: Option<&str>) -> (u16, Value) {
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

pub struct Session {
    pub shop: String,
    pub id: String,
    pub key: String,
}

impl Session {
    pub async fn call(&self, signed: &Request) -> (u16, Value) {
        let header = hawk_client::header(&self.id, &self.key, signed);
        send(&self.shop, signed, Some(&header)).await
    }

    pub async fn get_me(&self) -> u16 {
        let me = request(&self.shop, "GET", "/api/v1/me");
        self.call(&me).await.0
    }
}

/// Logs a confirmed customer in.
pub async fn login(shop: &str, email: &str) -> Session {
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
pub async fn logged_in(config: &ServeConfig) -> (String, String, Session) {
    let shop = spawn(shop::app(config).await.unwrap()).await;
    let (id, email) = register(&shop).await;
    confirm(&id).await;
    let session = login(&shop, &email).await;
    (id, email, session)
}
