//! A payment provider for the stand: it takes test cards, answers later and
//! reports the result by a signed webhook. Payments live in memory.

mod vault;
mod webhook;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use axum::extract::{FromRequestParts, Path, State};
use axum::http::StatusCode;
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::vault::Vault;
use crate::webhook::Event;
pub use crate::webhook::signature;

/// The card that pays and the card that is declined.
const PAYS: &str = "4242424242424242";
const DECLINED: &str = "4000000000000002";

pub struct Config {
    /// Where the customer reaches the provider, without a trailing slash.
    pub public_url: String,
    pub webhook_url: String,
    /// How long a card is processed.
    pub result_delay: Duration,
    pub vault_addr: String,
    pub vault_role_id: String,
    pub vault_secret_id: String,
}

#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Status {
    Open,
    Processing,
    Paid,
    Cancelled,
}

#[derive(Clone, Serialize)]
struct Payment {
    id: String,
    reference: String,
    amount_cents: u64,
    currency: String,
    status: Status,
    url: String,
}

struct Provider {
    payments: Mutex<HashMap<String, Payment>>,
    vault: Vault,
    http: reqwest::Client,
    public_url: String,
    webhook_url: String,
    result_delay: Duration,
}

impl Provider {
    fn payments(&self) -> MutexGuard<'_, HashMap<String, Payment>> {
        // Every change is one assignment, so a poisoned map is still whole.
        self.payments.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

type App = Arc<Provider>;

pub fn app(config: Config) -> Result<Router, reqwest::Error> {
    let provider = Provider {
        payments: Mutex::default(),
        vault: Vault::new(
            &config.vault_addr,
            &config.vault_role_id,
            &config.vault_secret_id,
        )?,
        // A redirect is not a 2xx: it is retried, not followed.
        http: reqwest::Client::builder()
            .timeout(webhook::ATTEMPT_LIMIT)
            .redirect(reqwest::redirect::Policy::none())
            .build()?,
        public_url: config.public_url.trim_end_matches('/').to_owned(),
        webhook_url: config.webhook_url,
        result_delay: config.result_delay,
    };
    Ok(Router::new()
        .route("/healthz", get(async || Json(json!({"status": "ok"}))))
        .route("/v1/payments", post(create))
        .route("/v1/payments/{id}", get(show))
        .route("/v1/payments/{id}/cancel", post(cancel))
        .route("/pay/{id}", post(pay))
        .with_state(Arc::new(provider)))
}

type Refusal = (StatusCode, Json<Value>);

fn refusal(status: StatusCode, code: &str, message: &str) -> Refusal {
    let body = json!({"error": {"code": code, "message": message}});
    (status, Json(body))
}

fn not_found() -> Refusal {
    refusal(StatusCode::NOT_FOUND, "not_found", "no such payment")
}

fn not_open() -> Refusal {
    refusal(StatusCode::CONFLICT, "not_open", "the payment is not open")
}

/// A caller that sent `Authorization: Bearer <api_secret>`.
struct Merchant;

impl FromRequestParts<App> for Merchant {
    type Rejection = Refusal;

    async fn from_request_parts(parts: &mut Parts, app: &App) -> Result<Self, Refusal> {
        let Some(secrets) = app.vault.secrets().await else {
            return Err(refusal(
                StatusCode::SERVICE_UNAVAILABLE,
                "unavailable",
                "the secrets are unavailable",
            ));
        };
        let given = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|value| value.as_bytes().strip_prefix(b"Bearer "));
        // Digests are compared, so the time taken says nothing about the secret.
        match given {
            Some(given) if Sha256::digest(given) == Sha256::digest(&secrets.api_secret) => Ok(Self),
            _ => Err(refusal(
                StatusCode::UNAUTHORIZED,
                "unauthorized",
                "the API secret is missing or wrong",
            )),
        }
    }
}

#[derive(Deserialize)]
struct NewPayment {
    reference: String,
    amount_cents: u64,
    currency: String,
}

async fn create(
    _: Merchant,
    State(app): State<App>,
    Json(new): Json<NewPayment>,
) -> Result<(StatusCode, Json<Payment>), Refusal> {
    if new.reference.is_empty() || new.currency.is_empty() || new.amount_cents == 0 {
        return Err(refusal(
            StatusCode::UNPROCESSABLE_ENTITY,
            "invalid_payment",
            "reference, amount_cents and currency must not be empty",
        ));
    }
    let mut payments = app.payments();
    // ponytail: a scan; index by reference if the stand ever holds many payments.
    let known = payments
        .values()
        .find(|payment| payment.reference == new.reference);
    if let Some(payment) = known {
        return Ok((StatusCode::CREATED, Json(payment.clone())));
    }
    let id = Uuid::now_v7().to_string();
    let payment = Payment {
        url: format!("{}/pay/{id}", app.public_url),
        id: id.clone(),
        reference: new.reference,
        amount_cents: new.amount_cents,
        currency: new.currency,
        status: Status::Open,
    };
    payments.insert(id, payment.clone());
    Ok((StatusCode::CREATED, Json(payment)))
}

async fn show(
    _: Merchant,
    State(app): State<App>,
    Path(id): Path<String>,
) -> Result<Json<Payment>, Refusal> {
    let payment = app.payments().get(&id).cloned();
    payment.map(Json).ok_or_else(not_found)
}

async fn cancel(
    _: Merchant,
    State(app): State<App>,
    Path(id): Path<String>,
) -> Result<Json<Payment>, Refusal> {
    let mut payments = app.payments();
    let payment = payments.get_mut(&id).ok_or_else(not_found)?;
    if !matches!(payment.status, Status::Open | Status::Cancelled) {
        return Err(not_open());
    }
    payment.status = Status::Cancelled;
    Ok(Json(payment.clone()))
}

#[derive(Deserialize)]
struct Card {
    card: String,
}

/// The customer's side: the id is all that is needed.
async fn pay(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(card): Json<Card>,
) -> Result<(StatusCode, Json<Value>), Refusal> {
    let pays = {
        let mut payments = app.payments();
        let payment = payments.get_mut(&id).ok_or_else(not_found)?;
        if payment.status != Status::Open {
            return Err(not_open());
        }
        let pays = match card.card.as_str() {
            PAYS => true,
            DECLINED => false,
            _ => {
                return Err(refusal(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    "unknown_card",
                    "the card is not one of the test cards",
                ));
            }
        };
        payment.status = Status::Processing;
        pays
    };
    let answer = json!({"id": id, "status": Status::Processing});
    tokio::spawn(process(app, id, pays));
    Ok((StatusCode::ACCEPTED, Json(answer)))
}

async fn process(app: App, id: String, pays: bool) {
    tokio::time::sleep(app.result_delay).await;
    let event = {
        let mut payments = app.payments();
        let Some(payment) = payments.get_mut(&id) else {
            return;
        };
        let (status, kind) = if pays {
            (Status::Paid, "payment.paid")
        } else {
            (Status::Open, "payment.declined")
        };
        payment.status = status;
        Event {
            id: Uuid::now_v7().to_string(),
            kind,
            payment_id: id.clone(),
            reference: payment.reference.clone(),
            amount_cents: payment.amount_cents,
            currency: payment.currency.clone(),
        }
    };
    app.deliver(event).await;
}
